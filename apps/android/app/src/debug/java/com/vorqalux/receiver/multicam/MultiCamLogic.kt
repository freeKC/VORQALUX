package com.vorqalux.receiver.multicam

import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.multi.CaptureSpec
import com.vorqalux.receiver.camera.multi.ManualExposure
import com.vorqalux.receiver.camera.multi.MultiCapturePlanner
import com.vorqalux.receiver.camera.multi.RequestTemplate
import com.vorqalux.receiver.camera.multi.SensorSelection
import com.vorqalux.receiver.camera.multi.SourceGate
import com.vorqalux.receiver.camera.multi.StreamFormat
import com.vorqalux.receiver.camera.multi.UseCaseOption
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.util.concurrent.atomic.AtomicIntegerArray

/*
 * Activité d'essai multicapteur (CONSTRUCTION DE DÉBOGAGE SEULEMENT) : logique pure, testée en
 * JVM (src/testDebug) : extras de l'intention, calendrier d'injection de pannes.
 */

/** Cible d'une panne injectée côté application (aucune panne matérielle provoquée). */
sealed interface FaultTarget {
    /** Toutes les sources : leurs images sont fermées sans être vues (simule un HAL figé). */
    data object All : FaultTarget

    /** Une source : ses images sont fermées sans être vues (simule un flux figé). */
    data class Source(val index: Int) : FaultTarget

    /** Le puits refuse toutes les images (simule un décodeur saturé) : pas de redémarrage attendu. */
    data object Sink : FaultTarget
}

/** Panne à [startS] secondes du début, pendant [durationS] (null : jusqu'au redémarrage suivant, ou toujours si persistante). */
data class FaultSpec(val target: FaultTarget, val startS: Double, val durationS: Double?) {
    val label: String
        get() = when (target) {
            FaultTarget.All -> "toutes"
            FaultTarget.Sink -> "puits"
            is FaultTarget.Source -> "source${target.index}"
        } + "@" + fmt(startS) + (durationS?.let { "+" + fmt(it) } ?: "")

    private fun fmt(v: Double): String = if (v == Math.floor(v)) v.toLong().toString() else v.toString()
}

/** Pause volontaire de [durationS] à [startS]. */
data class PauseSpec(val startS: Double, val durationS: Double)

/** Paramètres de l'essai, lus dans les extras (`am start … --es vq_capteurs 0,1,2 …`). */
data class MultiCamArgs(
    /** `vq_decouverte` : découverte seule (aucune caméra ouverte). */
    val discoveryOnly: Boolean = false,
    val spec: CaptureSpec = CaptureSpec(),
    /** `vq_secondes` : durée de l'essai. */
    val seconds: Int = 60,
    /** `vq_seuil_ms` : seuil du chien de garde. */
    val stallMs: Long = 3_000,
    /** `vq_panne` : pannes injectées. */
    val faults: List<FaultSpec> = emptyList(),
    /** `vq_panne_persistante` : la panne d'une source survit aux redémarrages (éprouve le repli). */
    val persistentFaults: Boolean = false,
    /** `vq_pause` : pause volontaire. */
    val pause: PauseSpec? = null,
    /** `vq_id` : dossier de sortie. */
    val runId: String? = null,
    /** `vq_decodage` : images remises à la session rapide native multi-sources (null : statistiques seules). */
    val decode: DecodeArgs? = null,
    /** `vq_apercu` : vignettes de visée tirées des images déjà capturées (aucun flux en plus). */
    val preview: Boolean = true,
    /** `vq_apercu visee` : vignette de la seule source de visée (coût égal d'une configuration à l'autre). */
    val previewAimOnly: Boolean = false,
    /** `vq_rotation` : rotation ajoutée aux vignettes (0, 90, 180, 270) si l'image n'est pas droite. */
    val previewRotation: Int = 0,
    /** `vq_libelle` : nom de la configuration affiché en grand avant le départ (campagnes). */
    val label: String? = null,
    /** `vq_brut` : enregistrement brut du plan Y d'une source (null : aucun). */
    val raw: RawArgs? = null,
) {
    fun toJson(): JsonObject = buildJsonObject {
        put("vq_decouverte", discoveryOnly)
        put("vq_capteurs", when (val s = spec.selection) {
            SensorSelection.All -> "tous"
            SensorSelection.Native -> "natif"
            is SensorSelection.Sensors -> s.indices.joinToString(",")
        })
        put("vq_tailles", spec.sizes.joinToString(",") { "${it.width}x${it.height}" })
        put("vq_formats", spec.formats.joinToString(",") { it.label })
        put("vq_uc", when (val u = spec.useCases) {
            UseCaseOption.None -> "aucun"
            UseCaseOption.Distinct -> "distincts"
            is UseCaseOption.Explicit -> u.values.joinToString(",")
        })
        put("vq_fps", spec.fps)
        put("vq_gabarit", spec.template.label)
        put("vq_reglages", if (spec.manual == null) "auto" else "manuel")
        spec.manual?.let {
            put("vq_pose_us", it.exposureNs / 1000)
            put("vq_iso", it.iso)
        }
        put("vq_groupe", spec.groupId)
        put("vq_secondes", seconds)
        put("vq_seuil_ms", stallMs)
        put("vq_panne", buildJsonArray { faults.forEach { add(JsonPrimitive(it.label)) } })
        put("vq_panne_persistante", persistentFaults)
        put("vq_pause", pause?.let { "${it.startS}+${it.durationS}" })
        put("vq_id", runId)
        put("vq_decodage", decode != null)
        put("vq_apercu", if (!preview) "false" else if (previewAimOnly) "visee" else "true")
        put("vq_rotation", previewRotation)
        put("vq_libelle", label)
        put("vq_brut", raw != null)
        raw?.let { r ->
            put("vq_brut_s", r.seconds)
            put("vq_brut_source", r.source)
        }
        decode?.let { d ->
            put("vq_empreinte_attendue", d.expectedSha256)
            put("vq_fils", "${d.shape.front},${d.shape.ldpc}")
            put("vq_budget_fils", d.threadBudget)
            put("vq_egaliseur", d.equalizer)
            put("vq_config", d.configJson)
            put("vq_arret_fichier", d.stopOnFile)
            put("vq_trace_native", d.nativeTrace)
            put("vq_visee_s", d.aimSeconds)
            put("vq_visee_source", d.aimSource)
            put("vq_visee_max_s", d.aimMaxSeconds)
            put("vq_bip", d.beep)
            put("vq_horodatage", if (d.sensorTimestamps) "physique" else "image")
            put("vq_comparaison", d.comparison)
        }
    }
}

object MultiCamArgsParser {
    val KEYS = setOf(
        "vq_decouverte", "vq_capteurs", "vq_tailles", "vq_formats", "vq_uc", "vq_fps", "vq_gabarit", "vq_reglages",
        "vq_pose_us", "vq_iso", "vq_groupe", "vq_secondes", "vq_seuil_ms", "vq_panne", "vq_panne_persistante", "vq_pause", "vq_id",
        "vq_decodage", "vq_empreinte_attendue", "vq_fils", "vq_budget_fils", "vq_egaliseur", "vq_config", "vq_arret_fichier",
        "vq_trace_native", "vq_risque_redemarrage", "vq_apercu", "vq_rotation",
        "vq_visee_s", "vq_visee_source", "vq_visee_max_s", "vq_bip", "vq_horodatage", "vq_libelle",
        "vq_brut", "vq_brut_s", "vq_brut_source", "vq_comparaison",
    )

    /**
     * Incident du 2026-12-09 (S24+) : flux PRIVATE vers ImageReader mêlés à un flux YUV (essai
     * « mixte ») = REDÉMARRAGE DU TÉLÉPHONE (WATCHDOG RESET, pilote du capteur en erreur NDONE) ; use
     * cases distincts imposés (« trio-uc ») = téléobjectif muet, 4 redémarrages de la caméra puis
     * repli. Ces configurations ne se lancent que sur `vq_risque_redemarrage true`.
     */
    const val RISK_MESSAGE = "format PRIVATE par ImageReader et stream use cases imposés refusés par défaut : le 2026-12-09, " +
        "« mixte » (prive,yuv,prive) a fait REDÉMARRER LE TÉLÉPHONE (WATCHDOG RESET) et « trio-uc » a rendu un capteur muet ; " +
        "à n'employer que délibérément, avec vq_risque_redemarrage true"
    private val SHA = Regex("^[0-9a-f]{64}$")

    /** Clés de nativeFastCreate que vq_config ne peut pas écraser (contrôles et rapport faussés sinon). */
    val RESERVED_CONFIG_KEYS = setOf("front_threads", "ldpc_threads", "max_pipeline_threads", "accept", "expect_sha256", "neighbor_eq")

    /** Taille par défaut quand on décode (16:9 comme l'écran émetteur ; le décodage FF1 n'a été validé qu'en 3840 × 2160). */
    val DECODE_DEFAULT_SIZE = com.vorqalux.receiver.camera.Size2(1920, 1080)

    /** Réglages de caméra par défaut du décodage : ceux du mode rapide FF1 (pose 8 ms, ISO 110, gabarit vidéo). */
    val DECODE_DEFAULT_MANUAL = ManualExposure(8_000_000L, 110)
    private val NAME = Regex("^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$")
    private val LABEL = Regex("^[A-Za-z0-9][A-Za-z0-9._+-]{0,47}$")
    private const val PREVIEW_ALL = 1
    private const val PREVIEW_NONE = 0
    private const val PREVIEW_AIM = 2
    private val SIZE = Regex("^(\\d{2,5})[x×X](\\d{2,5})$")
    private val FAULT = Regex("^(toutes|puits|s(?:ource)?(\\d))@(\\d+(?:[.,]\\d+)?)(?:\\+(\\d+(?:[.,]\\d+)?))?$")
    private val PAUSE = Regex("^(\\d+(?:[.,]\\d+)?)\\+(\\d+(?:[.,]\\d+)?)$")

    /** Durée par défaut d'une panne du puits (s). */
    const val SINK_FAULT_DEFAULT_S = 10.0

    /** Les clés hors `vq_*` sont ignorées (le système peut en ajouter) ; un `vq_*` inconnu est refusé. */
    fun parse(extras: Map<String, Any?>): MultiCamArgs {
        val unknown = extras.keys.filter { it.startsWith("vq_") && it !in KEYS }
        require(unknown.isEmpty()) { "extras inconnus : ${unknown.sorted().joinToString(", ")} (attendus : ${KEYS.sorted().joinToString(", ")})" }
        val id = str(extras, "vq_id")?.also { require(NAME.matches(it)) { "vq_id « $it » : nom simple attendu [A-Za-z0-9._-]" } }
        val selection = selection(str(extras, "vq_capteurs"))
        val decoding = bool(extras, "vq_decodage") ?: false
        val decodeKeys = listOf(
            "vq_empreinte_attendue", "vq_fils", "vq_budget_fils", "vq_egaliseur", "vq_config", "vq_arret_fichier", "vq_trace_native",
            "vq_visee_s", "vq_visee_source", "vq_visee_max_s", "vq_bip", "vq_horodatage", "vq_comparaison",
        )
        if (!decoding) require(decodeKeys.none { extras[it] != null }) { "${decodeKeys.filter { extras[it] != null }} exigent vq_decodage true" }
        val sizes = str(extras, "vq_tailles")?.let { s -> s.split(',').map { size(it.trim()) } }
            ?: listOf(if (decoding) DECODE_DEFAULT_SIZE else MultiCapturePlanner.DEFAULT_SIZE)
        val formats = str(extras, "vq_formats")?.let { s -> s.split(',').map { format(it.trim()) } } ?: listOf(StreamFormat.YUV)
        val uc = useCases(str(extras, "vq_uc"))
        val risky = StreamFormat.PRIVATE in formats || uc != UseCaseOption.None
        require(!risky || bool(extras, "vq_risque_redemarrage") == true) { RISK_MESSAGE }
        val fps = int(extras, "vq_fps", 1, 240) ?: 30
        val template = when (val t = str(extras, "vq_gabarit")?.lowercase()) {
            null -> if (decoding) RequestTemplate.RECORD else RequestTemplate.PREVIEW
            "apercu", "aperçu", "preview" -> RequestTemplate.PREVIEW
            "video", "vidéo", "record" -> RequestTemplate.RECORD
            else -> throw IllegalArgumentException("vq_gabarit « $t » : apercu ou video")
        }
        val manual = when (val r = str(extras, "vq_reglages")?.lowercase()) {
            null -> if (decoding) {
                ManualExposure(
                    exposureNs = (int(extras, "vq_pose_us", 50, 1_000_000)?.toLong()?.times(1_000L)) ?: DECODE_DEFAULT_MANUAL.exposureNs,
                    iso = int(extras, "vq_iso", 10, 20_000) ?: DECODE_DEFAULT_MANUAL.iso,
                )
            } else {
                null
            }
            "auto" -> null
            "manuel" -> ManualExposure(
                exposureNs = (int(extras, "vq_pose_us", 50, 1_000_000) ?: 8_000).toLong() * 1_000L,
                iso = int(extras, "vq_iso", 10, 20_000) ?: 110,
            )
            else -> throw IllegalArgumentException("vq_reglages « $r » : auto ou manuel")
        }
        if (manual == null) require(extras["vq_pose_us"] == null && extras["vq_iso"] == null) { "vq_pose_us et vq_iso exigent vq_reglages manuel" }
        val group = str(extras, "vq_groupe")?.also { require(NAME.matches(it)) { "vq_groupe « $it » : identifiant simple attendu" } }
        val seconds = int(extras, "vq_secondes", 1, 86_400) ?: 60
        val stall = (int(extras, "vq_seuil_ms", 500, 60_000) ?: 3_000).toLong()
        val faults = str(extras, "vq_panne")?.let { faults(it) } ?: emptyList()
        val preview = when (val v = extras["vq_apercu"]) {
            null -> PREVIEW_ALL
            is String -> when (v.trim().lowercase()) {
                "true", "1", "oui", "yes", "toutes" -> PREVIEW_ALL
                "false", "0", "non", "no" -> PREVIEW_NONE
                "visee", "visée" -> PREVIEW_AIM
                else -> throw IllegalArgumentException("vq_apercu « $v » : true, false ou visee")
            }
            else -> if (bool(extras, "vq_apercu") == true) PREVIEW_ALL else PREVIEW_NONE
        }
        val pause = str(extras, "vq_pause")?.let { p ->
            val m = PAUSE.matchEntire(p.trim()) ?: throw IllegalArgumentException("vq_pause « $p » : DÉBUT+DURÉE en secondes (ex. 15+5)")
            PauseSpec(num(m.groupValues[1]), num(m.groupValues[2])).also { require(it.durationS > 0) { "vq_pause : durée > 0" } }
        }
        return MultiCamArgs(
            discoveryOnly = bool(extras, "vq_decouverte") ?: false,
            spec = CaptureSpec(selection, sizes, formats, uc, fps, template, manual, group),
            seconds = seconds,
            stallMs = stall,
            faults = faults,
            persistentFaults = bool(extras, "vq_panne_persistante") ?: false,
            pause = pause,
            runId = id,
            decode = if (decoding) decodeArgs(extras) else null,
            preview = preview != PREVIEW_NONE,
            previewAimOnly = preview == PREVIEW_AIM,
            label = str(extras, "vq_libelle")?.also { require(LABEL.matches(it)) { "vq_libelle « $it » : [A-Za-z0-9._+-], 48 caractères au plus" } },
            raw = if (bool(extras, "vq_brut") == true) {
                RawArgs(
                    seconds = int(extras, "vq_brut_s", 1, RawArgs.MAX_SECONDS) ?: RawArgs.DEFAULT_SECONDS,
                    source = int(extras, "vq_brut_source", 0, 7),
                )
            } else {
                require(extras["vq_brut_s"] == null && extras["vq_brut_source"] == null) { "vq_brut_s et vq_brut_source exigent vq_brut true" }
                null
            },
            previewRotation = (int(extras, "vq_rotation", 0, 270) ?: 0).also {
                require(it % 90 == 0) { "vq_rotation : 0, 90, 180 ou 270" }
            },
        )
    }

    private fun decodeArgs(extras: Map<String, Any?>): DecodeArgs {
        val sha = str(extras, "vq_empreinte_attendue")?.lowercase()?.also {
            require(SHA.matches(it)) { "vq_empreinte_attendue : 64 chiffres hexadécimaux" }
        }
        val shape = str(extras, "vq_fils")?.let { f ->
            val p = f.split(',').map { it.trim().toIntOrNull() }
            require(p.size == 2 && p.all { it != null && it in 1..8 }) { "vq_fils « $f » : FRONT,LDPC de 1 à 8 (ex. 2,2)" }
            com.vorqalux.receiver.engine.PipelineShape(p[0]!!, p[1]!!)
        } ?: com.vorqalux.receiver.engine.PipelineShape()
        val config = str(extras, "vq_config")?.also { c ->
            val e = try {
                com.vorqalux.receiver.core.Snapshot.json.parseToJsonElement(c)
            } catch (x: Exception) {
                throw IllegalArgumentException("vq_config : JSON invalide (${x.message})")
            }
            require(e is JsonObject) { "vq_config : objet JSON attendu" }
            val reserved = e.keys.filter { it in RESERVED_CONFIG_KEYS }
            require(reserved.isEmpty()) {
                "vq_config : $reserved réglés par l'essai lui-même (vq_fils, vq_budget_fils, vq_empreinte_attendue, vq_egaliseur, consentement) : refusés"
            }
        }
        return DecodeArgs(
            expectedSha256 = sha,
            shape = shape,
            threadBudget = int(extras, "vq_budget_fils", 3, 64) ?: 16,
            equalizer = bool(extras, "vq_egaliseur") ?: false,
            configJson = config,
            stopOnFile = bool(extras, "vq_arret_fichier") ?: true,
            nativeTrace = bool(extras, "vq_trace_native") ?: true,
            aimSeconds = int(extras, "vq_visee_s", 0, 30) ?: DecodeArgs.DEFAULT_AIM_S,
            aimSource = int(extras, "vq_visee_source", 0, 7),
            aimMaxSeconds = int(extras, "vq_visee_max_s", 5, 3_600) ?: DecodeArgs.DEFAULT_AIM_MAX_S,
            beep = bool(extras, "vq_bip") ?: true,
            sensorTimestamps = when (val h = str(extras, "vq_horodatage")?.lowercase()) {
                "physique" -> true
                null, "image", "logique" -> false
                else -> throw IllegalArgumentException("vq_horodatage « $h » : physique ou image")
            },
            comparison = bool(extras, "vq_comparaison") ?: false,
        ).also { d ->
            // Comparaison : protocole de visée obligatoire (session de mesure neuve à l'origine) et
            // aucune charge d'écriture propre à certains essais.
            require(!d.comparison || d.aimSeconds > 0) { "vq_comparaison exige le protocole de visée (vq_visee_s > 0)" }
            require(!d.comparison || bool(extras, "vq_brut") != true) {
                "vq_comparaison : vq_brut refusé (l'écriture du plan Y chargerait certains essais seulement ; faire un essai dédié hors tableau)"
            }
        }
    }

    fun selection(v: String?): SensorSelection {
        val s = v?.trim()?.lowercase() ?: return SensorSelection.All
        return when (s) {
            "", "tous", "auto" -> SensorSelection.All
            "natif" -> SensorSelection.Native
            else -> {
                val idx = s.split(',', '+').map { p ->
                    p.trim().removePrefix("s").toIntOrNull()?.takeIf { it in 0..7 }
                        ?: throw IllegalArgumentException("vq_capteurs « $v » : tous, natif, ou indices 0..7 séparés par , ou + (ex. 0,1,2)")
                }
                require(idx.toSet().size == idx.size) { "vq_capteurs « $v » : indice répété" }
                SensorSelection.Sensors(idx)
            }
        }
    }

    fun size(v: String): Size2 {
        val m = SIZE.matchEntire(v) ?: throw IllegalArgumentException("taille « $v » : LARGEURxHAUTEUR attendu (ex. 960x720)")
        val w = m.groupValues[1].toInt()
        val h = m.groupValues[2].toInt()
        require(w in 16..16_384 && h in 16..16_384) { "taille « $v » hors de 16..16384" }
        return Size2(w, h)
    }

    fun format(v: String): StreamFormat = when (v.lowercase()) {
        "yuv" -> StreamFormat.YUV
        "prive", "privé", "private" -> StreamFormat.PRIVATE
        else -> throw IllegalArgumentException("format « $v » : yuv ou prive")
    }

    fun useCases(v: String?): UseCaseOption {
        val s = v?.trim()?.lowercase() ?: return UseCaseOption.None
        return when (s) {
            "", "aucun", "non" -> UseCaseOption.None
            "distincts", "oui" -> UseCaseOption.Distinct
            else -> UseCaseOption.Explicit(
                s.split(',').map { p ->
                    p.trim().toLongOrNull()?.takeIf { it in 0..6 }
                        ?: throw IllegalArgumentException("vq_uc « $v » : aucun, distincts, ou valeurs 0..6 séparées par des virgules")
                },
            )
        }
    }

    fun faults(v: String): List<FaultSpec> {
        val s = v.trim().lowercase()
        if (s.isEmpty() || s == "aucune") return emptyList()
        return s.split(';').map { part ->
            val m = FAULT.matchEntire(part.trim())
                ?: throw IllegalArgumentException("vq_panne « $part » : CIBLE@DÉBUT[+DURÉE], CIBLE = toutes, sourceN ou puits (ex. toutes@20 ; source1@20+5 ; puits@15+10)")
            val target = when {
                m.groupValues[1] == "toutes" -> FaultTarget.All
                m.groupValues[1] == "puits" -> FaultTarget.Sink
                else -> FaultTarget.Source(m.groupValues[2].toInt())
            }
            val start = num(m.groupValues[3])
            val dur = m.groupValues[4].takeIf { it.isNotEmpty() }?.let { num(it) }
            require(dur == null || dur > 0) { "vq_panne « $part » : durée > 0" }
            FaultSpec(target, start, if (target == FaultTarget.Sink) dur ?: SINK_FAULT_DEFAULT_S else dur)
        }
    }

    private fun num(s: String): Double = s.replace(',', '.').toDouble()

    private fun str(m: Map<String, Any?>, k: String): String? = when (val v = m[k]) {
        null -> null
        is String -> v.trim().takeIf { it.isNotEmpty() }
        else -> throw IllegalArgumentException("$k : texte attendu (--es)")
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

    private fun int(m: Map<String, Any?>, k: String, lo: Int, hi: Int): Int? {
        val v = when (val x = m[k]) {
            null -> return null
            is Number -> x.toDouble()
            is String -> x.trim().toDoubleOrNull() ?: throw IllegalArgumentException("$k : entier attendu (« $x »)")
            else -> throw IllegalArgumentException("$k : entier attendu")
        }
        require(v == Math.floor(v) && v >= lo && v <= hi) { "$k : entier de $lo à $hi" }
        return v.toInt()
    }
}

/** Aide au cadrage d'une source sur la dernière seconde (nombres de l'instantané natif, ou images reçues sans décodage). */
data class Framing(
    val statesPerS: Long?,
    val blocksPerS: Long?,
    val bannerPerS: Long?,
    val framesPerS: Long?,
    val decoding: Boolean,
    /** Source en veille côté natif (aucun bandeau depuis 2 s : une image analysée sur 10) ; null si inconnu. */
    val standby: Boolean? = null,
    /** Images ignorées par la veille sur la dernière seconde. */
    val standbySkippedPerS: Long? = null,
) {
    /** Des états optiques arrivent : cadrage bon (affiché en vert). */
    val good: Boolean get() = (statesPerS ?: 0) > 0

    val label: String
        get() = if (decoding) {
            "états ${statesPerS ?: "-"}/s  blocs ${blocksPerS ?: "-"}/s  bandeau ${bannerPerS ?: "-"}/${framesPerS ?: "-"}" +
                if (standby == true) "  VEILLE (${standbySkippedPerS ?: "-"} ignorées/s)" else ""
        }
        else "${framesPerS ?: "-"} i/s (sans décodage)"
}

/** Réglages du décodage natif d'un essai (`vq_decodage true`). */
data class DecodeArgs(
    /** `vq_empreinte_attendue` : filtre du consentement automatique et contrôle du SHA-256 relu. */
    val expectedSha256: String? = null,
    /** `vq_fils` FRONT,LDPC : fils de pipeline PAR SOURCE (2,2 par défaut, comme le mode rapide). */
    val shape: com.vorqalux.receiver.engine.PipelineShape = com.vorqalux.receiver.engine.PipelineShape(),
    /** `vq_budget_fils` : fils de pipeline au plus, toutes sources confondues (16). */
    val threadBudget: Int = 16,
    /** `vq_egaliseur` : `neighbor_eq` (égaliseur à voisinage, EXPÉRIMENTAL, employé au verdict de la séance G). */
    val equalizer: Boolean = false,
    /** `vq_config` : JSON fusionné en dernier dans la configuration de nativeFastCreate. */
    val configJson: String? = null,
    /** `vq_arret_fichier` : fin de l'essai dès le fichier reconstruit (vrai par défaut). */
    val stopOnFile: Boolean = true,
    /** `vq_trace_native` : trace JSONL native (de 11 à 23 Kio par seconde). */
    val nativeTrace: Boolean = true,
    /** `vq_visee_s` : secondes consécutives de bandeau exigées avant le départ ([AimGate]) ; 0 : aucun protocole. */
    val aimSeconds: Int = DEFAULT_AIM_S,
    /** `vq_visee_source` : source dont le bandeau décide de la visée (null : le capteur principal du plan). */
    val aimSource: Int? = null,
    /** `vq_visee_max_s` : attente de visée au plus, puis échec « jamais visé ». */
    val aimMaxSeconds: Int = DEFAULT_AIM_MAX_S,
    /** `vq_bip` : bip court au départ réel, deux à la fin. */
    val beep: Boolean = true,
    /** `vq_horodatage` : image (défaut) ou physique (SENSOR_TIMESTAMP du capteur quand il est connu, option). */
    val sensorTimestamps: Boolean = false,
    /**
     * `vq_comparaison` : essai d'une campagne de comparaison : protocole de visée obligatoire,
     * source de visée exemptée de veille (essai refusé si la bibliothèque ne le permet pas),
     * enregistrement brut refusé.
     */
    val comparison: Boolean = false,
) {
    companion object {
        const val DEFAULT_AIM_S = 2
        const val DEFAULT_AIM_MAX_S = 60
    }
}

/** Enregistrement brut (`vq_brut true`) : plan Y complet d'UNE source, format vqlab-capture-1. */
data class RawArgs(
    /** `vq_brut_s` : durée enregistrée au plus. */
    val seconds: Int = DEFAULT_SECONDS,
    /** `vq_brut_source` : source enregistrée (null : capteur principal du plan, ou source de visée). */
    val source: Int? = null,
) {
    companion object {
        const val DEFAULT_SECONDS = 20
        const val MAX_SECONDS = 120
    }
}

/**
 * Verdict d'un essai de MESURE : le plan demandé a-t-il été TENU (mêmes capteurs, tailles et
 * formats du début à la fin) ? Un repli (capteur abandonné en route) rend l'essai « degrade » ; un
 * abandon, une session jamais configurée ou une erreur le rendent « echec ». Seul « termine »
 * vaut ok = vrai : un essai replié ne doit jamais se lire comme une réussite du plan demandé.
 */
data class PlanVerdict(val held: Boolean, val state: String, val reasons: List<String>) {
    val ok: Boolean get() = state == TERMINE

    companion object {
        const val TERMINE = "termine"
        const val DEGRADE = "degrade"
        const val ECHEC = "echec"

        fun of(
            planned: List<Int>,
            activeAtEnd: List<Int>,
            fallbacks: Int,
            gaveUp: String?,
            configuredOnce: Boolean,
            errors: List<String>,
            nativeFallbackAtPlan: Boolean = false,
        ): PlanVerdict {
            val reasons = mutableListOf<String>()
            if (nativeFallbackAtPlan) reasons += "plan non tenu : capteurs demandés, mais repli monocaméra dès le plan (voir plan.notes)"
            if (!configuredOnce) reasons += "session jamais configurée"
            if (gaveUp != null) reasons += "abandon : $gaveUp"
            if (fallbacks > 0 || activeAtEnd.toSet() != planned.toSet()) {
                reasons += "plan non tenu : sources demandées $planned, actives à la fin $activeAtEnd ($fallbacks repli(s))"
            }
            errors.filter { !it.startsWith("abandon : ") }.forEach { reasons += it }
            val held = configuredOnce && gaveUp == null && fallbacks == 0 && activeAtEnd.toSet() == planned.toSet() && !nativeFallbackAtPlan
            val state = when {
                !configuredOnce || gaveUp != null || errors.any { !it.startsWith("abandon : ") } -> ECHEC
                !held -> DEGRADE
                else -> TERMINE
            }
            return PlanVerdict(held, state, reasons)
        }
    }
}

/**
 * Temps d'ACTIVITÉ par source (capture en marche et source dans l'ensemble actif), cumulé seconde
 * par seconde : la cadence moyenne d'une source se calcule sur ce temps, pas sur la durée de
 * l'essai (ouverture, redémarrages, pause et repli n'y entrent pas).
 */
class ActiveTime(n: Int) {
    private val ms = LongArray(n)

    fun add(dtMs: Long, running: Boolean, active: Collection<Int>) {
        if (!running) return
        for (s in active) if (s in ms.indices) ms[s] += dtMs
    }

    fun seconds(s: Int): Double = ms[s] / 1000.0

    /** Images par seconde d'activité ; null sans activité. */
    fun fps(s: Int, frames: Long): Double? = if (ms[s] > 0) frames * 1000.0 / ms[s] else null
}

/**
 * Instant (ms depuis l'origine de l'essai) de fin de capture : [seconds] après la première image
 * de toutes les sources ; tant qu'elle n'est pas venue, [seconds] après le démarrage de la caméra
 * plus [startupAllowanceMs] (au-delà, le chien de garde aura de toute façon tranché).
 */
fun captureDeadline(captureStartMs: Long?, cameraStartMs: Long, seconds: Int, startupAllowanceMs: Long = 30_000): Long =
    if (captureStartMs != null) captureStartMs + seconds * 1000L else cameraStartMs + seconds * 1000L + startupAllowanceMs

/**
 * Protocole de mesure « visée d'abord » (essais avec décodage). Phase de VISÉE : une session
 * native jetable lit le bandeau ; le départ exige [needMs] consécutives où la source désignée voit
 * le bandeau (une vérification est BONNE si des images ont été traitées par le front et qu'au moins
 * [minBannerFraction] d'entre elles portaient un bandeau, MAUVAISE si des images ont été traitées
 * sans assez de bandeau, SANS DONNÉE si aucune image n'a été traitée : gel ou caméra muette, ni
 * bonne ni mauvaise, elle n'interrompt pas la stabilité et ne décide jamais du départ). Au départ,
 * l'appelant ferme la session de visée, crée la session de MESURE (neuve : aucun symbole d'avance)
 * et fixe l'ORIGINE du chronomètre à sa création ([startClock]). Sans visée stable [maxWaitMs]
 * après le début de la capture : échec « jamais visé ». Après l'origine, chaque vérification
 * MAUVAISE est une PERTE de visée, chaque vérification SANS DONNÉE un GEL (comptes séparés).
 * [needMs] = 0 : pas de protocole (départ et origine au début de la capture). Logique pure.
 */
class AimGate(val needMs: Long, val maxWaitMs: Long, val minBannerFraction: Double = DEFAULT_FRACTION) {
    enum class Phase { WAITING, RUNNING, NEVER_AIMED }

    /** Verdict d'une vérification. */
    enum class Check { GOOD, BAD, NO_DATA }

    var phase: Phase = Phase.WAITING
        private set

    /** Début de la capture (ms, horloge de l'essai) : départ de l'attente de visée. */
    var waitStartMs: Long? = null
        private set

    /** Début de la période stable qui a décidé du départ. */
    var stableStartMs: Long? = null
        private set

    /** Fin de la période stable : départ (fin de l'attente de visée). */
    var departMs: Long? = null
        private set

    /** Origine du chronomètre : création de la session de mesure (null : pas encore). */
    var originMs: Long? = null
        private set

    private var runStartMs: Long? = null
    private var lastCheckMs: Long? = null
    private val lost = Intervals()
    private val frozen = Intervals()

    /** Durée cumulée des pertes de visée après l'origine (ms) : images traitées sans bandeau. */
    val lostMs: Long get() = lost.totalMs

    /** Durée cumulée des gels après l'origine (ms) : aucune image traitée. */
    val frozenMs: Long get() = frozen.totalMs

    /** Vérifications après l'origine : toutes, mauvaises, sans donnée. */
    var checksAfter = 0
        private set
    var badChecksAfter = 0
        private set
    var noDataChecksAfter = 0
        private set

    fun start(nowMs: Long) {
        if (waitStartMs != null) return
        waitStartMs = nowMs
        lastCheckMs = nowMs
        if (needMs <= 0) {
            phase = Phase.RUNNING
            stableStartMs = nowMs
            departMs = nowMs
            originMs = nowMs
        }
    }

    /** Origine du chronomètre (création de la session de mesure), après le départ. */
    fun startClock(originMs: Long) {
        check(phase == Phase.RUNNING) { "origine avant le départ" }
        this.originMs = originMs
        lastCheckMs = originMs
    }

    fun classify(banner: Long, processed: Long): Check = when {
        processed <= 0 -> Check.NO_DATA
        banner > 0 && banner >= minBannerFraction * processed -> Check.GOOD
        else -> Check.BAD
    }

    /**
     * Une vérification à [nowMs] : [banner] images avec bandeau et [processed] images traitées sur
     * l'intervalle depuis la précédente. Rend la phase après la vérification.
     */
    fun observe(nowMs: Long, banner: Long, processed: Long): Phase {
        val ws = waitStartMs ?: return phase
        val prev = lastCheckMs ?: nowMs
        lastCheckMs = nowMs
        val c = classify(banner, processed)
        when (phase) {
            Phase.WAITING -> {
                when (c) {
                    Check.GOOD -> {
                        val rs = runStartMs ?: prev.also { runStartMs = it }
                        if (nowMs - rs >= needMs) {
                            phase = Phase.RUNNING
                            stableStartMs = rs
                            departMs = nowMs
                            return phase
                        }
                    }
                    Check.BAD -> runStartMs = null
                    Check.NO_DATA -> {}
                }
                if (nowMs - ws >= maxWaitMs) phase = Phase.NEVER_AIMED
            }
            Phase.RUNNING -> {
                if (originMs == null) return phase // bascule de session en cours
                checksAfter++
                when (c) {
                    Check.GOOD -> {
                        lost.close(prev)
                        frozen.close(prev)
                    }
                    Check.BAD -> {
                        badChecksAfter++
                        frozen.close(prev)
                        lost.add(prev, nowMs)
                    }
                    Check.NO_DATA -> {
                        noDataChecksAfter++
                        lost.close(prev)
                        frozen.add(prev, nowMs)
                    }
                }
            }
            Phase.NEVER_AIMED -> {}
        }
        return phase
    }

    /** Intervalles de perte de visée [début, fin] (ms depuis l'origine ; perte en cours fermée à [nowMs]). */
    fun lossIntervals(nowMs: Long): List<LongArray> = lost.relative(originMs, nowMs)

    /** Intervalles de gel [début, fin] (ms depuis l'origine). */
    fun freezeIntervals(nowMs: Long): List<LongArray> = frozen.relative(originMs, nowMs)

    /** Stabilité acquise (ms) pour le compte à rebours ; 0 hors période stable. */
    fun stableMs(nowMs: Long): Long = runStartMs?.let { (nowMs - it).coerceAtLeast(0) } ?: 0

    /** Attente de visée (ms) : du début de la capture au départ (ou à [nowMs] avant le départ). */
    fun waitedMs(nowMs: Long): Long {
        val ws = waitStartMs ?: return 0
        return (departMs ?: nowMs) - ws
    }

    /** Temps visé (ms) de l'origine à [endMs] ; null sans origine. */
    fun aimedMs(endMs: Long): Long? = originMs?.let { (endMs - it).coerceAtLeast(0) }

    /** Intervalles ouverts / fermés d'une catégorie (horloge de l'essai). */
    private class Intervals {
        private val done = mutableListOf<LongArray>()
        private var openMs: Long? = null
        var totalMs = 0L
            private set

        fun add(fromMs: Long, toMs: Long) {
            totalMs += toMs - fromMs
            if (openMs == null) openMs = fromMs
        }

        fun close(atMs: Long) {
            val o = openMs ?: return
            done += longArrayOf(o, atMs)
            openMs = null
        }

        fun relative(originMs: Long?, nowMs: Long): List<LongArray> {
            val o = originMs ?: return emptyList()
            val all = done.toMutableList()
            openMs?.let { all += longArrayOf(it, nowMs) }
            return all.map { longArrayOf(it[0] - o, it[1] - o) }
        }
    }

    companion object {
        const val DEFAULT_FRACTION = 0.5

        /** Période d'une vérification pendant l'attente de visée (ms). */
        const val WAIT_CHECK_MS = 250L
    }
}

/** Délai à programmer pour un instant [startS] mesuré depuis l'origine de l'essai, à [elapsedMs] écoulées. */
fun delayFromOrigin(startS: Double, elapsedMs: Long): Long = ((startS * 1000).toLong() - elapsedMs).coerceAtLeast(0L)

/**
 * Calendrier des pannes injectées, piloté par l'horloge (ms écoulées depuis le début). Une panne
 * de source (ou de toutes) sans durée dure jusqu'au redémarrage suivant : elle ne vaut que pour
 * la génération en cours quand elle se déclenche (sauf [persistent]). Appelé par les fils des
 * images ([pass]) : génération d'armement atomique, aucune allocation.
 */
class FaultSchedule(val faults: List<FaultSpec>, val persistent: Boolean, private val elapsedMs: () -> Long) {
    private val armedGen = AtomicIntegerArray(faults.size).also { a -> for (i in faults.indices) a.set(i, UNARMED) }

    /** La panne [i] est-elle dans sa fenêtre de temps ? */
    fun inWindow(i: Int, nowMs: Long): Boolean {
        val f = faults[i]
        val start = (f.startS * 1000).toLong()
        if (nowMs < start) return false
        val d = f.durationS ?: return true
        return nowMs < start + (d * 1000).toLong()
    }

    private fun targets(f: FaultSpec, source: Int): Boolean = when (val t = f.target) {
        FaultTarget.All -> true
        is FaultTarget.Source -> t.index == source
        FaultTarget.Sink -> false
    }

    /** Vrai si l'image de [source] (génération [gen]) doit être vue ; faux si une panne la masque. */
    fun pass(source: Int, gen: Int): Boolean {
        val now = elapsedMs()
        for (i in faults.indices) {
            val f = faults[i]
            if (!targets(f, source) || !inWindow(i, now)) continue
            armedGen.compareAndSet(i, UNARMED, gen)
            if (persistent || f.durationS != null || armedGen.get(i) == gen) return false
        }
        return true
    }

    /** Le puits doit-il refuser les images à [nowMs] ? */
    fun sinkRefusing(nowMs: Long): Boolean = faults.indices.any { faults[it].target == FaultTarget.Sink && inWindow(it, nowMs) }

    /** Génération pendant laquelle la panne [i] s'est déclenchée (null : pas encore). */
    fun armedAt(i: Int): Int? = armedGen.get(i).takeIf { it != UNARMED }

    val gate: SourceGate = SourceGate { s, g -> pass(s, g) }

    companion object {
        private const val UNARMED = Int.MIN_VALUE
    }
}
