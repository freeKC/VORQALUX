package com.vorqalux.receiver

import com.vorqalux.receiver.camera.Size2
import com.vorqalux.receiver.camera.multi.Cam2
import com.vorqalux.receiver.camera.multi.SensorFrameSink
import com.vorqalux.receiver.camera.multi.StreamFormat
import com.vorqalux.receiver.camera.multi.StreamPlan
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.core.Snapshot
import com.vorqalux.receiver.engine.CaptureNumbering
import com.vorqalux.receiver.engine.DecodeVerdict
import com.vorqalux.receiver.engine.MultiSnapshotView
import com.vorqalux.receiver.engine.PipelineShape
import com.vorqalux.receiver.engine.SourceMapping
import com.vorqalux.receiver.engine.SourceSubmitCodes
import com.vorqalux.receiver.engine.sourceDeclareJson
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Réception multi-sources côté application (MS3), logique pure : correspondance des indices de
 * source, budget de fils, traduction des codes de soumission, JSON de déclaration, lecture des
 * sections `sources` et `fusion` d'un VRAI bilan natif à deux sources (nativeFastFinalize de
 * vq_ffi_multi_replay, rejeu R4 du lot natif : deux prises successives GC-E5p puis GC-E5, PASS ;
 * chemin du fichier final remplacé), bilan de décodage.
 */
class MultiSourceLogicTest {
    private fun res(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource("native-fixtures/$name")) { name }.readText(Charsets.UTF_8)

    private val sp1 = StreamPlan(1, "x-w", Size2(1920, 1080), StreamFormat.YUV, null, 33_333_333L, 5.4f, 90, Cam2.TS_SOURCE_REALTIME)
    private val native0 = StreamPlan(0, null, Size2(1920, 1080), StreamFormat.YUV, null, null, 5.4f, 90, Cam2.TS_SOURCE_UNKNOWN)

    @Test
    fun indicesAreTheIdentityAndNativeZeroIsStoppedOnlyWhenS0IsNotChosen() {
        for (s in 0..7) assertEquals(s, SourceMapping.nativeIndex(s))
        assertThrows(IllegalArgumentException::class.java) { SourceMapping.nativeIndex(8) }
        assertFalse(SourceMapping.nativeZeroUnused(listOf(0)))
        assertFalse(SourceMapping.nativeZeroUnused(listOf(0, 1, 2)))
        assertTrue(SourceMapping.nativeZeroUnused(listOf(1, 2)))
        assertTrue(SourceMapping.nativeZeroUnused(listOf(2)))
        val shape = PipelineShape(2, 2)
        assertEquals(5, shape.threads)
        // Paire s1+s2 : la source native 0 tourne pendant la mise en place.
        assertEquals(15, SourceMapping.peakThreads(listOf(1, 2), shape))
        assertEquals(10, SourceMapping.steadyThreads(listOf(1, 2), shape))
        assertEquals(15, SourceMapping.peakThreads(listOf(0, 1, 2), shape))
        assertEquals(5, SourceMapping.peakThreads(listOf(0), shape))
        assertEquals(15, SourceMapping.maxPipelineThreads(listOf(0, 1, 2), shape))
        assertEquals(64, SourceMapping.maxPipelineThreads((0..7).toList(), PipelineShape(8, 8)))
        assertThrows(IllegalArgumentException::class.java) { PipelineShape(0, 2) }
    }

    @Test
    fun submitCodesAreCountedByCauseAndOnlyAcceptedIsAccepted() {
        assertEquals(0, SourceSubmitCodes.index(NativeCore.FAST_ACCEPTED))
        assertEquals("E_UNKNOWN_SOURCE", SourceSubmitCodes.NAMES[SourceSubmitCodes.index(NativeCore.E_UNKNOWN_SOURCE)])
        assertEquals("E_QUEUE_FULL", SourceSubmitCodes.NAMES[SourceSubmitCodes.index(NativeCore.E_QUEUE_FULL)])
        assertEquals("AUTRE", SourceSubmitCodes.NAMES[SourceSubmitCodes.index(-99)])
        assertEquals(SensorFrameSink.ACCEPTED, SourceSubmitCodes.toSink(NativeCore.FAST_ACCEPTED))
        // ABI 2.2 : image ignorée par la veille d'une source sans bandeau = prise, comptée à part.
        assertEquals("VEILLE", SourceSubmitCodes.NAMES[SourceSubmitCodes.index(NativeCore.FAST_SKIPPED_STANDBY)])
        assertEquals(SensorFrameSink.ACCEPTED, SourceSubmitCodes.toSink(NativeCore.FAST_SKIPPED_STANDBY))
        for (c in listOf(NativeCore.E_QUEUE_FULL, NativeCore.E_UNKNOWN_SOURCE, NativeCore.E_PAUSED, NativeCore.E_CLOSED)) {
            assertEquals(SensorFrameSink.REFUSED_BUSY, SourceSubmitCodes.toSink(c))
        }
    }

    @Test
    fun declareJsonCarriesTheDescriptionWithoutHardwareIdentifiers() {
        val j = Snapshot.json.parseToJsonElement(sourceDeclareJson(sp1, 3, Cam2.SYNC_APPROXIMATE, PipelineShape(3, 2))).jsonObject
        assertEquals(3, j["front_threads"]!!.jsonPrimitive.int)
        assertEquals(2, j["ldpc_threads"]!!.jsonPrimitive.int)
        val info = j["info"]!!.jsonObject
        assertEquals("s1 f=5.4 mm", info["label"]!!.jsonPrimitive.content)
        assertFalse(info["label"]!!.jsonPrimitive.content.contains("x-w"))
        assertEquals(3, info["generation"]!!.jsonPrimitive.int)
        assertEquals(1920, info["width"]!!.jsonPrimitive.int)
        assertEquals(90, info["orientation_deg"]!!.jsonPrimitive.int)
        assertEquals("REALTIME", info["timestamp_base"]!!.jsonPrimitive.content)
        assertEquals("APPROXIMATE", info["sync"]!!.jsonPrimitive.content)
        // Source native 0 déjà en marche : description seule, aucun réglage de pipeline.
        val k = Snapshot.json.parseToJsonElement(sourceDeclareJson(native0, null, null, null)).jsonObject
        assertNull(k["front_threads"])
        assertEquals("s0 f=5.4 mm natif", k["info"]!!.jsonObject["label"]!!.jsonPrimitive.content)
        assertEquals("monocaméra", k["info"]!!.jsonObject["sync"]!!.jsonPrimitive.content)
        assertNull(k["info"]!!.jsonObject["generation"])
    }

    @Test
    fun realTwoSourceSnapshotIsReadWithoutRecomputation() {
        val fin = Snapshot.json.parseToJsonElement(res("fast_final_multi_two_sources.json")).jsonObject
        val v = MultiSnapshotView(fin["snapshot"] as JsonObject)
        assertEquals("COMPLETE", v.state)
        assertTrue(v.complete)
        assertEquals(1.0, v.fraction!!, 0.0)
        assertEquals(524_288L, v.verifiedBytes)
        assertEquals(152_223L, v.completeMs)
        // Ordre d'arrivée dans fusion.sources : la source 1 d'abord ; les matrices suivent cet ordre.
        assertEquals(listOf(1, 0), v.fusionOrder)
        assertEquals(610L, v.symbolsNew(1))
        assertEquals(1_462L, v.symbolsNew(0))
        val s1 = v.sourceJson(1)
        assertEquals(1, s1["source"]!!.jsonPrimitive.int)
        assertEquals(1_742L, s1["images_soumises"]!!.jsonPrimitive.long)
        assertEquals(599L, s1["etats_vus"]!!.jsonPrimitive.long)
        assertEquals(599L, s1["etats_exclusifs"]!!.jsonPrimitive.long)
        assertEquals(0L, s1["etats_partages"]!!.jsonPrimitive.long)
        assertEquals(462L, s1["blocs_valides"]!!.jsonPrimitive.long)
        assertEquals(0L, s1["doublons_autrui"]!!.jsonPrimitive.long)
        assertEquals(119L, s1["symboles_pour_prouve"]!!.jsonPrimitive.long)
        assertEquals(29.9997, s1["fps_images_acceptees"]!!.jsonPrimitive.double, 1e-3)
        assertEquals(610L, s1["symboles_premiers_arrives"]!!.jsonPrimitive.long)
        val g = v.globalJson()
        assertEquals(933L, g["etats_distincts"]!!.jsonPrimitive.long)
        assertEquals(0L, g["etats_communs"]!!.jsonPrimitive.long)
        assertEquals(listOf(599L, 0L), g["recouvrement_etats"]!!.jsonArray[0].jsonArray.map { it.jsonPrimitive.long })
        assertEquals(listOf(1, 0), g["ordre_matrices"]!!.jsonArray.map { it.jsonPrimitive.int })
        assertEquals(0L, g["contradictions"]!!.jsonPrimitive.long)
        assertEquals("f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0", g["sha256_relu"]!!.jsonPrimitive.content)
        assertEquals(152_223L, g["reconstruction_depuis_creation_ms"]!!.jsonPrimitive.long)
        assertEquals(1L, g["ouverture_premiere_image_ms"]!!.jsonPrimitive.long)
        assertEquals(1_952L, g["attache_ms"]!!.jsonPrimitive.long)
        assertEquals(250.035, g["temps_utile_reconstruction_s"]!!.jsonPrimitive.double, 1e-3)
        // Source absente : champs nuls, jamais 0.
        assertEquals("null", v.sourceJson(5)["symboles_premiers_arrives"].toString())
    }

    @Test
    fun decodeVerdictSeparatesMeasurementsFromErrors() {
        val sha = "f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0"
        val pass = DecodeVerdict.of("PASS", "ok", sha, sha)
        assertEquals(true, pass.matchesExpected)
        assertFalse(pass.isError)
        assertTrue(DecodeVerdict.of("PASS", "ok", sha, "0".repeat(64)).isError)
        // Fichier incomplet : une mesure, pas une erreur.
        val inc = DecodeVerdict.of("INCOMPLETE", "temps réel tenu", null, sha)
        assertNull(inc.matchesExpected)
        assertFalse(inc.isError)
        assertFalse(DecodeVerdict.of("NOTHING_RECEIVED", "", null, null).isError)
        assertTrue(DecodeVerdict.of("FAIL", "relecture", null, null).isError)
        // Liste blanche : SUSPENDED, REFUSED, statut absent ou inconnu = échec motivé.
        for (st in listOf("SUSPENDED", "REFUSED", "?", "", "pass")) assertTrue(st, DecodeVerdict.of(st, "", null, null).isError)
        assertNull(DecodeVerdict.of("PASS", "ok", sha, null).matchesExpected)
    }

    @Test
    fun captureNumbersAreAlwaysKnownAndInventNoLoss() {
        val period = 33_333_333L
        val c = CaptureNumbering(period)
        val t0 = 5_000_000_000L
        // Exemple de la relecture : images 100 (méta à l'heure), 101 et 102 (méta tardive), 103 :
        // horodatages réguliers, AUCUNE perte inventée, aucun numéro inconnu.
        val n = (0..3).map { k -> c.next(1, 4, t0 + k * period) }
        assertEquals(listOf(0L, 1L, 2L, 3L), n)
        // Une vraie perte (deux périodes) : le numéro saute de 2.
        assertEquals(5L, c.next(1, 4, t0 + 5 * period))
        // Gigue de quelques ms : aucune perte.
        assertEquals(6L, c.next(1, 4, t0 + 6 * period + 3_000_000))
        // Horodatage inconnu ou non croissant : + 1 seulement.
        assertEquals(7L, c.next(1, 4, -1))
        assertEquals(8L, c.next(1, 4, t0))
        // Nouvelle génération : la numérotation repart de 0 ; une autre source a la sienne.
        assertEquals(0L, c.next(1, 5, t0 + 100 * period))
        assertEquals(1L, c.next(1, 5, t0 + 101 * period))
        assertEquals(0L, c.next(2, 5, t0))
    }

    @Test
    fun captureNumbersStayRightWithTheMeasuredImageTimestamps() {
        // Horodatages d'images du S24+ : communs aux trois capteurs (résultat logique), cadences
        // mesurées 29,1 à 29,97 i/s (automatique) et 27,55 i/s (manuel 1080p), plan à 30 i/s.
        val c = CaptureNumbering(1_000_000_000L / 30)
        val t0 = 831_148_647_261_351L
        for (fps in listOf(29.1, 29.97, 27.55)) {
            val gen = (fps * 100).toInt()
            val p = (1e9 / fps).toLong()
            for (s in 0..2) {
                val n = (0 until 60).map { k -> c.next(s, gen, t0 + k * p) }
                assertEquals("aucune perte inventée à $fps i/s (source $s)", (0L until 60L).toList(), n)
            }
            // Une image réellement perdue par le capteur s2 : +2, pour lui seul.
            assertEquals(61L, c.next(2, gen, t0 + 61 * p))
            assertEquals(60L, c.next(0, gen, t0 + 60 * p))
        }
    }
    @Test
    fun abi22FieldsAreReadWhenPresentAndNullOtherwise() {
        val v = MultiSnapshotView.parse(
            """{"sources":[{"index":1,"frames":{"processed":30,"with_banner":29,"skipped_standby":0},"standby":{"enabled":true,"active":false},"aimed_s":12,
            "pipeline":{"counters":{"states_never_seen":7,"states_never_seen_no_banner":5,"states_never_seen_between":2}}},
            {"index":2,"frames":{"skipped_standby":270},"standby":{"enabled":true,"active":true}}],
            "fusion":{"symbols_distinct":900,"symbols_common":40,"sources":[{"source":1,"symbols_exclusive":800,"symbols_shared":40}]},
            "throughput":{"aimed_s_union":12}}""",
        )
        assertEquals(false, v.standbyActive(1))
        assertEquals(true, v.standbyActive(2))
        assertNull(v.standbyActive(0))
        val s1 = v.sourceJson(1)
        assertEquals(800L, s1["symboles_exclusifs"]!!.jsonPrimitive.long)
        assertEquals(5L, s1["jamais_vus_sans_bandeau"]!!.jsonPrimitive.long)
        assertEquals(2L, s1["jamais_vus_entre_etats_vus"]!!.jsonPrimitive.long)
        assertEquals(12L, s1["secondes_visees_natif"]!!.jsonPrimitive.long)
        val g = v.globalJson()
        assertEquals(900L, g["symboles_distincts"]!!.jsonPrimitive.long)
        assertNull(g["debit_utile_vise_natif_o_s"]) // temps visé global natif non employé
        assertTrue(MultiSnapshotView.parse("""{"config":{"standby_after_frames":60,"standby_exempt":[1]}}""").configHas("standby_after_frames"))
        assertFalse(v.configHas("standby_after_frames"))
        val w = MultiSnapshotView.parse(
            """{"sources":[{"index":1,"standby":{"exempt":true,"wakeups":3,"wake_frames_skipped":7,"wake_frames_skipped_max":4},
            "pipeline":{"counters":{"states_never_seen":9,"states_never_seen_no_banner":5,"states_never_seen_between":2,"states_never_seen_standby":2}}}]}""",
        )
        assertEquals(true, w.standbyExempt(1))
        assertNull(v.standbyExempt(1))
        val ws = w.sourceJson(1)
        assertEquals(2L, ws["jamais_vus_pendant_veille"]!!.jsonPrimitive.long)
        assertEquals(3L, ws["reveils"]!!.jsonPrimitive.long)
        assertEquals(7L, ws["images_ignorees_au_reveil"]!!.jsonPrimitive.long)
        // Déclaration : exemption explicite pour la source de visée, absente sinon.
        assertTrue(Snapshot.json.parseToJsonElement(sourceDeclareJson(sp1, null, null, null, true)).jsonObject["standby_exempt"]!!.jsonPrimitive.boolean)
        assertNull(Snapshot.json.parseToJsonElement(sourceDeclareJson(sp1, null, null, null)).jsonObject["standby_exempt"])
        // Bibliothèque plus ancienne : champs nuls, rien d'inventé.
        assertEquals("null", MultiSnapshotView.parse("{}").sourceJson(1)["symboles_exclusifs"].toString())
    }
}
