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

Construire et essayer (Windows, MSVC ; depuis la racine du dépôt, après `source tools/env.sh`) :

```sh
cargo build --release -p vorqalux-capi-rx -p vorqalux-capi-tx --offline
cargo test -p vorqalux-capi-rx -p vorqalux-capi-tx --offline
```

Les bibliothèques sont dans `$CARGO_TARGET_DIR/release/` (`vorqalux_rx.dll` et sa bibliothèque
d'importation `vorqalux_rx.dll.lib`, de même pour `vorqalux_tx`). Seul le profil FF1 est exposé ;
la réception n'écrit rien d'un fichier offert sans l'accord de l'hôte (`vqrx_confirm`, ou SHA-256
attendu donné d'avance). Sous Linux, Android et macOS, les programmes d'exemple n'ont pas été
compilés (NOT RUN).
