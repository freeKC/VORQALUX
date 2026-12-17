# FF1 lot A5 : sessions à types mêlés (révision FF1-H, « 8-MR »), usage, tests, SIMULATION

Date : 2026-12-06. Conception : ADR 0012, « Révision FF1-H : sessions à types mêlés (8-MR) » ;
registre de G provisoire : ADR 0013, révision après C0. Pièces : `research/reports/data/ff1_A5/`
(bilans de l'essai croisé, un jeu par programme).

Étiquettes : **TEST** (exécution sur le PC), **SIMULATION** (caméra synthétique `vq-sim`, non
calibrée), **CALCUL**, **NOT RUN**. **Aucune mesure** : rien n'a été filmé, rien n'a tourné sur le
téléphone. Les débits ci-dessous sont des débits de la chaîne logicielle face à une caméra
synthétique ; ils ne prédisent aucune marge physique (ADR 0013, D-k5).

## 0. Résumé

- Un émetteur unique (`vorqalux-tx send --profile fast --program …`) alterne, état par état,
  jusqu'à 6 types (cellule de 2, 3, 4, 6, 8 ou 12 px ; code 0 à 3) selon une table `T` de
  période 16, 32 ou 64. Tous les types portent des symboles neufs du MÊME fichier ; une
  session à un type reste FF1 octet pour octet (vecteurs figés, empreintes, flux de
  l'application identiques au binaire d'avant A5 ; sur la capture RÉELLE F-r3, sorties de
  `fast-decode` et empreintes du rejeu natif identiques, § 3).
- Chaque récepteur décode les types qu'il lit et reconstruit le fichier ; le type le plus
  robuste suffit seul. Aucun canal retour : le programme est fixé avant l'émission.
- Essai croisé en pleine résolution (écran 3200 × 2000, M = 20, tenue 6, vrai émetteur hors
  écran → caméras synthétiques → `fast-decode`) : **PASS en SIMULATION pour G-A, G-C et P-C**
  (republié le 2026-12-06 avec le binaire final, colonnes « 4 marqueurs » corrigées : § 4).
  G-C est reconstruit par les cinq récepteurs de l'échelle, de 4K de près (0,95) à 640 × 360
  (0,158, cellule de 8 px seule, fichier en 41,2 s au flou 0 et 44,1 s au flou 0,4). Plage
  dynamique SIMULATION de G-C (NET D5) : **P = 759,4 / 11,3 = 67,0** en types lus (E1 → E5'),
  égale à la prédiction du registre ; en types ADMIS par D-k2 (sans la clause (a)), 67,0 au flou
  0 mais **7,2 au flou 0,4** (E1 → E4) : en 640 × 360, c8:0 y perd 60 blocs sur 1 089 sur les
  états vus sur 4 marqueurs (borne de Clopper-Pearson 0,0679 > 2 %), type REFUSÉ. G-A : P = 4,4
  sans égaliseur, 1,0 avec (types lus et admis ; § 4, limite 1).

## 1. Usage

**Émission d'un programme** (plan de séance ; écran réel, carrousel continu, journal exigé) :

```text
vorqalux-tx send G-A.bin --profile fast --program "c2:3x10,c2:0x6" --hold 6 --module 20 \
    --loop --txlog G-A_txlog.jsonl --report G-A_report.json
vorqalux-tx send G-C.bin --profile fast --program "c2:3x4,c2:2x3,c4:3x4,c8:0x5" --hold 6 \
    --module 20 --loop --txlog G-C_txlog.jsonl --report G-C_report.json
```

Grammaire : entrées `c<cellule>:<code>x<nombre>` séparées par des virgules, somme 16, 32 ou 64,
6 types au plus. Refus avant toute préparation (code 2) : programme mal formé, type répété,
cellule hors {2, 3, 4, 6, 8, 12}, code hors du jeu admis, type sans bloc sur l'écran RÉEL
(à M = 20, c8:0 de G-C n'a aucun bloc en 1920 × 1080 et c12 aucun en 2560 × 1440 : CALC § 9 ;
les deux en ont sur l'écran 3200 × 2000 du registre), `--program` avec `--code`, `--cell` ou `--single-pass`. La commande affiche par type B,
m, S, NET D5 et la table `T`. Tenue 6 (20 états/s à 120 Hz) : cadence du registre, marquée
EXPÉRIMENTALE par l'émetteur. L'émission doit rester continue, sans relance, pendant toutes les
prises d'un programme (critère de G, point 1) et durer moins que le rebouclage des ESI
(166 min pour G-C, 2 338 min pour G-A).

**Durée de rafale conseillée par récepteur** (registre de G, `apres_c0_registre.out` § 6 ; la
SIMULATION ne la contredit pas) :

| Programme | E1 4K de près | E2 1440p | E3 1080p | E4 720p | E5' 640 × 360 / E5 | E6 |
|---|---|---|---|---|---|---|
| G-A (12 Mio) | 13 s | - | 54 s | 20 s (point négatif) | - | - |
| G-C (512 Kio) | 17 s | 20 s | 58 s | 58 s | 58 s | 20 s (point négatif) |

En SIMULATION (essai republié, § 4), le plus long est G-C en 640 × 360 : fichier en 41,2 s
(flou 0) et 44,1 s (flou 0,4 ; 44,9 s sans égaliseur), dans les 58 s ; G-A en 1080p sans
égaliseur (c2:0 seul) : 38,1 s, et 39,1 s avec `--types exclude-densest`, dans les 54 s.

**Décodage par récepteur** (hors ligne, configuration du registre) :

```text
vorqalux fast-decode --capture <prise> --out <dossier> --expect-sha256 <SHA> --neighbor-eq    # verdict
vorqalux fast-decode --capture <prise> --out <dossier2> --expect-sha256 <SHA>                 # publié, sans égaliseur
vorqalux fast-decode --capture <prise E3> --out <dossier3> --expect-sha256 <SHA> --neighbor-eq \
    --types exclude-densest                                                                   # condition 5
ff1-labreplay ff1-run --capture <prise E1> --file <fichier> --txlog <journal> --out <dossier4> \
    --codes affiche                                                                           # GMI par type
```

Options du récepteur : `--types all|exclude-densest|robust|c8:0,c12:3`, `--skip-policy on|off`
(coupée par défaut hors ligne), `--resume` (reprise du magasin d'une prise précédente, exige
`--expect-sha256` ou `--tag`). Sorties : `types.csv` (17 colonnes du § 4.6), section « types » de
`summary.txt`, clé `types` de `summary.json`, colonne `type` en dernier dans `etats.csv`
(session mêlée seulement). `ff1-run` : colonne `type` en dernier dans ses CSV (session mêlée
seulement), `types_rejeu.csv` (GMI par type) et `suite_blocs.csv` (format commun de
`ff1-complete` : `pose,etat,couche,blocs_emis,blocs_decodes`).

**Essai croisé** : `research/tools/ff1h_croise.sh --work <dossier neuf> --program G-A|G-C|P-C
[--blurs "0 0.4"] [--ff1-run]` (bilan : `research/tools/ff1h_croise_bilan.py`). Disque : 6,4 Mo par état
émis plus le plus gros jeu filmé ; refus sous 6 Go libres restants.

## 2. Ce que livre le lot (numéros du tableau du § 7 de la révision FF1-H)

| N° | Livré |
|---|---|
| 1 | `ff1/program.rs` : grammaire, disposition § 1.2 (vecteurs G-A, G-C, P-A, P-C ; 20 000 programmes identiques à la fonction Python versée), table `T`, drapeaux, capacité sur l'écran réel |
| 2 | Bandeau : `FLAG_MIXED`, période sur les bits 2-3, refus `ReservedFlags`, `session_key` |
| 3 | π partagée (`Arc`), `Ff1GeometryCache` (6), cellules {2, 3, 4, 6, 8, 12} (A5-2) |
| 4 | Carrousel à N types (compteur d'ESI partagé, un tourniquet par type, tour initial tiré du compteur), producteur `with_program` |
| 5 | Type par observation ; un état ne mêle jamais deux types |
| 6 | Front : clé de session aux six appels, table `T` et contestation, géométrie par observation, registre du recalage par cellule, filtre de types (`ff1/types.rs`) |
| 6 bis | Rendu `new_typed` / `render_typed` |
| 7 | Un décodeur par cellule (étalonnage et égaliseur communs aux codes), cache LDPC par type, politique de saut |
| 8 | Temps réel : front, saut activé, quatre comptes nouveaux |
| 9 | `vq-rx` : test d'ingestion à deux `m` (aucun code changé) |
| 10 | `vorqalux-tx` : `--program`, journal (`program`, `type_index`, `cell`, `code`), hors écran `--verify` |
| 11 | `fast-decode --types`, `--skip-policy`, `--resume`, `types.csv` |
| 12 | `fast-logical --program --rx-types --type-block-loss --rx-gap-states --tx-relaunch-after` ; `fast-synth --program`, plusieurs caméras sur un signal |
| 13 | Tests : `ff1_mixed.rs`, `ff1_hostile.rs`, `ff1h_e2e.rs`, `ff1_run.rs` (§ 3) |
| 14 | `ff1-labreplay ff1-run` sur une capture à types mêlés (rejeu par cellule, étalonnage figé commun aux codes de la cellule comme le produit) |
| 15 | `research/tools/ff1h_croise.sh` et `research/tools/ff1h_croise_bilan.py` |
| 16 | `FF1_L3_format.md` § 2.1, 2.2, 2.9 et § 3 ; `ARCHITECTURE.md` § 3.4 et 3.7 ; précisions du lot A5 à la fin de l'ADR 0012 ; ce rapport |

## 3. Tests (TEST et SIMULATION)

Tout est lancé sur ce PC (2026-12-06), machine partagée ; décomptes relevés dans les journaux.

| Commande | Réussis / échecs / ignorés |
|---|---|
| `cargo test --workspace --offline -j 8 -- --test-threads=8` | 835 / 0 / 18 après les corrections de la relecture (§ 6) ; 829 / 0 / 18 avant elles (avant A5 : 750 / 0 / 17 ; le seul ignoré nouveau est le transfert de 100 Mio, lancé à la main à l'étape 4) |
| `cargo test --offline -j 8 --release --manifest-path crates/fast/labreplay/Cargo.toml -- --test-threads=8` | 12 / 0 / 0 (dont `mixed_session_is_replayed_type_by_type`) |
| `cargo clippy … -D warnings` sur `vq-fast`, `vq-sched`, `vq-rx`, `vorqalux`, `vorqalux-tx` (étapes 1 à 5) | propre ; `ff1-labreplay` : propre dans les fichiers du lot (7 alertes anciennes dans `ff1.rs` et `ff1edge.rs`, non touchés) |
| `cargo fmt --check` (paquets touchés) | propre |
| `research/tools/ff1h_croise.sh --program G-C --blurs "0 0.4" --ff1-run` | PASS (SIMULATION, 2 413 s, binaire d'avant la correction des colonnes « 4 marqueurs ») ; **republié** le 2026-12-06 avec le binaire final (`--no-build`) : PASS (SIMULATION ; arrêté par le système après E3, environ 25 min ; E4 et E5' repris sur la même émission, 1 872 s ; `data/ff1_A5/LISEZMOI.md`) |
| `research/tools/ff1h_croise.sh --program G-A --blurs "0 0.4" --ff1-run` | PASS (SIMULATION, 1 206 s, binaire d'avant la correction) ; **republié** avec le binaire final : PASS (SIMULATION, 1 706 s) |
| `research/tools/ff1h_croise.sh --program P-C --ff1-run` | PASS (SIMULATION, 524 s, binaire d'avant la correction) ; **republié** avec le binaire final : PASS (SIMULATION, 702 s) |
| Identité hors ligne sur la capture RÉELLE F-r3 (séance B, 932 images 4K) : `vorqalux fast-decode --capture …/F-r3/capture/s1_F-r3_143150 --expect-sha256 8c12a893… [--neighbor-eq]`, binaire d'avant A5 contre binaire corrigé (release), comparaison `work/a5/scripts/cmp_decode.py` | REJEU : PASS des deux côtés ; `codes.csv` identique octet pour octet ; `etats.csv` 621 / 621 et `images.csv` 932 / 932 lignes, 0 différence hors durées ; `progression.csv` et `summary.txt` identiques hors durées et chemins ; avec et sans `--neighbor-eq` (critère du § 7 de la révision) |
| Rejeu natif strict de l'extrait F-r3 (images 300 à 326) : `vq_ffi_fast_replay --config '{"accept":"first","fingerprint":true,"input_queue":64,"degrade":false}' --free --expect-decode 5062269c… --expect-blocks cb677edb… --expect-states 17 --expect-blocks-decoded 1003` (release) | REJEU : code 0 ; `empreinte_decodage` et `empreinte_blocs` IDENTIQUES, 17 états, 1 003 / 1 003 blocs |

Tests du lot, par fichier : `program.rs`, `types.rs`, `banner.rs`, `geometry.rs`, `front.rs`,
`assemble.rs` (unitaires et propriétés) ; `crates/fast/tests/ff1_mixed.rs` (9 : sessions de 2 et 4
types, image à cheval c2 / c12, 10 000 états, saut, étalonnage par cellule, temps réel = hors
ligne, identité à un type avec HEAD) ; `ff1_hostile.rs` (7 nouveaux : type inconnu, drapeaux
incohérents, type contraire à `T`, deux types dans un état, alternance forgée, dix types forgés,
rotation forgée de types dans un résidu) ;
`crates/sched` (carrousel : ESI jamais répétés, couverture par type, critère (e), relance,
`save_state`, identité à un type) ; `crates/rx/tests/ff1_transport.rs` (deux `m`) ;
`apps/desktop` (`--program`, refus en code 2 dont `--single-pass`, émission hors écran mêlée
relue, `--cell 6|8|12` validé sur l'écran réel) ; `apps/cli/tests/ff1h_e2e.rs` (12 dont 1
ignoré : G-A, G-C, P-C en simulation logique avec `vq-rx` réel, reprise, relance, critère (e),
deux caméras sur un signal, programme à 4 cellules, cellules de 4, 8 et 12 px en caméra, battement
à 15, 30 et 60 i/s) ; `labreplay/tests/ff1_run.rs` (session mêlée, caméra identité et caméra
dégradée, concordance avec `fast-decode`).

## 4. Résultats de SIMULATION par récepteur (essai croisé, pleine résolution)

**Republiés le 2026-12-06** (lot G0) avec le binaire final : colonnes « 4 marqueurs » de
`types.csv` à la définition corrigée (§ 6 : états décodés dont toutes les observations viennent
d'images à 4 marqueurs, critère par image de l'ADR 0013 D-k2, sans condition sur les cellules
observées), plus le diff du critère (e) (carrousel et états inchangés). Binaires, commandes,
reprise de G-C : `research/reports/data/ff1_A5/LISEZMOI.md`. Les chiffres publiés au commit
`4c47c51` (binaire d'avant la correction) sont remplacés ; ce qui a changé est dit à la fin de
chaque programme. **Réserve en tête de tout chiffre** : la caméra synthétique est trop clémente
avec l'égaliseur (§ 5, limite 1) ; ces admissions ne prédisent pas celles de la séance G.

Écran 3200 × 2000, M = 20, tenue 6 (19,97 à 20,00 états/s mesurés par le récepteur), caméras à
30 i/s, toutes depuis le début de la même émission, l'une après l'autre. Verdict avec
`--neighbor-eq` ; « types lus » : au moins un bloc et pertes ≤ 10 % ; « admis » : règle D-k2 de
l'ADR 0013 SANS sa clause (a) (R / GMI, lue seulement sur E1 par `ff1-run`) : pertes ≤ 10 % et
borne haute de Clopper-Pearson à 95 % des pertes des états vus sur 4 marqueurs ≤ 2 %, sur au
moins 300 blocs, sinon « non jugeable » ; « refusé » : non lu, ou lu avec au moins 300 blocs et
une borne > 2 %. D = somme des NET D5 des types comptés (lus ou admis). Chaque émission tire son
compteur initial : les états vus diffèrent d'un essai à l'autre.

**G-C** (`c2:3x4,c2:2x3,c4:3x4,c8:0x5`, 512 Kio, 1 200 états émis ; « flou 0 / flou 0,4 », une
seule valeur quand les deux flous donnent la même) :

| Récepteur | Échelle | Statut | Fichier en (débit de fichier) | Types lus | D lus (Kio/s) | Types admis D-k2 | D admis | Sans égaliseur : types lus, D lus (D admis) |
|---|---|---|---|---|---|---|---|---|
| E1 3840 × 2160 | 0,95 | PASS | 0,7 s (731,6 Kio/s) | c2:3, c2:2, c4:3, c8:0 | 759,4 | les quatre | 759,4 | les quatre, 759,4 (759,4) |
| E2 2560 × 1440 | 0,633 | PASS | 0,7 s | les quatre | 759,5 | les quatre | 759,5 | les quatre, 759,5 (759,5) |
| E3 1920 × 1080 | 0,475 | PASS | 0,7 s | les quatre | 760,1 | les quatre | 760,1 | c2:2, c4:3, c8:0, 359,8 (359,8) / c4:3, c8:0, 105,5 (105,5) |
| E4 1280 × 720 | 0,317 | PASS | 4,7 s (109,7 Kio/s) | c4:3, c8:0 | 105,5 | c4:3, c8:0 | 105,5 | les mêmes, 105,5 (105,5) |
| E5' 640 × 360 | 0,158 | PASS | 41,2 s (12,4 Kio/s) / 44,1 s (11,6 Kio/s) | c8:0 | 11,3 | **c8:0 / aucun** | **11,3 / 0** | c8:0, 11,3 (11,3 / 0) |

Par type (décodage du verdict ; « 4 marqueurs » : blocs perdus / blocs des états vus sur 4
marqueurs ; borne : Clopper-Pearson unilatérale à 95 %) :

| Récepteur | Type | Blocs décodés / affichés | Pertes | 4 marqueurs | Borne | D-k2 |
|---|---|---|---|---|---|---|
| E1 | c2:3 | 5 015 / 5 015 | 0 % | 0 / 5 015 | 0,0006 | admis |
| E1 | c2:2 | 3 840 / 3 840 | 0 % | 0 / 3 840 | 0,0008 | admis |
| E1 | c4:3 | 1 190 / 1 190 | 0 % | 0 / 1 190 | 0,0025 | admis |
| E1 | c8:0 | 318 / 318 | 0 % | 0 / 318 | 0,0094 | admis |
| E2 | c2:3 ; c2:2 ; c4:3 ; c8:0 | 5 900 ; 4 500 ; 1 400 ; 375, sans perte | 0 % | 0 / 5 900 ; 0 / 4 500 ; 0 / 1 400 ; 0 / 375 | 0,0005 ; 0,0007 ; 0,0021 ; 0,0080 | admis (les quatre) |
| E3 | c2:3 | 17 110 / 17 110 ; 17 109 / 17 110 | 0 % ; 0,01 % | 0 / 17 110 ; 1 / 17 110 | 0,0002 ; 0,0003 | admis |
| E3 | c2:2 | 13 080 / 13 080 | 0 % | 0 / 13 080 | 0,0002 | admis |
| E3 | c4:3 | 4 046 / 4 060 | 0,34 % | 14 / 4 060 | 0,0054 | admis |
| E3 | c8:0 | 1 089 / 1 089 | 0 % | 0 / 1 089 | 0,0027 | admis |
| E4 | c4:3 | 4 046 / 4 060 | 0,34 % | 14 / 4 060 | 0,0054 | admis |
| E4 | c8:0 | 1 089 / 1 089 | 0 % | 0 / 1 089 | 0,0027 | admis |
| E4 | c2:3 ; c2:2 | 0 / 17 110 ; 0 / 13 080 | 100 % | tous perdus | 1 | refusés (non lus) |
| E5' | c8:0 | 1 089 / 1 089 ; **1 029 / 1 089** | 0 % ; **5,51 %** | 0 / 1 089 ; **60 / 1 089** | 0,0027 ; **0,0679** | **admis ; REFUSÉ** |
| E5' | c2:3 ; c2:2 ; c4:3 | 0 | 100 % | tous perdus | 1 | refusés (non lus) |

- Plage dynamique SIMULATION en NET D5 (D-k7 : contiguïté, D ≥ 10,67 Kio/s, η ≥ 0,25, F = 2
  chunks) :
  - **types lus** : P = D(E1) / D(E5') = 759,4 / 11,3 = **67,0** aux deux flous, avec et sans
    égaliseur ;
  - **types admis** : flou 0, P = 759,4 / 11,3 = **67,0** (r_min = E5') ; flou 0,4, P = 759,4 /
    105,5 = **7,2** (r_min = E4 ; c8:0 refusé en E5', D(E5') = 0) ; de même sans égaliseur ;
  - η : E1, E2, E3 0,475 ; E4 0,280 ; E5' 0,312 (types lus ; types admis : idem, sauf E5' au flou
    0,4, qui ne compte pas) ;
  - coût au plus fort S = 1 − 759,4 / 1 599,7 = **52,5 %**, au code affiché c2:3 (écart au § 6 bis,
    qui définit S sur NET*(E1) du rejeu en coset `ff1-run`, non fourni par `--codes affiche` ; § 6).
- Critère de G en SIMULATION : points 2 et 5 tenus (condition 5, E3 `--types exclude-densest` =
  c2:2, c4:3, c8:0 : PASS, fichier en 2,1 s) ; point 4 NON (D(E3) 760,1 > ½ D(E1) : limite 1).
  E1, E3 et E4 comptent aux deux flous, en types lus comme en types admis.
- Les pertes « 4 marqueurs » viennent d'états vus EN PARTIE, sauf un bloc de c2:3 en E3 au flou
  0,4 (état vu en entier, 58 blocs sur 59). E3 et E4, c4:3 : 14 blocs = un seul état, le dernier de
  la prise, observé sur 700 (E3), 2 713 et 14 613 (E4) cellules sur 275 650. E5' au flou 0,4, c8:0 :
  60 blocs = 20 états, observés chacun sur 350 à 24 148 cellules sur 68 900 (18 d'entre eux
  espacés de 64 états : battement caméra / états). La définition corrigée ne pose aucune condition
  sur les cellules observées : ces états comptent comme « vus sur 4 marqueurs » (à 0,158, 356 des
  363 états c8:0 sont vus en partie). Au flou 0, les mêmes états partiels se décodent.
- À 0,158 et M = 20 : 1 741 images sur 1 741 verrouillées et avec bandeau lu, rangées propres
  0,617 (flou 0) et 0,660 (flou 0,4) en moyenne. La règle du § 4.4 (M = 32 seulement si M = 20
  échoue à 0,158 en SIMULATION) n'est pas déclenchée : le registre garde M = 20. M = 32 : NOT RUN.
- `types.csv` concorde avec le journal de l'émetteur (états par type, à un état près) pour les dix
  prises. `ff1-run` sur E1 : 340 états évalués, 0 incohérent, GMI par type 0,9992 à 0,9998.
- **Changé par rapport aux chiffres publiés au lot A5.** E5' au flou 0,4 : c8:0 passe de « non
  jugeable » (0 / 15 blocs sur 4 marqueurs, borne 0,181) à **REFUSÉ** (60 / 1 089, borne 0,0679 ;
  l'essai du vérificateur du lot A5, autre compteur initial, donnait 51 / 1 086, borne 0,0589) : la
  plage admise au flou 0,4 reste 7,2, mais par un refus et non plus faute de blocs. E5' au flou 0 :
  c8:0 passe de « non jugeable » (0 / 21, borne 0,1329) à **admis** (0 / 1 089, borne 0,0027) :
  plage admise 7,2 → **67,0**. E2 (flou 0 : c2:2) et E3 (flou 0 : c2:2, c4:3, c2:3) passent de
  « non jugeable » à admis (D admis E2 505,4 → 759,5 ; E3 11,3 → 760,1). Débit de fichier E1
  639,6 → 731,6 Kio/s (0,8 → 0,7 s), E4 116,3 → 109,7 Kio/s (4,4 → 4,7 s), E5' 41,0 / 44,2 → 41,2 /
  44,1 s : autre émission, autre compteur initial (la correction ne touche que les colonnes « 4
  marqueurs ») ; pertes de c8:0 en E5' au flou 0,4 inchangées (1 029 / 1 089, 5,51 %).

**G-A** (`c2:3x10,c2:0x6`, 12 Mio, 1 120 états émis ; flou 0 et 0,4 px, résultats identiques) :

| Récepteur | Échelle | Statut | Fichier en (débit de fichier) | Types lus | D lus | Types admis D-k2 | D admis | Sans égaliseur : types lus, D lus (D admis) |
|---|---|---|---|---|---|---|---|---|
| E1 | 0,95 | PASS | 8,8 s (1 401,7 Kio/s) | c2:3, c2:0 | 1 293,5 | c2:3, c2:0 | 1 293,5 | les mêmes, 1 293,5 (1 293,5) |
| E3 | 0,475 | PASS | 8,8 s | c2:3, c2:0 | 1 294,7 | c2:3, c2:0 | 1 294,7 | c2:0 seul, 294,2 (294,2) ; fichier en 38,1 s (322,5 Kio/s) |
| E4 | 0,317 | NOTHING_RECEIVED | - | aucun | 0 | aucun | 0 | aucun (point négatif du registre) |

| Récepteur | Type | Blocs décodés / affichés | Pertes | 4 marqueurs | Borne | D-k2 |
|---|---|---|---|---|---|---|
| E1 | c2:3 | 9 558 / 9 558 | 0 % | 0 / 9 558 | 0,0003 | admis |
| E1 | c2:0 | 5 684 / 5 684 | 0 % | 0 / 5 684 | 0,0005 | admis |
| E3 | c2:3 | 39 825 / 39 825 | 0 % | 0 / 39 825 | 0,0001 | admis |
| E3 | c2:0 | 23 490 / 23 490 | 0 % | 0 / 23 490 | 0,0001 | admis |
| E4 | c2:3 ; c2:0 | 0 / 14 750 ; 0 / 8 700 | 100 % | tous perdus | 1 | refusés (non lus) |

- P = 1,0 avec l'égaliseur (types lus et admis ; limite 1) ; **P = 4,4 sans égaliseur** (1 293,5 /
  294,2, types lus et types admis ; prédiction du registre : 4,4) ; S = 19,1 % au code affiché.
- Condition 5 (E3, `--types exclude-densest` = c2:0) : PASS, fichier en 39,1 s (dans 54 s).
- `ff1-run` sur E1 : 260 états évalués, 0 incohérent, GMI 0,9993 à 0,9997.
- **Changé** : au flou 0, E3 passe de « non jugeable » (c2:0 : 0 bloc sur 4 marqueurs ; c2:3 :
  236) à admis pour les deux types (plage admise au flou 0 : r_min E1 → E3, P = 1,0 dans les deux
  cas). Fichier sans égaliseur en E3 : 38,2 → 38,1 s ; condition 5 : 38,9 → 39,1 s.

**P-C** (`c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1`, pour mémoire, 256 Kio, 940 états, flou 0,4) :
E1 et E3 PASS (les cinq types lus, D lus ≈ 1 161 Kio/s, fichier en 0,3 s, 960,1 Kio/s) ; E4 PASS
en 1,7 s (c3:3, c4:3, c8:3, c12:3 lus, D = 161,5 ; sans égaliseur D = 29,8). Types admis : E1
c2:3, c3:3 (D 1 131,1 ; c4:3 0 / 210, c8:3 0 / 45, c12:3 0 / 15 blocs sur 4 marqueurs : non
jugeables) ; E3 c2:3, c3:3, c4:3 (D 1 155,2 ; c8:3 0 / 75 et c12:3 0 / 25 : non jugeables) ; E4
c3:3, c4:3 (D 155,3 ; c8:3 0 / 171 et c12:3 0 / 56 : non jugeables). Aucune perte sur un type lu.
`ff1-run` sur E1 : 240 états évalués, 0 incohérent, GMI 0,9992 à 0,9997, cellule de 12 px
comprise. P non calculée : F = 1 chunk < 2. **Changé** : E3, c4:3 passe de « non jugeable » (98
blocs sur 4 marqueurs) à admis (350) ; fichier en E4 1,5 → 1,7 s ; débit de fichier E1 852,9 →
960,1 Kio/s (autre compteur initial).

## 5. Limites

1. **Caméra synthétique trop clémente avec l'égaliseur.** Avec `--neighbor-eq`, la caméra à
   0,475 lit les cellules de 2 px au code 3 sans perte (G-A, G-C, P-C) et celle à 0,317 la
   cellule de 3 px (P-C) ; le registre (MESURE de C0 et du labo) ne l'admet pas. D'où P = 1,0
   pour G-A avec l'égaliseur et le point 4 du critère de G « NON » en SIMULATION pour les trois
   programmes. Sans égaliseur, les types lus retrouvent ceux du registre (E3 de G-A : c2:0 ; E3
   de G-C au flou 0,4 : c4:3, c8:0). La SIMULATION valide la chaîne, pas la frontière des types.
2. **Durées et disque.** L'essai émet autant d'états que la plus longue prise (6,4 Mo par
   état) ; les caméras filment toutes depuis le début de l'émission, alors qu'en séance les
   prises se suivent sur une émission continue.
3. **Admission D-k2.** La clause (a) (R / GMI) n'est lue que sur E1 (`--ff1-run`) ; la clause
   (c) exige 300 blocs d'états vus sur 4 marqueurs, rarement atteints par un type rare à 30 i/s
   et tenue 6 (états vus sur une seule image).
   *Corrigé le 2026-12-06 (lot G0-bis)* : la GMI lue sur E1 par `--ff1-run` est celle du
   produit, sans égaliseur. La phrase ci-dessus disait les 300 blocs « rarement atteints par un
   type rare à 30 i/s et tenue 6 (états vus sur une seule image) » ; c'est vrai pour P-C (types
   rares d'un état sur 16 : 15 à 171 blocs, « non jugeables »), FAUX pour G-C, dont le type rare
   c8:0 (5 états sur 16, 3 blocs par état) dépasse 300 blocs à toutes les prises republiées
   (§ 4) : 318 en E1 (17 s), 375 en E2, 1 089 en E3, E4 et E5' (58 s). La marge d'E1 n'étant que
   de 6 %, la prise GC-E1 de la séance G passe à 19 s (décision D4 du registre, 356 blocs
   attendus, CALCUL). Décisions du 2026-12-06 pour la séance G (registre, `ARCHITECTURES_plan.md`
   R-9) : clause (a) jugée avec la GMI AVEC égaliseur (`ff1-run --neighbor-eq`, D1), absente ici
   (aucune admission de ce rapport n'est donc une admission D-k2 complète) ; clause (c) sur les
   colonnes « 4 marqueurs » du produit (D2).
4. **Grandes cellules au petit format (TEST).** À M = 8 et 0,3 à 0,4 px capteur par px écran,
   la bande de règle fait 1,6 à 2 px capteur : des rangées sont écartées et les codes de
   rendement élevé perdent des états à demi observés, c12:3 compris (31 % à 0,4). À pleine
   observation, un état c12:3 se décode en 0 à 4 itérations ; en pleine résolution (M = 20),
   c12:3 et c8:3 sont lus sans perte jusqu'à 0,317.
5. **Critère (e) au-delà d'une fenêtre : tranché par le lot G0 (2026-12-06) ; carrousel gardé,
   AVERTISSEMENT de l'émetteur.** Historique : deux fenêtres d'un chunk (W = 1) : 1,07 à 1,48 × la
   durée idéale (étape 4) ; publié après relecture : dès trois fenêtres, G-A limité à c2:0 : 1,17 à
   1,23 (`criterion_e_beyond_two_windows_is_published`).

   *Mécanisme* (CALCUL, `crates/sched/src/fast.rs`). Le carrousel visite les fenêtres l'une après
   l'autre ; une visite se termine quand chaque chunk a reçu `Q = ⌈(K + 2)(1 + ε)⌉` symboles, tous
   types confondus, et la fenêtre n'est revue qu'un tour plus tard. Un type qui porte la part `s_t`
   des symboles de données n'apporte à chaque chunk, par visite, qu'environ `s_t·Q` symboles, soit
   `x_t = s_t·Q/(K + 2)` de son besoin (moins un bloc au chunk le moins servi). Il lui faut donc
   `⌈1/x_t⌉` visites de chaque fenêtre, séparées d'un tour, et son rapport tend vers `⌈1/x_t⌉·x_t`
   quand le nombre de fenêtres croît (1 en une fenêtre, jusqu'à 2 quand `x_t` tombe juste sous 1).

   *Constat nouveau* : le pire est le type DENSE, non le type rare. Tableau de la variante actuelle
   (CALCUL, modèle de comptage, 0 % de pertes ; pire de trois arrivées (0, 0,37 et 1,71 tour) et
   de deux compteurs initiaux ; « ouverts » : chunks reçus en partie au plus, du récepteur de tous
   les types ; des récepteurs limités à un type ; toutes les variantes :
   `research/reports/data/ff1_A5/critere_e_variantes.md`) :

   | Variante | Programme | Fenêtres | Q par visite | Tour / actuel | Ouverts au plus (tous ; un type) | Rapport par récepteur (pire) |
   |---|---|---|---|---|---|---|
   | Actuel | G-A | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.000 | 2 ; 2 | c2:3 1.074 ; c2:0 1.011 ; tous 1.112 |
   | Actuel | G-A | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.000 | 48 ; 48 | c2:3 1.011 ; c2:0 1.011 ; tous 1.019 |
   | Actuel | G-A | 2 fenêtres (C = 128, W = 64) | 1130 | 1.000 | 128 ; 128 | c2:3 1.354 **>** ; c2:0 1.128 ; tous 1.060 |
   | Actuel | G-A | 3 fenêtres (C = 192, W = 64) | 1130 | 1.000 | 128 ; 192 | c2:3 1.472 **>** ; c2:0 1.171 **>** ; tous 1.071 |
   | Actuel | G-A | 5 fenêtres (C = 320, W = 64) | 1130 | 1.000 | 128 ; 320 | c2:3 1.566 **>** ; c2:0 1.204 **>** ; tous 1.085 |
   | Actuel | G-A | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.650 **>** ; c2:0 1.234 **>** ; tous 1.095 |
   | Actuel | G-A | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.000 | 2 ; 2 | c2:3 1.396 **>** ; c2:0 1.453 **>** ; tous 1.112 |
   | Actuel | G-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.000 | 2 ; 2 | c2:3 1.031 ; c2:2 1.037 ; c4:3 1.020 ; c8:0 1.007 ; tous 1.142 |
   | Actuel | G-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.000 | 48 ; 48 | c2:3 1.013 ; c2:2 1.012 ; c4:3 1.016 ; c8:0 1.014 ; tous 1.023 |
   | Actuel | G-C | 2 fenêtres (C = 128, W = 64) | 1130 | 1.001 | 128 ; 128 | c2:3 1.092 ; c2:2 1.059 ; c4:3 1.054 ; c8:0 1.036 ; tous 1.063 |
   | Actuel | G-C | 3 fenêtres (C = 192, W = 64) | 1130 | 1.000 | 128 ; 192 | c2:3 1.110 ; c2:2 1.075 ; c4:3 1.066 ; c8:0 1.030 ; tous 1.074 |
   | Actuel | G-C | 5 fenêtres (C = 320, W = 64) | 1130 | 1.000 | 128 ; 320 | c2:3 1.132 ; c2:2 1.088 ; c4:3 1.077 ; c8:0 1.034 ; tous 1.086 |
   | Actuel | G-C | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.150 ; c2:2 1.099 ; c4:3 1.087 ; c8:0 1.034 ; tous 1.096 |
   | Actuel | G-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.000 | 2 ; 2 | c2:3 1.117 ; c2:2 1.174 **>** ; c4:3 1.071 ; c8:0 1.014 ; tous 1.142 |
   | Actuel | P-C | 1 fenêtre (C = 2, W = 128 : 512 Kio, fichier de G-C) | 1130 | 1.222 | 2 ; 2 | c2:3 1.182 **>** ; c3:3 1.033 ; c4:3 1.005 ; c8:3 1.009 ; c12:3 1.002 ; tous 1.248 **>** |
   | Actuel | P-C | 1 fenêtre (C = 48, W = 128 : 12 Mio, fichier de G-A) | 1130 | 1.009 | 48 ; 48 | c2:3 1.020 ; c3:3 1.018 ; c4:3 1.016 ; c8:3 1.022 ; c12:3 1.025 ; tous 1.029 |
   | Actuel | P-C | 2 fenêtres (C = 128, W = 64) | 1130 | 1.004 | 128 ; 128 | c2:3 1.455 **>** ; c3:3 1.073 ; c4:3 1.045 ; c8:3 1.061 ; c12:3 1.097 ; tous 1.068 |
   | Actuel | P-C | 3 fenêtres (C = 192, W = 64) | 1130 | 0.999 | 128 ; 192 | c2:3 1.606 **>** ; c3:3 1.091 ; c4:3 1.045 ; c8:3 1.103 ; c12:3 1.148 ; tous 1.075 |
   | Actuel | P-C | 5 fenêtres (C = 320, W = 64) | 1130 | 1.001 | 128 ; 320 | c2:3 1.721 **>** ; c3:3 1.104 ; c4:3 1.068 ; c8:3 1.118 ; c12:3 1.113 ; tous 1.087 |
   | Actuel | P-C | 13 fenêtres (C = 832, W = 64) | 1130 | 1.000 | 128 ; 832 | c2:3 1.831 **>** ; c3:3 1.118 ; c4:3 1.093 ; c8:3 1.145 ; c12:3 1.141 ; tous 1.097 |
   | Actuel | P-C | W = 1 (C = 2, 2 fenêtres) | 1130 | 1.222 | 2 ; 2 | c2:3 1.611 **>** ; c3:3 1.118 ; c4:3 1.005 ; c8:3 1.017 ; c12:3 1.002 ; tous 1.248 **>** |

   Programmes tirés (200, graines 0 à 199 ; 2 à 6 types ; fenêtres de 16 chunks ; mêmes arrivées,
   compteur 11) : « sous 1,15 » = tous les récepteurs du programme sous 1,15 ; « inf » : un
   récepteur n'a pas fini en trois durées idéales.

   | Variante | Fenêtres (W = 16) | Programmes sous 1,15 (tous récepteurs) | Pire type seul | Pire « tous les types » | Pire « tous » / actuel | Ouverts au plus (tous ; un type) |
   |---|---|---|---|---|---|---|
   | Actuel | 1 | 200 / 200 | 1.043 | 1.045 | 1.000 | 16 ; 16 |
   | Actuel | 2 | 55 / 200 | 1.504 | 1.077 | 1.000 | 32 ; 32 |
   | Actuel | 3 | 38 / 200 | 1.672 | 1.080 | 1.000 | 32 ; 48 |
   | Actuel | 5 | 28 / 200 | 1.804 | 1.090 | 1.000 | 32 ; 80 |
   | Actuel | 13 | 26 / 200 | 1.926 | 1.099 | 1.000 | 32 ; 208 |
   | PassageRobuste | 1 | 200 / 200 | 1.043 | 1.048 | 1.018 | 16 ; 16 |
   | PassageRobuste | 2 | 57 / 200 | 1.504 | 1.077 | 1.013 | 32 ; 32 |
   | PassageRobuste | 3 | 38 / 200 | 1.685 | 1.088 | 1.016 | 32 ; 48 |
   | PassageRobuste | 5 | 29 / 200 | 1.804 | 1.103 | 1.018 | 32 ; 80 |
   | PassageRobuste | 13 | 26 / 200 | 1.931 | 1.115 | 1.018 | 32 ; 208 |
   | PassageOptimal | 1 | 200 / 200 | 1.043 | 1.050 | 1.018 | 16 ; 16 |
   | PassageOptimal | 2 | 60 / 200 | 1.504 | 1.087 | 1.021 | 32 ; 32 |
   | PassageOptimal | 3 | 44 / 200 | 1.683 | 1.094 | 1.016 | 32 ; 48 |
   | PassageOptimal | 5 | 32 / 200 | 1.803 | 1.108 | 1.019 | 32 ; 80 |
   | PassageOptimal | 13 | 30 / 200 | 1.929 | 1.118 | 1.019 | 32 ; 208 |
   | QuotaProportionnel | 1 | 124 / 200 | 9.558 | 7.323 | 7.136 | 16 ; 16 |
   | QuotaProportionnel | 2 | 26 / 200 | 9.482 | 7.415 | 7.000 | 32 ; 32 |
   | QuotaProportionnel | 3 | 15 / 200 | 10.514 | 7.409 | 6.907 | 32 ; 48 |
   | QuotaProportionnel | 5 | 12 / 200 | 10.513 | 7.311 | 6.730 | 32 ; 80 |
   | QuotaProportionnel | 13 | 10 / 200 | 10.660 | 7.429 | 6.780 | 32 ; 208 |
   | QuotaEntier | 1 | 116 / 200 | 4.187 | 5.845 | 5.724 | 16 ; 16 |
   | QuotaEntier | 2 | 12 / 200 | 5.848 | 7.975 | 7.529 | 32 ; 32 |
   | QuotaEntier | 3 | 4 / 200 | 7.997 | 10.321 | 9.622 | 32 ; 48 |
   | QuotaEntier | 5 | 0 / 200 | 9.596 | 13.316 | 12.258 | 32 ; 80 |
   | QuotaEntier | 13 | 0 / 200 | 10.308 | 14.357 | 13.104 | 32 ; 208 |
   | FenetresParType | 1 | 200 / 200 | 1.032 | 1.045 | 1.009 | 16 ; 16 |
   | FenetresParType | 2 | 20 / 200 | 1.068 | 2.796 | 2.636 | 32 ; 32 |
   | FenetresParType | 3 | 18 / 200 | 1.080 | 3.144 | 2.932 | 48 ; 32 |
   | FenetresParType | 5 | 13 / 200 | 1.088 | 3.456 | 3.186 | 80 ; 32 |
   | FenetresParType | 13 | 12 / 200 | 1.097 | 3.523 | 3.217 | 144 ; 32 |
   | VisitesCourtes | 1 | 200 / 200 | 1.114 | 1.039 | 1.017 | 16 ; 16 |
   | VisitesCourtes | 2 | 189 / 200 | inf | 1.080 | 1.021 | 32 ; 32 |
   | VisitesCourtes | 3 | 177 / 200 | inf | 1.095 | 1.022 | 48 ; 48 |
   | VisitesCourtes | 5 | 183 / 200 | 1.539 | 1.111 | 1.026 | 80 ; 80 |
   | VisitesCourtes | 13 | 173 / 200 | 1.790 | 1.126 | 1.029 | 208 ; 208 |

   Variantes (seule la règle de fin de passage change ; le modèle « actuel » est le carrousel du
   produit état par état, `model_matches_the_carousel`). Aucune ne tient : tant que toutes les
   fenêtres sont visitées en commun (borne de mémoire de l'émetteur, cache de 2 W encodeurs, et du
   récepteur de tous les types, 2 W chunks ouverts), ce récepteur impose une visite de `Q` à
   `1,02·Q`, donc `x = s_t·[1,100 ; 1,122]` ; avec `s_t` = 0,773 (c2:3 de G-A), `x` ∈ [0,850 ;
   0,867] : deux visites, rapport vers 1,70, quelle que soit la règle de fin de passage. Allonger la
   visite, des quotas par type ou des fenêtres par type déplacent la perte vers le récepteur de tous
   les types ; des visites courtes la déplacent vers la mémoire du récepteur et le calcul de
   l'émetteur, et ne suffisent pas aux types rares :

   - *PassageRobuste* (visite allongée de 2 % au plus pour que le type le plus robuste finisse en un
     nombre entier de visites) : corrige c2:0 de G-A (1,01) mais pas c2:3 (1,37 à 1,67) ; tirages en
     2, 3, 5, 13 fenêtres : 57, 38, 29, 26 / 200 sous 1,15 ;
   - *PassageOptimal* (`Q' ∈ [Q ; 1,02·Q]` minimisant le pire rapport prédit) : G-A inchangé (aucun
     `Q'` n'y aide), G-C dégradé (c2:3 1,164 à 13 fenêtres) ; tirages : 60, 44, 32, 30 ;
   - *QuotaProportionnel* (quota par type `⌈(K + 2)(1 + ε)·s_t⌉`, variante de la révision) : corrige
     c2:0, pas c2:3 (1,36 à 1,66) ; tour allongé de 10 % (G-C) à × 3,6 (P-C : un type d'un bloc par
     état doit toucher chaque chunk) ; tirages : 26, 15, 12, 10 ;
   - *QuotaEntier* (quota par type en visites entières) : types de G-A ≤ 1,17, mais le récepteur de
     tous les types 1,16 à 1,28 et P-C au tour × 7,2 ; tirages : 12, 4, 0, 0 ;
   - *FenetresParType* (chaque type parcourt les fenêtres à son rythme) : chaque type seul ≤ 1,10,
     mais le récepteur de tous les types 1,23 à 2,08 (les types avancent à des vitesses différentes
     ; arrivé quand ils servent la même fenêtre, il attend le plus rapide) et N fenêtres ouvertes à
     la fois à l'émetteur ; tirages : 20, 18, 13, 12 ;
   - *VisitesCourtes* (huit visites de `⌈Q/8⌉` par fenêtre et par tour) : G-A et G-C sous 1,15 de 2
     à 13 fenêtres, mais P-C au-delà (c8:3, c12:3, c4:3 jusqu'à 1,25), tirages 189, 177, 183, 173 /
     200 (des récepteurs ne finissent pas en trois durées idéales), récepteur de tous les types
     dégradé jusqu'à + 2,9 % (+ 2,2 % pour G-A à 13 fenêtres) ; surtout, ce récepteur ouvre alors
     tous les chunks du fichier (832 au lieu de 128 à 13 fenêtres ; `ff1_limits` suit 2 W blocs) et
     l'émetteur reconstruit chaque encodeur RaptorQ huit fois par tour (cache de 2 W encodeurs).

   *Décision* : carrousel inchangé (mêmes états qu'au lot A5, session à un type comprise).
   `FastCarousel::criterion_e_prediction` (CALCUL, modèle de comptage de la session à émettre :
   compteur initial réel, chaque type seul et tous les types, arrivées 0, 0,37 et 1,71 tour : pire
   des trois, donc un MINORANT du pire cas sur toutes les arrivées, jusqu'à 1,365 contre 1,119
   prédits sur un petit fichier à `--window` explicite, relecture du lot G0 ; budget 20 000 000
   états, minorants au-delà) ; `vorqalux-tx send --program` écrit la prédiction dans
   `emission.criterion_e` (bilan JSON, ligne `start` du journal ; absente à un type) et, si le
   fichier a plusieurs fenêtres, AFFICHE avant l'émission une ligne `! critère (e) : fichier en G
   fenêtre(s) ; un récepteur limité à <type> finirait en <r> fois sa durée idéale (seuil 1,15) …`
   par récepteur au-delà de 1,15. Tests : `criterion_e.rs` (modèle = carrousel ; prédiction = modèle
   au milliardième, 19 programmes, 1 à 13 fenêtres et W = 1) ; `ff1h_e2e.rs` (`vq-rx` réel, G-A en 3
   fenêtres : c2:3 au-delà de 1,15, couvert par la prédiction ; une fenêtre : sous 1,15) ;
   `fast_prod.rs` (avertissement, source réelle).

   *Fenêtres réelles* : `vorqalux-tx` prend W = 128 jusqu'à 128 chunks : un fichier tient en UNE
   fenêtre jusqu'à 32 Mio et passe à trois fenêtres ou plus au-delà (deux fenêtres seulement avec
   `--window`) ; « plus de 16 Mio » vaut pour `fast-logical` (W = 64 par défaut). W = 1 (`--window
   1`) : non corrigé, averti. *Séance G* : G-A (12 Mio, 48 chunks) et G-C (512 Kio, 2 chunks)
   tiennent en une fenêtre : G-A 12 Mio : c2:3 1,011, c2:0 1,011, tous les types 1,019 ; G-C 512 Kio
   : chaque type 0,95 à 1,05, tous les types 1,061 ou 1,224 selon le compteur initial tiré par
   l'émetteur (granularité : 12,3 états idéaux, fini en 13 ou 15 états ; TEST de la relecture du
   lot G0 ; « 1,142, 7 états idéaux » d'abord écrit était faux) ; aucun avertissement (une fenêtre) ; ni les états ni
   les durées de rafale du registre ne changent. En une fenêtre, l'écart à l'idéal ne vient que de
   la granularité des états d'un très petit fichier (G-C : 12,3 états idéaux ; P-C à 2 chunks : 1,25) :
   pas d'avertissement ; l'avertissement est donné dès deux fenêtres (ÉCART à la demande « à 3
   fenêtres ou plus » : deux fenêtres et W = 1 dépassent aussi, jusqu'à 1,61).
6. **NOT RUN** : toute mesure physique, la séance G, le temps réel sur l'appareil, Android
   (`FastSession`, affichage), le chemin fenêtre de `vorqalux-tx` avec `--program` (compilé, non
   lancé : plein écran interdit), M = 32, le flou 0 de P-C, E2 de G-A, E5 et E6.

## 6. Corrections après relecture (2026-12-06)

Trois relectures adverses (conformité, régression, robustesse). Chaque constat a été vérifié
avant d'être suivi ; chaque défaut corrigé a son test de non-régression. Une session à un type
reste identique (vecteurs figés, empreintes, F-r3 hors ligne et rejeu natif : § 3, refaits après
les corrections).

| Constat | Gravité | Vérification | Suite donnée |
|---|---|---|---|
| `types.csv` : les colonnes « 4 marqueurs » exigeaient toutes les cellules de l'état observées ; sur une capture réelle, aucune (F-r3 : 0 / 621), d'où chaque type « non jugeable » | important | Confirmé : définition de référence par image (ADR 0013 D-k2, `apres_c0_regle.py`) ; F-r3 décodé : 0 avant, **621 / 621 états, 36 639 blocs** après | Corrigé (`fasttypes.rs`, critère par image seul) ; test `four_marker_columns_follow_the_per_image_rule` ; définition corrigée dans les précisions de l'ADR ; essai croisé (§ 4) d'abord laissé au binaire d'avant (minorants) puis **republié le 2026-12-06** (lot G0) avec le binaire final : G-A, G-C, P-C relancés, bilans remplacés dans `data/ff1_A5/` (`LISEZMOI.md`) ; effet principal : c8:0 de G-C en 640 × 360 au flou 0,4 passe de « non jugeable » à REFUSÉ (60 / 1 089, borne 0,0679) |
| Critère (e) : avec le quota commun, G-A dépasse 1,15 dès trois fenêtres (vers 1,25), pas seulement à W = 1 | important | Confirmé par le carrousel : 1,171 (3 fenêtres), 1,205 (5), 1,234 (13) ; G-C ≤ 1,099 | Étendue publiée (§ 5, précisions de l'ADR) ; test `criterion_e_beyond_two_windows_is_published` (rapports publiés, dérive bornée à 1,30) ; **décision du quota laissée au lot**, comme le demande le constat (changement de carrousel hors du rôle de correcteur) |
| π dupliquées et « septième type » contournés par des bandeaux forgés qui font tourner les types d'UN résidu ; mesure du front incomplète (géométrie adoptée non comptée) | important | Confirmé (sonde de la relecture : 128,5 Mio tenus au pire écran pour 96,5 mesurés ; 0 refus pour 10 types lus) | Corrigé : septième type DISTINCT lu par époque refusé (`types.rs`) ; le cache se souvient des π vivantes et les reprend (`geometry.rs`), y compris pour la géométrie adoptée et l'étrangère (`front.rs`) ; décodeur de cellule remplacé si sa π diffère (`receiver.rs`) ; `geometry_cache_bytes` compte la géométrie adoptée, `live_permutation_bytes` toutes les π vivantes. Sonde de la relecture relancée : pic tenu **62,5 Mio** (pour 128,5), septième type refusé 5 fois. Tests `rebuilt_geometry_reuses_a_permutation_still_held_elsewhere`, `seventh_type_is_refused_per_epoch_even_when_rotated_in_one_residue`, `forged_type_rotation_in_one_residue_keeps_one_pi_per_cell` |
| `reprise.json` : le temps de capture cumulé sommait les captures de tous les fichiers du même `--out` | important | Confirmé (A, puis B, puis A : B comptait la capture de A) | Corrigé : identité du fichier (`sha256:` ou `tag:`) dans chaque entrée ; seules les captures du même fichier sont sommées, et seulement si sa session est reprise ; test A → B → A ajouté à `interrupted_capture_is_resumed_on_a_second_capture` |
| `fast-logical --hostile` en session mêlée : les « ESI hauts jamais émis » peuvent tomber dans les tours réellement émis (compteur 13 900 de G-A) | mineur | Confirmé (arithmétique : 13 900 × 1 135 = 0xF0BAF4) | Corrigé : ESI forgés comptés à partir du premier ESI émis (décalage nul à un type) ; test `hostile_high_esis_stay_out_of_the_emitted_range_in_mixed_sessions` |
| Coût au plus fort S calculé au code affiché c2:3 et non sur NET*(E1) | mineur | Confirmé (`ff1h_croise_bilan.py`) | Écart consigné (précisions de l'ADR, § 4 de ce rapport, aide du bilan) ; NET* par `ff1-run` multi-codes non fait |
| ADR, § 2 : « bandeaux refusés comptés » pour un récepteur antérieur | mineur | Confirmé par la relecture (binaire d'avant A5 sur une capture mêlée : NOTHING_RECEIVED, 0 bandeau refusé) ; non relancé ici | Comportement constaté écrit dans les précisions de l'ADR (le texte de la révision n'est pas réécrit) |
| Preuves d'identité sur F-r3 (hors ligne) et rejeu natif de l'extrait absentes du rapport | mineur | Confirmé | Refaites APRÈS les corrections avec le binaire corrigé et versées au § 3 et dans les précisions de l'ADR |
| Hors ligne, un état clos sans géométrie de son type était abandonné sans compte | mineur | Confirmé par la sonde (état 1011) ; cause : rotation forgée de plus de 6 formats dans une époque | Corrigé à la source (6 types au plus par époque, ci-dessus) ; l'assemblage cumule les géométries de l'époque et compte `states_without_geometry` (résumé de `fast-decode`) ; test `forged_type_rotation_in_one_residue_keeps_one_pi_per_cell` (0 état sans géométrie, tous les états légitimes décodés) |
| Positions de cellules des décodeurs (`8·D` par décodeur, un par cellule) hors de toute borne écrite | mineur | Confirmé | Borne écrite `SESSION_POSITIONS_BYTES_BOUND` (65 Mio, même balayage que les π), mesure `Ff1DecodeStage::positions_bytes`, test ; précisions de l'ADR : « une seule borne » inexact, front et étage ≤ 162 Mio au pire écran |

Reste après correction : les travaux en vol du temps réel peuvent tenir les π de la session
précédente pendant un changement de session (files bornées, non comptées dans les bornes
écrites) ; un état clos sans géométrie lors du vidage final (`flush`) n'entre pas dans le compte du
résumé. La décision du quota (critère (e) au-delà d'une fenêtre) est prise par le lot G0 (§ 5,
point 5 : carrousel gardé, avertissement de l'émetteur).

**Republication de l'essai croisé (lot G0, 2026-12-06) : faite.** G-A, G-C (flous 0 et 0,4) et
P-C (flou 0,4) ont été relancés avec le binaire final, `--ff1-run` compris ; les bilans de
`data/ff1_A5/` et les chiffres des § 0, 1, 3 et 4 sont remplacés (SHA-256 des binaires, commandes
et reprise de G-C : `data/ff1_A5/LISEZMOI.md`). Le bilan (`research/tools/ff1h_croise_bilan.py`) écrit
désormais `null`, et non `NaN` (JSON invalide), pour la borne d'un type sans bloc vu sur 4
marqueurs, et juge aussi le décodage sans égaliseur en types admis (quatrième plage dynamique).
Résultat défavorable publié tel quel : en 640 × 360 au flou 0,4, c8:0 de G-C est REFUSÉ par D-k2
(60 / 1 089 blocs perdus sur les états vus sur 4 marqueurs, borne 0,0679), d'où une plage admise
de 7,2 (E1 → E4) au lieu de 67,0 en types lus ; au flou 0, il est admis (0 / 1 089) et la plage
admise vaut 67,0.
