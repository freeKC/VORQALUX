package com.vorqalux.sdk

import com.vorqalux.sdk.internal.RxNative
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicLong

/**
 * Réception d'un fichier (profil FF1, EXPÉRIMENTAL) au-dessus de la bibliothèque native
 * `vorqalux_rx`.
 *
 * Consentement : rien d'un fichier offert n'est écrit avant [confirm] (ou, avec
 * [Config.expectedSha256], pour le SEUL fichier de ce SHA-256) ; une session acceptée puis
 * interrompue est offerte de nouveau ([Offer.resumable]) et ne reprend qu'avec l'accord.
 *
 * Fils : toutes les méthodes sont sûres entre fils. [submitFrame] (fil caméra) n'attend jamais le
 * traitement ; [pendingOffer], [progress], [snapshotJson] sont courtes ; [pause], [complete],
 * [deliveredContent] (lecture du fichier) et [close] sont BLOQUANTES (jamais sur le fil d'interface). Après [close], [submitFrame] rend
 * [SubmitOutcome.CLOSED] (pas d'exception sur le fil caméra) ; les autres méthodes lèvent
 * [VorqaluxException] `E_INVALID_HANDLE`.
 *
 * Fermeture : [close] (ou `use { … }`) ; un récepteur oublié est fermé quand il est récupéré
 * (secours seulement : le magasin reste verrouillé jusque-là).
 */
class VorqaluxReceiver private constructor(handle: Long) : AutoCloseable {
    /** Réglages d'une réception. */
    class Config(
        /** OBLIGATOIRE (> 0) : par session, fichier offert et temporaires au plus (pas un plafond du magasin). */
        val diskBudgetBytes: Long,
        /** 0 : défaut du moteur (100 Gio). */
        val maxFileSizeBytes: Long = 0,
        /** Accord donné d'avance pour le seul fichier de ce SHA-256 (32 octets) ; `null` : accord manuel. */
        val expectedSha256: ByteArray? = null,
        /** Réglages avancés de la session rapide FF1 (JSON) ; clé inconnue ou réservée refusée. */
        val advancedJson: String? = null,
    )

    /** Fichier offert par l'émetteur, en attente d'accord. */
    class Offer(
        val sessionId: ByteArray,
        val fileSha256: ByteArray,
        val fileSize: Long,
        val chunkCount: Int,
        /** Nom assaini (jamais un chemin). */
        val name: String,
        /** Session persistée de ce magasin, interrompue : confirmer = la reprendre (jamais sans accord). */
        val resumable: Boolean,
    )

    /** Progression (valeurs du moteur ; aucune règle d'affichage). */
    class Progress(
        /**
         * État affiché (`VQRX_STATE_*` de `vorqalux.h`, énumération ouverte). 6
         * (`VQRX_STATE_COMPLETE`) : fichier reçu, SHA-256 égal au manifeste, publié.
         */
        val state: Int,
        val paused: Boolean,
        /** [complete] a été appelée, quelle qu'en soit l'issue : ne dit PAS que le fichier est reçu. */
        val finished: Boolean,
        val hasSession: Boolean,
        val chunkCount: Int,
        val chunksVerified: Int,
        val fileSize: Long,
        val verifiedBytes: Long,
        /** Symboles à réunir, bourrage connu du récepteur déduit (ABI 3.2) ; 0 sans session. */
        val symbolsNeeded: Long,
        /** Symboles utiles détenus. Égal à [symbolsNeeded] ne veut pas dire fichier reçu : voir [state]. */
        val symbolsUseful: Long,
        val framesSubmitted: Long,
        val framesAccepted: Long,
        val framesProcessed: Long,
    )

    /** Issue de [submitFrame] (les erreurs d'argument sont des [VorqaluxException]). */
    enum class SubmitOutcome {
        /** Copiée et mise en file. */
        ACCEPTED,

        /** Ignorée sans copie (source en veille). */
        SKIPPED,

        /** File pleine : image perdue, comptée (non fatal). */
        DROPPED_QUEUE_FULL,

        /** Réception en pause : image refusée, comptée. */
        PAUSED,

        /** Récepteur fermé ou finalisé : image refusée. */
        CLOSED,

        /** Information que cette version du SDK ne connaît pas (bibliothèque plus récente). */
        UNKNOWN,
    }

    /** Résultat de la finalisation. */
    class Completion(
        /** `VQRX_RESULT_*` de `vorqalux.h` : 1 = reçu et vérifié (énumération ouverte). */
        val status: Int,
        val fileSize: Long,
        /** SHA-256 relu sur disque (fichier publié), sinon zéros. */
        val sha256: ByteArray,
        val sessionId: ByteArray,
    ) {
        /** Fichier publié, SHA-256 relu égal au manifeste. */
        val passed: Boolean get() = status == RESULT_PASS

        companion object {
            const val RESULT_PASS = 1
        }
    }

    private val handle = AtomicLong(handle)

    init {
        val holder = this.handle
        NativeCleaner.register(this) {
            val h = holder.getAndSet(0)
            if (h > 0) RxNative.nativeDestroy(h)
        }
    }

    companion object {
        /** Ouvre le magasin [storageDir] (créé au besoin ; un seul récepteur à la fois). */
        @JvmStatic
        @Throws(VorqaluxException::class)
        fun open(storageDir: File, config: Config): VorqaluxReceiver {
            Vorqalux.loadRx()
            val consent = if (config.expectedSha256 != null) 1 else 0
            val h = RxNative.nativeOpen(
                storageDir.path,
                consent,
                config.diskBudgetBytes,
                config.maxFileSizeBytes,
                config.expectedSha256,
                config.advancedJson,
            )
            if (h <= 0) throw Vorqalux.rxError(h.toInt())
            return VorqaluxReceiver(h)
        }

        /** Sessions persistées d'un magasin (JSON), sans récepteur ouvert. */
        @JvmStatic
        @Throws(VorqaluxException::class)
        fun sessionsJson(storageDir: File): String {
            Vorqalux.loadRx()
            return RxNative.nativeSessionsJson(storageDir.path) ?: throw Vorqalux.rxError()
        }

        /** Supprime une session persistée (refusé si le magasin est ouvert). */
        @JvmStatic
        @Throws(VorqaluxException::class)
        fun deleteSession(storageDir: File, sessionId: ByteArray) {
            Vorqalux.loadRx()
            ensure(RxNative.nativeDeleteSession(storageDir.path, sessionId))
        }

        internal fun ensure(code: Int): Int {
            if (code < 0) throw Vorqalux.rxError(code)
            return code
        }
    }

    private fun h(): Long = handle.get()

    /**
     * Soumet le plan Y d'une image (ByteBuffer DIRECT, lu à partir de `position` pendant l'appel
     * seulement : l'image peut être fermée au retour). [timestampNs] : horodatage du capteur ;
     * [frameNumber] : numéro d'image de la caméra.
     */
    @Throws(VorqaluxException::class)
    fun submitFrame(
        plane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        timestampNs: Long? = null,
        frameNumber: Long? = null,
    ): SubmitOutcome {
        if (!plane.isDirect) {
            throw VorqaluxException(VqStatus.E_INVALID_ARGUMENT, "plane : ByteBuffer direct attendu")
        }
        val present = (if (timestampNs != null) 1 else 0) or (if (frameNumber != null) 2 else 0)
        val s = RxNative.nativeSubmitFrame(h(), plane.slice(), width, height, rowStride, timestampNs ?: 0, frameNumber ?: 0, present)
        return when (s) {
            VqStatus.OK -> SubmitOutcome.ACCEPTED
            VqStatus.SKIPPED -> SubmitOutcome.SKIPPED
            VqStatus.E_QUEUE_FULL -> SubmitOutcome.DROPPED_QUEUE_FULL
            VqStatus.E_PAUSED -> SubmitOutcome.PAUSED
            VqStatus.E_CLOSED, VqStatus.E_INVALID_HANDLE -> SubmitOutcome.CLOSED
            else -> if (s < 0) throw Vorqalux.rxError(s) else SubmitOutcome.UNKNOWN
        }
    }

    /** Fichier offert en attente d'accord, ou `null`. */
    @Throws(VorqaluxException::class)
    fun pendingOffer(): Offer? {
        val id = ByteArray(32)
        val sha = ByteArray(32)
        val n = LongArray(3)
        val name = RxNative.nativePendingOffer(h(), id, sha, n)
        if (name == null) {
            val s = RxNative.nativeLastStatus()
            if (s < 0) throw Vorqalux.rxError(s)
            return null
        }
        return Offer(id, sha, n[0], n[1].toInt(), name, (n[2] and 1L) != 0L)
    }

    /** Accord de l'utilisateur pour la session [sessionId] (32 octets). */
    @Throws(VorqaluxException::class)
    fun confirm(sessionId: ByteArray) {
        ensure(RxNative.nativeConfirm(h(), sessionId))
    }

    @Throws(VorqaluxException::class)
    fun progress(): Progress {
        val v = LongArray(11)
        ensure(RxNative.nativeProgress(h(), v))
        val flags = v[1]
        return Progress(
            state = v[0].toInt(),
            hasSession = (flags and 1L) != 0L,
            paused = (flags and 2L) != 0L,
            finished = (flags and 4L) != 0L,
            chunkCount = v[2].toInt(),
            chunksVerified = v[3].toInt(),
            fileSize = v[4],
            verifiedBytes = v[5],
            symbolsNeeded = v[6],
            symbolsUseful = v[7],
            framesSubmitted = v[8],
            framesAccepted = v[9],
            framesProcessed = v[10],
        )
    }

    /** Instantané complet (JSON). */
    @Throws(VorqaluxException::class)
    fun snapshotJson(): String = RxNative.nativeSnapshotJson(h()) ?: throw Vorqalux.rxError()

    /** Pause (BLOQUANTE). */
    @Throws(VorqaluxException::class)
    fun pause() {
        ensure(RxNative.nativePause(h()))
    }

    @Throws(VorqaluxException::class)
    fun resume() {
        ensure(RxNative.nativeResume(h()))
    }

    /**
     * Fin de la réception (BLOQUANTE) : images restantes traitées, fichier publié s'il est complet,
     * SHA-256 relu. Une seule finalisation : les appels suivants rendent le même résultat, ou la
     * même erreur si la première a échoué.
     */
    @Throws(VorqaluxException::class)
    fun complete(): Completion {
        val v = LongArray(2)
        val sha = ByteArray(32)
        val id = ByteArray(32)
        ensure(RxNative.nativeFinalize(h(), v, sha, id))
        return Completion(v[0].toInt(), v[1], sha, id)
    }

    /** Bilan complet de la finalisation (JSON). */
    @Throws(VorqaluxException::class)
    fun resultJson(): String = RxNative.nativeResultJson(h()) ?: throw Vorqalux.rxError()

    /** Fichier publié, ou `null` si aucun (après [complete]). */
    @Throws(VorqaluxException::class)
    fun finalFile(): File? {
        val p = RxNative.nativeFinalPath(h())
        if (p != null) return File(p)
        val s = RxNative.nativeLastStatus()
        if (s == VqStatus.E_NOT_COMPLETE) return null
        throw Vorqalux.rxError(s)
    }

    /**
     * Sens du fichier publié (après [complete]) : fichier, texte ou lien ; `null` si aucun fichier n'est
     * publié. Un fichier n'est publié qu'une fois vérifié, SHA-256 relu égal au manifeste. BLOQUANTE :
     * relit au plus [DeliveredContent.HEAD_BYTES] octets ; [VorqaluxException] `E_IO` si le fichier ne se
     * lit plus (déplacé par l'application, par exemple). N'ouvre rien : voir [DeliveredContent].
     */
    @Throws(VorqaluxException::class)
    fun deliveredContent(): DeliveredContent? {
        val file = finalFile() ?: return null
        val head = try {
            readHead(file)
        } catch (e: IOException) {
            throw VorqaluxException(VqStatus.E_IO, "fichier publié illisible : ${e.message}")
        }
        // Le fichier publié porte le nom assaini (`final_file.safe_name` du bilan).
        return DeliveredContent.classify(file.name, head)
    }

    private fun readHead(file: File): ByteArray = file.inputStream().use { input ->
        val buf = ByteArray(DeliveredContent.HEAD_BYTES)
        var n = 0
        while (n < buf.size) {
            val r = input.read(buf, n, buf.size - n)
            if (r < 0) break
            n += r
        }
        buf.copyOf(n)
    }

    /** Fermeture (BLOQUANTE) : données durables, magasin libéré ; idempotente. */
    @Throws(VorqaluxException::class)
    override fun close() {
        val h = handle.getAndSet(0)
        if (h > 0) ensure(RxNative.nativeDestroy(h))
    }
}
