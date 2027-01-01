package com.vorqalux.receiver.tx

import android.app.Application
import android.net.Uri
import android.os.StatFs
import android.provider.OpenableColumns
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.vorqalux.receiver.core.sdkText
import com.vorqalux.sdk.VorqaluxException
import com.vorqalux.sdk.VorqaluxSender
import com.vorqalux.sdk.VqStatus
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Zone d'émission mesurée par l'activité au démarrage (rectangle dans la surface, pixels
 * physiques), cadence mesurée, mode relu. La trame y est placée d'après la réponse native.
 */
data class ScreenInfo(
    val zone: TxFrame.Rect,
    val refreshHz: Double,
    val modeHz: Double?,
    val label: String,
    /** Disposition de l'écran d'émission (surface, barres, encoche, barre d'application, zone), pour le bilan. */
    val layout: JsonObject? = null,
)

/** État de l'écran « Envoyer ». */
data class SendUi(
    val phase: SendPhase = SendPhase.IDLE,
    val libVersion: String? = null,
    val libError: String? = null,
    val settings: TxSettings = TxSettings(),
    val fileName: String? = null,
    val fileSize: Long? = null,
    val copyDone: Long = 0,
    val prepDone: Long = 0,
    val prepTotal: Long = 0,
    val prepared: JsonObject? = null,
    val started: JsonObject? = null,
    val report: JsonObject? = null,
    val androidStats: TxPresenter.Stats? = null,
    val calibration: TxCadence.Measure? = null,
    /** Prévisualisation native (`VorqaluxSender.preview` : `ok`, `error`, `fit`) pour la zone prévue. */
    val preview: JsonObject? = null,
    /** Remarques sur la zone prévue (estimation avant bascule, pixels non exacts…). */
    val previewNotes: List<String> = emptyList(),
    /** Disposition de l'écran d'émission figée au démarrage (bilan). */
    val layout: JsonObject? = null,
    val message: String? = null,
    val journal: File? = null,
    val bilan: File? = null,
    /** Cause du dernier arrêt de l'émission (null : aucune émission arrêtée). */
    val stopCause: StopCause? = null,
    /**
     * Résolution d'écran réduite (un mode plus grand existe) et surface mise à l'échelle refusée :
     * le démarrage serait refusé ; le parcours simple le dit avant l'avertissement.
     */
    val reducedResolution: Boolean = false,
    /** Avertissement de scintillement déjà validé sur cet appareil (parcours simple, zéro appui). */
    val consent: Boolean = false,
    /** Compte à rebours avant le démarrage seul (secondes restantes) ; null s'il ne tourne pas. */
    val countdownS: Int? = null,
    /** Compte à rebours interrompu (arrière-plan, focus, écran) : démarrage à la main. */
    val autoInterrupted: Boolean = false,
    /** Un nouveau partage attend une réponse (« Arrêter et envoyer ce fichier ? »). */
    val shareQuestion: Boolean = false,
)

/**
 * Logique de l'écran « Envoyer » : copie du fichier choisi dans le stockage privé, préparation
 * native (progression, annulation), démarrage, arrêt et bilan. L'émetteur du SDK vit ici ; la
 * présentation (surface, `Choreographer`) vit dans l'activité. Aucun appel natif long sur le fil
 * principal.
 */
class SendViewModel(app: Application) : AndroidViewModel(app) {
    private val _ui = MutableStateFlow(SendUi())
    val ui: StateFlow<SendUi> = _ui.asStateFlow()

    /** Émetteur du SDK (null : aucun fichier préparé). */
    @Volatile var sender: VorqaluxSender? = null
        private set

    private var job: Job? = null
    private val store = TxSettingsStore(app)
    private val consentStore = TxConsentStore(app)
    private val txDir = File(app.filesDir, "tx")
    /**
     * Copie privée du fichier à émettre, propre à CET écran Envoyer : chaque partage reçu ouvre un
     * nouvel écran (dans la tâche de l'application qui partage), qui ne doit pas effacer la copie
     * d'un autre. Les dossiers laissés par un écran disparu sont nettoyés à l'ouverture (plus de
     * 6 h sans modification).
     */
    private val sourceRoot = File(txDir, "source")
    private val sourceDir = File(sourceRoot, java.util.UUID.randomUUID().toString())
    private val journalDir = File(txDir, "journaux")

    init {
        viewModelScope.launch(Dispatchers.IO) {
            val now = System.currentTimeMillis()
            // Ancienne disposition (un seul dossier, fichiers à la racine) et dossiers abandonnés.
            sourceRoot.listFiles()?.forEach { f ->
                if (f.isFile || now - f.lastModified() > STALE_SOURCE_MS) f.deleteRecursively()
            }
        }
        val lib = TxLibrary.load()
        _ui.update {
            it.copy(
                libVersion = lib.getOrNull(),
                libError = lib.exceptionOrNull()?.let { e -> "bibliothèque d'émission indisponible : ${e.message ?: e.javaClass.simpleName}" },
                settings = store.load(),
                consent = consentStore.given(),
            )
        }
    }

    /** Avertissement validé (« J'ai compris ») : mémorisé pour cet appareil. */
    fun giveConsent() {
        consentStore.give()
        _ui.update { it.copy(consent = true) }
    }

    /** Relit l'accord (il peut avoir été retiré dans « À propos »). */
    fun refreshConsent() = _ui.update { it.copy(consent = consentStore.given()) }

    /** Compte à rebours (secondes restantes, null : arrêté). */
    fun setCountdown(seconds: Int?) = _ui.update { it.copy(countdownS = seconds) }

    /** Compte à rebours interrompu : plus de démarrage seul pour ce fichier. */
    fun interruptAuto() = _ui.update { it.copy(countdownS = null, autoInterrupted = true) }

    fun setShareQuestion(ask: Boolean) = _ui.update { it.copy(shareQuestion = ask) }

    /** Partage refusé ou vide : message en langage courant à l'écran de fin. */
    fun failShare(reason: String) {
        if (phase != SendPhase.IDLE) return
        fail("$SHARE_PREFIX$reason")
    }

    /** Texte partagé seul : écrit en UTF-8 dans le stockage privé sous [name], puis préparé. */
    fun chooseText(name: String, text: String) {
        if (_ui.value.libError != null || phase != SendPhase.IDLE) return
        val safe = TxFlow.safeName(name)
        job = viewModelScope.launch {
            try {
                val bytes = text.toByteArray(Charsets.UTF_8)
                _ui.update { it.copy(phase = SendPhase.COPYING, fileName = safe, fileSize = bytes.size.toLong(), copyDone = 0, message = null) }
                val dst = withContext(Dispatchers.IO) {
                    sourceDir.deleteRecursively()
                    sourceDir.mkdirs()
                    val free = StatFs(sourceDir.path).availableBytes
                    require(bytes.size + RESERVE_BYTES <= free) { "espace insuffisant : ${bytes.size} octets à copier, $free libres" }
                    File(sourceDir, safe).also { it.writeBytes(bytes) }
                }
                _ui.update { it.copy(copyDone = dst.length(), fileSize = dst.length()) }
                prepare(dst)
            } catch (e: kotlinx.coroutines.CancellationException) {
                withContext(Dispatchers.IO + kotlinx.coroutines.NonCancellable) { sourceDir.deleteRecursively() }
                _ui.update { SendUi(libVersion = it.libVersion, libError = it.libError, settings = it.settings, consent = it.consent) }
                throw e
            } catch (e: Exception) {
                fail("copie du fichier : ${e.message ?: e.javaClass.simpleName}")
            }
        }
    }

    val phase: SendPhase get() = _ui.value.phase

    /**
     * Parcours simple (« Envoyer » de l'accueil) : réglages PAR DÉFAUT ([TxSettings]) quels que
     * soient ceux enregistrés par le mode avancé, qui ne valent que pour l'écran technique.
     */
    var simple: Boolean = false
        private set

    /** Choisit le parcours (avant tout autre appel) ; les réglages sont relus en conséquence. */
    fun configure(simple: Boolean) {
        this.simple = simple
        // Activité recréée en cours de route : les réglages de la préparation en cours sont gardés.
        if (phase == SendPhase.IDLE) reloadSettings()
    }

    /** Efface le message (nouveau contrôle avant démarrage du parcours simple). */
    fun clearMessage() = _ui.update { it.copy(message = null) }

    private fun currentSettings(): TxSettings = if (simple) TxSettings() else store.load()

    /** Relit les réglages (retour du mode avancé). */
    fun reloadSettings() = _ui.update { it.copy(settings = currentSettings()) }

    private var previewJob: Job? = null

    /**
     * Trame prévue pour la zone [zone] ([TxZone.surface]) avec les réglages courants :
     * calcul natif court (`VorqaluxSender.preview`, règle partagée), hors du fil principal ; [notes] :
     * remarques de l'activité affichées avec.
     */
    fun updatePreview(
        zone: VorqaluxSender.Surface?,
        notes: List<String>,
        emptyReason: String = "zone d'émission vide",
        reducedResolution: Boolean = false,
    ) {
        if (_ui.value.libError != null) return
        _ui.update { it.copy(reducedResolution = reducedResolution) }
        if (zone == null) {
            // Rien ne reste après l'habillage et les marges : refus sans appel natif.
            previewJob?.cancel()
            val refusal = buildJsonObject {
                put("ok", false)
                put("error", emptyReason)
            }
            _ui.update { it.copy(preview = refusal, previewNotes = notes) }
            return
        }
        val settings = _ui.value.settings.toNativeJson().toString()
        previewJob?.cancel()
        previewJob = viewModelScope.launch {
            val r = withContext(Dispatchers.Default) {
                runCatching { VorqaluxSender.preview(settings, zone) }
            }
            val o = r.getOrNull()?.let { TxReport.parse(it) }
            _ui.update {
                it.copy(
                    preview = o,
                    previewNotes = if (o == null) notes + "prévisualisation impossible : ${r.exceptionOrNull()?.let { e -> sdkText(e) }}" else notes,
                )
            }
        }
    }

    private fun fail(msg: String) = _ui.update { it.copy(phase = SendPhase.FAILED, message = msg) }

    /**
     * Fichier choisi par le sélecteur du système, ou reçu par un partage ([shared]) : copie privée
     * puis préparation. Un partage illisible est dit comme un partage refusé ([ShareFlow.copyFailure]).
     */
    fun chooseFile(uri: Uri, shared: Boolean = false) {
        if (_ui.value.libError != null || phase != SendPhase.IDLE) return
        val resolver = getApplication<Application>().contentResolver
        job = viewModelScope.launch {
            try {
                val (name, size) = withContext(Dispatchers.IO) {
                    ShareFlow.readingSource {
                        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
                            if (c.moveToFirst()) {
                                val n = c.getColumnIndex(OpenableColumns.DISPLAY_NAME).takeIf { it >= 0 }?.let { c.getString(it) }
                                val s = c.getColumnIndex(OpenableColumns.SIZE).takeIf { it >= 0 && !c.isNull(it) }?.let { c.getLong(it) }
                                n to s
                            } else null to null
                        } ?: (null to null)
                    }
                }
                val safe = TxFlow.safeName(name)
                _ui.update { it.copy(phase = SendPhase.COPYING, fileName = safe, fileSize = size, copyDone = 0, message = null) }
                val dst = withContext(Dispatchers.IO) {
                    sourceDir.deleteRecursively()
                    sourceDir.mkdirs()
                    if (size != null) {
                        val free = StatFs(sourceDir.path).availableBytes
                        require(size + RESERVE_BYTES <= free) {
                            "espace insuffisant : ${size} octets à copier, ${free} libres"
                        }
                    }
                    val out = File(sourceDir, safe)
                    val source = ShareFlow.readingSource { requireNotNull(resolver.openInputStream(uri)) { "fichier illisible" } }
                    source.use { input ->
                        out.outputStream().use { o ->
                            val buf = ByteArray(1 shl 20)
                            var done = 0L
                            var chunks = 0
                            while (true) {
                                ensureActive()
                                val n = ShareFlow.readingSource { input.read(buf) }
                                if (n < 0) break
                                o.write(buf, 0, n)
                                done += n
                                _ui.update { it.copy(copyDone = done) }
                                // Taille annoncée absente ou fausse (partage reçu) : la place est
                                // contrôlée pendant la copie, jamais jusqu'au disque plein.
                                if (++chunks % 16 == 0) {
                                    val free = StatFs(sourceDir.path).availableBytes
                                    if (free < RESERVE_BYTES) throw java.io.IOException("espace insuffisant : $done octets copiés, $free libres")
                                }
                            }
                        }
                    }
                    out
                }
                _ui.update { it.copy(fileSize = dst.length()) }
                prepare(dst)
            } catch (e: kotlinx.coroutines.CancellationException) {
                withContext(Dispatchers.IO + kotlinx.coroutines.NonCancellable) { sourceDir.deleteRecursively() }
                _ui.update { SendUi(libVersion = it.libVersion, libError = it.libError, settings = it.settings, consent = it.consent) }
                throw e
            } catch (e: Exception) {
                withContext(Dispatchers.IO + kotlinx.coroutines.NonCancellable) { sourceDir.deleteRecursively() }
                fail(ShareFlow.copyFailure(shared, e))
            }
        }
    }

    /** Préparation native du fichier copié (nouvel émetteur). */
    private suspend fun prepare(file: File) {
        _ui.update { it.copy(phase = SendPhase.PREPARING, prepDone = 0, prepTotal = file.length(), countdownS = null, autoInterrupted = false) }
        val tx = withContext(Dispatchers.IO) { VorqaluxSender.create() }
        sender = tx
        val poll = viewModelScope.launch {
            while (isActive) {
                // Émetteur fermé par une erreur interne : c'est prepareFile qui la dit.
                runCatching { tx.prepareProgress() }.onSuccess { p -> _ui.update { it.copy(prepDone = p.readBytes, prepTotal = p.totalBytes) } }
                delay(100)
            }
        }
        try {
            val info = withContext(Dispatchers.IO) { tx.prepareFile(file) }
            val prepared = TxReport.prepared(info.fileSize, info.chunkCount, info.fileSha256)
            _ui.update { it.copy(phase = SendPhase.READY, prepared = prepared) }
        } catch (e: Exception) {
            closeSender()
            if ((e as? VorqaluxException)?.code == VqStatus.E_CANCELLED) {
                _ui.update { SendUi(libVersion = it.libVersion, libError = it.libError, settings = it.settings, consent = it.consent) }
            } else {
                fail("préparation : ${sdkText(e)}")
            }
        } finally {
            poll.cancel()
        }
    }

    /** Annule la copie ou la préparation (retour au choix du fichier). */
    fun cancelPreparation() {
        when (phase) {
            SendPhase.COPYING -> job?.cancel()
            SendPhase.PREPARING -> sender?.let { runCatching { it.cancel() } }
            else -> Unit
        }
    }

    fun requestStart() {
        if (phase == SendPhase.READY) _ui.update { it.copy(phase = SendPhase.WARNING) }
    }

    fun declineWarning() {
        if (phase == SendPhase.WARNING) _ui.update { it.copy(phase = SendPhase.READY) }
    }

    /** Avertissement validé : plein écran et mesure de la cadence (conduits par l'activité). */
    fun acceptWarning() {
        if (phase == SendPhase.WARNING) _ui.update { it.copy(phase = SendPhase.CALIBRATING, message = null, countdownS = null) }
    }

    /**
     * Mesure faite : démarrage natif (géométries, pré-calcul) puis [onStarted] sur le fil
     * principal ; en cas d'échec, [onFailed] (fil principal), qui doit conduire l'arrêt complet.
     */
    fun startEmission(
        screen: ScreenInfo,
        measure: TxCadence.Measure,
        onStarted: (tx: VorqaluxSender, frame: TxFrame.Rect, hz: Double, started: JsonObject) -> Unit,
        onFailed: (String) -> Unit,
    ) {
        if (phase != SendPhase.CALIBRATING) return
        val tx = sender ?: return onFailed("démarrage : aucun fichier préparé")
        val settings = _ui.value.settings
        _ui.update { it.copy(phase = SendPhase.STARTING, calibration = measure, layout = screen.layout) }
        viewModelScope.launch {
            try {
                val stamp = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(Date())
                val journal = File(journalDir, "txlog-$stamp.jsonl")
                val surface = TxZone.surface(screen.zone, screen.refreshHz, screen.modeHz, screen.label)
                val started = withContext(Dispatchers.IO) {
                    journalDir.mkdirs()
                    tx.start(settings.toNativeJson().toString(), surface, journal)
                    tx.startJson()
                }
                if (phase != SendPhase.STARTING) return@launch // arrêté pendant le démarrage
                val o = TxReport.parse(started)
                // Trame de la règle, au pixel près, à son origine dans la zone.
                val frame = o?.let { TxZone.placeFrame(screen.zone, it) }
                if (o == null || frame == null) {
                    onFailed("démarrage : réponse native sans trame placée dans la zone")
                    return@launch
                }
                _ui.update { it.copy(phase = SendPhase.EMITTING, started = o, journal = journal) }
                onStarted(tx, frame, screen.refreshHz, o)
            } catch (e: Exception) {
                if (phase != SendPhase.STARTING) return@launch
                if (TxFlow.startRefusalKeepsSession(e)) {
                    // Réglages ou zone refusés par le contrôle préalable du cœur : la session
                    // préparée est intacte (aucun arrêt natif) ; retour à « Fichier prêt », motif
                    // affiché. L'activité quitte l'écran d'émission en suivant la phase.
                    _ui.update {
                        it.copy(phase = SendPhase.READY, layout = null, message = "Démarrage refusé : ${sdkText(e)?.removePrefix("[INVALID_ARGUMENT] ")}")
                    }
                } else {
                    // Arrêt complet par l'activité (présentation, vue sombre, natif, bilan).
                    onFailed("démarrage : ${sdkText(e)}")
                }
            }
        }
    }

    /**
     * Arrêt demandé (fil principal) : phase STOPPING et arrêt natif immédiat (sans verrou), avant
     * toute autre chose ; rend vrai si une émission était à arrêter.
     */
    fun beginStop(cause: StopCause): Boolean {
        if (TxFlow.stopAction(phase, cause) != StopAction.STOP_EMISSION) return false
        sender?.halt()
        _ui.update { it.copy(phase = SendPhase.STOPPING) }
        return true
    }

    /** Fin de l'arrêt hors du fil principal : fils de présentation, bilan natif, émetteur fermé. */
    fun finishStop(cause: StopCause, presenter: TxPresenter?, detail: String? = null) {
        viewModelScope.launch {
            val stats = withContext(Dispatchers.IO) { presenter?.release() }
            val tx = sender
            val reportText = withContext(Dispatchers.IO) {
                tx?.let { runCatching { it.finishJson(cause.label) }.getOrNull() }
            }
            val report = reportText?.let { TxReport.parse(it) }
            closeSender()
            val bilan = withContext(Dispatchers.IO) {
                runCatching {
                    journalDir.mkdirs()
                    val f = File(journalDir, (_ui.value.journal?.nameWithoutExtension?.replace("txlog", "bilan") ?: "bilan") + ".json")
                    val all = buildJsonObject {
                        report?.let { put("bilan_natif", it) }
                        stats?.let { s ->
                            put("android", buildJsonObject {
                                put("images_dessinees", s.framesDrawn)
                                put("rappels_en_retard", s.lateCallbacks)
                                put("echecs_de_dessin", s.drawFailures)
                                put("etats_copies", s.fillsDone)
                                put("copie_ms_max", s.fillMsMax)
                            })
                        }
                        _ui.value.calibration?.let { m ->
                            put("cadence_mesuree", buildJsonObject {
                                put("hz", m.hz)
                                put("mediane_ns", m.medianNs)
                                put("intervalles_gardes", m.kept)
                                put("intervalles_ecartes", m.rejected)
                                put("ecart_p95_pct", m.p95DeviationPct)
                            })
                        }
                        _ui.value.layout?.let { put("disposition_ecran", it) }
                        put("arret", cause.label)
                        detail?.let { put("detail", it) }
                    }
                    f.writeText(all.toString())
                    f
                }.getOrNull()
            }
            _ui.update {
                it.copy(
                    phase = if (cause == StopCause.ERROR && report == null) SendPhase.FAILED else SendPhase.DONE,
                    stopCause = cause,
                    report = report,
                    androidStats = stats,
                    bilan = bilan,
                    message = it.message ?: detail,
                )
            }
        }
    }

    /** Nouvelle émission du même fichier (nouvelle préparation). */
    fun sendAgain() {
        val f = _ui.value.fileName?.let { File(sourceDir, it) }?.takeIf { it.isFile } ?: return reset()
        _ui.update {
            it.copy(report = null, started = null, androidStats = null, message = null, journal = null, bilan = null, layout = null, stopCause = null)
        }
        job = viewModelScope.launch { prepare(f) }
    }

    /** Retour au choix du fichier (copie supprimée). */
    fun reset() {
        closeSender()
        viewModelScope.launch(Dispatchers.IO) { sourceDir.deleteRecursively() }
        _ui.update { SendUi(libVersion = it.libVersion, libError = it.libError, settings = currentSettings(), consent = consentStore.given()) }
    }

    /** Copie un fichier du stockage privé vers un document choisi par l'utilisateur. */
    fun export(src: File?, dst: Uri, onDone: (String) -> Unit) {
        if (src == null || !src.isFile) return onDone("rien à exporter")
        val resolver = getApplication<Application>().contentResolver
        viewModelScope.launch {
            val r = withContext(Dispatchers.IO) {
                runCatching {
                    resolver.openOutputStream(dst, "w").use { o ->
                        requireNotNull(o) { "destination illisible" }
                        src.inputStream().use { it.copyTo(o) }
                    }
                }
            }
            onDone(r.fold({ "exporté (${src.length()} octets)" }, { "export impossible : ${it.message}" }))
        }
    }

    /** Ferme l'émetteur sur un fil à part (la fermeture attend la fin du pré-calcul). */
    private fun closeSender() {
        val tx = sender ?: return
        sender = null
        Thread({ runCatching { tx.close() } }, "vq-tx-destroy").start()
    }

    override fun onCleared() {
        sender?.halt()
        closeSender()
        super.onCleared()
    }

    companion object {
        /** Âge au-delà duquel un dossier de copie abandonné est effacé (ms). */
        const val STALE_SOURCE_MS = 6L * 3600 * 1000

        /** Préfixe des messages d'un partage refusé (reconnu par [SendTroubles]). */
        const val SHARE_PREFIX = "partage : "

        /** Marge d'espace laissée libre après la copie (octets). */
        const val RESERVE_BYTES = 64L shl 20
    }
}
