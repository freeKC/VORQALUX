# C and C++

This page takes you through the two C programs that ship with the interface: one sends a file as
states, the other rebuilds it from those states. The project tests compile both with the C
compiler of the machine and run them. The interface is experimental.

[Overview](index.md) · [Rust](rust.md) · C and C++ · [Android](android.md) · [Web](web.md) ·
[Other platforms](other-platforms.md) · [Protocol](protocol.md) · [Reference](reference.md)

## Where it stands

The header `crates/capi/include/vorqalux.h` declares two libraries. `vorqalux_rx` exports 18
functions prefixed `vqrx_`, `vorqalux_tx` exports 19 prefixed `vqtx_`; no symbol is exported by
both, so an app can ship one direction only. The ABI is 3.0 and the header says
`VQ_ABI_EXPERIMENTAL 1`: until that becomes 0, a minor version may still change a signature.
Any such change is announced by the ABI number and in the changelog. The JNI functions that
`vorqalux_rx` exports for the Kotlin class `com.vorqalux.sdk.internal.RxNative`, which work on
the same handles as the `vqrx_` functions, are part of the same ABI and follow the same rule
([android.md](android.md)).
Only the FF1 profile is exposed. The tests of the interface pass on Windows with MSVC and on Linux
with gcc and g++ 15, under `-Wall -Wextra -Werror` (53 tests passed on an Ubuntu machine on
2026-12-17). The libraries are also built for iOS (arm64), as a static library, by the pipeline
that builds the iPhone application, and that application uses them. They have not been built for
Android or macOS yet.

Each library crate declares a dynamic library only (`cdylib`, in `crates/capi/rx/Cargo.toml` and
`crates/capi/tx/Cargo.toml`), on purpose: the library has the same name as the Rust facade crate
(`vorqalux_rx`, `vorqalux_tx`), and no Rust library (`rlib`) of that name is added next to the
facade's. On Apple systems, the only form tried is the static library that
`tools/build-ios-libs.sh` builds for the iPhone application, prelinked by default. A dynamic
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
whose SHA-256 it was given, and resumes an interrupted session only after a new consent.

The programs exchange images through a small file format of their own, `vqframes`: the 8 bytes
`VQFRAMES`, width and height as little-endian `uint32`, then the 8-bit images one after the
other. A real app takes its images from a camera. The programs are commented in French.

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
pixels on each side. In ABI 3.0 a frame is an 8-bit luminance plane and nothing else
(`VQ_PIXEL_Y8`): one byte per pixel, `row_stride` bytes from one row to the next (at least
`width`), and no field for a pixel stride. Any other `pixel_format` returns
`VQ_E_INVALID_ARGUMENT`. From an NV12 camera, pass the Y plane as it is, with its row stride. From
YUY2, where luminance and colour are interleaved, extract the luminance into a Y8 plane before the
call; the VORQALUX Windows application does the same before handing its webcam frames to its
receiver. Nothing of an offered file is written before `vqrx_confirm`. A session that
was accepted, then interrupted, comes back as an offer flagged `VQRX_OFFER_RESUMABLE` and resumes
only after a new `vqrx_confirm` (or if its SHA-256 is the expected one). With `--interrompre N`
the example stops after N images without finalizing, which is how the tests exercise that path.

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
    printf("INTERROMPU %llu\n", (unsigned long long)numero);
    s = vqrx_destroy(rx);
    if (s != VQ_OK) erreur("vqrx_destroy", s);
    return 3;
  }
  free(plan);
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

Builds for Android and macOS, a static library for Apple shipped apart from the iPhone
application (today it is produced by the build script of that application only), and a thin C++
layer (RAII owners for the handles).
