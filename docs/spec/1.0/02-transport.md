# 2. Transport protocol (DN-1)

[Contents](README.md) · previous: [1. Introduction](01-introduction.md) · next: [3. Contents and manifest](03-content.md)

The transport carries two things: the manifest, and numbered symbols of numbered chunks. In FF1 the
unit of transport is the payload of one block. The V1 packets of the historical profile P0 are in
[Annex C](annex-c-p0.md). A single transport unit common to all profiles does not exist yet
([Section 13](13-path-to-1.0.md)).

## 2.1 Tag

The tag is the first 8 octets of `manifest_id` ([Section 3.3](03-content.md#33-identity)). It is a
short index, not a proof: the data are bound to the manifest by the Merkle proofs and by the final
SHA-256. In FF1 the tag is not repeated in each block; it is in the banner of the state, and it
seeds the scrambling ([Section 5.7](05-optical-ff1.md#57-block-coding)).

**TR-1** (S): The tag announced for a content MUST be the first 8 octets of the SHA-256 of the
manifest carried in the same session.

The all-zero tag is reserved for the test pattern. A content whose manifest happened to give this
tag could not be transferred with FF1; the probability is 2^-64.

**TR-2** (R): A receiver MUST refuse every block of a state whose tag is all zeros.

## 2.2 Block payload

The payload of a block has `8 + 256 * m` octets. The number of cases `m` depends only on the LDPC
code of the state: codes 0, 1, 2 and 3 have 3, 4, 5 and 6 cases respectively.

| Octets | Size | Field |
|---|---:|---|
| 0 | 1 | block type |
| 1..3 | 3 | ESI of the first symbol, `u24` |
| 4..7 | 4 | chunk index, `u32` |
| `8 + 256*i` to `8 + 256*i + 255` | 256 | case `i`, for `i = 0..m-1` |

| Block type | Name | Content of the cases |
|---:|---|---|
| 0 | data | symbols with ESI `e, e+1, ..., e+m-1` of the chunk, `e` being the ESI field |
| 1 | manifest and data | case 0: the manifest; cases 1 to `m-1`: symbols with ESI `e, ..., e+m-2` of the chunk |
| 2 | padding | nothing for the transport |

**TR-3** (S): A sender MUST lay out every block payload as in the two tables above.

A block may carry source symbols and repair symbols together, when its series of ESIs crosses `K`
([Section 4.3](04-reconstruction.md#43-from-esi-to-symbol)). This differs from the encoding packets
of [RFC6330], section 4.4.2, which contain only the ones or only the others; a library that enforces
that rule has to be fed symbol by symbol.

**Manifest only.** A block of block type 1 whose chunk index is `0xFFFFFFFF` carries the manifest
and no symbol. Released senders use it when a bounded emission has nothing left to send.

**TR-4** (S): A sender MUST use only the block types 0, 1 and 2.

**TR-5** (S): In a block of block type 0 or 1 other than "manifest only", the chunk index MUST be
lower than the chunk count of the manifest, and the ESI of the last symbol carried MUST NOT exceed
`0xFFFFFF`.

**TR-6** (S): In a "manifest only" block, the ESI field and the cases 1 to `m-1` MUST be zero.

**TR-7** (S): In a block of block type 2 of a content session, all octets after the first MUST be
zero.

**TR-8** (R): A receiver MUST refuse a block whose block type is not 0, 1 or 2, and MUST go on
processing the other blocks of the same state.

**TR-9** (R): A receiver MUST refuse a block of block type 0 or 1 that announces an ESI above
`0xFFFFFF` for any of its symbols.

This check covers every case the block type can carry: `m` symbols for block type 0 and `m - 1` for
block type 1, "manifest only" included.

**TR-10** (R): A receiver MUST refuse a block of block type 0 whose chunk index is `0xFFFFFFFF`,
and, once the manifest of the tag is known, any block of block type 0 or 1 whose chunk index is not
lower than the chunk count, "manifest only" blocks excepted. It MUST NOT use symbols that it kept
before knowing the manifest and whose chunk index proves too high. It MAY use the manifest carried
by a block refused for its chunk index.

**TR-11** (R): A receiver MUST ignore the ESI field, the chunk field and the cases of a block of
block type 2, and the cases 1 to `m-1` of a "manifest only" block.

## 2.3 Manifest reception

**TR-12** (R): Before using a manifest, a receiver MUST check that the first 8 octets of its SHA-256
are equal to the tag of the state that carried it, and that it satisfies
[Section 3.2](03-content.md#32-manifest-v1). A manifest that fails is refused.

**TR-13** (R): When two valid manifests with different `manifest_id` have the same tag, a receiver
MUST stop attaching symbols of this tag to either of them.

The released receivers then set the tag aside until the receiver is opened again: they drop the
symbols of this tag that were waiting for a manifest, put a reception in progress under this tag in
error, and keep nothing more for it.

## 2.4 Symbol identity

A symbol is identified by (`manifest_id`, chunk index, ESI). The position in the image, the state,
the type of the state and the time of reception take no part in this identity. Two senders that emit
the same content under the same name with the same parameters produce the same manifest, and
therefore interchangeable symbols.

**TR-14** (R): A receiver MUST accept symbols in any order, with any gaps and repetitions, and MUST
NOT depend on having seen a particular state.

**TR-15** (R): When two received copies of the same symbol differ, a receiver MUST NOT treat either
of them as correct because it came first. It MUST NOT use either copy unless further copies, or the
check of the record (CM-7), distinguish them.

A corrupted symbol that passed the CRC32C is rare but possible.
[Annex B.4](annex-b-implementation-notes.md#b4-corrupted-symbols) describes how the released
receivers arbitrate. The verification of the record is what protects the content in the end.

## 2.5 Symbols received before the content is accepted

Symbols may arrive before their manifest, or before the user has agreed to receive the content. A
receiver may keep them, so as not to lose the first seconds.

**TR-16** (R): The memory used for symbols whose manifest is not yet validated, or whose content is
not yet accepted, MUST be bounded by a limit that does not depend on received data.

**TR-17** (R): For FF1, this limit SHOULD be 32 MiB, and symbols held for more than 30 seconds
SHOULD be discarded.
