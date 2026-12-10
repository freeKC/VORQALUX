package com.vorqalux.receiver.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

/**
 * Modèle de l'instantané JSON rendu par [NativeCore.nativeSnapshotJson] (contrat documenté dans
 * NativeCore.kt et crates/ffi/src/session/snapshot.rs). Aucune valeur n'est calculée ici : une
 * grandeur absente du JSON (ou `null`) reste `null` et s'affiche `Format.UNKNOWN` (trait d'union).
 */
@Serializable
data class Snapshot(
    val abi: Int,
    val state: String,
    @SerialName("rx_state") val rxState: String? = null,
    val paused: Boolean = false,
    val error: String? = null,
    @SerialName("background_error") val backgroundError: String? = null,
    @SerialName("last_rejection") val lastRejection: String? = null,
    @SerialName("last_frame_error") val lastFrameError: String? = null,
    @SerialName("pending_manifest") val pendingManifest: ManifestView? = null,
    val manifest: ManifestView? = null,
    val progress: ProgressView? = null,
    val chunks: ChunkCounts = ChunkCounts(),
    @SerialName("chunk_map") val chunkMap: ChunkMapView = ChunkMapView(),
    val lanes: List<LaneView> = emptyList(),
    @SerialName("active_lanes") val activeLanes: List<String> = emptyList(),
    val throughput: ThroughputView = ThroughputView(),
    val time: TimeView = TimeView(),
    val screen: ScreenView = ScreenView(),
    val frames: FramesView = FramesView(),
    val storage: StorageView? = null,
    val counters: CountersView? = null,
    @SerialName("rx_counters") val rxCounters: JsonObject? = null,
    @SerialName("final_file") val finalFile: FinalFileView? = null,
    val process: ProcessView? = null,
    /** Cumul par tuile et par voie (B, H, V, D) sur les images verrouillées. */
    val tiles: List<TileView> = emptyList(),
    @SerialName("tiles_overflow") val tilesOverflow: Long = 0,
    /** Enregistreur d'images caméra ; null s'il n'a jamais été lancé pour ce handle. */
    @SerialName("frame_dump") val frameDump: FrameDumpView? = null,
    /** Entonnoir cumulé de la capture aux octets prouvés (docs/TRACE_FUNNEL.md). */
    val funnel: FunnelView? = null,
    /** Débits de l'entonnoir : instantanés (fenêtre glissante) et moyens de la session active. */
    @SerialName("funnel_rates") val funnelRates: FunnelRatesView? = null,
) {
    /** Voie B (fondamentale), si présente. */
    val laneB: LaneView? get() = lanes.firstOrNull { it.lane == "B" }

    /** Vrai uniquement quand le SHA-256 complet a été vérifié et le fichier publié. */
    val isVerifiedComplete: Boolean get() = state == "COMPLETE" && finalFile != null

    companion object {
        val json: Json = Json {
            ignoreUnknownKeys = true
            explicitNulls = false
            coerceInputValues = true
        }

        /** Analyse l'instantané ; lève une exception si le JSON est invalide. */
        fun parse(text: String): Snapshot = json.decodeFromString(serializer(), text)
    }
}

@Serializable
data class ManifestView(
    @SerialName("manifest_id") val manifestId: String,
    @SerialName("safe_name") val safeName: String,
    @SerialName("file_size") val fileSize: Long,
    @SerialName("chunk_count") val chunkCount: Long,
    @SerialName("file_sha256") val fileSha256: String,
    val resumable: Boolean = false,
    @SerialName("required_disk_bytes") val requiredDiskBytes: Long? = null,
    val rejected: Boolean = false,
)

@Serializable
data class ProgressView(
    @SerialName("verified_bytes") val verifiedBytes: Long,
    @SerialName("file_size") val fileSize: Long,
    val fraction: Double? = null,
    @SerialName("chunk_count") val chunkCount: Long,
)

@Serializable
data class ChunkCounts(
    val missing: Long = 0,
    val partial: Long = 0,
    val decoding: Long = 0,
    val verified: Long = 0,
    val quarantined: Long = 0,
)

/** Carte agrégée des chunks : un caractère par cellule (M, P, D, V, Q), au plus 512 cellules. */
@Serializable
data class ChunkMapView(
    @SerialName("chunks_per_cell") val chunksPerCell: Long = 0,
    val cells: Int = 0,
    val worst: String = "",
    val verified: List<Long> = emptyList(),
)

@Serializable
data class LaneRxView(
    val packets: Long = 0,
    @SerialName("fragments_new") val fragmentsNew: Long = 0,
    @SerialName("fragments_duplicate") val fragmentsDuplicate: Long = 0,
    @SerialName("symbols_new") val symbolsNew: Long = 0,
)

@Serializable
data class LaneView(
    val lane: String,
    @SerialName("packets_valid") val packetsValid: Long = 0,
    @SerialName("packets_valid_per_s_5s") val packetsValidPerS5s: Double? = null,
    @SerialName("rs_crc_failures") val rsCrcFailures: Long = 0,
    val attempts: Long = 0,
    @SerialName("crc_rate_5s") val crcRate5s: Double? = null,
    @SerialName("crc_rate_cumulative") val crcRateCumulative: Double? = null,
    val snr: Double? = null,
    val contrast: Double? = null,
    @SerialName("tiles_active_last") val tilesActiveLast: Int? = null,
    val active: Boolean = false,
    @SerialName("rs_corrected_bytes") val rsCorrectedBytes: Long = 0,
    val erasures: Long = 0,
    val rx: LaneRxView? = null,
)

@Serializable
data class ThroughputView(
    @SerialName("window_ms") val windowMs: Long? = null,
    @SerialName("verified_bytes_per_s_5s") val verifiedBytesPerS5s: Double? = null,
    @SerialName("verified_bytes_per_s_avg") val verifiedBytesPerSAvg: Double? = null,
    @SerialName("optical_verified_bytes") val opticalVerifiedBytes: Long? = null,
    @SerialName("resumed_verified_bytes") val resumedVerifiedBytes: Long? = null,
    @SerialName("new_symbols_per_s_5s") val newSymbolsPerS5s: Double? = null,
    @SerialName("new_fragment_bytes_per_s_5s") val newFragmentBytesPerS5s: Double? = null,
)

@Serializable
data class TimeView(
    @SerialName("since_create_ms") val sinceCreateMs: Long = 0,
    @SerialName("wall_ms") val wallMs: Long? = null,
    @SerialName("active_ms") val activeMs: Long = 0,
    @SerialName("session_active_ms") val sessionActiveMs: Long? = null,
)

@Serializable
data class ScreenView(
    val locked: Boolean = false,
    @SerialName("last_lock_age_ms") val lastLockAgeMs: Long? = null,
    val quad: List<List<Double>>? = null,
    @SerialName("quad_display") val quadDisplay: List<List<Double>>? = null,
    @SerialName("image_width") val imageWidth: Int? = null,
    @SerialName("image_height") val imageHeight: Int? = null,
    @SerialName("rotation_deg") val rotationDeg: Int? = null,
    @SerialName("macro_cell_px") val macroCellPx: Double? = null,
    @SerialName("residual_rms_px") val residualRmsPx: Double? = null,
    @SerialName("markers_mask") val markersMask: Int? = null,
    val tracked: Boolean? = null,
    @SerialName("display_quadrant_deg") val displayQuadrantDeg: Int? = null,
    @SerialName("screen_angle_deg") val screenAngleDeg: Double? = null,
    @SerialName("tiles_with_packets") val tilesWithPackets: Int? = null,
    @SerialName("time_to_lock_ms") val timeToLockMs: Long? = null,
    @SerialName("last_relock_ms") val lastRelockMs: Long? = null,
    @SerialName("lock_acquisitions") val lockAcquisitions: Long = 0,
)

@Serializable
data class FramesView(
    val processed: Long = 0,
    val locked: Long = 0,
    @SerialName("no_screen") val noScreen: Long = 0,
    val invalid: Long = 0,
    @SerialName("busy_dropped") val busyDropped: Long = 0,
    @SerialName("backlog_dropped") val backlogDropped: Long = 0,
    @SerialName("packets_backlog_dropped") val packetsBacklogDropped: Long = 0,
    @SerialName("paused_ignored") val pausedIgnored: Long = 0,
    @SerialName("demod_panics") val demodPanics: Long = 0,
    @SerialName("backlog_batches") val backlogBatches: Long = 0,
    @SerialName("timestamp_gap_frames") val timestampGapFrames: Long = 0,
    @SerialName("timestamp_regressions") val timestampRegressions: Long = 0,
    @SerialName("fps_processing_5s") val fpsProcessing5s: Double? = null,
    @SerialName("fps_capture_sensor_5s") val fpsCaptureSensor5s: Double? = null,
    @SerialName("proc_ms_avg") val procMsAvg: Double? = null,
    @SerialName("proc_ms_max") val procMsMax: Double? = null,
    @SerialName("proc_ms_avg_5s") val procMsAvg5s: Double? = null,
    @SerialName("last_width") val lastWidth: Int? = null,
    @SerialName("last_height") val lastHeight: Int? = null,
    @SerialName("last_rotation_deg") val lastRotationDeg: Int? = null,
    @SerialName("last_exposure_ns") val lastExposureNs: Long? = null,
    @SerialName("last_iso") val lastIso: Int? = null,
    @SerialName("last_frame_duration_ns") val lastFrameDurationNs: Long? = null,
    @SerialName("last_readout_skew_ns") val lastReadoutSkewNs: Long? = null,
)

/**
 * Compteurs cumulés d'une tuile (tableaux indexés B, H, V, D) : paquets valides, échecs RS/CRC
 * (voie active, SNR au-dessus du seuil de décodage) et voies actives sous le seuil.
 */
@Serializable
data class TileView(
    val tile: Int,
    @SerialName("frames_visible") val framesVisible: Long = 0,
    val valid: List<Long> = emptyList(),
    @SerialName("rs_fail") val rsFail: List<Long> = emptyList(),
    @SerialName("low_snr") val lowSnr: List<Long> = emptyList(),
) {
    /** Part des tentatives perdues pour la voie [lane] : rs_fail / (valid + rs_fail) ; null sans tentative. */
    fun failureRate(lane: Int): Double? {
        val v = valid.getOrNull(lane) ?: return null
        val f = rsFail.getOrNull(lane) ?: return null
        return if (v + f == 0L) null else f.toDouble() / (v + f)
    }
}

/** État de l'enregistreur d'images caméra (natif). */
@Serializable
data class FrameDumpView(
    val active: Boolean = false,
    @SerialName("dir_name") val dirName: String? = null,
    @SerialName("every_n") val everyN: Int = 0,
    @SerialName("max_frames") val maxFrames: Int = 0,
    @SerialName("max_bytes") val maxBytes: Long = 0,
    val seen: Long = 0,
    val queued: Long = 0,
    val written: Long = 0,
    @SerialName("bytes_written") val bytesWritten: Long = 0,
    @SerialName("dropped_full") val droppedFull: Long = 0,
    @SerialName("skipped_cap") val skippedCap: Long = 0,
    @SerialName("write_failures") val writeFailures: Long = 0,
    @SerialName("limit_reached") val limitReached: Boolean = false,
    val error: String? = null,
)

@Serializable
data class StorageView(
    @SerialName("temp_disk_bytes") val tempDiskBytes: Long = 0,
    @SerialName("temp_disk_cap") val tempDiskCap: Long = 0,
    @SerialName("prebuffer_symbols") val prebufferSymbols: Long = 0,
)

@Serializable
data class CountersView(
    @SerialName("packets_valid") val packetsValid: Long = 0,
    @SerialName("fragments_new") val fragmentsNew: Long = 0,
    @SerialName("fragments_duplicate") val fragmentsDuplicate: Long = 0,
    @SerialName("symbols_new") val symbolsNew: Long = 0,
    @SerialName("symbols_duplicate") val symbolsDuplicate: Long = 0,
    @SerialName("fragment_conflicts") val fragmentConflicts: Long = 0,
    @SerialName("symbol_conflicts") val symbolConflicts: Long = 0,
    val quarantines: Long = 0,
    @SerialName("rs_crc_failures") val rsCrcFailures: Long = 0,
)

@Serializable
data class FinalFileView(
    val path: String,
    val size: Long,
    val sha256: String,
    @SerialName("safe_name") val safeName: String,
)

@Serializable
data class ProcessView(
    @SerialName("rss_bytes") val rssBytes: Long? = null,
    @SerialName("cpu_time_ns") val cpuTimeNs: Long? = null,
    @SerialName("thermal_status") val thermalStatus: String? = null,
    @SerialName("trace_active") val traceActive: Boolean = false,
)

/** Résultat de [NativeCore.nativeFinalize]. */
@Serializable
data class FinalizeResult(
    val path: String,
    val size: Long,
    val sha256: String,
    @SerialName("safe_name") val safeName: String,
    @SerialName("manifest_id") val manifestId: String? = null,
)

/** Liste de [NativeCore.nativeListSessionsJson]. */
@Serializable
data class SessionList(
    val abi: Int = 0,
    @SerialName("store_open") val storeOpen: Boolean = false,
    val sessions: List<StoredSession> = emptyList(),
) {
    companion object {
        fun parse(text: String): SessionList = Snapshot.json.decodeFromString(serializer(), text)
    }
}

@Serializable
data class StoredSession(
    @SerialName("manifest_id") val manifestId: String,
    @SerialName("safe_name") val safeName: String? = null,
    @SerialName("file_size") val fileSize: Long? = null,
    @SerialName("chunk_count") val chunkCount: Long? = null,
    @SerialName("verified_chunks") val verifiedChunks: Long? = null,
    @SerialName("verified_bytes") val verifiedBytes: Long? = null,
    val finalized: Boolean = false,
    @SerialName("final_path") val finalPath: String? = null,
    @SerialName("last_modified_unix_ms") val lastModifiedUnixMs: Long? = null,
    @SerialName("disk_bytes") val diskBytes: Long? = null,
    @SerialName("journal_unreadable") val journalUnreadable: Boolean = false,
)

/** Version de la bibliothèque native ([NativeCore.nativeVersion]). */
@Serializable
data class NativeVersion(
    val abi: Int,
    @SerialName("crate_name") val crateName: String? = null,
    val version: String? = null,
    @SerialName("git_commit") val gitCommit: String? = null,
    @SerialName("target_arch") val targetArch: String? = null,
    @SerialName("target_os") val targetOs: String? = null,
    @SerialName("build_profile") val buildProfile: String? = null,
    val profile: String? = null,
    @SerialName("packet_format") val packetFormat: String? = null,
) {
    companion object {
        fun parse(text: String): NativeVersion = Snapshot.json.decodeFromString(serializer(), text)
    }
}
