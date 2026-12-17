# FF1, séance B (2026-12-04) : premiers transferts de fichier filmés

Date : 2026-12-04. Cadre : ADR 0012 (profil rapide FF1), procédure
`research/reports/FF1_seanceB_procedure.md`, diagnostic `research/reports/FF1_diagnostic_reference.md`.
Pièces : `research/reports/data/ff1_seanceB/` (README, `SHA256SUMS`). Chaque chiffre de ce rapport
vient d'une pièce citée (chemin relatif à ce dossier de pièces) ou d'un calcul écrit à côté.

Étiquettes : **MESURE** (transfert physique décodé hors ligne : l'écran du PC émet, le téléphone
filme, le PC décode ensuite le brut rapatrié) ; **REJEU** (diagnostic en coset référencé sur les
mêmes images : mesure du canal et « qu'aurait donné chaque code », pas un transfert) ;
**CALCUL** (débits NET de `net_rates.py`, conversions, extrapolations écrites) ; **CONTRÔLE**
(relevés du banc) ; **TEST** (durées de calcul sur ce PC, charge non contrôlée) ; **NOT RUN**
(non fait).

## 1. Résumé

1. Quatre rafales filmées, quatre transferts réussis : fichier reconstruit, SHA-256 relu identique
   au manifeste et à l'empreinte attendue (MESURE, `F-rN/decode/rapport/summary.txt`).
2. Le canal est strictement unidirectionnel (écran → caméra) ; le décodage est fait HORS LIGNE sur
   le PC par `vorqalux fast-decode`, pas en temps réel sur le téléphone (NOT RUN).
3. Au réglage décidé de la procédure (code 3, rendement 2/3, tenue 8), F-r2 transfère 30 Mio à
   **1 303,5 Kio/s utiles (1,273 Mio/s)**, sans aucun bloc perdu : critère de réussite de la
   séance atteint (rafale 2 : code 0) ; objectif 1 Mio/s démontré sur un transfert au sens de la
   procédure §3 (PASS et ≥ 1 024 Kio/s), mesure ponctuelle sans statistique.
4. À la tenue 6 (20 états/s, réglage EXPÉRIMENTAL, publié à part du critère), le même code donne
   **1 745,4 Kio/s (1,705 Mio/s)** sans perte (F-r3), à un cadrage pourtant jugé « trop loin »
   (0,964).
5. La variante hors plan F-r4 (code 5 EXPÉRIMENTAL, 4/5, tenue 6) donne **1 990,5 Kio/s
   (1,944 Mio/s)** avec 4,15 % de blocs perdus rattrapés par RaptorQ : réglage sans marge.
6. Trois transferts complets de 30 Mio dépassent donc 1 024 Kio/s utiles ; chacun est une rafale
   unique de 15 à 24 s de temps capteur : aucune répétition, aucune durée longue.
7. Le diagnostic référencé (REJEU) est cohérent sur les quatre rafales et identique au produit
   bloc à bloc ; il place l'erreur dure entre 2,95 % (cadrage 1,030) et 5,84 % (cadrage 0,946).
8. Le bord gauche de l'écran porte 9 à 13 % d'erreurs dures sur toutes les rafales (26 à 47 % des
   erreurs pour 12,5 % des cellules) ; cause non établie.
9. Le rejeu (REJEU, jamais vérifié pour un code non affiché) prédit 0,015 % de pertes au code 4
   (3/4) à tenue 6 au cadrage 1,031 ; extrapolation ≈ 1 953 Kio/s utiles (CALCUL, §9) ; ce
   réglage n'a pas été filmé (NOT RUN).
10. Session Windows ouverte, le décodage hors ligne d'une rafale de 932 images prend 44,5 à
    92,1 s sur ce PC (TEST), et non 9 à 12 min comme estimé au lot L6 (session vraisemblablement
    verrouillée).

| Rafale | Réglage | Cadrage | Images (perdues) | États décodés (jamais décodés) | Blocs décodés / affichés | Pertes | Itérations LDPC moyennes | Temps capteur | Débit UTILE (Kio/s) | (Mio/s) | SHA-256 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| F-r1 | code 1 (1/2), tenue 8, `f24m.bin` 24 Mio | 0,946 | 932 (0) | 466 (0) | 30 756 / 30 756 | 0 % | 3,13 | 25,134 s | 977,8 | 0,955 | identique |
| F-r2 | code 3 (2/3), tenue 8, `f30m.bin` 30 Mio | 1,030 | 932 (0) | 466 (0) | 27 494 / 27 494 | 0 % | 2,42 | 23,567 s | 1 303,5 | 1,273 | identique |
| F-r3 | code 3 (2/3), tenue 6 EXPÉRIMENTALE, `f30m.bin` | 0,964 | 932 (0) | 621 (0) | 36 639 / 36 639 | 0 % | 3,36 | 17,600 s | 1 745,4 | 1,705 | identique |
| F-r4 | code 5 EXPÉRIMENTAL (4/5), tenue 6, `f30m.bin` (hors plan) | 1,031 | 932 (0) | 621 (0) | 36 309 / 37 881 | 4,150 % | 7,86 | 15,433 s | 1 990,5 | 1,944 | identique |

Sources : `rafales.csv` (construit par `tableau.py` à partir de `F-rN/decode/rapport/summary.json`,
`F-rN/capture/stats.json`, `cadrages/*/cadrage.json`). Statut : MESURE, sauf le cadrage (CONTRÔLE,
mesuré sur la capture de cadrage qui précède la rafale) et la colonne Mio/s (CALCUL : Kio/s ÷
1 024). Les débits annoncés en cours de séance (977,8 ; 1 303,5 ; 1 745,4 ; 1 990,5 Kio/s) sont
retrouvés à l'identique et se recalculent : 24 576 Kio ÷ 25,134 s = 977,8 ; 30 720 Kio ÷ 23,567 s
= 1 303,5 ; 30 720 ÷ 17,600 = 1 745,5 (1 745,4 dans la pièce, temps non arrondi) ; 30 720 ÷ 15,433
= 1 990,5.

## 2. Conditions exactes

**Émetteur (PC).** Écran intégré du portable, 3200 × 2000 pixels physiques, 119,99988 Hz, échelle
Windows 200 %, HDR inactif (contrôlé à chaque rafale : `F-rN/check.txt`) ; GPU Intel UHD Graphics,
Dx12, présentation Fifo (`F-rN/tx_bilan.json`). Avertissement de l'émetteur à chaque rafale :
« Réglage VRR de Windows non défini : fréquence variable non vérifiée ». Commande (relevée dans le
journal des commandes, non copié) : `vorqalux-tx send <fichier> --profile fast --code N --hold H
[--experimental-codes] --loop --duration 46 --display 1 --txlog … --report …` ; carrousel continu,
ε = 0,1, ρ = 0, fenêtre W = 128 (une seule fenêtre : 96 ou 120 chunks), format M = 20, cellule
c = 2 px, 8 fils de rendu (`tx_bilan.json`). Blocs et symboles de données par état : code 1, 66
blocs et 263 symboles ; code 3, 59 et 353 ; code 5, 61 et 426 (`diag/summary.txt`). Session
Windows ouverte (relevé de `STATUS.md` pour le matin ; état non consigné dans les pièces pour
l'après-midi) ; l'émetteur a bien été filmé et décodé aux quatre rafales (procédure §0 : une
session verrouillée n'afficherait pas l'émetteur, hypothèse).

**Récepteur (téléphone).** Samsung SM-S926B (Galaxy S24+), Android 17 (API 37), application de
labo `com.vorqalux.lab` 0.1.0, caméra 0, 3840 × 2160 en luminance seule, 30 i/s, pose 8 ms,
ISO 110, balance des blancs verrouillée, mise au point automatique puis verrouillée, stabilisation
optique et vidéo coupées, réduction de bruit et renforcement coupés, obturateur déroulant 6,541 ms,
932 images par rafale (31,03 s) (`F-rN/capture/meta.json`, `stats.json`). Mise au point
verrouillée à 3,563 / 3,667 / 3,264 / 3,328 dioptries pour F-r1 à F-r4 (`F-rN/check.txt`).
Distance écran–téléphone : 26 à 28 cm selon l'outil de cadrage (ESTIMATION de l'outil, distance
non mesurée ; `cadrages.csv`). Téléphone posé sur son support, cadrage réglé à la main (§8).

**Fichiers émis.** `f24m.bin` (25 165 824 octets, SHA-256
`ba396f0352739937f7e7ec178dedfdabe25fcd9923aa30cfbbcfb4dd6ec2eaeb`) et `f30m.bin` (31 457 280
octets, `8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a`), pseudo-aléatoires
(procédure §0) ; empreintes recalculées le 2026-12-04 par `sha256sum` sur
`D:/dev/VORQALUX/work/ff1/seanceB/`, identiques à celles relues par le récepteur.

**Binaires figés** (`D:/dev/VORQALUX/work/ff1/seanceB/bin/`, hors dépôt ; SHA-256 recalculés par
`sha256sum` pour ce rapport) :

| Binaire | Version | SHA-256 |
|---|---|---|
| `vorqalux-tx.exe` (émetteur) | 0.2.1 | `4f61ccac1178b7815c80c32e1c5fe467e6c9aa9f2d90f8a627ac71321640260c` |
| `vorqalux.exe` (récepteur `fast-decode`) | 0.1.0 | `ddd2286717b26150e9bcc283b63a7a5e6df1938c671182d58d19c1e2f8be096b` |
| `ff1-labreplay.exe` (diagnostic) | 0.1.0 (`Cargo.toml` de la crate ; non relue dans le binaire) | `7de6125e0342b69d80c05ca5ba4e0b58ea58889dea885ecd9951ed07e15ed2e6` |

L'empreinte de l'émetteur est aussi consignée par le labo pour chaque rafale (`run.json`, non
copié) : identique. Provenance : d'après `STATUS.md` (section « SÉANCE B du 2026-12-04, 11 h 47 à
11 h 58 »), `vorqalux-tx.exe` et `vorqalux.exe` ont été compilés à 9 h 49 sur un arbre de travail
dont ces crates correspondent au commit `e3ba121`, committé ensuite à 11 h 39, et
`ff1-labreplay.exe` compilé à 10 h 46 (`STATUS.md`), donc avant ce commit (déduction, non
vérifiée) ; le bilan de l'émetteur porte
`git_commit: null` (le binaire ne connaît pas son commit). Cette correspondance n'a pas été
revérifiée par recompilation.

**Outillage du labo.** `lab-run.sh --step F-rN --ff1 <fichier> --defer-pull` puis `--finish` ;
committé en `084b617` à 12 h 31, après F-r1 et F-r2, qui ont tourné sur l'arbre de travail
d'avant ce commit (`STATUS.md`).

## 3. Définitions des métriques

- **Débit UTILE de fichier** (MESURE) : octets du fichier ÷ temps capteur entre la première image
  UTILE (premier bandeau portant l'étiquette du fichier) et l'image qui complète le dernier chunk
  (horodatages capteur, `seconds_useful_to_complete` de `summary.json`) ; 1 Kio = 1 024 octets,
  1 Mio/s = 1 024 Kio/s. Sur les quatre rafales, la première image utile est la première image du
  jeu : la caméra est arrivée en cours de carrousel, 4,2 à 4,5 s après la première image de
  l'émetteur (`tx_check.json`, `avance_s`), comme un récepteur réel. Ce débit n'inclut ni la
  préparation de l'émetteur, ni le rapatriement, ni le décodage.
- **Symboles neufs en régime établi** (MESURE, `decode.out`) : débit des symboles RaptorQ non
  redondants reçus, hors démarrage.
- **Brut** (CALCUL) : (B·m − 1) × 256 × états/s ÷ 1 024 Kio/s, B blocs et m symboles de 256 octets
  par bloc ; **NET(ε)** = brut ÷ (1 + ε) × 0,998 ; publié par `net_rates.py` seulement si ε couvre
  les pertes mesurées selon la règle D5 (3 σ) ; **borne basse** = NET(10 %) × q_bas ÷ q, q_bas
  borne de Wilson à 95 % par états (états supposés indépendants) (`net_rates.py`, en-tête).
  `decode.out` publie aussi un NET calculé à la cadence mesurée par le récepteur (ε = 10 %).
- **Pertes de blocs** : 1 − blocs décodés ÷ blocs affichés dans les états décodés (aucun état
  jamais décodé ici, les deux définitions de `summary.txt` coïncident).
- **Itérations LDPC moyennes** : itérations totales ÷ blocs du code affiché (`codes.csv`).
- **Erreur dure** (REJEU) : part des cellules de données dont la décision dure (moyenne des
  observations d'un état) diffère du bit affiché régénéré ; **pilotes** : même chose sur les
  cellules pilotes. **Information mutuelle** (REJEU) : estimateur Miller-Madow du labo (2 × 64
  cases sur [−0,5 ; 1,5]), bit par cellule.
- **Cadrage** (CONTRÔLE) : pixels capteur par pixel d'écran mesurés sur la hauteur par
  `lab-run.sh --cadrage` (capture 1920 × 1080, ramenée à 3840 × 2160) ; cible 1,00 à 1,05. Il est
  mesuré sur la capture de cadrage qui précède la rafale, pas sur la rafale elle-même.
- **États prolongés** (CONTRÔLE) : états affichés plus longtemps que la tenue (un rafraîchissement
  manqué) ; critère L5 ≤ 2 %. **Couverture** : l'émetteur affichait du début à la fin de la
  rafale (`tx_check.json`).
- **Coûts de calcul** (TEST) : durées murales sur ce PC, 32 fils, charge non contrôlée (`decode.out` :
  « machine éventuellement chargée »).

## 4. Les rafales en détail

Commun aux quatre rafales (CONTRÔLE, `F-rN/check.txt`, `tx_check.json`) : 932 images
enregistrées sur 932, 0 perdue, cadence capteur 30,000 i/s, pose médiane 8,000 ms, horodatages
strictement croissants, émetteur COUVERT (trou maximal 8,8 à 9,1 ms, marge de fin 10,46 à
10,80 s), émetteur arrêté par sa durée de 46 s, rapatriement vérifié par SHA-256. Décodage :
932 images verrouillées sur 932, aucun état jamais décodé, aucun CRC faux, aucun en-tête rejeté,
une seule époque (`summary.txt`).

| | F-r1 | F-r2 | F-r3 | F-r4 |
|---|---|---|---|---|
| Début de l'enregistrement (horloge du téléphone, `stats.json`) | 11 h 48 min 47 s | 11 h 56 min 53 s | 14 h 32 min 00 s | 15 h 02 min 54 s |
| Première image (horloge du PC, `tx_check.json`, `premiere_image_unix`) | 11 h 48 min 46,9 s | 11 h 56 min 52,5 s | 14 h 31 min 59,9 s | 15 h 02 min 53,4 s |
| États présentés / prolongés / tronqués (toute l'émission) | 690 / 4 / 1 | 690 / 4 / 1 | 920 / 2 / 1 | 919 / 5 / 0 |
| États prolongés pendant la rafale | 2 / 467 (0,43 %) | 2 / 466 (0,43 %) | 0 / 622 | 2 / 622 (0,32 %) |
| Cadence mesurée par l'émetteur pendant la rafale | 14,992 états/s | 14,992 | 20,000 | 19,989 |
| Cadence mesurée par le récepteur | 14,984 | 14,984 | 19,978 | 19,978 |
| Préparation d'un état, p50 / p99 / max (ms) | 3,99 / 6,00 / 52,0 | 3,99 / 6,43 / 40,3 | 4,21 / 6,19 / 46,9 | 4,16 / 5,24 / 48,2 |
| Avance de l'émetteur sur la caméra | 4,396 s | 4,175 s | 4,393 s | 4,508 s |
| Images avec bandeau lu (les deux bandeaux) | 932 (932) | 932 (661) | 932 (621) | 932 (700) |
| Images avec observations | 932 | **661** | 932 | 932 |
| Images par état décodé | 2,00 | 1,42 | 1,50 | 1,50 |
| Thermique du téléphone en fin de rafale ; batterie | NONE ; 32,9 °C | LIGHT ; 38,1 °C | NONE ; 33,1 °C | LIGHT ; 38,8 °C |
| Rapatriement | 395,1 s (18,7 Mio/s) | 362,9 s (20,3 Mio/s) | 362,1 s (20,4 Mio/s) | 413,2 s (17,8 Mio/s) |
| Symboles neufs en régime établi | 986,2 Kio/s | 1 323,7 | 1 765,0 | 2 042,3 |
| NET calculé par le récepteur (ε = 10 %) ; brut | 893,8 ; 985,2 | 1 199,7 ; 1 322,3 | 1 599,6 ; 1 763,1 | 1 930,4 ; 2 127,7 |
| Rapport utile ÷ brut (CALCUL) | 0,993 | 0,986 | 0,990 | 0,936 |

Sources : `tx_bilan.json` (présentations), `tx_check.json` (rafale), `decode.out`,
`decode/rapport/summary.json`, `capture/stats.json`, `check.txt`. Rapport utile ÷ brut :
`useful_kio_s` ÷ `raw_calc_kio_s` de `summary.json`, valeurs non arrondies (non recalculé par
`tableau.py`). Heures en UTC+1 ; l'horloge du PC place la première image 0,8 à 0,9 s avant le
début d'enregistrement relevé par le téléphone.

**F-r1** (réglage R : code 1, rendement 1/2, tenue 8, `f24m.bin`, cadrage 0,946). Filmée une minute
après le premier contrôle de cadrage, dont le verdict était « trop loin » (§8). Transfert complet en
25,134 s de temps capteur, 977,8 Kio/s utiles, 0 bloc perdu sur 30 756, itérations moyennes 3,13
(maximum 9) (MESURE, `F-r1/decode.out`). 96 chunks vérifiés entre 24,93 et 25,13 s : tous les
chunks se complètent en fin de rafale, ce qu'attend une fenêtre unique (`progression.csv`).

**F-r2** (réglage T : code 3, rendement 2/3, tenue 8, `f30m.bin`, cadrage 1,030 ; rafale du
critère de réussite). Transfert complet en 23,567 s, 1 303,5 Kio/s utiles, 0 bloc perdu sur
27 494, itérations moyennes 2,42 (maximum 6) (MESURE, `F-r2/decode.out`). Particularité : 271
images sur 932 (29 %) ont un bandeau bas illisible et n'apportent aucune observation ; chaque état
reste vu par 1,42 image en moyenne et aucun n'est perdu. Cause non analysée (hypothèse non
vérifiée : images à cheval sur une transition d'état en bas de l'image, selon la phase entre
l'obturateur déroulant et l'émetteur). F-r3 a aussi 311 bandeaux BAS illisibles et F-r4 232
bandeaux HAUTS illisibles (tous ses bandeaux bas sont lus : l'hypothèse « en bas de l'image » ne
la concerne pas), mais toutes leurs images gardent des observations (`images.csv`, colonnes
`bandeau_haut` et `bandeau_bas`, recomptées : F-r1 0 / 0, F-r2 0 / 271, F-r3 0 / 311, F-r4
232 / 0 illisibles, haut / bas).

**F-r3** (code 3, rendement 2/3, tenue 6 soit 20 états/s, `f30m.bin`, cadrage 0,964 ; variante 3
du plan, « réglage expérimental » publié à part du critère selon la procédure §3, tenue
EXPÉRIMENTALE selon l'émetteur). Transfert complet en 17,600 s, 1 745,4 Kio/s
utiles, 0 bloc perdu sur 36 639, itérations moyennes 3,36 (maximum 14), 0 état prolongé pendant la
rafale (MESURE, `F-r3/decode.out`, `tx_check.json`). 621 états décodés : la décision 3 de l'ADR
demandait ≥ 500 états à tenue 6 avant adoption, pour le seul code affiché ; une rafale unique,
filmée hors de la cible de cadrage : l'adoption de la tenue 6 n'est pas décidée ici.

**F-r4** (VARIANTE HORS PLAN : code 5 EXPÉRIMENTAL, rendement 4/5, tenue 6, `f30m.bin`, cadrage
1,031). Le plan prévoyait le code 4 à tenue 8 (`run.json` : `plan = ff1:code=4,hold=8,experimental`,
`override = true`) ; l'écart a été décidé pendant la séance et consigné par le labo.
`fast-decode --experimental-codes` : transfert complet en 15,433 s, 1 990,5 Kio/s utiles, 36 309
blocs décodés sur 37 881 (1 572 non convergés, 4,150 %), itérations moyennes 7,86 (maximum 50, la
limite) (MESURE, `F-r4/decode.out`, `codes.csv`). Les pertes dépassent ce que ε = 10 % couvre en un
passage selon la règle D5 (ε_D5 = 10,53 %, `diag/net.csv`) : le carrousel continu a fourni les
symboles manquants, ce qui se lit dans le rapport utile ÷ brut (0,936 contre 0,986 à 0,993 sans
perte). Juste sous 2 Mio/s (2 048 Kio/s), sans marge.

## 5. Diagnostic référencé (REJEU)

`ff1-labreplay ff1-run` régénère, à partir du fichier émis et du journal de l'émetteur
(`tx_log.jsonl`), les bits affichés de chaque état, mesure le canal cellule par cellule sur les
images filmées et rejoue en coset les douze codes du labo. C'est un REJEU, pas un transfert.

**Cohérence.** Verdict « RÉFÉRENCE COHÉRENTE » (code 0) sur les quatre rafales ; 0 état incohérent,
0 observation plus proche d'un état voisin, 0 d'identité douteuse ; produit et rejeu identiques
bloc à bloc (0 écart) ; les états de `etats.csv` de `fast-decode` sont identiques à ceux du rejeu
(466, 466, 621, 621) ; bits affichés à 0,500 de 1 (`diag/summary.txt`, `verdict.json`).

| | F-r1 | F-r2 | F-r3 | F-r4 |
|---|---|---|---|---|
| Cadrage ; tenue | 0,946 ; 8 | 1,030 ; 8 | 0,964 ; 6 | 1,031 ; 6 |
| Erreur dure | 5,835 % | 2,951 % | 4,404 % | 3,583 % |
| Erreur dure des pilotes | 5,698 % | 2,833 % | 4,226 % | 3,445 % |
| Information mutuelle (bit/cellule, moyenne des observations) | 0,8068 | 0,9042 | 0,8620 | 0,8852 |
| Bord gauche (colonne zx = 0), par zone | 10,7 à 16,8 % | 9,8 à 12,7 % | 5,5 à 14,9 % | 6,2 à 14,3 % |
| Bord gauche, ensemble de la colonne ; part des erreurs | 13,31 % ; 28,5 % | 11,01 % ; 46,6 % | 9,24 % ; 26,2 % | 10,73 % ; 37,4 % |
| Reste de l'écran (sans la colonne de gauche) | 4,77 % | 1,80 % | 3,71 % | 2,56 % |
| Centre (zx 3 et 4, zy 2 et 3) | 0,20 à 0,79 % | 0,01 à 0,05 % | 0,27 à 0,95 % | 0,10 à 0,34 % |
| Zones zx = 6, zy = 2 et 3 (droite, mi-hauteur) | 4,3 à 5,0 % | 1,7 à 1,8 % | **13,1 à 17,1 %** | 3,3 à 3,9 % |

Sources : `verdict.json`, `diag/summary.txt` (carte par zones 8 × 5 en ‰), `diag/zones.csv` ;
lignes « bord gauche », « reste », « centre » et « zx = 6 » : CALCUL de `tableau.py` sur
`zones.csv` (la colonne de gauche porte 12,5 % des cellules).

**Pertes de blocs par code au rejeu** (% des blocs affichés ; `diag/net.csv`, colonne `p_pct`).
Le code affiché de chaque rafale est en gras ; les autres sont des prédictions du rejeu sur les
mêmes images.

| Code (rendement) | F-r1 (0,946 ; t8) | F-r2 (1,030 ; t8) | F-r3 (0,964 ; t6) | F-r4 (1,031 ; t6) |
|---|---|---|---|---|
| 0 (1/3) | 0 | 0 | 0 | 0 |
| 1 (1/2) | **0** | 0 | 0 | 0 |
| 2 (4/7) | 0,004 (1 / 27 960) | 0 | 0,003 (1 / 37 260) | 0 |
| 3 (2/3) | 0 | **0** | **0** | 0 |
| 4 (3/4) | 3,785 (1 164 / 30 756) | 0 | 0,627 (257 / 40 986) | 0,015 (6 / 40 986) |
| 5 (4/5) | 96,524 | 0 | 7,450 | **4,150** |
| 6 (5/6) | 100 | 0,004 (1 / 25 630) | 16,712 | 9,328 |

Le rejeu du code affiché reproduit exactement le produit (F-r4 : 4,14984 % au rejeu, 4,1498 % au
décodage). Les « mots faux » du rejeu (bloc convergé vers un autre mot de code) n'apparaissent, parmi les
codes FF1, qu'au code 6 (0, 1, 7 et 1 sur F-r1, F-r2, F-r3, F-r4), et une fois au code de labo
LDPC(16128, 13440) sur F-r2 et sur F-r3 (`diag/summary.txt`) ; dans le produit, le CRC des blocs
les écarte.

**Débits NET (CALCUL sur REJEU, `net_rates.py`, ε = 10 % [borne basse]), Kio/s** :

| Code (rendement) | F-r1 (14,992 états/s) | F-r2 (14,992) | F-r3 (20,000) | F-r4 (19,989) |
|---|---|---|---|---|
| 1 (1/2) | **894,3 [887,0]** | 894,3 [887,0] | 1 193,1 [1 185,7] | 1 192,4 [1 185,1] |
| 3 (2/3) | 1 200,4 [1 190,5] | **1 200,4 [1 190,5]** | **1 601,3 [1 591,5]** | 1 600,5 [1 590,6] |
| 4 (3/4) | 1 343,2 [1 313,2 ; ε = 10 % ne couvre pas la borne] | 1 343,2 [1 332,2] | 1 791,9 [1 774,0] | 1 790,9 [1 779,6] |
| 5 (4/5) | non couvert | 1 448,6 [1 436,7] | non couvert (ε_D5 15,98 %) | **non couvert (ε_D5 10,53 %)** |
| 6 (5/6) | non couvert | 1 492,8 [1 480,5] | non couvert (ε_D5 34,89 %) | non couvert (ε_D5 20,86 %) |

Lecture : le NET ε = 10 % est une réserve de conception (une fenêtre, pertes indépendantes, 3 σ),
pas un débit observé ; pour le code affiché de F-r1 à F-r3, le débit UTILE mesuré (§1) le
dépasse de 8,6 à 9,3 % (977,8 ÷ 894,3 ; 1 303,5 ÷ 1 200,4 ; 1 745,4 ÷ 1 601,3) parce que le
transfert réel n'a consommé qu'une petite part de la réserve. Le NET est publié pour comparer les
codes sur une même rafale ; `diag/net.csv` donne aussi ε = 6,8 %, 5 % et ε_D5.

Tableaux recalculés à l'identique (octet pour octet) par `net_rates.py table` à partir des pièces
copiées (§10). Limite de validation : le rejeu en coset n'a été confronté à un transfert filmé que
pour le code affiché ; aucune de ses prédictions pour un AUTRE code n'a encore été vérifiée en
filmant ce code dans les mêmes conditions (F-r3 prédisait 7,45 % de pertes au code 5 à 0,964 ;
F-r4 en a mesuré 4,15 % à 1,031 : conditions différentes, ce n'est pas une vérification).

## 6. Enseignements

**Cadrage (0,946 → 1,030, tenue 8 : F-r1 contre F-r2).** L'erreur dure passe de 5,84 % à 2,95 %,
l'information mutuelle de 0,807 à 0,904 bit/cellule, et la prédiction du rejeu au code 4 de
3,79 % à 0 % de pertes (REJEU). Le code 3 ne perd rien dans les deux cas. Réserves : une rafale
de chaque, téléphone déplacé entre les deux (deux contrôles de cadrage), mise au point différente
(3,563 et 3,667 dioptries), codes affichés différents (1 et 3, sans effet attendu sur la mesure du
canal : bits équilibrés à 0,500 dans les deux cas). F-r3, à 0,964, se place entre les deux (4,40 %).
Les trois points vont dans le même sens que la cible de l'outil (1,00 à 1,05) ; ils ne mesurent
pas une loi.

**Tenue 6 contre tenue 8 au même cadrage (F-r4 à 1,031 contre F-r2 à 1,030).** L'erreur dure
passe de 2,95 % à 3,58 % et l'information mutuelle de 0,904 à 0,885 ; au rejeu, le code 4 passe
de 0 à 0,015 % de pertes, le code 5 de 0 à 4,15 %, le code 6 de 0,004 % à 9,33 % (REJEU). Le sens
est celui attendu nominalement (à tenue 6, un état dure 50 ms contre 66,7 ms, soit 1,5 image par
état contre 2, et davantage d'images sont à cheval sur une transition, hypothèse). Mais
l'argument du nombre d'images par état ne vaut pas pour cette paire : F-r2 n'a moyenné que 1,42
image par état décodé (271 images sans observation, §4), moins que F-r4 (1,50), et elle a pourtant
moins d'erreurs dures ; l'écart ne s'explique pas par le seul nombre d'observations. Surtout,
**une seule rafale de chaque, à trois heures d'écart** (filmées à 11 h 56 et 15 h 02), téléphone
retiré puis reposé entre les deux, mise au point 3,667 contre 3,328 dioptries,
batterie à 38 °C les deux fois : l'écart de 0,63 point d'erreur dure ne peut pas être attribué à la
tenue seule, faute de dispersion connue entre rafales identiques.

**Bord gauche de l'écran.** Sur les quatre rafales, la colonne de gauche (un huitième de la
largeur) est à 9,2 à 13,3 % d'erreur dure contre 1,8 à 4,8 % pour le reste de l'écran, et porte
26 à 47 % de toutes les erreurs ; la colonne suivante est aussi au-dessus du centre (`diag/summary.txt`,
carte par zones). Il est présent aux quatre cadrages et aux deux tenues ; on ne sait pas s'il
suit l'écran ou le capteur. Cause non établie ; hypothèses non testées : angle de visée
(téléphone non centré), mise au point ou courbure de champ, vignetage de l'objectif ou de
l'écran, obturateur déroulant (sens de lecture du capteur par rapport à l'écran non vérifié).

**Tache à droite sur F-r3.** Les zones zx = 6, zy = 2 et 3 (droite, mi-hauteur) montent à 13,1 et
17,1 % sur F-r3, contre 1,7 à 5,0 % sur les autres rafales. Cause non établie
(reflet, angle du téléphone reposé à 14 h 30 : hypothèses non vérifiées ; aucune image n'a été
examinée pour ce rapport).

**Coût du décodage hors ligne** (TEST, ce PC, 32 fils, durées murales, charge non contrôlée ;
`decode.out`, `summary.json`) :

| Étape (moyenne) | F-r1 | F-r2 | F-r3 | F-r4 |
|---|---|---|---|---|
| Front, ms par image | 31,7 (p95 34,2) | 33,5 (p95 46,0) | 35,2 (p95 43,9) | 54,6 (p95 64,2) |
| dont marqueurs | 18,33 | 22,74 | 22,14 | 39,04 |
| dont bandeaux, règles, recalage | 0,07 ; 2,35 ; 3,17 | 0,08 ; 2,58 ; 2,35 | 0,09 ; 2,66 ; 2,89 | 0,16 ; 3,26 ; 3,37 |
| dont échantillonnage, égalisation | 3,41 ; 4,34 | 2,56 ; 3,23 | 3,31 ; 4,10 | 3,80 ; 4,99 |
| Traitement complet (« push »), ms par image | 45,0 | 47,8 | 56,2 | 93,4 |
| LDPC, ms par état (p95) | 4,7 (6,4) | 5,3 (8,4) | 8,4 (11,5) | 18,7 (69,7) |
| Étalonnage + π⁻¹, ms par état | 12,7 | 14,2 | 14,1 | 23,8 |
| Ingestion, ms par état | 2,48 | 2,97 | 2,28 | 3,29 |
| Lecture du brut, ms par image | 1,4 | 1,4 | 1,6 | 3,1 |
| Images traitées par seconde ; durée totale | 20,94 ; 44,5 s | 19,66 ; 47,4 s | 16,78 ; 55,5 s | 10,12 ; 92,1 s |
| Pic résident du processus | 90,5 Mio | 86,6 Mio | 82,9 Mio | 83,2 Mio |
| Diagnostic `ff1-run` : durée totale | 159,8 s | 143,0 s | 177,9 s | 247,1 s |

Le décodage hors ligne va à 10 à 21 images par seconde : **même sur ce PC à 32 fils, il est plus
lent que les 30 i/s du capteur**. La détection des marqueurs reste l'étape la plus chère du front
(18 à 39 ms par image), mais 7 à 17 fois moins que les 287 à 312 ms du lot L6 (session
vraisemblablement verrouillée ; voir l'ADR 0012, « Précisions de la séance B »). F-r4 est plus
lent que F-r1 à F-r3 sur toutes les étapes, dans des rapports différents (CALCUL sur
`summary.json`, `timing`, F-r4 ÷ F-r1 à F-r3) : 2,2 à 4,0 fois sur le LDPC (7,86 itérations en
moyenne, plafond de 50 atteint) ; 1,7 à 2,2 fois sur les marqueurs, la lecture du brut,
l'étalonnage et le traitement complet ; 1,1 à 1,5 fois sur les règles, le recalage,
l'échantillonnage, l'égalisation et l'ingestion. La lecture du brut et les marqueurs ne dépendent
pas du code, ce qui suggère une machine plus chargée pendant ce décodage (non relevé).

**Échelle vue par le récepteur.** La médiane de la colonne `echelle` de `images.csv` vaut 0,970,
1,041, 0,973 et 1,020 pour F-r1 à F-r4 (CALCUL sur les pièces), contre 0,946, 1,030, 0,964 et
1,031 au cadrage : grandeurs différentes (définition du récepteur non comparée à celle de l'outil
de cadrage) ; l'ordre F-r2 / F-r4 s'inverse. Le cadrage cité dans ce rapport est celui de l'outil.

## 7. Limites et NOT RUN

Ce que la séance **démontre** : sur ce banc (cet écran, ce téléphone, ces réglages, cette
distance), un fichier de 30 Mio a été transféré en entier, SHA-256 identique, à plus de 1 024
Kio/s utiles, **trois fois** (F-r2 à 1 303,5, F-r3 à 1 745,4, F-r4 à 1 990,5 Kio/s), par un canal
strictement unidirectionnel, et un fichier de 24 Mio une fois à 977,8 Kio/s au réglage R. Le
critère de la procédure (rafale 2 : PASS et ≥ 1 024 Kio/s) est atteint.

Ce qu'elle **ne démontre pas** :

- **Pas de statistique** : une seule rafale par réglage, quatre réglages différents ; aucune
  dispersion entre rafales identiques n'est connue. Les comparaisons du §6 sont des constats, pas
  des effets établis.
- **Pas de « 1 Mio/s soutenu »** : chaque transfert dure 15 à 25 s de temps capteur (rafales de
  31 s) ; fichiers de 24 et 30 Mio seulement, en une seule fenêtre RaptorQ (96 et 120 chunks,
  W = 128) ; aucun fichier > 30 Mio, aucune émission de plusieurs minutes, aucune multi-fenêtre
  filmée, aucune chauffe longue du téléphone (thermique LIGHT en fin de F-r2 et F-r4 déjà).
- **Décodage hors ligne seulement** : le brut est rapatrié (6 à 7 min par rafale) puis décodé sur
  le PC, plus lentement que le temps réel même sur 32 fils. **Décodage temps réel sur le
  téléphone : NOT RUN** (lot L8, hors de ce rapport).
- **F-r4 est expérimental et sans marge** : code 5 hors du jeu de codes du produit (admis par
  `--experimental-codes`), 4,15 % de blocs perdus, au-delà du seuil couvert par ε = 10 % en un
  passage selon D5 ; 1 990,5 Kio/s, sous 2 Mio/s (2 048 Kio/s). À ne pas présenter comme un
  réglage du produit.
- **Code 4 (3/4) à tenue 6 : NOT RUN** (prédit seulement par le rejeu, §9) ; code 4 à tenue 8,
  prévu au plan pour F-r4 : NOT RUN.
- **Cadrages réglés à la main** : deux rafales sur quatre (F-r1 à 0,946, F-r3 à 0,964) ont été
  filmées hors de la cible 1,00 à 1,05 que l'outil exige ; la distance n'est pas mesurée.
- **Un seul appareil, un seul écran** : aucun autre téléphone, aucun autre écran, aucune autre
  lumière ambiante. Écran : VRR de Windows non vérifié.
- Le rejeu en coset n'a pas été vérifié, sur un vrai canal, pour un code autre que le code affiché
  (§5).

## 8. Incidents de séance

Chronologie : `chronologie.csv` (extrait expurgé des journaux du labo, contrôles de cadrage,
copies).

- **F-r1 filmée à un cadrage « trop loin ».** Premier contrôle à 11 h 47 : 0,946, verdict « trop
  loin » (consigne : rapprocher d'environ 2 cm) ; F-r1 a été lancée à 11 h 48 sans le corriger,
  contrairement à la procédure §1 (répéter jusqu'à « bon »). Les deux contrôles suivants ont
  corrigé le cadrage pour F-r2 : 1,069 (« trop près ») puis 1,030 (« bon »).
- **Rapatriement de F-r2 interrompu.** L'utilisateur a dû partir avec le téléphone à 11 h 58
  (`STATUS.md`) ; le journal du labo consigne `pull_failed` à 11 h 58 min 42 s (« code 1 » : code
  de retour de `pull-capture.sh`) ; `STATUS.md` rapporte le code de sortie 20 de `lab-run.sh`
  (« téléphone pas prêt », donné quand le téléphone est débranché pendant le rapatriement), ce qui
  est cohérent ; la quantité déjà transférée (« 0,8 Go » selon `STATUS.md`) n'est consignée dans
  aucune pièce. Rien n'a été supprimé ; le jeu est resté sur le téléphone, débranché, jusqu'à la
  reprise à 14 h 20 ; il a été rapatrié à 14 h 26 min 41 s (362,9 s, tailles et SHA-256 vérifiés), puis décodé : PASS.
- **Suppression différée sur le téléphone (F-r2).** Après le rapatriement, la suppression du jeu
  est restée en attente (`phone_delete_pending`, détail vide, 14 h 26 min 44 s), ce qui
  correspond au code de sortie 22 de `lab-run.sh` (« suppression sur le téléphone non faite (jeu
  local vérifié) ») rapporté par l'orchestrateur ; ce code n'apparaît dans aucune pièce copiée.
  La suppression a été faite à 14 h 27 min 19 s. Cause non consignée : `lab-run.sh` a plusieurs
  branches qui mènent à cet événement ; selon l'orchestrateur, l'application n'était pas au
  premier plan (défaut « DELETE par broadcast ignoré quand l'activité n'est pas au premier plan »,
  relevé le 2026-12-03, `STATUS.md`) : hypothèse non vérifiée dans les pièces.
- **Trois contrôles de cadrage l'après-midi** (téléphone reposé par l'utilisateur) : 14 h 28,
  écran non localisé (0 image verrouillée sur 32, aucun marqueur vu ; consigne de l'outil :
  « éloignez un peu le téléphone et recentrez l'écran ») ; 14 h 29, 0,900 (« trop loin »,
  distance supposée passée de 27 à 30 cm, ESTIMATION de l'outil ; marqueur bas-droit vu sur 19
  images sur 32 seulement : écran mal centré) ; 14 h 30, 0,964 (« trop loin », consigne :
  rapprocher d'environ 1,5 cm), **retenu pour F-r3 malgré le verdict**. Le recul entre le premier
  et le deuxième contrôle a été trop fort : la consigne de l'outil demandait d'éloigner un peu le
  téléphone ET de recentrer l'écran, et le conseil de l'orchestrateur portait sur la distance
  alors que le défaut était d'abord la visée (récit de l'orchestrateur ; le contenu du conseil
  n'est pas dans les pièces).
- **Cadrage refait pour F-r4** à 15 h 01 après un rapprochement d'environ 1,5 cm (`STATUS.md`) :
  1,031, « bon », 32 images verrouillées sur 32 (28 identifiées).
- **Variante hors plan** : F-r4 filmée au code 5 à tenue 6 au lieu du code 4 à tenue 8 prévu
  (écart consigné, §4).
- **Bruts locaux supprimés après copie vérifiée** sur la machine de calcul (SHA-256 des quatre
  fichiers de chaque jeu comparés) : F-r1 (copie vérifiée à 12 h 33, suppression à 14 h 22 selon
  `STATUS.md`), F-r2 (copie à 14 h 34, suppression à 15 h 05, `F-r2/brut_local_supprime.txt`),
  F-r4 (copie à 15 h 14, suppression à 15 h 19, `F-r4/brut_local_supprime.txt`,
  `F-r4/offload.out`). Le brut de F-r3 est copié (15 h 05) ET gardé en local.

## 9. Suites proposées

1. **Filmer le code 4 (3/4) à tenue 6 au cadrage 1,00 à 1,05.** Prédiction du rejeu sur F-r4
   (cadrage 1,031) : 0,015 % de pertes, NET ε = 10 % 1 790,9 Kio/s [borne basse 1 779,6] ; sur
   F-r3 (cadrage 0,964) : 0,627 %, 1 791,9 [1 774,0]. Débit utile attendu ≈ 1 953 Kio/s (CALCUL :
   brut du code 4 à 19,978 états/s = (66 × 6 − 1) × 256 × 19,978 ÷ 1 024 = 1 972,8 Kio/s,
   multiplié par le rapport utile ÷ brut de F-r3, 0,990 ; suppose des pertes quasi nulles comme au
   rejeu de F-r4), soit ≈ 15,7 s pour 30 Mio. Ce serait, d'après le rejeu, le réglage robuste le
   plus rapide connu ; à confirmer en le filmant, puis à confronter à la prédiction (première
   vérification d'une prédiction du rejeu pour un code non affiché).
2. **Répéter.** Au moins trois rafales par réglage retenu (code 3 tenue 8, code 3 tenue 6, code 4
   tenue 6), même cadrage, pour une première dispersion ; coût par rafale : ≈ 1 min de
   commande (ESTIMATION de la procédure), 6 à 7 min de rapatriement (MESURE : 362 à 413 s),
   7,2 Gio de brut, ≈ 1 min de décodage et 2,4 à 4,1 min de diagnostic sur ce PC (TEST).
3. **Chercher la cause du bord gauche.** Le gain possible est chiffrable : l'erreur dure de F-r2
   tomberait de 2,95 % à 1,80 % si la colonne de gauche avait le taux du reste de l'écran, et à
   2,13 % si elle avait celui de la colonne voisine (zx = 1, 4,47 %) (CALCUL sur `zones.csv`).
   Essais proposés : téléphone décalé ou retourné de 180° (le défaut suit-il l'écran ou le
   capteur ?), mise au point mesurée par zone, aplats pour le vignetage (mires du labo), une
   rafale décalée horizontalement.
4. **Temps réel (lot L8).** Sur ce PC, le décodage va à 10 à 21 images/s pour 30 i/s requises,
   marqueurs 18 à 39 ms par image et LDPC 4,7 à 18,7 ms par état (TEST, §6) ; sur le téléphone,
   NOT RUN. Le suivi des marqueurs par région (ADR D6) vise l'étape la plus chère.
5. **Fichiers plus longs.** Un transfert de plusieurs fenêtres (> 128 chunks, soit > 32 Mio) et de
   plusieurs minutes, pour mesurer un débit soutenu et la chauffe du téléphone.

## 10. Reproduction

À partir des pièces du dépôt seulement (aucun brut ; bibliothèque standard Python) :

```bash
cd D:/dev/VORQALUX/VORQALUX_V3
P=research/reports/data/ff1_seanceB
(cd $P && sha256sum -c SHA256SUMS)                       # intégrité des pièces
PYTHONIOENCODING=utf-8 python -I -X utf8 $P/tableau.py    # RÉÉCRIT cadrages.csv et rafales.csv (à l'identique), chiffres dérivés
for S in F-r1 F-r2 F-r3 F-r4; do                          # débits NET (CALCUL) : identiques à diag/net.csv
  PYTHONIOENCODING=utf-8 python -I -X utf8 research/reports/data/ff1_hauts_rendements/net_rates.py \
    table --repo . --name $S --lab $P/$S/diag --replay $P/$S/diag --out /tmp/net_$S.csv
  cmp /tmp/net_$S.csv $P/$S/diag/net.csv && echo "$S identique"
done
```

Avec les bruts : F-r3 est en local
(`D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150`) ; F-r1, F-r2 et F-r4
sont sur la machine de calcul (`~/vorqalux-lab/data/seanceB-20261204/F-rN/s1_F-rN_<heure>`,
SHA-256 dans `F-rN/offload_manuel.json`), à rapatrier à la main depuis la machine de calcul, puis
à vérifier contre ces SHA-256 (7,2 Gio libres par rafale ; procédure §4) : `vqremote.sh fetch-raw`
exige un `offload.json` vérifié, qui n'existe pas pour cette séance (copies faites par un script
manuel, `OFFLOAD_SSH` non défini, `STATUS.md`). Binaires : ceux de §2 (SHA-256 à contrôler).

```bash
B=D:/dev/VORQALUX/work/ff1/seanceB; RX=$B/bin/vorqalux.exe; LR=$B/bin/ff1-labreplay.exe
P=D:/dev/VORQALUX/VORQALUX_V3/docs/reports/data/ff1_seanceB
J=<dossier du jeu, par exemple D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150>
S=F-r3; F=$B/f30m.bin; H=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a
#   F-r1 : F=$B/f24m.bin, H=ba396f0352739937f7e7ec178dedfdabe25fcd9923aa30cfbbcfb4dd6ec2eaeb ;
#   F-r4 : ajouter --experimental-codes à fast-decode
O=D:/dev/VORQALUX/work/ff1/reprise/$S
$RX fast-decode --capture $J --out $O/decode --expect-sha256 $H --progress-every 200   # MESURE : code 0 attendu
$LR ff1-run --capture $J --file $F --txlog $P/$S/tx_log.jsonl \
    --fast-decode $O/decode/rapport --out $O/diag                                       # REJEU : code 0 attendu
```

Le fichier émis doit garder son nom d'origine (il entre dans le manifeste). Le décodage produit
une copie du fichier (24 ou 30 Mio) sous `decode/store/`. Résultats attendus : `summary.txt` et
`diag/summary.txt` identiques à ceux des pièces, aux durées de calcul près.
