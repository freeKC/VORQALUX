package com.vorqalux.receiver

import com.vorqalux.receiver.camera.CaptureFailures
import com.vorqalux.receiver.camera.FocusKeeper
import com.vorqalux.receiver.camera.FocusKeeper.Action.LOCK
import com.vorqalux.receiver.camera.FocusKeeper.Action.NONE
import com.vorqalux.receiver.camera.FocusKeeper.Action.RESCAN
import com.vorqalux.receiver.camera.FocusStage.LOCKED
import com.vorqalux.receiver.camera.FocusStage.LOCKING
import com.vorqalux.receiver.camera.FocusStage.SEARCHING
import com.vorqalux.receiver.camera.FrameWatchdog
import com.vorqalux.receiver.ui.FastLifecycle
import com.vorqalux.receiver.ui.FastLifecycle.CameraAction
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Mise au point pilotée par le signal, reprise sans signal en pose manuelle, relance de la
 * caméra (texture d'aperçu remplacée, aucune image) : défauts de la séance du 2026-12-20
 * (sessions « aveugles » jusqu'à une rotation ou une relance).
 */
class FocusKeeperTest {
    private fun keeper() = FocusKeeper(afterMs = 5_000, maxMs = 20_000, convergeMs = 1_500, freshMs = 1_000)

    @Test
    fun receiveTappedPointingAnywhereThenAimedAtTheScreen() {
        val k = keeper()
        // « Recevoir » touché téléphone vers la table : AF continu, net sur la table, aucun signal.
        assertEquals(NONE, k.update(0, running = true, stage = SEARCHING, searchSeq = 1, misses = 0, signal = 0))
        for (t in 250L..4_750L step 250) {
            assertEquals("jamais de point figé sans signal ($t ms)", NONE, k.update(t, true, SEARCHING, 1, 0, signal = 0))
        }
        // Visée de l'écran à 4,8 s : premiers états décodés : le point est figé là, quel que soit
        // l'état de l'AF (un état décodé prouve que le point est assez net ; U2).
        assertEquals(LOCK, k.update(4_800, true, SEARCHING, 1, 0, signal = 3))
    }

    @Test
    fun noLockWhenTheSignalIsStaleOrBeforeTheFocusHadTimeToConverge() {
        val k = keeper()
        assertEquals(NONE, k.update(0, true, SEARCHING, 1, 0, signal = 0))
        assertEquals(NONE, k.update(250, true, SEARCHING, 1, 0, signal = 10))
        // Signal arrêté depuis plus de freshMs : l'AF devenu net ne vise plus forcément l'écran.
        assertEquals(NONE, k.update(1_600, true, SEARCHING, 1, 0, signal = 10))
        // Nouveau balayage (searchSeq change) : au moins convergeMs de continu avant de figer.
        assertEquals(NONE, k.update(2_000, true, SEARCHING, 2, 0, signal = 30))
        assertEquals(NONE, k.update(3_499, true, SEARCHING, 2, 0, signal = 50))
        assertEquals(LOCK, k.update(3_500, true, SEARCHING, 2, 0, signal = 70))
    }

    @Test
    fun afterAnInterruptedReceptionTheRescansFollow5Then10Then20Seconds() {
        val k = keeper()
        assertEquals(NONE, k.update(0, true, LOCKED, 1, 0, signal = 100))
        assertEquals(NONE, k.update(1_000, true, LOCKED, 1, 0, signal = 200)) // réception, puis plus rien
        assertEquals(NONE, k.update(5_999, true, LOCKED, 1, 0, signal = 200))
        assertEquals(RESCAN, k.update(6_000, true, LOCKED, 1, 0, signal = 200))
        // Point relâché (CANCEL), toujours rien : reprise aussi en recherche (R1), à 10 s.
        assertEquals(NONE, k.update(15_999, true, SEARCHING, 2, 0, signal = 200))
        assertEquals(RESCAN, k.update(16_000, true, SEARCHING, 2, 0, signal = 200))
        // Balayage conforme (LOCKING, remise suspendue) : le délai ne court pas (R2) ; puis 20 s.
        for (t in 16_250L..18_500L step 250) assertEquals(NONE, k.update(t, true, LOCKING, 3, 0, signal = 200))
        assertEquals(NONE, k.update(38_499, true, SEARCHING, 4, 0, signal = 200))
        assertEquals(RESCAN, k.update(38_500, true, SEARCHING, 4, 0, signal = 200))
        // Le signal revient : point figé après convergence, délai de reprise ramené à 5 s.
        assertEquals(NONE, k.update(38_750, true, SEARCHING, 5, 0, signal = 260))
        assertEquals(LOCK, k.update(40_250, true, SEARCHING, 5, 0, signal = 320))
        assertEquals(NONE, k.update(40_500, true, LOCKING, 5, 0, signal = 340))
        assertEquals(NONE, k.update(40_750, true, LOCKED, 5, 0, signal = 360))
        assertEquals(NONE, k.update(45_749, true, LOCKED, 5, 0, signal = 360))
        assertEquals(RESCAN, k.update(45_750, true, LOCKED, 5, 0, signal = 360))
    }

    @Test
    fun theSearchIsRescannedEvery5SecondsWithoutGrowingButNeverDuringAWorkingReception() {
        // Troisième relecture, T1 : « Recevoir » touché ailleurs, aucun signal encore : période
        // constante de 5 s (5 s après chaque balayage, ou après un balayage sauté).
        val k = keeper()
        assertEquals(NONE, k.update(0, true, SEARCHING, 1, 0, signal = 0))
        assertEquals(NONE, k.update(4_999, true, SEARCHING, 1, 0, signal = 0))
        assertEquals(RESCAN, k.update(5_000, true, SEARCHING, 1, 0, signal = 0))
        for (t in 5_250L..7_000L step 250) assertEquals(NONE, k.update(t, true, LOCKING, 2, 0, signal = 0))
        assertEquals(NONE, k.update(11_999, true, SEARCHING, 3, 0, signal = 0))
        assertEquals(RESCAN, k.update(12_000, true, SEARCHING, 3, 0, signal = 0))
        // Balayage sauté (l'AF a bougé seul) : le suivant 5 s plus tard, pas 10.
        assertEquals(NONE, k.update(16_999, true, SEARCHING, 3, 0, signal = 0))
        assertEquals(RESCAN, k.update(17_000, true, SEARCHING, 3, 0, signal = 0))
        assertEquals(RESCAN, k.update(22_000, true, SEARCHING, 3, 0, signal = 0))
        assertEquals(RESCAN, k.update(27_000, true, SEARCHING, 3, 0, signal = 0))
        // Point figé sur un signal bref, puis plus rien : toujours la recherche, 5 s constants.
        val b = keeper()
        assertEquals(NONE, b.update(0, true, SEARCHING, 1, 0, signal = 0))
        assertEquals(NONE, b.update(1_000, true, SEARCHING, 1, 0, signal = 4))
        assertEquals(LOCK, b.update(1_500, true, SEARCHING, 1, 0, signal = 6))
        assertEquals(NONE, b.update(1_750, true, LOCKING, 1, 0, signal = 6))
        assertEquals(NONE, b.update(2_000, true, LOCKED, 1, 0, signal = 6))
        assertEquals(RESCAN, b.update(7_000, true, LOCKED, 1, 0, signal = 6))
        assertEquals(NONE, b.update(7_250, true, SEARCHING, 2, 0, signal = 6))
        assertEquals(RESCAN, b.update(12_000, true, SEARCHING, 2, 0, signal = 6))
        assertEquals(RESCAN, b.update(17_000, true, SEARCHING, 2, 0, signal = 6))
        // Seconde relecture, R3 : réception visée, jamais de reprise tant que le signal arrive
        // (le gardien demande le verrou au signal).
        val r = keeper()
        var s = 0L
        for (t in 0L..60_000L step 250) {
            s += 9
            assertTrue("pas de reprise pendant une réception ($t ms)", r.update(t, true, SEARCHING, 1, 0, signal = s) != RESCAN)
        }
    }

    /**
     * Démonstration de la seconde relecture (R2), inversée : le délai sans signal ne court pas
     * pendant un balayage conforme ; il repart de zéro à la reprise de la remise des images.
     */
    @Test
    fun quietClockDoesNotRunDuringTheSweep() {
        val k = FocusKeeper()
        for (t in 0L..2_000L step 250) assertEquals(NONE, k.update(t, true, SEARCHING, 1, 0, signal = 0))
        // Balayage conforme (étape LOCKING, remise suspendue) de 2,25 s à 6,5 s.
        for (t in 2_250L..6_500L step 250) assertEquals(NONE, k.update(t, true, LOCKING, 2, 0, signal = 0))
        // Recherche de nouveau, remise reprise ; aucun état décodé encore : rien avant 5 s.
        assertEquals(NONE, k.update(6_750, true, SEARCHING, 3, 0, signal = 0))
        assertEquals(NONE, k.update(7_000, true, SEARCHING, 3, 0, signal = 0))
        assertEquals(NONE, k.update(11_499, true, SEARCHING, 3, 0, signal = 0))
        assertEquals(RESCAN, k.update(11_500, true, SEARCHING, 3, 0, signal = 0))
    }

    /** Démonstration de la relecture (M1), inversée : le délai repart à 5 s après une relance. */
    @Test
    fun rescanDelayIsResetAcrossACameraRestart() {
        val k = keeper()
        assertEquals(NONE, k.update(0, true, LOCKED, 1, 0, signal = 0))
        assertEquals(NONE, k.update(1_000, true, LOCKED, 1, 0, signal = 10)) // réception
        assertEquals(RESCAN, k.update(6_000, true, LOCKED, 1, 0, signal = 10)) // délai 10 s
        assertEquals(RESCAN, k.update(16_000, true, LOCKED, 2, 0, signal = 10)) // délai 20 s
        // Rotation : caméra relancée (hors capture), puis reprise sans signal.
        assertEquals(NONE, k.update(17_000, false, null, 0, 0, signal = 10))
        assertEquals(NONE, k.update(19_000, true, LOCKED, 3, 0, signal = 10))
        assertEquals(RESCAN, k.update(24_000, true, LOCKED, 3, 0, signal = 10))
    }

    @Test
    fun aSignalKeepsTheLockAndNothingHappensWhileLockingOrOutsideCapture() {
        val k = keeper()
        var s = 0L
        for (t in 0L..60_000L step 250) {
            s += 7
            assertEquals(NONE, k.update(t, true, LOCKED, 1, 0, signal = s))
        }
        // Verrou ou balayage en cours : ni nouveau verrou ni reprise, même longtemps sans signal.
        val l = keeper()
        for (t in 0L..30_000L step 250) assertEquals(NONE, l.update(t, true, LOCKING, 1, 0, signal = 0))
        // Hors capture (chauffe, caméra relancée) : rien, et le délai repart à la reprise.
        val m = keeper()
        assertEquals(NONE, m.update(0, true, LOCKED, 1, 0, signal = 0))
        for (t in 250L..9_750L step 250) assertEquals(NONE, m.update(t, running = false, stage = null, searchSeq = 0, misses = 0, signal = 0))
        assertEquals(NONE, m.update(10_000, true, LOCKED, 1, 0, signal = 0))
        assertEquals(NONE, m.update(14_999, true, LOCKED, 1, 0, signal = 0))
        assertEquals(RESCAN, m.update(15_000, true, LOCKED, 1, 0, signal = 0))
        // Le premier relevé après une pause sert de base : un écart de compteur n'est pas un signal.
        val n = keeper()
        assertEquals(NONE, n.update(0, false, null, 0, 0, signal = 0))
        assertEquals(NONE, n.update(2_000, true, SEARCHING, 1, 0, signal = 500))
        assertEquals(NONE, n.update(3_600, true, SEARCHING, 1, 0, signal = 500))
    }

    @Test
    fun missedLocksWaitLongerBeforeTheNextAttempt() {
        val k = keeper()
        // Deux verrous manqués de suite (NOT_FOCUSED_LOCKED) : 1,5 s × 2² = 6 s de continu.
        assertEquals(NONE, k.update(0, true, SEARCHING, 3, 2, signal = 0))
        var s = 0L
        for (t in 250L..5_750L step 250) {
            s += 10
            assertEquals("pas de nouvel essai avant 6 s ($t ms)", NONE, k.update(t, true, SEARCHING, 3, 2, signal = s))
        }
        assertEquals(LOCK, k.update(6_000, true, SEARCHING, 3, 2, signal = s + 10))
        // L'attente est bornée par maxMs, quel que soit le nombre d'échecs.
        val l = keeper()
        assertEquals(NONE, l.update(0, true, SEARCHING, 1, 30, signal = 0))
        assertEquals(NONE, l.update(19_750, true, SEARCHING, 1, 30, signal = 10))
        assertEquals(LOCK, l.update(20_000, true, SEARCHING, 1, 30, signal = 20))
    }

    @Test
    fun resetForgetsTheGrowingDelay() {
        val k = keeper()
        assertEquals(NONE, k.update(0, true, LOCKED, 1, 0, signal = 0))
        assertEquals(NONE, k.update(500, true, LOCKED, 1, 0, signal = 5))
        assertEquals(RESCAN, k.update(5_500, true, LOCKED, 1, 0, signal = 5)) // délai 10 s
        k.reset()
        assertEquals(NONE, k.update(6_000, true, LOCKED, 1, 0, signal = 5))
        assertEquals(NONE, k.update(10_999, true, LOCKED, 1, 0, signal = 5))
        assertEquals(RESCAN, k.update(11_000, true, LOCKED, 1, 0, signal = 5))
    }

    // ------------------------------------------------------------------ relance de la caméra

    @Test
    fun previewTextureReplacedBeforeTheReconcileRunsRestartsTheCamera() {
        val old = Any()
        val new = Any()
        // Rotation : setPreviewTexture(null) puis setPreviewTexture(new) avant que le fil ctl
        // n'exécute la décision ; elle voit une texture présente et la caméra en marche, mais
        // démarrée sur l'ancienne (abandonnée) : relance.
        assertEquals(CameraAction.RESTART, FastLifecycle.cameraAction(shouldRun = true, running = true, preview = new, startedWith = old))
        assertEquals(CameraAction.NONE, FastLifecycle.cameraAction(shouldRun = true, running = true, preview = old, startedWith = old))
        assertEquals(CameraAction.START, FastLifecycle.cameraAction(shouldRun = true, running = false, preview = new, startedWith = null))
        assertEquals(CameraAction.STOP, FastLifecycle.cameraAction(shouldRun = false, running = true, preview = null, startedWith = old))
        assertEquals(CameraAction.STOP, FastLifecycle.cameraAction(shouldRun = false, running = true, preview = new, startedWith = old))
        assertEquals(CameraAction.NONE, FastLifecycle.cameraAction(shouldRun = false, running = false, preview = null, startedWith = null))
    }

    private fun dog() = FrameWatchdog(stallMs = 2_000, maxRestarts = 3, openGraceMs = 10_000)

    @Test
    fun runningWithoutImagesFor2SecondsRestartsTheCameraThenGivesUp() {
        val w = dog()
        assertEquals(FrameWatchdog.Action.NONE, w.update(0, startSeq = 1, opening = true, streaming = false, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(500, 1, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(1_000, 1, opening = false, streaming = true, images = 30))
        assertEquals(FrameWatchdog.Action.NONE, w.update(2_999, 1, opening = false, streaming = true, images = 30))
        // Plus aucune image depuis 2 s (surface d'aperçu abandonnée) : relance.
        assertEquals(FrameWatchdog.Action.RESTART, w.update(3_000, 1, opening = false, streaming = true, images = 30))
        // Arrêt lent : pas de seconde relance avant le délai de grâce dans la même exécution.
        assertEquals(FrameWatchdog.Action.NONE, w.update(12_999, 1, opening = false, streaming = true, images = 30))
        // Deux démarrages de plus sans aucune image, puis abandon (message et bouton existants).
        var t = 13_000L
        for (run in 2..3) {
            assertEquals(FrameWatchdog.Action.NONE, w.update(t, run, opening = true, streaming = false, images = 0))
            assertEquals(FrameWatchdog.Action.NONE, w.update(t + 500, run, opening = false, streaming = true, images = 0))
            assertEquals(FrameWatchdog.Action.RESTART, w.update(t + 2_500, run, opening = false, streaming = true, images = 0))
            t += 3_000
        }
        assertEquals(FrameWatchdog.Action.NONE, w.update(t, 4, opening = true, streaming = false, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(t + 500, 4, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.GIVE_UP, w.update(t + 2_500, 4, opening = false, streaming = true, images = 0))
        assertEquals("abandon signalé une fois par démarrage", FrameWatchdog.Action.NONE, w.update(t + 30_000, 4, opening = false, streaming = true, images = 0))
        // Démarrage suivant (nouvel essai) encore sans image : abandon de nouveau.
        t += 31_000
        assertEquals(FrameWatchdog.Action.NONE, w.update(t, 5, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.GIVE_UP, w.update(t + 2_000, 5, opening = false, streaming = true, images = 0))
        // Les images reprennent : compte remis à zéro, une panne ultérieure relance de nouveau.
        t += 3_000
        assertEquals(FrameWatchdog.Action.NONE, w.update(t, 6, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(t + 1_000, 6, opening = false, streaming = true, images = 25))
        assertEquals(FrameWatchdog.Action.NONE, w.update(t + 2_000, 6, opening = false, streaming = true, images = 55))
        assertEquals(FrameWatchdog.Action.RESTART, w.update(t + 4_000, 6, opening = false, streaming = true, images = 55))
    }

    @Test
    fun openingGetsAGracePeriodAndStoppedTimeIsNotCounted() {
        val w = dog()
        // Ouverture et configuration légitimement longues (arrêt lent du démarrage précédent).
        assertEquals(FrameWatchdog.Action.NONE, w.update(0, 1, opening = true, streaming = false, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(9_999, 1, opening = true, streaming = false, images = 0))
        // Ouverture bloquée au-delà du délai de grâce (HAL) : relance.
        assertEquals(FrameWatchdog.Action.RESTART, w.update(10_000, 1, opening = true, streaming = false, images = 0))
        // Arrêtée ou en erreur : rien n'est compté.
        assertEquals(FrameWatchdog.Action.NONE, w.update(11_000, 2, opening = false, streaming = false, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(60_000, 2, opening = false, streaming = false, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(60_500, 2, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(62_499, 2, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.RESTART, w.update(62_500, 2, opening = false, streaming = true, images = 0))
        w.reset()
        assertEquals(FrameWatchdog.Action.NONE, w.update(63_000, 3, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.RESTART, w.update(65_000, 3, opening = false, streaming = true, images = 0))
    }

    /** Démonstration de la relecture (I4), inversée : une relance non vue par le sondage ne trompe plus le chien de garde. */
    @Test
    fun watchdogDoesNotRestartAHealthyCameraWhenTheCounterRestartsUnseen() {
        val w = dog()
        assertEquals(FrameWatchdog.Action.NONE, w.update(0, 1, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, w.update(10_000, 1, opening = false, streaming = true, images = 300))
        // Relance (rotation) entre deux sondages ; la nouvelle caméra rend 30 i/s.
        assertEquals(FrameWatchdog.Action.NONE, w.update(10_250, 2, opening = false, streaming = true, images = 5))
        assertEquals(FrameWatchdog.Action.NONE, w.update(11_000, 2, opening = false, streaming = true, images = 30))
        assertEquals(FrameWatchdog.Action.NONE, w.update(11_750, 2, opening = false, streaming = true, images = 55))
        assertEquals(FrameWatchdog.Action.NONE, w.update(12_000, 2, opening = false, streaming = true, images = 62))
        // Même sans numéro de démarrage changé, un compteur qui redescend recale la base.
        val v = dog()
        assertEquals(FrameWatchdog.Action.NONE, v.update(0, 1, opening = false, streaming = true, images = 0))
        assertEquals(FrameWatchdog.Action.NONE, v.update(10_000, 1, opening = false, streaming = true, images = 300))
        assertEquals(FrameWatchdog.Action.NONE, v.update(10_250, 1, opening = false, streaming = true, images = 5))
        assertEquals(FrameWatchdog.Action.NONE, v.update(12_000, 1, opening = false, streaming = true, images = 62))
    }

    @Test
    fun repeatedUnexpectedCaptureFailuresAreReportedOnce() {
        val g = CaptureFailures(threshold = 15)
        repeat(14) { assertFalse(g.onFailed(flushed = false)) }
        assertTrue(g.onFailed(flushed = false))
        assertFalse("signalé une seule fois", g.onFailed(flushed = false))
        // Un résultat complet remet à zéro ; les requêtes vidées (fermeture) ne comptent pas.
        g.onCompleted()
        repeat(100) { assertFalse(g.onFailed(flushed = true)) }
        repeat(14) { assertFalse(g.onFailed(flushed = false)) }
        g.onCompleted()
        repeat(14) { assertFalse(g.onFailed(flushed = false)) }
        assertTrue(g.onFailed(flushed = false))
    }
}
