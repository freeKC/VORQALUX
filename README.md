# VORQALUX

*[Version française](README.fr.md)*

VORQALUX is a research prototype for one-way file transfer from a screen to a camera: a computer
displays a sequence of images, a phone films it, and the phone rebuilds the file and checks its
SHA-256, with no other link between the two devices.

## Status

- **Research prototype.** Nothing here is a product, a release or a stable format.
- **Experimental profiles.** The optical profiles P0, P1, FF1 and FF1-H are experiments. Their
  formats, parameters and codes may change without notice. **They are not a standard.**
- Results are few and mostly single runs on one laptop and one phone (see below). Every figure
  quoted below comes with the label used in its report.
- The detailed documentation (design notes, decision records, reports) is **in French** for now.

## Invariants

These constraints hold for every part of the project:

- **Screen to camera only.** The only channel is light from the screen to the camera.
- **No return channel.** No Bluetooth, Wi-Fi, audio, USB data link or QR code in the other
  direction.
- **No pairing** between sender and receiver.
- **No acknowledgement** (no ACK, no NACK): the sender never learns what was received.
- **No server.** Both programs work offline; the Android receiver does not request network access.

A receiver that joins late, loses images or reads only part of the signal still collects useful
symbols, thanks to a fountain code (RaptorQ, RFC 6330); the file is accepted only when its
SHA-256 matches the manifest.

## Pipeline

```mermaid
flowchart LR
  F[Source file] --> C[Chunks, manifest, Merkle tree<br/>vq-content]
  C --> E[Fountain code RaptorQ<br/>vq-fountain]
  E --> P[Packets and FF1 blocks<br/>vq-wire, vq-fast, vq-softfec]
  P --> S[Scheduling<br/>vq-sched]
  S --> R[Modulation and full-screen rendering<br/>vq-phy, apps/desktop]
  R -- light only --> K[Camera capture<br/>apps/android]
  K --> D[Detection and demodulation<br/>vq-phy, vq-fast]
  D --> X[Persistent receiver, decoding<br/>vq-rx]
  X --> O[File, SHA-256 checked]
```

## Results so far

Labels are those of the reports: **MESURE** (real screen filmed by a real phone), **TEST**
(software run, here on the phone itself), **SIMULATION** (synthetic camera or logical transport,
no optical channel), **NOT RUN** (not done). Hardware: one Windows laptop screen
(3200 × 2000, 120 Hz) and one Samsung Galaxy S24+.

### Measured: real screen filmed by a real phone (label MESURE)

| What | Result | Report |
|---|---|---|
| Profile P0, first physical transfer of a 1 MiB file | File rebuilt on the phone, SHA-256 identical; average useful rate between 11.6 and 15.1 KiB/s (exact duration not traced) | [M3_physique_essai1.md](docs/reports/M3_physique_essai1.md) |
| Profile P0, 4 MiB transfer interrupted and resumed | SHA-256 identical after a forced stop and a resume, no verified chunk lost; low rate, causes analysed in the report | [M3_physique_essai2.md](docs/reports/M3_physique_essai2.md) |
| Profile FF1, four filmed bursts (24 to 30 MiB files), decoded **offline on the PC** | 4 of 4 files rebuilt, SHA-256 identical; 1,303.5 KiB/s useful at the chosen setting (code 3, rate 2/3, hold 8); 1,745.4 KiB/s at an experimental hold of 6; one run per setting, no statistics | [FF1_seanceB.md](docs/reports/FF1_seanceB.md) |
| Profile FF1, short session, phone held by hand, decoded offline | 1080p capture rebuilds a 24 MiB file at code 0 (857.3 KiB/s file rate); 4K capture at code 3 (1,631.1 KiB/s); two different signals, two separate takes | [C0_calage.md](docs/reports/C0_calage.md) |
| Profile FF1-H, session G: one continuous emission of a four-type signal (512 KiB file) filmed by one hand-held phone in six capture modes, one after the other, decoded **offline on the PC**; the registry of criteria and predictions was frozen and published before any result | File rebuilt, SHA-256 identical, in five modes: 3840 × 2160, 2560 × 1440, 1920 × 1080, 1280 × 720 and 640 × 360 at about 32 cm (file rates between 808.4 and 11.9 KiB/s); not rebuilt in 1280 × 720 at double distance. A second emission (two-type signal, 12 MiB file) is rebuilt at 3840 × 2160 (1,401.7 KiB/s) and at 1920 × 1080 (364.3 KiB/s). The pre-registered wide dynamic range criterion is **not met**: the type admission rule could not be judged on the 1920 × 1080 takes. One session, one take per mode, one phone: not replicated, not two physical receivers, not real time | [G_seance.md](docs/reports/G_seance.md) |

### Software test on the phone, camera off: not a reception (label TEST)

| What | Result | Report |
|---|---|---|
| FF1 receiver compute budget on the phone (26 real 4K images replayed, camera off: not a reception) | Holds the nominal rate (4K, 30 images/s, 20 states/s (hold 6, experimental), code 3) with 4 front-end threads over 4 runs of 60 s; the phone throttles after 2 to 3 minutes; margin between ×1.25 and ×1.5 | [FF1_L8_banc_S24.md](docs/reports/FF1_L8_banc_S24.md) |

### Simulations: no optical channel (label SIMULATION)

| What | Result | Report |
|---|---|---|
| Logical transport of 100 GiB with 10 % independent packet loss | SHA-256 identical (no optical channel) | [T09_logical_100GiB.md](docs/reports/T09_logical_100GiB.md) |
| FF1-H mixed-type session: one sender, five synthetic receivers from 4K down to 640 × 360 | Program G-C: each of the five synthetic receivers rebuilds the file; no physical measurement | [FF1_A5_types_meles.md](docs/reports/FF1_A5_types_meles.md) |

### Not run (label NOT RUN)

| What | Result | Report |
|---|---|---|
| Two real receivers filming the same emission | Never attempted | [MULTIRECEPTEURS_preuves.md](docs/reports/MULTIRECEPTEURS_preuves.md) |

KiB = 1,024 bytes. The full status matrix is in [docs/MATRIX.md](docs/MATRIX.md); the
qualification plan (expected results, not obtained results) is in [BENCHMARK.md](BENCHMARK.md)
and [QUALIFICATION_V3.md](QUALIFICATION_V3.md).

## What does not exist yet

- Real-time FF1 reception with the phone camera (FF1 transfers above were decoded offline).
- A simultaneous transfer to several physical receivers.
- An SDK or a stable library API.
- Consumer applications, signed release builds, app store packages.
- A Web receiver or sender, an iOS application, other desktop platforms for the sender.
- Third-party notices for binary distribution.
- An English translation of the detailed documentation.

## Repository layout

| Path | Content |
|---|---|
| `crates/wire` | CRC32C, Reed-Solomon GF(256), packet formats, manifest |
| `crates/content` | streaming SHA-256, Merkle tree, records, research catalogue |
| `crates/fountain` | RaptorQ adapter (crate `raptorq`) |
| `crates/sched` | emission scheduling (P0 carousel, FF1 states) |
| `crates/phy` | P0/P1 geometry, modulation, detection, demodulation |
| `crates/sim` | synthetic screen-to-camera channel |
| `crates/rx` | persistent receiver: assembly, on-disk store, decoding, final file |
| `crates/softfec`, `crates/fast` | soft-decision LDPC blocks; experimental fast profile FF1 / FF1-H |
| `crates/ffi` | JNI bridge for the Android receiver |
| `crates/vorqalux-rx` | reception facade: re-exports of the existing receiver, no code of its own; experimental, unstable 0.x API, not published as a package |
| `apps/cli` | command-line tool `vorqalux` (inspection, simulation, offline decoding, benches) |
| `apps/desktop` | Windows sender `vorqalux-tx` (wgpu, full screen) |
| `apps/android` | Android receiver (Kotlin, Compose, Camera2) |
| `lab/` | Optical Lab: separate workspace to characterise the screen-to-camera channel |
| `tools/` | scripts and an independent Python oracle (`tools/sim`) |
| `docs/` | architecture, decision records (`docs/adr`), reports and their data (`docs/reports`), SBOM |
| root | original design kit: `DOSSIER.md` (original specification), `RECHERCHE_V2.md`, `RECHERCHE_V3.md`, `QUALIFICATION_V3.md`, `BENCHMARK.md`, reference vectors (`*_vectors.py`, `fixtures/`), `backlog.csv` (initial task list, not maintained) |

Start with [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md); [DOSSIER.md](DOSSIER.md) is the original
specification it refers to.

## Building and testing

The commands below are the ones recorded in the repository. This public snapshot has **not** been
rebuilt on a clean machine; treat them as a starting point.

- `tools/env.sh` sets up the toolchain **of the original development machine** (hard-coded
  Windows paths). It will not work as is elsewhere: set up your own Rust toolchain (the workspace
  declares `rust-version = "1.85"`), JDK 17, Android SDK and NDK instead. Some scripts, tests and
  reports also contain absolute paths from that machine.
- Rust workspace (repository root): `cargo test --locked --workspace --exclude vorqalux-desktop`.
  The excluded package is the Windows sender (`apps/desktop`), which targets Windows;
  [docs/MATRIX.md](docs/MATRIX.md) records the same command with the former name of that package
  (`vorqalux-tx`, now the name of the emission facade crate and of the sender binary).
- Optical Lab: a separate workspace, see [lab/README.md](lab/README.md).
- Android receiver: see [apps/android/README.md](apps/android/README.md) (`./gradlew assembleDebug`,
  `./gradlew testDebugUnitTest`; native libraries built by `tools/build-android-libs.sh`).
- Kit oracles (Python standard library): `python reference_vectors.py --check`,
  `python research_vectors.py --check`, `python v3_vectors.py --check`.
- Shell scripts were written for and run with Git Bash on Windows. In this snapshot, `gradlew`
  and the `.sh` scripts starting with `#!` are marked executable. `crates/ffi/tools/arm-measure.sh`
  has CRLF line endings and will not run as is under a Unix shell.
- Line endings are mixed (LF and CRLF) and `.gitattributes` disables any conversion: do not
  normalise them, some files are compared byte for byte.

## Notes on this snapshot

- This repository is a snapshot without history. Commit identifiers quoted in the reports refer
  to the private development history.
- Some development files are not published (internal working notes, binaries, a few images);
  links to them in the reports are therefore broken. Binaries may be published later as GitHub
  Releases with their notices.
- A few files were edited for this snapshot: the adb serial number of the test phone is replaced
  by the label `S24PLUS-A`, a local account name by `utilisateur`, and one sentence of
  `RECHERCHE_V3.md` was shortened. Package `Cargo.toml` files are published unchanged.
- `SHA256SUMS.txt` at the root lists the original design kit. In this snapshot, the lines of
  unpublished files were removed and the line of the edited `RECHERCHE_V3.md` matches the
  published file, so `sha256sum -c SHA256SUMS.txt` passes; reports that mention “15/15” refer to
  the private tree.
- Source fingerprints quoted in the S24 bench reports (`docs/reports/FF1_L8_banc_S24.md` and its
  data), in the frozen registry of session G (`docs/reports/data/g_seance/registre_G.json`) and in
  other reports were computed on earlier private revisions: sources have changed since (a `license`
  field in the package manifests, typography of comments and displayed strings), so these
  fingerprints cannot be reproduced from this snapshot.

## Licence

Apache License 2.0: see [LICENSE](LICENSE) and [NOTICE](NOTICE). Third-party components keep
their own licences (see [docs/SBOM.md](docs/SBOM.md)). The licence does not grant rights to the
“VORQALUX” name.

## Reporting a problem

- Bugs and questions: open an issue on this repository.
- Security vulnerabilities: please report them privately, see [SECURITY.md](SECURITY.md).
