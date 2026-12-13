package com.vorqalux.receiver

import com.vorqalux.receiver.tx.SendTrouble
import com.vorqalux.receiver.tx.SendTroubles
import com.vorqalux.receiver.tx.StopCause
import com.vorqalux.receiver.ui.AutoAccept
import com.vorqalux.receiver.ui.FastLifecycle
import com.vorqalux.receiver.ui.FastPhase
import com.vorqalux.receiver.ui.SimpleReceive
import com.vorqalux.receiver.ui.SimpleRxStage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Règles du parcours simple : acceptation automatique, cycle de vie, étapes, raisons d'arrêt. */
class SimpleFlowTest {
    private val mib = 1L shl 20
    private val gib = 1L shl 30

    @Test
    fun autoAcceptSmallFileWithoutQuestion() {
        // Fichiers des essais du 2026-12-13 (environ 1,9 Mo) : acceptés sans question.
        assertEquals(AutoAccept.Decision.ACCEPT, AutoAccept.decide(1_900_000, 50 * gib))
        assertEquals(AutoAccept.Decision.ACCEPT, AutoAccept.decide(100 * mib, 50 * gib))
        // Espace libre inconnu : la place n'est pas en cause.
        assertEquals(AutoAccept.Decision.ACCEPT, AutoAccept.decide(1_900_000, -1))
    }

    @Test
    fun autoAcceptAsksAbove100MiB() {
        assertEquals(AutoAccept.Decision.ASK_LARGE, AutoAccept.decide(100 * mib + 1, 50 * gib))
        assertEquals(AutoAccept.Decision.ASK_LARGE, AutoAccept.decide(4 * gib, -1))
    }

    @Test
    fun autoAcceptAsksWhenSpaceIsShort() {
        // Règle du cœur : fichier + temporaires (fichier + moitié + 64 Mio) dans la place libre.
        assertEquals(5 * mib + 64 * mib, AutoAccept.neededBytes(2 * mib))
        assertEquals(AutoAccept.Decision.ASK_SPACE, AutoAccept.decide(200 * mib, 100 * mib))
        // Cas relevé en relecture : 80 Mio avec 200 Mio libres, le cœur refuserait (264 Mio nécessaires).
        assertEquals(AutoAccept.Decision.ASK_SPACE, AutoAccept.decide(80 * mib, 200 * mib))
        // La place passe avant la taille.
        assertEquals(AutoAccept.Decision.ASK_SPACE, AutoAccept.decide(500 * mib, gib))
        assertEquals(AutoAccept.Decision.ASK_SPACE, AutoAccept.decide(2 * mib, 50 * mib))
        assertEquals(AutoAccept.Decision.ACCEPT, AutoAccept.decide(2 * mib, AutoAccept.neededBytes(2 * mib)))
        assertEquals(AutoAccept.Decision.ASK_SPACE, AutoAccept.decide(2 * mib, AutoAccept.neededBytes(2 * mib) - 1))
    }

    @Test
    fun noPauseNorResumeOnFinalizedSession() {
        // Défaut corrigé : après la fin d'une réception, arrière-plan puis premier plan appelaient
        // pause et reprise sur une session finalisée ([INVALID_STATE]).
        assertFalse(FastLifecycle.pauseResumeAllowed(true, FastPhase.DONE))
        assertFalse(FastLifecycle.pauseResumeAllowed(true, FastPhase.FINALIZING))
        assertFalse(FastLifecycle.pauseResumeAllowed(true, FastPhase.SETUP))
        assertFalse(FastLifecycle.pauseResumeAllowed(false, FastPhase.CAPTURE))
        // Capture (et ouverture) : la pause en arrière-plan est gardée telle quelle.
        assertTrue(FastLifecycle.pauseResumeAllowed(true, FastPhase.CAPTURE))
        assertTrue(FastLifecycle.pauseResumeAllowed(true, FastPhase.OPENING))
    }

    private fun stage(
        phase: FastPhase = FastPhase.CAPTURE,
        granted: Boolean = true,
        denied: Boolean = false,
        hasCamera: Boolean = true,
        known: Boolean = true,
        busy: Boolean = false,
        startError: Boolean = false,
        state: String? = "SEARCHING",
        announced: Boolean = false,
        question: Boolean = false,
        cameraError: Boolean = false,
        passed: Boolean? = null,
    ) = SimpleReceive.stage(phase, granted, denied, hasCamera, known, busy, startError, state, announced, question, cameraError, passed)

    @Test
    fun receiveStages() {
        assertEquals(SimpleRxStage.CAMERA_NEEDED, stage(phase = FastPhase.SETUP, granted = false))
        assertEquals(SimpleRxStage.CAMERA_REFUSED, stage(phase = FastPhase.SETUP, granted = false, denied = true))
        assertEquals(SimpleRxStage.NO_CAMERA, stage(phase = FastPhase.SETUP, hasCamera = false))
        // Caméras pas encore énumérées : attente, pas d'erreur.
        assertEquals(SimpleRxStage.OPENING, stage(phase = FastPhase.SETUP, hasCamera = false, known = false))
        assertEquals(SimpleRxStage.FAILED, stage(phase = FastPhase.SETUP, startError = true))
        assertEquals(SimpleRxStage.OPENING, stage(phase = FastPhase.SETUP, busy = true, startError = true))
        assertEquals(SimpleRxStage.OPENING, stage(phase = FastPhase.OPENING))
        assertEquals(SimpleRxStage.SEARCHING, stage())
        assertEquals(SimpleRxStage.RECEIVING, stage(state = "RECEIVING", announced = true))
        assertEquals(SimpleRxStage.QUESTION, stage(state = "AWAIT_CONFIRMATION", announced = true, question = true))
        assertEquals(SimpleRxStage.CAMERA_ERROR, stage(cameraError = true))
        assertEquals(SimpleRxStage.STORAGE_LOW, stage(state = "LOW_STORAGE", announced = true))
        assertEquals(SimpleRxStage.FAILED, stage(state = "ERROR"))
        // Acceptation automatique refusée par le cœur : visible, avec « Réessayer ».
        assertEquals(
            SimpleRxStage.FAILED,
            SimpleReceive.stage(FastPhase.CAPTURE, true, false, true, true, false, false, "AWAIT_CONFIRMATION", true, false, false, null, acceptFailed = true),
        )
        assertEquals(SimpleRxStage.VERIFYING, stage(phase = FastPhase.FINALIZING))
        assertEquals(SimpleRxStage.RECEIVED, stage(phase = FastPhase.DONE, passed = true))
        assertEquals(SimpleRxStage.NOT_VERIFIED, stage(phase = FastPhase.DONE, passed = false))
        assertEquals(SimpleRxStage.NOT_VERIFIED, stage(phase = FastPhase.DONE, passed = null))
    }

    @Test
    fun percentOfVerifiedBytes() {
        assertNull(SimpleReceive.percent(null, 10))
        assertNull(SimpleReceive.percent(5, 0))
        assertEquals(0, SimpleReceive.percent(0, 1000))
        assertEquals(33, SimpleReceive.percent(1, 3))
        // 100 % seulement quand tout est vérifié.
        assertEquals(99, SimpleReceive.percent(999_999, 1_000_000))
        assertEquals(100, SimpleReceive.percent(1_000_000, 1_000_000))
    }

    @Test
    fun sendTroubleFromRealMessages() {
        // Messages tels qu'écrits par SendActivity et SendViewModel.
        val reduced = "résolution d'écran réduite : mode 1080×2340, alors que l'écran offre 1440×3120 ; l'image serait agrandie par l'écran."
        val window = "surface 1000×2000 différente du mode d'affichage 1440×3120 : la trame serait mise à l'échelle par le système."
        val orientation = "l'écran n'est pas passé en paysage (surface 1440×3120) : émission impossible ici"
        val config = "la taille ou l'orientation de la fenêtre a changé (écran partagé, pliage, rotation) : émission arrêtée"
        assertEquals(SendTrouble.RESOLUTION, SendTroubles.classify(StopCause.ERROR, reduced))
        assertEquals(SendTrouble.WINDOW, SendTroubles.classify(StopCause.ERROR, window))
        assertEquals(SendTrouble.ORIENTATION, SendTroubles.classify(StopCause.ERROR, orientation))
        assertEquals(SendTrouble.LAYOUT_CHANGED, SendTroubles.classify(StopCause.CONFIG_CHANGED, config))
        assertEquals(SendTrouble.TOO_SMALL, SendTroubles.classify(StopCause.ERROR, "surface 10×10 : zone d'émission vide après l'habillage et les marges"))
        assertEquals(SendTrouble.TOO_SMALL, SendTroubles.classify(null, "Démarrage refusé : zone trop petite"))
        assertEquals(SendTrouble.SPACE, SendTroubles.classify(null, "copie du fichier : espace insuffisant : 10 octets à copier, 5 libres"))
        assertEquals(SendTrouble.FILE, SendTroubles.classify(null, "copie du fichier : fichier illisible"))
        assertEquals(SendTrouble.OTHER, SendTroubles.classify(null, "préparation : [INTERNAL] x"))
        // Arrêts voulus : aucun conseil.
        for (c in listOf(StopCause.STOP_BUTTON, StopCause.TAP, StopCause.BACK, StopCause.END)) {
            assertEquals(SendTrouble.NONE, SendTroubles.classify(c, null))
            assertNull(SendTroubles.classify(c, null).advice())
        }
        // Interruptions : envoyer à nouveau.
        for (c in listOf(StopCause.BACKGROUND, StopCause.FOCUS_LOST, StopCause.SCREEN_OFF, StopCause.SURFACE_LOST)) {
            assertEquals(SendTrouble.INTERRUPTED, SendTroubles.classify(c, null))
        }
        assertEquals(SendTrouble.OTHER, SendTroubles.classify(StopCause.ERROR, "démarrage : réponse native sans trame placée dans la zone"))
        assertEquals(SendTrouble.NONE, SendTroubles.classify(null, null))
    }

    @Test
    fun sendBlockersBeforeStart() {
        assertNull(SendTroubles.beforeStart(previewRefused = false, reducedResolution = false, startMessage = null))
        assertEquals(SendTrouble.RESOLUTION, SendTroubles.beforeStart(previewRefused = true, reducedResolution = true, startMessage = null))
        assertEquals(SendTrouble.TOO_SMALL, SendTroubles.beforeStart(previewRefused = true, reducedResolution = false, startMessage = null))
        assertEquals(SendTrouble.TOO_SMALL, SendTroubles.beforeStart(false, false, "Démarrage refusé : zone trop petite"))
        assertEquals(SendTrouble.OTHER, SendTroubles.beforeStart(false, false, "autre chose"))
    }

    @Test
    fun sendTroubleMarkersStillInTheSendScreenSources() {
        // Les fragments reconnus doivent rester dans les messages de l'écran Envoyer.
        val dir = File("src/main/java/com/vorqalux/receiver/tx")
        val src = File(dir, "SendActivity.kt").readText() + File(dir, "SendViewModel.kt").readText()
        for (m in listOf(
            SendTroubles.REDUCED_RESOLUTION, SendTroubles.NOT_DISPLAY_MODE, SendTroubles.ORIENTATION_NOT_REACHED,
            SendTroubles.EMPTY_ZONE, SendTroubles.START_REFUSED, SendTroubles.NO_SPACE, SendTroubles.COPY_FAILED,
        )) {
            assertTrue("« $m » absent des messages de l'écran Envoyer", src.contains(m))
        }
    }
}
