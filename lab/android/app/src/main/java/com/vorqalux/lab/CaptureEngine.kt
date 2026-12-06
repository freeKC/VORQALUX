package com.vorqalux.lab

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
import java.io.File
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.abs
import kotlin.math.roundToLong

/**
 * Moteur de capture Camera2 du labo : session (aperçu facultatif + ImageReader YUV_420_888),
 * chauffe, verrouillages (AE/AWB/AF ou réglages manuels), enregistrement d'une rafale bornée sans
 * décodage, publication de l'état. Aucun canal de retour : rien n'est jamais émis vers l'écran
 * filmé ; l'état n'est lisible que localement (fichier, logcat) par le banc de mesure.
 *
 * Fils : `vqlab-camera` (rappels Camera2, machine d'état, état publié), `vqlab-reader` (images :
 * copie dans la réserve de tampons, netteté), `vqlab-writer` (écriture séquentielle).
 */
class CaptureEngine(context: Context, private val storage: LabStorage) {
    enum class Phase(val key: String, val label: String) {
        IDLE("idle", "arrêtée"),
        OPENING("opening", "ouverture de la caméra"),
        READY("ready", "prête"),
        CONFIGURING("configuring", "configuration"),
        WARMUP("warmup", "chauffe (AE/AF/AWB)"),
        LOCKING("locking", "verrouillage"),
        RECORDING("recording", "enregistrement"),
        FLUSHING("flushing", "écriture finale"),
        ERROR("error", "erreur"),
    }

    private val ctx = context.applicationContext
    private val manager = ctx.getSystemService(CameraManager::class.java)
    private val camThread = HandlerThread("vqlab-camera").also { it.start() }
    private val cam = Handler(camThread.looper)
    private val readerThread = HandlerThread("vqlab-reader").also { it.start() }
    private val rd = Handler(readerThread.looper)

    // --- État publié (lu par l'interface et status.json) ---
    @Volatile var phase: Phase = Phase.IDLE
        private set
    @Volatile var error: String? = null
        private set
    @Volatile private var lastCommand: JsonObj? = null
    @Volatile private var lastResult: JsonObj? = null
    @Volatile private var lastResultLine: String? = null
    @Volatile var lastMeta: FrameMeta? = null
        private set
    @Volatile var sharpness: Double = Double.NaN
        private set
    @Volatile var meanLuma: Double = Double.NaN
        private set
    @Volatile var readerFps: Double = Double.NaN
        private set
    @Volatile var previewInfo: Triple<Int, Int, Int>? = null // largeur, hauteur, orientation capteur
        private set
    private val publishSeq = AtomicLong()

    // --- Caméra (fil vqlab-camera) ---
    private var caps: Map<String, CameraCaps> = emptyMap()
    private var camera: CameraDevice? = null
    private var cameraId: String? = null
    private var session: CameraCaptureSession? = null
    private var sessionKey: SessionKey? = null
    private var reader: ImageReader? = null
    private var previewSurface: Surface? = null
    @Volatile private var texture: SurfaceTexture? = null
    private var generation = 0
    @Volatile private var curCaps: CameraCaps? = null
    @Volatile private var curMode: ResolvedMode? = null
    private var curCtl: Ctl? = null
    private var curSpec: CaptureSpec? = null
    private var lastFrameNumber = -1L
    private var resumed = false
    private var benchRunning = false

    // --- Rafale ---
    @Volatile private var burst: Burst? = null
    private var pool: SlotPool? = null

    // --- Fil lecteur ---
    private var rowTmp = ByteArray(0)
    private var uRow = ByteArray(0)
    private var vRow = ByteArray(0)
    private var outRow = ByteArray(0)
    private var lastSampleMs = 0L
    private val tsWindow = LongArray(32)
    private var tsCount = 0
    private var tsHead = 0

    private data class SessionKey(val cameraId: String, val width: Int, val height: Int, val preview: Boolean)

    /** Réglages de requête. */
    private data class Ctl(
        val aeManual: Boolean = false,
        val exposureNs: Long? = null,
        val iso: Int? = null,
        val frameDurationNs: Long? = null,
        val aeLock: Boolean = false,
        val awbLock: Boolean = false,
        val afMode: Int? = null,
        val focusDistance: Float? = null,
        val afLockTrigger: Boolean = false,
    )

    private class Burst(
        val spec: CaptureSpec,
        val name: String,
        val dir: File,
        val caps: CameraCaps,
        val mode: ResolvedMode,
        val pool: SlotPool,
        val reqId: String?,
    ) {
        val metas = MetaStore()
        var writer: BurstWriter? = null
        @Volatile var accepting = false
        @Volatile var minTs = Long.MIN_VALUE
        @Volatile var firstTs = Long.MIN_VALUE
        val admitted = AtomicLong()
        val poolDrops = AtomicLong()
        val captureFailures = AtomicLong()
        val buffersLost = AtomicLong()
        val readerErrors = AtomicLong()
        val warnings = mutableListOf<String>()
        var ctl: Ctl? = null
        var applied: JsonObj? = null
        var lockRequestFrame = Long.MAX_VALUE
        var settle = 0
        var lockPending = ""
        var lockNote: String? = null
        /** Réglages (pose, ISO, AE/AWB/AF) confirmés par la caméra avant l'enregistrement. */
        var settingsConfirmed = true
        /** Mode manuel forcé après expiration du verrou : admission à partir de la première image conforme. */
        @Volatile var awaitTolerance = false
        var tCreated = SystemClock.elapsedRealtime()
        var tWarmup = 0L
        var tLock = 0L
        var tRecord = 0L
        var recordStartElapsedNs = 0L
        var recordStartWallMs = 0L
        var thermalStart: JsonObj? = null
        var finishReason: String? = null
        var previewSize: String? = null
    }

    // =========================================================================== API publique

    /** Surface d'aperçu disponible (fil principal). */
    fun setTexture(st: SurfaceTexture?) {
        texture = st
        cam.post {
            // Session au repos sans aperçu alors qu'une surface arrive : on la reconfigure.
            if (st != null && resumed && burst == null && phase in setOf(Phase.IDLE, Phase.READY, Phase.ERROR) &&
                sessionKey?.preview != true && curSpec?.preview != false
            ) {
                startIdle(curSpec)
            }
        }
    }

    fun resume() = cam.post {
        resumed = true
        if (camera == null) startIdle(curSpec)
    }

    /** Arrêt (activité en arrière-plan) : abandonne la rafale en cours, libère la caméra. Bloquant ≤ 3 s. */
    fun pause() {
        val done = CountDownLatch(1)
        cam.post {
            resumed = false
            burst?.let { b ->
                if (phase == Phase.RECORDING) {
                    b.accepting = false
                    finishBurst(b, "application mise en arrière-plan")
                } else {
                    abortBurst(b, "application mise en arrière-plan")
                }
            }
            closeSession()
            closeCamera()
            if (phase != Phase.FLUSHING) setPhase(Phase.IDLE)
            done.countDown()
        }
        done.await(3, TimeUnit.SECONDS)
    }

    fun shutdown() {
        pause()
        camThread.quitSafely()
        readerThread.quitSafely()
    }

    /** Exécute une commande (sur le fil caméra). */
    fun command(c: Command) = cam.post { handle(c) }

    // =========================================================================== commandes

    private fun handle(c: Command) {
        val name = c.javaClass.simpleName.uppercase(Locale.ROOT)
        try {
            dispatch(c, name)
        } catch (e: Exception) {
            Log.e(TAG, "commande $name", e)
            reject(c, name, "exception : ${e.javaClass.simpleName} ${e.message}")
        }
        publish(force = true)
    }

    private fun dispatch(c: Command, name: String) {
        run {
            when (c) {
                is Command.Capture -> startBurst(c)
                is Command.Preview -> {
                    if (busy()) return reject(c, name, "occupé (${phase.key})")
                    curSpec = c.spec
                    accept(c, name, "aperçu ${c.spec.size} à ${c.spec.fps} i/s")
                    startIdle(c.spec)
                }
                is Command.Stop -> {
                    val b = burst ?: return accept(c, name, "aucune rafale en cours")
                    if (phase == Phase.RECORDING) {
                        b.accepting = false
                        finishBurst(b, "arrêt demandé")
                    } else if (phase != Phase.FLUSHING) {
                        abortBurst(b, "arrêt demandé avant l'enregistrement")
                    }
                    accept(c, name, "arrêt de ${b.name}")
                }
                is Command.Delete -> {
                    val b = burst
                    if (b != null && (c.name == "all" || c.name == b.name)) return reject(c, name, "jeu en cours d'enregistrement")
                    val (n, bytes) = storage.delete(c.name)
                    accept(c, name, "supprimés : $n jeu(x), ${DiskBudget.mib(bytes)} Mio libérés")
                }
                is Command.Probe -> {
                    val all = CameraCaps.probeAll(manager)
                    caps = all.associateBy { it.id }
                    val o = JsonObj().put("device", deviceName()).put("sdk", Build.VERSION.SDK_INT)
                        .put("cameras", all.map { it.toJson() })
                    storage.publish("probe.json", o.toString())
                    for (k in all) {
                        Log.i(TAG, "PROBE camera=${k.id} facing=${k.facing} orientation=${k.sensorOrientation} " +
                            "manual_sensor=${k.manualSensor} yuv_max=${k.yuvSizes.firstOrNull()?.let { "${it.width}x${it.height}" }} " +
                            "ae_ranges=${k.aeRanges.joinToString(" ")}")
                    }
                    accept(c, name, "probe.json : ${all.size} caméra(s)")
                }
                is Command.Status -> accept(c, name, "état publié")
                is Command.ListSets -> {
                    val l = storage.list()
                    storage.publish("sets.json", Json.value(l))
                    for (s in l) Log.i(TAG, "SET $s")
                    accept(c, name, "${l.size} jeu(x) (sets.json)")
                }
                is Command.Config -> {
                    c.capMib?.let { storage.capBytes = it shl 20 }
                    accept(c, name, "plafond disque ${DiskBudget.mib(storage.capBytes)} Mio")
                }
                is Command.DiskBench -> {
                    if (busy() || benchRunning) return reject(c, name, "occupé (${phase.key})")
                    val root = storage.root(c.storage) ?: return reject(c, name, "stockage ${c.storage.label} indisponible")
                    val bytes = c.mib.toLong() shl 20
                    DiskBudget.check(bytes, storage.usedBytes(), storage.capBytes, storage.usableBytes(c.storage))?.let {
                        return reject(c, name, it)
                    }
                    benchRunning = true
                    accept(c, name, "écriture séquentielle de ${c.mib} Mio (${c.storage.label})")
                    Thread({
                        val r = DiskBenchmark.run(File(root, ".diskbench.tmp"), bytes)
                        r.json.put("req_id", c.reqId).put("storage", c.storage.label).put("thermal", Thermal.snapshot(ctx))
                        cam.post {
                            benchRunning = false
                            lastResult = JsonObj().put("disk_bench", r.json)
                            lastResultLine = "écriture disque ${c.storage.label} : ${r.mibPerS?.let { Json.number(Math.round(it * 10) / 10.0) }} Mio/s"
                            storage.publish("diskbench.json", r.json.toString() + "\n")
                            Log.i(TAG, "DISKBENCH ${r.json}")
                            publish(force = true)
                        }
                    }, "vqlab-diskbench").start()
                }
                is Command.Invalid -> reject(c, "INVALID", c.error)
            }
        }
    }

    private fun busy(): Boolean = burst != null || phase in setOf(Phase.CONFIGURING, Phase.WARMUP, Phase.LOCKING, Phase.RECORDING, Phase.FLUSHING)

    private fun accept(c: Command, name: String, msg: String) {
        lastCommand = JsonObj().put("req_id", c.reqId).put("cmd", name).put("accepted", true).put("message", msg)
            .put("elapsed_ms", SystemClock.elapsedRealtime())
        Log.i(TAG, "CMD req=${c.reqId} cmd=$name accepted=true msg=$msg")
    }

    private fun reject(c: Command, name: String, msg: String) {
        lastCommand = JsonObj().put("req_id", c.reqId).put("cmd", name).put("accepted", false).put("message", msg)
            .put("elapsed_ms", SystemClock.elapsedRealtime())
        Log.w(TAG, "CMD req=${c.reqId} cmd=$name accepted=false msg=$msg")
    }

    // =========================================================================== aperçu au repos

    private fun ensureCaps() {
        if (caps.isEmpty()) caps = CameraCaps.probeAll(manager).associateBy { it.id }
    }

    private fun pickCaps(id: String?): CameraCaps? {
        ensureCaps()
        if (id != null) return caps[id]
        return caps.values.sortedBy { it.id.toIntOrNull() ?: Int.MAX_VALUE }.firstOrNull { it.isBack && it.yuvSizes.isNotEmpty() }
            ?: caps.values.firstOrNull { it.yuvSizes.isNotEmpty() }
    }

    private fun startIdle(spec: CaptureSpec?) {
        if (!resumed) return
        // Aperçu voulu mais surface pas encore prête : setTexture() relancera.
        if (texture == null && spec?.preview != false) return
        val k = pickCaps(spec?.cameraId) ?: return fail("aucune caméra utilisable")
        val (mode, why) = ModeResolver.resolve(spec?.size ?: SizeRequest.Exact(1920, 1080), spec?.fps ?: 30, k.yuvSizes, k.aeRanges, false)
        val m = mode ?: ModeResolver.resolve(SizeRequest.Max, 30, k.yuvSizes, k.aeRanges, true).first
            ?: return fail("aucun mode d'aperçu : $why")
        ensureSession(k, m, spec?.preview ?: true, onReady = {
            curCtl = idleCtl(k)
            submit(k, m, spec, curCtl!!)
            setPhase(Phase.READY)
        })
    }

    private fun idleCtl(k: CameraCaps): Ctl = Ctl(
        afMode = when {
            CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO in k.afModes -> CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO
            CameraMetadata.CONTROL_AF_MODE_AUTO in k.afModes -> CameraMetadata.CONTROL_AF_MODE_AUTO
            else -> null
        },
    )

    // =========================================================================== rafale

    private fun startBurst(c: Command.Capture) {
        val spec = c.spec
        if (!resumed) return reject(c, "CAPTURE", "activité non visible (am start la ramène au premier plan)")
        if (busy()) return reject(c, "CAPTURE", "occupé (${phase.key})")
        val k = pickCaps(spec.cameraId) ?: return reject(c, "CAPTURE", "caméra ${spec.cameraId ?: "par défaut"} introuvable")
        val (mode, why) = ModeResolver.resolve(spec.size, spec.fps, k.yuvSizes, k.aeRanges, spec.force)
        if (mode == null) return reject(c, "CAPTURE", why ?: "mode refusé")
        val warnings = mutableListOf<String>()
        mode.warning?.let { warnings += it }
        // Traitements : seuls les modes annoncés sont appliqués.
        for ((label, want, avail, namer) in listOf(
            Quad("nr", CommandParser.NR_MODES[spec.noiseReduction]!!, k.nrModes, CameraCaps::nrName),
            Quad("edge", CommandParser.EDGE_MODES[spec.edge]!!, k.edgeModes, CameraCaps::edgeName),
            Quad("dc", CommandParser.DISTORTION[spec.distortion]!!, k.distortionModes, CameraCaps::distortionName),
        )) {
            if (avail.isEmpty()) {
                warnings += "$label : aucun mode annoncé, valeur par défaut du HAL"
            } else if (want !in avail) {
                val msg = "$label=${namer(want)} non annoncé (annoncés : ${avail.joinToString { namer(it) }})"
                if (!spec.force) return reject(c, "CAPTURE", msg)
                warnings += "$msg : non appliqué"
            }
        }
        if (spec.ois && 1 !in k.oisModes) return reject(c, "CAPTURE", "ois=on non annoncé")
        if (spec.videoStab && 1 !in k.vstabModes) return reject(c, "CAPTURE", "vstab=on non annoncé")
        if (spec.exposureNs != null || spec.iso != null) {
            if (!k.manualSensor || CameraMetadata.CONTROL_AE_MODE_OFF !in k.aeModes) {
                return reject(c, "CAPTURE", "pose/ISO manuels : MANUAL_SENSOR ou AE_MODE_OFF non annoncés")
            }
            val er = k.exposureRange
            if (spec.exposureNs != null && er != null && spec.exposureNs !in er.first..er.second) {
                return reject(c, "CAPTURE", "exposure_ns hors de la plage annoncée [${er.first}, ${er.second}]")
            }
            val fd = spec.frameDurationFor(mode)
            if (spec.exposureNs != null && spec.exposureNs > fd && !spec.force) {
                return reject(c, "CAPTURE", "exposure_ns ${spec.exposureNs} > durée d'image $fd ns")
            }
            if (spec.frameDurationNs != null && spec.frameDurationNs < mode.minFrameDurationNs && !spec.force) {
                return reject(
                    c, "CAPTURE",
                    "frame_duration_ns ${spec.frameDurationNs} < durée minimale ${mode.minFrameDurationNs} ns pour ${mode.width}×${mode.height}",
                )
            }
            val ir = k.isoRange
            if (spec.iso != null && ir != null && spec.iso !in ir.first..ir.second) {
                return reject(c, "CAPTURE", "iso hors de la plage annoncée [${ir.first}, ${ir.second}]")
            }
        }
        if (spec.focus is FocusRequest.Manual) {
            val mf = k.minFocusDistance
            if (mf == null || mf <= 0f) warnings += "focus manuel : focale fixe (distance minimale ${mf ?: "inconnue"}), réglage ignoré"
            else if (spec.focus.diopters > mf) return reject(c, "CAPTURE", "focus : au plus $mf dioptries")
        }
        // Nom, emplacement, budget disque.
        val name = spec.setName ?: ("cap-" + SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(Date()))
        if (storage.exists(name)) {
            if (!spec.overwrite) return reject(c, "CAPTURE", "le jeu « $name » existe déjà (overwrite=true pour le remplacer)")
            storage.delete(name)
        }
        val dir = storage.setDir(spec.storage, name) ?: return reject(c, "CAPTURE", "stockage ${spec.storage.label} indisponible")
        val frameBytes = CaptureFormat.frameBytes(mode.width, mode.height, spec.chroma)
        val planned = frameBytes * spec.plannedFrames()
        DiskBudget.check(planned, storage.usedBytes(), storage.capBytes, storage.usableBytes(spec.storage))?.let {
            return reject(c, "CAPTURE", it)
        }
        val p = try {
            allocatePool(mode, spec)
        } catch (e: OutOfMemoryError) {
            return reject(c, "CAPTURE", "mémoire insuffisante pour la réserve de tampons (pool_mib plus petit ?)")
        } ?: return reject(c, "CAPTURE", "mémoire insuffisante pour la réserve de tampons")
        p.reset()
        val b = Burst(spec, name, dir, k, mode, p, c.reqId)
        b.warnings += warnings
        burst = b
        curSpec = spec
        accept(c, "CAPTURE", "rafale « $name » ${mode.width}×${mode.height} à ${mode.fps} i/s, " +
            (spec.frames?.let { "$it images" } ?: "${spec.seconds} s") + ", réserve ${p.slotCount} tampons")
        setPhase(Phase.CONFIGURING)
        configureBurst(b, SystemClock.elapsedRealtime() + TEXTURE_WAIT_MS)
    }

    /** Attend (au plus [TEXTURE_WAIT_MS]) la surface d'aperçu si elle est demandée, puis configure. */
    private fun configureBurst(b: Burst, deadline: Long) {
        if (burst !== b || phase != Phase.CONFIGURING) return
        if (b.spec.preview && texture == null && SystemClock.elapsedRealtime() < deadline) {
            cam.postDelayed({ configureBurst(b, deadline) }, 50)
            return
        }
        if (b.spec.preview && texture == null) b.warnings += "surface d'aperçu indisponible : rafale sans aperçu"
        ensureSession(b.caps, b.mode, b.spec.preview, onReady = { beginWarmup(b) }, onFail = { abortBurst(b, it) })
    }

    /** Réserve de tampons : réutilisée si compatible, sinon réallouée. */
    private fun allocatePool(mode: ResolvedMode, spec: CaptureSpec): SlotPool? {
        val luma = CaptureFormat.lumaBytes(mode.width, mode.height).toInt()
        val chroma = if (spec.chroma) CaptureFormat.chromaBytes(mode.width, mode.height).toInt() else 0
        val slotBytes = luma.toLong() + chroma
        val rt = Runtime.getRuntime()
        val old = pool
        val oldBytes = old?.totalBytes ?: 0L
        val free = rt.maxMemory() - (rt.totalMemory() - rt.freeMemory()) + oldBytes
        val budget = spec.poolMib?.let { it.toLong() shl 20 } ?: minOf((free * 0.6).toLong(), MAX_POOL_BYTES)
        var count = (budget / slotBytes).toInt().coerceIn(MIN_SLOTS, MAX_SLOTS)
        // Rafale entièrement contenue en mémoire si elle tient : aucune perte possible par l'écriture.
        count = minOf(count, spec.plannedFrames().coerceAtLeast(MIN_SLOTS))
        if (old != null && old.fits(luma, chroma, count)) return old
        pool = null
        while (count >= MIN_SLOTS) {
            try {
                return SlotPool(count, luma, chroma).also { pool = it }
            } catch (e: OutOfMemoryError) {
                count /= 2
            }
        }
        return null
    }

    private fun beginWarmup(b: Burst) {
        if (burst !== b) return
        b.previewSize = previewInfo?.let { "${it.first}x${it.second}" }
        b.tWarmup = SystemClock.elapsedRealtime()
        val ctl = Ctl(
            afMode = when (val f = b.spec.focus) {
                is FocusRequest.Manual -> if (CameraMetadata.CONTROL_AF_MODE_OFF in b.caps.afModes && (b.caps.minFocusDistance ?: 0f) > 0f) {
                    CameraMetadata.CONTROL_AF_MODE_OFF
                } else {
                    null
                }
                else -> idleCtl(b.caps).afMode
            },
            focusDistance = (b.spec.focus as? FocusRequest.Manual)?.diopters?.takeIf { (b.caps.minFocusDistance ?: 0f) > 0f },
        )
        curCtl = ctl
        if (!submit(b.caps, b.mode, b.spec, ctl)) return abortBurst(b, error ?: "requête refusée")
        setPhase(Phase.WARMUP)
        cam.postDelayed({ lockStep(b) }, b.spec.warmupMs)
    }

    private fun lockStep(b: Burst) {
        if (burst !== b || phase != Phase.WARMUP) return
        val k = b.caps
        val spec = b.spec
        val ref = lastMeta
        var ctl = curCtl ?: Ctl()
        val applied = JsonObj()
        if (spec.exposureNs != null || spec.iso != null) {
            val er = k.exposureRange
            val ir = k.isoRange
            val refProduct = if (ref?.exposureNs != null && ref.iso != null) ref.exposureNs.toDouble() * ref.iso else null
            val exp = spec.exposureNs ?: run {
                val iso = spec.iso!!
                if (refProduct == null) return abortBurst(b, "pas de mesure AE de référence pour déduire la pose")
                var e = (refProduct / iso).roundToLong()
                if (er != null) e = e.coerceIn(er.first, er.second)
                e.coerceAtMost(spec.frameDurationFor(b.mode))
            }
            val iso = spec.iso ?: run {
                if (refProduct == null) return abortBurst(b, "pas de mesure AE de référence pour déduire l'ISO")
                var i = (refProduct / exp).roundToLong().toInt()
                if (ir != null) i = i.coerceIn(ir.first, ir.second)
                i
            }
            ctl = ctl.copy(aeManual = true, exposureNs = exp, iso = iso, frameDurationNs = maxOf(spec.frameDurationFor(b.mode), b.mode.minFrameDurationNs))
            applied.put("ae", "manual").put("exposure_ns", exp).put("iso", iso).put("frame_duration_ns", ctl.frameDurationNs)
                .put("ae_reference", ref?.let { JsonObj().put("exposure_ns", it.exposureNs).put("iso", it.iso) })
        } else {
            if (!k.aeLockAvailable) b.warnings += "AE_LOCK non annoncé : exposition automatique libre pendant la rafale"
            ctl = ctl.copy(aeLock = k.aeLockAvailable)
            applied.put("ae", if (k.aeLockAvailable) "auto-locked" else "auto").put("ae_range", b.mode.aeRange?.toString())
        }
        ctl = ctl.copy(awbLock = k.awbLockAvailable)
        if (!k.awbLockAvailable) b.warnings += "AWB_LOCK non annoncé"
        val afTrigger = spec.focus is FocusRequest.AutoLock && ctl.afMode != null
        ctl = ctl.copy(afLockTrigger = afTrigger)
        applied.put("awb_lock", ctl.awbLock)
            .put("af_mode", ctl.afMode?.let { CameraCaps.afModeName(it) })
            .put("af_trigger_lock", afTrigger)
            .put("focus_distance_requested", ctl.focusDistance?.toDouble())
        b.applied = applied
        b.ctl = ctl
        curCtl = ctl
        b.lockRequestFrame = lastFrameNumber
        b.settle = 0
        b.tLock = SystemClock.elapsedRealtime()
        if (!submit(k, b.mode, spec, ctl)) return abortBurst(b, error ?: "requête refusée")
        if (afTrigger) trigger(k, b.mode, spec, ctl, CameraMetadata.CONTROL_AF_TRIGGER_START)
        setPhase(Phase.LOCKING)
        cam.postDelayed({
            if (burst === b && phase == Phase.LOCKING) {
                b.lockNote = "verrouillage incomplet après ${LOCK_TIMEOUT_MS} ms : ${b.lockPending}"
                b.warnings += b.lockNote!!
                b.settingsConfirmed = false
                when (val t = LockPolicy.onTimeout(b.ctl?.aeManual == true, b.spec.force, b.lockPending)) {
                    is LockPolicy.Timeout.Refuse -> abortBurst(b, t.why)
                    is LockPolicy.Timeout.Record -> {
                        if (t.waitForTolerance) {
                            b.awaitTolerance = true
                            b.warnings += "force=true : admission à partir de la première image dont pose et ISO sont conformes"
                        }
                        beginRecording(b, lastMeta?.timestampNs)
                    }
                }
            }
        }, LOCK_TIMEOUT_MS)
    }

    /** Contrôle des verrous sur chaque résultat (fil caméra). */
    private fun checkLock(b: Burst, m: FrameMeta) {
        val ctl = b.ctl ?: return
        if (m.frameNumber <= b.lockRequestFrame) return
        b.settle++
        val pending = mutableListOf<String>()
        if (ctl.aeManual) {
            val e = m.exposureNs
            val i = m.iso
            if (!LockPolicy.exposureOk(e, ctl.exposureNs!!)) pending += "pose $e≠${ctl.exposureNs}"
            if (!LockPolicy.isoOk(i, ctl.iso!!)) pending += "ISO $i≠${ctl.iso}"
        } else if (ctl.aeLock && m.aeState != CameraMetadata.CONTROL_AE_STATE_LOCKED) {
            pending += "AE ${m.aeState}"
        }
        if (ctl.awbLock && m.awbState != CameraMetadata.CONTROL_AWB_STATE_LOCKED) pending += "AWB ${m.awbState}"
        if (ctl.afLockTrigger && m.afState != CameraMetadata.CONTROL_AF_STATE_FOCUSED_LOCKED &&
            m.afState != CameraMetadata.CONTROL_AF_STATE_NOT_FOCUSED_LOCKED
        ) {
            pending += "AF ${m.afState}"
        }
        if (b.settle < SETTLE_RESULTS) pending += "stabilisation ${b.settle}/$SETTLE_RESULTS"
        b.lockPending = pending.joinToString(", ")
        if (pending.isEmpty()) {
            if (ctl.afLockTrigger && m.afState == CameraMetadata.CONTROL_AF_STATE_NOT_FOCUSED_LOCKED) {
                b.warnings += "AF verrouillé sans netteté confirmée (NOT_FOCUSED_LOCKED)"
            }
            beginRecording(b, m.timestampNs)
        }
    }

    private fun beginRecording(b: Burst, minTs: Long?) {
        if (burst !== b || phase != Phase.LOCKING) return
        val w = BurstWriter(b.dir, b.pool, b.spec.chroma, b.spec.frameDurationFor(b.mode), b.metas)
        try {
            w.start()
        } catch (e: IOException) {
            return abortBurst(b, "ouverture des fichiers : ${e.message}")
        }
        b.writer = w
        // Mode manuel forcé sans confirmation : rien n'est admis avant la première image conforme
        // (minTs fixé par onCaptureCompleted).
        b.minTs = if (b.awaitTolerance) Long.MAX_VALUE else (minTs ?: Long.MIN_VALUE)
        if (minTs != null) b.metas.pruneBefore(minTs)
        b.thermalStart = Thermal.snapshot(ctx)
        b.tRecord = SystemClock.elapsedRealtime()
        b.recordStartElapsedNs = SystemClock.elapsedRealtimeNanos()
        b.recordStartWallMs = System.currentTimeMillis()
        setPhase(Phase.RECORDING)
        b.accepting = true
        val expectedS = b.spec.seconds ?: (b.spec.frames!!.toDouble() * b.spec.frameDurationFor(b.mode) / 1e9)
        val guardMs = (expectedS * 1500).toLong() + RECORD_GUARD_EXTRA_MS
        cam.postDelayed({
            if (burst === b && phase == Phase.RECORDING) {
                b.accepting = false
                finishBurst(b, "délai de garde dépassé (${guardMs} ms) : cadence insuffisante ?")
            }
        }, guardMs)
        Log.i(TAG, "RECORDING set=${b.name} ${b.mode.width}x${b.mode.height}@${b.mode.fps} lock_ms=${b.tRecord - b.tLock} " +
            "warnings=${b.warnings.size}")
    }

    /** Fin d'admission : vidage du fil d'écriture puis bilan (fil caméra). */
    private fun finishBurst(b: Burst, reason: String) {
        if (burst !== b || phase != Phase.RECORDING) return
        b.finishReason = reason
        setPhase(Phase.FLUSHING)
        val w = b.writer ?: return completeBurst(b, null)
        w.finishInput()
        Thread({
            val r = w.await(WRITER_JOIN_MS)
            cam.post { completeBurst(b, r) }
        }, "vqlab-flush").start()
    }

    private fun abortBurst(b: Burst, reason: String) {
        if (burst !== b) return
        Log.w(TAG, "ERROR set=${b.name} burst aborted: $reason")
        val w = b.writer
        if (w != null) {
            b.accepting = false
            b.finishReason = reason
            if (phase == Phase.RECORDING) setPhase(Phase.FLUSHING)
            w.finishInput()
            Thread({
                val r = w.await(WRITER_JOIN_MS)
                cam.post { completeBurst(b, r) }
            }, "vqlab-flush").start()
            return
        }
        burst = null
        lastResult = JsonObj().put("set", b.name).put("req_id", b.reqId).put("ok", false).put("error", reason)
        lastResultLine = "échec ${b.name} : $reason"
        error = reason
        returnToIdle()
    }

    private fun completeBurst(b: Burst, r: WriterResult?) {
        if (burst !== b) return
        burst = null
        val thermalEnd = Thermal.snapshot(ctx)
        var err: String? = r?.error ?: if (r == null) "le fil d'écriture n'a pas terminé en ${WRITER_JOIN_MS} ms" else null
        val frames = r?.framesWritten ?: 0
        if (err == null && frames == 0L) err = "aucune image enregistrée"
        try {
            if (r != null) {
                // meta.json n'est écrit que pour un jeu complet : sa présence vaut « complet »
                // (pull-capture.sh --list, vqlab). Sinon meta.partial.json, marqué incomplete.
                val metaName = if (err == null) CaptureFormat.META else CaptureFormat.META_PARTIAL
                storage.writeAtomic(File(b.dir, metaName), metaJson(b, frames, incomplete = err != null) + "\n")
                storage.writeAtomic(File(b.dir, CaptureFormat.STATS), statsJson(b, r, thermalEnd, err).toString() + "\n")
            }
        } catch (e: IOException) {
            err = "écriture de meta.json/stats.json : ${e.message}"
        }
        val (recFps, sensorFps) = Summary.rates(frames, r?.droppedTotal ?: 0, r?.firstTs, r?.lastTs)
        val mibCalls = r?.let { if (it.writeCallNs > 0) it.bytesWritten / 1048576.0 / (it.writeCallNs / 1e9) else null }
        val mibWall = r?.let { if (it.wallNs > 0) it.bytesWritten / 1048576.0 / (it.wallNs / 1e9) else null }
        lastResult = JsonObj().put("set", b.name).put("req_id", b.reqId).put("ok", err == null).put("error", err)
            .put("storage", b.spec.storage.label).put("path", b.dir.absolutePath)
            .put("width", b.mode.width).put("height", b.mode.height).put("fps_target", b.mode.fps).put("chroma", b.spec.chroma)
            .put("frames_written", frames).put("dropped_total", r?.droppedTotal).put("pool_drops", b.poolDrops.get())
            .put("capture_failures", b.captureFailures.get()).put("buffers_lost", b.buffersLost.get())
            .put("recorded_fps", recFps).put("sensor_fps", sensorFps)
            .put("bytes", r?.bytesWritten).put("write_mib_s_calls", mibCalls).put("write_mib_s_wall", mibWall)
            .put("finish_reason", b.finishReason).put("warnings", b.warnings.toList())
            .put("settings_confirmed", b.settingsConfirmed)
        lastResultLine = "${b.name} : $frames images, perdues ${r?.droppedTotal ?: "?"}, " +
            "${recFps?.let { Json.number(Math.round(it * 100) / 100.0) } ?: "?"} i/s" + (err?.let { " — ERREUR $it" } ?: "")
        Log.i(TAG, "DONE set=${b.name} ok=${err == null} frames=$frames dropped=${r?.droppedTotal} pool_drops=${b.poolDrops.get()} " +
            "capture_failures=${b.captureFailures.get()} buffers_lost=${b.buffersLost.get()} recorded_fps=${recFps?.let { Json.number(it) }} " +
            "sensor_fps=${sensorFps?.let { Json.number(it) }} bytes=${r?.bytesWritten} write_mib_s=${mibCalls?.let { Json.number(it) }} " +
            "wall_mib_s=${mibWall?.let { Json.number(it) }} reason=\"${b.finishReason}\" error=${err?.let { "\"$it\"" }}")
        error = err
        returnToIdle()
    }

    private fun returnToIdle() {
        val k = curCaps
        val m = curMode
        if (session != null && k != null && m != null && resumed) {
            val ctl = idleCtl(k)
            curCtl = ctl
            submit(k, m, curSpec, ctl)
            // Libère le verrou AF (déclenchement CANCEL).
            if (ctl.afMode != null) trigger(k, m, curSpec, ctl, CameraMetadata.CONTROL_AF_TRIGGER_CANCEL)
            setPhase(Phase.READY)
        } else {
            setPhase(if (camera == null) Phase.IDLE else Phase.READY)
        }
        publish(force = true)
    }

    // =========================================================================== fichiers

    private fun deviceName(): String = "${Build.MANUFACTURER} ${Build.MODEL}"

    private fun metaJson(b: Burst, frames: Long, incomplete: Boolean = false): String {
        val focus = when (val f = b.spec.focus) {
            is FocusRequest.AutoLock -> if (b.ctl?.afLockTrigger == true) "auto-locked" else "fixed"
            is FocusRequest.Continuous -> "continuous"
            is FocusRequest.Manual -> if (b.ctl?.focusDistance != null) f.toString() else "fixed"
        }
        val autoNote = buildString {
            append(b.spec.notes)
            if (b.spec.exposureNs == null && b.ctl?.aeManual == true) {
                if (isNotEmpty()) append(" | ")
                append("pose déduite de l'AE : ${b.ctl?.exposureNs} ns")
            }
            if (b.spec.iso == null && b.ctl?.aeManual == true) {
                if (isNotEmpty()) append(" | ")
                append("ISO déduit de l'AE : ${b.ctl?.iso}")
            }
            if (!b.settingsConfirmed) {
                if (isNotEmpty()) append(" | ")
                append("settings_confirmed:false (${b.lockNote})")
            }
        }
        return CaptureFormat.metaJson(
            device = "${deviceName()} (Android ${Build.VERSION.RELEASE}, API ${Build.VERSION.SDK_INT})",
            cameraId = b.caps.id,
            width = b.mode.width,
            height = b.mode.height,
            chroma = b.spec.chroma,
            fpsTarget = b.spec.frameDurationNs?.let { 1e9 / it } ?: b.mode.fps,
            exposureNsRequested = b.spec.exposureNs,
            isoRequested = b.spec.iso,
            focusMode = focus,
            notes = autoNote,
            frameCount = frames,
            settingsConfirmed = b.settingsConfirmed,
            incomplete = incomplete,
        )
    }

    private fun metaToJson(m: FrameMeta?): JsonObj? = m?.let {
        JsonObj().put("sensor_timestamp_ns", it.timestampNs).put("frame_number", it.frameNumber)
            .put("exposure_ns", it.exposureNs).put("iso", it.iso).put("frame_duration_ns", it.frameDurationNs)
            .put("rolling_shutter_skew_ns", it.rollingShutterSkewNs).put("focus_distance", it.focusDistance)
            .put("ae_mode", it.aeMode).put("ae_state", it.aeState).put("ae_lock", it.aeLock)
            .put("af_mode", it.afMode?.let { a -> CameraCaps.afModeName(a) }).put("af_state", it.afState)
            .put("awb_state", it.awbState).put("awb_lock", it.awbLock)
            .put("noise_reduction", it.noiseReductionMode?.let { a -> CameraCaps.nrName(a) })
            .put("edge", it.edgeMode?.let { a -> CameraCaps.edgeName(a) })
            .put("ois", it.oisMode).put("video_stabilization", it.videoStabMode)
            .put("distortion_correction", it.distortionMode?.let { a -> CameraCaps.distortionName(a) })
    }

    private fun statsJson(b: Burst, r: WriterResult, thermalEnd: JsonObj, err: String?): JsonObj {
        val (recFps, sensorFps) = Summary.rates(r.framesWritten, r.droppedTotal, r.firstTs, r.lastTs)
        val spanS = if (r.firstTs != null && r.lastTs != null) (r.lastTs - r.firstTs) / 1e9 else null
        return JsonObj()
            .put("format", "vqlab-capture-stats-1")
            .put("set", b.name)
            .put("req_id", b.reqId)
            .put("ok", err == null)
            .put("error", err)
            .put("finish_reason", b.finishReason)
            .put("warnings", b.warnings.toList())
            .put("settings_confirmed", b.settingsConfirmed)
            .put("app", JsonObj().put("package", ctx.packageName).put("version", BuildConfig.VERSION_NAME))
            .put("device", JsonObj().put("manufacturer", Build.MANUFACTURER).put("model", Build.MODEL)
                .put("release", Build.VERSION.RELEASE).put("sdk", Build.VERSION.SDK_INT))
            .put("storage", JsonObj().put("kind", b.spec.storage.label).put("path", b.dir.absolutePath))
            .put("spec", b.spec.toJson())
            .put("resolved", JsonObj().put("camera_id", b.caps.id).put("width", b.mode.width).put("height", b.mode.height)
                .put("fps", b.mode.fps).put("ae_range", b.mode.aeRange?.toString())
                .put("min_frame_duration_ns", b.mode.minFrameDurationNs).put("warning", b.mode.warning)
                .put("template", b.spec.template).put("preview_size", b.previewSize)
                .put("reader_max_images", READER_MAX_IMAGES)
                .put("timestamp_source", when (b.caps.timestampSource) {
                    CameraMetadata.SENSOR_INFO_TIMESTAMP_SOURCE_REALTIME -> "REALTIME"
                    CameraMetadata.SENSOR_INFO_TIMESTAMP_SOURCE_UNKNOWN -> "UNKNOWN"
                    else -> null
                }))
            .put("applied", b.applied)
            .put("effective_first", metaToJson(r.firstMeta))
            .put("effective_last", metaToJson(r.lastMeta))
            .put("lock", JsonObj().put("warmup_ms", b.tLock - b.tWarmup).put("lock_ms", b.tRecord - b.tLock)
                .put("configure_ms", b.tWarmup - b.tCreated).put("note", b.lockNote))
            .put("frames", JsonObj().put("written", r.framesWritten).put("admitted", b.admitted.get())
                .put("dropped_total", r.droppedTotal).put("gaps_with_drops", r.gapsWithDrops).put("max_dropped_run", r.maxDroppedRun)
                .put("pool_drops", b.poolDrops.get()).put("capture_failures", b.captureFailures.get())
                .put("buffers_lost", b.buffersLost.get()).put("reader_errors", b.readerErrors.get())
                .put("meta_missing", r.metaMissing))
            .put("timing", JsonObj().put("first_ts", r.firstTs).put("last_ts", r.lastTs).put("span_s", spanS)
                .put("recorded_fps", recFps).put("sensor_fps", sensorFps)
                .put("interval_ns", Summary.ofLongs(r.intervals)))
            .put("exposure_ns", Summary.ofLongs(r.exposures))
            .put("iso", Summary.ofLongs(r.isos.map { it.toLong() }.toLongArray()))
            .put("frame_duration_ns", Summary.ofLongs(r.frameDurations))
            .put("rolling_shutter_skew_ns", Summary.ofLongs(r.skews))
            .put("focus_distance", Summary.ofDoubles(r.focus))
            .put("write", JsonObj().put("bytes", r.bytesWritten).put("write_call_s", r.writeCallNs / 1e9)
                .put("write_mib_s_calls", if (r.writeCallNs > 0) r.bytesWritten / 1048576.0 / (r.writeCallNs / 1e9) else null)
                .put("wall_s", r.wallNs / 1e9)
                .put("write_mib_s_wall", if (r.wallNs > 0) r.bytesWritten / 1048576.0 / (r.wallNs / 1e9) else null)
                .put("fsync_ms", r.fsyncNs / 1e6).put("pool_slots", b.pool.slotCount).put("pool_slot_bytes", b.pool.slotBytes)
                .put("pool_max_queued", r.maxQueued))
            .put("thermal_start", b.thermalStart)
            .put("thermal_end", thermalEnd)
            .put("clock", JsonObj().put("recording_start_elapsed_realtime_ns", b.recordStartElapsedNs)
                .put("recording_start_wall_ms", b.recordStartWallMs))
    }

    // =========================================================================== caméra

    private fun ensureSession(k: CameraCaps, m: ResolvedMode, wantPreview: Boolean, onReady: () -> Unit, onFail: (String) -> Unit = { fail(it) }) {
        val key = SessionKey(k.id, m.width, m.height, wantPreview && texture != null && k.previewSizeFor(m.width, m.height) != null)
        if (session != null && key == sessionKey && camera != null) {
            curCaps = k
            curMode = m
            onReady()
            return
        }
        closeSession()
        if (camera != null && cameraId != k.id) closeCamera()
        curCaps = k
        curMode = m
        if (camera == null) {
            openCamera(k.id, { createSession(k, m, key, onReady, onFail) }, onFail)
        } else {
            createSession(k, m, key, onReady, onFail)
        }
    }

    @SuppressLint("MissingPermission")
    private fun openCamera(id: String, then: () -> Unit, onFail: (String) -> Unit) {
        if (ctx.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            return onFail("permission CAMERA non accordée (adb shell pm grant ${ctx.packageName} android.permission.CAMERA)")
        }
        val gen = ++generation
        if (burst == null) setPhase(Phase.OPENING)
        try {
            manager.openCamera(id, object : CameraDevice.StateCallback() {
                private var opened = false

                override fun onOpened(device: CameraDevice) {
                    if (gen != generation) {
                        device.close()
                        return
                    }
                    opened = true
                    camera = device
                    cameraId = id
                    then()
                }

                override fun onDisconnected(device: CameraDevice) {
                    device.close()
                    if (camera === device) {
                        camera = null
                        session = null
                        sessionKey = null
                    }
                    if (gen == generation) onCameraLost("caméra déconnectée (utilisée par une autre application ?)")
                }

                override fun onError(device: CameraDevice, code: Int) {
                    device.close()
                    if (camera === device) {
                        camera = null
                        session = null
                        sessionKey = null
                    }
                    val why = when (code) {
                        ERROR_CAMERA_IN_USE -> "caméra déjà utilisée"
                        ERROR_MAX_CAMERAS_IN_USE -> "trop de caméras ouvertes"
                        ERROR_CAMERA_DISABLED -> "caméra désactivée par une stratégie de l'appareil"
                        ERROR_CAMERA_DEVICE -> "erreur matérielle de la caméra"
                        ERROR_CAMERA_SERVICE -> "erreur du service caméra"
                        else -> "erreur caméra $code"
                    }
                    if (gen == generation) {
                        if (!opened) onFail(why) else onCameraLost(why)
                    }
                }
            }, cam)
        } catch (e: CameraAccessException) {
            onFail("accès caméra impossible : ${e.message}")
        } catch (e: SecurityException) {
            onFail("permission CAMERA refusée")
        } catch (e: IllegalArgumentException) {
            onFail("caméra $id inconnue")
        }
    }

    private fun onCameraLost(why: String) {
        closeSession()
        burst?.let { b ->
            if (phase == Phase.RECORDING) {
                b.accepting = false
                b.warnings += why
                finishBurst(b, why)
            } else {
                abortBurst(b, why)
            }
        }
        fail(why)
    }

    private fun createSession(k: CameraCaps, m: ResolvedMode, key: SessionKey, onReady: () -> Unit, onFail: (String) -> Unit) {
        val device = camera ?: return onFail("caméra fermée")
        val r = ImageReader.newInstance(m.width, m.height, ImageFormat.YUV_420_888, READER_MAX_IMAGES)
        r.setOnImageAvailableListener({ onImages(it) }, rd)
        reader = r
        val outputs = mutableListOf(OutputConfiguration(r.surface))
        previewInfo = null
        if (key.preview) {
            val tex = texture
            val ps = k.previewSizeFor(m.width, m.height)
            if (tex != null && ps != null) {
                tex.setDefaultBufferSize(ps.first, ps.second)
                val s = Surface(tex)
                previewSurface = s
                outputs.add(0, OutputConfiguration(s))
                previewInfo = Triple(ps.first, ps.second, k.sensorOrientation)
            }
        }
        val gen = generation
        val cb = object : CameraCaptureSession.StateCallback() {
            override fun onConfigured(s: CameraCaptureSession) {
                if (gen != generation) {
                    s.close()
                    return
                }
                session = s
                sessionKey = key
                error = null
                onReady()
            }

            override fun onConfigureFailed(s: CameraCaptureSession) {
                if (gen == generation) onFail("session ${m.width}×${m.height} refusée par la caméra (aperçu=${key.preview})")
            }
        }
        try {
            val exec = Executor { cmd -> cam.post(cmd) }
            device.createCaptureSession(SessionConfiguration(SessionConfiguration.SESSION_REGULAR, outputs, exec, cb))
        } catch (e: CameraAccessException) {
            onFail("création de session impossible : ${e.message}")
        } catch (e: IllegalArgumentException) {
            onFail("combinaison de flux refusée : ${e.message}")
        }
    }

    private fun closeSession() {
        generation++
        try {
            session?.close()
        } catch (e: Exception) {
            Log.w(TAG, "fermeture de session", e)
        }
        session = null
        sessionKey = null
        val r = reader
        reader = null
        if (r != null) {
            r.setOnImageAvailableListener(null, null)
            rd.post { r.close() } // après l'image éventuellement en cours de copie
        }
        val ps = previewSurface
        previewSurface = null
        ps?.let { rd.post { it.release() } }
        previewInfo = null
    }

    private fun closeCamera() {
        generation++
        try {
            camera?.close()
        } catch (e: Exception) {
            Log.w(TAG, "fermeture de caméra", e)
        }
        camera = null
        cameraId = null
    }

    private fun fail(why: String) {
        Log.e(TAG, "ERROR $why")
        error = why
        setPhase(Phase.ERROR)
        publish(force = true)
    }

    // =========================================================================== requêtes

    private fun build(k: CameraCaps, m: ResolvedMode, spec: CaptureSpec?, ctl: Ctl): CaptureRequest.Builder? {
        val device = camera ?: return null
        val r = reader ?: return null
        val template = when (spec?.template) {
            "preview" -> CameraDevice.TEMPLATE_PREVIEW
            "manual" -> CameraDevice.TEMPLATE_MANUAL
            else -> CameraDevice.TEMPLATE_RECORD
        }
        val b = device.createCaptureRequest(template)
        previewSurface?.let { b.addTarget(it) }
        b.addTarget(r.surface)
        b.set(CaptureRequest.CONTROL_MODE, CameraMetadata.CONTROL_MODE_AUTO)
        if (ctl.aeManual) {
            b.set(CaptureRequest.CONTROL_AE_MODE, CameraMetadata.CONTROL_AE_MODE_OFF)
            b.set(CaptureRequest.SENSOR_EXPOSURE_TIME, ctl.exposureNs)
            b.set(CaptureRequest.SENSOR_SENSITIVITY, ctl.iso)
            b.set(CaptureRequest.SENSOR_FRAME_DURATION, ctl.frameDurationNs)
        } else {
            b.set(CaptureRequest.CONTROL_AE_MODE, CameraMetadata.CONTROL_AE_MODE_ON)
            m.aeRange?.let { b.set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(it.lower, it.upper)) }
            if (k.aeLockAvailable) b.set(CaptureRequest.CONTROL_AE_LOCK, ctl.aeLock)
        }
        ctl.afMode?.let { b.set(CaptureRequest.CONTROL_AF_MODE, it) }
        if (ctl.afMode == CameraMetadata.CONTROL_AF_MODE_OFF) ctl.focusDistance?.let { b.set(CaptureRequest.LENS_FOCUS_DISTANCE, it) }
        b.set(CaptureRequest.CONTROL_AWB_MODE, CameraMetadata.CONTROL_AWB_MODE_AUTO)
        if (k.awbLockAvailable) b.set(CaptureRequest.CONTROL_AWB_LOCK, ctl.awbLock)
        // Stabilisations : OFF par défaut (elles déforment la géométrie d'une image à l'autre).
        val vs = if (spec?.videoStab == true) 1 else 0
        if (vs in k.vstabModes) b.set(CaptureRequest.CONTROL_VIDEO_STABILIZATION_MODE, vs)
        val ois = if (spec?.ois == true) 1 else 0
        if (ois in k.oisModes) b.set(CaptureRequest.LENS_OPTICAL_STABILIZATION_MODE, ois)
        // Réduction de bruit, accentuation, correction de distorsion : mode demandé s'il est annoncé.
        CommandParser.NR_MODES[spec?.noiseReduction ?: "off"]?.takeIf { it in k.nrModes }
            ?.let { b.set(CaptureRequest.NOISE_REDUCTION_MODE, it) }
        CommandParser.EDGE_MODES[spec?.edge ?: "off"]?.takeIf { it in k.edgeModes }
            ?.let { b.set(CaptureRequest.EDGE_MODE, it) }
        CommandParser.DISTORTION[spec?.distortion ?: "off"]?.takeIf { it in k.distortionModes && k.supports(CaptureRequest.DISTORTION_CORRECTION_MODE) }
            ?.let { b.set(CaptureRequest.DISTORTION_CORRECTION_MODE, it) }
        b.set(CaptureRequest.FLASH_MODE, CameraMetadata.FLASH_MODE_OFF)
        if (Build.VERSION.SDK_INT >= 30 && k.zoomRange != null && k.supports(CaptureRequest.CONTROL_ZOOM_RATIO)) {
            b.set(CaptureRequest.CONTROL_ZOOM_RATIO, 1.0f)
        }
        return b
    }

    private fun submit(k: CameraCaps, m: ResolvedMode, spec: CaptureSpec?, ctl: Ctl): Boolean {
        val s = session ?: return false
        return try {
            val b = build(k, m, spec, ctl) ?: return false
            s.setRepeatingRequest(b.build(), captureCb, cam)
            true
        } catch (e: CameraAccessException) {
            error = "requête répétée refusée : ${e.message}"
            false
        } catch (e: IllegalStateException) {
            error = "session fermée : ${e.message}"
            false
        } catch (e: IllegalArgumentException) {
            error = "réglage refusé : ${e.message}"
            false
        }
    }

    private fun trigger(k: CameraCaps, m: ResolvedMode, spec: CaptureSpec?, ctl: Ctl, trig: Int) {
        val s = session ?: return
        try {
            val b = build(k, m, spec, ctl) ?: return
            b.set(CaptureRequest.CONTROL_AF_TRIGGER, trig)
            s.capture(b.build(), captureCb, cam)
        } catch (e: Exception) {
            Log.w(TAG, "déclenchement AF refusé", e)
        }
    }

    private val captureCb = object : CameraCaptureSession.CaptureCallback() {
        override fun onCaptureCompleted(s: CameraCaptureSession, request: CaptureRequest, result: TotalCaptureResult) {
            val ts = result.get(CaptureResult.SENSOR_TIMESTAMP) ?: return
            if (result.frameNumber > lastFrameNumber) lastFrameNumber = result.frameNumber
            val m = FrameMeta(
                timestampNs = ts,
                frameNumber = result.frameNumber,
                exposureNs = result.get(CaptureResult.SENSOR_EXPOSURE_TIME),
                iso = result.get(CaptureResult.SENSOR_SENSITIVITY),
                frameDurationNs = result.get(CaptureResult.SENSOR_FRAME_DURATION),
                rollingShutterSkewNs = result.get(CaptureResult.SENSOR_ROLLING_SHUTTER_SKEW),
                focusDistance = result.get(CaptureResult.LENS_FOCUS_DISTANCE),
                aeState = result.get(CaptureResult.CONTROL_AE_STATE),
                afState = result.get(CaptureResult.CONTROL_AF_STATE),
                awbState = result.get(CaptureResult.CONTROL_AWB_STATE),
                aeMode = result.get(CaptureResult.CONTROL_AE_MODE),
                afMode = result.get(CaptureResult.CONTROL_AF_MODE),
                aeLock = result.get(CaptureResult.CONTROL_AE_LOCK),
                awbLock = result.get(CaptureResult.CONTROL_AWB_LOCK),
                noiseReductionMode = result.get(CaptureResult.NOISE_REDUCTION_MODE),
                edgeMode = result.get(CaptureResult.EDGE_MODE),
                oisMode = result.get(CaptureResult.LENS_OPTICAL_STABILIZATION_MODE),
                videoStabMode = result.get(CaptureResult.CONTROL_VIDEO_STABILIZATION_MODE),
                distortionMode = result.get(CaptureResult.DISTORTION_CORRECTION_MODE),
            )
            lastMeta = m
            val b = burst ?: return
            when (phase) {
                Phase.LOCKING -> {
                    b.metas.put(m)
                    checkLock(b, m)
                }
                Phase.RECORDING -> {
                    val ctl = b.ctl
                    if (b.awaitTolerance && ctl != null && ctl.aeManual &&
                        LockPolicy.exposureOk(m.exposureNs, ctl.exposureNs!!) && LockPolicy.isoOk(m.iso, ctl.iso!!)
                    ) {
                        b.awaitTolerance = false
                        b.minTs = ts
                    }
                    if (ts >= b.minTs) b.metas.put(m)
                }
                else -> Unit
            }
        }

        override fun onCaptureFailed(s: CameraCaptureSession, request: CaptureRequest, failure: CaptureFailure) {
            val b = burst ?: return
            if (phase == Phase.RECORDING) b.captureFailures.incrementAndGet()
        }

        override fun onCaptureBufferLost(s: CameraCaptureSession, request: CaptureRequest, target: Surface, frameNumber: Long) {
            val b = burst ?: return
            if (phase == Phase.RECORDING && target === reader?.surface) b.buffersLost.incrementAndGet()
        }
    }

    // =========================================================================== fil lecteur

    private fun onImages(r: ImageReader) {
        while (true) {
            val img = try {
                r.acquireNextImage()
            } catch (e: IllegalStateException) {
                burst?.readerErrors?.incrementAndGet()
                null
            } ?: return
            try {
                onImage(img)
            } catch (e: IllegalStateException) {
                burst?.readerErrors?.incrementAndGet() // image fermée par la fermeture du lecteur
            } finally {
                img.close()
            }
        }
    }

    private fun onImage(img: Image) {
        val ts = img.timestamp
        tsWindow[tsHead] = ts
        tsHead = (tsHead + 1) % tsWindow.size
        if (tsCount < tsWindow.size) tsCount++
        val b = burst
        if (b != null && b.accepting && ts >= b.minTs) admit(b, img, ts)
        val now = SystemClock.elapsedRealtime()
        if (now - lastSampleMs >= SAMPLE_PERIOD_MS) {
            lastSampleMs = now
            val p = img.planes[0]
            val s = ImageMath.sample(p.buffer, img.width, img.height, p.rowStride, p.pixelStride, step = maxOf(2, img.width / 480))
            sharpness = s.sharpness
            meanLuma = s.meanLuma
            if (tsCount >= 2) {
                val newest = tsWindow[(tsHead - 1 + tsWindow.size) % tsWindow.size]
                val oldest = tsWindow[(tsHead - tsCount + tsWindow.size) % tsWindow.size]
                readerFps = if (newest > oldest) (tsCount - 1) * 1e9 / (newest - oldest) else Double.NaN
            }
        }
    }

    private fun admit(b: Burst, img: Image, ts: Long) {
        val w = b.writer ?: return
        if (w.error != null) return stopAccepting(b, "erreur d'écriture : ${w.error}")
        if (b.firstTs == Long.MIN_VALUE) b.firstTs = ts
        val secs = b.spec.seconds
        if (secs != null && ts - b.firstTs >= (secs * 1e9).toLong()) return stopAccepting(b, "durée atteinte")
        val slot = b.pool.free.poll()
        if (slot == null) {
            b.poolDrops.incrementAndGet()
            return
        }
        val width = img.width
        val height = img.height
        if (width != b.mode.width || height != b.mode.height) {
            b.pool.free.offer(slot)
            return stopAccepting(b, "taille d'image inattendue ${width}×$height")
        }
        val planes = img.planes
        val y = planes[0]
        if (rowTmp.size < width) rowTmp = ByteArray(width)
        slot.luma.clear()
        PlaneCopy.copyLuma(y.buffer, y.rowStride, y.pixelStride, width, height, slot.luma, rowTmp)
        val cbuf = slot.chroma
        if (cbuf != null) {
            val u = planes[1]
            val v = planes[2]
            val need = maxOf(u.rowStride, v.rowStride)
            if (uRow.size < need) {
                uRow = ByteArray(need)
                vRow = ByteArray(need)
            }
            if (outRow.size < width) outRow = ByteArray(width)
            cbuf.clear()
            PlaneCopy.interleaveChroma(u.buffer, u.rowStride, u.pixelStride, v.buffer, v.rowStride, v.pixelStride,
                width / 2, height / 2, cbuf, uRow, vRow, outRow)
        }
        slot.timestampNs = ts
        w.submit(slot)
        val n = b.admitted.incrementAndGet()
        val target = b.spec.frames
        if (target != null && n >= target) stopAccepting(b, "nombre d'images atteint")
    }

    private fun stopAccepting(b: Burst, reason: String) {
        if (!b.accepting) return
        b.accepting = false
        cam.post { finishBurst(b, reason) }
    }

    // =========================================================================== état publié

    private fun setPhase(p: Phase) {
        if (phase == p) return
        phase = p
        Log.i(TAG, "STATE state=${p.key} set=${burst?.name} error=${error?.let { "\"$it\"" }}")
        publish(force = true)
    }

    private var lastPublishMs = 0L

    /** Écrit status.json (au plus 2 fois par seconde hors changement d'état). Fil caméra. */
    fun publish(force: Boolean = false) {
        val now = SystemClock.elapsedRealtime()
        if (!force && now - lastPublishMs < 500) return
        lastPublishMs = now
        try {
            storage.publish("status.json", statusJson().toString() + "\n")
        } catch (e: Exception) {
            Log.w(TAG, "status.json", e)
        }
    }

    /** Ligne de progression périodique (logcat) pendant une rafale. */
    fun tick() = cam.post {
        val b = burst
        if (b != null && phase == Phase.RECORDING) {
            val w = b.writer
            val el = (SystemClock.elapsedRealtime() - b.tRecord) / 1000.0
            Log.i(TAG, "PROGRESS set=${b.name} admitted=${b.admitted.get()} written=${w?.framesWritten} " +
                "queued=${w?.queued()} dropped=${w?.droppedTotal} pool_drops=${b.poolDrops.get()} " +
                "fps=${Json.number(readerFps)} elapsed_s=${Json.number(el)}")
        }
        publish(force = false)
    }

    fun statusJson(): JsonObj {
        val b = burst
        val w = b?.writer
        val m = lastMeta
        val k = curCaps
        val mode = curMode
        return JsonObj()
            .put("app", "vqlab-capture")
            .put("version", BuildConfig.VERSION_NAME)
            .put("seq", publishSeq.incrementAndGet())
            .put("elapsed_ms", SystemClock.elapsedRealtime())
            .put("wall_ms", System.currentTimeMillis())
            .put("state", phase.key)
            .put("error", error)
            .put("last_command", lastCommand)
            .put("camera", JsonObj().put("id", k?.id).put("width", mode?.width).put("height", mode?.height).put("fps", mode?.fps)
                .put("preview", sessionKey?.preview).put("reader_fps", if (readerFps.isNaN()) null else readerFps))
            .put("frame", m?.let {
                JsonObj().put("exposure_ns", it.exposureNs).put("iso", it.iso).put("frame_duration_ns", it.frameDurationNs)
                    .put("rolling_shutter_skew_ns", it.rollingShutterSkewNs).put("focus_distance", it.focusDistance)
                    .put("ae_state", it.aeState).put("af_state", it.afState).put("awb_state", it.awbState)
            })
            .put("sharpness", if (sharpness.isNaN()) null else sharpness)
            .put("mean_luma", if (meanLuma.isNaN()) null else meanLuma)
            .put("burst", b?.let {
                JsonObj().put("set", it.name).put("req_id", it.reqId).put("frames_target", it.spec.frames).put("seconds", it.spec.seconds)
                    .put("admitted", it.admitted.get()).put("written", w?.framesWritten).put("queued", w?.queued())
                    .put("dropped_total", w?.droppedTotal).put("pool_drops", it.poolDrops.get())
                    .put("capture_failures", it.captureFailures.get()).put("buffers_lost", it.buffersLost.get())
                    .put("pool_slots", it.pool.slotCount).put("lock_pending", it.lockPending)
                    .put("warnings", it.warnings.toList())
            })
            .put("last_result", lastResult)
            .put("disk", JsonObj().put("cap_bytes", storage.capBytes).put("used_bytes", storage.usedBytes())
                .put("free_internal_bytes", storage.usableBytes(StorageKind.INTERNAL)))
            .put("thermal", Thermal.snapshot(ctx))
    }

    /** Résumé lisible pour l'interface (fil principal ; lectures de champs volatils). */
    fun uiText(): String {
        val sb = StringBuilder()
        val k = curCaps
        val mode = curMode
        sb.append("VORQALUX Lab Capture — ").append(phase.label)
        error?.let { sb.append("\nERREUR : ").append(it) }
        sb.append("\ncaméra ").append(k?.id ?: "—").append("  ")
            .append(mode?.let { "${it.width}×${it.height} à ${it.fps} i/s" } ?: "—")
            .append("  mesuré ").append(if (readerFps.isNaN()) "—" else String.format(Locale.ROOT, "%.2f", readerFps)).append(" i/s")
        if (previewInfo == null && camera != null) sb.append("  (aperçu désactivé)")
        val sh = sharpness
        val bar = if (sh.isNaN()) "" else "▮".repeat((sh / 2).toInt().coerceIn(0, 20)) + "▯".repeat(20 - (sh / 2).toInt().coerceIn(0, 20))
        sb.append("\nnetteté ").append(if (sh.isNaN()) "—" else String.format(Locale.ROOT, "%5.1f", sh)).append(' ').append(bar)
            .append("   luma ").append(if (meanLuma.isNaN()) "—" else String.format(Locale.ROOT, "%.0f", meanLuma))
        lastMeta?.let {
            sb.append("\npose ").append(it.exposureNs?.let { e -> String.format(Locale.ROOT, "%.3f ms", e / 1e6) } ?: "—")
                .append("  ISO ").append(it.iso ?: "—")
                .append("  durée ").append(it.frameDurationNs?.let { d -> String.format(Locale.ROOT, "%.2f ms", d / 1e6) } ?: "—")
                .append("  skew ").append(it.rollingShutterSkewNs?.let { d -> String.format(Locale.ROOT, "%.2f ms", d / 1e6) } ?: "—")
                .append("  AE ").append(it.aeState ?: "—").append(" AF ").append(it.afState ?: "—")
                .append("  mise au point ").append(it.focusDistance?.let { f -> String.format(Locale.ROOT, "%.2f δ", f) } ?: "—")
        }
        burst?.let { b ->
            val w = b.writer
            sb.append("\nrafale ").append(b.name).append(" : ").append(w?.framesWritten ?: 0).append('/')
                .append(b.spec.frames?.toString() ?: "${b.spec.seconds} s")
                .append("  perdues ").append(w?.droppedTotal ?: 0).append("  réserve ").append(b.pool.slotCount)
                .append("  en file ").append(w?.queued() ?: 0)
            if (phase == Phase.LOCKING) sb.append("\nverrouillage : ").append(b.lockPending)
        }
        lastResultLine?.let { sb.append("\ndernier : ").append(it) }
        sb.append("\ndisque : plafond ").append(DiskBudget.mib(storage.capBytes)).append(" Mio")
        return sb.toString()
    }

    companion object {
        const val TAG = "VQLAB"
        const val READER_MAX_IMAGES = 6
        const val MIN_SLOTS = 3
        const val MAX_SLOTS = 512
        const val MAX_POOL_BYTES = 1536L shl 20
        const val SETTLE_RESULTS = 4
        const val LOCK_TIMEOUT_MS = 3_000L
        const val RECORD_GUARD_EXTRA_MS = 5_000L
        const val WRITER_JOIN_MS = 120_000L
        const val SAMPLE_PERIOD_MS = 250L
        const val TEXTURE_WAIT_MS = 1_500L
    }
}

/** Quadruplet pour la vérification des modes de traitement annoncés. */
private data class Quad<A, B, C, D>(val a: A, val b: B, val c: C, val d: D)
