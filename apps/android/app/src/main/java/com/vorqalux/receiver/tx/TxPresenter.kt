package com.vorqalux.receiver.tx

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Paint
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.view.Choreographer
import android.view.SurfaceHolder
import androidx.core.graphics.createBitmap
import java.nio.ByteBuffer
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Présentation de l'émission calée sur la synchronisation verticale.
 *
 * Chemin d'affichage : `SurfaceView` de la fenêtre entière (tampon à la taille de la surface, en
 * pixels physiques ; la barre d'application de l'habillage est une vue posée par-dessus, hors de
 * la zone de la trame), dessin par `SurfaceHolder.lockHardwareCanvas` à CHAQUE rafraîchissement : fond noir,
 * puis l'image de l'état affiché, un `Bitmap` ARGB_8888 (R = V = B = luminance, A = 255) posé à un
 * décalage entier, sans matrice ni filtrage (`Paint` sans filtrage, sans lissage, sans tramage) :
 * un pixel de l'image = un pixel du tampon. Redessiner à chaque rafraîchissement garde l'écran à
 * sa fréquence (pas de baisse adaptative faute de contenu nouveau) et donne un instant
 * d'acquisition par rafraîchissement, comme la boucle Fifo de l'émetteur de bureau.
 *
 * Deux fils :
 * - présentation (`vq-tx-present`, priorité URGENT_DISPLAY) : rappels `Choreographer` sur son
 *   `Looper` ; à chaque synchronisation verticale, `nativeOnVsync(instant)` dit s'il faut montrer
 *   l'image en attente ; jamais de copie lourde ni d'attente sur ce fil ;
 * - travail (`vq-tx-stage`) : `nativeStage` écrit l'état suivant dans un tampon direct, copie dans
 *   l'image d'affichage libre (`copyPixelsFromBuffer`), puis `nativeCommit` la rend montrable.
 *
 * Arrêt : [stop] (tout fil) lève un drapeau lu à chaque rappel et fait dessiner une image noire en
 * tête de file ; l'appelant demande aussi `nativeStop` (immédiat) et couvre l'écran d'une vue
 * sombre ; [release] attend la fin des deux fils (hors du fil principal).
 *
 * NOT RUN sur appareil : ce chemin est compilé, jamais exécuté dans le lot.
 */
class TxPresenter(private val holder: SurfaceHolder, private val listener: Listener) {
    interface Listener {
        /** Mesure terminée : instants des synchronisations verticales (fil de présentation). */
        fun onCalibrated(frameTimesNs: LongArray)

        /** Premier état prêt : la présentation de l'émission commence (fil de travail). */
        fun onEmitStarted()

        /** Fin de la production ou erreur ; l'image noire est déjà dessinée (fil quelconque). */
        fun onEnded(cause: StopCause, detail: String?)
    }

    /** Comptes du côté Android (retards de rappel, échecs de dessin), lus après [release]. */
    data class Stats(
        val framesDrawn: Long,
        val lateCallbacks: Long,
        val drawFailures: Long,
        val fillsDone: Long,
        val fillMsMax: Double,
    )

    private enum class Mode { IDLE, CALIBRATE, DARK, EMIT }

    private val presentThread = HandlerThread("vq-tx-present", Process.THREAD_PRIORITY_URGENT_DISPLAY).apply { start() }
    private val present = Handler(presentThread.looper)
    private val workerThread = HandlerThread("vq-tx-stage", Process.THREAD_PRIORITY_DISPLAY).apply { start() }
    private val worker = Handler(workerThread.looper)

    @Volatile private var stopped = false

    /** Faux dès que la surface est détruite : plus aucun dessin, même noir. */
    @Volatile private var surfaceValid = true

    @Volatile private var endedSignalled = false

    // --- Fil de présentation seulement.
    private var choreographer: Choreographer? = null
    private var mode = Mode.IDLE
    private val times = ArrayList<Long>()
    private var calibrateTarget = 0
    private var handle = 0L
    private var rect: TxFrame.Rect? = null
    private var bitmaps: Array<Bitmap>? = null
    private var front = -1
    private var nextSlot = 0
    private var periodNs = 8_333_333L
    private var framesDrawn = 0L
    private var lateCallbacks = 0L
    private var drawFailures = 0L

    // --- Fil de travail seulement.
    private var staging: ByteBuffer? = null
    private var fillsDone = 0L
    private var fillMsMax = 0.0

    private val paint = Paint().apply {
        isFilterBitmap = false
        isAntiAlias = false
        isDither = false
    }

    private val frameCallback = Choreographer.FrameCallback { t -> onFrame(t) }

    private fun choreographer(): Choreographer = choreographer ?: Choreographer.getInstance().also { choreographer = it }

    /** Mesure de la cadence sur [frames] rafraîchissements (image noire à chacun), puis image noire continue. */
    fun calibrate(frames: Int) {
        present.post {
            if (stopped) return@post
            mode = Mode.CALIBRATE
            times.clear()
            calibrateTarget = frames
            choreographer().postFrameCallback(frameCallback)
        }
    }

    /**
     * Démarre l'émission de la poignée [handle] dans le rectangle [frame] de la surface (trame de
     * la règle partagée à son origine dans la zone, dimensions de la réponse native) à la cadence mesurée
     * [hz] : images allouées et premier état préparé sur le fil de travail (attente bornée à 60 s),
     * puis présentation.
     */
    fun emit(handle: Long, frame: TxFrame.Rect, hz: Double) {
        worker.post {
            if (stopped) return@post
            val bms: Array<Bitmap> = try {
                staging = ByteBuffer.allocateDirect(frame.width * frame.height * 4)
                Array(2) {
                    createBitmap(frame.width, frame.height, Bitmap.Config.ARGB_8888).apply { setHasAlpha(false) }
                }
            } catch (e: OutOfMemoryError) {
                staging = null
                signalEnd(StopCause.ERROR, "mémoire insuffisante pour les images de la trame")
                return@post
            }
            present.post {
                this.handle = handle
                this.rect = frame
                this.bitmaps = bms
                this.periodNs = (1e9 / hz).toLong()
                nextSlot = 0
            }
            // Amorçage : premier état dans l'emplacement 0 (le fil de présentation ne le montre
            // qu'après nativeCommit).
            when (val r = fill(handle, bms[0], 60_000L, retry = false)) {
                TxNative.STAGE_STAGED -> present.post {
                    if (!stopped) {
                        mode = Mode.EMIT
                        listener.onEmitStarted()
                    }
                }
                TxNative.STAGE_STOPPED -> Unit
                TxNative.STAGE_NOT_READY -> signalEnd(StopCause.ERROR, "aucun état prêt en 60 s")
                TxNative.STAGE_ENDED -> signalEnd(StopCause.ERROR, "production finie avant le premier état")
                else -> signalEnd(StopCause.ERROR, "amorçage : code $r")
            }
        }
    }

    /** Arrêt immédiat de la présentation (tout fil) : plus aucun état n'est dessiné. */
    fun stop() {
        stopped = true
        present.postAtFrontOfQueue {
            mode = Mode.IDLE
            choreographer?.removeFrameCallback(frameCallback)
            draw(null)
        }
    }

    /**
     * La surface va être détruite (appelé dans `surfaceDestroyed`, fil principal) : arrêt, et
     * attente bornée que le fil de présentation ait fini son dessin en cours ; plus rien n'est
     * dessiné ensuite (contrat de `SurfaceHolder.Callback`).
     */
    fun surfaceGone() {
        surfaceValid = false
        stopped = true
        val idle = CountDownLatch(1)
        present.postAtFrontOfQueue {
            mode = Mode.IDLE
            choreographer?.removeFrameCallback(frameCallback)
            idle.countDown()
        }
        idle.await(500, TimeUnit.MILLISECONDS)
    }

    /** Arrête et attend la fin des deux fils (bloquant : hors du fil principal) ; rend les comptes. */
    fun release(): Stats {
        stop()
        val presentDone = CountDownLatch(1)
        present.post { presentDone.countDown() }
        presentDone.await(2, TimeUnit.SECONDS)
        presentThread.quitSafely()
        workerThread.quitSafely()
        presentThread.join(2_000)
        workerThread.join(5_000)
        val s = Stats(framesDrawn, lateCallbacks, drawFailures, fillsDone, fillMsMax)
        if (!workerThread.isAlive && !presentThread.isAlive) {
            bitmaps?.forEach { it.recycle() }
            bitmaps = null
            staging = null
        }
        return s
    }

    private fun signalEnd(cause: StopCause, detail: String?) {
        if (endedSignalled) return
        endedSignalled = true
        listener.onEnded(cause, detail)
    }

    /**
     * Fil de travail : écrit l'état suivant dans [bm] et le rend montrable. [retry] : en régime,
     * réessaie par tranches de 20 ms tant qu'aucun état n'est prêt (arrêt relu entre elles) ;
     * sinon un seul appel borné par [timeoutMs] (amorçage). Rend [TxNative.STAGE_STAGED] si l'état
     * est validé, sinon le code qui a arrêté (STOPPED, ENDED, NOT_READY, BUSY ou négatif).
     */
    private fun fill(handle: Long, bm: Bitmap, timeoutMs: Long, retry: Boolean): Int {
        val buf = staging ?: return TxNative.STAGE_STOPPED
        var timeout = timeoutMs
        while (!stopped) {
            buf.rewind()
            val t0 = System.nanoTime()
            when (val r = TxNative.nativeStage(handle, buf, TxNative.PIXEL_RGBA8888, timeout)) {
                TxNative.STAGE_STAGED -> {
                    if (stopped) return TxNative.STAGE_STOPPED
                    buf.rewind()
                    bm.copyPixelsFromBuffer(buf)
                    bm.prepareToDraw()
                    fillsDone++
                    fillMsMax = maxOf(fillMsMax, (System.nanoTime() - t0) / 1e6)
                    return when (val c = TxNative.nativeCommit(handle)) {
                        1 -> TxNative.STAGE_STAGED
                        0 -> TxNative.STAGE_STOPPED
                        else -> {
                            signalEnd(StopCause.ERROR, "nativeCommit : code $c")
                            c
                        }
                    }
                }
                TxNative.STAGE_NOT_READY -> if (retry) timeout = 20L else return r
                TxNative.STAGE_ENDED, TxNative.STAGE_STOPPED, TxNative.STAGE_BUSY -> return r
                else -> {
                    signalEnd(StopCause.ERROR, "nativeStage : code $r")
                    return r
                }
            }
        }
        return TxNative.STAGE_STOPPED
    }

    private fun onFrame(t: Long) {
        if (stopped) {
            draw(null)
            return
        }
        // Retard du rappel : plus d'une période après la synchronisation verticale.
        if (System.nanoTime() - t > periodNs) lateCallbacks++
        when (mode) {
            Mode.IDLE -> return
            Mode.CALIBRATE -> {
                times += t
                draw(null)
                if (times.size >= calibrateTarget) {
                    mode = Mode.DARK
                    listener.onCalibrated(times.toLongArray())
                }
            }
            Mode.DARK -> draw(null)
            Mode.EMIT -> if (!emitFrame(t)) return
        }
        choreographer().postFrameCallback(frameCallback)
    }

    /** Un rafraîchissement d'émission ; faux si la boucle s'arrête. */
    private fun emitFrame(t: Long): Boolean {
        val bms = bitmaps ?: return false
        when (val v = TxNative.nativeOnVsync(handle, t)) {
            TxNative.VSYNC_SHOW -> {
                front = nextSlot
                nextSlot = 1 - front
                // L'ancienne image affichée est libre dès que celle-ci est soumise.
                val slot = nextSlot
                val h = handle
                worker.post { if (!stopped) fill(h, bms[slot], 0L, retry = true) }
            }
            TxNative.VSYNC_KEEP, TxNative.VSYNC_UNDERFLOW, TxNative.VSYNC_NOT_STARTED -> Unit
            TxNative.VSYNC_FINISHED -> {
                draw(null)
                signalEnd(StopCause.END, null)
                return false
            }
            TxNative.VSYNC_STOPPED -> {
                draw(null)
                return false
            }
            else -> {
                draw(null)
                signalEnd(StopCause.ERROR, "nativeOnVsync : code $v")
                return false
            }
        }
        draw(if (front >= 0) bms[front] else null)
        return true
    }

    /** Dessine le fond noir et, s'il y en a une, l'image de l'état au décalage de la trame. */
    private fun draw(bm: Bitmap?) {
        if (!surfaceValid) return
        val canvas = try {
            holder.lockHardwareCanvas()
        } catch (e: RuntimeException) {
            null
        }
        if (canvas == null) {
            drawFailures++
            if (drawFailures == 30L && mode == Mode.EMIT) signalEnd(StopCause.SURFACE_LOST, "surface indisponible")
            return
        }
        try {
            canvas.drawColor(Color.BLACK)
            val r = rect
            if (bm != null && r != null && !stopped) canvas.drawBitmap(bm, r.left.toFloat(), r.top.toFloat(), paint)
        } finally {
            try {
                holder.unlockCanvasAndPost(canvas)
                framesDrawn++
            } catch (e: RuntimeException) {
                drawFailures++
            }
        }
    }
}
