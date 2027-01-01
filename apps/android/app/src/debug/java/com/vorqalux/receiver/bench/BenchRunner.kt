package com.vorqalux.receiver.bench

import android.content.Context
import android.graphics.SurfaceTexture
import android.os.Build
import android.os.Process
import android.os.StatFs
import android.os.SystemClock
import android.util.Log
import com.vorqalux.receiver.BuildConfig
import com.vorqalux.receiver.camera.FastCamera
import com.vorqalux.receiver.camera.FastCameraPhase
import com.vorqalux.receiver.camera.FastCaptureSettings
import com.vorqalux.receiver.core.FastCodes
import com.vorqalux.receiver.core.FastFinal
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.core.Snapshot
import com.vorqalux.receiver.core.jsonNumber
import com.vorqalux.receiver.engine.BridgeFastEngine
import com.vorqalux.receiver.engine.DeviceReading
import com.vorqalux.receiver.engine.MetricsSampler
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.channels.FileChannel
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.locks.LockSupport

/** Racine du banc dans le stockage externe PROPRE de l'application (aucune permission). */
class BenchDirs(context: Context) {
    val root: File = File(context.getExternalFilesDir(null) ?: File(context.filesDir, "ext"), "vq-bench")
    val sets: File = File(root, "jeux")
    val outputs: File = File(root, "sorties")

    /** Repli : jeux copiés dans le stockage INTERNE par `run-as` (si `adb push` vers le stockage externe est refusé). */
    val internalSets: File = File(context.filesDir, "vq-bench/jeux")

    fun prepare() {
        sets.mkdirs()
        outputs.mkdirs()
    }

    /** Dossier du jeu [name] : stockage externe propre, sinon stockage interne. */
    fun setDir(name: String): File {
        val ext = File(sets, name)
        if (File(ext, "meta.json").isFile) return ext
        val int = File(internalSets, name)
        return if (File(int, "meta.json").isFile) int else ext
    }
}

/**
 * Rejeu d'un jeu `vqlab-capture-1` à travers la session rapide de l'ANCIEN pont
 * ([BridgeFastEngine] → `nativeFastSubmitFrame`, `libvq_ffi.so`), sur un fil qui joue le rôle du fil des images
 * (`vq-rejeu`, même priorité que `vq-ff1-image`), avec ou sans la caméra 4K en marche (ses images
 * sont alors fermées sans être soumises : on mesure le coût de la capture concurrente). Écrit la
 * trace native (`trace.jsonl`), la trace de mesure de l'application (`metriques.jsonl`) et le
 * rapport final (`rapport.json`, écrit en dernier) dans `vq-bench/sorties/<id>/`.
 *
 * Les plans Y du jeu sont projetés en mémoire (`FileChannel.map`, tampons DIRECTS sans copie
 * côté Kotlin ; repli : lecture dans des tampons directs) et préchargés avant le départ : ils
 * comptent dans la RSS du processus (`jeu.octets_en_memoire` du rapport).
 *
 * Depuis que l'application reçoit par le SDK (`libvorqalux_rx.so`, MIG-10f), ce banc mesure une autre
 * bibliothèque, qui peut venir d'une autre révision du moteur : ne pas en tirer un réglage de l'application sans le dire.
 */
class BenchRunner(
    private val context: Context,
    private val args: BenchArgs,
    private val runId: String,
    private val onFinished: (ok: Boolean) -> Unit,
) {
    private val dirs = BenchDirs(context)
    val outDir = File(dirs.outputs, runId)

    private val _status = MutableStateFlow("préparation")
    val status: StateFlow<String> = _status

    @Volatile var preview: SurfaceTexture? = null

    private val errors = mutableListOf<String>()
    private val submitted = AtomicLong()
    private val accepted = AtomicLong()
    private var camera: FastCamera? = null

    fun start() {
        Thread({ run() }, "vq-rejeu").start()
    }

    private fun say(s: String) {
        _status.value = s
        Log.i(TAG, s)
    }

    private fun run() {
        val t0Wall = System.currentTimeMillis()
        var ok = false
        var finalJson: JsonElement = JsonNull
        var config: JsonObject? = null
        var setInfo: JsonObject? = null
        var replayInfo: JsonObject? = null
        var cameraInfo: JsonElement = JsonNull
        var measures: JsonObject? = null
        val engine = BridgeFastEngine(File(outDir, "magasin"))
        var sampler: MetricsSampler? = null
        try {
            outDir.mkdirs()
            writeAtomic(File(outDir, "etat.json"), buildJsonObject {
                put("run_id", runId)
                put("etat", "en_cours")
                put("debut_unix_ms", t0Wall)
            }.toString())
            // 1. Jeu (rejeu seulement) : lecture, contrôle, projection et préchargement des plans Y.
            var buffers: List<ByteBuffer> = emptyList()
            var schedule: ReplaySchedule? = null
            var meta: CaptureMeta? = null
            if (!args.live) {
                val loaded = loadSet()
                buffers = loaded.buffers
                schedule = loaded.schedule
                meta = loaded.meta
                setInfo = loaded.info
            }

            // 2. Session native, traces, mesures.
            val free = try {
                StatFs(outDir.absolutePath).availableBytes
            } catch (e: Exception) {
                null
            }
            val cfg = BenchArgsParser.nativeConfig(args, free)
            config = cfg
            say("ouverture de la session native")
            engine.open(cfg.toString())
            engine.startTrace(File(outDir, "trace.jsonl"))
            val s = MetricsSampler(context, engine, File(outDir, "metriques.jsonl"), "banc", { replayStats() })
            s.start()
            sampler = s

            // 3. Caméra 4K : images jetées (rejeu) ou soumises à la session (essai réel).
            if (args.camera) cameraInfo = startCamera(if (args.live) engine else null)

            // 4. Rejeu, ou essai réel.
            replayInfo = if (args.live) liveRun(engine) else replay(engine, schedule!!, buffers, meta!!)

            // 5. Fin : caméra arrêtée, finalisation (pipeline vidé), traces fermées.
            camera?.let { c ->
                cameraInfo = cameraJson(c, cameraInfo)
                c.stop()
            }
            say("finalisation")
            val fin = engine.finalizeJson()
            finalJson = Snapshot.json.parseToJsonElement(fin)
            val parsed = try {
                FastFinal.parse(fin)
            } catch (e: Exception) {
                errors += "bilan natif illisible : ${e.message}"
                null
            }
            engine.stopTrace()
            s.stop()
            measures = measuresJson(s)
            sampler = null
            ok = parsed != null
            say("terminé : ${parsed?.status} ; temps réel ${if (parsed?.snapshot?.pipeline?.realtimeHeld == true) "TENU" else "NON TENU"}")
        } catch (e: Throwable) {
            Log.e(TAG, "banc", e)
            errors += "${e.javaClass.simpleName} : ${e.message}"
            say("échec : ${e.message}")
        } finally {
            try {
                camera?.stop()
            } catch (e: Throwable) {
                errors += "arrêt de la caméra : ${e.message}"
            }
            sampler?.let {
                it.stop()
                if (measures == null) measures = measuresJson(it)
            }
            try {
                engine.stopTrace()
                engine.close()
            } catch (e: Throwable) {
                errors += "fermeture de la session : ${e.message}"
            }
        }
        writeReport(t0Wall, ok, finalJson, config, setInfo, replayInfo, cameraInfo, measures)
    }

    private class LoadedSet(val buffers: List<ByteBuffer>, val schedule: ReplaySchedule, val meta: CaptureMeta, val info: JsonObject)

    private fun loadSet(): LoadedSet {
        val setDir = dirs.setDir(args.set!!)
        say("lecture du jeu ${args.set}")
        val meta = CaptureSetFormat.parseMeta(File(setDir, "meta.json").readText())
        val frames = File(setDir, "frames.jsonl").useLines { CaptureSetFormat.parseFrames(it) }
        val luma = File(setDir, "luma.raw")
        val problems = CaptureSetFormat.check(meta, frames, luma.length())
        require(problems.isEmpty()) { "jeu inexploitable : ${problems.joinToString(" ; ")}" }
        val plane = meta.width.toLong() * meta.height
        val total = plane * frames.size
        require(total <= MAX_SET_BYTES) {
            "jeu de ${total / 1048576} Mio : au-delà de ${MAX_SET_BYTES / 1048576} Mio préchargeables ; extraire une partie (vq_fast_bench excerpt)"
        }
        val tLoad = SystemClock.elapsedRealtime()
        var loadMode = "projection"
        val buffers: List<ByteBuffer> = try {
            RandomAccessFile(luma, "r").use { raf ->
                frames.map { f -> raf.channel.map(FileChannel.MapMode.READ_ONLY, f.lumaOffset, plane).also { it.load() } }
            }
        } catch (e: IOException) {
            // Projection refusée (système de fichiers) : lecture dans des tampons directs.
            Log.w(TAG, "projection mémoire refusée, lecture dans des tampons directs", e)
            loadMode = "lecture"
            RandomAccessFile(luma, "r").use { raf ->
                frames.map { f ->
                    val b = ByteBuffer.allocateDirect(plane.toInt())
                    var pos = f.lumaOffset
                    while (b.hasRemaining()) {
                        val n = raf.channel.read(b, pos)
                        if (n < 0) throw IOException("luma.raw tronqué à l'image ${f.index}")
                        pos += n
                    }
                    b.flip()
                    b
                }
            }
        }
        val loadMs = SystemClock.elapsedRealtime() - tLoad
        val info = buildJsonObject {
            put("nom", args.set)
            put("emplacement", if (setDir.startsWith(dirs.internalSets)) "interne" else "externe")
            put("largeur", meta.width)
            put("hauteur", meta.height)
            put("images", frames.size)
            put("index_premier", frames.first().index)
            put("index_dernier", frames.last().index)
            put("fps_target", jsonNumber(meta.fpsTarget))
            put("octets_en_memoire", total)
            put("prechargement_ms", loadMs)
            put("prechargement_mode", loadMode)
        }
        return LoadedSet(buffers, ReplaySchedule(frames, meta.fpsTarget), meta, info)
    }

    private fun writeReport(
        t0Wall: Long,
        ok: Boolean,
        finalJson: JsonElement,
        config: JsonObject?,
        setInfo: JsonObject?,
        replayInfo: JsonObject?,
        cameraInfo: JsonElement,
        measures: JsonObject?,
    ) {
        val report = buildJsonObject {
            put("format", "vq-ff1-banc-1")
            put(
                "nature",
                if (args.live) {
                    "MESURE : essai réel devant l'écran émetteur, images de la caméra 4K soumises à la session native " +
                        "rapide de l'application (nativeFastSubmitFrame)"
                } else {
                    "REJEU sur le téléphone d'images enregistrées, à travers la session native rapide de l'application " +
                        "(nativeFastSubmitFrame) ; " + if (args.camera) "caméra 4K en marche en même temps (images jetées)" else "caméra arrêtée"
                },
            )
            put("run_id", runId)
            put("debut_unix_ms", t0Wall)
            put("fin_unix_ms", System.currentTimeMillis())
            put("ok", ok && errors.isEmpty())
            put("erreurs", buildJsonArray { errors.forEach { add(JsonPrimitive(it)) } })
            put("appareil", buildJsonObject {
                put("fabricant", Build.MANUFACTURER)
                put("modele", Build.MODEL)
                put("android", Build.VERSION.RELEASE)
                put("sdk", Build.VERSION.SDK_INT)
                put("abi", Build.SUPPORTED_ABIS.firstOrNull() ?: "")
            })
            put("application", buildJsonObject {
                put("version", BuildConfig.VERSION_NAME)
                put("debug", BuildConfig.DEBUG)
                put("natif", runCatching { Snapshot.json.parseToJsonElement(NativeCore.nativeVersion()) }.getOrDefault(JsonNull))
            })
            put("parametres", buildJsonObject {
                put("vq_rejeu", args.set)
                put("vq_reel", args.live)
                put("vq_secondes", args.seconds)
                put("vq_vitesse", args.speed)
                put("vq_camera", args.camera)
                put("vq_strict", args.strict)
                put("vq_empreinte", args.fingerprint)
                put("vq_config", args.configJson)
            })
            put("config_native", config ?: JsonNull)
            put("jeu", setInfo ?: JsonNull)
            put(if (args.live) "reel" else "rejeu", replayInfo ?: JsonNull)
            put("camera", cameraInfo)
            put("mesures", measures ?: JsonNull)
            put("final", finalJson)
        }
        try {
            outDir.mkdirs()
            writeAtomic(File(outDir, "rapport.json"), report.toString())
            writeAtomic(File(outDir, "etat.json"), buildJsonObject {
                put("run_id", runId)
                put("etat", if (ok && errors.isEmpty()) "termine" else "echec")
                put("fin_unix_ms", System.currentTimeMillis())
            }.toString())
        } catch (e: Exception) {
            Log.e(TAG, "écriture du rapport", e)
        }
        Log.i(TAG, "VQBENCH DONE run=$runId ok=${ok && errors.isEmpty()} erreurs=${errors.size} sortie=${outDir.absolutePath}")
        onFinished(ok && errors.isEmpty())
    }

    // ------------------------------------------------------------------ rejeu

    private var loops = 0
    private var lateMaxNs = 0L
    private var lateSumNs = 0L
    private var lateOverPeriod = 0L

    private fun replayStats(): JsonObject = buildJsonObject {
        put("kind", "rejeu")
        put("submitted", submitted.get())
        put("accepted", accepted.get())
        put("loops", loops)
        camera?.let { put("camera", it.statsJson()) }
    }

    private fun replay(engine: BridgeFastEngine, sch: ReplaySchedule, buffers: List<ByteBuffer>, meta: CaptureMeta): JsonObject {
        Process.setThreadPriority(Process.THREAD_PRIORITY_DISPLAY)
        val w = meta.width
        val h = meta.height
        say("rejeu ${args.set} : ${if (args.seconds > 0) "${args.seconds} s" else "un passage"}, vitesse ${if (args.speed > 0) "×${args.speed}" else "libre"}")
        val t0 = System.nanoTime()
        var loop = 0
        var lastSay = t0
        while (sch.shouldStartLoop(loop, args.seconds, args.speed, System.nanoTime() - t0)) {
            for (i in buffers.indices) {
                if (args.speed > 0.0) {
                    val due = t0 + sch.dueNs(loop, i, args.speed)
                    var now = System.nanoTime()
                    while (now < due) {
                        LockSupport.parkNanos(due - now)
                        now = System.nanoTime()
                    }
                    val late = now - due
                    if (late > lateMaxNs) lateMaxNs = late
                    lateSumNs += late
                    if (late > sch.periodNs) lateOverPeriod++
                }
                val rc = engine.submit(buffers[i], w, h, w, 1, sch.timestampNs(loop, i), sch.frameNumber(loop, i), sch.droppedBefore(i))
                submitted.incrementAndGet()
                if (rc == NativeCore.FAST_ACCEPTED) accepted.incrementAndGet()
                val now = System.nanoTime()
                if (now - lastSay > 5_000_000_000L) {
                    lastSay = now
                    say("rejeu : tour ${loop + 1}, ${submitted.get()} images soumises, ${(now - t0) / 1_000_000_000L} s")
                }
            }
            loop++
            loops = loop
        }
        val dur = (System.nanoTime() - t0) / 1e9
        val n = submitted.get()
        return buildJsonObject {
            put("tours", loop)
            put("images_soumises", n)
            put("images_acceptees", accepted.get())
            put("codes", buildJsonObject { engine.codeCounts().forEach { (k, v) -> put(k, v) } })
            put("duree_s", dur)
            put("cadence_obtenue_i_s", if (dur > 0) n / dur else 0.0)
            put("cadence_visee_i_s", if (args.speed > 0) 1e9 / sch.periodNs * args.speed else null)
            put("periode_ns", sch.periodNs)
            put("retard_soumission_max_ms", lateMaxNs / 1e6)
            put("retard_soumission_moyen_ms", if (n > 0 && args.speed > 0) lateSumNs / 1e6 / n else null)
            put("images_en_retard_d_une_periode", lateOverPeriod)
            put("appel_jni_max_ms", engine.maxSubmitNs.get() / 1e6)
            put("codes_noms", buildJsonArray { FastCodes.NAMES.forEach { add(JsonPrimitive(it)) } })
        }
    }

    // ------------------------------------------------------------------ caméra concurrente

    /**
     * Essai réel : la caméra soumet ses images à la session ; arrêt au fichier vérifié (SHA-256
     * complet, `final_file` publié), à la durée maximale, ou si la caméra tombe en erreur.
     */
    private fun liveRun(engine: BridgeFastEngine): JsonObject {
        val t0 = SystemClock.elapsedRealtime()
        val limitMs = args.seconds * 1000L
        var stop = "durée maximale atteinte"
        var lastSay = t0
        while (true) {
            val now = SystemClock.elapsedRealtime()
            if (now - t0 >= limitMs) break
            val snap = try {
                engine.snapshot()
            } catch (e: Exception) {
                null
            }
            if (snap?.isVerifiedComplete == true) {
                stop = "fichier vérifié (SHA-256)"
                break
            }
            if (camera?.status?.value?.phase == FastCameraPhase.ERROR) {
                stop = "caméra en erreur : ${camera?.status?.value?.error}"
                errors += stop
                break
            }
            if (now - lastSay > 5_000) {
                lastSay = now
                val p = snap?.progress
                say("essai réel : ${(now - t0) / 1000} s, état ${snap?.state}, ${p?.verifiedBytes ?: 0} / ${p?.fileSize ?: "?"} octets vérifiés")
            }
            Thread.sleep(250)
        }
        val dur = (SystemClock.elapsedRealtime() - t0) / 1e3
        return buildJsonObject {
            put("duree_s", dur)
            put("arret", stop)
            put("codes", buildJsonObject { engine.codeCounts().forEach { (k, v) -> put(k, v) } })
            put("appel_jni_max_ms", engine.maxSubmitNs.get() / 1e6)
            put("codes_noms", buildJsonArray { FastCodes.NAMES.forEach { add(JsonPrimitive(it)) } })
        }
    }

    /** [sink] null : images fermées sans être soumises (coût de la capture seule). */
    private fun startCamera(sink: BridgeFastEngine?): JsonElement {
        val mgr = context.getSystemService(android.hardware.camera2.CameraManager::class.java)
        val id = mgr.cameraIdList.firstOrNull { cid ->
            mgr.getCameraCharacteristics(cid).get(android.hardware.camera2.CameraCharacteristics.LENS_FACING) ==
                android.hardware.camera2.CameraMetadata.LENS_FACING_BACK
        } ?: run {
            errors += "aucune caméra arrière : rejeu sans caméra"
            return JsonNull
        }
        // Aperçu : attendu au plus 3 s (comme le labo), sinon capture sans aperçu.
        val deadline = SystemClock.elapsedRealtime() + 3_000
        while (preview == null && SystemClock.elapsedRealtime() < deadline) Thread.sleep(50)
        val c = if (sink != null) {
            FastCamera(context) { y, w, h, rs, ps, ts, dropped -> sink.submit(y, w, h, rs, ps, ts, -1L, dropped) }
        } else {
            FastCamera(context) { _, _, _, _, _, _, _ -> 0 } // images fermées sans être soumises
        }
        camera = c
        say("caméra $id : ouverture (3840 × 2160 à 30 i/s, aperçu ${if (preview != null) "oui" else "non"})")
        c.start(id, FastCaptureSettings(), preview)
        val until = SystemClock.elapsedRealtime() + CAMERA_START_TIMEOUT_MS
        while (SystemClock.elapsedRealtime() < until) {
            val p = c.status.value.phase
            if (p == FastCameraPhase.RUNNING || p == FastCameraPhase.ERROR) break
            Thread.sleep(50)
        }
        val st = c.status.value
        if (st.phase != FastCameraPhase.RUNNING) {
            errors += "caméra non démarrée : ${st.phase} ${st.error ?: ""}".trim()
        } else {
            // Une seconde de capture établie avant le rejeu.
            Thread.sleep(1_000)
        }
        return buildJsonObject {
            put("camera_id", id)
            put("apercu", preview != null)
            put("phase_au_depart", st.phase.name)
            put("verrous_confirmes", st.settingsConfirmed?.let { JsonPrimitive(it) } ?: JsonNull)
            put("note_verrou", st.lockNote)
            put("erreur", st.error)
        }
    }

    private fun cameraJson(c: FastCamera, start: JsonElement): JsonObject {
        val st = c.status.value
        val p = st.plan
        return buildJsonObject {
            put("depart", start)
            put("phase_a_la_fin", st.phase.name)
            put("plan", if (p == null) JsonNull else buildJsonObject {
                put("taille", p.size.toString())
                put("fps", p.fps)
                put("pose_manuelle", p.manualExposure)
                // Pose, ISO et durée d'image imposés en manuel seulement (secours : choisis par l'AE).
                put("pose_ns", if (p.manualExposure) p.exposureNs else null)
                put("iso", if (p.manualExposure) p.iso else null)
                put("compensation_ae", p.aeCompensation)
                put("duree_image_ns", if (p.manualExposure) p.frameDurationNs else null)
                put("apercu", p.previewSize?.toString())
                put("nr_off", p.noiseReductionMode == 0)
                put("accentuation_off", p.edgeMode == 0)
                put("notes", buildJsonArray { p.notes.forEach { add(JsonPrimitive(it)) } })
            })
            put("compteurs", c.statsJson())
        }
    }

    // ------------------------------------------------------------------ mesures

    private fun measuresJson(s: MetricsSampler): JsonObject {
        val a: DeviceReading? = s.firstReading
        val b: DeviceReading? = s.lastReading
        val dtS = if (a != null && b != null) (b.elapsedRealtimeNs - a.elapsedRealtimeNs) / 1e9 else null
        return buildJsonObject {
            put("lignes_metriques", s.lines)
            put("erreur_metriques", s.error)
            put("duree_s", jsonNumber(dtS))
            put("thermique_debut", jsonNumber(a?.thermalStatus?.toLong()))
            put("thermique_fin", jsonNumber(b?.thermalStatus?.toLong()))
            put("marge_thermique_10s_debut", jsonNumber(a?.thermalHeadroom10s))
            put("marge_thermique_10s_fin", jsonNumber(b?.thermalHeadroom10s))
            put("batterie_temperature_dc_debut", jsonNumber(a?.batteryTemperatureDc))
            put("batterie_temperature_dc_fin", jsonNumber(b?.batteryTemperatureDc))
            put("batterie_niveau_debut", jsonNumber(a?.batteryLevelPct))
            put("batterie_niveau_fin", jsonNumber(b?.batteryLevelPct))
            put("compteur_charge_uah_debut", jsonNumber(a?.batteryChargeCounterUah))
            put("compteur_charge_uah_fin", jsonNumber(b?.batteryChargeCounterUah))
            put("en_charge_debut", a?.charging?.let { JsonPrimitive(it) } ?: JsonNull)
            put("en_charge_fin", b?.charging?.let { JsonPrimitive(it) } ?: JsonNull)
            put("branchement_debut", jsonNumber(a?.plugged?.toLong()))
            put("branchement_fin", jsonNumber(b?.plugged?.toLong()))
            val e = s.energy
            put("energie_calc_j", jsonNumber(e.joules))
            put("energie_calc_puissance_moyenne_w", jsonNumber(e.meanWatts))
            put("energie_calc_motif_null", e.nullReason)
            put("energie_calc_si_ua_j", e.joulesIfUa)
            put("courant_facteur_unite", jsonNumber(e.unitFactor))
            put("courant_rapport_unite", jsonNumber(e.unitRatio))
            put("compteur_charge_baisse_uah", e.counterDropUah)
            put("energie_calc_couverture_debranche_s", e.coveredS)
            put("energie_calc_branche_s", e.pluggedS)
            put("energie_calc_illisible_s", e.uncoveredS)
            put(
                "note_energie",
                "CALCUL : intégrale de V × |I| des relevés à 1 Hz (BatteryManager), sur les seuls intervalles " +
                    "DÉBRANCHÉS (EXTRA_PLUGGED = 0) aux deux bornes ; unité du courant vérifiée par la baisse du " +
                    "compteur de charge (facteur 1 = µA, 1000 = mA) ; null avec son motif sinon",
            )
            put("cpu_processus_ms", jsonNumber(if (a != null && b != null) b.processCpuMs - a.processCpuMs else null))
            put("cpu_processus_coeurs_moyens", jsonNumber(if (a != null && b != null && dtS != null && dtS > 0) (b.processCpuMs - a.processCpuMs) / 1000.0 / dtS else null))
            put("java_utilise_fin", jsonNumber(b?.javaUsedBytes))
            put("tas_natif_alloue_fin", jsonNumber(b?.nativeHeapAllocatedBytes))
            put("gpu", "non sollicité : le décodage FF1 est entièrement sur CPU")
        }
    }

    private fun writeAtomic(f: File, text: String) {
        val tmp = File(f.parentFile, f.name + ".tmp")
        tmp.writeText(text + "\n")
        if (!tmp.renameTo(f)) {
            f.delete()
            if (!tmp.renameTo(f)) throw IOException("renommage de ${tmp.name} impossible")
        }
    }

    companion object {
        private const val TAG = "VQ-Banc"
        /** Plans préchargeables au plus (projection mémoire) : 2 Gio, soit ≈ 258 images 4K. */
        const val MAX_SET_BYTES = 2L * 1024 * 1024 * 1024
        const val CAMERA_START_TIMEOUT_MS = 12_000L

        fun defaultRunId(): String = "banc-" + SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(Date())
    }
}
