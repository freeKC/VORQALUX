import VorqaluxC
import XCTest
@testable import VORQALUX

/// Liaison avec la bibliothèque Rust réelle (libvorqalux.a liée à l'application hôte) : ABI,
/// puis boucle complète sans caméra ni écran, comme les deux exemples C (vqtx_emettre puis
/// vqrx_recevoir) : les états émis sont soumis tels quels à la réception, l'offre est
/// acceptée, le fichier publié et son SHA-256 relu.
final class LibraryTests: XCTestCase {
    func testABIAndIdentity() throws {
        XCTAssertNoThrow(try RxSession.checkABI())
        XCTAssertNoThrow(try TxSession.checkABI())
        // Majeure attendue, mineure au moins celle que demande l'application (VQ.abiMinor) : la
        // bibliothèque liée peut être plus récente (3.1 : ajouts ; 3.2 : valeurs
        // de progression, ADR 0018).
        XCTAssertEqual(vqrx_abi_version() >> 16, VQ.abiMajor)
        XCTAssertGreaterThanOrEqual(vqrx_abi_version() & 0xFFFF, VQ.abiMinor)
        XCTAssertEqual(vqtx_abi_version() >> 16, VQ.abiMajor)
        XCTAssertGreaterThanOrEqual(vqtx_abi_version() & 0xFFFF, VQ.abiMinor)
        let info = CText.read { vqrx_engine_info_json($0, $1, $2) }
        XCTAssertEqual(info.status, VQ.ok)
        XCTAssertTrue(info.text?.contains("\"abi_major\":3") == true, info.text ?? "")
        XCTAssertEqual(vqrx_check_abi(VQ.abiMajor + 1, 0), -21)
    }

    func testStructSizesMatchTheHeader() {
        // Tailles du C (relevées sur l'en-tête) : aucun rembourrage final dans ces structures.
        XCTAssertEqual(MemoryLayout<vqrx_offer>.size, 344)
        XCTAssertEqual(MemoryLayout<vqrx_result>.size, 80)
        XCTAssertEqual(MemoryLayout<vqtx_prepared>.size, 88)
        XCTAssertEqual(MemoryLayout<vqtx_start_info>.size, 48)
        // Structures dont Swift écrit struct_size en ENTRÉE (valeur = stride, le sizeof du C).
        XCTAssertEqual(MemoryLayout<vqrx_config>.stride, 88)
        XCTAssertEqual(MemoryLayout<vqrx_frame>.stride, 64)
        XCTAssertEqual(MemoryLayout<vqrx_progress_info>.stride, 80)
        XCTAssertEqual(MemoryLayout<vqtx_surface>.stride, 48)
        XCTAssertEqual(MemoryLayout<vqrx_offer>.stride, MemoryLayout<vqrx_offer>.size)
        XCTAssertEqual(MemoryLayout<vqrx_result>.stride, MemoryLayout<vqrx_result>.size)
    }

    func testLinkedLibraryIdentity() {
        let lines = EngineInfo.lines()
        // Versions de la bibliothèque liée, quelles qu'elles soient (3.0, 3.1…).
        func abi(_ v: UInt32) -> String { "\(v >> 16).\(v & 0xFFFF)" }
        let expected = "ABI : réception \(abi(vqrx_abi_version())), émission \(abi(vqtx_abi_version()))"
        XCTAssertEqual(lines.first, expected)
        XCTAssertTrue(lines.first?.hasPrefix("ABI : réception 3.") == true, lines.first ?? "")
        XCTAssertEqual(lines.count, 3)
    }

    func testInvalidHandlesAreRefused() {
        var p = vqrx_progress_info()
        p.struct_size = UInt32(MemoryLayout<vqrx_progress_info>.size)
        XCTAssertEqual(vqrx_progress(12345, &p), VQ.eInvalidHandle)
        var a: UInt32 = 0
        XCTAssertEqual(vqtx_on_vsync(12345, 0, &a), VQ.eInvalidHandle)
    }

    func testLoopbackSendThenReceive() throws {
        let fm = FileManager.default
        let dir = fm.temporaryDirectory.appendingPathComponent("vq-loopback-\(UUID().uuidString)", isDirectory: true)
        try fm.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? fm.removeItem(at: dir) }
        let source = dir.appendingPathComponent("exemple.txt")
        let payload = Data((0..<3000).map { UInt8(truncatingIfNeeded: $0 &* 7) })
        try payload.write(to: source)
        let store = dir.appendingPathComponent("magasin", isDirectory: true)

        TxSession.anchorClock()
        let tx = try TxSession.create()
        defer { tx.destroy() }
        let prepared = try tx.prepareFile(path: source.path)
        XCTAssertEqual(prepared.fileSize, 3000)
        let info = try tx.start(settings: TxDefaults.settingsJSON,
                                surface: TxSurface(width: 1280, height: 800, refreshHz: 120, modeHz: 120, label: "essai"))
        XCTAssertGreaterThan(info.frameWidth, 0)

        let rx = try RxSession.open(storageRoot: store.path, diskBudget: 1 << 30,
                                    advancedJSON: #"{"input_queue": 4096, "degrade": false}"#)
        defer { rx.destroy() }

        let size = info.frameWidth * info.frameHeight
        // Pas de ligne plus grand que la largeur, comme une vraie caméra (bytesPerRowOfPlane).
        let stride = info.frameWidth + 64
        let paddedLength = (info.frameHeight - 1) * stride + info.frameWidth
        var padded = [UInt8](repeating: 0, count: paddedLength)
        var staged = [UInt8](repeating: 0, count: size)
        var shown = [UInt8](repeating: 0, count: size)
        var reserved = false
        var t: UInt64 = 1_000_000_000
        var number: UInt64 = 0
        var accepted = false
        var complete = false
        for _ in 0..<6000 {
            if !reserved {
                let outcome = try staged.withUnsafeMutableBytes {
                    try tx.stage(into: $0.baseAddress!, length: size, format: VQ.pixelY8, timeoutMs: 60_000)
                }
                if outcome == .staged { reserved = try tx.commit() }
            }
            if try tx.onVsync(tNs: t) == .show {
                swap(&staged, &shown)
                reserved = false
                for row in 0..<info.frameHeight {
                    let from = row * info.frameWidth
                    padded.replaceSubrange(row * stride..<(row * stride + info.frameWidth),
                                           with: shown[from..<(from + info.frameWidth)])
                }
                let s = padded.withUnsafeBufferPointer { b in
                    rx.submit(y: b.baseAddress!, length: paddedLength, width: info.frameWidth, height: info.frameHeight,
                              rowStride: stride, timestampNs: Int64(number * 8_333_333), frameNumber: number, droppedBefore: 0)
                }
                XCTAssertTrue(s >= 0 || s == VQ.eQueueFull, "vqrx_submit_frame : \(s)")
                number += 1
                // Attente du traitement (comme l'exemple C), pour un résultat reproductible.
                for _ in 0..<5000 {
                    let p = try rx.progress()
                    if p.framesProcessed >= p.framesAccepted { break }
                    usleep(2000)
                }
                if !accepted, let offer = try rx.pendingOffer() {
                    XCTAssertEqual(offer.name, "exemple.txt")
                    XCTAssertEqual(offer.fileSize, 3000)
                    XCTAssertEqual(offer.sessionID, prepared.sessionID)
                    XCTAssertFalse(offer.resumable)
                    try rx.confirm(sessionID: offer.sessionID)
                    accepted = true
                }
                if accepted, try rx.progress().rxState == .complete {
                    complete = true
                    break
                }
            }
            t += 8_333_333
        }
        tx.halt()
        XCTAssertTrue(accepted, "aucune offre vue")
        XCTAssertTrue(complete, "fichier non complet")
        let result = try rx.finalize()
        XCTAssertTrue(result.passed)
        XCTAssertEqual(result.sha256, prepared.fileSHA256)
        let path = try rx.finalPath()
        XCTAssertEqual(try Data(contentsOf: URL(fileURLWithPath: path)), payload)
        XCTAssertEqual(try RxStorage.sha256(of: URL(fileURLWithPath: path)), prepared.fileSHA256)
        XCTAssertNotNil(tx.finishJSON(stoppedBy: "fin de l'essai"))
        rx.destroy()
        XCTAssertTrue(try RxSession.deleteSession(storageRoot: store.path, sessionID: result.sessionID))
    }
}
