package com.vorqalux.lab

import java.util.Locale

/** Taille demandée : exacte, ou la plus grande taille YUV_420_888 annoncée. */
sealed class SizeRequest {
    data class Exact(val width: Int, val height: Int) : SizeRequest() {
        override fun toString(): String = "${width}x$height"
    }

    object Max : SizeRequest() {
        override fun toString(): String = "max"
    }
}

/** Mise au point demandée. */
sealed class FocusRequest {
    /** AF continu pendant la chauffe, puis déclenchement AF et verrouillage avant l'enregistrement. */
    object AutoLock : FocusRequest() {
        override fun toString(): String = "auto-lock"
    }

    /** AF continu (vidéo) pendant l'enregistrement : déconseillé pour les mesures. */
    object Continuous : FocusRequest() {
        override fun toString(): String = "continuous"
    }

    /** Distance manuelle (dioptries, 0 = infini), AF désactivé. */
    data class Manual(val diopters: Float) : FocusRequest() {
        override fun toString(): String = "manual:" + Json.number(diopters.toDouble())
    }
}

/** Emplacement des jeux de captures (stockage propre à l'application, sans permission). */
enum class StorageKind(val label: String) {
    /** files/captures (interne, lecture par `run-as`). */
    INTERNAL("internal"),

    /** Android/data/com.vorqalux.lab/files/captures (externe propre, lecture par `adb pull`). */
    EXTERNAL("external"),
}

/** Paramètres d'une rafale (ou d'un aperçu), tels que reçus, validés syntaxiquement. */
data class CaptureSpec(
    val setName: String?,
    val cameraId: String?,
    val size: SizeRequest,
    val fps: Int,
    val frames: Int?,
    val seconds: Double?,
    val exposureNs: Long?,
    val iso: Int?,
    val focus: FocusRequest,
    val ois: Boolean,
    val videoStab: Boolean,
    val noiseReduction: String,
    val edge: String,
    val distortion: String,
    val chroma: Boolean,
    val warmupMs: Long,
    val notes: String,
    val preview: Boolean,
    val storage: StorageKind,
    val poolMib: Int?,
    val force: Boolean,
    val overwrite: Boolean,
    val template: String,
    /**
     * Durée d'image imposée (ns, mode manuel seulement) : SENSOR_FRAME_DURATION, période
     * nominale de l'écriture (`dropped_before`) et délai de garde. Permet une cadence non entière
     * (33 400 000 ns = 29,94 i/s pour le balayage de phase RZ-1, RESONANCE.md §6).
     */
    val frameDurationNs: Long? = null,
) {
    /** Cadence effective (i/s) : `1e9 / frame_duration_ns` si imposée, sinon `fps`. */
    fun effectiveFps(): Double = frameDurationNs?.let { 1e9 / it } ?: fps.toDouble()

    /** Durée d'image effective pour un mode résolu. */
    fun frameDurationFor(mode: ResolvedMode): Long = frameDurationNs ?: mode.frameDurationNs

    /** Nombre d'images prévu pour le calcul du budget disque (borne haute). */
    fun plannedFrames(): Int = frames ?: kotlin.math.ceil((seconds ?: 0.0) * effectiveFps()).toInt() + 2

    fun toJson(): JsonObj = JsonObj()
        .put("set", setName)
        .put("camera", cameraId)
        .put("size", size.toString())
        .put("fps", fps)
        .put("frames", frames)
        .put("seconds", seconds)
        .put("exposure_ns", exposureNs)
        .put("iso", iso)
        .put("focus", focus.toString())
        .put("ois", ois)
        .put("vstab", videoStab)
        .put("nr", noiseReduction)
        .put("edge", edge)
        .put("dc", distortion)
        .put("chroma", chroma)
        .put("warmup_ms", warmupMs)
        .put("notes", notes)
        .put("preview", preview)
        .put("storage", storage.label)
        .put("pool_mib", poolMib)
        .put("force", force)
        .put("overwrite", overwrite)
        .put("template", template)
        .put("frame_duration_ns", frameDurationNs)
}

/** Commande reçue par intent (am start) ou diffusion (am broadcast). */
sealed class Command {
    abstract val reqId: String?

    data class Capture(val spec: CaptureSpec, override val reqId: String?) : Command()
    data class Preview(val spec: CaptureSpec, override val reqId: String?) : Command()
    data class Stop(override val reqId: String?) : Command()
    data class Delete(val name: String, override val reqId: String?) : Command()
    data class Probe(override val reqId: String?) : Command()
    data class Status(override val reqId: String?) : Command()
    data class ListSets(override val reqId: String?) : Command()
    data class Config(val capMib: Long?, override val reqId: String?) : Command()

    /** Mesure du débit d'écriture séquentielle du stockage (fichier temporaire supprimé ensuite). */
    data class DiskBench(val mib: Int, val storage: StorageKind, override val reqId: String?) : Command()

    /** Commande refusée à l'analyse (le refus est publié dans l'état, rien n'est exécuté). */
    data class Invalid(val error: String, override val reqId: String?) : Command()
}

/**
 * Analyse des commandes. Les extras sont reçus sous forme de chaînes (quel que soit leur type
 * adb : --es, --ei, --el, --ez, --ef), ce qui rend le pilotage tolérant et testable en JVM.
 */
object CommandParser {
    const val ACTION_PREFIX = "com.vorqalux.lab."
    val SET_NAME = Regex("^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$")

    const val DEFAULT_FRAMES = 90
    const val MAX_FRAMES = 200_000
    const val MAX_SECONDS = 3_600.0
    const val DEFAULT_WARMUP_MS = 1_500L

    /** Modes de NOISE_REDUCTION_MODE (valeurs Camera2). */
    val NR_MODES = mapOf("off" to 0, "fast" to 1, "hq" to 2, "high_quality" to 2, "minimal" to 3, "zsl" to 4)

    /** Modes de EDGE_MODE (valeurs Camera2 : 3 = ZERO_SHUTTER_LAG, pas de MINIMAL). */
    val EDGE_MODES = mapOf("off" to 0, "fast" to 1, "hq" to 2, "high_quality" to 2, "zsl" to 3)

    /** Modes de DISTORTION_CORRECTION_MODE. */
    val DISTORTION = mapOf("off" to 0, "fast" to 1, "hq" to 2, "high_quality" to 2)

    private val KNOWN_KEYS = setOf(
        "cmd", "req_id", "set", "name", "camera", "size", "width", "height", "fps", "frames", "seconds",
        "exposure_ns", "exposure_us", "iso", "focus", "ois", "vstab", "nr", "edge", "dc", "chroma",
        "warmup_ms", "notes", "preview", "storage", "pool_mib", "force", "overwrite", "template", "cap_mib", "mib",
        "frame_duration_ns",
    )

    /**
     * [action] : action de l'intent (« com.vorqalux.lab.CAPTURE ») ou null ; l'extra « cmd » la
     * remplace si présent. Rend null si aucune commande n'est demandée (simple lancement).
     */
    fun parse(action: String?, extras: Map<String, String>): Command? {
        val reqId = extras["req_id"]
        val name = (extras["cmd"] ?: action?.takeIf { it.startsWith(ACTION_PREFIX) }?.removePrefix(ACTION_PREFIX))
            ?.trim()?.uppercase(Locale.ROOT) ?: return null
        val unknown = extras.keys.filter { it !in KNOWN_KEYS && !it.startsWith("android.") }
        if (unknown.isNotEmpty()) return Command.Invalid("extras inconnus : ${unknown.sorted().joinToString()}", reqId)
        return try {
            when (name) {
                "CAPTURE" -> Command.Capture(spec(extras, forCapture = true), reqId)
                "PREVIEW" -> Command.Preview(spec(extras, forCapture = false), reqId)
                "STOP" -> Command.Stop(reqId)
                "DELETE" -> {
                    val n = extras["set"] ?: extras["name"] ?: throw BadCommand("DELETE : extra « set » requis (nom ou « all »)")
                    if (n != "all" && !SET_NAME.matches(n)) throw BadCommand("nom de jeu invalide : « $n »")
                    Command.Delete(n, reqId)
                }
                "PROBE" -> Command.Probe(reqId)
                "STATUS" -> Command.Status(reqId)
                "LIST" -> Command.ListSets(reqId)
                "CONFIG" -> Command.Config(extras["cap_mib"]?.let { long(it, "cap_mib", 64, 1L shl 22) }, reqId)
                "BENCH" -> Command.DiskBench(extras["mib"]?.let { int(it, "mib", 16, 65_536) } ?: 1_024, storage(extras["storage"]), reqId)
                else -> Command.Invalid("commande inconnue : $name", reqId)
            }
        } catch (e: BadCommand) {
            Command.Invalid(e.message ?: "commande invalide", reqId)
        }
    }

    class BadCommand(msg: String) : Exception(msg)

    private fun spec(x: Map<String, String>, forCapture: Boolean): CaptureSpec {
        val setName = x["set"]?.also { if (!SET_NAME.matches(it)) throw BadCommand("nom de jeu invalide : « $it » (attendu ${SET_NAME.pattern})") }
        val size = parseSize(x)
        val fps = x["fps"]?.let { int(it, "fps", 1, 240) } ?: 30
        val frames = x["frames"]?.let { int(it, "frames", 1, MAX_FRAMES) }
        val seconds = x["seconds"]?.let { double(it, "seconds", 0.05, MAX_SECONDS) }
        if (frames != null && seconds != null) throw BadCommand("frames et seconds sont exclusifs")
        val exposureNs = when {
            x["exposure_ns"] != null && x["exposure_us"] != null -> throw BadCommand("exposure_ns et exposure_us sont exclusifs")
            x["exposure_ns"] != null -> long(x["exposure_ns"]!!, "exposure_ns", 1_000, 10_000_000_000)
            x["exposure_us"] != null -> long(x["exposure_us"]!!, "exposure_us", 1, 10_000_000) * 1_000
            else -> null
        }
        val iso = x["iso"]?.let { int(it, "iso", 1, 1_000_000) }
        val frameDurationNs = x["frame_duration_ns"]?.let { long(it, "frame_duration_ns", 1_000_000, 1_000_000_000) }
        if (frameDurationNs != null && exposureNs == null && iso == null) {
            throw BadCommand("frame_duration_ns exige le mode manuel (exposure_ns ou iso)")
        }
        if (frameDurationNs != null && exposureNs != null && exposureNs > frameDurationNs) {
            throw BadCommand("exposure_ns $exposureNs > frame_duration_ns $frameDurationNs")
        }
        val focus = parseFocus(x["focus"])
        val nr = choice(x["nr"] ?: "off", "nr", NR_MODES.keys)
        val edge = choice(x["edge"] ?: "off", "edge", EDGE_MODES.keys)
        val dc = choice(x["dc"] ?: "off", "dc", DISTORTION.keys)
        val storage = storage(x["storage"])
        val template = choice(x["template"] ?: "record", "template", setOf("record", "preview", "manual"))
        return CaptureSpec(
            setName = setName,
            cameraId = x["camera"],
            size = size,
            fps = fps,
            frames = if (forCapture && frames == null && seconds == null) DEFAULT_FRAMES else frames,
            seconds = seconds,
            exposureNs = exposureNs,
            iso = iso,
            focus = focus,
            ois = bool(x["ois"], "ois", false),
            videoStab = bool(x["vstab"], "vstab", false),
            noiseReduction = nr,
            edge = edge,
            distortion = dc,
            chroma = bool(x["chroma"], "chroma", false),
            warmupMs = x["warmup_ms"]?.let { long(it, "warmup_ms", 0, 60_000) } ?: DEFAULT_WARMUP_MS,
            notes = x["notes"] ?: "",
            preview = bool(x["preview"], "preview", true),
            storage = storage,
            poolMib = x["pool_mib"]?.let { int(it, "pool_mib", 16, 4_096) },
            force = bool(x["force"], "force", false),
            overwrite = bool(x["overwrite"], "overwrite", false),
            template = template,
            frameDurationNs = frameDurationNs,
        )
    }

    private fun storage(v: String?): StorageKind = when (v?.lowercase(Locale.ROOT) ?: "internal") {
        "internal", "interne" -> StorageKind.INTERNAL
        "external", "externe" -> StorageKind.EXTERNAL
        else -> throw BadCommand("storage : internal ou external")
    }

    fun parseSize(x: Map<String, String>): SizeRequest {
        val s = x["size"]
        val w = x["width"]
        val h = x["height"]
        if (s != null && (w != null || h != null)) throw BadCommand("size et width/height sont exclusifs")
        if (s != null) {
            val t = s.trim().lowercase(Locale.ROOT)
            if (t == "max") return SizeRequest.Max
            val m = Regex("^(\\d{2,5})[x×*](\\d{2,5})$").find(t) ?: throw BadCommand("size : « LxH » ou « max » (vu « $s »)")
            return SizeRequest.Exact(m.groupValues[1].toInt(), m.groupValues[2].toInt())
        }
        if (w != null || h != null) {
            if (w == null || h == null) throw BadCommand("width et height vont ensemble")
            return SizeRequest.Exact(int(w, "width", 16, 20_000), int(h, "height", 16, 20_000))
        }
        return SizeRequest.Exact(1920, 1080)
    }

    fun parseFocus(f: String?): FocusRequest {
        val t = f?.trim()?.lowercase(Locale.ROOT) ?: return FocusRequest.AutoLock
        return when (t) {
            "auto", "auto-lock", "lock" -> FocusRequest.AutoLock
            "continuous", "continu" -> FocusRequest.Continuous
            "infinity", "infini", "inf" -> FocusRequest.Manual(0f)
            else -> {
                val d = t.removePrefix("manual:").toFloatOrNull()
                    ?: throw BadCommand("focus : auto, continuous, infinity ou distance en dioptries (vu « $f »)")
                if (d < 0f || d > 100f || d.isNaN()) throw BadCommand("focus : dioptries hors de [0, 100]")
                FocusRequest.Manual(d)
            }
        }
    }

    private fun choice(v: String, key: String, allowed: Set<String>): String {
        val t = v.trim().lowercase(Locale.ROOT)
        if (t !in allowed) throw BadCommand("$key : ${allowed.sorted().joinToString("|")} (vu « $v »)")
        return t
    }

    fun bool(v: String?, key: String, default: Boolean): Boolean = when (v?.trim()?.lowercase(Locale.ROOT)) {
        null -> default
        "1", "true", "on", "yes", "oui" -> true
        "0", "false", "off", "no", "non" -> false
        else -> throw BadCommand("$key : booléen attendu (vu « $v »)")
    }

    private fun int(v: String, key: String, min: Int, max: Int): Int {
        val n = v.trim().toIntOrNull() ?: throw BadCommand("$key : entier attendu (vu « $v »)")
        if (n < min || n > max) throw BadCommand("$key : hors de [$min, $max] (vu $n)")
        return n
    }

    private fun long(v: String, key: String, min: Long, max: Long): Long {
        val n = v.trim().toLongOrNull() ?: throw BadCommand("$key : entier attendu (vu « $v »)")
        if (n < min || n > max) throw BadCommand("$key : hors de [$min, $max] (vu $n)")
        return n
    }

    private fun double(v: String, key: String, min: Double, max: Double): Double {
        val n = v.trim().replace(',', '.').toDoubleOrNull() ?: throw BadCommand("$key : nombre attendu (vu « $v »)")
        if (n.isNaN() || n < min || n > max) throw BadCommand("$key : hors de [$min, $max] (vu $n)")
        return n
    }
}
