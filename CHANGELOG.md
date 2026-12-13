# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (0.x: no stability promise yet).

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
