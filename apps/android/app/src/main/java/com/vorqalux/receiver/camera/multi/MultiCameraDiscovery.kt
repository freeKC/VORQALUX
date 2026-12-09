package com.vorqalux.receiver.camera.multi

import android.content.Context
import android.graphics.ImageFormat
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.os.Build
import android.util.Log
import com.vorqalux.receiver.camera.FpsRange
import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.YuvSize
import java.io.File

/**
 * Découverte dynamique des caméras (directive du 2026-12-09, § 3) : identifiants publics,
 * caméras logiques (capacité LOGICAL_MULTI_CAMERA, getPhysicalCameraIds), focales, tailles
 * YUV_420_888 et PRIVATE avec leur durée minimale par capteur physique, stream use cases (API
 * 33), LOGICAL_MULTI_CAMERA_SENSOR_SYNC_TYPE, SENSOR_INFO_TIMESTAMP_SOURCE, combinaisons
 * concurrentes (API 30). Lecture seule, aucune caméra ouverte ; chaque erreur est notée et la
 * découverte continue.
 */
object MultiCameraDiscovery {
    private const val TAG = "VQ-MC"

    fun discover(context: Context): DiscoveryReport {
        val features = ApiFeatures(Build.VERSION.SDK_INT)
        val notes = mutableListOf<String>()
        val mgr = context.applicationContext.getSystemService(CameraManager::class.java)
            ?: return DiscoveryReport(features, emptyList(), emptyList(), emptyList(), null, listOf("CameraManager indisponible"))
        val ids = try {
            mgr.cameraIdList.toList()
        } catch (e: Exception) {
            notes += "getCameraIdList : ${e.javaClass.simpleName} ${e.message}"
            emptyList()
        }
        val cameras = ids.map { describe(mgr, it) }
        val groups = mutableListOf<LogicalGroup>()
        if (features.physicalStreams) {
            for (id in ids) {
                try {
                    val c = mgr.getCameraCharacteristics(id)
                    val caps = c.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES)?.toList().orEmpty()
                    if (Cam2.CAP_LOGICAL_MULTI_CAMERA !in caps) continue
                    groups += group(mgr, id, c, cameras.first { it.id == id }, features)
                } catch (e: Exception) {
                    notes += "caméra $id : groupe logique illisible (${e.javaClass.simpleName} ${e.message})"
                }
            }
        } else {
            notes += "API ${features.sdk} < 28 : caméras logiques non explorées (repli monocaméra)"
        }
        val concurrent = if (features.concurrentCameras) {
            try {
                concurrentSets(mgr)
            } catch (e: Exception) {
                notes += "getConcurrentCameraIds : ${e.javaClass.simpleName} ${e.message}"
                null
            }
        } else {
            null
        }
        if (groups.none { it.sensors.size >= 2 }) notes += "aucune caméra logique à deux capteurs physiques ou plus"
        return DiscoveryReport(features, ids, cameras, groups, concurrent, notes)
    }

    private fun concurrentSets(mgr: CameraManager): List<List<String>> =
        if (Build.VERSION.SDK_INT >= 30) mgr.concurrentCameraIds.map { it.sorted() }.sortedBy { it.joinToString(",") } else emptyList()

    private fun group(mgr: CameraManager, id: String, c: CameraCharacteristics, logical: SensorDescription, f: ApiFeatures): LogicalGroup {
        if (Build.VERSION.SDK_INT < 28) return LogicalGroup(logical, emptyList(), emptyList(), null, emptyList(), emptyList())
        val phys = c.physicalCameraIds.toList()
        val sensors = phys.map { describe(mgr, it) }.sortedWith(compareBy({ it.focalMm ?: Float.MAX_VALUE }, { it.id }))
        val sync = c.get(CameraCharacteristics.LOGICAL_MULTI_CAMERA_SENSOR_SYNC_TYPE)
        val useCases = if (f.streamUseCases) useCasesOf(c) else emptyList()
        val keys = c.availablePhysicalCameraRequestKeys?.map { it.name }.orEmpty().sorted()
        return LogicalGroup(logical, phys, sensors, sync, useCases, keys)
    }

    private fun useCasesOf(c: CameraCharacteristics): List<Long> =
        if (Build.VERSION.SDK_INT >= 33) c.get(CameraCharacteristics.SCALER_AVAILABLE_STREAM_USE_CASES)?.toList().orEmpty() else emptyList()

    /** Caractéristiques d'une caméra publique ou d'un capteur physique (API 28+ pour ces derniers). */
    fun describe(mgr: CameraManager, id: String): SensorDescription = try {
        val c = mgr.getCameraCharacteristics(id)
        val map = c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        fun sizes(format: Int): List<YuvSize> = try {
            map?.getOutputSizes(format).orEmpty().map { s -> YuvSize(Size2(s.width, s.height), map!!.getOutputMinFrameDuration(format, s)) }
        } catch (e: IllegalArgumentException) {
            emptyList()
        }
        SensorDescription(
            id = id,
            facing = c.get(CameraCharacteristics.LENS_FACING),
            focalLengthsMm = c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS)?.toList().orEmpty(),
            sensorOrientation = c.get(CameraCharacteristics.SENSOR_ORIENTATION),
            pixelArray = c.get(CameraCharacteristics.SENSOR_INFO_PIXEL_ARRAY_SIZE)?.let { Size2(it.width, it.height) },
            activeArray = c.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE)?.let { Size2(it.width(), it.height()) },
            physicalSizeMm = c.get(CameraCharacteristics.SENSOR_INFO_PHYSICAL_SIZE)?.let { it.width to it.height },
            yuvSizes = sizes(ImageFormat.YUV_420_888),
            privateSizes = sizes(ImageFormat.PRIVATE),
            timestampSource = c.get(CameraCharacteristics.SENSOR_INFO_TIMESTAMP_SOURCE),
            hardwareLevel = c.get(CameraCharacteristics.INFO_SUPPORTED_HARDWARE_LEVEL),
            capabilities = c.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES)?.toList().orEmpty(),
            aeFpsRanges = c.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES)?.map { FpsRange(it.lower, it.upper) }.orEmpty(),
            exposureRangeNs = c.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE)?.let { it.lower to it.upper },
            isoRange = c.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE)?.let { it.lower to it.upper },
        )
    } catch (e: Exception) {
        SensorDescription(id = id, error = "${e.javaClass.simpleName} ${e.message}")
    }

    /**
     * Rapport en JSON dans le journal (tag VQ-MC, découpé en morceaux de 3 000 caractères) et
     * dans [file] (stockage propre de l'application). Rend le texte écrit.
     */
    fun publish(report: DiscoveryReport, file: File?): String {
        val text = report.toJson().toString()
        val chunks = text.chunked(3_000)
        chunks.forEachIndexed { i, c -> Log.i(TAG, "DECOUVERTE ${i + 1}/${chunks.size} $c") }
        if (file != null) {
            try {
                file.parentFile?.mkdirs()
                file.writeText(text + "\n")
            } catch (e: Exception) {
                Log.w(TAG, "écriture de ${file.name} impossible", e)
            }
        }
        return text
    }
}
