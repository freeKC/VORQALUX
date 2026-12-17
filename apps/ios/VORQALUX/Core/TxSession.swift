import Foundation
import VorqaluxC

/// Fichier préparé (vqtx_prepared).
struct TxPrepared: Equatable {
    let chunkCount: UInt32
    let fileSize: UInt64
    let prepareMs: UInt64
    let fileSHA256: Data
    let sessionID: Data
}

/// Zone d'émission dont dispose l'application (pixels PHYSIQUES, marges déjà déduites).
struct TxSurface: Equatable {
    var width: UInt32
    var height: UInt32
    /// Cadence MESURÉE des rafraîchissements.
    var refreshHz: Double
    /// Fréquence annoncée par l'écran (UIScreen.maximumFramesPerSecond), 0 si inconnue.
    var modeHz: Double
    var label: String
}

/// Trame décidée par la bibliothèque (vqtx_start_info).
struct TxStartInfo: Equatable {
    let frameWidth: Int
    let frameHeight: Int
    let originX: Int
    let originY: Int
    let hold: UInt32
    let module: UInt32
    let refreshHz: Double
    let stateMsEffective: Double
}

/// Issue de vqtx_stage (énumération ouverte : une valeur inconnue est `.other`).
enum TxStage: Equatable {
    case notReady, staged, ended, stopped, busy, other(UInt32)

    init(code: UInt32) {
        switch code {
        case 0: self = .notReady
        case 1: self = .staged
        case 2: self = .ended
        case 3: self = .stopped
        case 4: self = .busy
        default: self = .other(code)
        }
    }
}

/// Décision de vqtx_on_vsync (énumération ouverte).
enum TxVsync: Equatable {
    case keep, show, finished, stopped, underflow, notStarted, other(UInt32)

    init(code: UInt32) {
        switch code {
        case 0: self = .keep
        case 1: self = .show
        case 2: self = .finished
        case 3: self = .stopped
        case 4: self = .underflow
        case 5: self = .notStarted
        default: self = .other(code)
        }
    }
}

/// Une émission (poignée vqtx_sender), modèle « tiré » par l'hôte : vqtx_stage écrit l'état
/// suivant dans un tampon de l'application (fil de travail), vqtx_commit le rend montrable,
/// vqtx_on_vsync dit à chaque rafraîchissement s'il faut l'afficher ; vqtx_halt arrête TOUT DE
/// SUITE depuis n'importe quel fil. `prepareFile`, `start`, `finishJSON` et `destroy` sont
/// BLOQUANTES.
final class TxSession: @unchecked Sendable {
    private let lock = NSLock()
    private var handle: vqtx_sender

    private init(handle: vqtx_sender) {
        self.handle = handle
    }

    deinit {
        let h = takeHandle()
        if h != 0 {
            _ = vqtx_halt(h)
            _ = vqtx_destroy(h)
        }
    }

    private func current() -> vqtx_sender {
        lock.lock()
        defer { lock.unlock() }
        return handle
    }

    private func takeHandle() -> vqtx_sender {
        lock.lock()
        defer { lock.unlock() }
        let h = handle
        handle = 0
        return h
    }

    static func fail(_ call: String, _ status: Int32) -> VQError {
        let m = CText.read { vqtx_last_error_message($0, $1, $2) }
        return VQError(code: status, call: call, message: m.text ?? "")
    }

    static func checkABI() throws {
        let s = vqtx_check_abi(VQ.abiMajor, VQ.abiMinor)
        if s != VQ.ok { throw fail("vqtx_check_abi", s) }
    }

    /// Ancre l'horloge de la bibliothèque sur l'horloge monotone de l'application (une fois par
    /// processus, avant la première émission ; ensuite sans effet, la première ancre est gardée).
    static func anchorClock() {
        _ = vqtx_set_clock_anchor(HostClock.nowNs())
    }

    static func create() throws -> TxSession {
        var h: vqtx_sender = 0
        let s = vqtx_create(&h)
        guard s == VQ.ok, h != 0 else { throw fail("vqtx_create", s) }
        return TxSession(handle: h)
    }

    /// Prépare un fichier (BLOQUANTE : lecture et empreintes). Le fichier ne doit plus changer
    /// pendant l'émission.
    func prepareFile(path: String) throws -> TxPrepared {
        var out = vqtx_prepared()
        out.struct_size = UInt32(MemoryLayout<vqtx_prepared>.stride)
        let h = current()
        let s: Int32 = path.withCString { p in vqtx_prepare_file(h, p, path.utf8.count, &out) }
        guard s == VQ.ok else { throw TxSession.fail("vqtx_prepare_file", s) }
        return TxPrepared(
            chunkCount: out.chunk_count, fileSize: out.file_size, prepareMs: out.prepare_ms,
            fileSHA256: withUnsafeBytes(of: out.file_sha256) { Data($0) },
            sessionID: withUnsafeBytes(of: out.session_id) { Data($0) }
        )
    }

    /// Progression de la préparation (octets lus, total) ; nil si la bibliothèque refuse.
    func prepareProgress() -> (done: UInt64, total: UInt64)? {
        var done: UInt64 = 0
        var total: UInt64 = 0
        let s = vqtx_prepare_progress(current(), &done, &total)
        return s == VQ.ok ? (done, total) : nil
    }

    /// Annule une préparation en cours (depuis un autre fil).
    func cancel() {
        _ = vqtx_cancel(current())
    }

    /// Appelle `body` avec une vqtx_surface valide pendant l'appel (libellé emprunté).
    private static func withSurface<T>(_ surface: TxSurface, _ body: (UnsafePointer<vqtx_surface>) -> T) -> T {
        var s = vqtx_surface()
        s.struct_size = UInt32(MemoryLayout<vqtx_surface>.stride)
        s.width = surface.width
        s.height = surface.height
        s.reserved = 0
        s.refresh_hz = surface.refreshHz
        s.mode_hz = surface.modeHz
        return surface.label.withCString { p in
            s.label = p
            s.label_len = surface.label.utf8.count
            return withUnsafePointer(to: &s) { body($0) }
        }
    }

    /// Trame qui serait émise dans `surface` (JSON : ok, error, fit), sans poignée.
    static func previewJSON(settings: String, surface: TxSurface) throws -> String {
        let r: (status: Int32, text: String?) = settings.withCString { sp in
            withSurface(surface) { sf in
                CText.read { vqtx_preview_json(sp, settings.utf8.count, sf, $0, $1, $2) }
            }
        }
        guard r.status == VQ.ok, let text = r.text else { throw fail("vqtx_preview_json", r.status) }
        return text
    }

    /// Démarre l'émission dans `surface` (BLOQUANTE). Aucun journal d'émission n'est écrit.
    func start(settings: String, surface: TxSurface) throws -> TxStartInfo {
        var out = vqtx_start_info()
        out.struct_size = UInt32(MemoryLayout<vqtx_start_info>.stride)
        let h = current()
        let s: Int32 = settings.withCString { sp in
            TxSession.withSurface(surface) { sf in
                vqtx_start(h, sp, settings.utf8.count, sf, nil, 0, &out)
            }
        }
        guard s == VQ.ok else { throw TxSession.fail("vqtx_start", s) }
        return TxStartInfo(
            frameWidth: Int(out.frame_width), frameHeight: Int(out.frame_height),
            originX: Int(out.origin_x), originY: Int(out.origin_y), hold: out.hold, module: out.module,
            refreshHz: out.refresh_hz, stateMsEffective: out.state_ms_effective
        )
    }

    /// Réponse complète du démarrage (JSON).
    func startJSON() -> String? {
        let h = current()
        let r = CText.read { vqtx_start_json(h, $0, $1, $2) }
        return r.status == VQ.ok ? r.text : nil
    }

    /// Écrit l'état suivant dans `pixels` (`length` octets, `format` VQ.pixelY8 ou VQ.pixelRGBA8),
    /// sans le rendre montrable ; attend au plus `timeoutMs`. Fil de travail seulement.
    func stage(into pixels: UnsafeMutableRawPointer, length: Int, format: UInt32, timeoutMs: UInt32) throws -> TxStage {
        var outcome: UInt32 = 0
        let bytes = pixels.bindMemory(to: UInt8.self, capacity: length)
        let s = vqtx_stage(current(), bytes, length, format, timeoutMs, &outcome)
        guard s == VQ.ok else { throw TxSession.fail("vqtx_stage", s) }
        return TxStage(code: outcome)
    }

    /// L'image écrite par `stage` devient montrable ; faux si rien n'était réservé ou si
    /// l'émission est arrêtée.
    func commit() throws -> Bool {
        var committed: UInt32 = 0
        let s = vqtx_commit(current(), &committed)
        guard s == VQ.ok else { throw TxSession.fail("vqtx_commit", s) }
        return committed != 0
    }

    /// Un rafraîchissement, synchronisation verticale à `tNs` (horloge de HostClock).
    func onVsync(tNs: UInt64) throws -> TxVsync {
        var action: UInt32 = 0
        let s = vqtx_on_vsync(current(), tNs, &action)
        guard s == VQ.ok else { throw TxSession.fail("vqtx_on_vsync", s) }
        return TxVsync(code: action)
    }

    /// Arrêt IMMÉDIAT et définitif, depuis n'importe quel fil.
    func halt() {
        _ = vqtx_halt(current())
    }

    /// Bilan JSON (BLOQUANTE ; arrête l'émission si ce n'est fait, attend le pré-calcul).
    func finishJSON(stoppedBy: String) -> String? {
        let h = current()
        let r: (status: Int32, text: String?) = stoppedBy.withCString { p in
            CText.read { vqtx_finish_json(h, p, stoppedBy.utf8.count, $0, $1, $2) }
        }
        return r.status == VQ.ok ? r.text : nil
    }

    /// Fermeture (BLOQUANTE). Sans effet la seconde fois.
    func destroy() {
        let h = takeHandle()
        if h != 0 {
            _ = vqtx_halt(h)
            _ = vqtx_destroy(h)
        }
    }
}
