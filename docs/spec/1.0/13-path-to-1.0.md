# 13. Path to 1.0

[Contents](README.md) · previous: [12. Considerations](12-considerations.md) · next: [14. Open questions](14-open-questions.md)

## 13.1 What decides

This section is informative. Two texts fix what has to be gathered before a version 1.0 is declared:
milestone I8 of the roadmap
([`INDUSTRIALIZATION_ROADMAP.md`](../../product/INDUSTRIALIZATION_ROADMAP.md), section 5.9) and
[ADR 0017](../../adr/0017-principe-general-de-normalisation.md). The first gives the deliverables
and the exit criterion; the second gives the domains and the qualification level QP-4, "qualified
universal profile".

**The main point.** Version 1.0 is to specify a *universal profile*, frozen, with its own public
identifiers. FF1 cannot take its place: its identifiers are experimental and frozen as such, and the
public profile must never use `0xF1` (ADR 0014, section 1; ADR 0015, section U1).

Since 2026-12-28 there is a **candidate**, designated by
[ADR 0023](../../adr/0023-designation-du-profil-universel-candidat.md) on the mandate of the project
owner and specified in [Section 16](16-universal-profile.md). It keeps the fast types of the
signal that the released applications emit by default. Its universal type is different: its cell, the
module and its share follow the size of the frame. It has new identifiers. The present signal itself cannot be the profile: on the minimal
sender of 1280 x 720 pixels, its type `c6:0`, with 5 states out of 16, carries about a quarter of the
floor of ADR 0015 (CU-2).

A candidate is not a qualified profile. No criterion that needs a physical reception is met. Since
2026-12-30 the engine contains the format of the candidate, under trial identifiers; no sender emits it
and no receiver reads it. Its normative identifiers are proposed, not attributed.

## 13.2 Item by item

State of the repository on 2026-12-28; items 1, 2, 9, 16 and 18 updated on 2026-12-30. "Backlog" refers to the lines of `docs/backlog.csv`.

| # | Required | State | What is gathered | What is missing |
|---:|---|---|---|---|
| 1 | Universal profile chosen, specified and frozen, with public identifiers | **partial** | criteria written before the measurements (ADR 0015); a candidate designated (ADR 0023) and specified ([Section 16](16-universal-profile.md)), with proposed identifiers and a finite qualification plan; on 2026-12-30 the owner gave a general go-ahead, read by the project lead as accepting the recommendations (ADR 0023, section 13.1) | code; qualification campaign; the final ADR that freezes the profile and attributes its identifiers (backlog IND-I8-01) |
| 2 | Specification organised by domains DN-1 to DN-8 | **partial** | this draft: DN-1 to DN-6 in sections, DN-7 in an informative annex, DN-8 outside | review; a version per domain; one transport unit common to all profiles (IND-I1-24); the common on-screen header with a profile identifier distinct from its revision is written in the engine under trial values ([Section 16.3](16-universal-profile.md#163-on-screen-header), IND-I3-00), not used by any sender or receiver |
| 3 | Reconstruction family identified in the formats | **partial** | octet 9 of manifest V1, one value; unknown value refused | mechanism in the future manifest, with the vector "unknown family" (IND-I1-27); abstraction of the engine in the code (IND-I1-26) |
| 4 | Mandatory code chosen for its performance, interoperability and legal situation | **missing** | RaptorQ kept provisionally; comparison study begun (REC-CODES-01); documentary report on intellectual property (IND-I5-25), both in progress | results of the study; legal opinion; decision |
| 5 | Second implementation written from the specification alone | **missing** | this draft gives for the first time the whole of FF1 in one text, LDPC construction included. A trial program written from the text alone found again every value that it compared ([Section 13.3](#133-what-has-been-checked-so-far)) | an independent implementation, tried against the released applications with a real camera; for 1.0, on the universal profile (IND-I8-02) |
| 6 | Conformance corpus cross-checked by the second implementation | **missing** | independent vectors for the transport, the manifest, the proofs, some RaptorQ symbols, the classification of contents ([Section 11.5](11-conformance.md#115-test-vectors-of-the-repository)); five images with code 3 and in a mixed session, computed by two programs ([Annex A.8](annex-a-test-values.md#a8-ff1-computed-by-several-independent-programs)) | corpus of the universal profile; replay of the five images by the engine; **negative vectors** (banners, blocks and manifests to refuse) with stable error codes; photographs or videos with the expected banners and payloads (IND-I5-09); all the vectors in one place, under `docs/spec/` |
| 7 | LDPC matrices published as data, or a code without matrix | **partial** | construction completely described ([Section 5.8](05-optical-ff1.md#58-ldpc-codes)), with digests; ADR 0014 (3.1) accepts a completely determined construction as well as data | **publish these data in a usable form** (one file per code, with its digest), checked independently (IND-I8-03) |
| 8 | Interoperability of RaptorQ with a second implementation | **partial** | an oracle written from the text of RFC 6330 agrees with the engine on 23 symbols and 36 reception sequences, for `K` = 1024 and 1025 | a complete second implementation, in both directions; `K` = 1026 to 1028 (IND-I5-05) |
| 9 | Extension mechanism (ignorable flags, manifest V2) exercised by vectors (level N5) | **partial** | principle critical or ignorable (ADR 0014), applied to the header and the types of the candidate ([Section 16](16-universal-profile.md)), with vectors of accepted and refused headers under trial identifiers ([Section 11.5](11-conformance.md#115-test-vectors-of-the-repository)); sketch of manifest V2 (ADR 0016) | format of manifest V2, prototype (IND-I1-23), its vectors; a receiver that reads the candidate |
| 10 | Automatic matrix of versions (level N4) | **missing** | released binaries kept; one case checked by hand | the matrix (IND-I5-08) |
| 11 | Two different physical receivers, at the same time, on one unchanged signal (level N8) | **missing, NOT RUN** | protocol of the experiment written; phone and webcam receivers exist | the information experiment (QUAL-2RX-02), then the qualification on the universal profile (QUAL-I8-01) |
| 12 | Levels N1 to N5 passed on the universal profile, conformance statement published (exit criterion of milestone I8) | **missing** | levels and criteria defined in the interoperability plan | depends on 1, 5, 6, 9 and 10 |
| 13 | Level N6, resumption: cuts at 15, 60 and 95 %, also in front of another sender of the same file (required by QP-4) | **missing** on the universal profile | logical tests passed; one physical resumption with P0, at 43.8 %, according to the interoperability plan | the three cuts on a device; the other sender (QUAL-I2-02, NOT RUN); then the universal profile |
| 14 | Level N7, physical, one receiver: reception in real time on the device, 5 repetitions, complete record (required by QP-4) | **missing** on the universal profile | single transfers with the released applications, reported in `research/reports/` | the repetitions and the records; then the universal profile |
| 15 | Criteria CU-1 to CU-12 of ADR 0015 met by the profile | **missing** | criteria written before the measurements | the whole campaign, planned session by session in ADR 0023 (section 7): reconstruction and rate of the universal type, real time, computing cost, coexistence with the faster types, minimal sender, resumption, large files, reimplementation, unknown extensions, visual comfort |
| 16 | Open points of ADR 0015 closed (section U8, OU-1 to OU-7) | **missing** | the owner settled part of each on 2026-12-06; revision 1 of ADR 0015 (2026-12-30) closes OU-2 for the surface and the refresh rate only, and proposes the mandatory classes of OU-1 without closing it | the experiment with two receivers and the inventory PU-0, which OU-1 and OU-2 need; a USB webcam, absent, which OU-7 needs; what is left of each: mandatory classes, their capture scales and descriptors, display of the minimal sender and its descriptors, reference pair for the product rate, share of the robust types, thresholds of comfort, mandatory code, second receiver |
| 17 | Condition CU-13 of ADR 0015 lifted (intellectual property of the codes) | **missing** | facts gathered ([Section 12.5](12-considerations.md#125-intellectual-property)) | legal conclusion, then choice of the mandatory code (see 4) |
| 18 | "G demonstrated", then "G replicated" (ADR 0013): one signal, received by strong and weak captures | **partial** | "G demonstrated off line" for two programs, in one session of 2026-12-06, with one phone in two capture modes, one after the other (`research/reports/G_seance.md`) | "G replicated": no second emission has been filmed; the wide range is not demonstrated (REC-G-02). Since 2026-12-30 no longer a condition of 1.0: session PU-6 of ADR 0023, which asks for more, takes its place (ADR 0023, section 13.1, line 11, on the reading of the project lead) |
| 19 | Qualification level QP-4 (ADR 0017, section 5) | **missing** | QP-1 was the level stated by ADR 0017 on 2026-12-06 | items 1, 5 and 11 to 17, that is levels **N1 to N8**, and item 21; the present level has to be stated again, see OQ-15 |
| 20 | Governance and process of evolution in service | **missing** | rules of attribution (ADR 0014); Apache-2.0 licence; security contact file in the public snapshot | governance and contribution texts (IND-I5-13); public registries; use of the name "compatible" (DEC-43); language that prevails (DEC-41) |
| 21 | Evaluation of visual comfort | **partial** | analysis of the criteria done (REC-CONF-01); calculation tool in progress (REC-CONF-02) | photometric measurements on a real screen (REC-CONF-04); thresholds; decision; evaluation of each profile (QUAL-CONF-01, NOT RUN) |
| 22 | Measurement methods of the capability descriptors | **partial** | methods written (`research/reports/DESCRIPTEURS_methodes_de_mesure.md`, QUAL-I2-05) | methods adopted by the project, and tried |
| 23 | Robustness of the parsers | **partial** | adversarial tests, random mutations; a threat model; a first coverage-guided fuzzing campaign on 2026-12-28 (26 targets, 30 minutes each, no defect of the product found) | longer campaigns, a code coverage report, the surfaces that have no target (IND-I5-04) |

## 13.3 What has been checked so far

Three programs, outside the repository, have been compared with the text. All use Python, two of
them the standard library only.

1. **By the editor**, while writing: a program that draws an FF1 state from the payloads. It
   reproduces the golden configurations with codes 0, 1 and 2, and the four LDPC matrices. The
   editor had read the code of the project.
2. **From the text alone**: a trial made with access to this text, to the public standards that it
   cites and to the vector files, but not to the code. It covers the transport, the manifest, the
   proofs, the packets of P0, the RaptorQ code (the 23 symbols and 36 reception sequences of the
   vectors), FF1, and the classification of contents (the 549 cases of the vectors). Every value of
   this draft and of the vectors that it compared was found again. It also rebuilt a content from
   its own images, in a mixed session with lost states, and from each type taken alone.
3. **From the code**: a program written from the Rust sources for the review of this draft, which
   gives the same values as Annex A.1 to A.4 and A.8.

Limits. No camera and no screen took part. The second program was tried against its own sender only,
never against the released applications: this shows that the text is consistent, not that the result
is interoperable. It is therefore **not** the second implementation of item 5. The engine was not
run. The trial also found places where the text was ambiguous; this revision corrects them, and the
corrected text has not been tried again.

ADR 0014 (section 3.3) stated on 2026-12-06 that a third party could not implement FF1 again,
because the matrices existed only in the code. The construction in Section 5.8 is meant to remove
this obstacle. Only an independent implementer can confirm it.

## 13.4 Suggested order

1. Try a program written from this text against the released applications, with a real camera;
   correct every ambiguity found.
2. Replay the values of Annex A.8 with the engine; publish the matrices, the test values and
   negative vectors as data files.
3. Review the proposed common header; write the transport unit and the extension mechanism of the
   manifest; add the vectors.
4. Try the frames and shares of the candidate with the present applications, under the identifiers of
   FF1, for information (ADR 0023, sessions PU-1 and PU-1W, the second with a USB webcam to be acquired); confirm the candidate or revise it before writing
   any code.
5. Run the experiment with two simultaneous receivers on the present signal.
6. Implement the candidate under trial identifiers; qualify it (ADR 0023, sessions PU-2 to PU-8);
   choose the mandatory code; freeze the profile and attribute its identifiers.
7. Release receivers that read both profiles, then senders that emit the new one.
8. Put governance and registries in place; declare 1.0.
