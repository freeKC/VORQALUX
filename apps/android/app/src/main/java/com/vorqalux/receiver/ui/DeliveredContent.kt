package com.vorqalux.receiver.ui

import com.vorqalux.receiver.start.PlainText
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.io.File
import java.io.InputStream

/**
 * Sens du fichier reçu, complet et vérifié (ADR 0019, `IND-I2-20`) : fichier ordinaire, petit
 * texte ou lien. Valeur rendue par le cœur ([DeliveredContent.parse] de la réponse de
 * `NativeCore.nativeClassifyDelivered`) ; l'application n'a aucune règle de reconnaissance à
 * elle.
 */
sealed interface Delivered {
    /** Fichier ordinaire : écran de fin habituel. */
    data object File : Delivered

    /**
     * Petit texte : [display] est le rendu du cœur à MONTRER (caractères invisibles et de sens
     * d'écriture rendus visibles) ; [text] est le texte reçu, copié ou partagé tel quel, jamais
     * montré.
     */
    data class Text(val text: String, val display: String) : Delivered

    /**
     * Une seule adresse `http` ou `https` : [url] est l'adresse rendue par le cœur, montrée en
     * entier puis ouverte sur un geste seulement ; [host] est montré seul sur sa ligne.
     */
    data class Link(val url: String, val host: String) : Delivered
}

/**
 * Lecture de la réponse du cœur et garde de l'ouverture d'un lien (fonctions pures, testées en
 * JVM : DeliveredContentTest). Le classificateur est passé en paramètre
 * (`NativeCore::nativeClassifyDelivered` dans l'application) : les essais JVM lui substituent les
 * réponses réelles écrites par `crates/ffi/tests/delivered.rs`.
 */
object DeliveredContent {
    /** Schéma du JSON du cœur (`vorqalux_rx::delivered::DELIVERED_JSON_SCHEMA`). */
    const val SCHEMA = "vorqalux-delivered-1"

    /**
     * Octets du fichier passés au cœur au plus : 64 Kio + 1. Ce n'est pas la règle (le cœur
     * décide seul, et répond « fichier » au-delà de sa borne de 64 Kio) : un octet de plus que
     * cette borne suffit pour qu'il le constate, sans lire tout un gros fichier.
     */
    const val READ_MAX = 64 * 1024 + 1

    /** Nom donné au cœur pour revalider une adresse : un texte, comme le fichier reçu. */
    const val RECHECK_NAME = "lien.txt"

    /**
     * Règle d'écran (ADR 0019, réalisation Android) : au plus [DISPLAY_MAX] caractères du rendu
     * du cœur sont MONTRÉS ; « Copier » et « Partager » portent toujours le texte entier. Mesure
     * (émulateur Android 15 x86_64, 64 Kio sans espace) : tas natif au plus 286 Mio sans borne,
     * 15 Mio avec celle-ci ; voir l'ADR, section de réalisation Android.
     */
    const val DISPLAY_MAX = 8_192

    private val json = Json { ignoreUnknownKeys = true }

    /**
     * Réponse du cœur lue avec prudence : tout ce qui n'est pas un texte ou un lien complet et du
     * bon schéma (JSON illisible, autre schéma, `kind` inconnu, champ manquant ou vide, adresse
     * ou hôte vides) vaut [Delivered.File], c'est-à-dire l'écran de fin habituel.
     */
    fun parse(text: String): Delivered {
        val o = try {
            json.parseToJsonElement(text) as? JsonObject
        } catch (e: Exception) {
            null
        } ?: return Delivered.File
        fun str(key: String): String? = (o[key] as? JsonPrimitive)?.takeIf { it.isString }?.content
        if (str("schema") != SCHEMA) return Delivered.File
        return when (str("kind")) {
            "text" -> {
                val t = str("text")
                val d = str("display")
                if (t == null || d == null) Delivered.File else Delivered.Text(t, d)
            }
            "link" -> {
                val url = str("url")
                val host = str("host")
                if (url.isNullOrEmpty() || host.isNullOrEmpty()) Delivered.File else Delivered.Link(url, host)
            }
            else -> Delivered.File
        }
    }

    /**
     * Reconnaissance par le cœur ([core] : `NativeCore::nativeClassifyDelivered`) ; toute
     * erreur (bibliothèque sans la fonction, exception) vaut [Delivered.File].
     */
    fun classify(name: String, head: ByteArray, core: (String, ByteArray) -> String): Delivered =
        try {
            parse(core(name, head))
        } catch (e: Throwable) {
            Delivered.File
        }

    /** Début d'un flux : au plus [max] octets (tout le flux s'il est plus court). */
    fun readHead(input: InputStream, max: Int = READ_MAX): ByteArray {
        val buf = ByteArray(max)
        var n = 0
        while (n < max) {
            val r = input.read(buf, n, max - n)
            if (r < 0) break
            n += r
        }
        return buf.copyOf(n)
    }

    /**
     * Reconnaissance du fichier reçu [file] (nom assaini [name]) : lecture de son début, puis
     * [core]. Fichier illisible : [Delivered.File]. Appeler hors du fil principal.
     */
    fun classifyFile(name: String, file: File, core: (String, ByteArray) -> String): Delivered {
        val head = try {
            file.inputStream().use { readHead(it) }
        } catch (e: Exception) {
            return Delivered.File
        }
        return classify(name, head, core)
    }

    /**
     * Sens du fichier final d'une réception : texte ou lien SEULEMENT si le SHA-256 relu est égal
     * au manifeste ([passed]) et si le fichier est connu ([name], [file]) ; sinon
     * [Delivered.File], sans lire le fichier ni appeler le cœur.
     */
    fun forFinal(passed: Boolean, name: String?, file: File?, core: (String, ByteArray) -> String): Delivered {
        if (!passed || name == null || file == null) return Delivered.File
        return classifyFile(name, file, core)
    }

    /**
     * Garde du geste « Ouvrir le lien », à appeler DANS le gestionnaire du bouton : l'adresse
     * montrée [shown] est rendue au cœur ([core]), et seule l'adresse qu'il rend part dans
     * [launch], si c'est un lien, si elle est identique à l'adresse montrée et si l'hôte qu'il
     * rend est identique à l'hôte montré. Rien n'est lancé sinon.
     *
     * @return l'adresse passée à [launch], ou null si rien n'a été lancé.
     */
    fun openLink(shown: Delivered.Link, core: (String, ByteArray) -> String, launch: (String) -> Unit): String? {
        val again = classify(RECHECK_NAME, shown.url.toByteArray(Charsets.UTF_8), core)
        if (again !is Delivered.Link || again.url != shown.url || again.host != shown.host) return null
        launch(again.url)
        return again.url
    }

    /**
     * Règle d'écran (ADR 0019, réalisation Android, pour tous les écrans) : un texte vide, ou fait
     * seulement de blancs (catégories Unicode Zs, Zl et Zp, et U+0009 à U+000D, U+001C à U+001F)
     * et des trois caractères de format que le rendu garde (U+200C, U+200D, U+00AD), n'a rien à
     * montrer : il est présenté comme un fichier ordinaire.
     */
    fun isBlankText(text: String): Boolean =
        text.all { it.isWhitespace() || it == '\u200C' || it == '\u200D' || it == '\u00AD' }

    /**
     * Partie MONTRÉE d'un rendu [display] : au plus [max] caractères, sans couper une paire de
     * substitution ; second membre vrai si le texte a été coupé.
     */
    fun shown(display: String, max: Int = DISPLAY_MAX): Pair<String, Boolean> {
        if (display.length <= max) return display to false
        var end = max.coerceAtLeast(0)
        if (end > 0 && Character.isHighSurrogate(display[end - 1])) end--
        return display.substring(0, end) to true
    }
}

/**
 * Effets du système de l'écran de fin d'un texte ou d'un lien, injectés dans l'écran
 * ([SystemGestures] dans l'application) : jamais appelés hors de [DeliveredTap.perform], lui-même
 * appelé seulement dans les `onClick` de [DeliveredBody].
 */
interface DeliveredGestures {
    /** Met [text] dans le presse-papiers ; false si le système refuse. */
    fun copy(text: String): Boolean

    /** Feuille de partage du système pour [text] ; false si elle n'a pas pu s'ouvrir. */
    fun share(text: String): Boolean

    /** Ouvre [url] (`ACTION_VIEW`, `BROWSABLE`) ; false si aucune application ne la prend. */
    fun open(url: String): Boolean
}

/** Bouton de l'écran de fin d'un texte ou d'un lien ; [primary] : bouton plein. */
enum class DeliveredAction(val primary: Boolean) {
    COPY_TEXT(true),
    SHARE_TEXT(false),
    OPEN_LINK(true),
    COPY_LINK(false),
    ;

    /** Libellé du bouton, lu à chaque affichage dans la langue de l'interface (jamais figé à l'initialisation). */
    val label: String
        get() = when (this) {
            COPY_TEXT -> PlainText.COPY
            SHARE_TEXT -> PlainText.SHARE
            OPEN_LINK -> PlainText.OPEN_LINK
            COPY_LINK -> PlainText.COPY_ADDRESS
        }
}

/** Suite d'un geste : copie faite, ou message à montrer. */
data class TapResult(val copied: Boolean = false, val problem: String? = null)

/** Boutons et gestes de l'écran de fin d'un texte ou d'un lien (fonctions pures, testées en JVM). */
object DeliveredTap {
    /** Boutons montrés, dans l'ordre ; aucun pour un fichier. */
    fun actions(d: Delivered): List<DeliveredAction> = when (d) {
        is Delivered.Text -> listOf(DeliveredAction.COPY_TEXT, DeliveredAction.SHARE_TEXT)
        is Delivered.Link -> listOf(DeliveredAction.OPEN_LINK, DeliveredAction.COPY_LINK)
        Delivered.File -> emptyList()
    }

    /**
     * Le geste [action] sur [d] : un seul appel à [gestures], avec le texte reçu tel quel ou
     * l'adresse rendue par le cœur ; « Ouvrir le lien » passe par [DeliveredContent.openLink]
     * (nouvelle validation par [core]). À n'appeler que dans le gestionnaire d'un bouton.
     */
    fun perform(action: DeliveredAction, d: Delivered, core: (String, ByteArray) -> String, gestures: DeliveredGestures): TapResult =
        when {
            action == DeliveredAction.COPY_TEXT && d is Delivered.Text ->
                if (gestures.copy(d.text)) TapResult(copied = true) else TapResult(problem = PlainText.RX_COPY_FAILED)
            action == DeliveredAction.SHARE_TEXT && d is Delivered.Text ->
                if (gestures.share(d.text)) TapResult() else TapResult(problem = PlainText.RX_SHARE_NONE)
            action == DeliveredAction.COPY_LINK && d is Delivered.Link ->
                if (gestures.copy(d.url)) TapResult(copied = true) else TapResult(problem = PlainText.RX_COPY_FAILED)
            action == DeliveredAction.OPEN_LINK && d is Delivered.Link -> {
                var opened = false
                val url = DeliveredContent.openLink(d, core) { opened = gestures.open(it) }
                when {
                    url == null -> TapResult(problem = PlainText.RX_LINK_REFUSED)
                    !opened -> TapResult(problem = PlainText.RX_LINK_OPEN_NONE)
                    else -> TapResult()
                }
            }
            else -> TapResult()
        }
}

/** Contenu de l'écran de fin d'un fichier reçu (fonction pure, testée en JVM). */
enum class DoneContent {
    /** Écran de fin habituel (fichier, ou texte et lien non reconnus). */
    FILE,

    /** « Texte reçu » : texte montré, « Copier », « Partager ». */
    TEXT,

    /** « Lien reçu » : hôte et adresse montrés, « Ouvrir le lien », « Copier ». */
    LINK,

    /** Fichier incomplet ou non vérifié : jamais de texte ni de lien. */
    NOT_VERIFIED;

    companion object {
        /**
         * Contenu montré : texte ou lien seulement pour un fichier reçu et vérifié
         * ([SimpleRxStage.RECEIVED], fichier final connu, SHA-256 relu égal au manifeste :
         * [passed]) ; un texte vide ou fait de blancs ([DeliveredContent.isBlankText]) est montré
         * comme un fichier.
         */
        fun of(stage: SimpleRxStage, hasFinalFile: Boolean, passed: Boolean, delivered: Delivered): DoneContent = when {
            stage != SimpleRxStage.RECEIVED || !hasFinalFile -> NOT_VERIFIED
            !passed -> FILE
            delivered is Delivered.Text && !DeliveredContent.isBlankText(delivered.text) -> TEXT
            delivered is Delivered.Link -> LINK
            else -> FILE
        }
    }
}
