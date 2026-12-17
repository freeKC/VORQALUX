# REC-G-21 : rangées mal attribuées ou mêlées, instrument par rangée (DIAGNOSTIC)

Note de DIAGNOSTIC du 2026-12-09, postérieure aux mesures : rien ne modifie le verdict de la séance G
(commit `ec2a81c`) ni le décodeur de production ; rustine de la copie de DIAGNOSTIC des sources, sur
la machine de calcul seulement. Étiquettes : **DIAGNOSTIC**, **CALCUL**, **HYPOTHÈSE**, **NOT RUN**.
`<travail>` = dossier de l'enquête G sur la machine de calcul ; « 0,95 » = seuil du produit.
Version corrigée après relecture adverse (§ 10) : la rustine et la règle figée sont inchangées ;
les lectures ajoutées sont marquées « postérieure au figeage » (pièces `sorties/correction/`).
Pièces : `research/reports/data/g_rangees_20261209/` (les chemins `rustine.patch`, `scripts/` et
`sorties/` de cette note s'y lisent ; `SHA256SUMS.txt` y couvre les pièces, pas cette note).

## 1. Instrument (rustine figée avant tout décompte)

- `rustine.patch` : diff contre `<travail>/purete/src_diag`, SHA-256
  `7af002338dcc476ef0c99a079d3666f430a028f252e0d8f8f9bc510ceae06e3e`. Figée à 10:26 avec la règle
  (`scripts/r_resume.py`, `eb438431…`), avant le premier décompte (`sorties/variante_figee.txt` ;
  preuve déclarative : empreintes et horodatages). Seul essai préalable, sans pièce livrée : ff1-run
  sur les images 0 à 150 de GC-E1 à 0,95 (lecture d'un voisin à cellules plus fines corrigée).
- `VQ_DIAG_RANGEES=<csv>` (front FF1) : par image et rangée de règle : référence, par côté code, pureté
  et état résolu, résultat de `resolve_row`, issue (admise, pureté, désaccord, écart, etc.).
- `VQ_DIAG_RANGEES_ERR=<csv>` (ff1-run, module `diag_rangees`) : une ligne par rangée de cellules
  admise de chaque observation (image x état c) : pureté, cellules, erreurs DURES contre c ; pour
  c - 1 et c + 1 régénérés : cellules comparables N, différentes de c D, décidées comme le voisin
  parmi elles K, erreurs parmi les cellules égales A. Voisin d'une autre cellule : lu dans sa grille
  au centre de la cellule de c (bit majoritaire sous une sonde de ±0,5 px écran ; égalité, pilote ou
  hors grille : non comparable).
- Construction hors ligne, `--locked`, verrou de la préparation, aucun avertissement :
  `ff1-labreplay` `fdeee14b…`, `vorqalux` `85374dda…` (`sorties/construction.txt`).

**Règle figée** : beta = K / D, eps = A / (N - D), x = beta - eps ; voisin éligible si D >= 32 et
N - D >= 32 ; v* = voisin de plus grand beta. **Mal attribuée** : beta* moins deux écarts-types > 0,5.
**Mêlée** : sinon, x* >= 0,10 et z* >= 4. **Nette** : le reste. Toutes les rangées admises sont
évaluables. Postérieur au figeage : si une part m des cellules suit le voisin, beta = eps + m (1 -
2 eps), donc **x = m (1 - 2 eps)** ; x >= 0,10 équivaut à m >= 11 % pour F-r3, GC-E1 et les `c8:0`
(eps 0,03 à 0,07), m >= 16 % pour GC-E3 et GA-E3 (eps 0,18 à 0,19), m >= 56 % pour les types de 2 px
de GC-E5 (eps 0,41). L'instrument ne voit que les DÉCISIONS DURES : « nette » = aucune décision
basculée de façon détectable vers le voisin, pas « sans mélange » (sur un type à erreur dure nulle,
« 0 mêlée » ne prouve rien). « Mal attribuée » = plus proche de c - 1 ou de c + 1 que de c ; une
rangée venue de c ± 2 ou aberrante (beta et eps proches de 0,5) est classée « nette ».

## 2. Contrôles (DIAGNOSTIC)

| Contrôle | Résultat | Pièce |
|---|---|---|
| ff1-run F-r3 sans variable, rustiné contre la sortie stockée de l'étude de pureté | 13 fichiers identiques à l'octet dont `verdict.json`, `observations.csv`, `states.csv`, `gmi.csv` ; seuls diffèrent durées et fils | `sorties/controle_identite.txt` |
| ff1-run GC-E5p sans variable, rustiné contre une ré-exécution du binaire de l'étude (même jour) | idem | idem |
| fast-decode GC-E5p sans variable | `codes.csv`, `types.csv`, `progression.csv` identiques à l'octet (= MESURE, `a80522c3…`, `bb48ead5…`, `fde75a01…`) | idem |
| Passivité, ff1-run GC-E1 à 0,95 AVEC les deux variables | mêmes sorties que sans variable (durées seules différentes) | `sorties/controle_passivite.txt` |
| Passivité sur le décodage, les 18 rejeux de décompte (variables posées, tous seuils) | `fast_decode` « identical » sur tous les états comparés (GC-E3 1 161 / 1 161, GA-E3 1 081 / 1 081, etc.) contre les rapports de l'étude de pureté au même seuil | `sorties/correction/fast_decode_identique.csv` |
| Observations omises (grille différente) | 0 : les couples (image, état) du vidage sont exactement ceux de `observations.csv`, 18 rejeux | `sorties/correction/observations_omises.csv` |
| `r_prise.sh` (GC-E1 traitée en nouvelle prise, 0,95) | contenu décompressé des deux vidages (`zcat`, ordre d'écriture, SHA-256 tronqué à 16 caractères) identique au lot ; `codes.csv` = MESURE ; `decompte.csv` identique | `sorties/controle_r_prise.txt` |

`front_issues.csv` : aucune rangée de règle rejetée pour `ecart`, `etrangere`, `sans_regle`,
`sans_reference` ; à 0,70, 16 (GC-E3) et 280 (GC-E1) seulement non admises : pas de filtrage en amont.

## 3. Décompte par bande de pureté (DIAGNOSTIC, `sorties/resume/decompte.csv`)

Part des rangées admises classées **mêlées** par la règle figée (x >= 0,10, z >= 4) puis, en
sensibilité postérieure au figeage, part à **x >= 0,05** (sans condition z ; classes déjà dans
`decompte.csv`). Bande >= 0,95 lue au rejeu 0,95, autres bandes au rejeu 0,70. **Mal attribuées :
0** sur GC-E1, GC-E3, GA-E3 et F-r3, sauf 2 rangées de GC-E3 `c2:2` (rejeu 0,80, bande 0,80-0,90).

| Prise, type (erreur dure) | >= 0,95 | 0,90-0,95 | 0,80-0,90 | 0,70-0,80 |
|---|---|---|---|---|
| GC-E1 `c2:2` (0,06 à 0,14) | 0,32 % ; 5,8 % (78 499) | 13,1 % ; 51,8 % (3 651) | 52,1 % ; 82,4 % (9 415) | 72,0 % ; 99,0 % (3 592) |
| GC-E1 `c2:3` | 0 ; 0,16 % (76 319) | 0 ; 0 (359) | 0 ; 0 (73) | 0 ; 0 (39) |
| GC-E3 `c2:2` (0,19 à 0,25) | 1,32 % ; 7,7 % (231 000) | 17,0 % ; 58,0 % (7 587) | 51,4 % ; 91,7 % (6 729) | 88,5 % ; 94,3 % (261) |
| GC-E3 `c2:3` | 0,03 % ; 6,1 % (376 887) | 0,76 % ; 29,6 % (19 867) | 6,3 % ; 58,6 % (11 988) | 0 ; 7,1 % (28) |
| GA-E3 `c2:3` (0,18) | 0,005 % ; 3,3 % (639 215) | 0,06 % ; 14,7 % (19 798) | 1,6 % ; 51,5 % (45 909) | 51,9 % ; 96,6 % (78 405) |
| GA-E3 `c2:0` | 0,004 % ; 3,0 % (377 708) | 0,04 % ; 16,5 % (13 898) | 2,4 % ; 55,8 % (31 462) | 54,1 % ; 97,2 % (49 852) |
| F-r3 `c2:3` (0,04 à 0,07) | 0,001 % ; 0,13 % (607 632) | 0 ; 7,4 % (32 228) | 1,2 % ; 57,0 % (76 687) | 33,8 % ; 96,5 % (28 225) |
| GC-E5 `c8:0` (0,04 ; 0,058 en 0,70-0,80) | 0,003 % ; 6,4 % (33 049) | 0 ; 5,6 % (37 160) | 0,004 % ; 5,4 % (22 864) | 1,6 % ; 18,8 % (2 378) |
| GC-E5p `c8:0` (0,03) | 0 ; 3,9 % (82 941) | 0 ; 4,3 % (11 070) | 0 ; 4,6 % (1 186) | 1,2 % ; 10,0 % (6 072) |

Lecture (DIAGNOSTIC). La part de rangées dont les décisions dures sont tirées vers un voisin croît
quand la pureté baisse, à l'un comme à l'autre seuil de x ; les NIVEAUX dépendent fortement du
seuil : à x >= 0,05, plus de la moitié des rangées 0,80-0,90 des types de 2 px de près est faiblement
mêlée (51 à 92 %, GA-E3 et F-r3 compris ; sauf GC-E1 `c2:3`, 0 sur 73 ; sur F-r3, environ 4,8 écarts-
types). Ces rangées sont mêlées, pas plus proches d'un voisin. Voisin en cause : c - 1 sur GC-E1,
F-r3 et GC-E3 `c2:2` (surtout un `c8:0` précédent), c + 1 sur GA-E3 à 0,70 (`voisin_en_cause.csv`).
Rangées d'un autre état que c et c ± 1 (postérieur au figeage, `sorties/correction/etrangeres.csv` :
nettes à erreur dure >= 0,35) : 0 sur GC-E1 et sur GC-E3 `c2:2` ; rangées nouvelles de GA-E3 : 64,
73 et 81 à 0,90, 0,80 et 0,70 (`c2:3` et `c2:0`, dont 36, 38 et 24 à beta et eps >= 0,35) ; à 0,95 :
GA-E3 284, GC-E3 `c2:3` 16, GC-E5 `c8:0` 61. **Aucune rangée à erreur dure >= 0,35 dans un état en
baisse** (`etrangeres_etats_en_baisse.txt`).

**GC-E5 et GC-E5p, `c8:0` : conclusion bornée.** Au niveau des décisions dures, les rangées
récupérées sont nettes à 98 % et plus. Mais leurs deux voisins sont à cellules plus fines, lus par la
sonde : détection la plus faible. En 0,70-0,80, GC-E5 a une erreur dure de 0,058 contre 0,042 et 18,8 %
de rangées à x >= 0,05 contre 5 à 6 % (GC-E5p : 10 % contre 4 %) : un mélange faible y est présent
(2 378 rangées sur 62 402 récupérées). La « lecture de règle dégradée » vient de l'étude de pureté.

## 4. Croisement avec les états en baisse (DIAGNOSTIC, CALCUL)

`sorties/resume/croisement.csv`, `etats_en_baisse_detail.csv` (mêmes états en baisse que l'étude de
pureté) ; état par état, postérieur au figeage : `sorties/correction/etats_en_baisse_communes.csv`.
« Communes » : même image, rangée et état aux deux seuils ; on compare le NOMBRE d'erreurs dures par
rangée, pas les décisions cellule par cellule ni les valeurs souples.

| Prise, type, seuil | États en baisse (blocs) | Rangées nouvelles (< 0,95) ; mêlées ; mal attribuées | Rangées communes dont le nombre d'erreurs dures change ; erreur dure 0,95 → seuil |
|---|---|---|---|
| GC-E3 `c2:2`, 0,90 | 13 (34) | 87, toutes dans un état (59 → 45 blocs) ; 5 ; 0 | 107 / 11 045, toutes dans ce même état ; 0,19324 → 0,19321 |
| GC-E3 `c2:2`, 0,80 | 6 (10) | 3 (3 états) ; 0 ; 0 | 0 / 4 793 |
| GC-E3 `c2:2`, 0,70 | 4 (8) | 1 ; 0 ; 0 | 0 / 3 196 |
| GA-E3 `c2:3`, 0,90 | 7 (16) | 322 (1 à 82 par état ; erreur dure 0,220 contre 0,178) ; 1 ; 0 | 390 / 8 640 ; 0,17841 → 0,17832 |
| GA-E3 `c2:3`, 0,80 | 2 (6) | 267 (266 dans un état, 3 → 1 bloc) ; 2 ; 0 | 100 / 2 544 ; 0,17895 → 0,17880 |
| GA-E3 `c2:3`, 0,70 | 1 (4) | 1 ; 0 ; 0 | 0 / 1 599 |

État par état (postérieur au figeage). GC-E3 à 0,90 : les 12 états sans rangée nouvelle (20 des 34
blocs) ont chacun 799 rangées communes, aucune changée ; l'état 337258229 reçoit 87 rangées nouvelles
et 107 communes changées (526 erreurs de moins). GA-E3 à 0,90 : les 4 états qui perdent 9 des 16
blocs (3909473270, 278, 340, 500) reçoivent 75 à 82 rangées nouvelles ET ont 89 à 107 communes
changées (109 à 496 erreurs de moins par état) ; les 3 autres (7 blocs) : 1 ou 2 rangées nouvelles,
aucune commune changée. À 0,80, 3909473340 : 266 nouvelles, 100 communes changées (503 de moins).
Fait notable : sur GA-E3, plus de rangées et des communes meilleures donnent MOINS de blocs.

Indicateur « fenêtre de l'égaliseur » (`complement/fenetre_egaliseur.csv`, rangées nouvelles mêlées
des 8 états précédents de même cellule) : GC-E3 `c2:2` à 0,80 : 40,5 (en baisse) contre 85,5 et 78,3 ;
à 0,90 : 14,5 contre 21,5 et 20,1 ; GA-E3 `c2:3` à 0,70 : 0 contre 448 et 631. FAIBLE : la fenêtre du
produit compte 8 états dont le courant ; l'égaliseur n'apprend que sur pilotes et bourrage connu ;
étalonnage non modélisé ; ordre des compteurs, non de décodage ; x >= 0,10 seul ; 13, 6, 4 et 1 états.

## 5. Réponse à la question

**Sur les rangées DES états en baisse (CALCUL sur DIAGNOSTIC) :** ni rangée mal attribuée, ni
rangée d'un autre état, ni excès de rangées mêlées (5, puis 1 et 2 mêlées sur 87, 322 et 267
rangées nouvelles, un seul état chaque fois). Sur GC-E3, aucune rangée commune changée et au plus une
rangée nouvelle, nette, dans 12 états sur 13 à 0,90 et dans tous à 0,80 et 0,70 : pour ces états, la
perte se forme en aval du front ou par les autres états. Sur GA-E3 à 0,90, la sortie du front a changé
dans les 4 états qui perdent 9 blocs sur 16 (rangées en plus, communes meilleures) et ils décodent
pourtant moins : étalonnage, échelle des LLR ou aléa d'un décodage à la limite (HYPOTHÈSE ; ces types
sont à 31 à 36 % et 64 à 87 % de blocs perdus).

**Sur la cause : non établie.** Un effet indirect des rangées nouvelles, souvent mêlées, d'AUTRES
états sur les fenêtres d'égaliseur et d'étalonnage (8 états) n'est pas exclu (indicateur faible,
§ 4). La contamination des valeurs souples, qui départage seuil dur et pondération souple
(REC-G-22), n'est PAS mesurée par cet instrument. Il manque un rejeu état par état des valeurs
égalisées et des LLR aux deux seuils, sur les états en baisse de GC-E3 et les 4 états de GA-E3.

## 6. Limites

- Une prise par mode, téléphone tenu à la main, aucune répétition ; rien sous 0,70 ni sur les
  rangées effacées ; décisions dures seulement ; niveaux sensibles au seuil de x ; pureté à 4
  décimales ; voisin plus fin lu par bit majoritaire ; à x >= 0,05 sans z, bruit non séparé (`c8:0`).
- Classement d'une même rangée dépendant du rejeu (recalage et égaliseur du front) : GC-E1 `c2:2`,
  bande >= 0,95, mêmes rangées : 252 mêlées au rejeu 0,95, 56 aux rejeux 0,80 et 0,70 ; F-r3,
  0,80-0,90 : 2,9 % puis 1,2 %. Le § 3 mêle deux rejeux ; dans un même rejeu le contraste est plus
  fort (GC-E1 : 0,07 % contre 13 %).
- GC-E5, GC-E5p, types de 2 px et `c4:3` (erreur dure 0,28 à 0,43, perdus) : peu interprétables.
  GC-E5 à 0,95 : code 6 (14 états incohérents sur 1 055 ; leurs 61 rangées restent dans les
  vidages). GC-E3, GA-E3 : code 4 (coset), sans charge fausse ni bloc réel en désaccord.

## 7. NOT RUN

- GC-E5, GC-E5p à 0,80 (retirés pour le coût, lanceur remplacé, journal) ; 0,90 et 0,85 hors GC-E3
  et GA-E3 ; sous 0,70 ; phase de l'image ; autres prises ; valeurs souples par rangée ; valeurs
  égalisées et LLR état par état ; effet d'ordre ; classe « étrangère » dans la règle ; autres x.
- Coût : contrôles 17,5 min, décomptes 74 min (18 rejeux), résumés 6 min, après relecture 2 min.

## 8. Mode d'emploi pour une nouvelle prise (commande unique)

```
TRAVAIL=<travail> <travail>/rangees/scripts/r_prise.sh <nom> <dossier de capture> <fichier émis> <tx_log.jsonl> ref 0.80 0.70
```

Binaires construits par `scripts/r_build.sh`. Par seuil : `fast-decode --neighbor-eq`, puis
`ff1-run --neighbor-eq --codes affiche` avec les deux vidages ; enfin `r_resume.py`. Sorties dans
`<travail>/rangees/prises/<nom>/` (`resume/` et `journal.txt`) ; `OPTIONS=--experimental-codes` au
besoin. Environ 3 min par seuil (GC-E1), 15 min pour 1 700 images. Compléments : `r_complement.py`,
`r_correction.py` (états en baisse état par état, rangées étrangères, contrôles).

## 9. Ce que l'instrument permet et ne permet pas pour la prochaine séance

- Permet, sur toute nouvelle prise et en une commande : la part de rangées dont les décisions dures
  sont tirées vers c ± 1, par bande de pureté et par type ; les rangées plus proches d'un voisin ;
  le croisement état par état avec les pertes locales ; le vidage du front par rangée de règle.
- Ne permet pas : mesurer un mélange qui ne bascule aucune décision (types robustes, `c8:0`), donc
  la contamination des valeurs souples que voient l'étalonnage et le LDPC ; distinguer finement un
  mélange avec un voisin à cellules plus fines ; reconnaître une rangée venue de c ± 2.
- À lui ajouter (NOT RUN) : un vidage par rangée des valeurs égalisées et des LLR (moyenne de |LLR|,
  écart à la vérité régénérée, contre c et c ± 1) ; une classe « étrangère » ; la fenêtre réelle de
  l'égaliseur et de l'étalonnage (8 états dont le courant, ordre de décodage).

## 10. Pièces et corrections

Pièces : `rustine.patch`, `scripts/` (chemins par `TRAVAIL`, `DONNEES`, `FICHIERS`, `CHAINE`),
`sorties/` (contrôles, `resume/`, `complement/`, `correction/`), `SHA256SUMS.txt` ; sur la machine de
calcul (`<travail>/rangees/`, 1,4 Go) : vidages, rejeux, sources et binaires rustinés. Corrections
après relecture adverse : I1, I2 → § 4, § 5 ; I3 → § 1, § 3 ; I4, I5, B3 → § 1, § 3, § 5, § 9 ;
mineurs → § 2 (fast_decode, observations omises, `r_prise`, `front_issues`), § 4 à § 7, § 1.
