import Foundation
import UIKit

/// Phase de l'écran « Envoyer ».
enum SendPhase: Equatable {
    case idle, preparing, warning, emitting, done, failed
}

/// Coordination de l'écran « Envoyer » : fichier choisi (copie privée faite par le sélecteur de
/// documents), préparation (vqtx_prepare_file, BLOQUANTE, sur `work`), avertissement ou compte
/// à rebours, émission (EmitterViewController), fin. Propriétés publiées changées sur le fil
/// principal.
final class SendModel: ObservableObject {
    @Published private(set) var phase: SendPhase = .idle
    @Published private(set) var fileName: String?
    @Published private(set) var prepFraction: Double?
    @Published private(set) var consent = FlickerConsent.given
    @Published private(set) var countdown: Int?
    @Published private(set) var interrupted = false
    @Published private(set) var estimateSeconds: Int64?
    @Published private(set) var stopCause: SendStop?
    @Published private(set) var adviceKey: String?
    @Published private(set) var detail: String?
    @Published private(set) var unavailable = false

    private(set) var tx: TxSession?
    private var fileURL: URL?
    private var fileSize: Int64?
    private let work = DispatchQueue(label: "com.vorqalux.tx.work")
    private var progressTimer: Timer?
    private var countdownTimer: Timer?
    private var generation = 0

    init() {
        do {
            try TxSession.checkABI()
        } catch {
            unavailable = true
            detail = "\(error)"
        }
    }

    // MARK: - fichier et préparation

    /// Fichier choisi : copie privée du sélecteur (supprimée à la fin).
    func picked(_ url: URL) {
        discardFile()
        fileURL = url
        fileName = url.lastPathComponent
        if let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize {
            fileSize = Int64(size)
        } else {
            fileSize = nil
        }
        prepare()
    }

    private func prepare() {
        guard let url = fileURL else { return }
        cancelCountdown()
        generation += 1
        let gen = generation
        phase = .preparing
        prepFraction = nil
        stopCause = nil
        adviceKey = nil
        detail = nil
        interrupted = false
        let old = tx
        tx = nil
        work.async {
            old?.destroy()
            do {
                TxSession.anchorClock()
                let t = try TxSession.create()
                DispatchQueue.main.async {
                    guard gen == self.generation else { return }
                    self.tx = t
                    self.startProgressTimer(t)
                }
                _ = try t.prepareFile(path: url.path)
                DispatchQueue.main.async {
                    guard gen == self.generation else {
                        self.work.async { t.destroy() }
                        return
                    }
                    self.tx = t
                    self.prepared(t)
                }
            } catch let e as VQError {
                DispatchQueue.main.async {
                    guard gen == self.generation else { return }
                    self.stopProgressTimer()
                    if e.code == VQ.eCancelled {
                        self.phase = .idle
                        return
                    }
                    self.phase = .failed
                    self.adviceKey = PrepareTrouble.adviceKey(code: e.code)
                    self.detail = "\(e)"
                }
            } catch {
                DispatchQueue.main.async {
                    self.stopProgressTimer()
                    self.phase = .failed
                    self.adviceKey = "send.advice.other"
                    self.detail = "\(error)"
                }
            }
        }
    }

    private func startProgressTimer(_ t: TxSession) {
        stopProgressTimer()
        let timer = Timer(timeInterval: 0.1, repeats: true) { [weak self] _ in
            guard let self, self.phase == .preparing, let p = t.prepareProgress(), p.total > 0 else { return }
            self.prepFraction = min(1, Double(p.done) / Double(p.total))
        }
        RunLoop.main.add(timer, forMode: .common)
        progressTimer = timer
    }

    private func stopProgressTimer() {
        progressTimer?.invalidate()
        progressTimer = nil
    }

    /// Fichier prêt : durée estimée (trame prévue pour l'écran en paysage), puis avertissement
    /// (première fois) ou compte à rebours.
    private func prepared(_ t: TxSession) {
        stopProgressTimer()
        prepFraction = 1
        let surface = SendModel.estimatedSurface()
        let size = fileSize
        work.async {
            var seconds: Int64?
            var refused = false
            if let surface, let json = try? TxSession.previewJSON(settings: TxDefaults.settingsJSON, surface: surface) {
                refused = SendEstimate.refusal(fromJSON: json) != nil
                seconds = SendEstimate.seconds(fileSize: size, netKioS: SendEstimate.netKioS(fromJSON: json))
            }
            let (isRefused, estimate) = (refused, seconds)
            DispatchQueue.main.async {
                guard self.phase == .preparing, self.tx === t else { return }
                if isRefused {
                    self.phase = .failed
                    self.adviceKey = SendStop.tooSmall.adviceKey
                    return
                }
                self.estimateSeconds = estimate
                self.phase = .warning
                if self.consent { self.startCountdown() }
            }
        }
    }

    /// Zone probable en paysage, pour l'estimation seulement (la vraie zone est mesurée à
    /// l'émission) : écran natif tourné, encoche et barre d'accueil déduites.
    private static func estimatedSurface() -> TxSurface? {
        guard let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).first else { return nil }
        let screen = scene.screen
        let portraitInsets = scene.windows.first?.safeAreaInsets ?? .zero
        let w = Double(screen.nativeBounds.height) / Double(screen.nativeScale)
        let h = Double(screen.nativeBounds.width) / Double(screen.nativeScale)
        let side = Double(portraitInsets.top)
        let bottom = portraitInsets.top > 24 ? 21.0 : 0
        guard let z = EmitGeometry.zone(boundsWidth: w, boundsHeight: h, safeTop: 0, safeLeft: side,
                                        safeBottom: bottom, safeRight: side, scale: Double(screen.nativeScale)) else { return nil }
        let hz = Double(screen.maximumFramesPerSecond)
        return TxSurface(width: UInt32(z.width), height: UInt32(z.height), refreshHz: hz, modeHz: hz, label: "estimation")
    }

    /// « Annuler » pendant la préparation.
    func cancelPreparation() {
        tx?.cancel()
    }

    // MARK: - avertissement et départ

    var step: ZeroTap.Step { ZeroTap.step(consent: consent, interrupted: interrupted) }

    /// « J'ai compris » : accord gardé, émission.
    func acceptWarning() {
        FlickerConsent.given = true
        consent = true
        begin()
    }

    private func startCountdown() {
        cancelCountdown()
        countdown = ZeroTap.countdownSeconds
        let timer = Timer(timeInterval: 1, repeats: true) { [weak self] _ in
            guard let self, let c = self.countdown else { return }
            if c <= 1 {
                self.cancelCountdown()
                self.begin()
            } else {
                self.countdown = c - 1
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        countdownTimer = timer
    }

    private func cancelCountdown() {
        countdownTimer?.invalidate()
        countdownTimer = nil
        countdown = nil
    }

    /// L'application quitte le premier plan pendant le compte à rebours : il s'arrête, « Démarrer ».
    func setActive(_ active: Bool) {
        if !active && phase == .warning && countdown != nil {
            cancelCountdown()
            interrupted = true
        }
    }

    /// « Démarrer » après un compte à rebours interrompu.
    func startManually() {
        interrupted = false
        begin()
    }

    private func begin() {
        guard phase == .warning, tx != nil else { return }
        cancelCountdown()
        phase = .emitting
    }

    /// « Annuler » sur l'avertissement : retour au choix du fichier.
    func decline() {
        cancelCountdown()
        generation += 1
        let old = tx
        tx = nil
        work.async { old?.destroy() }
        discardFile()
        phase = .idle
    }

    /// Fin de l'émission (bilan déjà fait par l'écran d'émission).
    func emissionEnded(_ cause: SendStop, report: String = "") {
        // Une seule fin par émission : SwiftUI peut réévaluer l'écran d'émission pendant sa
        // fermeture, un second appel ne doit pas fausser le bilan.
        guard phase == .emitting else { return }
        stopCause = cause
        if !report.isEmpty { detail = report }
        adviceKey = cause.adviceKey
        phase = cause == .tooSmall || cause == .orientation ? .failed : .done
        let old = tx
        tx = nil
        work.async { old?.destroy() }
    }

    /// « Envoyer à nouveau » : même fichier, nouvelle préparation.
    func sendAgain() {
        prepare()
    }

    /// « Choisir un fichier » après un échec.
    func reset() {
        decline()
    }

    /// « Terminer » : tout est fermé, la copie privée du fichier supprimée.
    func finish(onExit: @escaping () -> Void) {
        cancelCountdown()
        stopProgressTimer()
        generation += 1
        let old = tx
        tx?.cancel()
        tx = nil
        discardFile()
        work.async {
            old?.destroy()
            DispatchQueue.main.async { onExit() }
        }
    }

    private func discardFile() {
        if let url = fileURL { try? FileManager.default.removeItem(at: url) }
        fileURL = nil
        fileName = nil
        fileSize = nil
        estimateSeconds = nil
    }
}
