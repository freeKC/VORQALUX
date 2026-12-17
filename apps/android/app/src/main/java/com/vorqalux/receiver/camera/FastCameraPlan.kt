package com.vorqalux.receiver.camera

import kotlin.math.abs
import kotlin.math.roundToLong

/**
 * Réglages de capture du mode rapide FF1. Défauts = réglages des séances physiques réussies
 * (séance B, application du labo `com.vorqalux.lab` : 3840 × 2160 à 30 i/s, luminance seule,
 * pose 8 ms, ISO 110, balance des blancs verrouillée, mise au point automatique puis verrouillée,
 * stabilisations, réduction de bruit et accentuation coupées ; `research/reports/FF1_seanceB.md` et
 * `research/lab/docs/CAPTURE_ANDROID.md` § 3).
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
    /** `CONTROL_AE_LOCK_AVAILABLE` : exposition automatique verrouillable (mode de secours). */
    val aeLockAvailable: Boolean = false,
    /** `CONTROL_AE_COMPENSATION_RANGE`, en pas de [aeCompensationStepEv]. */
    val aeCompensationRange: Pair<Int, Int>? = null,
    /** `CONTROL_AE_COMPENSATION_STEP`, en IL (EV) par pas. */
    val aeCompensationStepEv: Double? = null,
)

/** Plan de capture : ce qui sera demandé à Camera2, et pourquoi (notes). */
data class FastPlan(
    val size: Size2,
    val fps: Int,
    val aeRange: FpsRange,
    val frameDurationNs: Long,
    /**
     * Vrai : pose et ISO imposés après la chauffe (`CONTROL_AE_MODE_OFF`, caméra MANUAL_SENSOR).
     * Faux (mode de secours) : exposition automatique compensée de [aeCompensation], puis figée
     * par `CONTROL_AE_LOCK` ; [exposureNs] et [iso] ne sont alors pas appliqués.
     */
    val manualExposure: Boolean,
    val exposureNs: Long,
    val iso: Int,
    /** Compensation d'exposition (pas de la caméra) du mode de secours ; null : aucune. */
    val aeCompensation: Int?,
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

/** Clés d'exposition d'une requête ; null : clé non posée (défaut du gabarit). */
data class AeRequest(
    val aeOff: Boolean,
    val exposureNs: Long? = null,
    val iso: Int? = null,
    val frameDurationNs: Long? = null,
    val targetFps: FpsRange? = null,
    val compensation: Int? = null,
    val aeLock: Boolean? = null,
)

/**
 * Nouvelle mesure de l'exposition en mode de secours (testé en JVM). L'exposition est figée
 * sur ce que vise le téléphone au verrouillage, peut-être pas encore l'écran émetteur : tant
 * qu'aucun symbole n'est remis pendant le délai courant de capture verrouillée, il faut refaire
 * la mesure. Le délai double à chaque nouvelle mesure ([afterMs], puis 2×, jusqu'à [maxMs]) pour
 * ne pas couper sans fin un démarrage lent du récepteur, et revient à [afterMs] au premier
 * symbole remis. Nourri à chaque instantané ; rend vrai quand il faut la refaire.
 */
class AeRemeter(private val afterMs: Long = AFTER_MS, private val maxMs: Long = MAX_MS) {
    private var symbols = Long.MIN_VALUE
    private var quietSinceMs = Long.MIN_VALUE
    private var delayMs = afterMs

    /**
     * [running] : capture en cours, exposition verrouillée, rien d'autre n'attend l'utilisateur ;
     * [allSymbols] : cumul des symboles remis.
     */
    fun update(nowMs: Long, running: Boolean, allSymbols: Long): Boolean {
        if (!running) {
            quietSinceMs = Long.MIN_VALUE
            return false
        }
        if (symbols != Long.MIN_VALUE && allSymbols != symbols) delayMs = afterMs // signal reçu
        if (quietSinceMs == Long.MIN_VALUE || allSymbols != symbols) {
            symbols = allSymbols
            quietSinceMs = nowMs
            return false
        }
        if (nowMs - quietSinceMs < delayMs) return false
        quietSinceMs = nowMs
        delayMs = minOf(delayMs * 2, maxMs)
        return true
    }

    fun reset() {
        symbols = Long.MIN_VALUE
        quietSinceMs = Long.MIN_VALUE
        delayMs = afterMs
    }

    companion object {
        const val AFTER_MS = 5_000L
        const val MAX_MS = 20_000L
    }
}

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
    const val AE_MODE_ON = 1
    const val AF_MODE_CONTINUOUS_VIDEO = 3
    const val AF_MODE_AUTO = 1

    /**
     * Compensation visée par le mode de secours (IL) : l'écran émetteur est plus lumineux que la
     * scène, l'exposition automatique le surexpose et allonge la pose ; −2 IL raccourcit la pose
     * et évite l'écrêtage des cellules claires. À confirmer par mesure sur un récepteur réel.
     */
    const val FALLBACK_COMPENSATION_EV = -2.0

    /** Tolérance d'arrondi des HAL sur la durée minimale (comme CaptureModes). */
    private const val TOLERANCE_NS = 100_000L

    /** « -2 », « -1,7 » : une décimale au plus, virgule française. */
    fun formatEv(ev: Double): String {
        val r = Math.round(ev * 10).toDouble() / 10
        return if (r == Math.rint(r)) r.toLong().toString() else r.toString().replace('.', ',')
    }

    /**
     * Clés d'exposition d'une requête Camera2 (choix pur, testé en JVM). Manuel verrouillé :
     * AE_MODE_OFF avec pose, ISO et durée d'image. Sinon AE_MODE_ON avec la plage de cadence ;
     * en mode de secours seulement, la compensation et `CONTROL_AE_LOCK` = [lock].
     */
    fun aeRequest(p: FastPlan, lock: Boolean): AeRequest =
        if (lock && p.manualExposure) {
            AeRequest(aeOff = true, exposureNs = p.exposureNs, iso = p.iso, frameDurationNs = p.frameDurationNs)
        } else {
            AeRequest(
                aeOff = false,
                targetFps = p.aeRange,
                compensation = if (p.manualExposure) null else p.aeCompensation,
                aeLock = if (p.manualExposure) null else lock,
            )
        }

    /** Pas de compensation le plus proche de [ev] IL, borné à la plage annoncée ; null : aucun ou nul. */
    fun aeCompensationFor(ev: Double, range: Pair<Int, Int>?, stepEv: Double?): Int? {
        if (range == null || stepEv == null || stepEv <= 0.0 || range.first > range.second) return null
        val steps = Math.round(ev / stepEv).toInt().coerceIn(range.first, range.second)
        return steps.takeIf { it != 0 }
    }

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
        val manual = c.manualSensor && AE_MODE_OFF in c.aeModes
        if (!manual && !(c.aeLockAvailable && AE_MODE_ON in c.aeModes)) {
            return FastPlanResult.Refused(
                "ni pose et ISO manuels (MANUAL_SENSOR et AE_MODE_OFF) ni exposition automatique verrouillable (AE_LOCK) annoncés",
            )
        }
        val notes = mutableListOf<String>()
        val frameDuration = maxOf(FRAME_DURATION_NS, y.minFrameDurationNs)
        var exp = s.exposureNs
        var iso = s.iso
        var compensation: Int? = null
        if (manual) {
            c.exposureRangeNs?.let { (lo, hi) ->
                val e2 = exp.coerceIn(lo, hi)
                if (e2 != exp) notes += "pose ${exp} ns hors de la plage annoncée [$lo, $hi] : ${e2} ns"
                exp = e2
            }
            if (exp > frameDuration) {
                notes += "pose ${exp} ns > durée d'image : ramenée à $frameDuration ns"
                exp = frameDuration
            }
            c.isoRange?.let { (lo, hi) ->
                val i2 = iso.coerceIn(lo, hi)
                if (i2 != iso) notes += "ISO $iso hors de la plage annoncée [$lo, $hi] : $i2"
                iso = i2
            }
        } else {
            compensation = aeCompensationFor(FALLBACK_COMPENSATION_EV, c.aeCompensationRange, c.aeCompensationStepEv)
            val ev = compensation?.let { n -> c.aeCompensationStepEv?.let { formatEv(n * it) } }
            notes += "pose et ISO manuels indisponibles : exposition automatique " +
                (ev?.let { "compensée de $it IL, " } ?: "") +
                "verrouillée (AE_LOCK) une fois stable, mesure refaite tant qu'aucun signal n'est reçu"
            if (ae.lower != ae.upper) notes += "plage AE fixe de $FPS i/s non annoncée : la cadence peut baisser en faible lumière"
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
                manualExposure = manual,
                exposureNs = exp,
                iso = iso,
                aeCompensation = compensation,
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
 * ISO ±5 %, AF `FOCUSED_LOCKED` ou `NOT_FOCUSED_LOCKED`, AWB `LOCKED`). En mode de secours
 * (`manualExposure` faux), la pose et l'ISO ne sont pas imposés : c'est l'état AE `LOCKED` qui est
 * contrôlé à leur place. Rend la liste de ce qui n'est pas encore conforme (vide = conforme).
 */
object LockCheck {
    const val AE_CONVERGED = 2
    const val AE_LOCKED = 3
    const val AE_FLASH_REQUIRED = 4

    /** Mode de secours : l'AE a convergé (FLASH_REQUIRED : convergé, scène sombre), on peut figer. */
    fun aeReadyToLock(aeState: Int?): Boolean = aeState == AE_CONVERGED || aeState == AE_FLASH_REQUIRED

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
        aeState: Int? = null,
    ): List<String> {
        val out = mutableListOf<String>()
        if (plan.manualExposure) {
            if (!exposureOk(exposureNs, plan.exposureNs)) out += "pose $exposureNs≠${plan.exposureNs}"
            if (!isoOk(iso, plan.iso)) out += "ISO $iso≠${plan.iso}"
        } else if (aeState != AE_LOCKED) {
            out += "AE $aeState"
        }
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
