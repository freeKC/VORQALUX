package com.vorqalux.receiver

import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.engine.FastEngine
import com.vorqalux.receiver.tx.TxFrame
import com.vorqalux.receiver.tx.TxLibrary
import com.vorqalux.receiver.tx.TxReport
import com.vorqalux.receiver.tx.TxSettings
import com.vorqalux.receiver.tx.TxZone
import com.vorqalux.receiver.ui.AcceptQuestion
import com.vorqalux.receiver.ui.ConsentAction
import com.vorqalux.receiver.ui.ConsentGate
import com.vorqalux.receiver.ui.Delivered
import com.vorqalux.receiver.ui.DeliveredContent
import com.vorqalux.receiver.ui.SimpleReceive
import com.vorqalux.sdk.Vorqalux
import com.vorqalux.sdk.VorqaluxSender
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files

/**
 * Parcours de l'application sur les VRAIES bibliothèques du SDK de la machine hôte (dossier
 * `VQ_SDK_NATIVE_DIR` ; absent, essais ignorés) : réglages par défaut et zone de l'écran Envoyer, moteur de
 * réception [FastEngine], consentement [ConsentGate], contenu livré. SIMULATION : les images émises sont
 * remises au récepteur en mémoire, sans écran, sans caméra, sans Android.
 */
class SdkLoopbackTest {
    private val work = Files.createTempDirectory("vq-app-boucle").toFile()
    private val store = File(work, "receiver-ff1")

    @Before
    fun needsNativeLibraries() {
        assumeTrue("bibliothèques natives absentes (VQ_SDK_NATIVE_DIR)", !System.getProperty(Vorqalux.NATIVE_DIR_PROPERTY).isNullOrEmpty())
    }

    @After
    fun clean() {
        work.deleteRecursively()
    }

    /** Émission de l'écran Envoyer : [shown] reçoit chaque état montré ; rend le bilan. */
    private fun send(name: String, bytes: ByteArray, shown: (ByteBuffer, TxFrame.Rect) -> Boolean): String {
        assertTrue(TxLibrary.load().isSuccess)
        val file = File(work, name).apply { writeBytes(bytes) }
        val zone = TxFrame.Rect(388, 38, 1280, 800)
        val settings = TxSettings().toNativeJson().toString()
        val surface = TxZone.surface(zone, 120.0, 120.0, "essai")
        return VorqaluxSender.create().use { tx ->
            val p = tx.prepareFile(file)
            assertEquals(bytes.size.toLong(), p.fileSize)
            // Trame prévue avant le démarrage : la même que celle du démarrage.
            val preview = TxReport.parse(VorqaluxSender.preview(settings, surface))!!
            assertNull(TxReport.previewRefusal(preview))
            tx.start(settings, surface, File(work, "txlog.jsonl"))
            val started = TxReport.parse(tx.startJson())!!
            val frame = TxZone.placeFrame(zone, started)!!
            assertEquals(TxZone.placeFrame(zone, TxReport.fit(preview)!!), frame)
            assertEquals(TxSettings.DEFAULT_PROGRAM, TxReport.string(started, "fit", "program"))
            assertEquals(name, TxReport.string(started, "emission", "file_name"))
            var t = System.nanoTime()
            var ready = false
            var image = ByteBuffer.allocateDirect(frame.width * frame.height)
            var go = true
            while (go) {
                if (!ready && tx.stage(image, VorqaluxSender.BufferFormat.Y8, 60_000) == VorqaluxSender.StageOutcome.STAGED) ready = tx.commit()
                if (tx.onVsync(t) == VorqaluxSender.VsyncAction.SHOW) {
                    go = shown(image, frame)
                    image = ByteBuffer.allocateDirect(frame.width * frame.height)
                    ready = false
                }
                t += 8_333_333L
            }
            tx.halt()
            tx.finishJson("bouton Arrêter de la barre")
        }
    }

    private fun engine() = FastEngine(store, log = {})

    /** Réglages de l'application ; file élargie, sans dégradation : la machine n'est pas en temps réel. */
    private fun config() = FastConfig(frontThreads = 4, inputQueue = 256, degrade = false, diskBudgetBytes = null)

    private fun FastEngine.feed(image: ByteBuffer, f: TxFrame.Rect, ts: Long): FastSnapshot {
        assertEquals(0, submit(image, f.width, f.height, f.width, 1, ts, -1L, 0))
        while (true) {
            val s = snapshot()!!
            if (s.frames.processed >= s.frames.accepted) return s
            Thread.sleep(2)
        }
    }

    @Test
    fun aLinkGoesThroughTheApplicationFromEndToEnd() {
        val rx = engine()
        rx.open(config())
        rx.startTrace(File(work, "trace.jsonl"))
        val gate = ConsentGate()
        var asked = 0
        var ts = 1L
        val sent = "https://Example.com/page?x=1\n".toByteArray()
        val report = send("partage.txt", sent) { image, f ->
            ts += 50_000_000L
            val s = rx.feed(image, f, ts)
            val m = SimpleReceive.consentCandidate(s.state, s.pendingManifest, s.finalFile != null)
            when (val a = gate.onSnapshot(s, true, null, ts / 1_000_000L) { -1L }) {
                is ConsentAction.Ask -> {
                    assertEquals(m, a.question.manifest)
                    asked++
                    assertTrue("rien n'est écrit avant l'accord", rx.listSessions().sessions.isEmpty())
                    assertEquals("partage.txt", a.question.manifest.safeName)
                    gate.accept(a.question.manifest.manifestId, ts / 1_000_000L, confirmSent = true)
                    rx.confirm(a.question.manifest.manifestId)
                }
                else -> Unit
            }
            !s.isVerifiedComplete
        }
        assertEquals("bouton Arrêter de la barre", TxReport.reportLines(TxReport.parse(report)!!).toMap()["Arrêt"])
        assertEquals("une seule question", 1, asked)
        val fin = rx.finalizeFile()
        assertTrue(fin.reason, fin.passed)
        val ff = fin.finalFile!!
        assertArrayEquals(sent, File(ff.path).readBytes())
        assertEquals(ff.manifestSha256, ff.sha256Reread)
        // Contenu livré, puis geste « Ouvrir le lien », par le SDK.
        val d = DeliveredContent.forFinal(fin.passed, ff.safeName, File(ff.path), DeliveredContent.sdkCore) as Delivered.Link
        assertEquals("example.com", d.host)
        val opened = mutableListOf<String>()
        DeliveredContent.openLink(d, DeliveredContent.sdkCore) { opened += it }
        assertEquals(listOf("https://Example.com/page?x=1"), opened)
        rx.stopTraceAndClose()
        assertFalse(rx.isOpen)
        assertTrue(File(work, "trace.jsonl").readText().contains("\"event\":\"stop\""))
        // Fichier rangé ailleurs : session supprimée, une seconde suppression ne trouve rien.
        val id = rx.listSessions().sessions.single { it.finalized }.manifestId
        assertEquals(id, ff.manifestId)
        assertTrue(rx.deleteSession(id))
        assertFalse(rx.deleteSession(id))
        assertTrue(rx.listSessions().sessions.isEmpty())
    }

    @Test
    fun anAcceptedFileResumesWithoutAnyQuestion() {
        val sent = ByteArray(60_000).also { java.util.Random(6).nextBytes(it) }
        val first = engine()
        first.open(config())
        var ts = 1L
        send("photo.bin", sent) { image, f ->
            ts += 50_000_000L
            val s = first.feed(image, f, ts)
            s.pendingManifest?.let { first.confirm(it.manifestId) }
            (s.progress?.symbolsUseful ?: 0L) < 20L
        }
        first.pause()
        first.stopTraceAndClose()
        val kept = first.listSessions().sessions.single()
        assertFalse(kept.finalized)

        val again = engine()
        again.open(config())
        send("photo.bin", sent) { image, f ->
            ts += 50_000_000L
            val s = again.feed(image, f, ts)
            assertNull("aucune question pour un fichier déjà accepté", s.pendingManifest)
            !s.isVerifiedComplete
        }
        val fin = again.finalizeFile()
        assertTrue(fin.reason, fin.passed)
        assertNotNull(fin.snapshot.manifest)
        assertEquals(kept.manifestId, fin.finalFile!!.manifestId)
        assertArrayEquals(sent, File(fin.finalFile.path).readBytes())
        again.stopTraceAndClose()
    }

    /** Décisions de l'application après chaque image : même suite que FastViewModel (sondage tous les 250 ms). */
    private inner class Screen(val rx: FastEngine, val simple: Boolean) {
        val gate = ConsentGate()
        var question: AcceptQuestion? = null
        val confirmed = mutableListOf<String>()

        /** Fichiers demandés à l'utilisateur : question de l'écran simple, ou boîte de l'écran technique. */
        val asked = linkedSetOf<String>()
        var now = 0L
        lateinit var last: FastSnapshot

        fun see(image: ByteBuffer, f: TxFrame.Rect) {
            now += 250
            last = rx.feed(image, f, now * 1_000_000L)
            val a = gate.onSnapshot(last, simple, question, now) { -1L }
            question = a.questionAfter(question)
            if (a is ConsentAction.Confirm) {
                rx.confirm(a.manifestId)
                confirmed += a.manifestId
            }
            (if (simple) question?.manifest else SimpleReceive.manualQuestion(last, emptySet(), false))?.let { asked += it.safeName }
        }
    }

    private fun random(seed: Long, size: Int) = ByteArray(size).also { java.util.Random(seed).nextBytes(it) }

    /** [bytes] accepté puis interrompu lors d'une session précédente ; rend son identifiant. */
    private fun interrupted(name: String, bytes: ByteArray): String {
        val rx = engine()
        rx.open(config())
        var ts = 1L
        send(name, bytes) { image, f ->
            ts += 50_000_000L
            val s = rx.feed(image, f, ts)
            s.pendingManifest?.let { rx.confirm(it.manifestId) }
            (s.progress?.symbolsUseful ?: 0L) < 20L
        }
        rx.pause()
        rx.stopTraceAndClose()
        return rx.listSessions().sessions.single().also { assertFalse(it.finalized) }.manifestId
    }

    /** Question de X sans réponse, puis F, déjà accepté : F est repris, plus aucune question à l'écran. */
    @Test
    fun aQuestionLeftOpenDoesNotStayOverTheResumeOfAnAcceptedFile() {
        val f = random(6, 400_000)
        val id = interrupted("F.bin", f)
        for (simple in listOf(true, false)) {
            val rx = engine()
            rx.open(config())
            val sc = Screen(rx, simple)
            send("X.bin", random(7, 300_000)) { image, r ->
                sc.see(image, r)
                sc.asked.isEmpty()
            }
            assertEquals(setOf("X.bin"), sc.asked)
            assertTrue(sc.confirmed.isEmpty())
            var waited = 0
            send("F.bin", f) { image, r ->
                sc.see(image, r)
                if (sc.last.pendingManifest?.manifestId == id) waited++
                sc.last.manifest == null && sc.now < 60_000
            }
            assertEquals("simple=$simple", "F.bin", sc.last.manifest?.safeName)
            assertEquals("RECEIVING", sc.last.state)
            assertEquals("reprise au premier sondage où F attend", 1, waited)
            assertNull("la question de X ne reste pas pendant la réception de F", sc.question)
            assertNull(SimpleReceive.manualQuestion(sc.last, emptySet(), false))
            assertEquals("F n'est jamais demandé", setOf("X.bin"), sc.asked)
            assertEquals(listOf(id), sc.confirmed)
            assertEquals("X n'est pas accepté", listOf(id), rx.listSessions().sessions.map { it.manifestId })
            rx.stopTraceAndClose()
        }
    }

    /** Deux émetteurs dans le champ : X revu sans cesse ne retient pas la reprise de F. */
    @Test
    fun anAcceptedFileResumesWhileAnotherSenderKeepsAsking() {
        val f = random(6, 400_000)
        val id = interrupted("F.bin", f)
        val rx = engine()
        rx.open(config())
        val sc = Screen(rx, simple = true)
        val x = mutableListOf<Pair<ByteBuffer, TxFrame.Rect>>()
        send("X.bin", random(7, 300_000)) { image, r ->
            x += image to r
            sc.see(image, r)
            x.size < 40
        }
        assertEquals("X.bin", sc.question?.manifest?.safeName)
        // Blocs alternés de quatre images (une seconde) : la question de X n'est jamais oubliée.
        var n = 0
        send("F.bin", f) { image, r ->
            sc.see(image, r)
            if (++n % 4 == 0 && sc.last.manifest == null) for (k in 0 until 4) x[(n + k) % x.size].let { sc.see(it.first, it.second) }
            sc.last.manifest == null && n < 200
        }
        assertEquals("F.bin", sc.last.manifest?.safeName)
        assertNull(sc.question)
        assertEquals(listOf(id), sc.confirmed)
        rx.stopTraceAndClose()
    }

    /** Même nom, même taille, autre contenu : jamais accepté, donc demandé, sur les deux écrans. */
    @Test
    fun aChangedFileIsAskedEvenIfItsNameWasAccepted() {
        val f = random(6, 400_000)
        val id = interrupted("F.bin", f)
        val changed = f.copyOf().also { it[200_000] = (it[200_000] + 1).toByte() }
        for (simple in listOf(true, false)) {
            val rx = engine()
            rx.open(config())
            val sc = Screen(rx, simple)
            var n = 0
            send("F.bin", changed) { image, r ->
                sc.see(image, r)
                if (sc.asked.isNotEmpty()) n++
                n < 20 && sc.now < 60_000
            }
            assertEquals("simple=$simple", "AWAIT_CONFIRMATION", sc.last.state)
            assertEquals(setOf("F.bin"), sc.asked)
            assertFalse(sc.last.pendingManifest!!.resumable)
            assertTrue("rien n'est accepté d'office", sc.confirmed.isEmpty())
            assertEquals(listOf(id), rx.listSessions().sessions.map { it.manifestId })
            rx.stopTraceAndClose()
        }
    }

    /** Texte reçu tel quel d'un côté, rendu montré de l'autre : les deux ne s'échangent pas. */
    @Test
    fun aTextKeepsWhatWasReceivedApartFromWhatIsShown() {
        val text = "bonjour \u202Etxt.exe"
        val file = File(work, "note.txt").apply { writeText(text) }
        val d = DeliveredContent.classifyFile("note.txt", file, DeliveredContent.sdkCore) as Delivered.Text
        assertEquals(text, d.text)
        assertTrue(d.display.startsWith("bonjour ") && d.display.endsWith("txt.exe"))
        assertFalse("sens d'écriture rendu visible", d.display.contains('\u202E'))
    }

    @Test
    fun aZoneTooSmallKeepsThePreparedFile() {
        val file = File(work, "s.bin").apply { writeBytes(ByteArray(1_000)) }
        val settings = TxSettings().toNativeJson().toString()
        VorqaluxSender.create().use { tx ->
            tx.prepareFile(file)
            val small = TxZone.surface(TxFrame.Rect(0, 0, 400, 200), 120.0, null, "essai")
            assertTrue(TxReport.previewRefusal(TxReport.parse(VorqaluxSender.preview(settings, small))!!)!!.contains("trop petite"))
            val e = runCatching { tx.start(settings, small, null) }.exceptionOrNull()!!
            assertTrue("$e", com.vorqalux.receiver.tx.TxFlow.startRefusalKeepsSession(e))
            // La préparation est intacte : le même fichier part dans une zone assez grande.
            tx.start(settings, TxZone.surface(TxFrame.Rect(0, 0, 1280, 800), 120.0, null, "essai"), null)
        }
    }
}
