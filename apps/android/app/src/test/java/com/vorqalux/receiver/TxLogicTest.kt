package com.vorqalux.receiver

import com.vorqalux.receiver.tx.SendPhase
import com.vorqalux.receiver.tx.StopAction
import com.vorqalux.receiver.tx.StopCause
import com.vorqalux.receiver.tx.TxCadence
import com.vorqalux.receiver.tx.TxFlow
import com.vorqalux.receiver.tx.TxFrame
import com.vorqalux.receiver.tx.TxOrientation
import com.vorqalux.receiver.tx.TxReport
import com.vorqalux.receiver.tx.TxSettings
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Logique de l'émission sans appareil : cadence, durées, trame, états de l'écran, arrêt, JSON natifs. */
class TxLogicTest {
    private fun fixture(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource("tx-fixtures/$name")) { name }.readText(Charsets.UTF_8)

    // ------------------------------------------------------------------ cadence et durées

    /** Instants réguliers à [periodNs], avec [missEvery] : un rafraîchissement manqué tous les N. */
    private fun vsyncs(n: Int, periodNs: Long, missEvery: Int = 0): List<Long> {
        val out = ArrayList<Long>()
        var t = 1_000_000_000L
        for (i in 0 until n) {
            out += t
            t += if (missEvery > 0 && i % missEvery == missEvery - 1) 2 * periodNs else periodNs
        }
        return out
    }

    @Test
    fun cadenceIsMeasuredFromVsyncIntervalsIgnoringMissedOnes() {
        val m120 = TxCadence.measure(vsyncs(121, 8_333_333))!!
        assertEquals(120.0, m120.hz, 0.01)
        assertEquals(0, m120.rejected)
        val m60 = TxCadence.measure(vsyncs(121, 16_666_667, missEvery = 10))!!
        assertEquals(60.0, m60.hz, 0.01)
        assertEquals(12, m60.rejected)
        assertTrue(TxCadence.consistent(m60.hz, 60.0))
        assertFalse(TxCadence.consistent(m60.hz, 120.0))
        // Trop peu d'instants : pas de conclusion.
        assertNull(TxCadence.measure(vsyncs(20, 8_333_333)))
        assertNull(TxCadence.measure(emptyList()))
    }

    /** Mêmes cas que le cœur natif (`crates/ffi-tx/src/settings.rs`, `hold_for`). */
    @Test
    fun holdFollowsTheStateDurationInTimeLikeTheNativeCore() {
        assertEquals(6, TxCadence.holdFor(50.0, 120.0))
        assertEquals(3, TxCadence.holdFor(50.0, 60.0))
        assertEquals(6, TxCadence.holdFor(50.0, 119.88))
        assertEquals(3, TxCadence.holdFor(50.0, 60.0000001))
        assertEquals(5, TxCadence.holdFor(50.0, 90.0))
        assertEquals(1, TxCadence.holdFor(1.0, 60.0))
        assertEquals(8, TxCadence.holdFor(66.7, 120.0))
        assertEquals(50.0, TxCadence.effectiveMs(6, 120.0), 1e-9)
        assertEquals("50 ms", TxCadence.formatMs(50.0))
        assertEquals("55,6 ms", TxCadence.formatMs(55.555))
        assertEquals("120,0 Hz", TxCadence.formatHz(120.0))
    }

    @Test
    fun displayModeKeepsTheResolutionAndTakesTheHighestRate() {
        val cur = TxCadence.ModeInfo(1, 1440, 3120, 60f)
        val modes = listOf(
            cur,
            TxCadence.ModeInfo(2, 1440, 3120, 120f),
            TxCadence.ModeInfo(3, 1080, 2340, 120f),
            TxCadence.ModeInfo(4, 1080, 2340, 144f),
        )
        assertEquals(2, TxCadence.pickMode(modes, cur).id)
        assertEquals(cur, TxCadence.pickMode(emptyList(), cur))
        assertEquals(1, TxCadence.pickMode(listOf(cur), cur).id)
    }

    // ------------------------------------------------------------------ trame en pixels exacts

    @Test
    fun frameAvoidsCutoutAndRoundedCorners() {
        assertEquals(0, TxFrame.cornerInset(0))
        assertEquals(30, TxFrame.cornerInset(100)) // ⌈100·(1 − 1/√2)⌉ = ⌈29,3⌉
        // S24+ en paysage (valeurs d'exemple) : poinçon à gauche, coins de 100 px, marge 8 px.
        val r = TxFrame.frameRect(3120, 1440, TxFrame.Insets(left = 110), 100, 8)!!
        assertEquals(TxFrame.Rect(118, 38, 3120 - 118 - 38, 1440 - 76), r)
        // Sans encoche ni coins : seule la marge.
        assertEquals(TxFrame.Rect(8, 8, 1904, 1064), TxFrame.frameRect(1920, 1080, TxFrame.Insets(), 0, 8))
        assertNull(TxFrame.frameRect(40, 40, TxFrame.Insets(), 0, 20))
    }

    @Test
    fun pixelsAreExactOnlyAtTheModeSize() {
        assertTrue(TxFrame.pixelsExact(3120, 1440, 1440, 3120))
        assertTrue(TxFrame.pixelsExact(3120, 1440, 3120, 1440))
        assertFalse(TxFrame.pixelsExact(2340, 1080, 1440, 3120))
        // Résolution réduite par l'utilisateur, exposée comme un mode plus petit.
        val modes = listOf(1080 to 2340, 1440 to 3120, 720 to 1560)
        assertEquals(1440 to 3120, TxFrame.largerMode(1080, 2340, modes))
        assertNull(TxFrame.largerMode(1440, 3120, modes))
        assertNull(TxFrame.largerMode(1440, 3120, emptyList()))
    }

    // ------------------------------------------------------------------ états et arrêt

    @Test
    fun everyStopCauseStopsTheEmissionImmediately() {
        for (c in StopCause.entries) {
            assertEquals("$c", StopAction.STOP_EMISSION, TxFlow.stopAction(SendPhase.EMITTING, c))
            assertEquals(SendPhase.STOPPING, TxFlow.afterStop(SendPhase.EMITTING, c))
        }
        // Mesure et démarrage (écran couvert, aucun scintillement) : tout arrête, sauf une perte de
        // focus passagère (bascule en plein écran), contrôlée au passage en émission.
        for (p in listOf(SendPhase.CALIBRATING, SendPhase.STARTING)) {
            for (c in StopCause.entries) {
                val want = if (c == StopCause.FOCUS_LOST) StopAction.IGNORE else StopAction.STOP_EMISSION
                assertEquals("$p $c", want, TxFlow.stopAction(p, c))
            }
        }
        // Second arrêt sans effet ; hors émission, rien (sauf retour pendant la préparation).
        for (c in StopCause.entries) {
            assertEquals(StopAction.IGNORE, TxFlow.stopAction(SendPhase.STOPPING, c))
            assertEquals(StopAction.IGNORE, TxFlow.stopAction(SendPhase.DONE, c))
            assertEquals(StopAction.IGNORE, TxFlow.stopAction(SendPhase.READY, c))
        }
        assertEquals(StopAction.CANCEL_PREPARATION, TxFlow.stopAction(SendPhase.COPYING, StopCause.BACK))
        assertEquals(StopAction.CANCEL_PREPARATION, TxFlow.stopAction(SendPhase.PREPARING, StopCause.BACK))
        assertEquals(StopAction.IGNORE, TxFlow.stopAction(SendPhase.PREPARING, StopCause.BACKGROUND))
        assertEquals(SendPhase.IDLE, TxFlow.afterStop(SendPhase.PREPARING, StopCause.BACK))
    }

    @Test
    fun windowIsBrightAndLockedOnlyOnTheEmissionScreen() {
        // Plein écran sans habillage (mode avancé) : barres masquées, pas de barre d'application.
        val e = TxFlow.window(SendPhase.EMITTING, dressed = false)
        assertTrue(e.brightnessMax && e.keepScreenOn && e.hideStatusBar && e.hideNavigationBar && e.surface)
        assertEquals(TxOrientation.LANDSCAPE, e.orientation)
        assertFalse(e.cover || e.appBar)
        val c = TxFlow.window(SendPhase.CALIBRATING, dressed = false)
        assertTrue(c.brightnessMax && c.cover && c.surface)
        // Arrêt : image sombre tout de suite, luminosité rendue, écran plus maintenu allumé.
        val s = TxFlow.window(SendPhase.STOPPING, dressed = false)
        assertTrue(s.cover)
        assertFalse(s.brightnessMax || s.keepScreenOn)
        for (p in listOf(SendPhase.IDLE, SendPhase.READY, SendPhase.WARNING, SendPhase.DONE, SendPhase.FAILED)) {
            for (dressed in listOf(true, false)) {
                val w = TxFlow.window(p, dressed)
                assertFalse("$p", w.brightnessMax || w.keepScreenOn || w.hideStatusBar || w.hideNavigationBar || w.cover || w.surface || w.appBar)
                assertNull("$p", w.orientation)
            }
        }
    }

    @Test
    fun copiedFileNamesAreSafe() {
        assertEquals("rapport.pdf", TxFlow.safeName("rapport.pdf"))
        assertEquals("b.bin", TxFlow.safeName("dossier/a/b.bin"))
        assertEquals("a_b_c.txt", TxFlow.safeName("a:b*c.txt"))
        assertEquals("fichier", TxFlow.safeName(null))
        assertEquals("fichier", TxFlow.safeName(" .. "))
        assertEquals(200, TxFlow.safeName("x".repeat(300)).length)
    }

    // ------------------------------------------------------------------ réglages et JSON

    @Test
    fun defaultSettingsAreThePhoneWebcamEmission() {
        val s = TxSettings()
        assertNull(s.problem())
        val j = s.toNativeJson()
        // Décision du 2026-12-13 : type robuste c6:0 à la place du c8:0 de la référence, à parts égales.
        assertEquals("c2:3x4,c2:2x3,c4:3x4,c6:0x5", j["program"]!!.jsonPrimitive.content)
        assertEquals(TxSettings.DEFAULT_PROGRAM, s.program)
        assertEquals("c2:3x4,c2:2x3,c4:3x4,c8:0x5", TxSettings.REFERENCE_PROGRAM)
        assertNull(TxSettings(program = TxSettings.REFERENCE_PROGRAM).problem())
        assertEquals(50.0, j["state_ms"]!!.jsonPrimitive.content.toDouble(), 0.0)
        assertEquals(JsonNull, j["module"])
        assertEquals("true", j["looped"]!!.jsonPrimitive.content)
        assertEquals(JsonNull, j["initial_counter"])
        // Session à un type : code et cellule envoyés, programme nul.
        val one = TxSettings(program = "", code = 0, cell = 8, module = 24).toNativeJson()
        assertEquals(JsonNull, one["program"])
        assertEquals("8", one["cell"]!!.jsonPrimitive.content)
        assertEquals("24", one["module"]!!.jsonPrimitive.content)
        assertNotNull(TxSettings(program = "c2-3").problem())
        assertNotNull(TxSettings(stateMs = 0.0).problem())
        assertNotNull(TxSettings(program = "", cell = 5).problem())
        assertNotNull(TxSettings(module = 80).problem())
        assertNull(TxSettings(program = "c12:0x16").problem())
    }

    @Test
    fun nativeReportIsReadWithoutInventingValues() {
        val o = TxReport.parse(fixture("bilan_natif.json"))!!
        assertEquals(6L, TxReport.long(o, "hold"))
        assertEquals(24L, TxReport.long(o, "states_shown"))
        assertEquals("source.bin", TxReport.string(o, "emission", "file_name"))
        assertNull(TxReport.string(o, "end_reason"))
        val lines = TxReport.reportLines(o).toMap()
        assertEquals("fin du test", lines["Arrêt"])
        assertEquals("120,0 Hz", lines["Cadence mesurée"])
        assertEquals("6 rafraîchissements (50 ms)", lines["Tenue"])
        assertEquals("24", lines["États montrés"])
        assertTrue(lines["États prolongés"]!!.startsWith("0 "))
        assertEquals(listOf("tenue 6 EXPÉRIMENTALE (20 états/s à 120 Hz) : 160 états rejoués seulement, à rejouer sur ≥ 500 états avant adoption"), TxReport.strings(o, "warnings"))
        assertNull(TxReport.parse("pas du JSON"))
        // Valeur absente : « - », jamais 0.
        val empty = TxReport.reportLines(TxReport.parse("{}")!!).toMap()
        assertEquals("-", empty["États montrés"])
    }
}
