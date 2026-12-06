package com.vorqalux.receiver.bench

import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Banc de rejeu embarqué (débogage seulement) : extras de l'intention, garde-fous, configuration
 * native, format `vqlab-capture-1` (VRAIS meta.json et frames.jsonl de l'extrait F-r3, images
 * 300 à 325, préparé par `vq_fast_bench excerpt`) et calendrier de rejeu.
 */
class BenchLogicTest {
    private fun res(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource("bench-fixtures/$name")) { name }.readText(Charsets.UTF_8)

    // ------------------------------------------------------------------ extras

    @Test
    fun typicalAmStartExtrasAreParsed() {
        val a = BenchArgsParser.parse(
            mapOf("vq_rejeu" to "extrait", "vq_secondes" to 300, "vq_vitesse" to 1.0f, "vq_camera" to true, "vq_id" to "x1-cam", "android.intent.extra.X" to 3),
        )
        assertEquals("extrait", a.set)
        assertEquals(300, a.seconds)
        assertEquals(1.0, a.speed, 0.0)
        assertTrue(a.camera)
        assertEquals("x1-cam", a.runId)
        assertTrue(a.looping)
        assertTrue(a.fingerprint)
        assertFalse(a.strict)
    }

    @Test
    fun defaultsAreOnePassAtSensorCadenceWithoutCamera() {
        val a = BenchArgsParser.parse(mapOf("vq_rejeu" to "extrait"))
        assertEquals(0, a.seconds)
        assertEquals(1.0, a.speed, 0.0)
        assertFalse(a.camera)
        assertFalse(a.looping)
        assertNull(a.runId)
    }

    @Test
    fun stringValuesFromScriptsAreAccepted() {
        val a = BenchArgsParser.parse(mapOf("vq_rejeu" to "e", "vq_secondes" to "60", "vq_vitesse" to "0,5", "vq_camera" to "non", "vq_strict" to "true"))
        assertEquals(60, a.seconds)
        assertEquals(0.5, a.speed, 0.0)
        assertFalse(a.camera)
        assertTrue(a.strict)
    }

    @Test
    fun guardsRefuseTyposPathsAndAbsurdValues() {
        fun refused(m: Map<String, Any?>) = assertThrows(IllegalArgumentException::class.java) { BenchArgsParser.parse(m) }
        refused(mapOf("vq_rejeu" to "extrait", "vq_seconde" to 10))
        refused(mapOf("vq_secondes" to 10))
        refused(mapOf("vq_rejeu" to "../../files/receiver"))
        refused(mapOf("vq_rejeu" to "/sdcard/x"))
        refused(mapOf("vq_rejeu" to "a/b"))
        refused(mapOf("vq_rejeu" to "e", "vq_id" to "../x"))
        refused(mapOf("vq_rejeu" to "e", "vq_secondes" to -1))
        refused(mapOf("vq_rejeu" to "e", "vq_secondes" to 100_000))
        refused(mapOf("vq_rejeu" to "e", "vq_secondes" to 1.5))
        refused(mapOf("vq_rejeu" to "e", "vq_vitesse" to 20.0))
        refused(mapOf("vq_rejeu" to "e", "vq_vitesse" to 0.01))
        refused(mapOf("vq_rejeu" to "e", "vq_camera" to "peut-être"))
        refused(mapOf("vq_rejeu" to "e", "vq_config" to "[1]"))
        refused(mapOf("vq_rejeu" to "e", "vq_config" to "{pas du json"))
    }

    @Test
    fun liveTrialUsesTheCameraWithoutReplayOrLoopTolerance() {
        val sha = "a".repeat(64)
        val a = BenchArgsParser.parse(mapOf("vq_reel" to true, "vq_secondes" to 600, "vq_config" to """{"expect_sha256":"$sha"}"""))
        assertTrue(a.live)
        assertTrue("caméra imposée", a.camera)
        assertFalse("pas de boucle : recul par défaut", a.looping)
        assertFalse("empreintes coupées par défaut en réel", a.fingerprint)
        val c = BenchArgsParser.nativeConfig(a, null)
        assertFalse(c.containsKey("back_tolerance"))
        assertEquals("first", c["accept"]!!.jsonPrimitive.content)
        assertEquals(sha, c["expect_sha256"]!!.jsonPrimitive.content)
        assertThrows(IllegalArgumentException::class.java) { BenchArgsParser.parse(mapOf("vq_reel" to true)) }
        assertThrows(IllegalArgumentException::class.java) { BenchArgsParser.parse(mapOf("vq_reel" to true, "vq_secondes" to 60, "vq_rejeu" to "e")) }
    }

    @Test
    fun prepareOnlyNeedsNoSet() {
        val a = BenchArgsParser.parse(mapOf("vq_preparer" to true))
        assertTrue(a.prepareOnly)
        assertNull(a.set)
    }

    @Test
    fun nativeConfigSetsFirstConsentLoopToleranceAndStrictQueue() {
        val loop = BenchArgsParser.nativeConfig(BenchArgsParser.parse(mapOf("vq_rejeu" to "e", "vq_secondes" to 300)), 1_000L)
        assertEquals("first", loop["accept"]!!.jsonPrimitive.content)
        assertEquals("true", loop["fingerprint"]!!.jsonPrimitive.content)
        assertEquals(4, loop["back_tolerance"]!!.jsonPrimitive.int)
        assertEquals(1000, loop["disk_budget_bytes"]!!.jsonPrimitive.int)
        val once = BenchArgsParser.nativeConfig(BenchArgsParser.parse(mapOf("vq_rejeu" to "e", "vq_strict" to true, "vq_vitesse" to 0)), null)
        assertFalse("un seul passage : recul par défaut du natif", once.containsKey("back_tolerance"))
        assertEquals(64, once["input_queue"]!!.jsonPrimitive.int)
        assertEquals("false", once["degrade"]!!.jsonPrimitive.content)
        val pinned = BenchArgsParser.nativeConfig(
            BenchArgsParser.parse(mapOf("vq_rejeu" to "e", "vq_secondes" to 60, "vq_config" to """{"pin_front":[7,8,9],"back_tolerance":16}""")),
            null,
        )
        assertEquals(16, pinned["back_tolerance"]!!.jsonPrimitive.int)
        assertEquals(3, pinned["pin_front"]!!.jsonArray.size)
    }

    // ------------------------------------------------------------------ format vqlab-capture-1

    @Test
    fun realExcerptMetaAndFramesAreRead() {
        val meta = CaptureSetFormat.parseMeta(res("extrait/meta.json"))
        assertEquals(3840, meta.width)
        assertEquals(2160, meta.height)
        assertEquals(26L, meta.frameCount)
        assertEquals(30.0, meta.fpsTarget!!, 0.0)
        val frames = CaptureSetFormat.parseFrames(res("extrait/frames.jsonl").lineSequence())
        assertEquals(26, frames.size)
        assertEquals(300L, frames.first().index)
        assertEquals(325L, frames.last().index)
        assertEquals(0L, frames.first().lumaOffset)
        assertEquals(3840L * 2160, frames[1].lumaOffset)
        val plane = 3840L * 2160
        assertTrue(CaptureSetFormat.check(meta, frames, plane * 26).isEmpty())
        assertEquals(1, CaptureSetFormat.check(meta, frames, plane * 25).size)
        assertEquals(1, CaptureSetFormat.check(meta.copy(frameCount = 27), frames, plane * 26).size)
    }

    @Test
    fun badMetaIsRefused() {
        assertThrows(IllegalArgumentException::class.java) { CaptureSetFormat.parseMeta("""{"format":"autre","width":4,"height":4,"frame_count":1}""") }
        assertThrows(IllegalArgumentException::class.java) { CaptureSetFormat.parseMeta("""{"format":"vqlab-capture-1","width":1,"height":4,"frame_count":1}""") }
        assertThrows(IllegalArgumentException::class.java) { CaptureSetFormat.parseFrames(sequenceOf("""{"index":1}""")) }
        assertThrows(IllegalArgumentException::class.java) { CaptureSetFormat.parseFrames(sequenceOf("{")) }
    }

    // ------------------------------------------------------------------ calendrier

    @Test
    fun scheduleMatchesThePcReplayDefinitions() {
        val frames = CaptureSetFormat.parseFrames(res("extrait/frames.jsonl").lineSequence())
        val s = ReplaySchedule(frames, 30.0)
        assertEquals(33_333_333L, s.periodNs)
        assertEquals(26L, s.spanIndex)
        val t0 = frames.first().timestampNs!!
        val tl = frames.last().timestampNs!!
        assertEquals(tl - t0 + 33_333_333L, s.spanNs)
        // Tour 1 : numéros et horodatages décalés d'un tour, strictement croissants à la jointure.
        assertEquals(326L, s.frameNumber(1, 0))
        assertTrue(s.timestampNs(1, 0) > s.timestampNs(0, frames.size - 1))
        assertEquals(s.timestampNs(0, frames.size - 1) + 33_333_333L, s.timestampNs(1, 0))
        // Échéances : ×1 = horodatages ; ×2 = moitié ; libre = 0.
        assertEquals(0L, s.dueNs(0, 0, 1.0))
        assertEquals(frames[10].timestampNs!! - t0, s.dueNs(0, 10, 1.0))
        assertEquals((frames[10].timestampNs!! - t0) / 2, s.dueNs(0, 10, 2.0))
        assertEquals(0L, s.dueNs(3, 10, 0.0))
        assertEquals(0, s.droppedBefore(0))
    }

    @Test
    fun loopsRunUntilTheRequestedDuration() {
        val frames = CaptureSetFormat.parseFrames(res("extrait/frames.jsonl").lineSequence())
        val s = ReplaySchedule(frames, 30.0)
        assertTrue(s.shouldStartLoop(0, 0, 1.0, 0))
        assertFalse("un seul passage", s.shouldStartLoop(1, 0, 1.0, 0))
        // 26 images ≈ 0,867 s par tour : 300 s = 347 tours (le 347e commence avant 300 s).
        var n = 0
        while (s.shouldStartLoop(n, 300, 1.0, 0)) n++
        assertEquals(Math.ceil(300e9 / s.spanNs).toInt(), n)
        // Sans cadence : on s'arrête sur le temps réellement écoulé.
        assertTrue(s.shouldStartLoop(5, 10, 0.0, 9_000_000_000L))
        assertFalse(s.shouldStartLoop(5, 10, 0.0, 10_000_000_000L))
    }
}
