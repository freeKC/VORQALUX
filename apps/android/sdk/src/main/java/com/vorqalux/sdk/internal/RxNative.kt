package com.vorqalux.sdk.internal

import java.nio.ByteBuffer

/**
 * Fonctions natives de RÉCEPTION (bibliothèque `vorqalux_rx`, symboles
 * `Java_com_vorqalux_sdk_internal_RxNative_*`, ABI 3.5 EXPÉRIMENTALE, ADR 0018). Interne au SDK :
 * les applications emploient [com.vorqalux.sdk.VorqaluxReceiver].
 *
 * Aucune de ces fonctions ne lève d'exception : un code négatif de la table unique
 * ([com.vorqalux.sdk.VqStatus]) ou `null` signale une erreur, dont le code et le message se lisent
 * ensuite par [nativeLastStatus] et [nativeLastError] (par fil).
 */
internal object RxNative {
    @JvmStatic external fun nativeAbiVersion(): Int
    @JvmStatic external fun nativeCheckAbi(major: Int, minMinor: Int): Int
    @JvmStatic external fun nativeLastStatus(): Int
    @JvmStatic external fun nativeLastError(): String?
    @JvmStatic external fun nativeEngineInfoJson(): String?

    /** [consent] : `VQRX_CONSENT_*` (2, reprise automatique d'un contenu déjà accepté : depuis l'ABI 3.5). */
    @JvmStatic external fun nativeOpen(
        storageRoot: String,
        consent: Int,
        diskBudget: Long,
        maxFileSize: Long,
        expectedSha256: ByteArray?,
        advancedJson: String?,
    ): Long

    @JvmStatic external fun nativeDestroy(handle: Long): Int

    @JvmStatic external fun nativeSubmitFrame(
        handle: Long,
        plane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        timestampNs: Long,
        frameNumber: Long,
        present: Int,
    ): Int

    /**
     * Déclare une source : champs de `vqrx_source_config` (0 : défaut ; [standby] : `VQRX_STANDBY_*`).
     * BLOQUANTE. Depuis l'ABI 3.4, comme les cinq fonctions suivantes qui le disent.
     */
    @JvmStatic external fun nativeDeclareSource(handle: Long, source: Int, frontThreads: Int, ldpcThreads: Int, standby: Int): Int

    /**
     * Image d'une source (3.4). [present] : masque `VQRX_FRAME_HAS_*` de [timestampNs], [frameNumber],
     * [droppedBefore] ; [observed] : masque `VQRX_OBSERVATION_HAS_*` de [generation], [exposureNs],
     * [iso].
     */
    @JvmStatic external fun nativeSubmitSourceFrame(
        handle: Long,
        source: Int,
        plane: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        timestampNs: Long,
        frameNumber: Long,
        droppedBefore: Long,
        present: Int,
        generation: Long,
        exposureNs: Long,
        iso: Int,
        observed: Int,
    ): Int

    /** Arrête une source (3.4). BLOQUANTE. */
    @JvmStatic external fun nativeStopSource(handle: Long, source: Int): Int

    /** État de l'appareil, objet JSON de `vqrx_set_device_state` (3.4). */
    @JvmStatic external fun nativeSetDeviceState(handle: Long, deviceJson: String): Int

    /** Trace locale dans le fichier [path], créé ou remplacé, de [maxBytes] octets au plus (0 : défaut ; 3.4). BLOQUANTE. */
    @JvmStatic external fun nativeStartTrace(handle: Long, path: String, maxBytes: Long): Int

    /** Ferme la trace en cours (3.4) ; rend `VQRX_TRACE_*` ou un code négatif. BLOQUANTE. */
    @JvmStatic external fun nativeStopTrace(handle: Long): Int

    @JvmStatic external fun nativePendingOffer(
        handle: Long,
        sessionId: ByteArray,
        fileSha256: ByteArray,
        numbers: LongArray,
    ): String?

    @JvmStatic external fun nativeConfirm(handle: Long, sessionId: ByteArray): Int
    @JvmStatic external fun nativeProgress(handle: Long, out: LongArray): Int
    @JvmStatic external fun nativeSnapshotJson(handle: Long): String?
    @JvmStatic external fun nativePause(handle: Long): Int
    @JvmStatic external fun nativeResume(handle: Long): Int
    @JvmStatic external fun nativeFinalize(handle: Long, out: LongArray, sha256: ByteArray, sessionId: ByteArray): Int
    @JvmStatic external fun nativeResultJson(handle: Long): String?
    @JvmStatic external fun nativeFinalPath(handle: Long): String?

    /**
     * Sens d'un fichier livré et vérifié : la réponse JSON de `vqrx_classify_delivered` (schéma
     * `vorqalux-delivered-1`), sans poignée ; [head] : le fichier entier, ou ses 65 537 premiers octets
     * au moins. Depuis l'ABI 3.3.
     */
    @JvmStatic external fun nativeClassifyDelivered(name: String, head: ByteArray): String?

    @JvmStatic external fun nativeSessionsJson(storageRoot: String): String?
    @JvmStatic external fun nativeDeleteSession(storageRoot: String, sessionId: ByteArray): Int
}
