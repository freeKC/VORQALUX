package com.vorqalux.receiver.camera.multi

import com.vorqalux.receiver.camera.CaptureModes
import com.vorqalux.receiver.camera.FpsRange
import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.YuvSize
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * Plan de capture multicapteur, logique PURE (tests JVM) : quels capteurs d'un même groupe
 * logique, quelle taille et quel format par capteur, quels stream use cases, quelle plage AE.
 * Rien n'est présumé : seules les tailles et valeurs ANNONCÉES par l'appareil sont retenues.
 */

/** Format d'un flux : YUV_420_888 lu par le CPU (plan Y), ou PRIVATE (compté, jamais lu). */
enum class StreamFormat(val label: String) {
    YUV("yuv"),
    PRIVATE("prive"),
}

/** Choix des stream use cases (API 33) ; mesurable avec et sans. */
sealed interface UseCaseOption {
    /** Aucun setStreamUseCase (défaut). */
    data object None : UseCaseOption

    /** PREVIEW, VIDEO_RECORD, VIDEO_CALL dans l'ordre des flux, chacun seulement s'il est annoncé. */
    data object Distinct : UseCaseOption

    /** Valeurs données flux par flux (0 = DEFAULT), chacune seulement si elle est annoncée. */
    data class Explicit(val values: List<Long>) : UseCaseOption
}

/** Capteurs demandés. */
sealed interface SensorSelection {
    /** Ouverture classique d'une seule caméra, sans flux physique (référence de comparaison). */
    data object Native : SensorSelection

    /** Tous les capteurs du groupe retenu. */
    data object All : SensorSelection

    /** Indices de source (rang par focale croissante dans le groupe). */
    data class Sensors(val indices: List<Int>) : SensorSelection
}

/** Gabarit de la requête répétée. */
enum class RequestTemplate(val label: String) {
    /** TEMPLATE_PREVIEW : celui du prototype (trois flux démontrés). */
    PREVIEW("apercu"),

    /** TEMPLATE_RECORD : celui du mode rapide FF1. */
    RECORD("video"),
}

/**
 * Réglages manuels repris du mode rapide FF1 (pose courte, ISO fixé, réduction de bruit et
 * accentuation coupées si annoncées) ; null = automatique (défaut).
 */
data class ManualExposure(val exposureNs: Long, val iso: Int)

/** Demande de capture (paramètres de l'utilisateur ou du banc). */
data class CaptureSpec(
    val selection: SensorSelection = SensorSelection.All,
    /** Une taille pour tous, ou une par capteur demandé (dans l'ordre des indices). */
    val sizes: List<Size2> = listOf(MultiCapturePlanner.DEFAULT_SIZE),
    /** Un format pour tous, ou un par capteur demandé. */
    val formats: List<StreamFormat> = listOf(StreamFormat.YUV),
    val useCases: UseCaseOption = UseCaseOption.None,
    val fps: Int = 30,
    val template: RequestTemplate = RequestTemplate.PREVIEW,
    val manual: ManualExposure? = null,
    /** Caméra logique imposée (donnée de l'appareil, facultative) ; sinon le groupe par défaut. */
    val groupId: String? = null,
)

/** Un flux du plan. */
data class StreamPlan(
    /** Indice de source stable (rang du capteur dans le groupe ; 0 en mode natif). */
    val source: Int,
    /** Identifiant physique (null : flux logique, mode natif). */
    val physicalId: String?,
    val size: Size2,
    val format: StreamFormat,
    /** Stream use case à imposer (null : non imposé). */
    val useCase: Long?,
    val minFrameDurationNs: Long?,
    val focalMm: Float?,
    val sensorOrientation: Int?,
    val timestampSource: Int?,
) {
    fun toJson(): JsonObject = buildJsonObject {
        put("source", source)
        put("id_physique", physicalId)
        put("taille", "${size.width}x${size.height}")
        put("format", format.label)
        put("use_case", useCase?.let { JsonPrimitive(it) } ?: JsonNull)
        put("use_case_nom", Cam2.useCaseName(useCase))
        put("duree_min_ns", minFrameDurationNs?.let { JsonPrimitive(it) } ?: JsonNull)
        put("focale_mm", focalMm?.let { JsonPrimitive(it) } ?: JsonNull)
        put("orientation_capteur", jsonInt(sensorOrientation))
        put("source_horodatage", Cam2.timestampSourceName(timestampSource))
    }
}

/** Plan complet : UNE caméra ouverte, un flux par capteur choisi. */
data class CapturePlan(
    val cameraId: String,
    val native: Boolean,
    val streams: List<StreamPlan>,
    val fps: Int,
    val aeRange: FpsRange?,
    val template: RequestTemplate,
    val manual: ManualExposure?,
    val syncType: Int?,
    /** Ordre de repli : sources à abandonner d'abord (le capteur principal en dernier). */
    val fallbackOrder: List<Int>,
    val notes: List<String>,
    /** Clés réglables par capteur physique (setPhysicalCameraKey) ; vide en mode natif. */
    val physicalRequestKeys: List<String> = emptyList(),
) {
    val sources: List<Int> get() = streams.map { it.source }

    /** Source de référence des décalages temporels : le capteur principal s'il est présent. */
    val referenceSource: Int get() = fallbackOrder.lastOrNull() ?: streams.first().source

    fun stream(source: Int): StreamPlan? = streams.firstOrNull { it.source == source }

    fun toJson(): JsonObject = buildJsonObject {
        put("camera_ouverte", cameraId)
        put("natif", native)
        put("fps", fps)
        put("plage_ae", aeRange?.let { JsonPrimitive("${it.lower}-${it.upper}") } ?: JsonNull)
        put("gabarit", template.label)
        put("manuel", manual?.let { buildJsonObject { put("pose_ns", it.exposureNs); put("iso", it.iso) } } ?: JsonNull)
        put("synchronisation", Cam2.syncName(syncType))
        put("ordre_repli", buildJsonArray { fallbackOrder.forEach { add(JsonPrimitive(it)) } })
        put("flux", buildJsonArray { streams.forEach { add(it.toJson()) } })
        put("notes", buildJsonArray { notes.forEach { add(JsonPrimitive(it)) } })
    }
}

sealed interface PlanResult {
    data class Ok(val plan: CapturePlan) : PlanResult
    data class Refused(val reason: String) : PlanResult
}

object MultiCapturePlanner {
    /** Taille de départ : celle validée par le prototype sur les trois capteurs. */
    val DEFAULT_SIZE = Size2(960, 720)

    /** Use cases distincts du prototype (précaution propre au matériel, efficacité non démontrée). */
    val DISTINCT_USE_CASES = listOf(Cam2.USE_CASE_PREVIEW, Cam2.USE_CASE_VIDEO_RECORD, Cam2.USE_CASE_VIDEO_CALL)

    /** Tolérance d'arrondi des HAL sur la durée minimale (comme CaptureModes). */
    private const val TOLERANCE_NS = 100_000L

    /**
     * Plan pour [spec] contre [report]. Sans groupe multicapteur (API < 28, aucune caméra
     * logique à deux capteurs ou plus), toute sélection retombe sur le mode natif (repli
     * monocaméra automatique, noté).
     */
    fun plan(report: DiscoveryReport, spec: CaptureSpec): PlanResult {
        val notes = mutableListOf<String>()
        if (spec.fps !in 1..240) return PlanResult.Refused("cadence ${spec.fps} i/s hors de 1..240")
        val group = when {
            spec.groupId != null -> report.group(spec.groupId)
                ?: return PlanResult.Refused("caméra logique « ${spec.groupId} » absente des groupes découverts")
            else -> report.preferredGroup()
        }
        // Capteur physique illisible (sous l'API 29, getCameraCharacteristics d'un identifiant physique
        // caché peut échouer) : repli monocaméra plutôt qu'un plan refusé.
        val unreadable = group?.sensors?.filter { it.error != null }.orEmpty()
        val multi = group != null && report.features.physicalStreams && spec.selection != SensorSelection.Native && unreadable.isEmpty()
        if (!multi) {
            if (spec.selection != SensorSelection.Native) {
                notes += when {
                    !report.features.physicalStreams -> "API ${report.features.sdk} < 28 : flux physiques indisponibles, repli monocaméra"
                    unreadable.isNotEmpty() -> "capteur(s) physique(s) ${unreadable.joinToString { it.id }} illisible(s) : repli monocaméra"
                    else -> "aucune caméra logique multicapteur : repli monocaméra"
                }
            }
            return planNative(report, group, spec, notes)
        }
        val indices = when (val s = spec.selection) {
            SensorSelection.All -> group.sensors.indices.toList()
            is SensorSelection.Sensors -> s.indices
            SensorSelection.Native -> error("traité plus haut")
        }
        if (indices.isEmpty()) return PlanResult.Refused("aucun capteur demandé")
        if (indices.toSet().size != indices.size) return PlanResult.Refused("capteur demandé deux fois : $indices")
        indices.firstOrNull { it !in group.sensors.indices }?.let {
            return PlanResult.Refused("source $it absente : le groupe ${group.logicalId} a ${group.sensors.size} capteurs (0..${group.sensors.size - 1})")
        }
        if (spec.sizes.size != 1 && spec.sizes.size != indices.size) {
            return PlanResult.Refused("${spec.sizes.size} tailles pour ${indices.size} capteurs (une seule, ou une par capteur)")
        }
        if (spec.formats.size != 1 && spec.formats.size != indices.size) {
            return PlanResult.Refused("${spec.formats.size} formats pour ${indices.size} capteurs (un seul, ou un par capteur)")
        }
        if (indices.size > 3) notes += "${indices.size} flux physiques : aucune combinaison garantie au-delà de ce que l'appareil a démontré"
        val useCases = assignUseCases(spec.useCases, indices.size, report.features, group, notes)
        val streams = indices.mapIndexed { k, idx ->
            val sensor = group.sensors[idx]
            val format = if (spec.formats.size == 1) spec.formats[0] else spec.formats[k]
            val wanted = if (spec.sizes.size == 1) spec.sizes[0] else spec.sizes[k]
            val choices = if (format == StreamFormat.YUV) sensor.yuvSizes else sensor.privateSizes
            val picked = pickSize(choices, wanted)
                ?: return PlanResult.Refused("source $idx (capteur ${sensor.id}) : aucune taille ${format.label} annoncée")
            if (picked.size != wanted) notes += "source $idx : $wanted ${format.label} non annoncée, ${picked.size} retenue (4:3 la plus proche)"
            checkCadence(idx, picked, spec.fps, notes)
            StreamPlan(
                source = idx,
                physicalId = sensor.id,
                size = picked.size,
                format = format,
                useCase = useCases[k],
                minFrameDurationNs = picked.minFrameDurationNs.takeIf { it > 0 },
                focalMm = sensor.focalMm,
                sensorOrientation = sensor.sensorOrientation,
                timestampSource = sensor.timestampSource,
            )
        }
        val ae = aeRange(group.logical, spec.fps, notes)
        val manual = manualFor(group.logical, spec.manual, spec.fps, notes)
        return PlanResult.Ok(
            CapturePlan(
                cameraId = group.logicalId,
                native = false,
                streams = streams,
                fps = spec.fps,
                aeRange = ae,
                template = spec.template,
                manual = manual,
                syncType = group.syncType,
                fallbackOrder = fallbackOrder(group, indices),
                notes = notes,
                physicalRequestKeys = group.physicalRequestKeys,
            ),
        )
    }

    /** Une caméra ouverte classiquement, un flux logique (sans setPhysicalCameraId). */
    private fun planNative(report: DiscoveryReport, group: LogicalGroup?, spec: CaptureSpec, notes: MutableList<String>): PlanResult {
        val cam = group?.logical ?: report.firstCamera()
            ?: return PlanResult.Refused("aucune caméra utilisable")
        val format = spec.formats.first()
        val wanted = spec.sizes.first()
        if (spec.sizes.size > 1 || spec.formats.size > 1) notes += "mode natif : un seul flux, première taille et premier format retenus"
        val picked = pickSize(if (format == StreamFormat.YUV) cam.yuvSizes else cam.privateSizes, wanted)
            ?: return PlanResult.Refused("caméra ${cam.id} : aucune taille ${format.label} annoncée")
        if (picked.size != wanted) notes += "natif : $wanted non annoncée, ${picked.size} retenue (4:3 la plus proche)"
        checkCadence(0, picked, spec.fps, notes)
        val useCase = assignUseCases(spec.useCases, 1, report.features, group, notes, cam).first()
        return PlanResult.Ok(
            CapturePlan(
                cameraId = cam.id,
                native = true,
                streams = listOf(
                    StreamPlan(0, null, picked.size, format, useCase, picked.minFrameDurationNs.takeIf { it > 0 }, cam.focalMm, cam.sensorOrientation, cam.timestampSource),
                ),
                fps = spec.fps,
                aeRange = aeRange(cam, spec.fps, notes),
                template = spec.template,
                manual = manualFor(cam, spec.manual, spec.fps, notes),
                syncType = null,
                fallbackOrder = listOf(0),
                notes = notes,
            ),
        )
    }

    /**
     * Taille retenue : exactement [wanted] si annoncée ; sinon la taille 4:3 de nombre de pixels
     * le plus proche (à égalité, la plus petite) ; sans taille 4:3, la plus proche toutes
     * proportions confondues. Null si [sizes] est vide.
     */
    fun pickSize(sizes: List<YuvSize>, wanted: Size2): YuvSize? {
        if (sizes.isEmpty()) return null
        sizes.firstOrNull { it.size == wanted }?.let { return it }
        val fourThirds = sizes.filter { it.size.width.toLong() * 3 == it.size.height.toLong() * 4 }
        val pool = fourThirds.ifEmpty { sizes }
        return pool.minWithOrNull(compareBy<YuvSize>({ kotlin.math.abs(it.size.pixels - wanted.pixels) }, { it.size.pixels }))
    }

    private fun checkCadence(source: Int, s: YuvSize, fps: Int, notes: MutableList<String>) {
        val period = 1_000_000_000L / fps
        if (s.minFrameDurationNs > period + TOLERANCE_NS) {
            notes += "source $source : ${s.size} a une durée d'image minimale de ${s.minFrameDurationNs} ns, $fps i/s non tenables seul"
        }
    }

    private fun aeRange(cam: SensorDescription, fps: Int, notes: MutableList<String>): FpsRange? =
        CaptureModes.aeRangeFor(fps, cam.aeFpsRanges).also {
            if (it == null) notes += "aucune plage AE de borne haute $fps i/s : plage laissée au gabarit"
        }

    private fun manualFor(cam: SensorDescription, m: ManualExposure?, fps: Int, notes: MutableList<String>): ManualExposure? {
        if (m == null) return null
        if (!cam.manualSensor) {
            notes += "MANUAL_SENSOR non annoncé par la caméra ${cam.id} : réglages automatiques"
            return null
        }
        var exp = m.exposureNs
        cam.exposureRangeNs?.let { (lo, hi) -> exp = exp.coerceIn(lo, hi) }
        exp = exp.coerceAtMost(1_000_000_000L / fps)
        var iso = m.iso
        cam.isoRange?.let { (lo, hi) -> iso = iso.coerceIn(lo, hi) }
        if (exp != m.exposureNs || iso != m.iso) notes += "pose ${m.exposureNs} ns / ISO ${m.iso} ramenés à $exp ns / ISO $iso (plages annoncées, durée d'image)"
        return ManualExposure(exp, iso)
    }

    /**
     * Use case de chaque flux (null = non imposé). N'impose une valeur que si l'API est ≥ 33, la
     * capacité STREAM_USE_CASE annoncée et la valeur présente dans SCALER_AVAILABLE_STREAM_USE_CASES.
     */
    private fun assignUseCases(
        opt: UseCaseOption,
        n: Int,
        f: ApiFeatures,
        group: LogicalGroup?,
        notes: MutableList<String>,
        cam: SensorDescription? = group?.logical,
    ): List<Long?> {
        val none = List<Long?>(n) { null }
        if (opt == UseCaseOption.None) return none
        val capable = cam != null && Cam2.CAP_STREAM_USE_CASE in cam.capabilities
        val supported = group?.streamUseCases.orEmpty()
        if (!f.streamUseCases || !capable || supported.isEmpty()) {
            notes += "stream use cases demandés mais indisponibles (API ${f.sdk}, capacité ${if (capable) "annoncée" else "absente"}, ${supported.size} valeurs) : option sans effet"
            return none
        }
        val wanted: List<Long?> = when (opt) {
            UseCaseOption.Distinct -> List(n) { DISTINCT_USE_CASES.getOrNull(it) }
            is UseCaseOption.Explicit -> List(n) { opt.values.getOrNull(it) }
            UseCaseOption.None -> none
        }
        return wanted.mapIndexed { i, v ->
            when {
                v == null -> {
                    notes += "flux $i : aucun use case à imposer (liste épuisée)"
                    null
                }
                v !in supported -> {
                    notes += "flux $i : use case ${Cam2.useCaseName(v)} non annoncé, non imposé"
                    null
                }
                else -> v
            }
        }
    }

    /** Sources à abandonner d'abord : focales décroissantes hors capteur principal, le principal en dernier. */
    fun fallbackOrder(group: LogicalGroup, indices: List<Int>): List<Int> {
        val main = group.mainIndex
        val others = indices.filter { it != main }.sortedByDescending { group.sensors[it].focalMm ?: 0f }
        return others + indices.filter { it == main }
    }

    /** Plan réduit aux [keep] (repli après des blocages répétés) ; null si rien ne reste. */
    fun restrict(plan: CapturePlan, keep: List<Int>): CapturePlan? {
        val streams = plan.streams.filter { it.source in keep }
        if (streams.isEmpty()) return null
        if (streams.size == plan.streams.size) return plan
        val dropped = plan.sources - keep.toSet()
        return plan.copy(
            streams = streams,
            fallbackOrder = plan.fallbackOrder.filter { it in keep },
            notes = plan.notes + "repli : source(s) $dropped abandonnée(s)",
        )
    }

    /**
     * Modes manuels de comparaison (directive § 13) : chaque capteur seul, chaque paire, tous,
     * puis la caméra unique « native ». Libellés : `s0`, `s0+s1`, …, `natif`.
     */
    fun manualModes(group: LogicalGroup?): List<Pair<String, SensorSelection>> {
        val out = mutableListOf<Pair<String, SensorSelection>>()
        val n = group?.sensors?.size ?: 0
        for (i in 0 until n) out += "s$i" to SensorSelection.Sensors(listOf(i))
        for (i in 0 until n) for (j in i + 1 until n) out += "s$i+s$j" to SensorSelection.Sensors(listOf(i, j))
        if (n >= 3) out += (0 until n).joinToString("+") { "s$it" } to SensorSelection.Sensors((0 until n).toList())
        out += "natif" to SensorSelection.Native
        return out
    }
}
