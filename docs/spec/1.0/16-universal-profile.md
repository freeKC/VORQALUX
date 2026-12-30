# 16. Universal profile, revision 1 (candidate)

[Contents](README.md) · previous: [15. References](15-references.md) · next: [Annex A](annex-a-test-values.md)

> **Status of this section: candidate, not frozen, not qualified, not in service.** It specifies the
> profile designated as candidate by
> [ADR 0023](../../adr/0023-designation-du-profil-universel-candidat.md) on 2026-12-28. No released
> application emits or reads it. Its format is written in the engine since 2026-12-30, under trial
> identifiers (UP-15) that no sender and no receiver uses. Every **normative** value below is **proposed, not
> attributed**; only the trial values `0xF2` and `0xC0` are recorded, in ADR 0014. Any part may
> change until the qualification of ADR 0015 is passed; items marked *provisional* are the most
> likely to change.

This section comes after the references so that the numbers of the existing sections stay valid.

## 16.1 Purpose and principle

A flow of this profile can be read by every conforming receiver, weak or strong, at the same time
and without any return channel. It contains states of two kinds:

- states of the **universal type**: large cells and the strongest code. They carry the manifest and
  the whole content. A receiver that reads nothing else can rebuild the content;
- states of **fast types**: smaller cells or weaker codes. They carry other symbols of the same
  content. A receiver that resolves them finishes sooner.

The sender chooses the frame, the universal type and its share from its own display alone (TX-2). The
fast types are those of the default settings of the released applications. The universal type has
cells of 8, 6 or 4 pixels according to the size of the frame, always with the strongest code.

## 16.2 Force and scope of the requirements

The requirements `UP-n` bind only an implementation that claims to implement this candidate. They
add nothing to what Section 5 requires for FF1.

Unless this section says otherwise, the following apply as they are:

| Applies | Remark |
|---|---|
| Sections 2, 3 and 4 | transport, contents, manifest V1, reconstruction family 1. The choice of a mandatory family for 1.0 is open ([Section 13.2](13-path-to-1.0.md#132-item-by-item), item 4) |
| Sections 5.1 to 5.3 | frame, fixed elements, cell grid; the universal profile has its own limits on types (16.4) |
| Sections 5.7 and 5.8 | block coding, placement and LDPC matrices, with the constants of 16.6 |
| Sections 7, 8 and 12 | behaviour of receivers and senders, considerations |

Sections 5.4, 5.5, 5.6 and 5.9 are replaced by 16.3 to 16.6. There is no test pattern.

**UP-1** (S, R): An implementation of this candidate MUST satisfy the requirements of Sections 1, 2,
3, 4, 7, 8, 10 and 12 for its role, and OP-1 to OP-5 and OP-16 to OP-19, with the replacements
stated in this section.

## 16.3 On-screen header

The header takes the place of the FF1 banner: same position, same 256 squares, same coding (RS(32,
24) codeword of the 20 octets followed by their CRC32C, [Section 5.6](05-optical-ff1.md#56-banner)).

| Octets | Field |
|---|---|
| 0 | header version, `0x03` |
| 1 | profile identifier, `0x01` |
| 2 | revision of the profile in the 4 most significant bits: 1; flags in the 4 least significant bits |
| 3..6 | `u32`: `((L - 1) << 19) \| ((H - 1) << 6) \| (M - 1)` |
| 7 | bit 7: 1 when this state is of the universal type of the session; bits 0 to 6: type number (16.4) |
| 8..11 | counter, `u32` |
| 12..19 | tag |

| Flag bits | Class | Meaning in revision 1 |
|---|---|---|
| 3 and 2 | critical | none; 0 |
| 1 and 0 | ignorable | none; 0 |

The **profile identifier** says which rules apply. The **revision** counts compatible additions. An
incompatible change takes a new profile identifier.

**UP-2** (S): Every state MUST carry this header in both banner positions, describing this very
state, with the flags set to 0.

**UP-3** (R): A receiver MUST NOT use a header whose RS decoding fails or whose CRC32C is wrong, and
MUST ignore the states whose header version or profile identifier it does not implement.

**UP-4** (R): A receiver MUST ignore the states of a header that has a critical flag it does not
know, or the revision 0 or 15, which are forbidden (16.8). It MUST NOT refuse a state because of an
ignorable flag that it does not know, or because the revision, from 1 to 14, is higher than the one
it implements.

The fields are checked in this order, and nothing after the first failure is interpreted: header
version, profile, revision, critical flags, type number, bit 7 of octet 7, then the dimensions of
UP-6. A critical flag may change the meaning of every field that follows it.

**UP-5** (R): A receiver that meets a header version, a profile, a critical flag or a universal type
that it does not implement SHOULD tell the user that the signal comes from a version it cannot read.

**UP-6** (R): A receiver MUST refuse a header, before any allocation that depends on its fields,
when `L`, `H`, `M` and the cell size of the type break OP-1. The list of cells and codes of OP-1 is
replaced by the table of 16.4.

The octet 0 separates this profile from FF1 (`0xF1`). A receiver of both reads the banner once and
applies one set of rules or the other.

## 16.4 Types

| Type number | Type | Use |
|---:|---|---|
| `0x01` | `c2:3` | fast |
| `0x02` | `c2:2` | fast |
| `0x03` | `c4:3` | fast |
| `0x10` | `c6:0` | universal |
| `0x11` | `c4:0` | universal |
| `0x12` | `c8:0` | universal |

The notation is that of [Section 5.4](05-optical-ff1.md#54-sessions-and-types). `0x13` is reserved
for cells of 12 pixels with code 0.

**UP-7** (S): A session MUST have exactly one universal type, `0x10`, `0x11` or `0x12`, chosen by
16.5. Bit 7 of octet 7 MUST be 1 in all its states and 0 in all others. The other states MUST have
types `0x01`, `0x02` or `0x03`.

**UP-8** (R): A receiver MUST accept the three universal types on every frame and module that OP-1
allows, whether or not 16.5 would have chosen them, and MUST be able to rebuild a content from the
states of the universal type alone. As in OP-15, it is not required to resolve every cell size
optically.

**UP-9** (R): A receiver MUST ignore a state whose type number it does not implement, and a state
whose bit 7 contradicts the table above. It MUST go on with the other states of the session. Reading
the fast types is optional.

A state that is ignored is a loss like any other. New fast types can therefore be added by a
revision without excluding older receivers.

## 16.5 Frame, share and order of the states

Notation: `B` is the number of blocks of a state of the universal type on the frame `L x H` with
module `M` ([Section 5.3](05-optical-ff1.md#53-cell-grid)); `S` is the number of symbols that such a
state carries on average, which is `3 * B - 1` when every state carries the manifest; `kU` is the
number of residues, among the 16 of `counter mod 16`, that have the universal type; `f` is the
nominal number of states per second; `e = min(L, H)`; `Mh = min(20, max(6, ceil(e / 100)))` and
`Ml = min(20, max(6, floor(e / 100)))`.

**UP-10** (S): The universal type MUST be the first of this list for which `M` = `Mh` or `M` = `Ml`
gives the required number of blocks, and gives at least one block to every fast type of the session,
within the limits of OP-1:

1. `c8:0` with `B >= 3`;
2. `c6:0` with `B >= 2`;
3. `c4:0` with `B >= 2`.

The module MUST be the one of the two that needs the smaller `kU` in the table of recommended
programs below, and `Mh` in case of equality. If the list gives nothing, the frame is outside this
profile. *Provisional*: modules other than 20 have not been filmed.

**UP-11** (S): The type of a state MUST depend only on `counter mod 16`. `kU` MUST be at least 4 and
MUST satisfy `kU * S * f / 16 >= 48`; and no residue modulo 4 may hold more than `ceil(kU / 4)` of
the universal states. *Provisional*: the share is a decision of the project owner, to be settled after
the physical results (ADR 0015, OU-4).

The minimum of 4 is a choice, not a consequence of the floor: on frames with more than 4 blocks the
bound alone would allow fewer. Four states can be placed on the four residues modulo 4.

`kU` = 16, a session without fast types, is allowed. The bound means that the universal type carries at
least 48 symbols per second. The rule on residues helps a camera of 15 images per second in front of
20 states per second: it misses one state out of four, always of the same residue when the two rates
hold. It does not make such a camera meet the admission rule of ADR 0015 (16.11).

**UP-12** (S): Each state SHOULD stay on the screen for 50 ms, converted into a whole number of
refreshes: the nearest one if it differs by less than 0.02 refresh, otherwise the next one above. At
60.02 Hz this gives 3 refreshes, not 4.

**UP-13** (S): The counter MUST increase by 1, modulo 2^32, from each state to the next, and its
first value SHOULD be drawn at random.

TX-5 applies to every type of the session, the universal type included. The session key is (`L`,
`H`, `M`, profile identifier, revision, critical flags, tag). The ignorable flags are not part of it:
an ignorable flag that changes from one state to the next does not split the session, and is
interpreted state by state.

**Recommended programs**, for a manifest in every state and at least 17.5 states per second. `U` is
the universal type, `A` = `c2:3`, `B` = `c2:2`, `C` = `c4:3`; the residues go from 0 to 15.

| Blocks of the universal type | `kU` | Types of the residues 0 to 15 |
|---|---:|---|
| 4 or more | 4 | U U B C C A U B A C A U B A C A |
| 3 | 6 | U B U C U A B U C A U B A U C A |
| 2 | 9 | U U B U C U U A U B U C U A U A |

A receiver learns this order from the headers; it does not need the table. Displays of 48, 50 and 85
Hz give 16 to 17 states per second: there, `kU` has to be one more with 2 blocks and with 4 blocks.

**Results on common frames** (computed; symbols shown, not reception rates):

| Frame | `M` | Universal type | `B` | `S` | `kU` | Symbols of the universal type per second, at 20 states per second |
|---|---:|---|---:|---:|---:|---:|
| 3200 x 2000 | 20 | `c8:0` | 3 | 8 | 6 | 60 |
| 3184 x 1650 | 17 | `c8:0` | 3 | 8 | 6 | 60 |
| 2560 x 1440 | 15 | `c6:0` | 3 | 8 | 6 | 60 |
| 1424 x 3104 | 15 | `c6:0` | 4 | 11 | 4 | 55 |
| 1920 x 1080 | 11 | `c6:0` | 2 | 5 | 9 | 56.25 |
| 1080 x 1920 | 11 | `c6:0` | 2 | 5 | 9 | 56.25 |
| 1600 x 900 | 9 | `c4:0` | 3 | 8 | 6 | 60 |
| 1366 x 768 | 8 | `c4:0` | 2 | 5 | 9 | 56.25 |
| 1280 x 720 | 8 | `c4:0` | 2 | 5 | 9 | 56.25 |
| 1264 x 704 | 7 | `c4:0` | 2 | 5 | 9 | 56.25 |

**Extent.** In 16:9, frames from 1208 x 680 up to 5120 x 2880 are inside the profile; 1024 x 576 and
640 x 480 are outside. Beyond about 5120 x 2880, the cells of 2 pixels exceed the limit of OP-1: a
sender has to use a smaller frame, as the released senders do
([Annex B.3](annex-b-implementation-notes.md#b3-fitting-the-frame-to-a-surface)). On a surface outside
the profile, a sender does not emit this profile; ADR 0023 (section 6) proposes to emit FF1 there as
long as receivers read it.

## 16.6 Constants

This profile uses none of the pseudo-random constants of FF1. Each new one is the value of eight
ASCII characters read as a big-endian `u64`.

| Constant | Characters | Value | Replaces |
|---|---|---|---|
| `GEN` | `UP01GEN1` | `0x5550303147454E31` | `0xF1` in `stream_key` ([Section 5.5](05-optical-ff1.md#55-pseudo-random-generator)) |
| `SCR` | `UP01SCR1` | `0x5550303153435231` | `0x5346454353435231` in step 3 of OP-16 |
| `PRM` | `UP01PRM1` | `0x5550303150524D31` | `0x4646315045524D31` in the seed of the permutation |

The streams keep their numbers and their meaning: 3 for the pilots, 4 for the padding bits, as in
Section 5.5.

**UP-14** (S, R): An implementation MUST use these constants in place of those of FF1.
The LDPC matrices are the ones of [Section 5.8](05-optical-ff1.md#58-ldpc-codes), identified by
their digests.

## 16.7 Block kinds

The payload of a block has the layout of [Section 2.2](02-transport.md#22-block-payload). Its first
octet is a **block kind**, in a registry that belongs to this profile. The kinds 0 (data), 1
(manifest and data) and 2 (padding) have the meaning given in Section 2.2 to the block types of the
same number. TR-3 to TR-11 apply; an unknown kind is ignored as in TR-8. A future manifest V2 (ADR
0016) would use the chunk index already reserved for it, or a new kind.

## 16.8 Proposed registries

| Registry | Normative values | Experimental | Private use | Forbidden |
|---|---|---|---|---|
| Header version (octet 0; space shared with the FF1 banner, [Section 10.3](10-registries.md#103-identifiers-in-service)) | `0x03` proposed; `0x04`-`0xEF` free | `0xF2`-`0xFE` | `0xF0` | `0x00`, `0xFF` |
| Profile identifier | `0x01` proposed; `0x02`-`0xBF` free | `0xC0`-`0xDF` | `0xE0`-`0xEF` | `0x00`, `0xF0`-`0xFF` |
| Revision | 1 proposed; 2 to 14 free | none | none | 0, 15 |
| Type number of profile `0x01` | table of 16.4; `0x13` reserved | `0x60`-`0x6F` | `0x70`-`0x7E` | `0x00`, `0x7F` |
| Block kind of profile `0x01` | 0, 1, 2 proposed; 3-`0xEF` free | none | `0xF0`-`0xFE` | `0xFF` |

`0xF1` appears in none of them, except as the frozen value of FF1 in octet 0.

**UP-15** (S): Until the profile is frozen, a sender MUST NOT emit header version `0x03` or profile
identifier `0x01`. Trial versions use `0xF2` and `0xC0`, recorded in ADR 0014 on
2026-12-30 with the code that uses them. The type numbers, the block kinds and the constants of 16.6
are the same under the trial values.

## 16.9 Example values

Computed by one program
([`candidat.py`](../../../research/reports/data/profil_universel/candidat.py)), which first finds
again two banners and one generator key of
[Annex A.8](annex-a-test-values.md#a8-ff1-computed-by-several-independent-programs). A second program,
written separately for a review of this section and kept outside the repository, gives the same values.
Since 2026-12-30 the engine finds them again too
(`crates/vq-ff1/tests/universal_candidate.rs`): the same 20 octets except the first two, which are
`0xF2` and `0xC0` in the trial versions, and the CRC32C and parity below once `0x03` and `0x01` are put
back. Tag `3cae81ac4aa00539`.

| State | Header message | CRC32C | Parity |
|---|---|---|---|
| 3200 x 2000, `M` 20, `c8:0` universal, counter 0 | `03011063f9f3d392000000003cae81ac4aa00539` | `1d23cc38` | `aaa5622af411fac1` |
| 3200 x 2000, `M` 20, `c2:3`, counter 1 | `03011063f9f3d301000000013cae81ac4aa00539` | `a3c4a584` | `a2183d46b8a10f50` |
| 1280 x 720, `M` 8, `c4:0` universal, counter 2 | `03011027f8b3c791000000023cae81ac4aa00539` | `07ec5817` | `084cbfb3df58153d` |

For counter 0: `stream_key` is `0x985215f319f210d7` for stream 3 and `0xb35161efefab3111` for stream
4; the first 16 pilot values are `0001011011101110` and the first 16 padding bits
`1000100000011101`; for block 0, `seed` is `0xd6bcb8df629aa3eb` and `key` is `0x82979e89ae9ddb73`.

First values of the permutation: 4512, 6948, 51110, 65750 for `D` = 68900 (3200 x 2000, `M` 20,
`c8:0`); 26537, 10460, 33150, 17983 for `D` = 38605 (1280 x 720, `M` 8, `c4:0`).

## 16.10 Coexistence with FF1

The manifest, the tag, the symbols and their identity (TR-14) are the same in both profiles. A
receiver can therefore complete with one profile a content that it began with the other. This
property follows from the formats; it has not been tested.

A released receiver that is not in a session ignores the states of this profile (OP-13): it proposes
nothing and writes nothing, but does not say why. A receiver that is **already in an FF1 session** of the
same frame and module does not follow OP-13 to the letter: it keeps the session and tries to decode the
states of this profile one after the other, with no limit found (878 states out of 880, 44 seconds; test
without optics, on the source of 2026-12-30). It gets no block from them, because the constants of 16.6
and the CRC32C of the blocks refuse them; octet 0 alone would not protect it. A receiver of both profiles
will have to leave the FF1 session when it reads the header of another profile; that requirement will be
numbered with the code that meets it (backlog IND-I8-05). **An older receiver therefore cannot read a sender of this profile**: the
compatibility holds only from old senders to new receivers. The order planned by ADR 0023 is: receivers that read both, then
senders. The commitment of [Section 10.4](10-registries.md#104-compatibility-commitments) on reading
FF1-H starts at the release of the frozen profile, not at this candidate.

## 16.11 What is not established

| Point | State |
|---|---|
| Any physical reception of this candidate | NOT RUN |
| `c8:0` on a frame of 3200 x 2000, in the form of FF1 | at most 5 blocks lost out of 783 on one phone, in real time at 1280 x 720, with the present default threshold of ruler purity (0.70); captures at 640 x 360 lost 3.7 to 19.5 %, and two of them none when decoded again with the present default settings (diagnostic, off line) |
| `c6:0` in a capture of 640 x 360 | no trial. On a frame of 3200 x 2000 its cell would have 1.08 pixel: the reason for `c8:0` there |
| Universal type read by a webcam with few enough losses | losses of 4.0 to 15.5 % on `c6:0` of FF1, **counted on the states seen only**, for a limit of 2 % in ADR 0015 (CU-2); outside any protocol |
| `c4:0` on a frame of 1280 x 720 | not tried; one webcam read no `c4:0` block of a phone frame of 2938 x 1344 |
| Modules other than 20 | not filmed |
| Camera of 15 images per second | it never sees a quarter of the states of 50 ms. The admission rule of ADR 0015 allows 10 % of losses: no type can be admitted there. A content can still be rebuilt |
| Frames larger than 3200 x 2000 | not filmed; the cells of `c8:0` become small in proportion |
| Visual comfort | not evaluated. Large cells leave the fine-pattern exception of WCAG first, and small frames have 9 universal states out of 16 |

The criteria, session by session, are in ADR 0023, section 7. Its section 7.4 says in advance how the
results of the first sessions would change the list of UP-10.
