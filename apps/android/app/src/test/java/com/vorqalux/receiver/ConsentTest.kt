package com.vorqalux.receiver

import com.vorqalux.receiver.core.FastManifest
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.ui.AcceptQuestion
import com.vorqalux.receiver.ui.ConsentAction
import com.vorqalux.receiver.ui.ConsentGate
import com.vorqalux.receiver.ui.ReceiveConsent
import com.vorqalux.receiver.ui.SimpleReceive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Consentement à la réception du parcours simple ([ConsentGate]) : annonce, accord, refus, même
 * fichier refusé revu, reprise d'un fichier déjà accepté, place insuffisante, deux émetteurs.
 * [Screen] joue la décision et la question affichée du modèle de vue (FastViewModel.askConsent, mêmes
 * fonctions) et rejoue ses gestes (acceptAnnounced, refuseAnnounced) ; confirmations envoyées.
 */
class ConsentTest {
    private val mib = 1L shl 20
    private val gib = 1L shl 30

    private fun manifest(id: String, size: Long = 1_933_548, resumable: Boolean = false) = FastManifest(
        manifestId = id, safeName = "rapport.pdf", fileSize = size, chunkCount = 8,
        fileSha256 = "ab".repeat(32), resumable = resumable,
    )

    private class Screen(val gate: ConsentGate = ConsentGate(), val simple: Boolean = true) {
        var shown: AcceptQuestion? = null
        val confirmed = mutableListOf<String>()
        var freeReads = 0
        var now = 0L

        /** Un sondage (250 ms plus tard) avec [pending] en attente d'accord. */
        fun poll(pending: FastManifest?, free: Long = 50L shl 30): ConsentAction =
            poll(FastSnapshot(abi = 2, state = if (pending != null) "AWAIT_CONFIRMATION" else "SEARCHING", pendingManifest = pending), free)

        fun poll(snap: FastSnapshot, free: Long = 50L shl 30): ConsentAction {
            now += 250
            val a = gate.onSnapshot(snap, simple, shown, now) {
                freeReads++
                free
            }
            shown = a.questionAfter(shown)
            if (a is ConsentAction.Confirm) confirmed += a.manifestId
            return a
        }

        /** « Recevoir » ; la confirmation part si ce fichier attend encore ([pendingNow]). */
        fun accept(pendingNow: String?) {
            val id = shown!!.manifest.manifestId
            shown = null
            gate.accept(id, now, confirmSent = pendingNow == id)
            if (pendingNow == id) confirmed += id
        }

        /** « Refuser ». */
        fun refuse() {
            gate.refuse(shown!!.manifest.manifestId)
            shown = null
        }
    }

    @Test
    fun announcedFileIsAskedOnceAndNothingStartsBeforeAccept() {
        val sc = Screen()
        assertEquals(ConsentAction.None, sc.poll(null))
        assertTrue(sc.poll(manifest("A")) is ConsentAction.Ask)
        assertEquals(ReceiveConsent.Decision.ASK, sc.shown!!.decision)
        assertEquals("A", sc.shown!!.manifest.manifestId)
        // Le fichier reste annoncé (l'émetteur boucle) : une seule question, aucune confirmation.
        repeat(40) { assertEquals(ConsentAction.None, sc.poll(manifest("A"))) }
        assertTrue(sc.confirmed.isEmpty())
        assertEquals(1, sc.freeReads)
    }

    @Test
    fun acceptConfirmsOnceThenReceptionGoesOn() {
        val sc = Screen()
        sc.poll(manifest("A"))
        sc.accept(pendingNow = "A")
        // Tant que le cœur n'a pas vu la confirmation, A attend encore : ni question ni
        // confirmation de plus dans la seconde.
        assertEquals(ConsentAction.None, sc.poll(manifest("A")))
        // Confirmé : plus rien n'attend.
        repeat(10) { assertEquals(ConsentAction.None, sc.poll(null)) }
        assertEquals(listOf("A"), sc.confirmed)
        assertNull(sc.shown)
    }

    @Test
    fun refusedFileSeenAgainIsNotProposedDuringThisScreen() {
        val sc = Screen()
        sc.poll(manifest("A"))
        sc.refuse()
        assertTrue(sc.gate.isRefused("A"))
        // Le même émetteur continue d'annoncer A : aucune question, aucune confirmation.
        repeat(40) { assertEquals(ConsentAction.None, sc.poll(manifest("A"))) }
        // A disparaît (pause, émetteur arrêté) puis revient : toujours rien.
        repeat(20) { sc.poll(null) }
        assertEquals(ConsentAction.None, sc.poll(manifest("A")))
        // Nouvelle session native (« Réessayer ») : le refus tient toujours.
        sc.gate.newSession()
        assertEquals(ConsentAction.None, sc.poll(manifest("A")))
        assertTrue(sc.confirmed.isEmpty())
        assertNull(sc.shown)
        // Un autre fichier annoncé ensuite est proposé.
        assertTrue(sc.poll(manifest("B")) is ConsentAction.Ask)
        assertEquals("B", sc.shown!!.manifest.manifestId)
    }

    @Test
    fun refusalsAreForgottenOnANewScreenOpening() {
        val sc = Screen()
        sc.poll(manifest("A"))
        sc.refuse()
        sc.gate.newScreen()
        assertFalse(sc.gate.isRefused("A"))
        assertTrue(sc.gate.refusedIds().isEmpty())
        assertTrue(sc.poll(manifest("A")) is ConsentAction.Ask)
    }

    @Test
    fun questionIsKeptThroughShortGapsThenWithdrawnAndAskedAgain() {
        val sc = Screen()
        sc.poll(manifest("A"))
        // Absence courte (moins de 2,5 s) : la question reste.
        repeat(8) { assertEquals(ConsentAction.None, sc.poll(null)) }
        assertEquals("A", sc.shown!!.manifest.manifestId)
        // Absence longue (pause en arrière-plan, émetteur arrêté) : question retirée.
        var withdrawn = false
        repeat(12) { if (sc.poll(null) == ConsentAction.Withdraw("A")) withdrawn = true }
        assertTrue(withdrawn)
        assertNull(sc.shown)
        // A revient : la question est reposée.
        assertTrue(sc.poll(manifest("A")) is ConsentAction.Ask)
        assertTrue(sc.confirmed.isEmpty())
    }

    @Test
    fun twoSendersDoNotMakeTheQuestionFlicker() {
        // Deux écrans dans le champ : le fichier en attente alterne A, B d'un sondage à l'autre.
        val sc = Screen()
        sc.poll(manifest("A"))
        repeat(40) { i ->
            assertEquals(ConsentAction.None, sc.poll(manifest(if (i % 2 == 0) "B" else "A")))
            assertEquals("A", sc.shown!!.manifest.manifestId)
        }
        // « Recevoir » alors que B attend : pas de confirmation tout de suite (elle échouerait),
        // puis confirmation sans question dès que A attend de nouveau.
        sc.accept(pendingNow = "B")
        assertTrue(sc.confirmed.isEmpty())
        // B, jamais accepté ni refusé, est proposé à son tour.
        assertTrue(sc.poll(manifest("B")) is ConsentAction.Ask)
        assertEquals(ConsentAction.Confirm("A"), sc.poll(manifest("A")))
        assertEquals(listOf("A"), sc.confirmed)
        // A attend encore (le cœur n'a pas encore vu la confirmation) : pas de rafale.
        assertEquals(ConsentAction.None, sc.poll(manifest("A")))
        assertEquals(listOf("A"), sc.confirmed)
    }

    @Test
    fun refusedSenderDoesNotChaseTheOtherQuestion() {
        // A refusé, B proposé ; l'émetteur de A continue : la question de B reste.
        val sc = Screen()
        sc.poll(manifest("A"))
        sc.refuse()
        assertTrue(sc.poll(manifest("B")) is ConsentAction.Ask)
        repeat(40) { i ->
            assertEquals(ConsentAction.None, sc.poll(manifest(if (i % 2 == 0) "A" else "B")))
            assertEquals("B", sc.shown!!.manifest.manifestId)
        }
        assertTrue(sc.confirmed.isEmpty())
    }

    @Test
    fun alreadyAcceptedFileResumesWithoutQuestion() {
        // Session conservée de ce fichier (acceptée plus tôt sur ce téléphone) : reprise. Le cœur
        // ne reprend lui-même que le premier contenu vu ; les suivants passent par cette attente.
        val sc = Screen()
        assertEquals(ConsentAction.Confirm("A"), sc.poll(manifest("A", resumable = true)))
        assertNull(sc.shown)
        // La place n'est pas relue pour une reprise.
        assertEquals(0, sc.freeReads)
        // Pas de rafale tant que le fichier attend encore.
        assertEquals(ConsentAction.None, sc.poll(manifest("A", resumable = true)))
        assertEquals(listOf("A"), sc.confirmed)
    }

    @Test
    fun anAcceptedFileTakesTheQuestionOfAnotherOneAway() {
        // X demandé, sans réponse ; F, déjà accepté, est vu : il est repris au premier sondage, et la
        // question de X ne reste pas affichée pendant sa réception. Même chose pour le message de place.
        for (free in listOf(50 * gib, 0L)) {
            val sc = Screen()
            assertTrue(sc.poll(manifest("X"), free) is ConsentAction.Ask)
            assertEquals(ConsentAction.Confirm("F"), sc.poll(manifest("F", resumable = true), free))
            assertNull(sc.shown)
            repeat(20) { assertEquals(ConsentAction.None, sc.poll(FastSnapshot(abi = 2, state = "RECEIVING", manifest = manifest("F")))) }
            assertNull(sc.shown)
            assertEquals(listOf("F"), sc.confirmed)
        }
    }

    @Test
    fun anAcceptedFileDoesNotWaitForTheAnswerWithTwoSenders() {
        // X revu sans cesse : la question ne serait jamais oubliée, F ne doit pas en dépendre.
        val sc = Screen()
        sc.poll(manifest("X"))
        repeat(3) { sc.poll(manifest("X")) }
        assertEquals(ConsentAction.Confirm("F"), sc.poll(manifest("F", resumable = true)))
        assertNull(sc.shown)
    }

    @Test
    fun anAcceptedFileNeverOverridesAnAnswerOfTheUser() {
        // Refusé pendant cette ouverture de l'écran : pas repris, et la question de X reste.
        val refused = Screen()
        refused.gate.refuse("F")
        refused.poll(manifest("X"))
        repeat(20) { i -> assertEquals(ConsentAction.None, refused.poll(manifest(if (i % 2 == 0) "F" else "X", resumable = i % 2 == 0))) }
        assertEquals("X", refused.shown!!.manifest.manifestId)
        assertTrue(refused.confirmed.isEmpty())
        // « Recevoir » sur X vient d'être envoyé : un instantané plus ancien où F attend ne le défait pas.
        val accepted = Screen()
        accepted.poll(manifest("X"))
        accepted.accept(pendingNow = "X")
        assertEquals(ConsentAction.None, accepted.poll(manifest("F", resumable = true)))
        assertEquals(listOf("X"), accepted.confirmed)
    }

    @Test
    fun theTechnicalScreenResumesAnAcceptedFileOnceAndAsksForTheOthers() {
        val sc = Screen(simple = false)
        val x = FastSnapshot(abi = 2, state = "AWAIT_CONFIRMATION", pendingManifest = manifest("X"))
        val f = x.copy(pendingManifest = manifest("F", resumable = true))
        // Jamais accepté : boîte de l'écran technique, aucune confirmation d'office.
        repeat(20) { assertEquals(ConsentAction.None, sc.poll(x)) }
        assertEquals("X", SimpleReceive.manualQuestion(x, emptySet(), false)!!.manifestId)
        // Déjà accepté : repris, sans boîte, une seule fois par session.
        assertEquals(ConsentAction.Confirm("F"), sc.poll(f))
        repeat(20) { assertEquals(ConsentAction.None, sc.poll(f)) }
        assertNull(SimpleReceive.manualQuestion(f, emptySet(), false))
        // Reprise refusée par le cœur : la boîte revient, avec l'erreur.
        assertEquals("F", SimpleReceive.manualQuestion(f, setOf("F"), false)!!.manifestId)
        assertNull(SimpleReceive.manualQuestion(f, setOf("F"), true))
        assertNull(SimpleReceive.manualQuestion(x.copy(state = "PAUSED"), emptySet(), false))
        sc.gate.newSession()
        assertEquals(ConsentAction.Confirm("F"), sc.poll(f))
        assertNull(sc.shown)
    }

    @Test
    fun aFileBeingPublishedIsNotInterruptedByAResume() {
        // Tous les blocs de A sont reçus, sa publication n'est pas faite, F attend : confirmer F fermerait A.
        for (simple in listOf(true, false)) {
            val sc = Screen(simple = simple)
            val s = FastSnapshot(abi = 2, state = "AWAIT_CONFIRMATION", manifest = manifest("A"), pendingManifest = manifest("F", resumable = true))
            repeat(8) { assertEquals(ConsentAction.None, sc.poll(s)) }
            // Publication en échec : F n'attend plus pour rien.
            assertEquals(ConsentAction.Confirm("F"), sc.poll(s.copy(backgroundError = "[IO] disque plein")))
        }
    }

    @Test
    fun insufficientSpaceShowsTheSpaceMessageInstead() {
        val sc = Screen()
        assertTrue(sc.poll(manifest("A", size = 200 * mib), free = 100 * mib) is ConsentAction.Ask)
        assertEquals(ReceiveConsent.Decision.ASK_SPACE, sc.shown!!.decision)
        assertEquals(100 * mib, sc.shown!!.freeBytes)
        // « Réessayer » : message fermé, session rouverte ; la place a été libérée : question.
        sc.gate.dismiss("A")
        sc.shown = null
        sc.gate.newSession()
        sc.poll(manifest("A", size = 200 * mib), free = 2 * gib)
        assertEquals(ReceiveConsent.Decision.ASK, sc.shown!!.decision)
        assertTrue(sc.confirmed.isEmpty())
    }

    @Test
    fun spaceIsJudgedOnTheSessionBudget() {
        // Constat de relecture : place libérée en arrière-plan, mais le cœur juge sur le budget
        // figé à l'ouverture de la session : le message de place doit rester.
        assertEquals(100 * mib, SimpleReceive.spaceForConsent(freeNow = 5 * gib, sessionBudget = 100 * mib))
        assertEquals(100 * mib, SimpleReceive.spaceForConsent(freeNow = 100 * mib, sessionBudget = 5 * gib))
        assertEquals(100 * mib, SimpleReceive.spaceForConsent(freeNow = -1, sessionBudget = 100 * mib))
        assertEquals(100 * mib, SimpleReceive.spaceForConsent(freeNow = 100 * mib, sessionBudget = -1))
        assertEquals(-1L, SimpleReceive.spaceForConsent(freeNow = -1, sessionBudget = -1))
        val sc = Screen()
        sc.poll(manifest("A", size = 200 * mib), free = SimpleReceive.spaceForConsent(5 * gib, 100 * mib))
        assertEquals(ReceiveConsent.Decision.ASK_SPACE, sc.shown!!.decision)
    }

    @Test
    fun refusedListIsBounded() {
        val g = ConsentGate()
        for (i in 0 until ConsentGate.MAX_REFUSED + 5) g.refuse("id$i")
        assertEquals(ConsentGate.MAX_REFUSED, g.refusedIds().size)
        assertFalse(g.isRefused("id0"))
        assertTrue(g.isRefused("id${ConsentGate.MAX_REFUSED + 4}"))
        // Refuser de nouveau un fichier déjà refusé n'en chasse aucun autre.
        g.refuse("id${ConsentGate.MAX_REFUSED + 4}")
        assertTrue(g.isRefused("id5"))
    }

    @Test
    fun screenShowsOnlyTheQuestionForAFileAwaitingConsent() {
        // Parcours simple, état AWAIT_CONFIRMATION : le fichier n'est montré que par la question
        // (ni « Réception… » ni barre avant l'accord).
        assertFalse(SimpleReceive.announced(false, "A", emptySet(), awaitingConsent = true))
        assertFalse(SimpleReceive.announced(false, null, emptySet(), awaitingConsent = false))
        // Écran technique ou fichier qui n'attend pas l'accord : annoncé.
        assertTrue(SimpleReceive.announced(false, "A", emptySet(), awaitingConsent = false))
        // Fichier refusé revu : l'écran reste en recherche.
        assertFalse(SimpleReceive.announced(false, "A", setOf("A"), awaitingConsent = false))
        assertTrue(SimpleReceive.announced(false, "B", setOf("A"), awaitingConsent = false))
        // Session en cours : annoncée quoi qu'il attende.
        assertTrue(SimpleReceive.announced(true, "A", setOf("A"), awaitingConsent = true))
    }

    @Test
    fun onlyAFileAwaitingConfirmationIsSubmitted() {
        val m = manifest("A")
        assertEquals(m, SimpleReceive.consentCandidate("AWAIT_CONFIRMATION", m, finalFilePresent = false))
        // Pause, réception d'un autre fichier, recherche, fichier déjà publié : rien n'est soumis.
        for (st in listOf("PAUSED", "RECEIVING", "SEARCHING", "MANIFEST_PENDING", null)) {
            assertNull(SimpleReceive.consentCandidate(st, m, finalFilePresent = false))
        }
        assertNull(SimpleReceive.consentCandidate("AWAIT_CONFIRMATION", m, finalFilePresent = true))
        assertNull(SimpleReceive.consentCandidate("AWAIT_CONFIRMATION", null, finalFilePresent = false))
    }

    @Test
    fun nativeSnapshotAwaitingConfirmationIsAsked() {
        // Instantané de la session rapide en attente d'accord (champs du contrat natif) : la
        // question porte sur son fichier, nom et taille lus tels quels.
        val snap = FastSnapshot.parse(
            """{"abi":2,"state":"AWAIT_CONFIRMATION","manifest":null,"pending_manifest":{""" +
                """"manifest_id":"5d65de9ae589de2a74d808d9d96125371fcbb7cfe59bcb6f05d4c75e1d937726",""" +
                """"tag":"5d65de9ae589de2a","safe_name":"sample-200k.bin","file_size":200000,"chunk_count":1,""" +
                """"file_sha256":"21b74171c5d13ad9128ec5ef970e5de3eafc5e53b18cde8ccaed4b096650f62a","resumable":false}}""",
        )
        val m = SimpleReceive.consentCandidate(snap.state, snap.pendingManifest, snap.finalFile != null)!!
        val sc = Screen()
        assertTrue(sc.poll(m) is ConsentAction.Ask)
        assertEquals("sample-200k.bin", sc.shown!!.manifest.safeName)
        assertEquals(200_000L, sc.shown!!.manifest.fileSize)
    }
}
