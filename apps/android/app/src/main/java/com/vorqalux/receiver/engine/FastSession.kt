package com.vorqalux.receiver.engine

import com.vorqalux.receiver.core.DeviceState
import com.vorqalux.receiver.core.FastCodes
import com.vorqalux.receiver.core.FastSnapshot
import java.io.File
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicLongArray

/**
 * Session de réception FF1 dans le magasin [storeDir], vue par le relevé à 1 Hz ([MetricsSampler]) :
 * instantané, état de l'appareil, codes et durées de soumission. Deux réalisations : [FastEngine],
 * celle de l'application, sur le SDK public `com.vorqalux.sdk` ; [BridgeFastEngine], celle des outils
 * de débogage (banc de rejeu, essais à plusieurs caméras), sur l'ancien pont `libvq_ffi.so`.
 */
abstract class FastSession(val storeDir: File) {
    /** Codes rendus à la soumission (index : [FastCodes.index]). */
    val codes = AtomicLongArray(FastCodes.NAMES.size)

    /** Durée de l'appel de soumission : dernière valeur et maximum (ns). */
    val lastSubmitNs = AtomicLong(-1)
    val maxSubmitNs = AtomicLong(0)

    /** Instantané JSON brut (léger : verrous mémoire, aucune E/S) ; null sans session. */
    abstract fun snapshotJson(): String?

    /** État de l'appareil, recopié dans l'instantané et la trace ; sans effet sans session. */
    abstract fun setDeviceState(state: DeviceState)

    fun snapshot(): FastSnapshot? = snapshotJson()?.let { FastSnapshot.parse(it) }

    /** Compteurs de codes de soumission (nom → nombre, seulement les non nuls). */
    fun codeCounts(): Map<String, Long> {
        val out = linkedMapOf<String, Long>()
        for (i in FastCodes.NAMES.indices) {
            val v = codes.get(i)
            if (v > 0) out[FastCodes.NAMES[i]] = v
        }
        return out
    }

    protected fun resetMeter() {
        for (i in 0 until codes.length()) codes.set(i, 0)
        lastSubmitNs.set(-1)
        maxSubmitNs.set(0)
    }

    /** Chronomètre l'appel de soumission [call] ; rend son code. Fil des images. */
    protected inline fun timed(call: () -> Int): Int {
        val t0 = System.nanoTime()
        val code = call()
        val dt = System.nanoTime() - t0
        lastSubmitNs.set(dt)
        if (dt > maxSubmitNs.get()) maxSubmitNs.set(dt)
        return code
    }
}
