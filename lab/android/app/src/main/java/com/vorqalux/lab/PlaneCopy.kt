package com.vorqalux.lab

import java.nio.ByteBuffer
import kotlin.math.abs

/**
 * Copie des plans YUV_420_888 d'une Image vers les tampons réutilisés d'une rafale, sans
 * bourrage de ligne. Fonctions pures sur ByteBuffer (testées en JVM) ; elles ne modifient ni la
 * position ni la limite des tampons source (copies par `duplicate()`).
 */
object PlaneCopy {
    /**
     * Copie le plan Y (w×h) dans [dst] à partir de sa position courante (avance de w×h octets).
     * [rowTmp] : tableau de travail d'au moins `w` octets (utilisé seulement si pixelStride ≠ 1).
     */
    fun copyLuma(src: ByteBuffer, rowStride: Int, pixelStride: Int, width: Int, height: Int, dst: ByteBuffer, rowTmp: ByteArray) {
        require(dst.remaining() >= width.toLong() * height) { "tampon destination trop petit" }
        val s = src.duplicate()
        val base = s.position()
        if (pixelStride == 1 && rowStride == width && s.remaining() >= width * height) {
            s.limit(base + width * height)
            dst.put(s)
            return
        }
        if (pixelStride == 1) {
            for (r in 0 until height) {
                val p = base + r * rowStride
                s.limit(p + width)
                s.position(p)
                dst.put(s)
                s.limit(s.capacity())
            }
            return
        }
        // Cas rare (pixelStride > 1 sur Y) : collecte octet par octet.
        for (r in 0 until height) {
            val p = base + r * rowStride
            for (c in 0 until width) rowTmp[c] = s.get(p + c * pixelStride)
            dst.put(rowTmp, 0, width)
        }
    }

    /**
     * Écrit les plans U et V (cw×ch chacun) entrelacés U,V,U,V… ligne après ligne dans [dst]
     * (avance de cw×ch×2 octets). Gère pixelStride 1 (I420) et 2 (NV12/NV21) ; la dernière
     * ligne d'un plan peut être plus courte que rowStride (et finir sans l'octet entrelacé).
     * [uRow], [vRow] : au moins `rowStride` octets ; [outRow] : au moins 2×cw octets.
     */
    fun interleaveChroma(
        u: ByteBuffer, uRowStride: Int, uPixelStride: Int,
        v: ByteBuffer, vRowStride: Int, vPixelStride: Int,
        cw: Int, ch: Int, dst: ByteBuffer,
        uRow: ByteArray, vRow: ByteArray, outRow: ByteArray,
    ) {
        require(dst.remaining() >= cw.toLong() * ch * 2) { "tampon destination trop petit" }
        val us = u.duplicate()
        val vs = v.duplicate()
        val ub = us.position()
        val vb = vs.position()
        val uLen = (cw - 1) * uPixelStride + 1
        val vLen = (cw - 1) * vPixelStride + 1
        for (r in 0 until ch) {
            us.position(ub + r * uRowStride)
            us.get(uRow, 0, uLen)
            vs.position(vb + r * vRowStride)
            vs.get(vRow, 0, vLen)
            var i = 0
            var o = 0
            var pu = 0
            var pv = 0
            while (i < cw) {
                outRow[o] = uRow[pu]
                outRow[o + 1] = vRow[pv]
                o += 2
                pu += uPixelStride
                pv += vPixelStride
                i++
            }
            dst.put(outRow, 0, 2 * cw)
        }
    }
}

/** Mesures rapides sur le plan Y pour l'aide au cadrage (aucun décodage). */
object ImageMath {
    /** Luminance moyenne et netteté sur la moitié centrale de l'image. */
    data class Sample(val meanLuma: Double, val sharpness: Double)

    /**
     * Netteté : moyenne de |I(x+s,y) − I(x,y)| + |I(x,y+s) − I(x,y)| sur une grille de pas `step`
     * dans le rectangle central (moitié de la largeur et de la hauteur). Plus c'est grand, plus
     * l'image a de contours francs (comparatif, sans unité : à maximiser en déplaçant le point).
     */
    fun sample(buf: ByteBuffer, width: Int, height: Int, rowStride: Int, pixelStride: Int, step: Int = 4): Sample {
        val base = buf.position()
        val x0 = width / 4
        val x1 = width * 3 / 4 - step
        val y0 = height / 4
        val y1 = height * 3 / 4 - step
        var sum = 0L
        var grad = 0L
        var n = 0L
        var y = y0
        while (y < y1) {
            val row = base + y * rowStride
            var x = x0
            while (x < x1) {
                val p = row + x * pixelStride
                val c = buf.get(p).toInt() and 0xff
                val r = buf.get(p + step * pixelStride).toInt() and 0xff
                val d = buf.get(p + step * rowStride).toInt() and 0xff
                sum += c
                grad += abs(r - c) + abs(d - c)
                n++
                x += step
            }
            y += step
        }
        if (n == 0L) return Sample(Double.NaN, Double.NaN)
        return Sample(sum.toDouble() / n, grad.toDouble() / n)
    }
}
