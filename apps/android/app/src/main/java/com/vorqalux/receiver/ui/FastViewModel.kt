package com.vorqalux.receiver.ui

import android.app.Application
import android.content.Context
import android.graphics.SurfaceTexture
import android.net.Uri
import android.os.Build
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.core.content.edit
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.vorqalux.receiver.camera.AeRemeter
import com.vorqalux.receiver.camera.CameraSupervisor
import com.vorqalux.receiver.camera.FastCamera
import com.vorqalux.receiver.camera.FastCameraPhase
import com.vorqalux.receiver.camera.FastCameraStatus
import com.vorqalux.receiver.camera.FastCaptureSettings
import com.vorqalux.receiver.camera.FocusKeeper
import com.vorqalux.receiver.camera.FrameWatchdog
import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.FastFinal
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.core.NativeError
import com.vorqalux.receiver.core.StoredSession
import com.vorqalux.receiver.engine.AppStorage
import com.vorqalux.receiver.engine.CopyMismatchException
import com.vorqalux.receiver.engine.DeviceReading
import com.vorqalux.receiver.engine.DownloadsSave
import com.vorqalux.receiver.engine.ExportResult
import com.vorqalux.receiver.engine.FastEngine
import com.vorqalux.receiver.engine.MetricsSampler
import com.vorqalux.receiver.engine.NativeCloser
import com.vorqalux.receiver.engine.SafExport
import com.vorqalux.sdk.VorqaluxException
import com.vorqalux.sdk.VqStatus
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.getAndUpdate
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Réglages persistés du mode rapide (préférences privées distinctes de celles du mode P0). */
data class FastSettings(
    val exposureNs: Long = FastCaptureSettings.DEFAULT_EXPOSURE_NS,
    val iso: Int = FastCaptureSettings.DEFAULT_ISO,
    /**
     * Fils de front du pipeline natif. 4 par défaut : sur le Galaxy S24+ bridé par la chauffe
     * (plafond de fréquence divisé par deux en 2 à 3 minutes), 2 fils perdent 1 à 21 états par
     * minute, 3 fils tiennent 4 passes de 60 s sur 5, 4 fils 4 sur 4
     * (research/reports/FF1_L8_banc_S24.md, banc sans caméra ; à remesurer dans l'application).
     */
    val frontThreads: Int = 4,
    /** Trace native JSONL (≈ 36 Mio/h) en plus de la trace de mesure de l'application. */
    val nativeTrace: Boolean = true,
) {
    fun capture(): FastCaptureSettings = FastCaptureSettings(exposureNs = exposureNs, iso = iso)

    companion object {
        val FRONT_THREADS = listOf(2, 3, 4)
    }
}

class FastSettingsStore(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences("vq_fast_settings", Context.MODE_PRIVATE)

    fun load(): FastSettings {
        val d = FastSettings()
        return FastSettings(
            exposureNs = prefs.getLong("exposure_ns", d.exposureNs).takeIf { it in FastCaptureSettings.EXPOSURES_NS } ?: d.exposureNs,
            iso = prefs.getInt("iso", d.iso).takeIf { it in FastCaptureSettings.ISOS } ?: d.iso,
            frontThreads = prefs.getInt("front_threads", d.frontThreads).takeIf { it in FastSettings.FRONT_THREADS } ?: d.frontThreads,
            nativeTrace = prefs.getBoolean("native_trace", d.nativeTrace),
        )
    }

    fun save(s: FastSettings) {
        prefs.edit {
            putLong("exposure_ns", s.exposureNs)
            putInt("iso", s.iso)
            putInt("front_threads", s.frontThreads)
            putBoolean("native_trace", s.nativeTrace)
        }
    }
}

/**
 * Sessions FF1 à supprimer du stockage privé (identifiants de manifeste), parce que leur fichier
 * a été copié et vérifié ailleurs ([ReceivedSave.dropPrivateCopy]). La suppression exige la
 * session native fermée : elle est faite à la fermeture, ou à l'ouverture suivante si le
 * processus a été arrêté entre-temps (liste gardée dans des préférences privées).
 */
class SavedCleanup(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences("vq_fast_saved", Context.MODE_PRIVATE)

    @Synchronized
    fun add(manifestId: String) {
        prefs.edit { putStringSet(KEY, pending() + manifestId) }
    }

    @Synchronized
    fun pending(): Set<String> = prefs.getStringSet(KEY, emptySet()).orEmpty().toSet()

    @Synchronized
    fun done(manifestId: String) {
        prefs.edit { putStringSet(KEY, pending() - manifestId) }
    }

    private companion object {
        const val KEY = "to_delete"
    }
}

/** Copie automatique du fichier reçu dans Téléchargements (parcours simple, Android 10 et plus). */
sealed interface DownloadState {
    data object Idle : DownloadState
    data class Running(val phase: String, val done: Long, val total: Long) : DownloadState

    /** Copie vérifiée et publiée ; [name] : nom final donné par le système. */
    data class Saved(val uri: Uri, val name: String, val mimeType: String, val wanted: String, val result: ExportResult) : DownloadState

    /** Échec : le fichier reçu reste dans le stockage privé ; « Enregistrer » sert de repli. */
    data class Failed(val failure: ReceivedSave.Failure, val message: String) : DownloadState
}

/** Phase de l'écran rapide. */
enum class FastPhase { SETUP, OPENING, CAPTURE, FINALIZING, DONE }

data class FastUiState(
    val phase: FastPhase = FastPhase.SETUP,
    val settings: FastSettings = FastSettings(),
    val cameraId: String? = null,
    val sessions: List<StoredSession> = emptyList(),
    val sessionsError: String? = null,
    val error: String? = null,
    val info: String? = null,
    val busy: String? = null,
    val userPaused: Boolean = false,
    val final: FastFinal? = null,
    val export: ExportState = ExportState.Idle,
    /** Parcours simple, Android 10 et plus : copie automatique dans Téléchargements. */
    val download: DownloadState = DownloadState.Idle,
    val traceName: String? = null,
    val appTraceName: String? = null,
    val device: DeviceReading? = null,
    val permissionGranted: Boolean = false,
    /** La dernière demande de permission caméra a été refusée (réglages de l'application proposés). */
    val permissionDenied: Boolean = false,
    /**
     * Session du parcours simple (« Recevoir » de l'accueil) : réglages par défaut, accord
     * demandé pour chaque fichier annoncé ([question], [ConsentGate]).
     */
    val simple: Boolean = false,
    /** Réglages de la session ouverte (null hors session). */
    val active: FastSettings? = null,
    /** Question du parcours simple en attente (« Recevoir ce fichier ? », place insuffisante). */
    val question: AcceptQuestion? = null,
    /** Parcours simple : la confirmation du fichier accepté a échoué (détail technique). */
    val acceptError: String? = null,
    /** Moteur arrêté par une erreur interne ([error]) : l'instantané affiché ne changera plus. */
    val sessionLost: Boolean = false,
    /** Contenus dont la confirmation a échoué pendant cette session ([SimpleReceive.manualQuestion]). */
    val resumeFailed: Set<String> = emptySet(),
    /** Parcours simple : fichiers refusés pendant cette ouverture de l'écran (identifiants). */
    val refused: Set<String> = emptySet(),
    /**
     * Sens du fichier reçu et vérifié, rendu par le cœur à la fin (ADR 0019) : texte ou lien
     * montrés comme tels ; [Delivered.File] sinon (écran de fin habituel).
     */
    val delivered: Delivered = Delivered.File,
) {
    /**
     * Après un instantané illisible : si la session est perdue ([FastLifecycle.sessionLost]), écran de problème
     * avec « Réessayer » (qui la ferme et la rouvre) au lieu du dernier instantané, figé ; sinon rien ne change.
     */
    fun afterSnapshotFailure(e: Throwable): FastUiState {
        if (phase != FastPhase.CAPTURE || sessionLost || !FastLifecycle.sessionLost(e)) return this
        return copy(question = null, error = NativeError.from(e).userText(), sessionLost = true)
    }
}

/**
 * Coordination du mode rapide FF1 : session native ([FastEngine]), caméra 4K ([FastCamera]),
 * relevé à 1 Hz ([MetricsSampler]), instantanés à 4 Hz, fin et export. Le mode P0 ([AppViewModel])
 * n'est pas touché : magasin distinct (`files/receiver-ff1`), caméra distincte.
 */
class FastViewModel(app: Application) : AndroidViewModel(app) {
    private val store = FastSettingsStore(app)
    private val storage = AppStorage(app)
    private val cleanup = SavedCleanup(app)
    val engine = FastEngine(File(app.filesDir, STORE_DIR))
    val camera = FastCamera(app) { y, w, h, rs, ps, ts, dropped -> engine.submit(y, w, h, rs, ps, ts, -1L, dropped) }

    private val _ui = MutableStateFlow(FastUiState(settings = store.load()))
    val ui: StateFlow<FastUiState> = _ui

    private val _snapshot = MutableStateFlow<FastSnapshot?>(null)
    val snapshot: StateFlow<FastSnapshot?> = _snapshot

    val cameraStatus: StateFlow<FastCameraStatus> = camera.status

    /** Progression en temps réel (symboles collectés), rythme et signal ; null hors session. */
    private val meter = ReceiveMeter()
    /** Nouvelle mesure de l'exposition du mode de secours (fil du sondage seulement). */
    private val remeter = AeRemeter()
    /**
     * Point figé au signal, nouveau balayage sans signal, caméra en marche sans image (fil du
     * sondage seulement ; décisions pures, essayées en JVM).
     */
    private val supervisor = CameraSupervisor()
    private val _meter = MutableStateFlow<MeterView?>(null)
    val meterView: StateFlow<MeterView?> = _meter

    @OptIn(ExperimentalCoroutinesApi::class)
    private val ctl = Dispatchers.IO.limitedParallelism(1)

    private var pollJob: Job? = null
    /** Copie dans Téléchargements en cours (la fermeture attend sa fin). */
    @Volatile private var downloadJob: Job? = null
    private var sampler: MetricsSampler? = null
    /** Texture d'aperçu courante (posée par le fil principal, lue par le fil ctl). */
    @Volatile private var preview: SurfaceTexture? = null
    private var foreground = false
    private var displayRotationDeg = 0

    val displayRotation: Int get() = displayRotationDeg

    /** Nouveaux essais automatiques après une erreur caméra (remis à zéro dès que la capture tourne). */
    @Volatile private var cameraRetries = 0

    init {
        // Erreur caméra (déconnexion, caméra prise par une autre application, ERROR_CAMERA_IN_USE) :
        // nouveaux essais espacés et bornés, puis bouton « Relancer la caméra ».
        viewModelScope.launch {
            camera.status.collect { st ->
                when (st.phase) {
                    FastCameraPhase.ERROR -> scheduleCameraRetry(st.error)
                    FastCameraPhase.RUNNING -> cameraRetries = 0
                    else -> Unit
                }
            }
        }
    }

    fun setPermissionGranted(granted: Boolean) {
        _ui.update { it.copy(permissionGranted = granted, permissionDenied = if (granted) false else it.permissionDenied) }
        reconcileCamera()
    }

    /** Demande de permission refusée depuis l'écran rapide (refus définitif : aucun dialogue). */
    fun onPermissionDenied() {
        _ui.update {
            it.copy(
                permissionGranted = false,
                permissionDenied = true,
                error = "Permission caméra refusée : la réception rapide en a besoin. Si aucune demande ne s'affiche plus, " +
                    "l'accorder dans les réglages de l'application.",
            )
        }
    }

    fun setForeground(fg: Boolean) {
        if (foreground == fg) return
        foreground = fg
        viewModelScope.launch(ctl) {
            // Session finalisée (fin ou écran de fin) : pipeline arrêté, ni pause ni reprise.
            if (!FastLifecycle.pauseResumeAllowed(engine.isOpen, _ui.value.phase)) return@launch
            try {
                // Arrière-plan : caméra relâchée, données rendues durables, temps actif arrêté.
                if (!fg) engine.pause() else if (!_ui.value.userPaused) engine.resume()
            } catch (e: Throwable) {
                setError(e)
            }
        }
        reconcileCamera()
    }

    fun setDisplayRotation(deg: Int) {
        displayRotationDeg = deg
    }

    fun setPreviewTexture(t: SurfaceTexture?) {
        preview = t
        reconcileCamera()
    }

    fun updateSettings(transform: (FastSettings) -> FastSettings) {
        val s = transform(_ui.value.settings)
        store.save(s)
        _ui.update { it.copy(settings = s) }
    }

    fun clearMessages() = _ui.update { it.copy(error = null, info = null) }

    private fun setError(e: Throwable) {
        Log.w(TAG, "action native", e)
        _ui.update { it.copy(error = NativeError.from(e).userText()) }
    }

    fun refreshSessions() {
        if (engine.isOpen) return
        viewModelScope.launch(ctl) {
            try {
                val l = engine.listSessions()
                _ui.update { it.copy(sessions = l.sessions.sortedByDescending { s -> s.lastModifiedUnixMs ?: 0 }, sessionsError = null) }
            } catch (e: Throwable) {
                _ui.update { it.copy(sessionsError = NativeError.from(e).userText()) }
            }
        }
    }

    /**
     * Ouvre la session native rapide et la caméra 4K (dès que l'aperçu existe). [simple] : parcours
     * grand public : réglages PAR DÉFAUT ([FastSettings]) quels que soient ceux enregistrés par
     * l'écran technique, et accord demandé pour chaque fichier annoncé ([ConsentGate]) ; la
     * configuration native est la même (acceptation `manual`, confirmée ici après « Recevoir »).
     */
    fun start(cameraId: String?, simple: Boolean = false) {
        if (engine.isOpen || _ui.value.phase == FastPhase.OPENING) return
        if (cameraId == null) {
            _ui.update { it.copy(error = "Aucune caméra arrière exploitable.") }
            return
        }
        val s = if (simple) FastSettings() else _ui.value.settings
        // Nouvelle session : la question est reposée ; les refus de cette ouverture de l'écran restent.
        consent.newSession()
        meter.reset()
        remeter.reset()
        supervisor.reset()
        _meter.value = null
        _ui.update {
            it.copy(
                phase = FastPhase.OPENING, cameraId = cameraId, userPaused = false, error = null, info = null,
                busy = "Ouverture de la session rapide…", final = null, export = ExportState.Idle, download = DownloadState.Idle,
                simple = simple, active = s, question = null, acceptError = null, sessionLost = false,
                resumeFailed = emptySet(), delivered = Delivered.File,
            )
        }
        viewModelScope.launch(ctl) {
            try {
                // Fermeture précédente encore en cours (fil de fond) : le magasin serait pris.
                if (!NativeCloser.awaitIdle(CLOSE_WAIT_MS)) {
                    throw VorqaluxException(VqStatus.E_STORE_IN_USE, "fermeture de la session précédente encore en cours")
                }
                // Copies vérifiées dont la session n'a pas pu être supprimée (processus arrêté).
                purgeSaved()
                val free = storage.freeBytes()
                sessionBudget = free
                val cfg = FastConfig(
                    frontThreads = s.frontThreads,
                    accept = FastConfig.ACCEPT_MANUAL,
                    diskBudgetBytes = if (free >= 0) free else null,
                )
                engine.open(cfg)
                val stamp = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(Date())
                var traceName: String? = null
                if (s.nativeTrace) {
                    val f = File(storage.traceDir, "ff1-$stamp.trace.jsonl")
                    try {
                        engine.startTrace(f)
                        traceName = f.name
                    } catch (e: Throwable) {
                        setError(e)
                    }
                }
                val appTrace = File(storage.traceDir, "ff1-$stamp.app.jsonl")
                val m = MetricsSampler(getApplication(), engine, appTrace, "application", { camera.statsJson() }) { d, _ ->
                    _ui.update { it.copy(device = d) }
                }
                m.start()
                sampler = m
                _ui.update { it.copy(phase = FastPhase.CAPTURE, busy = null, traceName = traceName, appTraceName = appTrace.name) }
                startPolling()
                reconcileCamera()
            } catch (e: Throwable) {
                Log.e(TAG, "ouverture de la session rapide", e)
                runCatching { engine.close() }
                _ui.update { it.copy(phase = FastPhase.SETUP, busy = null, active = null, error = NativeError.from(e).userText()) }
            }
        }
    }

    fun togglePause() {
        val paused = !_ui.value.userPaused
        _ui.update { it.copy(userPaused = paused) }
        viewModelScope.launch(ctl) {
            if (!FastLifecycle.pauseResumeAllowed(engine.isOpen, _ui.value.phase)) return@launch
            try {
                if (paused) engine.pause() else engine.resume()
            } catch (e: Throwable) {
                setError(e)
            }
        }
        reconcileCamera()
    }

    fun confirm(manifestId: String) {
        viewModelScope.launch(ctl) {
            try {
                engine.confirm(manifestId)
                _ui.update { it.copy(error = null) }
            } catch (e: Throwable) {
                val code = (e as? VorqaluxException)?.code
                if (code == VqStatus.E_INVALID_STATE && _ui.value.phase != FastPhase.CAPTURE) {
                    // Accord donné à l'instant où un autre fichier finissait : le SDK le refuse une fois la
                    // réception finalisée. Rien à montrer sur l'écran de fin.
                    Log.i(TAG, "accord après la fin de la réception : sans effet")
                    return@launch
                }
                setError(e)
                _ui.update { it.copy(resumeFailed = it.resumeFailed + manifestId) }
                // Parcours simple : l'échec doit se voir (étape « problème », « Réessayer »), sauf
                // si un autre fichier attendait à cet instant (deux émetteurs, E_UNKNOWN_SESSION) :
                // la confirmation est alors refaite quand ce fichier attend de nouveau.
                val transient = code == VqStatus.E_UNKNOWN_SESSION && _snapshot.value?.pendingManifest?.manifestId != manifestId
                if (_ui.value.simple && !transient) _ui.update { it.copy(acceptError = NativeError.from(e).userText()) }
            }
        }
    }

    /** Consentement du parcours simple : refus de cette ouverture de l'écran, question en cours. */
    private val consent = ConsentGate()

    /** Budget disque de la session ouverte (place libre à l'ouverture ; négatif : inconnu). */
    @Volatile private var sessionBudget = -1L

    private fun nowMs(): Long = System.nanoTime() / 1_000_000L

    /**
     * Nouvelle ouverture de l'écran simple « Recevoir » : les fichiers refusés lors d'une
     * ouverture précédente seront de nouveau proposés.
     */
    fun beginSimpleScreen() {
        consent.newScreen()
        _ui.update { it.copy(refused = emptySet(), question = null) }
    }

    /**
     * Fichier annoncé ([FastSnapshot.pendingManifest]). Parcours simple : « Recevoir ce
     * fichier ? », message de place, reprise sans question d'un fichier déjà accepté, ou rien
     * pour un fichier refusé. Écran technique : cette reprise seulement ([ConsentGate]). Rien
     * après la publication d'un fichier (l'émetteur peut passer au suivant) ni hors capture.
     */
    private fun askConsent(snap: FastSnapshot) {
        val u = _ui.value
        if (u.phase != FastPhase.CAPTURE) return
        val a = consent.onSnapshot(snap, u.simple, u.question, nowMs()) { SimpleReceive.spaceForConsent(storage.freeBytes(), sessionBudget) }
        if (a == ConsentAction.None) return
        _ui.update { it.copy(question = a.questionAfter(it.question)) }
        if (a is ConsentAction.Confirm) {
            Log.i(TAG, "fichier déjà accepté, confirmation sans question")
            confirm(a.manifestId)
        }
    }

    /**
     * « Recevoir » sur la question du fichier [manifestId] : confirmation, seulement si cette
     * question est encore posée et ce fichier encore celui qui attend.
     */
    fun acceptAnnounced(manifestId: String) {
        // Retrait atomique : seulement si c'est encore cette question qui est posée.
        val q = _ui.getAndUpdate { if (it.question?.manifest?.manifestId == manifestId) it.copy(question = null) else it }
            .question?.takeIf { it.manifest.manifestId == manifestId } ?: return
        // Retenu pour la session : si un autre fichier attend à cet instant (deux émetteurs), la
        // confirmation est refaite dès que celui-ci attend de nouveau (ConsentGate).
        val waiting = _snapshot.value?.pendingManifest?.manifestId == manifestId
        consent.accept(manifestId, nowMs(), confirmSent = waiting)
        Log.i(TAG, "parcours simple : fichier accepté par l'utilisateur (${q.manifest.fileSize} octets)")
        if (waiting) confirm(manifestId)
    }

    /**
     * « Refuser » : retour à la recherche sans quitter l'écran ; ce fichier n'est plus proposé
     * pendant cette ouverture de l'écran. Rien n'est écrit (la session native n'a pas de refus :
     * le fichier reste en attente dans le cœur, sans écriture).
     */
    fun refuseAnnounced(manifestId: String) {
        _ui.value.question?.takeIf { it.manifest.manifestId == manifestId } ?: return
        consent.refuse(manifestId)
        Log.i(TAG, "parcours simple : fichier refusé par l'utilisateur")
        _ui.update {
            it.copy(
                question = it.question?.takeIf { q -> q.manifest.manifestId != manifestId },
                refused = consent.refusedIds(),
            )
        }
    }

    /** Message de place insuffisante sur le fichier [manifestId] : « Réessayer » ou « Annuler », la session est fermée. */
    fun closeSpaceQuestion(manifestId: String) {
        val q = _ui.getAndUpdate { if (it.question?.manifest?.manifestId == manifestId) it.copy(question = null) else it }
            .question?.takeIf { it.manifest.manifestId == manifestId } ?: return
        consent.dismiss(q.manifest.manifestId)
        leave()
    }

    fun refocus() = camera.refocus()

    /** Quitte : caméra relâchée, mesures et trace fermées, handle détruit (tout est durable). */
    fun leave() {
        pollJob?.cancel()
        pollJob = null
        _ui.update { it.copy(busy = "Fermeture de la session rapide…") }
        viewModelScope.launch(ctl) {
            // Un sondage lancé par une ouverture encore en cours au moment de l'appel est arrêté aussi.
            pollJob?.cancel()
            pollJob = null
            // Copie dans Téléchargements en cours : menée à son terme avant de fermer (« Terminer »
            // pendant la copie ne doit pas la perdre).
            downloadJob?.join()
            closeAll()
            purgeSaved()
            _snapshot.value = null
            _meter.value = null
            _ui.update { it.copy(phase = FastPhase.SETUP, busy = null, userPaused = false, active = null, question = null, acceptError = null, sessionLost = false) }
            refreshSessions()
        }
    }

    private fun closeAll() {
        camera.stop()
        sampler?.stop()
        sampler = null
        try {
            engine.stopTraceAndClose()
        } catch (e: Throwable) {
            setError(e)
        }
    }

    private fun startPolling() {
        pollJob?.cancel()
        pollJob = viewModelScope.launch(Dispatchers.Default) {
            while (isActive) {
                val snap = try {
                    engine.snapshot()
                } catch (e: Throwable) {
                    Log.w(TAG, "instantané illisible", e)
                    // Pas pendant une fermeture voulue : le sondage est annulé avant.
                    if (isActive) _ui.update { it.afterSnapshotFailure(e) }
                    null
                }
                // Sondage arrêté pendant la lecture (« Annuler ») : instantané ignoré.
                if (snap != null && isActive) {
                    _snapshot.value = snap
                    val nowMs = System.nanoTime() / 1_000_000L
                    _meter.value = meter.update(nowMs, MeterSample.of(snap))
                    // Mode de secours (exposition automatique verrouillée) : aucune remise de
                    // symbole depuis 5 s (puis 10, 20), la mesure est refaite (l'écran n'était
                    // peut-être pas visé) ; jamais pendant une question à l'utilisateur.
                    val cs = camera.status.value
                    val u = _ui.value
                    val capturing = cs.phase == FastCameraPhase.RUNNING && u.phase == FastPhase.CAPTURE && u.question == null
                    if (cs.plan?.manualExposure == false && remeter.update(nowMs, capturing, snap.ingest.symbols)) {
                        camera.remeter()
                    }
                    // Mise au point (séance du 2026-12-20) : figée seulement une fois le signal vu,
                    // rebalayée sans signal depuis un point figé ; chien de garde des images
                    // (CameraSupervisor). En secours, la nouvelle mesure ci-dessus relâche le point.
                    val dec = supervisor.poll(
                        nowMs, cs, camera.isRunning, u.phase == FastPhase.CAPTURE,
                        camera.imagesReceived.get(), snap.states.decoded, snap.ingest.symbols,
                    )
                    when (dec.focus) {
                        FocusKeeper.Action.LOCK -> camera.lockFocus()
                        FocusKeeper.Action.RESCAN -> camera.rescanFocus()
                        FocusKeeper.Action.NONE -> Unit
                    }
                    when (dec.watchdog) {
                        FrameWatchdog.Action.RESTART -> restartStalledCamera(dec.startSeq)
                        FrameWatchdog.Action.GIVE_UP -> camera.reportStall("aucune image de la caméra après ${FrameWatchdog.MAX_RESTARTS} relances")
                        FrameWatchdog.Action.NONE -> Unit
                    }
                    if (snap.isVerifiedComplete && _ui.value.phase == FastPhase.CAPTURE) onComplete() else askConsent(snap)
                }
                delay(POLL_MS)
            }
        }
    }

    /** Fichier publié : caméra arrêtée, finalisation (SHA-256 relu sur disque), écran de fin. */
    private fun onComplete() {
        _ui.update { it.copy(phase = FastPhase.FINALIZING, busy = "Vérification SHA-256 du fichier complet…", question = null) }
        reconcileCamera()
        viewModelScope.launch(ctl) {
            // Session déjà fermée (« Annuler » au même moment) : pas de finalisation, et la phase
            // de fin posée ci-dessus ne doit pas rester.
            if (!engine.isOpen) {
                _ui.update { if (it.phase == FastPhase.FINALIZING) it.copy(phase = FastPhase.SETUP, busy = null) else it }
                return@launch
            }
            camera.stop()
            val fin = try {
                engine.finalizeFile()
            } catch (e: Throwable) {
                setError(e)
                null
            }
            if (fin != null) _snapshot.value = fin.snapshot
            Log.i(TAG, "fin : ${fin?.status} ${fin?.reason} sha256_relu=${fin?.finalFile?.sha256Reread}")
            val delivered = classifyDelivered(fin)
            _ui.update { it.copy(phase = FastPhase.DONE, final = fin, busy = null, delivered = delivered) }
            val u = _ui.value
            if (ReceivedSave.autoSave(Build.VERSION.SDK_INT, u.simple, fin?.passed == true, u.download != DownloadState.Idle)) {
                saveToDownloads()
            }
        }
    }

    /**
     * Sens du fichier reçu (ADR 0019), rendu par le cœur ([DeliveredContent.sdkCore]) sur le début
     * du fichier final du stockage privé, lu ici avant toute copie et avant toute suppression de
     * la session : même chemin sous Android 8 et 9 (le texte ou le lien s'affiche avant
     * « Enregistrer ») que sous Android 10 et plus. Seulement pour un fichier vérifié (SHA-256
     * relu égal au manifeste) ; rien n'est ouvert ni copié ici. Fil : ctl.
     */
    private fun classifyDelivered(fin: FastFinal?): Delivered {
        val ff = fin?.finalFile
        val d = DeliveredContent.forFinal(fin?.passed == true, ff?.safeName, ff?.path?.let(::File), DeliveredContent.sdkCore)
        Log.i(TAG, "contenu livré : ${d.javaClass.simpleName}")
        return d
    }

    /**
     * Copie automatique du fichier reçu et vérifié dans Téléchargements (Android 10 et plus), hors
     * du fil principal. Copie vérifiée : la session privée sera supprimée à la fermeture ([cleanup]).
     * Échec : message simple et repli « Enregistrer » ; le fichier reçu reste dans le stockage privé.
     */
    private fun saveToDownloads() {
        if (Build.VERSION.SDK_INT < ReceivedSave.DOWNLOADS_MIN_SDK) return
        val ff = _ui.value.final?.finalFile ?: return
        val expected = ff.manifestSha256 ?: ff.sha256
        val name = ReceivedSave.displayName(ff.safeName)
        val mime = ReceivedSave.mimeType(name) { MimeTypeMap.getSingleton().getMimeTypeFromExtension(it) }
        _ui.update { it.copy(download = DownloadState.Running("copie", 0, ff.size)) }
        downloadJob = viewModelScope.launch(Dispatchers.IO) {
            val job = currentCoroutineContext()[Job]
            try {
                val copy = DownloadsSave.save(
                    getApplication<Application>().contentResolver, File(ff.path), name, mime, expected,
                    { phase, done, total -> _ui.update { it.copy(download = DownloadState.Running(phase, done, total)) } },
                    { job?.isActive == false },
                )
                markSaved(ff.manifestId ?: _ui.value.final?.snapshot?.manifest?.manifestId, copy.result.verified)
                Log.i(TAG, "copie dans Téléchargements vérifiée (${copy.result.bytesWritten} octets, type $mime, renommée : ${ReceivedSave.renamed(name, copy.displayName)})")
                _ui.update { it.copy(download = DownloadState.Saved(copy.uri, copy.displayName, copy.mimeType, name, copy.result)) }
            } catch (e: Throwable) {
                Log.w(TAG, "copie dans Téléchargements", e)
                val f = if (e is CopyMismatchException) ReceivedSave.Failure.MISMATCH else ReceivedSave.failureOf(e.message)
                _ui.update { it.copy(download = DownloadState.Failed(f, e.message ?: e.javaClass.simpleName)) }
            }
        }
    }

    /** Copie vérifiée dans le parcours simple : session privée à supprimer dès qu'elle sera fermée. */
    private fun markSaved(manifestId: String?, verified: Boolean) {
        if (manifestId == null || !ReceivedSave.dropPrivateCopy(_ui.value.simple, verified)) return
        cleanup.add(manifestId)
        // Session déjà fermée (« Terminer » pendant la copie) : suppression tout de suite.
        viewModelScope.launch(ctl) { purgeSaved() }
    }

    /**
     * Supprime du stockage privé les sessions dont le fichier a été copié et vérifié ailleurs.
     * Sans effet tant que la session native est ouverte (le cœur refuserait). Seule une session
     * FINALISÉE est supprimée : une session du même fichier reprise entre-temps et encore
     * incomplète est gardée (la reprise d'un transfert interrompu ne doit rien perdre). Fil : ctl
     * ou fermeture en arrière-plan, jamais le fil principal.
     */
    private fun purgeSaved() {
        if (engine.isOpen) return
        val pending = cleanup.pending()
        if (pending.isEmpty()) return
        val stored = try {
            engine.listSessions().sessions.associateBy { it.manifestId }
        } catch (e: Throwable) {
            Log.w(TAG, "liste des sessions avant suppression", e)
            return
        }
        for (id in pending) {
            val s = stored[id]
            if (!ReceivedSave.purgeAllowed(exists = s != null, finalized = s?.finalized == true)) {
                cleanup.done(id)
                Log.i(TAG, "session gardée : fichier de nouveau en cours de réception")
                continue
            }
            try {
                val existed = s != null && engine.deleteSession(id)
                cleanup.done(id)
                Log.i(TAG, "copie vérifiée : session supprimée du stockage privé (existait : $existed)")
            } catch (e: Throwable) {
                Log.w(TAG, "suppression de la session après copie", e)
            }
        }
    }

    fun exportTo(uri: Uri) {
        val ff = _ui.value.final?.finalFile ?: _snapshot.value?.finalFile ?: return
        val expected = ff.manifestSha256 ?: ff.sha256
        _ui.update { it.copy(export = ExportState.Running("copie", 0, ff.size)) }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val res: ExportResult = SafExport.export(getApplication<Application>().contentResolver, File(ff.path), uri, expected) { phase, done, total ->
                    _ui.update { it.copy(export = ExportState.Running(phase, done, total)) }
                }
                markSaved(ff.manifestId ?: _ui.value.final?.snapshot?.manifest?.manifestId, res.verified)
                _ui.update { it.copy(export = ExportState.Finished(res, uri)) }
            } catch (e: Throwable) {
                _ui.update { it.copy(export = ExportState.Failed(e.message ?: e.javaClass.simpleName)) }
            }
        }
    }

    // ------------------------------------------------------------------ caméra

    private fun shouldRunCamera(): Boolean {
        val u = _ui.value
        return u.phase == FastPhase.CAPTURE && foreground && u.permissionGranted && engine.isOpen &&
            !u.userPaused && preview != null && u.cameraId != null
    }

    private fun reconcileCamera() {
        viewModelScope.launch(ctl) { reconcileNow() }
    }

    /**
     * Démarre, arrête ou relance la caméra selon l'état AU MOMENT de l'exécution (fil ctl) : une
     * texture d'aperçu remplacée entre-temps (rotation : null puis nouvelle avant l'exécution)
     * relance la caméra sur la nouvelle ([FastLifecycle.cameraAction]).
     */
    private fun reconcileNow() {
        val tex = preview
        when (FastLifecycle.cameraAction(shouldRunCamera(), camera.isRunning, tex, camera.previewTexture)) {
            FastLifecycle.CameraAction.START -> startCameraNow(tex)
            FastLifecycle.CameraAction.STOP -> {
                camera.stop()
                Log.i(TAG, "caméra rapide relâchée")
            }
            FastLifecycle.CameraAction.RESTART -> {
                Log.i(TAG, "texture d'aperçu remplacée : caméra rapide relancée")
                camera.stop()
                startCameraNow(tex)
            }
            FastLifecycle.CameraAction.NONE -> Unit
        }
    }

    private fun startCameraNow(tex: SurfaceTexture?) {
        val id = _ui.value.cameraId ?: return
        Log.i(TAG, "démarrage de la caméra rapide $id")
        camera.start(id, (_ui.value.active ?: _ui.value.settings).capture(), tex)
    }

    /**
     * Chien de garde : caméra sans image (ou ouverture trop longue), relancée (fil ctl) ;
     * seulement si c'est encore le démarrage [startSeq] qui a été jugé (une relance mise en file
     * pendant un arrêt lent ne tue pas le démarrage suivant).
     */
    private fun restartStalledCamera(startSeq: Int) {
        viewModelScope.launch(ctl) {
            if (!shouldRunCamera() || !camera.isRunning || camera.startSeq != startSeq) return@launch
            Log.w(TAG, "caméra rapide sans image (démarrage $startSeq) : relance")
            camera.stop()
            reconcileNow()
        }
    }

    private fun scheduleCameraRetry(why: String?) {
        if (!shouldRunCamera()) return
        if (cameraRetries >= CAMERA_RETRIES) {
            _ui.update {
                it.copy(
                    error = "Caméra indisponible après $CAMERA_RETRIES essais (${why ?: "erreur"}) : libérer la caméra " +
                        "(autre application), puis « Relancer la caméra ».",
                )
            }
            return
        }
        cameraRetries++
        val n = cameraRetries
        viewModelScope.launch(ctl) {
            delay(CAMERA_RETRY_MS * n)
            if (camera.status.value.phase == FastCameraPhase.ERROR && shouldRunCamera()) {
                Log.i(TAG, "caméra rapide en erreur ($why) : nouvel essai $n/$CAMERA_RETRIES")
                camera.stop()
                reconcileCamera()
            }
        }
    }

    /** Bouton « Relancer la caméra » : arrêt de la caméra en erreur puis redémarrage. */
    fun restartCamera() {
        cameraRetries = 0
        _ui.update { it.copy(error = null) }
        viewModelScope.launch(ctl) {
            if (camera.status.value.phase == FastCameraPhase.ERROR) camera.stop()
            reconcileCamera()
        }
    }

    /** Vrai pendant une capture réelle (écran maintenu allumé). */
    fun capturing(s: FastCameraStatus): Boolean = s.phase != FastCameraPhase.IDLE && s.phase != FastCameraPhase.ERROR && camera.isRunning

    override fun onCleared() {
        pollJob?.cancel()
        // Fermeture BLOQUANTE (caméra, mesures, vidage du pipeline natif) : jamais sur le fil
        // principal ; une ouverture suivante attend sa fin (NativeCloser.awaitIdle).
        NativeCloser.submit {
            closeAll()
            purgeSaved()
        }
        super.onCleared()
    }

    companion object {
        private const val TAG = "VQ-FastVM"
        /** Magasin des sessions FF1 (distinct de celui du mode P0). */
        const val STORE_DIR = "receiver-ff1"
        /** Rafraîchissement de l'interface : 4 Hz. */
        const val POLL_MS = 250L
        /** Nouveaux essais automatiques après une erreur caméra, espacés de 2, 4 puis 6 s. */
        const val CAMERA_RETRIES = 3
        const val CAMERA_RETRY_MS = 2_000L
        /** Attente maximale d'une fermeture précédente avant l'ouverture. */
        const val CLOSE_WAIT_MS = 30_000L

    }
}
