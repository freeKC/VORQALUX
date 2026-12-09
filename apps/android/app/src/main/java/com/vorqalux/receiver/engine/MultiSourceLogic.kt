package com.vorqalux.receiver.engine

import com.vorqalux.receiver.camera.multi.Cam2
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.StreamPlan
import com.vorqalux.receiver.core.NativeCore
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

/*
 * Réception multi-sources (directive du 2026-12-09, étape MS3, côté application) : logique PURE
 * entre l'acquisition multicapteur (camera/multi) et la session rapide native à sources multiples
 * (ABI 2.1). Testée en JVM ; aucune bibliothèque native chargée ici (les constantes de NativeCore
 * sont des `const val`, recopiées à la compilation).
 */

/** Forme du pipeline natif d'une source : fils de front et de LDPC (l'étalonnage a 1 fil). */
data class PipelineShape(val front: Int = 2, val ldpc: Int = 2) {
    init {
        require(front in 1..8 && ldpc in 1..8) { "fils par source : front 1..8, ldpc 1..8" }
    }

    /** Fils de pipeline d'une source, comptés comme le natif (`max_pipeline_threads`). */
    val threads: Int get() = front + 1 + ldpc
}

/**
 * Correspondance EXPLICITE et STABLE entre les indices de source de l'application (rang du
 * capteur dans son groupe logique, par focale croissante ; 0 en mode natif monocaméra) et les
 * indices de source natifs : l'IDENTITÉ. Un capteur garde le même indice natif quel que soit le
 * mode (seul, en paire, à trois) et à travers les redémarrages et replis : les sections
 * `sources` et `fusion` de l'instantané se lisent donc directement avec les indices s0, s1, s2.
 *
 * La source native 0 est créée d'office par nativeFastCreate (son pipeline tourne dès la
 * création). Quand le capteur s0 n'est pas sélectionné, elle est ARRÊTÉE après la déclaration des
 * sources choisies (jamais avant : sans aucune source en marche, le natif clôt son segment) ; elle
 * ne reçoit alors aucune image et ne compte plus dans le budget de fils.
 */
object SourceMapping {
    const val MAX_SOURCES = 8

    fun nativeIndex(appSource: Int): Int {
        require(appSource in 0 until MAX_SOURCES) { "indice de source $appSource hors de 0..${MAX_SOURCES - 1}" }
        return appSource
    }

    fun appSource(nativeIndex: Int): Int = nativeIndex

    /** La source native 0 (créée d'office) n'est pas utilisée par cette sélection : à arrêter. */
    fun nativeZeroUnused(selected: Collection<Int>): Boolean = 0 !in selected

    /** Fils de pipeline au plus pendant la mise en place (source native 0 comprise tant qu'elle tourne). */
    fun peakThreads(selected: Collection<Int>, shape: PipelineShape): Int = (selected.toSet() + 0).size * shape.threads

    /** Fils de pipeline en régime établi (sources choisies seulement). */
    fun steadyThreads(selected: Collection<Int>, shape: PipelineShape): Int = selected.toSet().size * shape.threads

    /** Plafond natif `max_pipeline_threads` (3..64) : la pointe de mise en place, pas davantage. */
    fun maxPipelineThreads(selected: Collection<Int>, shape: PipelineShape): Int = peakThreads(selected, shape).coerceIn(3, 64)
}

/** Codes de [NativeCore.nativeFastSubmitFrameSource], comptés par cause. */
object SourceSubmitCodes {
    val NAMES = listOf(
        "ACCEPTED", "E_QUEUE_FULL", "E_PAUSED", "E_CLOSED", "E_INVALID_HANDLE", "E_INVALID_ARGUMENT",
        "E_BUFFER_TOO_SMALL", "E_INTERNAL", "E_UNKNOWN_SOURCE", "VEILLE", "AUTRE",
    )

    fun index(code: Int): Int = when (code) {
        NativeCore.FAST_ACCEPTED -> 0
        NativeCore.E_QUEUE_FULL -> 1
        NativeCore.E_PAUSED -> 2
        NativeCore.E_CLOSED -> 3
        NativeCore.E_INVALID_HANDLE -> 4
        NativeCore.E_INVALID_ARGUMENT -> 5
        NativeCore.E_BUFFER_TOO_SMALL -> 6
        NativeCore.E_INTERNAL -> 7
        NativeCore.E_UNKNOWN_SOURCE -> 8
        NativeCore.FAST_SKIPPED_STANDBY -> 9
        else -> 10
    }

    /**
     * Code rendu au puits : [SensorFrameSink.ACCEPTED] seulement si le natif a pris l'image ; tout
     * refus (file pleine : décodeur saturé ; source inconnue ; pause…) compte comme image
     * abandonnée par le puits (état SLOW_SINK du chien de garde, jamais un redémarrage). Une image
     * ignorée parce que la source est en VEILLE (ABI 2.2, `standby_after_frames` images traitées sans bandeau)
     * n'est pas un refus : prise (comptée à part, code VEILLE).
     */
    fun toSink(code: Int): Int =
        if (code == NativeCore.FAST_ACCEPTED || code == NativeCore.FAST_SKIPPED_STANDBY) SensorFrameSink.ACCEPTED else SensorFrameSink.REFUSED_BUSY
}

/**
 * JSON de nativeFastDeclareSource. [shape] null : défauts de nativeFastCreate (une source en
 * marche refuse tout réglage de pipeline : [shape] n'est donné que pour une source nouvelle).
 * `info.label` : « sK f=… mm », jamais un identifiant matériel.
 */
fun sourceDeclareJson(sp: StreamPlan, generation: Int?, syncType: Int?, shape: PipelineShape?, standbyExempt: Boolean? = null): String = buildJsonObject {
    shape?.let {
        put("front_threads", it.front)
        put("ldpc_threads", it.ldpc)
    }
    // ABI 2.2 corrigée : source exemptée de veille (la source de visée d'une comparaison).
    standbyExempt?.let { put("standby_exempt", it) }
    put("info", buildJsonObject {
        put("label", sourceLabel(sp))
        generation?.let { put("generation", it) }
        put("width", sp.size.width)
        put("height", sp.size.height)
        put("pixel_format", "YUV_420_888 plan Y")
        sp.sensorOrientation?.takeIf { it in listOf(0, 90, 180, 270) }?.let { put("orientation_deg", it) }
        sp.focalMm?.let { put("focal_length_mm", it) }
        put("timestamp_base", Cam2.timestampSourceName(sp.timestampSource).take(32))
        put("sync", (if (sp.physicalId == null) "monocaméra" else Cam2.syncName(syncType)).take(32))
    })
}.toString()

fun sourceLabel(sp: StreamPlan): String =
    ("s${sp.source}" + (sp.focalMm?.let { " f=$it mm" } ?: "") + if (sp.physicalId == null) " natif" else "").take(64)

/**
 * Lecture des sections `sources` et `fusion` (et des grandeurs globales utiles) d'un instantané
 * natif, SANS rien recalculer : les nombres sont recopiés tels quels (null s'ils manquent).
 * `fusion.sources` est dans l'ordre d'arrivée des sources ; les matrices de recouvrement sont
 * indexées dans cet ordre, rendu explicitement dans `ordre_matrices`.
 */
class MultiSnapshotView(private val snap: JsonObject) {
    private fun obj(o: JsonElement?, vararg path: String): JsonElement? {
        var cur: JsonElement? = o
        for (k in path) cur = (cur as? JsonObject)?.get(k) ?: return null
        return cur
    }

    private fun get(vararg path: String): JsonElement = obj(snap, *path) ?: JsonNull

    val state: String? get() = (obj(snap, "state") as? JsonPrimitive)?.contentOrNull

    val fraction: Double? get() = (obj(snap, "progress", "fraction") as? JsonPrimitive)?.doubleOrNull
    val verifiedBytes: Long? get() = (obj(snap, "progress", "verified_bytes") as? JsonPrimitive)?.longOrNull
    val fileSize: Long? get() = (obj(snap, "progress", "file_size") as? JsonPrimitive)?.longOrNull
    val completeMs: Long? get() = (obj(snap, "time", "complete_ms") as? JsonPrimitive)?.longOrNull

    /** Fichier reconstruit (état COMPLETE ou fichier final publié). */
    val complete: Boolean get() = state == "COMPLETE" || obj(snap, "final_file") is JsonObject

    private val sources: List<JsonObject> = (obj(snap, "sources") as? JsonArray)?.mapNotNull { it as? JsonObject }.orEmpty()
    private val fusionSources: List<JsonObject> = (obj(snap, "fusion", "sources") as? JsonArray)?.mapNotNull { it as? JsonObject }.orEmpty()

    /** Indices natifs dans l'ordre de `fusion.sources` (= ordre des matrices de recouvrement). */
    val fusionOrder: List<Int> get() = fusionSources.mapNotNull { (it["source"] as? JsonPrimitive)?.intOrNull }

    fun source(index: Int): JsonObject? = sources.firstOrNull { (it["index"] as? JsonPrimitive)?.intOrNull == index }

    fun fusion(index: Int): JsonObject? = fusionSources.firstOrNull { (it["source"] as? JsonPrimitive)?.intOrNull == index }

    fun long(o: JsonObject?, vararg path: String): Long? = (obj(o, *path) as? JsonPrimitive)?.longOrNull

    /** Booléen (null si absent, ou bibliothèque plus ancienne). */
    fun bool(o: JsonObject?, vararg path: String): Boolean? = (obj(o, *path) as? JsonPrimitive)?.booleanOrNull

    /** La section `config` de l'instantané porte-t-elle la clé [key] ? (option connue de la bibliothèque) */
    fun configHas(key: String): Boolean = (obj(snap, "config") as? JsonObject)?.containsKey(key) == true

    /** Source déclarée exemptée de veille (`sources[].standby.exempt`) ; null si inconnu. */
    fun standbyExempt(index: Int): Boolean? = bool(source(index), "standby", "exempt")

    /** Source en veille maintenant (ABI 2.2, `sources[].standby.active`) ; null si inconnu. */
    fun standbyActive(index: Int): Boolean? = bool(source(index), "standby", "active")

    /**
     * Symboles nouveaux pour le récepteur portés par cette source : crédit au PREMIER ARRIVÉ (une
     * source au pipeline plus lent perd le crédit des symboles partagés). Ce n'est PAS la
     * contribution marginale, qui se lit par différence entre essais (sK seul, paires, trio).
     */
    fun symbolsNew(index: Int): Long? = long(fusion(index), "symbols_new")

    /** Grandeurs par source (indices de l'application = indices natifs). */
    fun sourceJson(index: Int): JsonObject {
        val s = source(index)
        val f = fusion(index)
        fun p(o: JsonObject?, vararg path: String): JsonElement = obj(o, *path) ?: JsonNull
        return buildJsonObject {
            put("source", index)
            put("natif_running", p(s, "running"))
            put("natif_stopped", p(s, "stopped"))
            put("images_soumises", p(s, "frames", "submitted"))
            put("images_acceptees", p(s, "frames", "accepted"))
            put("refus_file_pleine", p(s, "frames", "refused_queue_full"))
            put("refus_source_inconnue", p(s, "frames", "refused_unknown_source"))
            // Cadence des images ACCEPTÉES par le natif (pas celle du capteur sous file pleine).
            put("fps_images_acceptees", p(s, "observation", "fps_sensor_avg"))
            put("etats_decodes", p(s, "states", "decoded"))
            put("blocs_decodes", p(s, "blocks", "decoded"))
            put("etats_perdus", p(s, "pipeline", "counters", "states_lost"))
            put("temps_reel_tenu", p(s, "pipeline", "realtime_held"))
            put("etats_vus", p(f, "states"))
            put("etats_exclusifs", p(f, "states_exclusive"))
            put("etats_partages", p(f, "states_shared"))
            put("etats_repetes", p(f, "states_repeated"))
            put("blocs_valides", p(f, "blocks_accepted"))
            put("blocs_refuses", p(f, "blocks_refused"))
            put("symboles", p(f, "symbols"))
            put("symboles_premiers_arrives", p(f, "symbols_new"))
            // ABI 2.2 : symboles vus par cette source seule / aussi par une autre.
            put("symboles_exclusifs", p(f, "symbols_exclusive"))
            put("symboles_partages", p(f, "symbols_shared"))
            put("doublons_soi", p(f, "symbols_dup_self"))
            put("doublons_autrui", p(f, "symbols_dup_other"))
            put("symboles_pour_prouve", p(f, "symbols_for_verified"))
            put("contradictions", p(f, "contradictions"))
            // ABI 2.2 (null avec une bibliothèque plus ancienne) : visée, veille, jamais vus séparés, gels, types.
            put("images_traitees", p(s, "frames", "processed"))
            put("images_avec_bandeau", p(s, "frames", "with_banner"))
            put("images_ignorees_veille", p(s, "frames", "skipped_standby"))
            put("secondes_visees_natif", p(s, "aimed_s"))
            put("veille", p(s, "standby"))
            put("veille_exemptee", p(s, "standby", "exempt"))
            put("reveils", p(s, "standby", "wakeups"))
            put("images_ignorees_au_reveil", p(s, "standby", "wake_frames_skipped"))
            put("images_ignorees_au_reveil_max", p(s, "standby", "wake_frames_skipped_max"))
            put("jamais_vus", p(s, "pipeline", "counters", "states_never_seen"))
            put("jamais_vus_sans_bandeau", p(s, "pipeline", "counters", "states_never_seen_no_banner"))
            put("jamais_vus_entre_etats_vus", p(s, "pipeline", "counters", "states_never_seen_between"))
            put("jamais_vus_pendant_veille", p(s, "pipeline", "counters", "states_never_seen_standby"))
            put("types_sautes", p(s, "pipeline", "counters", "type_skipped"))
            put("types_ecartes", p(s, "pipeline", "counters", "type_excluded"))
            put("gels", p(s, "stalls"))
            put("par_type", p(s, "types"))
            put("latences_ms", p(s, "latency_ms"))
        }
    }

    /** Grandeurs globales (fusion, progression, débit, temps, empreinte, processus). */
    fun globalJson(): JsonObject = buildJsonObject {
        put("etat", get("state"))
        put("manifeste", get("manifest", "safe_name"))
        put("taille_fichier", get("manifest", "file_size"))
        put("etats_distincts", get("fusion", "states_distinct"))
        put("etats_communs", get("fusion", "states_common"))
        put("etats_uniques", get("fusion", "states_single"))
        put("ordre_matrices", buildJsonArray { fusionOrder.forEach { add(JsonPrimitive(it)) } })
        put("recouvrement_etats", get("fusion", "overlap_states"))
        put("recouvrement_symboles", get("fusion", "overlap_symbols"))
        put("contradictions", get("fusion", "contradictions"))
        put("octets_prouves", get("progress", "verified_bytes"))
        put("fraction", get("progress", "fraction"))
        put("debit_utile_moyen_o_s", get("throughput", "verified_bytes_per_s_avg"))
        put("debit_utile_fenetre_o_s", get("throughput", "window", "verified_bytes_per_s"))
        put("debit_utile_kio_s_capteur", get("throughput", "useful_kio_s_sensor"))
        // Origines des temps : ms depuis la CRÉATION de la session native (ouverture caméra comprise).
        put("ouverture_premiere_image_ms", get("time", "first_frame_ms"))
        put("attache_ms", get("time", "attach_ms"))
        put("reconstruction_depuis_creation_ms", get("time", "complete_ms"))
        // Grandeur comparée entre essais : temps capteur entre la première vue de l'émission et la
        // reconstruction, calculé par le natif (throughput.seconds_useful_to_complete).
        put("temps_utile_reconstruction_s", get("throughput", "seconds_useful_to_complete"))
        put("sha256", get("final_file", "sha256"))
        put("sha256_relu", get("final_file", "sha256_reread"))
        put("refus_source_inconnue", get("frames", "refused_unknown_source"))
        put("cpu_processus_coeurs_1s", get("process", "cpu_cores_1s"))
        put("rss_octets", get("process", "rss_bytes"))
        // Le temps visé GLOBAL du natif (union des sources, secondes calendaires) n'est pas recopié :
        // la comparaison emploie le temps visé de la source de visée, défini par l'application.
        put("images_ignorees_veille", get("frames", "skipped_standby"))
        put("symboles_distincts", get("fusion", "symbols_distinct"))
        put("symboles_communs", get("fusion", "symbols_common"))
    }

    companion object {
        fun parse(text: String): MultiSnapshotView =
            MultiSnapshotView(com.vorqalux.receiver.core.Snapshot.json.parseToJsonElement(text) as JsonObject)
    }
}

/** Bilan de décodage d'un essai, d'après nativeFastFinalize et l'empreinte attendue (facultative). */
data class DecodeVerdict(
    val status: String,
    val reason: String,
    val sha256Reread: String?,
    val expected: String?,
    /** null : aucune empreinte attendue, ou aucun fichier relu (incomplet) ; sinon SHA-256 relu égal à l'attendue. */
    val matchesExpected: Boolean?,
) {
    /**
     * Erreur de l'essai : tout statut hors de la liste blanche ([MEASUREMENT_STATUSES] : PASS,
     * INCOMPLETE, NOTHING_RECEIVED), donc FAIL, REFUSED, SUSPENDED, statut absent ou inconnu ; ou
     * fichier relu dont l'empreinte diffère de l'attendue.
     */
    val isError: Boolean get() = status !in MEASUREMENT_STATUSES || matchesExpected == false

    companion object {
        /** Statuts de nativeFastFinalize qui sont des MESURES (le reste est une erreur motivée). */
        val MEASUREMENT_STATUSES = setOf("PASS", "INCOMPLETE", "NOTHING_RECEIVED")

        fun of(status: String, reason: String, sha256Reread: String?, expected: String?): DecodeVerdict =
            DecodeVerdict(status, reason, sha256Reread, expected, expected?.let { e -> sha256Reread?.equals(e, ignoreCase = true) })
    }
}

/**
 * Numéro de capture par source tenu par l'APPLICATION (jamais un mélange « connu / inconnu ») :
 * même méthode que le chemin de production à une caméra ([com.vorqalux.receiver.camera.FrameGap] :
 * images perdues = `round(Δt / période) − 1` d'après l'horodatage capteur). Le numéro part de 0 à
 * chaque génération de la session de capture (le natif repart lui aussi à chaque changement de
 * génération) et avance de 1 + pertes estimées. Horodatage absent ou non croissant : + 1, aucune
 * perte inventée. Un fil par source (fils des images) : tableaux par source, aucune allocation.
 */
class CaptureNumbering(private val periodNs: Long, n: Int = SourceMapping.MAX_SOURCES) {
    private val gen = IntArray(n) { Int.MIN_VALUE }
    private val lastTs = LongArray(n) { Long.MIN_VALUE }
    private val number = LongArray(n)

    init {
        require(periodNs > 0) { "période > 0" }
    }

    /** Numéro de l'image de [source] (génération [generation], horodatage [timestampNs], négatif = inconnu). */
    fun next(source: Int, generation: Int, timestampNs: Long): Long {
        if (gen[source] != generation) {
            gen[source] = generation
            number[source] = 0
            lastTs[source] = timestampNs
            return 0
        }
        val prev = lastTs[source]
        var lost = 0L
        if (timestampNs >= 0 && prev >= 0 && timestampNs > prev) {
            lost = (Math.round((timestampNs - prev).toDouble() / periodNs) - 1).coerceAtLeast(0)
        }
        if (timestampNs >= 0) lastTs[source] = timestampNs
        number[source] += 1 + lost
        return number[source]
    }
}
