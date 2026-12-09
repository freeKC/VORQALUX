# VORQALUX

*[English version](README.md)*

VORQALUX est un prototype de recherche de transfert de fichiers à sens unique, d'un écran vers une
caméra : un ordinateur affiche une suite d'images, un téléphone la filme, puis reconstruit le
fichier et vérifie son SHA-256, sans aucun autre lien entre les deux appareils.

## Statut

- **Prototype de recherche.** Rien ici n'est un produit, une version livrée ni un format stable.
- **Profils expérimentaux.** Les profils optiques P0, P1, FF1 et FF1-H sont des expériences. Leurs
  formats, paramètres et codes peuvent changer sans préavis. **Ce n'est pas un standard.**
- Les résultats sont peu nombreux, le plus souvent des exécutions uniques sur un portable et un
  téléphone (voir plus bas). Chaque chiffre cité ci-dessous porte l'étiquette de son rapport.
- La documentation détaillée (conception, décisions d'architecture, rapports) est **en français**
  pour l'instant.

## Invariants

Ces contraintes valent pour tout le projet :

- **De l'écran vers la caméra seulement.** Le seul canal est la lumière de l'écran vers la caméra.
- **Aucun canal de retour.** Ni Bluetooth, ni Wi-Fi, ni audio, ni liaison de données USB, ni QR
  code dans l'autre sens.
- **Aucun appairage** entre émetteur et récepteur.
- **Aucun acquittement** (ni ACK ni NACK) : l'émetteur ne sait jamais ce qui a été reçu.
- **Aucun serveur.** Les deux programmes fonctionnent hors ligne ; le récepteur Android ne demande
  pas l'accès au réseau.

Un récepteur qui arrive en retard, perd des images ou ne lit qu'une partie du signal recueille
quand même des symboles utiles, grâce à un code fontaine (RaptorQ, RFC 6330) ; le fichier n'est
accepté que si son SHA-256 correspond au manifeste.

## Chaîne de traitement

```mermaid
flowchart LR
  F[Fichier source] --> C[Chunks, manifeste, arbre de Merkle<br/>vq-content]
  C --> E[Code fontaine RaptorQ<br/>vq-fountain]
  E --> P[Paquets et blocs FF1<br/>vq-wire, vq-fast, vq-softfec]
  P --> S[Ordonnancement<br/>vq-sched]
  S --> R[Modulation et rendu plein écran<br/>vq-phy, apps/desktop]
  R -- lumière seulement --> K[Capture caméra<br/>apps/android]
  K --> D[Détection et démodulation<br/>vq-phy, vq-fast]
  D --> X[Récepteur persistant, décodage<br/>vq-rx]
  X --> O[Fichier, SHA-256 vérifié]
```

## Résultats à ce jour

Les étiquettes sont celles des rapports : **MESURE** (écran réel filmé par un téléphone réel),
**TEST** (exécution logicielle, ici sur le téléphone lui-même), **SIMULATION** (caméra synthétique
ou transport logique, sans canal optique), **NOT RUN** (non fait). Matériel : l'écran d'un
portable Windows (3200 × 2000, 120 Hz) et un Samsung Galaxy S24+.

### Mesuré : écran réel filmé par un téléphone réel (étiquette MESURE)

| Quoi | Résultat | Rapport |
|---|---|---|
| Profil P0, premier transfert physique d'un fichier de 1 Mio | Fichier reconstruit sur le téléphone, SHA-256 identique ; débit utile moyen entre 11,6 et 15,1 Kio/s (durée exacte non tracée) | [M3_physique_essai1.md](docs/reports/M3_physique_essai1.md) |
| Profil P0, transfert de 4 Mio interrompu puis repris | SHA-256 identique après un arrêt forcé et une reprise, aucun chunk vérifié reperdu ; débit faible, causes analysées dans le rapport | [M3_physique_essai2.md](docs/reports/M3_physique_essai2.md) |
| Profil FF1, quatre rafales filmées (fichiers de 24 à 30 Mio), décodées **hors ligne sur le PC** | 4 fichiers sur 4 reconstruits, SHA-256 identique ; 1 303,5 Kio/s utiles au réglage retenu (code 3, rendement 2/3, tenue 8) ; 1 745,4 Kio/s à une tenue 6 expérimentale ; une exécution par réglage, sans statistique | [FF1_seanceB.md](docs/reports/FF1_seanceB.md) |
| Profil FF1, séance courte, téléphone tenu à la main, décodage hors ligne | La capture 1080p reconstruit un fichier de 24 Mio au code 0 (857,3 Kio/s de débit de fichier) ; la capture 4K au code 3 (1 631,1 Kio/s) ; deux signaux différents, deux prises distinctes | [C0_calage.md](docs/reports/C0_calage.md) |
| Profil FF1-H, séance G : une émission continue d'un signal à quatre types (fichier de 512 Kio) filmée par un téléphone tenu à la main dans six modes de capture, l'un après l'autre, décodage **hors ligne sur le PC** ; le registre des critères et des prédictions a été gelé et publié avant tout résultat | Fichier reconstruit, SHA-256 identique, dans cinq modes : 3840 × 2160, 2560 × 1440, 1920 × 1080, 1280 × 720 et 640 × 360 à environ 32 cm (débits de fichier entre 808,4 et 11,9 Kio/s) ; non reconstruit en 1280 × 720 à double distance. Une seconde émission (signal à deux types, fichier de 12 Mio) est reconstruite en 3840 × 2160 (1 401,7 Kio/s) et en 1920 × 1080 (364,3 Kio/s). Le critère préenregistré de plage dynamique large n'est **pas atteint** : la règle d'admission des types n'a pas pu être jugée sur les prises en 1920 × 1080. Une séance, une prise par mode, un seul téléphone : non répliqué, pas deux récepteurs physiques, pas de temps réel | [G_seance.md](docs/reports/G_seance.md) |

### Test logiciel sur le téléphone, caméra arrêtée : pas une réception (étiquette TEST)

| Quoi | Résultat | Rapport |
|---|---|---|
| Budget de calcul du récepteur FF1 sur le téléphone (26 images 4K réelles rejouées, caméra arrêtée : ce n'est pas une réception) | Tient la cadence nominale (4K, 30 images/s, 20 états/s (tenue 6, expérimentale), code 3) avec 4 fils de front sur 4 passes de 60 s ; le téléphone se bride après 2 à 3 minutes ; marge entre ×1,25 et ×1,5 | [FF1_L8_banc_S24.md](docs/reports/FF1_L8_banc_S24.md) |

### Simulations : aucun canal optique (étiquette SIMULATION)

| Quoi | Résultat | Rapport |
|---|---|---|
| Transport logique de 100 Gio avec 10 % de pertes de paquets indépendantes | SHA-256 identique (aucun canal optique) | [T09_logical_100GiB.md](docs/reports/T09_logical_100GiB.md) |
| Session FF1-H à types mêlés : un émetteur, cinq récepteurs synthétiques de la 4K au 640 × 360 | Programme G-C : chacun des cinq récepteurs synthétiques reconstruit le fichier ; aucune mesure physique | [FF1_A5_types_meles.md](docs/reports/FF1_A5_types_meles.md) |

### Non fait (étiquette NOT RUN)

| Quoi | Résultat | Rapport |
|---|---|---|
| Deux récepteurs réels filmant la même émission | Jamais tenté | [MULTIRECEPTEURS_preuves.md](docs/reports/MULTIRECEPTEURS_preuves.md) |

Kio = 1 024 octets. La matrice d'état complète est dans [docs/MATRIX.md](docs/MATRIX.md) ; le
plan de qualification (résultats attendus, non acquis) est dans [BENCHMARK.md](BENCHMARK.md) et
[QUALIFICATION_V3.md](QUALIFICATION_V3.md).

## Ce qui n'existe pas encore

- La réception FF1 en temps réel par la caméra du téléphone (les transferts FF1 ci-dessus ont été
  décodés hors ligne).
- Un transfert simultané vers plusieurs récepteurs physiques.
- Un SDK ou une API de bibliothèque stable.
- Des applications grand public, des versions signées pour la diffusion, des paquets de magasin
  d'applications.
- Un récepteur ou un émetteur Web, une application iOS, d'autres plateformes de bureau pour
  l'émetteur.
- Les notices tierces nécessaires à la diffusion de binaires.
- Une traduction anglaise de la documentation détaillée.

## Organisation du dépôt

| Chemin | Contenu |
|---|---|
| `crates/wire` | CRC32C, Reed-Solomon GF(256), formats de paquets, manifeste |
| `crates/content` | SHA-256 en flux, arbre de Merkle, records, catalogue de recherche |
| `crates/fountain` | adaptateur RaptorQ (crate `raptorq`) |
| `crates/sched` | ordonnancement de l'émission (carrousel P0, états FF1) |
| `crates/phy` | géométrie P0/P1, modulation, détection, démodulation |
| `crates/sim` | canal synthétique écran → caméra |
| `crates/rx` | récepteur persistant : assemblage, magasin sur disque, décodage, fichier final |
| `crates/softfec`, `crates/fast` | blocs LDPC à décision souple ; profil rapide expérimental FF1 / FF1-H |
| `crates/ffi` | pont JNI du récepteur Android |
| `crates/vorqalux-rx` | façade de réception : réexports du récepteur existant, sans code propre ; expérimentale, API 0.x instable, non publiée comme paquet |
| `apps/cli` | outil en ligne de commande `vorqalux` (inspection, simulation, décodage hors ligne, bancs) |
| `apps/desktop` | émetteur Windows `vorqalux-tx` (wgpu, plein écran) |
| `apps/android` | récepteur Android (Kotlin, Compose, Camera2) |
| `lab/` | Optical Lab : workspace séparé de caractérisation du canal écran → caméra |
| `tools/` | scripts et oracle Python indépendant (`tools/sim`) |
| `docs/` | architecture, décisions (`docs/adr`), rapports et leurs pièces (`docs/reports`), SBOM |
| racine | kit de conception d'origine : `DOSSIER.md` (spécification d'origine), `RECHERCHE_V2.md`, `RECHERCHE_V3.md`, `QUALIFICATION_V3.md`, `BENCHMARK.md`, vecteurs de référence (`*_vectors.py`, `fixtures/`), `backlog.csv` (liste de tâches initiale, non tenue à jour) |

Point d'entrée : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) ; [DOSSIER.md](DOSSIER.md) est la
spécification d'origine à laquelle il renvoie.

## Compiler et tester

Les commandes ci-dessous sont celles consignées dans le dépôt. Cet instantané public n'a **pas**
été recompilé sur une machine vierge : ce sont des points de départ.

- `tools/env.sh` configure la chaîne d'outils **de la machine de développement d'origine**
  (chemins Windows écrits en dur). Il ne fonctionnera pas tel quel ailleurs : installez votre
  propre chaîne Rust (le workspace déclare `rust-version = "1.85"`), un JDK 17, le SDK et le NDK
  Android. Certains scripts, tests et rapports contiennent aussi des chemins absolus de cette
  machine.
- Workspace Rust (racine du dépôt) : `cargo test --locked --workspace --exclude vorqalux-desktop`.
  Le paquet exclu est l'émetteur (`apps/desktop`), qui vise Windows ;
  [docs/MATRIX.md](docs/MATRIX.md) consigne la même commande avec l'ancien nom de ce paquet
  (`vorqalux-tx`, désormais le nom de la crate façade d'émission et du binaire de l'émetteur).
- Optical Lab : workspace séparé, voir [lab/README.md](lab/README.md).
- Récepteur Android : voir [apps/android/README.md](apps/android/README.md)
  (`./gradlew assembleDebug`, `./gradlew testDebugUnitTest` ; bibliothèques natives construites
  par `tools/build-android-libs.sh`).
- Oracles du kit (bibliothèque standard Python) : `python reference_vectors.py --check`,
  `python research_vectors.py --check`, `python v3_vectors.py --check`.
- Les scripts shell ont été écrits pour Git Bash sous Windows et exécutés avec lui. Dans cet
  instantané, `gradlew` et les scripts `.sh` qui commencent par `#!` sont marqués exécutables.
  `crates/ffi/tools/arm-measure.sh` a des fins de ligne CRLF et ne s'exécutera pas tel quel sous
  un shell Unix.
- Les fins de ligne sont mêlées (LF et CRLF) et `.gitattributes` interdit toute conversion : ne
  les normalisez pas, certains fichiers sont comparés octet pour octet.

## À propos de cet instantané

- Ce dépôt est un instantané sans historique. Les identifiants de commit cités dans les rapports
  renvoient à l'historique de développement privé.
- Certains fichiers de développement ne sont pas publiés (notes de travail internes, binaires,
  quelques images) : les liens qui y mènent dans les rapports sont donc cassés. Les binaires
  pourront être publiés plus tard comme « Releases » GitHub, avec leurs notices.
- Quelques fichiers ont été retouchés pour cet instantané : le numéro de série adb du téléphone
  de test est remplacé par le libellé `S24PLUS-A`, un nom de compte local par `utilisateur`, et une
  phrase de `RECHERCHE_V3.md` a été raccourcie. Les `Cargo.toml` de paquet sont publiés tels quels.
- `SHA256SUMS.txt`, à la racine, liste le kit de conception d'origine. Dans cet instantané, les
  lignes des fichiers non publiés ont été retirées et la ligne de `RECHERCHE_V3.md` (retouché)
  correspond au fichier publié : `sha256sum -c SHA256SUMS.txt` passe ; les rapports qui citent
  « 15/15 » se rapportent à l'arbre privé.
- Les empreintes de sources citées dans les rapports du banc S24 (`docs/reports/FF1_L8_banc_S24.md`
  et ses pièces), dans le registre gelé de la séance G (`docs/reports/data/g_seance/registre_G.json`)
  et dans d'autres rapports ont été calculées sur des révisions privées antérieures : les sources
  ont changé depuis (champ `license` des manifestes de paquet, typographie des commentaires et des
  chaînes affichées) ; ces empreintes ne se retrouvent donc pas à partir de cet instantané.

## Licence

Licence Apache 2.0 : voir [LICENSE](LICENSE) et [NOTICE](NOTICE). Les composants tiers gardent
leur propre licence (voir [docs/SBOM.md](docs/SBOM.md)). La licence n'accorde aucun droit sur le
nom « VORQALUX ».

## Signaler un problème

- Anomalies et questions : ouvrez une « issue » sur ce dépôt.
- Vulnérabilités de sécurité : signalez-les en privé, voir [SECURITY.md](SECURITY.md).
