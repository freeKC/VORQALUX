package com.vorqalux.receiver.engine

import android.content.Context
import android.os.StatFs
import androidx.core.content.edit
import com.vorqalux.receiver.camera.CaptureModes
import com.vorqalux.receiver.camera.ExposureCapController
import com.vorqalux.receiver.camera.ManualExposure
import com.vorqalux.receiver.camera.ReceptionMode
import java.io.File

/** Réglages persistés (préférences privées, exclues de toute sauvegarde). */
data class Settings(
    val receptionMode: ReceptionMode = ReceptionMode.AUTO,
    val modeId: String = CaptureModes.DEFAULT_ID,
    /** Caméra choisie ; null = caméra arrière principale. */
    val cameraId: String? = null,
    val manualExposureNs: Long = ManualExposure.CANDIDATES_NS[1],
    /** ISO manuel imposé ; null = calculé depuis l'auto-exposition. */
    val manualIso: Int? = null,
    /**
     * Plafond de pose des modes automatiques (ns) ; null = auto-exposition libre ;
     * [ExposureCapController.AUTO_CAP_NS] = automatique selon le secteur (1/100 s en 50 Hz,
     * 1/120 s en 60 Hz), le défaut (constat de l'essai physique 2 : 20 ms de pose mélangent deux
     * états de 50 ms).
     */
    val exposureCapNs: Long? = ExposureCapController.DEFAULT_CAP_NS,
    /** Traces de diagnostic JSONL (opt-in, locales). */
    val traceEnabled: Boolean = false,
    /** Enregistreur d'images caméra (diagnostic opt-in, local) : une image sur N, au plus M. */
    val frameDumpEnabled: Boolean = false,
    val frameDumpEveryN: Int = FrameDumps.DEFAULT_EVERY_N,
    val frameDumpMax: Int = FrameDumps.DEFAULT_MAX,
    /** Plafond de stockage des sessions ; null = espace libre réel. */
    val storageCapBytes: Long? = null,
    val flickerWarningAcknowledged: Boolean = false,
)

class SettingsStore(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences("vq_settings", Context.MODE_PRIVATE)

    fun load(): Settings = Settings(
        receptionMode = prefs.getString("reception_mode", null)
            ?.let { runCatching { ReceptionMode.valueOf(it) }.getOrNull() } ?: ReceptionMode.AUTO,
        modeId = prefs.getString("mode_id", null) ?: CaptureModes.DEFAULT_ID,
        cameraId = prefs.getString("camera_id", null),
        manualExposureNs = prefs.getLong("manual_exposure_ns", ManualExposure.CANDIDATES_NS[1]),
        manualIso = prefs.getInt("manual_iso", -1).takeIf { it > 0 },
        exposureCapNs = ExposureCapController.storedCap(
            if (prefs.contains("exposure_cap_ns")) prefs.getLong("exposure_cap_ns", -1L) else null,
            legacy = !prefs.contains("exposure_cap_v2"),
        ),
        traceEnabled = prefs.getBoolean("trace_enabled", false),
        frameDumpEnabled = prefs.getBoolean("frame_dump_enabled", false),
        frameDumpEveryN = FrameDumps.sanitizeEveryN(prefs.getInt("frame_dump_every_n", FrameDumps.DEFAULT_EVERY_N)),
        frameDumpMax = FrameDumps.sanitizeMax(prefs.getInt("frame_dump_max", FrameDumps.DEFAULT_MAX)),
        storageCapBytes = prefs.getLong("storage_cap_bytes", -1L).takeIf { it > 0 },
        flickerWarningAcknowledged = prefs.getBoolean("flicker_ack", false),
    )

    fun save(s: Settings) {
        prefs.edit {
            putString("reception_mode", s.receptionMode.name)
            putString("mode_id", s.modeId)
            putString("camera_id", s.cameraId)
            putLong("manual_exposure_ns", s.manualExposureNs)
            putInt("manual_iso", s.manualIso ?: -1)
            putLong("exposure_cap_ns", s.exposureCapNs ?: -1L)
            // Valeur écrite par cette version : 1/120 s y est un choix explicite (voir storedCap).
            putBoolean("exposure_cap_v2", true)
            putBoolean("trace_enabled", s.traceEnabled)
            putBoolean("frame_dump_enabled", s.frameDumpEnabled)
            putInt("frame_dump_every_n", s.frameDumpEveryN)
            putInt("frame_dump_max", s.frameDumpMax)
            putLong("storage_cap_bytes", s.storageCapBytes ?: -1L)
            putBoolean("flicker_ack", s.flickerWarningAcknowledged)
        }
    }
}

/** Emplacements de stockage privés de l'application. */
class AppStorage(context: Context) {
    /** Magasin des sessions : répertoire privé interne (inaccessible aux autres applications). */
    val storeDir: File = File(context.filesDir, "receiver")

    /** Traces JSONL de diagnostic (opt-in). */
    val traceDir: File = File(context.filesDir, "diagnostics")

    /** Images caméra de diagnostic (opt-in) : un sous-dossier horodaté par enregistrement. */
    val framesDir: File = File(traceDir, "frames")

    /** Espace libre réel du volume du magasin (StatFs), en octets. */
    fun freeBytes(): Long {
        val dir = if (storeDir.exists()) storeDir else storeDir.parentFile ?: storeDir
        return try {
            StatFs(dir.absolutePath).availableBytes
        } catch (e: IllegalArgumentException) {
            -1L
        }
    }

    fun totalBytes(): Long {
        val dir = if (storeDir.exists()) storeDir else storeDir.parentFile ?: storeDir
        return try {
            StatFs(dir.absolutePath).totalBytes
        } catch (e: IllegalArgumentException) {
            -1L
        }
    }

    fun traceFiles(): List<File> =
        traceDir.listFiles { f -> f.isFile && f.name.endsWith(".jsonl") }?.sortedByDescending { it.lastModified() }.orEmpty()
}

/** Plafonds de stockage proposés dans les réglages. */
object StorageCaps {
    private const val GIB = 1024L * 1024L * 1024L
    val OPTIONS: List<Long?> = listOf(null, 1 * GIB, 4 * GIB, 16 * GIB, 64 * GIB)
}
