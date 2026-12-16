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
/// (FastCameraPlan.kt : 3840 × 2160 à 30 i/s, luminance seule, pose 8 ms, ISO 110, mise au point
/// et balance des blancs verrouillées), avec repli 1920 × 1080 et repli d'exposition automatique.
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

/// Verrouillage de la mise au point, de la balance des blancs (et de l'exposition en repli) une
/// fois l'écran émetteur accroché, puis nouvelle mesure tant que rien n'arrive (port de
/// AeRemeter, FastCameraPlan.kt) :
/// - déverrouillé (mesure continue) : verrou dès que l'écran est vu (manifeste ou symboles qui
///   arrivent), après au moins `warmupMs` de mesure ;
/// - verrouillé : aucun symbole remis pendant le délai courant (5 s, puis 10, puis 20) → nouvelle
///   mesure ; le délai revient à 5 s au premier symbole ; jamais pendant une question posée.
final class LockPolicy {
    enum Action: Equatable {
        case none, lock, remeasure
    }

    static let warmupMs: Int64 = 1_500
    static let afterMs: Int64 = 5_000
    static let maxMs: Int64 = 20_000

    private(set) var locked = false
    private var measuringSinceMs: Int64?
    private var lastSymbols = Int64.min
    private var quietSinceMs: Int64 = 0
    private var delayMs = LockPolicy.afterMs

    /// Caméra (re)démarrée : mesure continue.
    func start(nowMs: Int64) {
        locked = false
        measuringSinceMs = nowMs
        lastSymbols = Int64.min
        delayMs = LockPolicy.afterMs
    }

    func stop() {
        locked = false
        measuringSinceMs = nil
    }

    func update(nowMs: Int64, screenSeen: Bool, symbols: Int64, questionShown: Bool) -> Action {
        guard let since = measuringSinceMs else { return .none }
        let moving = lastSymbols != Int64.min && symbols != lastSymbols
        if !locked {
            lastSymbols = symbols
            if (screenSeen || moving) && nowMs - since >= LockPolicy.warmupMs {
                locked = true
                quietSinceMs = nowMs
                return .lock
            }
            return .none
        }
        if moving {
            delayMs = LockPolicy.afterMs
            lastSymbols = symbols
            quietSinceMs = nowMs
            return .none
        }
        lastSymbols = symbols
        if questionShown {
            quietSinceMs = nowMs
            return .none
        }
        if nowMs - quietSinceMs < delayMs { return .none }
        delayMs = min(delayMs * 2, LockPolicy.maxMs)
        locked = false
        measuringSinceMs = nowMs
        return .remeasure
    }
}
