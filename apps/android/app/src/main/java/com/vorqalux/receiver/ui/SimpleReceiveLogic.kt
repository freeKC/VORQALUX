package com.vorqalux.receiver.ui

import com.vorqalux.receiver.core.FastManifest
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.sdk.VorqaluxException
import com.vorqalux.sdk.VqStatus

/**
 * Règles du parcours simple « Recevoir » (fonctions pures, testées en JVM : SimpleFlowTest,
 * ConsentTest).
 *
 * Consentement (décision du propriétaire du 2026-12-13, « on garde le consentement ») : tout
 * fichier annoncé est proposé (« Recevoir ce fichier ? », nom et taille, « Recevoir » ou
 * « Refuser ») ; rien du fichier n'est écrit sur le disque avant « Recevoir » (le cœur ne crée
 * la session qu'à la confirmation). Exceptions : la place manque (message de place à la place de la question), ou le
 * fichier a déjà été accepté sur ce téléphone et sa session est conservée (reprise sans question).
 */
object ReceiveConsent {
    /** Au-delà de 100 Mio, la question ajoute que la réception peut prendre longtemps. */
    const val LARGE_BYTES = 100L shl 20

    /**
     * Place qu'il faut pour recevoir un fichier de [fileSize] octets : la règle du cœur
     * (crates/rx : `receiver.rs`, confirmation refusée `InsufficientStorage` si fichier + plafond
     * des temporaires dépasse le budget disque ; `limits.rs`, `temp_cap_for` par défaut :
     * fichier + moitié du fichier + 64 Mio ; la session rapide est ouverte sans `temp_cap_bytes`,
     * avec un budget égal à la place libre). Soit 2,5 fois le fichier + 64 Mio.
     */
    fun neededBytes(fileSize: Long): Long {
        val f = fileSize.coerceAtLeast(0)
        return f + f + f / 2 + (64L shl 20)
    }

    enum class Decision {
        /** « Recevoir ce fichier ? » : rien ne commence avant « Recevoir ». */
        ASK,

        /**
         * Place libre insuffisante : le cœur refuserait la confirmation ; le message de place
         * remplace la question (libérer de la place, puis « Réessayer », qui rouvre la session
         * avec un nouveau budget), sans proposer d'accepter quand même.
         */
        ASK_SPACE,

        /**
         * Fichier déjà accepté sur ce téléphone (session conservée, `resumable`) : confirmé sans
         * question, la réception reprend où elle en était.
         */
        RESUME,

        /** Fichier refusé pendant cette ouverture de l'écran : plus proposé, rien n'est fait. */
        REFUSED,
    }

    /**
     * Décision pour un fichier annoncé de [fileSize] octets ; [freeBytes] libres sur le stockage
     * privé (négatif : inconnu, la place n'est alors pas en cause) ; [resumable] : session de ce
     * fichier conservée ; [refused] : refusé pendant cette ouverture de l'écran. Un refus passe
     * avant tout ; une reprise n'a pas besoin de place nouvelle (le cœur ne contrôle pas le budget
     * en reprise) ; sinon la place passe avant la question.
     */
    fun decide(fileSize: Long, freeBytes: Long, resumable: Boolean, refused: Boolean): Decision = when {
        refused -> Decision.REFUSED
        resumable -> Decision.RESUME
        freeBytes >= 0 && neededBytes(fileSize) > freeBytes -> Decision.ASK_SPACE
        else -> Decision.ASK
    }
}

/** Question posée avant d'accepter un fichier annoncé, dans le parcours simple. */
data class AcceptQuestion(val manifest: FastManifest, val decision: ReceiveConsent.Decision, val freeBytes: Long)

/** Ce qu'il faut faire après un instantané, selon [ConsentGate.onSnapshot]. */
sealed interface ConsentAction {
    /**
     * Question à montrer après cette action, [shown] étant celle affichée. Un contenu confirmé est reçu tout de
     * suite : aucune question ne reste, même celle d'un AUTRE fichier (ses boutons agiraient sur la réception).
     */
    fun questionAfter(shown: AcceptQuestion?): AcceptQuestion? = when (this) {
        None -> shown
        is Withdraw -> shown?.takeIf { it.manifest.manifestId != manifestId }
        is Ask -> question
        is Confirm -> null
    }

    /** Rien à changer. */
    data object None : ConsentAction

    /**
     * La question affichée, celle du fichier [manifestId], est devenue sans objet (fichier plus
     * vu depuis [ConsentGate.GRACE_MS]) : la retirer, si c'est toujours elle qui est affichée.
     */
    data class Withdraw(val manifestId: String) : ConsentAction

    /** Poser cette question (elle remplace une question devenue sans objet). */
    data class Ask(val question: AcceptQuestion) : ConsentAction

    /**
     * Confirmer sans question : fichier déjà accepté (« Recevoir » plus tôt pendant cette session,
     * confirmation à refaire parce qu'un autre fichier attendait au moment de l'appel), ou session
     * conservée de ce fichier (reprise).
     */
    data class Confirm(val manifestId: String) : ConsentAction
}

/**
 * Mémoire du consentement du parcours simple « Recevoir », pour UNE ouverture de l'écran.
 *
 * - Fichiers refusés : gardés jusqu'à la fermeture de l'écran (« Réessayer » et les réouvertures
 *   de session les gardent) ; un fichier refusé revu n'est plus proposé. La session native rapide
 *   n'a pas de refus (seulement l'accord, `VorqaluxReceiver.confirm`) : le fichier refusé reste « en attente »
 *   dans le cœur, qui n'écrit rien sur le disque et ne garde que le tampon borné d'avant
 *   confirmation (vidé par âge) ; un autre fichier annoncé le remplace.
 * - Une seule question à la fois, gardée tant que son fichier a été vu depuis moins de
 *   [GRACE_MS] : deux émetteurs dans le champ font alterner le fichier en attente d'un sondage à
 *   l'autre, la question ne clignote pas. Une question retirée (fichier plus vu : émetteur arrêté,
 *   pause en arrière-plan) est reposée si le fichier revient.
 * - Fichier accepté : retenu pour la session ; s'il attend de nouveau (la confirmation a échoué
 *   parce qu'un autre fichier attendait à cet instant), il est confirmé sans nouvelle question,
 *   au plus une fois par [RECONFIRM_MS].
 * - Fichier déjà accepté lors d'une session précédente (`resumable`) : confirmé dès qu'il attend, sans
 *   attendre la réponse à la question d'un autre. Le cœur ne reprend seul que le premier contenu vu ;
 *   l'application le fait pour les suivants, sur l'écran simple comme sur l'écran technique.
 *
 * Fil : appelé par le sondage et par l'interface, d'où les méthodes synchronisées.
 */
class ConsentGate {
    private val refused = LinkedHashSet<String>()

    /** Fichier accepté pendant cette session native (« Recevoir », ou reprise). */
    private var accepted: String? = null
    private var confirmedAtMs = Long.MIN_VALUE / 2

    /** Fichier de la question posée par ce garde, et dernier instant où il était en attente. */
    private var askedId: String? = null
    private var askedSeenMs = 0L

    /** Écran technique : contenus dont la reprise d'office a été tentée pendant cette session native. */
    private val resumeTried = HashSet<String>()

    /** Nouvelle ouverture de l'écran : refus oubliés. */
    @Synchronized
    fun newScreen() {
        refused.clear()
        newSession()
    }

    /** Nouvelle session native (ouverture, « Réessayer ») : refus GARDÉS, accord et question à refaire. */
    @Synchronized
    fun newSession() {
        accepted = null
        confirmedAtMs = Long.MIN_VALUE / 2
        askedId = null
        resumeTried.clear()
    }

    @Synchronized
    fun isRefused(manifestId: String): Boolean = manifestId in refused

    @Synchronized
    fun refusedIds(): Set<String> = refused.toSet()

    /**
     * « Recevoir » à [nowMs] : le fichier est retenu pour la session. [confirmSent] : l'appelant
     * a confirmé tout de suite (le fichier attendait) ; sinon la confirmation partira dès qu'il
     * attendra de nouveau.
     */
    @Synchronized
    fun accept(manifestId: String, nowMs: Long, confirmSent: Boolean) {
        accepted = manifestId
        confirmedAtMs = if (confirmSent) nowMs else Long.MIN_VALUE / 2
        if (askedId == manifestId) askedId = null
    }

    /** « Refuser » : le fichier n'est plus proposé pendant cette ouverture de l'écran. */
    @Synchronized
    fun refuse(manifestId: String) {
        if (manifestId !in refused && refused.size >= MAX_REFUSED) refused.remove(refused.first())
        refused.add(manifestId)
        if (accepted == manifestId) accepted = null
        if (askedId == manifestId) askedId = null
    }

    /** Question fermée sans réponse (place insuffisante : « Réessayer » ou « Annuler »). */
    @Synchronized
    fun dismiss(manifestId: String) {
        if (askedId == manifestId) askedId = null
    }

    /**
     * Instantané [snap] à [nowMs], session de l'écran simple ([simple]) ou de l'écran technique, dont l'accord
     * est donné dans sa propre boîte ([SimpleReceive.manualQuestion]) : seule la reprise d'un contenu déjà
     * accepté y est faite ici, une fois par contenu (un échec rend la boîte et l'erreur).
     */
    @Synchronized
    fun onSnapshot(snap: FastSnapshot, simple: Boolean, shown: AcceptQuestion?, nowMs: Long, freeBytes: () -> Long): ConsentAction {
        // Un autre fichier vient de finir et n'est pas encore publié : la reprise fermerait sa session.
        val finishing = snap.manifest != null && snap.backgroundError == null
        val pending = SimpleReceive.consentCandidate(snap.state, snap.pendingManifest, snap.finalFile != null)
            ?.takeUnless { it.resumable && finishing }
        if (simple) return onAnnounced(pending, shown, nowMs, freeBytes)
        return if (pending?.resumable == true && resumeTried.add(pending.manifestId)) ConsentAction.Confirm(pending.manifestId) else ConsentAction.None
    }

    /**
     * Écran simple, instantané à [nowMs] : fichier en attente d'accord [pending] (null : rien n'attend, voir
     * [SimpleReceive.consentCandidate]), question affichée [shown] ; [freeBytes] n'est lu que
     * s'il faut poser la question.
     */
    @Synchronized
    fun onAnnounced(pending: FastManifest?, shown: AcceptQuestion?, nowMs: Long, freeBytes: () -> Long): ConsentAction {
        if (shown == null) askedId = null
        val pid = pending?.manifestId
        if (pid != null && pid == askedId) askedSeenMs = nowMs
        // Fichier déjà accepté qui attend de nouveau : confirmation refaite, sans question.
        if (pid != null && pid == accepted) {
            if (nowMs - confirmedAtMs < RECONFIRM_MS) return ConsentAction.None
            confirmedAtMs = nowMs
            return ConsentAction.Confirm(pid)
        }
        // Déjà accepté avant cette session : repris tout de suite, même pendant la question d'un autre fichier ;
        // pas dans la seconde qui suit un accord, dont l'effet n'est pas encore dans l'instantané.
        if (pending != null && pending.resumable && pid !in refused) {
            if (nowMs - confirmedAtMs < RECONFIRM_MS) return ConsentAction.None
            askedId = null
            return decide(pending, nowMs, freeBytes) ?: ConsentAction.None
        }
        val current = askedId
        if (current != null) {
            if (pid == current || nowMs - askedSeenMs <= GRACE_MS) return ConsentAction.None
            // Question sans objet : remplacée par celle du fichier qui attend, sinon retirée.
            askedId = null
            return decide(pending, nowMs, freeBytes) ?: ConsentAction.Withdraw(current)
        }
        return decide(pending, nowMs, freeBytes) ?: ConsentAction.None
    }

    private fun decide(pending: FastManifest?, nowMs: Long, freeBytes: () -> Long): ConsentAction? {
        if (pending == null) return null
        val id = pending.manifestId
        val isRefused = id in refused
        val free = if (isRefused || pending.resumable) -1L else freeBytes()
        return when (val d = ReceiveConsent.decide(pending.fileSize, free, pending.resumable, isRefused)) {
            ReceiveConsent.Decision.REFUSED -> null
            ReceiveConsent.Decision.RESUME -> {
                accepted = id
                confirmedAtMs = nowMs
                ConsentAction.Confirm(id)
            }
            else -> {
                askedId = id
                askedSeenMs = nowMs
                ConsentAction.Ask(AcceptQuestion(pending, d, free))
            }
        }
    }

    companion object {
        /** Refus gardés au plus (le plus ancien est oublié au-delà). */
        const val MAX_REFUSED = 64

        /** Question gardée tant que son fichier a été vu depuis moins de ce délai (ms). */
        const val GRACE_MS = 2_500L

        /** Confirmation d'un fichier déjà accepté refaite au plus une fois par ce délai (ms). */
        const val RECONFIRM_MS = 1_000L
    }
}

/** Cycle de vie de la session rapide. */
object FastLifecycle {
    /**
     * Pause ou reprise native permises (arrière-plan, premier plan, bouton Pause) : seulement
     * pendant l'ouverture et la capture d'une session ouverte. Une session en fin
     * ([FastPhase.FINALIZING]) ou finie ([FastPhase.DONE]) a son pipeline arrêté : le natif
     * refuserait (`[INVALID_STATE] session rapide finalisée`).
     */
    fun pauseResumeAllowed(engineOpen: Boolean, phase: FastPhase): Boolean =
        engineOpen && (phase == FastPhase.OPENING || phase == FastPhase.CAPTURE)

    /**
     * Vrai si [e], levée par la lecture de l'instantané, dit que le moteur s'est arrêté sur une erreur interne :
     * le SDK ferme alors le récepteur, et l'instantané affiché ne changerait plus.
     */
    fun sessionLost(e: Throwable): Boolean =
        e is VorqaluxException && (e.code == VqStatus.E_CLOSED || e.code == VqStatus.E_INTERNAL)

    enum class CameraAction { NONE, START, STOP, RESTART }

    /**
     * Décision de `FastViewModel.reconcileCamera`, prise sur le fil `ctl` au moment où elle
     * s'exécute. [preview] : texture d'aperçu courante ; [startedWith] : celle avec laquelle la
     * caméra a été démarrée (comparées par identité). Une rotation recrée la vue d'aperçu :
     * `setPreviewTexture(null)` puis `setPreviewTexture(nouvelle)` peuvent arriver tous deux avant
     * l'exécution ; la caméra garde alors une surface abandonnée et ne rend plus d'image (séance du
     * 2026-12-20) : elle est relancée sur la nouvelle texture.
     */
    fun cameraAction(shouldRun: Boolean, running: Boolean, preview: Any?, startedWith: Any?): CameraAction = when {
        shouldRun && !running -> CameraAction.START
        !shouldRun && running -> CameraAction.STOP
        shouldRun && preview !== startedWith -> CameraAction.RESTART
        else -> CameraAction.NONE
    }
}

/** Étape montrée par l'écran simple « Recevoir ». */
enum class SimpleRxStage {
    /** Caméra pas encore autorisée (demande en cours ou à refaire). */
    CAMERA_NEEDED,

    /** Caméra refusée : réglages du téléphone. */
    CAMERA_REFUSED,

    /** Aucune caméra arrière utilisable. */
    NO_CAMERA,

    /** Ouverture de la session et de la caméra. */
    OPENING,

    /** Aucun fichier annoncé pour l'instant. */
    SEARCHING,

    /** Fichier annoncé : nom, taille, progression. */
    RECEIVING,

    /** « Recevoir ce fichier ? », ou message de place insuffisante. */
    QUESTION,

    /** Vérification finale. */
    VERIFYING,

    /** Fichier reçu et vérifié. */
    RECEIVED,

    /** Fin sans fichier vérifié. */
    NOT_VERIFIED,

    /** Caméra en erreur (autre application, déconnexion). */
    CAMERA_ERROR,

    /** Le téléphone manque de place. */
    STORAGE_LOW,

    /** Échec du démarrage ou erreur de la session. */
    FAILED,
}

object SimpleReceive {
    /** Délai sans fichier annoncé avant le conseil « Rapprochez-vous… » (ms). */
    const val SEARCH_HINT_MS = 15_000L

    /**
     * Étape à montrer. [phase] : phase de la session ; [busy] : opération en cours (ouverture,
     * fermeture) ; [startError] : échec en dehors d'une session ([FastPhase.SETUP]) ;
     * [nativeState] : état de l'instantané ; [announced] : un fichier est annoncé (manifeste
     * accepté ou en attente) ; [question] : une question attend l'utilisateur ; [cameraError] :
     * caméra en erreur ; [passed] : vérification finale réussie (null : pas de bilan) ;
     * [acceptFailed] : la confirmation du fichier accepté a échoué, ou la session est perdue.
     */
    fun stage(
        phase: FastPhase,
        permissionGranted: Boolean,
        permissionDenied: Boolean,
        hasCamera: Boolean,
        camerasKnown: Boolean,
        busy: Boolean,
        startError: Boolean,
        nativeState: String?,
        announced: Boolean,
        question: Boolean,
        cameraError: Boolean,
        passed: Boolean?,
        acceptFailed: Boolean = false,
    ): SimpleRxStage = when (phase) {
        FastPhase.SETUP -> when {
            busy -> SimpleRxStage.OPENING
            !permissionGranted -> if (permissionDenied) SimpleRxStage.CAMERA_REFUSED else SimpleRxStage.CAMERA_NEEDED
            camerasKnown && !hasCamera -> SimpleRxStage.NO_CAMERA
            startError -> SimpleRxStage.FAILED
            else -> SimpleRxStage.OPENING
        }
        FastPhase.OPENING -> SimpleRxStage.OPENING
        FastPhase.CAPTURE -> when {
            question -> SimpleRxStage.QUESTION
            nativeState == "LOW_STORAGE" -> SimpleRxStage.STORAGE_LOW
            nativeState == "ERROR" || acceptFailed -> SimpleRxStage.FAILED
            cameraError -> SimpleRxStage.CAMERA_ERROR
            announced -> SimpleRxStage.RECEIVING
            else -> SimpleRxStage.SEARCHING
        }
        FastPhase.FINALIZING -> SimpleRxStage.VERIFYING
        FastPhase.DONE -> if (passed == true) SimpleRxStage.RECEIVED else SimpleRxStage.NOT_VERIFIED
    }

    /**
     * Un fichier est annoncé à l'écran (« Réception… », nom, barre) : celui de la session
     * ([hasManifest]), ou celui qui attend s'il n'attend pas l'accord de l'utilisateur
     * ([awaitingConsent] : parcours simple, état `AWAIT_CONFIRMATION`) et n'a pas été refusé
     * ([refused]). Un fichier qui attend l'accord est montré par la question seule ; un fichier
     * refusé revu laisse l'écran en « Recherche de l'écran… ».
     */
    fun announced(hasManifest: Boolean, pendingId: String?, refused: Set<String>, awaitingConsent: Boolean): Boolean =
        hasManifest || (pendingId != null && pendingId !in refused && !awaitingConsent)

    /**
     * Fichier à soumettre au consentement : celui qui attend ([pending]) seulement dans l'état
     * natif `AWAIT_CONFIRMATION` ([state]) et tant qu'aucun fichier n'est publié
     * ([finalFilePresent]) ; null sinon (recherche, réception d'un autre fichier, pause).
     */
    fun consentCandidate(state: String?, pending: FastManifest?, finalFilePresent: Boolean): FastManifest? =
        pending?.takeIf { state == "AWAIT_CONFIRMATION" && !finalFilePresent }

    /**
     * Fichier de la boîte d'accord de l'écran technique : celui qui attend. Un contenu déjà accepté n'est pas
     * demandé, l'application le reprend elle-même ([ConsentGate.onSnapshot]) ; il l'est si sa reprise a échoué
     * ([resumeFailed]). Rien si la session est perdue ([sessionLost]) : l'accord n'aurait aucun effet.
     */
    fun manualQuestion(snap: FastSnapshot?, resumeFailed: Set<String>, sessionLost: Boolean): FastManifest? =
        snap?.pendingManifest?.takeIf {
            snap.state == "AWAIT_CONFIRMATION" && !sessionLost && (!it.resumable || it.manifestId in resumeFailed)
        }

    /**
     * Place à comparer à la règle du cœur : la plus petite de la place libre du moment
     * [freeNow] et du budget disque de la session [sessionBudget] (place libre à l'ouverture :
     * le cœur juge la confirmation sur ce budget figé, même si de la place a été libérée depuis ;
     * seul « Réessayer », qui rouvre la session, le met à jour). Négatif : inconnu.
     */
    fun spaceForConsent(freeNow: Long, sessionBudget: Long): Long = when {
        freeNow < 0 -> sessionBudget
        sessionBudget < 0 -> freeNow
        else -> minOf(freeNow, sessionBudget)
    }

    /** Pourcentage entier (0..100) des octets vérifiés ; null si inconnu. */
    fun percent(verifiedBytes: Long?, fileSize: Long?): Int? {
        if (verifiedBytes == null || fileSize == null || fileSize <= 0) return null
        val p = (verifiedBytes.toDouble() * 100.0 / fileSize).toInt()
        // 100 % seulement quand tout est vérifié (jamais d'arrondi vers le haut).
        return if (verifiedBytes >= fileSize) 100 else p.coerceIn(0, 99)
    }
}
