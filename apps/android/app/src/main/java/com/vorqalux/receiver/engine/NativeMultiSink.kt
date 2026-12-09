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
 * Puits d'images NATIF de l'acquisition multicapteur : UNE session rapide FF1 ([engine], ouverte
 * par l'appelant) reçoit les images de toutes les sources par nativeFastSubmitFrameSource (ABI
 * 2.1). La session et sa progression appartiennent à l'appelant : elles survivent à tous les
 * redémarrages et replis de la caméra.
 *
 * - [prepare] (avant la caméra, fil de l'essai, BLOQUANT) : exige `abi_minor` ≥ 1, déclare chaque
 *   source du plan (indice natif = indice de l'application, [SourceMapping]) avec sa description,
 *   puis arrête la source native 0 créée d'office si le capteur s0 n'est pas choisi.
 * - [onFrame] (fils des images) : soumission sans attente, code compté par source et par cause
 *   ([SourceSubmitCodes]), traduit en accepté ou refusé ; aucune allocation.
 * - [onSourcesConfigured] (fil de contrôle) : nouvelle génération ; la description (génération)
 *   est redéclarée et toute source disparue du plan (repli du chien de garde) est ARRÊTÉE côté
 *   natif ; ces appels bloquants partent sur le fil `vq-mc-natif`, jamais sur le fil de contrôle.
 */
class NativeMultiSink(
    private val engine: FastEngine,
    private val plan: CapturePlan,
    private val shape: PipelineShape,
    private val onEvent: (String) -> Unit = {},
) : SensorFrameSink {
    private val n = SourceMapping.MAX_SOURCES
    private val k = SourceSubmitCodes.NAMES.size

    /** Codes de soumission par source : indice `source * NAMES.size + cause`. */
    val codes = AtomicLongArray(n * k)

    /** Durée maximale de l'appel JNI de soumission, par source (ns). */
    val maxSubmitNs = AtomicLongArray(n)

    /** Numérotation des captures par l'application (même méthode que le chemin de production). */
    private val numbering = CaptureNumbering(1_000_000_000L / plan.fps.coerceAtLeast(1))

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
            val json = sourceDeclareJson(sp, null, plan.syncType, if (idx == 0) null else shape)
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
        exposureNs: Long,
        iso: Int,
        skewNs: Long,
        captureNumber: Long,
        generation: Int,
    ): Int {
        if (source !in 0 until n) return SensorFrameSink.REFUSED_BUSY
        val h = engine.handle
        val rc = if (h == 0L) {
            NativeCore.E_CLOSED
        } else {
            val t0 = System.nanoTime()
            // Le numéro Camera2 n'est connu que si le résultat précède l'image : jamais transmis
            // au natif (mélange connu / inconnu = fausses pertes) ; il reste dans la trace.
            if (captureNumber >= 0) lastCamera2Number.set(source, captureNumber)
            val number = numbering.next(source, generation, timestampNs)
            val r = submitNative(h, SourceMapping.nativeIndex(source), yPlane, width, height, rowStride, pixelStride, timestampNs, exposureNs, iso, skewNs, number, generation)
            val dt = System.nanoTime() - t0
            if (dt > maxSubmitNs.get(source)) maxSubmitNs.set(source, dt)
            r
        }
        codes.incrementAndGet(source * k + SourceSubmitCodes.index(rc))
        return SourceSubmitCodes.toSink(rc)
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
                        NativeCore.nativeFastDeclareSource(h, SourceMapping.nativeIndex(sp.source), sourceDeclareJson(sp, generation, plan.syncType, null))
                    } catch (e: Exception) {
                        errors += "redéclaration de la source native ${sp.source} : ${e.message}"
                    }
                }
            }
        } catch (e: java.util.concurrent.RejectedExecutionException) {
            errors += "génération $generation annoncée pendant la fin des appels natifs : ignorée"
        }
    }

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
    }
}
