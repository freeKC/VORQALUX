import Foundation

/// Réglages de l'émission du parcours simple : ceux de l'émetteur Android, sans format nouveau
/// (crates/vorqalux-tx/src/runtime/host/settings.rs : programme DEFAULT_PROGRAM, module 20,
/// 50 ms par état, carrousel continu ; la règle partagée fit_surface de la bibliothèque décide
/// la trame dans la zone). Les champs sont envoyés explicitement, comme sur Android.
enum TxDefaults {
    static let program = "c2:3x4,c2:2x3,c4:3x4,c6:0x5"
    static let module = 20
    static let stateMs = 50.0
    /// Marge autour de la zone sûre de l'écran (pixels physiques), comme Android.
    static let marginPx = 8

    static var settingsJSON: String {
        "{\"program\":\"\(program)\",\"module\":\(module),\"state_ms\":50.0,\"looped\":true}"
    }
}

/// Zone d'émission en pixels de l'image affichée (drawable), origine en haut à gauche.
struct EmitZone: Equatable {
    let x: Int
    let y: Int
    let width: Int
    let height: Int
}

enum EmitGeometry {
    /// Zone sûre (habillage déduit : encoche, coins arrondis, barre d'accueil) moins la marge, en
    /// pixels : `scale` = UIScreen.nativeScale ; arrondis vers l'intérieur. Nil si trop petite.
    static func zone(boundsWidth: Double, boundsHeight: Double, safeTop: Double, safeLeft: Double,
                     safeBottom: Double, safeRight: Double, scale: Double, marginPx: Int = TxDefaults.marginPx) -> EmitZone? {
        guard scale > 0, boundsWidth > 0, boundsHeight > 0 else { return nil }
        let drawW = Int((boundsWidth * scale).rounded())
        let drawH = Int((boundsHeight * scale).rounded())
        let x0 = Int((safeLeft * scale).rounded(.up)) + marginPx
        let y0 = Int((safeTop * scale).rounded(.up)) + marginPx
        let x1 = drawW - Int((safeRight * scale).rounded(.up)) - marginPx
        let y1 = drawH - Int((safeBottom * scale).rounded(.up)) - marginPx
        guard x1 - x0 >= 64, y1 - y0 >= 64 else { return nil }
        return EmitZone(x: x0, y: y0, width: x1 - x0, height: y1 - y0)
    }

    /// Cadence mesurée (Hz) : inverse de la médiane des intervalles entre rafraîchissements (s).
    /// Nil s'il y a moins de 20 intervalles ou si la valeur sort de 20 à 240 Hz.
    static func refreshHz(intervals: [Double]) -> Double? {
        let v = intervals.filter { $0 > 0 && $0.isFinite }.sorted()
        guard v.count >= 20 else { return nil }
        let median = v.count % 2 == 1 ? v[v.count / 2] : (v[v.count / 2 - 1] + v[v.count / 2]) / 2
        let hz = 1 / median
        return (20...240).contains(hz) ? hz : nil
    }
}

/// Format de transport (même calcul que VqFormat.kt) : chunks de 256 Kio, symboles de 256 octets.
enum VqFormat {
    static let chunkSize: Int64 = 262_144
    static let symbolSize: Int64 = 256

    static func chunkCount(_ fileSize: Int64) -> Int64 {
        max(1, (max(fileSize, 0) + chunkSize - 1) / chunkSize)
    }

    static func merkleDepth(_ chunks: Int64) -> Int64 {
        chunks <= 1 ? 0 : Int64(64 - (chunks - 1).leadingZeroBitCount)
    }

    static func symbolsPerChunk(_ chunks: Int64) -> Int64 {
        let f = chunkSize + 32 * merkleDepth(chunks)
        return (f + symbolSize - 1) / symbolSize
    }

    static func neededSymbols(forSize fileSize: Int64) -> Int64 {
        let c = chunkCount(fileSize)
        return c * symbolsPerChunk(c)
    }
}

enum SendEstimate {
    /// Durée estimée (s), un MINIMUM : symboles nécessaires × 256 octets ÷ débit net de la trame.
    static func seconds(fileSize: Int64?, netKioS: Double?) -> Int64? {
        guard let fileSize, fileSize >= 0, let netKioS, netKioS.isFinite, netKioS > 0 else { return nil }
        let bytes = Double(VqFormat.neededSymbols(forSize: fileSize) * VqFormat.symbolSize)
        return max(1, Int64((bytes / (netKioS * 1024)).rounded(.up)))
    }

    /// `fit.net_kio_s` d'une réponse de vqtx_preview_json ou de vqtx_start_json.
    static func netKioS(fromJSON json: String?) -> Double? {
        guard let json, let data = json.data(using: .utf8),
              let root = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let fit = root["fit"] as? [String: Any] else { return nil }
        return (fit["net_kio_s"] as? NSNumber)?.doubleValue
    }

    /// Une prévisualisation refusée (`ok` faux) : motif, sinon nil.
    static func refusal(fromJSON json: String?) -> String? {
        guard let json, let data = json.data(using: .utf8),
              let root = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] else { return nil }
        if (root["ok"] as? NSNumber)?.boolValue == false { return (root["error"] as? String) ?? "refus" }
        return nil
    }
}

/// Avertissement de scintillement validé UNE fois par appareil (« J'ai compris ») ; ensuite
/// compte à rebours de 2 s que « Annuler » interrompt (port de ZeroTap, AutoStart.kt).
enum ZeroTap {
    enum Step: Equatable {
        case safetyScreen, countdown, manual
    }

    static let countdownSeconds = 2

    static func step(consent: Bool, interrupted: Bool) -> Step {
        if !consent { return .safetyScreen }
        return interrupted ? .manual : .countdown
    }
}

/// Pourquoi l'émission s'est arrêtée, et le conseil à montrer.
enum SendStop: Equatable {
    /// Toucher de l'écran : arrêt voulu, aucun conseil.
    case touched
    /// Application quittée, notification, appel, mise en veille.
    case interrupted
    /// Rotation ou changement de la zone pendant l'envoi.
    case changed
    /// Passage à l'horizontale impossible.
    case orientation
    /// Zone refusée par la bibliothèque, ou trop petite.
    case tooSmall
    /// Production finie (émission en un tour ; jamais avec le carrousel continu).
    case finished
    case failed

    var adviceKey: String? {
        switch self {
        case .touched, .finished: return nil
        case .interrupted: return "send.advice.interrupted"
        case .changed: return "send.advice.changed"
        case .orientation: return "send.advice.orientation"
        case .tooSmall: return "send.advice.too_small"
        case .failed: return "send.advice.other"
        }
    }

    /// Texte court pour le bilan de la bibliothèque (champ stopped_by).
    var label: String {
        switch self {
        case .touched: return "toucher de l'écran"
        case .interrupted: return "application interrompue"
        case .changed: return "affichage changé"
        case .orientation: return "orientation refusée"
        case .tooSmall: return "zone refusée"
        case .finished: return "fin de production"
        case .failed: return "erreur"
        }
    }
}

/// Conseil après un échec de préparation (codes de la table unique).
enum PrepareTrouble {
    static func adviceKey(code: Int32) -> String? {
        switch code {
        case VQ.eCancelled: return nil
        case VQ.eInsufficientStorage, VQ.eOutOfMemory: return "send.advice.space"
        case VQ.eIO, VQ.eFileTooLarge, VQ.eInvalidArgument: return "send.advice.file"
        default: return "send.advice.other"
        }
    }
}
