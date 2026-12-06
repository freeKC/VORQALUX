package com.vorqalux.receiver.engine

import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Enregistrement d'images présent sur le disque (dossier horodaté). */
data class FrameDumpDir(val name: String, val frames: Int, val bytes: Long)

/**
 * Budget disque d'un nouvel enregistrement : [bytes] octets au plus (0 = enregistrement non
 * démarré, [refusal] dit pourquoi).
 */
data class FrameDumpBudget(val bytes: Long, val refusal: String? = null)

/**
 * Enregistreur d'images caméra (diagnostic opt-in, désactivé par défaut, local) : réglages,
 * nommage des dossiers et inventaire. L'écriture elle-même est faite par le cœur natif
 * (nativeStartFrameDump) dans `filesDir/diagnostics/frames/<horodatage>/`. Pure (JVM).
 */
object FrameDumps {
    /** Pas d'échantillonnage proposés : une image démodulée sur N. */
    val EVERY_N_OPTIONS = listOf(1, 5, 10, 30)
    /** Nombres maximaux d'images proposés. */
    val MAX_OPTIONS = listOf(20, 100, 300, 1000)
    const val DEFAULT_EVERY_N = 10
    const val DEFAULT_MAX = 100
    /** Plafond natif d'un enregistrement (PGM + JSONL), voir framedump.rs. */
    const val NATIVE_MAX_BYTES = 1L shl 30
    /** Plafond du cumul de tous les enregistrements présents sous `diagnostics/frames`. */
    const val TOTAL_MAX_BYTES = 2L shl 30
    /**
     * Espace libre laissé au magasin des sessions : l'enregistrement ne consomme que ce qui
     * dépasse cette réserve (et le budget des sessions est calculé sans ce qu'il réserve).
     */
    const val FREE_RESERVE_BYTES = 1L shl 30
    /** En dessous (≈ 4 images 1080p), l'enregistrement n'est pas démarré. */
    const val MIN_START_BYTES = 8L shl 20
    /** Réserve par image pour sa ligne frames.jsonl (framedump.rs JSONL_RESERVE). */
    const val JSONL_RESERVE = 1024L

    fun sanitizeEveryN(n: Int): Int = if (n in EVERY_N_OPTIONS) n else DEFAULT_EVERY_N
    fun sanitizeMax(n: Int): Int = if (n in MAX_OPTIONS) n else DEFAULT_MAX

    /** Nom du dossier d'un enregistrement démarré à [date] (heure locale, tri chronologique). */
    fun dirName(date: Date): String = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(date)

    /** Octets d'un PGM P5 8 bits de [width]×[height] (en-tête compris). */
    fun pgmBytes(width: Int, height: Int): Long = "P5\n$width $height\n255\n".length + width.toLong() * height

    /** Octets au plus d'un enregistrement de [maxFrames] images, plafond natif compris. */
    fun maxBytes(width: Int, height: Int, maxFrames: Int): Long =
        minOf(NATIVE_MAX_BYTES, (pgmBytes(width, height) + JSONL_RESERVE) * maxFrames)

    /**
     * Budget d'un nouvel enregistrement : min(plafond natif, plafond global − cumul présent
     * [existingBytes], espace libre [freeBytes] − réserve). Espace libre inconnu (< 0) : refusé.
     */
    fun budget(existingBytes: Long, freeBytes: Long): FrameDumpBudget {
        if (freeBytes < 0) return FrameDumpBudget(0, "espace libre inconnu")
        val total = TOTAL_MAX_BYTES - existingBytes.coerceAtLeast(0)
        val free = freeBytes - FREE_RESERVE_BYTES
        val b = minOf(NATIVE_MAX_BYTES, total, free).coerceAtLeast(0)
        return when {
            b >= MIN_START_BYTES -> FrameDumpBudget(b)
            total < MIN_START_BYTES -> FrameDumpBudget(0, "plafond global de 2 Gio atteint par les enregistrements présents : les supprimer")
            else -> FrameDumpBudget(0, "espace libre insuffisant (1 Gio réservé aux sessions)")
        }
    }

    /** Enregistrements présents sous [root], du plus récent au plus ancien. */
    fun list(root: File): List<FrameDumpDir> =
        root.listFiles { f -> f.isDirectory }.orEmpty()
            .sortedByDescending { it.name }
            .map { d ->
                val files = d.listFiles { f -> f.isFile }.orEmpty()
                FrameDumpDir(d.name, files.count { it.name.endsWith(".pgm") }, files.sumOf { it.length() })
            }

    /** Supprime les enregistrements sous [root] sauf [keep] (enregistrement en cours). Rend le nombre supprimé. */
    fun deleteAll(root: File, keep: String?): Int {
        var n = 0
        for (d in root.listFiles { f -> f.isDirectory }.orEmpty()) {
            if (d.name == keep) continue
            if (d.deleteRecursively()) n++
        }
        return n
    }
}
