import CoreVideo
import UIKit
import XCTest
@testable import VORQALUX

/// Logique pure : plan de caméra, verrouillage, consentement, étapes, progression, envoi.
final class CameraPlanTests: XCTestCase {
    private func fmt(_ i: Int, _ w: Int32, _ h: Int32, _ pf: UInt32, maxFps: Double = 30, binned: Bool = false) -> CameraFormatInfo {
        CameraFormatInfo(index: i, width: w, height: h, pixelFormat: pf, minFps: 1, maxFps: maxFps, binned: binned,
                         minISO: 32, maxISO: 3072, minExposureNs: 14_000, maxExposureNs: 500_000_000)
    }

    func testFourCCMatchCoreVideo() {
        XCTAssertEqual(CameraPlanner.fullRange, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange)
        XCTAssertEqual(CameraPlanner.videoRange, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange)
    }

    func testPrefers4KFullRangeNotBinnedLowestFps() {
        let f = [
            fmt(0, 1920, 1080, CameraPlanner.fullRange),
            fmt(1, 3840, 2160, CameraPlanner.videoRange),
            fmt(2, 3840, 2160, CameraPlanner.fullRange, maxFps: 60),
            fmt(3, 3840, 2160, CameraPlanner.fullRange, maxFps: 30),
            fmt(4, 3840, 2160, CameraPlanner.fullRange, maxFps: 30, binned: true),
        ]
        XCTAssertEqual(CameraPlanner.chooseFormat(f)?.index, 3)
    }

    func testFallsBackTo1080AndRefusesOtherwise() {
        XCTAssertEqual(CameraPlanner.chooseFormat([fmt(0, 1920, 1080, CameraPlanner.videoRange), fmt(1, 4032, 3024, CameraPlanner.fullRange)])?.index, 0)
        XCTAssertNil(CameraPlanner.chooseFormat([fmt(0, 3840, 2160, 0x7834_3230), fmt(1, 1280, 720, CameraPlanner.fullRange)]))
        XCTAssertNil(CameraPlanner.chooseFormat([fmt(0, 3840, 2160, CameraPlanner.fullRange, maxFps: 24)]))
    }

    func testManualExposureIsClamped() {
        let f = CameraFormatInfo(index: 0, width: 3840, height: 2160, pixelFormat: CameraPlanner.fullRange, minFps: 1, maxFps: 30,
                                 binned: false, minISO: 160, maxISO: 2000, minExposureNs: 10_000, maxExposureNs: 5_000_000)
        XCTAssertEqual(CameraPlanner.exposure(for: f, customSupported: true, minBiasEV: -8, maxBiasEV: 8, frameDurationNs: 33_333_333),
                       .manual(durationNs: 5_000_000, iso: 160))
        let g = fmt(0, 3840, 2160, CameraPlanner.fullRange)
        XCTAssertEqual(CameraPlanner.exposure(for: g, customSupported: true, minBiasEV: -8, maxBiasEV: 8, frameDurationNs: 33_333_333),
                       .manual(durationNs: 8_000_000, iso: 110))
    }

    func testFallbackExposureBias() {
        let g = fmt(0, 3840, 2160, CameraPlanner.fullRange)
        XCTAssertEqual(CameraPlanner.exposure(for: g, customSupported: false, minBiasEV: -8, maxBiasEV: 8, frameDurationNs: 33_333_333),
                       .automatic(biasEV: -2))
        XCTAssertEqual(CameraPlanner.exposure(for: g, customSupported: false, minBiasEV: -1, maxBiasEV: 1, frameDurationNs: 33_333_333),
                       .automatic(biasEV: -1))
    }
}

/// Quand verrouiller les couleurs, quand demander une recherche de la mise au point.
final class LockPolicyTests: XCTestCase {
    /// Sonde toutes les 250 ms de `from` à `to` inclus, compteur de symboles immobile ; rend les actions
    /// et leurs instants, par exemple « refocus 3000 ».
    private func actions(_ p: LockPolicy, from: Int64, to: Int64, symbols: Int64?, lensMoving: Bool = false,
                         question: Bool = false) -> [String] {
        var out: [String] = []
        for t in stride(from: from, through: to, by: 250) {
            let a = p.update(nowMs: t, symbols: symbols, lensMoving: lensMoving, searching: false, questionShown: question)
            if a != .none { out.append("\(a) \(t)") }
        }
        return out
    }

    /// Couleurs verrouillées à 2 000 ms, dernier symbole au même instant.
    private func lockedPolicy() -> LockPolicy {
        let p = LockPolicy()
        p.start(nowMs: 0)
        XCTAssertEqual(p.update(nowMs: 1_750, symbols: 10, lensMoving: false, searching: false, questionShown: false), .none)
        XCTAssertEqual(p.update(nowMs: 2_000, symbols: 20, lensMoving: false, searching: false, questionShown: false), .lock)
        XCTAssertTrue(p.locked)
        return p
    }

    /// Écran vu mais flou : quelques symboles déjà comptés, plus aucun n'arrive.
    func testSeenButBlurredNeverLocksAndKeepsSearching() {
        let p = LockPolicy()
        p.start(nowMs: 0)
        XCTAssertEqual(actions(p, from: 250, to: 10_000, symbols: 7), ["refocus 3000", "refocus 6250", "refocus 9500"])
        XCTAssertFalse(p.locked)
        XCTAssertEqual(p.refocuses, 3)
    }

    func testNoSearchWhileSymbolsArrive() {
        let p = LockPolicy()
        p.start(nowMs: 0)
        XCTAssertEqual(p.update(nowMs: 250, symbols: 0, lensMoving: false, searching: false, questionShown: false), .none)
        XCTAssertEqual(p.update(nowMs: 500, symbols: 5, lensMoving: false, searching: false, questionShown: false), .none)
        XCTAssertEqual(p.update(nowMs: 1_500, symbols: 10, lensMoving: false, searching: false, questionShown: false), .lock)
        for i in 1...40 {
            XCTAssertEqual(p.update(nowMs: 1_500 + Int64(i) * 250, symbols: 10 + Int64(i), lensMoving: false, searching: false, questionShown: false), .none)
        }
        XCTAssertTrue(p.locked)
        XCTAssertEqual(p.refocuses, 0)
    }

    /// Verrou, puis le téléphone bouge : couleurs relâchées à 1,5 s, recherche à 3 s du dernier symbole.
    func testMovingAwayReleasesThenSearches() {
        let p = lockedPolicy()
        XCTAssertEqual(actions(p, from: 2_250, to: 8_250, symbols: 20), ["release 3500", "refocus 5000", "refocus 8250"])
        XCTAssertFalse(p.locked)
        // Le signal revient : couleurs verrouillées, plus de recherche.
        XCTAssertEqual(p.update(nowMs: 8_500, symbols: 30, lensMoving: false, searching: false, questionShown: false), .lock)
        XCTAssertEqual(p.update(nowMs: 8_750, symbols: 40, lensMoving: false, searching: false, questionShown: false), .none)
    }

    /// Réception par à-coups (silences de 2 s) : couleurs relâchées, jamais de recherche.
    func testShortGapsNeverSearch() {
        let p = lockedPolicy()
        XCTAssertEqual(actions(p, from: 2_250, to: 3_750, symbols: 20), ["release 3500"])
        XCTAssertEqual(p.update(nowMs: 4_000, symbols: 30, lensMoving: false, searching: false, questionShown: false), .none)
        XCTAssertEqual(actions(p, from: 4_250, to: 5_750, symbols: 30), [])
        XCTAssertEqual(p.update(nowMs: 6_000, symbols: 40, lensMoving: false, searching: false, questionShown: false), .lock)
        XCTAssertEqual(p.refocuses, 0)
    }

    /// Instants des recherches quand chacune dure `length` ms, retour au mode continu compris.
    private func searches(lasting length: Int64, to end: Int64) -> [Int64] {
        let p = LockPolicy()
        p.start(nowMs: 0)
        var out: [Int64] = []
        for t in stride(from: Int64(250), through: end, by: 250) {
            var searching = false
            if let last = out.last { searching = t - last < length }
            let a = p.update(nowMs: t, symbols: 7, lensMoving: searching, searching: searching, questionShown: false)
            if a == .refocus { out.append(t) }
        }
        return out
    }

    /// Les 3 s courent depuis la fin de la recherche précédente, pas depuis sa demande.
    func testDelayRunsFromTheEndOfTheSearch() {
        // Courte (1 s) : finies à 4 000 et 8 000.
        XCTAssertEqual(searches(lasting: 1_000, to: 11_000), [3_000, 7_000, 11_000])
        // Coupée (retour vu à 2,75 s) : finies à 5 750 et 11 500.
        XCTAssertEqual(searches(lasting: 2_750, to: 14_500), [3_000, 8_750, 14_500])
        // Finie entre deux sondages, jamais vue en cours.
        XCTAssertEqual(searches(lasting: 100, to: 9_500), [3_000, 6_250, 9_500])
    }

    func testWaitsForTheLens() {
        let p = LockPolicy()
        p.start(nowMs: 0)
        XCTAssertEqual(p.update(nowMs: 1_750, symbols: 10, lensMoving: true, searching: false, questionShown: false), .none)
        XCTAssertEqual(p.update(nowMs: 2_000, symbols: 20, lensMoving: true, searching: false, questionShown: false), .none)
        XCTAssertEqual(p.update(nowMs: 2_250, symbols: 30, lensMoving: false, searching: false, questionShown: false), .lock)
        // Optique déjà en mouvement : 1 s de plus, une seule fois.
        let q = LockPolicy()
        q.start(nowMs: 0)
        XCTAssertEqual(actions(q, from: 250, to: 8_250, symbols: 0, lensMoving: true), ["refocus 4000", "refocus 8250"])
    }

    /// Question posée : jamais de recherche ; des couleurs verrouillées sont quand même relâchées.
    func testNeverSearchesDuringAQuestion() {
        let p = LockPolicy()
        p.start(nowMs: 0)
        XCTAssertEqual(actions(p, from: 250, to: 30_000, symbols: 7, question: true), [])
        // La question fermée, le délai repart de zéro.
        XCTAssertEqual(actions(p, from: 30_250, to: 33_000, symbols: 7), ["refocus 33000"])
        let q = lockedPolicy()
        XCTAssertEqual(actions(q, from: 2_250, to: 20_000, symbols: 20, question: true), ["release 3500"])
        XCTAssertEqual(q.refocuses, 0)
    }

    /// Compteur remis à zéro, ou inconnu à un sondage : ce n'est pas un symbole reçu.
    func testOnlyAGrowingCounterIsAnArrival() {
        let p = LockPolicy()
        p.start(nowMs: 0)
        XCTAssertEqual(p.update(nowMs: 1_750, symbols: 500, lensMoving: false, searching: false, questionShown: false), .none)
        XCTAssertEqual(p.update(nowMs: 2_000, symbols: nil, lensMoving: false, searching: false, questionShown: false), .none)
        XCTAssertEqual(p.update(nowMs: 2_250, symbols: 500, lensMoving: false, searching: false, questionShown: false), .none)
        XCTAssertEqual(p.update(nowMs: 2_500, symbols: 0, lensMoving: false, searching: false, questionShown: false), .none)
        XCTAssertFalse(p.locked)
    }

    func testStoppedPolicyDoesNothing() {
        let p = lockedPolicy()
        p.stop()
        XCTAssertFalse(p.locked)
        XCTAssertEqual(actions(p, from: 2_250, to: 20_000, symbols: 99), [])
    }
}

/// Une recherche, puis retour certain au mode continu.
final class FocusSearchTests: XCTestCase {
    func testSearchThenBackToContinuous() {
        let f = FocusSearch()
        XCTAssertTrue(f.begin(nowMs: 0))
        // Pas encore vue en mouvement, puis en cours : on attend.
        XCTAssertFalse(f.shouldResume(nowMs: 250, mode: .single, adjusting: false))
        XCTAssertFalse(f.shouldResume(nowMs: 500, mode: .single, adjusting: true))
        XCTAssertFalse(f.shouldResume(nowMs: 750, mode: .single, adjusting: true))
        // Finie : iOS a verrouillé.
        XCTAssertTrue(f.shouldResume(nowMs: 1_000, mode: .locked, adjusting: false))
        XCTAssertFalse(f.shouldResume(nowMs: 1_250, mode: .continuous, adjusting: true))
    }

    /// Le mode peut rester « recherche unique » une fois la recherche finie.
    func testEndedSearchStillReportedAsSingle() {
        let f = FocusSearch()
        XCTAssertTrue(f.begin(nowMs: 0))
        XCTAssertFalse(f.shouldResume(nowMs: 250, mode: .single, adjusting: true))
        XCTAssertTrue(f.shouldResume(nowMs: 500, mode: .single, adjusting: false))
    }

    func testNoSecondSearchOverARunningOne() {
        let f = FocusSearch()
        XCTAssertTrue(f.begin(nowMs: 0))
        XCTAssertFalse(f.begin(nowMs: 100))
        XCTAssertFalse(f.shouldResume(nowMs: 750, mode: .single, adjusting: true))
        XCTAssertFalse(f.begin(nowMs: 800))
        XCTAssertTrue(f.shouldResume(nowMs: 1_000, mode: .locked, adjusting: false))
        XCTAssertTrue(f.begin(nowMs: 1_100))
    }

    func testEndlessSearchIsCutShort() {
        let f = FocusSearch()
        XCTAssertTrue(f.begin(nowMs: 0))
        XCTAssertFalse(f.shouldResume(nowMs: 2_250, mode: .single, adjusting: true))
        XCTAssertTrue(f.shouldResume(nowMs: 2_500, mode: .single, adjusting: true))
    }

    /// Mode continu refusé une fois par la caméra : redemandé à chaque contrôle.
    func testResumeIsAskedAgainUntilItWorks() {
        let f = FocusSearch()
        XCTAssertTrue(f.begin(nowMs: 0))
        for t in stride(from: Int64(1_000), through: 5_000, by: 250) {
            XCTAssertTrue(f.shouldResume(nowMs: t, mode: .locked, adjusting: false))
        }
        XCTAssertFalse(f.shouldResume(nowMs: 5_250, mode: .continuous, adjusting: false))
    }

    /// Point trouvé verrouillé sans recherche connue (retour d'arrière-plan, réglage du système).
    func testNeverStaysLockedWithoutASearch() {
        let f = FocusSearch()
        XCTAssertFalse(f.shouldResume(nowMs: 0, mode: .continuous, adjusting: false))
        XCTAssertTrue(f.shouldResume(nowMs: 250, mode: .locked, adjusting: false))
        XCTAssertTrue(f.begin(nowMs: 500))
        f.reset()
        XCTAssertTrue(f.shouldResume(nowMs: 600, mode: .single, adjusting: false))
        // Recherche inconnue en cours : suivie, et bornée.
        XCTAssertFalse(f.shouldResume(nowMs: 1_000, mode: .single, adjusting: true))
        XCTAssertTrue(f.shouldResume(nowMs: 3_500, mode: .single, adjusting: true))
    }
}

/// Accueil : le logo est bien dans le catalogue de l'application.
final class HomeAssetTests: XCTestCase {
    func testLogoIsInTheCatalog() {
        XCTAssertEqual(UIImage(named: "Logo")?.size, CGSize(width: 96, height: 96))
    }
}

final class ConsentTests: XCTestCase {
    private func offer(_ b: UInt8, size: UInt64 = 1_000, resumable: Bool = false) -> RxOffer {
        RxOffer(sessionID: Data(repeating: b, count: 32), fileSHA256: Data(repeating: 0, count: 32), fileSize: size,
                chunkCount: 1, name: "photo.jpg", nameTruncated: false, resumable: resumable)
    }

    func testNeededBytes() {
        XCTAssertEqual(ReceiveConsent.neededBytes(0), 64 << 20)
        XCTAssertEqual(ReceiveConsent.neededBytes(100), 250 + (64 << 20))
        XCTAssertEqual(ReceiveConsent.neededBytes(UInt64.max), UInt64.max)
    }

    func testDecisions() {
        XCTAssertEqual(ReceiveConsent.decide(fileSize: 10, freeBytes: -1, resumable: false, refused: false), .ask)
        XCTAssertEqual(ReceiveConsent.decide(fileSize: 10, freeBytes: 1, resumable: false, refused: false), .askSpace)
        XCTAssertEqual(ReceiveConsent.decide(fileSize: 10, freeBytes: 1, resumable: true, refused: false), .resume)
        XCTAssertEqual(ReceiveConsent.decide(fileSize: 10, freeBytes: 1, resumable: true, refused: true), .refused)
    }

    func testAskThenAcceptThenNoQuestion() {
        let g = ConsentGate()
        let o = offer(1)
        guard case let .ask(q) = g.onAnnounced(pending: o, shown: nil, nowMs: 0, freeBytes: { 1 << 40 }) else {
            return XCTFail("question attendue")
        }
        XCTAssertEqual(q.decision, .ask)
        XCTAssertEqual(g.onAnnounced(pending: o, shown: q, nowMs: 250, freeBytes: { 1 << 40 }), .none)
        g.accept(o.id, nowMs: 300, confirmSent: true)
        XCTAssertEqual(g.onAnnounced(pending: o, shown: nil, nowMs: 600, freeBytes: { 1 << 40 }), .none)
        XCTAssertEqual(g.onAnnounced(pending: o, shown: nil, nowMs: 1_400, freeBytes: { 1 << 40 }), .confirm(o.id))
    }

    func testRefusedIsNotAskedAgainUntilNewScreen() {
        let g = ConsentGate()
        let o = offer(2)
        _ = g.onAnnounced(pending: o, shown: nil, nowMs: 0, freeBytes: { -1 })
        g.refuse(o.id)
        XCTAssertEqual(g.onAnnounced(pending: o, shown: nil, nowMs: 100, freeBytes: { -1 }), .none)
        g.newSession()
        XCTAssertEqual(g.onAnnounced(pending: o, shown: nil, nowMs: 200, freeBytes: { -1 }), .none)
        g.newScreen()
        if case .ask = g.onAnnounced(pending: o, shown: nil, nowMs: 300, freeBytes: { -1 }) {} else { XCTFail("question attendue") }
    }

    func testResumableIsConfirmedWithoutQuestion() {
        let g = ConsentGate()
        let o = offer(3, resumable: true)
        XCTAssertEqual(g.onAnnounced(pending: o, shown: nil, nowMs: 0, freeBytes: { 0 }), .confirm(o.id))
    }

    func testQuestionWithdrawnAfterGrace() {
        let g = ConsentGate()
        let o = offer(4)
        guard case let .ask(q) = g.onAnnounced(pending: o, shown: nil, nowMs: 0, freeBytes: { -1 }) else { return XCTFail() }
        XCTAssertEqual(g.onAnnounced(pending: nil, shown: q, nowMs: 2_000, freeBytes: { -1 }), .none)
        XCTAssertEqual(g.onAnnounced(pending: nil, shown: q, nowMs: 2_600, freeBytes: { -1 }), .withdraw(o.id))
    }

    func testSpaceQuestionWhenTooSmall() {
        let g = ConsentGate()
        guard case let .ask(q) = g.onAnnounced(pending: offer(5, size: 1 << 30), shown: nil, nowMs: 0, freeBytes: { 100 << 20 }) else {
            return XCTFail()
        }
        XCTAssertEqual(q.decision, .askSpace)
    }
}

final class ReceiveFlowTests: XCTestCase {
    func testStages() {
        func st(_ phase: RxPhase, granted: Bool = true, denied: Bool = false, state: RxState? = .searching,
                announced: Bool = false, question: Bool = false, passed: Bool? = nil) -> SimpleRxStage {
            SimpleReceive.stage(phase: phase, permissionGranted: granted, permissionDenied: denied, hasCamera: true, busy: false,
                                startError: false, state: state, announced: announced, question: question, cameraError: false,
                                passed: passed)
        }
        XCTAssertEqual(st(.setup, granted: false), .cameraNeeded)
        XCTAssertEqual(st(.setup, granted: false, denied: true), .cameraRefused)
        XCTAssertEqual(st(.capture), .searching)
        XCTAssertEqual(st(.capture, announced: true), .receiving)
        XCTAssertEqual(st(.capture, announced: true, question: true), .question)
        XCTAssertEqual(st(.capture, state: .lowStorage), .storageLow)
        XCTAssertEqual(st(.capture, state: .error), .failed)
        XCTAssertEqual(st(.finalizing), .verifying)
        XCTAssertEqual(st(.done, passed: true), .received)
        XCTAssertEqual(st(.done, passed: false), .notVerified)
    }

    func testCompletionRule() {
        XCTAssertTrue(SimpleReceive.complete(state: .complete, finalFile: false))
        XCTAssertTrue(SimpleReceive.complete(state: .awaitConfirmation, finalFile: true))
        XCTAssertFalse(SimpleReceive.complete(state: .awaitConfirmation, finalFile: false))
        XCTAssertFalse(SimpleReceive.complete(state: .receiving, finalFile: false))
    }

    func testAnnounced() {
        XCTAssertTrue(SimpleReceive.announced(hasSession: true, pendingID: nil, refused: [], awaitingConsent: true))
        XCTAssertFalse(SimpleReceive.announced(hasSession: false, pendingID: "a", refused: [], awaitingConsent: true))
        XCTAssertFalse(SimpleReceive.announced(hasSession: false, pendingID: "a", refused: ["a"], awaitingConsent: false))
    }

    func testMeterNeverShows100AndNeverGoesBack() {
        let m = ReceiveMeter()
        var p = RxProgress()
        p.flags = VQ.progressHasSession
        p.fileSize = 1000
        p.symbolsNeeded = 100
        p.symbolsUseful = 50
        XCTAssertEqual(m.update(nowMs: 0, fileKey: "f", progress: p, signals: SnapshotSignals()).percent, 50)
        p.symbolsUseful = 30
        XCTAssertEqual(m.update(nowMs: 250, fileKey: "f", progress: p, signals: SnapshotSignals()).percent, 50)
        p.symbolsUseful = 100
        p.verifiedBytes = 1000
        XCTAssertEqual(m.update(nowMs: 500, fileKey: "f", progress: p, signals: SnapshotSignals()).percent, 99)
    }

    func testSignalLostAfterThreeSeconds() {
        let m = ReceiveMeter()
        var p = RxProgress()
        p.symbolsNeeded = 100
        p.symbolsUseful = 10
        var s = SnapshotSignals()
        s.allSymbols = 5
        XCTAssertEqual(m.update(nowMs: 0, fileKey: "f", progress: p, signals: s).signal, .ok)
        XCTAssertEqual(m.update(nowMs: 3_100, fileKey: "f", progress: p, signals: s).signal, .lost)
        s.allSymbols = 6
        XCTAssertEqual(m.update(nowMs: 3_200, fileKey: "f", progress: p, signals: s).signal, .ok)
    }

    /// Petit fichier (ADR 0022) : son seul symbole est réuni, rien n'est prouvé ; le signal reste surveillé.
    func testSmallFileKeepsWatchingTheSignalUntilBytesAreProven() {
        let m = ReceiveMeter()
        var p = RxProgress()
        p.fileSize = 55
        p.symbolsNeeded = 1
        p.symbolsUseful = 1
        var s = SnapshotSignals()
        s.allSymbols = 5
        XCTAssertEqual(m.update(nowMs: 0, fileKey: "f", progress: p, signals: s).percent, 99)
        XCTAssertEqual(m.update(nowMs: 3_100, fileKey: "f", progress: p, signals: s).signal, .lost)
        p.verifiedBytes = 55
        XCTAssertEqual(m.update(nowMs: 3_200, fileKey: "f", progress: p, signals: s).signal, .ok)
    }

    func testSnapshotSignals() {
        let json = #"{"state":"RECEIVING","ingest":{"symbols":42},"blocks":{"shown":10,"decoded":7},"final_file":null,"throughput":{"resumed_verified_bytes":5}}"#
        let s = SnapshotSignals.parse(json)
        XCTAssertEqual(s.allSymbols, 42)
        XCTAssertEqual(s.blocksShown, 10)
        XCTAssertEqual(s.blocksDecoded, 7)
        XCTAssertFalse(s.finalFile)
        XCTAssertEqual(s.resumedVerifiedBytes, 5)
        XCTAssertTrue(SnapshotSignals.parse(#"{"final_file":{"path":"x"}}"#).finalFile)
        XCTAssertNil(SnapshotSignals.parse("pas du JSON").allSymbols)
    }

    func testOverlayFrame() {
        let r = OverlayGeometry.imageRect(imageSize: CGSize(width: 2160, height: 3840), in: CGSize(width: 390, height: 500))
        XCTAssertEqual(r.height, 500, accuracy: 0.001)
        XCTAssertEqual(r.width, 281.25, accuracy: 0.001)
        let f = OverlayGeometry.aimFrame(imageSize: CGSize(width: 2160, height: 3840), in: CGSize(width: 390, height: 500))
        XCTAssertEqual(f.minX - r.minX, 281.25 * 0.05, accuracy: 0.001)
        XCTAssertEqual(OverlayGeometry.aimFrame(imageSize: .zero, in: CGSize(width: 1, height: 1)), .zero)
    }

    func testFileNames() {
        XCTAssertEqual(FileNames.candidate("photo.jpg", index: 1), "photo (1).jpg")
        XCTAssertEqual(FileNames.candidate("archive", index: 2), "archive (2)")
        XCTAssertEqual(FileNames.unique("a.txt") { ["a.txt", "a (1).txt"].contains($0) }, "a (2).txt")
        XCTAssertEqual(FileNames.safe("../x/y"), "_x_y")
        XCTAssertEqual(FileNames.safe(".cache.txt"), "cache.txt")
        let long = String(repeating: "é", count: 200) + ".jpeg"
        let cut = FileNames.safe(long)
        XCTAssertLessThanOrEqual(cut.utf8.count, FileNames.maxBytes)
        XCTAssertTrue(cut.hasSuffix(".jpeg"))
        XCTAssertLessThanOrEqual(FileNames.candidate(cut, index: 99).utf8.count, 255)
        XCTAssertEqual(FileNames.safe(".."), "fichier")
        XCTAssertEqual(FileNames.safe("  "), "fichier")
    }

    func testHexRoundTrip() {
        let d = Data([0, 1, 0xAB, 0xFF])
        XCTAssertEqual(Hex.string(d), "0001abff")
        XCTAssertEqual(Data(hexString: "0001abff"), d)
        XCTAssertNil(Data(hexString: "abc"))
        XCTAssertNil(Data(hexString: "zz"))
    }
}

final class SendLogicTests: XCTestCase {
    func testSettingsAreTheAndroidDefaults() throws {
        let data = try XCTUnwrap(TxDefaults.settingsJSON.data(using: .utf8))
        let o = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        XCTAssertEqual(o["program"] as? String, "c2:3x4,c2:2x3,c4:3x4,c6:0x5")
        XCTAssertEqual((o["module"] as? NSNumber)?.intValue, 20)
        XCTAssertEqual((o["state_ms"] as? NSNumber)?.doubleValue, 50)
        XCTAssertEqual(o["looped"] as? Bool, true)
        XCTAssertEqual(o.count, 4)
    }

    func testZone() {
        // iPhone 15 en paysage : 852 × 393 points, échelle 3, encoche à gauche (59), barre d'accueil (21).
        let z = EmitGeometry.zone(boundsWidth: 852, boundsHeight: 393, safeTop: 0, safeLeft: 59, safeBottom: 21, safeRight: 59, scale: 3)
        XCTAssertEqual(z, EmitZone(x: 185, y: 8, width: 2556 - 177 - 8 - 185, height: 1179 - 63 - 8 - 8))
        XCTAssertNil(EmitGeometry.zone(boundsWidth: 40, boundsHeight: 40, safeTop: 0, safeLeft: 0, safeBottom: 0, safeRight: 0, scale: 1))
    }

    func testRefreshHz() {
        XCTAssertNil(EmitGeometry.refreshHz(intervals: Array(repeating: 1.0 / 120, count: 10)))
        XCTAssertEqual(EmitGeometry.refreshHz(intervals: Array(repeating: 1.0 / 120, count: 39) + [0.5]) ?? 0, 120, accuracy: 0.01)
        XCTAssertEqual(EmitGeometry.refreshHz(intervals: Array(repeating: 1.0 / 60, count: 40)) ?? 0, 60, accuracy: 0.01)
    }

    func testFormatAndEstimate() {
        XCTAssertEqual(VqFormat.chunkCount(0), 1)
        XCTAssertEqual(VqFormat.chunkCount(262_145), 2)
        XCTAssertEqual(VqFormat.symbolsPerChunk(1), 1024)
        XCTAssertEqual(VqFormat.symbolsPerChunk(2), 1025)
        XCTAssertEqual(SendEstimate.seconds(fileSize: 1000, netKioS: 256), 1)
        XCTAssertEqual(SendEstimate.seconds(fileSize: 1000, netKioS: 1), 256)
        XCTAssertNil(SendEstimate.seconds(fileSize: 1000, netKioS: 0))
        XCTAssertEqual(SendEstimate.netKioS(fromJSON: #"{"ok":true,"fit":{"net_kio_s":12.5}}"#), 12.5)
        XCTAssertEqual(SendEstimate.refusal(fromJSON: #"{"ok":false,"error":"zone"}"#), "zone")
        XCTAssertNil(SendEstimate.refusal(fromJSON: #"{"ok":true}"#))
    }

    func testZeroTap() {
        XCTAssertEqual(ZeroTap.step(consent: false, interrupted: true), .safetyScreen)
        XCTAssertEqual(ZeroTap.step(consent: true, interrupted: false), .countdown)
        XCTAssertEqual(ZeroTap.step(consent: true, interrupted: true), .manual)
    }

    func testStopsAndAdvice() {
        XCTAssertNil(SendStop.touched.adviceKey)
        XCTAssertEqual(SendStop.interrupted.adviceKey, "send.advice.interrupted")
        XCTAssertNil(PrepareTrouble.adviceKey(code: VQ.eCancelled))
        XCTAssertEqual(PrepareTrouble.adviceKey(code: VQ.eIO), "send.advice.file")
        XCTAssertEqual(PrepareTrouble.adviceKey(code: VQ.eInsufficientStorage), "send.advice.space")
    }
}
