# Optical Lab : séance A du profil rapide (ADR 0012), 2026-12-03, 15 h 53 à 16 h 08

Statut : **PRÉLIMINAIRE**. Une seule rafale exploitable sur support (`A-r2`, 4080 × 3060, 10 s,
149 états) et une rafale tenue à la main dont 337 images sur 787 ont été perdues à l'écriture
(`A-r1-main2`). La rafale principale du plan (`A-r1`) est perdue (téléphone déplacé). Rien de ce
qui suit n'est un transfert de fichier : les débits sont des **REJEUX hors ligne en coset** des
images filmées, sur PC ; aucun mot de code du produit n'a été affiché et rien n'a été décodé sur le
téléphone.

Pièces : `research/reports/data/lab_seanceA_20261203/` (provenance et commandes : `README.md`). Tous les
nombres des tableaux sont réimprimés par `tableaux.py` (sortie : `tableaux_sortie.txt`, sections
T1 à T9 citées ci-dessous). Étiquettes : MESURE (capture physique analysée par le labo), REJEU
(décodage hors ligne d'une capture ; les durées de calcul relevées par l'outil de rejeu en font
partie), CALCUL (formule appliquée à ces nombres), NOT RUN.

## 1. En bref

- **500 Kio/s net** (métrique de l'ADR, ε = 10 %) : la borne basse par états du réglage S
  (LDPC(18720, 6240), 1/3) vaut **567,2** sur `A-r2` (581,8 en ponctuel, 8 642 / 8 642 blocs, 149
  états), en rejeu aveugle avec la méthode gelée avant la séance. Le seuil du critère L2 est
  **atteint, à titre provisoire** : sur **une** rafale de 10 s et 149 états (la D8 demande « des
  centaines d'états »), en 4080 × 3060, taille absente de l'application produit (D6) alors que le
  réglage S est défini en 3840 × 2160 (D7). **Non établi en 3840 × 2160** : la rafale prévue pour
  cela (`A-r1`) est perdue. La borne basse resterait ≥ 500 jusqu'à ε = 24,8 % (CALCUL, T4).
- **1 024 Kio/s net : non établi.** Au rendement 4/7, `A-r2` donne 1 005,6 [980,2] à ε = 10 % et
  1 027,1 [1 001,1] à ε = 7,7 % (valeur de la table D5 pour m = 5 et 3 % de pertes) ; le ponctuel
  ne dépasse 1 024 que si ε ≤ 8,0 %, la borne basse que si ε ≤ 5,3 % (CALCUL, T4). Aucun ε n'a été
  validé de bout en bout. Le 2/3 non aligné dépasse 1 024 (1 140,1 [1 097,3]) mais n'est pas un
  code du produit, perd 1,9 % des blocs sur 9 états et a produit 2 mots faux à syndrome nul.
- **Tenue à la main, cadrage serré** (`A-r1-main2`, 1,02 pixel capteur par pixel d'écran) : en
  binaire 2 px, tous les états vus en entier sont décodés à tous les rendements rejoués, y compris
  le 2/3 non aligné (194 / 194 états complets en tenue 8, 69 / 69 en tenue 6) ; en binaire 3 px, un
  état complet perd 1 bloc sur 30 au 2/3. **Tous** les états perdus sont des états vus sur moins de
  11 % de leurs cellules (couverture : `states.csv`) : leur seule image gardée a été prise pendant
  une transition d'état, et chacune suit au moins une image perdue à l'écriture (`frames.csv`).
  Les débits à pleine cadence qui en découlent sont des CALCULS (§7.4).
- Information par cellule du binaire 2 px avec le HDR coupé : 0,699 à 0,855 bit sur les quatre
  rafales bien cadrées (`A-r0b` 0,699 ; `A-r2` 0,770 ; `A-r0a` 0,807 ; `A-r1-main2` 0,855), contre
  0,665 (matin) et 0,711 (midi) avec le HDR actif (même métrique). Les deux rafales 4080 × 3060 sont
  les plus basses ; `A-r0b` (16 états) est sous midi. Le HDR n'est **pas isolé** : ISO, cadrage,
  taille de capture et heure ont aussi changé (§5.2).
- Conduite de séance : PC non au repos, téléphone déplacé pendant `A-r1`, `A-r2` ni rapprochée ni
  complète, rafales enchaînées sans vider le téléphone (337 images perdues, erreur de
  l'orchestrateur). Voir §10.

## 2. Matériel, réglages, écarts au plan

| Élément | Valeur (pièce) |
|---|---|
| Émetteur | `lab-tx`, écran interne 3200 × 2000, 120 Hz nominaux, **HDR inactif** (`displays.json`, `check.txt` : « HDR inactif (écran 1) ; exigé inactif » à chaque étape), plein écran |
| Récepteur | Galaxy S24+ (SM-S926B, Android 17), application `com.vorqalux.lab` (`stats.json`) |
| Capture | luma seule, 30 i/s, pose 8 ms, ISO 105, réduction de bruit et netteté `OFF`, mise au point `auto` verrouillée à chaque étape (2,54 à 4,45 dioptries selon l'étape, `check.txt`) |
| Campagnes | `seance1/profil_rapide_ecranA.json` (aplats-9, `bin-c2-h8` binaire 2 px tenue 8 soit 15 états/s nominaux, `bin-c2-h6` tenue 6 soit 20 états/s, `bin-c3-h8` binaire 3 px) ; `profil_rapide_ecranA_4080.json` (aplats-9, `bin-c2-h8`) |
| Outils | `vqlab analyze` et `vqlab codes` (`.target/lab/release`, arbre `013e0b1` selon `STATUS.md`) ; rejeu `ff1-labreplay` (§6.1) |
| PC | un lot de calcul (`vorqalux-ff1-L3`) tournait pendant toute la séance (`STATUS.md`) : **PC non au repos**, contrairement à la procédure ; charge non relevée dans les pièces |

Écarts au plan (ADR 0012, « Prochaine séance physique » ; `research/lab/docs/PROCEDURE.md`, « Séance A ») :
R1 prévue sur 932 images au cadrage de A-d1 (≈ 0,92) : filmée, mais 133 images seulement
verrouillées ; R2 prévue sur 602 images, téléphone rapproché (≈ 1,2 pixel capteur par pixel
d'écran selon la campagne) : filmée sur 300 images à 0,843 ; deux rafales hors plan tenues à la
main ; rafale 1920 × 1080 à 60 i/s NOT RUN (campagne jamais créée) ; mesure des états prolongés
sur PC au repos NOT RUN.

## 3. Déroulé et inventaire des rafales (MESURE, T1)

| Étape | Début | Taille | Images écrites / perdues / verrouillées | Pixel capteur par pixel d'écran, médiane [min ; max] | Émetteur | Verdict |
|---|---|---|---|---|---|---|
| `A-reglage` | 15:56:59 | 1920 × 1080 | 62 / 0 / 62 | 0,4035 [0,4033 ; 0,4036] | couvert | réglage (43 / 62 images identifiées) |
| `A-r0a` | 15:59:13 | 3840 × 2160 | 32 / 0 / 32 | 0,8476 | couvert | R0 : 16 états de `bin-c2-h8` |
| `A-r0b` | 15:59:42 | 4080 × 3060 | 32 / 0 / 32 | 0,9079 | couvert | R0 : 16 états |
| `A-r1` | 16:00:12 | 3840 × 2160 | 932 / 0 / **133** | 0,8386 [0,8273 ; 0,8509] | couvert | **échec** : téléphone déplacé |
| `A-r2` | 16:02:59 | 4080 × 3060 | 300 / 0 / 300 | 0,8434 | couvert | **exploitable** : 149 états |
| `A-r1-main` | 16:07:08 | 3840 × 2160 | 450 / 0 / **0** | - | **non couvert** | inutilisable |
| `A-r1-main2` | 16:07:51 | 3840 × 2160 | 450 / **337** / 450 | 1,0212 [1,0112 ; 1,0333] | couvert | exploitable en partie (tenue à la main) |

Heures : début d'enregistrement du téléphone (`stats.json`), converti en heure de Paris. Séance
ouverte à 15 h 53 selon `STATUS.md` ; premier affichage de l'émetteur de cadrage à 15:55:39
(`tx_cadrage.jsonl` du dossier de séance, hors dépôt, enregistrement `first_present`) ; fin de la
dernière rafale vers 16:08:17 (16:07:51 + 26,2 s enregistrées, T1). Les
verdicts « ÉCHEC » de `check.txt` pour `A-r0a` et `A-r0b` tiennent au tour incomplet, voulu pour des
rafales de 1 s. Les dossiers `A-r1-main` et `A-r1-main2` ont été lancés sous le nom d'étape `A-r1`.

- **`A-r1`** : 773 images sans aucun marqueur retenu (`frames.csv`, colonne `markers` = 0), jusqu'à
  l'image 868 ; verrouillage à partir de l'image 792 seulement. D'après l'examen d'une image
  extraite (`STATUS.md`, image non conservée), les deux marqueurs du bas sortaient du champ. La
  tenue 6 et le binaire 3 px, filmés pendant cette partie, ne sont pas exploitables.
- **Cadrage instable d'une étape à l'autre**, le téléphone étant censé rester sur son support : en
  4080 × 3060, l'échelle passe de 0,9079 (`A-r0b`) à 0,8434 (`A-r2`), soit −7,1 %, et la mise au
  point de 2,819 à 2,641 dioptries : le téléphone a été éloigné entre les deux (cause non consignée).
  `A-r1` a gardé la mise au point de `A-r0b` (2,819) ; ramenée en 4080 × 3060 par le rapport R0, sa
  fin (0,8386) vaudrait ≈ 0,898, soit ≈ −6,1 % jusqu'à `A-r2` (CALCUL, T1).
- **R0** (CALCUL) : au même poste, 0,9079 / 0,8476 = 1,0711, proche de 4080 / 3840 = 1,0625 : le
  3840 × 2160 se comporte comme une réduction de toute la largeur du capteur, pas comme un
  recadrage (qui donnerait 1,0). L'écart de 0,8 % n'est pas expliqué (mises au point différentes,
  2,591 et 2,819 dioptries). Le 4080 × 3060 apporte donc ≈ 7 % d'échantillonnage linéaire en plus,
  et la hauteur 4:3.
- **R0** (MESURE, T1 et T3) : au même poste et avec la même campagne, le 4080 × 3060 donne
  **moins** d'information par cellule que le 3840 × 2160 : 0,699 bit et 7,63 % d'erreur symbole
  (`A-r0b`) contre 0,807 bit et 5,86 % (`A-r0a`), 16 états chacune. Le défilement du capteur vaut
  8,72 ms en 4080 × 3060 contre 6,54 ms en 3840 × 2160 (`stats.json`, `rolling_shutter_skew_ns`).
  Sur cette mesure courte, les 7 % d'échantillonnage en plus ne se traduisent pas en information ;
  la cause n'est pas établie (`A-r0a` n'a que 50,8 % de rangées propres, mises au point
  différentes).
- **`A-r1-main`** : l'émetteur s'est arrêté par « Échap / arrêt demandé » au bout de 17,9 s
  (`tx_bilan.json`), 0,84 s avant la fin de la rafale (`tx_check.json`) ; 0 image verrouillée ;
  selon `STATUS.md`, la rafale a été lancée avant que l'utilisateur soit en place.
- **`A-r1-main2`** : 787 images capteur, 450 écrites, 337 perdues dans la file d'écriture
  (`pool_drops`), plus longue suite perdue de 17 images, 17,14 i/s enregistrées sur 26,2 s, appels
  d'écriture à 171 Mio/s (1 412 à 1 525 Mio/s sur `A-r1` et `A-r2`), batterie 38,2 °C en fin
  (`stats.json`). Avant cette rafale, 15,2 Go (14,2 Gio) de rafales non rapatriées occupaient le
  téléphone, avec 18,1 Go encore libres (`phone_reserve.jsonl`, 16:07:40, T1) : la place ne
  manquait pas. `A-r1-main`, lancée à 16:07:08 avec 11,5 Go occupés, n'avait perdu aucune image
  (910 Mio/s). L'effondrement est cohérent avec la procédure (consigne 2 : à midi, chute des appels
  d'écriture après 10,7 puis 15,5 Go écrits d'affilée ; « hypothèse non vérifiée : cache d'écriture
  rapide de la mémoire flash épuisé ») ; cause non isolée.

## 4. Émetteur (MESURE, `tx_bilan.json`, T2)

| Étape | États affichés | Prolongés | Fréquence moyenne mesurée |
|---|---|---|---|
| `A-reglage` | 163 | 12 (7,4 %) | 118,54 Hz |
| `A-r0a` / `A-r0b` | 232 / 231 | 8 (3,4 %) / 13 (5,6 %) | 119,42 / 119,10 Hz |
| `A-r1` | 719 | 27 (3,8 %) | 119,41 Hz |
| `A-r2` | 364 | 32 (8,8 %) | 118,69 Hz |
| `A-r1-main` | 249 | 52 (20,9 %) | 114,47 Hz (arrêt par Échap) |
| `A-r1-main2` | 539 | 29 (5,4 %) | 119,07 Hz |

Le matin, sur PC chargé, 100 états sur 398 avaient été prolongés (rapport de séance 1, §1). Ici
3,4 à 8,8 % hors `A-r1-main`, toujours sur PC chargé : le critère « ≤ 2 % sur 60 s, PC au repos »
(lot L5) n'est pas évaluable. Les durées d'affichage du rejeu (`duration_tx_s`) sont corrigées par
le rapport moyen de prolongation de la condition **entière** (`A-r2` : × 1,0116 sur 333 états,
`check.txt`, soit 10,049 s pour les 149 états filmés). Mesurée état par état dans le journal de
l'émetteur (`tx_etats.csv`, T4b), la durée des 149 états filmés est de 10,058 s (× 1,0126, 15
prolongés), soit 14,814 états/s au lieu de 14,827 : les nets de `A-r2` baissent de 0,09 % (581,8 →
581,3 ; 567,2 → 566,7 ; 1 005,6 → 1 004,6), sans changer aucune conclusion. Les tableaux gardent
la durée du rejeu. Pour `A-r1-main2` en tenue 8, la durée état par état est de 14,792 s contre
14,812 s (écart de sens opposé, 0,14 %).

## 5. Canal mesuré par le labo

### 5.1 Par rafale (MESURE, `analyse/conditions.csv`, `codes/gmi.csv`, T3)

| Rafale | Condition | Pixel capteur par cellule | États affichés / vus / propres | Erreur symbole | Information (bit / cellule) | Information (Kio/s) | GMI gaussien / histogramme |
|---|---|---|---|---|---|---|---|
| `A-r0a` | `bin-c2-h8` | 1,70 | 16 / 16 / 12 | 5,86 % | 0,807 | 1 598,9 | - |
| `A-r0b` | `bin-c2-h8` | 1,82 | 16 / 16 / 14 | 7,63 % | 0,699 | 1 392,1 | - |
| `A-r1` (fin) | `bin-c2-h8` | 1,68 | 67 / 64 / 36 | 16,22 % | 0,434 | 816,6 | - |
| **`A-r2`** | `bin-c2-h8` | 1,69 | **149 / 149 / 149** | 6,83 % | 0,770 | 1 532,2 | 0,743 / 0,773 |
| `A-r1-main2` | `bin-c2-h8` | 2,04 | 221 / 197 / 194 | 4,06 % | 0,855 | 1 504,5 | 0,812 / 0,853 |
| `A-r1-main2` | `bin-c2-h6` | 2,04 | 159 / 75 / 63 | 4,17 % | 0,849 | 983,2 | 0,809 / 0,850 |
| `A-r1-main2` | `bin-c3-h8` | 3,06 | 44 / 34 / 11 | 0,75 % | 0,982 | 619,1 | 0,902 / 0,980 |

Pixel capteur par cellule = échelle × taille de cellule (CALCUL). L'information en Kio/s de
`A-r1-main2` est celle des états vus : elle est amputée par les images perdues (tenue 6 : 75 états
vus sur 159). `A-r0a` n'a que 50,8 % de rangées propres contre 99,4 % pour `A-r0b` (non expliqué ;
16 états chacune, à ne pas surinterpréter).

### 5.2 Comparaison avec le matin et midi (MESURE ; écarts : CALCUL ; T3b)

| Rafale | HDR | ISO | Échelle | États | `bin-c2` (PRBS) : erreur symbole, I, GMI gaussien | `bin-c2-rs` : I |
|---|---|---|---|---|---|---|
| matin `A-d1` | actif | 77 | 0,922 | 6 | 9,11 %, 0,665, 0,629 | 0,683 |
| midi `A-d1-r2` | actif | 77 | 0,984 | 6 | 7,57 %, 0,711, 0,622 | 0,774 |
| `A-r2` | coupé | 105 | 0,843 | 149 | 6,83 %, 0,770, 0,743 | - |
| `A-r1-main2` | coupé | 105 | 1,021 | 197 | 4,06 %, 0,855, 0,812 | - |

À métrique égale (information mutuelle `I` du labo), `bin-c2` passe de 0,665 et 0,711 bit (HDR
actif) à 0,770 et 0,855 bit (HDR coupé), et `A-r2` dépasse midi avec 14 % de pixels capteur en
moins par pixel d'écran. Mais : `bin-c2-rs` à midi (0,774) égale `A-r2` ; `A-r0b` (0,908, HDR
coupé, 16 états) n'a que 0,699 ; ISO (77 → 105), taille de capture, heure, cadrage et nombre
d'états diffèrent ; matin et midi n'ont que 6 états. **Le HDR coupé est le suspect principal d'une
amélioration, l'effet n'est pas isolé.** (La fourchette « 0,62 à 0,69 » parfois citée pour matin
et midi mélange le GMI gaussien et l'information mutuelle.)

À méthode égale, avec le récepteur produit et la variante gelée (REJEU ; nets : CALCUL ; pièces
`net_rates_midi_A-d1-r2.txt` et `net_rates_A-r2.txt`) : le 2/3 non aligné de `bin-c2` passe de
148 / 408 blocs à midi (6 états) à 9 940 / 10 132 sur `A-r2` (149 états) ; à midi, `bin-c2-rs` en
décodait 369 / 408. Le 4/7 décode tout à midi (360 / 360, 989,8 net à ε = 10 % et 14,595 états/s)
et perd 1 bloc sur 8 940 sur `A-r2`. Sur 6 états, l'écart au 2/3 n'a qu'une valeur indicative ; il
va dans le même sens que l'information par cellule.

### 5.3 Codes du labo, LLR gaussiens étalonnés à bits connus (REJEU, `codes/codes.csv`, T7)

`vqlab codes` étalonne des LLR gaussiens sur les états de parité opposée (bits connus) et décode au
plus 4 000 blocs par évaluation (le nombre de blocs corrects est extrapolé). Parts des blocs
évalués décodées, `bin-c2-h8` :

| Code LDPC(16128, k) | `A-r2` (0,843, support) | `A-r1-main2` (1,021, main) |
|---|---|---|
| 1/2 (8064) | 94,8 % | 98,5 % |
| 2/3 (10752) | 84,5 % | 96,2 % |
| 3/4 (12096) | **1,6 %** | **86,0 %** (76,7 % des blocs affichés) |

Au cadrage serré, le 3/4 décode encore 86 % des blocs évalués avec cette méthode, contre presque
rien sur `A-r2`. Le cadrage est une explication plausible, mais pas la seule : la tenue à la main,
la taille de capture (3840 contre 4080) et le nombre d'observations par état diffèrent aussi, et la
seule comparaison à poste égal (R0, §3) donne moins d'information par cellule en 4080 × 3060 qu'en
3840 × 2160. La taille de capture peut donc expliquer à elle seule une part de l'écart ; cadrage et
taille ne sont pas séparés. Le 3/4 n'a pas été rejoué avec la méthode du produit (§7.5).

## 6. Rejeu aveugle du récepteur produit sur `A-r2`

### 6.1 Nature et méthode

REJEU hors ligne sur PC des 300 images de `A-r2` par `ff1-labreplay` (front `vq-fast`), avec la
méthode **figée avant la séance** par le lot L1 : étalonnage sur les seuls pilotes, histogramme de
64 cases en zones 2 × 2 (`a-hist64x2-w8`), moyenne des observations d'un état, décodeur entier par
lots de 16. Mode coset (`research/reports/FF1_L1_rejeu.md` §4) : les codes du produit n'ont pas été
affichés, la mire porte un PRBS non codé et le succès d'un bloc est jugé contre les bits affichés.
Ce n'est pas un transfert : ni fontaine, ni manifeste, ni ingestion `vq-rx`, ni téléphone.
Les lignes de la variante gelée (assemblage moyenne) utilisent l'entrelacement « état » du labo
(`perm` = `etat-labo` dans `blocks.csv`) ; la permutation π FF1 du produit (D3) n'est rejouée
qu'avec l'assemblage « meilleure » (4/7 : 8 939 / 8 940 ; 1/2 : 9 834 / 9 834 ; T5) et dans
`ff1_blocks.csv`.

Le binaire `ff1-labreplay.exe` utilisé était daté de 15 h 57 min 22 s (relevé par la relecture et
consigné dans `STATUS.md` ; ce binaire a été reconstruit depuis, à 18 h 05, après le commit
`1da6dfc`, et sa date n'est plus vérifiable), avant la première rafale de mesure (`A-r0a`, 15 h 59) :
la méthode n'a pas pu être ajustée sur ces données. Il a été construit sur l'arbre de travail du
lot L3 et non sur un commit : le chemin `ff1_blocks.csv` n'existe pas dans `82d386c`. Le source
exact n'est pas archivé : `crates/fast/src/calib/pilots.rs`, `front.rs` et `assemble.rs` diffèrent
entre `82d386c` et `1da6dfc` et portent des dates de modification (16 h 55 à 16 h 56) postérieures au
binaire. Le gel est donc **temporel** (binaire antérieur aux données) ; l'identité avec le code de
L1 n'est vérifiée que pour le front (bit à bit, ci-dessous), pas pour l'étalonnage.

Front produit identique bit à bit au front du labo sur 303 513 525 cellules ; dérive d'homographie
entre images consécutives : médiane 0,011 pixel capteur (support stable) ; GMI aveugle égal à 1,006
fois celui de l'oracle histogramme (critère L1 (b) : ≥ 0,97). 149 états, 2 observations pour 143
d'entre eux, 14,827 états/s (`rejeu/A-r2/summary.txt`, `gmi.csv`, `states.csv`).

### 6.2 Résultats (REJEU ; débits nets : CALCUL, T4)

Net(ε) = (blocs par état × m − 1) × 256 × états/s / (1 + ε) × 0,998 / 1 024 (ADR 0012, « Débits
visés » et D5 : un symbole par état cède la place au manifeste). Entre crochets : borne basse par
états (§6.3). La métrique du labo (blocs corrects × k/8 / T, sans CRC, en-tête ni ε) n'est donnée
que pour comparaison avec les rapports précédents. Colonne « ε de D5 » : la réserve que la table D5
de l'ADR donne pour 3 % de blocs perdus et le m du code (6,4 % pour m = 3, 6,8 % pour m = 4, 7,7 %
pour m = 5).

| Code | Blocs corrects | Mots faux à syndrome nul | Itérations moy. | Labo k/8 [bas] | **Net, ε = 10 %** [bas] | Net, ε de D5 à p = 3 % [bas] |
|---|---|---|---|---|---|---|
| (18720, 6240), 1/3, réglage S | 8 642 / 8 642 | 0 | 2,67 | 655,1 [638,6] | **581,8 [567,2]** | 6,4 % : 601,5 [586,4] |
| (16576, 8288), 1/2, réglage R | 9 833 / 9 834 | 0 | 3,68 | 990,0 [965,0] | **884,5 [862,2]** | 6,8 % : 911,0 [888,0] |
| (18088, 10336), 4/7 | 8 939 / 8 940 | 0 | 4,68 | 1 122,4 [1 094,0] | **1 005,6 [980,2]** | 7,7 % : 1 027,1 [1 001,1] |
| (16128, 10752), 2/3, non aligné | 9 940 / 10 132 | 2 | 8,16 | 1 298,3 [1 249,5] | 1 140,1 [1 097,3] | 7,7 % : 1 164,5 [1 120,7] |

- Les LDPC(16128) de rendement 1/3 et 1/2 décodent aussi 10 132 / 10 132 blocs, mais, faute
  d'alignement, ne portent que 2 et 3 symboles par bloc : 454,0 et 682,7 net à ε = 10 %.
- Pertes par état (`echecs_par_etat.csv`) : au 1/2, 1 bloc de l'état 118 ; au 4/7, 1 bloc de
  l'état 37 ; au 2/3, 192 blocs sur 9 états, dont l'état 35 entier (68 / 68) et 49 / 68 de
  l'état 79 : les pertes sont groupées par état, pas indépendantes.
- Chaîne de décodage produit (`ff1_blocks.csv` : π FF1, `BlockCodec` avec CRC32C et brouillage,
  lots de 16, charge pseudo-aléatoire en coset) : 8 642 / 8 642, 9 834 / 9 834, 8 939 / 8 940
  (1 non convergé) ; 0 charge fausse, 0 CRC en défaut. Le 2/3 non aligné n'y passe pas.
- Pour le 2/3 non aligné, `net_rates.py` range 5 symboles dans le bloc de 1 344 octets avec
  l'en-tête (8 o) et le CRC32C (4 o) du produit (D4, D5), et perd les 52 octets restants ; ce code
  n'est pas dans la table FF1 du produit : ses débits nets sont indicatifs.

### 6.3 La borne basse : d'où elle vient, ce qu'elle ne couvre pas

`ff1-labreplay` calcule, pour chaque code, une borne de Wilson à 95 % de la part de blocs
corrects en prenant les états comme grappes (`m_eff` = 149) : `utile_lo_states_tx_kio_s` dans
`blocks.csv`. Avec 149 états sans échec, elle vaut 149 / (149 + 1,96²) = 0,9749 de la part
observée. La borne basse du net est le net multiplié par le rapport `utile_lo / utile` du même code
(convention de `STATUS.md` ; T4). Elle est prudente deux fois : elle retranche le déficit de Wilson
alors que ε couvre déjà des pertes. Lue autrement (CALCUL, T4), la part basse q_bas = 0,97465 au
4/7 n'exige que ε ≥ 3,6 % pour la règle (1 − p)(1 + ε) ≥ 1,01 de `net_rates.py` ; la table D5 de
l'ADR (3 σ, pertes indépendantes, m = 5) demande 3,8 % pour 1 % de pertes et 7,7 % pour 3 %, soit
davantage pour ≈ 2,5 %. Ces conventions divergent ; le rapport annonce la plus prudente.

Elle ne couvre pas : une seule rafale de 10 s ; un seul cadrage (0,843, non retrouvé ensuite) ; un
seul jour, un seul écran, un seul téléphone ; des états consécutifs corrélés (même cadrage, même
dérive : la grappe « état » n'absorbe pas une corrélation entre états) ; le chemin produit complet
(fontaine, manifeste, `vq-rx`) ; le téléphone tenu au rythme réel.

### 6.4 Sensibilité à ε (CALCUL, T4)

Au 4/7 : le ponctuel atteint 1 024 pour ε ≤ 8,02 % et la borne basse pour ε ≤ 5,29 %. À la valeur
de D5 pour ce code (m = 5, 3 % de pertes : ε = 7,7 %), le 4/7 donne 1 027,1 [1 001,1] : ponctuel
au-dessus de 1 024, borne basse en dessous. Le réglage R reste sous 1 024 même sans réserve (brut
974,9). Au réglage S, le ponctuel reste ≥ 500 pour ε ≤ 28,0 % et la borne basse pour ε ≤ 24,8 % :
cela couvre les valeurs de D5 pour m = 3 jusqu'à 5 % de pertes (9,6 %), pas celle de 15 % de
pertes (25,7 %). Le défaut provisoire de l'ADR est ε = 10 % ; ni lui ni les valeurs de D5 n'ont
été validés de bout en bout (lot L4 avec le motif réel des pertes, puis séance B).

### 6.5 Robustesse aux variantes d'étalonnage (REJEU, T5)

Assemblage moyenne, décodeur entier, 16 variantes « histogramme aveugle » : 8 642 / 8 642 partout
au 1/3, 9 833 à 9 834 / 9 834 au 1/2, 8 938 à 8 940 / 8 940 au 4/7, 9 826 à 10 117 / 10 132 au
2/3. Les 3 variantes gaussiennes aveugles perdent 0,3 à 6,4 % des blocs aux codes alignés (4/7 :
8 364 à 8 837) ; les 2 variantes `b-mix` échouent (4/7 : 62 à 165). L'oracle histogramme fait 9 834
au 1/2, 8 938 au 4/7 et 9 996 au 2/3, contre 9 833, 8 939 et 9 940 pour la variante gelée. Avec la
variante gelée, les assemblages « meilleure » et « union » donnent 8 938 et 8 939 au 4/7. Décodeur
flottant exécuté sur les seuls LDPC(16128) 1/3 et 1/2 : mêmes résultats que l'entier. Mots faux à
syndrome nul sur les 714 lignes de `blocks.csv` : 50 au 1/2 aligné, 6 au 1/2 non aligné
(LDPC(16128, 8064)) et 55 au 2/3, toutes variantes confondues, 0 au 1/3 et au 4/7 ; le produit
doit s'en remettre au CRC.

Classement demandé par le rapport L1 (§10 : `a-hist64-w8` et `a-hist64x4-w8` mesurés à côté de la
variante gelée) : sur `A-r2`, `a-hist64x4-w8` fait légèrement mieux que la variante gelée (9 834,
8 940 et 10 069 au 1/2, au 4/7 et au 2/3, contre 9 833, 8 939 et 9 940) ; `a-hist64-w8` fait 9 834,
8 939 et 9 842 (T5). Aux codes alignés, l'écart est de 1 bloc ; la variante gelée n'est pas la
meilleure de cette rafale, ce qui ne change aucun palier.

## 7. Rejeu aveugle de `A-r1-main2` (tenue à la main)

### 7.1 Ce qui est mesuré

Même méthode gelée, conditions 1, 2 et 3 (`rejeu/A-r1-main2/`). 440 observations démodulées sur
les images 0 à 413 et 417 à 444 (442 images, dont 434 et 436 sans aucun état exploitable, T6 a),
front produit identique bit à bit au labo sur 415 175 081 cellules. Dérive d'homographie entre
images consécutives : médiane 4,1 pixels capteur, maximum 44,5 (main,
contre 0,011 sur support). GMI aveugle égal à 1,011 (tenue 8), 1,015 (tenue 6) et 1,002 (3 px)
fois l'oracle histogramme.

### 7.2 Les états perdus sont des états partiellement vus (REJEU, T6 a)

| Condition | États affichés / vus | Complets (≥ 90 % des cellules) | Partiels (couverture) | États en échec | Échecs parmi les complets |
|---|---|---|---|---|---|
| `bin-c2-h8` | 221 / 197 | 194 (≥ 99,4 %) | 3 (3,9 à 6,4 %) | les 3 partiels, à tous les codes | aucun |
| `bin-c2-h6` | 159 / 75 | 69 (≥ 97,4 %) | 6 (0,8 à 10,4 %) | les 6 partiels, à tous les codes | aucun |
| `bin-c3-h8` | 44 / 34 | 32 (≥ 93,6 %) | 2 (0,2 et 0,8 %) | les 2 partiels | 1 bloc sur 30 d'un état, au 2/3 seulement |

L'hypothèse est confirmée : aucun état complet n'est perdu en binaire 2 px, à aucun rendement
rejoué (1/3 à 2/3). Les échecs sont des états dont la seule image gardée a été prise pendant une
transition d'état : 0,1 à 10 % de rangées propres (images 311, 312 et 314 pour les états 227, 228
et 231 de la tenue 8 ; 341, 342, 348, 351, 397 et 401 en tenue 6 ; 417 et 435 en 3 px). Chacune de
ces images suit au moins une image perdue à l'écriture (`dropped_before` ≥ 1), qui aurait pu voir
l'état proprement. Couverture : `states.csv` ; images et pertes voisines : `analyse/frames.csv`
(T6 a). À titre de comparaison, `A-r2`, sans aucune perte, a 39 images sur 300 à moins de 50 % de
rangées propres et voit ses 149 états à au moins 99,4 % de leurs cellules (`states.csv`). 65 états
de la tenue 8 n'ont eu qu'une observation (131 en ont eu deux, 1 en a eu trois) ; en tenue 6, chaque
état vu ne l'a été qu'une fois.

### 7.3 Ce que vaut la rafale telle que captée (REJEU ; nets : CALCUL, T6 b)

`duration_tx_s` est la durée d'affichage de **tous** les états de la condition (14,812 s pour les
221 états de la tenue 8), alors que seuls les blocs des états vus sont comptés : le débit est donc
pénalisé par les états non vus. `net_rates.py` en tire 13,300 états/s (197 / 14,812) mais calcule
les pertes sur les seuls blocs évalués (1,52 %) et déclare « valide » ε = 10 % : c'est faux pour un
transfert, où les 24 états jamais vus sont aussi des effacements (README des pièces, limite 1).
Comptabilité côté émetteur (tous les états affichés émis, pertes totales 12,22 % en tenue 8) :

| Code (tenue 8) | `net_rates.py` : net 10 % [bas] | Émetteur : ε = 10 % suffit ? | ε minimal (pertes mesurées) | Net à cet ε |
|---|---|---|---|---|
| 1/3, réglage S | 521,9 [506,7] | non | 15,1 % | 559,7 |
| 1/2, réglage R | 793,4 [770,3] | non | 15,1 % | 850,9 |
| 4/7 | 902,0 [875,8] | non | 15,1 % | 967,4 |
| 2/3 non aligné | 1 022,6 [993,0] | non | 15,1 % | 1 096,8 |

Le « net à ε minimal » choisit ε après coup : c'est un plafond, pas un débit atteignable sans
retour. En tenue 6, 56,6 % des blocs affichés sont perdus (ε minimal 132,7 %) : la rafale ne dit
rien d'un débit à 20 états/s.

### 7.4 Extrapolation à pleine cadence sans image perdue (CALCUL, T6 c)

Hypothèses : chaque état affiché est vu en entier et se décode comme les états complets de la
rafale ; états/s = états affichés / durée ; en tenue 8, borne basse = net × Wilson 95 % sur les
états complets sans échec (194 / 194 : 0,9806). **Aucune borne basse n'est donnée pour la tenue 6** :
la couverture à pleine cadence, inconnue principale, n'a pas été mesurée, et 69 états vus une
seule fois sur une rafale amputée ne la remplacent pas.

| Condition, code | États/s | Net ε = 10 % [bas] | Net, ε de D5 à p = 3 % [bas] |
|---|---|---|---|
| tenue 8, 1/3 (S) | 14,920 | 585,5 [574,1] | 6,4 % : 605,3 [593,5] |
| tenue 8, 1/2 (R) | 14,920 | 890,0 [872,7] | 6,8 % : 916,7 [898,9] |
| tenue 8, 4/7 | 14,920 | 1 011,9 [992,2] | 7,7 % : 1 033,5 [1 013,4] |
| tenue 8, 2/3 non aligné | 14,920 | 1 147,2 [1 124,9] | 7,7 % : 1 171,7 [1 149,0] |
| tenue 6, 1/2 (R) | 19,794 | 1 180,8 [sans objet] | 6,8 % : 1 216,1 [sans objet] |
| tenue 6, 4/7 | 19,794 | 1 342,4 [sans objet] | 7,7 % : 1 371,1 [sans objet] |

Ce ne sont pas des mesures. En tenue 8, l'extrapolation de la rafale à la main donne les mêmes
débits que `A-r2` sur support aux rendements alignés (585,5 contre 581,8 au réglage S, l'écart venant des
états/s) ; la différence porte sur le 2/3, perdu à 1,9 % sur `A-r2` et à 0 % sur les états complets
ici. Pour la tenue 6, rien ne montre que tous les états seraient vus à 30 i/s sans perte. Par un
CALCUL simplifié (T6 a ; balayage propre de l'écran, ≈ 8,3 ms à 120 Hz, temps de réponse des
pixels, gigue et prolongations ignorés), un état de 50 ms contient une image entière avec 2,1 ms
de marge en 3840 × 2160 (pose 8 ms, défilement 6,54 ms, une image toutes les 33,3 ms), mais avec
−0,05 ms en 4080 × 3060 (défilement 8,72 ms, `check.json` de `A-r2`) : la combinaison tenue 6 et
4080 × 3060 de la piste vers 1 Mio/s (D7, L9) n'est pas couverte, même par ce calcul. Les images
prises pendant une transition gardent 0,1 à 10 % de rangées propres (§7.2). La couverture réelle
à pleine cadence est **non établie** (`A-r1`, seule rafale prévue pour la tenue 6, est perdue).

### 7.5 Binaire 3 px, rendements 2/3 et 3/4 au cadrage serré

- `bin-c3-h8` : 0,75 % d'erreur symbole, 0,982 bit par cellule ; 34 états vus sur 44 ;
  489 450 cellules par état contre 1 102 500 en 2 px (`states.csv`) : 199,1 net au 1/3 dans la
  comptabilité de `net_rates.py`. Pas un candidat pour les paliers de 500 et 1 024.
- 2/3 (non aligné) : 194 / 194 états complets décodés en tenue 8 (REJEU), contre 9 états touchés
  sur 149 pour `A-r2`. 3/4 : seulement la méthode du labo (§5.3), 86 % des blocs évalués ; jamais
  rejoué avec la méthode du produit. **Le cadrage ≥ 1,0 ou la taille 3840 × 2160 (R0, §3) semble
  ouvrir le 2/3 ; les deux ne sont pas séparés ; le 3/4 n'est pas établi.** Base : une rafale tenue
  à la main, amputée d'images, avec 14,8 s de tenue 8.

## 8. Lecture par objectif (toujours en net de l'ADR)

| Objectif | Ponctuel | Borne basse | Statut |
|---|---|---|---|
| 100 Kio/s | dépassé par tous les codes rejoués | réglage S : 567,2 (`A-r2`) | établi le matin en RS dur, avec la métrique « utile » du labo et non le net de l'ADR (rapport de séance 1, §4 bis et §5 : borne basse 147,0 du binaire 3 px) ; ici en rejeu seulement |
| 500 Kio/s | S 581,8 ; R 884,5 (`A-r2`) | **S 567,2 ; R 862,2** (149 états, ε = 10 %) | **atteint en rejeu aveugle hors ligne, à titre provisoire** : une rafale de 10 s, 149 états, en 4080 × 3060 (taille absente du produit, D6) à 0,843, sur PC ; non établi en 3840 × 2160 ; pas en transfert |
| 1 024 Kio/s | 4/7 : 1 005,6 à ε = 10 % ; 1 027,1 à ε = 7,7 % (D5, m = 5, p = 3 %) | 4/7 : 980,2 à 10 % ; 1 001,1 à 7,7 % ; ≥ 1 024 seulement pour ε ≤ 5,3 % | **non établi** : dépend d'un ε que rien n'a validé |

`A-r1-main2` n'ajoute aucune borne : ses nets « tels que captés » (§7.3) sont pénalisés par les
images perdues et ses extrapolations (§7.4) sont des CALCULS. Le cumul de `A-r2` et de
`A-r1-main2` (149 + 194 états) n'est pas fait : cadrages, tenue, taille de capture et pertes
diffèrent, et le cumul ne serait pas légitime sans le dire et le justifier. Critères du lot L2 (ADR
0012) :

- borne basse du réglage S ≥ 500 en aveugle sur `bin-c2` tenue 8 : **atteinte sur `A-r2` (567,2),
  à titre provisoire** : hors du réglage S défini par D7 (4080 × 3060 au lieu de 3840 × 2160,
  taille absente du produit), sur 149 états d'une seule rafale, moins que les « centaines d'états »
  de D8 ; à confirmer en 3840 × 2160. En 3840 × 2160 sur support, il n'y a que `A-r0a` (16 états,
  5,86 % d'erreur symbole) et la fin de `A-r1` (64 états vus, 16,2 %), jamais rejouées par le
  récepteur produit. La borne basse reste ≥ 500 pour ε ≤ 24,8 % (CALCUL, T4) ;
- BLER aveugle à 1/2 et au 4/7 sur ≥ 100 états, avec intervalles : 1 / 9 834 et 1 / 8 940 sur 149
  états (`A-r2`) ; bornes hautes à 95 % par états (Wilson, `m_eff` = 149) : 2,53 % et 2,54 %
  (CALCUL, T4) ;
- couverture et pertes à la tenue 6 : non établies (`A-r1` perdue, `A-r1-main2` amputée) ;
- information par cellule en 4080 × 3060 : 0,770 bit à 1,69 pixel capteur par cellule (`A-r2`),
  0,699 bit à 1,82 (`A-r0b`, 16 états) ;
- prolongations au repos : NOT RUN ; HDR vérifié coupé : oui.

Le seuil du réglage R (≤ 3 % de blocs perdus en aveugle sur ≥ 100 états, D7) est respecté sur
`A-r2` seulement.

## 9. Coût de décodage relevé (REJEU, durées murales sur PC chargé, T8)

Durées murales sur le PC, 32 fils `rayon`, PC chargé par un autre lot : à lire comme des ordres de
grandeur, pas comme un coût sur le téléphone (lot L6 NOT RUN). Sur `A-r2`, décoder tous les blocs
de la rafale (10,05 s d'affichage) a pris 333,3 ms au 1/3, 518,7 ms au 1/2 et 597,1 ms au 4/7
(`decode_ms` de `blocks.csv`, 3,3 à 5,9 % de la durée affichée) ; la chaîne produit
(`ff1_blocks.csv`) 1 089,7, 1 084,2 et 1 433,5 ms. Front par image en 4080 × 3060 : médiane
45,2 ms (p95 65,4), dont marqueurs et homographie 30,4 ms ; étalonnage gelé : 24,0 ms médians par
état. Sur `A-r1-main2` (3840 × 2160, tenue à la main), le front a un p95 de 267,9 ms. Un front à
45 ms par image dépasse les 33 ms d'une cadence de 30 i/s sur ce PC chargé ; aucune conclusion
n'en est tirée pour le téléphone.

## 10. Écarts à la procédure et erreurs de conduite de séance

1. **PC non au repos** pendant toutes les mires (lot L3 en arrière-plan) : la procédure et l'ADR
   l'exigeaient ; les états prolongés (3,4 à 8,8 %) en dépendent peut-être.
2. **Téléphone déplacé pendant `A-r1`** (773 images sans marqueur) puis **entre `A-r1` et `A-r2`**
   (échelle −7,1 % de `A-r0b` à `A-r2` en 4080 × 3060 ; ≈ −6 % depuis la fin de `A-r1`, CALCUL par
   le rapport R0) malgré la consigne 1 de la procédure. Avec le rapatriement différé, l'échec n'a
   été vu qu'à l'analyse, après le départ de l'utilisateur : la rafale qui devait donner des
   centaines d'états en 3840 × 2160, la tenue 6 et le 3 px est perdue.
3. **`A-r2` ni rapprochée ni complète** : 0,843 au lieu de ≈ 1,2 visé, 300 images au lieu de 602
   (149 états au lieu de ≈ 261), choix fait pour limiter l'écriture d'affilée.
4. **Rafales enchaînées sans vider le téléphone**, contre la consigne 2 : `A-r2` démarrée 2 min 47 s
   après le début de `A-r1` (7,2 Gio), sans rapatriement entre les deux ; puis `A-r1-main` (11,5 Go
   encore sur le téléphone, 0 image perdue, 910 Mio/s) et `A-r1-main2` (15,2 Go, soit ≈ 15 Go
   écrits depuis 15 h 59, `phone_reserve.jsonl`). L'écriture de `A-r1-main2` s'est effondrée
   (171 Mio/s, 337 images perdues sur 787), ce qui est cohérent avec l'épuisement du cache
   d'écriture rapide supposé par la procédure (non vérifié ; la place libre suffisait, 18,1 Go).
   **Erreur de l'orchestrateur** : la procédure demandait de rapatrier et supprimer avant
   d'enchaîner.
5. **`A-r1-main` lancée avant que l'utilisateur soit en place** ; émetteur arrêté par Échap, rafale
   inutilisable.
6. Rafales tenues à la main : hors plan et hors du domaine de FF1 (ADR D10, « téléphone tenu à la
   main ») ; utiles comme indication sur le cadrage, pas comme réglage.
7. Non faits : rafale 1920 × 1080 à 60 i/s, auto-test de `lab-tx` sur la campagne, mesure des
   prolongations au repos.
8. Provenance du binaire de rejeu : arbre de travail non commité, source non archivé, binaire
   reconstruit depuis (§6.1).

## 11. Réserves

- Rejeu hors ligne, en coset, sur PC : aucun code du produit affiché, aucun fichier transféré,
  aucune fontaine ni ingestion, rien décodé sur le téléphone ; `BlockCodec` exécuté en coset sur
  les codes alignés seulement.
- Une rafale de 10 s sur support (149 états, moins que les « centaines d'états » de D8), un
  cadrage, un écran, un téléphone ; états consécutifs corrélés ; pas de répétition.
- Capture en 4080 × 3060, absente de l'application produit (ADR D6, « REPORTÉ ») ; au poste de
  `A-r2`, une capture 3840 × 2160 n'aurait eu que ≈ 0,79 pixel capteur par pixel d'écran (CALCUL :
  0,8434 / 1,0711) ; l'enregistrement soutenu en 4080 × 3060 n'est pas acquis ; à poste égal (R0),
  le 4080 × 3060 a donné moins d'information par cellule que le 3840 × 2160 (16 états chacune).
- Codes 1/2, 4/7 et 2/3 construits par `LdpcCode::standard` ; le 4/7 reste « réservé,
  exploratoire » dans l'ADR ; le 2/3 rejoué n'est pas aligné.
- HDR, ISO, cadrage, taille de capture, heure et charge du PC ont changé ensemble depuis le matin.
- Prolongations de l'émetteur mesurées sur PC chargé seulement.

## 12. Conséquences pour l'ADR 0012 et la suite (PROPOSITIONS, non décidées)

1. Consigner dans l'ADR et la procédure : **HDR coupé** pour toute séance FF1 (vérifié à chaque
   rafale, comme ici) ; son effet propre reste à isoler (même cadrage, HDR actif puis coupé).
2. **Cadrage ≥ 1,0 pixel capteur par pixel d'écran** comme cible de mise en place, avec contrôle de
   l'échelle sur l'aperçu avant chaque rafale (le rapatriement différé ne permet pas de voir un
   déplacement à temps) et un support qui ne bouge pas. Mesurer le 3840 × 2160 au cadrage ≥ 1,0
   sur support avant tout investissement dans le 4080 × 3060 (R0, §3 : à poste égal, le
   4080 × 3060 a donné moins d'information par cellule).
3. **Créer un code aligné de rendement 2/3 et le rejouer** sur `A-r2` et `A-r1-main2` (CALCUL
   indicatif, T9 : LDPC(15504, 10336) ou (18576, 12384), 354 et 353 symboles par état, ≈ 1 190 net
   à ε = 10 % au rythme de `A-r2`, jamais construit ni rejoué), puis le 3/4 avec la méthode produit.
4. **Dimensionner ε sur les pertes mesurées**, groupées par état (L4 avec `echecs_par_etat.csv` et
   les motifs de `block_pattern.csv`) avant d'annoncer un débit au-dessus de 1 024 ; garder ε = 10 %
   tant que ce n'est pas fait.
5. **Séance B = premier vrai transfert de fichier** (L7), en 3840 × 2160, PC au repos, téléphone
   vidé avant chaque rafale, rafales espacées.
6. 4080 × 3060 soutenu : non acquis (écriture du téléphone, application produit) ; la tenue 6 et
   le 60 i/s restent NOT RUN et à filmer sur support.

## 13. Points ouverts

- Effet propre du HDR ; effet propre de la taille de capture (3840 × 2160 contre 4080 × 3060) et
  du cadrage ; borne du réglage S en 3840 × 2160 sur des centaines d'états ; couverture réelle de
  la tenue 6 à 30 i/s ; 3/4 en méthode produit ; équivalence 2/3 aligné ; ε validé par simulation
  logique puis transfert.
- `STATUS.md` (hors du périmètre de ce rapport) diffère encore du rapport : en-tête « 15 h 53 à
  16 h 03 » (les rafales vont jusqu'à 16 h 08) ; « 773 premières images » de `A-r1` (773 images sans
  marqueur, jusqu'à l'image 868, verrouillage à partir de 792) ; traitement de `duration_tx_s`
  laissé « à faire confirmer » (confirmé au §7.3 : les états non vus pénalisent le débit).
- Causes non élucidées : 50,8 % de rangées propres sur `A-r0a` ; écart de 0,8 % du rapport R0 ;
  arrêt par Échap de l'émetteur pendant `A-r1-main`.
- Le dépôt contient déjà le numéro de série du téléphone dans
  `research/reports/data/lab_seance1_20261203/session.env` et dans `research/lab/docs/PROCEDURE.md` (signalé, non
  modifié ici).

## 14. Suite donnée le soir même (ajout de l'orchestrateur, 2026-12-03, 18 h 40)

Hors du périmètre de ce rapport, pour mémoire. À 17 h 49, l'utilisateur a rapproché le téléphone
(sur support) et une rafale du plan `A-r1` a été refaite en 3840 × 2160 au cadrage serré, HDR
coupé (dossier de séance `soir-20261203`, hors dépôt). MESURE (analyse du labo, `check.txt`) :
932 images sur 932 verrouillées, aucune perdue, 1,047 pixel capteur par pixel d'écran (l'écran
occupe 97 % de la **hauteur** de l'image 16:9 : c'est la hauteur qui limite le cadrage, non la
largeur), 13 états prolongés sur 484 ; binaire 2 px tenue 8 : erreur symbole 2,75 %, 0,917 bit
par cellule (484 états) ; tenue 6 : 2,52 %, 0,927 bit (160 états) ; binaire 3 px : 0,02 %. Cette
rafale répond au premier point ouvert du §13 (centaines d'états en 3840 × 2160 sur support) ; son
rejeu aveugle, avec des codes alignés de rendement plus élevé, fait l'objet du rapport
`research/reports/FF1_hauts_rendements.md` (NOT RUN à l'heure de cet ajout). Rien dans les sections 1
à 13 ne tient compte de cette rafale.
