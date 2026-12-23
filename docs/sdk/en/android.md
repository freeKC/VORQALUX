# Android

The Kotlin SDK, `com.vorqalux.sdk`, is a first draft: it sends and receives a file on a PC's JVM,
but no app uses it yet and it does not ship the native libraries for a phone. This page shows the
code that works today, what is missing before an app can depend on it, and what the VORQALUX app
itself uses in the meantime.

[Overview](index.md) · [Rust](rust.md) · [C and C++](c-cpp.md) · Android · [Web](web.md) ·
[Other platforms](other-platforms.md) · [Protocol](protocol.md) · [Reference](reference.md)

## Status

| | Emission | Reception |
|---|---|---|
| Kotlin SDK `com.vorqalux.sdk` (`apps/android/sdk`) | In progress: `VorqaluxSender`, tested on a PC's JVM | In progress: `VorqaluxReceiver`, tested on a PC's JVM |
| VORQALUX app (version 0.3.4, on Google Play since 2026-12-20) | Internal JNI bridge `libvq_ffi_tx.so`, class `com.vorqalux.receiver.tx.TxNative` | Internal JNI bridge `libvq_ffi.so`, class `com.vorqalux.receiver.core.NativeCore` |

The SDK calls the same libraries as the C interface, `vorqalux_rx` and `vorqalux_tx`, through JNI,
with the same experimental ABI 3.2 and the same error codes ([c-cpp.md](c-cpp.md)). The app's own
bridges are tied to its package names and will go once the app moves to the SDK.

Since 2026-12-20, part of this binding belongs to the ABI of `vorqalux_rx`: the name of the
reception class `com.vorqalux.sdk.internal.RxNative` (hence the names of the
`Java_com_vorqalux_sdk_internal_RxNative_*` symbols the library exports), the JNI signature of
each of its functions, and the fact that its handles are those of the `vqrx_` functions of the
same library, so that a receiver opened through one can be used through the other. They carry
the same major.minor ABI number as the C functions and follow the same rule. Today, while
`VQ_ABI_EXPERIMENTAL` is 1, a minor version may still change a signature, of `RxNative` as of a
`vqrx_` function, and any change is announced by the ABI number and in the changelog; once the
experimental marker is lifted, a minor version will only add functions, here as in C. Despite the
word `internal` in the package, an app can compile
`apps/android/sdk/src/main/java/com/vorqalux/sdk/internal/RxNative.kt` as it is, taken at a given
tag, and rely on `vqrx_check_abi` (or `nativeCheckAbi`), which refuses a library of another major
version or of an older minor one. A test checks that the Kotlin declarations and the Rust
functions have the same names and JNI types. Since ABI 3.1 it also compares them with a frozen
list, `crates/capi/rx/jni_rxnative.txt`: the symbol and JNI signature of each of the 19 functions
of `RxNative`. A signature change, even one made on both sides at once, therefore fails the test
until the list is edited by hand, together with the ABI number and the changelog. `TxNative` has
no frozen list. Versions 3.1 and 3.2 changed no function of `RxNative`. The shared handles are read in the
code; this project has not built `libvorqalux_rx.so` for
Android, so it has not tried them on a device.

## What works today

This is the SDK's JVM test: it sends a 100 000-byte file and receives it in the same process, state
by state, as a perfect camera would. The assertions are the test's; `settings` is a JSON object of
emission settings defined in the test class. The `sdk_jvm` step of `tools/ci.sh` runs it.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/SdkJvmTest.kt from="VorqaluxSender.setClockAnchor(System.nanoTime())" to="rx.close()" -->
```kotlin
        VorqaluxSender.setClockAnchor(System.nanoTime())
        val tx = VorqaluxSender.create()
        val prepared = tx.prepareBytes("source.bin", source)
        assertEquals(100_000L, prepared.fileSize)
        assertArrayEquals(sha256(source), prepared.fileSha256)
        val info = tx.start(settings, VorqaluxSender.Surface(1280, 800, 120.0, label = "essai JVM"))
        assertEquals(1280, info.frameWidth)
        assertEquals(6, info.hold)
        assertTrue(tx.startJson().startsWith("{"))
        val rx = VorqaluxReceiver.open(
            store,
            VorqaluxReceiver.Config(diskBudgetBytes = 1L shl 30, advancedJson = """{"input_queue": 4096, "degrade": false}"""),
        )
        val size = info.frameWidth * info.frameHeight
        var pending = ByteBuffer.allocateDirect(size)
        var shown = ByteBuffer.allocateDirect(size)
        var staged = false
        var t = 1_000_000_000L
        var states = 0
        var offer: VorqaluxReceiver.Offer? = null
        while (states < 400) {
            if (!staged) {
                assertEquals(VorqaluxSender.StageOutcome.STAGED, tx.stage(pending, VorqaluxSender.BufferFormat.Y8, 60_000))
                staged = tx.commit()
            }
            if (tx.onVsync(t) == VorqaluxSender.VsyncAction.SHOW) {
                val x = shown
                shown = pending
                pending = x
                staged = false
                states++
                assertEquals(VorqaluxReceiver.SubmitOutcome.ACCEPTED, rx.submitFrame(shown, info.frameWidth, info.frameHeight, info.frameWidth, t, states.toLong()))
                // Cadence de l'essai : chaque image est traitée avant la suivante.
                var waits = 0
                while (waits++ < 30_000) {
                    val p = rx.progress()
                    if (p.framesProcessed >= p.framesAccepted) break
                    Thread.sleep(2)
                }
                if (offer == null) {
                    offer = rx.pendingOffer()?.also {
                        assertEquals("source.bin", it.name)
                        assertEquals(100_000L, it.fileSize)
                        assertArrayEquals(prepared.sessionId, it.sessionId)
                        rx.confirm(it.sessionId)
                        assertTrue(rx.snapshotJson().startsWith("{"))
                    }
                }
                val p = rx.progress()
                if (p.hasSession && p.verifiedBytes == p.fileSize && p.fileSize > 0) break
            }
            t += 8_333_333L
        }
        assertNotNull("offre vue", offer)
        tx.halt()
        assertEquals(VorqaluxSender.StageOutcome.STOPPED, tx.stage(pending))
        assertTrue(tx.finishJson("fin de l'essai").contains("\"states_shown\":$states"))
        tx.close()
        val r = rx.complete()
        assertTrue("statut ${r.status}", r.passed)
        assertArrayEquals(sha256(source), r.sha256)
        val file = rx.finalFile()
        assertNotNull(file)
        assertArrayEquals(source, file!!.readBytes())
        assertTrue(rx.resultJson().contains("\"status\":\"PASS\""))
        rx.close()
```

Sending is pulled by your display loop: `stage` writes the next state into a direct buffer on a
worker thread, `commit` makes it showable, `onVsync` at each refresh says whether to show it, and
`halt` stops at once from any thread and never throws. Receiving: `submitFrame` from the camera
thread, `pendingOffer` then `confirm` (nothing is written before), `progress`, then `complete`
and `finalFile`. Both objects are `AutoCloseable`. Errors come as a `VorqaluxException` whose
`code` is the C status code. Preparing, starting, pausing, completing and closing block: keep
them off the main thread.

To run it on a PC:

```sh
cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx
cd apps/android
VQ_SDK_NATIVE_DIR=<cargo target directory>/debug ./gradlew :sdk:testDebugUnitTest
```

## What is missing before an app can use it

The module does not package `libvorqalux_rx.so` and `libvorqalux_tx.so` for Android, so an AAR
built today holds no native code; nothing has been tried on a device; nothing is published to a
Maven repository. The SDK captures no camera image and draws nothing: your app gives it the Y
plane and draws the buffer. The minimum Android version declared by the module is API 26.

## Lessons from the app

The camera thread must never wait. Feed the Y plane of `YUV_420_888` images from an `ImageReader`
and drop frames rather than queue them without limit. Exposure of 1/100 s or shorter keeps the
states sharp; the app caps it automatically.

On the sending side, keep the screen on and bright, draw the frame without scaling, and hold each
state a fixed time (the app: 50 ms). The app stops on a tap on the signal, its stop button, Back,
and when it goes to the background, and it shows the flicker warning first.

Reception needs the camera permission and nothing else; no network, radio link or account is
needed for the transfer. Let the user pick where the received file goes, through the Storage
Access Framework, and never write over an existing file.
