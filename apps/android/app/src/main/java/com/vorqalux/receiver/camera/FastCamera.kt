package com.vorqalux.receiver.camera

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.ImageFormat
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureFailure
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.CaptureResult
import android.hardware.camera2.TotalCaptureResult
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.SessionConfiguration
import android.media.ImageReader
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.os.SystemClock
import android.util.Log
import android.util.Range
import android.view.Surface
import androidx.core.content.ContextCompat
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.nio.ByteBuffer
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

/** Destinataire des plans Y du mode rapide (appelé sur le fil des images `vq-ff1-image`). */
fun interface FastFrameSink {
    /**
     * Le tampon (DIRECT) n'est valide que pendant l'appel : l'image est fermée juste après le
     * retour. Ne doit jamais attendre. Rend le code de `nativeFastSubmitFrame` (0 = acceptée).
     */
    fun onFrame(yPlane: ByteBuffer, width: Int, height: Int, rowStride: Int, pixelStride: Int, timestampNs: Long, droppedBefore: Int): Int
}

/** Phase de la caméra du mode rapide. */
enum class FastCameraPhase(val label: String) {
    IDLE("arrêtée"),
    OPENING("ouverture"),
    CONFIGURING("configuration"),
    WARMUP("chauffe AE/AF/AWB"),
    LOCKING("verrouillage exposition, AF, AWB"),
    RUNNING("capture"),
    ERROR("erreur"),
}

data class FastCameraStatus(
    val phase: FastCameraPhase = FastCameraPhase.IDLE,
    val cameraId: String? = null,
    val plan: FastPlan? = null,
    val sensorOrientation: Int = 0,
    val settingsConfirmed: Boolean? = null,
    val lockNote: String? = null,
    val error: String? = null,
    /** Étape de la mise au point en capture ([FocusKeeper]) ; null hors capture. */
    val focus: FocusStage? = null,
    /** Numéro du balayage en cours (change à chaque nouveau balayage). */
    val focusSeq: Int = 0,
    /** Verrous du point manqués d'affilée (NOT_FOCUSED_LOCKED ou délai). */
    val focusMisses: Int = 0,
    /** AF reconnu inactif sous pose manuelle : reprises par balayage conforme ([FocusMachine]). */
    val focusIdle: Boolean = false,
    /** Numéro du démarrage de la caméra ([FastCamera.start]) auquel ce statut appartient. */
    val startSeq: Int = 0,
)

/** Dernières valeurs rapportées par un TotalCaptureResult (pas les valeurs demandées). */
data class FastResultMeta(
    val exposureNs: Long?,
    val iso: Int?,
    val frameDurationNs: Long?,
    val rollingShutterSkewNs: Long?,
    val focusDistance: Float?,
    val aeMode: Int?,
    val aeState: Int?,
    val afState: Int?,
    val awbState: Int?,
    val noiseReductionMode: Int?,
    val edgeMode: Int?,
)

/**
 * Caméra du mode rapide FF1 : Camera2, 3840 × 2160 YUV_420_888 à 30 i/s, gabarit RECORD, chauffe
 * automatique puis pose et ISO fixés (`CONTROL_AE_MODE_OFF`, `SENSOR_FRAME_DURATION` = 1/30 s),
 * stabilisations, réduction de bruit, accentuation et correction de distorsion coupées quand la
 * caméra l'annonce, flash éteint, zoom 1,0 : réglages de l'application du labo qui a servi aux
 * séances réussies (`research/lab/android/.../CaptureEngine.kt`, non modifiée).
 *
 * Mise au point et balance des blancs (séance du 2026-12-20 : le labo partait d'un téléphone déjà
 * visé ; figer le point à la fin de la chauffe le figeait sur ce que visait le téléphone, sans
 * reprise en pose manuelle) : après la chauffe, la pose seule est fixée et les images vont au
 * natif ; la suite est décidée par la machine pure [FocusMachine] (point continu jusqu'au signal,
 * balayage conforme si l'AF est inactif sous pose manuelle, AF_MODE_AUTO par déclencheur), qui
 * reçoit les événements et rend des [FocusCmd] exécutées ici ([exec]).
 *
 * Exécutions : chaque [start] prend un numéro ([runSeq]) ; les rappels Camera2 d'une exécution
 * plus ancienne (fil d'arrêt bloqué dans `close()`, rappels en retard) n'écrasent jamais
 * l'appareil ni la session d'une exécution plus récente, et un appareil orphelin est fermé.
 *
 * Mode de secours (caméra sans MANUAL_SENSOR, fréquent en milieu de gamme : Huawei PCT-L29 par
 * exemple) : l'exposition reste automatique, compensée vers le sombre ([FastPlan.aeCompensation]),
 * puis figée par `CONTROL_AE_LOCK` au lieu de `CONTROL_AE_MODE_OFF`, une fois l'AE convergée
 * (au plus [CONVERGE_MAX_MS] après la chauffe) ; [remeter] relâche le verrou et refait la mesure
 * (appelé tant qu'aucun signal n'arrive, voir [AeRemeter], et par [refocus]). Le reste est
 * identique.
 *
 * Fils :
 * - `vq-ff1-camera` : rappels Camera2, requêtes, contrôle des verrous ;
 * - `vq-ff1-image` (priorité d'affichage) : `acquireNextImage` en boucle, remise du plan Y au
 *   [FastFrameSink] (soumission native NON BLOQUANTE, copie dans un tampon recyclé du natif),
 *   puis `close()` dans un `finally` : aucune image retenue, aucune attente, aucune E/S. Les
 *   images reçues avant la confirmation des verrous, ou capturées avant le résultat qui l'a
 *   confirmée (horodatage capteur antérieur), sont fermées sans être soumises.
 *
 * Confirmation des verrous comme le labo (`CaptureEngine.checkLock`) : seuls comptent les
 * résultats des requêtes postérieures à la requête de verrouillage (numéro d'image du résultat >
 * dernier numéro reçu au verrouillage, voir [LockSettle]) ; il en faut [SETTLE_RESULTS]
 * conformes, et l'admission commence à l'horodatage du résultat qui confirme (au délai de
 * [LOCK_TIMEOUT_MS] : à l'horodatage du dernier résultat reçu, avec avertissement).
 */
class FastCamera(context: Context, private val sink: FastFrameSink) {
    private val appContext = context.applicationContext
    private val manager = appContext.getSystemService(CameraManager::class.java)

    private val _status = MutableStateFlow(FastCameraStatus())
    val status: StateFlow<FastCameraStatus> = _status

    @Volatile private var camThread: HandlerThread? = null
    private var cam: Handler? = null
    private var imgThread: HandlerThread? = null
    private var img: Handler? = null
    /** Appareil et session avec le numéro d'exécution qui les a ouverts (écrits sous [handles]). */
    private val handles = Any()
    @Volatile private var device: CameraDevice? = null
    private var deviceRun = 0
    @Volatile private var session: CameraCaptureSession? = null
    private var sessionRun = 0
    @Volatile private var reader: ImageReader? = null
    @Volatile private var previewSurface: Surface? = null
    private var plan: FastPlan? = null
    /** Exposition fixée (AE_MODE_OFF en manuel, AE_LOCK en secours) : fin de la chauffe. */
    private var aeFixed = false
    /** Mise au point et balance des blancs en capture (fil caméra) ; null avant l'ouverture. */
    private var focus: FocusMachine? = null
    private val failures = CaptureFailures()
    /** Texture d'aperçu avec laquelle la caméra a été démarrée (comparée par le modèle). */
    @Volatile private var startedPreview: SurfaceTexture? = null
    /** Numéro de l'exécution en cours (incrémenté par [start]) : jeton des rappels. */
    @Volatile private var runSeq = 0
    private val settle = LockSettle(SETTLE_RESULTS)
    private var lockRequestedAtMs = 0L
    private var generation = 0
    /** Numéro de la chauffe en cours (ouverture ou nouvelle mesure) : périme les délais d'avant. */
    private var meterSeq = 0
    /** Plus grand numéro d'image des résultats reçus (fil caméra). */
    private var lastFrameNumber = -1L
    /** Horodatage capteur du dernier résultat reçu (fil caméra). */
    private var lastResultTsNs: Long? = null

    /** Images remises au destinataire (verrous confirmés) : lu par le fil des images seulement. */
    @Volatile private var deliver = false
    /** Horodatage capteur minimal des images admises (celui du résultat qui a confirmé les verrous). */
    @Volatile private var minTsNs = Long.MIN_VALUE
    /** État propre au fil des images : remise en cours, écarts d'horodatage. */
    private var delivering = false
    private val gap = FrameGap(FastCameraPlanner.FRAME_DURATION_NS)
    private val fps = FpsMeter(64)

    // Compteurs (fil des images et fil caméra ; lus par le fil de mesure).
    val imagesReceived = AtomicLong()
    val imagesDelivered = AtomicLong()
    val imagesBeforeLock = AtomicLong()
    val gapFrames = AtomicLong()
    val readerErrors = AtomicLong()
    val captureResults = AtomicLong()
    val captureFailures = AtomicLong()
    val buffersLost = AtomicLong()
    val sinkRefused = AtomicLong()
    @Volatile var lastMeta: FastResultMeta? = null
        private set

    val isRunning: Boolean get() = camThread != null

    /** Texture d'aperçu donnée au démarrage ([start]) ; null à l'arrêt ou sans aperçu. */
    val previewTexture: SurfaceTexture? get() = startedPreview

    /** Numéro du démarrage en cours ou du dernier (chien de garde : relance de CE démarrage seulement). */
    val startSeq: Int get() = runSeq

    /** Cadence mesurée sur les horodatages capteur des 64 dernières images (i/s). */
    fun fps(): Double? = fps.fps()

    /** Compteurs pour la trace de mesure. */
    fun statsJson(): JsonObject {
        val st = _status.value
        val m = lastMeta
        return buildJsonObject {
            put("kind", "camera")
            put("phase", st.phase.name)
            put("settings_confirmed", st.settingsConfirmed?.let { JsonPrimitive(it) } ?: JsonNull)
            put("images_received", imagesReceived.get())
            put("images_delivered", imagesDelivered.get())
            put("images_before_lock", imagesBeforeLock.get())
            put("gap_frames", gapFrames.get())
            put("reader_errors", readerErrors.get())
            put("capture_results", captureResults.get())
            put("capture_failures", captureFailures.get())
            put("buffers_lost", buffersLost.get())
            put("sink_refused", sinkRefused.get())
            put("fps_64", fps()?.let { JsonPrimitive(it) } ?: JsonNull)
            put("exposure_ns", m?.exposureNs?.let { JsonPrimitive(it) } ?: JsonNull)
            put("iso", m?.iso?.let { JsonPrimitive(it) } ?: JsonNull)
            put("manual_exposure", st.plan?.manualExposure?.let { JsonPrimitive(it) } ?: JsonNull)
            put("ae_state", m?.aeState?.let { JsonPrimitive(it) } ?: JsonNull)
            put("frame_duration_ns", m?.frameDurationNs?.let { JsonPrimitive(it) } ?: JsonNull)
            put("af_state", m?.afState?.let { JsonPrimitive(it) } ?: JsonNull)
            put("awb_state", m?.awbState?.let { JsonPrimitive(it) } ?: JsonNull)
            put("focus_distance", m?.focusDistance?.let { JsonPrimitive(it) } ?: JsonNull)
            put("focus", st.focus?.name?.let { JsonPrimitive(it) } ?: JsonNull)
            put("focus_misses", st.focusMisses)
            put("focus_idle", st.focusIdle)
        }
    }

    /**
     * Ouvre la caméra [cameraId] et démarre la séquence chauffe → verrouillage → capture. Sans
     * effet si déjà démarrée. [preview] : surface d'aperçu (cadrage), facultative.
     */
    fun start(cameraId: String, settings: FastCaptureSettings, preview: SurfaceTexture?) {
        if (camThread != null) return
        val ct = HandlerThread("vq-ff1-camera").also { it.start() }
        val it2 = HandlerThread("vq-ff1-image", Process.THREAD_PRIORITY_DISPLAY).also { it.start() }
        camThread = ct
        imgThread = it2
        val h = Handler(ct.looper)
        cam = h
        img = Handler(it2.looper)
        imagesReceived.set(0)
        imagesDelivered.set(0)
        imagesBeforeLock.set(0)
        gapFrames.set(0)
        readerErrors.set(0)
        captureResults.set(0)
        captureFailures.set(0)
        buffersLost.set(0)
        sinkRefused.set(0)
        lastMeta = null
        deliver = false
        minTsNs = Long.MIN_VALUE
        lastFrameNumber = -1L
        lastResultTsNs = null
        fps.reset()
        startedPreview = preview
        val run = ++runSeq
        _status.value = _status.value.copy(startSeq = run)
        h.post { open(cameraId, settings, preview, run) }
    }

    /**
     * Arrête la capture et libère la caméra (bloquant, au plus ≈ 3 s). Si l'ancien fil reste bloqué
     * (HAL lent dans `close()`) au-delà de l'attente, il ne retire et ne ferme que l'appareil et la
     * session de SON exécution : jamais ceux d'un démarrage plus récent.
     */
    fun stop() {
        val ct = camThread ?: return
        val h = cam ?: return
        val run = runSeq
        deliver = false
        val done = CountDownLatch(1)
        h.post {
            // Un bloc d'arrêt en retard ne doit pas périmer les rappels d'une exécution plus récente.
            if (run == runSeq) generation++
            val s = releaseSession(run)
            try {
                s?.close()
            } catch (e: Exception) {
                Log.w(TAG, "fermeture de session", e)
            }
            val d = releaseDevice(run)
            try {
                d?.close()
            } catch (e: Exception) {
                Log.w(TAG, "fermeture de caméra", e)
            }
            done.countDown()
        }
        done.await(2, TimeUnit.SECONDS)
        // Le lecteur est fermé sur le fil des images, après l'image éventuellement en cours.
        val r = reader
        val ps = previewSurface
        val closed = CountDownLatch(1)
        val ih = img
        if (ih != null) {
            ih.post {
                r?.setOnImageAvailableListener(null, null)
                r?.close()
                ps?.release()
                closed.countDown()
            }
            closed.await(1, TimeUnit.SECONDS)
        }
        if (reader === r) reader = null
        if (previewSurface === ps) previewSurface = null
        ct.quitSafely()
        ct.join(1000)
        imgThread?.quitSafely()
        imgThread?.join(1000)
        if (ct.isAlive) Log.w(TAG, "fil caméra encore bloqué après l'arrêt (exécution $run) : ses rappels sont périmés")
        camThread = null
        imgThread = null
        cam = null
        img = null
        startedPreview = null
        _status.value = _status.value.copy(phase = FastCameraPhase.IDLE, focus = null)
    }

    /** Pose l'appareil de l'exécution [run] ; faux si elle est périmée (l'appelant ferme [d]). */
    private fun adoptDevice(d: CameraDevice, run: Int): Boolean {
        val orphan: CameraDevice?
        synchronized(handles) {
            if (run != runSeq) return false
            // Appareil d'une exécution plus ancienne resté dans le champ (arrêt en retard) : fermé.
            orphan = device.takeIf { it != null && deviceRun != run }
            device = d
            deviceRun = run
        }
        orphan?.let { runCatching { it.close() } }
        return true
    }

    /** Retire l'appareil s'il appartient encore à l'exécution [run]. */
    private fun releaseDevice(run: Int): CameraDevice? = synchronized(handles) {
        if (deviceRun == run) device.also { device = null } else null
    }

    private fun adoptSession(s: CameraCaptureSession, run: Int): Boolean = synchronized(handles) {
        if (run != runSeq) return false
        session = s
        sessionRun = run
        true
    }

    private fun releaseSession(run: Int): CameraCaptureSession? = synchronized(handles) {
        if (sessionRun == run) session.also { session = null } else null
    }

    /**
     * Bouton « Refaire le point » de l'écran technique : vrai balayage ([FocusMachine.requestRescan] :
     * CANCEL depuis un point figé, balayage conforme en recherche sous pose manuelle, CANCEL puis
     * START en AF_MODE_AUTO), et non plus CANCEL puis START coup sur coup en AF continu (START
     * depuis INACTIVE fige l'objectif sans balayer, table de `CONTROL_AF_STATE`). En mode de
     * secours, refait toute la mesure ([remeter]).
     */
    fun refocus() {
        val h = cam ?: return
        h.post {
            val p = plan ?: return@post
            if (session == null || _status.value.phase != FastCameraPhase.RUNNING) return@post
            if (!p.manualExposure) return@post remeterNow()
            focus?.let { exec(it.requestRescan(SystemClock.elapsedRealtime(), "demandé", byUser = true)) }
        }
    }

    /** Signal vu ([FocusKeeper]) : fige le point et la balance des blancs sur l'écran émetteur. */
    fun lockFocus() {
        cam?.post {
            if (session == null || _status.value.phase != FastCameraPhase.RUNNING) return@post
            focus?.let { exec(it.requestLock(SystemClock.elapsedRealtime())) }
        }
    }

    /** Aucun signal ([FocusKeeper]) : vrai balayage depuis un point figé, ou balayage conforme. */
    fun rescanFocus() {
        cam?.post {
            if (session == null || _status.value.phase != FastCameraPhase.RUNNING) return@post
            focus?.let { exec(it.requestRescan(SystemClock.elapsedRealtime(), "aucun signal", byUser = false)) }
        }
    }

    /** Chien de garde ([FrameWatchdog]) : caméra en marche sans image ; passage en erreur. */
    fun reportStall(why: String) {
        cam?.post { if (_status.value.phase != FastCameraPhase.ERROR) fail(why) }
    }

    /**
     * Mode de secours seulement : relâche les verrous (AE, AWB, AF), suspend la remise des images,
     * refait la chauffe puis le verrouillage. Sans effet en mode manuel ou hors capture.
     */
    fun remeter() {
        cam?.post { remeterNow() }
    }

    private fun remeterNow() {
        val p = plan ?: return
        if (p.manualExposure || session == null || _status.value.phase != FastCameraPhase.RUNNING) return
        deliver = false
        aeFixed = false
        val release = focus?.suspend().orEmpty()
        val seq = ++meterSeq
        if (!repeat()) return
        exec(release)
        _status.value = _status.value.copy(phase = FastCameraPhase.WARMUP, settingsConfirmed = null, lockNote = null, focus = null)
        Log.i(TAG, "nouvelle mesure de l'exposition")
        val gen = generation
        cam?.postDelayed({ lockWhenReady(gen, seq, SystemClock.elapsedRealtime()) }, REMETER_WARMUP_MS)
    }

    /**
     * Après la chauffe : verrouille aussitôt en manuel ; en mode de secours, attend que l'AE
     * ait convergé, au plus [CONVERGE_MAX_MS].
     */
    private fun lockWhenReady(gen: Int, seq: Int, sinceMs: Long) {
        if (gen != generation || seq != meterSeq) return
        val p = plan ?: return
        val waited = SystemClock.elapsedRealtime() - sinceMs
        if (p.manualExposure || LockCheck.aeReadyToLock(lastMeta?.aeState) || waited >= CONVERGE_MAX_MS) {
            if (!p.manualExposure && waited >= CONVERGE_MAX_MS) {
                Log.w(TAG, "AE non convergée après $waited ms (état ${lastMeta?.aeState}) : verrouillage quand même")
            }
            lockStep()
        } else {
            cam?.postDelayed({ lockWhenReady(gen, seq, sinceMs) }, CONVERGE_POLL_MS)
        }
    }

    // ------------------------------------------------------------------------ fil caméra

    @SuppressLint("MissingPermission")
    private fun open(id: String, settings: FastCaptureSettings, preview: SurfaceTexture?, run: Int) {
        if (run != runSeq) return
        if (ContextCompat.checkSelfPermission(appContext, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            return fail("permission CAMERA non accordée")
        }
        val caps = try {
            capsOf(id, manager.getCameraCharacteristics(id))
        } catch (e: Exception) {
            return fail("caractéristiques de la caméra $id illisibles : ${e.message}")
        }
        val planCaps = if (forceAeFallbackForTests) caps.copy(manualSensor = false) else caps
        if (forceAeFallbackForTests) Log.w(TAG, "essai : mode de secours forcé (MANUAL_SENSOR ignoré)")
        val p = when (val r = FastCameraPlanner.plan(planCaps, settings.copy(preview = settings.preview && preview != null))) {
            is FastPlanResult.Refused -> return fail(r.reason)
            is FastPlanResult.Ok -> r.plan
        }
        plan = p
        aeFixed = false
        focus = FocusMachine(p)
        failures.onCompleted()
        _status.value = FastCameraStatus(FastCameraPhase.OPENING, id, p, caps.sensorOrientation, startSeq = run)
        p.notes.forEach { Log.i(TAG, "plan : $it") }
        val gen = ++generation
        try {
            manager.openCamera(id, object : CameraDevice.StateCallback() {
                override fun onOpened(d: CameraDevice) {
                    // Exécution périmée (arrêtée, ou plus récente démarrée) : appareil orphelin fermé.
                    if (gen != generation || !adoptDevice(d, run)) {
                        d.close()
                        return
                    }
                    configure(p, preview, settings, gen, run)
                }

                override fun onDisconnected(d: CameraDevice) {
                    d.close()
                    synchronized(handles) { if (device === d) device = null }
                    if (gen == generation && run == runSeq) fail("caméra déconnectée (utilisée par une autre application ?)")
                }

                override fun onError(d: CameraDevice, error: Int) {
                    d.close()
                    synchronized(handles) { if (device === d) device = null }
                    if (gen == generation && run == runSeq) fail("erreur caméra $error")
                }
            }, cam)
        } catch (e: CameraAccessException) {
            fail("accès caméra impossible : ${e.message}")
        } catch (e: SecurityException) {
            fail("permission CAMERA refusée")
        } catch (e: IllegalArgumentException) {
            fail("caméra $id inconnue")
        }
    }

    private fun configure(p: FastPlan, tex: SurfaceTexture?, settings: FastCaptureSettings, gen: Int, run: Int) {
        val d = device ?: return
        val r = ImageReader.newInstance(p.size.width, p.size.height, ImageFormat.YUV_420_888, MAX_IMAGES)
        r.setOnImageAvailableListener({ onImages(it) }, img)
        reader = r
        val outputs = mutableListOf(OutputConfiguration(r.surface))
        val ps = p.previewSize
        if (tex != null && ps != null) {
            tex.setDefaultBufferSize(ps.width, ps.height)
            val s = Surface(tex)
            previewSurface = s
            outputs.add(0, OutputConfiguration(s))
        }
        _status.value = _status.value.copy(phase = FastCameraPhase.CONFIGURING)
        val cb = object : CameraCaptureSession.StateCallback() {
            override fun onConfigured(s: CameraCaptureSession) {
                if (gen != generation || !adoptSession(s, run)) {
                    s.close()
                    return
                }
                // Chauffe : AE, AF continu et AWB automatiques, traitements coupés.
                if (!repeat()) return
                _status.value = _status.value.copy(phase = FastCameraPhase.WARMUP)
                val seq = ++meterSeq
                cam?.postDelayed({ lockWhenReady(gen, seq, SystemClock.elapsedRealtime()) }, settings.warmupMs)
            }

            override fun onConfigureFailed(s: CameraCaptureSession) {
                if (gen == generation && run == runSeq) fail("session ${p.size} refusée par la caméra (aperçu : ${previewSurface != null})")
            }

            // Fermeture qui ne vient pas de stop() (qui change de génération avant de fermer) :
            // surface abandonnée, caméra reprise par le système. Erreur : nouveaux essais.
            override fun onClosed(s: CameraCaptureSession) {
                val mine = synchronized(handles) { (session === s && sessionRun == run).also { if (it) session = null } }
                if (gen == generation && run == runSeq && mine) {
                    // Déjà en erreur (caméra déconnectée, erreur caméra) : un seul signalement.
                    if (_status.value.phase != FastCameraPhase.ERROR) fail("session de capture fermée par le système")
                }
            }
        }
        try {
            if (Build.VERSION.SDK_INT >= 28) {
                val exec = Executor { cmd -> cam?.post(cmd) }
                d.createCaptureSession(SessionConfiguration(SessionConfiguration.SESSION_REGULAR, outputs, exec, cb))
            } else {
                @Suppress("DEPRECATION")
                d.createCaptureSession(outputs.map { it.surface!! }, cb, cam)
            }
        } catch (e: CameraAccessException) {
            fail("création de session impossible : ${e.message}")
        } catch (e: IllegalArgumentException) {
            fail("combinaison de flux refusée : ${e.message}")
        }
    }

    /**
     * Fin de la chauffe : seule l'exposition est fixée (pose et ISO, ou AE_LOCK en secours) ; le
     * point reste continu et la balance des blancs automatique jusqu'au signal ([lockFocus]).
     */
    private fun lockStep() {
        if (session == null) return
        aeFixed = true
        // Les résultats des requêtes de chauffe encore en vol (numéro ≤ celui-ci) ne comptent pas.
        settle.begin(lastFrameNumber)
        lockRequestedAtMs = SystemClock.elapsedRealtime()
        if (!repeat()) return
        _status.value = _status.value.copy(phase = FastCameraPhase.LOCKING)
        val gen = generation
        val seq = meterSeq
        cam?.postDelayed({
            if (gen == generation && seq == meterSeq && _status.value.phase == FastCameraPhase.LOCKING) {
                val m = lastMeta
                val p = plan ?: return@postDelayed
                val pending = LockCheck.exposurePending(m?.exposureNs, m?.iso, p, m?.aeState)
                val note = "verrouillage incomplet après $LOCK_TIMEOUT_MS ms : " +
                    (pending + listOfNotNull(settle.pendingNote())).joinToString(", ")
                Log.w(TAG, note)
                running(confirmed = false, note = note, minTs = lastResultTsNs)
            }
        }, LOCK_TIMEOUT_MS)
    }

    private fun running(confirmed: Boolean, note: String?, minTs: Long?) {
        // Écrit avant `deliver` (volatiles) : le fil des images voit le seuil dès qu'il admet.
        minTsNs = minTs ?: Long.MIN_VALUE
        deliver = true
        _status.value = _status.value.copy(phase = FastCameraPhase.RUNNING, settingsConfirmed = confirmed, lockNote = note)
        Log.i(TAG, "capture : verrous ${if (confirmed) "confirmés" else "NON confirmés"} (exposition) ${focusNote(lastMeta)} ${note ?: ""}")
        focus?.let { exec(it.start(SystemClock.elapsedRealtime())) }
    }

    /**
     * Exécute les commandes de [FocusMachine], dans l'ordre, puis publie l'étape du point. Une
     * requête répétée refusée (session fermée : erreur et nouveaux essais par ailleurs) annule les
     * déclencheurs qui suivent, jamais la reprise de la remise des images ni le journal (T2).
     */
    private fun exec(cmds: List<FocusCmd>) {
        var refused = false
        for (c in cmds) {
            when (c) {
                FocusCmd.Repeat -> if (!refused && !repeat()) refused = true
                FocusCmd.AfStart -> if (!refused) trigger(CameraMetadata.CONTROL_AF_TRIGGER_START)
                FocusCmd.AfCancel -> if (!refused) trigger(CameraMetadata.CONTROL_AF_TRIGGER_CANCEL)
                is FocusCmd.Deliver -> if (c.on) {
                    minTsNs = c.minTsNs ?: Long.MIN_VALUE
                    deliver = true
                } else {
                    deliver = false
                }
                is FocusCmd.Log -> if (c.warn) Log.w(TAG, c.text) else Log.i(TAG, c.text)
            }
        }
        val f = focus ?: return
        val st = _status.value
        if (st.focus != f.stage || st.focusSeq != f.seq || st.focusMisses != f.misses || st.focusIdle != f.afIdle) {
            _status.value = st.copy(focus = f.stage, focusSeq = f.seq, focusMisses = f.misses, focusIdle = f.afIdle)
        }
    }

    private fun focusNote(m: FastResultMeta?): String =
        "af_state=${m?.afState} focus_distance=${m?.focusDistance} awb_state=${m?.awbState}"

    private fun build(): CaptureRequest.Builder? {
        val d = device ?: return null
        val r = reader ?: return null
        val p = plan ?: return null
        val b = d.createCaptureRequest(CameraDevice.TEMPLATE_RECORD)
        previewSurface?.let { b.addTarget(it) }
        b.addTarget(r.surface)
        b.set(CaptureRequest.CONTROL_MODE, CameraMetadata.CONTROL_MODE_AUTO)
        // Balayage conforme : exposition automatique le temps de figer AF et AWB (Camera2).
        val ae = FastCameraPlanner.aeRequest(p, aeFixed && focus?.aeAuto != true)
        b.set(
            CaptureRequest.CONTROL_AE_MODE,
            if (ae.aeOff) CameraMetadata.CONTROL_AE_MODE_OFF else CameraMetadata.CONTROL_AE_MODE_ON,
        )
        ae.exposureNs?.let { b.set(CaptureRequest.SENSOR_EXPOSURE_TIME, it) }
        ae.iso?.let { b.set(CaptureRequest.SENSOR_SENSITIVITY, it) }
        ae.frameDurationNs?.let { b.set(CaptureRequest.SENSOR_FRAME_DURATION, it) }
        ae.targetFps?.let { b.set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(it.lower, it.upper)) }
        // Mode de secours : même compensation pendant la chauffe et après ; le verrou fige la pose convergée.
        ae.compensation?.let { b.set(CaptureRequest.CONTROL_AE_EXPOSURE_COMPENSATION, it) }
        ae.aeLock?.let { b.set(CaptureRequest.CONTROL_AE_LOCK, it) }
        p.afMode?.let { b.set(CaptureRequest.CONTROL_AF_MODE, it) }
        b.set(CaptureRequest.CONTROL_AWB_MODE, CameraMetadata.CONTROL_AWB_MODE_AUTO)
        if (p.awbLock) b.set(CaptureRequest.CONTROL_AWB_LOCK, focus?.awbLock == true)
        if (p.videoStabilizationOff) {
            b.set(CaptureRequest.CONTROL_VIDEO_STABILIZATION_MODE, CameraMetadata.CONTROL_VIDEO_STABILIZATION_MODE_OFF)
        }
        if (p.oisOff) b.set(CaptureRequest.LENS_OPTICAL_STABILIZATION_MODE, CameraMetadata.LENS_OPTICAL_STABILIZATION_MODE_OFF)
        p.noiseReductionMode?.let { b.set(CaptureRequest.NOISE_REDUCTION_MODE, it) }
        p.edgeMode?.let { b.set(CaptureRequest.EDGE_MODE, it) }
        if (p.distortionOff && Build.VERSION.SDK_INT >= 28) {
            b.set(CaptureRequest.DISTORTION_CORRECTION_MODE, CameraMetadata.DISTORTION_CORRECTION_MODE_OFF)
        }
        b.set(CaptureRequest.FLASH_MODE, CameraMetadata.FLASH_MODE_OFF)
        if (Build.VERSION.SDK_INT >= 30 && zoomSupported) b.set(CaptureRequest.CONTROL_ZOOM_RATIO, 1.0f)
        return b
    }

    private var zoomSupported = false

    /** Requête répétée selon l'état courant ([aeFixed], [FocusMachine.aeAuto], [FocusMachine.awbLock]). */
    private fun repeat(): Boolean {
        val s = session ?: return false
        return try {
            val b = build() ?: return false
            s.setRepeatingRequest(b.build(), results, cam)
            true
        } catch (e: CameraAccessException) {
            fail("requête répétée refusée : ${e.message}")
            false
        } catch (e: IllegalStateException) {
            Log.w(TAG, "session fermée pendant la requête", e)
            false
        } catch (e: IllegalArgumentException) {
            fail("réglage refusé : ${e.message}")
            false
        }
    }

    private fun trigger(t: Int) {
        val s = session ?: return
        try {
            val b = build() ?: return
            b.set(CaptureRequest.CONTROL_AF_TRIGGER, t)
            s.capture(b.build(), results, cam)
        } catch (e: Exception) {
            Log.w(TAG, "déclenchement AF refusé", e)
        }
    }

    private val results = object : CameraCaptureSession.CaptureCallback() {
        override fun onCaptureCompleted(s: CameraCaptureSession, request: CaptureRequest, result: TotalCaptureResult) {
            // Résultat d'une session d'une exécution plus ancienne (fil en retard) : ignoré.
            if (s !== session) return
            captureResults.incrementAndGet()
            failures.onCompleted()
            val fn = result.frameNumber
            if (fn > lastFrameNumber) lastFrameNumber = fn
            val ts = result.get(CaptureResult.SENSOR_TIMESTAMP)
            if (ts != null) lastResultTsNs = ts
            val m = FastResultMeta(
                exposureNs = result.get(CaptureResult.SENSOR_EXPOSURE_TIME),
                iso = result.get(CaptureResult.SENSOR_SENSITIVITY),
                frameDurationNs = result.get(CaptureResult.SENSOR_FRAME_DURATION),
                rollingShutterSkewNs = result.get(CaptureResult.SENSOR_ROLLING_SHUTTER_SKEW),
                focusDistance = result.get(CaptureResult.LENS_FOCUS_DISTANCE),
                aeMode = result.get(CaptureResult.CONTROL_AE_MODE),
                aeState = result.get(CaptureResult.CONTROL_AE_STATE),
                afState = result.get(CaptureResult.CONTROL_AF_STATE),
                awbState = result.get(CaptureResult.CONTROL_AWB_STATE),
                noiseReductionMode = result.get(CaptureResult.NOISE_REDUCTION_MODE),
                edgeMode = result.get(CaptureResult.EDGE_MODE),
            )
            lastMeta = m
            val p = plan ?: return
            val phase = _status.value.phase
            if (phase == FastCameraPhase.LOCKING) {
                // Résultat d'une requête antérieure au verrouillage : ignoré (labo : checkLock).
                if (!settle.accept(fn)) return
                val pending = LockCheck.exposurePending(m.exposureNs, m.iso, p, m.aeState)
                if (pending.isEmpty() && settle.settled) running(confirmed = true, note = null, minTs = ts)
            } else if (phase == FastCameraPhase.RUNNING) {
                val f = focus ?: return
                exec(f.onResult(SystemClock.elapsedRealtime(), fn, m.afState, m.focusDistance, m.awbState, m.exposureNs, m.iso, m.aeState, ts))
            }
        }

        override fun onCaptureFailed(s: CameraCaptureSession, request: CaptureRequest, failure: CaptureFailure) {
            captureFailures.incrementAndGet()
            // Échecs inattendus répétés (pas des requêtes vidées par une fermeture) : erreur,
            // nouveaux essais ; une capture qui échoue sans fin ne doit pas laisser l'écran aveugle.
            if (failures.onFailed(flushed = failure.reason == CaptureFailure.REASON_FLUSHED) &&
                session === s && _status.value.phase != FastCameraPhase.ERROR
            ) {
                fail("échecs de capture répétés (${CaptureFailures.THRESHOLD} d'affilée, raison ${failure.reason})")
            }
        }

        override fun onCaptureBufferLost(s: CameraCaptureSession, request: CaptureRequest, target: Surface, frameNumber: Long) {
            buffersLost.incrementAndGet()
        }
    }

    private fun fail(why: String) {
        Log.e(TAG, "caméra : $why")
        deliver = false
        _status.value = _status.value.copy(phase = FastCameraPhase.ERROR, error = why)
    }

    private fun capsOf(id: String, c: CameraCharacteristics): FastCaps {
        val map = c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        val yuv = map?.getOutputSizes(ImageFormat.YUV_420_888).orEmpty().map { s ->
            YuvSize(Size2(s.width, s.height), map!!.getOutputMinFrameDuration(ImageFormat.YUV_420_888, s))
        }
        val keys = c.availableCaptureRequestKeys.map { it.name }.toSet()
        zoomSupported = Build.VERSION.SDK_INT >= 30 && c.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE) != null &&
            (keys.isEmpty() || CaptureRequest.CONTROL_ZOOM_RATIO.name in keys)
        val distortion = if (Build.VERSION.SDK_INT >= 28 && (keys.isEmpty() || CaptureRequest.DISTORTION_CORRECTION_MODE.name in keys)) {
            c.get(CameraCharacteristics.DISTORTION_CORRECTION_AVAILABLE_MODES)?.toList().orEmpty()
        } else {
            emptyList()
        }
        return FastCaps(
            id = id,
            sensorOrientation = c.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 0,
            yuvSizes = yuv,
            previewSizes = map?.getOutputSizes(SurfaceTexture::class.java).orEmpty().map { Size2(it.width, it.height) },
            aeFpsRanges = c.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES)?.map { FpsRange(it.lower, it.upper) }.orEmpty(),
            manualSensor = CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_MANUAL_SENSOR in
                (c.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES)?.toList().orEmpty()),
            aeModes = c.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_MODES)?.toList().orEmpty(),
            afModes = c.get(CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES)?.toList().orEmpty(),
            exposureRangeNs = c.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE)?.let { it.lower to it.upper },
            isoRange = c.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE)?.let { it.lower to it.upper },
            maxFrameDurationNs = c.get(CameraCharacteristics.SENSOR_INFO_MAX_FRAME_DURATION),
            noiseReductionModes = c.get(CameraCharacteristics.NOISE_REDUCTION_AVAILABLE_NOISE_REDUCTION_MODES)?.toList().orEmpty(),
            edgeModes = c.get(CameraCharacteristics.EDGE_AVAILABLE_EDGE_MODES)?.toList().orEmpty(),
            oisModes = c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_OPTICAL_STABILIZATION)?.toList().orEmpty(),
            videoStabilizationModes = c.get(CameraCharacteristics.CONTROL_AVAILABLE_VIDEO_STABILIZATION_MODES)?.toList().orEmpty(),
            distortionModes = distortion,
            awbLockAvailable = c.get(CameraCharacteristics.CONTROL_AWB_LOCK_AVAILABLE) == true,
            zoomSupported = zoomSupported,
            aeLockAvailable = c.get(CameraCharacteristics.CONTROL_AE_LOCK_AVAILABLE) == true,
            aeCompensationRange = c.get(CameraCharacteristics.CONTROL_AE_COMPENSATION_RANGE)?.let { it.lower to it.upper },
            aeCompensationStepEv = c.get(CameraCharacteristics.CONTROL_AE_COMPENSATION_STEP)?.toDouble(),
        )
    }

    // ------------------------------------------------------------------------ fil des images

    /**
     * Toutes les images disponibles, dans l'ordre (`acquireNextImage`) : chacune est remise puis
     * fermée aussitôt. Aucun verrou, aucune attente, aucune E/S sur ce fil.
     */
    private fun onImages(r: ImageReader) {
        while (true) {
            val image = try {
                r.acquireNextImage()
            } catch (e: IllegalStateException) {
                readerErrors.incrementAndGet()
                null
            } ?: return
            try {
                imagesReceived.incrementAndGet()
                val ts = image.timestamp
                fps.add(ts)
                if (!deliver || ts < minTsNs) {
                    // Avant la confirmation des verrous, ou capturée avant le résultat qui l'a
                    // confirmée (pose automatique, mise au point non verrouillée) : non soumise.
                    delivering = false
                    imagesBeforeLock.incrementAndGet()
                    continue
                }
                if (!delivering) {
                    // Première image après confirmation des verrous : aucun écart compté avant.
                    gap.reset()
                    delivering = true
                }
                val dropped = gap.next(ts)
                if (dropped > 0) gapFrames.addAndGet(dropped.toLong())
                val plane = image.planes[0]
                val rc = sink.onFrame(plane.buffer, image.width, image.height, plane.rowStride, plane.pixelStride, ts, dropped)
                if (rc == 0) imagesDelivered.incrementAndGet() else sinkRefused.incrementAndGet()
            } catch (e: IllegalStateException) {
                readerErrors.incrementAndGet() // image fermée par l'arrêt du lecteur
            } finally {
                image.close()
            }
        }
    }

    companion object {
        private const val TAG = "VQ-FastCamera"

        /**
         * Essais seulement (posé par MainActivity en build de débogage) : la caméra est traitée
         * comme sans MANUAL_SENSOR, pour éprouver le mode de secours sur un appareil qui a la pose
         * manuelle. Lu à l'ouverture de la caméra.
         */
        @Volatile
        var forceAeFallbackForTests = false
        /** Images en vol dans l'ImageReader (comme le labo : 6). */
        const val MAX_IMAGES = 6
        /** Résultats conformes requis avant de déclarer les verrous confirmés (labo : 4). */
        const val SETTLE_RESULTS = 4
        /** Délai de confirmation des verrous (labo : 3 s) ; au-delà, capture avec avertissement. */
        const val LOCK_TIMEOUT_MS = 3_000L
        /** Mode de secours : attente maximale de la convergence AE après la chauffe. */
        const val CONVERGE_MAX_MS = 2_500L
        const val CONVERGE_POLL_MS = 100L
        /** Mode de secours : chauffe d'une nouvelle mesure (l'AE part d'une valeur proche). */
        const val REMETER_WARMUP_MS = 700L
    }
}
