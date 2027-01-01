package com.vorqalux.receiver.engine

import android.util.Log
import com.vorqalux.receiver.core.DeviceState
import com.vorqalux.receiver.core.FastCodes
import com.vorqalux.receiver.core.NativeCore
import java.io.File
import java.nio.ByteBuffer

/**
 * Session rapide FF1 par l'ancien pont ([NativeCore], `libvq_ffi.so`), pour les seuls outils de DÉBOGAGE :
 * banc de rejeu et essais à plusieurs caméras ([NativeMultiSink]). Ils ouvrent en consentement `first` et
 * décrivent leurs caméras, ce que le SDK public n'admet pas. L'application reçoit par [FastEngine].
 *
 * Propriétaire du handle (un à la fois). Les appels qui peuvent faire
 * des E/S disque ([open], [close], [pause], [finalizeJson], traces) sont faits par l'appelant hors
 * du fil principal et hors du fil des images. [submit] est appelé par le fil des images : il
 * n'attend jamais le pipeline (contrat de `nativeFastSubmitFrame`), ne prend aucun verrou Kotlin
 * et n'alloue rien (compteurs atomiques préalloués).
 */
class BridgeFastEngine(storeDir: File) : FastSession(storeDir) {

    @Volatile
    var handle: Long = 0L
        private set

    /** Ouvre la session (bloquant : ouverture du magasin, création des fils natifs). */
    @Synchronized
    fun open(configJson: String): Long {
        if (handle != 0L) return handle
        storeDir.mkdirs()
        resetMeter()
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
            timed { NativeCore.nativeFastSubmitFrame(h, yPlane, width, height, rowStride, pixelStride, timestampNs, frameNumber, droppedBefore) }
        }
        codes.incrementAndGet(FastCodes.index(rc))
        return rc
    }

    override fun snapshotJson(): String? {
        val h = handle
        if (h == 0L) return null
        return NativeCore.nativeFastSnapshotJson(h)
    }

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

    override fun setDeviceState(state: DeviceState) {
        val h = handle
        if (h != 0L) NativeCore.nativeFastSetDeviceState(h, state.toJson())
    }

    fun startTrace(file: File) {
        file.parentFile?.mkdirs()
        NativeCore.nativeFastStartTrace(requireHandle(), file.absolutePath)
    }

    fun stopTrace() {
        val h = handle
        if (h != 0L) NativeCore.nativeFastStopTrace(h)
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
