package com.vorqalux.receiver.bench

import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.Snapshot
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

/*
 * Banc de rejeu embarqué (CONSTRUCTION DE DÉBOGAGE SEULEMENT : ce dossier src/debug n'existe pas
 * dans l'APK de publication). Logique pure : extras de l'intention, format `vqlab-capture-1`,
 * calendrier de rejeu. Testée en JVM (src/testDebug).
 */

/** Paramètres d'un banc, lus dans les extras de l'intention (`am start … --es vq_rejeu …`). */
data class BenchArgs(
    /** `vq_preparer` : crée seulement les dossiers du banc (avant `adb push`) puis s'arrête. */
    val prepareOnly: Boolean = false,
    /** `vq_rejeu` : nom du jeu sous `vq-bench/jeux/` (pas de chemin). */
    val set: String? = null,
    /** `vq_secondes` : durée du rejeu (horloge du rejeu) ; 0 = un seul passage du jeu. */
    val seconds: Int = 0,
    /** `vq_vitesse` : facteur de cadence (1,0 = horodatages capteur) ; 0 = sans cadence (libre). */
    val speed: Double = 1.0,
    /** `vq_camera` : caméra 4K en marche pendant le rejeu (images jetées). */
    val camera: Boolean = false,
    /** `vq_config` : JSON fusionné dans la configuration native (ex. épinglage). */
    val configJson: String? = null,
    /** `vq_id` : nom du dossier de sortie (sinon `banc-<date>`). */
    val runId: String? = null,
    /** `vq_strict` : file d'entrée de 64, dégradation coupée (identité du décodage, sans cadence). */
    val strict: Boolean = false,
    /** `vq_empreinte` : empreintes SHA-256 du décodage (défaut : vrai en rejeu, faux en réel). */
    val fingerprint: Boolean = true,
    /**
     * `vq_reel` : ESSAI RÉEL devant l'écran émetteur : les images de la caméra 4K sont soumises à
     * la session (aucun rejeu) pendant [seconds] au plus, arrêt dès le fichier vérifié.
     */
    val live: Boolean = false,
) {
    /** Le jeu peut être rejoué plusieurs fois (durée demandée). */
    val looping: Boolean get() = !live && seconds > 0
}

object BenchArgsParser {
    val KEYS = setOf(
        "vq_preparer", "vq_rejeu", "vq_secondes", "vq_vitesse", "vq_camera", "vq_config", "vq_id", "vq_strict", "vq_empreinte",
        "vq_reel",
    )
    private val NAME = Regex("^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$")

    /** Les clés hors `vq_*` sont ignorées (le système peut en ajouter) ; un `vq_*` inconnu est refusé. */
    fun parse(extras: Map<String, Any?>): BenchArgs {
        val unknown = extras.keys.filter { it.startsWith("vq_") && it !in KEYS }
        require(unknown.isEmpty()) { "extras inconnus : ${unknown.sorted().joinToString(", ")} (attendus : ${KEYS.sorted().joinToString(", ")})" }
        val prepare = bool(extras, "vq_preparer") ?: false
        val live = bool(extras, "vq_reel") ?: false
        val set = (extras["vq_rejeu"] as? String)?.trim()?.takeIf { it.isNotEmpty() }
        val id = (extras["vq_id"] as? String)?.trim()?.takeIf { it.isNotEmpty() }
        if (!prepare && !live) {
            require(set != null) { "vq_rejeu (nom du jeu sous vq-bench/jeux/) est exigé" }
        }
        require(!(live && set != null)) { "vq_reel et vq_rejeu s'excluent (essai réel ou rejeu)" }
        set?.let { require(NAME.matches(it)) { "vq_rejeu « $it » : nom simple attendu [A-Za-z0-9._-], sans chemin" } }
        id?.let { require(NAME.matches(it)) { "vq_id « $it » : nom simple attendu [A-Za-z0-9._-]" } }
        val seconds = number(extras, "vq_secondes")?.let {
            require(it in 0.0..86_400.0 && it == Math.floor(it)) { "vq_secondes : entier de 0 à 86 400" }
            it.toInt()
        } ?: 0
        val speed = number(extras, "vq_vitesse")?.let {
            require(it == 0.0 || it in 0.05..8.0) { "vq_vitesse : 0 (libre) ou de 0,05 à 8" }
            it
        } ?: 1.0
        val config = (extras["vq_config"] as? String)?.takeIf { it.isNotBlank() }
        if (config != null) {
            val e = try {
                Snapshot.json.parseToJsonElement(config)
            } catch (x: Exception) {
                throw IllegalArgumentException("vq_config : JSON invalide (${x.message})")
            }
            require(e is JsonObject) { "vq_config : objet JSON attendu" }
        }
        if (live) require(seconds > 0) { "vq_reel exige vq_secondes > 0 (durée maximale de l'essai)" }
        return BenchArgs(
            prepareOnly = prepare,
            set = set,
            seconds = seconds,
            speed = speed,
            camera = live || (bool(extras, "vq_camera") ?: false),
            configJson = config,
            runId = id,
            strict = bool(extras, "vq_strict") ?: false,
            fingerprint = bool(extras, "vq_empreinte") ?: !live,
            live = live,
        )
    }

    private fun bool(m: Map<String, Any?>, k: String): Boolean? = when (val v = m[k]) {
        null -> null
        is Boolean -> v
        is String -> when (v.lowercase()) {
            "true", "1", "oui", "yes" -> true
            "false", "0", "non", "no" -> false
            else -> throw IllegalArgumentException("$k : booléen attendu (« $v »)")
        }
        else -> throw IllegalArgumentException("$k : booléen attendu")
    }

    private fun number(m: Map<String, Any?>, k: String): Double? = when (val v = m[k]) {
        null -> null
        is Number -> v.toDouble().also { require(it.isFinite()) { "$k : nombre fini attendu" } }
        is String -> v.replace(',', '.').toDoubleOrNull()?.takeIf { it.isFinite() } ?: throw IllegalArgumentException("$k : nombre attendu (« $v »)")
        else -> throw IllegalArgumentException("$k : nombre attendu")
    }

    /**
     * Configuration native du banc : consentement `first` (aucun écran), empreintes, recul toléré
     * de 4 si le jeu est rejoué en boucle (sinon les tours suivants seraient pris pour des
     * observations en retard : rapport FF1_L8_android § 8.4), réglages stricts éventuels, puis
     * fusion de `vq_config` (qui l'emporte).
     */
    fun nativeConfig(a: BenchArgs, diskBudgetBytes: Long?): JsonObject {
        val base = FastConfig(
            accept = FastConfig.ACCEPT_FIRST,
            fingerprint = a.fingerprint,
            backTolerance = if (a.looping) 4 else null,
            inputQueue = if (a.strict) 64 else null,
            degrade = if (a.strict) false else null,
            diskBudgetBytes = diskBudgetBytes,
        ).toJsonObject()
        return FastConfig.merge(base, a.configJson)
    }
}

/** `meta.json` du format `vqlab-capture-1` (champs utiles au rejeu). */
data class CaptureMeta(val width: Int, val height: Int, val frameCount: Long, val fpsTarget: Double?)

/** Une ligne de `frames.jsonl`. */
data class FrameRecord(val index: Long, val timestampNs: Long?, val lumaOffset: Long, val droppedBefore: Long?)

object CaptureSetFormat {
    const val FORMAT = "vqlab-capture-1"

    fun parseMeta(text: String): CaptureMeta {
        val o = Snapshot.json.parseToJsonElement(text).jsonObject
        val fmt = o["format"]?.jsonPrimitive?.contentOrNull
        require(fmt == FORMAT) { "meta.json : format « $fmt », attendu $FORMAT" }
        val w = o["width"]?.jsonPrimitive?.longOrNull ?: throw IllegalArgumentException("meta.json : width absent")
        val h = o["height"]?.jsonPrimitive?.longOrNull ?: throw IllegalArgumentException("meta.json : height absent")
        require(w in 2..16384 && h in 2..16384) { "meta.json : dimensions $w × $h hors de 2..16384" }
        val n = o["frame_count"]?.jsonPrimitive?.longOrNull ?: throw IllegalArgumentException("meta.json : frame_count absent")
        return CaptureMeta(w.toInt(), h.toInt(), n, o["fps_target"]?.jsonPrimitive?.doubleOrNull)
    }

    /** Lignes de `frames.jsonl` ; une ligne vide est ignorée, une ligne invalide est une erreur. */
    fun parseFrames(lines: Sequence<String>): List<FrameRecord> {
        val out = mutableListOf<FrameRecord>()
        var rank = 0L
        for (raw in lines) {
            val l = raw.trim()
            if (l.isEmpty()) continue
            val o = try {
                Snapshot.json.parseToJsonElement(l).jsonObject
            } catch (e: Exception) {
                throw IllegalArgumentException("frames.jsonl ligne ${rank + 1} : JSON invalide")
            }
            fun long(k: String): Long? = (o[k] as? JsonPrimitive)?.longOrNull
            val off = long("luma_offset") ?: throw IllegalArgumentException("frames.jsonl ligne ${rank + 1} : luma_offset absent")
            out += FrameRecord(long("index") ?: rank, long("sensor_timestamp_ns"), off, long("dropped_before"))
            rank++
        }
        return out
    }

    /** Problèmes de cohérence (vide = jeu exploitable). */
    fun check(meta: CaptureMeta, frames: List<FrameRecord>, lumaBytes: Long): List<String> {
        val out = mutableListOf<String>()
        val plane = meta.width.toLong() * meta.height
        if (frames.isEmpty()) out += "aucune image dans frames.jsonl"
        if (frames.size.toLong() != meta.frameCount) out += "frames.jsonl : ${frames.size} lignes pour frame_count ${meta.frameCount}"
        for (f in frames) {
            if (f.lumaOffset < 0 || f.lumaOffset + plane > lumaBytes) {
                out += "image ${f.index} : luma_offset ${f.lumaOffset} hors de luma.raw ($lumaBytes octets)"
                break
            }
        }
        for (i in 1 until frames.size) {
            if (frames[i].index <= frames[i - 1].index) {
                out += "index non croissants (${frames[i - 1].index} puis ${frames[i].index})"
                break
            }
        }
        return out
    }
}

/**
 * Calendrier de rejeu (mêmes définitions que `vq_ffi_fast_replay` sur PC) : horodatage d'une image
 * = `sensor_timestamp_ns` (sinon rang × période) ; au tour k, numéro d'image + k × (étendue des
 * index) et horodatage + k × (durée du jeu + une période) ; échéance = début + (horodatage −
 * premier horodatage) ÷ vitesse.
 */
class ReplaySchedule(private val frames: List<FrameRecord>, fpsTarget: Double?) {
    val periodNs: Long = fpsTarget?.takeIf { it > 0.1 && it < 1000.0 }?.let { (1e9 / it).toLong() } ?: 33_333_333L

    init {
        require(frames.isNotEmpty()) { "jeu vide" }
    }

    private fun ts(i: Int): Long = frames[i].timestampNs ?: (i * periodNs)

    /** Étendue des index d'un tour. */
    val spanIndex: Long = frames.last().index - frames.first().index + 1

    /** Durée d'un tour (ns, horloge capteur), période de jointure comprise. */
    val spanNs: Long = ts(frames.size - 1) - ts(0) + periodNs

    fun frameNumber(loop: Int, i: Int): Long = frames[i].index + loop.toLong() * spanIndex

    fun timestampNs(loop: Int, i: Int): Long = ts(i) + loop.toLong() * spanNs

    /** Instant relatif (ns, horloge du rejeu) de l'image ; vitesse 0 = libre (0). */
    fun dueNs(loop: Int, i: Int, speed: Double): Long =
        if (speed <= 0.0) 0L else ((timestampNs(loop, i) - ts(0)) / speed).toLong()

    /** Images perdues déclarées (0 si absent). */
    fun droppedBefore(i: Int): Int = (frames[i].droppedBefore ?: 0L).coerceIn(0L, Int.MAX_VALUE.toLong()).toInt()

    /**
     * Le tour `loop` doit-il commencer ? Un seul passage si [seconds] = 0 ; sinon on enchaîne
     * tant que l'horloge du rejeu (cadencée : échéance du début du tour ; libre : temps écoulé)
     * n'a pas atteint [seconds].
     */
    fun shouldStartLoop(loop: Int, seconds: Int, speed: Double, elapsedNs: Long): Boolean {
        if (loop == 0) return true
        if (seconds <= 0) return false
        val clock = if (speed > 0.0) dueNs(loop, 0, speed) else elapsedNs
        return clock < seconds * 1_000_000_000L
    }
}

/** Petites aides de lecture de JSON pour le rapport. */
internal fun JsonObject.bool(k: String): Boolean? = (this[k] as? JsonPrimitive)?.booleanOrNull
