<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/banner-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/banner-en-light.svg">
  <img alt="VORQALUX: Data travels as light. Open optical file transfer." src="assets/brand/banner-en-light.svg" width="100%">
</picture>

<p align="center"><b>Data travels as light.</b><br>
Open optical file transfer, from a screen to a camera, in one direction only.</p>

<p align="center"><a href="README.fr.md">Version française</a> · <a href="#what-is-demonstrated-today">Results</a> · <a href="#roadmap">Roadmap</a> · <a href="#next-demonstrations">Next demonstrations</a> · <a href="#building-and-testing">Build</a></p>

**Demonstrated so far**, in single runs with one laptop screen and one phone: a file shown
by the screen and filmed by the phone is rebuilt with an identical SHA-256, with no other link between
the two devices. Decoded offline on a PC: 1,303.5 KiB/s with the chosen setting. Decoded in real time
on the phone, in a first take: 600.4 KiB/s. In the other direction, from the phone screen to the
built-in webcam of a laptop, a far more modest receiver: 36.7 KiB/s in real time (1 MiB file).

**The vision**, not achieved: *any screen, any camera, any file, one optical signal.* A single
emission that receivers of very different quality all decode, each at its own rate, without ever
talking back to the sender. This is a research goal, not a compatibility promise.

> [!WARNING]
> **The signal flickers, full screen.** People with photosensitive epilepsy or sensitivity to
> flashing light should not look at it. VORQALUX is a **research prototype**: no application or
> binary is published, the library API is unstable (0.x), and the optical profiles are experiments.

## Status

- **Research prototype.** Nothing here is a product, a release or a stable format.
- **Experimental profiles.** The optical profiles P0, P1, FF1 and FF1-H are experiments. Their
  formats, parameters and codes may change without notice. **They are not a standard.**
- Results are few and mostly single runs on one laptop and one phone (see below). Every figure
  quoted below comes with the label used in its report.
- The detailed documentation (design notes, decision records, reports) is **in French** for now.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/01-screen-to-camera-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/01-screen-to-camera-en-light.svg">
  <img alt="One-way optical data transfer from screen to camera" src="assets/diagrams/01-screen-to-camera-en-light.svg" width="100%">
</picture>

*Demonstrated: transfer uses only the displayed optical signal. The screen pattern drawn here is an
illustration, not a real VORQALUX frame.*

A computer displays a sequence of images, a phone films it, and the phone rebuilds the file and
checks its SHA-256. These constraints hold for every part of the project:

- **Screen to camera only.** The only channel is light from the screen to the camera.
- **No return channel.** No Bluetooth, Wi-Fi, audio, USB data link or QR code in the other
  direction.
- **No pairing** between sender and receiver.
- **No acknowledgement** (no ACK, no NACK): the sender never learns what was received.
- **No server.** Both programs work offline; the Android receiver does not request network access.

A receiver that joins late, loses images or reads only part of the signal still collects useful
symbols, thanks to a fountain code (RaptorQ, RFC 6330); the file is accepted only when its
SHA-256 matches the manifest.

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

### Interrupted, resumed, verified

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/03-resume-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/03-resume-en-light.svg">
  <img alt="Illustration of persistent interrupted and resumed reception" src="assets/diagrams/03-resume-en-light.svg" width="100%">
</picture>

*Illustrative progress, not a benchmark.* The receiver keeps verified chunks on disk. Measured once
with profile P0: a 4 MiB transfer stopped by force and resumed, rebuilt with an identical SHA-256
([M3_physique_essai2.md](docs/reports/M3_physique_essai2.md)).

### One signal, different receivers

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/02-one-signal-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/02-one-signal-en-light.svg">
  <img alt="One optical emission, heterogeneous receivers, same complete file" src="assets/diagrams/02-one-signal-en-light.svg" width="100%">
</picture>

*Target architecture. Two physical receivers on the same emission have never been tried (NOT RUN).*
What exists: a mixed-type signal (FF1-H) decoded by five synthetic receivers (simulation), and one
session in which one phone filmed the same emission in six capture modes, one after the other; the
pre-registered wide dynamic range criterion of that session is **not met**
([G_seance.md](docs/reports/G_seance.md)).

### Several sensors, one file

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/04-multisensor-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/04-multisensor-en-light.svg">
  <img alt="Three camera pipelines feed a shared fragment collector" src="assets/diagrams/04-multisensor-en-light.svg" width="100%">
</picture>

*Prototype; no performance advantage established.* An experimental Android mode opens up to three
cameras of one phone and feeds one shared receiver. A pre-registered session (2026-12-10, one
camera against two, 4 trials each) established no difference; the second sensor added almost no
exclusive symbol ([H_seance.md](docs/reports/H_seance.md)). Three sensors were not compared.

### Two libraries

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/05-sdk-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/05-sdk-en-light.svg">
  <img alt="Two portable TX and RX libraries with target platform integrations" src="assets/diagrams/05-sdk-en-light.svg" width="100%">
</picture>

*Target ecosystem, not a list of supported platforms.* Today: two facade crates,
[`vorqalux-tx`](crates/vorqalux-tx) and [`vorqalux-rx`](crates/vorqalux-rx), which re-export the
existing engine (unstable 0.x API, not published as packages; the reception facade also holds the
experimental reception runtime of the Android receiver, and the emission facade the experimental
emission runtime of the Windows sender), and an internal crate
[`vq-frame`](crates/vq-frame) for camera frame contracts. Two applications exist as
development builds, plus a command-line tool. Both have a simple **Send / Receive** home screen with
automatic settings and no technical vocabulary (expert tools sit behind an About screen). On the
Receive screen of both applications, each announced file now needs the user's consent ("Recevoir
ce fichier ?", that is "Receive this file?", with Receive / Refuse buttons; a file already
accepted resumes without asking again); there is no automatic acceptance any more. The Receive screen of the Windows application shows what the camera sees, to
help aiming: mirrored, from a reduced copy kept in memory only (no image is written to disk), inside
a frame whose colour depends on the share of images in which the VORQALUX frame is seen. Both
applications use the "V" of the visual identity as their icon (an adaptive icon on Android). What has
been used on real hardware: the Windows full-screen sender and the Android receiver in the filmed
sessions, and, on 2026-12-13, the Send screen of the Windows application received by the Receive
screen of the Android application in three sessions out of three (files of about 1.9 MB, SHA-256
identical, 10 to 21 s; up to 245 KiB/s useful, a 1.92 MB file being complete 10.4 s after the
Receive screen opened, 7.6 s of which useful time; one phone, one screen, hand-held, distance not
recorded; informal measurement, not pre-registered). The same day the
phone emitted for the first time (a defect that froze the Send screen on real devices was found and
fixed): 19.96 states per second over 371 s at a measured 119.88 Hz, 0.61 % of states held too long,
exact pixels, frame of 2528 x 1344 inside the application layout; start from the Android share
sheet and the immediate stops were observed by the owner. On 2026-12-13, a 1 MiB file emitted by
the phone screen was rebuilt in real time by the built-in webcam of a laptop (1920 × 1080,
30 frames/s), SHA-256 identical, at 36.7 KiB/s useful, with an emission program suited to webcams
(type `c6:0` only) and a short exposure. Informal measurement: one webcam, one phone, hand-held;
see [the 2026-12-13 webcam session](docs/reports/SEANCE_webcam_2026-12-13.md). Since then,
the capture settings of that session (1920 × 1080, short exposure, maximum gain) are the defaults
of the simple Receive screen of the Windows application, and the default emission program of the
phone gives a share to type `c6:0`; neither default has been tried on hardware yet. **Not yet run**: the
progress display from collected symbols. A windowed emission was read by the phone in one informal trial that was
stopped at 80 % of a 25.5 MB file. The emitted frame is fitted to the available surface by one shared rule, without any new
optical format; no C ABI, no other
binding and no Web SDK. The format and rendering crates of the sending side, the
reception front and decoder and the persistent receiver compile to WebAssembly; a small check
module run under Node reproduces the frozen test vectors and rebuilds a 30 000-byte file end to
end in memory, from rendered FF1 states to the published file (synthetic images, in-memory
storage: no camera, no browser storage, no real-time pipeline in WebAssembly yet); nothing more yet.

## What is demonstrated today

Labels are those of the reports: **MESURE** (real screen filmed by a real phone), **TEST**
(software run, here on the phone itself), **DIAGNOSTIC** (analysis or decoding after the
measurements, on real captures, without changing any verdict), **CALCUL** (computation on recorded
outputs), **SIMULATION** (synthetic camera or
logical transport, no optical channel), **NOT RUN** (not done). Hardware: one Windows laptop screen
(3200 × 2000, 120 Hz) and one Samsung Galaxy S24+. Offline decoding on a PC and real-time decoding
on the phone are reported separately.

### Measured: real screen, real phone, decoded offline on a PC (label MESURE)

| What | Result | Report |
|---|---|---|
| Profile P0, first physical transfer of a 1 MiB file | File rebuilt on the phone, SHA-256 identical; average useful rate between 11.6 and 15.1 KiB/s (exact duration not traced) | [M3_physique_essai1.md](docs/reports/M3_physique_essai1.md) |
| Profile P0, 4 MiB transfer interrupted and resumed | SHA-256 identical after a forced stop and a resume, no verified chunk lost; low rate, causes analysed in the report | [M3_physique_essai2.md](docs/reports/M3_physique_essai2.md) |
| Profile FF1, four filmed bursts (24 to 30 MiB files), decoded **offline on the PC** | 4 of 4 files rebuilt, SHA-256 identical; 1,303.5 KiB/s useful at the chosen setting (code 3, rate 2/3, hold 8); 1,745.4 KiB/s at an experimental hold of 6; one run per setting, no statistics | [FF1_seanceB.md](docs/reports/FF1_seanceB.md) |
| Profile FF1, short session, phone held by hand, decoded offline | 1080p capture rebuilds a 24 MiB file at code 0 (857.3 KiB/s file rate); 4K capture at code 3 (1,631.1 KiB/s); two different signals, two separate takes | [C0_calage.md](docs/reports/C0_calage.md) |
| Profile FF1-H, session G: one continuous emission of a four-type signal (512 KiB file) filmed by one hand-held phone in six capture modes, one after the other, decoded **offline on the PC**; the registry of criteria and predictions was frozen and published before any result | File rebuilt, SHA-256 identical, in five modes: 3840 × 2160, 2560 × 1440, 1920 × 1080, 1280 × 720 and 640 × 360 at about 32 cm (file rates between 808.4 and 11.9 KiB/s); not rebuilt in 1280 × 720 at double distance. A second emission (two-type signal, 12 MiB file) is rebuilt at 3840 × 2160 (1,401.7 KiB/s) and at 1920 × 1080 (364.3 KiB/s). The pre-registered wide dynamic range criterion is **not met**: the type admission rule could not be judged on the 1920 × 1080 takes. One session, one take per mode, one phone: not replicated, not two physical receivers, not real time | [G_seance.md](docs/reports/G_seance.md) |

### Measured: real screen, real phone, decoded in real time on the phone (label MESURE)

First exploratory takes, 2026-12-09: one take per configuration, phone held by hand, fixed order,
not pre-registered, not replicated.

| What | Result | Report |
|---|---|---|
| Profile FF1-H, four-type signal, decoding on the phone during capture | 12 MiB file rebuilt, SHA-256 identical: single camera at 3840 × 2160 in 20.47 s of useful time (600.4 KiB/s); main camera alone at 1920 × 1080 in 31.60 s (388.9 KiB/s). Real time is not held: states are lost and the fountain code makes up for them | [MC_premieres_mesures.md](docs/reports/MC_premieres_mesures.md) |
| Experimental multi-sensor mode (up to three cameras of the phone) | One to three simultaneous YUV streams captured at 27.55 to 29.67 frames/s each. A 512 KiB file rebuilt with three sensors open (two contributed). With two and three sensors, the 12 MiB file was **not** rebuilt in 75 s; the screen was out of the field for tens of seconds (diagnostic), other causes are not separated. **No multi-sensor advantage shown.** A mixed PRIVATE / YUV stream configuration rebooted the phone; it is now refused unless explicitly requested | [MC_premieres_mesures.md](docs/reports/MC_premieres_mesures.md) |
| Session H (2026-12-10), pre-registered, registry frozen and published before any counted trial; part A: main camera alone at 3840 × 2160 against the same stream plus the ultra-wide camera at 1920 × 1080, decoding on the phone during capture, 4 trials each in alternating order | **No difference established** (median time from the start of the measurement to the file: 15.61 s with two sensors, 16.54 s with one; reduction 5.6 % for a threshold of 15 %, series overlap). The second sensor brought 0 to 5 exclusive symbols out of about 52,000. All 8 counted trials rebuilt the 12 MiB file on the phone, SHA-256 identical, in 15.4 to 23.0 s (534 to 797 KiB/s, file size divided by that time); the application still reports lost states on 6 of 8 trials, made up for by the fountain code. With 4 trials against 4, only a reduction of 35 % or more was likely to be seen | [H_seance.md](docs/reports/H_seance.md) |
| Session H, part B: double distance (1280 × 720 at about 64 cm), two new takes, decoded offline | **Fails again with the product decoder** (2 takes of 2 not rebuilt); the close-range mode (640 × 360) is rebuilt on 2 takes of 2. DIAGNOSTIC, not the product: each of the two pre-registered variants (local re-registration of the rulers; ruler purity threshold lowered to 0.70) rebuilds both takes, the 0.70 threshold with no false payload. One take per condition; the module-32 emission and the secondary block were omitted by the written time rules | [H_seance.md](docs/reports/H_seance.md) |
| Ruler purity threshold 0.70 against 0.95 in the product decoder: offline on 13 kept takes (sessions B, G, H), then session I (2026-12-11, pre-registered, registry frozen and published before the trials) in real time on the phone | Offline: no take and no type where 0.70 decodes fewer blocks; three takes go from incomplete to rebuilt (among them the two double-distance takes of session H); 0 false CRC; 0 false payload over 115,043 blocks. Real time at about 64 cm in 1280 × 720: 0.70 rebuilt the file 4 times out of 4 in 41.3 to 41.5 s, 0.95 rebuilt it 4 times out of 4 in 43.6 to 75.2 s (median 65.8 s); at about 32 cm in 1920 × 1080, same times at both thresholds (4.6 to 4.8 s). **The default of the FF1 receiver is 0.70 since 2026-12-12** (0.95 remains a setting; with 0.95 given, the reference fingerprints are reproduced). Limits: one phone, one screen; three older takes not replayed; 14 small `c8:0` observations of doubtful identity at 0.70, all decoded correctly, still to be examined | [REC_H_01_reglage_purete.md](docs/reports/REC_H_01_reglage_purete.md), [I_seance.md](docs/reports/I_seance.md) |

### Investigations after session G: verdict unchanged (label DIAGNOSTIC)

| What | Result | Report |
|---|---|---|
| Disagreement between the "coset" replay and the product decoder | Fully explained by the tie rule of the integer decoder at the last permitted iteration (24 blocks over three takes): a property of the replay, not of the captured signal | [G_enquete_coset.md](docs/reports/G_enquete_coset.md) |
| Failure at double distance (1280 × 720, about 64 cm) | Whole rows erased by the ruler purity check (39.8 % of rows kept), not misread cells; with the threshold lowered to 0.80, a diagnostic decoding rebuilds the file (0 of 1,086 `c8:0` blocks lost). Not a repair of the take | [G_enquete_double_distance.md](docs/reports/G_enquete_double_distance.md) |
| Lower purity thresholds on 16 takes | No net cost and no false CRC, but local block losses on two takes; production decoder unchanged by this study (its default was lowered to 0.70 later, after the measurements of REC-H-01 and session I) | [G_etude_purete.md](docs/reports/G_etude_purete.md) |
| Per-row diagnostic instrument | Sees hard decisions only; soft-value contamination not measured; cause of local losses not established | [G_rangees.md](docs/reports/G_rangees.md) |
| Re-alignment of the ruler reading | Per-image variants rebuild the double-distance take at the production threshold but lose blocks on close-range takes: not retained as a candidate; the question stays open | [G_arc.md](docs/reports/G_arc.md) |

### Software checks (labels TEST, CALCUL)

| What | Result | Report |
|---|---|---|
| FF1 receiver compute budget on the phone (26 real 4K images replayed, camera off: not a reception) | Holds the nominal rate (4K, 30 images/s, 20 states/s (hold 6, experimental), code 3) with 4 front-end threads over 4 runs of 60 s; the phone throttles after 2 to 3 minutes; margin between ×1.25 and ×1.5 | [FF1_L8_banc_S24.md](docs/reports/FF1_L8_banc_S24.md) |
| Reference fingerprints before the library migration | Frozen outputs and replays fingerprinted, reproduced twice; each migration step is compared with them, expected differences listed | [EMPREINTES_reference.md](docs/reports/EMPREINTES_reference.md) |

### Simulations: no optical channel (label SIMULATION)

| What | Result | Report |
|---|---|---|
| Logical transport of 100 GiB with 10 % independent packet loss | SHA-256 identical (no optical channel) | [T09_logical_100GiB.md](docs/reports/T09_logical_100GiB.md) |
| FF1-H mixed-type session: one sender, five synthetic receivers from 4K down to 640 × 360 | Program G-C: each of the five synthetic receivers rebuilds the file; no physical measurement | [FF1_A5_types_meles.md](docs/reports/FF1_A5_types_meles.md) |

### Not run (label NOT RUN)

| What | Result | Report |
|---|---|---|
| Two real receivers filming the same emission | Never attempted; protocol written in advance | [MULTIRECEPTEURS_preuves.md](docs/reports/MULTIRECEPTEURS_preuves.md), [DEUX_RECEPTEURS_protocole.md](docs/reports/DEUX_RECEPTEURS_protocole.md) |
| Pre-registered comparison of one camera against several sensors | Not done | [MC_premieres_mesures.md](docs/reports/MC_premieres_mesures.md) |

KiB = 1,024 bytes. The full status matrix is in [docs/MATRIX.md](docs/MATRIX.md); the
qualification plan (expected results, not obtained results) is in [BENCHMARK.md](BENCHMARK.md)
and [QUALIFICATION_V3.md](QUALIFICATION_V3.md).

### What does not exist yet

- Real-time reception qualified over repeated runs, and 1 MiB/s sustained in real time (the
  real-time figures above are single takes).
- A simultaneous transfer to several physical receivers.
- An SDK or a stable library API.
- A published release of the applications (version 0.3.0 is in preparation), signed binaries,
  app store packages.
- A Web receiver or sender, an iOS application, desktop applications for Linux or macOS.
- Third-party notices for binary distribution.
- An English translation of the detailed documentation.

## Roadmap

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/06-roadmap-en-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/06-roadmap-en-light.svg">
  <img alt="Seven milestones from optical proof of concept to an open standard" src="assets/diagrams/06-roadmap-en-light.svg" width="100%">
</picture>

*Milestones by maturity, not delivery dates; they overlap. Status reconciled with the reports on
2026-12-13.*

| Milestone | Status | Where it stands |
|---|---|---|
| 01 Optical proof of concept | Demonstrated, single runs | Physical transfers with identical SHA-256, persistent resume (P0); FF1 files of 24 to 30 MiB decoded offline, 1,303.5 KiB/s useful at the chosen setting |
| 02 Adaptive optical receiver | In development | Real time on the phone: a 12 MiB file rebuilt during capture in 8 trials of 8 of a pre-registered session, 534 to 797 KiB/s (states are still lost and made up for by the fountain code); no difference established between one camera and two. Ruler purity threshold 0.70, default of the receiver since 2026-12-12 (0.95 remains a setting): the three double-distance takes that 0.95 could not rebuild are rebuilt offline, and in real time at about 64 cm in 1280 × 720 (pre-registered session I, favourable verdict) the file came 4 times of 4 in 41.3 to 41.5 s, against a median of 65.8 s at 0.95. Webcam receiver under Windows: on 2026-12-13, a 1 MiB file emitted by the phone screen was rebuilt in real time by the built-in webcam of a laptop at 36.7 KiB/s useful (informal, one webcam, expert settings); the capture settings found then (1920 × 1080, short exposure, maximum gain) are now the defaults of the simple Receive screen, not yet tried on hardware as defaults |
| 03 Universal optical profile | Objective, not achieved | One phone in six modes in sequence, wide-range criterion not met. First step: the default emission program of the phone now gives a share to type `c6:0`, which a laptop webcam read on 2026-12-13, alongside the fast types (decision of 2026-12-13, not yet measured on hardware). Simultaneous heterogeneous receivers not tried; 1 MiB/s sustained in real time not reached; visual comfort not qualified |
| 04 Cross-platform SDK | Migration in progress | Migration steps MIG-0 to MIG-9 done (one code duplication remains): reference fingerprints; facades `vorqalux-tx` and `vorqalux-rx`, which hold the emission and reception runtimes; internal crates `vq-frame`, `vq-ff1`, `vq-p0`, `vq-sys`, `vq-replay`; no reception code in the emission graph and no emission code in the reception graph (blocking check in `tools/ci.sh`); emission source, receiver storage, clock and threads made optional, experimental codes behind a Cargo feature; WebAssembly builds checked under Node, up to a file rebuilt in memory from synthetic images. MIG-10 started (shared handle layer of the bindings); the C interface, a neutral JNI interface and a Web SDK are still to come. Public names fixed; one version, 0.3.0, for the crates and applications of the workspace. No stable API |
| 05 Consumer applications | In development | Windows application (`vorqalux.exe`) and Android application (`com.vorqalux.app`), version 0.3.0: a simple Send / Receive path with automatic settings, Android share target, consent before each file, camera preview for aiming on Windows. Used on real hardware on 2026-12-13 as development builds: PC to phone in three sessions of three (up to 245 KiB/s useful), phone to laptop webcam (1 MiB at 36.7 KiB/s, expert settings). First release with binaries in preparation; nothing published yet. Targeted, not started: Windows installer and "Send to" entry of the right-click menu, Linux, macOS, iOS, a Web kit to share from a site, Meta Quest 3 |
| 06 Wearables and advanced optics | Research | No wearable device tested |
| 07 Open optical standard | Long-term vision | Profiles are experimental and not normative; no specification, no independent implementation |

Objectives, not results: **1 MiB/s sustained in real time**, **heterogeneous receivers decoding the
same emission at the same time**, **qualified visual comfort**. None of them is achieved.

## Next demonstrations

Experiments to run, each with its criteria written before the measurement. Any of them may give a
negative result, which will be published as such.

- **One camera against several sensors where the main camera struggles** (distance, partial
  framing, low resolution), and with three sensors: session H showed no difference at close range
  in 3840 × 2160 ([H_seance.md](docs/reports/H_seance.md)).
- **Ruler purity threshold of 0.70 on other devices**: it is the default of the FF1 receiver since
  2026-12-12, measured offline on 13 takes and in real time on one phone and one screen only; other
  phones, other screens and the three older takes not yet replayed remain to be measured
  ([REC_H_01_reglage_purete.md](docs/reports/REC_H_01_reglage_purete.md)).
- **Two different physical receivers on the same emission**: protocol written, never run
  ([DEUX_RECEPTEURS_protocole.md](docs/reports/DEUX_RECEPTEURS_protocole.md)).
- **The new defaults on hardware**: webcam capture settings of the Windows Receive screen and the
  `c6:0` share of the default emission program of the phone, with a non-regression check from the
  PC to the phone.
- **Sustained real-time throughput on the phone**, over repeated runs rather than single takes.

## Method

- Every figure carries the label of its report (MESURE, TEST, DIAGNOSTIC, SIMULATION, NOT RUN);
  offline decoding, replay and real time are never mixed.
- For a physical session, the criteria and predictions are frozen in a registry before any capture
  ([G_seance.md](docs/reports/G_seance.md)); later analyses are labelled DIAGNOSTIC and do not
  change the verdict.
- Negative results are kept and published, including criteria that are not met.
- Most reports are reviewed adversarially before they are committed; the corrections are recorded
  in them.

## Building and testing

The commands below are the ones recorded in the repository. On 2026-12-11 a fresh clone of this
public repository was built and tested on Windows with a plain `cargo` in the path and without
`tools/env.sh`: the whole workspace builds, 911 tests pass (857 without the Windows sender, 54 for
it) and the three kit oracles pass. This was done on the development machine, with third-party
crates taken from its local cache. On 2026-12-13 a fresh clone (commit `799d42a`) was built and
tested on a second machine under Linux, with rustc 1.93.1 and third-party crates downloaded from
crates.io: the workspace without the Windows sender builds and 904 tests pass, 0 fail (the Windows
sender declares `rust-version = "1.95"` and is refused by that compiler). Not checked there: the
WebAssembly steps, the kit oracles, macOS; the Android build was not part of either check. Note: on that machine an antivirus
heuristic quarantined a few freshly built test executables in new build directories (false
positives on unsigned binaries just compiled); the affected tests pass when run again, and excluding
the build directory from scanning avoids it. On 2026-12-13 the full check of the development
machine passed on the code of this snapshot (private revision `76618be`): 1,065 tests pass, 0 fail,
21 are ignored; formatting, lints, the dependency check and the WebAssembly steps pass too.

- `tools/env.sh` sets up the toolchain **of the original development machine** (hard-coded
  Windows paths). It will not work as is elsewhere: set up your own Rust toolchain (the workspace
  declares `rust-version = "1.85"`), JDK 17, Android SDK and NDK instead. Some scripts, tests and
  reports also contain absolute paths from that machine.
- Rust workspace (repository root): `cargo test --locked --workspace --exclude vorqalux-desktop`.
  The excluded package is the Windows application (`apps/desktop`);
  [docs/MATRIX.md](docs/MATRIX.md) records the same command with the former name of that package
  (`vorqalux-tx`, now the name of the emission facade crate).
- Optical Lab: a separate workspace, see [lab/README.md](lab/README.md).
- Android application: see [apps/android/README.md](apps/android/README.md) (`./gradlew assembleDebug`,
  `./gradlew testDebugUnitTest`; native libraries built by `tools/build-android-libs.sh`).
- Kit oracles (Python standard library): `python reference_vectors.py --check`,
  `python research_vectors.py --check`, `python v3_vectors.py --check`.
- Shell scripts were written for and run with Git Bash on Windows. In this snapshot, `gradlew`
  and the `.sh` scripts starting with `#!` are marked executable. `crates/ffi/tools/arm-measure.sh`
  has CRLF line endings and will not run as is under a Unix shell.
- Line endings are mixed (LF and CRLF) and `.gitattributes` disables any conversion: do not
  normalise them, some files are compared byte for byte.

## Repository layout

| Path | Content |
|---|---|
| `crates/wire` | CRC32C, Reed-Solomon GF(256), packet formats, manifest |
| `crates/content` | streaming SHA-256, Merkle tree, records, research catalogue |
| `crates/fountain` | RaptorQ adapter (crate `raptorq`) |
| `crates/sched` | emission scheduling (P0 carousel, FF1 states) |
| `crates/phy` | P0 reception: detection, homography, sampling, demodulation |
| `crates/vq-p0` | P0/P1 format and emission (profile, markers, modulator), moved unchanged out of `crates/phy`; internal |
| `crates/vq-frame` | camera frame contracts, moved unchanged out of `crates/phy`; internal |
| `crates/vq-sys` | system calls (thread pinning, current core, process measurements), moved unchanged out of `crates/ffi`; the only crate below the bindings allowed to contain unsafe code; internal |
| `crates/sim` | synthetic screen-to-camera channel |
| `crates/rx` | persistent receiver: assembly, on-disk store, decoding, final file, multi-source collector |
| `crates/softfec`, `crates/fast` | soft-decision LDPC blocks; experimental fast profile FF1 / FF1-H (reception) |
| `crates/vq-ff1` | FF1 format and rendering, moved unchanged out of `crates/fast`; internal |
| `crates/ffi` | JNI bridge for the Android receiver: JNI bindings and handle table only, on top of the reception runtime of `crates/vorqalux-rx` |
| `crates/ffi-tx` | experimental JNI bridge for emission on Android (separate native library), on top of the emission facade `crates/vorqalux-tx` only: a core without JNI, tested on a PC, and thin JNI bindings; used by the Send screen of the Android application, first run on a device on 2026-12-13 |
| `crates/vq-replay` | tool crate: single reader of recorded capture sets, shared by the command-line tool and the research benches |
| `crates/vorqalux-tx`, `crates/vorqalux-rx` | emission and reception facades: re-exports of the existing engine; `vorqalux-rx` also holds the reception runtime (sessions, threads, consent, JSON snapshots and traces, persistent store), moved unchanged out of `crates/ffi`; `vorqalux-tx` also holds the emission runtime (pacing, FF1 state producer, logs, off-screen paths), moved unchanged out of `apps/desktop`; experimental, unstable 0.x API, not published as packages |
| `apps/cli` | command-line research tool `vorqalux-lab` (`vorqalux-lab.exe`; inspection, simulation, offline decoding, benches); it uses internal crates directly and is not an SDK example |
| `apps/desktop` | Windows application, package `vorqalux-desktop`, binary `vorqalux` (`vorqalux.exe`; wgpu, egui): full-screen sender and command line on top of the emission runtime of `crates/vorqalux-tx`; experimental home screen Send / Receive / Advanced mode, emission in a resizable window (the frame is refitted to the window, same file continued) and reception by webcam through the `apps/webcam-rx` library, with a mirrored camera preview kept in memory and a consent question for each announced file; both screens were used on real hardware on 2026-12-13 (see above) |
| `apps/android` | Android application `com.vorqalux.app` (Kotlin packages `com.vorqalux.receiver`; Kotlin, Compose, Camera2): receiver, with an experimental multi-sensor debug mode, and a first experimental Send screen (home screen Send / Receive / Advanced mode; first emission on a device on 2026-12-13); consent asked for each announced file |
| `apps/webcam-rx` | experimental webcam receiver for Windows, binary `vq-webcam-rx` (Media Foundation capture into the same native reception session as the phone, persistent resume); depends only on the reception facade; rebuilt the session G file by replaying a recorded capture; rebuilt a 1 MiB file from a real phone emission on 2026-12-13 (see [the report](docs/reports/SEANCE_webcam_2026-12-13.md)); also a library used by the Receive screen of the Windows application |
| `lab/` | Optical Lab: separate workspace to characterise the screen-to-camera channel |
| `tools/` | scripts and an independent Python oracle (`tools/sim`) |
| `docs/` | architecture, decision records (`docs/adr`), reports and their data (`docs/reports`), SBOM |
| `assets/` | visual identity, version 1 (a proposal): logos, banners, diagrams, palette; see [assets/LISEZMOI.md](assets/LISEZMOI.md) |
| root | original design kit: `DOSSIER.md` (original specification), `RECHERCHE_V2.md`, `RECHERCHE_V3.md`, `QUALIFICATION_V3.md`, `BENCHMARK.md`, reference vectors (`*_vectors.py`, `fixtures/`), `backlog.csv` (initial task list, not maintained) |

Start with [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md); [DOSSIER.md](DOSSIER.md) is the original
specification it refers to.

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

## Security

Security vulnerabilities: please report them privately, see [SECURITY.md](SECURITY.md). Bugs and
questions: open an issue on this repository.

## Licence

Apache License 2.0: see [LICENSE](LICENSE) and [NOTICE](NOTICE). Third-party components keep
their own licences (see [docs/SBOM.md](docs/SBOM.md)). The licence does not grant rights to the
“VORQALUX” name.
