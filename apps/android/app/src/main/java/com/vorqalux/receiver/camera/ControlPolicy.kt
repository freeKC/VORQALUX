package com.vorqalux.receiver.camera

import kotlin.math.ceil

/**
 * Constantes Camera2 (valeurs de CameraMetadata, stables dans l'API publique) recopiées pour que
 * la politique reste testable sur la JVM sans android.jar.
 */
object CamConst {
    const val AE_STATE_INACTIVE = 0
    const val AE_STATE_SEARCHING = 1
    const val AE_STATE_CONVERGED = 2
    const val AE_STATE_LOCKED = 3
    const val AE_STATE_FLASH_REQUIRED = 4
    const val AE_STATE_PRECAPTURE = 5

    const val AF_STATE_INACTIVE = 0
    const val AF_STATE_PASSIVE_SCAN = 1
    const val AF_STATE_PASSIVE_FOCUSED = 2
    const val AF_STATE_ACTIVE_SCAN = 3
    const val AF_STATE_FOCUSED_LOCKED = 4
    const val AF_STATE_NOT_FOCUSED_LOCKED = 5
    const val AF_STATE_PASSIVE_UNFOCUSED = 6

    const val AWB_STATE_INACTIVE = 0
    const val AWB_STATE_SEARCHING = 1
    const val AWB_STATE_CONVERGED = 2
    const val AWB_STATE_LOCKED = 3

    fun aeName(s: Int?): String = when (s) {
        AE_STATE_INACTIVE -> "INACTIVE"
        AE_STATE_SEARCHING -> "SEARCHING"
        AE_STATE_CONVERGED -> "CONVERGED"
        AE_STATE_LOCKED -> "LOCKED"
        AE_STATE_FLASH_REQUIRED -> "FLASH_REQUIRED"
        AE_STATE_PRECAPTURE -> "PRECAPTURE"
        null -> "—"
        else -> "?$s"
    }

    fun afName(s: Int?): String = when (s) {
        AF_STATE_INACTIVE -> "INACTIVE"
        AF_STATE_PASSIVE_SCAN -> "PASSIVE_SCAN"
        AF_STATE_PASSIVE_FOCUSED -> "PASSIVE_FOCUSED"
        AF_STATE_ACTIVE_SCAN -> "ACTIVE_SCAN"
        AF_STATE_FOCUSED_LOCKED -> "FOCUSED_LOCKED"
        AF_STATE_NOT_FOCUSED_LOCKED -> "NOT_FOCUSED_LOCKED"
        AF_STATE_PASSIVE_UNFOCUSED -> "PASSIVE_UNFOCUSED"
        null -> "—"
        else -> "?$s"
    }

    fun awbName(s: Int?): String = when (s) {
        AWB_STATE_INACTIVE -> "INACTIVE"
        AWB_STATE_SEARCHING -> "SEARCHING"
        AWB_STATE_CONVERGED -> "CONVERGED"
        AWB_STATE_LOCKED -> "LOCKED"
        null -> "—"
        else -> "?$s"
    }
}

/** Action de mise au point demandée par la politique. */
enum class FocusAction { NONE, LOCK, UNLOCK }

/** Décision de la politique de verrouillage. */
data class LockDecision(val aeLock: Boolean, val awbLock: Boolean, val focus: FocusAction)

/**
 * Politique de verrouillage (DOSSIER §10.1) : démarrage en automatique ; une fois l'écran
 * émetteur accroché depuis [lockAfterMs] et l'exposition convergée, verrouillage AE/AWB (si
 * annoncés) et verrouillage de la mise au point ; si l'écran est perdu depuis [releaseAfterMs],
 * tout est relâché pour réacquérir. Pure (testable sur JVM).
 */
class LockPolicy(
    private val aeLockAvailable: Boolean,
    private val awbLockAvailable: Boolean,
    private val afLockAvailable: Boolean,
    private val lockAfterMs: Long = 1_000,
    private val releaseAfterMs: Long = 3_000,
) {
    private var lockedSinceMs: Long? = null
    private var unlockedSinceMs: Long? = null
    var aeLocked = false
        private set
    var awbLocked = false
        private set
    var focusLocked = false
        private set

    /**
     * Exposition à figer : écran accroché depuis [lockAfterMs], jusqu'à sa perte pendant
     * [releaseAfterMs]. Même règle que le verrou AE, mais indépendante de l'AE : sert à figer la
     * régulation de la pose plafonnée (AE OFF, donc sans verrou AE possible).
     */
    var exposureHold = false
        private set

    /** Remise à zéro (nouvelle session caméra). */
    fun reset() {
        lockedSinceMs = null
        unlockedSinceMs = null
        aeLocked = false
        awbLocked = false
        focusLocked = false
        exposureHold = false
    }

    /** Un toucher a verrouillé la mise au point sur une zone. */
    fun markFocusLockedByUser() {
        focusLocked = true
    }

    /**
     * @param autoExposure vrai si l'AE est en automatique (en manuel, pas de verrou AE).
     */
    fun update(
        nowMs: Long,
        screenLocked: Boolean,
        aeState: Int?,
        awbState: Int?,
        afState: Int?,
        autoExposure: Boolean,
    ): LockDecision {
        var focus = FocusAction.NONE
        if (screenLocked) {
            unlockedSinceMs = null
            val since = lockedSinceMs ?: nowMs.also { lockedSinceMs = it }
            val stable = nowMs - since >= lockAfterMs
            if (stable) {
                exposureHold = true
                if (autoExposure && aeLockAvailable && !aeLocked &&
                    (aeState == CamConst.AE_STATE_CONVERGED || aeState == CamConst.AE_STATE_LOCKED)
                ) {
                    aeLocked = true
                }
                if (awbLockAvailable && !awbLocked &&
                    (awbState == CamConst.AWB_STATE_CONVERGED || awbState == CamConst.AWB_STATE_LOCKED)
                ) {
                    awbLocked = true
                }
                if (afLockAvailable && !focusLocked &&
                    (afState == CamConst.AF_STATE_PASSIVE_FOCUSED || afState == CamConst.AF_STATE_FOCUSED_LOCKED)
                ) {
                    focusLocked = true
                    focus = FocusAction.LOCK
                }
            }
        } else {
            lockedSinceMs = null
            val since = unlockedSinceMs ?: nowMs.also { unlockedSinceMs = it }
            if (nowMs - since >= releaseAfterMs && (aeLocked || awbLocked || focusLocked || exposureHold)) {
                if (focusLocked) focus = FocusAction.UNLOCK
                aeLocked = false
                awbLocked = false
                focusLocked = false
                exposureHold = false
            }
        }
        if (!autoExposure) aeLocked = false
        return LockDecision(aeLocked, awbLocked, focus)
    }
}

/** Calculs du mode manuel. */
object ManualExposure {
    /** Candidats normatifs : 1/60, 1/120, 1/240, 1/480 s (DOSSIER §10.1). */
    val CANDIDATES_NS = listOf(16_666_667L, 8_333_333L, 4_166_667L, 2_083_333L)

    /** Candidats valides : dans la plage SENSOR_INFO_EXPOSURE_TIME_RANGE et ≤ durée d'image. */
    fun valid(minNs: Long?, maxNs: Long?, frameDurationNs: Long): List<Long> {
        if (minNs == null || maxNs == null) return emptyList()
        return CANDIDATES_NS.filter { it in minNs..maxNs && it <= frameDurationNs + 1_000 }
    }

    /**
     * ISO le plus bas conservant la luminosité mesurée par l'auto-exposition
     * (exposition × ISO constant), borné à la plage SENSOR_INFO_SENSITIVITY_RANGE.
     * Sans mesure AE : ISO minimal annoncé ×2 (point de départ, ajustable).
     */
    fun iso(autoExposureNs: Long?, autoIso: Int?, targetExposureNs: Long, isoMin: Int, isoMax: Int): Int {
        if (autoExposureNs == null || autoIso == null || autoExposureNs <= 0 || autoIso <= 0 || targetExposureNs <= 0) {
            return (isoMin * 2).coerceIn(isoMin, isoMax)
        }
        // Arrondi supérieur, en tolérant les arrondis des durées (1/30 s = 33 333 333 ns).
        val wanted = ceil(autoExposureNs.toDouble() * autoIso.toDouble() / targetExposureNs.toDouble() - 1e-3).toLong()
        return wanted.coerceIn(isoMin.toLong(), isoMax.toLong()).toInt()
    }
}
