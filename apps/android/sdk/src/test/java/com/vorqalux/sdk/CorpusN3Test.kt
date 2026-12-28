package com.vorqalux.sdk

import java.io.DataInputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files
import java.security.DigestInputStream
import java.security.MessageDigest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * Croisement des liaisons (N3), côté SDK Kotlin sur la JVM : le corpus commun, les mêmes images que
 * pour Rust, l'interface C et le module WebAssembly, est reçu par [VorqaluxReceiver] sur la vraie
 * bibliothèque native de la machine hôte, et les empreintes de décodage du bilan sont comparées à la
 * référence figée `crates/capi/testsupport/corpus_n3.txt`.
 *
 * Images : dossier de la propriété `vorqalux.sdk.corpus.dir` (variable `VQ_SDK_CORPUS_DIR` de
 * Gradle), écrit par `cargo run -p vorqalux-capi-rx --example corpus_n3 -- DOSSIER` ; sans lui, essai
 * ignoré, ce que l'étape `sdk_jvm` de tools/ci.sh refuse.
 */
class CorpusN3Test {
    private val fingerprintKeys =
        listOf("states", "blocks_shown", "blocks_decoded", "decode_sha256", "blocks_sha256", "states_sha256")

    private fun hex(b: ByteArray): String = b.joinToString("") { "%02x".format(it) }

    /** Valeur simple (nombre ou texte) de la clé [key] dans l'objet JSON plat [json]. */
    private fun field(json: String, key: String): String =
        Regex("\"$key\":\"?([0-9a-f]+)\"?[,}]").find(json)?.groupValues?.get(1) ?: "absent"

    @Test
    fun theCommonCorpusGivesTheReferenceFingerprints() {
        val native = System.getProperty(Vorqalux.NATIVE_DIR_PROPERTY)
        assumeTrue("bibliothèques natives absentes (VQ_SDK_NATIVE_DIR)", !native.isNullOrEmpty())
        val dir = System.getProperty("vorqalux.sdk.corpus.dir")
        assumeTrue("corpus commun absent (VQ_SDK_CORPUS_DIR)", !dir.isNullOrEmpty())
        val reference = File(System.getProperty("vorqalux.sdk.corpus.reference")!!).readLines()
            .filter { it.isNotEmpty() && !it.startsWith("#") }
            .map { it.substringBefore(' ') to it.substringAfter(' ') }
        val cases = reference.groupBy({ it.first.substringBefore('.') }, { it.first.substringAfter('.') to it.second })
        assertTrue("référence vide", cases.isNotEmpty())
        for ((id, lines) in cases) {
            // `cumul_par_image` : relevé image par image, que seul le module WebAssembly compare.
            val want = lines.toMap() - "cumul_par_image"
            val found = receive(File(dir, "$id.vqframes"))
            println("$id : $found")
            assertEquals("$id : référence, puis SDK Kotlin", want.toSortedMap().toString(), found.toSortedMap().toString())
        }
    }

    /** Reçoit les images de [frames] et rend ce que le SDK en dit, sous les clés de la référence. */
    private fun receive(frames: File): Map<String, String> {
        val store = Files.createTempDirectory("vq-sdk-corpus-").toFile()
        val digest = MessageDigest.getInstance("SHA-256")
        val rx = VorqaluxReceiver.open(
            store,
            VorqaluxReceiver.Config(
                diskBudgetBytes = 1L shl 30,
                advancedJson = """{"input_queue": 4096, "degrade": false, "fingerprint": true}""",
            ),
        )
        var offer: VorqaluxReceiver.Offer? = null
        var images = 0L
        DataInputStream(DigestInputStream(frames.inputStream().buffered(1 shl 20), digest)).use { input ->
            val head = ByteArray(16).also(input::readFully)
            assertEquals("VQFRAMES", String(head, 0, 8, Charsets.US_ASCII))
            val size = ByteBuffer.wrap(head, 8, 8).order(ByteOrder.LITTLE_ENDIAN)
            val w = size.int
            val h = size.int
            val image = ByteArray(w * h)
            val plane = ByteBuffer.allocateDirect(w * h)
            while (true) {
                val n = input.readNBytes(image, 0, image.size)
                if (n == 0) break
                assertEquals("image entière", image.size, n)
                plane.clear()
                plane.put(image).flip()
                assertEquals(
                    VorqaluxReceiver.SubmitOutcome.ACCEPTED,
                    rx.submitFrame(plane, w, h, w, images * 8_333_333L, images),
                )
                images++
                var waits = 0
                while (waits++ < 30_000) {
                    val p = rx.progress()
                    if (p.framesProcessed >= p.framesAccepted) break
                    Thread.sleep(2)
                }
                if (offer == null) offer = rx.pendingOffer()?.also { rx.confirm(it.sessionId) }
            }
        }
        val done = rx.complete()
        assertTrue("statut ${done.status}", done.passed)
        val received = rx.finalFile()!!.readBytes()
        val fingerprint = rx.resultJson().substringAfter("\"fingerprint\":", "").substringBefore('}') + "}"
        rx.close()
        store.deleteRecursively()
        return mapOf(
            "images" to images.toString(),
            "images_sha256" to hex(digest.digest()),
            "nom" to offer!!.name,
            "taille" to received.size.toString(),
            "sha256" to hex(MessageDigest.getInstance("SHA-256").digest(received)),
        ) + fingerprintKeys.associateWith { field(fingerprint, it) }
    }
}
