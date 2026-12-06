package com.vorqalux.receiver.ui

import android.app.Application
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.vorqalux.receiver.camera.Camera2Source
import com.vorqalux.receiver.camera.CameraInfo
import com.vorqalux.receiver.camera.CameraStats
import com.vorqalux.receiver.camera.CameraStatus
import com.vorqalux.receiver.camera.CaptureMode
import com.vorqalux.receiver.camera.CaptureModes
import com.vorqalux.receiver.camera.ControlSettings
import com.vorqalux.receiver.camera.ReceptionMode
import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.core.NativeConfig
import com.vorqalux.receiver.core.NativeError
import com.vorqalux.receiver.core.Snapshot
import com.vorqalux.receiver.core.StoredSession
import com.vorqalux.receiver.engine.AppStorage
import com.vorqalux.receiver.engine.ExportResult
import com.vorqalux.receiver.engine.FrameDumpDir
import com.vorqalux.receiver.engine.FrameDumps
import com.vorqalux.receiver.engine.NativeLoad
import com.vorqalux.receiver.engine.ReceiverEngine
import com.vorqalux.receiver.engine.SafExport
import com.vorqalux.receiver.engine.Settings
import com.vorqalux.receiver.engine.SettingsStore
import com.vorqalux.receiver.engine.StreamCopy
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileInputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

enum class Screen { HOME, CAPTURE, DONE, SESSIONS, SETTINGS, DIAGNOSTICS, FAST }

sealed interface ExportState {
    data object Idle : ExportState
    data class Running(val phase: String, val done: Long, val total: Long) : ExportState
    data class Finished(val result: ExportResult, val uri: Uri) : ExportState
    data class Failed(val message: String) : ExportState
}

data class UiState(
    val screen: Screen = Screen.HOME,
    val native: NativeLoad? = null,
    val settings: Settings = Settings(),
    val cameras: List<CameraInfo> = emptyList(),
    val camerasError: String? = null,
    val sessions: List<StoredSession> = emptyList(),
    val sessionsError: String? = null,
    val freeBytes: Long = -1,
    val totalBytes: Long = -1,
    val engineOpen: Boolean = false,
    val engineError: String? = null,
    val actionError: String? = null,
    val actionInfo: String? = null,
    val userPaused: Boolean = false,
    val busy: String? = null,
    val export: ExportState = ExportState.Idle,
    val thermalStatus: Int = -1,
    val permissionGranted: Boolean = false,
    /** La demande de permission a reçu une réponse dans cette exécution. */
    val permissionAsked: Boolean = false,
    val displayRotationDeg: Int = 0,
    val traceFile: String? = null,
    val traceFiles: List<File> = emptyList(),
    /** Enregistrement d'images en cours (nom du dossier), et enregistrements présents. */
    val frameDumpDir: String? = null,
    val frameDumps: List<FrameDumpDir> = emptyList(),
) {
    val nativeOk: Boolean get() = native is NativeLoad.Ok

    /** Caméra retenue : celle des réglages si elle existe, sinon l'arrière principale. */
    val camera: CameraInfo?
        get() = cameras.firstOrNull { it.id == settings.cameraId } ?: CameraInfo.defaultCamera(cameras)

    /** Mode de capture retenu pour le mode de réception courant. */
    val captureMode: CaptureMode?
        get() = camera?.let { CaptureModes.forReception(settings.receptionMode, it.modes, settings.modeId) }
}

/**
 * Coordination de l'application : handle natif, caméra, instantanés (5 Hz), navigation, export.
 * Aucune grandeur de réception n'est calculée ici : tout vient de nativeSnapshotJson.
 */
class AppViewModel(app: Application) : AndroidViewModel(app) {
    private val settingsStore = SettingsStore(app)
    val storage = AppStorage(app)
    val engine = ReceiverEngine(storage.storeDir)
    val camera = Camera2Source(app, engine)

    private val _ui = MutableStateFlow(UiState(settings = settingsStore.load()))
    val ui: StateFlow<UiState> = _ui

    private val _snapshot = MutableStateFlow<Snapshot?>(null)
    val snapshot: StateFlow<Snapshot?> = _snapshot

    private val _cameraStats = MutableStateFlow<CameraStats?>(null)
    val cameraStats: StateFlow<CameraStats?> = _cameraStats

    val cameraStatus: StateFlow<CameraStatus> = camera.status

    @OptIn(ExperimentalCoroutinesApi::class)
    private val camCtl = Dispatchers.IO.limitedParallelism(1)

    private var pollJob: Job? = null
    private var previewTexture: SurfaceTexture? = null
    private var foreground = false
    private var lastLogMs = 0L
    private var thermalListener: Any? = null

    init {
        viewModelScope.launch(Dispatchers.Default) {
            val load = ReceiverEngine.load()
            if (load is NativeLoad.Ok) Log.i(TAG, "libvq_ffi chargée : ${load.raw}")
            _ui.update { it.copy(native = load) }
        }
        refreshCameras()
        refreshStorage()
        refreshSessions()
        registerThermal()
    }

    // ------------------------------------------------------------------ état général

    fun setPermissionGranted(granted: Boolean, asked: Boolean = false) {
        val before = _ui.value.permissionGranted
        _ui.update { it.copy(permissionGranted = granted, permissionAsked = it.permissionAsked || asked) }
        if (granted && !before) refreshCameras()
        reconcileCamera()
    }

    fun setForeground(fg: Boolean) {
        if (foreground == fg) return
        foreground = fg
        viewModelScope.launch {
            if (!engine.isOpen) return@launch
            try {
                if (!fg) {
                    // Arrière-plan : caméra relâchée, tampons rendus durables, temps actif arrêté.
                    engine.pause()
                    engine.flush()
                } else if (!_ui.value.userPaused) {
                    engine.resume()
                }
            } catch (e: Exception) {
                setActionError(e)
            }
        }
        reconcileCamera()
    }

    fun setDisplayRotation(deg: Int) {
        if (_ui.value.displayRotationDeg == deg) return
        _ui.update { it.copy(displayRotationDeg = deg) }
        camera.setDisplayRotation(deg)
    }

    fun setPreviewTexture(t: SurfaceTexture?) {
        previewTexture = t
        reconcileCamera()
    }

    fun navigate(s: Screen) {
        when (s) {
            Screen.SESSIONS, Screen.HOME -> {
                refreshSessions()
                refreshStorage()
            }
            Screen.SETTINGS -> {
                refreshTraces()
                refreshFrameDumps()
            }
            else -> Unit
        }
        _ui.update { it.copy(screen = s, actionError = null, actionInfo = null) }
    }

    fun clearMessages() = _ui.update { it.copy(actionError = null, actionInfo = null) }

    private fun setActionError(e: Throwable) {
        Log.w(TAG, "action native", e)
        _ui.update { it.copy(actionError = NativeError.from(e).userText()) }
    }

    fun refreshCameras() {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val mgr = getApplication<Application>().getSystemService(CameraManager::class.java)
                val list = CameraInfo.probeAll(mgr)
                _ui.update { it.copy(cameras = list, camerasError = if (list.isEmpty()) "aucune caméra exploitable" else null) }
            } catch (e: Exception) {
                _ui.update { it.copy(camerasError = "énumération des caméras impossible : ${e.message}") }
            }
        }
    }

    fun refreshStorage() {
        viewModelScope.launch(Dispatchers.IO) {
            _ui.update { it.copy(freeBytes = storage.freeBytes(), totalBytes = storage.totalBytes()) }
        }
    }

    fun refreshSessions() {
        if (_ui.value.native !is NativeLoad.Ok && _ui.value.native != null) return
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val list = engine.listSessions()
                _ui.update {
                    it.copy(sessions = list.sessions.sortedByDescending { s -> s.lastModifiedUnixMs ?: 0 }, sessionsError = null)
                }
            } catch (e: Throwable) {
                _ui.update { it.copy(sessionsError = NativeError.from(e).userText()) }
            }
        }
    }

    fun refreshTraces() {
        viewModelScope.launch(Dispatchers.IO) { _ui.update { it.copy(traceFiles = storage.traceFiles()) } }
    }

    fun refreshFrameDumps() {
        viewModelScope.launch(Dispatchers.IO) { _ui.update { it.copy(frameDumps = FrameDumps.list(storage.framesDir)) } }
    }

    /** Supprime les images caméra enregistrées (sauf l'enregistrement en cours). */
    fun deleteFrameDumps() {
        viewModelScope.launch(Dispatchers.IO) {
            val n = FrameDumps.deleteAll(storage.framesDir, _ui.value.frameDumpDir)
            _ui.update {
                it.copy(frameDumps = FrameDumps.list(storage.framesDir), actionInfo = "Enregistrements d'images supprimés : $n.")
            }
        }
    }

    fun updateSettings(transform: (Settings) -> Settings) {
        val old = _ui.value.settings
        val s = transform(old)
        settingsStore.save(s)
        _ui.update { it.copy(settings = s) }
        if (camera.isRunning) {
            val camChanged = old.cameraId != s.cameraId || old.modeId != s.modeId || old.receptionMode != s.receptionMode
            if (camChanged) {
                restartCamera()
            } else {
                camera.updateControls(controlSettings(s))
            }
        }
    }

    private fun controlSettings(s: Settings): ControlSettings = ControlSettings(
        manual = s.receptionMode == ReceptionMode.MANUAL && _ui.value.camera?.manualSensor == true,
        manualExposureNs = s.manualExposureNs,
        manualIso = s.manualIso,
        exposureCapNs = if (s.receptionMode == ReceptionMode.MANUAL) null else s.exposureCapNs,
    )

    // ------------------------------------------------------------------ session de réception

    /** Ouvre la session native et l'écran de capture ; [resumeId] = reprise explicite. */
    fun startCapture(resumeId: String? = null, finalized: Boolean = false) {
        if (!_ui.value.nativeOk) return
        _ui.update {
            it.copy(
                screen = if (finalized) Screen.DONE else Screen.CAPTURE,
                userPaused = false, engineError = null, actionError = null, actionInfo = null,
                busy = "Ouverture de la session…", export = ExportState.Idle,
            )
        }
        viewModelScope.launch {
            try {
                val s = _ui.value.settings
                val free = withContext(Dispatchers.IO) { storage.freeBytes() }
                // Images de diagnostic : budget borné globalement (cumul des enregistrements
                // présents, espace libre moins une réserve), retranché du budget des sessions
                // pour que les deux tiennent sur le disque.
                val dumpBudget = if (s.frameDumpEnabled) {
                    val existing = withContext(Dispatchers.IO) { FrameDumps.list(storage.framesDir).sumOf { it.bytes } }
                    FrameDumps.budget(existing, free)
                } else {
                    null
                }
                val sessionFree = if (free >= 0) free - (dumpBudget?.bytes ?: 0L) else free
                val cfg = NativeConfig(
                    diskBudgetBytes = if (sessionFree >= 0) NativeConfig.diskBudget(s.storageCapBytes, sessionFree) else s.storageCapBytes,
                    decodeThreads = if (s.receptionMode == ReceptionMode.STABLE) 1 else 2,
                )
                engine.open(cfg)
                engine.setThermalStatus(_ui.value.thermalStatus)
                if (s.traceEnabled) {
                    val stamp = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(Date())
                    val f = File(storage.traceDir, "trace-$stamp.jsonl")
                    engine.startTrace(f)
                    _ui.update { it.copy(traceFile = f.name) }
                }
                if (dumpBudget != null && dumpBudget.bytes <= 0) {
                    _ui.update { it.copy(actionInfo = "Enregistrement d'images non démarré : ${dumpBudget.refusal}.") }
                    Log.i(TAG, "enregistrement d'images non démarré : ${dumpBudget.refusal}")
                } else if (dumpBudget != null) {
                    // Diagnostic opt-in : un échec n'empêche pas la réception.
                    val dir = File(storage.framesDir, FrameDumps.dirName(Date()))
                    try {
                        engine.startFrameDump(dir, s.frameDumpEveryN, s.frameDumpMax, dumpBudget.bytes)
                        _ui.update { it.copy(frameDumpDir = dir.name) }
                        Log.i(
                            TAG,
                            "enregistrement d'images : ${dir.name}, 1 sur ${s.frameDumpEveryN}, au plus ${s.frameDumpMax} " +
                                "et ${dumpBudget.bytes} octets",
                        )
                    } catch (e: Throwable) {
                        setActionError(e)
                    }
                }
                if (resumeId != null) engine.resumeSession(resumeId)
                _ui.update { it.copy(engineOpen = true, busy = null) }
                startPolling()
                reconcileCamera()
            } catch (e: Throwable) {
                Log.e(TAG, "ouverture de session", e)
                _ui.update { it.copy(engineError = NativeError.from(e).userText(), busy = null) }
            }
        }
    }

    /** Quitte la capture : caméra relâchée, trace fermée, handle détruit (tout est durable). */
    fun leaveCapture() {
        _ui.update { it.copy(screen = Screen.HOME, busy = "Fermeture de la session…") }
        pollJob?.cancel()
        pollJob = null
        viewModelScope.launch {
            withContext(camCtl) { camera.stop() }
            try {
                engine.stopFrameDump()
                engine.stopTrace()
                engine.close()
            } catch (e: Throwable) {
                setActionError(e)
            }
            _snapshot.value = null
            _ui.update { it.copy(engineOpen = false, busy = null, traceFile = null, frameDumpDir = null) }
            refreshSessions()
            refreshStorage()
            refreshTraces()
            refreshFrameDumps()
        }
    }

    fun togglePause() {
        val paused = !_ui.value.userPaused
        _ui.update { it.copy(userPaused = paused) }
        viewModelScope.launch {
            try {
                if (paused) engine.pause() else engine.resume()
            } catch (e: Throwable) {
                setActionError(e)
            }
            reconcileCamera()
        }
    }

    fun confirm(manifestId: String) {
        viewModelScope.launch {
            try {
                engine.confirm(manifestId)
                _ui.update { it.copy(actionError = null) }
            } catch (e: Throwable) {
                setActionError(e)
            }
        }
    }

    fun reject(manifestId: String) {
        viewModelScope.launch {
            try {
                engine.reject(manifestId)
            } catch (e: Throwable) {
                setActionError(e)
            }
        }
    }

    /** Vérification SHA-256 finale explicite (idempotente ; la finalisation automatique est active). */
    fun finalizeNow() {
        _ui.update { it.copy(busy = "Vérification SHA-256 du fichier complet…") }
        viewModelScope.launch {
            try {
                engine.finalizeFile()
            } catch (e: Throwable) {
                setActionError(e)
            }
            _ui.update { it.copy(busy = null) }
        }
    }

    /** Toucher sur l'aperçu, converti en coordonnées du plan capteur. */
    fun focusAt(imageX: Double, imageY: Double) = camera.focusAt(imageX, imageY)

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
                if (snap != null) {
                    _snapshot.value = snap
                    if (camera.isRunning) camera.onScreenLockState(snap.screen.locked)
                    if (snap.isVerifiedComplete && _ui.value.screen == Screen.CAPTURE) {
                        _ui.update { it.copy(screen = Screen.DONE) }
                        reconcileCamera()
                    }
                }
                val st = if (camera.isRunning) camera.stats() else _cameraStats.value
                _cameraStats.value = st
                logPeriodic(snap, st)
                delay(POLL_MS)
            }
        }
    }

    private fun logPeriodic(s: Snapshot?, st: CameraStats?) {
        val now = SystemClock.elapsedRealtime()
        if (now - lastLogMs < 2_000 || s == null) return
        lastLogMs = now
        val f = s.frames
        Log.i(
            "VQ",
            "état=${s.state} images_traitées=${f.processed} verrouillées=${f.locked} " +
                "fps_traitement_5s=${Format.number(f.fpsProcessing5s)} fps_capteur_5s=${Format.number(f.fpsCaptureSensor5s)} " +
                "proc_ms_moy_5s=${Format.number(f.procMsAvg5s, 2)} proc_ms_max=${Format.number(f.procMsMax, 2)} " +
                "taille=${f.lastWidth}x${f.lastHeight} rot=${f.lastRotationDeg} expo_ns=${f.lastExposureNs} iso=${f.lastIso} " +
                "durée_image_ns=${f.lastFrameDurationNs} plafond=${st?.cap?.phase} plafond_ns=${st?.cap?.capNs} " +
                "secteur_hz=${st?.cap?.mains?.hz} plan=${st?.cap?.plan} cible=${Format.number(st?.cap?.targetLuma, 0)} figée=${st?.cap?.hold} " +
                "luma=${Format.number(st?.lastLuma, 0)} pose>plafond=${st?.cap?.resultsOverCap}/${st?.cap?.resultsSinceSwitch} " +
                "images_enr=${s.frameDump?.written}/${s.frameDump?.queued} abandon_enr=${s.frameDump?.droppedFull} " +
                "| app: images=${st?.imagesAcquired} abandonnées_retard=${st?.imagesDroppedLate} soumises=${st?.framesSubmitted} " +
                "fps_caméra=${Format.number(st?.cameraFps)} jni_ms=${Format.number(st?.lastJniCallMs, 2)} codes=${st?.returnCodes}",
        )
    }

    // ------------------------------------------------------------------ caméra

    private fun shouldRunCamera(): Boolean {
        val u = _ui.value
        return u.screen == Screen.CAPTURE && foreground && u.permissionGranted && u.engineOpen &&
            !u.userPaused && previewTexture != null && u.camera != null && u.captureMode != null
    }

    private fun reconcileCamera() {
        viewModelScope.launch(camCtl) {
            val run = shouldRunCamera()
            if (run && !camera.isRunning) {
                val u = _ui.value
                val info = u.camera ?: return@launch
                val mode = u.captureMode ?: return@launch
                val tex = previewTexture ?: return@launch
                Log.i(TAG, "démarrage caméra ${info.id} ${mode.label} rotation affichage ${u.displayRotationDeg}°")
                camera.start(info, mode, tex, u.displayRotationDeg, controlSettings(u.settings))
            } else if (!run && camera.isRunning) {
                camera.stop()
                Log.i(TAG, "caméra relâchée")
            }
        }
    }

    private fun restartCamera() {
        viewModelScope.launch(camCtl) { camera.stop() }
        reconcileCamera()
    }

    // ------------------------------------------------------------------ fin et export

    fun exportTo(uri: Uri) {
        val ff = _snapshot.value?.finalFile ?: return
        val expected = _snapshot.value?.manifest?.fileSha256 ?: ff.sha256
        _ui.update { it.copy(export = ExportState.Running("copie", 0, ff.size)) }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val res = SafExport.export(getApplication<Application>().contentResolver, File(ff.path), uri, expected) { phase, done, total ->
                    _ui.update { it.copy(export = ExportState.Running(phase, done, total)) }
                }
                Log.i(TAG, "export : ${res.bytesWritten} octets, source ${res.sourceSha256}, relu ${res.readBackSha256}, vérifié ${res.verified}")
                _ui.update { it.copy(export = ExportState.Finished(res, uri)) }
            } catch (e: Throwable) {
                Log.e(TAG, "export", e)
                _ui.update { it.copy(export = ExportState.Failed(e.message ?: e.javaClass.simpleName)) }
            }
        }
    }

    /** Supprime la session (fichier partiel, temporaires et fichier final interne). */
    fun deleteSession(manifestId: String) {
        _ui.update { it.copy(busy = "Suppression…") }
        pollJob?.cancel()
        viewModelScope.launch {
            withContext(camCtl) { camera.stop() }
            try {
                engine.stopTrace()
                engine.close()
                _snapshot.value = null
                val existed = engine.deleteSession(manifestId)
                _ui.update {
                    it.copy(
                        engineOpen = false, busy = null, frameDumpDir = null, traceFile = null, screen = if (it.screen == Screen.DONE) Screen.HOME else it.screen,
                        actionInfo = if (existed) "Session supprimée." else "Session introuvable.",
                    )
                }
            } catch (e: Throwable) {
                _ui.update { it.copy(busy = null) }
                setActionError(e)
            }
            refreshSessions()
            refreshStorage()
        }
    }

    // ------------------------------------------------------------------ traces

    fun exportTrace(file: File, uri: Uri) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val resolver = getApplication<Application>().contentResolver
                FileInputStream(file).use { input ->
                    (resolver.openOutputStream(uri, "wt") ?: resolver.openOutputStream(uri))?.use { out ->
                        StreamCopy.copyWithSha(input, out)
                    } ?: error("destination inaccessible")
                }
                _ui.update { it.copy(actionInfo = "Trace exportée (${Format.bytes(file.length())}).") }
            } catch (e: Throwable) {
                _ui.update { it.copy(actionError = "Export de la trace impossible : ${e.message}") }
            }
        }
    }

    fun deleteTraces() {
        viewModelScope.launch(Dispatchers.IO) {
            val active = _ui.value.traceFile
            storage.traceFiles().filter { it.name != active }.forEach { it.delete() }
            _ui.update { it.copy(traceFiles = storage.traceFiles(), actionInfo = "Traces supprimées.") }
        }
    }

    // ------------------------------------------------------------------ thermique

    private fun registerThermal() {
        if (Build.VERSION.SDK_INT < 29) return
        val pm = getApplication<Application>().getSystemService(PowerManager::class.java) ?: return
        _ui.update { it.copy(thermalStatus = pm.currentThermalStatus) }
        val l = PowerManager.OnThermalStatusChangedListener { status ->
            _ui.update { it.copy(thermalStatus = status) }
            try {
                engine.setThermalStatus(status)
            } catch (e: Throwable) {
                Log.w(TAG, "statut thermique", e)
            }
        }
        pm.addThermalStatusListener(getApplication<Application>().mainExecutor, l)
        thermalListener = l
    }

    override fun onCleared() {
        if (Build.VERSION.SDK_INT >= 29) {
            val pm = getApplication<Application>().getSystemService(PowerManager::class.java)
            (thermalListener as? PowerManager.OnThermalStatusChangedListener)?.let { pm?.removeThermalStatusListener(it) }
        }
        pollJob?.cancel()
        camera.stop()
        runBlocking(Dispatchers.IO) {
            try {
                engine.stopTrace()
                engine.close()
            } catch (e: Throwable) {
                Log.w(TAG, "fermeture", e)
            }
        }
        super.onCleared()
    }

    companion object {
        private const val TAG = "VQ-App"
        /** Période de rafraîchissement de l'interface : 5 Hz (DOSSIER §10 : 4–10 Hz). */
        const val POLL_MS = 200L

        fun thermalName(s: Int): String = when (s) {
            0 -> "normal"
            1 -> "léger"
            2 -> "modéré"
            3 -> "sévère"
            4 -> "critique"
            5 -> "urgence"
            6 -> "arrêt imminent"
            else -> "inconnu"
        }
    }
}
