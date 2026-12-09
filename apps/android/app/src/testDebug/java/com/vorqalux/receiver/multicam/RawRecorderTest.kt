package com.vorqalux.receiver.multicam

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files

/** Enregistrement brut : format vqlab-capture-1 relu par l'outil hors ligne, abandons comptés, place vérifiée. */
class RawRecorderTest {
    private val meta = RawMeta("fabricant modele", "5", 30, 8_000_000L, 110, "auto", "essai")
    private val period = 33_333_333L

    /** Plan Y de w × h avec un pas de ligne plus large ; octet (x, y) = graine + y * w + x (mod 256). */
    private fun plane(w: Int, h: Int, stride: Int, seed: Int): ByteBuffer {
        val b = ByteBuffer.allocateDirect(stride * (h - 1) + w)
        for (y in 0 until h) for (x in 0 until w) b.put(y * stride + x, (seed + y * w + x).toByte())
        return b
    }

    private fun packed(w: Int, h: Int, seed: Int) = ByteArray(w * h) { (seed + it).toByte() }

    private fun lines(dir: File): List<JsonObject> = File(dir, RawRecorder.FRAMES).readLines().map { Json.parseToJsonElement(it).jsonObject }

    @Test
    fun writesPackedPlanesIndexAndMetaLast() {
        val dir = Files.createTempDirectory("brut").toFile()
        val (w, h, stride) = Triple(8, 4, 12)
        val rec = RawRecorder(dir, 1, w, h, period, 10 * period, meta, buffers = 4)
        // Avant le départ : rien n'est écrit.
        rec.offer(plane(w, h, stride, 99), w, h, stride, 1, 1_000L, -1L, -1L, -1, -1L)
        rec.arm()
        val t0 = 5_000_000_000L
        val stamps = longArrayOf(t0, t0 + period, t0 + 3 * period) // une image perdue par la caméra avant la troisième
        for ((k, ts) in stamps.withIndex()) {
            val b = plane(w, h, stride, k)
            b.position(0)
            rec.offer(b, w, h, stride, 1, ts, ts - 40_000_000L, 8_000_000L, 110, 6_540_750L)
            assertEquals(0, b.position()) // position rendue telle quelle
        }
        assertFalse(File(dir, RawRecorder.META).exists())
        val report = rec.close()
        assertEquals(3L, report["images_ecrites"]!!.jsonPrimitive.long)
        assertEquals(0L, report["images_abandonnees_enregistreur"]!!.jsonPrimitive.long)
        assertFalse(report["incomplet"]!!.jsonPrimitive.boolean)
        val raw = File(dir, RawRecorder.LUMA).readBytes()
        assertEquals(3 * w * h, raw.size)
        for (k in 0 until 3) assertArrayEquals(packed(w, h, k), raw.copyOfRange(k * w * h, (k + 1) * w * h))
        val l = lines(dir)
        assertEquals(3, l.size)
        // Champs du contrat lus par apps/cli/src/capture.rs.
        assertEquals(listOf(0L, 1L, 2L), l.map { it["index"]!!.jsonPrimitive.long })
        assertEquals(listOf(0L, (w * h).toLong(), (2 * w * h).toLong()), l.map { it["luma_offset"]!!.jsonPrimitive.long })
        assertEquals(listOf(0L, 0L, 1L), l.map { it["dropped_before"]!!.jsonPrimitive.long })
        assertEquals(t0 - 40_000_000L, l[0]["sensor_timestamp_ns"]!!.jsonPrimitive.long) // physique s'il est connu
        assertEquals(t0, l[0]["image_timestamp_ns"]!!.jsonPrimitive.long)
        assertEquals(stride.toLong(), l[0]["row_stride_source"]!!.jsonPrimitive.long)
        assertEquals(JsonNull, l[0]["chroma_offset"])
        val m = Json.parseToJsonElement(File(dir, RawRecorder.META).readText()).jsonObject
        assertEquals("vqlab-capture-1", m["format"]!!.jsonPrimitive.content)
        assertEquals(w.toLong(), m["width"]!!.jsonPrimitive.long)
        assertEquals(h.toLong(), m["height"]!!.jsonPrimitive.long)
        assertEquals(3L, m["frame_count"]!!.jsonPrimitive.long)
        assertNull(m["incomplete"])
        dir.deleteRecursively()
    }

    @Test
    fun neverWaitsDropsAreCountedAndDurationIsBounded() {
        val dir = Files.createTempDirectory("brut").toFile()
        val (w, h) = 4 to 2
        // Fil d'écriture pas encore démarré : 3 tampons, puis abandons comptés (aucune attente).
        val rec = RawRecorder(dir, 0, w, h, period, 6 * period, meta, buffers = 3, startWriterNow = false)
        rec.arm()
        val t0 = 1_000_000_000L
        for (k in 0 until 5) rec.offer(plane(w, h, w, k), w, h, w, 1, t0 + k * period, -1L, -1L, -1, -1L)
        assertEquals(2L, rec.recorderDropped.get())
        // Taille inattendue : refusée et comptée à part.
        rec.offer(plane(2, 2, 2, 0), 2, 2, 2, 1, t0 + 5 * period, -1L, -1L, -1, -1L)
        assertEquals(1L, rec.wrongSize.get())
        // Au-delà de la durée bornée : plus rien.
        rec.offer(plane(w, h, w, 9), w, h, w, 1, t0 + 7 * period, -1L, -1L, -1, -1L)
        assertTrue(rec.done)
        val report = rec.close()
        assertEquals(3L, report["images_ecrites"]!!.jsonPrimitive.long)
        assertEquals(5L, report["images_remises"]!!.jsonPrimitive.long)
        val l = lines(dir)
        // Les deux images abandonnées sont après la troisième écrite : elles ne figurent pas dans l'index.
        assertEquals(listOf(0L, 0L, 0L), l.map { it["dropped_before"]!!.jsonPrimitive.long })
        assertEquals(t0, l[0]["sensor_timestamp_ns"]!!.jsonPrimitive.long) // physique inconnu : horodatage de l'image
        assertEquals(JsonNull, l[0]["exposure_ns"])
        dir.deleteRecursively()
    }

    @Test
    fun spaceIsCheckedBeforeAndRefusalIsMotivated() {
        val planned = RawRecorder.plannedBytes(1920, 1080, 30, 20)
        assertEquals(1920L * 1080 * 30 * 20 * 105 / 100, planned)
        assertNull(RawRecorder.checkSpace(planned, planned + RawRecorder.FREE_RESERVE_BYTES))
        val why = RawRecorder.checkSpace(planned, planned + RawRecorder.FREE_RESERVE_BYTES - 1)
        assertNotNull(why)
        assertTrue(why!!.contains("espace libre insuffisant"))
        assertNotNull(RawRecorder.checkSpace(planned, null))
        assertEquals(8, RawRecorder.defaultBuffers(640, 480))
        assertEquals(8, RawRecorder.defaultBuffers(3840, 2160))
        assertEquals(3, RawRecorder.defaultBuffers(7680, 4320))
        assertEquals(0L, RawRecorder.droppedBefore(null, 5L, period))
        assertEquals(2L, RawRecorder.droppedBefore(0L, 3 * period + 1_000L, period))
        // Pas de pixel de 2 : copie pixel par pixel.
        val b = ByteBuffer.allocateDirect(2 * 3 * 2)
        for (i in 0 until b.capacity()) b.put(i, i.toByte())
        val out = ByteArray(3 * 2)
        assertTrue(RawRecorder.copyPlane(b, 3, 2, 6, 2, out))
        assertArrayEquals(byteArrayOf(0, 2, 4, 6, 8, 10), out)
        assertFalse(RawRecorder.copyPlane(ByteBuffer.allocateDirect(5), 3, 2, 6, 2, out)) // tampon trop court
    }
}
