package com.vorqalux.receiver.tx

/**
 * États de l'écran « Envoyer » et règles d'arrêt (fonctions pures, testées en JVM).
 *
 * Suite normale : [SendPhase.IDLE] (choix du fichier) → [SendPhase.COPYING] (copie dans le
 * stockage privé) → [SendPhase.PREPARING] (SHA-256, Merkle) → [SendPhase.READY] →
 * [SendPhase.WARNING] (avertissement de scintillement à valider) → [SendPhase.CALIBRATING]
 * (écran d'émission sombre, mesure de la cadence) → [SendPhase.STARTING] (zone figée, trame de
 * la règle, géométries) → [SendPhase.EMITTING] → [SendPhase.STOPPING] → [SendPhase.DONE].
 *
 * Écran d'émission ([emissionScreen]) : par défaut SOUS L'HABILLAGE (barre d'application avec le
 * bouton « Arrêter », barre de navigation du système visible, barre d'état masquée) ; en mode
 * avancé, plein écran sans habillage (barres masquées, pas de barre d'application).
 *
 * ARRÊT IMMÉDIAT : sur l'écran d'émission, toute cause d'arrêt ([StopCause] : appui sur la trame,
 * bouton « Arrêter » de la barre, retour, arrière-plan, perte du focus (pendant l'émission
 * seulement), extinction, surface détruite, changement de taille ou d'orientation de la fenêtre,
 * fin, erreur) mène à [SendPhase.STOPPING] : l'écran est couvert d'une image fixe sombre AU MÊME
 * INSTANT, l'arrêt natif est demandé sans attente, puis les fils natifs sont arrêtés et la poignée
 * libérée hors du fil principal. Un second arrêt est sans effet.
 */
enum class SendPhase { IDLE, COPYING, PREPARING, READY, WARNING, CALIBRATING, STARTING, EMITTING, STOPPING, DONE, FAILED }

/** Cause d'un arrêt (recopiée dans le bilan, champ `stopped_by`). */
enum class StopCause(val label: String) {
    TAP("appui sur l'écran"),
    STOP_BUTTON("bouton Arrêter de la barre"),
    BACK("touche retour"),
    BACKGROUND("mise en arrière-plan"),
    FOCUS_LOST("perte du focus de la fenêtre"),
    SCREEN_OFF("extinction de l'écran"),
    SURFACE_LOST("surface d'affichage détruite"),
    CONFIG_CHANGED("changement de taille ou d'orientation de la fenêtre"),
    END("fin de la production"),
    ERROR("erreur"),
}

/** Ce qu'il faut faire d'une demande d'arrêt. */
enum class StopAction {
    /** Rien (déjà arrêté, ou hors émission). */
    IGNORE,

    /** Annuler la copie ou la préparation en cours, revenir au choix du fichier. */
    CANCEL_PREPARATION,

    /** Couvrir l'écran tout de suite, arrêt natif immédiat, puis fin et libération. */
    STOP_EMISSION,
}

/** Orientation verrouillée pendant l'émission. */
enum class TxOrientation { LANDSCAPE, PORTRAIT }

/** Réglages de la fenêtre pour une phase. */
data class WindowSpec(
    /** Luminosité de la fenêtre au maximum (restaurée ensuite). */
    val brightnessMax: Boolean,
    /** Écran maintenu allumé. */
    val keepScreenOn: Boolean,
    /** Barre d'état du système masquée. */
    val hideStatusBar: Boolean,
    /** Barre de navigation du système masquée. */
    val hideNavigationBar: Boolean,
    /** Orientation verrouillée (null : libre). */
    val orientation: TxOrientation?,
    /** Image fixe sombre par-dessus la surface d'émission. */
    val cover: Boolean,
    /** Surface d'émission présente (créée). */
    val surface: Boolean,
    /** Barre d'application de l'habillage (bouton « Arrêter ») au-dessus de la surface. */
    val appBar: Boolean,
)

object TxFlow {
    /**
     * Nom de fichier sûr pour la copie privée : nom de base, caractères de contrôle et réservés
     * remplacés par `_`, points et espaces de bord retirés, 200 caractères au plus ; le manifeste
     * annoncera ce nom au récepteur (qui l'assainit lui-même de son côté).
     */
    fun safeName(name: String?): String {
        val base = name?.substringAfterLast('/')?.substringAfterLast('\\')?.trim().orEmpty()
        val cleaned = base.map { c -> if (c.code < 0x20 || c in "/\\:*?\"<>|") '_' else c }.joinToString("")
        return cleaned.trim('.', ' ').take(200).ifEmpty { "fichier" }
    }

    /**
     * Texte de l'avertissement de scintillement (photosensibilité), à valider avant chaque émission ;
     * [fullScreen] : plein écran sans habillage (pas de bouton « Arrêter »).
     */
    fun flickerWarning(fullScreen: Boolean): String =
        (if (fullScreen) "Pendant l'émission, tout l'écran du téléphone" else "Pendant l'émission, la zone d'émission (presque tout l'écran du téléphone)") +
            " change d'image environ 20 fois par seconde, à luminosité maximale. Ce scintillement peut provoquer des " +
            "crises chez les personnes atteintes d'épilepsie photosensible et gêner tout le monde. Ne regardez pas " +
            "l'écran pendant l'émission ; tournez-le vers la caméra. " +
            (if (fullScreen) "Un appui" else "Le bouton « Arrêter » de la barre, un appui") +
            " n'importe où sur l'écran, la touche retour ou la mise en veille arrêtent l'émission immédiatement."

    /** Phases de l'écran d'émission (émission ou sa préparation immédiate). */
    fun emissionScreen(p: SendPhase): Boolean =
        p == SendPhase.CALIBRATING || p == SendPhase.STARTING || p == SendPhase.EMITTING || p == SendPhase.STOPPING

    /** Décision pour une demande d'arrêt de cause [cause] dans la phase [p]. */
    fun stopAction(p: SendPhase, cause: StopCause): StopAction = when (p) {
        // Pendant la mesure et le démarrage, l'écran est couvert (aucun scintillement) : une perte
        // de focus passagère (bascule d'orientation) est ignorée ; l'émission ne commence que si
        // la fenêtre a le focus (contrôle de l'activité au passage en émission).
        SendPhase.CALIBRATING, SendPhase.STARTING ->
            if (cause == StopCause.FOCUS_LOST) StopAction.IGNORE else StopAction.STOP_EMISSION
        SendPhase.EMITTING -> StopAction.STOP_EMISSION
        SendPhase.COPYING, SendPhase.PREPARING ->
            if (cause == StopCause.BACK) StopAction.CANCEL_PREPARATION else StopAction.IGNORE
        else -> StopAction.IGNORE
    }

    /** Phase après une demande d'arrêt. */
    fun afterStop(p: SendPhase, cause: StopCause): SendPhase = when (stopAction(p, cause)) {
        StopAction.STOP_EMISSION -> SendPhase.STOPPING
        StopAction.CANCEL_PREPARATION -> SendPhase.IDLE
        StopAction.IGNORE -> p
    }

    /**
     * Fenêtre d'une phase. Écran d'émission (mesure, démarrage, émission) : luminosité au maximum,
     * écran allumé, orientation verrouillée ([portrait] ou paysage), image sombre sur la surface
     * sauf pendant l'émission ; sous l'habillage ([dressed]) barre d'application visible, barre de
     * navigation du système LAISSÉE (sorties du système toujours visibles et utilisables), barre
     * d'état masquée (aucun rôle de sécurité, elle prendrait de la hauteur à la trame) ; en plein
     * écran sans habillage, les deux barres masquées et pas de barre d'application. À l'arrêt,
     * luminosité rendue et image sombre tout de suite.
     */
    fun window(p: SendPhase, dressed: Boolean = true, portrait: Boolean = false): WindowSpec {
        val screen = emissionScreen(p)
        val emitting = p == SendPhase.CALIBRATING || p == SendPhase.STARTING || p == SendPhase.EMITTING
        return WindowSpec(
            brightnessMax = emitting,
            keepScreenOn = emitting,
            hideStatusBar = screen,
            hideNavigationBar = screen && !dressed,
            orientation = if (!screen) null else if (portrait) TxOrientation.PORTRAIT else TxOrientation.LANDSCAPE,
            cover = screen && p != SendPhase.EMITTING,
            surface = screen,
            appBar = screen && dressed,
        )
    }

    /** Vrai si la surface [w] × [h] est dans l'orientation demandée (bascule appliquée). */
    fun orientationReached(portrait: Boolean, w: Int, h: Int): Boolean = if (portrait) h > w else w > h

    /**
     * Cause d'un appui sur l'écran d'émission au point ([x], [y]) de la fenêtre : bouton de la
     * barre d'application s'il est dans [stopButton] (rectangle du bouton, null sans habillage),
     * sinon appui sur l'écran. Dans les deux cas, l'arrêt est immédiat (dès le contact).
     */
    fun touchCause(x: Float, y: Float, stopButton: TxFrame.Rect?): StopCause {
        val b = stopButton ?: return StopCause.TAP
        val inside = x >= b.left && x < b.left + b.width && y >= b.top && y < b.top + b.height
        return if (inside) StopCause.STOP_BUTTON else StopCause.TAP
    }

    /**
     * Taille de la fenêtre pendant l'écran d'émission : la zone est figée au démarrage
     * ([frozen], taille de la surface d'alors ; null tant qu'elle ne l'est pas) ; toute autre
     * taille ensuite (écran partagé, pliage, rotation malgré le verrou, fenêtre libre) arrête
     * l'émission : pas de redimensionnement sur Android.
     */
    fun sizeChangeAction(p: SendPhase, frozen: Pair<Int, Int>?, now: Pair<Int, Int>): StopAction = frozenChangeAction(p, frozen, now)

    /**
     * Entrées de la disposition figées au démarrage ([frozen] : barres visibles, encoche, rotation
     * de l'écran ; null tant que la zone n'est pas figée) comparées à celles du moment : toute
     * différence (retournement de 180° qui fait changer l'encoche ou la barre de navigation de
     * côté, barre du système devenue visible) arrête l'émission, la trame pouvant passer dessous.
     */
    fun <T> frozenChangeAction(p: SendPhase, frozen: T?, now: T): StopAction =
        if (frozen != null && now != frozen) stopAction(p, StopCause.CONFIG_CHANGED) else StopAction.IGNORE

    /**
     * Échec de `nativeStart` : vrai si c'est un refus du contrôle préalable du cœur (réglages ou
     * zone refusés, code `[INVALID_ARGUMENT]`), qui laisse la session préparée intacte : retour à
     * « Fichier prêt » sans arrêt natif ; faux pour toute autre erreur (arrêt complet, bilan).
     */
    fun startRefusalKeepsSession(message: String?): Boolean = message?.startsWith("[INVALID_ARGUMENT]") == true

    /** Passage en mode multi-fenêtre (écran partagé, fenêtre libre) pendant l'écran d'émission : arrêt. */
    fun multiWindowAction(p: SendPhase, inMultiWindow: Boolean): StopAction =
        if (inMultiWindow) stopAction(p, StopCause.CONFIG_CHANGED) else StopAction.IGNORE
}
