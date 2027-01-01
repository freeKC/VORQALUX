package com.vorqalux.sdk

import com.vorqalux.sdk.internal.RxNative
import com.vorqalux.sdk.internal.TxNative
import java.io.File
import java.lang.ref.PhantomReference
import java.lang.ref.ReferenceQueue
import java.util.Collections

/**
 * SDK Kotlin de VORQALUX (paquet `com.vorqalux.sdk`, première version publiée : 0.1.0,
 * EXPÉRIMENTALE) : transfert de fichiers par la lumière d'un écran vers une caméra, sans canal
 * retour ni réseau.
 *
 * - [VorqaluxReceiver] : réception (bibliothèque native `vorqalux_rx`) ;
 * - [VorqaluxSender] : émission (bibliothèque native `vorqalux_tx`).
 *
 * Une application peut n'embarquer qu'un sens : chaque classe ne charge que sa bibliothèque, au
 * premier emploi, et vérifie son ABI ([ABI_MAJOR].[ABI_MINOR], expérimentale). Les erreurs
 * natives deviennent des [VorqaluxException] portant un code de [VqStatus].
 *
 * Fils : chaque objet est sûr entre fils ; les méthodes BLOQUANTES (préparation, pause,
 * finalisation, fermeture) ne s'appellent jamais depuis le fil d'interface. Le détail est dans la
 * documentation de chaque classe.
 */
object Vorqalux {
    /** Majeur de l'ABI attendue (un seul espace de numéros avec l'interface C `vorqalux.h`). */
    val ABI_MAJOR: Int
        @JvmStatic get() = 3

    /**
     * Mineur minimal attendu : 3.5, première ABI qui connaît la reprise automatique d'un contenu déjà
     * accepté ([VorqaluxReceiver.Config.askBeforeResume]). Une bibliothèque plus ancienne est refusée au premier emploi (`E_ABI_MISMATCH`).
     */
    val ABI_MINOR: Int
        @JvmStatic get() = 5

    /**
     * Propriété système (JVM de bureau, essais) : dossier des bibliothèques natives ; absente,
     * `System.loadLibrary` (Android : bibliothèques `jniLibs/<abi>/` de l'APK ou de l'AAR).
     */
    const val NATIVE_DIR_PROPERTY = "vorqalux.sdk.native.dir"

    @Volatile private var rxLoaded = false
    @Volatile private var txLoaded = false

    private fun load(base: String) {
        val dir = System.getProperty(NATIVE_DIR_PROPERTY)
        if (!dir.isNullOrEmpty()) {
            System.load(File(dir, System.mapLibraryName(base)).absolutePath)
        } else {
            System.loadLibrary(base)
        }
    }

    /** Charge `vorqalux_rx` et vérifie son ABI (une fois). */
    @Synchronized
    @Throws(VorqaluxException::class)
    @JvmSynthetic
    internal fun loadRx() {
        if (rxLoaded) return
        load("vorqalux_rx")
        requireRxAbi(ABI_MINOR)
        rxLoaded = true
    }

    /** Refuse la bibliothèque de réception chargée si son ABI est plus ancienne que [ABI_MAJOR].[minMinor]. */
    @JvmSynthetic
    internal fun requireRxAbi(minMinor: Int) {
        val s = RxNative.nativeCheckAbi(ABI_MAJOR, minMinor)
        if (s != VqStatus.OK) throw VorqaluxException(s, RxNative.nativeLastError() ?: "ABI")
    }

    /** Charge `vorqalux_tx` et vérifie son ABI (une fois). */
    @Synchronized
    @Throws(VorqaluxException::class)
    @JvmSynthetic
    internal fun loadTx() {
        if (txLoaded) return
        load("vorqalux_tx")
        requireTxAbi(ABI_MINOR)
        txLoaded = true
    }

    /** Comme [requireRxAbi], pour la bibliothèque d'émission. */
    @JvmSynthetic
    internal fun requireTxAbi(minMinor: Int) {
        val s = TxNative.nativeCheckAbi(ABI_MAJOR, minMinor)
        if (s != VqStatus.OK) throw VorqaluxException(s, TxNative.nativeLastError() ?: "ABI")
    }

    /** Identité de la bibliothèque de réception (JSON : version, ABI, `experimental`). */
    @JvmStatic
    @Throws(VorqaluxException::class)
    fun receiverInfoJson(): String {
        loadRx()
        return RxNative.nativeEngineInfoJson() ?: throw rxError()
    }

    /** Identité de la bibliothèque d'émission (JSON). */
    @JvmStatic
    @Throws(VorqaluxException::class)
    fun senderInfoJson(): String {
        loadTx()
        return TxNative.nativeEngineInfoJson() ?: throw txError()
    }

    @JvmSynthetic
    internal fun rxError(status: Int = RxNative.nativeLastStatus()): VorqaluxException =
        VorqaluxException(status, RxNative.nativeLastError() ?: "")

    @JvmSynthetic
    internal fun txError(status: Int = TxNative.nativeLastStatus()): VorqaluxException =
        VorqaluxException(status, TxNative.nativeLastError() ?: "")
}

/**
 * Erreur native : [code] est une valeur négative de [VqStatus] (table stable de `vorqalux.h`) ;
 * le message, en français, n'est pas contractuel.
 */
class VorqaluxException(val code: Int, message: String) :
    RuntimeException("$message (code $code, ${VqStatus.name(code)})")

/**
 * Codes de retour de la table unique (miroir COMPLET des macros `VQ_*` de `vorqalux.h`, contrôlé
 * contre la table Rust par `crates/capi/rx/src/entete.rs`). Un code inconnu de cette version du SDK
 * peut être rendu par une bibliothèque plus récente : [name] rend alors `INCONNU`.
 */
object VqStatus {
    const val OK = 0
    const val NO_EVENT = 1
    const val IN_PROGRESS = 2
    const val SKIPPED = 3
    const val E_INVALID_HANDLE = -1
    const val E_INVALID_ARGUMENT = -2
    const val E_BUFFER_TOO_SMALL = -3
    const val E_BUSY = -4
    const val E_PAUSED = -5
    const val E_CLOSED = -6
    const val E_BACKLOG_FULL = -7
    const val E_INTERNAL = -8
    const val E_QUEUE_FULL = -9
    const val E_INVALID_STATE = -10
    const val E_STORE_IN_USE = -11
    const val E_IO = -12
    const val E_INVALID_CONFIG = -13
    const val E_UNKNOWN_SESSION = -14
    const val E_FILE_TOO_LARGE = -15
    const val E_INSUFFICIENT_STORAGE = -16
    const val E_FINAL_HASH_MISMATCH = -17
    const val E_OUT_OF_MEMORY = -18
    const val E_CORRUPT = -19
    const val E_EXPERIMENTAL_DISABLED = -20
    const val E_ABI_MISMATCH = -21
    const val E_NOT_COMPLETE = -22
    const val E_NO_ACTIVE_SESSION = -23
    const val E_TAG_COLLISION = -24
    const val E_SUSPENDED = -25
    const val E_UNSUPPORTED_FAMILY = -26
    const val E_HALTED = -27
    const val E_CANCELLED = -28
    const val E_EMISSION = -29

    private val names: Map<Int, String> = mapOf(
        OK to "OK", NO_EVENT to "NO_EVENT", IN_PROGRESS to "IN_PROGRESS", SKIPPED to "SKIPPED",
        E_INVALID_HANDLE to "E_INVALID_HANDLE", E_INVALID_ARGUMENT to "E_INVALID_ARGUMENT",
        E_BUFFER_TOO_SMALL to "E_BUFFER_TOO_SMALL", E_BUSY to "E_BUSY", E_PAUSED to "E_PAUSED",
        E_CLOSED to "E_CLOSED", E_BACKLOG_FULL to "E_BACKLOG_FULL", E_INTERNAL to "E_INTERNAL",
        E_QUEUE_FULL to "E_QUEUE_FULL", E_INVALID_STATE to "E_INVALID_STATE",
        E_STORE_IN_USE to "E_STORE_IN_USE", E_IO to "E_IO", E_INVALID_CONFIG to "E_INVALID_CONFIG",
        E_UNKNOWN_SESSION to "E_UNKNOWN_SESSION", E_FILE_TOO_LARGE to "E_FILE_TOO_LARGE",
        E_INSUFFICIENT_STORAGE to "E_INSUFFICIENT_STORAGE",
        E_FINAL_HASH_MISMATCH to "E_FINAL_HASH_MISMATCH", E_OUT_OF_MEMORY to "E_OUT_OF_MEMORY",
        E_CORRUPT to "E_CORRUPT", E_EXPERIMENTAL_DISABLED to "E_EXPERIMENTAL_DISABLED",
        E_ABI_MISMATCH to "E_ABI_MISMATCH", E_NOT_COMPLETE to "E_NOT_COMPLETE",
        E_NO_ACTIVE_SESSION to "E_NO_ACTIVE_SESSION", E_TAG_COLLISION to "E_TAG_COLLISION",
        E_SUSPENDED to "E_SUSPENDED", E_UNSUPPORTED_FAMILY to "E_UNSUPPORTED_FAMILY",
        E_HALTED to "E_HALTED", E_CANCELLED to "E_CANCELLED", E_EMISSION to "E_EMISSION",
    )

    /** Nom d'un code (`INCONNU` pour une valeur que cette version ne connaît pas). */
    @JvmStatic
    fun name(code: Int): String = names[code] ?: "INCONNU"

    /** Tous les codes connus (essais). */
    @JvmSynthetic
    internal fun all(): Map<Int, String> = names
}

/**
 * Filet de sécurité des objets natifs : si une application oublie `close()`, la poignée est
 * détruite quand l'objet Kotlin est récupéré (référence fantôme, fil démon). `java.lang.ref.Cleaner`
 * n'existe sous Android qu'à partir de l'API 33 ; ce mécanisme marche dès l'API 26. Ce n'est
 * qu'un secours : la fermeture explicite (`use { … }`) reste la règle (magasin libéré au bon moment).
 */
internal object NativeCleaner {
    private class Ref(owner: Any, val action: () -> Unit, queue: ReferenceQueue<Any>) :
        PhantomReference<Any>(owner, queue)

    private val queue = ReferenceQueue<Any>()
    private val live: MutableSet<Ref> = Collections.synchronizedSet(HashSet())

    init {
        Thread({
            while (true) {
                val r = try {
                    queue.remove() as Ref
                } catch (_: InterruptedException) {
                    continue
                }
                live.remove(r)
                try {
                    r.action()
                } catch (_: Throwable) {
                    // Secours seulement : une erreur de fermeture n'arrête pas le fil.
                }
            }
        }, "vorqalux-nettoyage").apply { isDaemon = true }.start()
    }

    /** Appelle [action] (qui ne doit PAS retenir [owner]) quand [owner] est récupéré. */
    fun register(owner: Any, action: () -> Unit) {
        live.add(Ref(owner, action, queue))
    }
}
