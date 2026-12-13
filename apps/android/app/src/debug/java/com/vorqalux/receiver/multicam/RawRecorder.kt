package com.vorqalux.receiver.multicam

import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.SourceDescriptor
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.BufferedWriter
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.ByteBuffer
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

/**
 * Enregistrement BRUT pour rejeu hors ligne (DÉBOGAGE) : plan Y COMPLET d'UNE source, en plus du
 * décodage normal, au format `vqlab-capture-1` relu par l'outil hors ligne (`vorqalux
 * fast-decode`, lecteur `apps/cli/src/capture.rs`) : `luma.raw` (plans Y de largeur × hauteur
 * octets, rangées recopiées sans le pas de ligne), `frames.jsonl` (une ligne par image écrite :
 * champs du contrat, plus `image_timestamp_ns`, `row_stride_source`, `recorder_dropped_before`),
 * `meta.json` écrit EN DERNIER (un jeu sans `meta.json` est incomplet).
 *
 * Jamais d'attente sur le fil des images : [buffers] tampons préalloués ; image copiée dans un
 * tampon libre puis confiée au fil d'écriture `vq-mc-brut` par une file bornée ; sans tampon
 * libre, l'image est ABANDONNÉE et comptée ([recorderDropped]). Durée bornée ([maxDurationNs],
 * comptée sur l'horodatage des images depuis la première écrite) ; rien n'est enregistré avant
 * [arm] (départ réel de l'essai). Erreur d'écriture : enregistrement arrêté, jeu marqué
 * `incomplete`. Fichiers ouverts à la création : un dossier illisible échoue avant la caméra.
 */
class RawRecorder(
    val dir: File,
    val source: Int,
    val width: Int,
    val height: Int,
    private val periodNs: Long,
    private val maxDurationNs: Long,
    private val meta: RawMeta,
    buffers: Int = defaultBuffers(width, height),
    /** Faux : fil d'écriture démarré plus tard ([startWriter], ou [close]) ; pour les tests. */
    startWriterNow: Boolean = true,
    /**
     * Repère natif lu sur le fil des images (sans allocation) à chaque image confiée à l'écriture :
     * appels de soumission de la source au natif ; −1 inconnu.
     */
    private val nativeMark: java.util.function.LongSupplier = java.util.function.LongSupplier { -1L },
) {
    private class Slot(size: Int) {
        val data = ByteArray(size)
        var imageTs = 0L
        var sensorTs = -1L
        var exposureNs = -1L
        var iso = -1
        var skewNs = -1L
        var rowStride = 0
        var droppedByRecorder = 0L
    }

    private val plane = width * height
    private val free = ArrayBlockingQueue<Slot>(buffers)
    private val full = ArrayBlockingQueue<Slot>(buffers)
    private val luma: FileOutputStream
    private val frames: BufferedWriter

    @Volatile private var armed = false
    @Volatile private var closed = false
    @Volatile private var firstTs = Long.MIN_VALUE
    @Volatile private var reachedEnd = false
    private var pendingDrops = 0L

    /** Images abandonnées par l'enregistreur (aucun tampon libre), jamais attendues. */
    val recorderDropped = AtomicLong()

    /** Images remises par la caméra pendant l'enregistrement (écrites + abandonnées). */
    val offered = AtomicLong()

    /** Images écrites. */
    val written = AtomicLong()

    /** Images de la source refusées pour une taille différente de celle du plan. */
    val wrongSize = AtomicLong()

    @Volatile var error: String? = null
        private set

    /** Première et dernière image confiée à l'écriture : horodatage d'image et repère natif (−1 : aucune). */
    val firstImageTs = AtomicLong(-1)
    val firstNativeMark = AtomicLong(-1)
    val lastImageTs = AtomicLong(-1)
    val lastNativeMark = AtomicLong(-1)

    private var lastWrittenTs: Long? = null
    private var bytes = 0L

    private val writer = Thread({ loop() }, "vq-mc-brut").apply { isDaemon = true }
    private val writerStarted = java.util.concurrent.atomic.AtomicBoolean(false)

    init {
        require(width > 0 && height > 0) { "dimensions invalides ${width}x$height" }
        dir.mkdirs()
        require(!File(dir, META).exists()) { "enregistrement déjà présent dans ${dir.name}" }
        luma = FileOutputStream(File(dir, LUMA))
        frames = File(dir, FRAMES).bufferedWriter()
        repeat(buffers) { free.add(Slot(plane)) }
        if (startWriterNow) startWriter()
    }

    fun startWriter() {
        if (writerStarted.compareAndSet(false, true)) writer.start()
    }

    /** Départ : les images suivantes sont enregistrées (au plus [maxDurationNs]). */
    fun arm() {
        armed = true
    }

    val isArmed: Boolean get() = armed

    /** Vrai une fois la durée atteinte (ou après erreur, ou fermeture). */
    val done: Boolean get() = reachedEnd || error != null || closed

    /**
     * Fil des images : copie (rangées utiles seulement) dans un tampon libre ou abandon compté.
     * La position du tampon [y] est rendue telle quelle.
     */
    fun offer(y: ByteBuffer, w: Int, h: Int, rowStride: Int, pixelStride: Int, imageTs: Long, sensorTs: Long, exposureNs: Long, iso: Int, skewNs: Long) {
        if (!armed || done) return
        if (w != width || h != height) {
            wrongSize.incrementAndGet()
            return
        }
        if (firstTs == Long.MIN_VALUE) firstTs = imageTs
        if (imageTs - firstTs >= maxDurationNs) {
            reachedEnd = true
            return
        }
        offered.incrementAndGet()
        val slot = free.poll()
        if (slot == null) {
            recorderDropped.incrementAndGet()
            synchronized(this) { pendingDrops++ }
            return
        }
        if (!copyPlane(y, w, h, rowStride, pixelStride, slot.data)) {
            free.offer(slot)
            recorderDropped.incrementAndGet()
            synchronized(this) { pendingDrops++ }
            return
        }
        slot.imageTs = imageTs
        slot.sensorTs = sensorTs
        slot.exposureNs = exposureNs
        slot.iso = iso
        slot.skewNs = skewNs
        slot.rowStride = rowStride
        slot.droppedByRecorder = synchronized(this) { pendingDrops.also { pendingDrops = 0 } }
        val mark = nativeMark.getAsLong()
        if (firstImageTs.compareAndSet(-1, imageTs)) firstNativeMark.set(mark)
        lastImageTs.set(imageTs)
        lastNativeMark.set(mark)
        full.offer(slot) // toujours de la place : autant de cases que de tampons
    }

    private fun loop() {
        while (true) {
            val slot = full.poll(100, TimeUnit.MILLISECONDS)
            if (slot == null) {
                if (closed) return
                continue
            }
            try {
                if (error == null) write(slot)
            } catch (e: IOException) {
                error = "écriture : ${e.message}"
            } finally {
                free.offer(slot)
            }
        }
    }

    private fun write(s: Slot) {
        val offset = bytes
        luma.write(s.data, 0, plane)
        bytes += plane
        val idx = written.get()
        val dropped = droppedBefore(lastWrittenTs, s.imageTs, periodNs)
        lastWrittenTs = s.imageTs
        frames.write(
            frameLine(idx, if (s.sensorTs >= 0) s.sensorTs else s.imageTs, s.imageTs, s.exposureNs, s.iso, s.skewNs, offset, dropped, s.rowStride, s.droppedByRecorder),
        )
        frames.write("\n")
        written.incrementAndGet()
    }

    /**
     * Fin (fil de l'essai, BLOQUANT au plus [timeoutMs]) : file vidée, fichiers fermés, `meta.json`
     * écrit EN DERNIER. Rend la section `enregistrement_brut` du rapport.
     */
    fun close(timeoutMs: Long = 15_000): JsonObject {
        armed = false
        startWriter()
        val t0 = System.currentTimeMillis()
        while (full.isNotEmpty() && System.currentTimeMillis() - t0 < timeoutMs && error == null) Thread.sleep(20)
        closed = true
        writer.join(timeoutMs)
        // Restées en file (écriture trop lente, ou image déposée pendant la fermeture) : comptées, pas écrites.
        val late = full.size
        full.clear()
        try {
            frames.close()
        } catch (e: IOException) {
            if (error == null) error = "fermeture de frames.jsonl : ${e.message}"
        }
        try {
            luma.fd.sync()
            luma.close()
        } catch (e: IOException) {
            if (error == null) error = "fermeture de luma.raw : ${e.message}"
        }
        val incomplete = error != null || late > 0
        val count = written.get()
        try {
            writeMeta(count, incomplete)
        } catch (e: IOException) {
            if (error == null) error = "meta.json : ${e.message}"
        }
        return buildJsonObject {
            put("format", FORMAT)
            put("dossier", dir.name)
            put("source", source)
            put("largeur", width)
            put("hauteur", height)
            put("images_ecrites", count)
            put("octets_luma", bytes)
            put("images_remises", offered.get())
            put("images_abandonnees_enregistreur", recorderDropped.get())
            put("images_non_ecrites_a_la_fin", late)
            put("images_taille_differente", wrongSize.get())
            put("duree_bornee_s", maxDurationNs / 1e9)
            put("duree_atteinte", reachedEnd)
            put("incomplet", incomplete)
            put("erreur", error?.let { JsonPrimitive(it) } ?: JsonNull)
            put("premiere_image_ts_ns", firstImageTs.get())
            put("premiere_image_soumissions_natif", firstNativeMark.get())
            put("derniere_image_ts_ns", lastImageTs.get())
            put("derniere_image_soumissions_natif", lastNativeMark.get())
            put("note", "plan Y complet d'une source, rangées sans pas de ligne ; rejeu : vorqalux-lab fast-decode sur ce dossier ; " +
                "*_soumissions_natif : appels de soumission de la source au natif au moment de l'image (repère exact pour aligner le rejeu)")
        }
    }

    private fun writeMeta(count: Long, incomplete: Boolean) {
        val o = buildJsonObject {
            put("format", FORMAT)
            put("device", meta.device)
            put("camera_id", meta.cameraId)
            put("width", width)
            put("height", height)
            put("chroma", false)
            put("fps_target", meta.fpsTarget)
            put("exposure_ns_requested", meta.exposureNsRequested?.let { JsonPrimitive(it) } ?: JsonNull)
            put("iso_requested", meta.isoRequested?.let { JsonPrimitive(it) } ?: JsonNull)
            put("focus_mode", meta.focusMode)
            put("notes", meta.notes)
            put("frame_count", count)
            if (incomplete) put("incomplete", true)
            // Extensions (tolérées par le lecteur) : origine multicapteur.
            put("source", source)
            put("recorder_dropped", recorderDropped.get())
            put(
                "timestamps",
                "sensor_timestamp_ns = SENSOR_TIMESTAMP physique de la source (exact ou estimé) s'il est connu, sinon horodatage de l'image ; " +
                    "image_timestamp_ns = horodatage de l'image (base de dropped_before)",
            )
        }
        val tmp = File(dir, "$META.tmp")
        tmp.writeText(o.toString() + "\n")
        if (!tmp.renameTo(File(dir, META))) throw IOException("renommage de meta.json impossible")
    }

    companion object {
        const val FORMAT = "vqlab-capture-1"
        const val META = "meta.json"
        const val FRAMES = "frames.jsonl"
        const val LUMA = "luma.raw"

        /** Réserve d'espace libre laissée sur le stockage (comme la capture du labo). */
        const val FREE_RESERVE_BYTES = 2L shl 30

        /** Mémoire des tampons visée (octets) ; entre 3 et 8 tampons. */
        private const val BUFFER_BUDGET = 64L shl 20

        fun defaultBuffers(width: Int, height: Int): Int = (BUFFER_BUDGET / (width.toLong() * height).coerceAtLeast(1)).toInt().coerceIn(3, 8)

        /** Octets prévus : plans Y à la cadence visée sur la durée, plus 5 % (index, marge). */
        fun plannedBytes(width: Int, height: Int, fps: Int, seconds: Int): Long =
            width.toLong() * height * fps.coerceAtLeast(1) * seconds * 105 / 100

        /** Refus motivé si l'espace libre ne garde pas la réserve après l'enregistrement ; null sinon. */
        fun checkSpace(plannedBytes: Long, freeBytes: Long?, reserveBytes: Long = FREE_RESERVE_BYTES): String? = when {
            freeBytes == null -> "espace libre illisible : enregistrement brut refusé"
            freeBytes - plannedBytes < reserveBytes ->
                "espace libre insuffisant pour l'enregistrement brut : ${freeBytes shr 20} Mio libres, ${plannedBytes shr 20} Mio prévus, " +
                    "réserve ${reserveBytes shr 20} Mio"
            else -> null
        }

        /** Images perdues avant celle-ci : round(Δt / période) − 1, jamais négatif (contrat vqlab-capture-1). */
        fun droppedBefore(prevTs: Long?, ts: Long, periodNs: Long): Long {
            if (prevTs == null || periodNs <= 0) return 0
            val delta = ts - prevTs
            if (delta <= 0) return 0
            return ((delta + periodNs / 2) / periodNs - 1).coerceAtLeast(0)
        }

        /** Copie les rangées utiles (sans le pas de ligne) dans [out] (largeur × hauteur). Faux si le tampon est trop court. */
        fun copyPlane(y: ByteBuffer, w: Int, h: Int, rowStride: Int, pixelStride: Int, out: ByteArray): Boolean {
            if (pixelStride <= 0 || rowStride <= 0) return false
            val lastByte = (h - 1).toLong() * rowStride + (w - 1).toLong() * pixelStride
            if (lastByte >= y.limit()) return false
            val pos = y.position()
            try {
                if (pixelStride == 1) {
                    for (r in 0 until h) {
                        y.position(r * rowStride)
                        y.get(out, r * w, w)
                    }
                } else {
                    var o = 0
                    for (r in 0 until h) {
                        val base = r * rowStride
                        for (c in 0 until w) out[o++] = y.get(base + c * pixelStride)
                    }
                }
            } finally {
                y.position(pos)
            }
            return true
        }

        /** Une ligne de frames.jsonl : champs du contrat dans son ordre, puis les extensions. */
        fun frameLine(
            index: Long,
            sensorTs: Long,
            imageTs: Long,
            exposureNs: Long,
            iso: Int,
            skewNs: Long,
            lumaOffset: Long,
            droppedBefore: Long,
            rowStride: Int,
            recorderDroppedBefore: Long,
        ): String = buildJsonObject {
            put("index", index)
            put("sensor_timestamp_ns", sensorTs)
            put("exposure_ns", if (exposureNs >= 0) JsonPrimitive(exposureNs) else JsonNull)
            put("iso", if (iso >= 0) JsonPrimitive(iso) else JsonNull)
            put("frame_duration_ns", JsonNull)
            put("rolling_shutter_skew_ns", if (skewNs >= 0) JsonPrimitive(skewNs) else JsonNull)
            put("focus_distance", JsonNull)
            put("luma_offset", lumaOffset)
            put("chroma_offset", JsonNull)
            put("dropped_before", droppedBefore)
            put("image_timestamp_ns", imageTs)
            put("row_stride_source", rowStride)
            put("recorder_dropped_before", recorderDroppedBefore)
        }.toString()
    }
}

/** Champs de `meta.json` connus au départ. */
data class RawMeta(
    val device: String,
    val cameraId: String,
    val fpsTarget: Int,
    val exposureNsRequested: Long?,
    val isoRequested: Int?,
    val focusMode: String,
    val notes: String,
)

/**
 * Enveloppe du puits : l'image est d'abord remise au puits enveloppé (décodage normal), puis
 * recopiée par l'enregistreur si elle vient de la source enregistrée.
 */
class RawRecordingSink(private val inner: SensorFrameSink, private val recorder: RawRecorder) : SensorFrameSink {
    override fun onFrame(
        source: Int,
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        timestampNs: Long,
        sensorTimestampNs: Long,
        exposureNs: Long,
        iso: Int,
        skewNs: Long,
        captureNumber: Long,
        generation: Int,
    ): Int {
        val rc = inner.onFrame(source, yPlane, width, height, rowStride, pixelStride, timestampNs, sensorTimestampNs, exposureNs, iso, skewNs, captureNumber, generation)
        if (source == recorder.source) recorder.offer(yPlane, width, height, rowStride, pixelStride, timestampNs, sensorTimestampNs, exposureNs, iso, skewNs)
        return rc
    }

    override fun onSourcesConfigured(generation: Int, sources: List<SourceDescriptor>) = inner.onSourcesConfigured(generation, sources)

    override fun onCrop(source: Int, cropLeft: Int, cropTop: Int, cropRight: Int, cropBottom: Int) =
        inner.onCrop(source, cropLeft, cropTop, cropRight, cropBottom)
}
