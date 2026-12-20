package com.vorqalux.receiver

import com.vorqalux.receiver.camera.AeRemeter
import com.vorqalux.receiver.camera.AeRequest
import com.vorqalux.receiver.camera.FastCameraPlanner
import com.vorqalux.receiver.camera.FastCaps
import com.vorqalux.receiver.camera.FastCaptureSettings
import com.vorqalux.receiver.camera.FastPlanResult
import com.vorqalux.receiver.camera.FpsRange
import com.vorqalux.receiver.camera.FrameGap
import com.vorqalux.receiver.camera.LockCheck
import com.vorqalux.receiver.camera.LockSettle
import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.YuvSize
import com.vorqalux.receiver.core.DeviceState
import com.vorqalux.receiver.core.FastCodes
import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.FastCounters
import com.vorqalux.receiver.core.FastDisplay
import com.vorqalux.receiver.core.FastFinal
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.engine.DeviceReading
import com.vorqalux.receiver.engine.EnergyIntegrator
import com.vorqalux.receiver.engine.MetricsLine
import com.vorqalux.receiver.engine.ThreadCpu
import com.vorqalux.receiver.engine.ThreadCpuSampler
import com.vorqalux.receiver.engine.ThreadStat
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Logique du mode rapide FF1 sans appareil : configuration native, état de l'appareil, plan de
 * capture 4K, contrôle des verrous, écarts d'horodatage, relevés CPU et énergie, analyse de VRAIS
 * JSON de la session native (pièces research/reports/data/ff1_L8/natif_*.json, REJEU sur PC de
 * l'extrait réel F-r3).
 */
class FastLogicTest {
    private fun fixture(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource("native-fixtures/$name")) { name }.readText(Charsets.UTF_8)

    // ------------------------------------------------------------------ configuration native

    @Test
    fun defaultConfigIsManualConsentWithNativeDefaults() {
        val o = Json.parseToJsonElement(FastConfig().toJson()).jsonObject
        assertEquals("manual", o["accept"]!!.jsonPrimitive.content)
        assertEquals("true", o["auto_finalize"]!!.jsonPrimitive.content)
        assertEquals("false", o["fingerprint"]!!.jsonPrimitive.content)
        // Valeurs non fixées : omises, le natif garde ses défauts (2 fronts, files 3/4/4…).
        assertFalse(o.containsKey("front_threads"))
        assertFalse(o.containsKey("back_tolerance"))
        assertFalse(o.containsKey("disk_budget_bytes"))
    }

    @Test
    fun configCarriesThreadsPinningAndBudget() {
        val c = FastConfig(frontThreads = 3, pinFront = listOf(7, 8, 9), pinMode = "per_thread", diskBudgetBytes = 1_000_000, backTolerance = 4)
        val o = Json.parseToJsonElement(c.toJson()).jsonObject
        assertEquals(3, o["front_threads"]!!.jsonPrimitive.int)
        assertEquals(listOf(7, 8, 9), o["pin_front"]!!.jsonArray.map { it.jsonPrimitive.int })
        assertEquals(4, o["back_tolerance"]!!.jsonPrimitive.int)
        assertEquals("1000000", o["disk_budget_bytes"]!!.jsonPrimitive.content)
    }

    @Test
    fun absurdConfigsAreRefusedEarly() {
        assertThrows(IllegalArgumentException::class.java) { FastConfig(frontThreads = 0) }
        assertThrows(IllegalArgumentException::class.java) { FastConfig(frontThreads = 9) }
        assertThrows(IllegalArgumentException::class.java) { FastConfig(accept = "auto") }
        assertThrows(IllegalArgumentException::class.java) { FastConfig(pinFront = emptyList()) }
        assertThrows(IllegalArgumentException::class.java) { FastConfig(pinMode = "fastest") }
        assertThrows(IllegalArgumentException::class.java) { FastConfig(expectSha256 = "ABC") }
        assertThrows(IllegalArgumentException::class.java) { FastConfig(decodeThreads = 3) }
    }

    @Test
    fun mergeLetsTheExtraWinAndRejectsNonObjects() {
        val base = FastConfig(backTolerance = 4).toJsonObject()
        val m = FastConfig.merge(base, """{"back_tolerance":16,"pin_ldpc":[4,5]}""")
        assertEquals(16, m["back_tolerance"]!!.jsonPrimitive.int)
        assertEquals("manual", m["accept"]!!.jsonPrimitive.content)
        assertEquals(2, m["pin_ldpc"]!!.jsonArray.size)
        assertEquals(base, FastConfig.merge(base, null))
        assertThrows(IllegalArgumentException::class.java) { FastConfig.merge(base, "[1,2]") }
    }

    @Test
    fun deviceStateOmitsUnknownsAndOutOfRangeThermal() {
        assertEquals("{}", DeviceState().toJson())
        val o = Json.parseToJsonElement(
            DeviceState(thermalStatus = 2, thermalHeadroom = 0.61, batteryCurrentUa = -850_000, batteryVoltageMv = 4_050, charging = false).toJson(),
        ).jsonObject
        assertEquals(2, o["thermal_status"]!!.jsonPrimitive.int)
        assertEquals("-850000", o["battery_current_ua"]!!.jsonPrimitive.content)
        assertFalse(o.containsKey("battery_temperature_dc"))
        assertFalse(Json.parseToJsonElement(DeviceState(thermalStatus = 9, thermalHeadroom = Double.NaN).toJson()).jsonObject.containsKey("thermal_status"))
        assertFalse(Json.parseToJsonElement(DeviceState(thermalHeadroom = Double.NaN).toJson()).jsonObject.containsKey("thermal_headroom"))
    }

    @Test
    fun submitCodesHaveStableNames() {
        assertEquals("ACCEPTED", FastCodes.name(0))
        assertEquals("E_QUEUE_FULL", FastCodes.name(-9))
        assertEquals("E_PAUSED", FastCodes.name(-5))
        assertEquals("E_CLOSED", FastCodes.name(-6))
        assertEquals("AUTRE", FastCodes.name(-4))
        assertEquals(FastCodes.NAMES.size, FastCodes.NAMES.toSet().size)
    }

    // ------------------------------------------------------------------ plan de capture

    private fun caps(
        yuv: List<YuvSize> = listOf(YuvSize(Size2(3840, 2160), 33_333_333), YuvSize(Size2(1920, 1080), 16_666_666)),
        ae: List<FpsRange> = listOf(FpsRange(15, 30), FpsRange(30, 30)),
        manual: Boolean = true,
        nr: List<Int> = listOf(0, 1, 2),
        iso: Pair<Int, Int>? = 50 to 3200,
    ) = FastCaps(
        id = "0", sensorOrientation = 90, yuvSizes = yuv,
        previewSizes = listOf(Size2(1920, 1080), Size2(1280, 720), Size2(1440, 1080)),
        aeFpsRanges = ae, manualSensor = manual, aeModes = listOf(0, 1, 2, 3), afModes = listOf(0, 1, 3, 4),
        exposureRangeNs = 10_000L to 1_000_000_000L, isoRange = iso, maxFrameDurationNs = 1_000_000_000L,
        noiseReductionModes = nr, edgeModes = listOf(0, 1, 2), oisModes = listOf(0, 1), videoStabilizationModes = listOf(0, 1),
        distortionModes = listOf(0, 1), awbLockAvailable = true, zoomSupported = true,
    )

    @Test
    fun planUsesTheLabSettingsOfTheSuccessfulSessions() {
        val r = FastCameraPlanner.plan(caps(), FastCaptureSettings())
        val p = (r as FastPlanResult.Ok).plan
        assertEquals(Size2(3840, 2160), p.size)
        assertEquals(30, p.fps)
        assertEquals(FpsRange(30, 30), p.aeRange)
        assertEquals(8_000_000L, p.exposureNs)
        assertEquals(110, p.iso)
        assertEquals(33_333_333L, p.frameDurationNs)
        assertEquals(Size2(1920, 1080), p.previewSize)
        assertEquals(0, p.noiseReductionMode)
        assertEquals(0, p.edgeMode)
        assertTrue(p.oisOff && p.videoStabilizationOff && p.distortionOff && p.awbLock)
        assertEquals(FastCameraPlanner.AF_MODE_CONTINUOUS_VIDEO, p.afMode)
        assertTrue(p.notes.isEmpty())
    }

    @Test
    fun planRefusesWithoutAnnounced4k30OrAnyExposureControl() {
        assertTrue(FastCameraPlanner.plan(caps(yuv = listOf(YuvSize(Size2(1920, 1080), 16_666_666))), FastCaptureSettings()) is FastPlanResult.Refused)
        assertTrue(FastCameraPlanner.plan(caps(yuv = listOf(YuvSize(Size2(3840, 2160), 50_000_000))), FastCaptureSettings()) is FastPlanResult.Refused)
        assertTrue(FastCameraPlanner.plan(caps(ae = listOf(FpsRange(15, 24))), FastCaptureSettings()) is FastPlanResult.Refused)
        assertTrue(FastCameraPlanner.plan(caps(manual = false), FastCaptureSettings()) is FastPlanResult.Refused)
    }

    @Test
    fun planClampsAndExplainsWhatTheCameraDoesNotAnnounce() {
        val p = (FastCameraPlanner.plan(caps(nr = listOf(1, 2), iso = 100 to 3200), FastCaptureSettings(iso = 50, preview = false)) as FastPlanResult.Ok).plan
        assertEquals(100, p.iso)
        assertNull(p.noiseReductionMode)
        assertNull(p.previewSize)
        assertEquals(2, p.notes.size)
        val long = (FastCameraPlanner.plan(caps(), FastCaptureSettings(exposureNs = 50_000_000)) as FastPlanResult.Ok).plan
        assertEquals(33_333_333L, long.exposureNs)
    }

    @Test
    fun lockCheckUsesTheLabTolerances() {
        val p = (FastCameraPlanner.plan(caps(), FastCaptureSettings()) as FastPlanResult.Ok).plan
        assertTrue(LockCheck.pending(8_000_000, 110, LockCheck.AF_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p).isEmpty())
        assertTrue(LockCheck.pending(8_200_000, 115, LockCheck.AF_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p).isEmpty())
        // Point figé hors netteté (séance du 2026-12-20) : plus jamais tenu pour conforme.
        assertEquals(listOf("AF 5"), LockCheck.pending(8_200_000, 115, LockCheck.AF_NOT_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p))
        assertEquals(1, LockCheck.pending(8_300_000, 110, LockCheck.AF_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p).size)
        assertEquals(1, LockCheck.pending(8_000_000, 120, LockCheck.AF_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p).size)
        assertEquals(2, LockCheck.pending(8_000_000, 110, 1, 2, p).size)
        assertEquals(4, LockCheck.pending(null, null, null, null, p).size)
    }

    /**
     * Caméra arrière du Huawei PCT-L29 (relevé `dumpsys media.camera` du 2026-12-14) : LIMITED,
     * sans MANUAL_SENSOR ; YUV 3840 × 2160 et 1920 × 1080 à 33 331 760 ns ; plages AE réelles.
     */
    private fun huaweiCaps() = caps(
        yuv = listOf(YuvSize(Size2(3840, 2160), 33_331_760), YuvSize(Size2(1920, 1080), 33_331_760)),
        ae = listOf(
            FpsRange(12, 15), FpsRange(15, 15), FpsRange(14, 20), FpsRange(20, 20), FpsRange(24, 24),
            FpsRange(14, 25), FpsRange(25, 25), FpsRange(14, 30), FpsRange(30, 30),
        ),
        manual = false,
        iso = 50 to 3500,
    ).copy(
        aeLockAvailable = true,
        aeCompensationRange = -4 to 4,
        aeCompensationStepEv = 0.5,
    )

    @Test
    fun planFallsBackToLockedAutoExposureWithoutManualSensor() {
        val p = (FastCameraPlanner.plan(huaweiCaps(), FastCaptureSettings()) as FastPlanResult.Ok).plan
        assertFalse(p.manualExposure)
        assertEquals(-4, p.aeCompensation) // −2 IL au pas de 1/2 IL
        assertEquals(Size2(3840, 2160), p.size)
        assertEquals(FpsRange(30, 30), p.aeRange)
        assertTrue(p.awbLock)
        assertEquals(1, p.notes.size)
        assertTrue(p.notes[0].contains("AE_LOCK"))
        assertTrue(p.notes[0].contains("-2 IL"))
        // Sans plage fixe à 30 i/s, le plan le signale (la cadence n'est plus imposée).
        val variable = huaweiCaps().copy(aeFpsRanges = listOf(FpsRange(14, 30)))
        val v = (FastCameraPlanner.plan(variable, FastCaptureSettings()) as FastPlanResult.Ok).plan
        assertEquals(FpsRange(14, 30), v.aeRange)
        assertTrue(v.notes.any { it.contains("cadence peut baisser") })
        // Le plan manuel n'est pas touché quand MANUAL_SENSOR est annoncé.
        val m = (FastCameraPlanner.plan(huaweiCaps().copy(manualSensor = true), FastCaptureSettings()) as FastPlanResult.Ok).plan
        assertTrue(m.manualExposure)
        assertNull(m.aeCompensation)
        assertTrue(m.notes.isEmpty())
    }

    @Test
    fun planRefusesWhenNeitherManualNorLockableAutoExposure() {
        val noLock = huaweiCaps().copy(aeLockAvailable = false)
        assertTrue(FastCameraPlanner.plan(noLock, FastCaptureSettings()) is FastPlanResult.Refused)
        val noAeOn = huaweiCaps().copy(aeModes = listOf(0))
        assertTrue(FastCameraPlanner.plan(noAeOn, FastCaptureSettings()) is FastPlanResult.Refused)
        // MANUAL_SENSOR sans AE_MODE_OFF : secours si le verrou AE existe.
        val noOff = huaweiCaps().copy(manualSensor = true, aeModes = listOf(1, 2))
        assertFalse((FastCameraPlanner.plan(noOff, FastCaptureSettings()) as FastPlanResult.Ok).plan.manualExposure)
    }

    @Test
    fun aeCompensationIsRoundedToTheStepAndClampedToTheRange() {
        assertEquals(-4, FastCameraPlanner.aeCompensationFor(-2.0, -4 to 4, 0.5))
        assertEquals(-6, FastCameraPlanner.aeCompensationFor(-2.0, -12 to 12, 1.0 / 3))
        assertEquals(-2, FastCameraPlanner.aeCompensationFor(-2.0, -2 to 2, 1.0 / 3))
        assertEquals(-2, FastCameraPlanner.aeCompensationFor(-2.0, -8 to 8, 1.0))
        assertNull(FastCameraPlanner.aeCompensationFor(-2.0, 0 to 0, 0.5))
        assertNull(FastCameraPlanner.aeCompensationFor(-2.0, null, 0.5))
        assertNull(FastCameraPlanner.aeCompensationFor(-2.0, -4 to 4, null))
        assertNull(FastCameraPlanner.aeCompensationFor(-2.0, -4 to 4, 0.0))
    }

    @Test
    fun lockCheckInFallbackWaitsForTheAeLockInsteadOfExposureAndIso() {
        val p = (FastCameraPlanner.plan(huaweiCaps(), FastCaptureSettings()) as FastPlanResult.Ok).plan
        // Pose et ISO libres (choisis par l'AE) : seul l'état AE compte.
        assertTrue(LockCheck.pending(21_000_000, 640, LockCheck.AF_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p, LockCheck.AE_LOCKED).isEmpty())
        assertEquals(listOf("AE 2"), LockCheck.pending(8_000_000, 110, LockCheck.AF_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p, 2))
        assertEquals(3, LockCheck.pending(null, null, null, null, p, null).size)
        // En mode manuel, l'état AE n'est pas consulté.
        val m = (FastCameraPlanner.plan(caps(), FastCaptureSettings()) as FastPlanResult.Ok).plan
        assertTrue(LockCheck.pending(8_000_000, 110, LockCheck.AF_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, m, null).isEmpty())
    }

    @Test
    fun aeRequestKeepsTheManualPathAndLocksOnlyInFallback() {
        val m = (FastCameraPlanner.plan(caps(), FastCaptureSettings()) as FastPlanResult.Ok).plan
        // Manuel : chauffe AE_MODE_ON + plage ; verrou AE_MODE_OFF + pose, ISO, durée ; ni compensation ni AE_LOCK.
        assertEquals(AeRequest(aeOff = false, targetFps = FpsRange(30, 30)), FastCameraPlanner.aeRequest(m, lock = false))
        assertEquals(
            AeRequest(aeOff = true, exposureNs = 8_000_000L, iso = 110, frameDurationNs = 33_333_333L),
            FastCameraPlanner.aeRequest(m, lock = true),
        )
        val f = (FastCameraPlanner.plan(huaweiCaps(), FastCaptureSettings()) as FastPlanResult.Ok).plan
        assertEquals(
            AeRequest(aeOff = false, targetFps = FpsRange(30, 30), compensation = -4, aeLock = false),
            FastCameraPlanner.aeRequest(f, lock = false),
        )
        assertEquals(
            AeRequest(aeOff = false, targetFps = FpsRange(30, 30), compensation = -4, aeLock = true),
            FastCameraPlanner.aeRequest(f, lock = true),
        )
    }

    @Test
    fun focusIsCheckedApartFromExposureAndAMissedFocusIsNeverConfirmed() {
        val p = (FastCameraPlanner.plan(caps(), FastCaptureSettings()) as FastPlanResult.Ok).plan
        // Étape « pose » : ni l'AF ni la balance des blancs ne sont attendus (point encore libre).
        assertTrue(LockCheck.exposurePending(8_000_000, 110, p).isEmpty())
        assertEquals(1, LockCheck.exposurePending(8_300_000, 110, p).size)
        // Étape « point » : AF figé net et balance des blancs verrouillée.
        assertTrue(LockCheck.focusPending(LockCheck.AF_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p).isEmpty())
        assertEquals(listOf("AWB 2"), LockCheck.focusPending(LockCheck.AF_FOCUSED_LOCKED, 2, p))
        assertEquals(listOf("AF 5"), LockCheck.focusPending(LockCheck.AF_NOT_FOCUSED_LOCKED, LockCheck.AWB_LOCKED, p))
        assertEquals(listOf("AF 2"), LockCheck.focusPending(LockCheck.AF_PASSIVE_FOCUSED, LockCheck.AWB_LOCKED, p))
        // NOT_FOCUSED_LOCKED relance un balayage ; FOCUSED_LOCKED et les états transitoires, non.
        assertTrue(LockCheck.focusMissed(p, LockCheck.AF_NOT_FOCUSED_LOCKED))
        assertFalse(LockCheck.focusMissed(p, LockCheck.AF_FOCUSED_LOCKED))
        assertFalse(LockCheck.focusMissed(p, LockCheck.AF_PASSIVE_FOCUSED))
        assertFalse(LockCheck.focusMissed(p, null))
        // Focale fixe : rien à figer, jamais manqué.
        val fixed = (FastCameraPlanner.plan(caps().copy(afModes = emptyList()), FastCaptureSettings()) as FastPlanResult.Ok).plan
        assertFalse(LockCheck.focusMissed(fixed, LockCheck.AF_NOT_FOCUSED_LOCKED))
        assertTrue(LockCheck.focusPending(null, LockCheck.AWB_LOCKED, fixed).isEmpty())
    }

    @Test
    fun aeIsReadyToLockOnlyOnceConverged() {
        assertTrue(LockCheck.aeReadyToLock(LockCheck.AE_CONVERGED))
        assertTrue(LockCheck.aeReadyToLock(LockCheck.AE_FLASH_REQUIRED))
        assertFalse(LockCheck.aeReadyToLock(1)) // SEARCHING
        assertFalse(LockCheck.aeReadyToLock(0)) // INACTIVE
        assertFalse(LockCheck.aeReadyToLock(null))
    }

    @Test
    fun remeterAfterQuietLockedCaptureWithAGrowingDelay() {
        val r = AeRemeter(afterMs = 5_000, maxMs = 20_000)
        assertFalse(r.update(0, running = false, allSymbols = 0))
        assertFalse(r.update(1_000, running = true, allSymbols = 0)) // verrou : départ du délai
        assertFalse(r.update(5_999, running = true, allSymbols = 0))
        assertTrue(r.update(6_000, running = true, allSymbols = 0))
        // Pendant la nouvelle mesure (pas en capture), le délai repart au verrou suivant ; il a doublé.
        assertFalse(r.update(6_250, running = false, allSymbols = 0))
        assertFalse(r.update(8_000, running = true, allSymbols = 0))
        assertFalse(r.update(17_999, running = true, allSymbols = 0))
        // Des symboles arrivent : pas de nouvelle mesure tant qu'ils arrivent, délai ramené à 5 s.
        assertFalse(r.update(18_000, running = true, allSymbols = 40))
        assertFalse(r.update(20_000, running = true, allSymbols = 90))
        assertFalse(r.update(24_999, running = true, allSymbols = 90))
        // Signal perdu 5 s : nouvelle mesure (l'utilisateur a pu changer de cible).
        assertTrue(r.update(25_000, running = true, allSymbols = 90))
        assertFalse(r.update(25_250, running = true, allSymbols = 90))
        // Toujours rien : 10 s, puis 20 s, puis 20 s (plafond).
        assertFalse(r.update(34_999, running = true, allSymbols = 90))
        assertTrue(r.update(35_000, running = true, allSymbols = 90))
        assertFalse(r.update(54_999, running = true, allSymbols = 90))
        assertTrue(r.update(55_000, running = true, allSymbols = 90))
        assertFalse(r.update(74_999, running = true, allSymbols = 90))
        assertTrue(r.update(75_000, running = true, allSymbols = 90))
        r.reset()
        assertFalse(r.update(80_000, running = true, allSymbols = 90))
        assertFalse(r.update(84_999, running = true, allSymbols = 90))
        assertTrue(r.update(85_000, running = true, allSymbols = 90))
    }

    @Test
    fun evIsShownWithAtMostOneFrenchDecimal() {
        assertEquals("-2", FastCameraPlanner.formatEv(-2.0))
        assertEquals("-1,7", FastCameraPlanner.formatEv(-5 * (1.0 / 3)))
        assertEquals("-2", FastCameraPlanner.formatEv(-6 * (1.0 / 3)))
    }

    @Test
    fun lockSettleIgnoresResultsOfRequestsIssuedBeforeTheLock() {
        val s = LockSettle(4)
        // Verrouillage demandé après le résultat n° 41 ; 4 requêtes de chauffe encore en vol.
        s.begin(41)
        assertFalse("résultat de chauffe en vol", s.accept(40))
        assertFalse(s.accept(41))
        assertEquals("stabilisation 0/4", s.pendingNote())
        for (n in 42L..44L) assertTrue(s.accept(n))
        assertFalse(s.settled)
        assertTrue(s.accept(45))
        assertTrue(s.settled)
        assertNull(s.pendingNote())
        // Nouveau verrouillage (refaire le point) : on repart de zéro.
        s.begin(45)
        assertFalse(s.settled)
    }

    @Test
    fun frameGapCountsMissingFramesFromSensorTimestamps() {
        val g = FrameGap(33_333_333)
        assertEquals(0, g.next(1_000_000_000))
        assertEquals(0, g.next(1_033_333_333))
        assertEquals(1, g.next(1_100_000_000))
        assertEquals(0, g.next(1_133_400_000))
        assertEquals(3, g.next(1_266_700_000))
        assertEquals("horodatage qui recule : aucune perte inventée", 0, g.next(1_200_000_000))
        g.reset()
        assertEquals(0, g.next(5_000_000_000))
    }

    // ------------------------------------------------------------------ relevés

    @Test
    fun threadStatParsingHandlesNamesWithSpacesAndParentheses() {
        val line = "1234 (vq-ff1 (front) 0) S 1 2 3 4 5 6 7 8 9 10 250 50 0 0 20 0 1 0 100 0 0"
        val t = ThreadCpuSampler.parseStat(1234, line)!!
        assertEquals("vq-ff1 (front) 0", t.name)
        assertEquals(300L, t.ticks)
        assertNull(ThreadCpuSampler.parseStat(1, "garbage"))
        assertNull(ThreadCpuSampler.parseStat(1, "1 (x) S 1 2"))
    }

    @Test
    fun threadCpuAggregatesByNameAndComputesCores() {
        val prev = mapOf(1 to ThreadStat(1, "vq-ff1-front-0", 100), 2 to ThreadStat(2, "vq-ff1-ldpc-0", 50))
        val cur = listOf(ThreadStat(1, "vq-ff1-front-0", 180), ThreadStat(2, "vq-ff1-ldpc-0", 70), ThreadStat(3, "vq-ff1-ldpc-0", 10))
        val out = ThreadCpuSampler.aggregate(cur, prev, 100, 1.0)
        val front = out.first { it.name == "vq-ff1-front-0" }
        assertEquals(1800L, front.cpuMs)
        assertEquals(0.8, front.cores1s!!, 1e-9)
        val ldpc = out.first { it.name == "vq-ff1-ldpc-0" }
        assertEquals(2, ldpc.count)
        assertEquals("fil nouveau : seul le delta des fils déjà vus compte", 0.2, ldpc.cores1s!!, 1e-9)
        assertNull(ThreadCpuSampler.aggregate(cur, emptyMap(), 100, null).first().cores1s)
    }

    @Test
    fun energyIsIntegratedOnlyOverUnpluggedReadIntervalsWithACheckedUnit() {
        val s = 1_000_000_000L
        // Débranché : 1 A sous 4 V = 4 W pendant 10 s ; compteur de charge −2 778 µAh (1 A × 10 s).
        val e = EnergyIntegrator()
        var q = 3_000_000L
        for (k in 0..10) {
            e.add(k * s, 4_000, -1_000_000, q, 0)
            q -= 278
        }
        assertEquals(10.0, e.coveredS, 1e-9)
        assertEquals(1L, e.unitFactor)
        assertEquals(40.0, e.joules!!, 1e-6)
        assertEquals(4.0, e.meanWatts!!, 1e-9)
        assertNull(e.nullReason)
        // Même courant lu en mA (1 000 « µA » pour 1 A) : facteur 1000, même énergie.
        val m = EnergyIntegrator()
        q = 3_000_000L
        for (k in 0..10) {
            m.add(k * s, 4_000, -1_000, q, 0)
            q -= 278
        }
        assertEquals(1000L, m.unitFactor)
        assertEquals(40.0, m.joules!!, 1e-3)
        // Branché (USB), charge suspendue ou non : rien n'est compté, un courant de CHARGE n'est
        // jamais de la consommation.
        val p = EnergyIntegrator()
        p.add(0, 4_000, 1_500_000, 3_000_000, 2)
        p.add(s, 4_000, 1_500_000, 3_000_400, 2)
        p.add(2 * s, 4_000, -900_000, 3_000_400, 0) // débranché à une seule borne : écarté
        assertEquals(0.0, p.coveredS, 1e-9)
        assertEquals(2.0, p.pluggedS, 1e-9)
        assertNull(p.joules)
        assertNull(p.meanWatts)
        assertTrue(p.nullReason!!.contains("branché"))
        // Débranché, mais baisse du compteur trop faible : unité non vérifiée, énergie null.
        val short = EnergyIntegrator()
        short.add(0, 4_000, -1_000_000, 3_000_000, 0)
        short.add(s, 4_000, -1_000_000, 2_999_722, 0)
        assertNull(short.unitFactor)
        assertNull(short.joules)
        assertTrue(short.nullReason!!.contains("trop faible"))
        // Valeur illisible : intervalle non couvert.
        val u = EnergyIntegrator()
        u.add(0, null, -1_000_000, 3_000_000, 0)
        u.add(s, 4_000, -1_000_000, 2_999_722, null)
        assertEquals(1.0, u.uncoveredS, 1e-9)
        assertNull(EnergyIntegrator().meanWatts)
    }

    @Test
    fun pluggedSourceIsReadFromExtraPluggedNotFromIsCharging() {
        assertNull(FastDisplay.pluggedName(0))
        assertNull(FastDisplay.pluggedName(null))
        assertEquals("USB", FastDisplay.pluggedName(2))
        assertEquals("secteur + sans fil", FastDisplay.pluggedName(5))
        assertTrue(FastDisplay.currentIsNotConsumption(2))
        assertTrue(FastDisplay.currentIsNotConsumption(null))
        assertFalse(FastDisplay.currentIsNotConsumption(0))
        // Branché en USB, charge suspendue (isCharging faux) : « branché » affiché quand même.
        val d = reading(batteryLevelPct = 85, batteryCurrentUa = -10_000, charging = false, plugged = 2)
        assertEquals("85 %, -10 mA, branché (USB)", FastDisplay.battery(d))
        assertEquals(2, d.toDeviceState().plugged)
        assertTrue(d.toDeviceState().toJson().contains("\"plugged\":2"))
    }

    // ------------------------------------------------------------------ JSON natifs réels

    @Test
    fun realNativeFinalOfTheStrictReplayParses() {
        val f = FastFinal.parse(fixture("fast_final_strict.json"))
        assertEquals(2, f.abi)
        assertEquals("INCOMPLETE", f.status)
        assertFalse(f.passed)
        assertNull(f.finalFile)
        val s = f.snapshot
        assertEquals("FF1", s.profile)
        assertEquals(17L, s.states.decoded)
        assertEquals(1003L, s.blocks.decoded)
        assertEquals(1003L, s.blocks.shown)
        assertEquals("5062269c0c5cacafef24e221531013f615e5da0b25f237fbdd87ea180ab5d752", s.fingerprint!!.decodeSha256)
        assertEquals(true, s.pipeline.realtimeHeld)
        assertEquals(0L, s.statesLost)
        assertEquals(64, s.pipeline.queues.input.capacity)
        assertEquals(24, s.pipeline.queues.input.max)
        assertNull("mémoire non lue sur PC : null, jamais 0", s.process.rssBytes)
        assertNull(s.throughput.window.verifiedBytesPerS)
        assertFalse(s.isVerifiedComplete)
    }

    @Test
    fun realNativeFinalOfTheTwelveLoopsReplayParses() {
        val s = FastFinal.parse(fixture("fast_final_x1_12tours.json")).snapshot
        assertEquals(182L, s.states.decoded)
        assertEquals(312L, s.frames.submitted)
        assertEquals(10738L, s.blocks.decoded)
        assertEquals(34.4, s.pipeline.latencyMs.front.p50!!, 0.05)
        assertEquals(29.9997, s.throughput.window.fpsSensor!!, 0.001)
        assertEquals(listOf(2, 1, 2), s.pipeline.threadsConfig)
        assertTrue(s.pipeline.threads.isNotEmpty())
        assertEquals("tenu (aucun état perdu)", FastDisplay.realtime(s.pipeline.realtimeHeld))
        assertEquals("1,0 / 1 / 3  ·  1,0 / 2 / 4  ·  1,0 / 1 / 4", FastDisplay.queues(s.pipeline.queues))
        assertEquals("312 soumises, 0 perdues par la caméra", FastDisplay.frames(s))
    }

    @Test
    fun traceProgressLineIsAFlatSnapshot() {
        val s = FastSnapshot.parse(fixture("fast_trace_progress_line.json"))
        assertEquals(2, s.abi)
        assertEquals("FF1", s.profile)
        assertTrue(s.frames.submitted > 0)
    }

    @Test
    fun unknownFieldsAndNullsDoNotBreakParsing() {
        val s = FastSnapshot.parse("""{"abi":2,"state":"SEARCHING","futur":{"x":1},"pipeline":{"realtime_held":null},"process":{"rss_bytes":null}}""")
        assertNull(s.pipeline.realtimeHeld)
        assertEquals("-", FastDisplay.realtime(null))
        assertNull(s.manifest)
        assertNull(s.progress)
    }

    @Test
    fun displayStringsNeverInventValues() {
        assertEquals("0", FastDisplay.lostStates(FastCounters()))
        assertEquals("5 (2 jamais vus, 3 avant LDPC)", FastDisplay.lostStates(FastCounters(statesLost = 5, statesNeverSeen = 2, abandonedBeforeLdpc = 3)))
        assertEquals("-", FastDisplay.thermal(null))
        assertEquals("modéré", FastDisplay.thermal(2))
        assertEquals("-", FastDisplay.battery(null))
        val d = reading(batteryLevelPct = 82, batteryTemperatureDc = 315, batteryVoltageMv = 4050, batteryCurrentUa = -850_000, charging = true)
        assertEquals("82 %, 31,5 °C, 4,05 V, -850 mA, en charge", FastDisplay.battery(d))
    }

    // ------------------------------------------------------------------ ligne de mesure

    private fun reading(
        batteryLevelPct: Long? = null,
        batteryTemperatureDc: Long? = null,
        batteryVoltageMv: Long? = null,
        batteryCurrentUa: Long? = null,
        charging: Boolean? = null,
        plugged: Int? = 0,
    ) = DeviceReading(
        elapsedRealtimeNs = 5_000_000_000, thermalStatus = 1, thermalHeadroom10s = null,
        batteryCurrentUa = batteryCurrentUa, batteryCurrentAvgUa = null, batteryChargeCounterUah = 3_000_000,
        batteryVoltageMv = batteryVoltageMv, batteryTemperatureDc = batteryTemperatureDc, batteryLevelPct = batteryLevelPct,
        charging = charging, plugged = plugged, javaUsedBytes = 10_000_000, javaMaxBytes = 256_000_000,
        nativeHeapAllocatedBytes = 50_000_000, nativeHeapSizeBytes = 60_000_000, pssKib = null, processCpuMs = 1234,
    )

    @Test
    fun metricsLineHasEveryDirectiveQuantityAndNullForUnknowns() {
        val snap = FastFinal.parse(fixture("fast_final_x1_12tours.json")).snapshot
        val frames: JsonObject = buildJsonObject { put("kind", "camera") }
        val l = MetricsLine.build(
            1000, "progress", "application", reading(batteryVoltageMv = 4000, batteryCurrentUa = -500_000),
            1.85, listOf(ThreadCpu("vq-ff1-front-0", 1, 900, 0.6)), EnergyIntegrator(), null, frames, snap,
        )
        assertEquals(MetricsLine.FORMAT, l["format"]!!.jsonPrimitive.content)
        for (k in listOf("thermal", "battery", "memory", "cpu", "gpu", "receiver", "frames", "energy_calc")) assertNotNull(k, l[k])
        assertEquals(JsonNull, l["thermal"]!!.jsonObject["headroom_10s"])
        assertEquals(JsonNull, l["memory"]!!.jsonObject["pss_kib"])
        assertEquals("false", l["gpu"]!!.jsonObject["used"]!!.jsonPrimitive.content)
        val r = l["receiver"]!!.jsonObject
        assertEquals(182, r["states_decoded"]!!.jsonPrimitive.int)
        assertEquals(0, r["states_lost"]!!.jsonPrimitive.int)
        assertEquals(3, r["queues"]!!.jsonObject["input"]!!.jsonObject["capacity"]!!.jsonPrimitive.int)
        assertEquals(1, l["cpu"]!!.jsonObject["threads"]!!.jsonArray.size)
        // Une ligne JSONL : aucun saut de ligne dans la sérialisation.
        assertFalse(l.toString().contains('\n'))
    }
}
