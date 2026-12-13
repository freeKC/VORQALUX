package com.vorqalux.receiver.tx

import java.util.Locale
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.round

/**
 * Cadence de l'écran et durées d'état (fonctions pures, testées en JVM).
 *
 * La tenue d'un état est tenue en TEMPS : la durée demandée est convertie en nombre entier de
 * rafraîchissements d'après la cadence MESURÉE (intervalles entre synchronisations verticales
 * successives de `Choreographer`), pas d'après la fréquence annoncée. Le cœur natif fait la même
 * conversion (`crates/ffi-tx/src/settings.rs`, `hold_for`) et sa valeur fait foi ; celle-ci sert à
 * l'affichage et aux contrôles avant le démarrage.
 */
object TxCadence {
    /** Intervalles mesurés au moins pour conclure. */
    const val MIN_INTERVALS = 30

    /** Écart relatif toléré entre cadence mesurée et mode d'affichage relu. */
    const val MODE_TOLERANCE = 0.02

    /**
     * Mesure : cadence (Hz) d'après la moyenne des intervalles gardés, médiane, intervalles gardés,
     * intervalles écartés (au-delà de 1,5 fois la médiane : rafraîchissement manqué ; en deçà de
     * 0,5 fois : rappel en double), écart au 95ᵉ centile en pour cent de la médiane.
     */
    data class Measure(val hz: Double, val medianNs: Long, val kept: Int, val rejected: Int, val p95DeviationPct: Double)

    /** Cadence d'après des instants de synchronisation verticale successifs (ns), ou null si trop peu. */
    fun measure(frameTimesNs: List<Long>): Measure? {
        if (frameTimesNs.size < 2) return null
        val intervals = frameTimesNs.zipWithNext { a, b -> b - a }.filter { it > 0 }
        if (intervals.size < MIN_INTERVALS) return null
        val sorted = intervals.sorted()
        val median = sorted[sorted.size / 2]
        val kept = intervals.filter { it >= median / 2 && it <= median * 3 / 2 }
        if (kept.size < MIN_INTERVALS) return null
        val mean = kept.average()
        val dev = kept.map { abs(it - median).toDouble() / median * 100.0 }.sorted()
        val p95 = dev[((dev.size - 1) * 0.95).toInt()]
        return Measure(1e9 / mean, median, kept.size, intervals.size - kept.size, p95)
    }

    /**
     * Tenue (rafraîchissements par état) qui donne au moins [stateMs] à [hz] : multiple entier le
     * plus proche s'il est à moins de 2 % d'une période, sinon l'arrondi supérieur ; au moins 1.
     * Même règle que le cœur natif.
     */
    fun holdFor(stateMs: Double, hz: Double): Int {
        require(stateMs.isFinite() && stateMs > 0) { "durée d'état $stateMs invalide" }
        require(hz.isFinite() && hz > 1.0 && hz <= 1000.0) { "fréquence $hz invalide" }
        val x = stateMs * hz / 1000.0
        val r = round(x)
        val h = if (abs(x - r) < 0.02) r else ceil(x)
        return maxOf(1.0, h).toInt()
    }

    /** Durée effective d'un état (ms) pour [hold] rafraîchissements à [hz]. */
    fun effectiveMs(hold: Int, hz: Double): Double = 1000.0 * hold / hz

    /** Vrai si la cadence mesurée correspond au mode d'affichage relu (à 2 % près). */
    fun consistent(measuredHz: Double, modeHz: Double): Boolean = abs(measuredHz - modeHz) <= MODE_TOLERANCE * modeHz

    /** Mode d'affichage (identifiant, taille physique, fréquence). */
    data class ModeInfo(val id: Int, val width: Int, val height: Int, val hz: Float)

    /**
     * Mode à demander : même taille physique que le mode courant (la résolution n'est jamais
     * changée par l'application), fréquence la plus haute ; le mode courant si aucun autre.
     */
    fun pickMode(modes: List<ModeInfo>, current: ModeInfo): ModeInfo =
        modes.filter { it.width == current.width && it.height == current.height }
            .maxWithOrNull(compareBy<ModeInfo> { it.hz }.thenBy { if (it.id == current.id) 1 else 0 })
            ?: current

    /** « 50 ms », « 55,6 ms ». */
    fun formatMs(ms: Double): String =
        if (abs(ms - round(ms)) < 1e-9) "${round(ms).toLong()} ms" else String.format(Locale.FRANCE, "%.1f ms", ms)

    /** « 120,0 Hz ». */
    fun formatHz(hz: Double): String = String.format(Locale.FRANCE, "%.1f Hz", hz)
}
