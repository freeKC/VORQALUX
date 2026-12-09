package com.vorqalux.receiver.multicam

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

/** Aperçu de visée (débogage) : sous-échantillonnage du plan Y, rotation, pas, rotation d'affichage. */
class PreviewLogicTest {
    @Test
    fun subsampleRespectsRowAndPixelStride() {
        // 6 × 4 utiles, pas de ligne 8 (bourrage 99), valeur = 10·ligne + colonne.
        val y = ByteBuffer.allocateDirect(8 * 4)
        for (r in 0 until 4) for (c in 0 until 8) y.put(r * 8 + c, (if (c < 6) 10 * r + c else 99).toByte())
        val out = ByteArray(3 * 2)
        assertTrue(PreviewSink.subsample(y, 8, 1, 2, 3, 2, out))
        assertArrayEquals(byteArrayOf(0, 2, 4, 20, 22, 24), out)
        // Tampon trop court : rien n'est publié.
        assertFalse(PreviewSink.subsample(ByteBuffer.allocateDirect(10), 8, 1, 2, 3, 2, out))
        assertEquals(8, PreviewSink.stepFor(1920, 240))
        assertEquals(4, PreviewSink.stepFor(960, 240))
        assertEquals(1, PreviewSink.stepFor(100, 240))
    }

    @Test
    fun grayIsRotatedClockwise() {
        // 3 colonnes × 2 lignes : a b c / d e f.
        val src = byteArrayOf(1, 2, 3, 4, 5, 6)
        fun gray(rot: Int): List<Int> {
            val out = IntArray(6)
            PreviewSink.toGrayRotated(src, 3, 2, rot, out)
            return out.map { it and 0xff }
        }
        assertEquals(listOf(1, 2, 3, 4, 5, 6), gray(0))
        // 90° horaire : d a / e b / f c.
        assertEquals(listOf(4, 1, 5, 2, 6, 3), gray(90))
        assertEquals(listOf(6, 5, 4, 3, 2, 1), gray(180))
        // 270° : c f / b e / a d.
        assertEquals(listOf(3, 6, 2, 5, 1, 4), gray(270))
        assertEquals(0xff000000.toInt(), PreviewSink.run { IntArray(6).also { toGrayRotated(ByteArray(6), 3, 2, 0, it) } }[0])
    }

    @Test
    fun displayRotationOfABackCamera() {
        // Capteur à 90° : téléphone en portrait (0) -> 90 ; en paysage (90) -> image déjà droite.
        assertEquals(90, PreviewSink.rotationFor(90, 0, 0))
        assertEquals(0, PreviewSink.rotationFor(90, 90, 0))
        assertEquals(180, PreviewSink.rotationFor(90, 270, 0))
        assertEquals(180, PreviewSink.rotationFor(90, 90, 180)) // vq_rotation
        assertEquals(0, PreviewSink.rotationFor(null, 0, 0))
    }

    @Test
    fun previewExtras() {
        val a = MultiCamArgsParser.parse(emptyMap())
        assertTrue(a.preview)
        assertEquals(0, a.previewRotation)
        val b = MultiCamArgsParser.parse(mapOf("vq_apercu" to false, "vq_rotation" to 180))
        assertFalse(b.preview)
        assertEquals(180, b.previewRotation)
        org.junit.Assert.assertThrows(IllegalArgumentException::class.java) { MultiCamArgsParser.parse(mapOf("vq_rotation" to 45)) }
    }

    @Test
    fun rowCopyMatchesPixelCopyAndKeepsTheBufferPosition() {
        // 1920 × 1080, pas de ligne 1984, 1 pixel sur 8 : même résultat que la lecture octet par octet.
        val w = 1920
        val h = 1080
        val rs = 1984
        val y = ByteBuffer.allocateDirect(rs * (h - 1) + w)
        for (i in 0 until y.capacity()) y.put(i, (i * 31 + 7).toByte())
        y.position(0)
        val step = PreviewSink.stepFor(w, 240)
        val cols = (w + step - 1) / step
        val rows = (h + step - 1) / step
        val a = ByteArray(cols * rows)
        val b = ByteArray(cols * rows)
        assertTrue(PreviewSink.subsample(y, rs, 1, step, cols, rows, a))
        assertTrue(PreviewSink.subsampleRows(y, rs, 1, step, cols, rows, ByteArray(w * 2), b))
        assertArrayEquals(a, b)
        assertEquals(0, y.position())
        // Rangée trop courte pour le tampon fourni, ou tampon trop court : rien n'est publié.
        assertFalse(PreviewSink.subsampleRows(y, rs, 1, step, cols, rows, ByteArray(10), b))
        assertFalse(PreviewSink.subsampleRows(ByteBuffer.allocateDirect(100), rs, 1, step, cols, rows, ByteArray(w * 2), b))
    }

    @Test
    fun darkPreviewIsStretchedBetweenPercentiles() {
        // Image sombre (pose 8 ms) : niveaux 8 à 20 ; l'étirement les étale sur 0..255.
        val src = ByteArray(1000) { (8 + it % 13).toByte() }
        val hist = IntArray(256)
        val lut = IntArray(256)
        PreviewSink.stretchLut(src, hist, lut)
        assertEquals(0, lut[8] and 0xff)
        assertEquals(255, lut[20] and 0xff)
        assertTrue((lut[14] and 0xff) in 100..160)
        assertEquals(0xff, lut[14] ushr 24) // opaque
        // Image uniforme : pas de division par zéro, table valide.
        PreviewSink.stretchLut(ByteArray(100) { 50 }, hist, lut)
        assertEquals(0xff, lut[50] ushr 24)
        val out = IntArray(src.size)
        PreviewSink.toGrayRotated(src, 100, 10, 0, out, lut)
        assertEquals(lut[src[0].toInt() and 0xff], out[0])
    }
}
