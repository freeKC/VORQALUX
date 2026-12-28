# 5. Optical profile FF1, revision H (DN-4)

[Contents](README.md) · previous: [4. Reconstruction family](04-reconstruction.md) · next: [6. Capabilities](06-capabilities.md)

> **Status of this section: experimental historical profile** (ADR 0014, section 1). The identifiers
> below are frozen with their present meaning. A future public profile will have its own identifiers
> and will not reuse `0xF1`.

FF1 draws black and white cells in a rectangular frame. A state is one image. It repeats, at the top
and at the bottom, a banner that says how to read it. The data cells carry LDPC codewords,
scrambled, and spread over the whole frame by a fixed permutation.

"Revision H" is the name of the extension that allows the type (cell size and code) to change from
one state to the next. A session with one type is identical, octet for octet, to FF1 before revision
H.

## 5.1 Frame

The frame has `L x H` pixels, origin at the top left, `x` to the right, `y` downwards. Every element
is a union of whole pixels. A pixel has one value `v` from 0 to 255: the sRGB code shown on the
three channels (R = G = B = `v`). Only three values are used: 0 (black), 255 (white) and 188
(background).

The module `M` and the cell size `c` are integers, in frame pixels.

**OP-1** (S): The parameters MUST satisfy all of the following:

- `1 <= L <= 8192`, `1 <= H <= 8192`, `6 <= M <= 64`, `L >= 84 * M`, `H >= 30 * M`;
- `c` is one of 2, 3, 4, 6, 8, 12;
- the number of data cells `D` ([Section 5.3](#53-cell-grid)) is at most 4194304 and at least `n`,
  the codeword length of the code used, so that a state has at least one block;
- the code identifier is one of 0, 1, 2, 3.

**OP-2** (S): One frame pixel SHOULD be drawn as exactly one physical pixel of the display, without
scaling, smoothing or added text or graphics inside the frame.

Outside the frame, released senders leave the surface dark and centre the frame.

## 5.2 Fixed elements

**OP-3** (S): The frame MUST be drawn with the elements of the table below, over a background of
value 188.

| Element | Position | Value |
|---|---|---|
| Quiet zones, 4 | squares of side `8M` with top left corner at `(M, M)`, `(L-9M, M)`, `(L-9M, H-9M)`, `(M, H-9M)` | 255 |
| Markers 0, 1, 2, 3 | squares of side `6M`, one inside each quiet zone at distance `M` from its edges, in the same order: top left, top right, bottom right, bottom left | patterns below |
| Banners, 2 | `[10M, 74M) x [2M, 6M)` and `[10M, 74M) x [H-6M, H-2M)` | [Section 5.6](#56-banner) |
| Ramps, 2 | `[10M, L-10M) x [7M, 9M)` and `[10M, L-10M) x [H-9M, H-7M)` | below |
| Rulers, 2 | `[M, 9M) x [10M, H-10M)` and `[L-9M, L-M) x [10M, H-10M)` | below |
| Data zone | `[10M, L-10M) x [10M, H-10M)` | [Section 5.3](#53-cell-grid) |

**Markers.** They are the markers 0 to 3 of the OpenCV dictionary `DICT_4X4_50` ([ArUco]), with a
border of one element. A marker has 6 x 6 elements of side `M`. The outer ring is black. The inner 4
x 4 elements are, row by row from the top, 1 = white (255), 0 = black (0):

| Marker | Row 1 | Row 2 | Row 3 | Row 4 |
|---:|---|---|---|---|
| 0 | `1011` | `0101` | `0011` | `0010` |
| 1 | `0000` | `1111` | `1001` | `1010` |
| 2 | `0011` | `0011` | `0010` | `1101` |
| 3 | `1001` | `1001` | `0100` | `0110` |

The markers give the position and orientation of the frame. They do not identify the profile: P0
uses the same ones.

**Ramps.** Let `w = floor((L - 20M) / 4)` and `o = floor((L - 20M - 4w) / 2)`. Patch `j`, for
`j = 0..3`, covers `x` in `[10M + o + j*w, 10M + o + (j+1)*w)` over the whole height of the ramp.
The patches have the values 0, 0, 255, 255.

**Rulers.** Let `s = floor(8M / 12)` and `o = floor((8M - 12s) / 2)`. With `x0` the left edge of the
ruler, stripe `k`, for `k = 0..11`, covers `x` in `[x0 + o + k*s, x0 + o + (k+1)*s)` over the whole
height of the ruler. Let `q = counter mod 64` and `g = q ^ (q >> 1)` (Gray code). Stripe `2i` is
white when bit `5 - i` of `g` is 1, black otherwise (bit 0 is the least significant). Stripe
`2i + 1` is its complement. Both rulers are identical.

The rulers let a receiver know, for each row of the image, which state it shows. A camera image
often shows two states, one above the other, because the camera and the screen are not synchronised.

**OP-4** (S): Pixels of the frame that no element covers MUST keep the value 188. This includes the
rest of the ramps and rulers beside their patches and stripes, and the rest of the data zone around
the cell grid.

## 5.3 Cell grid

```text
cols = floor((L - 20M) / c)            gx = 10M + floor((L - 20M - cols * c) / 2)
rows = floor((H - 20M) / c)            gy = 10M + floor((H - 20M - rows * c) / 2)
```

Cell `(cx, cy)` covers `[gx + cx*c, gx + (cx+1)*c) x [gy + cy*c, gy + (cy+1)*c)`. It carries one
bit: 1 is drawn 255, 0 is drawn 0.

**Pilots** are the cells with `cx mod 8 = 4` and `cy mod 8 = 4`. There are
`pc = floor((cols + 3) / 8)` pilots per pilot row and `pr = floor((rows + 3) / 8)` pilot rows. The
pilot at `(cx, cy)` has the index `floor(cy / 8) * pc + floor(cx / 8)`.

**Data cells** are all the others, numbered from 0 in row-major order (left to right, then top to
bottom, skipping the pilots). Their number is `D = cols * rows - pc * pr`.

With `n` the codeword length of the code, a state has `B = floor(D / n)` blocks, and `D - B * n`
cells are left for padding bits.

**OP-5** (S): The value of pilot `idx` in the state `counter` MUST be the pilot bit
`P(tag, counter, idx)` of [Section 5.5](#55-pseudo-random-generator).

## 5.4 Sessions and types

The **type** of a state is the pair (`c`, code identifier), written `c<cell>:<code>`; `c2:3` is a
cell of 2 pixels with code 3.

A **single-type session** keeps the same type for all its states. A **mixed session** changes type
from state to state, following a table that repeats with the period `p`.

**OP-6** (S): A mixed session MUST have a period `p` of 16, 32 or 64 states and from 2 to 6 distinct
types. The type of a state MUST depend only on `counter mod p`.

`p` divides 2^32, so the rule holds when the counter wraps. The table that maps residues to types is
not transmitted: a receiver learns it from the banners. How released senders build it is in
[Annex B.2](annex-b-implementation-notes.md#b2-order-of-the-types-in-a-mixed-session).

A receiver cannot tell a mixed session that has shown one type so far from one that would break OP-6
by having a single type: it goes on reading it as a mixed session. When two banners give different
types for the same residue, at least one is wrong or the sender breaks OP-6;
[Annex B.5](annex-b-implementation-notes.md#b5-reading-a-frame) describes what the released
receivers do. A hostile sender could go further, and announce new types without end:

**OP-7** (R): In a mixed session, a receiver MUST NOT use more than 6 distinct types. It MUST ignore
the states of any further type until the session key changes or the emission starts again.

The **session key** decides whether two states belong to the same session:

| Session | Key |
|---|---|
| single-type | `L`, `H`, `M`, `c`, code, flags, tag |
| mixed | `L`, `H`, `M`, flags, tag |

**OP-8** (R): In a mixed session, a receiver MUST NOT treat a change of cell size or code as a new
session, and MUST decode each state that it reads with the type of that state.

A receiver is not bound to read every state: a state that is not read is a loss like any other.

**OP-9** (S): In the course of a session, the counter MUST increase by 1, modulo 2^32, from each
state to the next.

**OP-10** (S): The counter of the first state of an emission SHOULD be drawn at random, or continue
that of the previous emission of the same content.

A state that stays longer on the screen than planned keeps its counter; nothing else changes. If the
frame changes in the course of an emission, because the window has another size for example, `L`,
`H` or `M` changes, and so does the session. The counter may then continue: the tag is the same, and
the receiver keeps its symbols.

## 5.5 Pseudo-random generator

The pilots, the padding bits, the test pattern, the scrambling, the permutation and the LDPC
matrices all derive from the SplitMix64 functions below. All operations are modulo 2^64.

```text
G = 0x9E3779B97F4A7C15

mix64(z):
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
    z = (z ^ (z >> 27)) * 0x94D049BB133111EB
    return z ^ (z >> 31)

word(key, i)   = mix64(key + (i + 1) * G)                 the i-th word of the stream of key, i >= 0

absorb(k, x)   = mix64(k ^ mix64(x + G))

stream_key(tag, counter, stream):
    k = mix64(TAG + G)                                    TAG = the 8 octets of the tag, as a big-endian u64
    k = absorb(k, 0xF1)
    k = absorb(k, counter)
    return absorb(k, stream)
```

A **sequential generator** with seed `s` returns `word(s, 0)`, `word(s, 1)`, and so on. Its function
`below(n)` takes the next word `w` and returns `floor(w * n / 2^64)`, computed on 128 bits.

| Stream | Use | Definition |
|---:|---|---|
| 3 | pilots | `P(tag, counter, idx)`: with `j = 3 * idx`, bit `16 * (j mod 4)` of `word(key, floor(j / 4))` |
| 4 | padding | padding bit `k`: bit `k mod 64` of `word(key, floor(k / 64))` |
| 5 | test pattern | octet `i`: bits `8 * (i mod 8)` to `8 * (i mod 8) + 7` of `word(key, floor(i / 8))` |

`key` is `stream_key(tag, counter, stream)`. Bit 0 is the least significant bit of the word. The
expression for stream 3 is the least significant bit of the 16-bit symbol number `3 * idx` of the
stream, when each word is cut into four symbols, the least significant one first.

## 5.6 Banner

The message has 20 octets:

| Octets | Field |
|---|---|
| 0 | version, `0xF1` |
| 1 | flags |
| 2..3 | `L`, `u16` |
| 4..5 | `H`, `u16` |
| 6 | `M` |
| 7 | type of this state: `c` in the 4 most significant bits, code identifier in the 4 least significant bits |
| 8..11 | counter, `u32` |
| 12..19 | tag |

| Flag bits | Meaning |
|---|---|
| 0 | test pattern ([Section 5.9](#59-test-pattern)) |
| 1 | mixed session |
| 2 and 3 | `v`, the period of a mixed session being `p = 16 * 2^v`; `v = 3` is not allowed; 0 when bit 1 is 0 |
| 4 to 7 | reserved, 0 |

The only valid values of the flags octet are `0x00` (single type), `0x01` (test pattern), and
`0x02`, `0x06`, `0x0A` (mixed, period 16, 32, 64).

The codeword of the banner is the RS(32, 24) codeword
([Section 1.5](01-introduction.md#15-common-functions)) of the 24 octets
`message || CRC32C(message)`. Its 256 bits, numbered from 0, are drawn in 64 x 4 squares of side
`M`: bit `i` is in column `i mod 64` and row `floor(i / 64)` of the banner; 1 is drawn 255, 0 is
drawn 0. The top and bottom banners are identical.

**OP-11** (S): Every state MUST carry both banners, coded as above, and describing this very state.

**OP-12** (R): A receiver MUST NOT use a banner whose RS decoding fails or whose CRC32C is wrong.

**OP-13** (R): A receiver MUST ignore the states of a banner whose octet 0 is not `0xF1`.

**OP-14** (R): A receiver MUST refuse a banner in each of these cases, checked before any allocation
that depends on its fields: flags octet not in the list above; test pattern with a tag that is not
zero; values that break OP-1.

Code identifiers 4, 5 and 6 are experimental, and refused by default by the released receivers.
Identifiers 7 to 15 are not attributed
([Section 10.3](10-registries.md#103-identifiers-in-service)).

**OP-15** (R): A receiver MUST accept every banner that OP-14 does not refuse, whatever its frame,
module, cell size and code, and every mixed session allowed by OP-6. It is not required to resolve
every cell size optically.

"Accept" means that the receiver takes the states of this banner as input. A receiver that is
written for the types and the frames of today's applications only does not satisfy this draft.

A receiver first meets a frame whose `L`, `H` and `M` it does not know. In units of `M`, the top
banner is always at `[10, 74) x [2, 6)`, whatever the frame: this is what allows it to be read
first. [Annex B.5](annex-b-implementation-notes.md#b5-reading-a-frame) gives a method.

## 5.7 Block coding

A block of code `id` turns a payload of `8 + 256 * m` octets into `n` bits.

| Code | `n` | `k` | Rate | `m` | Payload (octets) |
|---:|---:|---:|---:|---:|---:|
| 0 | 18720 | 6240 | 1/3 | 3 | 776 |
| 1 | 16576 | 8288 | 1/2 | 4 | 1032 |
| 2 | 18088 | 10336 | 4/7 | 5 | 1288 |
| 3 | 18576 | 12384 | 2/3 | 6 | 1544 |

**OP-16** (S): Each block `j` (from 0 to `B - 1`) of the state MUST be coded by these steps, in this
order:

1. **Checksum.** The information is `payload || CRC32C(payload)`: `k / 8` octets, taken as `k` bits
   `u[0..k-1]`, most significant bit of each octet first.
2. **LDPC.** Compute `n - k` parity bits: with `m_r = n - k` rows, and `R(r)` the set of information
   columns of row `r` ([Section 5.8](#58-ldpc-codes)),
   `q[r] = q[r-1] ^ (exclusive or of u[v] for v in R(r))`, with `q[-1] = 0`. The codeword is
   `u[0..k-1]` followed by `q[0..n-k-1]`.
3. **Scrambling.** With `TAG` as in Section 5.5,

   ```text
   seed = mix64(TAG ^ mix64((counter << 16) | j))
   key  = mix64(seed ^ 0x5346454353435231)
   ```

   and codeword bit `i` is replaced by its exclusive or with bit `i mod 64` of
   `word(key, floor(i / 64))`.

**Placement.** The bit stream of the state has `D` bits: the `n` bits of block 0, those of block 1,
up to block `B - 1`, then the padding bits `0, 1, ..., D - B*n - 1` of stream 4. Bit `i` of the
stream goes to the data cell number `perm[i]`, where `perm` is the permutation of `0..D-1` built as
follows:

```text
perm = [0, 1, ..., D-1]
gen  = sequential generator with seed 0x4646315045524D31 ^ D
for i = D-1 down to 1:
    j = gen.below(i + 1)
    exchange perm[i] and perm[j]
```

The permutation depends only on `D`. It is the same for all states with the same frame and cell
size, whatever the code.

**OP-17** (S): The bits of the state MUST be placed in the data cells as above, and the padding bits
MUST have the values of stream 4.

**OP-18** (R): A receiver MUST NOT pass a block to the transport unless its CRC32C is right.

The CRC32C is needed because an LDPC decoder can converge to a wrong codeword. A block read with the
wrong tag, counter, block number or type fails this check. The way a receiver decodes, and with
which soft values, is its own affair. A lost block is an erasure that the fountain code fills later.

## 5.8 LDPC codes

The parity-check matrix has `m_r = n - k` rows and `n` columns. Its last `n - k` columns form a
staircase: the parity bit `r` is in rows `r` and `r + 1` (the last one only in the last row); step 2
of OP-16 uses this. Its first `k` columns, the information columns, are built by the algorithm
below. It is completely determined: the same inputs give the same matrix everywhere.

**Column degrees.** Code 0: all `k` columns have degree 4. Codes 1, 2 and 3: columns `0` to
`k/4 - 1` have degree 10, the others degree 3.

**State of the algorithm.**

```text
gen    = sequential generator with seed mix64(0x4C44504300000001 ^ (n << 24) ^ k)
load   = array of m_r zeros                                  information columns already in each row
cap    = ceil((sum of all column degrees) / m_r)
avail  = list [0, 1, ..., m_r - 1]                           rows whose load is below cap
pairs  = empty set of unordered pairs of rows
R(r)   = empty set for each row r
```

**Admissible.** During the construction of a column whose rows chosen so far are `ch`, a row `r` is
admissible if, for every `x` in `ch`: `x != r`, `|x - r| != 1`, and the pair `{x, r}` is not in
`pairs`.

**Construction.** For each information column `v = 0, 1, ..., k-1`, with degree `deg`:

1. Set `ch` to the empty list. Repeat `deg` times:
   1. Make up to 96 draws: `r = avail[gen.below(length of avail)]`; stop at the first admissible
      `r`.
   2. If no draw gave an admissible row, take `st = gen.below(m_r)` and go through the rows
      `st, st+1, ..., st+m_r-1` modulo `m_r`; choose, among the admissible ones, the row with the
      smallest `load`, the first met in case of equality. If there is none, the construction fails.
   3. Append `r` to `ch` and add 1 to `load[r]`.
   4. If `load[r] >= cap` and `r` is in `avail`, remove it **by exchange**: the last element of
      `avail` takes the place of `r`, and the list is shortened by one.
   5. If `avail` is empty, add 1 to `cap` and fill `avail` with all the rows whose load is below
      `cap`, in increasing order.
2. Add to `pairs` every pair of rows of `ch`. Add `v` to `R(r)` for each `r` of `ch`.

For codes 0 to 3, the construction never fails, step 1.2 is used once (code 0, column 6239), and
step 1.5 is never used: the check values below do not test it. The step is given because it is part
of the function in the code.

The order of `avail` matters, because the draws index into it. The two exclusion rules
(`|x - r| != 1` and `pairs`) keep the graph free of cycles of length 4, those through the staircase
included.

**Check values.** Let the matrix be listed row by row, `r = 0..m_r-1`, with the columns of each row
in increasing order, staircase included. Concatenate, for each 1, the row and the column as two
**little-endian** `u32`. The SHA-256 of this string is:

| Code | Ones | Seed of `gen` | SHA-256 |
|---:|---:|---|---|
| 0 | 49919 | `0x24e19996fd280f88` | `770a63b0a74a9e8ff5353f7d7810f15ef6b37e87de987d81383830db68584fd0` |
| 1 | 55943 | `0xad85e732ae89665e` | `dbefb1dea0522b6dc3bfa492f93c52cfa3fc8556287b514f871030e8aefb2ae0` |
| 2 | 64599 | `0xd922993d5c38e6d1` | `8fe0edb5c6667d5cc6815dff475de8ed8e77083541a4683b350b9717984799dd` |
| 3 | 71207 | `0xd86c778390e0b512` | `508fcfc229ff917a0cd2d200fe894b2b4d5f0e144c254e25014596ce0da05090` |

**OP-19** (S, R): An implementation MUST use matrices that give these check values.

The matrices are not yet published as data files ([Section 13](13-path-to-1.0.md)).
[Annex A.7](annex-a-test-values.md#a7-format-of-the-vector-files) says where codeword examples are,
and how to read them.

## 5.9 Test pattern

A session whose flags octet is `0x01` carries no content. The payload of block `j` of the state
`counter` is a header of block type 2, with ESI field 0 and the counter in the chunk field, followed
by `256 * m` octets: octet `i` of these is the octet `j * 256 * m + i` of stream 5. A receiver can
compute them and count its errors.

**OP-20** (S): In a test pattern session, the tag MUST be zero, all states MUST have the same type,
and the payloads MUST be those defined above.

**OP-21** (R): A receiver MUST NOT take any content, manifest or symbol from a session in test
pattern mode.

## 5.10 Capacity

A state carries `B * m` cases, one of which holds the manifest when block 0 has type 1
([Section 8.3](08-sender.md#83-emission)), hence `B * m - 1` symbols. Examples, computed from the
formulas above:

| Frame, `M` | Type | `D` | Pilots | `B` | Padding bits | Symbols |
|---|---|---:|---:|---:|---:|---:|
| 3200 x 2000, 20 | `c2:3` | 1102500 | 17500 | 59 | 6516 | 353 |
| 3200 x 2000, 20 | `c2:2` | 1102500 | 17500 | 60 | 17220 | 299 |
| 3200 x 2000, 20 | `c2:0` | 1102500 | 17500 | 58 | 16740 | 173 |
| 3200 x 2000, 20 | `c4:3` | 275650 | 4350 | 14 | 15586 | 83 |
| 3200 x 2000, 20 | `c6:0` | 122042 | 1914 | 6 | 9722 | 17 |
| 1920 x 1080, 20 | `c2:3` | 254410 | 3990 | 13 | 12922 | 77 |
| 1920 x 1080, 20 | `c4:3` | 63613 | 987 | 3 | 7885 | 17 |
| 1920 x 1080, 20 | `c6:0` | 28141 | 448 | 1 | 9421 | 2 |

At `M = 20`, the cell of 8 pixels has no block on 1920 x 1080 (`D` = 15886), and the cell of 12
pixels none on 2560 x 1440 (`D` = 15238).

These are numbers of symbols shown. They are not reception rates.
