import CoreGraphics
import Foundation

/// État affiché par la bibliothèque (VQRX_STATE_*, énumération ouverte).
enum RxState: Equatable {
    case unknown, searching, manifestPending, awaitConfirmation, receiving, finalVerify, complete,
         paused, lowStorage, error, lost

    init(code: UInt32) {
        switch code {
        case 1: self = .searching
        case 2: self = .manifestPending
        case 3: self = .awaitConfirmation
        case 4: self = .receiving
        case 5: self = .finalVerify
        case 6: self = .complete
        case 7: self = .paused
        case 8: self = .lowStorage
        case 9: self = .error
        case 10: self = .lost
        default: self = .unknown
        }
    }

    /// L'écran émetteur est capté : un manifeste ou un fichier est en jeu.
    var screenSeen: Bool {
        switch self {
        case .manifestPending, .awaitConfirmation, .receiving, .finalVerify, .complete: return true
        default: return false
        }
    }
}

/// Champs de l'instantané JSON utiles à l'écran, absents de vqrx_progress_info (tous facultatifs :
/// un champ manquant laisse la valeur inconnue, jamais une erreur).
struct SnapshotSignals: Equatable {
    /// Symboles remis (nouveaux ou non) : `ingest.symbols`.
    var allSymbols: Int64?
    var blocksShown: Int64?
    var blocksDecoded: Int64?
    /// Un fichier est publié (`final_file` non nul).
    var finalFile: Bool = false
    /// Octets déjà vérifiés au rattachement d'une session reprise.
    var resumedVerifiedBytes: Int64?

    static func parse(_ json: String) -> SnapshotSignals {
        guard let data = json.data(using: .utf8),
              let root = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] else {
            return SnapshotSignals()
        }
        func int(_ object: Any?, _ key: String) -> Int64? {
            ((object as? [String: Any])?[key] as? NSNumber)?.int64Value
        }
        var s = SnapshotSignals()
        s.allSymbols = int(root["ingest"], "symbols")
        s.blocksShown = int(root["blocks"], "shown")
        s.blocksDecoded = int(root["blocks"], "decoded")
        s.resumedVerifiedBytes = int(root["throughput"], "resumed_verified_bytes")
        if let f = root["final_file"], !(f is NSNull) { s.finalFile = true }
        return s
    }
}

/// Règles du consentement (port de ReceiveConsent, SimpleReceiveLogic.kt).
enum ReceiveConsent {
    /// Au-delà de 100 Mio, la question ajoute que la réception peut prendre longtemps.
    static let largeBytes: UInt64 = 100 << 20

    /// Place qu'il faut pour recevoir un fichier : 2,5 fois le fichier + 64 Mio (règle du cœur).
    static func neededBytes(_ fileSize: UInt64) -> UInt64 {
        let f = fileSize
        let (a, o1) = f.addingReportingOverflow(f)
        let (b, o2) = a.addingReportingOverflow(f / 2)
        let (c, o3) = b.addingReportingOverflow(64 << 20)
        return (o1 || o2 || o3) ? UInt64.max : c
    }

    enum Decision: Equatable {
        /// « Recevoir ce fichier ? » : rien ne commence avant « Recevoir ».
        case ask
        /// Place insuffisante : message de place à la place de la question.
        case askSpace
        /// Fichier déjà accepté sur ce téléphone (session conservée) : repris sans question.
        case resume
        /// Refusé pendant cette ouverture de l'écran.
        case refused
    }

    /// `freeBytes` négatif : place inconnue (pas en cause).
    static func decide(fileSize: UInt64, freeBytes: Int64, resumable: Bool, refused: Bool) -> Decision {
        if refused { return .refused }
        if resumable { return .resume }
        if freeBytes >= 0 && neededBytes(fileSize) > UInt64(freeBytes) { return .askSpace }
        return .ask
    }
}

/// Question posée avant d'accepter un fichier.
struct AcceptQuestion: Equatable {
    let offer: RxOffer
    let decision: ReceiveConsent.Decision
    let freeBytes: Int64
}

enum ConsentAction: Equatable {
    case none
    /// Question devenue sans objet (fichier plus vu) : la retirer si c'est encore elle.
    case withdraw(String)
    case ask(AcceptQuestion)
    /// Confirmer sans question (fichier déjà accepté, ou session conservée reprise).
    case confirm(String)
}

/// Mémoire du consentement pour UNE ouverture de l'écran « Recevoir » (port de ConsentGate,
/// SimpleReceiveLogic.kt). Utilisée sur le fil principal seulement.
final class ConsentGate {
    static let maxRefused = 64
    /// Question gardée tant que son fichier a été vu depuis moins de ce délai (ms).
    static let graceMs: Int64 = 2_500
    /// Confirmation d'un fichier déjà accepté refaite au plus une fois par ce délai (ms).
    static let reconfirmMs: Int64 = 1_000

    private var refused: [String] = []
    private var accepted: String?
    private var confirmedAtMs = Int64.min / 2
    private var askedID: String?
    private var askedSeenMs: Int64 = 0

    /// Nouvelle ouverture de l'écran : refus oubliés.
    func newScreen() {
        refused.removeAll()
        newSession()
    }

    /// Nouvelle réception (« Réessayer ») : refus GARDÉS, accord et question à refaire.
    func newSession() {
        accepted = nil
        confirmedAtMs = Int64.min / 2
        askedID = nil
    }

    func isRefused(_ id: String) -> Bool { refused.contains(id) }
    var refusedIDs: Set<String> { Set(refused) }

    func accept(_ id: String, nowMs: Int64, confirmSent: Bool) {
        accepted = id
        confirmedAtMs = confirmSent ? nowMs : Int64.min / 2
        if askedID == id { askedID = nil }
    }

    func refuse(_ id: String) {
        if !refused.contains(id) {
            if refused.count >= ConsentGate.maxRefused { refused.removeFirst() }
            refused.append(id)
        }
        if accepted == id { accepted = nil }
        if askedID == id { askedID = nil }
    }

    func dismiss(_ id: String) {
        if askedID == id { askedID = nil }
    }

    /// `pending` : fichier en attente d'accord (nil : rien n'attend) ; `shown` : question affichée.
    func onAnnounced(pending: RxOffer?, shown: AcceptQuestion?, nowMs: Int64, freeBytes: () -> Int64) -> ConsentAction {
        if shown == nil { askedID = nil }
        let pid = pending?.id
        if let pid, pid == askedID { askedSeenMs = nowMs }
        if let pid, pid == accepted {
            if nowMs - confirmedAtMs < ConsentGate.reconfirmMs { return .none }
            confirmedAtMs = nowMs
            return .confirm(pid)
        }
        if let current = askedID {
            if pid == current || nowMs - askedSeenMs <= ConsentGate.graceMs { return .none }
            askedID = nil
            return decide(pending, nowMs: nowMs, freeBytes: freeBytes) ?? .withdraw(current)
        }
        return decide(pending, nowMs: nowMs, freeBytes: freeBytes) ?? .none
    }

    private func decide(_ pending: RxOffer?, nowMs: Int64, freeBytes: () -> Int64) -> ConsentAction? {
        guard let pending else { return nil }
        let id = pending.id
        let isRefused = refused.contains(id)
        let free: Int64 = (isRefused || pending.resumable) ? -1 : freeBytes()
        switch ReceiveConsent.decide(fileSize: pending.fileSize, freeBytes: free, resumable: pending.resumable, refused: isRefused) {
        case .refused:
            return nil
        case .resume:
            accepted = id
            confirmedAtMs = nowMs
            return .confirm(id)
        case let d:
            askedID = id
            askedSeenMs = nowMs
            return .ask(AcceptQuestion(offer: pending, decision: d, freeBytes: free))
        }
    }
}

/// Phase de l'écran « Recevoir ».
enum RxPhase: Equatable {
    case setup, opening, capture, finalizing, done
}

/// Étape montrée (port de SimpleRxStage).
enum SimpleRxStage: Equatable {
    case cameraNeeded, cameraRefused, noCamera, opening, searching, receiving, question, verifying,
         received, notVerified, cameraError, storageLow, failed
}

enum SimpleReceive {
    /// Délai sans fichier annoncé avant le conseil « Toujours rien ? » (ms).
    static let searchHintMs: Int64 = 15_000

    static func stage(phase: RxPhase, permissionGranted: Bool, permissionDenied: Bool, hasCamera: Bool,
                      busy: Bool, startError: Bool, state: RxState?, announced: Bool, question: Bool,
                      cameraError: Bool, passed: Bool?, acceptFailed: Bool = false) -> SimpleRxStage {
        switch phase {
        case .setup:
            if busy { return .opening }
            if !permissionGranted { return permissionDenied ? .cameraRefused : .cameraNeeded }
            if !hasCamera { return .noCamera }
            if startError { return .failed }
            return .opening
        case .opening:
            return .opening
        case .capture:
            if question { return .question }
            if state == .lowStorage { return .storageLow }
            if state == .error || acceptFailed { return .failed }
            if cameraError { return .cameraError }
            return announced ? .receiving : .searching
        case .finalizing:
            return .verifying
        case .done:
            return passed == true ? .received : .notVerified
        }
    }

    /// Un fichier est montré en réception : celui de la session, ou celui qui attend s'il n'attend
    /// pas l'accord et n'a pas été refusé.
    static func announced(hasSession: Bool, pendingID: String?, refused: Set<String>, awaitingConsent: Bool) -> Bool {
        if hasSession { return true }
        guard let pendingID else { return false }
        return !refused.contains(pendingID) && !awaitingConsent
    }

    /// Fichier publié, à finaliser : état COMPLETE, ou fichier publié alors qu'un autre fichier
    /// attend déjà l'accord (l'émetteur est passé au suivant).
    static func complete(state: RxState, finalFile: Bool) -> Bool {
        state == .complete || (finalFile && (state == .awaitConfirmation || state == .complete))
    }

    /// Place à comparer à la règle du cœur : la plus petite de la place libre et du budget de la
    /// session ouverte. Négatif : inconnu.
    static func spaceForConsent(freeNow: Int64, sessionBudget: Int64) -> Int64 {
        if freeNow < 0 { return sessionBudget }
        if sessionBudget < 0 { return freeNow }
        return min(freeNow, sessionBudget)
    }
}

/// Signal en langage courant pendant la réception.
enum RxSignal: Equatable {
    case ok, lost, far
}

struct MeterView: Equatable {
    let percent: Int
    let remainingSeconds: Int64?
    let signal: RxSignal
}

/// Progression en temps réel (port simplifié de ReceiveMeter.kt) : symboles utiles exacts de la
/// bibliothèque (vqrx_progress_info), plafonnée à 99 % et jamais en recul ; temps restant au
/// rythme récent s'il est stable ; signal perdu sans symbole remis depuis 3 s ; « rapprochez-vous »
/// si moins de la moitié des blocs montrés sont décodés.
final class ReceiveMeter {
    static let rateWindowMs: Int64 = 8_000
    static let minSpanMs: Int64 = 5_000
    static let stableRatio = 2.0
    static let lostMs: Int64 = 3_000
    static let blockWindowMs: Int64 = 5_000
    static let farMinBlocks: Int64 = 20

    private var fileKey: String?
    private var best = 0.0
    private var symbolSamples: [(Int64, Int64)] = []
    private var blockSamples: [(Int64, Int64, Int64)] = []
    private var lastAll: Int64 = -1
    private var lastAllAtMs: Int64 = 0

    func reset() {
        fileKey = nil
        best = 0
        symbolSamples.removeAll()
        blockSamples.removeAll()
        lastAll = -1
        lastAllAtMs = 0
    }

    static func fraction(verifiedBytes: UInt64, fileSize: UInt64, useful: UInt64, needed: UInt64) -> Double {
        let v = fileSize > 0 ? Double(verifiedBytes) / Double(fileSize) : 0
        let s = needed > 0 ? min(0.99, Double(useful) / Double(needed)) : 0
        return min(max(v, s), 0.99)
    }

    static func percent(_ fraction: Double) -> Int {
        min(max(Int(fraction * 100), 0), 99)
    }

    /// `fileKey` : identifiant du fichier en cours (nil : aucun).
    func update(nowMs: Int64, fileKey: String?, progress: RxProgress, signals: SnapshotSignals) -> MeterView {
        let all = signals.allSymbols ?? Int64(clamping: progress.symbolsUseful)
        if fileKey != self.fileKey {
            self.fileKey = fileKey
            best = 0
            symbolSamples.removeAll()
            blockSamples.removeAll()
            lastAll = all
            lastAllAtMs = nowMs
        }
        if all != lastAll {
            lastAll = all
            lastAllAtMs = nowMs
        }
        let f = ReceiveMeter.fraction(verifiedBytes: progress.verifiedBytes, fileSize: progress.fileSize,
                                      useful: progress.symbolsUseful, needed: progress.symbolsNeeded)
        if fileKey != nil && f > best { best = f }
        let collected = Int64(clamping: progress.symbolsUseful)
        let needed = Int64(clamping: progress.symbolsNeeded)
        symbolSamples.append((nowMs, collected))
        while symbolSamples.count > 2, nowMs - symbolSamples[0].0 > ReceiveMeter.rateWindowMs { symbolSamples.removeFirst() }
        if let shown = signals.blocksShown, let decoded = signals.blocksDecoded {
            blockSamples.append((nowMs, shown, decoded))
            while blockSamples.count > 2, nowMs - blockSamples[0].0 > ReceiveMeter.blockWindowMs { blockSamples.removeFirst() }
        }
        let complete = needed > 0 && collected >= needed
        let remaining: Int64? = (fileKey == nil || needed <= 0 || complete) ? nil : remainingSeconds(needed - collected)
        // Symboles réunis ne veut pas dire fichier reçu : si le bourrage connu n'a pas suffi, le cœur
        // continue de recevoir à 99 % (ADR 0022). Seuls les octets prouvés arrêtent la surveillance.
        let received = complete && progress.verifiedBytes >= progress.fileSize
        let signal: RxSignal
        if fileKey == nil || received {
            signal = .ok
        } else if nowMs - lastAllAtMs > ReceiveMeter.lostMs {
            signal = .lost
        } else if far() {
            signal = .far
        } else {
            signal = .ok
        }
        return MeterView(percent: ReceiveMeter.percent(best), remainingSeconds: remaining, signal: signal)
    }

    private func remainingSeconds(_ symbols: Int64) -> Int64? {
        guard let rate = stableRate(), rate > 0 else { return nil }
        return Int64((Double(symbols) / rate).rounded(.up))
    }

    private func stableRate() -> Double? {
        guard symbolSamples.count >= 3, let first = symbolSamples.first, let last = symbolSamples.last else { return nil }
        let span = last.0 - first.0
        if span < ReceiveMeter.minSpanMs { return nil }
        let midT = first.0 + span / 2
        guard let mid = symbolSamples.min(by: { abs($0.0 - midT) < abs($1.0 - midT) }) else { return nil }
        let d1 = mid.0 - first.0
        let d2 = last.0 - mid.0
        if d1 <= 0 || d2 <= 0 { return nil }
        let r1 = Double(mid.1 - first.1) * 1000 / Double(d1)
        let r2 = Double(last.1 - mid.1) * 1000 / Double(d2)
        if r1 <= 0 || r2 <= 0 { return nil }
        if max(r1, r2) / min(r1, r2) > ReceiveMeter.stableRatio { return nil }
        return Double(last.1 - first.1) * 1000 / Double(span)
    }

    private func far() -> Bool {
        guard blockSamples.count >= 2, let a = blockSamples.first, let b = blockSamples.last else { return false }
        let shown = b.1 - a.1
        let decoded = b.2 - a.2
        return shown >= ReceiveMeter.farMinBlocks && decoded * 2 < shown
    }
}

/// Cadre de visée posé sur l'image de la caméra : image `imageSize` montrée entière (aspect
/// conservé) dans une vue `viewSize`, cadre en retrait de 5 % du plus petit côté.
enum OverlayGeometry {
    static func imageRect(imageSize: CGSize, in viewSize: CGSize) -> CGRect {
        guard imageSize.width > 0, imageSize.height > 0, viewSize.width > 0, viewSize.height > 0 else { return .zero }
        let scale = min(viewSize.width / imageSize.width, viewSize.height / imageSize.height)
        let w = imageSize.width * scale
        let h = imageSize.height * scale
        return CGRect(x: (viewSize.width - w) / 2, y: (viewSize.height - h) / 2, width: w, height: h)
    }

    static func aimFrame(imageSize: CGSize, in viewSize: CGSize) -> CGRect {
        let r = imageRect(imageSize: imageSize, in: viewSize)
        if r.isEmpty { return .zero }
        let inset = min(r.width, r.height) * 0.05
        return r.insetBy(dx: inset, dy: inset)
    }
}

/// Nom libre dans un dossier : « photo.jpg », puis « photo (1).jpg », « photo (2).jpg »…
enum FileNames {
    static func candidate(_ name: String, index: Int) -> String {
        if index == 0 { return name }
        let ns = name as NSString
        let ext = ns.pathExtension
        let base = ns.deletingPathExtension
        if ext.isEmpty || base.isEmpty { return "\(name) (\(index))" }
        return "\(base) (\(index)).\(ext)"
    }

    /// Premier nom libre selon `exists`.
    static func unique(_ name: String, exists: (String) -> Bool) -> String {
        var i = 0
        while i < 10_000 {
            let c = candidate(name, index: i)
            if !exists(c) { return c }
            i += 1
        }
        return candidate(name, index: Int(Date().timeIntervalSince1970))
    }

    /// Longueur maximale du nom enregistré (octets UTF-8) : APFS admet 255, la marge laisse
    /// place à « (n) ».
    static let maxBytes = 240

    /// Nom sûr pour un dossier : le nom assaini de la bibliothèque, sans « / », sans points de
    /// tête (un nom caché serait invisible dans l'app Fichiers), au plus `maxBytes` octets
    /// (extension courte gardée) ; « fichier » s'il ne reste rien.
    static func safe(_ name: String) -> String {
        let cleaned = name.replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "\0", with: "")
        var trimmed = cleaned.trimmingCharacters(in: .whitespacesAndNewlines)
        while trimmed.hasPrefix(".") { trimmed.removeFirst() }
        trimmed = trimmed.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty { return "fichier" }
        if trimmed.utf8.count <= maxBytes { return trimmed }
        let ns = trimmed as NSString
        let ext = ns.pathExtension
        let keepExt = !ext.isEmpty && ext.utf8.count <= 16
        var base = keepExt ? ns.deletingPathExtension : trimmed
        let budget = maxBytes - (keepExt ? ext.utf8.count + 1 : 0)
        while base.utf8.count > budget { base.removeLast() }
        return keepExt ? "\(base).\(ext)" : base
    }
}
