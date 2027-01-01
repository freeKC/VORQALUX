package com.vorqalux.receiver.engine

import android.util.Log
import com.vorqalux.receiver.core.DeviceState
import com.vorqalux.receiver.core.FastCodes
import com.vorqalux.receiver.core.FastConfig
import com.vorqalux.receiver.core.FastFinal
import com.vorqalux.receiver.core.NativeCore
import com.vorqalux.receiver.core.SessionList
import com.vorqalux.receiver.core.sdkText
import com.vorqalux.sdk.Vorqalux
import com.vorqalux.sdk.VorqaluxException
import com.vorqalux.sdk.VorqaluxReceiver
import com.vorqalux.sdk.VqStatus
import java.io.File
import java.nio.ByteBuffer
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit

/**
 * Fermetures natives en arrière-plan (fil `vq-ff1-fermeture`) : [VorqaluxReceiver.close] est BLOQUANT
 * (vidage du pipeline, décodages RaptorQ en cours) et ne doit jamais tourner sur le fil principal
 * (`ViewModel.onCleared`, risque d'ANR). Une ouverture suivante attend la fin des fermetures en
 * cours ([awaitIdle]) pour ne pas trouver le magasin encore pris (`E_STORE_IN_USE`).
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
 * Ce que [FastEngine] demande au récepteur du SDK. [VorqaluxReceiver] n'existe qu'avec sa bibliothèque
 * native : les essais JVM lui substituent un récepteur simulé pour les cas d'erreur.
 */
interface RxPort : AutoCloseable {
    /** Identité de la bibliothèque native (JSON), pour le journal. */
    val library: String
    fun submit(plane: ByteBuffer, width: Int, height: Int, rowStride: Int, info: VorqaluxReceiver.FrameInfo): VorqaluxReceiver.SubmitOutcome
    fun snapshotJson(): String
    fun confirm(sessionId: ByteArray)
    fun pause()
    fun resume()

    /** Finalisation, puis bilan JSON. */
    fun finalizeJson(): String
    fun setDeviceState(state: VorqaluxReceiver.DeviceState)
    fun startTrace(file: File, maxBytes: Long)
    fun stopTrace()
}

/** Le récepteur du SDK, source 0. */
private class SdkRxPort(private val rx: VorqaluxReceiver) : RxPort {
    override val library: String get() = Vorqalux.receiverInfoJson()

    override fun submit(plane: ByteBuffer, width: Int, height: Int, rowStride: Int, info: VorqaluxReceiver.FrameInfo) =
        rx.submitSourceFrame(0, plane, width, height, rowStride, info)

    override fun snapshotJson(): String = rx.snapshotJson()
    override fun confirm(sessionId: ByteArray) = rx.confirm(sessionId)
    override fun pause() = rx.pause()
    override fun resume() = rx.resume()

    override fun finalizeJson(): String {
        rx.complete()
        return rx.resultJson()
    }

    override fun setDeviceState(state: VorqaluxReceiver.DeviceState) = rx.setDeviceState(state)
    override fun startTrace(file: File, maxBytes: Long) = rx.startTrace(file, maxBytes)

    override fun stopTrace() {
        rx.stopTrace()
    }

    override fun close() = rx.close()
}

/**
 * Propriétaire du récepteur du SDK ([VorqaluxReceiver], un à la fois). Les appels qui peuvent faire des
 * E/S disque ([open], [close], [pause], [finalizeFile], traces) sont faits par l'appelant hors du fil
 * principal et hors du fil des images. [submit] est appelé par le fil des images : il n'attend jamais le
 * pipeline et ne prend aucun verrou Kotlin.
 *
 * Erreurs : [VorqaluxException], dont le `code` se lit par [com.vorqalux.receiver.core.NativeError].
 */
class FastEngine(
    storeDir: File,
    private val opener: (File, VorqaluxReceiver.Config) -> RxPort = { dir, c -> SdkRxPort(VorqaluxReceiver.open(dir, c)) },
    private val log: (String) -> Unit = { Log.i(TAG, it) },
) : FastSession(storeDir) {

    @Volatile
    private var rx: RxPort? = null

    val isOpen: Boolean get() = rx != null

    /** Ouvre la session (bloquant : ouverture du magasin, création des fils natifs). */
    @Synchronized
    fun open(config: FastConfig) {
        if (rx != null) return
        storeDir.mkdirs()
        resetMeter()
        val c = config.toSdkConfig()
        val r = opener(storeDir, c)
        rx = r
        log("session ouverte par le SDK : ${storeDir.name} ${c.advancedJson} budget ${c.diskBudgetBytes} ${r.library}")
    }

    /**
     * Ferme la session : pipeline vidé, décodages en cours terminés, données durables, magasin
     * libéré. BLOQUANT : jamais sur le fil principal (voir [NativeCloser]).
     */
    @Synchronized
    fun close() {
        val r = rx ?: return
        rx = null
        r.close()
        log("session fermée")
    }

    /**
     * Ferme la trace, puis la session. Une trace en erreur (`E_IO`, disque plein par exemple) ne doit pas
     * laisser le magasin ouvert : la session est fermée dans tous les cas, l'erreur de la trace vient après.
     */
    fun stopTraceAndClose() {
        try {
            stopTrace()
        } finally {
            close()
        }
    }

    /**
     * Soumet le plan Y (tampon DIRECT, lu pendant l'appel seulement). Rend un code de [FastCodes], 0 si
     * l'image est prise ; une erreur du SDK devient son code, jamais une exception sur le fil des images.
     * Une valeur négative ([timestampNs], [frameNumber], [droppedBefore]) veut dire « inconnue ».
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
        val r = rx
        val code = when {
            r == null -> NativeCore.E_CLOSED
            // Le SDK lit un plan Y serré et ne reçoit pas le pas de pixel : contrôlé ici.
            pixelStride != 1 -> NativeCore.E_INVALID_ARGUMENT
            else -> timed {
                try {
                    FastCodes.of(r.submit(yPlane, width, height, rowStride, frameInfo(timestampNs, frameNumber, droppedBefore)))
                } catch (e: VorqaluxException) {
                    e.code
                }
            }
        }
        codes.incrementAndGet(FastCodes.index(code))
        return code
    }

    override fun snapshotJson(): String? = rx?.snapshotJson()

    /** Accord pour le contenu [manifestId] (64 chiffres hexadécimaux). */
    fun confirm(manifestId: String) = requireOpen().confirm(sessionId(manifestId))

    /** Pause (BLOQUANTE : le pipeline natif se vide et tout est ingéré avant la pause). */
    fun pause() {
        rx?.pause()
    }

    /** Reprise : pipeline natif neuf (les états non émis pendant la pause ne sont pas des pertes). */
    fun resume() {
        rx?.resume()
    }

    /** Finalisation (bloquante) : arrêt définitif du pipeline, SHA-256 relu si complet. */
    fun finalizeFile(): FastFinal = FastFinal.parse(requireOpen().finalizeJson())

    override fun setDeviceState(state: DeviceState) {
        rx?.setDeviceState(state.toSdk())
    }

    /** Trace native, sans borne de taille : durée et poids restent ceux d'avant le SDK, qui borne par défaut. */
    fun startTrace(file: File) {
        file.parentFile?.mkdirs()
        requireOpen().startTrace(file, Long.MAX_VALUE)
    }

    /**
     * Ferme la trace. Le SDK dit aussi l'erreur d'une trace arrêtée depuis longtemps, que l'application n'a
     * jamais montrée : elle va au journal, comme celle d'une session perdue, déjà dite par l'écran ; seul l'échec
     * de cette fermeture-ci est levé.
     */
    fun stopTrace() {
        val r = rx ?: return
        val running = runCatching { snapshot()?.trace?.active }.getOrNull() ?: false
        try {
            r.stopTrace()
        } catch (e: VorqaluxException) {
            if (running) throw e
            log("trace native déjà arrêtée sur une erreur : ${sdkText(e)}")
        }
    }

    /** Sessions persistées du magasin FF1 (lecture seule, session ouverte ou non). */
    fun listSessions(): SessionList = SessionList.parse(VorqaluxReceiver.sessionsJson(storeDir))

    /**
     * Supprime la session [manifestId] du magasin FF1 (fichier final compris) ; session fermée exigée.
     * @return vrai si elle existait.
     */
    fun deleteSession(manifestId: String): Boolean {
        if (rx != null) throw VorqaluxException(VqStatus.E_STORE_IN_USE, "fermer la session rapide avant suppression")
        return try {
            VorqaluxReceiver.deleteSession(storeDir, sessionId(manifestId))
            true
        } catch (e: VorqaluxException) {
            if (e.code != VqStatus.E_UNKNOWN_SESSION) throw e
            false
        }
    }

    private fun requireOpen(): RxPort =
        rx ?: throw VorqaluxException(VqStatus.E_NO_ACTIVE_SESSION, "aucune session rapide ouverte")

    companion object {
        private const val TAG = "VQ-Fast"

        /** Renseignements d'une image pour le SDK, qui refuse une valeur négative : `null` si inconnue. */
        fun frameInfo(timestampNs: Long, frameNumber: Long, droppedBefore: Int) = VorqaluxReceiver.FrameInfo().apply {
            this.timestampNs = timestampNs.takeIf { it >= 0 }
            this.frameNumber = frameNumber.takeIf { it >= 0 }
            this.droppedBefore = droppedBefore.takeIf { it >= 0 }?.toLong()
        }

        /** Identifiant de session du SDK (32 octets) d'un identifiant de manifeste (64 chiffres hexadécimaux). */
        fun sessionId(manifestId: String): ByteArray {
            val hex = manifestId.trim()
            if (hex.length != 64 || hex.any { Character.digit(it, 16) < 0 || it > 'f' }) {
                throw VorqaluxException(VqStatus.E_INVALID_ARGUMENT, "manifest_id : 64 chiffres hexadécimaux attendus")
            }
            return ByteArray(32) { hex.substring(2 * it, 2 * it + 2).toInt(16).toByte() }
        }
    }
}
