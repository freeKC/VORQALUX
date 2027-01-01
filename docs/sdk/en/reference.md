# Reference: errors, states and events

Look up here what a Rust error, a receiver state or a C status code means, and what to do about
it. Everything listed exists in the code on 2026-12-16 (crates at 0.3.0, C interface at ABI 3.0
experimental; ABI 3.1 of 2026-12-21, 3.2 of 2026-12-23, 3.3 and 3.4 of 2026-12-28, 3.5 of 2026-12-30 added no code and no state).

[Overview](index.md) · [Rust](rust.md) · [C and C++](c-cpp.md) · [Android](android.md) ·
[Web](web.md) · [Other platforms](other-platforms.md) · [Protocol](protocol.md) · Reference

The Rust errors are enums without numeric codes, and their messages are in French: match on the
variant, never on the text. The Rust crates have no event API; you read states and results after
each call. The project design plans a queue of events, each carrying the identifier of its
session. Stable
numbers exist only in the C interface.

## TxError, from vorqalux-tx

Returned by `TxSession::open`, `TxSession::from_source`, `Ff1StateProducer::new`, `next_state`,
and the P0 broadcaster.

| Variant | When | What to do |
|---|---|---|
| `Io(io::Error)` | the file cannot be read | show the system message, let the user pick another file |
| `NotAFile` | the path is not a regular file | ask for a file |
| `SourceChanged(SourceChange)` | the file changed after preparation; receivers would get data that fails its proof | stop, prepare again |
| `Cancelled` | your `AtomicBool` was set during preparation | nothing, you asked for it |
| `Content(ContentError)` | another preparation error, such as a file too large for the V1 manifest | show the message |
| `Wire(WireError)` | a field does not fit the V1 format | report it, if the input file was ordinary |
| `Fountain(..)` | fountain encoder error; its type is not exported | report it |
| `Sched(SchedError)` | scheduling parameters refused, or a saved state that does not match | check the settings |
| `Inconsistent(&str)` | preparation and manifest disagree; should never happen | report it |
| `Config(&str)` | configuration refused | fix it |
| `PresentationOrder { last, got }` | P0 only: the presentation counter went back | pass a monotonic counter |
| `Halted(String)` | the session stopped after an earlier error and never restarts by itself | open a new session |
| `WorkerGone` | P0 only: the precomputation thread died | start again, report it |
| `Fast(String)` | FF1 format or block refused, for example a code outside the code set | check format and code set |

`TxSession::halted()` gives the reason once a session has stopped.

FF1 settings are refused with `ff1::FormatError`: `Code(u8)` (reserved code), `Module(u8)`,
`CellPx(u8)`, `ScreenOutOfRange { width, height }`, `ScreenTooSmall` (the frame needs at least
84 modules across and 30 down), `TooManyCells(u64)`, `NoBlock` (no room for one block). The
renderer refuses with `ff1::RenderError`: `BlockCount { expected, got }`,
`Payload { block, error }`, `Session` (flags or tag), `Format(FormatError)`, `Types` (mixed
sessions). `ff1::ProgramError` refuses a program of state types.

## RxError, from vorqalux-rx

Returned by `Receiver::open`, `with_storage`, `confirm`, `poll`, `run_until_idle`, `finalize` and
`open_final_file`.

| Variant | When | What to do |
|---|---|---|
| `Io { context, source }` | the store cannot be read or written; the session is suspended | check the disk |
| `InvalidLimits(&str)` | inconsistent `Limits` | use `Limits::default()` or `ff1::ff1_limits` |
| `UnknownManifest` | `confirm` with a manifest that is not waiting | pass the `manifest_id` of `pending_manifest()` |
| `NoActiveSession` | `finalize` or `open_final_file` before any accepted session | confirm a manifest first |
| `TagCollision` | two different manifests with the same tag; both sessions are suspended | tell the user to move away from one screen |
| `FileTooLarge { size, limit }` | announced size above `Limits::max_file_size` (100 GiB by default); refused before any allocation | tell the user |
| `InsufficientStorage { needed, budget }` | not enough room in the budget | free space or raise the budget |
| `NotComplete { verified, total }` | `finalize` before every chunk is verified | wait for `RxState::FinalVerify` |
| `FinalHashMismatch` | the rebuilt file's SHA-256 differs from the manifest; nothing is published | show an error, discard the data |
| `OutOfMemory { chunks }` | a very large file's state does not fit in memory | tell the user |
| `Corrupt(String)` | a persisted session is damaged | delete its folder |
| `Suspended(String)` | the session is suspended, after an I/O error for example | show the reason |

`Ff1Ingest::ingest_block` returns `Padding`, `Accepted { .. }` or `Refused(BlockRefusal)`, the
refusals being `Mire` (test pattern), `NoTag`, `Code(u8)` (code outside the set, for instance an
experimental code under `Ff1CodeSet::Decided`), `Length`, `Kind(u8)`, `Esi(u32)` and `Chunk(u32)`.
`ingest_state` returns counters (`StateIngest`), summed by `Ff1Ingest::stats()`.

## Receiver states

`Receiver::state()` returns an `RxState`; the C interface has the same list as `VQRX_STATE_*`,
plus `LOST`.

| State | Meaning |
|---|---|
| `Searching` | no manifest yet |
| `ManifestPending` | data arrives and waits in a small buffer, the manifest is not complete |
| `AwaitConfirmation` | a manifest waits for consent: read `pending_manifest()`, then `confirm` |
| `Receiving` | accepted, chunks being rebuilt |
| `FinalVerify` | every chunk verified: call `finalize` |
| `Complete` | file published |
| `Paused` | `pause()` was called |
| `LowStorage` | the storage budget is used up and new symbols are refused |
| `Error` | the active session is suspended; read `snapshot().error` |

`Receiver::snapshot()` returns a `Progress`: state, error, manifest, file size, verified bytes,
symbols needed and useful, chunk counts and a bounded chunk map. Verified bytes only move when a
whole chunk is verified.

Lower-level calls (`ingest_v1`, `ingest_symbol`, `ingest_manifest`) return an `IngestOutcome`. Its
`ManifestOutcome` can be `Active`, `AwaitingConfirmation`, `Resumed`, `OtherSessionActive`,
`Collision`, `ResumeFailed` or `Rejected(ManifestReject)`, the reject being `TagMismatch`,
`Invalid` or `TooLarge`. `SymbolOutcome` says what happened to a symbol: `Stored`, `Duplicate`,
`Conflict`, `Buffered`, `RefusedLowStorage` and ten more.

## Real-time pipeline

`ff1::realtime::Ff1Realtime::submit` never blocks. It returns `Accepted`, `RefusedQueueFull` (the
image is dropped and counted), `RefusedInvalid` or `RefusedStopped`. The pipeline publishes
`RealtimeEvent::Frame`, `State`, and `Abandoned` when a state is dropped because a queue was full
(`AbandonCause::BeforeCalibration` or `BeforeLdpc`). On the emission side, P0's
`FramePipeline` yields `PipelineEvent::Frame`, `Pending` (show the previous image again),
`Failed(TxError)` once, and `Closed`.

## C status codes

From `vorqalux.h`. Values never change once assigned. Zero is success, positive
values are information, negative ones are errors.

| Code | Value | Meaning |
|---|---|---|
| `VQ_OK` | 0 | success |
| `VQ_NO_EVENT` | 1 | nothing to return, for example no offer waiting |
| `VQ_SKIPPED` | 3 | image ignored without a copy (source on standby) |
| `VQ_E_INVALID_HANDLE` | -1 | unknown, destroyed or invented handle |
| `VQ_E_INVALID_ARGUMENT` | -2 | null pointer, string not UTF-8, value out of range |
| `VQ_E_BUFFER_TOO_SMALL` | -3 | output buffer (or image) too short; `*needed` says how much |
| `VQ_E_PAUSED` | -5 | reception paused, image refused and counted |
| `VQ_E_CLOSED` | -6 | handle closed (finalized, or after `VQ_E_INTERNAL`) |
| `VQ_E_INTERNAL` | -8 | internal error, panic caught |
| `VQ_E_QUEUE_FULL` | -9 | input queue full, image dropped and counted, not fatal |
| `VQ_E_INVALID_STATE` | -10 | call out of the expected order |
| `VQ_E_STORE_IN_USE` | -11 | the store is open through another handle |
| `VQ_E_IO` | -12 | input or output error |
| `VQ_E_INVALID_CONFIG` | -13 | configuration refused |
| `VQ_E_UNKNOWN_SESSION` | -14 | no such session |
| `VQ_E_FILE_TOO_LARGE` | -15 | announced file above the limit |
| `VQ_E_INSUFFICIENT_STORAGE` | -16 | disk budget too small |
| `VQ_E_FINAL_HASH_MISMATCH` | -17 | SHA-256 of the rebuilt file is wrong, nothing published |
| `VQ_E_OUT_OF_MEMORY` | -18 | not enough memory |
| `VQ_E_CORRUPT` | -19 | damaged persisted session |
| `VQ_E_ABI_MISMATCH` | -21 | header and library versions do not match |
| `VQ_E_NOT_COMPLETE` | -22 | no file published, reception incomplete |
| `VQ_E_NO_ACTIVE_SESSION` | -23 | no accepted session |
| `VQ_E_TAG_COLLISION` | -24 | two manifests with the same tag |
| `VQ_E_SUSPENDED` | -25 | session suspended |
| `VQ_E_CANCELLED` | -28 | preparation cancelled, or emission stopped before it began |
| `VQ_E_EMISSION` | -29 | error in the emission session or its precomputation |

Reserved and not returned yet: `VQ_IN_PROGRESS` (2), `VQ_E_BUSY` (-4), `VQ_E_BACKLOG_FULL` (-7),
`VQ_E_EXPERIMENTAL_DISABLED` (-20), `VQ_E_UNSUPPORTED_FAMILY` (-26), `VQ_E_HALTED` (-27). The
final reception result is a `vqrx_result` whose `status` is `VQRX_RESULT_PASS` (1) only when the
file is published and its SHA-256 read back from disk matches.

## Codes of the internal Android bridges

The published Android app (0.3.5) does not use the C table; its two JNI libraries keep their own codes
(JNI interface version 2), which the C table was built from. Exceptions start with a bracketed
code such as `[INVALID_HANDLE]`, `[STORE_IN_USE]` or `[FINAL_HASH_MISMATCH]`. Per image, the
reception bridge returns -1 to -10; -4, -7 and -9 mean an image was dropped and counted. The
emission bridge (`libvq_ffi_tx.so`) adds `[CANCELLED]` and `[EMISSION]` and returns -1, -2, -3,
-4 or -9 in the display loop. Some of these numbers mean something else in the C table (-3, -4,
-9, -10): do not mix the two.
