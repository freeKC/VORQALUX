package com.vorqalux.receiver.engine

import android.util.Log
import com.vorqalux.receiver.camera.FrameMeta
import com.vorqalux.receiver.camera.FrameSink
import com.vorqalux.receiver.core.FinalizeResult
import com.vorqalux.receiver.core.NativeConfig
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.core.NativeVersion
import com.vorqalux.receiver.core.SessionList
import com.vorqalux.receiver.core.Snapshot
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.withContext
import java.io.File
import java.nio.ByteBuffer

/** État du chargement de libvq_ffi.so. */
sealed interface NativeLoad {
    data class Ok(val version: NativeVersion, val raw: String) : NativeLoad
    data class Failed(val reason: String) : NativeLoad
}

/**
 * Propriétaire du handle natif (une session de réception à la fois). Les opérations pouvant
 * faire des E/S disque passent par un répartiteur IO à un seul fil (ordre garanti, jamais le
 * fil principal). [processFrame] est appelé par le fil caméra dédié ; [snapshot] par le minuteur
 * de l'interface.
 */
class ReceiverEngine(val storeDir: File) : FrameSink {

    @OptIn(ExperimentalCoroutinesApi::class)
    private val ctl = Dispatchers.IO.limitedParallelism(1)

    @Volatile
    var handle: Long = 0L
        private set

    val isOpen: Boolean get() = handle != 0L

    suspend fun open(config: NativeConfig): Long = withContext(ctl) {
        if (handle != 0L) return@withContext handle
        storeDir.mkdirs()
        val h = NativeCore.nativeCreate(storeDir.absolutePath, config.toJson())
        handle = h
        Log.i(TAG, "nativeCreate ${storeDir.absolutePath} ${config.toJson()} -> handle $h")
        h
    }

    suspend fun close() = withContext(ctl) {
        val h = handle
        if (h == 0L) return@withContext
        handle = 0L
        NativeCore.nativeDestroy(h)
        Log.i(TAG, "nativeDestroy $h")
    }

    override fun processFrame(
        yPlane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
        rotationDeg: Int,
        timestampNs: Long,
        meta: FrameMeta?,
    ): Int {
        val h = handle
        if (h == 0L) return NativeCore.E_CLOSED
        return NativeCore.nativeProcessFrame(
            h, yPlane, width, height, rowStride, pixelStride, rotationDeg, timestampNs,
            meta?.exposureNs ?: -1L,
            meta?.iso ?: -1,
            meta?.frameDurationNs ?: -1L,
            meta?.rollingShutterSkewNs ?: -1L,
        )
    }

    /** Instantané (appel natif léger : verrous mémoire, aucune E/S). Null si aucun handle. */
    fun snapshotJson(): String? {
        val h = handle
        if (h == 0L) return null
        return NativeCore.nativeSnapshotJson(h)
    }

    fun snapshot(): Snapshot? = snapshotJson()?.let { Snapshot.parse(it) }

    suspend fun confirm(manifestId: String) = withContext(ctl) { NativeCore.nativeConfirm(requireHandle(), manifestId) }
    suspend fun reject(manifestId: String) = withContext(ctl) { NativeCore.nativeReject(requireHandle(), manifestId) }
    suspend fun resumeSession(manifestId: String) =
        withContext(ctl) { NativeCore.nativeResumeSession(requireHandle(), manifestId) }

    suspend fun pause() = withContext(ctl) { if (handle != 0L) NativeCore.nativePause(handle) }
    suspend fun resume() = withContext(ctl) { if (handle != 0L) NativeCore.nativeResume(handle) }
    suspend fun flush() = withContext(ctl) { if (handle != 0L) NativeCore.nativeFlush(handle) }

    suspend fun finalizeFile(): FinalizeResult = withContext(ctl) {
        Snapshot.json.decodeFromString(FinalizeResult.serializer(), NativeCore.nativeFinalize(requireHandle()))
    }

    fun setThermalStatus(status: Int) {
        val h = handle
        if (h != 0L) NativeCore.nativeSetThermalStatus(h, status)
    }

    suspend fun startTrace(file: File) = withContext(ctl) {
        file.parentFile?.mkdirs()
        NativeCore.nativeStartTrace(requireHandle(), file.absolutePath)
    }

    suspend fun stopTrace() = withContext(ctl) { if (handle != 0L) NativeCore.nativeStopTrace(handle) }

    /** Enregistreur d'images caméra (diagnostic opt-in) dans [dir], au plus [maxBytes] octets. */
    suspend fun startFrameDump(dir: File, everyN: Int, maxFrames: Int, maxBytes: Long) = withContext(ctl) {
        NativeCore.nativeStartFrameDump(requireHandle(), dir.absolutePath, everyN, maxFrames, maxBytes)
    }

    suspend fun stopFrameDump() = withContext(ctl) { if (handle != 0L) NativeCore.nativeStopFrameDump(handle) }

    suspend fun listSessions(): SessionList = withContext(ctl) {
        SessionList.parse(NativeCore.nativeListSessionsJson(storeDir.absolutePath))
    }

    /** Supprime une session persistée ; le handle doit être fermé ([close]) avant. */
    suspend fun deleteSession(manifestId: String): Boolean = withContext(ctl) {
        check(handle == 0L) { "fermer la session native avant suppression" }
        NativeCore.nativeDeleteSession(storeDir.absolutePath, manifestId)
    }

    private fun requireHandle(): Long {
        val h = handle
        check(h != 0L) { "[NO_ACTIVE_SESSION] aucune session native ouverte" }
        return h
    }

    companion object {
        private const val TAG = "VQ-Engine"

        /** Charge libvq_ffi.so et vérifie la version d'interface (sans jamais planter). */
        fun load(): NativeLoad = try {
            val raw = NativeCore.nativeVersion()
            val v = NativeVersion.parse(raw)
            if (v.abi != NativeCore.ABI_VERSION) {
                NativeLoad.Failed("interface native abi=${v.abi}, attendue ${NativeCore.ABI_VERSION}")
            } else {
                NativeLoad.Ok(v, raw)
            }
        } catch (e: UnsatisfiedLinkError) {
            Log.e(TAG, "libvq_ffi.so introuvable ou incompatible", e)
            NativeLoad.Failed("bibliothèque native absente ou incompatible : ${e.message}")
        } catch (e: ExceptionInInitializerError) {
            Log.e(TAG, "initialisation de NativeCore", e)
            NativeLoad.Failed("initialisation native impossible : ${e.cause?.message ?: e.message}")
        } catch (e: NoClassDefFoundError) {
            NativeLoad.Failed("initialisation native impossible : ${e.message}")
        } catch (e: Exception) {
            NativeLoad.Failed("version native illisible : ${e.message}")
        }
    }
}
