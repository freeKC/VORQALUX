package com.vorqalux.sdk

import com.vorqalux.sdk.internal.JsonObjectText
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
 * [deliveredContent] (lecture du fichier), [declareSource], [stopSource], [startTrace], [stopTrace] et
 * [close] sont BLOQUANTES (jamais sur le fil d'interface). Après [close], [submitFrame] et
 * [submitSourceFrame] rendent [SubmitOutcome.CLOSED] (pas d'exception sur le fil caméra) ; les autres méthodes lèvent
 * [VorqaluxException] `E_INVALID_HANDLE`.
 *
 * Plusieurs caméras : la source 0 existe dès [open], c'est celle de [submitFrame] ; [declareSource] en
 * ajoute d'autres, qui filment le même écran, et [submitSourceFrame] dit de laquelle vient l'image. Une
 * seule réception, un seul fichier.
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

    /**
     * Réglages d'une source ([declareSource]) ; `null` : celui de l'ouverture pour une source nouvelle,
     * inchangé pour une source connue. Une source compte `frontThreads + 1 + ldpcThreads` fils ; toutes
     * ensemble, au plus `max_pipeline_threads` ([Config.advancedJson], 16 par défaut).
     */
    class SourceSettings(
        /** Fils d'analyse des images, 1 à 8. */
        val frontThreads: Int? = null,
        /** Fils du code correcteur, 1 à 8. */
        val ldpcThreads: Int? = null,
        /**
         * Dès que deux sources sont en marche, une source non exemptée dont les 60 dernières images
         * traitées ne portaient aucun signal lisible est mise en VEILLE : une de ses images sur 10 est
         * analysée, les autres rendent [SubmitOutcome.SKIPPED] ; elle en sort dès que le signal revient.
         *
         * Vrai : jamais en veille (la caméra qui sert à viser, par exemple). Faux : peut l'être. `null` :
         * la source 0 est exempte, les autres non, sauf celles de la liste `standby_exempt`
         * de [Config.advancedJson] ; déclarer ou exempter une autre source n'y change rien.
         * Si aucune source en marche n'est exempte, la première déclarée d'entre elles l'est. Réglages :
         * `standby_after_frames` et `standby_every` dans [Config.advancedJson].
         */
        val standbyExempt: Boolean? = null,
    )

    /**
     * État de l'appareil relevé par l'application ([setDeviceState]) : le SDK ne lit aucun capteur.
     * `null` : inconnu. Échelles d'Android.
     */
    class DeviceState(
        /** `PowerManager.getCurrentThermalStatus` : 0 à 6 ; négatif : inconnu. */
        val thermalStatus: Int? = null,
        /** `PowerManager.getThermalHeadroom`, sans unité, 1,0 : bridage sévère ; une valeur non finie, qu'Android peut rendre, vaut inconnu. */
        val thermalHeadroom: Double? = null,
        /** `BATTERY_PROPERTY_CURRENT_NOW` (µA, signe propre à l'appareil). */
        val batteryCurrentUa: Long? = null,
        /** Millivolts. */
        val batteryVoltageMv: Long? = null,
        /** Dixièmes de degré Celsius. */
        val batteryTemperatureDc: Long? = null,
        /** Pour cent. */
        val batteryLevelPct: Long? = null,
        /** `BatteryManager.isCharging` : la batterie se charge réellement. */
        val charging: Boolean? = null,
        /** `EXTRA_PLUGGED` : 0 rien de branché, 1 secteur, 2 USB, 4 sans fil, 8 station. */
        val plugged: Int? = null,
    ) {
        internal fun toJson(): String = JsonObjectText()
            .put("thermal_status", thermalStatus)
            .put("thermal_headroom", thermalHeadroom)
            .put("battery_current_ua", batteryCurrentUa)
            .put("battery_voltage_mv", batteryVoltageMv)
            .put("battery_temperature_dc", batteryTemperatureDc)
            .put("battery_level_pct", batteryLevelPct)
            .put("charging", charging)
            .put("plugged", plugged)
            .toString()
    }

    /**
     * Issue de [submitFrame] et [submitSourceFrame] (les erreurs d'argument sont des [VorqaluxException]).
     * Énumération ouverte : garder une branche `else` dans un `when`, une version suivante peut ajouter une
     * valeur, comme celle-ci a ajouté [UNKNOWN_SOURCE].
     */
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

        /** Source jamais déclarée, hors bornes, ou arrêtée par [stopSource] : image refusée, comptée. */
        UNKNOWN_SOURCE,
    }

    /** Fin d'une trace ([stopTrace]). */
    enum class TraceEnd {
        /** Aucune fin à dire : pas de trace, ou fin déjà dite, ou oubliée par un nouveau [startTrace]. */
        NONE,

        /** Fermée par cet appel, complète. */
        CLOSED,

        /** Arrêtée d'elle-même à sa borne ; ses lignes sont entières. */
        LIMIT_REACHED,

        /** Valeur que cette version du SDK ne connaît pas (bibliothèque plus récente). */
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
        /** Sources d'une réception au plus, numérotées de 0 à `MAX_SOURCES - 1`. */
        const val MAX_SOURCES = 8

        /** Taille d'une trace au plus, si [startTrace] n'en reçoit pas : 128 Mio. */
        const val TRACE_DEFAULT_MAX_BYTES = 134_217_728L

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

        private fun requireDirect(plane: ByteBuffer) {
            if (!plane.isDirect) {
                throw VorqaluxException(VqStatus.E_INVALID_ARGUMENT, "plane : ByteBuffer direct attendu")
            }
        }

        /** Nombre de fils donné, ou 0 (défaut natif) ; un 0 donné est refusé, pas pris pour « défaut ». */
        private fun threads(n: Int?, what: String): Int = when {
            n == null -> 0
            n < 1 -> throw VorqaluxException(VqStatus.E_INVALID_ARGUMENT, "$what : 1 à 8")
            else -> n
        }

        private fun outcome(s: Int): SubmitOutcome = when (s) {
            VqStatus.OK -> SubmitOutcome.ACCEPTED
            VqStatus.SKIPPED -> SubmitOutcome.SKIPPED
            VqStatus.E_QUEUE_FULL -> SubmitOutcome.DROPPED_QUEUE_FULL
            VqStatus.E_PAUSED -> SubmitOutcome.PAUSED
            VqStatus.E_CLOSED, VqStatus.E_INVALID_HANDLE -> SubmitOutcome.CLOSED
            // Seul cas de cet état à la soumission (vqrx_submit_source_frame).
            VqStatus.E_INVALID_STATE -> SubmitOutcome.UNKNOWN_SOURCE
            else -> if (s < 0) throw Vorqalux.rxError(s) else SubmitOutcome.UNKNOWN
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
        requireDirect(plane)
        val present = (if (timestampNs != null) 1 else 0) or (if (frameNumber != null) 2 else 0)
        return outcome(
            RxNative.nativeSubmitFrame(h(), plane.slice(), width, height, rowStride, timestampNs ?: 0, frameNumber ?: 0, present),
        )
    }

    /**
     * Déclare la source [source] (0 à [MAX_SOURCES] - 1) et, si elle est nouvelle ou arrêtée, démarre son
     * pipeline (BLOQUANTE : création de fils ; pendant une pause, il démarre à la reprise). Source en
     * marche : seule [SourceSettings.standbyExempt] peut changer ; pour d'autres fils, `E_INVALID_STATE` :
     * appeler d'abord [stopSource]. `E_INVALID_ARGUMENT` : indice ou réglage hors bornes, ou trop de fils.
     * `E_IO` : le système refuse de créer un fil. Dans les deux cas, rien ne change. `E_INVALID_STATE` après
     * [complete].
     *
     * Une seconde source active la mise en veille des sources qui ne voient pas l'écran : voir
     * [SourceSettings.standbyExempt].
     */
    @JvmOverloads
    @Throws(VorqaluxException::class)
    fun declareSource(source: Int, settings: SourceSettings = SourceSettings()) {
        val standby = when (settings.standbyExempt) {
            null -> 0
            true -> 1
            false -> 2
        }
        ensure(
            RxNative.nativeDeclareSource(
                h(), source, threads(settings.frontThreads, "frontThreads"), threads(settings.ldpcThreads, "ldpcThreads"), standby,
            ),
        )
    }

    /**
     * Soumet le plan Y d'une image de la source [source] ; même contrat que [submitFrame], sur le fil de
     * cette caméra. `null` : inconnu. Avec la source 0, c'est [submitFrame] avec plus de renseignements.
     *
     * [droppedBefore] : images perdues juste avant celle-ci, si l'application les compte ; à défaut,
     * déduites d'un saut de [frameNumber]. [generation] : numéro de la session de capture, que l'application
     * change à chaque réouverture de la caméra ; le premier [frameNumber] d'une nouvelle génération n'est
     * comparé à aucun autre, donc aucune perte n'est déduite d'un saut, même si les images d'avant n'avaient
     * pas de génération ; [droppedBefore] reste compté. [exposureNs] (durée de pose, en nanosecondes) et [iso] sont recopiés dans
     * [snapshotJson] et la trace, sans effet sur la réception.
     *
     * Une valeur inconnue se passe par `null`, JAMAIS par -1 : une valeur négative lève
     * `E_INVALID_ARGUMENT`, sauf [timestampNs].
     *
     * Rend [SubmitOutcome.UNKNOWN_SOURCE], sans exception, si la source n'est pas déclarée, vient d'être
     * arrêtée ou n'existe pas ([source] hors bornes).
     */
    @Throws(VorqaluxException::class)
    fun submitSourceFrame(
        source: Int,
        plane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        timestampNs: Long? = null,
        frameNumber: Long? = null,
        droppedBefore: Long? = null,
        generation: Long? = null,
        exposureNs: Long? = null,
        iso: Int? = null,
    ): SubmitOutcome {
        requireDirect(plane)
        val present = (if (timestampNs != null) 1 else 0) or
            (if (frameNumber != null) 2 else 0) or
            (if (droppedBefore != null) 4 else 0)
        val observed = (if (generation != null) 1 else 0) or
            (if (exposureNs != null) 2 else 0) or
            (if (iso != null) 4 else 0)
        return outcome(
            RxNative.nativeSubmitSourceFrame(
                h(), source, plane.slice(), width, height, rowStride,
                timestampNs ?: 0, frameNumber ?: 0, droppedBefore ?: 0, present,
                generation ?: 0, exposureNs ?: 0, iso ?: 0, observed,
            ),
        )
    }

    /**
     * Arrête la source [source] (caméra perdue ou retirée ; BLOQUANTE) : ses images déjà acceptées sont
     * traitées, rien d'acquis n'est perdu, les autres sources continuent. Sans effet si elle l'est déjà ;
     * [declareSource] la redémarre. `E_INVALID_ARGUMENT` : source jamais déclarée.
     */
    @Throws(VorqaluxException::class)
    fun stopSource(source: Int) {
        ensure(RxNative.nativeStopSource(h(), source))
    }

    /**
     * État de l'appareil, recopié dans [snapshotJson] et la trace, SANS effet sur la réception. Remplace
     * l'état précédent en entier.
     */
    @Throws(VorqaluxException::class)
    fun setDeviceState(state: DeviceState) {
        ensure(RxNative.nativeSetDeviceState(h(), state.toJson()))
    }

    /**
     * Démarre une trace de diagnostic dans [file], CRÉÉ OU REMPLACÉ, dans un dossier existant (BLOQUANTE) ;
     * un lien symbolique est suivi. Rien n'est écrit sans cet appel. Un objet JSON par ligne : l'instantané
     * au départ, puis chaque seconde (de 11 à 23 Kio par ligne pour une ou deux sources) ; contenu non
     * contractuel. Le fichier ne dépasse jamais [maxBytes] (0 : [TRACE_DEFAULT_MAX_BYTES]) : la trace s'arrête
     * d'elle-même avant.
     *
     * Aucun octet du fichier reçu, mais son nom, sa taille, son SHA-256 et le chemin où il est publié : à
     * traiter comme une donnée de la personne. Le SHA-256 d'un très petit contenu (un code, un mot de passe)
     * suffit à le retrouver par essais. Un fichier par récepteur : deux traces dans le même fichier l'abîment.
     *
     * `E_INVALID_ARGUMENT` (chemin vide, borne négative) : rien ne change, une trace en cours continue. Sinon
     * une trace en cours est d'abord fermée, même si l'appel échoue, et la fin de la trace d'avant est
     * oubliée : appeler d'abord [stopTrace] pour la connaître. `E_IO` : fichier non créé, ou première
     * ligne non écrite ; plus aucune trace n'est en cours. Une erreur d'écriture ensuite ferme la trace,
     * jamais la réception : [stopTrace] le dit. Sur un stockage lent, [progress] et le traitement des images
     * attendent les écritures, jamais [submitFrame].
     */
    @JvmOverloads
    @Throws(VorqaluxException::class)
    fun startTrace(file: File, maxBytes: Long = TRACE_DEFAULT_MAX_BYTES) {
        ensure(RxNative.nativeStartTrace(h(), file.path, maxBytes))
    }

    /**
     * Dernière ligne et fermeture de la trace (BLOQUANTE) ; rend comment elle a fini. `E_IO` : une écriture a
     * échoué, à cet appel ou avant lui ; la trace est fermée. Chaque fin n'est dite qu'une fois : l'appel
     * suivant rend [TraceEnd.NONE]. [close] ferme aussi la trace, sans rien en dire.
     */
    @Throws(VorqaluxException::class)
    fun stopTrace(): TraceEnd = when (ensure(RxNative.nativeStopTrace(h()))) {
        0 -> TraceEnd.NONE
        1 -> TraceEnd.CLOSED
        2 -> TraceEnd.LIMIT_REACHED
        else -> TraceEnd.UNKNOWN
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
