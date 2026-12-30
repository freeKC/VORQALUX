package com.vorqalux.sdk

import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files
import org.junit.After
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
 * Reprise d'un contenu déjà accepté (ABI 3.5, décision D7) sur les vraies bibliothèques de la machine
 * hôte : sans question par défaut, avec [VorqaluxReceiver.Config.askBeforeResume] si l'application le
 * veut ; un contenu jamais accepté est toujours demandé. Récepteur fermé puis rouvert sur le même
 * magasin, dans la même JVM ; le changement de processus est essayé en C (`exemple_c.rs`). SIMULATION
 * de la chaîne logicielle ([SimulatedScreen]).
 */
class ResumeJvmTest {
    private val store = Files.createTempDirectory("vq-sdk-reprise-").toFile()
    private val source = ByteArray(60_000).also { java.util.Random(35).nextBytes(it) }

    @Before
    fun needsNativeLibraries() {
        val dir = System.getProperty(Vorqalux.NATIVE_DIR_PROPERTY)
        assumeTrue("bibliothèques natives absentes (VQ_SDK_NATIVE_DIR)", !dir.isNullOrEmpty())
    }

    @After
    fun clean() {
        store.deleteRecursively()
    }

    private fun <T> receiver(ask: Boolean = false, sha: ByteArray? = null, dir: File = store, block: (VorqaluxReceiver) -> T): T {
        val config = VorqaluxReceiver.Config(1L shl 30).apply {
            expectedSha256 = sha
            advancedJson = """{"input_queue": 4096, "degrade": false}"""
            askBeforeResume = ask
        }
        return VorqaluxReceiver.open(dir, config).use(block)
    }

    /** Soumet les images une à une, chacune traitée avant la suivante, jusqu'à ce que [until] soit vrai. */
    private fun feed(rx: VorqaluxReceiver, images: List<ByteBuffer>, until: (VorqaluxReceiver.Progress) -> Boolean): Boolean {
        for (image in images) {
            val sent = rx.submitFrame(image, SimulatedScreen.WIDTH, SimulatedScreen.HEIGHT, SimulatedScreen.WIDTH)
            assertEquals(VorqaluxReceiver.SubmitOutcome.ACCEPTED, sent)
            var p = rx.progress()
            var waits = 0
            while (p.framesProcessed < p.framesAccepted && waits++ < 30_000) {
                Thread.sleep(2)
                p = rx.progress()
            }
            if (until(p)) return true
        }
        return false
    }

    /** Accepte le contenu, en reçoit une partie, ferme. Rend le nombre d'images données. */
    private fun interrupt(images: List<ByteBuffer>): Int = receiver { rx ->
        var agreed = false
        var n = 0
        val partial = feed(rx, images) { p ->
            n++
            if (!agreed) {
                rx.pendingOffer()?.let {
                    assertFalse("contenu nouveau", it.resumable)
                    rx.confirm(it.sessionId)
                    agreed = true
                }
                false
            } else {
                p.symbolsUseful > 0
            }
        }
        assertTrue(partial && rx.progress().chunksVerified == 0)
        n
    }

    @Test
    fun anAcceptedContentResumesWithoutAQuestion() {
        val images = SimulatedScreen.states(source, 60)
        val n = interrupt(images)
        receiver { rx ->
            var named = false
            val done = feed(rx, images.drop(n)) { p ->
                assertNull("aucune question", rx.pendingOffer())
                if (p.hasSession && !named) {
                    // Sans offre, le nom et la taille se lisent là où la documentation le dit.
                    assertEquals(source.size.toLong(), p.fileSize)
                    val manifest = rx.snapshotJson().substringAfter("\"manifest\":{").substringBefore("}")
                    assertTrue(manifest, manifest.contains("\"safe_name\":\"source.bin\""))
                    named = true
                }
                p.state == VorqaluxReceiver.State.COMPLETE
            }
            assertTrue(done && named)
            assertTrue(rx.complete().passed)
            assertArrayEquals(source, rx.finalFile()!!.readBytes())
        }
        // Déjà publié : revient reçu, sans question ; session supprimée : demandé de nouveau.
        val id = receiver { rx ->
            assertTrue(feed(rx, images) { it.state == VorqaluxReceiver.State.COMPLETE })
            assertNull(rx.pendingOffer())
            rx.complete().also { assertTrue(it.passed) }.sessionId
        }
        VorqaluxReceiver.deleteSession(store, id)
        receiver { rx -> assertTrue(feed(rx, images) { rx.pendingOffer()?.resumable == false }) }
    }

    /** Relecture du 2026-12-30, constat 5 : l'exemple de la documentation, joué deux fois sur le même contenu. */
    @Test
    fun theDocumentedExampleAsksAgainOnceTheFileIsStoredAway() {
        val images = SimulatedScreen.states(source, 60)
        repeat(2) { round ->
            var k = 0
            var questions = 0
            var files = 0
            receive(
                store,
                nextImage = {
                    Thread.sleep(15)
                    val image = images[k % images.size].duplicate()
                    if (k++ < 600) CameraImage(image, SimulatedScreen.WIDTH, SimulatedScreen.HEIGHT, SimulatedScreen.WIDTH, k * 50_000_000L) else null
                },
                accept = { questions++; true },
                receiving = {},
                received = { file, _ -> assertArrayEquals(source, file.readBytes()); files++ },
            )
            assertEquals("tour $round", 1 to 1, questions to files)
        }
    }

    /** Constats 1 et 3 : après un contenu fini, un autre, déjà accepté, attend l'accord ; le résultat est le premier. */
    @Test
    fun anotherAcceptedContentWaitsAfterAFinishedOne() {
        val images = SimulatedScreen.states(source, 60)
        interrupt(images)
        val first = ByteArray(5_000) { (it * 31 % 251).toByte() }
        receiver { rx ->
            val shown = SimulatedScreen.states(first, 20)
            assertTrue(feed(rx, shown) { rx.pendingOffer() != null })
            rx.confirm(rx.pendingOffer()!!.sessionId)
            assertTrue(feed(rx, shown) { it.state == VorqaluxReceiver.State.COMPLETE })
            assertTrue(feed(rx, images) { rx.pendingOffer()?.resumable == true })
            feed(rx, images) { false }
            assertEquals(VorqaluxReceiver.State.AWAIT_CONFIRMATION, rx.progress().state)
            assertTrue(rx.progress().allVerified)
            val offer = rx.pendingOffer()!!
            assertTrue(rx.complete().passed)
            assertArrayEquals(first, rx.finalFile()!!.readBytes())
            // Après la finalisation, un accord serait sans effet : refusé.
            try {
                rx.confirm(offer.sessionId)
                fail("accord admis après complete()")
            } catch (e: VorqaluxException) {
                assertEquals(VqStatus.E_INVALID_STATE, e.code)
            }
        }
    }

    /**
     * Second tour, constat 2 (K3) : question sur un contenu nouveau à l'écran, un contenu publié hier est revu.
     * Rien ne démarre : `allVerified` reste faux, `complete()` n'a rien à rendre.
     */
    @Test
    fun aPublishedContentDoesNotAnswerForAnother() {
        val images = SimulatedScreen.states(source, 60)
        interrupt(images)
        receiver { rx -> assertTrue(feed(rx, images) { it.allVerified } && rx.complete().passed) }
        val other = SimulatedScreen.states(ByteArray(5_000) { 7 }, 20)
        receiver { rx ->
            assertTrue(feed(rx, other) { rx.pendingOffer()?.resumable == false })
            assertFalse(feed(rx, images) { it.allVerified || it.hasSession })
            assertEquals(true, rx.pendingOffer()?.resumable)
            // Accepté, il est rendu, même si l'autre contenu repasse aussitôt.
            rx.confirm(rx.pendingOffer()!!.sessionId)
            feed(rx, other.take(4)) { false }
            assertTrue(rx.progress().allVerified)
            assertTrue(rx.complete().passed)
        }
    }

    @Test
    fun theApplicationCanAskAgain() {
        val images = SimulatedScreen.states(source, 60)
        val n = interrupt(images)
        receiver(ask = true) { rx ->
            feed(rx, images.drop(n)) { rx.pendingOffer() != null }
            val offer = rx.pendingOffer()
            assertNotNull("offre attendue", offer)
            assertTrue(offer!!.resumable)
            assertFalse("rien ne reprend avant l'accord", rx.progress().hasSession)
            rx.confirm(offer.sessionId)
            assertTrue(feed(rx, images) { it.state == VorqaluxReceiver.State.COMPLETE })
            assertTrue(rx.complete().passed)
        }
    }

    @Test
    fun aNewOrChangedContentIsAlwaysAsked() {
        val images = SimulatedScreen.states(source, 60)
        interrupt(images)
        val changed = source.copyOf().also { it[30_000] = (it[30_000] + 1).toByte() }
        for (other in listOf(SimulatedScreen.states(changed, 20), SimulatedScreen.states(source, 20, name = "autre.bin"))) {
            receiver { rx ->
                assertTrue(feed(rx, other) { rx.pendingOffer() != null })
                assertFalse(rx.pendingOffer()!!.resumable)
                assertFalse(rx.progress().hasSession)
            }
        }
        // Accord donné d'avance pour un AUTRE SHA-256 : la session du magasin ne reprend pas.
        receiver(sha = ByteArray(32) { 7 }) { rx -> assertFalse(feed(rx, images.take(20)) { it.hasSession }) }
    }
}
