# Android

The Kotlin SDK, `com.vorqalux.sdk`, is a first draft: it sends and receives a file on a PC's JVM,
and its AAR carries the native libraries for Android, but it has never run on a device and no app
uses it yet. This page shows the code that works today, what is missing before an app can depend
on it, and what the VORQALUX app itself uses in the meantime.

[Overview](index.md) · [Rust](rust.md) · [C and C++](c-cpp.md) · Android · [Web](web.md) ·
[Other platforms](other-platforms.md) · [Protocol](protocol.md) · [Reference](reference.md)

## Status

| | Emission | Reception |
|---|---|---|
| Kotlin SDK `com.vorqalux.sdk` (`apps/android/sdk`) | In progress: `VorqaluxSender`, tested on a PC's JVM | In progress: `VorqaluxReceiver`, tested on a PC's JVM |
| VORQALUX app (version 0.3.5, on Google Play since 2026-12-23) | Internal JNI bridge `libvq_ffi_tx.so`, class `com.vorqalux.receiver.tx.TxNative` | Internal JNI bridge `libvq_ffi.so`, class `com.vorqalux.receiver.core.NativeCore` |

The SDK calls the same libraries as the C interface, `vorqalux_rx` and `vorqalux_tx`, through JNI,
with the same experimental ABI 3.4 and the same error codes ([c-cpp.md](c-cpp.md)). The app's own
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
list, `crates/capi/rx/jni_rxnative.txt`: the symbol and JNI signature of each of the 26 functions
of `RxNative`. A signature change, even one made on both sides at once, therefore fails the test
until the list is edited by hand, together with the ABI number and the changelog. `TxNative` has
no frozen list. Versions 3.1 and 3.2 changed no function of `RxNative`; version 3.3
(2026-12-28) adds one, `nativeClassifyDelivered`, and version 3.4 (same day) six: several cameras,
device state and trace. The SDK asks for 3.4: it refuses an older library on
first use, with a `VorqaluxException` whose code is `E_ABI_MISMATCH`. The shared handles are read in the code; `libvorqalux_rx.so` has been built for Android since 2026-12-27, but this project has not
loaded it on a device yet.

## What works today

Sending a file. The screen is yours: `nextVsync` waits for the next refresh, `draw` copies the image.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/MinimalExamplesTest.kt#kotlin_send -->
```kotlin
/**
 * Émet [file] jusqu'à ce que [nextVsync] rende `null` (arrêt voulu). [nextVsync] attend le
 * rafraîchissement suivant et rend son instant ; [draw] copie l'image à l'écran, sans mise à l'échelle.
 * Une application appelle `stage` sur un autre fil que celui de l'affichage.
 */
fun send(
    file: File,
    surface: VorqaluxSender.Surface,
    nextVsync: () -> Long?,
    draw: (ByteBuffer, VorqaluxSender.FrameLayout) -> Unit,
) {
    VorqaluxSender.create().use { tx ->
        tx.prepareFile(file)
        val frame = tx.start(null, surface) // null : réglages par défaut
        val image = ByteBuffer.allocateDirect(frame.frameWidth * frame.frameHeight) // un octet par pixel
        var ready = false
        while (true) {
            val vsync = nextVsync() ?: break
            if (!ready && tx.stage(image) == VorqaluxSender.StageOutcome.STAGED) ready = tx.commit()
            if (tx.onVsync(vsync) == VorqaluxSender.VsyncAction.SHOW) {
                draw(image, frame)
                ready = false
            }
        }
        tx.halt()
    }
}
```

Receiving a file. The camera is yours: `nextImage` returns a Y plane, `accept` asks the person.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/MinimalExamplesTest.kt#kotlin_receive -->
```kotlin
/**
 * Reçoit un fichier dans [store]. [nextImage] rend l'image suivante de la caméra, ou `null` pour
 * arrêter ; [accept] montre le nom et la taille et demande l'accord ; [received] reçoit le fichier
 * vérifié et son sens : fichier, texte ou lien.
 */
fun receive(
    store: File,
    nextImage: () -> CameraImage?,
    accept: (VorqaluxReceiver.Offer) -> Boolean,
    received: (File, DeliveredContent) -> Unit,
) {
    VorqaluxReceiver.open(store, VorqaluxReceiver.Config(diskBudgetBytes = 1L shl 30)).use { rx ->
        var offer: VorqaluxReceiver.Offer? = null
        while (rx.progress().state != 6) { // 6 : VQRX_STATE_COMPLETE, fichier reçu et vérifié
            val image = nextImage() ?: break
            rx.submitFrame(image.luma, image.width, image.height, image.rowStride, image.timestampNs)
            if (offer == null) {
                offer = rx.pendingOffer() ?: continue
                if (!accept(offer)) return
                rx.confirm(offer.sessionId) // rien n'est écrit avant
            }
        }
        if (rx.complete().passed) received(rx.finalFile()!!, rx.deliveredContent()!!)
    }
}
```

`CameraImage` is a small class of the example: the Y plane in a direct buffer, its dimensions and the
sensor timestamp. The tests in the same file run these two functions against each other, on a PC's
JVM, with no screen and no camera; the `sdk_jvm` step of `tools/ci.sh` runs them.

Here is a fuller test: it sends a 100 000-byte file and receives it in the same process, state
by state, as a perfect camera would. The assertions are the test's; `settings` is a JSON object of
emission settings defined in the test class. The same step runs it.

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

To run these tests on a PC:

```sh
cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx
cd apps/android
VQ_SDK_NATIVE_DIR=<cargo target directory>/debug ./gradlew :sdk:testDebugUnitTest
```

## Recognize a received text or link

After `complete`, `deliveredContent` tells whether the published file is an ordinary file, a short
text or a single link. The rule is the one of `vqrx_classify_delivered`
([c-cpp.md](c-cpp.md#recognize-a-received-text-or-link)): the SDK calls the same code and has no rule
of its own. For a name and bytes you already hold, call `DeliveredContent.classify`.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/MinimalExamplesTest.kt#kotlin_content -->
```kotlin
/** Ce qu'un écran montre : jamais le texte brut, l'hôte d'un lien avant son adresse. */
fun describe(content: DeliveredContent): String = when (content) {
    DeliveredContent.File -> "Fichier reçu"
    is DeliveredContent.Text -> "Texte reçu : ${content.display}" // « Copier » emploie content.text
    is DeliveredContent.Link -> "Lien reçu\n${content.host}\n${content.url}"
}

/** Dans le geste « Ouvrir le lien », et nulle part ailleurs : [open] ne reçoit qu'une adresse revalidée. */
fun onOpenLink(shown: DeliveredContent.Link, open: (String) -> Unit) {
    val link = DeliveredContent.recheckLink(shown.url)
    if (link != null && link.host == shown.host) open(link.url)
}
```

Show `display`, copy `text`: in `display`, control, invisible and writing direction characters are
replaced by U+FFFD. A text can hold 65,536 characters, or be made of blanks only: bound what you
display.

The SDK never opens a link. A `Link` is an `http` or `https` address that follows the grammar of the
rule, not an opinion on whether the site can be trusted, and nothing tells who sent it. Show the host
alone on its line, then the whole address, and open only on a gesture, with the address `recheckLink`
returns within that gesture. Other schemes (`javascript:`, `file:`, `intent:`…) give a text, never a
link.

The test `DeliveredContentTest` replays the 530 cases of the engine's rule and gets, byte for byte,
the answers the C function is compared with too.

## Several cameras

Several cameras of one device can film the same screen and serve one reception: the file is rebuilt from
what all of them read, and they need no synchronisation. Declare each one, then say which one each image
comes from. There are at most 8 sources, and source 0 exists as soon as the receiver is open.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/SourcesJvmTest.kt#kotlin_sources -->
```kotlin
/** Ajoute une caméra qui filme le même écran ; bloquante. La source 0 est celle de `submitFrame`. */
fun addCamera(rx: VorqaluxReceiver, source: Int) =
    rx.declareSource(source, SourceSettings(frontThreads = 1, ldpcThreads = 1))

/** Sur le fil de cette caméra ; pose et sensibilité inconnues : `null`. [generation] change à chaque réouverture. */
fun onImage(rx: VorqaluxReceiver, source: Int, image: CameraImage, exposureNs: Long?, iso: Int?, generation: Long): SubmitOutcome =
    rx.submitSourceFrame(
        source, image.luma, image.width, image.height, image.rowStride,
        timestampNs = image.timestampNs, exposureNs = exposureNs, iso = iso, generation = generation,
    )
```

A value the camera does not give is passed as `null`, never as -1: a negative value throws an exception, on
the camera thread. The exposure and the sensitivity change nothing in the reception: you read them back in
`snapshotJson`. `droppedBefore` reports the images the camera lost, if your app counts them.

`stopSource` stops a lost camera and loses nothing of what it brought; its next images return
`UNKNOWN_SOURCE`, without an exception. Keep an `else` branch in a `when` on `SubmitOutcome`: a later version
may add a value, as this one does. Each source takes threads: raise `max_pipeline_threads`, in
`advancedJson`, if `declareSource` refuses.

As soon as two cameras run, one that does not see the screen is put on standby: after 60 analysed images
without a signal, only one in 10 still is, and `submitSourceFrame` returns `SKIPPED` for the others. It leaves
standby as soon as the signal is back. Source 0 is never put on standby, unless you declare it with
`standbyExempt = false`; another source avoids it with `standbyExempt = true`.

Tried with two sources, on simulated images, on the JVM of a PC: same file, same SHA-256, as with one.
Never with real cameras.

## Diagnostics

`setDeviceState` copies into the snapshot what your app knows about the device (temperature, battery); the
SDK reads no sensor and draws no conclusion from it. `startTrace(file)` writes that snapshot every second,
one JSON line at a time, until `stopTrace` or `close`. A line is 11 to 23 KiB for one or two cameras. The file
stops at 128 MiB, or at the size you give; `stopTrace` tells whether the limit was reached, and throws `E_IO` if
a write failed. The reception itself always goes on.

An existing file is replaced, and a symbolic link is followed: choose its path yourself. It holds no byte of
the received content, but its name, size, SHA-256 and the path where it is published: do not send it without
the person's consent. The SHA-256 of a very small content, a code for instance, is enough to find it by trial.
Give each receiver its own file.

## Building the AAR

```sh
bash tools/build-android-sdk-libs.sh
cd apps/android
./gradlew :sdk:assembleRelease
```

The script needs Rust with the `aarch64-linux-android` and `x86_64-linux-android` targets,
`cargo-ndk` and the NDK. It builds `libvorqalux_rx.so` and `libvorqalux_tx.so` for `arm64-v8a` and
`x86_64` (API 26), then checks them: exported symbols equal to `RxNative`, `TxNative` and
`vorqalux.h`, segments aligned for 16 KiB pages, full RELRO, no imported network function,
dependencies limited to the Android system. The AAR,
`sdk-release.aar`, in the folder `build/outputs/aar` of the module, holds the four files. Gradle
refuses to build it if one of them is missing or if the sources have changed since they were built.

These checks read the files. They do not say that the SDK works on a phone: no Android device or
emulator has loaded these libraries yet.

## What is missing before an app can use it

Nothing has been tried on a device, and nothing is published to a Maven repository: the AAR is
built from the repository. The SDK captures no camera image and draws nothing: your app gives it
the Y plane and draws the buffer. The minimum Android version declared by the module is API 26.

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
