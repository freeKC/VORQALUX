package com.vorqalux.receiver

import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.tx.Countdown
import com.vorqalux.receiver.tx.SendEstimate
import com.vorqalux.receiver.tx.SendPhase
import com.vorqalux.receiver.tx.SendTrouble
import com.vorqalux.receiver.tx.SendTroubles
import com.vorqalux.receiver.tx.SendViewModel
import com.vorqalux.receiver.tx.ShareFlow
import com.vorqalux.receiver.tx.StopCause
import com.vorqalux.receiver.tx.ZeroTap
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * « Zéro appui » (décision du propriétaire du 2026-12-13) et cible de partage : règles pures.
 */
class AutoStartTest {
    @Test
    fun firstTimeShowsSafetyScreenThenCountdown() {
        // Première émission sur l'appareil : écran de sécurité (« J'ai compris »).
        assertEquals(ZeroTap.Step.SAFETY_SCREEN, ZeroTap.step(consent = false, autoInterrupted = false))
        assertEquals(ZeroTap.Step.SAFETY_SCREEN, ZeroTap.step(consent = false, autoInterrupted = true))
        // Fois suivantes : compte à rebours.
        assertEquals(ZeroTap.Step.COUNTDOWN, ZeroTap.step(consent = true, autoInterrupted = false))
        // Compte à rebours interrompu : un appui sur « Démarrer ».
        assertEquals(ZeroTap.Step.MANUAL, ZeroTap.step(consent = true, autoInterrupted = true))
        // Accord retiré dans « À propos » : de nouveau l'écran de sécurité.
        assertEquals(ZeroTap.Step.SAFETY_SCREEN, ZeroTap.step(consent = false, autoInterrupted = false))
    }

    @Test
    fun countdownStartsTheEmissionAfterTwoSeconds() {
        val c = Countdown()
        assertEquals(Countdown.State.Running(2), c.start(10_000))
        assertEquals(Countdown.State.Running(2), c.tick(10_100, gateOpen = true))
        assertEquals(Countdown.State.Running(1), c.tick(11_000, gateOpen = true))
        assertEquals(Countdown.State.Running(1), c.tick(11_900, gateOpen = true))
        assertEquals(Countdown.State.Done, c.tick(12_000, gateOpen = true))
        // Fini : plus rien ne change.
        assertEquals(Countdown.State.Done, c.tick(12_100, gateOpen = false))
    }

    @Test
    fun countdownCancelledByUserOrLostFocus() {
        val c = Countdown()
        c.start(0)
        c.cancel()
        assertEquals(Countdown.State.Cancelled, c.state)
        assertEquals(Countdown.State.Cancelled, c.tick(5_000, gateOpen = true))
        // Perte du focus (ou arrière-plan, écran éteint, verrouillé) pendant le compte à rebours.
        val d = Countdown()
        d.start(0)
        assertEquals(Countdown.State.Cancelled, d.tick(500, gateOpen = false))
        assertFalse(d.running)
    }

    @Test
    fun gateNeedsForegroundFocusScreenOnAndUnlocked() {
        assertTrue(ZeroTap.gateOpen(resumed = true, hasFocus = true, interactive = true, keyguardLocked = false))
        assertFalse(ZeroTap.gateOpen(resumed = false, hasFocus = true, interactive = true, keyguardLocked = false))
        assertFalse(ZeroTap.gateOpen(resumed = true, hasFocus = false, interactive = true, keyguardLocked = false))
        assertFalse(ZeroTap.gateOpen(resumed = true, hasFocus = true, interactive = false, keyguardLocked = false))
        assertFalse(ZeroTap.gateOpen(resumed = true, hasFocus = true, interactive = true, keyguardLocked = true))
    }

    @Test
    fun estimatedDurationIsAMinimum() {
        // 1 933 548 octets : 8 200 symboles de 256 octets ; NET 259,14 Kio/s (prévisualisation 2340 × 900).
        val s = SendEstimate.seconds(1_933_548, 259.13977272727266)!!
        assertEquals(8L, s) // 2 099 200 octets ÷ 265 359 o/s = 7,9 s, arrondi au-dessus
        assertEquals("Durée estimée : au moins 8 s", PlainText.estimatedDuration(s))
        // 25 529 991 octets à 100 Kio/s : 100 450 symboles, 251,1 s : « au moins 4 min ».
        assertEquals("Durée estimée : au moins 4 min", PlainText.estimatedDuration(SendEstimate.seconds(25_529_991, 100.0)!!))
        assertEquals(listOf("Durée estimée", "au moins 4 min"), PlainText.estimatedDurationShort(251))
        assertNull(SendEstimate.seconds(1_000, null))
        assertNull(SendEstimate.seconds(1_000, 0.0))
        assertNull(SendEstimate.seconds(null, 100.0))
    }

    @Test
    fun shareIntentAnalysis() {
        assertEquals(ShareFlow.Request.Stream, ShareFlow.classify(ShareFlow.ACTION_SEND, "content", null, null))
        // Un fichier partagé avec un texte d'accompagnement : le fichier.
        assertEquals(ShareFlow.Request.Stream, ShareFlow.classify(ShareFlow.ACTION_SEND, "CONTENT", "regarde ça", "photo"))
        assertEquals(ShareFlow.Request.FileStream, ShareFlow.classify(ShareFlow.ACTION_SEND, "file", null, null))
        assertTrue(ShareFlow.classify(ShareFlow.ACTION_SEND, "https", null, null) is ShareFlow.Request.Refused)
        assertEquals(
            ShareFlow.Request.Text("partage.txt", "https://exemple.org/page"),
            ShareFlow.classify(ShareFlow.ACTION_SEND, null, "https://exemple.org/page", null),
        )
        assertEquals(
            ShareFlow.Request.Text("Compte rendu.txt", "texte"),
            ShareFlow.classify(ShareFlow.ACTION_SEND, null, "texte", "Compte rendu"),
        )
        assertEquals(ShareFlow.Request.Refused(ShareFlow.REFUSED_EMPTY), ShareFlow.classify(ShareFlow.ACTION_SEND, null, "  ", null))
        assertEquals(ShareFlow.Request.Refused(ShareFlow.REFUSED_EMPTY), ShareFlow.classify(ShareFlow.ACTION_SEND, null, null, null))
        assertEquals(ShareFlow.Request.Refused(ShareFlow.REFUSED_ACTION), ShareFlow.classify("android.intent.action.SEND_MULTIPLE", "content", null, null))
        assertEquals(
            ShareFlow.Request.Refused(ShareFlow.REFUSED_TEXT_TOO_LONG),
            ShareFlow.classify(ShareFlow.ACTION_SEND, null, "x".repeat(ShareFlow.MAX_TEXT_CHARS + 1), null),
        )
    }

    @Test
    fun sharedTextFileName() {
        assertEquals("partage.txt", ShareFlow.textFileName(null))
        assertEquals("partage.txt", ShareFlow.textFileName("   "))
        assertEquals("notes.txt", ShareFlow.textFileName("notes.txt"))
        // Assaini comme un nom de fichier choisi (nom de base, caractères réservés remplacés).
        assertEquals("b_c.txt", ShareFlow.textFileName("a/b:c"))
        assertEquals("Titre sur deux lignes.txt", ShareFlow.textFileName("Titre sur\ndeux lignes"))
        assertTrue(ShareFlow.textFileName("x".repeat(500)).length <= 154)
    }

    @Test
    fun fileUriOnlyUnderSharedStorage() {
        val shared = "/storage/emulated/0"
        assertTrue(ShareFlow.fileAllowed("/storage/emulated/0/Download/a.pdf", shared, canRead = true))
        assertFalse(ShareFlow.fileAllowed("/storage/emulated/0/Download/a.pdf", shared, canRead = false))
        // Fichiers privés de l'application, /proc, descripteurs : refusés.
        assertFalse(ShareFlow.fileAllowed("/data/user/0/com.vorqalux.app/files/receiver-ff1/x", shared, canRead = true))
        assertFalse(ShareFlow.fileAllowed("/proc/self/maps", shared, canRead = true))
        assertFalse(ShareFlow.fileAllowed("/storage/emulated/0/Android/data/com.vorqalux.app/files/x", shared, canRead = true))
        assertFalse(ShareFlow.fileAllowed("/storage/emulated/0/Android/obb/x", shared, canRead = true))
        assertFalse(ShareFlow.fileAllowed("/storage/emulated/0", shared, canRead = true))
        // Préfixe de nom sans être dessous : refusé.
        assertFalse(ShareFlow.fileAllowed("/storage/emulated/01/x", shared, canRead = true))
        assertFalse(ShareFlow.fileAllowed("/storage/emulated/0/Download/a.pdf", null, canRead = true))
    }

    @Test
    fun shareDuringWorkAsksFirst() {
        for (p in listOf(SendPhase.IDLE, SendPhase.DONE, SendPhase.FAILED)) assertEquals(ShareFlow.WhileBusy.START, ShareFlow.whileBusy(p))
        for (p in listOf(SendPhase.COPYING, SendPhase.PREPARING, SendPhase.READY, SendPhase.WARNING, SendPhase.CALIBRATING, SendPhase.EMITTING)) {
            assertEquals(ShareFlow.WhileBusy.ASK, ShareFlow.whileBusy(p))
        }
        assertEquals("Une émission est en cours. Arrêter et envoyer ce fichier ?", PlainText.SHARE_BUSY)
    }

    @Test
    fun shareRefusalsSaidInPlainWords() {
        assertEquals(SendTrouble.SHARE_EMPTY, SendTroubles.classify(null, SendViewModel.SHARE_PREFIX + ShareFlow.REFUSED_EMPTY))
        assertEquals(SendTrouble.SHARE_REFUSED, SendTroubles.classify(null, SendViewModel.SHARE_PREFIX + ShareFlow.REFUSED_SCHEME + " : https"))
        assertEquals(SendTrouble.SHARE_TEXT_TOO_LONG, SendTroubles.classify(null, SendViewModel.SHARE_PREFIX + ShareFlow.REFUSED_TEXT_TOO_LONG))
        assertEquals(PlainText.SHARE_NOTHING, SendTrouble.SHARE_EMPTY.advice())
        // Partage trop gros pour la place libre : même conseil que pour un fichier choisi.
        assertEquals(SendTrouble.SPACE, SendTroubles.classify(null, "copie du fichier : espace insuffisant : 10 octets à copier, 5 libres"))
        assertEquals(SendTrouble.NONE, SendTroubles.classify(StopCause.STOP_BUTTON, null))
    }

    /** Motif rendu par [ShareFlow.forward] pour le partage [request] (null : lancement accepté). */
    private fun forwardRefusal(request: ShareFlow.Request = ShareFlow.Request.Stream, launch: () -> Unit): String? {
        var reason: String? = null
        ShareFlow.forward(request, launch) { reason = it }
        return reason
    }

    @Test
    fun aSharedUriWithoutReadPermissionIsRefusedInsteadOfCrashing() {
        // Refus réel du système au lancement de l'écran Envoyer : droit de lecture non détenu.
        val denied = SecurityException("UID <uid> does not have permission to content://media/external/file/<id> [user 0]")
        val reason = forwardRefusal { throw denied }!!
        assertTrue(reason, reason.startsWith(ShareFlow.REFUSED_UNREADABLE) && reason.contains("SecurityException"))
        val trouble = SendTroubles.classify(null, SendViewModel.SHARE_PREFIX + reason)
        assertEquals(SendTrouble.SHARE_REFUSED, trouble)
        assertEquals(PlainText.SHARE_REFUSED, trouble.advice())
        // Autre échec du lancement (intention trop grosse) : refus aussi ; message borné, absent accepté.
        assertTrue(forwardRefusal { throw RuntimeException("x".repeat(100_000)) }!!.length < 400)
        assertEquals(ShareFlow.REFUSED_UNREADABLE + " (SecurityException)", forwardRefusal { throw SecurityException() })
        // Texte seul : aucun fichier en cause, le conseil est celui d'un texte trop long.
        val text = forwardRefusal(ShareFlow.Request.Text("partage.txt", "texte")) { throw RuntimeException("Failure from system") }!!
        assertEquals(SendTrouble.SHARE_TEXT_TOO_LONG, SendTroubles.classify(null, SendViewModel.SHARE_PREFIX + text))
        // Lancement accepté : aucun refus.
        assertNull(forwardRefusal { })
    }

    @Test
    fun aFailureOfTheRefusalScreenIsNotHidden() {
        val second = IllegalStateException("second lancement")
        val seen = runCatching { ShareFlow.forward(ShareFlow.Request.Stream, { throw SecurityException("a") }, { throw second }) }.exceptionOrNull()
        assertEquals(second, seen)
    }

    @Test
    fun aSharedFileThatCannotBeReadAnyMoreIsRefusedLikeTheOthers() {
        fun sourceFailure(e: Exception): Exception =
            runCatching { ShareFlow.readingSource<Unit> { throw e } }.exceptionOrNull() as Exception
        // Droit retiré entre le partage et la lecture, autre utilisateur, fichier disparu, flux coupé, fournisseur fautif.
        val unreadable = listOf(
            SecurityException("Permission Denial: reading provider"),
            java.io.FileNotFoundException("open failed: ENOENT"),
            java.io.IOException("read failed: EIO"),
            IllegalArgumentException("fichier illisible"),
            NullPointerException(),
        )
        for (e in unreadable) {
            val m = ShareFlow.copyFailure(shared = true, sourceFailure(e))
            assertEquals(m, SendTrouble.SHARE_REFUSED, SendTroubles.classify(null, m))
            // Fichier du sélecteur : conseil et détail d'avant, inchangés.
            val picked = ShareFlow.copyFailure(shared = false, sourceFailure(e))
            assertEquals("copie du fichier : ${e.message ?: e.javaClass.simpleName}", picked)
            assertEquals(SendTrouble.FILE, SendTroubles.classify(null, picked))
        }
        // Le détail cite un nom de fichier qui ressemble à un motif : le conseil n'en dépend pas.
        for (name in listOf(ShareFlow.REFUSED_TEXT_TOO_LONG, ShareFlow.REFUSED_EMPTY)) {
            val named = sourceFailure(java.io.FileNotFoundException("/x/$name.txt: open failed: ENOENT"))
            assertEquals(SendTrouble.SHARE_REFUSED, SendTroubles.classify(null, ShareFlow.copyFailure(shared = true, named)))
        }
        // Un partage lisible mais trop gros garde le conseil sur la place ; un échec d'écriture n'accuse pas le partage.
        val space = IllegalArgumentException("espace insuffisant : 10 octets à copier, 5 libres")
        assertEquals(SendTrouble.SPACE, SendTroubles.classify(null, ShareFlow.copyFailure(shared = true, space)))
        val write = java.io.IOException("write failed: ENOSPC")
        assertEquals(SendTrouble.FILE, SendTroubles.classify(null, ShareFlow.copyFailure(shared = true, write)))
    }

    /**
     * Branchement des règles dans les activités, que la JVM n'exécute pas : lu dans les sources. Tombe si
     * le lancement n'est plus gardé (défaut du 2026-12-23), ou si le refus relance l'intention refusée.
     */
    @Test
    fun theActivitiesUseTheseRules() {
        val dir = File("src/main/java/com/vorqalux/receiver/tx")
        val share = File(dir, "ShareActivity.kt").readText()
        assertEquals(1, Regex("""startActivity\(fwd\)""").findAll(share).count())
        assertTrue(share.contains("launch = { startActivity(fwd) }"))
        assertTrue(share.contains("startActivity(sendIntent().putExtra(SendActivity.EXTRA_SHARE_REFUSAL, reason))"))
        assertTrue(File(dir, "SendActivity.kt").readText().contains("vm.chooseFile(uri, shared = true)"))
        // Nom et taille, ouverture, lecture.
        assertEquals(3, Regex("""ShareFlow\.readingSource""").findAll(File(dir, "SendViewModel.kt").readText()).count())
    }

    @Test
    fun readingTheSourceKeepsItsResultAndLetsCancellationThrough() {
        assertEquals(42, ShareFlow.readingSource { 42 })
        val cancel = java.util.concurrent.CancellationException("annulé")
        assertEquals(cancel, runCatching { ShareFlow.readingSource<Unit> { throw cancel } }.exceptionOrNull())
    }

    @Test
    fun sharedWordsAdded() {
        assertEquals(
            listOf("restantes", "Signal perdu", "Rapprochez-vous de l'écran", "Durée estimée", "L'écran va scintiller", "J'ai compris"),
            listOf(PlainText.REMAINING, PlainText.SIGNAL_LOST, PlainText.GET_CLOSER, PlainText.ESTIMATED_DURATION, PlainText.FLICKER_SOON, PlainText.I_UNDERSTAND),
        )
    }
}
