package com.vorqalux.receiver.multicam

import android.graphics.Bitmap
import androidx.core.graphics.createBitmap
import com.vorqalux.receiver.camera.multi.CapturePlan
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.SourceDescriptor
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicLong

/**
 * Aperçu de visée SANS AUCUN FLUX CAMÉRA SUPPLÉMENTAIRE (un flux PRIVATE mêlé au YUV a fait
 * redémarrer le téléphone le 2026-12-09) : enveloppe du puits qui, au plus toutes les
 * [intervalMs] et pour chaque source, copie une version SOUS-ÉCHANTILLONNÉE du plan Y (1 pixel sur
 * [stepFor] dans chaque direction, pas de ligne respecté) dans un tampon préalloué ; l'image est
 * ensuite remise au puits enveloppé, inchangée. Fil des images : aucune attente (verrou bref de
 * publication), aucune allocation. Le fil de l'interface convertit le dernier tampon publié en
 * niveaux de gris dans une Bitmap réutilisée, tournée de [rotationFor] degrés.
 */
class PreviewSink(
    private val inner: SensorFrameSink,
    plan: CapturePlan,
    private val intervalMs: Long = 150,
    targetWidth: Int = 240,
    /** Seule source copiée (null : toutes) : coût de l'aperçu égal d'une configuration à l'autre. */
    only: Int? = null,
) : SensorFrameSink {
    private class Slot(val w: Int, val h: Int, val step: Int) {
        val cols = (w + step - 1) / step
        val rows = (h + step - 1) / step
        val back = ByteArray(cols * rows)
        val front = ByteArray(cols * rows)
        /** Une rangée du plan Y lue d'un bloc (agrandie une seule fois si le pas de ligne l'exige). */
        var row = ByteArray(w * 2)
        val hist = IntArray(256)
        val lut = IntArray(256)
        @Volatile var lastCopyMs = 0L
        var seq = 0L
        var renderedSeq = -1L
        var bitmap: Bitmap? = null
        var pixels: IntArray? = null
        var bitmapRotation = -1
    }

    private val slots = arrayOfNulls<Slot>(8)

    /** Temps passé à copier sur les fils des images (ns) et images copiées : coût de l'aperçu. */
    val copyNs = AtomicLong()
    val copies = AtomicLong()

    /** Temps de conversion en Bitmap sur le fil de l'interface (ns) et vignettes réellement redessinées. */
    val renderNs = AtomicLong()
    val renders = AtomicLong()

    init {
        for (sp in plan.streams) {
            if (only != null && sp.source != only) continue
            val step = stepFor(sp.size.width, targetWidth)
            slots[sp.source] = Slot(sp.size.width, sp.size.height, step)
        }
    }

    /** La source a-t-elle une vignette ? */
    fun has(source: Int): Boolean = slots.getOrNull(source) != null

    override fun onFrame(
        source: Int,
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        timestampNs: Long,
        sensorTimestampNs: Long,
        exposureNs: Long,
        iso: Int,
        skewNs: Long,
        captureNumber: Long,
        generation: Int,
    ): Int {
        val slot = if (source in slots.indices) slots[source] else null
        if (slot != null && width == slot.w && height == slot.h) {
            val now = System.nanoTime() / 1_000_000
            if (now - slot.lastCopyMs >= intervalMs) {
                slot.lastCopyMs = now
                val t0 = System.nanoTime()
                val need = (slot.cols - 1) * slot.step * pixelStride + 1
                if (slot.row.size < need) slot.row = ByteArray(need) // une fois, au premier pas de ligne inattendu
                if (subsampleRows(yPlane, rowStride, pixelStride, slot.step, slot.cols, slot.rows, slot.row, slot.back)) {
                    synchronized(slot) {
                        System.arraycopy(slot.back, 0, slot.front, 0, slot.back.size)
                        slot.seq++
                    }
                    copies.incrementAndGet()
                }
                copyNs.addAndGet(System.nanoTime() - t0)
            }
        }
        return inner.onFrame(source, yPlane, width, height, rowStride, pixelStride, timestampNs, sensorTimestampNs, exposureNs, iso, skewNs, captureNumber, generation)
    }

    override fun onSourcesConfigured(generation: Int, sources: List<SourceDescriptor>) = inner.onSourcesConfigured(generation, sources)

    override fun onCrop(source: Int, cropLeft: Int, cropTop: Int, cropRight: Int, cropBottom: Int) =
        inner.onCrop(source, cropLeft, cropTop, cropRight, cropBottom)

    /**
     * Bitmap de la source (fil de l'interface), tournée de [rotationDeg] ; null avant la première
     * image. La même Bitmap est réutilisée (réallouée seulement si la rotation change).
     */
    fun render(source: Int, rotationDeg: Int): Bitmap? {
        val slot = slots.getOrNull(source) ?: return null
        val t0 = System.nanoTime()
        val rot = ((rotationDeg % 360) + 360) % 360
        val (bw, bh) = if (rot == 90 || rot == 270) slot.rows to slot.cols else slot.cols to slot.rows
        if (slot.bitmap == null || slot.bitmapRotation != rot) {
            slot.bitmap = createBitmap(bw, bh, Bitmap.Config.ARGB_8888)
            slot.pixels = IntArray(bw * bh)
            slot.bitmapRotation = rot
            slot.renderedSeq = -1
        }
        val px = slot.pixels!!
        synchronized(slot) {
            if (slot.seq == 0L) return null
            if (slot.seq == slot.renderedSeq) return slot.bitmap
            stretchLut(slot.front, slot.hist, slot.lut)
            toGrayRotated(slot.front, slot.cols, slot.rows, rot, px, slot.lut)
            slot.renderedSeq = slot.seq
        }
        slot.bitmap!!.setPixels(px, 0, bw, 0, 0, bw, bh)
        renders.incrementAndGet()
        renderNs.addAndGet(System.nanoTime() - t0)
        return slot.bitmap
    }

    companion object {
        /** Pas d'échantillonnage : vignette d'environ [targetWidth] pixels de large. */
        fun stepFor(width: Int, targetWidth: Int): Int = (width / targetWidth.coerceAtLeast(1)).coerceAtLeast(1)

        /**
         * Copie 1 pixel sur [step] du plan Y (ligne `y·step`, colonne `x·step`, octet
         * `ligne·rowStride + colonne·pixelStride`) dans [out] (`cols × rows`). Faux si le tampon est
         * trop court (rien n'est publié).
         */
        fun subsample(y: ByteBuffer, rowStride: Int, pixelStride: Int, step: Int, cols: Int, rows: Int, out: ByteArray): Boolean {
            val lim = y.limit().toLong()
            val last = (rows - 1).toLong() * step * rowStride + (cols - 1).toLong() * step * pixelStride
            if (last >= lim || rowStride <= 0 || pixelStride <= 0) return false
            var o = 0
            for (r in 0 until rows) {
                val base = r * step * rowStride
                for (c in 0 until cols) {
                    out[o++] = y.get(base + c * step * pixelStride)
                }
            }
            return true
        }

        /**
         * Copie sous-échantillonnée PAR RANGÉES : une rangée sur [step] est lue d'un bloc dans [row]
         * (lecture relative du tampon direct, position remise à 0 ensuite), puis un pixel sur [step]
         * en est tiré. Beaucoup moins cher que des lectures octet par octet dans le ByteBuffer.
         */
        fun subsampleRows(y: ByteBuffer, rowStride: Int, pixelStride: Int, step: Int, cols: Int, rows: Int, row: ByteArray, out: ByteArray): Boolean {
            if (rowStride <= 0 || pixelStride <= 0) return false
            val len = (cols - 1) * step * pixelStride + 1
            val lim = y.limit()
            if ((rows - 1).toLong() * step * rowStride + len > lim || len > row.size) return false
            val pos = y.position()
            try {
                var o = 0
                for (r in 0 until rows) {
                    y.position(r * step * rowStride)
                    y.get(row, 0, len)
                    var i = 0
                    val inc = step * pixelStride
                    for (c in 0 until cols) {
                        out[o++] = row[i]
                        i += inc
                    }
                }
            } finally {
                y.position(pos)
            }
            return true
        }

        /**
         * Étirement du contraste de l'APERÇU seulement (les images soumises au décodage ne sont pas
         * touchées) : bornes aux centiles 1 et 99 de la vignette, table [lut] (valeur ARGB par niveau).
         * Utile quand la pose courte rend l'image sombre (luminance moyenne 11,7 mesurée).
         */
        fun stretchLut(src: ByteArray, hist: IntArray, lut: IntArray) {
            hist.fill(0)
            for (b in src) hist[b.toInt() and 0xff]++
            val n = src.size
            var lo = 0
            var acc = 0
            while (lo < 255 && acc + hist[lo] <= n / 100) { acc += hist[lo]; lo++ }
            var hi = 255
            acc = 0
            while (hi > 0 && acc + hist[hi] <= n / 100) { acc += hist[hi]; hi-- }
            if (hi <= lo) {
                if (lo >= 255) lo = 254
                hi = lo + 1
            }
            val span = (hi - lo).coerceAtLeast(1)
            for (v in 0 until 256) {
                val g = ((v - lo) * 255 / span).coerceIn(0, 255)
                lut[v] = (0xff shl 24) or (g shl 16) or (g shl 8) or g
            }
        }

        /** Niveaux de gris ARGB ([lut] : table d'étirement, sinon identité), tournés de [rot] (0, 90, 180, 270, sens horaire). */
        fun toGrayRotated(src: ByteArray, cols: Int, rows: Int, rot: Int, out: IntArray, lut: IntArray? = null) {
            val bw = if (rot == 90 || rot == 270) rows else cols
            for (r in 0 until rows) {
                for (c in 0 until cols) {
                    val v = src[r * cols + c].toInt() and 0xff
                    val argb = if (lut != null) lut[v] else (0xff shl 24) or (v shl 16) or (v shl 8) or v
                    val x = when (rot) {
                        90 -> rows - 1 - r
                        180 -> cols - 1 - c
                        270 -> r
                        else -> c
                    }
                    val yy = when (rot) {
                        90 -> c
                        180 -> rows - 1 - r
                        270 -> cols - 1 - c
                        else -> r
                    }
                    out[yy * bw + x] = argb
                }
            }
        }

        /**
         * Rotation d'affichage d'une caméra arrière : (orientation du capteur − rotation de l'écran)
         * mod 360, plus [extra] (vq_rotation) si l'image n'est pas droite.
         */
        fun rotationFor(sensorOrientation: Int?, displayRotationDeg: Int, extra: Int): Int =
            (((sensorOrientation ?: 0) - displayRotationDeg + extra) % 360 + 360) % 360
    }
}
