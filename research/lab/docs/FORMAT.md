# VORQALUX Optical Lab : formats (campagne v1, lab-frame v2)

Ce document est normatif pour le labo : campagne `vqlab-campaign-1`, générateur reproductible,
image de test « lab-frame » v1, mode codé, jeu de captures `vqlab-capture-1`, chaîne d'analyse.
Il est indépendant des formats filaires V1/V2 de VORQALUX (DOSSIER §5) : rien de ce qui suit
n'est un protocole de transfert. Le labo est **strictement unidirectionnel** : toute donnée
affichée dérive de la campagne, l'identité de chaque image se lit dans l'image, et l'analyse
recalcule la vérité terrain sans aucun échange avec l'émetteur. Le pilotage éventuel par adb et
les journaux de l'émetteur sont un banc de mesure, jamais une entrée de l'analyse.

Implémentation de référence : `research/lab/crates/vq-lab-core` (les numéros de section sont cités dans
les commentaires du code). Toute modification d'un élément normatif impose une nouvelle version
de format et la mise à jour des vecteurs de test (§2.1, test `tests/golden.rs`).

Historique : lab-frame **v2** (2026-12-02, relecture) ; l'étiquette de campagne couvre toute la
campagne et la version du format (§1) ; rien d'autre ne change dans l'image. Les captures v1
(aucune mesure physique n'avait été faite) sont désormais « étrangères ».

## 1. Campagne `vqlab-campaign-1`

Fichier JSON UTF-8 ; champs inconnus refusés.

| Champ | Type | Sens |
|---|---|---|
| `format` | chaîne | `"vqlab-campaign-1"` |
| `name` | chaîne | nom ; entre dans l'étiquette de campagne |
| `seed` | entier u64 | graine de toutes les séquences |
| `notes` | chaîne, facultatif | texte libre |
| `display` | objet, facultatif | `{"width","height","refresh_hz"}` : écran visé par défaut (l'émetteur affiche à sa résolution réelle ; l'analyse peut recevoir `--screen`) |
| `conditions` | tableau, ≥ 1 | conditions, dans l'ordre d'affichage |

Condition :

| Champ | Défaut | Contraintes / sens |
|---|---|---|
| `label` | - | étiquette non vide (rapports, `--decoder`) |
| `modulation` | - | `binary`, `pam`, `flat`, `checker`, `spatial_freq`, `temporal_step`, ou nom d'une modulation enregistrée (greffon, §5.5) |
| `cell_px` | 1 | côté de cellule en pixels écran, **entier** de 1 à 16 (une valeur non entière est refusée) |
| `levels` | 2 (17 pour `flat`) | PAM : 2, 4, 8, 16 ; `binary` : 2 ; `flat` : 2 à 256 paliers ; autres étalonnages : 2 |
| `channels` | `luma` | `luma` (R = V = B), `rgb` (trois symboles indépendants par cellule), `r`, `g`, `b` (canal seul, les deux autres à 0) |
| `hold` | - | tenue d'un état en rafraîchissements écran, 1 à 255 |
| `duration_s` | - | durée visée, ]0, 86 400] s |
| `coding` | `{"mode":"uncoded"}` | ou `{"mode":"coded","rs_n":n,"rs_k":k,"interleave":bool}`, 5 ≤ k < n ≤ 255 (§6) |
| `pilot_spacing` | 8 | pas du treillis de pilotes en granules (0 = aucun, sinon 2 à 64) |
| `level_range` | `[0, 255]` | codes sRGB 8 bits du niveau bas et du niveau haut |
| `level_space` | `srgb` | `srgb` : codes équidistants ; `linear` : luminances linéaires équidistantes, arrondies au code sRGB le plus proche |
| `params` | `null` | paramètres propres à un greffon |

Ordonnancement : à la cadence d'écran `f` (Hz), la condition `c` a
`états(c) = max(1, ⌈duration_s × f / hold − 10⁻⁹⌉)` états, chacun tenu `hold` rafraîchissements.
La **position de campagne** d'un état est son rang dans la suite concaténée de toutes les
conditions ; un tour de campagne dure `Σ états(c) × hold(c)` rafraîchissements et l'émetteur
boucle. La cadence réelle étant écrite dans l'en-tête de chaque image (§4), l'analyse reconstruit
exactement le même ordonnancement.

Étiquette de campagne (32 bits) : `crc32c` de la **sérialisation canonique** de la campagne :
JSON compact, clés d'objet triées récursivement (`params` compris), valeurs par défaut explicites,
contenant `{"conditions": [...], "format", "lab_frame_version": 2, "name", "seed"}` : sans `notes`
ni `display` (texte libre et écran par défaut, sans effet sur les images : la résolution et la
cadence réelles sont dans chaque en-tête). Modifier une condition (niveaux, `level_range`, codage,
paramètres d'un greffon, ordre…) sans renommer la campagne change donc l'étiquette : une capture
filmée avec l'ancienne version est comptée « étrangère » au lieu d'être analysée contre une
fausse vérité terrain (test `campaign::tests::tag_covers_every_condition_field_but_not_notes`).
L'étiquette est écrite dans `report.json` (`campaign_tag`), `summary.txt` et chaque ligne des CSV
de résultats.

## 2. Générateur pseudo-aléatoire

Toutes les opérations sont modulo 2⁶⁴ ; `crc32c` est le CRC32C de `vq_wire`.

```text
G            = 0x9E3779B97F4A7C15
mix64(z)     : z ^= z >> 30 ; z *= 0xBF58476D1CE4E5B9 ; z ^= z >> 27 ;
               z *= 0x94D049BB133111EB ; z ^= z >> 31          (finaliseur SplitMix64)
absorb(k, x) = mix64(k ^ mix64(x + G))
key(seed, cond, state, stream) = absorb(absorb(absorb(mix64(seed + G), cond), state), stream)
word(key, i) = mix64(key + (i + 1)·G)        (i-ième sortie de SplitMix64 initialisé à key)
```

`word` est à accès direct : la cellule `j` se calcule sans dérouler les précédentes (rendu et
analyse parallèles). Flux : 1 = symboles de données, 2 = octets utiles du mode codé, 3 = niveaux
des pilotes, ≥ 16 = greffons.

Extraction : symbole `j` de `b` bits (1 ≤ b ≤ 16), `spw = ⌊64 / b⌋` :
`symbol(j) = (word(⌊j / spw⌋) >> (b · (j mod spw))) & (2ᵇ − 1)`.
Octet `i` : `(word(⌊i / 8⌋) >> (8 · (i mod 8))) & 0xFF` (petit-boutiste dans le mot).

### 2.1 Vecteurs de test (`vqlab vectors`, test `prng::tests`)

| Entrée | Valeur |
|---|---|
| `word(0, 0..3)` (SplitMix64 publié, graine 0) | `E220A8397B1DCDAF`, `6E789E6AA1B965F4`, `06C45D188009454F` |
| `key(1, 0, 0, 1)` | `C6A179F9C82DC1BF` |
| `word(key(1,0,0,1), 0..3)` | `1A17B2AA28E7B1BF`, `204782B402242E05`, `B95F990C92E05AE9` |
| symboles 2 bits 0..8 de ce flux | `3, 3, 3, 2, 1, 0, 3, 2` |
| `key(0x56414C4142300001, 7, 123456, 2)` | `BBF3B1041585FAE4` |

Code de Gray : `gray(n) = n ^ (n >> 1)`.

Vecteurs dorés du rendu et de la vérité terrain (`tests/golden.rs`, CRC32C, lab-frame v2) : les
vecteurs ci-dessus ne figent que le générateur ; ceux-ci figent les symboles, les pilotes, le mode
codé, l'en-tête et l'image rendue. Campagne `exemple-minimal` (copie figée dans le test), écran
1280 × 800 à 60 Hz, état 1 ; `symbols` = CRC32C des symboles `u16` petit-boutistes,
`cell_plane` = des codes R, V, B par cellule, `render_gray` = de l'image en niveaux de gris.

| Élément | CRC32C |
|---|---|
| étiquette `exemple-minimal` | `F25D473B` |
| `aplats-9` cell_plane / render_gray | `BB36C8D3` / `B0E50671` |
| `damier-c2` cell_plane / render_gray | `41345BDB` / `D0BF387A` |
| `binaire-c4` symbols / cell_plane / render_gray | `48953D50` / `4317EEFB` / `6019E8EC` |
| `pam4-c4` symbols / cell_plane / render_gray | `8929EF41` / `8CEA7C83` / `CDF4B6F4` |
| `binaire-c4-rs` symbols / cell_plane / render_gray | `DDA9B6FF` / `6627D16F` / `4140D286` |
| `echelon-t2` cell_plane / render_gray | `E24F1F03` / `6C5EE071` |
| en-tête RS(32,24) de `binaire-c4-rs`, état 1 | `6B505EF6` |
| mot de code RS(255,223) du bloc 0 de `binaire-c4-rs`, état 1 | `1B743FC6` |
| niveaux des pilotes 0..8 de `pam4-c4`, état 1, canal 0 | `3, 0, 2, 0, 3, 3, 1, 3, 1` |

Campagne `vecteurs-haar` (graine 2026120301, mêmes écran et état) : étiquette `CD41910E` ;
`p0-c2` `BB87CF53` / `4F31732A` / `2EDD283F` ; `p1d3-c1` `F09FA5B4` / `338809A1` / `6D9E3D99` ;
`p1d2-c2-rs` `DCEA955A` / `C8C25EF7` / `9827E23B` (symbols / cell_plane / render_gray).

## 3. Image « lab-frame » v1 : géométrie

Rendue à la résolution EXACTE de l'écran `L × H` (paysage, `L ≥ 84 M`, `H ≥ 30 M`), pixels
entiers, sans mise à l'échelle ni antialiasing, en codes sRGB 8 bits. Module
`M = max(6, ⌊min(L, H) / 100⌋)` (20 px en 3200 × 2000, 10 px en 1920 × 1080, 7 px en 1280 × 720).
Rectangles semi-ouverts `[x0, x1) × [y0, y1)`, origine en haut à gauche.

| Élément | Position |
|---|---|
| Fond | gris neutre sRGB 188 (≈ 0,5 linéaire) partout ailleurs |
| Anneau blanc des marqueurs (8M × 8M) | `(M, M)`, `(L−9M, M)`, `(L−9M, H−9M)`, `(M, H−9M)` |
| Marqueurs ArUco `DICT_4X4_50` IDs 0, 1, 2, 3 (6 × 6 modules, bordure noire comprise) | carrés noirs `[2M, 8M)²` en haut à gauche, puis haut droit, bas droit, bas gauche ; jamais tournés ; motifs de `vq_phy::aruco` |
| En-tête haut (64 × 4 cellules de M × M) | `x ∈ [⌊(L − 64M)/2⌋, +64M)`, `y ∈ [2M, 6M)` |
| En-tête bas | même abscisse, `y ∈ [H−6M, H−2M)` |
| Rampe photométrique haute | `x ∈ [10M, L−10M)`, `y ∈ [7M, 9M)` |
| Rampe basse | `x ∈ [10M, L−10M)`, `y ∈ [H−9M, H−7M)` |
| Règle temporelle gauche | `x ∈ [M, 9M)`, `y ∈ [10M, H−10M)` |
| Règle droite | `x ∈ [L−9M, L−M)`, même hauteur |
| Zone de données | `x ∈ [10M, L−10M)`, `y ∈ [10M, H−10M)` |

En 3200 × 2000 : marqueur 0 en `[40,160)²`, en-tête haut `[960,2240)×[40,120)`, zone de données
`[200,3000)×[200,1800)` (test `layout::tests::layout_3200x2000`). Les coins des marqueurs (coins
extérieurs de la bordure noire, ordre OpenCV haut-gauche, haut-droit, bas-droit, bas-gauche) sont
les 16 correspondances de l'homographie.

Les marqueurs sont détectables de 720p à 4K tant que leur côté dépasse ~10 pixels caméra
(`vq_phy::detect`, `min_marker_px`) : 6M = 120 pixels écran en 3200 × 2000, soit ≈ 38 pixels
caméra si l'écran occupe 1000 pixels d'une image 720p.

## 4. En-têtes, règles temporelles, rampes

### 4.1 Bandeaux d'en-tête (haut ET bas)

Message de 20 octets (gros-boutiste) : `[0]` version lab-frame (2) ; `[1]` drapeaux (bit 0
codé, bit 1 couleur) ; `[2..6]` étiquette de campagne ; `[6..8]` indice de condition ; `[8..12]`
indice d'état dans la condition ; `[12..14]` largeur écran ; `[14..16]` hauteur écran ;
`[16..18]` cadence en centièmes de Hz (0 = inconnue) ; `[18]` tenue ; `[19]` 0. Puis CRC32C des
20 octets (gros-boutiste), le tout codé RS(32, 24) systématique (`vq_wire::RsCodec`, 4 octets
corrigibles). Les 256 bits (MSB d'abord) remplissent les 64 × 4 cellules ligne-major ; bit 1 =
blanc (255), bit 0 = noir (0). Les deux bandeaux portent le même message : sous obturateur
déroulant, le haut et le bas de l'image peuvent montrer deux états différents, et chacun est lu.

Lecture : moyenne de 3 × 3 points (±0,2 M) au centre de chaque cellule, seuil à deux classes
(k-moyennes 1D), RS puis CRC. Un en-tête d'une autre campagne, d'un autre écran ou d'une autre
version est compté « étranger » et ignoré.

### 4.2 Règles temporelles (cf. DOSSIER P2)

Chaque règle est faite de 12 bandes verticales de largeur `s = ⌊8M / 12⌋` (centrées dans 8M),
constantes sur toute la hauteur : pour `i = 0..5` (bit de poids fort d'abord), la bande `2i` vaut
le bit `5 − i` de `gray(position mod 64)` et la bande `2i + 1` son complément (blanc = 1).

Pour chaque rangée d'écran `y` (une rangée échantillonnée toutes les ½ lignes capteur environ),
l'analyse mesure `d_i = v(bit) − v(complément)`. Code lu `k` : signes des `d_i`. Deux états
consécutifs ne diffèrent que d'un bit de Gray (cycle de 64) : les deux bits qui changent vers
`k − 1` et `k + 1` sont **de transition**, les quatre autres sont **stables** et restent purs tant
que la pose couvre au plus trois états, quel que soit le nombre de rangées mélangées.

1. Normalisation de la rangée : `A` = médiane des `|d_i|` des bits stables (vignettage le long de
   la règle).
2. Gain relatif de chaque bit (le flou dépend de l'égalité des bandes voisines : configuration
   `(gauche, droite)` ∈ {égale, opposée, bord}, symétrisée car la règle est symétrique) :
   - bit stable : médiane des `|d_i| / A` de ce bit stable de même configuration dans l'image,
     sinon ce bit stable toutes configurations, sinon médiane de ce bit ;
   - bit de transition : **maximum** de la médiane de ce bit sur l'image et de 90 % (tolérance de
     modèle) d'une estimation tirée de données **pures** : ce bit stable de même configuration
     dans l'image, sinon en mémoire (images précédentes), sinon les bits stables de même
     configuration dans l'image puis en mémoire (le bit de poids faible, toujours en transition,
     emprunte ainsi le gain du bit de poids fort), sinon 1. Une référence tirée des seules
     rangées de l'image (ancienne règle : 75ᵉ centile) est sous-estimée dès que la plupart des
     rangées sont mélangées sur le même bit, et une rangée mélangée paraissait pure.
3. `s_i = d_i / (g_i · A · échelle)` borné à `[−1, 1]`, l'échelle étant la médiane des rapports
   des bits stables. Contamination d'un bit `c_i = (1 − |s_i|) / 2`.
4. **Pureté** = `1 − Σ_transitions (c_i − σ_c)⁺ − (max_stables c_i − 1,6 σ_c)⁺`, où `σ_c` est la
   moitié de l'écart relatif robuste (MAD) des bits stables de l'image (biais de bruit d'une
   rangée pure ; 0 sans bruit). Une pose à cheval sur trois états (fractions `a`, `1 − a − c`,
   `c`) donne `1 − a − c` et non `1 − max(a, c)` ; le pire bit stable couvre une pose sur plus de
   trois états et le bouclage de campagne. La pureté est la fraction de pose dans l'état
   majoritaire ; une rangée de pureté vraie < 0,90 est toujours rejetée au seuil 0,95.

Limite : sous ≈ 1,5 pixel capteur par bande de règle (bande = `⌊8M/12⌋` pixels écran), le
repliement fait varier le gain d'un bit à l'autre de plus de 10 % et des rangées pures sont
rejetées (jamais l'inverse). La position complète est celle, congrue à `gray⁻¹(code)` modulo 64, la
plus proche (≤ 32 positions, cycle de campagne compris) de la position lue dans l'en-tête de la
même moitié d'image (sinon de l'autre, sinon de l'image précédente : position prédite
`p + Δt × e` par les horodatages capteur, refusée si l'écart attendu dépasse 16 positions ; sans
horodatage, au plus 3 rangs d'images pertes déclarées comprises). Une rangée est **propre** si les deux règles donnent la même position avec une pureté
≥ `--purity` (0,95 par défaut), ou si une seule règle est visible et pure. Une rangée dont les
deux règles diffèrent est rejetée (transition entre la ligne capteur de la règle gauche et celle
de la règle droite). Une cellule hérite de l'état de la rangée d'écran de son centre.

Limite connue : les règles étant verticales, un téléphone tenu en portrait (lignes capteur
verticales dans le monde) ne voit chaque règle que sur quelques lignes capteur ; les rangées où
les deux règles diffèrent sont alors rejetées. Filmer en paysage.

### 4.3 Rampes photométriques

Entrées, réparties en plages de largeur égale sur la rampe (haut et bas identiques) :
- modulation de données, `luma` ou canal seul : noir, puis chaque niveau de la condition, puis
  blanc (sur le canal modulé) ;
- `rgb` : noir, blanc, puis les niveaux de R, de V, de B (les deux autres canaux à 0) ;
- étalonnage : 17 paliers `linear_to_code(k / 16)`, k = 0..16.

## 5. Zone de données, pilotes, modulations

### 5.1 Grille et treillis de pilotes

Grille de `cols × rows` cellules de `cell_px` pixels, en granules entiers (`granule` cellules de
côté : 1 pour binaire/PAM, choisi par le greffon sinon), centrée dans la zone de données.
Pilotes : granules `(gx, gy)` tels que `gx mod P = ⌊P/2⌋` et `gy mod P = ⌊P/2⌋` (P =
`pilot_spacing`) ; pilote `(⌊gx/P⌋, ⌊gy/P⌋)` d'indice `pj · pilot_cols + pi`. Niveau du pilote
`idx`, canal `ch` (0..3), état `s` : `symbol_16(flux 3 de (seed, cond, s), 3·idx + ch) mod L`.
Les pilotes sont connus d'un récepteur réel (séquence fixe publique) : ils servent à
l'égalisation et au recalage AVEUGLES. Les cellules de données sont les autres, en ordre
ligne-major.

### 5.2 Binaire dense et PAM-L (modulations de référence)

Un symbole de `b = log2 L` bits par cellule et par canal (`rgb` : canaux R, V, B dans cet
ordre). Symbole `i` → niveau `gray⁻¹(symbole)` → code `level_set[niveau]`. Mode non codé :
symbole `i` = `symbol_b(flux 1, i)`.

### 5.3 Égalisation (commune à toutes les modulations)

Centroïdes globaux `μ_l` = moyenne des pilotes de niveau `l` dans l'image ; correction affine
locale `a + b·μ_l` ajustée par moindres carrés sur les pilotes des 3 × 3 tuiles voisines (tuiles
de 6 × 6 pilotes), interpolée bilinéairement. Décision : centroïde local le plus proche ; valeur
souple : indice de niveau continu (interpolation linéaire par morceaux entre centroïdes). Variantes
au rejeu (`--eq`) : `local` (défaut), `global` (centroïdes globaux seuls), `ramp` (centroïdes lus
sur la rampe, sans pilotes).

### 5.4 Conditions d'étalonnage

« bas » / « haut » = `level_range`. Vérité terrain de la cellule `(cx, cy)` à l'état `s` :
- `flat` : niveau `s mod L` partout ;
- `checker` : niveau `(cx + cy + s) mod 2` (1 = haut) ;
- `spatial_freq` : moitié haute en barres verticales, moitié basse en barres horizontales,
  chaque moitié partagée en 8 bandes de largeur de barre 1, 2, 3, 4, 6, 8, 12, 16 cellules ;
  niveau `(⌊local / largeur⌋ + s) mod 2` ;
- `temporal_step` : niveau `s mod 2` partout.

### 5.5 Greffons

Une modulation se branche en implémentant `vq_lab_core::modulation::DataModulation` (nom,
contrôle de la condition, granule, nombre et largeur des symboles, rendu en codes par cellule,
carte symbole → cellule, plage de la valeur souple, démodulation à partir des observations de
cellules et de l'égaliseur) et en s'enregistrant dans un `ModulationRegistry`. Le front-end, les
pilotes, l'égalisation, le mode codé et les métriques sont alors exactement ceux des modulations
de référence. Au rejeu, `--decoder étiquette=nom` remplace le démodulateur d'une condition par une
autre modulation enregistrée de même disposition de symboles.

## 6. Mode codé

Pour l'état `s` de la condition `c`, `nblocs = ⌊symboles × b / (8n)⌋` blocs ; bloc `m` :
- charge `k − 4` octets du flux 2 de `(seed, c, s)` à partir de l'octet `m·(k − 4)` ;
- `crc = crc32c(c u16 BE ‖ s u32 BE ‖ m u32 BE ‖ charge)` (gros-boutiste) : le CRC couvre
  l'identité du bloc, un bloc lu au mauvais endroit ou dans le mauvais état est rejeté ;
- mot de code RS(n, k) systématique (`vq_wire::RsCodec`) de `charge ‖ crc`.

Flux d'octets : blocs contigus (`interleave = false`, défaut : un bloc occupe des rangées
voisines, ce qui permet de perdre une bande mélangée sans perdre les autres blocs) ou entrelacés
octet par octet (octet `i` du bloc `m` en position `i·nblocs + m`). Les bits (MSB d'abord) sont
découpés en symboles de `b` bits ; le dernier symbole partiel est complété par des zéros ; les
symboles restants prennent `symbol_b(flux 1, i)`. Au décodage, un octet dont un bit vient d'un
symbole non observé est un effacement ; au-delà de `n − k` effacements le bloc n'est pas tenté.

**Plages codées séparément** (`DataModulation::coding_segments`, `coded.rs`). Une modulation peut
partager les symboles d'un état en plages `[début_j, fin_j)` contiguës et croissantes, codées
chacune à part ; défaut : une seule plage `[0, symboles)`, et tout ce qui précède s'applique tel
quel (binaire, PAM, Haar : plan identique octet pour octet, vecteurs dorés inchangés). Le témoin
`binary_mix` déclare une plage par classe de cellule (MODULATIONS.md §1.5), de la plus grande
cellule à la plus petite. Pour la plage `j` de `S_j` symboles :
- `nblocs_j = ⌊S_j × b / (8n)⌋` blocs ; les blocs sont numérotés **à la suite** d'une plage à
  l'autre (`m = m_0,j … m_0,j + nblocs_j − 1`, `m_0,0 = 0`), et charge et CRC d'identité de chaque
  bloc suivent les règles ci-dessus avec ce numéro `m` (indice dans l'état, toutes plages) ;
- le flux d'octets de la plage (blocs contigus, ou entrelacés octet par octet **dans la plage** :
  octet `i` du bloc local `l` en position `i·nblocs_j + l`) est découpé MSB d'abord en symboles de
  `b` bits placés à partir du symbole `début_j` ; le dernier symbole partiel est complété par des
  zéros ;
- les symboles de la plage au-delà des blocs (moins d'un bloc) prennent `symbol_b(flux 1, i)` de
  leur rang `i` dans l'état, comme en mode non codé.

Un bloc ne chevauche donc jamais deux plages ; `nblocs = Σ_j nblocs_j`. Une plage de moins d'un
bloc est refusée à la création du rendu pour `binary_mix` (une classe sans bloc ne serait pas
comparée). Un récepteur qui ne décode que certaines classes (`binary_mix_sK`) décode exactement les
blocs de leurs plages. `vqlab codes` (CODES.md) évalue chaque classe séparément : sans
entrelacement, ses mots commencent au début de la plage, ce sont donc exactement les blocs du mode
codé (test `binary_mix_coded_classes_and_per_state_rows`).

## 7. Jeu de captures `vqlab-capture-1`

Répertoire :
- `meta.json` : `{"format":"vqlab-capture-1","device","camera_id","width","height",
  "chroma":true|false,"fps_target","exposure_ns_requested","iso_requested","focus_mode",
  "notes","frame_count"}` (écrit en dernier ; champs supplémentaires tolérés) ;
- `frames.jsonl` : une ligne par image, `{"index","sensor_timestamp_ns","exposure_ns","iso",
  "frame_duration_ns","rolling_shutter_skew_ns","focus_distance","luma_offset","chroma_offset",
  "dropped_before"}` ; valeurs inconnues = `null` ; `index` = rang de la ligne (0..frame_count),
  vérifié ; `luma_offset` / `chroma_offset` `null` = `index × taille du plan` ;
- `luma.raw` : plans Y 8 bits concaténés, `width × height` octets, sans bourrage ;
- `chroma.raw` (si `chroma`) : plans U, V entrelacés, `(width/2) × (height/2) × 2` octets.

YUV interprété en BT.601 pleine échelle (JFIF) pour les conditions couleur. Fichiers hors contrat
tolérés (par exemple `truth_sim.jsonl` des jeux simulés, `stats.json` de l'application).

## 8. Analyse (rejeu)

Pour chaque image : (1) détection des marqueurs (`vq_phy::detect`, réduction 2 × 2 au-delà de
2560 px de large, seconde passe permissive si un marqueur manque), homographie écran → capteur
sur les coins d'au moins 3 marqueurs (`vq_phy::homography`, résidu RMS rapporté) ; (2) en-têtes ;
(3) règles et partition des rangées par état (§4.2) ; (4) pour chaque état présent : rampe,
recalage fin (§8.1), échantillonnage des cellules des rangées propres, pilotes, égalisation,
démodulation, vérité terrain, métriques (METRIQUES.md), mode codé.

### 8.1 Recalage fin

Tuiles carrées (aveugle : `max(128, 12·P·granule·cell_px)` pixels écran ; vérité :
`max(128, 16·cell_px)`) ; pour chaque tuile, corrélation de Pearson entre valeurs échantillonnées
au centre des cellules de référence et valeurs attendues, recherche grossière au pas d'un pixel
capteur sur ±3 pixels, puis fine au quart de pixel ; position retenue = barycentre des positions
quasi maximales (plateau quand la cellule dépasse le pixel). Tuiles à score < 0,25 : médiane des
voisines. Modes : `none` (homographie seule), `pilots` (aveugle, défaut), `truth` (références =
toutes les cellules d'après la vérité terrain : **borne haute du canal**, jamais accessible à un
vrai récepteur, toujours étiquetée `truth` dans les résultats).

### 8.2 Échantillonnage

Point central de la cellule (défaut `--window 0`), ou moyenne de 3 × 3 points couvrant la
fraction `--window` de la cellule quand elle fait au moins 3 pixels capteur. Luma : Y bilinéaire ;
`rgb` ou canal seul avec chroma : conversion YUV → RVB au point ; canal seul sans chroma : Y.

### 8.3 Sorties (`vqlab analyze --out DIR`)

`report.json` (tout), `conditions.csv` (une ligne par condition, débits compris), `stages.csv`
(étages des modulations hiérarchiques), `frames.csv` (une ligne par image : verrouillage,
en-têtes, rangées propres, états vus), `transfer.csv`, `confusion.csv`, `error_map.csv` (16 × 10
cases), `ramp.csv`, `step_rows.csv` (échelons), et `summary.txt` (avertissements et garde-fou de
pureté en tête). `conditions.csv`, `stages.csv` et `multires.csv` commencent par les colonnes de
contexte `campaign_tag, align, eq, purity, window, txlog`. Options : `--txlog` (journal de
`lab-tx`, base de temps corrigée des prolongations), `--exclude-off-target` (images hors consigne
de pose ou d'ISO écartées). Définitions : METRIQUES.md.
