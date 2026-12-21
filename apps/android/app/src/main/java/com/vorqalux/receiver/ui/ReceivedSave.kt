package com.vorqalux.receiver.ui

import com.vorqalux.receiver.start.PlainText
import java.util.Locale

/**
 * Enregistrement du fichier reçu dans le parcours simple « Recevoir » (fonctions pures, testées
 * en JVM : ReceivedSaveTest).
 *
 * Demande du propriétaire (2026-12-16) : une fois la réception terminée, le fichier va de lui-même
 * dans les Téléchargements du téléphone, et l'écran de fin propose « Ouvrir avec ».
 *
 * - Android 10 et plus (API 29) : copie automatique dans Téléchargements (collection Downloads
 *   du système, sans aucune autorisation), dès que le fichier est complet et vérifié ; « Ouvrir
 *   avec » est l'action principale. En cas d'échec, le parcours « Enregistrer » (sélecteur de
 *   documents) sert de repli ; le fichier reçu reste dans le stockage privé.
 * - Android 8 et 9 (API 26 à 28) : écrire dans Téléchargements demanderait une autorisation de
 *   stockage ; le parcours « Enregistrer » d'avant reste tel quel.
 * - Stockage privé : la session du fichier (fichier final compris) est supprimée, une fois la
 *   copie vérifiée (relue, empreinte égale à celle annoncée), à la fermeture de la session ; elle
 *   ne sert plus à aucune reprise (le fichier est complet) et ferait un doublon. Rien n'est
 *   supprimé sans copie vérifiée.
 */
object ReceivedSave {
    /** Android 10 : collection Downloads, chemin relatif et écriture en attente (IS_PENDING). */
    const val DOWNLOADS_MIN_SDK = 29

    /** Type par défaut d'un fichier dont l'extension est absente ou inconnue. */
    const val DEFAULT_MIME = "application/octet-stream"

    /** Nom donné quand le nom reçu est vide (ne devrait pas arriver : le cœur assainit le nom), dans la langue de l'interface. */
    val FALLBACK_NAME: String get() = PlainText.RX_FILE_NAME_FALLBACK

    /** Plus longue extension reconnue (au-delà, le point fait partie du nom). */
    private const val MAX_EXTENSION = 10

    enum class Route {
        /** Copie automatique dans Téléchargements, puis « Ouvrir avec ». */
        DOWNLOADS,

        /** « Enregistrer » : l'utilisateur choisit l'emplacement (sélecteur de documents). */
        PICKER,
    }

    fun route(sdkInt: Int): Route = if (sdkInt >= DOWNLOADS_MIN_SDK) Route.DOWNLOADS else Route.PICKER

    /**
     * Copie automatique à lancer : parcours simple, fichier vérifié, Android 10 ou plus, et
     * aucune copie déjà lancée pour ce fichier ([started]).
     */
    fun autoSave(sdkInt: Int, simple: Boolean, passed: Boolean, started: Boolean): Boolean =
        simple && passed && !started && route(sdkInt) == Route.DOWNLOADS

    /** Nom affiché dans Téléchargements : le nom assaini par le cœur, tel quel (le système ajoute « (1) » en cas de doublon). */
    fun displayName(safeName: String): String = safeName.trim().ifEmpty { FALLBACK_NAME }

    /**
     * Extension en minuscules (sans le point) : après le dernier point, ni en tête du nom ni en
     * fin, lettres et chiffres seulement, au plus [MAX_EXTENSION] caractères ; null sinon.
     */
    fun extension(name: String): String? {
        val dot = name.lastIndexOf('.')
        if (dot <= 0 || dot == name.length - 1) return null
        val ext = name.substring(dot + 1)
        if (ext.length > MAX_EXTENSION || !ext.all { it.isLetterOrDigit() && it.code < 128 }) return null
        return ext.lowercase(Locale.ROOT)
    }

    /**
     * Type du fichier déduit de l'extension par [lookup] (table du système à l'exécution) ;
     * [DEFAULT_MIME] si l'extension est absente, inconnue ou si la réponse n'a pas la forme
     * « famille/sous-type ».
     */
    fun mimeType(name: String, lookup: (String) -> String?): String {
        val ext = extension(name) ?: return DEFAULT_MIME
        val m = lookup(ext)?.trim()?.lowercase(Locale.ROOT) ?: return DEFAULT_MIME
        val ok = Regex("[a-z0-9][a-z0-9.+_-]*/[a-z0-9][a-z0-9.+_-]*").matches(m)
        return if (ok) m else DEFAULT_MIME
    }

    /** Le système a donné un autre nom (doublon dans Téléchargements). */
    fun renamed(wanted: String, given: String): Boolean = wanted != given

    enum class Failure {
        /** Place insuffisante sur le téléphone. */
        NO_SPACE,

        /** La copie relue ne correspond pas au fichier reçu (elle a été retirée). */
        MISMATCH,

        /** Autre refus du système. */
        OTHER,
    }

    /** Cause d'un échec de copie, d'après le message de l'exception (ENOSPC). */
    fun failureOf(message: String?): Failure {
        val m = message?.lowercase(Locale.ROOT) ?: return Failure.OTHER
        return if ("enospc" in m || "no space" in m || "not enough space" in m || "insufficient" in m) Failure.NO_SPACE else Failure.OTHER
    }

    /** Message d'échec en langage courant (le fichier reçu reste toujours dans l'application). */
    fun failureText(f: Failure): String = when (f) {
        Failure.NO_SPACE -> PlainText.RX_DOWNLOADS_NO_SPACE
        Failure.MISMATCH, Failure.OTHER -> PlainText.RX_DOWNLOADS_FAILED
    }

    /**
     * Pourcentage d'une copie en deux temps (écriture, puis relecture de vérification), jamais
     * 100 avant la fin : [phase] « copie » compte pour la première moitié, « relecture » pour la
     * seconde.
     */
    fun percent(phase: String, done: Long, total: Long): Int {
        if (total <= 0) return 0
        val part = (done.coerceIn(0, total).toDouble() / total) * 50.0
        val p = if (phase == "relecture") 50.0 + part else part
        return p.toInt().coerceIn(0, 99)
    }

    /**
     * Session privée à supprimer après la copie : seulement dans le parcours simple et seulement
     * si la copie est vérifiée (relue, empreinte égale à celle annoncée).
     */
    fun dropPrivateCopy(simple: Boolean, verified: Boolean): Boolean = simple && verified

    /**
     * Suppression différée d'une session marquée par [dropPrivateCopy] : seulement si elle est
     * finalisée (ou déjà absente). Une session du même fichier encore incomplète (reçue de
     * nouveau après la copie, puis interrompue) est gardée pour sa reprise.
     */
    fun purgeAllowed(exists: Boolean, finalized: Boolean): Boolean = !exists || finalized
}
