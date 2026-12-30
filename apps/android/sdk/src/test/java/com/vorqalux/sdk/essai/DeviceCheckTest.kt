package com.vorqalux.sdk.essai

import com.vorqalux.sdk.Vorqalux
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

/** L'essai de l'APK, joué d'abord sur la JVM : un échec sur appareil ne vient alors pas de l'essai. */
class DeviceCheckTest {
    private fun fails(reason: String, block: () -> Unit) {
        val message = try {
            block()
            null
        } catch (e: IllegalStateException) {
            e.message
        }
        assertTrue("échec attendu ($reason) : $message", message.orEmpty().contains(reason))
    }

    @Test
    fun theDeviceCheckPassesOnTheHost() {
        val native = System.getProperty(Vorqalux.NATIVE_DIR_PROPERTY)
        assumeTrue("bibliothèques natives absentes (VQ_SDK_NATIVE_DIR)", !native.isNullOrEmpty())
        val dir = Files.createTempDirectory("vq-sdk-appareil-").toFile()
        try {
            val lines = mutableListOf<String>()
            val check = DeviceCheck(dir) { lines += it }
            check.run()
            assertEquals(3, lines.count { it.startsWith("OK ") })
            fails("aucune interruption") { check.resume() }

            // Processus tué par le système en pleine réception, comme sur l'appareil : une autre JVM, qui ne ferme rien.
            val java = File(System.getProperty("java.home"), "bin/java").path
            val child = ProcessBuilder(
                java, "-cp", System.getProperty("java.class.path"),
                "-D${Vorqalux.NATIVE_DIR_PROPERTY}=$native", KilledProcess::class.java.name, dir.path,
            ).redirectErrorStream(true).start()
            try {
                val out = child.inputStream.bufferedReader()
                val said = generateSequence { out.readLine() }.takeWhile { it != KilledProcess.READY }.toList()
                assertTrue("$said", child.isAlive && said.any { it.startsWith("arret brutal") })
            } finally {
                child.destroyForcibly().waitFor()
            }
            check.resume()
            // Second tour de relecture, constat 5 (K1) : déjà publié, ou données perdues, n'est pas une reprise.
            fails("deja publie") { check.resume() }
            check.interrupt()
            val session = File(dir, "processus/sessions").listFiles()!!.single()
            session.listFiles()!!.filter { it.name != "manifest.bin" }.forEach { it.deleteRecursively() }
            fails("donnees perdues") { check.resume() }
        } finally {
            dir.deleteRecursively()
        }
    }
}

/** Réception partielle, puis attente d'être tué par l'essai : ni fermeture ni finaliseurs. */
object KilledProcess {
    const val READY = "PRET A ETRE TUE"

    @JvmStatic
    fun main(args: Array<String>) {
        val settle = args.getOrNull(1)?.toLong()
        val kill = {
            println(READY)
            Thread.sleep(60_000)
        }
        val check = DeviceCheck(File(args[0])) { println(it) }
        if (settle == null) check.interrupt(kill = kill) else check.interrupt(settleMs = settle, kill = kill)
    }
}
