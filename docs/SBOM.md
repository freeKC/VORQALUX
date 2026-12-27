# VORQALUX : Nomenclature logicielle (SBOM) et licences

Date : 2026-12-02. Dépôt au commit `830d937`. Ce document est un inventaire, pas un avis
juridique (DOSSIER §13 : « aucun avis juridique dans ce dossier »).
Corrections ponctuelles du 2026-12-06, datées sur place (§ 1, § 3, annexes A et B), d'après
`research/reports/NOTICES_TIERCES_rapport.md` § 6 et § 7 ; le reste de l'inventaire n'a pas été refait.
Correction du 2026-12-07, datée sur place (§ 2 et annexe B) : champ `license` des crates du projet.
Ajout du 2026-12-20, sur décision du propriétaire (§ 3, « RaptorQ : déclarations publiées à
l'IETF ») : inventaire des déclarations de brevets publiées à l'IETF sur RaptorQ ; un inventaire,
pas un avis.

## 1. Méthode (commandes exécutées)

| Étape | Commande (Git Bash, racine du dépôt, après `source tools/env.sh`) | Résultat |
|---|---|---|
| Inventaire Rust complet | `cargo metadata --format-version 1 --locked` | 284 paquets externes dans `Cargo.lock` (toutes plateformes confondues) + 10 crates du workspace. La première tentative en `--offline` a échoué (sources `js-sys` 0.3.105 et des crates `wasm-bindgen` 0.2.128 absentes du cache) ; la commande en ligne a téléchargé ces sources depuis crates.io (outil de développement, pas un produit). `--locked` : `Cargo.lock` inchangé. |
| Arbre de l'émetteur Windows | `cargo tree --locked -p vorqalux-desktop --target x86_64-pc-windows-msvc -e normal --prefix none --no-dedupe` | 157 paquets externes, dont 139 liés au binaire et 18 utilisés à la compilation seulement (précision du 2026-12-06 : `research/reports/NOTICES_TIERCES_rapport.md` § 7, point 1 ; commande corrigée le 2026-12-09 (MIG-1b) : le paquet de l'émetteur s'appelle `vorqalux-desktop`, `-p vorqalux-tx` désigne désormais la façade d'émission) |
| Arbre de la bibliothèque Android | `cargo tree --locked -p vq-ffi --target aarch64-linux-android -e normal --prefix none --no-dedupe` | 52 paquets externes, dont 43 liés et 9 utilisés à la compilation seulement (précision du 2026-12-06 : même rapport, § 7, point 1) |
| Arbre de la CLI | `cargo tree --locked -p vorqalux-lab --target x86_64-pc-windows-msvc -e normal --prefix none --no-dedupe` | 52 paquets externes, dont 43 liés et 9 utilisés à la compilation seulement (précision du 2026-12-06 : même rapport, § 7, point 1 ; commande corrigée le 2026-12-13, IND-I2-13 : le paquet de la CLI, relevé sous le nom `vorqalux`, s'appelle `vorqalux-lab`) |
| Paquets hors arbre normal | `cargo tree --locked --workspace --target all -e normal,build` comparé à l'inventaire | 16 paquets absents de tout arbre normal ou de build (dépendances de développement et dépendances qu'elles seules activent) |
| Fonctionnalités `windows` / `windows-sys` | `cargo tree --locked -p vorqalux-desktop --target x86_64-pc-windows-msvc -e features` | aucune fonctionnalité `Win32_Networking*` activée (commande corrigée le 2026-12-09, MIG-1b : avec `-p vorqalux-tx`, elle viserait la façade et serait vraie par vacuité) |
| Recherche d'API réseau dans les sources des dépendances | `grep -rlE "std::net::\|TcpStream\|TcpListener\|UdpSocket\|tokio::net\|mio::net\|WSAStartup\|\bsocket\(\|getaddrinfo\|reqwest\|hyper::\|ureq"` sur les sources du registre de chaque paquet des trois arbres produits | voir §4 |
| Importations de l'EXE livré | `llvm-objdump -p releases/tx-windows/0.1.0/vorqalux-tx.exe` (NDK 29) | 23 DLL importées, aucune DLL réseau (§4) |
| Importations de la `.so` arm64 | `llvm-objdump -T crates/ffi/jniLibs/arm64-v8a/libvq_ffi.so`, filtre `socket\|connect\|bind\|listen\|accept\|getaddrinfo\|send\|recv` sur les symboles `*UND*` | aucune correspondance |
| Arbre Android | `./gradlew -q --offline :app:dependencies --configuration releaseRuntimeClasspath` (dans `apps/android`) | 109 artefacts Maven résolus (versions après arbitrage Gradle) |
| Licences Android | balises `<licenses>` des POM du cache Gradle (`D:\dev\VORQALUX\.toolchain\gradle\caches\modules-2`) | 108 Apache-2.0 déclarés ; 1 POM sans balise (licence du parent) |
| Références réseau dans le bytecode Android | `unzip -p` de chaque JAR / `classes.jar` d'AAR (74 archives) et recherche de `java/net/Socket…`, `java/net/URL…`, `javax/net/…`, `android/net/ConnectivityManager`, `okhttp3` ; les comptes portent sur des **préfixes** de noms de classes (`grep -ao`), pas sur une classe exacte : le détail par classe est donné au §4 quand il diffère | 3 artefacts concernés (§4) |

Aucun binaire produit n'a été exécuté pour établir ce document.

## 2. Crates du workspace

| Crate | Chemin | Licence déclarée | Dépendances directes externes (version épinglée par `Cargo.lock`) |
|---|---|---|---|
| vq-wire | `crates/wire` | **NON DÉCLARÉE** | sha2 0.11.0, thiserror 2.0.21, unicode-normalization 0.1.26 ; dev : serde_json 1.0.154, reed-solomon 0.2.1 |
| vq-content | `crates/content` | **NON DÉCLARÉE** | sha2 0.11.0, thiserror 2.0.21, fastcdc 5.0.0 ; dev : serde_json 1.0.154 |
| vq-fountain | `crates/fountain` | **NON DÉCLARÉE** | raptorq 2.0.2 (sans fonctionnalités par défaut, `std`), thiserror 2.0.21 (déclarée `"2.0.12"`, non exacte : voir Annexe B) |
| vq-sched | `crates/sched` | **NON DÉCLARÉE** | sha2 0.11.0, thiserror 2.0.21 |
| vq-phy | `crates/phy` | **NON DÉCLARÉE** | thiserror 2.0.21, png 0.18.1, rayon 1.12.0 ; dev : serde_json, sha2 |
| vq-sim | `crates/sim` | **NON DÉCLARÉE** | serde 1.0.229, serde_json 1.0.154, rand_core 0.10.1, rand_chacha 0.10.0, png 0.18.1, rayon 1.12.0, thiserror 2.0.21 |
| vq-rx | `crates/rx` | **NON DÉCLARÉE** | sha2 0.11.0, thiserror 2.0.21, serde 1.0.229, serde_json 1.0.154 ; dev : tempfile 3.27.0 |
| vq-ffi | `crates/ffi` | **NON DÉCLARÉE** | jni 0.22.4 (sans fonctionnalités par défaut), serde 1.0.229, serde_json 1.0.154, thiserror 2.0.21, rayon 1.12.0, sha2 0.11.0, libc 0.2.191 (cibles Unix) ; dev : tempfile 3.27.0, png 0.18.1 |
| vorqalux (CLI) | `apps/cli` | **NON DÉCLARÉE** | clap 4.5.42 (sans couleur ni détection de terminal), serde 1.0.229, serde_json 1.0.154, sha2 0.11.0, thiserror 2.0.21, png 0.18.1 |
| vorqalux-tx | `apps/desktop` | **NON DÉCLARÉE** | egui / egui-winit / egui-wgpu 0.38.0, wgpu 30.0.2 (`dx12`, `wgsl`, `std`, `parking_lot`), winit 0.30.13, rfd 0.18.0 (sans fonctionnalités par défaut), pollster 0.4.0, log 0.4.35, thiserror 2.0.21, serde 1.0.229, serde_json 1.0.154, png 0.18.1, clap 4.5.42, windows-sys 0.61.2 (Windows) |

Signalement : **aucune crate du workspace ne déclare de licence** (`license` absent des
`Cargo.toml`, `cargo metadata` renvoie `null`). La licence du projet VORQALUX est donc inconnue
de l'outillage ; à décider par le porteur avant toute distribution.
**Corrigé le 2026-12-07** : la licence du projet est Apache-2.0 (DEC-06, décision du 2026-12-06,
`docs/product/OPEN_SOURCE_STRATEGY.md`). Le champ `license = "Apache-2.0"` est déclaré dans les
`Cargo.toml` des 12 paquets du workspace racine (les 10 crates du tableau ci-dessus, plus `vq-softfec`
et `vq-fast`, absentes de ce tableau), des 3 paquets du laboratoire (`research/lab/`) et des 5 paquets hors
workspace (`crates/fast/devbench`, `crates/fast/labreplay`, `crates/softfec/labref`,
`crates/sim/examples/fragments_study`, `crates/sim/examples/prediction`), soit 20 `Cargo.toml`,
à l'identique de l'arbre public. La colonne « Licence déclarée » du tableau garde l'état du
2026-12-02 ; `cargo metadata` n'a pas été relancé.

## 3. Licences des dépendances Rust (284 paquets externes de `Cargo.lock`)

Répartition des expressions de licence (champ `license` de `cargo metadata`) :

| Nombre | Expression |
|---:|---|
| 154 | MIT OR Apache-2.0 |
| 48 | MIT |
| 28 | Apache-2.0 OR MIT |
| 8 | MIT/Apache-2.0 |
| 8 | Zlib OR Apache-2.0 OR MIT |
| 4 | Apache-2.0 |
| 4 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| 4 | Unicode-3.0 |
| 3 | MIT OR Apache-2.0 OR Zlib |
| 3 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| 2 | Zlib |
| 2 | Unlicense OR MIT |
| 2 | MIT OR Zlib OR Apache-2.0 |
| 2 | BSD-3-Clause OR MIT OR Apache-2.0 |
| 2 | Apache-2.0/MIT |
| 2 | Unlicense/MIT |
| 2 | BSD-2-Clause OR Apache-2.0 OR MIT |
| 1 | 0BSD OR MIT OR Apache-2.0 |
| 1 | Apache-2.0 AND MIT |
| 1 | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 |
| 1 | ISC |
| 1 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| 1 | Apache-2.0 OR GPL-2.0-only |

Aucune dépendance Rust sans licence déclarée ; aucune licence inconnue.

### Licences à signaler

| Paquet | Version | Licence | Présence | Commentaire |
|---|---|---|---|---|
| self_cell | 1.3.0 | Apache-2.0 **OR GPL-2.0-only** | émetteur Windows (via `epaint` ← egui) | Double licence au choix : la branche Apache-2.0 permet d'éviter GPL-2.0. Le choix doit être consigné dans les notices de distribution. |
| epaint_default_fonts | 0.38.0 | (MIT OR Apache-2.0) AND **OFL-1.1** AND **Ubuntu-font-1.0** | émetteur Windows (fonctionnalité `default_fonts` d'egui demandée explicitement par `apps/desktop/Cargo.toml`) | **Corrigé le 2026-12-06** (`research/reports/NOTICES_TIERCES_rapport.md` § 6.2 et § 7, point 6) : la fonctionnalité `monochrome_emoji_fonts` n'est pas activée, donc seules trois polices sont compilées dans l'EXE : Hack-Regular (MIT et **Bitstream Vera License**, `fonts/Hack-Regular.txt`), Ubuntu-Light (Ubuntu Font Licence 1.0, `fonts/UFL.txt`) et egui-icons (sous-ensemble de cinq glyphes d'emoji-icon-font, MIT, `fonts/egui-icons.txt` et `fonts/emoji-icon-font-mit-license.txt`). Noto Emoji (seule police sous OFL-1.1) et emoji-icon-font complète ne sont **pas** compilées ; `fonts/OFL.txt` reste joint par prudence, OFL-1.1 figurant dans la licence déclarée. La version du 2026-12-02 rangeait à tort les cinq polices parmi les « polices embarquées dans l'EXE » et omettait la Bitstream Vera License de Hack. Licences de polices non purement « logiciel permissif » : obligation de joindre les textes de licence ; la Bitstream Vera License impose de renommer une version modifiée sans « Bitstream » ni « Vera » et interdit la vente de la police seule ; la licence Ubuntu Font restreint la redistribution de versions modifiées sous le même nom. Notices engendrées par `tools/third_party_notices.py` (`research/reports/data/notices_tierces/`). |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR **LGPL-2.1-or-later** | aucune (cible UEFI seulement, hors des trois arbres produits) | Choix permissif disponible ; non compilé pour Windows x86_64 ni Android. |
| yoke, yoke-derive, zerofrom, zerofrom-derive | 0.8.4 / 0.1.8 | Unicode-3.0 | émetteur Windows | Licence permissive avec obligation de notice. |
| unicode-ident, unicode-normalization, unicode-properties | 1.0.27 / 0.1.26 / 0.1.5 | (MIT OR Apache-2.0) AND Unicode-3.0 | unicode-normalization : les trois produits (via `vq-wire`) ; unicode-properties : émetteur seul ; unicode-ident : lié à l'émetteur seul (via `naga`, fonctionnalité `wgsl-in`, lexer WGSL), utilisé seulement à la compilation (`proc-macro2`/`syn`) pour la bibliothèque Android et la CLI (`cargo tree --locked -p <produit> -e normal -i unicode-ident --depth 1`) | Notice Unicode requise pour les paquets liés : unicode-normalization (trois produits), unicode-properties et unicode-ident (émetteur). |
| libloading | 0.8.9 | ISC | émetteur Windows (via `wgpu-hal`, chargement dynamique des DLL Direct3D) | Permissive. |
| raptorq | 2.0.2 | Apache-2.0 | les trois produits | Permissive ; obligation de notice (fichier NOTICE éventuel à vérifier dans la crate). Déclarations de brevets publiées à l'IETF sur RaptorQ (RFC 6330) : inventaire factuel ci-dessous, « RaptorQ : déclarations publiées à l'IETF » (ajout du 2026-12-20 ; aucun avis, DOSSIER §13). |
| reed-solomon | 0.2.1 | MIT | aucune (dépendance de développement, ADR 0002) | - |

Aucune dépendance sous licence à copyleft fort **obligatoire** dans les binaires livrés : chaque
expression contenant GPL ou LGPL offre une alternative permissive (opérateur `OR`).

### Application de bureau sous Linux (ajout du 2026-12-24, IND-I2-41)

L'application se construit sous Linux ; paquets : section « Paquets Linux » plus bas. Trois fonctionnalités
sont activées pour cette seule cible (`apps/desktop/Cargo.toml`) : `vulkan` de `wgpu`, `x11` de
`winit`, `xdg-portal` de `rfd`. Elles font entrer 13 paquets dans `Cargo.lock`. Licence de chacun
lue avant l'ajout, dans le `Cargo.toml` de son archive du registre et dans ses fichiers de licence
quand il en a :

| Paquet | Version | Licence déclarée | Fichiers de licence dans l'archive | Où il est compilé |
|---|---|---|---|---|
| ash | 0.38.0+1.3.281 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | Linux, lié (`wgpu`, Vulkan) |
| spirv | 0.4.0+sdk-1.4.341.0 | Apache-2.0 | aucun | Linux, lié (`wgpu`, Vulkan) |
| x11-dl | 2.21.0 | MIT | `LICENSE-MIT` | Linux, lié (`winit`) |
| x11rb | 0.13.2 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | Linux, lié (`winit`) |
| x11rb-protocol | 0.13.2 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | Linux, lié (`winit`) |
| as-raw-xcb-connection | 1.0.1 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | Linux, lié (`winit`) |
| gethostname | 1.1.0 | Apache-2.0 | `LICENSE` | Linux, lié (`x11rb`) |
| pollster | 1.0.3 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | Linux, lié (`rfd`) ; la 0.4.0 de l'application reste |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | Linux, script de construction de `x11-dl` seulement |
| android_system_properties | 0.1.7 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | nulle part (cible Android de `wgpu`, que l'APK n'emploie pas) |
| objc2-metal | 0.3.2 | Zlib OR Apache-2.0 OR MIT | aucun | macOS, lié (section suivante) |
| objc2-quartz-core | 0.3.2 | Zlib OR Apache-2.0 OR MIT | aucun | macOS, lié (section suivante) |
| raw-window-metal | 1.1.0 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | macOS, lié (section suivante) |

- Aucun copyleft. Aucune crate de plus dans l'arbre normal de Windows (`cargo tree --target
  x86_64-pc-windows-msvc -p vorqalux-desktop -e normal` identique avant et après).
- Quatorze autres crates, déjà dans `Cargo.lock`, sont dans l'arbre normal de Linux et pas dans
  celui de Windows (`calloop`, `dlib`, `libc`, `linux-raw-sys` 0.4.15 et 0.12.1, `percent-encoding`,
  `polling`, `rustix` 0.38.44 et 1.1.6, `slab`, `thiserror` et `thiserror-impl` 1.0.69,
  `xkbcommon-dl`, `xkeysym`) : MIT, Apache-2.0, Zlib ou alternatives entre elles.
- `x11rb` contient de quoi ouvrir une connexion TCP vers un serveur X11 (`RustConnection`) ; `winit`
  ne s'en sert pas, il lui passe la connexion de `libX11`. `libX11` et D-Bus emploient des sockets
  locaux, sauf serveur distant désigné par l'utilisateur (`DISPLAY=hôte:0`). La conclusion du § 4 sur
  l'absence de socket ne vaut donc pas telle quelle sous Linux : voir « Paquets Linux ».
- `x11rb` porte dans son module `cursor` des mentions de droits propres (Michael Stapelberg, Keith
  Packard) ; ce module n'est pas compilé (fonctionnalité `cursor` non activée). Son exemple
  `examples/record.rs` se dit tiré d'un code sous GPLv3 ; un exemple n'est jamais compilé dans une
  dépendance, rien n'en est lié.
- `rfd` 0.18.0 (MIT) contient un module d'un autre titulaire, compilé sous Linux seulement :
  `src/backend/xdg_desktop_portal/window_identifier/`, MIT, « Copyright (c) 2020 Bilal Elmoussaoui »,
  avec son propre fichier `LICENSE`. Ce texte est reproduit dans la notice de Linux ; celle de Windows
  le signale sans le reproduire, le module n'y étant pas compilé.
- `xkbcommon-dl` 0.4.2 (MIT), déjà tirée par `winit`, est aussi une dépendance directe pour cette
  cible : dire quelle bibliothèque du clavier manque au lieu de paniquer.
- Texte de licence de `spirv`, absent de son archive : repris le 2026-12-26 au dépôt d'origine
  (`github.com/gfx-rs/rspirv`, fichier `LICENSE`, commit `8afc3d0ac8e1`, celui que l'archive dit être le
  sien) dans `tools/licences_amont/`, et reproduit dans la notice de Linux. L'outil contrôle l'empreinte
  du fichier et le commit de l'archive.
- `accesskit` 0.25.2 (Linux, Windows et macOS), dont l'archive n'a aucun fichier de licence : ses trois
  textes ont été repris de même le 2026-12-26 (`github.com/AccessKit/accesskit`, commit `f3026222559c`) :
  Apache-2.0, MIT, et la licence BSD à trois clauses (`LICENSE.chromium`) du code dérivé de Chromium,
  dont une distribution binaire doit reproduire la mention. **La notice de l'application Windows 0.3.3,
  déjà publiée, n'a pas ce texte : à réparer à la prochaine version Windows** (il suffit de régénérer
  les notices, ce que fait `tools/build-windows-setup.sh`). Elle ne joint pas non plus
  `COPYRIGHT-library.html`, que sa propre notice dit à joindre : à ajouter à l'installateur en même temps.
- Huit composants (sept de la famille `egui`, et `profiling`) gardent un point « TEXTE MANQUANT » : leur
  archive n'a pas le texte d'Apache-2.0, reproduit dans la même notice pour d'autres composants. La
  fabrication des paquets Linux s'arrête sur tout autre texte manquant.
- Notices : `THIRD_PARTY_NOTICES_vorqalux-linux.txt` (`tools/third_party_notices.py`), à part de
  celles de Windows. L'annexe A garde son relevé du 2026-12-02.

Décodage MJPEG de la capture (ajout du 2026-12-24, IND-I2-43) : deux paquets de plus dans
`Cargo.lock`, pour `apps/webcam-rx` et l'application sous Linux seulement. Licences lues dans le
`Cargo.toml` et les fichiers de licence des archives du registre, sources parcourues :

| Paquet | Version | Licence déclarée | Fichiers de licence dans l'archive | Où il est compilé |
|---|---|---|---|---|
| zune-jpeg | 0.5.17 | MIT OR Apache-2.0 OR Zlib | `LICENSE-APACHE`, `LICENSE-MIT`, `LICENSE-ZLIB` | Linux, lié (`apps/webcam-rx`) |
| zune-core | 0.5.5 | MIT OR Apache-2.0 OR Zlib | `LICENSE-APACHE`, `LICENSE-MIT`, `LICENSE-ZLIB` | Linux, lié (`zune-jpeg`) |

- Aucun copyleft, aucune source C, aucun script de construction, aucune autre dépendance, aucun accès
  réseau ni fichier dans le code compilé.
- Les arbres de Windows, de macOS et de `wasm32` sont identiques avant et après (`cargo tree`, cinq
  relevés par cible et par paquet).
- Fonctions par défaut retirées (`x86`, `neon`, `std`) : `zune-jpeg` 0.5.17 porte alors
  `forbid(unsafe_code)` et n'a aucun code non sûr. `zune-core` 0.5.5 ne porte pas cette interdiction,
  mais n'a aucun code non sûr non plus. Vérifié en les compilant comme sources locales avec
  l'interdiction imposée ; à refaire à chaque changement de version, car cargo ne la fait pas respecter
  pour une crate du registre.
- `zune-jpeg` dit dans ses commentaires (`src/bitstream.rs`) reprendre des techniques de
  `libjpeg-turbo` et de `stb_image.h` ; son archive ne porte pas de mention de droits à leur nom.
  Constat, pas un avis.

### Paquets Linux (ajout du 2026-12-26, IND-I2-45)

`vorqalux_<version>_amd64.deb` et `vorqalux-<version>-linux-x86_64.tar.gz`, fabriqués par
`tools/build-linux-packages.sh`. Aucune crate de plus, `Cargo.lock` inchangé.

- Joints aux deux paquets : `THIRD_PARTY_NOTICES.txt` (régénéré sur la machine qui construit), les
  notices de la bibliothèque standard de Rust (`COPYRIGHT-library.html` de la chaîne qui
  construit, tel quel et sous ce nom, celui que cite la notice) et `NOTICE.txt`. Licence du projet : `LICENSE.txt` dans
  l'archive ; `copyright` dans le `.deb`, qui renvoie au texte présent sur tout système Debian.
- Aucune bibliothèque du système n'est jointe. Liées (relevé `objdump`) : glibc 2.30 ou plus récente et
  `libgcc_s`. Chargées à l'exécution, déclarées par le `.deb` : `libvulkan1`, `libx11-6`, `libx11-xcb1`,
  `libxcursor1`, `libxi6`, `libxcb1`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libdbus-1-3` (portail du
  bureau, par `rfd`). `libwayland-client` n'est pas chargée par l'application : le pilote Vulkan de Mesa
  la demande pour lui-même. `librenderdoc.so`, outil de mise au point, est cherchée par `wgpu` et ne sert
  que si elle est là : non déclarée.
- Recommandés, jamais joints : pilote Vulkan, `wl-clipboard`, `xclip` ou `xsel`, `xdg-utils`,
  `xdg-desktop-portal`.
- Sockets : aucun dans nos sources (T06). `libX11`, `libxcb` et `libdbus-1` ouvrent ceux du bureau, comme
  dit plus haut.

### Application de bureau sous macOS (ajout du 2026-12-24, IND-I2-46)

L'application se construit sous macOS (`x86_64-apple-darwin`, et `aarch64-apple-darwin` depuis le
2026-12-26, IND-I2-48). Aucun binaire macOS n'est distribué avant la release `macos-v0.3.4`, la première,
signée Developer ID et notarisée. Une fonctionnalité est activée pour ce seul système
(`apps/desktop/Cargo.toml`) : `metal` de `wgpu`. Elle fait entrer trois paquets dans `Cargo.lock` et compiler trois autres qui y étaient
déjà. Licences lues dans le `Cargo.toml` de chaque archive du registre et dans ses fichiers :

| Paquet | Version | Licence déclarée | Fichiers de licence dans l'archive | Où il est compilé |
|---|---|---|---|---|
| wgpu-core-deps-apple | 30.0.2 | MIT OR Apache-2.0 | `LICENSE.APACHE`, `LICENSE.MIT` | macOS, lié ; nouveau |
| objc2-core-graphics | 0.3.2 | Zlib OR Apache-2.0 OR MIT | aucun | macOS, lié ; nouveau |
| objc2-io-surface | 0.3.2 | Zlib OR Apache-2.0 OR MIT | aucun | nulle part (fonctionnalité non activée) ; nouveau |
| objc2-metal, objc2-quartz-core | 0.3.2 | Zlib OR Apache-2.0 OR MIT | aucun | macOS, liés ; entrés avec Linux |
| raw-window-metal | 1.1.0 | MIT OR Apache-2.0 | `LICENSE-APACHE`, `LICENSE-MIT` | macOS, lié ; entré avec Linux |

- Aucun copyleft. Aucune crate de plus dans les arbres de Windows et de Linux (`cargo tree`, cinq
  relevés par cible, identiques avant et après).
- `libloading` 0.8.9 (ISC, fichier `LICENSE`), déjà liée sous Windows et sous Linux, l'est aussi ici.
- `objc2` 0.6.5, `objc2-foundation` (MIT) et `objc2-app-kit` 0.3.2 (Zlib OR Apache-2.0 OR MIT), déjà
  tirées par `rfd` et `wgpu`, sont aussi des dépendances directes pour cette cible : presse-papiers et
  écran maintenu allumé (`src/macos.rs`). Aucune crate nouvelle.
- `rfd` lie le cadre `UniformTypeIdentifiers`, absent avant macOS 11 : l'application le lie
  faiblement (`apps/desktop/build.rs`).
- Dix composants liés sous la seule licence MIT n'ont aucun texte de licence dans leur archive. Repris
  chez l'auteur le 2026-12-26 (IND-I2-48), au commit que chaque archive déclare, dans
  `tools/licences_amont/` et la table `TEXTES_AMONT` de `tools/third_party_notices.py` :
  - `block2` 0.5.1, `objc-sys` 0.3.5, `objc2` 0.5.3, `objc2-app-kit` 0.2.2, `objc2-foundation` 0.2.2 :
    texte MIT entier au dépôt (`LICENSE.txt`, « Copyright (c) Steven Sheldon ») ;
  - `block2` 0.6.2, `objc2` 0.6.5, `objc2-encode` 4.1.0, `objc2-foundation` 0.3.2 : à ces commits, le
    dépôt n'a plus qu'un `LICENSE.md`, qui déclare MIT sans en donner le texte et s'interroge sur la
    licence des SDK d'Apple. Il est reproduit tel quel, avec le `LICENSE.txt` que le même dépôt portait
    jusqu'au 2025-01-22 ;
  - `dispatch` 0.2.0 : ni l'archive ni le dépôt d'origine (à ce commit et en tête) ne portent de fichier de
    licence ; son ticket 18, qui le demande, est fermé. Le texte joint est celui de la licence déclarée
    (MIT), avec la ligne de droits de son auteur (« Copyright (c) Steven Sheldon »), repris d'un autre
    projet du même auteur, `rust-objc`. Accepté le 2026-12-26.
- Notices : `THIRD_PARTY_NOTICES_vorqalux-macos.txt`, à part des autres, pour les deux cibles
  (`x86_64-apple-darwin` et `aarch64-apple-darwin`, mêmes composants) ; copiées dans `VORQALUX.app` par
  `tools/build-macos-app.sh`. Restent signalés « TEXTE MANQUANT » des composants à licence au choix
  retenus sous Apache-2.0 : ceux des notices de Windows, plus `dispatch2` et six crates `objc2-*`
  0.3.2 (`app-kit`, `core-foundation`, `core-graphics`, `metal`, `quartz-core`,
  `uniform-type-identifiers`). Le texte d'Apache-2.0 figure dans le même fichier par d'autres composants.
- Bibliothèque standard de Rust, liée à tout binaire Rust : ses notices (`COPYRIGHT-library.html` de la
  chaîne qui construit) sont jointes à `VORQALUX.app`. L'application Windows 0.3.3 publiée ne les joint
  pas, alors que ses avis disent de le faire : à réparer à la prochaine version Windows.

### RaptorQ : déclarations publiées à l'IETF (inventaire, pas un avis)

Ajout du 2026-12-20, sur décision du propriétaire. **Cette section est un inventaire de ce que
disent des pages publiques de l'IETF, pas un avis juridique.** Elle ne lit pas la portée des
déclarations et n'en tire aucune conclusion, ni pour VORQALUX ni pour ceux qui l'embarquent. La
question de fond relève du propriétaire et, s'il le décide, d'un conseil ; elle reste ouverte.

Composant concerné : `raptorq` 2.0.2 (Apache-2.0), dépendance de `vq-fountain` (§ 2 ; paramètres
d'emploi décrits dans `crates/fountain/Cargo.toml` : T=256, Z=1, N=1, Al=4, SBN=0), lui-même
dépendance de `vq-sched` (émission) et de `vq-rx` (réception) : il est compilé dans l'émission et
dans la réception. L'avis du module de l'émetteur Web (`vorqalux-sender-notice.txt`) le liste.

Autre source reprise dans le dépôt, ajoutée le 2026-12-22 (un fait, pas un avis) :
`crates/rx/tests/petits_contenus/tables.json`, fichier d'essai, contient des nombres extraits du texte
de la RFC 6330 (tables 1, 2, V0 à V3 et OCT_EXP) ; les mêmes nombres figurent dans `raptorq` 2.0.2.
Origine exacte et avis de droits de la RFC : `LICENCE_TABLES.txt`, même dossier. Le propriétaire a
décidé le 2026-12-23 de garder ces fichiers dans le dépôt public ; ce n'est pas un avis juridique.

Source : les pages `https://datatracker.ietf.org/ipr/<numéro>/`, lues le 2026-12-20 vers 09 h 33
UTC, sans compte. Chaque page montre côte à côte la déclaration qu'elle met à jour (« Previous »)
et elle-même (« This ») ; ce qui suit vient de la colonne « This ». Les noms et coordonnées des
personnes qui figurent sur les pages ne sont pas repris. La page de recherche par RFC
(`https://datatracker.ietf.org/ipr/search/?submit=rfc&rfc=6330`) a refusé la lecture ce jour-là
(HTTP 403) : le nombre total de déclarations qu'elle donne n'est pas relevé ici. Les six
déclarations ci-dessous forment une chaîne : chacune dit mettre à jour la précédente.

| N° | Déposée le (« Submitted ») | Déposant (« Holder legal name ») | Document visé | Met à jour | Demande de brevet non publiée en instance (« Has patent pending ») | Option de licence choisie |
|---|---|---|---|---|---|---|
| 2554 | March 19, 2015 | QUALCOMM Incorporated | RFC 6330 (« RaptorQ Forward Error Correction Scheme for Object Delivery ») | n° 1958 | No | « See Text Below for Licensing Declaration » |
| 1958 | February 6, 2013 | QUALCOMM Incorporated | RFC 6330 | n° 1553 | No | « See Text Below for Licensing Declaration » |
| 1553 | May 11, 2011 | QUALCOMM Incorporated | `draft-ietf-rmt-bb-fec-raptorq`, révision 06 | n° 1511 | Yes | « See Text Below for Licensing Declaration » |
| 1511 | March 8, 2011 | QUALCOMM Incorporated | `draft-ietf-rmt-bb-fec-raptorq`, révision 05 | n° 1292 | Yes | « See Text Below for Licensing Declaration » |
| 1292 | March 18, 2010 | QUALCOMM Incorporated | `draft-ietf-rmt-bb-fec-raptorq`, révision 02 | n° 1188 | Yes | « See Text Below for Licensing Declaration » |
| 1188 | September 8, 2009 | QUALCOMM Incorporated | `draft-luby-rmt-bb-fec-raptorg-object`, révision 00 (« RaptorG Forward Error Correction Scheme for Object Delivery ») | aucune | Yes | « Reasonable and Non-Discriminatory License to All Implementers with Possible Royalty/Fee » |

Chaque page porte la même note (« Other Notes ») : « Qualcomm Incorporated has acquired Digital
Fountain and all owned IPR. » Toutes disent avoir été déposées « under the rules in RFC 3979 as
updated by RFC 4879 ».

Brevets et demandes listés (section V des pages) : 2554 : « US20110299629 », « Date: 08/18/2010 » ;
1958 : « US7,139,960; US7,451,377; US20090158114; EP1665539 », « Date: 11/21/06; 11/11/08; 6/18/09;
6/7/06 » ; 1553 et 1511 : un renvoi au fichier
`http://www.ietf.org/ietf-ftp/IPR/qualcom-ipr-draft-ietf-rmt-bb-fec-raptorq-05-section-va.txt`
(non ouvert ici) et des notes qui énumèrent des brevets et demandes américains et leurs familles
étrangères ; 1292 et 1188 : des listes de brevets et demandes américains, écrites sur la page, non
reprises ici.

Termes de licence de la plus récente (2554), cités tels quels :

> If the technology in RFC6330 “RaptorQ Forward Error Correction Scheme for Object Delivery” is
> included in a standards track or experimental document adopted by the IETF, and any claim of any
> patent issued from the above mentioned patents, patent applications or corresponding patents and
> patent applications is required for the implementation of any device that (a) fully implements
> such adopted standards track or experimental document; and (b) implements a wireless wide-area
> standard (for example, a UMTS-compatible handset or Infrastructure equipment), Qualcomm will
> offer licenses to such claim as part of its established licensing terms and conditions for such
> devices, without charging any additional incremental royalty rate above Qualcomm's standard
> royalty rate for use of its patents in such devices implementing such wireless wide-area
> standard.
>
> If the technology in RFC6330 “RaptorQ Forward Error Correction Scheme for Object Delivery” is
> included in a standards track or experimental document adopted by the IETF, and any claim of any
> patent issued from the above mentioned patents, patent applications or corresponding patents and
> patent applications is required for the implementation of any device that (a) fully implements
> such adopted standards track or experimental document; and (b) does not implement any wireless
> wide-area standard, Qualcomm will not assert any such claim against any party for making, using,
> selling, importing or offering for sale such device but solely with respect to the
> implementation of such adopted standards track or experimental document, provided, however that
> Qualcomm retains the right to assert its patent(s) issued on the above mentioned application or
> corresponding patent applications (including the right to claim past royalties) against any
> party that asserts a patent it owns or controls (either directly or indirectly) against any
> products of Qualcomm or any products of any of Qualcomm's Affiliates either alone or in
> combination with other products; and Qualcomm retains the right to assert its patents or
> application(s) against any product or portion thereof that does not fully implement the IETF
> standards track or experimental document.

Les autres textes, comparés mot à mot à celui-ci :

- 1958 : identique, mot pour mot.
- 1553 : « RFC6330 “RaptorQ Forward Error Correction Scheme for Object Delivery” » y devient « the
  draft "RaptorQ Forward Error Correction Scheme for Object Delivery"
  draft-ietf-rmt-bb-fec-raptorq-06 », et la fin du second paragraphe dit « that is not required to
  implement the IETF standards track or experimental document » au lieu de « that does not fully
  implement ». Le reste est identique.
- 1511 et 1292 (identiques entre elles) : mêmes changements que 1553, mais le brouillon nommé est
  « draft-ietf-rmt-bb-fec-raptorq-02 » (dans les deux déclarations, y compris 1511, qui vise la
  révision 05), et « any device » y est « any broadcast/multicast object delivery product »
  (« such products » pour « such devices », « such product » pour « such device »).
- 1188 : aucun texte ; à la place, « Licensing information, comments, notes, or URL for further
  information » porte « (No information submitted) ».

Ce que ces pages ne disent pas (liste, sans lecture) :

- ce qu'est un « device » ou un « broadcast/multicast object delivery product », ni si un logiciel
  ou une application en est un ;
- ce qu'exige « fully implements » ;
- comment se range, entre les deux paragraphes, un logiciel exécuté sur un appareil qui met en
  œuvre une norme sans fil à grande distance ;
- lesquels des brevets et demandes listés sont encore en vigueur aujourd'hui, ni quand ils
  expirent ;
- quels sont le « standard royalty rate » et les « established licensing terms and conditions »
  mentionnés ;
- si une mise à jour remplace la liste de brevets de la déclaration précédente ou s'y ajoute ;
- quoi que ce soit des licences de logiciel libre ou de la distribution gratuite ;
- pour 1188, rien au-delà de l'option cochée.

Ce document n'en tire aucune conclusion.

## 4. Capacité réseau (sockets)

Règle produit : aucun socket, aucun client HTTP, aucune télémétrie (DOSSIER §1.1, §9 ;
`docs/ARCHITECTURE.md` §2). Constats :

| Élément | Constat | Preuve |
|---|---|---|
| Bibliothèque standard Rust (`std::net`) | Tout programme Rust *peut* ouvrir un socket via `std::net`. Le code du dépôt ne l'utilise pas. | `apps/cli/tests/t06_no_network.rs::t06_sources_never_use_std_net` (exécuté le 2026-12-02 dans `cargo test --locked --workspace --exclude vorqalux-tx --no-fail-fast`, PASS) |
| Dépendances Rust des trois arbres produits | Aucune ne contient d'appel réseau dans ses sources de bibliothèque. Correspondances de la recherche uniquement hors code compilé ou sans ouverture de socket : `arrayvec` (tests), `clap` (exemple `typed-derive.rs`, type `IpAddr`), `serde_json` (documentation et tests), `syn` 2 et 3 (tests, `reqwest` dans `tests/repo`), `tracing` (documentation), `log` (types `IpAddr`/`SocketAddr` comme valeurs de journal, aucun socket), `wgpu`/`wgpu-types` (URL dans un commentaire), `foldhash` 0.2.0 (`README.md`, `std::net::Ipv4Addr` dans un exemple), `quote` 1.0.47 (`tests/ui/not-quotable.rs`, `std::net::Ipv4Addr`), `windows_x86_64_msvc` 0.52.6 (bibliothèque d'importation `lib/windows.0.52.0.lib` contenant des stubs WinSock de `ws2_32.dll`, dont `getaddrinfo` ; liée à l'émetteur via `windows-targets` ← `windows-sys` 0.52.0 ← `winit`, mais aucun de ces stubs n'est importé par `vorqalux-tx.exe` : voir la ligne de l'EXE ci-dessous, `llvm-objdump -p`). | recherche `grep` du §1 |
| `windows-sys` 0.52.0 / 0.61.2, `windows` 0.62.2 | Contiennent des liaisons WinSock (`socket`, `WSAStartup`, `getaddrinfo`) derrière la fonctionnalité `Win32_Networking_WinSock`, **non activée** dans l'arbre de l'émetteur. | `cargo tree … -e features` (§1) |
| `libc` 0.2.191 (vq-ffi, Android) | Déclare les fonctions POSIX `socket`, `connect`… (liaisons). Aucune n'est importée par `libvq_ffi.so` arm64 après édition de liens. | `llvm-objdump -T` (§1) sur `libvq_ffi.so` arm64 de SHA-256 `1e408a0f3bfcf50989da50214b4fa936ea9d8b376fdbf1a90e702779a5bd2452` (identique à `lib/arm64-v8a/libvq_ffi.so` de l'APK 0.1.0 : `sha256sum` et `unzip -p … \| sha256sum`) ; `research/reports/M3_ffi_arm.md` §4 a fait le même constat sur arm64 et x86_64, mais sur une construction antérieure (arm64 `c5c2efeb…f256`) |
| `vorqalux-tx.exe` livré (SHA-256 `15c93805cdb52acfcbc35249d066ffdb361464c8b281b27ffe8380ea33fd8f26`) | DLL importées : VCRUNTIME140, advapi32, api-ms-win-core-synch-l1-2-0, api-ms-win-crt-{heap,locale,math,runtime,stdio,string}, bcryptprimitives, combase, dwmapi, dxgi, gdi32, imm32, kernel32, ntdll, ole32, oleaut32, setupapi, shell32, user32, uxtheme. **Aucune** de ws2_32, wsock32, winhttp, wininet, iphlpapi, dnsapi. | `llvm-objdump -p` (§1) |
| « Ouvrir le lien » de l'application Windows (ADR 0019, ajouté le 2026-12-21, version non publiée) | `ShellExecuteW` (shell32, déjà importée), verbe `open`, confie une adresse `http` ou `https` au navigateur par défaut de l'utilisateur, seulement sur son clic et après une nouvelle validation de l'adresse par la règle du cœur ; c'est le navigateur, pas l'application, qui charge la page. Mêmes DLL importées qu'avant (comparaison `dumpbin /imports` de l'exécutable de développement, 26 DLL, le 2026-12-22) ; fonctions nouvelles : `ShellExecuteW` (shell32), `OpenClipboard`, `EmptyClipboard`, `SetClipboardData` et `CloseClipboard` (user32), `GlobalAlloc`, `GlobalLock`, `GlobalUnlock` et `GlobalFree` (kernel32) ; aucune fonctionnalité `Win32_Networking*`. | `apps/desktop/src/received.rs`, `apps/desktop/src/win32.rs` (`open_web_address`) |
| `rfd` 0.18.0 (boîte « Ouvrir » de Windows) | La boîte de dialogue système (shell32/COM) permet à l'utilisateur de parcourir des emplacements réseau du système ; c'est une fonction du système d'exploitation, déclenchée par l'utilisateur pour choisir le fichier source, pas un canal de l'application. | `apps/desktop/Cargo.toml` (portails XDG désactivés) |
| Dépendances Android (109 artefacts) | Références de bytecode à des classes réseau dans 3 artefacts : `androidx.core:core` 1.18.0 (préfixe `java/net/Socket…` ×13 : `Socket` 3, `SocketAddress` 2, `SocketException` 4, `SocketImpl` 4 ; `java/net/DatagramSocket` ×11, `android/net/ConnectivityManager` ×8, `java/net/InetAddress` ×2, `java/net/URLEncoder` ×1, aucune référence à la classe `java/net/URL` ; décompte `unzip -p classes.jar \| grep -ao 'java/net/Socket[A-Za-z]*'` : enveloppes de compatibilité du type `TrafficStatsCompat` / `ConnectivityManagerCompat`, qui ne créent pas de socket elles-mêmes) ; `kotlin-stdlib` 2.4.21 (`java/net/URL` ×5, classe exacte) ; `kotlinx-coroutines-core-jvm` 1.11.0 (`java/net/URL` ×4, classe exacte). Ce sont des capacités **non appelées** par l'application : aucune occurrence de `java.net`, `Socket`, `URL(`, `HttpURLConnection`, `ConnectivityManager` ou `TrafficStats` dans `apps/android/app/src/main` (seul `android.net.Uri`, pour SAF et le lien vers les paramètres). | balayage `unzip -p` (§1) ; recherche dans les sources |
| APK livrée | Permissions : `android.permission.CAMERA` et la permission interne `…DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` d'androidx.core ; pas d'`INTERNET`. Sans `INTERNET`, la plateforme Android refuse l'ouverture de sockets réseau à l'application (comportement documenté d'Android, non testé ici). | `research/reports/M3_android.md` §5 et addendum ; `apps/android/app/src/main/AndroidManifest.xml` |

Conclusion : aucune dépendance des produits n'ouvre de socket par elle-même ; les capacités
réseau présentes sont des API de la bibliothèque standard, des liaisons système non activées ou
non importées, et des enveloppes Android non appelées. Essai dynamique (radios coupées, capture
réseau pendant un transfert) : NOT RUN (voir `research/MATRIX.md`, Q20, Q33, T06).

## 5. Dépendances Android

Catalogue : `apps/android/gradle/libs.versions.toml` (versions épinglées exactement) ; Gradle
9.9.3 (wrapper, `distributionSha256Sum` = `4f2135b741f272acc88c168a52202a0a63fceee0cd61ee753da79694cd2b1e4b`) ;
dépôts `google()` et `mavenCentral()`.

### 5.1 Directes

| Coordonnées | Version | Portée | Licence |
|---|---|---|---|
| com.android.application (AGP) | 9.5.3 | plugin de build | Apache-2.0 (déclarée dans le catalogue ; POM non relu ici) |
| org.jetbrains.kotlin.plugin.compose / .serialization | 2.4.21 | plugins de build | Apache-2.0 (idem) |
| androidx.core:core-ktx | 1.18.0 | APK | Apache-2.0 |
| androidx.activity:activity-compose | 1.13.0 | APK | Apache-2.0 |
| androidx.lifecycle:lifecycle-runtime-compose, lifecycle-viewmodel-compose | 2.10.0 | APK | Apache-2.0 |
| androidx.compose:compose-bom | 2026.06.01 | APK (alignement) | Apache-2.0 |
| androidx.compose.ui:ui, ui-graphics ; foundation ; material3 | 1.11.4 / 1.11.4 / 1.4.0 (via BOM) | APK | Apache-2.0 |
| androidx.compose.ui:ui-tooling-preview | via BOM | déclarée au catalogue, non utilisée par `app/build.gradle.kts` | - |
| org.jetbrains.kotlinx:kotlinx-serialization-json | 1.13.0 | APK | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-coroutines-android | 1.11.0 | APK | Apache-2.0 |
| junit:junit | 4.13.2 | tests JVM uniquement (absent de l'APK) | **EPL-1.0** (copyleft faible ; POM : « Eclipse Public License 1.0 ») ; hamcrest-core 1.3 : « New BSD License » (POM parent hamcrest-parent 1.3) |

Signalement : JUnit sous EPL-1.0 n'est utilisé qu'à la compilation et à l'exécution des tests ;
il n'est pas redistribué dans l'APK.

### 5.2 Classpath d'exécution complet (`releaseRuntimeClasspath`, 109 artefacts)

Toutes les licences lues dans les POM sont Apache-2.0 ; aucune licence inconnue.
`com.google.guava:listenablefuture` 1.0 n'a pas de balise de licence dans son POM : la licence est
celle du POM parent `com.google.guava:guava-parent` 26.0-android (« The Apache Software License,
Version 2.0 »).

| Artefact | Version | Licence |
|---|---|---|
| androidx.activity:activity | 1.13.0 | Apache-2.0 |
| androidx.activity:activity-compose | 1.13.0 | Apache-2.0 |
| androidx.activity:activity-ktx | 1.13.0 | Apache-2.0 |
| androidx.annotation:annotation | 1.9.1 | Apache-2.0 |
| androidx.annotation:annotation-experimental | 1.4.1 | Apache-2.0 |
| androidx.annotation:annotation-jvm | 1.9.1 | Apache-2.0 |
| androidx.arch.core:core-common | 2.2.0 | Apache-2.0 |
| androidx.arch.core:core-runtime | 2.2.0 | Apache-2.0 |
| androidx.autofill:autofill | 1.0.0 | Apache-2.0 |
| androidx.collection:collection | 1.5.0 | Apache-2.0 |
| androidx.collection:collection-jvm | 1.5.0 | Apache-2.0 |
| androidx.collection:collection-ktx | 1.5.0 | Apache-2.0 |
| androidx.compose.animation:animation | 1.11.4 | Apache-2.0 |
| androidx.compose.animation:animation-android | 1.11.4 | Apache-2.0 |
| androidx.compose.animation:animation-core | 1.11.4 | Apache-2.0 |
| androidx.compose.animation:animation-core-android | 1.11.4 | Apache-2.0 |
| androidx.compose.foundation:foundation | 1.11.4 | Apache-2.0 |
| androidx.compose.foundation:foundation-android | 1.11.4 | Apache-2.0 |
| androidx.compose.foundation:foundation-layout | 1.11.4 | Apache-2.0 |
| androidx.compose.foundation:foundation-layout-android | 1.11.4 | Apache-2.0 |
| androidx.compose.material3:material3 | 1.4.0 | Apache-2.0 |
| androidx.compose.material3:material3-android | 1.4.0 | Apache-2.0 |
| androidx.compose.material:material-ripple | 1.11.4 | Apache-2.0 |
| androidx.compose.material:material-ripple-android | 1.11.4 | Apache-2.0 |
| androidx.compose.runtime:runtime | 1.11.4 | Apache-2.0 |
| androidx.compose.runtime:runtime-android | 1.11.4 | Apache-2.0 |
| androidx.compose.runtime:runtime-annotation | 1.11.4 | Apache-2.0 |
| androidx.compose.runtime:runtime-annotation-android | 1.11.4 | Apache-2.0 |
| androidx.compose.runtime:runtime-retain | 1.11.4 | Apache-2.0 |
| androidx.compose.runtime:runtime-retain-android | 1.11.4 | Apache-2.0 |
| androidx.compose.runtime:runtime-saveable | 1.11.4 | Apache-2.0 |
| androidx.compose.runtime:runtime-saveable-android | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-android | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-geometry | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-geometry-android | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-graphics | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-graphics-android | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-text | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-text-android | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-unit | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-unit-android | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-util | 1.11.4 | Apache-2.0 |
| androidx.compose.ui:ui-util-android | 1.11.4 | Apache-2.0 |
| androidx.compose:compose-bom | 2026.06.01 | Apache-2.0 |
| androidx.concurrent:concurrent-futures | 1.1.0 | Apache-2.0 |
| androidx.core:core | 1.18.0 | Apache-2.0 |
| androidx.core:core-ktx | 1.18.0 | Apache-2.0 |
| androidx.core:core-viewtree | 1.0.0 | Apache-2.0 |
| androidx.customview:customview-poolingcontainer | 1.0.0 | Apache-2.0 |
| androidx.documentfile:documentfile | 1.0.0 | Apache-2.0 |
| androidx.dynamicanimation:dynamicanimation | 1.0.0 | Apache-2.0 |
| androidx.emoji2:emoji2 | 1.4.0 | Apache-2.0 |
| androidx.graphics:graphics-path | 1.0.1 | Apache-2.0 |
| androidx.interpolator:interpolator | 1.0.0 | Apache-2.0 |
| androidx.legacy:legacy-support-core-utils | 1.0.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-common | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-common-java8 | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-common-jvm | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-livedata | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-livedata-core | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-livedata-core-ktx | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-process | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-runtime | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-runtime-android | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-runtime-compose | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-runtime-compose-android | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-runtime-ktx | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-runtime-ktx-android | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-viewmodel | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-viewmodel-android | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-viewmodel-compose | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-viewmodel-compose-android | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-viewmodel-ktx | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-viewmodel-savedstate | 2.10.0 | Apache-2.0 |
| androidx.lifecycle:lifecycle-viewmodel-savedstate-android | 2.10.0 | Apache-2.0 |
| androidx.loader:loader | 1.0.0 | Apache-2.0 |
| androidx.localbroadcastmanager:localbroadcastmanager | 1.0.0 | Apache-2.0 |
| androidx.navigationevent:navigationevent | 1.0.0 | Apache-2.0 |
| androidx.navigationevent:navigationevent-android | 1.0.0 | Apache-2.0 |
| androidx.navigationevent:navigationevent-compose | 1.0.0 | Apache-2.0 |
| androidx.navigationevent:navigationevent-compose-android | 1.0.0 | Apache-2.0 |
| androidx.print:print | 1.0.0 | Apache-2.0 |
| androidx.profileinstaller:profileinstaller | 1.4.0 | Apache-2.0 |
| androidx.savedstate:savedstate | 1.4.0 | Apache-2.0 |
| androidx.savedstate:savedstate-android | 1.4.0 | Apache-2.0 |
| androidx.savedstate:savedstate-compose | 1.4.0 | Apache-2.0 |
| androidx.savedstate:savedstate-compose-android | 1.4.0 | Apache-2.0 |
| androidx.savedstate:savedstate-ktx | 1.4.0 | Apache-2.0 |
| androidx.startup:startup-runtime | 1.1.1 | Apache-2.0 |
| androidx.tracing:tracing | 1.2.0 | Apache-2.0 |
| androidx.transition:transition | 1.6.0 | Apache-2.0 |
| androidx.versionedparcelable:versionedparcelable | 1.1.1 | Apache-2.0 |
| androidx.window:window | 1.5.0 | Apache-2.0 |
| androidx.window:window-core | 1.5.0 | Apache-2.0 |
| androidx.window:window-core-android | 1.5.0 | Apache-2.0 |
| com.google.guava:listenablefuture | 1.0 | Apache-2.0 (héritée de guava-parent 26.0-android, POM sans balise) |
| org.jetbrains.kotlin:kotlin-stdlib | 2.4.21 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-coroutines-android | 1.11.0 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-coroutines-bom | 1.11.0 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-coroutines-core | 1.11.0 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-coroutines-core-jvm | 1.11.0 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-serialization-bom | 1.13.0 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-serialization-core | 1.13.0 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-serialization-core-jvm | 1.13.0 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-serialization-json | 1.13.0 | Apache-2.0 |
| org.jetbrains.kotlinx:kotlinx-serialization-json-jvm | 1.13.0 | Apache-2.0 |
| org.jetbrains:annotations | 23.0.0 | Apache-2.0 |
| org.jspecify:jspecify | 1.0.0 | Apache-2.0 |

## Annexe A : Dépendances Rust (284 paquets externes de `Cargo.lock`)

Colonne « Présence » (noms à la date du relevé ; depuis IND-I2-13, binaire `vorqalux` de
l'application et paquet `vorqalux-lab` de la CLI) : `TX` = arbre normal de `vorqalux-tx` pour
`x86_64-pc-windows-msvc` ;
`FFI` = arbre normal de `vq-ffi` pour `aarch64-linux-android` (bibliothèque de l'APK) ; `CLI` =
arbre normal de `vorqalux` pour `x86_64-pc-windows-msvc` ; `build (script)` = dépendance d'un
script de build, exécutée à la compilation seulement ; `autre cible` = présent dans `Cargo.lock`
pour une plateforme non construite (macOS, iOS, Linux de bureau, wasm, UEFI…) ; `dev` = absent
de tout arbre normal ou de build (dépendances de développement et ce qu'elles seules
activent). « macro (compilation) » : macro procédurale exécutée par le compilateur, non liée au
binaire.

| Paquet | Version | Licence (cargo metadata) | Présence | Note |
|---|---|---|---|---|
| accesskit | 0.25.2 | MIT OR Apache-2.0 | TX | ajout du 2026-12-06 (`research/reports/NOTICES_TIERCES_rapport.md` § 6.4) : `src/lib.rs` l. 6 à 9 annonce un code dérivé de l'abstraction d'accessibilité de Chromium (« The Chromium Authors »), sous une licence « BSD-style » renvoyant à un fichier `LICENSE.chromium` absent de l'archive ; `src/geometry.rs` l. 6 à 10, un code dérivé de kurbo (Apache-2.0 ou MIT) ; l'archive ne contient aucun fichier de licence ; textes repris au dépôt d'origine le 2026-12-26 (§ 3) |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | TX, FFI, CLI |  |
| ahash | 0.8.15 | MIT OR Apache-2.0 | TX |  |
| allocator-api2 | 0.2.22 | MIT OR Apache-2.0 | TX |  |
| android-activity | 0.6.1 | MIT OR Apache-2.0 | autre cible |  |
| android-properties | 0.2.2 | MIT | autre cible |  |
| anstyle | 1.0.14 | MIT OR Apache-2.0 | TX, CLI |  |
| arrayvec | 0.7.9 | MIT OR Apache-2.0 | TX |  |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | autre cible |  |
| autocfg | 1.5.1 | Apache-2.0 OR MIT | build (script) |  |
| bit-set | 0.10.0 | Apache-2.0 OR MIT | TX |  |
| bit-vec | 0.9.1 | Apache-2.0 OR MIT | TX |  |
| bitflags | 1.3.2 | MIT/Apache-2.0 | autre cible |  |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| block-buffer | 0.12.1 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| block2 | 0.5.1 | MIT | autre cible |  |
| block2 | 0.6.2 | MIT | autre cible |  |
| bumpalo | 3.20.4 | MIT OR Apache-2.0 | autre cible |  |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | TX |  |
| bytemuck_derive | 1.12.1 | Zlib OR Apache-2.0 OR MIT | TX | macro (compilation) |
| bytes | 1.12.2 | MIT | FFI |  |
| calloop | 0.13.0 | MIT | autre cible |  |
| cc | 1.12.0 | MIT OR Apache-2.0 | autre cible |  |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| cfg_aliases | 0.2.2 | MIT | build (script) |  |
| clap | 4.5.42 | MIT OR Apache-2.0 | TX, CLI |  |
| clap_builder | 4.5.42 | MIT OR Apache-2.0 | TX, CLI |  |
| clap_derive | 4.5.41 | MIT OR Apache-2.0 | TX, CLI | macro (compilation) |
| clap_lex | 0.7.7 | MIT OR Apache-2.0 | TX, CLI |  |
| codespan-reporting | 0.13.1 | Apache-2.0 | TX |  |
| color | 0.3.3 | Apache-2.0 OR MIT | TX |  |
| combine | 4.6.9 | MIT | FFI |  |
| concurrent-queue | 2.5.0 | Apache-2.0 OR MIT | autre cible |  |
| const-oid | 0.10.3 | Apache-2.0 OR MIT | TX, FFI, CLI |  |
| core-foundation | 0.9.4 | MIT OR Apache-2.0 | autre cible |  |
| core-foundation-sys | 0.8.7 | MIT OR Apache-2.0 | autre cible |  |
| core-graphics | 0.23.2 | MIT OR Apache-2.0 | autre cible |  |
| core-graphics-types | 0.1.3 | MIT OR Apache-2.0 | autre cible |  |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| crossbeam-deque | 0.8.8 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| crossbeam-epoch | 0.9.21 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| crunchy | 0.2.4 | MIT | autre cible |  |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| cursor-icon | 1.2.0 | MIT OR Apache-2.0 OR Zlib | TX |  |
| digest | 0.11.3 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| dispatch | 0.2.0 | MIT | autre cible |  |
| dispatch2 | 0.3.1 | Zlib OR Apache-2.0 OR MIT | autre cible |  |
| dlib | 0.5.3 | MIT | autre cible |  |
| document-features | 0.2.12 | MIT OR Apache-2.0 | TX | macro (compilation) |
| dpi | 0.1.2 | Apache-2.0 AND MIT | TX |  |
| ecolor | 0.38.0 | MIT OR Apache-2.0 | TX |  |
| egui | 0.38.0 | MIT OR Apache-2.0 | TX |  |
| egui-wgpu | 0.38.0 | MIT OR Apache-2.0 | TX |  |
| egui-winit | 0.38.0 | MIT OR Apache-2.0 | TX |  |
| either | 1.19.0 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| emath | 0.38.0 | MIT OR Apache-2.0 | TX |  |
| epaint | 0.38.0 | MIT OR Apache-2.0 | TX |  |
| epaint_default_fonts | 0.38.0 | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 | TX |  |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | TX |  |
| errno | 0.3.15 | MIT OR Apache-2.0 | autre cible |  |
| euclid | 0.22.14 | MIT OR Apache-2.0 | TX |  |
| fastcdc | 5.0.0 | MIT | TX, FFI, CLI |  |
| fastrand | 2.5.0 | Apache-2.0 OR MIT | dev |  |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| fearless_simd | 1.3.0 | Apache-2.0 OR MIT | TX |  |
| fearless_simd_macros | 0.1.0 | Apache-2.0 OR MIT | TX | macro (compilation) |
| find-msvc-tools | 0.1.16 | MIT OR Apache-2.0 | autre cible |  |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| foldhash | 0.2.0 | Zlib | TX |  |
| font-types | 0.12.7 | MIT OR Apache-2.0 | TX |  |
| foreign-types | 0.5.0 | MIT/Apache-2.0 | autre cible |  |
| foreign-types-macros | 0.2.4 | MIT/Apache-2.0 | autre cible | macro (compilation) |
| foreign-types-shared | 0.3.1 | MIT/Apache-2.0 | autre cible |  |
| futures-core | 0.3.34 | MIT OR Apache-2.0 | autre cible |  |
| futures-task | 0.3.34 | MIT OR Apache-2.0 | autre cible |  |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | autre cible |  |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | autre cible |  |
| glifo | 0.5.0 | Apache-2.0 OR MIT | dev |  |
| gpu-allocator | 0.28.0 | MIT OR Apache-2.0 | TX |  |
| guillotiere | 0.7.0 | MIT/Apache-2.0 | TX |  |
| half | 2.7.1 | MIT OR Apache-2.0 | TX |  |
| harfrust | 0.15.0 | MIT | TX |  |
| hashbrown | 0.16.1 | MIT OR Apache-2.0 | TX |  |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 | TX |  |
| heck | 0.5.0 | MIT OR Apache-2.0 | TX, CLI |  |
| hermit-abi | 0.5.3 | MIT OR Apache-2.0 | autre cible |  |
| hybrid-array | 0.4.15 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | TX |  |
| itertools | 0.15.0 | MIT OR Apache-2.0 | TX |  |
| itoa | 1.0.19 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| jni | 0.22.4 | MIT OR Apache-2.0 | FFI |  |
| jni-macros | 0.22.4 | MIT OR Apache-2.0 | FFI | macro (compilation) |
| jni-sys | 0.3.1 | MIT OR Apache-2.0 | autre cible |  |
| jni-sys | 0.4.1 | MIT OR Apache-2.0 | FFI |  |
| jni-sys-macros | 0.4.1 | MIT OR Apache-2.0 | FFI | macro (compilation) |
| jobserver | 0.1.35 | MIT OR Apache-2.0 | autre cible |  |
| js-sys | 0.3.105 | MIT OR Apache-2.0 | autre cible |  |
| kurbo | 0.13.1 | Apache-2.0 OR MIT | TX |  |
| libc | 0.2.191 | MIT OR Apache-2.0 | FFI |  |
| libloading | 0.8.9 | ISC | TX |  |
| libm | 0.2.16 | MIT | TX |  |
| libredox | 0.1.25 | MIT | autre cible |  |
| linebender_resource_handle | 0.1.1 | Apache-2.0 OR MIT | TX |  |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | autre cible |  |
| linux-raw-sys | 0.4.15 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | autre cible |  |
| litrs | 1.1.0 | MIT OR Apache-2.0 | TX |  |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | TX |  |
| log | 0.4.35 | MIT OR Apache-2.0 | TX, FFI |  |
| memchr | 2.8.3 | Unlicense OR MIT | TX, FFI, CLI |  |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | TX, FFI, CLI |  |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | TX, FFI, CLI |  |
| naga | 30.0.2 | MIT OR Apache-2.0 | TX |  |
| naga-types | 30.0.2 | MIT OR Apache-2.0 | TX |  |
| ndk | 0.9.0 | MIT OR Apache-2.0 | autre cible |  |
| ndk-context | 0.1.1 | MIT OR Apache-2.0 | autre cible |  |
| ndk-sys | 0.6.0+11769913 | MIT OR Apache-2.0 | autre cible |  |
| nohash-hasher | 0.2.0 | Apache-2.0 OR MIT | TX |  |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | TX |  |
| num_enum | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | autre cible |  |
| num_enum_derive | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | autre cible | macro (compilation) |
| objc-sys | 0.3.5 | MIT | autre cible |  |
| objc2 | 0.5.3 | MIT | autre cible |  |
| objc2 | 0.6.5 | MIT | autre cible |  |
| objc2-app-kit | 0.2.2 | MIT | autre cible |  |
| objc2-app-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | autre cible |  |
| objc2-cloud-kit | 0.2.2 | MIT | dev |  |
| objc2-contacts | 0.2.2 | MIT | dev |  |
| objc2-core-data | 0.2.2 | MIT | dev |  |
| objc2-core-foundation | 0.3.2 | Zlib OR Apache-2.0 OR MIT | autre cible |  |
| objc2-core-image | 0.2.2 | MIT | dev |  |
| objc2-core-location | 0.2.2 | MIT | dev |  |
| objc2-encode | 4.1.0 | MIT | autre cible |  |
| objc2-foundation | 0.2.2 | MIT | autre cible |  |
| objc2-foundation | 0.3.2 | MIT | autre cible |  |
| objc2-link-presentation | 0.2.2 | MIT | dev |  |
| objc2-metal | 0.2.2 | MIT | dev |  |
| objc2-quartz-core | 0.2.2 | MIT | dev |  |
| objc2-symbols | 0.2.2 | MIT | dev |  |
| objc2-ui-kit | 0.2.2 | MIT | autre cible |  |
| objc2-ui-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | autre cible |  |
| objc2-uniform-type-identifiers | 0.2.2 | MIT | dev |  |
| objc2-uniform-type-identifiers | 0.3.2 | Zlib OR Apache-2.0 OR MIT | autre cible |  |
| objc2-user-notifications | 0.2.2 | MIT | dev |  |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | TX |  |
| orbclient | 0.3.55 | MIT | autre cible |  |
| ordered-float | 5.5.1 | MIT | TX |  |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | TX |  |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | TX |  |
| peniko | 0.6.1 | Apache-2.0 OR MIT | TX |  |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 | autre cible |  |
| pin-project | 1.2.0 | Apache-2.0 OR MIT | autre cible |  |
| pin-project-internal | 1.2.0 | Apache-2.0 OR MIT | autre cible | macro (compilation) |
| pin-project-lite | 0.2.18 | Apache-2.0 OR MIT | TX |  |
| plain | 0.2.3 | MIT/Apache-2.0 | autre cible |  |
| png | 0.18.1 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| polling | 3.11.0 | Apache-2.0 OR MIT | autre cible |  |
| pollster | 0.4.0 | Apache-2.0/MIT | TX |  |
| polycool | 0.4.0 | MIT OR Apache-2.0 | TX |  |
| portable-atomic | 1.15.0 | Apache-2.0 OR MIT | autre cible |  |
| portable-atomic-util | 0.2.8 | Apache-2.0 OR MIT | autre cible |  |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 | CLI |  |
| presser | 0.3.1 | MIT OR Apache-2.0 | TX |  |
| proc-macro-crate | 3.5.0 | MIT OR Apache-2.0 | autre cible |  |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| profiling | 1.0.18 | MIT OR Apache-2.0 | TX |  |
| quote | 1.0.47 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | autre cible |  |
| rand_chacha | 0.10.0 | MIT OR Apache-2.0 | CLI |  |
| rand_core | 0.10.1 | MIT OR Apache-2.0 | CLI |  |
| range-alloc | 0.1.5 | MIT OR Apache-2.0 | TX |  |
| raptorq | 2.0.2 | Apache-2.0 | TX, FFI, CLI |  |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib | TX |  |
| rayon | 1.12.0 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| rayon-core | 1.13.0 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| read-fonts | 0.46.0 | MIT OR Apache-2.0 | TX |  |
| redox_syscall | 0.4.1 | MIT | autre cible |  |
| redox_syscall | 0.5.18 | MIT | autre cible |  |
| redox_syscall | 0.9.5 | MIT | autre cible |  |
| reed-solomon | 0.2.1 | MIT | dev |  |
| renderdoc-sys | 1.1.0 | MIT OR Apache-2.0 | TX |  |
| rfd | 0.18.0 | MIT | TX |  |
| rustc-hash | 1.1.0 | Apache-2.0/MIT | TX |  |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT | TX |  |
| rustc_version | 0.4.1 | MIT OR Apache-2.0 | build (script) |  |
| rustix | 0.38.44 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | autre cible |  |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | autre cible |  |
| rustversion | 1.0.23 | MIT OR Apache-2.0 | autre cible | macro (compilation) |
| same-file | 1.0.6 | Unlicense/MIT | build (script) |  |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | TX |  |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only | TX |  |
| semver | 1.0.28 | MIT OR Apache-2.0 | build (script) |  |
| serde | 1.0.229 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | TX, FFI, CLI | macro (compilation) |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| sha2 | 0.11.0 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| shlex | 2.0.1 | MIT OR Apache-2.0 | autre cible |  |
| simd-adler32 | 0.3.10 | MIT | TX, FFI, CLI |  |
| simd_cesu8 | 1.2.0 | Apache-2.0 OR MIT | FFI |  |
| simdutf8 | 0.1.5 | MIT OR Apache-2.0 | FFI |  |
| skrifa | 0.49.0 | MIT OR Apache-2.0 | TX |  |
| slab | 0.4.12 | MIT | autre cible |  |
| smallvec | 1.16.6 | MIT OR Apache-2.0 | TX |  |
| smol_str | 0.2.2 | MIT OR Apache-2.0 | TX |  |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 | TX |  |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 | TX |  |
| syn | 2.0.119 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| syn | 3.0.10 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| synstructure | 0.14.0 | MIT | TX |  |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | dev |  |
| thiserror | 1.0.69 | MIT OR Apache-2.0 | autre cible |  |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 | autre cible | macro (compilation) |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 | TX, FFI, CLI | macro (compilation) |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT | TX, FFI, CLI |  |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | autre cible |  |
| toml_edit | 0.25.21+spec-1.1.0 | MIT OR Apache-2.0 | autre cible |  |
| toml_parser | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 | autre cible |  |
| tracing | 0.1.44 | MIT | TX |  |
| tracing-core | 0.1.36 | MIT | TX |  |
| type-map | 0.5.1 | MIT/Apache-2.0 | TX |  |
| typenum | 1.20.1 | MIT OR Apache-2.0 | TX, FFI, CLI |  |
| unicode-general-category | 1.1.0 | Apache-2.0 | TX |  |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | TX, FFI, CLI |  |
| unicode-normalization | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 | TX, FFI, CLI |  |
| unicode-properties | 0.1.5 | (MIT OR Apache-2.0) AND Unicode-3.0 | TX |  |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 | TX |  |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 | TX |  |
| uuid | 1.29.3 | Apache-2.0 OR MIT | TX |  |
| vello_common | 0.4.0 | Apache-2.0 OR MIT | TX |  |
| vello_cpu | 0.4.0 | Apache-2.0 OR MIT | TX |  |
| version_check | 0.9.5 | MIT/Apache-2.0 | build (script) |  |
| walkdir | 2.5.1 | Unlicense/MIT | build (script) |  |
| wasm-bindgen | 0.2.128 | MIT OR Apache-2.0 | autre cible |  |
| wasm-bindgen-futures | 0.4.78 | MIT OR Apache-2.0 | autre cible |  |
| wasm-bindgen-macro | 0.2.128 | MIT OR Apache-2.0 | autre cible | macro (compilation) |
| wasm-bindgen-macro-support | 0.2.128 | MIT OR Apache-2.0 | autre cible |  |
| wasm-bindgen-shared | 0.2.128 | MIT OR Apache-2.0 | autre cible |  |
| web-sys | 0.3.105 | MIT OR Apache-2.0 | autre cible |  |
| web-time | 1.1.0 | MIT OR Apache-2.0 | TX |  |
| wgpu | 30.0.2 | MIT OR Apache-2.0 | TX |  |
| wgpu-core | 30.0.2 | MIT OR Apache-2.0 | TX |  |
| wgpu-core-deps-windows-linux-android | 30.0.2 | MIT OR Apache-2.0 | TX |  |
| wgpu-hal | 30.0.2 | MIT OR Apache-2.0 | TX |  |
| wgpu-naga-bridge | 30.0.2 | MIT OR Apache-2.0 | TX |  |
| wgpu-types | 30.0.2 | MIT OR Apache-2.0 | TX |  |
| winapi-util | 0.1.11 | Unlicense OR MIT | build (script) |  |
| windows | 0.62.2 | MIT OR Apache-2.0 | TX |  |
| windows-collections | 0.3.2 | MIT OR Apache-2.0 | TX |  |
| windows-core | 0.62.2 | MIT OR Apache-2.0 | TX |  |
| windows-future | 0.3.2 | MIT OR Apache-2.0 | TX |  |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 | TX | macro (compilation) |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 | TX | macro (compilation) |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | TX |  |
| windows-numerics | 0.3.1 | MIT OR Apache-2.0 | TX |  |
| windows-result | 0.4.1 | MIT OR Apache-2.0 | TX |  |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 | TX |  |
| windows-sys | 0.52.0 | MIT OR Apache-2.0 | TX |  |
| windows-sys | 0.59.0 | MIT OR Apache-2.0 | autre cible |  |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | TX |  |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 | TX |  |
| windows-threading | 0.2.1 | MIT OR Apache-2.0 | TX |  |
| windows_aarch64_gnullvm | 0.52.6 | MIT OR Apache-2.0 | autre cible |  |
| windows_aarch64_msvc | 0.52.6 | MIT OR Apache-2.0 | autre cible |  |
| windows_i686_gnu | 0.52.6 | MIT OR Apache-2.0 | autre cible |  |
| windows_i686_gnullvm | 0.52.6 | MIT OR Apache-2.0 | autre cible |  |
| windows_i686_msvc | 0.52.6 | MIT OR Apache-2.0 | autre cible |  |
| windows_x86_64_gnu | 0.52.6 | MIT OR Apache-2.0 | autre cible |  |
| windows_x86_64_gnullvm | 0.52.6 | MIT OR Apache-2.0 | autre cible |  |
| windows_x86_64_msvc | 0.52.6 | MIT OR Apache-2.0 | TX |  |
| winit | 0.30.13 | Apache-2.0 | TX |  |
| winnow | 1.0.5 | MIT | autre cible |  |
| xkbcommon-dl | 0.4.2 | MIT | autre cible |  |
| xkeysym | 0.2.1 | MIT OR Apache-2.0 OR Zlib | autre cible |  |
| yoke | 0.8.4 | Unicode-3.0 | TX |  |
| yoke-derive | 0.8.4 | Unicode-3.0 | TX | macro (compilation) |
| zerocopy | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | TX, CLI |  |
| zerocopy-derive | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | TX | macro (compilation) |
| zerofrom | 0.1.8 | Unicode-3.0 | TX |  |
| zerofrom-derive | 0.1.8 | Unicode-3.0 | TX | macro (compilation) |
| zlib-rs | 0.6.9 | Zlib | dev |  |
| zmij | 1.0.23 | MIT | TX, FFI, CLI |  |

## Annexe B : Points ouverts

- Licence du projet non déclarée : champ `license` absent des 10 crates du workspace, aucun fichier `LICENSE*` à la racine du dépôt ni dans `apps/android` (`ls LICENSE*`, recherche de « licen » dans les fichiers `.kts` et `.md` de `apps/android` : aucun résultat ; seul le catalogue `libs.versions.toml` commente les licences des dépendances).
  **Corrigé le 2026-12-07** : licence du projet tranchée (Apache-2.0, DEC-06) ; champ
  `license = "Apache-2.0"` présent dans les 20 `Cargo.toml` de paquets du dépôt (§ 2). Le fichier
  `LICENSE` n'existe encore que dans l'arbre public (ajouté à l'export) ; les métadonnées Gradle
  restent sans licence déclarée.
- Notices de distribution à produire pour l'EXE (polices OFL-1.1 / Ubuntu Font Licence, choix
  Apache-2.0 de `self_cell`, notices Unicode-3.0 et Apache-2.0) et pour l'APK (AndroidX, Kotlin,
  kotlinx : Apache-2.0) : absentes des paquets `releases/` à cette date (non vérifié au-delà des
  fichiers `README.md` et `SHA256SUMS.txt` présents).
  **Corrigé le 2026-12-06** (`research/reports/NOTICES_TIERCES_rapport.md` § 6.2 et § 7, point 6) :
  aucune police sous OFL-1.1 n'est compilée dans l'EXE ; les polices compilées relèvent du MIT et
  de la Bitstream Vera License (Hack), de l'Ubuntu Font Licence 1.0 (Ubuntu-Light) et du MIT
  (egui-icons). Notices des trois produits engendrées le 2026-12-06 par
  `tools/third_party_notices.py` (`research/reports/data/notices_tierces/`) ; ce qui reste avant un
  binaire publié : rapport cité, § 11.
- `fastcdc` est compilé dans les trois produits sans être appelé (ADR 0004).
- `vq-fountain` déclare `thiserror = "2.0.12"` (contrainte semver, non exacte ;
  `crates/fountain/Cargo.toml` l. 16) ; seule la version de `Cargo.lock` (2.0.21) est fixée,
  contrairement aux autres crates du workspace, qui déclarent `"=2.0.21"` (DOSSIER §2 :
  « épingler versions »).
- Le blocage de `wasm-bindgen-futures` à 0.4.78 (sinon dépendance déclarée à `tokio`) repose sur
  `Cargo.lock` ; un `cargo update` non ciblé le réintroduirait (`research/reports/M3_desktop.md` §7,
  test `t06_dependency_tree_has_no_network_crate`).
