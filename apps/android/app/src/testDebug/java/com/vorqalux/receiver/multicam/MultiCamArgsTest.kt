package com.vorqalux.receiver.multicam

import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.multi.ManualExposure
import com.vorqalux.receiver.camera.multi.RequestTemplate
import com.vorqalux.receiver.camera.multi.SensorSelection
import com.vorqalux.receiver.camera.multi.StreamFormat
import com.vorqalux.receiver.camera.multi.UseCaseOption
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** Essai multicapteur (débogage seulement) : extras de l'intention et calendrier des pannes injectées. */
class MultiCamArgsTest {
    @Test
    fun defaultsAreAllSensorsAt960x720For60Seconds() {
        val a = MultiCamArgsParser.parse(mapOf("android.intent.extra.X" to 3))
        assertEquals(SensorSelection.All, a.spec.selection)
        assertEquals(listOf(Size2(960, 720)), a.spec.sizes)
        assertEquals(listOf(StreamFormat.YUV), a.spec.formats)
        assertEquals(UseCaseOption.None, a.spec.useCases)
        assertEquals(RequestTemplate.PREVIEW, a.spec.template)
        assertNull(a.spec.manual)
        assertEquals(60, a.seconds)
        assertEquals(3_000L, a.stallMs)
        assertTrue(a.faults.isEmpty())
        assertFalse(a.discoveryOnly)
    }

    @Test
    fun typicalAmStartExtrasAreParsed() {
        val a = MultiCamArgsParser.parse(
            mapOf(
                "vq_capteurs" to "0,1,2",
                "vq_tailles" to "1920x1440,960x720,960×720",
                "vq_formats" to "yuv,prive,yuv",
                "vq_uc" to "distincts",
                "vq_risque_redemarrage" to true,
                "vq_secondes" to 120,
                "vq_fps" to "30",
                "vq_gabarit" to "video",
                "vq_reglages" to "manuel",
                "vq_pose_us" to 4000,
                "vq_iso" to 200,
                "vq_seuil_ms" to 2000,
                "vq_panne" to "toutes@20;source1@40+5;puits@60",
                "vq_panne_persistante" to "oui",
                "vq_pause" to "80+5",
                "vq_id" to "trio-uc",
                "vq_groupe" to "L9",
            ),
        )
        assertEquals(SensorSelection.Sensors(listOf(0, 1, 2)), a.spec.selection)
        assertEquals(listOf(Size2(1920, 1440), Size2(960, 720), Size2(960, 720)), a.spec.sizes)
        assertEquals(listOf(StreamFormat.YUV, StreamFormat.PRIVATE, StreamFormat.YUV), a.spec.formats)
        assertEquals(UseCaseOption.Distinct, a.spec.useCases)
        assertEquals(RequestTemplate.RECORD, a.spec.template)
        assertEquals(ManualExposure(4_000_000L, 200), a.spec.manual)
        assertEquals("L9", a.spec.groupId)
        assertEquals(120, a.seconds)
        assertEquals(2_000L, a.stallMs)
        assertEquals(listOf("toutes@20", "source1@40+5", "puits@60+10"), a.faults.map { it.label })
        assertTrue(a.persistentFaults)
        assertEquals(PauseSpec(80.0, 5.0), a.pause)
        assertEquals("trio-uc", a.runId)
        val j = a.toJson()
        assertEquals("0,1,2", j["vq_capteurs"]!!.jsonPrimitive.content)
        assertEquals(3, j["vq_panne"]!!.jsonArray.size)
    }

    @Test
    fun selectionsAndUseCaseForms() {
        assertEquals(SensorSelection.Native, MultiCamArgsParser.selection("natif"))
        assertEquals(SensorSelection.Sensors(listOf(0, 2)), MultiCamArgsParser.selection("s0+s2"))
        assertEquals(SensorSelection.All, MultiCamArgsParser.selection("tous"))
        assertEquals(UseCaseOption.Explicit(listOf(1L, 3L, 5L)), MultiCamArgsParser.useCases("1,3,5"))
        assertEquals(UseCaseOption.None, MultiCamArgsParser.useCases("aucun"))
    }

    @Test
    fun badExtrasAreRefused() {
        fun bad(vararg kv: Pair<String, Any?>) = assertThrows(IllegalArgumentException::class.java) { MultiCamArgsParser.parse(mapOf(*kv)) }
        bad("vq_inconnu" to 1)
        bad("vq_capteurs" to "0,0")
        bad("vq_capteurs" to "9")
        bad("vq_tailles" to "960")
        bad("vq_formats" to "jpeg")
        bad("vq_uc" to "7")
        // Incident du 2026-12-09 : PRIVATE et use cases imposés seulement sur demande explicite.
        val e = assertThrows(IllegalArgumentException::class.java) { MultiCamArgsParser.parse(mapOf("vq_formats" to "prive,yuv,prive")) }
        assertTrue(e.message!!.contains("REDÉMARRER LE TÉLÉPHONE"))
        bad("vq_uc" to "distincts")
        bad("vq_uc" to "1,3,5", "vq_risque_redemarrage" to false)
        MultiCamArgsParser.parse(mapOf("vq_uc" to "distincts", "vq_risque_redemarrage" to true))
        bad("vq_secondes" to 0)
        bad("vq_secondes" to "1.5")
        bad("vq_seuil_ms" to 100)
        bad("vq_gabarit" to "photo")
        bad("vq_pose_us" to 4000) // sans vq_reglages manuel
        bad("vq_panne" to "tout@20")
        bad("vq_panne" to "source1@20+0")
        bad("vq_pause" to "15")
        bad("vq_id" to "../x")
        bad("vq_capteurs" to 3)
    }

    @Test
    fun faultWithoutDurationMasksOnlyTheGenerationItStartedIn() {
        var now = 0L
        val f = FaultSchedule(MultiCamArgsParser.faults("toutes@20"), persistent = false) { now }
        assertTrue(f.pass(0, 1))
        now = 20_000
        assertFalse(f.pass(0, 1))
        assertFalse(f.pass(2, 1))
        assertEquals(1, f.armedAt(0))
        // Après le redémarrage (génération 2) : la panne est levée.
        assertTrue(f.pass(0, 2))
        assertFalse(f.sinkRefusing(now))
    }

    @Test
    fun persistentSourceFaultSurvivesRestartsAndTimedFaultsEnd() {
        var now = 0L
        val p = FaultSchedule(MultiCamArgsParser.faults("source1@10"), persistent = true) { now }
        now = 10_000
        assertFalse(p.pass(1, 1))
        assertTrue(p.pass(0, 1))
        assertFalse(p.pass(1, 5))
        val t = FaultSchedule(MultiCamArgsParser.faults("source1@10+5;puits@30+2"), persistent = false) { now }
        now = 12_000
        assertFalse(t.pass(1, 1))
        assertFalse(t.pass(1, 2)) // durée donnée : vaut quelle que soit la génération
        now = 15_000
        assertTrue(t.pass(1, 2))
        now = 31_000
        assertTrue(t.sinkRefusing(now))
        assertTrue(t.pass(0, 2))
        now = 32_000
        assertFalse(t.sinkRefusing(now))
    }

    @Test
    fun verdictSaysWhetherThePlanWasHeld() {
        val ok = PlanVerdict.of(listOf(0, 1, 2), listOf(0, 1, 2), 0, null, true, emptyList())
        assertTrue(ok.ok)
        assertTrue(ok.held)
        assertEquals(PlanVerdict.TERMINE, ok.state)
        // Repli en route : dégradé, jamais « ok ».
        val deg = PlanVerdict.of(listOf(0, 1, 2), listOf(0, 1), 1, null, true, emptyList())
        assertFalse(deg.ok)
        assertFalse(deg.held)
        assertEquals(PlanVerdict.DEGRADE, deg.state)
        assertTrue(deg.reasons.single().contains("plan non tenu"))
        // Repli monocaméra dès le plan alors que des capteurs étaient demandés : dégradé aussi.
        assertEquals(PlanVerdict.DEGRADE, PlanVerdict.of(listOf(0), listOf(0), 0, null, true, emptyList(), nativeFallbackAtPlan = true).state)
        // Combinaison refusée ou permission absente : abandon, échec net et motivé.
        val refused = PlanVerdict.of(listOf(0, 1, 2), listOf(0, 1, 2), 0, "COMBINATION_REFUSED : session refusée", false, listOf("abandon : COMBINATION_REFUSED : session refusée"))
        assertEquals(PlanVerdict.ECHEC, refused.state)
        assertTrue(refused.reasons.any { it.contains("COMBINATION_REFUSED") })
        assertTrue(refused.reasons.any { it.contains("jamais configurée") })
        assertEquals(PlanVerdict.ECHEC, PlanVerdict.of(listOf(0), listOf(0), 0, null, true, listOf("trace : disque plein")).state)
    }

    @Test
    fun meanRateIsComputedOnActiveTimeOnly() {
        val a = ActiveTime(3)
        a.add(1_000, running = false, active = listOf(0, 1, 2)) // ouverture
        repeat(10) { a.add(1_000, running = true, active = listOf(0, 1, 2)) }
        a.add(2_000, running = false, active = listOf(0, 1, 2)) // redémarrage
        repeat(20) { a.add(1_000, running = true, active = listOf(0, 1)) } // source 2 abandonnée
        assertEquals(30.0, a.seconds(0), 1e-9)
        assertEquals(10.0, a.seconds(2), 1e-9)
        assertEquals(30.0, a.fps(2, 300)!!, 1e-9)
        assertEquals(30.0, a.fps(0, 900)!!, 1e-9)
        assertNull(ActiveTime(1).fps(0, 10))
    }

    @Test
    fun injectionsAreDatedFromTheSameOrigin() {
        assertEquals(19_250L, delayFromOrigin(20.0, 750))
        assertEquals(0L, delayFromOrigin(0.5, 750))
    }

    @Test
    fun decodingUsesTheFastModeCameraSettingsByDefault() {
        val a = MultiCamArgsParser.parse(mapOf("vq_decodage" to true, "vq_capteurs" to "1,2"))
        val d = a.decode!!
        assertEquals(listOf(Size2(1920, 1080)), a.spec.sizes)
        assertEquals(RequestTemplate.RECORD, a.spec.template)
        assertEquals(ManualExposure(8_000_000L, 110), a.spec.manual)
        assertEquals(com.vorqalux.receiver.engine.PipelineShape(2, 2), d.shape)
        assertEquals(16, d.threadBudget)
        assertFalse(d.equalizer)
        assertTrue(d.stopOnFile)
        assertTrue(d.nativeTrace)
        assertNull(d.expectedSha256)
        // Réglages explicites : respectés.
        val b = MultiCamArgsParser.parse(
            mapOf(
                "vq_decodage" to "oui", "vq_reglages" to "auto", "vq_gabarit" to "apercu", "vq_tailles" to "1280x720",
                "vq_empreinte_attendue" to "F6B642DEE9EACEE28887C0101C275A5F9792C7EAE3C487F557559742B6A2DDD0",
                "vq_fils" to "3,2", "vq_budget_fils" to 24, "vq_egaliseur" to true, "vq_config" to "{\"degrade\":false}",
                "vq_arret_fichier" to false, "vq_trace_native" to false,
            ),
        )
        assertNull(b.spec.manual)
        assertEquals(RequestTemplate.PREVIEW, b.spec.template)
        assertEquals(listOf(Size2(1280, 720)), b.spec.sizes)
        val e = b.decode!!
        assertEquals("f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0", e.expectedSha256)
        assertEquals(6, e.shape.threads)
        assertEquals(24, e.threadBudget)
        assertTrue(e.equalizer)
        assertFalse(e.stopOnFile)
        assertEquals("true", b.toJson()["vq_decodage"].toString())
        // Sans décodage, rien ne change (statistiques seules).
        val c = MultiCamArgsParser.parse(emptyMap())
        assertNull(c.decode)
        assertEquals(RequestTemplate.PREVIEW, c.spec.template)
        assertNull(c.spec.manual)
    }

    @Test
    fun decodingExtrasAreCheckedAndRefusedWithoutDecoding() {
        fun bad(vararg kv: Pair<String, Any?>) = assertThrows(IllegalArgumentException::class.java) { MultiCamArgsParser.parse(mapOf(*kv)) }
        bad("vq_empreinte_attendue" to "f".repeat(64))
        bad("vq_egaliseur" to true)
        bad("vq_decodage" to true, "vq_empreinte_attendue" to "abc")
        bad("vq_decodage" to true, "vq_fils" to "9,2")
        bad("vq_decodage" to true, "vq_fils" to "2")
        bad("vq_decodage" to true, "vq_budget_fils" to 2)
        bad("vq_decodage" to true, "vq_config" to "[1]")
        bad("vq_decodage" to true, "vq_config" to "{")
        // vq_config ne peut pas écraser en silence fils, budget, consentement, empreinte, égaliseur.
        for (k in MultiCamArgsParser.RESERVED_CONFIG_KEYS) bad("vq_decodage" to true, "vq_config" to "{\"$k\":1}")
    }

    @Test
    fun captureDurationStartsAtTheFirstImageOfAllSources() {
        // Première image de toutes les sources à 4,2 s : 120 s de capture jusqu'à 124,2 s.
        assertEquals(124_200L, captureDeadline(4_200, 1_000, 120))
        // Pas encore d'image : démarrage de la caméra + durée + marge de mise en route.
        assertEquals(151_000L, captureDeadline(null, 1_000, 120))
    }

    @Test
    fun aimProtocolRecordingAndTimestampExtras() {
        val d = MultiCamArgsParser.parse(mapOf("vq_decodage" to true))
        val dd = d.decode!!
        // Défauts : 2 s de bandeau, principal, 60 s au plus, bip, horodatage physique, aucun enregistrement.
        assertEquals(2, dd.aimSeconds)
        assertNull(dd.aimSource)
        assertEquals(60, dd.aimMaxSeconds)
        assertTrue(dd.beep)
        assertFalse(dd.sensorTimestamps) // horodatage de l'image par défaut (relecture I4)
        assertFalse(dd.comparison)
        assertNull(d.raw)
        assertTrue(d.preview)
        assertFalse(d.previewAimOnly)
        val a = MultiCamArgsParser.parse(
            mapOf(
                "vq_decodage" to true, "vq_visee_s" to 3, "vq_visee_source" to 2, "vq_visee_max_s" to "90", "vq_bip" to false,
                "vq_horodatage" to "image", "vq_libelle" to "trio-r2", "vq_brut" to true, "vq_brut_s" to 15, "vq_brut_source" to 1,
                "vq_apercu" to "visee",
            ),
        )
        val ad = a.decode!!
        assertEquals(3, ad.aimSeconds)
        assertEquals(2, ad.aimSource)
        assertEquals(90, ad.aimMaxSeconds)
        assertFalse(ad.beep)
        assertFalse(ad.sensorTimestamps)
        assertEquals("trio-r2", a.label)
        assertEquals(RawArgs(seconds = 15, source = 1), a.raw)
        assertTrue(a.preview)
        assertTrue(a.previewAimOnly)
        val j = a.toJson()
        assertEquals("visee", j["vq_apercu"]!!.jsonPrimitive.content)
        assertEquals("image", j["vq_horodatage"]!!.jsonPrimitive.content)
        assertEquals("15", j["vq_brut_s"]!!.jsonPrimitive.content)
        // vq_apercu booléen (--ez) toujours accepté.
        assertFalse(MultiCamArgsParser.parse(mapOf("vq_apercu" to false)).preview)
        // Enregistrement brut sans décodage : permis (départ avec la caméra), 20 s par défaut.
        assertEquals(RawArgs(seconds = 20, source = null), MultiCamArgsParser.parse(mapOf("vq_brut" to true)).raw)
        fun bad(vararg kv: Pair<String, Any?>) = assertThrows(IllegalArgumentException::class.java) { MultiCamArgsParser.parse(mapOf(*kv)) }
        bad("vq_visee_s" to 2) // protocole sans décodage
        bad("vq_horodatage" to "image")
        bad("vq_decodage" to true, "vq_visee_s" to 31)
        bad("vq_decodage" to true, "vq_visee_max_s" to 2)
        bad("vq_decodage" to true, "vq_horodatage" to "autre")
        bad("vq_brut_s" to 10) // sans vq_brut
        bad("vq_brut" to true, "vq_brut_s" to 121)
        bad("vq_apercu" to "parfois")
        assertTrue(MultiCamArgsParser.parse(mapOf("vq_decodage" to true, "vq_horodatage" to "physique")).decode!!.sensorTimestamps)
        assertTrue(MultiCamArgsParser.parse(mapOf("vq_decodage" to true, "vq_comparaison" to true)).decode!!.comparison)
        bad("vq_comparaison" to true) // sans décodage
        bad("vq_decodage" to true, "vq_comparaison" to true, "vq_visee_s" to 0) // protocole obligatoire
        bad("vq_decodage" to true, "vq_comparaison" to true, "vq_brut" to true) // aucune charge d'écriture propre à un essai
        bad("vq_libelle" to "deux mots")
        bad("vq_libelle" to "x".repeat(49))
    }

    @Test
    fun departureNeedsConsecutiveBannerThenTheClockStartsAtTheMeasurementSession() {
        val g = AimGate(needMs = 2_000, maxWaitMs = 60_000)
        assertEquals(AimGate.Phase.WAITING, g.phase)
        g.start(1_000)
        // Bandeau vu par moments : la stabilité repart de zéro à chaque vérification MAUVAISE.
        var t = 1_000L
        fun step(banner: Long, processed: Long): AimGate.Phase {
            t += 250
            return g.observe(t, banner, processed)
        }
        repeat(4) { step(8, 8) } // 1 s stable
        assertEquals(1_000L, g.stableMs(t))
        step(2, 8) // 25 % : pas assez
        assertEquals(0L, g.stableMs(t))
        val runStart = t
        repeat(3) { assertEquals(AimGate.Phase.WAITING, step(5, 8)) } // ≥ 50 %
        // Aucune image traitée (gel) : ni bonne ni mauvaise, la stabilité continue, pas de départ sur elle.
        assertEquals(AimGate.Phase.WAITING, step(0, 0))
        assertEquals(1_000L, g.stableMs(t))
        repeat(3) { assertEquals(AimGate.Phase.WAITING, step(5, 8)) }
        assertEquals(AimGate.Phase.RUNNING, step(5, 8)) // 2 s : départ
        assertEquals(runStart, g.stableStartMs)
        assertEquals(t, g.departMs)
        assertNull(g.originMs) // origine : création de la session de mesure, fixée par l'appelant
        assertEquals(t - 1_000, g.waitedMs(t + 5_000)) // attente figée au départ
        // Bascule en cours : aucune vérification comptée.
        g.observe(t + 100, 0, 8)
        assertEquals(0, g.checksAfter)
        val origin = t + 300
        g.startClock(origin)
        // Après l'origine : pertes de visée (images traitées sans bandeau) et gels (aucune image) séparés.
        var u = origin
        u += 1_000; g.observe(u, 30, 30)
        u += 1_000; g.observe(u, 0, 30)
        u += 1_000; g.observe(u, 3, 30)
        u += 1_000; g.observe(u, 0, 0)
        u += 1_000; g.observe(u, 28, 30)
        assertEquals(2_000L, g.lostMs)
        assertEquals(1_000L, g.frozenMs)
        assertEquals(5, g.checksAfter)
        assertEquals(2, g.badChecksAfter)
        assertEquals(1, g.noDataChecksAfter)
        val l = g.lossIntervals(u)
        assertEquals(1, l.size)
        assertEquals(1_000L, l[0][0])
        assertEquals(3_000L, l[0][1])
        val f = g.freezeIntervals(u)
        assertEquals(1, f.size)
        assertEquals(3_000L, f[0][0])
        assertEquals(4_000L, f[0][1])
        assertEquals(u - origin, g.aimedMs(u))
        // Perte en cours à l'arrêt : fermée à l'instant demandé.
        u += 1_000; g.observe(u, 0, 30)
        assertEquals(u - origin, g.lossIntervals(u).last()[1])
    }

    @Test
    fun neverAimedAfterTheMaximumWaitAndNoProtocolStartsAtOnce() {
        val g = AimGate(needMs = 2_000, maxWaitMs = 5_000)
        g.start(0)
        var t = 0L
        var ph = g.phase
        while (ph == AimGate.Phase.WAITING) {
            t += 250
            ph = g.observe(t, 0, 8)
        }
        assertEquals(AimGate.Phase.NEVER_AIMED, ph)
        assertEquals(5_000L, t)
        assertNull(g.originMs)
        assertNull(g.aimedMs(t))
        // Une visée stable qui se termine au-delà du maximum ne sauve pas l'essai.
        val h = AimGate(needMs = 2_000, maxWaitMs = 3_000)
        h.start(0)
        t = 0
        ph = h.phase
        while (ph == AimGate.Phase.WAITING) {
            t += 250
            ph = h.observe(t, if (t > 1_500) 8 else 0, 8)
        }
        assertEquals(AimGate.Phase.NEVER_AIMED, ph)
        // Gel permanent : jamais de départ, jamais visé au maximum.
        val k = AimGate(needMs = 2_000, maxWaitMs = 3_000)
        k.start(0)
        t = 0
        ph = k.phase
        while (ph == AimGate.Phase.WAITING) {
            t += 250
            ph = k.observe(t, 0, 0)
        }
        assertEquals(AimGate.Phase.NEVER_AIMED, ph)
        // vq_visee_s 0 : pas de protocole, départ et origine au début de la capture.
        val z = AimGate(needMs = 0, maxWaitMs = 60_000)
        z.start(4_200)
        assertEquals(AimGate.Phase.RUNNING, z.phase)
        assertEquals(4_200L, z.originMs)
        assertEquals(0L, z.waitedMs(10_000))
        assertThrows(IllegalStateException::class.java) { AimGate(2_000, 60_000).startClock(0) }
    }

    @Test
    fun standbyIsShownOnTheThumbnailLabel() {
        val f = Framing(0, 0, 3, 3, decoding = true, standby = true, standbySkippedPerS = 27)
        assertTrue(f.label.endsWith("VEILLE (27 ignorées/s)"))
        assertFalse(f.good)
        assertFalse(Framing(18, 300, 30, 30, decoding = true, standby = false).label.contains("VEILLE"))
        assertFalse(Framing(18, 300, 30, 30, decoding = true).label.contains("VEILLE"))
    }
}
