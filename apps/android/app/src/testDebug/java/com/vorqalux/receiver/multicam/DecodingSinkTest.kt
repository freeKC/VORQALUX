package com.vorqalux.receiver.multicam

import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.multi.Cam2
import com.vorqalux.receiver.camera.multi.CapturePlan
import com.vorqalux.receiver.camera.multi.RequestTemplate
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.StatsFrameSink
import com.vorqalux.receiver.camera.multi.StreamFormat
import com.vorqalux.receiver.camera.multi.StreamPlan
import com.vorqalux.receiver.engine.BridgeFastEngine
import com.vorqalux.receiver.engine.NativeMultiSink
import com.vorqalux.receiver.engine.PipelineShape
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.file.Files

/** Bascule de session (visée jetable, puis mesure neuve) sans rouvrir la caméra. */
class DecodingSinkTest {
    private val plan = CapturePlan(
        cameraId = "0",
        native = false,
        streams = listOf(StreamPlan(1, "x", Size2(64, 48), StreamFormat.YUV, null, 33_333_333L, 5.4f, 90, Cam2.TS_SOURCE_REALTIME)),
        fps = 30,
        aeRange = null,
        template = RequestTemplate.RECORD,
        manual = null,
        syncType = null,
        fallbackOrder = listOf(1),
        notes = emptyList(),
    )

    private fun frame(sink: SensorFrameSink, ts: Long): Int =
        sink.onFrame(1, ByteBuffer.allocateDirect(64 * 48), 64, 48, 64, 1, ts, -1L, -1L, -1, -1L, -1L, 1)

    @Test
    fun framesBetweenSessionsAreRefusedAndCountedAndTheNewSessionStartsClean() {
        val stats = StatsFrameSink()
        var now = 1_000L
        val ds = DecodingSink(stats) { now }
        // Aucune session : refus compté « bascule », rien d'accepté par les statistiques locales.
        assertEquals(SensorFrameSink.REFUSED_BUSY, frame(ds, 1L))
        assertEquals(1L, ds.switchRefused.get(1))
        assertNull(ds.current)
        // Session attachée (handle fermé ici : le natif n'est pas chargé en JVM) : premier envoi daté.
        val aim = NativeMultiSink(BridgeFastEngine(Files.createTempDirectory("visee").toFile()), plan, PipelineShape())
        ds.attach(aim)
        now = 1_250L
        assertEquals(SensorFrameSink.REFUSED_BUSY, frame(ds, 2L)) // E_CLOSED : refus, pas d'acceptation locale
        assertEquals(1_250L, ds.firstSubmitMs.get())
        assertEquals(0L, stats.accepted.get(1))
        assertEquals(1L, aim.submitCalls.get(1))
        // Bascule : détachement (aucune soumission en cours), puis session de mesure neuve.
        assertTrue(ds.detach())
        assertEquals(SensorFrameSink.REFUSED_BUSY, frame(ds, 3L))
        assertEquals(2L, ds.switchRefused.get(1))
        val measure = NativeMultiSink(BridgeFastEngine(Files.createTempDirectory("mesure").toFile()), plan, PipelineShape())
        ds.attach(measure)
        assertEquals(-1L, ds.firstSubmitMs.get()) // repère de la première image remis à zéro
        now = 2_000L
        frame(ds, 4L)
        assertEquals(2_000L, ds.firstSubmitMs.get())
        assertEquals(1L, measure.submitCalls.get(1))
        assertEquals(1L, aim.submitCalls.get(1)) // l'ancienne session ne reçoit plus rien
        aim.drain(1_000)
        measure.drain(1_000)
    }
}
