package com.vorqalux.sdk

import com.vorqalux.sdk.internal.RxNative
import com.vorqalux.sdk.internal.TxNative
import java.lang.reflect.Modifier
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.security.MessageDigest
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicReference
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test

/**
 * Essai JVM du SDK au-dessus des VRAIES bibliothèques natives (JNI, ABI 3) : bibliothèques de
 * la machine hôte (`vorqalux_rx`, `vorqalux_tx`) dans le dossier donné par la propriété
 * [Vorqalux.NATIVE_DIR_PROPERTY] (variable d'environnement `VQ_SDK_NATIVE_DIR` de Gradle) ; sans
 * elle, essais ignorés. Émission et réception dans le même processus, caméra identité : une image
 * par état montré (SIMULATION de la chaîne logicielle, ni écran ni optique).
 */
class SdkJvmTest {
    private val settings =
        """{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,"initial_counter":4294967200}"""

    @Before
    fun needsNativeLibraries() {
        val dir = System.getProperty(Vorqalux.NATIVE_DIR_PROPERTY)
        assumeTrue("bibliothèques natives absentes (VQ_SDK_NATIVE_DIR)", !dir.isNullOrEmpty())
    }

    private fun data(size: Int): ByteArray {
        var s = 0x5EED_5D4BL
        return ByteArray(size) {
            s = s xor (s shl 13)
            s = s xor (s ushr 7)
            s = s xor (s shl 17)
            (s ushr 24).toByte()
        }
    }

    private fun sha256(b: ByteArray): ByteArray = MessageDigest.getInstance("SHA-256").digest(b)

    @Test
    fun librariesAnnounceTheExperimentalAbi() {
        assertTrue(Vorqalux.receiverInfoJson().contains("\"library\":\"vorqalux_rx\""))
        assertTrue(Vorqalux.receiverInfoJson().contains("\"experimental\":true"))
        assertTrue(Vorqalux.senderInfoJson().contains("\"library\":\"vorqalux_tx\""))
        // ABI 3.1 : identité du profil (FF1, révision H, bandeau 0xF1 = 241) à côté de profiles.
        for (info in listOf(Vorqalux.receiverInfoJson(), Vorqalux.senderInfoJson())) {
            assertTrue(info, info.contains("\"profiles\":[\"FF1\"]"))
            val details = info.substringAfter("\"profile_details\":[{", "").substringBefore("}")
            for (field in listOf("\"id\":\"FF1\"", "\"revision\":\"H\"", "\"banner_version\":241")) {
                assertTrue(info, details.contains(field))
            }
        }
    }

    @Test
    fun sendAndReceiveAFileThroughTheSdk() {
        val source = data(100_000)
        val store = Files.createTempDirectory("vq-sdk-jvm-").toFile()
        VorqaluxSender.setClockAnchor(System.nanoTime())
        val tx = VorqaluxSender.create()
        val prepared = tx.prepareBytes("source.bin", source)
        assertEquals(100_000L, prepared.fileSize)
        assertArrayEquals(sha256(source), prepared.fileSha256)
        val info = tx.start(settings, VorqaluxSender.Surface(1280, 800, 120.0).apply { label = "essai JVM" })
        assertEquals(1280, info.frameWidth)
        assertEquals(6, info.hold)
        assertTrue(tx.startJson().startsWith("{"))
        val rx = VorqaluxReceiver.open(
            store,
            VorqaluxReceiver.Config(1L shl 30).apply { advancedJson = """{"input_queue": 4096, "degrade": false}""" },
        )
        val size = info.frameWidth * info.frameHeight
        var pending = ByteBuffer.allocateDirect(size)
        var shown = ByteBuffer.allocateDirect(size)
        var staged = false
        var t = 1_000_000_000L
        var states = 0
        var offer: VorqaluxReceiver.Offer? = null
        while (states < 400) {
            if (!staged) {
                assertEquals(VorqaluxSender.StageOutcome.STAGED, tx.stage(pending, VorqaluxSender.BufferFormat.Y8, 60_000))
                staged = tx.commit()
            }
            if (tx.onVsync(t) == VorqaluxSender.VsyncAction.SHOW) {
                val x = shown
                shown = pending
                pending = x
                staged = false
                states++
                assertEquals(VorqaluxReceiver.SubmitOutcome.ACCEPTED, rx.submitFrame(shown, info.frameWidth, info.frameHeight, info.frameWidth, t, states.toLong()))
                // Cadence de l'essai : chaque image est traitée avant la suivante.
                var waits = 0
                while (waits++ < 30_000) {
                    val p = rx.progress()
                    if (p.framesProcessed >= p.framesAccepted) break
                    Thread.sleep(2)
                }
                if (offer == null) {
                    offer = rx.pendingOffer()?.also {
                        assertEquals("source.bin", it.name)
                        assertEquals(100_000L, it.fileSize)
                        assertArrayEquals(prepared.sessionId, it.sessionId)
                        rx.confirm(it.sessionId)
                        assertTrue(rx.snapshotJson().startsWith("{"))
                    }
                }
                val p = rx.progress()
                if (p.hasSession && p.verifiedBytes == p.fileSize && p.fileSize > 0) break
            }
            t += 8_333_333L
        }
        assertNotNull("offre vue", offer)
        tx.halt()
        assertEquals(VorqaluxSender.StageOutcome.STOPPED, tx.stage(pending))
        assertTrue(tx.finishJson("fin de l'essai").contains("\"states_shown\":$states"))
        tx.close()
        val r = rx.complete()
        assertTrue("statut ${r.status}", r.passed)
        assertArrayEquals(sha256(source), r.sha256)
        val file = rx.finalFile()
        assertNotNull(file)
        assertArrayEquals(source, file!!.readBytes())
        assertTrue(rx.resultJson().contains("\"status\":\"PASS\""))
        rx.close()
        val hex = prepared.sessionId.joinToString("") { "%02x".format(it) }
        assertTrue(VorqaluxReceiver.sessionsJson(store).contains(hex))
        VorqaluxReceiver.deleteSession(store, prepared.sessionId)
        assertFalse(VorqaluxReceiver.sessionsJson(store).contains(hex))
        store.deleteRecursively()
    }

    /**
     * Relecture MIG-10, B1 : un tampon en lecture seule (vue `asReadOnlyBuffer`, fichier projeté
     * en lecture) est refusé proprement par le SDK ET par la fonction native, sans écriture ni
     * plantage de la JVM ; un tampon non direct est refusé.
     */
    @Test
    fun readOnlyOrHeapBuffersAreNeverWritten() {
        val tx = VorqaluxSender.create()
        val src = Files.createTempFile("vq-sdk-src-", ".bin").toFile()
        src.writeBytes(data(20_000))
        assertEquals(20_000L, tx.prepareFile(src).fileSize)
        tx.prepareProgress().let { assertEquals(20_000L to 20_000L, it.readBytes to it.totalBytes) }
        val info = tx.start(settings, VorqaluxSender.Surface(1280, 800, 120.0))
        val size = info.frameWidth * info.frameHeight
        val backing = ByteBuffer.allocateDirect(size)
        for (i in 0 until size) backing.put(i, 0x5A)
        val readOnly = backing.asReadOnlyBuffer()
        val file = Files.createTempFile("vq-sdk-ro-", ".bin").toFile()
        RandomAccessFile(file, "rw").use { it.setLength(size.toLong()) }
        val mapped = FileChannel.open(file.toPath()).use { it.map(FileChannel.MapMode.READ_ONLY, 0, size.toLong()) }
        for (buf in listOf(readOnly, mapped, ByteBuffer.allocate(size))) {
            try {
                tx.stage(buf, VorqaluxSender.BufferFormat.Y8, 60_000)
                fail("tampon refusé attendu")
            } catch (e: VorqaluxException) {
                assertEquals(VqStatus.E_INVALID_ARGUMENT, e.code)
            }
        }
        // La fonction native refuse aussi d'elle-même (contrôle isReadOnly côté JNI).
        assertEquals(VqStatus.E_INVALID_ARGUMENT, TxNative.nativeStage(tx.handleForTests(), readOnly, 1, 60_000))
        assertEquals(VqStatus.E_INVALID_ARGUMENT, TxNative.nativeStage(tx.handleForTests(), mapped, 1, 60_000))
        for (i in 0 until size) assertEquals("octet $i écrit", 0x5A.toByte(), backing.get(i))
        // Un tampon inscriptible reçoit l'état.
        assertEquals(VorqaluxSender.StageOutcome.STAGED, tx.stage(backing, VorqaluxSender.BufferFormat.Y8, 60_000))
        tx.halt()
        tx.close()
        file.delete()
        src.delete()
    }

    @Test
    fun errorsBecomeExceptionsWithStableCodes() {
        val store = Files.createTempDirectory("vq-sdk-jvm-err-").toFile()
        // Budget disque obligatoire.
        try {
            VorqaluxReceiver.open(store, VorqaluxReceiver.Config(diskBudgetBytes = 0))
            fail("budget nul accepté")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_INVALID_CONFIG, e.code)
        }
        // Clé réservée au consentement dans la configuration avancée.
        try {
            VorqaluxReceiver.open(store, VorqaluxReceiver.Config(1L shl 20).apply { advancedJson = """{"accept":"first"}""" })
            fail("consentement contourné")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_INVALID_CONFIG, e.code)
        }
        val rx = VorqaluxReceiver.open(store, VorqaluxReceiver.Config(1L shl 20))
        assertNull(rx.pendingOffer())
        // Un seul récepteur par magasin ; pas de suppression de session dans un magasin ouvert.
        try {
            VorqaluxReceiver.open(store, VorqaluxReceiver.Config(1L shl 20))
            fail("magasin ouvert deux fois")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_STORE_IN_USE, e.code)
        }
        // Pause : image refusée, comptée ; reprise.
        val plane = ByteBuffer.allocateDirect(100)
        rx.pause()
        assertEquals(VorqaluxReceiver.SubmitOutcome.PAUSED, rx.submitFrame(plane, 10, 10, 10))
        rx.resume()
        try {
            rx.confirm(ByteArray(32) { 3 })
            fail("session inconnue confirmée")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_UNKNOWN_SESSION, e.code)
        }
        // Plan non direct : refus.
        try {
            rx.submitFrame(ByteBuffer.allocate(100), 10, 10, 10)
            fail("tampon non direct accepté")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_INVALID_ARGUMENT, e.code)
        }
        rx.close()
        rx.close() // idempotente
        // Fil caméra : après fermeture, issue CLOSED plutôt qu'une exception.
        assertEquals(VorqaluxReceiver.SubmitOutcome.CLOSED, rx.submitFrame(plane, 10, 10, 10))
        try {
            rx.progress()
            fail("poignée fermée employée")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_INVALID_HANDLE, e.code)
        }
        val tx = VorqaluxSender.create()
        try {
            tx.start(settings, VorqaluxSender.Surface(1280, 800, 120.0))
            fail("démarrage sans préparation")
        } catch (e: VorqaluxException) {
            assertEquals(VqStatus.E_INVALID_STATE, e.code)
        }
        assertFalse(VorqaluxSender.preview(settings, VorqaluxSender.Surface(50, 50, 60.0)).contains("\"ok\":true"))
        tx.cancel()
        tx.close()
        tx.halt() // jamais d'exception, même fermé
        store.deleteRecursively()
        // Codes : nom de la table, valeur inconnue d'une bibliothèque plus récente nommée INCONNU.
        assertEquals("E_INVALID_STATE", VqStatus.name(VqStatus.E_INVALID_STATE))
        assertEquals("INCONNU", VqStatus.name(-999))
        assertTrue(VorqaluxException(-999, "essai").message!!.contains("INCONNU"))
        assertEquals(33, VqStatus.all().size)
    }

    /** États et issues du SDK : mêmes noms et mêmes valeurs que les macros de `vorqalux.h`. */
    @Test
    fun statesAndResultsMatchTheHeader() {
        val header = File("../../../crates/capi/include/vorqalux.h").readText()
        fun macros(prefix: String) = Regex("#define $prefix(\\w+)\\s+(\\d+)").findAll(header)
            .associate { it.groupValues[1] to it.groupValues[2].toLong() }
        val states = macros("VQRX_STATE_")
        assertEquals(VorqaluxReceiver.State.entries.map { it.name }.toSet(), states.keys)
        for ((name, code) in states) assertEquals(name, VorqaluxReceiver.state(code).name)
        val results = macros("VQRX_RESULT_")
        assertEquals(VorqaluxReceiver.Status.entries.map { it.name }.toSet(), results.keys)
        for ((name, code) in results) assertEquals(name, VorqaluxReceiver.status(code).name)
        assertEquals(VorqaluxReceiver.State.UNKNOWN, VorqaluxReceiver.state(99))
        assertEquals(VorqaluxReceiver.Status.UNKNOWN, VorqaluxReceiver.status(-1))
    }

    /**
     * Relecture MIG-10, C7 : [VorqaluxSender.halt] ne lève jamais, même lancé depuis un autre fil
     * pendant [VorqaluxSender.close] (et après).
     */
    @Test
    fun haltNeverThrowsEvenAgainstClose() {
        repeat(50) {
            val tx = VorqaluxSender.create()
            tx.prepareBytes("halt.bin", data(4_000))
            val go = CountDownLatch(1)
            val error = AtomicReference<Throwable?>(null)
            val halter = Thread {
                go.await()
                try {
                    repeat(2_000) { tx.halt() }
                } catch (t: Throwable) {
                    error.set(t)
                }
            }
            halter.start()
            go.countDown()
            tx.close()
            halter.join()
            assertNull("halt a levé : ${error.get()}", error.get())
        }
    }

    /**
     * Une bibliothèque d'une mineure plus ancienne que celle demandée est refusée au chargement, avant
     * tout autre appel. Faute de garder une ancienne bibliothèque dans le dépôt, l'essai demande une
     * mineure de plus que celle des bibliothèques présentes, par le contrôle que fait le chargement.
     */
    @Test
    fun anOlderLibraryIsRefused() {
        Vorqalux.receiverInfoJson()
        Vorqalux.senderInfoJson()
        assertEquals(5, Vorqalux.ABI_MINOR)
        val next = (RxNative.nativeAbiVersion() and 0xFFFF) + 1
        for (check in listOf<(Int) -> Unit>(Vorqalux::requireRxAbi, Vorqalux::requireTxAbi)) {
            check(Vorqalux.ABI_MINOR)
            try {
                check(next)
                fail("bibliothèque plus ancienne acceptée")
            } catch (e: VorqaluxException) {
                assertEquals(VqStatus.E_ABI_MISMATCH, e.code)
                assertTrue(e.message!!, e.message!!.contains("demandé 3.$next au moins"))
            }
        }
    }

    /**
     * Relecture MIG-10, C2 : chaque fonction native est employée par ces essais. La liste dit
     * lesquelles ; la réflexion vérifie qu'elle est EXACTEMENT celle des fonctions déclarées (une
     * fonction ajoutée sans essai fait échouer ce test). Les fonctions non atteintes par le SDK
     * public (version d'ABI) sont appelées ici.
     */
    @Test
    fun everyNativeFunctionIsExercised() {
        Vorqalux.receiverInfoJson()
        Vorqalux.senderInfoJson()
        // Majeure attendue, mineure au moins celle que demande le SDK (la 3.5, qui porte la
        // reprise automatique, ResumeJvmTest) ; une demande plus ancienne reste acceptée.
        for (v in listOf(RxNative.nativeAbiVersion(), TxNative.nativeAbiVersion())) {
            assertEquals(Vorqalux.ABI_MAJOR, v ushr 16)
            assertTrue((v and 0xFFFF) >= Vorqalux.ABI_MINOR)
        }
        assertEquals(VqStatus.OK, RxNative.nativeCheckAbi(Vorqalux.ABI_MAJOR, 0))
        assertEquals(VqStatus.OK, TxNative.nativeCheckAbi(Vorqalux.ABI_MAJOR, 0))
        assertEquals(VqStatus.E_ABI_MISMATCH, RxNative.nativeCheckAbi(Vorqalux.ABI_MAJOR + 1, 0))
        assertEquals(VqStatus.E_ABI_MISMATCH, RxNative.nativeLastStatus())
        assertNotNull(RxNative.nativeLastError())
        assertEquals(VqStatus.E_ABI_MISMATCH, TxNative.nativeCheckAbi(2, 0))
        assertEquals(VqStatus.E_ABI_MISMATCH, TxNative.nativeLastStatus())
        assertNotNull(TxNative.nativeLastError())
        val rx = setOf(
            "nativeAbiVersion", "nativeCheckAbi", "nativeLastStatus", "nativeLastError",
            "nativeEngineInfoJson", "nativeOpen", "nativeDestroy", "nativeSubmitFrame",
            "nativePendingOffer", "nativeConfirm", "nativeProgress", "nativeSnapshotJson",
            "nativePause", "nativeResume", "nativeFinalize", "nativeResultJson", "nativeFinalPath",
            "nativeSessionsJson", "nativeDeleteSession", "nativeClassifyDelivered",
            "nativeDeclareSource", "nativeSubmitSourceFrame", "nativeStopSource",
            "nativeSetDeviceState", "nativeStartTrace", "nativeStopTrace",
        )
        val tx = setOf(
            "nativeAbiVersion", "nativeCheckAbi", "nativeLastStatus", "nativeLastError",
            "nativeEngineInfoJson", "nativeSetClockAnchor", "nativeCreate", "nativeDestroy",
            "nativePrepareFile", "nativePrepareBytes", "nativePrepareProgress", "nativeCancel",
            "nativePreviewJson", "nativeStart", "nativeStartJson", "nativeStage", "nativeCommit",
            "nativeOnVsync", "nativeHalt", "nativeFinishJson",
        )
        fun natives(c: Class<*>) = c.declaredMethods.filter { Modifier.isNative(it.modifiers) }.map { it.name }.toSet()
        assertEquals(rx, natives(RxNative::class.java))
        assertEquals(tx, natives(TxNative::class.java))
    }
}
