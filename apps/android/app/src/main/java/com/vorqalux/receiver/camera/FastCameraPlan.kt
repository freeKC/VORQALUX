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

/** Étape de la mise au point pendant la capture (null hors capture : chauffe, arrêt). */
enum class FocusStage {
    /** AF continu, point non figé : les images vont au natif, on attend le signal. */
    SEARCHING,

    /**
     * Verrou en cours ([FocusMachine]) : signal vu, AF_TRIGGER_START envoyé et balance des blancs
     * verrouillée ; ou balayage conforme en cours. Aucune décision du gardien pendant cette étape.
     */
    LOCKING,

    /** Point figé et balance des blancs verrouillée. */
    LOCKED,
}

/**
 * Mise au point pilotée par le signal (testé en JVM ; défaut de la séance du 2026-12-20 : point
 * figé une fois pour toutes environ 2,5 s après l'ouverture, téléphone pas encore tourné vers
 * l'écran, sans aucune reprise en pose manuelle).
 *
 * - Tant qu'aucun signal n'arrive, l'AF reste continu : rien n'est figé.
 * - [Action.LOCK] : signal vu depuis moins de [freshMs] (états décodés ou symboles remis) et AF
 *   continu depuis au moins [convergeMs] depuis le début du balayage courant, attente doublée à
 *   chaque verrou manqué d'affilée, bornée à [maxMs]. L'état de l'AF n'est pas consulté : un état
 *   décodé prouve que le point est assez net (quatrième relecture, U2).
 * - [Action.RESCAN] : aucun signal pendant le délai courant, point figé ou en recherche.
 *   [FocusMachine] en fait un vrai balayage sans CANCEL hors d'un point figé (relecture du
 *   2026-12-20, I2) : depuis [FocusStage.LOCKED], CANCEL (« Restart AF scan ») ; en recherche
 *   sous pose manuelle, balayage conforme, quel que soit l'état de l'AF (seconde relecture, R1),
 *   sauté si l'AF a bougé seul. Délai (troisième relecture, T1) :
 *   - RECHERCHE (aucun signal vu depuis le dernier point figé, ou jamais) : période constante
 *     [afterMs], sans allongement : « on touche Recevoir, puis on vise » doit attendre au pire
 *     de l'ordre de 5 à 7 s après la visée ;
 *   - après un point figé suivi de signal (réception interrompue) : échelle d'[AeRemeter],
 *     [afterMs], puis 2×, jusqu'à [maxMs], puis à [maxMs] tant que rien n'arrive.
 *   Retour à [afterMs] au premier signal et à chaque sortie de capture.
 * - Le délai ne court ni pendant [FocusStage.LOCKING] (verrou ou balayage conforme, remise des
 *   images suspendue : il repart de zéro à la reprise ; R2) ni hors capture ; le premier relevé
 *   d'une capture sert de base (un écart de compteur n'y est pas un signal).
 *
 * Nourri à chaque instantané du natif (fil du sondage seulement, par [CameraSupervisor]).
 */
class FocusKeeper(
    private val afterMs: Long = AeRemeter.AFTER_MS,
    private val maxMs: Long = AeRemeter.MAX_MS,
    private val convergeMs: Long = CONVERGE_MS,
    private val freshMs: Long = FRESH_MS,
) {
    enum class Action { NONE, LOCK, RESCAN }

    private var signal = Long.MIN_VALUE
    private var quietSinceMs = Long.MIN_VALUE
    private var lastSignalMs = Long.MIN_VALUE
    private var delayMs = afterMs
    private var searchSeq = Int.MIN_VALUE
    private var searchSinceMs = Long.MIN_VALUE
    private var prevStage: FocusStage? = null
    /** Signal vu depuis le dernier point figé (ou depuis le début) : échelle des délais. */
    private var signalSinceLock = false

    /**
     * [running] : capture en cours (images remises au natif) ; [stage] : étape de la mise au point
     * ([FastCameraStatus.focus]) ; [searchSeq] : numéro du balayage en cours, change à chaque
     * nouveau balayage ; [misses] : verrous manqués d'affilée ; [signal] : cumul des états décodés
     * et des symboles remis par le natif.
     */
    fun update(
        nowMs: Long,
        running: Boolean,
        stage: FocusStage?,
        searchSeq: Int,
        misses: Int,
        signal: Long,
    ): Action {
        if (stage == FocusStage.LOCKED && prevStage != FocusStage.LOCKED) signalSinceLock = false
        prevStage = stage
        if (!running || stage == null) {
            quietSinceMs = Long.MIN_VALUE
            lastSignalMs = Long.MIN_VALUE
            this.searchSeq = Int.MIN_VALUE
            // Caméra relancée (rotation, nouvel essai) : la première reprise revient à 5 s.
            delayMs = afterMs
            return Action.NONE
        }
        if (searchSeq != this.searchSeq) {
            this.searchSeq = searchSeq
            searchSinceMs = nowMs
        }
        if (quietSinceMs == Long.MIN_VALUE) {
            this.signal = signal
            quietSinceMs = nowMs
        } else if (signal != this.signal) {
            this.signal = signal
            quietSinceMs = nowMs
            lastSignalMs = nowMs
            delayMs = afterMs
            signalSinceLock = true
        }
        if (stage == FocusStage.SEARCHING && lastSignalMs != Long.MIN_VALUE &&
            nowMs - lastSignalMs <= freshMs && nowMs - searchSinceMs >= convergeWaitMs(misses)
        ) {
            return Action.LOCK
        }
        if (stage == FocusStage.LOCKING) {
            // Verrou ou balayage conforme en cours : le délai repart de zéro à la reprise.
            quietSinceMs = nowMs
            return Action.NONE
        }
        if (nowMs - quietSinceMs >= delayMs) {
            quietSinceMs = nowMs
            // Recherche : période constante ; réception interrompue : échelle.
            delayMs = if (signalSinceLock) minOf(delayMs * 2, maxMs) else afterMs
            return Action.RESCAN
        }
        return Action.NONE
    }

    private fun convergeWaitMs(misses: Int): Long = minOf(convergeMs shl misses.coerceIn(0, 4), maxMs)

    fun reset() {
        signal = Long.MIN_VALUE
        quietSinceMs = Long.MIN_VALUE
        lastSignalMs = Long.MIN_VALUE
        delayMs = afterMs
        searchSeq = Int.MIN_VALUE
        searchSinceMs = Long.MIN_VALUE
        prevStage = null
        signalSinceLock = false
    }

    companion object {
        /** AF continu minimal avant de figer le point (temps de converger, 1 à 1,5 s). */
        const val CONVERGE_MS = 1_500L

        /** Signal tenu pour actuel s'il a été vu depuis moins de ce délai (sondage à 4 Hz). */
        const val FRESH_MS = 1_000L
    }
}

/**
 * Chien de garde de la caméra rapide (testé en JVM ; relecture du 2026-12-20, I4). Une
 * « exécution » est un démarrage de la caméra ([startSeq], incrémenté à chaque `start`) : le
 * compteur d'images ([images], remis à zéro à chaque démarrage) est recalé à chaque nouvelle
 * exécution et à chaque changement, même vers le bas, sans dépendre d'un sondage qui aurait vu
 * la caméra arrêtée entre deux démarrages.
 *
 * - En ouverture ou configuration ([opening]) : délai de grâce [openGraceMs] (un démarrage
 *   légitime, même après un arrêt lent, tient dedans) ; au-delà, relance.
 * - Requête répétée posée ([streaming]) : aucune image depuis [stallMs] : [Action.RESTART].
 * - Après une action, la suivante n'est possible qu'après [openGraceMs] dans la même exécution
 *   (arrêt lent : pas de seconde relance en file).
 * - Après [maxRestarts] relances sans aucune image entre-temps : [Action.GIVE_UP], une fois par
 *   exécution (la caméra passe en erreur : nouveaux essais bornés, puis message et bouton
 *   existants). Une image reçue remet le compte à zéro.
 */
class FrameWatchdog(
    private val stallMs: Long = STALL_MS,
    private val maxRestarts: Int = MAX_RESTARTS,
    private val openGraceMs: Long = OPEN_GRACE_MS,
) {
    enum class Action { NONE, RESTART, GIVE_UP }

    private var startSeq = Int.MIN_VALUE
    private var images = 0L
    private var sinceMs = Long.MIN_VALUE
    private var limitMs = stallMs
    private var streamingSeen = false
    private var restarts = 0
    private var gaveUp = false

    fun update(nowMs: Long, startSeq: Int, opening: Boolean, streaming: Boolean, images: Long): Action {
        if (startSeq != this.startSeq) {
            this.startSeq = startSeq
            this.images = images
            sinceMs = nowMs
            limitMs = openGraceMs
            streamingSeen = false
            gaveUp = false
        }
        if (!opening && !streaming) {
            // Arrêtée, en erreur : rien à surveiller ; la reprise repart de maintenant.
            sinceMs = Long.MIN_VALUE
            return Action.NONE
        }
        if (sinceMs == Long.MIN_VALUE) {
            sinceMs = nowMs
            this.images = images
        }
        if (streaming && !streamingSeen) {
            // Requête répétée posée : les images doivent arriver dans [stallMs].
            streamingSeen = true
            sinceMs = nowMs
            limitMs = stallMs
            this.images = images
        }
        if (images != this.images) {
            if (images > this.images) restarts = 0
            this.images = images
            sinceMs = nowMs
            limitMs = if (streaming) stallMs else openGraceMs
            return Action.NONE
        }
        if (nowMs - sinceMs < limitMs || gaveUp) return Action.NONE
        sinceMs = nowMs
        limitMs = openGraceMs
        if (restarts >= maxRestarts) {
            gaveUp = true
            return Action.GIVE_UP
        }
        restarts++
        return Action.RESTART
    }

    fun reset() {
        startSeq = Int.MIN_VALUE
        images = 0L
        sinceMs = Long.MIN_VALUE
        limitMs = stallMs
        streamingSeen = false
        restarts = 0
        gaveUp = false
    }

    companion object {
        /** Caméra en marche sans image depuis ce délai : relance. */
        const val STALL_MS = 2_000L

        /** Ouverture et configuration (et attente après une action) : délai de grâce. */
        const val OPEN_GRACE_MS = 10_000L

        /** Relances sans aucune image avant de passer la caméra en erreur. */
        const val MAX_RESTARTS = 3
    }
}

/**
 * Échecs de capture inattendus (testé en JVM) : [threshold] échecs `REASON_ERROR` d'affilée,
 * sans résultat complet entre eux, sont signalés une fois (la caméra passe en erreur, nouveaux
 * essais existants). Les requêtes vidées (`REASON_FLUSHED`, fermeture de session) ne comptent pas.
 * État du fil caméra.
 */
class CaptureFailures(private val threshold: Int = THRESHOLD) {
    private var count = 0

    fun onCompleted() {
        count = 0
    }

    /** Rend vrai au [threshold]-ième échec inattendu d'affilée, et seulement à celui-là. */
    fun onFailed(flushed: Boolean): Boolean {
        if (flushed) return false
        count++
        return count == threshold
    }

    companion object {
        /** Une demi-seconde d'échecs à 30 i/s. */
        const val THRESHOLD = 15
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
 * Contrôle des verrous sur les résultats de capture (tolérances du labo : pose ±3 %, ISO ±5 %,
 * AWB `LOCKED`). L'AF n'est conforme qu'en `FOCUSED_LOCKED` : `NOT_FOCUSED_LOCKED` (objectif
 * figé hors netteté) n'est plus tenu pour conforme depuis la séance du 2026-12-20 et relance un
 * balayage ([focusMissed]). En mode de secours (`manualExposure` faux), la pose et l'ISO ne sont
 * pas imposés : c'est l'état AE `LOCKED` qui est contrôlé à leur place. Deux étapes : la pose
 * ([exposurePending]) à la fin de la chauffe, le point et la balance des blancs
 * ([focusPending]) une fois le signal vu. Rend la liste de ce qui n'est pas encore conforme
 * (vide = conforme).
 */
object LockCheck {
    const val AE_CONVERGED = 2
    const val AE_LOCKED = 3
    const val AE_FLASH_REQUIRED = 4

    /** Mode de secours : l'AE a convergé (FLASH_REQUIRED : convergé, scène sombre), on peut figer. */
    fun aeReadyToLock(aeState: Int?): Boolean = aeState == AE_CONVERGED || aeState == AE_FLASH_REQUIRED

    const val AF_PASSIVE_SCAN = 1
    const val AF_PASSIVE_FOCUSED = 2
    const val AF_FOCUSED_LOCKED = 4
    const val AF_NOT_FOCUSED_LOCKED = 5
    const val AF_PASSIVE_UNFOCUSED = 6
    const val AWB_LOCKED = 3

    /** Verrou du point manqué (objectif figé hors netteté) : il faut un nouveau balayage. */
    fun focusMissed(plan: FastPlan, afState: Int?): Boolean = plan.afMode != null && afState == AF_NOT_FOCUSED_LOCKED

    /** Étape « pose » : pose et ISO (manuel) ou verrou AE (secours) ; le point reste libre. */
    fun exposurePending(exposureNs: Long?, iso: Int?, plan: FastPlan, aeState: Int? = null): List<String> {
        val out = mutableListOf<String>()
        if (plan.manualExposure) {
            if (!exposureOk(exposureNs, plan.exposureNs)) out += "pose $exposureNs≠${plan.exposureNs}"
            if (!isoOk(iso, plan.iso)) out += "ISO $iso≠${plan.iso}"
        } else if (aeState != AE_LOCKED) {
            out += "AE $aeState"
        }
        return out
    }

    /** Étape « point » : AF figé NET (FOCUSED_LOCKED seulement) et balance des blancs verrouillée. */
    fun focusPending(afState: Int?, awbState: Int?, plan: FastPlan): List<String> {
        val out = mutableListOf<String>()
        if (plan.afMode != null && afState != AF_FOCUSED_LOCKED) out += "AF $afState"
        if (plan.awbLock && awbState != AWB_LOCKED) out += "AWB $awbState"
        return out
    }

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
    ): List<String> = exposurePending(exposureNs, iso, plan, aeState) + focusPending(afState, awbState, plan)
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
