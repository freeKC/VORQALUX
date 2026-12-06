package com.vorqalux.receiver.camera

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.ImageFormat
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureFailure
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.CaptureResult
import android.hardware.camera2.TotalCaptureResult
import android.hardware.camera2.params.MeteringRectangle
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.SessionConfiguration
import android.media.Image
import android.media.ImageReader
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.util.Log
import android.util.Range
import android.view.Surface
import androidx.core.content.ContextCompat
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.nio.ByteBuffer
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicLongArray

/** Destinataire des plans Y (appelé sur le fil de traitement dédié). */
fun interface FrameSink {
    /**
     * Traite le plan Y. Le tampon n'est valide que pendant l'appel : l'image est fermée par
     * [Camera2Source] juste après le retour. Rend le code de nativeProcessFrame.
     */
    fun processFrame(
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        rotationDeg: Int,
        timestampNs: Long,
        meta: FrameMeta?,
    ): Int
}

/** Réglages demandés par l'utilisateur (seuls ceux réellement supportés sont appliqués). */
data class ControlSettings(
    val manual: Boolean = false,
    val manualExposureNs: Long = ManualExposure.CANDIDATES_NS[1],
    /** ISO imposé ; null = ISO le plus bas conservant la luminosité de l'AE. */
    val manualIso: Int? = null,
    /**
     * Plafond de pose des modes automatiques (ns) ; null = auto-exposition libre. Ignoré en
     * mode manuel. Voir [ExposureCapController].
     */
    val exposureCapNs: Long? = null,
)

/** Réglages effectivement rapportés par le dernier TotalCaptureResult. */
data class EffectiveControls(
    val aeMode: Int?,
    val afMode: Int?,
    val awbMode: Int?,
    val aeLock: Boolean?,
    val awbLock: Boolean?,
    val aeTargetFps: FpsRange?,
    val noiseReductionMode: Int?,
    val edgeMode: Int?,
    val oisMode: Int?,
    val videoStabilizationMode: Int?,
    val flashMode: Int?,
    val zoomRatio: Float?,
)

/** Phase du pipeline caméra. */
enum class CameraPhase(val label: String) {
    IDLE("arrêtée"),
    OPENING("ouverture"),
    CONFIGURING("configuration de la session"),
    RUNNING("capture en cours"),
    ERROR("erreur"),
}

data class CameraStatus(
    val phase: CameraPhase = CameraPhase.IDLE,
    val cameraId: String? = null,
    val requestedMode: CaptureMode? = null,
    val activeMode: CaptureMode? = null,
    val previewSize: Size2? = null,
    val error: String? = null,
    val note: String? = null,
)

/** Compteurs réels du pipeline caméra côté application (événements comptés, pas estimés). */
data class CameraStats(
    val captureResults: Long,
    val captureFailures: Long,
    val buffersLost: Long,
    val imagesAcquired: Long,
    val imagesDroppedLate: Long,
    val acquireErrors: Long,
    val framesSubmitted: Long,
    val metaUnmatched: Long,
    val returnCodes: Map<String, Long>,
    val cameraFps: Double?,
    val lastJniCallMs: Double?,
    val lastMeta: FrameMeta?,
    val effective: EffectiveControls?,
    val rotationDeg: Int,
    val aeLocked: Boolean,
    val awbLocked: Boolean,
    val focusLocked: Boolean,
    val manualApplied: Boolean,
    val manualExposureNs: Long?,
    val manualIso: Int?,
    val cropRect: String?,
    /** Plafonnement de la pose (modes automatiques). */
    val cap: CapStatus,
    /** Luminance moyenne du dernier plan Y (grille 64×36, 0..255). */
    val lastLuma: Double?,
)

/**
 * Source Camera2 réelle : aperçu (SurfaceTexture d'une TextureView) + ImageReader YUV_420_888.
 *
 * - Fil `vq-camera` : rappels Camera2 et ImageReader (`acquireLatestImage`).
 * - Fil `vq-frame-proc` : remet le plan Y (tampon direct) au [FrameSink] puis ferme l'image dans
 *   un `finally`. Entre les deux, une file de longueur 1 ([LatestSlot]) : si le traitement est en
 *   retard, l'image en attente est fermée et comptée ([CameraStats.imagesDroppedLate]).
 * - Les valeurs effectives (exposition, ISO, durée d'image, décalage rolling shutter, états
 *   AE/AF/AWB) sont associées à chaque image par horodatage capteur.
 */
class Camera2Source(context: Context, private val sink: FrameSink) {
    private val appContext = context.applicationContext
    private val manager = appContext.getSystemService(CameraManager::class.java)

    private val _status = MutableStateFlow(CameraStatus())
    val status: StateFlow<CameraStatus> = _status

    // Ressources (accédées sur le fil caméra).
    private var thread: HandlerThread? = null
    private var handler: Handler? = null
    private var camera: CameraDevice? = null
    private var session: CameraCaptureSession? = null
    private var reader: ImageReader? = null
    private var previewSurface: Surface? = null
    private var previewTexture: SurfaceTexture? = null
    private var info: CameraInfo? = null
    private var mode: CaptureMode? = null
    private var candidates: List<CaptureMode> = emptyList()
    private var controls = ControlSettings()
    private var policy: LockPolicy? = null
    private var focusRegion: MeteringRectangle? = null
    private var displayRotationDeg = 0
    private var startedAtMs = 0L
    private var manualApplied = false
    private var appliedIso: Int? = null
    private var autoReference: FrameMeta? = null
    private var generation = 0

    // Plafonnement de la pose (fil caméra uniquement ; [capStatus] est publié pour l'interface).
    private var capCtl: ExposureCapController? = null
    private var capPlan: ExposurePlan? = null
    private var capResults = 0L
    private var capOver = 0L
    @Volatile private var capStatus = CapStatus(CapPhase.OFF)
    @Volatile private var lastLuma: Double? = null

    // Fil de traitement.
    @Volatile private var processing = false
    private var procThread: Thread? = null
    private val slot = LatestSlot<Image> { it.close() }
    private val ring = CaptureMetaRing(48)
    private val fpsMeter = FpsMeter(64)

    @Volatile var rotationDeg: Int = 0
        private set

    // Compteurs.
    private val captureResults = AtomicLong()
    private val captureFailures = AtomicLong()
    private val buffersLost = AtomicLong()
    private val acquireErrors = AtomicLong()
    private val framesSubmitted = AtomicLong()
    private val metaUnmatched = AtomicLong()
    private val rcCounts = AtomicLongArray(10) // index 0 = OK (≥ 0), 1..8 = -1..-8, 9 = autre
    @Volatile private var lastJniCallNs: Long = -1
    @Volatile private var lastMeta: FrameMeta? = null
    @Volatile private var lastEffective: EffectiveControls? = null
    @Volatile private var lastCrop: String? = null

    fun stats(): CameraStats {
        val codes = linkedMapOf<String, Long>()
        val names = listOf("OK", "E_INVALID_HANDLE", "E_INVALID_ARGUMENT", "E_BUFFER_TOO_SMALL", "E_BUSY",
            "E_PAUSED", "E_CLOSED", "E_BACKLOG_FULL", "E_INTERNAL", "AUTRE")
        for (i in names.indices) {
            val v = rcCounts.get(i)
            if (v > 0) codes[names[i]] = v
        }
        val p = policy
        return CameraStats(
            captureResults = captureResults.get(),
            captureFailures = captureFailures.get(),
            buffersLost = buffersLost.get(),
            imagesAcquired = slot.offered.get(),
            imagesDroppedLate = slot.dropped.get(),
            acquireErrors = acquireErrors.get(),
            framesSubmitted = framesSubmitted.get(),
            metaUnmatched = metaUnmatched.get(),
            returnCodes = codes,
            cameraFps = fpsMeter.fps(),
            lastJniCallMs = lastJniCallNs.takeIf { it >= 0 }?.let { it / 1e6 },
            lastMeta = lastMeta,
            effective = lastEffective,
            rotationDeg = rotationDeg,
            aeLocked = p?.aeLocked == true,
            awbLocked = p?.awbLocked == true,
            focusLocked = p?.focusLocked == true,
            manualApplied = manualApplied,
            manualExposureNs = if (manualApplied) controls.manualExposureNs else null,
            manualIso = if (manualApplied) appliedIso else null,
            cropRect = lastCrop,
            cap = capStatus,
            lastLuma = lastLuma,
        )
    }

    // ------------------------------------------------------------------------ démarrage / arrêt

    /**
     * Ouvre la caméra et démarre la capture. Sans effet si déjà démarrée. La permission CAMERA
     * doit être accordée (vérifiée ici).
     */
    fun start(
        camInfo: CameraInfo,
        wanted: CaptureMode,
        preview: SurfaceTexture,
        displayRotation: Int,
        settings: ControlSettings,
    ) {
        if (thread != null) return
        val t = HandlerThread("vq-camera").also { it.start() }
        thread = t
        val h = Handler(t.looper)
        handler = h
        h.post {
            info = camInfo
            candidates = camInfo.modes
            mode = wanted
            controls = settings
            previewTexture = preview
            displayRotationDeg = displayRotation
            rotationDeg = OverlayGeometryBridge.rotation(camInfo, displayRotation)
            policy = LockPolicy(
                aeLockAvailable = camInfo.aeLockAvailable,
                awbLockAvailable = camInfo.awbLockAvailable,
                afLockAvailable = camInfo.afModes.contains(CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO) ||
                    camInfo.afModes.contains(CameraMetadata.CONTROL_AF_MODE_AUTO),
            )
            manualApplied = false
            appliedIso = null
            autoReference = null
            resetCap()
            focusRegion = null
            fpsMeter.reset()
            ring.clear()
            _status.value = CameraStatus(CameraPhase.OPENING, camInfo.id, wanted, null, null)
            startProcessing()
            openCamera(camInfo.id)
        }
    }

    /** Arrête la capture et libère la caméra (bloquant, au plus ~2 s). */
    fun stop() {
        val t = thread ?: return
        val h = handler ?: return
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
                camera?.close()
            } catch (e: Exception) {
                Log.w(TAG, "fermeture de caméra", e)
            }
            camera = null
            done.countDown()
        }
        done.await(2, TimeUnit.SECONDS)
        stopProcessing()
        val closed = CountDownLatch(1)
        h.post {
            slot.drain()
            reader?.close()
            reader = null
            previewSurface?.release()
            previewSurface = null
            closed.countDown()
        }
        closed.await(1, TimeUnit.SECONDS)
        t.quitSafely()
        t.join(1000)
        thread = null
        handler = null
        _status.value = _status.value.copy(phase = CameraPhase.IDLE)
    }

    val isRunning: Boolean get() = thread != null

    // ------------------------------------------------------------------------ commandes

    /** Rotation d'affichage modifiée (degrés) : met à jour la rotation passée au natif. */
    fun setDisplayRotation(deg: Int) {
        val h = handler ?: return
        h.post {
            displayRotationDeg = deg
            info?.let { rotationDeg = OverlayGeometryBridge.rotation(it, deg) }
        }
    }

    /** Nouveaux réglages (mode manuel, exposition, ISO). */
    fun updateControls(settings: ControlSettings) {
        val h = handler ?: return
        h.post {
            val wasManual = controls.manual
            val capChanged = controls.exposureCapNs != settings.exposureCapNs || wasManual != settings.manual
            controls = settings
            if (capChanged) resetCap()
            if (!settings.manual) {
                manualApplied = false
                appliedIso = null
            } else if (wasManual && manualApplied) {
                applyManual(autoReference)
            }
            submitRepeating()
        }
    }

    /** État d'accrochage de l'écran émetteur (instantané natif, 4–10 Hz) → politique de verrous. */
    fun onScreenLockState(locked: Boolean) {
        val h = handler ?: return
        h.post {
            val p = policy ?: return@post
            val before = Triple(p.aeLocked, p.awbLocked, p.focusLocked)
            val m = lastMeta
            val d = p.update(SystemClock.elapsedRealtime(), locked, m?.aeState, m?.awbState, m?.afState, !manualApplied && capPlan == null)
            // Pose plafonnée (AE OFF, donc sans verrou AE) : la régulation est figée selon la
            // même règle que le verrou AE (écran accroché et stable), pour tous les modes auto.
            capCtl?.let { c ->
                if (c.hold != p.exposureHold) {
                    c.setHold(p.exposureHold)
                    publishCap()
                }
            }
            when (d.focus) {
                FocusAction.LOCK -> triggerAf(CameraMetadata.CONTROL_AF_TRIGGER_START)
                FocusAction.UNLOCK -> {
                    focusRegion = null
                    triggerAf(CameraMetadata.CONTROL_AF_TRIGGER_CANCEL)
                }
                FocusAction.NONE -> Unit
            }
            if (before.first != p.aeLocked || before.second != p.awbLocked || d.focus == FocusAction.UNLOCK) {
                submitRepeating()
            }
        }
    }

    /**
     * Refaire le point sur un point du plan capteur (toucher sur l'aperçu). Utilise une région
     * AF si la caméra en annonce (CONTROL_MAX_REGIONS_AF > 0), sinon un déclenchement global.
     */
    fun focusAt(imageX: Double, imageY: Double) {
        val h = handler ?: return
        h.post {
            val ci = info ?: return@post
            val m = mode ?: return@post
            if (!(ci.afModes.contains(CameraMetadata.CONTROL_AF_MODE_AUTO))) return@post
            focusRegion = if (ci.maxAfRegions > 0) afRegion(ci, m.size, imageX, imageY) else null
            triggerAf(CameraMetadata.CONTROL_AF_TRIGGER_CANCEL)
            submitRepeating()
            triggerAf(CameraMetadata.CONTROL_AF_TRIGGER_START)
            policy?.markFocusLockedByUser()
        }
    }

    // ------------------------------------------------------------------------ interne : caméra

    @SuppressLint("MissingPermission")
    private fun openCamera(id: String) {
        if (ContextCompat.checkSelfPermission(appContext, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            fail("permission CAMERA refusée")
            return
        }
        val gen = generation
        try {
            manager.openCamera(id, object : CameraDevice.StateCallback() {
                override fun onOpened(device: CameraDevice) {
                    if (gen != generation) {
                        device.close()
                        return
                    }
                    camera = device
                    startedAtMs = SystemClock.elapsedRealtime()
                    mode?.let { configure(it, tried = emptySet()) }
                }

                override fun onDisconnected(device: CameraDevice) {
                    device.close()
                    if (camera === device) camera = null
                    if (gen == generation) fail("caméra déconnectée (utilisée par une autre application ?)")
                }

                override fun onError(device: CameraDevice, error: Int) {
                    device.close()
                    if (camera === device) camera = null
                    val why = when (error) {
                        ERROR_CAMERA_IN_USE -> "caméra déjà utilisée"
                        ERROR_MAX_CAMERAS_IN_USE -> "trop de caméras ouvertes"
                        ERROR_CAMERA_DISABLED -> "caméra désactivée par une stratégie de l'appareil"
                        ERROR_CAMERA_DEVICE -> "erreur matérielle de la caméra"
                        ERROR_CAMERA_SERVICE -> "erreur du service caméra"
                        else -> "erreur caméra $error"
                    }
                    if (gen == generation) fail(why)
                }
            }, handler)
        } catch (e: CameraAccessException) {
            fail("accès caméra impossible : ${e.message}")
        } catch (e: SecurityException) {
            fail("permission CAMERA refusée")
        } catch (e: IllegalArgumentException) {
            fail("caméra $id inconnue")
        }
    }

    private fun configure(m: CaptureMode, tried: Set<String>) {
        val cam = camera ?: return
        val ci = info ?: return
        val tex = previewTexture ?: return
        val pSize = CaptureModes.previewSize(ci.previewSizes, m.size)
        if (pSize == null) {
            fallbackOrFail(m, tried, "aucune taille d'aperçu de même format que ${m.size}")
            return
        }
        mode = m
        reader?.close()
        previewSurface?.release()
        tex.setDefaultBufferSize(pSize.width, pSize.height)
        val ps = Surface(tex)
        previewSurface = ps
        val r = ImageReader.newInstance(m.size.width, m.size.height, ImageFormat.YUV_420_888, MAX_IMAGES)
        reader = r
        r.setOnImageAvailableListener({ rd ->
            val img = try {
                rd.acquireLatestImage()
            } catch (e: IllegalStateException) {
                acquireErrors.incrementAndGet()
                null
            }
            if (img != null) slot.offer(img)
        }, handler)
        _status.value = _status.value.copy(phase = CameraPhase.CONFIGURING, activeMode = null, previewSize = pSize)
        val gen = generation
        val cb = object : CameraCaptureSession.StateCallback() {
            override fun onConfigured(s: CameraCaptureSession) {
                if (gen != generation) {
                    s.close()
                    return
                }
                session = s
                val note = if (_status.value.requestedMode?.id != m.id) {
                    "mode ${_status.value.requestedMode?.label} refusé par la caméra : repli sur ${m.label}"
                } else {
                    null
                }
                _status.value = _status.value.copy(phase = CameraPhase.RUNNING, activeMode = m, previewSize = pSize, error = null, note = note)
                submitRepeating()
            }

            override fun onConfigureFailed(s: CameraCaptureSession) {
                if (gen != generation) return
                fallbackOrFail(m, tried, "session ${m.label} refusée par la caméra")
            }
        }
        try {
            if (Build.VERSION.SDK_INT >= 28) {
                val outputs = listOf(OutputConfiguration(ps), OutputConfiguration(r.surface))
                val exec = Executor { cmd -> handler?.post(cmd) }
                cam.createCaptureSession(SessionConfiguration(SessionConfiguration.SESSION_REGULAR, outputs, exec, cb))
            } else {
                @Suppress("DEPRECATION")
                cam.createCaptureSession(listOf(ps, r.surface), cb, handler)
            }
        } catch (e: CameraAccessException) {
            fallbackOrFail(m, tried, "création de session impossible : ${e.message}")
        } catch (e: IllegalArgumentException) {
            fallbackOrFail(m, tried, "combinaison de flux refusée : ${e.message}")
        }
    }

    private fun fallbackOrFail(m: CaptureMode, tried: Set<String>, why: String) {
        Log.w(TAG, why)
        val next = CaptureModes.fallbacks(candidates, m).firstOrNull { it.id !in tried && it.id != m.id }
        if (next == null) {
            fail(why)
        } else {
            _status.value = _status.value.copy(note = "$why ; essai de ${next.label}")
            configure(next, tried + m.id)
        }
    }

    private fun fail(why: String) {
        Log.e(TAG, "caméra : $why")
        _status.value = _status.value.copy(phase = CameraPhase.ERROR, error = why)
    }

    private fun afRegion(ci: CameraInfo, stream: Size2, ix: Double, iy: Double): MeteringRectangle? {
        val a = ci.activeArray ?: return null
        // Le flux est un recadrage centré de la zone active, au même rapport d'aspect.
        val aw = a.width().toDouble()
        val ah = a.height().toDouble()
        val sAspect = stream.width.toDouble() / stream.height
        val (cw, ch) = if (aw / ah > sAspect) (ah * sAspect) to ah else aw to (aw / sAspect)
        val ox = (aw - cw) / 2
        val oy = (ah - ch) / 2
        val x = ox + ix / stream.width * cw
        val y = oy + iy / stream.height * ch
        val half = (cw * 0.06).coerceAtLeast(16.0)
        val left = (x - half).coerceIn(0.0, aw - 1)
        val top = (y - half).coerceIn(0.0, ah - 1)
        val w = (2 * half).coerceAtMost(aw - left)
        val h = (2 * half).coerceAtMost(ah - top)
        return MeteringRectangle(left.toInt(), top.toInt(), w.toInt(), h.toInt(), MeteringRectangle.METERING_WEIGHT_MAX)
    }

    private fun buildRequest(): CaptureRequest.Builder? {
        val cam = camera ?: return null
        val ci = info ?: return null
        val m = mode ?: return null
        val ps = previewSurface ?: return null
        val r = reader ?: return null
        val p = policy
        val b = cam.createCaptureRequest(CameraDevice.TEMPLATE_RECORD)
        b.addTarget(ps)
        b.addTarget(r.surface)
        b.set(CaptureRequest.CONTROL_MODE, CameraMetadata.CONTROL_MODE_AUTO)

        // Exposition.
        val cp = capPlan
        if (manualApplied && ci.manualSensor) {
            b.set(CaptureRequest.CONTROL_AE_MODE, CameraMetadata.CONTROL_AE_MODE_OFF)
            b.set(CaptureRequest.SENSOR_EXPOSURE_TIME, controls.manualExposureNs)
            appliedIso?.let { b.set(CaptureRequest.SENSOR_SENSITIVITY, it) }
            b.set(CaptureRequest.SENSOR_FRAME_DURATION, maxOf(m.frameDurationNs, m.minFrameDurationNs))
        } else if (cp != null && ci.manualSensor) {
            // Pose plafonnée : AE OFF, pose et ISO calculés depuis la mesure de l'AE.
            b.set(CaptureRequest.CONTROL_AE_MODE, CameraMetadata.CONTROL_AE_MODE_OFF)
            b.set(CaptureRequest.SENSOR_EXPOSURE_TIME, cp.exposureNs)
            b.set(CaptureRequest.SENSOR_SENSITIVITY, cp.iso)
            b.set(CaptureRequest.SENSOR_FRAME_DURATION, maxOf(m.frameDurationNs, m.minFrameDurationNs))
        } else {
            b.set(CaptureRequest.CONTROL_AE_MODE, CameraMetadata.CONTROL_AE_MODE_ON)
            b.set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(m.aeRange.lower, m.aeRange.upper))
            if (ci.aeLockAvailable) b.set(CaptureRequest.CONTROL_AE_LOCK, p?.aeLocked == true)
        }

        // Mise au point : continue (vidéo), ou AUTO sur une région après un toucher.
        val region = focusRegion
        when {
            region != null && ci.afModes.contains(CameraMetadata.CONTROL_AF_MODE_AUTO) -> {
                b.set(CaptureRequest.CONTROL_AF_MODE, CameraMetadata.CONTROL_AF_MODE_AUTO)
                b.set(CaptureRequest.CONTROL_AF_REGIONS, arrayOf(region))
            }
            ci.afModes.contains(CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO) ->
                b.set(CaptureRequest.CONTROL_AF_MODE, CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO)
            ci.afModes.contains(CameraMetadata.CONTROL_AF_MODE_AUTO) ->
                b.set(CaptureRequest.CONTROL_AF_MODE, CameraMetadata.CONTROL_AF_MODE_AUTO)
            else -> Unit // focale fixe : aucun réglage imposé
        }

        // Balance des blancs.
        b.set(CaptureRequest.CONTROL_AWB_MODE, CameraMetadata.CONTROL_AWB_MODE_AUTO)
        if (ci.awbLockAvailable) b.set(CaptureRequest.CONTROL_AWB_LOCK, p?.awbLocked == true)

        // Traitements désactivés uniquement s'ils sont annoncés (sinon : valeur par défaut).
        if (ci.videoStabilizationModes.contains(CameraMetadata.CONTROL_VIDEO_STABILIZATION_MODE_OFF)) {
            b.set(CaptureRequest.CONTROL_VIDEO_STABILIZATION_MODE, CameraMetadata.CONTROL_VIDEO_STABILIZATION_MODE_OFF)
        }
        if (ci.oisModes.contains(CameraMetadata.LENS_OPTICAL_STABILIZATION_MODE_OFF)) {
            b.set(CaptureRequest.LENS_OPTICAL_STABILIZATION_MODE, CameraMetadata.LENS_OPTICAL_STABILIZATION_MODE_OFF)
        }
        pickOffFast(ci.noiseReductionModes)?.let { b.set(CaptureRequest.NOISE_REDUCTION_MODE, it) }
        pickOffFast(ci.edgeModes)?.let { b.set(CaptureRequest.EDGE_MODE, it) }

        // Torche éteinte ; aucun zoom numérique.
        b.set(CaptureRequest.FLASH_MODE, CameraMetadata.FLASH_MODE_OFF)
        if (Build.VERSION.SDK_INT >= 30 && ci.zoomRatioRange != null && ci.supportsRequestKey(CaptureRequest.CONTROL_ZOOM_RATIO)) {
            b.set(CaptureRequest.CONTROL_ZOOM_RATIO, 1.0f)
        }
        return b
    }

    private fun pickOffFast(modes: List<Int>): Int? = when {
        modes.contains(0) -> 0 // OFF
        modes.contains(1) -> 1 // FAST
        else -> null
    }

    private fun submitRepeating() {
        val s = session ?: return
        val b = try {
            buildRequest()
        } catch (e: Exception) {
            fail("requête de capture invalide : ${e.message}")
            null
        } ?: return
        try {
            s.setRepeatingRequest(b.build(), captureCallback, handler)
        } catch (e: CameraAccessException) {
            fail("requête répétée refusée : ${e.message}")
        } catch (e: IllegalStateException) {
            Log.w(TAG, "session fermée pendant la mise à jour", e)
        } catch (e: IllegalArgumentException) {
            if (capPlan != null) {
                // Pose manuelle refusée par cet appareil : retour à l'auto-exposition, affiché.
                Log.w(TAG, "pose plafonnée refusée", e)
                capCtl = null
                capPlan = null
                capStatus = capStatus.copy(phase = CapPhase.UNSUPPORTED, note = "pose manuelle refusée : ${e.message}")
                submitRepeating()
            } else {
                fail("réglage refusé : ${e.message}")
            }
        }
    }

    /** (Ré)initialise le plafonnement selon les réglages et les capacités annoncées. */
    private fun resetCap() {
        capCtl = null
        capPlan = null
        capResults = 0
        capOver = 0
        val ci = info
        val cap = controls.exposureCapNs
        val er = ci?.exposureRangeNs
        val ir = ci?.isoRange
        capStatus = when {
            controls.manual || cap == null || ci == null -> CapStatus(CapPhase.OFF)
            !ci.manualSensor -> CapStatus(CapPhase.UNSUPPORTED, cap, note = "MANUAL_SENSOR non annoncé par cette caméra")
            CameraMetadata.CONTROL_AE_MODE_OFF !in ci.aeModes ->
                CapStatus(CapPhase.UNSUPPORTED, cap, note = "CONTROL_AE_MODE_OFF non annoncé")
            er == null || ir == null -> CapStatus(CapPhase.UNSUPPORTED, cap, note = "plages d'exposition ou d'ISO non annoncées")
            else -> ExposureCapController(cap, er, ir).also { capCtl = it }.status()
        }
    }

    private fun publishCap() {
        val c = capCtl ?: return
        capStatus = c.status().copy(resultsSinceSwitch = capResults, resultsOverCap = capOver)
    }

    /** Luminance moyenne récente (fil caméra) : régulation du plafonnement. */
    private fun onLumaSample(luma: Double) {
        val c = capCtl ?: return
        val p = c.onLuma(SystemClock.elapsedRealtime(), luma)
        if (p != null && !controls.manual) {
            capPlan = p
            submitRepeating()
        }
        publishCap()
    }

    private fun triggerAf(trigger: Int) {
        val s = session ?: return
        val b = try {
            buildRequest()
        } catch (e: Exception) {
            null
        } ?: return
        b.set(CaptureRequest.CONTROL_AF_TRIGGER, trigger)
        try {
            s.capture(b.build(), captureCallback, handler)
        } catch (e: Exception) {
            Log.w(TAG, "déclenchement AF refusé", e)
        }
    }

    private fun applyManual(ref: FrameMeta?) {
        val ci = info ?: return
        val isoRange = ci.isoRange ?: return
        appliedIso = controls.manualIso?.coerceIn(isoRange.first, isoRange.second)
            ?: ManualExposure.iso(ref?.exposureNs, ref?.iso, controls.manualExposureNs, isoRange.first, isoRange.second)
        manualApplied = true
    }

    private val captureCallback = object : CameraCaptureSession.CaptureCallback() {
        override fun onCaptureCompleted(s: CameraCaptureSession, request: CaptureRequest, result: TotalCaptureResult) {
            val ts = result.get(CaptureResult.SENSOR_TIMESTAMP) ?: return
            captureResults.incrementAndGet()
            fpsMeter.add(ts)
            val meta = FrameMeta(
                timestampNs = ts,
                exposureNs = result.get(CaptureResult.SENSOR_EXPOSURE_TIME),
                iso = result.get(CaptureResult.SENSOR_SENSITIVITY),
                frameDurationNs = result.get(CaptureResult.SENSOR_FRAME_DURATION),
                rollingShutterSkewNs = result.get(CaptureResult.SENSOR_ROLLING_SHUTTER_SKEW),
                aeState = result.get(CaptureResult.CONTROL_AE_STATE),
                afState = result.get(CaptureResult.CONTROL_AF_STATE),
                awbState = result.get(CaptureResult.CONTROL_AWB_STATE),
                focusDistanceDiopters = result.get(CaptureResult.LENS_FOCUS_DISTANCE),
            )
            ring.put(meta)
            lastMeta = meta
            lastEffective = EffectiveControls(
                aeMode = result.get(CaptureResult.CONTROL_AE_MODE),
                afMode = result.get(CaptureResult.CONTROL_AF_MODE),
                awbMode = result.get(CaptureResult.CONTROL_AWB_MODE),
                aeLock = result.get(CaptureResult.CONTROL_AE_LOCK),
                awbLock = result.get(CaptureResult.CONTROL_AWB_LOCK),
                aeTargetFps = result.get(CaptureResult.CONTROL_AE_TARGET_FPS_RANGE)?.let { FpsRange(it.lower, it.upper) },
                noiseReductionMode = result.get(CaptureResult.NOISE_REDUCTION_MODE),
                edgeMode = result.get(CaptureResult.EDGE_MODE),
                oisMode = result.get(CaptureResult.LENS_OPTICAL_STABILIZATION_MODE),
                videoStabilizationMode = result.get(CaptureResult.CONTROL_VIDEO_STABILIZATION_MODE),
                flashMode = result.get(CaptureResult.FLASH_MODE),
                zoomRatio = if (Build.VERSION.SDK_INT >= 30) result.get(CaptureResult.CONTROL_ZOOM_RATIO) else null,
            )
            // Plafonnement de la pose : bascule après mesure de l'AE, puis contrôle de la pose
            // réellement appliquée (résultats de capture, pas la requête).
            val cc = capCtl
            if (cc != null && !controls.manual) {
                val cpNow = capPlan
                if (cpNow == null) {
                    val p = cc.onAutoResult(
                        SystemClock.elapsedRealtime(), meta.aeState, meta.exposureNs, meta.iso,
                        result.get(CaptureResult.CONTROL_AE_ANTIBANDING_MODE),
                        result.get(CaptureResult.STATISTICS_SCENE_FLICKER),
                    )
                    if (p != null) {
                        capPlan = p
                        capResults = 0
                        capOver = 0
                        Log.i(
                            TAG,
                            "pose plafonnée : AE ${meta.exposureNs} ns × ISO ${meta.iso} -> ${p.exposureNs} ns ISO ${p.iso} " +
                                "(plafond ${cc.capNs} ns" + (cc.mains?.let { m -> ", automatique : ${m.reason}" } ?: "") + ")",
                        )
                        submitRepeating()
                    }
                } else {
                    capResults++
                    val e = meta.exposureNs
                    // Les premières images suivant une requête portent encore l'ancien réglage.
                    if (capResults > CAP_SETTLE_RESULTS && e != null && e > cc.capNs + cc.capNs / 50) capOver++
                }
                if (captureResults.get() % 10 == 0L || capPlan !== cpNow) publishCap()
            }
            // Mode manuel : appliqué seulement APRÈS mesure de l'auto-exposition (DOSSIER §10.1).
            if (controls.manual && !manualApplied && info?.manualSensor == true) {
                val ae = meta.aeState
                val converged = ae == CamConst.AE_STATE_CONVERGED || ae == CamConst.AE_STATE_LOCKED
                val waited = SystemClock.elapsedRealtime() - startedAtMs > MANUAL_SWITCH_TIMEOUT_MS
                if ((converged && captureResults.get() > 10) || waited) {
                    autoReference = meta
                    applyManual(meta)
                    submitRepeating()
                }
            }
        }

        override fun onCaptureFailed(s: CameraCaptureSession, request: CaptureRequest, failure: CaptureFailure) {
            captureFailures.incrementAndGet()
        }

        override fun onCaptureBufferLost(s: CameraCaptureSession, request: CaptureRequest, target: Surface, frameNumber: Long) {
            buffersLost.incrementAndGet()
        }
    }

    // ------------------------------------------------------------------------ interne : traitement

    private fun startProcessing() {
        processing = true
        val t = Thread({ processLoop() }, "vq-frame-proc")
        t.priority = Thread.NORM_PRIORITY + 1
        procThread = t
        t.start()
    }

    private fun stopProcessing() {
        processing = false
        procThread?.let {
            it.interrupt()
            it.join(2000)
        }
        procThread = null
    }

    // Luminance accumulée sur le fil de traitement, transmise au fil caméra tous les 100 ms.
    private var lumaSum = 0.0
    private var lumaCount = 0
    private var lumaSentMs = 0L

    private fun processLoop() {
        while (processing) {
            val img = try {
                slot.take(100)
            } catch (e: InterruptedException) {
                null
            } ?: continue
            try {
                val plane = img.planes[0]
                val ts = img.timestamp
                val meta = try {
                    ring.await(ts, META_WAIT_MS)
                } catch (e: InterruptedException) {
                    null
                }
                if (meta == null) metaUnmatched.incrementAndGet()
                val crop = img.cropRect
                if (crop != null && (crop.left != 0 || crop.top != 0 || crop.width() != img.width || crop.height() != img.height)) {
                    lastCrop = crop.toShortString()
                }
                val luma = LumaMeter.mean(plane.buffer, img.width, img.height, plane.rowStride, plane.pixelStride)
                if (!luma.isNaN()) {
                    lastLuma = luma
                    lumaSum += luma
                    lumaCount++
                    val nowMs = SystemClock.elapsedRealtime()
                    if (nowMs - lumaSentMs >= LUMA_POST_MS) {
                        val avg = lumaSum / lumaCount
                        lumaSum = 0.0
                        lumaCount = 0
                        lumaSentMs = nowMs
                        handler?.post { onLumaSample(avg) }
                    }
                }
                val t0 = System.nanoTime()
                val rc = sink.processFrame(
                    plane.buffer, img.width, img.height, plane.rowStride, plane.pixelStride,
                    rotationDeg, ts, meta,
                )
                lastJniCallNs = System.nanoTime() - t0
                framesSubmitted.incrementAndGet()
                val idx = when {
                    rc >= 0 -> 0
                    rc in -8..-1 -> -rc
                    else -> 9
                }
                rcCounts.incrementAndGet(idx)
            } catch (e: IllegalStateException) {
                // Image déjà fermée (arrêt en cours) : rien à traiter.
                acquireErrors.incrementAndGet()
            } finally {
                img.close()
            }
        }
    }

    companion object {
        private const val TAG = "VQ-Camera"
        /** maxImages de l'ImageReader (DOSSIER §10.1 : 3–4). */
        const val MAX_IMAGES = 4
        /** Attente maximale du TotalCaptureResult d'une image (ms). */
        const val META_WAIT_MS = 10L
        /** Bascule en manuel au plus tard après ce délai même sans convergence AE. */
        const val MANUAL_SWITCH_TIMEOUT_MS = 3_000L
        /** Période d'envoi de la luminance mesurée au régulateur de pose (ms). */
        const val LUMA_POST_MS = 100L
        /** Résultats ignorés après une nouvelle requête avant de contrôler la pose effective. */
        const val CAP_SETTLE_RESULTS = 10L
    }
}

/** Calcul de rotation partagé avec l'interface. */
object OverlayGeometryBridge {
    fun rotation(info: CameraInfo, displayRotationDeg: Int): Int =
        com.vorqalux.receiver.ui.OverlayGeometry.imageRotation(info.sensorOrientation, displayRotationDeg, info.isFront)
}
