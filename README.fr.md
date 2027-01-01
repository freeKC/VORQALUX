<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/banner-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/banner-fr-light.svg">
  <img alt="VORQALUX : les données voyagent par la lumière. Le protocole ouvert de transfert optique de fichiers." src="assets/brand/banner-fr-light.svg" width="100%">
</picture>

<p align="center"><b>Les données voyagent par la lumière.</b><br>
Le protocole ouvert de transfert optique de fichiers : d'un écran à une caméra, dans un seul sens, sans réseau.</p>

<p align="center"><a href="https://vorqalux.com/fr/">vorqalux.com</a> · <a href="https://vorqalux.com/fr/essayer/">Essayer dans le navigateur</a> · <a href="https://youtu.be/YA-8S9y9eqA">Le film (72 s)</a> · <a href="https://youtu.be/T2KA5khqAA0">Tutoriel développeurs</a> · <a href="README.md">English version</a> · <a href="#résultats-mesurés">Résultats</a> · <a href="#pour-les-développeurs">SDK</a> · <a href="#construire-depuis-les-sources">Construire</a></p>

> [!WARNING]
> **Le signal scintille.** Pendant l'envoi, l'écran change d'image une vingtaine de fois par
> seconde. Les personnes atteintes d'épilepsie photosensible ou sensibles aux lumières clignotantes
> ne doivent pas le regarder. Tournez l'écran vers la caméra, pas vers les gens, et arrêtez aussitôt
> en cas de gêne.

## Ce que c'est

Un écran affiche un fichier sous forme d'une suite d'images ; une caméra les filme ; l'appareil qui
reçoit reconstitue le fichier et ne le garde que si son SHA-256 correspond à celui que l'émetteur a
annoncé. Ni réseau, ni appairage, ni compte : il suffit que les deux appareils se voient. Le
protocole n'a aucun accusé de réception et le logiciel d'émission ne lit rien en retour ; autant de
caméras qu'on veut peuvent donc filmer la même émission, par construction (essayé avec plusieurs récepteurs
à la fois ; la mesure reste à faire).

Le contrôle SHA-256 porte sur l'intégrité : le fichier reçu est le fichier annoncé, bit pour bit.
Protéger le contenu lui-même sera le rôle du chiffrement optionnel avec un code, inscrit à la
feuille de route.

VORQALUX est distribué sous licence Apache 2.0, en version 0.3, et conçu comme un standard ouvert :
le format, le code de référence et des vecteurs de test indépendants sont tous dans ce dépôt.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/01-screen-to-camera-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/01-screen-to-camera-fr-light.svg">
  <img alt="Un écran transmet un fichier par la lumière à la caméra d'un téléphone, sans autre lien entre les deux appareils" src="assets/diagrams/01-screen-to-camera-fr-light.svg" width="100%">
</picture>

## Essayer

Ouvrez [vorqalux.com/fr/essayer](https://vorqalux.com/fr/essayer/) sur un ordinateur. La page fait
du navigateur un émetteur : le fichier choisi est lu par le navigateur et n'est jamais envoyé au
serveur. Un fichier de démonstration de 0,7 Mio est proposé pour un premier essai. Côté téléphone,
c'est l'application VORQALUX qui reçoit : elle est sur
[Google Play](https://play.google.com/store/apps/details?id=com.vorqalux.app) pour Android et sur
l'[App Store](https://apps.apple.com/app/id6848548407) pour iPhone. La même page propose aussi de
[recevoir avec le navigateur](https://vorqalux.com/fr/essayer/#recevoir) : c'est un prototype expérimental,
lent : environ 5 Kio/s le 30 décembre 2026, avec la webcam d'un PC filmant l'écran d'un téléphone, essai arrêté
avant la fin.

Pour que ça marche du premier coup : luminosité de l'écran au maximum, toute la zone qui scintille
dans le cadre affiché par le téléphone, téléphone tenu à 40 à 60 cm, sans bouger.

## Résultats mesurés

Chaque chiffre porte l'étiquette de son rapport : **MESURE** (un vrai écran filmé par un vrai
téléphone), **SIMULATION** (sans canal optique), **CALCUL** (calculé à partir de mesures).
Matériel : l'écran d'un ordinateur portable Windows (3200 × 2000, 120 Hz) et un Samsung Galaxy S24+.
Kio = 1 024 octets.

| Quoi | Résultat | Étiquette | Rapport |
|---|---|---|---|
| Meilleur débit utile, décodé hors ligne sur PC | Un fichier de 30 Mio filmé en 23,6 s, reconstruit avec un SHA-256 identique : 1 303,5 Kio/s au réglage retenu pour le profil rapide FF1 (1 745,4 Kio/s à un réglage expérimental) ; une exécution par réglage, 4 décembre 2026 | MESURE | [FF1_seanceB.md](research/reports/FF1_seanceB.md) |
| Temps réel sur le téléphone, critères publiés d'avance | Un fichier de 12 Mio reconstruit sur le téléphone pendant la capture dans les 8 essais comptés, en 15,41 à 23,02 s, soit 534 à 797 Kio/s (réglage de laboratoire, ouverture de la caméra et visée exclues) ; 10 décembre 2026 | MESURE | [H_seance.md](research/reports/H_seance.md) |
| Depuis une page web dans Chrome | 8 Mio envoyés par l'émetteur du navigateur vers l'application Android, téléphone tenu à la main, en 34,5 à 38,3 s (214 à 237 Kio/s, estimation bornée, exécution unique) ; puis 1 Mio en plein écran en moins de 5 s, arrêt immédiat ; 16 décembre 2026 | MESURE | [WEB_premiers_essais.md](research/reports/WEB_premiers_essais.md) |
| À 64 cm environ, capture en 1280 × 720 | Fichier reconstruit en temps réel 4 fois sur 4, en 41,3 à 41,5 s, avec le réglage du récepteur adopté depuis par défaut ; 11 décembre 2026 | MESURE | [I_seance.md](research/reports/I_seance.md) |
| Interrompu, puis repris | Un transfert de 4 Mio arrêté de force, repris, reconstruit avec un SHA-256 identique ; 2 décembre 2026 | MESURE | [M3_physique_essai2.md](research/reports/M3_physique_essai2.md) |
| Une émission, six modes de capture à la suite | Fichier reconstruit dans cinq modes, de 3840 × 2160 à 640 × 360, décodé hors ligne ; le critère de large plage, enregistré d'avance, n'est pas atteint | MESURE | [G_seance.md](research/reports/G_seance.md) |
| De l'écran d'un téléphone à la webcam d'un ordinateur portable | Un fichier de 1 Mio reconstruit en temps réel à 36,7 Kio/s, réglages experts, une seule webcam ; 13 décembre 2026 | MESURE | [SEANCE_webcam_2026-12-13.md](research/reports/SEANCE_webcam_2026-12-13.md) |
| Couche de transport seule | 100 Gio avec 10 % de pertes de paquets indépendantes, SHA-256 identique, sans canal optique | SIMULATION | [T09_logical_100GiB.md](research/reports/T09_logical_100GiB.md) |

Depuis la séance G, chaque séance de mesure gèle ses critères et ses prédictions dans un registre
publié avant les essais comptés ; les analyses ultérieures sont étiquetées DIAGNOSTIC et ne changent
jamais le verdict. Les résultats qui manquent leur critère restent publiés. Plusieurs récepteurs
filmant la même émission ont été essayés de façon informelle ; la séance mesurée reste à faire, son protocole est écrit
([DEUX_RECEPTEURS_protocole.md](research/reports/DEUX_RECEPTEURS_protocole.md)).

## Pour qui

- **Développeurs** : deux appareils qui ne partagent aucun réseau, et un fichier à faire passer
  de l'un à l'autre. Deux bibliothèques Rust et un composant Web, plus bas.
- **Entreprises et administrations** : un canal optique que l'organisation choisit d'autoriser. Il
  est à sens unique par conception, porte un fichier à la fois et demande un accord avant chaque
  fichier. Il se laisse auditer : le code est ouvert, le format est décrit, chaque fichier arrive
  avec son SHA-256. Aucun serveur entre les deux appareils, aucune liaison radio nécessaire au
  transfert.
- **Intégrateurs et fabricants** : une borne, un afficheur ou un instrument qui a un écran et aucune
  raison de rejoindre le Wi-Fi de quelqu'un.
- **Chercheurs et enseignants** : chaque séance, chaque registre et chaque outil de rejeu est dans le
  dépôt.

D'autres scènes, chacune avec sa maturité (possible aujourd'hui, en développement, imaginé), sur la
[page des cas d'usage](https://vorqalux.com/fr/cas-usage/).

## Un standard ouvert

Le format de transport (paquets V1, manifeste, arbre de Merkle, code fontaine RaptorQ selon la
RFC 6330) et le premier profil optique, P0, sont décrits dans ce dépôt, avec des vecteurs de test V1
produits par des programmes écrits à part du code de référence, avec la seule bibliothèque standard
de Python. Un émetteur ou un récepteur écrit d'après ces documents est compatible avec le format
P0/V1 dès aujourd'hui. Un projet de spécification 1.0, document de travail en anglais publié le
28 décembre 2026, décrit l'ensemble, profil rapide FF1 compris :
[`docs/spec/1.0/`](docs/spec/1.0/README.md). Ce n'est pas encore la version 1.0 : sa section
« Path to 1.0 » dit ce qui manque. Le format est expérimental, en version 0.x. Aucun
organisme de normalisation ne l'a adopté, et le code de référence est pour l'instant la seule
implémentation complète.

Pour implémenter le protocole, partez de [docs/sdk/fr/protocol.md](docs/sdk/fr/protocol.md), puis de
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), et vérifiez votre sortie :

```sh
python docs/spec/reference_vectors.py --check
```

Une seconde implémentation éprouverait le format là où le code de référence ne le peut pas :
ouvrez une « issue », nous vous orienterons vers les bons vecteurs.

## Pour les développeurs

La documentation des SDK est dans [docs/sdk/fr/](docs/sdk/fr/index.md). Tout est expérimental. Les
crates Rust sont publiées sur crates.io, en 0.4.0, et peuvent changer d'API à chaque version 0.x :
`cargo add vorqalux-tx vorqalux-rx` (documentation sur docs.rs : [vorqalux-tx](https://docs.rs/vorqalux-tx), [vorqalux-rx](https://docs.rs/vorqalux-rx)).

| Pile | Ce qui existe | Statut |
|---|---|---|
| Rust | [`vorqalux-tx`](crates/vorqalux-tx) pour émettre, [`vorqalux-rx`](crates/vorqalux-rx) pour recevoir ; le côté émission ne contient aucun code de réception et inversement, règle tenue par les contrôles du projet | Expérimental, 0.4.0 sur crates.io : [tx](https://crates.io/crates/vorqalux-tx), [rx](https://crates.io/crates/vorqalux-rx) |
| Web | Élément `<vorqalux-sender>`, moteur compilé en WebAssembly, fichiers de 32 Mio au plus : [web/sender](web/sender), [crates/web-tx](crates/web-tx). Élément `<vorqalux-receiver>` pour recevoir : [web/receiver](web/receiver), [crates/web-rx](crates/web-rx) | Émetteur expérimental, essayé dans Chrome sur appareils réels ; récepteur en prototype |
| C | [`vorqalux.h`](crates/capi/include/vorqalux.h), fonctions préfixées `vqtx_` et `vqrx_`, deux programmes d'exemple | Expérimental, ABI 3.5 dans le dépôt ; [archives 3.4.0](https://github.com/freeKC/VORQALUX/releases/tag/capi-v3.4.0) pour Windows, Linux et macOS (Mac Intel) ; l'application iPhone 0.3.3 emploie la 3.2 |
| Kotlin | `com.vorqalux.sdk` | Expérimental, version 0.1.0 publiée sur Maven Central (`com.vorqalux:vorqalux-sdk`) ; employé par l'application Android construite depuis les sources, essayée avec une caméra le 1er janvier 2027 sur un seul téléphone ; non employé par l'application Android publiée (0.3.5) |

Dans l'exemple d'émission, les premières lignes d'un transfert : ouvrir le fichier en session, puis
choisir la taille de trame du profil rapide (les commentaires du code sont en anglais).

```rust
let stop = AtomicBool::new(false); // set it to true to cancel the preparation
let session = TxSession::open(file, &TxConfig::default(), &mut |_, _| {}, &stop)?;
let mut format = Ff1Format::default_for(1280, 720); // frame size in physical pixels
format.code = 1; // LDPC code 1 (rate 1/2), the default FF1 code
```

Les deux exemples tournent de bout en bout sans écran : l'un écrit un tour du carrousel en images,
l'autre les relit et publie le fichier une fois son SHA-256 vérifié.

```sh
cargo run -p vorqalux-tx --example send_states -- <fichier> <dossier d'images>
cargo run -p vorqalux-rx --example receive_states -- <dossier d'images> <dossier de réception>
```

Dans une page web, deux lignes mettent un émetteur à l'écran (le départ est toujours un clic du
visiteur, après l'avertissement de photosensibilité du composant) :

```html
<script type="module" src="/demo/vorqalux-sender.js"></script>
<vorqalux-sender lang="fr"></vorqalux-sender>
```

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/05-sdk-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/05-sdk-fr-light.svg">
  <img alt="Deux bibliothèques Rust portables, l'une pour émettre, l'autre pour recevoir, avec les plateformes visées" src="assets/diagrams/05-sdk-fr-light.svg" width="100%">
</picture>

## Plateformes

| Plateforme | Rôle | Statut |
|---|---|---|
| Android | Envoyer et recevoir | Version 0.3.5 sur [Google Play](https://play.google.com/store/apps/details?id=com.vorqalux.app) |
| Windows | Envoyer, et recevoir avec une webcam | Version 0.3.5 : [installateur signé](https://github.com/freeKC/VORQALUX/releases/tag/windows-v0.3.5) |
| Web | Envoyer depuis une page web | Émetteur 0.4.0, en ligne sur [vorqalux.com/fr/essayer](https://vorqalux.com/fr/essayer/) ; expérimental ; réception dans le navigateur en ligne sur la même page, en prototype |
| Linux | Envoyer, et recevoir avec une webcam | Version 0.3.5 : [paquet `.deb` et archive](https://github.com/freeKC/VORQALUX/releases/tag/linux-v0.3.5) (x86_64, glibc 2.30 ou plus récente) |
| macOS | Envoyer | Version 0.3.5 : [image disque signée et notarisée](https://github.com/freeKC/VORQALUX/releases/tag/macos-v0.3.5) (Mac Intel sous macOS 10.15 ou plus récent, Apple Silicon sous macOS 11 ou plus récent) |
| iOS | Envoyer et recevoir, sur iPhone | Version 0.3.3 sur l'[App Store](https://apps.apple.com/app/id6848548407) (iOS 16 ou plus récent) ; sources dans [apps/ios](apps/ios) |
| Meta Quest 3 | Application pour casque | En cours : une première intégration dans Immuch360, une application pour Meta Quest 3 |

Le site tient le statut de chaque plateforme à jour sur sa
[page Télécharger](https://vorqalux.com/fr/telecharger/).

## Téléchargements

Les versions publiées apparaissent sur la page [Releases](https://github.com/freeKC/VORQALUX/releases)
de ce dépôt, chacune avec son SHA-256 ; la [page Télécharger](https://vorqalux.com/fr/telecharger/)
du site dit ce qui est disponible et comment l'installer.

Pour construire un programme C sans ce dépôt, l'[interface C 3.4.0](https://github.com/freeKC/VORQALUX/releases/tag/capi-v3.4.0)
se télécharge en trois archives (expérimentales, contrôlées sur une réception simulée) : Windows x64 (demande
le composant d'exécution Visual C++ de Microsoft ; DLL signées), Linux x86_64 (glibc 2.30 ou plus récente ;
non signée) et macOS 10.15 ou plus récent sur un Mac Intel (bibliothèques signées et notarisées).

Chaque version publiée a son étiquette
(`web-v…`, `windows-v…`, `linux-v…`, `macos-v…`, `capi-v…`, `ios-v…`), qui désigne un instantané de tout ce dépôt. Une étiquette
publiée n'est jamais déplacée ni supprimée, et l'historique de `main` est linéaire, poussé sans
réécriture ([CHANGELOG.md](CHANGELOG.md#releases-and-tags)).

## Construire depuis les sources

Les commandes ci-dessous sont celles consignées dans le dépôt.

- Espace de travail Rust, depuis la racine du dépôt : `cargo test --locked --workspace --exclude vorqalux-desktop`.
  Le paquet exclu est l'application de bureau (`apps/desktop`), qui déclare `rust-version = "1.95"` ;
  le reste de l'espace de travail déclare `rust-version = "1.85"`. Le 2026-12-13, un clone neuf a
  été construit et testé ainsi sur une seconde machine sous Linux : 904 tests réussis, aucun échec.
- Application de bureau, sous Windows, Linux ou macOS : paquet `vorqalux-desktop` dans `apps/desktop`
  (`cargo build -p vorqalux-desktop`, Rust 1.95 ou plus récent). Les paquets Linux sont fabriqués par
  `tools/build-linux-packages.sh`, l'application macOS par `tools/build-macos-app.sh`.
- Application Android : voir [apps/android/README.md](apps/android/README.md) (`./gradlew assembleDebug`,
  `./gradlew testDebugUnitTest` ; bibliothèques natives construites par `tools/build-android-sdk-libs.sh` et
  `tools/build-android-libs.sh`).
- Paquet de l'émetteur Web : `bash tools/build-web.sh`, voir [web/sender/README.md](web/sender/README.md).
- Vecteurs de référence (bibliothèque standard de Python) :
  `python docs/spec/reference_vectors.py --check`, `python docs/spec/research_vectors.py --check`,
  `python docs/spec/v3_vectors.py --check`.
- Laboratoire optique : un espace de travail séparé, voir [research/lab/README.md](research/lab/README.md).

À savoir : `tools/env.sh` prépare la chaîne d'outils de la machine de développement d'origine
(chemins Windows) et ne fonctionnera pas tel quel ailleurs ; installez votre propre chaîne Rust, le
JDK 17, le SDK et le NDK Android. Les scripts shell ont été écrits pour Git Bash sous Windows. Les
fins de ligne sont mêlées (LF et CRLF) et `.gitattributes` désactive toute conversion : ne les
normalisez pas, certains fichiers sont comparés octet par octet.

## Organisation du dépôt

| Chemin | Contenu |
|---|---|
| `crates/vorqalux-tx`, `crates/vorqalux-rx` | bibliothèques d'émission et de réception (façades sur le moteur), avec leurs environnements d'exécution et leurs exemples |
| `crates/wire`, `crates/content`, `crates/fountain`, `crates/sched` | paquets et manifeste, SHA-256 et arbre de Merkle, RaptorQ, ordonnancement de l'émission |
| `crates/phy`, `crates/vq-p0` | profil P0 : format, émission et réception |
| `crates/fast`, `crates/softfec`, `crates/vq-ff1` | profil rapide FF1 : format et rendu, blocs LDPC à décision souple, réception |
| `crates/rx` | récepteur persistant : assemblage, stockage sur disque, décodage, fichier final |
| `crates/web-tx`, `web/sender` | moteur d'émission WebAssembly et élément `<vorqalux-sender>` |
| `crates/web-rx`, `web/receiver` | moteur de réception WebAssembly et élément `<vorqalux-receiver>` (prototype) |
| `crates/ffi`, `crates/ffi-tx`, `crates/vq-abi` | ponts natifs pour Android et couche partagée par les liaisons |
| `crates/capi` | interface C : en-tête `vorqalux.h`, bibliothèques, programmes d'exemple |
| `apps/android` | application Android `com.vorqalux.app` (Kotlin, Compose, Camera2) |
| `apps/desktop` | application de bureau VORQALUX, pour Windows, Linux et macOS (wgpu, egui) |
| `apps/webcam-rx`, `apps/cli` | récepteur par webcam (Windows, Linux) ; outil de recherche en ligne de commande `vorqalux-lab` |
| `research/` | recherche, à part du produit : laboratoire optique (`research/lab`, espace de travail séparé pour caractériser le canal écran vers caméra), rapports de mesure et leurs données (`research/reports`), outils de banc (`research/tools`) |
| `docs/` | architecture, décisions d'architecture (`docs/adr`), documentation des SDK (`docs/sdk`), documents de conception d'origine et vecteurs de référence (`docs/spec`), projet de spécification 1.0 (`docs/spec/1.0`), modèle de menace (`docs/security`) |
| `fuzz/` | cibles de fuzzing |
| `site/` | source de [vorqalux.com](https://vorqalux.com/fr/) : générateur statique et contrôles |
| `assets/` | identité visuelle : logos, bannières, schémas, palette |

## Feuille de route

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/06-roadmap-fr-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/06-roadmap-fr-light.svg">
  <img alt="Sept jalons, de la preuve de concept optique à un standard optique ouvert" src="assets/diagrams/06-roadmap-fr-light.svg" width="100%">
</picture>

| Jalon | Où il en est |
|---|---|
| Preuve de concept optique | Démontrée : transferts physiques avec SHA-256 identique, reprise persistante, fichiers de 30 Mio décodés hors ligne |
| Récepteur optique adaptatif | Démontré : temps réel sur le téléphone dans 8 essais comptés sur 8 ; en service dans les applications publiées |
| Profil optique universel | En développement : un même signal lu par plusieurs récepteurs à la fois lors d'un essai informel ; un candidat est désigné et spécifié dans le document de travail ; séance mesurée et qualification restent à faire |
| SDK multiplateforme | En développement : bibliothèques Rust (publiées sur crates.io) et composant Web expérimentaux, interface C expérimentale et publiée en archives, SDK Kotlin expérimental publié sur Maven Central |
| Applications grand public | Publiées : Android, iPhone, Windows, Linux et macOS (envoi), Envoyer / Recevoir aux réglages automatiques |
| Chiffrement optionnel avec un code | Objectif |
| Partager un lien ou un texte | Publié : un lien seul ou un texte court partagé depuis une application Android est reconnu à l'arrivée et montré comme tel, avec des boutons pour ouvrir le lien ou copier le texte ; il reste aussi un fichier texte |
| Plusieurs fichiers à la fois | Objectif : envoyer plusieurs fichiers en une fois, sans manipulation à l'arrivée |
| Spécification 1.0 | En développement : document de travail dans [`docs/spec/1.0/`](docs/spec/1.0/README.md) ; la version 1.0 attend un profil universel qualifié et figé, une seconde implémentation, un corpus de conformité et la gouvernance |

## Contribuer

L'aide la plus utile aujourd'hui : un transfert essayé sur d'autres téléphones et d'autres écrans,
car la plupart des résultats viennent d'un seul ordinateur portable et d'un seul Galaxy S24+.
Questions, comptes rendus d'essais, portages et secondes implémentations vont dans les
[« issues »](https://github.com/freeKC/VORQALUX/issues). Les problèmes de sécurité passent par le
canal privé décrit dans [SECURITY.md](SECURITY.md), jamais par une « issue » publique. Pour suivre
les versions, surveillez ce dépôt.

## Licence

Licence Apache 2.0 : voir [LICENSE](LICENSE) et [NOTICE](NOTICE). Les composants tiers gardent leur
propre licence (voir [docs/SBOM.md](docs/SBOM.md)). La licence ne donne aucun droit sur le nom
VORQALUX. VORQALUX est un projet ouvert d'[APROGSYS](https://www.aprogsys.com), fourni tel
quel, sans garantie.
