package com.vorqalux.receiver

import com.vorqalux.receiver.ui.OverlayGeometry
import com.vorqalux.receiver.ui.Pt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class OverlayGeometryTest {
    private fun near(e: Pt, a: Pt, eps: Double = 1e-6) {
        assertEquals("x", e.x, a.x, eps)
        assertEquals("y", e.y, a.y, eps)
    }

    @Test
    fun imageRotationBackAndFront() {
        // Capteur arrière à 90° (cas usuel d'un téléphone), affichage portrait : rotation 90°.
        assertEquals(90, OverlayGeometry.imageRotation(90, 0, false))
        // Paysage (ROTATION_90) : image déjà droite.
        assertEquals(0, OverlayGeometry.imageRotation(90, 90, false))
        assertEquals(180, OverlayGeometry.imageRotation(90, 270, false))
        // Caméra avant (capteur 270°).
        assertEquals(270, OverlayGeometry.imageRotation(270, 0, true))
        assertEquals(0, OverlayGeometry.imageRotation(270, 90, true))
    }

    /** Cadre de visée : taille de l'image entière dans la zone d'aperçu, bandes noires déduites. */
    @Test
    fun fittedSizeIsTheWholeImageInsideTheView() {
        // Portrait, capteur à 90° : l'aperçu 1920 × 1080 s'affiche en 9:16 ; zone plus large que
        // l'image : bandes à gauche et à droite.
        val (w1, h1) = OverlayGeometry.fittedSize(1920.0, 1080.0, 90, 0, 400.0, 500.0)
        assertEquals(281.25, w1, 1e-9)
        assertEquals(500.0, h1, 1e-9)
        // Paysage (ROTATION_90) : image 16:9 ; zone plus haute que l'image : bandes en haut et en bas.
        val (w2, h2) = OverlayGeometry.fittedSize(1920.0, 1080.0, 90, 90, 800.0, 600.0)
        assertEquals(800.0, w2, 1e-9)
        assertEquals(450.0, h2, 1e-9)
        // Paysage inversé : même taille.
        assertEquals(w2 to h2, OverlayGeometry.fittedSize(1920.0, 1080.0, 90, 270, 800.0, 600.0))
        // Zone exactement au rapport de l'image : elle est remplie.
        assertEquals(360.0 to 640.0, OverlayGeometry.fittedSize(1920.0, 1080.0, 90, 0, 360.0, 640.0))
    }

    /** Même formule que `to_display` de crates/phy/src/demod.rs. */
    @Test
    fun toDisplayMatchesVqPhy() {
        val w = 1920.0
        val h = 1080.0
        val p = Pt(100.0, 50.0)
        near(Pt(h - 50.0, 100.0), OverlayGeometry.toDisplay(p, w, h, 90, false))
        near(Pt(w - 100.0, h - 50.0), OverlayGeometry.toDisplay(p, w, h, 180, false))
        near(Pt(50.0, w - 100.0), OverlayGeometry.toDisplay(p, w, h, 270, false))
        near(p, OverlayGeometry.toDisplay(p, w, h, 0, false))
        // Miroir après rotation (largeur d'affichage h à 90°).
        near(Pt(h - (h - 50.0), 100.0), OverlayGeometry.toDisplay(p, w, h, 90, true))
    }

    @Test
    fun fromDisplayInvertsToDisplay() {
        val w = 1280.0
        val h = 720.0
        for (rot in listOf(0, 90, 180, 270)) for (mirror in listOf(false, true)) {
            val p = Pt(321.5, 77.25)
            val d = OverlayGeometry.toDisplay(p, w, h, rot, mirror)
            near(p, OverlayGeometry.fromDisplay(d, w, h, rot, mirror))
        }
    }

    @Test
    fun centerCropMapsCentersAndCorners() {
        // Image 1920×1080 tournée de 90° → 1080×1920 ; vue 1080×2000 : échelle max(1, 1,0417).
        val v = OverlayGeometry.imageToView(Pt(960.0, 540.0), 1920.0, 1080.0, 90, false, 1080.0, 2000.0)
        near(Pt(540.0, 1000.0), v)
        // Paysage sans rotation, vue de même rapport : correspondance exacte à l'échelle.
        val c = OverlayGeometry.imageToView(Pt(0.0, 0.0), 1920.0, 1080.0, 0, false, 960.0, 540.0)
        near(Pt(0.0, 0.0), c)
        val d = OverlayGeometry.imageToView(Pt(1920.0, 1080.0), 1920.0, 1080.0, 0, false, 960.0, 540.0)
        near(Pt(960.0, 540.0), d)
    }

    @Test
    fun viewToImageInvertsImageToView() {
        for (rot in listOf(0, 90, 180, 270)) for (mirror in listOf(false, true)) {
            val p = Pt(1500.0, 200.0)
            val v = OverlayGeometry.imageToView(p, 1920.0, 1080.0, rot, mirror, 1080.0, 2340.0)
            near(p, OverlayGeometry.viewToImage(v, 1920.0, 1080.0, rot, mirror, 1080.0, 2340.0), 1e-6)
        }
    }

    @Test
    fun quadToViewRejectsMalformedInput() {
        assertNull(OverlayGeometry.quadToView(null, 1920, 1080, 0, false, 100.0, 100.0))
        assertNull(OverlayGeometry.quadToView(listOf(listOf(1.0, 2.0)), 1920, 1080, 0, false, 100.0, 100.0))
        assertNull(OverlayGeometry.quadToView(List(4) { listOf(1.0, Double.NaN) }, 1920, 1080, 0, false, 100.0, 100.0))
        assertNull(OverlayGeometry.quadToView(List(4) { listOf(1.0, 2.0) }, null, 1080, 0, false, 100.0, 100.0))
        val q = OverlayGeometry.quadToView(
            listOf(listOf(0.0, 0.0), listOf(1920.0, 0.0), listOf(1920.0, 1080.0), listOf(0.0, 1080.0)),
            1920, 1080, 0, false, 1920.0, 1080.0,
        )!!
        near(Pt(1920.0, 1080.0), q[2])
    }

    /**
     * L'aperçu TextureView (flux redressé pour l'orientation naturelle puis étiré à la vue, puis
     * notre matrice) doit coïncider avec la projection du quadrilatère, pour toute rotation
     * d'affichage et toute forme de vue (caméra arrière, capteur à 90° ou 270°).
     */
    @Test
    fun textureTransformAgreesWithOverlay() {
        val bw = 1920.0
        val bh = 1080.0
        for (sensor in listOf(90, 270)) for (disp in listOf(0, 90, 180, 270)) {
            for ((vw, vh) in listOf(1080.0 to 1600.0, 2200.0 to 1000.0, 700.0 to 700.0)) {
                val t = OverlayGeometry.textureTransform(bw, bh, sensor, disp, vw, vh)
                val (nw, nh) = OverlayGeometry.displayDims(bw, bh, sensor)
                val rot = OverlayGeometry.imageRotation(sensor, disp, false)
                for (p in listOf(Pt(0.0, 0.0), Pt(1919.0, 3.0), Pt(700.0, 1000.0), Pt(1500.0, 100.0))) {
                    // Contenu redressé (orientation naturelle) étiré à la vue.
                    val nat = OverlayGeometry.toDisplay(p, bw, bh, sensor, false)
                    val stretched = Pt(nat.x * vw / nw, nat.y * vh / nh)
                    val shown = t.apply(stretched, vw, vh)
                    val overlay = OverlayGeometry.imageToView(p, bw, bh, rot, false, vw, vh)
                    near(overlay, shown, 1e-6)
                }
            }
        }
    }
}
