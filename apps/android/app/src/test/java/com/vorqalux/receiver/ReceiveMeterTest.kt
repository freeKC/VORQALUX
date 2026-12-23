package com.vorqalux.receiver

import com.vorqalux.receiver.core.FastIngest
import com.vorqalux.receiver.core.FastProgress
import com.vorqalux.receiver.core.Snapshot
import com.vorqalux.receiver.core.VqFormat
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.ui.MeterSample
import com.vorqalux.receiver.ui.ReceiveMeter
import com.vorqalux.receiver.ui.ReceiveProgress
import com.vorqalux.receiver.ui.RxSignal
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Progression en temps réel de la réception (symboles collectés), temps restant, signal. */
class ReceiveMeterTest {
    @Test
    fun formatArithmeticFromTheCrates() {
        // vq-wire : K = ⌈(262 144 + 32·d) / 256⌉, identique pour tous les chunks.
        assertEquals(1024L, VqFormat.symbolsPerChunk(1))
        assertEquals(1025L, VqFormat.symbolsPerChunk(3)) // cas du test de vq-wire (d = 2)
        assertEquals(1025L, VqFormat.symbolsPerChunk(256))
        assertEquals(1026L, VqFormat.symbolsPerChunk(257))
        assertEquals(1026L, VqFormat.symbolsPerChunk(40_960)) // 10 Gio (d = 16)
        assertEquals(7, VqFormat.merkleDepth(98))
        assertEquals(1L, VqFormat.chunkCount(0))
        assertEquals(98L, VqFormat.chunkCount(25_529_991))
        assertEquals(8L, VqFormat.chunkCount(1_933_548))
    }

    @Test
    fun fractionOnRealValues() {
        // Essai du 2026-12-13 : 25 529 991 octets, 98 chunks, 52 020 symboles nouveaux à 279 s,
        // aucun octet vérifié : environ la moitié.
        val needed = ReceiveProgress.needed(98, 25_529_991)
        assertEquals(98L * 1025, needed)
        val f = ReceiveProgress.fraction(0, 25_529_991, 52_020, needed)
        assertEquals(52_020.0 / 100_450, f, 1e-12)
        assertEquals(51, ReceiveProgress.percent(f))
        // Fichier de 1 933 548 octets, 8 chunks : 8 200 symboles nécessaires.
        assertEquals(8_200L, ReceiveProgress.needed(8, 1_933_548))
        assertEquals(50, ReceiveProgress.percent(ReceiveProgress.fraction(0, 1_933_548, 4_100, 8_200)))
        // Les octets vérifiés comptent s'ils vont plus loin.
        assertEquals(0.75, ReceiveProgress.fraction(1_450_161, 1_933_548, 100, 8_200), 1e-6)
    }

    @Test
    fun cappedAt99BeforeFileReceived() {
        assertEquals(0.99, ReceiveProgress.fraction(0, 1_933_548, 9_000, 8_200), 1e-12)
        assertEquals(0.99, ReceiveProgress.fraction(1_933_548, 1_933_548, 8_200, 8_200), 1e-12)
        assertEquals(99, ReceiveProgress.percent(0.99))
        assertEquals(99, ReceiveProgress.percent(1.0))
        // Inconnu : 0, jamais d'erreur.
        assertEquals(0.0, ReceiveProgress.fraction(null, null, 10, null), 0.0)
    }

    private fun sample(t: Long, symbols: Long, verified: Long = 0, shown: Long = 0, decoded: Long = 0, id: String? = "m1") =
        MeterSample(id, 1_933_548, 8, verified, symbols, shown, decoded)

    @Test
    fun neverGoesBackwards() {
        val m = ReceiveMeter()
        assertEquals(30, m.update(0, sample(0, 2_500)).percent)
        // Compteurs qui baisseraient (relecture ou session rouverte sans remise à zéro) : la barre tient.
        assertEquals(30, m.update(250, sample(250, 1_000)).percent)
        assertEquals(36, m.update(500, sample(500, 3_000)).percent)
        // Autre fichier : nouvelle progression.
        assertEquals(0, m.update(750, MeterSample("m2", 25_529_991, 98, 0, 0, 0, 0)).percent)
    }

    @Test
    fun remainingTimeOnlyWhenRateIsStable() {
        val m = ReceiveMeter()
        // 100 symboles par seconde, échantillons à 4 Hz.
        var v = m.update(0, sample(0, 0))
        assertNull(v.remainingS)
        for (i in 1..16) v = m.update(i * 250L, sample(i * 250L, i * 25L)) // 4 s : fenêtre trop courte
        assertNull(v.remainingS)
        for (i in 17..28) v = m.update(i * 250L, sample(i * 250L, i * 25L)) // 7 s
        assertNotNull(v.remainingS)
        val r = v.remainingS!!
        // Reste 8 200 − 700 = 7 500 symboles à 100 par seconde : 75 s.
        assertEquals(75L, r)
        assertEquals("Environ 1 min restante", PlainText.remaining(r))
    }

    @Test
    fun noRemainingTimeWhenRateIsUnstable() {
        val m = ReceiveMeter()
        var v = m.update(0, sample(0, 0))
        // Rien pendant 3,5 s puis une rafale : rythme instable, aucun temps annoncé.
        for (i in 1..14) v = m.update(i * 250L, sample(i * 250L, 0))
        for (i in 15..28) v = m.update(i * 250L, sample(i * 250L, (i - 14) * 200L))
        assertNull(v.remainingS)
    }

    @Test
    fun signalLostAfterThreeSecondsWithoutNewSymbols() {
        val m = ReceiveMeter()
        assertEquals(RxSignal.OK, m.update(0, sample(0, 100)).signal)
        assertEquals(RxSignal.OK, m.update(3_000, sample(3_000, 100)).signal)
        assertEquals(RxSignal.LOST, m.update(3_250, sample(3_250, 100)).signal)
        assertEquals(RxSignal.OK, m.update(3_500, sample(3_500, 120)).signal)
        // Tout collecté (attente du décodage) : pas d'alerte.
        m.update(4_000, sample(4_000, 8_200))
        assertEquals(RxSignal.OK, m.update(9_000, sample(9_000, 8_200)).signal)
        // Pas encore de fichier annoncé : pas d'alerte de signal.
        val n = ReceiveMeter()
        n.update(0, sample(0, 0, id = null))
        assertEquals(RxSignal.OK, n.update(10_000, sample(10_000, 0, id = null)).signal)
    }

    @Test
    fun noFalseSignalLossWhileTheSenderRepeatsVerifiedChunks() {
        // Relecture : l'émetteur repasse une fenêtre du carrousel déjà vérifiée ; aucun symbole
        // NOUVEAU, mais des symboles remis : le signal est bon.
        val m = ReceiveMeter()
        m.update(0, MeterSample("m1", 25_529_991, 98, 0, 50_000, 0, 0, allSymbols = 60_000))
        for (t in 1..20) {
            val v = m.update(t * 250L, MeterSample("m1", 25_529_991, 98, 0, 50_000, 0, 0, allSymbols = 60_000L + t * 100))
            assertEquals(RxSignal.OK, v.signal)
        }
        // Plus rien de remis du tout pendant plus de 3 s : signal perdu.
        assertEquals(RxSignal.LOST, m.update(8_500, MeterSample("m1", 25_529_991, 98, 0, 50_000, 0, 0, allSymbols = 62_000)).signal)
    }

    @Test
    fun resumedSessionCountsWhatWasAlreadyVerified() {
        // Reprise : 6 chunks pleins sur 8 déjà vérifiés au rattachement ; restent 2 chunks à 1 025 symboles.
        val resumed = 6L * 262_144
        assertEquals(2L * 1025, ReceiveProgress.remainingNeeded(8, 1_933_548, resumed))
        val r = resumed.toDouble() / 1_933_548
        assertEquals(r, ReceiveProgress.fraction(resumed, 1_933_548, 0, 2_050, resumed), 1e-12)
        assertEquals(r + (1 - r) * 0.5, ReceiveProgress.fraction(resumed, 1_933_548, 1_025, 2_050, resumed), 1e-12)
        val m = ReceiveMeter()
        val v = m.update(0, MeterSample("m1", 1_933_548, 8, resumed, 1_025, 0, 0, resumedBytes = resumed))
        assertEquals(ReceiveProgress.percent(r + (1 - r) * 0.5), v.percent)
        assertEquals(2_050L, v.needed)
        // Sans reprise : C·K.
        assertEquals(8_200L, ReceiveProgress.remainingNeeded(8, 1_933_548, 0))
    }

    @Test
    fun exactCoreCountsTakePrecedenceOverTheEstimate() {
        // Cœur 2.5 : session reprise, 100 symboles nouveaux pour ce handle, 4 100 utiles sur
        // 8 200 pour le cœur (symboles déjà sur disque compris) : 50 %, sans ajustement de reprise.
        val exact = MeterSample("m1", 1_933_548, 8, 0, 100, 0, 0, exactNeeded = 8_200, exactUseful = 4_100)
        val v = ReceiveMeter().update(0, exact)
        assertEquals(50, v.percent)
        assertEquals(4_100L, v.collected)
        assertEquals(8_200L, v.needed)
        // Cœur plus ancien (champs absents) : estimation d'avant (100 ÷ 8 200).
        assertEquals(1, ReceiveMeter().update(0, sample(0, 100)).percent)
        // Un seul champ, ou zéro symbole nécessaire : estimation.
        assertNull(exact.copy(exactNeeded = null).exact)
        assertNull(exact.copy(exactNeeded = 0).exact)
        assertEquals(1, ReceiveMeter().update(0, exact.copy(exactUseful = null)).percent)
        // Tout réuni avant « Fichier reçu » : 99 % ; jamais en recul si la valeur exacte baisse.
        val m = ReceiveMeter()
        assertEquals(99, m.update(0, exact.copy(exactUseful = 8_200)).percent)
        assertEquals(99, m.update(250, exact.copy(exactUseful = 7_000)).percent)
    }

    @Test
    fun remainingTimeFromExactCoreCounts() {
        // 100 symboles utiles par seconde à 4 Hz, 3 100 au départ (reprise), 8 200 nécessaires.
        val m = ReceiveMeter()
        var v = m.update(0, MeterSample("m1", 1_933_548, 8, 0, 0, 0, 0, exactNeeded = 8_200, exactUseful = 3_100))
        for (i in 1..28) {
            val useful = 3_100L + i * 25L
            v = m.update(i * 250L, MeterSample("m1", 1_933_548, 8, 0, i * 25L, 0, 0, exactNeeded = 8_200, exactUseful = useful))
        }
        // Reste 8 200 − 3 800 = 4 400 symboles à 100 par seconde : 44 s.
        assertEquals(44L, v.remainingS)
    }

    @Test
    fun smallFileKeepsWatchingTheSignalUntilBytesAreProven() {
        // 55 octets : un seul symbole nécessaire (ADR 0022), réuni, mais rien n'est encore prouvé.
        val m = ReceiveMeter()
        val s = MeterSample("m1", 55, 1, 0, 30, 0, 0, allSymbols = 30, exactNeeded = 1, exactUseful = 1)
        val v = m.update(0, s)
        assertEquals(99, v.percent)
        assertNull(v.remainingS)
        assertEquals(RxSignal.OK, v.signal)
        // Plus aucun symbole depuis 3 s : signal perdu, au lieu d'un « 99 % » muet.
        assertEquals(RxSignal.LOST, m.update(3_500, s).signal)
        assertEquals(RxSignal.OK, m.update(3_750, s.copy(allSymbols = 31)).signal)
        // Octets prouvés : plus rien à attendre de la caméra.
        assertEquals(RxSignal.OK, m.update(9_000, s.copy(allSymbols = 31, verifiedBytes = 55)).signal)
        // Fichier vide : rien à prouver.
        val vide = MeterSample("m2", 0, 1, 0, 0, 0, 0, exactNeeded = 1, exactUseful = 0)
        assertEquals(0, ReceiveMeter().update(0, vide).percent)
    }

    @Test
    fun progressFieldsOfAbi25AreOptionalInJson() {
        val old = Snapshot.json.decodeFromString(
            FastProgress.serializer(),
            """{"verified_bytes":0,"file_size":1933548,"fraction":0.0,"chunk_count":8}""",
        )
        assertNull(old.symbolsNeeded)
        assertNull(old.symbolsUseful)
        val now = Snapshot.json.decodeFromString(
            FastProgress.serializer(),
            """{"verified_bytes":0,"file_size":1933548,"fraction":0.0,"chunk_count":8,""" +
                """"symbols_needed":8200,"symbols_useful":4100}""",
        )
        assertEquals(8_200L, now.symbolsNeeded)
        assertEquals(4_100L, now.symbolsUseful)
    }

    @Test
    fun getCloserWhenLessThanHalfOfBlocksDecoded() {
        val m = ReceiveMeter()
        m.update(0, sample(0, 0, shown = 0, decoded = 0))
        // 100 blocs montrés, 40 décodés sur la fenêtre, symboles qui arrivent : « Rapprochez-vous ».
        assertEquals(RxSignal.FAR, m.update(2_000, sample(2_000, 300, shown = 100, decoded = 40)).signal)
        // Au moins la moitié : rien.
        val n = ReceiveMeter()
        n.update(0, sample(0, 0))
        assertEquals(RxSignal.OK, n.update(2_000, sample(2_000, 300, shown = 100, decoded = 50)).signal)
        // Trop peu de blocs pour juger.
        val o = ReceiveMeter()
        o.update(0, sample(0, 0))
        assertEquals(RxSignal.OK, o.update(2_000, sample(2_000, 300, shown = 10, decoded = 1)).signal)
        assertEquals("Signal perdu : visez l'écran qui émet", PlainText.RX_SIGNAL_LOST)
        assertEquals("Rapprochez-vous de l'écran", PlainText.RX_GET_CLOSER)
    }

    @Test
    fun remainingWording() {
        assertEquals("Moins d'une minute restante", PlainText.remaining(20))
        assertEquals("Environ 2 min restantes", PlainText.remaining(120))
        assertEquals("Environ 3 min restantes", PlainText.remaining(185))
        assertEquals("Environ 1 h 05 min restantes", PlainText.remaining(3_900))
        assertTrue(PlainText.remaining(185).endsWith(PlainText.REMAINING))
    }

    @Test
    fun ingestCountersParsedFromNativeJson() {
        // Ligne de trace réelle de la session rapide (mêmes champs que l'instantané).
        val text = javaClass.getResource("/native-fixtures/fast_trace_progress_line.json")!!.readText()
        val o = Snapshot.json.parseToJsonElement(text).jsonObject
        val ingest = findIngest(o)!!
        val i = Snapshot.json.decodeFromJsonElement(FastIngest.serializer(), ingest)
        assertEquals(4_942L, i.symbolsStored)
        assertEquals(353L, i.symbolsBuffered)
        assertTrue(i.symbols >= i.symbolsStored + i.symbolsBuffered)
    }

    private fun findIngest(o: JsonObject): JsonObject? {
        (o["ingest"] as? JsonObject)?.takeIf { it.containsKey("symbols_stored") }?.let { return it }
        for (v in o.values) (v as? JsonObject)?.let { findIngest(it) }?.let { return it }
        return null
    }
}
