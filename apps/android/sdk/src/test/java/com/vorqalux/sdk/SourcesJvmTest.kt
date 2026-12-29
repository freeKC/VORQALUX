package com.vorqalux.sdk

import com.vorqalux.sdk.VorqaluxReceiver.DeviceState
import com.vorqalux.sdk.VorqaluxReceiver.SourceSettings
import com.vorqalux.sdk.VorqaluxReceiver.SubmitOutcome
import com.vorqalux.sdk.VorqaluxReceiver.TraceEnd
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.file.Files
import java.security.MessageDigest
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test

// ANCHOR: kotlin_sources
/** Ajoute une caméra qui filme le même écran ; bloquante. La source 0 est celle de `submitFrame`. */
fun addCamera(rx: VorqaluxReceiver, source: Int) =
    rx.declareSource(source, SourceSettings(frontThreads = 1, ldpcThreads = 1))

/** Sur le fil de cette caméra ; pose et sensibilité inconnues : `null`. [generation] change à chaque réouverture. */
fun onImage(rx: VorqaluxReceiver, source: Int, image: CameraImage, exposureNs: Long?, iso: Int?, generation: Long): SubmitOutcome =
    rx.submitSourceFrame(
        source, image.luma, image.width, image.height, image.rowStride,
        timestampNs = image.timestampNs, exposureNs = exposureNs, iso = iso, generation = generation,
    )
// ANCHOR_END: kotlin_sources

/**
 * Plusieurs sources, état de l'appareil et trace (ABI 3.4) sur les vraies bibliothèques de la machine
 * hôte. Images rendues par [VorqaluxSender], une par état montré, sans écran ni optique : SIMULATION de
 * la chaîne logicielle, jamais de vraies caméras.
 */
class SourcesJvmTest {
    private val width = 1280
    private val height = 800

    @Before
    fun needsNativeLibraries() {
        val dir = System.getProperty(Vorqalux.NATIVE_DIR_PROPERTY)
        assumeTrue("bibliothèques natives absentes (VQ_SDK_NATIVE_DIR)", !dir.isNullOrEmpty())
    }

    private fun refused(code: Int, block: () -> Unit) {
        try {
            block()
        } catch (e: VorqaluxException) {
            assertEquals(e.message, code, e.code)
            return
        }
        fail("refus attendu : ${VqStatus.name(code)}")
    }

    private fun <T> withReceiver(block: (VorqaluxReceiver, File) -> T): T {
        val dir = Files.createTempDirectory("vq-sdk-sources-").toFile()
        try {
            val config = VorqaluxReceiver.Config(
                diskBudgetBytes = 1L shl 30,
                advancedJson = """{"input_queue": 4096, "degrade": false}""",
            )
            return VorqaluxReceiver.open(File(dir, "magasin"), config).use { block(it, dir) }
        } finally {
            dir.deleteRecursively()
        }
    }

    /** Premiers états montrés de l'émission de [source], un plan Y par état. */
    private fun shownStates(source: ByteArray, count: Int): List<ByteBuffer> = VorqaluxSender.create().use { tx ->
        tx.prepareBytes("source.bin", source)
        val settings = """{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,"initial_counter":4294967200}"""
        val info = tx.start(settings, VorqaluxSender.Surface(width, height, 120.0))
        assertEquals(width to height, info.frameWidth to info.frameHeight)
        val out = ArrayList<ByteBuffer>()
        var image = ByteBuffer.allocateDirect(width * height)
        var ready = false
        var t = 1_000_000_000L
        while (out.size < count) {
            if (!ready && tx.stage(image, VorqaluxSender.BufferFormat.Y8, 60_000) == VorqaluxSender.StageOutcome.STAGED) ready = tx.commit()
            if (tx.onVsync(t) == VorqaluxSender.VsyncAction.SHOW) {
                out += image
                image = ByteBuffer.allocateDirect(width * height)
                ready = false
            }
            t += 8_333_333L
        }
        tx.halt()
        out
    }

    private class Received(val done: VorqaluxReceiver.Completion, val bytes: ByteArray, val report: String)

    private fun receive(images: List<ByteBuffer>, sources: Int): Received = withReceiver { rx, _ ->
        for (s in 1 until sources) {
            addCamera(rx, s)
        }
        var agreed = false
        images.forEachIndexed { k, image ->
            val s = k % sources
            assertEquals(
                SubmitOutcome.ACCEPTED,
                onImage(rx, s, CameraImage(image, width, height, width, k * 8_333_333L), 2_000_000L + s, 400 + s, 3),
            )
            var waits = 0
            while (waits++ < 30_000) {
                val p = rx.progress()
                if (p.framesProcessed >= p.framesAccepted) break
                Thread.sleep(2)
            }
            if (!agreed) {
                rx.pendingOffer()?.let {
                    rx.confirm(it.sessionId)
                    agreed = true
                }
            }
        }
        val done = rx.complete()
        assertTrue("statut ${done.status}", done.passed)
        refused(VqStatus.E_INVALID_STATE) { rx.declareSource(1) }
        Received(done, rx.finalFile()!!.readBytes(), rx.resultJson())
    }

    /** Deux sources qui se partagent les images donnent le même fichier qu'une source qui les a toutes. */
    @Test
    fun twoSourcesRebuildTheSameFileAsOne() {
        var s = 0x5EED_0034L
        val source = ByteArray(30_000) {
            s = s xor (s shl 13)
            s = s xor (s ushr 7)
            s = s xor (s shl 17)
            (s ushr 24).toByte()
        }
        val images = shownStates(source, 40)
        val one = receive(images, 1)
        val two = receive(images, 2)
        val sha = MessageDigest.getInstance("SHA-256").digest(source)
        for (r in listOf(one, two)) {
            assertArrayEquals(sha, r.done.sha256)
            assertArrayEquals(source, r.bytes)
        }
        assertArrayEquals(one.done.sessionId, two.done.sessionId)
        // Chaque source a apporté des symboles nouveaux, et ses métadonnées sont dans le bilan.
        val fusion = two.report.substringAfter("\"fusion\":{\"sources\":[")
        val news = Regex("\"symbols_new\":([0-9]+)").findAll(fusion).map { it.groupValues[1].toLong() }.take(2).toList()
        assertEquals(news.toString(), 2, news.count { it > 0 })
        for (field in listOf("\"exposure_ns\":2000001", "\"iso\":401", "\"exposure_ns\":2000000", "\"iso\":400")) {
            assertTrue(field, two.report.contains(field))
        }
    }

    @Test
    fun sourcesAreDeclaredStoppedAndRestarted() = withReceiver { rx, _ ->
        val plane = ByteBuffer.allocateDirect(64 * 48)
        fun submit(s: Int) = rx.submitSourceFrame(s, plane, 64, 48, 64)
        assertEquals(SubmitOutcome.ACCEPTED, submit(0))
        // Jamais déclarée ou hors bornes : une issue, pas d'exception sur le fil de la caméra.
        assertEquals(SubmitOutcome.UNKNOWN_SOURCE, submit(1))
        assertEquals(SubmitOutcome.UNKNOWN_SOURCE, submit(VorqaluxReceiver.MAX_SOURCES))
        assertEquals(SubmitOutcome.UNKNOWN_SOURCE, submit(-1))
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.stopSource(1) }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.declareSource(VorqaluxReceiver.MAX_SOURCES) }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.declareSource(-1) }
        for (n in listOf(-1, 0, 9)) {
            refused(VqStatus.E_INVALID_ARGUMENT) { rx.declareSource(1, SourceSettings(frontThreads = n)) }
            refused(VqStatus.E_INVALID_ARGUMENT) { rx.declareSource(1, SourceSettings(ldpcThreads = n)) }
        }
        assertEquals("aucun refus n'a créé la source", SubmitOutcome.UNKNOWN_SOURCE, submit(1))
        rx.declareSource(1, SourceSettings(frontThreads = 1, ldpcThreads = 3))
        assertEquals(SubmitOutcome.ACCEPTED, submit(1))
        assertTrue(rx.snapshotJson().contains("\"threads_config\":[1,1,3]"))
        // Déclarée deux fois : sans effet, sauf l'exemption ; d'autres fils sont refusés.
        rx.declareSource(1)
        rx.declareSource(1, SourceSettings(standbyExempt = true))
        refused(VqStatus.E_INVALID_STATE) { rx.declareSource(1, SourceSettings(frontThreads = 2)) }
        rx.stopSource(1)
        rx.stopSource(1)
        assertEquals(SubmitOutcome.UNKNOWN_SOURCE, submit(1))
        rx.declareSource(1, SourceSettings(frontThreads = 2))
        assertEquals(SubmitOutcome.ACCEPTED, submit(1))
        // Valeurs négatives et tampon non direct refusés ; pertes annoncées comptées.
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.submitSourceFrame(1, plane, 64, 48, 64, iso = -1) }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.submitSourceFrame(1, plane, 64, 48, 64, exposureNs = -1) }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.submitSourceFrame(1, plane, 64, 48, 64, generation = -1) }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.submitSourceFrame(1, plane, 64, 48, 64, droppedBefore = -1) }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.submitSourceFrame(1, ByteBuffer.allocate(64 * 48), 64, 48, 64) }
        refused(VqStatus.E_BUFFER_TOO_SMALL) { rx.submitSourceFrame(1, plane, 640, 480, 640) }
        assertEquals(SubmitOutcome.ACCEPTED, rx.submitSourceFrame(0, plane, 64, 48, 64, frameNumber = 12, droppedBefore = 5))
        val after = rx.snapshotJson()
        for (field in listOf("\"camera_dropped\":5", "\"capture_number\":12")) assertTrue(field, after.contains(field))
        // Pertes annoncées démesurées : comptées sans déborder ni fermer le récepteur.
        repeat(3) { assertEquals(SubmitOutcome.ACCEPTED, rx.submitSourceFrame(0, plane, 64, 48, 64, droppedBefore = Long.MAX_VALUE)) }
        rx.progress()
        // La source 0 s'arrête comme les autres ; submitFrame le dit de la même façon.
        rx.stopSource(0)
        assertEquals(SubmitOutcome.UNKNOWN_SOURCE, rx.submitFrame(plane, 64, 48, 64))
        rx.close()
        assertEquals(SubmitOutcome.CLOSED, submit(1))
        refused(VqStatus.E_INVALID_HANDLE) { rx.declareSource(1) }
        refused(VqStatus.E_INVALID_HANDLE) { rx.stopSource(1) }
    }

    /**
     * Veille : la source 1, qui ne voit rien, est mise en veille ; la source 0 jamais, même quand la
     * source 1 est exempte, sauf si l'application l'autorise.
     */
    @Test
    fun onlyTheOtherSourcesAreEverPutOnStandby() {
        fun skipped(vararg declared: Pair<Int, Boolean?>): List<Int> = withReceiver { rx, _ ->
            for ((s, exempt) in declared) rx.declareSource(s, SourceSettings(standbyExempt = exempt))
            val plane = ByteBuffer.allocateDirect(64 * 48)
            val n = IntArray(2)
            repeat(160) {
                if (rx.submitFrame(plane, 64, 48, 64) == SubmitOutcome.SKIPPED) n[0]++
                if (rx.submitSourceFrame(1, plane, 64, 48, 64) == SubmitOutcome.SKIPPED) n[1]++
                var waits = 0
                while (waits++ < 30_000) {
                    val p = rx.progress()
                    if (p.framesProcessed >= p.framesAccepted) break
                    Thread.sleep(1)
                }
            }
            n.map { if (it > 0) 1 else 0 }
        }
        assertEquals(listOf(0, 1), skipped(1 to null))
        assertEquals(listOf(0, 0), skipped(1 to true))
        assertEquals(listOf(1, 0), skipped(0 to false, 1 to true))
    }

    @Test
    fun deviceStateAndTraceAreOnlyDiagnostics() = withReceiver { rx, dir ->
        rx.setDeviceState(DeviceState(thermalStatus = 2, thermalHeadroom = Double.NaN, batteryCurrentUa = -420_000, charging = false))
        val snapshot = rx.snapshotJson()
        for (field in listOf("\"thermal_status\":2", "\"thermal_headroom\":null", "\"battery_current_ua\":-420000", "\"charging\":false")) {
            assertTrue("$field : $snapshot", snapshot.contains(field))
        }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.setDeviceState(DeviceState(thermalStatus = 7)) }
        val trace = File(dir, "trace é.jsonl")
        assertEquals(TraceEnd.NONE, rx.stopTrace())
        assertFalse(trace.exists())
        refused(VqStatus.E_IO) { rx.startTrace(File(dir, "absent/trace.jsonl")) }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.startTrace(File("")) }
        refused(VqStatus.E_INVALID_ARGUMENT) { rx.startTrace(trace, -1) }
        assertFalse(trace.exists())
        rx.startTrace(trace)
        rx.setDeviceState(DeviceState())
        assertFalse("état remplacé en entier", rx.snapshotJson().contains("\"thermal_status\":2"))
        rx.pause()
        // Ligne écrite par le fil d'ingestion, une fois les images en file traitées.
        var waits = 0
        while (!trace.readText().contains("\"event\":\"pause\"") && waits++ < 5_000) Thread.sleep(2)
        assertEquals(TraceEnd.CLOSED, rx.stopTrace())
        val lines = trace.readLines()
        val events = lines.map { it.substringAfter("\"event\":\"").substringBefore('"') } - "progress"
        assertEquals(listOf("start", "pause", "stop"), events)
        assertTrue(lines.all { it.startsWith("{") && it.endsWith("}") })
        fun awaitTraceEnd() {
            var n = 0
            while (rx.snapshotJson().contains("\"trace\":{\"active\":true") && n++ < 3_000) Thread.sleep(10)
        }
        // Borne : la trace s'arrête d'elle-même, et l'arrêt le dit une fois.
        val bounded = File(dir, "bornee.jsonl")
        rx.startTrace(bounded, 30_000)
        awaitTraceEnd()
        assertTrue("${bounded.length()} octets", bounded.length() in 1..30_000)
        assertEquals(TraceEnd.LIMIT_REACHED, rx.stopTrace())
        assertEquals(TraceEnd.NONE, rx.stopTrace())
        // Erreur d'écriture en cours de route : fichier verrouillé par un autre lecteur, ce que seul
        // Windows impose à la bibliothèque (ailleurs, le verrou n'est qu'indicatif).
        if (System.getProperty("os.name").startsWith("Windows")) {
            rx.startTrace(bounded)
            RandomAccessFile(bounded, "rw").use { f -> f.channel.lock().use { awaitTraceEnd() } }
            refused(VqStatus.E_IO) { rx.stopTrace() }
            assertEquals(TraceEnd.NONE, rx.stopTrace())
            assertFalse("la réception continue", rx.progress().finished)
        }
        rx.close()
        refused(VqStatus.E_INVALID_HANDLE) { rx.setDeviceState(DeviceState()) }
        refused(VqStatus.E_INVALID_HANDLE) { rx.startTrace(trace) }
        refused(VqStatus.E_INVALID_HANDLE) { rx.stopTrace() }
        assertEquals("trace intacte", lines, trace.readLines())
    }
}
