package com.vorqalux.receiver.camera

import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/**
 * Valeurs effectives d'un TotalCaptureResult, associées à une image par SENSOR_TIMESTAMP
 * (égal à Image.timestamp pour la même capture). `null` = non fourni par le HAL.
 */
data class FrameMeta(
    val timestampNs: Long,
    val exposureNs: Long?,
    val iso: Int?,
    val frameDurationNs: Long?,
    val rollingShutterSkewNs: Long?,
    val aeState: Int?,
    val afState: Int?,
    val awbState: Int?,
    val focusDistanceDiopters: Float?,
)

/**
 * Anneau borné des métadonnées de capture récentes, indexé par horodatage capteur. Le résultat
 * peut arriver un peu après l'image : [await] attend au plus `timeoutMs`.
 */
class CaptureMetaRing(private val capacity: Int = 32) {
    private val lock = ReentrantLock()
    private val arrived = lock.newCondition()
    private val items = ArrayDeque<FrameMeta>(capacity)

    fun put(m: FrameMeta) {
        lock.withLock {
            if (items.size == capacity) items.removeFirst()
            items.addLast(m)
            arrived.signalAll()
        }
    }

    fun find(timestampNs: Long): FrameMeta? = lock.withLock {
        items.lastOrNull { it.timestampNs == timestampNs }
    }

    fun await(timestampNs: Long, timeoutMs: Long): FrameMeta? {
        var left = TimeUnit.MILLISECONDS.toNanos(timeoutMs)
        lock.withLock {
            while (true) {
                items.lastOrNull { it.timestampNs == timestampNs }?.let { return it }
                // Un résultat plus récent que l'image : celui de l'image ne viendra plus.
                if (items.isNotEmpty() && items.last().timestampNs > timestampNs) return null
                if (left <= 0) return null
                left = arrived.awaitNanos(left)
            }
        }
    }

    fun clear() = lock.withLock { items.clear() }
}

/**
 * Poste de remise « dernière image seulement » entre le fil de l'ImageReader et le fil de
 * traitement : file de longueur 1. Une image encore en attente quand une plus récente arrive est
 * rendue ([onDrop], c.-à-d. `close()`) et COMPTÉE dans [dropped] : jamais d'accumulation.
 */
class LatestSlot<T : Any>(private val onDrop: (T) -> Unit) {
    private val ref = AtomicReference<T?>(null)
    private val signal = Semaphore(0)
    val offered = AtomicLong()
    val dropped = AtomicLong()

    fun offer(item: T) {
        offered.incrementAndGet()
        val old = ref.getAndSet(item)
        if (old != null) {
            dropped.incrementAndGet()
            onDrop(old)
        }
        signal.release()
    }

    /** Prend l'élément en attente ; attend au plus `timeoutMs`. */
    fun take(timeoutMs: Long): T? {
        if (!signal.tryAcquire(timeoutMs, TimeUnit.MILLISECONDS)) return null
        return ref.getAndSet(null)
    }

    /** Rend l'élément en attente (arrêt), sans le compter comme abandon. */
    fun drain() {
        ref.getAndSet(null)?.let(onDrop)
        signal.drainPermits()
    }
}

/** Cadence mesurée sur les N derniers horodatages capteur. */
class FpsMeter(private val capacity: Int = 64) {
    private val ts = LongArray(capacity)
    private var count = 0
    private var head = 0

    @Synchronized
    fun add(timestampNs: Long) {
        ts[head] = timestampNs
        head = (head + 1) % capacity
        if (count < capacity) count++
    }

    /** Images par seconde sur la fenêtre ; null si moins de 2 images. */
    @Synchronized
    fun fps(): Double? {
        if (count < 2) return null
        val newest = ts[(head - 1 + capacity) % capacity]
        val oldest = ts[(head - count + capacity) % capacity]
        val span = newest - oldest
        if (span <= 0) return null
        return (count - 1) * 1e9 / span
    }

    @Synchronized
    fun reset() {
        count = 0
        head = 0
    }
}
