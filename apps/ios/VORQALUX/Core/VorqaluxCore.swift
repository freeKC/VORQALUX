import Foundation
import QuartzCore
import VorqaluxC

// Couche Swift sûre au-dessus de l'interface C de VORQALUX (crates/capi/include/vorqalux.h,
// EXPÉRIMENTALE ; ABI 3.2 au moins demandée). Règles suivies (en-tête, docs/adr/0018-abi-c-experimentale.md) :
// - poignées uint64_t opaques, jamais 0, détruites une seule fois par leur propriétaire Swift ;
// - structures à struct_size : zéro partout puis struct_size = taille vue par Swift (celle de C) ;
// - chaînes d'entrée en UTF-8 (pointeur + longueur), de sortie en deux temps (cap = 0, puis tampon) ;
// - dernier message d'erreur lu sur le MÊME fil, juste après l'erreur ;
// - fonctions BLOQUANTES (vqrx_open, vqrx_pause, vqrx_finalize, vqrx_destroy, vqtx_prepare_file,
//   vqtx_start, vqtx_finish_json, vqtx_destroy) jamais appelées sur le fil principal : les
//   appelants passent par une file de travail (voir ReceiveModel, SendModel, EmitterViewController).

/// Constantes de vorqalux.h recopiées : les macros à décalage (`1u << 0`) ne sont pas toutes
/// importées par Swift ; les valeurs sont stables (ADR 0018 : un code n'est jamais renuméroté).
enum VQ {
    static let abiMajor: UInt32 = 3
    /// 3.2 : l'application dépend de vqrx_classify_delivered (3.1), du sens nouveau de la progression
    /// et du site en minuscules (3.2) ; vorqalux.h, l. 71 à 80.
    static let abiMinor: UInt32 = 2

    static let ok: Int32 = 0
    static let noEvent: Int32 = 1
    static let skipped: Int32 = 3
    static let eInvalidHandle: Int32 = -1
    static let eInvalidArgument: Int32 = -2
    static let eBufferTooSmall: Int32 = -3
    static let ePaused: Int32 = -5
    static let eClosed: Int32 = -6
    static let eInternal: Int32 = -8
    static let eQueueFull: Int32 = -9
    static let eInvalidState: Int32 = -10
    static let eStoreInUse: Int32 = -11
    static let eIO: Int32 = -12
    static let eInvalidConfig: Int32 = -13
    static let eUnknownSession: Int32 = -14
    static let eFileTooLarge: Int32 = -15
    static let eInsufficientStorage: Int32 = -16
    static let eFinalHashMismatch: Int32 = -17
    static let eOutOfMemory: Int32 = -18
    static let eNotComplete: Int32 = -22
    static let eCancelled: Int32 = -28
    static let eEmission: Int32 = -29

    static let pixelY8: UInt32 = 1
    static let pixelRGBA8: UInt32 = 7

    static let consentManual: UInt32 = 0

    static let frameHasTimestamp: UInt32 = 1 << 0
    static let frameHasFrameNumber: UInt32 = 1 << 1
    static let frameHasDroppedBefore: UInt32 = 1 << 2

    static let offerResumable: UInt32 = 1 << 0

    static let progressHasSession: UInt32 = 1 << 0
    static let progressPaused: UInt32 = 1 << 1
    /// vqrx_finalize appelée, quelle qu'en soit l'issue : ne dit PAS que le fichier est reçu.
    static let progressFinished: UInt32 = 1 << 2

    static let resultPass: UInt32 = 1

    /// VQRX_DELIVERED_HEAD_BYTES (vorqalux.h, l. 327).
    static let deliveredHeadBytes = 65_537
}

/// Erreur rendue par la bibliothèque : code de la table unique, fonction appelée, message de la
/// dernière erreur du fil (en français, NON contractuel : on teste le code, pas le texte).
struct VQError: Error, CustomStringConvertible {
    let code: Int32
    let call: String
    let message: String

    var description: String {
        message.isEmpty ? "\(call) : code \(code)" : "\(call) : code \(code) : \(message)"
    }
}

/// Chaînes de sortie en deux temps (cap = 0 et tampon nul, puis tampon de la taille demandée ;
/// l'instantané peut grandir entre les deux appels : on recommence, au plus quatre fois).
enum CText {
    typealias Call = (UnsafeMutablePointer<CChar>?, Int, UnsafeMutablePointer<Int>) -> Int32

    static func read(_ call: Call) -> (status: Int32, text: String?) {
        var needed = 0
        var status = call(nil, 0, &needed)
        if status == VQ.ok { return (status, "") }
        for _ in 0..<4 {
            guard status == VQ.eBufferTooSmall, needed > 0 else { return (status, nil) }
            var buffer = [CChar](repeating: 0, count: needed)
            var again = 0
            status = buffer.withUnsafeMutableBufferPointer { call($0.baseAddress, $0.count, &again) }
            if status == VQ.ok { return (status, decode(buffer)) }
            needed = again
        }
        return (status, nil)
    }

    /// Octets UTF-8 jusqu'au premier zéro.
    static func decode(_ chars: [CChar]) -> String {
        let bytes = chars.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }
        return String(decoding: bytes, as: UTF8.self)
    }
}

/// 32 octets (identifiant de session, SHA-256) en texte hexadécimal minuscule.
enum Hex {
    static func string(_ data: Data) -> String {
        data.map { String(format: "%02x", $0) }.joined()
    }
}

/// Horloge MONOTONE de l'hôte, en nanosecondes : celle de CACurrentMediaTime (même base que les
/// instants de CADisplayLink et que les horodatages des images de la caméra).
enum HostClock {
    static func nowNs() -> UInt64 { ns(fromSeconds: CACurrentMediaTime()) }

    static func ns(fromSeconds s: CFTimeInterval) -> UInt64 {
        s <= 0 ? 0 : UInt64((s * 1_000_000_000).rounded())
    }
}

/// Identité de la bibliothèque liée (« Détails » de l'écran À propos). Appelle aussi les
/// fonctions que seuls les essais emploieraient sinon (versions d'ABI, identité JSON) : elles
/// restent ainsi liées dans l'application quelle que soit la configuration.
enum EngineInfo {
    static func lines() -> [String] {
        func abi(_ v: UInt32) -> String { "\(v >> 16).\(v & 0xFFFF)" }
        var out = ["ABI : réception \(abi(vqrx_abi_version())), émission \(abi(vqtx_abi_version()))"]
        if let rx = CText.read({ vqrx_engine_info_json($0, $1, $2) }).text { out.append(rx) }
        if let tx = CText.read({ vqtx_engine_info_json($0, $1, $2) }).text { out.append(tx) }
        return out
    }
}
