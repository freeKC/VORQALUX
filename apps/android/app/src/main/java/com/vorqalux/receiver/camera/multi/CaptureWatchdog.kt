package com.vorqalux.receiver.camera.multi

import java.util.concurrent.atomic.AtomicLongArray

/*
 * Chien de garde de l'acquisition multicapteur, logique PURE pilotée par une horloge injectée
 * (millisecondes monotones passées à chaque appel ; tests JVM sans attente réelle).
 *
 * Constat qui le motive (prototype du 2026-12-08) : les trois flux arrière se sont figés ensemble
 * au bout d'environ 66 s, et ERROR_CAMERA_DEVICE n'est arrivé qu'environ 40 s plus tard ; côté
 * application, aucun signal entre-temps. On surveille donc l'heure de la DERNIÈRE IMAGE REÇUE de
 * chaque source, sans attendre onError.
 */

/** Réglages du chien de garde. */
data class WatchdogConfig(
    /** Silence d'une source au-delà duquel elle est déclarée bloquée (diagnostic initial : 3 s). */
    val stallMs: Long = 3_000,
    /** Délai accordé à la première image après la configuration de la session. */
    val firstFrameGraceMs: Long = 4_000,
    /** Délai maximal entre l'ouverture et la configuration de la session. */
    val startTimeoutMs: Long = 10_000,
    /** Temporisation progressive avant chaque réouverture (la dernière valeur se répète). */
    val backoffMs: List<Long> = listOf(500, 1_000, 2_000, 4_000, 8_000),
    /** Redémarrages consécutifs tolérés avec le même nombre de capteurs avant un repli. */
    val maxRestartsPerLevel: Int = 3,
    /**
     * Redémarrages au plus dans une fenêtre glissante de [restartWindowMs] ; au-delà : abandon.
     * Une fenêtre (et non un total) laisse vivre un essai d'endurance dont les blocages
     * sporadiques sont tous récupérés ; le total reste compté et rapporté.
     */
    val maxRestartsPerWindow: Int = 10,
    val restartWindowMs: Long = 600_000,
    /**
     * Temporisation minimale après un blocage de TOUTES les sources (HAL figé : le prototype a vu
     * l'erreur arriver 40 s après le gel ; rouvrir trop vite risque de trouver l'ancienne caméra
     * encore tenue).
     */
    val halStallMinBackoffMs: Long = 2_000,
    /**
     * Refus de mise en place (permission absente, combinaison de flux refusée par la caméra) :
     * faux (défaut, essais de mesure) = abandon immédiat et motivé, AUCUN repli silencieux ;
     * vrai (option pour la réception) = traités comme un blocage (redémarrages puis repli).
     */
    val fallbackOnSetupRefusal: Boolean = false,
    /** Durée de fonctionnement sans incident qui remet à zéro le compte des redémarrages consécutifs. */
    val stableMs: Long = 30_000,
    /** Nombre de capteurs en deçà duquel on ne se replie plus. */
    val minSources: Int = 1,
) {
    init {
        require(stallMs > 0 && firstFrameGraceMs > 0 && startTimeoutMs > 0) { "délais > 0" }
        require(backoffMs.isNotEmpty() && backoffMs.all { it >= 0 }) { "temporisation non vide, ≥ 0" }
        require(maxRestartsPerLevel >= 1 && maxRestartsPerWindow >= 1 && minSources >= 1 && restartWindowMs > 0) { "bornes ≥ 1" }
    }
}

/** Phase globale de l'acquisition vue par le chien de garde. */
enum class WatchPhase { IDLE, STARTING, RUNNING, PAUSED, RESTART_PENDING, FAILED }

/** État d'une source. */
enum class SourceState {
    /** En attente de sa première image. */
    WAITING,
    OK,

    /** Images reçues mais toutes abandonnées par le puits (consommateur lent) : pas de redémarrage. */
    SLOW_SINK,

    /** Plus aucune image reçue depuis le seuil. */
    STALLED,

    /** Pause volontaire de l'application. */
    PAUSED,

    /** Hors de l'acquisition (abandonnée par repli, ou acquisition arrêtée). */
    INACTIVE,
}

/** Nature d'un incident. */
enum class FaultKind {
    /** Plus aucune image d'aucune source : blocage du HAL (cas du prototype). */
    HAL_STALL_ALL,

    /** Une partie des sources muette, les autres vivantes. */
    SOURCE_STALL,
    DEVICE_ERROR,
    DISCONNECTED,
    OPEN_FAILED,

    /** Échec de configuration ou de requête d'une combinaison déjà tenue auparavant (transitoire). */
    CONFIGURE_FAILED,

    /** Ouverture ou configuration trop longue. */
    START_TIMEOUT,

    /** Permission CAMERA absente : refus déterministe, jamais récupérable par redémarrage. */
    PERMISSION_DENIED,

    /** Combinaison de flux refusée par la caméra (jamais configurée avec ces sources) : déterministe. */
    COMBINATION_REFUSED,
    ;

    /** Refus de mise en place : déterministe, pas un blocage en cours de route. */
    val setupRefusal: Boolean get() = this == PERMISSION_DENIED || this == COMBINATION_REFUSED
}

sealed interface WatchDecision {
    data object None : WatchDecision

    /**
     * Fermer la session de la génération précédente, attendre [delayMs], puis rouvrir [sources]
     * sous [generation]. [dropped] : source abandonnée par repli (null sinon).
     */
    data class Restart(
        val generation: Int,
        val delayMs: Long,
        val kind: FaultKind,
        val sources: List<Int>,
        val dropped: Int?,
        val stalled: List<Int>,
        val attempt: Int,
        val total: Int,
        val reason: String,
        /** Silence des sources muettes au moment de la décision (détection comprise) ; null hors blocage. */
        val silentMs: Long? = null,
    ) : WatchDecision

    /** Redémarrages épuisés : acquisition arrêtée (la progression du puits est conservée). */
    data class GiveUp(val generation: Int, val kind: FaultKind, val reason: String) : WatchDecision
}

/** État d'une source pour les statistiques. */
data class SourceStatus(val source: Int, val state: SourceState, val silentMs: Long?, val received: Long, val delivered: Long, val refused: Long)

/**
 * Chien de garde. Thread-safety : [onFrame] est appelé par les fils des images (compteurs
 * atomiques, numéro de génération volatil) ; toutes les autres méthodes qui MODIFIENT l'état par
 * UN SEUL fil de contrôle (le fil caméra), ce qui exclut les redémarrages concurrents ; les
 * lectures ([statuses], compteurs) sont permises depuis le fil des statistiques.
 *
 * Numéro de génération : chaque (ré)ouverture a le sien ; tout rappel (image, configuration,
 * erreur) d'une génération antérieure est neutralisé.
 */
class CaptureWatchdog(val config: WatchdogConfig = WatchdogConfig(), private val maxSources: Int = MAX_SOURCES) {
    @Volatile var generation: Int = 0
        private set
    @Volatile var phase: WatchPhase = WatchPhase.IDLE
        private set

    /** Sources surveillées (indices stables). */
    @Volatile var active: List<Int> = emptyList()
        private set
    private var fallbackOrder: List<Int> = emptyList()

    private val lastRx = AtomicLongArray(maxSources)
    private val lastTx = AtomicLongArray(maxSources)
    private val firstRx = AtomicLongArray(maxSources)
    private val rx = AtomicLongArray(maxSources)
    private val tx = AtomicLongArray(maxSources)
    private val refusedCount = AtomicLongArray(maxSources)
    private val blame = IntArray(maxSources)

    private var startedAtMs = 0L
    private var baselineMs = 0L
    private var baselineGraceMs = 0L
    private var runningSinceMs = 0L
    private var pendingFault: FaultKind? = null
    private var pendingDetail: String? = null

    /** Redémarrages consécutifs au nombre de capteurs courant. */
    @Volatile var restartsAtLevel = 0
        private set

    /** Redémarrages depuis le début de l'acquisition (compté, non borné : voir [WatchdogConfig.restartWindowMs]). */
    @Volatile var restartsTotal = 0
        private set
    private val restartTimes = ArrayDeque<Long>()

    /** Replis effectués. */
    @Volatile var fallbacks = 0
        private set

    init {
        for (i in 0 until maxSources) {
            lastRx.set(i, NONE)
            lastTx.set(i, NONE)
            firstRx.set(i, NONE)
        }
    }

    /** Première ouverture : rend la génération à utiliser. */
    fun begin(sources: List<Int>, fallbackOrder: List<Int>, nowMs: Long): Int {
        require(sources.isNotEmpty()) { "au moins une source" }
        require(sources.all { it in 0 until maxSources }) { "indice de source hors de 0..${maxSources - 1}" }
        active = sources.toList()
        this.fallbackOrder = fallbackOrder.filter { it in sources } + sources.filter { it !in fallbackOrder }
        restartsAtLevel = 0
        restartsTotal = 0
        restartTimes.clear()
        fallbacks = 0
        blame.fill(0)
        generation++
        enterStarting(nowMs)
        return generation
    }

    /**
     * Réouverture après une décision [WatchDecision.Restart] : seule la génération de cette
     * décision est acceptée, une seule fois (protection contre les redémarrages concurrents).
     */
    fun reopen(gen: Int, nowMs: Long): Boolean {
        if (gen != generation || phase != WatchPhase.RESTART_PENDING) return false
        enterStarting(nowMs)
        return true
    }

    private fun enterStarting(nowMs: Long) {
        phase = WatchPhase.STARTING
        startedAtMs = nowMs
        pendingFault = null
        pendingDetail = null
        for (s in 0 until maxSources) {
            lastRx.set(s, NONE)
            lastTx.set(s, NONE)
            firstRx.set(s, NONE)
        }
    }

    /** Session configurée et requête répétée lancée. */
    fun onConfigured(gen: Int, nowMs: Long): Boolean {
        if (gen != generation || phase != WatchPhase.STARTING) return false
        phase = WatchPhase.RUNNING
        runningSinceMs = nowMs
        baselineMs = nowMs
        baselineGraceMs = config.firstFrameGraceMs
        return true
    }

    /**
     * Image de la source [source] (fil des images). [delivered] : acceptée par le puits. Rend
     * faux pour un rappel obsolète (génération périmée), qui ne rafraîchit rien.
     */
    fun onFrame(gen: Int, source: Int, nowMs: Long, delivered: Boolean): Boolean {
        if (gen != generation || source !in 0 until maxSources) return false
        lastRx.set(source, nowMs)
        firstRx.compareAndSet(source, NONE, nowMs)
        rx.incrementAndGet(source)
        if (delivered) {
            lastTx.set(source, nowMs)
            tx.incrementAndGet(source)
        } else {
            refusedCount.incrementAndGet(source)
        }
        return true
    }

    /** Erreur signalée par Camera2 (ouverture, configuration, appareil). Rend faux si obsolète. */
    fun onFailure(gen: Int, kind: FaultKind, detail: String?): Boolean {
        if (gen != generation) return false
        if (phase != WatchPhase.STARTING && phase != WatchPhase.RUNNING && phase != WatchPhase.PAUSED) return false
        if (pendingFault == null) {
            pendingFault = kind
            pendingDetail = detail
        }
        return true
    }

    /** Début de la pause en cours (null hors pause). */
    @Volatile var pausedAtMs: Long? = null
        private set

    /** Pause volontaire (aucune détection pendant la pause). */
    fun pause(nowMs: Long): Boolean {
        if (phase != WatchPhase.RUNNING) return false
        phase = WatchPhase.PAUSED
        pausedAtMs = nowMs
        return true
    }

    /** Fin de pause : le silence est compté à partir de maintenant (délai de première image). */
    fun resume(nowMs: Long): Boolean {
        if (phase != WatchPhase.PAUSED) return false
        phase = WatchPhase.RUNNING
        pausedAtMs = null
        baselineMs = nowMs
        baselineGraceMs = config.firstFrameGraceMs
        runningSinceMs = nowMs
        return true
    }

    /** Arrêt volontaire : neutralise tous les rappels en vol. */
    fun stop() {
        generation++
        phase = WatchPhase.IDLE
    }

    /** Instant de la première image de [source] dans la génération courante (null : pas encore). */
    fun firstFrameMs(source: Int): Long? = firstRx.get(source).takeIf { it != NONE }

    /** Toutes les sources actives ont rendu une image dans la génération courante. */
    fun allActiveStarted(): Boolean = active.isNotEmpty() && active.all { firstRx.get(it) != NONE }

    private fun silentFor(s: Int, nowMs: Long): Pair<Long, Long> {
        val last = lastRx.get(s)
        return if (last == NONE || last < baselineMs) (nowMs - baselineMs) to baselineGraceMs else (nowMs - last) to config.stallMs
    }

    fun stateOf(s: Int, nowMs: Long): SourceState {
        if (s !in active || phase == WatchPhase.IDLE || phase == WatchPhase.FAILED) return SourceState.INACTIVE
        if (phase == WatchPhase.PAUSED) return SourceState.PAUSED
        if (phase != WatchPhase.RUNNING) return SourceState.WAITING
        val (silent, limit) = silentFor(s, nowMs)
        val last = lastRx.get(s)
        if (silent > limit) return SourceState.STALLED
        if (last == NONE || last < baselineMs) return SourceState.WAITING
        val lastOk = lastTx.get(s).let { if (it == NONE || it < baselineMs) baselineMs else it }
        return if (nowMs - lastOk > config.stallMs) SourceState.SLOW_SINK else SourceState.OK
    }

    fun statuses(nowMs: Long, sources: List<Int> = active): List<SourceStatus> = sources.map { s ->
        val last = lastRx.get(s)
        SourceStatus(
            source = s,
            state = stateOf(s, nowMs),
            silentMs = if (last == NONE) null else nowMs - last,
            received = rx.get(s),
            delivered = tx.get(s),
            refused = refusedCount.get(s),
        )
    }

    /** Évaluation périodique (fil de contrôle). */
    fun tick(nowMs: Long): WatchDecision {
        when (phase) {
            WatchPhase.IDLE, WatchPhase.FAILED, WatchPhase.RESTART_PENDING, WatchPhase.PAUSED -> return WatchDecision.None
            WatchPhase.STARTING -> {
                pendingFault?.let { return decide(it, emptyList(), pendingDetail, nowMs, null) }
                if (nowMs - startedAtMs > config.startTimeoutMs) {
                    return decide(FaultKind.START_TIMEOUT, emptyList(), "session non configurée après ${nowMs - startedAtMs} ms", nowMs, null)
                }
                return WatchDecision.None
            }
            WatchPhase.RUNNING -> {
                pendingFault?.let { return decide(it, emptyList(), pendingDetail, nowMs, null) }
                val stalled = active.filter { stateOf(it, nowMs) == SourceState.STALLED }
                if (stalled.isNotEmpty()) {
                    val kind = if (stalled.size == active.size) FaultKind.HAL_STALL_ALL else FaultKind.SOURCE_STALL
                    val detail = stalled.joinToString(", ") { s -> "source $s muette depuis ${silentFor(s, nowMs).first} ms" }
                    return decide(kind, stalled, detail, nowMs, stalled.maxOf { silentFor(it, nowMs).first })
                }
                if (restartsAtLevel > 0 && nowMs - runningSinceMs >= config.stableMs) restartsAtLevel = 0
                return WatchDecision.None
            }
        }
    }

    private fun decide(kind: FaultKind, stalled: List<Int>, detail: String?, nowMs: Long, silentMs: Long?): WatchDecision {
        pendingFault = null
        pendingDetail = null
        if (kind.setupRefusal && !config.fallbackOnSetupRefusal) {
            return giveUp(kind, "${kind.name} : ${detail ?: "refus de mise en place"} (déterministe : ni redémarrage ni repli)")
        }
        if (kind == FaultKind.SOURCE_STALL) stalled.forEach { blame[it]++ }
        restartsTotal++
        restartTimes.addLast(nowMs)
        while (restartTimes.isNotEmpty() && restartTimes.first() <= nowMs - config.restartWindowMs) restartTimes.removeFirst()
        if (restartTimes.size > config.maxRestartsPerWindow) {
            return giveUp(kind, "${restartTimes.size} redémarrages en ${config.restartWindowMs / 1000} s : au-delà de ${config.maxRestartsPerWindow} (${detail ?: kind.name})")
        }
        restartsAtLevel++
        var dropped: Int? = null
        if (restartsAtLevel > config.maxRestartsPerLevel) {
            if (active.size <= config.minSources) {
                return giveUp(kind, "${config.maxRestartsPerLevel} redémarrages à ${active.size} capteur(s), plus de repli possible (${detail ?: kind.name})")
            }
            dropped = pickVictim(stalled)
            active = active - dropped
            fallbackOrder = fallbackOrder - dropped
            fallbacks++
            restartsAtLevel = 1
        }
        val base = config.backoffMs[minOf(restartsAtLevel - 1, config.backoffMs.size - 1)]
        val delay = if (kind == FaultKind.HAL_STALL_ALL) maxOf(base, config.halStallMinBackoffMs) else base
        generation++
        phase = WatchPhase.RESTART_PENDING
        return WatchDecision.Restart(
            generation = generation,
            delayMs = delay,
            kind = kind,
            sources = active.toList(),
            dropped = dropped,
            stalled = stalled,
            attempt = restartsAtLevel,
            total = restartsTotal,
            reason = detail ?: kind.name,
            silentMs = silentMs,
        )
    }

    /**
     * Source abandonnée : parmi les sources bloquées (toutes les actives si l'incident ne désigne
     * aucune source), la plus souvent muette seule ; à égalité, la première de l'ordre de repli.
     */
    private fun pickVictim(stalled: List<Int>): Int {
        val pool = stalled.filter { it in active }.ifEmpty { active }
        fun rank(s: Int): Int = fallbackOrder.indexOf(s).let { if (it < 0) Int.MAX_VALUE else it }
        return pool.maxWithOrNull(compareBy<Int>({ blame[it] }, { -rank(it) })) ?: active.last()
    }

    private fun giveUp(kind: FaultKind, reason: String): WatchDecision {
        generation++
        phase = WatchPhase.FAILED
        return WatchDecision.GiveUp(generation, kind, reason)
    }

    companion object {
        const val MAX_SOURCES = 8
        private const val NONE = Long.MIN_VALUE
    }
}

// ------------------------------------------------------------------------------------------------
// Supervision : applique les décisions du chien de garde à une source redémarrable.
// ------------------------------------------------------------------------------------------------

/** Source redémarrable (Camera2 en production, factice en test). Toutes les méthodes : fil de contrôle. */
interface RestartableSource {
    /** Ouvre la capture de [sources] sous [generation] ; rappelle [CaptureSupervisor.onConfigured] ou [CaptureSupervisor.onFailure]. */
    fun open(generation: Int, sources: List<Int>)

    /** Ferme tout ce qui appartient aux générations antérieures à [generation] (sans bloquer le fil de contrôle). */
    fun close(generation: Int, reason: String)

    /** Pause volontaire : arrêt de la requête répétée, session gardée. */
    fun pauseCapture()

    fun resumeCapture()

    /** Fermetures de générations antérieures encore en cours (CameraDevice.close() peut bloquer si le HAL est figé). */
    fun pendingCloses(): Int = 0
}

/** Ordonnanceur du fil de contrôle (Handler en production, file manuelle en test). */
fun interface ControlScheduler {
    fun post(delayMs: Long, task: Runnable)
}

/** Événements de supervision (statistiques, trace). */
sealed interface SupervisorEvent {
    val atMs: Long

    data class Opening(override val atMs: Long, val generation: Int, val sources: List<Int>, val waitedCloseMs: Long = 0) : SupervisorEvent

    /** Réouverture faite alors que la fermeture précédente n'était pas finie après [waitedMs]. */
    data class CloseStillBlocked(override val atMs: Long, val generation: Int, val waitedMs: Long, val pending: Int) : SupervisorEvent

    /** Le fil de contrôle a répondu avec [lateMs] de retard (appel Camera2 synchrone bloqué ?). */
    data class ControlThreadLate(override val atMs: Long, val lateMs: Long) : SupervisorEvent
    data class Configured(override val atMs: Long, val generation: Int, val configMs: Long) : SupervisorEvent
    data class AllStarted(override val atMs: Long, val generation: Int, val sinceOpenMs: Long, val recoveryMs: Long?) : SupervisorEvent
    data class Restarting(override val atMs: Long, val decision: WatchDecision.Restart) : SupervisorEvent
    data class Stale(override val atMs: Long, val generation: Int, val what: String) : SupervisorEvent
    data class GaveUp(override val atMs: Long, val decision: WatchDecision.GiveUp) : SupervisorEvent
    data class Paused(override val atMs: Long, val paused: Boolean) : SupervisorEvent
    data class Stopped(override val atMs: Long) : SupervisorEvent
}

/**
 * Supervision PURE (tests JVM) : démarre la source, interroge le chien de garde tous les
 * [tickMs], ferme puis rouvre (après temporisation) sur décision, se replie, abandonne. Toutes les
 * méthodes s'exécutent sur le fil de contrôle unique de [scheduler]. Le puits d'images n'est
 * jamais connu d'ici : il appartient à l'appelant et survit donc à tous les redémarrages.
 */
class CaptureSupervisor(
    val watchdog: CaptureWatchdog,
    private val source: RestartableSource,
    private val scheduler: ControlScheduler,
    private val clock: () -> Long,
    private val tickMs: Long = 250,
    /** Attente maximale de la fin de la fermeture précédente avant de rouvrir quand même. */
    private val closeWaitMs: Long = 5_000,
    private val listener: (SupervisorEvent) -> Unit = {},
) {
    private var running = false
    private var openedAtMs = 0L
    private var faultAtMs: Long? = null
    private var startedReported = false

    val generation: Int get() = watchdog.generation

    fun start(sources: List<Int>, fallbackOrder: List<Int>) {
        if (running) return
        running = true
        val now = clock()
        val gen = watchdog.begin(sources, fallbackOrder, now)
        openGen(gen, watchdog.active, now)
        scheduler.post(tickMs) { tick() }
    }

    private fun openGen(gen: Int, sources: List<Int>, now: Long, waitedCloseMs: Long = 0) {
        openedAtMs = now
        startedReported = false
        listener(SupervisorEvent.Opening(now, gen, sources, waitedCloseMs))
        source.open(gen, sources)
    }

    /**
     * Réouverture de [d] : seulement quand la fermeture précédente est finie, ou après
     * [closeWaitMs] (tracé) ; vérifié toutes les 100 ms sur le fil de contrôle.
     */
    private fun reopenWhenClosed(d: WatchDecision.Restart, firstTryMs: Long) {
        if (!running) return
        val t = clock()
        val pending = source.pendingCloses()
        val waited = t - firstTryMs
        if (pending > 0 && waited < closeWaitMs) {
            scheduler.post(CLOSE_POLL_MS) { reopenWhenClosed(d, firstTryMs) }
            return
        }
        if (pending > 0) listener(SupervisorEvent.CloseStillBlocked(t, d.generation, waited, pending))
        if (watchdog.reopen(d.generation, t)) openGen(d.generation, d.sources, t, waited)
        else listener(SupervisorEvent.Stale(t, d.generation, "réouverture"))
    }

    /** Rappel de la source : session configurée. */
    fun onConfigured(gen: Int) {
        val now = clock()
        if (!watchdog.onConfigured(gen, now)) {
            listener(SupervisorEvent.Stale(now, gen, "configuration"))
            return
        }
        listener(SupervisorEvent.Configured(now, gen, now - openedAtMs))
    }

    /** Rappel de la source : échec ou erreur de la génération [gen]. */
    fun onFailure(gen: Int, kind: FaultKind, detail: String?) {
        val now = clock()
        if (!watchdog.onFailure(gen, kind, detail)) listener(SupervisorEvent.Stale(now, gen, "échec ${kind.name}"))
    }

    fun pause() {
        val now = clock()
        if (watchdog.pause(now)) {
            source.pauseCapture()
            listener(SupervisorEvent.Paused(now, true))
        }
    }

    fun resume() {
        val now = clock()
        if (watchdog.phase == WatchPhase.PAUSED) {
            source.resumeCapture()
            watchdog.resume(now)
            listener(SupervisorEvent.Paused(now, false))
        }
    }

    fun stop() {
        if (!running) return
        running = false
        watchdog.stop()
        source.close(watchdog.generation, "arrêt demandé")
        listener(SupervisorEvent.Stopped(clock()))
    }

    private fun tick() {
        if (!running) return
        val now = clock()
        if (!startedReported && watchdog.phase == WatchPhase.RUNNING && watchdog.allActiveStarted()) {
            startedReported = true
            val first = watchdog.active.maxOf { watchdog.firstFrameMs(it) ?: now }
            listener(SupervisorEvent.AllStarted(now, watchdog.generation, first - openedAtMs, faultAtMs?.let { first - it }))
            faultAtMs = null
        }
        when (val d = watchdog.tick(now)) {
            WatchDecision.None -> Unit
            is WatchDecision.Restart -> {
                if (faultAtMs == null) faultAtMs = now
                listener(SupervisorEvent.Restarting(now, d))
                source.close(d.generation, d.reason)
                scheduler.post(d.delayMs) { reopenWhenClosed(d, clock()) }
            }
            is WatchDecision.GiveUp -> {
                listener(SupervisorEvent.GaveUp(now, d))
                source.close(d.generation, d.reason)
                running = false
                return
            }
        }
        scheduler.post(tickMs) { tick() }
    }

    companion object {
        const val CLOSE_POLL_MS = 100L
    }
}
