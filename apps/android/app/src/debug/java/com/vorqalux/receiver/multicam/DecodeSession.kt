package com.vorqalux.receiver.multicam

import android.os.StatFs
import android.util.Log
import com.vorqalux.receiver.camera.multi.CapturePlan
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.SourceDescriptor
import com.vorqalux.receiver.camera.multi.StatsFrameSink
import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.Snapshot
import com.vorqalux.receiver.engine.DecodeVerdict
import com.vorqalux.receiver.engine.DeviceReading
import com.vorqalux.receiver.engine.FastEngine
import com.vorqalux.receiver.engine.MultiSnapshotView
import com.vorqalux.receiver.engine.NativeCloser
import com.vorqalux.receiver.engine.NativeMultiSink
import com.vorqalux.receiver.engine.SourceMapping
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.File
import java.nio.ByteBuffer

/**
 * Décodage natif d'un essai multicapteur (DÉBOGAGE) : UNE session rapide FF1 par essai, magasin
 * neuf `vq-multicam/<id>/magasin` (aucune reprise d'un essai à l'autre : les comparaisons partent
 * de zéro), consentement automatique « first » comme le banc FF1 (filtré par l'empreinte attendue
 * si elle est donnée ; tracé dans le rapport), fils par source et budget total contrôlés, trace
 * native facultative, finalisation (SHA-256 relu) en fin d'essai.
 */
class DecodeSession(
    private val outDir: File,
    private val args: DecodeArgs,
    private val plan: CapturePlan,
    private val onEvent: (String) -> Unit,
) {
    val engine = FastEngine(File(outDir, "magasin"))
    lateinit var native: NativeMultiSink
        private set
    var config: JsonObject = JsonObject(emptyMap())
        private set
    val errors = mutableListOf<String>()

    /** Ouverture et déclaration des sources (BLOQUANT, avant la caméra). Lève une exception motivée. */
    fun open() {
        val peak = SourceMapping.peakThreads(plan.sources, args.shape)
        require(peak <= args.threadBudget) {
            "budget de fils dépassé : ${plan.sources.size} source(s) × ${args.shape.threads} fils" +
                (if (SourceMapping.nativeZeroUnused(plan.sources)) " + source native 0 pendant la mise en place" else "") +
                " = $peak > vq_budget_fils ${args.threadBudget}"
        }
        // Magasin NEUF garanti par l'application (un vq_id réutilisé reprendrait une session).
        val store = engine.storeDir
        require(!store.exists() || store.list().isNullOrEmpty()) {
            "magasin ${store.name} déjà présent pour cet identifiant : il reprendrait une session précédente ; choisir un autre vq_id"
        }
        val free = try {
            outDir.mkdirs()
            StatFs(outDir.absolutePath).availableBytes
        } catch (e: Exception) {
            null
        }
        val base = FastConfig(
            frontThreads = args.shape.front,
            ldpcThreads = args.shape.ldpc,
            accept = FastConfig.ACCEPT_FIRST,
            expectSha256 = args.expectedSha256,
            diskBudgetBytes = free,
        ).toJsonObject()
        val extra = buildJsonObject {
            put("max_pipeline_threads", SourceMapping.maxPipelineThreads(plan.sources, args.shape))
            if (args.equalizer) put("neighbor_eq", true)
        }
        config = FastConfig.merge(JsonObject(base + extra), args.configJson)
        if (!NativeCloser.awaitIdle(10_000)) onEvent("fermeture native précédente encore en cours")
        engine.open(config.toString())
        onEvent(
            "session rapide ouverte : consentement automatique « first » (comme le banc FF1)" +
                (args.expectedSha256?.let { ", filtré par expect_sha256 $it" } ?: ", SANS filtre d'empreinte : premier manifeste valide accepté") +
                " ; config $config",
        )
        if (args.nativeTrace) engine.startTrace(File(outDir, "trace_natif.jsonl"))
        val n = NativeMultiSink(engine, plan, args.shape, onEvent)
        native = n
        try {
            n.prepare()
        } catch (e: Exception) {
            n.drain(1_000) // jamais de fil vq-mc-natif laissé par un essai raté
            throw e
        }
    }

    /** Pause native pendant une pause volontaire de la caméra (BLOQUANTE : fil de fond). */
    fun pauseNative() {
        try {
            engine.pause()
        } catch (e: Exception) {
            errors += "pause native : ${e.message}"
        }
    }

    fun resumeNative() {
        try {
            engine.resume()
        } catch (e: Exception) {
            errors += "reprise native : ${e.message}"
        }
    }

    fun view(): MultiSnapshotView? = try {
        engine.snapshotJson()?.let { MultiSnapshotView.parse(it) }
    } catch (e: Exception) {
        null
    }

    fun setDevice(r: DeviceReading) {
        try {
            engine.setDeviceState(r.toDeviceState().toJson())
        } catch (e: Exception) {
            Log.w(TAG, "état de l'appareil", e)
        }
    }

    /** Grandeurs de décodage d'une seconde (instantané natif recopié, codes de soumission de l'application). */
    fun secondJson(v: MultiSnapshotView, codes: Map<Int, JsonObject>? = null): JsonObject = buildJsonObject {
        put("global", v.globalJson())
        put("sources", buildJsonArray {
            for (s in plan.sources) {
                add(
                    JsonObject(
                        v.sourceJson(s) + mapOf(
                            "codes_soumission" to (codes?.get(s) ?: codesJson(s)),
                            "numero_image_camera2" to JsonPrimitive(native.lastCamera2Number.get(s)),
                        ),
                    ),
                )
            }
        })
    }

    private fun codesJson(s: Int): JsonObject = buildJsonObject {
        native.codeCounts(s).forEach { (k, c) -> put(k, c) }
        put("appel_jni_max_ms", native.maxSubmitNs.get(s) / 1e6)
    }

    /**
     * Fin d'essai (BLOQUANT, caméra déjà arrêtée) : appels natifs en cours terminés, finalisation,
     * bilan (statut, SHA-256 relu, empreinte attendue), instantané final, trace fermée, session
     * détruite. Rend la section `decodage` du rapport.
     */
    fun finish(): JsonObject {
        native.drain()
        native.errors.forEach { errors += it }
        // Codes figés AVANT la finalisation : ceux du bilan correspondent à son instantané.
        val frozen = plan.sources.associateWith { codesJson(it) }
        var verdictJson: JsonObject = JsonObject(emptyMap())
        var finalView: MultiSnapshotView? = null
        try {
            val fin = Snapshot.json.parseToJsonElement(engine.finalizeJson()).jsonObject
            val status = fin["status"]?.jsonPrimitive?.contentOrNull ?: "?"
            val reason = fin["reason"]?.jsonPrimitive?.contentOrNull ?: ""
            val ff = fin["final_file"] as? JsonObject
            val reread = (ff?.get("sha256_reread") as? JsonPrimitive)?.contentOrNull
            val v = DecodeVerdict.of(status, reason, reread, args.expectedSha256)
            if (v.isError) errors += "décodage : $status ($reason)${if (v.matchesExpected == false) " ; SHA-256 relu $reread ≠ attendu ${args.expectedSha256}" else ""}"
            finalView = (fin["snapshot"] as? JsonObject)?.let { MultiSnapshotView(it) }
            verdictJson = buildJsonObject {
                put("statut", status)
                put("motif", reason)
                put("fichier", (ff?.get("safe_name") as? JsonPrimitive) ?: JsonNull)
                put("taille", (ff?.get("size") as? JsonPrimitive) ?: JsonNull)
                put("sha256_relu", reread)
                put("sha256_attendu", args.expectedSha256)
                put("conforme_attendu", v.matchesExpected?.let { JsonPrimitive(it) } ?: JsonNull)
            }
        } catch (e: Exception) {
            errors += "finalisation : ${e.javaClass.simpleName} ${e.message}"
        }
        try {
            engine.stopTrace()
        } catch (e: Exception) {
            errors += "trace native : ${e.message}"
        }
        close()
        return buildJsonObject {
            put("nature", "MESURE : images de la caméra soumises à la session rapide native multi-sources (union des blocs décodés)")
            put("config_native", config)
            put("correspondance_indices", "identité : source de l'application sK = source native K ; source native 0 arrêtée si s0 n'est pas choisi")
            put("source_native_0_arretee", SourceMapping.nativeZeroUnused(plan.sources))
            put("sources_arretees_par_repli", buildJsonArray { native.stopped.forEach { add(JsonPrimitive(it)) } })
            put("bilan", verdictJson)
            put("final", finalView?.let { secondJson(it, frozen) } ?: JsonNull)
            put("erreurs", buildJsonArray { errors.forEach { add(JsonPrimitive(it)) } })
        }
    }

    /** Fermeture (bloquante), sans finalisation si elle n'a pas eu lieu. Idempotente. */
    fun close() {
        if (this::native.isInitialized) native.drain(1_000)
        try {
            engine.close()
        } catch (e: Exception) {
            Log.w(TAG, "fermeture de la session rapide", e)
        }
    }

    companion object {
        private const val TAG = "VQ-MC"
    }
}

/**
 * Puits de l'essai avec décodage : injection « puits lent » et statistiques locales (luminance)
 * conservées, images remises au puits natif ; une image refusée par le natif n'est pas comptée
 * acceptée par les statistiques.
 */
class DecodingSink(private val native: NativeMultiSink, private val stats: StatsFrameSink) : SensorFrameSink {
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
        if (stats.refuse) return SensorFrameSink.REFUSED_BUSY
        val rc = native.onFrame(source, yPlane, width, height, rowStride, pixelStride, timestampNs, exposureNs, iso, skewNs, captureNumber, generation)
        if (rc == SensorFrameSink.ACCEPTED) stats.onFrame(source, yPlane, width, height, rowStride, pixelStride, timestampNs, exposureNs, iso, skewNs, captureNumber, generation)
        return rc
    }

    override fun onSourcesConfigured(generation: Int, sources: List<SourceDescriptor>) {
        stats.onSourcesConfigured(generation, sources)
        native.onSourcesConfigured(generation, sources)
    }

    override fun onCrop(source: Int, cropLeft: Int, cropTop: Int, cropRight: Int, cropBottom: Int) {
        stats.onCrop(source, cropLeft, cropTop, cropRight, cropBottom)
    }
}
