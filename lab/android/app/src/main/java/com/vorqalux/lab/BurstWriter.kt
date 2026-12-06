package com.vorqalux.lab

import java.io.BufferedOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.channels.FileChannel
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/** Tampon d'une image (réutilisé d'une rafale à l'autre). */
class Slot(val luma: ByteBuffer, val chroma: ByteBuffer?) {
    @Volatile var timestampNs: Long = 0
}

/**
 * Réserve de tampons directs réutilisés : la copie (fil lecteur) prend un tampon libre, l'écriture
 * (fil d'écriture) le rend. Aucune allocation pendant une rafale.
 */
class SlotPool(val slotCount: Int, val lumaBytes: Int, val chromaBytes: Int) {
    private val slots: List<Slot> = List(slotCount) {
        Slot(ByteBuffer.allocateDirect(lumaBytes), if (chromaBytes > 0) ByteBuffer.allocateDirect(chromaBytes) else null)
    }
    val free = ArrayBlockingQueue<Slot>(slotCount)

    init {
        reset()
    }

    fun reset() {
        free.clear()
        free.addAll(slots)
    }

    val slotBytes: Long get() = lumaBytes.toLong() + chromaBytes
    val totalBytes: Long get() = slotBytes * slotCount

    fun fits(luma: Int, chroma: Int, count: Int): Boolean = luma == lumaBytes && chroma == chromaBytes && count <= slotCount
}

/** Magasin des métadonnées de capture d'une rafale, indexé par horodatage capteur. */
class MetaStore {
    private val lock = ReentrantLock()
    private val arrived = lock.newCondition()
    private val map = HashMap<Long, FrameMeta>()
    private var newest = Long.MIN_VALUE

    fun put(m: FrameMeta) = lock.withLock {
        map[m.timestampNs] = m
        if (m.timestampNs > newest) newest = m.timestampNs
        arrived.signalAll()
    }

    /**
     * Retire et rend la métadonnée de `ts` ; attend au plus `timeoutMs`. Abandonne plus tôt si des
     * résultats plus récents de `giveUpAfterNs` sont déjà arrivés (résultat perdu par le HAL).
     */
    fun take(ts: Long, timeoutMs: Long, giveUpAfterNs: Long): FrameMeta? {
        var left = TimeUnit.MILLISECONDS.toNanos(timeoutMs)
        lock.withLock {
            while (true) {
                map.remove(ts)?.let { return it }
                if (newest != Long.MIN_VALUE && newest - ts > giveUpAfterNs) return null
                if (left <= 0) return null
                left = arrived.awaitNanos(left)
            }
        }
    }

    /** Oublie les métadonnées antérieures à `ts` (images non enregistrées). */
    fun pruneBefore(ts: Long) = lock.withLock { map.keys.removeAll { it < ts } }

    fun clear() = lock.withLock {
        map.clear()
        newest = Long.MIN_VALUE
    }
}

/** Bilan du fil d'écriture. */
class WriterResult(
    val framesWritten: Long,
    val bytesWritten: Long,
    val writeCallNs: Long,
    val wallNs: Long,
    val fsyncNs: Long,
    val droppedTotal: Long,
    val maxDroppedRun: Int,
    val gapsWithDrops: Long,
    val metaMissing: Long,
    val maxQueued: Int,
    val firstTs: Long?,
    val lastTs: Long?,
    val firstMeta: FrameMeta?,
    val lastMeta: FrameMeta?,
    val exposures: LongArray,
    val isos: IntArray,
    val frameDurations: LongArray,
    val skews: LongArray,
    val focus: DoubleArray,
    val intervals: LongArray,
    val error: String?,
)

/**
 * Fil d'écriture séquentielle d'une rafale : luma.raw, chroma.raw, frames.jsonl. Reçoit des
 * tampons remplis (ordre capteur), attend leur TotalCaptureResult, calcule dropped_before d'après
 * les horodatages capteur, écrit, puis rend le tampon à la réserve.
 */
class BurstWriter(
    private val dir: File,
    private val pool: SlotPool,
    private val chroma: Boolean,
    private val nominalPeriodNs: Long,
    private val metas: MetaStore,
) {
    private val filled = ArrayBlockingQueue<Slot>(pool.slotCount)
    @Volatile private var inputClosed = false
    @Volatile var error: String? = null
        private set
    @Volatile var framesWritten: Long = 0
        private set
    @Volatile var bytesWritten: Long = 0
        private set
    @Volatile var writeCallNs: Long = 0
        private set
    @Volatile var droppedTotal: Long = 0
        private set
    @Volatile private var result: WriterResult? = null
    private val thread = Thread({ run() }, "vqlab-writer")

    private lateinit var lumaCh: FileChannel
    private var chromaCh: FileChannel? = null
    private lateinit var jsonlFos: FileOutputStream
    private lateinit var jsonl: BufferedOutputStream

    /** Ouvre les fichiers (lève IOException) et démarre le fil. */
    fun start() {
        if (!dir.isDirectory && !dir.mkdirs()) throw IOException("création de $dir impossible")
        lumaCh = FileOutputStream(File(dir, CaptureFormat.LUMA)).channel
        if (chroma) chromaCh = FileOutputStream(File(dir, CaptureFormat.CHROMA)).channel
        jsonlFos = FileOutputStream(File(dir, CaptureFormat.FRAMES))
        jsonl = BufferedOutputStream(jsonlFos, 1 shl 16)
        thread.priority = Thread.NORM_PRIORITY + 1
        thread.start()
    }

    /** Remet un tampon rempli (fil lecteur). Ne bloque pas : la file a la taille de la réserve. */
    fun submit(slot: Slot) {
        if (!filled.offer(slot)) {
            // Impossible si chaque tampon vient de la réserve ; rendu par sécurité.
            pool.free.offer(slot)
        }
    }

    fun queued(): Int = filled.size

    /** Plus aucune image : le fil vide la file, synchronise et se termine. */
    fun finishInput() {
        inputClosed = true
    }

    /** Attend la fin du fil (au plus `timeoutMs`) et rend le bilan, ou null si pas fini. */
    fun await(timeoutMs: Long): WriterResult? {
        thread.join(timeoutMs)
        return result
    }

    private fun run() {
        val t0 = System.nanoTime()
        var prevTs: Long? = null
        var index = 0L
        var metaMissing = 0L
        var maxQueued = 0
        var maxRun = 0
        var gaps = 0L
        var firstTs: Long? = null
        var firstMeta: FrameMeta? = null
        var lastMeta: FrameMeta? = null
        val exposures = LongList()
        val isos = LongList()
        val durations = LongList()
        val skews = LongList()
        val focus = ArrayList<Double>()
        val intervals = LongList()
        val lumaBytes = pool.lumaBytes.toLong()
        val chromaBytes = pool.chromaBytes.toLong()
        var fsyncNs = 0L
        try {
            while (true) {
                val q = filled.size
                if (q > maxQueued) maxQueued = q
                val slot = filled.poll(50, TimeUnit.MILLISECONDS)
                if (slot == null) {
                    if (inputClosed && filled.isEmpty()) break
                    continue
                }
                try {
                    if (error != null) continue // après une erreur d'E/S : on vide sans écrire
                    val ts = slot.timestampNs
                    val meta = metas.take(ts, META_WAIT_MS, 4 * nominalPeriodNs)
                    if (meta == null) metaMissing++
                    val period = meta?.frameDurationNs?.takeIf { it > 0 } ?: nominalPeriodNs
                    val dropped = CaptureFormat.droppedBefore(prevTs, ts, period)
                    if (dropped > 0) {
                        gaps++
                        if (dropped > maxRun) maxRun = dropped
                    }
                    prevTs?.let { intervals.add(ts - it) }
                    val w0 = System.nanoTime()
                    slot.luma.clear()
                    writeFully(lumaCh, slot.luma)
                    val ch = chromaCh
                    val cbuf = slot.chroma
                    if (ch != null && cbuf != null) {
                        cbuf.clear()
                        writeFully(ch, cbuf)
                    }
                    writeCallNs += System.nanoTime() - w0
                    val line = CaptureFormat.frameLine(
                        index, ts, meta, index * lumaBytes, if (chroma) index * chromaBytes else null, dropped,
                    )
                    jsonl.write(line.toByteArray(Charsets.UTF_8))
                    jsonl.write('\n'.code)
                    if (firstTs == null) {
                        firstTs = ts
                        firstMeta = meta
                    }
                    if (meta != null) {
                        lastMeta = meta
                        meta.exposureNs?.let { exposures.add(it) }
                        meta.iso?.let { isos.add(it.toLong()) }
                        meta.frameDurationNs?.let { durations.add(it) }
                        meta.rollingShutterSkewNs?.let { skews.add(it) }
                        meta.focusDistance?.let { focus.add(it.toDouble()) }
                    }
                    droppedTotal += dropped
                    prevTs = ts
                    index++
                    framesWritten = index
                    bytesWritten += lumaBytes + if (chroma) chromaBytes else 0
                } catch (e: IOException) {
                    error = "écriture : ${e.message}"
                } finally {
                    pool.free.offer(slot)
                }
            }
            jsonl.flush()
            val f0 = System.nanoTime()
            lumaCh.force(false)
            chromaCh?.force(false)
            jsonlFos.fd.sync()
            fsyncNs = System.nanoTime() - f0
        } catch (e: IOException) {
            if (error == null) error = "écriture : ${e.message}"
        } catch (e: InterruptedException) {
            if (error == null) error = "fil d'écriture interrompu"
        } finally {
            try {
                jsonl.close()
            } catch (_: IOException) {
            }
            try {
                lumaCh.close()
            } catch (_: IOException) {
            }
            try {
                chromaCh?.close()
            } catch (_: IOException) {
            }
        }
        result = WriterResult(
            framesWritten = index,
            bytesWritten = bytesWritten,
            writeCallNs = writeCallNs,
            wallNs = System.nanoTime() - t0,
            fsyncNs = fsyncNs,
            droppedTotal = droppedTotal,
            maxDroppedRun = maxRun,
            gapsWithDrops = gaps,
            metaMissing = metaMissing,
            maxQueued = maxQueued,
            firstTs = firstTs,
            lastTs = prevTs,
            firstMeta = firstMeta,
            lastMeta = lastMeta,
            exposures = exposures.toArray(),
            isos = isos.toArray().map { it.toInt() }.toIntArray(),
            frameDurations = durations.toArray(),
            skews = skews.toArray(),
            focus = focus.toDoubleArray(),
            intervals = intervals.toArray(),
            error = error,
        )
    }

    private fun writeFully(ch: FileChannel, b: ByteBuffer) {
        while (b.hasRemaining()) ch.write(b)
    }

    companion object {
        /** Attente maximale du TotalCaptureResult d'une image (le fil d'écriture a du retard). */
        const val META_WAIT_MS = 400L
    }
}

/** Liste de Long sans boîtes. */
class LongList {
    private var a = LongArray(256)
    var size = 0
        private set

    fun add(v: Long) {
        if (size == a.size) a = a.copyOf(a.size * 2)
        a[size++] = v
    }

    fun toArray(): LongArray = a.copyOf(size)
}
