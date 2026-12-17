# VORQALUX Optical Lab : modulations Haar P0 / P1, décodeur, multirésolution, comparaison équitable

Ce document décrit les modulations Haar branchées dans le labo (`haar_p0`, `haar_p1`), leur
décodeur, les métriques par étage, l'outil de rejeu multirésolution, les règles d'équité de la
comparaison P1 / binaire dense / PAM, le témoin multirésolution non ondelette `binary_mix` (binaire
à cellules de tailles mixtes, §1.5) et sa règle d'équité (§6.1), les campagnes prêtes pour le
matériel et des comparaisons obtenues **en simulation**.

> État au 2026-12-02 (après relecture) : **aucune mesure physique** n'a été faite avec ces
> modulations. Tous les chiffres du §8 viennent de `vqlab simulate` (canal `vq-sim`, luminance
> seule) ou de rejeux dégradés de ces simulations : ils valident la chaîne, ils ne disent rien du
> matériel réel. Le labo doit pouvoir montrer que les ondelettes perdent ; en simulation, au
> meilleur point mesuré de chaque famille, elles perdent en information pour quatre récepteurs
> sur six, gagnent pour un et font jeu égal pour le dernier, et occupent plusieurs points de la
> frontière multi-récepteurs en `utile_final` sans témoin non ondelette pour les départager
> (§8.6). Ce témoin existe désormais (`binary_mix`, §1.5), avec une règle d'équité écrite avant
> tout résultat (§6.1) ; sa première confrontation, **en simulation** (cinq résolutions de
> capteur simulées directement), est au §8.7 : « non tranché » pour P1 D2 2 px et P1 D3 1 px
> (P1 devant à ÷1, ÷1,5 et ÷2, témoins devant à ÷3), y compris à excursion appariée
> (amendement 2), « le multiplexage suffit » pour P1 D3 « fins ». Règle amendée après relecture
> adverse (intervalles par grappes d'états, rejeux hors verdict, points manquants, ordre inverse).
> Seconde relecture (2026-12-03) : ces intervalles de Kish retombaient sur ceux des blocs ;
> l'amendement 3 impose l'intervalle conservateur par états, chiffre la puissance qu'il exige et
> crée une campagne dédiée à répéter ; l'amendement 4 ajoute un verdict à codes souples au
> meilleur code par classe ; répétition en SIMULATION au §8.8. Troisième relecture : l'amendement 5
> exige un point direct à chaque résolution, refuse une domination démentie par les valeurs,
> applique la règle de saturation, fixe la puissance à 80 % et donne aux répétitions des données
> distinctes ; §8.8 refait en conséquence : aucun verdict n'est tranché, en RS dur comme en codes
> souples.

Code : `research/lab/crates/vq-lab-core/src/haar.rs` (modulations et décodeur), `mixed.rs` (témoin
`binary_mix`), `coded.rs` (plages codées séparément), `multires.rs` (rejeu réduit), `analyze.rs`
(métriques par étage), `output.rs` (`stages.csv`), `apps/vqlab` (`downscale`, `multires`). Tests :
`haar::tests`, `mixed::tests`, `coded::tests`, `multires::tests`, `tests/haar.rs`,
`tests/mixed.rs`.

## 1. Modulations disponibles (même interface, même front-end)

| Nom (`modulation`) | Symboles | Granule | Remarque |
|---|---|---|---|
| `binary` | 1 bit par cellule | 1 | binaire dense (PAM-2) |
| `pam` | log2 L bits par cellule et canal | 1 | PAM-L en code de Gray |
| `haar_p0` | 1 bit par cellule : B + H, V, D par macro-cellule 2 × 2 | 2 | P0 (DOSSIER §4.2) transposé, densité = `cell_px` |
| `haar_p1` | 1 bit par cellule : pyramide de profondeur `D` | `2^D` | P1 récursif ; `D = 2` par défaut = P1-Turbo (§4.5) |
| `haar_p0_s0`, `haar_p1_s0` … `haar_p1_s3` | décodeurs seulement | - | même modulation décodée jusqu'à l'étage K (§3.4) |
| `binary_mix` | 1 bit par cellule de sa classe : binaire à cellules de 2 à 5 tailles entrelacées | plus grande cellule | témoin multirésolution NON ondelette (§1.5) |
| `binary_mix_s0` … `binary_mix_s3` | décodeurs seulement | - | même modulation, seules les `K + 1` classes les plus grossières décodées |
| `binary_mix_dd` | décodeur seulement | - | même modulation, seuil de chaque classe adapté aux données (pendant de `binary_dd`, §6.1 « Seuil ») |

Toutes sont enregistrées par `ModulationRegistry::default()` (donc disponibles pour l'émetteur,
`simulate` et `analyze`). Le front-end (marqueurs, en-têtes, règles temporelles, recalage fin,
échantillonnage au centre des cellules), le treillis de pilotes, l'égalisation, le mode codé et
toutes les métriques sont **exactement** ceux du binaire et du PAM.

### 1.1 Paramètres Haar (`params` de la condition)

```json
{"depth": 3, "b_levels": [0.30, 0.70], "amplitudes": [0.055, 0.025, 0.0125]}
```

- `depth` : `haar_p0` impose 1 ; `haar_p1` accepte 1 à 4 (défaut 2).
- `b_levels` : luminances **linéaires** de B pour les bits 0 et 1 (défaut 0,30 / 0,70).
- `amplitudes` : amplitude linéaire de chaque étage, du plus grossier au plus fin (défauts
  0,055 ; 0,025 ; 0,0125 ; 0,006 : les deux premiers sont ceux de P0 et P1-Turbo).
- Contrainte vérifiée : `b0 − 3 Σa ≥ 0` et `b1 + 3 Σa ≤ 1` (aucun écrêtage, quelle que soit la
  combinaison de bits).
- Résolution 8 bits vérifiée au contrôle de campagne (`HaarParams::check_quantization`) :
  aller-retour sans bruit synthèse → codes sRGB 8 bits → luminance → analyse, exhaustif pour
  `D ≤ 2`, sur 4 096 macro-cellules au-delà ; exige 0 erreur et `|coefficient| ≥ ½ pas de code
  linéaire local`. Des amplitudes plus petites que la résolution 8 bits (relecture : P0 à
  `a = 0,0008`, D2 à `a2 = 0,0005`) sont refusées « non résolu en 8 bits » au lieu de produire
  des erreurs intrinsèques comptées comme des pertes du canal.
- Champs inconnus refusés. Canal `luma` seulement. **Au moins 4 niveaux de pilotes**
  (`levels`), 8 recommandés avec `"level_space": "linear"` : le décodeur linéarise par les
  pilotes (§3.1).

### 1.2 Synthèse

Une macro-cellule de profondeur `D` couvre `g × g` cellules (`g = 2^D`). Luminance linéaire de la
cellule `(i, j)` : `L = B + Σ_s a_s (σh H_s + σv V_s + σh σv D_s)`, où à l'étage `s` (1 = le plus
grossier) le nœud `(i >> (D−s+1), j >> (D−s+1))` est partagé en quatre quadrants, `σh = +1` à
gauche, `−1` à droite, `σv = +1` en haut, `−1` en bas, et `H_s, V_s, D_s = ±1` (bit 1 → +1). C'est
la synthèse `p00 = B + h + v + d`, `p01 = B − h + v − d`, `p10 = B + h − v − d`, `p11 = B − h − v
+ d` de `vq_phy::haar` appliquée récursivement : chaque bloc conserve la moyenne de son parent, et
un capteur qui intègre un bloc de l'étage `s` ne voit aucun détail plus fin. La luminance est
convertie une seule fois en code sRGB (`linear_to_code`, table de `2·4^D` entrées).

Vérification : avec les valeurs par défaut, la profondeur 1 reproduit `vq_phy::haar::p0_cell` et
la profondeur 2 reproduit `p0_cell` + `p1_children` **exactement**, sur les 16 états P0 et sur les
65 536 combinaisons d'une macro-cellule P1 (test `haar::tests::matches_vq_phy_p0_and_p1`).

### 1.3 Ordre des symboles (« étage majeur »)

`M` macro-cellules de données (granules non pilotes, ligne-major). Symboles `[0, M)` : bits B ;
étage `s` : `[M·4^(s−1), M·4^s)`, rang `M·4^(s−1) + m·3·4^(s−1) + 3n + o` pour la macro `m`, le
nœud `n` (ligne-major dans l'étage) et l'orientation `o` (0 = H, 1 = V, 2 = D). Il y a exactement
`4^D` bits par macro-cellule de `4^D` cellules : **un bit par cellule, comme le binaire dense de
même `cell_px`** (même `brut_affiche`). En mode codé, les blocs RS sont donc rangés par étage : un
récepteur qui ne lit que les étages grossiers décode les blocs de ces étages (codage étagé).

### 1.4 Pilotes

Un pilote occupe un granule entier (`g × g` cellules) à un niveau uniforme tiré du flux 3
(FORMAT.md §5.1). Avec le même `pilot_spacing` P (en granules), la fraction de surface réservée aux
pilotes est `1/P²` pour toutes les modulations (en 3200 × 2000 : 70 000 pilotes d'une cellule pour
`bin-c1`, 1 100 pilotes de 64 cellules pour `p1d3-c1`, soit 1,56 % et 1,57 % de la zone).

Correction apportée au cœur (`analyze.rs`, `pilot_refs`) : le recalage aveugle prenait pour
référence la cellule `(g/2, g/2)` du pilote ; quand `g` est pair, le plateau de corrélation est
centré sur le granule et le recalage était biaisé d'une demi-cellule (constaté : 130 176 erreurs
sur `haar_p0` 1 px sans canal). Les références sont désormais les quatre cellules d'angle du
granule, en ordre « angle majeur » ; pour `g = 1` (binaire, PAM) rien ne change (tests de
non-régression `roundtrip.rs` inchangés et verts).

### 1.5 Témoin multirésolution non ondelette : `binary_mix`

Question : une émission Haar P1 sert-elle plusieurs résolutions de réception simultanées mieux
qu'un **simple multiplexage spatial** de cellules binaires de tailles différentes ? `binary_mix`
est ce multiplexage, derrière la même interface `DataModulation`, avec les mêmes pilotes, le même
front-end, la même égalisation, le même mode codé et les mêmes métriques par classe que Haar
(`research/lab/crates/vq-lab-core/src/mixed.rs`).

```json
{"modulation": "binary_mix", "cell_px": 1, "params": {"cells": [2, 4, 8], "shares": [0.3, 0.3, 0.4]}}
```

- `cells` : côté des cellules de chaque classe, en cellules de grille (`cell_px` px), strictement
  croissant, chacun divisant le plus grand `G` (≤ 16) ; 2 à 5 classes. Le granule de la grille,
  donc la taille et la position des pilotes, est la plus grande cellule : `binary_mix` à
  `cell_px = 1` et `G = 8` a **exactement** la grille de granules et les pilotes de `p1d2-c2` et de
  `p1d3-c1` (blocs uniformes de 8 × 8 px, 1 100 pilotes sur l'écran A).
- `shares` : part de la surface de données (granules non pilotes) de chaque classe, ≥ 0,001,
  somme 1 à 10⁻⁶ près. Binaire seulement (`levels` = 2), luma seulement. Champs inconnus,
  paramètres absents, tailles non croissantes ou ne divisant pas `G`, parts de somme ≠ 1 : refusés
  au contrôle de campagne ; une classe vide ou, en mode codé, une classe de moins d'un bloc sur
  l'écran visé : refusée à la création du rendu.
- **Affectation des granules** : clé `κ = frac(gx·α1 + gy·α2)` de la suite R2 de Roberts
  (`α1 = 1/ρ`, `α2 = 1/ρ²`, ρ = 1,3247… nombre plastique), en entiers 32 bits ; la classe est
  l'intervalle des parts cumulées qui contient κ. Les tailles forment des bandes obliques finement
  entrelacées, sans période alignée sur les rangées ni les colonnes : chaque taille couvre toute la
  zone et voit les mêmes conditions de champ (vignettage, netteté, obturateur déroulant). Parts
  réalisées sur l'écran A à 0,5 % près, et à 2 % près dans chaque quart de la zone et chaque
  dixième des rangées (test `mixed::tests::shares_are_respected_and_spread`).
- **Symboles** : classes rangées de la plus grande cellule à la plus petite (comme B, E1, E2… de
  Haar), granules en ordre ligne-major, cellules du granule en ordre ligne-major ; un bit par
  cellule de classe. Classes de `stages.csv` nommées par leur taille en pixels écran (`8px`,
  `4px`…).
- **Mode codé par classe** : chaque classe est une plage codée séparément
  (`DataModulation::coding_segments`, `coded.rs`) : `⌊bits de la classe / 2 040⌋` blocs
  RS(255,191) + CRC32C par classe et par état, **aucun bloc ne mélange deux tailles** ; le reste de
  chaque classe (< 1 bloc) porte des symboles pseudo-aléatoires non codés. Le binaire, le PAM et
  Haar gardent une plage unique (blocs contigus, plan identique octet pour octet, vecteurs dorés
  inchangés). Un récepteur qui ne lit que les classes grossières décode leurs blocs.
- **Démodulation** : valeur d'une cellule de côté `c` = moyenne des valeurs caméra des cellules de
  grille centrales (la centrale si `c` est impair, les 2 × 2 centrales si `c` est pair : à
  `cell_px = 1`, points à ± 0,5 px du centre, contraste réduit chiffré au §6.1,
  « Échantillonnage »), toutes observées, sinon symbole non observé
  (effacement) ; décision au centroïde des pilotes égalisés le plus proche, comme `binary` ; sortie
  souple `indice continu − ½` (amplitude nominale ½ : `gain` de `stages.csv` = transfert de
  contraste à l'échelle de la classe, relatif aux pilotes). `binary_mix_sK` ne décode que les
  `K + 1` classes les plus grossières, avec des décisions identiques au décodeur complet.
- Vérifications sans canal (TEST, pas de mesure) : aller-retour 0 erreur dans chaque classe pour
  cinq géométries (`mixed::tests::noiseless_roundtrip_every_class`), chaîne complète rendu →
  front-end → analyse, recalage aveugle et assisté (`tests/mixed.rs`), blocs par classe et
  décodeurs limités (exactement les blocs des classes gardées), rejeu réduit idéal ÷2 et ÷4 : classe
  de 8 px exacte, classe de 1 px perdue (SER 0,41 et 0,49).

Débit brut affiché par rapport à la variante P1 de même granule (un bit par cellule de grille pour
P1, un bit par cellule de classe pour le témoin) : 40 % de `p1d2-c2` pour `mix248-prop`, 14,3 %
pour `mix248-equi`, 30,8 % de `p1d3-c1` pour `mix1248-prop` (`vqlab validate` : 807,5, 288,2 et
2 484,0 Kio/s sur l'écran A à 15 états/s, contre 2 018,6 et 8 074,2). C'est la contrepartie
du multiplexage : chaque bit du témoin a toute l'excursion binaire, mais occupe seul sa surface ;
P1 superpose ses étages sur la même surface avec des amplitudes de détail faibles (0,055 à
0,0125 en luminance linéaire).

## 2. Démarrage rapide

```sh
vqlab validate campaigns/comparaison_p1_ecranA.json
vqlab analyze <jeu> --campaign campaigns/comparaison_p1_ecranA.json --out res/          # stages.csv
vqlab analyze <jeu> --campaign … --out res_s1/ --decoder 'p1d3-c1=haar_p1_s1'          # étages ≤ 1
vqlab downscale <jeu> --out jeu_x2/ --factor 2 [--sigma 0.8 --noise 1.0 --seed 1 --tone srgb]  # jeu réduit
vqlab multires <jeu> --campaign … --out mr/ [--factors 1,1.5,2,3,4 --sigma 0.8 --noise 1.0 --tone srgb|ramp|codes]
vqlab analyze <jeu> --campaign … --out res_dd/ --decoder 'bin-c2=binary_dd' --decoder 'pam4-c2=pam_dd'  # seuils adaptés
```

## 3. Décodeur Haar

### 3.1 Linéarisation locale

Pour chaque cellule observée, valeur caméra `y` → code émis estimé par interpolation linéaire par
morceaux entre les **centroïdes locaux** des niveaux de pilotes (`Equalizer::centroids` : centroïdes
globaux + correction affine locale par tuiles, FORMAT.md §5.3) et les codes de ces niveaux, borné
à [0, 255] ; puis luminance linéaire par la courbe sRGB nominale (celle de la synthèse).
L'interpolation se fait en code et non en luminance : la réponse caméra étant voisine d'une
courbe gamma, elle est presque affine en code ; en luminance, l'interpolation entre 8 pilotes
déformerait fortement les détails près du noir. Le décodeur retrouve ainsi la luminance
**voulue**, quelle que soit la courbe réelle de l'écran (HDR compris), tant que la chaîne écran →
caméra est monotone et lisse à l'échelle de l'écart entre pilotes.

### 3.2 Analyse étage par étage

Analyse de Haar récursive de chaque macro-cellule (moyennes de quadrants, du plus fin au plus
grossier). Un coefficient n'est valide que si toutes les cellules de son support sont observées
(rangées propres) ; sinon le symbole est « non observé » (effacement en mode codé, jamais une
erreur).

### 3.3 Décisions et sorties souples

- B : seuil à deux classes (k-moyennes 1D sur les B de l'état, **aveugle**), repli au milieu
  nominal si l'écart entre classes est inférieur au quart de `b1 − b0`. Sortie souple `B − seuil`.
- Détails : signe du coefficient ; sortie souple = le coefficient lui-même, en luminance linéaire.

Chaque étage a donc sa propre échelle de valeur souple ; l'analyse les traite séparément (§4).

### 3.4 Décodeurs limités (`…_sK`)

`haar_p1_sK` décode B et les étages `1..K` et déclare les étages plus fins non observés. Il sert à
rejouer un jeu « comme un récepteur qui ne garde que les étages grossiers » (`--decoder`). Les
décisions des étages conservés sont identiques à celles du décodeur complet (test
`noiseless_roundtrip_every_depth`) : l'analyse orthogonale ne fait pas dépendre un étage
grossier des étages fins.

### 3.5 Limites connues du décodeur (à lever par mesure)

- Pas d'égaliseur spatial entre coefficients voisins (le flou crée de l'interférence entre blocs
  du même étage) ; pas d'estimation de matrice de mélange H/V/D (DOSSIER §4.2) faute de pilotes de
  détail.
- Seuil de B global à l'état (la correction locale vient de la linéarisation).
- Chaque observation est décodée seule (pas de combinaison souple de captures, comme pour les
  autres modulations).
- Courbe sRGB nominale supposée pour revenir en luminance : un écart d'EOTF ne change pas les
  décisions (monotone) mais déforme la conservation de la moyenne entre étages.

## 4. Métriques par étage (`stages.csv`, `report.json` → `stages`)

Une modulation peut déclarer des **classes de symboles** (`DataModulation::symbol_classes`,
défaut : aucune). Pour Haar : `B`, `E1`, … `ED`. Par classe et par condition :

| Colonne | Définition |
|---|---|
| `feature_cells`, `feature_px` | côté des blocs dont la classe compare les moyennes : `g` pour B, `g / 2^s` pour l'étage `s` (×`cell_px` en pixels écran) |
| `symbols_observed`, `ser`, `ber` | comme METRIQUES.md §3, restreints à la classe |
| `mi_plugin_bits`, `mi_bits` | information mutuelle (symbole émis, valeur souple) de la classe, histogramme sur `[−2Δ, 2Δ]` pour B (`Δ = (b1 − b0)/2`) et `[−4a_s, 4a_s]` pour l'étage `s` |
| `amplitude` | moyenne de `souple × (2·bit − 1)` : amplitude reçue (luminance linéaire) |
| `noise_std` | écart-type de la même grandeur : bruit + interférences |
| `snr_db` | `20 log10(amplitude / noise_std)` |
| `gain` | `amplitude / amplitude nominale` : transfert de contraste à l'échelle de l'étage |
| `brut_affiche_bit_s`, `brut_recu_correct_bit_s`, `information_bit_s` | les débits de METRIQUES.md §2 restreints à la classe |

Quand une condition a des classes, ses `mi_bits` / `mi_plugin_bits` sont la moyenne des étages
pondérée par les symboles observés, et son `information_bit_s` la somme des `information_bit_s`
d'étages (une valeur souple unique n'a pas d'échelle commune entre étages). Le binaire et le PAM
n'ont pas de classes : leurs métriques sont inchangées.

## 5. Rejeu multirésolution

Question posée : une même émission sert-elle simultanément des récepteurs de résolutions
différentes, et le binaire dense ou le PAM s'effondrent-ils là où les étages grossiers de Haar
survivent ? Le labo rejoue le **même** jeu de captures à résolution réduite :

0. linéarisation des codes caméra (`--tone`) : `srgb` (défaut, courbe sRGB supposée), `ramp`
   (courbe estimée sur les rampes photométriques de la capture elle-même : chaque plage grise de
   code émis `e` vue au code caméra `c` donne le point `(c, linéaire(e))`, écran sRGB supposé),
   `codes` (aucune : comportement d'avant la relecture). Un capteur intègre des photons : intégrer
   des codes gamma ne conserve pas la luminance moyenne, propriété même que Haar exploite en
   multirésolution, et biaise différemment chaque modulation (test
   `linear_light_integration_preserves_mean_luminance` : un damier noir/blanc réduit de moitié
   donne le code 188 en lumière linéaire, 127,5 en codes) ;
1. intégration surfacique exacte sur l'empreinte du pixel réduit (facteur non entier admis :
   ÷1,5), en lumière linéaire ;
2. flou gaussien de `sigma` pixels de sortie (optique du capteur moins défini), en lumière
   linéaire, puis réencodage par la même courbe ;
3. bruit gaussien de `noise` codes, graine fixée, reproductible ;
4. quantification 8 bits ; la chroma 4:2:0 suit à sa résolution (domaine des codes).

`vqlab multires` lit chaque image une fois et l'analyse à toutes les réductions ; il écrit
`multires.csv` (une ligne par réduction × condition, `stage = *`, puis une par étage) et le
rapport complet de chaque réduction dans `x<facteur>/`. Colonnes : `factor, sigma_px, noise_std,
sensor_w, sensor_h, frames_analyzed, frames_identified, sensor_px_per_screen_px` (médiane), puis
par condition ou étage `feature_px, sensor_px_per_feature, symbols_per_state, symbols_observed,
ser, ber, mi_bits, gain, snr_db, brut_affiche_bit_s, brut_recu_correct_bit_s, information_bit_s,
utile_final_octet_s`. `vqlab downscale` écrit un jeu `vqlab-capture-1` réduit (provenance dans
`notes`) pour le rejouer avec d'autres décodeurs.

**Validation (relecture).** L'ancien réglage (`--sigma 0.8 --noise 1.0`, domaine des codes) avait
été ajusté en un seul point (4K ÷1,5 contre une simulation directe 1440) et sur l'information
seulement, puis appliqué à ÷2, ÷3, ÷4 et à `utile_final` sans validation ; la relecture a mesuré
jusqu'à +19 % d'écart à ÷2 (binaire et PAM +17 à +19 %, P1 +12 à +15 %). Chaque facteur publié
doit désormais être confronté à une simulation **directe** de même taille (§8.5) ; tant qu'un
facteur n'est pas validé à ± 10 % sur l'information ET sur `utile_final` (même effectif de blocs),
ses colonnes sont marquées « non validé ». Sur matériel, il faudra recaler les paramètres en
filmant la même campagne en 3840 × 2160 et en 1920 × 1080 (même distance) et en comparant le rejeu
÷2 de la première à la seconde. Un rejeu réduit reste un **rejeu dégradé**, pas une capture d'un
autre appareil.

Limite : sous une certaine résolution, c'est l'identification (en-têtes, règles temporelles,
marqueurs) qui échoue, pour toutes les modulations à la fois ; `frames_identified` le dit. La
règle temporelle ne certifie plus la pureté sous ≈ 1,5 pixel capteur par bande (FORMAT.md §4.2).

## 6. Règles d'équité de la comparaison P1 / binaire dense / PAM

Une comparaison n'est retenue que si toutes ces conditions sont réunies :

1. **Même matériel, même séance, même jeu de captures** : les modulations comparées sont des
   conditions d'une même campagne, filmées dans la même rafale (ou les mêmes rafales), sans
   toucher au téléphone ni à l'écran entre elles. Une rafale doit couvrir au moins un tour de
   campagne. Les débits sont normalisés par occurrence d'affichage (visite, état) : filmer 1 ou
   3 tours donne les mêmes débits (METRIQUES §1-2), et une rafale d'un tour et demi ne pénalise
   plus les conditions du début. Pour séparer une dérive lente (phase, température, mouvement) de
   la modulation, filmer la campagne **directe et la campagne inverse** (ordre des conditions de
   données renversé, §7) et comparer chaque condition à elle-même d'un ordre à l'autre.
2. **Même surface** : toutes les conditions utilisent la zone de données entière (la grille est
   centrée, en granules entiers ; les marges perdues sont listées par `validate`).
3. **Même excursion de niveaux affichés** : binaire et PAM sur `level_range` `[0, 255]` (0 à 1 en
   linéaire). Haar ne peut pas atteindre les bornes avec toutes ses combinaisons sans écrêtage ;
   la variante `p1d3-c1-excursion` (`b_levels` 0,2775 / 0,7225, `Σa` = 0,0925) parcourt
   exactement [0, 1] ; les valeurs par défaut (DOSSIER) en couvrent [0,0225 ; 0,9775].
4. **Même cadence** : même `hold` pour toutes les conditions d'une campagne.
5. **Même budget de pilotes** : même `pilot_spacing` en granules, donc même fraction de surface
   (§1.4). Ce qui diffère et doit être dit : Haar exige ≥ 4 niveaux de pilotes (8 dans les
   campagnes), le binaire en utilise 2, le PAM-L en utilise L ; les pilotes Haar sont des blocs
   plus gros et plus rares. Deux asymétries de décodeur favorisent Haar et doivent être chiffrées
   à côté de toute conclusion :
   - **seuil adapté aux données** : B est décidé par k-moyennes sur toutes les macro-cellules de
     l'état, alors que le binaire et le PAM décident aux centroïdes des pilotes. Le rejeu
     `--decoder étiquette=binary_dd` (ou `pam_dd`) applique au binaire et au PAM des seuils de
     Lloyd-Max (k-moyennes 1D à L classes, initialisées aux seuils nominaux) sur les valeurs
     souples de l'état ; l'écart obtenu est publié au §8.6 ;
   - **pilotes exempts d'interférence** : un pilote Haar est un bloc uniforme de `g × g` cellules
     lu en son centre, sans voisin aléatoire ; un pilote binaire ou PAM tient en une cellule,
     contaminée par ses voisines sous le flou. Une option de pilotes de même taille physique pour
     toutes les modulations reste à écrire (§9).
6. **Même code en mode codé** : RS(255,191) + CRC32C d'identité pour toutes les conditions
   codées, avec le même entrelacement (aucun). Comparer `utile_final` au **meilleur point de
   fonctionnement de chaque modulation** (plusieurs tailles de cellule codées, plusieurs
   répartitions d'amplitudes pour Haar), jamais une modulation à son optimum contre une autre hors
   de sa zone utile ; publier pour chaque `utile_final` le nombre de blocs uniques et son
   intervalle (`blocks_unique_verified`, `verified_fraction_ci95_*`), et ne conclure qu'à
   intervalles disjoints. Une égalité à saturation (toutes conditions décodent 100 % de leurs
   blocs) ne départage rien.
7. **Même analyse** : mêmes options (`--align pilots`, `--eq local`, `--purity 0.95`,
   `--window 0`) ; toute exception est écrite à côté du résultat. Le recalage `truth` n'est
   qu'une borne haute.

Points de comparaison (tous produits par `analyze` / `multires`) :

| Point | Grandeur |
|---|---|
| information par cellule | `mi_bits × symboles par cellule` (1 pour binaire et Haar, log2 L au plus pour PAM) |
| information par image | `information_bit_s / états par seconde` (= bits d'information par état affiché) |
| débit utile | `utile_final_octet_s` (mode codé), uniques vérifiés |
| robustesse au flou | `multires --factors 1 --sigma s` pour plusieurs `s` (flou seul), et `gain` par étage |
| robustesse à la distance | `sensor_px_per_screen_px` (rapport d'échelle mesuré) ; physiquement, filmer à plusieurs distances ; en rejeu, `--factors` |
| robustesse au bruit | `multires --factors 1 --sigma 0 --noise n` |
| résolution de capture | `multires --factors 1,1.5,2,3,4` ; physiquement, 3840 × 2160 et 1920 × 1080 |
| compatibilité multi-récepteurs | pour UNE émission, vecteur des `utile_final` aux différentes résolutions ; une émission n'en domine une autre que si elle fait au moins aussi bien à toutes les résolutions (critère exact : §6.1) |

### 6.1 P1 contre multiplexage spatial (témoin `binary_mix`) : règle écrite AVANT tout résultat

Rédigée le 2026-12-02, avant toute simulation ou capture d'une condition `binary_mix`, et non
modifiable au vu des résultats : toute autre répartition, toute autre géométrie ou tout autre
critère serait une **nouvelle** expérience, à enregistrer de la même façon avant de la lancer.

**Question.** Une émission Haar P1 sert-elle mieux plusieurs résolutions de réception simultanées
qu'un simple multiplexage spatial de cellules binaires de tailles différentes ?

**Identique par construction** (vérifié par `vqlab validate` et par les tests) :

1. *Même zone de données, même granule, mêmes pilotes* : les témoins ont `cell_px = 1` et une plus
   grande cellule de 8 px, donc la grille de granules de 8 × 8 px de `p1d2-c2` et de `p1d3-c1`,
   avec des pilotes identiques en position, en taille (blocs uniformes de 8 × 8 px, exempts
   d'interférence comme ceux de Haar) et en nombre (1 100 sur A, 378 sur B : fraction 1/64).
2. *Même excursion que le binaire dense* : niveaux `[0, 255]`. Différence assumée, déjà présente
   entre binaire et P1 (règle 3) : P1 par défaut parcourt [0,0225 ; 0,9775] en linéaire et
   n'emploie que des amplitudes de détail de 0,0125 à 0,07. **Ce n'est donc PAS « même
   excursion »** (relecture du 2026-12-03) : la couche B de `p1d2-c2` n'a que ± 0,2 autour de 0,5
   (`b_levels` 0,30 / 0,70) et toute l'émission ± 0,28 ([0,22 ; 0,78]), contre ± 0,5 pour le
   témoin. Les verdicts des paires d'origine ne valent qu'**à excursion inégale** ; l'amendement 2
   ci-dessous ajoute une paire à excursion appariée.
3. *Même code* : RS(255,191) + CRC32C d'identité, décision dure, 187 octets utiles par bloc.
4. *Même cadence, même nombre de visites* : tenue 8 (A) ou 5 (B), 6 états par condition, un tour.
5. *Même récepteur, mêmes captures, même analyse* : P1, témoins, binaires simples, PAM et P0 sont
   des conditions de la même campagne, filmées dans les mêmes rafales à chaque résolution, et
   analysées avec les mêmes options (règle 7).

**Différences qui restent, à chiffrer à côté de tout verdict** :

- *Placement des blocs* : le témoin code chaque classe séparément (aucun bloc ne mélange deux
  tailles) et perd le reste de chaque classe (< 1 bloc par classe et par état) ; P1 range ses
  blocs à la suite en ordre étage majeur, d'où au plus **un** bloc à cheval par frontière
  d'étages (sur A, le bloc 33 de 540 pour `p1d2-c2` chevauche B et E1 : un récepteur qui ne lit
  que B en décode 33, pas 34). Reste non codé par classe (calcul exact sur le plan de rendu, test
  `seance1_uncoded_remainder_per_class` de `tests/mixed.rs` ; bits de la classe, blocs entiers,
  part perdue) :

  | Écran | Émission | 8 px (B) | 4 px (E1) | 2 px (E2) | 1 px |
  |---|---|---|---|---|---|
  | A | `p1d2-c2-rs` (P1, plage unique) | 68 900, 33, 2,3 % | 206 700, 101, 0,3 % | 826 800, 404, 0,3 % | - |
  | A | `mix248-prop-rs`, `mix248-prop-b-rs` | 27 558, 13, 3,8 % | 82 684, 40, 1,3 % | 330 736, 162, 0,1 % | - |
  | A | `mix248-equi-rs` | 52 498, 25, 2,9 % | 52 504, 25, 2,9 % | 52 416, 25, 2,7 % | - |
  | A | `mix1248-prop-rs` | 21 200, 10, 3,8 % | 63 608, 31, 0,6 % | 254 432, 124, 0,6 % | 1 017 344, 498, 0,1 % |
  | B | `p1d2-c2-rs` (P1, plage unique) | 23 272, 11, 3,6 % | 69 816, 33, 3,6 % | 279 264, 136, 0,7 % | - |
  | B | `mix248-prop-rs`, `mix248-prop-b-rs` | 9 308, 4, **12,3 %** | 27 924, 13, 5,0 % | 111 728, 54, 1,4 % | - |
  | B | `mix248-equi-rs` | 17 732, 8, 8,0 % | 17 740, 8, 8,0 % | 17 680, 8, 7,7 % | - |
  | B | `mix1248-prop-rs` | 7 161, 3, **14,5 %** | 21 484, 10, 5,0 % | 85 920, 42, 0,3 % | 343 680, 168, 0,3 % |

  Sur A, l'asymétrie est faible (≤ 3,8 % pour le témoin, 2,3 % pour B de P1). **Sur B, elle
  défavorise nettement le témoin** sur sa classe grossière (12,3 % et 14,5 % perdus contre 3,6 %
  pour B de P1) : elle doit être rappelée à côté de tout verdict de l'écran B, et un verdict B qui
  ne tiendrait qu'à la classe de 8 px serait à lire avec cette correction (au plus + 1 bloc par
  classe et par état pour le témoin).
- *Niveaux de pilotes* : 2 pour le témoin (binaire), 8 pour P1 (linéarisation).
- *Échantillonnage* : témoin, moyenne des 2 × 2 cellules de grille centrales d'une cellule de
  classe (± 0,5 px du centre) ; P1, B moyenne tout le bloc et chaque détail ses quadrants ; binaire
  simple, un point au centre de la cellule. Lecture de contrôle : `stages.csv` du témoin contre le
  binaire simple de même taille (`bin-c2`, `bin-c4`, `bin-c8-rs`) dans la même rafale.
  *Chiffrage (2026-12-03, après relecture ; SIMULATION, essai de la relecture reproduit à
  l'identique)* : campagne `revue/samp.json` (écran A, canal `typical`, pose 8 ms, 75 images,
  graine 99), trois témoins à pilotes de 8 px identiques dont la classe de 4 px est lue à ± 0,5 px
  (`cell_px` 1, cellules 2 / 4 / 8, comme les campagnes), à ± 1 px (`cell_px` 2, cellules 1 / 2 /
  4) ou au centre (`cell_px` 4, cellules 1 / 2) ; classe de 4 px, SER / gain / I :

  | Capteur | Décodeur | ± 0,5 px | ± 1 px | centre | `bin-c4` |
  |---|---|---|---|---|---|
  | 2560 × 1440 | référence (centroïdes des pilotes) | 0,110 / 0,468 / 0,959 | 0,134 / 0,436 / 0,869 | 0,043 / 0,655 / 0,960 | 0,017 / - / 0,977 |
  | 2560 × 1440 | seuil adapté (`binary_mix_dd`, `binary_dd`) | 0,027 / 0,468 / 0,959 | 0,057 / 0,435 / 0,869 | 0,027 / 0,655 / 0,960 | 0,021 / - / 0,977 |
  | 3840 × 2160 | référence | 0,001 / 0,660 / 0,999 | 0,039 / 0,550 / 0,999 | 0 / 0,842 / 1,000 | 0 / - / 1,000 |
  | 3840 × 2160 | seuil adapté | 0 / 0,660 / 0,999 | 3·10⁻⁴ / 0,550 / 0,999 | 0 / 0,842 / 1,000 | 0 / - / 1,000 |

  Lecture : l'échantillonnage hors centre **réduit le contraste** (gain 0,468 à ± 0,5 px contre
  0,655 au centre à ÷1,5, − 29 %) ; à ± 0,5 px (géométrie des campagnes) il ne coûte **pas
  d'information** (I 0,959 contre 0,960) et, à seuil adapté, pas d'erreurs (SER 0,027 dans les
  deux cas) ; à ± 1 px il coûte aussi de l'information (I 0,869). L'excès d'erreurs du décodeur
  de référence vient donc du **seuil aux centroïdes des pilotes de 8 px, aggravé par le contraste
  réduit de l'échantillonnage**, et non du seul seuil comme l'écrivait la première version du
  §8.7. Limite de l'essai : les voisines des cellules de 4 px diffèrent d'une géométrie à l'autre
  (2 / 8 px, 1 / 2 px en grille de 2 px, 8 px), l'effet n'est pas isolé parfaitement. Le
  décodeur de référence n'est pas changé (règle figée) ; une lecture au centre exigerait un
  échantillon du front-end hors grille (suite, §9).
- *Seuil* : témoin aux centroïdes des pilotes (comme `binary`) ; B de P1 par k-moyennes sur l'état
  (règle 5). Les pilotes du témoin sont des blocs de 8 px : leurs centroïdes sont ceux d'un
  grand aplat, pas ceux d'une petite cellule floue (dont la moyenne, lue à travers la réponse
  gamma de la caméra, n'est pas au milieu des codes). Chiffrage au rejeu :
  `--decoder étiquette=binary_mix_dd` (seuil de Lloyd-Max par classe et par état). *Ajout du
  2026-12-03, après lecture des seuls résultats 1080p (A-d3) du §8.7 : ce décodeur sert à chiffrer
  l'asymétrie ; il ne remplace ni le décodeur de référence ni le verdict.*

**Appariement** (fixé par la géométrie : mêmes échelles d'éléments, même granule ; parts de surface
listées de la plus petite cellule à la plus grande) :

| Variante P1 | Échelles (px) | Témoin(s) apparié(s) | Parts | Principe |
|---|---|---|---|---|
| `p1d2-c2`, `p1d2-c2-rs` | 8 / 4 / 2 | `mix248-prop`, `mix248-prop-rs` | 0,3 / 0,3 / 0,4 | « proportionnelle » : mêmes rapports de bits entre classes que P1 (1 : 3 : 12 bits par macro-cellule ⇒ surfaces 64 : 48 : 48) ; brut 40 % de P1 |
| | | `mix248-equi`, `mix248-equi-rs` | 0,047619 / 0,190476 / 0,761905 | « équi-débit » : chaque classe porte le même nombre de bits (surface ∝ aire de la cellule) ; brut 14,3 % de P1 (`mix248-equi` non codée retirée par l'amendement 2) |
| `p1d2-c2-rs` (amendement 2) | 8 / 4 / 2 | `mix248-prop-b-rs` | 0,3 / 0,3 / 0,4 | proportionnelle, **excursion de B** (codes 149 / 218) ; paire et verdict à part |
| `p1d3-c1`, `p1d3-c1-rs`, `p1d3-c1-fins`, `p1d3-c1-fins-rs` | 8 / 4 / 2 / 1 | `mix1248-prop`, `mix1248-prop-rs` | 0,2307692 ×3 / 0,3076924 | proportionnelle (1 : 3 : 12 : 48 ⇒ 64 : 48 : 48 : 48) ; brut 30,8 % de P1 |
| `p1d2-c1(-rs)`, `p1d2-c1-forts`, `p0-c2(-rs)` | 4 / 2 / 1 et 4 / 2 | aucun (budget de la séance) | - | comparés seulement dans l'ensemble de Pareto global |

Les binaires simples codés de la campagne (`bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`)
sont des témoins à une seule classe (part 1) et font partie de l'ensemble comparé, comme le PAM et
P0.

**Critère.** Pour chaque émission codée E et chaque résolution de réception r de
R = {÷1 = 3840 × 2160, ÷1,5 = 2560 × 1440, ÷2 = 1920 × 1080, ÷3 = 1280 × 720, ÷4 = 960 × 540} :
`u_E(r)` = `utile_final` (blocs uniques vérifiés, Kio/s) et son intervalle à 95 % = intervalle de
Wilson de la fraction de blocs vérifiés × débit à fraction 1 (`blocks_displayed × 187 octets /
durée`). *Remplacé par l'intervalle par grappes d'états de l'amendement 1 (les blocs d'un même
état ne sont pas indépendants).*

- E est **significativement meilleure** que F en r si `bas_E(r) > haut_F(r)` ;
- E **domine** F si E est significativement meilleure en au moins une résolution et
  significativement pire en aucune ; la **frontière prudente** est l'ensemble des émissions qu'aucune
  autre ne domine ; la frontière « sur les valeurs » (sans intervalles) est publiée à côté, sans
  conclusion ;
- verdicts, pour chaque variante P1 codée et ses témoins appariés :
  - « **P1 sert mieux plusieurs résolutions que le multiplexage** » si la variante P1 domine
    chacun de ses témoins appariés ET n'est dominée par aucune émission de la campagne ;
  - « **le multiplexage suffit** » si un témoin apparié ou un binaire simple domine la variante
    P1 ;
  - sinon « **non tranché** » : on publie les résolutions où chacune est significativement
    meilleure (compromis), sans désigner de gagnant ;
- à une résolution où les deux émissions décodent tous leurs blocs (saturation), l'écart ne
  vient que du débit brut : il est publié tel quel, mais ne suffit pas seul à conclure (règle 6) ;
- l'information (`information_bit_s` des conditions non codées et codées, et par classe dans
  `stages.csv`) se lit à côté comme explication (quelles classes ou quels étages passent à quelle
  résolution, gain et RSB par échelle), jamais comme critère.

**Sources de `u(r)`** :

- en séance : captures **directes** de la même émission, sans bouger le téléphone ; A-d1 (÷1),
  A-d5 (÷1,5), A-d3 (÷2), A-d6 (÷3), A-d7 (÷4, si `PROBE` annonce 960 × 540). Une taille non
  annoncée est remplacée par le rejeu réduit (§5) : ÷1,5 de A-d1 pour ÷1,5, ÷1,5 de A-d3 pour ÷3,
  ÷2 de A-d3 pour ÷4 ; **aucun de ces rejeux n'est validé sur `utile_final`** (§5 exige ± 10 % sur
  l'information ET sur `utile_final` ; §8.3 : ÷1,5 ne l'est que sur l'information, en partant de
  2560 × 1440, et le rejeu 4K ÷1,5 donne un `utile_final` faux) : colonnes publiées et marquées
  « NON VALIDÉ », **exclues du verdict** *(correction du 2026-12-03 : la version d'origine
  comptait les deux rejeux ÷1,5 comme validés, à tort)* ;
- les ordres direct (A-d1, A-d3) et inverse (A-d2, A-d4) : une émission d'une paire dont les
  intervalles des deux ordres sont disjoints (même critère que « significativement meilleure »)
  suspend le verdict de sa paire (règle 1). **Ce contrôle ne couvre que ÷1 et ÷2** : la séance ne
  prévoit pas d'ordre inverse en 2560 × 1440, 1280 × 720 ni 960 × 540 ; une dérive à ces tailles
  passerait inaperçue ;
- en simulation : simulations **directes** à chaque taille de capteur (`vqlab simulate --sensor`),
  jamais le rejeu au-delà de ÷1,5 ; tout chiffre ainsi obtenu est étiqueté SIMULATION ;
- **point manquant** *(précision du 2026-12-03)* : une émission sans point à une résolution
  retenue pour le verdict (condition absente, aucune image identifiée, aucun bloc affiché) n'est
  ni dominante ni dominée ; le verdict d'une paire dont un membre manque est « **incomplet** »,
  avec la liste des points manquants. Un point absent n'est jamais compté comme « pas pire »
  (la version d'origine de l'outil le faisait : une variante P1 non vue à ÷3 ne pouvait plus y
  perdre).

Outil : `research/lab/tools/seance1/multirecepteurs.py` (tableau des `u(r)` avec intervalles, frontières,
dominations, verdicts de chaque paire appariée ; nature SIMULATION / mesure physique lue point par
point dans `run.json`, « MIXTE » si elles diffèrent). Tests : `python -I -X utf8
research/lab/tools/seance1/test_multirecepteurs.py` (données synthétiques).

**Amendement 1 (2026-12-03) : intervalle par grappes d'états.** Rédigé après une relecture
adverse, **après** les résultats SIMULÉS de la première version du §8.7 et **avant** toute capture
physique ; il remplace l'intervalle du critère pour toutes les paires. Défaut corrigé : l'intervalle
de Wilson par blocs suppose des blocs indépendants ; or les blocs d'un même état partagent l'image,
le flou, le seuil et l'instant de capture, et réussissent ou échouent souvent ensemble (SIMULATION
A-d5 : `bin-c4-rs` vérifie 405 blocs sur 810, soit exactement 3 états entiers sur 6 ; Wilson par
blocs [172 ; 198] Kio/s, Wilson sur les états ≈ [70 ; 300]).

- *Grappe* : un état distinct de la condition (ses visites confondues : elles montrent la même
  image) ; `k_i` blocs uniques vérifiés sur `n_i` affichés.
- *Intervalle* (`vqlab analyze`, colonnes `state_clusters`, `n_eff`,
  `verified_fraction_cluster_ci95_lo/hi` de `conditions.csv` et `multires.csv`) : Wilson sur un
  effectif efficace `n_eff = p(1 − p) / V` (effet de plan de Kish), `p = Σk / Σn`,
  `V = m/(m − 1) · Σ(k_i − p·n_i)² / (Σn)²` (variance entre grappes de l'estimateur par quotient),
  `n_eff` borné à `[m, Σn]` : `m` états pour des états en tout ou rien (Wilson sur les états :
  borne justifiée, la variance d'une moyenne de grandeurs dans [0, 1] ne dépasse pas celle de
  Bernoulli), `Σn` blocs quand la dispersion entre états ne dépasse pas la dispersion binomiale.
- *Limites, écrites avant usage* : quand tous les états donnent la même fraction (0, 1, ou un
  résultat structurel « B passe, E1 non » : 33 blocs sur 540 dans chaque état), aucune
  hétérogénéité n'est observée et l'intervalle par blocs est gardé ; avec 6 états, une
  hétérogénéité rare peut passer inaperçue. Le Wilson sur les états, plus prudent, rendrait
  au contraire **indépassable** toute émission à 0 bloc dont le débit brut est élevé (P1 à 0 bloc
  à ÷3 aurait une borne haute de 0,39 × 1 480 Kio/s) : il fausserait la comparaison dans un sens
  connu, d'où ce choix. Une seule grappe : `n_eff = 1`.
- L'ancien intervalle par blocs reste publié (`verified_fraction_ci95_*`, règle 6 de §6) pour
  information ; l'outil publie le nombre d'états de chaque point et exclut du verdict une
  résolution dont l'analyse n'a pas les colonnes par grappes (analyse antérieure).

**Amendement 2 (2026-12-03) : paire à excursion appariée.** Rédigé avant toute simulation ou
capture de la condition ajoutée. La règle d'origine donne au témoin ± 0,5 d'excursion contre ± 0,2
pour la couche B de `p1d2-c2` (point 2 ci-dessus) ; la relecture a montré que le seul avantage du
témoin en simulation (÷3) en dépend. Ajout aux campagnes `modulations_ecran*` (directes et
inverses) de **`mix248-prop-b-rs`** : `mix248-prop-rs` (mêmes tailles 2 / 4 / 8 px, mêmes parts
« prop », même code) avec `level_range` `[149, 218]`, codes sRGB des luminances linéaires 0,3005
et 0,7011 : les niveaux de B de P1 (0,30 / 0,70) ; ses pilotes binaires ont les mêmes deux
niveaux. Paire : `p1d2-c2-rs` contre `mix248-prop-b-rs` seul, même critère (amendement 1
compris), verdict publié à part sous le titre « excursion appariée ». Les deux paires de
`p1d2-c2-rs` encadrent l'excursion **totale** de P1 (± 0,28) : témoin à ± 0,5 (plus) et à ± 0,2
(moins). Place prise dans le budget (tour ≤ 13 s, rafale 4K ≤ 3 Gio) : `mix248-equi` **non
codée** est retirée : SER, information et gain des classes de 2, 4 et 8 px sont déjà mesurés par
`mix248-prop` non codée dans la même rafale (seule la répartition des surfaces diffère), et
`mix248-equi-rs` reste pour le verdict.

**Amendement 3 (2026-12-03) : intervalle conservateur par états, puissance, campagne dédiée.**
Motif : relecture adverse du lot précédent. Rédigé **après** les résultats SIMULÉS des versions
1 et 2 du §8.7 (connus à ce moment : trois verdicts « non tranché » et un « le multiplexage
suffit » ; intervalle de l'amendement 1 égal à celui des blocs pour 63 points sur 70) et **avant
toute capture physique** ; il remplace le critère de signification de l'amendement 1 pour toutes
les paires ET pour la frontière prudente.

- *Défaut corrigé* : l'intervalle de Kish de l'amendement 1 retombe sur l'effectif `Σn` (blocs
  indépendants) quand toutes les grappes sont à 0 ou à 1, ou quand leur dispersion ne dépasse pas
  la dispersion binomiale. Avec 6 états, ne pas OBSERVER d'hétérogénéité ne prouve pas
  l'indépendance : « 0,0 [0,0 ; 1,8] (0/3240 ; 6 ét.) » ou « 654,7 [652,9 ; 654,7] (1434/1434 ;
  6 ét.) » du §8.7 sont des intervalles de blocs indépendants. CODES.md §2.7 avait corrigé le même
  défaut pour `vqlab codes` ; le verdict multi-récepteurs ne l'utilisait pas.
- *Intervalle* : **conservateur par états**, Wilson sur `m_eff = (Σn)² / Σn²` grappes (= nombre
  d'états à blocs égaux par état) appliqué à la fraction `Σk / Σn`, comme si chaque état réussissait
  ou échouait en bloc ; valable quelle que soit la corrélation des blocs d'un état (la variance d'une
  moyenne pondérée de grandeurs dans [0, 1] ne dépasse pas `p(1 − p) Σw²`). Fonction partagée
  `analyze::states_wilson95` (aussi appelée par `softcode`) ; publiée par `vqlab analyze` et
  `vqlab multires` (colonnes `m_eff`, `verified_fraction_states_ci95_lo`,
  `verified_fraction_states_ci95_hi` de `conditions.csv` et `multires.csv` ; `report.json` →
  `coded.m_eff`, `coded.verified_fraction_states_ci95`, et `coded.state_blocks` = (état, blocs
  uniques vérifiés, blocs affichés) par état). E est significativement meilleure que F en r si
  `bas_E(r) > haut_F(r)` avec CET intervalle ; dominance, frontière prudente et verdicts inchangés
  par ailleurs. L'intervalle de l'amendement 1 reste publié pour information (colonnes
  `verified_fraction_cluster_ci95_*`, tableau « NON CONSERVATEUR » de `multirecepteurs.md`), jamais
  utilisé ; une analyse sans les colonnes par états (antérieure) est exclue du verdict.
- *Conséquence connue et acceptée* : la limite écrite dans l'amendement 1 (« le Wilson sur les
  états rendrait indépassable toute émission à 0 bloc dont le débit brut est élevé ») est exacte :
  à 6 états, P1 à 0 bloc garde une borne haute de 0,39 × débit à fraction 1. Le remède n'est pas
  un intervalle plus étroit, c'est **plus d'états par émission comparée** : d'où l'analyse de
  puissance, la campagne dédiée et les répétitions ci-dessous.
- *Répétitions* : une étape peut être filmée plusieurs fois (`lab-run.sh --rep N`) ;
  `multirecepteurs.py` cumule toutes les répétitions d'une même résolution (blocs, durées
  d'affichage), **chaque état de chaque répétition formant une grappe** : cumul exact, l'intervalle
  ne dépendant que de `Σk`, `Σn` et `Σn²`. Les visites d'un même état dans UNE rafale restent une
  seule grappe (définition de l'amendement 1). Une répétition en ÉCHEC est ignorée ; une répétition
  refaite (`--suffix bis`) ne compte qu'une fois (la dernière). **Limite** : les répétitions
  affichent les mêmes données (même campagne, même graine) ; l'intervalle couvre la variation d'une
  capture à l'autre (bruit, phase de l'obturateur, mise au point, petits mouvements), pas un échec
  déterminé par le contenu affiché, qui se répéterait à l'identique : dans ce cas extrême,
  l'effectif réellement indépendant retomberait aux 19 états distincts d'une rafale. Une campagne
  à graines différentes par répétition serait une nouvelle expérience (§9).
- *Sources* : par défaut les étapes de la campagne dédiée (`A-m*`, ci-dessous) quand elles
  existent, sinon celles de la campagne générale (`A-d*`) ; `--etapes m,d` cumule les deux
  (mêmes émissions, mêmes paramètres, rafales distinctes). « N'est dominée par aucune émission de
  la campagne » s'entend des émissions présentes dans les étapes utilisées (les neuf de la
  campagne dédiée). Rejeux de remplacement (`lab-run.sh`, première répétition de `A-m1` et `A-m3`,
  ou de `A-d1` et `A-d3`) : publiés, NON VALIDÉS, jamais dans un verdict (règle « Sources »
  ci-dessus, inchangée). Contrôle de dérive : `A-m2` (÷1) et `A-m4` (÷2), répétitions cumulées ;
  avec l'intervalle par états il ne détecte qu'une dérive forte, et toujours pas à ÷1,5, ÷3, ÷4.
- *Analyse de puissance (CALCUL, intervalle par états, 95 %)* : écart de fraction vérifiée
  détectable à intervalles disjoints entre deux émissions de MÊME débit à fraction 1, selon le
  nombre `m` d'états (grappes) par émission comparée. L'intervalle conservateur ne dépend que de la
  fraction et de `m` : il est **le même dans le cas tout-ou-rien** (chaque état décodé en entier ou
  pas du tout) **et dans le cas structurel** (même fraction dans chaque état, « B passe, E1 non ») ;
  la dernière colonne rappelle ce que l'amendement 1 annonçait dans le cas structurel (Kish
  retombé sur les blocs, 540 blocs par état), c'est-à-dire une précision qui n'était pas établie.

  | m (états par émission) | Δ min. depuis 0 | Δ min. autour de 0,5 | Δ min. depuis 0,9 | rapport de débits bruts franchissable (1 contre 0) | Kish « structurel » (amendement 1), Δ autour de 0,5 |
  |---|---|---|---|---|---|
  | 6 | 0,781 | 0,801 | jamais | 1,56 | 0,035 |
  | 12 | 0,485 | 0,566 | jamais | 3,12 | 0,024 |
  | 19 | 0,337 | 0,450 | jamais | 4,95 | 0,019 |
  | 38 | 0,184 | 0,318 | jamais | 9,89 | 0,014 |
  | 57 | 0,127 | 0,260 | jamais | 14,84 | 0,011 |
  | 76 | 0,097 | 0,225 | 0,099 | 19,78 | 0,010 |
  | 114 | 0,066 | 0,184 | 0,086 | 29,68 | 0,008 |
  | 190 | 0,040 | 0,143 | 0,071 | 49,46 | 0,006 |
  | 285 | 0,027 | 0,117 | 0,060 | 74,19 | 0,005 |

  « Rapport franchissable » : une émission décodée à 100 % est significativement meilleure qu'une
  émission à 0 bloc tant que le débit à fraction 1 de la seconde ne dépasse pas `m / 1,96²` fois
  celui de la première (P1 D2 contre `mix248-prop-rs` : rapport 2,5 ; P1 D3 contre
  `mix1248-prop-rs` : 3,3). Calcul : `power.py`, hors dépôt (`D:/dev/VORQALUX/work/lab/phase3c/`).

  États nécessaires par émission (même nombre pour les deux) pour que les écarts SIMULÉS du §8.7
  (version 2, fractions supposées inchangées sur le matériel) deviennent significatifs ;
  « égalité » = mêmes valeurs ; entre parenthèses, les débits simulés (Kio/s) :

  | Paire | ÷1 | ÷1,5 | ÷2 | ÷3 | ÷4 |
  |---|---|---|---|---|---|
  | `p1d2-c2-rs` / `mix248-prop-rs` | P1 : 49 (369,3 / 141,1) | P1 : 273 (89,7 / 35,6) | P1 : 206 (93,1 / 31,5) | témoin : 259 (0 / 35,2) | témoin : > 5 000 (0 / 0,9) |
  | `p1d2-c2-rs` / `mix248-equi-rs` | P1 : 22 | P1 : 1 503 | P1 : 1 124 | témoin : 109 | égalité (0 / 0) |
  | `p1d2-c2-rs` / `mix248-prop-b-rs` | P1 : 38 | P1 : 1 110 | P1 : 247 | témoin : 256 | égalité |
  | `p1d3-c1-rs` / `mix1248-prop-rs` | P1 : 1 115 | P1 : 678 | P1 : 648 | témoin : 1 285 | témoin : 1 285 |
  | `p1d3-c1-fins-rs` / `mix1248-prop-rs` | P1 : 169 | P1 : > 5 000 | témoin : 1 285 | témoin : 1 285 | témoin : 1 285 |
  | `p1d3-c1-fins-rs` / `bin-c4-rs` | binaire : > 5 000 | binaire : 204 | égalité | égalité | égalité |
  | `p1d2-c2-rs` / `bin-c8-rs` | P1 : 7 | binaire : > 5 000 | P1 : > 5 000 | binaire : 218 | égalité |

  Lecture : avec 6 états (campagne générale), **aucun** écart simulé de ce tableau n'est
  significatif sauf `p1d2-c2-rs` contre `bin-c8-rs` à ÷1 (7 états, à la limite). Les paires P1 D3
  exigent plus de 600 états par résolution (≈ 35 rafales) : hors de portée d'une séance.
- *Campagne dédiée* (`seance1/multirecepteurs_ecran{A,B}.json` et `_inverse`, générées par
  `gen_campaigns.py`) : les seules émissions des paires et leurs références (`p1d2-c2-rs`,
  `mix248-prop-rs`, `mix248-equi-rs`, `mix248-prop-b-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`,
  `mix1248-prop-rs`, `bin-c4-rs`, `bin-c8-rs`), avec les paramètres EXACTS de
  `modulations_ecran*.json` (copiés de cette campagne ; test `CampagneDedieeTest` de
  `test_multirecepteurs.py`), sans aplats, **19 états par condition** (le plus grand nombre tel que
  le tour reste ≤ 13 s et la rafale 4K d'un tour + 1 s ≤ 3 Gio : 171 états, 11,4 s, 374 images,
  2,89 Gio ; 20 états donneraient 3,03 Gio). Étapes `A-m1` (3840 × 2160, ÷1), `A-m5` (÷1,5),
  `A-m3` (÷2), `A-m6` (÷3) en priorité 1, `A-m7` (÷4) et l'ordre inverse `A-m2` (÷1), `A-m4` (÷2)
  en priorité 2 ; `B-m*` pour l'écran B (priorité 3).
- *Puissance visée et répétitions* (colonne `repetitions` de `plan.tsv`) : rendre significatifs,
  **si le matériel se comportait comme la simulation**, les écarts de la paire d'origine
  `p1d2-c2-rs` / `mix248-prop-rs` aux quatre résolutions ÷1 à ÷3 : 49, 273, 206 et 259 états, soit
  **3 rafales à ÷1, 15 à ÷1,5, 11 à ÷2, 14 à ÷3** (19 états chacune ; une condition à cheval sur
  le début de la rafale n'a que m_eff ≈ 18) ; 1 à ÷4 (aucun écart atteignable) ; 3 pour chaque
  ordre inverse. Les autres paires D2 deviennent décidables à ÷1 et ÷3 avec ces répétitions, pas à
  ÷1,5 et ÷2 ; les paires D3 restent hors de portée. Palier minimal si le temps ou le disque
  manquent : 3 rafales à chaque taille (57 états), qui décide ÷1 pour les trois paires D2.
  *(Remplacé par l'amendement 5 : ces nombres sont des seuils à ≈ 50 % de puissance, et la phrase
  sur le palier minimal est fausse.)*
  Les fractions réelles décideront ; la colonne « États par émission qu'il faudrait » de
  `multirecepteurs.md` recalcule ce besoin sur les données de la séance.
- *Reclassement* : `A-d5`, `A-d6` (priorité 1 → 2) et `A-d7` (2 → 3) font double emploi pour le
  verdict : elles n'avaient été ajoutées que pour lui, et `A-m5`, `A-m6`, `A-m7` filment les mêmes
  émissions avec 19 états au lieu de 6 ; elles restent au plan pour la lecture par famille (PAM,
  P0, `bin-c2/c3-rs`… aux tailles ÷1,5, ÷3, ÷4). `A-d1` et `A-d3` restent en priorité 1 (question
  (d) générale, recalage du rejeu).

**Amendement 4 (2026-12-03) : verdict à codes souples, au meilleur code par classe.** Rédigé
**avant toute simulation ou capture de la campagne dédiée** et avant toute évaluation de codes
d'une condition `binary_mix` (seul a tourné le test synthétique
`binary_mix_coded_classes_and_per_state_rows`, qui vérifie la structure des résultats sans en lire
les débits) ; connus à ce moment : le verdict RS dur du §8.7 et CODES.md §6 (codes souples sur la
campagne `comparaison-p1-sim-2`, sans témoin `binary_mix`), où le code change le classement des
modulations. Il **complète, sans le remplacer**, le verdict en RS(255,191) dur : les deux sont
publiés côte à côte, et un désaccord est publié comme tel.

- *Débit* : pour chaque émission codée E et chaque résolution r, `u_E(r)` = somme, sur les
  **classes de E** [étages Haar (`B`, `E1`…), tailles de cellule du témoin (`8px`, `4px`…), la
  condition entière (`*`) pour un binaire simple], du débit utile de `vqlab codes` (CODES.md §2.7 :
  `blocs corrects × k / 8 / T`, octets d'information, CRC non déduit) au meilleur couple (code,
  entrelacement) **de la classe**. Base de temps `T` : durée d'affichage de la condition
  (METRIQUES.md §1, nominale ou corrigée par `--txlog` ; même base qu'`utile_final`), sommée sur
  les répétitions cumulées. Codes : liste par défaut de `vqlab codes` (LDPC 2 016 et 16 128 bits aux
  six rendements, RS(255, k) dur et à effacements guidés pour k = 64 … 223), LLR `gauss` calibrés
  sur les états de parité opposée (CODES.md §2.3).
- *Choix sans biais de sélection* : validation croisée à deux plis par **parité de l'état** (toutes
  répétitions de la résolution confondues) : le code de chaque classe appliqué aux états pairs est
  celui qui maximise les bits d'information corrects estimés sur les états impairs, et
  réciproquement ; chaque état est donc évalué avec un code choisi sans lui. Entrelacements
  `aucun` et `etat` seulement : un mot y reste dans un état, la partition par état est nette
  (`suiteK` / `etatsK` mêlent des états des deux parités). Si aucun code ne décode un bloc sur la
  moitié de sélection, le code le plus robuste de la liste (rendement le plus bas, puis le plus
  court) est appliqué, jamais « aucun code » : un émetteur émet toujours quelque chose.
- *Intervalle* : conservateur par états, comme l'amendement 3 : pour chaque état i (de chaque
  répétition), `y_i` = octets d'information corrects et `Y_i` = octets possibles (blocs affichés ×
  k / 8 du code appliqué), sommés sur les classes ; Wilson sur `Σy / ΣY` avec
  `m_eff = (ΣY)² / ΣY²`, × `ΣY / T`. Un état affiché jamais observé compte comme une grappe à 0.
  *(Précision de l'amendement 5 : sauf un état de bord de visite, qui n'est pas compté du tout.)*
- *Critère* : identique (significativement meilleure, dominance, frontière prudente, verdicts des
  paires, « incomplet », « suspendu » si l'ordre inverse a aussi été évalué) aux résolutions ÷1,
  ÷1,5, ÷2, ÷3, ÷4 des seules captures directes ; une résolution sans évaluation de codes rend les
  paires « incomplet » pour ce verdict. *(L'outil ne l'appliquait pas ; corrigé avec
  l'amendement 5.)*
- *Ce qu'il ne dit pas (écrit avant usage)* : le code est choisi **par résolution** ; une émission
  réelle a UN code par classe pour tous ses récepteurs : ce verdict est donc une borne haute de ce
  qu'une émission unique offrirait (« code adapté au récepteur ») ; il vaut à brouillage par mot et
  CRC par bloc près (CODES.md §2.1, §7 et §9 « Exigences pour le futur transport ») ;
  calibration des LLR avec les bits connus (CODES.md §7) ; meilleure observation seulement ;
  LDPC échantillonnés (au plus 4 000 blocs par évaluation). Outil : `vqlab codes` sur chaque
  étape (`lab-run.sh --codes`, ou après coup sur les jeux conservés) puis `multirecepteurs.py`
  (section « Verdict à codes souples », `multirecepteurs_codes.csv`).

**Amendement 5 (2026-12-03, rédigé vers 6 h 40) : complétude, dominance, saturation, répétitions,
puissance à 80 %.** Motif : troisième relecture adverse (défauts 1 à 5, 7 à 11). Rédigé **après** les
résultats SIMULÉS du §8.8 (connus à ce moment : en RS dur, quatre « non tranché » ; en codes
souples, « le multiplexage suffit » pour les deux paires de `p1d2-c2-rs` et « P1 sert mieux » pour
`p1d3-c1-fins-rs` ; la relecture montrait que ces deux derniers tenaient à l'asymétrie décrite
ci-dessous), **avant toute capture physique** et **avant** la répétition en simulation des secondes
répétitions à graine distincte (§8.8, version 2). Les règles ont été programmées et essayées sur les
données simulées du §8.8 au cours de la rédaction : elles sont fixées par les défauts relevés, non
par ces résultats ; tout changement ultérieur sera un nouvel amendement. Il s'applique aux deux
verdicts (RS dur et codes souples) et à la frontière prudente.

- *Complétude de R* (défaut 2) : l'ensemble R des résolutions exigées est {÷1, ÷1,5, ÷2, ÷3, ÷4},
  moins les tailles que `probe.json` (caméra arrière principale, relevé au début de la séance,
  PROCEDURE.md §1, avant toute capture (d)) n'annonce pas. Une résolution de R sans **point direct
  valide** (aucune capture non ÉCHEC, ou analyse sans intervalle par états) rend **toutes** les
  paires « incomplet », y compris quand l'étape a été sautée, refusée par l'application ou
  entièrement en ÉCHEC. Auparavant l'outil retirait la résolution et tranchait sur les autres :
  sauter ÷3, où les témoins sont devant en simulation, changeait « non tranché » en « P1 sert
  mieux ». Un rejeu réduit ne remplace jamais un point direct (inchangé). La lecture manuelle
  `multirecepteurs.py --point … --resolutions …` déclare un R réduit : elle est signalée comme
  telle et n'est jamais un verdict de séance. Conséquence au plan : `A-m7` (960 × 540) passe en
  priorité 1, `B-m7` est ajoutée.
- *Dominance* (défaut 4) : E **domine** F si les deux ont un point à chaque résolution de R, si E est
  significativement meilleure (intervalles par états disjoints) en au moins une résolution **hors
  saturation**, significativement pire en aucune, **et derrière F en valeur en aucune**. Si E est
  significativement meilleure quelque part, jamais significativement pire, mais derrière F en
  valeur ailleurs, la domination est « **non établie** (puissance insuffisante à ÷x) », publiée,
  et F reste sur la frontière prudente. Raison : avec l'intervalle conservateur, la borne haute
  d'une émission à fraction nulle vaut la borne de Wilson × son débit brut ; une émission de grand
  débit brut qui ne décode presque rien devient indépassable, une émission de petit débit brut
  facile à dépasser ; « meilleure quelque part, jamais significativement pire » donnait alors des
  dominations que les valeurs démentent (§8.8, version 1 : `p1d3-c1-fins-rs` « P1 sert mieux » en
  codes souples alors que le témoin est devant en valeur à ÷4 ; `p1d2-c2-rs` « dominée » par
  `bin-c4-rs`, qui ne livre rien à ÷3 et ÷4 où P1 livre 63,3 et 34,5 Kio/s).
- *Saturation (règle 6, enfin appliquée)* : à une résolution où les deux fractions vérifiées
  (octets d'information en codes souples) sont ≥ 0,99, l'écart ne vient que du débit brut : il est
  publié (mention « saturation »), compte comme « significativement pire » pour l'émission
  derrière (prudence), mais **jamais** comme la victoire qui fonde une domination.
- *Verdicts* : « P1 sert mieux plusieurs résolutions que le multiplexage » (P1 domine chacun de ses
  témoins appariés et n'est dominée par aucune émission) ; « le multiplexage suffit » si un
  **témoin apparié** (`binary_mix`) domine P1 ; « **dominée par un binaire simple** (`x`) : ni P1
  ni le multiplexage » si seul un binaire simple la domine (ce n'est pas le multiplexage qui
  l'emporte) ; sinon « non tranché », qualifié par paire de « compromis établi (P1 en ÷a ; témoin
  en ÷b) » quand chacune est significativement devant quelque part (hors saturation), ou de
  « puissance insuffisante en ÷x… » ; ordre de priorité : « suspendu » (dérive), puis
  « incomplet ».
- *Codes souples* (défauts 1 et 7, précisions de l'amendement 4) : mêmes résolutions R que le verdict
  RS dur ; une résolution sans évaluation de codes rend les paires « incomplet » (l'outil tranchait
  sur les résolutions restantes, contrairement au texte de l'amendement 4). Les codes d'une
  résolution sont lus sur un **préfixe** des répétitions retenues (r1, r1–r2, …, dans l'ordre des
  répétitions) : on peut n'évaluer que les premières faute de temps, jamais choisir lesquelles ;
  des codes hors préfixe rendent la résolution « incomplet ». Une émission dont une classe a été
  calibrée sur les symboles (`calib_split` ≠ `etats` dans `codes/gmi.csv` : une seule parité
  d'états observée) est retirée de ce verdict à cette résolution. **Limite** (écrite ici, non
  corrigée) : la sélection n'est pas entièrement séparée de l'évaluation ; les LLR des états de
  sélection sont calibrés sur les états de l'autre parité, donc sur les états évalués (quelques
  paramètres du modèle `gauss` par classe) ; l'effet est jugé faible, il n'est pas chiffré.
- *États de bord* (défaut 9, précision de l'amendement 4 et de METRIQUES.md §2.1) : `vqlab analyze`
  compte les états affichés d'une visite du premier au dernier état **observé** ; un état de bord
  jamais capté (premier ou dernier d'une visite) sort du dénominateur, de la durée et des grappes,
  il ne compte pas comme une grappe à 0 (seuls les états intérieurs non observés le font). C'est un
  effet de la position de la rafale dans le tour (pertes d'images), en principe indépendant de
  l'émission ; il réduit `m_eff` de 1 pour la condition concernée (18 au lieu de 19). Inchangé.
- *Répétitions* (défauts 8 et 10) : toute capture analysée et non ÉCHEC compte ; une capture refaite
  (`--suffix bis`) **s'ajoute** à la précédente si celle-ci n'était pas en ÉCHEC (on ne refait pas
  une capture ALERTE jusqu'à un résultat qui convient) ; un même dossier n'est lu qu'une fois ; une
  émission absente d'une des répétitions n'a pas de point à cette résolution (« incomplet »). La
  répétition N ≥ 2 d'une étape multi-récepteurs filme une **variante à graine distincte**
  (`campaigns/seance1/repetitions/<campagne>_rNN.json`, graine `graine × 100 + N`, nom suffixé
  `-rNN`, conditions identiques, générée par `gen_campaigns.py`, choisie par `lab-run.sh --rep N`) :
  les répétitions ne montrent plus les mêmes données, un échec dû au contenu affiché n'est plus
  répété à l'identique (limite de l'amendement 3 levée pour les nouvelles captures).
- *Puissance (défaut 3)* : la « puissance visée » de l'amendement 3 n'était que le seuil où les
  intervalles se séparent si les fractions se maintiennent exactement, soit ≈ 50 % de chances de
  signification dans le cas tout-ou-rien (et 0 % juste en dessous dans le cas structurel). Cible
  désormais : **80 %** de probabilité de signification à chaque résolution, pour l'écart simulé
  de la paire d'origine `p1d2-c2-rs` / `mix248-prop-rs`, dans le cas **le moins favorable** de trois
  modèles (T : états en tout ou rien, probabilité exacte par la loi binomiale ; S : états
  structurels, chaque état à la fraction moyenne ; B : rééchantillonnage des états simulés du
  §8.8) et des deux sources de fractions (§8.7 version 2 et §8.8), `m_eff` compté 18 par rafale,
  plus **20 % de marge** (CALCUL, `power80.py`, hors dépôt, `D:/dev/VORQALUX/work/lab/phase3c/`) :

  | Résolution | devant (simulation) | T §8.7 / §8.8 | S §8.7 / §8.8 | B §8.8 | rafales pour 80 % | avec marge = `repetitions` |
  |---|---|---|---|---|---|---|
  | ÷1 | P1 | 5 / 6 | 3 / 4 | 4 | 6 | **8** |
  | ÷1,5 | P1 | 27 / 27 | 16 / 15 | 15 | 27 | **33** |
  | ÷2 | P1 | 21 / 26 | 12 / 15 | 15 | 26 | **32** |
  | ÷3 | témoin | 18 / 18 | 15 / 15 | 14 | 18 | **22** |
  | ÷4 | témoin | > 400 / 243 | > 400 / 199 | > 60 | hors d'atteinte | **1** (complétude) |

  Puissance (modèle T, source la moins favorable) selon le nombre de rafales de 19 états :

  | Rafales | 1 | 3 | 4 | 6 | 8 | 11 | 15 | 18 | 22 | 26 | 33 |
  |---|---|---|---|---|---|---|---|---|---|---|---|
  | ÷1 (P1 devant) | 0,14 | 0,45 | 0,60 | 0,81 | 0,92 | 0,98 | 1,00 | 1,00 | 1,00 | 1,00 | 1,00 |
  | ÷1,5 (P1 devant) | 0,01 | 0,08 | 0,11 | 0,17 | 0,23 | 0,35 | 0,49 | 0,59 | 0,70 | 0,79 | 0,89 |
  | ÷2 (P1 devant) | 0,01 | 0,08 | 0,11 | 0,18 | 0,24 | 0,37 | 0,51 | 0,61 | 0,72 | 0,80 | 0,90 |
  | ÷3 (témoin devant) | 0 | 0 | 0 | 0 | 0,01 | 0,14 | 0,55 | 0,81 | 0,96 | 1,00 | 1,00 |

  Rafales pour 80 % aux autres paires (même calcul, sans marge) : `mix248-equi-rs` 3 (÷1), 157
  (÷1,5), 119 (÷2), 9 (÷3) ; `mix248-prop-b-rs` 6, 109, 26, 19, et 312 à ÷4 ; `p1d3-c1-rs` /
  `mix1248-prop-rs` 64 à 117 selon la résolution ; `p1d3-c1-fins-rs` / `mix1248-prop-rs` 18 (÷1),
  hors d'atteinte à ÷1,5, 88 à 117 ailleurs.
- *Paliers* (`plan.tsv` : `repetitions` = cible, `repetitions_s1` = séance 1) : la **cible**
  (8 / 33 / 32 / 22 / 1 rafales de ÷1 à ÷4, 96 rafales, 95,6 Gio) **ne tient pas dans une
  séance** (≈ 2 h 45 à 5 h 10 de captures et d'analyses, plus 9 h 30 à 14 h 30 de `vqlab codes` ;
  PLAN_EXPERIENCES.md §0.2) ; plusieurs séances seraient à cumuler, ce qui (positions du téléphone
  différentes) serait une nouvelle expérience, à enregistrer avant usage. **Palier de la séance 1**
  (« verdict ») : la cible à ÷1 (8) et à ÷3 (22), les deux résolutions où, si le matériel se
  comportait comme la simulation, P1 puis le témoin seraient significativement devant (puissance
  0,92 et 0,96, soit ≈ 0,88 pour établir le compromis), 3 rafales à ÷1,5 et ÷2 (puissance
  ≤ 0,08 : ces deux résolutions ne seront PAS tranchées), 1 à ÷4 ; 37 rafales, 36,3 Gio ; ordre
  inverse 1 (÷1) et 3 (÷2). Lecture attendue au palier : au mieux « non tranché : compromis
  établi » pour les paires D2 (`mix248-prop-rs`, `mix248-equi-rs`, `mix248-prop-b-rs` atteignent
  80 % à ÷1 et ÷3 avec 8 et 22 rafales), « puissance insuffisante » pour les paires D3. Un
  « P1 sert mieux » ou un « le multiplexage suffit » exigerait que l'une des émissions soit devant
  en valeur à TOUTES les résolutions, ce que la simulation ne montre pour aucune paire.
- *Corrections de l'amendement 3* : « Palier minimal […] 3 rafales à chaque taille (57 états), qui
  décide ÷1 pour les trois paires D2 » est **faux** : à 3 rafales, la puissance à ÷1 est 0,45 pour
  `mix248-prop-rs` (T) et le seuil structurel (4 rafales selon le §8.8) n'est pas atteint ; seule
  `mix248-equi-rs` y est décidable (80 % à 3 rafales). « Les autres paires D2 deviennent décidables
  à ÷1 et ÷3 avec ces répétitions » ne valait qu'au seuil de 50 %.

## 7. Campagnes

Générées par un script hors dépôt à partir d'une même liste de conditions (relecture du
2026-12-02) ; `vqlab validate` vérifie chacune (contrôle Haar 8 bits compris).

| Fichier | Écran | Tenue | Tour | Contenu |
|---|---|---|---|---|
| `comparaison_p1_sim.json` (`comparaison-p1-sim-2`) | 1920 × 1080 à 60 Hz (simulé) | 4 (15 états/s) | 24,6 s | aplats ; non codées 0,4 s : binaire c1, c2, c3, c4, c8 ; PAM-4 c1, c2, c4 ; PAM-8 c4 ; P0 c1, c2 ; P1 D2 c1, c1 forts, c2 ; P1 D3 c1 (défaut, excursion, forts, fins) ; codées RS(255,191) 1,2 s : binaire c2, c3, c4, c8 ; PAM-4 c2, c4 ; PAM-8 c4 ; P0 c1, c2 ; P1 D2 c1, c2 ; P1 D3 c1, c1 forts, c1 fins |
| `comparaison_p1_ecranA.json` et `_inverse.json` | A : 3200 × 2000 à 120 Hz | **8 (15,00 états/s)** | 22,4 s | aplats, mire, échelon 0,8 s ; mêmes familles + binaire c6, PAM-4 c3, P1 D3 c2 (et codé) ; codées 0,8 s ; ordre des conditions de données renversé dans `_inverse` |
| `comparaison_p1_ecranB.json` et `_inverse.json` | B : 1920 × 1080 à 74,973 Hz | **5 (14,99 états/s)** | 22,4 s | mêmes conditions que A |
| `seance1/modulations_ecran{A,B}.json` et `_inverse.json` (générées par `research/lab/tools/seance1/gen_campaigns.py`) | A et B | 8 / 5 | 11,8 s | aplats ; non codées `bin-c1/c2/c4`, `pam4-c2/c4`, `pam8-c4`, `p0-c2`, `p1d2-c1` (défaut, forts), `p1d2-c2`, `p1d3-c1` (défaut, fins), témoins `mix248-prop`, `mix248-equi`, `mix1248-prop` ; codées RS(255,191) `bin-c2/c3/c4/c8-rs`, `pam4-c4-rs`, `p0-c2-rs`, `p1d2-c1/c2-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix1248-prop-rs` (28 conditions de données de 0,4 s : rafale 4K de 386 images, 2,98 Gio ; pour faire place aux témoins, `pam4-c2-rs`, `p0-c1-rs`, `pam4-c3`, `bin-c3` et `p0-c1` ont été retirées le 2026-12-02, PLAN_EXPERIENCES.md §(d)) |
| `seance1/multirecepteurs_ecran{A,B}.json` et `_inverse.json` (même générateur, 2026-12-03) | A et B | 8 / 5 | 11,4 s | verdict multi-récepteurs (amendements 3 et 4 du §6.1) : les seules émissions des paires `p1d2-c2-rs`, `mix248-prop-rs`, `mix248-equi-rs`, `mix248-prop-b-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`, `mix1248-prop-rs` et les références `bin-c4-rs`, `bin-c8-rs`, paramètres identiques à `modulations_ecran*.json`, sans aplats, **19 états par condition** (171 états ; rafale 4K de 374 images, 2,89 Gio) ; étapes `A-m*` / `B-m*` à répéter (`plan.tsv`, colonnes `repetitions_s1` et `repetitions`) ; répétition N ≥ 2 : variante `repetitions/multirecepteurs_ecran{A,B}[_inverse]_rNN.json` (mêmes conditions, graine `graine × 100 + N`, amendement 5) |

Variantes d'amplitude Haar (toutes sous la contrainte d'excursion [0, 1], toutes résolues en 8
bits) : défaut (DOSSIER : B 0,30 / 0,70, a 0,055 / 0,025 / 0,0125), « excursion » (B 0,2775 /
0,7225, mêmes a : parcourt exactement [0, 1]), « forts » (B 0,4 / 0,6, a 0,055 / 0,045 / 0,03),
« fins » (B 0,45 / 0,55, a 0,05 / 0,05 / 0,05 : énergie maximale dans les étages fins), P1 D2
« forts » (B 0,4 / 0,6, a 0,07 / 0,06). Toutes les conditions Haar : 8 niveaux de pilotes
linéaires.

Correction de relecture : l'ancienne campagne A affichait 30 états/s (tenue 4 à 120 Hz) pour une
caméra à 30 i/s, régime que RESONANCE.md §5.2 interdit (« jamais f_états ≥ f_caméra ») : chaque
état n'y était vu qu'une fois et la bande de mélange de l'obturateur déroulant y était verrouillée
en phase ; en simulation de ce régime, `fraction_states_clean` valait 0,000 pour toutes les
conditions de données. Les campagnes A et B affichent désormais 15 états/s, comme la campagne
simulée qui a servi à valider la chaîne (deux images par état à 30 i/s).

Procédure matérielle (à faire avec l'utilisateur ; le labo ne présuppose aucun canal de retour) :

1. Caméra **à 30 i/s, pose ≤ 31 ms** à 120 Hz (RESONANCE.md §5.1 : à 15 états/s et 30 i/s,
   `E_max = T_s − T_c − τ` = 66,7 − 33,3 − 2 ≈ 31 ms pour une pose propre garantie par état ;
   viser 10 ms ou moins pour en garantir davantage), pose et ISO manuels confirmés
   (`settings_confirmed` vrai, sinon refaire la rafale).
2. Afficher `comparaison_p1_ecranA.json` avec `lab-tx` (journal `--log`) ; filmer en paysage
   au moins un tour complet (≥ 23 s) en 3840 × 2160 puis en 1920 × 1080 à la même distance.
3. Recommencer avec `comparaison_p1_ecranA_inverse.json` (ordre renversé) : deux tours au
   total, un par ordre.
4. Avant toute séance : `vqlab validate` et une simulation au régime réel
   (`vqlab simulate campaigns/comparaison_p1_ecranA.json --screen 3200x2000 --refresh 120
   --channel typical --sensor 1920x1080 --fps 30 --frames 700` puis `analyze`) : vérifier
   `fraction_states_clean` proche de 1 avant de filmer.

```sh
vqlab analyze <jeu_4k> --campaign campaigns/comparaison_p1_ecranA.json --txlog tx_log.jsonl --out resA_4k/
vqlab multires <jeu_4k> --campaign campaigns/comparaison_p1_ecranA.json --out mrA_4k/
vqlab analyze <jeu_1080> --campaign campaigns/comparaison_p1_ecranA.json --out resA_1080/
```

et comparer `mrA_4k/x2` à `resA_1080` pour recaler le rejeu (§5). Rendu à 3200 × 2000 BGRA de
l'ancienne campagne (`vqlab --threads 8 bench-render … --states 20 --format bgra`, machine
partagée) : Haar 1 px 57 à 85 états/s, Haar 2 px 123 à 181, binaire 1 px 125,7 ; la campagne A
demande désormais 15 états/s.

## 8. Comparaison en SIMULATION (aucune conclusion physique)

Refaite le 2026-12-02 après la relecture du labo, avec la chaîne corrigée (pureté des règles,
débits par occurrence d'affichage, rejeu en lumière linéaire) et la campagne
`comparaison-p1-sim-2` (§7) : les chiffres de la version précédente de ce paragraphe (campagne
`comparaison-p1-sim`, rejeu dans le domaine des codes, 66 blocs par condition codée) sont
**retirés**. Binaire `D:/dev/VORQALUX/.target/lab/release/vqlab.exe`, jeux et scripts hors dépôt
dans `D:/dev/VORQALUX/work/lab/corrections/` (`run_sweeps.sh`, `run_calib.sh`, `run_dd.sh`,
tableaux par `tables.py`), régénérables à l'identique (simulation déterministe) :

```sh
vqlab simulate campaigns/comparaison_p1_sim.json --out s1440 --screen 1920x1080 --refresh 60 \
      --channel typical --sensor 2560x1440 --fps 30 --frames 740        # idem s4k 3840x2160, s960 1706x960,
                                                                         # s720 1280x720, s480 854x480, s360 640x360
vqlab analyze s1440 --campaign campaigns/comparaison_p1_sim.json --out r_s1440   # idem pour chaque jeu
vqlab multires s1440 --campaign campaigns/comparaison_p1_sim.json --out mr1440 --factors 1,1.5,2,3,4
vqlab multires s4k --campaign campaigns/comparaison_p1_sim.json --out mr4k --factors 1,1.5,3 --sigma 0.5 --noise 0
```

740 images = un tour (24,6 s) : chaque condition de données est affichée une fois, 6 états
(0,4 s) pour les conditions non codées, 18 états (1,2 s) pour les codées, soit 198 à 13 140 blocs
affichés par condition codée. Canal `typical` : flou 1 pixel capteur, vignettage, reflets,
obturateur déroulant (lecture 20 ms, pose 1/120 s), pertes d'images. Images identifiées : 740 /
740 en 3840 × 2160, 2560 × 1440 et 1706 × 960 ; 718 en 1280 × 720 ; 478 en 854 × 480 ; 515 (674
verrouillées) en 640 × 360 : à basse résolution, l'identification (marqueurs, en-têtes, règle)
compte dans les pertes, pour toutes les modulations à la fois.

### 8.1 Par étage, capteur 2560 × 1440 (`r_s1440/stages.csv`)

| Condition | Étage (bloc) | SER | I (bit) | gain | RSB |
|---|---|---|---|---|---|
| `p1d3-c1` | B (8 px) | 0 | 1,000 | 0,81 | 16,0 dB |
| | E1 (4 px) | 7,4·10⁻⁴ | 0,996 | 0,59 | 8,3 dB |
| | E2 (2 px) | 0,306 | 0,156 | 0,29 | −9,6 dB |
| | E3 (1 px) | 0,480 | 0,002 | 0,06 | −29,1 dB |
| `p1d3-c1-forts` | E2 (2 px) | 0,160 | 0,436 | 0,29 | −1,2 dB |
| `p1d3-c1-fins` | B (8 px) | 1,9·10⁻² | 0,934 | 0,80 | 6,6 dB |
| | E2 (2 px) | 0,104 | 0,616 | 0,29 | 1,2 dB |
| | E3 (1 px) | 0,416 | 0,032 | 0,06 | −13,5 dB |
| `p1d2-c1-forts` | E1 (2 px) | 7,1·10⁻² | 0,736 | 0,35 | 2,7 dB |

Le gain par étage (transfert de contraste à l'échelle du bloc) ne dépend que de la taille du
bloc (0,29 à 2 px dans les trois variantes D3) : seule l'amplitude émise change le RSB. En
3840 × 2160, `p1d3-c1-fins` a E2 à 0,976 bit (SER 4,7·10⁻³) et E3 à 0,238 bit.

### 8.2 Simulations directes à six résolutions de réception (référence de ce paragraphe)

Même émission, six capteurs simulés directement (pas de rejeu) : c'est la seule base validée de
la comparaison multi-récepteurs.

##### Simulations directes : information (Kio/s)

| Condition | 3840 × 2160 | 2560 × 1440 | 1706 × 960 | 1280 × 720 | 854 × 480 | 640 × 360 |
|---|---|---|---|---|---|---|
| `bin-c1` | 1 541,0 | 612,0 | 226,0 | 80,5 | 0,5 | 0,0 |
| `bin-c2` | 682,1 | 626,0 | 276,5 | 100,0 | 11,3 | 7,6 |
| `bin-c3` | 302,5 | 302,5 | 268,2 | 120,7 | 32,1 | 9,4 |
| `bin-c4` | 170,5 | 170,5 | 169,3 | 115,0 | 35,5 | 11,1 |
| `bin-c8` | 42,6 | 42,6 | 42,5 | 40,3 | 20,3 | 19,1 |
| `pam4-c1` | 1 169,8 | 461,6 | 177,5 | 88,2 | 26,6 | 8,9 |
| `pam4-c2` | 1 107,1 | 677,2 | 236,8 | 118,6 | 34,2 | 3,0 |
| `pam4-c4` | 341,1 | 332,0 | 249,3 | 135,7 | 12,6 | 4,7 |
| `pam8-c4` | 495,4 | 450,2 | 282,7 | 162,4 | 27,1 | 11,1 |
| `p0-c1` | 1 093,2 | 578,0 | 245,8 | 125,9 | 40,5 | 19,1 |
| `p0-c2` | 682,0 | 467,9 | 221,1 | 133,2 | 36,2 | 13,4 |
| `p1d2-c1` | 756,5 | 375,9 | 203,5 | 98,6 | 9,7 | 3,1 |
| `p1d2-c1-forts` | 1 197,8 | 617,4 | 250,9 | 92,7 | 19,3 | 11,0 |
| `p1d2-c2` | 602,4 | 285,6 | 154,8 | 49,5 | 0,5 | 0,0 |
| `p1d3-c1` | 427,4 | 253,0 | 140,6 | 72,9 | 32,1 | 8,8 |
| `p1d3-c1-excursion` | 415,1 | 256,3 | 136,0 | 73,6 | 18,9 | 8,3 |
| `p1d3-c1-forts` | 831,9 | 412,5 | 170,7 | 83,3 | 25,4 | 10,3 |
| `p1d3-c1-fins` | 1 155,5 | 547,4 | 172,6 | 70,3 | 9,4 | 2,2 |

##### Simulations directes : `utile_final`

`utile_final` en Kio/s ; entre parenthèses blocs uniques vérifiés / blocs affichés, puis l'intervalle de Wilson à 95 % converti en Kio/s.

| Condition | 3840 × 2160 | 2560 × 1440 | 1706 × 960 | 1280 × 720 | 854 × 480 | 640 × 360 |
|---|---|---|---|---|---|---|
| `bin-c2-rs` | 498,5 (3276/3276, [498,0 ; 498,5]) | 1,1 (7/3276, [0,5 ; 2,2]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) |
| `bin-c3-rs` | 216,7 (1424/1440, [215,2 ; 217,6]) | 216,7 (1424/1440, [215,2 ; 217,6]) | 0,2 (1/1440, [0,0 ; 0,9]) | 0,0 (0/1440, [0,0 ; 0,6]) | 0,0 (0/1360, [0,0 ; 0,6]) | 0,0 (0/1280, [0,0 ; 0,7]) |
| `bin-c4-rs` | 123,3 (810/810, [122,7 ; 123,3]) | 123,3 (810/810, [122,7 ; 123,3]) | 123,3 (810/810, [122,7 ; 123,3]) | 0,3 (2/810, [0,1 ; 1,1]) | 0,0 (0/630, [0,0 ; 0,7]) | 0,0 (0/810, [0,0 ; 0,6]) |
| `bin-c8-rs` | 30,1 (198/198, [29,6 ; 30,1]) | 30,1 (198/198, [29,6 ; 30,1]) | 26,8 (176/198, [25,2 ; 27,9]) | 21,9 (144/198, [19,9 ; 23,6]) | 7,9 (52/198, [6,2 ; 9,9]) | 0,0 (0/198, [0,0 ; 0,6]) |
| `p0-c1-rs` | 498,5 (3276/13140, [483,9 ; 513,5]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/10950, [0,0 ; 0,7]) | 0,0 (0/10950, [0,0 ; 0,7]) |
| `p0-c2-rs` | 498,5 (3276/3276, [498,0 ; 498,5]) | 123,3 (810/3276, [116,1 ; 130,8]) | 108,2 (711/3276, [101,3 ; 115,4]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) |
| `p1d2-c1-rs` | 224,3 (1474/13140, [213,8 ; 235,3]) | 123,3 (810/13140, [115,3 ; 131,7]) | 81,1 (533/13140, [74,6 ; 88,1]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/13140, [0,0 ; 0,6]) |
| `p1d2-c2-rs` | 123,6 (812/3276, [116,3 ; 131,1]) | 123,3 (810/3276, [116,1 ; 130,8]) | 26,6 (175/3276, [23,0 ; 30,7]) | 19,0 (125/3276, [16,0 ; 22,6]) | 1,1 (7/3276, [0,5 ; 2,2]) | 0,0 (0/3276, [0,0 ; 0,6]) |
| `p1d3-c1-fins-rs` | 498,5 (3276/13140, [483,9 ; 513,5]) | 112,3 (738/13140, [104,7 ; 120,4]) | 74,7 (491/13140, [68,5 ; 81,5]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/12410, [0,0 ; 0,6]) | 0,0 (0/13140, [0,0 ; 0,6]) |
| `p1d3-c1-forts-rs` | 338,3 (2223/13140, [325,7 ; 351,3]) | 123,3 (810/13140, [115,3 ; 131,7]) | 64,8 (426/13140, [59,0 ; 71,2]) | 12,2 (80/13140, [9,8 ; 15,1]) | 0,0 (0/12410, [0,0 ; 0,6]) | 0,0 (0/12410, [0,0 ; 0,6]) |
| `p1d3-c1-rs` | 123,3 (810/13140, [115,3 ; 131,7]) | 123,3 (810/13140, [115,3 ; 131,7]) | 30,0 (197/13140, [26,1 ; 34,4]) | 25,1 (165/13140, [21,6 ; 29,2]) | 0,9 (5/11680, [0,4 ; 2,0]) | 0,0 (0/13140, [0,0 ; 0,6]) |
| `pam4-c2-rs` | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/5475, [0,0 ; 0,7]) | 0,0 (0/6570, [0,0 ; 0,6]) |
| `pam4-c4-rs` | 249,3 (1638/1638, [248,7 ; 249,3]) | 245,2 (1611/1638, [243,3 ; 246,4]) | 0,0 (0/1638, [0,0 ; 0,6]) | 0,0 (0/1638, [0,0 ; 0,6]) | 0,0 (0/1638, [0,0 ; 0,6]) | 0,0 (0/1638, [0,0 ; 0,6]) |
| `pam8-c4-rs` | 344,7 (2265/2448, [340,6 ; 348,3]) | 0,0 (0/2448, [0,0 ; 0,6]) | 0,0 (0/2448, [0,0 ; 0,6]) | 0,0 (0/2176, [0,0 ; 0,7]) | 0,0 (0/2040, [0,0 ; 0,7]) | 0,0 (0/2176, [0,0 ; 0,7]) |

Frontière de Pareto sur les valeurs : `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c2-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`.

Frontière prudente (dominance seulement à intervalles disjoints quelque part et jamais significativement pire ailleurs) : `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c2-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`.

- `bin-c2-rs` : dominée par `p0-c2-rs`, `p1d3-c1-fins-rs` ; significativement par `p0-c2-rs`, `p1d3-c1-fins-rs`.
- `bin-c3-rs` : dominée par aucune ; significativement par `pam4-c4-rs`.
- `p0-c1-rs` : dominée par `bin-c2-rs`, `p0-c2-rs`, `p1d3-c1-fins-rs` ; significativement par `p0-c2-rs`, `p1d3-c1-fins-rs`.
- `p1d2-c1-rs` : dominée par `p0-c2-rs` ; significativement par `p0-c2-rs`, `p1d3-c1-fins-rs`.
- `p1d3-c1-fins-rs` : dominée par `p0-c2-rs` ; significativement par `p0-c2-rs`.
- `pam4-c2-rs` : dominée par `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c1-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`, `pam8-c4-rs` ; significativement par `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c1-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`, `pam8-c4-rs`.
- `pam8-c4-rs` : dominée par `bin-c2-rs`, `p0-c1-rs`, `p0-c2-rs`, `p1d3-c1-fins-rs` ; significativement par `bin-c2-rs`, `p0-c1-rs`, `p0-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`.

### 8.3 Rejeu réduit : validation (§5)

Écart d'information du rejeu de 2560 × 1440 à la simulation directe de même taille, par réglage
(« k/n conditions à ± 10 % ») :

- srgb σ 0,8 bruit 1 : ÷1,5 : -22,1 % (`pam4-c2`) à 14,1 % (`p1d3-c1-forts`) ; 30/32 conditions à ± 10 % ; ÷2 : 5,2 % (`bin-c8`) à 66,5 % (`p1d2-c2`) ; 2/32 conditions à ± 10 % ; ÷3 : -81,2 % (`p1d2-c2`) à 3 895,7 % (`bin-c1`) ; 1/32 conditions à ± 10 % ; ÷4 : -97,1 % (`pam4-c2`) à 12 078,9 % (`bin-c1`) ; 1/31 conditions à ± 10 %.
- srgb σ 0 bruit 0 : ÷1,5 : 0,3 % (`bin-c8`) à 134,7 % (`p1d3-c1-fins`) ; 4/32 conditions à ± 10 % ; ÷2 : 5,7 % (`bin-c8`) à 388,0 % (`p1d3-c1-fins`) ; 1/32 conditions à ± 10 % ; ÷3 : 93,2 % (`bin-c8`) à 31 466,7 % (`bin-c1`) ; 0/32 conditions à ± 10 % ; ÷4 : 15,7 % (`bin-c8`) à 221 280,0 % (`bin-c1`) ; 0/31 conditions à ± 10 %.
- codes σ 0,8 bruit 1 (domaine d'avant la relecture) : ÷1,5 : -7,3 % (`pam4-c1`) à 16,4 % (`p1d3-c1-fins`) ; 30/32 conditions à ± 10 % ; ÷2 : 5,7 % (`bin-c8`) à 115,3 % (`p1d2-c2`) ; 1/32 conditions à ± 10 % ; ÷3 : 9,4 % (`pam4-c2`) à 1 081,8 % (`p1d2-c2`) ; 1/32 conditions à ± 10 % ; ÷4 : -49,9 % (`pam4-c4`) à 6 140,6 % (`bin-c1`) ; 0/31 conditions à ± 10 %.
- srgb σ 1,2 bruit 1,5 : ÷2 : -95,3 % (`p1d2-c2`) à -11,3 % (`bin-c8`) ; 0/32 conditions à ± 10 % ; ÷3 : -96,2 % (`pam4-c2`) à 821,2 % (`bin-c1`) ; 1/32 conditions à ± 10 % ; ÷4 : -74,5 % (`p1d3-c1-fins`) à -3,9 % (`bin-c8-rs`) ; 2/30 conditions à ± 10 %.
- srgb σ 1,6 bruit 1,5 : ÷2 : -96,4 % (`p1d2-c2`) à -45,9 % (`bin-c8`) ; 0/32 conditions à ± 10 % ; ÷3 : -100,0 % (`p0-c1`) à -100,0 % (`p1d3-c1-rs`) ; 0/16 conditions à ± 10 % ; ÷4 : -100,0 % (`p0-c1`) à -100,0 % (`p1d3-c1-rs`) ; 0/15 conditions à ± 10 %.
- srgb σ 2,0 bruit 1,5 : ÷2 : -100,0 % (`p1d2-c2`) à -41,6 % (`bin-c8`) ; 0/32 conditions à ± 10 % ; ÷3 : -100,0 % (`p0-c1`) à -100,0 % (`p1d3-c1-rs`) ; 0/16 conditions à ± 10 % ; ÷4 : -100,0 % (`p0-c1`) à -100,0 % (`p1d3-c1-rs`) ; 0/15 conditions à ± 10 %.

Détail du réglage par défaut (`--tone srgb --sigma 0.8 --noise 1`) :

##### Rejeu de 2560 × 1440 (srgb σ 0,8 bruit 1) contre simulation directe

Écart relatif d'information (rejeu / direct − 1) et `utile_final` direct → rejeu (Kio/s).

| Condition | ÷1,5 (960) | ÷2 (720) | ÷3 (480) | ÷4 (360) |
|---|---|---|---|---|
| `bin-c1` | -6,3 % | +30,3 % | +3 895,7 % | +12 078,9 % |
| `bin-c2` | -7,1 % | +20,0 % | +51,2 % | +44,1 % |
| `bin-c3` | -3,0 % | +51,7 % | +96,1 % | +89,3 % |
| `bin-c4` | +0,8 % | +25,3 % | +170,0 % | -31,9 % |
| `bin-c8` | +0,3 % | +5,2 % | +10,6 % | -47,2 % |
| `pam4-c1` | -6,8 % | +26,0 % | +71,0 % | -51,4 % |
| `pam4-c2` | -22,1 % | +38,9 % | +115,4 % | -97,1 % |
| `pam4-c4` | -2,9 % | +23,6 % | +155,0 % | +10,1 % |
| `pam8-c4` | -4,4 % | +19,3 % | -3,6 % | -40,0 % |
| `p0-c1` | -2,7 % | +27,9 % | +69,1 % | -24,6 % |
| `p0-c2` | -0,1 % | +21,8 % | +64,6 % | -34,5 % |
| `p1d2-c1` | +1,2 % | +25,4 % | +50,6 % | +32,8 % |
| `p1d2-c1-forts` | +1,4 % | +28,6 % | +79,2 % | -36,9 % |
| `p1d2-c2` | -3,1 % | +66,5 % | -81,2 % | - |
| `p1d3-c1` | -2,0 % | +37,0 % | +28,9 % | -23,0 % |
| `p1d3-c1-excursion` | -4,5 % | +26,7 % | +49,0 % | -28,5 % |
| `p1d3-c1-forts` | +14,1 % | +44,2 % | +100,8 % | +16,6 % |
| `p1d3-c1-fins` | -8,9 % | +24,8 % | +813,8 % | +54,4 % |
| `bin-c2-rs` | -6,3 % ; 0,0 → 0,0 | +26,2 % ; 0,0 → 0,0 | +108,2 % ; 0,0 → 0,0 | -25,2 % ; 0,0 → 0,0 |
| `bin-c3-rs` | -2,5 % ; 0,2 → 0,0 | +25,8 % ; 0,0 → 0,0 | +94,7 % ; 0,0 → 0,0 | -42,7 % ; 0,0 → 0,0 |
| `bin-c4-rs` | +1,2 % ; 123,3 → 123,3 | +15,2 % ; 0,3 → 50,2 | +39,8 % ; 0,0 → 0,0 | -10,7 % ; 0,0 → 0,0 |
| `bin-c8-rs` | -3,3 % ; 26,8 → 26,8 | +9,2 % ; 21,9 → 23,7 | +25,9 % ; 7,9 → 9,9 | -34,3 % ; 0,0 → 1,8 |
| `p0-c1-rs` | -5,2 % ; 0,0 → 0,0 | +29,4 % ; 0,0 → 0,0 | +63,0 % ; 0,0 → 0,0 | -18,2 % ; 0,0 → 0,0 |
| `p0-c2-rs` | +0,4 % ; 108,2 → 94,0 | +22,4 % ; 0,0 → 0,0 | +66,9 % ; 0,0 → 0,0 | -40,1 % ; 0,0 → 0,0 |
| `p1d2-c1-rs` | -2,8 % ; 81,1 → 30,1 | +30,7 % ; 0,0 → 0,0 | +66,1 % ; 0,0 → 0,0 | -5,5 % ; 0,0 → 0,0 |
| `p1d2-c2-rs` | -1,6 % ; 26,6 → 26,8 | +34,0 % ; 19,0 → 23,0 | +64,8 % ; 1,1 → 11,0 | -20,7 % ; 0,0 → 0,0 |
| `p1d3-c1-fins-rs` | +1,0 % ; 74,7 → 62,2 | +32,6 % ; 0,0 → 0,2 | +85,0 % ; 0,0 → 0,0 | +45,7 % ; 0,0 → 0,0 |
| `p1d3-c1-forts-rs` | +4,2 % ; 64,8 → 43,7 | +50,7 % ; 12,2 → 20,7 | +107,3 % ; 0,0 → 0,9 | -10,2 % ; 0,0 → 0,0 |
| `p1d3-c1-rs` | +2,8 % ; 30,0 → 30,1 | +36,4 % ; 25,1 → 30,1 | +93,9 % ; 0,9 → 14,6 | -24,3 % ; 0,0 → 0,0 |
| `pam4-c2-rs` | -5,3 % ; 0,0 → 0,0 | +27,1 % ; 0,0 → 0,0 | +110,0 % ; 0,0 → 0,0 | -32,0 % ; 0,0 → 0,0 |
| `pam4-c4-rs` | -1,8 % ; 0,0 → 0,0 | +21,9 % ; 0,0 → 0,0 | +63,1 % ; 0,0 → 0,0 | -32,1 % ; 0,0 → 0,0 |
| `pam8-c4-rs` | -8,1 % ; 0,0 → 0,0 | +22,2 % ; 0,0 → 0,0 | +43,0 % ; 0,0 → 0,0 | -40,9 % ; 0,0 → 0,0 |

÷1,5 : écart d'information de -22,1 % (`pam4-c2`) à 14,1 % (`p1d3-c1-forts`) ; 30/32 conditions à ± 10 %.

÷2 : écart d'information de 5,2 % (`bin-c8`) à 66,5 % (`p1d2-c2`) ; 2/32 conditions à ± 10 %.

÷3 : écart d'information de -81,2 % (`p1d2-c2`) à 3 895,7 % (`bin-c1`) ; 1/32 conditions à ± 10 %.

÷4 : écart d'information de -97,1 % (`pam4-c2`) à 12 078,9 % (`bin-c1`) ; 1/31 conditions à ± 10 %.

Rejeu de 3840 × 2160 (`--sigma 0.5 --noise 0`) contre les simulations directes : ÷1,5 contre
2560 × 1440, écart de −0,0 à +44,6 %, 12/32 conditions à ± 10 %, et `utile_final` faux
(`bin-c2-rs` 498,5 Kio/s en rejeu contre 1,1 en direct, `pam8-c4-rs` 37,1 contre 0) ; ÷3 contre
1280 × 720, 1/32 à ± 10 %, `bin-c4-rs` 123,3 contre 0,3.

Lecture : **seul le facteur ÷1,5 est validé, et sur l'information seulement** (30/32 conditions à
± 10 % avec σ 0,8 et bruit 1, en lumière linéaire comme dans l'ancien domaine des codes) ;
`utile_final` y diffère encore pour plusieurs Haar codés (`p1d2-c1-rs` 81,1 en direct contre 30,1
en rejeu). Aucun réglage unique (σ, bruit) ne ramène ÷2, ÷3, ÷4 à ± 10 % pour toutes les
modulations : σ 0,8 est trop optimiste (+5 à +67 % à ÷2), σ 1,2 trop pessimiste (−11 à −95 %),
σ ≥ 1,6 fait perdre le verrouillage des marqueurs à ÷3 et ÷4. Le modèle « flou gaussien + bruit blanc sur l'image
réduite » ne reproduit pas un capteur moins défini du simulateur ; les colonnes ÷2 à ÷4 des
rejeux ci-dessous sont **non validées** et ne servent qu'à illustrer l'outil.

### 8.4 Rejeux réduits (illustration ; ÷2 à ÷4 non validés)

##### `utile_final`, 2560 × 1440 rejoué (srgb, σ 0,8, bruit 1) : SIMULATION

`utile_final` en Kio/s ; entre parenthèses blocs uniques vérifiés / blocs affichés, puis l'intervalle de Wilson à 95 % converti en Kio/s.

| Condition | ÷1 | ÷1,5 | ÷2 | ÷3 | ÷4 |
|---|---|---|---|---|---|
| `bin-c2-rs` | 1,1 (7/3276, [0,5 ; 2,2]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3094, [0,0 ; 0,6]) |
| `bin-c3-rs` | 216,7 (1424/1440, [215,2 ; 217,6]) | 0,0 (0/1440, [0,0 ; 0,6]) | 0,0 (0/1440, [0,0 ; 0,6]) | 0,0 (0/1360, [0,0 ; 0,6]) | 0,0 (0/1280, [0,0 ; 0,7]) |
| `bin-c4-rs` | 123,3 (810/810, [122,7 ; 123,3]) | 123,3 (810/810, [122,7 ; 123,3]) | 50,2 (330/810, [46,1 ; 54,4]) | 0,0 (0/675, [0,0 ; 0,7]) | 0,0 (0/630, [0,0 ; 0,7]) |
| `bin-c8-rs` | 30,1 (198/198, [29,6 ; 30,1]) | 26,8 (176/198, [25,2 ; 27,9]) | 23,7 (156/198, [21,9 ; 25,3]) | 9,9 (65/198, [8,0 ; 11,9]) | 1,8 (12/198, [1,1 ; 3,1]) |
| `p0-c1-rs` | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/11680, [0,0 ; 0,7]) | 0,0 (0/13140, [0,0 ; 0,6]) |
| `p0-c2-rs` | 123,3 (810/3276, [116,1 ; 130,8]) | 94,0 (618/3276, [87,6 ; 100,9]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) | 0,0 (0/3276, [0,0 ; 0,6]) |
| `p1d2-c1-rs` | 123,3 (810/13140, [115,3 ; 131,7]) | 30,1 (198/13140, [26,2 ; 34,6]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/13140, [0,0 ; 0,6]) | 0,0 (0/8760, [0,0 ; 0,9]) |
| `p1d2-c2-rs` | 123,3 (810/3276, [116,1 ; 130,8]) | 26,8 (176/3276, [23,2 ; 30,9]) | 23,0 (151/3276, [19,7 ; 26,8]) | 11,0 (72/3276, [8,7 ; 13,8]) | 0,0 (0/3276, [0,0 ; 0,6]) |
| `p1d3-c1-fins-rs` | 112,3 (738/13140, [104,7 ; 120,4]) | 62,2 (409/13140, [56,6 ; 68,5]) | 0,2 (1/13140, [0,0 ; 0,9]) | 0,0 (0/12410, [0,0 ; 0,6]) | 0,0 (0/12410, [0,0 ; 0,6]) |
| `p1d3-c1-forts-rs` | 123,3 (810/13140, [115,3 ; 131,7]) | 43,7 (287/13140, [39,0 ; 49,0]) | 20,7 (136/13140, [17,5 ; 24,5]) | 0,9 (5/11680, [0,4 ; 2,0]) | 0,0 (0/12410, [0,0 ; 0,6]) |
| `p1d3-c1-rs` | 123,3 (810/13140, [115,3 ; 131,7]) | 30,1 (198/13140, [26,2 ; 34,6]) | 30,1 (198/13140, [26,2 ; 34,6]) | 14,6 (85/11680, [11,8 ; 18,0]) | 0,0 (0/13140, [0,0 ; 0,6]) |
| `pam4-c2-rs` | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/5475, [0,0 ; 0,7]) | 0,0 (0/5840, [0,0 ; 0,7]) |
| `pam4-c4-rs` | 245,2 (1611/1638, [243,3 ; 246,4]) | 0,0 (0/1638, [0,0 ; 0,6]) | 0,0 (0/1638, [0,0 ; 0,6]) | 0,0 (0/1638, [0,0 ; 0,6]) | 0,0 (0/1638, [0,0 ; 0,6]) |
| `pam8-c4-rs` | 0,0 (0/2448, [0,0 ; 0,6]) | 0,0 (0/2448, [0,0 ; 0,6]) | 0,0 (0/2176, [0,0 ; 0,7]) | 0,0 (0/2040, [0,0 ; 0,7]) | 0,0 (0/2040, [0,0 ; 0,7]) |

Frontière de Pareto sur les valeurs : `bin-c4-rs`, `bin-c8-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`.

Frontière prudente (dominance seulement à intervalles disjoints quelque part et jamais significativement pire ailleurs) : `bin-c4-rs`, `bin-c8-rs`, `p1d2-c2-rs`, `p1d3-c1-rs`, `pam4-c4-rs`.

- `bin-c2-rs` : dominée par `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs` ; significativement par `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`.
- `bin-c3-rs` : dominée par `pam4-c4-rs` ; significativement par `pam4-c4-rs`.
- `p0-c1-rs` : dominée par `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs` ; significativement par `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`.
- `p0-c2-rs` : dominée par `bin-c4-rs` ; significativement par `bin-c4-rs`.
- `p1d2-c1-rs` : dominée par `bin-c4-rs`, `p0-c2-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs` ; significativement par `bin-c4-rs`, `p0-c2-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`.
- `p1d2-c2-rs` : dominée par `p1d3-c1-rs` ; significativement par aucune.
- `p1d3-c1-fins-rs` : dominée par `bin-c4-rs` ; significativement par `bin-c4-rs`, `p0-c2-rs`.
- `p1d3-c1-forts-rs` : dominée par aucune ; significativement par `bin-c4-rs`.
- `pam4-c2-rs` : dominée par `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs` ; significativement par `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`.
- `pam8-c4-rs` : dominée par `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs` ; significativement par `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`.

##### `utile_final`, 3840 × 2160 rejoué (srgb, σ 0,5, sans bruit) : SIMULATION

`utile_final` en Kio/s ; entre parenthèses blocs uniques vérifiés / blocs affichés, puis l'intervalle de Wilson à 95 % converti en Kio/s.

| Condition | ÷1 | ÷1,5 | ÷3 |
|---|---|---|---|
| `bin-c2-rs` | 498,5 (3276/3276, [498,0 ; 498,5]) | 498,5 (3276/3276, [498,0 ; 498,5]) | 0,0 (0/3276, [0,0 ; 0,6]) |
| `bin-c3-rs` | 216,7 (1424/1440, [215,2 ; 217,6]) | 216,7 (1424/1440, [215,2 ; 217,6]) | 202,4 (1330/1440, [199,1 ; 205,2]) |
| `bin-c4-rs` | 123,3 (810/810, [122,7 ; 123,3]) | 123,3 (810/810, [122,7 ; 123,3]) | 123,3 (810/810, [122,7 ; 123,3]) |
| `bin-c8-rs` | 30,1 (198/198, [29,6 ; 30,1]) | 30,1 (198/198, [29,6 ; 30,1]) | 30,1 (198/198, [29,6 ; 30,1]) |
| `p0-c1-rs` | 498,5 (3276/13140, [483,9 ; 513,5]) | 1,1 (7/13140, [0,5 ; 2,2]) | 0,0 (0/13140, [0,0 ; 0,6]) |
| `p0-c2-rs` | 498,5 (3276/3276, [498,0 ; 498,5]) | 134,8 (886/3276, [127,4 ; 142,5]) | 123,3 (810/3276, [116,1 ; 130,8]) |
| `p1d2-c1-rs` | 224,3 (1474/13140, [213,8 ; 235,3]) | 123,3 (810/13140, [115,3 ; 131,7]) | 123,3 (810/13140, [115,3 ; 131,7]) |
| `p1d2-c2-rs` | 123,6 (812/3276, [116,3 ; 131,1]) | 123,3 (810/3276, [116,1 ; 130,8]) | 61,9 (407/3276, [56,5 ; 67,8]) |
| `p1d3-c1-fins-rs` | 498,5 (3276/13140, [483,9 ; 513,5]) | 119,8 (787/13140, [111,9 ; 128,1]) | 103,3 (679/13140, [96,0 ; 111,2]) |
| `p1d3-c1-forts-rs` | 338,3 (2223/13140, [325,7 ; 351,3]) | 123,3 (810/13140, [115,3 ; 131,7]) | 123,3 (810/13140, [115,3 ; 131,7]) |
| `p1d3-c1-rs` | 123,3 (810/13140, [115,3 ; 131,7]) | 123,3 (810/13140, [115,3 ; 131,7]) | 31,0 (204/13140, [27,1 ; 35,6]) |
| `pam4-c2-rs` | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/6570, [0,0 ; 0,6]) | 0,0 (0/6570, [0,0 ; 0,6]) |
| `pam4-c4-rs` | 249,3 (1638/1638, [248,7 ; 249,3]) | 249,3 (1638/1638, [248,7 ; 249,3]) | 0,0 (0/1638, [0,0 ; 0,6]) |
| `pam8-c4-rs` | 344,7 (2265/2448, [340,6 ; 348,3]) | 37,1 (244/2448, [32,9 ; 41,8]) | 0,0 (0/2448, [0,0 ; 0,6]) |

Frontière de Pareto sur les valeurs : `bin-c2-rs`, `bin-c3-rs`, `p0-c2-rs`.

Frontière prudente (dominance seulement à intervalles disjoints quelque part et jamais significativement pire ailleurs) : `bin-c2-rs`, `bin-c3-rs`, `p0-c2-rs`.

- `bin-c4-rs` : dominée par `bin-c3-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d3-c1-forts-rs` ; significativement par `bin-c3-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d3-c1-forts-rs`.
- `bin-c8-rs` : dominée par `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs` ; significativement par `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`.
- `p0-c1-rs` : dominée par `bin-c2-rs`, `p0-c2-rs`, `p1d3-c1-fins-rs` ; significativement par `bin-c2-rs`, `p0-c2-rs`, `p1d3-c1-fins-rs`.
- `p1d2-c1-rs` : dominée par `p0-c2-rs`, `p1d3-c1-forts-rs` ; significativement par `bin-c3-rs`, `p0-c2-rs`, `p1d3-c1-forts-rs`.
- `p1d2-c2-rs` : dominée par `bin-c3-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d3-c1-forts-rs` ; significativement par `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`.
- `p1d3-c1-fins-rs` : dominée par `p0-c2-rs` ; significativement par `p0-c2-rs`.
- `p1d3-c1-forts-rs` : dominée par `p0-c2-rs` ; significativement par `p0-c2-rs`.
- `p1d3-c1-rs` : dominée par `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-forts-rs` ; significativement par `bin-c3-rs`, `bin-c4-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`.
- `pam4-c2-rs` : dominée par `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c1-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`, `pam8-c4-rs` ; significativement par `bin-c2-rs`, `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p0-c1-rs`, `p0-c2-rs`, `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`, `p1d3-c1-rs`, `pam4-c4-rs`, `pam8-c4-rs`.
- `pam4-c4-rs` : dominée par `bin-c2-rs` ; significativement par `bin-c2-rs`.
- `pam8-c4-rs` : dominée par `bin-c2-rs`, `p0-c2-rs`, `p1d3-c1-fins-rs` ; significativement par `bin-c2-rs`, `p0-c2-rs`, `p1d3-c1-fins-rs`, `p1d3-c1-forts-rs`.

Le balayage 4K rejoué (non validé au-delà de ÷1) donne une frontière `bin-c2-rs`, `bin-c3-rs`,
`p0-c2-rs` : **`p1d2-c2-rs` y est dominée** (par `bin-c3-rs` notamment, comme l'avait relevé la
relecture sur l'ancien balayage), de même que `p1d3-c1-rs`.

### 8.5 Décodeurs à seuils adaptés aux données (§6, règle 5)

##### Décodeurs nominaux contre `binary_dd` / `pam_dd`, 2560 × 1440 direct : SIMULATION

| Condition | SER nominal → adapté | information (Kio/s) | `utile_final` (Kio/s) |
|---|---|---|---|
| `bin-c1` (binary_dd) | 2.731e-01 → 2.779e-01 | 612,0 → 612,0 | - |
| `bin-c2` (binary_dd) | 3.200e-02 → 3.708e-02 | 626,0 → 626,0 | - |
| `bin-c3` (binary_dd) | 3.000e-06 → 3.000e-06 | 302,5 → 302,5 | - |
| `bin-c4` (binary_dd) | 0.000e+00 → 0.000e+00 | 170,5 → 170,5 | - |
| `bin-c8` (binary_dd) | 0.000e+00 → 0.000e+00 | 42,6 → 42,6 | - |
| `pam4-c1` (pam_dd) | 5.986e-01 → 6.410e-01 | 461,6 → 461,6 | - |
| `pam4-c2` (pam_dd) | 3.470e-01 → 4.638e-01 | 677,2 → 677,2 | - |
| `pam4-c4` (pam_dd) | 1.694e-02 → 2.355e-02 | 332,0 → 332,0 | - |
| `pam8-c4` (pam_dd) | 1.243e-01 → 2.010e-01 | 450,2 → 450,2 | - |
| `bin-c2-rs` (binary_dd) | 3.219e-02 → 3.725e-02 | 626,2 → 626,2 | 1,1 → 0,0 |
| `bin-c3-rs` (binary_dd) | 6.000e-06 → 6.000e-06 | 299,7 → 299,7 | 216,7 → 216,7 |
| `bin-c4-rs` (binary_dd) | 0.000e+00 → 0.000e+00 | 170,5 → 170,5 | 123,3 → 123,3 |
| `bin-c8-rs` (binary_dd) | 0.000e+00 → 0.000e+00 | 42,6 → 42,6 | 30,1 → 30,1 |
| `pam4-c2-rs` (pam_dd) | 3.469e-01 → 4.617e-01 | 677,4 → 677,4 | 0,0 → 0,0 |
| `pam4-c4-rs` (pam_dd) | 1.686e-02 → 2.343e-02 | 331,9 → 331,9 | 245,2 → 213,4 |
| `pam8-c4-rs` (pam_dd) | 1.241e-01 → 1.883e-01 | 450,4 → 450,4 | 0,0 → 0,0 |

Les seuils de Lloyd-Max sur les valeurs souples **dégradent** légèrement le binaire et le PAM en
simulation (SER plus élevé partout où il n'est pas nul, `pam4-c4-rs` 245,2 → 213,4 Kio/s ;
l'information, calculée sur la valeur souple, ne change pas) : l'égalisation par les pilotes est
déjà bien centrée sur ce canal, et des k-moyennes sur des classes de variances inégales décalent
le seuil. L'asymétrie « seuil adapté » ne favorise donc pas Haar ici ; l'effet inverse (décider B
aux centroïdes des pilotes) n'est pas encore mesuré.

### 8.6 Lecture (simulation seulement)

- **Information, par récepteur, au meilleur point de chaque famille (§8.2)** : binaire ou PAM
  devant à 3840 × 2160 (`bin-c1` 1 541,0 contre 1 197,8 pour `p1d2-c1-forts`), 2560 × 1440
  (`pam4-c2` 677,2 contre 617,4, soit −9 %), 1706 × 960 (`bin-c2` 276,5 contre 250,9) et
  1280 × 720 (`pam8-c4` 162,4 contre 133,2 pour `p0-c2`) ; Haar devant à 854 × 480 (`p0-c1`
  40,5 contre 35,5 pour `bin-c4`) ; égalité à 640 × 360 (19,1 pour `bin-c8` et `p0-c1`). Les
  variantes d'amplitude changent le verdict de distance : avec les amplitudes du DOSSIER,
  `p1d3-c1` plafonne à 253 Kio/s en 1440, la variante « fins » atteint 547 et P1 D2 « forts »
  617. « Haar perd » n'était donc pas établi au meilleur point de chaque famille ; il ne l'est
  toujours pas : seules cinq répartitions d'amplitudes ont été essayées.
- **`utile_final` (RS(255,191) en décision dure), une émission pour plusieurs récepteurs
  (§8.2)** : frontière de Pareto prudente (intervalles de Wilson disjoints) `bin-c4-rs`,
  `bin-c8-rs`, `pam4-c4-rs`, `p0-c2-rs`, `p1d2-c2-rs`, `p1d3-c1-rs`, `p1d3-c1-forts-rs`. Une
  émission Haar codée sert des récepteurs de résolutions différentes par étages : `p0-c2-rs` livre
  498,5 / 123,3 / 108,2 Kio/s en 3840 × 2160 / 2560 × 1440 / 1706 × 960 (couches B + détails,
  puis B seul), ce qu'aucune émission binaire ou PAM unique de la campagne n'égale aux trois
  résolutions à la fois (`bin-c2-rs` 498,5 / 1,1 / 0 ; `bin-c4-rs` 123,3 / 123,3 / 123,3). Ce
  compromis dépend de la résolution, des paramètres du canal simulé et des amplitudes ; une
  émission binaire à cellules mixtes (témoin non ondelette) pourrait l'offrir aussi : sans ce
  témoin, aucun avantage propre des ondelettes n'est démontré (témoin écrit depuis, confrontation
  en simulation au §8.7). Plusieurs points de la frontière
  ne tiennent qu'à un seul récepteur (`p1d3-c1-rs` : 25,1 [21,6 ; 29,2] en 1280 × 720 contre
  21,9 [19,9 ; 23,6] pour `bin-c8-rs`, intervalles qui se chevauchent).
- **À saturation, impossible de départager** : en 2560 × 1440, `bin-c4-rs`, `p0-c2-rs`,
  `p1d2-c1-rs`, `p1d2-c2-rs`, `p1d3-c1-rs` et `p1d3-c1-forts-rs` livrent tous 810 blocs uniques
  (123,3 Kio/s) : pour `bin-c4-rs` tous ses blocs, pour chaque Haar exactement les blocs de ses
  étages dont les blocs font 4 pixels écran ou plus (B seul de `p0-c2` et de `p1d2-c1`, B + E1
  de `p1d2-c2` et de `p1d3-c1` : étagement des blocs, §1.3), soit le même nombre de bits par
  surface que le binaire de 4 px. Cette égalité ne montre ni que l'orthogonalité de Haar « ne crée
  pas de capacité » ni l'inverse.
- **Amplitudes des étages fins** : 0,0125 à 0,05 en luminance linéaire contre ±0,5 pour le
  binaire, **par construction** (paramètres du DOSSIER et variantes du §7, sous la contrainte
  d'excursion [0, 1]) ; le flou les atténue ensuite (gain 0,29 à 2 px, 0,06 à 1 px en
  2560 × 1440).
- **Le code compte plus que la modulation à fine échelle** : `bin-c2-rs` a 626 Kio/s
  d'information mais 1,1 Kio/s utiles en 2560 × 1440 (BER 3,2 % au-delà de RS(255,191) en
  décision dure) ; `pam8-c4-rs` 450 Kio/s d'information et 0 utile. Un code souple (LLR, LDPC ;
  DOSSIER §4.4) doit être comparé avant de juger une modulation sur `utile_final`.
- Rien de ce qui précède ne vaut pour le matériel : le canal simulé ignore la sous-structure des
  pixels, le moiré, le traitement d'image du téléphone, le HDR de l'écran A et la compression.

### 8.7 P1 contre multiplexage spatial (règle §6.1) : SIMULATION du 2026-12-03

**Aucun chiffre de ce paragraphe n'est une mesure physique.** *Ses intervalles sont ceux de
l'amendement 1, non conservateurs ; l'amendement 3 les remplace : relecture des mêmes émissions
avec l'intervalle par états et les codes souples au §8.8.* Version 2, après relecture adverse :
campagnes amendées (amendement 2 : `mix248-prop-b-rs` ajoutée, `mix248-equi` non codée retirée),
intervalles par grappes d'états (amendement 1), rejeux exclus du verdict, contrôle de dérive par
l'ordre inverse. Campagne `seance1/modulations_ecranA.json` (et `_inverse`) (écran A simulé,
3200 × 2000 à 120 Hz, 15 états/s), canal `typical` de `vq-sim` (flou 1 px capteur, vignettage,
reflets, obturateur déroulant 20 ms, temps de réponse 3 ms, pertes d'images ≈ 2 %), pose 8 ms,
30 i/s, un tour + 1 s par rafale (386 images). Sept **simulations directes** par les étapes du
plan : `research/lab/tools/lab-run.sh --session D:/dev/VORQALUX/work/lab/phase3-mix/sim2 --step
A-d1|A-d2|A-d5|A-d3|A-d4|A-d6|A-d7 --simulate --drop-raw` avec
`VQLAB=D:/dev/VORQALUX/.target/lab-mix/release/vqlab.exe` (toutes « ALERTE » pour les seules
pertes d'images simulées, aucune ÉCHEC), puis `python -I -X utf8
research/lab/tools/seance1/multirecepteurs.py <session>` (rapports gardés hors dépôt, `luma.raw`
supprimés). Échelle mesurée : 0,914 / 0,610 / 0,457 / 0,305 / 0,229 px capteur par px écran ;
images identifiées 386, 386, 386, 384, 362 sur 386 (A-d2 et A-d4 : 386). Les rafales démarrent à
des instants différents du tour (graine tirée du nom d'étape) : une condition vue deux fois a deux
fois plus de blocs affichés, les débits restant normalisés par la durée d'affichage (METRIQUES §2).

Blocs RS(255,191) par état sur A : `p1d2-c2-rs` 540 (B : 33 entiers + 1 à cheval sur E1 ; B + E1 :
135), `mix248-prop-rs` et `mix248-prop-b-rs` 13 / 40 / 162 (classes 8 / 4 / 2 px),
`mix248-equi-rs` 25 / 25 / 25, `mix1248-prop-rs` 10 / 31 / 124 / 498 (8 / 4 / 2 / 1 px),
`bin-c8-rs` 33.

##### `utile_final` aux cinq résolutions de réception, décodeurs de référence : SIMULATION (version 2)

Kio/s ; intervalle à 95 % par grappes d'états (amendement 1) ; blocs uniques vérifiés / affichés ;
6 états par point (5 pour `bin-c3-rs` à ÷3, 4 pour `p1d3-c1-rs` à ÷4).

| Émission | ÷1 (3840 × 2160) | ÷1,5 (2560 × 1440) | ÷2 (1920 × 1080) | ÷3 (1280 × 720) | ÷4 (960 × 540) |
|---|---|---|---|---|---|
| `p1d2-c2-rs` | 369,3 [354,0 ; 385,1] (1618/6480) | 89,7 [79,7 ; 100,8] (262/4320) | 93,1 [81,5 ; 106,3] (204/3240) | 0,0 [0,0 ; 1,8] (0/3240) | 0,0 [0,0 ; 1,8] (0/3240) |
| `mix248-prop-rs` | 141,1 [129,5 ; 153,3] (412/1720) | 35,6 [30,6 ; 41,4] (156/2580) | 31,5 [24,4 ; 40,6] (69/1290) | 35,2 [28,3 ; 43,6] (77/1290) | 0,9 [0,2 ; 5,1] (2/1290) |
| `mix248-equi-rs` | 137,0 [127,8 ; 145,6] (300/450) | 68,5 [60,5 ; 77,0] (175/525) | 68,5 [59,9 ; 77,7] (150/450) | 67,1 [58,5 ; 76,3] (147/450) | 0,0 [0,0 ; 1,7] (0/450) |
| `mix248-prop-b-rs` | 116,0 [76,6 ; 168,8] (254/1290) | 59,8 [50,8 ; 70,2] (131/1290) | 35,6 [28,7 ; 44,1] (78/1290) | 35,6 [28,7 ; 44,1] (78/1290) | 0,0 [0,0 ; 1,7] (0/1290) |
| `p1d3-c1-rs` | 193,8 [179,9 ; 208,8] (849/25932) | 90,4 [82,0 ; 99,7] (396/25932) | 92,2 [80,4 ; 105,7] (202/12966) | 0,0 [0,0 ; 1,8] (0/12966) | 0,0 [0,0 ; 2,6] (0/8644) |
| `p1d3-c1-fins-rs` | 358,6 [341,8 ; 376,2] (1571/25932) | 28,1 [23,5 ; 33,5] (123/25932) | 0,0 [0,0 ; 1,8] (0/12966) | 0,0 [0,0 ; 1,8] (0/12966) | 0,0 [0,0 ; 1,8] (0/12966) |
| `mix1248-prop-rs` | 112,3 [99,5 ; 126,7] (246/3978) | 27,4 [21,3 ; 35,2] (60/3978) | 27,4 [21,3 ; 35,2] (60/3978) | 27,4 [21,3 ; 35,2] (60/3978) | 27,4 [21,3 ; 35,2] (60/3978) |
| `bin-c3-rs` | 654,7 [652,9 ; 654,7] (1434/1434) | 0,0 [0,0 ; 1,7] (0/1434) | 0,0 [0,0 ; 1,7] (0/1434) | 0,0 [0,0 ; 2,1] (0/1195) | 0,0 [0,0 ; 1,7] (0/1434) |
| `bin-c4-rs` | 369,8 [368,1 ; 369,8] (810/810) | 185,4 [160,6 ; 210,1] (406/810) | 0,0 [0,0 ; 1,7] (0/810) | 0,0 [0,0 ; 1,7] (0/810) | 0,0 [0,0 ; 1,7] (0/810) |
| `bin-c8-rs` | 90,4 [88,7 ; 90,4] (198/198) | 89,9 [87,9 ; 90,3] (197/198) | 90,4 [88,7 ; 90,4] (198/198) | 31,0 [14,9 ; 52,4] (68/198) | 0,0 [0,0 ; 1,7] (0/198) |
| `p0-c2-rs` | 369,8 [348,2 ; 392,3] (810/3240) | 0,0 | 0,0 | 0,0 | 0,0 |
| `p1d2-c1-rs` | 369,8 [347,6 ; 393,3] (945/15127) | 0,0 | 0,0 | 0,0 | 0,0 |
| `bin-c2-rs`, `pam4-c4-rs` | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 |

Effet de l'amendement 1 sur ces données : l'intervalle par grappes ne diffère de celui par blocs
que pour 7 points sur 70 (états hétérogènes), le plus net : `bin-c8-rs` à ÷3, [25,4 ; 37,2]
par blocs contre [14,9 ; 52,4] (n_eff 16,7 pour 198 blocs), et `mix248-prop-b-rs` à ÷1,
[103,7 ; 129,3] contre [76,6 ; 168,8] (n_eff 97,6 pour 1 290) ; partout ailleurs les états donnent
la même fraction (résultats structurels) et l'intervalle par blocs est gardé. L'outil d'avant
correction, sur les mêmes données, rend les trois mêmes verdicts d'origine.

Ordre inverse (A-d2 à ÷1, A-d4 à ÷2) : aucune émission des paires ne dérive (intervalles direct et
inverse qui se chevauchent ; écart le plus grand : `mix248-prop-b-rs` à ÷1, 116,0 [76,6 ; 168,8]
en direct contre 145,2 en inverse) ; aucun verdict suspendu. Pas de contrôle à ÷1,5, ÷3, ÷4.

Frontière prudente (§6.1) : `bin-c3-rs`, `bin-c4-rs`, `bin-c8-rs`, `p1d2-c2-rs`,
`mix248-equi-rs`, `mix1248-prop-rs`. Dominées : `p1d3-c1-rs` (par `p1d2-c2-rs`),
`p1d3-c1-fins-rs` (par `bin-c4-rs` et `p1d2-c2-rs`), `mix248-prop-rs` (par `mix248-equi-rs` et
`mix248-prop-b-rs`), `mix248-prop-b-rs` (par `bin-c8-rs` et `mix248-equi-rs`), `p0-c2-rs` et
`p1d2-c1-rs` (par `bin-c3-rs`, `bin-c4-rs`, `p1d2-c2-rs`, `p1d3-c1-fins-rs`), `bin-c2-rs` et
`pam4-c4-rs` (par toutes les autres).

**Verdicts de la règle §6.1 (SIMULATION, cinq résolutions retenues)** :

| Variante P1 | Témoins appariés | Portée | P1 significativement meilleure | Témoin significativement meilleur | Verdict |
|---|---|---|---|---|---|
| `p1d2-c2-rs` | `mix248-prop-rs`, `mix248-equi-rs` | excursion inégale | ÷1, ÷1,5, ÷2 (contre les deux) | ÷3 (contre les deux) | **non tranché** (compromis) |
| `p1d2-c2-rs` | `mix248-prop-b-rs` | **excursion appariée** (amendement 2) | ÷1, ÷1,5, ÷2 | ÷3 | **non tranché** (compromis) |
| `p1d3-c1-rs` | `mix1248-prop-rs` | excursion inégale | ÷1, ÷1,5, ÷2 | ÷3, ÷4 | **non tranché** ; de plus dominée par `p1d2-c2-rs` |
| `p1d3-c1-fins-rs` | `mix1248-prop-rs` | excursion inégale | ÷1 | ÷2, ÷3, ÷4 | **le multiplexage suffit** (dominée par le binaire simple `bin-c4-rs`) |

Version 1 (même jour, avant relecture : campagne sans `mix248-prop-b-rs`, intervalles par blocs,
session `…/phase3-mix/sim`) : mêmes trois verdicts d'origine, chiffres voisins (ex.
`mix248-prop-rs` à ÷1 145,2 contre 141,1 : les rafales ne commencent pas au même endroit du tour
depuis que la campagne a changé).

##### Par classe et par étage (même échelle en pixels écran) : SIMULATION

SER, information I (bit/symbole) et gain (transfert de contraste, §4) ; conditions non codées,
sauf `mix248-prop-b-rs` (codée : métriques par classe identiques en nature). Version 2.

| Condition | Classe (px) | ÷1 | ÷1,5 | ÷2 | ÷3 | ÷4 |
|---|---|---|---|---|---|---|
| `p1d2-c2` | B (8) | 0 ; 1,00 ; 0,80 | 0 ; 1,00 ; 0,76 | 9,4·10⁻⁴ ; 1,00 ; 0,77 | 0,063 ; 0,79 ; 0,84 | 0,160 ; 0,50 ; 0,87 |
| | E1 (4) | 0,007 ; 0,97 ; 0,55 | 0,155 ; 0,47 ; 0,38 | 0,274 ; 0,21 ; 0,27 | 0,418 ; 0,04 ; 0,15 | 0,462 ; 0,01 ; 0,09 |
| | E2 (2) | 0,362 ; 0,09 ; 0,24 | 0,462 ; 0,01 ; 0,09 | 0,484 ; 0,00 ; 0,04 | 0,495 ; 0,00 ; 0,02 | 0,498 ; 0,00 ; 0,01 |
| `mix248-prop` | 8px | 0 ; 1,00 ; 1,00 | 0 ; 1,00 ; 1,00 | 0 ; 1,00 ; 0,99 | 0,001 ; 1,00 ; 0,98 | 0,025 ; 0,92 ; 0,98 |
| | 4px | 0,001 ; 1,00 ; 0,66 | 0,116 ; 0,95 ; 0,47 | 0,180 ; 0,60 ; 0,38 | 0,301 ; 0,20 ; 0,31 | 0,363 ; 0,10 ; 0,29 |
| | 2px | 0,307 ; 0,48 ; 0,25 | 0,372 ; 0,17 ; 0,15 | 0,402 ; 0,07 ; 0,11 | 0,446 ; 0,02 ; 0,08 | 0,464 ; 0,01 ; 0,07 |
| `mix248-prop-b-rs` (niveaux de B) | 8px | 0 ; 1,00 ; 1,00 | 0 ; 1,00 ; 1,00 | 7,1·10⁻⁴ ; 1,00 ; 1,00 | 3,5·10⁻⁴ ; 1,00 ; 1,00 | 0,035 ; 0,87 ; 0,99 |
| | 4px | 0 ; 1,00 ; 0,73 | 0,024 ; 0,94 ; 0,51 | 0,136 ; 0,58 ; 0,40 | 0,297 ; 0,20 ; 0,32 | 0,368 ; 0,09 ; 0,29 |
| | 2px | 0,186 ; 0,47 ; 0,29 | 0,328 ; 0,16 ; 0,16 | 0,393 ; 0,07 ; 0,12 | 0,446 ; 0,02 ; 0,09 | 0,466 ; 0,01 ; 0,07 |
| `bin-c8-rs` | 8 | 0 ; 1,00 | 0 ; 1,00 | 0 ; 1,00 | 0,018 ; 0,97 | 0,110 ; 0,65 |
| `bin-c4` | 4 | 0 ; 1,00 | 0,017 ; 0,98 | 0,106 ; 0,66 | 0,256 ; 0,26 | 0,325 ; 0,13 |
| `bin-c2` | 2 | 0,107 ; 0,66 | 0,255 ; 0,27 | 0,320 ; 0,14 | 0,388 ; 0,05 | 0,422 ; 0,02 |

**Asymétries chiffrées (§6.1)** :

- *Seuil et échantillonnage du témoin* : à information égale, les classes fines du témoin ont un
  SER bien plus haut que le binaire simple de même taille (classe 4px de `mix248-prop` à ÷1,5 :
  SER 0,116 et I = 0,95, contre 0,017 et 0,98 pour `bin-c4`). Deux causes, chiffrées au §6.1
  (« Échantillonnage ») : le seuil aux centroïdes de pilotes de 8 px, et le contraste réduit
  (gain 0,47 contre 0,66 lu au centre) par la lecture à ± 0,5 px du centre des cellules paires,
  qui rend ce seuil plus coûteux ; à seuil adapté, l'échantillonnage à ± 0,5 px ne coûte ni
  information ni erreurs (SER 0,027 au centre comme à ± 0,5 px). *La version 1 de ce paragraphe
  attribuait tout l'excès au seul seuil : c'était inexact.* Rejeu de la version 1 (simulation
  déterministe, conditions non modifiées identiques octet pour octet) avec `binary_mix_dd` pour
  les témoins et `binary_dd` pour les binaires simples (`…/phase3-mix/sim-dd`) : classe 4px à
  ÷1,5 ramenée à SER 0,029 (`mix248-prop`) et 0,018 (`mix1248-prop-rs`) ; `utile_final` à ÷1,5
  de `mix248-prop-rs` 35,6 → 39,5 et de `mix1248-prop-rs` 27,4 → 69,9, inchangé ailleurs ;
  **les trois verdicts d'origine ne changeaient pas**. Les seuils adaptés dégradent au contraire
  le binaire simple (`bin-c4-rs` à ÷1,5 : 184,9 → 58,9 ; `bin-c8-rs` à ÷3 : 34,7 → 16,9), comme
  au §8.5. (Rejeu non refait en version 2.) Indice concordant : à l'excursion réduite de
  `mix248-prop-b-rs`, où la réponse de la caméra est plus linéaire, la même classe de 4 px tombe
  à SER 0,024 à ÷1,5 avec le décodeur de référence.
- *Bloc P1 à cheval* : à ÷1,5 et ÷2, `p1d2-c2-rs` décode environ 33 blocs B par affichage d'état
  (262 sur 8 affichages à ÷1,5 ; 204 sur 6 à ÷2 : le bloc à cheval passe parfois) ; sans ce bloc perdu P1 gagnerait
  au plus 3 % : sans effet sur les verdicts.
- *Reste non codé du témoin* (tableau du §6.1) : sur A, 3,8 % de la classe de 8 px de
  `mix248-prop-rs` et de `mix248-prop-b-rs`, 2,3 % pour B de P1 ; récupéré, il ajouterait au plus
  un bloc par classe et par état (+2,7 Kio/s par classe) : sans effet sur les verdicts de A. Sur
  B (non simulé ici), 12,3 % et 14,5 % de la classe de 8 px des témoins contre 3,6 % pour B de
  P1 : à rappeler à côté de tout verdict de l'écran B.

**Lecture (simulation seulement, prudente).**

- Sur ce canal simulé, **ni « P1 sert mieux plusieurs résolutions » ni « le multiplexage suffit »
  n'est établi pour P1 D2 2 px et P1 D3 1 px**, à excursion inégale comme à excursion appariée :
  P1 l'emporte à ÷1, ÷1,5 et ÷2, les témoins à ÷3 (et ÷4 pour `mix1248-prop-rs`). Pour P1 D3
  « fins », le binaire simple de 4 px suffit.
- D'où vient l'avantage de P1 à ÷1–÷2 : sa couche B occupe **toute** la surface en blocs de 8 px
  et son étage E1 se superpose à B **sans lui prendre de surface**. Observé en simulation :
  `p1d2-c2-rs` égale **à la fois** `bin-c4-rs` à ÷1 (369,3 contre 369,8 Kio/s) et `bin-c8-rs` à
  ÷1,5 et ÷2 (89,7 et 93,1 contre 89,9 et 90,4). Aucun multiplexage spatial de ces deux binaires
  (part `s` en 4 px, `1 − s` en 8 px) ne le peut : il donnerait `369,8 s + 90,4 (1 − s)` à ÷1 et
  `90,4 (1 − s)` à ÷2 (`bin-c4-rs` y vaut 0), ce qui exige `s = 1` et `s = 0` à la fois. C'est
  l'effet de la superposition orthogonale, **observé en simulation** (pas mesuré) ; l'argument ne
  vaut qu'entre ÷1 et ÷2 (à ÷1,5, `bin-c4-rs` vaut 185,4). L'écart aux témoins `binary_mix` à ÷1
  dépend aussi des familles de parts choisies : 30 % (« prop ») ou 4,8 % (« equi ») de la surface
  sont donnés à des cellules de 2 px qui ne décodent à aucune résolution simulée (classe 2px SER
  ≥ 0,18 ; `bin-c2-rs` = 0 partout) : une autre famille de parts serait une nouvelle expérience
  (§6.1).
- D'où vient l'avantage du témoin à ÷3 : **pas de l'excursion**, contrairement à ce qu'écrivait la
  version 1 de ce paragraphe. À excursion appariée (amendement 2), la classe de 8 px de
  `mix248-prop-b-rs`, à ± 0,2 comme B, reste à SER 3,5·10⁻⁴ à ÷3 (13 blocs par état, 78/1 290
  vérifiés) alors que B de P1 tombe à SER 0,063, au-delà de RS(255,191) en décision dure. Ce qui
  reste : l'interférence des étages fins superposés à B (E1, E2 : la couche B de P1 n'est pas lue
  seule) et des blocs voisins, et le seuil de B par k-moyennes ; le binaire simple de 8 px,
  entouré de grosses cellules aléatoires à ± 0,5, est entre les deux (SER 0,018, 68 blocs sur 198).
- La comparaison P1 contre `bin-c8-rs` (témoin à une classe) donne le même compromis : P1
  meilleure à ÷1, égale à ÷1,5 et ÷2, moins bonne à ÷3.
- Ces conclusions dépendent du canal simulé, de RS en décision dure (un code souple par étage
  changerait le seuil de B à ÷3), des amplitudes P1 de la campagne, des familles de parts du
  témoin et de son échantillonnage à ± 0,5 px (§6.1) : elles ne valent que comme répétition de la
  séance. Seules les captures A-d1, A-d5, A-d3, A-d6 (et A-d7, A-d2, A-d4) de la séance 1 diront
  ce qu'il en est sur le matériel.

### 8.8 Campagne dédiée, intervalle par états et codes souples (amendements 3 à 5) : SIMULATION du 2026-12-03

**Aucun chiffre de ce paragraphe n'est une mesure physique.** Version 2 (après la troisième
relecture) : les amendements 3 et 4 du §6.1 ont été écrits avant les simulations de la version 1,
l'amendement 5 après elles mais avant les deux simulations refaites ici. Campagne
`seance1/multirecepteurs_ecranA.json` (et `_inverse`), écran A simulé (3200 × 2000 à 120 Hz,
15 états/s), 19 états par condition, canal `typical` de `vq-sim`, pose 8 ms, 30 i/s, 374 images
par rafale. Neuf **simulations directes** : `research/lab/tools/lab-run.sh --session
D:/dev/VORQALUX/work/lab/phase3c/sim --step <étape> [--rep 2] --simulate --drop-raw --codes`
(scripts `run_sim.sh` et `run_sim2.sh`, hors dépôt) avec
`VQLAB=D:/dev/VORQALUX/.target/lab-c/release/vqlab.exe` : A-m1 et A-m3 en **deux répétitions**,
A-m5, A-m6, A-m7, et l'ordre inverse A-m2 (÷1), A-m4 (÷2) ; puis `python -I -X utf8
research/lab/tools/seance1/multirecepteurs.py <session>` (rapports gardés hors dépôt, `luma.raw`
supprimés). **Secondes répétitions refaites** le 2026-12-03 de 6 h 40 à 6 h 58 avec les variantes à
graine distincte de l'amendement 5 (`repetitions/multirecepteurs_ecranA_r02.json` : autres données
affichées) ; celles de la version 1 (même campagne, mêmes données) sont gardées hors session
(`sim_r2_meme_graine/`). La graine du canal et le début de rafale d'une seconde répétition sont
tirés de « A-m1-r2 », « A-m3-r2 » comme en version 1 (pertes 1,06 % au lieu de 2,09 %). Toutes
« ALERTE » (pertes d'images simulées ; états non captés proprement), aucune ÉCHEC ; images
identifiées 374 sur 374 sauf A-m6 (371) et A-m7 (341) ; échelle 0,914 / 0,610 / 0,457 / 0,305 /
0,229 px capteur par px écran. `m_eff` (états efficaces) = 38 avec deux répétitions, ≈ 19 avec
une ; moins pour une condition à cheval sur le début de la rafale (états vus deux fois, blocs
inégaux) ou dont un état de bord n'est pas capté.

##### Verdict RS(255,191) dur, `utile_final` (Kio/s), intervalle conservateur par états (amendement 3), m_eff : SIMULATION

| Émission | ÷1 (2 rép.) | ÷1,5 (1 rép.) | ÷2 (2 rép.) | ÷3 (1 rép.) | ÷4 (1 rép.) |
|---|---|---|---|---|---|
| `p1d2-c2-rs` | 352,4 [193,8 ; 582,2] (38,0) | 90,4 [16,9 ; 396,0] (17,6) | 90,5 [27,3 ; 273,0] (38,0) | 0,0 [0,0 ; 248,8] (19,0) | 0,0 [0,0 ; 260,2] (18,0) |
| `mix248-prop-rs` | 145,2 [80,8 ; 237,0] (38,0) | 35,6 [6,9 ; 152,3] (18,8) | 35,6 [10,7 ; 108,1] (38,0) | 35,4 [6,4 ; 160,4] (16,9) | 2,6 [0,1 ; 103,3] (19,0) |
| `mix248-equi-rs` | 134,2 [101,5 ; 161,0] (38,0) | 66,5 [32,7 ; 112,4] (19,0) | 66,5 [39,4 ; 100,9] (34,2) | 57,8 [26,1 ; 105,4] (17,9) | 0,0 [0,0 ; 34,6] (19,0) |
| `mix248-prop-b-rs` | 145,2 [80,8 ; 237,0] (38,0) | 55,7 [14,1 ; 181,3] (18,0) | 35,6 [10,7 ; 108,1] (38,0) | 33,7 [6,4 ; 148,8] (19,0) | 2,0 [0,0 ; 102,4] (19,0) |
| `p1d3-c1-rs` | 191,4 [39,0 ; 852,1] (38,0) | 87,7 [5,6 ; 1 135,7] (19,0) | 92,1 [10,6 ; 721,6] (36,4) | 0,0 [0,0 ; 995,5] (19,0) | 0,0 [0,0 ; 995,5] (19,0) |
| `p1d3-c1-fins-rs` | 359,2 [103,4 ; 1 125,8] (35,3) | 28,5 [0,7 ; 1 042,4] (19,0) | 0,0 [0,0 ; 597,8] (34,2) | 0,0 [0,0 ; 995,5] (19,0) | 0,0 [0,0 ; 1 041,1] (18,0) |
| `mix1248-prop-rs` | 112,3 [31,9 ; 355,1] (33,8) | 27,4 [1,8 ; 349,2] (19,0) | 27,2 [3,2 ; 213,1] (38,0) | 26,0 [1,6 ; 347,0] (19,0) | 20,5 [0,9 ; 364,2] (17,2) |
| `bin-c4-rs` | 369,8 [332,6 ; 369,8] (34,3) | 161,0 [89,8 ; 240,4] (19,0) | 0,0 [0,0 ; 34,8] (37,0) | 0,0 [0,0 ; 62,2] (19,0) | 0,0 [0,0 ; 62,2] (19,0) |
| `bin-c8-rs` | 89,0 [78,8 ; 90,2] (33,8) | 90,4 [75,2 ; 90,4] (19,0) | 90,0 [81,5 ; 90,4] (38,0) | 43,5 [25,3 ; 62,3] (19,0) | 0,0 [0,0 ; 15,8] (18,2) |

Les valeurs ponctuelles redonnent celles du §8.7 (ex. `p1d2-c2-rs` 352,4 / 90,4 / 90,5 / 0 / 0
contre 369,3 / 89,7 / 93,1 / 0 / 0) et, à 0,4 Kio/s près, celles de la version 1 (secondes
répétitions à mêmes données) : seule la largeur des intervalles change. Frontière prudente
(amendement 5) : **les neuf émissions** ; aucune domination n'est établie. Six dominations
« non établies » : celles de `mix248-prop-rs` et `mix248-prop-b-rs` par `bin-c4-rs` (les témoins
sont devant en valeur à ÷2, ÷3, ÷4, où `bin-c4-rs` ne décode rien), de `mix248-equi-rs` par
`p1d2-c2-rs` (témoin devant à ÷3), de `bin-c8-rs` par trois émissions.

##### Verdict à codes souples, somme par classe du meilleur code choisi sur l'autre moitié des états (amendement 4), Kio/s, intervalle par états : SIMULATION

| Émission | ÷1 | ÷1,5 | ÷2 | ÷3 | ÷4 |
|---|---|---|---|---|---|
| `p1d2-c2-rs` | 413,1 [290,8 ; 533,0] | 233,2 [119,9 ; 372,5] | 104,7 [52,0 ; 191,5] | 63,3 [18,4 ; 180,9] | 34,5 [7,0 ; 140,3] |
| `mix248-prop-rs` | 374,6 [339,9 ; 374,9] | 168,6 [101,2 ; 233,0] | 116,3 [77,7 ; 158,1] | 41,0 [14,4 ; 95,4] | 23,0 [6,2 ; 70,6] |
| `mix248-equi-rs` | 189,6 [168,1 ; 194,2] | 154,5 [113,9 ; 174,4] | 110,2 [88,1 ; 124,0] | 70,3 [42,4 ; 96,0] | 35,9 [18,8 ; 57,1] |
| `mix248-prop-b-rs` | 374,7 [340,2 ; 374,9] | 168,2 [99,8 ; 233,8] | 116,3 [77,7 ; 158,1] | 42,5 [16,0 ; 93,6] | 28,3 [8,7 ; 76,6] |
| `p1d3-c1-rs` | 421,6 [210,2 ; 767,9] | 216,3 [59,2 ; 656,7] | 107,7 [28,7 ; 366,2] | 62,4 [7,3 ; 444,6] | 15,1 [0,5 ; 365,4] |
| `p1d3-c1-fins-rs` | 746,2 [444,5 ; 1 129,6] | 347,4 [120,3 ; 834,6] | 199,8 [71,9 ; 499,0] | 35,2 [2,6 ; 396,6] | 3,2 [0,0 ; 360,0] |
| `mix1248-prop-rs` | 289,0 [180,5 ; 415,4] | 128,0 [47,9 ; 284,4] | 89,2 [39,2 ; 184,5] | 30,4 [5,0 ; 153,7] | 18,9 [2,0 ; 145,5] |
| `bin-c4-rs` | 441,0 [396,6 ; 441,0] | 404,6 [326,8 ; 416,6] | 250,9 [227,1 ; 251,0] | 0,0 [0,0 ; 21,1] | 0,0 [0,0 ; 19,7] |
| `bin-c8-rs` | 106,1 [93,9 ; 107,6] | 107,8 [89,7 ; 107,8] | 107,3 [97,0 ; 107,8] | 98,0 [77,3 ; 103,2] | 37,4 [23,4 ; 49,2] |

(Octets d'information k/8 par bloc correct, CRC non déduit : à rapprocher d'`utile_final` au
facteur 187/191 près pour RS(255,191).) Codes retenus (détail dans `multirecepteurs.md`) : à ÷1,
RS(255,223) dur sur les classes ou étages grossiers, LDPC(2016,1680) ou (2016,672) sur les
suivants ; aux résolutions basses, le code « défaut » (LDPC(2016,504), le plus robuste) sur les
classes fines où rien ne décode : il n'y décode rien non plus et ne fait qu'élargir l'intervalle.
Couverture des codes complète (codes sur toutes les répétitions, toutes les classes en
`calib_split = etats`). Frontière prudente : les neuf émissions (version 1 : `p1d3-c1-rs`,
`p1d3-c1-fins-rs`, `bin-c4-rs`) ; la domination de `p1d2-c2-rs` par `bin-c4-rs` n'est plus établie
(P1 devant en valeur à ÷3 et ÷4).

**Verdicts (SIMULATION, cinq résolutions directes, R complet, contrôle de dérive à ÷1 et ÷2 : aucune
dérive)** :

| Variante P1 | Témoins | RS dur (amendements 3 et 5) | Codes souples (amendements 4 et 5) | Version 1 de ce paragraphe (RS dur / codes souples) | §8.7 (amendement 1, 6 états) |
|---|---|---|---|---|---|
| `p1d2-c2-rs` | `mix248-prop-rs`, `mix248-equi-rs` | **non tranché** : P1 significativement devant `mix248-equi-rs` à ÷1 ; puissance insuffisante ailleurs | **non tranché** : idem (P1 devant `mix248-equi-rs` à ÷1) | non tranché / le multiplexage suffit (dominée par `bin-c4-rs`) | non tranché (P1 à ÷1–÷2, témoins à ÷3) |
| `p1d2-c2-rs` | `mix248-prop-b-rs` (excursion appariée) | **non tranché** : puissance insuffisante partout | **non tranché** : idem | non tranché / le multiplexage suffit | non tranché |
| `p1d3-c1-rs` | `mix1248-prop-rs` | **non tranché** : puissance insuffisante partout | **non tranché** : idem | non tranché / non tranché | non tranché |
| `p1d3-c1-fins-rs` | `mix1248-prop-rs` | **non tranché** : puissance insuffisante partout | **non tranché** : P1 significativement devant à ÷1 ; témoin devant en valeur à ÷4 (18,9 contre 3,2), écart non significatif | non tranché / P1 sert mieux | le multiplexage suffit (dominée par `bin-c4-rs`) |

**Ce qui cesse ou devient significatif** :

- *Par rapport au §8.7* (mêmes émissions relues avec le critère de l'amendement 1, script
  `compare_criteria.py` hors dépôt, qui redonne « non tranché » ×3 et « le multiplexage suffit »
  pour `p1d3-c1-fins-rs`) : avec l'intervalle par états, **cessent d'être significatifs** tous les
  avantages de P1 sur ses témoins à ÷1,5 et ÷2 et celui sur `mix248-prop-rs` / `mix248-prop-b-rs` /
  `mix1248-prop-rs` à ÷1, tous les avantages des témoins à ÷3 et ÷4, et la domination de
  `p1d3-c1-fins-rs` par `bin-c4-rs` (à ÷1,5, 161,0 [89,8 ; 240,4] contre 28,5 [0,7 ; 1 042,4]).
  **Reste significatif** : `p1d2-c2-rs` devant `mix248-equi-rs` à ÷1 (352,4 [193,8 ; 582,2] contre
  134,2 [101,5 ; 161,0]) ; rien ne le devient. Le verdict « le multiplexage suffit » du §8.7 pour
  P1 D3 « fins » tenait donc à l'intervalle non conservateur. Les compromis « P1 à ÷1–÷2, témoins à
  ÷3 » du §8.7 restent les **valeurs** observées, mais ne sont plus établis : il faudrait, si ces
  fractions se maintenaient, 59 états à ÷1, ≈ 265 à ÷1,5 et ÷2 et ≈ 260 à ÷3 pour la paire
  `p1d2-c2-rs` / `mix248-prop-rs` (seuils à ≈ 50 % de puissance ; pour 80 %, voir l'amendement 5 :
  6, 27, 26 et 18 rafales de 19 états), plus de 600 pour les paires D3.
- *Par rapport à la version 1 de ce paragraphe* (amendement 5 ; mêmes données à 0,4 Kio/s près :
  l'essai des règles de l'amendement 5 sur les données de la version 1 rend exactement les mêmes
  verdicts que cette version 2) : les deux verdicts tranchés à codes souples **tombent**. « Le
  multiplexage suffit » pour les deux paires de `p1d2-c2-rs` reposait sur une domination par le
  binaire SIMPLE `bin-c4-rs` (significativement devant à ÷2 seulement) alors que P1 livre 63,3 et
  34,5 Kio/s à ÷3 et ÷4 où `bin-c4-rs` ne livre rien : une asymétrie de l'intervalle conservateur
  (borne haute d'une émission à fraction nulle proportionnelle à son débit brut), pas un résultat ;
  le libellé même était faux (un binaire simple n'est pas « le multiplexage »). « P1 sert mieux »
  pour `p1d3-c1-fins-rs` reposait sur ÷1 seul, le témoin étant devant en valeur à ÷4 et la borne
  haute de P1 à ÷4 (360,0) venant d'étages E1 / E2 / E3 morts codés en LDPC(2016,504) « défaut » :
  il faudrait 1 001 états à ÷4 pour trancher, et l'écart à ÷3 ne l'est pas même à 5 000. Ces deux
  verdicts de la version 1 sont donc à tenir pour des **artefacts** de la règle de dominance, non
  pour des résultats. Aucun écart significatif n'apparaît ni ne disparaît entre les deux versions :
  RS dur, `p1d2-c2-rs` devant `mix248-equi-rs` à ÷1 ; codes souples, `p1d2-c2-rs` devant
  `mix248-equi-rs` à ÷1 (413,1 [290,8 ; 533,0] contre 189,6 [168,1 ; 194,2]), `p1d3-c1-fins-rs`
  devant `mix1248-prop-rs` à ÷1 (746,2 [444,5 ; 1 129,6] contre 289,0 [180,5 ; 415,4]) et
  `bin-c4-rs` devant `p1d2-c2-rs` à ÷2 (250,9 [227,1 ; 251,0] contre 104,7 [52,0 ; 191,5]).
- *Saturation (règle 6)* : en codes souples, à ÷1, `bin-c4-rs` (fraction 1,0000) devant
  `mix248-prop-rs` (0,9991) et `mix248-prop-b-rs` (0,9995), soit 441,0 contre 374,6 et 374,7, et, à
  ÷2, `bin-c4-rs` (0,9994) devant `bin-c8-rs` (0,9952) : écarts dus au seul débit brut, publiés,
  qui ne comptent plus pour une domination ; aucun cas en RS dur.
- *Codes souples, lecture* : avec un code par classe, les classes fines des témoins (4 px, 2 px) et
  les étages E1 / E2 de P1 livrent des blocs là où RS(255,191) dur n'en livrait aucun, et
  `bin-c4-rs` passe de 0 à 250,9 Kio/s à ÷2. Le code est choisi **par résolution** : borne haute
  de ce qu'une émission unique offrirait (amendement 4).
- Ordre inverse (A-m2, A-m4) : valeurs voisines du direct pour toutes les émissions des paires
  (ex. `p1d2-c2-rs` à ÷1 : 352,4 direct, 364,9 [158,9 ; 696,9] inverse ; codes souples 413,1
  contre 416,5), aucun verdict suspendu ; avec des intervalles aussi larges, ce contrôle ne
  verrait qu'une dérive forte.

Rendu hors écran de la campagne dédiée (`vqlab --threads 8 bench-render
campaigns/seance1/multirecepteurs_ecranA.json --screen 3200x2000 --refresh 120 --states 20
--format bgra`, machine au repos, TEST) : 70,5 (`p1d3-c1-rs`) à 351,4 (`bin-c8-rs`) états/s, contre 15 exigés ; variante de
répétition `repetitions/multirecepteurs_ecranA_r02.json` : 71,0 à 357,9 (mêmes conditions). Version 1 :
65,2 à 346,6 ; écran B (1920 × 1080) 195,2 à 848,0 (non refait).

## 9. Suites

1. Séance physique avec les campagnes du §7 (écrans A et B, ordres direct et inverse ; sur A,
   captures directes de la même émission en 3840 × 2160, 2560 × 1440, 1920 × 1080, 1280 × 720 et,
   si annoncé, 960 × 540), puis verdicts de la règle §6.1 ; le rejeu réduit n'est validé qu'à ÷1,5
   et sur l'information seulement (§8.3) : il est publié faute de capture directe, jamais compté
   dans un verdict.
2. Témoin multirésolution non ondelette : **fait** (`binary_mix`, §1.5 ; règle d'équité §6.1 ;
   trois témoins dans les campagnes de la séance 1 ; première confrontation en simulation, §8.7).
   Restent : des témoins appariés aux variantes de granule 4 px (`p1d2-c1`, `p0-c2`), d'autres
   familles de parts (chacune à enregistrer comme au §6.1 avant d'être lancée), le placement des
   blocs P1 par étage (supprime l'asymétrie « bloc à cheval » du §6.1), un code souple par
   classe pour les deux familles (point 3), une lecture des cellules paires du témoin **au
   centre** par un échantillon du front-end hors grille (asymétrie « échantillonnage » chiffrée au
   §6.1 : − 29 % de contraste à ± 0,5 px ; à enregistrer comme nouvelle expérience), un ordre
   inverse aux tailles ÷1,5 et ÷3 (le contrôle de dérive ne couvre aujourd'hui que ÷1 et ÷2), et
   la description des plages codées séparément (`coding_segments`) dans FORMAT.md §6 (hors du
   périmètre de ce lot : le format émis par `binary_mix` n'est documenté que dans `coded.rs` et
   ici, §1.5).
3. Décodage souple (LLR par étage, déjà disponibles dans `Decision.soft`) et code adapté à
   chaque étage (taux différent par étage : E2 de `p1d3-c1-fins` en 4K a 0,976 bit par symbole).
4. Balayage systématique des amplitudes par étage sous la contrainte d'excursion (cinq
   répartitions seulement à ce jour, §7) et décision de B aux centroïdes des pilotes (pendant de
   `binary_dd`, §8.5).
5. Pilotes de même taille physique pour toutes les modulations (asymétrie de la règle 5, §6).
6. Égaliseur entre coefficients voisins d'un même étage (interférence due au flou).
7. Modèle de rejeu réduit fidèle (bruit par photosite, flou à l'échelle du capteur réduit) ou
   abandon du rejeu au profit de captures directes à plusieurs résolutions.
8. Verdict multi-récepteurs (amendements 3 à 5) : séance au palier de la séance 1, puis
   séances supplémentaires vers la cible de puissance 80 % (leur cumul, à positions différentes du
   téléphone, est à enregistrer comme amendement avant usage) ; campagne à graine différente par
   répétition : **fait** (amendement 5) ; au-delà de 30 états par émission, intervalle « robuste
   par grappes » moins pessimiste que Wilson sur les états dans le cas structurel : à enregistrer
   comme amendement AVANT d'en voir les résultats ; variante du verdict à codes souples avec UN
   code par classe pour toutes les résolutions (émission unique) ; LLR de la moitié de sélection
   calibrés sur elle-même (séparation complète sélection / évaluation, amendement 5).
