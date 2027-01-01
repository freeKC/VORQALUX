package com.vorqalux.receiver.engine

import android.util.Log
import com.vorqalux.receiver.camera.multi.CapturePlan
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.SourceDescriptor
import com.vorqalux.receiver.camera.multi.StreamFormat
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.core.Snapshot
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.nio.ByteBuffer
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLongArray

/**
 * Puits d'images NATIF de l'acquisition multicapteur (outils de DÉBOGAGE, ancien pont
 * [BridgeFastEngine]) : UNE session rapide FF1 ([engine], ouverte par l'appelant) reçoit les images de toutes les sources par nativeFastSubmitFrameSource (ABI
 * 2.1). La session et sa progression appartiennent à l'appelant : elles survivent à tous les
 * redémarrages et replis de la caméra.
 *
 * - [prepare] (fil de l'essai, BLOQUANT) : exige `abi_minor` ≥ [NativeCore.ABI_MINOR], déclare chaque
 *   source du plan (indice natif = indice de l'application, [SourceMapping]) avec sa description,
 *   puis arrête la source native 0 créée d'office si le capteur s0 n'est pas choisi.
 * - [onFrame] (fils des images) : soumission sans attente, code compté par source et par cause
 *   ([SourceSubmitCodes]), traduit en accepté ou refusé ; aucune allocation.
 * - [onSourcesConfigured] (fil de contrôle) : nouvelle génération ; la description (génération)
 *   est redéclarée et toute source disparue du plan (repli du chien de garde) est ARRÊTÉE côté
 *   natif ; ces appels bloquants partent sur le fil `vq-mc-natif`, jamais sur le fil de contrôle.
 * - Horodatage remis au natif : celui de l'IMAGE par défaut ; [sensorTimestamps] vrai : le
 *   SENSOR_TIMESTAMP PHYSIQUE de la source quand il est connu (exact ou estimé, voir
 *   [SensorFrameSink]). La numérotation des captures reste calculée sur l'horodatage de l'image.
 *   L'écart physique − image est TOUJOURS tracé ([PhysicalGap]), qu'il soit remis ou non.
 */
class NativeMultiSink(
    private val engine: BridgeFastEngine,
    private val plan: CapturePlan,
    private val shape: PipelineShape,
    private val onEvent: (String) -> Unit = {},
    /** Vrai : horodatage physique remis au natif quand il est connu ; faux (défaut) : horodatage de l'image. */
    val sensorTimestamps: Boolean = false,
    /** Source déclarée exemptée de veille (`"standby_exempt": true`) ; null : aucune. */
    private val standbyExempt: Int? = null,
) : SensorFrameSink {
    private val n = SourceMapping.MAX_SOURCES
    private val k = SourceSubmitCodes.NAMES.size

    /** Codes de soumission par source : indice `source * NAMES.size + cause`. */
    val codes = AtomicLongArray(n * k)

    /** Durée maximale de l'appel JNI de soumission, par source (ns). */
    val maxSubmitNs = AtomicLongArray(n)

    /** Numérotation des captures par l'application (même méthode que le chemin de production). */
    private val numbering = CaptureNumbering(1_000_000_000L / plan.fps.coerceAtLeast(1))

    /** Images remises au natif avec l'horodatage physique (exact ou estimé), par source. */
    val submittedPhysical = AtomicLongArray(n)

    /** Écart horodatage physique − horodatage de l'image, tracé pour TOUTES les images où il est connu. */
    val physicalGap = PhysicalGap(n)

    /** Appels de soumission par source (repère de l'enregistrement brut). */
    val submitCalls = AtomicLongArray(n)

    /** Dernier numéro d'image Camera2 vu à l'image (donnée de trace ; −1 inconnu), par source. */
    val lastCamera2Number = AtomicLongArray(SourceMapping.MAX_SOURCES).also { a -> for (i in 0 until a.length()) a.set(i, -1) }

    private val native = Executors.newSingleThreadExecutor { r -> Thread(r, "vq-mc-natif").apply { isDaemon = true } }
    private val declared = HashSet<Int>()
    private var active: Set<Int> = emptySet()

    /** Erreurs des appels natifs asynchrones (redéclaration, arrêt), pour le rapport. */
    val errors = ConcurrentLinkedQueue<String>()

    /** Sources arrêtées côté natif après un repli. */
    val stopped = ConcurrentLinkedQueue<Int>()

    /** Mise en place BLOQUANTE (avant la caméra). Lève une exception motivée en cas d'échec. */
    fun prepare() {
        val h = engine.handle
        check(h != 0L) { "[NO_ACTIVE_SESSION] session rapide non ouverte" }
        val v = Snapshot.json.parseToJsonElement(NativeCore.nativeVersion()).jsonObject
        val minor = v["abi_minor"]?.jsonPrimitive?.int ?: 0
        check(minor >= NativeCore.ABI_MINOR) { "bibliothèque native sans sources multiples (abi_minor $minor < ${NativeCore.ABI_MINOR})" }
        for (sp in plan.streams) {
            require(sp.format == StreamFormat.YUV) { "source ${sp.source} : format ${sp.format.label}, le décodage exige YUV" }
            val idx = SourceMapping.nativeIndex(sp.source)
            // La source 0 tourne déjà (créée par nativeFastCreate avec la même forme) : description seule.
            val json = sourceDeclareJson(sp, null, plan.syncType, if (idx == 0) null else shape, exemptFor(sp.source))
            NativeCore.nativeFastDeclareSource(h, idx, json)
            declared += idx
            onEvent("source native $idx déclarée : $json")
        }
        if (SourceMapping.nativeZeroUnused(plan.sources)) {
            NativeCore.nativeFastStopSource(h, 0)
            onEvent("source native 0 (créée d'office) arrêtée : capteur s0 non choisi")
        }
        active = plan.sources.toSet()
    }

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
    ): Int = SourceSubmitCodes.toSink(
        submitRaw(source, yPlane, width, height, rowStride, pixelStride, timestampNs, sensorTimestampNs, exposureNs, iso, skewNs, captureNumber, generation),
    )

    /** Comme [onFrame], mais rend le code NATIF (veille distinguée de l'acceptation). */
    fun submitRaw(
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
        if (source !in 0 until n) return NativeCore.E_INVALID_ARGUMENT
        if (sensorTimestampNs >= 0) physicalGap.add(source, sensorTimestampNs - timestampNs)
        submitCalls.incrementAndGet(source)
        val h = engine.handle
        val rc = if (h == 0L) {
            NativeCore.E_CLOSED
        } else {
            val t0 = System.nanoTime()
            // Le numéro Camera2 n'est connu que si le résultat précède l'image : jamais transmis
            // au natif (mélange connu / inconnu = fausses pertes) ; il reste dans la trace.
            if (captureNumber >= 0) lastCamera2Number.set(source, captureNumber)
            // Numérotation sur l'horodatage de l'IMAGE ; horodatage remis : physique s'il est connu.
            val number = numbering.next(source, generation, timestampNs)
            val ts = submittedTimestamp(sensorTimestamps, timestampNs, sensorTimestampNs)
            if (sensorTimestamps && sensorTimestampNs >= 0) submittedPhysical.incrementAndGet(source)
            val r = submitNative(h, SourceMapping.nativeIndex(source), yPlane, width, height, rowStride, pixelStride, ts, exposureNs, iso, skewNs, number, generation)
            val dt = System.nanoTime() - t0
            if (dt > maxSubmitNs.get(source)) maxSubmitNs.set(source, dt)
            r
        }
        codes.incrementAndGet(source * k + SourceSubmitCodes.index(rc))
        return rc
    }

    /**
     * SEUL appel de nativeFastSubmitFrameSource de l'application : un changement de signature JNI ne
     * touche que cette fonction. [captureNumber] (numéro d'image Camera2 du résultat associé, −1
     * inconnu : un saut compte des pertes caméra de la source) et [generation] (génération de la
     * session de capture, −1 inconnue : un changement fait repartir la numérotation côté natif)
     * sont transmis tels quels.
     */
    private fun submitNative(
        handle: Long,
        nativeIndex: Int,
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        timestampNs: Long,
        exposureNs: Long,
        iso: Int,
        skewNs: Long,
        captureNumber: Long,
        generation: Int,
    ): Int = NativeCore.nativeFastSubmitFrameSource(
        handle, nativeIndex, yPlane, width, height, rowStride, pixelStride, timestampNs, exposureNs, iso, skewNs, captureNumber, generation,
    )

    override fun onSourcesConfigured(generation: Int, sources: List<SourceDescriptor>) {
        val now = sources.map { it.source }.toSet()
        val gone = active - now
        active = now
        val streams = plan.streams.filter { it.source in now }
        // Après drain() (fin d'essai), un rappel tardif ne doit jamais lever d'exception sur le
        // fil de contrôle (arrêt du processus) : il est ignoré et noté.
        if (native.isShutdown) {
            errors += "génération $generation annoncée après la fin des appels natifs : ignorée"
            return
        }
        try {
            native.execute {
                val h = engine.handle
                if (h == 0L) return@execute
                for (s in gone) {
                    try {
                        NativeCore.nativeFastStopSource(h, SourceMapping.nativeIndex(s))
                        stopped += s
                        onEvent("source native $s arrêtée (repli, génération $generation) ; sa progression est conservée")
                    } catch (e: Exception) {
                        errors += "arrêt de la source native $s : ${e.message}"
                    }
                }
                for (sp in streams) {
                    try {
                        NativeCore.nativeFastDeclareSource(h, SourceMapping.nativeIndex(sp.source), sourceDeclareJson(sp, generation, plan.syncType, null, exemptFor(sp.source)))
                    } catch (e: Exception) {
                        errors += "redéclaration de la source native ${sp.source} : ${e.message}"
                    }
                }
            }
        } catch (e: java.util.concurrent.RejectedExecutionException) {
            errors += "génération $generation annoncée pendant la fin des appels natifs : ignorée"
        }
    }

    private fun exemptFor(source: Int): Boolean? = if (standbyExempt == null) null else source == standbyExempt

    /** Comptes de codes d'une source (nom → nombre, non nuls seulement). */
    fun codeCounts(source: Int): Map<String, Long> {
        val out = linkedMapOf<String, Long>()
        for (i in 0 until k) {
            val v = codes.get(source * k + i)
            if (v > 0) out[SourceSubmitCodes.NAMES[i]] = v
        }
        return out
    }

    /** Attend la fin des appels natifs en cours (avant finalisation). */
    fun drain(timeoutMs: Long = 10_000) {
        native.shutdown()
        if (!native.awaitTermination(timeoutMs, TimeUnit.MILLISECONDS)) Log.w(TAG, "appels natifs encore en cours après $timeoutMs ms")
    }

    companion object {
        private const val TAG = "VQ-MC"

        /** Horodatage remis au natif : le physique s'il est demandé et connu (≥ 0), sinon celui de l'image. */
        fun submittedTimestamp(sensorTimestamps: Boolean, imageTsNs: Long, sensorTsNs: Long): Long =
            if (sensorTimestamps && sensorTsNs >= 0) sensorTsNs else imageTsNs
    }
}

/**
 * Écart horodatage physique − horodatage de l'image par source (µs) : cumuls (nombre, somme,
 * somme des carrés) et extrêmes de la fenêtre courante (remise à zéro à chaque lecture,
 * [window]). Atomiques, aucune allocation sur le fil des images.
 */
class PhysicalGap(val n: Int) {
    val count = AtomicLongArray(n)
    val sumUs = AtomicLongArray(n)
    val sumSqUs = AtomicLongArray(n)
    private val wMin = AtomicLongArray(n).also { a -> for (i in 0 until n) a.set(i, Long.MAX_VALUE) }
    private val wMax = AtomicLongArray(n).also { a -> for (i in 0 until n) a.set(i, Long.MIN_VALUE) }

    fun add(source: Int, gapNs: Long) {
        if (source !in 0 until n) return
        val us = gapNs / 1_000
        count.incrementAndGet(source)
        sumUs.addAndGet(source, us)
        sumSqUs.addAndGet(source, us * us)
        wMin.accumulateAndGet(source, us) { a, b -> minOf(a, b) }
        wMax.accumulateAndGet(source, us) { a, b -> maxOf(a, b) }
    }

    fun meanUs(source: Int): Double? = count.get(source).takeIf { it > 0 }?.let { sumUs.get(source).toDouble() / it }

    fun sdUs(source: Int): Double? {
        val k = count.get(source)
        if (k < 2) return null
        val m = sumUs.get(source).toDouble() / k
        return kotlin.math.sqrt(((sumSqUs.get(source).toDouble() / k) - m * m).coerceAtLeast(0.0))
    }

    /** Extrêmes (µs) depuis la lecture précédente, puis remise à zéro ; null sans valeur. */
    fun window(source: Int): Pair<Long, Long>? {
        val lo = wMin.getAndSet(source, Long.MAX_VALUE)
        val hi = wMax.getAndSet(source, Long.MIN_VALUE)
        return if (lo == Long.MAX_VALUE) null else lo to hi
    }
}
