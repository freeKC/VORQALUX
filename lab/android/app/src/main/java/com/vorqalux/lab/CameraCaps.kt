package com.vorqalux.lab

import android.graphics.ImageFormat
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.os.Build

/** Capacités exactes d'une caméra, lues dans CameraCharacteristics (aucune valeur présumée). */
class CameraCaps(val id: String, val c: CameraCharacteristics) {
    val facing: Int? = c.get(CameraCharacteristics.LENS_FACING)
    val sensorOrientation: Int = c.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 0
    val capabilities: List<Int> = c.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES)?.toList().orEmpty()
    val manualSensor: Boolean get() = CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_MANUAL_SENSOR in capabilities
    val yuvSizes: List<YuvSize>
    val previewSizes: List<Pair<Int, Int>>
    val aeRanges: List<FpsRange> = c.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES)
        ?.map { FpsRange(it.lower, it.upper) }.orEmpty()
    val exposureRange: Pair<Long, Long>? = c.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE)?.let { it.lower to it.upper }
    val isoRange: Pair<Int, Int>? = c.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE)?.let { it.lower to it.upper }
    val afModes: List<Int> = c.get(CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES)?.toList().orEmpty()
    val aeModes: List<Int> = c.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_MODES)?.toList().orEmpty()
    val awbModes: List<Int> = c.get(CameraCharacteristics.CONTROL_AWB_AVAILABLE_MODES)?.toList().orEmpty()
    val vstabModes: List<Int> = c.get(CameraCharacteristics.CONTROL_AVAILABLE_VIDEO_STABILIZATION_MODES)?.toList().orEmpty()
    val oisModes: List<Int> = c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_OPTICAL_STABILIZATION)?.toList().orEmpty()
    val nrModes: List<Int> = c.get(CameraCharacteristics.NOISE_REDUCTION_AVAILABLE_NOISE_REDUCTION_MODES)?.toList().orEmpty()
    val edgeModes: List<Int> = c.get(CameraCharacteristics.EDGE_AVAILABLE_EDGE_MODES)?.toList().orEmpty()
    val distortionModes: List<Int> = c.get(CameraCharacteristics.DISTORTION_CORRECTION_AVAILABLE_MODES)?.toList().orEmpty()
    val aeLockAvailable: Boolean = c.get(CameraCharacteristics.CONTROL_AE_LOCK_AVAILABLE) == true
    val awbLockAvailable: Boolean = c.get(CameraCharacteristics.CONTROL_AWB_LOCK_AVAILABLE) == true
    val minFocusDistance: Float? = c.get(CameraCharacteristics.LENS_INFO_MINIMUM_FOCUS_DISTANCE)
    val timestampSource: Int? = c.get(CameraCharacteristics.SENSOR_INFO_TIMESTAMP_SOURCE)
    val requestKeys: Set<String> = c.availableCaptureRequestKeys.map { it.name }.toSet()
    val zoomRange: Pair<Float, Float>? = if (Build.VERSION.SDK_INT >= 30) {
        c.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE)?.let { it.lower to it.upper }
    } else {
        null
    }

    init {
        val map = c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        yuvSizes = map?.getOutputSizes(ImageFormat.YUV_420_888).orEmpty().map {
            YuvSize(it.width, it.height, map!!.getOutputMinFrameDuration(ImageFormat.YUV_420_888, it))
        }.sortedByDescending { it.pixels }
        previewSizes = map?.getOutputSizes(SurfaceTexture::class.java).orEmpty().map { it.width to it.height }
    }

    val isBack: Boolean get() = facing == CameraMetadata.LENS_FACING_BACK

    fun supports(key: CaptureRequest.Key<*>): Boolean = requestKeys.isEmpty() || key.name in requestKeys

    /** Taille d'aperçu : même rapport d'aspect, ≤ 1920×1080 ; null si aucune. */
    fun previewSizeFor(w: Int, h: Int): Pair<Int, Int>? =
        previewSizes.filter { it.first.toLong() * h == it.second.toLong() * w && it.first <= 1920 && it.second <= 1080 }
            .maxByOrNull { it.first.toLong() * it.second }

    /** Description complète pour probe.json. */
    fun toJson(): JsonObj {
        val map = c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        val yuv = yuvSizes.map { y ->
            val stall = try {
                map?.getOutputStallDuration(ImageFormat.YUV_420_888, android.util.Size(y.width, y.height))
            } catch (e: IllegalArgumentException) {
                null
            }
            JsonObj().put("width", y.width).put("height", y.height)
                .put("min_frame_duration_ns", y.minFrameDurationNs)
                .put("max_fps", if (y.minFrameDurationNs > 0) 1e9 / y.minFrameDurationNs else null)
                .put("stall_ns", stall)
        }
        val highSpeed = try {
            map?.highSpeedVideoSizes.orEmpty().map { s ->
                JsonObj().put("width", s.width).put("height", s.height)
                    .put("fps_ranges", map!!.getHighSpeedVideoFpsRangesFor(s).map { "[${it.lower},${it.upper}]" })
            }
        } catch (e: Exception) {
            emptyList()
        }
        val active = c.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE)
        val pixelArray = c.get(CameraCharacteristics.SENSOR_INFO_PIXEL_ARRAY_SIZE)
        val physSize = c.get(CameraCharacteristics.SENSOR_INFO_PHYSICAL_SIZE)
        return JsonObj()
            .put("id", id)
            .put("facing", when (facing) {
                CameraMetadata.LENS_FACING_BACK -> "back"
                CameraMetadata.LENS_FACING_FRONT -> "front"
                CameraMetadata.LENS_FACING_EXTERNAL -> "external"
                else -> null
            })
            .put("hardware_level", c.get(CameraCharacteristics.INFO_SUPPORTED_HARDWARE_LEVEL))
            .put("capabilities", capabilities.map { capabilityName(it) })
            .put("physical_ids", c.physicalCameraIds.toList())
            .put("sensor_orientation", sensorOrientation)
            .put("pixel_array", pixelArray?.let { "${it.width}x${it.height}" })
            .put("active_array", active?.let { "${it.left},${it.top},${it.width()}x${it.height()}" })
            .put("physical_size_mm", physSize?.let { "${it.width}x${it.height}" })
            .put("focal_lengths_mm", c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS)?.map { it.toDouble() })
            .put("apertures", c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_APERTURES)?.map { it.toDouble() })
            .put("min_focus_distance_diopters", minFocusDistance?.toDouble())
            .put("hyperfocal_distance_diopters", c.get(CameraCharacteristics.LENS_INFO_HYPERFOCAL_DISTANCE)?.toDouble())
            .put("focus_distance_calibration", c.get(CameraCharacteristics.LENS_INFO_FOCUS_DISTANCE_CALIBRATION))
            .put("exposure_range_ns", exposureRange?.let { listOf(it.first, it.second) })
            .put("iso_range", isoRange?.let { listOf(it.first, it.second) })
            .put("max_analog_iso", c.get(CameraCharacteristics.SENSOR_MAX_ANALOG_SENSITIVITY))
            .put("max_frame_duration_ns", c.get(CameraCharacteristics.SENSOR_INFO_MAX_FRAME_DURATION))
            .put("timestamp_source", when (timestampSource) {
                CameraMetadata.SENSOR_INFO_TIMESTAMP_SOURCE_REALTIME -> "REALTIME"
                CameraMetadata.SENSOR_INFO_TIMESTAMP_SOURCE_UNKNOWN -> "UNKNOWN"
                else -> null
            })
            .put("ae_fps_ranges", aeRanges.map { it.toString() })
            .put("ae_modes", aeModes)
            .put("ae_lock_available", aeLockAvailable)
            .put("awb_modes", awbModes)
            .put("awb_lock_available", awbLockAvailable)
            .put("af_modes", afModes.map { afModeName(it) })
            .put("max_af_regions", c.get(CameraCharacteristics.CONTROL_MAX_REGIONS_AF))
            .put("video_stabilization_modes", vstabModes.map { stabName(it) })
            .put("ois_modes", oisModes.map { if (it == 0) "OFF" else if (it == 1) "ON" else "?$it" })
            .put("noise_reduction_modes", nrModes.map { nrName(it) })
            .put("edge_modes", edgeModes.map { edgeName(it) })
            .put("distortion_correction_modes", distortionModes.map { distortionName(it) })
            .put("zoom_ratio_range", zoomRange?.let { listOf(it.first.toDouble(), it.second.toDouble()) })
            .put("yuv_420_888_sizes", yuv)
            .put("high_speed_video", highSpeed)
            .put("preview_sizes", previewSizes.map { "${it.first}x${it.second}" })
    }

    companion object {
        fun probeAll(manager: CameraManager): List<CameraCaps> = manager.cameraIdList.mapNotNull { id ->
            try {
                CameraCaps(id, manager.getCameraCharacteristics(id))
            } catch (e: Exception) {
                null
            }
        }

        fun capabilityName(c: Int): String = when (c) {
            0 -> "BACKWARD_COMPATIBLE"
            1 -> "MANUAL_SENSOR"
            2 -> "MANUAL_POST_PROCESSING"
            3 -> "RAW"
            4 -> "PRIVATE_REPROCESSING"
            5 -> "READ_SENSOR_SETTINGS"
            6 -> "BURST_CAPTURE"
            7 -> "YUV_REPROCESSING"
            8 -> "DEPTH_OUTPUT"
            9 -> "CONSTRAINED_HIGH_SPEED_VIDEO"
            10 -> "MOTION_TRACKING"
            11 -> "LOGICAL_MULTI_CAMERA"
            12 -> "MONOCHROME"
            13 -> "SECURE_IMAGE_DATA"
            14 -> "SYSTEM_CAMERA"
            15 -> "OFFLINE_PROCESSING"
            16 -> "ULTRA_HIGH_RESOLUTION_SENSOR"
            17 -> "REMOSAIC_REPROCESSING"
            18 -> "DYNAMIC_RANGE_TEN_BIT"
            19 -> "STREAM_USE_CASE"
            20 -> "COLOR_SPACE_PROFILES"
            else -> "CAPABILITY_$c"
        }

        fun afModeName(m: Int): String = when (m) {
            0 -> "OFF"
            1 -> "AUTO"
            2 -> "MACRO"
            3 -> "CONTINUOUS_VIDEO"
            4 -> "CONTINUOUS_PICTURE"
            5 -> "EDOF"
            else -> "?$m"
        }

        fun nrName(m: Int): String = when (m) {
            0 -> "OFF"
            1 -> "FAST"
            2 -> "HIGH_QUALITY"
            3 -> "MINIMAL"
            4 -> "ZERO_SHUTTER_LAG"
            else -> "?$m"
        }

        fun edgeName(m: Int): String = when (m) {
            0 -> "OFF"
            1 -> "FAST"
            2 -> "HIGH_QUALITY"
            3 -> "ZERO_SHUTTER_LAG"
            else -> "?$m"
        }

        fun distortionName(m: Int): String = when (m) {
            0 -> "OFF"
            1 -> "FAST"
            2 -> "HIGH_QUALITY"
            else -> "?$m"
        }

        fun stabName(m: Int): String = when (m) {
            0 -> "OFF"
            1 -> "ON"
            2 -> "PREVIEW_STABILIZATION"
            else -> "?$m"
        }
    }
}
