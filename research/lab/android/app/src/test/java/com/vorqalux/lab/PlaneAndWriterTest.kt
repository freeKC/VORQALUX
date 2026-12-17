package com.vorqalux.lab

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.nio.ByteBuffer

class PlaneAndWriterTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun lumaCopyRemovesRowPadding() {
        val w = 5
        val h = 3
        val stride = 8
        // Dernière ligne sans bourrage (comme les tampons Camera2).
        val src = ByteArray(stride * (h - 1) + w) { (it % stride).let { c -> if (c < w) (10 * (it / stride) + c).toByte() else 0x7f } }
        val dst = ByteBuffer.allocateDirect(w * h)
        PlaneCopy.copyLuma(ByteBuffer.wrap(src), stride, 1, w, h, dst, ByteArray(w))
        val out = ByteArray(w * h)
        dst.flip()
        dst.get(out)
        assertArrayEquals(byteArrayOf(0, 1, 2, 3, 4, 10, 11, 12, 13, 14, 20, 21, 22, 23, 24), out)
    }

    @Test
    fun lumaCopyContiguousAndPixelStride() {
        val src = ByteArray(12) { it.toByte() }
        val dst = ByteBuffer.allocate(12)
        PlaneCopy.copyLuma(ByteBuffer.wrap(src), 4, 1, 4, 3, dst, ByteArray(4))
        assertArrayEquals(src, dst.array())
        val dst2 = ByteBuffer.allocate(4)
        PlaneCopy.copyLuma(ByteBuffer.wrap(src), 8, 2, 2, 2, dst2, ByteArray(2))
        assertArrayEquals(byteArrayOf(0, 2, 8, 10), dst2.array())
    }

    @Test
    fun chromaInterleaveNv21SharedMemory() {
        // Mémoire NV21 (V,U,V,U…) de 2 lignes chromatiques de 3 paires, rowStride 8.
        val cw = 3
        val ch = 2
        val stride = 8
        val mem = ByteArray(stride * ch)
        for (r in 0 until ch) for (i in 0 until cw) {
            mem[r * stride + 2 * i] = (100 + 10 * r + i).toByte() // V
            mem[r * stride + 2 * i + 1] = (10 * r + i).toByte() // U
        }
        val all = ByteBuffer.wrap(mem)
        // Plan V : début de la mémoire ; plan U : décalé d'un octet ; dernière ligne écourtée.
        val v = ByteBuffer.wrap(mem, 0, stride * (ch - 1) + 2 * (cw - 1) + 1).slice()
        val u = ByteBuffer.wrap(mem, 1, stride * (ch - 1) + 2 * (cw - 1) + 1).slice()
        assertEquals(mem.size, all.capacity())
        val dst = ByteBuffer.allocate(cw * ch * 2)
        PlaneCopy.interleaveChroma(u, stride, 2, v, stride, 2, cw, ch, dst, ByteArray(stride), ByteArray(stride), ByteArray(2 * cw))
        assertArrayEquals(byteArrayOf(0, 100, 1, 101, 2, 102, 10, 110, 11, 111, 12, 112), dst.array())
    }

    @Test
    fun chromaInterleavePlanarI420() {
        val cw = 2
        val ch = 2
        val u = ByteBuffer.wrap(byteArrayOf(1, 2, 0, 3, 4))   // rowStride 3, dernière ligne écourtée
        val v = ByteBuffer.wrap(byteArrayOf(5, 6, 0, 7, 8))
        val dst = ByteBuffer.allocate(8)
        PlaneCopy.interleaveChroma(u, 3, 1, v, 3, 1, cw, ch, dst, ByteArray(3), ByteArray(3), ByteArray(4))
        assertArrayEquals(byteArrayOf(1, 5, 2, 6, 3, 7, 4, 8), dst.array())
    }

    @Test
    fun sharpnessDistinguishesFlatFromEdges() {
        val w = 64
        val h = 64
        val flat = ByteBuffer.wrap(ByteArray(w * h) { 90 })
        val s0 = ImageMath.sample(flat, w, h, w, 1, 2)
        assertEquals(90.0, s0.meanLuma, 1e-9)
        assertEquals(0.0, s0.sharpness, 1e-9)
        val checker = ByteBuffer.wrap(ByteArray(w * h) { i -> if (((i % w) / 2 + (i / w) / 2) % 2 == 0) 0 else 200.toByte() })
        val s1 = ImageMath.sample(checker, w, h, w, 1, 2)
        assertTrue(s1.sharpness > 100)
    }

    @Test
    fun writerProducesContractFilesAndCountsDrops() {
        val w = 8
        val h = 4
        val period = 33_333_333L
        val pool = SlotPool(3, w * h, (w / 2) * (h / 2) * 2)
        val metas = MetaStore()
        val dir = File(tmp.root, "jeu")
        val writer = BurstWriter(dir, pool, true, period, metas)
        writer.start()
        // Horodatages : 0, 1, 2, (3 et 4 perdues), 5, 6 ; la métadonnée de l'image 6 manque.
        val stamps = longArrayOf(0, 1, 2, 5, 6).map { 1_000_000_000L + it * period }
        stamps.forEachIndexed { i, ts ->
            if (i < 4) {
                metas.put(FrameMeta(ts, i.toLong(), 1_000_000, 100, period, 9_000_000, 0.5f, 3, 4, 3, 0, 3, true, true, 0, 0, 0, 0, 0))
            }
            val slot = pool.free.take()
            slot.luma.clear()
            repeat(w * h) { slot.luma.put((i * 16 + it % 16).toByte()) }
            slot.chroma!!.clear()
            repeat(w * h / 2) { slot.chroma.put((200 + i).toByte()) }
            slot.timestampNs = ts
            writer.submit(slot)
        }
        writer.finishInput()
        val r = writer.await(10_000)
        assertNotNull(r)
        assertNull(r!!.error)
        assertEquals(5L, r.framesWritten)
        assertEquals(2L, r.droppedTotal)
        assertEquals(1L, r.gapsWithDrops)
        assertEquals(2, r.maxDroppedRun)
        assertEquals(1L, r.metaMissing)
        assertEquals(3, pool.free.size)
        assertEquals(5L * w * h, File(dir, CaptureFormat.LUMA).length())
        assertEquals(5L * w * h / 2, File(dir, CaptureFormat.CHROMA).length())
        val lines = File(dir, CaptureFormat.FRAMES).readLines()
        assertEquals(5, lines.size)
        assertTrue(lines[3], lines[3].contains("\"dropped_before\":2"))
        assertTrue(lines[3], lines[3].contains("\"luma_offset\":96,\"chroma_offset\":48"))
        assertTrue(lines[4], lines[4].contains("\"exposure_ns\":null"))
        val luma = File(dir, CaptureFormat.LUMA).readBytes()
        assertEquals(48.toByte(), luma[3 * w * h]) // image 3 : premier octet = 3 × 16
    }

    @Test
    fun diskBenchmarkWritesThenDeletes() {
        val f = File(tmp.root, "bench.tmp")
        val r = DiskBenchmark.run(f, 20L shl 20)
        val js = r.json.toString()
        assertTrue(js, js.contains("\"written\":20971520"))
        assertTrue(js, js.contains("\"segment_mib_s\":["))
        assertNotNull(r.mibPerS)
        assertTrue(!f.exists())
    }
}
