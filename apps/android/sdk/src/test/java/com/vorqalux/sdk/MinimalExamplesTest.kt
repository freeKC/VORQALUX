package com.vorqalux.sdk

import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

// Exemples minimaux cités par docs/sdk/ (régions ANCHOR, contrôle : tools/check_sdk_docs.py) et
// exécutés par les essais du bas de ce fichier. Ils n'emploient que l'API publique du SDK ; l'écran et
// la caméra sont des fonctions de l'hôte.

// ANCHOR: kotlin_send
/**
 * Émet [file] jusqu'à ce que [nextVsync] rende `null` (arrêt voulu). [nextVsync] attend le
 * rafraîchissement suivant et rend son instant ; [draw] copie l'image à l'écran, sans mise à l'échelle.
 * Une application appelle `stage` sur un autre fil que celui de l'affichage.
 */
fun send(
    file: File,
    surface: VorqaluxSender.Surface,
    nextVsync: () -> Long?,
    draw: (ByteBuffer, VorqaluxSender.FrameLayout) -> Unit,
) {
    VorqaluxSender.create().use { tx ->
        tx.prepareFile(file)
        val frame = tx.start(null, surface) // null : réglages par défaut
        val image = ByteBuffer.allocateDirect(frame.frameWidth * frame.frameHeight) // un octet par pixel
        var ready = false
        while (true) {
            val vsync = nextVsync() ?: break
            if (!ready && tx.stage(image) == VorqaluxSender.StageOutcome.STAGED) ready = tx.commit()
            if (tx.onVsync(vsync) == VorqaluxSender.VsyncAction.SHOW) {
                draw(image, frame)
                ready = false
            }
        }
        tx.halt()
    }
}
// ANCHOR_END: kotlin_send

/** Image de la caméra : plan Y dans un tampon direct, horodatage du capteur en nanosecondes. */
class CameraImage(val luma: ByteBuffer, val width: Int, val height: Int, val rowStride: Int, val timestampNs: Long)

// ANCHOR: kotlin_receive
/**
 * Reçoit un fichier dans [store]. [nextImage] rend l'image suivante de la caméra, ou `null` pour
 * arrêter ; [accept] montre le nom et la taille et demande l'accord ; [receiving] montre la réception en
 * cours, seul signe d'une reprise : [accept] n'est pas appelé pour un contenu déjà accepté ; [received]
 * range ailleurs le fichier vérifié, dont le sens est fichier, texte ou lien.
 */
fun receive(
    store: File,
    nextImage: () -> CameraImage?,
    accept: (VorqaluxReceiver.Offer) -> Boolean,
    receiving: (VorqaluxReceiver.Progress) -> Unit,
    received: (File, DeliveredContent) -> Unit,
) {
    val done = VorqaluxReceiver.open(store, VorqaluxReceiver.Config(diskBudgetBytes = 1L shl 30)).use { rx ->
        while (true) {
            val progress = rx.progress()
            if (progress.hasSession) receiving(progress)
            if (progress.allVerified) break
            val image = nextImage() ?: return
            rx.submitFrame(image.luma, image.width, image.height, image.rowStride, image.timestampNs)
            val offer = if (progress.hasSession) null else rx.pendingOffer()
            if (offer != null) if (accept(offer)) rx.confirm(offer.sessionId) else return // rien n'est écrit avant
        }
        rx.complete().also { if (it.passed) received(rx.finalFile()!!, rx.deliveredContent()!!) }
    }
    // Rangé : sans cela, le même contenu revu serait aussitôt annoncé reçu, sans question.
    if (done.passed) VorqaluxReceiver.deleteSession(store, done.sessionId)
}
// ANCHOR_END: kotlin_receive

// ANCHOR: kotlin_content
/** Ce qu'un écran montre : jamais le texte brut, l'hôte d'un lien avant son adresse. */
fun describe(content: DeliveredContent): String = when (content) {
    is DeliveredContent.Text -> "Texte reçu : ${content.display}" // « Copier » emploie content.text
    is DeliveredContent.Link -> "Lien reçu\n${content.host}\n${content.url}"
    else -> "Fichier reçu" // DeliveredContent.File, ou un genre ajouté par une version suivante
}

/** Dans le geste « Ouvrir le lien », et nulle part ailleurs : [open] ne reçoit qu'une adresse revalidée. */
fun onOpenLink(shown: DeliveredContent.Link, open: (String) -> Unit) {
    val link = DeliveredContent.recheckLink(shown.url)
    if (link != null && link.host == shown.host) open(link.url)
}
// ANCHOR_END: kotlin_content

/**
 * Exécute les exemples ci-dessus sur les vraies bibliothèques natives de la machine hôte : l'émetteur
 * et le récepteur tournent sur deux fils, chaque image montrée est donnée à la « caméra »
 * (SIMULATION de la chaîne logicielle, ni écran ni optique).
 */
class MinimalExamplesTest {
    private class Outcome(val offers: List<String>, val file: ByteArray?, val content: DeliveredContent?, val shown: Int, val left: String)

    private fun roundTrip(name: String, bytes: ByteArray, accept: Boolean = true): Outcome {
        val dir = System.getProperty(Vorqalux.NATIVE_DIR_PROPERTY)
        assumeTrue("bibliothèques natives absentes (VQ_SDK_NATIVE_DIR)", !dir.isNullOrEmpty())
        val work = Files.createTempDirectory("vq-sdk-exemples-").toFile()
        val source = File(work, name).apply { writeBytes(bytes) }
        val store = File(work, "reception").apply { mkdirs() }
        val light = ArrayBlockingQueue<CameraImage>(2)
        val stop = AtomicBoolean(false)
        val failure = AtomicReference<Throwable?>(null)
        val offers = mutableListOf<String>()
        var file: ByteArray? = null
        var content: DeliveredContent? = null
        var shown = 0
        var left = ""
        val sender = Thread {
            try {
                var t = 1_000_000_000L
                send(
                    source,
                    VorqaluxSender.Surface(1280, 800, refreshHz = 120.0),
                    nextVsync = {
                        t += 8_333_333L
                        Thread.sleep(1) // sans quoi l'émission simulée irait bien plus vite qu'un écran
                        if (stop.get()) null else t
                    },
                    draw = { image, frame ->
                        val copy = ByteBuffer.allocateDirect(image.capacity()).put(image.duplicate()).flip() as ByteBuffer
                        val seen = CameraImage(copy, frame.frameWidth, frame.frameHeight, frame.frameWidth, t)
                        while (!stop.get() && !light.offer(seen, 50, TimeUnit.MILLISECONDS)) Unit
                    },
                )
            } catch (e: Throwable) {
                failure.set(e)
            }
        }
        sender.start()
        val limit = System.nanoTime() + 120_000_000_000L
        try {
            receive(
                store,
                nextImage = {
                    var image: CameraImage? = null
                    while (image == null && failure.get() == null && System.nanoTime() < limit) {
                        image = light.poll(50, TimeUnit.MILLISECONDS)
                    }
                    image
                },
                accept = { offers += "${it.name} (${it.fileSize} octets)"; accept },
                receiving = { shown++ },
                received = { f, c -> file = f.readBytes(); content = c },
            )
            left = VorqaluxReceiver.sessionsJson(store)
        } finally {
            stop.set(true)
            sender.join()
            work.deleteRecursively()
        }
        assertNull("émission : ${failure.get()}", failure.get())
        return Outcome(offers, file, content, shown, left)
    }

    @Test
    fun aLinkIsSentReceivedAndShownWithoutBeingOpened() {
        val sent = "https://Example.com/page?x=1\n".toByteArray()
        val r = roundTrip("partage.txt", sent)
        assertEquals(listOf("partage.txt (${sent.size} octets)"), r.offers)
        assertArrayEquals(sent, r.file)
        assertTrue("réception montrée", r.shown > 0)
        assertTrue("session supprimée : ${r.left}", r.left.contains("\"sessions\":[]"))
        val link = r.content as DeliveredContent.Link
        assertEquals("Lien reçu\nexample.com\nhttps://Example.com/page?x=1", describe(link))
        val opened = mutableListOf<String>()
        onOpenLink(link) { opened += it }
        assertEquals(listOf("https://Example.com/page?x=1"), opened)
        // Hôte montré différent de celui de l'adresse : rien n'est ouvert.
        onOpenLink(DeliveredContent.Link(link.url, "autre.example")) { opened += it }
        assertEquals(1, opened.size)
    }

    @Test
    fun aTextAndAnOrdinaryFileAreToldApart() {
        val text = "Bonjour, voici https://example.com/ à lire.\n"
        assertEquals("Texte reçu : $text", describe(roundTrip("note.txt", text.toByteArray()).content!!))
        val bytes = ByteArray(5_000) { (it * 31 % 251).toByte() }
        val r = roundTrip("photo.bin", bytes)
        assertArrayEquals(bytes, r.file)
        assertEquals("Fichier reçu", describe(r.content!!))
    }

    @Test
    fun aRefusedOfferDeliversNothing() {
        val r = roundTrip("note.txt", "bonjour".toByteArray(), accept = false)
        assertEquals(1, r.offers.size)
        assertNull(r.file)
        assertNull(r.content)
        assertTrue(r.offers.single().startsWith("note.txt"))
    }
}
