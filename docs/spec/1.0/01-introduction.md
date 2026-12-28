# 1. Introduction

[Contents](README.md) · next: [2. Transport protocol](02-transport.md)

## 1.1 Purpose

The goal of this document is that a competent person can write an interoperable sender or receiver
from the text alone, without reading the source code of the project. Where a value or a rule is not
established, it is not guessed here: it is listed in [Section 14](14-open-questions.md).

## 1.2 Scope

In scope: what the released applications emit and receive, that is the FF1 optical profile including
its mixed-type sessions (revision H), the block transport it uses, manifest V1, the RaptorQ fountain
code, the integrity proofs, the small-content rule, and the recognition of a received text or link.

Described for history only: profile P0 ([Annex C](annex-c-p0.md)).

Out of scope, named only as possible future extensions, **not specified here**: optional encryption
(ADR 0021, proposed, set aside), several files in one transfer (ADR 0020, proposed, set aside),
manifest V2 (ADR 0016, accepted as a sketch only).

## 1.3 Requirement language

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT",
"RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as
described in BCP 14 ([RFC2119], [RFC8174]) when, and only when, they appear in all capitals, as
shown here.

Each requirement has an identifier and names the role it binds: **S** for a sender, **R** for a
receiver. Example: "**TR-1** (S): ...". All requirements are collected in
[Section 11.3](11-conformance.md#113-list-of-requirements), and their sources in
[Annex D](annex-d-sources.md). Text without an identifier defines formats and functions, or
explains; it adds no requirement by itself. The numbered requirements are what makes a definition
binding. Section 9, Sections 13 and 14 and the annexes are informative, and contain no requirement.

**Force of the requirements.** The requirements bind an implementation that claims to implement this
draft. Those of Section 5 describe an experimental historical profile: they state what is necessary
to interoperate with the released applications, and create no conformance to a public profile, which
does not exist yet (ADR 0014, sections 1 and 3.4). Those of Section 16 (`UP-n`) bind only an
implementation that claims the candidate universal profile.

An implementation that departs from a SHOULD is expected to document the reason (ADR 0014, section
3.4).

## 1.4 Notation

| Notation | Meaning |
|---|---|
| octet | 8 bits |
| `0x1F` | hexadecimal number |
| `u8`, `u16`, `u24`, `u32`, `u64` | unsigned integer of 8, 16, 24, 32, 64 bits |
| `a \|\| b` | concatenation of octet strings |
| `i..j` | the integers from `i` to `j`, both included |
| `s[i..j]` | the octets, bits or elements `i` to `j` of `s`, both included, counted from 0 |
| `floor(x)`, `ceil(x)` | rounding down, rounding up to an integer |
| `x mod n` | remainder of the integer division, in `0..n-1` |
| `x ^ y`, `x << n`, `x >> n` | bitwise exclusive or, left shift, logical right shift |
| `KiB`, `MiB`, `GiB` | 1024, 1024², 1024³ octets |
| `[a, b) x [c, d)` | rectangle of pixels: `a <= x < b`, `c <= y < d` |

Conventions that apply everywhere unless a section says otherwise:

- multi-octet integers are unsigned and **big-endian**;
- the bits of an octet are taken **most significant bit first**;
- arithmetic on 64-bit words is modulo 2^64.

In the formats there are exactly two exceptions to the bit and octet order, both in the
pseudo-random generator of FF1 ([Section 5.5](05-optical-ff1.md#55-pseudo-random-generator)): bits
and symbols are taken from a 64-bit word **least significant bit first**, and the octets of the test
pattern are taken from a word least significant octet first.

## 1.5 Common functions

**SHA-256** is the function of [FIPS180-4]. `SHA256(x)` is its 32-octet digest.

**CRC32C** is the 32-bit CRC with the Castagnoli polynomial, in reflected form `0x82F63B78`, initial
value `0xFFFFFFFF`, final exclusive or `0xFFFFFFFF`:

```text
crc = 0xFFFFFFFF
for each octet b of the input:
    crc = crc ^ b
    repeat 8 times: crc = (crc >> 1) ^ (0x82F63B78 if crc is odd, else 0)
result = crc ^ 0xFFFFFFFF
```

Check value: CRC32C of the nine ASCII octets `123456789` is `0xE3069283`. A CRC32C is always written
big-endian.

**GF(256)** is the field of polynomials over GF(2) modulo `x^8 + x^4 + x^3 + x^2 + 1` (`0x11D`),
with generator `alpha = 2`.

**RS(n, k)** is the systematic, shortened Reed-Solomon code over GF(256) with `r = n - k` parity
octets and generator polynomial `g(x) = (x - alpha^0)(x - alpha^1)...(x - alpha^(r-1))`. Octet `i`
of the codeword is the coefficient of `x^(n-1-i)`. The parity is the remainder of `message(x) * x^r`
divided by `g(x)`, highest degree first; the codeword is `message || parity`. Shortening (a prefix
of zeros) does not change the emitted octets. The code corrects `e` erroneous and `s` erased octets
when `2e + s <= r`.

## 1.6 Terminology

| Term | Definition |
|---|---|
| sender | the program that draws states on a screen |
| receiver | the program that turns camera images into a verified file |
| content | the file being transferred: a sequence of `S` octets, `S >= 0`, and a name |
| chunk | a slice of 262144 octets of the content (the last one may be shorter); called "block" in the V1 packets of P0 |
| record | a chunk padded with zeros to 262144 octets, followed by its Merkle proof |
| cleaned name | the result of the function of [Section 3.7](03-content.md#37-cleaned-name) applied to a name |
| manifest | the 256 octets that describe the content |
| manifest_id | SHA-256 of the manifest |
| tag | the first 8 octets of `manifest_id` |
| validated | said of a manifest that has passed the checks of TR-12 |
| accepted | said of a content whose reception the user has agreed to, or of a resumed one (RX-3) |
| reception | what a receiver keeps for one `manifest_id`: symbols, verified chunks and state. The word "session" is not used for it |
| symbol | 256 octets, source or repair, of the fountain code of one record |
| ESI | encoding symbol identifier, the number of a symbol within its record |
| `K` | number of source symbols of a record |
| state | one image drawn by the sender, held for a certain time |
| counter | the 32-bit number of a state |
| module, `M` | the side, in frame pixels, of one element of the markers and banners |
| cell | a square of `c x c` frame pixels that carries one bit |
| block | in FF1, one LDPC codeword; its payload is the transport unit |
| block type | octet 0 of the payload of a block: data, manifest and data, or padding ([Section 2.2](02-transport.md#22-block-payload)). Always written in full |
| case | one slot of 256 octets in the payload of a block |
| type | in FF1, the pair (cell size, code) of a state ([Section 5.4](05-optical-ff1.md#54-sessions-and-types)). Used alone, the word never means the block type |
| session | in FF1, the states that share a session key ([Section 5.4](05-optical-ff1.md#54-sessions-and-types)) |
| content session | a session that carries a content: any session that is not a test pattern session |
| test pattern session | a session whose flags octet is `0x01` ([Section 5.9](05-optical-ff1.md#59-test-pattern)) |
| emission | what a sender shows between a start and the stop that follows it; one or several sessions of the same content |
| pilot | a cell whose value is known to the receiver, used to calibrate |

## 1.7 Architecture

```text
 SENDER                                                      RECEIVER
 content                                                     verified content
   | chunks, SHA-256, Merkle tree       (Section 3)             ^ SHA-256 of the whole file
   v                                                            | Merkle proof of each record
 manifest + records                                          manifest + records
   | RaptorQ symbols                    (Section 4)             ^ RaptorQ decoding
   v                                                            |
 blocks: header + manifest or symbols   (Section 2)           blocks
   | CRC32C, LDPC, scrambling,          (Section 5)             ^ descrambling, LDPC, CRC32C
   v interleaving, drawing                                      | locating, reading cells
 states on a screen  ================= light =============>  camera images
```

Four properties hold for the whole protocol:

1. **One direction.** Information flows from the screen to the camera only. No part of the protocol
   requires a return channel, a negotiation, a pairing, an acknowledgement or a server.
2. **Any order.** Each state says which content it belongs to, and each block which chunk and
   symbols it carries. A receiver may start at any time, lose any states, and stop and resume.
3. **One stream for all.** The sender does not know its receivers and emits the same stream for all
   of them.
4. **Integrity end to end.** Nothing is delivered before the SHA-256 of the whole content is equal
   to the value of the manifest. This gives integrity with respect to the manifest received, and
   nothing more ([Section 12](12-considerations.md)).

**GE-1** (S, R): An implementation MUST NOT require any information to flow from a receiver to the
sender, by any channel, for a transfer to complete.

## 1.8 Domains and their versions

ADR 0017 divides the protocol into eight domains that evolve separately. This draft follows them.

| Domain | Section | What identifies it on the wire today |
|---|---|---|
| DN-1 Transport protocol | 2 | for FF1, the banner octet `0xF1`: the block format has no version of its own |
| DN-2 Contents and manifest | 3 | octet 8 of the manifest, value 1 |
| DN-3 Reconstruction families | 4 | octet 9 of the manifest, value 1 |
| DN-4 Optical profiles | 5 | banner octet `0xF1`; revision H is not announced separately |
| DN-5 Sender capabilities | 6 | nothing on the wire |
| DN-6 Receiver capabilities | 6 | nothing on the wire |
| DN-7 Internal optimisations | Annex B | nothing: informative by definition |
| DN-8 Product qualification levels | none | outside the specification; used in [Section 13](13-path-to-1.0.md) only |

Until 1.0, the texts of the domains share the date of this draft. From 1.0 on, each domain is to
carry its own version.
