package com.vorqalux.receiver.tx

import android.app.Application
import android.net.Uri
import android.os.StatFs
import android.provider.OpenableColumns
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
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
    /** Prévisualisation native (`nativePreview` : `ok`, `error`, `fit`) pour la zone prévue. */
    val preview: JsonObject? = null,
    /** Remarques sur la zone prévue (estimation avant bascule, pixels non exacts…). */
    val previewNotes: List<String> = emptyList(),
    /** Disposition de l'écran d'émission figée au démarrage (bilan). */
    val layout: JsonObject? = null,
    val message: String? = null,
    val journal: File? = null,
    val bilan: File? = null,
)

/**
 * Logique de l'écran « Envoyer » : copie du fichier choisi dans le stockage privé, préparation
 * native (progression, annulation), démarrage, arrêt et bilan. La poignée native vit ici ; la
 * présentation (surface, `Choreographer`) vit dans l'activité. Aucun appel natif long sur le fil
 * principal.
 */
class SendViewModel(app: Application) : AndroidViewModel(app) {
    private val _ui = MutableStateFlow(SendUi())
    val ui: StateFlow<SendUi> = _ui.asStateFlow()

    /** Poignée native (0 : aucune). */
    @Volatile var handle: Long = 0L
        private set

    private var job: Job? = null
    private val store = TxSettingsStore(app)
    private val txDir = File(app.filesDir, "tx")
    private val sourceDir = File(txDir, "source")
    private val journalDir = File(txDir, "journaux")

    init {
        val lib = TxNativeLoader.load()
        _ui.update {
            it.copy(
                libVersion = lib.getOrNull(),
                libError = lib.exceptionOrNull()?.let { e -> "bibliothèque d'émission indisponible : ${e.message ?: e.javaClass.simpleName}" },
                settings = store.load(),
            )
        }
    }

    val phase: SendPhase get() = _ui.value.phase

    /** Relit les réglages (retour du mode avancé). */
    fun reloadSettings() = _ui.update { it.copy(settings = store.load()) }

    private var previewJob: Job? = null

    /**
     * Trame prévue pour la zone [zone] (JSON de [TxZone.zoneJson]) avec les réglages courants :
     * calcul natif court (`nativePreview`, règle partagée), hors du fil principal ; [notes] :
     * remarques de l'activité affichées avec.
     */
    fun updatePreview(zone: JsonObject?, notes: List<String>, emptyReason: String = "zone d'émission vide") {
        if (_ui.value.libError != null) return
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
                runCatching { TxNative.nativePreview(settings, zone.toString()) }
            }
            val o = r.getOrNull()?.let { TxReport.parse(it) }
            _ui.update {
                it.copy(
                    preview = o,
                    previewNotes = if (o == null) notes + "prévisualisation impossible : ${r.exceptionOrNull()?.message}" else notes,
                )
            }
        }
    }

    private fun fail(msg: String) = _ui.update { it.copy(phase = SendPhase.FAILED, message = msg) }

    /** Fichier choisi par le sélecteur du système : copie privée puis préparation. */
    fun chooseFile(uri: Uri) {
        if (_ui.value.libError != null || phase != SendPhase.IDLE) return
        val resolver = getApplication<Application>().contentResolver
        job = viewModelScope.launch {
            try {
                val (name, size) = withContext(Dispatchers.IO) {
                    resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
                        if (c.moveToFirst()) {
                            val n = c.getColumnIndex(OpenableColumns.DISPLAY_NAME).takeIf { it >= 0 }?.let { c.getString(it) }
                            val s = c.getColumnIndex(OpenableColumns.SIZE).takeIf { it >= 0 && !c.isNull(it) }?.let { c.getLong(it) }
                            n to s
                        } else null to null
                    } ?: (null to null)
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
                    resolver.openInputStream(uri).use { input ->
                        requireNotNull(input) { "fichier illisible" }
                        out.outputStream().use { o ->
                            val buf = ByteArray(1 shl 20)
                            var done = 0L
                            while (true) {
                                ensureActive()
                                val n = input.read(buf)
                                if (n < 0) break
                                o.write(buf, 0, n)
                                done += n
                                _ui.update { it.copy(copyDone = done) }
                            }
                        }
                    }
                    out
                }
                _ui.update { it.copy(fileSize = dst.length()) }
                prepare(dst)
            } catch (e: kotlinx.coroutines.CancellationException) {
                withContext(Dispatchers.IO + kotlinx.coroutines.NonCancellable) { sourceDir.deleteRecursively() }
                _ui.update { SendUi(libVersion = it.libVersion, libError = it.libError, settings = it.settings) }
                throw e
            } catch (e: Exception) {
                fail("copie du fichier : ${e.message ?: e.javaClass.simpleName}")
            }
        }
    }

    /** Préparation native du fichier copié (nouvelle poignée). */
    private suspend fun prepare(file: File) {
        _ui.update { it.copy(phase = SendPhase.PREPARING, prepDone = 0, prepTotal = file.length()) }
        val h = withContext(Dispatchers.IO) { TxNative.nativeCreate() }
        handle = h
        val poll = viewModelScope.launch {
            while (isActive) {
                TxReport.parse(TxNative.nativeProgressJson(h))?.let { o ->
                    _ui.update { it.copy(prepDone = TxReport.long(o, "done") ?: 0, prepTotal = TxReport.long(o, "total") ?: it.prepTotal) }
                }
                delay(100)
            }
        }
        try {
            val info = withContext(Dispatchers.IO) { TxNative.nativePrepareFile(h, file.path) }
            _ui.update { it.copy(phase = SendPhase.READY, prepared = TxReport.parse(info)) }
        } catch (e: Exception) {
            destroyHandle()
            if (e.message?.startsWith("[CANCELLED]") == true) {
                _ui.update { SendUi(libVersion = it.libVersion, libError = it.libError, settings = it.settings) }
            } else {
                fail("préparation : ${e.message}")
            }
        } finally {
            poll.cancel()
        }
    }

    /** Annule la copie ou la préparation (retour au choix du fichier). */
    fun cancelPreparation() {
        when (phase) {
            SendPhase.COPYING -> job?.cancel()
            SendPhase.PREPARING -> handle.takeIf { it > 0 }?.let { TxNative.nativeCancel(it) }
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
        if (phase == SendPhase.WARNING) _ui.update { it.copy(phase = SendPhase.CALIBRATING, message = null) }
    }

    /**
     * Mesure faite : démarrage natif (géométries, pré-calcul) puis [onStarted] sur le fil
     * principal ; en cas d'échec, [onFailed] (fil principal), qui doit conduire l'arrêt complet.
     */
    fun startEmission(
        screen: ScreenInfo,
        measure: TxCadence.Measure,
        onStarted: (frame: TxFrame.Rect, hz: Double, started: JsonObject) -> Unit,
        onFailed: (String) -> Unit,
    ) {
        if (phase != SendPhase.CALIBRATING) return
        val h = handle
        val settings = _ui.value.settings
        _ui.update { it.copy(phase = SendPhase.STARTING, calibration = measure, layout = screen.layout) }
        viewModelScope.launch {
            try {
                val stamp = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(Date())
                val journal = File(journalDir, "txlog-$stamp.jsonl")
                val screenJson = TxZone.zoneJson(screen.zone, screen.refreshHz, screen.modeHz, screen.label).toString()
                val started = withContext(Dispatchers.IO) {
                    journalDir.mkdirs()
                    TxNative.nativeStart(h, settings.toNativeJson().toString(), screenJson, journal.path)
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
                onStarted(frame, screen.refreshHz, o)
            } catch (e: Exception) {
                if (phase != SendPhase.STARTING) return@launch
                if (TxFlow.startRefusalKeepsSession(e.message)) {
                    // Réglages ou zone refusés par le contrôle préalable du cœur : la session
                    // préparée est intacte (aucun arrêt natif) ; retour à « Fichier prêt », motif
                    // affiché. L'activité quitte l'écran d'émission en suivant la phase.
                    _ui.update {
                        it.copy(phase = SendPhase.READY, layout = null, message = "Démarrage refusé : ${e.message?.removePrefix("[INVALID_ARGUMENT] ")}")
                    }
                } else {
                    // Arrêt complet par l'activité (présentation, vue sombre, natif, bilan).
                    onFailed("démarrage : ${e.message}")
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
        handle.takeIf { it > 0 }?.let { TxNative.nativeStop(it) }
        _ui.update { it.copy(phase = SendPhase.STOPPING) }
        return true
    }

    /** Fin de l'arrêt hors du fil principal : fils de présentation, bilan natif, poignée libérée. */
    fun finishStop(cause: StopCause, presenter: TxPresenter?, detail: String? = null) {
        viewModelScope.launch {
            val stats = withContext(Dispatchers.IO) { presenter?.release() }
            val h = handle
            val reportText = withContext(Dispatchers.IO) {
                if (h > 0) runCatching { TxNative.nativeFinish(h, cause.label) }.getOrNull() else null
            }
            val report = reportText?.let { TxReport.parse(it) }
            destroyHandle()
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
        _ui.update { it.copy(report = null, started = null, androidStats = null, message = null, journal = null, bilan = null, layout = null) }
        job = viewModelScope.launch { prepare(f) }
    }

    /** Retour au choix du fichier (copie supprimée). */
    fun reset() {
        destroyHandle()
        viewModelScope.launch(Dispatchers.IO) { sourceDir.deleteRecursively() }
        _ui.update { SendUi(libVersion = it.libVersion, libError = it.libError, settings = store.load()) }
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

    /** Libère la poignée sur un fil à part (la destruction attend la fin du pré-calcul). */
    private fun destroyHandle() {
        val h = handle
        handle = 0
        if (h > 0) Thread({ runCatching { TxNative.nativeDestroy(h) } }, "vq-tx-destroy").start()
    }

    override fun onCleared() {
        handle.takeIf { it > 0 }?.let { runCatching { TxNative.nativeStop(it) } }
        destroyHandle()
        super.onCleared()
    }

    companion object {
        /** Marge d'espace laissée libre après la copie (octets). */
        const val RESERVE_BYTES = 64L shl 20
    }
}
