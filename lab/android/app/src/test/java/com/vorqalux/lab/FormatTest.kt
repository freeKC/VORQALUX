package com.vorqalux.lab

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FormatTest {
    @Test
    fun jsonQuoteEscapes() {
        assertEquals("\"a\\\"b\\\\c\\n\\u0001é\"", Json.quote("a\"b\\c\n\u0001é"))
    }

    @Test
    fun jsonNumbers() {
        assertEquals("30", Json.number(30.0))
        assertEquals("29.97", Json.number(29.97))
        assertEquals("0.333333", Json.number(1.0 / 3))
        assertEquals("null", Json.number(Double.NaN))
        assertEquals("null", Json.value(Double.POSITIVE_INFINITY))
        assertEquals("-1.5", Json.number(-1.5))
    }

    @Test
    fun jsonObjectKeepsOrderAndNests() {
        val o = JsonObj().put("z", 1).put("a", null).put("l", listOf(1L, "x", true)).put("o", JsonObj().put("k", 2.5f))
        assertEquals("{\"z\":1,\"a\":null,\"l\":[1,\"x\",true],\"o\":{\"k\":2.5}}", o.toString())
    }

    @Test
    fun frameLineFollowsContractOrder() {
        val m = FrameMeta(
            timestampNs = 123456789L, frameNumber = 7, exposureNs = 1_000_000L, iso = 400, frameDurationNs = 33_333_333L,
            rollingShutterSkewNs = 10_000_000L, focusDistance = 2.5f, aeState = 3, afState = 4, awbState = 3, aeMode = 1,
            afMode = 3, aeLock = true, awbLock = true, noiseReductionMode = 0, edgeMode = 0, oisMode = 0, videoStabMode = 0,
            distortionMode = 0,
        )
        val line = CaptureFormat.frameLine(3, 123456789L, m, 3L * 8294400, 3L * 4147200, 2)
        assertEquals(
            "{\"index\":3,\"sensor_timestamp_ns\":123456789,\"exposure_ns\":1000000,\"iso\":400," +
                "\"frame_duration_ns\":33333333,\"rolling_shutter_skew_ns\":10000000,\"focus_distance\":2.5," +
                "\"luma_offset\":24883200,\"chroma_offset\":12441600,\"dropped_before\":2}",
            line,
        )
        val bare = CaptureFormat.frameLine(0, 5L, null, 0, null, 0)
        assertEquals(
            "{\"index\":0,\"sensor_timestamp_ns\":5,\"exposure_ns\":null,\"iso\":null,\"frame_duration_ns\":null," +
                "\"rolling_shutter_skew_ns\":null,\"focus_distance\":null,\"luma_offset\":0,\"chroma_offset\":null,\"dropped_before\":0}",
            bare,
        )
    }

    @Test
    fun metaJsonFollowsContract() {
        val s = CaptureFormat.metaJson("samsung SM-S926B", "0", 3840, 2160, false, 30, null, null, "auto-locked", "essai", 300)
        assertEquals(
            "{\"format\":\"vqlab-capture-1\",\"device\":\"samsung SM-S926B\",\"camera_id\":\"0\",\"width\":3840," +
                "\"height\":2160,\"chroma\":false,\"fps_target\":30,\"exposure_ns_requested\":null,\"iso_requested\":null," +
                "\"focus_mode\":\"auto-locked\",\"notes\":\"essai\",\"frame_count\":300}",
            s,
        )
    }

    @Test
    fun frameSizes() {
        assertEquals(8_294_400L, CaptureFormat.lumaBytes(3840, 2160))
        assertEquals(4_147_200L, CaptureFormat.chromaBytes(3840, 2160))
        assertEquals(3_110_400L, CaptureFormat.frameBytes(1920, 1080, true))
    }

    @Test
    fun droppedBeforeFromTimestamps() {
        val p = 33_333_333L
        assertEquals(0, CaptureFormat.droppedBefore(null, 1000, p))
        assertEquals(0, CaptureFormat.droppedBefore(0, p, p))
        assertEquals(0, CaptureFormat.droppedBefore(0, p + p / 3, p)) // gigue de +33 %
        assertEquals(0, CaptureFormat.droppedBefore(0, p - p / 3, p))
        assertEquals(1, CaptureFormat.droppedBefore(0, 2 * p, p))
        assertEquals(1, CaptureFormat.droppedBefore(0, 2 * p + p / 3, p))
        assertEquals(4, CaptureFormat.droppedBefore(0, 5 * p + 100, p))
        assertEquals(0, CaptureFormat.droppedBefore(100, 50, p)) // horodatage non croissant
        assertEquals(0, CaptureFormat.droppedBefore(0, 10 * p, 0))
    }

    @Test
    fun diskBudget() {
        val gib = 1L shl 30
        assertNull(DiskBudget.check(gib, 2 * gib, 8 * gib, 30 * gib))
        assertNotNull(DiskBudget.check(gib, 7 * gib + 1, 8 * gib, 30 * gib))
        assertTrue(DiskBudget.check(4 * gib, 0, 8 * gib, 5 * gib)!!.startsWith("espace libre"))
        assertNotNull(DiskBudget.check(0, 0, 8 * gib, 30 * gib))
    }

    @Test
    fun summaries() {
        val s = Summary.ofLongs(longArrayOf(5, 1, 3, 3))!!.toString()
        assertEquals("{\"n\":4,\"min\":1,\"median\":3,\"mean\":3,\"max\":5,\"distinct\":3,\"top\":[[3,2],[1,1],[5,1]]}", s)
        assertNull(Summary.ofLongs(LongArray(0)))
        val (rec, sensor) = Summary.rates(31, 2, 0, 1_000_000_000L)
        assertEquals(30.0, rec!!, 1e-9)
        assertEquals(32.0, sensor!!, 1e-9)
        assertNull(Summary.rates(1, 0, 0, 10).first)
    }

    @Test
    fun metaJsonExtensionsForUnconfirmedOrIncompleteSets() {
        val s = CaptureFormat.metaJson("x", "0", 64, 32, false, 29.94, 8_000_000, 200, "fixed", "", 10, settingsConfirmed = false, incomplete = true)
        assertTrue(s, s.contains("\"fps_target\":29.94"))
        assertTrue(s, s.endsWith("\"frame_count\":10,\"settings_confirmed\":false,\"incomplete\":true}"))
    }

    @Test
    fun lockTimeoutPolicy() {
        // Relecture : jeu d'émulateur à 7 006 415 ns / ISO 100 pour 8 000 000 / 200, marqué ok:true.
        assertTrue(!LockPolicy.exposureOk(7_006_415, 8_000_000))
        assertTrue(!LockPolicy.isoOk(100, 200))
        assertTrue(LockPolicy.exposureOk(8_000_000, 8_000_000))
        assertTrue(LockPolicy.isoOk(200, 200))
        assertTrue(LockPolicy.onTimeout(manual = true, force = false, pending = "pose") is LockPolicy.Timeout.Refuse)
        assertEquals(LockPolicy.Timeout.Record(true), LockPolicy.onTimeout(manual = true, force = true, pending = "pose"))
        assertEquals(LockPolicy.Timeout.Record(false), LockPolicy.onTimeout(manual = false, force = false, pending = "AE"))
        assertEquals("meta.partial.json", CaptureFormat.META_PARTIAL)
    }
}
