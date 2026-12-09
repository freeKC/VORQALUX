package com.vorqalux.receiver

import com.vorqalux.receiver.camera.FpsRange
import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.YuvSize
import com.vorqalux.receiver.camera.multi.ApiFeatures
import com.vorqalux.receiver.camera.multi.Cam2
import com.vorqalux.receiver.camera.multi.CapturePlan
import com.vorqalux.receiver.camera.multi.CaptureSpec
import com.vorqalux.receiver.camera.multi.DiscoveryReport
import com.vorqalux.receiver.camera.multi.ImageSync
import com.vorqalux.receiver.camera.multi.LogicalGroup
import com.vorqalux.receiver.camera.multi.ManualExposure
import com.vorqalux.receiver.camera.multi.MetaRing
import com.vorqalux.receiver.camera.multi.MultiCapturePlanner
import com.vorqalux.receiver.camera.multi.PlanResult
import com.vorqalux.receiver.camera.multi.SensorDescription
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.SensorSelection
import com.vorqalux.receiver.camera.multi.SourceDescriptor
import com.vorqalux.receiver.camera.multi.StatsFrameSink
import com.vorqalux.receiver.camera.multi.StreamFormat
import com.vorqalux.receiver.camera.multi.SyncAccumulator
import com.vorqalux.receiver.camera.multi.TimestampRing
import com.vorqalux.receiver.camera.multi.UseCaseOption
import com.vorqalux.receiver.engine.NativeMultiSink
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

/**
 * Acquisition multicapteur, logique pure : découverte (modèle et JSON), plan de capture (tailles,
 * formats, stream use cases, modes manuels, repli monocaméra, ordre de repli), synchronisation,
 * anneau de métadonnées, puits de statistiques. Les identifiants de caméra des appareils fictifs
 * sont volontairement quelconques : le code n'en connaît aucun.
 */
class MultiCapturePlanTest {
    private fun sizes(vararg s: Pair<Int, Int>, dur: Long = 33_333_333L) = s.map { YuvSize(Size2(it.first, it.second), dur) }

    private val common = sizes(4000 to 3000, 1920 to 1440, 1920 to 1080, 1280 to 960, 960 to 720, 640 to 480)
    private val uw = SensorDescription("x-uw", Cam2.FACING_BACK, listOf(2.2f), 90, yuvSizes = common, privateSizes = common, timestampSource = 1)
    private val main = SensorDescription("x-w", Cam2.FACING_BACK, listOf(5.4f), 90, yuvSizes = common + sizes(4080 to 3060, dur = 50_000_000L), privateSizes = common, timestampSource = 1)
    // Téléobjectif sans 960 × 720 ni 1280 × 960 : la taille 4:3 la plus proche doit être choisie.
    private val tele = SensorDescription("x-t", Cam2.FACING_BACK, listOf(7.0f), 90, yuvSizes = sizes(4000 to 3000, 1440 to 1080, 800 to 600, 1920 to 1080), privateSizes = common, timestampSource = 1)
    private val logical = SensorDescription(
        "L9", Cam2.FACING_BACK, listOf(5.4f), 90,
        yuvSizes = common, privateSizes = common,
        capabilities = listOf(0, Cam2.CAP_MANUAL_SENSOR, Cam2.CAP_LOGICAL_MULTI_CAMERA, Cam2.CAP_STREAM_USE_CASE),
        aeFpsRanges = listOf(FpsRange(15, 30), FpsRange(30, 30), FpsRange(24, 24)),
        exposureRangeNs = 100_000L to 30_000_000L,
        isoRange = 50 to 3200,
    )
    private val group = LogicalGroup(logical, listOf("x-t", "x-uw", "x-w"), listOf(uw, main, tele), Cam2.SYNC_APPROXIMATE, listOf(0L, 1, 2, 3, 4, 5), listOf("android.sensor.exposureTime"))
    private val front = SensorDescription("F1", Cam2.FACING_FRONT, listOf(3.3f), 270, yuvSizes = common)

    private fun report(sdk: Int = 34, groups: List<LogicalGroup> = listOf(group)) =
        DiscoveryReport(ApiFeatures(sdk), listOf("L9", "F1"), listOf(logical, front), groups, listOf(listOf("F1", "L9")))

    private fun ok(r: PlanResult): CapturePlan = (r as? PlanResult.Ok)?.plan ?: throw AssertionError("plan refusé : $r")

    // ------------------------------------------------------------------ plan

    @Test
    fun allSensorsDefaultTo960x720YuvWithoutUseCases() {
        val p = ok(MultiCapturePlanner.plan(report(), CaptureSpec()))
        assertEquals("L9", p.cameraId)
        assertFalse(p.native)
        assertEquals(listOf(0, 1, 2), p.sources)
        assertEquals(listOf("x-uw", "x-w", "x-t"), p.streams.map { it.physicalId })
        assertEquals(Size2(960, 720), p.streams[0].size)
        assertEquals(Size2(960, 720), p.streams[1].size)
        // 960 × 720 absente du téléobjectif : 800 × 600 (4:3, 480 000 px) est plus proche que 1440 × 1080.
        assertEquals(Size2(800, 600), p.streams[2].size)
        assertTrue(p.notes.any { it.contains("source 2") && it.contains("800×600") })
        assertTrue(p.streams.all { it.format == StreamFormat.YUV && it.useCase == null })
        assertEquals(FpsRange(30, 30), p.aeRange)
        assertEquals(Cam2.SYNC_APPROXIMATE, p.syncType)
        // Le capteur principal (focale de la caméra logique) est abandonné en dernier, et sert de référence.
        assertEquals(listOf(2, 0, 1), p.fallbackOrder)
        assertEquals(1, p.referenceSource)
        assertEquals(listOf("android.sensor.exposureTime"), p.physicalRequestKeys)
    }

    @Test
    fun distinctUseCasesOnlyWhenAnnounced() {
        val p = ok(MultiCapturePlanner.plan(report(), CaptureSpec(useCases = UseCaseOption.Distinct)))
        assertEquals(listOf(Cam2.USE_CASE_PREVIEW, Cam2.USE_CASE_VIDEO_RECORD, Cam2.USE_CASE_VIDEO_CALL), p.streams.map { it.useCase })

        val partial = group.copy(streamUseCases = listOf(0L, 1, 3))
        val q = ok(MultiCapturePlanner.plan(report(groups = listOf(partial)), CaptureSpec(useCases = UseCaseOption.Distinct)))
        assertEquals(listOf(1L, 3L, null), q.streams.map { it.useCase })
        assertTrue(q.notes.any { it.contains("VIDEO_CALL non annoncé") })

        val old = ok(MultiCapturePlanner.plan(report(sdk = 32), CaptureSpec(useCases = UseCaseOption.Distinct)))
        assertTrue(old.streams.all { it.useCase == null })
        assertTrue(old.notes.any { it.contains("option sans effet") })

        val noCap = group.copy(logical = logical.copy(capabilities = listOf(0, Cam2.CAP_LOGICAL_MULTI_CAMERA)))
        val r = ok(MultiCapturePlanner.plan(report(groups = listOf(noCap)), CaptureSpec(useCases = UseCaseOption.Distinct)))
        assertTrue(r.streams.all { it.useCase == null })
    }

    @Test
    fun explicitUseCasesAreCheckedOneByOne() {
        val p = ok(MultiCapturePlanner.plan(report(), CaptureSpec(useCases = UseCaseOption.Explicit(listOf(0L, 6L)))))
        assertEquals(listOf(0L, null, null), p.streams.map { it.useCase })
        assertTrue(p.notes.any { it.contains("CROPPED_RAW non annoncé") })
        assertTrue(p.notes.any { it.contains("liste épuisée") })
    }

    @Test
    fun perSensorSizesAndFormats() {
        val spec = CaptureSpec(
            selection = SensorSelection.Sensors(listOf(1, 0)),
            sizes = listOf(Size2(1920, 1440), Size2(960, 720)),
            formats = listOf(StreamFormat.YUV, StreamFormat.PRIVATE),
        )
        val p = ok(MultiCapturePlanner.plan(report(), spec))
        assertEquals(listOf(1, 0), p.sources)
        assertEquals(Size2(1920, 1440), p.stream(1)!!.size)
        assertEquals(StreamFormat.YUV, p.stream(1)!!.format)
        assertEquals(StreamFormat.PRIVATE, p.stream(0)!!.format)
        assertEquals(listOf(0, 1), p.fallbackOrder)
    }

    @Test
    fun slowSizeIsKeptWithANote() {
        val p = ok(MultiCapturePlanner.plan(report(), CaptureSpec(selection = SensorSelection.Sensors(listOf(1)), sizes = listOf(Size2(4080, 3060)))))
        assertEquals(Size2(4080, 3060), p.streams[0].size)
        assertTrue(p.notes.any { it.contains("30 i/s non tenables") })
    }

    @Test
    fun pickSizeRules() {
        val l = sizes(1920 to 1080, 1280 to 960, 1024 to 768, 640 to 480)
        assertEquals(Size2(1920, 1080), MultiCapturePlanner.pickSize(l, Size2(1920, 1080))!!.size)
        // 960 × 720 = 691 200 px : 1024 × 768 (786 432) est plus proche que 640 × 480 (307 200).
        assertEquals(Size2(1024, 768), MultiCapturePlanner.pickSize(l, Size2(960, 720))!!.size)
        // Égalité de distance : la plus petite.
        val tie = sizes(400 to 300, 800 to 600)
        // 600 × 500 = 300 000 px : à 180 000 px de 400 × 300 comme de 800 × 600.
        assertEquals(Size2(400, 300), MultiCapturePlanner.pickSize(tie, Size2(600, 500))!!.size)
        // Aucune taille 4:3 : la plus proche toutes proportions confondues.
        assertEquals(Size2(1280, 720), MultiCapturePlanner.pickSize(sizes(1280 to 720, 3840 to 2160), Size2(960, 720))!!.size)
        assertNull(MultiCapturePlanner.pickSize(emptyList(), Size2(960, 720)))
    }

    @Test
    fun nativeModeOpensTheLogicalCameraWithoutPhysicalStream() {
        val p = ok(MultiCapturePlanner.plan(report(), CaptureSpec(selection = SensorSelection.Native)))
        assertTrue(p.native)
        assertEquals("L9", p.cameraId)
        assertEquals(1, p.streams.size)
        assertNull(p.streams[0].physicalId)
        assertEquals(0, p.streams[0].source)
    }

    @Test
    fun withoutMultiCameraSupportEverySelectionFallsBackToOneCamera() {
        val none = ok(MultiCapturePlanner.plan(report(groups = emptyList()), CaptureSpec()))
        assertTrue(none.native)
        assertEquals("L9", none.cameraId) // première caméra arrière publique
        assertTrue(none.notes.any { it.contains("repli monocaméra") })

        val api27 = ok(MultiCapturePlanner.plan(report(sdk = 27), CaptureSpec(selection = SensorSelection.Sensors(listOf(0, 1)))))
        assertTrue(api27.native)
        assertTrue(api27.notes.any { it.contains("API 27 < 28") })

        // Groupe à un seul capteur : pas un groupe multicapteur.
        val single = group.copy(sensors = listOf(main), physicalIds = listOf("x-w"))
        assertTrue(ok(MultiCapturePlanner.plan(report(groups = listOf(single)), CaptureSpec())).native)
    }

    @Test
    fun unreadablePhysicalSensorFallsBackToOneCameraInsteadOfRefusing() {
        val broken = group.copy(sensors = listOf(uw, main, SensorDescription("x-t", error = "IllegalArgumentException caméra inconnue")))
        val p = ok(MultiCapturePlanner.plan(report(sdk = 28, groups = listOf(broken)), CaptureSpec()))
        assertTrue(p.native)
        assertTrue(p.notes.any { it.contains("x-t illisible") })
    }

    @Test
    fun invalidRequestsAreRefused() {
        assertTrue(MultiCapturePlanner.plan(report(), CaptureSpec(selection = SensorSelection.Sensors(listOf(3)))) is PlanResult.Refused)
        assertTrue(MultiCapturePlanner.plan(report(), CaptureSpec(selection = SensorSelection.Sensors(listOf(1, 1)))) is PlanResult.Refused)
        assertTrue(MultiCapturePlanner.plan(report(), CaptureSpec(sizes = listOf(Size2(960, 720), Size2(640, 480)))) is PlanResult.Refused)
        assertTrue(MultiCapturePlanner.plan(report(), CaptureSpec(groupId = "absent")) is PlanResult.Refused)
        assertTrue(MultiCapturePlanner.plan(report(), CaptureSpec(fps = 0)) is PlanResult.Refused)
    }

    @Test
    fun manualModesCoverSinglesPairsTrioAndNative() {
        val labels = MultiCapturePlanner.manualModes(group).map { it.first }
        assertEquals(listOf("s0", "s1", "s2", "s0+s1", "s0+s2", "s1+s2", "s0+s1+s2", "natif"), labels)
        assertEquals(listOf("natif"), MultiCapturePlanner.manualModes(null).map { it.first })
        // Chaque mode se planifie.
        for ((_, sel) in MultiCapturePlanner.manualModes(group)) ok(MultiCapturePlanner.plan(report(), CaptureSpec(selection = sel)))
    }

    @Test
    fun restrictKeepsStableIndicesAndReference() {
        val p = ok(MultiCapturePlanner.plan(report(), CaptureSpec(useCases = UseCaseOption.Distinct)))
        val q = MultiCapturePlanner.restrict(p, listOf(0, 1))!!
        assertEquals(listOf(0, 1), q.sources)
        assertEquals(listOf(0, 1), q.fallbackOrder)
        assertEquals(1, q.referenceSource)
        assertEquals(listOf(Cam2.USE_CASE_PREVIEW, Cam2.USE_CASE_VIDEO_RECORD), q.streams.map { it.useCase })
        assertTrue(q.notes.last().contains("[2]"))
        assertEquals(listOf(0), MultiCapturePlanner.restrict(q, listOf(0))!!.sources)
        assertNull(MultiCapturePlanner.restrict(p, emptyList()))
        assertEquals(p, MultiCapturePlanner.restrict(p, listOf(0, 1, 2)))
    }

    @Test
    fun manualExposureIsClampedOrDroppedWithoutManualSensor() {
        val p = ok(MultiCapturePlanner.plan(report(), CaptureSpec(manual = ManualExposure(50_000_000L, 20))))
        assertEquals(ManualExposure(30_000_000L, 50), p.manual)
        val noManual = group.copy(logical = logical.copy(capabilities = listOf(0, Cam2.CAP_LOGICAL_MULTI_CAMERA)))
        val q = ok(MultiCapturePlanner.plan(report(groups = listOf(noManual)), CaptureSpec(manual = ManualExposure(8_000_000L, 110))))
        assertNull(q.manual)
        assertTrue(q.notes.any { it.contains("MANUAL_SENSOR non annoncé") })
    }

    // ------------------------------------------------------------------ découverte

    @Test
    fun preferredGroupIsTheBackGroupWithMostSensors() {
        val frontGroup = LogicalGroup(front.copy(capabilities = listOf(11)), listOf("a", "b", "c", "d"), listOf(uw, main, tele, uw), null, emptyList(), emptyList())
        val pair = group.copy(sensors = listOf(uw, main), physicalIds = listOf("x-uw", "x-w"), logical = logical.copy(id = "L2"))
        val r = report(groups = listOf(pair, frontGroup, group))
        assertEquals("L9", r.preferredGroup()!!.logicalId)
        assertNull(report(groups = emptyList()).preferredGroup())
        assertEquals(1, group.mainIndex)
    }

    @Test
    fun discoveryJsonCarriesGroupsSourcesAndApiLevels() {
        val j = report().toJson()
        assertEquals(DiscoveryReport.FORMAT, j["format"]!!.jsonPrimitive.content)
        assertEquals("true", j["api"]!!.jsonObject["stream_use_cases_api33"]!!.jsonPrimitive.content)
        val g = j["groupes_logiques"]!!.jsonArray[0].jsonObject
        assertEquals("L9", g["camera_logique"]!!.jsonPrimitive.content)
        assertEquals("APPROXIMATE", g["synchronisation"]!!.jsonPrimitive.content)
        assertEquals(3, g["sources"]!!.jsonArray.size)
        assertEquals("x-t", g["sources"]!!.jsonArray[2].jsonObject["id_physique"]!!.jsonPrimitive.content)
        assertEquals(1, g["indice_principal"]!!.jsonPrimitive.int)
        assertEquals("F1", j["concurrentes"]!!.jsonArray[0].jsonArray[0].jsonPrimitive.content)
        assertEquals("L9", j["groupe_par_defaut"]!!.jsonPrimitive.content)
        val noApi = DiscoveryReport(ApiFeatures(29), emptyList(), emptyList(), emptyList(), null).toJson()
        assertEquals("null", noApi["concurrentes"].toString())
    }

    // ------------------------------------------------------------------ synchronisation, métadonnées, puits

    @Test
    fun syncOffsetsAreMeasuredPerPairAgainstTheReference() {
        val sync = SyncAccumulator()
        val ts = LongArray(8)
        val exp = LongArray(8) { -1 }
        val all = 0b111
        for (k in 0 until 30) {
            val t1 = 1_000_000_000L + k * 33_333_333L
            ts[1] = t1
            ts[0] = t1 + 100_000 + (if (k % 2 == 0) 2_000 else -2_000)
            ts[2] = t1 - 50_000
            exp[0] = 8_000_000; exp[1] = 6_000_000; exp[2] = 6_000_000
            sync.add(ts, exp, all, all, ref = 1)
        }
        // Un résultat partiel (source 2 absente).
        ts[1] += 33_333_333; ts[0] = ts[1] + 100_000
        sync.add(ts, exp, 0b011, all, ref = 1)
        val w = sync.snapshot(1, listOf(0, 1, 2))
        assertEquals(31, w.results)
        assertEquals(1, w.partialResults)
        val p0 = w.pairs.first { it.source == 0 }
        assertEquals(31, p0.n)
        assertEquals(100_000.0, p0.meanNs, 200.0)
        assertTrue(p0.sdNs in 1_500.0..2_500.0)
        assertEquals(2_000_000.0, p0.exposureDiffNs, 1e-6)
        assertTrue(p0.driftNs.isNaN())
        val p2 = w.pairs.first { it.source == 2 }
        assertEquals(-50_000.0, p2.meanNs, 1e-6)
        assertEquals(33_333_333.0, w.periods.first { it.source == 1 }.meanNs, 1.0)
        // Fenêtre suivante : dérive mesurée par rapport à la précédente.
        ts[1] += 33_333_333; ts[0] = ts[1] + 110_000; ts[2] = ts[1] - 50_000
        sync.add(ts, exp, all, all, ref = 1)
        val w2 = sync.snapshot(1, listOf(0, 1, 2))
        assertEquals(1, w2.pairs.first { it.source == 0 }.n)
        assertEquals(10_000.0, w2.pairs.first { it.source == 0 }.driftNs, 200.0)
        assertEquals(32, w2.pairs.first { it.source == 0 }.cumulativeN)
    }

    @Test
    fun imageTimestampsArePairedWithinHalfAPeriod() {
        val period = 33_333_333L
        val ring = TimestampRing(64)
        val ref = LongArray(64)
        val other = LongArray(64)
        // Référence : 80 images ; l'autre capteur décalé de +250 µs, avec une image perdue sur dix.
        for (k in 0 until 80) ring.add(1_000_000_000L + k * period)
        val nRef = ring.copyTo(ref)
        assertEquals(64, nRef)
        assertEquals(1_000_000_000L + 16 * period, ref[0]) // les 64 plus récentes, de la plus ancienne à la plus récente
        var nO = 0
        for (k in 16 until 80) if (k % 10 != 3) other[nO++] = 1_000_000_000L + k * period + 250_000
        val o = ImageSync.offsets(ref, nRef, other, nO, period / 2)
        assertEquals(nO, o.n)
        assertEquals(250_000.0, o.meanNs, 1e-6)
        assertEquals(250_000L, o.minNs)
        // Décalage d'une demi-période + 1 ms : mesuré MODULO la période (image suivante, −15,67 ms).
        val q = LongArray(64) { ref[it] + period / 2 + 1_000_000 }
        val oq = ImageSync.offsets(ref, nRef, q, 64, period / 2)
        assertEquals(63, oq.n)
        assertEquals(-(period / 2 - 1_000_000).toDouble(), oq.meanNs, 2.0)
        // Fenêtre plus étroite que le décalage : rien d'apparié.
        assertEquals(0, ImageSync.offsets(ref, nRef, other, nO, 100_000).n)
        assertEquals(0, ImageSync.offsets(ref, nRef, other, 0, period / 2).n)
        assertTrue(ring.contains(1_000_000_000L + 79 * period))
        assertFalse(ring.contains(1_000_000_000L + 15 * period)) // sortie de l'anneau
        ring.clear()
        assertEquals(0, ring.copyTo(ref))
        assertFalse(ring.contains(1_000_000_000L + 79 * period))
    }

    @Test
    fun metaRingFindsByTimestampAndForgetsOldEntries() {
        val ring = MetaRing(4)
        val out = LongArray(4)
        for (k in 0 until 6) ring.put(1_000L + k, 1_000L + k, 8_000_000L + k, 100 + k, 10_000L + k, 500L + k)
        assertTrue(ring.find(1_005L, out))
        assertEquals(listOf(8_000_005L, 105L, 10_005L, 505L), out.toList())
        assertTrue(ring.find(1_002L, out))
        assertFalse(ring.find(1_001L, out)) // écrasée (capacité 4)
        ring.clear()
        assertFalse(ring.find(1_005L, out))
    }

    @Test
    fun statsSinkReadsTheYPlaneWithStridesAndCrop() {
        // 12 × 4 utiles, pas de ligne 16 (bourrage à 255), pas de pixel 1, valeur 100.
        val w = 12
        val h = 4
        val buf = ByteBuffer.allocateDirect(16 * h)
        for (y in 0 until h) for (x in 0 until 16) buf.put(y * 16 + x, (if (x < w) 100 else 255).toByte())
        assertEquals(100, StatsFrameSink.sampleMean(buf, 0, 0, w, h, 16, 1))
        // Pas de pixel 2 (plan entrelacé) : octets impairs à 7, pairs à 50.
        val b2 = ByteBuffer.allocateDirect(2 * 8 * 8)
        for (i in 0 until b2.capacity()) b2.put(i, (if (i % 2 == 0) 50 else 7).toByte())
        assertEquals(50, StatsFrameSink.sampleMean(b2, 0, 0, 8, 8, 16, 2))
        // Tampon trop court : refus de lecture.
        assertEquals(-1, StatsFrameSink.sampleMean(ByteBuffer.allocateDirect(10), 0, 0, 8, 8, 16, 1))

        val sink = StatsFrameSink()
        assertEquals(SensorFrameSink.ACCEPTED, sink.onFrame(1, buf, w, h, 16, 1, 1L, -1L, -1, -1, -1, -1L, 1))
        sink.onCrop(1, 0, 0, 6, 2)
        assertEquals(SensorFrameSink.ACCEPTED, sink.onFrame(1, buf, w, h, 16, 1, 2L, -1L, 8_000_000, 110, 20_000_000, -1L, 1))
        assertEquals(100.0, sink.takeMeanLuma(1)!!, 1e-9)
        assertNull(sink.takeMeanLuma(1))
        sink.refuse = true
        assertEquals(SensorFrameSink.REFUSED_BUSY, sink.onFrame(1, buf, w, h, 16, 1, 3L, -1L, -1, -1, -1, -1L, 1))
        sink.refuse = false
        // La progression survit aux reconfigurations (nouvelle génération).
        sink.onSourcesConfigured(2, listOf(SourceDescriptor(1, 2, "x-w", w, h, StreamFormat.YUV, 5.4f, 90, 1, null)))
        assertEquals(SensorFrameSink.ACCEPTED, sink.onFrame(1, buf, w, h, 16, 1, 4L, -1L, -1, -1, -1, -1L, 1))
        assertEquals(3, sink.accepted.get(1))
        assertEquals(2, sink.generation)
        assertNotNull(sink.takeMeanLuma(1))
    }

    @Test
    fun imagesAreMatchedByTheLogicalTimestampAsMeasuredOnTheDevice() {
        // Relevé du S24+ (2026-12-09, trio 1920 × 1080, pose 8 ms) : l'horodatage des IMAGES des trois
        // capteurs est celui du résultat LOGIQUE ; les résultats physiques ont le leur, décalé de
        // −43,97 ms (s0) et −16,16 ms (s2) par rapport à s1, qui est le capteur actif (égal au logique).
        val period = 36_297_000L // 27,55 i/s mesurés
        val t0 = 831_148_647_261_351L
        val offsets = longArrayOf(-43_966_855L, 0L, -16_157_690L)
        val skews = longArrayOf(8_317_445L, 6_540_750L, 14_826_435L)
        val rings = Array(3) { MetaRing(16) }
        val out = LongArray(5)
        // L'image k arrive AVANT son résultat : valeurs de la capture précédente, comptées à part.
        for (s in 0..2) rings[s].put(t0, t0 + offsets[s], 8_000_000L, 110, skews[s], 1_000L)
        val img1 = t0 + period
        for (s in 0..2) {
            assertEquals(MetaRing.PREVIOUS, rings[s].resolve(img1, out))
            assertEquals(8_000_000L, out[0])
            assertEquals(skews[s], out[2])
            assertEquals(t0 + offsets[s], out[4])
        }
        // Le résultat arrive : association EXACTE par l'horodatage logique, quel que soit le décalage physique.
        for (s in 0..2) rings[s].put(img1, img1 + offsets[s] - 40_000L, 8_000_000L, 110, skews[s], 1_001L)
        for (s in 0..2) {
            assertEquals(MetaRing.EXACT, rings[s].resolve(img1, out))
            assertEquals(1_001L, out[3])
            assertEquals(offsets[s] - 40_000L, out[4] - img1) // écart physique − image tracé par source
        }
        // Ancienne association par l'horodatage PHYSIQUE : échouait pour s0 et s2 (cas mesuré).
        assertEquals(MetaRing.EXACT, rings[1].resolve(img1 + offsets[1] - 40_000L, out))
        // Appareil qui horodaterait l'image avec l'horodatage physique : accepté aussi.
        assertEquals(MetaRing.EXACT, rings[0].resolve(img1 + offsets[0] - 40_000L, out))
        // Aucun résultat antérieur : rien d'inventé.
        assertEquals(MetaRing.NONE, MetaRing(4).resolve(img1, out))
        assertEquals(MetaRing.NONE, rings[2].resolve(t0 - period, out))
    }

    @Test
    fun physicalTimestampIsExactOrEstimatedFromThePreviousResultOfTheSameSensor() {
        // Mêmes valeurs mesurées : image = horodatage logique ; physique décalé, dérive ≈ 40 µs/s.
        val period = 36_297_000L
        val t0 = 831_148_647_261_351L
        val offsets = longArrayOf(-43_966_855L, 0L, -16_157_690L)
        val out = LongArray(6)
        val rings = Array(3) { MetaRing(16) }
        for (s in 0..2) rings[s].put(t0, t0 + offsets[s], 8_000_000L, 110, 1L, 1_000L)
        val img1 = t0 + period
        val drift = 1_500L // dérive sur une période (≈ 40 µs/s × 36 ms)
        for (s in 0..2) {
            // Image arrivée avant son résultat : physique ESTIMÉ par l'écart du résultat précédent.
            val kind = rings[s].resolve(img1, out)
            assertEquals(MetaRing.PREVIOUS, kind)
            val est = MetaRing.physicalTimestamp(kind, img1, out)
            assertEquals(img1 + offsets[s], est)
            // Le vrai physique (connu plus tard) ne s'en écarte que de la dérive.
            val truth = img1 + offsets[s] + drift
            assertTrue(kotlin.math.abs(truth - est) <= drift)
            // Résultat arrivé : physique EXACT.
            rings[s].put(img1, truth, 8_000_000L, 110, 1L, 1_001L)
            val k2 = rings[s].resolve(img1, out)
            assertEquals(MetaRing.EXACT, k2)
            assertEquals(truth, MetaRing.physicalTimestamp(k2, img1, out))
        }
        // Capteur actif (s1) : physique = image. Aucun résultat : inconnu (−1), jamais inventé.
        assertEquals(img1 + drift, MetaRing.physicalTimestamp(rings[1].resolve(img1, out), img1, out))
        assertEquals(-1L, MetaRing.physicalTimestamp(MetaRing(4).resolve(img1, out), img1, LongArray(6)))
        // Remis au natif : physique s'il est connu, sinon l'image ; option coupée : toujours l'image.
        assertEquals(img1 - 5L, NativeMultiSink.submittedTimestamp(true, img1, img1 - 5L))
        assertEquals(img1, NativeMultiSink.submittedTimestamp(true, img1, -1L))
        assertEquals(img1, NativeMultiSink.submittedTimestamp(false, img1, img1 - 5L))
    }
}
