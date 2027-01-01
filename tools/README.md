# `tools/` : construction, intégration continue et contrôles

Les scripts de recherche (bancs, essais croisés, études) sont dans
[`research/tools/`](../research/tools). Tous les scripts se lancent depuis la racine du dépôt,
après `source tools/env.sh`.

| Fichier | Rôle |
|---|---|
| `env.sh` | environnement de construction (Rust, Android) ; à sourcer |
| `ci.sh` | contrôles d'intégration en une commande ; son en-tête liste les étapes |
| `build-android-libs.sh`, `build-android-tx-libs.sh` | anciens ponts JNI Android de réception (`libvq_ffi.so`, encore embarqué) et d'émission (`libvq_ffi_tx.so`, jusqu'à la 0.3.5) |
| `build-android-sdk-libs.sh` | bibliothèques natives du SDK Kotlin (`apps/android/sdk`), leurs contrôles et leur relevé d'empreintes |
| `build-capi-archive.sh` | archive de l'interface C pour la machine hôte, ses contrôles et son essai de liaison hors du dépôt ; `--conteneur` (Linux) la construit dans Debian 11 ; `--signer` (Windows, macOS) appelle une commande de signature ; dernières archives publiées : release [`capi-v3.4.0`](https://github.com/freeKC/VORQALUX/releases/tag/capi-v3.4.0) |
| `conteneur-debian11.sh` | conteneur Debian 11 commun à `build-linux-packages.sh` et `build-capi-archive.sh` ; à sourcer |
| `build-ios-libs.sh` | bibliothèque de l'application iOS (macOS et Xcode requis) |
| `build-windows-setup.sh` | installateur Windows de l'application |
| `build-linux-packages.sh` | paquet `.deb` et archive `.tar.gz` de l'application pour Linux, dans des conteneurs ; son en-tête dit comment |
| `build-macos-app.sh` | application macOS universelle et son image disque (sur un Mac, étapes `app`, `essai`, `dmg`, `controle` ; `apps/desktop/macos/README.md`) |
| `build-web.sh`, `build-web-rx.sh` | paquets Web de l'émetteur et du récepteur |
| `publish-crates.sh` | contrôle puis publication ordonnée des quatorze crates sur crates.io ; elles y sont en 0.4.0 depuis le 2026-12-29 |
| `build-npm-packages.sh` | paquets npm `@vorqalux/tx` et `@vorqalux/rx`, assemblés depuis les paquets Web construits ; non publiés au 2026-12-28 |
| `maven_central.py`, `test_maven_central.py` | contrôle du lot Maven Central du SDK Kotlin (`:sdk:lotMavenCentral`), essai d'un projet Android neuf hors du dépôt, APK d'essai à lancer sur un appareil et lecture de son journal (`verdict`), archive du portail une fois le lot essayé et signé, et leurs essais ; ne signe ni n'envoie rien. La clé PGP doit être une clé principale non expirée, et sa partie publique être sur un serveur de clés (keyserver.ubuntu.com, keys.openpgp.org ou pgp.mit.edu), que le portail interroge |
| `check_deps.py` | règles de dépendance DEP-1 à DEP-5 entre crates |
| `check_sdk_docs.py`, `test_controles_sdk.py` | documentation des SDK (`docs/sdk/`) et ses essais négatifs |
| `check_links.py`, `test_check_links.py` | liens, chemins et anciens chemins du dépôt, et leurs essais négatifs |
| `check_chemins_essais.py`, `test_check_chemins_essais.py` | aucune lettre de lecteur en dur (`D:/…`) dans le code Rust, et ses essais négatifs (IND-I1-34) |
| `empreintes_reference.py` | relevé des empreintes de référence (sorties figées comparées d'une version à l'autre) |
| `fuzz.sh` | fuzzing des parseurs (`fuzz/`) : une cible ou toutes, sous Linux avec Rust nightly ; `--essais` joue les cibles en Rust stable |
| `third_party_notices.py` | notices tierces de chaque produit livré ; celles du SDK Kotlin vont dans `apps/android/sdk/licenses/`, que l'AAR embarque |
| `licences_amont/` | textes de licence repris au dépôt d'origine pour les composants dont l'archive n'en a pas, lus par `third_party_notices.py` |
| `wasm_smoke.mjs`, `web_tx.mjs`, `web_rx.mjs`, `web_page.mjs`, `web_rx_page.mjs` | contrôles WebAssembly sous Node et dans un navigateur sans tête, appelés par `ci.sh` |
| `web_archive.py`, `web_notice.py`, `web_rx_notice.mjs` | archive et avis de licence des paquets Web |
| `pull-frames.sh` | rapatrie les images caméra de diagnostic enregistrées par l'application Android |
| `sim/` | programme indépendant du canevas P0 (Python et OpenCV) et ses vecteurs, lus par les tests |
