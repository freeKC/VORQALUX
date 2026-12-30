# 11. Conformance

[Contents](README.md) · previous: [10. Registries](10-registries.md) · next: [12. Considerations](12-considerations.md)

## 11.1 What may be claimed

An implementation that satisfies this draft may say:

> implements the VORQALUX Protocol Specification, Working Draft of 2026-12-27, as sender (or
> receiver, or both), with the experimental optical profile FF1, revision H

It may not present FF1 as a standard, a normative profile or a universal profile (ADR 0014, section
4). Nor may it claim the universal profile on the strength of [Section 16](16-universal-profile.md),
which is a candidate. The phrase "VORQALUX compatible" is not available: its use is an open decision of the project
owner (DEC-43), and the proposal of the interoperability plan reserves it to a future universal
profile.

## 11.2 Classes

| Class | An implementation of this class satisfies |
|---|---|
| **Sender** | every MUST and MUST NOT marked (S) or (S, R) |
| **Receiver** | every MUST and MUST NOT marked (R) or (S, R) |

In particular, a receiver accepts all the frames, types and mixed sessions of FF1 (OP-15), and
rebuilds a content from any type that it can read (RX-9). What its optics does not resolve is a
loss, not a refusal.

A class is judged by observable results: the pixels and octets emitted, the files rebuilt, the
refusals. Every requirement is in the tables below; there is none elsewhere. The classes concern the
first table only: the requirements `UP-n` bind an implementation that claims the candidate.

## 11.3 List of requirements

<!-- table:begin (generated from the numbered requirements of the sections) -->

| Identifier | Role | Level | Section |
|---|---|---|---|
| GE-1 | S, R | MUST NOT | [1.7 Architecture](01-introduction.md#17-architecture) |
| TR-1 | S | MUST | [2.1 Tag](02-transport.md#21-tag) |
| TR-2 | R | MUST | [2.1 Tag](02-transport.md#21-tag) |
| TR-3 | S | MUST | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-4 | S | MUST | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-5 | S | MUST, MUST NOT | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-6 | S | MUST | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-7 | S | MUST | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-8 | R | MUST | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-9 | R | MUST | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-10 | R | MUST, MUST NOT, MAY | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-11 | R | MUST | [2.2 Block payload](02-transport.md#22-block-payload) |
| TR-12 | R | MUST | [2.3 Manifest reception](02-transport.md#23-manifest-reception) |
| TR-13 | R | MUST | [2.3 Manifest reception](02-transport.md#23-manifest-reception) |
| TR-14 | R | MUST, MUST NOT | [2.4 Symbol identity](02-transport.md#24-symbol-identity) |
| TR-15 | R | MUST NOT | [2.4 Symbol identity](02-transport.md#24-symbol-identity) |
| TR-16 | R | MUST | [2.5 Symbols received before the content is accepted](02-transport.md#25-symbols-received-before-the-content-is-accepted) |
| TR-17 | R | SHOULD | [2.5 Symbols received before the content is accepted](02-transport.md#25-symbols-received-before-the-content-is-accepted) |
| CM-1 | S | MUST NOT | [3.1 Chunks](03-content.md#31-chunks) |
| CM-2 | S | MUST | [3.2 Manifest V1](03-content.md#32-manifest-v1) |
| CM-3 | S | MUST | [3.2 Manifest V1](03-content.md#32-manifest-v1) |
| CM-4 | R | MUST | [3.2 Manifest V1](03-content.md#32-manifest-v1) |
| CM-5 | R | MAY | [3.2 Manifest V1](03-content.md#32-manifest-v1) |
| CM-6 | S | MUST | [3.5 Record](03-content.md#35-record) |
| CM-7 | R | MUST | [3.5 Record](03-content.md#35-record) |
| CM-8 | R | MUST | [3.5 Record](03-content.md#35-record) |
| CM-9 | R | MUST, MUST NOT | [3.6 Final verification](03-content.md#36-final-verification) |
| FC-1 | S, R | MUST | [4.2 Parameters](04-reconstruction.md#42-parameters) |
| FC-2 | S | MUST | [4.3 From ESI to symbol](04-reconstruction.md#43-from-esi-to-symbol) |
| FC-3 | S | MUST | [4.3 From ESI to symbol](04-reconstruction.md#43-from-esi-to-symbol) |
| FC-4 | R | MUST, MUST NOT | [4.4 Decoding](04-reconstruction.md#44-decoding) |
| FC-5 | R | MUST NOT | [4.4 Decoding](04-reconstruction.md#44-decoding) |
| OP-1 | S | MUST | [5.1 Frame](05-optical-ff1.md#51-frame) |
| OP-2 | S | SHOULD | [5.1 Frame](05-optical-ff1.md#51-frame) |
| OP-3 | S | MUST | [5.2 Fixed elements](05-optical-ff1.md#52-fixed-elements) |
| OP-4 | S | MUST | [5.2 Fixed elements](05-optical-ff1.md#52-fixed-elements) |
| OP-5 | S | MUST | [5.3 Cell grid](05-optical-ff1.md#53-cell-grid) |
| OP-6 | S | MUST | [5.4 Sessions and types](05-optical-ff1.md#54-sessions-and-types) |
| OP-7 | R | MUST NOT, MUST | [5.4 Sessions and types](05-optical-ff1.md#54-sessions-and-types) |
| OP-8 | R | MUST NOT, MUST | [5.4 Sessions and types](05-optical-ff1.md#54-sessions-and-types) |
| OP-9 | S | MUST | [5.4 Sessions and types](05-optical-ff1.md#54-sessions-and-types) |
| OP-10 | S | SHOULD | [5.4 Sessions and types](05-optical-ff1.md#54-sessions-and-types) |
| OP-11 | S | MUST | [5.6 Banner](05-optical-ff1.md#56-banner) |
| OP-12 | R | MUST NOT | [5.6 Banner](05-optical-ff1.md#56-banner) |
| OP-13 | R | MUST | [5.6 Banner](05-optical-ff1.md#56-banner) |
| OP-14 | R | MUST | [5.6 Banner](05-optical-ff1.md#56-banner) |
| OP-15 | R | MUST | [5.6 Banner](05-optical-ff1.md#56-banner) |
| OP-16 | S | MUST | [5.7 Block coding](05-optical-ff1.md#57-block-coding) |
| OP-17 | S | MUST | [5.7 Block coding](05-optical-ff1.md#57-block-coding) |
| OP-18 | R | MUST NOT | [5.7 Block coding](05-optical-ff1.md#57-block-coding) |
| OP-19 | S, R | MUST | [5.8 LDPC codes](05-optical-ff1.md#58-ldpc-codes) |
| OP-20 | S | MUST | [5.9 Test pattern](05-optical-ff1.md#59-test-pattern) |
| OP-21 | R | MUST NOT | [5.9 Test pattern](05-optical-ff1.md#59-test-pattern) |
| CP-1 | S, R | MUST | [6.1 Principles](06-capabilities.md#61-principles) |
| RX-1 | R | SHOULD | [7.2 Agreement of the user](07-receiver.md#72-agreement-of-the-user) |
| RX-2 | R | SHOULD NOT | [7.2 Agreement of the user](07-receiver.md#72-agreement-of-the-user) |
| RX-3 | R | MAY | [7.2 Agreement of the user](07-receiver.md#72-agreement-of-the-user) |
| RX-4 | R | SHOULD | [7.3 Storage and resumption](07-receiver.md#73-storage-and-resumption) |
| RX-5 | R | MUST, MUST NOT | [7.3 Storage and resumption](07-receiver.md#73-storage-and-resumption) |
| RX-6 | R | MUST NOT | [7.3 Storage and resumption](07-receiver.md#73-storage-and-resumption) |
| RX-7 | R | MUST | [7.3 Storage and resumption](07-receiver.md#73-storage-and-resumption) |
| RX-8 | R | MUST NOT, SHOULD | [7.4 Reconstruction of a chunk](07-receiver.md#74-reconstruction-of-a-chunk) |
| RX-9 | R | MUST, MUST NOT | [7.4 Reconstruction of a chunk](07-receiver.md#74-reconstruction-of-a-chunk) |
| RX-10 | R | MAY | [7.5 Small contents](07-receiver.md#75-small-contents) |
| RX-11 | R | MUST | [7.5 Small contents](07-receiver.md#75-small-contents) |
| RX-12 | R | MUST | [7.5 Small contents](07-receiver.md#75-small-contents) |
| RX-13 | R | SHOULD | [7.5 Small contents](07-receiver.md#75-small-contents) |
| RX-14 | R | MUST NOT | [7.6 Delivery](07-receiver.md#76-delivery) |
| RX-15 | R | MUST NOT, MUST | [7.6 Delivery](07-receiver.md#76-delivery) |
| RX-16 | R | MUST NOT | [7.6 Delivery](07-receiver.md#76-delivery) |
| RX-17 | R | MUST NOT | [7.6 Delivery](07-receiver.md#76-delivery) |
| RX-18 | R | SHOULD | [7.6 Delivery](07-receiver.md#76-delivery) |
| RX-19 | R | SHOULD NOT | [7.6 Delivery](07-receiver.md#76-delivery) |
| RX-20 | R | MUST NOT | [7.7 Refusal of what is unknown](07-receiver.md#77-refusal-of-what-is-unknown) |
| RX-21 | R | SHOULD | [7.7 Refusal of what is unknown](07-receiver.md#77-refusal-of-what-is-unknown) |
| TX-1 | S | SHOULD NOT, MAY | [8.1 No knowledge of the receivers](08-sender.md#81-no-knowledge-of-the-receivers) |
| TX-2 | S | MUST NOT | [8.1 No knowledge of the receivers](08-sender.md#81-no-knowledge-of-the-receivers) |
| TX-3 | S | SHOULD | [8.2 Preparation](08-sender.md#82-preparation) |
| TX-4 | S | MUST | [8.2 Preparation](08-sender.md#82-preparation) |
| TX-5 | S | MUST | [8.3 Emission](08-sender.md#83-emission) |
| TX-6 | S | SHOULD, MAY | [8.3 Emission](08-sender.md#83-emission) |
| TX-7 | S | SHOULD, SHOULD NOT | [8.3 Emission](08-sender.md#83-emission) |
| TX-8 | S | SHOULD | [8.4 Start, stop and changes](08-sender.md#84-start-stop-and-changes) |
| EX-1 | S, R | MUST NOT | [10.2 Rules of attribution](10-registries.md#102-rules-of-attribution) |
| EX-2 | S | MUST NOT | [10.2 Rules of attribution](10-registries.md#102-rules-of-attribution) |
| CF-1 | S, R | SHOULD | [11.5 Test vectors of the repository](11-conformance.md#115-test-vectors-of-the-repository) |
| SC-1 | S, R | MUST NOT | [12.1 What the protocol guarantees, and what it does not](12-considerations.md#121-what-the-protocol-guarantees-and-what-it-does-not) |
| SC-2 | S | SHOULD | [12.3 Photosensitivity](12-considerations.md#123-photosensitivity) |
| SC-3 | S | MUST | [12.3 Photosensitivity](12-considerations.md#123-photosensitivity) |

89 requirements.

<!-- table:end -->

**Candidate universal profile** ([Section 16](16-universal-profile.md)), counted apart:

| Identifier | Role | Level | Section |
|---|---|---|---|
| UP-1 | S, R | MUST | [16.2 Force and scope of the requirements](16-universal-profile.md#162-force-and-scope-of-the-requirements) |
| UP-2 | S | MUST | [16.3 On-screen header](16-universal-profile.md#163-on-screen-header) |
| UP-3 | R | MUST NOT, MUST | [16.3 On-screen header](16-universal-profile.md#163-on-screen-header) |
| UP-4 | R | MUST, MUST NOT | [16.3 On-screen header](16-universal-profile.md#163-on-screen-header) |
| UP-5 | R | SHOULD | [16.3 On-screen header](16-universal-profile.md#163-on-screen-header) |
| UP-6 | R | MUST | [16.3 On-screen header](16-universal-profile.md#163-on-screen-header) |
| UP-7 | S | MUST | [16.4 Types](16-universal-profile.md#164-types) |
| UP-8 | R | MUST | [16.4 Types](16-universal-profile.md#164-types) |
| UP-9 | R | MUST | [16.4 Types](16-universal-profile.md#164-types) |
| UP-10 | S | MUST | [16.5 Frame, share and order of the states](16-universal-profile.md#165-frame-share-and-order-of-the-states) |
| UP-11 | S | MUST | [16.5 Frame, share and order of the states](16-universal-profile.md#165-frame-share-and-order-of-the-states) |
| UP-12 | S | SHOULD | [16.5 Frame, share and order of the states](16-universal-profile.md#165-frame-share-and-order-of-the-states) |
| UP-13 | S | MUST, SHOULD | [16.5 Frame, share and order of the states](16-universal-profile.md#165-frame-share-and-order-of-the-states) |
| UP-14 | S, R | MUST | [16.6 Constants](16-universal-profile.md#166-constants) |
| UP-15 | S | MUST NOT | [16.8 Proposed registries](16-universal-profile.md#168-proposed-registries) |

15 requirements, all provisional until the profile is frozen.

## 11.4 Conformance statement

A statement contains at least:

| Item | Content |
|---|---|
| Implementation | name, version, licence |
| Role | sender, receiver |
| Specification | title and date of the draft |
| Profile | FF1, revision H, experimental |
| Reconstruction family | 1, RaptorQ, and the implementation used |
| Deviations | each SHOULD not followed, with the reason |
| Test values | those of Annex A that were checked, with the results, failures included |
| Coverage (sender) | for each type, the number of states `N(t)` of TX-5, with the content and the frame for which it was counted |
| Capabilities | descriptors of [Section 6](06-capabilities.md), each measured, nominal or unknown |
| Limits | largest content accepted, memory, smallest capture (receiver), state rate held (sender) |
| Not run | what was not tested |

## 11.5 Test vectors of the repository

"Independent" means computed by a program written apart from the Rust code of the project. All paths
are relative to the root of the repository.

| Vectors | Covers | Produced by | Independent |
|---|---|---|---|
| [`docs/spec/fixtures/v1.json`](../fixtures/v1.json) | CRC32C, RS(96, 60), manifest, `manifest_id`, tag, empty content, V1 packets, Merkle proofs of 3 chunks | `docs/spec/reference_vectors.py` | yes |
| `crates/rx/tests/petits_contenus/vecteurs.json` | RaptorQ symbols (source, proof, repair) of 3 contents; number of symbols after which a content can be computed | `oracle.py`, same directory, with tables extracted from the text of RFC 6330 | yes |
| `crates/rx/tests/contenu_livre/vecteurs.json`, `corpus.json` | classification of the delivered content, displayed text | written by hand, and `oracle.py` of the same directory | yes |
| `crates/softfec/tests/vectors/lab_ldpc_ff1_vectors.txt`, `lab_ldpc_ff1_hr_vectors.txt` | digests of the LDPC matrices, codewords, decodings | laboratory code of the same project | partly |
| `crates/fast/tests/vectors/ff1_golden_vectors.txt` | FF1 banner, sizes, digests of the image, permutation, padding, scrambling seeds, payloads | the engine itself | no: it detects a change, not a wrong reading |
| `crates/vq-ff1/tests/vectors/universal_candidate.txt` | **candidate universal profile, trial identifiers**: headers to read, headers to refuse with the reason (unknown version, profile, type, critical flag; ignorable flags; two faults at once, for the order of 16.3), module and universal type of common frames | `research/reports/data/profil_universel/vecteurs_n5.py`, which does not run the engine | yes for the values; same team |
| `tools/sim/fixtures/p0_canvas.json` | rendering of P0, detection of the markers | `tools/sim/p0_reference.py` | yes |

The formats of these files are described in
[Annex A.7](annex-a-test-values.md#a7-format-of-the-vector-files).

Vectors of laboratory formats that are never emitted (`research_v2.json`, `research_v3.json`) are
outside this specification.

**CF-1** (S, R): An implementation SHOULD reproduce the values of [Annex A](annex-a-test-values.md)
that concern its role before any optical test.

### Replaying them

With Python only, from the root of the repository:

```sh
python docs/spec/reference_vectors.py --check
python crates/rx/tests/petits_contenus/oracle.py --check
python crates/rx/tests/contenu_livre/oracle.py --check
python tools/sim/p0_reference.py --check        # needs NumPy and OpenCV
```

These four commands passed on 2026-12-27, when this draft was written. With the Rust toolchain:

```sh
cargo test -p vq-wire --test fixtures
cargo test -p vq-content --test fixtures
cargo test -p vq-fountain --test conformance
cargo test -p vq-softfec --test lab_conformance --test int_vectors
cargo test -p vq-fast --test ff1_golden
cargo test -p vq-rx --test petits_contenus --test contenu_livre
```

The Rust commands were **not run** for this draft.

## 11.6 What the vectors do not cover

- No frozen image uses code 3, which every default program of the released senders emits, except the
  Web program "webcam", nor a cell of 4, 6, 8 or 12 pixels. The frozen images use codes 0, 1 and 2
  ([Annex A.4](annex-a-test-values.md#a4-ff1-frozen-cratesfasttestsvectorsff1_golden_vectorstxt)),
  and the experimental codes 4 and 6.
- No frozen image belongs to a mixed session.
  [Annex A.8](annex-a-test-values.md#a8-ff1-computed-by-several-independent-programs) gives one
  state of code 3 and the first four states of a mixed session, computed by two independent
  programs; the engine has not been run on them.
- No published negative vector covers the refusals of Sections 2, 3, 5 and 7; they are covered by
  unit tests of the engine.
- There is no published corpus of photographs or videos with the banners and payloads to be found in
  them: the optical part of a receiver cannot be checked with the vectors.
- No vector covers `K` = 1026 to 1028.

What is planned to fill these gaps is in [Section 13.2](13-path-to-1.0.md#132-item-by-item).
