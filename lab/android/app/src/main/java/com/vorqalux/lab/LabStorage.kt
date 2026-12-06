package com.vorqalux.lab

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import java.io.File

/**
 * Emplacements des jeux de captures, plafond disque, état publié (status.json + logcat).
 * Le plafond s'applique à la somme des deux emplacements (interne et externe propre).
 */
class LabStorage(private val ctx: Context) {
    private val prefs = ctx.getSharedPreferences("vqlab", Context.MODE_PRIVATE)

    fun root(kind: StorageKind): File? = when (kind) {
        StorageKind.INTERNAL -> File(ctx.filesDir, "captures")
        StorageKind.EXTERNAL -> ctx.getExternalFilesDir(null)?.let { File(it, "captures") }
    }

    var capBytes: Long
        get() = prefs.getLong("cap_bytes", DiskBudget.DEFAULT_CAP_MIB shl 20)
        set(v) {
            prefs.edit().putLong("cap_bytes", v).apply()
        }

    /** Octets occupés par tous les jeux (les deux emplacements). */
    fun usedBytes(): Long = StorageKind.values().sumOf { k -> root(k)?.let { dirSize(it) } ?: 0L }

    fun usableBytes(kind: StorageKind): Long = (root(kind)?.let { r -> r.mkdirs(); r.usableSpace }) ?: 0L

    fun setDir(kind: StorageKind, name: String): File? = root(kind)?.let { File(it, name) }

    /** Le jeu existe-t-il dans l'un des emplacements ? */
    fun exists(name: String): Boolean = StorageKind.values().any { k -> setDir(k, name)?.exists() == true }

    /** Supprime un jeu (ou tous avec « all ») ; rend le nombre de jeux supprimés et les octets libérés. */
    fun delete(name: String): Pair<Int, Long> {
        var n = 0
        var bytes = 0L
        for (k in StorageKind.values()) {
            val r = root(k) ?: continue
            val targets = if (name == "all") r.listFiles()?.toList().orEmpty() else listOf(File(r, name))
            for (t in targets) {
                if (!t.exists()) continue
                bytes += dirSize(t)
                if (t.deleteRecursively()) n++
            }
        }
        return n to bytes
    }

    /** Liste des jeux présents : nom, emplacement, octets, complet (meta.json présent). */
    fun list(): List<JsonObj> {
        val out = mutableListOf<JsonObj>()
        for (k in StorageKind.values()) {
            val r = root(k) ?: continue
            for (d in r.listFiles()?.sortedBy { it.name }.orEmpty()) {
                if (!d.isDirectory) continue
                out += JsonObj().put("set", d.name).put("storage", k.label).put("path", d.absolutePath)
                    .put("bytes", dirSize(d)).put("complete", File(d, CaptureFormat.META).isFile)
            }
        }
        return out
    }

    /** Écrit un fichier de façon atomique (fichier temporaire puis renommage). */
    fun writeAtomic(f: File, text: String) {
        f.parentFile?.mkdirs()
        val tmp = File(f.parentFile, ".${f.name}.tmp")
        tmp.writeText(text, Charsets.UTF_8)
        if (!tmp.renameTo(f)) {
            f.delete()
            tmp.renameTo(f)
        }
    }

    /** Publie un fichier de service dans files/ et dans le répertoire externe propre (lecture sans run-as). */
    fun publish(name: String, text: String) {
        writeAtomic(File(ctx.filesDir, name), text)
        ctx.getExternalFilesDir(null)?.let {
            try {
                writeAtomic(File(it, name), text)
            } catch (e: Exception) {
                Log.w(TAG, "écriture externe de $name impossible", e)
            }
        }
    }

    companion object {
        const val TAG = "VQLAB"

        fun dirSize(f: File): Long = if (f.isFile) f.length() else f.listFiles()?.sumOf { dirSize(it) } ?: 0L
    }
}

/** Mesures thermiques disponibles sans permission. */
object Thermal {
    fun snapshot(ctx: Context): JsonObj {
        val pm = ctx.getSystemService(PowerManager::class.java)
        val status = pm?.currentThermalStatus
        val headroom = if (Build.VERSION.SDK_INT >= 30) pm?.getThermalHeadroom(10)?.toDouble() else null
        val battery = if (Build.VERSION.SDK_INT >= 33) {
            ctx.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED), Context.RECEIVER_NOT_EXPORTED)
        } else {
            ctx.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        }
        val tempTenths = battery?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Int.MIN_VALUE)?.takeIf { it != Int.MIN_VALUE }
        return JsonObj()
            .put("elapsed_ms", SystemClock.elapsedRealtime())
            .put("thermal_status", status)
            .put("thermal_status_name", statusName(status))
            .put("thermal_headroom_10s", headroom)
            .put("battery_temp_c", tempTenths?.let { it / 10.0 })
    }

    fun statusName(s: Int?): String? = when (s) {
        null -> null
        PowerManager.THERMAL_STATUS_NONE -> "NONE"
        PowerManager.THERMAL_STATUS_LIGHT -> "LIGHT"
        PowerManager.THERMAL_STATUS_MODERATE -> "MODERATE"
        PowerManager.THERMAL_STATUS_SEVERE -> "SEVERE"
        PowerManager.THERMAL_STATUS_CRITICAL -> "CRITICAL"
        PowerManager.THERMAL_STATUS_EMERGENCY -> "EMERGENCY"
        PowerManager.THERMAL_STATUS_SHUTDOWN -> "SHUTDOWN"
        else -> "?$s"
    }
}
