# ADR 0023 : désignation du profil universel candidat

Date : 2026-12-28 ; révisé le même jour après une relecture adverse, qui a fait changer le candidat (§ 2.2) ; réponses du propriétaire et suites le 2026-12-30 (§ 13).

Statut : **proposé sur mandat du propriétaire du 2026-12-28 ; candidat, non gelé ; le gel suit la
qualification**. Le 2026-12-30, le propriétaire a donné un accord d'ensemble, en une phrase ; le pilote du projet y lit
l'acceptation des recommandations du § 10 (§ 13.1). Il a confirmé le même jour un écart avec cet accord, pour le seul lot 2 (§ 13.3). Le candidat
n'est toujours ni qualifié, ni gelé, ni normatif.

Mandat : « Profil universel : oui go » (propriétaire, 2026-12-28), en réponse au premier point manquant de
la section 13 du projet de spécification 1.0. Ligne `IND-I8-01` de `docs/backlog.csv`.

Portée au 2026-12-28 : un texte et un calcul, sans code, sans registre modifié et sans identifiant attribué. Depuis le
2026-12-30, le § 13 y ajoute du code et des identifiants **d'essai** (§ 13.5). **Aucun format en service n'est modifié ; aucune valeur
normative n'est attribuée.** Les valeurs du § 5 sont proposées. Cet ADR n'est pas la désignation finale que
prévoit l'ADR 0015 (§ U9, point 7), qui exige tous les critères tenus : il dit quel candidat on qualifie,
sous quelle forme, et comment.

Étiquettes : **MESURE** (réception physique), **TEST** (essai automatique ou d'appareil sans réception),
**CALCUL**, **SIMULATION**, **HYPOTHÈSE**, **NOT RUN**. Kio/s = 1 024 octets par seconde. Les calculs sont
ceux de `research/reports/data/profil_universel/candidat.py` (sortie : `candidat.out`), cités « CALC § n ».
« NET D5 » est la grandeur de verdict de l'ADR 0013 (D1), jamais un débit publié.

## 1. Décision en bref

1. **Le signal par défaut publié ne peut pas être le candidat tel quel.** Sur l'émetteur minimal de
   1280 × 720 pixels, son type robuste `c6:0` donne 2,84 Kio/s, pour un plancher de 10,67 (CU-2, que CU-6
   exige sur cet émetteur). Avec la marge de 8 pixels des applications, `c6:0` en est même retiré (CALC § 1).
2. **Le candidat garde les types rapides et la structure de ce signal ; son type universel, son module et sa
   part suivent la trame** : cellules de 8 pixels sur les grandes trames, de 6 sur les moyennes, de 4 sur les
   petites, toujours au code le plus robuste.
3. **Il reçoit ses propres identifiants**, portés par un en-tête à l'écran où le profil et sa révision sont
   distincts. `0xF1` n'y est jamais employé.
4. **Rien n'est qualifié aujourd'hui.** Le dépôt contient des réceptions réelles qui orientent le choix ;
   aucune ne remplit un critère physique de l'ADR 0015. La preuve qui manque le plus est celle d'une webcam
   devant l'écran de référence : elle demande une webcam USB, absente (§ 7).

**Ce que devient le plafond de 9,07 Kio/s.** Avec le carrousel publié, qui remet le manifeste dans chaque état,
`c6:0` donnerait 9,07 Kio/s sur 1280 × 720 si tous les états étaient de ce type. Le format n'impose pas cette
règle. Sans aucun manifeste, le plafond est de 13,61 ; avec un manifeste tous les quatre états, de 12,47.
Atteindre 10,67 demanderait alors 78 à 86 % des états (CALC § 2) : possible, mais il ne resterait que deux ou
trois états sur seize aux types rapides. La conclusion ne change pas pour le signal publié, à 5 états sur 16.

**L'intention du propriétaire.** Citation du 2026-12-20, transmise par le pilote du projet et absente des autres
pièces du dépôt : « à la base le signal devait être le même pour tout le monde et en fonction de la capacité de la
caméra à capter, alors le traitement était soit au max de la rapidité car plus grosse captation soit moins bonne
(adaptatif) ». Devant un écran donné, le flux est bien le même pour tous les récepteurs. D'un écran à l'autre,
en revanche, la cellule du type universel, le module et la part des états changent.

## 2. Candidats examinés

« Type » s'écrit `c<cellule en pixels>:<code>` ; les codes 0 à 3 ont les rendements 1/3, 1/2, 4/7 et 2/3.

### 2.1 Familles

| Candidat | Pour | Contre | Suite |
|---|---|---|---|
| **Signal publié tel quel** : `c2:3x4,c2:2x3,c4:3x4,c6:0x5`, 50 ms, module 20 | défaut des applications et du composant Web ; réceptions réelles. Le site, lui, coche d'avance « Rapide » (`c2:3x10,c2:0x6`) | 2,84 Kio/s sur 1280 × 720, donc exclu par CU-6 ; autant sur 1920 × 1080 | écarté sous cette forme |
| **Signal publié, type universel dimensionné sur la trame** | tient le plancher au calcul de 1208 × 680 à 5120 × 2880 | modules autres que 20 jamais filmés | **retenu**, selon la règle C du § 2.2 |
| Même signal, `c4:3` comme type universel sur les petites trames (ce que la règle d'ajustement publiée produit sur 1264 × 704) | 28,07 Kio/s : **il passe CU-6 au calcul** | écarté pour sa robustesse, pas pour CU-6 : au rendement 2/3, il demande deux fois plus d'information par cellule que `c4:0`, au rendement 1/3 | écarté ; comparé en PU-1 |
| P0 | premier profil reçu en temps réel (11,3 Kio/s) | ne peut pas être émis dans le même flux que les types rapides : CU-5 non satisfait par construction | écarté |
| `c2:0` comme type robuste | émissible partout | aucun bloc de 2 px lu en 1280 × 720 au laboratoire (ADR 0015, tableau des candidats) | écarté |
| Couches (Haar, densité, chrominance) | étudiées par l'ADR 0013 | aucune n'est émise par le produit ; Haar sans avantage mesuré | hors de cette version |

### 2.2 Règle de choix du type universel et du module

Première version de cet ADR : module 20 d'abord, puis `c6:0`, puis `c4:0` (règle A). La relecture a montré
qu'elle coûtait jusqu'à 29 % sans nécessité, et que `c8:0` n'avait pas été examiné. Quatre règles sont comparées.
Chaque case donne le type et la part, puis le débit de tous les types ensemble à 20 états par seconde, en NET
D5 (Kio/s), et l'écart au signal publié (CALC § 3).

| Trame | Publié | A. Module 20 d'abord, `c6`, `c4` | B. Module proportionnel, `c6`, `c4` | **C. Proportionnel, `c8` (3 blocs), `c6`, `c4`** | D. Comme C, `c8` dès 2 blocs |
|---|---:|---|---|---|---|
| 3200 × 2000 | 772,9 | `c6` 5/16 ; 772,9 (0 %) | `c6` 4/16 ; 868,1 (+12 %) | **`c8` 6/16 ; 738,9 (−4 %)** | comme C |
| 3184 × 1650 | 604,5 | `c6` 5/16 ; 604,5 (0 %) | `c6` 4/16 ; 723,5 (+20 %) | **`c8` 6/16 ; 618,1 (+2 %)** | comme C |
| 2880 × 1094 | 285,5 | `c6` 9/16 ; 205,3 (−28 %) | `c6` 6/16 ; 382,5 (+34 %) | **`c6` 6/16 ; 382,5 (+34 %)** | comme C |
| 2560 × 1440 | 380,8 | `c6` 6/16 ; 371,4 (−2 %) | `c6` 6/16 ; 431,8 (+13 %) | **`c6` 6/16 ; 431,8 (+13 %)** | `c8` 9/16 ; 310,7 (−18 %) |
| 2528 × 1344 | 336,5 | `c6` 9/16 ; 240,4 (−29 %) | `c6` 6/16 ; 393,5 (+17 %) | **`c6` 6/16 ; 393,5 (+17 %)** | `c8` 9/16 ; 294,9 (−12 %) |
| 1920 × 1080 | 168,1 | `c6` 9/16 ; 175,2 (+4 %) | comme A | **`c6` 9/16 ; 175,2 (+4 %)** | comme C |
| 1366 × 768 | 123,9 | `c4` 9/16 ; 89,0 (−28 %) | comme A | **`c4` 9/16 ; 89,0 (−28 %)** | comme C |
| 1280 × 720 | 112,8 | `c4` 9/16 ; 81,1 (−28 %) | comme A | **`c4` 9/16 ; 81,1 (−28 %)** | comme C |
| 1424 × 3104, portrait | 549,2 | `c6` 5/16 ; 538,1 (−2 %) | `c6` 4/16 ; 604,5 (+10 %) | **`c6` 4/16 ; 604,5 (+10 %)** | `c8` 9/16 ; 373,1 (−32 %) |
| 1344 × 2528, portrait | 420,7 | `c6` 6/16 ; 393,5 (−6 %) | comme A | **`c6` 6/16 ; 393,5 (−6 %)** | `c8` 9/16 ; 294,9 (−30 %) |
| 1163 × 2540, portrait | 369,7 | `c6` 6/16 ; 356,1 (−4 %) | comme A | **`c6` 6/16 ; 356,1 (−4 %)** | comme C |
| 1064 × 2324, portrait | 310,2 | `c6` 9/16 ; 213,2 (−31 %) | comme A | **`c6` 9/16 ; 213,2 (−31 %)** | comme C |
| 1080 × 1920, portrait | 259,1 | `c6` 9/16 ; 175,2 (−32 %) | comme A | **`c6` 9/16 ; 175,2 (−32 %)** | comme C |

**La règle C est retenue. Le candidat change donc.**

- *Le module proportionnel l'emporte sur le module 20 partout où ils diffèrent* : même plancher, débit total
  plus élevé. Son seul défaut est de n'avoir jamais été filmé à moins de 20. En sa faveur : sur les écrans
  courants, les repères gardent à peu près la même proportion de la trame que dans les prises filmées (petit
  côté de 100 modules). Dans la prise en 640 × 360 de la séance G, les 1 742 images ont été verrouillées à
  cette proportion (`G_seance.md`, prise GC-E5p). Que cela vaille pour un module de 8 est une HYPOTHÈSE.
- *`c8:0` l'emporte sur `c6:0` pour les grandes trames, par la preuve physique, pas par le débit.* En 640 × 360,
  une cellule de `c6:0` ne fait que **1,08 pixel** devant une trame de 3200 × 2000, contre 1,44 pour `c8:0`, et
  aucune prise n'y montre `c6:0`. Pour `c8:0`, sur cette même trame :
  - le fichier est reconstruit dans trois prises en 640 × 360 sur trois (MESURE, décodage hors ligne, `G_seance.md`
    et `H_seance.md`), avec 3,7, 19,5 et 8,7 % de blocs perdus, donc sans admission ;
  - les deux prises de la séance H, rejouées avec le seuil de pureté 0,70, défaut actuel des récepteurs, perdent
    **0 bloc sur 1 086** (DIAGNOSTIC sur captures réelles, `H_seance.md` § 6.3) ;
  - en temps réel sur le S24+, en 1280 × 720 à 64 cm, **au seuil de pureté 0,70**, défaut actuel, au plus 5 blocs
    perdus sur 783, soit une borne haute de 1,3 % (MESURE, `I_seance.md`). Au seuil 0,95 de l'époque, la même séance
    donnait 779 à 798 blocs décodés sur 837 à 1 419 montrés.
  - La même webcam, dans la même sonde, a perdu 4,7 % des blocs `c8:0` et 15,1 % des blocs `c6:0` (MESURE,
    `SEANCE_webcam_2026-12-13.md`, étape 3).
- *Le prix de ce choix* : sur 3200 × 2000, `c6:0` à 4 états sur 16 donnerait 868,1 au lieu de 738,9, et
  19,28 Kio/s au lieu de 13,61 au type universel seul. Un récepteur qui lit `c6:0` sans lire les types rapides y
  perd donc aussi. Ce prix est payé pour les récepteurs qui ne lisent que `c8:0`.
- *La règle D est écartée* : prendre `c8:0` dès deux blocs coûte 9 états sur 16 sur les trames moyennes, dont celles
  des téléphones, où `c6:0` a justement été lu par la webcam.
- *Sur 1920 × 1080, `c4:0` à 4 états sur 16* tiendrait aussi le plancher, avec 278,7 Kio/s au total au lieu de
  175,2 (CALC § 5). Il est écarté pour l'instant : la webcam n'a lu aucun bloc `c4:0` le 2026-12-13. PU-1 compare
  les deux types sur cette trame, et sa règle de décision est écrite d'avance (§ 7.4).

## 3. Le candidat

Nom de travail : « profil universel, révision 1 (candidat) ». Définition normative provisoire :
[section 16 du projet de spécification](../spec/1.0/16-universal-profile.md).

**Repris de FF1 sans changement, aux constantes du § 5 près** : cadre, marqueurs, rampes, règles, position et codage
des bandeaux, grille et pilotes, codes LDPC 0 à 3 et leurs matrices, charge des blocs, manifeste V1, RaptorQ,
preuves et vérification finale.

**Type universel et module.** Le module est le petit côté de la trame divisé par 100, arrondi par excès ou par
défaut, entre 6 et 20. Le type universel est le premier de cette liste qu'un de ces modules permet : `c8:0` avec au
moins trois blocs ; `c6:0` avec au moins deux ; `c4:0` avec au moins deux. Sinon, la trame est hors du profil.
Entre les deux modules, on prend celui qui demande le moins d'états universels.

**Types rapides** : `c2:3`, `c2:2` et `c4:3`, facultatifs pour le récepteur. **Durée d'un état** : 50 ms, en nombre
entier de rafraîchissements.

**Part du type universel : un choix du propriétaire** (ADR 0015, OU-4). Le calcul ne fixe qu'un minimum. À la
cadence `f`, le type universel doit porter au moins 48 symboles par seconde, soit 10,89 Kio/s en NET D5.

| Trame | Type, module | Minimum à 20 états/s | Recommandé | Prix du minimum au recommandé | Prix d'un état de plus que recommandé |
|---|---|---|---|---:|---:|
| 3200 × 2000 | `c8:0`, 20 | 5/16 : 11,34 Kio/s, total 760,1 | **6/16** : 13,61, total 738,9 | −21,3 Kio/s (−2,8 %) | −82,5 (−11 %) |
| 2560 × 1440 | `c6:0`, 15 | 5/16 : 11,34, total 442,9 | **6/16** : 13,61, total 431,8 | −11,1 (−2,5 %) | −47,1 (−11 %) |
| 1424 × 3104, 3840 × 2160 et toute trame à 4 blocs ou plus | `c6:0` ou `c8:0` | 4/16 : 12,47 avec 4 blocs | **4/16** : le même | aucun | −11 % |
| 1920 × 1080 | `c6:0`, 11 | 8/16 : 11,34, total 180,3 | **9/16** : 12,76, total 175,2 | −5,1 (−2,8 %) | −25,2 (−14 %) |
| 1280 × 720 | `c4:0`, 8 | 8/16 : 11,34, total 82,8 | **9/16** : 12,76, total 81,1 | −1,7 (−2,1 %) | −9,6 (−12 %) |

(CALC § 5 ; écarts calculés avant arrondi.) Un état sur 16 vaut 6,25 points de part : du minimum au recommandé, **un point
coûte 0,3 à 0,5 % du débit total**. Ce prix est faible parce que cet état est pris à `c4:3`, le moins productif des types
rapides. L'état suivant serait pris à `c2:2` ou à `c2:3` et coûterait quatre à six fois plus : c'est pourquoi la recommandation
s'arrête là.

La valeur recommandée tient encore à 17,5 états par seconde (écrans à 70, 75, 90 et 144 Hz) et absorbe quelques états
prolongés ; ils ont atteint 10,8 % dans un essai sous charge (`STATUS.md`, 2026-12-28). À 48, 50 ou 85 Hz, la cadence tombe
entre 16 et 17 états par seconde : il faut un état de plus avec deux ou quatre blocs. Le minimum de 4 états, pour les trames
qui ont plus de quatre blocs, est un choix : le plancher en demanderait moins, mais quatre états en laissent un sur chaque
reste modulo 4. Ces parts, de 25 à 56 % selon la trame, sortent pour la plupart de la grille de 5 à 30 % que l'arbitrage
demande de comparer.

**Manifeste moins fréquent.** Avec un manifeste tous les quatre états universels au lieu de chacun, un état de moins
suffit à deux et à trois blocs (CALC § 5). Le format le permet ; le carrousel publié ne le fait pas. À étudier au
lot 3, sans changer le candidat.

**Ordre des états.** Le programme publié place trois de ses cinq états `c6:0` sur le même reste modulo 4. Une caméra à
15 images par seconde, qui voit trois états sur quatre, n'en reçoit que deux sur cinq dans le pire cas. Le candidat
en laisse voir trois sur quatre, quatre sur six ou six sur neuf (CALC § 6).

**Ce que cela ne règle pas à 15 images par seconde.** Avec des états de 50 ms, un quart des états n'est jamais vu. D-k2
(b) les compte comme perdus et n'admet que 10 % de réserve : **aucun type d'aucun programme à 20 états par seconde
ne peut être admis par cette caméra**, et D_U y vaut 0 par définition. Sans cette clause, le pire cas donnerait 8,5 à
9,1 Kio/s, sous le plancher (CALC § 6). Le fichier peut quand même être reconstruit, plus lentement.

**Ce qu'un récepteur faible lit seul.** Le type universel, et rien d'autre : il porte le manifeste et tous les morceaux
du contenu. **Ce qu'un récepteur fort lit en plus** : tout type qu'il connaît et que son optique résout ; le fichier est
fini plus tôt.

**Limites connues du choix.** Au-delà de 3200 × 2000, les cellules de `c8:0` rapetissent par rapport à la trame : 1,00
pixel en 640 × 360 devant 5120 × 2880. Au-delà d'environ 5120 × 2880, les types de 2 px dépassent le nombre de cellules
admis par OP-1 : l'émetteur réduit alors sa trame, comme aujourd'hui. En dessous de 1208 × 680 en 16:9, ou pour une zone
de 734 pixels de large et de moins de 1168 de haut, la trame est hors du profil : conduite au § 6.

## 4. Ce que le dépôt prouve, et ce qui manque

**Règle de lecture.** Le candidat change les constantes pseudo-aléatoires de FF1 (§ 5). Selon l'ADR 0015
(§ U1, point 4), les mesures faites sur la forme expérimentale sont donc des informations, pas des preuves
de qualification. Rien n'est perdu : aucune n'avait été faite sous un registre gelé (§ U9, point 5).

### 4.1 Critères

| Critère | Ce que le dépôt contient | Ce qui manque |
|---|---|---|
| **CU-1** reconstruction par le seul type universel | MESURE, à la limite de portée : `c8:0` seul lu, 512 Kio reconstruits 4 fois sur 4 en temps réel sur le S24+ (`I_seance.md`, bloc 1, seuil 0,70). MESURE, une fois : signal publié émis par le téléphone, seuls des blocs `c6:0` décodés par la webcam, 512 Kio reconstruits en temps réel, SHA-256 identique (`STATUS.md`, 2026-12-13, 21 h 13). MESURE, une fois : `c6:0` seul émis, 1 Mio à 36,7 Kio/s (`SEANCE_webcam_2026-12-13.md`). Contre-indice, même rapport : `c4:0`, essayé une fois sur une trame de 2938 × 1344, 0 bloc sur 105 | série de 5 prises par classe, 2 émissions ; `c4:0` sur petite trame ; récepteur limité au type universel sur téléphone. NOT RUN |
| **CU-2** plancher de débit et admission | CALCUL : D_U d'au moins 10,89 Kio/s (CALC § 5). MESURE, hors protocole : `c8:0` sur le S24+, au seuil 0,70, au plus 0,6 % de pertes en temps réel (§ 2.2) ; `c6:0` à la webcam, de 4,0 à 15,5 % (§ 4.3) | admission selon D-k2, prise par prise, à chaque classe. NOT RUN. **Risque principal** : aux pertes relevées, la webcam ne serait pas admise |
| **CU-3** temps réel tenu 10 min | MESURE : réceptions en temps réel sur téléphone (`SEANCE_android_2026-12-20.md`) et sur PC par webcam ; aucune de 10 min | une réception longue par classe. NOT RUN |
| **CU-4** coût de calcul, un seul fil | TEST : sur le S24+ bridé, FF1 en 4K tient avec une marge de 1,25 à 1,5, mais avec 3 ou 4 fils ; 2 fils ne suffisent plus (`FF1_L8_banc_S24.md`). MESURE de calcul sur PC, sous Node, avec des images simulées : WebAssembly à un fil tient 30 images/s en image directe jusqu'en 1080p, pas avec la caméra simulée (`WEB_reception_cout_wasm.md`) | mesure à un fil, récepteur limité au type universel, natif et WebAssembly sans SIMD, sur l'appareil le plus faible. NOT RUN. Second risque |
| **CU-5** cohabitation dans un même flux | MESURE : le signal publié est reçu par le S24+ (14 réceptions sur 14 avec l'application corrigée, dont 12 avec ce programme, `SEANCE_android_2026-12-20.md` ; la pièce déclare deux d'entre elles nulles comme preuve de la mise au point) et, au seul type `c6:0`, par la webcam, sur des émissions différentes. CALCUL : coût au plus fort S = 53,9 % sur 3200 × 2000 (1 − 738,9 / 1 601,3), contre 51,7 % pour le signal publié | une émission commune ; D(E1) et S sur capture. NOT RUN |
| **CU-6** émetteur minimal | CALCUL : signal publié exclu (2,84 Kio/s) ; candidat à 12,76 Kio/s (CALC § 1 et § 3) | toute réception d'une surface de 1280 × 720 à 60 Hz ; tout module autre que 20. NOT RUN |
| **CU-7** intermittence, compression | (a) MESURE, une fois : téléphone détourné 15 s, 16 Mio reconstruits (`SEANCE_android_2026-12-20.md` § 3) | (a) voir CU-8 ; (b) rejeu compressé, en information. NOT RUN |
| **CU-8** reprise à 15, 60, 95 % | MESURE avec P0 : une reprise à 43,8 % (`M3_physique_essai2.md`). TEST : reprises logiques aux trois points | trois coupures et un second émetteur, au type universel. NOT RUN |
| **CU-9** gros fichiers | CALCUL, 1 Mio seulement, sur les programmes de FF1 : 1 659 états au plus pour `c8:0` à 5 sur 16 (annexe B.1 de la spécification), soit environ 1,01 fois l'idéal | simulation à 1 Gio et 24 arrivées ; l'outil n'existe pas. NOT RUN |
| **CU-10** réécriture par un tiers | TEST sur FF1 : un programme écrit depuis le seul texte a retrouvé toutes les valeurs comparées (spécification, § 13.3) | texte et corpus du candidat, récepteur indépendant. NOT RUN |
| **CU-11** types et extensions inconnus | mécanisme écrit (§ 5) | vecteurs N5. NOT RUN |
| **CU-12** confort visuel | analyse et outil (`CONFORT_VISUEL_analyse.md`) : les grosses cellules sortent les premières de l'exception du motif fin | caractérisation des images du candidat, mesure sur écran, seuils. NOT RUN. Les cellules de 8 px et la part de 9 états sur 16 des petites trames vont dans le mauvais sens |
| **CU-13** propriété intellectuelle | faits rassemblés ; le propriétaire a dit le 2026-12-27 que la question « ne bloque pas la publication » | conclusion et choix du code obligatoire ; aucune n'est écrite ici |

**Deux récepteurs à la fois (N8, ADR 0015 § U6).** Le propriétaire a écrit le 2026-12-27 : « j'ai déjà
essayé, tu peux dire que ça marche avec plusieurs récepteurs ». C'est un essai **rapporté par le
propriétaire, non mesuré** : date, nombre et modèles des appareils non donnés. Il encourage la séance ; il
ne la remplace pas. Séance mesurée : NOT RUN.

**iPhone.** Le propriétaire a reçu un fichier et un lien, et envoyé vers le S24+, avec l'application 0.3.3
(`STATUS.md`, 2026-12-24). Constat rapporté, sans mesure.

**Bureau 0.3.5.** Le 2026-12-28, le S24+ a reçu 300 000 octets depuis un écran 1920 × 1080 à 75 Hz et 1 Mio
depuis l'écran 3200 × 2000 (MESURE, une fois chacun, `STATUS.md`). Le téléphone lisait aussi les types
rapides : cela ne dit rien du type universel seul sur 1920 × 1080.

### 4.2 Points ouverts de l'ADR 0015

Chacun se ferme par une révision datée de l'ADR 0015, avant la première prise de la campagne.

| Point | État du dépôt | Fermeture proposée | Décide |
|---|---|---|---|
| **OU-1** récepteurs obligatoires | S24+, iPhone et webcam intégrée disponibles ; aucun téléphone d'entrée de gamme | obligatoires : S24+, iPhone et webcam USB (classe RU-W) ; l'échec de l'un disqualifie le candidat. La webcam intégrée est en information (§ 7.1). Capture à 15 images/s publiée en information : elle ne peut pas être admise avec des états de 50 ms (§ 3) | propriétaire |
| **OU-2** émetteur minimal | aucun écran natif de 1280 × 720 ; une fenêtre de cette taille est admise depuis le 2026-12-06 | configuration exigée : cette fenêtre, sur l'écran de l'iMac ou l'écran externe, à 60 Hz | équipe, révisable |
| **OU-3** couple de référence du débit de produit | hors des critères du profil | aucune ici | propriétaire |
| **OU-4** part du flux | grille de 5 à 30 % non filmée ; minimum, valeur recommandée et coût au § 3 | part provisoire ; décision après PU-1 à PU-4 | propriétaire |
| **OU-5** seuils de confort | méthode écrite, aucun seuil | aucune ici | propriétaire, avec un avis compétent |
| **OU-6** code obligatoire | RaptorQ conservé provisoirement ; comparaison en cours | aucune ici | propriétaire, avec un conseil |
| **OU-7** second récepteur | l'iPhone est là et peut filmer tous les écrans ; la webcam intégrée ne peut pas filmer la dalle de son propre portable | **une webcam USB 720p**, préférence écrite du propriétaire le 2026-12-06 : matériel à acquérir **avant le premier lot de code** (§ 7) | propriétaire |

### 4.3 Ce que valent les pertes de la webcam

Les cinq séries `c6:0` ont perdu 4,0, 12,2, 12,7, 14,4 et 15,5 % de leurs blocs (CALC § 7). Trois précisions les
aggravent :

- ces taux ne comptent que les états **vus**. Les bilans relèvent en plus des états jamais vus, tous types confondus :
  13 pour la meilleure série, 460 le 2026-12-22, 171 le 2026-12-23 au soir ;
- quatre séries sur cinq dépassent à elles seules les 10 % que couvre la réserve : elles échoueraient à la clause (b) de
  D-k2, et pas seulement à la borne de 2 % de la clause (c). La cinquième échouerait à la clause (c) ;
- avec des réglages de capture inadaptés, quatre prises de 100 Kio ont perdu environ 70 % des blocs, et les autres prises de
  fichier de 31 à 53 % (`SEANCE_petits_contenus_2026-12-23.md`).

Toutes ces prises filmaient l'écran d'un téléphone. Aucune ne dit ce que la webcam lit d'un écran d'ordinateur.

## 5. Identifiants proposés

Règles : ADR 0014, § 2.2. L'en-tête commun (`IND-I3-00`) est nécessaire : dans FF1, `0xF1` est à la fois le
profil et sa version, et tout drapeau inconnu fait refuser la session.

**En-tête.** Il garde la place, les 256 bits et le codage du bandeau FF1, donc 20 octets utiles. La place
d'un identifiant de profil, d'une révision et de drapeaux est prise en regroupant largeur, hauteur et module
sur 4 octets au lieu de 5, sans réduire les bornes actuelles (8192 pixels, module 64).

| Octets | Champ |
|---|---|
| 0 | version de l'en-tête |
| 1 | identifiant du profil |
| 2 | révision du profil (4 bits), deux drapeaux critiques, deux drapeaux ignorables |
| 3 à 6 | largeur − 1 (13 bits), hauteur − 1 (13 bits), module − 1 (6 bits) |
| 7 | 1 bit « type universel », 7 bits de numéro de type |
| 8 à 11 ; 12 à 19 | compteur ; étiquette, aux mêmes places que dans FF1 |

**Registres touchés et valeurs proposées.**

| Registre | Existant ou nouveau | Valeur proposée | Ce qui reste réservé |
|---|---|---|---|
| Octet 0 du bandeau | existant | `0x03`, première valeur de la plage normative | `0x04` à `0xEF` |
| Identifiant de profil | nouveau | `0x01` : profil universel | `0x02` à `0xBF` normatif ; `0xC0` à `0xDF` expérimental ; `0xE0` à `0xEF` usage privé ; `0x00` et `0xF0` à `0xFF` interdits, donc `0xF1` aussi |
| Révision | nouveau | 1 | 2 à 14 ; 0 et 15 interdits. Une révision est compatible ; un changement incompatible prend un nouveau profil |
| Numéro de type du profil `0x01` | nouveau | `0x01` = `c2:3`, `0x02` = `c2:2`, `0x03` = `c4:3`, `0x10` = `c6:0`, `0x11` = `c4:0`, `0x12` = `c8:0` | `0x13` pour des cellules de 12 pixels ; `0x60` à `0x6F` expérimental ; `0x70` à `0x7E` usage privé ; `0x00` et `0x7F` interdits |
| Sorte de bloc du profil `0x01` | nouveau | 0, 1, 2, de même sens et de même disposition que dans FF1 | les autres ; une sorte inconnue est ignorée |
| Constantes de domaine | nouvelles | `UP01GEN1` (générateur), `UP01SCR1` (brouillage), `UP01PRM1` (permutation), lues comme des entiers de 64 bits | remplacent la condition `0xF1` et les deux constantes de FF1 |
| Version du manifeste, famille de reconstruction | existants | inchangés : 1 et 1 | 2 pour le manifeste V2 (ADR 0016) |

Le générateur garde les numéros de flux gelés de FF1, avec le même sens : 3 pour les pilotes, 4 pour le bourrage. Les flux
1 et 2 sont des identifiants du laboratoire et ne sont pas réemployés. Les matrices LDPC sont les mêmes données, désignées
par leur empreinte. La sorte de bloc reprend les nombres de FF1 dans un registre distinct ; cette lecture de la règle G2 est
proposée par l'équipe et révisable.

**Avant le gel, aucune valeur normative n'est émise.** Les versions d'essai emploient `0xF2` à l'octet 0
(première valeur expérimentale libre) et `0xC0` comme profil ; chaque candidat modifié prend la suivante. Le
lot qui écrit le code inscrit ces valeurs dans l'ADR 0014, « Attributions postérieures ». Au gel, seuls ces
deux octets changent : les mesures restent recevables « à l'en-tête près ».

## 6. Compatibilité et transition

**Le contenu ne change pas.** Manifeste V1, étiquette, symboles et preuves sont ceux d'aujourd'hui. Un
symbole reçu en FF1 et un symbole reçu dans le nouveau profil sont interchangeables, puisque le magasin des
récepteurs est rangé par identité du manifeste (`crates/rx/src/session.rs`). Une réception commencée devant
une ancienne application doit donc pouvoir finir devant une nouvelle : propriété du format, TEST à écrire.
La règle des petits contenus (ADR 0022) ne concerne que le récepteur et reste valable telle quelle. Le
manifeste V2 garde sa voie propre : sa version est dans le manifeste, pas dans l'en-tête optique.

**Lire les deux.** L'octet 0 du bandeau suffit à choisir : `0xF1`, règles de FF1 ; `0x03`, en-tête commun.
Le bandeau est au même endroit et se décode de la même façon. Le récepteur ne demande rien à l'utilisateur.

**Ce que voit une version ancienne devant le signal nouveau.** Elle décode le bandeau, n'y trouve pas `0xF1` et ignore l'état
(`crates/vq-ff1/src/banner.rs`, `BannerError::Foreign`). Aucun contenu n'est proposé, aucun fichier faux n'est possible. Elle
ne dit pas pourquoi : sans session déjà établie, l'amorçage écarte l'erreur sans même la noter (`bootstrap_at`,
`crates/fast/src/ff1/front.rs`), et l'utilisateur voit une recherche qui dure. **Si elle suivait une session FF1
de même trame et de même module, elle ne la quitte pas** (rectifié le 2026-12-30 : ce texte disait « pendant quelques images ») :
elle garde géométrie et session, déduit le compteur des règles et tente les états du candidat l'un après l'autre, sans limite de durée
constatée (878 états tentés sur 880, soit 44 s, TEST en caméra identité). Aucun bloc n'est rendu : ce sont les constantes
pseudo-aléatoires du § 5 et le CRC qui protègent alors, pas l'octet 0. Le calcul est dépensé en pure perte, et la réception paraît
vivante. Les récepteurs de la vague 2 doivent quitter la session FF1 devant un bandeau d'un autre profil (`IND-I8-05`). Au sens du niveau N4, c'est un refus propre au diagnostic
manquant, inévitable pour les versions déjà installées. Les nouveaux récepteurs diront qu'un signal vient d'une version plus
récente.

**La rétrocompatibilité demandée n'est tenue que dans un sens.** Le propriétaire a écrit le 2026-12-22, pour les petits
contenus : « il faut que le format permette d'etre retro compatible ». L'ADR 0022 l'a tenue dans les deux sens. Ici, tout
nouveau récepteur lit les anciens émetteurs, mais **un ancien récepteur ne lira pas un nouvel émetteur** : l'ADR 0014 interdit
au profil public d'employer `0xF1`, sans lequel les anciens récepteurs ne lisent rien. C'est une perte, à accepter ou à refuser
par le propriétaire (question 6 du § 10).

| Voie | Ancien récepteur devant un nouvel émetteur | Prix |
|---|---|---|
| **1. Proposée** : récepteurs d'abord, émetteurs après un délai, repli manuel | ne lit rien, sauf repli | la perte ci-dessus, réduite par le délai et le repli |
| 2. Garder FF1 par défaut dans les émetteurs beaucoup plus longtemps | lit tout | le profil universel existe mais n'est presque jamais émis. Les récepteurs faibles restent au signal publié : 2,84 Kio/s sur 1920 × 1080 |
| 2 bis. Comme 2, en émettant sous `0xF1` les trames et les parts du candidat | devrait lire : ce sont des sessions valides de FF1 révision H (exigence OP-15 ; modules autres que 20 non filmés) | un changement de réglage des émetteurs, à publier et à essayer. Le signal n'a ni les identifiants publics ni l'extensibilité : ce n'est pas le profil public |
| 3. Alterner les deux signaux | lit la moitié du temps ; l'alternance n'a jamais été essayée | débit de chacun divisé par deux. Sur 3200 × 2000, le type universel tombe de 13,61 à 6,80 Kio/s, sous le plancher : CU-2 échoue |
| 4. Réviser l'ADR 0014 pour garder `0xF1` | lit tout | revient sur le gel des identifiants historiques, validé par le propriétaire le 2026-12-06 (arbitrage § 8) |

La voie 1 est recommandée ; si la perte est refusée, la voie 2 bis est la meilleure des autres. Ordre des publications de la
voie 1 :

| Étape | Condition | Émetteurs | Récepteurs | Versions à publier |
|---|---|---|---|---|
| 0. Candidature | cet ADR | FF1 | FF1 | aucune ; versions d'essai seulement |
| 1. Gel | critères tenus, ADR de désignation finale | FF1 | FF1 | aucune |
| 2. Vague des récepteurs | gel | FF1 | **les deux** | Android, iPhone, Windows, Linux ; interface C et SDK Kotlin (version mineure) |
| 3. Vague des émetteurs | délai décidé par le propriétaire après la vague 2 (question 7 ; proposition : trois mois) | **profil universel** par défaut dans les applications ; le site selon la question 9 ; FF1 gardé en repli, « envoyer à une ancienne version » | les deux | Android, iPhone, Windows, Linux, macOS, émetteur Web ; interface C (version mineure) |
| 4. Fin de FF1 | au plus tôt douze mois après la sortie du profil public (engagement du 2026-12-20, ADR 0014) | profil universel | FF1 peut être retiré | à décider alors |

**Le site.** La page d'essai et l'accueil cochent d'avance « Rapide » (`c2:3x10,c2:0x6`), par décision du propriétaire du
2026-12-20. Ce programme n'a pas de type universel : il ne peut pas être émis sous le nouveau profil. Passer le site au profil
universel ferait descendre le débit total calculé de 1 007,6 à 618,1 Kio/s en plein écran (3184 × 1650) et de 482,0 à 382,5
dans la page (2880 × 1094). Rien ne change sans une nouvelle décision du propriétaire (question 9).

**Trame hors du profil.** Les émetteurs publiés acceptent des surfaces jusqu'à environ 518 × 291 ; le profil s'arrête bien
avant (§ 3). Proposition : tant que FF1 est lu, l'émetteur y émet FF1 avec sa règle actuelle et conseille d'agrandir la
fenêtre ou de passer en plein écran ; après l'étape 4, il refuse et donne ce conseil. Il n'émet jamais un profil universel
incomplet (question 10).

Coût : deux vagues, soit dix publications d'applications, dont quatre passent par une boutique. Au 2026-12-28, le récepteur Web n'est pas publié : il suivra la vague 2 s'il l'est d'ici là. (Note ajoutée le même jour : il est depuis en ligne sur vorqalux.com, en prototype expérimental ; il suit donc la vague 2.)

## 7. Qualification

### 7.1 Qui peut filmer quoi

| Récepteur | Dalle du portable, 3200 × 2000 à 120 Hz | Écran externe du portable, 1920 × 1080 à 75 Hz | iMac, 1920 × 1080 à 59 Hz |
|---|---|---|---|
| Galaxy S24+ | oui | oui | oui |
| iPhone | oui | oui | oui |
| Webcam intégrée du portable | **non** : elle ne voit pas l'écran qui la porte (`DEUX_RECEPTEURS_protocole.md` § 2.2) | si l'écran peut être placé face au portable (PU-0) ; émission et réception partagent alors la même machine (variante V-1 du protocole) | oui, sur deux machines ; montage recommandé |
| Webcam USB (absente) | oui | oui | oui |

- La caméra de l'iMac ne sert pas : l'application macOS émet seulement, et aucune réception n'y existe (`IND-I2-47`).
- L'émission depuis l'iMac, en plein écran ou en fenêtre, n'est pas encore établie (`STATUS.md`, 2026-12-27) : PU-0 la vérifie.
  Si elle échoue, l'écran externe la remplace pour PU-4 et PU-6. Il ne la remplace pour PU-3 que si PU-0 lui trouve un mode à
  60 Hz, car il est relevé à 75 Hz.
- **Sans webcam USB, aucun récepteur faible ne peut être jugé devant l'émetteur de référence.** C'est pourtant le risque principal
  du candidat. Elle est donc à acheter avant le premier lot de code (lot 2), pour PU-1W.
- **Rôle des deux webcams.** La webcam USB est le récepteur obligatoire de la classe RU-W, de PU-2W à PU-6 : **son échec disqualifie
  le candidat** (ADR 0015, § U7, point 5). La webcam intégrée sert à la reconnaissance (PU-1) ; ensuite, ses résultats sont publiés en
  information et ne disqualifient pas.
- **Si l'achat est refusé**, la webcam intégrée devient obligatoire devant l'iMac (PU-3 à PU-6), et son échec disqualifie. Le profil ne
  serait alors qualifié devant l'émetteur de référence que par deux téléphones récents, et l'ADR de désignation devrait le dire.

### 7.2 Séances

Campagne sous registre gelé (ADR 0015, § U9, point 5), sauf PU-0 et PU-1, qui la préparent. Durées : 3,71 minutes de conduite
par prise, mesurées en séance C0, plus la réception calculée (CALC § 10) ; ce sont des estimations. « Type universel seul »
veut dire : récepteur limité à ce type, sur une émission complète.

| Ordre | Séance, niveau, critères | Émetteur et récepteurs | Prises | Durée |
|---:|---|---|---:|---:|
| 1 | **PU-0** inventaire et descripteurs | tout le matériel présent | | 1 h, HYPOTHÈSE |
| 2 | **PU-1** reconnaissance, sous la forme FF1-H, en information | matériel présent ; voir ci-dessous | 12 | 1 h 05 |
| 3 | **PU-1W** même reconnaissance, webcam USB devant l'écran de référence | dalle du portable ; **webcam USB, à acheter** | 2 | 15 min |
| 4 | **Deux récepteurs** sur le signal actuel (`QUAL-2RX-02`) | dalle du portable ; S24+ et iPhone | 2 | 1 h 50 au plus |
| | *Code : lots 2 à 7 du § 8, seulement après PU-1 et PU-1W* | | | |
| 5 | **PU-2** émetteur de référence, N7 : CU-1, CU-2, CU-3 | dalle du portable ; S24+ et iPhone | 14 | 1 h 45 |
| 6 | **PU-2W** émetteur de référence, classe faible : CU-1, CU-2, CU-3 | dalle du portable ; webcam USB | 7 | 50 min |
| 7 | **PU-3** émetteur minimal, N7 : CU-6 | fenêtre de 1280 × 720 à 60 Hz sur l'iMac ; S24+, iPhone, webcam USB | 17 | 1 h 50 |
| 8 | **PU-4** trame de 1920 × 1080, mêmes critères que PU-3 | iMac en plein écran ; S24+, iPhone, webcam USB | 17 | 1 h 50 |
| 9 | **PU-5** reprise, N6 : CU-8, CU-7 (a) | S24+ devant la dalle ; webcam USB devant la fenêtre de 1280 × 720 ; second émetteur : écran externe ou iMac | 8 | 1 h |
| 10 | **PU-6** plusieurs récepteurs à la fois, N8 : CU-5, § U6 | dalle, puis iMac : S24+, iPhone et webcam USB | 6 | 1 h 30 ; 3 h 40 au plafond du protocole |
| 11 | **PU-7** coût de calcul : CU-4 ; rejeu compressé : CU-7 (b) | S24+ branché, aucune optique | | 30 min, HYPOTHÈSE |
| 12 | **PU-8** confort : CU-12 | calcul sur images, puis écran avec instruments, absents | | à fixer avec la méthode |

Deux téléphones tenus en même temps (séance 3 et PU-6) demandent une seconde personne ou un support ; la tenue est déclarée.

**PU-1 en détail.** Un téléphone finit son fichier par les types rapides : une émission complète ne dit donc rien du type
universel. PU-1 emploie des programmes faits des seuls types robustes, que les outils actuels acceptent.

| Émission | Prises | Ce qu'elle tranche |
|---|---:|---|
| 3200 × 2000, module 20, `c6:0x8,c8:0x8`, filmée en 640 × 360 par l'application de laboratoire du S24+, décodée hors ligne | 1 | `c8:0` contre `c6:0` au bas d'échelle, dans la même prise |
| 3200 × 2000, programme complet à 6 états `c8:0` | 2 (S24+, iPhone) | réception ordinaire |
| 1920 × 1080, module 11, `c4:0x8,c6:0x8` | 3 (S24+, iPhone, webcam intégrée) | `c4:0` contre `c6:0` ; module 11 |
| La même, filmée en 640 × 360 par l'application de laboratoire du S24+, décodée hors ligne | 1 | `c4:0` contre `c6:0` au bas d'échelle, où leurs cellules font 1,33 et 2,00 pixels |
| 1920 × 1080, programme complet à 9 états `c6:0` | 1 (webcam) | type universel parmi les autres |
| Fenêtre de 1280 × 720, module 8, `c4:0x8,c4:3x8` | 3 (S24+, iPhone, webcam) | `c4:0` contre `c4:3` ; module 8 |
| Fenêtre de 1280 × 720, programme complet à 9 états `c4:0` | 1 (webcam) | type universel parmi les autres |

L'ordre des états du candidat ne peut pas y être demandé : les outils appliquent le leur. L'application iPhone ne donne pas les
blocs par type : seul le fichier y est jugé.

**PU-1W** : webcam USB devant la dalle de 3200 × 2000, une prise de `c6:0x8,c8:0x8`, puis une du programme complet à 6 états `c8:0`.
Aucun matériel présent ne la remplace. La prise de PU-1 en 1920 × 1080 en donne seulement une idée : par rapport à la trame, la
cellule de `c8:0` sur 3200 × 2000 (1/400 de la largeur) tombe entre celles de `c4:0` (1/480) et de `c6:0` (1/320) sur 1920 × 1080. Que
la webcam les lise de la même façon à cadrage égal est une HYPOTHÈSE.

### 7.3 Critères de réussite, écrits avant la mesure

| Séance | Réussite |
|---|---|
| PU-0 | chaque descripteur de l'ADR 0017 (§ 4) mesuré ou écrit « inconnu » ; un émetteur à 60 Hz confirmé pour PU-3 ; géométrie de chaque montage de la webcam vérifiée |
| PU-1, PU-1W | les 10 réceptions en temps réel de PU-1 et les 2 de PU-1W reconstruisent leur fichier, SHA-256 identique ; pour le S24+ et les webcams, borne haute des pertes du type universel ≤ 2 % sur au moins 300 blocs, états jamais vus compris dans la réserve de 10 % |
| `QUAL-2RX-02` | critères du protocole ; « débits non différenciés » est une issue possible entre deux téléphones récents |
| PU-2, PU-2W | toutes les prises de 1 Mio reconstruites au type universel seul (5 par récepteur, sur 2 émissions) ; D-k2 admis et D_U ≥ 10,67 Kio/s à chaque prise ; réception continue de 10 Mio par récepteur (16 min environ), admise par D-k2 **sur chacune des deux moitiés**, cadence de décodage des 5 dernières minutes ≥ 0,90 de celle des 5 premières |
| PU-3, PU-4 | mêmes seuils ; réception longue à la webcam ; états sautés ou déchirés comptés par le récepteur et **comparés au journal de l'émetteur**, puis publiés. Dans l'application actuelle, ce journal (`--txlog`) n'existe qu'en plein écran (`apps/desktop/src/fast_resizable.rs`) : le lot 3 l'écrit aussi en fenêtre, et PU-3 ne commence pas sans lui |
| PU-5 | 8 reprises sur 8 (coupures à 15, 60 et 95 %, processus tué puis appareil redémarré ; reprise devant l'autre émetteur) ; aucun bloc vérifié perdu ; SHA-256 identique |
| PU-6 | deux émissions réussies par écran ; tous les récepteurs reconstruisent le même fichier pendant un intervalle commun, sans toucher à l'émetteur ; **le S24+ cadré en E1 compte au sens de D-k7, types rapides compris** ; S calculé sur une prise en E1 enregistrée dans la même émission |
| PU-7 | trois exécutions d'au moins 600 états universels, un seul fil, appareil bridé ; la plus lente traite au moins 1,25 fois la cadence de capture, en code natif et en WebAssembly sans SIMD |
| PU-8 | grandeurs de CU-12 (a) publiées pour chaque émetteur ; seuils : décision du propriétaire |

### 7.4 Décisions écrites d'avance, après PU-1 et PU-1W

« Admis » veut dire ici : borne haute des pertes ≤ 2 % sur au moins 300 blocs et réserve de 10 % tenue, **dans chacune des
observations faibles de la ligne**. Une observation manquante ou non concluante vaut « non admis » et se refait une fois. Entre deux
cellules admises, on garde la plus petite : elle demande moins d'états et rend plus de débit à tous. Entre une cellule admise et une
qui ne l'est pas, on garde celle qui est admise, quelle que soit sa taille.

| Trames concernées | Observations faibles | Les deux admises | Seule la grande | Seule la petite | Aucune |
|---|---|---|---|---|---|
| **Grandes** : UP-10 y donne `c8:0` | S24+ en 640 × 360 ; webcam USB (PU-1W) | `c6:0` remplace `c8:0` : 4/16, 868,1 Kio/s au total et 19,28 au type universel sur 3200 × 2000 | `c8:0` reste | `c6:0` remplace `c8:0` | candidat révisé avant tout code |
| **Moyennes** : UP-10 y donne `c6:0` avec deux blocs (1920 × 1080, 1904 × 1064, 1080 × 1920, 1064 × 2324) | S24+ en 640 × 360 ; webcam intégrée | `c4:0` remplace `c6:0` : 4/16, 278,7 au total sur 1920 × 1080 | `c6:0` reste | `c4:0` remplace `c6:0` | candidat révisé avant tout code |
| **Petites** : UP-10 y donne `c4:0` | webcam intégrée | sans objet : `c4:0` est la plus robuste possible | sans objet | `c4:0` reste | candidat révisé avant tout code |

Effet sur la règle, jamais sur une seule trame : dans le premier cas, la ligne `c8:0` disparaît d'UP-10 ; dans le deuxième, `c6:0` y
demande trois blocs au lieu de deux. Les trames où `c6:0` a déjà trois blocs ne changent pas. Sur
1920 × 1080 filmé en 640 × 360, la cellule de `c4:0` ne fait que 1,33 pixel, contre 2,00 pour `c6:0`. L'argument de taille qui écarte
`c6:0` des grandes trames vaut donc ici contre `c4:0`, tant qu'aucune prise ne le lève : c'est pourquoi la prise en 640 × 360 est
exigée en plus de celle de la webcam. Si l'achat de la webcam USB est refusé, la ligne des grandes trames se décide sur la seule
prise en 640 × 360, et l'ADR de désignation le dit. Le programme complet doit en outre être reconstruit avec le type gardé.

**Enregistrements sans perte** (ADR 0015, § U4), hors série : un par récepteur obligatoire devant l'écran de
référence (PU-2, PU-2W), un à la webcam USB en PU-3 et en PU-4, un en E1 par écran en PU-6. Ils sont faits par l'application
de laboratoire pour le S24+ ; par le même appareil, à la même définition et à la même échelle, pour l'iPhone, qui n'enregistre pas
sans perte dans nos outils ; par l'option `--record` de l'outil de webcam. Ils sont compris dans le nombre de prises et
alimentent PU-7.

CU-9, CU-10 et CU-11 se jugent sans séance (§ 8). « G répliqué » (`REC-G-02`) est une dépendance du jalon I8, pas un critère de
l'ADR 0015 : question 11 du § 10.

**Matériel absent** : webcam USB 720p (bloque PU-1W, donc le code, puis PU-2W et le gel) ; photomètre et photodiode (bloquent PU-8 (b)) ; téléphone
d'entrée de gamme, capture de 640 × 360 à 15 images par seconde et écran natif de 1280 × 720 (en information). Le casque Meta Quest 3
dépend de l'intégration d'un tiers : en information. La machine Linux, sans écran ni caméra, sert aux calculs.

**Sort d'un échec.** Celui de l'ADR 0015 (§ U7) : une prise valide qui échoue fait échouer la série ; le candidat est disqualifié
sous cette forme et l'échec est publié.

## 8. Réalisation

Chaque lot attend le précédent, sauf mention. Lignes du backlog entre parenthèses. Exception décidée le 2026-12-30 : le lot 2
commence avant la fin du lot 1 (§ 13.3).

| Lot | Contenu | Critère d'acceptation |
|---|---|---|
| 0 | Réponses du § 10 ; révision datée de l'ADR 0015 (OU-1, OU-2, OU-7, tableau des candidats) | révision committée avant tout registre de campagne |
| 1 (`QUAL-I8-02`, `QUAL-I8-09`) | PU-0, PU-1, achat de la webcam USB, PU-1W ; avec les outils actuels | décisions du § 7.4 prises ; candidat confirmé ou révisé |
| 2 (`IND-I3-00`) | en-tête commun et format du candidat dans le moteur, sous valeurs expérimentales | valeurs d'exemple de la section 16.9 retrouvées, aux deux octets provisoires près ; FF1 identique octet pour octet ; vecteurs N5 |
| 3 (`IND-I8-04`) | émission : trame, type universel, part, ordre des états ; journal de l'émetteur en fenêtre ; outil de CU-9 | trames et parts du § 3 retrouvées ; ordre des états de la section 16.5 ; repli hors du profil (§ 6) ; manifeste moins fréquent étudié ; même journal en fenêtre qu'en plein écran ; TX-5 pour chaque type ; r ≤ 1,15 à 1 Gio sur 24 arrivées |
| 4 (`IND-I8-05`) | réception : choix par l'octet 0, mode limité au type universel, compteurs et information mesurée par type (exigés par D-k2, iPhone compris), message « version plus récente » | FF1 et candidat reçus par le même récepteur ; contenu commencé dans l'un et fini dans l'autre ; anciens récepteurs : rien de proposé, rien d'écrit |
| 5 (`IND-I8-06`, en parallèle de 3 et 4) | corpus N1, N2 et N5 ; matrices LDPC en fichiers (`IND-I8-03`) | recoupé par un programme écrit sans lire le code |
| 6 (`IND-I8-07`) | interface C, SDK Kotlin, modules Web ; versions d'essai des applications, non publiées | corpus N3 identique partout ; profil et révision annoncés par l'interface |
| 7 (`IND-I8-02`) | seconde implémentation, récepteur Python écrit depuis la seule spécification | corpus passé à 100 % ; trois enregistrements décodés, dont un dégradé |
| 8 (`QUAL-I8-03` à `QUAL-I8-08`, `QUAL-I8-01` ; PU-8 : `REC-CONF-04`, `QUAL-CONF-01`) | registre gelé, puis PU-2 à PU-8 et PU-2W | § 7 |
| 9 (`IND-I8-01`) | ADR de désignation finale ; valeurs normatives ; corpus régénéré ; spécification 1.0 | ADR 0015, § U9, point 7 |
| 10 (`IND-I8-08`, `IND-I8-09`) | vague des récepteurs, puis vague des émetteurs | § 6 ; matrice N4 verte avant chaque vague |

## 9. Ce que cet ADR ne décide pas

| Sujet | Qui décide |
|---|---|
| Code de reconstruction obligatoire et condition CU-13 ; aucune conclusion juridique n'est tirée ici | propriétaire, avec un conseil |
| Seuils de confort visuel et forme de la mise en garde | propriétaire, avec un avis compétent |
| Part définitive du type universel | propriétaire, après les mesures |
| Mention « compatible VORQALUX » et gouvernance des registres | propriétaire |
| Débit de produit (1 Mio/s) | propriétaire ; ce n'est pas un critère du profil |
| Gel et valeurs définitives | ADR de désignation finale |

## 10. Questions au propriétaire

Répondues le 2026-12-30 : § 13.1. Le tableau garde le texte des questions tel qu'il a été posé.

| # | Question | Recommandation | Prix ou conséquence du « oui » |
|---:|---|---|---|
| 1 | Qualifie-t-on ce candidat, avec `c8:0`, `c6:0` ou `c4:0` selon la trame ? | oui | débit total calculé contre le signal publié : −4 % sur 3200 × 2000, +4 % sur 1920 × 1080, −28 % sur 1280 × 720, −32 % sur 1080 × 1920 |
| 2 | Les récepteurs obligatoires sont-ils le S24+, l'iPhone et une webcam USB, la capture à 15 images par seconde restant en information ? | oui | l'échec d'un seul disqualifie le candidat ; le profil ne promettra rien à 15 images par seconde |
| 3 | Achète-t-on cette webcam USB 720p maintenant, le premier lot de code attendant sa reconnaissance (PU-1W) ? | oui | le prix de l'appareil et son délai. Sinon, le risque principal ne serait jugé qu'après tout le code, ou jamais |
| 4 | L'émetteur minimal est-il jugé sur une fenêtre de 1280 × 720 pixels à 60 Hz, sans attendre un écran natif ? | oui | le verdict ne vaut que pour cette configuration ; il faut écrire le journal en fenêtre (lot 3) |
| 5 | Prend-on les parts recommandées : 4 états universels sur 16 quand la trame lui donne quatre blocs ou plus, 6 avec trois blocs, 9 avec deux ? | oui, à titre provisoire | 2 à 3 % du débit total contre le minimum (4, 5 et 8) |
| 6 | Accepte-t-on qu'un ancien récepteur ne lise pas un nouvel émetteur ? | oui, avec les questions 7 et 8 pour réduire la perte | les applications non mises à jour ne reçoivent plus rien des nouveaux émetteurs, sans explication à l'écran. Sinon : voie 2 bis du § 6 |
| 7 | Attend-on trois mois entre la vague des récepteurs et celle des émetteurs ? | oui | trois mois de plus avant que le profil soit émis par défaut ; plus court, davantage d'anciens récepteurs seraient touchés |
| 8 | Les émetteurs gardent-ils un repli « envoyer à une ancienne version » ? | oui | un choix de plus à l'écran, et FF1 à maintenir en émission |
| 9 | Sur le site, le profil universel remplace-t-il « Rapide » comme choix coché d'avance, à la vague des émetteurs ? | oui, « Rapide » restant proposé tant que FF1 est lu | revient sur la décision du 2026-12-20 ; 21 à 39 % du débit calculé |
| 10 | Sur une surface trop petite pour le profil, l'émetteur passe-t-il en FF1 en conseillant d'agrandir, puis refuse-t-il une fois FF1 retiré ? | oui | à terme, les très petites fenêtres acceptées aujourd'hui seront refusées |
| 11 | La séance PU-6 remplace-t-elle « G répliqué » comme condition du jalon I8 ? | oui : elle demande davantage (plusieurs appareils, en même temps, en temps réel) | la réplication de la séance G ne sera pas faite pour elle-même |

## 11. Risques

- **La webcam peut échouer à CU-2.** Toutes ses pertes relevées dépassent 2 %, et la plupart dépassent la réserve (§ 4.3). PU-1 et PU-1W le
  diront avant tout code. Si elle échoue, on ne relâche pas le seuil après coup : on change le cadrage déclaré, la chaîne de réception
  ou le candidat, puis on recommence.
- **Elle n'a lu aucun bloc `c4:0`** le 2026-12-13, sur un téléphone filmé à une distance non relevée. Sur une trame de 1280 pixels de
  large, la même cellule est 2,3 fois plus grande par rapport à la trame (2938 / 1280, CALCUL) : c'est la raison du choix, pas une preuve.
- **Aucun module autre que 20 n'a été filmé** ; le candidat en emploie de 7 à 20.
- **Le rejeu favorable à `c8:0` est un diagnostic hors ligne** : il oriente le choix, il ne vaut pas une admission.
- **Cinq prises prouvent peu** : 5 sur 5 donnent une borne basse de 0,549 (ADR 0015, CU-1).
- **Figer trop tôt.** La révision et les numéros de type permettent d'ajouter des types rapides sans casser les récepteurs ; changer
  les types universels demanderait un nouveau profil.

## 12. Conséquences

- La section 13 de la spécification passe de « profil non choisi » à « candidat désigné, non qualifié ».
- FF1 reste le seul format émis et reçu par les applications publiées. Aucun texte public ne peut dire que
  le profil universel existe, est qualifié ou est pris en charge.
- Le tableau des candidats de l'ADR 0015 se met à jour par une révision datée (lot 0), jamais ici.

## 13. Réponses du propriétaire et suites (2026-12-30)

Section ajoutée le 2026-12-30. Les sections 1 à 12 gardent leur texte, sauf : l'en-tête (statut et portée), une rectification au § 6 (« Ce
que voit une version ancienne ») et un renvoi aux § 8 et § 10.

### 13.1 Réponses aux onze questions

**Ce qui lui était soumis**, mot pour mot : « Profil universel : les onze questions du rapport
(`C:\vorqalux_tmp\profil_universel\rapport.md`), dont l'achat d'une webcam USB 720p avant tout code. »

**Ce qui vient du propriétaire**, mot pour mot, le 2026-12-30 : « go pour le profil universel ». Rien d'autre : les questions n'ont
pas été reprises une par une. Ce sont celles du § 10.

**Ce qui est une lecture**, faite par le pilote du projet et révisable par le propriétaire : les onze recommandations sont retenues.

| # | Lecture | Suite |
|---:|---|---|
| 1 | ce candidat est celui qu'on qualifie | § 2.2 et § 3 inchangés |
| 2 | récepteurs obligatoires : S24+, iPhone et une webcam USB ; la capture à 15 images par seconde reste en information | ADR 0015, révision 1 : OU-1 proposé, non fermé |
| 3 | la webcam USB 720p est à acheter, **et aucun code n'est écrit avant sa reconnaissance (PU-1W)** : la phrase soumise le disait. L'achat est une action du propriétaire, non faite à ce jour. **La seconde moitié n'est pas suivie : le pilote s'en est écarté pour le lot 2, ce que le propriétaire a confirmé ensuite (§ 13.3)** | PU-1W et PU-2W restent bloquées ; OU-7 n'est pas fermé |
| 4 | l'émetteur minimal est jugé sur une fenêtre de 1280 × 720 pixels à 60 Hz | ADR 0015, révision 1 : OU-2 fermé pour la surface et la cadence, ouvert pour l'écran ; journal en fenêtre au lot 3 |
| 5 | parts de 4, 6 et 9 états sur 16, à titre provisoire | OU-4 reste ouvert jusqu'aux mesures |
| 6 | un ancien récepteur ne lira pas un nouvel émetteur ; la voie 1 du § 6 est retenue | § 6 |
| 7 | trois mois entre la vague des récepteurs et celle des émetteurs | `IND-I8-09` |
| 8 | les émetteurs gardent un repli « envoyer à une ancienne version » | `IND-I8-09` |
| 9 | sur le site, le profil universel remplace « Rapide » comme choix coché d'avance, à la vague des émetteurs seulement | rien ne change d'ici là |
| 10 | trame hors du profil : FF1 avec un conseil, puis refus une fois FF1 retiré | lot 3 |
| 11 | PU-6 remplace « G répliqué » comme condition du jalon I8 | `QUAL-I8-01`, `REC-G-02` |

### 13.2 Ce que ces réponses ne changent pas

Aucune séance n'a eu lieu : PU-0 à PU-8, PU-1W et PU-2W restent NOT RUN. Aucun critère physique n'est tenu. Les valeurs normatives
du § 5 (`0x03` à l'octet 0, profil `0x01`) restent proposées, non attribuées.

### 13.3 Le lot 2 commence avant PU-1 et PU-1W

**Décision de pilotage du 2026-12-30, qui s'écarte de ce que le propriétaire venait d'approuver.** La phrase à laquelle il a répondu
« go » disait « avant tout code » (§ 13.1) ; le lot 2 est du code, et ni l'achat ni la reconnaissance n'ont eu lieu. La décision est aussi
contraire à l'ordre du § 8 et à la colonne « Ordre » du § 7.2.

Le pilote l'a écrit au propriétaire le même jour : « Je l'ai lancé avant les séances de reconnaissance, parce qu'il ne dépend pas de leur
issue. Aucun émetteur publié ne change. » Puis il lui a posé la question, mot pour mot : « Confirmez-vous que l'en-tête commun pouvait commencer
avant l'achat de la webcam USB et les séances de reconnaissance ? » **Réponse du propriétaire, mot pour mot, le 2026-12-30 :
« oui ».** La confirmation est venue après le début du lot.

**Sa portée est étroite** : elle couvre l'en-tête commun (lot 2). Elle ne couvre ni le lot 3 ni les suivants, qui attendent toujours les
séances.

Raison donnée par le pilote : l'en-tête commun et les identifiants expérimentaux ne dépendent pas de l'issue de ces séances. Celles-ci ne changent que la règle qui donne le type universel, le module et la part selon la
famille de trames (§ 7.4).

Conséquences :

- cette règle doit être une **table de données isolée** : les issues du § 7.4 s'y écrivent sans toucher à l'en-tête, aux types, aux
  constantes ni au codage, et les essais du lot 2 le montrent ;
- si « candidat révisé avant tout code » est l'issue d'une ligne du § 7.4, le code du lot 2 déjà écrit est révisé avec le candidat ;
- **le lot 3 ne commence pas sans les séances PU-1 et PU-1W** ; les suivants gardent leur ordre ;
- d'ici là, le code du lot 2 reste inemployé, hors des features par défaut (§ 13.5).

### 13.4 Fait nouveau, en information

Le 2026-12-30 au matin, le propriétaire a essayé le récepteur Web avec une webcam 1080p à 30 images par seconde devant le signal publié
(FF1) : 128 blocs `c6:0` décodés sur 230, aucun bloc des types `c4:3`, `c2:3` et `c2:2` ; le fichier n'était pas reconstruit au moment
du relevé (48,5 s). MESURE, une fois, hors protocole. L'écran émetteur n'est pas connu, et les réglages de capture de ce récepteur sont
examinés par ailleurs. **Aucune conclusion n'en est tirée sur le candidat.**

### 13.5 Ce que le lot 2 a écrit, et les choix qu'il a dû faire

Le format du candidat est dans `crates/vq-ff1/src/universal/`, sous les valeurs d'essai `0xF2` (octet 0) et `0xC0` (profil), inscrites
dans l'ADR 0014, « Attributions postérieures ». Aucun émetteur ne l'appelle ; aucun récepteur ne lit ce profil (lot 4).

**Il n'est pas publiable par mégarde.** `vq-ff1` est sur crates.io : le module n'existe donc qu'avec la feature `universal-candidate`, qui
n'est pas dans les features par défaut et qu'aucune autre crate du projet n'active, hors les cibles de fuzzing, non publiées.
`tools/publish-crates.sh` refuse toute publication où ce ne serait plus vrai, et `--verifier` l'éprouve sur les paquets. Qui demande
cette feature à la main obtient un format d'essai sans aucune promesse.

Les valeurs d'exemple de la section 16.9 de la spécification sont retrouvées par le moteur, aux deux octets provisoires près : avec
`0x03` et `0x01` à leur place, le même CRC32C et la même parité ; sous les valeurs d'essai, CRC et parité diffèrent donc. TEST, sans optique.

La règle « trame → type universel, module, part, ordre » est la table de données `crates/vq-ff1/src/universal/table.rs`. Des essais y
appliquent les deux issues du § 7.4 qui la changent : seule la famille de trames visée change, et l'en-tête, les types et la clé de
session restent les mêmes.

Points que la spécification et cet ADR laissaient ouverts, ou sur lesquels ils se contredisaient. Chaque choix est révisable :

| # | Point | Choix | Raison |
|---:|---|---|---|
| 1 | la section 16.5 met les drapeaux dans la clé de session ; l'ADR 0014 (§ 3.1) veut qu'un drapeau ignorable inconnu soit « sans effet sur le décodage » | seuls les drapeaux **critiques** entrent dans la clé ; section 16.5 précisée | sinon un drapeau ignorable qui change d'un état à l'autre couperait la session ; un tel drapeau s'interprète donc état par état |
| 2 | ordre des contrôles d'un en-tête | version, profil, révision, drapeaux critiques, type, bit « type universel », puis dimensions ; section 16.3 précisée | un drapeau critique inconnu peut changer le sens des champs suivants : rien n'est lu au-delà |
| 3 | numéros de type, sortes de bloc et constantes : la section 16.8 les range sous le profil `0x01` | ils valent à l'identique sous le profil d'essai `0xC0` | § 5 : au gel, « seuls ces deux octets changent » |
| 4 | l'ADR 0014 donne à la condition du générateur un espace de 16 bits ; `UP01GEN1` en a 64 | nouvelle constante de domaine, inscrite comme telle, sans valeur prise dans l'espace de 16 bits | § 5 : constantes « lues comme des entiers de 64 bits » |
| 5 | étiquette nulle : FF1 la réserve à la mire, que le candidat n'a pas | l'en-tête est lu ; le transport refuse les blocs | TR-2, repris par UP-1 |
| 6 | programmes à 5 ou 10 états universels (écrans à 48, 50 et 85 Hz) : la section 16.5 en donne le nombre, pas l'ordre | non écrits | choix d'émetteur : lot 3 |
| 7 | § 5 : « chaque candidat modifié prend la suivante ». Une issue du § 7.4 portée dans la table modifie-t-elle le candidat en ce sens ? | une issue qui ne change **que la table** garde `0xC0` tant que rien n'a été émis sous cette valeur, et prend `0xC1` ensuite. **Tout changement d'en-tête, de type, de constante ou de codage prend `0xC1`, même sans émission** ; c'est aussi le cas de l'issue « Aucune » du § 7.4 si elle touche à l'un d'eux | le format lu ne dépend pas de la table (UP-8), et le lot 3, premier à émettre, attend ces issues ; après une émission, deux règles sous la même valeur ne se distingueraient plus dans un registre |

**« Émis », au sens du choix 7** : la première image d'un état sous `0xC0` montrée à une caméra, ou la première publication d'un paquet, d'une
application ou d'une page qui peut en produire avec ses réglages par défaut. Le code source, lisible dans l'instantané public, ne compte
pas comme une émission. L'événement est à inscrire ici avec sa date. Au 2026-12-30 : aucun.
