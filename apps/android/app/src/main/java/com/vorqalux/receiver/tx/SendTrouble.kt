package com.vorqalux.receiver.tx

import com.vorqalux.receiver.start.PlainText

/**
 * Raison d'un arrêt ou d'un refus de l'émission, vue par le parcours simple : chaque raison a un
 * conseil en langage courant ([advice]) ; le texte technique reste dans « Détails ». Fonctions
 * pures, testées en JVM (TxPlainTest) sur les messages réels de l'écran Envoyer.
 */
enum class SendTrouble {
    /** Arrêt voulu (bouton « Arrêter », appui, retour) ou aucun problème. */
    NONE,
    RESOLUTION,
    WINDOW,
    LAYOUT_CHANGED,
    ORIENTATION,
    TOO_SMALL,
    INTERRUPTED,
    SPACE,
    FILE,

    /** Partage reçu vide (ni fichier ni texte). */
    SHARE_EMPTY,

    /** Partage reçu illisible (schéma refusé, fichier privé, droit de lecture absent ou retiré). */
    SHARE_REFUSED,

    /** Texte partagé trop long. */
    SHARE_TEXT_TOO_LONG,
    OTHER,
    ;

    /** Conseil en langage courant (null : rien à conseiller). */
    fun advice(): String? = when (this) {
        NONE -> null
        RESOLUTION -> PlainText.TX_ADVICE_RESOLUTION
        WINDOW -> PlainText.TX_ADVICE_WINDOW
        LAYOUT_CHANGED -> PlainText.TX_ADVICE_CHANGED
        ORIENTATION -> PlainText.TX_ADVICE_ORIENTATION
        TOO_SMALL -> PlainText.TX_ADVICE_TOO_SMALL
        INTERRUPTED -> PlainText.TX_ADVICE_INTERRUPTED
        SPACE -> PlainText.TX_ADVICE_SPACE
        FILE -> PlainText.TX_ADVICE_FILE
        SHARE_EMPTY -> PlainText.SHARE_NOTHING
        SHARE_REFUSED -> PlainText.SHARE_REFUSED
        SHARE_TEXT_TOO_LONG -> PlainText.SHARE_TEXT_TOO_LONG
        OTHER -> PlainText.TX_ADVICE_OTHER
    }
}

object SendTroubles {
    /** Fragments des messages de l'écran Envoyer (SendActivity, SendViewModel) reconnus ici. */
    const val REDUCED_RESOLUTION = "résolution d'écran réduite"
    const val NOT_DISPLAY_MODE = "différente du mode d'affichage"
    const val ORIENTATION_NOT_REACHED = "n'est pas passé en"
    const val EMPTY_ZONE = "zone d'émission vide"
    const val START_REFUSED = "Démarrage refusé"
    const val NO_SPACE = "espace insuffisant"
    const val COPY_FAILED = "copie du fichier"

    /**
     * Raison d'un arrêt de cause [cause] (null : pas d'émission, par exemple échec de la copie)
     * avec le message [message] de l'écran Envoyer (null : aucun).
     */
    fun classify(cause: StopCause?, message: String?): SendTrouble {
        val m = message.orEmpty()
        return when {
            // Motif cherché en TÊTE seulement : la suite peut citer un nom de fichier ou une URI venus
            // d'une autre application (« texte trop long.txt »).
            m.startsWith(SendViewModel.SHARE_PREFIX) -> m.removePrefix(SendViewModel.SHARE_PREFIX).let { reason ->
                when {
                    reason.startsWith(ShareFlow.REFUSED_EMPTY) -> SendTrouble.SHARE_EMPTY
                    reason.startsWith(ShareFlow.REFUSED_TEXT_TOO_LONG) -> SendTrouble.SHARE_TEXT_TOO_LONG
                    else -> SendTrouble.SHARE_REFUSED
                }
            }
            m.contains(REDUCED_RESOLUTION) -> SendTrouble.RESOLUTION
            m.contains(NOT_DISPLAY_MODE) -> SendTrouble.WINDOW
            m.contains(ORIENTATION_NOT_REACHED) -> SendTrouble.ORIENTATION
            m.contains(EMPTY_ZONE) || m.startsWith(START_REFUSED) -> SendTrouble.TOO_SMALL
            m.contains(NO_SPACE) -> SendTrouble.SPACE
            m.startsWith(COPY_FAILED) -> SendTrouble.FILE
            cause == StopCause.CONFIG_CHANGED -> SendTrouble.LAYOUT_CHANGED
            cause == StopCause.BACKGROUND || cause == StopCause.FOCUS_LOST || cause == StopCause.SCREEN_OFF ||
                cause == StopCause.SURFACE_LOST -> SendTrouble.INTERRUPTED
            cause == StopCause.TAP || cause == StopCause.STOP_BUTTON || cause == StopCause.BACK || cause == StopCause.END ->
                if (message == null) SendTrouble.NONE else SendTrouble.OTHER
            else -> if (cause == null && message == null) SendTrouble.NONE else SendTrouble.OTHER
        }
    }

    /**
     * Blocage connu AVANT le démarrage, dans le parcours simple : zone refusée par la règle
     * ([previewRefused]) ou résolution d'écran réduite ([reducedResolution], refusée au démarrage
     * sans « surface mise à l'échelle »). Null : rien n'empêche de démarrer.
     */
    fun beforeStart(previewRefused: Boolean, reducedResolution: Boolean, startMessage: String?): SendTrouble? = when {
        reducedResolution -> SendTrouble.RESOLUTION
        previewRefused -> SendTrouble.TOO_SMALL
        startMessage != null -> classify(null, startMessage).takeIf { it != SendTrouble.NONE } ?: SendTrouble.OTHER
        else -> null
    }
}
