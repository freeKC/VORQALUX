# 3. Contents and manifest (DN-2)

[Contents](README.md) · previous: [2. Transport protocol](02-transport.md) · next: [4. Reconstruction family](04-reconstruction.md)

## 3.1 Chunks

A content of `S` octets is cut into `C = max(1, ceil(S / 262144))` chunks. Chunk `i` holds the
octets `262144 * i` to `min(S, 262144 * (i + 1)) - 1`. All chunks are full except possibly the last
one. An empty content has one chunk of length 0.

**CM-1** (S): `C` MUST NOT exceed `0xFFFFFFFE`. The largest content is therefore
`0xFFFFFFFE * 262144` = 1125899906318336 octets.

## 3.2 Manifest V1

The manifest has exactly 256 octets.

| Offset | Size | Field | Value |
|---:|---:|---|---|
| 0 | 8 | magic | ASCII `VORQALUX` |
| 8 | 1 | manifest version | 1 |
| 9 | 1 | reconstruction family | 1 (RaptorQ, [Section 4](04-reconstruction.md)) |
| 10 | 2 | reserved | 0 |
| 12 | 8 | content size `S`, `u64` | |
| 20 | 4 | chunk size, `u32` | 262144 |
| 24 | 2 | symbol size `T`, `u16` | 256 |
| 26 | 4 | chunk count `C`, `u32` | `max(1, ceil(S / 262144))` |
| 30 | 32 | SHA-256 of the content | |
| 62 | 32 | Merkle root ([Section 3.4](#34-merkle-tree)) | |
| 94 | 2 | name length `N` in octets, `u16` | 0 to 128 |
| 96 | 128 | name, UTF-8 in Unicode normalization form C, then zeros | |
| 224 | 32 | reserved | 0 |

**CM-2** (S): A sender MUST write the manifest exactly as in the table above, with every reserved
octet and every octet after the name set to zero.

**CM-3** (S): The name MUST be valid UTF-8 ([RFC3629]), in normalization form C ([UAX15]), at most
128 octets long, without the character U+0000.

No version of Unicode is fixed for form C ([OQ-7](14-open-questions.md#142-points-not-established)).
The result does not depend on the version for a name whose characters were all assigned in the
oldest version concerned; only recent characters could make two implementations disagree, and the
receiver would then refuse the manifest (CM-4).

**CM-4** (R): A receiver MUST refuse a manifest if any of the following holds: wrong magic; version
other than 1; family other than 1; a reserved octet not zero; chunk size other than 262144; symbol
size other than 256; `C` different from the value computed from `S`, or above `0xFFFFFFFE`; `N`
above 128; an octet not zero between the end of the name and offset 224; a name that breaks CM-3.

The encoding is canonical: a manifest that is accepted can be written again octet for octet from its
fields.

**CM-5** (R): A receiver MAY refuse a content larger than a limit of its own, before allocating or
writing anything for it. Released receivers use 100 GiB by default.

The manifest carries the size, the name and the SHA-256 of the content in clear. It does not
identify the sender.

## 3.3 Identity

```text
manifest_id = SHA256(the 256 octets of the manifest)
tag         = manifest_id[0..7]
```

The manifest depends only on the content and its name. The same content sent under the same name by
two senders has the same `manifest_id`; under two names it has two different ones.

## 3.4 Merkle tree

Let `d = ceil(log2(C))`, with `d = 0` when `C = 1`. The tree is complete, with `2^d` leaves.
`u32(x)` is the 4-octet big-endian encoding of `x`, and `len(i)` the real length of chunk `i`.

```text
leaf(i)            = SHA256(0x00 || u32(i) || u32(len(i)) || octets of chunk i)      for 0 <= i < C
leaf(i)            = SHA256(0x02 || u32(i))                                          for C <= i < 2^d
node(left, right)  = SHA256(0x01 || left || right)
```

The Merkle root is the root of this tree; when `C = 1` it is `leaf(0)`.

The proof of chunk `i` is the list of the `d` sibling hashes met on the way from the leaf to the
root, lowest level first. To verify a proof:

```text
h = leaf(i); p = i
for each sibling s of the proof, in order:
    h = node(s, h) if p is odd, else node(h, s)
    p = p >> 1
valid if p == 0 and h == Merkle root
```

The construction is specific to VORQALUX. It is not compatible with that of [BEP52].

## 3.5 Record

The record of chunk `i` is the object protected by the fountain code:

```text
record(i) = octets of chunk i || zeros up to 262144 octets || proof of chunk i (32 * d octets)
F = 262144 + 32 * d          length of every record of the content, the last one included
```

There is no header and no length field: the length of the chunk comes from the manifest.

**CM-6** (S): The object that a sender gives to the fountain code for chunk `i` MUST be `record(i)`
as defined above. In particular, every octet between the end of the chunk and octet 262144 MUST be
zero.

**CM-7** (R): Before using the octets of a chunk, a receiver MUST verify its Merkle proof up to the
root of the manifest, with the chunk index and the chunk length that follow from the manifest.

**CM-8** (R): A receiver MUST refuse a reconstructed record in which an octet that it received or
decoded between the end of the chunk and octet 262144 is not zero.

The leaf commits only to the real octets of the chunk. Without CM-8, the padding could carry
unnoticed data. [Section 7.5](07-receiver.md#75-small-contents) states which zeros a receiver may
take as known without receiving them.

## 3.6 Final verification

**CM-9** (R): A receiver MUST compute the SHA-256 of the whole reconstructed content and compare it
with the manifest. It MUST NOT deliver the content if they differ.

This check is required even when every chunk has a valid proof: a sender can write a manifest whose
SHA-256 does not match its Merkle root.

## 3.7 Cleaned name

This section defines a function of a name. [Section 8.2](08-sender.md#82-preparation) uses it to
shorten a name, [Section 9](09-delivered-content.md) to recognise a text, and the released receivers
to name the delivered file (RX-15). RX-15 leaves the function free. The two other uses rely on this
exact one, so that two programs find the same result.

The steps are applied in this order. "White space" is the Unicode property `White_Space`.

1. Remove the control characters (Unicode category Cc), and the invisible formatting characters
   U+00AD, U+061C, U+180E, U+200B-200F, U+202A-202E, U+2060-2064, U+2066-2069, U+FEFF, U+FFF9-FFFB.
   Replace each of `< > " | ? *` by `_`.
2. Cut at `/`, `\` and `:`. Remove the dots and white space at both ends of each part, drop the
   empty parts, and join the others with `_`.
3. Reduce each run of dots to one dot. Remove the dots and white space at both ends.
4. If the part before the first dot is a device name of Windows, add `_` in front. Those names are
   `CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`, `CLOCK$`, `COM0` to `COM9`, `LPT0` to `LPT9`,
   and `COM`, `LPT` followed by a superscript 1, 2 or 3; ASCII case is ignored, and so are trailing
   spaces of this part.
5. If more than 128 octets of UTF-8 are left, let `ext` be the end of the name from its last dot,
   dot included. If this dot is not the first character and `ext` has at most 32 octets, cut what
   precedes `ext` to at most `128 - len(ext)` octets on a character boundary, remove the dots and
   white space at both ends of that part, and put `ext` back. Otherwise cut the whole name to 128
   octets on a character boundary. In both cases, remove the dots and white space at both ends of
   the result.
6. If nothing is left, the result is `vorqalux_received.bin`.

The function does not normalize to form C. Examples: `../../foo` gives `foo`; `C:\x` gives `C_x`;
`.txt` gives `txt`.
