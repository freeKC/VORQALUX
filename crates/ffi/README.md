# vq-ffi : pont JNI Android du récepteur VORQALUX

Bibliothèque `libvq_ffi.so` (cdylib) chargée par l'application Android
(`System.loadLibrary("vq_ffi")`) et rlib testable sur PC.

| Élément | Emplacement |
|---|---|
| Contrat JNI (Kotlin, KDoc complète) | `kotlin/NativeCore.kt` → à copier dans `com/vorqalux/receiver/core/` |
| Bibliothèques livrées (release, API 26, pages 16 Kio, sans infos de débogage) | `jniLibs/arm64-v8a/libvq_ffi.so`, `jniLibs/x86_64/libvq_ffi.so` → `app/src/main/jniLibs/` |
| Cœur en Rust pur (sans JNI ni `unsafe`) : runtime de réception EXPÉRIMENTAL, descendu dans la façade `vorqalux-rx` à l'étape MIG-7a et réexporté sous son ancien chemin `vq_ffi::session` (constantes `vq_ffi::ABI_VERSION` et `vq_ffi::ABI_MINOR` aussi) | `crates/vorqalux-rx/src/runtime/` |
| Couche JNI (seul `unsafe` de `vq-ffi`) | `src/jni_api.rs` |
| Table des handles (identifiants opaques, jamais des pointeurs) | `src/registry.rs` |
| Banc JNI réel (JVM du PC ou ART du téléphone) | `jvm/com/vorqalux/receiver/core/{NativeCore,JniHarness}.java` |
| Reconnaissance du contenu livré (ADR 0019, ABI 2.6) : `nativeClassifyDelivered`, JSON de la règle du cœur | `src/delivered.rs` (Rust pur), `src/jni_api.rs` ; essais `tests/delivered.rs` ; banc JNI `jvm/…/DeliveredJniHarness.java` |
| Banc du cœur sur dossier PNG | `examples/vq_ffi_bench.rs` |
| Session rapide FF1 (lot L8, ABI 2) : pipeline temps réel + transport vq-rx | `crates/vorqalux-rx/src/runtime/fast/` ; JNI `nativeFast…` dans `src/jni_api.rs` |
| Épinglage des fils et cœur courant (`sched_setaffinity`, `sched_getcpu`), mesures du processus (`clock_gettime`, `/proc/self/status`) | crate système `crates/vq-sys` (MIG-6 bis : `src/affinity.rs` en code sûr, les deux appels de l'épinglage dans `src/raw.rs`, `src/sysprobe.rs`), réexportée sous `vq_ffi::affinity` et `vq_ffi::sysprobe` (épinglage : Android et Linux 64 bits) |
| Rejeu d'un jeu `vqlab-capture-1` dans la session rapide | `examples/vq_ffi_fast_replay.rs` |
| Banc JNI réel de la session rapide (JVM du PC ou ART) | `jvm/com/vorqalux/receiver/core/FastJniHarness.java` |
| Mesures ARM reproductibles | `tools/arm-measure.sh`, `tools/summarize-arm.py` ; rapport `research/reports/M3_ffi_arm.md` |

## Construire

```bash
source tools/env.sh
tools/build-android-libs.sh          # .so arm64-v8a + x86_64, vérifie symboles, alignement, réseau
cargo test -p vq-ffi                 # tests sur PC (images vq-phy + vq-sim)
cargo test -p vorqalux-rx            # tests internes du runtime (module runtime, depuis MIG-7a)
```

Banc JNI sur la JVM du PC (DLL Windows) :

```bash
export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ffi
cargo build --release -p vq-ffi -p vorqalux-lab
"$CARGO_TARGET_DIR/release/vorqalux-lab" export-frames FICHIER --out D:/dev/VORQALUX/work/f --count 2000 --scale 4
javac --release 11 -encoding UTF-8 -d D:/dev/VORQALUX/work/classes crates/ffi/jvm/com/vorqalux/receiver/core/*.java
java -Djava.library.path="$CARGO_TARGET_DIR/release" -cp D:/dev/VORQALUX/work/classes \
     com.vorqalux.receiver.core.JniHarness D:/dev/VORQALUX/work/f D:/dev/VORQALUX/work/store 0 64
```

## Session rapide FF1 (lot L8)

Rapport : `research/reports/FF1_L8_android.md` (interface JNI, schéma de l'instantané, modèle de
fils, tests, dettes). Rejeu sur PC d'un jeu enregistré (REJEU, pas une mesure du téléphone) :

```bash
export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ffi
cargo build --release -p vq-ffi --example vq_ffi_fast_replay
"$CARGO_TARGET_DIR/release/examples/vq_ffi_fast_replay" --capture JEU --store MAGASIN_VIDE     --config '{"accept":"first","fingerprint":true,"input_queue":64,"degrade":false}' --free     --expect-decode SHA256 --out bilan.json
```

Banc JNI sur la JVM du PC : comme ci-dessus (`javac` de `jvm/…/*.java`), puis
`java -Djava.library.path="$CARGO_TARGET_DIR/release" -cp CLASSES
com.vorqalux.receiver.core.FastJniHarness JEU MAGASIN_VIDE [empreinte_decodage]`.

* fil caméra : `nativeFastSubmitFrame` (validation, verrou court, copie du plan Y dans un tampon
  recyclé du pipeline), n'attend jamais le traitement, aucune E/S ;
* `vq-ff1-front-K`, `vq-ff1-etalonnage`, `vq-ff1-ldpc-K` : pipeline `vq_fast::ff1::Ff1Realtime`
  (épinglés par étage en option) ;
* `vq-ff1-ingest` : événements du pipeline → `Ff1Ingest` → `vq_rx::Receiver` (disque, commits,
  fsync), consentement, complétion, SHA-256, relevé des compteurs (1 Hz, espacé jusqu'à 30 s
  si la copie des compteurs de vq-fast devient coûteuse), trace JSONL ;
* fils de décodage de vq-rx (`decode_threads`).

Pause (`nativeFastPause`, bloquante) : le pipeline en cours est vidé et arrêté, tout est ingéré,
puis vq-rx est mis en pause ; la reprise démarre un pipeline neuf (compteurs cumulés,
`pipeline.segments`). Destruction (`nativeFastDestroy`, bloquante) : ni publication ni SHA-256
complet ; à faire hors du fil principal.

## Fils d'exécution

* thread caméra : `nativeProcessFrame` (validation du plan Y, démodulation, dépôt `try_send`
  dans une file bornée), jamais d'E/S disque, aucune allocation ajoutée par vq-ffi ;
* `vq-rx-ingest` : récepteur, commits, fsync, finalisation automatique, trace JSONL ;
* threads de décodage de vq-rx (`decode_threads`) : RaptorQ + Merkle ;
* `vq-demod-N` (si `demod_threads > 0`) : tuiles en parallèle.

* `vq-frame-dump` (seulement si `nativeStartFrameDump`) : écriture des images de diagnostic
  (PGM + `frames.jsonl`) ; le thread caméra ne fait que copier le plan Y dans un tampon d'une
  réserve bornée et le déposer par `try_send` (file de 3 images, image sautée et comptée si
  pleine ; plafonds stricts en images et en octets : budget `maxBytes` fixé par l'application,
  ramené à 1 Gio au plus).

## Diagnostics

* instantané `tiles[18]` et ligne de trace `tiles` (chaque seconde) : paquets valides, échecs
  RS/CRC (SNR ≥ seuil) et voies actives sous le seuil, cumulés par tuile et par voie. `tiles`
  est un événement propre à ce projet (absent de BENCHMARK.md) ; ses compteurs de progression
  valent `null` (pas de double compte), mais une agrégation doit filtrer sur `event` ;
* chaque ligne de trace porte `exposure_ns`, `iso` et `frame_duration_ns` de la dernière image ;
* enregistreur d'images (`crates/vorqalux-rx/src/runtime/framedump.rs`), rapatriement par
  `tools/pull-frames.sh <serie-adb> <dossier>`. Rapport : `research/reports/M4_recepteur_exposition.md`.
* entonnoir de débits (`crates/vorqalux-rx/src/runtime/funnel.rs`, contrat `docs/TRACE_FUNNEL.md`) : champ `funnel`
  des lignes `progress` sans voie, `complete` et `fail`, champs `funnel` et `funnel_rates`
  (débits instantanés 5 s et moyens de la session active, du rattachement à la complétion) de
  l'instantané ; une ligne `complete` par session ; ligne de
  trace `packets` par seconde (paquets de données distincts et recaptures par voie, au plus
  4 096 identités par voie ; configuration `trace_packets`). Tests :
  `tests/funnel_e2e.rs` ; rapport : `research/reports/M4_instrumentation_recepteur.md`.

Aucun socket, aucune dépendance réseau, aucune télémétrie.
