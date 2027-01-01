# Interface C de VORQALUX (ABI 3.5, EXPÉRIMENTALE)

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
- `archive/README.txt` : modèle du README de l'archive distribuable (voir « Archive » plus bas).
- `testsupport/` : aides des tests (compilateur C par la crate `cc`, format d'images `vqframes`,
  contrôles communs de l'en-tête `entete_checks.rs`). Sans compilateur C, ces essais échouent ;
  `VQ_CAPI_SANS_COMPILATEUR=1` autorise leur saut (NOT RUN, écrit au bilan de `tools/ci.sh`).
  Corpus commun du croisement des liaisons : `corpus_n3.rs` et sa référence `corpus_n3.txt`, voir
  « Corpus commun » plus bas.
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
  `rx/jni_rxnative.txt` (symbole et signature JNI des 26 fonctions de `RxNative`), qui ne se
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
- ABI 3.2 (2026-12-23, précision du 2026-12-23 de l'ADR 0018 ; jamais publiée seule sous ce numéro) : aucune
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
- ABI 3.3 (2026-12-28, précision du 2026-12-28 de l'ADR 0018 ; publiée en archives le même jour, `capi-v3.3.0`), un ajout
  seulement : la fonction JNI `nativeClassifyDelivered` de `RxNative`, même réponse que
  `vqrx_classify_delivered`, pour le SDK Kotlin, qui demande maintenant la 3.3. L'en-tête ne change que
  par `VQ_ABI_MINOR` et ses commentaires ; un hôte C de la 3.2 demande toujours `vqrx_check_abi(3, 2)`.
  Essayée sous Windows avec MSVC et, sous Linux x86_64 et sur un Mac Intel, par les contrôles des archives
  3.3.0 (« Archive », plus bas). NOT RUN pour la 3.3 : Apple Silicon, iOS, tout appareil Android.
- ABI 3.4 (2026-12-28, seconde précision du 2026-12-28 de l'ADR 0018 ; publiée en archives le 2026-12-29,
  `capi-v3.4.0`), ajouts seulement, en réception : plusieurs caméras pour une même réception (`vqrx_declare_source`,
  `vqrx_submit_source_frame`, `vqrx_stop_source`, `vqrx_source_config`, `vqrx_observation`,
  `VQRX_MAX_SOURCES`), état de l'appareil (`vqrx_set_device_state`), trace locale et bornée (`vqrx_start_trace`, `vqrx_stop_trace`), et les six fonctions JNI
  correspondantes de `RxNative`. Essais : `rx/src/tests_abi34.rs` (deux sources, l'une en Y8, l'autre en
  YUYV, rendent le même fichier qu'une seule ; veille ; contenu, erreurs et borne de la trace ; entrées hostiles). Les programmes C d'exemple et du corpus,
  compilés avec l'en-tête 3.3, passent avec la bibliothèque 3.4 (vu aussi avec l'archive 3.3.0 publiée).
  Essayée sur des images simulées : sous Windows avec MSVC ; sous Linux, suite complète du dépôt (1 412 essais
  réussis, 0 en échec) ; sur un Mac Intel, essais de l'interface (58 en réception, 25 en émission). NOT RUN
  pour la 3.4 : Apple Silicon, iOS, tout appareil Android, de vraies caméras.
- ABI 3.5 (2026-12-30, précision du 2026-12-30 de l'ADR 0018 ; dans aucune archive,
  publiée seulement dans l'AAR du SDK Kotlin 0.1.0, le 2026-12-31), un ajout seulement, en réception :
  le consentement `VQRX_CONSENT_MANUAL_AUTO_RESUME`, qui reprend sans nouvel accord un contenu déjà accepté dans
  ce magasin, si c'est le premier vu par la réception ; dès qu'un autre, même nouveau, a été offert ou reçu, ou si
  la reprise échoue, il est offert.
  `VQRX_CONSENT_MANUAL`, le défaut, redemande comme avant. Aucune fonction ajoutée, liste figée du
  JNI inchangée ; le SDK Kotlin emploie la nouvelle valeur par défaut. Essais : `rx/src/tests_abi35.rs`, et
  l'exemple C avec `--reprise-auto` (`rx/tests/exemple_c.rs`), sous Windows avec MSVC. Les programmes C et
  l'en-tête de la 3.4 passent avec la bibliothèque 3.5. Chargée sur un Galaxy S24+ par l'APK d'essai du SDK Kotlin
  (2026-12-30, transfert simulé, sans caméra), puis employée avec la caméra de ce modèle par l'application Android du dépôt
  (2027-01-01, un seul téléphone, reprises comprises). NOT RUN : Linux, macOS, iOS.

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
attendu donné d'avance ; depuis la 3.5, un accord déjà donné peut valoir pour la reprise).

Archive : les archives 3.4.0 sont **publiées** depuis le 2026-12-29 dans la release GitHub
[`capi-v3.4.0`](https://github.com/freeKC/VORQALUX/releases/tag/capi-v3.4.0), pour Windows x64, Linux x86_64
et macOS (Mac Intel) ; celles de la 3.3.0 (`capi-v3.3.0`, 2026-12-28) restent en ligne. Systèmes demandés et signatures :
[`docs/sdk/fr/c-cpp.md`](../../docs/sdk/fr/c-cpp.md#télécharger-une-archive). Pour lier un programme C
sans le dépôt, `tools/build-capi-archive.sh` construit les deux bibliothèques en release pour la machine
hôte et les range avec l'en-tête, les deux exemples, un README en anglais, la licence, les avis des
composants tiers et `SHA256SUMS` (zip sous Windows, tar.gz ailleurs) :

```sh
bash tools/build-capi-archive.sh --sortie DOSSIER       # construit, contrôle, puis livre
bash tools/build-capi-archive.sh --controles ARCHIVE    # rejoue les contrôles sur une archive faite
bash tools/build-capi-archive.sh --sortie DOSSIER --signer COMMANDE    # bibliothèques signées
bash tools/build-capi-archive.sh --controles ARCHIVE --signee          # contrôle aussi leur signature
```

Il ne livre que si tous ses contrôles passent (liste dans son en-tête). Le dernier compile les deux
exemples contre l'archive dépliée hors du dépôt ; le récepteur reçoit le cas `petit` du corpus commun
et doit rendre la référence, et l'émetteur doit refaire les mêmes images au bit près. Sous
Windows x64 avec MSVC : TEST, 2026-12-28. Linux x86_64, construction sur l'hôte : script joué en entier
le même jour sur une distribution récente, dont l'archive exige alors la glibc (2.35). macOS : script
joué en entier le même jour sur un Mac Intel sous macOS 10.15 (clang 12 d'Apple), tous les contrôles
passent ; Apple Silicon : NOT RUN. Le nom et le numéro de l'archive sont des options ; leurs défauts sont ceux des archives publiées.

Sous Linux, `--conteneur` construit les deux bibliothèques dans le conteneur Debian 11 des paquets de
l'application (podman, sans réseau) et refuse l'archive si elle exige une glibc plus récente que 2.31 ;
l'assemblage, les contrôles et l'essai de liaison restent sur l'hôte. Joué le 2026-12-28 sur une
machine Linux x86_64 (essai du script) : glibc exigée 2.30, tous les contrôles passent ;
l'archive construite sur l'hôte, qui exige la glibc 2.35, y est refusée.

Signature (Windows et macOS) : sans option, les bibliothèques ne sont pas signées. Avec
`--signer COMMANDE`, le script lance ce programme une fois par DLL ou `.dylib`, avant tout calcul
d'empreinte, avec le chemin de la bibliothèque pour seul argument ; le programme la signe en place, et un
code non nul arrête tout. Le script ne contient ni clé, ni certificat. L'archive est ensuite refusée si
une bibliothèque ne porte pas de signature Authenticode (Windows) ou Developer ID (macOS) ; le README de
l'archive dit l'état réel. Le contrat exact est dans l'en-tête du script. Essayé sous Windows le
2026-12-28 avec de fausses commandes de signature. Dans les archives publiées, les DLL sont signées (Authenticode),
les bibliothèques macOS sont signées (Developer ID) et notarisées par Apple, celles de Linux ne sont pas
signées. La forme des étiquettes, `capi-vX.Y.Z`, est décrite dans `CHANGELOG.md`.

Où elle a été essayée en 3.0 (pour la 3.1 et la 3.2, voir plus haut) : sous Windows (MSVC) ;
sous Linux, sur une machine Ubuntu le 2026-12-17,
avec gcc et g++ 15 en `-Wall -Wextra -Werror` : les 53 essais de `crates/capi` réussis, exemples
C compris (TEST). Pour iOS (arm64), les deux bibliothèques sont compilées en bibliothèque
statique par `tools/build-ios-libs.sh` dans la chaîne Codemagic, et l'application iPhone
(`apps/ios`) les emploie ; les essais de la crate n'y sont pas joués. Android : l'application
publiée (0.3.5) passe par ses propres ponts JNI (`crates/ffi`, `crates/ffi-tx`) ; celle du dépôt emploie, par le SDK
Kotlin, ces bibliothèques-ci (révision `db0442a0`, 2026-12-31). Elles sont compilées
et contrôlées pour Android (arm64 et x86_64) par `tools/build-android-sdk-libs.sh` depuis le
2026-12-27, pour l'AAR du SDK Kotlin. Celles d'arm64-v8a ont été chargées sur un téléphone (Galaxy S24+) par
l'application d'essai de ce SDK, le 2026-12-30, puis le 2026-12-31 avec l'AAR publié, pour un transfert simulé, sans
caméra. Le 2027-01-01, l'application du dépôt a reçu des fichiers par la caméra et en a émis un avec elles, sur un Galaxy S24+
(`apps/android/sdk/README.md`, « Essai avec une caméra »). x86_64 sur un appareil : NOT RUN.

Corpus commun (croisement des liaisons, niveau N3 de `docs/product/INTEROPERABILITY_PLAN.md`) :
trois cas, `petit` (10 240 octets, 6 images), `deux-chunks` (300 000 octets, 57 images) et `pertes`
(100 000 octets, 27 images : un état émis sur cinq absent, un sur trois abîmé, d'où 236 blocs
décodés sur 270). Images 1280 × 800 rendues par `vorqalux-tx`, caméra identité (SIMULATION). Elles
ne sont pas dans le dépôt : l'émission est déterministe, elles sont refaites par
`cargo run -p vorqalux-capi-rx --example corpus_n3 -- DOSSIER`, et chaque liaison contrôle leur
SHA-256. La référence figée, `testsupport/corpus_n3.txt`, est écrite par le même programme avec
`--figer` ; une ligne qui change est un changement de l'émission ou du décodage, à expliquer. Clés :

| Clé | Sens |
|---|---|
| `images`, `images_sha256` | nombre d'images et SHA-256 du fichier « vqframes » |
| `nom`, `taille`, `sha256` | fichier émis, donc à recevoir |
| `states`, `blocks_shown`, `blocks_decoded` | états décodés, blocs qu'ils portent, blocs décodés |
| `decode_sha256` | compteur, époque, blocs et pertes par cause de chaque état, rang et charge de chaque bloc |
| `blocks_sha256` | compteur, époque, rang, itérations du code correcteur et charge de chaque bloc |
| `states_sha256` | une ligne de texte par état : blocs, pertes par cause, itérations moyennes et maximales |
| `cumul_par_image` | après chaque image, avant la fin du flux : états/blocs affichés/blocs décodés |

Les six clés `states` à `states_sha256` sont l'objet `snapshot.fingerprint` du bilan
(`vqrx_result_json`, `resultJson` du SDK Kotlin), rempli si la configuration avancée porte
`"fingerprint": true`. Joué par Rust et par C (`rx/tests/corpus_n3.rs`), par le SDK Kotlin sur la JVM
(`CorpusN3Test.kt`) et par le module WebAssembly (`tools/web_rx.mjs corpus`). Celui-ci rend les six
clés dans l'objet `fingerprint` de son état JSON (`vq_rx_fingerprint(1)` avant l'ouverture, dernier
état fermé par `vq_rx_finish`) et compare en plus `cumul_par_image`.

Compilateur des essais C (`testsupport/ccomp.rs`) : celui que la crate `cc` trouve pour la cible,
ou celui que nomme `CC`. Avec Clang, hors Windows (Linux, macOS) : `CC=clang cargo test -p
vorqalux-capi-rx -p vorqalux-capi-tx --offline` ; sous Windows, les essais supposent MSVC (un
Clang de type GNU y recevrait des options d'édition de liens qu'il ne transmet pas à
`link.exe`). Le C++ passe par le même pilote (`-x c++`), `CXX` n'est pas lue
(`CXX=clang++` peut être posée, sans effet). Clang sous Linux : NOT RUN à ce jour, aucun obstacle
trouvé à la lecture.

macOS : essayée le 2026-12-24 sur un Mac Intel (`x86_64-apple-darwin`) sous macOS 10.15, avec
clang 12 des outils en ligne de commande d'Apple : 63 essais réussis, 0 en échec, 0 ignoré, programmes C et
C++ compris (TEST, IND-I2-46). Les archives publiées pour macOS ne valent que pour Mac Intel. Mac à puce Apple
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
