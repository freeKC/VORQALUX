package com.vorqalux.receiver

import com.vorqalux.receiver.camera.CamConst
import com.vorqalux.receiver.camera.CapPhase
import com.vorqalux.receiver.camera.ExposureCapController
import com.vorqalux.receiver.camera.ExposurePlan
import com.vorqalux.receiver.camera.LockPolicy
import com.vorqalux.receiver.camera.LumaMeter
import com.vorqalux.receiver.core.Snapshot
import com.vorqalux.receiver.engine.FrameDumps
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files
import java.util.Calendar
import java.util.TimeZone

/** Plafonnement de pose, mesure de luminance, enregistreur d'images, JSON natifs réels. */
class DiagnosticsLogicTest {
    /** Galaxy S24+ (caméra arrière 0) : pose 85 µs à 100 ms ; plage ISO de test. */
    private val s24Exposure = 85_000L to 100_000_000L
    private val iso = 50 to 3200

    private fun controller(cap: Long = 8_333_333L) = ExposureCapController(cap, s24Exposure, iso)

    /** Bascule après [n] résultats convergés à t = 0..n-1 ms ; rend le plan appliqué. */
    private fun switched(c: ExposureCapController, exposureNs: Long, iso: Int, n: Int = 10): ExposurePlan? {
        var p: ExposurePlan? = null
        for (i in 0 until n) p = c.onAutoResult(i.toLong(), CamConst.AE_STATE_CONVERGED, exposureNs, iso) ?: p
        return p
    }

    /** Fournit [luma] pendant une période complète à partir de [t] ; rend (instant suivant, plan). */
    private fun period(c: ExposureCapController, t: Long, luma: Double): Pair<Long, ExposurePlan?> {
        c.onLuma(t, luma)
        val p = c.onLuma(t + 600, luma)
        return (t + 700) to p
    }

    @Test
    fun capWaitsForConvergedAeThenKeepsBrightnessWithShorterExposure() {
        val c = controller()
        assertEquals(CapPhase.METERING, c.phase)
        c.onLuma(0, 120.0)
        // Pas de bascule avant convergence et 10 résultats.
        for (i in 0 until 9) assertNull(c.onAutoResult(i * 33L, CamConst.AE_STATE_CONVERGED, 20_000_000, 100))
        assertNull(c.onAutoResult(300, CamConst.AE_STATE_SEARCHING, 20_000_000, 100))
        // Mesure de l'essai 2 : 20 ms ; à ISO 100 -> 1/120 s exige ISO 240 (même gain).
        val p = c.onAutoResult(333, CamConst.AE_STATE_CONVERGED, 20_000_000, 100)
        assertEquals(ExposurePlan(8_333_333, 240), p)
        assertEquals(CapPhase.CAPPED, c.phase)
        assertEquals(20_000_000L, c.aeExposureNs)
        assertEquals(100, c.aeIso)
        // La luminance de la mesure ne sert pas de cible : elle est prise après la bascule.
        assertNull(c.targetLuma)
        assertFalse(c.isoLimited)
        // Plus d'autre bascule.
        assertNull(c.onAutoResult(400, CamConst.AE_STATE_CONVERGED, 8_333_333, 240))
    }

    /**
     * Cas réel (essai B du 2 décembre 2026, PGM relus) : pendant la mesure, la luminance monte
     * de 75 à 112 (rampe de convergence de l'AE) ; à gain égal après la bascule, elle reste à 112.
     * La cible doit être la luminosité de l'AE convergée (≈ 112), pas la moyenne de la rampe, et
     * aucun réajustement ne doit avoir lieu à luminance stable.
     */
    @Test
    fun capTargetIgnoresAeConvergenceRampAndStaysStill() {
        val c = controller()
        val ramp = listOf(75.5, 80.0, 86.0, 92.0, 97.0, 100.4, 104.0, 108.1, 111.0, 112.4)
        var t = 0L
        for (l in ramp) {
            c.onLuma(t, l)
            assertNull(c.onAutoResult(t, CamConst.AE_STATE_SEARCHING, 19_990_000, 702))
            t += 100
        }
        assertNotNull(c.onAutoResult(t, CamConst.AE_STATE_CONVERGED, 19_990_000, 702))
        assertEquals(CapPhase.CAPPED, c.phase)
        // Après la bascule, à gain égal : 112 ± 0,3 (mesures réelles 112,0 à 112,5).
        repeat(60) {
            t += 100
            assertNull("aucun réajustement à luminance stable (t = $t)", c.onLuma(t, 112.2 + if (it % 2 == 0) 0.3 else -0.3))
        }
        assertEquals(112.2, c.targetLuma!!, 0.5)
        assertEquals(0, c.adjustments)
    }

    @Test
    fun capReferenceSkipsSettleTimeAfterSwitch() {
        val c = controller()
        switched(c, 16_666_667, 100)
        assertNull(c.targetLuma)
        // Images encore à l'ancien réglage, traitées juste après la bascule : écartées.
        assertNull(c.onLuma(100, 30.0))
        assertNull(c.onLuma(400, 30.0))
        // Première période complète après 500 ms : la référence.
        assertNull(c.onLuma(600, 80.0))
        assertNull(c.onLuma(1_100, 80.0))
        assertEquals(80.0, c.targetLuma!!, 1e-9)
        assertEquals(0, c.adjustments)
    }

    @Test
    fun capKeepsAeExposureWhenAlreadyShortAndMarksIsoLimits() {
        val c = controller()
        for (i in 0 until 9) c.onAutoResult(i.toLong(), CamConst.AE_STATE_CONVERGED, 4_000_000, 50)
        // Scène claire : 4 ms à ISO 50 sous le plafond -> inchangé.
        assertEquals(ExposurePlan(4_000_000, 50), c.onAutoResult(10, CamConst.AE_STATE_LOCKED, 4_000_000, 50))
        assertFalse(c.isoLimited)
        // Scène très sombre : gain hors plage ISO -> ISO max, signalé.
        val p = c.planFor(100_000_000.0 * 3200)
        assertEquals(ExposurePlan(8_333_333, 3200), p)
        assertTrue(c.isoLimited)
        // Plafond hors plage annoncée : borné à la plage.
        assertEquals(1_000_000L, ExposureCapController(10_000_000L, 85_000L to 1_000_000L, iso).capNs)
    }

    @Test
    fun capTimesOutOnLastAeMeasureOrDegradesWithoutMetadata() {
        val c = controller()
        assertNull(c.onAutoResult(0, CamConst.AE_STATE_SEARCHING, 33_000_000, 400))
        val p = c.onAutoResult(3_000, CamConst.AE_STATE_SEARCHING, 33_000_000, 400)
        assertEquals(ExposurePlan(8_333_333, 1584), p)
        assertNotNull(c.note)
        val d = controller()
        d.onAutoResult(0, CamConst.AE_STATE_SEARCHING, null, null)
        assertNull(d.onAutoResult(3_000, CamConst.AE_STATE_SEARCHING, null, null))
        assertEquals(CapPhase.UNSUPPORTED, d.phase)
        assertNull(d.plan)
    }

    @Test
    fun capRegulatesOnMeasuredLumaWithDeadbandAndBoundedSteps() {
        val c = controller()
        switched(c, 8_000_000, 100)
        // Pose allongée jusqu'au plafond pour l'ISO le plus bas : 8 ms × 100 = 8,33 ms × 96.
        assertEquals(ExposurePlan(8_333_333, 96), c.plan)
        var t = period(c, 600, 100.0).first
        assertEquals(100.0, c.targetLuma!!, 1e-9)
        // Luminance dans la zone morte (±10 %) : aucun changement.
        period(c, t, 95.0).let { t = it.first; assertNull(it.second) }
        // Image deux fois plus sombre pendant une période : gain ×2, pose plafonnée, ISO relevé.
        period(c, t, 50.0).let { t = it.first; assertEquals(ExposurePlan(8_333_333, 192), it.second) }
        assertEquals(1, c.adjustments)
        // Noir complet : pas borné à ×2.
        period(c, t, 0.0).let { t = it.first; assertEquals(ExposurePlan(8_333_333, 384), it.second) }
        // Image saturée : pas borné à ÷2.
        period(c, t, 255.0).let { assertEquals(ExposurePlan(8_333_333, 192), it.second) }
        assertTrue(c.plan!!.exposureNs <= c.capNs)
    }

    /**
     * Écran émetteur accroché et stable (équivalent du verrou AE) : la régulation est figée,
     * même si la luminance moyenne change (reflet, objet dans le champ) ; elle reprend ensuite.
     */
    @Test
    fun capRegulationFrozenWhileScreenHeld() {
        val c = controller()
        switched(c, 8_000_000, 100)
        var t = period(c, 600, 100.0).first
        assertEquals(100.0, c.targetLuma!!, 1e-9)
        c.setHold(true)
        repeat(10) {
            val r = period(c, t, 50.0)
            assertNull("figée", r.second)
            t = r.first
        }
        assertEquals(0, c.adjustments)
        assertTrue(c.status().hold)
        c.setHold(false)
        assertEquals(ExposurePlan(8_333_333, 192), period(c, t, 50.0).second)
        assertEquals(1, c.adjustments)
        // Figée avant la référence : la référence est quand même mesurée (elle ne change rien).
        val d = controller()
        switched(d, 8_000_000, 100)
        d.setHold(true)
        period(d, 600, 70.0)
        assertEquals(70.0, d.targetLuma!!, 1e-9)
    }

    @Test
    fun lockPolicyHoldsExposureWhileScreenLockedEvenWithoutAe() {
        val p = LockPolicy(aeLockAvailable = true, awbLockAvailable = false, afLockAvailable = false)
        // Pose plafonnée : AE OFF (autoExposure = false), aucun verrou AE, mais exposition figée.
        p.update(0, true, null, null, null, false)
        assertFalse(p.exposureHold)
        val d = p.update(1_100, true, null, null, null, false)
        assertFalse(d.aeLock)
        assertTrue(p.exposureHold)
        p.update(2_000, false, null, null, null, false)
        assertTrue("perte brève : conservé", p.exposureHold)
        p.update(5_100, false, null, null, null, false)
        assertFalse(p.exposureHold)
    }

    /** Cas réel (S24+ posé objectif contre le bureau) : AE en butée, luminance 2 / 255. */
    @Test
    fun capInTheDarkNeverDrivesGainDownAndDoesNotWindUp() {
        val c = controller()
        repeat(10) { c.onLuma(it * 10L, 2.0) }
        switched(c, 30_006_000, 3200)
        var t = period(c, 600, 2.0).first
        assertEquals(ExposureCapController.MIN_TARGET_LUMA, c.targetLuma!!, 1e-9)
        assertEquals(ExposurePlan(8_333_333, 3200), c.plan)
        assertTrue(c.isoLimited)
        // Noir persistant : jamais de baisse ; le gain reste en butée (aucun changement de plan).
        repeat(20) {
            val r = period(c, t, 1.5)
            assertNull(r.second)
            t = r.first
        }
        assertEquals(ExposurePlan(8_333_333, 3200), c.plan)
        // Lumière vive prolongée : le gain descend jusqu'à la butée basse (pose minimale, ISO min)…
        repeat(40) { t = period(c, t, 255.0).first }
        assertEquals(ExposurePlan(85_000, 50), c.plan)
        // … puis, de retour dans le noir, il remonte sans emballement : au plus 16 périodes (×2).
        var periods = 0
        while (c.plan != ExposurePlan(8_333_333, 3200) && periods < 30) {
            t = period(c, t, 2.0).first
            periods++
        }
        assertTrue("remontée en $periods périodes", periods <= 16)
    }

    /**
     * Plafond automatique selon le secteur. Poses réelles de l'AE (S24+, France) : 19,99 ms et
     * 30,006 ms (essais du 2 décembre 2026), 20,0 ms (essai physique 2) : multiples de 10 ms.
     */
    @Test
    fun autoCapFollowsMainsFrequency() {
        val d = ExposureCapController.Companion
        for (e in listOf(19_990_000L, 30_006_000L, 20_000_000L)) {
            val m = d.detectMains(e, null, null)
            assertEquals("pose $e", 50, m.hz)
            assertEquals(10_000_000L, m.capNs)
        }
        assertEquals(60, d.detectMains(16_666_667, null, null).hz)
        assertEquals(8_333_333L, d.detectMains(25_000_000, null, null).capNs)
        // Multiple des deux (50 ms) ou d'aucun : indéterminé, repli 1/100 s.
        assertNull(d.detectMains(50_000_000, null, null).hz)
        assertNull(d.detectMains(4_000_000, null, null).hz)
        assertEquals(ExposureCapController.FALLBACK_CAP_NS, d.detectMains(null, null, null).capNs)
        // Indications explicites de la caméra prioritaires sur la pose.
        assertEquals(60, d.detectMains(19_990_000, null, ExposureCapController.SCENE_FLICKER_60HZ).hz)
        assertEquals(60, d.detectMains(19_990_000, ExposureCapController.ANTIBANDING_60HZ, null).hz)
        assertEquals(50, d.detectMains(16_666_667, 3, ExposureCapController.SCENE_FLICKER_50HZ).hz)

        // Contrôleur automatique : bascule de l'essai B (19,99 ms × ISO 702) -> 10 ms × ISO 1404.
        val c = ExposureCapController(ExposureCapController.AUTO_CAP_NS, s24Exposure, iso)
        assertTrue(c.automatic)
        assertEquals(ExposurePlan(10_000_000, 1404), switched(c, 19_990_000, 702))
        assertEquals(10_000_000L, c.capNs)
        assertEquals(50, c.status().mains?.hz)
        // Plafond fixe : aucune détection.
        val f = controller()
        switched(f, 19_990_000, 702)
        assertNull(f.mains)
        assertEquals(8_333_333L, f.capNs)
    }

    @Test
    fun storedCapMigratesOldDefaultToAutomatic() {
        val s = ExposureCapController.Companion
        assertEquals(ExposureCapController.AUTO_CAP_NS, ExposureCapController.DEFAULT_CAP_NS)
        assertEquals(ExposureCapController.DEFAULT_CAP_NS, s.storedCap(null, legacy = false))
        assertNull(s.storedCap(-1, legacy = true))
        assertEquals(ExposureCapController.AUTO_CAP_NS, s.storedCap(0, legacy = false))
        // Ancien défaut 1/120 s mémorisé : devient automatique ; choisi explicitement depuis : gardé.
        assertEquals(ExposureCapController.AUTO_CAP_NS, s.storedCap(8_333_333, legacy = true))
        assertEquals(8_333_333L, s.storedCap(8_333_333, legacy = false))
        assertEquals(4_166_667L, s.storedCap(4_166_667, legacy = true))
    }

    @Test
    fun lumaMeterSkipsStridePaddingAndKeepsPosition() {
        val w = 128
        val h = 72
        val stride = 160
        val buf = ByteBuffer.allocateDirect((h - 1) * stride + w)
        for (y in 0 until h) for (x in 0 until stride) {
            val i = y * stride + x
            if (i < buf.capacity()) buf.put(i, if (x < w) 100.toByte() else 255.toByte())
        }
        buf.position(17)
        assertEquals(100.0, LumaMeter.mean(buf, w, h, stride, 1), 1e-9)
        assertEquals(17, buf.position())
        // Valeurs > 127 lues sans signe.
        val bright = ByteBuffer.allocateDirect(64 * 36)
        for (i in 0 until bright.capacity()) bright.put(i, 200.toByte())
        assertEquals(200.0, LumaMeter.mean(bright, 64, 36, 64, 1), 1e-9)
        assertTrue(LumaMeter.mean(bright, 0, 36, 64, 1).isNaN())
    }

    @Test
    fun frameDumpSettingsSizesAndInventory() {
        assertEquals(10, FrameDumps.sanitizeEveryN(7))
        assertEquals(30, FrameDumps.sanitizeEveryN(30))
        assertEquals(100, FrameDumps.sanitizeMax(0))
        // 1920×1080 : en-tête « P5\n1920 1080\n255\n » (17 octets) + 2 073 600.
        assertEquals(2_073_617L, FrameDumps.pgmBytes(1920, 1080))
        assertEquals((2_073_617L + 1024) * 100, FrameDumps.maxBytes(1920, 1080, 100))
        assertEquals(1L shl 30, FrameDumps.maxBytes(3840, 2160, 1000))
        val cal = Calendar.getInstance(TimeZone.getDefault()).apply { set(2026, 11, 2, 18, 5, 9) }
        assertEquals("20261202-180509", FrameDumps.dirName(cal.time))

        val root = Files.createTempDirectory("vqframes").toFile()
        try {
            val a = File(root, "20261202-180000").apply { mkdirs() }
            File(a, "frame_000000.pgm").writeBytes(ByteArray(10))
            File(a, "frame_000001.pgm").writeBytes(ByteArray(10))
            File(a, "frames.jsonl").writeText("{}\n")
            val b = File(root, "20261202-190000").apply { mkdirs() }
            File(b, "frame_000000.pgm").writeBytes(ByteArray(5))
            val list = FrameDumps.list(root)
            assertEquals(listOf("20261202-190000", "20261202-180000"), list.map { it.name })
            assertEquals(2, list[1].frames)
            assertEquals(23L, list[1].bytes)
            // L'enregistrement en cours est conservé.
            assertEquals(1, FrameDumps.deleteAll(root, keep = "20261202-190000"))
            assertEquals(listOf("20261202-190000"), FrameDumps.list(root).map { it.name })
            assertTrue(FrameDumps.list(File(root, "absent")).isEmpty())
        } finally {
            root.deleteRecursively()
        }
    }

    /**
     * Ressources disque bornées globalement : un enregistrement ne dépasse ni 1 Gio, ni le
     * plafond global de 2 Gio (cumul des enregistrements présents), ni l'espace libre moins
     * 1 Gio réservé aux sessions.
     */
    @Test
    fun frameDumpBudgetIsBoundedGloballyAndByFreeSpace() {
        val gib = 1L shl 30
        val mib = 1L shl 20
        // Disque vide, beaucoup de place : plafond natif.
        assertEquals(FrameDumps.NATIVE_MAX_BYTES, FrameDumps.budget(0, 100 * gib).bytes)
        // Dix réceptions de 1 Gio chacune ne cumulent jamais plus de 2 Gio.
        var existing = 0L
        repeat(10) {
            val b = FrameDumps.budget(existing, 100 * gib)
            existing += b.bytes
        }
        assertEquals(FrameDumps.TOTAL_MAX_BYTES, existing)
        val full = FrameDumps.budget(existing, 100 * gib)
        assertEquals(0L, full.bytes)
        assertNotNull(full.refusal)
        // Reste du plafond global.
        assertEquals(gib / 2, FrameDumps.budget(gib + gib / 2, 100 * gib).bytes)
        // Espace libre : 1 Gio laissé aux sessions.
        assertEquals(300 * mib, FrameDumps.budget(0, gib + 300 * mib).bytes)
        assertEquals(0L, FrameDumps.budget(0, gib + mib).bytes)
        assertNotNull(FrameDumps.budget(0, gib + mib).refusal)
        assertEquals(0L, FrameDumps.budget(0, -1).bytes)
    }

    private fun fixture(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource("native-fixtures/$name")) { name }.readText(Charsets.UTF_8)

    /** JSON réel du cœur natif (test Rust diagnostics_e2e, canal typique vq-sim, 120 images). */
    @Test
    fun nativeTileCountersParse() {
        val s = Snapshot.parse(fixture("snapshot_diagnostics_tiles.json"))
        assertEquals(18, s.tiles.size)
        assertEquals((0 until 18).toList(), s.tiles.map { it.tile })
        assertEquals(0L, s.tilesOverflow)
        assertNull(s.frameDump)
        for (lane in 0 until 4) {
            assertEquals(s.lanes[lane].packetsValid, s.tiles.sumOf { it.valid[lane] })
        }
        // H, V, D : échecs RS par tuile = échecs de la voie (B : repli par bandes en plus).
        for (lane in 1 until 4) {
            assertEquals(s.lanes[lane].rsCrcFailures, s.tiles.sumOf { it.rsFail[lane] })
        }
        val t = s.tiles.first { it.rsFail[1] > 0 }
        val rate = t.failureRate(1)!!
        assertTrue(rate > 0.0 && rate <= 1.0)
        assertNull(s.tiles[0].failureRate(7))
        assertEquals(8_333_333L, s.frames.lastExposureNs)
    }

    @Test
    fun nativeFrameDumpStatusParses() {
        val s = Snapshot.parse(fixture("snapshot_frame_dump.json"))
        assertNotNull(s.frameDump)
        val d = s.frameDump!!
        assertFalse(d.active)
        assertEquals("20261202-180000", d.dirName)
        assertEquals(2, d.everyN)
        assertEquals(5, d.maxFrames)
        assertEquals(20L, d.seen)
        assertEquals(d.queued, d.written)
        assertTrue(d.limitReached)
        assertEquals(1L shl 30, d.maxBytes)
        assertNull(d.error)
    }
}
