import Metal
import QuartzCore
import SwiftUI
import UIKit

/// Écran d'émission, plein écran, en paysage : les états écrits par la bibliothèque sont copiés
/// tels quels (1 pixel de trame = 1 pixel de l'écran, échelle native) dans l'image d'un
/// CAMetalLayer, au rythme des rafraîchissements (CADisplayLink, 120 Hz permis par
/// CADisableMinimumFrameDurationOnPhone). Luminosité au maximum pendant l'envoi puis rétablie,
/// écran maintenu allumé, arrêt IMMÉDIAT par un toucher n'importe où, par le passage en
/// arrière-plan ou la mise en veille.
///
/// Déroulé : passage en paysage, mesure de la cadence (environ 0,5 s, l'écran ne scintille pas
/// encore), vqtx_start sur un fil de travail, puis émission.
final class EmitterViewController: UIViewController {
    var tx: TxSession?
    /// Fin de l'émission : cause et relevé pour « Détails » (zone, cadence, trame, erreur).
    var onEnd: ((SendStop, String) -> Void)?

    private enum Mode {
        case orienting, measuring, starting, emitting, ended
    }

    private var mode = Mode.orienting
    private let metalLayer = CAMetalLayer()
    private var device: MTLDevice?
    private var queue: MTLCommandQueue?
    private var link: CADisplayLink?
    private var lastTimestamp: CFTimeInterval = 0
    private var intervals: [Double] = []
    private var buffers: [MTLBuffer] = []
    private var loop: StageLoop?
    private var info: TxStartInfo?
    private var zone: EmitZone?
    private var startedBounds = CGSize.zero
    private var savedBrightness: CGFloat?
    private let cover = UILabel()
    private var orientTimer: Timer?
    private var observing = false
    private var report: [String] = []
    private let work = DispatchQueue(label: "com.vorqalux.tx.emit")

    override var prefersStatusBarHidden: Bool { true }
    override var prefersHomeIndicatorAutoHidden: Bool { true }
    override var preferredScreenEdgesDeferringSystemGestures: UIRectEdge { .all }
    override var supportedInterfaceOrientations: UIInterfaceOrientationMask { .landscape }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        device = MTLCreateSystemDefaultDevice()
        queue = device?.makeCommandQueue()
        metalLayer.device = device
        metalLayer.pixelFormat = .bgra8Unorm
        // Copie directe d'un tampon dans l'image affichée : framebufferOnly doit être faux.
        metalLayer.framebufferOnly = false
        metalLayer.isOpaque = true
        metalLayer.backgroundColor = UIColor.black.cgColor
        metalLayer.isHidden = true
        view.layer.addSublayer(metalLayer)

        cover.numberOfLines = 0
        cover.textAlignment = .center
        cover.textColor = UIColor(red: 0xF1 / 255.0, green: 0xF5 / 255.0, blue: 0xF9 / 255.0, alpha: 1)
        cover.font = .preferredFont(forTextStyle: .title3)
        cover.text = [L10n.tr("common.preparing"), L10n.tr("send.instruction"), L10n.tr("send.touch_to_stop")]
            .joined(separator: "\n\n")
        cover.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(cover)
        NSLayoutConstraint.activate([
            cover.centerXAnchor.constraint(equalTo: view.safeAreaLayoutGuide.centerXAnchor),
            cover.centerYAnchor.constraint(equalTo: view.safeAreaLayoutGuide.centerYAnchor),
            cover.widthAnchor.constraint(lessThanOrEqualTo: view.safeAreaLayoutGuide.widthAnchor, multiplier: 0.85),
        ])

        let tap = UITapGestureRecognizer(target: self, action: #selector(touched))
        view.addGestureRecognizer(tap)
        NotificationCenter.default.addObserver(self, selector: #selector(willResignActive),
                                               name: UIApplication.willResignActiveNotification, object: nil)
        observing = true
    }

    @objc private func willResignActive() {
        stop(.interrupted)
    }

    @objc private func orientationTimeout() {
        if mode == .orienting { stop(.orientation) }
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        // Arrêt de secours si l'écran disparaît sans être passé par stop (sans effet sinon).
        stop(.interrupted)
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        guard mode == .orienting else { return }
        if tx == nil || device == nil || queue == nil {
            stop(.failed)
            return
        }
        Orientation.request(.landscape) { [weak self] in
            Task { @MainActor in self?.orientationTimeout() }
        }
        orientTimer = Timer.scheduledTimer(timeInterval: 3, target: self, selector: #selector(orientationTimeout),
                                           userInfo: nil, repeats: false)
        checkOrientation()
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        let scale = screenScale
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        metalLayer.frame = view.bounds
        metalLayer.contentsScale = scale
        metalLayer.drawableSize = drawablePixels(scale: scale)
        CATransaction.commit()
        if mode == .emitting || mode == .starting, view.bounds.size != startedBounds {
            stop(.changed)
            return
        }
        checkOrientation()
    }

    /// Pixels de l'image affichée : limites × échelle native, ramenées aux pixels natifs de
    /// l'écran (nativeBounds, toujours en portrait) quand l'arrondi s'en écarte de deux au plus
    /// (iPhone mini, affichage zoomé) : 1 pixel de trame = 1 pixel de l'écran.
    private func drawablePixels(scale: CGFloat) -> CGSize {
        var px = CGSize(width: (view.bounds.width * scale).rounded(), height: (view.bounds.height * scale).rounded())
        if let n = view.window?.windowScene?.screen.nativeBounds.size {
            let wide = view.bounds.width > view.bounds.height
            let nw = wide ? max(n.width, n.height) : min(n.width, n.height)
            let nh = wide ? min(n.width, n.height) : max(n.width, n.height)
            if abs(px.width - nw) <= 2, abs(px.height - nh) <= 2 { px = CGSize(width: nw, height: nh) }
        }
        return px
    }

    private var screenScale: CGFloat {
        view.window?.windowScene?.screen.nativeScale ?? view.traitCollection.displayScale
    }

    private func checkOrientation() {
        guard mode == .orienting, view.window != nil, view.bounds.width > view.bounds.height else { return }
        orientTimer?.invalidate()
        orientTimer = nil
        mode = .measuring
        startedBounds = view.bounds.size
        startLink()
    }

    // MARK: - rafraîchissements

    private func startLink() {
        let l = CADisplayLink(target: LinkTarget(self), selector: #selector(LinkTarget.tick(_:)))
        if #available(iOS 15.0, *) {
            let maxHz = Float(view.window?.windowScene?.screen.maximumFramesPerSecond ?? 60)
            l.preferredFrameRateRange = CAFrameRateRange(minimum: min(60, maxHz), maximum: maxHz, preferred: maxHz)
        }
        l.add(to: .main, forMode: .common)
        link = l
    }

    fileprivate func tick(_ l: CADisplayLink) {
        switch mode {
        case .measuring:
            if lastTimestamp > 0 { intervals.append(l.timestamp - lastTimestamp) }
            lastTimestamp = l.timestamp
            // Les premiers rafraîchissements après le démarrage sont écartés.
            if intervals.count >= 50 {
                let hz = EmitGeometry.refreshHz(intervals: Array(intervals.suffix(40)))
                mode = .starting
                begin(refreshHz: hz ?? Double(view.window?.windowScene?.screen.maximumFramesPerSecond ?? 60))
            }
        case .emitting:
            vsync(l)
        default:
            break
        }
    }

    private func begin(refreshHz: Double) {
        guard let tx else {
            stop(.failed)
            return
        }
        let scale = Double(screenScale)
        let insets = view.safeAreaInsets
        let drawW = Int(metalLayer.drawableSize.width)
        let drawH = Int(metalLayer.drawableSize.height)
        report.append("Écran : \(Int(view.bounds.width)) × \(Int(view.bounds.height)) points, échelle native \(scale), image \(drawW) × \(drawH) pixels")
        report.append("Zone sûre (points) : haut \(insets.top), gauche \(insets.left), bas \(insets.bottom), droite \(insets.right)")
        report.append(String(format: "Cadence mesurée : %.2f Hz", refreshHz))
        guard let z = EmitGeometry.zone(boundsWidth: Double(drawW) / scale, boundsHeight: Double(drawH) / scale,
                                        safeTop: Double(insets.top), safeLeft: Double(insets.left),
                                        safeBottom: Double(insets.bottom), safeRight: Double(insets.right),
                                        scale: scale) else {
            stop(.tooSmall)
            return
        }
        zone = z
        report.append("Zone d'émission : \(z.width) × \(z.height) pixels en (\(z.x), \(z.y))")
        let modeHz = Double(view.window?.windowScene?.screen.maximumFramesPerSecond ?? 0)
        let surface = TxSurface(width: UInt32(z.width), height: UInt32(z.height), refreshHz: refreshHz, modeHz: modeHz,
                                label: "\(UIDevice.current.model) \(z.width) x \(z.height)")
        work.async {
            do {
                let info = try tx.start(settings: TxDefaults.settingsJSON, surface: surface)
                Task { @MainActor in self.started(info, drawW: drawW, drawH: drawH) }
            } catch let e as VQError {
                let refused = e.code == VQ.eInvalidArgument || e.code == VQ.eInvalidConfig
                let text = "\(e)"
                Task { @MainActor in
                    self.report.append(text)
                    self.stop(refused ? .tooSmall : .failed)
                }
            } catch {
                let text = "\(error)"
                Task { @MainActor in
                    self.report.append(text)
                    self.stop(.failed)
                }
            }
        }
    }

    private func started(_ info: TxStartInfo, drawW: Int, drawH: Int) {
        guard mode == .starting, let tx, let device, let z = zone else { return }
        let x = z.x + info.originX
        let y = z.y + info.originY
        guard info.frameWidth > 0, info.frameHeight > 0, x + info.frameWidth <= drawW, y + info.frameHeight <= drawH else {
            stop(.tooSmall)
            return
        }
        let length = info.frameWidth * info.frameHeight * 4
        var made: [MTLBuffer] = []
        for _ in 0..<3 {
            guard let b = device.makeBuffer(length: length, options: .storageModeShared) else {
                stop(.failed)
                return
            }
            made.append(b)
        }
        let bufs = made
        buffers = bufs
        self.info = info
        report.append("Trame : \(info.frameWidth) × \(info.frameHeight) en (\(info.originX), \(info.originY)), module \(info.module), tenue \(info.hold)")
        let l = StageLoop(count: bufs.count)
        loop = l
        let thread = Thread { l.run(tx: tx, buffers: bufs, length: length) }
        thread.name = "com.vorqalux.tx.stage"
        thread.qualityOfService = .userInteractive
        thread.start()

        if let screen = view.window?.windowScene?.screen {
            savedBrightness = screen.brightness
            screen.brightness = 1.0
        }
        UIApplication.shared.isIdleTimerDisabled = true
        cover.isHidden = true
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        metalLayer.isHidden = false
        CATransaction.commit()
        mode = .emitting
    }

    private func vsync(_ l: CADisplayLink) {
        guard let tx, let loop else { return }
        if let e = loop.failure {
            report.append("vqtx_stage : \(e)")
            stop(.failed)
            return
        }
        do {
            switch try tx.onVsync(tNs: HostClock.ns(fromSeconds: l.timestamp)) {
            case .show:
                if let idx = loop.takePending() { present(idx) }
            case .finished:
                stop(.finished)
            case .stopped:
                stop(.failed)
            default:
                break
            }
        } catch {
            report.append("\(error)")
            stop(.failed)
        }
    }

    /// Image entière effacée en noir, puis l'état copié à sa place (blit d'un tampon, aucun
    /// nuanceur) ; présentée au prochain rafraîchissement.
    private func present(_ idx: Int) {
        guard let info, let z = zone, let queue, let loop, idx < buffers.count,
              let drawable = metalLayer.nextDrawable(), let cb = queue.makeCommandBuffer() else {
            loop?.release(idx)
            return
        }
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = drawable.texture
        pass.colorAttachments[0].loadAction = .clear
        pass.colorAttachments[0].storeAction = .store
        pass.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 1)
        cb.makeRenderCommandEncoder(descriptor: pass)?.endEncoding()
        if let blit = cb.makeBlitCommandEncoder() {
            blit.copy(from: buffers[idx], sourceOffset: 0, sourceBytesPerRow: info.frameWidth * 4, sourceBytesPerImage: 0,
                      sourceSize: MTLSize(width: info.frameWidth, height: info.frameHeight, depth: 1),
                      to: drawable.texture, destinationSlice: 0, destinationLevel: 0,
                      destinationOrigin: MTLOrigin(x: z.x + info.originX, y: z.y + info.originY, z: 0))
            blit.endEncoding()
        }
        cb.addCompletedHandler { _ in loop.release(idx) }
        cb.present(drawable)
        cb.commit()
    }

    // MARK: - arrêt

    @objc private func touched() {
        stop(.touched)
    }

    /// Arrêt IMMÉDIAT (une seule fois) : plus aucun état écrit ni montré, image masquée tout de
    /// suite, luminosité et veille rétablies, puis bilan et retour sur un fil de travail.
    func stop(_ cause: SendStop) {
        guard mode != .ended else { return }
        mode = .ended
        tx?.halt()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        metalLayer.isHidden = true
        CATransaction.commit()
        cover.isHidden = true
        link?.invalidate()
        link = nil
        orientTimer?.invalidate()
        orientTimer = nil
        loop?.stop()
        if let b = savedBrightness, let screen = view.window?.windowScene?.screen {
            screen.brightness = b
        }
        savedBrightness = nil
        UIApplication.shared.isIdleTimerDisabled = false
        if observing {
            NotificationCenter.default.removeObserver(self, name: UIApplication.willResignActiveNotification, object: nil)
            observing = false
        }
        Orientation.request(.portrait)
        let tx = self.tx
        let end = onEnd
        let lines = report.joined(separator: "\n")
        work.async {
            _ = tx?.finishJSON(stoppedBy: cause.label)
            Task { @MainActor in end?(cause, lines) }
        }
    }
}

/// Cible faible du CADisplayLink (qui retient sa cible), appelée sur le fil principal.
@MainActor
private final class LinkTarget: NSObject {
    weak var owner: EmitterViewController?

    init(_ owner: EmitterViewController) {
        self.owner = owner
    }

    @objc func tick(_ l: CADisplayLink) {
        guard let owner else {
            l.invalidate()
            return
        }
        owner.tick(l)
    }
}

/// Écran d'émission dans SwiftUI.
struct EmitterScreen: UIViewControllerRepresentable {
    let tx: TxSession
    let onEnd: (SendStop, String) -> Void

    func makeUIViewController(context: Context) -> EmitterViewController {
        let vc = EmitterViewController()
        vc.tx = tx
        vc.onEnd = onEnd
        return vc
    }

    func updateUIViewController(_ uiViewController: EmitterViewController, context: Context) {}
}
