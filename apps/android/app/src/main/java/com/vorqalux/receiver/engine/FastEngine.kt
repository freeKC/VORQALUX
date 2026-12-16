package com.vorqalux.receiver.engine

import android.util.Log
import com.vorqalux.receiver.core.FastCodes
import com.vorqalux.receiver.core.FastFinal
import com.vorqalux.receiver.core.FastSnapshot
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.core.SessionList
import java.io.File
import java.nio.ByteBuffer
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicLongArray

/**
 * Fermetures natives en arrière-plan (fil `vq-ff1-fermeture`) : `nativeFastDestroy` est BLOQUANT
 * (vidage du pipeline, décodages RaptorQ en cours) et ne doit jamais tourner sur le fil principal
 * (`ViewModel.onCleared`, risque d'ANR). Une ouverture suivante attend la fin des fermetures en
 * cours ([awaitIdle]) pour ne pas trouver le magasin encore pris (`[STORE_IN_USE]`).
 */
object NativeCloser {
    private val executor = Executors.newSingleThreadExecutor { r -> Thread(r, "vq-ff1-fermeture").apply { isDaemon = true } }

    @Volatile private var last: Future<*>? = null

    @Synchronized
    fun submit(block: () -> Unit) {
        last = executor.submit {
            try {
                block()
            } catch (e: Throwable) {
                Log.w("VQ-Fast", "fermeture en arrière-plan", e)
            }
        }
    }

    /** Attend la fin des fermetures soumises (au plus [timeoutMs]) ; faux à l'échéance. */
    fun awaitIdle(timeoutMs: Long): Boolean {
        val f = last ?: return true
        return try {
            f.get(timeoutMs, TimeUnit.MILLISECONDS)
            true
        } catch (e: Exception) {
            f.isDone
        }
    }
}

/**
 * Propriétaire du handle de la session rapide FF1 (une à la fois). Les appels qui peuvent faire
 * des E/S disque ([open], [close], [pause], [finalizeFile], traces) sont faits par l'appelant hors
 * du fil principal et hors du fil des images. [submit] est appelé par le fil des images : il
 * n'attend jamais le pipeline (contrat de `nativeFastSubmitFrame`), ne prend aucun verrou Kotlin
 * et n'alloue rien (compteurs atomiques préalloués).
 */
class FastEngine(val storeDir: File) {

    @Volatile
    var handle: Long = 0L
        private set

    val isOpen: Boolean get() = handle != 0L

    /** Codes rendus par [submit] (index : [FastCodes.index]). */
    val codes = AtomicLongArray(FastCodes.NAMES.size)

    /** Durée de l'appel JNI de soumission : dernière valeur et maximum (ns). */
    val lastSubmitNs = AtomicLong(-1)
    val maxSubmitNs = AtomicLong(0)

    /** Ouvre la session (bloquant : ouverture du magasin, création des fils natifs). */
    @Synchronized
    fun open(configJson: String): Long {
        if (handle != 0L) return handle
        storeDir.mkdirs()
        for (i in 0 until codes.length()) codes.set(i, 0)
        lastSubmitNs.set(-1)
        maxSubmitNs.set(0)
        val h = NativeCore.nativeFastCreate(storeDir.absolutePath, configJson)
        handle = h
        Log.i(TAG, "nativeFastCreate ${storeDir.name} $configJson -> handle $h")
        return h
    }

    /**
     * Ferme la session : pipeline vidé, décodages en cours terminés, données durables, magasin
     * libéré. BLOQUANT : jamais sur le fil principal (voir [NativeCloser]).
     */
    @Synchronized
    fun close() {
        val h = handle
        if (h == 0L) return
        handle = 0L
        NativeCore.nativeFastDestroy(h)
        Log.i(TAG, "nativeFastDestroy $h")
    }

    /**
     * Soumet le plan Y (tampon DIRECT, lu pendant l'appel seulement). Rend le code natif ; jamais
     * d'exception (handle fermé : [NativeCore.E_CLOSED]).
     */
    fun submit(
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        timestampNs: Long,
        frameNumber: Long,
        droppedBefore: Int,
    ): Int {
        val h = handle
        val rc = if (h == 0L) {
            NativeCore.E_CLOSED
        } else {
            val t0 = System.nanoTime()
            val r = NativeCore.nativeFastSubmitFrame(h, yPlane, width, height, rowStride, pixelStride, timestampNs, frameNumber, droppedBefore)
            val dt = System.nanoTime() - t0
            lastSubmitNs.set(dt)
            if (dt > maxSubmitNs.get()) maxSubmitNs.set(dt)
            r
        }
        codes.incrementAndGet(FastCodes.index(rc))
        return rc
    }

    /** Compteurs de codes de soumission (nom → nombre, seulement les non nuls). */
    fun codeCounts(): Map<String, Long> {
        val out = linkedMapOf<String, Long>()
        for (i in FastCodes.NAMES.indices) {
            val v = codes.get(i)
            if (v > 0) out[FastCodes.NAMES[i]] = v
        }
        return out
    }

    /** Instantané JSON brut (léger : verrous mémoire, aucune E/S) ; null sans handle. */
    fun snapshotJson(): String? {
        val h = handle
        if (h == 0L) return null
        return NativeCore.nativeFastSnapshotJson(h)
    }

    fun snapshot(): FastSnapshot? = snapshotJson()?.let { FastSnapshot.parse(it) }

    fun confirm(manifestId: String) = NativeCore.nativeFastConfirm(requireHandle(), manifestId)

    /** Pause (BLOQUANTE : le pipeline natif se vide et tout est ingéré avant la pause). */
    fun pause() {
        val h = handle
        if (h != 0L) NativeCore.nativeFastPause(h)
    }

    /** Reprise : pipeline natif neuf (les états non émis pendant la pause ne sont pas des pertes). */
    fun resume() {
        val h = handle
        if (h != 0L) NativeCore.nativeFastResume(h)
    }

    /** Finalisation (bloquante) : arrêt définitif du pipeline, SHA-256 relu si complet. */
    fun finalizeJson(): String = NativeCore.nativeFastFinalize(requireHandle())

    fun finalizeFile(): FastFinal = FastFinal.parse(finalizeJson())

    /** État de l'appareil (JSON de [com.vorqalux.receiver.core.DeviceState]) ; sans effet sans handle. */
    fun setDeviceState(json: String) {
        val h = handle
        if (h != 0L) NativeCore.nativeFastSetDeviceState(h, json)
    }

    fun startTrace(file: File) {
        file.parentFile?.mkdirs()
        NativeCore.nativeFastStartTrace(requireHandle(), file.absolutePath)
    }

    fun stopTrace() {
        val h = handle
        if (h != 0L) NativeCore.nativeFastStopTrace(h)
    }

    /** Sessions persistées du magasin FF1 (le magasin doit être fermé ou ouvert par ce handle). */
    fun listSessions(): SessionList = SessionList.parse(NativeCore.nativeListSessionsJson(storeDir.absolutePath))

    /**
     * Supprime la session [manifestId] du magasin FF1 (fichier final compris). Handle fermé
     * exigé (le cœur refuse sinon, `[STORE_IN_USE]`). @return vrai si la session existait.
     */
    fun deleteSession(manifestId: String): Boolean {
        check(handle == 0L) { "[STORE_IN_USE] fermer la session rapide avant suppression" }
        return NativeCore.nativeDeleteSession(storeDir.absolutePath, manifestId)
    }

    private fun requireHandle(): Long {
        val h = handle
        check(h != 0L) { "[NO_ACTIVE_SESSION] aucune session rapide ouverte" }
        return h
    }

    companion object {
        private const val TAG = "VQ-Fast"
    }
}
