# M2, P0 synthétique : bilan T01–T09 et T14

Date d'exécution : 2026-12-02. Machine de développement : Windows 11 Pro, 32 threads logiques,
Rust 1.100.1 (MSVC). Commandes lancées depuis la racine du dépôt après
`source tools/env.sh` (Git Bash).

**Tout ce qui suit est un résultat de SIMULATION** (canal optique synthétique `vq-sim`, ou
transport logique sans optique) ou de tests unitaires/d'intégration. Aucun chiffre n'est une
mesure sur un écran ou une caméra réels ; les tests matériels T10–T13 ne sont pas couverts par
ce jalon.

## Tableau de synthèse

| Test | Critère (DOSSIER §12) | Commande exacte | Résultat obtenu | Statut |
|---|---|---|---|---|
| T01 wire | vecteurs Rust = Python octet pour octet ; parseurs sans panique | `cargo test -p vq-wire --test fixtures --test properties` ; `python reference_vectors.py --check` ; `python research_vectors.py --check` ; `python v3_vectors.py --check` | 7 + 5 tests OK ; les 3 oracles Python : PASS | PASS |
| T02 RS | 18 erreurs, 36 effacements corrigés ; jamais de CRC invalide accepté au-delà | `cargo test -p vq-wire --test rs_t02` | 10 tests OK | PASS |
| T03 Haar | 16 combinaisons B,H,V,D inversées, moyenne exacte | `cargo test -p vq-phy --lib haar` | 4 tests OK (16 états = fixture V1, 65 536 états récursifs) | PASS |
| T04 projection | marqueurs localisés, orientation, 4 voies décodées sans bruit | `cargo test -p vq-phy --test demod_t04` | 3 tests OK (72/72 paquets, perspective, 4 rotations) | PASS |
| T05 dégradé | B seule reconstruit le fichier ; B+H+V+D apporte des paquets distincts ; détails illisibles → B termine | `cargo test -p vorqalux --test t05_optical` ; variante 1080p : `cargo test -p vorqalux --release --test t05_optical -- --ignored --nocapture` | voir §T05 | PASS (simulation) |
| T06 sans ACK | aucun socket / permission INTERNET ; émetteur hors réseau | `cargo test -p vorqalux --test t06_no_network` | volet statique : 3 tests OK (Cargo.lock sans crate réseau, aucun usage des sockets de `std` dans `crates/` et `apps/`, pas de manifeste Android déclarant INTERNET ; aucun manifeste Android n'existe encore) | PASS (statique) ; volet dynamique NOT RUN |
| T07 reprise | arrêt du RX à 15/60/95 %, kill du processus, relance : chunks vérifiés conservés, SHA identique | `cargo test -p vorqalux --test t07_resume` ; avec 10 % de pertes : `cargo test -p vorqalux --release --test t07_resume -- --ignored --nocapture` | voir §T07 | PASS (simulation logique) |
| T08 asynchrone | 20 offsets, pertes 10–30 % et rafales : taux de réussite, p95 | `cargo test -p vorqalux --release --test t08_async -- --ignored --nocapture` | 120/120 runs terminés, SHA exact ; rapport `research/reports/T08_logical.md` | PASS (simulation logique) |
| T09 taille | 1 Gio et 10 Gio logiques sans lecture intégrale en RAM | `cargo test -p vorqalux --release --test t09_volume -- --ignored --nocapture` ; `VQ_T09_GIB=10 cargo test …` (même commande) | 1 Gio : PASS, 177,6 s, pic RSS 27,7 Mio ; 10 Gio : PASS, 1614,7 s, pic RSS 29,5 Mio ; rapports `T09_logical_1GiB.md`, `T09_logical_10GiB.md` | PASS (simulation logique) ; 100 Gio NOT RUN |
| T14 adversarial | bloc corrompu, faux manifeste, taille excessive, conflits : jamais de fichier final incorrect | `cargo test -p vorqalux --test t14_adversarial` ; attaque lourde : `cargo test -p vorqalux --release --test t14_adversarial -- --ignored --nocapture` ; niveau symbole : `cargo test -p vq-rx --test adversarial` | voir §T14 | PASS |

## T05 : boucle optique synthétique complète

Chaîne réellement exécutée : `TxSession` → `Broadcaster` (tenues 6/3 à 60 Hz) → `Modulator` →
écran `vq-sim` (réponse des pixels, rafraîchissements manqués) → caméra `vq-sim` à horloge
indépendante (29,97 i/s, gigue, dérive, pertes et doublons d'images, rolling shutter, exposition
intégrée, homographie, flou, bruit) → `Demodulator` → `Receiver` → fichier final, SHA-256 relu.
Préréglage `typical` de `vq-sim` (ordres de grandeur non calibrés sur un matériel), graine 5.

| Cas | Écran = capteur | Fichier | Temps simulé | Captures | Paquets CRC valides B/H/V/D | Fragments nouveaux B/H/V/D | Statut |
|---|---|---|---:|---:|---|---|---|
| B seule | 960×540 | 49 152 o (C = 1, K = 1024) | 48,52 s | 1441 | 25 651 / 0 / 0 / 0 | 8208 / – / – / – | PASS, SHA exact |
| B+H+V+D | 1280×720 | 49 152 o | 24,36 s (borne inf. de B seule : 48,5 s) | 722 | 12 756 / 5721 / 2521 / 11 668 | 115 / 4012 / 418 / 3766 | PASS, SHA exact |
| B+H+V+D, flou σ = 1,5 px | 960×540 | 49 152 o | 56,42 s | 1678 | 27 017 / 0 / 4 / 0 | 9349 / 0 / 1 / 0 | PASS, SHA exact |
| B seule (1080p) | 1920×1080 | 826 432 o (C = 4, K = 1025) | 231,10 s | 6850 | 121 404 / 0 / 0 / 0 | 32 838 / – / – / – | PASS, SHA exact |
| B+H+V+D (1080p) | 1920×1080 | 826 432 o | 48,52 s | 1441 | 25 468 / 24 503 / 24 613 / 24 986 | 8204 / 8268 / 8264 / 8256 | PASS, SHA exact |
| B+H+V+D, flou σ = 2,5 px (1080p) | 1920×1080 | 826 432 o | 231,20 s | 6853 | 118 034 / 4151 / 2566 / 0 | 30 833 / 1544 / 1108 / 0 | PASS, SHA exact |

Lecture :

- B seule reconstruit le fichier dans tous les cas, y compris quand les détails sont émis mais
  illisibles (960×540, σ = 1,5 : 4 paquets de détail valides sur toute la session).
- Avec C = 4, les quatre voies démarrent à des offsets distincts (floor(lane·C/4)) et chacune
  apporte environ un quart des fragments nouveaux : 48,5 s au lieu de 231,1 s (×4,8).
- Avec C = 1, toutes les voies démarrent au même bloc et H, V, D émettent exactement le même flux
  à la même cadence : seule la voie la plus rapide apporte des fragments nouveaux à un instant
  donné (gain ×2 seulement, borné par la cadence 20 Hz des détails). Comportement conforme à
  l'ordre P0 normatif (DOSSIER §7.1 : « pour C très petit, les voies peuvent se chevaucher »).
- Non-régression de B (critère RECHERCHE_V2 §8, ≤ 10 %) : à 1080p, σ = 2,5, B avec détails actifs
  termine en 231,20 s contre 231,10 s pour B seule. À 960×540 avec σ = 1,5, comparaison appariée
  (même fichier `small.bin` de 49 152 octets, même canal, même graine 5) :
  `vorqalux sim small.bin --store st --preset typical --lanes b --seed 5 --blur 1.5 --screen 960x540 --resolution 960x540`
  termine en 49,02 s (567 échecs RS sur B) et la même commande avec `--lanes bhvd` en 52,12 s
  (910 échecs RS sur B) : **+6,3 %** pour B quand des détails illisibles sont émis sur des
  macro-cellules de ≈ 3,4 pixels capteur. Le run du test (autre contenu de fichier) a duré
  56,42 s ; sans référence B seule appariée pour ce contenu, il indique seulement que l'écart
  varie d'un run à l'autre. Observation de simulation sur un seul couple de graines, à confirmer
  par une campagne multi-graines puis sur matériel.

## T07 : reprise après arrêt brutal du processus

Le binaire `vorqalux logical` est lancé en sous-processus ; `--kill-at P` appelle
`std::process::abort()` dès que P % des chunks sont vérifiés (aucun destructeur, aucune
fermeture du magasin). Un cas supplémentaire tue le processus de l'extérieur (`Child::kill`).
Relance avec un autre offset et une autre graine. Fichier de 20 chunks (5 241 646 octets).

| Arrêt | Pertes | Chunks vérifiés avant l'arrêt | Conservés à la relance | Fin | SHA final |
|---|---|---:|---:|---|---|
| `--kill-at 15` | 0 % | 3/20 | 3 | PASS | identique |
| `--kill-at 60` | 0 % | 12/20 | 12 | PASS | identique |
| `--kill-at 95` | 0 % | 19/20 | 19 | PASS | identique |
| kill externe | 0 % | 12/20 annoncés (profil test) ; 9/20 (release) | ≥ annoncés | PASS | identique |
| `--kill-at 15/60/95` | 10 % | 3/20, 12/20, 19/20 | 3, 12, 19 | PASS | identique |

Aucun fichier `final/` n'existe après l'arrêt ; la relance retrouve la session par son
manifest_id (`resumed = true`).

## T08 : offsets et pertes (transport logique)

Rapport complet : `research/reports/T08_logical.md` (commande, paramètres, valeur de chaque run).
Fichier de 8 chunks, budget 40 cycles, 20 offsets, graines appariées.

| Voies | Pertes | Réussite | Médiane (cycles) | p95 (cycles) |
|---|---|---|---:|---:|
| B | indépendantes 10 % | 20/20 | 2,90 | 2,97 |
| B | indépendantes 30 % | 20/20 | 21,45 | 21,87 |
| B | rafales 20 % (moy. 160 paquets) | 20/20 | 1,78 | 1,90 |
| B+H+V+D (cadences P0) | indépendantes 10 % | 20/20 | 0,45 | 0,48 |
| B+H+V+D (cadences P0) | indépendantes 30 % | 20/20 | 2,21 | 2,36 |
| B+H+V+D (cadences P0) | rafales 20 % | 20/20 | 0,29 | 0,33 |

Le coût dominant est la fragmentation V1 (8 fragments par symbole : (1−p)^8 = 5,8 % de symboles
complets par visite à 30 % de pertes) combinée à l'éviction des fragments partiels par le LRU
d'assemblage borné du récepteur entre deux visites d'un bloc (compteur `fragments_evicted`).

## T09 : volume logique

| Taille | C | Statut | Slots de B | Transport | Débit (simulation logique) | Pic RSS |
|---|---:|---|---:|---:|---:|---:|
| 1 Gio | 4096 | PASS, SHA identique | 134 529 056 (3,00 cycles) | 165,2 s | 6,2 Mio/s | 27,7 Mio |
| 10 Gio | 40 960 | PASS, SHA identique | 1 345 319 504 (3,00 cycles) | 1602,6 s | 6,4 Mio/s | 29,5 Mio |

Méthode RSS : compteur `PeakWorkingSet64` du processus lu par PowerShell à la fin du run (le
code n'utilise pas `unsafe`, l'appel direct à `GetProcessMemoryInfo` est donc exclu). Le pic
de RSS ne croît pas avec la taille (×10 de données, +1,8 Mio). 100 Gio : NOT RUN (disque `D:`
insuffisant : ~57 Go libres au départ, il faudrait ~215 Go).

## T14 : adversarial

Tests de bout en bout côté paquets V1 (vraie `TxSession`, mot de code RS + CRC complet, pilote
de réception de la CLI qui confirme automatiquement le manifeste) :

- faux manifeste au SHA-256 menteur (racine Merkle exacte) : les 3 chunks sont prouvés, la
  finalisation échoue (`FinalHashMismatch`), aucun fichier publié ;
- faux manifeste à racine Merkle menteuse : échec Merkle, aucun chunk VERIFIED, aucun fichier ;
- tag menteur et manifeste à champ réservé non nul : rejetés, aucune session créée ;
- bloc corrompu à CRC valide (symbole altéré, CRC/RS recalculés) : échec Merkle à la
  reconstruction, bloc jamais VERIFIED, aucun fichier ;
- attaque lourde (toutes les sources du bloc 0 altérées, ×3, avant la vraie diffusion) :
  8200 conflits de fragments, 1025 symboles en quarantaine d'assemblage, 181 échecs FEC ; le
  transfert se termine après 5 cycles avec le SHA exact ;
- taille excessive (manifeste de 200 Gio, puis limite abaissée à 512 Kio) : refus
  (`manifests_too_large`), aucun répertoire de session.

## Micro-mesures (`vorqalux bench`, release, une exécution)

Commande : `vorqalux bench --prepare-mib 32 --reps 5`. Valeurs médianes sur cette machine :
préparation SHA-256 + Merkle 755 Mio/s (fichier de 32 Mio, cache disque chaud) ; plan RaptorQ
K = 1026 : 1,7 ms ; encodeur de bloc (plan en cache) 0,43 ms ; 2048 symboles de réparation
0,78 ms ; décodage RaptorQ avec 10 % de réparations 2,2 ms ; RS(96,60) 726 000 encodages/s,
114 000 décodages/s à 18 erreurs ; rendu du canvas 0,21 ms ; capture simulée 1080p 12,5 ms
(idéal) / 24,4 ms (typique) ; démodulation 1080p 2,5–2,6 ms (tuiles en parallèle), 9,1–9,4 ms
(séquentiel), 72/72 paquets.

## Contrôles du workspace (2026-12-02)

| Contrôle | Résultat |
|---|---|
| `cargo test --workspace` avant ajout de la CLI | 309 tests OK, 0 échec, 6 ignorés |
| `cargo test --workspace` final (profil de test) | 340 tests OK, 0 échec, 11 ignorés (dont `vorqalux` : 31 OK, 5 ignorés, exécutés à part en `--release` : tous OK) |
| `cargo clippy --workspace --all-targets -- -D warnings` | aucun avertissement |
| `cargo fmt -p vorqalux -- --check` | conforme |
| `cargo fmt --all -- --check` | écarts dans `crates/content` et `crates/fountain` (crates d'autres agents, non modifiées ici) |
| `cargo build --release -p vorqalux` | OK |

La variante 1080p de T05 a été exécutée deux fois (avant et après l'ajout du contrôle de
non-régression) avec des valeurs identiques : la simulation est déterministe à graine fixée.

## Limites connues

- Les préréglages `ideal`, `typical`, `harsh` de `vq-sim` sont des ordres de grandeur, non
  calibrés sur le Galaxy S24+ ni sur les écrans disponibles ; le passage au matériel (M3) peut
  invalider les conclusions T05.
- `decode-frames` dérive les horodatages d'une cadence déclarée ; les PNG exportés sont des
  images d'écran parfaites (pas de caméra).
- Le transport logique n'est pas cadencé : les « secondes » de T08 sont une conversion au rythme
  nominal P0 (1 slot de B = 1/180 s), et avec `--workers > 0` la boucle de paquets continue
  pendant les décodages (d'où `--workers 0` dans T08/T09).
- En profil de test (`cargo test` sans `--release`), le décodage RaptorQ est très lent (assertions
  de débogage de la crate `raptorq`) : les variantes avec pertes, l'attaque lourde, T08 complet,
  T09 et T05 1080p sont `#[ignore]` et ont été exécutées en `--release` (commandes ci-dessus).
- T06 dynamique (émetteur et récepteur réels déconnectés de tout réseau, APK) : NOT RUN.
- T10, T11, T12, T13 (matériel, endurance, interface, deux récepteurs) : NOT RUN, hors jalon M2.
- 100 Gio logique : NOT RUN (espace disque).
