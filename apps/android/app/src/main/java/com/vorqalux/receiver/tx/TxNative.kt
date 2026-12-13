package com.vorqalux.receiver.tx

import java.nio.ByteBuffer

/**
 * Pont JNI vers la bibliothèque d'ÉMISSION expérimentale `libvq_ffi_tx.so` (crate Rust
 * `crates/ffi-tx`, au-dessus de la façade `vorqalux-tx`). Bibliothèque DISTINCTE du récepteur
 * (`libvq_ffi.so`, [com.vorqalux.receiver.core.NativeCore]) : aucune n'est nécessaire à l'autre.
 *
 * Contrat figé par les symboles `Java_com_vorqalux_receiver_tx_TxNative_<méthode>` (14) : le
 * paquet, la classe, les noms, l'ordre et les types des paramètres ne changent pas sans changer
 * la bibliothèque. Version de l'interface : [TX_ABI_VERSION] (champ `tx_abi` de [nativeVersion]).
 *
 * Règles :
 * - aucune panique Rust ne traverse : les erreurs deviennent des exceptions dont le message
 *   commence par un code entre crochets (`[INVALID_ARGUMENT]`, `[INVALID_STATE]`,
 *   `[INVALID_HANDLE]`, `[CANCELLED]`, `[IO]`, `[EMISSION]`, `[INTERNAL]`), sauf pour les quatre
 *   appels de la boucle de présentation ([nativeStage], [nativeCommit], [nativeOnVsync],
 *   [nativeStop]) qui rendent un code (négatif en cas d'erreur, [E_INVALID_HANDLE]…) ;
 * - une poignée est un identifiant opaque (> 0), jamais un pointeur ;
 * - [nativePrepareFile], [nativeStart], [nativeFinish] et [nativeDestroy] peuvent durer (lecture
 *   du fichier, géométries, attente de la fin du pré-calcul) : jamais sur le fil principal ;
 *   [nativeStop], [nativeCancel] et [nativeProgressJson] sont immédiats et sans verrou ;
 *   [nativePreview] est un calcul court, sans poignée ;
 * - la ZONE donnée à [nativePreview] et [nativeStart] est la place disponible pour la trame
 *   (pixels physiques) ; la trame émise, son origine dans la zone, le module et au besoin le
 *   programme sont décidés par la règle partagée de la façade (objet `fit` des réponses) ;
 * - aucun réseau ; l'émetteur est aveugle (aucune information de réception).
 */
object TxNative {
    const val TX_ABI_VERSION: Int = 2

    /** Formats du tampon de [nativeStage]. */
    const val PIXEL_LUMA8: Int = 1
    const val PIXEL_RGBA8888: Int = 4

    /** Codes de [nativeStage]. */
    const val STAGE_NOT_READY: Int = 0
    const val STAGE_STAGED: Int = 1
    const val STAGE_ENDED: Int = 2
    const val STAGE_STOPPED: Int = 3
    const val STAGE_BUSY: Int = 4

    /** Codes de [nativeOnVsync]. */
    const val VSYNC_KEEP: Int = 0
    const val VSYNC_SHOW: Int = 1
    const val VSYNC_FINISHED: Int = 2
    const val VSYNC_STOPPED: Int = 3
    const val VSYNC_UNDERFLOW: Int = 4
    const val VSYNC_NOT_STARTED: Int = 5

    /** Codes d'erreur (négatifs) de la boucle de présentation. */
    const val E_INVALID_HANDLE: Int = -1
    const val E_INVALID_ARGUMENT: Int = -2
    const val E_INVALID_STATE: Int = -3
    const val E_EMISSION: Int = -4
    const val E_INTERNAL: Int = -9

    /** Identité de la bibliothèque (JSON : `crate`, `version`, `tx_abi`, `txlog_format`). */
    @JvmStatic external fun nativeVersion(): String

    /** Ancre l'horloge native sur `System.nanoTime()` (base des instants de `Choreographer`). */
    @JvmStatic external fun nativeSetClockAnchor(hostNanoTime: Long)

    /** Nouvelle poignée d'émission (vide). */
    @JvmStatic external fun nativeCreate(): Long

    /** Arrête, attend la fin du pré-calcul, ferme le journal et libère la poignée. */
    @JvmStatic external fun nativeDestroy(handle: Long)

    /** Prépare le fichier (SHA-256, Merkle) ; rend le JSON de la préparation. Appel long. */
    @JvmStatic external fun nativePrepareFile(handle: Long, path: String): String

    /** Progression de la préparation : `{"done":…, "total":…}` (octets). */
    @JvmStatic external fun nativeProgressJson(handle: Long): String

    /** Annule la préparation en cours. */
    @JvmStatic external fun nativeCancel(handle: Long)

    /**
     * Prévisualisation sans poignée, sans préparation ni émission : réglages
     * ([TxSettings.toNativeJson]) et zone ([TxZone.zoneJson]) ; rend `{"ok", "error", "fit"}` :
     * la trame que [nativeStart] émettrait dans cette zone, ou le refus motivé (`ok` faux, jamais
     * d'exception pour un refus). Calcul court.
     */
    @JvmStatic external fun nativePreview(settingsJson: String?, screenJson: String): String

    /**
     * Démarre l'émission : réglages ([TxSettings.toNativeJson]), ZONE ([TxZone.zoneJson] :
     * `width`, `height` de la zone en pixels physiques, `refresh_hz` mesurée, `mode_hz`, `label`),
     * chemin du journal (null : sans journal). Rend le JSON du démarrage (zone, trame effective
     * `frame_width` × `frame_height` à l'origine `origin_x`, `origin_y` de la zone, tenue, objet
     * `fit` de la règle, avertissements…). Appel long.
     */
    @JvmStatic external fun nativeStart(handle: Long, settingsJson: String?, screenJson: String, txlogPath: String?): String

    /**
     * Écrit l'état suivant dans le `ByteBuffer` DIRECT [dst] ([PIXEL_RGBA8888] : R = V = B, A = 255,
     * disposition de `Bitmap.Config.ARGB_8888`) ; [timeoutMs] > 0 : attente bornée (amorçage).
     * L'appelant n'accède pas à [dst] pendant l'appel. L'état est RÉSERVÉ jusqu'à [nativeCommit].
     * Rend un code `STAGE_*` ou négatif. Le verrou natif n'est pas tenu pendant la copie : à
     * appeler depuis un fil de travail, jamais depuis le fil de présentation.
     */
    @JvmStatic external fun nativeStage(handle: Long, dst: ByteBuffer, pixelFormat: Int, timeoutMs: Long): Int

    /** L'image de [nativeStage] est copiée dans l'image d'affichage : elle devient montrable. Rend 1, 0, ou négatif. */
    @JvmStatic external fun nativeCommit(handle: Long): Int

    /** Un rafraîchissement, instant de la synchronisation verticale (`System.nanoTime`). Rend `VSYNC_*` ou négatif. */
    @JvmStatic external fun nativeOnVsync(handle: Long, frameTimeNanos: Long): Int

    /** Arrêt IMMÉDIAT (sans verrou, appelable du fil principal) : plus aucun état écrit ni montré. */
    @JvmStatic external fun nativeStop(handle: Long): Int

    /** Arrête (si besoin), attend la fin du pré-calcul et rend le bilan JSON. Appel bloquant. */
    @JvmStatic external fun nativeFinish(handle: Long, stoppedBy: String?): String
}

/** Chargement de la bibliothèque d'émission, une fois par processus. */
object TxNativeLoader {
    @Volatile private var state: Result<String>? = null

    /** Charge `libvq_ffi_tx.so` et ancre l'horloge ; rend la version JSON ou l'erreur. */
    @Synchronized
    fun load(): Result<String> {
        state?.let { return it }
        val r = runCatching {
            System.loadLibrary("vq_ffi_tx")
            TxNative.nativeSetClockAnchor(System.nanoTime())
            TxNative.nativeVersion()
        }
        state = r
        return r
    }
}
