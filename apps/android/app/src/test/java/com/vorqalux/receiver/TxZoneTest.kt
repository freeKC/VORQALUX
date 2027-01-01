package com.vorqalux.receiver

import com.vorqalux.receiver.tx.SendPhase
import com.vorqalux.receiver.tx.StopAction
import com.vorqalux.receiver.tx.StopCause
import com.vorqalux.receiver.tx.TxFlow
import com.vorqalux.receiver.tx.TxFrame
import com.vorqalux.receiver.tx.TxOrientation
import com.vorqalux.receiver.tx.TxReport
import com.vorqalux.receiver.tx.TxSettings
import com.vorqalux.receiver.tx.TxZone
import com.vorqalux.sdk.VorqaluxException
import com.vorqalux.sdk.VqStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.roundToInt

/**
 * Émission sous l'habillage, sans appareil : zone disponible vers demande à la règle, états de
 * l'écran avec habillage, arrêt par le bouton de la barre, arrêt sur changement de configuration,
 * lecture des réponses natives réelles (pièces écrites par `crates/ffi-tx/tests/zone_habillage.rs`,
 * avec le programme de référence G-C, qui provoque des replis dans la zone 2340 × 900 ; le
 * programme par défaut de l'application n'en demande aucun dans cette zone).
 *
 * Valeurs du S24+ : HYPOTHÈSES de marges (densité 3,75 en WQHD+ et 2,8125 en FHD+, poinçon de
 * 110 px en WQHD+, coins de 100 px, navigation par gestes 24 dp ou à trois boutons 48 dp), non
 * relevées sur l'appareil ; les zones obtenues sont celles de la table de CALCUL du test Rust.
 */
class TxZoneTest {
    private fun fixture(name: String): String =
        requireNotNull(javaClass.classLoader?.getResource("tx-fixtures/$name")) { name }.readText(Charsets.UTF_8)

    private fun dp(v: Int, density: Double) = (v * density).roundToInt()

    private val wqhd = 3.75
    private val fhd = 2.8125

    // ------------------------------------------------------------------ zone disponible

    @Test
    fun dressedLandscapeZoneLeavesRoomForTheRailAndTheSystem() {
        // S24+ WQHD+ en paysage (rotation 90) : poinçon à gauche, barre d'état masquée,
        // navigation par gestes en bas (24 dp), rail de 72 dp, marge 8 px.
        val l = TxZone.layout(
            3120, 1440,
            bars = TxFrame.Insets(bottom = dp(24, wqhd)),
            cutout = TxFrame.Insets(left = 110),
            cornerRadius = 100,
            bar = TxZone.Bar.SIDE,
            barPx = dp(72, wqhd),
            extra = 8,
        )!!
        // Rail du côté du poinçon : il recouvre la bande déjà perdue pour la trame.
        assertTrue(l.barOnLeft)
        assertEquals(TxFrame.Rect(0, 0, 110 + 270, 1440), l.bar)
        assertEquals(TxFrame.Rect(388, 38, 2694, 1304), l.zone)
        // Navigation à trois boutons : barre de 48 dp sur le côté droit ; le rail va du côté le
        // plus entamé (la barre de navigation, 180 px > 110 px).
        val b = TxZone.layout(
            3120, 1440,
            bars = TxFrame.Insets(right = dp(48, wqhd)),
            cutout = TxFrame.Insets(left = 110),
            cornerRadius = 100,
            bar = TxZone.Bar.SIDE,
            barPx = dp(72, wqhd),
            extra = 8,
        )!!
        assertFalse(b.barOnLeft)
        assertEquals(TxFrame.Rect(3120 - 180 - 270, 0, 450, 1440), b.bar)
        assertEquals(TxFrame.Rect(118, 38, 2544, 1364), b.zone)
        // Plein écran sans habillage : la trame du lot précédent (marges seules).
        val f = TxZone.layout(3120, 1440, TxFrame.Insets(), TxFrame.Insets(left = 110), 100, TxZone.Bar.NONE, 0, 8)!!
        assertNull(f.bar)
        assertEquals(TxFrame.frameRect(3120, 1440, TxFrame.Insets(left = 110), 100, 8), f.zone)
        assertEquals(TxFrame.Rect(118, 38, 2964, 1364), f.zone)
        // FHD+ (2340 × 1080, densité 2,8125) : rail 203 px, poinçon 83 px.
        val h = TxZone.layout(2340, 1080, TxFrame.Insets(bottom = dp(24, fhd)), TxFrame.Insets(left = 83), 75, TxZone.Bar.SIDE, dp(72, fhd), 8)!!
        assertEquals(2016 to 974, h.zone.width to h.zone.height)
    }

    @Test
    fun portraitZoneHasTheBarOnTop() {
        // S24+ WQHD+ en portrait : poinçon en haut (110 px), barre de 56 dp sous lui.
        val l = TxZone.layout(1440, 3120, TxFrame.Insets(bottom = dp(24, wqhd)), TxFrame.Insets(top = 110), 100, TxZone.Bar.TOP, dp(56, wqhd), 8)!!
        assertEquals(TxFrame.Rect(0, 0, 1440, 110 + 210), l.bar)
        assertEquals(TxFrame.Rect(38, 328, 1364, 2694), l.zone)
        assertEquals(TxZone.Bar.TOP, TxZone.barFor(dressed = true, portrait = true))
        assertEquals(TxZone.Bar.SIDE, TxZone.barFor(dressed = true, portrait = false))
        assertEquals(TxZone.Bar.NONE, TxZone.barFor(dressed = false, portrait = true))
    }

    @Test
    fun zoneIsNullWhenNothingRemains() {
        assertNull(TxZone.layout(400, 200, TxFrame.Insets(), TxFrame.Insets(), 0, TxZone.Bar.SIDE, 400, 8))
        assertNull(TxZone.layout(400, 200, TxFrame.Insets(), TxFrame.Insets(), 0, TxZone.Bar.TOP, 200, 0))
    }

    @Test
    fun estimateRotatesTheCutoutAndKeepsGestureNavigationAtTheBottom() {
        // Écran Envoyer tenu en portrait (1440 × 3120), émission en paysage.
        val e = TxZone.estimate(1440, 3120, TxFrame.Insets(bottom = 90), TxFrame.Insets(top = 110), portraitTarget = false, dressed = true)
        assertEquals(3120 to 1440, e.width to e.height)
        assertEquals(TxFrame.Insets(left = 110), e.cutout)
        assertEquals(TxFrame.Insets(bottom = 90), e.bars)
        // Plein écran sans habillage : barres masquées.
        val f = TxZone.estimate(1440, 3120, TxFrame.Insets(bottom = 90), TxFrame.Insets(top = 110), portraitTarget = false, dressed = false)
        assertEquals(TxFrame.Insets(), f.bars)
        // Déjà dans l'orientation d'émission : marges actuelles.
        val same = TxZone.estimate(3120, 1440, TxFrame.Insets(right = 180), TxFrame.Insets(left = 110), portraitTarget = false, dressed = true)
        assertEquals(TxFrame.Insets(right = 180), same.bars)
        assertEquals(TxFrame.Insets(left = 110), same.cutout)
        // Paysage vers portrait : la gauche remonte en haut.
        val p = TxZone.estimate(3120, 1440, TxFrame.Insets(), TxFrame.Insets(left = 110), portraitTarget = true, dressed = true)
        assertEquals(1440 to 3120, p.width to p.height)
        assertEquals(TxFrame.Insets(top = 110), p.cutout)
    }

    @Test
    fun zoneBecomesTheRequestToTheSharedRule() {
        val s = TxZone.surface(TxFrame.Rect(388, 38, 2694, 1304), 119.9, 120.0, "S24+")
        assertEquals(2694 to 1304, s.width to s.height)
        assertEquals(119.9, s.refreshHz, 0.0)
        assertEquals(120.0, s.modeHz, 0.0)
        assertEquals("S24+", s.label)
        // Mode inconnu : 0, que le SDK n'envoie pas à la règle.
        assertEquals(0.0, TxZone.surface(TxFrame.Rect(0, 0, 10, 10), 60.0, null, "").modeHz, 0.0)
        // Les réglages natifs ne portent ni la surface ni l'orientation (propres à l'application).
        val n = TxSettings(fullScreen = true, portrait = true).toNativeJson()
        assertFalse(n.containsKey("full_screen") || n.containsKey("portrait") || n.containsKey("margin_px"))
    }

    // ------------------------------------------------------------------ réponses natives réelles

    @Test
    fun previewOfTheNativeRuleIsReadAsIs() {
        val o = TxReport.parse(fixture("apercu_2340x900.json"))!!
        assertNull(TxReport.previewRefusal(o))
        val f = TxReport.fit(o)!!
        val lines = TxReport.fitLines(f).toMap()
        assertEquals("2340 × 900 px", lines["Zone"])
        assertEquals("2340 × 900 px, origine (0, 0)", lines["Trame émise"])
        assertEquals("M = 9 (demandé 20)", lines["Module"])
        assertEquals("c2:3x4,c2:2x3,c4:3x4,c8:0x5", lines["Programme émis"])
        assertEquals("20,00 (tenue 6 à 120,0 Hz)", lines["États par seconde"])
        assertEquals("285,6 Kio/s", lines["Débit brut calculé"])
        val types = TxReport.fitTypes(f)
        assertEquals(4, types.size)
        assertEquals("c8:0 ×5 : B = 1, S = 2, 6,25 états/s, brut 3,1 Kio/s", types[3])
        assertEquals(1, TxReport.fallbacks(f).size)
        assertTrue(TxReport.fallbacks(f)[0].startsWith("module réduit de 20 à 9 px"))
        assertEquals("2340×900\nM = 9\n20,0 ét./s", TxReport.fitShort(f))
        // Refus motivé : ni trame ni exception.
        val r = TxReport.parse(fixture("apercu_refus.json"))!!
        assertTrue(TxReport.previewRefusal(r)!!.contains("trop petite"))
        assertNull(TxReport.fit(r))
    }

    @Test
    fun startResponsePlacesTheFrameInTheZone() {
        val o = TxReport.parse(fixture("demarrage_2340x900.json"))!!
        // Zone posée à droite du rail : la trame est à (gauche de la zone + origine).
        val zone = TxFrame.Rect(388, 38, 2340, 900)
        assertEquals(TxFrame.Rect(388, 38, 2340, 900), TxZone.placeFrame(zone, o))
        // Origine non nulle (trame plus petite que la zone, règle MAX_FRAME par exemple).
        val shifted = kotlinx.serialization.json.buildJsonObject {
            put("frame_width", kotlinx.serialization.json.JsonPrimitive(100))
            put("frame_height", kotlinx.serialization.json.JsonPrimitive(50))
            put("origin_x", kotlinx.serialization.json.JsonPrimitive(10))
            put("origin_y", kotlinx.serialization.json.JsonPrimitive(5))
        }
        assertEquals(TxFrame.Rect(398, 43, 100, 50), TxZone.placeFrame(zone, shifted))
        // Réponse qui sortirait de la zone, ou incomplète : refus.
        assertNull(TxZone.placeFrame(TxFrame.Rect(0, 0, 2000, 900), o))
        assertNull(TxZone.placeFrame(zone, TxReport.parse("{}")!!))
        assertTrue(TxReport.startLine(o).startsWith("zone 2340×900, trame 2340×900 en (0, 0), M = 9, c2:3x4"))
        // Bilan : zone, trame, origine et objet fit de la règle.
        val b = TxReport.parse(fixture("bilan_2340x900.json"))!!
        assertNotNull(TxReport.fit(b))
        assertEquals("M = 9 (demandé 20)", TxReport.fitLines(TxReport.fit(b)!!).toMap()["Module"])
        // Ancien bilan sans objet fit : rien d'inventé.
        assertNull(TxReport.fit(TxReport.parse(fixture("bilan_natif.json"))!!))
    }

    // ------------------------------------------------------------------ états et arrêts

    @Test
    fun dressedEmissionScreenKeepsNavigationAndShowsTheStopBar() {
        for (p in listOf(SendPhase.CALIBRATING, SendPhase.STARTING, SendPhase.EMITTING, SendPhase.STOPPING)) {
            val w = TxFlow.window(p, dressed = true)
            assertTrue("$p", w.appBar && w.surface && w.hideStatusBar)
            assertFalse("$p : la barre de navigation reste", w.hideNavigationBar)
            assertEquals(TxOrientation.LANDSCAPE, w.orientation)
            assertEquals(TxOrientation.PORTRAIT, TxFlow.window(p, dressed = true, portrait = true).orientation)
        }
        assertFalse(TxFlow.window(SendPhase.EMITTING, dressed = true).cover)
        assertTrue(TxFlow.orientationReached(portrait = false, w = 3120, h = 1440))
        assertFalse(TxFlow.orientationReached(portrait = false, w = 1440, h = 3120))
        assertTrue(TxFlow.orientationReached(portrait = true, w = 1440, h = 3120))
    }

    @Test
    fun touchingTheStopButtonStopsImmediatelyWithItsOwnCause() {
        val button = TxFrame.Rect(20, 600, 230, 140)
        assertEquals(StopCause.STOP_BUTTON, TxFlow.touchCause(100f, 650f, button))
        assertEquals(StopCause.STOP_BUTTON, TxFlow.touchCause(20f, 600f, button))
        assertEquals(StopCause.TAP, TxFlow.touchCause(250f, 650f, button))
        assertEquals(StopCause.TAP, TxFlow.touchCause(1500f, 700f, button))
        assertEquals(StopCause.TAP, TxFlow.touchCause(100f, 650f, null))
        // Le bouton arrête comme un appui : tout de suite, dans chaque phase de l'écran d'émission.
        for (p in listOf(SendPhase.CALIBRATING, SendPhase.STARTING, SendPhase.EMITTING)) {
            assertEquals(StopAction.STOP_EMISSION, TxFlow.stopAction(p, StopCause.STOP_BUTTON))
            assertEquals(SendPhase.STOPPING, TxFlow.afterStop(p, StopCause.STOP_BUTTON))
        }
        assertEquals(StopAction.IGNORE, TxFlow.stopAction(SendPhase.STOPPING, StopCause.STOP_BUTTON))
    }

    @Test
    fun aSizeChangeAfterTheZoneIsFrozenStopsTheEmission() {
        val frozen = 3120 to 1440
        // Zone pas encore figée (bascule d'orientation pendant la mesure) : rien.
        assertEquals(StopAction.IGNORE, TxFlow.sizeChangeAction(SendPhase.CALIBRATING, null, 1440 to 3120))
        // Même taille : rien.
        assertEquals(StopAction.IGNORE, TxFlow.sizeChangeAction(SendPhase.EMITTING, frozen, frozen))
        // Écran partagé, pliage, rotation : arrêt.
        for (p in listOf(SendPhase.STARTING, SendPhase.EMITTING)) {
            assertEquals(StopAction.STOP_EMISSION, TxFlow.sizeChangeAction(p, frozen, 1560 to 1440))
            assertEquals(StopAction.STOP_EMISSION, TxFlow.sizeChangeAction(p, frozen, 1440 to 3120))
            assertEquals(StopAction.STOP_EMISSION, TxFlow.multiWindowAction(p, true))
            assertEquals(SendPhase.STOPPING, TxFlow.afterStop(p, StopCause.CONFIG_CHANGED))
        }
        assertEquals(StopAction.IGNORE, TxFlow.multiWindowAction(SendPhase.EMITTING, false))
        // Hors émission ou déjà en arrêt : rien.
        assertEquals(StopAction.IGNORE, TxFlow.sizeChangeAction(SendPhase.READY, frozen, 1 to 1))
        assertEquals(StopAction.IGNORE, TxFlow.sizeChangeAction(SendPhase.STOPPING, frozen, 1 to 1))
        assertEquals(StopAction.IGNORE, TxFlow.multiWindowAction(SendPhase.DONE, true))
    }

    @Test
    fun changedSystemInsetsOrRotationAfterFreezingStopTheEmission() {
        data class Inputs(val bars: TxFrame.Insets, val cutout: TxFrame.Insets, val rotation: Int)
        val frozen = Inputs(TxFrame.Insets(bottom = 90), TxFrame.Insets(left = 110), 1)
        // Retournement de 180° : encoche et barre de navigation changent de côté, même taille.
        val flipped = Inputs(TxFrame.Insets(bottom = 90), TxFrame.Insets(right = 110), 3)
        assertEquals(StopAction.STOP_EMISSION, TxFlow.frozenChangeAction(SendPhase.EMITTING, frozen, flipped))
        // Barre devenue visible (plein écran sans habillage) : arrêt.
        val bar = frozen.copy(bars = TxFrame.Insets(top = 98, bottom = 90))
        assertEquals(StopAction.STOP_EMISSION, TxFlow.frozenChangeAction(SendPhase.EMITTING, frozen, bar))
        // Mêmes entrées, ou zone pas encore figée : rien.
        assertEquals(StopAction.IGNORE, TxFlow.frozenChangeAction(SendPhase.EMITTING, frozen, frozen.copy()))
        assertEquals(StopAction.IGNORE, TxFlow.frozenChangeAction(SendPhase.CALIBRATING, null, flipped))
    }

    @Test
    fun aZoneRefusedAtStartKeepsThePreparedSession() {
        fun sdk(code: Int, message: String) = VorqaluxException(code, message)
        assertTrue(TxFlow.startRefusalKeepsSession(sdk(VqStatus.E_INVALID_ARGUMENT, "[INVALID_ARGUMENT] surface 400 × 200 px trop petite pour une trame FF1")))
        assertFalse(TxFlow.startRefusalKeepsSession(sdk(VqStatus.E_EMISSION, "[EMISSION] fil de pré-calcul : x")))
        assertFalse(TxFlow.startRefusalKeepsSession(sdk(VqStatus.E_IO, "[IO] journal")))
        // Le code décide, jamais le début du message.
        assertFalse(TxFlow.startRefusalKeepsSession(IllegalStateException("[INVALID_ARGUMENT] autre origine")))
    }

    @Test
    fun flickerWarningIsKeptAndNamesTheStopsOfTheMode() {
        val dressed = TxFlow.flickerWarning(fullScreen = false)
        val full = TxFlow.flickerWarning(fullScreen = true)
        for (w in listOf(dressed, full)) {
            assertTrue(w.contains("épilepsie photosensible") && w.contains("arrêtent l'émission immédiatement"))
        }
        assertTrue(dressed.contains("bouton « Arrêter »"))
        assertFalse(full.contains("Arrêter"))
    }

    @Test
    fun settingsDefaultToDressedLandscape() {
        val s = TxSettings()
        assertFalse(s.fullScreen || s.portrait)
        assertTrue(s.summary().endsWith("sous l'habillage · paysage"))
        assertTrue(TxSettings(fullScreen = true, portrait = true).summary().endsWith("plein écran sans habillage · portrait"))
    }
}
