import AVFoundation
import CoreMedia
import CoreVideo
import Foundation

/// Caméra du parcours « Recevoir » : caméra arrière principale (grand-angle), 3840 × 2160 à
/// 30 i/s si possible (repli 1920 × 1080), sortie bi-planaire 420 dont seul le plan Y est passé
/// à la bibliothèque (vqrx_submit_frame, horodatage de capture). Les images restent en mémoire :
/// rien n'est écrit ni gardé après l'appel.
///
/// Fils : configuration et réglages sur `sessionQueue`, images sur `frameQueue`, rappels vers
/// l'interface sur le fil principal.
final class CameraController: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate, @unchecked Sendable {
    enum Failure: Error, CustomStringConvertible {
        case noCamera
        case noFormat
        case configuration(String)

        var description: String {
            switch self {
            case .noCamera: return "aucune caméra arrière grand-angle"
            case .noFormat: return "ni 3840 × 2160 ni 1920 × 1080 en 420 bi-planaire à 30 i/s"
            case let .configuration(m): return "configuration : \(m)"
            }
        }
    }

    let session = AVCaptureSession()
    private let sessionQueue = DispatchQueue(label: "com.vorqalux.camera.session")
    private let frameQueue = DispatchQueue(label: "com.vorqalux.camera.frames", qos: .userInitiated)
    private let output = AVCaptureVideoDataOutput()
    private var device: AVCaptureDevice?
    private var configured = false
    /// Plan retenu (lu sur le fil principal après le démarrage).
    private(set) var plan: CameraPlan?

    // Fil des images seulement.
    private let sinkLock = NSLock()
    private var sink: RxSession?
    private var frameNumber: UInt64 = 0
    private var droppedSinceLast: UInt64 = 0

    // Compteurs pour « Détails » (lus approximativement depuis le fil principal).
    private let countLock = NSLock()
    private var submitted: UInt64 = 0
    private var refusedQueueFull: UInt64 = 0
    private var droppedTotal: UInt64 = 0
    private var lastPlaneSize = (width: 0, height: 0)

    /// Erreur ou interruption de la caméra (fil principal).
    var onTrouble: ((String) -> Void)?
    /// Fin d'une interruption (appel, Siri, autre application) : la capture reprend seule (fil principal).
    var onRecovered: (() -> Void)?

    private var observers: [NSObjectProtocol] = []

    static func backCamera() -> AVCaptureDevice? {
        AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
    }

    override init() {
        super.init()
        let center = NotificationCenter.default
        observers.append(center.addObserver(forName: .AVCaptureSessionRuntimeError, object: session, queue: .main) { [weak self] n in
            let e = n.userInfo?[AVCaptureSessionErrorKey] as? NSError
            self?.onTrouble?("erreur de la caméra : \(e?.localizedDescription ?? "inconnue")")
        })
        observers.append(center.addObserver(forName: .AVCaptureSessionWasInterrupted, object: session, queue: .main) { [weak self] _ in
            self?.onTrouble?("caméra interrompue par le système")
        })
        observers.append(center.addObserver(forName: .AVCaptureSessionInterruptionEnded, object: session, queue: .main) { [weak self] _ in
            self?.onRecovered?()
        })
    }

    deinit {
        observers.forEach { NotificationCenter.default.removeObserver($0) }
    }

    /// Réception qui reçoit les images (nil : aucune, les images sont ignorées).
    func setSink(_ rx: RxSession?) {
        sinkLock.lock()
        sink = rx
        sinkLock.unlock()
    }

    func counters() -> (submitted: UInt64, queueFull: UInt64, dropped: UInt64) {
        countLock.lock()
        defer { countLock.unlock() }
        return (submitted, refusedQueueFull, droppedTotal)
    }

    /// Ce que la caméra fait VRAIMENT (« Détails ») : taille des images reçues, format actif,
    /// cadence, mode d'exposition, distance minimale de mise au point.
    func actualFacts() -> [String] {
        countLock.lock()
        let plane = lastPlaneSize
        countLock.unlock()
        var lines = ["Images reçues : \(plane.width) × \(plane.height)"]
        guard let dev = device else { return lines }
        let dims = CMVideoFormatDescriptionGetDimensions(dev.activeFormat.formatDescription)
        let d = dev.activeVideoMinFrameDuration
        let fps = d.isValid && d.value > 0 ? Double(d.timescale) / Double(d.value) : 0
        lines.append("Format actif : \(dims.width) × \(dims.height), \(String(format: "%.1f", fps)) i/s, exposition \(dev.exposureMode.rawValue), mise au point \(dev.focusMode.rawValue)")
        if #available(iOS 15.0, *) {
            lines.append("Mise au point minimale : \(dev.minimumFocusDistance) mm")
        }
        return lines
    }

    /// Configure (la première fois) puis démarre la capture ; `completion` sur le fil principal.
    func start(completion: @escaping (Result<CameraPlan, Error>) -> Void) {
        sessionQueue.async {
            do {
                let plan = try self.configureIfNeeded()
                if !self.session.isRunning { self.session.startRunning() }
                if let dev = self.device { self.measure(dev, plan: plan) }
                DispatchQueue.main.async { completion(.success(plan)) }
            } catch {
                DispatchQueue.main.async { completion(.failure(error)) }
            }
        }
    }

    /// Arrête la capture ; `completion` sur le fil principal.
    func stop(completion: (() -> Void)? = nil) {
        sessionQueue.async {
            if self.session.isRunning { self.session.stopRunning() }
            DispatchQueue.main.async { completion?() }
        }
    }

    /// Verrouille la mise au point, la balance des blancs et, en repli, l'exposition.
    func lock() {
        sessionQueue.async {
            guard let dev = self.device, let plan = self.plan else { return }
            do {
                try dev.lockForConfiguration()
                defer { dev.unlockForConfiguration() }
                if dev.isFocusModeSupported(.locked) { dev.focusMode = .locked }
                if dev.isWhiteBalanceModeSupported(.locked) { dev.whiteBalanceMode = .locked }
                if case .automatic = plan.exposure, dev.isExposureModeSupported(.locked) { dev.exposureMode = .locked }
            } catch {
                // Verrou de configuration refusé : la mesure continue reste active.
            }
        }
    }

    /// Nouvelle mesure : mise au point et balance des blancs continues (et exposition en repli).
    func remeasure() {
        sessionQueue.async {
            guard let dev = self.device, let plan = self.plan else { return }
            self.measure(dev, plan: plan)
        }
    }

    // MARK: - configuration (sessionQueue)

    private static func ns(_ t: CMTime) -> Int64 {
        guard t.isValid, t.isNumeric else { return 0 }
        return Int64((CMTimeGetSeconds(t) * 1_000_000_000).rounded())
    }

    private func configureIfNeeded() throws -> CameraPlan {
        if configured, let plan { return plan }
        guard let dev = CameraController.backCamera() else { throw Failure.noCamera }
        let infos: [CameraFormatInfo] = dev.formats.enumerated().map { i, f in
            let dims = CMVideoFormatDescriptionGetDimensions(f.formatDescription)
            let ranges = f.videoSupportedFrameRateRanges
            return CameraFormatInfo(
                index: i, width: dims.width, height: dims.height,
                pixelFormat: CMFormatDescriptionGetMediaSubType(f.formatDescription),
                minFps: ranges.map { $0.minFrameRate }.min() ?? 0,
                maxFps: ranges.map { $0.maxFrameRate }.max() ?? 0,
                binned: f.isVideoBinned,
                minISO: f.minISO, maxISO: f.maxISO,
                minExposureNs: CameraController.ns(f.minExposureDuration),
                maxExposureNs: CameraController.ns(f.maxExposureDuration)
            )
        }
        guard let plan = CameraPlanner.plan(formats: infos, customSupported: dev.isExposureModeSupported(.custom),
                                            minBiasEV: dev.minExposureTargetBias, maxBiasEV: dev.maxExposureTargetBias) else {
            throw Failure.noFormat
        }

        session.beginConfiguration()
        defer { session.commitConfiguration() }
        let input: AVCaptureDeviceInput
        do {
            input = try AVCaptureDeviceInput(device: dev)
        } catch {
            throw Failure.configuration(error.localizedDescription)
        }
        guard session.canAddInput(input) else { throw Failure.configuration("entrée refusée") }
        session.addInput(input)

        output.videoSettings = [kCVPixelBufferPixelFormatTypeKey as String: NSNumber(value: plan.format.pixelFormat)]
        output.alwaysDiscardsLateVideoFrames = true
        output.setSampleBufferDelegate(self, queue: frameQueue)
        guard session.canAddOutput(output) else { throw Failure.configuration("sortie vidéo refusée") }
        session.addOutput(output)
        if let c = output.connection(with: .video), c.isVideoStabilizationSupported {
            c.preferredVideoStabilizationMode = .off
        }

        do {
            try dev.lockForConfiguration()
        } catch {
            throw Failure.configuration(error.localizedDescription)
        }
        defer { dev.unlockForConfiguration() }
        // Après l'ajout de l'entrée : la session passe d'elle-même en « inputPriority ».
        dev.activeFormat = dev.formats[plan.format.index]
        let frame = CMTime(value: 1, timescale: CMTimeScale(plan.fps.rounded()))
        dev.activeVideoMinFrameDuration = frame
        dev.activeVideoMaxFrameDuration = frame
        if dev.activeFormat.isVideoHDRSupported {
            dev.automaticallyAdjustsVideoHDREnabled = false
            dev.isVideoHDREnabled = false
        }
        if dev.isGeometricDistortionCorrectionSupported { dev.isGeometricDistortionCorrectionEnabled = false }
        if dev.isLowLightBoostSupported { dev.automaticallyEnablesLowLightBoostWhenAvailable = false }
        if dev.isSmoothAutoFocusSupported { dev.isSmoothAutoFocusEnabled = false }
        switch plan.exposure {
        case let .manual(durationNs, iso):
            // Pose courte et ISO imposés dès le départ (ils ne dépendent pas de la scène).
            dev.setExposureModeCustom(duration: CMTime(value: durationNs, timescale: 1_000_000_000), iso: iso, completionHandler: nil)
        case let .automatic(bias):
            if dev.isExposureModeSupported(.continuousAutoExposure) { dev.exposureMode = .continuousAutoExposure }
            dev.setExposureTargetBias(bias, completionHandler: nil)
        }
        device = dev
        self.plan = plan
        configured = true
        return plan
    }

    /// Mesure continue (mise au point au centre, balance des blancs, exposition en repli).
    private func measure(_ dev: AVCaptureDevice, plan: CameraPlan) {
        do {
            try dev.lockForConfiguration()
        } catch {
            return
        }
        defer { dev.unlockForConfiguration() }
        let center = CGPoint(x: 0.5, y: 0.5)
        if dev.isFocusModeSupported(.continuousAutoFocus) {
            if dev.isFocusPointOfInterestSupported { dev.focusPointOfInterest = center }
            dev.focusMode = .continuousAutoFocus
        } else if dev.isFocusModeSupported(.autoFocus) {
            if dev.isFocusPointOfInterestSupported { dev.focusPointOfInterest = center }
            dev.focusMode = .autoFocus
        }
        if dev.isWhiteBalanceModeSupported(.continuousAutoWhiteBalance) {
            dev.whiteBalanceMode = .continuousAutoWhiteBalance
        }
        if case .automatic = plan.exposure, dev.isExposureModeSupported(.continuousAutoExposure) {
            if dev.isExposurePointOfInterestSupported { dev.exposurePointOfInterest = center }
            dev.exposureMode = .continuousAutoExposure
        }
    }

    // MARK: - images (frameQueue)

    func captureOutput(_ output: AVCaptureOutput, didOutput sampleBuffer: CMSampleBuffer, from connection: AVCaptureConnection) {
        sinkLock.lock()
        let rx = sink
        sinkLock.unlock()
        guard let rx, let pixels = CMSampleBufferGetImageBuffer(sampleBuffer) else { return }
        let pts = CMSampleBufferGetPresentationTimeStamp(sampleBuffer)
        let timestampNs: Int64 = pts.isValid
            ? CMTimeConvertScale(pts, timescale: 1_000_000_000, method: .roundHalfAwayFromZero).value
            : Int64(HostClock.nowNs())
        CVPixelBufferLockBaseAddress(pixels, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(pixels, .readOnly) }
        guard CVPixelBufferGetPlaneCount(pixels) >= 1, let base = CVPixelBufferGetBaseAddressOfPlane(pixels, 0) else { return }
        let width = CVPixelBufferGetWidthOfPlane(pixels, 0)
        let height = CVPixelBufferGetHeightOfPlane(pixels, 0)
        let stride = CVPixelBufferGetBytesPerRowOfPlane(pixels, 0)
        guard width >= 2, height >= 2, stride >= width else { return }
        let length = (height - 1) * stride + width
        if width != lastPlaneSize.width || height != lastPlaneSize.height {
            countLock.lock()
            lastPlaneSize = (width, height)
            countLock.unlock()
        }
        let dropped = droppedSinceLast
        droppedSinceLast = 0
        let y = UnsafePointer(base.bindMemory(to: UInt8.self, capacity: length))
        let status = rx.submit(y: y, length: length, width: width, height: height, rowStride: stride,
                               timestampNs: timestampNs, frameNumber: frameNumber, droppedBefore: dropped)
        frameNumber &+= 1
        countLock.lock()
        submitted &+= 1
        if status == VQ.eQueueFull { refusedQueueFull &+= 1 }
        countLock.unlock()
    }

    func captureOutput(_ output: AVCaptureOutput, didDrop sampleBuffer: CMSampleBuffer, from connection: AVCaptureConnection) {
        droppedSinceLast &+= 1
        countLock.lock()
        droppedTotal &+= 1
        countLock.unlock()
    }
}
