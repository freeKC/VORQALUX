package com.vorqalux.lab

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.ByteBuffer

/** Résultat d'une mesure d'écriture séquentielle. */
class DiskBenchResult(val json: JsonObj, val mibPerS: Double?)

/**
 * Débit d'écriture séquentielle soutenu du stockage : écrit `bytes` octets pseudo-aléatoires
 * (xorshift64, non compressibles) par blocs de 8 Mio dans un fichier temporaire, synchronise
 * (fsync) tous les 256 Mio pour ne pas mesurer le cache de pages, puis supprime le fichier.
 * Rend le débit global (écriture + synchronisations) et le débit de chaque segment de 256 Mio
 * (montre l'éventuelle chute après épuisement du cache SLC du stockage).
 */
object DiskBenchmark {
    const val CHUNK = 8 shl 20
    const val SEGMENT = 256L shl 20

    fun run(file: File, bytes: Long): DiskBenchResult {
        val o = JsonObj().put("bytes", bytes).put("chunk_bytes", CHUNK).put("segment_bytes", SEGMENT)
        val buf = ByteBuffer.allocateDirect(CHUNK)
        var x = 0x9E3779B97F4A7C15uL.toLong()
        while (buf.remaining() >= 8) {
            x = x xor (x shl 13)
            x = x xor (x ushr 7)
            x = x xor (x shl 17)
            buf.putLong(x)
        }
        val segments = ArrayList<Double>()
        var written = 0L
        var fsyncNs = 0L
        val t0 = System.nanoTime()
        try {
            file.parentFile?.mkdirs()
            FileOutputStream(file).use { fos ->
                val ch = fos.channel
                var segStart = System.nanoTime()
                var segBytes = 0L
                while (written < bytes) {
                    buf.clear()
                    val n = minOf(CHUNK.toLong(), bytes - written).toInt()
                    buf.limit(n)
                    while (buf.hasRemaining()) ch.write(buf)
                    written += n
                    segBytes += n
                    if (segBytes >= SEGMENT || written >= bytes) {
                        val f0 = System.nanoTime()
                        ch.force(false)
                        val now = System.nanoTime()
                        fsyncNs += now - f0
                        segments += segBytes / 1048576.0 / ((now - segStart) / 1e9)
                        segStart = now
                        segBytes = 0
                    }
                }
            }
        } catch (e: IOException) {
            o.put("error", e.message)
        } finally {
            file.delete()
        }
        val totalNs = System.nanoTime() - t0
        val rate = if (totalNs > 0 && written > 0) written / 1048576.0 / (totalNs / 1e9) else null
        o.put("written", written).put("seconds", totalNs / 1e9).put("fsync_s", fsyncNs / 1e9)
            .put("mib_s", rate)
            .put("segment_mib_s", segments.map { Math.round(it * 10) / 10.0 })
            .put("segment_mib_s_min", segments.minOrNull())
        return DiskBenchResult(o, rate)
    }
}
