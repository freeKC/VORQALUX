package com.vorqalux.sdk

import com.vorqalux.sdk.internal.JsonStrings
import com.vorqalux.sdk.internal.RxNative

/**
 * Sens d'un fichier reçu et VÉRIFIÉ : fichier ordinaire, petit texte ou lien unique
 * (`docs/adr/0019-textes-et-liens-partages.md`). Rendu par [VorqaluxReceiver.deliveredContent], ou par
 * [classify] pour un nom et des octets que l'application a déjà.
 *
 * La règle est celle du moteur (`vqrx_classify_delivered` de l'interface C), jamais recopiée ici :
 * nom terminé par `.txt`, au plus 64 Kio, UTF-8 valide ; lien si ce texte, blancs de tête et de fin
 * retirés, n'est qu'une adresse `http` ou `https` admise. Ses seuils peuvent être révisés.
 *
 * Elle CLASSE, rien de plus : le SDK n'ouvre aucun lien, ne copie rien, ne touche pas au réseau, et
 * le fichier publié reste tel quel. Rien ne dit qui a émis : n'importe quel écran devant la caméra
 * peut en être la source.
 *
 * Type OUVERT : une version suivante peut ajouter un genre. Garder une branche `else` dans un `when`, et y
 * traiter le contenu comme un fichier. Seul le SDK en crée.
 */
abstract class DeliveredContent private constructor() {
    /** Fichier ordinaire, ou contenu que cette version du SDK ne connaît pas. */
    object File : DeliveredContent() {
        override fun toString() = "File"
    }

    /** Petit texte. */
    class Text internal constructor(
        /** Texte reçu tel quel (marque d'ordre des octets retirée) : à copier ou à partager. */
        val text: String,
        /**
         * Rendu à MONTRER : caractères de contrôle, invisibles et de sens d'écriture remplacés par
         * U+FFFD. Peut être vide ou fait de blancs, et compter 65 536 caractères : à borner à l'écran.
         */
        val display: String,
    ) : DeliveredContent()

    /**
     * Une seule adresse `http` ou `https`, conforme à la grammaire de la règle : ce n'est PAS un avis
     * sur la sûreté du site. L'application montre [host] et [url], et n'ouvre l'adresse que sur un geste
     * de la personne, après [recheckLink].
     */
    class Link internal constructor(
        /** Adresse complète, à montrer puis à ouvrir ; casse reçue gardée. */
        val url: String,
        /** Hôte, sans le port, en minuscules ASCII : à montrer seul sur sa ligne. */
        val host: String,
    ) : DeliveredContent()

    companion object {
        /** Octets du début d'un fichier qui suffisent à [classify] : la borne d'un texte (64 Kio) plus un. */
        val HEAD_BYTES: Int
            @JvmStatic get() = 65_537

        private const val SCHEMA = "vorqalux-delivered-1"

        /**
         * Sens du fichier [name] (nom assaini, celui du fichier publié) dont [head] est le contenu
         * entier, ou au moins ses [HEAD_BYTES] premiers octets. À n'appeler que pour un fichier reçu et
         * vérifié. Courte : au plus 64 Kio sont examinés.
         */
        @JvmStatic
        @Throws(VorqaluxException::class)
        fun classify(name: String, head: ByteArray): DeliveredContent {
            Vorqalux.loadRx()
            return parse(RxNative.nativeClassifyDelivered(name, head) ?: throw Vorqalux.rxError())
        }

        /**
         * À appeler DANS le geste « ouvrir », sur l'adresse montrée : rend le lien si la règle l'admet
         * encore et rend la même adresse, au caractère près ; sinon `null`, et rien n'est à ouvrir.
         * N'ouvrir que [Link.url] du résultat, si son [Link.host] est l'hôte montré. N'ouvre rien.
         */
        @JvmStatic
        @Throws(VorqaluxException::class)
        fun recheckLink(url: String): Link? =
            (classify("lien.txt", url.toByteArray(Charsets.UTF_8)) as? Link)?.takeIf { it.url == url }

        /** Réponse native lue avec prudence : tout ce qui n'est pas un texte ou un lien complet vaut [File]. */
        @JvmSynthetic
        internal fun parse(json: String): DeliveredContent {
            val f = JsonStrings.of(json) ?: return File
            if (f["schema"] != SCHEMA) return File
            return when (f["kind"]) {
                "text" -> Text(f["text"] ?: return File, f["display"] ?: return File)
                "link" -> {
                    val url = f["url"]
                    val host = f["host"]
                    if (url.isNullOrEmpty() || host.isNullOrEmpty()) File else Link(url, host)
                }
                else -> File
            }
        }
    }
}
