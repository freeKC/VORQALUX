# 12. Security, safety and intellectual property considerations

[Contents](README.md) · previous: [11. Conformance](11-conformance.md) · next: [13. Path to 1.0](13-path-to-1.0.md)

## 12.1 What the protocol guarantees, and what it does not

**Integrity with respect to the manifest.** The Merkle proofs and the final SHA-256 ensure that the
delivered content is the one that the received manifest describes.

**No authentication of the sender.** Anyone can make a valid manifest for any content under any
name. A person who places another screen in front of the camera can have another content proposed.
The protocol does not tell the user who is sending.

**No confidentiality.** The content, its name, its size and its SHA-256 are emitted in clear. Any
camera that sees the screen, at any distance and angle that its optics allow, receives all that the
intended receiver gets, without anyone knowing. Scrambling and interleaving are public functions of
the banner: they protect nothing. The optical range is the only limit, and it is not a protection:
it is not measured by this specification.

**SC-1** (S, R): A program or its documentation MUST NOT present the transfer as encrypted,
confidential or authenticated on the strength of this specification.

## 12.2 Hostile input

Every octet that a receiver reads comes from an unknown source.

| Threat | Answer |
|---|---|
| Announced sizes that exhaust memory or storage | bounds before allocation: OP-14, CM-5, TR-16, RX-7 |
| Name that designates a path, a device, or hides its extension | RX-15; the released receivers use the function of [Section 3.7](03-content.md#37-cleaned-name) |
| Manifest whose proofs do not match the data | nothing delivered: CM-7. The reception may go on without end; the user can stop it |
| Manifest whose SHA-256 only does not match | nothing delivered: CM-9. The released receivers stop with an error |
| Two manifests with the same tag | TR-13. A tag has 64 bits. Someone who chooses both manifests finds a pair after about 2^32 attempts, within reach of an ordinary computer; giving another manifest the tag of a given content takes about 2^64. A collision blocks the transfer, and does not falsify it |
| Corrupted or forged symbols | TR-15, RX-8. Decoding effort bounded: RX-13 for small contents, [Annex B.4](annex-b-implementation-notes.md#b4-corrupted-symbols) for the others |
| Banners that change type at each state | at most 6 types used per session: OP-7 |
| Content dangerous to open | RX-16. The integrity check says nothing about harmlessness |
| Misleading link | RX-17, RX-18 and [Section 9.3](09-delivered-content.md#93-accepted-links). A name such as `bank.example.other.example` is not detected |

A CRC32C detects accidents, not attacks: a forged block can carry a right CRC32C. Only the SHA-256
checks count.

The parsers of the released receivers have adversarial tests. They have not been through a
coverage-guided fuzzing campaign ([Section 13](13-path-to-1.0.md)).

## 12.3 Photosensitivity

An FF1 emission replaces the whole data zone at each state. The values of the cells look random
(they are scrambled with the counter), so about half of the black and white cells change at each
state, over the whole frame, often at full brightness. **This flashing may trigger seizures in
people with photosensitive epilepsy, and can be uncomfortable for anyone.** No rate given below is
known to be safe. No evaluation of visual comfort has been completed for FF1, and no conformance to
any threshold is claimed.

States per second with the default settings, computed from the code
([Annex B.6](annex-b-implementation-notes.md#b6-default-settings-of-the-released-senders)), when the
sender holds its rate:

| Refresh rate of the display | Android, iPhone, Web, desktop application 0.3.5 | Desktop application before 0.3.5 |
|---:|---:|---:|
| 60 Hz | 20 | 10 |
| 90 Hz | 18 | 15 |
| 120 Hz | 20 | 20 |
| 144 Hz | 18 | 24 |
| 165 Hz | 18.3 | 27.5 |
| 240 Hz | 20 | **40** |

With these settings, phones, the Web sender and, since its version 0.3.5, the desktop application
stay at 20 states per second at most. The earlier versions of the desktop application (Windows up to
0.3.3, Linux and macOS 0.3.4) show one state every 6 refreshes, **without any upper limit**: the rate
grows with the refresh rate of the display. The advanced modes of the applications allow other durations, hence
other rates.

**SC-2** (S): A sender SHOULD show a warning about photosensitive epilepsy, and obtain the agreement
of the user, before its first emission on a device.

**SC-3** (S): A sender in a Web page MUST start only after a voluntary action, and MUST offer an
immediate way to stop throughout the emission.

SC-3 comes from a firm rule that the project set for its own Web demonstrations (ADR 0017, section
5). This draft extends it to every Web sender, because the risk is the same; the project owner has
to confirm it, as well as the form of the warning in experimental versions
([OQ-4](14-open-questions.md#141-questions-for-the-project-owner)).

## 12.4 Personal data

The name of the content is visible to every receiver in range, and may say more than its sender
wishes. No statistics, identifier or telemetry is part of the protocol.

## 12.5 Intellectual property

This section gives facts and references. It is not a legal opinion.

- The code and the test data of the repository are under the Apache-2.0 licence.
- The reconstruction family 1 is RaptorQ, specified by [RFC6330]. Patent declarations about it have
  been filed with the IETF. The inventory made by the project on 2026-12-20, with the declaration
  numbers and the texts quoted, is in [`docs/SBOM.md`](../../SBOM.md), section "RaptorQ :
  déclarations publiées à l'IETF" (in French). It draws no conclusion on their scope.
- The legal examination of this question has not been done. It is one of the conditions of the
  choice of a mandatory family for a public profile ([Section 13](13-path-to-1.0.md)).
- An implementer has to make their own assessment for their own use.
