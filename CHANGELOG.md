# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (0.x: no stability promise yet).

## [Unreleased]

### Status on 2026-12-18

- Android application published on Google Play (production) on 2026-12-16 with version 0.3.2;
  version 0.3.3 online since 2026-12-18.
- Windows application 0.3.0: signed installer published as the GitHub release `windows-v0.3.0`.
- Web sender online on vorqalux.com; its archive is the GitHub release `web-v0.3.0`.
- iPhone application 0.3.2 (`apps/ios`): built, signed and archived by the Codemagic workflow
  `ios-testflight` (Xcode 27.2); builds 2 and 3 distributed through TestFlight. Receiving and
  sending a file were tried by the project owner on an iPhone with build 2 on 2026-12-17.
  Build 3 (same code, iPhone only) was submitted to App Store review on 2026-12-17 and has been
  on the App Store since 2026-12-18 (https://apps.apple.com/app/id6848548407); no test of the
  version installed from the App Store is recorded. The XCTest suite is not run by
  `ios-testflight`; no run of the `ios-test` workflow, which runs it, is recorded.
- C interface: tests pass on Linux with gcc and g++ 15 under `-Wall -Wextra -Werror` (53 tests
  of `crates/capi` on an Ubuntu machine, 2026-12-17); built for iOS (arm64) and used by the
  iPhone application. Not built for Android or macOS.
- Full check suite `tools/ci.sh`: passes on Linux (1,053 tests passed, 0 failed, 2026-12-17;
  the steps that need a headless browser, the desktop application and the JVM test of the
  Kotlin SDK are not run there) and on Windows.
- Web receiver (`web/receiver`): prototype, not published. Saving the received file was fixed
  on 2026-12-18 and has not been tried again on a real phone.

### Added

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

- 0.3.3 (versionCode 7, sent to Google Play review for production on 2026-12-18 and published
  on Google Play the same day; same native libraries as 0.3.2; not tried on a real phone): the About screen no longer shows "Prototype de recherche." ("Research prototype.");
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

### Windows application

- 0.3.1 (signed installer released on GitHub on 2026-12-18, tag `windows-v0.3.1`; installation,
  update over 0.3.0 and uninstallation tried on one PC): the About screen no longer shows "Prototype de recherche." ("Research
  prototype."); it keeps the version, the short description, the "Outils experts" part and the
  flashing screen consent line. The application now has its own version number in
  `apps/desktop/Cargo.toml`; the other crates of the workspace stay at 0.3.0. No other change.

### Changed

- Repository layout: the original kit (specification, reference vectors, Python checkers,
  `SHA256SUMS.txt`) moved unchanged to `docs/spec/`; research reports, the qualification matrix,
  the Optical Lab and the bench scripts moved under `research/` (`research/reports`,
  `research/MATRIX.md`, `research/lab`, `research/tools`). Short guides in `crates/`,
  `research/`, `docs/spec/` and `tools/`. New blocking check `tools/check_links.py` (relative
  links, GitHub links, path tables, old paths).
- The published WebAssembly module no longer contains paths of the build machine.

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
