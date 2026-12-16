package com.vorqalux.receiver.ui

import kotlin.math.max

/** Point 2D en double précision (géométrie pure, testable sur JVM). */
data class Pt(val x: Double, val y: Double)

/**
 * Géométrie de l'aperçu et du quadrilatère superposé.
 *
 * Conventions :
 * - Le plan Y (ImageReader) est dans l'orientation du capteur, dimensions (w, h).
 * - `rotationDeg` = rotation HORAIRE à appliquer à ce plan pour l'afficher droit sur l'écran
 *   courant : caméra arrière (orientation capteur − rotation d'affichage), caméra avant
 *   (orientation capteur + rotation d'affichage), modulo 360. C'est la valeur passée à
 *   nativeProcessFrame ; la rotation est identique à `to_display` de vq-phy (sans miroir).
 * - Caméra avant : l'aperçu est en miroir horizontal APRÈS rotation.
 * - L'aperçu remplit la vue en « recadrage centré » (center-crop), sans déformation.
 */
object OverlayGeometry {

    /** Rotation horaire de l'image capteur pour un affichage droit. */
    fun imageRotation(sensorOrientationDeg: Int, displayRotationDeg: Int, frontFacing: Boolean): Int {
        val r = if (frontFacing) sensorOrientationDeg + displayRotationDeg else sensorOrientationDeg - displayRotationDeg
        return ((r % 360) + 360) % 360
    }

    /** Dimensions de l'image après rotation d'affichage. */
    fun displayDims(w: Double, h: Double, rotationDeg: Int): Pair<Double, Double> =
        if (rotationDeg == 90 || rotationDeg == 270) h to w else w to h

    /** Point du plan capteur (w × h) vers le repère d'affichage (rotation horaire, puis miroir). */
    fun toDisplay(p: Pt, w: Double, h: Double, rotationDeg: Int, mirror: Boolean): Pt {
        val r = when (rotationDeg) {
            90 -> Pt(h - p.y, p.x)
            180 -> Pt(w - p.x, h - p.y)
            270 -> Pt(p.y, w - p.x)
            else -> p
        }
        val dw = displayDims(w, h, rotationDeg).first
        return if (mirror) Pt(dw - r.x, r.y) else r
    }

    /** Inverse de [toDisplay]. */
    fun fromDisplay(d: Pt, w: Double, h: Double, rotationDeg: Int, mirror: Boolean): Pt {
        val dw = displayDims(w, h, rotationDeg).first
        val r = if (mirror) Pt(dw - d.x, d.y) else d
        return when (rotationDeg) {
            90 -> Pt(r.y, h - r.x)
            180 -> Pt(w - r.x, h - r.y)
            270 -> Pt(w - r.y, r.x)
            else -> r
        }
    }

    /** Facteur d'échelle du recadrage centré d'un contenu (cw × ch) dans une vue (vw × vh). */
    fun cropScale(cw: Double, ch: Double, vw: Double, vh: Double): Double = max(vw / cw, vh / ch)

    /** Point du plan capteur vers les coordonnées de la vue d'aperçu (pixels de la vue). */
    fun imageToView(
        p: Pt,
        imageW: Double,
        imageH: Double,
        rotationDeg: Int,
        mirror: Boolean,
        viewW: Double,
        viewH: Double,
    ): Pt {
        val d = toDisplay(p, imageW, imageH, rotationDeg, mirror)
        val (dw, dh) = displayDims(imageW, imageH, rotationDeg)
        val s = cropScale(dw, dh, viewW, viewH)
        return Pt((d.x - dw / 2) * s + viewW / 2, (d.y - dh / 2) * s + viewH / 2)
    }

    /** Point de la vue vers le plan capteur (toucher pour faire le point). */
    fun viewToImage(
        v: Pt,
        imageW: Double,
        imageH: Double,
        rotationDeg: Int,
        mirror: Boolean,
        viewW: Double,
        viewH: Double,
    ): Pt {
        val (dw, dh) = displayDims(imageW, imageH, rotationDeg)
        val s = cropScale(dw, dh, viewW, viewH)
        val d = Pt((v.x - viewW / 2) / s + dw / 2, (v.y - viewH / 2) / s + dh / 2)
        return fromDisplay(d, imageW, imageH, rotationDeg, mirror)
    }

    /** Quadrilatère du natif (`screen.quad`, 4 × [x, y]) vers la vue ; null si mal formé. */
    fun quadToView(
        quad: List<List<Double>>?,
        imageW: Int?,
        imageH: Int?,
        rotationDeg: Int,
        mirror: Boolean,
        viewW: Double,
        viewH: Double,
    ): List<Pt>? {
        if (quad == null || quad.size != 4 || imageW == null || imageH == null || imageW <= 0 || imageH <= 0) return null
        if (quad.any { it.size != 2 || it.any { c -> c.isNaN() || c.isInfinite() } }) return null
        return quad.map {
            imageToView(Pt(it[0], it[1]), imageW.toDouble(), imageH.toDouble(), rotationDeg, mirror, viewW, viewH)
        }
    }

    /**
     * Taille occupée dans une vue par l'image d'aperçu montrée ENTIÈRE (rien de rogné, bandes
     * noires possibles), centrée : mêmes entrées que [textureTransform]. Sert à dessiner le cadre
     * de visée sur l'image elle-même et non sur la zone d'aperçu.
     */
    fun fittedSize(
        bufferW: Double,
        bufferH: Double,
        sensorOrientationDeg: Int,
        displayRotationDeg: Int,
        viewW: Double,
        viewH: Double,
    ): Pair<Double, Double> {
        val (nw, nh) = displayDims(bufferW, bufferH, ((sensorOrientationDeg % 360) + 360) % 360)
        val (rw, rh) = displayDims(nw, nh, ((-displayRotationDeg % 360) + 360) % 360)
        val fit = minOf(viewW / rw, viewH / rh)
        return rw * fit to rh * fit
    }

    /**
     * Transformation à appliquer à une TextureView (en plus de celle de la SurfaceTexture, qui
     * redresse déjà le flux pour l'orientation NATURELLE de l'appareil et l'étire à la vue).
     * Rend (sx, sy, angle, s) : 1) mise à l'échelle (sx, sy) autour du centre pour retrouver le
     * rapport d'aspect du flux, 2) rotation de `angle` degrés (sens horaire) autour du centre,
     * 3) mise à l'échelle uniforme `s` (recadrage centré).
     *
     * @param bufferW largeur du flux d'aperçu (orientation capteur).
     * @param sensorOrientationDeg orientation du capteur (0/90/180/270).
     * @param displayRotationDeg rotation courante de l'affichage (Surface.ROTATION_* en degrés).
     */
    fun textureTransform(
        bufferW: Double,
        bufferH: Double,
        sensorOrientationDeg: Int,
        displayRotationDeg: Int,
        viewW: Double,
        viewH: Double,
    ): TextureTransform {
        // Contenu redressé pour l'orientation naturelle (portrait d'un téléphone).
        val (nw, nh) = displayDims(bufferW, bufferH, ((sensorOrientationDeg % 360) + 360) % 360)
        val sx = nw / viewW
        val sy = nh / viewH
        val angle = ((-displayRotationDeg % 360) + 360) % 360
        val (rw, rh) = displayDims(nw, nh, angle)
        val s = cropScale(rw, rh, viewW, viewH)
        return TextureTransform(sx, sy, angle.toFloat(), s)
    }
}

/** Paramètres de [OverlayGeometry.textureTransform]. */
data class TextureTransform(val sx: Double, val sy: Double, val angleDeg: Float, val scale: Double) {
    /** Applique la transformation à un point de la vue (mêmes étapes que android.graphics.Matrix). */
    fun apply(p: Pt, viewW: Double, viewH: Double): Pt {
        val cx = viewW / 2
        val cy = viewH / 2
        var x = (p.x - cx) * sx
        var y = (p.y - cy) * sy
        val rad = Math.toRadians(angleDeg.toDouble())
        val c = Math.cos(rad)
        val s0 = Math.sin(rad)
        val rx = x * c - y * s0
        val ry = x * s0 + y * c
        x = rx * scale
        y = ry * scale
        return Pt(x + cx, y + cy)
    }
}
