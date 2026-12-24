# Notices tierces par produit livré (THIRD_PARTY_NOTICES) : outil et première génération

Date : 2026-12-06. Cadre : lot I1-1 de la piste INDUSTRIALISATION, ligne `IND-I5-12` de
`docs/backlog.csv` (« Notices générées pour chaque binaire ; requis avant tout binaire publié »),
point L18 et § 6 (tableau des fichiers, ligne `THIRD_PARTY_NOTICES`) de
`docs/product/OPEN_SOURCE_STRATEGY.md`, confrontation à `docs/SBOM.md`.

Étiquettes : **CALCUL** pour tout résultat de l'outil (lecture du `Cargo.lock`, de la sortie de
`cargo tree`, des archives du registre cargo local et des fichiers Gradle du dépôt ; rien n'est
compilé ni exécuté) ; **TEST** pour les essais de l'outil lui-même ; **NOT RUN** pour ce qui n'a
pas tourné ; **NON VÉRIFIÉ** pour une affirmation reprise d'une source sans contrôle dans ce lot ;
**HYPOTHÈSE** pour une supposition explicite. Aucune mesure. Ce rapport est un inventaire, pas un
avis juridique.

Rien n'a été compilé (ni `cargo build`, ni `cargo check`, ni `cargo test`, ni Gradle). Aucun code
Rust ou Kotlin, aucun `Cargo.toml`, aucun `Cargo.lock`, aucun format, registre ou identifiant n'a
été modifié. Aucun fichier `THIRD_PARTY_NOTICES` n'a été placé à la racine du dépôt : la
publication en décidera.

Révision : exécution finale à `967e3c8241257666237b745b59139ff97a7a2e21` (`git rev-parse HEAD`).
La révision a avancé pendant le lot (`9f31fbc`, puis `6974fe6`, puis `1f8ba82` et `967e3c8`) par
des commits d'autres lots ; `git diff --stat 6974fe6 HEAD` et `git diff --stat HEAD` sont vides sur
les entrées de l'outil : `Cargo.lock`, les `Cargo.toml`, `docs/SBOM.md`, `apps/android/` et
`crates/phy/src/aruco.rs`. L'arbre de travail porte des modifications d'autres lots
(`crates/fast/labreplay/**`, rapports et outils de la séance G, documents de `docs/product/`,
`docs/backlog.csv`) ; aucune n'est une entrée de l'outil.

Empreintes (SHA-256) :

| Élément | Empreinte |
|---|---|
| `Cargo.lock` (avant et après chaque exécution) | `30e722ae524a51f267cf8c5d067f79e742c4e0d95994f699a4e2223ae7e865e8` |
| `tools/third_party_notices.py` | `16b33cae83af424454c469a7508c14c850cbbb37f674d352d0b25018d03580f8` |
| `docs/SBOM.md` (entrée de la confrontation) | `40aa79c9907a3b3e58a2f2952889d2f374bd63484e041a56cd51ff0ab186000e` |
| `THIRD_PARTY_NOTICES_vorqalux.txt` | `f2eed11af2debac7d8f1b2065eac6db69325c4c778973e4e0b872a9d06d02462` |
| `THIRD_PARTY_NOTICES_vorqalux-tx.txt` | `be091336bd2c9bef79b72648d7b1fbbb1944959c2bd868923db99db8f724367e` |
| `THIRD_PARTY_NOTICES_libvq_ffi-android.txt` | `d0bdec4097009fc50151d00de5487b2854a556e035cb6b9eab01ee84d80981a5` |
| `THIRD_PARTY_NOTICES_global.txt` | `cfbfe08102a673db3c27dc7f113d8c4d271c67125404ef018d85c072f6486cf3` |
| `inventaire.json` | `c94cb74fa9825b502054a8654a16f23950b5e30aaf395e5a329e3cb0280aa523` |

Pièces : `tools/third_party_notices.py` (outil) ; `research/reports/data/notices_tierces/` (les
quatre fichiers de notices et l'inventaire JSON).

Note du 2026-12-07 : les empreintes de `docs/SBOM.md` et de `inventaire.json` du tableau ci-dessus
sont celles du 2026-12-06 ; `docs/SBOM.md` a été modifié depuis (corrections d'après ce rapport,
retrait du tiret cadratin, puis, le 2026-12-07, notes datées sur le champ `license` des crates du
projet), et l'inventaire, qui enregistre l'empreinte du SBOM confronté
(`confrontation_sbom.sbom_sha256`), a été régénéré le 2026-12-07 par
`python -I -B -X utf8 tools/third_party_notices.py` (code 0). Valeurs actuelles (SHA-256) :
`docs/SBOM.md` `2bcb23f7914f4107c575449ae64dfc7729f1ea3fbf23726319e7f5a7b613bd21`,
`inventaire.json` `41239e67e1e0b30dc1254e8fdca6ba7fd1e5734b4f4e3176e9952ee32b4c0b92` (valeur
archivée juste avant : `5a02a69c30563c65403ec65c961fe07fec830d3cad6ddfddc0d896e7f47367d9`, seule
la ligne `sbom_sha256` diffère). Inchangés : `Cargo.lock`, l'outil et les quatre fichiers de
notices (mêmes empreintes que dans le tableau), aucun écart de licence ni de macro dans la
confrontation (listes vides). L'ajout du champ `license` aux `Cargo.toml` du projet n'est pas une
entrée de l'outil. `--verifier` et `--verifier --strict` rendent 0 (« notices conformes »).

Note du 2026-12-24 (IND-I2-41) : l'outil a un quatrième produit, `vorqalux-linux` (même paquet
`vorqalux-desktop`, cible `x86_64-unknown-linux-gnu`), avec son propre fichier pour que les notices de
Windows ne citent rien qui n'y soit pas lié ; préparé, aucun binaire Linux n'est livré. Il n'est pas
confronté à l'annexe A de `docs/SBOM.md`, qui n'a pas de colonne pour lui (ses crates y sont au § 3).
Les fichiers archivés, restés à l'état du 2026-12-07 alors que le `Cargo.lock` avait changé, ont été
régénérés le même jour ; les empreintes et les comptes de ce rapport restent ceux de la première
génération. État courant : `--verifier`. Un composant lié de plus n'a pas de fichier de licence dans
son archive (`spirv` 0.4.0, Apache-2.0) : à ajouter au § 11, point 1, avant toute livraison Linux.
Seconde licence dans `rfd` 0.18.0 : `src/backend/xdg_desktop_portal/window_identifier/LICENSE` (MIT,
« Copyright (c) 2020 Bilal Elmoussaoui »), module compilé sous Linux seulement ; reproduite dans la
notice de Linux (table `COMPLEMENTS_PAR_CIBLE` de l'outil), signalée non reproduite dans celle de
Windows.

Note du 2026-12-24 (IND-I2-46) : cinquième produit, `vorqalux-macos` (même paquet, cible
`x86_64-apple-darwin`), pour la même raison ; préparé, aucun binaire macOS n'est livré. Dix composants
liés sous la seule licence MIT n'ont pas de texte dans leur archive (`block2`, `dispatch`, `objc-sys` et
des crates `objc2`, liste à `docs/SBOM.md` § 3) : à ajouter au § 11, point 1, avant toute livraison macOS.

---

## 1. En bref

| Question | Réponse | Étiquette |
|---|---|---|
| Notices par produit | 3 fichiers engendrés (CLI `vorqalux`, émetteur Windows `vorqalux-tx`, bibliothèque native Android `libvq_ffi.so`), plus un fichier global et un inventaire JSON | CALCUL |
| Composants tiers liés au binaire | CLI 43 ; émetteur 139 ; bibliothèque Android 43 (identiques pour les deux ABI) ; 149 distincts | CALCUL |
| Composants utilisés à la compilation seulement (macros procédurales et ce qu'elles seules atteignent) | CLI 9 ; émetteur 18 ; Android 9 ; 20 distincts ; cités à part par prudence, avec leurs textes | CALCUL |
| Dépendances des scripts de construction | non citées dans les notices (§ 5, point 3) ; relevé : CLI 0, émetteur 3, Android 7 (§ 4) | CALCUL |
| Cibles hors ligne | les 4 exécutions de `cargo tree -e normal` (x86_64-pc-windows-msvc deux fois, aarch64-linux-android, x86_64-linux-android) et les 2 requêtes de fonctionnalités ont abouti ; aucune liste partielle | CALCUL |
| Licences à alternative | 146 composants sur 169 ; choix consigné sur chaque fiche ; branche retenue : Apache-2.0 dans 128 cas sur 149 composants liés | CALCUL |
| Copyleft | aucun retenu ; un seul en alternative (`self_cell` 1.3.0 : Apache-2.0 OR GPL-2.0-only), branche GPL écartée et son texte non reproduit | CALCUL |
| Textes manquants | 11 composants sans aucun fichier de licence dans leur archive (7 crates egui, `accesskit`, `profiling`, `jni`, et 2 macros jni) ; `epaint_default_fonts` sans texte pour sa part de code ; `accesskit` cite en plus un code dérivé de Chromium dont le fichier de licence manque (§ 6.4) | CALCUL |
| Polices compilées dans l'émetteur | Hack-Regular (MIT et Bitstream Vera License), Ubuntu-Light (Ubuntu Font Licence 1.0), egui-icons (sous-ensemble d'emoji-icon-font, MIT) ; **NotoEmoji (OFL-1.1) et emoji-icon-font complète ne sont PAS compilées** (fonctionnalité `monochrome_emoji_fonts` non activée) ; le texte OFL est gardé par prudence | CALCUL |
| Écarts avec `docs/SBOM.md` (annexe A) | aucun sur les ensembles de paquets (157, 52, 52), les licences déclarées ni le repérage des macros ; écarts de périmètre et d'information au § 7, dont les polices du § 3 du SBOM | CALCUL |
| Élément nouveau par rapport au SBOM | module `spin` vendu par `tracing-core` 0.1.36 (compilé : fonctionnalité `std` non activée) ; code dérivé de Chromium et de kurbo dans `accesskit` 0.25.2 | CALCUL |
| Dépendances Java et Kotlin de l'APK | relevé de ce que le dépôt déclare (13 bibliothèques au catalogue, 3 greffons, wrapper) ; **résolution et licences NOT RUN** (Gradle non lancé) | CALCUL / NOT RUN |
| Reproductibilité | deux exécutions complètes : fichiers identiques octet pour octet ; `--verifier` rend 0 | TEST |
| `--verifier` | rend 1 sur notice altérée, sur empreinte de `Cargo.lock` différente, sur inventaire absent ; 0 avec AVERTISSEMENT quand seule la chaîne Rust diffère (1 avec `--strict`) ; 2 sur racine refusée ou cargo absent | TEST |

---

## 2. L'outil

### 2.1 Fonctionnement

`tools/third_party_notices.py` (Python 3.11, bibliothèque standard seule : `tomllib`, `tarfile`,
`gzip`). La table `PRODUITS` (l. 74) fixe les trois produits, leur paquet cargo, leurs cibles et
la commande de construction supposée :

| Produit | Paquet | Cibles | Construction supposée | Motif des cibles |
|---|---|---|---|---|
| `vorqalux` | `vorqalux` (`apps/cli`) | x86_64-pc-windows-msvc | `cargo build --release --offline -p vorqalux`, paquet seul | binaire Windows, comme `docs/SBOM.md` § 1 |
| `vorqalux-tx` | `vorqalux-tx` (`apps/desktop`) | x86_64-pc-windows-msvc | `cargo build --release --offline -p vorqalux-tx`, paquet seul | émetteur Windows |
| `libvq_ffi-android` | `vq-ffi` (`crates/ffi`) | aarch64-linux-android, x86_64-linux-android | `cargo ndk ... build --release -p vq-ffi` (`tools/build-android-libs.sh` l. 51), paquet seul | l'APK livre les deux ABI (`apps/android/app/build.gradle.kts` l. 17 et l. 33 : `vqAbis = listOf("arm64-v8a", "x86_64")`) ; `docs/SBOM.md` n'avait traité qu'arm64 |

**Construction supposée.** Chaque notice décrit le paquet construit **seul** ; la commande est
écrite en tête de la notice. Une construction groupée unifie les fonctionnalités : c'est le cas de
`research/tools/ff1_croise.sh` l. 77 (`cargo build --release --offline -p vorqalux-tx -p vorqalux`). CALCUL
refait dans ce lot : avec la cible Windows, l'arbre de la CLI construite avec l'émetteur gagne
`zerocopy-derive` 0.8.66 (macro, compilation seulement) ; les composants liés ne changent pas
dans l'état actuel, sans garantie pour la suite. Les binaires publiés doivent donc être construits
paquet par paquet, ou l'outil doit refléter la construction réelle (§ 11).

**Périmètre de l'arbre.** Seules les dépendances normales sont suivies (`-e normal`). Les
dépendances des scripts de construction (`build-dependencies`) ne sont pas citées : décision au
§ 5, point 3 ; relevé au § 4.

Pour chaque produit et chaque cible, l'outil :

1. refuse de lancer cargo (code 2) si `--racine` n'est pas la racine du dépôt git ou si le
   `Cargo.lock` n'y est pas suivi (même garde que `tools/check_deps.py`) ;
2. lance `cargo tree -e normal --offline --locked -p <paquet> --target <cible> --prefix depth
   --no-dedupe` depuis la racine, et compare l'empreinte du `Cargo.lock` avant et après (code 2
   si elle change) ; un échec de cible est consigné dans la notice (« liste PARTIELLE ») au lieu
   d'arrêter l'outil ; le message d'échec est écrit après masquage de la racine du dépôt, de
   `CARGO_HOME` et du dossier personnel (fonction `masquer`, l. 273) ;
3. parcourt l'arbre sans déduplication : un composant est **lié** s'il est atteint depuis la
   racine sans traverser de nœud marqué `(proc-macro)` ; sinon il est **utilisé à la compilation
   seulement** ; les crates du projet (paquets sans `source` dans le `Cargo.lock`) sont listées à
   part ;
4. pour les composants de la table `CONDITIONNELS` (l. 123 : `epaint_default_fonts`,
   `tracing-core`), lance `cargo tree -e normal,features --offline --locked -p <paquet> --target
   <cible> -i <nom>@<version> --prefix none`, lit les fonctionnalités activées et consigne leur
   effet sur le contenu compilé (« Compilation conditionnelle » sur la fiche et en section 3) ;
5. lit chaque composant **dans son archive `.crate` du cache cargo local**
   (`$CARGO_HOME/registry/cache/<index>/<nom>-<version>.crate` ; le chemin n'est jamais écrit dans
   les sorties), après avoir vérifié que son SHA-256 est celui du `Cargo.lock` (code 2 sinon) :
   169 archives sur 169 conformes. Le contenu lu (`Cargo.toml`, fichiers de licence, sources) est
   donc celui de l'archive vérifiée, pas le dossier extrait `registry/src`. À défaut d'archive,
   l'outil lit le dossier extrait et la fiche porte « contenu lu non vérifié » (cas non rencontré) ;
6. lit le champ `license` ou `license-file` du `Cargo.toml` ;
7. copie les fichiers dont le nom commence par LICENSE, LICENCE, COPYING, NOTICE, COPYRIGHT ou
   UNLICENSE à la racine du composant (et dans un dossier `LICENSES/`), le fichier de
   `license-file`, et les fichiers complémentaires connus de la table `COMPLEMENTS` (l. 112) ; les
   textes sont normalisés (BOM retiré, fins de ligne LF, espaces de fin de ligne retirés),
   dédupliqués par empreinte et cités par un identifiant `T-` suivi des 12 premiers chiffres
   hexadécimaux de leur SHA-256 ;
8. signale les autres fichiers dont le nom évoque une licence (non reproduits, « à examiner »), et
   relève dans l'inventaire les fichiers de code (`.rs`, `.c`, `.h`, etc.) qui portent une mention
   de droits d'auteur datée ou un identifiant SPDX (`sources_mentions_droits`), sans les examiner
   un à un (§ 6.4) ; reporte les remarques relevées à la main pour une version précise (table
   `REMARQUES`, l. 153) ;
9. reconnaît la ou les licences d'un texte par des expressions caractéristiques (`SIGNATURES`,
   l. 208 ; titre seul pour les licences à copyleft, `SIGNATURES_TITRE`, l. 198 à 204) : c'est une
   **heuristique**, qui sert au choix de branche et au repérage des textes manquants, jamais à
   modifier un texte (limites au § 6.6) ;
10. analyse l'expression SPDX (opérateurs `AND`, `OR`, `WITH`, parenthèses, et `/` ancien au
    sens de `OR`), applique la règle de choix (§ 5) et produit les points d'attention, dont les
    conditions propres aux licences de polices (`CONDITIONS_POLICE`, l. 227 : Bitstream Vera,
    OFL-1.1, Ubuntu Font) ;
11. lit la chaîne Rust (`rustc -vV`, `rustc --print sysroot`) pour citer le fichier de notices de
    la bibliothèque standard, et les fichiers Gradle du dépôt pour l'APK (§ 8) ;
12. confronte le résultat à l'annexe A de `docs/SBOM.md` (§ 7) ; un SBOM sans section
    « ## Annexe A », un fichier Gradle manquant ou illisible donnent le code 2 (et non une trace
    Python).

### 2.2 Sorties et garanties

| Fichier (dans `research/reports/data/notices_tierces/`) | Contenu |
|---|---|
| `THIRD_PARTY_NOTICES_<produit>.txt` | en-tête (empreinte du `Cargo.lock`, paquet, cibles, construction supposée, commandes, périmètre) ; 1 résumé et comptes par licence retenue ; 2 règle de choix ; 3 points d'attention (suffixe « (compilation seulement) » pour les composants non liés) ; 4 fiche de chaque composant lié (licence déclarée, licence retenue, choix consigné, textes, fichiers non reproduits, attention, compilation conditionnelle, mentions dans les sources, cibles) ; 5 composants utilisés à la compilation seulement ; 6 éléments non couverts par l'outil ; 7 textes de licence |
| `THIRD_PARTY_NOTICES_global.txt` | union des trois produits, avec la liste des produits de chaque composant (« (compilation) » quand il n'y est pas lié) |
| `inventaire.json` | format `vorqalux-third-party-notices-1` : empreinte du `Cargo.lock`, périmètre, règle de choix, chaîne Rust, relevé Gradle, confrontation au SBOM, fiche de chaque composant (dont `sources_mentions_droits`), et par produit les commandes, états, construction supposée, fonctionnalités conditionnelles, listes triées et comptes par licence |

L'outil n'écrit que dans le dossier `--sortie` (par défaut celui ci-dessus) et ne crée ni ne
modifie aucun `Cargo.lock`. Les sorties ne contiennent ni date, ni révision git, ni chemin absolu
(contrôle : aucune lettre de lecteur suivie d'une barre oblique inverse, aucun dossier personnel,
aucun nom de la chaîne d'outils dans les cinq fichiers ; seules des adresses web des textes de
licence répondent à une recherche plus large). Le JSON est trié (`sort_keys`).

Entrées qui changent les sorties, toutes voulues :

| Entrée | Nature | Effet sur `--verifier` |
|---|---|---|
| `Cargo.lock` | dépôt | écart, code 1 (empreinte comparée en premier) |
| `Cargo.toml` du dépôt (fonctionnalités, dépendances) | dépôt, par `cargo tree` | écart, code 1 |
| archives du registre (contenu des composants) | figées par les empreintes du `Cargo.lock` | code 2 si une archive diffère de son empreinte |
| tables de l'outil (`PRODUITS`, `COMPLEMENTS`, `CONDITIONNELS`, `REMARQUES`) | dépôt | écart, code 1 |
| fichiers Gradle (`gradle/libs.versions.toml`, `app/build.gradle.kts`, `gradle/wrapper/gradle-wrapper.properties` et `.jar`, présence de `gradle/verification-metadata.xml` et de `*.lockfile`) | dépôt | écart, code 1 |
| `docs/SBOM.md` | dépôt | écart, code 1 (inventaire seulement) |
| version de `rustc`, empreinte et taille de `COPYRIGHT-library.html`, bibliothèques standard installées pour les trois cibles (`cibles_std_installees`) | **machine** | AVERTISSEMENT seulement : la régénération reprend ces valeurs de l'inventaire archivé ; code 1 avec `--strict` |

Aucune chaîne n'est épinglée dans le dépôt (pas de `rust-toolchain.toml`) : une CI qui veut
`--strict` doit épingler la chaîne et installer les bibliothèques standard des trois cibles.

| Option | Effet | Code |
|---|---|---|
| (aucune) | engendre et écrit les cinq fichiers | 0 ; 2 sur erreur |
| `--verifier` | n'écrit rien ; compare l'empreinte du `Cargo.lock` enregistrée dans l'inventaire archivé ; régénère en mémoire (avec la chaîne Rust archivée) et compare octet pour octet ; signale par AVERTISSEMENT une chaîne Rust différente | 0 si tout correspond, 1 sinon (avec la liste des écarts), 2 sur erreur |
| `--verifier --strict` | idem, et une chaîne Rust différente compte comme écart | 0 ou 1 ; 2 sur erreur |
| `--sortie DOSSIER` | dossier de sortie (ou dossier archivé à vérifier) | |
| `--racine`, `--cargo`, `--rustc` | racine du dépôt (contrôlée), exécutables | |

Usage prévu en CI (non branché, § 11) : `python -I -B -X utf8 tools/third_party_notices.py
--verifier` après `source tools/env.sh` ; un code 1 signifie que les notices archivées ne
correspondent plus au `Cargo.lock` ou à une autre entrée du dépôt et qu'il faut les régénérer.

---

## 3. Commandes exécutées

Toutes depuis la racine du dépôt, en Git Bash, après `source tools/env.sh` (cargo 1.100.1,
rustc 1.100.1).

| Commande | Code de retour |
|---|---|
| `python -I -B -X utf8 tools/third_party_notices.py` (écrit les cinq fichiers) | 0 |
| `python -I -B -X utf8 tools/third_party_notices.py --verifier` | 0 (« notices conformes ») |
| `python -I -B -X utf8 tools/third_party_notices.py --sortie <dossier temporaire hors dépôt>` puis `diff -r -q` avec le dossier archivé | 0 ; aucune différence |

Commandes lancées par l'outil (reportées en tête de chaque notice et dans l'inventaire), toutes
de code 0 :

```
cargo tree -e normal --offline --locked -p vorqalux --target x86_64-pc-windows-msvc --prefix depth --no-dedupe
cargo tree -e normal --offline --locked -p vorqalux-tx --target x86_64-pc-windows-msvc --prefix depth --no-dedupe
cargo tree -e normal,features --offline --locked -p vorqalux-tx --target x86_64-pc-windows-msvc -i epaint_default_fonts@0.38.0 --prefix none
cargo tree -e normal,features --offline --locked -p vorqalux-tx --target x86_64-pc-windows-msvc -i tracing-core@0.1.36 --prefix none
cargo tree -e normal --offline --locked -p vq-ffi --target aarch64-linux-android --prefix depth --no-dedupe
cargo tree -e normal --offline --locked -p vq-ffi --target x86_64-linux-android --prefix depth --no-dedupe
rustc -vV
rustc --print sysroot
```

Commandes de contrôle lancées à la main pendant le lot (lecture seule) :

```
cargo tree -e features --offline --locked -p vorqalux-tx --target x86_64-pc-windows-msvc -i tracing-core --prefix none
cargo tree -e features --offline --locked -p vorqalux-tx --target x86_64-pc-windows-msvc -i epaint_default_fonts --prefix none
cargo tree -e normal,build --offline --locked -p <paquet> --target <cible> --prefix none --no-dedupe   (les quatre couples ci-dessus)
cargo tree -e normal,build --offline --locked -p vorqalux-tx --target x86_64-pc-windows-msvc -i <nom> --prefix none --depth 1
cargo tree -e normal --offline --locked -p vorqalux -p vorqalux-tx --target x86_64-pc-windows-msvc --prefix depth --no-dedupe
```

La première montre que `tracing-core` n'est atteint que par `tracing` ← `winit` ← `egui-winit`,
chacun avec `default-features = false` (lu dans les `Cargo.toml` du registre de `tracing` 0.1.44
et de `winit` 0.30.13) ; la deuxième, que seule la fonctionnalité `default` (vide) d'
`epaint_default_fonts` est activée, par `epaint` ← `egui` (fonctionnalité `default_fonts`).

---

## 4. Résultats par produit (CALCUL)

| Produit | Version du paquet | Liés | Compilation seule | Textes distincts | Crates du projet dans l'arbre |
|---|---|---:|---:|---:|---|
| `vorqalux` (CLI) | 0.1.0 | 43 | 9 | 52 | vq-content, vq-fast, vq-fountain, vq-phy, vq-rx, vq-sched, vq-sim, vq-softfec, vq-wire |
| `vorqalux-tx` | 0.2.1 | 139 | 18 | 110 | vq-content, vq-fast, vq-fountain, vq-phy, vq-sched, vq-softfec, vq-wire |
| `libvq_ffi-android` (`vq-ffi`) | 0.2.1 | 43 | 9 | 45 | vq-content, vq-fast, vq-fountain, vq-phy, vq-rx, vq-softfec, vq-wire |
| global (union) | | 149 | 20 | 122 | |

Les arbres d'aarch64-linux-android et de x86_64-linux-android donnent exactement les mêmes
composants (aucun composant présent sur une seule ABI). 35 composants sont liés aux trois
produits. Les composants liés de la CLI et de la bibliothèque Android diffèrent par 16 paquets
(CLI seule : `clap`, `clap_builder`, `clap_lex`, `anstyle`, `rand_chacha`, `rand_core`,
`ppv-lite86`, `zerocopy` ; Android seule : `jni`, `jni-sys`, `combine`, `bytes`, `simd_cesu8`,
`simdutf8`, `libc`, `log`).

Licence **retenue**, composants liés :

| Licence retenue | CLI | Émetteur | Android | Union |
|---|---:|---:|---:|---:|
| Apache-2.0 | 38 | 120 | 36 | 128 |
| MIT | 4 | 10 | 6 | 12 |
| Apache-2.0 AND Unicode-3.0 | 1 | 3 | 1 | 3 |
| Unicode-3.0 | | 2 | | 2 |
| Apache-2.0 AND MIT (`dpi`) | | 1 | | 1 |
| Apache-2.0 AND OFL-1.1 AND Ubuntu-font-1.0 (`epaint_default_fonts`) | | 1 | | 1 |
| ISC (`libloading`) | | 1 | | 1 |
| Zlib (`foldhash`) | | 1 | | 1 |
| **Total** | **43** | **139** | **43** | **149** |

Licence **déclarée**, composants liés de l'émetteur (les deux autres produits sont dans
`inventaire.json`, `comptes_licence_declaree_lies`) : MIT OR Apache-2.0 87 ; Apache-2.0 OR MIT
16 ; MIT 9 ; Apache-2.0 4 ; (MIT OR Apache-2.0) AND Unicode-3.0 3 ; Apache-2.0/MIT 2 ;
MIT/Apache-2.0 2 ; MIT OR Apache-2.0 OR Zlib 2 ; MIT OR Zlib OR Apache-2.0 2 ; Unicode-3.0 2 ;
Zlib OR Apache-2.0 OR MIT 2 ; et une fois chacune : (MIT OR Apache-2.0) AND OFL-1.1 AND
Ubuntu-font-1.0, 0BSD OR MIT OR Apache-2.0, Apache-2.0 AND MIT, Apache-2.0 OR GPL-2.0-only,
BSD-2-Clause OR Apache-2.0 OR MIT, ISC, Unlicense OR MIT, Zlib.

Composants utilisés à la compilation seulement : Apache-2.0 15, Unicode-3.0 2 (`yoke-derive`,
`zerofrom-derive`), MIT 1 (`synstructure`) pour l'émetteur ; Apache-2.0 8 et Apache-2.0 AND
Unicode-3.0 1 (`unicode-ident`) pour la CLI et pour Android. `unicode-ident` est lié à l'émetteur
(par `naga`) et seulement utilisé à la compilation pour la CLI et Android, comme le disait
`docs/SBOM.md` § 3.

Dépendances des scripts de construction seules (différence entre `cargo tree -e normal,build` et
`cargo tree -e normal`, commandes du § 3), **non citées dans les notices** :

| Produit | Dépendances de construction seules | Utilisées par (script `build.rs` lu) |
|---|---|---|
| CLI | aucune | |
| Émetteur | `autocfg` 1.5.1, `cfg_aliases` 0.2.2, `version_check` 0.9.5 | `num-traits` (sondes du compilateur), `naga`, `wgpu`, `wgpu-core`, `wgpu-hal`, `winit` (`cfg_aliases!`), `ahash` (version du compilateur) |
| Android (deux ABI) | `rustc_version` 0.4.1, `semver` 1.0.28, `walkdir` 2.5.1, `same-file` 1.0.6, `winapi-util` 0.1.11, `windows-link` 0.2.1, `windows-sys` 0.61.2 | `jni-macros` (version du compilateur), `simd_cesu8` (déclare `rustc_version` mais `build = false`), `jni` (déclare `walkdir` ; son `build.rs` n'émet que des options `cfg`) |

Les scripts lus (`build.rs` de `num-traits`, `ahash`, `winit`, `naga`, `wgpu`, `wgpu-core`,
`wgpu-hal`, `jni`, `jni-macros` dans le registre) n'émettent que des options de compilation
(`cfg`) ; aucun n'écrit de fichier dans `OUT_DIR` inclus ensuite au code (recherche de `fs::`,
`write`, `OUT_DIR`, `include`). `winapi-util`, `windows-sys` et `windows-link` n'apparaissent
pour Android que parce que la machine de construction est sous Windows (`walkdir` ne les demande
que sous `cfg(windows)`) : la liste dépend de la machine, ce qui motive en partie leur exclusion
des notices (§ 5, point 3).

Aucun fichier `NOTICE*` n'existe dans les 169 archives (ce qui confirme, pour `raptorq` 2.0.2,
le constat de `OPEN_SOURCE_STRATEGY.md` § 5.2). Aucun composant n'utilise `license-file`. Aucun
texte n'a demandé de décodage de repli (tous en UTF-8).

---

## 5. Choix consignés et décisions

Décisions prises dans ce lot, **décidées le 2026-12-06 par délégation du propriétaire,
révisables par lui** :

1. **Règle de choix des expressions à alternative** (`REGLE_CHOIX`, l. 182 ; reproduite en tête
   de chaque notice) : (1) écarter toute branche contenant une licence à copyleft ; (2) préférer
   la branche dont le texte figure dans les fichiers du composant ; (3) puis l'ordre Apache-2.0,
   MIT, BSD-3-Clause, BSD-2-Clause, ISC, Zlib, 0BSD, Unicode-3.0, Unicode-DFS-2016, BSL-1.0,
   Unlicense, CC0-1.0, OFL-1.1, Ubuntu-font-1.0. Motif de l'ordre : Apache-2.0 est la licence du
   projet (DEC-06) et porte une licence de brevet explicite. Effet : 146 composants à
   alternative ; Apache-2.0 retenue partout où elle est offerte ; `memchr`, qui n'offre pas
   Apache-2.0 (Unlicense OR MIT), est sous MIT (ordre) ; `self_cell` 1.3.0 sous Apache-2.0, comme
   le demandait `OPEN_SOURCE_STRATEGY.md` § 5.2.
2. **Reproduction de tous les textes permissifs** fournis par un composant, y compris ceux des
   branches non retenues : les fichiers MIT portent souvent seuls la mention de droits d'auteur.
   Seuls les textes reconnus comme appartenant uniquement à une branche à copyleft écartée ne
   sont pas reproduits (un cas : `LICENSE-GPLv2` de `self_cell`).
3. **Dépendances citées.** Les composants utilisés à la compilation seulement (macros
   procédurales et dépendances qu'elles seules atteignent) sont cités à part, avec leurs textes,
   par prudence : ils ne sont pas liés, mais le code qu'ils engendrent l'est. Les dépendances des
   scripts de construction (`build-dependencies`) ne sont **pas** citées : elles s'exécutent sur
   la machine de construction, et les scripts qui les emploient n'en tirent ici que des options
   `cfg` (§ 4), si bien qu'aucun de leurs codes ne se retrouve dans le binaire ; leur liste dépend
   en outre du système de la machine de construction, ce qui rendrait les notices différentes
   d'une machine à l'autre. Le motif de prudence des macros (code engendré) ne s'applique pas tant
   qu'un script ne recopie pas de code ; à revoir si un script de construction se met à engendrer
   du code inclus (§ 11).
4. **Fichiers complémentaires** (`COMPLEMENTS`, l. 112) : licences des polices
   d'`epaint_default_fonts` (5 fichiers, dont `fonts/OFL.txt` gardé par prudence alors que la
   police OFL n'est pas compilée, § 6.2) et licence du module `spin` vendu par `tracing-core`
   (§ 6.4). Les textes complémentaires ne comptent que pour les licences de police dans le choix
   de branche : un texte MIT de police ne tient pas lieu de licence du code du composant.
5. **Périmètre des cibles et construction** : Windows x86_64 pour la CLI et l'émetteur ; les deux
   ABI de l'APK pour la bibliothèque Android ; chaque produit construit seul (§ 2.1).
6. **Langue des notices** : en-têtes, fiches et points d'attention en français, textes de licence
   dans leur langue d'origine (anglais). Au regard d'une publication internationale, le choix
   reste à confirmer (§ 12).
7. **Vérification sans dépendance à la machine** : `--verifier` ne fait qu'avertir quand seule la
   chaîne Rust diffère ; `--strict` pour l'exiger (§ 2.2).

---

## 6. Cas à examiner

### 6.1 Textes absents des archives (11 composants, plus deux partiels)

| Composant | Produits | Licence déclarée | Retenue |
|---|---|---|---|
| accesskit 0.25.2 | émetteur | MIT OR Apache-2.0 | Apache-2.0 ; voir aussi § 6.4 (code dérivé de Chromium) |
| ecolor, egui, egui-wgpu, egui-winit, emath, epaint 0.38.0 | émetteur | MIT OR Apache-2.0 | Apache-2.0 |
| profiling 1.0.18 | émetteur | MIT OR Apache-2.0 | Apache-2.0 |
| jni 0.22.4 | Android (lié) | MIT OR Apache-2.0 | Apache-2.0 |
| jni-macros 0.22.4, jni-sys-macros 0.4.1 | Android (compilation seulement) | MIT OR Apache-2.0 | Apache-2.0 |
| epaint_default_fonts 0.38.0 (partiel) | émetteur | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 | Apache-2.0 AND OFL-1.1 AND Ubuntu-font-1.0 ; textes des polices présents, texte de la part de code absent |

Le texte d'Apache-2.0 est générique et figure déjà dans chaque notice pour d'autres composants ;
ce qui manque est la mention des titulaires de droits, que seule la source amont donne
(probablement les fichiers de licence à la racine des dépôts amont d'egui, de jni-rs,
d'accesskit et de profiling : **NON VÉRIFIÉ**, réseau interdit dans ce lot). Les notices le
signalent par « TEXTE MANQUANT ».

Rapprochement avec `OPEN_SOURCE_STRATEGY.md` § 6, qui annonçait « 43 paquets » sans fichier de
licence (CALCUL refait dans ce lot avec la même règle de nom de fichier que l'outil, sur les 284
paquets du registre inscrits au `Cargo.lock`, tous présents dans le registre local) : on retrouve
exactement **43**. Ce sont les **12** composants des produits (les 11 du tableau, plus
`epaint_default_fonts`, dont les seuls fichiers de licence sont dans `fonts/`) et **31** paquets
hors produits : `block2` (0.5.1, 0.6.2), `dispatch`, `dispatch2`, `ndk`, `ndk-context`, `ndk-sys`,
`objc-sys`, `objc2` (0.5.3, 0.6.5), `objc2-encode`, 19 autres paquets `objc2-*` et `r-efi`. Les
deux comptes concordent donc paquet par paquet.

### 6.2 Licences de polices (émetteur)

`epaint_default_fonts` 0.38.0 est embarqué parce que `apps/desktop/Cargo.toml` l. 36 demande la
fonctionnalité `default_fonts` d'egui. Ce qui est **compilé** dépend d'une seconde
fonctionnalité, `monochrome_emoji_fonts`, propre à `epaint_default_fonts` (son `Cargo.toml`
dans le registre : `default = []`, `monochrome_emoji_fonts = []`) :

| Police (`fonts/`) | Ligne de `src/lib.rs` (registre) | Compilée dans l'émetteur | Licence | Texte reproduit |
|---|---|---|---|---|
| Hack-Regular.ttf | l. 20, sans condition | oui | MIT (Source Foundry Authors) et Bitstream Vera License (police dérivée de Bitstream Vera) ; la partie DejaVu est déclarée dans le domaine public | `fonts/Hack-Regular.txt` |
| Ubuntu-Light.ttf | l. 43, sans condition | oui | Ubuntu Font Licence 1.0 | `fonts/UFL.txt` |
| egui-icons.ttf | l. 67, sans condition | oui | sous-ensemble de cinq glyphes d'emoji-icon-font, MIT (`fonts/egui-icons.txt` l. 23 renvoie à la licence d'emoji-icon-font) | `fonts/egui-icons.txt`, `fonts/emoji-icon-font-mit-license.txt` |
| NotoEmoji-Regular.ttf | l. 33-34, `#[cfg(feature = "monochrome_emoji_fonts")]` | **non** | OFL-1.1 | `fonts/OFL.txt`, gardé par prudence |
| emoji-icon-font.ttf (complète) | l. 56-57, même condition | **non** | MIT | (même texte qu'egui-icons) |

Preuve de la non-activation (CALCUL) : `cargo tree -e normal,features ... -i
epaint_default_fonts@0.38.0` ne montre que `epaint_default_fonts feature "default"` ; l'outil le
relit à chaque exécution et l'écrit sur la fiche (« Compilation conditionnelle ») et en section 3
de la notice de l'émetteur. Aucune police sous OFL n'est donc compilée ; le texte OFL reste dans
la notice parce que la licence déclarée du composant (`... AND OFL-1.1 AND Ubuntu-font-1.0`) le
cite et que le coût est nul (choix de prudence, § 5 point 4).

Conditions propres aux polices, désormais signalées par l'outil (`CONDITIONS_POLICE`) :

- **Bitstream Vera License** (`fonts/Hack-Regular.txt` l. 5 et l. 15 à 31) : une version modifiée
  de la police doit être renommée sans les mots « Bitstream » ni « Vera » (l. 23) ; la police ne
  peut être vendue seule (l. 27) ; mentions de droits et de marque à joindre (l. 21).
  L'ancienne version de l'outil ne reconnaissait que « MIT » dans ce fichier et ne le signalait
  pas.
- **Ubuntu Font Licence 1.0** (`fonts/UFL.txt`) : règles de nommage d'une version modifiée
  (renommage, ou nom d'origine suivi de « derivative ») ; sans effet tant que les polices ne sont
  pas modifiées.
- **OFL-1.1** (`fonts/OFL.txt`) : sans objet tant que la police OFL n'est pas compilée.

Question juridique sur la portée exacte de ces conditions : **OUVERTE** (propriétaire).

### 6.3 Copyleft en alternative

`self_cell` 1.3.0 (émetteur, par `epaint`) : Apache-2.0 OR GPL-2.0-only ; Apache-2.0 retenue ;
`LICENSE-GPLv2` non reproduit (marqué « Non reproduit » sur la fiche). Aucun copyleft retenu dans
aucun produit. `r-efi` (LGPL en alternative) n'est dans aucun arbre produit.

### 6.4 Code tiers incorporé dans les sources des composants

Méthode, et sa limite. Deux recherches seulement :

1. par **nom de fichier** : tout fichier de l'archive dont le nom évoque une licence et qui n'est
   pas reproduit est signalé « à examiner » sur la fiche. C'est ainsi qu'ont été trouvés
   `src/spin/LICENSE` de `tracing-core` et le fichier `LICENSE` de `rfd` ;
2. par **en-tête de source** (ajouté dans cette version de l'outil) : les fichiers de code qui
   portent une mention « Copyright » datée ou un identifiant SPDX sont relevés dans
   `inventaire.json` (`sources_mentions_droits`). CALCUL : 42 composants sur 169, 579 fichiers en
   tout ; 41 composants et 576 fichiers pour l'émetteur, 8 et 107 pour la CLI, 5 et 28 pour
   Android ; les plus fournis sont `zerocopy-derive` (73), `libm` (69), `zerocopy` (69), `kurbo`
   (46), `vello_cpu` (44), `pin-project-lite` (41).

Ces fichiers **n'ont pas été examinés un à un**, sauf ceux-ci : `accesskit` (2 fichiers, ci-dessous),
et, d'après la relecture adverse de ce lot, `libm` (mentions de musl et de Sun couvertes par son
`LICENSE.txt` reproduit) et `dpi` (`src/libm.rs`, couvert par `LICENSE-LIBM-MIT` reproduit) ;
ces deux derniers points sont **NON VÉRIFIÉS** dans ce lot. La relecture des autres en-têtes est à
faire avant la publication (§ 11).

Cas relevés :

- `tracing-core` 0.1.36 (émetteur) : son `src/lib.rs` (l. 271 à 274 dans le registre) déclare
  `#[cfg(not(feature = "std"))] pub(crate) mod spin;`, version réduite de spin 0.5.2 sous licence
  MIT avec un autre titulaire (`src/spin/LICENSE`). Dans l'arbre de l'émetteur, `tracing-core`
  n'a aucune fonctionnalité activée (l'outil le relit à chaque exécution) : le module est donc
  compilé. Son texte est ajouté à la fiche (`T-58545fed1565`). Que le code de ce module survive à
  l'édition de liens n'a pas été vérifié (NOT RUN) ; la notice le cite par prudence. Ce point ne
  figurait pas dans `docs/SBOM.md`.
- `rfd` 0.18.0 (émetteur) : `src/backend/xdg_desktop_portal/window_identifier/LICENSE` est
  signalé « à examiner » par l'outil. Ce module n'est compilé que sur les systèmes de type Unix
  (`src/backend.rs` l. 21 et 22 dans le registre : `#[cfg(all(rfd_unixlike, ...))] mod
  xdg_desktop_portal;`) : hors du binaire Windows. Non reproduit.
- `accesskit` 0.25.2 (émetteur), trouvé par la recherche d'en-têtes : `src/lib.rs` l. 6 à 9
  annonce un code « Derived from Chromium's accessibility abstraction », « Copyright 2018 The
  Chromium Authors », sous une licence « BSD-style » contenue dans un fichier `LICENSE.chromium`
  **absent de l'archive** (qui ne contient aucun fichier de licence, § 6.1) ; `src/geometry.rs`
  l. 6 à 10 annonce un code dérivé de kurbo (« The kurbo Authors », Apache-2.0 ou MIT). Les deux
  remarques sont portées par la table `REMARQUES` et apparaissent comme points d'attention
  (« TEXTE MANQUANT » pour Chromium) dans les notices de l'émetteur et globale.

### 6.5 Notices Unicode

7 composants portent Unicode-3.0 : `unicode-ident`, `unicode-normalization`,
`unicode-properties`, `yoke`, `zerofrom` (liés à l'émetteur ; `unicode-normalization` lié aux
trois produits) et `yoke-derive`, `zerofrom-derive` (compilation seulement). Leurs textes
Unicode figurent dans les notices. Dans les notices de la CLI et d'Android, `unicode-ident`
apparaît avec le suffixe « (compilation seulement) », de même que `jni-macros` et
`jni-sys-macros` pour Android.

### 6.6 Limites de la reconnaissance des textes

- **Faux positifs MIT corrigés.** La première version reconnaissait MIT à la seule expression
  « permission is hereby granted, free of charge », qui ouvre aussi les textes Unicode, OFL,
  Ubuntu Font et Bitstream Vera. Dix textes étaient ainsi marqués MIT à tort : `LICENSE-UNICODE`
  d'`unicode-ident`, d'`unicode-normalization` et d'`unicode-properties` ; `LICENSE` de `yoke`,
  `yoke-derive`, `zerofrom` et `zerofrom-derive` ; `fonts/OFL.txt` et `fonts/UFL.txt`. Le risque
  latent était un composant « MIT OR Apache-2.0 » ne fournissant qu'un texte Unicode ou de police,
  jugé à tort pourvu de son texte MIT (pas d'alerte TEXTE MANQUANT, et MIT retenu par la règle
  (2)). La signature MIT exige désormais aussi « to deal in the Software without restriction »
  (l. 211 et 212). CALCUL après correction : seuls ces dix textes changent de familles reconnues
  (MIT retiré) et `fonts/Hack-Regular.txt` gagne Bitstream-Vera ; aucun choix de branche, aucune
  licence retenue et aucun compte ne changent ; aucun texte MIT réel n'a perdu sa reconnaissance.
- **Textes non reconnus** : `memchr` 2.8.3 `COPYING` (renvoi aux deux licences, dont les textes
  sont dans `LICENSE-MIT` et `UNLICENSE`), `typenum` 1.20.1 `LICENSE` (une ligne « MIT OR
  Apache-2.0 », textes dans `LICENSE-MIT` et `LICENSE-APACHE`) et `fonts/egui-icons.txt` (note
  de fabrication qui renvoie à la licence d'emoji-icon-font). Ils sont reproduits tels quels.
- La reconnaissance par expressions caractéristiques peut encore se tromper sur un texte remanié :
  elle n'altère jamais un texte, elle ne sert qu'au choix et au signalement.
- Pas d'analyse de la licence portée par chaque en-tête de source : seul le relevé du § 6.4.

---

## 7. Confrontation à `docs/SBOM.md` (CALCUL)

`docs/SBOM.md` est daté du 2026-12-02 (commit `830d937`). L'outil lit son annexe A (284 lignes
lues) et compare, par produit, l'ensemble des paquets externes de l'arbre normal (liés et
compilation seule) à la colonne « Présence » (`CLI`, `TX`, `FFI`) :

| Produit | Cible comparée | SBOM | Outil | Absents du SBOM | Absents de l'outil |
|---|---|---:|---:|---|---|
| CLI | x86_64-pc-windows-msvc | 52 | 52 | aucun | aucun |
| Émetteur | x86_64-pc-windows-msvc | 157 | 157 | aucun | aucun |
| Android | aarch64-linux-android | 52 | 52 | aucun | aucun |

Licences déclarées : aucune différence entre le champ `license` lu par l'outil et la colonne
« Licence » du SBOM, sur les 169 composants. Macros procédurales : le repérage « macro
(compilation) » du SBOM et celui de l'outil coïncident.

Écarts de périmètre et d'information :

1. le SBOM ne sépare pas les composants liés de ceux utilisés à la compilation seulement (seules
   les macros elles-mêmes sont annotées) : ses comptes 52 / 157 / 52 deviennent 43 + 9, 139 + 18
   et 43 + 9 ;
2. le SBOM ne traite que l'ABI arm64 de la bibliothèque Android ; l'APK livre aussi x86_64, dont
   l'arbre est identique (§ 4) ;
3. le SBOM ne signale pas les 11 composants sans fichier de licence (§ 6.1), ni le module `spin`
   de `tracing-core`, ni le code dérivé de Chromium et de kurbo dans `accesskit` (§ 6.4) ;
4. le SBOM laissait « fichier NOTICE éventuel à vérifier » pour `raptorq` : aucune des 169
   archives ne contient de fichier `NOTICE*` ;
5. le SBOM (§ 5) liste 109 artefacts Android résolus le 2026-12-02 par Gradle ; ce lot ne les a
   pas revérifiés (§ 8) ;
6. **le SBOM surévalue les polices embarquées** : son § 3 (ligne d'`epaint_default_fonts`, l. 81)
   range « Ubuntu-Light, Hack, Noto Emoji, emoji-icon-font, egui-icons » parmi les « Polices
   embarquées dans l'EXE », et son annexe B (l. 558) cite « polices OFL-1.1 / Ubuntu Font
   Licence ». Or Noto Emoji (seule police OFL) et emoji-icon-font complète ne sont pas compilées
   (§ 6.2) ; inversement, le SBOM ne mentionne pas la Bitstream Vera License de Hack.

L'outil range cette confrontation dans `inventaire.json` (`confrontation_sbom`, avec l'empreinte
du SBOM lu) ; une mise à jour du SBOM change donc l'inventaire, et `--verifier` le signale.
L'écart 6 vient d'une analyse des fonctionnalités que la confrontation automatique ne fait pas :
il n'est écrit que dans ce rapport.

---

## 8. Application Android : dépendances Java et Kotlin

Gradle n'a pas été lancé (consigne du lot). Ce que le dépôt déclare, relevé par l'outil
(`inventaire.json`, `android_gradle`) :

| Élément | Relevé | État |
|---|---|---|
| Catalogue `apps/android/gradle/libs.versions.toml` | 13 bibliothèques : 11 déclarées en `implementation` pour l'APK (`app/build.gradle.kts` l. 80 à 90), soit la nomenclature `androidx.compose:compose-bom` 2026.06.01 (alignement, aucun code) et 10 bibliothèques, dont 4 modules Compose dont la version est fixée par cette nomenclature ; `junit:junit` 4.13.2 en tests seulement (l. 91) ; `androidx.compose.ui:ui-tooling-preview` déclarée mais non utilisée | CALCUL |
| Greffons | `com.android.application` 9.5.3, `org.jetbrains.kotlin.plugin.compose` et `.serialization` 2.4.21 : construction seulement | CALCUL |
| Licences | seul le commentaire d'en-tête du catalogue les mentionne (« AGP, AndroidX, Compose : Apache-2.0 ; Kotlin, kotlinx : Apache-2.0 ; JUnit 4.13.2 : EPL-1.0 … ») ; reporté tel quel dans l'inventaire | déclaration du dépôt, **NON VÉRIFIÉE** |
| Gradle Wrapper | `gradle-9.9.3-bin.zip`, `distributionSha256Sum` présent ; `gradle-wrapper.jar` SHA-256 `621008af…cdaf8` (valeur complète dans l'inventaire) ; présent dans les sources, non embarqué dans l'APK | CALCUL |
| `gradle/verification-metadata.xml` | **absent** | CALCUL |
| Fichiers de verrouillage Gradle (`*.lockfile`) | **aucun** | CALCUL |
| Graphe résolu et licences des POM | **NOT RUN** | NOT RUN |

Couvert : la bibliothèque native `libvq_ffi.so` des deux ABI (notice `libvq_ffi-android`) et la
liste des dépendances **directes** déclarées. Non couvert : les dépendances transitives de l'APK
(109 artefacts selon `docs/SBOM.md` § 5.2, non revérifié) et leurs textes de licence.

Marche à suivre (à faire dans un lot qui peut lancer Gradle) :

1. `cd apps/android && ./gradlew -q --offline :app:dependencies --configuration
   releaseRuntimeClasspath` (commande de `docs/SBOM.md` § 1) pour la liste résolue ;
2. lire la balise `<licenses>` de chaque POM du cache Gradle, en remontant au POM parent quand
   elle manque (cas de `com.google.guava:listenablefuture` 1.0 selon le SBOM) ;
3. pour figer les entrées, envisager le verrouillage des dépendances (`--write-locks`) et les
   métadonnées de vérification (`--write-verification-metadata sha256`) : choix d'outillage non
   tranché dans ce lot ;
4. étendre l'outil d'un mode qui lit ces fichiers archivés (sans lancer Gradle) pour produire la
   notice de l'APK complet (bibliothèque native et artefacts Java et Kotlin), et l'exposer dans
   l'application (écran « À propos » ou fichier d'actifs : choix d'interface non tranché).

---

## 9. Éléments hors de portée de `cargo tree`

Chaque notice les cite dans sa section 6 :

| Élément | Produits | État |
|---|---|---|
| Bibliothèque standard Rust (std, core, alloc et leurs dépendances internes), rustc 1.100.1 | les trois | notices fournies par la chaîne : `share/doc/rust/COPYRIGHT-library.html` du sysroot, SHA-256 `626556344c12679d7cab2c1aa2ce80de01937b62c2c88c62f0650a469be18799`, 1 512 515 octets ; à joindre tel quel au paquet ; non reproduit (CALCUL pour l'empreinte) ; bibliothèque standard installée pour les trois cibles |
| Bibliothèques d'exécution de Microsoft Visual C++ (CRT) | CLI, émetteur | conditions de redistribution à vérifier (NOT RUN) ; l'EXE 0.1.0 importe `VCRUNTIME140.dll` selon `docs/SBOM.md` § 4 (NON VÉRIFIÉ pour 0.2.1) |
| Bibliothèques du NDK liées à la `.so` (libunwind de LLVM, objets de démarrage) | Android | à vérifier (NOT RUN) |
| Motifs ArUco `DICT_4X4_50` produits avec OpenCV 5.0.0, figés dans `crates/phy/src/aruco.rs` (l. 1 à 5) | les trois (par `vq-phy` : `apps/cli/Cargo.toml` l. 28, `apps/desktop/Cargo.toml` l. 29, `crates/ffi/Cargo.toml` l. 23) | licence Apache-2.0 selon l'éditeur pour OpenCV 4.5 et suivants, **NON VÉRIFIÉE** (`OPEN_SOURCE_STRATEGY.md` § 5.2) ; citée par prudence |
| Gradle Wrapper | sources seulement | cité dans la notice globale, pour la distribution des sources |

---

## 10. Essais de l'outil (TEST)

Exécutés sous Windows seulement, sur des copies des sorties dans un dossier temporaire du
système, hors du dépôt (supprimé ensuite). Aucun `Cargo.lock` n'a été touché : l'empreinte
`30e722ae…7e865e8` est identique avant et après chaque essai.

| Essai | Résultat attendu | Obtenu |
|---|---|---|
| Deux générations complètes (dossier archivé et dossier temporaire), puis `diff -r -q` | fichiers identiques | identiques |
| `--verifier` sur le dossier archivé | 0, « notices conformes » | 0 |
| `--verifier` sur une copie dont une notice a un octet ajouté | 1, écart sur ce fichier | 1 |
| `--verifier` sur une copie dont l'inventaire porte une autre empreinte de `Cargo.lock` | 1, écart « Cargo.lock » et écart sur l'inventaire | 1 |
| `--verifier` sur des sorties engendrées avec une autre chaîne (`--rustc python` : version et sysroot illisibles) | 0, cinq AVERTISSEMENTS « chaîne Rust », « notices conformes » | 0 |
| idem avec `--strict` | 1 | 1 |
| `--verifier` sur un dossier vide | 1, « inventaire archivé absent » | 1 |
| `--strict` sans `--verifier` | 2, refus de l'option | 2 |
| `--racine crates/fast/labreplay` (pas la racine du dépôt) | 2, cargo non lancé, rien d'écrit | 2 |
| `--cargo absent` | 2, rien d'écrit | 2 |
| `--cargo python` (chaque `cargo tree` échoue) | 0, notices marquées « ÉCHEC » et « liste PARTIELLE », message d'échec avec `<racine>` au lieu du chemin, aucun chemin absolu dans les sorties | conforme |
| `masquer` appelée sur un message contenant le chemin de `CARGO_HOME` (deux séparateurs, majuscules), le dossier personnel et la racine | trois noms symboliques | conforme |
| `lire_sbom` sur un SBOM sans « ## Annexe A » ; `lire_android` sans `app/build.gradle.kts` | exception `Erreur` (code 2 dans l'outil) | conforme |

Non essayé : un vrai changement de `Cargo.lock` (interdit dans ce lot ; simulé par l'empreinte
de l'inventaire) ; une cible qui échoue réellement hors ligne (aucune n'a échoué ; simulé par
`--cargo python`) ; une archive `.crate` absente ou altérée (aucune) ; Linux et macOS.

---

## 11. Ce qui reste à faire avant un binaire publié

1. **Textes manquants** (§ 6.1 et § 6.4) : reprendre à la source amont, à l'étiquette de la
   version, les fichiers de licence des 11 composants, de la part de code
   d'`epaint_default_fonts` et le `LICENSE.chromium` d'`accesskit`, puis les ajouter à l'outil
   (table du même type que `COMPLEMENTS`, avec la provenance) ; demande un accès réseau.
2. **En-têtes de sources** : relire les 579 fichiers relevés dans `sources_mentions_droits`
   (§ 6.4), en commençant par les composants liés, et porter les cas trouvés dans `REMARQUES` ou
   `COMPLEMENTS`.
3. **Construction des binaires publiés** : construire chaque produit seul, avec la commande écrite
   en tête de sa notice (CLI et émetteur : `cargo build --release --offline -p <paquet>` ; Android :
   `tools/build-android-libs.sh`), ou étendre l'outil pour qu'il reflète la construction réelle
   (plusieurs `-p`). Revoir l'exclusion des dépendances de construction si un script se met à
   engendrer du code inclus.
4. **Bibliothèque standard Rust** : joindre `COPYRIGHT-library.html` de la chaîne qui a construit
   le binaire, ou en extraire la partie utile ; vérifier les éléments du NDK et du CRT MSVC
   (§ 9).
5. **APK** : résoudre les artefacts Gradle et produire leurs notices (§ 8).
6. **OpenCV** : vérifier la licence des motifs ArUco à la source de l'éditeur (réseau).
7. **Emballage** : placer la notice de chaque produit dans son paquet (archive de l'EXE, actifs de
   l'APK et écran d'information) au moment de la publication ; aucun fichier n'est placé à la
   racine du dépôt ni dans `releases/` par ce lot.
8. **CI** : lancer `--verifier` à chaque modification du `Cargo.lock` et à chaque version
   (`OPEN_SOURCE_STRATEGY.md` § 6 : « généré en CI à chaque version ») ; pour `--strict`,
   épingler la chaîne Rust et installer les bibliothèques standard des trois cibles.
9. **Relecture humaine** des points d'attention de chaque notice (section 3), des conditions des
   licences de polices (§ 6.2) et des trois textes non reconnus (§ 6.6), avant la première
   publication.
10. Mettre à jour la ligne `IND-I5-12` du backlog, le point L18 et `docs/SBOM.md` (comptes liés et
    compilation seule, ABI x86_64, `tracing-core`, `accesskit`, polices réellement compilées et
    Bitstream Vera), hors du périmètre de ce lot.

## 12. Points ouverts

| Point | Nature | Qui |
|---|---|---|
| Portée des licences de polices (Ubuntu Font, Bitstream Vera) ; faut-il garder les polices par défaut d'egui | question juridique et choix de produit | **OUVERT**, propriétaire |
| Règle de choix des licences, citation des composants de compilation, exclusion des dépendances de construction, périmètre des cibles et construction paquet par paquet, avertissement seul sur la chaîne Rust | décidé le 2026-12-06 par délégation du propriétaire, révisable par lui | propriétaire (révision) |
| Langue des notices (en-têtes en français, textes de licence dans leur langue d'origine) au regard d'une publication internationale | choix éditorial lié à la publication | **OUVERT**, propriétaire ; l'état actuel (français) est appliqué en attendant |
| Plateformes de distribution de la CLI au-delà de Windows x86_64 | dépend des canaux de distribution (`DISTRIBUTION_PLAN.md`) | à fixer avec la publication ; l'outil n'a qu'à ajouter des cibles à `PRODUITS` |
| Outillage Gradle (verrous, métadonnées de vérification, extension de l'outil) | choix technique | à faire dans un lot qui peut lancer Gradle |
