# Annex D. Sources of each requirement

[Contents](README.md) · previous: [Annex C](annex-c-p0.md)

This annex is informative. It lets a reader check this draft against the repository. Paths are
relative to the root of the repository. Each line number is the start of the passage or function
concerned, resolved by a script in the revision that contains this directory; it may move later.

## D.1 By requirement

| Identifier | Sources |
|---|---|
| GE-1 | `docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 245<br>`docs/spec/DOSSIER.md`, l. 14 |
| TR-1 | `crates/wire/src/manifest.rs`, l. 197<br>`crates/rx/src/receiver.rs`, l. 480 |
| TR-2 | `crates/rx/src/ff1.rs`, l. 328 |
| TR-3 | `crates/vq-ff1/src/packet.rs`, l. 133<br>`crates/vq-ff1/src/packet.rs`, l. 163 |
| TR-4 | `crates/vq-ff1/src/packet.rs`, l. 33 |
| TR-5 | `crates/vq-ff1/src/packet.rs`, l. 148<br>`crates/rx/src/ff1.rs`, l. 354 |
| TR-6 | `crates/sched/src/fast.rs`, l. 1375 |
| TR-7 | `crates/vq-ff1/src/packet.rs`, l. 202 |
| TR-8 | `crates/vq-ff1/src/packet.rs`, l. 142<br>`crates/rx/src/ff1.rs`, l. 337 |
| TR-9 | `crates/vq-ff1/src/packet.rs`, l. 154<br>`crates/rx/src/ff1.rs`, l. 338 |
| TR-10 | `crates/rx/src/ff1.rs`, l. 354<br>`crates/rx/src/ff1.rs`, l. 374<br>`crates/rx/src/receiver.rs`, l. 728 |
| TR-11 | `crates/rx/src/ff1.rs`, l. 347<br>`crates/rx/src/ff1.rs`, l. 379 |
| TR-12 | `crates/rx/src/receiver.rs`, l. 492<br>`crates/rx/src/receiver.rs`, l. 503 |
| TR-13 | `docs/spec/DOSSIER.md`, l. 115<br>`crates/rx/src/receiver.rs`, l. 578 |
| TR-14 | `docs/spec/DOSSIER.md`, l. 15<br>`docs/adr/0010-ordonnancement-fenetre-conjointe.md`, l. 24 |
| TR-15 | `docs/spec/DOSSIER.md`, l. 115<br>`crates/rx/src/session.rs`, l. 141 |
| TR-16 | `docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 239<br>`crates/rx/src/assembly.rs`, l. 401 |
| TR-17 | `crates/rx/src/ff1.rs`, l. 29<br>`crates/rx/src/limits.rs`, l. 68 |
| CM-1 | `crates/wire/src/manifest.rs`, l. 44<br>`docs/spec/DOSSIER.md`, l. 139 |
| CM-2 | `crates/wire/src/manifest.rs`, l. 89<br>`docs/spec/DOSSIER.md`, l. 137 |
| CM-3 | `crates/wire/src/manifest.rs`, l. 246 |
| CM-4 | `crates/wire/src/manifest.rs`, l. 122 |
| CM-5 | `crates/rx/src/receiver.rs`, l. 511<br>`crates/rx/src/limits.rs`, l. 66 |
| CM-6 | `docs/spec/DOSSIER.md`, l. 141<br>`docs/adr/0022-petits-contenus-bourrage-connu.md`, l. 165<br>`crates/content/src/prepare.rs`, l. 395 |
| CM-7 | `docs/spec/DOSSIER.md`, l. 141<br>`crates/content/src/merkle.rs`, l. 97 |
| CM-8 | `crates/content/src/merkle.rs`, l. 124<br>`docs/adr/0022-petits-contenus-bourrage-connu.md`, l. 175 |
| CM-9 | `docs/spec/DOSSIER.md`, l. 17<br>`crates/rx/src/session.rs`, l. 2216 |
| FC-1 | `docs/spec/DOSSIER.md`, l. 145<br>`crates/fountain/src/params.rs`, l. 104 |
| FC-2 | `crates/fountain/src/encoder.rs`, l. 113 |
| FC-3 | `docs/spec/DOSSIER.md`, l. 141<br>`crates/fountain/src/encoder.rs`, l. 57 |
| FC-4 | `docs/spec/DOSSIER.md`, l. 145<br>`crates/rx/src/session.rs`, l. 1991 |
| FC-5 | `docs/spec/DOSSIER.md`, l. 145<br>`crates/fountain/src/lib.rs`, l. 17 |
| OP-1 | `crates/vq-ff1/src/geometry.rs`, l. 147<br>`crates/vq-ff1/src/geometry.rs`, l. 47 |
| OP-2 | `research/reports/FF1_L3_format.md`, l. 53<br>`crates/vorqalux-tx/src/runtime/surface.rs`, l. 156 |
| OP-3 | `crates/vq-ff1/src/layout.rs`, l. 114<br>`crates/vq-ff1/src/render.rs`, l. 184<br>`crates/vq-p0/src/aruco.rs`, l. 34 |
| OP-4 | `crates/vq-ff1/src/render.rs`, l. 64<br>`crates/vq-ff1/src/layout.rs`, l. 185<br>`crates/vq-ff1/src/layout.rs`, l. 172 |
| OP-5 | `crates/vq-ff1/src/lib.rs`, l. 162<br>`crates/vq-ff1/src/layout.rs`, l. 266 |
| OP-6 | `crates/vq-ff1/src/program.rs`, l. 420<br>`crates/vq-ff1/src/program.rs`, l. 32<br>`crates/vq-ff1/src/program.rs`, l. 334 |
| OP-7 | `crates/fast/src/ff1/types.rs`, l. 9<br>`crates/fast/src/ff1/types.rs`, l. 144 |
| OP-8 | `crates/vq-ff1/src/banner.rs`, l. 188<br>`crates/fast/src/ff1/receiver.rs`, l. 21 |
| OP-9 | `crates/sched/src/fast.rs`, l. 1406 |
| OP-10 | `docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, l. 182<br>`crates/vorqalux-tx/src/runtime/fast_settings.rs`, l. 306<br>`crates/web-tx/src/moteur.rs`, l. 420 |
| OP-11 | `crates/vq-ff1/src/banner.rs`, l. 111<br>`crates/vq-ff1/src/header.rs`, l. 77<br>`crates/vq-ff1/src/render.rs`, l. 449 |
| OP-12 | `crates/vq-ff1/src/header.rs`, l. 94 |
| OP-13 | `crates/vq-ff1/src/banner.rs`, l. 142 |
| OP-14 | `crates/vq-ff1/src/lib.rs`, l. 84<br>`crates/vq-ff1/src/banner.rs`, l. 164<br>`crates/vq-ff1/src/banner.rs`, l. 154 |
| OP-15 | `crates/vq-ff1/src/geometry.rs`, l. 147<br>`crates/vq-ff1/src/banner.rs`, l. 154<br>`docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 262 |
| OP-16 | `crates/softfec/src/block.rs`, l. 164<br>`crates/vq-ff1/src/lib.rs`, l. 145<br>`crates/softfec/src/code.rs`, l. 64 |
| OP-17 | `crates/vq-ff1/src/interleave.rs`, l. 34<br>`crates/vq-ff1/src/render.rs`, l. 394 |
| OP-18 | `docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, l. 271<br>`crates/softfec/src/block.rs`, l. 220 |
| OP-19 | `crates/softfec/src/code.rs`, l. 240<br>`crates/softfec/tests/vectors/lab_ldpc_ff1_vectors.txt`, l. 17<br>`crates/softfec/tests/vectors/lab_ldpc_ff1_hr_vectors.txt`, l. 19 |
| OP-20 | `crates/vq-ff1/src/lib.rs`, l. 186<br>`crates/vq-ff1/src/banner.rs`, l. 164 |
| OP-21 | `crates/vq-ff1/src/lib.rs`, l. 186<br>`crates/rx/src/ff1.rs`, l. 253 |
| CP-1 | `docs/adr/0017-principe-general-de-normalisation.md`, l. 399 |
| RX-1 | `docs/spec/DOSSIER.md`, l. 172<br>`crates/rx/src/receiver.rs`, l. 619 |
| RX-2 | `docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, l. 356<br>`crates/rx/src/receiver.rs`, l. 620 |
| RX-3 | `crates/vorqalux-rx/src/runtime/fast/config.rs`, l. 121<br>`crates/rx/src/receiver.rs`, l. 603 |
| RX-4 | `docs/spec/DOSSIER.md`, l. 157<br>`crates/rx/src/session.rs`, l. 4 |
| RX-5 | `docs/spec/DOSSIER.md`, l. 121<br>`crates/rx/src/receiver.rs`, l. 1080 |
| RX-6 | `docs/spec/DOSSIER.md`, l. 161<br>`crates/rx/src/session.rs`, l. 2141 |
| RX-7 | `docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 239<br>`docs/spec/DOSSIER.md`, l. 115 |
| RX-8 | `docs/spec/DOSSIER.md`, l. 145<br>`crates/rx/src/session.rs`, l. 1997 |
| RX-9 | `docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 262<br>`docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, l. 1007<br>`crates/sched/src/fast.rs`, l. 60 |
| RX-10 | `docs/adr/0022-petits-contenus-bourrage-connu.md`, l. 169<br>`crates/rx/src/short.rs`, l. 79 |
| RX-11 | `docs/adr/0022-petits-contenus-bourrage-connu.md`, l. 170 |
| RX-12 | `docs/adr/0022-petits-contenus-bourrage-connu.md`, l. 179<br>`crates/rx/src/short.rs`, l. 149 |
| RX-13 | `crates/rx/src/short.rs`, l. 30 |
| RX-14 | `docs/spec/DOSSIER.md`, l. 17<br>`crates/rx/src/session.rs`, l. 2178 |
| RX-15 | `docs/spec/DOSSIER.md`, l. 17<br>`crates/content/src/name.rs`, l. 90 |
| RX-16 | `docs/spec/DOSSIER.md`, l. 17<br>`docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 240 |
| RX-17 | `docs/adr/0019-textes-et-liens-partages.md`, l. 220<br>`docs/spec/DOSSIER.md`, l. 161 |
| RX-18 | `crates/rx/src/delivered.rs`, l. 23 |
| RX-19 | `docs/adr/0019-textes-et-liens-partages.md`, l. 214 |
| RX-20 | `docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 237<br>`docs/adr/0017-principe-general-de-normalisation.md`, l. 338 |
| RX-21 | `docs/product/INTEROPERABILITY_PLAN.md`, l. 228 |
| TX-1 | `docs/spec/DOSSIER.md`, l. 168 |
| TX-2 | `docs/spec/DOSSIER.md`, l. 53 |
| TX-3 | `crates/sched/src/session.rs`, l. 337 |
| TX-4 | `docs/spec/DOSSIER.md`, l. 139<br>`crates/content/src/prepare.rs`, l. 395 |
| TX-5 | `docs/spec/DOSSIER.md`, l. 15<br>`docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, l. 1007<br>`docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, l. 313<br>`crates/sched/src/fast.rs`, l. 60<br>`crates/sched/src/fast.rs`, l. 752<br>`crates/sched/src/fast.rs`, l. 14 |
| TX-6 | `docs/spec/DOSSIER.md`, l. 11<br>`crates/sched/src/fast.rs`, l. 204 |
| TX-7 | `docs/spec/DOSSIER.md`, l. 81<br>`docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, l. 217 |
| TX-8 | `docs/spec/DOSSIER.md`, l. 11<br>`docs/spec/DOSSIER.md`, l. 168 |
| EX-1 | `docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 168 |
| EX-2 | `docs/adr/0014-statut-experimental-identifiants-normatif.md`, l. 181 |
| CF-1 | editor's proposal; no decision of the project requires it. Same advice in `docs/sdk/en/protocol.md` |
| SC-1 | `docs/spec/DOSSIER.md`, l. 121<br>`docs/adr/0021-chiffrement-optionnel-par-code.md`, l. 33 |
| SC-2 | `apps/android/app/src/main/java/com/vorqalux/receiver/start/PlainText.kt`, l. 279<br>`apps/desktop/src/plain.rs`, l. 58<br>`apps/ios/VORQALUX/Resources/en.lproj/Localizable.strings`, l. 86<br>`web/sender/vorqalux-sender.js`, l. 226 |
| SC-3 | `docs/adr/0017-principe-general-de-normalisation.md`, l. 468<br>`web/sender/vorqalux-sender.js`, l. 1102<br>`web/sender/vorqalux-sender.js`, l. 626 |
| UP-1 to UP-15 | `docs/adr/0023-designation-du-profil-universel-candidat.md`, sections 3, 5 and 13.5; format of the header, types and states, and rule of UP-10 and UP-11: `crates/vq-ff1/src/universal/`; no sender or receiver implements the others |

## D.2 By section: the files that prevail

| Section | Files |
|---|---|
| 1.5 Common functions | `crates/wire/src/crc.rs`<br>`crates/wire/src/gf.rs`<br>`crates/wire/src/rs.rs` |
| 2 Transport | `crates/vq-ff1/src/packet.rs`<br>`crates/rx/src/ff1.rs`<br>`crates/rx/src/receiver.rs`<br>`crates/rx/src/assembly.rs` |
| 3 Contents and manifest | `crates/wire/src/manifest.rs`<br>`crates/content/src/merkle.rs`<br>`crates/content/src/prepare.rs` |
| 3.7 Cleaned name | `crates/content/src/name.rs` |
| 4 Reconstruction family | `crates/fountain/src/params.rs`<br>`crates/fountain/src/encoder.rs`<br>`crates/fountain/src/esi.rs` |
| 5.1 to 5.3 Frame and grid | `crates/vq-ff1/src/geometry.rs`<br>`crates/vq-ff1/src/layout.rs`<br>`crates/vq-ff1/src/render.rs`<br>`crates/vq-p0/src/aruco.rs` |
| 5.4 Sessions and types | `crates/vq-ff1/src/program.rs`<br>`crates/vq-ff1/src/banner.rs` |
| 5.5 Generator | `crates/softfec/src/prng.rs`<br>`crates/vq-ff1/src/labgen.rs`<br>`crates/vq-ff1/src/lib.rs` |
| 5.6 Banner | `crates/vq-ff1/src/banner.rs`<br>`crates/vq-ff1/src/header.rs`<br>`crates/vq-ff1/src/lib.rs` |
| 5.7 Block coding | `crates/softfec/src/block.rs`<br>`crates/vq-ff1/src/interleave.rs`<br>`crates/vq-ff1/src/render.rs` |
| 5.8 LDPC codes | `crates/softfec/src/code.rs` |
| 5.9 Test pattern | `crates/vq-ff1/src/lib.rs` |
| 6 Capabilities | `docs/adr/0017-principe-general-de-normalisation.md` |
| 7 Receiver | `crates/rx/src/receiver.rs`<br>`crates/rx/src/session.rs`<br>`crates/rx/src/decode.rs`<br>`crates/rx/src/short.rs`<br>`crates/rx/src/limits.rs`<br>`crates/rx/src/progress.rs` |
| 8 Sender | `crates/sched/src/fast.rs`<br>`crates/sched/src/session.rs` |
| Annex B.6 Default settings | `crates/vorqalux-tx/src/runtime/host/settings.rs`<br>`apps/ios/VORQALUX/Logic/SendLogic.swift`<br>`crates/web-tx/src/reglages.rs`<br>`apps/desktop/src/fast_form.rs`<br>`apps/desktop/src/fast_args.rs` |
| 9 Delivered content | `crates/rx/src/delivered.rs` |
| 10 Registries | `docs/adr/0014-statut-experimental-identifiants-normatif.md` |
| 16 Universal profile (candidate) | `docs/adr/0023-designation-du-profil-universel-candidat.md`<br>`docs/adr/0015-criteres-du-profil-universel.md`<br>`research/reports/data/profil_universel/candidat.py`<br>`crates/vq-ff1/src/universal/` |
| Annex B.1 Carousel | `crates/sched/src/fast.rs` |
| Annex B.2 Order of the types | `crates/vq-ff1/src/program.rs` |
| Annex B.3 Fitting the frame | `crates/vorqalux-tx/src/runtime/surface.rs` |
| Annex B.4 Corrupted symbols | `crates/rx/src/session.rs`<br>`crates/rx/src/decode.rs`<br>`crates/rx/src/short.rs`<br>`crates/rx/src/limits.rs` |
| Annex B.5 Reading a frame | `crates/fast/src/front.rs`<br>`crates/fast/src/ff1/front.rs`<br>`crates/fast/src/ff1/receiver.rs`<br>`crates/fast/src/ff1/types.rs`<br>`crates/fast/src/assemble.rs`<br>`crates/softfec/src/int.rs` |
| Annex C P0 | `docs/spec/DOSSIER.md`<br>`crates/wire/src/v1.rs`<br>`crates/vq-p0/src/profile.rs`<br>`crates/vq-p0/src/haar.rs`<br>`crates/sched/src/broadcast.rs`<br>`crates/sched/src/policy.rs` |
