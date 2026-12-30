# 10. Extensibility, versioning and identifier registries

[Contents](README.md) · previous: [9. Classification of the delivered content](09-delivered-content.md) · next: [11. Conformance](11-conformance.md)

## 10.1 State of extensibility

The formats of this draft have **no extension mechanism**. Everything unknown is refused: an unknown
version, flag, family, code or cell, and any reserved octet that is not zero. There is one
refinement: a block of unknown type is refused alone, and the rest of the state is used (TR-8).

For every *future* normative format, ADR 0014 (section 3.1) sets the principle: each flag, type or
extension is declared either **critical** (unknown: clean refusal) or **ignorable** (unknown:
ignored, without effect on decoding), and an unknown type of block is ignored. The candidate
universal profile applies it to its on-screen header
([Section 16.3](16-universal-profile.md#163-on-screen-header)); the format for the manifest is not
written ([Section 13](13-path-to-1.0.md)).

## 10.2 Rules of attribution

These rules come from ADR 0014 (section 2.2). Two of them bind implementations:

**EX-1** (S, R): An implementation MUST NOT use an identifier listed in Section 10.3 with another
meaning, even if the format that defined it is abandoned.

**EX-2** (S): A sender MUST NOT emit a value marked "private use" outside a local test.

The others bind whoever defines a format, not a program; they have no number here, and their place
is in the governance of the protocol ([Section 13](13-path-to-1.0.md)):

- an incompatible change to a format takes a new identifier. Revision H, which kept `0xF1`, predates
  this rule;
- a new octet of version, profile or algorithm never takes the values `0x00` and `0xFF`;
- a future public profile uses none of the spaces that belong to FF1 (flags, cell and code numbers,
  block types);
- an experimental identifier never becomes normative as it is: it receives a new value in a
  normative registry.

## 10.3 Identifiers in service

This table is a copy for the reader. Until public registries exist, the registry is ADR 0014,
section 2, and it prevails. This draft attributes no identifier; the values proposed for the candidate
universal profile are in [Section 16.8](16-universal-profile.md#168-proposed-registries). "In order" means that the smallest
free value is taken first.

| Space | Attributed (frozen) | Experimental | Reserved to the normative track | Private use | Forbidden |
|---|---|---|---|---|---|
| Banner octet 0 | `0x01`, `0x02` (laboratory), `0xF1` (FF1) | `0xF2`-`0xFE`, in order; `0xF2` taken on 2026-12-30 by the trial versions of the candidate universal profile | `0x03`-`0xEF` | `0xF0` | `0x00`, `0xFF` |
| Banner flags | bits 0 to 3; `v = 3` stays refused | bits 4 to 7, in order | none | none | none |
| Cell number (4 bits) | 2, 3, 4, 6, 8, 12 | 5, 7, 9, 10, 11 as pixels; 13, 14 through a table | none | 15 | 0, 1 |
| Code number (4 bits) | 0 to 3; 4 to 6 (experimental codes, below) | 7 to 14, in order | none | 15 | none |
| FF1 block type | 0, 1, 2 | 3-`0xEF`, in order | none | `0xF0`-`0xFE` | `0xFF` |
| Version of "VQ" packets | 1 (P0), 2 (P1), 3 (laboratory) | `0xF0`-`0xFE`, in order | 4-`0xEF` | none | `0x00`, `0xFF` |
| Type of "VQ" packets | 0 to 2 under versions 1 and 2; 3 under version 3 | defined by each experimental version | defined by each normative version | none | none |
| Manifest version | 1 | `0xF0`-`0xFE`, in order | 2-`0xEF` (2 is reserved to manifest V2) | none | `0x00`, `0xFF` |
| Reconstruction family | 1 (RaptorQ) | `0xF0`-`0xFE` | 2-`0xEF` | none | `0x00`, `0xFF` |
| Special chunk index | `0xFFFFFFFF` | none | `0xFFFFFFFE` | none | none |
| Generator condition (`u16`) | `0xF1`; 0-`0xEF` (laboratory) | `0xF2`-`0xFFFF`, in order | none | `0xF0` | none |
| Generator stream | 1 to 5; 16 and above (laboratory) | 6 to 15, in order | none | none | none |
| Domain prefixes of the Merkle tree | `0x00` leaf, `0x01` node, `0x02` padding leaf | | | | any reuse |
| Domain constants of FF1 | `0x5346454353435231` (scrambling), `0x4C44504300000001` (seed of the LDPC codes) | any new, distinct constant | | | any reuse |
| Markers | `DICT_4X4_50`, 0 to 3, for geometry | may be reused for geometry | not to be used to identify a profile | | |

The experimental codes 4, 5 and 6 are LDPC(16512, 12384), LDPC(18040, 14432) and LDPC(19776, 16480).
They have frozen parameters, are refused by default, and are not specified here.

## 10.4 Compatibility commitments

The project owner has committed the VORQALUX receivers (applications and receiving libraries) to go
on reading FF1-H for twelve months after the release of the public profile (ADR 0014, clarification
of 2026-12-20). No date is set for that release, and nothing is promised about how long senders will
go on emitting FF1-H.
