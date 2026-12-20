package com.vorqalux.receiver.start

/**
 * Textes du parcours grand public (accueil, À propos, Recevoir, Envoyer), en langage courant,
 * rassemblés ici pour être vérifiés en JVM : aucun terme technique hors « Détails » et
 * « Outils experts » (liste des mots interdits dans le test PlainTextTest). Les libellés
 * communs avec l'application Windows sont repris mot pour mot.
 */
object PlainText {
    // ------------------------------------------------------------- libellés communs (Windows)
    const val SEND = "Envoyer"
    const val RECEIVE = "Recevoir"
    const val CHOOSE_FILE = "Choisir un fichier"
    const val PREPARING = "Préparation…"
    const val START = "Démarrer"
    const val STOP = "Arrêter"
    const val AIM = "Visez l'écran qui émet"
    const val SEARCHING = "Recherche de l'écran…"
    const val RECEIVING = "Réception…"
    const val RECEIVED = "Fichier reçu"
    const val SAVE = "Enregistrer"
    const val FINISH = "Terminer"
    const val CANCEL = "Annuler"
    const val DETAILS = "Détails"
    const val RETRY = "Réessayer"
    const val ABOUT = "À propos"
    const val EXPERT_TOOLS = "Outils experts"
    const val REMAINING = "restantes"
    const val SIGNAL_LOST = "Signal perdu"
    const val GET_CLOSER = "Rapprochez-vous de l'écran"
    const val ESTIMATED_DURATION = "Durée estimée"
    const val FLICKER_SOON = "L'écran va scintiller"
    const val I_UNDERSTAND = "J'ai compris"
    const val RX_ASK_TITLE = "Recevoir ce fichier ?"
    const val REFUSE = "Refuser"

    // ------------------------------------------------------------- accueil, À propos
    const val BACK = "Retour"
    const val HOME_SENTENCE = "Vos fichiers voyagent par la lumière, d'un écran à une caméra, sans réseau ni câble."
    const val HOME_SEND_LINE = "Affichez un fichier sur l'écran de ce téléphone pour qu'un autre appareil le capte."
    const val HOME_RECEIVE_LINE = "Captez avec la caméra un fichier affiché par un autre écran."
    const val ABOUT_OFFLINE = "Fonctionne hors ligne : aucune connexion à internet, et rien n'est renvoyé à l'appareil qui envoie."
    fun aboutVersion(version: String): String = "Version $version"

    // ------------------------------------------------------------- Recevoir
    const val RX_CAMERA_NEEDED = "Pour recevoir, l'application a besoin de la caméra."
    const val RX_ALLOW_CAMERA = "Autoriser la caméra"
    const val RX_CAMERA_REFUSED = "Sans accès à la caméra, impossible de recevoir. Autorisez la caméra dans les réglages du téléphone."
    const val RX_OPEN_SETTINGS = "Ouvrir les réglages"
    const val RX_NO_CAMERA = "Aucune caméra utilisable n'a été trouvée sur ce téléphone."
    const val RX_OPENING = "Ouverture de la caméra…"
    const val RX_SEARCH_HINT = "Toujours rien ? Rapprochez-vous de l'écran qui émet, tenez le téléphone immobile et nettoyez l'objectif."
    const val RX_SIGNAL_LOST = "$SIGNAL_LOST : visez l'écran qui émet"
    const val RX_GET_CLOSER = GET_CLOSER
    const val RX_RESUMED = "Reprise : la partie déjà reçue est conservée."
    const val RX_VERIFYING = "Vérification du fichier…"
    const val RX_RECEIVED_LINE = "Le fichier est complet et vérifié. Enregistrez-le pour le retrouver dans vos fichiers."
    const val RX_SAVING = "Enregistrement…"
    const val RX_SAVED = "Fichier enregistré."
    const val RX_SAVED_BAD = "La copie enregistrée ne correspond pas au fichier reçu : ne l'utilisez pas et enregistrez-le à nouveau."
    const val RX_SAVE_FAILED = "L'enregistrement a échoué. Choisissez un autre emplacement, puis réessayez."
    // Android 10 et plus : enregistrement automatique dans Téléchargements, puis « Ouvrir avec ».
    const val OPEN_WITH = "Ouvrir avec"
    const val RX_RECEIVED_OK = "Le fichier est complet et vérifié."
    const val RX_SAVING_DOWNLOADS = "Enregistrement dans Téléchargements…"
    const val RX_SAVED_DOWNLOADS = "Enregistré dans Téléchargements"
    fun rxRenamed(name: String): String = "Un fichier du même nom s'y trouvait déjà : celui-ci s'appelle « $name »."
    const val RX_DOWNLOADS_NO_SPACE = "Le téléphone manque de place : le fichier n'a pas pu être mis dans Téléchargements. " +
        "Il reste gardé dans l'application. Libérez de la place, puis choisissez où l'enregistrer."
    const val RX_DOWNLOADS_FAILED = "Le fichier n'a pas pu être mis dans Téléchargements. Il reste gardé dans " +
        "l'application : choisissez où l'enregistrer."
    const val RX_OPEN_NONE = "Aucune application de ce téléphone ne sait ouvrir ce fichier. Il reste dans Téléchargements."
    const val RX_NOT_VERIFIED = "Le fichier reçu est incomplet ou abîmé. Réessayez en laissant l'autre appareil envoyer jusqu'au bout."
    const val RX_CAMERA_BUSY = "La caméra est occupée ou s'est arrêtée. Fermez les autres applications qui l'utilisent, puis réessayez."
    const val RX_STORAGE_LOW = "Le téléphone manque de place. Libérez de l'espace, puis réessayez."
    const val RX_FAILED = "La réception s'est arrêtée à cause d'un problème. Réessayez ; si cela se reproduit, redémarrez l'application."
    const val RX_CLOSING = "Fermeture…"
    const val RX_ASK_LARGE_LINE = "C'est un gros fichier : la réception peut prendre longtemps."
    const val RX_REFUSED_LINE = "Fichier refusé : il ne vous sera plus proposé tant que cet écran reste ouvert."
    const val RX_ASK_SPACE_TITLE = "Place insuffisante"
    fun rxAskSpace(name: String, size: String, needed: String, free: String): String =
        "« $name » pèse $size. Pour le recevoir, il faut environ $needed de libre sur ce téléphone ; il en " +
            "reste $free. Libérez de la place, puis réessayez."
    fun rxAskOther(name: String, size: String): String = "« $name », $size."
    fun rxFile(name: String, size: String): String = "$name, $size"

    // Texte ou lien reçu (ADR 0019) : montré comme tel, rien n'est ouvert ni copié sans geste ;
    // aucun expéditeur n'est nommé (n'importe quel écran visé par la caméra peut en être la source).
    const val RX_TEXT_TITLE = "Texte reçu"
    const val RX_LINK_TITLE = "Lien reçu"
    const val COPY = "Copier"
    const val SHARE = "Partager"
    const val OPEN_LINK = "Ouvrir le lien"
    const val COPIED = "Copié"
    const val COPY_ADDRESS = "Copier l'adresse"
    const val RX_COPY_FAILED = "La copie n'a pas pu se faire."
    const val RX_TEXT_LONG = "Le texte est long : seul le début est affiché. « Copier » et « Partager » prennent le texte entier."
    const val RX_LINK_SITE = "Site"
    const val RX_LINK_ADDRESS = "Adresse complète"
    const val RX_LINK_CHECK = "Vérifiez l'adresse avant d'ouvrir le lien."
    const val RX_LINK_OPEN_NONE = "Aucune application de ce téléphone ne sait ouvrir ce lien."
    const val RX_LINK_REFUSED = "Ce lien ne peut pas être ouvert."
    const val RX_SHARE_NONE = "Aucune application de ce téléphone ne peut recevoir ce texte."
    const val RX_KEEP_FILE_LINE = "Pour garder aussi le fichier, touchez « Enregistrer »."
    fun rxAlsoInDownloads(name: String): String = "Une copie est aussi enregistrée dans Téléchargements : « $name »."

    /**
     * Temps restant en langage courant : « Moins d'une minute restante », « Environ 1 min
     * restante », « Environ 3 min restantes », « Environ 1 h 05 min restantes ».
     */
    fun remaining(seconds: Long): String {
        val s = seconds.coerceAtLeast(0)
        return when {
            s < 60 -> "Moins d'une minute restante"
            s < 90 -> "Environ 1 min restante"
            s < 3600 -> "Environ ${(s + 30) / 60} min $REMAINING"
            else -> {
                val m = (s + 30) / 60
                "Environ ${m / 60} h ${(m % 60).toString().padStart(2, '0')} min $REMAINING"
            }
        }
    }
    fun percent(p: Int): String = "$p %"

    // ------------------------------------------------------------- Envoyer
    const val TX_INTRO = "Choisissez le fichier à envoyer. Il reste sur ce téléphone : rien ne passe par internet."
    const val TX_SAFETY_TITLE = "Attention : écran clignotant"
    const val TX_SAFETY_TEXT = "Pendant l'envoi, l'écran de ce téléphone change d'image environ 20 fois par seconde, à " +
        "luminosité maximale. Ce clignotement peut provoquer des crises chez les personnes atteintes d'épilepsie " +
        "photosensible et gêner tout le monde. Ne regardez pas l'écran : tournez-le vers la caméra de l'autre appareil."
    const val TX_SAFETY_HOW = "Le téléphone passe à l'horizontale. Le bouton « Arrêter », un appui n'importe où sur " +
        "l'écran, la touche retour ou la mise en veille arrêtent l'envoi immédiatement."
    const val TX_INSTRUCTION = "Présentez cet écran à la caméra de l'autre appareil. Laissez tourner jusqu'à ce que " +
        "l'autre appareil affiche Fichier reçu."
    const val TX_TOUCH_TO_STOP = "Touchez « Arrêter » ou l'écran pour arrêter."
    const val TX_SENDING = "Envoi"
    const val TX_STOPPED = "Émission arrêtée"
    const val TX_STOPPED_LINE = "Ce téléphone ne peut pas savoir si le fichier est arrivé : regardez l'autre appareil."
    const val TX_SEND_AGAIN = "Envoyer à nouveau"
    const val TX_AUTO_STOPPED = "Le démarrage automatique a été interrompu."
    fun txCountdown(seconds: Int): String = "Démarrage dans $seconds s"

    /**
     * Durée estimée de l'émission : un MINIMUM (l'émetteur ne sait rien de la réception) :
     * « Durée estimée : au moins 40 s », « … au moins 3 min », « … au moins 1 h 05 min ».
     */
    fun estimatedDuration(seconds: Long): String {
        val s = seconds.coerceAtLeast(1)
        val v = when {
            s < 60 -> "$s s"
            s < 3600 -> "${s / 60} min"
            else -> "${s / 3600} h ${((s % 3600) / 60).toString().padStart(2, '0')} min"
        }
        return "$ESTIMATED_DURATION : au moins $v"
    }

    /** Durée estimée pour la barre étroite de l'émission (deux lignes). */
    fun estimatedDurationShort(seconds: Long): List<String> = estimatedDuration(seconds).split(" : ")

    // ------------------------------------------------------------- avertissement (une fois)
    const val ABOUT_FLICKER_TITLE = "Écran clignotant"
    const val ABOUT_CONSENT_GIVEN = "Vous avez accepté l'avertissement d'écran clignotant : l'envoi démarre seul " +
        "après un compte à rebours de 2 secondes, que « Annuler » interrompt."
    const val ABOUT_CONSENT_NONE = "L'avertissement d'écran clignotant sera montré au prochain envoi."
    const val ABOUT_WITHDRAW = "Retirer mon accord"

    // ------------------------------------------------------------- partage reçu
    const val SHARE_BUSY = "Une émission est en cours. Arrêter et envoyer ce fichier ?"
    const val SHARE_SEND_THIS = "Envoyer ce fichier"
    const val SHARE_NOTHING = "Rien à envoyer : ce partage ne contient ni fichier ni texte."
    const val SHARE_REFUSED = "Ce partage ne peut pas être lu par VORQALUX. Enregistrez le fichier, puis choisissez-le depuis Envoyer."
    const val SHARE_TEXT_TOO_LONG = "Ce texte est trop long pour être envoyé ainsi. Enregistrez-le dans un fichier, puis choisissez-le depuis Envoyer."
    const val TX_UNAVAILABLE = "L'envoi n'est pas disponible sur ce téléphone."
    const val TX_ADVICE_RESOLUTION = "Passez l'écran du téléphone à sa résolution maximale dans les paramètres " +
        "d'affichage (Paramètres, Affichage, Résolution de l'écran), puis réessayez."
    const val TX_ADVICE_WINDOW = "L'application doit occuper tout l'écran : quittez l'écran partagé ou la fenêtre " +
        "flottante, puis réessayez."
    const val TX_ADVICE_TOO_SMALL = "Impossible d'envoyer avec l'affichage actuel. Quittez l'écran partagé, passez " +
        "l'écran à sa résolution maximale dans les paramètres d'affichage, puis réessayez."
    const val TX_ADVICE_CHANGED = "L'envoi s'est arrêté car l'affichage a changé (rotation, écran partagé ou pliage). " +
        "Envoyez à nouveau sans tourner le téléphone."
    const val TX_ADVICE_ORIENTATION = "L'écran n'a pas pu passer à l'horizontale. Réessayez ; sur certains grands " +
        "écrans, l'envoi est impossible."
    const val TX_ADVICE_INTERRUPTED = "L'envoi s'est arrêté car le téléphone a été utilisé pendant l'envoi " +
        "(notification, appel, mise en veille). Envoyez à nouveau : l'autre appareil garde ce qu'il a déjà reçu."
    const val TX_ADVICE_SPACE = "Le téléphone manque de place pour préparer le fichier. Libérez de l'espace, puis réessayez."
    const val TX_ADVICE_FILE = "Le fichier n'a pas pu être lu. Choisissez-en un autre."
    const val TX_ADVICE_OTHER = "L'envoi s'est arrêté à cause d'un problème. Réessayez."

    /** Temps écoulé « m:ss » (ou « h:mm:ss »). */
    fun elapsed(seconds: Long): String {
        val s = seconds.coerceAtLeast(0)
        val h = s / 3600
        val m = (s % 3600) / 60
        val r = s % 60
        return if (h > 0) "$h:${m.toString().padStart(2, '0')}:${r.toString().padStart(2, '0')}" else "$m:${r.toString().padStart(2, '0')}"
    }

    fun elapsedLine(seconds: Long): String = "Temps écoulé : ${elapsed(seconds)}"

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
     * Tous les textes du parcours simple, y compris ceux des fonctions (avec des valeurs
     * d'exemple), pour le test des mots interdits.
     */
    fun all(): List<String> = listOf(
        SEND, RECEIVE, CHOOSE_FILE, PREPARING, START, STOP, AIM, SEARCHING, RECEIVING, RECEIVED, SAVE,
        FINISH, CANCEL, DETAILS, RETRY, ABOUT, EXPERT_TOOLS,
        BACK, HOME_SENTENCE, HOME_SEND_LINE, HOME_RECEIVE_LINE, ABOUT_OFFLINE, aboutVersion("0.3.4"),
        RX_CAMERA_NEEDED, RX_ALLOW_CAMERA, RX_CAMERA_REFUSED, RX_OPEN_SETTINGS, RX_NO_CAMERA, RX_OPENING, RX_SEARCH_HINT,
        RX_SIGNAL_LOST, RX_GET_CLOSER, RX_RESUMED, RX_VERIFYING, RX_RECEIVED_LINE, RX_SAVING, RX_SAVED, RX_SAVED_BAD, RX_SAVE_FAILED,
        RX_NOT_VERIFIED, RX_CAMERA_BUSY, RX_STORAGE_LOW, RX_FAILED, RX_CLOSING, RX_ASK_SPACE_TITLE,
        RX_ASK_TITLE, REFUSE, RX_ASK_LARGE_LINE, RX_REFUSED_LINE,
        OPEN_WITH, RX_RECEIVED_OK, RX_SAVING_DOWNLOADS, RX_SAVED_DOWNLOADS, rxRenamed("photo (1).jpg"),
        RX_DOWNLOADS_NO_SPACE, RX_DOWNLOADS_FAILED, RX_OPEN_NONE,
        rxAskSpace("photo.jpg", "120 Mio", "364 Mio", "80 Mio"), rxAskOther("photo.jpg", "1,90 Mio"),
        rxFile("photo.jpg", "1,90 Mio"), percent(42),
        RX_TEXT_TITLE, RX_LINK_TITLE, COPY, SHARE, OPEN_LINK, COPIED, RX_LINK_SITE, RX_LINK_ADDRESS, RX_LINK_CHECK,
        RX_LINK_OPEN_NONE, RX_LINK_REFUSED, RX_SHARE_NONE, RX_KEEP_FILE_LINE, rxAlsoInDownloads("partage.txt"),
        COPY_ADDRESS, RX_COPY_FAILED, RX_TEXT_LONG,
        TX_INTRO, TX_SAFETY_TITLE, TX_SAFETY_TEXT, TX_SAFETY_HOW, TX_INSTRUCTION, TX_TOUCH_TO_STOP, TX_SENDING, TX_STOPPED,
        TX_STOPPED_LINE, TX_SEND_AGAIN, TX_UNAVAILABLE, TX_ADVICE_RESOLUTION, TX_ADVICE_WINDOW, TX_ADVICE_TOO_SMALL,
        TX_ADVICE_CHANGED, TX_ADVICE_ORIENTATION, TX_ADVICE_INTERRUPTED, TX_ADVICE_SPACE, TX_ADVICE_FILE, TX_ADVICE_OTHER,
        elapsedLine(83), elapsedLine(3723), shortName("un très long nom de fichier.pdf"),
        REMAINING, SIGNAL_LOST, GET_CLOSER, ESTIMATED_DURATION, FLICKER_SOON, I_UNDERSTAND,
        remaining(30), remaining(70), remaining(185), remaining(3900),
        TX_AUTO_STOPPED, txCountdown(2), estimatedDuration(40), estimatedDuration(185), estimatedDuration(3900),
        ABOUT_FLICKER_TITLE, ABOUT_CONSENT_GIVEN, ABOUT_CONSENT_NONE, ABOUT_WITHDRAW,
        SHARE_BUSY, SHARE_SEND_THIS, SHARE_NOTHING, SHARE_REFUSED, SHARE_TEXT_TOO_LONG,
    ) + estimatedDurationShort(185)
}
