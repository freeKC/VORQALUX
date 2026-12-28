# VORQALUX Protocol Specification

| | |
|---|---|
| Status | **Working Draft, candidate for 1.0** |
| Date | 2026-12-27; updated on 2026-12-28: informative parts for the desktop application 0.3.5, and Section 16 (universal profile, candidate) |
| Scope | the protocol in service in the released applications: Android 0.3.5, iPhone 0.3.3, Windows 0.3.5, Linux 0.3.5, macOS 0.3.5 (sending only), Web sender 0.4.0. Section 16 alone describes a profile that is not in service |
| Source tree | the repository revision that contains this directory; line numbers in [Annex D](annex-d-sources.md) were resolved on it |
| Licence | Apache-2.0, like the rest of the repository |

## Status of this document

This is **not** version 1.0 of the specification. It is a draft offered for review. Any part of it
may change. [Section 13](13-path-to-1.0.md) lists what is still missing before a version 1.0 can be
declared, and [Section 14](14-open-questions.md) lists the open questions.

The optical profile described here, FF1 with its revision H, is an **experimental historical**
profile (ADR 0014, section 1). Its identifiers are frozen, so that the released applications and the
recordings stay readable. It is not a standard, it is not a universal profile, and it will not
become the public profile under its present identifiers. The transport of contents (manifest,
records, integrity proofs, fountain code parameters) is **provisional, candidate for the normative
track**.

A **candidate** for the universal profile of version 1.0 was designated on 2026-12-28 and is specified
in [Section 16](16-universal-profile.md). It is neither frozen nor qualified, and no released
application uses it.

No standards body has adopted this document. Implementing it gives no right to the phrase "VORQALUX
compatible", whose use is not yet decided
([Section 11.1](11-conformance.md#111-what-may-be-claimed)).

## Abstract

VORQALUX transfers a file from a screen to a camera, in one direction only, by light. The sender
draws a sequence of images (*states*) that carry coded pieces of the file. A receiver films the
screen, collects enough pieces in any order, rebuilds the file and verifies it with SHA-256 before
delivering it. There is no return channel, no pairing, no acknowledgement and no server: the sender
never learns whether anyone is receiving. This document specifies the content format, the integrity
proofs, the use of the RaptorQ fountain code, the FF1 optical profile, and the behaviour expected of
senders and receivers.

## Contents

| Section | File | Domain (ADR 0017) |
|---|---|---|
| 1. Introduction, conventions, terminology, architecture | [01-introduction.md](01-introduction.md) | all |
| 2. Transport protocol | [02-transport.md](02-transport.md) | DN-1 |
| 3. Contents and manifest | [03-content.md](03-content.md) | DN-2 |
| 4. Reconstruction family: RaptorQ | [04-reconstruction.md](04-reconstruction.md) | DN-3 |
| 5. Optical profile FF1, revision H | [05-optical-ff1.md](05-optical-ff1.md) | DN-4 |
| 6. Sender and receiver capabilities | [06-capabilities.md](06-capabilities.md) | DN-5, DN-6 |
| 7. Receiver behaviour | [07-receiver.md](07-receiver.md) | DN-1 to DN-4 applied |
| 8. Sender behaviour | [08-sender.md](08-sender.md) | DN-1 to DN-4 applied |
| 9. Classification of the delivered content (informative) | [09-delivered-content.md](09-delivered-content.md) | informative |
| 10. Extensibility, versioning and identifier registries | [10-registries.md](10-registries.md) | all |
| 11. Conformance | [11-conformance.md](11-conformance.md) | all |
| 12. Security, safety and intellectual property considerations | [12-considerations.md](12-considerations.md) | all |
| 13. Path to 1.0 (informative) | [13-path-to-1.0.md](13-path-to-1.0.md) | all |
| 14. Open questions (informative) | [14-open-questions.md](14-open-questions.md) | all |
| 15. References | [15-references.md](15-references.md) | |
| 16. Universal profile, revision 1 (candidate) | [16-universal-profile.md](16-universal-profile.md) | DN-4, candidate |
| Annex A. Test values | [annex-a-test-values.md](annex-a-test-values.md) | informative |
| Annex B. Implementation notes | [annex-b-implementation-notes.md](annex-b-implementation-notes.md) | DN-7, informative |
| Annex C. Historical profile P0 | [annex-c-p0.md](annex-c-p0.md) | informative |
| Annex D. Sources of each requirement | [annex-d-sources.md](annex-d-sources.md) | informative |

A one-page summary in French is in [LISEZMOI.fr.md](LISEZMOI.fr.md).

## Authority of this text

This text is meant to be sufficient: an implementer needs no other document of the repository, and
no source code, to build the formats and to know what is required. The external standards that it
uses are listed in [Section 15.1](15-references.md#151-normative-references).

While this is a draft, it can still be wrong. A difference between this text and what the code in
service emits or accepts is **a defect of the draft, to be reported**, not a choice left to the
implementer. Until the report is settled, this decides (ADR 0014, section 3.3):

| Subject | What prevails in the meantime |
|---|---|
| manifest V1, records, Merkle tree, parameters of RaptorQ, packets V1 | the original kit, [`docs/spec/DOSSIER.md`](../DOSSIER.md), and its vectors in [`docs/spec/fixtures/v1.json`](../fixtures/v1.json) |
| FF1 and its revision H | the code in service, at the revision that contains this directory; [Annex D.2](annex-d-sources.md#d2-by-section-the-files-that-prevail) names the files |

A report names the section, the value obtained and the way it was obtained. The differences already
known between the documents of the repository are in
[Section 14.3](14-open-questions.md#143-divergences-between-sources).

## Abbreviations of the repository

| Mark | Meaning |
|---|---|
| ADR | architecture decision record, in `docs/adr/`; the ones used here are listed in [Section 15.2](15-references.md#152-informative-references) |
| DN-n, QP-n | domain of the standard; qualification level of a product or profile (both ADR 0017) |
| CU-n, OU-n | criterion, and point left open, of the future universal profile (ADR 0015) |
| PU-n | session of the qualification plan of the candidate (ADR 0023, section 7) |
| N1 to N8 | levels of interoperability tests (interoperability plan, section 2) |
| DEC-n | decision that belongs to the project owner, or that the owner has delegated |
| IND-..., QUAL-..., REC-... | lines of `docs/backlog.csv` |
