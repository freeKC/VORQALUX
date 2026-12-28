package com.vorqalux.sdk.internal

import java.nio.ByteBuffer

/**
 * Fonctions natives de RÉCEPTION (bibliothèque `vorqalux_rx`, symboles
 * `Java_com_vorqalux_sdk_internal_RxNative_*`, ABI 3.3 EXPÉRIMENTALE, ADR 0018). Interne au SDK :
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
