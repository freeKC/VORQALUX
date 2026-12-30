# Annex A. Test values

[Contents](README.md) · previous: [16. Universal profile (candidate)](16-universal-profile.md) · next: [Annex B](annex-b-implementation-notes.md)

This annex is informative. "Frozen" values come from vector files of the repository. The others are
computed, and each says by what; none of the computed values is in a vector file, and the engine has
not been run on them. Most of the values below were also found again by a program written from the
text of this draft alone ([Section 13.3](13-path-to-1.0.md#133-what-has-been-checked-so-far)).

## A.1 Common functions

| Function | Input | Result |
|---|---|---|
| CRC32C | ASCII `123456789` | `0xE3069283` |
| CRC32C | empty string | `0x00000000` |
| `word(0, 0)` | | `0xE220A8397B1DCDAF` |
| `word(0, 1)` | | `0x6E789E6AA1B965F4` |
| `mix64(1)` (computed, as in A.8) | | `0x5692161D100B05E5` |

## A.2 Manifest, frozen (`docs/spec/fixtures/v1.json`)

Content: the 17 octets `VORQALUX fixture\n` (`56 4f 52 51 41 4c 55 58 20 66 69 78 74 75 72 65 0a`),
named `fixture.bin`.

```text
offset 0    56 4f 52 51 41 4c 55 58                            magic "VORQALUX"
offset 8    01                                                 manifest version
offset 9    01                                                 family: RaptorQ
offset 10   00 00                                              reserved
offset 12   00 00 00 00 00 00 00 11                            S = 17
offset 20   00 04 00 00                                        chunk size 262144
offset 24   01 00                                              T = 256
offset 26   00 00 00 01                                        C = 1
offset 30   9219cd7600e957d71d91cf4bee1e3ca52a2b3deefcb3f8ebcb0d3a86c93af613     SHA-256
offset 62   952dba009177a38da67b6cce5d219400900d3361ea5644ec8db3d759db3b37a9     Merkle root
offset 94   00 0b                                              N = 11
offset 96   66 69 78 74 75 72 65 2e 62 69 6e                   "fixture.bin"
offset 107  149 zero octets
```

```text
manifest_id = 3cae81ac4aa005396ab48a50b2d184a8e259e112f043cf42209842071190e238
tag         = 3cae81ac4aa00539
```

For an empty content named `empty.bin`, the SHA-256 field is
`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` and the Merkle root is
`3e7077fd2f66d689e0cee6a7cf5b37bf2dca7c979af356d0a31cbc5c85605c7d`, that is `SHA256` of the 9 octets
`00 00000000 00000000`.

## A.3 Merkle proofs, frozen (same file)

Content: the octets 0 to 255 repeated 2048 times, then ASCII `end`. `S` = 524291, `C` = 3, `d` = 2.

```text
root      e31de760e24057a88e0aa4638818092eba13a5d6416c79479c79e363cc4bece3
leaf 0    5c7a860defb6757c0fc6101b6663daf8ecb4d0b2dc079d026d2792dcb9c88a39     length 262144
leaf 1    04c5af6df091533ed09293071e9f79bb39e9bae30492034f994740640a0708cd     length 262144
leaf 2    cb3f355600b19356648c4e351e50e315e96542a025180a5807cc116e4c46e5d3     length 3
proof 0   04c5af6df091533ed09293071e9f79bb39e9bae30492034f994740640a0708cd
          d4c2419bc399b4ad6d32f5ffd47a6c6589e2f1092aa3ea574bd76b15c1c3b9b5
proof 1   5c7a860defb6757c0fc6101b6663daf8ecb4d0b2dc079d026d2792dcb9c88a39
          d4c2419bc399b4ad6d32f5ffd47a6c6589e2f1092aa3ea574bd76b15c1c3b9b5
proof 2   0304b224881f43a6f7e5654fc8ef24e9fe97506cce6c4ca5fd69ba5c94310a37
          866898be6816ebc5d68a964dfdb0f05f9058a3026e0d23f6bfd5a7ab7be2601f
```

The first element of proof 2 is the padding leaf 3, `SHA256(02 00000003)`. The record of each chunk
has 262208 octets, and `K` = 1025.

## A.4 FF1, frozen (`crates/fast/tests/vectors/ff1_golden_vectors.txt`)

| | Configuration 1 | Configuration 2 | Configuration 3 (test pattern) |
|---|---|---|---|
| `L x H`, `M` | 1280 x 800, 8 | 1280 x 800, 12 | 1280 x 800, 8 |
| type | `c2:0` | `c3:1` | `c2:2` |
| counter | 4294967294 | 7 | 1234 |
| tag | `f10a112233445566` | `474f4c44454e2d31` | `0000000000000000` |
| `D`, `B`, padding bits, payload octets | 176400, 9, 7920, 776 | 63367, 3, 13639, 1032 | 176400, 9, 13608, 1288 |
| banner message | `f100050003200820fffffffef10a112233445566` | `f100050003200c3100000007474f4c44454e2d31` | `f101050003200822000004d20000000000000000` |
| CRC32C of the padding bits, one octet 0 or 1 per bit | `452d5ab3` | `9c5fc8bb` | `4ffce5ff` |
| scrambling seed, block 0 | `73c43f30c097822a` | `766ded610fc6c336` | `32ee8dce92cfa20d` |
| scrambling seed, block 1 | `aa11d766f44c373c` | `a39725c5c6c70934` | `9f4ff40ad7cd745e` |
| scrambling seed, last block | `3c74b5613d994d7b` | `b69e9b8dd706431e` | `2f266573188dcd80` |
| CRC32C of the image, `L * H` octets in row-major order | `5ee78e2f` | `cc401d7c` | `3079f4b8` |

**Permutation.** For `D = 16`: `5, 7, 2, 13, 3, 12, 11, 9, 4, 15, 6, 0, 10, 1, 8, 14`. For
`D = 1102500`, the first eight values are 682715, 1087929, 578105, 256978, 359276, 560440, 817752,
889390, and the last four are 59377, 670279, 700102, 547049.

**Payloads.** Configuration 3 uses the test pattern of
[Section 5.9](05-optical-ff1.md#59-test-pattern). Configurations 1 and 2 use pseudo-random payloads:

- a sequential generator is created with seed `0x601D ^ (counter << 20) ^ 0x5EED`;
- block `j` has type 1 if `j = 0`, type 0 otherwise; ESI field `((counter * B + j) * m) mod 2^23`;
  chunk field `((counter + j) mod 2^32) mod 64`;
- the cases of block 0, then of block 1, and so on, are filled in order with the words of the
  generator, each written least significant octet first. Case 0 of block 0 is filled like the
  others: it does not hold a valid manifest.

CRC32C of the payloads, block 0 first:

| Configuration | CRC32C |
|---:|---|
| 1 | `dbee8108 61ff59af e04bf724 2cc0d6d9 3a2ed3c1 689d2616 c53987b5 5f6ca349 513ba5f7` |
| 2 | `46571b7a 331840eb 427faf02` |
| 3 | `66a5cddc 9864816a 3b773149 2aea8f1d ffc0c9dc 049357e0 af80b6b4 bf3b9f4c 50dbca2e` |

The same file has two more configurations, with the experimental codes 4 and 6. They are outside
this draft.

## A.5 Fountain code

Frozen, `crates/rx/tests/petits_contenus/vecteurs.json`. A test content of name `g` and size `S` is
the concatenation of the SHA-256 of the ASCII strings `g:0`, `g:1`, `g:2`, ..., cut to `S` octets.
The table gives the first 16 octets of some symbols of its **last** chunk; the file gives them
whole.

| `g`, `S` | `K` | ESI | First 16 octets |
|---|---:|---:|---|
| `texte`, 55 | 1024 | 0 | `37974ae068b6907758c20c1910cc25ad` |
| | | 1024 | `b0317120c655301177976b6c6f95b650` |
| | | 1025 | `fe0c643474d82e38a82437d9bf603272` |
| | | 16777215 | `2bd55ecb8466201e5a11b9484ae62f60` |
| `dix`, 10240 | 1024 | 39 | `1f61fa6a9ec0e6cbe771c196b0e8578e` |
| | | 1024 | `08833175fb2de6ecd46f7ede5d71d972` |
| | | 70000 | `0b5304274a9c8d9956af8896195a0c3e` |
| `deux`, 307200 | 1025 | 1024 (proof) | `6db9b310740ce120e5870c2de0306315` |
| | | 1025 (first repair) | `740c00e5a817e32496b8d3c1f5f71c71` |
| | | 9999 | `017c66e3a0285dc2f47acf19182057f4` |

The same file lists the repair symbols, among ESI 1024 to 4023, that do not help to find the only
useful symbol of the content `texte`, 55: there are 12, the first being 1268.

## A.6 Delivered content

`crates/rx/tests/contenu_livre/vecteurs.json` has 130 cases of classification and 19 of display;
`corpus.json` has 400 generated cases. A few examples, for a file named `a.txt`:

| Content | Result |
|---|---|
| `HTTP://example.com/A` | link, address `http://example.com/A`, host `example.com` |
| `see https://example.com/` | text |
| `http://user@example.com/` | text |
| `http://0x7f.1/` | text |
| `http://192.0.2.1/` | link |
| `http://[::ffff:c000:201]/` | text |
| `javascript:alert(1)` | text |
| empty | text |

## A.7 Format of the vector files

Paths are relative to the root of the repository. The comments of the text files are in French; this
section says what is needed to read them.

**`docs/spec/fixtures/v1.json`.** One object. The names that end with `_hex` are octet strings in
hexadecimal: `small_file_hex` (content of A.2), `manifest_hex`, `manifest_id_hex`,
`manifest_tag_hex`, `empty_manifest_hex`. `packets` gives V1 packets (Annex C), each with its
message and its RS(96, 60) codeword. The rest concerns the Merkle proofs of A.3.

**`crates/rx/tests/petits_contenus/vecteurs.json`.** `contenus` is a list of contents: `graine` and
`taille` are the name `g` and the size `S` of A.5, `k` is `K`, `besoin` is `need`
([Section 7.5](07-receiver.md#75-small-contents)), and `symboles` a list of pairs (ESI, 256 octets
in hexadecimal) of the last chunk. `muettes_a_un_symbole` lists the ESIs quoted in A.5.

**`crates/rx/tests/contenu_livre/vecteurs.json` and `corpus.json`.** `classification` is a list of
cases: `name` is the cleaned name, `content` the content, `expected` the result, with `kind` equal
to `file`, `text` or `link`; `text` is the text returned; `url` and `host` are the address and the
host to display. `display` is a list of texts (`input`) and of their displayed forms (`expected`). A
content or a text is a list of segments to concatenate, each `{"utf8": string}` or
`{"hex": octets}`, repeated `repeat` times if this field is present. `url` may be such a list.

**`crates/softfec/tests/vectors/lab_ldpc_ff1_vectors.txt`** (codes 0, 1, 2) and
**`lab_ldpc_ff1_hr_vectors.txt`** (code 3, then the experimental codes). One record per line, a word
followed by `name=value` fields:

- `code`: parameters of a code; `edges_sha256` is the check value of
  [Section 5.8](05-optical-ff1.md#58-ldpc-codes); `alpha` is the factor of
  [Annex B.5](annex-b-implementation-notes.md#b5-reading-a-frame);
- `codeword`: `bits` is the whole codeword of step 2 of OP-16, before scrambling, in hexadecimal,
  most significant bit of each octet first. Its information bit `i` is bit `i mod 64` of
  `word(info_seed, floor(i / 64))`, bit 0 being the least significant;
- `decode` and `decode_word`: results of the project's own decoder on simulated noise. They do not
  bind another decoder.

**`crates/fast/tests/vectors/ff1_golden_vectors.txt`.** Lines that begin with `#` are comments. Each
configuration begins with `config L H M cell code flags counter tag`, then has the lines `banner`
(message), `sizes` (`D`, `B`, padding bits, payload octets), `image`, `perm` (a digest proper to the
engine, not needed here), `padding`, `seeds` (blocks 0, 1 and last) and `payloads`. All digests are
CRC32C, with the meaning given in A.4.

**`crates/vq-ff1/tests/vectors/universal_candidate.txt`** (candidate universal profile, trial
identifiers `0xF2` and `0xC0`; [Section 16](16-universal-profile.md)). Lines that begin with `#` are
comments, and ` # ` begins a comment at the end of a line. `lu` (to be read) is followed by the RS
codeword of 32 octets in hexadecimal, then `L`, `H`, `M`, type number, revision, flags, counter and
tag. `refus` (to be refused) is followed by the reason, then the codeword; the reasons are `version`,
`profil`, `revision`, `critique` (critical flag), `type` (unknown type), `role` (bit 7 contradicts the
type), `format` (dimensions) and `illisible` (RS or CRC). `trame` is followed by the name of a rule,
`L` and `H`, then `hors` (outside the profile) or `M`, the cell of the universal type, `B`, `S` and `kU`;
`candidat` is the rule of Section 16.5, and the two others are the changes planned by ADR 0023, section 7.4.

## A.8 FF1, computed by several independent programs

The values of this section were computed by at least two programs written independently of each
other, which gave the same results: one was written from the source code, the other by the editor of
this draft or, for the table of images at the end, from this text alone. **They are not yet replayed
by the engine.**

**Banner.** Codeword of the banner of configuration 1 of A.4: the 20 octets of the message, then
CRC32C `b8f4c4c9`, then parity `75e5a75f4929b48f`.

First states of a mixed session on 1920 x 1080, `M` = 20, period 16, tag `3cae81ac4aa00539`, with
the types of the phone applications
([Annex B.2](annex-b-implementation-notes.md#b2-order-of-the-types-in-a-mixed-session)):

| Counter | Type | Banner message | CRC32C | Parity |
|---:|---|---|---|---|
| 0 | `c2:2` | `f102078004381422000000003cae81ac4aa00539` | `0a0f9d5e` | `652dc36cb33c8039` |
| 1 | `c4:3` | `f102078004381443000000013cae81ac4aa00539` | `c4913cf9` | `f2cf7a4a9ebe06cc` |
| 2 | `c6:0` | `f102078004381460000000023cae81ac4aa00539` | `8a6642f9` | `93c551b4f590ff29` |
| 3 | `c2:3` | `f102078004381423000000033cae81ac4aa00539` | `2372a912` | `5454cb170610c0f5` |

**Generator.** For tag `3cae81ac4aa00539`, counter 0: `stream_key` is `0x6de917134fdc2d1b` for
stream 3 and `0xca434f30e093965d` for stream 4. The first 16 pilot values are `0111100000111100`,
and the first 16 padding bits `0010010011100000`.

**A complete state** for the content of A.2: 1280 x 800, `M` = 8, `c2:0`, flags 0, counter 0, tag
`3cae81ac4aa00539`. Block 0: type 1, ESI 0, chunk 0, the manifest, then source symbols 0 and 1.
Block `j`, for `j = 1..8`: type 0, ESI `2 + 3 * (j - 1)`, chunk 0, three source symbols, all zero.

```text
CRC32C of the payload of block 0        fcef682f
scrambling seed of block 0              d6bcb8df629aa3eb
emitted bits of block 0, first 32 octets (most significant bit first)
    c9f2c031f80199c9f73f46ff6b0321485c72962ead392408873790821a20b18a
SHA-256 of the 2340 octets of emitted bits of block 0
    80cee3f07e2939e71f170b5b0c351bda86e0d102bfd669e7082568fdc207683d
CRC32C of the image                     bad8a64a
SHA-256 of the image                    339fd1de2e08b929bfac988fd1283d916dfe840598db5bd2d600918dd95bcff7
```

**Images with code 3 and in a mixed session.** Content of A.2, tag `3cae81ac4aa00539`. All blocks
belong to chunk 0. The first block of a state has block type 1 and ESI 0: the manifest, then `m - 1`
symbols. Block `j`, for `j >= 1`, has block type 0 and ESI `m - 1 + m * (j - 1)`. The last four rows
are four consecutive states of a mixed session of period 16.

| `L x H`, `M` | Type | `B` | Flags | Counter | CRC32C of the image | SHA-256 of the image |
|---|---|---:|---|---:|---|---|
| 1280 x 800, 8 | `c2:3` | 9 | `0x00` | 0 | `13e0edca` | `f7b1268d30938d7fdcdd2bd82ab19db96493695410202ae5860b1c1917bcac4c` |
| 1920 x 1080, 20 | `c2:2` | 14 | `0x02` | 0 | `9727887a` | `7c054a0d7ee567eb0e3c5f5aaeeec68e72a848518a5946d7d373fa854e7a6d17` |
| 1920 x 1080, 20 | `c4:3` | 3 | `0x02` | 1 | `68cabc44` | `a084ef8004ba7a8ed9d261d19e0d9390f6884cf53c440aed3a8a72d6f0e182c8` |
| 1920 x 1080, 20 | `c6:0` | 1 | `0x02` | 2 | `8cb2b56f` | `7eac7d688be1c00281dba8ad2e4442dde2bbe459ee1815d742639d98048f7b42` |
| 1920 x 1080, 20 | `c2:3` | 13 | `0x02` | 3 | `9cec733f` | `c9cfed53db7cc885ca13ef792069dba165777b79be147342d7faed9ca4f26e39` |

These states give the ESIs of each state from its own start, to keep the example simple: they are
valid images for testing a renderer or a decoder, not the beginning of the emission of a released
sender.
