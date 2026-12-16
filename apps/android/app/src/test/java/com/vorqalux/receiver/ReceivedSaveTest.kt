package com.vorqalux.receiver

import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.ui.ReceivedSave
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Enregistrement du fichier reçu : parcours selon la version d'Android, nom, type, messages. */
class ReceivedSaveTest {
    @Test
    fun routeDependsOnAndroidVersion() {
        // Android 8 et 9 (API 26 à 28) : « Enregistrer » d'avant ; Android 10 et plus : Téléchargements.
        for (sdk in 26..28) assertEquals(ReceivedSave.Route.PICKER, ReceivedSave.route(sdk))
        for (sdk in listOf(29, 30, 33, 34, 35, 36)) assertEquals(ReceivedSave.Route.DOWNLOADS, ReceivedSave.route(sdk))
    }

    @Test
    fun autoSaveOnlyForAVerifiedFileOfTheSimplePath() {
        assertTrue(ReceivedSave.autoSave(34, simple = true, passed = true, started = false))
        // Fichier non vérifié, écran technique, copie déjà lancée, Android 9 : rien.
        assertFalse(ReceivedSave.autoSave(34, simple = true, passed = false, started = false))
        assertFalse(ReceivedSave.autoSave(34, simple = false, passed = true, started = false))
        assertFalse(ReceivedSave.autoSave(34, simple = true, passed = true, started = true))
        assertFalse(ReceivedSave.autoSave(28, simple = true, passed = true, started = false))
    }

    @Test
    fun displayNameIsTheSanitizedName() {
        assertEquals("rapport 2026.pdf", ReceivedSave.displayName("rapport 2026.pdf"))
        assertEquals("photo.jpg", ReceivedSave.displayName("  photo.jpg "))
        assertEquals(ReceivedSave.FALLBACK_NAME, ReceivedSave.displayName("   "))
        assertTrue(ReceivedSave.renamed("photo.jpg", "photo (1).jpg"))
        assertFalse(ReceivedSave.renamed("photo.jpg", "photo.jpg"))
    }

    @Test
    fun extensionRules() {
        assertEquals("pdf", ReceivedSave.extension("rapport.PDF"))
        assertEquals("gz", ReceivedSave.extension("archive.tar.gz"))
        assertEquals("mp4", ReceivedSave.extension("vidéo de l'été.mp4"))
        assertNull(ReceivedSave.extension("sans_extension"))
        assertNull(ReceivedSave.extension(".bashrc"))
        assertNull(ReceivedSave.extension("fin."))
        assertNull(ReceivedSave.extension("nom.avec espace"))
        assertNull(ReceivedSave.extension("nom.été"))
        assertNull(ReceivedSave.extension("nom.abcdefghijk"))
    }

    @Test
    fun mimeTypeFromExtensionWithDefault() {
        val table = mapOf("pdf" to "application/pdf", "jpg" to "image/jpeg", "bad" to "pas un type", "up" to " Text/Plain ")
        val lookup = { ext: String -> table[ext] }
        assertEquals("application/pdf", ReceivedSave.mimeType("rapport.PDF", lookup))
        assertEquals("image/jpeg", ReceivedSave.mimeType("photo.jpg", lookup))
        assertEquals("text/plain", ReceivedSave.mimeType("notes.up", lookup))
        assertEquals(ReceivedSave.DEFAULT_MIME, ReceivedSave.mimeType("inconnu.xyz", lookup))
        assertEquals(ReceivedSave.DEFAULT_MIME, ReceivedSave.mimeType("sans_extension", lookup))
        assertEquals(ReceivedSave.DEFAULT_MIME, ReceivedSave.mimeType("faux.bad", lookup))
        assertEquals("application/octet-stream", ReceivedSave.DEFAULT_MIME)
    }

    @Test
    fun failureCauseAndMessages() {
        assertEquals(ReceivedSave.Failure.NO_SPACE, ReceivedSave.failureOf("write failed: ENOSPC (No space left on device)"))
        assertEquals(ReceivedSave.Failure.NO_SPACE, ReceivedSave.failureOf("No space left on device"))
        assertEquals(ReceivedSave.Failure.OTHER, ReceivedSave.failureOf("entrée refusée par le système (Downloads)"))
        assertEquals(ReceivedSave.Failure.OTHER, ReceivedSave.failureOf(null))
        assertEquals(PlainText.RX_DOWNLOADS_NO_SPACE, ReceivedSave.failureText(ReceivedSave.Failure.NO_SPACE))
        assertEquals(PlainText.RX_DOWNLOADS_FAILED, ReceivedSave.failureText(ReceivedSave.Failure.OTHER))
        assertEquals(PlainText.RX_DOWNLOADS_FAILED, ReceivedSave.failureText(ReceivedSave.Failure.MISMATCH))
        // Tout échec dit que le fichier reste gardé et propose de choisir un emplacement (repli « Enregistrer »).
        for (f in ReceivedSave.Failure.entries) {
            val t = ReceivedSave.failureText(f)
            assertTrue(t, t.contains("reste gardé") && t.contains("choisissez où l'enregistrer"))
        }
    }

    @Test
    fun screenWordsArePlain() {
        assertEquals("Ouvrir avec", PlainText.OPEN_WITH)
        assertEquals("Enregistré dans Téléchargements", PlainText.RX_SAVED_DOWNLOADS)
        assertTrue(PlainText.rxRenamed("photo (1).jpg").contains("« photo (1).jpg »"))
        val words = listOf("mediastore", "uri", "mime", "pending", "downloads", "sha")
        val texts = listOf(
            PlainText.OPEN_WITH, PlainText.RX_RECEIVED_OK, PlainText.RX_SAVING_DOWNLOADS, PlainText.RX_SAVED_DOWNLOADS,
            PlainText.rxRenamed("photo (1).jpg"), PlainText.RX_DOWNLOADS_NO_SPACE, PlainText.RX_DOWNLOADS_FAILED, PlainText.RX_OPEN_NONE,
        )
        for (t in texts) {
            assertTrue("« $t » absent de PlainText.all()", t in PlainText.all())
            val tokens = t.lowercase().split(Regex("[^\\p{L}\\p{N}]+"))
            assertTrue("jargon dans « $t »", tokens.none { it in words })
            assertFalse(t.contains('\u2014'))
        }
    }

    @Test
    fun percentNeverReaches100BeforeTheEnd() {
        assertEquals(0, ReceivedSave.percent("copie", 0, 1000))
        assertEquals(25, ReceivedSave.percent("copie", 500, 1000))
        assertEquals(50, ReceivedSave.percent("copie", 1000, 1000))
        assertEquals(75, ReceivedSave.percent("relecture", 500, 1000))
        assertEquals(99, ReceivedSave.percent("relecture", 1000, 1000))
        assertEquals(0, ReceivedSave.percent("copie", 10, 0))
    }

    @Test
    fun privateCopyDroppedOnlyAfterAVerifiedCopy() {
        assertTrue(ReceivedSave.dropPrivateCopy(simple = true, verified = true))
        assertFalse(ReceivedSave.dropPrivateCopy(simple = true, verified = false))
        // Écran technique : sessions gardées (liste des sessions, essais).
        assertFalse(ReceivedSave.dropPrivateCopy(simple = false, verified = true))
    }

    @Test
    fun deferredDeletionNeverTouchesAnUnfinishedSession() {
        assertTrue(ReceivedSave.purgeAllowed(exists = true, finalized = true))
        assertTrue(ReceivedSave.purgeAllowed(exists = false, finalized = false))
        // Même fichier reçu de nouveau puis interrompu : la session incomplète reste pour la reprise.
        assertFalse(ReceivedSave.purgeAllowed(exists = true, finalized = false))
    }
}
