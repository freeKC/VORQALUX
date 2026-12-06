package com.vorqalux.receiver.camera

/** Taille de flux (orientation capteur). */
data class Size2(val width: Int, val height: Int) {
    override fun toString(): String = "${width}×$height"
    val pixels: Long get() = width.toLong() * height.toLong()
}

/** Plage CONTROL_AE_TARGET_FPS_RANGE. */
data class FpsRange(val lower: Int, val upper: Int) {
    override fun toString(): String = "[$lower, $upper]"
}

/** Taille YUV_420_888 annoncée et sa durée d'image minimale (getOutputMinFrameDuration). */
data class YuvSize(val size: Size2, val minFrameDurationNs: Long)

/**
 * Mode de capture candidat, construit uniquement à partir de combinaisons annoncées par la
 * caméra : taille YUV_420_888 présente, durée minimale compatible avec la cadence, plage AE
 * permettant cette cadence.
 */
data class CaptureMode(
    val size: Size2,
    val fps: Int,
    val aeRange: FpsRange,
    val minFrameDurationNs: Long,
) {
    val id: String get() = "${size.width}x${size.height}@$fps"
    val label: String get() = "${size.width}×${size.height} à $fps i/s"
    val frameDurationNs: Long get() = 1_000_000_000L / fps
}

object CaptureModes {
    /** Tailles visées (DOSSIER §10.1) : 720p, 1080p, 2160p. */
    val TARGET_SIZES = listOf(Size2(1280, 720), Size2(1920, 1080), Size2(3840, 2160))

    /** Cadences visées. */
    val TARGET_FPS = listOf(30, 60)

    /** Mode par défaut : 1920×1080 à 30 i/s. */
    const val DEFAULT_ID = "1920x1080@30"

    /** Tolérance sur la durée minimale (arrondis des HAL : 33 333 334 ns pour 30 i/s). */
    private const val TOLERANCE_NS = 100_000L

    /**
     * Plage AE pour une cadence : [fps, fps] si annoncée, sinon la plage de borne haute `fps`
     * ayant la borne basse la plus haute ; null si aucune.
     */
    fun aeRangeFor(fps: Int, ranges: List<FpsRange>): FpsRange? =
        ranges.firstOrNull { it.lower == fps && it.upper == fps }
            ?: ranges.filter { it.upper == fps }.maxByOrNull { it.lower }

    /** Modes candidats réellement annoncés, du plus léger au plus lourd. */
    fun candidates(yuv: List<YuvSize>, aeRanges: List<FpsRange>): List<CaptureMode> {
        val out = mutableListOf<CaptureMode>()
        for (size in TARGET_SIZES) {
            val y = yuv.firstOrNull { it.size == size } ?: continue
            if (y.minFrameDurationNs <= 0) continue // durée inconnue : on ne présume rien
            for (fps in TARGET_FPS) {
                val budget = 1_000_000_000L / fps
                if (y.minFrameDurationNs > budget + TOLERANCE_NS) continue
                val ae = aeRangeFor(fps, aeRanges) ?: continue
                out += CaptureMode(size, fps, ae, y.minFrameDurationNs)
            }
        }
        return out.sortedWith(compareBy({ it.size.pixels }, { it.fps }))
    }

    /** Mode demandé s'il existe, sinon 1080p30, sinon le premier candidat. */
    fun select(candidates: List<CaptureMode>, wantedId: String?): CaptureMode? =
        candidates.firstOrNull { it.id == wantedId }
            ?: candidates.firstOrNull { it.id == DEFAULT_ID }
            ?: candidates.firstOrNull()

    /**
     * Mode imposé par le mode de réception :
     * - STABLE : 1080p30 (charge et chaleur modérées) ;
     * - TURBO : le plus de pixels par seconde parmi les candidats (choix statique, voir limites) ;
     * - AUTO / MANUAL : choix de l'utilisateur.
     */
    fun forReception(mode: ReceptionMode, candidates: List<CaptureMode>, userId: String?): CaptureMode? = when (mode) {
        ReceptionMode.STABLE -> candidates.firstOrNull { it.id == DEFAULT_ID } ?: select(candidates, userId)
        ReceptionMode.TURBO -> candidates.maxWithOrNull(compareBy({ it.size.pixels * it.fps }, { it.size.pixels }))
        ReceptionMode.AUTO, ReceptionMode.MANUAL -> select(candidates, userId)
    }

    /** Modes de repli si la session échoue : candidats plus légers, du plus lourd au plus léger. */
    fun fallbacks(candidates: List<CaptureMode>, failed: CaptureMode): List<CaptureMode> =
        candidates.filter { it.size.pixels * it.fps < failed.size.pixels * failed.fps }
            .sortedByDescending { it.size.pixels * it.fps }

    /**
     * Taille d'aperçu : la plus grande taille SurfaceTexture de même rapport d'aspect que
     * l'analyse et ≤ 1920×1080 ; à défaut la taille d'analyse elle-même si annoncée.
     */
    fun previewSize(previewSizes: List<Size2>, analysis: Size2): Size2? {
        val sameAspect = previewSizes.filter {
            it.width.toLong() * analysis.height == it.height.toLong() * analysis.width &&
                it.width <= 1920 && it.height <= 1080
        }
        return sameAspect.maxByOrNull { it.pixels } ?: previewSizes.firstOrNull { it == analysis }
    }
}

/** Modes de réception (RX uniquement, rien n'est jamais envoyé à l'émetteur). */
enum class ReceptionMode(val label: String, val description: String) {
    AUTO("Auto", "Exposition, mise au point et balance automatiques, verrouillées après accrochage de l'écran ; résolution choisie."),
    STABLE("Stable", "1920×1080 à 30 i/s, un seul thread de décodage : faible charge et chauffe."),
    TURBO("Turbo", "Mode annoncé le plus lourd (pixels × cadence) : plus de détails lisibles, plus de chaleur."),
    MANUAL("Manuel", "Exposition manuelle (1/60 à 1/480 s) et ISO le plus bas conservant la luminosité de l'auto-exposition."),
}
