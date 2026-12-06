# M3 — Pont JNI `vq-ffi` et mesures sur ARM réel

Date d'exécution : 2026-12-02. Poste : Windows 11 Pro (Git Bash), Rust 1.100.1, NDK 29.0.14033849,
cargo-ndk 4.1.2, JDK 17.0.17 (Microsoft). Appareil : **Samsung Galaxy S24+ SM-S926B**, Android 17
(API 37), SoC Exynos 2400 (`s5e9945`) : 10 cœurs (4 × part 0xd80, 5 × 0xd81, 1 × 0xd82), pages 4 Kio.

**Nature des mesures.** Les temps ARM ci-dessous sont mesurés sur le téléphone. Les images
démodulées sont des **rendus PNG exacts de l'émetteur** (`vorqalux export-frames`) rejoués
depuis des fichiers : ce n'est **pas** une capture caméra (pas de flou, bruit, perspective ni
pertes) et la cadence de 60 i/s est déclarée, pas mesurée. Aucun débit optique n'est revendiqué
ici. Les tests PC du module `session` utilisent en plus le canal synthétique vq-sim
(SIMULATION).

## 1. Livrables

| Élément | Chemin |
|---|---|
| Crate (cdylib + rlib) | `crates/ffi/` (`Cargo.toml`, `src/lib.rs`, `src/jni_api.rs`, `src/registry.rs`, `src/sysprobe.rs`, `src/session/*`) |
| Contrat Kotlin de référence (KDoc) | `crates/ffi/kotlin/NativeCore.kt` (classe `com.vorqalux.receiver.core.NativeCore`) |
| Bibliothèques Android | `crates/ffi/jniLibs/arm64-v8a/libvq_ffi.so` (1 983 288 o, sha256 `c5c2efeb5cf48416ed132e70c3de0ffafa426a3e5b0cf3f504004a8fc7a7f256`), `crates/ffi/jniLibs/x86_64/libvq_ffi.so` (2 230 688 o, sha256 `8a97eac6333771953efd7d3f6e23db7d07177594bbbc65c9144fd2a3d21b8357`) |
| Script de build reproductible | `tools/build-android-libs.sh` |
| Tests PC | `crates/ffi/tests/session_e2e.rs`, `crates/ffi/tests/alloc_per_frame.rs`, tests unitaires dans `src/` |
| Banc JNI réel (JVM PC / ART) | `crates/ffi/jvm/com/vorqalux/receiver/core/{NativeCore,JniHarness}.java` |
| Banc du cœur | `crates/ffi/examples/vq_ffi_bench.rs` |
| Campagne ARM | `crates/ffi/tools/arm-measure.sh`, `crates/ffi/tools/summarize-arm.py` |

## 2. Interface JNI (ABI 1)

Méthodes statiques (`@JvmStatic external fun` dans `object NativeCore`), 17 symboles
`Java_com_vorqalux_receiver_core_NativeCore_*` :

| Méthode | Rôle | Erreurs |
|---|---|---|
| `nativeVersion(): String` | JSON `{abi, crate_name, version, git_commit, target_arch, target_os, build_profile, profile, packet_format}` | — |
| `nativeCreate(storeDir, configJson): Long` | handle opaque ; config : `max_file_size_bytes`, `disk_budget_bytes`, `temp_cap_bytes`, `decode_threads` 0..2, `demod_threads` 0..16, `backlog_frames` 1..64, `auto_finalize`, `reverify_on_open`, `fsync_interval_ms` (champ inconnu refusé) | `[INVALID_ARGUMENT]`, `[STORE_IN_USE]`, `[IO]` |
| `nativeDestroy(handle)` | ingère la file, fsync, ferme la trace, libère le magasin ; idempotent | — |
| `nativeProcessFrame(handle, yPlane, width, height, rowStride, pixelStride, rotationDeg, timestampNs, exposureNs, iso, frameDurationNs, readoutSkewNs): Int` | ≥ 0 : paquets valides remis ; codes `E_INVALID_HANDLE -1`, `E_INVALID_ARGUMENT -2`, `E_BUFFER_TOO_SMALL -3`, `E_BUSY -4`, `E_PAUSED -5`, `E_CLOSED -6`, `E_BACKLOG_FULL -7`, `E_INTERNAL -8` ; jamais d'exception | codes |
| `nativeSnapshotJson(handle): String` | état complet (voir KDoc) | `[INVALID_HANDLE]`… |
| `nativeConfirm` / `nativeReject` / `nativeResumeSession(handle, manifestIdHex)` | accord, refus local, reprise d'une session listée | `[FILE_TOO_LARGE]`, `[INSUFFICIENT_STORAGE]`, `[UNKNOWN_MANIFEST]`… |
| `nativePause` / `nativeResume` / `nativeFlush(handle)` | pause (images ignorées, fsync), reprise, durabilité | |
| `nativeFinalize(handle): String` | `{path, size, sha256, safe_name, manifest_id}` uniquement après SHA-256 complet égal au manifeste | `[NOT_COMPLETE]`, `[FINAL_HASH_MISMATCH]`, `[NO_ACTIVE_SESSION]` |
| `nativeSetThermalStatus(handle, status)` | statut `PowerManager` (trace, instantané) | |
| `nativeStartTrace(handle, path)` / `nativeStopTrace(handle)` | JSONL local BENCHMARK/QUALIFICATION_V3, `source = "materiel"` | `[IO]` |
| `nativeListSessionsJson(storeDir): String` | sessions persistées (lecture seule) | `[IO]` |
| `nativeDeleteSession(storeDir, manifestIdHex): Boolean` | suppression ; refusée si le magasin est ouvert | `[STORE_IN_USE]` |

Exceptions : `IllegalArgumentException`, `IllegalStateException`, `java.io.IOException`,
`RuntimeException`, message préfixé d'un code stable entre crochets.

Garanties : aucune panique ne traverse la frontière (`EnvUnowned::with_env` = `catch_unwind`,
politiques d'erreur `ThrowJava` / `ReturnCode`, plus `catch_unwind` interne autour du
démodulateur et du récepteur) ; handles = identifiants résolus dans une table (jamais des
pointeurs) ; `unsafe` limité à `jni_api.rs` (symboles exportés, vue en lecture seule sur le
`ByteBuffer` direct pendant l'appel, commentée) et `sysprobe.rs` (`clock_gettime`).

Fils : thread caméra (validation, démodulation, `try_send` dans une file bornée préallouée, aucune
E/S) ; `vq-rx-ingest` (récepteur, commits, fsync par lots, finalisation automatique, fenêtre 5 s,
trace) ; threads de décodage RaptorQ/Merkle de vq-rx ; `vq-demod-N` si `demod_threads > 0`.
Horloge du récepteur : `Instant` (CLOCK_MONOTONIC) depuis la création du handle.

## 3. Tests sur PC

Commande : `source tools/env.sh && CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ffi cargo test -p vq-ffi`
→ **17 tests, 17 PASS** (6 unitaires, 10 `session_e2e`, 1 `alloc_per_frame`).
`cargo clippy -p vq-ffi --all-targets` (hôte et `--target aarch64-linux-android`) : 0 avertissement ;
`cargo fmt -p vq-ffi --check` : OK.

| Test | Contenu (images : émetteur réel TxSession + Broadcaster + Modulator vq-phy ; vq-sim « typical » pour le premier) |
|---|---|
| `full_transfer_padded_stride_typical_channel_exact_sha` | 48 Kio, canal vq-sim typical 1280×720, `row_stride = width + 64` ; AWAIT_CONFIRMATION avant toute écriture, confirmation, COMPLETE, SHA-256 exact (récepteur et relu), cohérence des compteurs par voie |
| `rotation_90_matches_unrotated_capture` | plan tourné de 90° antihoraire + `rotationDeg = 90` : 72/72 paquets, `quad_display` égal au `quad` de l'image droite à < 0,5 px |
| `bad_buffers_and_geometry_are_rejected_cleanly` | tampon court d'un octet, vide, stride < largeur, rotation 45, dimension nulle, pixel_stride 0, image > 16384 : codes propres, compteurs, `E_CLOSED` après fermeture |
| `pause_ignores_frames_and_resume_completes` | `E_PAUSED`, aucune démodulation, temps actif figé, reprise puis SHA exact |
| `reject_hides_pending_manifest_until_confirmed` | refus local sans écriture disque, confirmation ultérieure |
| `resume_after_destroy_and_recreate_keeps_verified_chunks` | 4 chunks, destruction après le premier chunk vérifié, liste = récepteur, nouveau handle, `resume_session`, fin et SHA exact |
| `session_list_matches_receiver_and_delete_needs_closed_store` | un handle par magasin, suppression refusée magasin ouvert, `../x` refusé |
| `trace_jsonl_has_minimal_fields_and_material_source` | 22 champs minimaux présents, `source = materiel`, événements start/lock/progress/pause/resume, ni chemin ni nom de fichier |
| `concurrent_frames_are_dropped_not_blocked` | 4 threads : `E_BUSY` comptés, jamais de blocage |
| `lost_state_when_screen_disappears_during_reception` | LOST après 2 s sans écran, relock mesuré |
| `alloc_per_frame` | voir ci-dessous |

**Allocations sur le thread caméra** (allocateur global compteur, 40 images 1280×720 en régime,
`demod_threads = 0`) : `vq_phy::Demodulator` seul : 2931 allocations (73,28/image,
101 105 o/image) ; `NativeSession::process_frame` : **2931 allocations, identique** — vq-ffi
n'ajoute aucune allocation par image ; celles qui restent sont internes au démodulateur vq-phy.

**Banc JNI sur la JVM du PC** (DLL Windows x86_64 release, 1460 images 1792×1024, stride 1856) :
`java -Djava.library.path=D:/dev/VORQALUX/.target/ffi/release -cp … com.vorqalux.receiver.core.JniHarness D:/dev/VORQALUX/work/ffi-arm/f1080 D:/dev/VORQALUX/work/ffi-arm/pc/jni-store 0 64`
→ 29/29 contrôles, `RESULT PASS`, SHA-256 recalculé en Java = attendu ; appel JNI complet
médiane 8,79 ms (machine de développement, 32 threads logiques).

## 4. Compilation Android

```bash
tools/build-android-libs.sh
# = cargo ndk -t arm64-v8a -t x86_64 --platform 26 -o crates/ffi/jniLibs build --release -p vq-ffi
#   avec CARGO_TARGET_{AARCH64,X86_64}_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
#   puis llvm-strip --strip-unneeded, llvm-nm -D, llvm-readelf -lW / -dW (NDK 29)
```

Aucun problème de compilation croisée (dépendances Rust pures ; `libc` seulement pour
`clock_gettime`). Les drapeaux de page sont bien transmis à rustc (193 unités cibles portent
`max-page-size=16384` dans leurs empreintes cargo).

| ABI | Symboles JNI | Segments LOAD | NEEDED | Importations réseau |
|---|---|---|---|---|
| arm64-v8a | 17/17 | 3 × alignement 0x4000 (16 Kio) | libdl, libm, libc | aucune (socket, connect, bind, listen, accept, getaddrinfo, sendto, recvfrom… absents) |
| x86_64 | 17/17 | 3 × alignement 0x4000 | libdl, libm, libc | aucune |

Pas de `libc++_shared.so` requise.

## 5. Mesures sur le Galaxy S24+ (arm64)

Commande unique (build, export, envoi dans `/data/local/tmp/vq-ffi-m3`, mesures, rapatriement,
suppression) : `crates/ffi/tools/arm-measure.sh` ; résumé : `python crates/ffi/tools/summarize-arm.py D:/dev/VORQALUX/work/ffi-arm/out`.

Jeu d'images : fichier pseudo-aléatoire de 49 152 octets (graine 20261202, SHA-256
`f3d32eead18a56e39841e54631a53f8eb938db0bd1be69443fbd709541086a6a`, C = 1, K = 1024), 2000
présentations P0 B+H+V+D à 60 Hz :
`vorqalux export-frames payload48k.bin --out f1080 --count 2000 --scale 4` (1792×1024, classe
1080p) et `--scale 8` (3584×2048, classe 4K). Conditions : sur USB, statut thermique Android 0
avant et après, température batterie 33,5 °C → 37,2 °C (campagne finale).

Deux campagnes complètes ont été exécutées : la première avec l'état des sources
`ebb7354f72d16b6b`, la finale avec `9c984e9bbd19dd66` (différences limitées au formatage de
vq-ffi, à un test ajouté et aux modifications concurrentes des autres agents dans les crates
cœur). Le `libvq_ffi.so` arm64 est **binairement identique** dans les deux
(`c5c2efeb…f256`). Les tableaux ci-dessous sont ceux de la campagne finale, sauf mention.

### 5.1 `vorqalux bench` (`./vorqalux bench --prepare-mib 64 --reps 10 --work-dir …`)

| Mesure | Run 1 médiane | Run 2 médiane | Débit (run 1 / run 2) |
|---|---:|---:|---|
| Préparation SHA-256 + Merkle, 64 Mio | 98,7 ms | 84,4 ms | 648 / 758 Mio/s |
| RaptorQ : plan K = 1026 | 4,41 ms | 2,38 ms | — |
| RaptorQ : encodeur (plan en cache), 10 rép. | 0,977 ms | 0,593 ms | 256 / 422 Mio/s |
| RaptorQ : 2048 symboles de réparation | 1,90 ms | 1,46 ms | 1,08 / 1,41 M symboles/s |
| **RaptorQ : décodage d'un bloc (10 % de réparations)**, 10 rép. | 2,75 ms | 1,94 ms | **91 / 129 Mio/s** |
| **RS(96,60) encodage** ×2000 | 4,29 ms | 3,71 ms | **466 k / 539 k mots/s** |
| **RS(96,60) décodage 18 erreurs** ×2000 (2000/2000 corrigés) | 24,9 ms | 23,6 ms | **80 k / 85 k mots/s** |
| Rendu modulateur 416×224 | 89,4 µs | 89,3 µs | — |
| **Démodulation 1920×1080, canal idéal, 1 thread** | 8,85 ms | 9,09 ms | — |
| Démodulation 1920×1080, canal idéal, parallèle (pool rayon global) | 15,0 ms | 17,2 ms | — |
| **Démodulation 1920×1080, canal vq-sim typical, 1 thread** | 8,97 ms | 8,44 ms | — |
| Démodulation 1920×1080, canal vq-sim typical, parallèle | 23,0 ms | 15,8 ms | — |

72/72 paquets valides à chaque démodulation. Première campagne (même appareil, autres
sources) : décodage RaptorQ 124,6 / 115,9 Mio/s, RS décodage 84,4 k / 84,2 k mots/s,
démodulation idéale 1 thread 9,08 / 8,82 ms, parallèle 20,6 / 19,8 ms.

### 5.2 `vorqalux decode-frames` (rejeu PNG → Demodulator → Receiver → fichier, sur l'appareil)

`./vorqalux decode-frames /data/local/tmp/vq-ffi-m3/f1080 --store … --progress-every 0 --json`, puis `sha256sum` du fichier publié :

| Images | Images démodulées | Verrouillées | Démodulation (1 thread) | CRC valides B/H/V/D | Fichier reconstruit |
|---|---:|---:|---:|---|---|
| 1792×1024 | 1456 | 1456 | 12,69 s, **8,71 ms/image** | 26 208 chacune | PASS, **SHA-256 exact** relu sur l'appareil |
| 3584×2048 | 1456 | 1456 | 16,66 s, **11,45 ms/image** | 26 208 chacune | PASS, **SHA-256 exact** relu sur l'appareil |

(Première campagne : 8,86 et 12,17 ms/image, PASS, SHA exact.)

### 5.3 Cœur `vq_ffi::session` (`vq_ffi_bench`, temps d'appel de `process_frame`, plan avec stride = largeur + 64)

`./vq_ffi_bench --frames … --store … --demod-threads T --pad 64` ; chaque run termine le transfert
(confirmation, finalisation automatique, SHA relu) :

| Images | `demod_threads` | n | Moyenne | Médiane | p95 | Max | Transfert | RSS |
|---|---:|---:|---:|---:|---:|---:|---|---:|
| 1792×1024 | 0 | 1460 | 9,08 ms | **8,79 ms** | 9,93 ms | 38,7 ms | complet, SHA exact | 17,2 Mo |
| 1792×1024 | 2 | 1460 | 28,2 ms | 28,6 ms | 39,0 ms | 79,5 ms | complet, SHA exact | 17,1 Mo |
| 1792×1024 | 4 | 1460 | 27,5 ms | 27,5 ms | 36,3 ms | 68,7 ms | complet, SHA exact | 17,2 Mo |
| 1792×1024 | 8 | 1460 | 21,6 ms | 20,8 ms | 32,3 ms | 85,9 ms | complet, SHA exact | 17,4 Mo |
| 3584×2048 | 0 | 1460 | 11,07 ms | **10,63 ms** | 11,29 ms | 40,9 ms | complet, SHA exact | 25,6 Mo |
| 3584×2048 | 2 | 1460 | 35,8 ms | 33,0 ms | 50,3 ms | 93,0 ms | complet, SHA exact | 26,3 Mo |
| 3584×2048 | 4 | 1460 | 47,2 ms | 46,9 ms | 59,2 ms | 104,0 ms | complet, SHA exact | 26,3 Mo |
| 3584×2048 | 8 | 1460 | 45,8 ms | 43,5 ms | 67,4 ms | 138,5 ms | complet, SHA exact | 25,8 Mo |

Lecture : sur ce SoC hétérogène, **la démodulation parallèle par tuile est 2 à 4 fois plus
lente que la démodulation séquentielle** (18 tuiles de petit travail, coût de synchronisation
et migration entre cœurs de classes différentes) ; observé aussi dans `vorqalux bench` avec le
pool global. D'où `demod_threads = 0` par défaut. La 4K coûte peu de plus que la 1080p car la
détection complète travaille sur l'image réduite 2×2 au-delà de 1600 lignes. Aucun lot n'a dû
être réessayé (`backlog_retries = 0`) : le thread de réception suit.

### 5.4 Banc JNI sous ART (vrai `libvq_ffi.so` arm64 + classes.dex via `app_process`)

```
CLASSPATH=/data/local/tmp/vq-ffi-m3/harness.dex app_process -Djava.library.path=/data/local/tmp/vq-ffi-m3/lib \
  /data/local/tmp/vq-ffi-m3 com.vorqalux.receiver.core.JniHarness /data/local/tmp/vq-ffi-m3/f1080 /data/local/tmp/vq-ffi-m3/jni_store_f1080 0 64
```

| Images | Contrôles | Appel `nativeProcessFrame` (JNI compris) | Résultat |
|---|---|---|---|
| 1792×1024 (finale) | 29/29 | moyenne 8,53 ms, médiane **8,32 ms**, p95 8,82 ms, max 16,3 ms (1460 appels) | PASS : manifeste attendu, aucune session avant l'accord, pause → `E_PAUSED`/PAUSED, COMPLETE, `nativeFinalize`, **SHA-256 recalculé en Java sur l'appareil = attendu**, trace JSONL avec `complete`, liste/suppression |
| 3584×2048 (première campagne, même .so) | 29/29 | moyenne 12,70 ms, médiane **12,13 ms**, p95 14,45 ms, max 32,0 ms | PASS, SHA exact |
| 3584×2048 (finale) | 19 contrôles OK puis interruption | — | **NOT RUN complet** : le téléphone s'est déconnecté d'adb pendant ce dernier pas |

Contrôles d'erreur à travers JNI (sur ART comme sur la JVM) : ByteBuffer non direct →
`E_INVALID_ARGUMENT`, tampon court d'un octet → `E_BUFFER_TOO_SMALL`, tampon null, handle
inconnu, stride < largeur, rotation 45 ; exceptions `[INVALID_ARGUMENT]`, `[STORE_IN_USE]`,
`[INVALID_HANDLE]`, `[NO_ACTIVE_SESSION]` ; handle détruit → `E_INVALID_HANDLE`.

## 6. Licences des dépendances ajoutées

jni 0.22.4, jni-macros 0.22.4, jni-sys 0.4.1, jni-sys-macros 0.4.1, log 0.4.35, cfg-if 1.0.5,
simd_cesu8 1.2.0, simdutf8 0.1.5, syn 3.0.10, semver/rustc_version (build), windows-link 0.2.1,
windows-sys 0.61.2, libc 0.2.191 : MIT OR Apache-2.0 ; combine 4.6.9, bytes 1.12.2 : MIT ;
memchr 2.8.3, walkdir 2.5.1, same-file 1.0.6, winapi-util 0.1.11 : Unlicense OR MIT. Versions
épinglées (`=`) dans `crates/ffi/Cargo.toml`. Aucune ne fait d'accès réseau.

## 7. Limites et points ouverts

- **Nettoyage de l'appareil en attente** : la déconnexion d'adb pendant le dernier pas de la
  campagne finale a empêché l'étape 5 ; `/data/local/tmp/vq-ffi-m3` (~165 Mo : binaires, PNG,
  magasins) subsiste sur le téléphone. Le téléphone n'est pas revenu pendant ~20 min d'attente.
  Commande à lancer dès qu'il est rebranché :
  `MSYS_NO_PATHCONV=1 "$ANDROID_HOME/platform-tools/adb" shell rm -rf /data/local/tmp/vq-ffi-m3`
  (la première campagne, elle, avait bien supprimé ce répertoire).
- Images ARM = rendus PNG exacts, pas des captures caméra : le chemin Camera2/ImageReader réel
  (strides matériels, YUV, timestamps capteur, exposition) n'est pas exercé ici ; il le sera par
  l'application Android (T10/T11). Aucun débit optique n'est mesuré.
- Compilation du fichier Kotlin `NativeCore.kt` : **NOT RUN** (pas de compilateur Kotlin
  installé hors Gradle). Le contrat JNI (noms, signatures, types) est validé par le miroir Java
  `jvm/.../NativeCore.java` exécuté sur JVM et sur ART ; la compilation Kotlin se fera dans le
  projet Gradle de l'application.
- `vq_phy::Demodulator` alloue ~73 fois (~100 Kio) par image 1280×720 : vq-ffi n'ajoute rien,
  mais l'objectif « pas d'allocation par image » n'est pas atteint par la crate vq-phy.
- Démodulation parallèle plus lente sur Exynos 2400 (voir 5.3) : à réévaluer si vq-phy change
  de découpage.
- `nativeListSessionsJson` relit `commits.log` (format v1 de vq-rx) en lecture seule ; un
  changement de format dans vq-rx doit être répercuté (test `resume_after_destroy…` le détecte).
- Les limites (`disk_budget_bytes`…) sont figées à la création du handle (vq-rx n'expose pas de
  mutateur).
