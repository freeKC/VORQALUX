package com.vorqalux.receiver.ui

/**
 * Règles du parcours simple « Recevoir » (fonctions pures, testées en JVM : SimpleReceiveTest).
 */
object AutoAccept {
    /** Au-delà de 100 Mio, l'accord de l'utilisateur est demandé. */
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
        /** Accepté sans question (nom et taille affichés, « Annuler » toujours visible). */
        ACCEPT,

        /** Fichier de plus de 100 Mio : question en langage courant. */
        ASK_LARGE,

        /**
         * Place libre insuffisante : le cœur refuserait la confirmation ; on le dit en langage
         * courant (libérer de la place, puis « Réessayer », qui rouvre la session avec un
         * nouveau budget), sans proposer d'accepter quand même.
         */
        ASK_SPACE,
    }

    /**
     * Décision pour un fichier annoncé de [fileSize] octets, [freeBytes] libres sur le stockage
     * privé (négatif : inconnu, la place n'est alors pas en cause). La place passe avant la taille.
     */
    fun decide(fileSize: Long, freeBytes: Long): Decision = when {
        freeBytes >= 0 && neededBytes(fileSize) > freeBytes -> Decision.ASK_SPACE
        fileSize > LARGE_BYTES -> Decision.ASK_LARGE
        else -> Decision.ACCEPT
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

    /** Question en langage courant (fichier volumineux, place insuffisante). */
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
     * [acceptFailed] : l'acceptation automatique du fichier annoncé a échoué.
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

    /** Pourcentage entier (0..100) des octets vérifiés ; null si inconnu. */
    fun percent(verifiedBytes: Long?, fileSize: Long?): Int? {
        if (verifiedBytes == null || fileSize == null || fileSize <= 0) return null
        val p = (verifiedBytes.toDouble() * 100.0 / fileSize).toInt()
        // 100 % seulement quand tout est vérifié (jamais d'arrondi vers le haut).
        return if (verifiedBytes >= fileSize) 100 else p.coerceIn(0, 99)
    }
}
