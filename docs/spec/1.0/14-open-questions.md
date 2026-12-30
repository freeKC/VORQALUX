# 14. Open questions

[Contents](README.md) · previous: [13. Path to 1.0](13-path-to-1.0.md) · next: [15. References](15-references.md)

Nothing in this section is a requirement. "Divergence" means that two sources of the repository
disagree; the draft follows the one named.

## 14.1 Questions for the project owner

| # | Question |
|---|---|
| OQ-1 | ADR 0014 (3.4) says that MUST in the texts of experimental profiles creates no conformance obligation, and its plan put historical profiles in non-normative annexes. This draft puts FF1 in the body, because it is the profile in service, with the reservation of [Section 1.3](01-introduction.md#13-requirement-language). Is this acceptable, or should Section 5 become an annex? |
| OQ-2 | Which language prevails (DEC-41)? This draft is in English; the kit and the ADRs are in French. |
| OQ-3 | Which phrase may an implementer of the present profile use publicly (DEC-43)? Section 11.1 proposes one. |
| OQ-4 | Photosensitivity. (a) Form of the warning in experimental versions (left open by ADR 0017, section 7). (b) SC-3 extends to every Web sender a rule that ADR 0017 sets for the demonstrations of the project: is it to stay a MUST? (c) The desktop application has no upper limit to its number of states per second ([Section 12.3](12-considerations.md#123-photosensitivity)): is one wanted? Since its version 0.3.5 (2026-12-28), this holds only for the durations counted in refreshes of its advanced mode; its default settings stay at 20 at most. |
| OQ-5 | ADR 0014 (3.2) keeps product behaviour at SHOULD at most. The agreement of the user (RX-1, RX-2) is therefore a SHOULD, while the kit describes it as a step of every reception. TX-1 and TX-8 are SHOULD for the same reason, while the kit writes "never display received" and requires a start by the user. Should some of them be a MUST? |
| OQ-6 | Smallest content size that every receiver has to accept. ADR 0014 (3.1) asks for minimums; none is written. The draft only allows a limit (CM-5). The limits in service are 100 GiB for the receivers, and 1 octet to 32 MiB for the Web sender. |
| OQ-29 | Coverage of an emission (TX-5). ADR 0014 (3.2) makes scheduling informative. The draft follows it for the carousel, for the place of the manifest and for the preference given to new symbols, and keeps one MUST on the result: each type alone gives the manifest and `K + 2` distinct symbols of every chunk within a finite number of states. Should this stay a MUST, become a SHOULD or be informative? Is `K + 2` the right number, and is a maximum wanted for `N(t)`? |
| OQ-34 | Is the candidate of [Section 16](16-universal-profile.md) the profile to qualify (ADR 0023, section 10, question 1)? **On 2026-12-30** the owner gave a general go-ahead, read by the project lead as accepting the recommendations (ADR 0023, section 13.1). On that reading: yes. |
| OQ-35 | Qualification: which receivers are mandatory (proposed: two recent phones and a USB webcam)? Is the USB webcam acquired before any code is written, the webcam built in the laptop being unable to film the reference screen of that laptop? Is the minimal sender judged on a window of 1280 x 720 pixels at 60 Hz (ADR 0023, questions 2 to 4)? **On 2026-12-30** the owner gave a general go-ahead, read by the project lead as accepting the recommendations (ADR 0023, section 13.1). On that reading: yes to the three. **The second is not followed for the common header**: the sentence put to the owner said "before any code", the webcam is not bought, and the header and the format are already written. The project lead decided it, then asked: « Confirmez-vous que l'en-tête commun pouvait commencer avant l'achat de la webcam USB et les séances de reconnaissance ? » (do you confirm that the common header could begin before the purchase of the USB webcam and the reconnaissance sessions?). The owner answered « oui » (yes) on 2026-12-30. This covers the common header only: the sender and what follows still wait for the sessions (ADR 0023, section 13.3). |
| OQ-36 | Transition: is it accepted that older receivers cannot read the new senders (ADR 0023, section 6, gives the other ways and their price); what delay between the two waves; is an emission of FF1 kept as a fallback (questions 6 to 8)? **On 2026-12-30** the owner gave a general go-ahead, read by the project lead as accepting the recommendations (ADR 0023, section 13.1). On that reading: accepted; three months; yes. |
| OQ-41 | The project site preselects "fast" (`c2:3x10,c2:0x6`), a decision of the owner of 2026-12-20. This program has no universal type. Does the universal profile replace it there (ADR 0023, question 9)? **On 2026-12-30** the owner gave a general go-ahead, read by the project lead as accepting the recommendations (ADR 0023, section 13.1). On that reading: yes, with the wave of the senders, not before. |
| OQ-42 | What does a sender do on a surface outside the profile: FF1 as long as it is read, then a refusal (ADR 0023, question 10)? **On 2026-12-30** the owner gave a general go-ahead, read by the project lead as accepting the recommendations (ADR 0023, section 13.1). On that reading: yes. |

## 14.2 Points not established

| # | Point |
|---|---|
| OQ-7 | Version of Unicode for form C (CM-3). The engine uses the crate `unicode-normalization` 0.1.26. Two implementations with different Unicode versions could disagree on a name with recent characters. |
| OQ-8 | Tolerance to scaling. Released senders draw one frame pixel on one physical pixel. No source says how much scaling a receiver tolerates; OP-2 is a SHOULD. |
| OQ-9 | Mirrored images. The FF1 receivers look for markers that are not mirrored, and never flip the image: a mirrored frame is not expected to be located. This was read in the code, not tried. Should a receiver be required to handle it? |
| OQ-10 | Modules other than 20 have not been filmed, according to the code comments of the fitting rule. Their readability is a hypothesis. The candidate universal profile depends on it ([Section 16.5](16-universal-profile.md#165-frame-share-and-order-of-the-states)); session PU-1 of ADR 0023 is meant to answer. |
| OQ-11 | Luminance of the levels: the values 0, 188 and 255 are display codes. The behaviour on an HDR display is not specified. |
| OQ-12 | A content whose tag is zero cannot be sent with FF1 (TR-2), and nothing in the sender code detects it. Probability 2^-64. |
| OQ-13 | Behaviour of all released binaries. The draft describes the source tree. The binaries themselves were not examined. |
| OQ-37 | Share of the universal type (UP-11). The calculation gives a minimum only: 5 states out of 16 on large frames and 8 on small ones, at 20 states per second. The recommended values, 6 and 9, and 4 on frames with four blocks or more, are a choice (ADR 0023, question 5), and go beyond the shares of 5 to 30 % that the project planned to compare. |
| OQ-38 | Universal type of small frames: `c4:0` was chosen over `c4:3` for its stronger code; both pass the floor by calculation. On 1920 x 1080, `c4:0` with 4 states would leave more room to the fast types than `c6:0` with 9. Session PU-1 of ADR 0023 compares them, and its section 7.4 gives the rule of decision. |
| OQ-39 | Universal type of frames larger than 3200 x 2000: `c8:0` is kept, and one type number is reserved for 12 pixels; adding a universal type later would exclude the receivers that do not know it. |
| OQ-40 | Block kinds of the candidate (16.7) take the numbers of the FF1 block types in a new registry. ADR 0014 (G2) forbids borrowing a space of FF1: is a separate registry with the same numbers acceptable? |
| OQ-33 | Coverage (TX-5) for any program. It follows from the construction of the carousel for all types together, and was computed for each type of the default programs only ([Annex B.1](annex-b-implementation-notes.md#b1-carousel)). |

## 14.3 Divergences between sources

| # | Divergence | The draft follows |
|---|---|---|
| OQ-14 | ADR 0014 (2.1, 3.3) and the interoperability plan (3.1, IP7) treat the LDPC matrices as available only in the code, so that a third party could not implement FF1 again; `docs/sdk/en/protocol.md` says only that they are not published as data. The construction can be written completely, and was checked ([Section 13.3](13-path-to-1.0.md#133-what-has-been-checked-so-far)). | the code |
| OQ-15 | ADR 0017 (section 5) states the level QP-1, among other reasons because no binary was published (the others: every profile is experimental, few receptions in real time on a device, and the second receiver, visual comfort and the legal examination NOT RUN). Applications have been published since 2026-12-16. No text states the level again. | no level is claimed |
| OQ-16 | The interoperability plan (3.1) and `docs/sdk/en/protocol.md` say that no independent RaptorQ vector exists. Since 2026-12-22, `crates/rx/tests/petits_contenus/` holds some, for `K'` = 1032. | the vectors |
| OQ-17 | The FF1 format report (`research/reports/FF1_L3_format.md`, 2.9) says that the version octet "stays 1"; it is `0xF1`. Its table of codes (2.5) lacks code 3. | the code |
| OQ-18 | Code 2 is called "reserved, exploratory" in ADR 0012 (D4) and in the comments of `crates/softfec/src/code.rs`, but it is accepted by default and emitted by the default programs of the released senders. | the code: in service |
| OQ-19 | The comment of `crates/softfec/src/code.rs` leaves a future ADR free to give codes 4 to 6 other parameters. ADR 0014 has withdrawn this freedom. | ADR 0014 |
| OQ-20 | Memory before acceptance: 4 MiB in the kit (section 5), 32 MiB for FF1 in ADR 0012 (D5) and in the code. | the code (TR-17) |
| OQ-21 | Start of decoding: the kit (section 8) waits for `K` symbols and checks all the zeros; ADR 0022 allows fewer symbols, and checks only the zeros received. | ADR 0022 |
| OQ-22 | Resumption: the kit shows a confirmation for every reception; the runtime resumes a known session by itself by default; the C interface asks for confirmation. | RX-3, which allows both |
| OQ-23 | State duration: 15 states per second and "never more states than images" in ADR 0012 (D2); 50 ms on phones and the Web, 6 refreshes on the desktop, in the code. Since its version 0.3.5 (2026-12-28), the desktop application also uses 50 ms by default; its earlier versions keep 6 refreshes. | the code, as information |
| OQ-24 | Default settings: `c6:0` and 50 ms on Android, iPhone and the Web since 2026-12-13; still `c8:0`, and 6 refreshes, in the desktop application. It is not a difference of format: every released receiver reads both. The effects are in [Annex B.6](annex-b-implementation-notes.md#b6-default-settings-of-the-released-senders). The texts read about the change of 2026-12-13 speak of the phone only. Intended or forgotten? Since its version 0.3.5 (2026-12-28), the desktop application has the same default settings as the other senders, `c6:0` and 50 ms; its earlier versions (Windows up to 0.3.3, Linux and macOS 0.3.4) keep the former ones. | the code, as information |
| OQ-25 | The carousel of P0 is presented as normative by the kit (7.1); ADR 0014 (3.2) makes all scheduling informative, and the desktop sender uses another order by default (ADR 0010). | ADR 0014 |
| OQ-26 | In the fast path of small contents, ADR 0022 doubles the wait "from the eighth failure"; the code doubles it from the ninth. | the code (Annex B.4) |
| OQ-27 | ADR 0014 and ADR 0017 cite files under `crates/fast/src/ff1/` that have moved to `crates/vq-ff1/src/`. | present paths |
| OQ-28 | The kit does not forbid U+0000 in a name; the code refuses it (ADR 0006). | the code (CM-3) |
| OQ-30 | `docs/sdk/en/protocol.md` says that a future receiver may drop FF1. ADR 0014 (clarification of 2026-12-20) and `docs/sdk/en/index.md` commit the receivers to read FF1-H for twelve months after the release of the public profile. | ADR 0014 |
| OQ-31 | The FF1 format report (section 2) says that changing any element of the format changes the version octet. Revision H added flags and cell sizes and kept `0xF1`; ADR 0014 (G3) restores the rule for the future only. | the code; ADR 0014 for the future |
| OQ-32 | The interoperability plan (section 8) still says that there is no Android sender, no webcam receiver and no Web sender. They exist since then. | the repository |
