package com.vorqalux.receiver.camera

import kotlin.math.abs
import kotlin.math.roundToLong

/**
 * Réglages de capture du mode rapide FF1. Défauts = réglages des séances physiques réussies
 * (séance B, application du labo `com.vorqalux.lab` : 3840 × 2160 à 30 i/s, luminance seule,
 * pose 8 ms, ISO 110, balance des blancs verrouillée, mise au point automatique puis verrouillée,
 * stabilisations, réduction de bruit et accentuation coupées ; `docs/reports/FF1_seanceB.md` et
 * `lab/docs/CAPTURE_ANDROID.md` § 3).
 */
data class FastCaptureSettings(
    val exposureNs: Long = DEFAULT_EXPOSURE_NS,
    val iso: Int = DEFAULT_ISO,
    /** Chauffe AE/AF/AWB automatique avant verrouillage (lab : 1 500 ms). */
    val warmupMs: Long = 1_500L,
    /** Flux d'aperçu (cadrage) en plus de l'ImageReader. */
    val preview: Boolean = true,
) {
    companion object {
        const val DEFAULT_EXPOSURE_NS = 8_000_000L
        const val DEFAULT_ISO = 110

        /** Poses proposées dans l'interface (ns). */
        val EXPOSURES_NS = listOf(4_000_000L, 6_000_000L, 8_000_000L, 10_000_000L)

        /** ISO proposés dans l'interface. */
        val ISOS = listOf(50, 80, 110, 160, 220, 320)
    }
}

/** Capacités de la caméra utiles au mode rapide (lues dans CameraCharacteristics). */
data class FastCaps(
    val id: String,
    val sensorOrientation: Int,
    val yuvSizes: List<YuvSize>,
    val previewSizes: List<Size2>,
    val aeFpsRanges: List<FpsRange>,
    val manualSensor: Boolean,
    val aeModes: List<Int>,
    val afModes: List<Int>,
    val exposureRangeNs: Pair<Long, Long>?,
    val isoRange: Pair<Int, Int>?,
    val maxFrameDurationNs: Long?,
    val noiseReductionModes: List<Int>,
    val edgeModes: List<Int>,
    val oisModes: List<Int>,
    val videoStabilizationModes: List<Int>,
    val distortionModes: List<Int>,
    val awbLockAvailable: Boolean,
    val zoomSupported: Boolean,
)

/** Plan de capture : ce qui sera demandé à Camera2, et pourquoi (notes). */
data class FastPlan(
    val size: Size2,
    val fps: Int,
    val aeRange: FpsRange,
    val frameDurationNs: Long,
    val exposureNs: Long,
    val iso: Int,
    val previewSize: Size2?,
    /** Modes à imposer (null : laissé au défaut du gabarit, non annoncé). */
    val noiseReductionMode: Int?,
    val edgeMode: Int?,
    val oisOff: Boolean,
    val videoStabilizationOff: Boolean,
    val distortionOff: Boolean,
    /** AF continu (vidéo) pendant la chauffe puis verrou par AF_TRIGGER_START ; null = focale fixe. */
    val afMode: Int?,
    val awbLock: Boolean,
    val notes: List<String>,
)

sealed interface FastPlanResult {
    data class Ok(val plan: FastPlan) : FastPlanResult
    data class Refused(val reason: String) : FastPlanResult
}

/** Choix du mode de capture FF1 contre les capacités ANNONCÉES (aucune valeur présumée). */
object FastCameraPlanner {
    val SIZE = Size2(3840, 2160)
    const val FPS = 30
    const val FRAME_DURATION_NS = 33_333_333L

    // Valeurs des constantes CameraMetadata (fixées par l'API, recopiées pour les tests JVM).
    const val MODE_OFF = 0
    const val AE_MODE_OFF = 0
    const val AF_MODE_CONTINUOUS_VIDEO = 3
    const val AF_MODE_AUTO = 1

    /** Tolérance d'arrondi des HAL sur la durée minimale (comme CaptureModes). */
    private const val TOLERANCE_NS = 100_000L

    fun plan(c: FastCaps, s: FastCaptureSettings): FastPlanResult {
        val y = c.yuvSizes.firstOrNull { it.size == SIZE }
            ?: return FastPlanResult.Refused("taille ${SIZE} YUV_420_888 non annoncée par la caméra ${c.id}")
        if (y.minFrameDurationNs <= 0 || y.minFrameDurationNs > FRAME_DURATION_NS + TOLERANCE_NS) {
            return FastPlanResult.Refused(
                "$SIZE : durée d'image minimale ${y.minFrameDurationNs} ns, incompatible avec $FPS i/s",
            )
        }
        val ae = CaptureModes.aeRangeFor(FPS, c.aeFpsRanges)
            ?: return FastPlanResult.Refused("aucune plage AE de borne haute $FPS i/s")
        if (!c.manualSensor || AE_MODE_OFF !in c.aeModes) {
            return FastPlanResult.Refused("pose et ISO manuels non pris en charge (MANUAL_SENSOR ou AE_MODE_OFF absent)")
        }
        val notes = mutableListOf<String>()
        val frameDuration = maxOf(FRAME_DURATION_NS, y.minFrameDurationNs)
        var exp = s.exposureNs
        c.exposureRangeNs?.let { (lo, hi) ->
            val e2 = exp.coerceIn(lo, hi)
            if (e2 != exp) notes += "pose ${exp} ns hors de la plage annoncée [$lo, $hi] : ${e2} ns"
            exp = e2
        }
        if (exp > frameDuration) {
            notes += "pose ${exp} ns > durée d'image : ramenée à $frameDuration ns"
            exp = frameDuration
        }
        var iso = s.iso
        c.isoRange?.let { (lo, hi) ->
            val i2 = iso.coerceIn(lo, hi)
            if (i2 != iso) notes += "ISO $iso hors de la plage annoncée [$lo, $hi] : $i2"
            iso = i2
        }
        val nr = if (MODE_OFF in c.noiseReductionModes) MODE_OFF else null
        if (nr == null) notes += "réduction de bruit OFF non annoncée : mode par défaut du gabarit"
        val edge = if (MODE_OFF in c.edgeModes) MODE_OFF else null
        if (edge == null) notes += "accentuation OFF non annoncée : mode par défaut du gabarit"
        val af = when {
            AF_MODE_CONTINUOUS_VIDEO in c.afModes -> AF_MODE_CONTINUOUS_VIDEO
            AF_MODE_AUTO in c.afModes -> AF_MODE_AUTO
            else -> null
        }
        if (af == null) notes += "mise au point non réglable (focale fixe)"
        if (!c.awbLockAvailable) notes += "AWB_LOCK non annoncé"
        val preview = if (s.preview) CaptureModes.previewSize(c.previewSizes, SIZE) else null
        if (s.preview && preview == null) notes += "aucune taille d'aperçu 16:9 ≤ 1920 × 1080 : capture sans aperçu"
        return FastPlanResult.Ok(
            FastPlan(
                size = SIZE,
                fps = FPS,
                aeRange = ae,
                frameDurationNs = frameDuration,
                exposureNs = exp,
                iso = iso,
                previewSize = preview,
                noiseReductionMode = nr,
                edgeMode = edge,
                oisOff = MODE_OFF in c.oisModes,
                videoStabilizationOff = MODE_OFF in c.videoStabilizationModes,
                distortionOff = MODE_OFF in c.distortionModes,
                afMode = af,
                awbLock = c.awbLockAvailable,
                notes = notes,
            ),
        )
    }
}

/**
 * Contrôle des verrous sur les résultats de capture (mêmes tolérances que le labo : pose ±3 %,
 * ISO ±5 %, AF `FOCUSED_LOCKED` ou `NOT_FOCUSED_LOCKED`, AWB `LOCKED`). Rend la liste de ce qui
 * n'est pas encore conforme (vide = conforme).
 */
object LockCheck {
    const val AF_FOCUSED_LOCKED = 4
    const val AF_NOT_FOCUSED_LOCKED = 5
    const val AWB_LOCKED = 3

    fun exposureOk(actual: Long?, wanted: Long): Boolean =
        actual != null && abs(actual - wanted) <= (wanted * 0.03).roundToLong()

    fun isoOk(actual: Int?, wanted: Int): Boolean =
        actual != null && abs(actual - wanted) <= maxOf(1L, (wanted * 0.05).roundToLong())

    fun pending(
        exposureNs: Long?,
        iso: Int?,
        afState: Int?,
        awbState: Int?,
        plan: FastPlan,
    ): List<String> {
        val out = mutableListOf<String>()
        if (!exposureOk(exposureNs, plan.exposureNs)) out += "pose $exposureNs≠${plan.exposureNs}"
        if (!isoOk(iso, plan.iso)) out += "ISO $iso≠${plan.iso}"
        if (plan.afMode != null && afState != AF_FOCUSED_LOCKED && afState != AF_NOT_FOCUSED_LOCKED) out += "AF $afState"
        if (plan.awbLock && awbState != AWB_LOCKED) out += "AWB $awbState"
        return out
    }
}

/**
 * Stabilisation après la requête de verrouillage, comme le labo (`CaptureEngine.checkLock` :
 * `m.frameNumber <= b.lockRequestFrame` ignoré) : seuls comptent les résultats dont le numéro
 * d'image dépasse le plus grand numéro reçu au moment du verrouillage (les requêtes de chauffe
 * encore en vol dans la caméra rendent leurs résultats APRÈS le verrouillage). État du fil caméra.
 */
class LockSettle(private val required: Int) {
    private var lockRequestFrame = Long.MAX_VALUE
    var count = 0
        private set

    /** Verrouillage demandé ; [lastFrameNumber] : plus grand numéro de résultat reçu jusque-là. */
    fun begin(lastFrameNumber: Long) {
        lockRequestFrame = lastFrameNumber
        count = 0
    }

    /** Compte le résultat [frameNumber] s'il suit le verrouillage ; rend faux sinon (à ignorer). */
    fun accept(frameNumber: Long): Boolean {
        if (frameNumber <= lockRequestFrame) return false
        count++
        return true
    }

    val settled: Boolean get() = count >= required

    /** « stabilisation 2/4 » tant que ce n'est pas atteint. */
    fun pendingNote(): String? = if (settled) null else "stabilisation $count/$required"
}

/**
 * Images perdues avant une image, d'après les horodatages capteur : `round(Δt / période) − 1`,
 * jamais négatif (même définition que `dropped_before` du format `vqlab-capture-1`). État propre
 * au fil des images ; aucune allocation.
 */
class FrameGap(private val periodNs: Long) {
    private var lastTs = Long.MIN_VALUE

    init {
        require(periodNs > 0) { "période > 0" }
    }

    fun next(timestampNs: Long): Int {
        val prev = lastTs
        lastTs = timestampNs
        if (prev == Long.MIN_VALUE || timestampNs <= prev) return 0
        val k = ((timestampNs - prev).toDouble() / periodNs).let { Math.round(it) } - 1
        return k.coerceIn(0, Int.MAX_VALUE.toLong()).toInt()
    }

    fun reset() {
        lastTs = Long.MIN_VALUE
    }
}
