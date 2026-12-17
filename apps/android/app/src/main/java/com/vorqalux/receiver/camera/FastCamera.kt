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
 * balance des blancs verrouillée, mise au point automatique puis verrouillée (AF_TRIGGER_START),
 * stabilisations, réduction de bruit, accentuation et correction de distorsion coupées quand la
 * caméra l'annonce, flash éteint, zoom 1,0 : la séquence de l'application du labo qui a servi
 * aux séances réussies (`research/lab/android/.../CaptureEngine.kt`, non modifiée).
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

    private var camThread: HandlerThread? = null
    private var cam: Handler? = null
    private var imgThread: HandlerThread? = null
    private var img: Handler? = null
    private var device: CameraDevice? = null
    private var session: CameraCaptureSession? = null
    private var reader: ImageReader? = null
    private var previewSurface: Surface? = null
    private var plan: FastPlan? = null
    private var locked = false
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
        h.post { open(cameraId, settings, preview) }
    }

    /** Arrête la capture et libère la caméra (bloquant, au plus ≈ 3 s). */
    fun stop() {
        val ct = camThread ?: return
        val h = cam ?: return
        deliver = false
        val done = CountDownLatch(1)
        h.post {
            generation++
            try {
                session?.close()
            } catch (e: Exception) {
                Log.w(TAG, "fermeture de session", e)
            }
            session = null
            try {
                device?.close()
            } catch (e: Exception) {
                Log.w(TAG, "fermeture de caméra", e)
            }
            device = null
            done.countDown()
        }
        done.await(2, TimeUnit.SECONDS)
        // Le lecteur est fermé sur le fil des images, après l'image éventuellement en cours.
        val closed = CountDownLatch(1)
        val ih = img
        if (ih != null) {
            ih.post {
                reader?.setOnImageAvailableListener(null, null)
                reader?.close()
                reader = null
                previewSurface?.release()
                previewSurface = null
                closed.countDown()
            }
            closed.await(1, TimeUnit.SECONDS)
        }
        ct.quitSafely()
        ct.join(1000)
        imgThread?.quitSafely()
        imgThread?.join(1000)
        camThread = null
        imgThread = null
        cam = null
        img = null
        _status.value = _status.value.copy(phase = FastCameraPhase.IDLE)
    }

    /**
     * Refait la mise au point puis la reverrouille (AF CANCEL puis START). En mode de secours,
     * refait aussi la mesure d'exposition ([remeter]).
     */
    fun refocus() {
        val h = cam ?: return
        h.post {
            val p = plan ?: return@post
            if (session == null) return@post
            if (!p.manualExposure) return@post remeterNow()
            if (p.afMode == null) return@post
            trigger(CameraMetadata.CONTROL_AF_TRIGGER_CANCEL)
            trigger(CameraMetadata.CONTROL_AF_TRIGGER_START)
        }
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
        locked = false
        val seq = ++meterSeq
        if (!repeat(lock = false)) return
        if (p.afMode != null) trigger(CameraMetadata.CONTROL_AF_TRIGGER_CANCEL)
        _status.value = _status.value.copy(phase = FastCameraPhase.WARMUP, settingsConfirmed = null, lockNote = null)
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
    private fun open(id: String, settings: FastCaptureSettings, preview: SurfaceTexture?) {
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
        locked = false
        _status.value = FastCameraStatus(FastCameraPhase.OPENING, id, p, caps.sensorOrientation)
        p.notes.forEach { Log.i(TAG, "plan : $it") }
        val gen = ++generation
        try {
            manager.openCamera(id, object : CameraDevice.StateCallback() {
                override fun onOpened(d: CameraDevice) {
                    if (gen != generation) {
                        d.close()
                        return
                    }
                    device = d
                    configure(p, preview, settings, gen)
                }

                override fun onDisconnected(d: CameraDevice) {
                    d.close()
                    if (device === d) device = null
                    if (gen == generation) fail("caméra déconnectée (utilisée par une autre application ?)")
                }

                override fun onError(d: CameraDevice, error: Int) {
                    d.close()
                    if (device === d) device = null
                    if (gen == generation) fail("erreur caméra $error")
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

    private fun configure(p: FastPlan, tex: SurfaceTexture?, settings: FastCaptureSettings, gen: Int) {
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
                if (gen != generation) {
                    s.close()
                    return
                }
                session = s
                // Chauffe : AE, AF continu et AWB automatiques, traitements coupés.
                if (!repeat(lock = false)) return
                _status.value = _status.value.copy(phase = FastCameraPhase.WARMUP)
                val seq = ++meterSeq
                cam?.postDelayed({ lockWhenReady(gen, seq, SystemClock.elapsedRealtime()) }, settings.warmupMs)
            }

            override fun onConfigureFailed(s: CameraCaptureSession) {
                if (gen == generation) fail("session ${p.size} refusée par la caméra (aperçu : ${previewSurface != null})")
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

    private fun lockStep() {
        if (session == null) return
        locked = true
        // Les résultats des requêtes de chauffe encore en vol (numéro ≤ celui-ci) ne comptent pas.
        settle.begin(lastFrameNumber)
        lockRequestedAtMs = SystemClock.elapsedRealtime()
        if (!repeat(lock = true)) return
        if (plan?.afMode != null) trigger(CameraMetadata.CONTROL_AF_TRIGGER_START)
        _status.value = _status.value.copy(phase = FastCameraPhase.LOCKING)
        val gen = generation
        val seq = meterSeq
        cam?.postDelayed({
            if (gen == generation && seq == meterSeq && _status.value.phase == FastCameraPhase.LOCKING) {
                val m = lastMeta
                val p = plan ?: return@postDelayed
                val pending = LockCheck.pending(m?.exposureNs, m?.iso, m?.afState, m?.awbState, p, m?.aeState)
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
        Log.i(TAG, "capture : verrous ${if (confirmed) "confirmés" else "NON confirmés"} ${note ?: ""}")
    }

    private fun build(lock: Boolean): CaptureRequest.Builder? {
        val d = device ?: return null
        val r = reader ?: return null
        val p = plan ?: return null
        val b = d.createCaptureRequest(CameraDevice.TEMPLATE_RECORD)
        previewSurface?.let { b.addTarget(it) }
        b.addTarget(r.surface)
        b.set(CaptureRequest.CONTROL_MODE, CameraMetadata.CONTROL_MODE_AUTO)
        val ae = FastCameraPlanner.aeRequest(p, lock)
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
        if (p.awbLock) b.set(CaptureRequest.CONTROL_AWB_LOCK, lock)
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

    private fun repeat(lock: Boolean): Boolean {
        val s = session ?: return false
        return try {
            val b = build(lock) ?: return false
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
            val b = build(locked) ?: return
            b.set(CaptureRequest.CONTROL_AF_TRIGGER, t)
            s.capture(b.build(), results, cam)
        } catch (e: Exception) {
            Log.w(TAG, "déclenchement AF refusé", e)
        }
    }

    private val results = object : CameraCaptureSession.CaptureCallback() {
        override fun onCaptureCompleted(s: CameraCaptureSession, request: CaptureRequest, result: TotalCaptureResult) {
            captureResults.incrementAndGet()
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
            if (_status.value.phase == FastCameraPhase.LOCKING) {
                val p = plan ?: return
                // Résultat d'une requête antérieure au verrouillage : ignoré (labo : checkLock).
                if (!settle.accept(fn)) return
                val pending = LockCheck.pending(m.exposureNs, m.iso, m.afState, m.awbState, p, m.aeState)
                if (pending.isEmpty() && settle.settled) running(confirmed = true, note = null, minTs = ts)
            }
        }

        override fun onCaptureFailed(s: CameraCaptureSession, request: CaptureRequest, failure: CaptureFailure) {
            captureFailures.incrementAndGet()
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
