# C and C++

This page takes you through the two C programs that ship with the interface: one sends a file as
states, the other rebuilds it from those states. The project tests compile both with the C
compiler of the machine and run them. The interface is experimental.

[Overview](index.md) · [Rust](rust.md) · C and C++ · [Android](android.md) · [Web](web.md) ·
[Other platforms](other-platforms.md) · [Protocol](protocol.md) · [Reference](reference.md)

## Where it stands

This guide describes ABI 3.5, the one of the sources on the main branch of the repository.
The iPhone application contains 3.2 since version 0.3.3, on the App Store since 2026-12-24; its version
0.3.2 contains 3.0 (18 reception functions). In the public repository, the header is at 3.2 from the
tag `windows-v0.3.2` (2026-12-23) on. Both libraries are published as archives for Windows, Linux and
Intel Macs, at ABI 3.4, since 2026-12-29 ([download an archive](#download-an-archive)). The Android, Windows,
Linux and macOS applications do not use this interface.

The header `crates/capi/include/vorqalux.h` declares two libraries. `vorqalux_rx` exports 25
functions prefixed `vqrx_`, `vorqalux_tx` exports 19 prefixed `vqtx_`; no symbol is exported by
both, so an app can ship one direction only. The ABI is 3.5 and the header says
`VQ_ABI_EXPERIMENTAL 1`: until that becomes 0, a minor version may still change a signature;
any such change is announced by the ABI number and in the changelog. Version 3.1 only adds to
3.0: no signature or structure has changed, and a program written for 3.0 that asks
`vqrx_check_abi(3, 0)` works as it is. It brings YUYV frames ("Receive" section), recognition of a
received text or link, and the profile identity in the identity JSON (sections of the same name,
further down). The JNI functions that
`vorqalux_rx` exports for the Kotlin class `com.vorqalux.sdk.internal.RxNative`, which work on
the same handles as the `vqrx_` functions, are part of the same ABI and follow the same rule
([android.md](android.md)).

Version 3.2 (2026-12-23) changes no signature, no structure and no macro other than
`VQ_ABI_MINOR`. On the receiving side, three things a host written for 3.1 can see do change:

- `symbols_needed` and `symbols_useful` in `vqrx_progress_info` no longer count the zero padding
  that the receiver already knows: 1 symbol needed instead of 1,024 for a 55-byte text. Equal
  values do not mean that the file is received: wait until `state` is `VQRX_STATE_COMPLETE`.
  (`VQRX_PROGRESS_FINISHED` only says that `vqrx_finalize` has been called, even if nothing was
  received.) A host that reads `state` from time to time can miss `VQRX_STATE_COMPLETE`: a pause or
  the offer of another file can replace it at once in that field, and the offer can stay there even
  after `vqrx_finalize`. The sure way to know is the result of `vqrx_finalize` (once only: it stops
  the reception): `VQRX_RESULT_PASS` says that the file is published and that its SHA-256, read back, equals the
  manifest's. A host that computes 1,024 symbols per chunk itself no longer finds the same total.
- A small file can be complete before 1,024 symbols have been received.
- `host`, in the JSON of `vqrx_classify_delivered`, is in ASCII lower case. The sources have
  carried both forms under the number 3.1; 3.2 is the first number that guarantees it.

A program that asks for 3.0 or 3.1 is still accepted. One that relies on these values asks for
`vqrx_check_abi(3, 2)`. Nothing changes on the sending side.

Version 3.3 (2026-12-28) adds nothing to the C interface: one more JNI function in `vorqalux_rx`,
`nativeClassifyDelivered`, for the Kotlin SDK ([android.md](android.md)). No function, structure,
value or macro changes other than `VQ_ABI_MINOR`. A C program that asks for `vqrx_check_abi(3, 2)`
works as it is with a 3.3 library. It has been tried on Windows with MSVC and, on Linux x86_64 and on an
Intel Mac, by the checks of the 3.3.0 archives.

Version 3.4 (2026-12-28) adds six reception functions, `vqrx_source_config` and `vqrx_observation`
([several cameras and diagnostics](#several-cameras-and-diagnostics)); nothing that existed changes, and a
program compiled with the 3.3 header works without being recompiled. One that uses them asks for
`vqrx_check_abi(3, 4)`. It has been tried on simulated images: on Windows with MSVC, on Linux (full test
suite of the repository: 1,412 tests passed, 0 failed) and on an Intel Mac (tests of the interface: 58 for
reception, 25 for emission). Not run for 3.4: real cameras, an Android device, Apple Silicon, iOS.

Version 3.5 (2026-12-30) is in no published archive. It adds one consent value,
`VQRX_CONSENT_MANUAL_AUTO_RESUME`, described under "Receive"; nothing that existed changes, and a 3.4 program
works without being recompiled. One that uses this value asks for `vqrx_check_abi(3, 5)`. For 3.5, the
tests of the C interface, on simulated images, were run on Windows with MSVC only; for Android, see further down.

Only the FF1 profile is exposed. The tests of the interface pass on Windows with MSVC and on Linux
with gcc and g++ 15, under `-Wall -Wextra -Werror` (53 tests passed on an Ubuntu machine on
2026-12-17, in 3.0). The 3.1 additions have been tried on Windows with MSVC and, on 2026-12-22,
on Linux with gcc 15.2 (full test suite of the repository, C programs of 3.1 included: 1,094
tests passed, 0 failed, 20 ignored at revision `a161265`). Not run for 3.1: Clang on Linux, the XCTest
suite on iOS, a 32-bit target, a real YUY2 webcam. Version 3.2 has been tried on
Windows with MSVC and on Linux with gcc 15.2. On 2026-12-24, the tests of the interface at version
3.2, C programs included, passed on an Intel Mac under macOS 10.15 with Apple clang 12 (TEST: 63
tests passed, 0 failed); the C interface has not been tried on Apple Silicon, and there is no archive for those Macs. The libraries are also built for iOS (arm64), as a static
library, by the pipeline that builds the iPhone application, and that application uses them: 3.2
since its version 0.3.3, 3.0 before. The tests of the interface are not run there. Since
2026-12-27 they are also built for Android (arm64-v8a and x86_64) by
`tools/build-android-sdk-libs.sh`, for the AAR of the Kotlin SDK. The arm64-v8a ones were loaded on
a phone (Galaxy S24+) by the test application of that SDK, on 2026-12-30, then on 2026-12-31 with the published AAR, for
a simulated transfer, without a camera. On 2027-01-01 the VORQALUX app built from the source code used them with the
camera of a phone of the same model ([android.md](android.md#trial-with-a-camera)); x86_64 has not been tried on a device.

Each library crate declares a dynamic library only (`cdylib`, in `crates/capi/rx/Cargo.toml` and
`crates/capi/tx/Cargo.toml`), on purpose: the library has the same name as the Rust facade crate
(`vorqalux_rx`, `vorqalux_tx`), and no Rust library (`rlib`) of that name is added next to the
facade's. On the iPhone, the only form tried is the static library that
`tools/build-ios-libs.sh` builds for the application, prelinked by default; on the Mac, only the
dynamic library (`.dylib`), the one of the tests and of the archive. A dynamic
framework for iOS or macOS has never been built or tried.

C++ has nothing of its own yet. The header has `extern "C"` guards and can be included from C++
as is.

## Build and run the examples

From the root of the repository:

```sh
cargo build --release -p vorqalux-capi-rx -p vorqalux-capi-tx
cargo test -p vorqalux-capi-rx --test exemple_c -p vorqalux-capi-tx --test aller_retour_c
```

The first command leaves `vorqalux_rx.dll` and `vorqalux_tx.dll`, with their import libraries
`vorqalux_rx.dll.lib` and `vorqalux_tx.dll.lib`, in the release folder of your Cargo target
directory; on Linux they are `libvorqalux_rx.so` and `libvorqalux_tx.so`. The second compiles `crates/capi/examples/vqtx_emettre.c` and `vqrx_recevoir.c` and runs
them. On 2026-12-16 it gave 4 tests passed: the C sender's states are read back by the Rust and C
receivers, the C receiver rebuilds the same file as the Rust one, accepts in advance only the file
whose SHA-256 it was given, and resumes an interrupted session only after a new consent,
except with `--reprise-auto` (since 3.5).

The programs exchange images through a small file format of their own, `vqframes`: the 8 bytes
`VQFRAMES`, width and height as little-endian `uint32`, then the 8-bit images one after the
other. A real app takes its images from a camera. The programs are commented in French.

## Download an archive

To link a C program without the repository, take the archive of your system from the GitHub release
`capi-v3.4.0`, published on 2026-12-29 ([releases page](https://github.com/freeKC/VORQALUX/releases)). Its
`SHA256SUMS` file gives the fingerprints.

| Archive | System | Signature |
|---|---|---|
| `vorqalux-capi-3.4.0-windows-x64.zip` | Windows x64, with the Microsoft Visual C++ runtime | DLLs signed (Authenticode) |
| `vorqalux-capi-3.4.0-linux-x86_64.tar.gz` | Linux x86_64, glibc 2.30 or later | not signed |
| `vorqalux-capi-3.4.0-macos-x86_64.tar.gz` | macOS 10.15 or later, Intel Mac | libraries signed (Developer ID) and notarised by Apple |

Each one holds both libraries, `vorqalux.h`, the two examples, a README with the compiler commands, the
license and the notices of third-party components. It was built and checked on its own system, and the
examples were compiled against it alone, outside the repository, on a simulated reception (TEST, no
camera and no screen). The interface stays experimental. In the version, the first two numbers are those
of the ABI; the third is the rank of the archive for that ABI.

The release `capi-v3.3.0` stays online. A program compiled with its header works unchanged with the 3.4
libraries.

## Build an archive yourself

The script below builds one from the sources, for the machine you are on:

```sh
bash tools/build-capi-archive.sh --sortie FOLDER
```

It holds both libraries in release build, `vorqalux.h`, the two examples, a README with the compiler
commands, the license, the notices of third-party components and a `SHA256SUMS` file. Before writing
it, the script unpacks it outside the repository, checks its content and the exported symbols, then
compiles both examples against it alone and compares what they receive and send with the reference
of the project. Tried on Windows x64 with MSVC on 2026-12-28 (TEST, simulated images, no camera and no
screen), and the same day on Linux x86_64, on a recent distribution, and on an Intel Mac under macOS
10.15. It has not been run on Apple Silicon. The libraries are not signed, unless
you give the script your own signing command (`--signer COMMAND`, on Windows and macOS; the header of the
script says how it is called). The Windows ones need the Microsoft Visual C++ runtime
(`VCRUNTIME140.dll`), which is not in the archive.

On Linux, the archive needs the glibc of the machine that built it. The `--conteneur` option builds the
libraries in a Debian 11 container (with podman), so that they need glibc 2.31 at most. Tried on
2026-12-28 on a Linux x86_64 machine: the archive it gave needs glibc 2.30.

## Rules shared by both libraries

Handles are opaque `uint64_t`, never reused, and tagged by direction: a sender handle passed to a
`vqrx_` function, a made-up value or a destroyed handle gives `VQ_E_INVALID_HANDLE`, never a memory
access.

Every structure starts with `struct_size`; use the `*_INIT` macros. On input the library accepts
any size from the 3.0 one up to its own and zero-fills what is missing; bytes beyond what it
knows must be zero, and every `reserved` field must be zero. On output it writes
`min(struct_size, its own size)` bytes and puts that number in `struct_size`.

Input strings are UTF-8 pointer plus length. Output strings take two calls: one with `cap = 0` to
read `*needed`, an allocation, then the real call. Buffers you pass are borrowed for the duration
of the call only.

No panic crosses the boundary. Any internal error, `VQ_E_INTERNAL`, closes the handle: after it
you get `VQ_E_CLOSED`, and only the destruction (and `vqtx_halt` for a sender) remains allowed.
`*_last_error_message` describes the last error of the calling thread, in French; a later success
does not clear it, so read it right after the failing call, and test the code, never the text.

Every function returns a `vq_status`: 0 for success, positive for information, negative for an
error. The values never change; the table is in the header and in [reference.md](reference.md).

All functions may be called from any thread. These block and must stay off your UI thread:
`vqrx_open`, `vqrx_pause`, `vqrx_finalize`, `vqrx_destroy`, `vqtx_prepare_file`,
`vqtx_prepare_bytes`, `vqtx_start`, `vqtx_finish_json`, `vqtx_destroy`.

## Receive

Check the ABI, then open a receiver on a folder. `disk_budget` is mandatory and applies to each
session (the offered file and its temporary data), not to the whole store. Consent is manual by
default; `VQRX_CONSENT_EXPECTED_SHA256` accepts in advance the one file with that SHA-256.

<!-- snippet: crates/capi/examples/vqrx_recevoir.c from="/* 3. Ouverture" to="s = vqrx_open(&cfg, &rx);" -->
```c
  /* 3. Ouverture : magasin, budget disque obligatoire, consentement. */
  cfg.storage_root = magasin;
  cfg.storage_root_len = strlen(magasin);
  cfg.disk_budget = (uint64_t)1 << 30;
  cfg.advanced_json = avance;
  cfg.advanced_json_len = strlen(avance);
  if (avec_sha) {
    cfg.consent = VQRX_CONSENT_EXPECTED_SHA256;
    memcpy(cfg.expected_sha256, attendu, 32);
  }
  s = vqrx_open(&cfg, &rx);
```

Then submit images. `vqrx_submit_frame` copies the Y plane and returns at once, from any thread;
`VQ_E_QUEUE_FULL` means that image was dropped and counted, nothing worse. Frames are 2 to 16384
pixels on each side and `pixel_format` says how to read them; there is no pixel stride field, the
format gives it:

- `VQ_PIXEL_Y8`: an 8-bit luminance plane, one byte per pixel, `row_stride` bytes from one row to
  the next (at least `width`). From an NV12 camera, pass the Y plane as it is, with its row
  stride.
- `VQ_PIXEL_YUYV` (value 6, since 3.1): the YUY2 frame as a webcam delivers it on Windows or
  Linux, luminance and colour interleaved (`Y0 U Y1 V`), two bytes per pixel. `width` must be
  even, `row_stride` is at least `2 * width` and the buffer at least
  `(height - 1) * row_stride + 2 * width` bytes. The library reads the luminance bytes only,
  extracting them during the copy it makes anyway: the host no longer builds a Y8 plane. The same
  frame given as YUYV or as Y8 gives the same decoded states and the same file (test
  `tests_abi31` of `crates/capi/rx` and the C example with `--yuyv`). The byte order cannot be
  seen in the frame: a UYVY frame (`U Y0 V Y1`) declared as `VQ_PIXEL_YUYV` is accepted, but the
  library then reads the colour as luminance and nothing is decoded, with no error. Pass only
  frames where the luminance is in the even bytes.

Any other `pixel_format`, an odd width in YUYV or a row stride that is too short return
`VQ_E_INVALID_ARGUMENT`; a buffer that is too short returns `VQ_E_BUFFER_TOO_SMALL`. Nothing of an
offered file is written before `vqrx_confirm`. A session that
was accepted, then interrupted, comes back as an offer flagged `VQRX_OFFER_RESUMABLE` and resumes
only after a new `vqrx_confirm` (or if its SHA-256 is the expected one). Since 3.5,
`cfg.consent = VQRX_CONSENT_MANUAL_AUTO_RESUME` resumes it without an offer as soon as its manifest is seen
again, even in another process, if it is the first content the reception sees; as soon as another one, even a new
one, has been offered or received, it is offered and waits for the consent, like any new, modified or renamed
content. An impossible resume is offered too, and `vqrx_confirm` returns the error. The consent holds as long as the
session is in the store: not confirming erases nothing, `vqrx_delete_session` does. Put the store where only your
application writes. Confirm before `vqrx_finalize`: after it, `vqrx_confirm` may still return `VQ_OK`, but nothing
more is received. With `--interrompre N` the example stops after N images without finalizing, which is how the tests exercise that path.
With `--yuyv` it submits every image as YUYV, as a YUY2 webcam would.

<!-- snippet: crates/capi/examples/vqrx_recevoir.c from="/* 4. Images soumises" to="IMAGES %llu" -->
```c
  /* 4. Images soumises une à une ; l'offre est montrée, et acceptée seulement avec --oui. */
  while (fread(plan, 1, (size_t)w * h, f) == (size_t)w * h) {
    vqrx_frame fr = VQRX_FRAME_INIT;
    fr.present = VQRX_FRAME_HAS_TIMESTAMP | VQRX_FRAME_HAS_FRAME_NUMBER;
    fr.width = w;
    fr.height = h;
    fr.row_stride = w;
    fr.data = plan;
    fr.len = (size_t)w * h;
    if (yuyv) {
      /* Image YUY2 : Y0 U Y1 V ; la bibliothèque ne lit que la luminance (ABI 3.1). */
      size_t k;
      for (k = 0; k < (size_t)w * h; k++) {
        entrelace[2 * k] = plan[k];
        entrelace[2 * k + 1] = (uint8_t)((k & 1) != 0 ? 0x30 : 0xC0); /* couleur : sans effet */
      }
      fr.pixel_format = VQ_PIXEL_YUYV;
      fr.row_stride = 2 * w;
      fr.data = entrelace;
      fr.len = (size_t)w * h * 2;
    }
    fr.timestamp_ns = (int64_t)(numero * 8333333u); /* 120 images par seconde */
    fr.frame_number = numero++;
    s = vqrx_submit_frame(rx, &fr);
    if (s < 0 && s != VQ_E_QUEUE_FULL) {
      erreur("vqrx_submit_frame", s);
      break;
    }
    attendre_traitement(rx);
    if (!accord && !avec_sha) {
      vqrx_offer o = VQRX_OFFER_INIT;
      if (vqrx_pending_offer(rx, &o) == VQ_OK &&
          (oui || !offre_montree || memcmp(offre_vue, o.session_id, 32) != 0)) {
        char id[65], sha[65];
        memcpy(offre_vue, o.session_id, 32);
        offre_montree = 1;
        hex(o.session_id, 32, id);
        hex(o.file_sha256, 32, sha);
        printf("OFFRE nom=%s taille=%llu sha256=%s session=%s reprise=%d\n", o.name,
               (unsigned long long)o.file_size, sha, id, (o.flags & VQRX_OFFER_RESUMABLE) ? 1 : 0);
        if (oui) {
          s = vqrx_confirm(rx, o.session_id);
          if (s != VQ_OK) {
            erreur("vqrx_confirm", s);
          } else {
            printf("ACCORD session=%s (option --oui)\n", id);
            accord = 1;
          }
        }
      }
    }
    if (interrompre > 0 && numero >= interrompre) break;
  }
  fclose(f);
  if (interrompre > 0 && numero >= interrompre) {
    /* Arrêt sans finalisation : données rendues durables, magasin libéré. */
    free(plan);
    free(entrelace);
    printf("INTERROMPU %llu\n", (unsigned long long)numero);
    s = vqrx_destroy(rx);
    if (s != VQ_OK) erreur("vqrx_destroy", s);
    return 3;
  }
  free(plan);
  free(entrelace);
  printf("IMAGES %llu\n", (unsigned long long)numero);
```

`attendre_traitement` makes the example give the same result on a fast or a slow machine. A camera
does not wait; it lets the queue drop frames.

`vqrx_finalize` blocks: it processes what remains, publishes the file if it is complete, and
reads its SHA-256 back from disk. It runs once; later calls return the same result, or the same
error. `VQRX_RESULT_PASS` is the only status that means you have the file.

<!-- snippet: crates/capi/examples/vqrx_recevoir.c from="/* 5. Fin" to="s = vqrx_destroy(rx);" -->
```c
  /* 5. Fin : images restantes traitées, fichier publié s'il est complet, SHA-256 relu. */
  s = vqrx_finalize(rx, &res);
  if (s != VQ_OK) {
    erreur("vqrx_finalize", s);
  } else {
    char sha[65];
    size_t n = 0;
    char *chemin;
    hex(res.sha256, 32, sha);
    printf("RESULTAT statut=%u taille=%llu sha256=%s\n", (unsigned)res.status,
           (unsigned long long)res.file_size, sha);
    if (vqrx_final_path(rx, NULL, 0, &n) == VQ_E_BUFFER_TOO_SMALL) {
      chemin = (char *)malloc(n);
      if (chemin != NULL && vqrx_final_path(rx, chemin, n, &n) == VQ_OK) printf("FICHIER %s\n", chemin);
      free(chemin);
    }
    if (bilan != NULL && vqrx_result_json(rx, NULL, 0, &n) == VQ_E_BUFFER_TOO_SMALL) {
      char *json = (char *)malloc(n);
      FILE *b = fopen(bilan, "wb");
      if (json != NULL && b != NULL && vqrx_result_json(rx, json, n, &n) == VQ_OK) {
        fwrite(json, 1, n - 1, b);
      }
      if (b != NULL) fclose(b);
      free(json);
    }
    code = res.status == VQRX_RESULT_PASS ? 0 : 1;
  }

  /* 6. Fermeture : données durables, magasin libéré. */
  s = vqrx_destroy(rx);
```

## Several cameras and diagnostics

Since 3.4, several cameras that film the same screen can feed one reception. `vqrx_declare_source`
declares a source (1 to 7; source 0 exists from `vqrx_open` on and stays the one of `vqrx_submit_frame`),
`vqrx_submit_source_frame` submits an image to it, with the same formats and the same codes, and
`vqrx_stop_source` stops it and loses nothing of what it brought. An unknown or stopped source gives
`VQ_E_INVALID_STATE`. Each source takes threads, within `max_pipeline_threads` (`advanced_json`).
`vqrx_observation`, optional, carries the capture generation, to change when the camera is reopened, the
exposure and the ISO sensitivity; the last two are copied into the snapshot, with no effect on the reception.

As soon as two sources run, one that does not see the screen is put on standby: after 60 processed images
without a signal, only one in 10 is analysed and submitting the others gives `VQ_SKIPPED`, until the signal is
back. Source 0 is never put on standby, unless you declare it with `VQRX_STANDBY_ALLOWED`;
`VQRX_STANDBY_EXEMPT` protects another one. `standby_after_frames` and `standby_every` (`advanced_json`) set
the thresholds.

`vqrx_set_device_state` copies into the snapshot the temperature and battery values the host has read; the
accepted JSON fields and their units are in the header, an unknown field is refused.

`vqrx_start_trace` writes that snapshot every second to the file you give, until `vqrx_stop_trace`. An existing
file is replaced and a symbolic link is followed: do not pass a path that comes from elsewhere. A line is 11 to
23 KiB for one or two sources; the trace stops by itself at the limit you give, 128 MiB by default. It holds no
byte of the received content, but its name, size, SHA-256 and the path where it is published. A write error
closes the trace, never the reception; `vqrx_stop_trace` then gives `VQ_E_IO`, and otherwise tells whether the
limit was reached. The SHA-256 of a very small content, a code for instance, is enough to find it by trial. Give
each receiver its own file.

Tried with two sources on simulated images, one in Y8, the other in YUYV: same file, same SHA-256, as with
one. Never with real cameras.

## Recognize a received text or link

Since 3.1, `vqrx_classify_delivered` tells whether a received and verified file is an ordinary
file, a short text or a single link, following the rule of ADR 0019
(`docs/adr/0019-textes-et-liens-partages.md`): a name ending in `.txt`, at most 64 KiB of valid
UTF-8, and a link if that text, with leading and trailing blanks removed, is nothing but an
accepted `http` or `https` address. It is the function of the receiving core that the JNI bridge
of the Android application already calls, with no second implementation.

<!-- snippet: crates/capi/include/vorqalux.h from="vq_status vqrx_classify_delivered(" to="char *buf, size_t cap, size_t *needed);" -->
```c
vq_status vqrx_classify_delivered(const char *name, size_t name_len,
                                  const uint8_t *data, size_t len,
                                  char *buf, size_t cap, size_t *needed);
```

It takes no handle. Call it after a `VQRX_RESULT_PASS` finalization, with the sanitized name of
the published file (field `final_file.safe_name` of `vqrx_result_json`) and its bytes: the whole
file, or its first `VQRX_DELIVERED_HEAD_BYTES` (65,537) bytes, which are enough. It writes, in two
calls like the other outputs, a one-line JSON with the schema `vorqalux-delivered-1`:
`"kind":"file"`; `"kind":"text"` with `text`, the text to copy or share as it is, and `display`,
the rendering to show, where control, invisible and direction characters are replaced by U+FFFD;
or `"kind":"link"` with `url`, the only address to show and then open, and `host`, to show alone
on its line. `host` is in ASCII lower case (`www.exampIe.com`, with a capital I, would read as
`www.example.com`); `url` keeps the case received. Tolerate extra fields and treat an unknown
`kind` as `file`.

It classifies, nothing more. It opens nothing, launches nothing, reads no file, does not touch the
network and resolves no name. A `link` is an address that follows the grammar of the rule, not an
opinion on whether the site can be trusted. Open a link only on a gesture of the user and, in that
gesture, call the function again on the address (a name ending in `.txt`, the bytes of the
address) and open only the `url` it returns. A name that is not UTF-8, or a null pointer with a
length, returns `VQ_E_INVALID_ARGUMENT`. The 530 cases of the rule (130 vectors written by hand
and 400 generated cases) are replayed through the C entry point and by a C program built as C and
as C++: every answer is the one of the Rust function, byte for byte.

## Identity of the libraries

`vqrx_engine_info_json` and `vqtx_engine_info_json` return the identity of the library:
`library`, `package`, `version`, `abi_major`, `abi_minor`, `experimental`, `direction`,
`profiles` and `accelerations`, plus `runtime` for reception, `txlog_format` and `clock` for
emission. Version 3.1 adds `profile_details`, removing or changing nothing: one object per profile
of `profiles`, with its identifier `id` (`"FF1"`), its revision `revision` (`"H"`: the FF1-H
revision, which did not change the version byte of the banner) and `banner_version`, the version
byte of its banner as a number (241, that is `0xF1`). These values come from the constants of the
profile's code.

```json
"profiles": ["FF1"],
"profile_details": [{"id": "FF1", "revision": "H", "banner_version": 241}]
```

## Send

The sender is pulled by the host. You prepare a file, start the emission in the area you have,
then at every refresh of your screen `vqtx_stage` writes the next state into your buffer,
`vqtx_commit` makes it showable once you have copied it, and `vqtx_on_vsync` tells you whether to
show it now. `vqtx_halt` stops at once, from any thread, and wakes a `vqtx_stage` that is waiting.

Call `vqtx_set_clock_anchor` once per process, before the first emission, with the monotonic clock
you will pass to `vqtx_on_vsync`; the closing report says in its `clock_anchor` field whether it
was set.

<!-- snippet: crates/capi/examples/vqtx_emettre.c from="/* 3. Démarrage dans la zone" to="(unsigned)info.hold, (unsigned)info.module);" -->
```c
  /* 3. Démarrage dans la zone : la bibliothèque décide la trame (taille, origine, module). */
  zone.width = largeur;
  zone.height = hauteur;
  zone.refresh_hz = hz;
  zone.mode_hz = hz;
  zone.label = "écran simulé";
  zone.label_len = strlen(zone.label);
  s = vqtx_start(tx, reglages, strlen(reglages), &zone, journal, strlen(journal), &info);
  if (s != VQ_OK) {
    erreur("vqtx_start", s);
    vqtx_destroy(tx);
    return 2;
  }
  printf("TRAME %ux%u origine=%u,%u tenue=%u module=%u\n", (unsigned)info.frame_width,
         (unsigned)info.frame_height, (unsigned)info.origin_x, (unsigned)info.origin_y,
         (unsigned)info.hold, (unsigned)info.module);
```

The library chooses the frame inside your area and returns its size, its origin in the area, the
hold in refreshes and the module. Draw the frame at that origin, one frame pixel per screen pixel,
and keep the rest of the area dark. Pass the measured refresh rate, not the nominal one.

<!-- snippet: crates/capi/examples/vqtx_emettre.c from="/* 4. Boucle de présentation" to="  fclose(out);" -->
```c
  /* 4. Boucle de présentation simulée : un tour par rafraîchissement. */
  while (montres < etats) {
    uint32_t issue = 0, action = 0, pret = 0;
    if (!reserve) {
      s = vqtx_stage(tx, attente, taille, VQ_PIXEL_Y8, 60000, &issue);
      if (s != VQ_OK) {
        erreur("vqtx_stage", s);
        break;
      }
      if (issue == VQTX_STAGE_STAGED) {
        s = vqtx_commit(tx, &pret);
        if (s != VQ_OK) {
          erreur("vqtx_commit", s);
          break;
        }
        reserve = pret != 0;
      } else if (issue != VQTX_STAGE_NOT_READY && issue != VQTX_STAGE_BUSY) {
        break; /* production finie ou arrêtée */
      }
    }
    s = vqtx_on_vsync(tx, t, &action);
    if (s != VQ_OK) {
      erreur("vqtx_on_vsync", s);
      break;
    }
    if (action == VQTX_VSYNC_SHOW) {
      uint8_t *x = affiche;
      affiche = attente;
      attente = x;
      reserve = 0;
      fwrite(affiche, 1, taille, out);
      montres++;
    } else if (action == VQTX_VSYNC_FINISHED || action == VQTX_VSYNC_STOPPED) {
      break;
    }
    t += (uint64_t)(1e9 / hz);
  }
  fclose(out);
```

`vqtx_stage` writes your buffer only when it returns `VQTX_STAGE_STAGED` and leaves it untouched
otherwise, so the buffer needs no initialization. Two calls on the same handle are serialized.
`vqtx_on_vsync` never waits for a state; `VQTX_VSYNC_UNDERFLOW` means the state stays one more
refresh because the next one was not ready.

<!-- snippet: crates/capi/examples/vqtx_emettre.c from="/* 5. Arrêt immédiat" to="ETATS %lu" -->
```c
  /* 5. Arrêt immédiat, puis bilan (attend la fin du pré-calcul). */
  vqtx_halt(tx);
  {
    size_t n = 0;
    if (vqtx_finish_json(tx, motif, strlen(motif), NULL, 0, &n) == VQ_E_BUFFER_TOO_SMALL) {
      char *bilan = (char *)malloc(n);
      if (bilan != NULL && vqtx_finish_json(tx, motif, strlen(motif), bilan, n, &n) == VQ_OK) {
        const char *horloge = strstr(bilan, "\"clock_anchor\":");
        printf("BILAN %.200s\n", bilan);
        if (horloge != NULL) printf("HORLOGE %.40s\n", horloge + strlen("\"clock_anchor\":"));
      }
      free(bilan);
    }
  }
  printf("ETATS %lu\n", montres);
```

## Points of attention

Free what you allocated for the two-call outputs with your own `free`; the library never hands you
memory to free. The library draws nothing, so the flicker warning and the stop control are yours
([index.md](index.md)).

## Still to come

A delivered build for macOS, a static library for Apple shipped apart from the iPhone
application (today it is produced by the build script of that application only), and a thin C++
layer (RAII owners for the handles).
