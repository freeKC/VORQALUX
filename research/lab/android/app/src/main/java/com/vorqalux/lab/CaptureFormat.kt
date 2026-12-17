package com.vorqalux.lab

/**
 * Valeurs effectives d'un TotalCaptureResult, associées à l'image par SENSOR_TIMESTAMP (égal à
 * Image.timestamp pour la même capture). null = non fourni par le HAL.
 */
data class FrameMeta(
    val timestampNs: Long,
    val frameNumber: Long,
    val exposureNs: Long?,
    val iso: Int?,
    val frameDurationNs: Long?,
    val rollingShutterSkewNs: Long?,
    val focusDistance: Float?,
    val aeState: Int?,
    val afState: Int?,
    val awbState: Int?,
    val aeMode: Int?,
    val afMode: Int?,
    val aeLock: Boolean?,
    val awbLock: Boolean?,
    val noiseReductionMode: Int?,
    val edgeMode: Int?,
    val oisMode: Int?,
    val videoStabMode: Int?,
    val distortionMode: Int?,
)

/**
 * Format « jeu de captures » vqlab-capture-1 (CONTRAT, voir research/lab/docs/CAPTURE_ANDROID.md) :
 * meta.json, frames.jsonl, luma.raw, chroma.raw (optionnel). Fonctions pures.
 */
object CaptureFormat {
    const val FORMAT = "vqlab-capture-1"
    const val META = "meta.json"

    /** Métadonnées d'un jeu dont l'écriture a échoué (jamais lu comme un jeu complet). */
    const val META_PARTIAL = "meta.partial.json"
    const val FRAMES = "frames.jsonl"
    const val LUMA = "luma.raw"
    const val CHROMA = "chroma.raw"
    const val STATS = "stats.json"

    fun lumaBytes(width: Int, height: Int): Long = width.toLong() * height

    /** Plans UV entrelacés (U,V) sous-échantillonnés 2×2 : (w/2)×(h/2)×2 octets. */
    fun chromaBytes(width: Int, height: Int): Long = (width / 2).toLong() * (height / 2) * 2

    fun frameBytes(width: Int, height: Int, chroma: Boolean): Long =
        lumaBytes(width, height) + if (chroma) chromaBytes(width, height) else 0

    /**
     * Images perdues entre deux images enregistrées consécutives, d'après les horodatages
     * capteur : round(Δt / période) − 1, jamais négatif. `prevTs` null (première image) → 0.
     * La période est la durée d'image rapportée par le HAL pour cette image, sinon la nominale.
     */
    fun droppedBefore(prevTs: Long?, ts: Long, periodNs: Long): Int {
        if (prevTs == null || periodNs <= 0) return 0
        val delta = ts - prevTs
        if (delta <= 0) return 0
        val k = (delta + periodNs / 2) / periodNs
        return (k - 1).coerceIn(0, Int.MAX_VALUE.toLong()).toInt()
    }

    /** Une ligne de frames.jsonl (champs du contrat, dans l'ordre du contrat). */
    fun frameLine(
        index: Long,
        timestampNs: Long,
        meta: FrameMeta?,
        lumaOffset: Long,
        chromaOffset: Long?,
        droppedBefore: Int,
    ): String = JsonObj()
        .put("index", index)
        .put("sensor_timestamp_ns", timestampNs)
        .put("exposure_ns", meta?.exposureNs)
        .put("iso", meta?.iso)
        .put("frame_duration_ns", meta?.frameDurationNs)
        .put("rolling_shutter_skew_ns", meta?.rollingShutterSkewNs)
        .put("focus_distance", meta?.focusDistance)
        .put("luma_offset", lumaOffset)
        .put("chroma_offset", chromaOffset)
        .put("dropped_before", droppedBefore)
        .toString()

    /** meta.json (champs du contrat, dans l'ordre du contrat). */
    fun metaJson(
        device: String,
        cameraId: String,
        width: Int,
        height: Int,
        chroma: Boolean,
        fpsTarget: Number,
        exposureNsRequested: Long?,
        isoRequested: Int?,
        focusMode: String,
        notes: String,
        frameCount: Long,
        settingsConfirmed: Boolean? = null,
        incomplete: Boolean = false,
    ): String = JsonObj()
        .put("format", FORMAT)
        .put("device", device)
        .put("camera_id", cameraId)
        .put("width", width)
        .put("height", height)
        .put("chroma", chroma)
        .put("fps_target", fpsTarget)
        .put("exposure_ns_requested", exposureNsRequested)
        .put("iso_requested", isoRequested)
        .put("focus_mode", focusMode)
        .put("notes", notes)
        .put("frame_count", frameCount)
        .also { o ->
            // Extensions tolérées par le contrat (lues par vqlab, CaptureSet::warnings).
            if (settingsConfirmed != null) o.put("settings_confirmed", settingsConfirmed)
            if (incomplete) o.put("incomplete", true)
        }
        .toString()
}

/**
 * Politique de verrouillage des réglages (relecture : une rafale démarrée après expiration du
 * verrou portait des images à pose et ISO non demandés, marquées ok:true).
 */
object LockPolicy {
    /** Tolérance de pose relative (≈ 3 %, arrondi du HAL à la ligne capteur). */
    fun exposureOk(actual: Long?, wanted: Long): Boolean = actual != null && kotlin.math.abs(actual - wanted) <= wanted / 33

    /** Tolérance d'ISO (5 % + 1). */
    fun isoOk(actual: Int?, wanted: Int): Boolean = actual != null && kotlin.math.abs(actual - wanted) <= wanted / 20 + 1

    /** Décision à l'expiration du verrou. */
    sealed class Timeout {
        /** Rafale refusée (mode manuel non confirmé, `force` absent). */
        data class Refuse(val why: String) : Timeout()

        /** Rafale gardée : en mode manuel, l'admission attend la première image dans la tolérance. */
        data class Record(val waitForTolerance: Boolean) : Timeout()
    }

    fun onTimeout(manual: Boolean, force: Boolean, pending: String): Timeout = when {
        manual && !force -> Timeout.Refuse(
            "réglages manuels non confirmés par la caméra ($pending) : rafale refusée (force=true pour filmer " +
                "quand même, à partir de la première image conforme)",
        )
        manual -> Timeout.Record(waitForTolerance = true)
        else -> Timeout.Record(waitForTolerance = false)
    }
}

/** Budget disque d'une rafale : plafond strict de l'application et réserve d'espace libre. */
object DiskBudget {
    const val DEFAULT_CAP_MIB = 8_192L
    const val MIN_FREE_RESERVE_BYTES = 2L shl 30

    /** Rend null si la rafale tient, sinon le motif du refus. */
    fun check(plannedBytes: Long, usedBytes: Long, capBytes: Long, usableBytes: Long, reserveBytes: Long = MIN_FREE_RESERVE_BYTES): String? {
        if (plannedBytes <= 0) return "taille prévue nulle"
        if (usedBytes + plannedBytes > capBytes) {
            return "plafond disque : ${mib(usedBytes)} Mio utilisés + ${mib(plannedBytes)} Mio prévus > plafond ${mib(capBytes)} Mio " +
                "(supprimer des jeux : action DELETE, ou relever cap_mib : action CONFIG)"
        }
        if (usableBytes - plannedBytes < reserveBytes) {
            return "espace libre insuffisant : ${mib(usableBytes)} Mio libres, ${mib(plannedBytes)} Mio prévus, réserve ${mib(reserveBytes)} Mio"
        }
        return null
    }

    fun mib(b: Long): Long = b shr 20
}

/** Taille YUV_420_888 annoncée et sa durée d'image minimale (getOutputMinFrameDuration). */
data class YuvSize(val width: Int, val height: Int, val minFrameDurationNs: Long) {
    val pixels: Long get() = width.toLong() * height
}

/** Plage CONTROL_AE_TARGET_FPS_RANGE. */
data class FpsRange(val lower: Int, val upper: Int) {
    override fun toString(): String = "[$lower,$upper]"
}

/** Mode résolu (taille annoncée + cadence + plage AE). */
data class ResolvedMode(
    val width: Int,
    val height: Int,
    val fps: Int,
    val aeRange: FpsRange?,
    val minFrameDurationNs: Long,
    val warning: String?,
) {
    val frameDurationNs: Long get() = 1_000_000_000L / fps
}

object ModeResolver {
    /** Tolérance sur la durée minimale (arrondis des HAL : 33 333 334 ns pour 30 i/s). */
    private const val TOLERANCE_NS = 100_000L

    /**
     * Plage AE pour une cadence : [fps, fps] si annoncée, sinon la plage de borne haute `fps`
     * ayant la borne basse la plus haute ; null si aucune.
     */
    fun aeRangeFor(fps: Int, ranges: List<FpsRange>): FpsRange? =
        ranges.firstOrNull { it.lower == fps && it.upper == fps }
            ?: ranges.filter { it.upper == fps }.maxByOrNull { it.lower }

    /**
     * Résout taille et cadence contre les capacités annoncées. Sans `force`, refuse une taille
     * non annoncée, une cadence dont la durée minimale de la taille ne tient pas, ou une cadence
     * sans plage AE. Avec `force`, tente quand même (avertissement consigné).
     */
    fun resolve(req: SizeRequest, fps: Int, sizes: List<YuvSize>, ranges: List<FpsRange>, force: Boolean): Pair<ResolvedMode?, String?> {
        if (sizes.isEmpty()) return null to "aucune taille YUV_420_888 annoncée"
        val y = when (req) {
            SizeRequest.Max -> sizes.maxByOrNull { it.pixels }!!
            is SizeRequest.Exact -> sizes.firstOrNull { it.width == req.width && it.height == req.height }
                ?: return null to "taille ${req.width}×${req.height} non annoncée en YUV_420_888 " +
                    "(annoncées : ${sizes.sortedByDescending { it.pixels }.take(12).joinToString { "${it.width}×${it.height}" }}…)"
        }
        val budget = 1_000_000_000L / fps
        val warnings = mutableListOf<String>()
        if (y.minFrameDurationNs > budget + TOLERANCE_NS) {
            val maxFps = if (y.minFrameDurationNs > 0) 1e9 / y.minFrameDurationNs else Double.NaN
            val msg = "durée minimale ${y.minFrameDurationNs} ns pour ${y.width}×${y.height} : $fps i/s non annoncé " +
                "(maximum ${Json.number(maxFps)} i/s)"
            if (!force) return null to msg
            warnings += msg
        }
        val ae = aeRangeFor(fps, ranges)
        if (ae == null) {
            val msg = "aucune plage AE de borne haute $fps (annoncées : ${ranges.joinToString()})"
            if (!force) return null to msg
            warnings += msg
        }
        return ResolvedMode(y.width, y.height, fps, ae, y.minFrameDurationNs, warnings.joinToString(" ; ").ifEmpty { null }) to null
    }
}
