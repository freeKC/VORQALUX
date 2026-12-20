# Interface C de VORQALUX (ABI 3.0, EXPÉRIMENTALE)

Deux bibliothèques dynamiques et un en-tête (étapes MIG-10c et MIG-10d,
`docs/product/SDK_ARCHITECTURE.md` § 17 ; décisions : `docs/adr/0018-abi-c-experimentale.md`) :

| Sens | Crate | Bibliothèque | Fonctions |
|---|---|---|---|
| réception | `rx/` (`vorqalux-capi-rx`) | `vorqalux_rx.dll`, `libvorqalux_rx.so` | `vqrx_*` |
| émission | `tx/` (`vorqalux-capi-tx`) | `vorqalux_tx.dll`, `libvorqalux_tx.so` | `vqtx_*` |

- `include/vorqalux.h` : en-tête unique, écrit à la main ; les tests `entete.rs` de chaque crate le
  confrontent au code (fonctions, types, valeurs des macros, champs, décalages et tailles des
  structures vus par le compilateur C en C et en C++, programme `testsupport/c/tout_rx.c` ou
  `tout_tx.c` qui appelle chaque fonction, symboles exportés, signatures JNI, `VqStatus` du SDK).
- `common/` (`vq-capi`) : lecture des arguments bruts et écriture des sorties, liée statiquement
  dans les deux bibliothèques (aucun symbole exporté).
- `examples/vqrx_recevoir.c`, `examples/vqtx_emettre.c` : programmes d'exemple, compilés et lancés
  par les tests (`rx/tests/exemple_c.rs`, `tx/tests/aller_retour_c.rs`).
- `testsupport/` : aides des tests (compilateur C par la crate `cc`, format d'images `vqframes`,
  contrôles communs de l'en-tête `entete_checks.rs`). Sans compilateur C, ces essais échouent ;
  `VQ_CAPI_SANS_COMPILATEUR=1` autorise leur saut (NOT RUN, écrit au bilan de `tools/ci.sh`).
- `rx/src/jni_sdk.rs`, `tx/src/jni_sdk.rs` : liaison JNI du SDK Kotlin `com.vorqalux.sdk`
  (`apps/android/sdk`, étape MIG-10e), dans les mêmes bibliothèques et sur les mêmes poignées.
  Essai JVM du SDK sur les bibliothèques de la machine hôte :
  `VQ_SDK_NATIVE_DIR=$CARGO_TARGET_DIR/debug ./gradlew --offline :sdk:testDebugUnitTest`
  (depuis `apps/android`, après `cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx`) ; étape
  `sdk_jvm` de `tools/ci.sh`. Voir `apps/android/sdk/README.md`.
  Contrat (précision du 2026-12-20 de l'ADR 0018) : le nom de la classe de réception
  `com.vorqalux.sdk.internal.RxNative` (donc les symboles
  `Java_com_vorqalux_sdk_internal_RxNative_*`), la signature JNI de chaque fonction et le fait que
  ses poignées sont celles des fonctions `vqrx_` font partie de l'ABI de `vorqalux_rx`, versionnés
  par la même paire majeure.mineure et soumis à la même règle que les fonctions `vqrx_` : tant que
  `VQ_ABI_EXPERIMENTAL` vaut 1, une mineure peut encore changer une signature, annoncée par le
  numéro d'ABI et le `CHANGELOG.md` ; marqueur levé, ajouts seulement en mineure. Un intégrateur
  peut compiler `RxNative.kt` tel quel à une étiquette donnée et s'appuyer sur `vqrx_check_abi`.
  L'essai `jni_functions_match_the_kotlin_declarations` garde l'ACCORD entre `RxNative.kt` et le
  Rust, pas la STABILITÉ d'une version à l'autre ; une liste figée des signatures viendra avec
  l'ABI 3.1.

Construire et essayer (Windows avec MSVC, ou Linux avec gcc et g++ ; depuis la racine du dépôt,
après `source tools/env.sh`) :

```sh
cargo build --release -p vorqalux-capi-rx -p vorqalux-capi-tx --offline
cargo test -p vorqalux-capi-rx -p vorqalux-capi-tx --offline
```

Les bibliothèques sont dans `$CARGO_TARGET_DIR/release/` (`vorqalux_rx.dll` et sa bibliothèque
d'importation `vorqalux_rx.dll.lib`, de même pour `vorqalux_tx`) ; sous Linux, `libvorqalux_rx.so`
et `libvorqalux_tx.so`. Seul le profil FF1 est exposé ;
la réception n'écrit rien d'un fichier offert sans l'accord de l'hôte (`vqrx_confirm`, ou SHA-256
attendu donné d'avance).

Où elle a été essayée : sous Windows (MSVC) ; sous Linux, sur une machine Ubuntu le 2026-12-17,
avec gcc et g++ 15 en `-Wall -Wextra -Werror` : les 53 essais de `crates/capi` réussis, exemples
C compris (TEST). Pour iOS (arm64), les deux bibliothèques sont compilées en bibliothèque
statique par `tools/build-ios-libs.sh` dans la chaîne Codemagic, et l'application iPhone
(`apps/ios`) les emploie ; les essais de la crate n'y sont pas joués. Android : l'application
passe par ses propres ponts JNI (`crates/ffi`, `crates/ffi-tx`) ; ces bibliothèques ne sont pas
encore compilées pour Android, ni pour macOS (NOT RUN).

Forme des bibliothèques : `crate-type = ["cdylib"]` seul, exprès (`rx/Cargo.toml`,
`tx/Cargo.toml`) : le nom de bibliothèque est aussi celui de la façade Rust, et aucune rlib de ce
nom ne s'ajoute à celle de la façade. Pour Apple, seule la bibliothèque statique de
`tools/build-ios-libs.sh` (`cargo rustc --crate-type staticlib`, pré-liage `ld -r` par défaut) a
été essayée, dans l'application iPhone. Un framework dynamique pour iOS ou macOS n'a jamais été
construit ni essayé (NOT RUN).
