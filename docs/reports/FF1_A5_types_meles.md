# FF1 lot A5 — Sessions à types mêlés (révision FF1-H, « 8-MR ») : usage, tests, SIMULATION

Date : 2026-12-06. Conception : ADR 0012, « Révision FF1-H : sessions à types mêlés (8-MR) » ;
registre de G provisoire : ADR 0013, révision après C0. Pièces : `docs/reports/data/ff1_A5/`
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
  écran → caméras synthétiques → `fast-decode`) : **PASS en SIMULATION pour G-A, G-C et P-C**.
  G-C est reconstruit par les cinq récepteurs de l'échelle, de 4K de près (0,95) à 640 × 360
  (0,158, cellule de 8 px seule, fichier en 41 à 44 s). Plage dynamique SIMULATION de G-C :
  **P = 759,4 / 11,3 = 67,0** (NET D5, E1 → E5'), égale à la prédiction du registre ; G-A :
  P = 4,4 sans égaliseur, 1,0 avec (§ 4, limite 1).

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
| G-A (12 Mio) | 13 s | — | 54 s | 20 s (point négatif) | — | — |
| G-C (512 Kio) | 17 s | 20 s | 58 s | 58 s | 58 s | 20 s (point négatif) |

En SIMULATION, le plus long est G-C en 640 × 360 : fichier en 41,0 s (flou 0) et 44,2 s
(flou 0,4), dans les 58 s ; G-A en 1080p sans égaliseur (c2:0 seul) : 38,2 s, dans les 54 s.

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

**Essai croisé** : `tools/ff1h_croise.sh --work <dossier neuf> --program G-A|G-C|P-C
[--blurs "0 0.4"] [--ff1-run]` (bilan : `tools/ff1h_croise_bilan.py`). Disque : 6,4 Mo par état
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
| 15 | `tools/ff1h_croise.sh` et `tools/ff1h_croise_bilan.py` |
| 16 | `FF1_L3_format.md` § 2.1, 2.2, 2.9 et § 3 ; `ARCHITECTURE.md` § 3.4 et 3.7 ; précisions du lot A5 à la fin de l'ADR 0012 ; ce rapport |

## 3. Tests (TEST et SIMULATION)

Tout est lancé sur ce PC (2026-12-06), machine partagée ; décomptes relevés dans les journaux.

| Commande | Réussis / échecs / ignorés |
|---|---|
| `cargo test --workspace --offline -j 8 -- --test-threads=8` | 835 / 0 / 18 après les corrections de la relecture (§ 6) ; 829 / 0 / 18 avant elles (avant A5 : 750 / 0 / 17 ; le seul ignoré nouveau est le transfert de 100 Mio, lancé à la main à l'étape 4) |
| `cargo test --offline -j 8 --release --manifest-path crates/fast/labreplay/Cargo.toml -- --test-threads=8` | 12 / 0 / 0 (dont `mixed_session_is_replayed_type_by_type`) |
| `cargo clippy … -D warnings` sur `vq-fast`, `vq-sched`, `vq-rx`, `vorqalux`, `vorqalux-tx` (étapes 1 à 5) | propre ; `ff1-labreplay` : propre dans les fichiers du lot (7 alertes anciennes dans `ff1.rs` et `ff1edge.rs`, non touchés) |
| `cargo fmt --check` (paquets touchés) | propre |
| `tools/ff1h_croise.sh --program G-C --blurs "0 0.4" --ff1-run` | PASS (SIMULATION, 2 413 s) |
| `tools/ff1h_croise.sh --program G-A --blurs "0 0.4" --ff1-run` | PASS (SIMULATION, 1 206 s) |
| `tools/ff1h_croise.sh --program P-C --ff1-run` | PASS (SIMULATION, 524 s) |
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

Écran 3200 × 2000, M = 20, tenue 6 (19,98 états/s mesurés par le récepteur), caméras à 30 i/s,
toutes depuis le début de la même émission, l'une après l'autre. Verdict avec `--neighbor-eq` ;
« types lus » : au moins un bloc et pertes ≤ 10 % ; D = somme des NET D5 des types lus.

**G-C** (`c2:3x4,c2:2x3,c4:3x4,c8:0x5`, 512 Kio, 1 200 états émis ; flou 0 et 0,4 px, mêmes
types lus sauf mention) :

| Récepteur | Échelle | Statut | Fichier en | Types lus (verdict) | D (Kio/s) | Sans égaliseur : types lus, D |
|---|---|---|---|---|---|---|
| E1 3840 × 2160 | 0,95 | PASS | 0,8 s | c2:3, c2:2, c4:3, c8:0 | 759,4 | les mêmes, 759,4 |
| E2 2560 × 1440 | 0,633 | PASS | 0,8 s | les quatre | 759,5 | les quatre, 759,5 |
| E3 1920 × 1080 | 0,475 | PASS | 0,8 s | les quatre | 760,1 | c2:2, c4:3, c8:0 (flou 0) 359,8 ; c4:3, c8:0 (flou 0,4) 105,5 |
| E4 1280 × 720 | 0,317 | PASS | 4,4 s | c4:3, c8:0 | 105,5 | les mêmes, 105,5 |
| E5' 640 × 360 | 0,158 | PASS | 41,0 s / 44,2 s | c8:0 (0 % / 5,5 % perdus) | 11,3 | c8:0, 11,3 |

- Plage dynamique SIMULATION : **P = D(E1) / D(E5') = 67,0** (types lus, avec et sans
  égaliseur) ; coût au plus fort S = 1 − 759,4 / 1 599,7 = 52,5 %, **au code affiché c2:3**
  (écart au § 6 bis, qui définit S sur NET*(E1) du rejeu en coset `ff1-run`, non fourni par
  `--codes affiche` ; § 6). Avec la règle d'admission D-k2 sans sa clause (a) : P = 7,2
  (r_min = E4), parce que c8:0 en E5' n'a que 15 à 21 blocs d'états vus sur 4 marqueurs (moins
  de 300 : « non jugeable »). Ces colonnes « 4 marqueurs » ont été produites avec la première
  définition, qui exigeait aussi toutes les cellules observées (corrigée, § 6) : ce sont des
  minorants, non relancés.
- À 0,158 et M = 20 : 1 741 images sur 1 741 verrouillées et avec bandeau lu, rangées propres
  0,61 à 0,63 en moyenne. La règle du § 4.4 (M = 32 seulement si M = 20 échoue à 0,158 en
  SIMULATION) n'est donc PAS déclenchée : le registre garde M = 20. M = 32 : NOT RUN.
- Condition 5 (E3, `--types exclude-densest` = c2:2, c4:3, c8:0) : PASS, fichier en 2,2 s.
- `types.csv` concorde avec le journal de l'émetteur (états par type, à un état près) pour
  les dix prises. `ff1-run` sur E1 : RÉFÉRENCE COHÉRENTE, 340 états, 0 désaccord produit /
  rejeu, GMI par type 0,9992 à 0,9998.

**G-A** (`c2:3x10,c2:0x6`, 12 Mio, 1 120 états émis ; flou 0 et 0,4 px, résultats identiques) :

| Récepteur | Échelle | Statut | Fichier en | Types lus (verdict) | D | Sans égaliseur |
|---|---|---|---|---|---|---|
| E1 | 0,95 | PASS | 8,8 s (1 401,7 Kio/s) | c2:3, c2:0 | 1 293,5 | les mêmes, 1 293,5 |
| E3 | 0,475 | PASS | 8,8 s | c2:3, c2:0 | 1 294,7 | c2:0 seul, 294,2 ; fichier en 38,2 s (321,7 Kio/s) |
| E4 | 0,317 | NOTHING_RECEIVED | — | aucun | 0 | aucun (point négatif du registre) |

- P = 4,4 sans égaliseur (prédiction du registre : 4,4) ; 1,0 avec l'égaliseur (limite 1).
- Condition 5 (E3, `--types exclude-densest` = c2:0) : PASS, fichier en 38,9 s (dans 54 s).
- `ff1-run` sur E1 : cohérent, 0 désaccord, GMI 0,9993 à 0,9996.

**P-C** (`c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1`, pour mémoire, 256 Kio, 940 états, flou 0,4) :
E1 et E3 PASS (les cinq types lus, D ≈ 1 161 Kio/s, fichier en 0,3 s) ; E4 PASS en 1,5 s
(c3:3, c4:3, c8:3, c12:3 lus, D = 161,5 ; sans égaliseur D = 29,8). `ff1-run` sur E1 :
cohérent, GMI 0,9992 à 0,9998, cellule de 12 px comprise. P non calculée : F = 1 chunk < 2.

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
4. **Grandes cellules au petit format (TEST).** À M = 8 et 0,3 à 0,4 px capteur par px écran,
   la bande de règle fait 1,6 à 2 px capteur : des rangées sont écartées et les codes de
   rendement élevé perdent des états à demi observés, c12:3 compris (31 % à 0,4). À pleine
   observation, un état c12:3 se décode en 0 à 4 itérations ; en pleine résolution (M = 20),
   c12:3 et c8:3 sont lus sans perte jusqu'à 0,317.
5. **Critère (e) au-delà d'une fenêtre.** Deux fenêtres d'un chunk (W = 1, 2 chunks) : 1,07 à
   1,48 × la durée idéale (étape 4). Et, publié après relecture, dès TROIS fenêtres pour G-A : le
   récepteur limité à c2:0 (`s_t·(1 + ε)` = 0,2497, juste sous 1/4) demande 5 visites de chaque
   fenêtre au lieu de 4 : 1,17 (3 fenêtres), 1,205 (5), 1,234 (13 fenêtres, 100 Mio), vers 1,25 ;
   G-C reste sous 1,10 (TEST, `criterion_e_beyond_two_windows_is_published` ; la relecture
   trouve les mêmes valeurs avec `fast-logical`). Tout fichier de plus de 16 Mio passe en
   plusieurs fenêtres. Ni le quota commun ni la variante « Q_t proportionnel » ne le corrigent ;
   **à trancher par le lot** (quota par type, ou refus ou avertissement de `--program` à
   plusieurs fenêtres ; précisions de l'ADR 0012). Les fichiers de G tiennent en une fenêtre.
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
| `types.csv` : les colonnes « 4 marqueurs » exigeaient toutes les cellules de l'état observées ; sur une capture réelle, aucune (F-r3 : 0 / 621), d'où chaque type « non jugeable » | important | Confirmé : définition de référence par image (ADR 0013 D-k2, `apres_c0_regle.py`) ; F-r3 décodé : 0 avant, **621 / 621 états, 36 639 blocs** après | Corrigé (`fasttypes.rs`, critère par image seul) ; test `four_marker_columns_follow_the_per_image_rule` ; définition corrigée dans les précisions de l'ADR ; chiffres « 4 marqueurs » de l'essai croisé (§ 4) = minorants, non relancés |
| Critère (e) : avec le quota commun, G-A dépasse 1,15 dès trois fenêtres (vers 1,25), pas seulement à W = 1 | important | Confirmé par le carrousel : 1,171 (3 fenêtres), 1,205 (5), 1,234 (13) ; G-C ≤ 1,099 | Étendue publiée (§ 5, précisions de l'ADR) ; test `criterion_e_beyond_two_windows_is_published` (rapports publiés, dérive bornée à 1,30) ; **décision du quota laissée au lot**, comme le demande le constat (changement de carrousel hors du rôle de correcteur) |
| π dupliquées et « septième type » contournés par des bandeaux forgés qui font tourner les types d'UN résidu ; mesure du front incomplète (géométrie adoptée non comptée) | important | Confirmé (sonde de la relecture : 128,5 Mio tenus au pire écran pour 96,5 mesurés ; 0 refus pour 10 types lus) | Corrigé : septième type DISTINCT lu par époque refusé (`types.rs`) ; le cache se souvient des π vivantes et les reprend (`geometry.rs`), y compris pour la géométrie adoptée et l'étrangère (`front.rs`) ; décodeur de cellule remplacé si sa π diffère (`receiver.rs`) ; `geometry_cache_bytes` compte la géométrie adoptée, `live_permutation_bytes` toutes les π vivantes. Sonde de la relecture relancée : pic tenu **62,5 Mio** (pour 128,5), septième type refusé 5 fois. Tests `rebuilt_geometry_reuses_a_permutation_still_held_elsewhere`, `seventh_type_is_refused_per_epoch_even_when_rotated_in_one_residue`, `forged_type_rotation_in_one_residue_keeps_one_pi_per_cell` |
| `reprise.json` : le temps de capture cumulé sommait les captures de tous les fichiers du même `--out` | important | Confirmé (A, puis B, puis A : B comptait la capture de A) | Corrigé : identité du fichier (`sha256:` ou `tag:`) dans chaque entrée ; seules les captures du même fichier sont sommées, et seulement si sa session est reprise ; test A → B → A ajouté à `interrupted_capture_is_resumed_on_a_second_capture` |
| `fast-logical --hostile` en session mêlée : les « ESI hauts jamais émis » peuvent tomber dans les tours réellement émis (compteur 13 900 de G-A) | mineur | Confirmé (arithmétique : 13 900 × 1 135 = 0xF0BAF4) | Corrigé : ESI forgés comptés à partir du premier ESI émis (décalage nul à un type) ; test `hostile_high_esis_stay_out_of_the_emitted_range_in_mixed_sessions` |
| Coût au plus fort S calculé au code affiché c2:3 et non sur NET*(E1) | mineur | Confirmé (`ff1h_croise_bilan.py`) | Écart consigné (précisions de l'ADR, § 4 de ce rapport, aide du bilan) ; NET* par `ff1-run` multi-codes non fait |
| ADR, § 2 : « bandeaux refusés comptés » pour un récepteur antérieur | mineur | Confirmé par la relecture (binaire d'avant A5 sur une capture mêlée : NOTHING_RECEIVED, 0 bandeau refusé) ; non relancé ici | Comportement constaté écrit dans les précisions de l'ADR (le texte de la révision n'est pas réécrit) |
| Preuves d'identité sur F-r3 (hors ligne) et rejeu natif de l'extrait absentes du rapport | mineur | Confirmé | Refaites APRÈS les corrections avec le binaire corrigé et versées au § 3 et dans les précisions de l'ADR |
| Hors ligne, un état clos sans géométrie de son type était abandonné sans compte | mineur | Confirmé par la sonde (état 1011) ; cause : rotation forgée de plus de 6 formats dans une époque | Corrigé à la source (6 types au plus par époque, ci-dessus) ; l'assemblage cumule les géométries de l'époque et compte `states_without_geometry` (résumé de `fast-decode`) ; test `forged_type_rotation_in_one_residue_keeps_one_pi_per_cell` (0 état sans géométrie, tous les états légitimes décodés) |
| Positions de cellules des décodeurs (`8·D` par décodeur, un par cellule) hors de toute borne écrite | mineur | Confirmé | Borne écrite `SESSION_POSITIONS_BYTES_BOUND` (65 Mio, même balayage que les π), mesure `Ff1DecodeStage::positions_bytes`, test ; précisions de l'ADR : « une seule borne » inexact, front et étage ≤ 162 Mio au pire écran |

Reste après correction : la décision du quota (critère (e) au-delà d'une fenêtre) ; les travaux
en vol du temps réel peuvent tenir les π de la session précédente pendant un changement de
session (files bornées, non comptées dans les bornes écrites) ; un état clos sans géométrie lors
du vidage final (`flush`) n'entre pas dans le compte du résumé.
