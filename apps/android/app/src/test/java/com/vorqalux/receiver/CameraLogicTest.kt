package com.vorqalux.receiver

import com.vorqalux.receiver.camera.CamConst
import com.vorqalux.receiver.camera.CaptureMetaRing
import com.vorqalux.receiver.camera.CaptureModes
import com.vorqalux.receiver.camera.FocusAction
import com.vorqalux.receiver.camera.FpsMeter
import com.vorqalux.receiver.camera.FpsRange
import com.vorqalux.receiver.camera.FrameMeta
import com.vorqalux.receiver.camera.LatestSlot
import com.vorqalux.receiver.camera.LockPolicy
import com.vorqalux.receiver.camera.ManualExposure
import com.vorqalux.receiver.camera.ReceptionMode
import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.YuvSize
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

class CameraLogicTest {
    /** Plages AE annoncées par le Galaxy S24+ (caméra arrière principale). */
    private val s24Ae = listOf(FpsRange(15, 30), FpsRange(30, 30), FpsRange(15, 60), FpsRange(60, 60))

    @Test
    fun candidatesOnlyFromAnnouncedCombinations() {
        val yuv = listOf(
            YuvSize(Size2(4080, 3060), 33_333_333),
            YuvSize(Size2(3840, 2160), 33_333_333), // 4K : 30 i/s au plus
            YuvSize(Size2(1920, 1080), 16_666_666),
            YuvSize(Size2(1280, 720), 16_666_666),
        )
        val modes = CaptureModes.candidates(yuv, s24Ae)
        assertEquals(listOf("1280x720@30", "1280x720@60", "1920x1080@30", "1920x1080@60", "3840x2160@30"), modes.map { it.id })
        assertEquals(FpsRange(60, 60), modes.first { it.id == "1920x1080@60" }.aeRange)
        assertEquals("1920x1080@30", CaptureModes.select(modes, null)?.id)
        assertEquals("3840x2160@30", CaptureModes.select(modes, "3840x2160@30")?.id)
        // Un mode inexistant retombe sur le défaut 1080p30.
        assertEquals("1920x1080@30", CaptureModes.select(modes, "3840x2160@60")?.id)
    }

    @Test
    fun noCandidateWithoutAeRangeOrDuration() {
        val yuv = listOf(YuvSize(Size2(1920, 1080), 0), YuvSize(Size2(1280, 720), 33_333_334))
        // Durée inconnue (0) : rien de présumé ; 720p : 30 i/s seulement (tolérance d'arrondi).
        assertEquals(listOf("1280x720@30"), CaptureModes.candidates(yuv, listOf(FpsRange(15, 30))).map { it.id })
        assertTrue(CaptureModes.candidates(yuv, listOf(FpsRange(15, 24))).isEmpty())
    }

    @Test
    fun aeRangePrefersFixed() {
        assertEquals(FpsRange(30, 30), CaptureModes.aeRangeFor(30, s24Ae))
        assertEquals(FpsRange(24, 30), CaptureModes.aeRangeFor(30, listOf(FpsRange(15, 30), FpsRange(24, 30))))
        assertNull(CaptureModes.aeRangeFor(60, listOf(FpsRange(15, 30))))
    }

    @Test
    fun receptionModesPickAnnouncedModes() {
        val modes = CaptureModes.candidates(
            listOf(YuvSize(Size2(3840, 2160), 33_333_333), YuvSize(Size2(1920, 1080), 16_666_666)),
            s24Ae,
        )
        assertEquals("1920x1080@30", CaptureModes.forReception(ReceptionMode.STABLE, modes, "3840x2160@30")?.id)
        // Turbo : le plus de pixels par seconde annoncé (2160p30 > 1080p60).
        assertEquals("3840x2160@30", CaptureModes.forReception(ReceptionMode.TURBO, modes, null)?.id)
        assertEquals("3840x2160@30", CaptureModes.forReception(ReceptionMode.AUTO, modes, "3840x2160@30")?.id)
        val fb = CaptureModes.fallbacks(modes, modes.first { it.id == "3840x2160@30" })
        assertEquals(listOf("1920x1080@60", "1920x1080@30"), fb.map { it.id })
    }

    @Test
    fun previewSizeSameAspectAtMost1080p() {
        val sizes = listOf(Size2(4000, 3000), Size2(3840, 2160), Size2(1920, 1080), Size2(1440, 1080), Size2(1280, 720))
        assertEquals(Size2(1920, 1080), CaptureModes.previewSize(sizes, Size2(3840, 2160)))
        assertEquals(Size2(1280, 720), CaptureModes.previewSize(listOf(Size2(1280, 720), Size2(640, 480)), Size2(1920, 1080)))
        assertNull(CaptureModes.previewSize(listOf(Size2(640, 480)), Size2(1920, 1080)))
    }

    @Test
    fun lockPolicyLocksAfterStableScreenAndReleasesWhenLost() {
        val p = LockPolicy(aeLockAvailable = true, awbLockAvailable = true, afLockAvailable = true)
        var d = p.update(0, true, CamConst.AE_STATE_CONVERGED, CamConst.AWB_STATE_CONVERGED, CamConst.AF_STATE_PASSIVE_FOCUSED, true)
        assertFalse("pas avant 1 s", d.aeLock)
        d = p.update(1_200, true, CamConst.AE_STATE_SEARCHING, CamConst.AWB_STATE_CONVERGED, CamConst.AF_STATE_PASSIVE_SCAN, true)
        assertFalse("AE non convergée", d.aeLock)
        assertTrue(d.awbLock)
        assertEquals(FocusAction.NONE, d.focus)
        d = p.update(1_400, true, CamConst.AE_STATE_CONVERGED, CamConst.AWB_STATE_LOCKED, CamConst.AF_STATE_PASSIVE_FOCUSED, true)
        assertTrue(d.aeLock)
        assertEquals(FocusAction.LOCK, d.focus)
        d = p.update(1_600, true, CamConst.AE_STATE_LOCKED, CamConst.AWB_STATE_LOCKED, CamConst.AF_STATE_FOCUSED_LOCKED, true)
        assertEquals("verrouillage demandé une seule fois", FocusAction.NONE, d.focus)
        // Écran perdu moins de 3 s : verrous conservés ; au-delà : tout relâché.
        d = p.update(2_000, false, CamConst.AE_STATE_LOCKED, null, null, true)
        assertTrue(d.aeLock)
        d = p.update(5_100, false, CamConst.AE_STATE_LOCKED, null, null, true)
        assertFalse(d.aeLock)
        assertFalse(d.awbLock)
        assertEquals(FocusAction.UNLOCK, d.focus)
    }

    @Test
    fun lockPolicyRespectsUnsupportedLocksAndManual() {
        val p = LockPolicy(aeLockAvailable = false, awbLockAvailable = false, afLockAvailable = false)
        p.update(0, true, CamConst.AE_STATE_CONVERGED, CamConst.AWB_STATE_CONVERGED, CamConst.AF_STATE_PASSIVE_FOCUSED, true)
        val d = p.update(2_000, true, CamConst.AE_STATE_CONVERGED, CamConst.AWB_STATE_CONVERGED, CamConst.AF_STATE_PASSIVE_FOCUSED, true)
        assertFalse(d.aeLock)
        assertFalse(d.awbLock)
        assertEquals(FocusAction.NONE, d.focus)
        val m = LockPolicy(aeLockAvailable = true, awbLockAvailable = true, afLockAvailable = true)
        m.update(0, true, CamConst.AE_STATE_CONVERGED, null, null, false)
        assertFalse("pas de verrou AE en manuel", m.update(2_000, true, CamConst.AE_STATE_CONVERGED, null, null, false).aeLock)
    }

    @Test
    fun manualExposureCandidatesAndIso() {
        // S24+ : exposition 85 µs à 100 ms.
        assertEquals(ManualExposure.CANDIDATES_NS, ManualExposure.valid(85_000, 100_000_000, 33_333_333))
        // À 60 i/s, 1/60 s tient tout juste dans la durée d'image.
        assertEquals(4, ManualExposure.valid(85_000, 100_000_000, 16_666_666).size)
        assertEquals(listOf(2_083_333L), ManualExposure.valid(85_000, 3_000_000, 33_333_333))
        assertTrue(ManualExposure.valid(null, null, 33_333_333).isEmpty())
        // AE : 1/30 s à ISO 100 → 1/120 s : ISO 400 (même luminosité).
        assertEquals(400, ManualExposure.iso(33_333_333, 100, 8_333_333, 50, 3200))
        assertEquals(3200, ManualExposure.iso(33_333_333, 1600, 2_083_333, 50, 3200))
        assertEquals(50, ManualExposure.iso(1_000_000, 50, 8_333_333, 50, 3200))
        assertEquals(100, ManualExposure.iso(null, null, 8_333_333, 50, 3200))
    }

    @Test
    fun latestSlotDropsAndCountsOldItems() {
        val closed = mutableListOf<Int>()
        val slot = LatestSlot<Int> { synchronized(closed) { closed += it } }
        slot.offer(1)
        slot.offer(2)
        slot.offer(3)
        assertEquals(3, slot.take(10))
        assertEquals(listOf(1, 2), closed)
        assertEquals(2, slot.dropped.get())
        assertEquals(3, slot.offered.get())
        // Permis résiduels sans élément : take rend null sans bloquer indéfiniment.
        assertNull(slot.take(10))
        slot.offer(4)
        slot.drain()
        assertEquals(listOf(1, 2, 4), closed)
        assertNull(slot.take(5))
    }

    @Test
    fun latestSlotUnderConcurrencyNeverLosesTrack() {
        val returned = AtomicInteger()
        val slot = LatestSlot<Int> { returned.incrementAndGet() }
        val consumed = AtomicInteger()
        val consumer = thread {
            val deadline = System.currentTimeMillis() + 5_000
            while (System.currentTimeMillis() < deadline) {
                val v = slot.take(20) ?: continue
                consumed.incrementAndGet()
                if (v == 9_999) break
                Thread.sleep(0, 200_000)
            }
        }
        for (i in 0 until 10_000) slot.offer(i)
        consumer.join(6_000)
        slot.drain()
        // Chaque élément est soit traité, soit rendu (abandon compté ou arrêt) : aucun n'est perdu
        // ni gardé ; le dernier est toujours traité (file « dernière image »).
        assertEquals(10_000, consumed.get() + returned.get())
        assertEquals(slot.dropped.get().toInt(), returned.get())
        assertTrue(consumed.get() >= 1)
    }

    private fun meta(ts: Long) = FrameMeta(ts, 8_333_333, 200, 33_333_333, 10_000_000, 2, 2, 2, 1.5f)

    @Test
    fun metaRingMatchesByTimestamp() {
        val ring = CaptureMetaRing(4)
        for (t in 1L..6L) ring.put(meta(t * 100))
        assertNull("évincé", ring.find(100))
        assertEquals(600L, ring.find(600)?.timestampNs)
        // Un résultat plus récent existe : inutile d'attendre.
        val t0 = System.nanoTime()
        assertNull(ring.await(450, 500))
        assertTrue((System.nanoTime() - t0) < 200_000_000)
        // Le résultat arrive après l'image.
        val th = thread {
            Thread.sleep(20)
            ring.put(meta(700))
        }
        assertNotNull(ring.await(700, 1_000))
        th.join()
        assertNull("délai écoulé", ring.await(800, 30))
    }

    @Test
    fun fpsMeter() {
        val m = FpsMeter(8)
        assertNull(m.fps())
        for (i in 0 until 20) m.add(i * 33_333_333L)
        assertEquals(30.0, m.fps()!!, 0.01)
    }
}
