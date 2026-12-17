import Foundation
import Metal

/// Tampons d'images de l'émission et fil de travail qui les remplit (vqtx_stage, BLOQUANT au
/// plus `timeoutMs`, jamais sur le fil principal).
///
/// Trois tampons Metal partagés (RGBA8, l'état en (l, l, l, 255)) : un état réservé puis
/// rendu montrable (`pending`), au plus un en cours de copie par le processeur graphique, un
/// libre pour le suivant. L'ordre « commit puis pending » est fait sous le verrou : quand
/// vqtx_on_vsync rend SHOW sur le fil principal, `takePending` attend la fin de ce bloc et trouve
/// toujours l'état montrable.
final class StageLoop: @unchecked Sendable {
    private let cond = NSCondition()
    private var free: [Int]
    private var pending: Int?
    private var running = true
    /// Issue de la fin de production (lue après la fin du fil).
    private(set) var ended: TxStage?
    private(set) var error: VQError?

    /// Erreur de vqtx_stage rangée par le fil de travail (lue par le fil principal à chaque
    /// rafraîchissement : l'émission s'arrête au lieu de figer le dernier état).
    var failure: VQError? {
        cond.lock()
        defer { cond.unlock() }
        return error
    }

    init(count: Int) {
        free = Array(0..<count)
    }

    /// Boucle du fil de travail.
    func run(tx: TxSession, buffers: [MTLBuffer], length: Int, timeoutMs: UInt32 = 50) {
        while true {
            cond.lock()
            while running && (pending != nil || free.isEmpty) { cond.wait() }
            if !running {
                cond.unlock()
                return
            }
            let idx = free.removeFirst()
            cond.unlock()

            let outcome: TxStage
            do {
                outcome = try tx.stage(into: buffers[idx].contents(), length: length, format: VQ.pixelRGBA8, timeoutMs: timeoutMs)
            } catch let e as VQError {
                finish(idx, error: e)
                return
            } catch {
                finish(idx, error: VQError(code: VQ.eInternal, call: "vqtx_stage", message: "\(error)"))
                return
            }

            cond.lock()
            switch outcome {
            case .staged:
                // Sous le verrou : voir la note de la classe.
                let committed = (try? tx.commit()) ?? false
                if committed { pending = idx } else { free.append(idx) }
                cond.broadcast()
                cond.unlock()
            case .notReady:
                free.append(idx)
                cond.unlock()
            case .busy:
                free.append(idx)
                cond.unlock()
                Thread.sleep(forTimeInterval: 0.001)
            default:
                free.append(idx)
                ended = outcome
                running = false
                cond.broadcast()
                cond.unlock()
                return
            }
        }
    }

    private func finish(_ idx: Int, error: VQError) {
        cond.lock()
        free.append(idx)
        self.error = error
        running = false
        cond.broadcast()
        cond.unlock()
    }

    /// Fil principal, après VQTX_VSYNC_SHOW : le tampon de l'état montrable.
    func takePending() -> Int? {
        cond.lock()
        defer { cond.unlock() }
        let p = pending
        pending = nil
        cond.broadcast()
        return p
    }

    /// Copie vers l'écran terminée : le tampon redevient libre.
    func release(_ idx: Int) {
        cond.lock()
        free.append(idx)
        cond.broadcast()
        cond.unlock()
    }

    func stop() {
        cond.lock()
        running = false
        cond.broadcast()
        cond.unlock()
    }
}
