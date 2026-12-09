package com.vorqalux.receiver.multicam

import android.content.Context
import android.media.AudioManager
import android.media.ToneGenerator
import android.os.Build
import android.os.Process
import android.os.StatFs
import android.os.SystemClock
import android.util.Log
import com.vorqalux.receiver.BuildConfig
import com.vorqalux.receiver.camera.multi.Cam2
import com.vorqalux.receiver.camera.multi.CapturePlan
import com.vorqalux.receiver.camera.multi.CaptureWatchdog
import com.vorqalux.receiver.camera.multi.DiscoveryReport
import com.vorqalux.receiver.camera.multi.ImageSync
import com.vorqalux.receiver.camera.multi.MultiCameraDiscovery
import com.vorqalux.receiver.camera.multi.MultiCaptureController
import com.vorqalux.receiver.camera.multi.MultiCapturePlanner
import com.vorqalux.receiver.camera.multi.PlanResult
import com.vorqalux.receiver.camera.multi.SensorSelection
import com.vorqalux.receiver.camera.multi.SourceEvent
import com.vorqalux.receiver.camera.multi.StatsFrameSink
import com.vorqalux.receiver.camera.multi.StreamFormat
import com.vorqalux.receiver.camera.multi.SupervisorEvent
import com.vorqalux.receiver.camera.multi.WatchPhase
import com.vorqalux.receiver.camera.multi.WatchdogConfig
import com.vorqalux.receiver.core.jsonNumber
import com.vorqalux.receiver.engine.DeviceProbe
import com.vorqalux.receiver.engine.DeviceReading
import com.vorqalux.receiver.engine.MultiSnapshotView
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.put
import java.io.BufferedWriter
import java.io.File
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.ConcurrentLinkedQueue

/** État du protocole de visée affiché par l'activité (secondes). */
data class AimUi(
    val phase: AimGate.Phase,
    val source: Int,
    val stableS: Double,
    val needS: Double,
    val waitedS: Double,
    val maxS: Double,
    val aimedS: Double,
    val lostS: Double,
)

/** Bascule de la session de visée à la session de mesure (horloge de l'essai, ms). */
internal class SwitchInfo(val departMs: Long, val detachStartMs: Long, val aimClosedMs: Long, val originMs: Long, val attachedMs: Long)

/** Racine des essais dans le stockage externe PROPRE de l'application (aucune permission). */
class MultiCamDirs(context: Context) {
    val root: File = File(context.getExternalFilesDir(null) ?: File(context.filesDir, "ext"), "vq-multicam")
}

/**
 * Essai d'acquisition multicapteur (DÉBOGAGE seulement) : découverte, plan, capture supervisée
 * (chien de garde, redémarrages, replis), puits de statistiques, injection de pannes et pause
 * volontaire. Une fois par seconde : ligne JSONL `stats` (trace.jsonl), ligne compacte dans le
 * journal (tag VQ-MC) et résumé à l'écran. Écrit `decouverte.json`, `trace.jsonl`, puis
 * `rapport.json` EN DERNIER dans `vq-multicam/<id>/`.
 */
class MultiCamRunner(
    private val context: Context,
    private val args: MultiCamArgs,
    private val runId: String,
    private val onFinished: (ok: Boolean) -> Unit,
) {
    val outDir = File(MultiCamDirs(context).root, runId)
    private val _status = MutableStateFlow("préparation")
    val status: StateFlow<String> = _status

    /** Aperçu de visée (null : coupé ou pas encore prêt) et plan affiché (fil de l'interface). */
    @Volatile var preview: PreviewSink? = null
        private set
    @Volatile var uiPlan: CapturePlan? = null
        private set
    val previewRotation: Int get() = args.previewRotation

    /** Aide au cadrage par source, une fois par seconde. */
    private val _framing = MutableStateFlow<Map<Int, Framing>>(emptyMap())
    val framing: StateFlow<Map<Int, Framing>> = _framing
    private val framePrev = HashMap<String, Long>()
    private var previewPrev = LongArray(4)

    /** Protocole de visée (essais avec décodage) : null sans protocole ou avant le début de la capture. */
    private val _aim = MutableStateFlow<AimUi?>(null)
    val aim: StateFlow<AimUi?> = _aim

    /** Nom de la configuration (campagnes), affiché en grand avant le départ. */
    val label: String? get() = args.label
    private var aimSession: DecodeSession? = null
    private var decodingSink: DecodingSink? = null
    private var switchInfo: SwitchInfo? = null
    private var exemptSupported = false
    private var exemptChecked: Boolean? = null
    private var firstBlockMs: Long? = null
    private val bytesSeries = mutableListOf<LongArray>()
    private var rawFirstSnap: JsonObject? = null
    private var rawLastSnap: JsonObject? = null
    private var visee: JsonObject? = null
    private var raw: RawRecorder? = null
    private var rawReport: JsonObject? = null
    private var tone: ToneGenerator? = null

    private val errors = mutableListOf<String>()
    private val events = ConcurrentLinkedQueue<Pair<Long, Any>>()
    private var trace: BufferedWriter? = null
    private var t0 = 0L
    @Volatile private var stopRequested = false
    @Volatile private var gaveUp: String? = null

    // Bilans cumulés (fil de l'essai).
    private val restarts = mutableListOf<JsonObject>()
    private val configTimes = mutableListOf<Long>()
    private val startTimes = mutableListOf<Long>()
    private val recoveryTimes = mutableListOf<Long>()
    private val closeTimes = mutableListOf<Long>()
    private val sessionChecks = mutableListOf<JsonElement>()
    private val staleCallbacks = mutableListOf<String>()
    private val controlLate = mutableListOf<Long>()
    private val closeBlocked = mutableListOf<Long>()
    private var verdict: PlanVerdict? = null
    private var decodeSession: DecodeSession? = null
    private var decodeReport: JsonObject? = null
    private var stopReason = "durée atteinte"
    @Volatile private var captureStartMs: Long? = null
    private var captureEndMs: Long? = null

    fun start() {
        Thread({ run() }, "vq-mc-essai").start()
    }

    /** Arrêt anticipé (activité détruite) : l'essai se termine et écrit son rapport. */
    fun requestStop() {
        stopRequested = true
    }

    private fun say(s: String) {
        _status.value = s
    }

    private fun elapsedMs(): Long = SystemClock.elapsedRealtime() - t0

    private fun run() {
        val wallStart = System.currentTimeMillis()
        t0 = SystemClock.elapsedRealtime()
        var ok = false
        var discovery: DiscoveryReport? = null
        var plan: CapturePlan? = null
        var totals: JsonElement = JsonNull
        var device: JsonObject? = null
        try {
            outDir.mkdirs()
            writeAtomic(File(outDir, "etat.json"), buildJsonObject { put("run_id", runId); put("etat", "en_cours") }.toString())
            say("découverte des caméras")
            val d = MultiCameraDiscovery.discover(context)
            discovery = d
            MultiCameraDiscovery.publish(d, File(outDir, "decouverte.json"))
            MultiCameraDiscovery.publish(d, File(outDir.parentFile, "decouverte.json"))
            if (args.discoveryOnly) {
                ok = true
                say("découverte écrite : ${d.groups.size} groupe(s) logique(s), ${d.cameraIds.size} caméra(s) publique(s)")
            } else {
                plan = when (val r = MultiCapturePlanner.plan(d, args.spec)) {
                    is PlanResult.Refused -> throw IllegalArgumentException("plan refusé : ${r.reason}")
                    is PlanResult.Ok -> r.plan
                }
                val res = capture(plan)
                totals = res.first
                device = res.second
                ok = verdict?.ok == true
            }
        } catch (e: Throwable) {
            Log.e(TAG, "essai", e)
            errors += "${e.javaClass.simpleName} : ${e.message}"
            say("échec : ${e.message}")
        } finally {
            // Session native jamais laissée ouverte (finalisée ou non) ; enregistreur brut fermé.
            if (decodeReport == null) decodeSession?.close()
            aimSession?.discard()
            raw?.let { r -> if (rawReport == null) rawReport = r.close(1_000) }
            tone?.let { t ->
                Thread.sleep(500) // fin du dernier bip
                t.release()
            }
            try {
                trace?.close()
            } catch (e: IOException) {
                errors += "fermeture de la trace : ${e.message}"
            }
        }
        writeReport(wallStart, ok, discovery, plan, totals, device)
    }

    // ------------------------------------------------------------------ capture

    private fun capture(plan: CapturePlan): Pair<JsonObject, JsonObject> {
        val sink = StatsFrameSink()
        val faults = FaultSchedule(args.faults, args.persistentFaults) { elapsedMs() }
        val probe = DeviceProbe(context)
        val firstReading = probe.read()
        val w = File(outDir, "trace.jsonl").bufferedWriter()
        trace = w
        line(buildJsonObject {
            put("t", "debut")
            put("format", TRACE_FORMAT)
            put("run_id", runId)
            put("appareil", deviceJson())
            put("parametres", args.toJson())
            put("plan", plan.toJson())
        })
        plan.notes.forEach { Log.i(TAG, "plan : $it") }
        // Source de visée et enregistrement brut : contrôlés AVANT toute session native et la caméra.
        val aimSrc = args.decode?.let { d -> d.aimSource ?: plan.referenceSource }
        if (aimSrc != null) require(aimSrc in plan.sources) { "vq_visee_source s$aimSrc absente du plan ${plan.sources}" }
        val rec = args.raw?.let { r -> openRaw(plan, r, aimSrc) }
        val decArgs = args.decode
        val protocol = decArgs != null && decArgs.aimSeconds > 0
        val onDecEvent: (String) -> Unit = { msg -> events.add(elapsedMs() to "decodage:$msg") }
        // Avec le protocole : session de VISÉE jetable avant la caméra, session de MESURE neuve créée à
        // l'origine (aucun symbole d'avance, par construction). Sans protocole : session de mesure
        // avant la caméra (comportement antérieur).
        var aimDec: DecodeSession? = null
        var dec: DecodeSession? = null
        if (decArgs != null) {
            if (protocol) {
                say("ouverture de la session native de visée (jetable)")
                val a = DecodeSession(outDir, decArgs, plan, onDecEvent, DecodeSession.Role.AIM)
                aimSession = a
                a.open()
                aimDec = a
                exemptSupported = a.view()?.configHas(DecodeSession.STANDBY_FRAMES_KEY) == true
                if (decArgs.comparison && plan.sources.size > 1 && !exemptSupported) {
                    throw IllegalArgumentException(
                        "comparaison refusée : la bibliothèque native ne permet pas d'exempter la source de visée de la veille " +
                            "(${DecodeSession.STANDBY_FRAMES_KEY} absent de sa configuration : bibliothèque d'avant la correction) : le principal serait mis en veille " +
                            "dans les seuls essais à plusieurs sources",
                    )
                }
            } else {
                say("ouverture de la session native de décodage")
                val m = DecodeSession(outDir, decArgs, plan, onDecEvent)
                decodeSession = m
                m.open()
                dec = m
            }
        }
        val dsink = if (decArgs != null) DecodingSink(sink).also { ds -> ds.attach((aimDec ?: dec)!!.native) } else null
        decodingSink = dsink
        val ctl = MultiCaptureController(
            context = context,
            plan = plan,
            sink = (dsink ?: sink)
                .let { inner -> rec?.let { RawRecordingSink(inner, it) } ?: inner }
                .let { inner ->
                    if (args.preview) {
                        PreviewSink(inner, plan, only = if (args.previewAimOnly) aimSrc ?: plan.referenceSource else null).also { preview = it }
                    } else {
                        inner
                    }
                },
            watchdogConfig = WatchdogConfig(stallMs = args.stallMs),
            gate = faults.gate,
            listener = { ev -> events.add(elapsedMs() to ev) },
        )
        // Session native active (visée, puis mesure) : pause et reprise volontaires.
        fun activeDec(): DecodeSession? = dec ?: aimDec
        // Pannes du puits et pause volontaire : programmées sur le fil de contrôle, datées depuis la
        // MÊME origine que les pannes de source (début de l'essai, avant la découverte).
        val e0 = elapsedMs()
        args.faults.forEachIndexed { i, f ->
            ctl.post(delayFromOrigin(f.startS, e0)) { events.add(elapsedMs() to "panne:${f.label}") }
            if (f.target == FaultTarget.Sink) {
                ctl.post(delayFromOrigin(f.startS, e0)) { sink.refuse = true }
                ctl.post(delayFromOrigin(f.startS + (f.durationS ?: MultiCamArgsParser.SINK_FAULT_DEFAULT_S), e0)) {
                    sink.refuse = faults.sinkRefusing(elapsedMs())
                    events.add(elapsedMs() to "fin_panne:${f.label}")
                }
            }
            Log.i(TAG, "panne programmée $i : ${f.label}${if (args.persistentFaults) " (persistante)" else ""}")
        }
        args.pause?.let { p ->
            // Avec décodage, la session native est mise en pause elle aussi (sinon les états non vus
            // pendant la pause compteraient comme perdus) ; appels BLOQUANTS sur un fil de fond.
            ctl.post(delayFromOrigin(p.startS, e0)) {
                ctl.supervisor.pause()
                activeDec()?.let { d -> Thread({ d.pauseNative() }, "vq-mc-pause").start() }
            }
            ctl.post(delayFromOrigin(p.startS + p.durationS, e0)) {
                val d = activeDec()
                if (d == null) {
                    ctl.supervisor.resume()
                } else {
                    Thread({
                        d.resumeNative()
                        ctl.post(0) { ctl.supervisor.resume() }
                    }, "vq-mc-reprise").start()
                }
            }
        }
        say("capture : ${plan.streams.size} flux, caméra ${plan.cameraId}${if (plan.native) " (natif)" else ""}")
        ctl.start()
        val ctlStartMs = elapsedMs()
        // Protocole de visée (décodage seulement : le bandeau se lit dans l'instantané natif) ; sans
        // décodage, l'enregistrement brut part avec la caméra.
        val gate = decArgs?.let { d -> AimGate(d.aimSeconds * 1000L, d.aimMaxSeconds * 1000L) }
        if (gate == null) rec?.arm()
        val beepOn = decArgs?.beep == true
        var aimPrev: LongArray? = null
        var nextAim = 0L

        /**
         * Bascule à l'origine (fil de l'essai, BLOQUANT ; la caméra continue) : la session de visée
         * est détachée, fermée et effacée ; la session de MESURE est créée (magasin neuf), ses
         * sources déclarées, l'origine du chronomètre fixée à sa création, puis elle est attachée
         * (la génération en cours lui est annoncée). Les images arrivées entre-temps sont refusées
         * et comptées.
         */
        fun switchToMeasure() {
            val g = gate ?: return
            val ds = dsink ?: return
            val a = aimDec ?: return
            val t1 = elapsedMs()
            if (!ds.detach()) errors += "bascule : soumissions à la session de visée encore en cours après 2 s"
            a.discard()
            a.errors.forEach { errors += "session de visée : $it" }
            aimDec = null
            aimSession = null
            val t2 = elapsedMs()
            val m = DecodeSession(outDir, decArgs, plan, onDecEvent, standbyExempt = if (exemptSupported) aimSrc else null)
            decodeSession = m
            m.open()
            dec = m
            val origin = (m.createdElapsedMs ?: SystemClock.elapsedRealtime()) - t0
            g.startClock(origin)
            // Exemption vérifiée dans l'instantané de la session de mesure (pas seulement demandée).
            if (exemptSupported && plan.sources.size > 1) {
                exemptChecked = m.view()?.standbyExempt(aimSrc!!)
                if (exemptChecked != true) {
                    val why = "source de visée s$aimSrc : exemption de veille demandée mais non confirmée par l'instantané (sources[].standby.exempt = $exemptChecked)"
                    if (decArgs.comparison) throw IllegalStateException("comparaison interrompue : $why")
                    errors += why
                }
            }
            ds.attach(m.native)
            val t3 = elapsedMs()
            rec?.arm()
            switchInfo = SwitchInfo(departMs = g.departMs ?: t1, detachStartMs = t1, aimClosedMs = t2, originMs = origin, attachedMs = t3)
            events.add(
                elapsedMs() to "visee:origine : session de mesure NEUVE créée à ${origin / 1000.0} s (fermeture de la visée ${t2 - t1} ms, " +
                    "création et déclaration ${t3 - t2} ms) ; aucun symbole reçu avant l'origine",
            )
        }
        val tick = StatsTick(ctl, sink, plan)
        var next = 1000L
        var lastReading: DeviceReading = firstReading
        // Toute sortie de la boucle (exception comprise) arrête la caméra AVANT la session native.
        try {
            while (!stopRequested && gaveUp == null) {
                val now = elapsedMs()
                val cs = captureStartMs
                if (gate != null && aimSrc != null && cs != null && gate.waitStartMs == null) {
                    // Début de l'attente de visée : première image de TOUTES les sources.
                    gate.start(cs)
                    activeDec()?.view()?.let { v -> aimPrev = aimCounters(v, aimSrc) }
                    publishAim(gate, aimSrc, now)
                    if (gate.phase == AimGate.Phase.RUNNING) {
                        // Pas de protocole (vq_visee_s 0) : origine au début de la capture.
                        onDepart(gate, aimSrc)
                        rec?.arm()
                    }
                }
                // Durée de capture : depuis l'ORIGINE (protocole), sinon depuis la première image de
                // TOUTES les sources ; avant l'origine, le protocole tranche (filet au-delà).
                val origin = gate?.originMs
                val deadline = when {
                    gate == null -> captureDeadline(captureStartMs, ctlStartMs, args.seconds)
                    origin != null -> origin + args.seconds * 1000L
                    else -> captureDeadline(captureStartMs, ctlStartMs, (gate.maxWaitMs / 1000).toInt() + 2)
                }
                if (now >= deadline) {
                    if (gate != null && origin == null) {
                        // Filet : caméra jamais partie sur toutes les sources, ou instantané illisible.
                        errors += if (captureStartMs == null) {
                            "caméra : aucune image de TOUTES les sources en ${(deadline - ctlStartMs) / 1000} s (source muette ?) : protocole de visée jamais commencé"
                        } else {
                            "jamais visé : aucune visée stable constatée avant ${(deadline - ctlStartMs) / 1000} s"
                        }
                        stopReason = if (captureStartMs == null) "caméra muette" else "jamais visé"
                    }
                    break
                }
                if (gate != null && aimSrc != null && now >= nextAim) {
                    val m = dec
                    if (gate.phase == AimGate.Phase.WAITING && gate.waitStartMs != null) {
                        nextAim = now + AimGate.WAIT_CHECK_MS
                        val v = aimDec?.view()
                        if (v != null) {
                            val cur = aimCounters(v, aimSrc)
                            val p = aimPrev ?: cur
                            aimPrev = cur
                            val ph = gate.observe(now, cur[0] - p[0], cur[1] - p[1])
                            publishAim(gate, aimSrc, now)
                            if (ph == AimGate.Phase.RUNNING) {
                                onDepart(gate, aimSrc)
                                switchToMeasure()
                                aimPrev = null // compteurs de la session de mesure : repartent de zéro
                                publishAim(gate, aimSrc, elapsedMs())
                            }
                            if (ph == AimGate.Phase.NEVER_AIMED) {
                                val why = "jamais visé : aucune visée stable de ${gate.needMs / 1000.0} s sur s$aimSrc en ${gate.maxWaitMs / 1000} s"
                                errors += why
                                stopReason = "jamais visé"
                                events.add(elapsedMs() to "visee:$why")
                                say("JAMAIS VISÉ : fin de l'essai")
                                break
                            }
                        }
                    } else if (m != null && origin != null && firstBlockMs == null) {
                        // Premier bloc accepté par la session de mesure (toutes sources), à 250 ms près.
                        nextAim = now + AimGate.WAIT_CHECK_MS
                        m.view()?.let { v -> if (plan.sources.any { (v.long(v.fusion(it), "blocks_accepted") ?: 0L) > 0 }) firstBlockMs = now }
                    }
                }
                rec?.let { r -> rawMarks(r, dec, final = false) }
                if (now < next) {
                    Thread.sleep(minOf(next - now, 100L))
                    drainEvents()
                    continue
                }
                next += 1000L
                drainEvents()
                val reading = probe.read()
                uiPlan = plan
                var js = tick.second(now, reading, lastReading)
                preview?.let { pv -> js = JsonObject(js + ("apercu" to previewJson(pv))) }
                if (decArgs == null) _framing.value = framingFromCounters(ctl, plan)
                lastReading = reading
                var screen = tick.screen
                var compact = tick.compact
                val d = activeDec()
                if (decArgs != null && d != null) {
                    d.setDevice(reading)
                    val v = d.view()
                    if (v != null) _framing.value = framingFrom(v, plan, if (d === dec) "m" else "v")
                    val o = gate?.originMs
                    if (v != null && d === dec && gate != null && aimSrc != null && o != null && gate.phase == AimGate.Phase.RUNNING) {
                        // Après l'origine : pertes de visée et gels relevés chaque seconde ; octets prouvés.
                        val cur = aimCounters(v, aimSrc)
                        val p = aimPrev ?: cur
                        aimPrev = cur
                        gate.observe(now, cur[0] - p[0], cur[1] - p[1])
                        publishAim(gate, aimSrc, now)
                        bytesSeries += longArrayOf(now - o, v.verifiedBytes ?: 0L)
                        if (firstBlockMs == null && plan.sources.any { (v.long(v.fusion(it), "blocks_accepted") ?: 0L) > 0 }) firstBlockMs = now
                    }
                    if (gate != null) js = JsonObject(js + ("visee" to aimSecondJson(gate, now)))
                    if (v != null && d === dec) {
                        js = JsonObject(js + ("decodage" to d.secondJson(v)))
                        compact += " | " + decodeCompact(v, plan)
                        screen += "\n" + decodeScreen(v, plan)
                        if (decArgs.stopOnFile && v.complete) {
                            line(js)
                            Log.i(TAG, compact)
                            say(screen)
                            events.add(elapsedMs() to "decodage:fichier reconstruit : fin de l'essai (vq_arret_fichier)")
                            stopReason = "fichier reconstruit"
                            break
                        }
                    } else if (v != null) {
                        // Session de visée : bandeau par source seulement (aucun fichier n'y est ouvert).
                        js = JsonObject(js + ("decodage_visee" to buildJsonObject { plan.sources.forEach { s -> put("s$s", v.sourceJson(s)["images_avec_bandeau"] ?: JsonNull) } }))
                        compact += " | visée"
                    }
                }
                line(js)
                Log.i(TAG, compact)
                say(screen)
            }
        } finally {
            say("arrêt de la capture")
            ctl.stop()
            captureEndMs = elapsedMs()
            if (gate?.departMs != null && beepOn) beep(end = true)
        }
        drainEvents()
        rec?.let { r ->
            say("fin de l'enregistrement brut")
            rawMarks(r, dec, final = true)
            rawReport = r.close().let { j ->
                r.error?.let { e -> errors += "enregistrement brut : $e" }
                JsonObject(j + mapOf("releve_natif_premiere" to (rawFirstSnap ?: JsonNull), "releve_natif_derniere" to (rawLastSnap ?: JsonNull)))
            }
        }
        aimDec?.let { a ->
            // Jamais visé : la session de visée est fermée et son magasin effacé ; aucune mesure.
            a.discard()
            aimSession = null
        }
        val m = dec
        if (m != null) {
            say("finalisation du décodage")
            decodeReport = m.finish()
            m.errors.forEach { errors += it }
            drainEvents()
        }
        if (gate != null && aimSrc != null) visee = viseeJson(gate, plan, aimSrc, decodeReport, protocol)
        val last = probe.read()
        val totals = tick.totals(elapsedMs())
        verdict = PlanVerdict.of(plan.sources, ctl.watchdog.active, ctl.watchdog.fallbacks, gaveUp, configTimes.isNotEmpty(), errors.toList(),
            nativeFallbackAtPlan = plan.native && args.spec.selection != SensorSelection.Native,
        )
        line(buildJsonObject {
            put("t", "fin")
            put("s", elapsedMs() / 1000.0)
            put("cumuls", totals)
        })
        val dev = buildJsonObject {
            put("thermique_debut", jsonNumber(firstReading.thermalStatus?.toLong()))
            put("thermique_fin", jsonNumber(last.thermalStatus?.toLong()))
            put("marge_thermique_10s_debut", jsonNumber(firstReading.thermalHeadroom10s))
            put("marge_thermique_10s_fin", jsonNumber(last.thermalHeadroom10s))
            put("batterie_temperature_dc_debut", jsonNumber(firstReading.batteryTemperatureDc))
            put("batterie_temperature_dc_fin", jsonNumber(last.batteryTemperatureDc))
            val dtS = (last.elapsedRealtimeNs - firstReading.elapsedRealtimeNs) / 1e9
            put("cpu_processus_coeurs_moyens", jsonNumber(if (dtS > 0) (last.processCpuMs - firstReading.processCpuMs) / 1000.0 / dtS else null))
            put("note_cpu", "processus de l'application seulement ; le HAL caméra (processus fournisseur) se lit par top, relevé par le script")
        }
        return totals to dev
    }

    // ------------------------------------------------------------------ visée, enregistrement brut

    /** Enregistreur brut prêt (BLOQUANT, avant la caméra) ; refus motivé si la place manque. */
    private fun openRaw(plan: CapturePlan, r: RawArgs, aimSrc: Int?): RawRecorder {
        val src = r.source ?: aimSrc ?: plan.referenceSource
        val sp = requireNotNull(plan.stream(src)) { "vq_brut_source s$src absente du plan ${plan.sources}" }
        require(sp.format == StreamFormat.YUV) { "enregistrement brut : s$src en ${sp.format.label}, plan Y lisible en YUV seulement" }
        val planned = RawRecorder.plannedBytes(sp.size.width, sp.size.height, plan.fps, r.seconds)
        val free = try {
            outDir.mkdirs()
            StatFs(outDir.absolutePath).availableBytes
        } catch (e: Exception) {
            null
        }
        RawRecorder.checkSpace(planned, free)?.let { throw IllegalArgumentException(it) }
        val m = args.spec.manual
        val meta = RawMeta(
            device = "${Build.MANUFACTURER} ${Build.MODEL}",
            cameraId = sp.physicalId ?: plan.cameraId,
            fpsTarget = plan.fps,
            exposureNsRequested = m?.exposureNs,
            isoRequested = m?.iso,
            focusMode = "gabarit ${args.spec.template.label}, mise au point non verrouillée",
            notes = "essai multicapteur $runId, source s$src${sp.focalMm?.let { " f=$it mm" } ?: ""}, " +
                (if (args.decode != null) "à partir du départ réel (visée stable)" else "à partir du démarrage de la caméra") + ", décodage normal en parallèle",
        )
        return RawRecorder(
            File(outDir, RAW_DIR), src, sp.size.width, sp.size.height, 1_000_000_000L / plan.fps.coerceAtLeast(1), r.seconds * 1_000_000_000L, meta,
            nativeMark = java.util.function.LongSupplier { decodingSink?.current?.submitCalls?.get(src) ?: -1L },
        ).also {
            raw = it
            events.add(elapsedMs() to "brut:prêt : s$src ${sp.size.width}x${sp.size.height}, ${r.seconds} s au plus, ${planned shr 20} Mio prévus, ${free?.shr(20)} Mio libres")
        }
    }

    /**
     * Relevés des compteurs natifs de la source enregistrée à la PREMIÈRE et à la DERNIÈRE image
     * écrite (lus par le fil de l'essai dès qu'il les voit, au plus 100 ms après ; le repère exact
     * est le nombre d'appels de soumission noté par l'enregistreur sur le fil des images).
     */
    private fun rawMarks(r: RawRecorder, m: DecodeSession?, final: Boolean) {
        if (m == null) return
        if (rawFirstSnap == null && r.firstImageTs.get() >= 0) rawFirstSnap = rawSnap(r, m, r.firstNativeMark.get())
        if (rawLastSnap == null && (r.done || final) && r.lastImageTs.get() >= 0) rawLastSnap = rawSnap(r, m, r.lastNativeMark.get())
    }

    private fun rawSnap(r: RawRecorder, m: DecodeSession, mark: Long): JsonObject {
        val v = m.view()
        val s = v?.source(r.source)
        fun f(vararg p: String): JsonElement = v?.long(s, *p)?.let { JsonPrimitive(it) } ?: JsonNull
        return buildJsonObject {
            put("s", elapsedMs() / 1000.0)
            put("soumissions_au_moment_de_l_image", mark)
            put("soumissions_natif_au_releve", m.native.submitCalls.get(r.source))
            put("images_soumises", f("frames", "submitted"))
            put("images_traitees", f("frames", "processed"))
            put("images_avec_bandeau", f("frames", "with_banner"))
            put("etats_decodes", f("states", "decoded"))
            put("blocs_decodes", f("blocks", "decoded"))
            put("jamais_vus", f("pipeline", "counters", "states_never_seen"))
            put("etats_fusion", v?.long(v.fusion(r.source), "states")?.let { JsonPrimitive(it) } ?: JsonNull)
            put("blocs_valides_fusion", v?.long(v.fusion(r.source), "blocks_accepted")?.let { JsonPrimitive(it) } ?: JsonNull)
        }
    }

    /** Images avec bandeau et images traitées (cumuls) de la source de visée ; « accepted » si « processed » manque. */
    private fun aimCounters(v: MultiSnapshotView, src: Int): LongArray {
        val s = v.source(src)
        return longArrayOf(
            v.long(s, "frames", "with_banner") ?: 0L,
            v.long(s, "frames", "processed") ?: v.long(s, "frames", "accepted") ?: 0L,
        )
    }

    private fun publishAim(g: AimGate, src: Int, now: Long) {
        _aim.value = AimUi(
            phase = g.phase,
            source = src,
            stableS = g.stableMs(now) / 1000.0,
            needS = g.needMs / 1000.0,
            waitedS = g.waitedMs(now) / 1000.0,
            maxS = g.maxWaitMs / 1000.0,
            aimedS = (g.aimedMs(now) ?: 0L) / 1000.0,
            lostS = g.lostMs / 1000.0,
        )
    }

    /** Départ (fin de la visée stable) : bip, événement. L'origine suit (création de la session de mesure). */
    private fun onDepart(g: AimGate, src: Int) {
        if (args.decode?.beep == true) beep(end = false)
        events.add(
            elapsedMs() to "visee:départ : bandeau sur s$src depuis ${g.needMs / 1000.0} s (période stable commencée à " +
                "${g.stableStartMs?.let { it / 1000.0 }} s) ; attente de visée ${g.waitedMs(elapsedMs()) / 1000.0} s",
        )
    }

    /** Ligne `visee` de la seconde (trace). */
    private fun aimSecondJson(g: AimGate, now: Long): JsonObject = buildJsonObject {
        put("phase", g.phase.name)
        put("stable_s", g.stableMs(now) / 1000.0)
        put("attente_s", g.waitedMs(now) / 1000.0)
        put("temps_vise_s", jsonNumber(g.aimedMs(now)?.let { it / 1000.0 }))
        put("pertes_visee_s", g.lostMs / 1000.0)
        put("gels_s", g.frozenMs / 1000.0)
    }

    private fun intervalsJson(l: List<LongArray>) =
        buildJsonArray { l.forEach { add(buildJsonArray { add(JsonPrimitive(it[0] / 1000.0)); add(JsonPrimitive(it[1] / 1000.0)) }) } }

    /**
     * Section `visee` du rapport. Avec le protocole, la session de MESURE est créée à l'origine :
     * aucun symbole reçu avant l'origine, par construction. Temps jusqu'au fichier = instant de
     * reconstruction du natif depuis la création de cette session ; premier bloc accepté jusqu'au
     * fichier ; octets prouvés relevés chaque seconde (grandeur définie pour tout essai, réussi ou
     * non) ; débits et états par seconde rapportés au TEMPS VISÉ de la source de visée (défini par
     * l'application, le même pour toutes les configurations ; le temps visé natif, union des sources,
     * n'est pas employé) ; attente, pertes de visée et gels à part.
     */
    private fun viseeJson(g: AimGate, plan: CapturePlan, src: Int, report: JsonObject?, protocol: Boolean): JsonObject {
        val end = captureEndMs ?: elapsedMs()
        val fin = report?.get("final") as? JsonObject
        val glob = fin?.get("global") as? JsonObject
        val srcs = (fin?.get("sources") as? JsonArray)?.mapNotNull { it as? JsonObject }.orEmpty()
        fun num(o: JsonObject?, k: String): Double? = (o?.get(k) as? JsonPrimitive)?.doubleOrNull
        val o = g.originMs
        val aimedMs = g.aimedMs(end)
        val reconMs = num(glob, "reconstruction_depuis_creation_ms")
        // Avec le protocole, origine = création de la session de mesure : time.complete_ms s'y rapporte.
        val toFileS = if (protocol && o != null && reconMs != null) reconMs / 1000.0 else null
        val firstBlockS = firstBlockMs?.let { b -> o?.let { (b - it) / 1000.0 } }
        val spanS = toFileS?.takeIf { it > 0 } ?: aimedMs?.let { it / 1000.0 }
        val bytes1 = num(glob, "octets_prouves")?.toLong()
        fun rate(d: Double?): Double? = if (d != null && spanS != null && spanS > 0) d / spanS else null
        val sw = switchInfo
        val firstSubmit = decodingSink?.firstSubmitMs?.get()?.takeIf { it >= 0 }?.let { it - t0 }
        return buildJsonObject {
            put(
                "protocole",
                "départ après ${g.needMs / 1000.0} s consécutives où s$src voit le bandeau (au moins ${(g.minBannerFraction * 100).toInt()} % des images " +
                    "traitées par le front, vérifié toutes les ${AimGate.WAIT_CHECK_MS} ms, dans une session native de VISÉE jetable) ; attente au plus " +
                    "${g.maxWaitMs / 1000} s ; ORIGINE = création de la session de MESURE, neuve (caméra non rouverte, mêmes réglages)",
            )
            put("source", src)
            put("n_s", g.needMs / 1000.0)
            put("max_s", g.maxWaitMs / 1000)
            put(
                "etat",
                when (g.phase) {
                    AimGate.Phase.RUNNING -> if (g.needMs > 0) "visee" else "sans_protocole"
                    AimGate.Phase.NEVER_AIMED -> "jamais_visee"
                    AimGate.Phase.WAITING -> "non_visee_a_l_arret"
                },
            )
            put("attente_visee_s", jsonNumber(g.waitStartMs?.let { g.waitedMs(end) / 1000.0 }))
            put("periode_stable_debut_s", jsonNumber(g.stableStartMs?.let { it / 1000.0 }))
            put("depart_s", jsonNumber(g.departMs?.let { it / 1000.0 }))
            put("origine_s", jsonNumber(o?.let { it / 1000.0 }))
            put("bascule", sw?.let { b ->
                buildJsonObject {
                    put("fermeture_visee_ms", b.aimClosedMs - b.detachStartMs)
                    put("creation_mesure_ms", b.attachedMs - b.aimClosedMs)
                    put("depart_a_origine_ms", b.originMs - b.departMs)
                    put("depart_a_premiere_image_mesure_ms", jsonNumber(firstSubmit?.let { it - b.departMs }))
                    put("origine_a_premiere_image_mesure_ms", jsonNumber(firstSubmit?.let { it - b.originMs }))
                    put("images_refusees_pendant_bascule", buildJsonObject { plan.sources.forEach { s -> put("s$s", decodingSink?.switchRefused?.get(s) ?: 0L) } })
                }
            } ?: JsonNull)
            put("symboles_recus_avant_origine", if (protocol && o != null) JsonPrimitive(0) else JsonNull)
            put(
                "note_symboles_avant_origine",
                if (protocol) "0 : session de mesure neuve créée à l'origine (la session de visée, jetable, n'ouvre aucun fichier et son magasin est effacé)"
                else "sans protocole (vq_visee_s 0) : la session décode dès l'ouverture de la caméra, origine au début de la capture",
            )
            put("fin_capture_s", end / 1000.0)
            put("temps_vise_s", jsonNumber(aimedMs?.let { it / 1000.0 }))
            put("pertes_visee_s", g.lostMs / 1000.0)
            put("pertes_visee", intervalsJson(g.lossIntervals(end)))
            put("gels_s", g.frozenMs / 1000.0)
            put("gels", intervalsJson(g.freezeIntervals(end)))
            put("verifications_apres_origine", g.checksAfter)
            put("verifications_sans_bandeau", g.badChecksAfter)
            put("verifications_sans_image_traitee", g.noDataChecksAfter)
            put("temps_jusqu_au_fichier_s", jsonNumber(toFileS))
            put("premier_bloc_s", jsonNumber(firstBlockS))
            put("premier_bloc_jusqu_au_fichier_s", jsonNumber(if (toFileS != null && firstBlockS != null) toFileS - firstBlockS else null))
            put("duree_debit_s", jsonNumber(spanS))
            put("octets_prouves_fin", jsonNumber(bytes1))
            put("octets_prouves_serie", buildJsonArray { bytesSeries.forEach { add(buildJsonArray { add(JsonPrimitive(it[0] / 1000.0)); add(JsonPrimitive(it[1])) }) } })
            put("debit_utile_vise_o_s", jsonNumber(if (protocol && bytes1 != null) rate(bytes1.toDouble()) else null))
            put("veille_source_de_visee", buildJsonObject {
                put("exemptee", exemptChecked == true)
                put("exemption_demandee", exemptSupported && plan.sources.size > 1)
                put("veille_possible", plan.sources.size > 1)
                put("images_ignorees_apres_origine", srcs.firstOrNull { (it["source"] as? JsonPrimitive)?.intOrNull == src }?.get("images_ignorees_veille") ?: JsonNull)
            })
            put("sources", buildJsonArray {
                for (s in plan.sources) {
                    val j = srcs.firstOrNull { (it["source"] as? JsonPrimitive)?.intOrNull == s }
                    val st = if (protocol) num(j, "etats_vus") else null
                    val bl = if (protocol) num(j, "blocs_valides") else null
                    add(buildJsonObject {
                        put("source", s)
                        put("etats_depuis_origine", jsonNumber(st))
                        put("etats_par_s_vise", jsonNumber(rate(st)))
                        put("blocs_depuis_origine", jsonNumber(bl))
                        put("blocs_par_s_vise", jsonNumber(rate(bl)))
                    })
                }
            })
            put(
                "note",
                "temps_jusqu_au_fichier_s : de l'origine (création de la session de mesure) à l'instant de reconstruction du natif " +
                    "(time.complete_ms) ; premier_bloc_s à ${AimGate.WAIT_CHECK_MS} ms près ; octets_prouves_serie : [s depuis l'origine, octets], " +
                    "relevé chaque seconde ; pertes_visee : images traitées SANS bandeau sur la source de visée ; gels : AUCUNE image traitée " +
                    "(pipeline figé ou caméra muette), comptés à part ; débit et états par seconde sur duree_debit_s (jusqu'au fichier s'il est " +
                    "reconstruit, sinon jusqu'à l'arrêt de la caméra ; la finalisation après l'arrêt peut prouver encore des octets) ; le temps " +
                    "visé natif (throughput, union des sources) n'est pas employé",
            )
        }
    }

    /** Bip court au départ réel, double à la fin (aucune permission). */
    private fun beep(end: Boolean) {
        try {
            val t = tone ?: ToneGenerator(AudioManager.STREAM_MUSIC, 90).also { tone = it }
            t.startTone(if (end) ToneGenerator.TONE_PROP_BEEP2 else ToneGenerator.TONE_PROP_BEEP, if (end) 400 else 200)
        } catch (e: RuntimeException) {
            Log.w(TAG, "bip impossible", e)
        }
    }

    /** Événements de la supervision et de la source, en lignes `evt` (fil de l'essai). */
    private fun drainEvents() {
        while (true) {
            val (at, ev) = events.poll() ?: return
            val o = eventJson(at, ev) ?: continue
            line(o)
            Log.i(TAG, "EVT $o")
        }
    }

    private fun eventJson(at: Long, ev: Any): JsonObject? {
        val s = at / 1000.0
        return when (ev) {
            is SupervisorEvent.Opening -> evt(s, "ouverture") { put("gen", ev.generation); put("sources", ints(ev.sources)); put("attente_fermeture_ms", ev.waitedCloseMs) }
            is SupervisorEvent.CloseStillBlocked -> {
                closeBlocked += ev.waitedMs
                evt(s, "fermeture_bloquee") { put("gen", ev.generation); put("attente_ms", ev.waitedMs); put("fermetures_en_cours", ev.pending); put("note", "réouverture quand même") }
            }
            is SupervisorEvent.ControlThreadLate -> {
                controlLate += ev.lateMs
                evt(s, "fil_controle_en_retard") { put("retard_ms", ev.lateMs); put("note", "appel Camera2 synchrone bloqué ? le chien de garde ne décide plus pendant ce temps") }
            }
            is SupervisorEvent.Configured -> {
                configTimes += ev.configMs
                evt(s, "configuree") { put("gen", ev.generation); put("configuration_ms", ev.configMs) }
            }
            is SupervisorEvent.AllStarted -> {
                if (captureStartMs == null) captureStartMs = at
                startTimes += ev.sinceOpenMs
                ev.recoveryMs?.let { recoveryTimes += it }
                evt(s, "images") { put("gen", ev.generation); put("premiere_image_toutes_sources_ms", ev.sinceOpenMs); put("recuperation_depuis_decision_ms", jsonNumber(ev.recoveryMs)) }
            }
            is SupervisorEvent.Restarting -> {
                val d = ev.decision
                val o = evt(s, "redemarrage") {
                    put("gen", d.generation)
                    put("incident", d.kind.name)
                    put("motif", d.reason)
                    put("muettes", ints(d.stalled))
                    put("sources", ints(d.sources))
                    put("abandonnee", jsonNumber(d.dropped?.toLong()))
                    put("tentative", d.attempt)
                    put("total", d.total)
                    put("delai_ms", d.delayMs)
                    put("silence_avant_decision_ms", jsonNumber(d.silentMs))
                }
                restarts += o
                o
            }
            is SupervisorEvent.GaveUp -> {
                gaveUp = ev.decision.reason
                errors += "abandon : ${ev.decision.reason}"
                evt(s, "abandon") { put("gen", ev.decision.generation); put("incident", ev.decision.kind.name); put("motif", ev.decision.reason) }
            }
            is SupervisorEvent.Stale -> {
                staleCallbacks += "${ev.what} gen ${ev.generation}"
                evt(s, "rappel_perime") { put("gen", ev.generation); put("quoi", ev.what) }
            }
            is SupervisorEvent.Paused -> evt(s, if (ev.paused) "pause" else "reprise") {}
            is SupervisorEvent.Stopped -> evt(s, "arret") {}
            is SourceEvent.SessionCheck -> {
                val o = evt(s, "controle_session") {
                    put("gen", ev.generation)
                    put("isSessionConfigurationSupported", ev.supported?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("detail", ev.detail)
                    put("note", "contrôle préalable, pas une preuve de stabilité")
                }
                sessionChecks += o
                o
            }
            is SourceEvent.Closed -> {
                closeTimes += ev.closeMs
                evt(s, "fermeture") { put("gen", ev.generation); put("fermeture_ms", ev.closeMs); put("motif", ev.reason) }
            }
            is SourceEvent.DeviceProblem -> evt(s, "camera") { put("gen", ev.generation); put("quoi", ev.what); put("courante", ev.current) }
            is SourceEvent.RequestApplied -> evt(s, "requete") { put("gen", ev.generation); put("notes", buildJsonArray { ev.notes.forEach { add(JsonPrimitive(it)) } }) }
            is String -> when {
                ev.startsWith("decodage:") -> evt(s, "decodage") { put("quoi", ev.removePrefix("decodage:")) }
                ev.startsWith("visee:") -> evt(s, "visee") { put("quoi", ev.removePrefix("visee:")) }
                ev.startsWith("brut:") -> evt(s, "brut") { put("quoi", ev.removePrefix("brut:")) }
                else -> evt(s, "injection") { put("quoi", ev) }
            }
            else -> null
        }
    }

    private inline fun evt(s: Double, type: String, body: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit): JsonObject = buildJsonObject {
        put("t", "evt")
        put("s", s)
        put("type", type)
        body()
    }

    private fun line(o: JsonObject) {
        try {
            trace?.apply {
                write(o.toString())
                write("\n")
                flush()
            }
        } catch (e: IOException) {
            if (errors.none { it.startsWith("trace") }) errors += "trace : ${e.message}"
        }
    }

    // ------------------------------------------------------------------ rapport

    private fun writeReport(wallStart: Long, ok: Boolean, discovery: DiscoveryReport?, plan: CapturePlan?, totals: JsonElement, device: JsonObject?) {
        val v = verdict
        val good = ok && errors.isEmpty() && (args.discoveryOnly || v?.ok == true)
        val state = when {
            args.discoveryOnly -> if (good) PlanVerdict.TERMINE else PlanVerdict.ECHEC
            v == null -> PlanVerdict.ECHEC
            else -> v.state
        }
        val report = buildJsonObject {
            put("format", REPORT_FORMAT)
            put(
                "nature",
                if (args.discoveryOnly) "DÉCOUVERTE des caméras (aucune caméra ouverte)"
                else if (args.decode != null) {
                    "MESURE de capture multicapteur Camera2 AVEC DÉCODAGE : images soumises à la session rapide native multi-sources"
                } else {
                    "MESURE de capture multicapteur Camera2 sur l'appareil (puits de statistiques, AUCUN décodage optique)"
                },
            )
            put("run_id", runId)
            put("debut_unix_ms", wallStart)
            put("fin_unix_ms", System.currentTimeMillis())
            put("duree_s", elapsedMs() / 1000.0)
            put("ok", good)
            put("etat", state)
            put("plan_tenu", if (args.discoveryOnly) JsonNull else JsonPrimitive(v?.held == true))
            put("erreurs", buildJsonArray { (errors + v?.reasons.orEmpty()).distinct().forEach { add(JsonPrimitive(it)) } })
            put("appareil", deviceJson())
            put("application", buildJsonObject {
                put("version", BuildConfig.VERSION_NAME)
                put("debug", BuildConfig.DEBUG)
            })
            put("parametres", args.toJson())
            put("decouverte", discovery?.let { d ->
                buildJsonObject {
                    put("fichier", "decouverte.json")
                    put("groupes", buildJsonArray { d.groups.forEach { g -> add(JsonPrimitive("${g.logicalId}:${g.physicalIds.joinToString("/")}")) } })
                    put("groupe_par_defaut", d.preferredGroup()?.logicalId)
                    put("synchronisation", d.preferredGroup()?.let { JsonPrimitive(Cam2.syncName(it.syncType)) } ?: JsonNull)
                    put("stream_use_cases", d.preferredGroup()?.let { g -> buildJsonArray { g.streamUseCases.forEach { add(JsonPrimitive(it)) } } } ?: JsonArray(emptyList()))
                    put("concurrentes", d.concurrentSets?.let { sets -> buildJsonArray { sets.forEach { add(JsonPrimitive(it.joinToString(","))) } } } ?: JsonNull)
                }
            } ?: JsonNull)
            put("plan", plan?.toJson() ?: JsonNull)
            put("cumuls", totals)
            put("redemarrages", buildJsonArray { restarts.forEach { add(it) } })
            put("abandon", gaveUp)
            put("configuration_ms", longs(configTimes))
            put("premiere_image_ms", longs(startTimes))
            put("recuperation_ms", longs(recoveryTimes))
            put(
                "note_recuperation",
                "recuperation_ms : de la DÉCISION de redémarrage à la première image de toutes les sources ; la détection " +
                    "(silence_avant_decision_ms de chaque redémarrage, ≥ le seuil) s'y ajoute",
            )
            put("fermeture_ms", longs(closeTimes))
            put("fermetures_bloquees_ms", longs(closeBlocked))
            put("fil_controle_retards_ms", longs(controlLate))
            put("controles_session", buildJsonArray { sessionChecks.forEach { add(it) } })
            put("rappels_perimes", buildJsonArray { staleCallbacks.forEach { add(JsonPrimitive(it)) } })
            put("mesures", device ?: JsonNull)
            put("arret", stopReason)
            put("debut_capture_s", jsonNumber(captureStartMs?.let { it / 1000.0 }))
            put("duree_capture_s", jsonNumber(captureStartMs?.let { s -> captureEndMs?.let { e -> (e - s) / 1000.0 } }))
            put(
                "note_duree",
                "duree_capture_s : de la première image de toutes les sources à l'arrêt de la caméra ; vq_secondes s'applique depuis " +
                    "l'origine de la visée stable (section visee) avec le protocole, sinon depuis la première image de toutes les sources",
            )
            put("decodage", decodeReport ?: JsonNull)
            put("visee", visee ?: JsonNull)
            put("libelle", args.label)
            put("enregistrement_brut", rawReport ?: JsonNull)
            put("gpu", "non sollicité : plan Y lu sur CPU ; un traitement GPU direct sur les textures reste à mesurer")
        }
        try {
            outDir.mkdirs()
            writeAtomic(File(outDir, "rapport.json"), report.toString())
            writeAtomic(File(outDir, "etat.json"), buildJsonObject {
                put("run_id", runId)
                put("etat", state)
            }.toString())
        } catch (e: Exception) {
            Log.e(TAG, "écriture du rapport", e)
        }
        Log.i(TAG, "VQMC DONE run=$runId ok=$good etat=$state erreurs=${errors.size} sortie=${outDir.absolutePath}")
        say("terminé : $state ; ${restarts.size} redémarrage(s)${gaveUp?.let { " ; abandon : $it" } ?: ""}")
        onFinished(good)
    }

    private fun deviceJson(): JsonObject = buildJsonObject {
        put("fabricant", Build.MANUFACTURER)
        put("modele", Build.MODEL)
        put("android", Build.VERSION.RELEASE)
        put("sdk", Build.VERSION.SDK_INT)
        put("abi", Build.SUPPORTED_ABIS.firstOrNull() ?: "")
        put("pid", Process.myPid())
    }

    private fun writeAtomic(f: File, text: String) {
        val tmp = File(f.parentFile, f.name + ".tmp")
        tmp.writeText(text + "\n")
        if (!tmp.renameTo(f)) {
            f.delete()
            if (!tmp.renameTo(f)) throw IOException("renommage de ${tmp.name} impossible")
        }
    }

    /** Delta d'un compteur cumulé (clé libre), null si absent. */
    private fun delta(key: String, cur: Long?): Long? {
        if (cur == null) return null
        val p = framePrev.put(key, cur)
        return if (p == null) cur else cur - p
    }

    /** Aide au cadrage avec décodage : états, blocs valides, images avec bandeau, par seconde (instantané natif). */
    private fun framingFrom(v: MultiSnapshotView, plan: CapturePlan, session: String): Map<Int, Framing> = plan.sources.associateWith { s ->
        Framing(
            statesPerS = delta("${session}e$s", v.long(v.fusion(s), "states")),
            blocksPerS = delta("${session}b$s", v.long(v.fusion(s), "blocks_accepted")),
            bannerPerS = delta("${session}w$s", v.long(v.source(s), "frames", "with_banner")),
            framesPerS = delta("${session}f$s", v.long(v.source(s), "frames", "accepted")),
            decoding = true,
            standby = v.standbyActive(s),
            standbySkippedPerS = delta("${session}v$s", v.long(v.source(s), "frames", "skipped_standby")),
        )
    }

    /** Sans décodage : images reçues par seconde seulement. */
    private fun framingFromCounters(ctl: MultiCaptureController, plan: CapturePlan): Map<Int, Framing> = plan.sources.associateWith { s ->
        Framing(null, null, null, delta("r$s", ctl.counters.received.get(s)), decoding = false)
    }

    /** Coût de l'aperçu sur la dernière seconde (copies sur les fils des images, rendu sur le fil de l'interface). */
    private fun previewJson(pv: PreviewSink): JsonObject {
        val cur = longArrayOf(pv.copies.get(), pv.copyNs.get(), pv.renderNs.get(), pv.renders.get())
        val d = LongArray(4) { cur[it] - previewPrev[it] }
        previewPrev = cur
        return buildJsonObject {
            put("copies", d[0])
            put("copie_ms", d[1] / 1e6)
            put("rendu_ms", d[2] / 1e6)
            put("rendus", d[3])
            put("note", "vignettes tirées des images déjà capturées, aucun flux caméra en plus")
        }
    }

    /** Ligne de journal : progression et contribution par source (nombres de l'instantané natif). */
    private fun decodeCompact(v: MultiSnapshotView, plan: CapturePlan): String =
        "dec ${v.state} ${v.fraction?.let { "%.1f%%".format(Locale.ROOT, it * 100) } ?: "-"} premiers-arrivés " +
            plan.sources.joinToString(" ") { s -> "s$s=${v.symbolsNew(s) ?: "-"}" }

    /** Texte d'écran du décodage (nombres de l'instantané natif). */
    private fun decodeScreen(v: MultiSnapshotView, plan: CapturePlan): String {
        val g = v.globalJson()
        val sb = StringBuilder("décodage : ${v.state} ; fichier ${v.verifiedBytes ?: 0} / ${v.fileSize ?: "?"} octets prouvés ; ")
            .append("états distincts ${g["etats_distincts"]}, communs ${g["etats_communs"]} ; contradictions ${g["contradictions"]} ; ")
            .append("débit moyen ${g["debit_utile_moyen_o_s"]} o/s ; temps utile jusqu'au fichier ${g["temps_utile_reconstruction_s"]} s\n")
        for (s in plan.sources) {
            val j = v.sourceJson(s)
            sb.append("  s$s : états ${j["etats_vus"]} (exclusifs ${j["etats_exclusifs"]}, partagés ${j["etats_partages"]}), blocs ${j["blocs_valides"]}, ")
                .append("symboles « premiers arrivés » ${j["symboles_premiers_arrives"]}, doublons soi ${j["doublons_soi"]} / autrui ${j["doublons_autrui"]}, ")
                .append("images acceptées ${j["fps_images_acceptees"]} i/s\n")
        }
        return sb.toString()
    }

    companion object {
        private const val TAG = "VQ-MC"
        private const val HISTORY = 256
        const val RAW_DIR = "brut"
        const val TRACE_FORMAT = "vq-mc-trace-1"
        const val REPORT_FORMAT = "vq-mc-rapport-1"

        fun defaultRunId(): String = "mc-" + SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(Date())

        fun ints(l: List<Int>): JsonArray = buildJsonArray { l.forEach { add(JsonPrimitive(it)) } }
        fun longs(l: List<Long>): JsonArray = buildJsonArray { l.forEach { add(JsonPrimitive(it)) } }
    }
}

/**
 * Statistiques à la seconde (fil de l'essai) : différences des compteurs cumulés, état du chien
 * de garde, synchronisation de la fenêtre, appareil. [compact] : ligne du journal ; [screen] :
 * texte de l'écran.
 */
private class StatsTick(private val ctl: MultiCaptureController, private val sink: StatsFrameSink, private val basePlan: CapturePlan) {
    private val n = ctl.counters.n
    private val prev = Array(16) { LongArray(n) }
    private val activeTime = ActiveTime(n)
    private val tsRef = LongArray(64)
    private val tsOther = LongArray(64)
    private var prevResults = 0L
    private var prevFailures = 0L
    private var prevMs = 0L
    var compact = ""
        private set
    var screen = ""
        private set

    private fun delta(k: Int, s: Int, cur: Long): Long {
        val d = cur - prev[k][s]
        prev[k][s] = cur
        return d
    }

    fun second(nowMs: Long, r: DeviceReading, before: DeviceReading): JsonObject {
        val c = ctl.counters
        val wd = ctl.watchdog
        val plan = ctl.source.currentPlan ?: basePlan
        val dt = (nowMs - prevMs).coerceAtLeast(1) / 1000.0
        activeTime.add(nowMs - prevMs, wd.phase == WatchPhase.RUNNING, wd.active)
        prevMs = nowMs
        val statuses = wd.statuses(ctl.clock(), basePlan.sources).associateBy { it.source }
        val win = ctl.sync.snapshot(plan.referenceSource, plan.sources)
        val res = ctl.source.captureResults.get()
        val fail = ctl.source.captureFailures.get()
        val dRes = res - prevResults
        val dFail = fail - prevFailures
        prevResults = res
        prevFailures = fail
        val sb = StringBuilder("MC ${nowMs / 1000}s gen${wd.generation} ${wd.phase}")
        val scr = StringBuilder("${nowMs / 1000} s ; génération ${wd.generation} ; ${wd.phase} ; redémarrages ${wd.restartsTotal}, replis ${wd.fallbacks}\n")
        val sources = buildJsonArray {
            for (sp in basePlan.streams) {
                val s = sp.source
                val rx = delta(0, s, c.received.get(s))
                val dl = delta(1, s, c.delivered.get(s))
                val rf = delta(2, s, c.refused.get(s))
                val inj = delta(3, s, c.injected.get(s))
                val me = delta(4, s, c.metaExact.get(s))
                val mm = delta(5, s, c.metaMissing.get(s))
                val bl = delta(6, s, c.buffersLost.get(s))
                val pm = delta(7, s, c.physResultMissing.get(s))
                val re = delta(8, s, c.readerErrors.get(s))
                val late = delta(9, s, c.metaLate.get(s))
                val eqLog = delta(10, s, c.tsEqualLogical.get(s))
                val metaPrev = delta(11, s, c.metaPrevious.get(s))
                val gapSum = delta(12, s, c.imageGapSumNs.get(s))
                val gapN = delta(13, s, c.imageGapN.get(s))
                val tsExact = delta(14, s, c.physTsExact.get(s))
                val tsEst = delta(15, s, c.physTsEstimated.get(s))
                val st = statuses[s]
                val period = win.periods.firstOrNull { it.source == s }
                val luma = sink.takeMeanLuma(s)
                val activeNow = s in plan.sources
                add(buildJsonObject {
                    put("source", s)
                    put("id_physique", sp.physicalId)
                    put("focale_mm", sp.focalMm?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("taille", "${sp.size.width}x${sp.size.height}")
                    put("format", sp.format.label)
                    put("use_case", sp.useCase?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("active", activeNow)
                    put("etat", st?.state?.name ?: "INACTIVE")
                    put("silence_ms", jsonNumber(st?.silentMs))
                    put("fps", rx / dt)
                    put("recues", rx)
                    put("livrees", dl)
                    put("abandonnees_puits", rf)
                    put("masquees_injection", inj)
                    put("meta_exactes", me)
                    put("meta_non_dispo_image", mm)
                    put("meta_tardives", late)
                    put("ts_egal_logique", eqLog)
                    put("meta_precedentes", metaPrev)
                    put("ecart_ts_physique_image_moy_us", jsonNumber(if (gapN > 0) gapSum / 1e3 / gapN else null))
                    put("ecart_ts_physique_image_dernier_us", jsonNumber(if (c.imageGapN.get(s) > 0) c.imageGapLastNs.get(s) / 1e3 else null))
                    put("horodatage_physique_exact", tsExact)
                    put("horodatage_physique_estime", tsEst)
                    put("resultat_physique_absent", pm)
                    put("tampons_perdus", bl)
                    put("erreurs_lecteur", re)
                    put("periode_capteur_ms", jsonNumber(period?.meanNs?.takeIf { !it.isNaN() }?.div(1e6)))
                    put("ecart_max_ms", jsonNumber(period?.maxNs?.let { it / 1e6 }))
                    put("pose_ns", c.lastExposureNs.get(s).takeIf { it >= 0 }?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("iso", c.lastIso.get(s).takeIf { it >= 0 }?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("skew_ns", c.lastSkewNs.get(s).takeIf { it >= 0 }?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("duree_image_ns", c.lastFrameDurationNs.get(s).takeIf { it >= 0 }?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("af", c.lastAfState.get(s).takeIf { it >= 0 }?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("luma_moyenne", jsonNumber(luma))
                })
                sb.append(" [s$s ${"%.1f".format(Locale.ROOT, rx / dt)}i/s ab$rf ${st?.state?.name ?: "-"}]")
                scr.append("s$s ${sp.physicalId ?: "natif"} f=${sp.focalMm ?: "?"} ${sp.size} ${sp.format.label} : ${"%.1f".format(Locale.ROOT, rx / dt)} i/s, ")
                    .append("abandons $rf, ${st?.state?.name ?: "-"}, pose ${c.lastExposureNs.get(s).takeIf { it >= 0 }?.let { "%.2f ms".format(Locale.ROOT, it / 1e6) } ?: "?"}, ")
                    .append("ISO ${c.lastIso.get(s).takeIf { it >= 0 } ?: "?"}, skew ${c.lastSkewNs.get(s).takeIf { it >= 0 }?.let { "%.2f ms".format(Locale.ROOT, it / 1e6) } ?: "?"}\n")
            }
        }
        val sync = buildJsonArray {
            for (p in win.pairs) {
                add(buildJsonObject {
                    put("ref", p.ref)
                    put("source", p.source)
                    put("type_synchronisation", Cam2.syncName(plan.syncType))
                    put("n", p.n)
                    put("decalage_moy_us", jsonNumber(us(p.meanNs)))
                    put("decalage_ecart_type_us", jsonNumber(us(p.sdNs)))
                    put("decalage_min_us", jsonNumber(p.minNs?.let { it / 1e3 }))
                    put("decalage_max_us", jsonNumber(p.maxNs?.let { it / 1e3 }))
                    put("derive_us", jsonNumber(us(p.driftNs)))
                    put("cumul_n", p.cumulativeN)
                    put("cumul_moy_us", jsonNumber(us(p.cumulativeMeanNs)))
                    put("cumul_ecart_type_us", jsonNumber(us(p.cumulativeSdNs)))
                    put("diff_pose_moy_us", jsonNumber(us(p.exposureDiffNs)))
                })
                if (p.n > 0) {
                    sb.append(" sync s${p.source}-s${p.ref} ${"%+.3f".format(Locale.ROOT, p.meanNs / 1e6)}ms±${"%.3f".format(Locale.ROOT, if (p.sdNs.isNaN()) 0.0 else p.sdNs / 1e6)}")
                    scr.append("décalage s${p.source} − s${p.ref} : ${"%+.3f".format(Locale.ROOT, p.meanNs / 1e6)} ms ± ${"%.3f".format(Locale.ROOT, if (p.sdNs.isNaN()) 0.0 else p.sdNs / 1e6)} (cumul ${"%+.3f".format(Locale.ROOT, p.cumulativeMeanNs / 1e6)} ms)\n")
                }
            }
        }
        // Seconde mesure, sans métadonnées : appariement des horodatages des 64 dernières images.
        val nRef = ctl.source.imageTimestamps[plan.referenceSource].copyTo(tsRef)
        // Demi-période MESURÉE de la référence (sinon celle demandée).
        val measured = win.periods.firstOrNull { it.source == plan.referenceSource }?.meanNs?.takeIf { !it.isNaN() && it > 0 }
        val half = ((measured ?: (1e9 / plan.fps)) / 2).toLong()
        val syncImages = buildJsonArray {
            for (s in plan.sources) {
                if (s == plan.referenceSource) continue
                val nO = ctl.source.imageTimestamps[s].copyTo(tsOther)
                val o = ImageSync.offsets(tsRef, nRef, tsOther, nO, half)
                add(buildJsonObject {
                    put("ref", plan.referenceSource)
                    put("source", s)
                    put("type_synchronisation", Cam2.syncName(plan.syncType))
                    put("demi_periode_us", half / 1e3)
                    put("images_ref", nRef)
                    put("appariees", o.n)
                    put("decalage_moy_us", jsonNumber(us(o.meanNs)))
                    put("decalage_ecart_type_us", jsonNumber(us(o.sdNs)))
                    put("decalage_min_us", jsonNumber(o.minNs?.let { it / 1e3 }))
                    put("decalage_max_us", jsonNumber(o.maxNs?.let { it / 1e3 }))
                })
            }
        }
        val cpuCores = (r.processCpuMs - before.processCpuMs) / 1000.0 / ((r.elapsedRealtimeNs - before.elapsedRealtimeNs) / 1e9).coerceAtLeast(1e-3)
        sb.append(" therm ${r.thermalStatus ?: "-"} cpu ${"%.2f".format(Locale.ROOT, cpuCores)}")
        scr.append("résultats $dRes/s (partiels ${win.partialResults}), échecs $dFail ; thermique ${r.thermalStatus ?: "?"}, marge ${r.thermalHeadroom10s?.let { "%.2f".format(Locale.ROOT, it) } ?: "?"} ; CPU application ${"%.2f".format(Locale.ROOT, cpuCores)} cœur")
        compact = sb.toString()
        screen = scr.toString()
        return buildJsonObject {
            put("t", "stats")
            put("s", nowMs / 1000.0)
            put("gen", wd.generation)
            put("phase", wd.phase.name)
            put("redemarrages", wd.restartsTotal)
            put("replis", wd.fallbacks)
            put("sources_actives", MultiCamRunner.ints(plan.sources))
            put("resultats", dRes)
            put("resultats_partiels", win.partialResults)
            put("echecs_capture", dFail)
            put("images_perimees", ctl.source.staleFrames.get())
            put("sources", sources)
            put("sync", sync)
            put("sync_images", syncImages)
            put("puits_refuse", sink.refuse)
            put("thermique", buildJsonObject {
                put("statut", jsonNumber(r.thermalStatus?.toLong()))
                put("marge_10s", jsonNumber(r.thermalHeadroom10s))
                put("batterie_dc", jsonNumber(r.batteryTemperatureDc))
            })
            put("cpu_application_coeurs", cpuCores)
        }
    }

    private fun us(ns: Double): Double? = if (ns.isNaN()) null else ns / 1e3

    fun totals(nowMs: Long): JsonObject {
        val c = ctl.counters
        val s0 = nowMs / 1000.0
        return buildJsonObject {
            put("duree_s", s0)
            put("generation_finale", ctl.watchdog.generation)
            put("redemarrages", ctl.watchdog.restartsTotal)
            put("replis", ctl.watchdog.fallbacks)
            put("resultats_capture", ctl.source.captureResults.get())
            put("echecs_capture", ctl.source.captureFailures.get())
            put("images_perimees", ctl.source.staleFrames.get())
            put("puits_configurations", sink.configurations)
            put("type_synchronisation", Cam2.syncName(basePlan.syncType))
            put(
                "note_metadonnees",
                "meta_non_dispo_image : résultat physique absent OU pas encore arrivé quand l'image est remise (pose, ISO, skew = -1) ; " +
                    "meta_tardives : résultats arrivés après leur image ; meta_precedentes : images remises avec la pose, l'ISO et le skew du " +
                    "résultat précédent du même capteur ; association image / résultat par l'horodatage LOGIQUE de la requête (celui des " +
                    "images) ; ecart_ts_physique_image : SENSOR_TIMESTAMP physique − horodatage de l'image ; ts_egal_logique : horodatage physique identique à celui du résultat " +
                    "logique (normal pour le capteur actif de la caméra logique, suspect pour les autres) ; horodatage_physique_exact / _estime : " +
                    "images remises avec le SENSOR_TIMESTAMP physique exact (résultat déjà là) ou estimé (horodatage de l'image + écart physique − " +
                    "logique du résultat précédent du même capteur) ; le reste : horodatage de l'image",
            )
            put("sources", buildJsonArray {
                for (sp in basePlan.streams) {
                    val s = sp.source
                    add(buildJsonObject {
                        put("source", s)
                        put("id_physique", sp.physicalId)
                        put("recues", c.received.get(s))
                        put("livrees", c.delivered.get(s))
                        put("acceptees_puits", sink.accepted.get(s))
                        put("abandonnees_puits", c.refused.get(s))
                        put("masquees_injection", c.injected.get(s))
                        put("meta_exactes", c.metaExact.get(s))
                        put("meta_non_dispo_image", c.metaMissing.get(s))
                        put("meta_tardives", c.metaLate.get(s))
                        put("meta_precedentes", c.metaPrevious.get(s))
                        put("ecart_ts_physique_image_moy_us", jsonNumber(c.imageGapN.get(s).takeIf { it > 0 }?.let { c.imageGapSumNs.get(s) / 1e3 / it }))
                        put("ts_egal_logique", c.tsEqualLogical.get(s))
                        put("horodatage_physique_exact", c.physTsExact.get(s))
                        put("horodatage_physique_estime", c.physTsEstimated.get(s))
                        put("resultat_physique_absent", c.physResultMissing.get(s))
                        put("tampons_perdus", c.buffersLost.get(s))
                        put("erreurs_lecteur", c.readerErrors.get(s))
                        put("temps_actif_s", activeTime.seconds(s))
                        put("fps_moyen", jsonNumber(activeTime.fps(s, c.received.get(s))))
                        put("fps_sur_duree_totale", if (s0 > 0) c.received.get(s) / s0 else 0.0)
                    })
                }
            })
        }
    }
}
