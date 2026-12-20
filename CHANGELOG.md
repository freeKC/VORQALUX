# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (0.x: no stability promise yet).

## Releases and tags

The public repository is a series of snapshots of the whole public tree, pushed one after the
other to `main`. Its tags and its history follow these rules (decided on 2026-12-20):

- A published tag is never moved and never deleted. A corrected build gets a new tag.
- Each tag (`web-vX.Y.Z`, `windows-vX.Y.Z`, `ios-vX.Y.Z-N`, N being the build number) points at
  one snapshot and carries the whole public tree of that snapshot (Web sender, Rust crates with
  the C header, Kotlin files of the JNI binding), not only the files of the target it names.
- The public history of `main` is linear: snapshots are pushed without rewriting history.

On 2026-12-20 the public history has 53 snapshots and no merge commit. Its tags are `web-v0.3.0`,
`windows-v0.3.0`, `windows-v0.3.1`, `ios-v0.3.2-1`, `ios-v0.3.2-2` and `ios-v0.3.2-3`, all
lightweight tags (no annotation, no signature).

## [Unreleased]

### Status on 2026-12-18

- Android application published on Google Play (production) on 2026-12-16 with version 0.3.2;
  version 0.3.3 online since 2026-12-18, version 0.3.4 since 2026-12-20.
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
  the question stays open with counsel.
- Tags and public history: rules in "Releases and tags" above.

### Added

- Recognition of a delivered file as a file, a short text or a single link (not released; only
  the Android application calls it, from version 0.3.4):
  `vorqalux_rx::delivered::classify_delivered`, a pure function of
  the receive core (`crates/rx/src/delivered.rs`) applied after the SHA-256 check. A `.txt`
  file of at most 64 KiB of valid UTF-8 is a text; a text that is one `http` or `https`
  address, without user part, ASCII only and at most 2,048 bytes, with a canonical dotted IPv4
  address if the host looks numeric and no IPv4 address hidden in an IPv6 one, is a link.
  `display_text` makes control and format characters (Unicode category Cf, table pinned to
  Unicode 16.0, tag characters included) visible for display, except U+200C, U+200D and U+00AD;
  `is_display_hidden` tells which characters it replaces. Published test vectors
  (`crates/rx/tests/contenu_livre/`: 124 classification and 19 display cases written by hand,
  400 generated cases), read by the Rust tests and by an independent Python oracle, which
  `tools/ci.sh` now runs and which does not depend on the Unicode version of the Python that
  runs it. The received file is still written as before; nothing is opened. Exposed through the
  JNI bridge of the Android application (`nativeClassifyDelivered`, JNI interface 2.6); not
  through the C or WebAssembly interfaces yet.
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

- 0.3.4 (versionCode 8; release build tried on a Galaxy S24+ on 2026-12-20; sent to Google Play
  review for production on 2026-12-20 and published on Google Play the same day; the version
  installed from Google Play has not been tried on a phone yet; `libvq_ffi.so`, JNI interface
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
