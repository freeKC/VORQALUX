package com.vorqalux.receiver.core

import com.vorqalux.receiver.engine.DeviceReading

/**
 * Libellés de l'écran rapide (fonctions pures, testées en JVM). Aucune grandeur n'est inventée :
 * inconnu = `Format.UNKNOWN` (trait d'union).
 */
object FastDisplay {
    fun realtime(held: Boolean?): String = when (held) {
        true -> "tenu (aucun état perdu)"
        false -> "NON tenu (états perdus)"
        null -> Format.UNKNOWN
    }

    /** « 3 (dont 1 jamais vus) » ; abandons par étage entre parenthèses s'il y en a. */
    fun lostStates(c: FastCounters): String {
        val parts = mutableListOf<String>()
        if (c.statesNeverSeen > 0) parts += "${c.statesNeverSeen} jamais vus"
        if (c.abandonedBeforeCalibration > 0) parts += "${c.abandonedBeforeCalibration} avant étalonnage"
        if (c.abandonedBeforeLdpc > 0) parts += "${c.abandonedBeforeLdpc} avant LDPC"
        return Format.count(c.statesLost) + if (parts.isEmpty()) "" else " (" + parts.joinToString(", ") + ")"
    }

    /** « 1 200 soumises, 3 refusées (file pleine), 0 perdues par la caméra ». */
    fun frames(s: FastSnapshot): String {
        val f = s.frames
        val out = StringBuilder("${Format.count(f.submitted)} soumises")
        if (f.refusedQueueFull > 0) out.append(", ${Format.count(f.refusedQueueFull)} refusées (file pleine)")
        val evicted = s.pipeline.counters.evictedPredictedCovered
        if (evicted > 0) out.append(", ${Format.count(evicted)} retirées (couvertes)")
        out.append(", ${Format.count(f.cameraDropped)} perdues par la caméra")
        return out.toString()
    }

    /** Files : « moy. 0,4 / max 2 / 3 » pour chaque étage. */
    fun queues(q: FastQueues): String =
        listOf(q.input, q.calib, q.ldpc).joinToString("  ·  ") { "${Format.number(it.mean, 1)} / ${it.max} / ${it.capacity}" }

    fun thermal(status: Int?): String = when (status) {
        0 -> "normal"
        1 -> "léger"
        2 -> "modéré"
        3 -> "sévère"
        4 -> "critique"
        5 -> "urgence"
        6 -> "arrêt imminent"
        else -> Format.UNKNOWN
    }

    /**
     * « 82 %, 31,5 °C, 4,05 V, −850 mA, branché (USB), en charge » (valeurs lues, inconnues
     * omises). Le courant est affiché tel que lu (µA supposés) ; « branché » vient de
     * `EXTRA_PLUGGED`, « en charge » de `isCharging()`.
     */
    fun battery(d: DeviceReading?): String {
        if (d == null) return Format.UNKNOWN
        val parts = mutableListOf<String>()
        d.batteryLevelPct?.let { parts += "$it %" }
        d.batteryTemperatureDc?.let { parts += "${Format.number(it / 10.0, 1)} °C" }
        d.batteryVoltageMv?.let { parts += "${Format.number(it / 1000.0, 2)} V" }
        d.batteryCurrentUa?.let { parts += "${Format.number(it / 1000.0, 0)} mA" }
        pluggedName(d.plugged)?.let { parts += "branché ($it)" }
        if (d.charging == true) parts += "en charge"
        return if (parts.isEmpty()) Format.UNKNOWN else parts.joinToString(", ")
    }

    /** Source branchée (`EXTRA_PLUGGED`, masque de bits) ; null si aucune ou inconnue. */
    fun pluggedName(plugged: Int?): String? {
        if (plugged == null || plugged <= 0) return null
        val names = mutableListOf<String>()
        if (plugged and 1 != 0) names += "secteur"
        if (plugged and 2 != 0) names += "USB"
        if (plugged and 4 != 0) names += "sans fil"
        if (plugged and 8 != 0) names += "station"
        return if (names.isEmpty()) "source $plugged" else names.joinToString(" + ")
    }

    /** Vrai si le courant de batterie ne mesure PAS la consommation (câble branché, ou inconnu). */
    fun currentIsNotConsumption(plugged: Int?): Boolean = plugged == null || plugged != 0
}
