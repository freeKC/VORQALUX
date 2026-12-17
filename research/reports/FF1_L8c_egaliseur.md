# FF1 lot L8c : Égaliseur à voisinage aveugle dans le récepteur (option EXPÉRIMENTALE)

Date : 2026-12-05. Arbre de base : commit `7a23d2b` (lot L8). Rafale réelle : **F-r3** de la séance B
(code 3, rendement 2/3, tenue 6, 932 images 3840 × 2160, 621 états). Pièces :
`research/reports/data/ff1_L8c/`.

Étiquettes : **REJEU** (images réelles rejouées hors ligne sur le PC), **TEST** (exécution sur le
PC, dont les durées), **SIMULATION** (caméra ou canal synthétique), **CALCUL**, **NOT RUN**. Rien
n'a tourné sur le téléphone ni sur la machine de calcul : tout ce qui les demande est NOT RUN et
préparé au § 8. Toutes les durées sont des durées murales de CE PC, **machine partagée** (autres
agents actifs), relevées par les outils prévus (banc `vq_fast_bench stages`, rapport de
`fast-decode --realtime`) ; elles ne valent que comparées entre elles, dans la même passe.

## 0. Résumé

- **Porté** : l'égaliseur à voisinage AVEUGLE du prototype (`ff1edge.rs`, variante
  `isi-aveugle+`) est dans le produit, module `vq_fast::ff1::neighbor`, appelé par
  `Ff1StateDecoder::prepare` juste avant `calibrate_with_known_at`. L'étalonnage a-hist64x2-w8 est
  INCHANGÉ ; l'étalonnage par zones 8 × 5 n'est PAS porté. Réglages du prototype : poids par zone
  8 × 5 (`b̂ = w0 + w1·s + w2·(s_g + s_d) + w3·(s_h + s_b)`), appris sur les seuls pilotes et
  bourrage, fenêtre causale de 8 états, toutes les cellules corrigées.
- **Option, coupée par défaut** : `Ff1ReceiverConfig::neighbor_eq` (donc aussi
  `RealtimeConfig::receiver`), `vorqalux fast-decode --neighbor-eq` (hors ligne et `--realtime`,
  marquée EXPÉRIMENTALE), champ JSON `neighbor_eq` de `FastSession` (faux par défaut ; refusé
  avant ce lot comme champ inconnu), banc `vq_fast_bench stages --neighbor-eq non|oui|les-deux` et
  `realtime --neighbor-eq`.
- **Produit = prototype, au bit près** (REJEU, F-r3 entière, `ff1-labreplay ff1-edge`, variante
  nouvelle `isi-produit+produit`) : **0 valeur souple différente sur 695 520 000** à chacun des
  codes 3 à 6 (621 états × 1 120 000 cellules), mêmes blocs perdus, même GMI.
- **Résultats (REJEU en coset, F-r3)** : blocs perdus 0 / 40 986 au code 4, **1 / 37 881** au
  code 5, **123 / 34 155** au code 6, GMI **0,9441** : exactement l'attendu du § 10 du rapport
  bord gauche (critère « au moins aussi bon » : tenu, à l'égalité). Produit actuel sur la même
  rafale : 257 / 2 822 / 5 708. Information par cellule 0,8662 → 0,9441 bit (×1,090).
- **`fast-decode --neighbor-eq` sur F-r3** (REJEU) : PASS, SHA-256 identique, 0 / 36 639 bloc perdu
  au code affiché (3), itérations LDPC moyennes 3,36 → 2,10 par bloc, accord des cellules de
  référence 95,52 % → 98,10 %.
- **Option coupée** : décodage inchangé. Identité hors ligne sur F-r3 contre `bin_avant` (TEST) :
  `codes.csv` identique octet pour octet, `etats.csv` et `images.csv` identiques sur toutes les
  colonnes hors durées. Tous les tests existants passent sans modification (§ 6).
- **Coût sur PC** (TEST, banc `stages`, un fil, 3 passes, binaire final, PC partagé) : égaliseur
  **3,0 à 3,9 ms p50 par état**, étalonnage 7,3–8,7 → 10,7–13,4 ms p50 (×1,46 à ×1,68) ; le
  LDPC baisse de 17,7–20,9 à 11,5–13,7 ms p50 (moins d'itérations) ; charge à 20 états/s
  (CALCUL) 1,86 / 2,05 / 2,12 cœurs sans contre 1,85 / 2,09 / 2,00 avec. Rejeu temps réel ×1 de
  F-r3 (3 fronts épinglés) : **tenu 2 fois sur 2 avec l'option** (et 2 sur 2 sans) ; étage
  d'étalonnage p50 13,6–13,7 → 17,1–17,5 ms, occupation 0,274–0,279 → 0,347–0,356 ; LDPC p50
  17,0 → 10,6–11,5 ms.
- **Variantes moins chères** (REJEU pour le gain, banc `stages` pour le coût, § 5.2) :
  application en `f32` : mêmes pertes et même GMI sur F-r3, −8 à −19 % sur l'égaliseur, mais plus
  d'égalité au bit près avec le prototype ; apprentissage un état sur 2 : 1 / 2 / 158 blocs perdus
  aux codes 4 / 5 / 6 (au lieu de 0 / 1 / 123), −12 à −30 % ; zones 1 × 1 : plus de pertes, pas
  moins cher. Aucune n'enlève plus d'un tiers du coût ; aucune n'est adoptée par défaut.
- **Téléphone (CALCUL, NOT RUN)** : le banc S24 a conclu qu'un égaliseur à voisinage en plus « ne
  tient pas en temps réel sans réduire le coût du front ». Par calcul, l'étage d'étalonnage bridé
  passerait de 28–30 ms à 35–50 ms par état : à ×1 (50 ms), tenu avec le facteur du temps réel,
  à la limite avec celui du banc d'un fil ; à ×1,25, limitant dans l'estimation haute (§ 5.4).
  À mesurer par le banc (§ 8.2).

## 1. Ce qui est porté, et où

| Élément | Fichier | Rôle |
|---|---|---|
| `NeighborEqConfig` (rx, ry, fenêtre ; défaut 8 × 5, 8 ; après relecture : `learn_every`, `apply_f32` pour mesurer des variantes, coupés par défaut, et `from_spec`), `NeighborEqualizer` (`equalize`, `discard_last`, `weights`), `accumulate`, `solve`, `apply` | `crates/fast/src/ff1/neighbor.rs` (nouveau) | égaliseur ; `accumulate` et `solve` sont `isi_add` et `isi_solve` du prototype, même ordre d'opérations |
| `Ff1StateDecoder::with_neighbor_eq`, `neighbor_eq` ; appel avant l'étalonnage ; retrait de la fenêtre si l'état est écarté ; `StateReport::neighbor_ms`, `neighbor_identity_zones` | `crates/fast/src/ff1/decode.rs` | point d'insertion (avant `calibrate_with_known_at`) |
| `Ff1ReceiverConfig::neighbor_eq` (défaut `None`), `Ff1ReceiverConfig::validate` ; `Ff1DecodeStage::from_config`, `with_neighbor_eq` (réglages invalides : égaliseur coupé, assertion en mise au point), `neighbor_eq`, `decoder` ; `Ff1Receiver::neighbor_eq` (égaliseur effectif) ; `Ff1DecodeStage::new` inchangé | `crates/fast/src/ff1/receiver.rs` | option hors ligne |
| fil d'étalonnage du pipeline construit par `from_config` ; réglages invalides refusés au démarrage (`RealtimeConfig::validate` → `Ff1ReceiverConfig::validate`) | `crates/fast/src/ff1/realtime.rs` | option en temps réel |
| `pub mod neighbor` et réexports | `crates/fast/src/ff1/mod.rs` | - |
| `--neighbor-eq` ; `fastdecode::run_with(o, neighbor_eq, …)` (`run` inchangé) ; `RealtimeOptions::neighbor_eq` ; champ `neighbor_eq` des rapports et ligne « égaliseur à voisinage : ACTIVÉ » | `apps/cli/src/{fastdecode,fastrealtime,cli}.rs` | CLI |
| champ `neighbor_eq` (faux par défaut) | `crates/ffi/src/session/fast/config.rs` | configuration JSON de `FastSession` |
| `stages --neighbor-eq non|oui|les-deux|oui:SPEC[,…]` (réglages suffixés `_egal`, `_egal_SPEC`, étage « dont égaliseur à voisinage »), `realtime --neighbor-eq` | `crates/fast/devbench/src/{main,stages,realtime}.rs` | banc |
| variante `isi-produit[:SPEC]+` : égaliseur du PRODUIT (variantes moins chères par SPEC), prototype recalculé sur la même piste et comparé valeur par valeur (`produit_prototype.csv`) | `crates/fast/labreplay/src/ff1edge.rs` | validation |

L'égaliseur ne touche que les valeurs souples (`soft`, `pilot_soft`) d'une copie de l'état gardée
dans ses tampons ; l'état assemblé d'origine n'est pas modifié. Durées : `calib_ms` comprend
l'égaliseur quand il est activé (c'est l'étage d'étalonnage), `neighbor_ms` en est la part.

## 2. Écarts au prototype

| Écart | Raison | Effet mesuré |
|---|---|---|
| Un état écarté par l'étalonnage (accord des références < 75 % : mauvaise identité) sort aussi de la fenêtre de l'égaliseur | le prototype rejouait à identité connue ; dans le produit, un état mal identifié apprendrait des poids sur de faux bits connus | aucun sur F-r3 : 0 état écarté (`produit_prototype.csv`, colonne `etats_ecartes`) ; contrôlé par TEST (`discarded_state_leaves_the_window`) |
| Fenêtre remise à zéro si la condition (`cond`) change | même règle que `PilotCalibrator` | aucun en FF1 (une seule condition) |
| Fenêtre remise à zéro à chaque époque | décodeur neuf à chaque époque (comme le prototype, qui la vidait à chaque époque) | identique |
| Zones par tables (rangée + colonne) au lieu de deux divisions par cellule ; sélection sans branchement des cellules observées ; pilotes parcourus rangée par rangée ; tampons gardés d'un état à l'autre | coût (§ 5.2) | aucun : mêmes sommes dans le même ordre (0 valeur différente au § 4.2 ; vecteur figé inchangé) |
| Aucun parallélisme (le prototype calculait les caractéristiques en parallèle) | déterminisme et budget d'un fil | aucun sur les valeurs |
| Nouvelle grille de même taille bordée mais d'autre forme : bordure reposée à 0,5 (correction de relecture) | défaut latent hors du chemin du produit (un décodeur neuf par époque) | aucun sur F-r3 (rejeu identique, § 4.2) ; TEST `a_new_grid_of_the_same_padded_size_resets_the_border` (échoue sans la correction, passe avec) |
| Variantes `learn_every > 1` et `apply_f32` (correction de relecture, mesure seulement) | chiffrer des variantes moins chères (§ 5.2) | aucun aux réglages par défaut (vecteur figé, rejeu au bit près) |

Rien d'autre ne diffère : mêmes zones (`region_of`, 8 × 5), même seuil de 200 cellules, même
régularisation `1e-6·n`, même pivot (le dernier à égalité, comme `max_by`), même refus de
`w1 ≤ 0`, mêmes conversions (`s_g + s_d` additionnés en `f32`, poids appliqués en `f64` puis
arrondis en `f32`), voisine absente ou non observée à 0,5, cellule jamais observée laissée NaN.

## 3. Déterminisme

- **Choix des flottants** : le front rend des `f32` et le gain mesuré est celui du prototype en
  `f64`. Une virgule fixe changerait les sorties sans gain de déterminisme : le module n'emploie
  que `+ − × ÷`, `abs`, `total_cmp` et les conversions `f32` ↔ `f64`, toutes définies au bit près
  par IEEE 754 (arrondi au plus proche) sur x86-64 comme sur aarch64 ; Rust ne contracte jamais
  `a·b + c` en FMA sans `mul_add` explicite ; aucune fonction de `libm` ; toutes les sommes sur un
  fil, dans un ordre fixe (pilotes par indice, cellules connues dans l'ordre du flux, états de la
  fenêtre du plus ancien au plus récent).
- **TEST** (`crates/fast/tests/ff1_neighbor.rs`) : deux passes identiques au bit près ; mêmes
  empreintes dans un pool `rayon` de 1 fil, de 8 fils et en mode séquentiel ; chaîne complète
  (rendu, caméra floue synthétique, récepteur avec l'option) identique en mode séquentiel et dans
  un pool de 8 fils.
- **Vecteur figé** (TEST, PC x86-64, Windows) : empreintes FNV-1a 64 des sorties et des poids de 6
  états synthétiques, écrites en dur dans `frozen_vector` (`9d4028108035c4e4`, `e1f7b84504ee3232`,
  `81112f7ecd09b413`, `95e683864697717f`, `75c29cc23f9c99b5`, `4d6a07bf16a23c2c` ; échantillon
  `0x3dab17f7`, `0x3f6bdd1d`). **Sur arm64 : NOT RUN** (commande au § 8.3).
- **REJEU** : produit et prototype égaux au bit près sur F-r3 entière (§ 4.2).

## 4. Résultats sur la rafale réelle F-r3 (REJEU)

### 4.1 `fast-decode --neighbor-eq` (code affiché 3)

| | option coupée | `--neighbor-eq` |
|---|---|---|
| statut, SHA-256 | PASS, `8c12a893…1955a` | PASS, `8c12a893…1955a` |
| blocs décodés / affichés | 36 639 / 36 639 | 36 639 / 36 639 |
| itérations LDPC moyennes par bloc (max) | 3,36 (14) | 2,10 (8) |
| accord des cellules de référence (pilotes et bourrage, décision dure = niveau émis) | 14 245 088 / 14 913 936 = 95,52 % | 14 630 769 / 14 913 936 = 98,10 % |
| débit utile | 1 745,4 Kio/s | 1 745,4 Kio/s |

Pièces : `fast-decode_F-r3_option_coupee.txt`, `fast-decode_F-r3_neighbor_eq.txt`,
`identite_hors_ligne.txt` (colonnes différentes attendues : `references_accord`, `iterations_*`).
Refait après la relecture avec le binaire final (`apres_relecture/`, SHA-256 du binaire dans
`binaires_sha256.txt`) : mêmes résultats ; `codes.csv` avec l'option identique octet pour octet à
celui d'avant la relecture (SHA-256 `749051a8e824f42d…`), 17 premières colonnes de `etats.csv`
aussi (`d9d930ca5c084032…`).
Le dénominateur de l'accord (CALCUL) : 621 états × (17 500 pilotes + 6 516 bits de bourrage).

### 4.2 Rejeu en coset des codes 3 à 6 avec l'implémentation du produit

`ff1-labreplay ff1-edge --shift-every 0 --variants produit,isi-aveugle+produit,isi-produit+produit`
(pièces `F-r3/`). Blocs perdus / blocs affichés :

| Variante | code 3 | code 4 | code 5 | code 6 | GMI (code 3) |
|---|---|---|---|---|---|
| produit actuel (a-hist64x2-w8) | 0 / 36 639 | 257 / 40 986 (0,627 %) | 2 822 / 37 881 (7,450 %) | 5 708 / 34 155 (16,712 %, dont 7 mots faux) | 0,8662 |
| prototype `isi-aveugle+produit` | 0 | 0 | 1 (0,003 %) | 123 (0,360 %) | 0,9441 |
| **produit L8c `isi-produit+produit`** | **0** | **0** | **1 (0,003 %)** | **123 (0,360 %)** | **0,9441** |
| attendu (§ 10 du rapport bord gauche) | - | 0 | 1 | 123 | 0,9441 |

**Ce que ce rejeu valide, et ce qu'il ne valide pas.** Aux codes 4 à 6 (et 3), c'est le MODULE
de l'égaliseur du produit (`NeighborEqualizer::equalize`) qui est comparé au prototype : l'outil
l'appelle avec SES cellules connues et SES positions, puis `PilotCalibrator::calibrate_with_known`.
Le chemin complet du récepteur (`Ff1StateDecoder::prepare` : `Ff1Geometry::known_cells`, positions
du décodeur, `calibrate_with_known_at`, retrait de la fenêtre d'un état écarté) n'est exercé sur des
données réelles qu'au code affiché 3, par `fast-decode --neighbor-eq` (§ 4.1). Les pertes des codes
4 à 6 sont donc celles du module dans la chaîne de l'outil, pas un décodage du récepteur.

Refait après les corrections de relecture (§ 11) avec l'arbre corrigé (pièces `F-r3_variantes/`) :
`variantes.csv`, `variantes_zones.csv` et `variantes_tranches.csv` sont identiques octet pour
octet aux pièces `F-r3/` pour les trois variantes d'origine, et `isi-produit+produit` reste à
0 valeur différente sur 695 520 000 à chaque code (REJEU).

Contrôle `produit_prototype.csv` : 0 valeur souple différente (comparaison des bits `f32`) sur
695 520 000 à chacun des codes 3, 4, 5 et 6 ; 0 état écarté de la fenêtre. Reproduction du
produit par l'outil : 0 cellule différente sur 837 388 650. Itérations LDPC moyennes au rejeu :
3,37 / 5,00 / 9,78 / 18,17 (produit) contre 2,10 / 2,24 / 2,50 / 3,07 (égaliseur) aux codes 3 à 6.

Dispersion par tranche (8 tranches d'états consécutifs, `variantes_tranches.csv`, perdus en %,
médiane [min ; max]) : code 5, produit 7,18 [5,11 ; 13,07] contre égaliseur 0 [0 ; 0,02] ; code 6,
17,18 [9,39 ; 24,29] contre 0,02 [0 ; 1,42] (mêmes valeurs pour prototype et produit L8c).

### 4.3 Information par cellule (GMI, une cellule sur quatre, piste du code 3)

| Colonne de zones | zx 0 | zx 1 | zx 2 | zx 3 | zx 4 | zx 5 | zx 6 | zx 7 | ensemble |
|---|---|---|---|---|---|---|---|---|---|
| GMI avant (produit) | 0,688 | 0,834 | 0,937 | 0,927 | 0,943 | 0,903 | 0,740 | 0,958 | 0,8662 |
| GMI après (égaliseur L8c) | 0,879 | 0,953 | 0,993 | 0,982 | 0,984 | 0,949 | 0,820 | 0,993 | 0,9441 |
| erreur de signe des LLR avant (%) | 8,67 | 4,99 | 1,26 | 1,46 | 1,15 | 2,37 | 6,78 | 0,76 | 3,43 |
| erreur de signe des LLR après (%) | 3,12 | 1,07 | 0,08 | 0,34 | 0,23 | 0,91 | 5,16 | 0,03 | 1,37 |

(`variantes_zones.csv` ; « ensemble » : `variantes.csv` pour la GMI, CALCUL pour l'erreur de
signe.) Gain ×1,090 (CALCUL : 0,9441 ÷ 0,8662). La tache de droite (zx 6) reste le poste le plus
lourd (5,16 %), comme au rapport bord gauche.

## 5. Coût

Toutes les durées de cette section sont relevées par les outils prévus (banc `vq_fast_bench
stages` pour le coût par étage, rapport de `fast-decode --realtime` pour le temps réel), sur ce PC
**partagé**, avec le binaire FINAL (arbre corrigé après relecture, § 11). Les pièces d'avant la
relecture (`cout_pc/stages_pc_{a,b,c}.*`, `temps_reel_pc/*.txt`) sont gardées mais ne sont plus
citées : la passe `a` y mesurait une version intermédiaire du module.

### 5.1 Par étage, un fil (TEST, `vq_fast_bench stages`)

Extrait RÉEL de F-r3 (images 300 à 325, celui du banc du téléphone,
`work/ff1/L8a/banc/prep/extrait`), réglage `suivi_n2` (celui du temps réel), six réglages en
alternance à chaque répétition (sans égaliseur, égaliseur livré, quatre variantes moins chères :
§ 5.2), 6 répétitions, 102 états mesurés par réglage, un fil non épinglé (Windows). Trois passes
consécutives (`cout_pc/apres_relecture/stages_pc_{a,b,c}.txt`, script `stages.sh`). ms par état,
p50 (moyenne) :

| Passe | étalonnage sans | étalonnage avec | dont égaliseur | LDPC sans | LDPC avec | itérations par bloc, moyenne (sans / avec) |
|---|---|---|---|---|---|---|
| a | 7,32 (8,14) | 10,66 (11,76) | 3,02 (3,37) | 17,75 (19,46) | 11,50 (12,01) | 3,36 / 2,08 |
| b | 7,99 (8,82) | 13,42 (13,64) | 3,86 (4,31) | 20,91 (21,27) | 13,66 (13,55) | 3,36 / 2,08 |
| c | 8,74 (9,16) | 13,04 (13,24) | 3,46 (3,91) | 20,83 (21,80) | 13,46 (13,22) | 3,36 / 2,08 |

Charge (CALCUL du banc à partir des moyennes TEST, cœurs de cette classe, 30 images/s) :

| Passe | 15 états/s, sans / avec | 20 états/s (cadence de F-r3), sans / avec |
|---|---|---|
| a | 1,72 / 1,72 | 1,86 / 1,85 |
| b | 1,89 / 1,95 | 2,05 / 2,09 |
| c | 1,96 / 1,86 | 2,12 / 2,00 |

Mêmes blocs (1 003 / 1 003) et même `empreinte_decodage` (`5062269c0c5cacaf`) avec et sans
l'option ; empreintes des blocs et des états différentes (itérations) ; identiques d'une
répétition à l'autre dans chaque réglage ; réglage sans l'option : mêmes empreintes que les passes
d'avant la relecture (`empreinte_etats e1b53c5f246ea2c8`). L'égaliseur coûte **3,0 à 3,9 ms p50
par état** (3,4 à 4,3 ms en moyenne) ; l'étage d'étalonnage passe de ×1,46 à ×1,68 au p50
(×1,45 à ×1,55 en moyenne) (CALCUL) ; le LDPC baisse de 35 % au p50 (CALCUL : 11,50 ÷ 17,75 et
13,66 ÷ 20,91) ; la charge totale à 20 états/s reste dans la dispersion entre passes (−0,12 à
+0,04 cœur).

### 5.2 Variantes moins chères : gain (REJEU) et coût (TEST)

Deux variantes du module, réglables seulement par les outils (`NeighborEqConfig::learn_every`,
`NeighborEqConfig::apply_f32`, lues par `NeighborEqConfig::from_spec` ; coupées par défaut, sans
effet sur les sorties quand elles le sont : vecteur figé et rejeu inchangés), plus les zones
réduites (1 × 1, réglage existant). **Gain** : rejeu en coset de F-r3 entière par l'outil de labo
avec l'implémentation du PRODUIT (`isi-produit:SPEC+produit`, pièces `F-r3_variantes/`).
**Coût** : étage « dont égaliseur à voisinage » du banc `stages` (§ 5.1, mêmes passes), ms p50 par
état.

| Variante (spec) | perdus code 4 / 5 / 6 (sur 40 986 / 37 881 / 34 155) | GMI (code 3) | erreur de signe (CALCUL) | itérations moy. code 6 | égaliseur p50, passes a / b / c | écart au livré (CALCUL, p50) |
|---|---|---|---|---|---|---|
| sans égaliseur (produit actuel) | 257 / 2 822 / 5 708 | 0,86623 | 3,43 % | 18,17 | - | - |
| **livré** (défaut : 8 × 5, fenêtre 8, chaque état, `f64`) | **0 / 1 / 123** | **0,94414** | 1,37 % | 3,07 | 3,02 / 3,86 / 3,46 | - |
| application en `f32` (`f32`) | 0 / 1 / 123 | 0,94414 | 1,37 % | 3,07 | 2,77 / 3,11 / 3,15 | −8 % / −19 % / −9 % |
| apprentissage un état sur 2 (`k2`) | 1 / 2 / 158 | 0,94416 | 1,37 % | 3,12 | 2,65 / 2,71 / 2,95 | −12 % / −30 % / −15 % |
| apprentissage un état sur 4 (`k4`) | 1 / 2 / 158 | 0,94419 | 1,37 % | 3,12 | NOT RUN | - |
| `f32` et un état sur 2 (`f32:k2`) | 1 / 2 / 158 | 0,94416 | 1,37 % | 3,12 | 2,78 / 2,51 / 2,74 | −8 % / −35 % / −21 % |
| zones 1 × 1 (`z1x1`) | 0 / 43 / 338 | 0,93685 | 1,45 % | 3,83 | 3,14 / 3,80 / 3,83 | +4 % / −2 % / +11 % |

Lecture :

- L'**application en `f32`** donne exactement les mêmes pertes et la même GMI (à 5 décimales) que
  la version livrée sur F-r3, mais 479 millions de valeurs souples sur 695 millions diffèrent de
  celles du prototype (`produit_prototype.csv`, colonne `reglages_du_prototype` = `non`) :
  l'égalité au bit près avec le prototype validé est perdue, pas l'efficacité sur cette rafale.
  Gain de coût mesuré : 0,25 à 0,75 ms par état (p50).
- L'**apprentissage un état sur 2** coûte 1 / 1 / 35 blocs perdus de plus aux codes 4 / 5 / 6 et
  fait gagner 0,4 à 1,2 ms (p50) ; un état sur 4 ne perd pas davantage (coût non mesuré).
- Les **zones 1 × 1** ne coûtent pas moins (l'application parcourt toutes les cellules quel que
  soit le nombre de zones) et perdent nettement plus aux codes 5 et 6 : à écarter.
- Les écarts de coût sont du même ordre que la dispersion entre passes de ce PC partagé (version
  livrée : 3,02 à 3,86 ms d'une passe à l'autre) ; aucune variante n'enlève plus d'un tiers du coût
  de l'égaliseur. Le poste dominant reste l'application à toutes les cellules.

Pistes non mesurées (NOT RUN) : voisinage horizontal seul (une addition et un produit de moins
par cellule sur environ six opérations : au plus ≈ −20 % de l'application, CALCUL ; perd la
correction verticale, diaphonie verticale 0,30–0,34 en haut au centre au rapport bord gauche) ;
fusion de l'application avec la table des LLR (un seul passage sur les 1,1 M cellules) et sortie
de ce passage du fil séquentiel d'étalonnage (l'étalonnage n'a besoin des valeurs égalisées que
pour les ≈ 24 000 cellules connues) : identique au bit près, mais demande de remanier l'étage.

### 5.3 Temps réel ×1 de F-r3 sur PC (REJEU + TEST)

`vorqalux fast-decode --realtime --speed 1 --front-threads 3 --pin p-cores --read-ahead 32
[--neighbor-eq]`, F-r3 entière, en alternance, binaire final (`temps_reel_pc/apres_relecture/` ;
`occupation.csv` produit par `occupation.py` à partir de `thread_busy` du rapport) :

| Passe | Temps réel | États perdus | Blocs | Étalonnage p50 / p95 (ms) | LDPC p50 / p95 (ms) | Occupation du fil d'étalonnage | Occupation des 2 fils LDPC (somme) | Fils occupés |
|---|---|---|---|---|---|---|---|---|
| sans 1 | TENU | 0 | 36 639 / 36 639 | 13,7 / 16,7 | 17,0 / 23,6 | 0,279 | 0,356 | 1,74 |
| avec 1 | TENU | 0 | 36 639 / 36 639 | 17,5 / 22,5 | 11,5 / 16,8 | 0,356 | 0,242 | 1,73 |
| sans 2 | TENU | 0 | 36 639 / 36 639 | 13,6 / 16,2 | 17,0 / 24,0 | 0,274 | 0,358 | 1,71 |
| avec 2 | TENU | 0 | 36 639 / 36 639 | 17,1 / 22,1 | 10,6 / 15,6 | 0,347 | 0,224 | 1,66 |

PASS et SHA-256 identique dans les quatre passes. Deux passes par réglage seulement : la tenue
n'est établie que pour ces passes, sur ce PC, à ×1.

### 5.4 Le téléphone tiendrait-il ? (CALCUL, NOT RUN)

Le banc du téléphone a conclu (`FF1_L8_banc_S24.md` § 4) : « un profil qui demanderait 30 états/s
au lieu de 20, ou un **égaliseur à voisinage en plus, ne tient pas en temps réel sans réduire le
coût du front** (échantillonnage et recalage) ou sans passer une partie du calcul sur GPU ». Ce
lot ne contredit pas cette conclusion par une mesure : il la NUANCE par un CALCUL, à vérifier sur
l'appareil (§ 8.2).

Données du téléphone (`FF1_L8_banc_S24.md`, `data/ff1_L8_banc_S24/tableau.md`, option coupée) :
étage d'étalonnage p50 20,9 ms à froid, 28 à 30 ms une fois le bridage installé ; LDPC p50
31,3 ms à froid, 34,2 à 39,0 ms bridé. Facteurs de l'option mesurés sur PC (p50, binaire final) :

- étage d'étalonnage en temps réel (§ 5.3) : 17,1 ÷ 13,6 = ×1,26 à 17,5 ÷ 13,7 = ×1,28 ; au banc
  `stages` d'un fil (§ 5.1) : 10,66 ÷ 7,32 = ×1,46 à 13,42 ÷ 7,99 = ×1,68 ;
- LDPC : 10,6 ÷ 17,0 = ×0,62 à 11,5 ÷ 17,0 = ×0,68 (temps réel) ; ×0,65 (`stages`).

Étage d'étalonnage du téléphone avec l'option (facteurs ×1,26 à ×1,68 appliqués aux p50 du
téléphone ; occupation = durée ÷ budget par état d'un seul fil) :

| Téléphone | étalonnage estimé avec l'option | à ×1 (20 états/s, 50 ms) | à ×1,25 (40 ms) | à ×1,5 (33,3 ms) |
|---|---|---|---|---|
| à froid (20,9 ms) | 26,3 à 35,1 ms | 0,53 à 0,70 | 0,66 à 0,88 | 0,79 à 1,05 |
| bridé (28 à 30 ms) | 35,2 à 50,4 ms | 0,70 à 1,01 | 0,88 à 1,26 | 1,06 à 1,51 |

Lecture : à froid, l'étage tiendrait à ×1 et à ×1,25. **Bridé, à ×1, il tiendrait avec le
facteur du temps réel (0,70 à 0,72) mais serait à la limite avec le facteur du banc d'un fil
(jusqu'à 1,01)** ; à ×1,25 bridé, il dépasserait son budget dans l'estimation haute : l'étage
d'étalonnage, sur un seul fil, deviendrait l'étage limitant. Le LDPC (2 fils) s'allégerait de
11 à 15 ms par état bridé (CALCUL : 34,2–39,0 × 0,32–0,38), mais cet allègement ne rend pas de
temps au fil d'étalonnage, qui est séquentiel ; et au-delà de ×1,25 ce sont les fronts qui
saturent les cœurs (`FF1_L8_banc_S24.md` § 4). Les variantes moins chères (§ 5.2) n'enlèvent au
mieux qu'un tiers du coût de l'égaliseur. Ces transpositions supposent que le rapport de coût
PC / téléphone est le même pour l'égaliseur que pour l'étalonnage actuel, que la baisse du LDPC
(propre à F-r3 au code 3, itérations 3,36 → 2,10) se retrouve sur l'appareil, et elles partent de
p50 ; rien de cela n'est vérifié : la mesure sur l'appareil est NOT RUN (§ 8.2).

## 6. Tests et validation

Nouveaux tests :

- `crates/fast/src/ff1/neighbor.rs` (unitaires) : poids exacts d'un système connu, refus des
  systèmes mal posés (trop peu de cellules, singulier, NaN) ; réglages invalides refusés.
- `crates/fast/tests/ff1_neighbor.rs` (14 tests) : (a) canal synthétique 240 × 120 cellules à
  diaphonie connue (horizontale 0,35 dans le quart gauche, verticale 0,35 dans le cinquième du
  haut, bruit 0,06) : poids = moindres carrés de référence écrits indépendamment (écart < 1e-6),
  `w2 < −0,15` là où la diaphonie est horizontale, `w3 < −0,15` là où elle est verticale,
  |w| < 0,03 ailleurs, erreur dure divisée par plus de 4 dans les zones à diaphonie et non
  dégradée ailleurs ; cellules jamais observées laissées telles, identité sans cellule connue ;
  état écarté retiré de la fenêtre ; (b) déterminisme (§ 3) ; (c) **option coupée = décodeur
  d'avant le lot** : empreintes FNV-1a 64 de deux chaînes complètes (caméra dégradée, 6 états :
  `74572a959b4e0dc7` ; caméra floue, 8 états : `46d84b8e5cd84f94`) relevées sur l'arbre D'AVANT
  le lot (`git archive` du commit `76a8b65`, mêmes fonctions de test,
  `apres_relecture/l8c_avant.rs`, `empreintes_avant_le_lot.txt`) et écrites en dur ;
  `Ff1ReceiverConfig::validate` ; réglages invalides passés au récepteur : égaliseur coupé,
  décodage de l'option coupée, jamais le décodeur (assertion dans les compilations de mise au
  point) ; chaîne complète sur caméra floue synthétique (SIMULATION, 3 passes de flou
  binomial) : accord des références 92 422 → 105 659, blocs décodés 57 → 80 sur 8 états,
  itérations 3 033 → 161 ; (d) vecteur figé (inchangé après la relecture) ; (e) **pipeline
  `Ff1Realtime` avec l'option** (1 front + 1 LDPC, 3 + 2) = `Ff1Receiver` hors ligne avec
  l'option, et différent de l'option coupée ; option coupée (2 + 1) = hors ligne coupé ;
  changement de grille de même taille bordée (98 × 48 puis 48 × 98) = égaliseur neuf (ce test
  échoue sans la correction : TEST fait en retirant la ligne puis en la remettant) ; lecture des
  réglages `from_spec` ; apprentissage un état sur 2 (poids réutilisés, fenêtre, retrait) ;
  application en `f32` proche de `f64` (écart < 1e-5).
- `apps/cli/tests/ff1_neighbor_eq.rs` (SIMULATION, petit format) : hors ligne avec l'option,
  PASS et SHA-256 ; (e) rejeu cadencé strict avec l'option = hors ligne avec l'option
  (17 premières colonnes de `etats.csv`, comme `realtime_replay_matches_the_offline_decoder`,
  inchangé) **et différent de l'option coupée** ; option acceptée par le binaire, hors ligne et
  avec `--realtime`.
- `crates/ffi/src/session/fast/config.rs` : `neighbor_eq` faux par défaut, appliqué au pipeline,
  valeur non booléenne et faute de frappe refusées.
- `crates/fast/devbench/src/stages.rs` : réglages `non`, `oui`, `les-deux`, `oui:SPEC`.
- `crates/fast/labreplay/src/ff1edge.rs` (unitaire) : réglages par défaut du produit = prototype,
  variantes `isi-produit:SPEC+` lues, spec invalide refusée.
- `quatre_rafales/rejeu4_L8c.sh` (TEST) : lancé avec `/usr/bin/false` à la place de
  `ff1-labreplay` sur le dossier local de la séance B : `rc=1` pour chaque rafale et code de
  sortie 1 (le script d'avant la relecture aurait rendu 0).

Validation finale (TEST, 2026-12-05, refaite entièrement après les corrections de relecture,
machine partagée) : voir § 11.2.

## 7. Limites et NOT RUN

- **Une seule rafale rejouée localement** (F-r3, la rafale qui a servi à régler le prototype) ;
  F-r1, F-r2, F-r4 avec l'implémentation du produit : NOT RUN (pas de brut local ; script prêt,
  § 8.1). L'égalité au bit près avec le prototype sur F-r3 laisse attendre les chiffres du § 10 du
  rapport bord gauche sur les trois autres, sans le prouver.
- **Codes 4 à 6 jamais affichés dans ces conditions** : pertes prédites par le rejeu en coset,
  avec le MODULE de l'égaliseur du produit appelé par l'outil ; le chemin complet du récepteur
  n'est vérifié sur données réelles qu'au code affiché 3 (§ 4.2).
- **Réglages effectifs de `FastSession`** : `neighbor_eq` n'apparaît pas encore dans la vue de
  configuration (`ConfigView`, instantané complet et ligne `start` de la trace) : les fichiers
  concernés sont hors du périmètre d'écriture du lot ; correctif prêt (§ 8.4), à appliquer AVANT
  toute séance téléphone avec l'option.
- **Téléphone : NOT RUN** (coût, tenue, identité arm64 du vecteur figé et des empreintes).
- Coût mesuré sur un PC partagé, fil non épinglé pour `stages` (processeur hybride : un état peut
  tomber sur un cœur lent) ; deux passes temps réel par réglage ; écart entre passes du même
  ordre que le gain des variantes moins chères (§ 5.2).
- Variantes moins chères : gain mesuré sur F-r3 seulement (la rafale de réglage) ; `k4` sans
  mesure de coût ; voisinage horizontal seul et fusion avec la table des LLR : NOT RUN.
- Allocations : aucune allocation par état dans l'égaliseur en régime établi par construction
  (tampons gardés, `clone_from`, tampon de fenêtre recyclé) ; non compté par un test
  d'allocations (le test `fast_alloc` de `vq-ffi` porte sur l'option coupée).
- `MIN_CELLS`, zones, fenêtre : choix du prototype réglé sur F-r3, non rebalayés ici.

## 8. Pour l'orchestrateur (NOT RUN ici)

### 8.1 Quatre rafales sur la machine de calcul

Compiler `ff1-labreplay` sur l'arbre du lot (Cargo.lock du labo, voir `crates/fast/src/lib.rs`),
puis, à côté des pièces :

```text
RAYON_NUM_THREADS=8 research/reports/data/ff1_L8c/quatre_rafales/rejeu4_L8c.sh \
    <ff1-labreplay> <dossier seanceB-20261204> <dossier des fichiers émis f24m.bin f30m.bin> \
    [<sortie>] [<vorqalux>]
```

Attendu : dans chaque `F-rN/summary.txt`, « 0 valeurs souples différentes » pour
`isi-produit+produit` aux quatre codes, et `isi-produit+produit` égal à `isi-aveugle+produit` (au
plus un écart si un état est écarté, colonne `etats_ecartes`) ; référence : tableau du § 10 du
rapport bord gauche. Les variantes `isi-produit:f32+produit` et `isi-produit:k2+produit` (marquées
« réglages différents ») donnent le gain des variantes moins chères sur les quatre rafales. Avec
le 5ᵉ argument, `fast-decode --neighbor-eq --expect-sha256 <SHA du fichier émis>` de chaque rafale
(PASS contrôlé contre le fichier émis, blocs perdus au code affiché). Code de sortie du script :
1 si un outil a échoué (code relevé avant le filtrage de sa sortie), 0 sinon.

### 8.2 Banc du téléphone avec l'option

Le script `research/tools/ff1_bench_phone.sh` ne sait pas passer d'option au banc : **il doit changer**
(changement indiqué, non fait). Proposition :

1. Nouvelle option `--neighbor-eq` du script (`run` et `prepare`).
2. `prepare` : référence PC `stages --capture "$excerpt" --repeat 3 --neighbor-eq les-deux …`
   (la comparaison des empreintes se fait par nom de réglage : `complet_egal`, `suivi_n2_egal`
   doivent exister dans la référence).
3. `run` : ajouter `--neighbor-eq les-deux` à chaque `stages … --affinity $c …` ; ajouter deux
   étapes `realtime --capture $DEV/extrait --seconds $rt_s --speed 1 --front-threads 3
   --neighbor-eq --label x1_f3_egal --out $DEV/out` et `… --front-threads 4 --neighbor-eq --label
   x1_f4_egal …`, après les étapes existantes ; dans la synthèse, la ligne « dont égaliseur à
   voisinage » et l'occupation du fil `vq-ff1-etalonnage`.
4. Le délai global (255 s) ne suffira pas pour `les-deux` sur toutes les classes : passer
   `--quick`, ou limiter `stages` aux classes c1 et c3.
5. Facultatif (si l'étage d'étalonnage se montre limitant) : `--neighbor-eq les-deux,oui:f32,oui:k2`
   à `stages` sur la classe c3 seulement, pour le coût des variantes moins chères sur l'appareil.
6. Préalable : appliquer le correctif de la vue de configuration (§ 8.4), pour que les pièces de
   `FastSession` disent si l'option était active.

Ensuite : `research/tools/ff1_bench_phone.sh prepare --capture <F-r3> --frames 300..326 --prep <nouveau
dossier>` (la préparation actuelle est périmée par ce lot), puis
`research/tools/ff1_bench_phone.sh run --prep <même dossier> --neighbor-eq`. Pour la tenue bridée, refaire
`soutenu2.sh` (pièces `data/ff1_L8_banc_S24/`) avec `--neighbor-eq` ajouté aux commandes
`realtime`. Mesures attendues : étalonnage p50 et occupation avec l'option, à froid et bridé ; ×1
et ×1,25 avec 3 et 4 fronts ; `compare` des réglages `_egal` contre le PC (identité arm64 de la
chaîne avec l'égaliseur).

### 8.3 Vecteur figé sur arm64

`cargo ndk -t arm64-v8a test -p vq-fast --test ff1_neighbor --release --offline --no-run`, pousser
l'exécutable de test, puis `adb shell <exécutable> --test-threads=1` : les 14 tests doivent passer,
dont `frozen_vector` (empreintes écrites en dur ; critère de l'identité PC / arm64 de
l'égaliseur) et `option_off_is_the_decoder_of_before` (empreintes de la chaîne complète, caméra
synthétique comprise, relevées sur PC). En compilation `--release`, le test
`invalid_settings_cut_the_equalizer_never_the_decoder` vérifie le repli (égaliseur coupé) au lieu
de l'assertion. À défaut, la comparaison des empreintes des réglages `_egal` du banc (§ 8.2)
établit la même identité sur une rafale réelle.

### 8.4 Vue de configuration de `FastSession` (correctif prêt, NON appliqué)

Hors du périmètre d'écriture du lot (`crates/ffi/src/session/fast/snapshot.rs` et `ingest.rs`) :
`neighbor_eq` doit entrer dans `ConfigView` (« réglages effectifs » de l'instantané complet et de
la ligne `start` de la trace), sans quoi une séance téléphone avec l'option ne le dit pas dans ses
pièces. Correctif (deux lignes et un test), préparé hors dépôt :
`work/ff1/L8c/correcteur/ffi_configview.patch` (à appliquer depuis la racine du dépôt par
`patch -p1`) :

```text
snapshot.rs, struct ConfigView, après `pub fingerprint: bool,` :
    /// Égaliseur à voisinage (EXPÉRIMENTAL, lot L8c).
    pub neighbor_eq: bool,
ingest.rs, fn config_view, après `fingerprint: c.fingerprint,` :
        neighbor_eq: c.neighbor_eq,
ingest.rs, mod tests : config_view_reports_the_neighbor_equalizer (faux par défaut, vrai avec
{"neighbor_eq": true}, présent dans le JSON sérialisé)
```

L'interface Kotlin ne lit pas `ConfigView` champ par champ (elle ne fait qu'écrire la
configuration) : un champ de plus est sans effet sur l'application.

## 9. Texte proposé pour l'ADR 0012 : « Précisions du lot L8c » (NON inséré)

> ## Précisions du lot L8c (2026-12-05)
>
> Ajout du lot L8c (égaliseur à voisinage dans le récepteur) ; les décisions ci-dessus ne sont
> pas réécrites. Preuves : `research/reports/FF1_L8c_egaliseur.md`, pièces
> `research/reports/data/ff1_L8c/`. **Rien n'a tourné sur le téléphone.**
>
> | Point de l'ADR | Précision ou contradiction | Preuve |
> |---|---|---|
> | D3 et L1 : pas d'égalisation entre cellules ; précision L8b (égaliseur à voisinage aveugle, outil de labo seulement) | Porté dans le produit en OPTION EXPÉRIMENTALE, coupée par défaut (`vq_fast::ff1::neighbor`, avant l'étalonnage a-hist64x2-w8 inchangé ; zones 8 × 5, fenêtre de 8 états, pilotes et bourrage) : `Ff1ReceiverConfig::neighbor_eq`, `fast-decode --neighbor-eq`, champ `neighbor_eq` de `FastSession`, banc. Option coupée : décodage identique au bit près (F-r3 contre le binaire d'avant ; empreintes synthétiques relevées sur l'arbre d'avant). Module de l'égaliseur du produit égal au prototype au bit près (F-r3, 0 valeur sur 695 520 000 par code) ; en coset (module appelé par l'outil de labo), codes 4 / 5 / 6 : 0 / 1 / 123 blocs perdus (produit actuel : 257 / 2 822 / 5 708), GMI 0,866 → 0,944 ; chemin complet du récepteur vérifié sur données réelles au code affiché 3 seulement (`fast-decode`, PASS, 0 bloc perdu) | rapport § 4 (REJEU) |
> | Écart au prototype | Un état écarté de l'étalonnage (mauvaise identité) sort aussi de la fenêtre de l'égaliseur | rapport § 2 (TEST) |
> | D6 : budget de l'étage d'étalonnage | Sur PC, +3,0 à 3,9 ms p50 par état pour l'égaliseur (étage d'étalonnage ×1,26 à ×1,28 en temps réel, ×1,46 à ×1,68 au banc d'un fil) mais LDPC −35 % (itérations 3,36 → 2,10 au code 3) : charge totale dans la dispersion entre passes ; ×1 tenu 2 fois sur 2 avec l'option (F-r3, 3 fronts). Téléphone : le banc S24 concluait qu'un égaliseur à voisinage en plus ne tient pas sans réduire le coût du front ; par CALCUL, étage d'étalonnage bridé à 35–50 ms pour 50 ms à ×1 (tenu à la limite), limitant à ×1,25 ; variantes moins chères (application `f32`, apprentissage un état sur 2) : au plus −35 % sur l'égaliseur ; **à mesurer** (banc, NOT RUN) | rapport § 5 (TEST, REJEU, CALCUL) |
> | D3 : identité PC / téléphone | Opérations de base `f32`/`f64` dans un ordre fixe, sans `libm`, sans FMA, sans parallélisme ; vecteur figé écrit en dur ; arm64 NOT RUN | rapport § 3 |
>
> Activation par défaut : NON décidée. Préalables : rejeu des quatre rafales avec l'implémentation
> du produit, option tracée dans la vue de configuration de `FastSession`, banc sur l'appareil
> avec l'option (coût et tenue, à froid et bridé), identité arm64.

## 10. Commandes pour régénérer

```text
source tools/env.sh
# Tests (vq-fast, CLI, ffi) :
cargo test -p vq-fast --offline --test ff1_neighbor -- --test-threads=8
cargo test -p vorqalux --offline --test ff1_neighbor_eq
cargo test -p vq-ffi --lib --offline config
# Binaire :
cargo build --release -p vorqalux --offline
# Identité hors ligne et décodage avec l'option (F-r3) :
sh research/reports/data/ff1_L8c/identite_hl.sh
python research/reports/data/ff1_L8b/protocole/identite_hl.py <hl>/avant bin_avant <hl>/lot bin_L8c
# Rejeu en coset (F-r3) :
cd crates/fast/labreplay && cp ../../../research/lab/Cargo.lock .
CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-labreplay cargo build --release --offline
RAYON_NUM_THREADS=8 <ff1-labreplay> ff1-edge --capture <F-r3>/capture/s1_F-r3_143150 \
    --file <f30m.bin> --txlog <F-r3>/tx_log.jsonl --out <sortie> --shift-every 0 \
    --variants produit,isi-aveugle+produit,isi-produit+produit
rm Cargo.lock
# Variantes moins chères (gain, F-r3) : script research/reports/data/ff1_L8c/F-r3_variantes/edge.sh
#   (--variants produit,isi-aveugle+produit,isi-produit+produit,isi-produit:f32+produit,
#    isi-produit:k2+produit,isi-produit:k4+produit,isi-produit:z1x1+produit,
#    isi-produit:f32:k2+produit)
# Coût par étage (PC) :
cd crates/fast/devbench && cp ../../../Cargo.lock .
CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-devbench cargo build --release --offline
rm Cargo.lock
sh research/reports/data/ff1_L8c/cout_pc/apres_relecture/stages.sh a b c
#   (vq_fast_bench stages --capture <extrait F-r3 300..325> --markers suivi
#    --neighbor-eq non,oui,oui:f32,oui:k2,oui:f32:k2,oui:z1x1 --repeat 6 --out <sortie>)
# Temps réel ×1 (PC) :
sh research/reports/data/ff1_L8c/temps_reel_pc/apres_relecture/rt.sh
python research/reports/data/ff1_L8c/temps_reel_pc/apres_relecture/occupation.py <rt>/coupe1 <rt>/egal1 …
# Identité hors ligne et décodage avec l'option, binaire final :
sh research/reports/data/ff1_L8c/apres_relecture/identite_hl.sh
# Empreintes d'avant le lot (vérification de option_off_is_the_decoder_of_before) :
git archive 76a8b65 crates apps Cargo.toml Cargo.lock fixtures | tar -x -C <arbre>
cp research/reports/data/ff1_L8c/apres_relecture/l8c_avant.rs <arbre>/crates/fast/tests/
cd <arbre> && CARGO_TARGET_DIR=<cible PROPRE, pas .target/main> cargo test -p vq-fast \
    --offline --test l8c_avant -- --nocapture
```

## 11. Corrections après relecture

Deux relectures adverses (exactitude, mesures) ont relevé 13 constats. Chacun a été corrigé ou
traité ci-dessous ; les rejeux et mesures touchés ont été refaits avec l'arbre corrigé (binaires
dans `apres_relecture/binaires_sha256.txt`). Pièces nouvelles : `F-r3_variantes/`,
`cout_pc/apres_relecture/`, `temps_reel_pc/apres_relecture/`, `apres_relecture/` ; les pièces
d'avant la relecture sont gardées telles quelles.

### 11.1 Constats et suites données

| # | Constat | Gravité | Suite donnée |
|---|---|---|---|
| E1 | `neighbor_eq` absent de la vue de configuration de `FastSession` (`ConfigView`, instantané et trace) | important | **Non corrigé dans le dépôt** : `snapshot.rs` et `ingest.rs` sont hors du périmètre d'écriture du lot. Correctif de deux lignes et un test préparé hors dépôt (`work/ff1/L8c/correcteur/ffi_configview.patch`, § 8.4), compilé et testé dans une copie de l'arbre avec une cible séparée (§ 11.2) ; inscrit comme préalable au banc téléphone (§ 8.2, § 9) et dans les limites (§ 7). À appliquer par l'orchestrateur. |
| E2 | Bordure périmée après un changement de grille de même taille bordée | mineur | Corrigé (`neighbor.rs` : grille bordée reposée à chaque nouvelle grille). Test `a_new_grid_of_the_same_padded_size_resets_the_border` (98 × 48 puis 48 × 98) : échoue sans la correction, passe avec (TEST). Sans effet sur le chemin du produit : rejeu F-r3 identique octet pour octet (§ 4.2), vecteur figé inchangé. |
| E3 | `option_off_is_the_decoder_of_before` tautologique | mineur | Corrigé : le test compare maintenant les empreintes de deux chaînes complètes option coupée à des empreintes relevées sur l'arbre D'AVANT le lot (`git archive` de `76a8b65`, pièces `apres_relecture/l8c_avant.rs`, `empreintes_avant_le_lot.txt`), écrites en dur. |
| E4 | Le test temps réel (e) ne prouve pas que l'égaliseur est actif | mineur | Corrigé : `ff1_neighbor_eq.rs` exige en plus que le temps réel avec l'option DIFFÈRE de l'option coupée ; nouveau test `pipeline_with_the_option_matches_the_offline_receiver_with_the_option` (vq-fast) : `Ff1Realtime` avec l'option (1 + 1 et 3 + 2 fils) = `Ff1Receiver` avec l'option, ≠ option coupée ; option coupée = hors ligne coupé. |
| E5 | Réglages invalides passés à `Ff1Receiver` : décodeur entier perdu en silence | mineur | Corrigé : `Ff1DecodeStage::with_neighbor_eq` COUPE l'égaliseur (décodage de l'option coupée) au lieu du décodeur, avec une assertion dans les compilations de mise au point ; `Ff1ReceiverConfig::validate` (utilisé par `RealtimeConfig::validate`) ; égaliseur effectif lisible (`Ff1Receiver::neighbor_eq`, `Ff1DecodeStage::neighbor_eq`). Test `invalid_settings_cut_the_equalizer_never_the_decoder`. |
| E6 / M5 | `rejeu4_L8c.sh` masque le code de `ff1-labreplay` (code de `grep`) ; `rc_all` jamais mis à 1 ; `fast-decode` sans `--expect-sha256` | mineur | Corrigé : sortie brute écrite d'abord, code relevé, filtrage ensuite ; tout code non nul met `rc_all` à 1 ; `fast-decode --expect-sha256 <SHA-256 du fichier émis>`. TEST : lancé avec `/usr/bin/false` comme outil, code de sortie 1. Le script hérité `ff1_bord_gauche/quatre_rafales/rejeu4.sh` (rapport existant) n'est pas modifié. |
| M1 | Durées du § 5.2 (décomposition, version `f32`) hors de l'outil prévu et sans pièce | important | Corrigé : décomposition et durées du banc jetable RETIRÉES du rapport et du compte rendu. Les variantes sont désormais des réglages du module (`learn_every`, `apply_f32`), mesurées par le banc `stages` (étage « dont égaliseur à voisinage »), pièces `cout_pc/apres_relecture/`. |
| M2 | Variantes moins chères jamais mesurées en gain ; étiquettes TEST abusives | important | Corrigé : gain mesuré par REJEU en coset de F-r3 avec l'implémentation du PRODUIT pour `f32`, `k2`, `k4`, `f32:k2`, `z1x1` ; coût par le banc pour toutes sauf `k4` (§ 5.2). Estimations restantes étiquetées CALCUL ou NOT RUN. |
| M3 | Bornes de l'estimation du téléphone tirées d'une passe d'une version non livrée | mineur | Corrigé : les trois passes du banc et les quatre passes temps réel ont été refaites avec le binaire final ; facteurs, plages et occupations recalculés (§ 0, § 5.1, § 5.4, § 9). Les nouvelles bornes sont plus hautes (étalonnage ×1,46 à ×1,68 au banc d'un fil, ×1,26 à ×1,28 en temps réel ; bridé 35 à 50 ms) : la conclusion devient « à la limite à ×1 bridé dans l'estimation haute ». |
| M4 | Charges publiées à 15 états/s, étiquetées TEST | mineur | Corrigé : charges à 15 ET 20 états/s (cadence de F-r3), étiquetées CALCUL (à partir de moyennes TEST) (§ 0, § 5.1). |
| M6 | Conclusion du banc S24 (« un égaliseur à voisinage en plus ne tient pas… ») non citée | mineur | Corrigé : citée au § 5.4, au § 0 et dans le texte proposé pour l'ADR ; L8c la NUANCE par un CALCUL à vérifier sur l'appareil ; la compensation par le LDPC est dite propre à F-r3 au code 3 et sans effet sur le fil d'étalonnage séquentiel. |
| M7 | Codes 4 à 6 : le rejeu valide le module, pas le chemin du récepteur | mineur | Corrigé : précisé au § 4.2, au § 7 et dans le texte proposé pour l'ADR (chemin complet vérifié sur données réelles au code affiché 3 seulement). |

Effet de bord à signaler : pour relever les empreintes d'avant le lot, l'arbre exporté a d'abord
été compilé dans la cible partagée `.target/main` ; les empreintes de compilation de cargo étant
relatives à la racine du workspace, cela a remplacé les artefacts `dev` de `vq-fast`, `vq-phy`,
`vq-softfec` et `vq-wire` de cette cible par ceux de l'arbre d'avant (le test suivant a échoué à
la compilation, ce qui l'a révélé). Corrigé aussitôt par `cargo clean --profile dev -p vq-fast -p
vq-phy -p vq-softfec -p vq-wire` sur `.target/main` (1,4 Gio retirés, recompilés ensuite) ; la
commande de régénération du § 10 impose une cible séparée. Le même mécanisme laisse penser que la
bibliothèque `release` de `vq-fast` de `.target/main` utilisée avant la relecture venait de la
copie de travail `work/ff1/L8c/arbre` du réalisateur (compilée à 13 h 20 min 55 s, deux secondes
avant l'exemple `l8c_cout`, qui n'existe que dans cette copie) ; ce n'est pas prouvé et c'est sans
conséquence ici : le binaire final de ce compte rendu a été reconstruit depuis le dépôt (14 h 32,
`vq-fast` recompilé) et toutes les pièces `apres_relecture` en viennent.

### 11.2 Validation finale, refaite entièrement après les corrections (TEST, 2026-12-05)

Machine partagée ; sorties brutes dans `work/ff1/L8c/correcteur/val_*.txt` (hors dépôt).

| Contrôle | Résultat |
|---|---|
| `cargo fmt -p vq-fast -p vq-ffi -p vorqalux -- --check` | aucune différence (après `rustfmt` du seul fichier de test nouveau `ff1_neighbor.rs`) |
| `rustfmt --edition 2021 --check` de `ff1edge.rs` et des sources de `devbench` | aucune différence (`ff1edge.rs` reformaté une fois : une expression de la correction ; `cargo fmt` non lancé sur `labreplay`, pour ne pas toucher aux fichiers de l'autre agent) |
| `cargo clippy --workspace --all-targets --offline -j 8 -- -D warnings` | 0 avertissement (rc = 0) |
| `cargo test --workspace --offline --no-fail-fast -j 8 -- --test-threads=8` | **749 réussis, 0 échec, 17 ignorés** (avant le lot : 731 / 0 / 17 ; avant la relecture : 743 ; +6 tests dans `ff1_neighbor.rs`, 14 au total) |
| `ff1-labreplay` : `cargo test --release --offline -- --test-threads=8` (cible `.target/ff1-labreplay`, `Cargo.lock` du labo copié puis supprimé) | 11 réussis, 0 échec (10 + `product_variants`) ; `clippy --all-targets` : 7 avertissements de style, tous sur des lignes d'avant le lot (vérifié contre `HEAD`) |
| `devbench` : `cargo test --release --offline` ; `clippy --release --all-targets -- -D warnings` (cible `.target/ff1-devbench`, `Cargo.lock` copié puis supprimé) | 9 réussis, 0 échec ; 0 avertissement ; binaire identique à celui des mesures du § 5 |
| identité hors ligne option coupée, F-r3, binaire final (`4f720a40…`) contre `bin_avant` (`identite_hl.py`) | `codes.csv` identique octet pour octet (`fdac02071c8dcef6`) ; `etats.csv` (22 colonnes) et `images.csv` (19 colonnes) identiques hors durées ; PASS, même SHA-256 (`apres_relecture/identite_hors_ligne.txt`) |
| `fast-decode --neighbor-eq`, F-r3, binaire final | PASS, SHA-256 `8c12a893…1955a`, 36 639 / 36 639 blocs, itérations 2,10 ; `codes.csv` identique à celui d'avant la relecture |
| correctif FFI (§ 8.4), copie de l'arbre, cible séparée supprimée ensuite | `cargo test -p vq-ffi --lib` : 34 réussis dont `config_view_reports_the_neighbor_equalizer` ; `clippy -p vq-ffi --all-targets -D warnings` : 0 ; `fmt --check` : aucune différence |
| `git status --short` | 12 fichiers suivis modifiés (ceux du lot) ; nouveaux : `apps/cli/tests/ff1_neighbor_eq.rs`, `crates/fast/src/ff1/neighbor.rs`, `crates/fast/tests/ff1_neighbor.rs`, `research/reports/FF1_L8c_egaliseur.md`, `research/reports/data/ff1_L8c/` ; fichiers d'un autre agent laissés tels quels (`docs/adr/0013-…`, `research/reports/ARCHITECTURES_plan.md`, `research/reports/data/architectures_plan/`) ; aucun `Cargo.lock` dans `labreplay` ni `devbench` |
| fins de ligne | `git diff --stat` = `git diff --ignore-cr-at-eol --stat` (12 fichiers, 494 insertions, 22 suppressions) ; aucun CRLF dans les 80 fichiers modifiés ou nouveaux (contrôle par Python ; `occupation.csv`, écrit en CRLF par Python sous Windows, remis en LF) |
| confidentialité | aucun chemin de profil d'utilisateur, aucune adresse, aucun nom de compte dans les fichiers du lot (recherche) |

## 12. Contrôle de l'orchestrateur et rejeu des quatre rafales (2026-12-05, 15 h 15 à 15 h 45)

**Correctif appliqué** : `ffi_configview.patch` du correcteur (constat E1) : `neighbor_eq` figure
dans la vue de configuration de `FastSession` (instantané et ligne `start` de la trace), avec son
test `config_view_reports_the_neighbor_equalizer`.

**Validation refaite sur le PC** (`D:/dev/VORQALUX/work/wf/integ_L8c.sh`) : fmt et clippy propres ;
`cargo test --workspace` : **750 réussis, 0 échec, 17 ignorés** (749 du correcteur + le test du
correctif) ; `ff1-labreplay` 11 réussis ; `devbench` 9 réussis ; identité hors ligne option coupée
sur F-r3 contre le binaire de 11b7884 : `codes.csv` identique octet pour octet, `etats.csv` et
`images.csv` identiques hors durées ; `fast-decode --neighbor-eq` sur F-r3 : PASS, SHA-256
identique ; bibliothèques Android et APK de débogage reconstruits (lint et tests JVM passés ;
SHA-256 de l'APK a8cf675c…).

**Rejeu des quatre rafales de la séance B avec l'implémentation du PRODUIT** (machine de calcul,
Linux, arbre du lot avec le correctif ; `quatre_rafales/rejeu4_L8c.sh`, code de sortie 0 ; pièces
`research/reports/data/ff1_L8c/quatre_rafales/ai1/`, chemins personnels retirés). REJEU en coset pour
les codes non affichés ; REJEU du récepteur du produit pour le code affiché ; pas un transfert.

1. **Égaliseur du produit = prototype, au bit près, sur les quatre rafales** : 0 valeur souple
   différente à chacun des codes 3 à 6 (521 920 000 valeurs par code sur F-r1 et F-r2,
   695 520 000 sur F-r3 et F-r4). Sur F-r3, mêmes résultats que sur le PC (§ 4) : identité entre
   machines.
2. **Blocs perdus en coset, égaliseur du produit + étalonnage du produit** (produit actuel entre
   parenthèses) :

| Code | F-r1 (tenue 8) | F-r2 (tenue 8) | F-r3 (tenue 6) | F-r4 (tenue 6) |
|---|---|---|---|---|
| 4 (3/4) | 0 / 30 756 (1 164) | 0 / 30 756 (0) | 0 / 40 986 (257) | 0 / 40 986 (5) |
| 5 (4/5) | 0 / 28 426 (27 438) | 0 / 28 426 (0) | 1 / 37 881 (2 822) | 0 / 37 881 (1 572) |
| 6 (5/6) | 0 / 25 630 (25 630) | 0 / 25 630 (1) | 123 / 34 155 (5 708) | 79 / 34 155 (3 187) |
| GMI (bit par cellule) | 0,8143 → 0,9503 | 0,9114 → 0,9812 | 0,8662 → 0,9441 | 0,8952 → 0,9702 |

   Ce sont les chiffres du prototype (`FF1_bord_gauche.md` § 10), désormais obtenus par le code
   du produit.
3. **`vorqalux fast-decode --neighbor-eq` sur chaque rafale** (récepteur du produit de bout en
   bout, code réellement affiché) : quatre fichiers reconstruits, SHA-256 identiques, **aucun
   bloc perdu** :

| Rafale | Code affiché | Blocs décodés / affichés | Itérations LDPC moyennes (max) |
|---|---|---|---|
| F-r1 | 1 (1/2), tenue 8 | 30 756 / 30 756 | 1,79 (5) |
| F-r2 | 3 (2/3), tenue 8 | 27 494 / 27 494 | 1,33 (3) |
| F-r3 | 3 (2/3), tenue 6 | 36 639 / 36 639 | 2,10 (8) |
| F-r4 | 5 (4/5), tenue 6 | **37 881 / 37 881** | 2,36 (9) |

   F-r4 est la rafale à 1 990,5 Kio/s que le récepteur actuel ne décodait qu'en perdant 4,15 % des
   blocs (1 572), couverts de justesse par la marge du code fontaine : avec l'option, le même
   enregistrement est décodé sans aucune perte. C'est un REJEU de la capture du 2026-12-04, pas
   une nouvelle mesure de débit.
4. **Variantes moins chères** sur les quatre rafales : l'application en `f32` donne partout les
   mêmes pertes que la version livrée ; l'apprentissage un état sur 2 perd 1 bloc de plus au
   code 6 sur F-r1, 1 / 1 / 35 de plus aux codes 4 / 5 / 6 sur F-r3, et 4 de moins au code 6 sur
   F-r4.

Restent NOT RUN : le banc sur le téléphone avec l'option (coût, tenue à froid et bridé), l'identité
arm64 du vecteur figé, toute émission nouvelle aux codes 4 et 6.

## 13. Note du 2026-12-07 : pièces et tiret cadratin

Le 2026-12-07, par délégation du propriétaire, le caractère U+2014 (tiret cadratin) a été remplacé par
un trait d'union dans 13 fichiers texte de `data/ff1_L8c/` (sorties de `fast-decode` sur les captures
de la séance B, `summary.txt`, `go.out`) : tiret entouré d'espaces remplacé par un trait d'union entouré d'espaces, tiret isolé par un trait
d'union, aucun autre changement.
Ces pièces ne sont donc plus identiques octet pour octet aux sorties du programme : elles n'en
diffèrent que par ce caractère. Les fichiers d'origine restent dans l'historique du dépôt (commit
`c694979` et antérieurs).
