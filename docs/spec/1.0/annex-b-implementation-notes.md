# Annex B. Implementation notes (DN-7)

[Contents](README.md) · previous: [Annex A](annex-a-test-values.md) · next: [Annex C](annex-c-p0.md)

This annex is informative. It describes choices of the released implementations. An interoperable
implementation may do otherwise.

## B.1 Carousel

Order of emission of FF1 (`crates/sched/src/fast.rs`), for a content of `C` chunks. Notation: `m` is
the number of cases per block of the type of the current state, `m_max` the largest one among the
types of the session, and `r = 0.10` the default reserve.

**Windows.** `W` is 128 when `C <= 128`, and 64 otherwise. The chunks are divided into
`G = ceil(C / W)` windows of consecutive chunks. The first `C mod G` windows have `floor(C / G) + 1`
chunks, the others `floor(C / G)`.

**Quota and stride.** In a pass over a window, each chunk receives at least `Q` symbols:

- single-type session: `Q = m * ceil((K + 2) * (1 + r) / m)`;
- mixed session: `Q = ceil((K + 2) * (1 + r))`.

The stride is `E = Q + m_max`. After the last window, a new *round* begins with the first one.

**ESIs.** Let `R = floor(2^24 / E)`, and `t` the number of rounds completed since the start. The
ESIs given to a chunk in one round are consecutive, and begin at `((t + t0) mod R) * E`. In a
single-type session `t0 = 0`: the first round begins with the source symbols. In a mixed session,
`t0` is the initial counter modulo `R`, so that a sender that is started again brings new symbols.
No ESI is given twice to a chunk before `R` rounds (between 14700 and 14800 for the types in
service); then the series starts again.

**Turn.** Each state takes its blocks in order. Block 0 asks for `m - 1` symbols, every other block
for `m`. A position `p` runs over the chunks of the window: the block goes to the chunk of rank
`p mod (size of the window)`, and `p` increases by 1; a chunk that already has `Q` symbols in this
pass is skipped, `p` increasing all the same. When every chunk of the window has its quota, the next
window begins, even in the middle of a state.

**Positions.** Blocks 0 have a position of their own, separate from that of the other blocks. In a
single-type session both return to 0 at each new window. In a mixed session, each type has its own
two positions, and they are never reset. Otherwise, some types could always meet the same chunks,
and a receiver limited to that type would never finish.

A sender that is planned to end after a number of rounds then emits, in each state, a "manifest
only" block and padding blocks. An option of the advanced mode of the desktop application, off by
default, also gives symbols with ESI from 2^23 on to the windows already passed; the rounds then use
only the ESIs below 2^23.

The preference for symbols not yet emitted is what makes a receiver that has lost states gain
something from each new state. A sender that repeats a short series still satisfies TX-5, but serves
such a receiver badly.

**Values of `N(t)`** (TX-5). Number of consecutive states after which the states of one type have
given `K + 2` distinct ESIs for every chunk: largest value over 40 starting points, computed with a
program that applies the rules of this annex. This is a calculation, not a measurement, and the
engine was not run.

| Frame, `M` | Program | Content | Types, in the order of the program | All types together |
|---|---|---|---|---:|
| 3200 x 2000, 20 | `c2:3x4,c2:2x3,c4:3x4,c6:0x5` | 1 chunk | 12, 21, 53, 196 | 8 |
| | | 1 MiB | 48, 75, 204, 780 | 26 |
| 3200 x 2000, 20 | `c2:3x4,c2:2x3,c4:3x4,c8:0x5` | 1 chunk | 12, 22, 53, 415 | 8 |
| | | 1 MiB | 48, 75, 204, 1659 | 26 |
| 1920 x 1080, 20 | `c2:3x4,c2:2x3,c4:3x4,c6:0x5` | 1 chunk | 56, 80, 245, 1643 | 30 |
| | | 1 MiB | 217, 326, 979, 6601 | 114 |
| 1920 x 1080, 10 | `c2:3x4,c2:2x3,c4:3x4,c8:0x5` | 1 chunk | 36, 59, 144, 1643 | 20 |
| | | 1 MiB | 140, 224, 572, 6601 | 76 |

The same program found a finite `N(t)` for every type in 992 cases: the three default programs and
two single-type ones, on 7 surfaces from 640 x 360 to 3200 x 2000, for contents of 1 to 40 chunks,
and a few of 129 to 300. Other programs, which the advanced mode of the desktop application allows,
were not examined.

## B.2 Order of the types in a mixed session

The emission is described by a *program*: an ordered list of types with their number of states per
period, written `c2:3x4,c2:2x3,c4:3x4,c6:0x5`. The sum of the numbers is the period `p`. The table
`T` gives the type of residue `r = counter mod p`. It is built as follows
(`crates/vq-ff1/src/program.rs`):

1. Place the types by increasing number of states, then in the order of the list. The last one takes
   all the places left.
2. A type with `k` states tries each offset `o` from 0 to `ceil(p / k) - 1`, at the places
   `(o + floor(j * p / k)) mod p`, for `j = 0..k-1`. Among the offsets whose places are all free,
   take the one with the largest minimum cyclic distance to the places already taken; in case of
   equality, the smallest offset.
3. If no offset is entirely free, for each offset move each place forward to the first free one, `j`
   increasing; take the offset with the smallest total displacement, then the smallest offset.

For the programs in service (types numbered in the order of the list, from 0):

| Program | `T[0..15]` |
|---|---|
| `c2:3x4,c2:2x3,c4:3x4,c6:0x5` | 1 2 3 0 2 1 3 0 2 3 1 0 2 3 3 0 |
| `c2:3x4,c2:2x3,c4:3x4,c8:0x5` | the same |
| `c2:3x10,c2:0x6` | 1 0 1 0 0 1 0 0 1 0 1 0 0 1 0 0 |

## B.3 Fitting the frame to a surface

Released senders share one rule (`crates/vorqalux-tx/src/runtime/surface.rs`), for a surface of
`W x H` physical pixels:

1. The frame takes the whole surface, at most 8192 on each side. If a type would then have too many
   cells, the width is limited to 5120 and the height to 2880, whatever the orientation: a portrait
   surface keeps at most 2880 pixels of height. The frame is centred.
2. If every requested type has a block at the requested module, keep the request.
3. Otherwise, take the largest module, from `floor(min(L, H) / 100)` (limited to the requested one)
   down to 6, for which every type has a block.
4. Otherwise, remove the types that have no block at `M = 6`, give their states to the most robust
   type left (largest cell, then lowest rate), and choose the module as in 3.
5. If no type is left, try `c2:0`, then `c2:1`, as a single-type session.
6. Otherwise, refuse to emit. For the default programs, 518 x 291 is accepted and 517 x 290 is not
   (nearly 16:9: 518 is 291 * 16 / 9 rounded up).

The phone applications, the Web sender and, since its version 0.3.5, the desktop application with its
default settings first remove a margin of 8 physical pixels on each side.

## B.4 Corrupted symbols

A receiver (`crates/rx/src/session.rs`, `decode.rs`, `short.rs`) can receive different copies of the
same symbol.

- It keeps up to 4 versions, and counts how many times each is seen. A version is used only if it is
  alone, or leads the second by at least 2 votes. Otherwise the ESI is set aside.
- When the verification of a record fails, up to 12 reconstructions are tried: all the symbols; then
  all but one group of consecutive symbols, group after group; then pseudo-random subsets of `K + 2`
  symbols.
- After a failure, it waits for `max(4, floor(K / 16))` new symbols before the next series. After 16
  failed series, the symbols of the chunk are discarded.
- For the small contents of [Section 7.5](07-receiver.md#75-small-contents), the wait is
  `max(4, floor(need / 16))` useful symbols, doubled at each failure from the ninth on, with at most
  180 reconstructions between two discards.

## B.5 Reading a frame

One possible method, that of the released receivers (`crates/fast/src/ff1/`):

1. **Locate.** Find the markers 0 to 3 (three are enough). Compute the homography between the image
   and the frame.
2. **Find the size.** At first, `L`, `H` and `M` are unknown. In units of `M`, the layout depends
   only on `L/M` and `H/M`. Estimate these ratios from the markers, and read the top banner at
   `[10, 74) x [2, 6)`. If this fails, vary each ratio by steps of 0.3 % within 4.5 %. If this fails
   too, try a list of common screens.
3. **Check.** Ignore a banner whose `L/M` or `H/M` differs from the estimate by more than 5 %.
4. **Separate the states.** For each row, read both rulers: 6 bits of Gray code, and their
   complements. A row is used if the rulers that can be read agree, with a purity of at least 0.70;
   one readable ruler is enough. A row whose two rulers disagree is not used. The *purity* of a
   ruler is 1 when each stripe and its complement have the full expected difference of level, and
   falls towards 0 when the row mixes two states. The banner of the same half of the image gives the
   full counter; without it, the counter is predicted from the time of capture. A row is used only
   if its state is within 3 of the counter of the banner, or 8 of a predicted one.
5. **Read the cells.** Correct the positions and the levels with the pilots, and sample each cell.
6. **Join.** Average the observations of the same state in several images. A state is closed when an
   image shows only states later by 2 or more, or 150 ms after its last observation. At most 4
   states are open, and at most 8 observations of a state are kept.
7. **Decode.** Turn each value into a log-likelihood ratio, with a table learnt from the pilots and
   the padding bits, which are known. A cell never seen has the value 0. Undo the permutation and
   the scrambling. Decode each block (normalised min-sum, with the factor 0.9 for codes 0 and 1, and
   0.8 for codes 2 and 3; at most 50 iterations); keep it only if every parity check holds and the
   CRC32C is right.

A counter that goes back by more than 16, or forward by more than 2^16, means that the emission was
started again: the open states are dropped, and the symbols already received are kept. If no banner
of the session is read in 8 located images, the receiver looks for a frame from the beginning.

In a mixed session, the receiver learns the table `T` from the banners. An entry contradicted by a
reading is not used until two consecutive readings of the same residue agree. The receiver counts
the distinct types read since the session or the emission began, contradicted readings included, and
ignores the seventh and the following ones (OP-7).

In real time, a type whose last 8 observed states gave no block is skipped, for at most 2 seconds,
then tried again. The most robust type (largest cell, then lowest rate) is never skipped, nor is a
type that has given a block in the last 30 seconds.

The receivers look for markers that are not mirrored
([OQ-9](14-open-questions.md#142-points-not-established)).

## B.6 Default settings of the released senders

These are **settings of one format**. The type of each state and the frame are in its banner, and
every released receiver reads all of them. On 2026-12-28, for the simple way of sending:

| Sender | Program | Duration of a state | Margin |
|---|---|---|---|
| Android, iPhone, Web "standard" | `c2:3x4,c2:2x3,c4:3x4,c6:0x5` | 50 ms | 8 pixels |
| Desktop application 0.3.5 (Windows, Linux, macOS) | `c2:3x4,c2:2x3,c4:3x4,c6:0x5` | 50 ms | 8 pixels |
| Desktop application, earlier versions (Windows up to 0.3.3, Linux and macOS 0.3.4) | `c2:3x4,c2:2x3,c4:3x4,c8:0x5` | 6 refreshes | none |
| Web "fast" | `c2:3x10,c2:0x6` | 50 ms | 8 pixels |
| Web "webcam", not offered on the site | `c6:0` only; refuses a surface where it has no block | 50 ms | 8 pixels |

All request `M` = 20, keep a reserve of 10 %, emit until stopped and draw the initial counter at
random. The Web sender accepts contents of 1 octet to 32 MiB, and refuses an empty one.

**Duration.** 50 ms is converted into a whole number of refreshes, rounded up when needed: 3
refreshes at 60 Hz, 5 at 90 Hz, 6 at 120 Hz. The desktop application before 0.3.5 counts refreshes, not
time: 100 ms at 60 Hz, 50 at 120 Hz, 41.7 at 144 Hz, 25 at 240 Hz. The rates that follow are in
[Section 12.3](12-considerations.md#123-photosensitivity).

**Effect of `c6:0` or `c8:0`.** The largest cell is meant for the farthest or weakest receivers. A
cell of 8 pixels can be read from farther than one of 6, but needs more surface. With the rule of
[B.3](#b3-fitting-the-frame-to-a-surface), the two programs give (computed; "blocks" is the number
of blocks `B` of a state of the type `c6:0` or `c8:0`):

| Surface, in pixels | Program with `c6:0` | Program with `c8:0` |
|---|---|---|
| 3200 x 2000 | `M` = 20, 6 blocks | `M` = 20, 3 blocks |
| 2560 x 1440 | `M` = 20, 3 blocks | `M` = 20, 1 block |
| 1920 x 1200 | `M` = 20, 1 block | `M` = 12 for all types, 1 block |
| 1920 x 1080 | `M` = 20, 1 block | `M` = 10 for all types, 1 block |
| 1536 x 864 | `M` = 8, 1 block | `M` = 8, `c8:0` removed |
| 1366 x 768 | `M` = 7, 1 block | `M` = 7, `c8:0` removed |
| 1280 x 720 | `M` = 6, 1 block | `M` = 7, `c8:0` removed |
| 1264 x 704 | `M` = 7, `c6:0` removed | `M` = 7, `c8:0` removed |

Three consequences, for the desktop application before 0.3.5, whose program has `c8:0`:

- on a full screen of 1920 x 1080, it draws the whole frame with `M` = 10. Only
  frames with `M` = 20 have been filmed, according to the comments of the rule in the code
  ([OQ-10](14-open-questions.md#142-points-not-established));
- on smaller screens, it removes `c8:0` and gives its states to `c4:3`. A
  camera that does not resolve the cells of 4 pixels then receives nothing, where the program with
  `c6:0` still has a block for it, down to about 1280 x 720;
- where both fit, `c8:0` carries less: 8 symbols per state against 17 on 3200 x 2000, 2 against 8 on
  2560 x 1440.

Since its version 0.3.5, the desktop application has the default settings of the other senders: on a
full screen of 1920 x 1080, less the margin, it draws the frame with `M` = 20
([OQ-24](14-open-questions.md#143-divergences-between-sources)).
