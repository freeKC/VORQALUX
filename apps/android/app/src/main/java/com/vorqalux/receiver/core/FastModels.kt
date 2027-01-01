package com.vorqalux.receiver.core

import com.vorqalux.sdk.VorqaluxReceiver
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Modèle de l'instantané JSON de la session rapide FF1 ([VorqaluxReceiver.snapshotJson], le même que
 * [NativeCore.nativeFastSnapshotJson], décrit dans la KDoc de NativeCore.kt). Seuls les
 * champs affichés ou relevés par l'application sont décrits ; les autres sont ignorés. Aucune
 * valeur n'est calculée ici : absent ou `null` reste `null` et s'affiche `Format.UNKNOWN` (trait d'union).
 */
@Serializable
data class FastSnapshot(
    val abi: Int,
    val profile: String = "FF1",
    val state: String,
    val paused: Boolean = false,
    val finished: Boolean = false,
    val accept: String? = null,
    val error: String? = null,
    @SerialName("background_error") val backgroundError: String? = null,
    @SerialName("last_rejection") val lastRejection: String? = null,
    val refusal: String? = null,
    val time: FastTime = FastTime(),
    val frames: FastFrames = FastFrames(),
    val states: FastStates = FastStates(),
    val blocks: FastBlocks = FastBlocks(),
    /** Ingestion FF1 vers vq-rx (symboles collectés ; progression en temps réel). */
    val ingest: FastIngest = FastIngest(),
    val manifest: FastManifest? = null,
    @SerialName("pending_manifest") val pendingManifest: FastManifest? = null,
    @SerialName("foreign_manifests") val foreignManifests: List<FastForeignManifest> = emptyList(),
    val progress: FastProgress? = null,
    val throughput: FastThroughput = FastThroughput(),
    @SerialName("final_file") val finalFile: FastFinalFile? = null,
    val events: List<FastEvent> = emptyList(),
    val pipeline: FastPipeline = FastPipeline(),
    val cpu: FastCpu = FastCpu(),
    val process: FastProcess = FastProcess(),
    val device: FastDevice = FastDevice(),
    val storage: StorageView? = null,
    val fingerprint: FastFingerprint? = null,
    val trace: FastTraceInfo = FastTraceInfo(),
) {
    /**
     * Fichier publié après SHA-256 complet égal au manifeste. Un autre manifeste en attente
     * (l'émetteur est passé au fichier suivant) laisse l'état natif en `AWAIT_CONFIRMATION` : le
     * fichier publié reste terminé.
     */
    val isVerifiedComplete: Boolean
        get() = finalFile != null && (state == "COMPLETE" || state == "AWAIT_CONFIRMATION")

    /** États perdus par le pipeline (abandons et états jamais vus), relevé natif. */
    val statesLost: Long get() = pipeline.counters.statesLost

    companion object {
        /** Analyse l'instantané ; lève une exception si le JSON est invalide. */
        fun parse(text: String): FastSnapshot = Snapshot.json.decodeFromString(serializer(), text)
    }
}

@Serializable
data class FastTime(
    @SerialName("since_create_ms") val sinceCreateMs: Long = 0,
    @SerialName("active_ms") val activeMs: Long = 0,
    @SerialName("first_frame_ms") val firstFrameMs: Long? = null,
    @SerialName("attach_ms") val attachMs: Long? = null,
    @SerialName("complete_ms") val completeMs: Long? = null,
)

@Serializable
data class FastFrames(
    val submitted: Long = 0,
    val accepted: Long = 0,
    @SerialName("refused_queue_full") val refusedQueueFull: Long = 0,
    @SerialName("refused_invalid") val refusedInvalid: Long = 0,
    @SerialName("refused_buffer_too_small") val refusedBufferTooSmall: Long = 0,
    @SerialName("refused_paused") val refusedPaused: Long = 0,
    @SerialName("refused_closed") val refusedClosed: Long = 0,
    @SerialName("internal_errors") val internalErrors: Long = 0,
    @SerialName("camera_dropped") val cameraDropped: Long = 0,
    val processed: Long = 0,
    val locked: Long = 0,
    @SerialName("with_banner") val withBanner: Long = 0,
    @SerialName("last_width") val lastWidth: Int? = null,
    @SerialName("last_height") val lastHeight: Int? = null,
    @SerialName("last_timestamp_ns") val lastTimestampNs: Long? = null,
    @SerialName("last_error") val lastError: String? = null,
)

@Serializable
data class FastStates(
    val decoded: Long = 0,
    val mire: Long = 0,
    @SerialName("abandoned_before_calibration") val abandonedBeforeCalibration: Long = 0,
    @SerialName("abandoned_before_ldpc") val abandonedBeforeLdpc: Long = 0,
    @SerialName("ldpc_capped") val ldpcCapped: Long = 0,
)

@Serializable
data class FastBlocks(
    val shown: Long = 0,
    val decoded: Long = 0,
    @SerialName("lost_not_converged") val lostNotConverged: Long = 0,
    @SerialName("lost_crc") val lostCrc: Long = 0,
    @SerialName("lost_erased") val lostErased: Long = 0,
    @SerialName("rejected_header") val rejectedHeader: Long = 0,
    @SerialName("per_state") val perState: Long = 0,
    @SerialName("loss_decoded_states") val lossDecodedStates: Double? = null,
    @SerialName("loss_with_lost_states") val lossWithLostStates: Double? = null,
)

/**
 * Compteurs d'ingestion FF1 vers vq-rx (`ingest` de l'instantané, crates/rx `Ff1IngestStats`),
 * cumulés depuis l'ouverture du handle. Seuls les compteurs de symboles sont décrits.
 */
@Serializable
data class FastIngest(
    /** Symboles remis à vq-rx. */
    val symbols: Long = 0,
    /** Rangés dans la session (nouveaux). */
    @SerialName("symbols_stored") val symbolsStored: Long = 0,
    /** Gardés dans le tampon avant le manifeste (nouveaux). */
    @SerialName("symbols_buffered") val symbolsBuffered: Long = 0,
    /** Doublons. */
    @SerialName("symbols_duplicate") val symbolsDuplicate: Long = 0,
    /** Pour un chunk déjà vérifié. */
    @SerialName("symbols_for_verified") val symbolsForVerified: Long = 0,
)

@Serializable
data class FastManifest(
    @SerialName("manifest_id") val manifestId: String,
    val tag: String? = null,
    @SerialName("safe_name") val safeName: String,
    @SerialName("file_size") val fileSize: Long,
    @SerialName("chunk_count") val chunkCount: Long,
    @SerialName("file_sha256") val fileSha256: String,
    val resumable: Boolean = false,
)

@Serializable
data class FastForeignManifest(
    @SerialName("manifest_id") val manifestId: String,
    @SerialName("file_size") val fileSize: Long? = null,
    val reason: String? = null,
)

@Serializable
data class FastProgress(
    @SerialName("verified_bytes") val verifiedBytes: Long,
    @SerialName("file_size") val fileSize: Long,
    val fraction: Double? = null,
    @SerialName("chunk_count") val chunkCount: Long = 0,
    val missing: Long = 0,
    val partial: Long = 0,
    val decoding: Long = 0,
    val verified: Long = 0,
    val quarantined: Long = 0,
    /**
     * Symboles à réunir : K par chunk, moins le bourrage connu du dernier (ABI 2.7, ADR 0022 ; C·K en
     * 2.5 et 2.6 ; null avec un cœur plus ancien).
     */
    @SerialName("symbols_needed") val symbolsNeeded: Long? = null,
    /**
     * Symboles utiles détenus : Σ min(symboles complets du chunk, besoin du chunk), besoin entier par
     * chunk vérifié, reprise comprise (ABI 2.5 ; null avec un cœur plus ancien). Égal à
     * [symbolsNeeded] ne veut pas dire fichier reçu.
     */
    @SerialName("symbols_useful") val symbolsUseful: Long? = null,
)

@Serializable
data class FastRates(
    @SerialName("span_ms") val spanMs: Long = 0,
    @SerialName("fps_submitted") val fpsSubmitted: Double? = null,
    @SerialName("fps_processed") val fpsProcessed: Double? = null,
    @SerialName("fps_sensor") val fpsSensor: Double? = null,
    @SerialName("states_per_s") val statesPerS: Double? = null,
    @SerialName("blocks_per_s") val blocksPerS: Double? = null,
    @SerialName("verified_bytes_per_s") val verifiedBytesPerS: Double? = null,
    @SerialName("new_symbols_per_s") val newSymbolsPerS: Double? = null,
)

@Serializable
data class FastThroughput(
    @SerialName("window_ms") val windowMs: Long? = null,
    val window: FastRates = FastRates(),
    @SerialName("optical_verified_bytes") val opticalVerifiedBytes: Long? = null,
    @SerialName("resumed_verified_bytes") val resumedVerifiedBytes: Long? = null,
    @SerialName("verified_bytes_per_s_avg") val verifiedBytesPerSAvg: Double? = null,
    @SerialName("seconds_useful_to_complete") val secondsUsefulToComplete: Double? = null,
    @SerialName("useful_kio_s_sensor") val usefulKioSSensor: Double? = null,
)

@Serializable
data class FastFinalFile(
    val path: String,
    val size: Long,
    val sha256: String,
    @SerialName("safe_name") val safeName: String,
    @SerialName("manifest_id") val manifestId: String? = null,
    @SerialName("manifest_sha256") val manifestSha256: String? = null,
    @SerialName("sha256_reread") val sha256Reread: String? = null,
)

@Serializable
data class FastEvent(
    val kind: String,
    @SerialName("t_ms") val tMs: Long = 0,
    val detail: String? = null,
)

@Serializable
data class FastCounters(
    val submitted: Long = 0,
    val accepted: Long = 0,
    @SerialName("refused_queue_full") val refusedQueueFull: Long = 0,
    @SerialName("evicted_predicted_covered") val evictedPredictedCovered: Long = 0,
    @SerialName("lost_consecutive") val lostConsecutive: Long = 0,
    @SerialName("frames_processed") val framesProcessed: Long = 0,
    @SerialName("states_closed") val statesClosed: Long = 0,
    @SerialName("states_output") val statesOutput: Long = 0,
    @SerialName("states_undecodable") val statesUndecodable: Long = 0,
    @SerialName("abandoned_epoch") val abandonedEpoch: Long = 0,
    @SerialName("abandoned_before_calibration") val abandonedBeforeCalibration: Long = 0,
    @SerialName("abandoned_before_ldpc") val abandonedBeforeLdpc: Long = 0,
    @SerialName("ldpc_capped_states") val ldpcCappedStates: Long = 0,
    @SerialName("states_never_seen") val statesNeverSeen: Long = 0,
    @SerialName("states_lost") val statesLost: Long = 0,
    @SerialName("worker_panicked") val workerPanicked: Boolean = false,
    @SerialName("wall_s") val wallS: Double? = null,
)

@Serializable
data class FastQueue(val capacity: Int = 0, val max: Int = 0, val mean: Double? = null)

@Serializable
data class FastQueues(
    val input: FastQueue = FastQueue(),
    val calib: FastQueue = FastQueue(),
    val ldpc: FastQueue = FastQueue(),
)

@Serializable
data class FastThreadBusy(
    val name: String,
    @SerialName("busy_s") val busyS: Double? = null,
    @SerialName("busy_fraction") val busyFraction: Double? = null,
    @SerialName("busy_fraction_1s") val busyFraction1s: Double? = null,
)

/** Retard d'un étage (ms) : cumulé (`p50`, `p95`) et récent (1 024 derniers). */
@Serializable
data class FastLatency(
    val n: Long = 0,
    val mean: Double? = null,
    val max: Double? = null,
    val p50: Double? = null,
    val p95: Double? = null,
    @SerialName("recent_n") val recentN: Long = 0,
    @SerialName("recent_p50") val recentP50: Double? = null,
    @SerialName("recent_p95") val recentP95: Double? = null,
    @SerialName("recent_max") val recentMax: Double? = null,
)

@Serializable
data class FastLatencies(
    val submit: FastLatency = FastLatency(),
    val front: FastLatency = FastLatency(),
    val calib: FastLatency = FastLatency(),
    val ldpc: FastLatency = FastLatency(),
    @SerialName("state_total") val stateTotal: FastLatency = FastLatency(),
    val ingest: FastLatency = FastLatency(),
)

@Serializable
data class FastPipeline(
    val running: Boolean = false,
    @SerialName("threads_config") val threadsConfig: List<Int> = emptyList(),
    val counters: FastCounters = FastCounters(),
    @SerialName("realtime_held") val realtimeHeld: Boolean? = null,
    val queues: FastQueues = FastQueues(),
    val threads: List<FastThreadBusy> = emptyList(),
    @SerialName("busy_threads") val busyThreads: Double? = null,
    @SerialName("busy_threads_1s") val busyThreads1s: Double? = null,
    @SerialName("stats_age_ms") val statsAgeMs: Long? = null,
    /** Durée du plus long relevé des compteurs natifs (attente possible du fil des images, ms). */
    @SerialName("stats_refresh_ms_max") val statsRefreshMsMax: Double? = null,
    /** Segments de pipeline : 1 + reprises après une pause. */
    val segments: Long = 1,
    @SerialName("latency_ms") val latencyMs: FastLatencies = FastLatencies(),
)

@Serializable
data class FastCoreFrames(val core: Int, val frames: Long)

@Serializable
data class FastCpu(
    val probe: Boolean = false,
    @SerialName("frames_by_core") val framesByCore: List<FastCoreFrames> = emptyList(),
    @SerialName("frames_core_changed") val framesCoreChanged: Long = 0,
    @SerialName("cur_khz") val curKhz: List<Long?> = emptyList(),
)

@Serializable
data class FastProcess(
    @SerialName("rss_bytes") val rssBytes: Long? = null,
    @SerialName("rss_peak_bytes") val rssPeakBytes: Long? = null,
    val threads: Long? = null,
    @SerialName("cpu_time_ns") val cpuTimeNs: Long? = null,
    @SerialName("cpu_cores_1s") val cpuCores1s: Double? = null,
    @SerialName("cpu_cores_avg") val cpuCoresAvg: Double? = null,
)

@Serializable
data class FastDevice(
    @SerialName("thermal_status") val thermalStatus: Int? = null,
    @SerialName("thermal_headroom") val thermalHeadroom: Double? = null,
    @SerialName("battery_current_ua") val batteryCurrentUa: Long? = null,
    @SerialName("battery_voltage_mv") val batteryVoltageMv: Long? = null,
    @SerialName("battery_temperature_dc") val batteryTemperatureDc: Long? = null,
    @SerialName("battery_level_pct") val batteryLevelPct: Long? = null,
    val charging: Boolean? = null,
    val plugged: Int? = null,
    @SerialName("thermal_status_name") val thermalStatusName: String? = null,
    @SerialName("age_ms") val ageMs: Long? = null,
)

@Serializable
data class FastFingerprint(
    val states: Long = 0,
    @SerialName("blocks_shown") val blocksShown: Long = 0,
    @SerialName("blocks_decoded") val blocksDecoded: Long = 0,
    @SerialName("decode_sha256") val decodeSha256: String,
    @SerialName("blocks_sha256") val blocksSha256: String,
    @SerialName("states_sha256") val statesSha256: String,
)

@Serializable
data class FastTraceInfo(
    val active: Boolean = false,
    val lines: Long = 0,
    @SerialName("run_id") val runId: String? = null,
)

/** Bilan de la finalisation ([VorqaluxReceiver.resultJson], le même que [NativeCore.nativeFastFinalize]). */
@Serializable
data class FastFinal(
    val abi: Int,
    val status: String,
    val reason: String = "",
    @SerialName("final_file") val finalFile: FastFinalFile? = null,
    val snapshot: FastSnapshot,
) {
    /** SHA-256 relu sur disque égal au manifeste. */
    val passed: Boolean get() = status == "PASS"

    companion object {
        fun parse(text: String): FastFinal = Snapshot.json.decodeFromString(serializer(), text)
    }
}

/**
 * Libellés des issues de la soumission d'une image, écrits dans les traces et les bilans. Codes de
 * [NativeCore.nativeFastSubmitFrame] ; les issues du SDK y sont ramenées par [of], et ses erreurs portent
 * déjà les mêmes numéros (`E_INVALID_ARGUMENT`, `E_BUFFER_TOO_SMALL`, `E_INTERNAL`).
 */
object FastCodes {
    /** Issue sans libellé propre : comptée « AUTRE ». */
    const val OTHER: Int = Int.MIN_VALUE

    /** Code d'une issue du SDK ; énumération ouverte : une valeur nouvelle vaut [OTHER]. */
    fun of(outcome: VorqaluxReceiver.SubmitOutcome): Int = when (outcome) {
        VorqaluxReceiver.SubmitOutcome.ACCEPTED -> NativeCore.FAST_ACCEPTED
        VorqaluxReceiver.SubmitOutcome.SKIPPED -> NativeCore.FAST_SKIPPED_STANDBY
        VorqaluxReceiver.SubmitOutcome.DROPPED_QUEUE_FULL -> NativeCore.E_QUEUE_FULL
        VorqaluxReceiver.SubmitOutcome.PAUSED -> NativeCore.E_PAUSED
        VorqaluxReceiver.SubmitOutcome.CLOSED -> NativeCore.E_CLOSED
        VorqaluxReceiver.SubmitOutcome.UNKNOWN_SOURCE -> NativeCore.E_UNKNOWN_SOURCE
        else -> OTHER
    }

    /** Index d'un code dans les tableaux de compteurs ([NAMES]). */
    fun index(code: Int): Int = when (code) {
        NativeCore.FAST_ACCEPTED -> 0
        NativeCore.E_QUEUE_FULL -> 1
        NativeCore.E_PAUSED -> 2
        NativeCore.E_CLOSED -> 3
        NativeCore.E_INVALID_HANDLE -> 4
        NativeCore.E_INVALID_ARGUMENT -> 5
        NativeCore.E_BUFFER_TOO_SMALL -> 6
        NativeCore.E_INTERNAL -> 7
        else -> 8
    }

    val NAMES = listOf(
        "ACCEPTED", "E_QUEUE_FULL", "E_PAUSED", "E_CLOSED", "E_INVALID_HANDLE",
        "E_INVALID_ARGUMENT", "E_BUFFER_TOO_SMALL", "E_INTERNAL", "AUTRE",
    )

    fun name(code: Int): String = NAMES[index(code)]
}

/**
 * Configuration JSON de [NativeCore.nativeFastCreate] (champs de crates/ffi/src/session/fast/
 * config.rs). Les valeurs `null` ne sont pas écrites : le natif prend alors ses défauts. Les
 * bornes sont celles du natif, vérifiées ici pour refuser tôt une valeur absurde.
 */
data class FastConfig(
    val frontThreads: Int? = null,
    val ldpcThreads: Int? = null,
    val inputQueue: Int? = null,
    val degrade: Boolean? = null,
    /** 4 pour un banc qui rejoue un extrait EN BOUCLE (sinon 16, défaut natif). */
    val backTolerance: Int? = null,
    val pinFront: List<Int>? = null,
    val pinCalib: List<Int>? = null,
    val pinLdpc: List<Int>? = null,
    val pinMode: String? = null,
    val cpuProbe: Boolean? = null,
    /** `manual` (accord de l'utilisateur, comme P0) ou `first` (bancs). */
    val accept: String = ACCEPT_MANUAL,
    val expectSha256: String? = null,
    val diskBudgetBytes: Long? = null,
    val decodeThreads: Int? = null,
    val autoFinalize: Boolean = true,
    val fingerprint: Boolean = false,
    val experimentalCodes: Boolean? = null,
) {
    init {
        frontThreads?.let { require(it in 1..8) { "front_threads 1..8" } }
        ldpcThreads?.let { require(it in 1..8) { "ldpc_threads 1..8" } }
        inputQueue?.let { require(it in 1..4096) { "input_queue 1..4096" } }
        backTolerance?.let { require(it in 1..65535) { "back_tolerance 1..65535" } }
        decodeThreads?.let { require(it in 0..2) { "decode_threads 0..2" } }
        diskBudgetBytes?.let { require(it >= 0) { "disk_budget_bytes ≥ 0" } }
        require(accept == ACCEPT_MANUAL || accept == ACCEPT_FIRST) { "accept : manual ou first" }
        pinMode?.let { require(it == "per_thread" || it == "set") { "pin_mode : per_thread ou set" } }
        for (l in listOfNotNull(pinFront, pinCalib, pinLdpc)) {
            require(l.isNotEmpty() && l.all { it in 0..1023 }) { "listes de cœurs : 0..1023, non vides" }
        }
        expectSha256?.let { require(it.length == 64 && it.all { c -> c in '0'..'9' || c in 'a'..'f' }) { "expect_sha256 : 64 hex minuscules" } }
    }

    fun toJsonObject(): JsonObject = buildJsonObject {
        frontThreads?.let { put("front_threads", it) }
        ldpcThreads?.let { put("ldpc_threads", it) }
        inputQueue?.let { put("input_queue", it) }
        degrade?.let { put("degrade", it) }
        backTolerance?.let { put("back_tolerance", it) }
        pinFront?.let { l -> put("pin_front", buildJsonArray { l.forEach { add(JsonPrimitive(it)) } }) }
        pinCalib?.let { l -> put("pin_calib", buildJsonArray { l.forEach { add(JsonPrimitive(it)) } }) }
        pinLdpc?.let { l -> put("pin_ldpc", buildJsonArray { l.forEach { add(JsonPrimitive(it)) } }) }
        pinMode?.let { put("pin_mode", it) }
        cpuProbe?.let { put("cpu_probe", it) }
        put("accept", accept)
        expectSha256?.let { put("expect_sha256", it) }
        diskBudgetBytes?.let { put("disk_budget_bytes", it) }
        decodeThreads?.let { put("decode_threads", it) }
        put("auto_finalize", autoFinalize)
        put("fingerprint", fingerprint)
        experimentalCodes?.let { put("experimental_codes", it) }
    }

    fun toJson(): String = toJsonObject().toString()

    /**
     * Réglages pour le SDK : le consentement et le budget sont des champs de sa configuration, le reste passe
     * dans `advancedJson`, qui refuse ces clés. Accord manuel seulement ; un contenu déjà accepté reprend sans
     * question (défaut du SDK).
     */
    fun toSdkConfig(): VorqaluxReceiver.Config {
        require(accept == ACCEPT_MANUAL && expectSha256 == null) { "SDK : consentement manuel, sans SHA-256 attendu" }
        return VorqaluxReceiver.Config(sdkBudget(diskBudgetBytes)).apply {
            advancedJson = JsonObject(toJsonObject() - SDK_FIELDS).toString()
        }
    }

    companion object {
        /** Clés que le SDK porte dans `VorqaluxReceiver.Config`. */
        private val SDK_FIELDS = setOf("accept", "expect_sha256", "disk_budget_bytes")

        /**
         * Budget disque pour le SDK, qui l'exige positif. Place libre inconnue ([bytes] nul) : aucun plafond,
         * comme avant, donc aucun fichier refusé pour ce motif. Place nulle : 1 octet, qui refuse tout fichier
         * comme le faisait 0 (il faut toujours au moins 64 Mio de temporaires).
         */
        fun sdkBudget(bytes: Long?): Long = bytes?.coerceAtLeast(1) ?: Long.MAX_VALUE

        const val ACCEPT_MANUAL = "manual"
        const val ACCEPT_FIRST = "first"

        /**
         * Fusionne un JSON de réglages supplémentaires (banc : extra `vq_config`) dans [base] :
         * chaque clé de [extra] remplace celle de [base]. Le natif refuse ensuite toute clé
         * inconnue (`[INVALID_ARGUMENT]`). [extra] doit être un objet JSON.
         */
        fun merge(base: JsonObject, extra: String?): JsonObject {
            if (extra.isNullOrBlank()) return base
            val e = Snapshot.json.parseToJsonElement(extra)
            require(e is JsonObject) { "vq_config : objet JSON attendu" }
            return JsonObject(base + e)
        }
    }
}

/**
 * État de l'appareil relevé par l'application : le natif ne lit aucun capteur. `null` = non lu (champ
 * omis). [toSdk] pour le SDK, [toJson] pour l'ancien pont ([NativeCore.nativeFastSetDeviceState]).
 */
data class DeviceState(
    val thermalStatus: Int? = null,
    val thermalHeadroom: Double? = null,
    val batteryCurrentUa: Long? = null,
    val batteryVoltageMv: Long? = null,
    val batteryTemperatureDc: Long? = null,
    val batteryLevelPct: Long? = null,
    /** `BatteryManager.isCharging()` : la batterie se charge réellement (faux si la charge est suspendue). */
    val charging: Boolean? = null,
    /** `EXTRA_PLUGGED` : 0 aucun câble, 1 secteur, 2 USB, 4 sans fil, 8 station. */
    val plugged: Int? = null,
) {
    fun toJsonObject(): JsonObject = buildJsonObject {
        thermalStatus?.takeIf { it in 0..6 }?.let { put("thermal_status", it) }
        thermalHeadroom?.takeIf { it.isFinite() }?.let { put("thermal_headroom", it) }
        batteryCurrentUa?.let { put("battery_current_ua", it) }
        batteryVoltageMv?.let { put("battery_voltage_mv", it) }
        batteryTemperatureDc?.let { put("battery_temperature_dc", it) }
        batteryLevelPct?.let { put("battery_level_pct", it) }
        charging?.let { put("charging", it) }
        plugged?.takeIf { it >= 0 }?.let { put("plugged", it) }
    }

    fun toJson(): String = toJsonObject().toString()

    /** Mêmes champs et mêmes valeurs écartées que [toJsonObject]. */
    fun toSdk(): VorqaluxReceiver.DeviceState {
        val s = this
        return VorqaluxReceiver.DeviceState().apply {
            thermalStatus = s.thermalStatus?.takeIf { it in 0..6 }
            thermalHeadroom = s.thermalHeadroom?.takeIf { it.isFinite() }
            batteryCurrentUa = s.batteryCurrentUa
            batteryVoltageMv = s.batteryVoltageMv
            batteryTemperatureDc = s.batteryTemperatureDc
            batteryLevelPct = s.batteryLevelPct
            charging = s.charging
            plugged = s.plugged?.takeIf { it >= 0 }
        }
    }
}

/** Valeur JSON d'un nombre facultatif (non fini ou null = `null`). */
fun jsonNumber(v: Double?): JsonElement = if (v == null || !v.isFinite()) JsonNull else JsonPrimitive(v)

/** Valeur JSON d'un entier facultatif. */
fun jsonNumber(v: Long?): JsonElement = if (v == null) JsonNull else JsonPrimitive(v)
