package com.vorqalux.sdk

import java.nio.ByteBuffer
import org.junit.Assert.assertEquals

/** Écran simulé des essais JVM : images rendues par [VorqaluxSender], sans écran ni optique. */
internal object SimulatedScreen {
    const val WIDTH = 1280
    const val HEIGHT = 800

    /** Premiers états montrés de l'émission de [source], un plan Y par état. */
    fun states(source: ByteArray, count: Int, name: String = "source.bin"): List<ByteBuffer> = VorqaluxSender.create().use { tx ->
        tx.prepareBytes(name, source)
        val settings = """{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,"initial_counter":4294967200}"""
        val info = tx.start(settings, VorqaluxSender.Surface(WIDTH, HEIGHT, 120.0))
        assertEquals(WIDTH to HEIGHT, info.frameWidth to info.frameHeight)
        val out = ArrayList<ByteBuffer>()
        var image = ByteBuffer.allocateDirect(WIDTH * HEIGHT)
        var ready = false
        var t = 1_000_000_000L
        while (out.size < count) {
            if (!ready && tx.stage(image, VorqaluxSender.BufferFormat.Y8, 60_000) == VorqaluxSender.StageOutcome.STAGED) ready = tx.commit()
            if (tx.onVsync(t) == VorqaluxSender.VsyncAction.SHOW) {
                out += image
                image = ByteBuffer.allocateDirect(WIDTH * HEIGHT)
                ready = false
            }
            t += 8_333_333L
        }
        tx.halt()
        out
    }
}
