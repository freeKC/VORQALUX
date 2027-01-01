# VORQALUX SDKs

Read this page before writing a line of code. It tells you which of the two libraries you need,
what a transfer looks like from each side, and what your application has to do that the
libraries cannot do for it. The code is on the next pages. The Rust and C examples, and the
Kotlin test, are compiled and run by the project tests; the web extracts are copied from the
element's own documentation and checked word for word.

| Page | What you can do with it |
|---|---|
| [rust.md](rust.md) | Send and receive a file with the Rust crates `vorqalux-tx` and `vorqalux-rx` |
| [c-cpp.md](c-cpp.md) | Send and receive from C with the experimental interface `vorqalux.h` |
| [android.md](android.md) | Send and receive from an Android app with the experimental Kotlin SDK `com.vorqalux.sdk` |
| [web.md](web.md) | Put the `<vorqalux-sender>` element on a page |
| [other-platforms.md](other-platforms.md) | Know where iOS, macOS, Meta Quest 3, .NET and Python stand |
| [protocol.md](protocol.md) | Write your own implementation and check it against the published vectors |
| [reference.md](reference.md) | Look up an error, a state or an event |

Everything here is experimental. The Rust crates are on crates.io, at 0.4.0, since 2026-12-29
(`cargo add vorqalux-tx vorqalux-rx`), and any 0.x release may break their API. In the repository, they
were numbered 0.3.0 from 2026-12-13 to 2026-12-28, although their content changed in between: to name a
state of that period, take a tag or a commit.

Applications published as of 2026-12-28: Android 0.3.5 (Google Play), iPhone 0.3.3 (App Store),
Windows 0.3.5, Linux 0.3.5 and macOS 0.3.5, which only sends (GitHub releases `windows-v0.3.5`,
`linux-v0.3.5` and `macos-v0.3.5`). Those for Windows, Linux and macOS use the Rust crates, the
iPhone one uses the C interface at ABI 3.2, and the Android one its own JNI bridges
(in the source code, it has used the Kotlin SDK since 2026-12-31). Among the stacks
of this documentation, four are published separately: the Rust crates, at 0.4.0 (crates.io, 2026-12-29),
the web sender, at 0.4.0 (`web-v0.4.0`), the C interface, as archives 3.4.0 (`capi-v3.4.0`, 2026-12-29), and the Kotlin
SDK, at 0.1.0 (Maven Central, `com.vorqalux:vorqalux-sdk`, 2026-12-31). The web receiver, an experimental prototype, is
served only by the Try page of vorqalux.com, since 2026-12-28.

VORQALUX is developed by APROGSYS (https://www.aprogsys.com, helpdesk@aprogsys.com). The
repository is github.com/freeKC/VORQALUX.

## An open protocol

VORQALUX is designed to become an open standard. The code is under the Apache-2.0 licence. The
format is described in the repository, in French in its design documents, and in English in a draft of
the [1.0 specification](../../spec/1.0/README.md). The repository holds
reference code for both directions and test vectors produced by oracles written apart from that
code. Anyone can write an implementation from these documents. A transfer involves no server,
no account, and no network or radio link.

Where it stands on 2026-12-28: that draft is a working document, not version 1.0 yet, the optical
formats in use are experimental, no standards body has adopted anything, and no independent
implementation of the whole protocol exists yet. [protocol.md](protocol.md) shows what you can
already check.

## Two libraries, one direction each

`vorqalux-tx` sends. It reads a file, computes its fingerprints, and hands you the images to put
on a screen, one buffer of 8-bit luminance per image. It never draws anything. Your window, canvas
or GPU code shows the image.

`vorqalux-rx` receives. You give it camera images; it finds the signal, decodes it, keeps the
parts that pass their checks and rebuilds the file. It never opens a camera.

An app that only sends links `vorqalux-tx` alone. The project checks, on every run of its CI
script, that the emission crate holds no reception code and the reverse.

## How a transfer works

The sender shows a sequence of images on a screen. We call each image a state. Receivers film
the screen. Nothing goes back: the sender does not know who is watching, or whether anyone is.
It sends the same stream to everybody and loops over the file until the user stops it.

The data travels in a fountain code. Any large enough set of pieces rebuilds the file, so a
receiver can start late, look away, or miss images; it only takes longer.

On the sending side, your loop is short. Prepare the file once (the library reads it to compute
its SHA-256, a Merkle tree over its 256 KiB chunks, and a 256-byte manifest). Choose the size of
the frame in physical pixels, so that it fits the area of screen you have. Then ask for the next
state, show it for its hold time, and ask again. The Windows and Android apps hold each state
50 ms, which is 6 refreshes of a 120 Hz screen.

On the receiving side, you open a store, a folder or memory. You pass every camera image, as its
Y plane, to the decoder, and the decoded states to the receiver. When a manifest has been read,
the receiver waits for consent: you show the announced name and size, the user answers, you call
`confirm`. Chunks are then rebuilt and each one is checked against the Merkle root. When all are
verified, `finalize` hashes the whole file, compares the SHA-256 with the manifest, and only then
publishes it.

## Words used on these pages

| Word | Meaning |
|---|---|
| Chunk | 256 KiB (262 144 bytes) of the file, rebuilt and verified on its own |
| Manifest | 256 bytes repeated in the stream: size, SHA-256, Merkle root, name. Its hash, `manifest_id`, identifies the transfer |
| State | One image of the stream: blocks of coded data, a counter, a session tag |
| Profile | The optical format of the states. FF1 (and its mixed-type revision FF1-H) is used by the apps; P0 is older. LDPC codes 0 to 3 are accepted by default, 4 to 6 only on request |
| Hold time | How long a state stays on screen; the camera must catch it at least once |
| Consent | The receiver never takes a new file on its own; the app asks the user and calls `confirm`. Calling `confirm` for another file closes the transfer in progress, so finish one before accepting the next |
| Resume | With a folder store, verified chunks stay on disk. Seeing the same manifest again, even after a restart, continues the transfer. The Rust receiver does so without asking again (`ManifestOutcome::Resumed`) unless you call `set_resume_needs_confirmation(true)`; so does the Kotlin SDK, unless you set `askBeforeResume`; the C receiver offers the file again and waits for your answer, unless you choose `VQRX_CONSENT_MANUAL_AUTO_RESUME` (ABI 3.5) |
| Received name | Comes from the sender, so it is never used as a path. The file is published under a sanitized name (`safe_name`) |

## What your application must do

Warn about flicker. The signal switches small areas of the screen between dark and light many
times per second, which can trigger seizures in people with photosensitive epilepsy. No
VORQALUX profile has been characterized as safe, and conformity with WCAG 2.3.1 (three flashes or
below threshold) has not been checked. A sender must show a warning before the first state,
start only on a deliberate action of the user, keep a stop control working for the whole
emission, and never start the signal by itself in a preview or a video.

Stop at once when asked. Stopping means you stop asking for states and draw a neutral image at
the next refresh. The Windows app stops on Escape; the Android app on a tap on the signal, its
stop button, Back, or going to the background.

Copy the received file out yourself. The receiver writes only inside its store (with a folder
store: `sessions/<manifest id>/final/<safe name>`). Moving it to the user's files, without
overwriting anything, is up to you.

Present it for what it is. The SHA-256 check proves that the file arrived intact; it says nothing
about who sent it, and the stream is readable by any camera that sees the screen. Encryption with
a code shared by sender and receiver is on the roadmap, not in the libraries. In a company,
VORQALUX is an optical channel that is authorized, controlled and auditable like any other, never
a way around the rules of an information system.

## What is guaranteed today

These hold in the current code and are exercised by the project tests. A file is published only
when the SHA-256 of the rebuilt file equals the manifest's, and a chunk is kept only when its
Merkle proof passes. The received name never becomes a path. The libraries open no network
connection, and the sender takes no input from any receiver. Images and bytes are parsed with
bounds; the largest file accepted by default is 100 GiB.

What is not: no speed and no success rate in real conditions; the examples on these pages run
without screen or camera. The profiles are experimental and may change. One commitment holds,
made by the project owner on 2026-12-20: VORQALUX receivers, applications and receiving
libraries, will keep reading FF1-H for twelve months after the public profile is released. No
release date is set for the public profile, and nothing is promised about how long senders will
emit FF1-H; the other experimental profiles may stop being read by a future version. Since ABI
3.1, the `*_engine_info_json` output of the C interface reports the profile and its revision
(field `profile_details`: FF1, revision H, banner `0xF1`). The stream is not encrypted. The Rust errors have no stable numeric codes (the C and Kotlin ones
have). The layout of the store on disk is not specified; do not read it directly.

The `runtime` and `interne` modules of each crate sit outside the reviewed list of exports. They
hold the internal engine of the apps and helpers of the research tools, and can change without
notice. The examples touch neither.

## Status by stack and direction

Generated from `docs/sdk/status.json`, the one status file of the SDKs, which the website reads
too. In
the cells: Available means published and supported; Experimental, working in the repository and
unstable; In progress, first draft being written; Planned, nothing written yet.

<!-- status-table:begin -->
| Stack | Emission (send) | Reception (receive) | Page |
|---|---|---|---|
| Rust: vorqalux-tx, vorqalux-rx | Experimental. Crate vorqalux-tx, on crates.io at 0.4.0 since 2026-12-29, unstable 0.x API. Prepares a file and produces the images to show, as CPU buffers. The examples run in the project tests. | Experimental. Crate vorqalux-rx, on crates.io at 0.4.0 since 2026-12-29, unstable 0.x API. Decodes 8-bit luma camera images, rebuilds the file and checks its SHA-256. The examples run in the project tests. | [rust.md](rust.md) |
| Android: Kotlin SDK com.vorqalux.sdk | Experimental. On Maven Central at 0.1.0 since 2026-12-31 (com.vorqalux:vorqalux-sdk), first version, unstable API, not used by the published Android app (0.3.5). The package com.vorqalux.sdk calls the C libraries through JNI and is tested on a PC's JVM. Its AAR carries the native libraries for arm64 and x86_64. On 2026-12-30, then on 2026-12-31 with the published AAR, a test application made a simulated transfer with it on one phone (Galaxy S24+), without a camera; x86_64 was not tried on a device. The published app sends through its internal bridge (libvq_ffi_tx.so); the app built from the source code has sent through this SDK since 2026-12-31: on 2027-01-01 one 1 MiB file, sent by the screen of a phone of this model, was received in a browser on a PC with its webcam, according to the operator (no log of that reception, SHA-256 not recorded, saving of the file not checked). | Experimental. Same AAR as emission, on Maven Central at 0.1.0 since 2026-12-31, unstable API, not used by the published Android app (0.3.5). Tested on a PC's JVM and, in a simulated transfer without a camera, on one phone, resume after a killed process included. Since 2026-12-28 it also tells whether the received content is a file, a text or a link. Since 2026-12-30 a content already accepted, then interrupted, resumes without a new question when it is the first one the reception sees, unless the app asks for one (askBeforeResume). The published app receives through its internal bridge (libvq_ffi.so); the app built from the source code has received through this SDK since 2026-12-31: on 2027-01-01, in one session on a single phone (Galaxy S24+), it received files of 1 to 30 MiB through the camera, with an identical SHA-256. Texts and links were not tried that way. | [android.md](android.md) |
| Web: element &lt;vorqalux-sender&gt; (WebAssembly) | Experimental. An HTML element and a WebAssembly module that send a file of up to 32 MiB from a web page. Three files sent from Chrome on a laptop reached an Android phone intact (MEASUREMENT with version 0.3.0, one set of devices). Version 0.4.0 published on 2026-12-21 (GitHub release web-v0.4.0); three files received intact by the same phone model on 2026-12-22 (MEASUREMENT, one set of devices); its webcam speed has not been received yet. | Experimental. A prototype receiver, online since 2026-12-28 on the Try page of vorqalux.com only (no GitHub release, no npm package): a page that decodes the camera images in WebAssembly. It receives end to end in a headless Chrome with a fake camera (TEST). Saving the file was fixed on 2026-12-18; no full reception with a real camera has been checked since. On 2027-01-01 the operator reported one, of a 1 MiB file sent by the screen of a phone, in a browser on a PC with its webcam (no log, SHA-256 not recorded, saving of the file not checked); a try on 2026-12-30, with the 1080p webcam of a PC filming the screen of a phone, received at about 5 KiB/s (MEASUREMENT, one take: 18 % of a 2.1 MiB file in a minute and a half, stopped before the end); the version of that morning received at about 2 KiB/s. Since 2026-12-23: small files received without waiting for a whole chunk, a received text or link shown as such (TEST, headless Chrome with a fake camera; not tried on a device). | [web.md](web.md) |
| C: vorqalux.h (vorqalux_tx, vorqalux_rx) | Experimental. Experimental ABI 3.5 (3.1 only added to 3.0; 3.2 changes values given by the receiving side, no signature; 3.3, 3.4 and 3.5 only add, on the receiving side): library vorqalux_tx, 19 functions vqtx_, profile and revision in its identity JSON since 3.1. Its C example sends states that the Rust and C receivers read back (TEST: Windows with MSVC; Linux with gcc and g++ 15, 2026-12-17, in 3.0). Built for iOS arm64 and used by the iPhone application, in 3.2 since its version 0.3.3 (App Store, 2026-12-24), in 3.0 before. Published at ABI 3.4 as archives for Windows x64, Linux x86_64 and Intel Macs since 2026-12-29 (GitHub release capi-v3.4.0), each one checked on its system with a simulated reception. | Experimental. Library vorqalux_rx, 25 functions vqrx_ (19 in 3.3). Its C example rebuilds the same file as the Rust receiver (TEST: Windows with MSVC; Linux with gcc and g++ 15, 2026-12-17, in 3.0). Since 3.1: YUYV frames, recognition of a received text or link (TEST: Windows with MSVC, 2026-12-21; Linux with gcc 15.2, 2026-12-22). Since 3.2: progress without the padding the receiver already knows (TEST: Windows with MSVC and Linux with gcc 15.2, 2026-12-23). Since 3.4: several cameras, device state, trace (TEST, simulated images: Windows with MSVC, Linux, Intel Mac). Since 3.5, published only in the AAR of the Kotlin SDK: automatic resume of an already accepted content, on request (TEST, simulated images: Windows with MSVC). Built for iOS arm64 and used by the iPhone application, in 3.2 since its version 0.3.3 (App Store, 2026-12-24), in 3.0 before. Published in the same archives as emission. Tests of the C interface passed on an Intel Mac under macOS 10.15 with Apple clang 12 (TEST, 2026-12-24); not tried on Apple Silicon. Built for Android (arm64 and x86_64) in the AAR of the Kotlin SDK since 2026-12-27; the arm64 one was loaded on one phone on 2026-12-30 (simulated transfer), then used with the camera of a phone of the same model (Galaxy S24+) on 2027-01-01 by the Android app built from the source code. | [c-cpp.md](c-cpp.md) |
| C++ | Planned. A small header-only C++ wrapper over the C interface. Nothing written. | Planned. Same as emission. | [c-cpp.md](c-cpp.md) |
| Apple: Swift (iOS, iPadOS, macOS) | Planned. No public Swift binding yet. The iPhone application calls the C interface through a Swift layer of its own, which is not shipped as an SDK. No Swift binding was built for macOS. | Planned. Same as emission. | [other-platforms.md](other-platforms.md) |
| Meta Quest 3 | Planned. Long term, through the Android SDK. No headset tested. | Planned. Same as emission. Access to the headset cameras is not verified. | [other-platforms.md](other-platforms.md) |
| .NET (C#) | Planned. Through P/Invoke over the C interface. Nothing written. | Planned. Same as emission. | [other-platforms.md](other-platforms.md) |
| Python | Planned. Over the C interface or the Rust API. Nothing written. | Planned. Same as emission. | [other-platforms.md](other-platforms.md) |
<!-- status-table:end -->
