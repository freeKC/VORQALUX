# Other platforms

Nothing on this page can be installed. It says, for each platform people ask about, what it will
be built on and what is still unknown, so that you can plan.

[Overview](index.md) · [Rust](rust.md) · [C and C++](c-cpp.md) · [Android](android.md) ·
[Web](web.md) · Other platforms · [Protocol](protocol.md) · [Reference](reference.md)

| Stack | Emission | Reception | Built on |
|---|---|---|---|
| Swift (iOS, iPadOS, macOS) | Planned | Planned | the C interface, shipped as an XCFramework for Swift Package Manager |
| Meta Quest 3 | Planned | Planned | the Android SDK, if apps can read the headset cameras |
| .NET (C#) | Planned | Planned | the C interface, through P/Invoke |
| Python | Planned | Planned | the C interface (ctypes or cffi), or the Rust API |
| Dart / Flutter | Not planned | Not planned | `dart:ffi` on the C interface, only if someone needs it |

Everything in the table builds on the C interface ([c-cpp.md](c-cpp.md)), experimental, tested on
Windows, on Linux and on an Intel Mac, published as archives for those three systems (`capi-v3.4.0`),
and used by the iPhone application (ABI 3.2 since its version 0.3.3), or on the Android SDK,
also experimental, published at 0.1.0 on Maven Central.

## Apple

A public Swift binding would wrap the C interface. It does not exist yet: the iPhone application
in the repository (`apps/ios`) calls the C interface through a Swift layer of its own. It was
tried on an iPhone through TestFlight, Apple's testing channel; it has been on the App Store since
2026-12-18, in version 0.3.3 since 2026-12-24.

Two Rust static libraries cannot be linked as they are into one binary, because each carries its
own copy of the Rust standard library. That is a Rust constraint and holds on every system; iOS
also accepts dynamic frameworks. For the iPhone application, `tools/build-ios-libs.sh` prelinks
each library into a single object in which only the `vqrx_` or `vqtx_` symbols stay visible, then
joins the two into one static library. The C interface does not ship that combined library apart
from the application yet. The application reads the camera through AVFoundation and passes only
the Y plane to reception; which pixel formats each iPhone model delivers has not been recorded.
Sending draws from a `CADisplayLink` loop with Metal. A share extension cannot use the camera or
run long, so both directions live in the app itself.

The Rust crates were built for the iPhone (arm64) on a Mac of the Codemagic pipeline. For macOS,
they were built and tried on an Intel Mac under macOS 10.15 (TEST, 2026-12-24), the C interface
included. They were also built for Apple Silicon inside the desktop application, and never run on
such a Mac. No Swift binding was built for macOS. The macOS application (0.3.5) only sends,
through `vorqalux-tx`. The C interface has an [archive](c-cpp.md#download-an-archive) for Intel Macs;
there is none for Apple Silicon.

## Meta Quest 3

The headset runs Android, so the Kotlin SDK is the route. Receiving needs an app to read the
images of the headset cameras, which nobody here has verified. No headset has been tried.

## .NET and Python

For .NET, P/Invoke declarations can be generated from `vorqalux.h`, then checked by hand: the usual
generator silently skips what it cannot translate. For Python, ctypes is enough for the C
interface. The first use the project sees for Python is a program that runs the conformance
tests, next to the oracles described in [protocol.md](protocol.md).

## Common rule

A binding wraps the same Rust engine and never reimplements the protocol. Before one is
published, it has to decode the same test material as the Rust API with identical results.

That material is a common corpus of three simulated receptions with a frozen reference
([`crates/capi/README.md`](../../../crates/capi/README.md), "Corpus commun"). As of 2026-12-28, on a
Windows PC, the C interface, the Kotlin SDK on the JVM and the WebAssembly receiving module, under
Node, give exactly the decoding fingerprints of Rust. The Swift layer of the iPhone app, .NET and
Python are not covered.
