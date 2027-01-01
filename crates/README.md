# `crates/` : les bibliothèques Rust de VORQALUX

English readers: the integration guides are in [`docs/sdk/en/`](../docs/sdk/en/index.md).

Ce dossier contient le moteur Rust : deux façades à employer, les couches internes qu'elles
réexportent, et les liaisons vers C, Android (JNI) et le Web (WebAssembly). Les deux façades,
[`vorqalux-tx`](https://crates.io/crates/vorqalux-tx) et
[`vorqalux-rx`](https://crates.io/crates/vorqalux-rx), sont publiées sur crates.io en 0.4.0 depuis le
2026-12-29, avec leurs douze crates internes : `cargo add vorqalux-tx vorqalux-rx`. L'API 0.x peut changer à
chaque version, et les crates internes n'ont pas de promesse de stabilité propre. L'état de chaque pile est tenu dans [`docs/sdk/status.json`](../docs/sdk/status.json) et présenté dans
[`docs/sdk/fr/index.md`](../docs/sdk/fr/index.md).

## Quoi prendre

| Vous voulez | Prenez | Guide |
|---|---|---|
| émettre un fichier depuis Rust | [`vorqalux-tx`](vorqalux-tx) | [`rust.md`](../docs/sdk/fr/rust.md) |
| recevoir un fichier en Rust | [`vorqalux-rx`](vorqalux-rx) | [`rust.md`](../docs/sdk/fr/rust.md) |
| émettre ou recevoir depuis C ou C++ | [`capi`](capi) : en-tête `include/vorqalux.h`, bibliothèques `vorqalux_tx` et `vorqalux_rx` | [`c-cpp.md`](../docs/sdk/fr/c-cpp.md) |
| Android, en Kotlin | le paquet `com.vorqalux.sdk` ([`apps/android/sdk`](../apps/android/sdk)), au-dessus de l'interface C ; expérimental, 0.1.0 sur Maven Central depuis le 2026-12-31 (`com.vorqalux:vorqalux-sdk`) | [`android.md`](../docs/sdk/fr/android.md) |
| émettre depuis une page web | l'élément `<vorqalux-sender>` ([`web/sender`](../web/sender)), dont le module WebAssembly vient de [`web-tx`](web-tx) | [`web.md`](../docs/sdk/fr/web.md) |
| écrire votre propre implémentation | la spécification et ses vecteurs ([`docs/spec/`](../docs/spec)) | [`protocol.md`](../docs/sdk/fr/protocol.md) |

La réception dans une page web, l'élément `<vorqalux-receiver>` ([`web-rx`](web-rx) et
[`web/receiver`](../web/receiver)), est un prototype expérimental : en ligne sur la page Essayer de
vorqalux.com depuis le 2026-12-28, sans archive ni paquet publié.

## Les deux façades

| Paquet | Rôle |
|---|---|
| [`vorqalux-tx`](vorqalux-tx) | émission : lecture du fichier, empreintes, manifeste, code fontaine, ordonnancement et rendu des images. Son graphe de dépendances ne contient aucune crate de réception (règle DEP-1). |
| [`vorqalux-rx`](vorqalux-rx) | réception : détection, décodage, magasin persistant, vérification du SHA-256 avant publication du fichier. Son graphe ne contient ni l'ordonnancement ni le code d'émission (règle DEP-2). |

Exemples compilés et exécutés par `cargo test --workspace` : `vorqalux-tx/examples`,
`vorqalux-rx/examples` et le paquet [`examples/rust`](../examples/rust).

## Couches internes

Les façades les réexportent par liste blanche. Une application ou un exemple ne doit pas en
dépendre directement (règle DEP-4) ; les règles DEP-1 à DEP-4 sont contrôlées par
`tools/check_deps.py`, étape bloquante de `tools/ci.sh`.

| Dossier | Paquet | Rôle |
|---|---|---|
| [`wire`](wire) | `vq-wire` | formats filaires : CRC32C, Reed-Solomon GF(256), paquets V1/V2/E3, manifeste V1 |
| [`content`](content) | `vq-content` | SHA-256 en flux, arbre de Merkle, records, `blob_id`, catalogue D1 |
| [`fountain`](fountain) | `vq-fountain` | adaptateur RaptorQ (RFC 6330) |
| [`softfec`](softfec) | `vq-softfec` | blocs LDPC à décision souple |
| [`vq-frame`](vq-frame) | `vq-frame` | contrats d'image de caméra, source factice, rejeu PNG |
| [`vq-p0`](vq-p0) | `vq-p0` | format et émission du profil P0 |
| [`vq-ff1`](vq-ff1) | `vq-ff1` | format FF1 et rendu d'un état |
| [`phy`](phy) | `vq-phy` | démodulateur P0 |
| [`fast`](fast) | `vq-fast` | réception FF1 : front, assemblage des états, récepteur hors entrées-sorties |
| [`sched`](sched) | `vq-sched` | carrousel P0, session d'émission, horloge de présentation |
| [`rx`](rx) | `vq-rx` | récepteur persistant : assemblage, magasin sur disque, décodage, preuves, fichier final |
| [`vq-sys`](vq-sys) | `vq-sys` | appels système (fils, mesures du processus) |
| [`vq-abi`](vq-abi) | `vq-abi` | socle commun des liaisons : poignées opaques, texte des erreurs |
| [`vq-replay`](vq-replay) | `vq-replay` | lecteur des jeux de capture `vqlab-capture-1`, pour les outils |
| [`sim`](sim) | `vq-sim` | canal optique synthétique écran vers caméra, pour les essais |

## Liaisons

| Dossier | Contenu | État |
|---|---|---|
| [`capi`](capi) | interface C : `include/vorqalux.h`, bibliothèques `rx` et `tx`, `common`, exemples C, contrôles de l'en-tête | expérimentale, ABI 3.4, publiée en archives (`capi-v3.4.0`) ; dans l'application iPhone depuis sa version 0.3.3, en 3.2 ([README](capi/README.md)) |
| [`ffi`](ffi) | `libvq_ffi.so`, pont JNI de réception de l'application Android | interne à l'application, pas une interface publique ([README](ffi/README.md)) |
| [`ffi-tx`](ffi-tx) | `libvq_ffi_tx.so`, liaison JNI d'émission de l'application Android jusqu'à la 0.3.5 | expérimentale |
| [`web-tx`](web-tx) | module WebAssembly de `<vorqalux-sender>` | expérimental ; hors du workspace, construit par `tools/build-web.sh` |
| [`web-rx`](web-rx) | module WebAssembly du récepteur Web | prototype expérimental, en ligne sur vorqalux.com ; hors du workspace, construit par `tools/build-web-rx.sh` |
| [`wasm-smoke`](wasm-smoke) | démonstration WebAssembly vérifiée sous Node | hors du workspace, contrôlée par `tools/ci.sh` |

## Construire et vérifier

```sh
source tools/env.sh
cargo test --workspace
bash tools/ci.sh
```

Les paquets hors du workspace (`web-tx`, `web-rx`, `wasm-smoke`, et les bancs
`fast/devbench`, `fast/labreplay`, `softfec/labref`) ont leur propre `[workspace]`.
