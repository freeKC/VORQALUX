package com.vorqalux.sdk.essai

import com.vorqalux.sdk.Vorqalux
import com.vorqalux.sdk.VorqaluxReceiver
import com.vorqalux.sdk.VorqaluxSender
import java.io.File
import java.nio.ByteBuffer
import java.security.MessageDigest

/**
 * Essai du SDK par sa seule API publique, sans classe d'Android ni de JUnit : joué sur la JVM d'un PC
 * ([DeviceCheckTest]) et, tel quel, par l'APK d'essai que fabrique `tools/maven_central.py appareil`.
 *
 * Émission et réception dans le même processus : chaque état émis est donné au récepteur comme une image
 * parfaite. SIMULATION : charge et exerce les bibliothèques natives, ne dit rien de l'écran ni de la caméra.
 * Chaque étape écrit une ligne par [log] ; un échec lève une exception.
 */
class DeviceCheck(private val dir: File, private val log: (String) -> Unit) {
    private val source = ByteArray(100_000).also { java.util.Random(35).nextBytes(it) }
    private val sha: ByteArray = MessageDigest.getInstance("SHA-256").digest(source)

    /** Bibliothèques, transfert complet, reprise après fermeture. */
    fun run() {
        log("reception : ${Vorqalux.receiverInfoJson()}")
        log("emission : ${Vorqalux.senderInfoJson()}")
        log("OK 1/3 bibliotheques chargees")
        transfer()
        log("OK 2/3 transfert : ${source.size} octets, SHA-256 ${hex(sha)}")
        val store = fresh("reprise")
        interrupt(store)
        resume(store)
        log("OK 3/3 reprise apres fermeture, sans nouvelle question")
    }

    private fun transfer() = Screen().use { screen ->
        receiver(fresh("transfert")).use { rx ->
            check(feed(rx, screen) { accept(rx); it.state == COMPLETE }) { "transfert incomplet" }
            verify(rx)
        }
    }

    /**
     * Accepte le contenu et en reçoit la moitié au moins, note dans le dossier les symboles détenus, puis ferme.
     *
     * Avec [kill], qui tue le processus, rien n'est fermé : le moteur ne garde alors que ce qu'il a déjà écrit,
     * au plus tard une seconde environ après réception. L'essai attend [settleMs], note les symboles détenus,
     * reçoit deux états de plus, qui peuvent se perdre, et tue en pleine réception.
     */
    fun interrupt(store: File = fresh("processus"), settleMs: Long = SETTLE_MS, kill: (() -> Unit)? = null) = Screen().use { screen ->
        receiver(store).use { rx ->
            var accepted = false
            var held = 0L
            val partial = feed(rx, screen) {
                accepted = accept(rx) || accepted
                held = it.symbolsUseful
                accepted && held > 0 && held * 2 >= it.symbolsNeeded
            }
            if (kill != null) {
                Thread.sleep(settleMs)
                held = rx.progress().symbolsUseful // la dernière image a pu en apporter encore
            }
            check(partial && !rx.progress().allVerified) { "reception partielle attendue" }
            heldFile(store).writeText("$held")
            log("interruption : $held symboles detenus")
            if (kill != null) {
                var more = 0
                feed(rx, screen) { ++more == 2 }
                val last = rx.progress()
                check(!last.allVerified) { "reception partielle attendue" }
                log("arret brutal : ${last.symbolsUseful} symboles detenus, dont $held depuis plus de $settleMs ms")
                kill()
            }
        }
    }

    /**
     * Rouvre le magasin : aucune question, données notées par [interrupt] toujours là, puis le fichier entier. Les
     * symboles RELUS du stockage doivent valoir ceux qui étaient notés : l'accord gardé ne suffit pas, et ceux du
     * premier état reçu après la réouverture ne comptent pas. Échoue aussi si ce contenu était déjà publié : l'essai ne prouverait rien.
     */
    fun resume(store: File = File(dir, "processus")) = Screen().use { screen ->
        receiver(store).use { rx ->
            val before = heldFile(store).takeIf { it.isFile }?.readText()?.toLong() ?: error("aucune interruption avant cette reprise")
            var first = true
            val done = feed(rx, screen) {
                check(rx.pendingOffer() == null) { "question posee pour un contenu deja accepte" }
                if (first && it.hasSession) {
                    first = false
                    check(!it.allVerified) { "contenu deja publie : reprise non essayee" }
                    val read = Regex("\"segment_records_recovered\":(\\d+)").find(rx.snapshotJson())?.groupValues?.get(1)?.toLong() ?: 0
                    check(read >= before) { "donnees perdues : ${it.symbolsUseful} symboles, $before a garder, $read relus" }
                    log("reprise : $read symboles relus du stockage, $before a garder")
                }
                it.state == COMPLETE
            }
            check(done) { "reprise incomplete" }
            check("\"sessions_resumed\":1" in rx.snapshotJson()) { "aucune session reprise" }
            verify(rx)
        }
    }

    private fun verify(rx: VorqaluxReceiver) {
        val end = rx.complete()
        check(end.passed && end.sha256.contentEquals(sha)) { "statut ${end.status}, SHA-256 ${hex(end.sha256)}" }
        // Fichier relu ici, sans se fier au seul verdict de la bibliothèque.
        val read = MessageDigest.getInstance("SHA-256").digest(rx.finalFile()!!.readBytes())
        check(read.contentEquals(sha)) { "fichier relu different : ${hex(read)}" }
    }

    /** Accepte l'offre en attente, s'il y en a une. */
    private fun accept(rx: VorqaluxReceiver): Boolean {
        val offer = rx.pendingOffer() ?: return false
        check(offer.name == "essai.bin" && offer.fileSha256.contentEquals(sha)) { "offre ${offer.name}" }
        rx.confirm(offer.sessionId)
        return true
    }

    /** Donne les états un à un, chacun traité avant le suivant, jusqu'à ce que [until] soit vrai. */
    private fun feed(rx: VorqaluxReceiver, screen: Screen, until: (VorqaluxReceiver.Progress) -> Boolean): Boolean {
        repeat(MAX_STATES) {
            val sent = rx.submitFrame(screen.next(), WIDTH, HEIGHT, WIDTH)
            check(sent == VorqaluxReceiver.SubmitOutcome.ACCEPTED) { "image $sent" }
            val limit = System.nanoTime() + 60_000_000_000L
            var p = rx.progress()
            while (p.framesProcessed < p.framesAccepted) {
                check(System.nanoTime() < limit) { "image non traitee en 60 s" }
                Thread.sleep(2)
                p = rx.progress()
            }
            if (until(p)) return true
        }
        return false
    }

    private fun receiver(store: File) = VorqaluxReceiver.open(
        store,
        VorqaluxReceiver.Config(1L shl 28).apply { advancedJson = """{"input_queue": 64, "degrade": false}""" },
    )

    private fun fresh(name: String) = File(dir, name).apply { deleteRecursively() }.also { heldFile(it).delete() }

    /** À côté du magasin, jamais dedans. */
    private fun heldFile(store: File) = File(store.path + ".symboles")

    private fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }

    /** Écran simulé : rend l'état suivant de l'émission, un octet de luminance par pixel. */
    private inner class Screen : AutoCloseable {
        private val tx = VorqaluxSender.create()
        private val image = ByteBuffer.allocateDirect(WIDTH * HEIGHT)
        private var now = 1_000_000_000L

        init {
            tx.prepareBytes("essai.bin", source)
            val settings = """{"program":null,"code":1,"cell":2,"module":8,"render_threads":1}"""
            val frame = tx.start(settings, VorqaluxSender.Surface(WIDTH, HEIGHT, 120.0))
            check(frame.frameWidth == WIDTH && frame.frameHeight == HEIGHT) { "trame ${frame.frameWidth} x ${frame.frameHeight}" }
        }

        fun next(): ByteBuffer {
            val staged = tx.stage(image, VorqaluxSender.BufferFormat.Y8, 60_000)
            check(staged == VorqaluxSender.StageOutcome.STAGED && tx.commit()) { "etat $staged" }
            do now += 8_333_333L while (tx.onVsync(now) != VorqaluxSender.VsyncAction.SHOW)
            return image
        }

        override fun close() {
            tx.halt()
            tx.close()
        }
    }

    private companion object {
        const val WIDTH = 1280
        const val HEIGHT = 800
        const val MAX_STATES = 400

        /** Le double de la période d'écriture du moteur (`fsync_interval_ms`, 1 000 ms). */
        const val SETTLE_MS = 2_000L
        val COMPLETE = VorqaluxReceiver.State.COMPLETE
    }
}
