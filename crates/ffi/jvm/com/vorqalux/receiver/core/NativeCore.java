package com.vorqalux.receiver.core;

import java.nio.ByteBuffer;

/**
 * Miroir Java de {@code crates/ffi/kotlin/NativeCore.kt} pour le banc JNI hors Android
 * (JVM du PC, ou ART via app_process sur le téléphone). Mêmes symboles JNI : méthodes
 * statiques de la classe {@code com.vorqalux.receiver.core.NativeCore}, identiques à ce que
 * génère {@code @JvmStatic external fun} dans un {@code object} Kotlin.
 */
public final class NativeCore {
    private NativeCore() {}

    static {
        System.loadLibrary("vq_ffi");
    }

    public static final int ABI_VERSION = 2;
    /** Version mineure attendue (champ {@code abi_minor}) : sources multiples. */
    public static final int ABI_MINOR = 2;
    /** Sources multiples : image ignorée sans copie, source en veille (pas une erreur). */
    public static final int FAST_SKIPPED_STANDBY = 1;
    public static final int E_INVALID_HANDLE = -1;
    public static final int E_INVALID_ARGUMENT = -2;
    public static final int E_BUFFER_TOO_SMALL = -3;
    public static final int E_BUSY = -4;
    public static final int E_PAUSED = -5;
    public static final int E_CLOSED = -6;
    public static final int E_BACKLOG_FULL = -7;
    public static final int E_INTERNAL = -8;
    /** Profil rapide : image acceptée par {@link #nativeFastSubmitFrame}. */
    public static final int FAST_ACCEPTED = 0;
    /** Profil rapide : file d'entrée pleine, image refusée (règle (1)). */
    public static final int E_QUEUE_FULL = -9;
    /** Sources multiples : source inconnue ou arrêtée. */
    public static final int E_UNKNOWN_SOURCE = -10;

    public static native String nativeVersion();
    public static native long nativeCreate(String storeDir, String configJson);
    public static native void nativeDestroy(long handle);
    public static native int nativeProcessFrame(long handle, ByteBuffer yPlane, int width, int height,
            int rowStride, int pixelStride, int rotationDeg, long timestampNs, long exposureNs, int iso,
            long frameDurationNs, long readoutSkewNs);
    public static native String nativeSnapshotJson(long handle);
    public static native void nativeConfirm(long handle, String manifestIdHex);
    public static native void nativeReject(long handle, String manifestIdHex);
    public static native void nativeResumeSession(long handle, String manifestIdHex);
    public static native void nativePause(long handle);
    public static native void nativeResume(long handle);
    public static native void nativeFlush(long handle);
    public static native String nativeFinalize(long handle);
    public static native void nativeSetThermalStatus(long handle, int status);
    public static native void nativeStartTrace(long handle, String path);
    public static native void nativeStopTrace(long handle);
    public static native void nativeStartFrameDump(long handle, String dir, int everyN, int maxFrames, long maxBytes);
    public static native void nativeStopFrameDump(long handle);
    public static native String nativeListSessionsJson(String storeDir);
    public static native boolean nativeDeleteSession(String storeDir, String manifestIdHex);

    // Contenu livré (ABI 2.6, ADR 0019) : JSON vorqalux-delivered-1, sans poignée.
    public static native String nativeClassifyDelivered(String name, byte[] bytes);

    // Profil rapide FF1 (ABI 2, lot L8).
    public static native long nativeFastCreate(String storeDir, String configJson);
    public static native void nativeFastDestroy(long handle);
    public static native int nativeFastSubmitFrame(long handle, ByteBuffer yPlane, int width, int height,
            int rowStride, int pixelStride, long timestampNs, long frameNumber, int droppedBefore);
    public static native String nativeFastSnapshotJson(long handle);
    public static native void nativeFastConfirm(long handle, String manifestIdHex);
    public static native void nativeFastPause(long handle);
    public static native void nativeFastResume(long handle);
    public static native String nativeFastFinalize(long handle);
    public static native void nativeFastSetDeviceState(long handle, String deviceJson);
    public static native void nativeFastStartTrace(long handle, String path);
    public static native void nativeFastStopTrace(long handle);
    public static native void nativeFastDeclareSource(long handle, int sourceIndex, String sourceJson);
    public static native int nativeFastSubmitFrameSource(long handle, int sourceIndex, ByteBuffer yPlane,
            int width, int height, int rowStride, int pixelStride, long timestampNs, long exposureNs,
            int iso, long rollingShutterSkewNs, long captureNumber, int generation);
    public static native void nativeFastStopSource(long handle, int sourceIndex);
}
