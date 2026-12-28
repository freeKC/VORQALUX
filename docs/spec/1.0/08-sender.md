# 8. Sender behaviour

[Contents](README.md) · previous: [7. Receiver behaviour](07-receiver.md) · next: [9. Classification of the delivered content](09-delivered-content.md)

## 8.1 No knowledge of the receivers

A sender does not know whether it is being filmed, by whom, or how far a reception has gone.

**TX-1** (S): A sender SHOULD NOT display that a content has been received, nor a percentage of
reception. It MAY display what it has emitted and an estimated duration, presented as an estimate.

**TX-2** (S): A sender MUST NOT change its emission according to information about a receiver.

A sender may adapt to its own display, surface and computing capacity.

## 8.2 Preparation

1. Read the content once; compute its size, its SHA-256 and the leaves of the Merkle tree
   ([Section 3.4](03-content.md#34-merkle-tree)).
2. Choose the name: the name of the file without its directory, normalized to form C, so that CM-3
   holds.
3. Build the manifest ([Section 3.2](03-content.md#32-manifest-v1)) and the tag.
4. Choose the frame `L x H`, the module and the types so that OP-1 holds for each type.

The name takes part in `manifest_id`: two ways of shortening a name give two different contents, and
a receiver cannot then continue on one screen what it began on another. The released senders keep
the name in form C when it satisfies CM-3. Otherwise they apply the function of
[Section 3.7](03-content.md#37-cleaned-name), then remove characters from the end until CM-3 holds.

**TX-3** (S): A sender SHOULD choose the name of a file in this way.

**TX-4** (S): If the content changes between its preparation and the end of the emission, a sender
MUST stop rather than emit records that no longer match the manifest.

Released senders compare the size and date of the source, and recompute the leaf of each chunk they
read again.

## 8.3 Emission

The order of the chunks, the choice of the ESIs and the place of the types are free: scheduling is
informative (ADR 0014, section 3.2). [Annex B.1](annex-b-implementation-notes.md#b1-carousel)
describes the carousel of the released senders. One property is required, because a receiver that
reads only one type depends on it:

**TX-5** (S): For each type `t` of a content session, there MUST be a finite number `N(t)` such
that, in any `N(t)` consecutive states of the session, the states of type `t` alone carry the
manifest at least once and, for every chunk, symbols with at least `K + 2` distinct ESIs. This holds
until the session ends, by a stop, a change of frame or a planned end.

In other words: a receiver that sees every state of such an interval, but can read only one type,
has what it needs to rebuild the content, and no part of the content is reserved to better
receivers. Repeating the same few symbols does not satisfy TX-5. A receiver that loses states needs
a longer time. The margin of 2 symbols over `K` is the one that the released senders take before
their own reserve ([Annex B.1](annex-b-implementation-notes.md#b1-carousel)).

*Test.* Record the blocks of the states of an emission, without any optics. For each type, count per
chunk the distinct ESIs, and note the state where the last chunk reaches `K + 2`. Start again from
other states. The sender declares `N(t)` in its conformance statement
([Section 11.4](11-conformance.md#114-conformance-statement)) for the contents and frames tried;
[Annex B.1](annex-b-implementation-notes.md#b1-carousel) gives values computed for the released
senders. The level of this requirement is an open question
([OQ-29](14-open-questions.md#141-questions-for-the-project-owner)).

**TX-6** (S): A sender SHOULD go on emitting until it is stopped locally. It MAY end after a planned
amount of data.

An emission that is planned to end early gives no assurance that a receiver can finish, in
particular a receiver that reads only one type.

The duration of a state is free and not announced; a receiver does not need to know it.
[Annex B.6](annex-b-implementation-notes.md#b6-default-settings-of-the-released-senders) gives the
durations in service.

**TX-7** (S): A sender SHOULD show each state for a whole number of refreshes of the display, and
SHOULD NOT skip a state that it has prepared; when it is late, it prolongs the previous one.

## 8.4 Start, stop and changes

**TX-8** (S): An emission SHOULD start only after an explicit action of the user, and the user
SHOULD be able to stop it at once at any time.

The safety warning is in [Section 12.3](12-considerations.md#123-photosensitivity).

Nothing marks the end of an emission: the states just stop. A receiver keeps what it has, and can
continue later.

The released senders behave as follows when something changes.

| Event | Effect |
|---|---|
| the user stops, then starts again | a new emission (OP-10). The Web sender continues the counter of the same content; the others draw a new one. In a mixed session the symbols are then new; in a single-type session the carousel starts again from the source symbols |
| the surface changes: size, orientation, screen | Android and iPhone: the emission stops. Web sender and resizable window of the desktop application: the image goes black, then a new session of the same content starts with the new frame, and the counter continues |
| the page is hidden (Web), the application goes to the background (iPhone) | the emission stops |
| part of the drawing area leaves the window, or the browser scales it (Web) | the image goes black, then the emission starts again as after a change of surface |
| the content changes on the disk | the emission stops (TX-4) |

FF1 has no pause that leaves a state on the screen: a sender that suspends its emission shows
nothing, and restarts as above.

## 8.5 Types in service

The programs, durations and frames of the released senders are settings, described in
[Annex B.6](annex-b-implementation-notes.md#b6-default-settings-of-the-released-senders). They are
not limits: a receiver accepts every valid type and frame (OP-15).
