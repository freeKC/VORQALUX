package com.vorqalux.receiver

import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.core.FunnelTable
import com.vorqalux.receiver.core.Snapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import org.junit.Test

/**
 * Tableau « Entonnoir » de l'écran Diagnostics sur un VRAI instantané du cœur natif :
 * native-fixtures/snapshot_funnel.json, écrit par le test Rust
 * `crates/ffi/tests/funnel_e2e.rs::trace_funnel_holds_invariants_line_by_line_on_a_real_reception`
 * (variable VQ_WRITE_FUNNEL_FIXTURE ; simulation optique vq-sim « téléphone typique », fichier
 * de 48 Kio reçu en entier, état COMPLETE).
 */
class FunnelTableTest {
    private fun fixture(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource("native-fixtures/$name")) { name }.readText(Charsets.UTF_8)

    private val s = Snapshot.parse(fixture("snapshot_funnel.json"))

    @Test
    fun nativeFunnelParsesAndMatchesTheRestOfTheSnapshot() {
        val f = assertNotNullOf(s.funnel)
        assertEquals(1L, f.funnelVersion)
        assertEquals("COMPLETE", s.state)
        // Même compteurs que les autres vues de l'instantané.
        assertEquals(s.lanes.sumOf { it.packetsValid }, f.phyPacketsValid)
        assertEquals(s.frames.processed, f.phyFramesDemodulated)
        assertEquals(s.frames.locked, f.phyFramesLocked)
        assertEquals(s.progress!!.fileSize, f.bytesVerified)
        assertEquals(f.bytesVerified, f.bytesVerifiedOptical)
        assertEquals(0L, f.bytesVerifiedResumed)
        // Invariant I7 du contrat : valides = tentatives − échecs.
        assertEquals(f.phyPacketsValid, f.phyRsAttempts!! - f.phyRsFailures!!)
        val r = assertNotNullOf(s.funnelRates)
        assertEquals(5_000L, r.windowMs)
        val g = assertNotNullOf(r.geometry)
        assertEquals(listOf(96L, 60L, 32L, 8L, 256L), listOf(g.codewordBytes, g.packetBytes, g.fragmentPayloadBytes, g.fragmentsPerSymbol, g.symbolBytes))
        // Session confirmée après le premier accrochage : base au rattachement, fin figée à la complétion.
        assertEquals("temps_actif_depuis_rattachement_session", r.averageBasis)
        val until = assertNotNullOf(r.averageUntilMs)
        assertTrue(until > assertNotNullOf(r.averageSinceMs))
        assertTrue(until <= s.time.sinceCreateMs)
        val inst = assertNotNullOf(r.instant)
        val avg = assertNotNullOf(r.average)
        assertTrue(inst.seconds!! in 0.5..5.0)
        assertTrue(avg.seconds!! > 0.0)
        // Corrigé / brut = 60 / 96 (même compteur, deux tailles).
        assertEquals(60.0 / 96.0, avg.corrige!! / avg.brutRecuCorrect!!, 1e-9)
        assertEquals(60.0 / 96.0, inst.corrige!! / inst.brutRecuCorrect!!, 1e-9)
        // Session créée après le premier accrochage : utile moyen × durée = octets prouvés.
        val verified = f.bytesVerified!!
        assertEquals(verified.toDouble(), avg.utileFinal!! * avg.seconds, 1e-6 * verified)
        assertTrue("canal typique : échecs RS", avg.rendementRs!! < 1.0)
    }

    @Test
    fun tableShowsNativeCountersAndRatesWithoutRecomputing() {
        val f = s.funnel!!
        val i = s.funnelRates!!.instant!!
        val a = s.funnelRates.average!!
        val rows = FunnelTable.rates(s)
        assertEquals(
            listOf(
                "Brut reçu correct", "Corrigé (RS + CRC)", "Nouveaux (fragments)", "Doublons (fragments)",
                "Inutiles (chunk déjà vérifié)", "Symboles nouveaux", "Symboles doublons", "Symboles inutiles",
                "Utile final (prouvé Merkle)",
            ),
            rows.map { it.label },
        )
        val brut = rows[0]
        assertEquals(Format.count(f.phyPacketsValid, "paquets"), brut.cumul)
        assertEquals(Format.rate(i.brutRecuCorrect), brut.instant)
        assertEquals(Format.rate(a.brutRecuCorrect), brut.average)
        assertEquals(Format.rate(a.nouveaux), rows[2].average)
        assertEquals(Format.count(f.fragmentsDuplicate, "fragments"), rows[3].cumul)
        assertEquals("${Format.number(a.symbolesNouveaux, 1)} /s", rows[5].average)
        assertEquals(Format.count(f.symbolsDuplicate!! + f.prebufferDuplicates!!, "symboles"), rows[6].cumul)
        assertEquals(Format.bytes(f.bytesVerifiedOptical), rows[8].cumul)
        assertEquals(Format.rate(a.utileFinal), rows[8].average)
        for (row in rows) assertTrue(row.toString(), row.instant != Format.UNKNOWN && row.average != Format.UNKNOWN)
        val y = FunnelTable.yields(s)
        assertEquals(8, y.size)
        assertEquals(Format.percent(a.rendementRs), y[1].average)
        assertEquals("${Format.count(f.phyPacketsValid)} / ${Format.count(f.phyRsAttempts)}", y[1].cumul)
        assertTrue(FunnelTable.spans(s).startsWith("instantané sur "))
        assertTrue(FunnelTable.spans(s), FunnelTable.spans(s).endsWith("depuis le rattachement de la session, arrêté à la complétion"))
        // P0 : géométrie et fenêtre lues de l'instantané.
        assertEquals("Inst. 5 s", FunnelTable.instantHeader(s))
        val legend = FunnelTable.legend(s)
        assertTrue(legend, legend.startsWith("Brut = mots de code de 96 octets"))
        assertTrue(legend, "messages de 60 octets" in legend && "charges de 32 octets" in legend)
    }

    /**
     * Session reprise (fixture réelle native-fixtures/snapshot_funnel_resumed.json, écrite par
     * `resumed_session_splits_optical_and_resumed_bytes`, simulation idéale) : la colonne Cumul de
     * « Global » affiche les octets optiques, comme son rendement, pas les octets repris du disque.
     */
    @Test
    fun globalYieldCumulIsOpticalBytesAfterAResume() {
        val r = Snapshot.parse(fixture("snapshot_funnel_resumed.json"))
        val f = assertNotNullOf(r.funnel)
        val verified = f.bytesVerified!!
        val optical = f.bytesVerifiedOptical!!
        val resumed = f.bytesVerifiedResumed!!
        assertTrue(resumed > 0)
        assertEquals(verified, optical + resumed)
        val y = FunnelTable.yields(r)
        assertEquals("Global (utile / brut reçu)", y[7].label)
        assertEquals(Format.bytes(f.bytesVerifiedOptical), y[7].cumul)
        assertTrue(y[7].cumul != Format.bytes(f.bytesVerified))
        assertEquals(y[6].cumul, y[7].cumul)
        // Utile moyen × durée = octets optiques de la session reprise.
        val a = assertNotNullOf(r.funnelRates?.average)
        assertEquals(optical.toDouble(), a.utileFinal!! * a.seconds!!, 1e-6 * verified)
    }

    /**
     * Autre géométrie (profil dense hypothétique) et autre fenêtre : l'instantané réel P0 dont on
     * remplace `funnel_rates.geometry` et `window_ms` (transformation du test, pas une fixture). Le
     * texte et l'en-tête suivent l'instantané, rien n'est codé en dur.
     */
    @Test
    fun legendAndHeaderFollowTheSnapshotGeometry() {
        val root = Json.parseToJsonElement(fixture("snapshot_funnel.json")).jsonObject
        val rates = root.getValue("funnel_rates").jsonObject
        val geometry = buildJsonObject {
            put("codeword_bytes", 255)
            put("packet_bytes", 223)
            put("fragment_payload_bytes", 200)
            put("fragments_per_symbol", 1)
            put("symbol_bytes", 200)
        }
        val patched = JsonObject(root + ("funnel_rates" to JsonObject(rates + mapOf("geometry" to geometry, "window_ms" to JsonPrimitive(2_500)))))
        val d = Snapshot.parse(patched.toString())
        assertEquals("Inst. 2,5 s", FunnelTable.instantHeader(d))
        val legend = FunnelTable.legend(d)
        assertTrue(legend, legend.startsWith("Brut = mots de code de 255 octets"))
        assertTrue(legend, "messages de 223 octets" in legend && "charges de 200 octets" in legend)
        assertTrue(legend, "96" !in legend && "60 octets" !in legend && "32 octets" !in legend)
        assertTrue(FunnelTable.spans(d), "(fenêtre 2,5 s)" in FunnelTable.spans(d))
        // Instantané sans débits : tailles inconnues, jamais inventées.
        val old = Snapshot.parse(fixture("snapshot_searching.json"))
        assertEquals("Inst. - s", FunnelTable.instantHeader(old))
        assertTrue(FunnelTable.legend(old).startsWith("Brut = mots de code de - octets"))
    }

    /** Instantané sans entonnoir (cœur plus ancien) : tout s'affiche `Format.UNKNOWN`, rien d'inventé. */
    @Test
    fun missingFunnelShowsDashes() {
        val old = Snapshot.parse(fixture("snapshot_searching.json"))
        assertNull(old.funnel)
        assertNull(old.funnelRates)
        for (row in FunnelTable.rates(old) + FunnelTable.yields(old)) {
            assertEquals(row.label, Format.UNKNOWN, row.instant)
            assertEquals(row.label, Format.UNKNOWN, row.average)
        }
        assertEquals(Format.UNKNOWN, FunnelTable.rates(old)[0].cumul)
        assertEquals("24 520 paquets", Format.count(24_520, "paquets"))
        assertEquals("-1 000", Format.count(-1_000))
    }

    private fun <T> assertNotNullOf(v: T?): T {
        assertNotNull(v)
        return v!!
    }
}
