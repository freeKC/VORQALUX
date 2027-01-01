package com.vorqalux.receiver

import com.vorqalux.receiver.core.DeviceState
import com.vorqalux.receiver.core.FastCodes
import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.FastManifest
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.core.NativeError
import com.vorqalux.receiver.core.sdkText
import com.vorqalux.receiver.engine.FastEngine
import com.vorqalux.receiver.engine.RxPort
import com.vorqalux.receiver.tx.TxReport
import com.vorqalux.receiver.ui.AcceptQuestion
import com.vorqalux.receiver.ui.FastPhase
import com.vorqalux.receiver.ui.FastUiState
import com.vorqalux.receiver.ui.ReceiveConsent
import com.vorqalux.receiver.ui.SimpleReceive
import com.vorqalux.receiver.ui.SimpleRxStage
import com.vorqalux.sdk.VorqaluxException
import com.vorqalux.sdk.VorqaluxReceiver
import com.vorqalux.sdk.VorqaluxReceiver.SubmitOutcome
import com.vorqalux.sdk.VqStatus
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files

/**
 * Passage de l'application au SDK public, sans appareil ni bibliothèque native : valeurs inconnues, codes de
 * soumission, budget disque, erreurs, et magasin fermé quand la trace finit mal. Récepteur simulé ([Port]) ;
 * les vraies bibliothèques sont essayées par [SdkLoopbackTest].
 */
class SdkEngineTest {
    private class Port : RxPort {
        val infos = mutableListOf<VorqaluxReceiver.FrameInfo>()
        var outcome: () -> SubmitOutcome = { SubmitOutcome.ACCEPTED }
        var traceActive = true
        var traceError: VorqaluxException? = null
        var traceBytes = 0L
        var closed = 0
        var lost: VorqaluxException? = null
        var confirmed: ByteArray? = null
        var device: VorqaluxReceiver.DeviceState? = null

        override val library = "{}"
        override fun submit(plane: ByteBuffer, width: Int, height: Int, rowStride: Int, info: VorqaluxReceiver.FrameInfo): SubmitOutcome {
            infos += info
            return outcome()
        }

        override fun snapshotJson() =
            lost?.let { throw it } ?: """{"abi":2,"state":"RECEIVING","trace":{"active":$traceActive}}"""
        override fun confirm(sessionId: ByteArray) { confirmed = sessionId }
        override fun pause() = Unit
        override fun resume() = Unit
        override fun finalizeJson() = throw UnsupportedOperationException()
        override fun setDeviceState(state: VorqaluxReceiver.DeviceState) { device = state }
        override fun startTrace(file: File, maxBytes: Long) { traceBytes = maxBytes }
        override fun stopTrace() { traceError?.let { throw it } }
        override fun close() { closed++ }
    }

    private val port = Port()
    private var config: VorqaluxReceiver.Config? = null
    private val log = mutableListOf<String>()
    private val engine = FastEngine(
        Files.createTempDirectory("vq-app-sdk").toFile().apply { deleteOnExit() },
        opener = { _, c -> config = c; port },
        log = { log += it },
    )
    private val plane = ByteBuffer.allocateDirect(64)

    private fun submit(ts: Long = 1L, number: Long = -1L, dropped: Int = 0, pixelStride: Int = 1) =
        engine.submit(plane, 8, 8, 8, pixelStride, ts, number, dropped)

    // ------------------------------------------------------------------ images

    @Test
    fun negativeValuesAreUnknownNeverMinusOne() {
        engine.open(FastConfig())
        submit(ts = -1L, number = -1L, dropped = -1)
        val unknown = port.infos.single()
        assertNull(unknown.timestampNs)
        assertNull(unknown.frameNumber)
        assertNull(unknown.droppedBefore)
        // Ce que le chemin à une caméra ne relève pas n'est pas annoncé.
        assertNull(unknown.exposureNs)
        assertNull(unknown.iso)
        assertNull(unknown.generation)
        // Zéro est une valeur connue.
        submit(ts = 0L, number = 0L, dropped = 0)
        val zero = port.infos.last()
        assertEquals(0L, zero.timestampNs)
        assertEquals(0L, zero.frameNumber)
        assertEquals(0L, zero.droppedBefore)
        submit(ts = 77L, number = 12L, dropped = 3)
        val known = port.infos.last()
        assertEquals(listOf<Long?>(77L, 12L, 3L), listOf(known.timestampNs, known.frameNumber, known.droppedBefore))
    }

    @Test
    fun everyOutcomeKeepsItsLabel() {
        engine.open(FastConfig())
        val labels = mapOf(
            SubmitOutcome.ACCEPTED to "ACCEPTED",
            SubmitOutcome.DROPPED_QUEUE_FULL to "E_QUEUE_FULL",
            SubmitOutcome.PAUSED to "E_PAUSED",
            SubmitOutcome.CLOSED to "E_CLOSED",
            SubmitOutcome.SKIPPED to "AUTRE",
            SubmitOutcome.UNKNOWN_SOURCE to "AUTRE",
            SubmitOutcome.UNKNOWN to "AUTRE",
        )
        for (o in SubmitOutcome.entries) {
            port.outcome = { o }
            val code = submit()
            assertEquals("$o", labels[o], FastCodes.name(code))
            // 0 veut dire « prise » pour la caméra : une seule issue y a droit.
            assertEquals("$o", o == SubmitOutcome.ACCEPTED, code == 0)
        }
        assertEquals(mapOf("ACCEPTED" to 1L, "E_QUEUE_FULL" to 1L, "E_PAUSED" to 1L, "E_CLOSED" to 1L, "AUTRE" to 3L), engine.codeCounts())
        assertTrue(engine.lastSubmitNs.get() >= 0)
    }

    @Test
    fun sdkErrorsBecomeCodesOnTheImageThread() {
        assertEquals(NativeCore.E_CLOSED, submit())
        engine.open(FastConfig())
        for ((status, label) in listOf(
            VqStatus.E_INVALID_ARGUMENT to "E_INVALID_ARGUMENT",
            VqStatus.E_BUFFER_TOO_SMALL to "E_BUFFER_TOO_SMALL",
            VqStatus.E_INTERNAL to "E_INTERNAL",
        )) {
            port.outcome = { throw VorqaluxException(status, "refus") }
            assertEquals(label, FastCodes.name(submit()))
        }
        // Pas de pixel que le SDK ne connaît pas : refusé avant lui.
        val before = port.infos.size
        assertEquals(NativeCore.E_INVALID_ARGUMENT, submit(pixelStride = 2))
        assertEquals(before, port.infos.size)
    }

    // ------------------------------------------------------------------ ouverture

    @Test
    fun anUnknownFreeSpaceRefusesNoFile() {
        assertEquals(Long.MAX_VALUE, FastConfig.sdkBudget(null))
        assertEquals(5_000L, FastConfig.sdkBudget(5_000L))
        // Place nulle : le SDK exige un budget positif ; 1 octet refuse tout fichier, comme 0.
        assertEquals(1L, FastConfig.sdkBudget(0L))
        assertTrue(ReceiveConsent.neededBytes(0) > 1L)
        engine.open(FastConfig(diskBudgetBytes = null))
        assertEquals(Long.MAX_VALUE, config!!.diskBudgetBytes)
    }

    @Test
    fun theConsentStaysManualAndTheOtherSettingsAreUnchanged() {
        val c = FastConfig(frontThreads = 4, diskBudgetBytes = 9L)
        engine.open(c)
        val sdk = config!!
        assertNull(sdk.expectedSha256)
        assertFalse(sdk.askBeforeResume)
        assertEquals(0L, sdk.maxFileSizeBytes)
        val advanced = Json.parseToJsonElement(sdk.advancedJson!!).jsonObject
        assertEquals(c.toJsonObject() - setOf("accept", "disk_budget_bytes"), advanced.toMap())
        assertThrows(IllegalArgumentException::class.java) { FastConfig(accept = FastConfig.ACCEPT_FIRST).toSdkConfig() }
        assertThrows(IllegalArgumentException::class.java) { FastConfig(expectSha256 = "a".repeat(64)).toSdkConfig() }
    }

    // ------------------------------------------------------------------ fermeture

    @Test
    fun theStoreIsClosedEvenWhenTheTraceFails() {
        engine.open(FastConfig())
        engine.startTrace(File(engine.storeDir, "t.jsonl"))
        assertEquals("aucune borne nouvelle", Long.MAX_VALUE, port.traceBytes)
        port.traceError = VorqaluxException(VqStatus.E_IO, "[IO] trace : disque plein")
        val e = assertThrows(VorqaluxException::class.java) { engine.stopTraceAndClose() }
        assertEquals(VqStatus.E_IO, e.code)
        assertEquals(1, port.closed)
        assertFalse(engine.isOpen)
        // Rien à refermer, et une nouvelle ouverture est possible.
        engine.stopTraceAndClose()
        assertEquals(1, port.closed)
        port.traceError = null
        engine.open(FastConfig())
        assertTrue(engine.isOpen)
    }

    @Test
    fun aTraceThatStoppedEarlierIsNotReportedOnClosing() {
        engine.open(FastConfig())
        port.traceActive = false
        port.traceError = VorqaluxException(VqStatus.E_IO, "[IO] trace : disque plein")
        engine.stopTraceAndClose()
        assertEquals(1, port.closed)
        assertTrue(log.any { it.contains("[IO] trace : disque plein") && !it.contains("(code") })
    }

    /** Erreur interne : le SDK ferme le récepteur, tout appel lève ensuite E_CLOSED. */
    @Test
    fun aLostSessionShowsTheProblemScreenAndCanBeReopened() {
        engine.open(FastConfig())
        engine.startTrace(File(engine.storeDir, "t.jsonl"))
        val question = AcceptQuestion(FastManifest(manifestId = "a", safeName = "a.bin", fileSize = 1, chunkCount = 1, fileSha256 = "00"), ReceiveConsent.Decision.ASK, -1L)
        val capture = FastUiState(phase = FastPhase.CAPTURE, simple = true, permissionGranted = true, question = question)
        fun stage(u: FastUiState) = SimpleReceive.stage(
            u.phase, u.permissionGranted, false, true, true, false, false, "RECEIVING", true, u.question != null, false, null,
            acceptFailed = u.acceptError != null || u.sessionLost,
        )
        assertEquals(SimpleRxStage.QUESTION, stage(capture))
        port.lost = VorqaluxException(VqStatus.E_CLOSED, "[CLOSED] récepteur fermé après une erreur interne")
        port.traceError = port.lost
        val e = assertThrows(VorqaluxException::class.java) { engine.snapshot() }
        val after = capture.afterSnapshotFailure(e)
        assertEquals("étape avec « Réessayer »", SimpleRxStage.FAILED, stage(after))
        assertNull(after.question)
        assertEquals(NativeError.from(e).userText(), after.error)
        // Dit une fois ; ni pour une autre erreur, ni hors de la réception, ni pour une fermeture voulue.
        assertSame(after, after.afterSnapshotFailure(e))
        assertTrue(capture.afterSnapshotFailure(VorqaluxException(VqStatus.E_INTERNAL, "[INTERNAL] arrêt")).sessionLost)
        for (other in listOf(VqStatus.E_INVALID_HANDLE, VqStatus.E_IO)) assertSame(capture, capture.afterSnapshotFailure(VorqaluxException(other, "")))
        assertSame(capture, capture.afterSnapshotFailure(IllegalStateException("json")))
        val done = capture.copy(phase = FastPhase.DONE)
        assertSame(done, done.afterSnapshotFailure(e))
        // « Réessayer » : fermeture sans seconde erreur, magasin rendu, nouvelle session.
        engine.stopTraceAndClose()
        assertEquals(1, port.closed)
        port.lost = null
        port.traceError = null
        engine.open(FastConfig())
        assertEquals("RECEIVING", engine.snapshot()!!.state)
    }

    // ------------------------------------------------------------------ accord, erreurs, appareil

    @Test
    fun theManifestIdentifierBecomesThirtyTwoBytes() {
        val hex = "00ff10" + "ab".repeat(29)
        engine.open(FastConfig())
        engine.confirm(hex)
        assertArrayEquals(byteArrayOf(0, -1, 16) + ByteArray(29) { 0xAB.toByte() }, port.confirmed)
        for (bad in listOf("", "ab", "g".repeat(64), "-1" + "0".repeat(62), "0".repeat(65), "\uFF11".repeat(64))) {
            val e = assertThrows(bad, VorqaluxException::class.java) { engine.confirm(bad) }
            assertEquals(bad, VqStatus.E_INVALID_ARGUMENT, e.code)
        }
        engine.close()
        val e = assertThrows(VorqaluxException::class.java) { engine.confirm(hex) }
        assertEquals("NO_ACTIVE_SESSION", NativeError.from(e).code)
    }

    /** Même code et même texte montré que pour l'exception de l'ancien pont. */
    @Test
    fun messagesShownAreThoseOfTheFormerBridge() {
        for ((status, code) in listOf(
            VqStatus.E_INSUFFICIENT_STORAGE to "INSUFFICIENT_STORAGE",
            VqStatus.E_FILE_TOO_LARGE to "FILE_TOO_LARGE",
            VqStatus.E_UNKNOWN_SESSION to "UNKNOWN_MANIFEST",
            VqStatus.E_TAG_COLLISION to "TAG_COLLISION",
            VqStatus.E_NOT_COMPLETE to "NOT_COMPLETE",
            VqStatus.E_FINAL_HASH_MISMATCH to "FINAL_HASH_MISMATCH",
            VqStatus.E_STORE_IN_USE to "STORE_IN_USE",
            VqStatus.E_IO to "IO",
            VqStatus.E_CLOSED to "CLOSED",
            VqStatus.E_INVALID_HANDLE to "INVALID_HANDLE",
            VqStatus.E_OUT_OF_MEMORY to "OUT_OF_MEMORY",
            VqStatus.E_CORRUPT to "CORRUPT",
        )) {
            val text = "[$code] détail (12 octets)"
            val sdk = VorqaluxException(status, text)
            assertEquals(text, sdkText(sdk))
            val old = NativeError.from(IllegalStateException(text))
            assertEquals(old, NativeError.from(sdk))
            assertEquals(old.userText(), NativeError.from(sdk).userText())
        }
        // Le code du SDK passe avant le texte.
        assertEquals("IO", NativeError.from(VorqaluxException(VqStatus.E_IO, "sans crochets")).code)
        assertEquals("sans crochets", sdkText(VorqaluxException(-999, "sans crochets")))
        assertEquals("autre", sdkText(RuntimeException("autre")))
    }

    @Test
    fun theDeviceStateKeepsTheSameFilters() {
        engine.open(FastConfig())
        engine.setDeviceState(DeviceState(thermalStatus = 9, thermalHeadroom = Double.NaN, plugged = -1, charging = false))
        val none = port.device!!
        assertNull(none.thermalStatus)
        assertNull(none.thermalHeadroom)
        assertNull(none.plugged)
        assertEquals(false, none.charging)
        engine.setDeviceState(DeviceState(2, 0.61, -850_000, 4_050, 312, 80, true, 2))
        val d = port.device!!
        assertEquals(
            listOf<Any?>(2, 0.61, -850_000L, 4_050L, 312L, 80L, true, 2),
            listOf(d.thermalStatus, d.thermalHeadroom, d.batteryCurrentUa, d.batteryVoltageMv, d.batteryTemperatureDc, d.batteryLevelPct, d.charging, d.plugged),
        )
    }

    @Test
    fun aPreparedFileIsShownUnderTheSameFields() {
        val o = TxReport.prepared(100_000, 1, ByteArray(32) { it.toByte() })
        assertEquals(100_000L, TxReport.long(o, "file_size"))
        assertEquals(1L, TxReport.long(o, "chunk_count"))
        assertTrue(TxReport.string(o, "file_sha256")!!.startsWith("000102030405"))
        // Nom : celui du fichier copié, que l'écran connaît déjà.
        assertNull(TxReport.string(o, "file_name"))
    }
}
