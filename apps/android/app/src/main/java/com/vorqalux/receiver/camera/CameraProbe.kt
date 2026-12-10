package com.vorqalux.receiver.camera

import android.graphics.ImageFormat
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.os.Build

/** Capacités exactes d'une caméra, lues dans CameraCharacteristics (aucune valeur présumée). */
data class CameraInfo(
    val id: String,
    val facing: Int?,
    val hardwareLevel: Int?,
    val capabilities: List<Int>,
    val sensorOrientation: Int,
    val activeArray: android.graphics.Rect?,
    val pixelArray: Size2?,
    val yuvSizes: List<YuvSize>,
    val previewSizes: List<Size2>,
    val highSpeedSizes: List<Size2>,
    val aeFpsRanges: List<FpsRange>,
    val exposureRangeNs: Pair<Long, Long>?,
    val isoRange: Pair<Int, Int>?,
    val maxFrameDurationNs: Long?,
    val minFocusDistanceDiopters: Float?,
    val focalLengthsMm: List<Float>,
    val afModes: List<Int>,
    val aeModes: List<Int>,
    val videoStabilizationModes: List<Int>,
    val oisModes: List<Int>,
    val noiseReductionModes: List<Int>,
    val edgeModes: List<Int>,
    val timestampSource: Int?,
    val aeLockAvailable: Boolean,
    val awbLockAvailable: Boolean,
    val maxAfRegions: Int,
    val physicalCameraIds: List<String>,
    val requestKeys: Set<String>,
    val zoomRatioRange: Pair<Float, Float>?,
    val flashAvailable: Boolean,
) {
    val isBack: Boolean get() = facing == CameraMetadata.LENS_FACING_BACK
    val isFront: Boolean get() = facing == CameraMetadata.LENS_FACING_FRONT
    val manualSensor: Boolean get() = CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_MANUAL_SENSOR in capabilities
    /** LOGICAL_MULTI_CAMERA (valeur 11, constante API 28 ; la liste est lue telle quelle). */
    val logicalMultiCamera: Boolean get() = 11 in capabilities

    /** Modes candidats réellement annoncés. */
    val modes: List<CaptureMode> by lazy { CaptureModes.candidates(yuvSizes, aeFpsRanges) }

    fun supportsRequestKey(key: CaptureRequest.Key<*>): Boolean = requestKeys.isEmpty() || key.name in requestKeys

    val facingLabel: String
        get() = when (facing) {
            CameraMetadata.LENS_FACING_BACK -> "arrière"
            CameraMetadata.LENS_FACING_FRONT -> "avant"
            CameraMetadata.LENS_FACING_EXTERNAL -> "externe"
            else -> "inconnue"
        }

    val title: String
        get() = "Caméra $id ($facingLabel" + (focalLengthsMm.firstOrNull()?.let { ", f = ${com.vorqalux.receiver.core.Format.number(it.toDouble(), 2)} mm" } ?: "") + ")"

    companion object {
        fun hardwareLevelName(l: Int?): String = when (l) {
            CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_LEGACY -> "LEGACY"
            CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_LIMITED -> "LIMITED"
            CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_FULL -> "FULL"
            CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_3 -> "LEVEL_3"
            CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_EXTERNAL -> "EXTERNAL"
            null -> "-"
            else -> "?$l"
        }

        fun capabilityName(c: Int): String = when (c) {
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_BACKWARD_COMPATIBLE -> "BACKWARD_COMPATIBLE"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_MANUAL_SENSOR -> "MANUAL_SENSOR"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_MANUAL_POST_PROCESSING -> "MANUAL_POST_PROCESSING"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_RAW -> "RAW"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_PRIVATE_REPROCESSING -> "PRIVATE_REPROCESSING"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_READ_SENSOR_SETTINGS -> "READ_SENSOR_SETTINGS"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_BURST_CAPTURE -> "BURST_CAPTURE"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_YUV_REPROCESSING -> "YUV_REPROCESSING"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_DEPTH_OUTPUT -> "DEPTH_OUTPUT"
            CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_CONSTRAINED_HIGH_SPEED_VIDEO -> "CONSTRAINED_HIGH_SPEED_VIDEO"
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

        fun timestampSourceName(t: Int?): String = when (t) {
            CameraMetadata.SENSOR_INFO_TIMESTAMP_SOURCE_UNKNOWN -> "UNKNOWN (horloge capteur non comparable)"
            CameraMetadata.SENSOR_INFO_TIMESTAMP_SOURCE_REALTIME -> "REALTIME (elapsedRealtimeNanos)"
            null -> "-"
            else -> "?$t"
        }

        fun afModeName(m: Int): String = when (m) {
            CameraMetadata.CONTROL_AF_MODE_OFF -> "OFF"
            CameraMetadata.CONTROL_AF_MODE_AUTO -> "AUTO"
            CameraMetadata.CONTROL_AF_MODE_MACRO -> "MACRO"
            CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO -> "CONTINUOUS_VIDEO"
            CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_PICTURE -> "CONTINUOUS_PICTURE"
            CameraMetadata.CONTROL_AF_MODE_EDOF -> "EDOF"
            else -> "?$m"
        }

        fun offFastHqName(m: Int): String = when (m) {
            0 -> "OFF"
            1 -> "FAST"
            2 -> "HIGH_QUALITY"
            3 -> "MINIMAL/ZSL"
            4 -> "ZERO_SHUTTER_LAG"
            else -> "?$m"
        }

        fun stabilizationName(m: Int): String = when (m) {
            0 -> "OFF"
            1 -> "ON"
            2 -> "PREVIEW_STABILIZATION"
            else -> "?$m"
        }

        /** Lit toutes les caméras annoncées par CameraManager. */
        fun probeAll(manager: CameraManager): List<CameraInfo> =
            manager.cameraIdList.mapNotNull { id ->
                try {
                    probe(id, manager.getCameraCharacteristics(id))
                } catch (e: Exception) {
                    null
                }
            }

        fun probe(id: String, c: CameraCharacteristics): CameraInfo {
            val map = c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
            val yuv = map?.getOutputSizes(ImageFormat.YUV_420_888).orEmpty().map { s ->
                YuvSize(Size2(s.width, s.height), map!!.getOutputMinFrameDuration(ImageFormat.YUV_420_888, s))
            }.sortedByDescending { it.size.pixels }
            val preview = map?.getOutputSizes(SurfaceTexture::class.java).orEmpty().map { Size2(it.width, it.height) }
            val highSpeed = try {
                map?.highSpeedVideoSizes.orEmpty().map { Size2(it.width, it.height) }
            } catch (e: Exception) {
                emptyList()
            }
            val exposure = c.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE)
            val iso = c.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE)
            val pixelArray = c.get(CameraCharacteristics.SENSOR_INFO_PIXEL_ARRAY_SIZE)
            val physical = if (Build.VERSION.SDK_INT >= 28) c.physicalCameraIds.toList() else emptyList()
            val zoom = if (Build.VERSION.SDK_INT >= 30) {
                c.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE)?.let { it.lower to it.upper }
            } else {
                null
            }
            return CameraInfo(
                id = id,
                facing = c.get(CameraCharacteristics.LENS_FACING),
                hardwareLevel = c.get(CameraCharacteristics.INFO_SUPPORTED_HARDWARE_LEVEL),
                capabilities = c.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES)?.toList().orEmpty(),
                sensorOrientation = c.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 0,
                activeArray = c.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE),
                pixelArray = pixelArray?.let { Size2(it.width, it.height) },
                yuvSizes = yuv,
                previewSizes = preview,
                highSpeedSizes = highSpeed,
                aeFpsRanges = c.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES)
                    ?.map { FpsRange(it.lower, it.upper) }.orEmpty(),
                exposureRangeNs = exposure?.let { it.lower to it.upper },
                isoRange = iso?.let { it.lower to it.upper },
                maxFrameDurationNs = c.get(CameraCharacteristics.SENSOR_INFO_MAX_FRAME_DURATION),
                minFocusDistanceDiopters = c.get(CameraCharacteristics.LENS_INFO_MINIMUM_FOCUS_DISTANCE),
                focalLengthsMm = c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS)?.toList().orEmpty(),
                afModes = c.get(CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES)?.toList().orEmpty(),
                aeModes = c.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_MODES)?.toList().orEmpty(),
                videoStabilizationModes = c.get(CameraCharacteristics.CONTROL_AVAILABLE_VIDEO_STABILIZATION_MODES)
                    ?.toList().orEmpty(),
                oisModes = c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_OPTICAL_STABILIZATION)?.toList().orEmpty(),
                noiseReductionModes = c.get(CameraCharacteristics.NOISE_REDUCTION_AVAILABLE_NOISE_REDUCTION_MODES)
                    ?.toList().orEmpty(),
                edgeModes = c.get(CameraCharacteristics.EDGE_AVAILABLE_EDGE_MODES)?.toList().orEmpty(),
                timestampSource = c.get(CameraCharacteristics.SENSOR_INFO_TIMESTAMP_SOURCE),
                aeLockAvailable = c.get(CameraCharacteristics.CONTROL_AE_LOCK_AVAILABLE) == true,
                awbLockAvailable = c.get(CameraCharacteristics.CONTROL_AWB_LOCK_AVAILABLE) == true,
                maxAfRegions = c.get(CameraCharacteristics.CONTROL_MAX_REGIONS_AF) ?: 0,
                physicalCameraIds = physical,
                requestKeys = c.availableCaptureRequestKeys.map { it.name }.toSet(),
                zoomRatioRange = zoom,
                flashAvailable = c.get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true,
            )
        }

        /**
         * Caméra par défaut : la première caméra arrière de la liste (caméra principale par
         * convention Android) offrant au moins un mode candidat ; sinon la première avec un mode.
         */
        fun defaultCamera(cameras: List<CameraInfo>): CameraInfo? =
            cameras.firstOrNull { it.isBack && it.modes.isNotEmpty() } ?: cameras.firstOrNull { it.modes.isNotEmpty() }
    }
}
