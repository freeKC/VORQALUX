package com.vorqalux.receiver.camera.multi

import android.content.Context
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Assemblage de l'acquisition multicapteur : fil de contrôle `vq-mc-control`, chien de garde,
 * supervision et source Camera2. Le puits [sink] est fourni par l'appelant et n'est jamais
 * recréé : la progression de réception qu'il porte survit à tous les redémarrages et replis.
 *
 * Replis : la supervision réduit l'ensemble des sources ; le plan est alors restreint à ces
 * sources ([MultiCapturePlanner.restrict]), mêmes tailles, formats et use cases.
 */
class MultiCaptureController(
    context: Context,
    val plan: CapturePlan,
    val sink: SensorFrameSink,
    watchdogConfig: WatchdogConfig = WatchdogConfig(),
    gate: SourceGate = SourceGate.OPEN,
    private val listener: (Any) -> Unit = {},
) {
    private val thread = HandlerThread("vq-mc-control").also { it.start() }
    val handler = Handler(thread.looper)
    val clock: () -> Long = { SystemClock.elapsedRealtime() }
    val watchdog = CaptureWatchdog(watchdogConfig)
    val counters = SourceCounters()
    val sync = SyncAccumulator()
    val source = MultiCameraSource(
        context = context,
        planFor = { keep -> MultiCapturePlanner.restrict(plan, keep) ?: plan },
        sink = sink,
        watchdog = watchdog,
        counters = counters,
        sync = sync,
        control = handler,
        clock = clock,
        gate = gate,
        events = { listener(it) },
    )
    val supervisor = CaptureSupervisor(
        watchdog = watchdog,
        source = source,
        scheduler = { delayMs, task -> handler.postDelayed(task, delayMs) },
        clock = clock,
        tickMs = TICK_MS,
        listener = { listener(it) },
    )

    init {
        source.onConfigured = { supervisor.onConfigured(it) }
        source.onFailure = { gen, kind, detail -> supervisor.onFailure(gen, kind, detail) }
    }

    @Volatile private var sentinelOn = false
    @Volatile private var beatMs = 0L

    /**
     * Veille du fil de contrôle (`vq-mc-veille`) : les appels Camera2 synchrones (openCamera,
     * createCaptureSession, setRepeatingRequest…) s'exécutent sur le même fil que le chien de garde ;
     * si l'un d'eux reste bloqué (HAL figé, éviction de l'ancien client), plus aucune décision n'est
     * prise. La veille ne corrige rien : elle TRACE le retard ([SupervisorEvent.ControlThreadLate])
     * pour que l'essai sur l'appareil dise si ce risque se réalise.
     */
    private val sentinel = Thread({
        var lastSent = 0L
        var reported = false
        var waiting = false
        while (sentinelOn) {
            val now = clock()
            if (!waiting || beatMs >= lastSent) {
                // Battement précédent traité : on en envoie un autre.
                reported = false
                waiting = true
                lastSent = now
                handler.post { beatMs = clock() }
            } else if (!reported && now - lastSent >= CONTROL_LATE_MS) {
                reported = true
                listener(SupervisorEvent.ControlThreadLate(now, now - lastSent))
            }
            try {
                Thread.sleep(SENTINEL_PERIOD_MS)
            } catch (e: InterruptedException) {
                return@Thread
            }
        }
    }, "vq-mc-veille")

    fun start() {
        sentinelOn = true
        sentinel.isDaemon = true
        sentinel.start()
        handler.post { supervisor.start(plan.sources, plan.fallbackOrder) }
    }

    fun pause() {
        handler.post { supervisor.pause() }
    }

    fun resume() {
        handler.post { supervisor.resume() }
    }

    /** Exécute [task] sur le fil de contrôle après [delayMs]. */
    fun post(delayMs: Long, task: Runnable) {
        handler.postDelayed(task, delayMs)
    }

    /** Arrête la capture et libère les fils (bloquant, au plus ≈ [timeoutMs] + 1 s). */
    fun stop(timeoutMs: Long = 4_000) {
        val done = CountDownLatch(1)
        if (!handler.post {
                supervisor.stop()
                done.countDown()
            }
        ) {
            done.countDown()
        }
        done.await(2, TimeUnit.SECONDS)
        sentinelOn = false
        sentinel.interrupt()
        source.release(timeoutMs)
        thread.quitSafely()
        thread.join(1_000)
    }

    companion object {
        const val TICK_MS = 250L
        const val SENTINEL_PERIOD_MS = 1_000L
        /** Retard du fil de contrôle au-delà duquel la veille le signale. */
        const val CONTROL_LATE_MS = 2_000L
    }
}
