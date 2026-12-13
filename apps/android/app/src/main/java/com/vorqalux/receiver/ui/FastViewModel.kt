package com.vorqalux.receiver.ui

import android.app.Application
import android.content.Context
import android.graphics.SurfaceTexture
import android.net.Uri
import android.util.Log
import androidx.core.content.edit
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.vorqalux.receiver.camera.FastCamera
import com.vorqalux.receiver.camera.FastCameraPhase
import com.vorqalux.receiver.camera.FastCameraStatus
import com.vorqalux.receiver.camera.FastCaptureSettings
import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.FastFinal
import com.vorqalux.receiver.core.FastManifest
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.core.NativeError
import com.vorqalux.receiver.core.StoredSession
import com.vorqalux.receiver.engine.AppStorage
import com.vorqalux.receiver.engine.DeviceReading
import com.vorqalux.receiver.engine.ExportResult
import com.vorqalux.receiver.engine.FastEngine
import com.vorqalux.receiver.engine.MetricsSampler
import com.vorqalux.receiver.engine.NativeCloser
import com.vorqalux.receiver.engine.SafExport
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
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
     * (docs/reports/FF1_L8_banc_S24.md, banc sans caméra ; à remesurer dans l'application).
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
    val traceName: String? = null,
    val appTraceName: String? = null,
    val device: DeviceReading? = null,
    val permissionGranted: Boolean = false,
    /** La dernière demande de permission caméra a été refusée (réglages de l'application proposés). */
    val permissionDenied: Boolean = false,
    /**
     * Session du parcours simple (« Recevoir » de l'accueil) : réglages par défaut, fichier
     * annoncé accepté sans confirmation sauf question ([question]).
     */
    val simple: Boolean = false,
    /** Réglages de la session ouverte (null hors session). */
    val active: FastSettings? = null,
    /** Question du parcours simple en attente (fichier volumineux, place insuffisante). */
    val question: AcceptQuestion? = null,
    /** Parcours simple : l'acceptation du fichier annoncé a échoué (détail technique). */
    val acceptError: String? = null,
)

/** Question posée avant d'accepter un fichier annoncé, dans le parcours simple. */
data class AcceptQuestion(val manifest: FastManifest, val decision: AutoAccept.Decision, val freeBytes: Long)

/**
 * Coordination du mode rapide FF1 : session native ([FastEngine]), caméra 4K ([FastCamera]),
 * relevé à 1 Hz ([MetricsSampler]), instantanés à 4 Hz, fin et export. Le mode P0 ([AppViewModel])
 * n'est pas touché : magasin distinct (`files/receiver-ff1`), caméra distincte.
 */
class FastViewModel(app: Application) : AndroidViewModel(app) {
    private val store = FastSettingsStore(app)
    private val storage = AppStorage(app)
    val engine = FastEngine(File(app.filesDir, STORE_DIR))
    val camera = FastCamera(app) { y, w, h, rs, ps, ts, dropped -> engine.submit(y, w, h, rs, ps, ts, -1L, dropped) }

    private val _ui = MutableStateFlow(FastUiState(settings = store.load()))
    val ui: StateFlow<FastUiState> = _ui

    private val _snapshot = MutableStateFlow<FastSnapshot?>(null)
    val snapshot: StateFlow<FastSnapshot?> = _snapshot

    val cameraStatus: StateFlow<FastCameraStatus> = camera.status

    /** Progression en temps réel (symboles collectés), rythme et signal ; null hors session. */
    private val meter = ReceiveMeter()
    private val _meter = MutableStateFlow<MeterView?>(null)
    val meterView: StateFlow<MeterView?> = _meter

    @OptIn(ExperimentalCoroutinesApi::class)
    private val ctl = Dispatchers.IO.limitedParallelism(1)

    private var pollJob: Job? = null
    private var sampler: MetricsSampler? = null
    private var preview: SurfaceTexture? = null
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
     * l'écran technique, et fichier annoncé accepté sans confirmation sauf question
     * ([AutoAccept]) ; la configuration native est la même (acceptation `manual`, confirmée ici).
     */
    fun start(cameraId: String?, simple: Boolean = false) {
        if (engine.isOpen || _ui.value.phase == FastPhase.OPENING) return
        if (cameraId == null) {
            _ui.update { it.copy(error = "Aucune caméra arrière exploitable.") }
            return
        }
        val s = if (simple) FastSettings() else _ui.value.settings
        decidedManifest = null
        meter.reset()
        _meter.value = null
        _ui.update {
            it.copy(
                phase = FastPhase.OPENING, cameraId = cameraId, userPaused = false, error = null, info = null,
                busy = "Ouverture de la session rapide…", final = null, export = ExportState.Idle,
                simple = simple, active = s, question = null, acceptError = null,
            )
        }
        viewModelScope.launch(ctl) {
            try {
                // Fermeture précédente encore en cours (fil de fond) : le magasin serait pris.
                if (!NativeCloser.awaitIdle(CLOSE_WAIT_MS)) error("[STORE_IN_USE] fermeture de la session précédente encore en cours")
                val free = storage.freeBytes()
                val cfg = FastConfig(
                    frontThreads = s.frontThreads,
                    accept = FastConfig.ACCEPT_MANUAL,
                    diskBudgetBytes = if (free >= 0) free else null,
                )
                engine.open(cfg.toJson())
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
                setError(e)
                // Parcours simple : l'échec doit se voir (étape « problème », « Réessayer »).
                if (_ui.value.simple) _ui.update { it.copy(acceptError = NativeError.from(e).userText()) }
            }
        }
    }

    /** Dernier fichier annoncé déjà traité par l'acceptation automatique (un seul passage par fichier). */
    @Volatile private var decidedManifest: String? = null

    /**
     * Parcours simple : fichier annoncé ([FastSnapshot.pendingManifest]) accepté tout de suite, ou
     * question si [AutoAccept] l'exige. Rien après la publication d'un fichier (l'émetteur peut
     * passer au suivant) ni hors capture.
     */
    private fun autoAccept(snap: FastSnapshot) {
        val u = _ui.value
        if (!u.simple || u.phase != FastPhase.CAPTURE || snap.finalFile != null) return
        val m = snap.pendingManifest?.takeIf { snap.state == "AWAIT_CONFIRMATION" }
        // Question devenue sans objet (l'émetteur est passé à un autre fichier, ou plus rien
        // n'attend) : elle est retirée, pour ne pas confirmer ni fermer à tort.
        u.question?.let { q -> if (q.manifest.manifestId != m?.manifestId) _ui.update { it.copy(question = null) } }
        if (m == null || m.manifestId == decidedManifest) return
        decidedManifest = m.manifestId
        val free = storage.freeBytes()
        when (val d = AutoAccept.decide(m.fileSize, free)) {
            AutoAccept.Decision.ACCEPT -> {
                Log.i(TAG, "parcours simple : fichier annoncé accepté sans question (${m.fileSize} octets, $free libres)")
                confirm(m.manifestId)
            }
            else -> _ui.update { it.copy(question = AcceptQuestion(m, d, free)) }
        }
    }

    /** Réponse à la question du parcours simple : accepter, ou quitter la session. */
    fun answerQuestion(accept: Boolean) {
        val q = _ui.value.question ?: return
        _ui.update { it.copy(question = null) }
        if (!accept) {
            leave()
        } else if (_snapshot.value?.pendingManifest?.manifestId == q.manifest.manifestId) {
            // Seulement si ce fichier est encore celui qui attend.
            confirm(q.manifest.manifestId)
        }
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
            closeAll()
            _snapshot.value = null
            _meter.value = null
            _ui.update { it.copy(phase = FastPhase.SETUP, busy = null, userPaused = false, active = null, question = null, acceptError = null) }
            refreshSessions()
        }
    }

    private fun closeAll() {
        camera.stop()
        sampler?.stop()
        sampler = null
        try {
            engine.stopTrace()
            engine.close()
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
                    null
                }
                // Sondage arrêté pendant la lecture (« Annuler ») : instantané ignoré.
                if (snap != null && isActive) {
                    _snapshot.value = snap
                    _meter.value = meter.update(System.nanoTime() / 1_000_000L, MeterSample.of(snap))
                    if (snap.isVerifiedComplete && _ui.value.phase == FastPhase.CAPTURE) onComplete() else autoAccept(snap)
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
            _ui.update { it.copy(phase = FastPhase.DONE, final = fin, busy = null) }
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
        viewModelScope.launch(ctl) {
            val run = shouldRunCamera()
            if (run && !camera.isRunning) {
                val id = _ui.value.cameraId ?: return@launch
                Log.i(TAG, "démarrage de la caméra rapide $id")
                camera.start(id, (_ui.value.active ?: _ui.value.settings).capture(), preview)
            } else if (!run && camera.isRunning) {
                camera.stop()
                Log.i(TAG, "caméra rapide relâchée")
            }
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
        NativeCloser.submit { closeAll() }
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
