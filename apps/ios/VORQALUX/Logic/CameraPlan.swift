import Foundation

/// Format proposé par la caméra, recopié d'AVCaptureDevice.Format (aucune dépendance à
/// AVFoundation ici : choix testé en XCTest sans caméra).
struct CameraFormatInfo: Equatable {
    let index: Int
    let width: Int32
    let height: Int32
    /// Code FourCC du format de pixels (« 420f », « 420v »…).
    let pixelFormat: UInt32
    let minFps: Double
    let maxFps: Double
    let binned: Bool
    let minISO: Float
    let maxISO: Float
    let minExposureNs: Int64
    let maxExposureNs: Int64
}

/// Exposition demandée à la caméra.
enum ExposurePlan: Equatable {
    /// Pose et ISO imposés (mode personnalisé d'AVCaptureDevice).
    case manual(durationNs: Int64, iso: Float)
    /// Repli : exposition automatique biaisée de `biasEV` IL, puis verrouillée.
    case automatic(biasEV: Float)
}

/// Plan de capture du parcours « Recevoir » : mêmes choix que l'application Android
/// (FastCameraPlan.kt : 3840 × 2160 à 30 i/s, luminance seule, pose 8 ms, ISO 110), avec repli
/// 1920 × 1080 et repli d'exposition automatique. Mise au point : voir LockPolicy et FocusSearch.
struct CameraPlan: Equatable {
    let format: CameraFormatInfo
    let fps: Double
    let exposure: ExposurePlan
    var frameDurationNs: Int64 { Int64((1_000_000_000 / fps).rounded()) }
}

enum CameraPlanner {
    /// kCVPixelFormatType_420YpCbCr8BiPlanarFullRange (« 420f ») et VideoRange (« 420v »).
    static let fullRange: UInt32 = 0x3432_3066
    static let videoRange: UInt32 = 0x3432_3076
    static let sizes: [(Int32, Int32)] = [(3840, 2160), (1920, 1080)]
    static let fps = 30.0
    static let exposureNs: Int64 = 8_000_000
    static let iso: Float = 110
    /// Biais du repli (IL) : l'écran émetteur est plus lumineux que la scène ; −2 IL raccourcit la
    /// pose et évite l'écrêtage des cellules claires (même valeur qu'Android, à confirmer par mesure).
    static let fallbackBiasEV: Float = -2

    /// Format retenu : 3840 × 2160 sinon 1920 × 1080, bi-planaire 420, 30 i/s permis ; à égalité,
    /// pleine dynamique, non regroupé (binning), cadence maximale la plus basse.
    static func chooseFormat(_ formats: [CameraFormatInfo]) -> CameraFormatInfo? {
        for (w, h) in sizes {
            let usable = formats.filter {
                $0.width == w && $0.height == h
                    && ($0.pixelFormat == fullRange || $0.pixelFormat == videoRange)
                    && $0.maxFps >= fps - 0.01 && $0.minFps <= fps + 0.01
            }
            if let best = usable.min(by: better) { return best }
        }
        return nil
    }

    private static func better(_ a: CameraFormatInfo, _ b: CameraFormatInfo) -> Bool {
        let fa = a.pixelFormat == fullRange
        let fb = b.pixelFormat == fullRange
        if fa != fb { return fa }
        if a.binned != b.binned { return !a.binned }
        if a.maxFps != b.maxFps { return a.maxFps < b.maxFps }
        return a.index < b.index
    }

    /// Pose et ISO bornés aux plages annoncées (et la pose à la durée d'image) si le mode
    /// personnalisé existe ; sinon exposition automatique biaisée, bornée à la plage du biais.
    static func exposure(for f: CameraFormatInfo, customSupported: Bool, minBiasEV: Float, maxBiasEV: Float,
                         frameDurationNs: Int64) -> ExposurePlan {
        if customSupported && f.maxExposureNs > 0 && f.maxISO > 0 {
            var d = min(max(exposureNs, f.minExposureNs), f.maxExposureNs)
            d = min(d, frameDurationNs)
            let i = min(max(iso, f.minISO), f.maxISO)
            return .manual(durationNs: d, iso: i)
        }
        let bias = min(max(fallbackBiasEV, minBiasEV), maxBiasEV)
        return .automatic(biasEV: bias)
    }

    static func plan(formats: [CameraFormatInfo], customSupported: Bool, minBiasEV: Float, maxBiasEV: Float) -> CameraPlan? {
        guard let f = chooseFormat(formats) else { return nil }
        let frame = Int64((1_000_000_000 / fps).rounded())
        return CameraPlan(format: f, fps: fps,
                          exposure: exposure(for: f, customSupported: customSupported, minBiasEV: minBiasEV,
                                             maxBiasEV: maxBiasEV, frameDurationNs: frame))
    }
}

/// Suivi de la capture : quand verrouiller les couleurs (balance des blancs et, en repli, exposition),
/// quand demander une recherche de la mise au point. La mise au point elle-même n'est jamais laissée
/// verrouillée (FocusSearch) : le téléphone est tenu à la main, et un point figé reste flou dès que la
/// distance change (essai du 24 décembre 2026 sur iPhone). Preuve employée : le compteur de symboles qui
/// augmente ; l'état affiché, lui, reste « écran vu » après un seul symbole décodé.
/// - couleurs verrouillées quand un symbole NOUVEAU arrive, optique au repos, après `warmupMs` de mesure ;
///   relâchées, seules, après `releaseMs` sans symbole ;
/// - recherche demandée après `refocusMs` sans symbole, puis `refocusMs` après la FIN de la précédente
///   (retour au mode continu) : le mode continu a ce temps entier pour converger. Jamais pendant une
///   question. Si l'optique bouge déjà, on lui laisse `lensWaitMs`, une seule fois.
final class LockPolicy {
    enum Action: Equatable {
        /// `lock` et `release` : couleurs seulement. `refocus` : recherche de la mise au point seulement.
        case none, lock, release, refocus
    }

    static let warmupMs: Int64 = 1_500
    static let releaseMs: Int64 = 1_500
    static let refocusMs: Int64 = 3_000
    static let lensWaitMs: Int64 = 1_000

    /// Couleurs verrouillées.
    private(set) var locked = false
    /// Recherches demandées depuis le démarrage de la caméra (« Détails »).
    private(set) var refocuses = 0
    private var measuringSinceMs: Int64?
    private var lastSymbols: Int64?
    private var lastArrivalMs: Int64 = 0
    private var refocusAtMs: Int64 = 0
    private var waitedForLens = false
    /// Recherche demandée ou vue en cours au sondage précédent.
    private var wasSearching = false

    /// Caméra (re)démarrée : tout est en mesure continue.
    func start(nowMs: Int64) {
        locked = false
        refocuses = 0
        measuringSinceMs = nowMs
        lastSymbols = nil
        lastArrivalMs = nowMs
        wasSearching = false
        postponeRefocus(nowMs)
    }

    func stop() {
        locked = false
        measuringSinceMs = nil
    }

    /// `symbols` : compteur des symboles remis (nil : inconnu à ce sondage, ni arrivée ni remise à zéro) ;
    /// `lensMoving` : l'optique bouge ; `searching` : la caméra n'est pas (encore) revenue au mode continu.
    func update(nowMs: Int64, symbols: Int64?, lensMoving: Bool, searching: Bool, questionShown: Bool) -> Action {
        guard let since = measuringSinceMs else { return .none }
        let arrived = countArrival(symbols)
        if arrived { lastArrivalMs = nowMs }
        // Le délai court depuis le premier sondage où la recherche n'est plus en cours.
        if arrived || questionShown || searching || wasSearching { postponeRefocus(nowMs) }
        wasSearching = searching
        if locked {
            if nowMs - lastArrivalMs < LockPolicy.releaseMs { return .none }
            locked = false
            measuringSinceMs = nowMs
            return .release
        }
        if arrived {
            if lensMoving || nowMs - since < LockPolicy.warmupMs { return .none }
            locked = true
            return .lock
        }
        if nowMs < refocusAtMs { return .none }
        if lensMoving && !waitedForLens {
            waitedForLens = true
            refocusAtMs = nowMs + LockPolicy.lensWaitMs
            return .none
        }
        refocuses += 1
        wasSearching = true
        return .refocus
    }

    private func countArrival(_ symbols: Int64?) -> Bool {
        guard let count = symbols else { return false }
        defer { lastSymbols = count }
        guard let last = lastSymbols else { return false }
        return count > last
    }

    private func postponeRefocus(_ nowMs: Int64) {
        refocusAtMs = nowMs + LockPolicy.refocusMs
        waitedForLens = false
    }
}

/// Recherche unique de la mise au point, puis retour au mode continu. Le mode « autoFocus » d'iOS fait
/// UNE recherche puis verrouille : le retour est décidé ici, à chaque contrôle (tous les `checkMs`
/// pendant toute la capture), d'après le mode et l'activité lus sur la caméra, jamais d'après un
/// événement qui pourrait manquer.
final class FocusSearch {
    /// Mode lu sur la caméra : continu, recherche unique, verrouillé (ou inconnu).
    enum Mode: Equatable {
        case continuous, single, locked
    }

    static let checkMs = 250
    /// L'optique peut n'être vue en mouvement qu'un peu après la demande : pas de fin avant ce délai,
    /// sauf si la caméra dit elle-même le point verrouillé.
    static let minMs: Int64 = 500
    /// Recherche qui ne finit pas (écran qui clignote) : retour au mode continu quand même.
    static let maxMs: Int64 = 2_500

    private var startedMs: Int64?

    /// Caméra démarrée ou arrêtée : aucune recherche en cours.
    func reset() { startedMs = nil }

    /// Une recherche peut commencer : jamais par-dessus une recherche en cours.
    func begin(nowMs: Int64) -> Bool {
        if startedMs != nil { return false }
        startedMs = nowMs
        return true
    }

    /// Vrai s'il faut reposer le mode continu : recherche finie ou trop longue, ou point trouvé verrouillé
    /// sans recherche en cours. Redit vrai au contrôle suivant si le mode n'a pas pu être reposé.
    func shouldResume(nowMs: Int64, mode: Mode, adjusting: Bool) -> Bool {
        guard let started = startedMs else {
            if mode == .single && adjusting {
                // Recherche que cette classe n'a pas comptée : suivie, donc bornée, comme les autres.
                startedMs = nowMs
                return false
            }
            return mode != .continuous
        }
        let elapsed = nowMs - started
        if mode == .continuous {
            if elapsed >= FocusSearch.minMs { startedMs = nil }
            return false
        }
        let ended = !adjusting && (mode == .locked || elapsed >= FocusSearch.minMs)
        if !ended && elapsed < FocusSearch.maxMs { return false }
        startedMs = nil
        return true
    }
}
