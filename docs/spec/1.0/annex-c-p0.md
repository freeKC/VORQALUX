# Annex C. Historical profile P0

[Contents](README.md) · previous: [Annex B](annex-b-implementation-notes.md) · next: [Annex D](annex-d-sources.md)

## C.1 Status

P0 is the first optical profile of the project. ADR 0014 (section 1) gives it the status
**experimental historical**, with this meaning:

- **frozen**: its identifiers ("VQ" packets of version 1, types 0 to 2; markers 0 to 3; geometry)
  keep their present meaning for ever, even if the profile is abandoned;
- **replayable**: its recordings, logs and vectors stay valid;
- **not a standard**: it is neither normative, nor stabilised, nor universal, nor "VORQALUX
  compatible".

P0 is not the profile that the simple path of the released applications emits; that is FF1. The
desktop application can still emit it in its advanced mode. The commitment of
[Section 10.4](10-registries.md#104-compatibility-commitments) does not cover it. This annex is
informative and creates no requirement. The reference is the kit, [`DOSSIER.md`](../DOSSIER.md),
sections 4.1 to 4.3, 5 and 7.1, completed by [ADR 0006](../../adr/0006-interpretations-p0-p1.md).

The manifest, the records, the proofs and the fountain code are those of Sections 3 and 4, so a
content has the same `manifest_id` and the same symbols in P0 and in FF1.

## C.2 Packet V1

The message has 60 octets. The codeword has 96: RS(96, 60) of
[Section 1.5](01-introduction.md#15-common-functions).

| Offset | Size | Field |
|---:|---:|---|
| 0 | 2 | ASCII `VQ` |
| 2 | 1 | version, 1 |
| 3 | 1 | type: 0 manifest, 1 data, 2 idle |
| 4 | 8 | tag |
| 12 | 4 | chunk index; `0xFFFFFFFF` for manifest and idle |
| 16 | 3 | ESI; 0 for manifest and idle |
| 19 | 1 | fragment, 0 to 7; 0 for idle |
| 20 | 1 | payload length: 32; 0 for idle |
| 21 | 1 | flags, 0 |
| 22 | 2 | reserved, 0 |
| 24 | 32 | payload; zeros for idle |
| 56 | 4 | CRC32C of octets 0 to 55 |

A manifest, like a symbol, is cut into 8 fragments of 32 octets. A receiver refuses any other value
of the fixed fields.

Example, frozen in `docs/spec/fixtures/v1.json`: the data packet of chunk 0, ESI 0, fragment 0 of
the content of [Annex A.2](annex-a-test-values.md#a2-manifest-frozen-docsspecfixturesv1json).

```text
message   565101013cae81ac4aa00539000000000000000020000000
          564f5251414c555820666978747572650a000000000000000000000000000000
          da7b0336
parity    d2c696921598eef14fffe6d61bc38b7dbc0da88ad6d5963fbf2f2f4d136870e1eeb60cd2
```

## C.3 Frame

The frame has 208 x 112 macro-cells, each made of 2 x 2 sub-cells, drawn at an integer scale.
Coordinates below are in macro-cells.

- **Markers**: 0 to 3 of `DICT_4X4_50`, of 6 x 6, with top left corners at (1, 1), (201, 1), (201,
  105), (1, 105), each surrounded by a white ring of 1. Background: linear luminance 0.5.
- **Calibration patches**: linear levels 0.05, 0.20, 0.35, 0.50, 0.65, 0.80, 0.95, of 8 x 4, at
  `x = 48 + 16 * i`, `y = 2` and `y = 106`.
- **Tiles**: 6 columns by 3 rows of 32 x 32, from (8, 8). Outer ring at 0.5; next ring in a
  checkerboard, 0.25 when `x + y` is even and 0.75 when odd; inside, 28 x 28 positions in row-major
  order. The first 768 carry the 96 octets of one codeword in each of four lanes B, H, V, D, most
  significant bit first. The last 16 are pilots: for `j = 0..15`, B, H, V, D are the bits 0, 1, 2, 3
  of `j`.

**Modulation**, in linear luminance: `B` is 0.30 for a bit 0 and 0.70 for a bit 1; `h`, `v`, `d` are
-0.055 or +0.055. The four sub-cells are

```text
top left      B + h + v + d        top right      B - h + v - d
bottom left   B + h - v - d        bottom right   B - h - v + d
```

The result is converted once to sRGB (IEC 61966-2-1). At 60 Hz, lane B is held for 6 refreshes, and
the others for 3.

## C.4 Order of emission

Each lane reserves one packet out of 16 for the manifest, and gives the 8 fragments of a symbol
consecutively. The kit describes one carousel per lane (section 7.1); the desktop sender uses by
default a joint window of 64 chunks
([ADR 0010](../../adr/0010-ordonnancement-fenetre-conjointe.md)). A receiver does not depend on the
order.
