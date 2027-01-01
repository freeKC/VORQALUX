package com.vorqalux.receiver.multicam

import android.os.StatFs
import android.util.Log
import com.vorqalux.receiver.camera.multi.CapturePlan
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.SourceDescriptor
import com.vorqalux.receiver.camera.multi.StatsFrameSink
import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.Snapshot
import com.vorqalux.receiver.engine.BridgeFastEngine
import com.vorqalux.receiver.engine.DecodeVerdict
import com.vorqalux.receiver.engine.DeviceReading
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
import android.os.SystemClock
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.engine.SourceSubmitCodes
import java.io.File
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicLongArray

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
    /**
     * [Role.MEASURE] : session de mesure (magasin `magasin`, consentement « first », trace native).
     * [Role.AIM] : session JETABLE de la phase de visée (magasin `magasin_visee`, consentement
     * manuel : aucun fichier n'est ouvert, veille coupée, pas de trace) ; ne sert qu'à lire le
     * bandeau ; [discard] la ferme et efface son magasin.
     */
    val role: Role = Role.MEASURE,
    /** Mesure : source exemptée de veille, par sa déclaration (`"standby_exempt": true`) ; null : aucune. */
    private val standbyExempt: Int? = null,
) {
    enum class Role { MEASURE, AIM }

    val engine = BridgeFastEngine(File(outDir, if (role == Role.AIM) "magasin_visee" else "magasin"))
    lateinit var native: NativeMultiSink
        private set
    var config: JsonObject = JsonObject(emptyMap())
        private set
    val errors = mutableListOf<String>()

    /** Création de la session native (SystemClock.elapsedRealtime, ms) : origine de `time.complete_ms`. */
    @Volatile var createdElapsedMs: Long? = null
        private set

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
        val aim = role == Role.AIM
        val base = FastConfig(
            frontThreads = args.shape.front,
            ldpcThreads = args.shape.ldpc,
            accept = if (aim) FastConfig.ACCEPT_MANUAL else FastConfig.ACCEPT_FIRST,
            expectSha256 = if (aim) null else args.expectedSha256,
            diskBudgetBytes = free,
        ).toJsonObject()
        val extra = buildJsonObject {
            put("max_pipeline_threads", SourceMapping.maxPipelineThreads(plan.sources, args.shape))
            if (args.equalizer) put("neighbor_eq", true)
            // Visée : veille coupée (la source de visée doit voir chaque image) ; mesure : source de
            // visée exemptée si la bibliothèque connaît l'exemption.
            if (aim) put(STANDBY_FRAMES_KEY, 0)
        }
        config = FastConfig.merge(JsonObject(base + extra), args.configJson)
        if (!NativeCloser.awaitIdle(10_000)) onEvent("fermeture native précédente encore en cours")
        val before = android.os.SystemClock.elapsedRealtime()
        engine.open(config.toString())
        // Milieu de l'appel : l'instant de création natif est dedans (écart borné par sa durée, tracée).
        val after = android.os.SystemClock.elapsedRealtime()
        createdElapsedMs = (before + after) / 2
        onEvent("création de la session native : ${after - before} ms (incertitude de l'origine de time.complete_ms)")
        onEvent(
            if (aim) {
                "session de VISÉE ouverte (jetable, consentement manuel : aucun fichier, veille coupée) ; config $config"
            } else {
                "session de MESURE ouverte : consentement automatique « first » (comme le banc FF1)" +
                    (args.expectedSha256?.let { ", filtré par expect_sha256 $it" } ?: ", SANS filtre d'empreinte : premier manifeste valide accepté") +
                    " ; config $config"
            },
        )
        if (!aim && args.nativeTrace) engine.startTrace(File(outDir, "trace_natif.jsonl"))
        val n = NativeMultiSink(engine, plan, args.shape, onEvent, sensorTimestamps = args.sensorTimestamps, standbyExempt = standbyExempt)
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
            engine.setDeviceState(r.toDeviceState())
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
                            "horodatage_remis_physique" to JsonPrimitive(native.submittedPhysical.get(s)),
                            "horodatage_physique" to physicalJson(s, window = codes == null),
                        ),
                    ),
                )
            }
        })
    }

    /**
     * Écart horodatage physique − image de la source (µs), TOUJOURS tracé (remis ou non) : nombre,
     * moyenne et écart type cumulés ; extrêmes depuis la seconde précédente si [window].
     */
    private fun physicalJson(s: Int, window: Boolean): JsonObject = buildJsonObject {
        val g = native.physicalGap
        put("connus", g.count.get(s))
        put("ecart_moy_us", g.meanUs(s)?.let { JsonPrimitive(it) } ?: JsonNull)
        put("ecart_type_us", g.sdUs(s)?.let { JsonPrimitive(it) } ?: JsonNull)
        if (window) {
            val w = g.window(s)
            put("ecart_min_us_seconde", w?.first?.let { JsonPrimitive(it) } ?: JsonNull)
            put("ecart_max_us_seconde", w?.second?.let { JsonPrimitive(it) } ?: JsonNull)
        }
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
            put(
                "horodatage_remis",
                if (args.sensorTimestamps) {
                    "OPTION vq_horodatage physique : SENSOR_TIMESTAMP physique de la source quand il est connu (exact, ou estimé par l'écart du résultat précédent du même capteur), " +
                        "sinon horodatage de l'image ; numérotation des captures sur l'horodatage de l'image"
                } else {
                    "horodatage de l'image (vq_horodatage image)"
                },
            )
            put("source_native_0_arretee", SourceMapping.nativeZeroUnused(plan.sources))
            put("sources_arretees_par_repli", buildJsonArray { native.stopped.forEach { add(JsonPrimitive(it)) } })
            put("bilan", verdictJson)
            put("final", finalView?.let { secondJson(it, frozen) } ?: JsonNull)
            put("erreurs", buildJsonArray { errors.forEach { add(JsonPrimitive(it)) } })
        }
    }

    /** Session de visée : fermeture puis effacement de son magasin jetable (BLOQUANT). */
    fun discard() {
        close()
        if (!engine.storeDir.deleteRecursively()) errors += "magasin de visée ${engine.storeDir.name} non effacé entièrement"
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

        /**
         * Veille décidée sur des images TRAITÉES sans bandeau (ABI 2.2 corrigée) : 0 = jamais. Une
         * bibliothèque qui ne montre pas cette clé dans `config` porte l'ancienne définition (veille à
         * l'horloge, sans exemption) : refusée pour une comparaison à plusieurs sources.
         */
        const val STANDBY_FRAMES_KEY = "standby_after_frames"
    }
}

/**
 * Puits de l'essai avec décodage : injection « puits lent » et statistiques locales (luminance)
 * conservées, images remises à la session native ATTACHÉE ([attach]) ; la session change à
 * l'origine de la mesure (visée jetable, puis mesure neuve) sans rouvrir la caméra. Entre deux
 * sessions, les images sont refusées et comptées ([switchRefused]). Une image ignorée par la
 * veille native (code 1) est PRISE (ni refus ni puits lent) mais n'est pas comptée acceptée par
 * les statistiques locales ; seule une image réellement acceptée l'est.
 */
class DecodingSink(
    private val stats: StatsFrameSink,
    /** Horloge (ms) : SystemClock.elapsedRealtime, remplaçable pour les tests JVM. */
    private val clock: () -> Long = { SystemClock.elapsedRealtime() },
) : SensorFrameSink {
    @Volatile private var native: NativeMultiSink? = null
    private val inFlight = AtomicInteger()
    @Volatile private var lastConfig: Pair<Int, List<SourceDescriptor>>? = null

    /** Images refusées pendant une bascule de session, par source. */
    val switchRefused = AtomicLongArray(8)

    /** Première soumission à la session attachée (SystemClock.elapsedRealtime, ms ; −1 : aucune). */
    val firstSubmitMs = AtomicLong(-1)

    /** Session courante (null pendant une bascule). */
    val current: NativeMultiSink? get() = native

    /** Attache une session : la génération en cours lui est annoncée (sources repliées arrêtées). */
    fun attach(n: NativeMultiSink) {
        firstSubmitMs.set(-1)
        native = n
        lastConfig?.let { (g, srcs) -> n.onSourcesConfigured(g, srcs) }
    }

    /** Détache la session courante et attend la fin des soumissions en cours (au plus [timeoutMs]). */
    fun detach(timeoutMs: Long = 2_000): Boolean {
        native = null
        val t0 = clock()
        while (inFlight.get() > 0) {
            if (clock() - t0 > timeoutMs) return false
            Thread.sleep(1)
        }
        return true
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
    ): Int {
        if (stats.refuse) return SensorFrameSink.REFUSED_BUSY
        inFlight.incrementAndGet()
        try {
            val n = native
            if (n == null) {
                if (source in 0 until switchRefused.length()) switchRefused.incrementAndGet(source)
                return SensorFrameSink.REFUSED_BUSY
            }
            if (firstSubmitMs.get() < 0) firstSubmitMs.compareAndSet(-1, clock())
            val raw = n.submitRaw(source, yPlane, width, height, rowStride, pixelStride, timestampNs, sensorTimestampNs, exposureNs, iso, skewNs, captureNumber, generation)
            if (raw == NativeCore.FAST_ACCEPTED) {
                stats.onFrame(source, yPlane, width, height, rowStride, pixelStride, timestampNs, sensorTimestampNs, exposureNs, iso, skewNs, captureNumber, generation)
            }
            return SourceSubmitCodes.toSink(raw)
        } finally {
            inFlight.decrementAndGet()
        }
    }

    override fun onSourcesConfigured(generation: Int, sources: List<SourceDescriptor>) {
        stats.onSourcesConfigured(generation, sources)
        lastConfig = generation to sources
        native?.onSourcesConfigured(generation, sources)
    }

    override fun onCrop(source: Int, cropLeft: Int, cropTop: Int, cropRight: Int, cropBottom: Int) {
        stats.onCrop(source, cropLeft, cropTop, cropRight, cropBottom)
    }
}
