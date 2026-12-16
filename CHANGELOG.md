# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (0.x: no stability promise yet).

## [Unreleased]

### Added

- Web sender: the `<vorqalux-sender>` custom element and its WebAssembly engine (`web/sender`,
  `crates/web-tx`), built by `tools/build-web.sh` into a self-contained package of four files.
  The page reads the chosen file in the browser and never uploads it. Files up to 32 MiB. Tried
  in Chrome on a laptop screen towards the Android application (see
  `docs/reports/WEB_premiers_essais.md`); other browsers have not been tried.
- Source of the website vorqalux.com (`site/`): a static, bilingual site generated with the
  Python standard library, with its own checks (`site/check.py`).
- Reference fingerprints recorded for version 0.3.0.

### Android application

- 0.3.2 (versionCode 6, not published yet): larger camera preview on the Receive screen in
  portrait, aiming hint placed inside the frame, and a frame drawn on the camera image itself, so
  that what is inside the frame is what the receiver reads.
- 0.3.1 (versionCode 5, internal testing on Google Play since 2026-12-14): Receive now works on
  cameras that do not offer manual exposure. The application falls back to automatic exposure
  with a negative compensation, locks it once the scene is metered, and meters again while
  nothing is decoded. Tried on a Galaxy S24+ with the fallback forced; not yet tried on a phone
  that needs it.

### Changed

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
