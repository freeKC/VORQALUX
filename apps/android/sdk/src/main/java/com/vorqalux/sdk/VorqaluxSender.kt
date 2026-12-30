package com.vorqalux.sdk

import com.vorqalux.sdk.internal.TxNative
import java.io.File
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicLong

/**
 * Émission d'un fichier (profil FF1, EXPÉRIMENTAL) au-dessus de la bibliothèque native
 * `vorqalux_tx`, modèle « tiré » par l'hôte : à chaque rafraîchissement, [stage] écrit l'état
 * suivant dans un tampon (fil de travail), [commit] le rend montrable une fois copié, [onVsync]
 * (instant de la synchronisation verticale, horloge monotone de l'hôte) dit s'il faut l'afficher.
 * [halt] arrête TOUT DE SUITE, depuis n'importe quel fil, et ne lève jamais. L'émetteur est
 * aveugle : aucune information ne revient du récepteur.
 *
 * Fils : toutes les méthodes sont sûres entre fils ; deux [stage] d'un même émetteur sont
 * sérialisés ; [prepareFile], [prepareBytes], [start], [finishJson] et [close] sont BLOQUANTES
 * (jamais sur le fil d'interface) ; [onVsync] et [commit] sont courtes (fil d'affichage) ;
 * [halt] est permise partout, même pendant un [stage] ou en concurrence avec [close].
 *
 * Fermeture : [close] (ou `use { … }`) ; un émetteur oublié est arrêté et fermé quand il est
 * récupéré (secours seulement).
 */
class VorqaluxSender private constructor(handle: Long) : AutoCloseable {
    /**
     * Zone d'émission dont dispose l'hôte (pixels PHYSIQUES, habillage déjà déduit). Un réglage facultatif est
     * une propriété (`Surface(l, h, hz).apply { label = "…" }`), pour en ajouter sans changer l'interface binaire.
     */
    class Surface(
        val width: Int,
        val height: Int,
        /** Cadence MESURÉE des rafraîchissements (Hz). */
        val refreshHz: Double,
    ) {
        /** Fréquence du mode d'affichage relu (Hz), 0 = inconnue. */
        var modeHz: Double = 0.0
        var label: String = ""
    }

    /** Fichier préparé. */
    class PreparedFile internal constructor(
        val fileSize: Long,
        val chunkCount: Int,
        val prepareMs: Long,
        val fileSha256: ByteArray,
        /** Identifiant du manifeste, celui que le récepteur verra. */
        val sessionId: ByteArray,
    )

    /** Avancement d'une préparation ([prepareProgress]). */
    class PrepareProgress internal constructor(
        /** Octets lus. */
        val readBytes: Long,
        /** Octets à lire. */
        val totalBytes: Long,
    )

    /** Trame décidée pour la zone : dessiner [frameWidth] × [frameHeight] au coin ([originX], [originY]). */
    class FrameLayout internal constructor(
        val frameWidth: Int,
        val frameHeight: Int,
        val originX: Int,
        val originY: Int,
        /** Rafraîchissements par état. */
        val hold: Int,
        val module: Int,
    )

    /** Disposition du tampon de l'hôte. */
    enum class BufferFormat(internal val code: Int) {
        /** Un octet de luminance par pixel. */
        Y8(1),

        /** R, V, B, A (`Bitmap.Config.ARGB_8888`) : (l, l, l, 255). */
        RGBA8(7),
    }

    /** Issue de [stage] : seul [STAGED] a écrit le tampon. */
    enum class StageOutcome { NOT_READY, STAGED, ENDED, STOPPED, BUSY, UNKNOWN }

    /** Décision de [onVsync]. */
    enum class VsyncAction { KEEP, SHOW, FINISHED, STOPPED, UNDERFLOW, NOT_STARTED, UNKNOWN }

    private val handle = AtomicLong(handle)

    init {
        val holder = this.handle
        NativeCleaner.register(this) {
            val h = holder.getAndSet(0)
            if (h > 0) {
                TxNative.nativeHalt(h)
                TxNative.nativeDestroy(h)
            }
        }
    }

    companion object {
        @JvmStatic
        @Throws(VorqaluxException::class)
        fun create(): VorqaluxSender {
            Vorqalux.loadTx()
            val h = TxNative.nativeCreate()
            if (h <= 0) throw Vorqalux.txError(h.toInt())
            return VorqaluxSender(h)
        }

        /**
         * Ancre l'horloge de la bibliothèque sur celle de l'hôte (`System.nanoTime()` sous
         * Android), une fois par processus, AVANT la première émission : vrai si l'ancre est posée,
         * faux si elle l'était déjà (les journaux restent alors dans la première base).
         */
        @JvmStatic
        @Throws(VorqaluxException::class)
        fun setClockAnchor(hostNowNs: Long): Boolean {
            Vorqalux.loadTx()
            return ensure(TxNative.nativeSetClockAnchor(hostNowNs)) == VqStatus.OK
        }

        /** Trame qui serait émise dans [surface], sans émission (JSON : `ok`, `error`, `fit`). */
        @JvmStatic
        @Throws(VorqaluxException::class)
        fun preview(settingsJson: String?, surface: Surface): String {
            Vorqalux.loadTx()
            return TxNative.nativePreviewJson(settingsJson, surface.width, surface.height, surface.refreshHz, surface.modeHz, surface.label)
                ?: throw Vorqalux.txError()
        }

        internal fun ensure(code: Int): Int {
            if (code < 0) throw Vorqalux.txError(code)
            return code
        }
    }

    private fun h(): Long = handle.get()

    /** Poignée native (essais du module seulement). */
    @JvmSynthetic
    internal fun handleForTests(): Long = h()

    private fun prepared(n: LongArray, sha: ByteArray, id: ByteArray) = PreparedFile(n[0], n[1].toInt(), n[2], sha, id)

    /** Prépare un fichier (BLOQUANT). Le fichier ne doit plus changer pendant l'émission. */
    @Throws(VorqaluxException::class)
    fun prepareFile(file: File): PreparedFile {
        val n = LongArray(3)
        val sha = ByteArray(32)
        val id = ByteArray(32)
        ensure(TxNative.nativePrepareFile(h(), file.path, n, sha, id))
        return prepared(n, sha, id)
    }

    /** Prépare des octets en mémoire (copiés), annoncés sous [name]. */
    @Throws(VorqaluxException::class)
    fun prepareBytes(name: String, data: ByteArray): PreparedFile {
        val n = LongArray(3)
        val sha = ByteArray(32)
        val id = ByteArray(32)
        ensure(TxNative.nativePrepareBytes(h(), name, data, n, sha, id))
        return prepared(n, sha, id)
    }

    /** Avancement de la préparation (depuis un autre fil). */
    @Throws(VorqaluxException::class)
    fun prepareProgress(): PrepareProgress {
        val v = LongArray(2)
        ensure(TxNative.nativePrepareProgress(h(), v))
        return PrepareProgress(v[0], v[1])
    }

    /** Annule la préparation en cours (depuis un autre fil). */
    @Throws(VorqaluxException::class)
    fun cancel() {
        ensure(TxNative.nativeCancel(h()))
    }

    /** Démarre l'émission dans [surface] ; [txlog] : journal d'émission local facultatif. */
    @JvmOverloads
    @Throws(VorqaluxException::class)
    fun start(settingsJson: String?, surface: Surface, txlog: File? = null): FrameLayout {
        val v = LongArray(6)
        ensure(TxNative.nativeStart(h(), settingsJson, surface.width, surface.height, surface.refreshHz, surface.modeHz, surface.label, txlog?.path, v))
        return FrameLayout(v[0].toInt(), v[1].toInt(), v[2].toInt(), v[3].toInt(), v[4].toInt(), v[5].toInt())
    }

    /** Réponse complète du démarrage (JSON). */
    @Throws(VorqaluxException::class)
    fun startJson(): String = TxNative.nativeStartJson(h()) ?: throw Vorqalux.txError()

    /**
     * Écrit l'état suivant dans [dst] sans le rendre montrable ; [timeoutMs] > 0 : attente bornée
     * d'un état. [dst] : ByteBuffer DIRECT et inscriptible (sinon [VorqaluxException]
     * `E_INVALID_ARGUMENT`, rien n'est écrit) ; l'état est écrit à partir de `position`, dans les
     * `remaining()` octets (au moins largeur × hauteur × octets par pixel), sans changer
     * `position` ni `limit`, et seulement si l'issue est [StageOutcome.STAGED]. L'hôte ne touche
     * pas à [dst] pendant l'appel.
     */
    @JvmOverloads
    @Throws(VorqaluxException::class)
    fun stage(dst: ByteBuffer, format: BufferFormat = BufferFormat.Y8, timeoutMs: Int = 0): StageOutcome {
        if (!dst.isDirect || dst.isReadOnly) {
            throw VorqaluxException(VqStatus.E_INVALID_ARGUMENT, "dst : ByteBuffer direct et inscriptible attendu")
        }
        return when (ensure(TxNative.nativeStage(h(), dst.slice(), format.code, timeoutMs))) {
            0 -> StageOutcome.NOT_READY
            1 -> StageOutcome.STAGED
            2 -> StageOutcome.ENDED
            3 -> StageOutcome.STOPPED
            4 -> StageOutcome.BUSY
            else -> StageOutcome.UNKNOWN
        }
    }

    /** L'image écrite par [stage] est copiée chez l'hôte : elle devient montrable. */
    @Throws(VorqaluxException::class)
    fun commit(): Boolean = ensure(TxNative.nativeCommit(h())) == 1

    /** Un rafraîchissement, synchronisation verticale à [frameTimeNanos]. */
    @Throws(VorqaluxException::class)
    fun onVsync(frameTimeNanos: Long): VsyncAction =
        when (ensure(TxNative.nativeOnVsync(h(), frameTimeNanos))) {
            0 -> VsyncAction.KEEP
            1 -> VsyncAction.SHOW
            2 -> VsyncAction.FINISHED
            3 -> VsyncAction.STOPPED
            4 -> VsyncAction.UNDERFLOW
            5 -> VsyncAction.NOT_STARTED
            else -> VsyncAction.UNKNOWN
        }

    /**
     * Arrêt IMMÉDIAT et définitif, depuis n'importe quel fil ; ne lève JAMAIS (après [close], ou en
     * concurrence avec lui, l'émetteur est déjà arrêté : rien à faire).
     */
    fun halt() {
        val h = h()
        if (h > 0) TxNative.nativeHalt(h)
    }

    /** Arrête, attend la fin du pré-calcul et rend le bilan JSON (BLOQUANT ; idempotent). */
    @JvmOverloads
    @Throws(VorqaluxException::class)
    fun finishJson(stoppedBy: String = ""): String = TxNative.nativeFinishJson(h(), stoppedBy) ?: throw Vorqalux.txError()

    /** Fermeture (BLOQUANTE) : arrêt, fin du pré-calcul, journal fermé ; idempotente. */
    @Throws(VorqaluxException::class)
    override fun close() {
        val h = handle.getAndSet(0)
        if (h > 0) ensure(TxNative.nativeDestroy(h))
    }
}
