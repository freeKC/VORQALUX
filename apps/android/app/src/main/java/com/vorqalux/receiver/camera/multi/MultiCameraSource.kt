package com.vorqalux.receiver.camera.multi

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.ImageFormat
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
import android.util.Log
import android.util.Range
import android.view.Surface
import androidx.core.content.ContextCompat
import java.util.concurrent.Executor
import java.util.concurrent.atomic.AtomicLong

/** Filtre d'injection de panne (débogage) : faux = l'image est fermée comme si elle n'était jamais arrivée. */
fun interface SourceGate {
    fun pass(source: Int, generation: Int): Boolean

    companion object {
        val OPEN = SourceGate { _, _ -> true }
    }
}

/** Événements de la source Camera2 (trace). */
sealed interface SourceEvent {
    val generation: Int

    /** isSessionConfigurationSupported (API 29+) : contrôle préalable, PAS une preuve de stabilité. */
    data class SessionCheck(override val generation: Int, val supported: Boolean?, val detail: String?) : SourceEvent
    data class Closed(override val generation: Int, val closeMs: Long, val reason: String) : SourceEvent
    data class DeviceProblem(override val generation: Int, val what: String, val current: Boolean) : SourceEvent
    data class RequestApplied(override val generation: Int, val notes: List<String>) : SourceEvent
}

/**
 * Source Camera2 multicapteur (directive du 2026-12-09, § 3 et § 4) : UNE caméra logique ouverte,
 * une OutputConfiguration par capteur choisi (setPhysicalCameraId, API 28), stream use case
 * facultatif (API 33), une SessionConfiguration commune, isSessionConfigurationSupported
 * consulté et journalisé (API 29), une requête répétée ciblant toutes les surfaces. Mode natif :
 * une caméra ouverte classiquement, un flux logique. Sous l'API 28 : session classique
 * (createCaptureSession sur des surfaces), flux logique seulement.
 *
 * Fils :
 * - fil de contrôle [control] (partagé avec le [CaptureSupervisor]) : rappels Camera2, requêtes,
 *   résultats de capture (métadonnées physiques, synchronisation) ;
 * - un fil d'images par source (`vq-mc-image-K`, priorité d'affichage) : acquireNextImage en
 *   boucle, plan Y remis au [sink] SANS copie ni conversion, puis close() dans un finally ;
 *   jamais d'attente : si le puits refuse, l'image est comptée abandonnée et fermée ;
 * - un fil de fermeture jetable par génération (`vq-mc-close-N`) : CameraDevice.close() peut
 *   bloquer longtemps quand le HAL est figé, il ne doit pas bloquer le fil de contrôle.
 *
 * Allocations en régime établi, côté application : aucune sur le fil des images (tableaux par
 * source préalloués ; la zone utile n'est relue que toutes les [CROP_EVERY] images). Restent
 * celles du système : Image.getPlanes() (copie du tableau des plans), et sur le fil de contrôle
 * le décodage des métadonnées (TotalCaptureResult, cartes des résultats physiques, valeurs
 * encapsulées).
 */
class MultiCameraSource(
    context: Context,
    private val planFor: (List<Int>) -> CapturePlan,
    private val sink: SensorFrameSink,
    private val watchdog: CaptureWatchdog,
    val counters: SourceCounters,
    val sync: SyncAccumulator,
    private val control: Handler,
    private val clock: () -> Long,
    private val gate: SourceGate = SourceGate.OPEN,
    private val events: (SourceEvent) -> Unit = {},
) : RestartableSource {
    private val appContext = context.applicationContext
    private val manager = appContext.getSystemService(CameraManager::class.java)

    /** Rappels vers la supervision (fil de contrôle). */
    var onConfigured: (Int) -> Unit = {}
    var onFailure: (Int, FaultKind, String?) -> Unit = { _, _, _ -> }

    val captureResults = AtomicLong()
    val captureFailures = AtomicLong()
    val staleFrames = AtomicLong()

    private class GenState(val gen: Int, val plan: CapturePlan) {
        var device: CameraDevice? = null
        var session: CameraCaptureSession? = null
        var request: CaptureRequest? = null
        val readers = arrayOfNulls<ImageReader>(CaptureWatchdog.MAX_SOURCES)
        val handlers = arrayOfNulls<Handler>(CaptureWatchdog.MAX_SOURCES)
        val surfaceSource = HashMap<Surface, Int>()
        var callback: CameraCaptureSession.CaptureCallback? = null
        /** Résultat de isSessionConfigurationSupported (null : non consulté ou indisponible). */
        var sessionCheck: Boolean? = null
    }

    /** Ensembles de sources déjà configurés avec succès dans cette acquisition (fil de contrôle). */
    private val configuredSets = HashSet<List<Int>>()
    private val closing = java.util.concurrent.atomic.AtomicInteger()

    private var current: GenState? = null
    private val imageThreads = arrayOfNulls<HandlerThread>(CaptureWatchdog.MAX_SOURCES)
    private val imageHandlers = arrayOfNulls<Handler>(CaptureWatchdog.MAX_SOURCES)
    private val closers = mutableListOf<Thread>()

    /** Métadonnées physiques récentes par source (écrites sur le fil de contrôle). */
    val rings = Array(CaptureWatchdog.MAX_SOURCES) { MetaRing() }

    /** Horodatages des dernières images reçues par source (écrits par les fils des images). */
    val imageTimestamps = Array(CaptureWatchdog.MAX_SOURCES) { TimestampRing() }

    // Propres à chaque fil d'images (un fil par source) : aucune allocation par image.
    private val scratch = Array(CaptureWatchdog.MAX_SOURCES) { LongArray(6) }
    private val cropCountdown = IntArray(CaptureWatchdog.MAX_SOURCES)

    // Propres au fil de contrôle.
    private val syncTs = LongArray(CaptureWatchdog.MAX_SOURCES)
    private val syncExp = LongArray(CaptureWatchdog.MAX_SOURCES)

    /** Plan de la génération courante (lecture pour les statistiques). */
    @Volatile var currentPlan: CapturePlan? = null
        private set

    private fun imageHandler(s: Int): Handler {
        imageHandlers[s]?.let { return it }
        val t = HandlerThread("vq-mc-image-$s", Process.THREAD_PRIORITY_DISPLAY).also { it.start() }
        imageThreads[s] = t
        return Handler(t.looper).also { imageHandlers[s] = it }
    }

    // ---------------------------------------------------------------------------- ouverture

    @SuppressLint("MissingPermission")
    override fun open(generation: Int, sources: List<Int>) {
        val plan = planFor(sources)
        val st = GenState(generation, plan)
        current = st
        currentPlan = plan
        for (s in plan.sources) {
            rings[s].clear()
            imageTimestamps[s].clear()
        }
        sync.resetAll()
        if (ContextCompat.checkSelfPermission(appContext, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            return fail(st, FaultKind.PERMISSION_DENIED, "permission CAMERA non accordée (adb install -g, ou adb shell pm grant ${appContext.packageName} android.permission.CAMERA)")
        }
        val mgr = manager ?: return fail(st, FaultKind.OPEN_FAILED, "CameraManager indisponible")
        try {
            mgr.openCamera(plan.cameraId, deviceCallback(st), control)
        } catch (e: CameraAccessException) {
            fail(st, FaultKind.OPEN_FAILED, "accès caméra impossible : ${e.reason} ${e.message}")
        } catch (e: SecurityException) {
            fail(st, FaultKind.PERMISSION_DENIED, "permission CAMERA refusée")
        } catch (e: IllegalArgumentException) {
            fail(st, FaultKind.OPEN_FAILED, "caméra ${plan.cameraId} inconnue")
        }
    }

    /** Échec signalé à la supervision APRÈS le retour de l'appel en cours (pas de réentrance). */
    private fun fail(st: GenState, kind: FaultKind, detail: String) {
        Log.w(TAG, "génération ${st.gen} : $kind $detail")
        val gen = st.gen
        control.post { onFailure(gen, kind, detail) }
    }

    private fun deviceCallback(st: GenState) = object : CameraDevice.StateCallback() {
        override fun onOpened(d: CameraDevice) {
            if (current !== st) {
                events(SourceEvent.DeviceProblem(st.gen, "ouverture tardive d'une génération périmée : fermée", false))
                closeLater(st.gen, null, d, emptyList(), "génération périmée")
                return
            }
            st.device = d
            configure(st, d)
        }

        override fun onDisconnected(d: CameraDevice) {
            val cur = current === st
            events(SourceEvent.DeviceProblem(st.gen, "déconnectée", cur))
            // Peut remplacer onOpened : l'appareil est gardé pour être fermé par close().
            if (cur && st.device == null) st.device = d
            if (cur) fail(st, FaultKind.DISCONNECTED, "caméra déconnectée (prise par une autre application ?)")
            else closeLater(st.gen, null, d, emptyList(), "déconnexion d'une génération périmée")
        }

        override fun onError(d: CameraDevice, error: Int) {
            val cur = current === st
            events(SourceEvent.DeviceProblem(st.gen, "erreur $error", cur))
            if (cur && st.device == null) st.device = d
            if (cur) fail(st, FaultKind.DEVICE_ERROR, "erreur caméra $error")
            else closeLater(st.gen, null, d, emptyList(), "erreur d'une génération périmée")
        }
    }

    private fun configure(st: GenState, d: CameraDevice) {
        val outputs = ArrayList<OutputConfiguration>()
        val surfaces = ArrayList<Surface>()
        try {
            for (sp in st.plan.streams) {
                val fmt = if (sp.format == StreamFormat.YUV) ImageFormat.YUV_420_888 else ImageFormat.PRIVATE
                val r = ImageReader.newInstance(sp.size.width, sp.size.height, fmt, MAX_IMAGES)
                val h = imageHandler(sp.source)
                val gen = st.gen
                val s = sp.source
                val f = sp.format
                r.setOnImageAvailableListener({ drain(it, gen, s, f) }, h)
                st.readers[s] = r
                st.handlers[s] = h
                val surface = r.surface
                st.surfaceSource[surface] = s
                surfaces += surface
                if (Build.VERSION.SDK_INT >= 28) {
                    val oc = OutputConfiguration(surface)
                    if (sp.physicalId != null) oc.setPhysicalCameraId(sp.physicalId)
                    if (sp.useCase != null && Build.VERSION.SDK_INT >= 33) oc.setStreamUseCase(sp.useCase)
                    outputs += oc
                }
            }
            val cb = sessionCallback(st)
            if (Build.VERSION.SDK_INT >= 28) {
                val sc = SessionConfiguration(SessionConfiguration.SESSION_REGULAR, outputs, Executor { control.post(it) }, cb)
                if (Build.VERSION.SDK_INT >= 29) st.sessionCheck = checkSession(st.gen, d, sc)
                d.createCaptureSession(sc)
            } else {
                @Suppress("DEPRECATION")
                d.createCaptureSession(surfaces, cb, control)
            }
        } catch (e: CameraAccessException) {
            fail(st, FaultKind.CONFIGURE_FAILED, "création de session impossible : ${e.message}")
        } catch (e: IllegalArgumentException) {
            fail(st, refusalKind(st), "combinaison de flux refusée : ${e.message}${checkNote(st)}")
        } catch (e: IllegalStateException) {
            fail(st, FaultKind.CONFIGURE_FAILED, "caméra fermée pendant la configuration : ${e.message}")
        }
    }

    /**
     * Refus d'une combinaison jamais tenue dans cette acquisition : déterministe
     * ([FaultKind.COMBINATION_REFUSED], abandon net) ; déjà tenue auparavant : transitoire.
     */
    private fun refusalKind(st: GenState): FaultKind =
        if (st.plan.sources in configuredSets) FaultKind.CONFIGURE_FAILED else FaultKind.COMBINATION_REFUSED

    private fun checkNote(st: GenState): String = " (isSessionConfigurationSupported = ${st.sessionCheck ?: "non consulté"})"

    private fun checkSession(gen: Int, d: CameraDevice, sc: SessionConfiguration): Boolean? {
        if (Build.VERSION.SDK_INT < 29) return null
        val ev = try {
            SourceEvent.SessionCheck(gen, d.isSessionConfigurationSupported(sc), null)
        } catch (e: UnsupportedOperationException) {
            SourceEvent.SessionCheck(gen, null, "non pris en charge par l'appareil")
        } catch (e: Exception) {
            SourceEvent.SessionCheck(gen, null, "${e.javaClass.simpleName} ${e.message}")
        }
        Log.i(TAG, "génération $gen : isSessionConfigurationSupported = ${ev.supported ?: ev.detail} (contrôle préalable seulement)")
        events(ev)
        return ev.supported
    }

    private fun sessionCallback(st: GenState) = object : CameraCaptureSession.StateCallback() {
        override fun onConfigured(s: CameraCaptureSession) {
            if (current !== st) {
                try {
                    s.close()
                } catch (e: Exception) {
                    Log.w(TAG, "fermeture d'une session périmée", e)
                }
                return
            }
            st.session = s
            val notes = mutableListOf<String>()
            try {
                val req = buildRequest(st, notes)
                st.request = req
                val cb = captureCallback(st)
                st.callback = cb
                s.setRepeatingRequest(req, cb, control)
            } catch (e: CameraAccessException) {
                return fail(st, FaultKind.CONFIGURE_FAILED, "requête répétée refusée : ${e.message}")
            } catch (e: IllegalArgumentException) {
                return fail(st, FaultKind.CONFIGURE_FAILED, "réglage refusé : ${e.message}")
            } catch (e: IllegalStateException) {
                return fail(st, FaultKind.CONFIGURE_FAILED, "session fermée : ${e.message}")
            }
            events(SourceEvent.RequestApplied(st.gen, notes))
            sink.onSourcesConfigured(st.gen, st.plan.streams.map { sp ->
                SourceDescriptor(sp.source, st.gen, sp.physicalId, sp.size.width, sp.size.height, sp.format, sp.focalMm, sp.sensorOrientation, sp.timestampSource, sp.useCase)
            })
            for (sp in st.plan.streams) cropCountdown[sp.source] = 0
            configuredSets += st.plan.sources
            onConfigured(st.gen)
        }

        override fun onConfigureFailed(s: CameraCaptureSession) {
            if (current === st) fail(st, refusalKind(st), "session refusée par la caméra : ${st.plan.streams.joinToString { "${it.source}:${it.size}:${it.format.label}" }}${checkNote(st)}")
        }
    }

    /** Requête répétée : toutes les surfaces ; réglages manuels (option) sur la caméra logique et, si permis, par capteur. */
    private fun buildRequest(st: GenState, notes: MutableList<String>): CaptureRequest {
        val d = st.device ?: throw IllegalStateException("caméra absente")
        val plan = st.plan
        val tpl = if (plan.template == RequestTemplate.RECORD) CameraDevice.TEMPLATE_RECORD else CameraDevice.TEMPLATE_PREVIEW
        val physIds = plan.streams.mapNotNull { it.physicalId }.toSet()
        val perPhysical = Build.VERSION.SDK_INT >= 28 && plan.manual != null && physIds.isNotEmpty() && plan.physicalRequestKeys.isNotEmpty()
        val b = if (perPhysical) d.createCaptureRequest(tpl, physIds) else d.createCaptureRequest(tpl)
        for (sp in plan.streams) st.readers[sp.source]?.let { b.addTarget(it.surface) }
        val m = plan.manual
        if (m == null) {
            plan.aeRange?.let { b.set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(it.lower, it.upper)) }
            notes += "réglages automatiques, plage AE ${plan.aeRange ?: "du gabarit"}"
            return b.build()
        }
        val frameNs = 1_000_000_000L / plan.fps
        b.set(CaptureRequest.CONTROL_AE_MODE, CameraMetadata.CONTROL_AE_MODE_OFF)
        b.set(CaptureRequest.SENSOR_EXPOSURE_TIME, m.exposureNs)
        b.set(CaptureRequest.SENSOR_SENSITIVITY, m.iso)
        b.set(CaptureRequest.SENSOR_FRAME_DURATION, frameNs)
        notes += "manuel : pose ${m.exposureNs} ns, ISO ${m.iso}, durée d'image $frameNs ns"
        val c = try {
            manager?.getCameraCharacteristics(plan.cameraId)
        } catch (e: Exception) {
            null
        }
        if (c?.get(CameraCharacteristics.NOISE_REDUCTION_AVAILABLE_NOISE_REDUCTION_MODES)?.contains(CameraMetadata.NOISE_REDUCTION_MODE_OFF) == true) {
            b.set(CaptureRequest.NOISE_REDUCTION_MODE, CameraMetadata.NOISE_REDUCTION_MODE_OFF)
            notes += "réduction de bruit OFF"
        }
        if (c?.get(CameraCharacteristics.EDGE_AVAILABLE_EDGE_MODES)?.contains(CameraMetadata.EDGE_MODE_OFF) == true) {
            b.set(CaptureRequest.EDGE_MODE, CameraMetadata.EDGE_MODE_OFF)
            notes += "accentuation OFF"
        }
        // Comme le mode rapide FF1 : stabilisations coupées quand la caméra l'annonce, flash éteint.
        if (c?.get(CameraCharacteristics.LENS_INFO_AVAILABLE_OPTICAL_STABILIZATION)?.contains(CameraMetadata.LENS_OPTICAL_STABILIZATION_MODE_OFF) == true) {
            b.set(CaptureRequest.LENS_OPTICAL_STABILIZATION_MODE, CameraMetadata.LENS_OPTICAL_STABILIZATION_MODE_OFF)
            notes += "stabilisation optique OFF"
        }
        if (c?.get(CameraCharacteristics.CONTROL_AVAILABLE_VIDEO_STABILIZATION_MODES)?.contains(CameraMetadata.CONTROL_VIDEO_STABILIZATION_MODE_OFF) == true) {
            b.set(CaptureRequest.CONTROL_VIDEO_STABILIZATION_MODE, CameraMetadata.CONTROL_VIDEO_STABILIZATION_MODE_OFF)
            notes += "stabilisation vidéo OFF"
        }
        b.set(CaptureRequest.FLASH_MODE, CameraMetadata.FLASH_MODE_OFF)
        if (perPhysical) {
            val keys = plan.physicalRequestKeys.toSet()
            for (id in physIds) {
                if (CaptureRequest.CONTROL_AE_MODE.name in keys) b.setPhysicalCameraKey(CaptureRequest.CONTROL_AE_MODE, CameraMetadata.CONTROL_AE_MODE_OFF, id)
                if (CaptureRequest.SENSOR_EXPOSURE_TIME.name in keys) b.setPhysicalCameraKey(CaptureRequest.SENSOR_EXPOSURE_TIME, m.exposureNs, id)
                if (CaptureRequest.SENSOR_SENSITIVITY.name in keys) b.setPhysicalCameraKey(CaptureRequest.SENSOR_SENSITIVITY, m.iso, id)
                if (CaptureRequest.SENSOR_FRAME_DURATION.name in keys) b.setPhysicalCameraKey(CaptureRequest.SENSOR_FRAME_DURATION, frameNs, id)
            }
            notes += "pose, ISO, durée d'image aussi par capteur physique (clés annoncées : ${keys.size})"
        } else if (physIds.isNotEmpty()) {
            notes += "réglages par capteur physique non annoncés : seuls ceux de la caméra logique (effet par capteur à lire dans les résultats)"
        }
        return b.build()
    }

    // ---------------------------------------------------------------------------- résultats

    private fun captureCallback(st: GenState) = object : CameraCaptureSession.CaptureCallback() {
        override fun onCaptureCompleted(s: CameraCaptureSession, request: CaptureRequest, result: TotalCaptureResult) {
            if (current !== st) return
            captureResults.incrementAndGet()
            onResult(st, result)
        }

        override fun onCaptureFailed(s: CameraCaptureSession, request: CaptureRequest, failure: CaptureFailure) {
            if (current === st) captureFailures.incrementAndGet()
        }

        override fun onCaptureBufferLost(s: CameraCaptureSession, request: CaptureRequest, target: Surface, frameNumber: Long) {
            if (current !== st) return
            val src = st.surfaceSource[target] ?: return
            counters.buffersLost.incrementAndGet(src)
        }
    }

    private fun onResult(st: GenState, result: TotalCaptureResult) {
        val plan = st.plan
        val logicalTs = result.get(CaptureResult.SENSOR_TIMESTAMP)
        if (plan.native || plan.streams.size == 1 && plan.streams[0].physicalId == null) {
            record(plan.streams[0].source, result, result.frameNumber, logicalTs)
            return
        }
        val map: Map<String, CaptureResult> = when {
            Build.VERSION.SDK_INT >= 31 -> result.physicalCameraTotalResults
            Build.VERSION.SDK_INT >= 28 -> @Suppress("DEPRECATION") result.physicalCameraResults
            else -> emptyMap()
        }
        var present = 0
        var expected = 0
        for (sp in plan.streams) {
            expected = expected or (1 shl sp.source)
            val r = sp.physicalId?.let { map[it] }
            if (r == null) {
                counters.physResultMissing.incrementAndGet(sp.source)
                continue
            }
            if (record(sp.source, r, result.frameNumber, logicalTs)) {
                present = present or (1 shl sp.source)
                // Égal pour le capteur actif de la caméra logique ; égal pour les autres : horodatage recopié ?
                if (logicalTs != null && syncTs[sp.source] == logicalTs) counters.tsEqualLogical.incrementAndGet(sp.source)
            } else {
                counters.physResultMissing.incrementAndGet(sp.source) // résultat sans SENSOR_TIMESTAMP
            }
        }
        if (plan.streams.size > 1) sync.add(syncTs, syncExp, present, expected, plan.referenceSource)
    }

    /** Métadonnées physiques d'une source (absentes tolérées : −1). */
    /**
     * Métadonnées physiques d'une source (absentes tolérées : −1). Clé d'association avec l'image :
     * l'horodatage LOGIQUE de la requête [logicalTs] (celui des images), l'horodatage physique
     * étant gardé à côté ; si l'image est déjà arrivée, l'écart physique − image est mesuré.
     */
    private fun record(s: Int, r: CaptureResult, frameNumber: Long, logicalTs: Long?): Boolean {
        val ts = r.get(CaptureResult.SENSOR_TIMESTAMP) ?: return false
        val exp = r.get(CaptureResult.SENSOR_EXPOSURE_TIME) ?: -1L
        val iso = r.get(CaptureResult.SENSOR_SENSITIVITY) ?: -1
        val skew = r.get(CaptureResult.SENSOR_ROLLING_SHUTTER_SKEW) ?: -1L
        val key = logicalTs ?: ts
        rings[s].put(key, ts, exp, iso, skew, frameNumber)
        val imageTs = when {
            imageTimestamps[s].contains(key) -> key
            imageTimestamps[s].contains(ts) -> ts
            else -> null
        }
        if (imageTs != null) {
            counters.metaLate.incrementAndGet(s)
            val gap = ts - imageTs
            counters.imageGapSumNs.addAndGet(s, gap)
            counters.imageGapN.incrementAndGet(s)
            counters.imageGapLastNs.set(s, gap)
        }
        counters.lastExposureNs.set(s, exp)
        counters.lastIso.set(s, iso.toLong())
        counters.lastSkewNs.set(s, skew)
        counters.lastAfState.set(s, (r.get(CaptureResult.CONTROL_AF_STATE) ?: -1).toLong())
        counters.lastFrameDurationNs.set(s, r.get(CaptureResult.SENSOR_FRAME_DURATION) ?: -1L)
        syncTs[s] = ts
        syncExp[s] = exp
        return true
    }

    // ---------------------------------------------------------------------------- images

    /**
     * Fil des images de la source [s] : toutes les images disponibles, dans l'ordre, remises puis
     * fermées aussitôt. Aucune attente, aucune E/S ; seuls verrous : ceux, très brefs, des anneaux
     * MetaRing et TimestampRing partagés avec le fil de contrôle et celui des statistiques.
     */
    private fun drain(r: ImageReader, gen: Int, s: Int, format: StreamFormat) {
        while (true) {
            val img = try {
                r.acquireNextImage()
            } catch (e: IllegalStateException) {
                counters.readerErrors.incrementAndGet(s)
                null
            } ?: return
            try {
                if (gen != watchdog.generation) {
                    staleFrames.incrementAndGet()
                    continue
                }
                if (!gate.pass(s, gen)) {
                    counters.injected.incrementAndGet(s)
                    continue
                }
                counters.received.incrementAndGet(s)
                val now = clock()
                val ts = img.timestamp
                imageTimestamps[s].add(ts)
                if (format == StreamFormat.PRIVATE) {
                    // Opaque : comptée (cadence, chien de garde), jamais lue par le CPU.
                    counters.privateFrames.incrementAndGet(s)
                    watchdog.onFrame(gen, s, now, true)
                    continue
                }
                val m = scratch[s]
                // Jamais d'attente : résultat de CETTE capture s'il est là, sinon celui de la capture
                // précédente du même capteur (compté à part), sinon −1.
                val kind = rings[s].resolve(ts, m)
                val exact = kind == MetaRing.EXACT
                val known = kind != MetaRing.NONE
                if (exact) counters.metaExact.incrementAndGet(s) else counters.metaMissing.incrementAndGet(s)
                if (kind == MetaRing.PREVIOUS) counters.metaPrevious.incrementAndGet(s)
                // Horodatage PHYSIQUE : exact (résultat de cette capture), sinon estimé avec l'écart
                // physique − logique du résultat précédent du même capteur (même génération : anneau
                // vidé à chaque configuration), sinon inconnu (−1).
                val sensorTs = MetaRing.physicalTimestamp(kind, ts, m)
                if (kind == MetaRing.EXACT) counters.physTsExact.incrementAndGet(s)
                if (kind == MetaRing.PREVIOUS) counters.physTsEstimated.incrementAndGet(s)
                if (cropCountdown[s]-- <= 0) {
                    cropCountdown[s] = CROP_EVERY
                    val c = img.cropRect
                    sink.onCrop(s, c.left, c.top, c.right, c.bottom)
                }
                val p = img.planes[0]
                val rc = sink.onFrame(
                    s, p.buffer, img.width, img.height, p.rowStride, p.pixelStride, ts, sensorTs,
                    if (known) m[0] else -1L, if (known) m[1].toInt() else -1, if (known) m[2] else -1L,
                    if (exact) m[3] else -1L, gen,
                )
                val ok = rc == SensorFrameSink.ACCEPTED
                if (ok) counters.delivered.incrementAndGet(s) else counters.refused.incrementAndGet(s)
                watchdog.onFrame(gen, s, now, ok)
            } catch (e: IllegalStateException) {
                counters.readerErrors.incrementAndGet(s) // image fermée par l'arrêt du lecteur
            } finally {
                img.close()
            }
        }
    }

    // ---------------------------------------------------------------------------- fermeture, pause

    override fun close(generation: Int, reason: String) {
        val st = current ?: return
        current = null
        closeLater(st.gen, st.session, st.device, st.plan.sources.mapNotNull { s -> st.readers[s]?.let { Triple(s, it, st.handlers[s]) } }, reason)
    }

    /**
     * Fermeture sur un fil jetable : session, caméra (peut bloquer si le HAL est figé), puis
     * chaque lecteur sur son fil d'images (après l'image éventuellement en cours).
     */
    private fun closeLater(gen: Int, session: CameraCaptureSession?, device: CameraDevice?, readers: List<Triple<Int, ImageReader, Handler?>>, reason: String) {
        val t0 = clock()
        closing.incrementAndGet()
        val t = Thread({
            try {
                session?.close()
            } catch (e: Exception) {
                Log.w(TAG, "fermeture de session ($gen)", e)
            }
            try {
                device?.close()
            } catch (e: Exception) {
                Log.w(TAG, "fermeture de caméra ($gen)", e)
            } finally {
                closing.decrementAndGet()
            }
            for ((_, r, h) in readers) {
                val closeReader = Runnable {
                    r.setOnImageAvailableListener(null, null)
                    r.close()
                }
                if (h == null || !h.post(closeReader)) closeReader.run()
            }
            events(SourceEvent.Closed(gen, clock() - t0, reason))
        }, "vq-mc-close-$gen")
        synchronized(closers) {
            closers.removeAll { !it.isAlive }
            closers += t
        }
        t.start()
    }

    override fun pendingCloses(): Int = closing.get()

    override fun pauseCapture() {
        val s = current?.session ?: return
        try {
            s.stopRepeating()
        } catch (e: Exception) {
            Log.w(TAG, "pause", e)
        }
    }

    override fun resumeCapture() {
        val st = current ?: return
        val s = st.session ?: return
        val req = st.request ?: return
        try {
            s.setRepeatingRequest(req, st.callback, control)
        } catch (e: Exception) {
            fail(st, FaultKind.CONFIGURE_FAILED, "reprise refusée : ${e.message}")
        }
    }

    /** Libère les fils (après [close]) ; attend au plus [timeoutMs] les fermetures en cours. */
    fun release(timeoutMs: Long = 3_000) {
        val deadline = clock() + timeoutMs
        val pending = synchronized(closers) { closers.toList() }
        for (t in pending) {
            val left = deadline - clock()
            if (left > 0) t.join(left)
            if (t.isAlive) Log.w(TAG, "${t.name} encore bloqué après $timeoutMs ms (HAL figé ?)")
        }
        for (i in imageThreads.indices) {
            imageThreads[i]?.quitSafely()
            imageThreads[i] = null
            imageHandlers[i] = null
        }
    }

    companion object {
        private const val TAG = "VQ-MC"
        /** Images en vol par lecteur. */
        const val MAX_IMAGES = 4
        /** La zone utile (Image.getCropRect, qui alloue) est relue une image sur [CROP_EVERY]. */
        const val CROP_EVERY = 64
    }
}
