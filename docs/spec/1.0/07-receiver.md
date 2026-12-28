# 7. Receiver behaviour

[Contents](README.md) · previous: [6. Capabilities](06-capabilities.md) · next: [8. Sender behaviour](08-sender.md)

A receiver is judged by its results: the octets it rebuilds and the inputs it refuses. The
algorithms are free (ADR 0014, section 3.2). The states and the storage described here are those of
the released receivers; they are given as guidance unless a numbered requirement says otherwise.

## 7.1 States

| State | Meaning |
|---|---|
| SEARCHING | nothing recognised |
| MANIFEST_PENDING | symbols are arriving, no validated manifest yet |
| AWAIT_CONFIRMATION | a content is proposed to the user |
| RECEIVING | symbols are stored, records are decoded and verified |
| FINAL_VERIFY | every chunk is verified; the SHA-256 of the whole content is computed |
| COMPLETE | the content is delivered |
| PAUSED | reception suspended by the user |
| LOW_STORAGE | not enough space for new symbols; recoverable |
| ERROR | the reception is suspended, with a cause |

In FF1 a manifest is always whole in one case, so a receiver often goes from SEARCHING to
AWAIT_CONFIRMATION directly.

The table describes the transitions of the released receivers. A receiver has at most one reception
in progress at a time.

| State | Event | Next state | Effect |
|---|---|---|---|
| SEARCHING | symbols arrive under a tag without validated manifest | MANIFEST_PENDING | they are kept in the bounded memory of [Section 2.5](02-transport.md#25-symbols-received-before-the-content-is-accepted) |
| MANIFEST_PENDING | the kept symbols are too old, and all discarded (TR-17) | SEARCHING | |
| SEARCHING, MANIFEST_PENDING | a manifest is refused (TR-12), or announces a content that is too large (CM-5) | the same | the reason is kept for display; each new copy is refused again |
| SEARCHING, MANIFEST_PENDING, COMPLETE | a manifest is validated, and nothing is stored for it | AWAIT_CONFIRMATION | |
| SEARCHING, MANIFEST_PENDING, COMPLETE, ERROR | a manifest is validated, and a reception of the same `manifest_id` is stored | that of the stored reception | resumed at once, or after a confirmation (RX-3). If the stored reception is complete, the state is COMPLETE, and nothing is received again |
| AWAIT_CONFIRMATION | the user agrees | RECEIVING | the symbols kept under this tag are used. If the space is known to be insufficient, the agreement has no effect and the user is told |
| AWAIT_CONFIRMATION | the user declines | SEARCHING, for the user | the applications do not propose this content again until the reception screen is opened again (or, on the desktop, until another reception is started). The refusal is not stored |
| AWAIT_CONFIRMATION | the emission disappears | the same | the proposal stays until it is answered or replaced |
| AWAIT_CONFIRMATION | a manifest of another content is validated | the same | the new content replaces the one proposed; the phone applications wait until the first one has not been seen for 2.5 seconds |
| RECEIVING | a manifest of another content is validated | the same | the reception in progress goes on. The other content is proposed only when this one is COMPLETE or in ERROR |
| RECEIVING | no space is left | LOW_STORAGE | new symbols are refused; decoding goes on |
| LOW_STORAGE | space is available again | RECEIVING | |
| RECEIVING, LOW_STORAGE | every chunk is verified | FINAL_VERIFY | |
| FINAL_VERIFY | the SHA-256 is the one of the manifest | COMPLETE | the content is delivered |
| FINAL_VERIFY | the SHA-256 differs, and a stored chunk no longer matches its Merkle proof (damaged storage) | RECEIVING | the chunks concerned become MISSING and have to be received again; nothing is delivered |
| FINAL_VERIFY | the SHA-256 differs, and all the proofs are right | ERROR | nothing is delivered. The manifest contradicts itself: waiting is of no use |
| COMPLETE | the emission of the delivered content goes on | COMPLETE | its symbols are ignored, and it is not proposed again |
| any state with a reception | two manifests have the same tag (TR-13), or the storage fails for another reason than lack of space | ERROR | |
| ERROR | another content is validated, then accepted | RECEIVING | the reception in error stays stored |
| any, except ERROR | the user pauses | PAUSED | the blocks received are ignored and lost; decoding of the stored symbols goes on |
| PAUSED | the user resumes | the state that the reception has reached | |

Each chunk has its own state: MISSING, PARTIAL (at least one symbol stored), DECODING, VERIFIED
(proof checked and recorded), QUARANTINED (a decoding gave a wrong record: some symbol is probably
corrupted). A chunk leaves QUARANTINED for a new decoding when enough new symbols have arrived, or
for MISSING when its symbols are discarded
([Annex B.4](annex-b-implementation-notes.md#b4-corrupted-symbols)).

## 7.2 Agreement of the user

**RX-1** (R): Before receiving a content for the first time, a receiver SHOULD show its name and
size and wait for the agreement of the user.

**RX-2** (R): Before this agreement, a receiver SHOULD NOT write received data to permanent storage.

Symbols that arrive in the meantime can stay in the bounded memory of
[Section 2.5](02-transport.md#25-symbols-received-before-the-content-is-accepted) and be used once
the user agrees.

**RX-3** (R): A receiver MAY resume, without asking again, a content that the user had already
accepted and that is only partly received.

What the user sees comes from an unauthenticated manifest. The core of the released receivers gives
the applications the cleaned name ([Section 3.7](03-content.md#37-cleaned-name)) beside the name of
the manifest.

## 7.3 Storage and resumption

**RX-4** (R): A receiver SHOULD keep verified chunks and received symbols in persistent storage, so
that a transfer survives a pause, the closing of the application and a crash.

**RX-5** (R): Stored data MUST be attached to one complete `manifest_id`, and MUST NOT be reused for
a content with a different `manifest_id`, even if the tag, the name or the SHA-256 of the content is
the same.

Since the manifest does not depend on the sender, a transfer started in front of one screen can be
finished in front of another one that sends the same content under the same name.

**RX-6** (R): A receiver MUST NOT mark a chunk as verified before the check of CM-7 has succeeded.

The released receivers write a verified chunk to its place in a partial file, make it durable, then
record the verification in a journal. After a crash, an unrecorded write is simply done again.

**RX-7** (R): A receiver MUST keep its memory use bounded whatever the announced sizes, and MUST
validate every received length, count and index before using it to allocate or to address memory or
storage.

## 7.4 Reconstruction of a chunk

For each chunk not yet verified:

1. collect distinct symbols;
2. from `K` distinct symbols on, try to decode ([Section 4.4](04-reconstruction.md#44-decoding)); if
   the rank is not sufficient, wait for one more symbol;
3. check the record: length, zeros (CM-8), Merkle proof (CM-7);
4. if the check fails, at least one symbol is probably corrupted: try again with other subsets, or
   after new symbols have arrived
   ([Annex B.4](annex-b-implementation-notes.md#b4-corrupted-symbols)).

**RX-8** (R): When the check of a record fails, a receiver MUST NOT keep the octets as verified, and
SHOULD continue to receive symbols for this chunk.

**RX-9** (R): A receiver that obtains, from the states of one type or of several, enough symbols to
rebuild every chunk MUST be able to rebuild the content. It MUST NOT require states of a particular
type.

With TX-5, a receiver whose optics resolves one type only can therefore complete the reception.

## 7.5 Small contents

A small content fills only the beginning of its record. The receiver knows from the manifest where
the padding is, and the sender is bound to make it zero (CM-6). Those symbols need not be received
(ADR 0022).

Let `len` be the length of the **last** chunk and `z = ceil(len / 256)`. The source symbols with ESI
from `z` to 1023 contain only padding. They are the **known symbols** of the last chunk. The symbol
that is partly filled and, when there are several chunks, the symbols of the proof (ESI 1024 and
above) are not known.

**RX-10** (R): Once the manifest is validated, a receiver MAY use the known symbols as if it had
received them, with value zero.

The released receivers use RX-10 only while they hold fewer than `K` symbols of the chunk, received
padding symbols included; from `K` on, they follow [Section 7.4](#74-reconstruction-of-a-chunk).

It then needs `need = K - (1024 - z)` other symbols to try to decode, instead of `K`:

| Content | `K` | `need` |
|---|---:|---:|
| empty | 1024 | 0 |
| 1 to 256 octets | 1024 | 1 |
| 10 KiB | 1024 | 40 |
| 100 KiB | 1024 | 400 |
| 262144 octets | 1024 | 1024 |
| 262145 octets, second chunk | 1025 | 2 |
| 300 KiB, second chunk | 1025 | 177 |

When `need` is 0 (empty content), the chunk can be verified without any symbol, as soon as the
content is accepted: a receiver that only starts a decoding when a symbol arrives would wait for
nothing.

As always, the rank may require one more symbol or a few. For `need = 1`,
[the oracle of the repository](annex-a-test-values.md#a5-fountain-code) finds 12 repair symbols out
of the first 3000 that say nothing about the only useful symbol.

**RX-11** (R): A receiver that uses RX-10 MUST still make the checks of CM-7 and CM-9 before
delivering the content.

**RX-12** (R): If a received symbol among the known ones is not zero, a receiver MUST stop using
RX-10 for this chunk, and continue with the received symbols only, until it has discarded all the
symbols of the chunk.

The sender then breaks CM-6, or the symbol is corrupted. In the first case CM-8 refuses the record,
unless the chunk was already verified from other symbols; its octets are then exact.

**RX-13** (R): A receiver that uses RX-10 SHOULD bound the number of decoding attempts it makes with
fewer than `K` received symbols.

Without a bound, a hostile sender can cause a decoding for each received symbol. After 180 attempts
for a chunk, the released receivers follow Section 7.4 alone, until the symbols of the chunk are
discarded.

ADR 0022 lists as normative only the zeros of the sender (CM-6, FC-3) and the right of the receiver
with its two checks (RX-10, RX-11). RX-12 and RX-13 restate the behaviour of the released receivers.

This rule changes nothing on the wire: a receiver without it reads the same emission, and waits for
`K` symbols.

## 7.6 Delivery

**RX-14** (R): A receiver MUST NOT make a content available to the user, or to another program, as a
received file before the check of CM-9 has succeeded.

**RX-15** (R): A receiver MUST NOT use the name of the manifest as a path. It MUST derive from it a
single file name that cannot designate another directory, a device or a stream of the file system.

The released receivers use the cleaned name of [Section 3.7](03-content.md#37-cleaned-name).

**RX-16** (R): A receiver MUST NOT execute, install or open a received content by itself. Any such
action takes place on an explicit gesture of the user, after the final verification.

[Section 9](09-delivered-content.md) describes how the released receivers recognise a text or a link
in a delivered file. A receiver that offers such a recognition, by these rules or by others, also
satisfies the following.

**RX-17** (R): A receiver that recognises links MUST NOT open one by itself. Opening takes place on
an explicit gesture of the user, after the complete address has been displayed.

**RX-18** (R): Just before opening a link, a receiver SHOULD apply its rule of recognition again to
the displayed address, and open only the string that the rule returns.

**RX-19** (R): The display of a received text or link SHOULD NOT name or suggest a sender.

Nothing in the protocol identifies the sender: any screen in front of the camera may be the source.

## 7.7 Refusal of what is unknown

| Input | Required result |
|---|---|
| banner of another version | states ignored (OP-13) |
| reserved or inconsistent flags, invalid frame, cell or code | banner refused (OP-14) |
| block of unknown type | this block refused, the others processed (TR-8) |
| manifest of another version or family, or with a reserved octet not zero | manifest refused, no reception created (CM-4) |

**RX-20** (R): A refusal MUST NOT stop the reception of other, valid data, and MUST NOT leave any
stored content behind.

**RX-21** (R): A receiver SHOULD tell the user, or its host program, why nothing is received when it
recognises a format that it does not support.
