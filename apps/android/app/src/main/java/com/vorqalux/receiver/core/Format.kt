package com.vorqalux.receiver.core

import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToLong

/**
 * Mise en forme des grandeurs affichées (unités explicites, virgule décimale française).
 * Unités binaires : 1 Kio = 1024 o, 1 Mio = 1024 Kio, 1 Gio = 1024 Mio (DOSSIER §11).
 * Une valeur inconnue (`null`) s'affiche `Format.UNKNOWN` (trait d'union), jamais 0.
 */
object Format {
    const val UNKNOWN = "-"

    private fun decimal(value: Double, digits: Int): String =
        String.format(Locale.ROOT, "%.${digits}f", value).replace('.', ',')

    /** Taille en octets : « 512 o », « 1,50 Kio », « 12,3 Mio », « 1,00 Gio ». */
    fun bytes(n: Long?): String = bytesIn(n, english = false)

    /**
     * Taille en anglais, pour le parcours simple en anglais : « 512 B », « 1.50 KiB », « 12.3 MiB »,
     * « 1.00 GiB » (mêmes seuils et mêmes chiffres que [bytes], unités de l'émetteur Web anglais).
     */
    fun bytesEnglish(n: Long?): String = bytesIn(n, english = true)

    private fun bytesIn(n: Long?, english: Boolean): String {
        if (n == null) return UNKNOWN
        val a = abs(n.toDouble())
        val units = if (english) arrayOf("KiB", "MiB", "GiB", "TiB", "PiB") else arrayOf("Kio", "Mio", "Gio", "Tio", "Pio")
        if (a < 1024.0) return if (english) "$n B" else "$n o"
        var v = n.toDouble() / 1024.0
        var i = 0
        while (abs(v) >= 1024.0 && i < units.size - 1) {
            v /= 1024.0
            i++
        }
        val digits = when {
            abs(v) >= 100.0 -> 0
            abs(v) >= 10.0 -> 1
            else -> 2
        }
        val number = if (english) String.format(Locale.ROOT, "%.${digits}f", v) else decimal(v, digits)
        return "$number ${units[i]}"
    }

    /** Taille exacte avec séparateur de milliers : « 1 048 576 octets ». */
    fun exactBytes(n: Long?): String {
        if (n == null) return UNKNOWN
        val s = abs(n).toString()
        val grouped = s.reversed().chunked(3).joinToString(" ").reversed()
        return (if (n < 0) "-" else "") + grouped + " octets"
    }

    /** Compteur avec séparateur de milliers et unité facultative : « 24 520 paquets ». */
    fun count(n: Long?, unit: String? = null): String {
        if (n == null) return UNKNOWN
        val s = abs(n).toString().reversed().chunked(3).joinToString(" ").reversed()
        return (if (n < 0) "-" else "") + s + (unit?.let { " $it" } ?: "")
    }

    /** Débit en octets par seconde : « 12,3 Kio/s » ; inconnu : `Format.UNKNOWN`. */
    fun rate(bytesPerSecond: Double?): String {
        if (bytesPerSecond == null || bytesPerSecond.isNaN() || bytesPerSecond.isInfinite()) return UNKNOWN
        if (bytesPerSecond < 1024.0) return "${decimal(bytesPerSecond, 0)} o/s"
        return bytes(bytesPerSecond.roundToLong()) + "/s"
    }

    /** Pourcentage d'une fraction 0..1 : « 42,3 % ». */
    fun percent(fraction: Double?, digits: Int = 1): String {
        if (fraction == null || fraction.isNaN()) return UNKNOWN
        return "${decimal(fraction * 100.0, digits)} %"
    }

    /** Nombre décimal court : « 29,8 ». */
    fun number(v: Double?, digits: Int = 1): String =
        if (v == null || v.isNaN() || v.isInfinite()) UNKNOWN else decimal(v, digits)

    /** Durée : « 12 s », « 3 min 05 s », « 1 h 02 min 03 s ». */
    fun duration(ms: Long?): String {
        if (ms == null || ms < 0) return UNKNOWN
        val total = ms / 1000
        val h = total / 3600
        val m = (total % 3600) / 60
        val s = total % 60
        return when {
            h > 0 -> String.format(Locale.ROOT, "%d h %02d min %02d s", h, m, s)
            m > 0 -> String.format(Locale.ROOT, "%d min %02d s", m, s)
            else -> "$s s"
        }
    }

    /**
     * Estimation du temps restant à partir des octets restants et du débit utile moyen mesuré
     * par le cœur natif. « indéterminée » si le débit est inconnu ou nul (DOSSIER §8.1).
     */
    fun eta(remainingBytes: Long?, verifiedBytesPerSecond: Double?): String {
        if (remainingBytes == null || remainingBytes < 0) return "indéterminée"
        if (remainingBytes == 0L) return "0 s"
        if (verifiedBytesPerSecond == null || verifiedBytesPerSecond.isNaN() || verifiedBytesPerSecond <= 0.0) {
            return "indéterminée"
        }
        val seconds = remainingBytes / verifiedBytesPerSecond
        if (seconds > 365.0 * 24 * 3600) return "indéterminée"
        return "≈ " + duration((seconds * 1000.0).roundToLong())
    }

    /** Durée d'exposition en nanosecondes : « 1/120 s (8,33 ms) ». */
    fun exposure(ns: Long?): String {
        if (ns == null || ns <= 0) return UNKNOWN
        val ms = ns / 1e6
        val inv = 1e9 / ns
        return if (inv >= 1.5) "1/${inv.roundToLong()} s (${decimal(ms, 2)} ms)" else "${decimal(ms / 1000.0, 2)} s"
    }

    /** Durée en nanosecondes affichée en millisecondes : « 33,33 ms ». */
    fun nanosAsMs(ns: Long?): String = if (ns == null || ns < 0) UNKNOWN else "${decimal(ns / 1e6, 2)} ms"

    /** Durée courte en nanosecondes : « 85 µs » sous 1 ms, sinon « 33,33 ms ». */
    fun nanos(ns: Long?): String = when {
        ns == null || ns < 0 -> UNKNOWN
        ns < 1_000_000 -> "${decimal(ns / 1e3, if (ns < 10_000) 1 else 0)} µs"
        else -> nanosAsMs(ns)
    }

    /** Empreinte hexadécimale découpée en groupes de 8 pour la lecture. */
    fun groupedHex(hex: String): String = hex.chunked(8).joinToString(" ")
}
