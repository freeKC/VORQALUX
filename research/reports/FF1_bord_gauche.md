# FF1 : Cause de l'excès d'erreurs du bord gauche (séance B) et gain d'une correction

Date : 2026-12-04. Commit de base : `11b7884`. Outil construit d'abord dans un arbre figé à ce
commit, puis, après relecture, contre l'arbre courant du lot L8b (dont `crates/fast/src` modifié
sans changer un bit par la piste A : la reproduction du produit reste exacte, § 1). Rafale
analysée sur le brut : **F-r3** seule (code 3, rendement 2/3, tenue 6, 932 images 3840 × 2160,
cadrage 0,964, 621 états). Les trois autres rafales ne sont exploitées que par leurs pièces
(`research/reports/data/ff1_seanceB/F-r*/diag/`). Pièces de ce rapport :
`research/reports/data/ff1_bord_gauche/`.

Étiquettes : **REJEU** (images réelles rejouées hors ligne sur le PC), **SIMULATION** (caméra
synthétique), **CALCUL**, **TEST**, **NOT RUN**. Rien n'a tourné sur le téléphone : tout coût sur
l'appareil est NOT RUN. Aucune mesure de durée n'est publiée comme résultat de performance.

Ce rapport a été **corrigé après relecture** (§ 9) : la cause physique, la consigne de séance,
la tache de droite et la portée du gain ont été réécrites ; la consigne « téléphone parallèle à
l'écran » est RETIRÉE.

## 0. Résumé

- **Mécanisme (preuve forte)** : l'excès d'erreurs du bord gauche de F-r3 vient d'un **flou à
  l'échelle de la cellule présent dans l'image brute elle-même**, horizontal à cet endroit. La
  diaphonie horizontale (poids des voisines gauche et droite rapporté au poids du bit de la
  cellule, valeur brute du capteur) vaut 0,33 dans la colonne de zones de gauche contre 0,14 au
  centre, et monte à 0,48 en bas à gauche ; le gain utile d'un bit y tombe à 68 codes contre 98
  au centre, à bruit résiduel égal (13,2 à 14,8 codes). Une mesure indépendante de toute
  homographie et de tout recalage (autocorrélation de l'image brute à 2 pixels capteur) le
  confirme : 0,42 à 0,63 dans la colonne de gauche contre 0,17 à 0,25 au centre, la verticale
  restant comparable d'une colonne à l'autre à mi-hauteur.
  REJEU.
- **Ce flou n'est pas seulement horizontal ni seulement à gauche** : c'est un **flou anisotrope
  qui varie dans le champ** : horizontal au bord gauche et dans la tache zx = 6, vertical en haut
  et en bas au centre (diaphonie verticale 0,34 et 0,30 en haut au centre contre 0,14 à
  mi-hauteur), relevé dans les deux directions aux coins gauches (carte 8 × 5, § 2). La phrase
  « diaphonie verticale la même partout » de la première version était fausse (vraie seulement
  en moyenne par colonne).
- **Origine physique : NON ÉTABLIE.** L'inclinaison mesurée de l'écran **n'explique pas** la
  carte du flou : à échelle locale égale à celle du centre (même distance), la diaphonie
  horizontale va de 0,12 à 0,60 ; le coin bas-gauche, le plus flou (0,48, 14,9 % d'erreurs), est
  à la même distance que le centre ; le coin haut-gauche, le plus proche, est peu flou (0,24) ;
  corrélation de rang entre diaphonie et écart d'échelle 0,17 sur 640 zones (CALCUL). Restent
  possibles, non départagées : objectif (décentrement, astigmatisme, courbure de champ),
  stabilisation optique, traitement d'image du téléphone (correction de distorsion, netteté et
  débruitage, réduction du capteur vers le flux 4K), ou l'écran lui-même.
- **Tache de droite (zx = 6, rangées 2 et 3)** : ce n'est pas un reflet (noir local normal). C'est
  un **étalement horizontal local et ASYMÉTRIQUE**, visible dans l'image brute (même mesure
  indépendante) ; le décalage local optimal ORACLE le compense en partie (6,77 → 2,58 %
  d'erreur), mais cela prouve seulement l'asymétrie, pas un défaut du recalage du produit seul.
  Régression à voisines séparées (rangées 2 et 3) : poids de la voisine DROITE 0,61 et 0,74,
  de la voisine gauche 0,16 et 0,14 (rapportés au poids du bit) ; un décalage d'échantillonnage
  produirait la même signature, d'où l'importance de la mesure brute, qui, elle, ne dépend pas
  du recalage. La même zone est en excès sur F-r4 (33 et
  39 ‰ contre 4 à 13 ‰ autour), ce qui suggère un défaut lié à l'écran ou à la pose, non examiné.
- **Écartées par une mesure dédiée** : voile ou reflet (H3), seuil global comme cause (H4 : facteur
  aggravant seulement), effet temporel (H5), défaut du logiciel VORQALUX (H6). Le recalage (H2)
  est écarté pour le bord gauche. Le traitement d'image du téléphone (H7) n'est PAS testé.
- **Gain chiffré d'une correction logicielle AVEUGLE (REJEU, F-r3 entière, blocs perdus en
  coset)** : c'est un **égaliseur global**, pas une correction propre au bord gauche :

  | Correction | code 4 (3/4) | code 5 (4/5) | code 6 (5/6) |
  |---|---|---|---|
  | Produit actuel (a-hist64x2-w8) | 0,627 % | 7,450 % | 16,712 % |
  | Étalonnage aveugle par zones 8 × 5 | 0 | 1,748 % | 6,857 % |
  | Égaliseur à voisinage AVEUGLE limité aux colonnes zx 0 et 1 + étalonnage du produit | 0,002 % | 0,697 % | 4,380 % |
  | Égaliseur à voisinage AVEUGLE limité aux colonnes zx 0 et 1 + étalonnage aveugle 8 × 5 | 0 | 0,005 % | 0,714 % |
  | Égaliseur à voisinage AVEUGLE (tout l'écran) + étalonnage du produit | 0 | 0,003 % | 0,360 % |
  | Égaliseur à voisinage AVEUGLE (tout l'écran) + étalonnage aveugle 8 × 5 | 0 | 0 | 0,003 % (1 / 34 155, un MOT FAUX) |
  | Borne haute (égaliseur et étalonnage oracles 8 × 5) | 0 | 0 | 0 |

  Le seul bloc perdu de la meilleure variante est un mot faux (le décodeur converge vers un autre
  mot de code) : le CRC du produit l'écarterait, il ne corromprait pas le fichier. Dispersion
  d'une tranche de la rafale à l'autre (8 tranches de 77 ou 78 états) : au code 6, égaliseur
  global + produit de 0 à 1,42 % selon la tranche (médiane 0,02 %), égaliseur global + 8 × 5 de
  0 à 0,024 % ; produit actuel de 9,4 à 24,3 %. Ce qui revient au bord gauche seul : la ligne
  « limitée aux colonnes zx 0 et 1 », la plus grande part (code 5 : 7,45 → 0,70 % ; code 6 :
  16,7 → 4,38 %), le reste de l'écran apportant la suite (→ 0,003 % et 0,36 %).
- **Limite principale** : une seule rafale avec brut, filmée hors de la cible de cadrage, qui a
  aussi servi à mettre l'outil au point (aucun jeu de validation indépendant). Les rendements
  4/5 et 5/6 n'ont jamais été affichés dans ces conditions. Les gains sont des prédictions du
  rejeu en coset, pas des transferts. Pièce F-r2 de la séance B : 10 à 12 % d'erreurs dans la
  colonne de gauche n'empêchent pas 0 perte au code 5 avec le produit actuel.

## 1. Outil : `ff1-labreplay ff1-edge` et `ff1-edge-lab`

Nouveau module `crates/fast/labreplay/src/ff1edge.rs` (sous-commandes ajoutées dans `main.rs`).
`ff1-edge` reprend la chaîne de `ff1-run` : récepteur du produit avec les réglages de
`fast-decode`, association image → état par le produit, bits affichés régénérés depuis le
fichier et le journal de l'émetteur. Il garde en plus les 16 dernières images et recalcule leur
homographie comme le front du produit. Il rééchantillonne alors chaque observation exactement
comme le produit : centre de cellule, champ de décalages de l'observation, homographie,
interpolation bilinéaire, puis l'égaliseur local du produit.

**Contrôle de reproduction (REJEU)** : sur F-r3 entière, 932 homographies identiques au bit
près à celles du produit, et **0 valeur souple différente sur 837 388 650**, dans la première
passe (arbre figé à `11b7884`) comme dans la passe corrigée (arbre courant, § 9). Le rejeu de
référence de l'outil redonne exactement les pertes de `ff1-run` : 257 / 40 986, 2 822 / 37 881
et 5 708 / 34 155 blocs aux codes 4, 5 et 6. L'erreur dure de l'état (4,404 %) et celle de la
colonne de gauche (9,24 %) sont aussi identiques.

Sorties (`research/reports/data/ff1_bord_gauche/F-r3/`) :

| Fichier | Contenu |
|---|---|
| `zones_fines.csv` | 32 × 20 zones : erreurs dures (observations, état, par classe d'image), meilleur seuil local, IM locale, GMI d'une table globale idéale, régression de la valeur brute sur les voisines (noir, blanc, gain, diaphonies ; en fin de ligne, diaphonies gauche et droite séparées), moments bruts et souples, saturation, erreur après décalage local optimal |
| `cartes_8x5.csv` | diaphonies horizontale et verticale, erreur dure de l'état et gain d'un bit, par zone 8 × 5 (agrégées des zones fines, `../verif_b.py`) |
| `autocorrelation_brute.csv` | corrélation de l'image BRUTE à 1, 2 et 3 pixels capteur, horizontale et verticale, par zone 8 × 5 (4 images ; `../autocorr_brut.py`) |
| `regroupements.csv` | mêmes mesures H4 par 8 × 5, 8 × 1, 32 × 1, 2 × 2, 1 × 1 |
| `colonnes.csv` | erreur dure par colonne de cellules (1 400 colonnes) |
| `decalages.csv` | 16 × 10 zones : décalage (dx, dy) optimal (médiane et quartiles sur 932 observations), critère de Fisher |
| `bords.csv`, `bords_images.csv` | largeur 10–90 % (pixels capteur et écran), milieu, plateaux des bords des règles (par bande de hauteur) et des marqueurs ; par image |
| `echelles.csv` | échelle locale et position au capteur des bords de la zone de données |
| `variantes.csv`, `variantes_zones.csv`, `variantes_tranches.csv` | rejeu en coset des codes 3 à 6 sous 15 variantes ; GMI et erreurs de signe des LLR par colonne de zones ; pertes par tranche de la rafale (8 tranches d'états consécutifs) |
| `temps.csv` | erreur dure par état (colonne de gauche, centre, reste) |
| `tableaux.md` | tableaux de ce rapport, recalculés par `../tableau.py` |

`ff1-edge-lab` mesure les bords des règles et des marqueurs, les échelles et le profil des
aplats sur les captures de cadrage (trame du labo). Pièces : `cadrage/bords_echelles.csv`,
`cadrage/aplats.csv` et `cadrage/mise_au_point.csv` (mise au point relevée image par image par
le téléphone, champ `focus_distance` de `frames.jsonl`, en dioptries, pour les sept captures de
cadrage et les quatre rafales). `pieces.py` exploite les pièces de la séance B des quatre rafales
et produit `stabilite_4_rafales.csv`.

Variantes rejouées : `produit` (a-hist64x2-w8) ; `aveugle:RXxRY[:W]` (même histogramme, zones
RX × RY, fenêtre W, pilotes et bourrage seulement) ; `oracle:RXxRY` (table apprise sur toutes
les cellules de l'état) ; préfixes `isi-aveugle+`, `isi-aveugle-gauche+` (égaliseur à voisinage
appliqué aux seules colonnes de zones zx 0 et 1), `isi-oracle+` et `recale+` (observations
rééchantillonnées au décalage local optimal, ORACLE).

**Égaliseur à voisinage** : sur la moyenne des observations, par zone 8 × 5,
`b̂ = w0 + w1·s + w2·(s_gauche + s_droite) + w3·(s_haut + s_bas)`. Une voisine hors grille ou
non observée vaut 0,5. Les coefficients sont ajustés par moindres carrés sur les pilotes et les
bits de bourrage connus du récepteur, cumulés sur les 8 derniers états (version aveugle), ou sur
toutes les cellules de l'état (version oracle). La valeur `b̂` remplace la valeur souple des
données et des pilotes avant l'étalonnage. L'apprentissage aveugle a été relu par le relecteur :
pilotes et queue `perm[used..]` du code (bourrage connu du produit) seulement, évaluation sur
`perm[..used]`, sans recouvrement, fenêtre causale, décodage par l'IntMinSum des vrais codes
FF1 en coset.

## 2. Hypothèses, mesures et verdicts

Tableau par colonne de zones (8 colonnes de 175 cellules ; F-r3 entière, REJEU ; « obs. » =
observations isolées, « état » = moyenne des observations d'un état) :

| Mesure | zx 0 | zx 1 | zx 2 | zx 3 | zx 4 | zx 5 | zx 6 | zx 7 |
|---|---|---|---|---|---|---|---|---|
| Erreur dure, état (%) | 9,24 | 6,17 | 2,43 | 2,82 | 2,24 | 3,51 | 7,61 | 1,21 |
| Id., meilleur seuil local (%) | 8,53 | 4,95 | 1,22 | 1,44 | 1,08 | 2,26 | 6,63 | 0,62 |
| Erreur dure, obs. (%) | 8,80 | 5,82 | 2,56 | 3,29 | 2,59 | 3,29 | 6,77 | 1,14 |
| Id., décalage local optimal (%) | 8,65 | 4,16 | 2,35 | 1,67 | 1,39 | 2,04 | 2,58 | 1,11 |
| IM locale (bit/cellule) | 0,740 | 0,844 | 0,958 | 0,952 | 0,963 | 0,921 | 0,817 | 0,978 |
| GMI, table globale idéale | 0,673 | 0,830 | 0,941 | 0,932 | 0,942 | 0,900 | 0,735 | 0,954 |
| Diaphonie horizontale | 0,329 | 0,253 | 0,166 | 0,139 | 0,136 | 0,176 | 0,256 | 0,157 |
| Diaphonie verticale (moyenne de la colonne) | 0,192 | 0,188 | 0,186 | 0,234 | 0,219 | 0,188 | 0,189 | 0,160 |
| Gain d'un bit (codes capteur) | 68,3 | 77,7 | 92,2 | 98,0 | 99,5 | 92,8 | 83,9 | 95,1 |
| Écart résiduel (codes) | 13,5 | 13,4 | 13,2 | 14,0 | 13,6 | 13,9 | 14,8 | 12,2 |
| Noir, voisines noires (codes) | 79,6 | 90,7 | 90,9 | 89,5 | 89,2 | 88,9 | 83,8 | 70,2 |
| Blanc, voisines blanches (codes) | 241,4 | 254,3 | 265,8 | 269,1 | 267,8 | 264,2 | 254,2 | 237,7 |
| Saturées hautes (%) | 0,00 | 0,00 | 0,07 | 0,49 | 0,29 | 0,03 | 0,00 | 0,00 |

Régression par zone fine, sur les cellules intérieures des rangées propres :
`v = a + c·b + h·(b_g + b_d) + w·(b_h + b_b) + d·(diagonales)`, où v est la valeur brute
interpolée au centre de la cellule et b les bits affichés (pilotes compris). Diaphonie
horizontale = h / c ; « noir » = a ; « blanc » = a + c + 2h + 2w + 4d. Le noir et le blanc
incluent la seconde couronne de voisines, au hasard à 50 %. Ce sont des niveaux d'environnement
local, pas des noirs purs : les plateaux noirs des marqueurs valent 13 à 24 codes. Une seconde
régression, sur les mêmes cellules, sépare les voisines gauche et droite
(`… + h_g·b_g + h_d·b_d + …`) : diaphonies gauche h_g / c et droite h_d / c (asymétrie).

### H1, optique ou traitement d'image (flou, netteté variable) : mécanisme **CONFIRMÉ** (flou anisotrope variable dans le champ) ; origine **NON ÉTABLIE**

Mesures :
- **Diaphonies dans les données** (cartes 8 × 5, `cartes_8x5.csv`, CALCUL sur `zones_fines.csv`,
  moyennes pondérées des zones fines) :

  ```
  horizontale (h / c)                      verticale (w / c)
  0,24 0,16 0,15 0,18 0,17 0,14 0,14 0,13   0,22 0,21 0,22 0,34 0,30 0,21 0,18 0,15
  0,28 0,19 0,16 0,15 0,14 0,15 0,17 0,13   0,19 0,18 0,20 0,24 0,22 0,18 0,19 0,16
  0,32 0,35 0,18 0,13 0,13 0,20 0,38 0,15   0,16 0,18 0,16 0,17 0,17 0,17 0,20 0,16
  0,40 0,36 0,18 0,12 0,12 0,24 0,44 0,18   0,16 0,16 0,14 0,14 0,15 0,17 0,21 0,16
  0,48 0,28 0,18 0,10 0,10 0,18 0,23 0,21   0,22 0,20 0,19 0,23 0,23 0,21 0,18 0,18
  ```

  Horizontale : forte sur la colonne de gauche, croissante du haut (0,24) vers le bas (0,48),
  comme l'erreur dure (5,5 → 14,9 %), et dans la tache zx = 6 (0,38 à 0,44). Verticale : forte
  en haut au centre (0,34 et 0,30, contre 0,14 à mi-hauteur au centre), relevée en bas au centre
  (0,23) et aux coins gauches (0,22). Le flou n'est donc ni purement horizontal ni propre au
  bord gauche : il est **anisotrope et varie dans le champ**.
- **Autocorrélation de l'image BRUTE** (REJEU, `autocorrelation_brute.csv`, sans homographie,
  sans recalage, sans égaliseur ; fenêtres de 120 × 120 pixels capteur au centre de chaque zone
  8 × 5, images 50, 290, 530 et 770 ; corrélation entre pixels distants de 2 pixels capteur,
  soit ≈ une cellule) :

  ```
  horizontale à 2 px                       verticale à 2 px
  0,42 0,32 0,29 0,30 0,30 0,28 0,28 0,23   0,39 0,40 0,41 0,45 0,42 0,39 0,36 0,32
  0,45 0,36 0,31 0,25 0,25 0,28 0,29 0,24   0,35 0,33 0,35 0,35 0,32 0,34 0,33 0,33
  0,47 0,45 0,32 0,24 0,24 0,27 0,38 0,25   0,30 0,26 0,28 0,30 0,31 0,29 0,29 0,30
  0,55 0,50 0,32 0,21 0,20 0,28 0,40 0,31   0,32 0,27 0,27 0,24 0,23 0,28 0,29 0,29
  0,63 0,42 0,30 0,18 0,17 0,27 0,33 0,35   0,38 0,29 0,32 0,37 0,36 0,30 0,29 0,30
  ```

  Même structure que les diaphonies, sans aucun recalage : étalement horizontal fort à gauche
  (0,42 en haut à 0,63 en bas) et dans la tache zx = 6 (0,38 et 0,40), faible au centre (0,17 à
  0,25) ; étalement vertical plus fort en haut (0,32 à 0,45, maximum en haut au centre) et en
  bas au centre (0,36 et 0,37) qu'à mi-hauteur (0,23 à 0,31). Les écarts d'une image à l'autre
  sont faibles (corrélation horizontale à 2 px de la zone haut-gauche : 0,40 à 0,43 sur les 4
  images). Ces chiffres recoupent ceux, indépendants, du relecteur (0,50 à gauche contre 0,23 au
  centre ; 0,38 à 0,40 dans la tache ; 0,43 à 0,45 en haut au centre). Pour mémoire (relecteur,
  CALCUL), un damier aléatoire de cellules de 1,95 pixel sans flou donne ≈ 0,09.
- **Contraste** : le gain d'un bit est le plus faible à gauche, à bruit égal. Le rapport
  gain / écart vaut 5,1 contre 7,0 à 7,8 ailleurs. La perte de contraste à grande échelle (blanc
  − noir : 162 codes à gauche, 180 au centre, 167 à droite) est bien plus faible que la perte à
  l'échelle de la cellule (68 contre 98) : signature d'un flou, pas d'un défaut photométrique.
- **Bords des règles** (largeur 10–90 % des bords garantis entre bandes, pixels capteur,
  médiane sur 932 images, `bords.csv`) :

  | Bande de hauteur | 0 (haut) | 1 | 2 | 3 | 4 (bas) | toutes |
  |---|---|---|---|---|---|---|
  | Règle gauche | 2,04 | 2,50 | 3,11 | 3,28 | 2,90 | 2,84 |
  | Règle droite | 3,15 | 2,31 | 2,03 | 2,21 | 2,56 | 2,44 |
  | Diaphonie horizontale, colonne de données voisine (zx 0 / zx 7) | 0,24 / 0,13 | 0,28 / 0,13 | 0,32 / 0,15 | 0,40 / 0,18 | 0,48 / 0,21 | |

  **Cohérent à gauche, incohérent à droite** (CALCUL, corrélation de rang par bande entre
  largeur de la règle et diaphonie de la colonne voisine : 0,70 à gauche, −0,10 à droite, 0,43
  sur les 10 points) : en haut à droite, la règle est la plus floue (3,15) au-dessus des données
  les plus nettes de l'écran, et le marqueur haut-droit est très flou (4,09 à 5,16 pixels) au
  -dessus de données nettes. Les règles ne sont donc PAS une preuve indépendante du flou des
  données tant que cet écart n'est pas expliqué (autre position dans le champ, plus loin du
  centre ; contraste et voile différents). Bords des marqueurs (pixels capteur) : haut-gauche
  1,72 / 2,17 / 1,89 / 3,64 (côtés gauche, droit, haut, bas) ; haut-droit 4,09 / 3,39 / 2,37 /
  5,16 ; bas-droit 3,23 / 1,94 / 1,58 / 2,25 ; bas-gauche 2,23 / 2,68 / 2,20 / 2,02.
- **Échelle et position** (`echelles.csv`) : 0,990 pixel capteur par pixel écran à gauche, 0,973
  au centre, 0,958 à droite ; 0,994 en haut, 0,954 en bas. L'écran est incliné : gauche et haut
  plus proches. Centre de la zone de données au capteur : (1 929 ; 1 013) pour un capteur de
  3 840 × 2 160. Bords gauche et droit à u = 555 et 3 281, symétriques.
- **L'inclinaison n'explique pas le flou (test à distance égale, CALCUL)** : échelle locale sx
  interpolée au centre de chaque zone fine (9 positions d'`echelles.csv`). Les 96 zones fines à
  |sx − sx_centre| < 0,003 (même distance que le centre) ont une diaphonie horizontale de 0,118
  (zx 19, centre, 0,6 % d'erreur) à 0,598 (zx 0, zy 17, 18,8 % d'erreur). Bas-gauche (8 × 5) :
  sx 0,971, diaphonie 0,48, 14,9 % ; centre : sx 0,976, diaphonie 0,13, 0,8 % ; haut-gauche, le
  plus proche : sx 1,005, diaphonie 0,24, 5,5 %. Corrélation de rang (diaphonie horizontale,
  |Δsx|) sur 640 zones fines : 0,17. Une défocalisation due à l'inclinaison donnerait le même
  flou à distance égale : ce n'est pas le cas.
- **Captures de cadrage 1920 × 1080 : NON CONCLUANTES** (`ff1-edge-lab`, 32 images par
  position, six positions verrouillées sur sept). La règle droite y est plus floue que la gauche
  sur les six (pixels capteur 1080p : 3,39 / 2,45 ; 2,04 / 1,50 ; 3,71 / 2,85 ; 2,07 / 1,53 ;
  2,80 / 2,25 ; 2,45 / 2,13), mais ces captures ne peuvent ni confirmer ni contredire
  l'asymétrie de la 4K : un bord de règle y couvre 4,6 à 7,3 pixels écran (contre une différence
  gauche/droite d'environ 1 pixel en 4K), elles passent par un autre mode de capture et un autre
  étage de mise à l'échelle du téléphone, avec une autre mise au point (`mise_au_point.csv` :
  1,96 dioptrie à la position de 14 h 30 contre 3,26 pour F-r3 ; 1,51 à 3,61 selon la position),
  et le plateau noir de la règle DROITE y est voilé sur les six (30 à 92 codes contre 22 à 65 à
  gauche ; 69,5 contre 33,4 à la position de 14 h 30). La première version en concluait que le
  phénomène « ne tient pas à un côté fixe de l'écran » : conclusion RETIRÉE.

Verdict : le mécanisme est un flou à l'échelle de la cellule, présent dans l'image brute,
anisotrope et variable dans le champ (horizontal au bord gauche et dans la tache zx = 6,
vertical en haut et en bas au centre, les deux aux coins gauches). Il est confirmé dans les
données par deux mesures, dont une indépendante du recalage. Son origine physique n'est pas
établie : l'inclinaison de l'écran ne l'explique pas (test à distance égale) ; restent
l'objectif (décentrement, astigmatisme), la stabilisation optique, le traitement d'image du
téléphone (H7) ou l'écran. Les valeurs de mise au point du téléphone ne sont pas étalonnées.

### H2, géométrique (recalage) : **ÉCARTÉE pour le bord gauche** ; pour la tache de droite, **non établie seule**

Mesure : pour chaque observation et chaque zone de 16 × 10, l'outil essaie 81 décalages
(±1 pixel écran au pas de 0,25), ajoutés au champ du produit. Il retient celui qui maximise la
séparation (Fisher) des valeurs brutes des cellules à 0 et à 1 (bits affichés : ORACLE), puis
rééchantillonne l'observation entière au décalage de chaque zone et rejoue l'égaliseur du
produit.

- Colonne de gauche : décalage optimal médian (0 ; 0) sur toutes ses zones, sauf ±0,25 aux
  coins. Erreur dure des observations de 8,80 % à 8,65 % : le recalage n'y est pour rien. La
  relecture l'a confirmé avec des zones de recalage 32 × 20 (images 600 à 720 : 8,75 → 8,41 %).
- Décalages résiduels : dx = −0,75 à −1,0 pixel écran au centre-droit à mi-hauteur
  (x ≈ 2 300 à 2 550), +0,5 à +0,75 au centre-gauche, dy = +0,5 en haut au centre
  (`decalages.csv`). Le rééchantillonnage fait passer zx = 6 de 6,77 à 2,58 %, zx = 1 de 5,82 à
  4,16 %, zx = 3 de 3,29 à 1,67 %, et l'ensemble de 4,28 à 3,00 %.
- **Requalification (relecture)** : dans la tache zx = 6, l'image brute montre un vrai étalement
  horizontal (autocorrélation, H1), et la régression à voisines séparées montre qu'il est
  asymétrique : poids de la voisine droite 0,61 et 0,74 contre 0,16 et 0,14 pour la gauche
  (rangées 2 et 3). La colonne de gauche est elle aussi asymétrique (droite 0,36 à 0,58, gauche
  0,18 à 0,38), la colonne zx = 1 dans l'autre sens au milieu (gauche 0,45 et 0,44, droite 0,25
  et 0,27). Un décalage d'échantillonnage donnerait la même signature : la régression seule ne
  sépare pas un flou asymétrique d'un décalage ; l'autocorrélation brute, elle, établit qu'il y a
  bien un étalement dans l'image. Un décalage qui « recentre » la cellule sur une réponse
  asymétrique améliore la séparation sans qu'il y ait d'erreur de recalage : le gain du décalage
  ORACLE prouve l'asymétrie, pas l'absence de flou, ni un défaut du seul recalage du produit
  (réponse optique décentrée, image fantôme décalée, ou recalage biaisé par ce flou : non
  départagés). De même, l'excès du haut au centre (78 et 58 ‰ en zx 3 et 4, zy 0) coïncide avec
  la plus forte diaphonie VERTICALE de l'écran (0,34 et 0,30) : il ne relève pas du seul
  décalage dy = +0,5 comme l'écrivait la première version.
- Bords des règles : le milieu mesuré s'écarte de l'homographie de +0,7 pixel écran (médiane) à
  gauche et de −1,6 à droite. C'est le résidu de l'homographie hors de la zone de données, que
  le champ de décalages corrige dans les données.

Verdict : écartée pour le bord gauche. Pour la tache de droite et le haut au centre, le levier
du décalage oracle est réel mais la cause n'est pas un défaut de recalage établi : flou
asymétrique d'abord. Pourquoi le champ du produit laisse ces décalages (tuiles de 192 pixels,
barycentre du plateau, seuil de corrélation, ou biais dû au flou) n'est pas analysé.

### H3, photométrique (reflet, voile, angle, vignetage) : **ÉCARTÉE** (en 4K)

- Niveau noir local à gauche : 79,6 codes, plus bas que le centre (89 à 91), pas plus haut. Un
  voile le relèverait. Plateaux noirs des règles : 22,5 à gauche, 23,6 à droite (4K).
- Saturation : 0,00 % à gauche ; les seules cellules saturées sont au centre (0,3 à 0,5 %).
- Aplats des captures de cadrage (images uniformes repérées automatiquement, 9 à 29 par
  position, rapport au centre à mi-hauteur) : colonne de gauche 0,87 à 0,90, de droite 0,84 à
  0,87, sur les six positions. Vignetage symétrique, légèrement plus fort à droite.
- En 1080p, en revanche, le plateau noir de la règle DROITE est voilé sur les six positions de
  cadrage (H1) : un voile existe donc dans ce mode, du côté droit, sans effet visible en 4K
  (plateaux 22,5 et 23,6). Non expliqué.
- Tache de droite de F-r3 : noir local 83,8 codes (normal), aucune saturation : pas un reflet.

### H4, étalonnage global : **ÉCARTÉE comme cause, CONFIRMÉE comme facteur aggravant**

Précision : l'étalonnage du produit n'est pas global. a-hist64x2-w8 travaille déjà par zones
2 × 2 (`l1_pilot_config`). La valeur souple sort en outre d'un égaliseur local affine par
tuiles de 48 cellules, d'où des moyennes souples presque idéales même à gauche (−0,005 et 0,980).

- Erreur dure au seuil 0,5 contre meilleur seuil local, par colonne de zones (état) : gauche
  9,24 → 8,53 %, reste 3,71 → 2,60 %. Le seuil ne répare pas le bord gauche ; le gain relatif y
  est plus faible qu'ailleurs. Seuil optimal 0,59 à 0,66 partout (distributions asymétriques).
- Information : à gauche, l'IM locale vaut 0,740 bit et la GMI d'une table globale idéale
  0,673 (−0,067) ; au centre 0,958 contre 0,941. Une table commune donne des LLR trop confiants
  à gauche et dans la tache de droite (GMI réelle du produit : 0,688 à gauche, 0,740 en zx = 6,
  0,94 au centre).
- Pilotes disponibles par zone (CALCUL) : 17 500 pilotes par état, soit 437 par zone de 8 × 5
  et 3 500 par colonne de 8 × 1. S'y ajoutent les bits de bourrage connus du code affiché
  (6 516 au code 3, 14 820 au code 6), soit 600 à 800 cellules connues par zone 8 × 5 et par
  état, × 8 états de fenêtre.

Effet sur les blocs (§ 3) : l'étalonnage par zones aveugle 8 × 5 divise les pertes par 4 au
code 5 et par 2,4 au code 6. Le seuil n'y joue presque aucun rôle (erreur de signe des LLR
inchangée, 3,43 %) : c'est la juste confiance des LLR par zone qui aide le LDPC.

### H5, temporel, obturateur déroulant : **ÉCARTÉE**

- Par classe d'observation (colonne de gauche, erreur dure des observations) : première image
  de l'état 8,83 %, suivante 8,75 %, observation complète 8,74 %, partielle 7,67 %.
- Dans le temps (`temps.csv`) : erreur de la colonne de gauche par état, médiane 9,24 %,
  écart-type 0,15 point (621 états), quartiles de la rafale 9,31 / 9,25 / 9,22 / 9,19 %. Sur
  les pièces des quatre rafales (`stabilite_4_rafales.csv`), l'écart-type d'un état à l'autre
  va de 0,15 à 0,19 point (0,66 sur F-r4, qui perd 1,2 point entre ses deux moitiés), et le
  rapport gauche / reste est stable dans chaque rafale (F-r1 2,4–3,0 ; F-r2 5,8–6,5 ;
  F-r3 1,8–2,8 ; F-r4 3,5–4,8).
- Par rangée de zones : l'excès existe sur toutes les rangées (F-r3 : gauche 5,5 / 7,1 / 7,9 /
  10,8 / 14,9 % contre 3,5 / 2,3 / 4,3 / 5,0 / 3,3 % pour le reste). L'obturateur déroulant lit
  des rangées, il ne fait pas de colonnes.

### H6, logiciel VORQALUX : **ÉCARTÉE**

Erreur dure de l'état par colonne de cellules (`colonnes.csv`) : 87 ‰ en colonne 0 (sa voisine
de gauche est le fond uniforme), puis un plateau de 120 à 124 ‰ jusqu'à la colonne ≈ 40. Le
profil descend ensuite doucement (115 ‰ à la colonne 64, 74 ‰ à 120, 56 ‰ à 150). La plus grande
marche entre colonnes voisines (1 à 200) vaut 3,3 ‰. Aucune marche aux limites des tuiles de
l'égaliseur (48 cellules) ni du recalage (96 cellules) ; la relecture n'a trouvé ni périodicité
aux pas des tuiles (autocorrélation du résidu par colonne de −0,06 à 0,04 aux décalages 24, 48
et 96) ni alternance pair / impair (88,3 / 88,5 ‰). Cette hypothèse ne couvre que le logiciel
VORQALUX, pas le traitement d'image du téléphone (H7).

### H7, traitement d'image du téléphone, stabilisation optique : **NON TESTÉE**

Le récepteur reçoit un flux YUV 4K (luma 3840 × 2160, `meta.json`), pas le RAW du capteur : il
passe par la chaîne du téléphone (correction de distorsion, débruitage et renforcement de
netteté, réduction depuis le capteur de 50 Mpx, stabilisation optique éventuelle). Cette chaîne
peut produire un flou anisotrope qui varie dans le champ, et elle diffère entre le mode 1080p
des captures de cadrage et le mode 4K de FF1. Rien dans les pièces ne dit si la stabilisation
optique ou la correction de distorsion étaient actives. Test proposé au § 5.

### Les trois autres rafales (pièces seulement)

L'effet est présent aux quatre cadrages (0,946 à 1,031) et aux deux tenues ; il est stable dans
chaque rafale (H5). Il n'a pas la même ampleur : colonne de gauche 13,3 / 11,0 / 9,2 / 10,7 %
(F-r1 à F-r4). La zone zx = 1, rangées 2 et 3, est élevée sur les quatre rafales (F-r1 112 ‰,
F-r2 48 ‰, F-r4 74 ‰). La zone de la tache de droite (zx = 6, rangées 2 et 3) est en excès sur
F-r4 aussi (33 et 39 ‰ contre 4 à 13 ‰ dans les zones voisines), pas sur F-r1 ni F-r2 (CALCUL sur
`zones.csv` de la séance B). Pour ces rafales, rien n'est mesuré sur le brut (pas de brut local).

## 3. Gains chiffrés (REJEU, F-r3 entière, 621 états, rejeu en coset)

Blocs perdus (% des blocs affichés ; entre parenthèses perdus / blocs), et GMI (code 3, une
cellule sur quatre) :

| Variante | code 3 | code 4 | code 5 | code 6 | GMI |
|---|---|---|---|---|---|
| produit (a-hist64x2-w8) | 0 | 0,627 (257 / 40 986) | 7,450 (2 822 / 37 881) | 16,712 (5 708 / 34 155) | 0,866 |
| aveugle 8 × 1 | 0 | 0,061 (25) | 3,683 (1 395) | 9,715 (3 318) | 0,877 |
| aveugle 8 × 5 | 0 | 0 | 1,748 (662) | 6,857 (2 342) | 0,879 |
| aveugle 16 × 5 | 0 | 0,002 (1) | 1,571 (595) | 6,795 (2 321) | 0,873 |
| aveugle 8 × 5, fenêtre 16 | 0 | 0 | 1,811 (686) | 6,664 (2 276) | 0,883 |
| oracle 2 × 2 | 0 | 0,088 (36) | 4,731 (1 792) | 14,753 (5 039) | 0,869 |
| oracle 8 × 1 (ajoutée après relecture) | 0 | 0 | 0,869 (329) | 7,006 (2 393) | 0,882 |
| oracle 8 × 5 (borne haute de l'étalonnage) | 0 | 0 | 0 | 1,455 (497) | 0,891 |
| égaliseur à voisinage aveugle, zx 0 et 1 seulement + produit (ajoutée) | 0 | 0,002 (1) | 0,697 (264) | 4,380 (1 496) | 0,908 |
| égaliseur à voisinage aveugle, zx 0 et 1 seulement + aveugle 8 × 5 (ajoutée) | 0 | 0 | 0,005 (2) | 0,714 (244) | 0,914 |
| égaliseur à voisinage aveugle (global) + produit | 0 | 0 | 0,003 (1) | 0,360 (123) | 0,944 |
| **égaliseur à voisinage aveugle (global) + aveugle 8 × 5** | 0 | 0 | 0 | **0,003 (1, mot faux)** | 0,942 |
| égaliseur à voisinage oracle + oracle 8 × 5 (borne haute) | 0 | 0 | 0 | 0 | 0,953 |
| recalage oracle + produit | 0 | 0,005 (2) | 0,106 (40) | 1,645 (562) | 0,915 |
| recalage oracle + aveugle 8 × 5 | 0 | 0 | 0 | 0,114 (39) | 0,918 |

Erreur de signe des LLR (≈ erreur dure après correction), par colonne de zones, en % :

| Variante | zx 0 | zx 1 | zx 2 | zx 3 | zx 4 | zx 5 | zx 6 | zx 7 | ensemble |
|---|---|---|---|---|---|---|---|---|---|
| produit | 8,67 | 4,99 | 1,26 | 1,46 | 1,15 | 2,37 | 6,78 | 0,76 | 3,43 |
| égaliseur à voisinage aveugle, zx 0 et 1 seulement + produit | 3,17 | 1,09 | 1,32 | 1,51 | 1,15 | 2,37 | 6,78 | 0,76 | 2,27 |
| égaliseur à voisinage aveugle (global) + produit | 3,12 | 1,07 | 0,08 | 0,34 | 0,23 | 0,91 | 5,16 | 0,03 | 1,37 |
| recalage oracle + produit | 8,53 | 3,03 | 1,09 | 0,52 | 0,51 | 1,11 | 1,56 | 0,72 | 2,13 |

(Sur toute la ligne « produit », le signe d'un LLR nul compte pour une demi-erreur ; l'erreur de
signe vaut donc un peu moins que l'erreur dure au seuil 0,5, 4,40 %.)

**Dispersion d'une tranche à l'autre** (`variantes_tranches.csv` : la rafale coupée en 8 tranches
de 77 ou 78 états consécutifs ; blocs perdus en %, médiane [min ; max] des 8 tranches) :

| Variante | code 5 | code 6 |
|---|---|---|
| produit | 7,18 [5,11 ; 13,07] | 17,18 [9,39 ; 24,29] |
| aveugle 8 × 5 | 1,57 [0,11 ; 3,90] | 6,59 [4,70 ; 12,33] |
| égaliseur aveugle zx 0 et 1 + produit | 0,39 [0,02 ; 2,53] | 4,21 [2,05 ; 7,65] |
| égaliseur aveugle zx 0 et 1 + aveugle 8 × 5 | 0 [0 ; 0,02] | 0,33 [0 ; 2,46] |
| égaliseur aveugle global + produit | 0 [0 ; 0,02] | 0,02 [0 ; 1,42] |
| égaliseur aveugle global + aveugle 8 × 5 | 0 [0 ; 0] | 0 [0 ; 0,02] |
| oracle 8 × 5 | 0 [0 ; 0] | 1,34 [0,16 ; 4,09] |

Les tranches 4 à 6 (au milieu de la rafale) sont les plus difficiles sous toutes les variantes.
Le relecteur a retrouvé indépendamment, sur les images 600 à 720 (80 états), 1,36 % au code 6
pour « égaliseur global + produit » et 0 pour « égaliseur global + 8 × 5 ».

Lecture :
- **Borne haute** : la combinaison des corrections oracles annule toutes les pertes jusqu'au
  code 6.
- **Estimation réaliste** (aveugle, causale, seulement ce que le produit connaît) :
  l'égaliseur à voisinage GLOBAL plus l'étalonnage 8 × 5 ne perdent plus qu'un bloc sur 34 155 au
  code 6, et ce bloc est un mot faux, écarté par le CRC du produit. Aucune marge n'est
  chiffrée (en itérations ou en GMI au seuil) : seule la dispersion par tranche l'est, et la
  pire tranche reste à 0,02 % au code 6.
- **Part du bord gauche** : l'égaliseur limité aux colonnes zx 0 et 1 fait l'essentiel du gain
  au code 5 (avec l'étalonnage du produit : 7,45 → 0,70 % ; avec 8 × 5 : 1,75 → 0,005 %) et une
  grande part au code 6 (16,7 → 4,4 % ; avec 8 × 5 : 6,9 → 0,71 %) ; l'appliquer à tout l'écran
  apporte le reste (code 6 → 0,36 % et 0,003 %). Le gain publié est donc celui d'un ÉGALISEUR
  GLOBAL, dont le bord gauche est la plus grosse part, pas d'une « correction du bord gauche ».
- Le dernier poste visible est la tache de droite (5,2 % d'erreur de signe restante en zx = 6
  avec l'égaliseur), que seul le décalage oracle réduit.
- **Débits** (CALCUL) : la table NET de la séance B (ε = 10 %), mise à la cadence de F-r3 (20
  états/s, même nombre de blocs par état), donne ≈ 1 932 Kio/s au code 5 et ≈ 1 991 Kio/s au
  code 6, contre 1 601 au code 3 affiché. Ce sont des prédictions du rejeu pour des codes non
  affichés : jamais vérifiées en filmant ces codes (même réserve que la séance B, § 5).
- Le recalage ORACLE n'est pas réalisable tel quel : il choisit le décalage avec les bits
  affichés. Un recalage aveugle amélioré n'est pas fait ici (NOT RUN).

## 4. Modification proposée au produit (non faite ; `crates/fast/src` non modifié par cette piste)

1. **Égaliseur à voisinage par zone (global)**, dans `Ff1StateDecoder::prepare`
   (`crates/fast/src/ff1/decode.rs`, avant `calibrate_with_known_at`, l. 455–483 à `11b7884`) :
   - sur l'état combiné, calculer pour chaque cellule (données et pilotes)
     `[s, s_g + s_d, s_h + s_b]` (voisine absente : 0,5) ;
   - accumuler les moindres carrés 4 × 4 par zone 8 × 5 sur les pilotes et le bourrage connu ;
   - garder une fenêtre de 8 états, remise à zéro à chaque époque comme l'étalonnage ;
   - résoudre par zone (identité si moins de 200 cellules) ;
   - remplacer `s` par `b̂`.

   Pour que PC et téléphone donnent les mêmes LLR (D3), il faut des sommes dans un ordre fixe
   (pas de réduction parallèle) et seulement + − × ÷ en `f64`, sans libm. Une version à voisines
   gauche et droite séparées (5 coefficients) traiterait aussi l'asymétrie de la tache de droite :
   non essayée (NOT RUN).
2. **Étalonnage par zones 8 × 5** : `l1_pilot_config()` à `rx = 8, ry = 5` (au lieu de 2 × 2).
   Cela change un paramètre figé par le lot L1 (D3) : à décider par ADR. Gain seul : code 5
   7,45 → 1,75 %, code 6 16,7 → 6,9 %. Avec l'égaliseur : code 6 0,36 → 0,003 %.
3. **Recalage** : examiner pourquoi `register` (`crates/fast/src/front.rs`) laisse des décalages
   de 0,5 à 1 pixel écran au centre de F-r3, en tenant compte du flou asymétrique (§ 2, H2). Le
   levier est démontré en ORACLE seulement.

Coût (CALCUL de l'ordre de grandeur des opérations seulement ; durée **NOT RUN**) :
- égaliseur : environ 1,1 M cellules × (4 lectures de voisines + ≈ 8 opérations) pour les
  caractéristiques et l'application, plus ≈ 24 000 cellules connues × 20 multiplications-additions
  pour l'ajustement, soit ≈ 13 M opérations par état et ≈ 9 M par image (1,5 image par état en
  tenue 6). Aucune durée n'est mesurée, ni sur PC ni sur l'appareil (la durée totale des passes
  de l'outil, qui rejoue 15 variantes et 4 codes, ne dit rien du coût dans le produit) ;
- étalonnage 8 × 5 : 80 tables de 64 cases au lieu de 8 par état ; mémoire de fenêtre ≈ 655 Kio
  au lieu de ≈ 65 Kio (CALCUL) ; durée NOT RUN ;
- le budget de l'étage d'étalonnage (18,7 à 19,8 ms par état sur PC, lot L8a) augmenterait ; à
  mesurer par le banc du lot L8.

## 5. Séance : tests qui départagent la cause physique

La correction logicielle (§ 4) ne dépend pas de la cause physique et suffit, au rejeu de F-r3, à
rendre le bord gauche inoffensif. Les tests ci-dessous servent à établir la cause. **La consigne
« téléphone parallèle à l'écran » de la première version est retirée comme mesure corrective** :
l'inclinaison mesurée n'explique pas la carte du flou (§ 2, test à distance égale) ; un cadrage
parallèle reste une simple hygiène de pose, sans effet attendu sur le bord gauche. Le critère
chiffré 0,99–1,01 et le critère de succès « diaphonie zx 0 < 0,2 après réglage » sont retirés
(aucun fondement mesuré).

- **Mire à bords inclinés en 4K dans le mode de FF1** (même mode de capture, même cadrage) : des
  bords inclinés horizontaux et verticaux sur tout le champ donnent la réponse optique dans les
  deux directions en chaque point, hors de tout codage ; carte à comparer à celle des
  diaphonies (§ 2).
- **Stabilisation optique et correction de distorsion coupées**, mise au point fixe (valeur
  relevée), si l'application caméra le permet : si la carte du flou change, la chaîne du
  téléphone (H7) est en cause.
- **Rotation de 180° du téléphone, écran RECENTRÉ dans l'image** (le module caméra n'est pas au
  centre du téléphone : sans recentrage, la rotation déplace aussi la pose) : si le flou reste
  au même endroit de l'ÉCRAN, il tient à l'écran ou à la pose ; s'il suit le CAPTEUR (passe en
  haut à droite de l'écran), il tient à l'objectif ou à la chaîne du téléphone.
- Relever pour chaque rafale la mise au point (`focus_distance`, déjà dans `frames.jsonl`) et,
  si possible, l'état de la stabilisation optique et de la correction de distorsion.
- Le store n'est pas en cause (H3 écartée en 4K) ; le fermer ne coûte rien.

## 6. Validation

- `cargo test --release --offline` de `ff1-labreplay` (cible `.target/ff1-labreplay`) contre
  l'arbre courant du lot L8b (2026-12-05, 1 h 01) : **8 réussis, 0 échec** (2 unitaires, 5 de
  `ff1_run`, 1 de `tests/ff1_edge.rs`). `cargo clippy` : 7 avertissements de style (5 dans
  `ff1edge.rs`, déjà relevés à la première version, 2 dans `ff1.rs` d'avant le lot), aucune
  erreur ; `labreplay` est hors de l'espace de travail et de sa règle `-D warnings`. Le test `ff1_edge` (SIMULATION) filme une
  rafale du vrai émetteur hors écran (1280 × 800, M = 8, code 1) avec une caméra identité, en
  dégradant le huitième gauche de la zone de données (noir à 40, gain 0,75, flou horizontal
  [1 2 1]/4). L'outil retrouve :
  - une reproduction exacte du produit ;
  - noir 40 ± 4 et diaphonie horizontale 0,167 ± 0,03 dans la seule colonne de gauche,
    |diaphonie| < 0,01 ailleurs ; diaphonies gauche et droite séparées égales (flou symétrique) à
    0,04 près, < 0,01 ailleurs (ajouté après relecture) ;
  - un décalage optimal nul au centre ;
  - 0 bloc perdu sous chaque variante, dont `isi-aveugle-gauche+produit` ; pertes par tranche
    qui recomposent le total (ajouté).
- Passe corrigée de `ff1-edge` sur F-r3 entière (REJEU, arbre courant, 15 variantes) : toutes
  les pièces communes avec la première passe sont IDENTIQUES octet pour octet (`bords*.csv`,
  `colonnes.csv`, `decalages.csv`, `echelles.csv`, `regroupements.csv`, `temps.csv`) ou sur
  toutes leurs lignes et colonnes communes (`zones_fines.csv`, `variantes.csv`,
  `variantes_zones.csv`) ; reproduction du produit : 0 valeur souple différente sur
  837 388 650.
- Contrôles de cohérence sur F-r3 (REJEU) : reproduction exacte (§ 1) ; pertes de référence
  identiques à `ff1-run` ; erreur de la colonne de gauche 9,24 %, comme dans la séance B.
- Fins de ligne : `stabilite_4_rafales.csv` et `F-r3/tableaux.md` étaient en CRLF (sortie
  standard de Python sous Windows) : `pieces.py` et `tableau.py` écrivent désormais en LF, les
  deux pièces ont été régénérées (contenu identique hors fins de ligne).

## 7. Limites et NOT RUN

- **Une seule rafale avec brut** (F-r3), filmée HORS de la cible de cadrage (0,964). Les gains
  du § 3 ne sont établis que pour elle. F-r1, F-r2 et F-r4 n'ont pas de brut local : leurs
  gains sont NOT RUN (pièces seulement : l'effet existe, stable, à des ampleurs différentes).
- **Pas de jeu de validation indépendant** : l'outil, la taille des zones (8 × 5) et la fenêtre
  (8) de l'égaliseur ont été choisis sur F-r3 et évalués sur F-r3, même sans balayage sur le
  résultat. Les variantes aveugles sont causales et n'utilisent que des cellules connues du
  récepteur. Passes exploratoires sur F-r3, absentes des tableaux de la première version :
  `r3_c300` (images 300 à 420, 80 états, avec `oracle:8x1` : 6,11 % de blocs perdus au code 6
  sur cette tranche ; `oracle:8x1` est maintenant rejouée sur la rafale entière, § 3) et `r3_sub`
  (une image sur 15 : 100 % de blocs perdus sous toutes les variantes, sortie jugée fautive,
  états réduits à une observation hors du rythme de l'émetteur, et non exploitée ; cause non
  analysée). Aucune autre passe.
- **Codes non affichés** : les pertes aux codes 4 à 6 sont des prédictions du rejeu en coset,
  avec la convention de `ff1-run` (les cellules de queue du code X sont traitées en bourrage
  connu). Elles n'ont jamais été confrontées à un transfert de ces codes dans ces conditions.
- **Origine physique du flou non établie** (§ 2, H1 et H7). Les captures de cadrage 1080p sont
  non concluantes (autre mode, autre échelle, autre mise au point, voile à droite).
- **Recalage** : gains de la seule version ORACLE ; un recalage aveugle amélioré est NOT RUN.
  L'égaliseur à voisinage et le recalage n'ont pas été combinés ; un égaliseur à voisines
  séparées (asymétrie) n'a pas été essayé.
- Coût de l'égaliseur et de l'étalonnage 8 × 5 : **NOT RUN** sur le téléphone comme sur PC
  (ordre de grandeur des opérations seulement).
- La régression brute est linéaire en valeurs gamma du capteur et ne voit que la première
  couronne de voisines. Les « noir » et « blanc » ne sont pas des niveaux absolus.
- Protocole de politesse (première passe) : vers 19 h 36, une compilation (≈ 16 s) et l'analyse
  des captures de cadrage (≈ 1 min, 8 fils) ont été lancées alors que le drapeau
  `MESURE_EN_COURS_A` de l'autre agent était présent ; ce calcul a pu perturber sa mesure. Les
  passes de la correction ont attendu l'absence de `MESURE_EN_COURS_B` et posé
  `CALCUL_LOURD_A`.

## 8. Suites

1. Décider par ADR l'égaliseur à voisinage aveugle (global) et l'étalonnage 8 × 5 (§ 4). Les
   réaliser dans le produit, puis rejouer les quatre rafales sur la machine de calcul (seule F-r3
   est locale), avec la dispersion par tranche, et mesurer le coût sur l'appareil (banc L8).
2. Comprendre les décalages résiduels du recalage du produit au centre de F-r3, en tenant compte
   de l'asymétrie du flou, et en faire une version aveugle (pilotes).
3. En séance : tests du § 5 (mire à bords inclinés en 4K, stabilisation et correction de
   distorsion coupées, rotation de 180° recentrée), puis une rafale aux codes 5 et 6 pour
   vérifier les prédictions du § 3 avec la correction.

## 9. Corrections après relecture (lot L8b)

Constats du relecteur et suite donnée (le relecteur a rejoué l'outil sur les images 600 à 720,
mesuré l'autocorrélation brute de son côté et recalculé les agrégats ; ses pièces restent hors
dépôt) :

| Constat | Suite |
|---|---|
| Consigne « téléphone parallèle à l'écran » contredite par les pièces (à distance égale, diaphonie de 0,12 à 0,60 ; corrélation de rang 0,17) | **Corrigé** : vérifié (mêmes chiffres, `verif_b.py`) ; consigne et critères 0,99–1,01 et « < 0,2 » retirés ; écrit que l'inclinaison n'explique pas la carte du flou (§ 0, § 2, § 5). |
| Partage « flou à gauche, recalage à droite » non établi ; asymétrie invisible au modèle h·(b_g + b_d) ; excès de la même zone sur F-r4 | **Corrigé** : autocorrélation brute refaite (`autocorr_brut.py`, mêmes résultats que le relecteur) ; régression à voisines séparées ajoutée à l'outil (`diaphonie_gauche`, `diaphonie_droite`) ; tache requalifiée (§ 0, H2) ; excès de F-r4 vérifié et signalé. |
| « Diaphonie verticale la même partout » faux à 8 × 5 | **Corrigé** : cartes 8 × 5 horizontale et verticale publiées (`cartes_8x5.csv`) et autocorrélation brute ; « flou anisotrope variable dans le champ » ; l'excès du haut au centre n'est plus attribué au seul recalage. |
| Captures 1080p non concluantes ; « ne tient pas à un côté fixe de l'écran » prématuré ; voile à droite en 1080p ; mise au point sans pièce | **Corrigé** : argument rétrogradé, phrase retirée, voile signalé (H3), pièce `cadrage/mise_au_point.csv` ajoutée (champ `focus_distance` des `frames.jsonl`). |
| Bords des règles cités comme confirmation indépendante | **Corrigé** : « cohérent à gauche, incohérent à droite et en haut à droite » (corrélations de rang 0,70 / −0,10 / 0,43 vérifiées). |
| Mot faux non signalé ; pas de dispersion ; gain non propre au bord gauche | **Corrigé** : mot faux signalé ; dispersion par tranche (`variantes_tranches.csv`) ; variante limitée aux colonnes zx 0 et 1 ajoutée et rejouée ; gain intitulé « égaliseur global ». Marge en itérations ou en GMI au seuil : non faite. |
| H6 ne couvre pas le traitement d'image du téléphone | **Corrigé** : H6 restreinte au logiciel VORQALUX ; H7 (traitement d'image, stabilisation optique) ajoutée, NON TESTÉE, test proposé (§ 5). |
| Deux pièces nouvelles en CRLF | **Corrigé** (§ 6). |
| Passes exploratoires non mentionnées ; « quelques millisecondes » non mesuré | **Corrigé** : `r3_c300` et `r3_sub` mentionnées, `oracle:8x1` rejouée sur toute la rafale et publiée (§ 3, § 7) ; coût réécrit en NOT RUN (§ 4). |

## 10. Validation sur les quatre rafales de la séance B (orchestrateur, 2026-12-05)

La limite principale du § 0 (« une seule rafale, qui a aussi servi à mettre l'outil au point »)
est levée en partie : l'outil `ff1-labreplay ff1-edge` de ce lot (arbre du commit `ac188e0`, sans
aucun réglage nouveau) a été rejoué sur les quatre bruts de la séance B, sur la machine de calcul
(Linux, 8 fils), avec les 15 variantes du § 3. F-r1, F-r2 et F-r4 n'avaient servi à aucune mise au
point. **REJEU en coset, pas un transfert** ; les codes 4 à 6 n'ont été affichés que sur F-r4
(code 5). Pièces : `research/reports/data/ff1_bord_gauche/quatre_rafales/` (`F-rN/summary.txt` et
CSV, `F-rN.log`, `rejeu4.sh`, `tableau.py` qui régénère `tableau.md`).

Contrôles : sur F-r3, tous les comptes de blocs et toutes les GMI de la machine de calcul sont
identiques à ceux du PC (§ 3) ; sur les quatre rafales, la reproduction de l'échantillonnage et de
l'égalisation du produit est exacte (0 cellule différente) et le rejeu du code affiché redonne les
pertes du produit (F-r4, code 5 : 4,150 %, comme la séance).

Blocs perdus (perdus / blocs) :

| Code | Correction | F-r1 (tenue 8, 0,946) | F-r2 (tenue 8, 1,030) | F-r3 (tenue 6, 0,964) | F-r4 (tenue 6, 1,031) |
|---|---|---|---|---|---|
| 4 (3/4) | produit actuel | 1 164 / 30 756 (3,785 %) | 0 / 30 756 | 257 / 40 986 (0,627 %) | 5 / 40 986 (0,012 %) |
| 4 | étalonnage aveugle 8 × 5 | 5 (0,016 %) | 0 | 0 | 0 |
| 4 | égaliseur aveugle + étalonnage du produit | 0 | 0 | 0 | 0 |
| 5 (4/5) | produit actuel | 27 438 / 28 426 (96,524 %) | 0 / 28 426 | 2 822 / 37 881 (7,450 %) | 1 572 / 37 881 (4,150 %) |
| 5 | étalonnage aveugle 8 × 5 | 8 498 (29,895 %) | 0 | 662 (1,748 %) | 1 097 (2,896 %) |
| 5 | égaliseur aveugle + étalonnage du produit | **0** | **0** | **1 (0,003 %)** | **0** |
| 5 | égaliseur aveugle + étalonnage 8 × 5 | 0 | 0 | 0 | 0 |
| 6 (5/6) | produit actuel | 25 630 / 25 630 (100 %) | 1 / 25 630 (0,004 %) | 5 708 / 34 155 (16,712 %) | 3 187 / 34 155 (9,331 %) |
| 6 | étalonnage aveugle 8 × 5 | 25 630 (100 %) | 0 | 2 342 (6,857 %) | 2 219 (6,497 %) |
| 6 | égaliseur aveugle + étalonnage du produit | **0** | **0** | **123 (0,360 %)** | **79 (0,231 %)** |
| 6 | égaliseur aveugle + étalonnage 8 × 5 | 0 | 0 | 1 (0,003 %) | 79 (0,231 %) |
| 6 | borne haute (égaliseur et étalonnage oracles) | 0 | 0 | 0 | 53 (0,155 %) |

Information par cellule (GMI, bit par cellule) :

| Correction | F-r1 | F-r2 | F-r3 | F-r4 |
|---|---|---|---|---|
| produit actuel | 0,8143 | 0,9114 | 0,8662 | 0,8952 |
| étalonnage aveugle 8 × 5 | 0,8289 | 0,9185 | 0,8791 | 0,9006 |
| égaliseur aveugle + étalonnage du produit | 0,9503 | 0,9812 | 0,9441 | 0,9702 |
| égaliseur aveugle + étalonnage 8 × 5 | 0,9481 | 0,9766 | 0,9423 | 0,9642 |
| borne haute (oracles) | 0,9557 | 0,9825 | 0,9533 | 0,9728 |

Lecture :

- **Le gain de l'égaliseur à voisinage aveugle se retrouve sur les trois rafales qui n'ont pas
  servi à le régler**, et il est le plus grand sur la rafale la plus mal cadrée : sur F-r1
  (cadrage 0,946, la plus floue), le produit actuel perd 96,5 % des blocs au code 5 et tout au
  code 6, l'égaliseur n'en perd aucun aux codes 4, 5 et 6. L'information par cellule monte de
  0,07 à 0,14 bit selon la rafale (×1,077 sur F-r2, ×1,090 sur F-r3, ×1,084 sur F-r4, ×1,167 sur
  F-r1).
- **C'est l'égaliseur qui porte le gain, pas l'étalonnage par zones fines.** L'étalonnage 8 × 5
  seul laisse 30 % de pertes au code 5 sur F-r1 et 2,9 % sur F-r4 ; ajouté à l'égaliseur, il ne
  change rien sur F-r1, F-r2 et F-r4, et n'apporte que sur F-r3 au code 6 (123 → 1 bloc). La
  phrase du § 0 « égaliseur global + 8 × 5 » comme meilleure variante ne vaut donc que pour F-r3 :
  pour le produit, l'égaliseur seul suffit, l'étalonnage 8 × 5 est secondaire.
- Avec l'égaliseur, le code 5 passe sur les quatre rafales (au plus 1 bloc perdu sur 37 881) ;
  le code 6 laisse 0,23 à 0,36 % de pertes à 20 états/s (F-r3, F-r4), que la marge du code fontaine
  couvre, et aucune à 15 états/s (F-r1, F-r2).
- Reste vrai : ce sont des rejeux en coset sur des rafales affichées aux codes 1, 3 et 5 ; les
  codes 4 et 6 n'ont jamais été affichés ; l'égaliseur n'existe que dans l'outil de labo ; son
  coût de calcul n'est pas mesuré, et le téléphone n'a qu'une marge de 1,25 à 1,5 sur la chaîne
  actuelle (`research/reports/FF1_L8_banc_S24.md`).
