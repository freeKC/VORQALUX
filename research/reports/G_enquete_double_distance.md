# Enquête « double distance » (REC-G-06) : pourquoi GC-E5 échoue quand GC-E5p reconstruit

Enquête du 2026-12-07, postérieure aux mesures, sans effet sur le verdict de `research/reports/G_seance.md`. Pièces archivées dans `research/reports/data/g_enquete_20261207/` (voir son `LISEZMOI.md`) ; sauf mention contraire, les chemins de pièces cités ci-dessous sont relatifs à ce dossier.

Enquête du 2026-12-07, POSTÉRIEURE aux mesures de la séance G du 2026-12-06. Elle ne change RIEN au
verdict de la séance : règle gelée, registre figé (`registre_G.json`, commit `ec2a81c`). Tout décodage
fait ici avec d'autres réglages que ceux du registre, ou sur une image modifiée, est un DIAGNOSTIC,
jamais une « réparation » d'une prise.

Version corrigée le 2026-12-07 après relecture adverse : le mécanisme côté décodeur (§ 1, points 1
à 7) est maintenu ; le classement des causes physiques, l'hypothèse démentie du registre et
l'expérience de séance proposée sont repris. Le détail, constat par constat, est au § 12, avec deux
analyses ajoutées (E1, E2).

Étiquettes : **MESURE** = décodage du registre déjà publié (`G_seance.md`, archive
`research/reports/data/g_seance_20261206/`) ; **DIAGNOSTIC** = décodage ou analyse d'enquête sur capture
réelle (images brutes `luma.raw` de la séance, lues sans modification ; ou copies modifiées,
signalées « transplantation ») ; **CALCUL** ; **SIMULATION** ; **HYPOTHÈSE** ; **NOT RUN**.

Notations : `<séance>` = dossier des bruts de la séance ; `<travail>` = dossier de travail de cette
enquête sur la machine de calcul ; `sorties/` et `scripts/` = sous-dossiers `double_distance/sorties/` et
`double_distance/scripts/` de l'archive des pièces. Prises :
GC-E5 = 1280 × 720, téléphone à environ 64 cm ; GC-E5p = 640 × 360, environ 32 cm ; GC-E4 =
1280 × 720, environ 32 cm (même émission G-C, même téléphone tenu à la main, pose 8 ms, ISO 110,
30 images/s, 1 742 images chacune).

## 1. Résultat en bref

**Établi (DIAGNOSTIC, par expériences qui séparent les explications) :**

1. **L'échec de GC-E5 n'est pas un échec de lecture des cellules `c8:0`, mais un effacement de
   rangées entières par le front, au contrôle de pureté des règles temporelles.** Une rangée de
   cellules n'est démodulée que si la règle latérale y est lue « propre » (pureté ≥ 0,95 sur
   les côtés lus, qui doivent désigner le même état). En GC-E5, 39,8 % des rangées le sont (75,7 % en GC-E5p, 90,7 % en GC-E4) ; un état `c8:0`
   n'y est donc vu en moyenne que sur 41,4 % de ses cellules (90,4 % en GC-E5p) ; or le décodage d'un
   état `c8:0` est une fonction en marche d'escalier de cette couverture : 0 bloc décodé sous 30 %,
   97,7 à 100 % au-dessus de 40 % (tableau § 4). Sur les cellules effectivement lues, l'erreur dure
   des états `c8:0` est faible (médiane 0,47 % en GC-E5, 0,11 % en GC-E5p).
2. **Preuve par le décodeur** : le même décodage que le verdict, avec le seul seuil de pureté abaissé
   (DIAGNOSTIC, binaire rustiné, réglage par variable d'environnement), reconstruit le fichier à
   partir des images de GC-E5 (DIAGNOSTIC ; GC-E5 reste INCOMPLETE au verdict de la séance) : seuil 0,90 :
   PASS, `c8:0` 6,63 % de blocs perdus, fichier en 44,8 s ; seuil 0,80 : PASS, **0 / 1 086 bloc
   perdu**, fichier en 41,4 s, SHA-256 attendu, aucun CRC faux. Le même réglage porte GC-E5p de 3,68 %
   à 0 % de pertes (DIAGNOSTIC ; le refus de `c8:0` en E5' par la clause (c) reste acquis au
   verdict).
3. **Ce n'est pas l'échelle** (0,1641 contre 0,1600 pixel de capture par pixel d'écran ; 1,31 contre
   1,28 pixel par cellule `c8:0` ; quatre marqueurs sur toutes les images ; dérive ≤ 0,36 %).
4. **Ce n'est pas le temps** (obturateur déroulant, images à cheval) : les trois prises perdent les
   mêmes images, celles dont la phase tombe au milieu d'un changement d'état (phase 0,4 à 0,6) ; hors
   de ces images, GC-E5 reste uniformément mauvaise (0,45 de rangées propres contre 0,91 et 0,99).
5. **Ce n'est pas le bruit par pixel** : ajouter à GC-E5p un bruit blanc égal, puis double, de
   l'excès de bruit mesuré en GC-E5 ne change rien (rangées propres 0,757 → 0,756 et 0,753 ; pertes
   `c8:0` 3,68 % → 3,87 % et 3,41 %).
6. **Ce n'est pas le bougé d'image à image** : GC-E5 bouge 4,2 fois plus que GC-E5p (0,585 contre
   0,138 pixel par image), mais la fraction de rangées propres d'une image n'en dépend pas
   (corrélation −0,005 ; 0,41, 0,39 et 0,40 par tiers de vitesse).
7. **Les « 828 observations douteuses » ne disent rien de l'identité des états** : c'est un
   indicateur du rejeu (erreur dure > 30 % sans voisin plus proche) qui compte surtout les
   observations des types illisibles à cette échelle (`c2:2`, `c2:3`, `c4:3`) ; seules 3 des 440
   observations `c8:0` de GC-E5 sont douteuses (0 en GC-E5p), et aucune observation n'est plus proche
   d'un état voisin, dans les deux prises.

**Non établi : la cause physique de la mauvaise lecture des règles en GC-E5.** Aucun facteur testé
seul ne la reproduit (HYPOTHÈSES classées au § 9). Le seul levier à fort effet mesuré est la
position de lecture des règles : la lecture par la seule homographie des marqueurs tombe à côté du
centre des bandes, en arc (faible près des marqueurs, maximal à mi-hauteur, vers l'intérieur des deux
côtés, constant d'une image à l'autre : E2, § 12), de 2,0 à 2,5 px écran à mi-hauteur en GC-E5
contre 1,0 à 1,5 en GC-E5p, sur des bandes de 2,1 pixels de capture ; recaler la lecture d'un
décalage horizontal par image comble environ la moitié de l'écart (H1). Le flou horizontal, celui
qui compte pour lire les bandes verticales des règles, est le même en GC-E5 et en GC-E5p (8,7 contre
8,8 px écran) : il distingue GC-E5 de GC-E4, pas de GC-E5p (H2, contredite pour cette paire). Le
« bruit relatif des règles » ne commande pas les rangées propres : GC-E4 lu un pixel sur deux a le
même bruit que GC-E5 et garde 0,650 de rangées propres, et lisser GC-E5 après capture abaisse ce
bruit mais fait chuter les rangées propres (DIAGNOSTIC de relecture, § 8). Les échecs des deux
règles d'une même rangée sont indépendants à l'intérieur d'une image (E1, § 12), ce qui écarte un
mélange temporel commun à la rangée ; le bougé à bout de bras à haute fréquence (H3) n'est pas mesuré
et n'a aucun appui. Une « GC-E5 synthétique » fabriquée à partir de GC-E4 (flou puis un pixel sur
deux) perd 17,8 % des blocs `c8:0` et garde 0,59 de rangées propres : dégradée, mais moins que la
vraie GC-E5 (57,3 %, 0,40).

**Pour le registre** : la fonction figée `apres_c0_registre.py` suppose que la lecture d'un type ne
dépend que de l'information par cellule à x = s_mode × c (une seule variable, équivalence
distance / mode) et que les pertes suivent de R ≤ 0,80 × I. Elle porte la couche de trame, mais
seulement comme une limite binaire : marqueurs ≥ 10 px (l. 212 et 286, appliquée) ; bande de règle
≥ 1,5 px environ (annoncée l. 335, non appliquée ; 2,06 px publiés pour E5 et E5'). GC-E5 dément ce
modèle d'une façon précise : la clause (a) y est tenue (R / GMI = 0,351) et les cellules `c8:0` sont
lisibles, mais 57 % des blocs sont perdus par effacement de rangées dans la couche de trame. La
limite de 1,5 px est démentie : des bandes de 2,1 px de capture coupent 24 % (GC-E5p) à 60 % (GC-E5)
des rangées (9 % à 54 % hors images à cheval sur deux états), et la coupe ne suit pas l'équivalence
distance / mode.

## 2. Ce qui a été fait, et où

- Lecture seule des bruts de la séance sur la machine de calcul (`luma.raw`, `frames.jsonl`,
  `meta.json`, `stats.json` de GC-E5, GC-E5p, GC-E4 ; GC-E3 pour les bords) et des références de
  l'analyse de séance (`analyse/E20261206-223329-GC/rx/<prise>/dec_eq/rapport` et `ff1run_eq`).
- Binaire de DIAGNOSTIC : copie des sources `ec2a81c` dans `<travail>/src_diag`, rustinée par
  `scripts/patch_diag.py` à `patch_diag4.py`, construite hors ligne (`build_diag.sh`, 4 fils, chaîne
  rustc 1.100.1 de la préparation). Sans variable d'environnement, la rustine ne change rien :
  **contrôle** : sur GC-E5 (deux fois, avant et après la dernière rustine) et GC-E5p, `codes.csv`,
  `types.csv`, `progression.csv` sont identiques à l'octet aux références de la séance, `etats.csv` et
  `images.csv` aussi hors colonnes de durée (DIAGNOSTIC, `sorties/c1_journal.txt`). Variables :
  `VQ_DIAG_DUMP` (une ligne par image : amplitudes, bruit relatif et puretés des deux règles,
  rangées propres, positions capteur des centres des marqueurs et de l'écran par l'homographie du
  front), `VQ_DIAG_ROWS` (composantes de la pureté par rangée), `VQ_DIAG_PURITY` (seuil de pureté),
  `VQ_DIAG_AMIN` (seuil d'amplitude, non utilisé : les amplitudes sont loin du seuil),
  `VQ_DIAG_RULER_SEARCH` (recalage horizontal de la lecture des règles).
- `ff1-labreplay ff1-edge-lab` du binaire gelé reconstruit (DIAGNOSTIC : largeur 10-90 % des bords des
  marqueurs et des règles, plateaux, échelles locales, toutes les images).
- Transplantations (DIAGNOSTIC sur copies modifiées, effacées après décodage) : bruit ajouté et flou
  sur GC-E5p (`d1_bruiter.py`) ; GC-E4 réduit en 640 × 360 par moyenne 2 × 2 ou par un pixel sur
  deux, avec ou sans flou préalable (`d2_reduire.py`).
- Chaque décodage de diagnostic : `vorqalux fast-decode --neighbor-eq --expect-sha256 <SHA de G-C>`,
  4 fils, comme le verdict sauf la variable indiquée. Durées : 89 à 134 s par décodage.
- Aucun fichier du dépôt n'a été créé ni modifié ; aucun calcul lourd sur le poste local.

## 3. Géométrie réelle (piste 1)

| | GC-E5p | GC-E5 | GC-E4 | Source |
|---|---|---|---|---|
| Mode, distance consignée | 640 × 360, 32 cm | 1280 × 720, 64 cm | 1280 × 720, 32 cm | `check.txt` (MESURE) |
| Échelle médiane (px capture / px écran) | 0,1600 | 0,1641 | 0,3145 | `geometrie_prises.csv` (CALCUL sur MESURE) ; vidage C1 : 0,1600 / 0,1641 / 0,3145 |
| Écran dans l'image (CALCUL) | ≈ 512 × 320 px, 80 % × 89 % du champ | ≈ 525 × 328 px, 41 % × 46 % | ≈ 1 006 × 629 px | échelle × 3200 × 2000 |
| Pixels de capture par cellule `c8:0` | 1,280 | 1,313 | 2,516 | vidage C1 |
| Pixels de capture par bande de règle (13 px écran) | 2,08 | 2,13 | 4,09 | vidage C1 |
| 5e à 95e centile d'échelle (éq. 4K) | 0,9582 à 0,9624 | 0,4899 à 0,4941 | 0,9423 à 0,9447 | `geometrie_prises.csv` |
| Images verrouillées, à 4 marqueurs | 1 742 / 1 742 | 1 742 / 1 742 | 1 742 / 1 742 | idem |
| Inclinaison du bord haut | 1,59° | 1,39° | 0,69° | A6 |
| Étendue du centre de l'écran sur la prise | 10,6 × 3,6 px | 19,6 × 15,8 px | 12,3 × 32,9 px | A3 |
| Résidu de l'homographie (médiane, hors transitions) | 0,322 px = 0,155 bande | 0,486 px = 0,228 bande | 0,441 px = 0,108 bande | A8 |
| Mise au point verrouillée | 3,214 dpt (≈ 0,31 m) | 1,660 dpt (≈ 0,60 m) | 3,409 dpt (≈ 0,29 m) | `check.txt` |

**Lecture (DIAGNOSTIC).** L'échelle est bien la même (écart 2,6 %), stable pendant la prise, et
tous les marqueurs sont vus : la géométrie nominale ne distingue pas les deux prises. Deux
différences géométriques existent : le résidu de l'homographie, rapporté à la largeur d'une bande de
règle, est 1,5 fois plus grand en GC-E5 ; et la position de l'écran varie davantage (main à bout de
bras). Le résidu ne prédit pas la qualité d'une image À L'INTÉRIEUR d'une prise (corrélation −0,047
en GC-E5) : c'est un écart systématique de la prise, pas une fluctuation.

## 4. Où se perd `c8:0` : couverture, pas lisibilité (piste 4, carte des pertes)

**Par type (DIAGNOSTIC sur les sorties publiées du rejeu `ff1run_eq`, A1).**

| Prise | Type | Observations (douteuses) | Couverture moyenne d'un état (cellules lues / affichées) | Erreur dure des cellules lues (médiane par état) | Blocs décodés |
|---|---|---|---|---|---|
| GC-E5 | `c8:0` | 440 (3) | **0,414** (aucun état complet) | 0,47 % | 464 / 1 032 |
| GC-E5p | `c8:0` | 475 (0) | 0,904 (32 états complets) | 0,11 % | 1 046 / 1 086 |
| GC-E4 | `c8:0` | 543 (0) | 0,996 (247 complets) | 0,00 % | 1 089 / 1 089 |
| GC-E5 | `c4:3` | 296 (185) | 0,426 | 29,8 % | 0 |
| GC-E5p | `c4:3` | 403 (18) | 0,913 | 25,4 % | 0 |
| GC-E5 | `c2:2`, `c2:3` | 257 (257), 383 (383) | 0,863, 0,607 | 41 %, 43 % | 0 |
| GC-E5p | `c2:2`, `c2:3` | 292 (292), 290 (290) | 0,956, 0,940 | 41 %, 41 % | 0 |

**Blocs `c8:0` décodés selon la couverture de l'état (A2).**

| Couverture | < 0,2 | 0,2 à 0,3 | 0,3 à 0,4 | 0,4 à 0,5 | 0,5 à 0,6 | ≥ 0,6 |
|---|---|---|---|---|---|---|
| GC-E5 : états ; blocs décodés | 85 ; 0 % | 58 ; 0 % | 47 ; 2,8 % | 29 ; 97,7 % | 37 ; 100 % | 88 ; 100 % |
| GC-E5p : états ; blocs décodés | 0 | 5 ; 0 % | 8 ; 8,3 % | 6 ; 83,3 % | 2 ; 100 % | 341 ; 100 % |

190 des 344 états `c8:0` observés de GC-E5 ont moins de 40 % de leurs cellules lues : ce sont eux
qui font les 57 % de pertes. Le code `c8:0` (LDPC(18720, 6240), R = 1/3) décode dès que 40 % environ
de ses cellules sont lues, ce qui est cohérent avec son rendement (CALCUL : il faut au moins un tiers
des cellules, plus une marge pour les erreurs).

**Dans le temps et dans l'image (A2, A5).** Les pertes `c8:0` de GC-E5 sont uniformes dans le temps
(blocs décodés par tranche de 10 s : 74/174, 83/180, 76/174, 78/177, 90/180, 63/147) ; les rangées
propres moyennes par tranche de 5 s vont de 0,29 à 0,47 sans tendance. En hauteur, la part de
rangées de règle impures va de 60 % (premier dixième, en haut) à 35 à 45 % (milieu) et 48 % (bas) en
GC-E5, contre 18 à 23 % partout en GC-E5p. Ce n'est donc ni un épisode de la prise, ni un bord ou un
coin de l'image : c'est toute la hauteur de l'écran, toute la durée.

**Les observations douteuses (piste 4).** Dans le code du rejeu (`crates/fast/labreplay/src/ff1run.rs`,
commit `ec2a81c`, l. 169 `INCOHERENT_BER = 0.30` ; l. 1010 à 1026), une observation est « douteuse »
si son erreur dure contre l'état attribué dépasse 30 % sans qu'un état voisin c ± 1 soit nettement
plus proche. Le décompte 828 / 1 376 (GC-E5) contre 600 / 1 460 (GC-E5p) se décompose en 257 + 383 +
185 + 3 contre 292 + 290 + 18 + 0 (`c2:2`, `c2:3`, `c4:3`, `c8:0`) : toutes les observations des
types de 2 px sont « douteuses » dans les deux prises parce que ces types y sont illisibles (erreur
≈ 41 %), et l'écart vient surtout de `c4:3`, dont l'erreur médiane (31,9 % contre 27,9 %) franchit le
seuil de 30 % en GC-E5. L'oracle d'identité ne trouve aucune observation plus proche d'un voisin, dans
les deux prises. Les 14 états « incohérents » du rejeu de GC-E5 (code 6) n'ont produit aucune charge
fausse ; leur cause n'est pas examinée ici.

## 5. Pourquoi tant de rangées impures : la pureté des règles (piste 5)

**Le contrôle dans le code (commit `ec2a81c`).**

- Trame : règles latérales de 8M de large (`crates/fast/src/layout.rs` l. 140 à 143), M = max(6,
  ⌊min(L, H)/100⌋) = 20 pour l'écran 3200 × 2000 (l. 90) ; 12 bandes de 13 px écran (l. 14, 16, 172 à
  176). La taille des règles dépend de l'ÉCRAN, pas du récepteur : à s_mode ≈ 0,16, une bande fait
  2,1 pixels de capture.
- Lecture : une rangée échantillonnée tous les ⌊0,5 / échelle⌋ px écran (`crates/fast/src/ff1/front.rs`
  l. 1459) ; chaque bande lue en trois points à ±s/8 de son centre, interpolation bilinéaire, par la
  seule homographie des marqueurs, sans le recalage fin par pilotes (`crates/fast/src/front.rs`
  l. 394 à 428) ; amplitude minimale 8 niveaux (l. 441 ; jamais atteinte ici : amplitudes médianes
  117 à 175).
- Pureté d'un côté (l. 366 à 390) : 1 − (écart des bits qui changent vers l'état voisin, au-delà du
  bruit) − (excès du pire bit stable au-delà de 1,6 × bruit) ; gains attendus par bit et par
  configuration de voisinage, gain emprunté avec une tolérance de 0,9 (l. 287, 503 à 537) ; bruit
  estimé par l'écart absolu médian (l. 538 à 555).
- Rangée propre (`resolve_row`, l. 1700 à 1725) : côtés lus résolus au même état et pureté minimale
  ≥ `purity` ; un seul côté lu suffit, avec sa pureté (l. 1722) ; deux côtés en désaccord donnent une
  rangée non propre (l. 1719) ; **`purity` = 0,95 par défaut** (l. 1029) ; sinon les cellules de la rangée ne sont pas démodulées
  (l. 1527 et 1612) ; état clos sans rangée propre : non observé (`ff1/front.rs` l. 1584 à 1598).
- Réglages du front en unités d'écran (M, bandes de 13 px) ou absolus (0,95 ; 8 niveaux ; tolérance
  0,9) : aucun n'est adapté à l'échelle ni à la définition de la capture.

**Mesures du vidage par image (DIAGNOSTIC, réglages du verdict, A3).**

| | GC-E5p | GC-E5 | GC-E4 |
|---|---|---|---|
| Amplitude médiane des règles (niveaux), gauche / droite | 139,7 / 137,8 | 134,2 / 148,7 | 174,7 / 172,5 |
| Bruit relatif des règles (écart absolu médian × 1,4826), gauche / droite | **0,019 / 0,020** | **0,046 / 0,039** | 0,017 / 0,012 |
| Rangées pures par côté (≥ 0,95), gauche / droite | 0,804 / 0,783 | 0,598 / 0,549 | 0,909 / 0,912 |
| Rangées où les deux côtés désignent des états différents | 0,000 | 0,017 | 0,000 |
| Rangées propres (moyenne) | 0,757 | 0,398 | 0,907 |

**Composantes de la pureté par rangée (A5).** Ce qui fait tomber une rangée sous 0,95, c'est le
terme des bits qui changent (« transition ») : en GC-E5, 42 % (gauche) et 54 % (droite) des rangées
lues ont ce seul terme ≥ 0,025, contre 27 % et 31 % en GC-E5p et 10 % et 12 % en GC-E4 ; l'excès des
bits stables reste rare (1 à 7 %). Médiane du terme de transition : 0,029 (GC-E5), 0,006 (GC-E5p),
0 (GC-E4) ; 90e centile 0,27 en GC-E5 et GC-E5p (les vraies rangées mêlées), 0,043 en GC-E4. Les
rangées impures de GC-E5 alternent avec des rangées propres le long de la hauteur : 16 changements
par colonne en médiane (18 en GC-E5p, 12 en GC-E4 : l'alternance n'est pas propre à GC-E5 ; ce qui
l'est, c'est la part de rangées impures). Ce n'est pas la bande contiguë d'une transition d'état,
c'est une dégradation diffuse de l'amplitude des bits qui changent par rapport à leur gain attendu.

**Indépendance des deux côtés (E1, DIAGNOSTIC, § 12).** À l'intérieur d'une image, la part de
rangées propres observée égale celle qu'on attend si les échecs des deux règles sont indépendants :
0,398 contre 0,404 en GC-E5, 0,757 contre 0,756 en GC-E5p, 0,907 contre 0,907 en GC-E4 (moyenne
sur les images du produit des parts pures de chaque côté). Le produit des moyennes globales (0,328
en GC-E5) est plus bas, parce que les images à cheval frappent les deux côtés ensemble. Un mélange
temporel à l'échelle de la rangée (obturateur déroulant, tremblement pendant la lecture) frapperait
les deux côtés d'une même rangée, lus au même instant : la cause des rangées impures de GC-E5 est
donc propre à chaque côté (position de lecture, bruit ou flou local), pas commune à la rangée.

**Effet de la phase sous-pixel (A6).** Sur la règle droite, la part de rangées impures dépend de la
position sous-pixel des bandes : de 34 % à 58 % selon le huitième de phase en GC-E5, de 16 % à 33 %
en GC-E5p, constante (10 %) en GC-E4 ; sur la règle gauche, la dépendance est faible. Il y a donc un
effet d'échantillonnage (repliement) des bandes de 2 px, mais le plancher de GC-E5 (34 à 38 %) reste
double de celui de GC-E5p (16 à 18 %).

**Décalage de lecture des règles (A9).** En rééchantillonnant les règles comme le front avec un
décalage horizontal, l'amplitude maximale est atteinte à +2,0 px écran (0,33 px de capture, 15 % de
la bande) sur la règle gauche de GC-E5, avec un gain d'amplitude médian de 16 % (90e centile 27 %) ;
à −1,5 px écran et +7,5 % à droite ; en GC-E5p et GC-E4, les gains au décalage optimal ne sont que
de 2 à 5 %. Les décalages de GC-E5 sont de signes opposés (+2,0 à gauche, −1,5 à droite, dans le
même sens d'abscisse écran) et constants d'une image à l'autre (médianes par image : p10 +2,0 et
p90 +2,5 à gauche ; p10 = p90 = −1,5 à droite) : ce n'est pas une translation, que produirait la
main. GC-E4, même mode, montre le même motif (+1,0 / −1,5 px écran, soit +0,31 / −0,47 px de
capture) avec un gain de 2 à 3 % seulement, sur des bandes de 4,1 px. GC-E5p est aussi décentré
(−1,5 / −1,0 px écran, soit −0,24 / −0,16 px de capture), surtout en translation, avec un gain de
4,6 % (DIAGNOSTIC, A9).

**Profil du décalage selon la hauteur (E2, DIAGNOSTIC, § 12).** Repris par dixième de hauteur de la
règle, le décalage optimal dessine un arc : faible près des marqueurs (haut et bas), maximal à
mi-hauteur, vers l'intérieur de l'écran des deux côtés. À mi-hauteur : +2,5 / −2,0 px écran en GC-E5
(+0,41 / −0,33 px de capture), +1,5 / −2,0 en GC-E4 (+0,47 / −0,63 px de capture), −1,5 / −1,5 en
GC-E5p (−0,24 / −0,24 px de capture ; à gauche presque une translation, de −1,0 à −1,5 sur toute la
hauteur). L'homographie des quatre centres de marqueurs ne suit donc pas la forme réelle de l'écran
dans l'image le long des règles, dans les trois prises : une déformation non projective (distorsion,
traitement d'image du téléphone) ou un biais des centres de marqueurs. À écart égal de l'optimum,
GC-E5 perd un peu plus d'amplitude que GC-E5p (amplitude relative à 2 px écran de l'optimum : 0,86
à 0,87 contre 0,90 ; à 3 px : 0,74 contre 0,79 à 0,80). Ce qui distingue GC-E5, c'est à la fois un
arc plus profond (2,0 à 2,5 contre 1,0 à 1,5 px écran) et une sensibilité un peu plus forte au
décalage ; d'après ces courbes, le décalage plus grand pèse davantage (CALCUL sur E2, à mi-hauteur :
perte d'amplitude de GC-E5 lue sans recalage, environ 20 % à gauche et 12 % à droite ; la même
courbe au décalage de GC-E5p, 1,5 px écran, environ 8 % ; GC-E5p elle-même, environ 6 %).

## 6. Netteté, bruit, chaîne d'image (pistes 2 et 3)

**Bords (DIAGNOSTIC, `ff1-edge-lab`, médiane sur toutes les images, largeur 10-90 % en pixels de
capture ; moyenne des 8 bords de marqueur de chaque orientation).**

| | GC-E5p | GC-E5 | GC-E4 | GC-E3 |
|---|---|---|---|---|
| Bords de marqueur, profil horizontal | 1,41 | 1,44 | 1,54 | 1,68 |
| Bords de marqueur, profil vertical | 1,25 | 1,43 | 1,69 | 1,72 |
| Bords de règle, gauche / droite | 1,15 / 1,06 | 1,07 / 1,05 | 1,55 / 1,48 | 1,78 / 1,53 |
| Plateaux des règles, noir / blanc | 73 à 76 / 206 à 207 | 78 à 88 / 219 à 221 | 42 à 43 / 218 à 219 | 41 à 42 / 217 à 218 |

En pixels de capture, le flou du mode 1280 × 720 vaut 1,5 à 1,7 px de près (GC-E4) et 1,4 px à 64 cm
(GC-E5) : il est fixé en pixels du capteur, donc deux fois plus large par rapport à l'écran à double
distance (CALCUL : 1,44 px / 0,164 = 8,8 px écran en GC-E5 contre 1,54 / 0,3145 = 4,9 en GC-E4).
Rapporté à l'écran, le flou horizontal, celui qui compte pour lire les bandes verticales des règles
(`layout.rs` l. 15 et 16), est le même en GC-E5 et en GC-E5p (8,7 contre 8,8 px écran, moyenne des
8 bords gauche et droit des marqueurs) ; seul le profil vertical est plus large, de 12 % (8,7 contre
7,8 px écran ; 15 % en pixels de capture, 1,43 contre 1,25). Le flou distingue GC-E5 de GC-E4, pas de
GC-E5p. Les bords de règle (bandes de 2 px) sont
tronqués par la mesure (aucun plateau atteint) et ne permettent pas de comparer les nettetés. La mise au point
consignée (1,66 dpt pour 64 cm) n'indique pas de défaut, mais un défaut faible ne se distingue pas
ici d'un flou d'objectif propre à la distance (HYPOTHÈSE).

**Bougé (A3).** Déplacement du centre de l'écran entre deux images (33,3 ms) : médiane 0,585 px
(GC-E5), 0,138 px (GC-E5p), 0,358 px (GC-E4) ; 99e centile 2,10, 0,40, 1,16 px. Pendant la pose de
8 ms, à vitesse uniforme : 0,14 px = 0,11 cellule `c8:0` (GC-E5), 0,03 px = 0,03 cellule (GC-E5p).
Rotation entre images : 0,013° et 0,010° en médiane. Le bougé de GC-E5, en pixels de capture, est
1,6 fois celui de GC-E4 dans le même mode : la tenue à bout de bras bouge plus. Mais la fraction de
rangées propres d'une image n'en dépend pas (corrélation −0,005 en GC-E5, 0,008 en GC-E5p).

**Bruit par pixel (A4, plages fixes des rampes, résidu après un plan, une image sur 20).**

| | GC-E5p | GC-E5 | GC-E4 |
|---|---|---|---|
| Noir (niveau) : bruit | 35 à 39 : 0,92 à 0,98 | 11 à 12 : 1,67 à 1,69 | 37 à 40 : 1,56 à 1,57 |
| Blanc (niveau) : bruit | 217 à 228 : 0,86 | 213 à 221 : 1,20 à 1,26 | 214 à 228 : 1,37 à 1,40 |

Le bruit par pixel dépend du MODE et non de la distance : 1,2 à 1,8 niveau en 1280 × 720 (GC-E4 de
près comme GC-E5 de loin), 0,8 à 1,0 en 640 × 360. C'est la signature d'une réduction avec moyennage
dans la chaîne du téléphone pour 640 × 360 (facteur 1,5 à 1,8 au lieu de 2, bruit corrélé ou
moyennage partiel : HYPOTHÈSE sur la chaîne, que les métadonnées ne décrivent pas : même taille
d'aperçu 1920 × 1080, même décalage de l'obturateur déroulant 6,541 ms, réduction faite par le
processeur d'image). Le noir est plus profond à 64 cm (11 à 12 contre 35 à 40 de près) : l'écran
n'occupe que 41 % du champ et éclaire moins l'objectif ; l'exposition automatique de référence le
confirme : avant verrouillage, à 20 ms, elle donnait ISO 73 en GC-E5 contre ISO 30 en GC-E5p (et
en GC-E4) (`stats.json`, `applied.ae_reference`). Le contraste est donc
meilleur en GC-E5, pas pire.

## 7. Temps : pose, cadence, obturateur déroulant, images à cheval (piste 4)

Pose 8 ms, 30 images/s, décalage de l'obturateur déroulant 6,541 ms sur toute la hauteur, dans les
trois prises (MESURE, `frames.jsonl`). L'écran couvre 46 % des lignes en GC-E5 et 89 % en GC-E5p :
sa lecture dure 3,0 ms contre 5,8 ms (CALCUL). En moyenne, la part de rangées d'écran dont la pose
chevauche un changement d'état ne dépend pas de ce décalage (CALCUL : durée de pose / durée d'un
état, 8 / 50 = 16 % par rangée, plus la réponse de la dalle).

**Phase temporelle des images (A7).** Phase de l'horodatage dans l'état affiché, par ajustement du
compteur du bandeau haut (19,99 états/s, résidu médian 0,21 à 0,27 état). Rangées propres moyennes
par dixième de phase :

| Phase | 0,0 | 0,1 | 0,2 | 0,3 | 0,4 | 0,5 | 0,6 | 0,7 | 0,8 | 0,9 |
|---|---|---|---|---|---|---|---|---|---|---|
| GC-E5 | 0,45 | 0,48 | 0,48 | 0,45 | 0,14 | 0,20 | 0,45 | 0,45 | 0,47 | 0,41 |
| GC-E5p | 0,93 | 0,94 | 0,88 | 0,91 | 0,14 | 0,08 | 0,85 | 0,90 | 0,93 | 0,89 |
| GC-E4 | 0,99 | 1,00 | 0,99 | 1,00 | 0,18 | 0,00 | 0,97 | 1,00 | n.d. | 0,99 |

Les trois prises perdent de la même façon les images à cheval (phase 0,4 à 0,6 : 59 à 100 % de ces
images ont moins de 5 % de rangées propres). Hors de cette fenêtre, GC-E5 est uniformément à 0,41 à
0,48. **Le temps n'est pas ce qui distingue GC-E5** (DIAGNOSTIC).

## 8. Décodages de diagnostic et transplantations (pistes 3 et 5)

Tous : `fast-decode --neighbor-eq --expect-sha256` comme le verdict, binaire rustiné, 4 fils ;
« rangées propres » = moyenne par image ; pertes `c8:0` sur les blocs affichés ; aucun CRC faux dans
aucun décodage. Sources : `sorties/summary_*.txt`, `sorties/types_*.csv`, `sorties/a3_vidages.txt`.

| Décodage (DIAGNOSTIC) | Statut | Rangées propres | Bruit relatif des règles g / d | `c8:0` perdus | Fichier |
|---|---|---|---|---|---|
| GC-E5, réglages du verdict (témoin, = MESURE) | INCOMPLETE | 0,398 | 0,046 / 0,039 | 622 / 1 086 (57,3 %) | 0 / 2 chunks |
| GC-E5, pureté 0,90 | PASS | 0,673 | idem | 72 (6,6 %) | 44,8 s |
| GC-E5, pureté 0,80 | PASS | 0,871 | idem | **0** | 41,4 s |
| GC-E5, pureté 0,70 | PASS | 0,898 | idem | 0 | 41,4 s |
| GC-E5, recalage horizontal des règles (pureté 0,95) | INCOMPLETE | 0,577 | 0,040 / 0,036 | 312 (28,7 %) | 1 / 2 chunks |
| GC-E5p, réglages du verdict (témoin, = MESURE) | PASS | 0,757 | 0,019 / 0,020 | 40 (3,7 %) | 43,0 s |
| GC-E5p, pureté 0,80 | PASS | 0,841 | idem | 0 | 41,4 s |
| GC-E5p, recalage horizontal des règles | PASS | 0,794 | 0,018 / 0,019 | 0 | 41,4 s |
| GC-E5p + bruit apparié à GC-E5 (σ 1,4 au noir, 0,93 au blanc) | PASS | 0,756 | 0,020 / 0,021 | 42 (3,9 %) | 43,4 s |
| GC-E5p + bruit double (σ 2,8 / 1,9) | PASS | 0,753 | 0,021 / 0,023 | 37 (3,4 %) | 43,0 s |
| GC-E5p + flou σ 0,35 px | PASS | 0,748 | 0,019 / 0,020 | 63 (5,8 %) | 44,2 s |
| GC-E5p + flou σ 0,5 px (bords 1,50 / 1,43 : au-delà de GC-E5) | PASS | 0,674 | 0,017 / 0,019 | 171 (15,7 %) | 50,8 s |
| GC-E4 réduit 2 × 2 par moyenne (échelle 0,157) | PASS | 0,724 | 0,032 / 0,029 | 22 / 1 089 (2,0 %) | 41,8 s |
| GC-E4 réduit, un pixel sur deux | PASS | 0,650 | 0,045 / 0,049 | 27 (2,5 %) | 42,3 s |
| GC-E4 flou σ 0,7 px puis un pixel sur deux (bords 1,38 / 1,38) | PASS | 0,709 | 0,032 / 0,024 | 49 (4,5 %) | 43,4 s |
| GC-E4 flou σ 1,04 px puis un pixel sur deux (« GC-E5 synthétique », bords 1,49 / 1,50) | PASS | 0,593 | 0,034 / 0,023 | 194 (17,8 %) | 50,4 s |
| GC-E4 flou σ 1,04 px puis moyenne 2 × 2 (bords 1,53 / 1,54) | INCOMPLETE | 0,541 | 0,034 / 0,024 | 343 (31,5 %) | 0 / 2 chunks |
| Relecture : GC-E5 + flou horizontal σ 0,35 px | INCOMPLETE | 0,391 | 0,045 / 0,039 | 641 (59,0 %) | 0 / 2 chunks |
| Relecture : GC-E5 + flou horizontal σ 0,5 px | INCOMPLETE | 0,367 | 0,040 / 0,037 | 703 (64,7 %) | 0 / 2 chunks |
| Relecture : GC-E5 + flou isotrope σ 0,5 px | INCOMPLETE | 0,371 | 0,040 / 0,036 | 705 (64,9 %) | 0 / 2 chunks |
| Relecture : GC-E5 + flou horizontal σ 0,8 px | INCOMPLETE | 0,314 | 0,033 / 0,034 | 840 (77,4 %) | 0 / 2 chunks |
| Relecture : GC-E4 un pixel sur deux, puis flou horizontal σ 0,5 px | PASS | 0,605 | 0,045 / 0,046 | 90 / 1 089 (8,3 %) | oui |

(Lignes « Relecture » : DIAGNOSTIC de la relecture adverse, même binaire de diagnostic sans variable
de réglage, 4 fils, flou ajouté APRÈS capture ; pièces `relecture_double-distance/sorties/x_resultats.txt`
et `relecture_double-distance/scripts/`. Un flou ajouté après l'échantillonnage n'émule pas un
filtrage fait avant : il ne tranche pas la question du repliement.)

(Le flou σ 0,2 px sur GC-E5p est sans effet : noyau discret quasi identité ; résultats identiques au
témoin. σ 1,04 px en 1280 × 720 double le flou propre de GC-E4, estimé à σ ≈ 0,6 px d'après ses
bords : c'est l'émulation du flou du capteur rapporté à l'écran à double distance.)

**Ce que ces diagnostics apprennent.**

- Le goulet est le contrôle de pureté des règles, pas les cellules : relâcher ce seul seuil donne,
  sur les images de GC-E5, un décodage de DIAGNOSTIC meilleur que le verdict de GC-E5p (0 bloc
  perdu ; les verdicts de la séance restent ceux du registre). Aucune charge fausse n'apparaît, mais le
  seuil protège contre les rangées mêlées de deux états : son abaissement n'a été éprouvé ici que sur
  `c8:0` (R = 1/3) et sur deux prises ; pour les types denses et sur les autres prises : NOT RUN.
- Le bruit blanc par pixel ne compte pas (transplantation sans effet, même doublée).
- Le « bruit relatif des règles » n'est pas la variable qui commande. GC-E4 lu un pixel sur deux a
  le même bruit que GC-E5 (0,045 / 0,049) et garde 0,650 de rangées propres et 2,5 % de pertes ;
  lisser GC-E5 après capture abaisse ce bruit (0,046 → 0,040 → 0,033) tandis que les rangées propres
  chutent (0,398 → 0,391 → 0,367 → 0,314 pour σ 0 / 0,35 / 0,5 / 0,8) et que les pertes montent
  (57,3 → 77,4 %). L'effet du moyennage n'a pas de signe constant : sans flou préalable, la moyenne
  2 × 2 fait mieux que la décimation (0,724 contre 0,650) ; à flou égal (σ 1,04), elle fait pire
  (0,541 et 31,5 % contre 0,593 et 17,8 %). L'hypothèse « bandes lues sans le moyennage du mode
  640 × 360 » n'a donc pas d'appui ; le repliement, qu'un filtre posé après capture n'émule pas,
  reste ouvert (NOT RUN : il faudrait un préfiltre sur une capture plus fine).
- Le flou ajouté coûte cher (GC-E5p : 0,674 à σ 0,5 ; GC-E4 réduit : 0,593 à σ 1,04 avec
  décimation ; GC-E5 : 0,367 à σ 0,5), mais le flou horizontal mesuré est le même en GC-E5 et en
  GC-E5p (§ 6) : il ne peut pas expliquer l'écart entre ces deux prises.
- Le décentrage de la lecture des règles compte : le recaler porte GC-E5 de 0,398 à 0,577 de
  rangées propres et de 57,3 % à 28,7 % de pertes (environ la moitié de l'écart avec GC-E5p). Le
  recalage du diagnostic est un décalage par image ; le décalage réel est en arc selon la hauteur
  (E2) : un recalage par rangée ou par côté n'a pas été fait (NOT RUN).
- Aucun facteur pris seul ne reproduit GC-E5 ; une transplantation combinée (GC-E4 flouté, décimé,
  lu avec l'arc de décalage de GC-E5) n'a pas été faite (NOT RUN).

## 9. Conclusion

**Établi (DIAGNOSTIC).** GC-E5 échoue parce que le front efface 60 % des rangées de cellules au
contrôle de pureté des règles temporelles (seuil 0,95, `front.rs` l. 1029 et 1700 à 1725), ce qui
laisse à chaque état `c8:0` moins de 40 % de ses cellules dans 55 % des cas, sous le seuil de
décodage du code R = 1/3. Les cellules `c8:0` elles-mêmes sont lisibles à cette échelle (erreur dure
médiane 0,47 % sur les cellules lues ; 0 bloc perdu dès que le seuil passe à 0,80). Les explications
« échelle différente », « images à cheval / obturateur », « bruit par pixel », « bougé d'image à
image » et « identité des états » sont écartées par les mesures des § 3, 4, 6 à 8.

**Hypothèses sur la cause physique de la mauvaise lecture des règles, classées par vraisemblance.**

1. **H1 : lecture des règles décentrée par la géométrie des marqueurs, avec une forte sensibilité au
   décalage sur des bandes de 2,1 px.** La lecture, faite par la seule homographie des quatre centres
   de marqueurs, tombe à côté du centre des bandes, en arc selon la hauteur (faible près des marqueurs,
   maximal à mi-hauteur, vers l'intérieur des deux côtés, constant d'une image à l'autre) : 2,0 à
   2,5 px écran à mi-hauteur en GC-E5 (0,33 à 0,41 px de capture), 1,0 à 1,5 en GC-E5p (E2). Sur des
   bandes de 2,1 px, cet écart coûte environ 20 % d'amplitude à gauche et 12 % à droite en GC-E5,
   environ 6 % en GC-E5p ; sur les bandes de 4,1 px de GC-E4, un arc au moins aussi profond en pixels
   de capture (0,47 / 0,63 px) ne coûte que 5 à 6 % à mi-hauteur (2 à 3 % en médiane sur la règle,
   A9). Appuis : recalage horizontal par image (environ la moitié de l'écart,
   DIAGNOSTIC § 8) ; échecs des deux côtés indépendants à l'intérieur d'une image (E1), comme l'attend
   une cause propre à chaque côté. Manques : recalage par rangée et par côté qui suive l'arc,
   transplantation combinée (NOT RUN). Origine de l'arc : non déterminée. Un biais des centres de
   marqueurs donnerait un décalage constant le long de la règle, dont le centre est à la même abscisse
   écran (5M) que les centres des marqueurs (`layout.rs` l. 114 à 120 pour les marqueurs, 140 à 143
   pour les règles) : il peut expliquer la part en translation
   (GC-E5p à gauche), pas l'arc. Une distorsion radiale simple de l'objectif donnerait en GC-E5, écran
   deux fois plus petit et centré, un arc environ huit fois plus faible qu'en GC-E4 en pixels de
   capture (CALCUL : flèche ∝ a·b²) ; on mesure 0,5 à 0,9 fois : ce modèle simple ne convient pas
   (HYPOTHÈSE affaiblie). Restent une déformation par le traitement d'image du téléphone, ou une
   forme réelle de l'écran affiché (HYPOTHÈSES, NOT RUN).
2. **H4 : repliement des bandes de 2 px, sans préfiltre avant l'échantillonnage.** La part de
   rangées impures dépend de la phase sous-pixel des bandes (A6, 34 à 58 % en GC-E5, 16 à 33 % en
   GC-E5p). Ouverte : un flou ajouté après capture ne l'émule pas, et la comparaison moyenne 2 × 2
   contre décimation n'a pas de signe constant (0,724 contre 0,650 sans flou préalable ; 0,541 contre
   0,593 à σ 1,04). Elle ne distingue pas non plus GC-E5 de GC-E5p, qui ont la même largeur de bande
   en pixels de capture. À trancher par un préfiltre posé sur une capture plus fine (NOT RUN).
3. **H3 : bougé à bout de bras à haute fréquence pendant la lecture de l'image.** Le bougé d'image à
   image est 4,2 fois celui de GC-E5p et 1,6 fois celui de GC-E4, mais sans lien avec la qualité de
   l'image (corrélation −0,005). Le décentrage mesuré est constant et de signes opposés à gauche et à
   droite, donc pas une translation par la main ; les échecs des deux côtés sont indépendants à
   l'intérieur d'une image (0,398 observé pour 0,404 attendu, E1), ce qui écarte un mélange temporel
   commun à la rangée. Un tremblement plus rapide que 33 ms n'est pas mesurable avec ces pièces.
   Vraisemblance faible, aucun appui.
4. **H2 : flou relatif plus grand à double distance. Contredite pour la paire GC-E5 / GC-E5p
   (DIAGNOSTIC sur les bords mesurés).** Le flou du mode 1280 × 720 est fixe en pixels du capteur
   (1,4 à 1,7 px) et couvre à 64 cm deux fois plus d'écran qu'à 32 cm : il distingue GC-E5 de GC-E4.
   Mais rapporté à l'écran, le flou horizontal, celui qui compte pour les bandes verticales des
   règles, est le même en GC-E5 et en GC-E5p (8,7 contre 8,8 px écran) ; seul le profil vertical est
   plus large de 12 % (8,7 contre 7,8). La transplantation σ 0,5 sur GC-E5p dépasse déjà les bords de
   GC-E5 dans les deux sens (1,50 / 1,43) et ne descend qu'à 0,674. Le flou ajouté coûte cher, mais le
   flou mesuré ne diffère pas entre les deux prises.

**Pour le bas d'échelle visé (capture effective 640 × 360 à 15 images/s).**

- La couche limitante n'est pas la cellule `c8:0` mais la trame : à s_mode ≈ 0,16, les règles (taille
  fixée par l'écran, M = 20) tombent à 2,1 px par bande et le contrôle de pureté coupe déjà, en
  GC-E5p de près, 9 % des rangées hors images à cheval (0,6 % en GC-E4, 54 % en GC-E5), 24 % en
  comptant les images à cheval, dans les meilleures conditions de la séance. Sur des bandes de 2 px,
  un écart de lecture de quelques dixièmes de pixel coûte cher (§ 5, E2) : toute dégradation
  supplémentaire (distance, autre téléphone, déformation de l'image, compression, bougé) peut faire
  basculer la couverture sous le seuil du code, comme en GC-E5 (HYPOTHÈSE). L'équivalence « même
  s_mode, même lecture » ne vaut pas pour la trame.
- À 15 images/s avec 20 états/s (tenue 6 à 120 Hz), au plus 15 états par seconde peuvent être vus :
  au moins 25 % des états ne seraient jamais observés, et les images à cheval (≈ 20 % des images, § 7)
  en retirent d'autres (CALCUL). La séance avait 1,26 à 1,42 image par état ; garder ce rapport à
  15 images/s demande environ 10 états/s (tenue 12) (CALCUL, HYPOTHÈSE de dimensionnement).
- Leviers à éprouver, hors gel et avant tout nouveau registre (HYPOTHÈSES) : règles plus larges en
  pixels de capture (module M plus grand, l'émetteur de bureau accepte `--module`) ; recalage de la
  lecture des règles qui suive l'arc mesuré, par rangée et par côté (par les pilotes ou par
  recherche ; le diagnostic du § 8 ne fait qu'un décalage par image) ; seuil de pureté
  adapté au bruit mesuré, avec un garde-fou contre les rangées mêlées ; tenue plus longue.

**Pour la prédiction du registre (`apres_c0_registre.py`, figée).** Son modèle est : information par
cellule I fonction de la seule variable x = s_mode × c (interpolée entre points de même cellule, ou
« croisée »), type admis si R ≤ 0,80 × I, pertes supposées suivre de cette admission. Trois
hypothèses du modèle sont démenties par cette paire de prises : (i) l'équivalence distance / mode
(Rév. h de l'ADR 0013, « testée par E5' contre E5 ») : même x, couverture 0,41 contre 0,90 ; (ii) plus
précisément, l'hypothèse implicite que la réception d'un type est limitée par l'information de ses
cellules : en GC-E5 la clause (a) est tenue (R / GMI = 0,351 ; GMI avec égaliseur 0,9503 calculée sur
les cellules lues) et les pertes (57 %) viennent de l'effacement de rangées par la couche de trame,
qui dépend de la largeur des bandes de règle en pixels de capture et de la géométrie de lecture,
pas de c. La couche de trame n'est pas absente du modèle : il ne la porte que comme une limite
binaire, marqueurs ≥ 10 px (l. 212 et 286, appliquée) et bande de règle ≥ 1,5 px environ (annoncée
l. 335 du script, « bande de règle ⌊8M/12⌋ = 13 px, limite ≈ 1,5 px », non appliquée ; 2,06 px
publiés pour E5 et E5'). (iii) L'hypothèse précisément démentie est donc qu'une bande de règle d'au
moins 1,5 px de capture suffit, la trame ne limitant pas au-delà : avec 2,08 et 2,13 px mesurés, on
obtient 0,757 et 0,398 de rangées propres, et 57 % de pertes en GC-E5. La même couche explique aussi
le refus de `c8:0` en GC-E5p par la clause (c) (40 / 1 086 blocs perdus, 0 au seuil 0,80) : la
prédiction croisée « `c8:0` admis » y est démentie par le front, pas par la cellule (DIAGNOSTIC ; le
refus de `c8:0` en E5' par la clause (c) reste acquis au verdict). Une fonction de prédiction future
devrait donc porter une seconde variable : la couverture de trame mesurée en fonction de la bande de
règle en pixels de capture (et du mode, de la tenue), au lieu d'une limite binaire (HYPOTHÈSE de
conception).

**Expérience minimale à refaire en séance pour trancher** (proposition du 2026-12-07, postérieure
aux mesures de la séance G ; registre et prédictions à figer avant la capture ; avertissement de
scintillement et accord du propriétaire avant tout plein écran) :

1. Même émission G-C (M = 20), même téléphone tenu à la main : GC-E5 (1280 × 720 à 64 cm) deux fois
   et GC-E5p (640 × 360 à 32 cm) deux fois, en alternance (répétabilité : une seule prise de chaque
   aujourd'hui).
2. Seconde émission, même programme, **M = 32** (bandes de règle de 21 px écran, 3,4 px de capture à
   s_mode 0,16 ; marqueurs de 6M = 192 px écran, 31,5 px de capture au lieu de 19,7) : une prise GC-E5
   et une GC-E5p. Prédiction à figer, HYPOTHÈSE de dimensionnement non tirée d'une mesure (GC-E4, avec
   des bandes de 4,09 px, fait 0,907 de près) : avec M = 32, GC-E5 garde au moins 0,85 de rangées
   propres et perd au plus 5 % de blocs `c8:0` ; avec M = 20, elle reste sous 0,6 de rangées propres.
   Si M = 32 rétablit GC-E5, la cause est la taille de la trame en pixels de capture (bandes de règle
   ET marqueurs, donc précision de la géométrie), sans séparer les deux ; M = 32 change aussi la zone
   de données et la grille.
3. Chaque prise, à M = 20 et à M = 32, décodée avec le front du verdict ET, préenregistrées, des
   variantes figées du front : pureté 0,80 ; recalage des règles (décalage par image, et recalage par
   rangée et par côté s'il est écrit et éprouvé avant la séance). Si le recalage seul rétablit GC-E5
   à M = 20, la géométrie de lecture est en cause, pas la largeur des bandes. Variantes éprouvées
   d'abord sur toutes les pièces de la séance G (TEST, NOT RUN), y compris les types denses, avec
   `ff1-run` pour contrôler les états incohérents.
4. Pour H3 : GC-E5 répétée une fois téléphone appuyé (bras ou téléphone posé, sans support si aucun
   n'est disponible), sous réserve de l'accord du propriétaire.

Ce qui peut se faire sans séance (NOT RUN) : le recalage des règles par rangée et par côté, qui
suive l'arc mesuré (E2), au lieu d'un décalage par image ; la transplantation combinée (GC-E4
flouté, décimé, lu avec l'arc de décalage de GC-E5) ; l'abaissement du seuil de pureté sur les
autres prises (GC-E1 à GC-E4, GA-E1, GA-E3) pour
mesurer son coût en rangées mêlées.

## 10. Limites

- Une prise par condition : aucune répétabilité ; les écarts entre prises mêlent distance, mode,
  tenue et instant.
- Les transplantations sont des modèles : bruit blanc gaussien (le bruit réel est corrélé), flou
  gaussien isotrope (le flou réel ne l'est pas : profil vertical et horizontal différents), réduction
  2 × 2 idéale (la chaîne du téléphone n'est pas connue).
- Le binaire de diagnostic est une copie rustinée des sources gelées, construite sous Linux ; son
  identité de comportement avec le verdict est contrôlée sur GC-E5 et GC-E5p (sorties identiques hors
  durées), pas sur les autres prises.
- Les mesures de bord à 2 px par bande de règle sont tronquées ; celles des marqueurs reposent sur
  une largeur 10-90 % proche du plancher de l'interpolation bilinéaire (≈ 1 px).
- E2 reprend l'échantillonnage de A9, qui reproduit celui du front sans en être le code : le
  décalage « optimal » maximise une amplitude, au pas de 0,5 px écran, sur une image sur 45 (30 à 36
  images par prise, hors images à cheval).

## 11. Pièces

- `double_distance/scripts/` : scripts lancés sur la machine de calcul (analyse A1 à A9, `b1_edge_lab.sh`, rustines
  `patch_diag*.py`, `build_diag.sh`, lots `c1_lot1.sh` à `c6_lot6.sh`, transplantations
  `d1_bruiter.py`, `d2_reduire.py`) ; `r.sh` (lanceur d'accès à la machine de calcul, qui lit la
  commande d'accès dans le fichier de session) n'est pas archivé.
- `double_distance/sorties/` : résultats des analyses (`a1_types.txt` à `a9_recalage_regles.txt`,
  `a3_vidages.txt`), bords (`b1/*.csv`), résumés et types de chaque décodage de diagnostic
  (`summary_*.txt`, `types_*.csv`, chemins remplacés), journal des décodages (`c1_journal.txt`).
- Sur la machine de calcul, dans `<travail>` : sources rustinées, binaire de diagnostic, vidages par
  image et par rangée (`c1/*/*/diag_images.csv`, `c1/rangees/*/rangees.csv`), magasins de décodage.
  Les copies transplantées des captures ont été effacées après usage.
- Correction après relecture : `correction_double-distance/scripts/` (`e1_independance.py`,
  `e2_profil_decalage.py`, `e2_lot.sh`) et `correction_double-distance/sorties/`
  (`e1_independance.txt`, `e2_profil_decalage.txt`) ; essai de flou de la relecture :
  `relecture_double-distance/scripts/` et `relecture_double-distance/sorties/x_resultats.txt`.

## 12. Corrections après relecture adverse (2026-12-07)

Chaque constat de la relecture a été vérifié sur les pièces (sorties, sources `ec2a81c` sur la
machine de calcul, `stats.json` de la séance). Tous sont fondés ; deux sont nuancés.

| Constat | Vérification | Correction |
|---|---|---|
| 1. H2 ne distingue pas GC-E5 de GC-E5p | Recalcul sur `b1/*.csv` : profil horizontal 8,725 contre 8,807 px écran, vertical 8,745 contre 7,792 (+12 % ; +15 % en pixels de capture). Les bandes de règle sont verticales (`layout.rs` l. 15 et 16). | § 1, § 6, § 8, § 9 : H2 contredite pour la paire, placée en dernier. |
| 2. « Sans le moyennage » contredit | Chiffres confirmés (`a3_vidages.txt`, `summary_reduit_*`, `x_resultats.txt`). Nuance : sans flou préalable, la moyenne 2 × 2 fait MIEUX que la décimation (0,724 contre 0,650) ; « moyenner fait pire » ne vaut qu'à σ 1,04. L'effet du moyennage n'a pas de signe constant. | § 1, § 8, § 9 : H1 réécrite sans le moyennage ; repliement gardé comme hypothèse ouverte (H4). |
| 3. Décentrage mal caractérisé | A9 confirmé (signes opposés, même sens d'abscisse écran dans `a9_recalage_regles.py`, l. 35 à 40 ; p10 et p90 par image). Analyses ajoutées : E1 et E2 (ci-dessous). Nuance : le décalage plus grand pèse davantage que la sensibilité. | § 5, § 9 (H1, H3, origine de l'arc). |
| 4. M = 32 ne sépare pas bandes et marqueurs | `layout.rs` l. 114 à 120 : marqueurs de 6M. Prédiction chiffrée sans appui de mesure. | § 9 : conclusion du point 2 réécrite, prédiction étiquetée, point 3 avec et sans recalage, point 4 téléphone appuyé, date de la proposition. |
| 5. Hypothèse démentie du registre mal nommée | `apres_c0_registre.py` l. 212 et 286 (filtre des marqueurs appliqué), l. 335 (limite de bande de 1,5 px annoncée, non appliquée) ; `apres_c0_registre.out` : 2,06 px pour E5 et E5'. | § 1 et § 9. |
| 6. Règle de la rangée propre | `front.rs` l. 1719 et 1722 confirmées. | § 5. |
| 7. Lecture de `a5_rangees.txt` | p90 de GC-E4 0,0432 ; 18 et 12 changements en GC-E5p et GC-E4. | § 5. |
| 8. Coupe « 24 % » en GC-E5p | `a8_residu.txt` : hors transition 0,908, 0,457, 0,994. | § 1 et § 9. |
| 9. Tournures proches d'une « réparation » | Confirmé. | § 1 (point 2), § 8, § 9. |
| 10. Hygiène et phrase confuse | `d1.log`, `d2.log` : chemins distants remplacés par `<travail>/`. `stats.json` : `applied.ae_reference` = 20 ms, ISO 73 (GC-E5), ISO 30 (GC-E5p, GC-E4). `scripts/r.sh` garde le chemin du fichier de session sur le poste : c'est un script, pas le rapport. | § 6. |

**E1 (DIAGNOSTIC, `e1_independance.py`, vidage par image des réglages du verdict).** Part de
rangées propres observée, et attendue si les deux côtés échouent indépendamment (moyenne sur les
images du produit des parts pures de chaque côté) : GC-E5 0,398 et 0,404 ; GC-E5p 0,757 et 0,756 ;
GC-E4 0,907 et 0,907. Sur les images où chaque côté est pur à plus de 20 % : 0,567 et 0,570 ;
0,904 et 0,903 ; 0,994 et 0,994. À l'intérieur d'une image, les échecs des deux côtés sont
indépendants ; la corrélation globale (0,398 contre 0,328 pour le produit des moyennes) vient des
images à cheval.

**E2 (DIAGNOSTIC, `e2_profil_decalage.py`, même échantillonnage que A9, une image sur 45 hors images
à cheval).** Décalage optimal médian par dixième de hauteur de la règle (haut vers bas, px écran) :

| Prise, règle | Profil | À mi-hauteur, px de capture |
|---|---|---|
| GC-E5, gauche | +1,0 +1,5 +2,0 +2,5 +2,5 +2,5 +2,5 +2,0 +1,5 +1,0 | +0,41 |
| GC-E5, droite | −0,5 −1,0 −1,5 −2,0 −2,0 −2,0 −2,0 −2,0 −1,5 −1,0 | −0,33 |
| GC-E5p, gauche | −1,0 −1,0 −1,5 −1,5 −1,0 −1,5 −1,5 −1,5 −1,5 −1,0 | −0,16 à −0,24 |
| GC-E5p, droite | −0,5 −1,0 −1,0 −1,5 −1,5 −1,5 −1,5 −1,0 −1,0 −0,5 | −0,24 |
| GC-E4, gauche | +0,0 +0,5 +1,0 +1,5 +1,5 +1,5 +1,5 +1,0 +0,5 +0,0 | +0,47 |
| GC-E4, droite | −0,5 −1,5 −1,5 −2,0 −2,0 −2,0 −2,0 −2,0 −1,5 −0,5 | −0,63 |

Amplitude relative à l'optimum quand on s'en écarte (médiane, gauche / droite) : à 1,5 px écran,
0,916 / 0,921 (GC-E5), 0,936 / 0,935 (GC-E5p) ; à 2,0 px, 0,861 / 0,867 et 0,896 / 0,895 ; à
3,0 px, 0,737 / 0,738 et 0,793 / 0,798 (côté négatif ; le côté positif est symétrique à 0,02 près).

Ce que la correction change aux conclusions : le mécanisme côté décodeur reste établi (DIAGNOSTIC).
Les causes physiques restent des HYPOTHÈSES ; leur classement devient H1 (géométrie de lecture des
règles, en arc, sur des bandes de 2 px) > H4 (repliement, ouvert) > H3 (bougé, sans appui) > H2
(flou, contredite pour la paire). L'affirmation « bandes lues sans le moyennage du mode 640 × 360 »,
réfutée, est retirée. L'origine de l'arc n'est pas établie.
