package com.vorqalux.receiver

import com.vorqalux.receiver.camera.CameraSupervisor
import com.vorqalux.receiver.camera.FastCameraPhase
import com.vorqalux.receiver.camera.FastCameraPlanner
import com.vorqalux.receiver.camera.FastCameraStatus
import com.vorqalux.receiver.camera.FastCaps
import com.vorqalux.receiver.camera.FastCaptureSettings
import com.vorqalux.receiver.camera.FastPlan
import com.vorqalux.receiver.camera.FastPlanResult
import com.vorqalux.receiver.camera.FocusCmd
import com.vorqalux.receiver.camera.FocusCmd.AfCancel
import com.vorqalux.receiver.camera.FocusCmd.AfStart
import com.vorqalux.receiver.camera.FocusCmd.Repeat
import com.vorqalux.receiver.camera.FocusKeeper
import com.vorqalux.receiver.camera.FocusMachine
import com.vorqalux.receiver.camera.FocusStage
import com.vorqalux.receiver.camera.FpsRange
import com.vorqalux.receiver.camera.FrameWatchdog
import com.vorqalux.receiver.camera.LockCheck
import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.YuvSize
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Machine du point de la caméra rapide ([FocusMachine]) et câblage du sondage
 * ([CameraSupervisor]) : relecture adverse du 2026-12-20 (I1 AF inactif sous pose manuelle,
 * I2 pas de CANCEL en recherche, I3 AF_MODE_AUTO, I6 câblage éprouvé, M3 état AF revérifié).
 */
class FocusMachineTest {
    private fun plan(manual: Boolean = true, afModes: List<Int> = listOf(0, 1, 3, 4)): FastPlan {
        val caps = FastCaps(
            id = "0", sensorOrientation = 90,
            yuvSizes = listOf(YuvSize(Size2(3840, 2160), 33_333_333)),
            previewSizes = listOf(Size2(1920, 1080)),
            aeFpsRanges = listOf(FpsRange(30, 30)), manualSensor = manual, aeModes = listOf(0, 1, 2, 3), afModes = afModes,
            exposureRangeNs = 10_000L to 1_000_000_000L, isoRange = 50 to 3200, maxFrameDurationNs = 1_000_000_000L,
            noiseReductionModes = listOf(0), edgeModes = listOf(0), oisModes = listOf(0), videoStabilizationModes = listOf(0),
            distortionModes = listOf(0), awbLockAvailable = true, zoomSupported = true,
            aeLockAvailable = true, aeCompensationRange = -4 to 4, aeCompensationStepEv = 0.5,
        )
        return (FastCameraPlanner.plan(caps, FastCaptureSettings()) as FastPlanResult.Ok).plan
    }

    private fun List<FocusCmd>.acts(): List<FocusCmd> = filterNot { it is FocusCmd.Log }
    private fun List<FocusCmd>.logs(): String = filterIsInstance<FocusCmd.Log>().joinToString(" | ") { it.text }

    /** Résultats de capture simulés : numéros d'image croissants, 30 i/s. */
    private class Feed(val m: FocusMachine) {
        var fn = 0L
        fun r(
            t: Long, af: Int?, dist: Float? = 0.5f, awb: Int? = 2,
            exp: Long? = 8_000_000L, iso: Int? = 110, ae: Int? = null,
        ): List<FocusCmd> = m.onResult(t, ++fn, af, dist, awb, exp, iso, ae, t * 1_000_000L)
    }

    @Test
    fun continuousFocusUnderManualExposureLocksOnlyOnTheSignal() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        val start = m.start(0)
        assertTrue(start.acts().isEmpty())
        assertTrue(start.logs().contains("point continu sous pose manuelle"))
        assertEquals(FocusStage.SEARCHING, m.stage)
        assertFalse(m.awbLock)
        f.r(200, LockCheck.AF_PASSIVE_FOCUSED, dist = 2.0f)
        val lock = m.requestLock(220)
        assertEquals(listOf(Repeat, AfStart), lock.acts())
        assertTrue(lock.logs().contains("af_state=2") && lock.logs().contains("focus_distance=2.0"))
        assertEquals(FocusStage.LOCKING, m.stage)
        assertTrue(m.awbLock)
        // Quatre résultats nets après le déclencheur : point confirmé.
        repeat(3) { assertTrue(f.r(250L + it * 33, LockCheck.AF_FOCUSED_LOCKED, awb = LockCheck.AWB_LOCKED).acts().isEmpty()) }
        assertEquals(FocusStage.LOCKING, m.stage)
        val ok = f.r(350, LockCheck.AF_FOCUSED_LOCKED, awb = LockCheck.AWB_LOCKED)
        assertEquals(FocusStage.LOCKED, m.stage)
        assertTrue(ok.logs().contains("verrous du point confirmés (point continu sous pose manuelle)"))
        assertEquals(0, m.misses)
    }

    /**
     * Quatrième relecture, U2 : au signal, le point est figé quel que soit l'état de l'AF (ici
     * INACTIVE sous pose manuelle, START rend NOT_FOCUSED_LOCKED), NOT_FOCUSED_LOCKED est accepté
     * sans nouveau balayage, et la balance des blancs est verrouillée.
     */
    @Test
    fun onTheSignalTheFocusIsLockedWhateverTheAfStateAndNotFocusedLockedIsAccepted() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        for (t in 0L..2_000L step 50) f.r(t, 0, dist = 0.31f)
        assertTrue(m.afIdle)
        val lock = m.requestLock(2_100)
        assertEquals(listOf(Repeat, AfStart), lock.acts())
        assertTrue(lock.logs().contains("signal vu, AF inactif : verrou d'office"))
        assertTrue(m.awbLock)
        repeat(3) { assertTrue(f.r(2_150L + it * 33, LockCheck.AF_NOT_FOCUSED_LOCKED, dist = 0.31f, awb = LockCheck.AWB_LOCKED).acts().isEmpty()) }
        val ok = f.r(2_300, LockCheck.AF_NOT_FOCUSED_LOCKED, dist = 0.31f, awb = LockCheck.AWB_LOCKED)
        assertTrue("pas de nouveau balayage", ok.acts().isEmpty())
        assertEquals(FocusStage.LOCKED, m.stage)
        assertEquals(0, m.misses)
        assertTrue(ok.logs().contains("NOT_FOCUSED_LOCKED accepté (signal vu)"))
        // AF vivant toujours en balayage passif 1 s après le signal : figé quand même (V1), et
        // NOT_FOCUSED_LOCKED accepté.
        val n = FocusMachine(plan())
        val g = Feed(n)
        n.start(0)
        g.r(100, LockCheck.AF_PASSIVE_SCAN, dist = 0.4f)
        assertTrue(n.requestLock(120).acts().isEmpty())
        for (t in 150L..1_100L step 33) assertTrue(g.r(t, LockCheck.AF_PASSIVE_SCAN, dist = 0.4f + t / 10_000f).acts().isEmpty())
        val late = g.r(1_120, LockCheck.AF_PASSIVE_SCAN, dist = 0.52f)
        assertEquals(listOf(Repeat, AfStart), late.acts())
        assertTrue(late.logs().contains("AF toujours en mouvement après 1000 ms : verrou quand même"))
        assertTrue(late.logs().contains("af_state=1 focus_distance=0.52"))
        repeat(4) { g.r(1_150L + it * 33, LockCheck.AF_NOT_FOCUSED_LOCKED, awb = LockCheck.AWB_LOCKED) }
        assertEquals(FocusStage.LOCKED, n.stage)
        // Sans signal (AF_MODE_AUTO, balayage de la chauffe), NOT_FOCUSED_LOCKED reste refusé.
        val a = FocusMachine(plan(afModes = listOf(0, FastCameraPlanner.AF_MODE_AUTO)))
        a.start(0)
        assertEquals(listOf(AfCancel, Repeat, AfStart), Feed(a).r(500, LockCheck.AF_NOT_FOCUSED_LOCKED).acts())
    }

    /**
     * Démonstration de la cinquième relecture (V1), inversée : signal vu pendant que l'AF vivant
     * balaie (PASSIVE_SCAN) : pas de START en plein balayage ; le point est figé au premier
     * PASSIVE_FOCUSED (ici 400 ms plus tard), net.
     */
    @Test
    fun aSignalDuringAPassiveScanWaitsForTheSharpFocusBeforeLocking() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        for (t in 0L..2_000L step 33) f.r(t, LockCheck.AF_PASSIVE_SCAN, dist = 2.0f + t / 10_000f)
        val asked = m.requestLock(2_000)
        assertFalse("pas de verrou en plein balayage", asked.contains(AfStart))
        assertTrue(asked.logs().contains("signal vu, AF en mouvement"))
        assertEquals(FocusStage.SEARCHING, m.stage)
        // Le gardien redemande à chaque sondage : toujours rien avant le point net ou 1 s.
        assertTrue(m.requestLock(2_250).acts().isEmpty())
        for (t in 2_033L..2_399L step 33) assertTrue(f.r(t, LockCheck.AF_PASSIVE_SCAN, dist = 2.2f).acts().isEmpty())
        val sharp = f.r(2_400, LockCheck.AF_PASSIVE_FOCUSED, dist = 2.25f)
        assertEquals(listOf(Repeat, AfStart), sharp.acts())
        assertTrue(sharp.logs().contains("signal vu, point net après 400 ms d'attente"))
        assertTrue(sharp.logs().contains("af_state=2 focus_distance=2.25"))
        repeat(4) { f.r(2_433L + it * 33, LockCheck.AF_FOCUSED_LOCKED, awb = LockCheck.AWB_LOCKED) }
        assertEquals(FocusStage.LOCKED, m.stage)
        // Une nouvelle recherche oublie une attente en cours.
        val n = FocusMachine(plan())
        val g = Feed(n)
        n.start(0)
        g.r(100, LockCheck.AF_PASSIVE_SCAN)
        n.requestLock(100)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), n.requestRescan(150, "demandé", byUser = true).acts())
        for (t in 200L..3_000L step 33) assertTrue(g.r(t, LockCheck.AF_PASSIVE_SCAN, exp = 20_000_000L).none { it == AfStart })
    }

    @Test
    fun aLockThatNeverBecomesSharpTimesOutIntoANewSearch() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        f.r(100, LockCheck.AF_PASSIVE_FOCUSED)
        m.requestLock(100)
        for (t in 133L..3_066L step 33) assertTrue(f.r(t, LockCheck.AF_PASSIVE_FOCUSED).acts().isEmpty())
        val out = f.r(3_100, LockCheck.AF_PASSIVE_FOCUSED)
        assertEquals(listOf(Repeat, AfCancel), out.acts())
        assertEquals(FocusStage.SEARCHING, m.stage)
        assertEquals(1, m.misses)
    }

    @Test
    fun rescanNeverCancelsOutsideALockedFocus() {
        // Recherche sans signal : balayage conforme, sans CANCEL (relecture I2, seconde relecture R1).
        val s = FocusMachine(plan())
        s.start(0)
        // AF immobile (un PASSIVE_SCAN prouverait qu'il vit : balayage sauté, voir plus bas).
        Feed(s).r(50, LockCheck.AF_PASSIVE_FOCUSED)
        val sweep = s.requestRescan(5_000, "aucun signal", byUser = false)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), sweep.acts())
        assertTrue(sweep.logs().contains("balayage conforme (aucun signal)"))
        assertEquals(FocusStage.LOCKING, s.stage)
        // Point figé sans signal : CANCEL (« Restart AF scan »), balance des blancs relâchée.
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        f.r(100, LockCheck.AF_PASSIVE_FOCUSED)
        m.requestLock(100)
        repeat(4) { f.r(200L + it * 33, LockCheck.AF_FOCUSED_LOCKED, awb = LockCheck.AWB_LOCKED) }
        assertEquals(FocusStage.LOCKED, m.stage)
        assertEquals(listOf(Repeat, AfCancel), m.requestRescan(6_000, "aucun signal", byUser = false).acts())
        assertEquals(FocusStage.SEARCHING, m.stage)
        assertFalse(m.awbLock)
        // Pendant un verrou en cours : rien.
        f.r(6_100, LockCheck.AF_PASSIVE_FOCUSED)
        m.requestLock(7_600)
        assertEquals(FocusStage.LOCKING, m.stage)
        assertTrue(m.requestRescan(7_700, "aucun signal", byUser = false).isEmpty())
    }

    /**
     * Démonstration de la seconde relecture (R1), inversée : AF continu resté PASSIVE_FOCUSED à
     * distance constante sur la table sous pose manuelle, aucun signal : le gardien demande une
     * reprise à 5 s et la machine fait un balayage conforme, sans CANCEL.
     */
    @Test
    fun frozenPassiveFocusWithoutSignalGetsAConformalSweep() {
        val m = FocusMachine(plan())
        val k = FocusKeeper()
        m.start(0)
        var fn = 0L
        var swept: List<FocusCmd>? = null
        for (t in 0L..6_000L step 33) {
            val out = m.onResult(t, ++fn, LockCheck.AF_PASSIVE_FOCUSED, 4.0f, 2, 8_000_000L, 110, null, t * 1_000_000L)
            if (swept == null) assertTrue("rien avant la reprise ($t ms)", out.acts().isEmpty())
            if (t % 264 == 0L && swept == null) {
                val a = k.update(t, true, m.stage, m.seq, m.misses, signal = 0)
                if (a == FocusKeeper.Action.RESCAN) {
                    assertTrue("reprise au plus tôt à 5 s ($t ms)", t >= 5_000)
                    swept = m.requestRescan(t, "aucun signal", byUser = false)
                }
            }
        }
        assertFalse("l'AF n'est pas inactif : il est figé net sur la table", m.afIdle)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), swept!!.acts())
        // Balayage fini (troisième relecture, T1) : pose manuelle, AF laissé continu, pas de point figé.
        assertEquals(FocusStage.SEARCHING, m.stage)
        assertFalse(m.aeAuto)
        assertFalse(m.awbLock)
    }

    @Test
    fun anIdleFocusUnderManualExposureIsDetectedButNeverSweptByTheMachineAlone() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        // AF inactif et distance immobile : rien avant 2 s.
        for (t in 0L..1_999L step 33) assertTrue(f.r(t, 0, dist = 0.31f).isEmpty())
        assertFalse(m.afIdle)
        // À 2 s : AF tenu pour inactif, journalisé, mais aucun balayage ici (seconde relecture,
        // R3 : seul le gardien, qui voit le signal, décide).
        val seen = f.r(2_000, 0, dist = 0.31f)
        assertTrue(m.afIdle)
        assertTrue(seen.acts().isEmpty())
        assertTrue(seen.logs().contains("point continu sous pose manuelle : AF inactif"))
        assertTrue(seen.logs().contains("af_state=0 focus_distance=0.31"))
        assertEquals(FocusStage.SEARCHING, m.stage)
        assertFalse(m.aeAuto)
        assertEquals("AF inactif sous pose manuelle", m.path)
        // Reprise sans signal du gardien : balayage conforme.
        val sweep = m.requestRescan(2_000, "aucun signal", byUser = false)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), sweep.acts())
        assertTrue(m.aeAuto)
        assertEquals(FocusStage.LOCKING, m.stage)
    }

    @Test
    fun anyFocusActivityKeepsTheContinuousPath() {
        // Distance qui bouge, ou état actif : l'AF continu travaille sous pose manuelle.
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        var d = 0.30f
        for (t in 0L..6_000L step 33) {
            d += 0.001f
            assertTrue(f.r(t, 0, dist = d).isEmpty())
        }
        for (t in 6_033L..12_000L step 33) assertTrue(f.r(t, LockCheck.AF_PASSIVE_FOCUSED, dist = 0.5f).isEmpty())
        assertFalse(m.afIdle)
        // Mode de secours (exposition automatique) : pas de détection, l'AF n'y est pas en AE OFF.
        val s = FocusMachine(plan(manual = false))
        val g = Feed(s)
        s.start(0)
        for (t in 0L..6_000L step 33) assertTrue(g.r(t, 0, dist = 0.31f).isEmpty())
        assertFalse(s.afIdle)
    }

    /** Déroule un balayage conforme jusqu'au bout ; rend les commandes de la fin. */
    private fun Feed.sweep(t0: Long): List<FocusCmd> {
        // Exposition automatique, AF continu : PASSIVE_FOCUSED avant 1,5 s.
        assertTrue(r(t0 + 33, LockCheck.AF_PASSIVE_SCAN, dist = 1.0f, exp = 20_000_000L, iso = 400).acts().isEmpty())
        val back = r(t0 + 400, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.4f, exp = 20_000_000L, iso = 400)
        // Retour à la pose manuelle SANS déclencheur : l'AF reste continu (T1).
        assertEquals(listOf(Repeat), back.acts())
        assertFalse(m.aeAuto)
        assertFalse(m.awbLock)
        assertEquals(FocusStage.LOCKING, m.stage)
        // Pose manuelle confirmée (4 résultats) : remise des images reprise.
        repeat(3) { assertTrue(r(t0 + 433 + it * 33L, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.4f).acts().isEmpty()) }
        return r(t0 + 600, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.4f)
    }

    @Test
    fun theConformalSweepGoesBackToManualExposureWithAContinuousFocusAndLocksOnlyOnTheSignal() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        for (t in 0L..2_000L step 50) f.r(t, 0, dist = 0.31f)
        assertTrue(m.afIdle)
        val sweep = m.requestRescan(2_000, "aucun signal", byUser = false)
        assertTrue(sweep.logs().contains("balayage conforme (aucun signal)"))
        val seq = m.seq
        val end = f.sweep(2_000)
        assertEquals(FocusCmd.Deliver(on = true, minTsNs = 2_600L * 1_000_000L), end.acts().single())
        assertTrue(end.logs().contains("point figé seulement au signal"))
        assertEquals(FocusStage.SEARCHING, m.stage)
        assertTrue("nouvelle recherche", m.seq > seq)
        assertFalse(m.aeAuto)
        assertFalse(m.awbLock)
        // Signal sur l'écran visé, AF net : le point est figé là, en pose manuelle.
        val lock = m.requestLock(3_000)
        assertEquals(listOf(Repeat, AfStart), lock.acts())
        repeat(4) { f.r(3_100L + it * 33, LockCheck.AF_FOCUSED_LOCKED, awb = LockCheck.AWB_LOCKED) }
        assertEquals(FocusStage.LOCKED, m.stage)
        // AF inactif, point figé, plus de signal : la reprise passe par un balayage conforme, CANCEL d'abord.
        val again = m.requestRescan(10_000, "aucun signal", byUser = false)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat, AfCancel), again.acts())
        assertTrue(m.aeAuto)
    }

    @Test
    fun theConformalSweepConvergesAtMost1500Ms() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        for (t in 0L..2_000L step 50) f.r(t, 0, dist = 0.31f)
        m.requestRescan(2_000, "aucun signal", byUser = false)
        for (t in 2_033L..3_499L step 33) assertTrue(f.r(t, LockCheck.AF_PASSIVE_SCAN, exp = 20_000_000L).acts().isEmpty())
        assertEquals(listOf(Repeat), f.r(3_500, LockCheck.AF_PASSIVE_SCAN, exp = 20_000_000L).acts())
        assertFalse(m.aeAuto)
    }

    /**
     * Démonstration de la troisième relecture (T1), inversée : un AF continu SAIN, balayé à 5 s
     * sans signal alors que le téléphone vise la table, n'est pas figé sur la table. Visée de
     * l'écran à 8 s : l'AF continu bouge de lui-même et fait le point (pas d'objectif figé), et
     * la reprise suivante est sautée parce que l'AF a bougé seul.
     */
    @Test
    fun aSweepWithoutSignalNeverLocksAHealthyFocusOnTheWrongScene() {
        val m = FocusMachine(plan())
        val k = FocusKeeper()
        val f = Feed(m)
        m.start(0)
        for (t in 0L..4_966L step 33) f.r(t, LockCheck.AF_PASSIVE_FOCUSED, dist = 4.0f)
        for (t in 0L..4_750L step 250) k.update(t, true, m.stage, m.seq, m.misses, signal = 0)
        assertEquals(FocusKeeper.Action.RESCAN, k.update(5_000, true, m.stage, m.seq, m.misses, signal = 0))
        m.requestRescan(5_000, "aucun signal", byUser = false)
        var t = 5_033L
        while (m.stage == FocusStage.LOCKING && t < 12_000) {
            val cmds = f.r(t, LockCheck.AF_PASSIVE_FOCUSED, dist = 4.0f)
            assertFalse("aucun déclencheur START", cmds.contains(AfStart))
            if (t % 250 < 33) k.update(t, true, m.stage, m.seq, m.misses, signal = 0)
            t += 33
        }
        assertEquals("point laissé continu, pas figé sur la table", FocusStage.SEARCHING, m.stage)
        val end = t
        // Visée de l'écran à 8 s : l'AF continu balaye (PASSIVE_SCAN) puis fait le point sur l'écran.
        var p = end
        while (p < 8_000L) { f.r(p, LockCheck.AF_PASSIVE_FOCUSED, dist = 4.0f); p += 33 }
        while (p < 8_600L) { f.r(p, LockCheck.AF_PASSIVE_SCAN, dist = 4.0f - (p - 8_000L) / 200f); p += 33 }
        f.r(p, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.0f)
        // Pas encore de signal décodé : la reprise périodique tombe 5 s après le balayage, et elle
        // est sautée (l'AF a bougé seul), sans couper la remise.
        var first = -1L
        var q = 8_000L
        while (q <= 20_000L && first < 0) {
            if (k.update(q, true, m.stage, m.seq, m.misses, signal = 0) == FocusKeeper.Action.RESCAN) first = q
            q += 250
        }
        assertTrue("reprise 5 s après la fin du balayage ($first, fin $end)", first in end + 4_750..end + 5_250)
        val skipped = m.requestRescan(first, "aucun signal", byUser = false)
        assertTrue(skipped.acts().isEmpty())
        assertTrue(skipped.logs().contains("sauté : l'AF a bougé seul de"))
        assertEquals(FocusStage.SEARCHING, m.stage)
        // Le signal arrive : point figé sur l'écran.
        assertEquals(listOf(Repeat, AfStart), m.requestLock(first + 100).acts())
    }

    @Test
    fun theSearchSweepIsSkippedOnlyWhenTheFocusMovedByItself() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        // AF figé PASSIVE_FOCUSED, distance immobile : balayage.
        for (t in 0L..4_900L step 100) f.r(t, LockCheck.AF_PASSIVE_FOCUSED, dist = 2.0f)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), m.requestRescan(5_000, "aucun signal", byUser = false).acts())
        f.sweep(5_000)
        assertEquals(FocusStage.SEARCHING, m.stage)
        // Distance changée en PASSIVE_FOCUSED (l'AF a refait le point sans état PASSIVE_SCAN vu) : sauté.
        f.r(6_000, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.4f)
        f.r(6_100, LockCheck.AF_PASSIVE_FOCUSED, dist = 0.9f)
        assertTrue(m.requestRescan(10_600, "aucun signal", byUser = false).acts().isEmpty())
        // Rien bougé depuis ce contrôle : balayage.
        for (t in 10_700L..15_500L step 100) f.r(t, LockCheck.AF_PASSIVE_FOCUSED, dist = 0.9f)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), m.requestRescan(15_600, "aucun signal", byUser = false).acts())
        // Distance changée en INACTIVE seulement (remise à zéro par CANCEL) : ce n'est pas l'AF qui vit.
        val n = FocusMachine(plan())
        val g = Feed(n)
        n.start(0)
        g.r(100, 0, dist = 2.0f)
        g.r(200, 0, dist = 0.0f)
        for (t in 300L..4_900L step 100) g.r(t, 0, dist = 0.0f)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), n.requestRescan(5_000, "aucun signal", byUser = false).acts())
        // Le bouton balaye toujours, même si l'AF a bougé.
        val b = FocusMachine(plan())
        val h = Feed(b)
        b.start(0)
        h.r(100, LockCheck.AF_PASSIVE_SCAN)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), b.requestRescan(1_000, "demandé", byUser = true).acts())
    }

    /**
     * Démonstration de la quatrième relecture (U1), inversée : AF figé PASSIVE_FOCUSED, distance
     * rapportée qui tremble de 0,002 dioptrie d'une image à l'autre : les balayages ont bien lieu
     * (le tremblement est sous le seuil de 0,05 dioptrie).
     */
    @Test
    fun distanceJitterNoLongerMasksTheSweep() {
        val m = FocusMachine(plan())
        val k = FocusKeeper()
        m.start(0)
        var fn = 0L
        var sweeps = 0
        var skips = 0
        var t = 0L
        while (t <= 120_000L) {
            // Tremblement de 0,002 dioptrie, de période 140 ms : décalé des contrôles (250 ms), la
            // distance au contrôle diffère souvent de la référence.
            val d = if ((fn / 7L) % 2L == 0L) 4.000f else 4.002f
            m.onResult(t, ++fn, LockCheck.AF_PASSIVE_FOCUSED, d, 2, 8_000_000L, 110, null, t * 1_000_000L)
            if (t % 250L == 0L) {
                val a = k.update(t, true, m.stage, m.seq, m.misses, signal = 0)
                if (a == FocusKeeper.Action.RESCAN) {
                    val out = m.requestRescan(t, "aucun signal", byUser = false)
                    if (out.acts().isEmpty()) skips++ else sweeps++
                }
            }
            t += 10
        }
        assertEquals("aucune reprise sautée", 0, skips)
        assertTrue("un balayage toutes les 5 s environ : $sweeps", sweeps >= 20)
    }

    @Test
    fun aPassiveScanWithoutRealMovementDoesNotCountAndAtMostTwoSweepsAreSkippedInARow() {
        // PASSIVE_SCAN isolé (écran qui scintille), objectif immobile : balayage.
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        for (t in 0L..4_900L step 100) f.r(t, if (t == 2_000L) LockCheck.AF_PASSIVE_SCAN else LockCheck.AF_PASSIVE_FOCUSED, dist = 2.0f)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), m.requestRescan(5_000, "aucun signal", byUser = false).acts())
        // Déplacement sous le seuil (0,04 dioptrie entre le début et la fin) : balayage.
        val s = FocusMachine(plan())
        val g = Feed(s)
        s.start(0)
        g.r(100, LockCheck.AF_PASSIVE_FOCUSED, dist = 2.0f)
        g.r(2_000, LockCheck.AF_PASSIVE_SCAN, dist = 2.02f)
        g.r(4_900, LockCheck.AF_PASSIVE_FOCUSED, dist = 2.04f)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), s.requestRescan(5_000, "aucun signal", byUser = false).acts())
        // AF qui se déplace réellement à chaque intervalle : deux reprises sautées, puis balayage.
        val v = FocusMachine(plan())
        val h = Feed(v)
        v.start(0)
        h.r(100, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.0f)
        h.r(4_900, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.5f)
        val s1 = v.requestRescan(5_000, "aucun signal", byUser = false)
        assertTrue(s1.acts().isEmpty())
        assertTrue(s1.logs().contains("(1/2"))
        h.r(9_900, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.0f)
        assertTrue(v.requestRescan(10_000, "aucun signal", byUser = false).acts().isEmpty())
        h.r(14_900, LockCheck.AF_PASSIVE_FOCUSED, dist = 1.5f)
        assertEquals("la troisième balaye quand même", listOf(FocusCmd.Deliver(on = false), Repeat), v.requestRescan(15_000, "aucun signal", byUser = false).acts())
        // Distance non rapportée : jamais sauté.
        val u = FocusMachine(plan())
        val w = Feed(u)
        u.start(0)
        w.r(100, LockCheck.AF_PASSIVE_SCAN, dist = null)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), u.requestRescan(5_000, "aucun signal", byUser = false).acts())
    }

    @Test
    fun theTechnicalButtonDoesARealSweepEvenDuringTheSearch() {
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        f.r(50, LockCheck.AF_PASSIVE_FOCUSED)
        val out = m.requestRescan(1_000, "demandé", byUser = true)
        assertEquals(listOf(FocusCmd.Deliver(on = false), Repeat), out.acts())
        assertTrue(m.aeAuto)
        assertFalse("une demande ne vaut pas AF inactif", m.afIdle)
    }

    @Test
    fun anUnconfirmedReturnToManualExposureResumesDeliveryFirstThenRepeatsTheRequest() {
        // R6 et T2 : pose non confirmée en 3 s ; remise reprise D'ABORD, puis requête reposée.
        val m = FocusMachine(plan())
        val f = Feed(m)
        m.start(0)
        m.requestRescan(1_000, "demandé", byUser = true)
        assertEquals(listOf(Repeat), f.r(1_100, LockCheck.AF_PASSIVE_FOCUSED, exp = 20_000_000L, iso = 400).acts())
        assertFalse(m.aeAuto)
        for (t in 1_150L..4_099L step 33) assertTrue(f.r(t, LockCheck.AF_PASSIVE_FOCUSED, exp = 20_000_000L, iso = 400).acts().isEmpty())
        val end = f.r(4_100, LockCheck.AF_PASSIVE_FOCUSED, exp = 20_000_000L, iso = 400)
        assertEquals(listOf(FocusCmd.Deliver(on = true, minTsNs = 4_100L * 1_000_000L), Repeat), end.acts())
        assertTrue(end.logs().contains("pose manuelle non confirmée"))
        assertEquals(FocusStage.SEARCHING, m.stage)
    }

    @Test
    fun autoFocusOnlyCamerasSweepWithTheTriggerAtWarmupOnRescanAndOnMiss() {
        val auto = FastCameraPlanner.AF_MODE_AUTO
        val m = FocusMachine(plan(afModes = listOf(0, auto)))
        val f = Feed(m)
        // Fin de la chauffe : vrai balayage par START, sans attendre un signal (relecture I3).
        val start = m.start(0)
        assertEquals(listOf(Repeat, AfStart), start.acts())
        assertEquals(FocusStage.LOCKING, m.stage)
        // NOT_FOCUSED_LOCKED : CANCEL puis START, deux fois au plus.
        assertEquals(listOf(AfCancel, Repeat, AfStart), f.r(500, 3).let { f.r(900, LockCheck.AF_NOT_FOCUSED_LOCKED) }.acts())
        assertEquals(listOf(AfCancel, Repeat, AfStart), f.r(1_500, LockCheck.AF_NOT_FOCUSED_LOCKED).acts())
        val giveUp = f.r(2_100, LockCheck.AF_NOT_FOCUSED_LOCKED)
        assertTrue(giveUp.acts().isEmpty())
        assertEquals(FocusStage.LOCKED, m.stage)
        // Reprise sans signal et bouton : CANCEL puis START.
        assertEquals(listOf(AfCancel, Repeat, AfStart), m.requestRescan(8_000, "aucun signal", byUser = false).acts())
        repeat(4) { f.r(8_100L + it * 33, LockCheck.AF_FOCUSED_LOCKED, awb = LockCheck.AWB_LOCKED) }
        assertEquals(FocusStage.LOCKED, m.stage)
        assertEquals(0, m.misses)
        assertEquals(listOf(AfCancel, Repeat, AfStart), m.requestRescan(9_000, "demandé", byUser = true).acts())
        assertEquals("AF_MODE_AUTO", m.path)
    }

    @Test
    fun fixedFocusOnlyLocksTheWhiteBalance() {
        val m = FocusMachine(plan(afModes = listOf(0)))
        val f = Feed(m)
        m.start(0)
        val lock = m.requestLock(100)
        assertEquals(listOf(Repeat), lock.acts())
        repeat(4) { f.r(200L + it * 33, null, awb = LockCheck.AWB_LOCKED) }
        assertEquals(FocusStage.LOCKED, m.stage)
        assertEquals(listOf(Repeat), m.requestRescan(6_000, "aucun signal", byUser = false).acts())
        assertFalse(m.awbLock)
    }

    @Test
    fun suspendReleasesEverything() {
        val m = FocusMachine(plan(manual = false))
        val f = Feed(m)
        m.start(0)
        f.r(50, LockCheck.AF_PASSIVE_FOCUSED)
        m.requestLock(50)
        assertEquals(listOf(AfCancel), m.suspend())
        assertNull(m.stage)
        assertFalse(m.awbLock)
        assertTrue(f.r(100, LockCheck.AF_FOCUSED_LOCKED).isEmpty())
    }

    // ------------------------------------------------------------------ câblage du sondage

    private fun status(
        phase: FastCameraPhase, focus: FocusStage?, manual: Boolean = true, startSeq: Int = 1,
        focusSeq: Int = 1, idle: Boolean = false,
    ) = FastCameraStatus(phase = phase, plan = plan(manual), focus = focus, focusSeq = focusSeq, focusIdle = idle, startSeq = startSeq)

    private fun sup() = CameraSupervisor(
        FocusKeeper(afterMs = 5_000, maxMs = 20_000, convergeMs = 1_500, freshMs = 1_000),
        FrameWatchdog(stallMs = 2_000, maxRestarts = 3, openGraceMs = 10_000),
    )

    @Test
    fun decodedStatesAloneAreASignalSoTheFocusLocksBeforeTheUserAccepts() {
        val s = sup()
        val run = status(FastCameraPhase.RUNNING, FocusStage.SEARCHING)
        var images = 0L
        fun poll(t: Long, decoded: Long, symbols: Long = 0) =
            s.poll(t, run, cameraRunning = true, capturing = true, images = (images + 8).also { images = it }, statesDecoded = decoded, symbols = symbols)
        assertEquals(FocusKeeper.Action.NONE, poll(0, 0).focus)
        assertEquals(FocusKeeper.Action.NONE, poll(1_000, 0).focus)
        // Question « Recevoir ce fichier ? » : états décodés, aucun symbole remis encore.
        assertEquals(FocusKeeper.Action.LOCK, poll(1_500, 12).focus)
    }

    @Test
    fun anIdleFocusIsSweptAfter5QuietSecondsOnlyWithoutSignal() {
        val idle = status(FastCameraPhase.RUNNING, FocusStage.SEARCHING, idle = true)
        // Réception déjà visée (signal) : jamais de balayage (seconde relecture, R3) ; verrou demandé
        // au signal même avec l'AF inactif (U2).
        val s = sup()
        var locks = 0
        for (t in 0L..30_000L step 250) {
            val a = s.poll(t, idle, true, true, t / 30, t / 100, 0).focus
            assertTrue(a != FocusKeeper.Action.RESCAN)
            if (a == FocusKeeper.Action.LOCK) locks++
        }
        assertTrue(locks > 0)
        // Sans signal : balayage conforme à 5 s (période constante de la recherche, T1).
        val q = sup()
        assertEquals(FocusKeeper.Action.NONE, q.poll(0, idle, true, true, 8, 0, 0).focus)
        assertEquals(FocusKeeper.Action.NONE, q.poll(4_750, idle, true, true, 60, 0, 0).focus)
        assertEquals(FocusKeeper.Action.RESCAN, q.poll(5_000, idle, true, true, 68, 0, 0).focus)
    }

    @Test
    fun focusIsDrivenOnlyDuringCaptureAndRescanIsLeftToTheRemeterInFallback() {
        val s = sup()
        val locked = status(FastCameraPhase.RUNNING, FocusStage.LOCKED, manual = false)
        var images = 0L
        for (t in 0L..30_000L step 250) {
            images += 8
            assertEquals(FocusKeeper.Action.NONE, s.poll(t, locked, true, true, images, 0, 0).focus)
        }
        val m = sup()
        val manual = status(FastCameraPhase.RUNNING, FocusStage.LOCKED)
        assertEquals(FocusKeeper.Action.NONE, m.poll(0, manual, true, true, 8, 0, 0).focus)
        assertEquals(FocusKeeper.Action.RESCAN, m.poll(5_000, manual, true, true, 16, 0, 0).focus)
        // Écran hors capture (fin, question de place fermée) ou caméra pas en capture : rien.
        val n = sup()
        assertEquals(FocusKeeper.Action.NONE, n.poll(0, manual, true, capturing = false, images = 8, statesDecoded = 0, symbols = 0).focus)
        assertEquals(FocusKeeper.Action.NONE, n.poll(9_000, manual, true, capturing = false, images = 16, statesDecoded = 0, symbols = 0).focus)
        val warm = status(FastCameraPhase.WARMUP, null)
        assertEquals(FocusKeeper.Action.NONE, n.poll(20_000, warm, true, true, 24, 0, 0).focus)
    }

    @Test
    fun watchdogWiringGivesOpeningAGraceAndCarriesTheStartNumber() {
        val s = sup()
        val opening = status(FastCameraPhase.OPENING, null, startSeq = 7)
        assertEquals(FrameWatchdog.Action.NONE, s.poll(0, opening, true, true, 0, 0, 0).watchdog)
        // Ouverture légitime longue (arrêt lent du démarrage précédent) : pas de relance.
        assertEquals(FrameWatchdog.Action.NONE, s.poll(9_000, opening.copy(phase = FastCameraPhase.CONFIGURING), true, true, 0, 0, 0).watchdog)
        val warm = status(FastCameraPhase.WARMUP, null, startSeq = 7)
        assertEquals(FrameWatchdog.Action.NONE, s.poll(9_500, warm, true, true, 0, 0, 0).watchdog)
        val d = s.poll(11_500, warm, true, true, 0, 0, 0)
        assertEquals(FrameWatchdog.Action.RESTART, d.watchdog)
        assertEquals(7, d.startSeq)
        // Erreur ou arrêt : rien (les nouveaux essais existants s'en chargent).
        val err = status(FastCameraPhase.ERROR, null, startSeq = 7)
        assertEquals(FrameWatchdog.Action.NONE, s.poll(40_000, err, true, true, 0, 0, 0).watchdog)
        assertEquals(FrameWatchdog.Action.NONE, s.poll(40_000, warm, cameraRunning = false, capturing = true, images = 0, statesDecoded = 0, symbols = 0).watchdog)
    }
}
