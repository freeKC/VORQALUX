package com.vorqalux.receiver.tx

import com.vorqalux.receiver.start.PlainText
import java.io.IOException
import java.util.concurrent.CancellationException

/**
 * Partage reçu d'une autre application (« Partager », VORQALUX) : règles pures, testées en JVM
 * (ShareFlowTest). L'activité relais [ShareActivity] (exportée) ne fait que lire l'intention avec
 * ces règles et lancer le parcours d'émission simple ; aucune émission ne démarre sans l'accord
 * donné à l'avertissement de scintillement (voir [ZeroTap]).
 */
object ShareFlow {
    const val ACTION_SEND = "android.intent.action.SEND"

    /**
     * Texte partagé seul : au plus 200 000 caractères (refusé au-delà, jamais tronqué) ; il est
     * transmis à l'écran Envoyer dans l'intention, dont la taille est bornée par le système.
     */
    const val MAX_TEXT_CHARS = 200_000

    /** Sujet traité comme vide (nom de secours d'avant IND-I2-26, valeur fixe et non traduite). */
    private const val LEGACY_EMPTY_NAME = "fichier"

    /** Nom du fichier texte par défaut (« partage.txt », dans les deux langues : [PlainText.SHARED_TEXT_FILE_NAME]). */
    val DEFAULT_TEXT_NAME: String get() = PlainText.SHARED_TEXT_FILE_NAME

    sealed interface Request {
        /** Fichier désigné par une URI `content` (permission de lecture donnée par l'intention). */
        data object Stream : Request

        /** URI `file` : acceptée seulement si le fichier est lisible sans permission ([fileAllowed]). */
        data object FileStream : Request

        /** Texte seul, émis comme un petit fichier texte UTF-8 nommé [name]. */
        data class Text(val name: String, val text: String) : Request

        /** Refus motivé ([reason] : code court, détail technique). */
        data class Refused(val reason: String) : Request
    }

    const val REFUSED_ACTION = "action autre que SEND"
    const val REFUSED_EMPTY = "partage vide (ni fichier ni texte)"
    const val REFUSED_SCHEME = "schéma d'URI refusé"
    const val REFUSED_TEXT_TOO_LONG = "texte trop long"
    const val REFUSED_UNREADABLE = "fichier partagé illisible"

    /**
     * Analyse de l'intention : [action], schéma de l'URI de `EXTRA_STREAM` ([streamScheme], null
     * sans flux), `EXTRA_TEXT` ([text]) et `EXTRA_SUBJECT` ([subject]). Le flux passe avant le
     * texte (un partage de fichier porte souvent un texte d'accompagnement).
     */
    fun classify(action: String?, streamScheme: String?, text: CharSequence?, subject: CharSequence?): Request {
        if (action != ACTION_SEND) return Request.Refused(REFUSED_ACTION)
        if (streamScheme != null) {
            return when (streamScheme.lowercase()) {
                "content" -> Request.Stream
                "file" -> Request.FileStream
                else -> Request.Refused("$REFUSED_SCHEME : $streamScheme")
            }
        }
        val t = text?.toString()
        if (t.isNullOrBlank()) return Request.Refused(REFUSED_EMPTY)
        if (t.length > MAX_TEXT_CHARS) return Request.Refused(REFUSED_TEXT_TOO_LONG)
        return Request.Text(textFileName(subject?.toString()), t)
    }

    /**
     * Nom du fichier texte : d'après le sujet (assaini, « .txt » ajouté), sinon [DEFAULT_TEXT_NAME].
     * Sujet vide après assainissement, ou égal à « fichier » (ancien nom de secours, gardé tel quel
     * et non traduit pour que le français ne change pas) : [DEFAULT_TEXT_NAME], dans les deux langues.
     */
    fun textFileName(subject: String?): String {
        if (subject.isNullOrBlank()) return DEFAULT_TEXT_NAME
        val base = TxFlow.safeNameOrNull(subject.replace('\n', ' ').replace('\r', ' '))?.take(150) ?: return DEFAULT_TEXT_NAME
        if (base == LEGACY_EMPTY_NAME) return DEFAULT_TEXT_NAME
        return if (base.lowercase().endsWith(".txt")) base else "$base.txt"
    }

    /**
     * URI `file` : acceptée seulement si le fichier est lisible ([canRead]), SOUS le stockage
     * partagé ([sharedRoot], chemin canonique, par exemple /storage/emulated/0) et hors de ses
     * dossiers d'applications (`Android/data`, `Android/obb`) : jamais un fichier privé de
     * l'application (fichier reçu, journal), ni /proc, ni un descripteur ouvert.
     */
    fun fileAllowed(canonicalPath: String, sharedRoot: String?, canRead: Boolean): Boolean {
        if (!canRead || sharedRoot.isNullOrBlank()) return false
        val p = canonicalPath.trimEnd('/')
        val root = sharedRoot.trimEnd('/')
        if (!p.startsWith("$root/")) return false
        val rel = p.removePrefix("$root/")
        return !(rel == "Android" || rel.startsWith("Android/data") || rel.startsWith("Android/obb") || rel.split('/').any { it == ".." })
    }

    /**
     * Ouvre l'écran Envoyer par [launch] pour le partage [request] ; si le système refuse ce
     * lancement, [refuse] reçoit le motif ([launchRefusal]) et l'ouvre sur l'écran de refus. Le refus attendu est `SecurityException` (droit de
     * lecture de l'URI non détenu, donc impossible à transmettre) ; toute `RuntimeException` est
     * prise, parce que l'intention reçue vient d'une autre application et qu'elle peut faire échouer
     * le lancement autrement (URI démesurée). Un échec de [refuse] n'est pas masqué.
     */
    inline fun forward(request: Request, launch: () -> Unit, refuse: (reason: String) -> Unit) {
        val error = try {
            launch()
            null
        } catch (e: RuntimeException) {
            e
        }
        if (error != null) refuse(launchRefusal(request, error))
    }

    /**
     * Motif d'un lancement refusé. Un texte seul ne porte aucune URI : seule sa taille, bornée par le
     * système, peut faire échouer le lancement, et le conseil ne doit pas parler d'un fichier illisible.
     */
    fun launchRefusal(request: Request, e: Throwable): String =
        if (request is Request.Text) "$REFUSED_TEXT_TOO_LONG (${detail(e)})" else unreadable(e)

    /** Motif de refus d'un partage illisible, avec le détail technique (borné) de [e]. */
    fun unreadable(e: Throwable): String = "$REFUSED_UNREADABLE (${detail(e)})"

    private fun detail(e: Throwable): String = e.javaClass.simpleName + e.message?.let { " : " + it.take(MAX_DETAIL_CHARS) }.orEmpty()

    /** Longueur gardée du message d'une exception, qui peut venir d'une autre application. */
    private const val MAX_DETAIL_CHARS = 300

    /** La SOURCE n'a pas pu être lue (nom, taille, ouverture, lecture), par opposition à la copie privée. */
    class SourceUnreadable(override val cause: Exception) : IOException(cause.message, cause)

    /** Exécute [block], une lecture de la source ; son échec devient [SourceUnreadable] (l'annulation passe telle quelle). */
    inline fun <T> readingSource(block: () -> T): T = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        throw SourceUnreadable(e)
    }

    /**
     * Message de l'écran Envoyer quand la copie du fichier échoue. Fichier reçu par un partage
     * ([shared]) dont la source est illisible (droit absent ou retiré entre le partage et la
     * lecture, fichier disparu) : même refus que les autres partages illisibles. Sinon (fichier du
     * sélecteur, place insuffisante, écriture de la copie) : message de la copie.
     */
    fun copyFailure(shared: Boolean, e: Exception): String {
        val origin = (e as? SourceUnreadable)?.cause
        if (shared && origin != null) return SendViewModel.SHARE_PREFIX + unreadable(origin)
        val shown = origin ?: e
        return "${SendTroubles.COPY_FAILED} : ${shown.message ?: shown.javaClass.simpleName}"
    }

    /** Ce qu'il faut faire d'un nouveau partage selon la phase de l'écran Envoyer. */
    enum class WhileBusy {
        /** Rien en cours (choix du fichier, fin) : le partage remplace tout de suite. */
        START,

        /** Préparation, fichier prêt, compte à rebours ou émission : question d'abord. */
        ASK,
    }

    fun whileBusy(phase: SendPhase): WhileBusy = when (phase) {
        SendPhase.IDLE, SendPhase.DONE, SendPhase.FAILED -> WhileBusy.START
        else -> WhileBusy.ASK
    }
}
