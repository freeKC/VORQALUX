import AVFoundation
import CryptoKit
import Foundation
import UIKit

/// Stockage de l'application : magasin de la bibliothèque (Application Support, hors
/// sauvegarde, invisible dans Fichiers) et dossier des fichiers reçus (Documents, visible dans
/// l'app Fichiers : Sur mon iPhone, VORQALUX).
enum RxStorage {
    static var storeURL: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent("receiver-ff1", isDirectory: true)
    }

    static var documentsURL: URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
    }

    /// Crée le magasin s'il manque, exclu de la sauvegarde iCloud.
    static func prepareStore() throws -> String {
        var url = storeURL
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? url.setResourceValues(values)
        return url.path
    }

    /// Place libre pour un usage important (octets), -1 si inconnue.
    static func freeBytes() -> Int64 {
        let url = URL(fileURLWithPath: NSHomeDirectory())
        let v = try? url.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
        return v?.volumeAvailableCapacityForImportantUsage ?? -1
    }

    /// SHA-256 d'un fichier, lu par blocs de 1 Mio.
    static func sha256(of url: URL) throws -> Data {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        var hasher = SHA256()
        while true {
            let chunk = try handle.read(upToCount: 1 << 20) ?? Data()
            if chunk.isEmpty { break }
            hasher.update(data: chunk)
        }
        return Data(hasher.finalize())
    }
}

/// Sessions du magasin dont le fichier a été copié et vérifié dans Documents : à supprimer dès
/// que le magasin est fermé (liste gardée dans les réglages si l'application est arrêtée entre-temps).
enum SavedCleanup {
    private static let key = "vq.saved_sessions"

    static var pending: [String] {
        get { UserDefaults.standard.stringArray(forKey: key) ?? [] }
        set { UserDefaults.standard.set(newValue, forKey: key) }
    }

    static func add(_ hexID: String) {
        if !pending.contains(hexID) { pending.append(hexID) }
    }

    /// Magasin FERMÉ seulement (fil de travail).
    static func purge(storeRoot: String) {
        for id in pending {
            guard let data = Data(hexString: id) else {
                pending.removeAll { $0 == id }
                continue
            }
            if (try? RxSession.deleteSession(storageRoot: storeRoot, sessionID: data)) != nil {
                pending.removeAll { $0 == id }
            }
        }
    }
}

extension Data {
    init?(hexString: String) {
        guard hexString.count % 2 == 0 else { return nil }
        var out = Data(capacity: hexString.count / 2)
        var i = hexString.startIndex
        while i < hexString.endIndex {
            let j = hexString.index(i, offsetBy: 2)
            guard let b = UInt8(hexString[i..<j], radix: 16) else { return nil }
            out.append(b)
            i = j
        }
        self = out
    }
}

/// Fichier reçu et enregistré.
struct SavedFile: Equatable {
    let url: URL
    let name: String
    let wanted: String
    let size: UInt64
}

enum SaveState: Equatable {
    case idle, saving, saved(SavedFile), mismatch, failed
}

/// Coordination de l'écran « Recevoir » : réception (RxSession), caméra, sondage à 4 Hz,
/// consentement, verrouillage de la caméra, fin et enregistrement. Toutes les propriétés
/// publiées changent sur le fil principal ; les appels BLOQUANTS passent par `work`.
final class ReceiveModel: ObservableObject {
    @Published private(set) var phase: RxPhase = .setup
    @Published private(set) var permissionGranted = false
    @Published private(set) var permissionDenied = false
    @Published private(set) var hasCamera = true
    @Published private(set) var busy = false
    @Published private(set) var startError: String?
    @Published private(set) var state: RxState?
    @Published private(set) var announced = false
    @Published private(set) var question: AcceptQuestion?
    @Published private(set) var shownFile: RxOffer?
    @Published private(set) var meter: MeterView?
    @Published private(set) var resumed = false
    @Published private(set) var cameraError: String?
    @Published private(set) var acceptError: String?
    @Published private(set) var refused: Set<String> = []
    @Published private(set) var refusedSeen = false
    @Published private(set) var passed: Bool?
    @Published private(set) var save: SaveState = .idle
    /// Texte ou lien reçu, à montrer comme tel (`.file` : écran de fin habituel).
    @Published private(set) var delivered: Delivered = .file
    @Published private(set) var exiting = false
    @Published private(set) var searchingSince: Date?
    @Published private(set) var captureSize: CGSize?
    @Published private(set) var details: [String] = []

    let camera = CameraController()
    private let work = DispatchQueue(label: "com.vorqalux.rx.work")
    private let pollQueue = DispatchQueue(label: "com.vorqalux.rx.poll")
    private var rx: RxSession?
    private var timer: Timer?
    private var pollInFlight = false
    private let gate = ConsentGate()
    private let meterCalc = ReceiveMeter()
    private let lockPolicy = LockPolicy()
    private var sessionBudget: Int64 = -1
    /// Fichier accepté pour cette réception (nom, taille, identifiant).
    private var acceptedOffer: RxOffer?
    private var latestOffer: RxOffer?
    private var result: RxResult?
    private var finalPath: String?
    private var foreground = true
    private var lastError: String?

    var stage: SimpleRxStage {
        SimpleReceive.stage(phase: phase, permissionGranted: permissionGranted, permissionDenied: permissionDenied,
                            hasCamera: hasCamera, busy: busy, startError: startError != nil, state: state,
                            announced: announced, question: question != nil, cameraError: cameraError != nil,
                            passed: passed, acceptFailed: acceptError != nil)
    }

    init() {
        camera.onTrouble = { [weak self] message in
            guard let self, self.phase == .capture else { return }
            self.cameraError = message
        }
        camera.onRecovered = { [weak self] in
            guard let self, self.phase == .capture else { return }
            self.cameraError = nil
        }
    }

    private static func nowMs() -> Int64 { Int64(HostClock.nowNs() / 1_000_000) }

    // MARK: - ouverture

    /// Écran ouvert : refus oubliés, autorisation de la caméra, puis réception.
    func appear() {
        gate.newScreen()
        refused = []
        checkPermission()
    }

    private func checkPermission() {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            permissionGranted = true
            open()
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .video) { granted in
                DispatchQueue.main.async {
                    self.permissionGranted = granted
                    self.permissionDenied = !granted
                    if granted { self.open() }
                }
            }
        default:
            permissionGranted = false
            permissionDenied = true
        }
    }

    /// « Autoriser la caméra » : nouvelle demande si elle est encore possible.
    func allowCamera() {
        checkPermission()
    }

    /// « Ouvrir les réglages » (refus déjà donné : iOS ne repose plus la question).
    func openSettings() {
        if let url = URL(string: UIApplication.openSettingsURLString) {
            UIApplication.shared.open(url)
        }
    }

    private func open() {
        guard phase == .setup, !busy, !exiting else { return }
        guard CameraController.backCamera() != nil else {
            hasCamera = false
            return
        }
        phase = .opening
        busy = true
        startError = nil
        cameraError = nil
        acceptError = nil
        question = nil
        passed = nil
        save = .idle
        delivered = .file
        acceptedOffer = nil
        latestOffer = nil
        result = nil
        finalPath = nil
        meter = nil
        resumed = false
        gate.newSession()
        meterCalc.reset()
        work.async {
            do {
                try RxSession.checkABI()
                let root = try RxStorage.prepareStore()
                SavedCleanup.purge(storeRoot: root)
                let free = RxStorage.freeBytes()
                // Budget PAR SESSION : la place libre (au moins 64 Mio si elle est inconnue).
                let budget = free > 0 ? UInt64(free) : UInt64(64 << 20)
                let session = try RxSession.open(storageRoot: root, diskBudget: budget)
                DispatchQueue.main.async { self.opened(session, budget: free) }
            } catch {
                DispatchQueue.main.async {
                    self.phase = .setup
                    self.busy = false
                    self.startError = "\(error)"
                    self.lastError = "\(error)"
                }
            }
        }
    }

    private func opened(_ session: RxSession, budget: Int64) {
        if exiting {
            work.async { session.destroy() }
            return
        }
        rx = session
        sessionBudget = budget
        startCamera()
    }

    private func startCamera() {
        guard let rx else { return }
        camera.setSink(rx)
        camera.start { result in
            switch result {
            case let .success(plan):
                self.captureSize = CGSize(width: Int(plan.format.width), height: Int(plan.format.height))
                self.phase = .capture
                self.busy = false
                self.cameraError = nil
                self.searchingSince = Date()
                self.lockPolicy.start(nowMs: ReceiveModel.nowMs())
                self.startPolling()
            case let .failure(error):
                self.camera.setSink(nil)
                if case .noCamera? = error as? CameraController.Failure { self.hasCamera = false }
                let doomed = self.rx
                self.rx = nil
                self.work.async { doomed?.destroy() }
                self.phase = .setup
                self.busy = false
                self.startError = "\(error)"
                self.lastError = "\(error)"
            }
        }
    }

    // MARK: - sondage (4 Hz)

    private func startPolling() {
        timer?.invalidate()
        let t = Timer(timeInterval: 0.25, repeats: true) { [weak self] _ in self?.poll() }
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }

    private func stopPolling() {
        timer?.invalidate()
        timer = nil
    }

    private func poll() {
        guard phase == .capture, let rx, !pollInFlight else { return }
        pollInFlight = true
        pollQueue.async {
            let progress: RxProgress
            do {
                progress = try rx.progress()
            } catch {
                // Poignée fermée par la bibliothèque (erreur interne) ou autre refus : l'écran
                // passe à « problème », « Réessayer » referme et rouvre la réception.
                let message = "\(error)"
                DispatchQueue.main.async {
                    self.pollInFlight = false
                    guard self.phase == .capture, !self.exiting else { return }
                    self.lastError = message
                    self.state = .error
                    self.question = nil
                    self.stopPolling()
                }
                return
            }
            let offer: RxOffer? = progress.rxState == .awaitConfirmation ? (try? rx.pendingOffer()) : nil
            let signals = (try? rx.snapshotJSON()).map(SnapshotSignals.parse) ?? SnapshotSignals()
            DispatchQueue.main.async {
                self.pollInFlight = false
                self.handle(progress, offer: offer, signals: signals)
            }
        }
    }

    private func handle(_ p: RxProgress, offer: RxOffer?, signals: SnapshotSignals) {
        guard phase == .capture, !exiting else { return }
        let now = ReceiveModel.nowMs()
        let st = p.rxState
        state = st
        latestOffer = offer
        if SimpleReceive.complete(state: st, finalFile: signals.finalFile) {
            // Dernier état dans « Détails » : c'est le dernier sondage de cette réception.
            details = detailLines(p)
            onComplete()
            return
        }

        // Consentement : rien ne commence avant « Recevoir ».
        let candidate = (st == .awaitConfirmation && !signals.finalFile) ? offer : nil
        let action = gate.onAnnounced(pending: candidate, shown: question, nowMs: now) {
            SimpleReceive.spaceForConsent(freeNow: RxStorage.freeBytes(), sessionBudget: self.sessionBudget)
        }
        switch action {
        case .none:
            break
        case let .withdraw(id):
            if question?.offer.id == id { question = nil }
        case let .ask(q):
            question = q
        case let .confirm(id):
            if question?.offer.id == id { question = nil }
            if let o = candidate, o.id == id { confirm(o) }
        }

        let isAnnounced = SimpleReceive.announced(hasSession: p.hasSession, pendingID: offer?.id, refused: gate.refusedIDs,
                                                  awaitingConsent: st == .awaitConfirmation)
        announced = isAnnounced
        shownFile = p.hasSession ? acceptedOffer : nil
        refusedSeen = st == .awaitConfirmation && offer.map { gate.isRefused($0.id) } == true
        if isAnnounced || question != nil {
            searchingSince = nil
        } else if searchingSince == nil {
            searchingSince = Date()
        }
        let m = meterCalc.update(nowMs: now, fileKey: p.hasSession ? acceptedOffer?.id : nil, progress: p, signals: signals)
        meter = m
        resumed = (signals.resumedVerifiedBytes ?? 0) > 0 || acceptedOffer?.resumable == true

        // Caméra : couleurs verrouillées et recherches de la mise au point (LockPolicy).
        switch lockPolicy.update(nowMs: now, symbols: signals.allSymbols, lensMoving: camera.lensMoving(),
                                 searching: camera.focusSearching(), questionShown: question != nil) {
        case .lock: camera.lockColorAndExposure()
        case .release: camera.releaseColorAndExposure()
        case .refocus: camera.refocus()
        case .none: break
        }
        details = detailLines(p)
    }

    private func confirm(_ offer: RxOffer) {
        guard let rx else { return }
        pollQueue.async {
            do {
                try rx.confirm(sessionID: offer.sessionID)
                DispatchQueue.main.async {
                    self.acceptedOffer = offer
                    self.acceptError = nil
                }
            } catch let e as VQError {
                DispatchQueue.main.async {
                    // Un autre fichier attendait à cet instant (deux émetteurs) : la confirmation
                    // sera refaite quand celui-ci attendra de nouveau.
                    let transient = e.code == VQ.eUnknownSession && self.latestOffer?.id != offer.id
                    if !transient { self.acceptError = "\(e)" }
                    self.lastError = "\(e)"
                }
            } catch {
                DispatchQueue.main.async { self.acceptError = "\(error)" }
            }
        }
    }

    /// « Recevoir » sur la question du fichier `id`.
    func acceptAnnounced(_ id: String) {
        guard let q = question, q.offer.id == id else { return }
        question = nil
        let waiting = latestOffer?.id == id
        gate.accept(id, nowMs: ReceiveModel.nowMs(), confirmSent: waiting)
        acceptedOffer = q.offer
        if waiting { confirm(q.offer) }
    }

    /// « Refuser » : retour à la recherche ; ce fichier n'est plus proposé pendant cette ouverture.
    func refuseAnnounced(_ id: String) {
        guard question?.offer.id == id else { return }
        gate.refuse(id)
        question = nil
        refused = gate.refusedIDs
    }

    /// Message de place insuffisante : « Réessayer » (nouvelle réception, nouveau budget) ou « Annuler ».
    func closeSpaceQuestion(_ id: String, retry: Bool, onExit: @escaping () -> Void) {
        guard question?.offer.id == id else { return }
        gate.dismiss(id)
        question = nil
        if retry { self.retry() } else { leave(onExit: onExit) }
    }

    // MARK: - fin

    private func onComplete() {
        phase = .finalizing
        question = nil
        stopPolling()
        lockPolicy.stop()
        camera.setSink(nil)
        camera.stop()
        guard let rx else { return }
        let fallbackName = acceptedOffer
        work.async {
            var res: RxResult?
            var path: String?
            var err: String?
            do {
                res = try rx.finalize()
                if res?.passed == true { path = try rx.finalPath() }
            } catch {
                err = "\(error)"
            }
            let (doneRes, donePath, doneErr) = (res, path, err)
            // Fichier vérifié du magasin privé, lu avant toute copie et avant toute suppression.
            let content = DeliveredContent.forFinal(passed: doneRes?.passed == true, path: donePath,
                                                    core: RxSession.classifyDelivered(name:bytes:))
            DispatchQueue.main.async {
                self.result = doneRes
                self.finalPath = donePath
                if let doneErr { self.lastError = doneErr }
                self.passed = doneRes?.passed == true && donePath != nil
                self.delivered = content
                self.phase = .done
                if self.passed == true, let p = donePath, let r = doneRes {
                    self.saveToFiles(path: p, result: r, offer: fallbackName)
                }
            }
        }
    }

    /// Copie le fichier publié dans Documents (nom assaini, sans écraser), relit son SHA-256 et
    /// le compare à celui que la bibliothèque a relu ; copie vérifiée : la session du magasin
    /// sera supprimée à la fermeture.
    private func saveToFiles(path: String, result res: RxResult, offer: RxOffer?) {
        save = .saving
        work.async {
            let source = URL(fileURLWithPath: path)
            var wanted = source.lastPathComponent
            if let offer, !offer.nameTruncated, !offer.name.isEmpty { wanted = offer.name }
            wanted = FileNames.safe(wanted)
            let docs = RxStorage.documentsURL
            let fm = FileManager.default
            let name = FileNames.unique(wanted) { fm.fileExists(atPath: docs.appendingPathComponent($0).path) }
            let dest = docs.appendingPathComponent(name)
            var outcome: SaveState
            do {
                try fm.copyItem(at: source, to: dest)
                let digest = try RxStorage.sha256(of: dest)
                if digest == res.sha256 {
                    outcome = .saved(SavedFile(url: dest, name: name, wanted: wanted, size: res.fileSize))
                    SavedCleanup.add(Hex.string(res.sessionID))
                } else {
                    try? fm.removeItem(at: dest)
                    outcome = .mismatch
                }
            } catch {
                try? fm.removeItem(at: dest)
                outcome = .failed
            }
            let final = outcome
            DispatchQueue.main.async { self.save = final }
        }
    }

    /// « Réessayer » après un échec d'enregistrement.
    func retrySave() {
        guard let path = finalPath, let res = result else { return }
        saveToFiles(path: path, result: res, offer: acceptedOffer)
    }

    // MARK: - sortie, nouvel essai, arrière-plan

    /// Quitte : caméra relâchée, réception fermée (tout est durable), sessions copiées supprimées.
    func leave(onExit: @escaping () -> Void) {
        exiting = true
        // Fichier publié : la copie du magasin est supprimée à la fermeture, que l'enregistrement
        // dans Fichiers ait réussi (la copie vérifiée suffit) ou échoué (sinon elle resterait
        // invisible et jamais effacée ; la personne a vu le message d'échec avant « Terminer »).
        if passed == true, let r = result {
            SavedCleanup.add(Hex.string(r.sessionID))
        }
        stopPolling()
        lockPolicy.stop()
        camera.setSink(nil)
        camera.stop()
        let doomed = rx
        rx = nil
        work.async {
            doomed?.destroy()
            if let root = try? RxStorage.prepareStore() { SavedCleanup.purge(storeRoot: root) }
            DispatchQueue.main.async {
                self.phase = .setup
                self.busy = false
                onExit()
            }
        }
    }

    /// « Réessayer » : réception refermée puis rouverte (le même fichier revu reprend où il en était).
    func retry() {
        if phase == .capture && cameraError != nil && state != .error && acceptError == nil {
            // Caméra seule en cause : elle est relancée.
            cameraError = nil
            camera.stop { self.startCamera() }
            return
        }
        stopPolling()
        lockPolicy.stop()
        camera.setSink(nil)
        camera.stop()
        let doomed = rx
        rx = nil
        busy = true
        work.async {
            doomed?.destroy()
            if let root = try? RxStorage.prepareStore() { SavedCleanup.purge(storeRoot: root) }
            DispatchQueue.main.async {
                self.busy = false
                self.phase = .setup
                self.startError = nil
                self.open()
            }
        }
    }

    /// Premier plan / arrière-plan : en arrière-plan, caméra relâchée et réception en pause
    /// (données rendues durables) ; au retour, reprise.
    func setForeground(_ fg: Bool) {
        guard fg != foreground else { return }
        foreground = fg
        guard phase == .capture, let rx else { return }
        if !fg {
            stopPolling()
            lockPolicy.stop()
            camera.setSink(nil)
            camera.stop()
            work.async { try? rx.pause() }
        } else {
            work.async {
                try? rx.resume()
                DispatchQueue.main.async {
                    guard self.phase == .capture, self.rx === rx else { return }
                    self.startCamera()
                }
            }
        }
    }

    // MARK: - détails

    private func detailLines(_ p: RxProgress) -> [String] {
        var lines: [String] = []
        if let plan = camera.plan {
            let f = plan.format
            let fourcc = f.pixelFormat == CameraPlanner.fullRange ? "420f" : "420v"
            switch plan.exposure {
            case let .manual(d, iso):
                lines.append("Caméra : \(f.width) × \(f.height), \(Int(plan.fps)) i/s, \(fourcc), pose \(Double(d) / 1_000_000) ms, ISO \(Int(iso))")
            case let .automatic(bias):
                lines.append("Caméra : \(f.width) × \(f.height), \(Int(plan.fps)) i/s, \(fourcc), exposition automatique \(bias) IL puis verrouillée")
            }
        }
        lines.append("Couleurs verrouillées : \(lockPolicy.locked ? "oui" : "non") ; recherches de mise au point demandées : \(lockPolicy.refocuses)")
        lines.append("État : \(p.state) ; morceaux \(p.chunksVerified) / \(p.chunkCount) ; symboles \(p.symbolsUseful) / \(p.symbolsNeeded)")
        let c = camera.counters()
        lines.append("Images : soumises \(c.submitted), file pleine \(c.queueFull), perdues par la caméra \(c.dropped), traitées \(p.framesProcessed)")
        lines.append(contentsOf: camera.actualFacts())
        if let e = lastError { lines.append("Dernière erreur : \(e)") }
        if let e = cameraError { lines.append("Caméra : \(e)") }
        return lines
    }
}
