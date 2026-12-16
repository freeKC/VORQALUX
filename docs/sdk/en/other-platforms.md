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

Everything in the table builds on the C interface ([c-cpp.md](c-cpp.md)), experimental and built
on Windows only so far, or on the Android SDK, still a first draft.

## Apple

A Swift binding would wrap the C interface. Two Rust static libraries cannot be linked into one
binary, because each carries its own copy of the Rust standard library. That is a Rust
constraint and holds on every system; iOS also accepts dynamic frameworks. An app that links statically
and both sends and receives therefore needs one combined library, which the C interface does not
produce yet. On iOS, a camera frame would come
from `AVCaptureVideoDataOutput` and the binding would pass its Y plane; which pixel formats each
device delivers has not been checked. Sending would draw from a `CADisplayLink` loop with Metal.
A share extension cannot use the camera or run long, so both directions would live in the app
itself.

The Rust crates have never been built on a Mac.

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
