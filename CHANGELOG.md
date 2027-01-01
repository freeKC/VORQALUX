# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (0.x: no stability promise yet).

## Releases and tags

The public repository is a series of snapshots of the whole public tree, pushed one after the
other to `main`. Its tags and its history follow these rules (decided on 2026-12-20):

- A published tag is never moved and never deleted. A corrected build gets a new tag.
- Each tag (`web-vX.Y.Z`, `windows-vX.Y.Z`, `linux-vX.Y.Z`, `macos-vX.Y.Z`, `capi-vX.Y.Z`, `ios-vX.Y.Z-N`, N
  being the build number) points at one snapshot and carries the whole public tree of that snapshot (Web sender, Rust crates with
  the C header, Kotlin files of the JNI binding), not only the files of the target it names.
- `capi-vX.Y.Z` names the archives of the C interface. X and Y are the ABI numbers (`VQ_ABI_MAJOR`,
  `VQ_ABI_MINOR`); Z counts the archives published for that ABI, from 0. The first tag of this
  form is `capi-v3.3.0`, published on 2026-12-28.
- The public history of `main` is linear: snapshots are pushed without rewriting history.

On 2026-12-20 the public history has 53 snapshots and no merge commit. Its tags are `web-v0.3.0`,
`windows-v0.3.0`, `windows-v0.3.1`, `ios-v0.3.2-1`, `ios-v0.3.2-2` and `ios-v0.3.2-3`, all
lightweight tags (no annotation, no signature). The tag `web-v0.4.0` and its GitHub release were
added on 2026-12-21, the tag `windows-v0.3.2` and its GitHub release on 2026-12-23,
the tag `windows-v0.3.3` and its GitHub release on 2026-12-24. The tag `ios-v0.3.3-4` was added on
2026-12-23 and the tag `ios-v0.3.3-5` on 2026-12-24. The tags `linux-v0.3.4` and
`macos-v0.3.4`, each with its GitHub release, carry the first versions for Linux and for macOS.
The tags `windows-v0.3.5`, `linux-v0.3.5` and `macos-v0.3.5`, each with its GitHub release, were
added on 2026-12-28: one version of the desktop application for the three systems.
The tag `capi-v3.3.0` and its GitHub release, which holds the archives of the C interface, were added on
2026-12-28; the tag `capi-v3.4.0` and its GitHub release on 2026-12-29.

## [Unreleased]

### Status on 2026-12-18

- Android application published on Google Play (production) on 2026-12-16 with version 0.3.2;
  version 0.3.3 online since 2026-12-18, version 0.3.4 since 2026-12-20, version 0.3.5 since
  2026-12-23.
- Windows application 0.3.0: signed installer published as the GitHub release `windows-v0.3.0`.
- Windows application 0.3.2: signed installer published on 2026-12-23 as the GitHub release
  `windows-v0.3.2`. Android application 0.3.5 (versionCode 9): approved by the project owner on
  2026-12-23, sent to Google Play review and published the same day. A first preparation
  of 2026-12-22 was replaced on 2026-12-23, under the same numbers, by one that carries the small
  contents (decision of the project owner, 2026-12-23).
- Windows application 0.3.3: signed installer published on 2026-12-24 as the GitHub release
  `windows-v0.3.3`; it replaces 0.3.2.
- Linux application 0.3.4, first version for Linux: a `.deb` package and a `.tar.gz` archive,
  attached to the GitHub release `linux-v0.3.4`.
- macOS application 0.3.4, first version for macOS, sending only: a signed and notarised disk image,
  attached to the GitHub release `macos-v0.3.4`.
- Desktop application 0.3.5, published on 2026-12-28 for the three systems, as the GitHub releases
  `windows-v0.3.5` (signed installer), `linux-v0.3.5` (`.deb` package and `.tar.gz` archive) and
  `macos-v0.3.5` (signed and notarised disk image, sending only); it replaces Windows 0.3.3, Linux
  0.3.4 and macOS 0.3.4.
- Web sender 0.4.0 online on vorqalux.com since 2026-12-21 (Try and home pages, French and
  English); its archive is the GitHub release `web-v0.4.0`. The speed choices offered on the site
  do not change ("Fast" preselected, "Standard" as fallback, no "Webcam" choice). Physical
  receptions of 0.4.0 on 2026-12-22, one set of devices, once each, from the online page to the
  Android application 0.3.4 on a Galaxy S24+ held by hand, with an identical SHA-256: 4 MiB in
  "Fast", 16 MiB after a stop and "Start again", 4 MiB in "Standard". The `webcam` speed has still
  not been received from a browser (NOT RUN). The receptions of 2026-12-16 and 2026-12-20 used 0.3.0.
- iPhone application 0.3.2 (`apps/ios`): built, signed and archived by the Codemagic workflow
  `ios-testflight` (Xcode 27.2); builds 2 and 3 distributed through TestFlight. Receiving and
  sending a file were tried by the project owner on an iPhone with build 2 on 2026-12-17.
  Build 3 (same code, iPhone only) was submitted to App Store review on 2026-12-17 and has been
  on the App Store since 2026-12-18 (https://apps.apple.com/app/id6848548407); no test of the
  version installed from the App Store is recorded. The XCTest suite is not run by
  `ios-testflight`; no run of the `ios-test` workflow, which runs it, is recorded.
- iPhone application 0.3.3 (build 5, tag `ios-v0.3.3-5`): tried by the project owner through
  TestFlight, then submitted to App Store review, on 2026-12-24; on the App Store since the same day,
  where it replaces 0.3.2. No test of the version installed from the App Store is recorded.
- C interface: tests pass on Linux with gcc and g++ 15 under `-Wall -Wextra -Werror` (53 tests
  of `crates/capi` on an Ubuntu machine, 2026-12-17) and, at ABI 3.2, on an Intel Mac under macOS
  10.15 with Apple clang 12 (63 tests, 2026-12-24); built for iOS (arm64) and used by the iPhone
  application, at ABI 3.2 since its version 0.3.3. Built for Android (arm64 and x86_64) in the AAR
  of the Kotlin SDK since 2026-12-27; the arm64 libraries were loaded on a phone (Galaxy S24+) by the
  test application of that SDK, on 2026-12-30, then on 2026-12-31 with the published AAR, for a simulated
  transfer without a camera, and used with the camera on 2027-01-01 by the Android application built from the source
  code (entry below); x86_64 not tried on a device. Published on its own since
  2026-12-28 as archives for Windows x64, Linux x86_64 and Intel Macs: GitHub release `capi-v3.3.0`
  at ABI 3.3, then `capi-v3.4.0` at ABI 3.4 on 2026-12-29 (entry below).
- Rust crates: 0.4.0 since 2026-12-28, published on crates.io on 2026-12-29 (entry below).
  They were numbered 0.3.0 from 2026-12-13 to 2026-12-28, although functions were added and some
  values changed in between: to name a state of that period, use a tag or a commit, not this number.
- Kotlin SDK: 0.1.0, its first version, published on Maven Central on 2026-12-31 as
  `com.vorqalux:vorqalux-sdk` (entry below). The published Android application (0.3.5) does not use it; the
  debug build of the repository does (entry below).
- Full check suite `tools/ci.sh`: passes on Linux (1,053 tests passed, 0 failed, 2026-12-17;
  the steps that need a headless browser, the desktop application and the JVM test of the
  Kotlin SDK are not run there) and on Windows.
- Web receiver (`web/receiver`): experimental prototype, online on vorqalux.com since 2026-12-28 (entry
  below). Saving the received file was fixed on 2026-12-18; no full reception with a
  real camera has been checked since. Tries with a PC webcam on 2026-12-30: about 2 KiB/s, then 5 KiB/s with the corrected version,
  stopped before the end. On 2027-01-01 the operator reported a full reception, of a 1 MiB file sent by the screen of a phone, in a browser on a PC with
  its webcam: no log, SHA-256 not recorded, saving of the file not checked. Small contents and the text or link screen were added on 2026-12-23, not tried on a device.

### Decisions on 2026-12-20

- Commitment of the project owner: VORQALUX receivers (applications and receiving libraries) will
  keep reading FF1-H for twelve months after the public profile is released. No release date is
  set for the public profile; nothing is promised about emission. Reporting the profile and its
  revision in `vqrx_engine_info_json` and `vqtx_engine_info_json` is planned with ABI 3.1, not
  done (`docs/adr/0014-statut-experimental-identifiants-normatif.md`, note of 2026-12-20).
- The name of the class `com.vorqalux.sdk.internal.RxNative`, its JNI signatures and the fact
  that its handles are those of the `vqrx_` functions are part of the ABI of `vorqalux_rx`, with
  the same version number and the same rule as the C functions: while `VQ_ABI_EXPERIMENTAL` is 1,
  a minor version may still change a signature, and any change is announced by the ABI number
  and in this file (`docs/adr/0018-abi-c-experimentale.md`, note of 2026-12-20).
- `docs/SBOM.md` now lists, as an inventory and not an opinion, the six IPR disclosures published
  at the IETF on RaptorQ (RFC 6330) and its drafts, with their licensing terms quoted as written;
  the underlying question is for the owner and, if the owner so decides, for counsel; it stays
  open.
- Tags and public history: rules in "Releases and tags" above.

### Added

- Android application, source code only (2026-12-31): it receives and sends through the public Kotlin SDK
  `com.vorqalux.sdk`, no longer through its own JNI bridges. **The published version, 0.3.5, does not have this
  change.** No setting, screen or question is added, and the emission settings are the same.
  - `libvorqalux_rx.so` and `libvorqalux_tx.so` replace `libvq_ffi_tx.so`; `libvq_ffi.so` stays, for the older P0
    profile and, in the debug build, for the replay bench and the trials with several cameras. The unsigned release
    APK goes from 19,554,824 to 25,818,486 bytes (two architectures).
  - The licence notices of the two libraries are in the APK, under `assets/licenses/`.
  - The engine is also newer: 0.3.5 carries the one of 2026-12-23, the SDK libraries the one of 2026-12-30. In reception,
    the diagnostic trace is written line by line, a saved session is resumed only within the size allowed for a file, and a
    file name that becomes a name reserved by Windows once shortened is changed. In emission, the drawing code was
    reorganised without a change to its computation (checked by reading, images not compared).
  - The store is now closed even when the diagnostic trace ends with an error; it stayed locked before.
  - A file already accepted resumes without a question, on the simple screen and on the technical one. The SDK resumes by
    itself only the first content a reception sees; the application accepts the later ones, and takes away the question
    still open for another file. A changed file, even under the same name, is asked.
  - After an internal error of the engine in reception, the simple screen shows the problem and "Try again"; it stayed on
    its last state.
  - TEST: 363 JVM tests of the application, seven of them on the real libraries of a PC (SIMULATION, images passed in
    memory). `tools/ci.sh` now runs them (`app_jvm`). NOT RUN on that date: a phone, a camera, a screen.
  - Trial of 2027-01-01, debug build, one session on a single phone (Galaxy S24+). The SDK is the module of the repository,
    with the code of 0.1.0 (only comments differ) and the same native libraries as the published AAR, byte for byte.
    - Receiving through the camera, in front of the screen of a PC sending from the Try page of the site: files of 1, 2, 24 and
      30 MiB, identical SHA-256 read back; those of 30 MiB in several goes, after an interruption. A new 24 MiB file took 37 s
      from the consent to the verified file (MEASUREMENT, one take, one set of devices).
    - A reception resumes without a question after its process was killed; a reception started with the build that did not use the
      SDK is finished by the new one; a file already accepted resumes without a question; the question is asked again
      for a file delivered, then sent again.
    - The application reported lost states in six of the seven receptions that were finished (1 to 91), none for the new 24 MiB
      file; there is no comparable measurement of the former build.
    - Sending: a 1 MiB file, received in a browser on a PC with its webcam, according to the operator (no log of that reception,
      SHA-256 not recorded, saving of the file not checked).
    - Not confirmed by eye: the question left open for another file going away, and no question on the technical screen.
    - NOT RUN: text and link, rotation, background, stopping an emission in progress, sharing from another application, a file too
      large for the free space, two senders at once, a long reception, x86_64 on a device, any other phone.
- Kotlin SDK 0.1.0 published on Maven Central on 2026-12-31: `com.vorqalux:vorqalux-sdk:0.1.0`. First version,
  experimental: its API may still change. An app needs `minSdk` 26 or later and `compileSdk` 34 or later. The AAR
  holds Kotlin 2.2 metadata and was tried with Kotlin 2.4.21 and AGP 9.5.3 only; by the compatibility rule of Kotlin, a
  compiler 2.1 or later is needed (NOT RUN). It carries the native libraries at ABI 3.5, for arm64-v8a and x86_64;
  the archives of the C interface stay at 3.4.0.
  - Built from commit `baebc017bc4112e2836bfca64c768eb48f588e45` of the public repository, written in the POM
    (`scm/tag`). SHA-256 of the AAR: `2927bacda41b9794df68683851fd0333c67d2d1a25df6e60b32f6b352f8b2088`; the AAR, the
    POM and the Gradle metadata read back from Maven Central are identical to the files that were prepared.
  - The AAR, the POM, the Gradle metadata, the sources jar and the javadoc jar are signed (PGP) with the key
    `71573303930A85F42924E6E0814583408E596E80`, whose public part is on `keyserver.ubuntu.com`.
  - A new Android project outside the repository, with `google()` and `mavenCentral()` only and `compileSdk` 34,
    compiles against it (`assembleDebug`, online); its APK holds the four native libraries.
  - Test application built on the published AAR, on 2026-12-31, on a Galaxy S24+ (same model as the first run, below): the
    simulated transfer and the resume pass in debug and shrunk by R8; then, shrunk by R8, a reception whose process was
    killed resumes in another process with the 273 symbols received more than two seconds before the kill. Still a
    SIMULATION inside the application: no screen was filmed and no camera was used.
  - NOT RUN: an optical transfer with the AAR from Maven Central (with the module of the repository, same code: entry above,
    2027-01-01); x86_64 on a device or an emulator; 16 KiB pages; another device; an app
    built with a Kotlin 2.2 compiler (the tests use 2.4.21); the variant shrunk by R8 of the project that downloads
    the SDK from Maven Central (it was built offline, against the prepared files).
- C and JNI interface, ABI 3.5 (2026-12-30; in no archive of the C interface, published only in the AAR of the
  Kotlin SDK since 2026-12-31; `VQ_ABI_MINOR` 5, still experimental), for both libraries. One addition, on the
  receiving side: the consent value `VQRX_CONSENT_MANUAL_AUTO_RESUME` (2) of
  `vqrx_config` (and of `nativeOpen`). A new content is still offered and waits for `vqrx_confirm`; a content
  already accepted in the same store resumes as soon as its manifest is seen again, without an offer, even in
  another process, if it is the first content the reception sees. As soon as another content, even a new one, has
  been offered or received, or if the resume fails, it is offered and waits for `vqrx_confirm`, which returns the
  error; the finalization always returns the content that has just finished.
  - The default of the C interface does NOT change: `VQRX_CONSENT_MANUAL` (0) still offers an interrupted
    session again. No function, structure or existing value changes; a 3.4 program works unchanged. The frozen
    list of JNI functions of `RxNative` is the same.
  - The same content means the same manifest (size, SHA-256, name). The consent has no time limit: it holds as
    long as the session is in the store; not confirming erases nothing, `vqrx_delete_session` does.
- **Kotlin SDK (`com.vorqalux.sdk`), before its first publication: the default behaviour of `VorqaluxReceiver` changes**
  (decision of the project owner, 2026-12-30). A content already accepted, then interrupted, now resumes without
  a new question, as in the Android application; it used to come back as a `resumable` offer.
  `Config(budget).apply { askBeforeResume = true }` restores the question. The SDK now asks for ABI 3.5.
- Kotlin SDK, before its first publication: `Progress.state` and `Completion.status` are enumerations instead of
  integers; `Progress.allVerified` tells when to call `complete()`; optional settings (`Config`, `SourceSettings`,
  `DeviceState`, `Surface`) are properties instead of constructor parameters, so that a later version can add some.
  So are the details of an image: `submitSourceFrame` takes a `FrameInfo` instead of six parameters.
  `DeliveredContent` is no longer sealed: keep an `else` branch. `prepareProgress()` returns a `PrepareProgress`
  instead of a pair, `confirm` after `complete()` throws `E_INVALID_STATE`, and optional parameters can be left out
  from Java. A test compares the public API with the list kept in `apps/android/sdk/api/`.
- Kotlin SDK: preparation of a publication on Maven Central as `com.vorqalux:vorqalux-sdk` (2026-12-30:
  nothing was signed, sent or published at that date; 0.1.0 has been published since, entry above).
  `:sdk:lotMavenCentral` builds the whole set offline, and
  `tools/maven_central.py` checks it, compiles a new Android project against it, and makes the archive for the
  portal once the files are signed. The AAR now carries the licence and the third-party notices (folder
  `licenses/`, with the notices of the NDK for `libunwind` and the start files of bionic), its native libraries no
  longer hold paths of the build machine, and it targets Kotlin 2.2 and accepts an app with `compileSdk` 34 or later.
- Kotlin SDK, first run on a device (2026-12-30): Galaxy S24+ (SM-S926B, arm64-v8a, Android 17, API 37, 4,096-byte
  pages). The test application, built in debug and shrunk by R8, loaded the libraries of the AAR (ABI 3.5), passed
  100,000 bytes from the sender to the receiver inside one process with the right SHA-256, and resumed a closed
  reception without a question. A SIMULATION: no screen was filmed and no camera was used. When the process was
  killed less than a second after the data had arrived, the consent was kept but not that data.
- What a killed process keeps is now written in `vorqalux.h` and `docs/sdk` (the receiver itself has not changed):
  verified chunks are kept; for the others, about the last second of reception may be missing and is received
  again. `vqrx_pause`, `VorqaluxReceiver.pause`, writes everything: call it when the app goes to the background.
- C interface: archives 3.4.0 published on 2026-12-29, GitHub release `capi-v3.4.0`
  (https://github.com/freeKC/VORQALUX/releases/tag/capi-v3.4.0), with a `SHA256SUMS` file. Still
  experimental (`VQ_ABI_EXPERIMENTAL` 1). The release `capi-v3.3.0` stays online.
  - What ABI 3.4 adds, on the receiving side only, is described in its own entry below: several cameras for
    one reception, device state given by the host, bounded local diagnostic trace. A program compiled with
    the 3.3 header, the one of the published 3.3.0 archive, works unchanged with the 3.4 libraries.
  - `vorqalux-capi-3.4.0-windows-x64.zip`: Windows x64; needs the Microsoft Visual C++ runtime; DLLs signed
    (Authenticode).
  - `vorqalux-capi-3.4.0-linux-x86_64.tar.gz`: Linux x86_64, glibc 2.30 or later; not signed.
  - `vorqalux-capi-3.4.0-macos-x86_64.tar.gz`: macOS 10.15 or later, Intel Macs; libraries signed
    (Developer ID) and notarised by Apple. No build for Apple Silicon.
  - Same content as the 3.3.0 archives. Each one was checked on its own system by
    `tools/build-capi-archive.sh`. Also run for 3.4: the full test suite on Linux (1,412 tests passed, 0
    failed) and the tests of the C interface on an Intel Mac (58 for reception, 25 for emission). Not run:
    real cameras, an Android device, Apple Silicon, iOS.
- Web receiver online on 2026-12-28, as an experimental prototype, by decision of the project owner: the
  `<vorqalux-receiver>` element (module interface 3) is served by vorqalux.com, on the Try page, section
  "Receive with this browser" (https://vorqalux.com/try/#receive), and nowhere else: no GitHub release, no
  npm package. Checks passed on the files put online: `tools/web_rx.mjs controle` and `corpus`, then
  `tools/web_rx_page.mjs` (73 checks, headless Chrome, fake camera). Not run on that date: a reception with a
  real camera since saving the file was fixed on 2026-12-18.
- Web receiver, distance: when the reading is poor, the line on the preview can now also say to move the camera and the
  screen slightly apart (screen covering at least 45 % of the picture, and a smeared picture). The thresholds are reasonable
  midpoints, not measurements, taken from one try with one webcam and one phone; the advice may be wrong for a computer screen, a moving hand
  or a lens that distorts. Following the two distance advices no longer goes back and forth, and the low-resolution notice, which says to move
  closer, is hidden once the screen is found. "Screen not found" now needs three reports in a row. The diagnostics say what the line
  showed. Third try on 2026-12-30, same webcam and phone, with the mirrored version (measurement, one
  take, copied before the end): 932 symbols of 256 bytes in the 39.3 s after the file was accepted, 5.9 KiB/s; 13 robust blocks read out of 72
  with the screen on more than half of the picture, 83 to 94 % on 17 to 38 % of it, 56 % on 11 %. The new advice is checked in headless Chrome and by simulation only.
- Web receiver, preview: a camera facing the person (`facingMode` `user`, or a computer webcam that does not say) is
  shown mirrored; the decoded images are not. A line on the preview says whether the reading is good, fair or poor, that
  nothing new is coming in, and to move closer when the picture is measurably too small. The diagnostics give scale, reference error, clean
  rows and geometric residual for each 5 s. Checked in headless Chrome and by simulation, then used once with a
  real webcam (third try, above); what the line showed was not recorded.
- Web receiver, layout: the element takes the height of its content (it was 360 px high with a scroll bar inside, which hid
  "Receive"). The preview keeps its place in every state, the actions sit next to it, or just below on a narrow
  screen; one main button per screen; messages appear below it; the diagnostics are a link at the bottom, with their
  copy button first. A smaller height set by the page has no effect any more. Same colours as the site; on the Try page
  the receiver has the width of the section.
- Web receiver with a computer webcam, online since 2026-12-30: a first try on 2026-12-30 with the online version read 2 %
  of a 2.9 MiB file in 40 s. The most robust state type is no longer skipped nor cut at 20 LDPC iterations, the
  module uses WebAssembly SIMD (Chrome and Edge 96, Firefox 114, Safari 16.4 or later in all), one image waits
  for the decoder instead of being dropped (the latest one with `MediaStreamTrackProcessor`), and on a computer the page asks the camera for the exposure and gain
  of the native receiver, then gives the settings back before it turns the camera off (earlier versions left the
  webcam in manual exposure). The original settings are kept in the site's local storage until the camera reads them
  back: after a hidden, closed or crashed tab, the page says so and restores them on the next opening. New attribute `camera-settings`; the diagnostics say what limits the reception.
  Tried the same day with the same 1080p webcam filming the screen of a phone (measurement, one take): about
  5 KiB/s (1,466 symbols of 256 bytes in the 74.5 s after the file was accepted), 18 % of a 2.1 MiB file in a minute and a half, stopped before the end; the
  version of that morning received at about 2 KiB/s.
- Rust crates 0.4.0, prepared on 2026-12-28 and published on crates.io on 2026-12-29: `cargo add vorqalux-tx
  vorqalux-rx` replaces a dependency by path. Pages: https://crates.io/crates/vorqalux-tx and
  https://crates.io/crates/vorqalux-rx; documentation: https://docs.rs/vorqalux-tx and
  https://docs.rs/vorqalux-rx.
  - `vorqalux-tx` and `vorqalux-rx`, and the twelve internal crates they are made of (`vq-content`,
    `vq-p0`, `vq-wire`, `vq-softfec`, `vq-ff1`, `vq-fountain`, `vq-sched`, `vq-frame`, `vq-phy`,
    `vq-fast`, `vq-rx`, `vq-sys`), have a description, a README and a license file. The internal crates
    carry no stability promise of their own.
  - One version for all the crates of the workspace, the two libraries included. The desktop
    application, the web modules and the mobile applications keep their own. No function changes; the
    version strings that the C libraries and the Android bridges report become 0.4.0.
  - These fourteen crates no longer require exact versions of the common libraries (`serde`,
    `serde_json`, `sha2`, `thiserror`, `rayon`, `png`, `libc`, `unicode-normalization`), so that they can
    live with those of another project. `raptorq` and `fastcdc` stay exact. The versions built in this
    repository do not change (`Cargo.lock`).
  - `tools/publish-crates.sh` checks the packages, then publishes them in order.
- npm packages `@vorqalux/tx` 0.4.0 (`<vorqalux-sender>`) and `@vorqalux/rx` 0.3.0
  (`<vorqalux-receiver>`, experimental prototype), prepared on 2026-12-28 (`web/npm/`,
  `tools/build-npm-packages.sh`); nothing is published on npm yet. They hold the same files as the
  distribution folders. As before, the files must be served from the origin of the page: loading them
  straight from a CDN does not work.
- C interface: archives 3.3.0 published on 2026-12-28, GitHub release `capi-v3.3.0`
  (https://github.com/freeKC/VORQALUX/releases/tag/capi-v3.3.0), with a `SHA256SUMS` file. Still
  experimental (`VQ_ABI_EXPERIMENTAL` 1).
  - `vorqalux-capi-3.3.0-windows-x64.zip`: Windows x64; needs the Microsoft Visual C++ runtime; DLLs signed
    (Authenticode).
  - `vorqalux-capi-3.3.0-linux-x86_64.tar.gz`: Linux x86_64, glibc 2.30 or later; not signed.
  - `vorqalux-capi-3.3.0-macos-x86_64.tar.gz`: macOS 10.15 or later, Intel Macs; libraries signed
    (Developer ID) and notarised by Apple. No build for Apple Silicon.
  - Each one holds `vorqalux_rx`, `vorqalux_tx`, `vorqalux.h`, the two example programs, a README, the
    license and the third-party notices. Each was built and checked on its own system, its examples compiled
    against it alone, outside the repository, on a simulated reception (no camera, no screen).
- Working draft of the protocol specification, candidate for 1.0, in `docs/spec/1.0/` (English, 21
  files, 89 numbered requirements, each with its source in the code), 2026-12-28. It describes the
  protocol in service in the released applications, fast profile FF1 included. It is not version
  1.0: its section 13 lists what is missing (the universal profile is not chosen, no second
  implementation, no conformance corpus, governance). Reviewed twice before publication (once from
  the text and the vectors alone, once against the code); never tried with a camera.
- C and JNI interface, ABI 3.4 (2026-12-28, published as archives on 2026-12-29 under `capi-v3.4.0`;
  `VQ_ABI_MINOR` 4, still experimental), for both libraries. Additions only, on the
  receiving side: 25 `vqrx_` functions instead of 19, and 26 functions of
  `com.vorqalux.sdk.internal.RxNative` instead of 20 (frozen list updated).
  - Several cameras for one reception: `vqrx_declare_source` (threads and standby, in
    `vqrx_source_config`), `vqrx_submit_source_frame` (capture generation, exposure and ISO sensitivity in the
    optional `vqrx_observation`), `vqrx_stop_source`, `VQRX_MAX_SOURCES` (8). Source 0 is the one of
    `vqrx_submit_frame`. As soon as two sources run, one that does not see the screen is put on standby and
    submitting to it gives `VQ_SKIPPED`; source 0 never is, unless the host says so.
  - `vqrx_set_device_state`: temperature and battery values read by the host, copied into the snapshot
    and the trace, with no effect on the reception.
  - `vqrx_start_trace` and `vqrx_stop_trace`: the snapshot, one JSON line per second, in a file chosen by
    the host and limited in size (128 MiB by default). No byte of the received file, but its name, size,
    SHA-256 and path. A write error closes the trace, not the reception; stopping tells how it ended.
  - A host compiled for 3.3 has nothing to change: the C examples compiled with the 3.3 header pass with
    the new library. A host that compares the version for equality sees `0x00030004`.
  - Tried on Windows with MSVC, on simulated images: two sources rebuild the same file, same SHA-256, as
    one. Linux and an Intel Mac since: first entry of this list, which also says what was not run.
- Kotlin SDK (`apps/android/sdk`; not published, not used by the Android application), 2026-12-28:
  several cameras, device state and trace, on top of ABI 3.4, which it now asks for.
  - `VorqaluxReceiver.declareSource`, `submitSourceFrame`, `stopSource`, `setDeviceState`, `startTrace`,
    `stopTrace`; classes `SourceSettings`, `DeviceState` and `TraceEnd`; constants `MAX_SOURCES` and
    `TRACE_DEFAULT_MAX_BYTES`. `SubmitOutcome` has one
    more value, `UNKNOWN_SOURCE`: a `when` that lists every value has to handle it.
  - Tried on the JVM of one Windows PC (22 tests). Not run: Android device or emulator.
- Trace of the fast session (`crates/vorqalux-rx`, also used by the Android application), 2026-12-28: starting
  a trace on the path of the running one, or twice at the same time, no longer damages the file, and a trace
  error no longer comes out of `resume`. Absurd frame loss counts no longer overflow a counter. The first
  capture generation given after images without one no longer counts the jump in frame numbers as losses. A
  thread the system refuses to create gives `IO` instead of `INVALID_ARGUMENT`.
- Candidate for the universal profile, 2026-12-30: its on-screen header, types, block coding and the
  rule that gives module and share by frame are written in `crates/vq-ff1` (module `universal`,
  feature `universal-candidate`, off by default and enabled by no other crate), under trial identifiers recorded in ADR 0014 (`0xF2`, `0xC0`). **No
  application, library or web page emits or reads it, and nothing is qualified**: no physical session
  has been held. FF1 is unchanged, octet for octet; an FF1 receiver that meets the
  candidate proposes nothing and writes nothing; one already in an FF1 session gets no block from it but
  goes on trying (tests on simulated images, no camera). The same day the owner gave a general go-ahead,
  read by the project lead as accepting the recommendations (ADR 0023, section 13.1). Writing this code
  before the webcam sessions departed from what was approved; the owner confirmed it afterwards, the same
  day, for the common header only (13.3).
- `tools/publish-crates.sh` refuses to publish if the candidate can be reached with default features.
- Candidate for the universal profile, 2026-12-28:
  `docs/adr/0023-designation-du-profil-universel-candidat.md` (in French) and section 16 of the
  draft specification. It keeps the fast types of the default signal of the released applications;
  its universal type (cells of 8, 6 or 4 pixels with the strongest code), its module and its share
  follow the size of the frame, under new proposed identifiers and a header that separates the
  profile from its revision. The present signal cannot be the profile as it is: on a surface of 1280
  x 720 pixels its most robust type carries about a quarter of the floor set in advance
  (calculation). Older receivers will not read senders of the new profile. Texts and a calculation
  only: no code changes, no application emits or reads the candidate, and nothing is qualified. The
  ADR lists the physical sessions to hold, with their criteria, and the transition from FF1.
- Kotlin SDK (`apps/android/sdk`; not published, not used by the Android application), 2026-12-28: it
  tells whether a received content is a file, a text or a link (ADR 0019).
  - `VorqaluxReceiver.deliveredContent()`, `DeliveredContent.classify(name, head)` and
    `DeliveredContent.recheckLink(url)`; results `DeliveredContent.File`, `DeliveredContent.Text`
    (`text` to copy, `display` to show) and `DeliveredContent.Link` (`url`, `host`). The rule is the one
    of `vqrx_classify_delivered`, through the same code. The SDK never opens a link: the application
    does, on a gesture. Nothing that existed in the SDK changes.
  - The SDK now asks for ABI 3.3 (next entry) instead of 3.0: it refuses an older library on first use,
    with `E_ABI_MISMATCH`.
  - Sending and receiving examples of fewer than 30 lines each, quoted by `docs/sdk`, compiled and run
    by the JVM tests.
  - Tried on the JVM of one Windows PC (18 tests), with the 530 cases of the rule. The Android
    libraries of the AAR were rebuilt and checked, not loaded. Not run: Android device or emulator.
- C and JNI interface, ABI 3.3 (2026-12-28, published as archives under `capi-v3.3.0`;
  `VQ_ABI_MINOR` 3, still experimental), for both libraries. One addition only: `vorqalux_rx` exports one more JNI function of
  `com.vorqalux.sdk.internal.RxNative`, `nativeClassifyDelivered`, which gives the answer of
  `vqrx_classify_delivered` (20 functions, frozen list updated). No `vqrx_` or `vqtx_` function, no
  structure, no value and no macro changes other than `VQ_ABI_MINOR`. A C host has nothing to change:
  `vqrx_check_abi(3, 2)` is still accepted. A host that compares the version for equality with 3.2 sees
  `0x00030003` instead of `0x00030002`. Tried on Windows with MSVC and, on Linux x86_64 and on an Intel Mac,
  by the checks of the 3.3.0 archives. Not run: Apple Silicon, iOS, a device.
- Fuzzing targets for the parsers and decoders, and a threat model, 2026-12-28. `fuzz/cibles` (outside
  the workspace) has 26 targets in stable Rust, from the camera image to the published file, with seeds
  made by the real sender. They were run on Windows on their seeds and on pseudo-random mutations of
  them, without coverage guidance. The libFuzzer wrappers (`fuzz/fuzz_targets`) and `tools/fuzz.sh`,
  which need Linux and a nightly toolchain, were built and tried on Linux x86_64 the same day (26
  wrappers built; two short runs). A first campaign ran on 2026-12-28: 26 targets, 1,800 seconds and 8
  processes each, on one shared Linux x86_64 machine. It found no defect of the product; two targets
  reported inputs that were defects of the targets themselves (`fontaine`, `merkle`), fixed and run
  again without a finding. Six slow targets made fewer than a million executions, and code coverage
  was not measured. Report: `research/reports/FUZZING_campagne_2026-12-28.md` (in French). The threat
  model is `docs/security/THREAT_MODEL.md` (in French).
- C interface: `tools/build-capi-archive.sh` builds an archive to link a C program without the
  repository, 2026-12-28. It holds `vorqalux_rx` and `vorqalux_tx` for the host machine, `vorqalux.h`,
  the two C examples, a README, the license, the third-party notices of each library and
  `SHA256SUMS`. It is written only if every check passes: list of files, exported symbols, system
  libraries (none for the network), header identical to the repository, and a link test outside the
  repository, where the C receiver must match the frozen reference of the common corpus (case of
  10 KiB) and the C sender must make the same images. Run on one Windows x64 PC with MSVC, with
  simulated images, then, the whole script, on Linux x86_64 (trial on a recent distribution: that
  archive asks for glibc 2.35; with `--conteneur`, the libraries are built in the Debian 11 container
  of the application packages and the archive asks for glibc 2.30) and on an Intel Mac under macOS 10.15.
  Not run: Apple Silicon. The script changes no function of the interface. The published archives
  are described in the first entry of this list.
- C interface: `tools/build-capi-archive.sh` can have the libraries of the archive signed, 2026-12-28.
  `--signer COMMAND` (Windows and macOS, refused on Linux) runs a program of the caller once per DLL or
  `.dylib`, before any SHA-256 is computed; the script holds no key and no certificate. The archive is
  then refused unless each library carries an Authenticode signature (Windows) or a Developer ID one (macOS);
  `--controles ARCHIVE --signee` runs these checks again, and the README of the archive says whether
  its libraries are signed. Without the option nothing changes. Tried on Windows with stand-in commands.
  The first entry of this list says how
  the libraries of the published archives are signed.
- Cross-check of the bindings on one common corpus (level N3 of
  `docs/product/INTEROPERABILITY_PLAN.md`), 2026-12-28. Three cases (a 10 KiB content, a file of two
  chunks, a reception with lost and damaged frames) are rendered by the sender, always the same, and
  received by Rust, by the example C program, by the Kotlin SDK on a PC's JVM and by the WebAssembly
  receiving module under Node. All four compare the received file and the six decoding
  fingerprints (states, blocks, three SHA-256) with one frozen reference,
  `crates/capi/testsupport/corpus_n3.txt`. For this, the WebAssembly module (prototype, not
  published) gains two functions, `vq_rx_fingerprint` and `vq_rx_finish`, and its interface number
  goes from 2 to 3; without them its JSON state is unchanged. Run on one Windows PC, with simulated
  frames (no camera, no screen). Not run: Linux with this module, macOS, a browser, a device; Swift,
  .NET and Python are not covered. No other public interface changes.
- Kotlin SDK (`apps/android/sdk`; not published, not used by the Android application), 2026-12-27:
  the AAR now carries its native libraries, `libvorqalux_rx.so` and `libvorqalux_tx.so`, for
  `arm64-v8a` and `x86_64` (API 26). `tools/build-android-sdk-libs.sh` builds them and checks the
  exported symbols against `RxNative.kt`, `TxNative.kt`, the frozen list of `RxNative` and
  `vorqalux.h`, the 16 KiB alignment of the segments, full RELRO, the absence of imported network
  functions and the dynamic dependencies. Gradle refuses to build the AAR when one of the four files
  is missing or differs from the one that was checked, or when the sources have changed since. No signature of
  the C or JNI interface changes. Tried: the build, these checks, and the JVM tests of the SDK on a
  Windows PC (6 passed), which use the libraries of the PC. Not run: loading these libraries on an
  Android device or emulator.
- Web receiver (`web/receiver`, `crates/web-rx`; prototype, not published, not tried on a device),
  2026-12-23, aligned with the Windows application 0.3.2 and the Android application 0.3.5:
  - small contents (ADR 0022): a 55-byte text and a 10 KiB file are rebuilt in a headless Chrome with
    a fake camera whose looped video does not carry the symbols of a whole block; identical SHA-256;
  - a received text or link is shown as such (ADR 0019), recognised by the rule of the core
    (`classify_delivered`), now exposed through WebAssembly as `vq_rx_classify_delivered`: "Copy", or
    the site in lower case, the full address, "Open the link" (new tab, `noopener noreferrer`) and
    "Copy the address". Nothing is opened or copied without a real click, and the site is not
    contacted before it (the link only exists during the click: Chrome connects to a link that is
    already in the page as soon as it is pressed). Observed in headless Chrome with a mouse only; not
    run: touch screens, other browsers. A press that starts while the buttons are still inactive does
    not count, as on Windows; the same now holds for the question "Receive this file?". Before opening, the element checks again that the
    address is `http` or `https` and leads to the site shown. The received text is never
    inserted as HTML, and the file can still be saved. If the recognition fails, the end screen is the
    previous one. No "Share" button, as on Windows;
  - module interface 2 (it was 1): the `.js` and the `.wasm` go together, and an old `.wasm` is
    refused at loading, with "Reload the page" instead of "Try again". Attributes, properties,
    methods, states and events do not change.
- Receiving core, small contents (2026-12-22; released in the Windows application 0.3.2 and in
  the Android application 0.3.5, both on 2026-12-23, and in the iPhone application 0.3.3 on
  2026-12-24; ADR 0022,
  accepted by the project owner on 2026-12-23): the receiver knows the file size from the manifest, so it no
  longer waits for the zero padding that follows a file shorter than its 262,144-byte block. In
  automated tests on symbol sequences without loss or corruption, a 55-byte text is rebuilt from 1
  useful symbol instead of 1,024, 10 KiB from 40, 100 KiB from 400; no gain from 261,889 bytes to
  256 KiB, and little beyond. Tried in one session on
  2026-12-23 (one phone held by hand, one laptop webcam, 1 to 5 takes per case, acceptance
  automatic, all files identical by SHA-256). After acceptance, with the new receiver: 55-byte text
  in 0.02 to 0.05 s, 10 KiB in 1.4 to 2.4 s; with the previous one, 46 to 53 s and 62 s. 100 KiB took
  23 to 45 s, over the 20 s limit set beforehand, with the expected number of symbols (about 400).
  Those takes are not conclusive: the webcam was left by mistake at 1280 x 720 with automatic
  exposure instead of the recommended settings. The same evening, with the recommended settings and
  the signed Windows application 0.3.2 installed, one take each: 55-byte text in 0.07 s, 100 KiB in
  15.1 s. A phone also received a 55-byte text and a 10 KiB file, once each, from the online Web
  sender; this shows that it works there, not a gain in time. The takes planned beforehand are not
  complete (`research/reports/SEANCE_petits_contenus_2026-12-23.md`). Not run: the iPhone, the web
  receiver. Nothing changes in what
  senders show, in the format, in the files of the store, or in the signatures of the C and JNI
  interfaces (their numbers change, see ABI 3.2 below). From 1,024
  symbols on (1,025 to 1,028 for files of several blocks) the previous rules apply. With synchronous
  decoding, the new receiver never needs more symbols than the previous one; with decoding threads
  and several corrupted symbols, a reception can end a little later or earlier (worst case seen: 267
  symbols, 0.27 s). The extra decoding work is capped at 180 attempts per block between two purges.
  The Merkle proof and the SHA-256 of the whole file are still checked before anything is published.
- Receiving progress, small contents (2026-12-23; released in the Windows application 0.3.2 and in
  the Android application 0.3.5 the same day, and in the iPhone application 0.3.3 on 2026-12-24;
  ADR 0022): **the values of `symbols_needed` and `symbols_useful` change** in the progress of the
  core, of the C interface (`vqrx_progress_info`), of the JNI bindings and of the JSON snapshots; no
  signature, structure or field changes, and the change is announced by ABI 3.2 (next entry). `symbols_needed` no
  longer counts the zero padding of the last chunk, which the receiver already knows: 1 instead of
  1,024 for a 55-byte text or an empty file, 40 for 10 KiB, 1,202 instead of 2,050 for 300 KiB; it is
  fixed during a session. `symbols_useful` leaves out the same padding and never exceeds
  `symbols_needed`. What a host must know: equal values do not mean that the file is received. When
  the known padding is not enough (non-zero padding received, limit of 180 attempts reached,
  corrupted symbols), both values stay equal while the reception goes on, possibly without end if the
  emission is inconsistent; the file is received and verified when the state is `COMPLETE`
  (`VQRX_STATE_COMPLETE`), whereas `VQRX_PROGRESS_FINISHED` only says that `vqrx_finalize` was called.
  `symbols_useful` goes down only when symbols are given up (block purged, chunk altered on disk), as
  before. A host that computed the number of symbols itself (1,024 or more per chunk) no longer finds
  the same total.
- C interface, ABI 3.2 (2026-12-23; inside the iPhone application 0.3.3, on the App Store since
  2026-12-24; no library published on its own; `VQ_ABI_MINOR` 2, still experimental), and JNI interface 2.7 of the Android application (in
  service since version 0.3.5, on Google Play since 2026-12-23). No signature, structure, field,
  status code or macro other than `VQ_ABI_MINOR` changes, and the frozen list of the JNI functions
  of `RxNative` is the same. What a host written for 3.1 sees change, on the receiving side only:
  - the meaning of `symbols_needed` and `symbols_useful` (previous entry);
  - the moment a small file ends: it can be complete before 1,024 symbols have been received;
  - the `host` field of a received link (`vqrx_classify_delivered`), in ASCII lower case. This
    change entered the public sources under the number 3.1, between two snapshots of 2026-12-22,
    without a change of number: "3.1" alone does not tell which form a build gives. 3.2 is the
    first number that guarantees it. The same holds for the JNI interface: 2.6 exists in both
    forms, 2.7 guarantees lower case.
  `vqrx_check_abi` and `vqtx_check_abi` accept 3.0, 3.1 and 3.2: a host that relies on these values
  asks for 3.2. A change of meaning announced by a minor number, not a major one: confirmed by the
  project owner on 2026-12-23 (`docs/adr/0018-abi-c-experimentale.md`). Tried on Windows with MSVC
  and on Linux with gcc 15.2; not run: the XCTest suite on iOS (no Mac). The
  public tags carry the 3.2 header from `windows-v0.3.2` on; the iPhone application 0.3.2 carries 3.0.
- C interface, ABI 3.1 (2026-12-21, not released under this number; `VQ_ABI_MINOR` 1, still experimental). Only
  additions to 3.0, asked for by the first integrator: no signature, structure, field or status
  code of 3.0 changes, no macro value other than `VQ_ABI_MINOR`, and a program written for 3.0
  that calls `vqrx_check_abi(3, 0)` works unchanged. Visible effects for a 3.0 host, all
  intended: `vqrx_abi_version` and `vqtx_abi_version` return `0x00030001` and the identity JSON
  says `abi_minor` 1; `vqrx_check_abi(3, 1)` and `vqtx_check_abi(3, 1)` return `VQ_OK` instead of
  `VQ_E_ABI_MISMATCH`; `pixel_format` 6 is accepted instead of refused; the (non-contractual)
  message of a refused pixel format changes, its code stays `VQ_E_INVALID_ARGUMENT`. Codes and
  messages for Y8 frames are those of 3.0, byte for byte. Tried on Windows with MSVC and,
  on 2026-12-22, on Linux with gcc 15.2: the test suites run by `tools/ci.sh` pass at revision
  `a161265`, C programs of 3.1 included (1,094 tests passed, 0 failed, 20 ignored), and at
  `4dd187c` (1,104 passed, 0 failed, 20 ignored). That machine has no headless browser, so the
  three steps that need one fail there; the desktop application and the JVM test of the Kotlin
  SDK are not run there. Not run for 3.1: Clang, macOS, the XCTest suite on iOS, a 32-bit target,
  a real YUY2 webcam.
  - `VQ_PIXEL_YUYV` (6): `vqrx_submit_frame` accepts YUY2 frames (`Y0 U Y1 V`, even width,
    `row_stride` at least `2 * width`); the library extracts the luminance during its copy. The
    same frames given as YUYV or as Y8 decode to the same states and the same file.
  - `vqrx_classify_delivered` and `VQRX_DELIVERED_HEAD_BYTES`: the recognition of a delivered
    file as a file, a text or a link (the core function below), without a handle, answering the
    one-line JSON `vorqalux-delivered-1` in a buffer of the caller. It only classifies: it opens
    nothing and says nothing about whether a link can be trusted.
  - `profile_details` in the JSON of `vqrx_engine_info_json` and `vqtx_engine_info_json`:
    `[{"id": "FF1", "revision": "H", "banner_version": 241}]` (241 is the banner byte `0xF1`),
    next to `profiles`, which is kept as it was. This does what the decision of 2026-12-20
    planned for ABI 3.1.
  - Frozen list of the JNI functions of `com.vorqalux.sdk.internal.RxNative` (symbol and JNI
    signature, `crates/capi/rx/jni_rxnative.txt`), compared by a test: a signature change now
    fails a test even when the Kotlin and the Rust sides change together. No function of
    `RxNative` changed; `TxNative` has no frozen list.
  - A host that compares the library version for equality with 3.0 sees `0x00030001` instead of
    `0x00030000`; the C test programs of 3.0 do so. The XCTest suite of the iPhone application
    did too; it now checks the major version and a minor version of at least the one the
    application asks for (not run: no Mac). The application itself checks with
    `vqrx_check_abi(3, 0)` and does not change.
  - No application was published with the number 3.1: these additions reached the iPhone application
    with 3.2, in its version 0.3.3 (previous entry).
- Recognition of a delivered file as a file, a short text or a single link (not in a released
  library package; in service in the Android application from version 0.3.4, on Google Play
  since 2026-12-20; also in the Windows application 0.3.2, published on 2026-12-23, and in the iPhone
  application 0.3.3, on the App Store since 2026-12-24):
  `vorqalux_rx::delivered::classify_delivered`, a pure function of
  the receive core (`crates/rx/src/delivered.rs`) applied after the SHA-256 check. A `.txt`
  file of at most 64 KiB of valid UTF-8 is a text; a text that is one `http` or `https`
  address, without user part, ASCII only and at most 2,048 bytes, with a canonical dotted IPv4
  address if the host looks numeric and no IPv4 address hidden in an IPv6 one, is a link. The
  host given apart, to be shown alone, is in ASCII lower case since 2026-12-22 (`display_host`;
  `Link::host` in Rust, `host` in the JSON of the C interface and of the JNI bridge), because a
  capital I reads like an l; the address keeps the case received. Android 0.3.4 shows the
  host in the case received; Android 0.3.5, on Google Play since 2026-12-23, carries
  the rebuilt native library that shows it in lower case.
  `display_text` makes control and format characters (Unicode category Cf, table pinned to
  Unicode 16.0, tag characters included) visible for display, except U+200C, U+200D and U+00AD;
  `is_display_hidden` tells which characters it replaces. Published test vectors
  (`crates/rx/tests/contenu_livre/`: 130 classification and 19 display cases written by hand,
  400 generated cases), read by the Rust tests and by an independent Python oracle, which
  `tools/ci.sh` now runs and which does not depend on the Unicode version of the Python that
  runs it. The received file is still written as before; nothing is opened. Exposed through the
  JNI bridge of the Android application (`nativeClassifyDelivered`, JNI interface 2.6) and, since
  ABI 3.1, through the C interface (`vqrx_classify_delivered`); through WebAssembly since
  2026-12-23, in the Web receiver prototype only (`vq_rx_classify_delivered`).
- Web sender: the `<vorqalux-sender>` custom element and its WebAssembly engine (`web/sender`,
  `crates/web-tx`), built by `tools/build-web.sh` into a self-contained package of four files.
  The page reads the chosen file in the browser and never uploads it. Files up to 32 MiB. Tried
  in Chrome on a laptop screen towards the Android application (see
  `research/reports/WEB_premiers_essais.md`); other browsers have not been tried.
- Source of the website vorqalux.com (`site/`): a static, bilingual site generated with the
  Python standard library, with its own checks (`site/check.py`).
- Reference fingerprints recorded for version 0.3.0.
- Experimental C interface, ABI 3.0 (`crates/capi/include/vorqalux.h`): two libraries,
  `vorqalux_rx` (receive, `vqrx_` functions) and `vorqalux_tx` (send, `vqtx_` functions), with
  two example C programs (`crates/capi/examples`). Tested on Windows with MSVC and, since
  2026-12-17, on Linux with gcc and g++ 15.
- First draft of the Kotlin SDK `com.vorqalux.sdk` (`apps/android/sdk`), on top of the same
  libraries. The Android application does not use it yet, and its native libraries are not
  packaged in the SDK yet.
- Windows installer for the desktop application (`apps/desktop/installer`, built by
  `tools/build-windows-setup.sh`): per-user setup without administrator rights, Start menu
  shortcut, and an optional Explorer "Send to > VORQALUX" entry that opens the Send screen on the
  chosen file (`vorqalux.exe FILE` now does the same as `vorqalux gui FILE`).
- First iOS application (`apps/ios`, iPhone only, iOS 16+, French and English), Receive and Send
  over the C interface, built with XcodeGen, `tools/build-ios-libs.sh` and `codemagic.yaml`.
  Version 0.3.2 tried on an iPhone through TestFlight, submitted to App Store review on
  2026-12-17 and published on the App Store on 2026-12-18 (see the status above).
- Films on the website: a 72-second film on the home page and a 30-second one on the download
  page, in French and English, with captions and a transcript; a developer tutorial on the
  developers page. The video files are kept outside the repository.

### Android application

- 0.3.5 (versionCode 9; approved by the project owner and sent to Google Play review for production
  on 2026-12-23, published on Google Play the same day): English interface, small
  contents received without waiting for a whole block, site of a received link in lower case, a
  refusal instead of a crash when a shared file cannot be read, rebuilt native libraries. No new
  permission. Details below.
- 0.3.5, release build tried on a Galaxy S24+ on 2026-12-23, before it was sent: the signed package,
  installed by cable, received a 55-byte text and a 4 MiB file from the Web sender 0.4.0 of
  vorqalux.com, each with an identical SHA-256; a shared text went through the flashing screen
  warning, the sending and "Stop"; the home screen was seen in English; no crash logged. Not run: the
  version installed from Google Play, an ordinary share of a readable file by another application,
  the `x86_64` libraries, any other phone.
- 0.3.5, small contents (ADR 0022, IND-I1-37): the receiver no longer waits for the zero padding
  that follows a file shorter than its 262,144-byte block (see "Added" above). The progress counts
  only what is really needed, and the "signal lost" and "move closer" messages stay active until
  the bytes are proven. What the phone shows when sending does not change. Tried on a Galaxy S24+
  on 2026-12-23 with a debug package that has the same `arm64-v8a` receive library as 0.3.5: a
  55-byte text (shown as "Texte reçu") and a 10 KiB file, once each, sent by the Web sender 0.4.0 of
  vorqalux.com at the Fast speed, identical by SHA-256. This shows that such a reception works on
  the phone, not that it is faster there.
- 0.3.5, native libraries: both are rebuilt from the code of this version, for `arm64-v8a` and
  `x86_64`. `libvq_ffi.so` (receive, JNI interface 2.7: same functions as 2.6, some values change)
  brings the small contents and the site of a received link in lower case on the "Link received"
  screen; the full address keeps the case received (IND-I2-20). `libvq_ffi_tx.so` (send) replaces
  the build of 2026-12-13 carried by 0.3.3 and 0.3.4: the send engine had been moved to another
  crate since, with no change of behaviour intended (IND-I2-29). The version number of the application is not in these libraries.
- 0.3.5, tried on real hardware on 2026-12-22 (Galaxy S24+ held by hand), with a debug package
  built from an earlier revision (`885416a`, still numbered 0.3.4, without the small contents; its
  `arm64-v8a` send library is byte for byte the one of 0.3.5, its receive library is older): English
  interface, set for this application only, up to the
  "Link received" screen, with the site in lower case for an address received in mixed case; a
  link of 36 bytes and a text of 55 bytes sent by the phone and received by the Windows
  application through a laptop webcam, SHA-256 identical. Not tried that day: the packages of 0.3.5
  themselves, any release build of this code, the French interface of that
  package, a change of language while the application runs, the `x86_64` libraries, any other phone.
- 0.3.5, sharing from another app (IND-I2-35, 2026-12-23):
  when another app shares a file that it gives VORQALUX no right to read, the application no longer
  crashes. It opens the Send screen on the existing refusal ("VORQALUX cannot read what was shared.
  Save the file, then choose it from Send.", also in French). The crash, seen on a Galaxy S24+ on
  2026-12-23 with a debug package, came from handing on to the Send screen a read permission that
  the application did not hold: Android refuses this with a `SecurityException` that was not
  caught. A shared file that becomes unreadable later (permission withdrawn, file deleted, reading
  interrupted) did not crash; it now gets the same refusal instead of "The file could not be read.
  Choose another one.", which stays for a file chosen in the application. JVM tests of the
  application on 2026-12-23: 341 pass, 0 fail, 0 skipped. Seen on a Galaxy S24+
  on 2026-12-23 with two debug packages: the same share command stops the application before the
  fix (`SecurityException` in the crash log) and shows the refusal after it, with no crash logged.
  With the fixed package, an ordinary share of a text opens the Send screen and the sending starts,
  with no crash. Not run on the phone: an ordinary share of a readable file by another application.
- 0.3.5, English interface (IND-I2-26). The texts of the everyday path
  (home, About, Receive, Send, sharing from another app, the received text and link screen, every
  error message and piece of advice) exist in French and in English, and so does the flashing screen
  warning: as in French, it is shown in full before the first sending on the phone, then each
  sending starts after a 2-second countdown that "Cancel" interrupts, and the warning stays readable
  under About. The application uses French when the first of the phone's languages that is French or
  English is French, and English otherwise, including for every other language. Each screen reads
  the phone's languages again when it is created, and Android recreates the screens when the phone's
  language changes. The label in the system share sheet follows the same rule (Android resources,
  English by default); the name on the home screen stays VORQALUX. In English, sizes are written
  "1.90 MiB"; a shared text without a subject is still sent as `partage.txt` in both languages (the
  name travels to the other device). The "Details" panels and the expert tools stay in French, and
  the expert tools now say so; their two flashing screen warnings (technical sending screen, full
  receiver) are translated. The JVM tests check both languages: the same texts, the same
  substitutions and numbers, every part of the warning, no technical word, no claim of encryption,
  security, certification or confidentiality, and no French left in the English texts; the French
  texts are pinned by a SHA-256 fingerprint. JVM tests of the application on 2026-12-21: 335 pass, 0
  fail, 0 skipped (21 for the texts, 3 for the language choice); lint: 0 errors and the same 2
  warnings as before.
- 0.3.4 (versionCode 8; release build tried on a Galaxy S24+ on 2026-12-20; sent to Google Play
  review for production on 2026-12-20 and published on Google Play the same day; the version
  installed from Google Play was tried on a Galaxy S24+ on 2026-12-22: three files received from
  the Web sender 0.4.0, each with an identical SHA-256; `libvq_ffi.so`, JNI interface
  2.6, rebuilt from the code of this version;
  `libvq_ffi_tx.so` is the build of 2026-12-13, the same file as in 0.3.3), two changes, the
  focus fix and the text and link screen. Focus: fix for receive sessions that stayed "blind"
  (no file offered while the screen was sending) until the phone was rotated or the application
  restarted, seen on a Galaxy S24+ with 0.3.3 from Google Play during the test session of
  2026-12-20. Cause found by reading the code, not measured: the focus was locked once (`AF_TRIGGER_START`) about 2.5 s after the camera
  started, wherever the phone was pointing, and nothing unlocked it with manual exposure; a
  missed lock (`NOT_FOCUSED_LOCKED`) counted as confirmed. Now only the exposure is fixed after
  the warm-up (exposure time and ISO unchanged) and frames go to the receive core while the
  focus stays continuous; focus and white balance are locked once the core has decoded states:
  at once if the focus is sharp or inactive, otherwise at the first sharp passive focus or at
  most 1 s later whatever its state (a decoded state proves the focus is sharp enough, so
  `NOT_FOCUSED_LOCKED` is accepted for that lock). Camera2 documents
  autofocus and white balance as device dependent with manual exposure (`CONTROL_AE_MODE_OFF`).
  While no signal has been seen, every 5 s the search makes a "compliant sweep" whatever the
  focus state (automatic exposure and continuous focus for at most 1.5 s, then manual exposure
  again with the focus left continuous: a sweep without signal never locks the focus on the
  wrong scene), skipped when the lens moved by itself by at least 0.05 diopter since the previous
  check (proof that continuous focus works with manual exposure on that phone), at most twice in
  a row. The preview gets brighter then darker during each sweep. After a reception stops, a locked
  focus is released and swept again after 5 s, then 10 s, then every 20 s. There is never a
  cancel outside a locked focus, and the waiting time does not run during a sweep. The log says
  which path was taken. Cameras that only offer `AF_MODE_AUTO` keep a
  trigger sweep at warm-up, on each rescan and on the technical "Refaire le point" button. The
  camera is restarted when the preview texture is no longer the one it started with (rotation),
  when the system closes its capture session, after 15 unexpected capture failures in a row, when
  it delivers no frame for 2 s, or when opening takes more than 10 s (3 restarts, then the
  existing error message); a slow stop can no longer clear the camera of a newer start. The debug
  build is now `com.vorqalux.app.debug`, named "VORQALUX debug", and installs next to the Google
  Play version. No new button or text on the Receive screen. JVM tests: 321 pass. Tried on
  2026-12-20 with the debug build only, on a Galaxy S24+ held by hand, against the Web sender of
  vorqalux.com: 14 receptions out of 14, each with an identical SHA-256. Touching Receive with the
  phone about 10 cm from the screen, then stepping back without rotating it: received 3 times out
  of 3, while 0.3.3 from Google Play received nothing within 30 s, twice. The log shows continuous
  focus working under manual exposure on that phone. The release build of 0.3.4, installed
  directly (not from Google Play), was then tried on the same phone: 3 receptions out of 3,
  including twice the same close-then-step-back test, each with an identical SHA-256. The first
  camera opening after installing it failed once ("Error configuring streams") and the
  application restarted the camera by itself within 0.25 s; the cause is not known. No other
  phone has been tried.
- 0.3.4, text and link screen: when a received file is a short
  text or a single web link (ADR 0019), the end of the Receive screen shows it as such (labels
  in French, like the rest of the application). A text is shown read only, with invisible and
  bidirectional characters made visible, and can be copied or shared on a tap; a link shows its
  site on its own line and the full address, and is opened only by its "Open link" button,
  after the core checks the address and its site again; the address can also be copied. Nothing
  is opened, copied or shared without a tap, no sender is named, sharing does not offer
  VORQALUX itself, and the application still has no network permission. Only the first 8,192
  characters of a long text are shown (measured on the emulator: at most 16 MiB of native memory
  for 64 KiB without spaces, instead of 286 MiB); copying and sharing keep the whole text. An
  empty text, or one made only of blanks, is shown like an ordinary file. The
  `.txt` file is still saved as before (Downloads on Android 10 and later; "Save" on Android 8
  and 9, where the text or link is shown before saving). The recognition is the rule of the receive core, called through a new JNI function
  (`nativeClassifyDelivered`, JNI interface 2.6, `libvq_ffi.so` rebuilt). Tried once on a
  Galaxy S24+ (debug build, 2026-12-20): a 76-byte note arrived as a text and a 37-byte link as a
  link, both shown on the end screen; the copy, share and "Open link" buttons were not tried.
  On the emulator, only a debug preview of the end screen was shown (see
  `docs/adr/0019-textes-et-liens-partages.md`).
- 0.3.3 (versionCode 7, sent to Google Play review for production on 2026-12-18 and published
  on Google Play the same day; same native libraries as 0.3.2; tried on a Galaxy S24+ on
  2026-12-20: files received, but some receive sessions stayed blind, see the fix above): the About screen no longer shows "Prototype de recherche." ("Research prototype.");
  it keeps the version, the offline line, the flashing screen warning and the "Outils experts"
  link. No other change.
- 0.3.2 (versionCode 6, published on Google Play, production, on 2026-12-16): larger camera
  preview on the Receive screen in portrait, aiming hint placed inside the frame, and a frame
  drawn on the camera image itself, so that what is inside the frame is what the receiver reads. On Android 10 and later, a received
  file now goes straight to Downloads once verified, and the end screen offers "Open with"
  instead of "Save"; the private copy is deleted once the copy in Downloads has been read back.
  Android 8 and 9 keep "Save". On 2026-12-17, on a Galaxy S24+ with the version from Google
  Play, files sent by the web sender were saved to Downloads with the expected SHA-256.
- 0.3.1 (versionCode 5, internal testing on Google Play since 2026-12-14): Receive now works on
  cameras that do not offer manual exposure. The application falls back to automatic exposure
  with a negative compensation, locks it once the scene is metered, and meters again while
  nothing is decoded. Tried on a Galaxy S24+ with the fallback forced; not yet tried on a phone
  that needs it.

### iPhone application

- 0.3.3 (build 5, tag `ios-v0.3.3-5`; on the App Store since 2026-12-24, where it replaces 0.3.2).
  Build 4 (tag `ios-v0.3.3-4`) was built on Codemagic on 2026-12-23 and sent to TestFlight; tried by the
  project owner on an iPhone on 2026-12-24: a file and a link received from the website, a file sent to
  a Galaxy S24+. Build 5 adds the focus and home screen changes below; the project owner tried it
  through TestFlight on 2026-12-24, without a detailed record, before it was submitted to App Store
  review the same day. XCTest cases not run. It brings the iPhone level with Android 0.3.5 and Windows
  0.3.2 on what they receive (IND-I2-38). No new permission, no network access.
- 0.3.3, focus (2026-12-24, IND-I2-49; in build 5; how the lens behaves during a long reception is not
  recorded): in build 4 the picture stayed blurred when "Receive" was touched before the phone was at the right
  distance. The focus was locked as soon as the screen had been seen once, sharp or not, and measured
  again only after 5, 10, then 20 s. It is now continuous and never left locked. While no symbol
  arrives, a full search at the centre is asked for after 3 s, then 3 s after the end of the previous
  one, never during a question; continuous focus is set again as soon as the search ends, by a check repeated during the whole capture. No
  search is asked for while symbols arrive. White balance (and the fallback exposure) are locked only
  while symbols arrive. "Details" shows the state of the focus and how often the lens moved, and its
  last lines now match the end of the reception.
- 0.3.3, home screen (2026-12-24, IND-I2-49; in build 5): logo above the title, "Receive" in the
  violet of the brand kit, sentence in blue, title size and spacing of the Android application. The
  buttons keep their iPhone height and text size.
- 0.3.3, small contents (ADR 0022): the application now asks for ABI 3.2 of the C interface, so that
  its library is built with the receive core that no longer waits for the zero padding of a small
  file (see "Added" above). The "signal lost" and "move closer" messages stay active until the bytes
  are proven. No gain in time has been measured on an iPhone.
- 0.3.3, text and link screen (ADR 0019): a received file that is a short text or a single web link
  is shown as such, in the words of the Android application. A text can be copied or shared; a link
  shows its site alone, in lower case, then the full address, and is opened only by its "Open the
  link" button, after the core checks the address and its site again (`http` and `https` only). The
  recognition is the rule of the core (`vqrx_classify_delivered`); if it fails or answers "file", the
  end screen is the usual one. Nothing is copied, shared or opened without a tap, and the buttons are
  inactive for the first half second. The file is still saved in the Files app.
- 0.3.3, fallback language (IND-I2-30): English instead of French when the phone is set to neither
  French nor English, as on Android.
- 0.3.3, XCTest: cases added for the text and link logic, the language choice and the calls to the
  linked library. Not run, like the rest of that suite. Sharing to VORQALUX from another iPhone
  application is not in this version (IND-I2-39).

### Web sender

- 0.4.0 (`crates/web-tx` and `web/sender`; published on 2026-12-21: GitHub release `web-v0.4.0`,
  archive `vorqalux-sender-0.4.0.zip` built on Windows, 447,370 bytes, SHA-256
  `5be6d20341d22ecd48a918badafb300da9e8900b46e53747806341512897c464`; served by vorqalux.com
  under `/demo/`; no physical reception of 0.4.0 at publication, NOT RUN, neither at the
  `standard` and `fast` speeds nor at the `webcam` speed), for applications that embed the
  element:
  - texts given by the host page: `setTexts(texts)` and the `texts` property; every text of the
    element can be replaced, with the placeholders `{name}`, `{max}`, `{n}` and `{pct}`, except
    the flashing-screen warning line, which stays the element's own (French or English, never
    empty, shown next to every start button before every start). `setTexts` throws and applies
    nothing for the key `warn`, an unknown key, an empty text, a text longer than the limit of
    its kind of key (40 characters for button labels, 200 for messages) or a control or
    text-direction character. The warning and the start buttons form one block kept at the bottom
    of the visible panel, and a start is refused if the warning is not fully visible;
  - `vorqalux-lap` event and `laps` property: laps of the carousel, counted by the carousel
    itself and added up across stops, restarts and size changes; `laps` also in
    `vorqalux-stop`; the lap number in the bar is now the real one. A lap gives every chunk the
    quota of a whole 256 KiB chunk, (K + 2) × 1.1 symbols with K = 1,024, even for a small file;
    the receiver also waits for K + 2 symbols per chunk, so the 10 % margin is over what the
    receiver needs, not over the size of the file (a 20,000-byte file at the `webcam` speed: a lap
    of 565.5 states, rebuilt at image 515 in a direct-image simulation);
  - `vorqalux-start` gains `run`, `counterContinued` (true once a state of the prepared file has
    been shown), `manifestId`, `laps` and `lapStates`; the meaning of `restart` does not change (an
    automatic restart within the same start; `false` after "Start again", as seen on 2026-12-20)
    and is now written down;
  - `webcam` speed (`speed="webcam"`, program `c6:0x16`, a single-type FF1 session as in the
    Android sender): it adds a third choice to the panel; frames identical to the Android
    emission of the same program (109 new lines in `crates/web-tx/attendu.txt`, the earlier lines
    unchanged). It is refused, before any state is shown, in an area where the shared fitting rule
    would replace `c6:0` (for example full screen on a 1280 × 720 screen): message in the panel,
    `vorqalux-error` with `where: "webcam-zone"`. No webcam has received it from a browser: not
    tested, no rate given. After a restart at this speed, the new session starts again from the
    same symbols (native test), so `laps` then overstates what a receiver gets that is new;
  - WebAssembly interface version 3 (speed 2, refusal code −5, export `vq_web_state_tours`);
    nothing removed. The `.js` and `.wasm` files of 0.4.0 go together: with a 0.3.0 file in the
    pair, the page gets `vorqalux-error` with `where: "init"` ("module : interface 2, 3
    attendue"). The emitted format and the frames of the `standard` and `fast` speeds do not
    change;
  - the archive is reproducible only from the same repository path on the same system (two
    working copies of the same commit give two archives, each one reproducible from its own path);
    the published SHA-256 is the one of the archive built for the release, which two builds from
    the same path gave. Cause checked: Cargo gives
    the repository crates an identity that includes their absolute path because they lie outside
    the root of the `crates/web-tx` workspace; `--remap-path-prefix` cannot change it. With
    `crates/web-tx` as a member of the root workspace (tried, not kept), two paths give the same
    module; not done yet;
  - after review: the start buttons stay inactive while the `webcam` speed is refused for the
    frame (or for the full screen), with the message in the panel; a start refused before any state
    sends `vorqalux-error` but no `vorqalux-stop`; at the `webcam` speed with a reduced module the
    panel says "For a webcam, use full screen." (`webcamFs`) instead of "Faster in full screen.";
    a start refused because the warning line is not fully visible is now said (`warningHidden`
    message, `vorqalux-error` with `where: "warning-hidden"`); the start buttons keep a target of
    at least 44 pixels, and switch to a compact form only when the element measures that the start
    block would not fit otherwise (so that it fits a 240-pixel-high element from 280 pixels wide
    with the longest accepted labels);
  - fix, older than 0.4.0: after Cancel during preparation, preparing another file failed offline
    ("Worker blocked"), because Cancel terminated the Worker and a new module Worker refetches the
    component's script, which the site serves with `Cache-Control: no-cache` (revalidation needs
    the network). Cancel now keeps the Worker; the cancelled preparation finishes there and its
    answer is ignored. A fatal module error or an element removed for more than 10 s still need
    the network to start a new Worker; The first line of
    `vorqalux-sender-notice.txt` still says "EXPERIMENTAL" (no decision yet to change it).

### Desktop application (Windows, Linux, macOS)

- 0.3.5 (released on GitHub on 2026-12-28, tags `windows-v0.3.5`, `linux-v0.3.5` and `macos-v0.3.5`),
  one version for the three systems: by default the application now sends the same signal as the
  Android and iPhone applications and the Web sender. Every published receiver reads both signals; the
  format does not change.
  - The most robust type of the default program is `c6:0` instead of `c8:0`
    (`c2:3x4,c2:2x3,c4:3x4,c6:0x5`).
  - A state lasts 50 ms whatever the refresh rate: 3 refreshes at 60 Hz, 6 at 120 Hz, the next whole
    number when 50 ms is not a multiple (8 at 144 Hz). It was 6 refreshes everywhere, so 100 ms at 60 Hz.
  - The frame leaves 8 black pixels on each edge of the screen, as the other senders do. On a
    1920 x 1080 screen the module goes from 10 pixels, never filmed, to 20. The computed rate there
    is 164 KiB/s: more than before at 60 Hz (127), less at 120 Hz (255).
  - `send --profile fast` without `--program`, `--code`, `--cell` or `--single-pass` sends this
    signal too (it sent a single type, `c2:1`, for 8 refreshes). With one of them nothing changes: the
    previous command lines give the same images, bit for bit. New value `--hold auto` (50 ms).
  - Tried on 2026-12-28: the Windows executable 0.3.5, with its default settings, sent to a Galaxy S24+
    held by hand (published Android application 0.3.5), which received a file of 300,000 bytes from a
    1920 x 1080 screen at 75 Hz and a file of 1 MiB from a 3200 x 2000 screen at 120 Hz. One set of
    devices. On Linux and macOS the automatic tests pass (test suite of the repository on Linux, tests
    of the application on an Intel Mac); nothing new was tried there with a screen and a camera.
    Receiving with a real webcam was not tried again with 0.3.5 (NOT RUN).
  - Checked without a screen or a camera: the images are identical to those of the Web sender and
    of the phone engine in the same area; the receiver of the applications rebuilds the file (simulation).
- 0.3.5 also carries the two corrections of 2026-12-28 on received files (see "Changed" below) and, for
  Windows, which goes from 0.3.3 to 0.3.5, the two changes marked 0.3.5 under "Windows application" below.

### Linux application

- 0.3.4 (GitHub release `linux-v0.3.4`), first version for Linux, packages (IND-I2-45): a `.deb`
  (amd64) and a `.tar.gz` (x86_64), built by `tools/build-linux-packages.sh` in containers. The program
  needs glibc 2.30 or later. The `.deb` recommends the system tools the application
  uses (clipboard, links, file chooser, Vulkan driver). The desktop entry declares no file type:
  with one, VORQALUX became the default application for files of unknown type. Windows and full-screen
  sending were seen on a virtual display with a software Vulkan driver; **not yet on a real screen, nor
  with a real webcam**. The license texts missing from the `spirv` and `accesskit` crates, among them the
  BSD text of the Chromium code that `accesskit` derives from, were taken from their repositories.
- 0.3.4, build (IND-I2-41): the desktop application now builds under Linux (Vulkan, X11, file
  chooser through the desktop portal) and passes its tests that need neither a screen nor a camera.
  Thirteen crates enter `Cargo.lock`, none of them in the Windows build.
- 0.3.4 (IND-I2-44): desktop services through the tools already present on the
  system, **never seen on a real desktop**. Opening a link or a folder uses `xdg-open` or `gio`. Copying a
  text uses `wl-copy`, `xclip` or `xsel` and says "Copié" only after the whole text was read back; without
  any of them, as on a default Ubuntu, copying is refused and the screen says what to install. The screen is
  kept on under GNOME only; elsewhere the application says before sending that it may go dark. When one of
  these gestures fails, the screen says why. Without a known home folder, receiving is refused with a
  message instead of writing in the current folder. When the system asks the application to stop during a
  reception, the reception ends cleanly, which puts the webcam settings back. The packages install
  a desktop entry. No new crate; no build gets a new dependency.
- 0.3.4 (IND-I2-42): receiving through a webcam is written for 64-bit Linux
  (V4L2: YUYV, NV12 and GREY images; exposure and gain set, then put back). **It has never opened a
  real webcam**: it was only tried against a simulated driver. On Windows, the camera modes,
  settings and messages are meant to be unchanged.
- 0.3.4 (IND-I2-43): MJPEG images are decoded (brightness only),
  because most USB webcams are expected to offer 1920x1080 at 30 images per second only that way.
  Such a mode is chosen after the plain formats of the same size and rate. An unreadable image is
  skipped and counted; 150 in a row end the reception with an error. Tried on generated images only,
  **never on images from a real webcam**. Two crates enter `Cargo.lock` (`zune-jpeg`, `zune-core`),
  neither of them in the Windows or macOS build.

### macOS application

- 0.3.4 (GitHub release `macos-v0.3.4`), first version for macOS, sending only (IND-I2-48): a disk image
  with the universal application, for Intel (macOS 10.15 or later) and Apple Silicon (macOS 11 or later),
  signed with a Developer ID and notarised, built by `tools/build-macos-app.sh`. The Apple Silicon half
  has been built and never run, for lack of such a Mac. The home screen and the expert
  tools no longer promise the camera on macOS, where receiving is not available yet; nothing changes on
  Windows and Linux. The `-psn_…` argument that the Finder may add when it opens an
  application is ignored on macOS: it would have closed the application without a message. The
  third-party notices now carry the MIT text of ten components whose archives have none.
- 0.3.4, build (IND-I2-46): the desktop application now builds on an Intel Mac under macOS 10.15 (Metal)
  and passes its tests that need neither a screen nor a camera. Its window has been opened there;
  **full-screen sending has not been seen on a Mac screen yet**. Receiving through a camera
  is announced as not available yet. Written, but not yet tried from the application: opening a link
  and a folder, copying a text; tried by a test without a window: keeping the screen on. Three crates
  enter `Cargo.lock`, none of them in the Windows or Linux build.

### Windows application

- Not released, `vq-webcam-rx` on every system: when its output is closed during a reception (closed
  terminal, reader of a pipe gone), the tool no longer stops with an error before finishing: the
  session is finalized, a complete file is delivered and the report is written.
- 0.3.5 (already in Linux 0.3.4), receiving through a webcam: if the capture
  code itself fails (a panic, none known), the reception no longer waits for a stop:
  the camera is closed and its settings are put back, and the command-line tool `vq-webcam-rx` exits with an error. The screen of the desktop
  application, however, stays frozen on the reception: the application has to be closed (not
  corrected, IND-I2-50).
- 0.3.5 (already in Linux and macOS 0.3.4), received files: when "Ouvrir le dossier" fails, the
  end screen now says so, with the cause under "Détails" (nothing was shown before).
- 0.3.5, installer: it now also installs `COPYRIGHT-library.html`, the notices of the Rust standard
  library, and the third-party notices carry the BSD text of the Chromium code that `accesskit` derives
  from. Both were missing from Windows 0.3.3.
- 0.3.3 (signed installer released on GitHub on 2026-12-24, tag `windows-v0.3.3`): one correction
  for the user, in the check of a received text or link (IND-I2-40). Screens, texts, folders, camera settings and
  logs do not change, and nothing changes in what is sent or in the files that are saved.
  - What 0.3.2 did: before showing a received text or link, it read the saved file, then opened it a
    second time by its path to compute its SHA-256 and compare it with the one announced by the
    sender. The bytes shown and the bytes checked were the same only if the path still led to the
    same file at that instant. The file was locked in between, but the lock holds the file, not its
    path, and a file server may not enforce it.
  - When it could be seen, in two narrow cases: a folder of the reception path was a junction or a
    link, redirected at that instant by a program running on the same PC or by another account
    allowed to write in a shared parent folder; or the user had chosen a reception folder on a file
    server that does not enforce the lock, and another account, or the server itself, changed the
    file at that instant. A text or link other than the one checked could then be shown. The address
    shown was the one that a click would open, and nothing opened without a click. The sender on the
    other screen could not cause it. In a folder of the same PC without a junction, shared or not,
    the lock holds. Low severity.
  - What 0.3.3 does: it opens the file once and computes the SHA-256 on the very bytes that it then
    shows. A SHA-256 tells that the content is the one announced, not who sent it.
  - Reproduced on the code of 0.3.2 by a test with a junction; the same test passes with the
    correction. The second case was imitated by an opening that locks nothing. No real network
    share was tried. Only 0.3.2 has this defect: earlier versions do not have this screen.
- 0.3.3, inside: everything the application asks the operating system for now goes through one module
  (`apps/desktop/src/system.rs`), and the camera through another (`apps/webcam-rx/src/camera.rs`), in
  preparation for Linux and macOS (IND-I2-40). Neither system is supported: the application still
  does not build there.
- 0.3.2 (signed installer released on GitHub on 2026-12-23, tag `windows-v0.3.2`):
  "Texte reçu" / "Lien reçu" screen, copy
  button that says "Copié", copy of a name already taken numbered before the extension, small
  contents received without waiting for a whole block. The interface stays in French. Tried on real
  hardware on 2026-12-22 with an executable of an earlier revision (`885416a`, still numbered
  0.3.1, without the small contents), once each: a link and a text received from a phone
  through a laptop webcam, the address and the text copied to the real clipboard, the link opened
  in the real browser, and a file of 35,651,584 bytes sent to the phone (SHA-256 identical). The
  signed installer was tried on 2026-12-23 on the development PC: installed over 0.3.1, the
  application reports 0.3.2, the installed executable is the signed one, its data are kept; it then
  received files through the webcam, and a copy was numbered (`partage (6).txt`). Not tried with
  the installed 0.3.2: the "Send to" entry, uninstallation, the "Copié" and "Ouvrir le lien" buttons
  on screen, a real double click, a closed browser, SmartScreen on a clean PC.
- 0.3.2, small contents (ADR 0022, IND-I1-37): the receiver no longer waits for the zero padding
  that follows a file shorter than its 262,144-byte block; no remaining time is shown once every
  symbol is there. Tried in one session on 2026-12-23 with a test executable built from `681052d`,
  not the one of 0.3.2, set to accept automatically (figures under "Added" above; report
  `research/reports/SEANCE_petits_contenus_2026-12-23.md`). The time limits set beforehand were met
  for the 55-byte text and for 10 KiB, with one reservation: the channel condition written with
  them was met by a single text take. For 100 KiB the limit was not met and the takes are not
  conclusive: the webcam had been left by mistake at settings other than the recommended ones, and
  the share of each setting is not known. Reading the code and a simulation rule out the content
  of the files; the spread between those takes has no established cause. The same evening, with the
  signed 0.3.2 installed and the recommended settings, one take of 100 KiB met both the time limit
  and the channel condition, and one 55-byte text met the time limit. The criterion asked for three
  takes of 100 KiB; the other takes under the right conditions are still to be done.
- 0.3.2, text and link screen (IND-I2-20): when a received
  file is a short text or a single web link (ADR 0019), the end of the simple Receive screen
  shows it as such (labels in French, like the rest of the application). The rule is the one of
  the receive core, applied in the reception thread to the delivered copy, read again and checked
  against the SHA-256 of the manifest. A text is shown read only, with invisible and
  bidirectional characters made visible, and is copied on a click ("Copier"); only the first
  8,192 characters of a long text are shown, copying keeps the whole text (a text that contains
  U+0000, where the Windows clipboard format stops, is not copied and the screen says so). A link
  shows its site on its own line, in lower case, and the full address as received; "Ouvrir le lien" checks the address and its site again
  with the core, then hands the address alone to the default browser (`ShellExecuteW`, verb
  `open`, no command interpreter, no parameters); the address can also be copied. Nothing is
  opened or copied without a gesture (a click, or Enter or Space on a button the user moved to):
  a held key counts once, the same button acts again only one second after the previous gesture
  has ended (even if Windows is slow to start the browser), and these buttons
  are inactive for half a second when the screen appears. No sender is named, and nothing is said
  about the safety of the site. There is no "Share" button on Windows. An empty text, or one made only of blanks, is
  shown like an ordinary file; ordinary files keep the same end screen. The `.txt` file is still
  saved as before (`Downloads\VORQALUX`). The expert tools keep their end screen. Tried first
  without a camera (simulated camera, off-screen pictures of the screen); on 2026-12-22, a link and a text were received from a real phone with the webcam of a laptop, the
  address was copied to the real clipboard and the link opened in the real browser, once each; a
  real double click and a closed browser were not tried.
- 0.3.2: after a copy, the button itself says "Copié" on a light green background for
  two seconds, then takes its label back (the small line under the button had not been noticed in
  that session). Opening the link no longer removes this confirmation. A failure (copy or link) is
  shown in a filled band under the buttons until the next gesture. Not yet seen on a real screen.
- 0.3.2: a received file whose name is already taken in the reception folder keeps its
  extension (see "Changed" below).
- 0.3.1 (signed installer released on GitHub on 2026-12-18, tag `windows-v0.3.1`; installation,
  update over 0.3.0 and uninstallation tried on one PC): the About screen no longer shows "Prototype de recherche." ("Research
  prototype."); it keeps the version, the short description, the "Outils experts" part and the
  flashing screen consent line. The application now has its own version number in
  `apps/desktop/Cargo.toml`; the other crates of the workspace stay at 0.3.0. No other change.

### Changed

- Two defects found by the fuzzing targets, fixed on 2026-12-28 and released the
  same day in the desktop application 0.3.5 (in no other released application yet). A persisted session is no longer resumed when its file exceeds
  `Limits::max_file_size` (`RxError::FileTooLarge`): the limit applied to a manifest read from the
  screen, not to one read back from the disk. `sanitize_name` could return a Windows device name
  (`nul`) after shortening a name longer than 128 bytes; a manifest cannot carry such a name.
  Neither could be reached from a filmed screen.
- Applications (2026-12-23; released in Windows 0.3.2, Android 0.3.5 and iPhone 0.3.3): on Android and iPhone the "signal lost" and "move
  closer" messages stay active at 99 % until the bytes are proven; on Windows no remaining time is
  shown once every symbol is there; in the Web receiver (prototype) the percentage never goes down
  for the same file. The durations shown when sending do not change.
- Name of the copy when a received file has a name already taken in the output folder
  (`vq-webcam-rx --out`, and the reception folder of the Windows application from 0.3.2; written on
  2026-12-22, released on 2026-12-23): `partage (1).txt`, then `partage (2).txt`, instead of
  `partage.txt.1`, `partage.txt.2`, which no longer opened with a double click. The number goes before the last
  extension (`archive.tar.gz` gives `archive.tar (1).gz`) or at the end of a name without
  extension. What follows the last dot counts as the extension unless it contains a space, as
  Windows reads it: `rapport v1.2` gives `rapport v1 (1).2`, a valid name to be aware of.
  **This changes the output of the command line**: the path shown on the console
  (`FICHIER RECONSTRUIT : …`) and, in the JSON report, the fields `fichier.copie` and `verdict`.
  The per-frame journal does not contain this name. The name in the session and in the manifest
  does not change. The copy is now created exclusively: two receptions that end at the same time
  in the same folder cannot overwrite each other. After 9,999 numbered copies of one name the
  delivery fails and the file stays in the store: message and exit code 1 on the command line; the
  simple Receive screen of the Windows application only says "Réception arrêtée", the cause being
  under "Détails" (`IND-I2-33`). Copies already
  named `partage.txt.1` are left as they are. On Windows, the modification date of the copy is
  now the time of the copy (it was the date of the file in the store).
- Repository layout: the original kit (specification, reference vectors, Python checkers,
  `SHA256SUMS.txt`) moved unchanged to `docs/spec/`; research reports, the qualification matrix,
  the Optical Lab and the bench scripts moved under `research/` (`research/reports`,
  `research/MATRIX.md`, `research/lab`, `research/tools`). Short guides in `crates/`,
  `research/`, `docs/spec/` and `tools/`. New blocking check `tools/check_links.py` (relative
  links, GitHub links, path tables, old paths).
- The published WebAssembly module no longer contains paths of the build machine.
- Tests no longer write to a hard-coded `D:/…` directory, which became a relative folder inside
  the source tree on Linux or macOS. `VQ_TEST_TMP` is read by these tests only: the shared
  helpers of the `crates/ffi` tests and two tests of `crates/vorqalux-rx` (temporary folders in
  `$VQ_TEST_TMP/ffi-tests`, or directly in the system temporary folder when the variable is not
  set), and the three heavy volume tests, ignored by default (`crates/content/tests/large.rs`,
  `crates/rx/tests/volume.rs`, `apps/cli/tests/t09_volume.rs`: their own variable
  `VQ_LARGE_DIR`, `VQ_RX_WORK_DIR` or `VQ_WORK_DIR`, then `VQ_TEST_TMP`, then the build folder,
  never the system temporary folder). Other tests write where they always did (build folder or
  system temporary folder). An empty value counts as unset; a relative value makes the test
  fail. New blocking check `tools/check_chemins_essais.py`: no drive letter in string literals
  of the tracked Rust code under `crates/`, `apps/` and `examples/`. Tried on Windows and,
  on 2026-12-22, on Linux with gcc 15.2 without `VQ_TEST_TMP` (full suite at revision `a161265`,
  source tree clean afterwards). Not run: macOS, Linux with Clang, the heavy volume tests at full
  size.
- C interface tests: an Apple silicon Mac is now recognized (`aarch64-apple-darwin`; any system
  other than Windows and Linux used to get `x86_64-apple-darwin`). Never run on macOS. Clang is
  chosen with `CC=clang` (C++ goes through the same driver, `CXX` is not read); Clang not tried.

## [0.3.0] - Unreleased

First version number shared by all crates and applications of the workspace.

### Added

- Windows application with two actions, Send and Receive: Send shows a file on screen in full
  screen or in a resizable window; Receive reads it with the computer's webcam.
- Camera preview on the Windows Receive screen, to aim the webcam (display only).
- Android application with the same two actions: Send shows the file inside the app area,
  Receive reads it with the phone camera.
- Android share target: a file shared from another app opens Send directly.
- Receive asks for consent before each announced file (Receive or Refuse), on Windows and Android.
- One shared fitting rule for the emission surface, whatever its size (full screen, window,
  area inside the Android system bars).
- Application icon from the brand kit on Windows and Android.
- Library crates `vorqalux-tx` (emission) and `vorqalux-rx` (reception), with no reception code
  in the emission dependency graph and no emission code in the reception graph.

### Changed

- Public names: the Windows application binary is `vorqalux.exe` (was `vorqalux-tx.exe`), the
  research command line tool is `vorqalux-lab.exe` (was `vorqalux.exe`), and the Android
  application id is `com.vorqalux.app` (was `com.vorqalux.receiver`).
- All crates and applications now carry version 0.3.0 (previously 0.1.0 and 0.2.1); Android
  `versionCode` is 4.

### Notes

- No network access and no return channel: the sender never learns what a receiver got.
- The optical signal and the file formats are unchanged in this version.
