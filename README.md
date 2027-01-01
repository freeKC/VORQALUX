<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/banner-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/banner-en-light.svg">
  <img alt="VORQALUX: Data travels as light. The open optical file transfer protocol." src="assets/brand/banner-en-light.svg" width="100%">
</picture>

<p align="center"><b>Data travels as light.</b><br>
The open optical file transfer protocol: from a screen to a camera, in one direction, with no network.</p>

<p align="center"><a href="https://vorqalux.com/">vorqalux.com</a> · <a href="https://vorqalux.com/try/">Try it in your browser</a> · <a href="https://youtu.be/LBwQS1587tA">The film (72 s)</a> · <a href="https://youtu.be/Hj10lWeiZ94">Developer tutorial</a> · <a href="README.fr.md">Version française</a> · <a href="#measured-results">Results</a> · <a href="#for-developers">SDK</a> · <a href="#build-from-source">Build</a></p>

> [!WARNING]
> **The signal flickers.** While sending, the screen changes image about twenty times per
> second. People with photosensitive epilepsy or sensitivity to flashing light should not look at
> it. Point the screen at the camera, not at people, and stop at once in case of discomfort.

## What it is

A screen shows a file as a sequence of images; a camera films them; the receiving device rebuilds
the file and keeps it only if its SHA-256 matches the one the sender announced. No network,
pairing or account is involved: the two devices only need to see each other. The protocol has no
acknowledgement and the sending software reads nothing back, so any number of cameras can film the
same emission, by construction (tried with several receivers at once; not measured yet).

The SHA-256 check is about integrity: the file received is the file announced, bit for bit.
Protecting the content itself is the job of the optional encryption with a code, which is on the
roadmap.

VORQALUX is released under the Apache License 2.0, at version 0.3, and designed as an open standard:
the format, the reference code and independent test vectors are all in this repository.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/01-screen-to-camera-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/01-screen-to-camera-en-light.svg">
  <img alt="A screen sends a file by light to a phone camera, with no other link between the two devices" src="assets/diagrams/01-screen-to-camera-en-light.svg" width="100%">
</picture>

## Try it

Open [vorqalux.com/try](https://vorqalux.com/try/) on a computer. The page turns the browser into
a sender: the file you pick is read by the browser and never uploaded. A 0.7 MiB demo file is
offered for a first try. On the phone, the VORQALUX application receives: it is on
[Google Play](https://play.google.com/store/apps/details?id=com.vorqalux.app) for Android and on the
[App Store](https://apps.apple.com/app/id6848548407) for iPhone. The same page also offers to
[receive with the browser](https://vorqalux.com/try/#receive): this is an experimental prototype, and
it is slow: about 5 KiB/s on 30 December 2026, with a PC webcam filming a phone screen, in a trial stopped
before the end.

For it to work the first time: screen brightness up, the whole flickering area inside the frame
shown by the phone, phone held 40 to 60 cm away and steady.

## Measured results

Every figure below carries the label of its report: **MESURE** (a real screen filmed by a real
phone), **SIMULATION** (no optical channel), **CALCUL** (computed from measurements). Hardware: one
Windows laptop screen (3200 × 2000, 120 Hz) and one Samsung Galaxy S24+. KiB = 1,024 bytes. The
reports are in French.

| What | Result | Label | Report |
|---|---|---|---|
| Best useful rate, decoded offline on a PC | A 30 MiB file filmed in 23.6 s, rebuilt with an identical SHA-256: 1,303.5 KiB/s at the setting chosen for the fast profile FF1 (1,745.4 KiB/s at an experimental setting); one run per setting, 4 December 2026 | MESURE | [FF1_seanceB.md](research/reports/FF1_seanceB.md) |
| Real time on the phone, criteria published in advance | A 12 MiB file rebuilt on the phone during capture in all 8 counted trials, 15.41 to 23.02 s, that is 534 to 797 KiB/s (laboratory setting, camera opening and aiming excluded); 10 December 2026 | MESURE | [H_seance.md](research/reports/H_seance.md) |
| From a web page in Chrome | 8 MiB sent from the browser sender to the Android app, phone held by hand, in 34.5 to 38.3 s (214 to 237 KiB/s, bounded estimate, single run); then 1 MiB in full screen in under 5 s, immediate stop; 16 December 2026 | MESURE | [WEB_premiers_essais.md](research/reports/WEB_premiers_essais.md) |
| At about 64 cm, 1280 × 720 capture | File rebuilt in real time 4 times out of 4, in 41.3 to 41.5 s, with the receiver default adopted since; 11 December 2026 | MESURE | [I_seance.md](research/reports/I_seance.md) |
| Interrupted, then resumed | A 4 MiB transfer stopped by force, resumed, rebuilt with an identical SHA-256; 2 December 2026 | MESURE | [M3_physique_essai2.md](research/reports/M3_physique_essai2.md) |
| One emission, six capture modes in a row | File rebuilt in five modes, from 3840 × 2160 down to 640 × 360, decoded offline; the pre-registered wide-range criterion is not met | MESURE | [G_seance.md](research/reports/G_seance.md) |
| Phone screen to a laptop webcam | A 1 MiB file rebuilt in real time at 36.7 KiB/s, expert settings, one webcam; 13 December 2026 | MESURE | [SEANCE_webcam_2026-12-13.md](research/reports/SEANCE_webcam_2026-12-13.md) |
| Transport layer alone | 100 GiB with 10 % independent packet loss, identical SHA-256, no optical channel | SIMULATION | [T09_logical_100GiB.md](research/reports/T09_logical_100GiB.md) |

Since session G, each measurement session freezes its criteria and predictions in a registry
published before the counted trials; later analyses are labelled DIAGNOSTIC and never change the
verdict. Results that miss their criterion stay published. Several receivers filming the same
emission have been tried informally; the measured session is still to be run, and its protocol is written
([DEUX_RECEPTEURS_protocole.md](research/reports/DEUX_RECEPTEURS_protocole.md)).

## Who it is for

- **Developers**: two devices that share no network, and a file to move between them. Two Rust
  libraries and a web component, below.
- **Organisations**: an optical channel that the organisation chooses to authorise. It is one way
  by design, carries one file at a time, and asks for consent before each file. It can be audited:
  the code is open, the format is written down, and every file comes with its SHA-256. No server
  sits between the two devices, and no radio link is needed for the transfer.
- **Integrators and device makers**: a kiosk, a display or an instrument with a screen and no
  reason to join anyone's Wi-Fi.
- **Researchers and teachers**: every session, registry and replay tool is in the repository.

More scenes, each with its maturity (possible today, in development, imagined), on the
[use cases page](https://vorqalux.com/use-cases/).

## An open standard

The transport format (V1 packets, manifest, Merkle tree, RaptorQ fountain code per RFC 6330) and
the first optical profile, P0, are written down in this repository, with V1 test vectors produced
by programs written apart from the reference code, using the Python standard library. A sender or
receiver written from these documents is compatible with the P0/V1 format today. A draft of the 1.0
specification, a working document published on 28 December 2026, describes the whole, fast profile
FF1 included: [`docs/spec/1.0/`](docs/spec/1.0/README.md). It is not version 1.0 yet: its "Path to
1.0" section says what is missing. The format is experimental, version 0.x. No standards body has
adopted it, and the reference code is
the only complete implementation so far.

To implement the protocol, start with [docs/sdk/en/protocol.md](docs/sdk/en/protocol.md), then
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and check your output:

```sh
python docs/spec/reference_vectors.py --check
```

A second implementation would test the format where the reference code cannot: open an issue and
we will point you to the right vectors.

## For developers

The SDK documentation is in [docs/sdk/en/](docs/sdk/en/index.md). Everything is experimental. The
Rust crates are published on crates.io, at 0.4.0, and may change their API in any 0.x version:
`cargo add vorqalux-tx vorqalux-rx` (documentation on docs.rs: [vorqalux-tx](https://docs.rs/vorqalux-tx), [vorqalux-rx](https://docs.rs/vorqalux-rx)).

| Stack | What exists | Status |
|---|---|---|
| Rust | [`vorqalux-tx`](crates/vorqalux-tx) to emit, [`vorqalux-rx`](crates/vorqalux-rx) to receive; the emission side holds no reception code and the reception side no emission code, a rule enforced by the project checks | Experimental, 0.4.0 on crates.io: [tx](https://crates.io/crates/vorqalux-tx), [rx](https://crates.io/crates/vorqalux-rx) |
| Web | `<vorqalux-sender>` element, engine compiled to WebAssembly, files up to 32 MiB: [web/sender](web/sender), [crates/web-tx](crates/web-tx). `<vorqalux-receiver>` element to receive: [web/receiver](web/receiver), [crates/web-rx](crates/web-rx) | Sender experimental, tried in Chrome on real hardware; receiver a prototype |
| C | [`vorqalux.h`](crates/capi/include/vorqalux.h), functions prefixed `vqtx_` and `vqrx_`, two example programs | Experimental, ABI 3.5 in the repository; [archives 3.4.0](https://github.com/freeKC/VORQALUX/releases/tag/capi-v3.4.0) for Windows, Linux and macOS (Intel Macs); the iPhone application 0.3.3 uses 3.2 |
| Kotlin | `com.vorqalux.sdk` | Experimental, version 0.1.0 published on Maven Central (`com.vorqalux:vorqalux-sdk`); used by the Android application built from the source code, tried with a camera on 1 January 2027 on a single phone; not used by the published Android application (0.3.5) |

From the emission example, the first lines of a transfer: open the file as a session, then choose
the frame size of the fast profile.

```rust
let stop = AtomicBool::new(false); // set it to true to cancel the preparation
let session = TxSession::open(file, &TxConfig::default(), &mut |_, _| {}, &stop)?;
let mut format = Ff1Format::default_for(1280, 720); // frame size in physical pixels
format.code = 1; // LDPC code 1 (rate 1/2), the default FF1 code
```

The two examples run end to end without a screen: one writes a carousel tour as images, the other
reads them back and publishes the file once its SHA-256 is verified.

```sh
cargo run -p vorqalux-tx --example send_states -- <file> <image folder>
cargo run -p vorqalux-rx --example receive_states -- <image folder> <reception folder>
```

In a web page, two lines put a sender on screen (the start is always a click from the visitor,
after the component's own photosensitivity warning):

```html
<script type="module" src="/demo/vorqalux-sender.js"></script>
<vorqalux-sender lang="en"></vorqalux-sender>
```

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/05-sdk-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/05-sdk-en-light.svg">
  <img alt="Two portable Rust libraries, one to emit and one to receive, with the platforms they aim at" src="assets/diagrams/05-sdk-en-light.svg" width="100%">
</picture>

## Platforms

| Platform | Role | Status |
|---|---|---|
| Android | Send and receive | Version 0.3.5 on [Google Play](https://play.google.com/store/apps/details?id=com.vorqalux.app) |
| Windows | Send, and receive with a webcam | Version 0.3.5: [signed installer](https://github.com/freeKC/VORQALUX/releases/tag/windows-v0.3.5) |
| Web | Send from a web page | Sender 0.4.0, online at [vorqalux.com/try](https://vorqalux.com/try/); experimental; reception in the browser online on the same page, as a prototype |
| Linux | Send, and receive with a webcam | Version 0.3.5: [`.deb` package and archive](https://github.com/freeKC/VORQALUX/releases/tag/linux-v0.3.5) (x86_64, glibc 2.30 or later) |
| macOS | Send | Version 0.3.5: [signed and notarised disk image](https://github.com/freeKC/VORQALUX/releases/tag/macos-v0.3.5) (Intel Mac with macOS 10.15 or later, Apple Silicon with macOS 11 or later) |
| iOS | Send and receive, on iPhone | Version 0.3.3 on the [App Store](https://apps.apple.com/app/id6848548407) (iOS 16 or later); sources in [apps/ios](apps/ios) |
| Meta Quest 3 | Headset application | In progress: a first integration in Immuch360, an application for Meta Quest 3 |

The site keeps the status of each platform up to date on its
[download page](https://vorqalux.com/download/).

## Downloads

Published builds appear on the [Releases](https://github.com/freeKC/VORQALUX/releases) page of
this repository, each with its SHA-256; the [download page](https://vorqalux.com/download/) of the
site says what is available and how to install it.

To build a C program without this repository, the [C interface 3.4.0](https://github.com/freeKC/VORQALUX/releases/tag/capi-v3.4.0)
comes as three archives (experimental, checked on a simulated reception): Windows x64 (needs the Microsoft
Visual C++ runtime; DLLs signed), Linux x86_64 (glibc 2.30 or later; not signed) and macOS 10.15 or later on
an Intel Mac (libraries signed and notarised).

Each release has a tag (`web-v…`, `windows-v…`,
`linux-v…`, `macos-v…`, `capi-v…`, `ios-v…`) that points at a snapshot of this whole repository. A published tag is never moved or
deleted, and the history of `main` is linear, pushed without rewriting
([CHANGELOG.md](CHANGELOG.md#releases-and-tags)).

## Build from source

The commands below are the ones recorded in the repository.

- Rust workspace, from the repository root: `cargo test --locked --workspace --exclude vorqalux-desktop`.
  The excluded package is the desktop application (`apps/desktop`), which declares
  `rust-version = "1.95"`; the rest of the workspace declares `rust-version = "1.85"`. On
  2026-12-13 a fresh clone was built and tested this way on a second machine under Linux: 904
  tests passed, 0 failed.
- Desktop application, on Windows, Linux or macOS: package `vorqalux-desktop` in `apps/desktop`
  (`cargo build -p vorqalux-desktop`, Rust 1.95 or later). The Linux packages are built by
  `tools/build-linux-packages.sh`, the macOS application by `tools/build-macos-app.sh`.
- Android application: see [apps/android/README.md](apps/android/README.md) (`./gradlew assembleDebug`,
  `./gradlew testDebugUnitTest`; native libraries built by `tools/build-android-sdk-libs.sh` and
  `tools/build-android-libs.sh`).
- Web sender package: `bash tools/build-web.sh`, see [web/sender/README.md](web/sender/README.md).
- Reference vectors (Python standard library):
  `python docs/spec/reference_vectors.py --check`, `python docs/spec/research_vectors.py --check`,
  `python docs/spec/v3_vectors.py --check`.
- Optical Lab: a separate workspace, see [research/lab/README.md](research/lab/README.md).

Notes: `tools/env.sh` sets up the toolchain of the original development machine (Windows paths) and
will not work as is elsewhere; set up your own Rust toolchain, JDK 17, Android SDK and NDK. Shell
scripts were written for Git Bash on Windows. Line endings are mixed (LF and CRLF) and
`.gitattributes` disables any conversion: do not normalise them, some files are compared byte for
byte.

## Repository layout

| Path | Content |
|---|---|
| `crates/vorqalux-tx`, `crates/vorqalux-rx` | emission and reception libraries (facades over the engine), with their runtimes and examples |
| `crates/wire`, `crates/content`, `crates/fountain`, `crates/sched` | packets and manifest, SHA-256 and Merkle tree, RaptorQ, emission scheduling |
| `crates/phy`, `crates/vq-p0` | P0 profile: format, emission and reception |
| `crates/fast`, `crates/softfec`, `crates/vq-ff1` | fast profile FF1: format and rendering, soft-decision LDPC blocks, reception |
| `crates/rx` | persistent receiver: assembly, on-disk store, decoding, final file |
| `crates/web-tx`, `web/sender` | WebAssembly emission engine and the `<vorqalux-sender>` element |
| `crates/web-rx`, `web/receiver` | WebAssembly reception engine and the `<vorqalux-receiver>` element (prototype) |
| `crates/ffi`, `crates/ffi-tx`, `crates/vq-abi` | native bridges for Android and the layer shared by the bindings |
| `crates/capi` | C interface: header `vorqalux.h`, libraries, example programs |
| `apps/android` | Android application `com.vorqalux.app` (Kotlin, Compose, Camera2) |
| `apps/desktop` | VORQALUX desktop application, for Windows, Linux and macOS (wgpu, egui) |
| `apps/webcam-rx`, `apps/cli` | webcam receiver (Windows, Linux); research command-line tool `vorqalux-lab` |
| `research/` | research, kept apart from the product: Optical Lab (`research/lab`, a separate workspace to characterise the screen-to-camera channel), measurement reports and their data (`research/reports`), bench tools (`research/tools`) |
| `docs/` | architecture, decision records (`docs/adr`), SDK documentation (`docs/sdk`), original design documents and reference vectors (`docs/spec`), draft of the 1.0 specification (`docs/spec/1.0`), threat model in French (`docs/security`) |
| `fuzz/` | fuzzing targets |
| `site/` | source of [vorqalux.com](https://vorqalux.com/): static generator and checks |
| `assets/` | visual identity: logos, banners, diagrams, palette |

## Roadmap

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/06-roadmap-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/06-roadmap-en-light.svg">
  <img alt="Seven milestones from optical proof of concept to an open optical standard" src="assets/diagrams/06-roadmap-en-light.svg" width="100%">
</picture>

| Milestone | Where it stands |
|---|---|
| Optical proof of concept | Demonstrated: physical transfers with identical SHA-256, persistent resume, 30 MiB files decoded offline |
| Adaptive optical receiver | Demonstrated: real time on the phone in 8 counted trials of 8; in service in the published applications |
| Universal optical profile | In development: one signal read by several receivers at once in an informal trial; a candidate is designated and specified in the working draft; the measured session and the qualification are still to be done |
| Cross-platform SDK | In development: Rust libraries (published on crates.io) and web component experimental, C interface experimental and published as archives, Kotlin SDK experimental and published on Maven Central |
| Consumer applications | Published: Android, iPhone, Windows, Linux and macOS (sending), Send / Receive with automatic settings |
| Optional encryption with a code | Objective |
| Sharing a link or a text | Published: a link on its own or a short text shared from an Android app is recognised on arrival and shown as such, with buttons to open the link or copy the text; it also stays a text file |
| Several files at once | Objective: send several files in one go, with nothing to do on arrival |
| Specification 1.0 | In development: working draft in [`docs/spec/1.0/`](docs/spec/1.0/README.md); version 1.0 waits for a qualified and frozen universal profile, a second implementation, a conformance corpus and the governance |

## Contribute

The most useful help today is a transfer tried on other phones and screens: most results come from
one laptop and one Galaxy S24+. Questions, test reports, ports and second implementations go in the
[issues](https://github.com/freeKC/VORQALUX/issues). Security problems go through the private
channel described in [SECURITY.md](SECURITY.md), never in a public issue. To follow releases, watch
this repository.

## Licence

Apache License 2.0: see [LICENSE](LICENSE) and [NOTICE](NOTICE). Third-party components keep their
own licences (see [docs/SBOM.md](docs/SBOM.md)). The licence does not grant rights to the VORQALUX
name. VORQALUX is an open project by [APROGSYS](https://www.aprogsys.com), provided as is,
without warranty.
