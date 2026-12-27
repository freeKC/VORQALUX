# Interface C de VORQALUX (ABI 3.2, EXPÉRIMENTALE)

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
  Rust et, depuis l'ABI 3.1, leur STABILITÉ : il les compare aussi à la liste figée
  `rx/jni_rxnative.txt` (symbole et signature JNI des 19 fonctions de `RxNative`), qui ne se
  modifie qu'à la main, avec le numéro d'ABI et le `CHANGELOG.md`. `TxNative` n'a pas de liste
  figée.
- ABI 3.1 (2026-12-21, précision du 2026-12-21 de l'ADR 0018), ajouts seulement à la 3.0 :
  `VQ_PIXEL_YUYV` admis par `vqrx_submit_frame` (luminance extraite à la copie, pas de pixel 2) ;
  `vqrx_classify_delivered` et `VQRX_DELIVERED_HEAD_BYTES` (texte ou lien reçu, ADR 0019 : la
  fonction classe, elle n'ouvre rien) ; `profile_details` (`FF1`, révision `H`, bandeau `0xF1`)
  dans le JSON de `vqrx_engine_info_json` et `vqtx_engine_info_json` ; liste figée des fonctions
  JNI de `RxNative`. Essais : `rx/src/tests_abi31.rs` (même scène en YUYV et en Y8, cas de la
  règle par le point d'entrée C), `rx/tests/exemple_c.rs` (exemple C `--yuyv`),
  `rx/tests/contenu_livre_c.rs` (programme `testsupport/c/classer_rx.c`, en C et en C++).
  Essayée sous Windows avec MSVC et, le 2026-12-22, sous Linux avec gcc 15.2 : suites d'essais de
  `tools/ci.sh` à la révision `a161265`, programmes C de la 3.1 compris (1094 essais réussis, 0 en
  échec, 20 ignorés), puis à `4dd187c` (1104 réussis, 0 en échec, 20 ignorés) ; faute de navigateur
  sans tête sur cette machine, les trois étapes qui en demandent un y échouent. NOT RUN pour la
  3.1 : Clang sous Linux, suite XCTest sous iOS, cible 32 bits, vraie webcam en YUY2.
- ABI 3.2 (2026-12-23, précision du 2026-12-23 de l'ADR 0018 ; aucune bibliothèque publiée seule) : aucune
  signature, structure ni macro ne change hors `VQ_ABI_MINOR`, et la liste figée des fonctions JNI
  est la même ; en réception, des valeurs changent. `symbols_needed` et `symbols_useful` de
  `vqrx_progress_info` ne comptent plus le bourrage que le récepteur connaît (ADR 0022) ;
  un petit fichier peut finir avant 1024 symboles reçus ; `host` du JSON de
  `vqrx_classify_delivered` est garanti en minuscules ASCII, ce que le numéro 3.1 ne disait pas.
  Rien ne change à l'émission. Essai : `small_file_progress_counts_only_what_the_file_needs`
  (`rx/src/tests_abi31.rs`). Essayée sous Windows avec MSVC et sous Linux avec
  gcc 15.2 (`681052d`). NOT RUN pour la 3.2 : tout ce qui l'est pour la 3.1.
  Essayée le 2026-12-24 sur un Mac Intel (voir « macOS » plus bas). Compilée pour iOS (arm64) dans
  l'application iPhone 0.3.3, en ligne sur l'App Store depuis le 2026-12-24 (la 0.3.2 porte la 3.0).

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

Où elle a été essayée en 3.0 (pour la 3.1 et la 3.2, voir plus haut) : sous Windows (MSVC) ;
sous Linux, sur une machine Ubuntu le 2026-12-17,
avec gcc et g++ 15 en `-Wall -Wextra -Werror` : les 53 essais de `crates/capi` réussis, exemples
C compris (TEST). Pour iOS (arm64), les deux bibliothèques sont compilées en bibliothèque
statique par `tools/build-ios-libs.sh` dans la chaîne Codemagic, et l'application iPhone
(`apps/ios`) les emploie ; les essais de la crate n'y sont pas joués. Android : l'application
passe par ses propres ponts JNI (`crates/ffi`, `crates/ffi-tx`) ; ces bibliothèques ne sont pas
encore compilées pour Android (NOT RUN).

Compilateur des essais C (`testsupport/ccomp.rs`) : celui que la crate `cc` trouve pour la cible,
ou celui que nomme `CC`. Avec Clang, hors Windows (Linux, macOS) : `CC=clang cargo test -p
vorqalux-capi-rx -p vorqalux-capi-tx --offline` ; sous Windows, les essais supposent MSVC (un
Clang de type GNU y recevrait des options d'édition de liens qu'il ne transmet pas à
`link.exe`). Le C++ passe par le même pilote (`-x c++`), `CXX` n'est pas lue
(`CXX=clang++` peut être posée, sans effet). Clang sous Linux : NOT RUN à ce jour, aucun obstacle
trouvé à la lecture.

macOS : essayée le 2026-12-24 sur un Mac Intel (`x86_64-apple-darwin`) sous macOS 10.15, avec
clang 12 des outils en ligne de commande d'Apple : 63 essais réussis, 0 en échec, 0 ignoré, programmes C et
C++ compris (TEST, IND-I2-46). Aucune bibliothèque C n'est livrée pour macOS. Mac à puce Apple
(`aarch64-apple-darwin`) : NOT RUN. Les deux triplets sont
connus des essais depuis IND-I1-34 (avant, toute cible autre que Windows MSVC et Linux x86_64 ou
aarch64 recevait `x86_64-apple-darwin`, ce qui aurait compilé le programme C pour x86_64 sur un
Mac à puce Apple ; une cible inconnue fait maintenant échouer l'essai avec un message, ou le
fait sauter avec `VQ_CAPI_SANS_COMPILATEUR=1`).
Ce que le code emploie sous macOS : bibliothèque `libvorqalux_rx.dylib`
(et `libvorqalux_tx.dylib`), symboles lus par `nm -gU`, chemin de la bibliothèque passé à
l'éditeur de liens par `-Wl,-rpath`.

Forme des bibliothèques : `crate-type = ["cdylib"]` seul, exprès (`rx/Cargo.toml`,
`tx/Cargo.toml`) : le nom de bibliothèque est aussi celui de la façade Rust, et aucune rlib de ce
nom ne s'ajoute à celle de la façade. Pour l'iPhone, seule la bibliothèque statique de
`tools/build-ios-libs.sh` (`cargo rustc --crate-type staticlib`, pré-liage `ld -r` par défaut) a
été essayée, dans l'application iPhone. Un framework dynamique pour iOS ou macOS n'a jamais été
construit ni essayé (NOT RUN).
