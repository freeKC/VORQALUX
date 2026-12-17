# FF1, lot L3 : format FF1 v1 et bibliothèque `vq-fast` hors E/S

Date : 2026-12-03 ; révisé le même jour après deux relectures adverses (constats et
corrections : §10 ; relancés après correction : boucle idéale, amorçage, caméra dégradée,
`vq-sim`, coût du rendu, `render-check`, rejeu A-d1, vecteurs du labo ; non relancés : les seuils
BI-AWGN de `vq-softfec`, dont le code de décodage n'a pas changé). Cadre : ADR 0012
(D1, D3, D4, D5, lot L3), après le lot L1 (`research/reports/FF1_L1_rejeu.md`). **Aucun chiffre de ce rapport n'est une mesure physique ni un
transfert.** Étiquettes : TEST (boucle logicielle, caméra synthétique des tests), SIMULATION
(canal `vq-sim`, non calibré sur le matériel), REJEU (images réelles déjà filmées, hors ligne),
CALCUL (arithmétique explicite), NOT RUN. Les débits sont donnés en NET, métrique « Débits
visés » de l'ADR : symboles de données de 256 octets par état × états/s ÷ (1 + ε) × 0,998, ε
toujours indiqué.

Pièces : `research/reports/data/ff1_L3/` (CSV et texte). Code : `crates/softfec` (table des codes
FF1), `crates/fast/src/ff1/` (format, rendu, récepteur), `crates/fast/tests/ff1_*.rs`,
`crates/fast/examples/ff1_bench.rs` (mesures longues), `crates/fast/labreplay` (outil hors
workspace : comparaison au rendu du labo, canal `vq-sim`, chaîne produit sur A-d1),
`crates/softfec/labref` (vecteurs du labo).

## 1. En bref

| Critère (ADR 0012, lot L3, et tâche) | Résultat | Étiquette |
|---|---|---|
| Codes alignés dans `vq-softfec`, vecteurs du labo | LDPC(18720, 6240), (16576, 8288), (18088, 10336) : matrices, mots de code et décisions du flottant identiques au labo (3 codes, 6 mots, 18 décodages) ; vecteurs figés de l'entier (9 cas ajoutés, les 39 d'origine inchangés) ; `BlockCodec` vérifié (charge 776 / 1 032 / 1 288 o, CRC32C, brouillage, lots de 16) | TEST |
| Seuils BI-AWGN contre LDPC(16128) de même rendement | écart ≤ 0,02 dB (1/3 : 1,301 contre 1,319 dB de la limite ; 1/2 : 0,877 contre 0,877 ; 4/7 : 0,851 contre 0,855) ; plancher apparié identique à 1 bloc près sur 10 000 ; entier = flottant au seuil | SIMULATION (canal synthétique BI-AWGN) |
| (a) boucle idéale rendu → réception, 0 bit faux sur 200 états | **réussi** (relancé après corrections) : 12 réglages (M ∈ {20, 12} × c ∈ {2, 3} × codes 0, 1, 2), 3200 × 2000, 200 états chacun, 115 200 blocs, 0 perdu, 0 bit faux, une époque | TEST |
| (b) amorçage sans connaître L × H | **réussi** sur 3200 × 2000, 2560 × 1600, 2560 × 1440, 1920 × 1080 (M = 20) et 3200 × 2000 à M = 12, caméra idéale et dégradée, 20 poses tirées au hasard par écran et par caméra (relevé après relecture : le premier passage ne comptait que 15 images distinctes) : 200 / 200, toutes par lecture directe (« Anchored ») ; médiane 0,66 à 1,43 ms hors détection des marqueurs ; secours (balayage, énumération) exercés par estimations biaisées | TEST |
| (c) caméra synthétique dégradée et canal `vq-sim` | caméra des tests (flou, bruit, déformation, obturateur, marqueur effacé), 24 états × 12 réglages : 0 bloc perdu ; `vq-sim typical` 3840 × 2160, 153 états : BLER 0 (S), 0,96 % (R), 2,0 % (4/7), 0 (3 px) ; 0 charge fausse | SIMULATION |
| (d) vecteurs dorés figés (image → charges utiles) | 3 réglages figés (empreintes d'image, π, bourrage, graines, 9 + 3 + 9 charges) ; rendu et aller-retour par le récepteur vérifiés | TEST |
| (e) non-régression L1 sur A-d1 (±1 bloc) | **réussi** : 2 142 lignes de `blocks.csv` sur 2 142 identiques (écart 0) ; en plus, chaîne produit `BlockCodec` + π FF1 sur les états réels : 348 / 348, 396 / 396, 360 et 359 / 360 | REJEU |
| (f) entrées hostiles | **réussi** : image tronquée / nulle / débordante, bandeaux corrompus, bandeau menteur (autre écran), compteur qui recule (nouvelle époque), charges de longueur fausse, formats absurdes, écran figé ; après relecture, en plus : changement de `M` ou d'écran en cours de flux (réamorçage), horodatages et `dropped_before` extrêmes, image à cheval entre deux sessions, redémarrage filmé en cours d'image : erreurs propres, aucune panique, aucun état fantôme, mémoire bornée | TEST |
| Rendu identique au labo (éléments communs) | 0 différence : 4 125 398 pixels des éléments communs d'un état (fond, marges, anneaux et marqueurs, rampes, règles), 188 067 contrôles d'uniformité des pilotes, et (ajouté après relecture) 83 558 400 pixels de règles sur 64 états consécutifs, soit les 64 codes de Gray ; grilles et pilotes aux mêmes positions ; 2 écrans × 2 cellules | TEST (`labreplay render-check`) |
| Préparation d'un état (objectif L5 : < 66 ms au p99) | **dépend de la charge** (remesuré après relecture, §5.7) : médianes 1,4 à 6,6 ms en parallèle, 4,8 à 23,9 ms sur un fil ; p99 du pool global 2,6 à 80,4 ms sans charge ajoutée (2 réglages sur 9 au-dessus de 66 ms) et jusqu'à 282,5 ms avec 16 fils de charge ; seul le fil unique est resté sous 66 ms au p99 partout (≤ 58,7 ms, 19 réglages) ; la boucle idéale montre aussi des p99 de rendu de 7,6 à 114,4 ms | TEST (ce PC, machine partagée, charge relevée) |
| Suites de tests des deux crates | voir §7 | TEST |

Un défaut réel a été trouvé et corrigé par la boucle idéale (§5.1) : de fausses détections de
marqueur naissent dans le bandeau à tout M (cellules M × M), et la règle de sélection du labo
peut en préférer une au vrai marqueur (vu à M = 12).

Deux relectures adverses ont ensuite relevé quatorze constats, treize distincts (l'allocation
par état du rendu était relevée deux fois) ; tous ont été reproduits et sont fondés ; chacun est
corrigé (code et test, ou mesure republiée, ou texte) : §10. Aucun n'a mis en évidence de charge
fausse rendue comme bonne.

## 2. Spécification du format FF1 v1 (référence des lots suivants)

Implémentation de référence : `crates/fast/src/ff1/` (`geometry.rs`, `banner.rs`, `packet.rs`,
`render.rs`). Tout ce qui n'est pas redéfini ici est lab-frame v2 (`research/lab/docs/FORMAT.md` §2 à §5).
Changer un élément de cette section change l'octet de version.

### 2.1 Trame

- Image `L × H` à la résolution exacte de l'écran, un code sRGB par pixel (R = V = B), sans mise
  à l'échelle. Module `M` ANNONCÉ (défaut 20 ; s'il ne tient pas, le plus grand module avec
  `L ≥ 84M` et `H ≥ 30M`, au moins 6). Rectangles en pixels entiers, demi-ouverts.
- Fond 188 ; anneaux blancs 8M × 8M en `(M, M)`, `(L − 9M, M)`, `(L − 9M, H − 9M)`, `(M, H − 9M)` ;
  marqueurs ArUco `DICT_4X4_50` IDs 0..3 (carrés noirs 6M × 6M, motifs de `vq_phy::aruco`) ;
  rampes `[10M, L − 10M) × [7M, 9M)` et `× [H − 9M, H − 7M)` en 4 plages égales centrées :
  0, 0, 255, 255 (noir, niveau 0, niveau 1, blanc) ; règles `[M, 9M)` et `[L − 9M, L − M)` ×
  `[10M, H − 10M)`, 12 bandes de `⌊8M/12⌋` px centrées, bande `2i` = bit `5 − i` de
  `gray(compteur mod 64)`, bande `2i + 1` = complément (blanc = 1) ; zone de données
  `[10M, L − 10M) × [10M, H − 10M)`.
- **Seul changement géométrique** : bandeaux en `[10M, 74M) × [2M, 6M)` (haut) et
  `[10M, 74M) × [H − 6M, H − 2M)` (bas), 64 × 4 cellules de M × M, ligne-major, bit 1 = blanc.
- Grille : cellules de `c` px (`c` ∈ {2, 3, 4} accepté ; 2 par défaut, 3 en repli ; ensemble porté
  à {2, 3, 4, 6, 8, 12} par la révision FF1-H, lot A5, §2.9), `⌊(L − 20M)/c⌋`
  colonnes × `⌊(H − 20M)/c⌋` rangées, centrée dans la zone de données ; pilotes au pas 8 (cellules
  `cx mod 8 = cy mod 8 = 4`) ; cellules de données = les autres, rang ligne-major.
- Contrôlé contre le rendu du labo (`ff1-labreplay render-check`) : `render_check.csv` (un état
  complet, puis les règles sur 64 états consécutifs).

### 2.2 Bandeau (20 octets gros-boutistes + CRC32C + RS(32, 24), haut et bas identiques)

| Octets | Contenu | Règle de lecture |
|---|---|---|
| [0] | 0xF1 | autre valeur : bandeau « étranger » (2 = lab-frame v2), ignoré |
| [1] | drapeaux : bit 0 = mode mire ; révision FF1-H (§2.9) : bit 1 = session à types mêlés, bits 2-3 = période | bits 4 à 7 non nuls, bits 2-3 sans bit 1, `v = 3`, bit 1 avec la mire : refusé |
| [2..4], [4..6] | `L`, `H` (u16) | `1 ≤ L, H ≤ 8192`, `L ≥ 84M`, `H ≥ 30M` |
| [6] | `M` | `6 ≤ M ≤ 64` |
| [7] | `c` (4 bits forts) ‖ code (4 bits faibles) : le TYPE de l'état | `c` ∈ {2, 3, 4, 6, 8, 12} (révision FF1-H ; `2 ≤ c ≤ 4` avant) ; code du jeu admis (0 à 3 ; 4 à 6 avec `--experimental-codes`) |
| [8..12] | compteur d'état u32, départ aléatoire à chaque démarrage | positions modulo 2³² |
| [12..20] | étiquette `ManifestV1::tag` | mode mire : 0 exigé |

Contrôles supplémentaires avant toute allocation : cellules de données ≤ 4 194 304 (π et π⁻¹ :
32 Mo au plus) et au moins un bloc. Un bandeau valide dont `L/M` et `H/M` s'écartent de plus de
5 % de l'estimation tirée des marqueurs est compté « géométrie incohérente » et ignoré.

### 2.3 Amorçage (récepteur qui ne connaît ni L × H, ni M, ni le code)

Dans le repère des modules (`x / M`), la trame ne dépend que de `A = L/M` et `B = H/M`, et le
bandeau haut est en `[10, 74) × [2, 6)` pour tout écran. Le récepteur (`ff1::front::bootstrap`) :
(1) estime `(A, B)` par les marqueurs (écarts dans le repère d'un marqueur, puis minimisation du
résidu de l'homographie des marqueurs), lit les bandeaux à cette homographie (« Anchored ») ;
(2) sinon balaie `A` puis `B` par pas de 0,3 % sur ±4,5 %, en lisant chaque fois LES DEUX
bandeaux (« Scanned » ; corrigé après relecture : le balayage de `A` ne lisait que le bandeau
haut, un bandeau haut masqué renvoyait à l'énumération) ; (3) en secours, énumère 24 écrans
courants × modules {20, 12, défaut du labo, défaut FF1} proches de `(A, B)`, chacun lu à sa
géométrie exacte, contrôlés par RS, CRC et égalité de `L`, `H`, `M` lus (« Enumerated »,
`front::bootstrap_enumerate`). Le balayage (±4,5 %) plus la tolérance de lecture (≈ ±0,6 %,
TEST) couvrent presque toute la fenêtre de concordance (5 %) : sur 96 essais à estimation
biaisée de 0 à 6 % (4 écrans dont 2000 × 1250 hors liste, bandeau haut visible ou masqué,
TEST), aucun n'a atteint l'énumération (balayage réussi jusqu'à 5,0 à 5,2 % selon l'écran,
échec propre au-delà ; `work/ff1/L3/fix/boot_bias.log`, sonde `fix/dbg/tests/boot.rs`) ; elle n'est donc
exercée que directement (`ff1_bootstrap.rs::enumeration_reads_listed_screens_only`).
Le bandeau donne alors `L × H × M`, la cellule et le code : la géométrie est recalculée et
l'image relue.

**Réamorçage** : une session établie dont aucun bandeau n'a été lu pendant 8 images
verrouillées (≈ 0,27 s à 30 i/s, `front::REBOOTSTRAP_AFTER`) relance l'amorçage, puis toutes les
8 images ; un bandeau d'une autre session (autre `M`, autre écran, autre étiquette) est adopté :
nouvelle époque. Sans cela, un émetteur redémarré avec un autre `M` ou sur un autre écran
n'était plus jamais lu (constat de relecture, reproduit : 0 bandeau lu sur 12 images).

### 2.4 Flux, permutation π, bourrage

- `D` cellules de données, `n` bits par bloc, `B = ⌊D/n⌋` blocs par état, `D − B·n` bits de
  bourrage.
- π (`interleave::ff1`), la même pour tous les états : `p = [0, 1, …, D − 1]` ; état
  SplitMix64 `s = 0x4646_3150_4552_4D31 ⊕ D` ; pour `i = D − 1, D − 2, …, 1` :
  `s ← s + 0x9E37_79B9_7F4A_7C15 (mod 2⁶⁴)`, `x = mix64(s)` (finaliseur SplitMix64 :
  `z ^= z >> 30 ; z *= 0xBF58_476D_1CE4_E5B9 ; z ^= z >> 27 ; z *= 0x94D0_49BB_1331_11EB ;
  z ^= z >> 31`), `j = ⌊x · (i + 1) / 2⁶⁴⌋` (produit 128 bits, partie haute), échanger
  `p[i]` et `p[j]` ; π = `p`. `flux[i]` est porté par la cellule de données de rang `π[i]`.
  Vecteurs (recalculés par un script Python indépendant, `data/ff1_L3/pi_vector.py`, figés par
  `interleave::tests::ff1_permutation_matches_the_specification_vector`) : `D = 16` →
  `[5, 7, 2, 13, 3, 12, 11, 9, 4, 15, 6, 0, 10, 1, 8, 14]` ; `D = 1 102 500` (3200 × 2000,
  M = 20, c = 2) → π commence par `682715, 1087929, 578105, 256978, 359276, 560440, 817752,
  889390` et finit par `59377, 670279, 700102, 547049`.
- Bloc `j` = `flux[j·n .. (j+1)·n]` = bits émis par `BlockCodec` (mot de code brouillé).
- Bourrage : `flux[B·n + k]` = bit `k` du flux 4 du générateur, CONNU du récepteur.
- Générateur (`FORMAT.md` §2) : `clé = stream_key(étiquette_u64, 0xF1, compteur, flux)`,
  `étiquette_u64` = les 8 octets de l'étiquette en gros-boutiste ; flux 3 = niveaux des pilotes
  (`symbol_16(3·idx) mod 2`), flux 4 = bourrage (`symbol_1(k)`), flux 5 = mire.

### 2.5 Codes, brouillage, blocs

| Id | Code | Rendement | m | Charge `8 + 256·m` | Statut |
|---|---|---|---|---|---|
| 0 | LDPC(18720, 6240) | 1/3 | 3 | 776 o | réglage S, défaut |
| 1 | LDPC(16576, 8288) | 1/2 | 4 | 1 032 o | réglage R |
| 2 | LDPC(18088, 10336) | 4/7 | 5 | 1 288 o | réservé, exploratoire |

Codes `LdpcCode::standard` (profils, α et graine canonique du labo), `vq_softfec::FF1_CODES`,
`LdpcCode::ff1(id)`. Bloc = `BlockCodec` (charge, CRC32C gros-boutiste, encodage IRA,
brouillage). Graine du bloc `j` de l'état `s` : `mix64(étiquette_u64 ⊕ mix64((s << 16) | j))`.
Décodage : LLR `i8` (échelle 8), débrouillage, `IntMinSum` par lots de 16, 50 itérations au plus ;
charge rendue seulement si syndrome nul ET CRC juste ET en-tête de bloc bien formé.

### 2.6 Charge utile d'un bloc

| Octets | Contenu |
|---|---|
| [0] | type : 0 données ; 1 manifeste et données ; 2 bourrage ; autre : refusé |
| [1..4] | ESI du premier symbole (u24, gros-boutiste) ; dernier ESI ≤ 2²⁴ − 1, sinon refusé |
| [4..8] | numéro de chunk (u32, gros-boutiste) = `block` de `vq-rx` |
| [8 + 256·i ..] | case `i` (`i = 0..m`) |

Type 0 : cases = symboles d'ESI `esi … esi + m − 1`. Type 1 : case 0 = `ManifestV1` (256 o),
cases 1 à `m − 1` = symboles `esi … esi + m − 2` ; l'ADR place un bloc de type 1 en tête de
chaque état (politique de l'émetteur, lot L4/L5). Type 2 : ignoré par le transport (à 0 ; en
mode mire, charge publique). Types de `ff1::packet` : `[u8; 256]`, `u32`, `[u8; 8]`, ceux de
`Receiver::ingest_symbol(tag, block, esi, &[u8; 256])` et `ingest_manifest(tag, &[u8; 256])`
(`BlockView::symbols()` rend des `&[u8; 256]` empruntés, sans copie).

### 2.7 Mode mire

Drapeau bit 0, étiquette nulle ; charge du bloc `j` de l'état `s` = en-tête de type 2 (ESI 0,
chunk = compteur) puis octets du flux 5 (`ff1::mire_payload`). Le récepteur la connaît : il peut
compter les erreurs sans fichier (séance B).

### 2.8 Tailles et débits NET (CALCUL, `debits_calcul.csv`, script `debits_calcul.py`)

Écran 3200 × 2000 (écran A). ε : « défaut » = 10 % (défaut provisoire de l'ADR) ; « R » = 6,8 %
(table D5, p ≤ 3 %, réglage R).

| M | c | Cellules de données | Pilotes | Code | Blocs / état | Bourrage (bits) | Symboles / état | NET à 14,475 états/s (écran A) | NET à 15 états/s (120 Hz exacts, hors écran A) |
|---|---|---|---|---|---|---|---|---|---|
| 20 | 2 | 1 102 500 | 17 500 | 0 (S) | 58 | 16 740 | 173 | 568,0 (ε 10 %) | 588,6 |
| 20 | 2 | 1 102 500 | 17 500 | 1 (R) | 66 | 8 484 | 263 | 863,5 (ε 10 %) ; 889,4 (ε 6,8 %) | 894,8 ; 921,6 |
| 20 | 2 | 1 102 500 | 17 500 | 2 (4/7) | 60 | 17 220 | 299 | 981,7 (ε 10 %) | 1 017,3 |
| 20 | 3 | 489 450 | 7 839 | 0 | 26 | 2 730 | 77 | 252,8 | 262,0 |
| 20 | 3 | 489 450 | 7 839 | 1 | 29 | 8 746 | 115 | 377,6 ; 388,9 | 391,3 ; 403,0 |
| 20 | 3 | 489 450 | 7 839 | 2 | 27 | 1 074 | 134 | 439,9 | 455,9 |
| 12 (ESPÉRÉ) | 2 | 1 282 050 | 20 350 | 0 | 68 | 9 090 | 203 | 666,5 | 690,7 |
| 12 (ESPÉRÉ) | 2 | 1 282 050 | 20 350 | 1 | 77 | 5 698 | 307 | 1 007,9 ; 1 038,1 | 1 044,5 ; 1 075,8 |
| 12 (ESPÉRÉ) | 2 | 1 282 050 | 20 350 | 2 | 70 | 15 890 | 349 | 1 145,8 | 1 187,4 |
| 12 (ESPÉRÉ) | 3 | 568 817 | 8 979 | 0 | 30 | 7 217 | 89 | 292,2 | 302,8 |
| 12 (ESPÉRÉ) | 3 | 568 817 | 8 979 | 1 | 34 | 5 233 | 135 | 443,2 ; 456,5 | 459,3 ; 473,1 |
| 12 (ESPÉRÉ) | 3 | 568 817 | 8 979 | 2 | 31 | 8 089 | 154 | 505,6 | 524,0 |

Symboles / état = `B·m − 1` (case du manifeste déduite). Ces débits sont des plafonds avant
pertes non couvertes par ε ; aucun n'est mesuré. Ils retrouvent ceux de l'ADR (S 568, R 889,
R+ 1 038, R++ 1 146). Le fichier donne aussi 3840 × 2160 et ε à p = 0.

Lecture (ajoutée après relecture) :

- **15 états/s : hors de portée de l'écran A.** L'écran A est mesuré à 115,8 Hz ; à la tenue 8
  il donne 14,475 états/s (ADR D2). La colonne « 15 états/s » ne vaut que pour un écran à
  120 Hz exacts ; son 1 017,3 au 4/7 n'est pas un débit de l'écran A.
- **Lignes M = 12 : ESPÉRÉ** (comme dans l'ADR, « Débits visés ») : M = 12 n'a jamais été
  filmé (séance B) ; le 4/7 n'a été rejoué qu'à M = 20.
- **Face aux mesures** (`LAB_seance1` §9.4 et §9.5, REJEU aveugle de la rafale `A-d1-r2`, une
  visite de 6 états par condition, M = 20, `bin-c2`, métrique de l'ADR, ε = 10 %) : réglage S
  572,7 Kio/s en ponctuel, **borne basse 349,1** ; réglage R 870,6, borne basse 530,8 ; 4/7
  989,8, borne basse 603,4. Les plafonds CALCUL ci-dessus (568,0 ; 863,5 ; 981,7) sont donc
  atteints en ponctuel sur 6 états, mais **500 Kio/s n'est pas établi par le réglage S** (il
  faudrait ≥ 27 états sans échec, §9.5) et **1 024 Kio/s n'est établi par aucun réglage** :
  même le ponctuel du 4/7 est sous 1 024 dans la métrique de l'ADR (il y faudrait ε ≤ 6,3 %).
  Ces chiffres ne sont pas des transferts : codes rejoués en coset, jamais affichés.

### 2.9 Sessions à types mêlés (révision FF1-H de l'ADR 0012, lot A5, 2026-12-05)

Une session peut alterner, d'un état à l'autre, jusqu'à 6 TYPES (cellule `c`, code), tous
porteurs de symboles RaptorQ nouveaux du même fichier (même manifeste, même étiquette, bloc 0 de
chaque état porteur du manifeste). Une session à UN type est identique octet pour octet à FF1
v1 (vecteurs figés inchangés) ; l'octet de version reste 1.

- **Programme** : liste ordonnée `c<cellule>:<code>x<nombre>` (ex. `c2:3x10,c2:0x6`), de 1 à 6
  types distincts, période `p = Σ k_t` ∈ {16, 32, 64}. Type de l'état de compteur `x` :
  `T[x mod p]` (`p` divise 2³² : la règle tient au rebouclage du compteur). Disposition :
  types placés par fréquence croissante, le plus fréquent prend les cases restantes ; un type de
  `k` états essaie les décalages `o` ∈ [0, ⌈p/k⌉) aux positions `o + ⌊j·p/k⌋`, retient le
  décalage tout libre qui maximise la plus petite distance cyclique aux cases prises (égalité :
  plus petit `o`), sinon avance chaque position jusqu'à la première case libre (déplacement
  total minimal). Vecteurs : `ff1::program` (G-A, G-C, P-A, P-C, contrôlés contre la fonction
  Python versée `apres_c0_ff1h_programmes.py`).
- **Octet [1]** : bit 0 mire ; bit 1 `FLAG_MIXED` ; bits 2-3 `v`, `p = 16·2^v` (`v` ∈ {0, 1, 2}) ;
  bits 4 à 7 à 0. Refusés (`ReservedFlags`, avant le format) : `v = 3`, bits 2-3 sans bit 1, bit
  1 avec la mire, bits 4 à 7.
- **Octet [7]** : le type de CHAQUE état (cellule et code). Cellules {2, 3, 4, 6, 8, 12}.
  Capacité par écran : à M = 20, c8 n'a aucun bloc sur 1920 × 1080, c12 aucun sur 2560 × 1440 ;
  un programme est validé type par type sur l'écran réel (`Ff1Program::capacities`).
- **Identité de session** : bit 1 à 0, comme FF1 v1 (format, drapeaux, étiquette) ; bit 1 à 1,
  clé (L, H, M, drapeaux, étiquette) SANS cellule ni code (`Ff1Header::session_key`) : un
  changement de type n'ouvre ni session ni époque.
- **Géométries** : une par type ; π ne dépend que de `D`, donc une π par cellule (partagée).
  Bornes : 6 géométries de session + 1 étrangère ; π de la session ≤ 65 Mio, géométrie
  étrangère ≤ 32 Mio (`SESSION_PERM_BYTES_BOUND`, `GEOMETRY_PERM_BYTES_BOUND`).
- **Récepteur** : table `T` remplie par les bandeaux (type de l'octet [7], compteur), entrée
  contestée par une lecture contraire jusqu'à deux lectures concordantes consécutives,
  septième type refusé, remise à zéro à chaque nouvelle session ou époque ; un état n'est
  démodulé qu'à la géométrie de son type ; une image à cheval sur deux types donne deux
  observations. Étalonnage et égaliseur à voisinage : un par cellule, communs aux codes de la
  cellule ; codec LDPC plafonné du temps réel : un par type.

## 3. Bibliothèque (ce que les lots suivants branchent)

- **Émission (L5)** : `Ff1Geometry::new(format)` (une fois, partagée en `Arc`),
  `Ff1Renderer::new(geo, drapeaux, étiquette)`, puis `render_state(compteur, &[charges])` →
  `&[u8]` de `L × H` octets. Tampons réutilisés d'un état à l'autre : image, flux, cellules,
  niveaux des pilotes, charges de la mire ; aucune allocation proportionnelle à l'image ou au
  flux par état (corrigé après relecture : les niveaux des pilotes, 17 500 octets en
  3200 × 2000, et les charges de la mire étaient alloués à chaque état ; contrôlé par lecture
  du code, un allocateur compteur exigerait `unsafe`, interdit) ; restent les allocations
  internes éventuelles de `rayon` en mode parallèle. Fils : `set_parallel(false)` (un fil),
  `set_thread_pool(Some(pool))` (pool `rayon` dédié et borné ; voir §5.7 pour le choix) ;
  `last` donne les durées. `render_mire(compteur)`. Fonction unique
  `ff1::render_state(&Ff1Header, &[charges]) → Vec<u8>`.
- **Paquets (L4)** : `packet::build_payload`, `padding_payload`, `BlockView::parse`,
  `BlockHeader` ; `Capacity` (blocs, `m`, symboles par état) sans rien construire.
- **Réception (L6)** : `Ff1Receiver::new(config)`, `push_frame(&FrameInput)` → `Ff1Step`
  (bilan du front, compteurs d'époque et de bornes, observations retenues, états clos décodés :
  `StateDecoded { session, report, calib, blocks }`), `flush()`. **L'ingestion (L4) lit
  l'étiquette dans `StateDecoded::session`** (format, drapeaux, étiquette du décodeur qui a
  traité l'état, compteur de l'état), jamais dans la session courante du récepteur, qui a pu
  changer pendant que l'état était décodé sur un autre fil (corrigé après relecture : l'état ne
  portait que son époque). Briques séparables pour les fils du
  lot L6 : `Ff1Front::process` (par image), `StateAssembler` (positions = compteur modulo 2³²,
  `close_oldest`), `combine(Mean)`, `Ff1StateDecoder::decode` (étalonnage, π⁻¹, lots),
  `decode::{deinterleave, decode_blocks}`.
- Compte rendu par état (`StateReport`) : images, cellules observées, cellules de référence
  (pilotes + bourrage) et celles dont la décision dure égale le niveau émis, exclusion de la
  fenêtre d'étalonnage, blocs décodés, perdus par raison (non-convergence, CRC, effacé),
  rejetés (en-tête mal formé), itérations cumulées et maximales, durées.
- Bornes : au plus 4 états ouverts (le plus ancien est clos et décodé), 8 observations par
  état, états clos ignorés ; compteur qui recule de plus de 16 états ou saute de plus de 2¹⁶,
  ou changement de session (format, drapeaux, étiquette) : nouvelle époque, états ouverts
  abandonnés et comptés, étalonnage remis à zéro. Une image à cheval sur un redémarrage de
  l'émetteur (même session, nouveau compteur) n'ouvre qu'une époque : les compteurs de cette
  image à plus de 16 états de celui qui l'a ouverte (ancien passage) et leurs observations sont
  ignorés (corrigé après relecture : deux époques et un état perdu).
- Sessions dans une image : les rangées d'une moitié d'image dont le bandeau appartient à une
  autre session sont écartées (`foreign_rows`) ; dans l'image même d'un changement de session,
  une moitié sans bandeau de la nouvelle aussi (corrigé après relecture : la moitié de
  l'ancienne session était résolue contre le bandeau de la nouvelle, créant un état fantôme
  jamais émis, décodé à 0 bloc). En plus, un état dont moins de 75 % des cellules de
  référence s'accordent avec le niveau émis (≈ 50 % sous une mauvaise identité) est retiré de
  la fenêtre d'étalonnage des états suivants (`MIN_REFERENCE_AGREEMENT`) ; un état réel faible
  mais bien identifié y reste (ses étiquettes de référence sont justes).
- Entrées hors image : horodatages extrêmes ou qui reculent, `dropped_before` et rangs d'image
  maximaux sont traités en arithmétique saturée ou vérifiée (front FF1, front L1, assemblage,
  prédiction) : aucune panique de débordement (corrigé après relecture).
- **Sessions à types mêlés (révision FF1-H, lot A5, §2.9)** : `ff1::program` (`Ff1Program::parse`,
  `type_at`, `slots`, `flags`, `capacities`, `most_robust`, `MAX_TYPES = 6`) ;
  `Ff1GeometryCache` (6 géométries, π partagée par cellule) et `Ff1Geometry::new_sharing` ;
  `Ff1Renderer::new_typed(géométries, drapeaux, étiquette)`, `render_typed(type, compteur,
  &[charges])`, `header_of(type, compteur)` ; côté émission, `vq_sched::Ff1StateProducer::
  with_program` (états `{ counter, kind, format, specs, payloads }`). Réception : chaque
  `StateObservation` porte son type (`kind`, octet [7]) ; `ff1::types` (`TypeTable`,
  `TypeFilter` = tous, `exclude-densest`, `robust` ou liste, `SkipPolicy`) ;
  `Ff1ReceiverConfig { types, skip_policy, .. }` ; `Ff1FrameOutput` porte `type_drops`,
  `untyped_rows`, `contested_rows` ; `StateDecoded::session` porte le format (cellule, code)
  de SON état (l'ingestion lit `m` dans le code de chaque état, `vq-rx` inchangé).

## 4. Codes alignés dans `vq-softfec` (point 1 de la tâche)

- `FF1_CODES`, `ff1_symbols_per_block`, `LdpcCode::ff1`, `ff1_codes()` ; `STANDARD_CODES`
  inchangé (le banc et la conformité des 12 codes ne bougent pas).
- Vecteurs du labo : `labref vectors-ff1` → `tests/vectors/lab_ldpc_ff1_vectors.txt`
  (empreinte de `H`, 2 mots de code, 3 décodages du mot nul, 3 de mots non nuls avec valeurs
  spéciales, par code), vérifiés par `lab_conformance.rs` ; la régénération des vecteurs des 12
  codes standard donne un fichier identique (le code du labo n'a pas changé). Corrigé après
  relecture : le contrôle de `H` portait sur le code RECONSTRUIT par `LdpcCode::standard`, le
  code de production n'étant relié que par `(n, k)` ; il vérifie désormais aussi l'empreinte de
  `H`, la graine, α et le profil du code de PRODUCTION (`ff1_codes()` = `LdpcCode::ff1(id)`, et
  `standard_codes()`). `labref vectors-ff1` relancé : fichier identique.
- Vecteurs figés de l'entier : 9 lignes ajoutées EN FIN de `int_decoder_vectors.txt` (σ = 0,80 /
  0,90 / 1,00 × limite ; les 39 lignes d'origine sont identiques octet pour octet ; le contrôle
  passe de 39 à 48 cas). Le décodeur entier n'a pas été modifié.
- `BlockCodec` (TEST, `tests/block.rs`) : capacité `8 + 256·m`, aller-retour sans bruit, CRC32C
  en fin d'information, mauvaise graine → non-convergence, contenu constant équilibré (47 à 53 %
  de uns), lots de 16 = décodages seuls à 0,85 × la limite.
- Seuils (SIMULATION, BI-AWGN, `softfec_bench ff1`, 2 000 blocs, revalidation sur 8 000 ;
  `softfec_ff1_thresholds.csv`, `softfec_ff1_floor.csv`) :

| Code | σ à BLER 1 % (flottant / entier) | Écart à la limite (dB) | Plancher +0,5 dB (échecs / 10 000, fl. / ent., mots faux) | +1 dB |
|---|---|---|---|---|
| LDPC(18720, 6240) | 1,1163 / 1,1163 | 1,301 | 0 / 0 | 0 / 0 |
| LDPC(16128, 5376) | 1,1139 / 1,1139 | 1,319 | 0 / 0 | 0 / 0 |
| LDPC(16576, 8288) | 0,8847 / 0,8847 | 0,877 | 4 / 5 (4 mots faux) | 0 / 1 |
| LDPC(16128, 8064) | 0,8847 / 0,8843 | 0,877 / 0,881 | 3 / 4 (3 mots faux) | 1 / 1 (1 mot faux) |
| LDPC(18088, 10336) | 0,7979 / 0,7979 | 0,851 | 10 / 10 | 3 / 4 |
| LDPC(16128, 9216) | 0,7976 / 0,7976 | 0,855 | 13 / 13 | 5 / 5 |

  Les codes alignés valent les codes de 16 128 bits au même rendement (± 0,02 dB) ; le plancher
  de l'entier ne diffère pas du flottant de plus d'un bloc sur 10 000 : la question des messages
  `i16` (ADR 0011) reste ouverte mais ces codes ne la rendent pas plus pressante. Les mots faux à
  syndrome nul existent au rendement 1/2 (4 sur 10 000) : le CRC32C par bloc reste indispensable.
  Test rapide ajouté (`threshold.rs`, 96 blocs par code).

## 5. Résultats des critères

### 5.1 (a) Boucle idéale (TEST, `ideal.csv`)

Rendu → image prise telle quelle comme capteur (homographie identité, échelle 1) → récepteur
complet sans rien savoir de l'émetteur (amorçage, bandeaux, règles, recalage, moyenne,
a-hist64x2-w8 sur pilotes et bourrage, π⁻¹, `BlockCodec` par lots de 16). 3200 × 2000, compteur
de départ 0xFFFFFF00, 200 états par réglage, une image par état, charges conformes (bloc 0 de
type 1).

| M | c | Code | Blocs / état | Blocs envoyés | Décodés | Perdus | Bits faux | Itérations moyennes |
|---|---|---|---|---|---|---|---|---|
| 20 | 2 | 0 / 1 / 2 | 58 / 66 / 60 | 11 600 / 13 200 / 12 000 | tous | 0 | 0 | 0 |
| 20 | 3 | 0 / 1 / 2 | 26 / 29 / 27 | 5 200 / 5 800 / 5 400 | tous | 0 | 0 | 0 |
| 12 | 2 | 0 / 1 / 2 | 68 / 77 / 70 | 13 600 / 15 400 / 14 000 | tous | 0 | 0 | 0 |
| 12 | 3 | 0 / 1 / 2 | 30 / 34 / 31 | 6 000 / 6 800 / 6 200 | tous | 0 | 0 | 0 |

**Réussi** (après correction). Le premier passage a perdu UN état sur 200 à M = 12, c = 2,
code 0 (68 blocs, aucune charge fausse) : sur l'image du compteur 0xFFFFFF98, le détecteur
trouve dans le bandeau haut (cellules de M × M = 12 × 12 px, comme les modules des
marqueurs À TOUT M) un quadrilatère de 139 × 48 px lu comme le marqueur 3 avec une distance de
Hamming 0. Le risque n'est pas propre à M = 12 (corrigé après relecture ; `markers.csv`, TEST,
`ff1_bench markers`, 200 images rendues de la boucle idéale, caméra identité) : faux candidats
d'identifiant 0..3 à plus de 2 px du vrai marqueur dans 3 images sur 200 à M = 20 (5 candidats)
et 5 sur 200 à M = 12 (10 candidats) ; la règle du labo en retient un dans 0 image à M = 20 et
1 à M = 12, la règle FF1 dans aucune. La règle de choix du labo
(plus grand à Hamming égal) le préférait au vrai marqueur 3, l'homographie était fausse (résidu
nul sur les 13 coins restants d'un ajustement dégénéré), les bandeaux illisibles et les règles
lues ailleurs : 30 « états » fantômes de quelques rangées. Corrections (FF1 seulement, le front
L1 du labo garde sa règle pour la non-régression) : `select_markers` écarte les détections dont
un côté dépasse 1,6 fois un autre puis celles hors d'un facteur 2 de la taille médiane ; une
rangée résolue à plus de 3 états du compteur du bandeau qui l'ancre (8 s'il est prédit) est
rejetée ; une observation plus ancienne que le compteur courant au-delà du recul toléré ne
rouvre pas d'état. Test de régression : `ff1_bootstrap.rs::false_marker_in_the_banner_is_not_selected`
(il affirme désormais que la règle du labo retient bien la fausse détection : le cas est
exercé).
Relancé en entier après les corrections des relectures (`ideal.csv` remplacé ; charge machine
11 % avant, 14 % après, autres agents actifs) : mêmes résultats, 115 200 blocs sur 115 200, 0
perdu, 0 bit faux, une époque par réglage. Durées (indicatives, ce PC, 32 fils, rendu et
réception enchaînés dans le même processus) : rendu p50 2,5 à 3,3 ms mais **p99 7,6 à
114,4 ms** (au premier passage : p99 jusqu'à 54,1 ms, omis alors du §1 : voir §5.7) ;
récepteur 47 à 78 ms médians par image, p99 209 à 380 ms (décodage compris).

La suite de tests contient la même boucle réduite (1280 × 800, M = 8, 40 états × 3 codes ×
c ∈ {2, 3}, compteur traversant 2³²) : `ff1_loop.rs`.

### 5.2 (b) Amorçage (TEST, `bootstrap.csv`, `ff1_bootstrap.rs`)

Récepteur neuf, une seule image par essai. Corrigé après relecture : le premier passage
annonçait « 5 / 5 × 3 caméras » et « 75 / 75 essais », qui n'étaient que 15 images distinctes
(5 écrans × 3 caméras de pose fixe) relues 5 fois chacune. Remesuré avec **20 poses tirées au
hasard par écran et par caméra** (200 images distinctes, un état différent par pose) : 0,8 à
1,25 px capteur par px écran, rotation ±0,06 rad, perspective ±3·10⁻⁶ par px (≈ ±1 % sur la
largeur) ; caméra idéale, ou dégradée (flou, bruit σ = 3, vignetage, déformation locale ±1 px,
graine de bruit différente par pose) :

| Écran | M | Caméra | Poses lues / 20 | Méthode | Erreur max sur `A` / `B` | Échelle (px capteur / px écran) | Amorçage p50 / max (ms) | Première image p50 (ms) |
|---|---|---|---|---|---|---|---|---|
| 3200 × 2000 | 20 | idéale / dégradée | 20 / 20 | Anchored 20 / 20 | 0,032 / 0,027 % | 0,81 à 1,22 | 1,35 à 1,43 / 33,3 | 129 |
| 2560 × 1600 | 20 | idéale / dégradée | 20 / 20 | Anchored 20 / 20 | 0,026 / 0,030 % | 0,89 à 1,25 | 0,94 à 1,24 / 2,8 | 44 à 72 |
| 2560 × 1440 | 20 | idéale / dégradée | 20 / 20 | Anchored 20 / 20 | 0,033 / 0,016 % | 0,89 à 1,25 | 0,70 à 0,76 / 1,2 | 30 à 33 |
| 1920 × 1080 | 20 | idéale / dégradée | 20 / 20 | Anchored 20 / 20 | 0,020 / 0,028 % | 0,80 à 1,24 | 0,66 à 0,69 / 1,0 | 20 à 22 |
| 3200 × 2000 | 12 | idéale / dégradée | 20 / 20 | Anchored 20 / 20 | 0,019 / 0,033 % | 0,82 à 1,24 | 0,79 à 0,92 / 2,0 | 50 à 60 |

**Réussi** : 200 images distinctes sur 200 amorcées (format et compteur justes), toutes par
lecture directe (« Anchored ») ; 0 échec.

« Amorçage » = estimation de `(A, B)` et lecture du bandeau, hors détection des marqueurs ;
« première image » = tout le traitement de l'image (détection, amorçage, construction du code et
de π, règles, démodulation). Durées sur une machine partagée et chargée par d'autres calculs.

Secours (corrigé après relecture : « codés mais jamais exercés ») : exercés par des estimations
de `(A, B)` volontairement biaisées (TEST, `ff1_bootstrap.rs`), biais de 2 % sur `A` : lu par
balayage ; biais de 2 à 3 % avec le bandeau haut masqué : lu par balayage grâce à la lecture des
deux bandeaux (avant correction : échec, renvoi à l'énumération) ; énumération appelée
directement : écrans de la liste lus à leur géométrie exacte même avec un biais de 3 % sur `A`
et `B`, écran hors liste (2000 × 1250) refusé, biais de 8 % refusé. Sur vraie image : NOT RUN
(séance B).

### 5.3 (c) Canal synthétique : taux de blocs perdus par code (SIMULATION)

**Caméra synthétique des tests de `vq-fast`** (`degraded.csv`, `ff1_bench degraded`) : écran
3200 × 2000, M = 20, flou binomial (σ ≈ 0,71 px écran), bruit σ = 3 niveaux, vignetage 25 %,
déformation locale ±1 px écran, deux images par état (l'une pure, l'autre mélangeant l'état
suivant sur un quart du capteur, obturateur déroulant), un marqueur effacé une image sur cinq ;
24 états par réglage, compteur de départ 0x00C0FFEE.

| px capteur / px écran | c | BLER code 0 (S) | code 1 (R) | code 2 (4/7) | Itérations moyennes |
|---|---|---|---|---|---|
| 0,92 | 2 | 0 / 1 392 | 0 / 1 584 | 0 / 1 440 | 3,0 à 3,2 |
| 0,92 | 3 | 0 / 624 | 0 / 696 | 0 / 648 | 2,0 |
| 1,2 | 2 | 0 / 1 392 | 0 / 1 584 | 0 / 1 440 | 2,3 |
| 1,2 | 3 | 0 / 624 | 0 / 696 | 0 / 648 | 2,0 |

48 images sur 48 verrouillées partout, une époque, 0 charge fausse ; relancé après les
corrections des relectures : `degraded.csv` identique octet pour octet. Cette caméra est BIEN PLUS
DOUCE que la caméra réelle (A-d1 : 6 à 8,5 % d'erreur symbole en binaire 2 px, `LAB_seance1` §9.2) :
elle vérifie la chaîne (amorçage, obturateur déroulant, marqueur manquant, moyenne, déformation),
elle ne prédit aucun taux de pertes réel.

**Canal `vq-sim`** (`sim_vqsim.csv`, `ff1-labreplay sim`) : préréglage `typical_phone` (écran LCD,
réponse 3 ms, gamma 2,2, vue inclinée 6° / −4°, occupation 85 %, PSF σ = 1 px, vignetage,
lumière ambiante, bruit de grenaille et de lecture, horloge 30 i/s avec gigue, dérive et pertes
Gilbert-Elliott) modifié : capteur 3840 × 2160, écran 120 Hz, tenue 8 (15 états/s), pose 8 ms ;
écran 3200 × 2000, M = 20 ; 300 images (10 s) par réglage, ≈ 1,0 px capteur par px écran.

| c | Code | États montrés / décodés | Blocs (états décodés) | Perdus | BLER | Itérations moyennes |
|---|---|---|---|---|---|---|
| 2 | 0 (S, 1/3) | 154 / 153 | 8 874 | 0 | 0 | 3,6 |
| 2 | 1 (R, 1/2) | 154 / 153 | 10 098 | 97 | 0,96 % | 6,9 |
| 2 | 2 (4/7) | 154 / 153 | 9 180 | 185 | 2,0 % | 11,6 |
| 3 | 0 (S) | 154 / 153 | 3 978 | 0 | 0 | 0,5 |

300 images sur 300 verrouillées, une époque, 0 charge fausse. L'état non décodé est le dernier,
vu seulement dans la dernière image. Relancé après les corrections des relectures : résultats
identiques colonne à colonne (seule la durée diffère). Ce canal n'est pas calibré sur le Galaxy S24+ ni sur
l'écran A : ces taux classent les codes, ils ne valent pas mesure (ADR 0012 L2 : BLER sur ≥ 100
états réels à la séance A).

### 5.4 (d) Vecteurs dorés (TEST, `tests/vectors/ff1_golden_vectors.txt`)

1280 × 800 ; (M = 8, c = 2, code 0, compteur 0xFFFFFFFE) ; (M = 12, c = 3, code 1, compteur 7) ;
(M = 8, c = 2, code 2, mode mire, compteur 1234). Figés : message du bandeau, tailles, CRC32C de
l'image rendue, empreinte de π, CRC32C des bits de bourrage, graines des blocs 0, 1 et dernier,
CRC32C de chaque charge. Le test re-rend les images (empreintes égales) puis les passe au
récepteur complet : chaque charge rendue a l'empreinte figée. Régénération :
`cargo test -p vq-fast --test ff1_golden -- --ignored regenerate`.

### 5.5 (e) Non-régression du lot L1 sur A-d1 (REJEU)

`ff1-labreplay run` recompilé après toutes les modifications du lot, Y COMPRIS les corrections
des relectures (front refactoré : `Locator::detect` / `fit`, `read_band_bits`,
`demodulate_binary` ; `calibrate` passant par `calibrate_with_known` ; arithmétique saturée du
front L1, de l'assemblage et de la prédiction ; statistiques d'accord des pilotes), même
commande que le passage de référence `run3` du lot L1, rafale réelle A-d1 lue en place (386
images, 313,9 s sur machine chargée, 32 fils ; binaire construit dans un répertoire de
compilation propre au lot, `D:/dev/VORQALUX/.target/ff1-revue`, l'exécutable de
`.target/ff1-labreplay` étant alors utilisé par un autre rejeu) :

- `compare_l1.txt` : **2 142 lignes de `blocks.csv` sur 2 142 identiques** (blocs corrects, mots
  faux à syndrome nul, itérations moyennes ; écart maximal 0 bloc). **Réussi** (seuil ±1 bloc).
- `ad1_summary.txt` : accord avec le labo inchangé (386 / 386 images ; 28 642 645 cellules
  identiques bit à bit au front du labo ; 18 états clos en ligne).
- Dossier de séance : liste, tailles et dates des 374 fichiers identiques avant et après
  (`seance_lecture_seule.txt` ; 375 au premier passage : entre les deux, un brut de 3,2 Go de
  `A-d1-r2` a été retiré du dossier par un autre que ce lot, qui ne lit que `A-d1`).
- `ad1_ff1_chain.csv` (ci-dessous) : identique au premier passage hors colonnes de durée.

Nouveau (`ad1_ff1_chain.csv`) : la chaîne de décodage PRODUIT de FF1 sur les états réels
assemblés par moyenne : a-hist64x2-w8 (`calibrate_with_known`, aucun bourrage sur une trame du
labo), π FF1, puis `BlockCodec` (CRC32C, brouillage de graine FF1, lots de 16) en coset : une
charge pseudo-aléatoire par bloc, encodée, dont les bits émis remplacent les bits affichés par
le labo (`λ' = λ·(1 − 2t)·(1 − 2e)`) ; succès = charge rendue égale à la charge encodée.

| Condition | LDPC(18720, 6240) | LDPC(16576, 8288) | LDPC(18088, 10336) |
|---|---|---|---|
| `bin-c2` | 348 / 348 (3,43 it.) | 396 / 396 (5,77) | 360 / 360 (9,24) |
| `bin-c2-rs` | 348 / 348 (3,50) | 396 / 396 (5,82) | 359 / 360 (9,78 ; 1 non-convergence) |
| `bin-c3-rs` | 156 / 156 | 174 / 174 | 162 / 162 |

0 charge fausse, 0 CRC faux. C'est la première exécution de `BlockCodec` (CRC, graine, débrouillage,
lots) sur des valeurs tirées d'images réelles ; ce n'est toujours pas un code FF1 AFFICHÉ (coset,
FF1_L1 §4). Écart au lot L1 (même variante, π « etat », moyenne : 360 / 360) : 1 bloc à 4/7 sur
`bin-c2-rs`, comme L1 l'avait vu avec π FF1 et la meilleure observation (359 / 360).

### 5.6 (f) Entrées hostiles (TEST, `ff1_hostile.rs`, tests unitaires)

- Image tronquée d'un octet, 0 × 0, 1 × 1, `usize::MAX × 2` : `invalid_image`, rien d'autre.
  Noire, blanche, bruit : non verrouillée, aucune session.
- Bandeaux entièrement repeints : pas d'amorçage ; dans une session établie, l'état est
  identifié par l'image précédente et ses règles et décodé.
- Bandeau valide annonçant 1920 × 1080 sur une trame 1280 × 800 : refusé (`rejected_geometry`),
  à l'amorçage comme dans une session établie (session inchangée).
- Compteur qui recule de 60 : nouvelle époque, états ouverts abandonnés (≤ 2), suite décodée.
- Charges : nombre faux → `BlockCount`, longueur fausse → `Payload { block }` ; drapeaux
  réservés, mire avec étiquette → refusés ; 8192 × 8192 en 2 px → `TooManyCells` sans allocation ;
  bandeau à 5 octets faux → `Unreadable` ; type de bloc 3, ESI au-delà de 24 bits, longueurs
  fausses → `PacketError`.
- Écran figé (30 images du même état) : 8 observations retenues, un seul décodage, les autres
  images comptées (plafond, tardives).
- Ajoutés après les relectures adverses (chaque constat reproduit d'abord avec les essais du
  relecteur, puis corrigé ; `ff1_hostile.rs`) :
  - `geometry_change_mid_stream_is_rebootstrapped` : M 8 → 12, M 12 → 8 et écran 1280 × 800 →
    1920 × 1080 en cours de flux ; réamorçage à la 8ᵉ image sans bandeau, nouvelle session
    adoptée, tous les états montrés à partir de là décodés, 0 charge fausse (avant : 0 bandeau lu
    sur 12 images, récepteur verrouillé sur l'ancienne géométrie indéfiniment).
  - `extreme_timestamps_and_drop_counts_do_not_overflow` : horodatages `i64::MIN` / `MAX`, recul
    d'une heure, `dropped_before = u64::MAX`, rangs d'image `u64::MAX` : tout est décodé, aucune
    panique (avant : « attempt to subtract with overflow », `front.rs:161`, et « attempt to add
    with overflow », `front.rs:656`). Test d'unité `schedule::previous_reference_with_extreme_timestamps`.
  - `straddling_frame_between_sessions_creates_no_phantom_state` : caméra dégradée, image à
    cheval A (état 105) / B (état 426), règles voisines mod 64 : seule l'observation de 426 est
    retenue, aucun état fantôme 425 de B (avant : l'état 425 de B, jamais émis, était créé,
    décodé à 0 bloc et compté 10 blocs perdus ; ses pilotes entraient dans l'étalonnage).
  - `misidentified_state_is_kept_out_of_the_calibration_window` : un état lu sous une autre
    étiquette ou un autre compteur (accord des références 0,4 à 0,6) ne rend rien et ne reste
    pas dans la fenêtre d'étalonnage ; l'état juste (accord 1,0) y reste.
  - `emitter_restart_filmed_mid_frame_opens_one_epoch` : redémarrage 1000 → 5 et 1000 → 1000 +
    2²⁰ avec une image à cheval : une seule époque, l'état 5 rendu, la suite décodée en entier
    (avant, 1000 → 5 : deux nouvelles époques au lieu d'une, l'état 5 abandonné).
  - Session : chaque bloc rendu par ces tests est contrôlé contre ce qui a été émis sous la
    session QUE L'ÉTAT PORTE (`StateDecoded::session`).
- Effet de bord assumé (test `corrupted_banners_…` ajusté) : une image dont les DEUX bandeaux
  appartiennent à une autre session (ici un menteur à CRC juste) ne donne plus aucune rangée à
  la session courante (avant : identifiée par prédiction) ; l'état 102, encore ouvert quand le
  compteur recule à l'image suivante, est alors abandonné avec 103.

### 5.7 Préparation d'un état : coût et fragilité sous charge (TEST, ce PC)

Constat de relecture (fondé) : le premier passage annonçait « p99 2,8 à 4,4 ms en parallèle,
PC au repos » sans relever la charge, alors que la boucle idéale du même lot montrait déjà un
p99 de rendu de 54,1 ms et qu'une relance par le relecteur (charge 14 à 33 %) donnait jusqu'à
140 ms au p99 en parallèle. Remesuré (`ff1_bench render`, 300 états par réglage et par mode,
charges préparées à l'avance, machine partagée avec d'autres agents ; charge relevée par
PowerShell avant, pendant et après chaque format : colonnes `load_*` de `render.csv`) ; quatre
modes : pool global de `rayon` (32 fils), pools dédiés de 4 et 8 fils (`set_thread_pool`), un
fil (`set_parallel(false)`).

Régimes : « ambiante » = sans charge ajoutée, machine partagée (charge relevée 46 % avant, 21 %
au départ, 0 à 59 % après chaque format) ; « + 16 fils » = 16 fils de calcul ajoutés par le banc
(`--burn 16`, charge relevée 77 % avant et pendant, 27 à 99 % après) ; « + 32 fils » = machine
saturée (100 % relevé), PARTIEL : un seul réglage (3200 × 2000, M = 20, c = 2, code 0) avant
arrêt volontaire du banc (durée). Neuf réglages sinon : 3200 × 2000 et 3840 × 2160 × (c = 2,
codes 0 / 1 / 2 ; c = 3, code 0), plus 3200 × 2000 à M = 12. Fichiers : `render.csv`,
`render_burn16.csv`, `render_burn32_partiel.csv`, résumé `render_summary.txt`.

| Régime | Mode | p50 (ms) | p99 (ms) | Réglages au p99 > 66 ms | Max (ms) |
|---|---|---|---|---|---|
| ambiante | pool global (32 fils) | 1,4 à 3,0 | 2,6 à 80,4 | 2 / 9 | 109,1 |
| ambiante | pool dédié 4 fils | 2,7 à 6,6 | 3,7 à 86,8 | 2 / 9 | 108,9 |
| ambiante | pool dédié 8 fils | 1,7 à 5,2 | 3,0 à 60,7 | 0 / 9 | 89,3 |
| ambiante | un fil | 4,8 à 22,3 | 9,3 à 58,7 | 0 / 9 | 68,7 |
| + 16 fils | pool global (32 fils) | 2,0 à 4,3 | 5,3 à 282,5 | 5 / 9 | 333,0 |
| + 16 fils | pool dédié 4 fils | 2,9 à 8,6 | 4,1 à 124,2 | 3 / 9 | 180,5 |
| + 16 fils | pool dédié 8 fils | 2,1 à 5,2 | 2,6 à 175,4 | 1 / 9 | 306,1 |
| + 16 fils | un fil | 4,9 à 23,9 | 13,5 à 57,6 | 0 / 9 | 76,8 |
| + 32 fils (partiel) | pool global (32 fils) | 73,5 | 324,0 | 1 / 1 | 386,3 |
| + 32 fils (partiel) | pool dédié 4 fils | 58,7 | 243,9 | 1 / 1 | 318,3 |
| + 32 fils (partiel) | pool dédié 8 fils | 40,8 | 264,6 | 1 / 1 | 305,8 |
| + 32 fils (partiel) | un fil | 24,3 | 39,0 | 0 / 1 | 41,2 |

Lecture : les médianes tiennent l'objectif L5 (< 66 ms au p99) dans tous les modes hors
saturation, mais le p99 des modes parallèles dépend de la charge de la machine : le pool
global dépasse 66 ms au p99 dans 2 réglages sur 9 sans charge ajoutée et 5 sur 9 avec 16 fils
de charge (jusqu'à 282,5 ms) ; un pool dédié borné réduit l'exposition sans la supprimer (4
fils : 3 sur 9 ; 8 fils : 1 sur 9). Le seul mode resté sous 66 ms au p99 dans les 19 réglages
mesurés est le FIL UNIQUE (p99 ≤ 58,7 ms ; maximum isolé 76,8 ms ; p50 jusqu'à 23,9 ms en
3840 × 2160) : un état parallèle attend son fil le plus retardé par l'ordonnanceur, un fil seul
n'attend que lui-même. Recommandation au lot L5 : rendu sur un fil dédié de priorité haute (ou
un pool borné si le p50 d'un fil ne suffit pas), préparation d'avance de deux états au moins
(file), mesure du p99 sur le PC émetteur dans sa charge réelle, journal des états prolongés (la
séance 1 en a compté 25 % sur un PC chargé). Mesures sur une machine partagée dont la charge
n'est relevée qu'en trois points par format (pas en continu). Ces durées ne comptent pas le
transfert vers la texture wgpu.

## 6. Points de l'ADR précisés ou tranchés (consignés dans l'ADR, « Précisions du lot L3 »)

Voir la section ajoutée à la fin de l'ADR 0012.

## 7. Validation

Après les corrections des relectures (validation refaite en entier) :

- `cargo fmt -p vq-fast -p vq-softfec -- --check` : propre ; `cargo clippy --workspace
  --all-targets --offline -- -D warnings` : aucun avertissement.
- `cargo test --workspace --offline --no-fail-fast` (charge machine 80 % au départ, autres
  agents actifs) : **616 réussis, 0 échec, 17 ignorés** (référence avant le lot : 584 / 0 / 16 ;
  premier passage du lot : 606 / 0 / 17 ; +10 tests ajoutés par les corrections : 5 dans
  `ff1_hostile.rs`, 1 dans `ff1_loop.rs`, 2 dans `ff1_bootstrap.rs`, 1 dans `schedule.rs`, 1
  dans `interleave.rs`). Aucun échec du test de `vq-ffi` sensible à la charge.
- Durée d'exécution des suites des deux crates (profil de test, compilation non comptée) :
  `vq-fast` ≈ 28,9 s (dont `ff1_degraded` 19,1 s, `ff1_loop` 3,8 s), `vq-softfec` ≈ 6,9 s, sous la même charge
  (premier passage : 18,5 et 6,7 s) ; moins de 120 s au total.
- Outils hors workspace : `ff1-labreplay` et `softfec-labref` compilés (`--release --offline`,
  `Cargo.lock` du labo copié puis supprimé, répertoire de compilation propre au lot
  `D:/dev/VORQALUX/.target/ff1-revue`, supprimé à la fin) et testés (`cargo test` : 2 et 0
  tests, réussis) ; `labref vectors-ff1` régénéré : fichier identique au vecteur figé.
- Mutation de contrôle (relecture) : récepteur privé du bourrage (`calibrate_with_known(st,
  &[])`) → `ff1_loop` échoue (2 tests sur 2) ; code rétabli.
- Fins de ligne : tous les fichiers touchés ou créés sont en LF ; `git diff --stat` et
  `git diff --stat --ignore-cr-at-eol` concordent. `Cargo.lock` inchangé (aucune dépendance
  ajoutée au workspace ; `vq-sim` n'est ajoutée qu'à `ff1-labreplay`, dont elle était déjà une
  dépendance transitive par `vq-lab-core`). Rien n'est écrit dans `research/lab/` ni dans le dossier de
  séance.

## 8. Ce qui reste ouvert

- **L4 (transport)** : politique d'émission (bloc 0 de type 1 à chaque état, `FastCarousel`,
  `TxSession::next_group(m)`, ε, ρ) ; ingestion `vq-rx` des `BlockView::symbols()` et du
  manifeste ; époques du récepteur et reprise.
- **L5 (émetteur)** : `Ff1Renderer` sur le fil de pré-calcul, chemin wgpu R8, tenue 8,
  journal par état ; auto-test hors écran 0 octet d'écart sur 100 états (le rendu est
  déterministe et figé par les vecteurs dorés ; la lecture de la texture affichée est NOT RUN).
  Choix du nombre de fils du rendu (§5.7) : pas le pool global de `rayon` (p99 jusqu'à
  282,5 ms sous charge) ; un fil dédié de priorité haute (seul mode resté sous 66 ms au p99) ou
  un pool borné, deux états préparés d'avance, p99 à mesurer sur le PC émetteur en charge réelle.
- **L6 (récepteur temps réel)** : `Ff1Receiver` décode en ligne dans `push_frame` ; les fils
  (front ×2, LDPC ×2), les files et la dégradation graduée restent à faire ; coût par étage sur
  le téléphone NOT RUN ; `Ff1Front::process` refait la détection permissive comme le labo.
  L'ingestion lit `StateDecoded::session`. Coût du réamorçage quand les bandeaux restent
  illisibles : une tentative toutes les 8 images verrouillées sans bandeau ; un amorçage qui
  échoue (balayage complet puis énumération) coûte 32 ms médian, 51 ms au plus en
  3200 × 2000, 17 et 19 ms en 1920 × 1080 (TEST, ce PC chargé par d'autres calculs, 20 essais,
  `work/ff1/L3/fix/failcost.log`) : un à-coup sur le fil du front une image sur 8, à placer
  hors du chemin critique en L6 et à mesurer sur le téléphone.
- Amorçage sur vraie image, M = 12 filmé, bandeau ancré filmé, brouillage et CRC réels sur un
  écran : séance B (L7) ; changement de `M` en cours de séance B (mires M = 20 puis M = 12) :
  le réamorçage est prévu pour, jamais vu sur vraie image.
- Sélection des marqueurs : la fausse détection dans le bandeau (à tout M) menace aussi le
  front du labo et le front L1 du produit (même règle) ; non corrigé là (non-régression), à
  reprendre lors de la déduplication ; à vérifier sur vraie image à M = 20 et M = 12.
- Image à cheval entre sessions : une moitié sans bandeau de la nouvelle session est perdue
  dans l'image du changement (prix accepté contre l'état fantôme).

## 9. NOT RUN

Toute mesure physique, tout transfert ; amorçage et rendu FF1 sur un vrai écran filmé ;
méthodes d'amorçage « Scanned » et « Enumerated » sur une VRAIE image qui les exige (exercées en
TEST par estimations biaisées) ; réamorçage sur un vrai changement de `M` filmé ; seconde passe
dirigée par la décision ; décodage sur le téléphone ; durée du rendu sur la machine de
l'émetteur en charge RÉELLE (mesurée ici sous charge synthétique, §5.7) ; canal `vq-sim`
« harsh » et « handheld » ; récepteur avec deux fils front et images hors d'ordre réelles ;
gain chiffré du bourrage sur une capture réelle (aucune trame filmée n'en porte : la chaîne
A-d1 n'en a pas).

## 10. Corrections après les deux relectures adverses

Chaque constat a d'abord été reproduit (essais des relecteurs relancés sur le code d'avant :
`work/ff1/L3/revue-unidirectionnel/tests/`, sonde `ff1_bench markers` pour le faux marqueur),
puis corrigé ; les mêmes essais, relancés après correction, sont dans
`work/ff1/L3/fix/review_rerun_full.log`. « Fondé » pour tous.

| # | Constat (relecture) | Reproduction | Correction | Preuve |
|---|---|---|---|---|
| 1 | Majeur : aucun réamorçage si `M` ou l'écran changent (unidirectionnel) | 0 bandeau lu sur 12 images, M 8 → 12, M 12 → 8, 1280 × 800 → 1920 × 1080 | réamorçage après 8 images verrouillées sans bandeau de la session, puis toutes les 8 | `geometry_change_mid_stream_is_rebootstrapped` ; relance : bandeaux lus, nouvelle session, époque 2 |
| 2 | Paniques de débordement (horodatage, `dropped_before`) | panique `front.rs:161` (soustraction) et `:656` (addition) | arithmétique vérifiée ou saturée : front FF1, front L1, assemblage, prédiction | `extreme_timestamps_and_drop_counts_do_not_overflow`, `previous_reference_with_extreme_timestamps` ; relance : 36 blocs, aucune panique |
| 3 | État fantôme sur image à cheval entre sessions | état 425 de B (jamais émis) créé, 0 / 10 | moitié au bandeau d'une autre session écartée ; dans l'image du changement, moitié sans bandeau de la nouvelle écartée ; état mal identifié retiré de la fenêtre d'étalonnage | `straddling_frame_between_sessions_creates_no_phantom_state`, `misidentified_state_is_kept_out_of_the_calibration_window` ; relance : seule l'observation 426 |
| 4 | Double époque au redémarrage à rebours filmé en cours d'image | époque finale 3, état 5 abandonné | compteurs de l'ancien passage ignorés dans l'image qui ouvre l'époque | `emitter_restart_filmed_mid_frame_opens_one_epoch` ; relance : époque 2, état 5 décodé (9 / 9) |
| 5 | État décodé sans sa session | lecture du code | `StateDecoded::session` fixé par le décodeur ; `Ff1StateDecoder::new(geo, drapeaux, étiquette, …)` | tests de `ff1_hostile.rs` (contrôle par la session de l'état), `ff1_loop.rs` |
| 6 | « Aucune allocation par état » faux (relevé deux fois) | lecture du code : niveaux des pilotes, charges de la mire | tampons réutilisés (`pilot_levels_into`, `mire_payload_into`) ; texte corrigé (allocations internes de `rayon` possibles) | vecteurs dorés inchangés (rendu identique) ; test d'unité des variantes sans allocation |
| 7 | π non reproductible depuis le texte | lecture du rapport | §2.4 : algorithme exact et vecteurs | `ff1_permutation_matches_the_specification_vector` (vecteur recalculé en Python) |
| 8 | Majeur : coût de rendu « au repos » sans sa fragilité sous charge | p99 du pool global 80,4 ms sans charge ajoutée, 282,5 ms avec 16 fils de charge (§5.7) ; p99 de rendu 7,6 à 114,4 ms dans la boucle idéale | remesuré avec la charge relevée, sous charge contrôlée ; pools bornés (`set_thread_pool`) | §5.7, `render*.csv` |
| 9 | Aucun test ne prouve l'usage du bourrage | mutation `calibrate_with_known(st, &[])` : toutes les suites passaient | contrôle des cellules de référence (= pilotes + bourrage) dans `ff1_loop` ; test bourrage seul sans pilote | même mutation relancée : `ff1_loop` échoue (2 tests sur 2) ; `fix/mutation_rx_no_padding.log` |
| 10 | Faux marqueur attribué à tort à M = 12 | `markers.csv` : 3 / 200 images à M = 20, 5 / 200 à M = 12 | texte (rapport, ADR, code) ; `assert!(false_lab)` | §5.1, test de régression |
| 11 | Débits non confrontés aux bornes physiques | lecture | §2.8 : bornes basses de `LAB_seance1` §9.4-9.5, 15 états/s hors écran A, M = 12 ESPÉRÉ | §2.8 |
| 12 | Amorçage surévalué, secours jamais exercés | 15 images distinctes relues 5 fois | 20 poses tirées par écran et par caméra (200 images) ; tests forçant le balayage (estimation biaisée, bandeau haut masqué) et l'énumération ; le balayage lit les deux bandeaux | §5.2, `scan_recovers_a_biased_ratio_estimate`, `enumeration_reads_listed_screens_only` |
| 13 | Conformité des codes FF1 et contrôle du rendu plus faibles qu'annoncé | lecture | empreinte de `H` du code de PRODUCTION comparée au labo ; `render-check` sur 64 états consécutifs (les 64 codes de Gray) | `lab_conformance.rs`, `render_check.csv` |

## 11. Commandes

```text
source tools/env.sh ; export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/main
cargo run --release --offline -p vq-softfec --example softfec_bench -- ff1 --out DIR
cargo run --release --offline -p vq-fast --example ff1_bench -- ideal|degraded|markers --out DIR
cargo run --release --offline -p vq-fast --example ff1_bench -- bootstrap --out DIR --states 20
cargo run --release --offline -p vq-fast --example ff1_bench -- render --out DIR --states 300 [--burn 16]
python -I -B -X utf8 research/reports/data/ff1_L3/render_summary.py OUT.txt render.csv render_burn16.csv …
python -I -B -X utf8 research/reports/data/ff1_L3/pi_vector.py
cd crates/softfec/labref ; cp ../../../research/lab/Cargo.lock .
  CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-labreplay cargo run --release --offline -- vectors-ff1 ../tests/vectors/lab_ldpc_ff1_vectors.txt ; rm Cargo.lock
cd crates/fast/labreplay ; cp ../../../research/lab/Cargo.lock . ; CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-labreplay cargo build --release --offline ; rm Cargo.lock
ff1-labreplay render-check DIR
ff1-labreplay sim --out DIR --frames 300
ff1-labreplay run --capture $S/A-d1/capture/s1_A-d1_091552 --campaign $S/tools-1f871d2/lab/campaigns/seance1/modulations_ecranA.json --lab $S/A-d1 --out DIR
python -I -B -X utf8 research/reports/data/ff1_L3/compare_l1.py research/reports/data/ff1_L1/blocks.csv DIR/blocks.csv OUT
```
