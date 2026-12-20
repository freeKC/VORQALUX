package com.vorqalux.receiver

import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.ui.Delivered
import com.vorqalux.receiver.ui.DeliveredAction
import com.vorqalux.receiver.ui.DeliveredContent
import com.vorqalux.receiver.ui.DeliveredGestures
import com.vorqalux.receiver.ui.DeliveredTap
import com.vorqalux.receiver.ui.DoneContent
import com.vorqalux.receiver.ui.FastUiState
import com.vorqalux.receiver.ui.SimpleRxStage
import com.vorqalux.receiver.ui.TapResult
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.File
import java.io.InputStream

/**
 * Texte ou lien reçu (ADR 0019) : lecture des VRAIES réponses du cœur
 * (delivered-fixtures/classify.json, écrit et vérifié par crates/ffi/tests/delivered.rs, mêmes
 * octets que `nativeClassifyDelivered`), contenu de l'écran de fin, nouvelle validation au geste
 * « Ouvrir le lien » et refus d'ouvrir autre chose que l'adresse rendue par le cœur ; parcours
 * fichier inchangé.
 */
class DeliveredContentTest {
    private data class Case(val label: String, val name: String, val size: Long, val json: String)

    private val cases: List<Case> by lazy {
        val text = requireNotNull(javaClass.classLoader?.getResource("delivered-fixtures/classify.json")) { "classify.json" }
            .readText(Charsets.UTF_8)
        Json.parseToJsonElement(text).jsonObject["cases"]!!.jsonArray.map {
            val o = it.jsonObject
            Case(
                o["label"]!!.jsonPrimitive.content, o["name"]!!.jsonPrimitive.content,
                o["size"]!!.jsonPrimitive.long, o["json"]!!.jsonPrimitive.content,
            )
        }
    }

    private fun case(label: String): Case = cases.single { it.label == label }

    private fun parsed(label: String): Delivered = DeliveredContent.parse(case(label).json)

    /** Cœur de substitution : rend toujours [answer] et note les appels. */
    private class FakeCore(var answer: String) {
        val calls = mutableListOf<Pair<String, ByteArray>>()
        fun invoke(name: String, bytes: ByteArray): String {
            calls += name to bytes
            return answer
        }
    }

    // ------------------------------------------------------------------ réponses réelles du cœur

    @Test
    fun realCoreAnswersAreReadAsFileTextOrLink() {
        assertEquals(10, cases.size)
        for (c in cases) {
            val d = DeliveredContent.parse(c.json)
            val expected = when {
                c.label.startsWith("texte") -> Delivered.Text::class
                c.label.startsWith("lien") -> Delivered.Link::class
                else -> Delivered.File::class
            }
            assertEquals("${c.label} : ${c.json}", expected, d::class)
        }
    }

    @Test
    fun textKeepsTheReceivedTextAndShowsOnlyTheCoreRendering() {
        val t = parsed("texte") as Delivered.Text
        assertEquals("Bonjour,\nà demain.\n", t.text)
        assertEquals(t.text, t.display)
        val hidden = parsed("texte_caracteres_caches") as Delivered.Text
        // Reçu : marque de sens d'écriture, retour chariot seul, caractère d'étiquette.
        assertTrue(hidden.text.contains('\u202E'))
        assertTrue(hidden.text.contains("\uDB40\uDC41"))
        // Montré : rendu du cœur, ces caractères remplacés, émoji composé et fin CRLF gardés.
        assertEquals("a\uFFFDb\r\nc\uFFFDd\uD83D\uDC68\u200D\uD83D\uDCBB\t\uFFFD", hidden.display)
        assertFalse(hidden.display.contains('\u202E'))
        val empty = parsed("texte_vide") as Delivered.Text
        assertEquals("", empty.text)
        assertEquals("", empty.display)
        // Adresse au milieu d'une phrase, schéma hors liste : textes, jamais des liens.
        assertTrue(parsed("texte_adresse_dans_une_phrase") is Delivered.Text)
        assertTrue(parsed("texte_schema_refuse") is Delivered.Text)
    }

    @Test
    fun linkCarriesTheCoreAddressAndHost() {
        val l = parsed("lien") as Delivered.Link
        // Blancs et marque d'ordre des octets retirés, schéma en minuscules : adresse du cœur.
        assertEquals("https://example.com/page?q=1#haut", l.url)
        assertEquals("example.com", l.host)
        val v6 = parsed("lien_ipv6_port") as Delivered.Link
        assertEquals("http://[2001:db8::1]:8080/chemin", v6.url)
        assertEquals("[2001:db8::1]", v6.host)
    }

    @Test
    fun largeOrInvalidTextFilesStayFiles() {
        assertEquals(64L * 1024 + 1, case("trop_long").size)
        assertEquals(Delivered.File, parsed("trop_long"))
        assertEquals(Delivered.File, parsed("octets_invalides"))
        assertEquals(Delivered.File, parsed("fichier"))
        assertEquals("photo.jpg", case("fichier").name)
    }

    // ------------------------------------------------------------------ lecture prudente

    @Test
    fun anythingIncompleteOrUnknownIsAFile() {
        val s = "\"schema\":\"vorqalux-delivered-1\""
        for (bad in listOf(
            "", "pas du JSON", "[]", "null", "{}",
            "{\"schema\":\"vorqalux-delivered-2\",\"kind\":\"link\",\"url\":\"https://example.com/\",\"host\":\"example.com\"}",
            "{$s,\"kind\":\"archive\"}",
            "{$s,\"kind\":\"file\"}",
            "{$s,\"kind\":\"text\",\"text\":\"a\"}",
            "{$s,\"kind\":\"text\",\"display\":\"a\"}",
            "{$s,\"kind\":\"text\",\"text\":1,\"display\":\"a\"}",
            "{$s,\"kind\":\"link\",\"url\":\"\",\"host\":\"example.com\"}",
            "{$s,\"kind\":\"link\",\"url\":\"https://example.com/\"}",
            "{$s,\"kind\":\"link\",\"url\":\"https://example.com/\",\"host\":\"\"}",
            "{$s,\"kind\":2}",
            "{\"kind\":\"link\",\"url\":\"https://example.com/\",\"host\":\"example.com\"}",
        )) {
            assertEquals(bad, Delivered.File, DeliveredContent.parse(bad))
        }
        // Champs en plus tolérés.
        assertEquals(
            Delivered.Link("https://example.com/", "example.com"),
            DeliveredContent.parse("{$s,\"kind\":\"link\",\"url\":\"https://example.com/\",\"host\":\"example.com\",\"autre\":[1]}"),
        )
    }

    @Test
    fun coreErrorsGiveAFile() {
        assertEquals(Delivered.File, DeliveredContent.classify("a.txt", ByteArray(1)) { _, _ -> throw UnsatisfiedLinkError("absente") })
        assertEquals(Delivered.File, DeliveredContent.classify("a.txt", ByteArray(1)) { _, _ -> throw IllegalArgumentException("[INVALID_ARGUMENT]") })
        assertEquals(Delivered.File, DeliveredContent.classify("a.txt", ByteArray(1)) { _, _ -> "illisible" })
    }

    @Test
    fun readHeadReadsAtMostOneByteMoreThanTheDisplayBound() {
        assertEquals(64 * 1024 + 1, DeliveredContent.READ_MAX)
        assertEquals(100, DeliveredContent.readHead(ByteArrayInputStream(ByteArray(100))).size)
        assertEquals(0, DeliveredContent.readHead(ByteArrayInputStream(ByteArray(0))).size)
        assertEquals(DeliveredContent.READ_MAX, DeliveredContent.readHead(ByteArrayInputStream(ByteArray(200_000))).size)
        // Flux qui ne rend qu'un octet à la fois : lu jusqu'au bout quand même.
        val slow = object : InputStream() {
            var left = 300
            override fun read(): Int = if (left-- > 0) 'a'.code else -1
            override fun read(b: ByteArray, off: Int, len: Int): Int {
                if (left <= 0) return -1
                b[off] = 'a'.code.toByte()
                left--
                return 1
            }
        }
        assertEquals(300, DeliveredContent.readHead(slow).size)
    }

    @Test
    fun classifyFileGivesTheSanitizedNameAndTheHeadToTheCore() {
        val f = File.createTempFile("vq-livre", ".bin")
        try {
            f.writeBytes(ByteArray(150_000) { 'a'.code.toByte() })
            val core = FakeCore(case("trop_long").json)
            assertEquals(Delivered.File, DeliveredContent.classifyFile("long.txt", f, core::invoke))
            assertEquals(1, core.calls.size)
            assertEquals("long.txt", core.calls[0].first)
            assertEquals(DeliveredContent.READ_MAX, core.calls[0].second.size)
            f.writeBytes("Bonjour,\nà demain.\n".toByteArray())
            val core2 = FakeCore(case("texte").json)
            assertTrue(DeliveredContent.classifyFile("partage.txt", f, core2::invoke) is Delivered.Text)
            assertEquals("Bonjour,\nà demain.\n", core2.calls[0].second.toString(Charsets.UTF_8))
        } finally {
            f.delete()
        }
        // Fichier illisible : fichier, sans appel au cœur.
        val core3 = FakeCore(case("texte").json)
        assertEquals(Delivered.File, DeliveredContent.classifyFile("x.txt", File("introuvable-vq-livre.txt"), core3::invoke))
        assertTrue(core3.calls.isEmpty())
    }

    // ------------------------------------------------------------------ « Ouvrir le lien »

    @Test
    fun openLinkRechecksWithTheCoreAndLaunchesOnlyItsAddress() {
        val shown = parsed("lien") as Delivered.Link
        val core = FakeCore(case("lien").json)
        val launched = mutableListOf<String>()
        assertEquals(shown.url, DeliveredContent.openLink(shown, core::invoke) { launched += it })
        assertEquals(listOf("https://example.com/page?q=1#haut"), launched)
        // Le cœur a été rappelé au geste, sur l'adresse montrée, comme un texte.
        assertEquals(1, core.calls.size)
        assertEquals(DeliveredContent.RECHECK_NAME, core.calls[0].first)
        assertEquals(shown.url, core.calls[0].second.toString(Charsets.UTF_8))
    }

    @Test
    fun openLinkRefusesAnythingButTheAddressTheCoreReturns() {
        val shown = Delivered.Link("https://example.com/page", "example.com")
        val launched = mutableListOf<String>()
        val s = "\"schema\":\"vorqalux-delivered-1\""
        for (answer in listOf(
            // Le cœur ne reconnaît plus un lien : texte, fichier, réponse illisible.
            case("texte_schema_refuse").json,
            case("fichier").json,
            "illisible",
            // Lien, mais pas l'adresse montrée : jamais ouvert.
            "{$s,\"kind\":\"link\",\"url\":\"https://autre.example/page\",\"host\":\"autre.example\"}",
            "{$s,\"kind\":\"link\",\"url\":\"https://example.com/page/\",\"host\":\"example.com\"}",
            // Même adresse, mais l'hôte rendu n'est pas l'hôte montré : jamais ouvert.
            "{$s,\"kind\":\"link\",\"url\":\"https://example.com/page\",\"host\":\"banque.example\"}",
        )) {
            assertNull(answer, DeliveredContent.openLink(shown, FakeCore(answer)::invoke) { launched += it })
        }
        assertNull(DeliveredContent.openLink(shown, { _, _ -> throw UnsatisfiedLinkError("absente") }) { launched += it })
        assertTrue("rien ne doit être lancé : $launched", launched.isEmpty())
        // Hôte montré qui n'est pas celui de l'adresse (réponse incohérente reçue avant) : refus.
        val lying = Delivered.Link("https://example.com/page", "banque.example")
        assertNull(DeliveredContent.openLink(lying, FakeCore(case("lien").json.replace("page?q=1#haut", "page"))::invoke) { launched += it })
        // Adresse montrée hors règle (jamais rendue par le cœur) : le vrai cœur répondrait texte.
        val forged = Delivered.Link("javascript:alert(1)", "example.com")
        assertNull(DeliveredContent.openLink(forged, FakeCore(case("texte_schema_refuse").json)::invoke) { launched += it })
        assertTrue(launched.isEmpty())
    }

    // ------------------------------------------------------------------ gestes : rien sans toucher

    /** Effets du système espions : chaque appel noté, réponse choisie. */
    private class SpyGestures(var answer: Boolean = true) : DeliveredGestures {
        val calls = mutableListOf<Pair<String, String>>()
        override fun copy(text: String): Boolean { calls += "copy" to text; return answer }
        override fun share(text: String): Boolean { calls += "share" to text; return answer }
        override fun open(url: String): Boolean { calls += "open" to url; return answer }
    }

    @Test
    fun eachGestureMakesExactlyOneCallAndNothingHappensBefore() {
        val text = parsed("texte_caracteres_caches") as Delivered.Text
        val link = parsed("lien") as Delivered.Link
        val spy = SpyGestures()
        // Préparer l'écran (boutons) n'appelle rien.
        assertEquals(listOf(DeliveredAction.COPY_TEXT, DeliveredAction.SHARE_TEXT), DeliveredTap.actions(text))
        assertEquals(listOf(DeliveredAction.OPEN_LINK, DeliveredAction.COPY_LINK), DeliveredTap.actions(link))
        assertEquals(emptyList<DeliveredAction>(), DeliveredTap.actions(Delivered.File))
        assertTrue(spy.calls.isEmpty())
        // Copier : un appel, le texte reçu tel quel (jamais le rendu).
        assertEquals(TapResult(copied = true), DeliveredTap.perform(DeliveredAction.COPY_TEXT, text, FakeCore("")::invoke, spy))
        assertEquals(listOf("copy" to text.text), spy.calls)
        assertTrue(text.text != text.display)
        // Partager : un appel de plus, le texte reçu tel quel.
        assertEquals(TapResult(), DeliveredTap.perform(DeliveredAction.SHARE_TEXT, text, FakeCore("")::invoke, spy))
        assertEquals(listOf("copy" to text.text, "share" to text.text), spy.calls)
        // Ouvrir : le cœur rappelé une fois, un seul appel d'ouverture, l'adresse du cœur.
        spy.calls.clear()
        val core = FakeCore(case("lien").json)
        assertEquals(TapResult(), DeliveredTap.perform(DeliveredAction.OPEN_LINK, link, core::invoke, spy))
        assertEquals(listOf("open" to "https://example.com/page?q=1#haut"), spy.calls)
        assertEquals(1, core.calls.size)
        // Copier l'adresse : l'adresse du cœur.
        assertEquals(TapResult(copied = true), DeliveredTap.perform(DeliveredAction.COPY_LINK, link, FakeCore("")::invoke, spy))
        assertEquals("copy" to link.url, spy.calls.last())
        assertEquals(2, spy.calls.size)
        // Bouton qui ne correspond pas au contenu : rien.
        spy.calls.clear()
        assertEquals(TapResult(), DeliveredTap.perform(DeliveredAction.OPEN_LINK, text, FakeCore(case("lien").json)::invoke, spy))
        assertEquals(TapResult(), DeliveredTap.perform(DeliveredAction.COPY_TEXT, link, FakeCore("")::invoke, spy))
        assertTrue(spy.calls.isEmpty())
        assertEquals("Copier l'adresse", DeliveredAction.COPY_LINK.label)
        assertEquals("Ouvrir le lien", DeliveredAction.OPEN_LINK.label)
    }

    @Test
    fun gestureFailuresGiveAPlainMessage() {
        val text = parsed("texte") as Delivered.Text
        val link = parsed("lien") as Delivered.Link
        val refusing = SpyGestures(answer = false)
        assertEquals(TapResult(problem = PlainText.RX_COPY_FAILED), DeliveredTap.perform(DeliveredAction.COPY_TEXT, text, FakeCore("")::invoke, refusing))
        assertEquals(TapResult(problem = PlainText.RX_SHARE_NONE), DeliveredTap.perform(DeliveredAction.SHARE_TEXT, text, FakeCore("")::invoke, refusing))
        assertEquals(TapResult(problem = PlainText.RX_LINK_OPEN_NONE), DeliveredTap.perform(DeliveredAction.OPEN_LINK, link, FakeCore(case("lien").json)::invoke, refusing))
        // Revalidation refusée : aucun appel d'ouverture.
        val spy = SpyGestures()
        assertEquals(TapResult(problem = PlainText.RX_LINK_REFUSED), DeliveredTap.perform(DeliveredAction.OPEN_LINK, link, FakeCore(case("texte_schema_refuse").json)::invoke, spy))
        assertTrue(spy.calls.isEmpty())
    }

    // ------------------------------------------------------------------ seulement après vérification

    @Test
    fun onlyAVerifiedFinalFileIsReadAndClassified() {
        val f = File.createTempFile("vq-livre", ".txt")
        try {
            f.writeBytes("https://example.com/page?q=1#haut".toByteArray())
            // SHA-256 relu différent du manifeste : ni lecture, ni appel au cœur, fichier.
            val core = FakeCore(case("lien").json)
            assertEquals(Delivered.File, DeliveredContent.forFinal(false, "lien.txt", f, core::invoke))
            assertEquals(Delivered.File, DeliveredContent.forFinal(true, null, f, core::invoke))
            assertEquals(Delivered.File, DeliveredContent.forFinal(true, "lien.txt", null, core::invoke))
            assertTrue(core.calls.isEmpty())
            // Vérifié : classé par le cœur.
            assertTrue(DeliveredContent.forFinal(true, "lien.txt", f, core::invoke) is Delivered.Link)
            assertEquals(1, core.calls.size)
        } finally {
            f.delete()
        }
    }

    // ------------------------------------------------------------------ écran de fin

    @Test
    fun doneContentShowsTextOrLinkOnlyForAVerifiedFile() {
        val text = parsed("texte")
        val link = parsed("lien")
        assertEquals(DoneContent.TEXT, DoneContent.of(SimpleRxStage.RECEIVED, true, true, text))
        assertEquals(DoneContent.LINK, DoneContent.of(SimpleRxStage.RECEIVED, true, true, link))
        assertEquals(DoneContent.FILE, DoneContent.of(SimpleRxStage.RECEIVED, true, true, Delivered.File))
        for (d in listOf(text, link, Delivered.File)) {
            assertEquals(DoneContent.NOT_VERIFIED, DoneContent.of(SimpleRxStage.NOT_VERIFIED, true, true, d))
            assertEquals(DoneContent.NOT_VERIFIED, DoneContent.of(SimpleRxStage.NOT_VERIFIED, true, false, d))
            assertEquals(DoneContent.NOT_VERIFIED, DoneContent.of(SimpleRxStage.RECEIVED, false, true, d))
            // Texte ou lien classé alors que le SHA-256 relu n'est pas bon : jamais montré.
            assertEquals(DoneContent.FILE, DoneContent.of(SimpleRxStage.RECEIVED, true, false, d))
        }
    }

    @Test
    fun blankTextIsShownAsAFile() {
        for (blank in listOf("", " ", "\n\r\n\t", "\u00A0\u2007\u202F\u3000", "\u2028\u2029", "\u200D", "\u200C\u00AD ", "\u001C\u000B\u000C")) {
            assertTrue(blank, DeliveredContent.isBlankText(blank))
            assertEquals(blank, DoneContent.FILE, DoneContent.of(SimpleRxStage.RECEIVED, true, true, Delivered.Text(blank, blank)))
        }
        for (shown in listOf("a", " a ", "\u200B", "\u202E", "\u0000", ".")) {
            assertFalse(shown, DeliveredContent.isBlankText(shown))
            assertEquals(shown, DoneContent.TEXT, DoneContent.of(SimpleRxStage.RECEIVED, true, true, Delivered.Text(shown, shown)))
        }
        // Le cas réel du cœur : fichier .txt vide.
        assertEquals(DoneContent.FILE, DoneContent.of(SimpleRxStage.RECEIVED, true, true, parsed("texte_vide")))
    }

    @Test
    fun longTextsShowOnlyTheirBeginning() {
        assertEquals(8_192, DeliveredContent.DISPLAY_MAX)
        assertEquals("abc" to false, DeliveredContent.shown("abc"))
        val long = "a".repeat(20_000)
        val (part, cut) = DeliveredContent.shown(long)
        assertTrue(cut)
        assertEquals(DeliveredContent.DISPLAY_MAX, part.length)
        // Jamais une demi-paire de substitution à la coupe.
        val emoji = "\uD83D\uDE00".repeat(6_000)
        val (p2, c2) = DeliveredContent.shown(emoji)
        assertTrue(c2)
        assertEquals(DeliveredContent.DISPLAY_MAX, p2.length)
        assertFalse(Character.isHighSurrogate(p2.last()))
        val (p3, _) = DeliveredContent.shown("x" + emoji)
        assertEquals(DeliveredContent.DISPLAY_MAX - 1, p3.length)
        assertFalse(Character.isHighSurrogate(p3.last()))
        assertEquals(PlainText.RX_TEXT_LONG, "Le texte est long : seul le début est affiché. « Copier » et « Partager » prennent le texte entier.")
    }

    @Test
    fun filePathIsUnchanged() {
        // Non-régression du parcours fichier : état neuf, fichier ordinaire, gros texte, réponse
        // absente du cœur : écran de fin habituel.
        assertEquals(Delivered.File, FastUiState().delivered)
        for (d in listOf(Delivered.File, parsed("fichier"), parsed("trop_long"), DeliveredContent.parse(""))) {
            assertEquals(DoneContent.FILE, DoneContent.of(SimpleRxStage.RECEIVED, true, true, d))
        }
        // Le texte de l'écran de fin habituel n'a pas bougé.
        val src = File("src/main/java/com/vorqalux/receiver/ui/SimpleReceiveScreen.kt").readText()
        for (k in listOf("PlainText.OPEN_WITH", "PlainText.RX_SAVED_DOWNLOADS", "PlainText.RX_RECEIVED_LINE", "PlainText.RX_NOT_VERIFIED")) {
            assertTrue("$k absent de l'écran de fin", src.contains(k))
        }
    }

    // ------------------------------------------------------------------ gardes lexicales

    @Test
    fun nothingIsOpenedCopiedOrSharedOutsideAGesture() {
        val ui = File("src/main/java/com/vorqalux/receiver/ui")
        val body = File(ui, "DeliveredBody.kt").readText()
        // Aucun effet de composition dans l'écran : rien ne part à l'affichage ni à la recomposition.
        assertEquals(emptyList<String>(), Regex("""\b\w*Effect\b""").findAll(body).map { it.value }.toList())
        // Aucun effet du système appelé directement par l'écran.
        for (k in listOf("startActivity", "setPrimaryClip", "ACTION_VIEW", "ACTION_SEND", "SystemGestures", "gestures.copy", "gestures.share", "gestures.open", "LocalContext")) {
            assertFalse("$k dans DeliveredBody.kt", body.contains(k))
        }
        // Chaque geste passe par DeliveredTap.perform, et seulement dans un onClick.
        val calls = Regex("""DeliveredTap\.perform\(""").findAll(body).map { it.range.first }.toList()
        assertEquals(2, calls.size)
        for (i in calls) assertTrue(body.substring(i - 12, i) == "onClick = { ")
        // Le texte montré est le rendu du cœur (borné), jamais le texte reçu brut.
        assertTrue(body.contains("DeliveredContent.shown(delivered.display, displayMax)"))
        assertFalse(body.contains("Text(delivered.text"))
        // Effets du système : un seul fichier ; ouverture avec la catégorie BROWSABLE, sans composant.
        val actions = File(ui, "DeliveredActions.kt").readText()
        assertEquals(1, Regex("""Intent\.ACTION_VIEW""").findAll(actions).count())
        assertTrue(actions.contains("Intent(Intent.ACTION_VIEW, url.toUri()).addCategory(Intent.CATEGORY_BROWSABLE)"))
        for (k in listOf("setComponent", "setPackage", "setClassName")) assertFalse(k, actions.contains(k))
        assertTrue(actions.contains("Intent.EXTRA_EXCLUDE_COMPONENTS"))
        // L'écran de fin ne montre texte ou lien que par DoneContent (SHA-256 relu compris).
        val screen = File(ui, "SimpleReceiveScreen.kt").readText()
        assertTrue(screen.contains("val content = DoneContent.of(stage, ff != null, ui.final?.passed == true, ui.delivered)"))
        assertTrue(screen.contains("if ((content == DoneContent.TEXT || content == DoneContent.LINK) && ff != null) {"))
        assertEquals(1, Regex("""DeliveredBody\(""").findAll(screen).count())
        assertTrue(screen.indexOf("DeliveredBody(") > screen.indexOf("if ((content == DoneContent.TEXT || content == DoneContent.LINK) && ff != null) {"))
        // L'écran de réception crée les effets du système pour DeliveredBody et ne s'en sert pas
        // lui-même (ni dans un effet de composition, ni ailleurs), et ne lit le contenu livré que
        // pour le confier à DoneContent.of et à DeliveredBody : trois lignes seulement.
        assertEquals(
            listOf(
                "val content = DoneContent.of(stage, ff != null, ui.final?.passed == true, ui.delivered)",
                "val gestures = remember(context) { SystemGestures(context) }",
                "DeliveredBody(ui.delivered, NativeCore::nativeClassifyDelivered, gestures)",
            ),
            screen.lines().map { it.trim() }.filter { Regex("""\bgestures\b|SystemGestures|DeliveredTap|DeliveredAction\b|\bui\.delivered\b""").containsMatchIn(it) },
        )
        // Dans toute l'application : gestes seulement par DeliveredBody, effets du système créés
        // seulement par l'écran de réception.
        for (f in File("src/main/java").walkTopDown().filter { it.isFile && it.extension == "kt" }) {
            val t = f.readText()
            if (f.name != "DeliveredBody.kt") assertFalse("DeliveredTap.perform dans ${f.name}", t.contains("DeliveredTap.perform("))
            if (f.name != "SimpleReceiveScreen.kt") assertFalse("ui.delivered dans ${f.name}", Regex("""\bui\.delivered\b""").containsMatchIn(t))
            val made = Regex("""SystemGestures\(""").findAll(t).count()
            val allowed = when (f.name) { "SimpleReceiveScreen.kt", "DeliveredActions.kt" -> 1; else -> 0 }
            assertEquals("SystemGestures( dans ${f.name}", allowed, made)
        }
        // Le modèle ne classe que par forFinal (SHA-256 relu), ne lance rien et ne copie rien.
        val vm = File(ui, "FastViewModel.kt").readText()
        assertTrue(vm.contains("DeliveredContent.forFinal(fin?.passed == true, "))
        for (k in listOf("classifyFile(", "startActivity", "ACTION_VIEW", "setPrimaryClip", "openLink", "Gestures")) assertFalse("$k dans FastViewModel", vm.contains(k))
        // Aucune vue Web ; presse-papiers dans le seul fichier des effets.
        val all = File("src/main/java").walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()
        assertTrue(all.size > 20)
        for (f in all) {
            val t = f.readText()
            assertFalse("WebView dans ${f.name}", t.contains("WebView"))
            if (f.name != "DeliveredActions.kt") assertFalse("presse-papiers dans ${f.name}", t.contains("setPrimaryClip"))
        }
        val manifest = File("src/main/AndroidManifest.xml").readText()
        assertFalse(manifest.contains("android.permission.INTERNET"))
    }

    @Test
    fun fixtureIsAsciiOnly() {
        // Aucun caractère invisible ou de sens d'écriture en clair dans le fichier suivi.
        val raw = requireNotNull(javaClass.classLoader?.getResource("delivered-fixtures/classify.json")).readBytes()
        assertTrue(raw.all { it in 0..127 })
        assertTrue(Json.parseToJsonElement(raw.toString(Charsets.UTF_8)) is JsonObject)
    }
}
