package com.vorqalux.receiver

import com.vorqalux.receiver.camera.multi.CaptureSupervisor
import com.vorqalux.receiver.camera.multi.CaptureWatchdog
import com.vorqalux.receiver.camera.multi.ControlScheduler
import com.vorqalux.receiver.camera.multi.FaultKind
import com.vorqalux.receiver.camera.multi.RestartableSource
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.SourceState
import com.vorqalux.receiver.camera.multi.StatsFrameSink
import com.vorqalux.receiver.camera.multi.SupervisorEvent
import com.vorqalux.receiver.camera.multi.WatchDecision
import com.vorqalux.receiver.camera.multi.WatchPhase
import com.vorqalux.receiver.camera.multi.WatchdogConfig
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer
import java.util.PriorityQueue

/**
 * Chien de garde et supervision de l'acquisition multicapteur, pilotés par une horloge injectée
 * (aucune attente réelle) : blocage total, blocage d'une source, puits lent, pause volontaire,
 * rappels obsolètes, temporisation progressive, redémarrages bornés, repli 3 → 2 → 1, puits et
 * progression conservés à travers les redémarrages.
 */
class CaptureWatchdogTest {
    private val cfg = WatchdogConfig(
        stallMs = 3_000,
        firstFrameGraceMs = 4_000,
        startTimeoutMs = 10_000,
        backoffMs = listOf(500, 1_000, 2_000),
        maxRestartsPerLevel = 2,
        maxRestartsPerWindow = 10,
        // Temporisation minimale après blocage du HAL neutralisée ici (éprouvée à part).
        halStallMinBackoffMs = 0,
        stableMs = 30_000,
    )

    /** Images de [sources] toutes les 33 ms de [from] à [to] (exclu), tick toutes les 250 ms ; rend les décisions non nulles. */
    private fun run(
        wd: CaptureWatchdog,
        gen: Int,
        from: Long,
        to: Long,
        sources: List<Int>,
        delivered: Boolean = true,
    ): List<Pair<Long, WatchDecision>> {
        val out = mutableListOf<Pair<Long, WatchDecision>>()
        var t = from
        while (t < to) {
            if ((t - from) % 33 == 0L) for (s in sources) wd.onFrame(gen, s, t, delivered)
            if (t % 250 == 0L) {
                val d = wd.tick(t)
                if (d != WatchDecision.None) out += t to d
            }
            t++
        }
        return out
    }

    private fun started(sources: List<Int> = listOf(0, 1, 2), order: List<Int> = listOf(2, 0, 1), c: WatchdogConfig = cfg): Pair<CaptureWatchdog, Int> {
        val wd = CaptureWatchdog(c)
        val gen = wd.begin(sources, order, 0)
        assertTrue(wd.onConfigured(gen, 100))
        return wd to gen
    }

    @Test
    fun healthyCaptureNeverRestarts() {
        val (wd, gen) = started()
        assertEquals(SourceState.WAITING, wd.stateOf(0, 100))
        assertTrue(run(wd, gen, 100, 60_000, listOf(0, 1, 2)).isEmpty())
        assertEquals(WatchPhase.RUNNING, wd.phase)
        assertTrue(wd.statuses(60_000).all { it.state == SourceState.OK })
        assertTrue(wd.allActiveStarted())
    }

    @Test
    fun totalStallIsAHalStallAndRestartsAfterTheThreshold() {
        val (wd, gen) = started()
        assertTrue(run(wd, gen, 100, 10_000, listOf(0, 1, 2)).isEmpty())
        // Plus aucune image : dernière vers 9 999 ms.
        val d = run(wd, gen, 10_000, 20_000, emptyList())
        assertEquals(1, d.size)
        val (at, r) = d[0]
        r as WatchDecision.Restart
        assertTrue("détecté à $at", at in 13_000..13_250)
        assertEquals(FaultKind.HAL_STALL_ALL, r.kind)
        assertEquals(listOf(0, 1, 2), r.stalled)
        assertEquals(listOf(0, 1, 2), r.sources)
        assertEquals(500, r.delayMs)
        assertEquals(gen + 1, r.generation)
        assertNull(r.dropped)
        assertEquals(WatchPhase.RESTART_PENDING, wd.phase)
    }

    @Test
    fun oneSilentSourceIsASourceStall() {
        val (wd, gen) = started()
        run(wd, gen, 100, 10_000, listOf(0, 1, 2))
        val d = run(wd, gen, 10_000, 20_000, listOf(0, 1))
        val r = d.single().second as WatchDecision.Restart
        assertEquals(FaultKind.SOURCE_STALL, r.kind)
        assertEquals(listOf(2), r.stalled)
    }

    @Test
    fun sourceThatNeverStartsIsCaughtAfterTheFirstFrameGrace() {
        val (wd, gen) = started()
        val d = run(wd, gen, 100, 10_000, listOf(0, 1))
        val (at, r) = d.single()
        assertTrue("détecté à $at", at in 4_100..4_350)
        assertEquals(listOf(2), (r as WatchDecision.Restart).stalled)
    }

    @Test
    fun slowSinkIsReportedButNeverRestarts() {
        val (wd, gen) = started()
        run(wd, gen, 100, 10_000, listOf(0, 1, 2))
        assertTrue(run(wd, gen, 10_000, 30_000, listOf(0, 1, 2), delivered = false).isEmpty())
        assertEquals(SourceState.SLOW_SINK, wd.stateOf(0, 30_000))
        assertTrue(wd.statuses(30_000).all { it.refused > 0 })
        // Le puits se remet : retour à OK.
        run(wd, gen, 30_000, 31_000, listOf(0, 1, 2))
        assertEquals(SourceState.OK, wd.stateOf(0, 31_000))
    }

    @Test
    fun voluntaryPauseIsNotAStall() {
        val (wd, gen) = started()
        run(wd, gen, 100, 10_000, listOf(0, 1, 2))
        assertTrue(wd.pause(10_000))
        assertTrue(run(wd, gen, 10_000, 60_000, emptyList()).isEmpty())
        assertEquals(SourceState.PAUSED, wd.stateOf(1, 60_000))
        assertTrue(wd.resume(60_000))
        // Après la reprise : délai de première image, puis détection normale.
        assertTrue(run(wd, gen, 60_000, 64_000, emptyList()).isEmpty())
        val r = run(wd, gen, 64_000, 65_000, emptyList()).single().second as WatchDecision.Restart
        assertEquals(FaultKind.HAL_STALL_ALL, r.kind)
    }

    @Test
    fun staleCallbacksAreNeutralised() {
        val (wd, gen) = started()
        run(wd, gen, 100, 10_000, listOf(0, 1, 2))
        val r = run(wd, gen, 10_000, 14_000, emptyList()).single().second as WatchDecision.Restart
        val g2 = r.generation
        // Rappels de l'ancienne génération : sans effet.
        assertFalse(wd.onFrame(gen, 0, 14_000, true))
        assertFalse(wd.onConfigured(gen, 14_000))
        assertFalse(wd.onFailure(gen, FaultKind.DEVICE_ERROR, "erreur tardive"))
        assertFalse(wd.reopen(gen, 14_000))
        // Pas de second redémarrage pendant le premier.
        assertTrue(run(wd, g2, 14_000, 20_000, emptyList()).isEmpty())
        // Une seule réouverture pour la génération de la décision.
        assertTrue(wd.reopen(g2, 20_000))
        assertFalse(wd.reopen(g2, 20_001))
        assertTrue(wd.onConfigured(g2, 20_500))
        assertTrue(run(wd, g2, 20_500, 30_000, listOf(0, 1, 2)).isEmpty())
        assertEquals(WatchPhase.RUNNING, wd.phase)
    }

    @Test
    fun backoffGrowsAndTotalRestartsAreBounded() {
        val c = cfg.copy(maxRestartsPerLevel = 10, maxRestartsPerWindow = 4, minSources = 3)
        val (wd, g0) = started(c = c)
        var gen = g0
        var t = 100L
        val delays = mutableListOf<Long>()
        var last: WatchDecision? = null
        repeat(6) {
            val d = run(wd, gen, t, t + 6_000, emptyList()).firstOrNull()?.second ?: return@repeat
            last = d
            if (d !is WatchDecision.Restart) return@repeat
            delays += d.delayMs
            gen = d.generation
            t += 6_000 + d.delayMs
            assertTrue(wd.reopen(gen, t))
            assertTrue(wd.onConfigured(gen, t + 100))
            t += 100
        }
        assertEquals(listOf(500L, 1_000L, 2_000L, 2_000L), delays)
        assertTrue(last is WatchDecision.GiveUp)
        assertEquals(WatchPhase.FAILED, wd.phase)
        assertEquals(WatchDecision.None, wd.tick(t + 10_000))
    }

    @Test
    fun repeatedStallsFallBackFromThreeToTwoToOneSensorThenGiveUp() {
        val (wd, g0) = started()
        var gen = g0
        var t = 100L
        val dropped = mutableListOf<Int>()
        val counts = mutableListOf<Int>()
        var end: WatchDecision? = null
        // À chaque génération, la première source active reste muette : 0, puis 1, puis 2.
        for (round in 0 until 12) {
            val alive = wd.active.drop(1)
            val d = run(wd, gen, t, t + 8_000, alive).firstOrNull()?.second ?: error("aucune décision au tour $round")
            if (d is WatchDecision.GiveUp) {
                end = d
                break
            }
            d as WatchDecision.Restart
            d.dropped?.let { dropped += it }
            counts += d.sources.size
            gen = d.generation
            t += 8_000 + d.delayMs
            assertTrue(wd.reopen(gen, t))
            assertTrue(wd.onConfigured(gen, t + 100))
            t += 100
        }
        // Les sources muettes sont abandonnées dans l'ordre où elles se sont tues : 0, puis 1.
        assertEquals(listOf(0, 1), dropped)
        assertEquals(listOf(3, 3, 2, 2, 1, 1), counts)
        assertNotNull(end)
        assertTrue((end as WatchDecision.GiveUp).reason.contains("plus de repli"))
        assertEquals(2, wd.fallbacks)
    }

    @Test
    fun totalStallsFallBackInFallbackOrder() {
        val (wd, g0) = started(order = listOf(2, 0, 1))
        var gen = g0
        var t = 100L
        val dropped = mutableListOf<Int?>()
        repeat(5) {
            val d = run(wd, gen, t, t + 8_000, emptyList()).first().second as WatchDecision.Restart
            dropped += d.dropped
            gen = d.generation
            t += 8_000 + d.delayMs
            wd.reopen(gen, t)
            wd.onConfigured(gen, t + 100)
            t += 100
        }
        assertEquals(listOf(null, null, 2, null, 0), dropped)
        assertEquals(listOf(1), wd.active)
    }

    @Test
    fun stableRunResetsConsecutiveRestarts() {
        val (wd, g0) = started()
        run(wd, g0, 100, 5_000, listOf(0, 1, 2))
        val r = run(wd, g0, 5_000, 10_000, emptyList()).single().second as WatchDecision.Restart
        assertEquals(1, wd.restartsAtLevel)
        assertTrue(wd.reopen(r.generation, 10_000))
        assertTrue(wd.onConfigured(r.generation, 10_100))
        run(wd, r.generation, 10_100, 41_000, listOf(0, 1, 2))
        assertEquals(0, wd.restartsAtLevel)
        assertEquals(1, wd.restartsTotal)
    }

    @Test
    fun startTimeoutAndDeviceErrorsRestart() {
        val wd = CaptureWatchdog(cfg)
        val gen = wd.begin(listOf(0), listOf(0), 0)
        assertEquals(WatchDecision.None, wd.tick(9_999))
        val r = wd.tick(10_001) as WatchDecision.Restart
        assertEquals(FaultKind.START_TIMEOUT, r.kind)
        assertTrue(r.generation > gen)

        val (wd2, g2) = started()
        run(wd2, g2, 100, 2_000, listOf(0, 1, 2))
        assertTrue(wd2.onFailure(g2, FaultKind.DEVICE_ERROR, "erreur caméra 4"))
        val e = wd2.tick(2_000) as WatchDecision.Restart
        assertEquals(FaultKind.DEVICE_ERROR, e.kind)
        assertEquals("erreur caméra 4", e.reason)
    }

    @Test
    fun setupRefusalsGiveUpAtOnceWithoutFallback() {
        for (kind in listOf(FaultKind.PERMISSION_DENIED, FaultKind.COMBINATION_REFUSED)) {
            val wd = CaptureWatchdog(cfg)
            val gen = wd.begin(listOf(0, 1, 2), listOf(2, 0, 1), 0)
            assertTrue(wd.onFailure(gen, kind, "motif précis"))
            val d = wd.tick(250) as WatchDecision.GiveUp
            assertEquals(kind, d.kind)
            assertTrue(d.reason.contains("motif précis"))
            assertEquals(WatchPhase.FAILED, wd.phase)
            assertEquals(0, wd.fallbacks)
            assertEquals(listOf(0, 1, 2), wd.active)
        }
        // Option « repli autorisé » (réception) : traité comme un blocage.
        val wd = CaptureWatchdog(cfg.copy(fallbackOnSetupRefusal = true))
        val gen = wd.begin(listOf(0, 1), listOf(1, 0), 0)
        wd.onFailure(gen, FaultKind.COMBINATION_REFUSED, "refus")
        assertTrue(wd.tick(250) is WatchDecision.Restart)
        // Un échec de configuration d'une combinaison déjà tenue reste transitoire.
        val (wd2, g2) = started()
        wd2.onFailure(g2, FaultKind.CONFIGURE_FAILED, "transitoire")
        assertTrue(wd2.tick(250) is WatchDecision.Restart)
    }

    @Test
    fun halStallWaitsAtLeastTheMinimumBackoffAndReportsTheSilence() {
        val (wd, gen) = started(c = cfg.copy(halStallMinBackoffMs = 2_000))
        run(wd, gen, 100, 10_000, listOf(0, 1, 2))
        val r = run(wd, gen, 10_000, 20_000, emptyList()).single().second as WatchDecision.Restart
        assertEquals(2_000, r.delayMs)
        assertTrue("silence ${r.silentMs}", r.silentMs!! in 3_001..3_300)
        // Un blocage d'une seule source garde la temporisation progressive.
        val (wd2, g2) = started(c = cfg.copy(halStallMinBackoffMs = 2_000))
        run(wd2, g2, 100, 10_000, listOf(0, 1, 2))
        val r2 = run(wd2, g2, 10_000, 20_000, listOf(0, 1)).single().second as WatchDecision.Restart
        assertEquals(500, r2.delayMs)
    }

    @Test
    fun enduranceWithSporadicRecoveredStallsIsNotCutByATotalCap() {
        // Un blocage toutes les 90 s pendant 40 min, chacun récupéré : la fenêtre glissante (10 en 10 min) ne coupe pas.
        val (wd, g0) = started(c = cfg.copy(maxRestartsPerWindow = 10, restartWindowMs = 600_000))
        var gen = g0
        var t = 100L
        var restarts = 0
        while (t < 40 * 60_000L) {
            run(wd, gen, t, t + 85_000, listOf(0, 1, 2))
            val d = run(wd, gen, t + 85_000, t + 95_000, emptyList()).single().second
            assertTrue("au redémarrage ${restarts + 1} : $d", d is WatchDecision.Restart)
            d as WatchDecision.Restart
            restarts++
            gen = d.generation
            t += 95_000 + d.delayMs
            t -= t % 250 // instants alignés sur les ticks
            assertTrue(wd.reopen(gen, t))
            assertTrue(wd.onConfigured(gen, t))
        }
        assertTrue(restarts > 20)
        assertEquals(restarts, wd.restartsTotal)
        assertEquals(WatchPhase.RUNNING, wd.phase)
    }

    // ------------------------------------------------------------------ supervision

    /** Boucle de contrôle simulée : file de tâches datées, horloge manuelle. */
    private class FakeLoop : ControlScheduler {
        var now = 0L
        private var seq = 0L
        private val q = PriorityQueue<Triple<Long, Long, Runnable>>(compareBy<Triple<Long, Long, Runnable>>({ it.first }, { it.second }))

        override fun post(delayMs: Long, task: Runnable) {
            q.add(Triple(now + delayMs, seq++, task))
        }

        fun runUntil(t: Long) {
            while (q.isNotEmpty() && q.peek()!!.first <= t) {
                val (at, _, r) = q.poll()!!
                now = at
                r.run()
            }
            now = t
        }
    }

    /** Source factice : configuration en 100 ms, une image toutes les 33 ms par source tant qu'elle n'est pas figée. */
    private class FakeSource(val loop: FakeLoop, val sink: SensorFrameSink) : RestartableSource {
        lateinit var sup: CaptureSupervisor
        val opened = mutableListOf<Pair<Int, List<Int>>>()
        val closed = mutableListOf<Int>()
        var frozen = false
        /** Chaque réouverture reste figée (HAL durablement bloqué). */
        var alwaysFrozen = false
        var currentGen = -1
        var paused = false
        private val y = ByteBuffer.allocateDirect(64 * 48)

        override fun open(generation: Int, sources: List<Int>) {
            opened += generation to sources
            currentGen = generation
            frozen = alwaysFrozen
            loop.post(100) {
                sup.onConfigured(generation)
                for (s in sources) frame(generation, s)
            }
        }

        private fun frame(gen: Int, s: Int) {
            if (gen != currentGen) return
            if (!frozen && !paused) {
                val ok = sink.onFrame(s, y, 64, 48, 64, 1, loop.now * 1_000_000, -1L, -1, -1, -1, -1L, gen) == SensorFrameSink.ACCEPTED
                sup.watchdog.onFrame(gen, s, loop.now, ok)
            }
            loop.post(33) { frame(gen, s) }
        }

        /** Durée simulée de la fermeture (Long.MAX_VALUE : ne finit jamais, HAL figé). */
        var closeTakesMs = 0L
        private var closingUntil = Long.MIN_VALUE

        override fun close(generation: Int, reason: String) {
            closed += generation
            currentGen = -1
            closingUntil = if (closeTakesMs == Long.MAX_VALUE) Long.MAX_VALUE else loop.now + closeTakesMs
        }

        override fun pendingCloses(): Int = if (loop.now < closingUntil) 1 else 0

        override fun pauseCapture() {
            paused = true
        }

        override fun resumeCapture() {
            paused = false
        }
    }

    @Test
    fun supervisorRestartsAfterBackoffAndTheSinkKeepsItsProgress() {
        val loop = FakeLoop()
        val sink = StatsFrameSink()
        val src = FakeSource(loop, sink)
        val events = mutableListOf<SupervisorEvent>()
        val sup = CaptureSupervisor(CaptureWatchdog(cfg), src, loop, { loop.now }, 250) { events += it }
        src.sup = sup
        sup.start(listOf(0, 1, 2), listOf(2, 0, 1))
        loop.runUntil(10_000)
        val before = sink.accepted.get(1)
        assertTrue(before > 250)
        // Le HAL se fige : plus aucune image.
        src.frozen = true
        loop.runUntil(13_100)
        assertEquals(1, src.opened.size)
        loop.runUntil(14_000)
        assertEquals(2, src.opened.size)
        val restart = events.filterIsInstance<SupervisorEvent.Restarting>().single()
        assertEquals(FaultKind.HAL_STALL_ALL, restart.decision.kind)
        assertEquals(listOf(restart.decision.generation), src.closed)
        val reopenedAt = events.filterIsInstance<SupervisorEvent.Opening>()[1].atMs
        assertEquals(restart.atMs + 500, reopenedAt)
        loop.runUntil(20_000)
        val again = events.filterIsInstance<SupervisorEvent.AllStarted>()
        assertEquals(2, again.size)
        val rec = again[1].recoveryMs!!
        assertTrue("récupération $rec ms", rec in 600..700)
        assertTrue(sink.accepted.get(1) > before + 150)
        // Rappels tardifs de la génération 1 : neutralisés et tracés.
        sup.onConfigured(1)
        sup.onFailure(1, FaultKind.DEVICE_ERROR, "erreur tardive")
        assertEquals(2, events.filterIsInstance<SupervisorEvent.Stale>().size)
        loop.runUntil(30_000)
        assertEquals(1, events.filterIsInstance<SupervisorEvent.Restarting>().size)
        // Pause volontaire : aucun redémarrage.
        sup.pause()
        loop.runUntil(60_000)
        assertTrue(src.paused)
        assertEquals(1, events.filterIsInstance<SupervisorEvent.Restarting>().size)
        sup.resume()
        loop.runUntil(70_000)
        assertEquals(1, events.filterIsInstance<SupervisorEvent.Restarting>().size)
        sup.stop()
        assertTrue(events.last() is SupervisorEvent.Stopped)
        assertEquals(WatchPhase.IDLE, sup.watchdog.phase)
    }

    @Test
    fun supervisorGivesUpAfterBoundedRestartsAndStopsTicking() {
        val loop = FakeLoop()
        val src = FakeSource(loop, StatsFrameSink())
        val events = mutableListOf<SupervisorEvent>()
        val c = cfg.copy(maxRestartsPerLevel = 1, maxRestartsPerWindow = 3)
        val sup = CaptureSupervisor(CaptureWatchdog(c), src, loop, { loop.now }, 250) { events += it }
        src.sup = sup
        sup.start(listOf(0, 1), listOf(0, 1))
        loop.runUntil(1_000)
        src.frozen = true
        src.alwaysFrozen = true
        loop.runUntil(120_000)
        val gave = events.filterIsInstance<SupervisorEvent.GaveUp>()
        assertEquals(1, gave.size)
        assertEquals(WatchPhase.FAILED, sup.watchdog.phase)
        // Redémarrage simple, puis repli de deux capteurs à un, puis abandon (plus de repli possible).
        val restarts = events.filterIsInstance<SupervisorEvent.Restarting>().map { it.decision }
        assertEquals(listOf(null, 0), restarts.map { it.dropped })
        assertEquals(listOf(listOf(0, 1), listOf(1)), restarts.map { it.sources })
        assertTrue(gave[0].decision.reason.contains("plus de repli"))
        // Plus aucune tâche de supervision : rien ne bouge ensuite.
        val n = events.size
        loop.runUntil(200_000)
        assertEquals(n, events.size)
    }

    @Test
    fun supervisorWaitsForThePreviousCloseBeforeReopeningButNotForever() {
        val loop = FakeLoop()
        val src = FakeSource(loop, StatsFrameSink())
        val events = mutableListOf<SupervisorEvent>()
        val sup = CaptureSupervisor(CaptureWatchdog(cfg), src, loop, { loop.now }, 250, closeWaitMs = 5_000) { events += it }
        src.sup = sup
        sup.start(listOf(0, 1), listOf(1, 0))
        loop.runUntil(5_000)
        // Blocage : la fermeture finit 1,2 s après la décision (fermeture lente mais terminée).
        src.frozen = true
        src.closeTakesMs = 1_200
        loop.runUntil(20_000)
        val r1 = events.filterIsInstance<SupervisorEvent.Restarting>()[0]
        val o1 = events.filterIsInstance<SupervisorEvent.Opening>()[1]
        assertTrue("réouverture à ${o1.atMs - r1.atMs} ms", o1.atMs - r1.atMs in 1_200..1_300)
        assertTrue(o1.waitedCloseMs in 700..800)
        assertTrue(events.none { it is SupervisorEvent.CloseStillBlocked })
        // HAL figé : la fermeture ne finit jamais ; réouverture quand même après 5 s, tracée.
        src.frozen = true
        src.closeTakesMs = Long.MAX_VALUE
        loop.runUntil(40_000)
        val blocked = events.filterIsInstance<SupervisorEvent.CloseStillBlocked>()
        assertEquals(1, blocked.size)
        assertTrue(blocked[0].waitedMs >= 5_000)
        assertEquals(3, events.filterIsInstance<SupervisorEvent.Opening>().size)
    }
}
