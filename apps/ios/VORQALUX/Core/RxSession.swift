import Foundation
import VorqaluxC

/// Fichier offert par l'émetteur, en attente d'accord (vqrx_offer).
struct RxOffer: Equatable {
    let sessionID: Data
    let fileSHA256: Data
    let fileSize: UInt64
    let chunkCount: UInt32
    /// Nom ASSAINI donné par la bibliothèque (jamais un chemin), coupé à 255 octets au plus.
    let name: String
    /// Le nom complet dépasse 255 octets : `name` en est le début.
    let nameTruncated: Bool
    /// Session de ce magasin déjà acceptée puis interrompue (VQRX_OFFER_RESUMABLE).
    let resumable: Bool

    var id: String { Hex.string(sessionID) }
}

/// Progression (vqrx_progress_info). Fichier reçu et vérifié : état COMPLETE (`rxState`), jamais
/// l'égalité de `symbolsUseful` et `symbolsNeeded`.
struct RxProgress: Equatable {
    var state: UInt32 = 0
    var flags: UInt32 = 0
    var chunkCount: UInt32 = 0
    var chunksVerified: UInt32 = 0
    var fileSize: UInt64 = 0
    var verifiedBytes: UInt64 = 0
    var symbolsNeeded: UInt64 = 0
    var symbolsUseful: UInt64 = 0
    var framesSubmitted: UInt64 = 0
    var framesAccepted: UInt64 = 0
    var framesProcessed: UInt64 = 0

    var hasSession: Bool { flags & VQ.progressHasSession != 0 }
    var rxState: RxState { RxState(code: state) }
}

/// Issue de la finalisation (vqrx_result).
struct RxResult: Equatable {
    let status: UInt32
    let fileSize: UInt64
    /// SHA-256 relu sur disque (PASS), sinon zéros.
    let sha256: Data
    let sessionID: Data

    var passed: Bool { status == VQ.resultPass }
}

/// Une réception (poignée vqrx_receiver). Toutes les fonctions sont sûres entre fils ;
/// `open`, `pause`, `finalize` et `destroy` sont BLOQUANTES (jamais sur le fil principal).
/// La poignée est détruite une seule fois, par `destroy` (ou à la libération de l'objet).
final class RxSession: @unchecked Sendable {
    private let lock = NSLock()
    private var handle: vqrx_receiver

    private init(handle: vqrx_receiver) {
        self.handle = handle
    }

    deinit {
        // Filet : l'appelant détruit normalement la poignée lui-même, hors du fil principal.
        let h = takeHandle()
        if h != 0 { _ = vqrx_destroy(h) }
    }

    private func current() -> vqrx_receiver {
        lock.lock()
        defer { lock.unlock() }
        return handle
    }

    private func takeHandle() -> vqrx_receiver {
        lock.lock()
        defer { lock.unlock() }
        let h = handle
        handle = 0
        return h
    }

    static func fail(_ call: String, _ status: Int32) -> VQError {
        let m = CText.read { vqrx_last_error_message($0, $1, $2) }
        return VQError(code: status, call: call, message: m.text ?? "")
    }

    /// En-tête et bibliothèque de la même ABI (à appeler au chargement).
    static func checkABI() throws {
        let s = vqrx_check_abi(VQ.abiMajor, VQ.abiMinor)
        if s != VQ.ok { throw fail("vqrx_check_abi", s) }
    }

    /// Ouvre le magasin `storageRoot` et démarre la réception (BLOQUANTE). Accord MANUEL :
    /// rien d'un fichier offert n'est écrit avant `confirm`.
    /// `advancedJSON` : réglages avancés de la session (essais seulement ; nil dans l'application).
    static func open(storageRoot: String, diskBudget: UInt64, advancedJSON: String? = nil) throws -> RxSession {
        var cfg = vqrx_config()
        cfg.struct_size = UInt32(MemoryLayout<vqrx_config>.stride)
        cfg.consent = VQ.consentManual
        cfg.disk_budget = max(diskBudget, 1)
        cfg.max_file_size = 0
        var h: vqrx_receiver = 0
        let advanced = advancedJSON ?? ""
        let s: Int32 = storageRoot.withCString { p in
            advanced.withCString { a in
                cfg.storage_root = p
                cfg.storage_root_len = storageRoot.utf8.count
                if !advanced.isEmpty {
                    cfg.advanced_json = a
                    cfg.advanced_json_len = advanced.utf8.count
                }
                return vqrx_open(&cfg, &h)
            }
        }
        guard s == VQ.ok, h != 0 else { throw fail("vqrx_open", s) }
        return RxSession(handle: h)
    }

    /// Soumet le plan Y d'une image (copié, jamais attendu) ; rend le code : VQ_OK, VQ_SKIPPED,
    /// VQ_E_QUEUE_FULL (image perdue, comptée, non fatale), VQ_E_PAUSED ou une erreur. Appelé
    /// depuis le fil de la caméra.
    func submit(y: UnsafePointer<UInt8>, length: Int, width: Int, height: Int, rowStride: Int,
                timestampNs: Int64, frameNumber: UInt64, droppedBefore: UInt64) -> Int32 {
        let h = current()
        if h == 0 { return VQ.eInvalidHandle }
        var f = vqrx_frame()
        f.struct_size = UInt32(MemoryLayout<vqrx_frame>.stride)
        f.present = VQ.frameHasTimestamp | VQ.frameHasFrameNumber | VQ.frameHasDroppedBefore
        f.width = UInt32(width)
        f.height = UInt32(height)
        f.pixel_format = VQ.pixelY8
        f.row_stride = UInt32(rowStride)
        f.data = y
        f.len = length
        f.timestamp_ns = timestampNs
        f.frame_number = frameNumber
        f.dropped_before = droppedBefore
        return vqrx_submit_frame(h, &f)
    }

    func pendingOffer() throws -> RxOffer? {
        var o = vqrx_offer()
        o.struct_size = UInt32(MemoryLayout<vqrx_offer>.stride)
        let s = vqrx_pending_offer(current(), &o)
        if s == VQ.noEvent { return nil }
        guard s == VQ.ok else { throw RxSession.fail("vqrx_pending_offer", s) }
        let name = withUnsafeBytes(of: o.name) { raw in
            String(decoding: raw.prefix { $0 != 0 }, as: UTF8.self)
        }
        return RxOffer(
            sessionID: withUnsafeBytes(of: o.session_id) { Data($0) },
            fileSHA256: withUnsafeBytes(of: o.file_sha256) { Data($0) },
            fileSize: o.file_size,
            chunkCount: o.chunk_count,
            name: name,
            nameTruncated: o.name_len > 255,
            resumable: o.flags & VQ.offerResumable != 0
        )
    }

    /// Accord pour la session `sessionID` (32 octets) : la réception du fichier commence.
    func confirm(sessionID: Data) throws {
        guard sessionID.count == 32 else {
            throw VQError(code: VQ.eInvalidArgument, call: "vqrx_confirm", message: "identifiant de 32 octets attendu")
        }
        let h = current()
        let s: Int32 = sessionID.withUnsafeBytes { raw in
            vqrx_confirm(h, raw.bindMemory(to: UInt8.self).baseAddress)
        }
        if s != VQ.ok { throw RxSession.fail("vqrx_confirm", s) }
    }

    func progress() throws -> RxProgress {
        var p = vqrx_progress_info()
        p.struct_size = UInt32(MemoryLayout<vqrx_progress_info>.stride)
        let s = vqrx_progress(current(), &p)
        guard s == VQ.ok else { throw RxSession.fail("vqrx_progress", s) }
        return RxProgress(
            state: p.state, flags: p.flags, chunkCount: p.chunk_count, chunksVerified: p.chunks_verified,
            fileSize: p.file_size, verifiedBytes: p.verified_bytes, symbolsNeeded: p.symbols_needed,
            symbolsUseful: p.symbols_useful, framesSubmitted: p.frames_submitted,
            framesAccepted: p.frames_accepted, framesProcessed: p.frames_processed
        )
    }

    /// Instantané complet (JSON de la session rapide FF1).
    func snapshotJSON() throws -> String {
        let h = current()
        let r = CText.read { vqrx_snapshot_json(h, $0, $1, $2) }
        guard r.status == VQ.ok, let text = r.text else { throw RxSession.fail("vqrx_snapshot_json", r.status) }
        return text
    }

    /// Pause (BLOQUANTE) et reprise.
    func pause() throws {
        let s = vqrx_pause(current())
        if s != VQ.ok { throw RxSession.fail("vqrx_pause", s) }
    }

    func resume() throws {
        let s = vqrx_resume(current())
        if s != VQ.ok { throw RxSession.fail("vqrx_resume", s) }
    }

    /// Fin de la réception (BLOQUANTE) : images restantes traitées, fichier publié s'il est
    /// complet, SHA-256 relu. Une seule finalisation (les appels suivants rendent la même issue).
    func finalize() throws -> RxResult {
        var r = vqrx_result()
        r.struct_size = UInt32(MemoryLayout<vqrx_result>.stride)
        let s = vqrx_finalize(current(), &r)
        guard s == VQ.ok else { throw RxSession.fail("vqrx_finalize", s) }
        return RxResult(
            status: r.status, fileSize: r.file_size,
            sha256: withUnsafeBytes(of: r.sha256) { Data($0) },
            sessionID: withUnsafeBytes(of: r.session_id) { Data($0) }
        )
    }

    /// Chemin du fichier publié (après `finalize`).
    func finalPath() throws -> String {
        let h = current()
        let r = CText.read { vqrx_final_path(h, $0, $1, $2) }
        guard r.status == VQ.ok, let text = r.text else { throw RxSession.fail("vqrx_final_path", r.status) }
        return text
    }

    /// Sens d'un fichier livré et VÉRIFIÉ (sans poignée ; lit, n'ouvre rien) : réponse JSON
    /// « vorqalux-delivered-1 », nil si la bibliothèque refuse l'appel. vorqalux.h, l. 355 à 357 :
    /// `vq_status vqrx_classify_delivered(const char *name, size_t name_len, const uint8_t *data,
    /// size_t len, char *buf, size_t cap, size_t *needed)`. Contenu vide : pointeur nul admis avec
    /// une longueur nulle (l. 353).
    static func classifyDelivered(name: String, bytes: Data) -> String? {
        let nameLength = name.utf8.count
        let r: (status: Int32, text: String?) = name.withCString { n in
            bytes.withUnsafeBytes { raw in
                CText.read {
                    vqrx_classify_delivered(n, nameLength, raw.bindMemory(to: UInt8.self).baseAddress, raw.count, $0, $1, $2)
                }
            }
        }
        return r.status == VQ.ok ? r.text : nil
    }

    /// Fermeture (BLOQUANTE) : données rendues durables, magasin libéré. Sans effet la seconde fois.
    func destroy() {
        let h = takeHandle()
        if h != 0 { _ = vqrx_destroy(h) }
    }

    /// Supprime une session persistée du magasin (fichier publié compris) ; le magasin doit être
    /// fermé. Rend faux si elle n'existait pas.
    @discardableResult
    static func deleteSession(storageRoot: String, sessionID: Data) throws -> Bool {
        guard sessionID.count == 32 else { return false }
        let s: Int32 = storageRoot.withCString { p in
            sessionID.withUnsafeBytes { raw in
                vqrx_delete_session(p, storageRoot.utf8.count, raw.bindMemory(to: UInt8.self).baseAddress)
            }
        }
        if s == VQ.eUnknownSession { return false }
        guard s == VQ.ok else { throw fail("vqrx_delete_session", s) }
        return true
    }
}
