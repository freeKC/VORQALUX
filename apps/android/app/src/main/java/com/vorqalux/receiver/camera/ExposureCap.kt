package com.vorqalux.receiver.camera

import java.nio.ByteBuffer
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.ln
import kotlin.math.min
import kotlin.math.roundToLong

/**
 * Plafonnement de la durée de pose en réception (modes automatiques Auto, Stable, Turbo).
 *
 * Constat mesuré (research/reports/M3_physique_essai2.md) : l'auto-exposition du Galaxy S24+ reste à
 * 20,0 ms alors que les états des voies de détail durent 50 ms et que la caméra prend une image
 * toutes les 33,3 ms ; une pose aussi longue mélange deux états et ajoute du flou de bougé.
 *
 * Méthode (DOSSIER §10.1 : passer en manuel uniquement après mesure, reprendre les valeurs
 * effectives des CaptureResult) :
 * 1. MESURE : l'auto-exposition converge ; on relève pose × ISO dans le TotalCaptureResult
 *    (le « gain » d'exposition, en ns·ISO). Plafond automatique ([AUTO_CAP_NS]) : la fréquence
 *    du secteur est déduite à ce moment ([detectMains]) et fixe le plafond (1/100 s en 50 Hz,
 *    1/120 s en 60 Hz) ;
 * 2. PLAFONNÉ : AE OFF, pose = min(plafond, gain / ISO min), ISO = gain / pose (arrondi
 *    supérieur), bornés aux plages annoncées : même gain que l'AE, pose courte ;
 * 3. RÉFÉRENCE : la luminance cible est mesurée APRÈS la bascule (moyenne de la première
 *    période de [periodMs], une fois écoulés [settleMs]), à gain identique à celui de l'AE
 *    convergée. Les luminances de la phase MESURE ne servent pas : elles contiennent la rampe de
 *    convergence de l'AE (essai B du 2 décembre 2026 : 75 → 112 pendant la mesure, 112 après la
 *    bascule ; une cible prise sur la rampe valait 94 et la régulation assombrissait l'image) ;
 * 4. RÉGULATION : toutes les [periodMs], la luminance moyenne mesurée sur le plan Y est
 *    comparée à la cible ; hors de la zone morte, le gain est corrigé (pas borné à ×0,5..×2),
 *    la pose restant ≤ plafond. Figée tant que [hold] est vrai (écran émetteur accroché et
 *    stable, équivalent du verrou AE de [LockPolicy]).
 *
 * Pure (testable sur JVM) : aucun appel Camera2 ; [Camera2Source] applique les plans rendus.
 */
class ExposureCapController(
    capNs: Long,
    private val exposureRangeNs: Pair<Long, Long>,
    private val isoRange: Pair<Int, Int>,
    private val minResults: Int = 10,
    private val meterTimeoutMs: Long = 3_000,
    private val periodMs: Long = 500,
    private val deadband: Double = 0.10,
    private val settleMs: Long = 500,
) {
    /** Plafond choisi selon le secteur détecté à la bascule. */
    val automatic: Boolean = capNs == AUTO_CAP_NS

    /**
     * Plafond effectif, borné à la plage d'exposition annoncée. Plafond automatique : valeur
     * de repli jusqu'à la bascule, puis valeur déduite du secteur.
     */
    var capNs: Long = clampCap(if (automatic) FALLBACK_CAP_NS else capNs)
        private set

    /** Secteur retenu pour le plafond automatique (null : plafond fixe ou avant la bascule). */
    var mains: MainsDetection? = null
        private set

    var phase: CapPhase = CapPhase.METERING
        private set
    var plan: ExposurePlan? = null
        private set

    /** Pose × ISO relevés sur l'auto-exposition au moment de la bascule. */
    var aeExposureNs: Long? = null
        private set
    var aeIso: Int? = null
        private set
    var targetLuma: Double? = null
        private set
    var lastLuma: Double? = null
        private set

    /** Le gain voulu sort de la plage ISO (image plus sombre ou plus claire que voulu). */
    var isoLimited: Boolean = false
        private set
    var adjustments: Int = 0
        private set
    var note: String? = null
        private set

    /** Régulation figée (écran accroché et stable) : aucune correction de gain. */
    var hold: Boolean = false
        private set

    private var startMs: Long? = null
    private var switchMs: Long? = null
    private var results = 0
    private var gain = 0.0
    private var periodStartMs: Long? = null
    private var periodSum = 0.0
    private var periodCount = 0

    private fun clampCap(c: Long): Long = c.coerceIn(exposureRangeNs.first, exposureRangeNs.second)

    /**
     * Résultat de capture en auto-exposition (phase MESURE). [antibandingMode] :
     * `CONTROL_AE_ANTIBANDING_MODE` du résultat ; [sceneFlicker] : `STATISTICS_SCENE_FLICKER`
     * (null si non rapporté). Rend le plan à appliquer lors de la bascule, sinon null.
     */
    fun onAutoResult(
        nowMs: Long,
        aeState: Int?,
        exposureNs: Long?,
        iso: Int?,
        antibandingMode: Int? = null,
        sceneFlicker: Int? = null,
    ): ExposurePlan? {
        if (phase != CapPhase.METERING) return null
        val t0 = startMs ?: nowMs.also { startMs = it }
        results++
        val converged = aeState == CamConst.AE_STATE_CONVERGED || aeState == CamConst.AE_STATE_LOCKED
        val timedOut = nowMs - t0 >= meterTimeoutMs
        if (!((converged && results >= minResults) || timedOut)) return null
        if (exposureNs == null || iso == null || exposureNs <= 0 || iso <= 0) {
            if (!timedOut) return null
            phase = CapPhase.UNSUPPORTED
            note = "résultats de capture sans pose ni ISO : plafond impossible, auto-exposition conservée"
            return null
        }
        aeExposureNs = exposureNs
        aeIso = iso
        if (!converged) note = "auto-exposition non convergée après ${meterTimeoutMs / 1000} s : bascule sur sa dernière mesure"
        if (automatic) {
            val m = detectMains(exposureNs, antibandingMode, sceneFlicker)
            mains = m
            capNs = clampCap(m.capNs)
        }
        gain = exposureNs.toDouble() * iso.toDouble()
        val p = planFor(gain)
        plan = p
        phase = CapPhase.CAPPED
        switchMs = nowMs
        resetPeriod()
        return p
    }

    /**
     * Fige (true) ou libère (false) la régulation. La mesure de la référence n'est pas affectée :
     * elle ne change pas le plan.
     */
    fun setHold(h: Boolean) {
        if (h == hold) return
        hold = h
        resetPeriod()
    }

    private fun resetPeriod() {
        periodStartMs = null
        periodSum = 0.0
        periodCount = 0
    }

    /**
     * Luminance moyenne d'une ou plusieurs images (0..255). En MESURE : seulement affichée. En
     * PLAFONNÉ : ignorée pendant [settleMs] après la bascule, puis moyennée sur [periodMs] ; la
     * première moyenne devient la cible, les suivantes corrigent éventuellement le gain. Rend le
     * nouveau plan s'il change.
     */
    fun onLuma(nowMs: Long, luma: Double): ExposurePlan? {
        if (luma.isNaN()) return null
        lastLuma = luma
        if (phase != CapPhase.CAPPED) return null
        val sw = switchMs ?: return null
        // Images encore en cours de traitement au moment de la bascule : écartées.
        if (nowMs - sw < settleMs) return null
        if (hold && targetLuma != null) return null
        val start = periodStartMs ?: nowMs.also { periodStartMs = it }
        periodSum += luma
        periodCount++
        if (nowMs - start < periodMs) return null
        val avg = periodSum / periodCount
        resetPeriod()
        val target = targetLuma ?: run {
            // Référence : première période plafonnée, au même gain que l'AE convergée.
            targetLuma = avg.coerceAtLeast(MIN_TARGET_LUMA)
            return null
        }
        val ratio = when {
            avg < 1.0 -> MAX_STEP
            else -> (target / avg).coerceIn(1.0 / MAX_STEP, MAX_STEP)
        }
        if (abs(ln(ratio)) < ln(1.0 + deadband)) return null
        // Gain borné à ce qui est réalisable (pas d'emballement de l'intégrateur en butée).
        val newGain = (gain * ratio).coerceIn(minGain, maxGain)
        val p = planFor(newGain)
        gain = newGain
        if (p == plan) return null
        plan = p
        adjustments++
        return p
    }

    private val minGain: Double get() = exposureRangeNs.first.toDouble() * isoRange.first
    private val maxGain: Double get() = capNs.toDouble() * isoRange.second

    /** Pose et ISO pour un gain (ns·ISO) : pose ≤ plafond, ISO le plus bas possible. */
    fun planFor(g: Double): ExposurePlan {
        val (eMin, _) = exposureRangeNs
        val (isoMin, isoMax) = isoRange
        val e = min(capNs.toDouble(), g / isoMin).coerceAtLeast(eMin.toDouble())
        val exposure = e.toLong().coerceIn(eMin, capNs)
        val isoWanted = g / exposure
        // Arrondi supérieur, en tolérant l'arrondi des poses entières (1/120 s = 8 333 333 ns).
        val iso = ceil(isoWanted - 1e-3).toLong().coerceIn(isoMin.toLong(), isoMax.toLong()).toInt()
        isoLimited = isoWanted > isoMax * 1.0001 || isoWanted < isoMin * 0.9999
        return ExposurePlan(exposure, iso)
    }

    fun status(): CapStatus = CapStatus(
        phase = phase,
        capNs = capNs,
        plan = plan,
        aeExposureNs = aeExposureNs,
        aeIso = aeIso,
        targetLuma = targetLuma,
        lastLuma = lastLuma,
        isoLimited = isoLimited,
        adjustments = adjustments,
        note = note,
        mains = mains,
        hold = hold,
    )

    companion object {
        /**
         * Luminance cible minimale (0..255). Mesure réelle du 2 décembre 2026 (téléphone posé
         * objectif contre le bureau) : AE en butée à 30 ms × ISO 3200 pour une luminance de 2 ;
         * une cible dans le bruit faisait baisser le gain sans fin. Une AE saturée dans le noir
         * ne fournit pas de cible : on vise au moins cette valeur.
         */
        const val MIN_TARGET_LUMA = 40.0
        /** Correction de gain maximale par période (×2 ou ÷2). */
        const val MAX_STEP = 2.0
        /** Plafond automatique : 1/100 s (secteur 50 Hz) ou 1/120 s (60 Hz), voir [detectMains]. */
        const val AUTO_CAP_NS = 0L
        /** Plafond par défaut : automatique selon le secteur. */
        const val DEFAULT_CAP_NS = AUTO_CAP_NS
        /** Ancien défaut (1/120 s fixe), mémorisé par les versions précédentes : voir [storedCap]. */
        const val LEGACY_DEFAULT_CAP_NS = 8_333_333L
        const val CAP_50HZ_NS = 10_000_000L
        const val CAP_60HZ_NS = 8_333_333L
        /**
         * Secteur inconnu : 1/100 s. Seul secteur mesuré (essais en France) : 50 Hz, poses de
         * l'AE multiples de 10 ms (19,99 ms, 20,0 ms, 30,006 ms).
         */
        const val FALLBACK_CAP_NS = CAP_50HZ_NS
        /** Écart toléré entre une pose de l'AE et un multiple de la demi-période secteur. */
        const val MAINS_TOLERANCE_NS = 150_000L
        /** Plafonds proposés (null = désactivé) : automatique, 1/60, 1/100, 1/120, 1/240 s. */
        val OPTIONS_NS: List<Long?> = listOf(null, AUTO_CAP_NS, 16_666_667L, CAP_50HZ_NS, CAP_60HZ_NS, 4_166_667L)

        // Valeurs de CameraMetadata (API publique stable), recopiées pour la JVM.
        const val ANTIBANDING_50HZ = 1
        const val ANTIBANDING_60HZ = 2
        const val SCENE_FLICKER_50HZ = 1
        const val SCENE_FLICKER_60HZ = 2

        /**
         * Fréquence du secteur et plafond correspondant, par ordre de priorité :
         * 1. `STATISTICS_SCENE_FLICKER` (scintillement détecté par la caméra) ;
         * 2. `CONTROL_AE_ANTIBANDING_MODE` imposé à 50 ou 60 Hz ;
         * 3. pose de l'AE convergée multiple de 10 ms (anti-scintillement 50 Hz) ou de 8,333 ms
         *    (60 Hz), et pas des deux (multiples de 50 ms : ambigu) ;
         * 4. sinon, repli [FALLBACK_CAP_NS].
         * Une pose multiple de la demi-période secteur intègre un nombre entier de périodes de
         * scintillement : aucune ondulation résiduelle.
         */
        fun detectMains(aeExposureNs: Long?, antibandingMode: Int?, sceneFlicker: Int?): MainsDetection {
            when (sceneFlicker) {
                SCENE_FLICKER_50HZ -> return MainsDetection(50, CAP_50HZ_NS, "scintillement 50 Hz détecté par la caméra")
                SCENE_FLICKER_60HZ -> return MainsDetection(60, CAP_60HZ_NS, "scintillement 60 Hz détecté par la caméra")
            }
            when (antibandingMode) {
                ANTIBANDING_50HZ -> return MainsDetection(50, CAP_50HZ_NS, "anti-scintillement imposé à 50 Hz")
                ANTIBANDING_60HZ -> return MainsDetection(60, CAP_60HZ_NS, "anti-scintillement imposé à 60 Hz")
            }
            if (aeExposureNs != null && aeExposureNs > 0) {
                val m50 = isMultiple(aeExposureNs, 10_000_000.0)
                val m60 = isMultiple(aeExposureNs, 1e9 / 120.0)
                val ms = "%.3f".format(java.util.Locale.ROOT, aeExposureNs / 1e6).replace('.', ',')
                if (m50 && !m60) return MainsDetection(50, CAP_50HZ_NS, "pose de l'AE $ms ms, multiple de 10 ms")
                if (m60 && !m50) return MainsDetection(60, CAP_60HZ_NS, "pose de l'AE $ms ms, multiple de 8,333 ms")
            }
            return MainsDetection(null, FALLBACK_CAP_NS, "secteur non déterminé : repli sur 1/100 s")
        }

        private fun isMultiple(e: Long, halfPeriodNs: Double): Boolean {
            val k = (e / halfPeriodNs).roundToLong()
            return k >= 1 && abs(e - k * halfPeriodNs) <= MAINS_TOLERANCE_NS
        }

        /**
         * Plafond mémorisé : [raw] valeur de la préférence (null : absente ; < 0 : désactivé ;
         * 0 : automatique). [legacy] : préférence écrite par une version où le défaut était
         * 1/120 s fixe ; cette valeur, indiscernable d'un choix explicite, devient automatique.
         */
        fun storedCap(raw: Long?, legacy: Boolean): Long? = when {
            raw == null -> DEFAULT_CAP_NS
            raw < 0 -> null
            raw == AUTO_CAP_NS -> AUTO_CAP_NS
            legacy && raw == LEGACY_DEFAULT_CAP_NS -> AUTO_CAP_NS
            else -> raw
        }
    }
}

/** Secteur retenu pour le plafond automatique ([hz] null : indéterminé). */
data class MainsDetection(val hz: Int?, val capNs: Long, val reason: String)

enum class CapPhase(val label: String) {
    OFF("désactivé"),
    UNSUPPORTED("indisponible (auto-exposition conservée)"),
    METERING("mesure par l'auto-exposition"),
    CAPPED("pose plafonnée (AE OFF)"),
}

/** Pose et sensibilité imposées (AE OFF). */
data class ExposurePlan(val exposureNs: Long, val iso: Int)

/** État affichable du plafonnement. */
data class CapStatus(
    val phase: CapPhase,
    val capNs: Long? = null,
    val plan: ExposurePlan? = null,
    val aeExposureNs: Long? = null,
    val aeIso: Int? = null,
    val targetLuma: Double? = null,
    val lastLuma: Double? = null,
    val isoLimited: Boolean = false,
    val adjustments: Int = 0,
    val note: String? = null,
    /** Plafond automatique : secteur retenu et raison. */
    val mains: MainsDetection? = null,
    /** Régulation figée (écran accroché et stable). */
    val hold: Boolean = false,
    /** Résultats de capture reçus depuis la bascule, et ceux dont la pose dépasse le plafond. */
    val resultsSinceSwitch: Long = 0,
    val resultsOverCap: Long = 0,
)

/** Luminance moyenne d'un plan Y, sur une grille régulière (lecture absolue, position intacte). */
object LumaMeter {
    /** Grille d'échantillonnage : [GRID_X] × [GRID_Y] points. */
    const val GRID_X = 64
    const val GRID_Y = 36

    fun mean(buf: ByteBuffer, width: Int, height: Int, rowStride: Int, pixelStride: Int): Double {
        if (width <= 0 || height <= 0 || rowStride <= 0 || pixelStride <= 0) return Double.NaN
        val nx = min(GRID_X, width)
        val ny = min(GRID_Y, height)
        val cap = buf.capacity()
        var sum = 0L
        var n = 0
        for (j in 0 until ny) {
            val y = ((2L * j + 1) * height / (2L * ny)).toInt()
            for (i in 0 until nx) {
                val x = ((2L * i + 1) * width / (2L * nx)).toInt()
                val idx = y.toLong() * rowStride + x.toLong() * pixelStride
                if (idx < 0 || idx >= cap) continue
                sum += buf.get(idx.toInt()).toInt() and 0xff
                n++
            }
        }
        return if (n == 0) Double.NaN else sum.toDouble() / n
    }
}
