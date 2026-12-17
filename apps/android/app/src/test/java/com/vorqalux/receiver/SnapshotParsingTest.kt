package com.vorqalux.receiver

import com.vorqalux.receiver.core.Advice
import com.vorqalux.receiver.core.FinalizeResult
import com.vorqalux.receiver.core.NativeConfig
import com.vorqalux.receiver.core.NativeError
import com.vorqalux.receiver.core.NativeVersion
import com.vorqalux.receiver.core.SessionList
import com.vorqalux.receiver.core.Snapshot
import com.vorqalux.receiver.ui.OverlayGeometry
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Analyse de VRAIS JSON produits par le cœur natif (vq_ffi.dll sur PC, même code Rust que
 * libvq_ffi.so) : src/test/resources/native-fixtures/, générés par une session réelle
 * (export-frames de 2400 présentations d'un fichier aléatoire de 200 000 octets, démodulation,
 * confirmation, SHA-256 final) : voir research/reports/M3_android.md.
 */
class SnapshotParsingTest {
    private fun fixture(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource("native-fixtures/$name")) { name }.readText(Charsets.UTF_8)

    @Test
    fun searchingSnapshot() {
        val s = Snapshot.parse(fixture("snapshot_searching.json"))
        assertEquals(1, s.abi)
        assertEquals("SEARCHING", s.state)
        assertNull(s.manifest)
        assertNull(s.progress)
        assertFalse(s.screen.locked)
        assertNull(s.screen.quad)
        assertNull("inconnu = null, jamais 0", s.frames.fpsProcessing5s)
        assertEquals(4, s.lanes.size)
        assertEquals(listOf("B", "H", "V", "D"), s.lanes.map { it.lane })
        assertFalse(s.isVerifiedComplete)
        assertTrue("aucune image : aucun conseil inventé", Advice.of(s).isEmpty())
    }

    @Test
    fun awaitConfirmationSnapshot() {
        val s = Snapshot.parse(fixture("snapshot_await_confirmation.json"))
        assertEquals("AWAIT_CONFIRMATION", s.state)
        val m = assertNotNullOf(s.pendingManifest)
        assertEquals("sample-200k.bin", m.safeName)
        assertEquals(200_000L, m.fileSize)
        assertEquals(1L, m.chunkCount)
        assertEquals("21b74171c5d13ad9128ec5ef970e5de3eafc5e53b18cde8ccaed4b096650f62a", m.fileSha256)
        assertEquals(64, m.manifestId.length)
        assertTrue(m.requiredDiskBytes!! > m.fileSize)
        assertFalse(m.rejected)
        assertTrue(s.screen.locked)
        assertEquals(8.0, s.screen.macroCellPx!!, 1e-6)
        assertEquals(0x0F, s.screen.markersMask)
    }

    @Test
    fun receivingSnapshotAndOverlay() {
        val s = Snapshot.parse(fixture("snapshot_receiving.json"))
        assertEquals("RECEIVING", s.state)
        val p = assertNotNullOf(s.progress)
        assertEquals(0L, p.verifiedBytes)
        assertEquals(200_000L, p.fileSize)
        assertEquals(1, s.chunkMap.cells)
        assertEquals(1, s.chunkMap.worst.length)
        // Quadrilatère réel (image 1792×1024, écran émetteur à 64 px du bord), rotation 90°.
        val sc = s.screen
        assertEquals(1792, sc.imageWidth)
        assertEquals(1024, sc.imageHeight)
        val view = OverlayGeometry.quadToView(sc.quad, sc.imageWidth, sc.imageHeight, 0, false, 1792.0, 1024.0)!!
        assertEquals(64.0, view[0].x, 1e-3)
        assertEquals(960.0, view[2].y, 1e-3)
        // quad_display du natif = notre rotation (même formule que vq-phy).
        val rot = sc.rotationDeg!!
        assertEquals(90, rot)
        for (k in 0 until 4) {
            val d = OverlayGeometry.toDisplay(
                com.vorqalux.receiver.ui.Pt(sc.quad!![k][0], sc.quad!![k][1]), 1792.0, 1024.0, rot, false,
            )
            assertEquals(sc.quadDisplay!![k][0], d.x, 1e-6)
            assertEquals(sc.quadDisplay!![k][1], d.y, 1e-6)
        }
    }

    @Test
    fun completeSnapshot() {
        val s = Snapshot.parse(fixture("snapshot_complete.json"))
        assertEquals("COMPLETE", s.state)
        assertTrue(s.isVerifiedComplete)
        val f = assertNotNullOf(s.finalFile)
        assertEquals("21b74171c5d13ad9128ec5ef970e5de3eafc5e53b18cde8ccaed4b096650f62a", f.sha256)
        assertEquals(200_000L, f.size)
        assertEquals(1.0, s.progress!!.fraction!!, 0.0)
        assertEquals("V", s.chunkMap.worst)
        assertEquals(listOf("B", "H", "V", "D"), s.activeLanes)
        assertNotNull(s.throughput.verifiedBytesPerSAvg)
        assertTrue(s.frames.processed > 1000)
        assertNotNull(s.frames.fpsProcessing5s)
        assertNotNull(s.rxCounters)
        assertEquals(200_000L, s.throughput.opticalVerifiedBytes)
    }

    @Test
    fun sessionsVersionFinalize() {
        val l = SessionList.parse(fixture("sessions.json"))
        assertEquals(1, l.sessions.size)
        val st = l.sessions[0]
        assertTrue(st.finalized)
        assertEquals(200_000L, st.verifiedBytes)
        assertEquals("sample-200k.bin", st.safeName)
        val v = NativeVersion.parse(fixture("version.json"))
        assertEquals(1, v.abi)
        assertEquals("vq-ffi", v.crateName)
        val fin = Snapshot.json.decodeFromString(FinalizeResult.serializer(), fixture("finalize.json"))
        assertEquals("sample-200k.bin", fin.safeName)
        assertEquals(64, fin.manifestId!!.length)
    }

    @Test
    fun unknownFieldsAreIgnoredAndNullsKept() {
        val s = Snapshot.parse("""{"abi":1,"state":"LOST","future_field":{"x":1},"frames":{"processed":3,"fps_processing_5s":null}}""")
        assertEquals("LOST", s.state)
        assertEquals(3L, s.frames.processed)
        assertNull(s.frames.fpsProcessing5s)
        assertTrue(Advice.of(s).first().startsWith("Écran perdu"))
    }

    @Test
    fun adviceFromMeasuredScreen() {
        val base = Snapshot.parse(fixture("snapshot_receiving.json"))
        assertTrue("1080p synthétique à 8 px : aucun conseil", Advice.of(base).isEmpty())
        val small = base.copy(screen = base.screen.copy(macroCellPx = 2.5))
        assertTrue(Advice.of(small).any { it.contains("rapprochez-vous") })
        val masked = base.copy(screen = base.screen.copy(markersMask = 0x07))
        assertTrue(Advice.of(masked).any { it.contains("Centrez") })
        val unlocked = base.copy(screen = base.screen.copy(locked = false))
        assertTrue(Advice.of(unlocked).any { it.contains("4 marqueurs") })
        assertEquals(3, Advice.markerCount(0x07))
    }

    @Test
    fun nativeConfigJson() {
        val j = Json.parseToJsonElement(NativeConfig(diskBudgetBytes = 1234, decodeThreads = 1).toJson()).jsonObject
        assertEquals("1234", j["disk_budget_bytes"]!!.jsonPrimitive.content)
        assertEquals("1", j["decode_threads"]!!.jsonPrimitive.content)
        assertEquals("0", j["demod_threads"]!!.jsonPrimitive.content)
        assertEquals("8", j["backlog_frames"]!!.jsonPrimitive.content)
        assertEquals("true", j["auto_finalize"]!!.jsonPrimitive.content)
        assertNull(Json.parseToJsonElement(NativeConfig(diskBudgetBytes = null).toJson()).jsonObject["disk_budget_bytes"])
        assertEquals(500L, NativeConfig.diskBudget(1000, 500))
        assertEquals(1000L, NativeConfig.diskBudget(1000, 5000))
        assertEquals(5000L, NativeConfig.diskBudget(null, 5000))
        assertThrows(IllegalArgumentException::class.java) { NativeConfig(diskBudgetBytes = 1, decodeThreads = 3) }
    }

    @Test
    fun nativeErrorCodes() {
        val e = NativeError.from(IllegalStateException("[INSUFFICIENT_STORAGE] il faut 10 octets"))
        assertEquals("INSUFFICIENT_STORAGE", e.code)
        assertEquals("il faut 10 octets", e.message)
        assertTrue(e.userText().startsWith("Espace de stockage insuffisant"))
        val raw = NativeError.from(RuntimeException("sans code"))
        assertNull(raw.code)
        assertEquals("sans code", raw.userText())
    }

    private fun <T> assertNotNullOf(v: T?): T {
        assertNotNull(v)
        return v!!
    }
}
