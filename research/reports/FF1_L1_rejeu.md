# FF1, lot L1b : front de réception produit (`vq-fast`) et étalonnage aveugle des LLR, rejoués sur la rafale réelle A-d1

Date : 2026-12-03. Cadre : ADR 0012 (D1, D2, D3, D8, lot L1). **Aucun chiffre de ce rapport n'est
un transfert** : c'est un **REJEU hors ligne** des images réellement filmées à la séance 1
(rafale A-d1, `D:/dev/VORQALUX/work/lab/seance1-20261203/A-d1/`, dossier lu sans y écrire). Étiquettes :
REJEU oracle (LLR étalonnés sur des bits émis connus), REJEU aveugle (aucun bit de donnée connu
du calcul qui produit les LLR évalués), CALCUL, TEST. Le succès d'un bloc est jugé, dans tous les
cas, par comparaison aux bits affichés (mode coset, §4) : c'est le seul usage de la vérité terrain
dans les variantes aveugles.

Pièces : `research/reports/data/ff1_L1/` (CSV et texte, 1,1 Mo ; `criteres.txt` = tableaux des critères
tirés de `gmi.csv` et `blocks.csv`). Passage de référence : `run3` (après relecture adverse, §12). Code : `crates/fast` (crate `vq-fast`,
membre du workspace, branchée nulle part), `crates/fast/labreplay` (outil hors workspace),
`crates/fast/tests/` (vecteurs figés produits par le code du labo, captures synthétiques dégradées).

## 1. Ce qui est établi, en bref

| Point | Résultat | Étiquette |
|---|---|---|
| Portage du front (marqueurs, homographie, bandeaux, règles, recalage, échantillonnage, égalisation) | **valeurs souples identiques bit à bit au labo** sur les 34 observations des trois conditions (28 642 645 cellules, écart maximal 0) ; accord sur les 386 images pour le verrouillage, les bandeaux, la fraction de rangées propres et les états vus ; identiques aussi au labo sur 10 observations de captures synthétiques dégradées (tests de la crate) | REJEU, TEST |
| Contrôle du portage en oracle (critère a) | cellules observées, GMI, BER dur et blocs **identiques** aux sorties du labo avec le décodeur flottant ; avec le décodeur entier du produit, **échoue** à 1/3 (−6, −5 blocs) et à 1/2 pour `bin-c2` (+17, +4,9 %) | REJEU oracle |
| Étalonnage aveugle sur pilotes, histogramme (critère b) | GMI aveugle / GMI oracle `hist` global, minimum sur les trois conditions : a-hist64-w8 + moyenne 0,9960 (0,9987 avec la meilleure observation) ; **a-hist64x2-w8 (zones 2 × 2) + moyenne 1,0004**, jusqu'à 1,043 en 2 px (seuil 0,97 ; l'oracle global n'est pas une borne haute) | REJEU aveugle |
| Réglage S en aveugle (critère c) | LDPC(16128, 5376) : 408 / 408 blocs pour `bin-c2` et pour `bin-c2-rs` ; LDPC(18720, 6240) : 348 / 348 et 348 / 348 ; pour tous les histogrammes du balayage et les trois règles | REJEU aveugle |
| Rendement 4/7 en aveugle | LDPC(18088, 10336), moyenne : zones 2 × 2 **360 / 360 et 360 / 360** ; zone unique 351 et 322 / 360 | REJEU aveugle |
| Entier contre flottant (critère d) | à ±1 bloc avec des LLR `hist` (oracle ou aveugles) ; **échoue** avec d'autres LLR : de −349 à +41 blocs d'écart | REJEU |
| Énigme des jumelles (ADR 0012, « réserves ») | sur cette visite, les 15 % de blocs perdus par `bin-c2` au rendement 1/2 viennent du **modèle gaussien des LLR**, pas de la couverture : sur les mêmes valeurs, LLR `hist` 408 / 408 | REJEU oracle et aveugle |
| Garde du front par les tests de la crate | 13 mutations du front, de l'égaliseur et de l'assemblage sur 13 détectées (1 sur 10 avant relecture) | TEST |

Ce qui ne l'est PAS : un étalonnage gelé validé sur des données neuves (tout est jugé sur les 6 états
par condition de la seule visite filmée, qui ont aussi servi à choisir les variantes) ; les codes
du produit n'ont jamais été affichés (coset, §4) ; la trame est celle du labo (bandeau lab-frame v2
centré), pas encore FF1 ; aucune mesure sur le téléphone.

## 2. Ce qui a été construit

### 2.1 `vq-fast` (crates/fast), sans dépendance au labo

Dépendances : `vq-phy` (détecteur ArUco 0..3, homographie), `vq-wire` (RS(32,24), CRC32C),
`vq-softfec` (SplitMix64, `LLR_SCALE`), `rayon` (déjà épinglé). Aucune dépendance externe nouvelle,
aucun `unsafe`. Port par copie adaptée (ADR 0012, « Organisation du code ») de
`research/lab/crates/vq-lab-core/src/{layout,header,frontend,equalize,prng}.rs` et du traitement par image
d'`analyze.rs`, réduit au binaire dense en luma :

| Module | Contenu |
|---|---|
| `layout` | géométrie lab-frame v2 (marqueurs, anneaux, bandeaux, rampes, règles, zone de données), grille binaire et treillis de pilotes au pas P ; position des bandeaux paramétrable (`Centered` = lab-frame v2, `Anchored` = 10M de FF1, non filmé) |
| `header` | bandeau RS(32,24) + CRC32C (décodage ; codage pour les tests) |
| `labgen` | générateur public du format (niveaux des pilotes, flux 1 pour la seule vérité des tests) |
| `schedule` | positions d'état sur le cycle, résolution des codes de règle, référence par l'image précédente, ordre temporel |
| `front` | `FrontEnd::process` : localisation (détection normale puis permissive), bandeaux, règles (gains relatifs, pureté par rangée, mémoire d'une image à l'autre), attribution des rangées, recalage par pilotes en tuiles, échantillonnage, égalisation locale ; rend par état vu une `StateObservation` (valeur souple par cellule, pureté par rangée, valeurs souples et niveaux des pilotes, champ de recalage, durées par étape) |
| `equalize` | égaliseur affine local sur pilotes (3 × 3 tuiles de 6 × 6 pilotes) |
| `assemble` | `StateAssembler` (clôture D2 : image ne montrant que des positions de s + 2 à s + total/2, comparées **modulo le cycle**, ou 150 ms capteur après la dernière observation, ou, sans horodatage, 8 images sans observation) et `combine` : meilleure observation (règle du labo), union des rangées propres (la plus pure), moyenne des observations avec leur nombre ; `combine` rend `None` sur des observations incompatibles (grille, état, longueurs) |
| `calib` | `pilots` (variante a) et `mixture` (variante b), seules variantes du produit ; réglages validés (`PilotConfig::is_valid`, `MixtureConfig::is_valid`) ; logarithme entier, table monotone en entiers |
| `interleave` | π : Fisher-Yates SplitMix64 ; graine « etat » du labo (comparaison bloc à bloc) et graine FF1 (`0x4646_3150_4552_4D31 ⊕ n`, ADR D3) |

Séparation exigée par la tâche : `calib::pilots` et `calib::mixture` ne prennent qu'un
`AssembledState` (valeurs reçues, nombres d'observations, valeurs et niveaux des pilotes) et des
réglages ; aucun type de ces modules ne transporte de bit de donnée. **Après relecture, la crate
produit ne contient plus aucun chemin vers la vérité terrain** : l'étalonnage oracle
(`oracle.rs`), la GMI et les intervalles par états (`eval.rs`) ont été déplacés dans `labreplay`,
et le flux de données du générateur (`STREAM_DATA`) n'est plus nommé que par les tests et
l'outil (`tests/common/synth.rs`). La séparation ne repose donc plus sur une convention mais sur
le graphe des dépendances : rien dans `crates/fast/src` ne peut recevoir un bit émis. Code public
inutilisé retiré (`labgen::pilot_level`, `Equalizer::global_centroids`, `Gmi::merge`,
`OracleModels::split_by_state`, `StateAssembler::open_states`).

### 2.2 `labreplay` (crates/fast/labreplay), hors workspace

Comme `crates/softfec/labref` : propre `[workspace]`, dépend de `vq-fast`, `vq-softfec`, `vq-wire`,
`vq-phy` (caméra synthétique) et, **pour la seule vérité terrain et la comparaison**, de
`vq-lab-core` par chemin (`FrameRenderer::symbols` pour les bits affichés, `Analyzer` pour exécuter
le front du labo sur les mêmes images, rendu des vecteurs figés). Modules propres : `oracle.rs`
(variante o), `eval.rs` (GMI, Wilson par états ; 2 tests, `cargo test` dans `labreplay`) et
`tests/common/synth.rs` inclus par `#[path]`. Le format de trame que reçoit le front produit est
construit à partir du JSON de campagne par `labreplay` lui-même, puis contrôlé contre le rendu du
labo (grilles, niveaux, rampes, cycle de 177 états, étiquette `228794F4`). Commandes :
`vectors <répertoire tests/vectors>` et `run --capture … --campaign … --lab … --out …`.

Code du labo utilisé : l'arbre de travail de `research/lab/` (un autre agent y travaille). Le premier
passage (`run1`) a été compilé quand `research/lab/crates` était identique au commit `1f871d2` du binaire figé ;
`run2` puis le passage de référence `run3` (pièces de ce rapport, après relecture) l'ont été après
une modification de `analyze.rs` par l'autre agent qui ne touche que la lecture du journal de
l'émetteur (`read_txlog`, non utilisée ici ; `research/lab/crates` du commit HEAD est identique à `1f871d2`) :
les comparaisons au labo de `run1`, `run2` et `run3` sont identiques.

Le dossier de séance est lu en place (`luma.raw` par tranches de 8 294 400 octets, rien de copié) ;
ses 254 fichiers d'origine avaient les mêmes noms, tailles et dates avant le rejeu (12 h 35) et
après (relevé de 12 h 47). Des fichiers y sont apparus à partir de 12 h 45 (`A-d1-r2/`, `A-d1-r3/`,
`A-d2/`, `t4080_a/`, `tx_cadrage2.*`) et `tools-1f871d2/lab/campaigns/seance1/plan.tsv` a été
réécrit à 12 h 48, après la fin du rejeu (12 h 42) : c'est une séance de capture menée en parallèle
par un autre processus (`lab-tx`, `vqlab`, `adb` actifs ; le dépôt montre la même modification de
`research/lab/campaigns/seance1/plan.tsv`), pas cet outil, qui ne lit que la campagne JSON et n'écrit que
dans `--out`. La validation complète (`cargo test --workspace`) a été lancée après l'arrêt de
`lab-tx` pour ne pas charger le PC pendant l'émission. Pour `run3` (13 h 41 à 13 h 46), la liste,
les tailles et les dates des 368 fichiers du dossier étaient identiques avant et après
(`work/ff1/L1b/seance_{avant,apres}_correction.tsv`).

### 2.3 Images lues

`labreplay run` lit les **386 images** une fois, dans l'ordre : c'est le seul moyen de retrouver
« par son propre front » les images des conditions visées (marqueurs, bandeaux et règles de chaque
image) et de garder l'état du front d'une image à l'autre exactement comme le labo (mémoire des gains
de règle, dernière identité sûre). Seules les conditions `bin-c2` (2), `bin-c2-rs` (15) et `bin-c3-rs`
(16) sont démodulées : images **141 à 165** et **346 à 358**, comme le prévoyait l'ADR (141–153,
346–358, et 154–165 pour `bin-c3-rs`). Les images 145, 147, 149 et 151 sont verrouillées mais sans
rangée propre (comme chez le labo) ; aucune tentative de récupération des images non identifiées
n'a été faite (NOT RUN).

## 3. Portage : comparaison au labo (REJEU)

- **Par image** (`frames.csv`, colonnes `same_*`) : 386 / 386 pour le verrouillage, les deux
  bandeaux, la fraction de rangées propres (écart < 5·10⁻⁷) et la liste des états vus avec, pour les
  conditions démodulées, le nombre de cellules valides. Référence : `A-d1/analyse/frames.csv`.
- **Par cellule** (`port_cells.csv`, passe B) : le front du labo (`vq_lab_core::Analyzer`, observateur
  des décisions) et le front produit, neufs tous deux, sur les deux plages d'images : 34 observations
  de part et d'autre, 28 642 645 cellules valides des deux côtés, **toutes identiques bit à bit**
  (`f32`), aucune cellule valide d'un seul côté. Les valeurs de la passe A (flux complet) sont aussi
  identiques à celles de la passe B.
- **Vecteurs figés** (TEST, `tests/lab_frame.rs`) : le rendu d'une trame réduite 1280 × 800 par le
  code du test redonne les CRC32C d'image produits par le rendu du labo (2 conditions × 3 états), les
  mêmes grilles, niveaux de pilotes et permutation « etat » (empreinte de 1 102 500 positions).
- **Garde du front par les tests** (TEST, ajouté après relecture, `tests/front_robustness.rs`,
  caméra synthétique de `tests/common/synth.rs`, déterministe et sans fonction transcendante) : la
  relecture avait montré que les tests ne détectaient qu'une mutation du front sur dix (image
  parfaite, critère « 0 erreur dure »). Tests ajoutés, tous sans fichier hors dépôt :
  1. flou binomial (σ ≈ 0,71 px écran), bruit σ = 3 niveaux, vignetage, et **champ de déformation
     local de ±1 px écran** dans la zone de données (que l'homographie des marqueurs ne voit pas) :
     le champ de recalage retrouve le champ imposé à 0,028 px médian / 0,083 px max en 2 px
     (0,022 / 0,059 en 3 px ; seuils 0,1 / 0,2), BER 0 avec recalage, 3,45 % sans (seuil > 1 %) ;
  2. **obturateur déroulant** : deux états mélangés sur 240 rangées de capteur ; rangées pures
     propres (119 / 119 et 112 / 112), rangées mélangées à 30–70 % toutes écartées (0 / 19), aucune
     rangée propre à majorité de l'autre état, BER 0 ;
  3. un marqueur effacé → verrouillage sur trois (masque `0b1011`) ; deux effacés → pas de
     verrouillage ;
  4. entrées hostiles (noire, blanche, bruit, tampon court, largeur 0, 1 × 1, `w × h` qui déborde) ;
  5. **valeurs attendues du FRONT DU LABO** sur ces captures dégradées et sur une capture à bruit
     fort (σ = 14) : `tests/vectors/lab_front_vectors.txt` (24 Ko), produit par
     `ff1-labreplay vectors` qui fait tourner `vq_lab_core::Analyzer` sur les mêmes images (5
     scénarios, 7 images, 10 observations) ; contrôlés : verrouillage, marqueurs, bandeaux,
     fraction de rangées propres (10⁻⁶), cellules valides (exact), 256 valeurs souples (10⁻⁴) et
     leur somme ; l'empreinte CRC32C exacte des valeurs souples concorde aussi sur ce PC.

  Mesure de la garde par mutations (TEST, `work/ff1/L1b/mutations/`, copie hors dépôt,
  `cargo test -p vq-fast`) : les dix mutations de la relecture (M1 à M10 : échantillonnage décalé
  d'½ et de ¼ de cellule, recalage neutralisé ou de signe inversé, capteur décalé d'½ pixel, pureté
  sans terme de bruit, verrouillage à 4 ou à 2 marqueurs, tuiles d'égaliseur de 2 pilotes, seuil de
  rangée propre ignoré) et trois ajoutées (assemblage sans le cycle, `combine` sans contrôle de
  compatibilité, égaliseur neutralisé) : **13 / 13 détectées** (contre 1 / 10 avant). M6 (pureté
  sans terme de bruit) ne l'était pas avec le bruit σ = 3 ; elle l'est par la capture à bruit fort
  (fraction propre 0,523 contre 0,706 chez le labo).

  NON FAIT : un vecteur figé tiré des images réelles d'A-d1 (rangées de règle et tuiles de pilotes
  extraites) ; l'équivalence au labo sur images réelles reste établie par le rejeu (28 642 645
  cellules identiques), pas par les tests de la crate.

## 4. Décodage en coset : pourquoi c'est équivalent, et ce que cela ne prouve pas

A-d1 n'affiche pas des mots de code du produit : `bin-c2` affiche le flux PRBS du labo, `bin-c2-rs` et
`bin-c3-rs` des mots RS(255,191). Les bits émis `t` sont connus (campagne et générateur). Pour un code
linéaire binaire `C` et un émetteur qui brouille chaque mot par une suite connue `s` (il émet
`c ⊕ s`, ce que FF1 fait obligatoirement, ADR D3), le choix `s = t ⊕ c` fait émettre exactement `t`,
pour n'importe quel mot `c`. Le récepteur débrouille en multipliant chaque LLR par `1 − 2s_i`. Le
min-somme (flottant ou entier) ne manipule que des signes et des modules et est symétrique : décoder
`c` sous ce brouillage revient exactement à décoder le mot nul à partir des LLR `λ_i·(1 − 2t_i)`, et
le succès ne dépend pas de `c` (`research/lab/docs/CODES.md` §2.1, §4.3 : 0 écart sur 4 800 blocs), **aux
égalités près** : les deux décodeurs décident « 1 » quand un LLR ou un message vaut exactement 0
(`float.rs` : `u8::from(l <= 0.0)` ; `int.rs` l. 9-11), donc, ramené au mot nul, une égalité
compte comme une erreur ; le coset est légèrement PRUDENT, pas optimiste. « Bloc
correct » = syndrome nul ET toutes les décisions à 0 ; un syndrome nul sur un autre mot est compté
à part (`undetected`) et compté comme échec. Dans `blocks.csv`, `blocks_evaluated` (renommée après
relecture ; elle s'appelait à tort `blocks_decoded`) est le nombre de blocs ÉVALUÉS, `blocks_ok`
celui des blocs corrects. Les bits émis sont ceux qu'a vus la caméra : ce n'est
pas une approximation de canal, la seule hypothèse est que le canal vu par les cellules est le même
pour `t` que pour un `c ⊕ s` de même statistique (vrai pour un émetteur brouillé, les deux étant
des suites pseudo-aléatoires équilibrées).

Ce que cela NE prouve PAS : (1) que `BlockCodec` du produit (CRC32C, graine par bloc, débrouillage,
en-tête de 8 octets) fonctionne sur ces images : il n'a pas été exécuté ici ; (2) la conformité de
l'émetteur FF1 (le brouillage réel, la trame FF1, M = 12) ; (3) l'intégrité : les 47 blocs à syndrome
nul sur un autre mot de `blocks.csv` (36 en LDPC(16576, 8288), 11 en LDPC(16128, 8064), tous au
rendement 1/2, toutes variantes confondues) ne sont écartés que par l'oracle,
le produit devra s'en remettre au CRC ; (4) les bits `rs` de `bin-c2-rs` et `bin-c3-rs` sont des mots
RS (octets pseudo-aléatoires, parité déterministe), statistiquement proches d'un PRBS, pas identiques
(colonne `data` du labo).

## 5. Étalonnage des LLR

Toutes les variantes sortent des LLR `i8` à l'échelle `LLR_SCALE` = 8, saturés à ± 127 (le flottant
de l'oracle sort aussi des `f32` bornés à ± 40, comme le labo).

- **(o) ORACLE** (`labreplay/src/oracle.rs`, hors de la crate produit) : recopie exacte du labo,
  modèles `gauss` et `hist` (128 cases) estimés sur les états de parité opposée ; pour la règle
  « moyenne », un modèle par classe de nombre d'observations (1, ≥ 2).
- **(a) AVEUGLE SUR PILOTES** (`calib::pilots`) : seules les cellules pilotes, connues par le format :
  cellules `(cx, cy)` avec `cx mod 8 = cy mod 8 = 4`, uniformément réparties sur toute la zone de
  données, **17 500 par état en 2 px, 7 839 en 3 px** (un 64ᵉ des cellules) ; observés en moyenne
  16 946 (`bin-c2`), 16 217 (`bin-c2-rs`) et 7 566 (`bin-c3-rs`) par état dans la meilleure
  observation (`states.csv`). Modèles : histogramme de B cases sur [−0,5 ; 1,5), lissé de ½,
  régression isotone (LLR non croissant), entiers seulement (logarithme entier Q16, sans libm) ; ou
  gaussienne par niveau. Fenêtre causale de W états de la condition, zones `r × r` (une table par
  zone, repli sur la table de toute l'image si une zone est vide), tables par classe de nombre
  d'observations. Variantes nommées `a-histB[xr]-wW` et `a-gauss[rxr]-wW`. Limite : l'égaliseur est
  ajusté sur ces mêmes pilotes (≈ 2 paramètres pour ≈ 300 pilotes de voisinage), leurs valeurs sont
  un peu moins dispersées que celles des données.
- **(b) AVEUGLE SANS RÉFÉRENCE** (`calib::mixture`) : mélange de deux gaussiennes ajusté par EM sur
  l'histogramme des valeurs reçues des cellules de données, par zone (1 × 1 ou 4 × 4) et par classe
  de nombre d'observations ; composante claire = bit 1 (convention du format) ; priors égaux.

GMI (bit par cellule observée, LLR `i8`, meilleure observation ; `gmi.csv`) ; la dernière colonne
est le minimum sur les trois conditions du rapport à o-hist `i8` **pour la même règle
d'assemblage**, donné pour chaque règle (`criteres.txt` §(b)) :

| Variante | `bin-c2` | `bin-c2-rs` | `bin-c3-rs` | min du rapport à o-hist : meilleure / union / moyenne |
|---|---|---|---|---|
| o-gauss (`f32`, labo : 0,629 / 0,657 / 0,853) | 0,6292 | 0,6569 | 0,8532 | - |
| o-hist (`f32`, labo : 0,6636 / 0,6908 / 0,9262) | 0,6636 | 0,6908 | 0,9262 | - |
| o-hist (`i8`) | 0,6635 | 0,6907 | 0,9261 | 1 |
| a-hist64-w1 | 0,6626 | 0,6893 | 0,9236 | 0,9971 / 0,9980 / 0,9907 |
| a-hist64-w8 | 0,6628 | 0,6898 | 0,9250 | 0,9987 / 0,9988 / 0,9960 |
| **a-hist64x2-w8** (zones 2 × 2) | **0,6930** | **0,7203** | **0,9296** | **1,0038 / 1,0052 / 1,0004** |
| a-hist64x4-w8 (zones 4 × 4) | 0,7117 | 0,7390 | 0,9191 | 0,9924 / 0,9947 / 0,9879 |
| a-gauss-w8 | 0,6294 | 0,6574 | 0,8511 | 0,9189 / 0,9214 / 0,9194 |
| a-gauss4x4-w8 | 0,6987 | 0,7278 | 0,9133 | 0,9861 / 0,9791 / 0,9793 |
| b-mix1x1 | 0,2571 | 0,2515 | 0,6083 | 0,3641 / 0,2834 / 0,2709 |
| b-mix4x4 | 0,4244 | 0,4665 | 0,7743 | 0,6397 / 0,6251 / 0,6376 |

Lecture :
- l'histogramme sur pilotes à zone unique perd au plus 0,4 % de GMI contre l'oracle `hist` global
  (1 % pour a-hist64-w1 avec la moyenne) ;
- **l'histogramme par zones fait mieux que l'oracle `hist` global** en 2 px : +4,2 à +4,5 % en
  2 × 2, +6,5 à +7,3 % en 4 × 4. Le bruit et la réponse varient dans l'image, et un modèle unique les
  moyenne, même estimé sur les bits de données. **L'oracle « hist » global n'est donc pas une borne
  haute** : le critère (b), rapporté à lui, est une référence faible (relecture L1b) ;
- en 3 px, les zones disposent de 4 fois moins de pilotes : a-hist64x4-w8 y devient sous-confiant
  (`s_opt` 1,43 à 1,44) et passe sous la zone unique (0,9879 avec la moyenne) ; 2 × 2 y reste au
  niveau de l'oracle (`s_opt` 1,15 à 1,17) ;
- la gaussienne perd 5 à 8 % (`s_opt` 0,80 à 0,82 en 2 px, 0,56 à 0,57 en 3 px : LLR trop confiants,
  comme l'avait mesuré le labo) ; par zones 4 × 4, elle dépasse l'oracle global en 2 px mais reste
  trop confiante (`s_opt` 0,83 à 0,85, 0,72 en 3 px) ;
- le mélange à deux composantes échoue : les deux classes se recouvrent trop (BER dur 8 à 9 %) pour
  qu'un EM sans référence sépare les queues (`s_opt` 0,30 à 0,46).

**Balayage de sensibilité de la variante a** (ajouté après relecture ; REJEU aveugle, entier,
π « etat », 6 états par condition ; `criteres.txt`) : 16, 32, 64, 128 et 256 cases, fenêtres de 1,
2 et 8 états, zones 1 × 1, 2 × 2 (32 ou 64 cases, fenêtre 1 ou 8), 3 × 3 et 4 × 4. **Toutes** donnent
408 / 408 au rendement 1/3 et 348 / 348 en LDPC(18720, 6240) pour `bin-c2` et `bin-c2-rs`, avec les
trois règles d'assemblage, et 408 / 408 au rendement 1/2 avec la moyenne. Le rapport de GMI à
l'oracle va de 0,9824 (a-hist256-w1, moyenne, `bin-c3-rs`) à 1,0734. Les critères (b) et (c) ne
dépendent donc pas du réglage choisi parmi les histogrammes ; seul le rendement 4/7 sépare les
variantes (zone unique : 349 à 352 / 360 et 317 à 325 / 360 avec la moyenne ; zones 2 × 2 et plus :
360 / 360 et 360 / 360).

**Séparation entre choix et mesure** (CALCUL sur ces pièces, `criteres.txt`) : si l'on choisit la
variante sur `bin-c3-rs` SEUL (rapport de GMI, règle « moyenne »), sans regarder `bin-c2` ni
`bin-c2-rs`, on retient a-hist64x2-w8 parmi les variantes principales (a-hist32x2-w8 si le balayage
est inclus) ; mesurée ensuite sur `bin-c2` et `bin-c2-rs`, elle décode 408 / 408 (1/3), 348 / 348
(18720), 408 / 408 (1/2) et 360 / 360 (4/7) pour les deux conditions. C'est une séparation par
condition, pas des données neuves : la même visite, la même rafale, le même écran.

## 6. Critères de l'ADR (lot L1), tels quels

États : 6 par condition, une visite ; blocs : 408 (`bin-c2`, `bin-c2-rs`, n = 16 128), 180
(`bin-c3-rs`). Intervalles conservateurs par états (Wilson sur m_eff = 6) : avec 6 états sans échec,
la borne basse vaut 6 / (6 + 1,96²) = 0,610 du plafond (CALCUL). Entrelacement : π « etat » du labo
sauf mention. Débits utiles = blocs corrects × k / 8 / T, en Kio/s, CRC et en-tête FF1 non déduits
(métrique « utile » du labo, pas les Kio/s du tableau « Débits visés » de l'ADR). **T est désormais
la durée de la visite au rythme NOMINAL du format** (6 états × tenue 8 / 120 Hz = 0,400 s), connu du
récepteur (relecture L1b : T était tiré de `codes/gmi.csv` du labo, qui le corrige par le journal de
l'émetteur, information qu'un récepteur unidirectionnel n'a pas). La durée corrigée (0,4111,
0,4125, 0,4167 s) n'est gardée qu'en comparaison (`blocks.csv`, colonnes `*_tx`) : l'émetteur a
réellement affiché ces états 2,7 à 4 % plus lentement que le rythme nominal, donc **le débit de cette
émission était 2,7 à 4 % plus bas** que la colonne principale ; les deux sont donnés ci-dessous.

| Critère | Mesure | Seuil | Verdict |
|---|---|---|---|
| (a) cellules observées | 6 443 325 / 6 169 100 / 2 817 981, identiques au labo | ±1 % | **réussi** (écart 0) |
| (a) GMI `hist` oracle | 0,663552 / 0,690759 / 0,926223 contre 0,6635519 / 0,6907594 / 0,9262225 | ±0,01 | **réussi** (< 10⁻⁶) |
| (a) blocs 1/3, oracle gauss, flottant | 407 / 408 (`bin-c2`) et 408 / 408 (`bin-c2-rs`) ; labo 407 et 408 | ±2 | **réussi** (écart 0) |
| (a) blocs 1/2, oracle gauss, flottant | 345 / 408 et 396 / 408 ; labo 345 et 396 | ±3 % | **réussi** (écart 0) |
| (a) idem, décodeur entier du produit | 1/3 : 401 et 403 ; 1/2 : 362 et 399 | ±2 / ±3 % | **échoue à 1/3** (−6, −5) **et à 1/2 pour `bin-c2`** (+17, +4,9 % ; tolérance 334,7 à 355,4) ; `bin-c2-rs` à 1/2 : +3 (+0,8 %), dans la tolérance. Le critère (a) n'est réussi qu'avec le décodeur flottant du labo, voir (d) |
| (b) GMI aveugle / GMI oracle `hist` global (même règle) | a-hist64-w8 : ≥ 0,9987 (meilleure), ≥ 0,9960 (moyenne) ; a-hist64-w1 : ≥ 0,9971 (meilleure), ≥ 0,9907 (moyenne) ; a-hist64x2-w8 : ≥ 1,0004 ; a-hist64x4-w8 : ≥ 0,9879 ; a-gauss4x4-w8 : ≥ 0,9791 | ≥ 0,97 | **réussi** pour tous les histogrammes (balayage compris : ≥ 0,9824) et pour a-gauss4x4-w8 ; **échoue** pour a-gauss-w1 et a-gauss-w8 (0,919 à 0,952) et b-mix (0,27 à 0,84) |
| (c) code S en aveugle, LDPC(16128, 5376) (le (18720, 1/3) n'est pas dans `STANDARD_CODES`) | tous les histogrammes et a-gauss4x4-w8, entier : 408 / 408 et 408 / 408, pour les trois règles | ≥ 99 % | **réussi** (100 %) ; échoue pour a-gauss-w1 / w8 (401 à 406) et b-mix |
| (c) code S aligné LDPC(18720, 6240), mêmes variantes | 348 / 348 et 348 / 348 (a-gauss4x4-w8 : 347 / 348 une fois, union) ; π FF1 (a-hist64-w8, a-hist64x2-w8) : 348 / 348 et 348 / 348 | ≥ 99 % | **réussi** |
| (c) codes alignés contre LDPC(16128) même rendement, oracle `hist`, entier | 1/3 : 0 échec contre 0 ; 1/2 (16576, 8288) : 0 échec contre 0 (`bin-c2`) et 0 contre 1 (`bin-c2-rs`) | ±1 bloc | **réussi** |
| (d) entier et flottant, LLR `hist` | écart ≤ 1 bloc sur toutes les lignes o-hist et a-hist principales (o-hist : −1 au plus ; a-hist64-w1, w8, x2, x4 : 0) | ±1 bloc | **réussi** |
| (d) entier et flottant, autres LLR | o-gauss : de −6 à **+41** blocs (l'entier fait MIEUX que le flottant au rendement 1/2 : `bin-c2-rs` union 390 contre 349, `bin-c2` meilleure 362 contre 345) ; a-gauss-w8 : jusqu'à −7 ; a-gauss4x4-w8 : jusqu'à −4 ; b-mix1x1 : jusqu'à −349 (44 contre 393) | ±1 bloc | **échoue** |
| (e) union et moyenne, blocs à 1/2 | tableau ci-dessous | publier | publié |
| (e) dérive du recalage | §7 | publier | publié |
| (e) ms par étape sur PC | §8 | publier | publié (machine peu chargée, 14 à 30 %) |

**Diagnostic de (d)** (lignes `flottant_sur_i8` et `entier_lot16_echelle4`, oracle seulement) : sur
`bin-c2`, 1/3, LLR gaussiens, le flottant nourri des MÊMES `i8` décode 408 / 408 alors que l'entier en
décode 401 ; le même entier avec une échelle de 4 (saturation à ± 31,75 népers au lieu de ± 15,9)
décode 407. À 1/3, l'écart vient donc de la saturation des messages internes du décodeur entier
(± 127 pas, plancher décrit par l'ADR 0011) quand les LLR d'entrée sont trop confiants, pas de la
quantification de l'entrée. À 1/2, l'effet s'inverse : la saturation écrête des LLR gaussiens trop
confiants et l'entier décode jusqu'à 41 blocs de PLUS que le flottant (le flottant sur les mêmes `i8`
décode 365, l'entier à l'échelle 4 en décode 347, contre 362 pour l'entier à l'échelle 8). Avec un
mélange très trop confiant (`s_opt` 0,30), l'entier s'effondre. Le compte rendu précédent
(« jusqu'à 17 blocs ») ne regardait que la règle « meilleure » et un seul sens : il est corrigé ici.
Avec des LLR bien calibrés (`hist`, `s_opt` ≈ 1), l'entier suit le flottant à 1 bloc.

**Gain de l'union et de la moyenne** (rendement 1/2, LDPC(16128, 8064), blocs corrects / 408) :

| Condition | LLR | décodeur | meilleure | union | moyenne |
|---|---|---|---|---|---|
| `bin-c2` | o-gauss (méthode du labo) | flottant | 345 | 381 | 407 |
| `bin-c2` | o-gauss | entier | 362 | 402 | 405 |
| `bin-c2` | o-hist | entier | 408 | 408 | 408 |
| `bin-c2` | a-hist64-w8 | entier | 408 | 408 | 408 |
| `bin-c2` | a-hist64x2-w8 | entier | 408 | 408 | 408 |
| `bin-c2-rs` | o-gauss | flottant | 396 | 349 | 387 |
| `bin-c2-rs` | o-gauss | entier | 399 | 390 | 401 |
| `bin-c2-rs` | o-hist | entier | 407 | 408 | 408 |
| `bin-c2-rs` | a-hist64-w8 | entier | 407 | 406 | 408 |
| `bin-c2-rs` | a-hist64x2-w8 | entier | 408 | 407 | 408 |

Cellules observées : union et moyenne +0,15 % (`bin-c2`), +1,9 % (`bin-c2-rs`), +1,4 % (`bin-c3-rs`)
par rapport à la meilleure observation ; avec a-hist64-w8, information totale (GMI × cellules)
+1,1 %, +1,3 %, +0,2 % pour la moyenne (+0,2 %, +1,1 %, −0,4 % pour l'union). Avec les LLR `hist`,
le canal est déjà au plafond à 1/2 : l'union et la moyenne ne changent rien de mesurable (0 à
+1 bloc). L'**union « la plus pure » peut perdre** : `bin-c2-rs` 396 → 349 (o-gauss, flottant) et
407 → 406 (a-hist64-w8) ; la pureté des règles ne mesure pas la qualité optique d'une image, et la
règle remplace des rangées d'une image nette par celles d'une autre. La **moyenne** n'a perdu face à
la meilleure observation qu'avec des LLR gaussiens ou de mélange (par exemple o-gauss flottant
`bin-c2-rs` 396 → 387, o-gauss entier `bin-c3-rs` 179 → 177) ; avec les LLR `hist` (oracle ou
aveugles), elle ne perd jamais. Au rendement 4/7, c'est elle qui sépare : a-hist64-w8 313 → 342 →
351 / 360 (`bin-c2`) et 271 → 315 → 322 / 360 (`bin-c2-rs`).

**Rendements intermédiaires** (REJEU, entier, π « etat » ; `criteres.txt`, blocs corrects pour
`bin-c2` / `bin-c2-rs`, puis `bin-c3-rs`). Ajouté après relecture : la gaussienne par zones
a-gauss4x4-w8, mesurée dès le premier passage, et les histogrammes par zones, mesurés ici, n'y
figuraient pas.

| Variante | 4/7 LDPC(18088, 10336), meilleure | 4/7, moyenne | 2/3 LDPC(16128, 10752), meilleure | 2/3, moyenne |
|---|---|---|---|---|
| o-hist (oracle) | 316 / 275 / 162 | 353 / 326 / 162 | 0 / 0 / 180 | 0 / 0 / 180 |
| a-hist64-w8 | 313 / 271 / 162 | 351 / 322 / 162 | 0 / 0 / 180 | 0 / 0 / 180 |
| **a-hist64x2-w8** | **360 / 359 / 162** | **360 / 360 / 162** | 0 / 61 / 180 | 2 / 55 / 180 |
| a-hist64x4-w8 | 360 / 360 / 162 | 360 / 360 / 162 | 97 / 144 / 180 | 193 / 149 / 180 |
| a-gauss4x4-w8 | 353 / 360 / 162 | 359 / 355 / 162 | 24 / 120 / 180 | 101 / 125 / 180 |
| a-gauss-w8 | 37 / 76 / 160 | 64 / 78 / 157 | 0 / 0 / 176 | 0 / 0 / 176 |

(sur 360, 360 et 162 blocs au 4/7 ; 408, 408 et 180 au 2/3). La gaussienne par zones, quoique trop
confiante, gagnait déjà jusqu'à 89 blocs sur 360 au 4/7 sur l'histogramme à zone unique
(`bin-c2-rs`, meilleure : 360 contre 271) : la recommandation du premier compte rendu (zone unique)
écartait ce résultat sans le dire. L'histogramme par zones fait au moins aussi bien qu'elle partout
au 4/7 et reste bien calibré en 2 px. Au rendement 2/3 en 2 px, aucune variante n'approche du
plafond (au mieux 193 / 408).

**Permutation π FF1 contre « etat »** (meilleure observation, entier) : a-hist64-w8 à 1/3, mêmes
blocs corrects (408, 408, 348, 348, 180, 156) ; à 1/2, à 2 blocs près : LDPC(16576, 8288) `bin-c2`
394 / 396 avec π FF1 (2 mots faux à syndrome nul) contre 396 / 396, LDPC(16128, 8064) `bin-c2-rs`
408 contre 407 ; à 4/7, 317 contre 313 et 276 contre 271. a-hist64x2-w8 : identique avec les deux π
sur tous les codes (4/7 : 360 et 359).

**Mots faux à syndrome nul** : 101 sur toutes les lignes de `blocks.csv` (2 142 lignes, 23
étalonnages), tous au rendement 1/2 : 54 en LDPC(16576, 8288), 47 en LDPC(16128, 8064) ; 2 par ligne
par (variante, code, décodeur) pour les histogrammes à zone unique, 0 pour les histogrammes par zones, 9 à 10 pour la gaussienne à zone unique et pour o-gauss en LDPC(16576, 8288) ; ils ne sont écartés que par
l'oracle, le produit devra s'en remettre au CRC.

**Débits** (CHIFFRES DE REJEU, 6 états, une visite ; entier, moyenne, π « etat » ; T nominal du
format [borne basse par états], entre parenthèses T corrigé par le journal de l'émetteur) :

| Variante, code | `bin-c2` | `bin-c2-rs` | `bin-c3-rs` |
|---|---|---|---|
| a-hist64x2-w8, LDPC(18720, 6240) (réglage S) | 348 / 348 : 662,7 [404,0] (644,8 [393,1]) | 348 / 348 : 662,7 [404,0] (642,6 [391,8]) | 156 / 156 : 297,1 [181,1] |
| a-hist64x2-w8, LDPC(16128, 8064) (1/2) | 408 / 408 : 1 004,1 [612,1] (976,9 [595,6]) | 408 / 408 : 1 004,1 [612,1] (973,6 [593,6]) | 180 / 180 : 443,0 [270,1] |
| a-hist64x2-w8, LDPC(18088, 10336) (4/7) | 360 / 360 : 1 135,5 [692,3] (1 104,9 [673,6]) | 360 / 360 : 1 135,5 [692,3] (1 101,1 [671,3]) | 162 / 162 : 511,0 [311,5] |
| a-hist64-w8, LDPC(18088, 10336) (4/7) | 351 / 360 : 1 107,2 [658,7] (1 077,2 [640,9]) | 322 / 360 : 1 015,7 [561,4] (984,9 [544,4]) | 162 / 162 : 511,0 |
| a-hist64x2-w8, LDPC(16128, 10752) (2/3) | 2 / 408 : 6,6 | 55 / 408 : 180,5 [27,8] | 180 / 180 : 590,6 [360,1] (567,0 [345,7]) |

Les bornes basses par états du rendement 1/2 et du 4/7 dépassent 500 Kio/s en rejeu aveugle ; elles
ne valent que pour cette visite (CALCUL : 0,610 × plafond avec 6 états), la variante et le code ont
été choisis après avoir vu ces données (atténué par la séparation du §5, pas supprimé), et elles ne
remplacent pas les ≥ 100 états de la séance A.

## 7. Dérive du recalage (REJEU, `drift.csv`, 27 paires d'images consécutives de même condition)

- Homographie tirée des marqueurs : écart entre deux images consécutives, aux quatre coins et au
  centre de la zone de données, **médiane 3,29 px capteur, maximum 14,8 px** (`bin-c3-rs`, images
  157–158 ; 1,8 px capteur par cellule de 2 px).
- Champ de recalage par pilotes (tuiles de 192 px écran en 2 px, 288 en 3 px) : écart médian par
  tuile entre deux images **0,065 à 0,28 px écran** selon la paire (médiane des paires 0,136),
  maximum sur une tuile 5,8 (images 143–144).

Lecture (hypothèse, non démontrée) : le recalage d'une image sur l'autre bouge peu une fois
l'homographie refaite à chaque image ; c'est l'homographie qui bouge (bougé, obturateur déroulant ou
bruit de détection des coins). Une homographie « figée » (ADR D6) ne tiendrait pas sur ces images
sans suivi des marqueurs à chaque image ; un recalage par pilotes une image sur N après une
homographie par image reste plausible, N non mesuré.

## 8. Durées par étape sur ce PC (TEST, `timings.csv`, indicatives)

i9-13980HX, 32 fils rayon, charge relevée **14 % avant, 30 % après** le passage de référence (run3 ;
d'autres agents restaient actifs ; `charge_machine.txt`). Le premier passage (run2) avait été mesuré
sous 87 à 100 % de charge (détection des marqueurs : 28,4 ms médians contre 22,9 ici). Horloge murale, profil
`release`.

| Étape | n | Médiane (ms) | p95 | Unité |
|---|---|---|---|---|
| Lecture d'une image de `luma.raw` | 386 | 2,8 | 7,9 | image |
| Marqueurs + homographie (détection 4K, réduction 2 × 2, un fil) | 386 | 22,9 | 38,0 | image |
| Bandeaux | 386 | 0,14 | 0,29 | image |
| Règles et attribution des rangées | 386 | 3,7 | 5,4 | image |
| Recalage par pilotes | 34 | 3,1 | 4,9 | observation |
| Échantillonnage (1,12 M cellules) | 34 | 3,7 | 5,7 | observation |
| Égalisation et valeurs souples | 34 | 4,4 | 8,2 | observation |
| Front complet, toutes images | 386 | 27,4 | 47,1 | image |
| Front du labo (`Analyzer::process`, toutes métriques) | 38 | 122,8 | 184,6 | image |
| Assemblage meilleure / union / moyenne | 3 | 5,4 / 6,4 / 12,7 | - | moyenne par état de chaque condition |
| Étalonnage a-hist64-w8, moyenne (tables + LLR de 1,1 M cellules) | 18 | 25,2 | 32,9 | état |
| Étalonnage a-hist64x2-w8, moyenne | 18 | 23,1 | 29,5 | état |
| Étalonnage b-mix4x4, moyenne | 18 | 58,9 | 88,0 | état |
| Étalonnage oracle (ajustement commun) | 3 | 13,8 à 20,3 | - | moyenne par état de chaque condition |
| Signes et permutation | 276 | 9,2 | 20,0 | état |
| Décodage entier par lots de 16, n = 16 128 | 828 | 0,07 | 0,38 | bloc (mur, 32 fils) |
| Décodage flottant, n = 16 128 | 414 | 0,09 | 0,57 | bloc (mur, 32 fils) |

Après relecture, les durées d'étalonnage des variantes aveugles sont mesurées **par état** (n = 18
par règle : 3 conditions × 6 états) ; celles de l'oracle et de l'assemblage restent des moyennes par
état de chaque condition (n = 3). Les étapes du front et du décodage sont parallélisées (rayon) : ces
durées murales ne sont ni des coûts par fil ni des coûts sur le téléphone (ADR D6 : fils à grain
grossier, banc L6, NOT RUN).

**Détection des marqueurs et budget de l'ADR** (requalifié après relecture) : les « 10,6 ms » du
budget de l'ADR sont le temps d'appel de `process_frame` P0 COMPLET (détection, démodulation,
transport) sur le téléphone (Exynos 2400), démodulation séquentielle, images P0 RENDUES 3584 × 2048
(`M3_ffi_arm.md` §5.3, médiane 10,63 ms) ; ce n'est pas une mesure de détection sur PC. Les 22,9 ms
médians mesurés ici (38,0 au p95 ; 28,4 au premier passage sous charge) sont la seule détection, sur
PC, sur les vraies images 4K d'A-d1, avec le `Locator` du labo qui relance une détection permissive
quand un marqueur manque. Les deux chiffres ne se comparent pas ; le budget de détection est **à
mesurer sur machine au repos puis sur le téléphone (lot L6)**, il n'est pas « contredit ».

Itérations moyennes au rendement 1/2 (entier, `bin-c2`, meilleure observation) : 17,2 avec les LLR
gaussiens du labo, 8,2 avec a-hist64-w8, 6,0 avec a-hist64x2-w8 : un étalonnage bien calibré divise
aussi le coût de décodage.

## 9. Limites

- **6 états par condition, une visite, une rafale** : intervalles par états très larges ; les
  variantes, les codes et la règle d'assemblage ont été comparés sur les données qui les jugent
  (aucun jeu de validation ; la séparation par condition et le balayage du §5 montrent que les
  critères (b) et (c) n'en dépendent pas, mais le choix au 4/7 en dépend).
- **Rejeu**, pas transfert : pas de `BlockCodec`, pas de CRC, pas de RaptorQ, pas de temps réel.
- **Codes du produit non affichés** : décodage en coset sur les bits du labo (§4). LDPC(18720, 6240),
  (16576, 8288) et (18088, 10336) sont construits par `LdpcCode::standard` sans être dans
  `STANDARD_CODES` ni couverts par les vecteurs de conformité de `vq-softfec` ; **aucun code n'a été
  ajouté à `vq-softfec`** dans ce lot.
- **Géométrie du labo** (bandeau lab-frame v2 centré, M = 20) : le bandeau FF1 ancré, M = 12 et
  l'amorçage ne sont pas exercés.
- Variante a : les pilotes servent aussi à l'égalisation (biais léger) ; fenêtre « 8 » = les 6 états
  de la visite, causale ; en zones, la table d'une zone vide se replie sur celle de toute l'image.
- Variante b : `exp` / `ln` de la libm ; la variante a est sans libm (l'oracle, outil de rejeu, en
  utilise aussi).
- Durées : machine peu chargée mais non au repos (14 à 30 %), PC et non téléphone.
- Tests de la crate : la garde du front repose sur des captures SYNTHÉTIQUES (dégradées) et sur les
  valeurs du labo sur ces captures ; aucun vecteur figé tiré des images réelles (NON FAIT).
- Ruler gains et identité par l'image précédente : état conservé d'une image à l'autre comme chez le
  labo ; la passe B (fronts neufs sur les seules plages démodulées) redonne les mêmes valeurs.

## 9 bis. Points de l'ADR 0012 que ce lot contredit ou précise (avec la preuve)

| Point de l'ADR | Constat | Preuve |
|---|---|---|
| L1b : « ne lit dans `luma.raw` que les images 141 à 153, 346 à 358 et celles de `bin-c3-rs` » | Irréalisable si les indices doivent être retrouvés par le front lui-même, et contraire à la fidélité au labo (mémoire des règles, identité par l'image précédente) : les 386 images sont lues une fois, seules 38 sont démodulées | §2.3, `frames.csv` |
| Réserves : « la couverture n'explique pas les pertes » de `bin-c2` à 1/2 | Le modèle gaussien des LLR les explique sur cette visite : mêmes valeurs, 345 / 408 (gauss, flottant) contre 408 / 408 (`hist`, oracle ou aveugle) | §6, `blocks.csv` |
| D3 : décodeur entier `IntMinSum` sans condition sur les LLR | L'entier s'écarte du flottant de −349 à +41 blocs selon les LLR (saturation des messages à ± 127 : perte à 1/3 avec des LLR trop confiants, gain à 1/2 par écrêtage) ; il le suit à 1 bloc avec des LLR `hist` bien calibrés ; l'étalonnage doit viser `s_opt` ≈ 1 | §6, diagnostic de (d) |
| D3 : étalonnage aveugle rapporté à l'oracle | L'oracle `hist` GLOBAL n'est pas une borne haute : l'histogramme aveugle par zones 2 × 2 le dépasse de 4 % en 2 px | §5 |
| D6 : « homographie figée », recalage une image sur N | L'homographie varie de 3,3 px capteur (médiane) à 14,8 px (max) d'une image à la suivante ; elle doit être suivie à chaque image | §7, `drift.csv` |
| Budget : détection ≤ 10,6 ms par image | Non comparable (requalifié) : 10,6 ms = `process_frame` P0 complet sur le téléphone, images rendues ; ici 22,9 ms médians de seule détection sur PC, vraies images 4K ; à mesurer au repos puis sur le téléphone (L6) | §8, `timings.csv`, `M3_ffi_arm.md` §5.3 |
| D2 : union toujours, moyenne si L1 la valide | Union « la plus pure » perd jusqu'à 47 blocs ; moyenne jamais en défaut avec `hist` | §6 |

## 10. Recommandation pour la méthode à geler avant la séance A

**Geler a-hist64x2-w8 + moyenne des observations**, décodeur entier `IntMinSum` par lots de 16
(révisée après relecture ; le premier compte rendu recommandait la zone unique a-hist64-w8) :

- LLR : table apprise sur les seuls pilotes du format (aujourd'hui 17 500 par état en 2 px, 7 839 en
  3 px ; en FF1 s'y ajouteront les bits de bourrage connus), histogramme de **64 cases** sur
  [−0,5 ; 1,5), lissage ½, **régression isotone**, logarithme entier (sans libm), **fenêtre causale
  de 8 états**, **zones 2 × 2** (repli sur la table de toute l'image si une zone est vide), **tables
  par nombre d'observations (1, ≥ 2)**, échelle 8, saturation ± 127.
- Chiffres qui la justifient (REJEU aveugle, 6 états par condition, entier, moyenne) : GMI 1,0004 à
  1,0432 × oracle `hist` global ; 1/3 : 408 / 408, 408 / 408, 180 / 180 ; réglage S LDPC(18720,
  6240) : 348 / 348, 348 / 348, 156 / 156 ; 1/2 : 408 / 408, 408 / 408, 180 / 180 ; **4/7 : 360 / 360,
  360 / 360, 162 / 162** (zone unique : 351, 322, 162) ; entier = flottant ; 0 mot faux à syndrome
  nul ; 5,7 à 5,9 itérations à 1/2 ; 23 ms par état sur PC.
- Pourquoi 2 × 2 plutôt que 4 × 4 : 4 × 4 gagne au 2/3 en 2 px (193 et 149 / 408 contre 2 et 55),
  rendement qui reste de toute façon loin du plafond, mais devient sous-confiant en 3 px faute de
  pilotes (`s_opt` 1,44, rapport 0,9879) ; 2 × 2 est la variante que retient aussi un choix fait sur
  `bin-c3-rs` seul (§5). Pourquoi pas la gaussienne par zones : elle passe (b) et approche 2 × 2 au
  4/7 (353 à 360), mais reste trop confiante (`s_opt` 0,72 à 0,85) et s'écarte de 4 blocs du flottant.
- **Ne pas retenir** la gaussienne à zone unique (GMI −5 à −8 %, `s_opt` 0,56 à 0,82, réglage S
  manqué de 2 à 7 blocs) ni le mélange sans référence (GMI −16 à −73 %).
- Assemblage : **moyenne**, jamais l'union « la plus pure » (perte observée de 1 à 47 blocs).
- Ce choix est fait sur la visite qui le juge ; à valider en séance A sur des données neuves, méthode
  inchangée : BLER aveugle à 1/2, 4/7 et 1/3 sur ≥ 100 états, avec a-hist64-w8 et a-hist64x4-w8
  mesurés à côté pour vérifier le classement.

## 11. Ce qui reste ouvert

Récupération des images non identifiées (38 images verrouillées sans rangée propre) : NOT RUN.
Seconde passe dirigée par la décision (ADR D3) : NOT RUN. Bits de bourrage FF1 dans la table :
non applicables à A-d1. Banc téléphone : NOT RUN. Histogramme par zones : mesuré après relecture
(§5, §6), recommandé en 2 × 2, à valider sur données neuves. Vecteur figé tiré des images réelles
d'A-d1 dans les tests : NON FAIT. Validation sur données neuves : séance A.

## 12. Corrections après relecture adverse (lot L1b)

Deux relectures (fuite de vérité terrain ; fidélité du portage) ; constats reproduits, puis :

| Constat | Reproduit | Correction |
|---|---|---|
| Fuite de vérité dans l'aveugle | non : aucune fuite (vérifié à nouveau ; les 882 lignes communes de `blocks.csv` et les 81 de `gmi.csv` sont identiques entre run2 et run3, colonnes de durée et de débit mises à part) | séparation rendue physique : oracle, GMI et Wilson déplacés dans `labreplay`, `STREAM_DATA` retiré de la crate (§2.1) |
| Histogramme par zones déjà codé mais déclaré NOT RUN ; recommandation 1 × 1 battue | oui (zones 2 × 2 : 360 / 360 au 4/7 contre 351 et 322) | mesuré (§5, §6), recommandation révisée (§10), oracle global non borne haute (§5) |
| a-gauss4x4-w8 réussit (b) et bat 1 × 1 au 4/7 et au 2/3, non rapporté | oui | publié (§5, §6) |
| Critère (a) entier : échec à 1/2 `bin-c2` (+17, +4,9 %) omis | oui | corrigé (§6) |
| (d) « jusqu'à 17 blocs » | inexact : −349 à +41 selon les LLR | corrigé (§6, §9 bis) |
| Rapports de GMI du critère (b) incohérents | oui (0,9991… étaient ceux de la meilleure observation) | minimum par variante et par règle (§5, §6) |
| Pas de balayage de sensibilité ni de séparation choix / mesure | oui | balayage de 12 réglages et choix sur `bin-c3-rs` seul (§5) |
| T tiré du journal de l'émetteur | oui (−2,7 à −4 %) | T nominal du format, durée corrigée en comparaison (§6) |
| Coset « exactement » ; colonne `blocks_decoded` | oui | « aux égalités près, prudent » ; `blocks_evaluated` (§4) |
| Les tests ne gardent pas le front (1 mutation sur 10 détectée) | oui | `front_robustness.rs` et vecteurs du labo sur captures dégradées : 13 / 13 (§3) |
| Budget 10,6 ms mal qualifié ; durées d'étalonnage n = 3 | oui | requalifié, durées par état (n = 18) (§8) |
| Entrées dégénérées : `combine`, `rx = 0`, `w × h` | oui (paniques) | `combine` → `None`, constructeurs validés, `checked_mul`, tests (§2.1) |
| `StateAssembler` sans horodatage au rebouclage | oui (par lecture ; cas exécuté dans le test ajouté) | positions modulo le cycle, repli à 8 images (§2.1) ; A-d1 inchangé (18 états clos en ligne) |
| Code public inutilisé | oui | retiré (§2.1) |

## 13. Volet L1a : codes alignés, rendements intermédiaires, modèle de LLR (outil du labo)

Rejeu de la rafale A-d1 complète (386 images) par le `vqlab` figé du commit `1f871d2`, sans code
nouveau : 9 passes complètes et 32 passes d'une image. **Tout ce volet est du REJEU oracle**
(LLR étalonnés sur les bits connus des états de parité opposée, entrelacement « etat », meilleure
observation de chaque état) ; 6 états par condition. Pièces : `data/ff1_L1/L1a/`
(`codes_l1a.csv`, `crossval_l1a.csv`, `equivalence_alignes.csv`, `bornes_basses_500.csv`,
`diag_frames.csv`, `truth_borne_haute.csv`, `summarize.py`).

Blocs décodés sur blocs évalués (`codes_l1a.csv`) :

| Code | LLR | `bin-c2` | `bin-c2-rs` | `bin-c3-rs` |
|---|---|---|---|---|
| LDPC(16128, 1/3) | gauss / hist | 407 / 408 ; 408 / 408 | 408 / 408 ; 408 / 408 | 180 / 180 ; 180 / 180 |
| LDPC(18720, 1/3) aligné | gauss / hist | 348 / 348 ; 348 / 348 | 348 / 348 ; 348 / 348 | 156 / 156 ; 156 / 156 |
| LDPC(16128, 1/2) | gauss / hist | 345 / 408 ; **408 / 408** | 396 / 408 ; **408 / 408** | 180 / 180 ; 180 / 180 |
| LDPC(16576, 1/2) aligné | gauss / hist | 334 / 396 ; 396 / 396 | 377 / 396 ; 396 / 396 | 174 / 174 ; 174 / 174 |
| LDPC(16128, 9/16) | gauss / hist | 38 ; 376 / 408 | 62 ; 341 / 408 | 180 / 180 ; 180 / 180 |
| LDPC(16128, 4/7) | gauss / hist | 24 ; 359 / 408 | 61 ; 310 / 408 | 180 / 180 ; 180 / 180 |
| LDPC(18088, 4/7) aligné | gauss / hist | 22 ; 317 / 360 | 47 ; 278 / 360 | 162 / 162 ; 162 / 162 |
| LDPC(16128, 7/12) | gauss / hist | 5 ; 304 / 408 | 41 ; 259 / 408 | 180 / 180 ; 180 / 180 |
| LDPC(16128, 5/8) | gauss / hist | 0 ; 4 / 408 | 1 ; 81 / 408 | 180 / 180 ; 180 / 180 |
| LDPC(16128, 2/3) | gauss / hist | 0 ; 0 | 0 ; 0 | 180 / 180 ; 180 / 180 |

Ce que ce volet établit :

1. **Le modèle de LLR par histogramme domine le modèle gaussien.** Au rendement 1/2, il fait passer
   le binaire 2 px de 345 et 396 blocs à 408 sur 408 pour les deux jumelles, en deux fois moins
   d'itérations (8,2 contre 16 à 19). Les LLR gaussiens sont trop confiants (jusqu'à deux fois
   pour le binaire 3 px).
2. **Les codes alignés valent les codes mesurés.** Critère de l'ADR 0012 (section PARAMÈTRES :
   ±1 bloc au rendement 1/3, ±3 % au rendement 1/2) : tenu dans les deux modèles ; avec les LLR
   par histogramme, l'écart est nul. Le critère (c) du lot L1 de l'ADR disait « ±1 bloc » aussi
   au rendement 1/2 : il n'est pas tenu en gaussien pour `bin-c2-rs` (377 / 396 contre 396 / 408,
   écarts de signe changeant d'un état à l'autre, au bord du seuil). **Décision de
   l'orchestrateur (2026-12-03)** : le critère qui fait foi est celui de la section PARAMÈTRES,
   évalué avec le modèle de LLR retenu (histogramme) ; l'ADR est amendé en ce sens. Le code
   LDPC(16576, 8288) a produit 2 mots faux à syndrome nul en gaussien : le CRC par bloc reste
   indispensable.
3. **Rendements intermédiaires du binaire 2 px (à 0,92 pixel capteur par pixel d'écran).** En
   oracle et à la meilleure observation, 9/16 perd 8 à 16 % des blocs, 4/7 perd 12 à 24 %, 5/8 ne
   décode presque rien. Le rendement sûr dans ces conditions est 1/2. (Le volet L1b montre
   qu'avec la moyenne des observations et l'histogramme par zones, 4/7 décode 360 blocs sur 360
   en aveugle sur les deux jumelles : §5 et §6.)
4. **L'énigme des jumelles est résolue.** Toutes les pertes de `bin-c2` au rendement 1/2 venaient
   d'un seul état, vu par deux images : l'image 357 décode 11 blocs sur 68, l'image 358, même
   état, 68 sur 68. Le recalage fin par pilotes rate localement sur certaines images (îlot de
   2 × 2 cases où l'erreur symbole monte à ≈ 42 %, comme un décalage d'une cellule), et l'outil
   du labo ne gardait qu'une observation par état, la première en cas d'égalité. Avec le
   recalage sur la vérité (borne haute, jamais un récepteur), ces images décodent 67 à 68 blocs
   sur 68. Conséquence pour le produit : combiner toutes les observations d'un état (fait dans
   `StateAssembler`) et surveiller le recalage local.
5. **Bornes basses au-dessus de 500 Kio/s en validation croisée** (`bornes_basses_500.csv`) :
   `bin-c2-rs` au rendement 1/2 avec choix du seul modèle de LLR : 591,2 (585,3 sur la durée du
   tour filmé) ; `bin-c2` : 502,3 puis 495,6 sur le tour filmé, donc non robuste.
