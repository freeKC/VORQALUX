package com.vorqalux.receiver.camera

import kotlin.math.abs

/** Commande de la machine du point vers la caméra, exécutée dans l'ordre sur le fil caméra. */
sealed interface FocusCmd {
    /** Reposer la requête répétée selon l'état courant ([FocusMachine.aeAuto], [FocusMachine.awbLock]). */
    data object Repeat : FocusCmd

    /** Capture unique avec `CONTROL_AF_TRIGGER_START`. */
    data object AfStart : FocusCmd

    /** Capture unique avec `CONTROL_AF_TRIGGER_CANCEL`. */
    data object AfCancel : FocusCmd

    /** Remise des images au natif : suspendue ([on] faux), ou reprise à partir de l'horodatage capteur [minTsNs]. */
    data class Deliver(val on: Boolean, val minTsNs: Long? = null) : FocusCmd

    /** Ligne du journal `VQ-FastCamera`. */
    data class Log(val warn: Boolean, val text: String) : FocusCmd
}

/**
 * Machine de la mise au point et de la balance des blancs pendant la capture (classe pure, testée
 * en JVM ; état du fil caméra). `FastCamera` lui passe les événements (exposition confirmée,
 * résultats de capture, demandes du gardien et du bouton) et exécute les [FocusCmd] rendues.
 *
 * Chemins, selon le mode AF du plan et l'exposition (journalisés) :
 * - **point continu sous pose manuelle** (AF `CONTINUOUS_VIDEO`, pose et ISO fixés) : l'AF reste
 *   continu jusqu'au signal ; [requestLock] fige alors le point (START) et la balance des blancs :
 *   d'office si l'AF est reconnu inactif ([afIdle]) ; dès `PASSIVE_FOCUSED` sinon ; et au plus
 *   [SIGNAL_LOCK_WAIT_MS] après la demande quel que soit l'état de l'AF (le signal reste la
 *   preuve que le point suffit ; quatrième et cinquième relectures, U2 et V1 : ne pas figer un AF
 *   vivant en plein balayage passif). Pour ce verrou pris au signal, `NOT_FOCUSED_LOCKED` est
 *   accepté et ne relance pas de balayage. Un point n'est JAMAIS figé sans signal ;
 * - **balayage conforme** : Camera2 déclare l'AF et l'AWB « dépendants de l'appareil » en
 *   `CONTROL_AE_MODE_OFF`. En recherche sous pose manuelle, à chaque reprise sans signal du
 *   gardien ([requestRescan]), quel que soit l'état de l'AF (même PASSIVE_FOCUSED sur la mauvaise
 *   scène) : remise des images suspendue, exposition automatique et AF continu le temps de
 *   converger ([SWEEP_CONVERGE_MS] au plus, moins si `PASSIVE_FOCUSED`), puis retour à la pose
 *   manuelle, confirmé ([LockCheck.exposurePending]) avant la reprise de la remise. L'AF reste
 *   CONTINU à la fin (aucun START : un balayage lancé sans signal ne fige jamais le point sur la
 *   mauvaise scène ; troisième relecture, T1) ; le point ne sera figé qu'au signal. Le balayage
 *   périodique est SAUTÉ si l'objectif s'est réellement déplacé de lui-même depuis le contrôle
 *   précédent : au moins [MOVE_MIN_DIOPTERS] entre le début et la fin de l'intervalle, hors états
 *   INACTIVE (une remise à zéro par CANCEL n'en est pas un) ; un `PASSIVE_SCAN` sans ce
 *   déplacement ne compte pas, une distance non rapportée non plus. Au plus [MAX_SKIPS]
 *   reprises sautées de suite, la suivante balaye quand même (quatrième relecture, U1). L'aperçu
 *   s'éclaircit puis s'assombrit pendant chaque balayage (exposition automatique, U3) : c'est
 *   attendu. Jamais de CANCEL hors d'un point figé. Un AF sans
 *   aucune activité ([IDLE_MS], `af_state` INACTIVE et distance immobile) est journalisé
 *   ([afIdle]) ; un point figé se rebalaye alors aussi par le balayage conforme ;
 * - **AF_MODE_AUTO** (pas d'AF continu) : l'objectif ne bouge que sur déclencheur ; balayage par
 *   AF_TRIGGER_START dès la fin de la chauffe, CANCEL puis START à chaque reprise et au bouton ;
 *   NOT_FOCUSED_LOCKED refait au plus [AUTO_RETRIES] essais de suite ;
 * - **focale fixe** : seule la balance des blancs est verrouillée au signal ;
 * - mode de secours (exposition automatique verrouillée) : point continu, verrou au signal ; la
 *   nouvelle mesure d'`AeRemeter` relâche tout ([suspend]).
 *
 * Hors verrou pris au signal, NOT_FOCUSED_LOCKED n'est jamais confirmé : nouveau balayage (borné
 * par l'attente du gardien ou par [AUTO_RETRIES]). Les délais sont comptés sur les résultats de capture (`nowMs` de
 * [onResult]) : sans résultat, c'est le chien de garde qui agit.
 */
class FocusMachine(private val plan: FastPlan) {
    var stage: FocusStage? = null
        private set
    var seq = 0
        private set
    var misses = 0
        private set

    /** AF reconnu inactif sous pose manuelle (journal ; un point figé se rebalaye alors par le balayage conforme). */
    var afIdle = false
        private set

    /** Exposition automatique demandée (balayage conforme), même si la pose est fixée par ailleurs. */
    var aeAuto = false
        private set

    /** Balance des blancs verrouillée (`CONTROL_AWB_LOCK`, si le plan la prévoit). */
    var awbLock = false
        private set

    private enum class Sweep { NONE, CONVERGING, RETURN }

    private var sweep = Sweep.NONE
    private var sweepStartMs = 0L
    private var deadlineMs = 0L
    private var autoRetries = 0
    /** Verrou en cours pris au signal : NOT_FOCUSED_LOCKED y est accepté (U2). */
    private var lockOnSignal = false
    /** Distance de référence du contrôle en cours de la recherche (début de l'intervalle). */
    private var checkDistance: Float? = null
    /** Reprises périodiques sautées de suite (au plus [MAX_SKIPS]). */
    private var skipsInRow = 0
    /** Verrou demandé au signal, en attente de `PASSIVE_FOCUSED` depuis cet instant (V1). */
    private var lockWaitSinceMs = Long.MIN_VALUE
    private val settle = LockSettle(SETTLE_RESULTS)
    private var lastFrameNumber = -1L
    private var lastAf: Int? = null
    private var lastDistance: Float? = null
    private var lastAwb: Int? = null
    private var idleSinceMs = Long.MIN_VALUE
    private var idleDistance: Float? = null

    private val continuous = plan.afMode == FastCameraPlanner.AF_MODE_CONTINUOUS_VIDEO
    private val auto = plan.afMode == FastCameraPlanner.AF_MODE_AUTO

    /** Le balayage conforme s'applique : AF continu sous pose manuelle (AE OFF). */
    private val conformalPossible = plan.manualExposure && continuous

    /** Nom du chemin courant, écrit dans le journal. */
    val path: String
        get() = when {
            plan.afMode == null -> "focale fixe"
            auto -> "AF_MODE_AUTO"
            !plan.manualExposure -> "point continu (exposition automatique verrouillée)"
            afIdle -> "AF inactif sous pose manuelle"
            else -> "point continu sous pose manuelle"
        }

    /** Exposition confirmée, images remises au natif : début de la recherche. */
    fun start(nowMs: Long): List<FocusCmd> {
        sweep = Sweep.NONE
        aeAuto = false
        beginSearch(nowMs)
        val out = mutableListOf<FocusCmd>(FocusCmd.Log(false, "$path : recherche (${meta()})"))
        if (auto) out += lockNow(nowMs, "balayage AF_MODE_AUTO à la fin de la chauffe", cancelFirst = false)
        return out
    }

    /** Nouvelle mesure du mode de secours ou arrêt : tout est relâché. */
    fun suspend(): List<FocusCmd> {
        stage = null
        sweep = Sweep.NONE
        aeAuto = false
        awbLock = false
        return if (plan.afMode != null) listOf(FocusCmd.AfCancel) else emptyList()
    }

    /**
     * Demande du gardien ([FocusKeeper.Action.LOCK]) : signal vu. Le point et la balance des blancs
     * sont figés d'office si l'AF est reconnu inactif, aussitôt si l'AF est net
     * (`PASSIVE_FOCUSED`) ; sinon au premier `PASSIVE_FOCUSED` ou au plus tard
     * [SIGNAL_LOCK_WAIT_MS] après la première demande, quel que soit l'état ([onSearching]).
     * Rien si l'étape a changé.
     */
    fun requestLock(nowMs: Long): List<FocusCmd> {
        if (stage != FocusStage.SEARCHING || sweep != Sweep.NONE) return emptyList()
        if (afIdle) return lockNow(nowMs, "signal vu, AF inactif : verrou d'office", cancelFirst = false, onSignal = true)
        if (plan.afMode == null || lastAf == LockCheck.AF_PASSIVE_FOCUSED) return lockNow(nowMs, "signal vu, point net", cancelFirst = false, onSignal = true)
        if (lockWaitSinceMs == Long.MIN_VALUE) {
            lockWaitSinceMs = nowMs
            return listOf(FocusCmd.Log(false, "signal vu, AF en mouvement : verrou au point net, au plus dans $SIGNAL_LOCK_WAIT_MS ms (${meta()})"))
        }
        return signalLockDue(nowMs)
    }

    /** Verrou au signal en attente : le délai d'attente de `PASSIVE_FOCUSED` est écoulé. */
    private fun signalLockDue(nowMs: Long): List<FocusCmd> =
        if (lockWaitSinceMs != Long.MIN_VALUE && nowMs - lockWaitSinceMs >= SIGNAL_LOCK_WAIT_MS) {
            lockNow(nowMs, "signal vu, AF toujours en mouvement après $SIGNAL_LOCK_WAIT_MS ms : verrou quand même", cancelFirst = false, onSignal = true)
        } else {
            emptyList()
        }

    /**
     * Reprise sans signal ([FocusKeeper.Action.RESCAN], [byUser] faux) ou bouton « Refaire le
     * point » ([byUser] vrai). Jamais de CANCEL hors d'un point figé : en recherche sous pose
     * manuelle, balayage conforme quel que soit l'état de l'AF, sauf (reprise du gardien
     * seulement, au plus [MAX_SKIPS] fois de suite) si l'objectif s'est réellement déplacé de
     * lui-même depuis le contrôle précédent ; depuis un point figé,
     * CANCEL (l'AF continu reprend), ou balayage conforme si l'AF est inactif ; CANCEL puis START
     * en AF_MODE_AUTO.
     */
    fun requestRescan(nowMs: Long, why: String, byUser: Boolean): List<FocusCmd> {
        val st = stage ?: return emptyList()
        if (st == FocusStage.LOCKING) return emptyList()
        if (byUser) misses = 0
        return when {
            plan.afMode == null -> if (st == FocusStage.LOCKED) release(nowMs, why) else emptyList()
            auto -> lockNow(nowMs, why, cancelFirst = true)
            conformalPossible && st == FocusStage.SEARCHING && !byUser && movedByItself() && skipsInRow < MAX_SKIPS -> skipSweep()
            conformalPossible && (afIdle || st == FocusStage.SEARCHING) -> conformalSweep(nowMs, why)
            st == FocusStage.LOCKED -> release(nowMs, why)
            else -> emptyList()
        }
    }

    /** Résultat de capture (fil caméra). [tsNs] : horodatage capteur du résultat. */
    fun onResult(
        nowMs: Long,
        frameNumber: Long,
        afState: Int?,
        focusDistance: Float?,
        awbState: Int?,
        exposureNs: Long?,
        iso: Int?,
        aeState: Int?,
        tsNs: Long?,
    ): List<FocusCmd> {
        if (frameNumber > lastFrameNumber) lastFrameNumber = frameNumber
        lastAf = afState
        lastDistance = focusDistance
        lastAwb = awbState
        return when (stage) {
            FocusStage.SEARCHING -> onSearching(nowMs, afState, focusDistance)
            FocusStage.LOCKING -> when (sweep) {
                Sweep.NONE -> onLocking(nowMs, frameNumber, afState, awbState)
                Sweep.CONVERGING -> onConverging(nowMs, frameNumber, afState)
                Sweep.RETURN -> onSweepReturn(nowMs, frameNumber, exposureNs, iso, aeState, tsNs)
            }
            else -> emptyList()
        }
    }

    // ------------------------------------------------------------------ étapes

    private fun beginSearch(nowMs: Long) {
        stage = FocusStage.SEARCHING
        seq++
        idleSinceMs = nowMs
        idleDistance = null
        checkDistance = null
        skipsInRow = 0
        lockWaitSinceMs = Long.MIN_VALUE
    }

    private fun onSearching(nowMs: Long, afState: Int?, distance: Float?): List<FocusCmd> {
        if (!conformalPossible) return emptyList()
        // Référence du déplacement : prise au début de l'intervalle, et suivie tant que l'AF est
        // INACTIVE (l'objectif n'y bouge que par une remise à zéro, qui ne prouve pas un AF vivant).
        if (checkDistance == null || afState == AF_INACTIVE) checkDistance = distance
        // Verrou au signal en attente (V1) : au premier point net, ou au délai.
        if (lockWaitSinceMs != Long.MIN_VALUE) {
            if (afState == LockCheck.AF_PASSIVE_FOCUSED) return lockNow(nowMs, "signal vu, point net après ${nowMs - lockWaitSinceMs} ms d'attente", cancelFirst = false, onSignal = true)
            val due = signalLockDue(nowMs)
            if (due.isNotEmpty()) return due
        }
        if (afIdle) return emptyList()
        // Distance non rapportée par la caméra : l'état seul fait foi.
        val prev = idleDistance
        val still = afState == AF_INACTIVE &&
            (distance == null || prev == null || abs(distance - prev) <= DISTANCE_EPS)
        if (!still) {
            idleSinceMs = nowMs
            idleDistance = distance
            return emptyList()
        }
        if (idleDistance == null) idleDistance = distance
        if (nowMs - idleSinceMs < IDLE_MS) return emptyList()
        afIdle = true
        // Aucun balayage ici : le gardien, qui voit le signal, le lancera s'il n'y en a pas.
        return listOf(
            FocusCmd.Log(true, "point continu sous pose manuelle : AF inactif depuis ${nowMs - idleSinceMs} ms (${meta()}) : balayage conforme à la prochaine reprise sans signal"),
        )
    }

    /**
     * Objectif réellement déplacé par l'AF depuis le début de l'intervalle : au moins
     * [MOVE_MIN_DIOPTERS] entre la référence et la dernière distance rapportée (pas image à image ;
     * un `PASSIVE_SCAN` seul ne suffit pas, une distance non rapportée non plus).
     */
    private fun movedByItself(): Boolean {
        val ref = checkDistance ?: return false
        val now = lastDistance ?: return false
        return abs(now - ref) >= MOVE_MIN_DIOPTERS
    }

    /** Reprise périodique sautée : l'objectif s'est déplacé seul depuis le contrôle précédent. */
    private fun skipSweep(): List<FocusCmd> {
        val moved = abs((lastDistance ?: 0f) - (checkDistance ?: 0f))
        skipsInRow++
        checkDistance = lastDistance
        return listOf(FocusCmd.Log(false, "balayage conforme (aucun signal) sauté : l'AF a bougé seul de $moved dioptrie ($skipsInRow/$MAX_SKIPS ; $path ; ${meta()})"))
    }

    private fun lockNow(nowMs: Long, why: String, cancelFirst: Boolean, onSignal: Boolean = false): List<FocusCmd> {
        lockOnSignal = onSignal
        lockWaitSinceMs = Long.MIN_VALUE
        awbLock = true
        settle.begin(lastFrameNumber)
        stage = FocusStage.LOCKING
        sweep = Sweep.NONE
        deadlineMs = nowMs + LOCK_TIMEOUT_MS
        val out = mutableListOf<FocusCmd>()
        if (cancelFirst && plan.afMode != null) out += FocusCmd.AfCancel
        out += FocusCmd.Repeat
        if (plan.afMode != null) out += FocusCmd.AfStart
        out += FocusCmd.Log(false, "$why : verrouillage du point et de la balance des blancs ($path ; ${meta()})")
        return out
    }

    private fun onLocking(nowMs: Long, frameNumber: Long, afState: Int?, awbState: Int?): List<FocusCmd> {
        if (!settle.accept(frameNumber)) return emptyList()
        if (lockOnSignal) return onSignalLocking(nowMs, afState, awbState)
        if (LockCheck.focusMissed(plan, afState)) return miss(nowMs, "point figé hors netteté (NOT_FOCUSED_LOCKED)")
        val pending = LockCheck.focusPending(afState, awbState, plan)
        if (pending.isEmpty() && settle.settled) return locked(confirmed = true, note = null)
        if (nowMs < deadlineMs) return emptyList()
        return if (plan.afMode == null || afState == LockCheck.AF_FOCUSED_LOCKED) {
            locked(confirmed = false, note = "verrous du point incomplets après $LOCK_TIMEOUT_MS ms : " + (pending + listOfNotNull(settle.pendingNote())).joinToString(", "))
        } else {
            miss(nowMs, "point non figé net après $LOCK_TIMEOUT_MS ms")
        }
    }

    /**
     * Verrou pris au signal (U2) : l'objectif est figé dès que l'AF rapporte un état verrouillé,
     * `FOCUSED_LOCKED` ou `NOT_FOCUSED_LOCKED` (accepté : un état décodé prouve que le point est
     * assez net), et la balance des blancs verrouillée.
     */
    private fun onSignalLocking(nowMs: Long, afState: Int?, awbState: Int?): List<FocusCmd> {
        val afLocked = plan.afMode == null || afState == LockCheck.AF_FOCUSED_LOCKED || afState == LockCheck.AF_NOT_FOCUSED_LOCKED
        val awbOk = !plan.awbLock || awbState == LockCheck.AWB_LOCKED
        val accepted = if (afState == LockCheck.AF_NOT_FOCUSED_LOCKED) "NOT_FOCUSED_LOCKED accepté (signal vu)" else null
        if (afLocked && awbOk && settle.settled) return locked(confirmed = true, note = accepted)
        if (nowMs < deadlineMs) return emptyList()
        if (afLocked) {
            val pending = listOfNotNull(if (awbOk) null else "AWB $awbState", settle.pendingNote())
            return locked(confirmed = false, note = listOfNotNull(accepted, "verrous du point incomplets après $LOCK_TIMEOUT_MS ms : " + pending.joinToString(", ")).joinToString(" ; "))
        }
        return miss(nowMs, "point non figé après $LOCK_TIMEOUT_MS ms")
    }

    private fun locked(confirmed: Boolean, note: String?): List<FocusCmd> {
        stage = FocusStage.LOCKED
        misses = 0
        autoRetries = 0
        val line = "verrous du point ${if (confirmed) "confirmés" else "NON confirmés"} ($path) : ${meta()}"
        return listOf(FocusCmd.Log(!confirmed, if (note == null) line else "$line ; $note"))
    }

    /** Verrou manqué : jamais tenu pour bon. */
    private fun miss(nowMs: Long, why: String): List<FocusCmd> {
        misses++
        val head = FocusCmd.Log(true, "verrous : $why ($path ; ${meta()}) : nouveau balayage")
        if (auto) {
            if (autoRetries < AUTO_RETRIES) {
                autoRetries++
                return listOf(head) + lockNow(nowMs, why, cancelFirst = true)
            }
            // Essais épuisés : objectif laissé là ; la reprise sans signal refera un balayage.
            stage = FocusStage.LOCKED
            return listOf(FocusCmd.Log(true, "verrous : $AUTO_RETRIES essais AF_MODE_AUTO manqués (${meta()}) : reprise au prochain silence"))
        }
        if (afIdle && conformalPossible) return listOf(head) + conformalSweep(nowMs, why)
        return listOf(head) + release(nowMs, why)
    }

    /** Point et balance des blancs relâchés, AF continu de nouveau (CANCEL depuis un état figé). */
    private fun release(nowMs: Long, why: String): List<FocusCmd> {
        awbLock = false
        sweep = Sweep.NONE
        beginSearch(nowMs)
        val out = mutableListOf<FocusCmd>(FocusCmd.Repeat)
        if (plan.afMode != null) out += FocusCmd.AfCancel
        out += FocusCmd.Log(false, "nouveau balayage de la mise au point ($why ; $path ; ${meta()})")
        return out
    }

    // ------------------------------------------------------------------ balayage conforme

    private fun conformalSweep(nowMs: Long, why: String): List<FocusCmd> {
        val wasLocked = stage == FocusStage.LOCKED
        aeAuto = true
        awbLock = false
        stage = FocusStage.LOCKING
        sweep = Sweep.CONVERGING
        sweepStartMs = nowMs
        seq++
        settle.begin(lastFrameNumber)
        val out = mutableListOf<FocusCmd>(FocusCmd.Deliver(on = false), FocusCmd.Repeat)
        // Depuis un point figé, CANCEL rend la main à l'AF continu (« Restart AF scan »).
        if (wasLocked) out += FocusCmd.AfCancel
        out += FocusCmd.Log(false, "balayage conforme ($why) : exposition automatique et AF continu au plus $SWEEP_CONVERGE_MS ms (${meta()})")
        return out
    }

    private fun onConverging(nowMs: Long, frameNumber: Long, afState: Int?): List<FocusCmd> {
        val fresh = settle.accept(frameNumber)
        val converged = fresh && afState == LockCheck.AF_PASSIVE_FOCUSED
        if (!converged && nowMs - sweepStartMs < SWEEP_CONVERGE_MS) return emptyList()
        // Retour à la pose manuelle, AF laissé continu : aucun point figé sans signal (T1).
        aeAuto = false
        sweep = Sweep.RETURN
        settle.begin(lastFrameNumber)
        deadlineMs = nowMs + LOCK_TIMEOUT_MS
        return listOf(
            FocusCmd.Repeat,
            FocusCmd.Log(false, "balayage conforme : retour à la pose manuelle après ${nowMs - sweepStartMs} ms, point laissé continu (${meta()})"),
        )
    }

    private fun onSweepReturn(nowMs: Long, frameNumber: Long, exposureNs: Long?, iso: Int?, aeState: Int?, tsNs: Long?): List<FocusCmd> {
        if (!settle.accept(frameNumber)) return emptyList()
        val ok = LockCheck.exposurePending(exposureNs, iso, plan, aeState).isEmpty() && settle.settled
        if (!ok && nowMs < deadlineMs) return emptyList()
        sweep = Sweep.NONE
        // Remise reprise D'ABORD : un refus de la requête ne doit pas la laisser coupée (T2).
        val out = mutableListOf<FocusCmd>(FocusCmd.Deliver(on = true, minTsNs = tsNs))
        if (!ok) {
            // Pose manuelle non confirmée : la requête est reposée (R6).
            out += FocusCmd.Repeat
            out += FocusCmd.Log(true, "balayage conforme : pose manuelle non confirmée après $LOCK_TIMEOUT_MS ms (pose $exposureNs, ISO $iso) : requête reposée")
        }
        beginSearch(nowMs)
        out += FocusCmd.Log(false, "balayage conforme terminé : recherche, point figé seulement au signal (${meta()})")
        return out
    }

    private fun meta(): String = "af_state=$lastAf focus_distance=$lastDistance awb_state=$lastAwb"

    companion object {
        const val AF_INACTIVE = 0

        /** AF continu sans aucune activité sous pose manuelle pendant ce délai : balayage conforme. */
        const val IDLE_MS = 2_000L

        /** Balayage conforme : exposition automatique et AF continu au plus ce délai. */
        const val SWEEP_CONVERGE_MS = 1_500L

        /** Délai de chaque confirmation (verrou, retour à la pose manuelle), comme le labo. */
        const val LOCK_TIMEOUT_MS = 3_000L

        /** Résultats conformes requis avant de confirmer (labo : 4). */
        const val SETTLE_RESULTS = 4

        /** AF_MODE_AUTO : nouveaux essais immédiats après NOT_FOCUSED_LOCKED. */
        const val AUTO_RETRIES = 2

        /** Distance de mise au point tenue pour inchangée (dioptries) : détection d'AF inactif. */
        const val DISTANCE_EPS = 1e-3f

        /** Déplacement minimal de l'objectif qui prouve un AF vivant (dioptries, U1). */
        const val MOVE_MIN_DIOPTERS = 0.05f

        /** Reprises périodiques sautées de suite au plus ; la suivante balaye quand même (U1). */
        const val MAX_SKIPS = 2

        /** Verrou au signal : attente maximale de `PASSIVE_FOCUSED` avant de figer quand même (V1). */
        const val SIGNAL_LOCK_WAIT_MS = 1_000L
    }
}
