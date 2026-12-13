package com.vorqalux.receiver.tx

/**
 * États de l'écran « Envoyer » et règles d'arrêt (fonctions pures, testées en JVM).
 *
 * Suite normale : [SendPhase.IDLE] (choix du fichier) → [SendPhase.COPYING] (copie dans le
 * stockage privé) → [SendPhase.PREPARING] (SHA-256, Merkle) → [SendPhase.READY] →
 * [SendPhase.WARNING] (avertissement de scintillement à valider) → [SendPhase.CALIBRATING]
 * (plein écran sombre, mesure de la cadence) → [SendPhase.STARTING] (trame, géométries) →
 * [SendPhase.EMITTING] → [SendPhase.STOPPING] → [SendPhase.DONE].
 *
 * ARRÊT IMMÉDIAT : en plein écran ([fullScreen]), toute cause d'arrêt ([StopCause] : appui,
 * retour, arrière-plan, perte du focus (pendant l'émission seulement), extinction, surface
 * détruite, fin, erreur) mène à
 * [SendPhase.STOPPING] : l'écran est couvert d'une image fixe sombre AU MÊME INSTANT, l'arrêt natif
 * est demandé sans attente, puis les fils natifs sont arrêtés et la poignée libérée hors du fil
 * principal. Un second arrêt est sans effet.
 */
enum class SendPhase { IDLE, COPYING, PREPARING, READY, WARNING, CALIBRATING, STARTING, EMITTING, STOPPING, DONE, FAILED }

/** Cause d'un arrêt (recopiée dans le bilan, champ `stopped_by`). */
enum class StopCause(val label: String) {
    TAP("appui sur l'écran"),
    BACK("touche retour"),
    BACKGROUND("mise en arrière-plan"),
    FOCUS_LOST("perte du focus de la fenêtre"),
    SCREEN_OFF("extinction de l'écran"),
    SURFACE_LOST("surface d'affichage détruite"),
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

/** Réglages de la fenêtre pour une phase. */
data class WindowSpec(
    /** Luminosité de la fenêtre au maximum (restaurée ensuite). */
    val brightnessMax: Boolean,
    /** Écran maintenu allumé. */
    val keepScreenOn: Boolean,
    /** Barres système masquées. */
    val immersive: Boolean,
    /** Orientation verrouillée en paysage. */
    val landscape: Boolean,
    /** Image fixe sombre par-dessus la surface d'émission. */
    val cover: Boolean,
    /** Surface d'émission présente (créée). */
    val surface: Boolean,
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

    /** Phases en plein écran (émission ou sa préparation immédiate). */
    fun fullScreen(p: SendPhase): Boolean =
        p == SendPhase.CALIBRATING || p == SendPhase.STARTING || p == SendPhase.EMITTING || p == SendPhase.STOPPING

    /** Décision pour une demande d'arrêt de cause [cause] dans la phase [p]. */
    fun stopAction(p: SendPhase, cause: StopCause): StopAction = when (p) {
        // Pendant la mesure et le démarrage, l'écran est couvert (aucun scintillement) : une perte
        // de focus passagère (bascule en plein écran) est ignorée ; l'émission ne commence que si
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
     * Fenêtre d'une phase : en émission (mesure, démarrage, émission) luminosité au maximum,
     * écran allumé, barres masquées, paysage ; l'image sombre couvre la surface sauf pendant
     * l'émission ; à l'arrêt, luminosité rendue et image sombre tout de suite.
     */
    fun window(p: SendPhase): WindowSpec {
        val emitting = p == SendPhase.CALIBRATING || p == SendPhase.STARTING || p == SendPhase.EMITTING
        return WindowSpec(
            brightnessMax = emitting,
            keepScreenOn = emitting,
            immersive = fullScreen(p),
            landscape = fullScreen(p),
            cover = fullScreen(p) && p != SendPhase.EMITTING,
            surface = fullScreen(p),
        )
    }
}
