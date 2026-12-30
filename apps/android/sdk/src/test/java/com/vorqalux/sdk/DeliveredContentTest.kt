package com.vorqalux.sdk

import com.vorqalux.sdk.internal.RxNative
import java.io.DataInputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test

/**
 * Sens d'un contenu reçu (ADR 0019) rendu par le SDK Kotlin sur la vraie bibliothèque native de la
 * machine hôte. [theCasesOfTheRuleGiveTheAnswersOfTheCore] rejoue tous les cas du moteur
 * (`crates/rx/tests/contenu_livre/`), écrits avec leurs réponses dans `contenu_livre.bin` par
 * l'exemple `corpus_n3` (dossier `VQ_SDK_CORPUS_DIR`) ; `crates/capi/rx/tests/contenu_livre_c.rs`
 * compare la fonction C aux mêmes réponses.
 */
class DeliveredContentTest {
    @Before
    fun needsNativeLibraries() {
        val dir = System.getProperty(Vorqalux.NATIVE_DIR_PROPERTY)
        assumeTrue("bibliothèques natives absentes (VQ_SDK_NATIVE_DIR)", !dir.isNullOrEmpty())
    }

    /** Forme lisible et comparable : sens, puis texte et rendu, ou adresse et hôte. */
    private fun plain(c: DeliveredContent): List<String> = when (c) {
        DeliveredContent.File -> listOf("file", "", "")
        is DeliveredContent.Text -> listOf("text", c.text, c.display)
        is DeliveredContent.Link -> listOf("link", c.url, c.host)
        else -> error("genre nouveau : $c")
    }

    private fun classify(name: String, text: String) = plain(DeliveredContent.classify(name, text.toByteArray()))

    private val file = listOf("file", "", "")

    @Test
    fun theCasesOfTheRuleGiveTheAnswersOfTheCore() {
        val dir = System.getProperty("vorqalux.sdk.corpus.dir")
        assumeTrue("cas du contenu livré absents (VQ_SDK_CORPUS_DIR)", !dir.isNullOrEmpty())
        Vorqalux.receiverInfoJson() // charge la bibliothèque
        val kinds = HashMap<String, Int>()
        val bad = mutableListOf<String>()
        DataInputStream(File(dir, "contenu_livre.bin").inputStream().buffered()).use { input ->
            fun bytes() = ByteArray(input.readInt()).also(input::readFully)
            fun string() = String(bytes(), Charsets.UTF_8)
            assertEquals("VQCLASS1", String(ByteArray(8).also(input::readFully), Charsets.US_ASCII))
            repeat(input.readInt()) {
                val id = string()
                val name = string()
                val content = bytes()
                val json = string()
                val want = listOf(string(), string(), string())
                val native = RxNative.nativeClassifyDelivered(name, content)
                if (native != json) bad += "$id : réponse native $native ; moteur $json"
                val got = plain(DeliveredContent.classify(name, content))
                if (got != want) bad += "$id : SDK $got ; attendu $want"
                kinds.merge(want[0], 1, Int::plus)
            }
            assertEquals("fin du fichier des cas", -1, input.read())
        }
        println("contenu livré : ${kinds.values.sum()} cas $kinds, ${bad.size} écart(s)")
        assertTrue(bad.joinToString("\n"), bad.isEmpty())
        assertTrue("cas trop peu nombreux : $kinds", kinds.values.sum() >= 530 && kinds.keys == setOf("file", "text", "link"))
    }

    @Test
    fun filesTextsAndLinks() {
        assertEquals(file, classify("photo.jpg", "https://example.com/"))
        assertEquals(file, classify("sans-extension", "bonjour"))
        assertEquals(listOf("text", "Bonjour 👋\n", "Bonjour 👋\n"), classify("note.txt", "Bonjour 👋\n"))
        assertEquals(listOf("text", "", ""), classify("VIDE.TXT", ""))
        assertEquals(
            listOf("link", "https://Example.COM/A?b=1#c", "example.com"),
            classify("partage.txt", " \r\n\tHTTPS://Example.COM/A?b=1#c\n"),
        )
        // Schémas interdits, partie utilisateur, IPv4 déguisée : des textes, jamais des liens.
        for (refused in listOf(
            "javascript:alert(1)", "file:///etc/passwd", "intent://x#Intent;end", "ftp://example.com/",
            "https://banque.example@autre.example/", "http://3232235777/", "voir https://example.com/",
        )) {
            assertEquals(listOf("text", refused, refused), classify("partage.txt", refused))
        }
    }

    @Test
    fun hostileBytesAreHandled() {
        // Octets qui ne sont pas de l'UTF-8.
        assertEquals(file, plain(DeliveredContent.classify("a.txt", byteArrayOf(0x61, 0xFF.toByte(), 0xC3.toByte()))))
        // Borne de 64 Kio : dernière taille admise, puis un octet de plus, puis beaucoup plus.
        val most = "a".repeat(DeliveredContent.HEAD_BYTES - 1)
        assertEquals(listOf("text", most, most), classify("a.txt", most))
        assertEquals(file, classify("a.txt", most + "a"))
        assertEquals(file, classify("a.txt", "a".repeat(3_000_000)))
        // Pire réponse JSON : chaque octet nul y devient six caractères.
        val nul = "\u0000".repeat(DeliveredContent.HEAD_BYTES - 1)
        assertEquals(listOf("text", nul, "\uFFFD".repeat(nul.length)), classify("a.txt", nul))
        // Marque d'ordre des octets retirée ; sens d'écriture rendu visible, texte gardé tel quel.
        assertEquals(listOf("text", "\u202Eexe.gpj \"\\", "\uFFFDexe.gpj \"\\"), classify("a.txt", "\uFEFF\u202Eexe.gpj \"\\"))
        // Nom illisible en UTF-8 (demi-paire isolée) : ni plantage ni exception.
        assertEquals("text", classify("a\uD800.txt", "x")[0])
    }

    @Test
    fun aLinkIsRecheckedBeforeBeingOpened() {
        val link = DeliveredContent.recheckLink("https://Example.com/a")
        assertNotNull(link)
        assertEquals("https://Example.com/a", link!!.url)
        assertEquals("example.com", link.host)
        // Pas un lien, ou une adresse que la règle rend autrement que montrée : rien à ouvrir.
        for (url in listOf("javascript:alert(1)", "bonjour", "", " https://example.com/", "HTTPS://example.com/", "https://example.com/\uD800")) {
            assertNull(url, DeliveredContent.recheckLink(url))
        }
    }

    /** Réponse d'une bibliothèque plus récente, ou abîmée : jamais un texte ni un lien à moitié lu. */
    @Test
    fun anUnexpectedAnswerIsAnOrdinaryFile() {
        fun parse(json: String) = plain(DeliveredContent.parse(json))
        val head = """{"schema":"vorqalux-delivered-1","kind":"""
        val link = listOf("link", "http://a.example/", "a.example")
        assertEquals(link, parse("""$head"link","url":"http:\/\/a.example/","host":"a.ex\u0061mple"}"""))
        assertEquals(link, parse(""" $head"link", "n":-1.5e3,"o":{"url":"x","l":[1,[],{},"]",null]},"url":"http://a.example/","host":"a.example","b":true} """))
        for (bad in listOf(
            "", "{", "null", "[]", "{}", """$head"lot"}""", """$head"text","text":"a"}""", """$head"link","url":"http://a.example/"}""",
            """$head"link","url":"","host":"a"}""", """$head"link","url":1,"host":"a"}""", """$head"text","text":"a","display":"a"""",
            """$head"text","text":"a","display":"a"} x""", """$head"text","text":"\u00g0","display":"a"}""", """$head"text","text":"\x","display":"a"}""",
            """$head"text","text":"a","display":"a",}""", """$head"text","text":"a","display":"a","n":01}""",
            """{"schema":"autre","kind":"text","text":"a","display":"a"}""",
            """$head"text","text":"a","display":"a","n":${"[".repeat(100_000)}""",
        )) {
            assertEquals(bad.take(120), file, parse(bad))
        }
    }

    @Test
    fun nothingIsClassifiedWithoutAPublishedFile() {
        val store = Files.createTempDirectory("vq-sdk-contenu-").toFile()
        val rx = VorqaluxReceiver.open(store, VorqaluxReceiver.Config(1L shl 20))
        try {
            rx.deliveredContent()
            fail("contenu rendu avant la fin")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_INVALID_STATE, e.code)
        }
        assertFalse(rx.complete().passed)
        assertNull(rx.deliveredContent())
        rx.close()
        store.deleteRecursively()
    }

    /** Cas `petit` du corpus commun (10 240 octets) : fichier ordinaire ; puis fichier publié disparu. */
    @Test
    fun aPublishedFileThatDisappearedIsAnError() {
        val dir = System.getProperty("vorqalux.sdk.corpus.dir")
        assumeTrue("corpus commun absent (VQ_SDK_CORPUS_DIR)", !dir.isNullOrEmpty())
        val store = Files.createTempDirectory("vq-sdk-contenu-").toFile()
        val rx = VorqaluxReceiver.open(store, VorqaluxReceiver.Config(1L shl 30).apply { advancedJson = """{"input_queue": 64, "degrade": false}""" })
        val frames = ByteBuffer.wrap(File(dir, "petit.vqframes").readBytes()).order(ByteOrder.LITTLE_ENDIAN)
        val (w, h) = frames.getInt(8) to frames.getInt(12)
        val plane = ByteBuffer.allocateDirect(w * h)
        var offer: VorqaluxReceiver.Offer? = null
        for (i in 0 until (frames.capacity() - 16) / (w * h)) {
            plane.clear()
            plane.put(frames.array(), 16 + i * w * h, w * h).flip()
            assertEquals(VorqaluxReceiver.SubmitOutcome.ACCEPTED, rx.submitFrame(plane, w, h, w, i * 8_333_333L, i.toLong()))
            var waits = 0
            while (waits++ < 30_000 && rx.progress().let { it.framesProcessed < it.framesAccepted }) Thread.sleep(2)
            if (offer == null) offer = rx.pendingOffer()?.also { rx.confirm(it.sessionId) }
        }
        assertTrue(rx.complete().passed)
        assertEquals(file, plain(rx.deliveredContent()!!))
        assertTrue(rx.finalFile()!!.delete())
        try {
            rx.deliveredContent()
            fail("contenu rendu sans fichier")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_IO, e.code)
        }
        rx.close()
        store.deleteRecursively()
    }
}
