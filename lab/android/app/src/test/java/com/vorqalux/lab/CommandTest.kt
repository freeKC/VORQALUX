package com.vorqalux.lab

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CommandTest {
    private fun parse(action: String?, vararg kv: Pair<String, String>) = CommandParser.parse(action, mapOf(*kv))

    @Test
    fun noCommandOnPlainLaunch() {
        assertNull(parse(null))
        assertNull(parse("android.intent.action.MAIN"))
    }

    @Test
    fun captureDefaults() {
        val c = parse("com.vorqalux.lab.CAPTURE", "set" to "s1") as Command.Capture
        val s = c.spec
        assertEquals("s1", s.setName)
        assertEquals(SizeRequest.Exact(1920, 1080), s.size)
        assertEquals(30, s.fps)
        assertEquals(CommandParser.DEFAULT_FRAMES, s.frames)
        assertNull(s.seconds)
        assertNull(s.exposureNs)
        assertEquals(FocusRequest.AutoLock, s.focus)
        assertEquals("off", s.noiseReduction)
        assertEquals("off", s.edge)
        assertEquals("off", s.distortion)
        assertEquals(false, s.ois)
        assertEquals(false, s.videoStab)
        assertEquals(false, s.chroma)
        assertEquals(true, s.preview)
        assertEquals(StorageKind.INTERNAL, s.storage)
    }

    @Test
    fun captureFullSpecFromStrings() {
        val c = parse(
            null,
            "cmd" to "capture", "req_id" to "r42", "set" to "k4_30", "size" to "3840x2160", "fps" to "30",
            "seconds" to "2,5", "exposure_us" to "2000", "iso" to "800", "focus" to "1.25", "chroma" to "true",
            "nr" to "FAST", "storage" to "external", "preview" to "0", "pool_mib" to "256", "warmup_ms" to "500",
        ) as Command.Capture
        assertEquals("r42", c.reqId)
        val s = c.spec
        assertEquals(SizeRequest.Exact(3840, 2160), s.size)
        assertEquals(2.5, s.seconds!!, 0.0)
        assertNull(s.frames)
        assertEquals(2_000_000L, s.exposureNs)
        assertEquals(800, s.iso)
        assertEquals(FocusRequest.Manual(1.25f), s.focus)
        assertEquals(true, s.chroma)
        assertEquals("fast", s.noiseReduction)
        assertEquals(StorageKind.EXTERNAL, s.storage)
        assertEquals(false, s.preview)
        assertEquals(256, s.poolMib)
        assertEquals(500L, s.warmupMs)
        assertEquals(77, s.plannedFrames()) // ceil(2,5 × 30) + 2
    }

    @Test
    fun sizeVariants() {
        assertEquals(SizeRequest.Max, CommandParser.parseSize(mapOf("size" to "MAX")))
        assertEquals(SizeRequest.Exact(1280, 720), CommandParser.parseSize(mapOf("width" to "1280", "height" to "720")))
        assertEquals(SizeRequest.Exact(4080, 3060), CommandParser.parseSize(mapOf("size" to "4080×3060")))
    }

    @Test
    fun focusVariants() {
        assertEquals(FocusRequest.Manual(0f), CommandParser.parseFocus("infinity"))
        assertEquals(FocusRequest.Continuous, CommandParser.parseFocus("continuous"))
        assertEquals(FocusRequest.Manual(3f), CommandParser.parseFocus("manual:3"))
        assertEquals("manual:2.5", FocusRequest.Manual(2.5f).toString())
    }

    @Test
    fun invalidCommandsAreReportedNotThrown() {
        fun err(c: Command?) = (c as Command.Invalid).error
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "set" to "../evil")).startsWith("nom de jeu invalide"))
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "frames" to "10", "seconds" to "1")).contains("exclusifs"))
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "fps" to "abc")).startsWith("fps"))
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "frames" to "0")).startsWith("frames"))
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "colour" to "1")).startsWith("extras inconnus"))
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "nr" to "max")).startsWith("nr"))
        // EDGE_MODE n'a pas de MINIMAL (3 = ZERO_SHUTTER_LAG), NOISE_REDUCTION_MODE si.
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "edge" to "minimal")).startsWith("edge"))
        assertEquals("minimal", (parse("com.vorqalux.lab.CAPTURE", "nr" to "minimal") as Command.Capture).spec.noiseReduction)
        assertEquals(3, CommandParser.EDGE_MODES["zsl"])
        assertEquals(4, CommandParser.NR_MODES["zsl"])
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "size" to "4k")).startsWith("size"))
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "chroma" to "peut-être")).startsWith("chroma"))
        assertTrue(err(parse("com.vorqalux.lab.DELETE")).startsWith("DELETE"))
        assertTrue(err(parse("com.vorqalux.lab.FOO")).startsWith("commande inconnue"))
    }

    @Test
    fun otherCommands() {
        assertEquals(Command.Delete("all", "x"), parse("com.vorqalux.lab.DELETE", "set" to "all", "req_id" to "x"))
        assertEquals(Command.Config(4096, null), parse("com.vorqalux.lab.CONFIG", "cap_mib" to "4096"))
        assertEquals(Command.Stop(null), parse(null, "cmd" to "stop"))
        assertEquals(Command.Probe(null), parse("com.vorqalux.lab.PROBE"))
        assertEquals(Command.ListSets(null), parse("com.vorqalux.lab.LIST"))
        assertEquals(Command.DiskBench(1024, StorageKind.INTERNAL, null), parse("com.vorqalux.lab.BENCH"))
        assertEquals(Command.DiskBench(4096, StorageKind.EXTERNAL, null), parse(null, "cmd" to "bench", "mib" to "4096", "storage" to "external"))
        assertTrue(parse("com.vorqalux.lab.PREVIEW", "size" to "max") is Command.Preview)
        // Extras ajoutés par le système (android.*) ignorés.
        assertEquals(Command.Status(null), parse("com.vorqalux.lab.STATUS", "android.intent.extra.REFERRER" to "x"))
    }

    @Test
    fun modeResolverAgainstAnnouncedCapabilities() {
        // Valeurs de la forme de celles d'un S24+ (plages AE [15,30] [30,30] [15,60] [60,60]).
        val sizes = listOf(
            YuvSize(4080, 3060, 33_333_333),
            YuvSize(3840, 2160, 33_333_333),
            YuvSize(1920, 1080, 16_666_666),
        )
        val ranges = listOf(FpsRange(15, 30), FpsRange(30, 30), FpsRange(15, 60), FpsRange(60, 60))
        val (m1, e1) = ModeResolver.resolve(SizeRequest.Exact(1920, 1080), 60, sizes, ranges, false)
        assertNull(e1)
        assertEquals(FpsRange(60, 60), m1!!.aeRange)
        val (m2, e2) = ModeResolver.resolve(SizeRequest.Exact(3840, 2160), 60, sizes, ranges, false)
        assertNull(m2)
        assertTrue(e2!!.contains("non annoncé"))
        val (m3, _) = ModeResolver.resolve(SizeRequest.Exact(3840, 2160), 60, sizes, ranges, true)
        assertTrue(m3!!.warning!!.contains("non annoncé"))
        val (m4, _) = ModeResolver.resolve(SizeRequest.Max, 30, sizes, ranges, false)
        assertEquals(4080, m4!!.width)
        assertEquals(FpsRange(30, 30), m4.aeRange)
        val (m5, e5) = ModeResolver.resolve(SizeRequest.Exact(1234, 567), 30, sizes, ranges, false)
        assertNull(m5)
        assertTrue(e5!!.startsWith("taille"))
        assertEquals(FpsRange(15, 60), ModeResolver.aeRangeFor(60, listOf(FpsRange(15, 60), FpsRange(7, 60))))
    }

    @Test
    fun frameDurationIsAcceptedOnlyInManualMode() {
        // Relecture : RZ-1 exige 33 400 000 ns (29,94 i/s), inexprimable avec une cadence entière.
        val c = parse("com.vorqalux.lab.CAPTURE", "exposure_ns" to "2000000", "iso" to "100", "frame_duration_ns" to "33400000") as Command.Capture
        assertEquals(33_400_000L, c.spec.frameDurationNs)
        assertEquals(1e9 / 33_400_000, c.spec.effectiveFps(), 1e-9)
        val mode = ResolvedMode(1920, 1080, 30, FpsRange(30, 30), 33_333_333, null)
        assertEquals(33_400_000L, c.spec.frameDurationFor(mode))
        assertTrue(c.spec.toJson().toString().contains("\"frame_duration_ns\":33400000"))
        // Sans consigne : durée déduite de la cadence entière.
        val d = parse("com.vorqalux.lab.CAPTURE", "fps" to "30") as Command.Capture
        assertNull(d.spec.frameDurationNs)
        assertEquals(mode.frameDurationNs, d.spec.frameDurationFor(mode))
        fun err(c: Command?) = (c as Command.Invalid).error
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "frame_duration_ns" to "33400000")).contains("mode manuel"))
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "exposure_ns" to "40000000", "frame_duration_ns" to "33400000")).contains("exposure_ns"))
        assertTrue(err(parse("com.vorqalux.lab.CAPTURE", "iso" to "100", "frame_duration_ns" to "10")).contains("frame_duration_ns"))
    }
}
