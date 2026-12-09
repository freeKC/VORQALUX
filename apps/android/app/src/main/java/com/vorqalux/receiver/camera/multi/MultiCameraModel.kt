package com.vorqalux.receiver.camera.multi

import com.vorqalux.receiver.camera.FpsRange
import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.YuvSize
import com.vorqalux.receiver.core.jsonNumber
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * Acquisition multicapteur (directive du 2026-12-09, étape MS2) : modèle PUR de la découverte
 * Camera2, testable en JVM. Aucun identifiant de caméra n'est connu à l'avance : tout vient de
 * CameraManager à l'exécution (les identifiants sont des DONNÉES de l'appareil, jamais des
 * constantes du code).
 */

/** Valeurs des constantes Camera2 utiles à la logique pure (fixées par l'API, recopiées pour les tests JVM). */
object Cam2 {
    const val FACING_FRONT = 0
    const val FACING_BACK = 1
    const val FACING_EXTERNAL = 2

    const val CAP_MANUAL_SENSOR = 1
    /** REQUEST_AVAILABLE_CAPABILITIES_LOGICAL_MULTI_CAMERA (API 28). */
    const val CAP_LOGICAL_MULTI_CAMERA = 11
    /** REQUEST_AVAILABLE_CAPABILITIES_STREAM_USE_CASE (API 33). */
    const val CAP_STREAM_USE_CASE = 19

    const val USE_CASE_DEFAULT = 0L
    const val USE_CASE_PREVIEW = 1L
    const val USE_CASE_STILL_CAPTURE = 2L
    const val USE_CASE_VIDEO_RECORD = 3L
    const val USE_CASE_PREVIEW_VIDEO_STILL = 4L
    const val USE_CASE_VIDEO_CALL = 5L
    const val USE_CASE_CROPPED_RAW = 6L

    /** LOGICAL_MULTI_CAMERA_SENSOR_SYNC_TYPE (API 28). */
    const val SYNC_APPROXIMATE = 0
    const val SYNC_CALIBRATED = 1

    /** SENSOR_INFO_TIMESTAMP_SOURCE. */
    const val TS_SOURCE_UNKNOWN = 0
    const val TS_SOURCE_REALTIME = 1

    fun facingName(f: Int?): String = when (f) {
        FACING_BACK -> "BACK"
        FACING_FRONT -> "FRONT"
        FACING_EXTERNAL -> "EXTERNAL"
        null -> "?"
        else -> "?$f"
    }

    fun useCaseName(v: Long?): String = when (v) {
        null -> "non imposé"
        USE_CASE_DEFAULT -> "DEFAULT"
        USE_CASE_PREVIEW -> "PREVIEW"
        USE_CASE_STILL_CAPTURE -> "STILL_CAPTURE"
        USE_CASE_VIDEO_RECORD -> "VIDEO_RECORD"
        USE_CASE_PREVIEW_VIDEO_STILL -> "PREVIEW_VIDEO_STILL"
        USE_CASE_VIDEO_CALL -> "VIDEO_CALL"
        USE_CASE_CROPPED_RAW -> "CROPPED_RAW"
        else -> "?$v"
    }

    fun syncName(v: Int?): String = when (v) {
        SYNC_APPROXIMATE -> "APPROXIMATE"
        SYNC_CALIBRATED -> "CALIBRATED"
        null -> "non annoncé"
        else -> "?$v"
    }

    fun timestampSourceName(v: Int?): String = when (v) {
        TS_SOURCE_UNKNOWN -> "UNKNOWN"
        TS_SOURCE_REALTIME -> "REALTIME"
        null -> "non annoncé"
        else -> "?$v"
    }
}

/**
 * Capteur vu par Camera2 : caméra publique simple, caméra logique, ou capteur physique d'une
 * caméra logique. Tout champ absent de CameraCharacteristics vaut null ou liste vide.
 */
data class SensorDescription(
    /** Identifiant Camera2 (donnée de l'appareil). */
    val id: String,
    val facing: Int? = null,
    val focalLengthsMm: List<Float> = emptyList(),
    val sensorOrientation: Int? = null,
    val pixelArray: Size2? = null,
    val activeArray: Size2? = null,
    val physicalSizeMm: Pair<Float, Float>? = null,
    val yuvSizes: List<YuvSize> = emptyList(),
    val privateSizes: List<YuvSize> = emptyList(),
    val timestampSource: Int? = null,
    val hardwareLevel: Int? = null,
    val capabilities: List<Int> = emptyList(),
    val aeFpsRanges: List<FpsRange> = emptyList(),
    val exposureRangeNs: Pair<Long, Long>? = null,
    val isoRange: Pair<Int, Int>? = null,
    /** Erreur de lecture des caractéristiques (le capteur reste listé). */
    val error: String? = null,
) {
    val focalMm: Float? get() = focalLengthsMm.firstOrNull()
    val logicalMultiCamera: Boolean get() = Cam2.CAP_LOGICAL_MULTI_CAMERA in capabilities
    val manualSensor: Boolean get() = Cam2.CAP_MANUAL_SENSOR in capabilities

    fun toJson(): JsonObject = buildJsonObject {
        put("id", id)
        put("facing", Cam2.facingName(facing))
        put("focales_mm", buildJsonArray { focalLengthsMm.forEach { add(JsonPrimitive(it)) } })
        put("orientation_capteur", jsonNumber(sensorOrientation?.toLong()))
        put("matrice_pixels", pixelArray?.let { JsonPrimitive("${it.width}x${it.height}") } ?: JsonNull)
        put("zone_active", activeArray?.let { JsonPrimitive("${it.width}x${it.height}") } ?: JsonNull)
        put("taille_physique_mm", physicalSizeMm?.let { JsonPrimitive("${it.first}x${it.second}") } ?: JsonNull)
        put("niveau_materiel", jsonNumber(hardwareLevel?.toLong()))
        put("capacites", buildJsonArray { capabilities.forEach { add(JsonPrimitive(it)) } })
        put("source_horodatage", Cam2.timestampSourceName(timestampSource))
        put("plages_ae", buildJsonArray { aeFpsRanges.forEach { add(JsonPrimitive("${it.lower}-${it.upper}")) } })
        put("pose_ns", exposureRangeNs?.let { JsonPrimitive("${it.first}-${it.second}") } ?: JsonNull)
        put("iso", isoRange?.let { JsonPrimitive("${it.first}-${it.second}") } ?: JsonNull)
        put("yuv_420_888", sizesJson(yuvSizes))
        put("private", sizesJson(privateSizes))
        if (error != null) put("erreur", error)
    }

    private fun sizesJson(l: List<YuvSize>): JsonArray = buildJsonArray {
        l.sortedByDescending { it.size.pixels }.forEach {
            add(JsonPrimitive("${it.size.width}x${it.size.height}@${it.minFrameDurationNs}"))
        }
    }
}

/**
 * Caméra logique multicapteur : UNE caméra à ouvrir, plusieurs capteurs physiques accessibles par
 * flux physiques (OutputConfiguration.setPhysicalCameraId). [sensors] est trié par focale
 * croissante : le rang d'un capteur dans cette liste est son INDICE DE SOURCE, stable pour la
 * durée d'une acquisition (il ne dépend ni de l'ordre des identifiants, ni du plan, ni des replis).
 */
data class LogicalGroup(
    val logical: SensorDescription,
    val physicalIds: List<String>,
    val sensors: List<SensorDescription>,
    val syncType: Int?,
    /** SCALER_AVAILABLE_STREAM_USE_CASES de la caméra logique (vide sous l'API 33). */
    val streamUseCases: List<Long>,
    /** Clés de requête réglables par capteur physique (getAvailablePhysicalCameraRequestKeys). */
    val physicalRequestKeys: List<String>,
) {
    val logicalId: String get() = logical.id
    val facing: Int? get() = logical.facing
    val streamUseCaseCapability: Boolean get() = Cam2.CAP_STREAM_USE_CASE in logical.capabilities

    /**
     * Indice du capteur « principal » : focale la plus proche de celle de la caméra logique (la
     * focale que la caméra logique annonce est celle de son capteur par défaut) ; sinon le
     * capteur médian.
     */
    val mainIndex: Int
        get() {
            if (sensors.isEmpty()) return 0
            val f = logical.focalMm ?: return sensors.size / 2
            return sensors.indices.minByOrNull { i -> sensors[i].focalMm?.let { kotlin.math.abs(it - f) } ?: Float.MAX_VALUE } ?: 0
        }

    fun toJson(): JsonObject = buildJsonObject {
        put("camera_logique", logicalId)
        put("facing", Cam2.facingName(facing))
        put("ids_physiques", buildJsonArray { physicalIds.forEach { add(JsonPrimitive(it)) } })
        put("synchronisation", Cam2.syncName(syncType))
        put("capacite_stream_use_case", streamUseCaseCapability)
        put("stream_use_cases", buildJsonArray { streamUseCases.forEach { add(JsonPrimitive(it)) } })
        put("stream_use_cases_noms", buildJsonArray { streamUseCases.forEach { add(JsonPrimitive(Cam2.useCaseName(it))) } })
        put("cles_requete_physiques", buildJsonArray { physicalRequestKeys.forEach { add(JsonPrimitive(it)) } })
        put("indice_principal", mainIndex)
        put(
            "sources",
            buildJsonArray {
                sensors.forEachIndexed { i, s ->
                    add(buildJsonObject {
                        put("source", i)
                        put("id_physique", s.id)
                        put("focale_mm", s.focalMm?.let { JsonPrimitive(it) } ?: JsonNull)
                    })
                }
            },
        )
        put("logique", logical.toJson())
        put("capteurs", buildJsonArray { sensors.forEach { add(it.toJson()) } })
    }
}

/** Fonctions Camera2 disponibles selon le niveau d'API (activation conditionnelle, minSdk 26). */
data class ApiFeatures(val sdk: Int) {
    /** Flux physiques, SessionConfiguration, getPhysicalCameraIds : API 28. */
    val physicalStreams: Boolean get() = sdk >= 28
    /** CameraDevice.isSessionConfigurationSupported : API 29. */
    val sessionCheck: Boolean get() = sdk >= 29
    /** CameraManager.getConcurrentCameraIds : API 30. */
    val concurrentCameras: Boolean get() = sdk >= 30
    /** TotalCaptureResult.getPhysicalCameraTotalResults : API 31 (getPhysicalCameraResults avant). */
    val physicalTotalResults: Boolean get() = sdk >= 31
    /** OutputConfiguration.setStreamUseCase, SCALER_AVAILABLE_STREAM_USE_CASES : API 33. */
    val streamUseCases: Boolean get() = sdk >= 33

    fun toJson(): JsonObject = buildJsonObject {
        put("sdk", sdk)
        put("flux_physiques_api28", physicalStreams)
        put("controle_session_api29", sessionCheck)
        put("cameras_concurrentes_api30", concurrentCameras)
        put("resultats_physiques_complets_api31", physicalTotalResults)
        put("stream_use_cases_api33", streamUseCases)
    }
}

/** Rapport de découverte : tout ce que l'appareil annonce, sans interprétation. */
data class DiscoveryReport(
    val features: ApiFeatures,
    val cameraIds: List<String>,
    val cameras: List<SensorDescription>,
    val groups: List<LogicalGroup>,
    /** getConcurrentCameraIds (null sous l'API 30 ou en cas d'erreur). */
    val concurrentSets: List<List<String>>?,
    val notes: List<String> = emptyList(),
) {
    /**
     * Groupe retenu par défaut : caméra logique tournée vers [facing] ayant le plus de capteurs
     * physiques (au moins deux) ; null sans support multicaméra (repli monocaméra).
     */
    fun preferredGroup(facing: Int = Cam2.FACING_BACK): LogicalGroup? =
        groups.filter { it.facing == facing && it.sensors.size >= 2 }.maxByOrNull { it.sensors.size }

    fun group(logicalId: String): LogicalGroup? = groups.firstOrNull { it.logicalId == logicalId }

    /** Première caméra publique tournée vers [facing] (ouverture « native » sans groupe). */
    fun firstCamera(facing: Int = Cam2.FACING_BACK): SensorDescription? =
        cameras.firstOrNull { it.facing == facing && it.error == null } ?: cameras.firstOrNull { it.error == null }

    fun toJson(): JsonObject = buildJsonObject {
        put("format", FORMAT)
        put("api", features.toJson())
        put("ids_publics", buildJsonArray { cameraIds.forEach { add(JsonPrimitive(it)) } })
        put("cameras", buildJsonArray { cameras.forEach { add(it.toJson()) } })
        put("groupes_logiques", buildJsonArray { groups.forEach { add(it.toJson()) } })
        put("groupe_par_defaut", preferredGroup()?.logicalId?.let { JsonPrimitive(it) } ?: JsonNull)
        put(
            "concurrentes",
            concurrentSets?.let { sets ->
                buildJsonArray { sets.forEach { s -> add(buildJsonArray { s.forEach { add(JsonPrimitive(it)) } }) } }
            } ?: JsonNull,
        )
        put("notes", buildJsonArray { notes.forEach { add(JsonPrimitive(it)) } })
    }

    companion object {
        const val FORMAT = "vq-mc-decouverte-1"
    }
}

/** Petite aide : JSON d'un entier facultatif. */
internal fun jsonInt(v: Int?): JsonElement = jsonNumber(v?.toLong())
