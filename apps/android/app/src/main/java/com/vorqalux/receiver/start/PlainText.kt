package com.vorqalux.receiver.start

import androidx.annotation.VisibleForTesting
import com.vorqalux.receiver.core.Format

/**
 * Textes du parcours grand public (accueil, À propos, Recevoir, Envoyer, partage, texte ou lien
 * reçu), en langage courant, en français et en anglais (IND-I2-26), rassemblés ici pour être
 * vérifiés en JVM : aucun terme technique hors « Détails » et « Outils experts » (liste des mots
 * interdits dans le test PlainTextTest, pour les deux langues). Les libellés communs avec
 * l'application Windows sont repris mot pour mot en français ; en anglais, ceux de l'application
 * iOS (apps/ios/VORQALUX/Resources/en.lproj).
 *
 * Chaque texte s'écrit `tr(français, anglais)` : un texte sans sa version anglaise ne compile pas.
 * La langue est celle du système ([UiLanguage.pick]) ; chaque activité la relit au début de
 * `onCreate` ([followSystem]). Un changement de langue du système recrée les activités (la langue
 * n'est pas dans leurs `configChanges`), qui relisent alors la langue. Avant tout appel (essais
 * JVM), la langue est le français.
 */
object PlainText {
    /** Langue des textes ; lue à chaque accès (aucun texte n'est figé à l'initialisation). */
    @Volatile
    var language: UiLanguage = UiLanguage.FR
        private set

    /** Relit la langue du système (au début de `onCreate` de chaque activité). */
    fun followSystem() {
        language = UiLanguage.system()
    }

    private val lock = Any()

    /**
     * Évalue [block] dans la langue [lang], puis rétablit la langue d'avant. ESSAIS JVM SEULEMENT :
     * la langue est globale, aucun écran ne doit s'en servir (essai noLanguageSwitchInProduction).
     */
    @VisibleForTesting(otherwise = VisibleForTesting.PRIVATE)
    internal fun <T> inLanguage(lang: UiLanguage, block: () -> T): T = synchronized(lock) {
        val before = language
        language = lang
        try {
            block()
        } finally {
            language = before
        }
    }

    private fun tr(fr: String, en: String): String = if (language == UiLanguage.EN) en else fr

    private val en: Boolean get() = language == UiLanguage.EN

    /** Séparateur avant un deux-points : « Durée estimée : … », « Estimated time: … ». */
    private val colon: String get() = tr(" : ", ": ")

    // ------------------------------------------------------------- libellés communs (Windows, iOS)
    val SEND: String get() = tr("Envoyer", "Send")
    val RECEIVE: String get() = tr("Recevoir", "Receive")
    val CHOOSE_FILE: String get() = tr("Choisir un fichier", "Choose a file")
    val PREPARING: String get() = tr("Préparation…", "Preparing…")
    val START: String get() = tr("Démarrer", "Start")
    val STOP: String get() = tr("Arrêter", "Stop")
    val AIM: String get() = tr("Visez l'écran qui émet", "Aim at the sending screen")
    val SEARCHING: String get() = tr("Recherche de l'écran…", "Looking for the screen…")
    val RECEIVING: String get() = tr("Réception…", "Receiving…")
    val RECEIVED: String get() = tr("Fichier reçu", "File received")
    val SAVE: String get() = tr("Enregistrer", "Save")
    val FINISH: String get() = tr("Terminer", "Done")
    val CANCEL: String get() = tr("Annuler", "Cancel")
    val DETAILS: String get() = tr("Détails", "Details")
    val RETRY: String get() = tr("Réessayer", "Try again")
    val ABOUT: String get() = tr("À propos", "About")
    val EXPERT_TOOLS: String get() = tr("Outils experts", "Expert tools")
    val REMAINING: String get() = tr("restantes", "left")
    val SIGNAL_LOST: String get() = tr("Signal perdu", "Signal lost")
    val GET_CLOSER: String get() = tr("Rapprochez-vous de l'écran", "Move closer to the screen")
    val ESTIMATED_DURATION: String get() = tr("Durée estimée", "Estimated time")
    val FLICKER_SOON: String get() = tr("L'écran va scintiller", "The screen is about to flicker")
    val I_UNDERSTAND: String get() = tr("J'ai compris", "I understand")
    val RX_ASK_TITLE: String get() = tr("Recevoir ce fichier ?", "Receive this file?")
    val REFUSE: String get() = tr("Refuser", "Decline")

    // ------------------------------------------------------------- accueil, À propos, Outils experts
    val BACK: String get() = tr("Retour", "Back")
    val HOME_SENTENCE: String get() = tr(
        "Vos fichiers voyagent par la lumière, d'un écran à une caméra, sans réseau ni câble.",
        "Your files travel as light, from a screen to a camera, with no network and no cable.",
    )
    val HOME_SEND_LINE: String get() = tr(
        "Affichez un fichier sur l'écran de ce téléphone pour qu'un autre appareil le capte.",
        "Show a file on this phone's screen so that another device can capture it.",
    )
    val HOME_RECEIVE_LINE: String get() = tr(
        "Captez avec la caméra un fichier affiché par un autre écran.",
        "Use the camera to capture a file shown on another screen.",
    )
    val ABOUT_OFFLINE: String get() = tr(
        "Fonctionne hors ligne : aucune connexion à internet, et rien n'est renvoyé à l'appareil qui envoie.",
        "Works offline: no internet connection, and nothing is sent back to the sending device.",
    )
    fun aboutVersion(version: String): String = tr("Version $version", "Version $version")

    /** Sous le titre des Outils experts : leurs écrans ne sont pas traduits. */
    val EXPERT_TOOLS_FRENCH_ONLY: String get() = tr(
        "Écrans de recherche, en français seulement.",
        "Research screens, in French only.",
    )

    // ------------------------------------------------------------- Recevoir
    val RX_CAMERA_NEEDED: String get() = tr(
        "Pour recevoir, l'application a besoin de la caméra.",
        "To receive, the app needs the camera.",
    )
    val RX_ALLOW_CAMERA: String get() = tr("Autoriser la caméra", "Allow the camera")
    val RX_CAMERA_REFUSED: String get() = tr(
        "Sans accès à la caméra, impossible de recevoir. Autorisez la caméra dans les réglages du téléphone.",
        "Without camera access, nothing can be received. Allow the camera in the phone's settings.",
    )
    val RX_OPEN_SETTINGS: String get() = tr("Ouvrir les réglages", "Open Settings")
    val RX_NO_CAMERA: String get() = tr(
        "Aucune caméra utilisable n'a été trouvée sur ce téléphone.",
        "No usable camera was found on this phone.",
    )
    val RX_OPENING: String get() = tr("Ouverture de la caméra…", "Opening the camera…")
    val RX_SEARCH_HINT: String get() = tr(
        "Toujours rien ? Rapprochez-vous de l'écran qui émet, tenez le téléphone immobile et nettoyez l'objectif.",
        "Still nothing? Move closer to the sending screen, hold the phone still and clean the lens.",
    )
    val RX_SIGNAL_LOST: String get() = "$SIGNAL_LOST$colon" + tr("visez l'écran qui émet", "aim at the sending screen")
    val RX_GET_CLOSER: String get() = GET_CLOSER
    val RX_RESUMED: String get() = tr(
        "Reprise : la partie déjà reçue est conservée.",
        "Resumed: the part already received is kept.",
    )
    val RX_VERIFYING: String get() = tr("Vérification du fichier…", "Checking the file…")
    val RX_RECEIVED_LINE: String get() = tr(
        "Le fichier est complet et vérifié. Enregistrez-le pour le retrouver dans vos fichiers.",
        "The file is complete and verified. Save it to find it among your files.",
    )
    val RX_SAVING: String get() = tr("Enregistrement…", "Saving…")
    val RX_SAVED: String get() = tr("Fichier enregistré.", "File saved.")
    val RX_SAVED_BAD: String get() = tr(
        "La copie enregistrée ne correspond pas au fichier reçu : ne l'utilisez pas et enregistrez-le à nouveau.",
        "The saved copy does not match the received file: do not use it, and save it again.",
    )
    val RX_SAVE_FAILED: String get() = tr(
        "L'enregistrement a échoué. Choisissez un autre emplacement, puis réessayez.",
        "Saving failed. Choose another location, then try again.",
    )

    // Android 10 et plus : enregistrement automatique dans Téléchargements, puis « Ouvrir avec ».
    val OPEN_WITH: String get() = tr("Ouvrir avec", "Open with")
    val RX_RECEIVED_OK: String get() = tr("Le fichier est complet et vérifié.", "The file is complete and verified.")
    val RX_SAVING_DOWNLOADS: String get() = tr("Enregistrement dans Téléchargements…", "Saving to Downloads…")
    val RX_SAVED_DOWNLOADS: String get() = tr("Enregistré dans Téléchargements", "Saved to Downloads")
    fun rxRenamed(name: String): String = tr(
        "Un fichier du même nom s'y trouvait déjà : celui-ci s'appelle « $name ».",
        "A file with the same name was already there: this one is called “$name”.",
    )
    val RX_DOWNLOADS_NO_SPACE: String get() = tr(
        "Le téléphone manque de place : le fichier n'a pas pu être mis dans Téléchargements. " +
            "Il reste gardé dans l'application. Libérez de la place, puis choisissez où l'enregistrer.",
        "The phone is running out of space: the file could not be put in Downloads. " +
            "It is still kept in the app. Free up some space, then choose where to save it.",
    )
    val RX_DOWNLOADS_FAILED: String get() = tr(
        "Le fichier n'a pas pu être mis dans Téléchargements. Il reste gardé dans " +
            "l'application : choisissez où l'enregistrer.",
        "The file could not be put in Downloads. It is still kept in the app: choose where to save it.",
    )
    val RX_OPEN_NONE: String get() = tr(
        "Aucune application de ce téléphone ne sait ouvrir ce fichier. Il reste dans Téléchargements.",
        "No app on this phone can open this file. It stays in Downloads.",
    )
    val RX_NOT_VERIFIED: String get() = tr(
        "Le fichier reçu est incomplet ou abîmé. Réessayez en laissant l'autre appareil envoyer jusqu'au bout.",
        "The received file is incomplete or damaged. Try again, and let the other device send until the end.",
    )
    val RX_CAMERA_BUSY: String get() = tr(
        "La caméra est occupée ou s'est arrêtée. Fermez les autres applications qui l'utilisent, puis réessayez.",
        "The camera is busy or has stopped. Close the other apps using it, then try again.",
    )
    val RX_STORAGE_LOW: String get() = tr(
        "Le téléphone manque de place. Libérez de l'espace, puis réessayez.",
        "The phone is running out of space. Free up some space, then try again.",
    )
    val RX_FAILED: String get() = tr(
        "La réception s'est arrêtée à cause d'un problème. Réessayez ; si cela se reproduit, redémarrez l'application.",
        "Receiving stopped because of a problem. Try again; if it happens again, restart the app.",
    )
    val RX_CLOSING: String get() = tr("Fermeture…", "Closing…")
    val RX_ASK_LARGE_LINE: String get() = tr(
        "C'est un gros fichier : la réception peut prendre longtemps.",
        "This is a large file: receiving it may take a long time.",
    )
    val RX_REFUSED_LINE: String get() = tr(
        "Fichier refusé : il ne vous sera plus proposé tant que cet écran reste ouvert.",
        "File declined: it will not be offered again while this screen stays open.",
    )
    val RX_ASK_SPACE_TITLE: String get() = tr("Place insuffisante", "Not enough space")
    fun rxAskSpace(name: String, size: String, needed: String, free: String): String = tr(
        "« $name » pèse $size. Pour le recevoir, il faut environ $needed de libre sur ce téléphone ; il en " +
            "reste $free. Libérez de la place, puis réessayez.",
        "“$name” is $size. Receiving it needs about $needed free on this phone, and $free is left. " +
            "Free up some space, then try again.",
    )
    fun rxAskOther(name: String, size: String): String = tr("« $name », $size.", "“$name”, $size.")
    fun rxFile(name: String, size: String): String = "$name, $size"

    /** Nom donné par le récepteur quand le nom reçu est vide (ne devrait pas arriver : le cœur assainit le nom). */
    val RX_FILE_NAME_FALLBACK: String get() = tr("fichier-recu", "received-file")

    // Texte ou lien reçu (ADR 0019) : montré comme tel, rien n'est ouvert ni copié sans geste ;
    // aucun expéditeur n'est nommé (n'importe quel écran visé par la caméra peut en être la source).
    val RX_TEXT_TITLE: String get() = tr("Texte reçu", "Text received")
    val RX_LINK_TITLE: String get() = tr("Lien reçu", "Link received")
    val COPY: String get() = tr("Copier", "Copy")
    val SHARE: String get() = tr("Partager", "Share")
    val OPEN_LINK: String get() = tr("Ouvrir le lien", "Open the link")
    val COPIED: String get() = tr("Copié", "Copied")
    val COPY_ADDRESS: String get() = tr("Copier l'adresse", "Copy the address")
    val RX_COPY_FAILED: String get() = tr("La copie n'a pas pu se faire.", "Copying failed.")
    val RX_TEXT_LONG: String get() = tr(
        "Le texte est long : seul le début est affiché. « Copier » et « Partager » prennent le texte entier.",
        "The text is long: only the beginning is shown. “Copy” and “Share” take the whole text.",
    )
    val RX_LINK_SITE: String get() = tr("Site", "Website")
    val RX_LINK_ADDRESS: String get() = tr("Adresse complète", "Full address")
    val RX_LINK_CHECK: String get() = tr("Vérifiez l'adresse avant d'ouvrir le lien.", "Check the address before opening the link.")
    val RX_LINK_OPEN_NONE: String get() = tr(
        "Aucune application de ce téléphone ne sait ouvrir ce lien.",
        "No app on this phone can open this link.",
    )
    val RX_LINK_REFUSED: String get() = tr("Ce lien ne peut pas être ouvert.", "This link cannot be opened.")
    val RX_SHARE_NONE: String get() = tr(
        "Aucune application de ce téléphone ne peut recevoir ce texte.",
        "No app on this phone can receive this text.",
    )
    val RX_KEEP_FILE_LINE: String get() = tr(
        "Pour garder aussi le fichier, touchez « Enregistrer ».",
        "To keep the file as well, tap “Save”.",
    )
    fun rxAlsoInDownloads(name: String): String = tr(
        "Une copie est aussi enregistrée dans Téléchargements : « $name ».",
        "A copy is also saved in Downloads: “$name”.",
    )

    /**
     * Temps restant en langage courant : « Moins d'une minute restante », « Environ 1 min
     * restante », « Environ 3 min restantes », « Environ 1 h 05 min restantes » ; en anglais
     * « Less than a minute left », « About 1 min left », « About 3 min left », « About 1 h 05 min left ».
     */
    fun remaining(seconds: Long): String {
        val s = seconds.coerceAtLeast(0)
        return when {
            s < 60 -> tr("Moins d'une minute restante", "Less than a minute left")
            s < 90 -> tr("Environ 1 min restante", "About 1 min left")
            s < 3600 -> tr("Environ", "About") + " ${(s + 30) / 60} min $REMAINING"
            else -> {
                val m = (s + 30) / 60
                tr("Environ", "About") + " ${m / 60} h ${(m % 60).toString().padStart(2, '0')} min $REMAINING"
            }
        }
    }

    /** Pourcentage entier : « 42 % » (français), « 42% » (anglais). */
    fun percent(p: Int): String = if (en) "$p%" else "$p %"

    /**
     * Taille d'un fichier : « 1,90 Mio » (français, [Format.bytes]), « 1.90 MiB » (anglais,
     * [Format.bytesEnglish]) ; mêmes seuils et mêmes chiffres.
     */
    fun size(bytes: Long?): String = if (en) Format.bytesEnglish(bytes) else Format.bytes(bytes)

    // ------------------------------------------------------------- Envoyer
    val TX_INTRO: String get() = tr(
        "Choisissez le fichier à envoyer. Il reste sur ce téléphone : rien ne passe par internet.",
        "Choose the file to send. It stays on this phone: nothing goes through the internet.",
    )
    val TX_SAFETY_TITLE: String get() = tr("Attention : écran clignotant", "Warning: flashing screen")
    val TX_SAFETY_TEXT: String get() = tr(
        "Pendant l'envoi, l'écran de ce téléphone change d'image environ 20 fois par seconde, à " +
            "luminosité maximale. Ce clignotement peut provoquer des crises chez les personnes atteintes d'épilepsie " +
            "photosensible et gêner tout le monde. Ne regardez pas l'écran : tournez-le vers la caméra de l'autre appareil.",
        // « may trigger seizures in people with photosensitive epilepsy » et « turn it towards the
        // camera of the other device » : mots de la fiche Google Play anglaise, de l'iOS et de l'émetteur Web.
        "While sending, the image on this phone's screen changes about 20 times per second, at maximum " +
            "brightness. This flashing may trigger seizures in people with photosensitive epilepsy and can be " +
            "uncomfortable for anyone. Do not look at the screen: turn it towards the camera of the other device.",
    )
    val TX_SAFETY_HOW: String get() = tr(
        "Le téléphone passe à l'horizontale. Le bouton « Arrêter », un appui n'importe où sur " +
            "l'écran, la touche retour ou la mise en veille arrêtent l'envoi immédiatement.",
        "The screen switches to landscape. The “Stop” button, a tap anywhere on the screen, the back " +
            "button or turning the screen off stops sending immediately.",
    )
    val TX_INSTRUCTION: String get() = tr(
        "Présentez cet écran à la caméra de l'autre appareil. Laissez tourner jusqu'à ce que " +
            "l'autre appareil affiche Fichier reçu.",
        "Hold this screen in front of the other device's camera. Keep it going until the other " +
            "device shows File received.",
    )
    val TX_TOUCH_TO_STOP: String get() = tr("Touchez « Arrêter » ou l'écran pour arrêter.", "Tap “Stop” or the screen to stop.")

    /** Description du bouton « Arrêter » de l'écran d'émission pour la lecture d'écran. */
    val TX_STOP_DESCRIPTION: String get() = tr("Arrêter l'émission", "Stop sending")
    val TX_SENDING: String get() = tr("Envoi", "Sending")
    val TX_STOPPED: String get() = tr("Émission arrêtée", "Sending stopped")
    val TX_STOPPED_LINE: String get() = tr(
        "Ce téléphone ne peut pas savoir si le fichier est arrivé : regardez l'autre appareil.",
        "This phone cannot know whether the file arrived: look at the other device.",
    )
    val TX_SEND_AGAIN: String get() = tr("Envoyer à nouveau", "Send again")
    val TX_AUTO_STOPPED: String get() = tr("Le démarrage automatique a été interrompu.", "The automatic start was interrupted.")
    fun txCountdown(seconds: Int): String = tr("Démarrage dans $seconds s", "Starting in $seconds s")

    /**
     * Durée estimée de l'émission : un MINIMUM (l'émetteur ne sait rien de la réception) :
     * « Durée estimée : au moins 40 s », « … au moins 3 min », « … au moins 1 h 05 min » ; en
     * anglais « Estimated time: at least 40 s ».
     */
    fun estimatedDuration(seconds: Long): String = "$ESTIMATED_DURATION$colon${atLeast(seconds)}"

    /** Durée estimée pour la barre étroite de l'émission (deux lignes). */
    fun estimatedDurationShort(seconds: Long): List<String> = listOf(ESTIMATED_DURATION, atLeast(seconds))

    private fun atLeast(seconds: Long): String {
        val s = seconds.coerceAtLeast(1)
        val v = when {
            s < 60 -> "$s s"
            s < 3600 -> "${s / 60} min"
            else -> "${s / 3600} h ${((s % 3600) / 60).toString().padStart(2, '0')} min"
        }
        return tr("au moins $v", "at least $v")
    }

    // ------------------------------------------------------------- avertissement (une fois)
    val ABOUT_FLICKER_TITLE: String get() = tr("Écran clignotant", "Flashing screen")
    val ABOUT_CONSENT_GIVEN: String get() = tr(
        "Vous avez accepté l'avertissement d'écran clignotant : l'envoi démarre seul " +
            "après un compte à rebours de 2 secondes, que « Annuler » interrompt.",
        "You accepted the flashing screen warning: sending starts on its own after a 2-second " +
            "countdown, which “Cancel” interrupts.",
    )
    val ABOUT_CONSENT_NONE: String get() = tr(
        "L'avertissement d'écran clignotant sera montré au prochain envoi.",
        "The flashing screen warning will be shown before the next sending.",
    )
    val ABOUT_WITHDRAW: String get() = tr("Retirer mon accord", "Withdraw my consent")

    // ------------------------------------------------------------- partage reçu
    val SHARE_BUSY: String get() = tr(
        "Une émission est en cours. Arrêter et envoyer ce fichier ?",
        "Sending is in progress. Stop it and send this file?",
    )
    val SHARE_SEND_THIS: String get() = tr("Envoyer ce fichier", "Send this file")
    val SHARE_NOTHING: String get() = tr(
        "Rien à envoyer : ce partage ne contient ni fichier ni texte.",
        "Nothing to send: what was shared contains no file and no text.",
    )
    val SHARE_REFUSED: String get() = tr(
        "Ce partage ne peut pas être lu par VORQALUX. Enregistrez le fichier, puis choisissez-le depuis Envoyer.",
        "VORQALUX cannot read what was shared. Save the file, then choose it from Send.",
    )
    val SHARE_TEXT_TOO_LONG: String get() = tr(
        "Ce texte est trop long pour être envoyé ainsi. Enregistrez-le dans un fichier, puis choisissez-le depuis Envoyer.",
        "This text is too long to be sent this way. Save it in a file, then choose it from Send.",
    )

    /**
     * Nom du fichier texte envoyé pour un texte partagé sans sujet : « partage.txt » dans les deux
     * langues (ADR 0019). Ce nom voyage vers l'autre appareil ; le changer en anglais est laissé au
     * propriétaire (décision du 2026-12-21). Seule exception de l'essai « texte non traduit ».
     */
    val SHARED_TEXT_FILE_NAME: String get() = tr("partage.txt", "partage.txt")

    /** Nom envoyé pour un fichier dont le nom est vide ou illisible. */
    val FILE_NAME_FALLBACK: String get() = tr("fichier", "file")

    // ------------------------------------------------------------- avertissements des Outils experts
    // Textes de sécurité : traduits même si le reste des écrans techniques reste en français.
    // Le français est celui d'avant IND-I2-26, mot pour mot (TxFlow.flickerWarning, CaptureScreen).

    /** Titre de la boîte d'avertissement de l'écran technique d'émission (à chaque émission). */
    val EXPERT_FLICKER_TITLE: String get() = tr("Avertissement : scintillement", "Warning: flickering")

    /** Bouton de confirmation de cette boîte. */
    val EXPERT_FLICKER_ACCEPT: String get() = tr("J'ai compris, démarrer", "I understand, start")

    /**
     * Avertissement de l'écran technique d'émission : [fullScreen] plein écran sans habillage (pas
     * de barre, donc pas de bouton « Arrêter »).
     */
    fun expertFlickerWarning(fullScreen: Boolean): String = if (en) {
        (if (fullScreen) "While sending, the image on the whole phone screen" else "While sending, the image in the sending area (almost the whole phone screen)") +
            " changes about 20 times per second, at maximum brightness. This flickering may trigger " +
            "seizures in people with photosensitive epilepsy and can be uncomfortable for anyone. Do not look " +
            "at the screen while sending; turn it towards the camera. " +
            (if (fullScreen) "A tap" else "The “$STOP” button of the bar, a tap") +
            " anywhere on the screen, the back button or turning the screen off stops sending immediately."
    } else {
        (if (fullScreen) "Pendant l'émission, tout l'écran du téléphone" else "Pendant l'émission, la zone d'émission (presque tout l'écran du téléphone)") +
            " change d'image environ 20 fois par seconde, à luminosité maximale. Ce scintillement peut provoquer des " +
            "crises chez les personnes atteintes d'épilepsie photosensible et gêner tout le monde. Ne regardez pas " +
            "l'écran pendant l'émission ; tournez-le vers la caméra. " +
            (if (fullScreen) "Un appui" else "Le bouton « $STOP » de la barre, un appui") +
            " n'importe où sur l'écran, la touche retour ou la mise en veille arrêtent l'émission immédiatement."
    }

    /** Titre de l'avertissement du récepteur complet (écran technique de capture). */
    val RX_EXPERT_FLICKER_TITLE: String get() = tr("Avertissement de scintillement", "Flicker warning")

    /** Avertissement du récepteur complet ; « Pause » et « Quitter » sont les boutons (en français) de cet écran. */
    val RX_EXPERT_FLICKER_TEXT: String get() = tr(
        "L'écran émetteur affiche des motifs gris qui changent jusqu'à 20 fois par seconde. Les personnes " +
            "sensibles aux lumières clignotantes (épilepsie photosensible) doivent éviter de le regarder. " +
            "Le téléphone n'a pas besoin que vous fixiez l'écran : posez-le, détournez le regard et faites des pauses. " +
            "La capture s'arrête dès que vous appuyez sur Pause ou Quitter.",
        "The sending screen shows grey patterns that change up to 20 times per second. People sensitive " +
            "to flashing lights (photosensitive epilepsy) must avoid looking at it. The phone does not need " +
            "you to stare at the screen: put it down, look away and take breaks. Tapping Pause or Quitter " +
            "stops the capture at once.",
    )
    val TX_UNAVAILABLE: String get() = tr("L'envoi n'est pas disponible sur ce téléphone.", "Sending is not available on this phone.")
    val TX_ADVICE_RESOLUTION: String get() = tr(
        "Passez l'écran du téléphone à sa résolution maximale dans les paramètres " +
            "d'affichage (Paramètres, Affichage, Résolution de l'écran), puis réessayez.",
        "Set the phone's screen to its maximum resolution in the display settings " +
            "(Settings, Display, Screen resolution), then try again.",
    )
    val TX_ADVICE_WINDOW: String get() = tr(
        "L'application doit occuper tout l'écran : quittez l'écran partagé ou la fenêtre " +
            "flottante, puis réessayez.",
        "The app must fill the whole screen: leave split screen or the floating window, then try again.",
    )
    val TX_ADVICE_TOO_SMALL: String get() = tr(
        "Impossible d'envoyer avec l'affichage actuel. Quittez l'écran partagé, passez " +
            "l'écran à sa résolution maximale dans les paramètres d'affichage, puis réessayez.",
        "Sending is not possible with the current display. Leave split screen, set the screen " +
            "to its maximum resolution in the display settings, then try again.",
    )
    val TX_ADVICE_CHANGED: String get() = tr(
        "L'envoi s'est arrêté car l'affichage a changé (rotation, écran partagé ou pliage). " +
            "Envoyez à nouveau sans tourner le téléphone.",
        "Sending stopped because the display changed (rotation, split screen or folding). " +
            "Send again without turning the phone.",
    )
    val TX_ADVICE_ORIENTATION: String get() = tr(
        "L'écran n'a pas pu passer à l'horizontale. Réessayez ; sur certains grands " +
            "écrans, l'envoi est impossible.",
        "The screen could not switch to landscape. Try again; on some large screens, sending is not possible.",
    )
    val TX_ADVICE_INTERRUPTED: String get() = tr(
        "L'envoi s'est arrêté car le téléphone a été utilisé pendant l'envoi " +
            "(notification, appel, mise en veille). Envoyez à nouveau : l'autre appareil garde ce qu'il a déjà reçu.",
        "Sending stopped because the phone was used during sending (notification, call, screen " +
            "turned off). Send again: the other device keeps what it has already received.",
    )
    val TX_ADVICE_SPACE: String get() = tr(
        "Le téléphone manque de place pour préparer le fichier. Libérez de l'espace, puis réessayez.",
        "The phone is running out of space to prepare the file. Free up some space, then try again.",
    )
    val TX_ADVICE_FILE: String get() = tr("Le fichier n'a pas pu être lu. Choisissez-en un autre.", "The file could not be read. Choose another one.")
    val TX_ADVICE_OTHER: String get() = tr("L'envoi s'est arrêté à cause d'un problème. Réessayez.", "Sending stopped because of a problem. Try again.")

    /** Temps écoulé « m:ss » (ou « h:mm:ss »), le même dans les deux langues. */
    fun elapsed(seconds: Long): String {
        val s = seconds.coerceAtLeast(0)
        val h = s / 3600
        val m = (s % 3600) / 60
        val r = s % 60
        return if (h > 0) "$h:${m.toString().padStart(2, '0')}:${r.toString().padStart(2, '0')}" else "$m:${r.toString().padStart(2, '0')}"
    }

    fun elapsedLine(seconds: Long): String = tr("Temps écoulé", "Elapsed time") + colon + elapsed(seconds)

    /**
     * Nom de fichier raccourci pour la barre latérale (au plus [max] caractères : la barre en
     * montre environ 13 par ligne, un nom plus long se coupait au milieu de l'extension). Le
     * milieu est remplacé par « … » et l'extension est gardée quand elle est courte.
     */
    fun shortName(name: String, max: Int = 13): String {
        if (name.length <= max) return name
        val dot = name.lastIndexOf('.')
        val ext = if (dot > 0 && name.length - dot <= 5) name.substring(dot) else ""
        val head = (max - 1 - ext.length).coerceAtLeast(1)
        return name.take(head) + "…" + ext
    }

    /**
     * Tous les textes du parcours simple dans la langue courante, y compris ceux des fonctions
     * (avec des valeurs d'exemple sans langue), pour le test des mots interdits et la
     * comparaison des deux langues.
     */
    fun all(): List<String> = listOf(
        SEND, RECEIVE, CHOOSE_FILE, PREPARING, START, STOP, AIM, SEARCHING, RECEIVING, RECEIVED, SAVE,
        FINISH, CANCEL, DETAILS, RETRY, ABOUT, EXPERT_TOOLS, EXPERT_TOOLS_FRENCH_ONLY,
        BACK, HOME_SENTENCE, HOME_SEND_LINE, HOME_RECEIVE_LINE, ABOUT_OFFLINE, aboutVersion("0.3.4"),
        RX_CAMERA_NEEDED, RX_ALLOW_CAMERA, RX_CAMERA_REFUSED, RX_OPEN_SETTINGS, RX_NO_CAMERA, RX_OPENING, RX_SEARCH_HINT,
        RX_SIGNAL_LOST, RX_GET_CLOSER, RX_RESUMED, RX_VERIFYING, RX_RECEIVED_LINE, RX_SAVING, RX_SAVED, RX_SAVED_BAD, RX_SAVE_FAILED,
        RX_NOT_VERIFIED, RX_CAMERA_BUSY, RX_STORAGE_LOW, RX_FAILED, RX_CLOSING, RX_ASK_SPACE_TITLE,
        RX_ASK_TITLE, REFUSE, RX_ASK_LARGE_LINE, RX_REFUSED_LINE,
        OPEN_WITH, RX_RECEIVED_OK, RX_SAVING_DOWNLOADS, RX_SAVED_DOWNLOADS, rxRenamed("photo (1).jpg"),
        RX_DOWNLOADS_NO_SPACE, RX_DOWNLOADS_FAILED, RX_OPEN_NONE, RX_FILE_NAME_FALLBACK,
        rxAskSpace("photo.jpg", size(125_829_120), size(381_681_664), size(83_886_080)), rxAskOther("photo.jpg", size(1_992_294)),
        rxFile("photo.jpg", size(1_992_294)), percent(42), size(512),
        RX_TEXT_TITLE, RX_LINK_TITLE, COPY, SHARE, OPEN_LINK, COPIED, RX_LINK_SITE, RX_LINK_ADDRESS, RX_LINK_CHECK,
        RX_LINK_OPEN_NONE, RX_LINK_REFUSED, RX_SHARE_NONE, RX_KEEP_FILE_LINE, rxAlsoInDownloads(SHARED_TEXT_FILE_NAME),
        COPY_ADDRESS, RX_COPY_FAILED, RX_TEXT_LONG,
        TX_INTRO, TX_SAFETY_TITLE, TX_SAFETY_TEXT, TX_SAFETY_HOW, TX_INSTRUCTION, TX_TOUCH_TO_STOP, TX_STOP_DESCRIPTION,
        TX_SENDING, TX_STOPPED,
        TX_STOPPED_LINE, TX_SEND_AGAIN, TX_UNAVAILABLE, TX_ADVICE_RESOLUTION, TX_ADVICE_WINDOW, TX_ADVICE_TOO_SMALL,
        TX_ADVICE_CHANGED, TX_ADVICE_ORIENTATION, TX_ADVICE_INTERRUPTED, TX_ADVICE_SPACE, TX_ADVICE_FILE, TX_ADVICE_OTHER,
        elapsedLine(83), elapsedLine(3723), shortName("IMG_20261221_103512.jpg"),
        REMAINING, SIGNAL_LOST, GET_CLOSER, ESTIMATED_DURATION, FLICKER_SOON, I_UNDERSTAND,
        remaining(30), remaining(70), remaining(185), remaining(3900),
        TX_AUTO_STOPPED, txCountdown(2), estimatedDuration(40), estimatedDuration(185), estimatedDuration(3900),
        ABOUT_FLICKER_TITLE, ABOUT_CONSENT_GIVEN, ABOUT_CONSENT_NONE, ABOUT_WITHDRAW,
        SHARE_BUSY, SHARE_SEND_THIS, SHARE_NOTHING, SHARE_REFUSED, SHARE_TEXT_TOO_LONG,
        SHARED_TEXT_FILE_NAME, FILE_NAME_FALLBACK,
        EXPERT_FLICKER_TITLE, EXPERT_FLICKER_ACCEPT, expertFlickerWarning(true), expertFlickerWarning(false),
        RX_EXPERT_FLICKER_TITLE, RX_EXPERT_FLICKER_TEXT,
    ) + estimatedDurationShort(185)
}
