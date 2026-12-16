package com.vorqalux.sdk.internal

import java.nio.ByteBuffer

/**
 * Fonctions natives d'ÉMISSION (bibliothèque `vorqalux_tx`, symboles
 * `Java_com_vorqalux_sdk_internal_TxNative_*`, ABI 3.0 EXPÉRIMENTALE, ADR 0018). Interne au SDK :
 * les applications emploient [com.vorqalux.sdk.VorqaluxSender]. Mêmes règles que [RxNative] :
 * aucune exception, codes négatifs ou `null`, dernier code et dernier message par fil.
 */
internal object TxNative {
    @JvmStatic external fun nativeAbiVersion(): Int
    @JvmStatic external fun nativeCheckAbi(major: Int, minMinor: Int): Int
    @JvmStatic external fun nativeLastStatus(): Int
    @JvmStatic external fun nativeLastError(): String?
    @JvmStatic external fun nativeEngineInfoJson(): String?
    @JvmStatic external fun nativeSetClockAnchor(hostNowNs: Long): Int
    @JvmStatic external fun nativeCreate(): Long
    @JvmStatic external fun nativeDestroy(handle: Long): Int

    @JvmStatic external fun nativePrepareFile(
        handle: Long,
        path: String,
        numbers: LongArray,
        sha256: ByteArray,
        sessionId: ByteArray,
    ): Int

    @JvmStatic external fun nativePrepareBytes(
        handle: Long,
        name: String,
        data: ByteArray,
        numbers: LongArray,
        sha256: ByteArray,
        sessionId: ByteArray,
    ): Int

    @JvmStatic external fun nativePrepareProgress(handle: Long, out: LongArray): Int
    @JvmStatic external fun nativeCancel(handle: Long): Int

    @JvmStatic external fun nativePreviewJson(
        settingsJson: String?,
        width: Int,
        height: Int,
        refreshHz: Double,
        modeHz: Double,
        label: String?,
    ): String?

    @JvmStatic external fun nativeStart(
        handle: Long,
        settingsJson: String?,
        width: Int,
        height: Int,
        refreshHz: Double,
        modeHz: Double,
        label: String?,
        txlogPath: String?,
        out: LongArray,
    ): Int

    @JvmStatic external fun nativeStartJson(handle: Long): String?
    @JvmStatic external fun nativeStage(handle: Long, dst: ByteBuffer, pixelFormat: Int, timeoutMs: Int): Int
    @JvmStatic external fun nativeCommit(handle: Long): Int
    @JvmStatic external fun nativeOnVsync(handle: Long, frameTimeNanos: Long): Int
    @JvmStatic external fun nativeHalt(handle: Long): Int
    @JvmStatic external fun nativeFinishJson(handle: Long, stoppedBy: String?): String?
}
