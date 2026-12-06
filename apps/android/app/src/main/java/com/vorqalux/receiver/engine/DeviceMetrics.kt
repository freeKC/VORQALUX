package com.vorqalux.receiver.engine

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.Debug
import android.os.PowerManager
import android.os.Process
import android.os.SystemClock
import android.system.Os
import android.system.OsConstants
import android.util.Log
import androidx.core.content.ContextCompat
import com.vorqalux.receiver.core.DeviceState
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.core.jsonNumber
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.BufferedWriter
import java.io.File
import java.io.FileOutputStream
import java.io.OutputStreamWriter

/**
 * Relevé de l'appareil, une fois par seconde (directive du 2026-12-05, point F) : état et marge
 * thermiques (PowerManager), batterie (BatteryManager : courant instantané et moyen, compteur de
 * charge, tension, température, niveau, branchement), mémoire Java et native, temps CPU du
 * processus et de ses fils. Aucune valeur n'est estimée : illisible = `null`.
 *
 * Le courant est celui de la BATTERIE, pas celui du téléphone : branché (`EXTRA_PLUGGED` ≠ 0,
 * même charge suspendue), le chargeur fournit une partie (ou la totalité) de la consommation et la
 * mesure ne vaut plus consommation. « Branché » se lit dans [DeviceReading.plugged], jamais dans
 * `isCharging()` (faux sur un téléphone branché dont la charge est suspendue, par exemple par la
 * protection de la batterie à 85 %). Le signe et l'unité de `BATTERY_PROPERTY_CURRENT_NOW`
 * dépendent du constructeur (µA en principe ; certains appareils rendent des mA) : voir
 * [EnergyIntegrator.unitFactor].
 */
data class DeviceReading(
    val elapsedRealtimeNs: Long,
    val thermalStatus: Int?,
    /** `getThermalHeadroom(10)` : marge prévue à 10 s (1,0 = bridage sévère) ; API 30+. */
    val thermalHeadroom10s: Double?,
    val batteryCurrentUa: Long?,
    val batteryCurrentAvgUa: Long?,
    val batteryChargeCounterUah: Long?,
    val batteryVoltageMv: Long?,
    val batteryTemperatureDc: Long?,
    val batteryLevelPct: Long?,
    val charging: Boolean?,
    /** Source de courant branchée (`EXTRA_PLUGGED`) : 0 aucune, 1 secteur, 2 USB, 4 sans fil. */
    val plugged: Int?,
    val javaUsedBytes: Long,
    val javaMaxBytes: Long,
    val nativeHeapAllocatedBytes: Long,
    val nativeHeapSizeBytes: Long,
    /** PSS totale (Kio), relevée une fois sur [DeviceProbe.PSS_EVERY] (coûteuse) ; sinon null. */
    val pssKib: Long?,
    val processCpuMs: Long,
) {
    fun toDeviceState(): DeviceState = DeviceState(
        thermalStatus = thermalStatus,
        thermalHeadroom = thermalHeadroom10s,
        batteryCurrentUa = batteryCurrentUa,
        batteryVoltageMv = batteryVoltageMv,
        batteryTemperatureDc = batteryTemperatureDc,
        batteryLevelPct = batteryLevelPct,
        charging = charging,
        plugged = plugged,
    )

    /** Débranché (aucune source) : seul cas où le courant de batterie vaut consommation. */
    val unplugged: Boolean get() = plugged == 0
}

/** Lecture des grandeurs de l'appareil (appelée par le fil de mesure, jamais par le fil des images). */
class DeviceProbe(context: Context) {
    private val app = context.applicationContext
    private val power = app.getSystemService(PowerManager::class.java)
    private val battery = app.getSystemService(BatteryManager::class.java)
    private var count = 0L

    fun read(): DeviceReading {
        val rt = Runtime.getRuntime()
        val sticky: Intent? = try {
            ContextCompat.registerReceiver(app, null, IntentFilter(Intent.ACTION_BATTERY_CHANGED), ContextCompat.RECEIVER_NOT_EXPORTED)
        } catch (e: RuntimeException) {
            null
        }
        val pss = if (count++ % PSS_EVERY == 0L) {
            try {
                Debug.getPss()
            } catch (e: RuntimeException) {
                null
            }
        } else {
            null
        }
        return DeviceReading(
            elapsedRealtimeNs = SystemClock.elapsedRealtimeNanos(),
            thermalStatus = if (Build.VERSION.SDK_INT >= 29) power?.currentThermalStatus else null,
            thermalHeadroom10s = headroom(),
            batteryCurrentUa = prop(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW),
            batteryCurrentAvgUa = prop(BatteryManager.BATTERY_PROPERTY_CURRENT_AVERAGE),
            batteryChargeCounterUah = prop(BatteryManager.BATTERY_PROPERTY_CHARGE_COUNTER),
            batteryVoltageMv = sticky?.getIntExtra(BatteryManager.EXTRA_VOLTAGE, -1)?.takeIf { it > 0 }?.toLong(),
            batteryTemperatureDc = sticky?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Int.MIN_VALUE)
                ?.takeIf { it != Int.MIN_VALUE }?.toLong(),
            batteryLevelPct = prop(BatteryManager.BATTERY_PROPERTY_CAPACITY),
            charging = battery?.isCharging,
            plugged = sticky?.getIntExtra(BatteryManager.EXTRA_PLUGGED, -1)?.takeIf { it >= 0 },
            javaUsedBytes = rt.totalMemory() - rt.freeMemory(),
            javaMaxBytes = rt.maxMemory(),
            nativeHeapAllocatedBytes = Debug.getNativeHeapAllocatedSize(),
            nativeHeapSizeBytes = Debug.getNativeHeapSize(),
            pssKib = pss,
            processCpuMs = Process.getElapsedCpuTime(),
        )
    }

    private fun headroom(): Double? {
        if (Build.VERSION.SDK_INT < 30) return null
        return try {
            power?.getThermalHeadroom(10)?.toDouble()?.takeIf { it.isFinite() }
        } catch (e: RuntimeException) {
            null
        }
    }

    /** Propriété de BatteryManager ; `Int.MIN_VALUE` ou `Long.MIN_VALUE` (non prise en charge) = null. */
    private fun prop(id: Int): Long? {
        val b = battery ?: return null
        val v = b.getLongProperty(id)
        return if (v == Long.MIN_VALUE || v == Int.MIN_VALUE.toLong()) null else v
    }

    companion object {
        /** PSS relevée une seconde sur dix (Debug.getPss lit smaps). */
        const val PSS_EVERY = 10L
    }
}

/** Temps CPU d'un fil (`/proc/self/task/<tid>/stat`). */
data class ThreadStat(val tid: Int, val name: String, val ticks: Long)

/**
 * Temps CPU par fil du processus, lu dans `/proc/self/task/<tid>/stat` (accessible au processus
 * lui-même) ; agrégé par nom de fil. Lecture d'une soixantaine de petits fichiers par seconde, sur
 * le fil de mesure.
 */
class ThreadCpuSampler {
    private val ticksPerS: Long = try {
        Os.sysconf(OsConstants._SC_CLK_TCK).takeIf { it > 0 } ?: 100L
    } catch (e: Exception) {
        100L
    }
    private var last: Map<Int, ThreadStat> = emptyMap()
    private var lastNs = 0L

    /** Fils : nom, nombre, temps cumulé (ms), cœurs équivalents depuis l'appel précédent. */
    fun sample(): List<ThreadCpu> {
        val now = SystemClock.elapsedRealtimeNanos()
        val cur = HashMap<Int, ThreadStat>()
        val dirs = File("/proc/self/task").listFiles() ?: return emptyList()
        for (d in dirs) {
            val tid = d.name.toIntOrNull() ?: continue
            val line = try {
                File(d, "stat").readText()
            } catch (e: Exception) {
                continue
            }
            parseStat(tid, line)?.let { cur[tid] = it }
        }
        val dtS = if (lastNs > 0) (now - lastNs) / 1e9 else null
        val out = aggregate(cur.values, last, ticksPerS, dtS)
        last = cur
        lastNs = now
        return out
    }

    companion object {
        /**
         * Analyse une ligne `stat` : `tid (nom) état … utime stime …` ; le nom peut contenir
         * espaces et parenthèses (on prend la DERNIÈRE parenthèse fermante). utime et stime sont
         * les champs 14 et 15 (comptés à partir de 1).
         */
        fun parseStat(tid: Int, line: String): ThreadStat? {
            val open = line.indexOf('(')
            val close = line.lastIndexOf(')')
            if (open < 0 || close < open) return null
            val name = line.substring(open + 1, close)
            val rest = line.substring(close + 1).trim().split(' ')
            // rest[0] = état (champ 3) ; utime = champ 14 → rest[11] ; stime = champ 15 → rest[12].
            if (rest.size < 13) return null
            val ut = rest[11].toLongOrNull() ?: return null
            val st = rest[12].toLongOrNull() ?: return null
            return ThreadStat(tid, name, ut + st)
        }

        /** Agrégation par nom ; cœurs = Δticks / (ticks_par_s × Δt) des fils vus aux deux relevés. */
        fun aggregate(cur: Collection<ThreadStat>, prev: Map<Int, ThreadStat>, ticksPerS: Long, dtS: Double?): List<ThreadCpu> {
            val byName = linkedMapOf<String, MutableList<ThreadStat>>()
            for (t in cur) byName.getOrPut(t.name) { mutableListOf() } += t
            return byName.map { (name, l) ->
                val ticks = l.sumOf { it.ticks }
                val delta = l.sumOf { t -> prev[t.tid]?.let { p -> (t.ticks - p.ticks).coerceAtLeast(0) } ?: 0L }
                ThreadCpu(
                    name = name,
                    count = l.size,
                    cpuMs = ticks * 1000 / ticksPerS,
                    cores1s = if (dtS != null && dtS > 0) delta.toDouble() / ticksPerS / dtS else null,
                )
            }.sortedByDescending { it.cpuMs }
        }
    }
}

data class ThreadCpu(val name: String, val count: Int, val cpuMs: Long, val cores1s: Double?)

/**
 * Énergie tirée de la batterie : CALCUL (intégrale par trapèzes de V·|I| des relevés à 1 Hz), pas
 * une mesure d'énergie.
 *
 * Seuls comptent les intervalles où le téléphone est DÉBRANCHÉ aux deux bornes (`EXTRA_PLUGGED`
 * = 0) : sans source, la batterie ne peut que se décharger et |I| est le courant de décharge quel
 * que soit le signe propre au constructeur. Branché (même charge suspendue), le chargeur fournit
 * tout ou partie du courant : l'intervalle est compté dans [pluggedS] et rien n'est ajouté (un
 * courant de CHARGE n'est jamais compté comme consommation). Valeur illisible : [uncoveredS].
 *
 * Unité de `CURRENT_NOW` : µA en principe, mA sur une partie des appareils (dont des Samsung). Sur
 * les mêmes intervalles débranchés, la charge intégrée Σ|I|·dt (en supposant des µA) est comparée
 * à la baisse du compteur de charge `CHARGE_COUNTER` (µAh) : rapport proche de 1 → µA (facteur 1) ;
 * proche de 1/1000 → mA (facteur 1000) ; sinon, ou baisse du compteur trop faible pour conclure
 * (< [MIN_COUNTER_DROP_UAH]), facteur inconnu et énergie `null` avec son motif : aucun chiffre
 * n'est inventé.
 */
class EnergyIntegrator {
    /** Énergie si le courant est en µA (J). */
    var joulesIfUa = 0.0
        private set
    /** Charge intégrée si le courant est en µA (µAh). */
    var chargeIfUaUah = 0.0
        private set
    /** Baisse du compteur de charge sur les intervalles couverts (µAh). */
    var counterDropUah = 0.0
        private set
    /** Intervalles comptés (débranché aux deux bornes, tension et courant lus). */
    var coveredS = 0.0
        private set
    /** Intervalles écartés : branché à l'une des bornes. */
    var pluggedS = 0.0
        private set
    /** Intervalles écartés : valeur illisible (tension, courant ou branchement). */
    var uncoveredS = 0.0
        private set
    /** Le compteur de charge manquait sur un intervalle couvert : contrôle d'unité impossible. */
    var counterMissing = false
        private set
    private var last: Sample? = null

    private data class Sample(val ns: Long, val mv: Long?, val ua: Long?, val counterUah: Long?, val plugged: Int?)

    fun add(elapsedNs: Long, voltageMv: Long?, currentUa: Long?, chargeCounterUah: Long?, plugged: Int?) {
        val cur = Sample(elapsedNs, voltageMv, currentUa, chargeCounterUah, plugged)
        val prev = last
        last = cur
        if (prev == null) return
        val dt = (cur.ns - prev.ns) / 1e9
        if (dt <= 0) return
        when {
            prev.plugged == null || cur.plugged == null -> uncoveredS += dt
            prev.plugged != 0 || cur.plugged != 0 -> pluggedS += dt
            prev.mv == null || prev.ua == null || cur.mv == null || cur.ua == null -> uncoveredS += dt
            else -> {
                val ia = kotlin.math.abs(prev.ua) / 1e6
                val ib = kotlin.math.abs(cur.ua) / 1e6
                joulesIfUa += (prev.mv / 1000.0 * ia + cur.mv / 1000.0 * ib) / 2 * dt
                chargeIfUaUah += (ia + ib) / 2 * 1e6 * dt / 3600.0
                coveredS += dt
                if (prev.counterUah != null && cur.counterUah != null) {
                    counterDropUah += (prev.counterUah - cur.counterUah).toDouble()
                } else {
                    counterMissing = true
                }
            }
        }
    }

    /** Rapport charge intégrée (en supposant des µA) / baisse du compteur ; null si inconclusif. */
    val unitRatio: Double?
        get() = if (!counterMissing && counterDropUah >= MIN_COUNTER_DROP_UAH && chargeIfUaUah > 0) chargeIfUaUah / counterDropUah else null

    /** Facteur à appliquer au courant lu pour obtenir des µA : 1, 1000, ou null (incohérent ou inconclusif). */
    val unitFactor: Long?
        get() {
            val r = unitRatio ?: return null
            return when {
                r in 0.5..2.0 -> 1L
                r in 0.0005..0.002 -> 1000L
                else -> null
            }
        }

    /** Énergie (J), seulement si l'unité est établie et qu'un intervalle débranché existe. */
    val joules: Double? get() = unitFactor?.let { f -> if (coveredS > 0) joulesIfUa * f else null }

    val meanWatts: Double? get() = joules?.let { j -> if (coveredS > 0) j / coveredS else null }

    /** Motif d'une énergie `null` (null si l'énergie est donnée). */
    val nullReason: String?
        get() = when {
            joules != null -> null
            coveredS <= 0 && pluggedS > 0 -> "branché pendant toute la mesure : le courant de batterie ne vaut pas consommation"
            coveredS <= 0 -> "aucun intervalle débranché avec tension et courant lus"
            counterMissing -> "compteur de charge illisible : unité du courant non vérifiée"
            counterDropUah < MIN_COUNTER_DROP_UAH -> "baisse du compteur de charge trop faible pour vérifier l'unité du courant"
            else -> "unité du courant incohérente avec le compteur de charge (rapport ${unitRatio})"
        }

    companion object {
        /** Baisse minimale du compteur de charge pour conclure sur l'unité (µAh, 2 mAh). */
        const val MIN_COUNTER_DROP_UAH = 2_000.0
    }
}

/** Compteurs de la source d'images (caméra ou banc) recopiés dans chaque ligne de mesure. */
fun interface FrameSourceStats {
    fun statsJson(): JsonObject
}

/**
 * Ligne JSONL de mesure de l'application (format `vq-ff1-app-1`), une par seconde. Fonction pure
 * (testée en JVM).
 */
object MetricsLine {
    const val FORMAT = "vq-ff1-app-1"

    fun build(
        tMs: Long,
        event: String,
        source: String,
        d: DeviceReading,
        processCores1s: Double?,
        threads: List<ThreadCpu>,
        energy: EnergyIntegrator?,
        submit: JsonObject?,
        frames: JsonObject?,
        snap: FastSnapshot?,
    ): JsonObject = buildJsonObject {
        put("format", FORMAT)
        put("t_ms", tMs)
        put("elapsed_realtime_ns", d.elapsedRealtimeNs)
        put("event", event)
        put("source", source)
        put("thermal", buildJsonObject {
            put("status", jsonNumber(d.thermalStatus?.toLong()))
            put("headroom_10s", jsonNumber(d.thermalHeadroom10s))
        })
        put("battery", buildJsonObject {
            put("current_ua", jsonNumber(d.batteryCurrentUa))
            put("current_avg_ua", jsonNumber(d.batteryCurrentAvgUa))
            put("charge_counter_uah", jsonNumber(d.batteryChargeCounterUah))
            put("voltage_mv", jsonNumber(d.batteryVoltageMv))
            put("temperature_dc", jsonNumber(d.batteryTemperatureDc))
            put("level_pct", jsonNumber(d.batteryLevelPct))
            put("charging", d.charging?.let { JsonPrimitive(it) } ?: kotlinx.serialization.json.JsonNull)
            put("plugged", jsonNumber(d.plugged?.toLong()))
        })
        if (energy != null) {
            put("energy_calc", buildJsonObject {
                put("joules", jsonNumber(energy.joules))
                put("mean_w", jsonNumber(energy.meanWatts))
                put("null_reason", energy.nullReason?.let { JsonPrimitive(it) } ?: kotlinx.serialization.json.JsonNull)
                put("joules_if_ua", energy.joulesIfUa)
                put("current_unit_factor", jsonNumber(energy.unitFactor))
                put("current_unit_ratio", jsonNumber(energy.unitRatio))
                put("counter_drop_uah", energy.counterDropUah)
                put("covered_unplugged_s", energy.coveredS)
                put("plugged_s", energy.pluggedS)
                put("uncovered_s", energy.uncoveredS)
            })
        }
        put("memory", buildJsonObject {
            put("java_used_bytes", d.javaUsedBytes)
            put("java_max_bytes", d.javaMaxBytes)
            put("native_heap_allocated_bytes", d.nativeHeapAllocatedBytes)
            put("native_heap_size_bytes", d.nativeHeapSizeBytes)
            put("pss_kib", jsonNumber(d.pssKib))
            put("rss_bytes", jsonNumber(snap?.process?.rssBytes))
            put("rss_peak_bytes", jsonNumber(snap?.process?.rssPeakBytes))
        })
        put("cpu", buildJsonObject {
            put("process_cpu_ms", d.processCpuMs)
            put("process_cores_1s", jsonNumber(processCores1s))
            put("native_cores_1s", jsonNumber(snap?.process?.cpuCores1s))
            put("threads", buildJsonArray {
                for (t in threads) {
                    add(buildJsonObject {
                        put("name", t.name)
                        put("count", t.count)
                        put("cpu_ms", t.cpuMs)
                        put("cores_1s", jsonNumber(t.cores1s))
                    })
                }
            })
            put("cur_khz", buildJsonArray { snap?.cpu?.curKhz?.forEach { add(jsonNumber(it)) } })
        })
        put("gpu", buildJsonObject {
            put("used", false)
            put("note", "décodage FF1 entièrement sur CPU ; GPU non sollicité, non mesuré")
        })
        if (submit != null) put("submit", submit)
        if (frames != null) put("frames", frames)
        if (snap != null) {
            put("receiver", buildJsonObject {
                put("state", snap.state)
                put("paused", snap.paused)
                put("submitted", snap.frames.submitted)
                put("accepted", snap.frames.accepted)
                put("refused_queue_full", snap.frames.refusedQueueFull)
                put("camera_dropped", snap.frames.cameraDropped)
                put("processed", snap.frames.processed)
                put("states_decoded", snap.states.decoded)
                put("states_lost", snap.pipeline.counters.statesLost)
                put("blocks_shown", snap.blocks.shown)
                put("blocks_decoded", snap.blocks.decoded)
                put("verified_bytes", jsonNumber(snap.progress?.verifiedBytes))
                put("file_size", jsonNumber(snap.progress?.fileSize))
                put("verified_bytes_per_s_5s", jsonNumber(snap.throughput.window.verifiedBytesPerS))
                put("verified_bytes_per_s_avg", jsonNumber(snap.throughput.verifiedBytesPerSAvg))
                put("fps_sensor_5s", jsonNumber(snap.throughput.window.fpsSensor))
                put("fps_processed_5s", jsonNumber(snap.throughput.window.fpsProcessed))
                put("realtime_held", snap.pipeline.realtimeHeld?.let { JsonPrimitive(it) } ?: kotlinx.serialization.json.JsonNull)
                put("busy_threads_1s", jsonNumber(snap.pipeline.busyThreads1s))
                put("queues", buildJsonObject {
                    for ((n, q) in listOf("input" to snap.pipeline.queues.input, "calib" to snap.pipeline.queues.calib, "ldpc" to snap.pipeline.queues.ldpc)) {
                        put(n, buildJsonObject {
                            put("capacity", q.capacity)
                            put("max", q.max)
                            put("mean", jsonNumber(q.mean))
                        })
                    }
                })
                put("front_ms_p50", jsonNumber(snap.pipeline.latencyMs.front.recentP50))
                put("front_ms_p95", jsonNumber(snap.pipeline.latencyMs.front.recentP95))
            })
        }
    }
}

/**
 * Fil de mesure à 1 Hz (`vq-ff1-mesures`) : relève l'appareil, transmet l'état au natif
 * ([FastEngine.setDeviceState] : il apparaît dans l'instantané et la trace native) et écrit une
 * ligne [MetricsLine] dans [file] (stockage propre de l'application ; aucun réseau). Le fil des
 * images n'attend jamais ce fil (aucun verrou commun).
 */
class MetricsSampler(
    context: Context,
    private val engine: FastEngine,
    private val file: File?,
    private val source: String,
    private val frames: FrameSourceStats?,
    private val onReading: ((DeviceReading, FastSnapshot?) -> Unit)? = null,
) {
    private val probe = DeviceProbe(context)
    private val threadCpu = ThreadCpuSampler()
    val energy = EnergyIntegrator()

    @Volatile private var running = false
    private var thread: Thread? = null
    private var writer: BufferedWriter? = null
    private val t0 = SystemClock.elapsedRealtime()
    private var lastCpuMs = -1L
    private var lastCpuNs = 0L

    @Volatile var lines = 0L
        private set
    @Volatile var lastReading: DeviceReading? = null
        private set
    @Volatile var error: String? = null
        private set

    /** Premier et dernier relevé (bilan du banc). */
    @Volatile var firstReading: DeviceReading? = null
        private set

    fun start() {
        if (running) return
        running = true
        if (file != null) {
            try {
                file.parentFile?.mkdirs()
                writer = BufferedWriter(OutputStreamWriter(FileOutputStream(file, false), Charsets.UTF_8))
            } catch (e: Exception) {
                error = "trace de l'application impossible : ${e.message}"
                Log.w(TAG, error!!)
            }
        }
        val t = Thread({ loop() }, "vq-ff1-mesures")
        thread = t
        t.start()
    }

    /** Arrête le fil, écrit la ligne `stop` et ferme le fichier (bloquant ≤ 2 s). */
    fun stop() {
        if (!running) return
        running = false
        thread?.let {
            it.interrupt()
            it.join(2000)
        }
        thread = null
        sampleOnce("stop")
        try {
            writer?.close()
        } catch (e: Exception) {
            Log.w(TAG, "fermeture de la trace de l'application", e)
        }
        writer = null
    }

    private fun loop() {
        sampleOnce("start")
        var next = SystemClock.elapsedRealtime() + 1000
        while (running) {
            val wait = next - SystemClock.elapsedRealtime()
            if (wait > 0) {
                try {
                    Thread.sleep(wait)
                } catch (e: InterruptedException) {
                    if (!running) break
                }
            }
            if (!running) break
            sampleOnce("progress")
            next += 1000
            val now = SystemClock.elapsedRealtime()
            if (next < now) next = now + 1000
        }
    }

    @Synchronized
    private fun sampleOnce(event: String) {
        try {
            val d = probe.read()
            if (firstReading == null) firstReading = d
            lastReading = d
            energy.add(d.elapsedRealtimeNs, d.batteryVoltageMv, d.batteryCurrentUa, d.batteryChargeCounterUah, d.plugged)
            try {
                engine.setDeviceState(d.toDeviceState().toJson())
            } catch (e: Exception) {
                Log.w(TAG, "état de l'appareil refusé par le natif", e)
            }
            val cores = if (lastCpuMs >= 0 && d.elapsedRealtimeNs > lastCpuNs) {
                (d.processCpuMs - lastCpuMs) / 1000.0 / ((d.elapsedRealtimeNs - lastCpuNs) / 1e9)
            } else {
                null
            }
            lastCpuMs = d.processCpuMs
            lastCpuNs = d.elapsedRealtimeNs
            // Fils nommés « vq… » (pipeline natif, caméra, mesure) et les 12 plus gourmands des
            // autres : la ligne reste de quelques Kio.
            val all = threadCpu.sample()
            val threads = all.filter { it.name.startsWith("vq") } + all.filterNot { it.name.startsWith("vq") }.take(12)
            val snap = try {
                engine.snapshot()
            } catch (e: Exception) {
                null
            }
            onReading?.invoke(d, snap)
            val w = writer ?: return
            val submit = buildJsonObject {
                put("codes", buildJsonObject { engine.codeCounts().forEach { (k, v) -> put(k, v) } })
                put("last_ms", jsonNumber(engine.lastSubmitNs.get().takeIf { it >= 0 }?.let { it / 1e6 }))
                put("max_ms", engine.maxSubmitNs.get() / 1e6)
            }
            val line = MetricsLine.build(
                SystemClock.elapsedRealtime() - t0, event, source, d, cores, threads, energy, submit,
                frames?.statsJson(), snap,
            )
            w.write(line.toString())
            w.write("\n")
            w.flush()
            lines++
        } catch (e: Exception) {
            error = "relevé : ${e.message}"
            Log.w(TAG, "relevé de mesure", e)
        }
    }

    companion object {
        private const val TAG = "VQ-Mesures"
    }
}
