# C0 : Calage multi-modes, séance courte du 2026-12-05 (lot A2 de l'ADR 0013)

Rapport d'analyse de la séance physique C0, filmée de 18 h 01 à 19 h 07 : écran du PC
3200 × 2000 à 120 Hz, récepteur Galaxy S24+, fichier émis `f24m.bin` (25 165 824 octets,
SHA-256 `ba396f03…2eaeb`).

**Condition de toute la séance.** Le téléphone était **tenu à la main** pendant toute la séance,
sans support. L'utilisateur l'a précisé après la séance. Ce fait prime sur « une seule pose » (plan
§ 3.3) et sur l'entrée de 19 h 20 de `STATUS.md`. Conséquences :

- chaque rafale est une prise distincte, à une distance et avec une visée différentes ;
- la dérive d'échelle, la sortie des marqueurs et les images à 3 marqueurs viennent d'abord du
  mouvement de la main ;
- toutes les mesures sont des mesures **en condition d'usage à la main** (bougé, dérive, cadrage
  approximatif) ;
- le décodage est hors ligne : rien ici n'est du temps réel.

**Mention de l'ADR 0013 D5, valable pour tout résultat par récepteur de ce rapport** :
« récepteurs = modes de capture du même appareil, en séquence ; ils diffèrent aussi par le traitement
d'image du téléphone ». **Écart à D5** : téléphone tenu à la main, pas de support (D5 demande « même
support »). **M4d** (D(main) / D(support)) : NOT RUN, aucune prise sur support.

Étiquettes : MESURE (capture physique décodée ou analysée telle quelle), REJEU (capture rejouée en
coset ou réduite par logiciel), CALCUL, HYPOTHÈSE, NOT RUN. Pièces : `research/reports/data/c0_calage/`
(chemins ci-dessous relatifs à ce dossier). Les tables T1 à T11 de `tableau.md` sont régénérées par
`tableau.py` à partir des pièces du dépôt.

## 0. Résumé

- 11 rafales filmées (cadrage, 6 du labo, 4 FF1) ; 9 étapes NON filmées (NOT RUN). 0 image perdue,
  émetteur couvert partout (MESURE, T1).
- MESURE : à la main, la 1080p reconstruit le fichier de 24 Mio au code 0 (F-t3, 857,3 Kio/s de
  débit de fichier) ; la 4K le reconstruit au code 3 (F-r6, 1 631,1 Kio/s) (T2).
- **Ce n'est PAS la démonstration G** de la directive : deux signaux différents (code 3, code 0),
  filmés en deux prises. Aucun signal 8-MR n'a été affiché.
- K1 (REJEU) : R3 tient le code 0 sans égaliseur et le code 2 avec ; R4 (60 i/s) les codes 0 et 3 ;
  R1 ne tient aucun code sur toute la capture, à cause d'un incident de la main (T3).
- K4 ne peut pas être prononcée. À la lettre, la branche (i) n'est pas tenue : le seuil de 0,1 % de
  pertes est franchi en R1 par l'incident de cadrage dû à la main ; en R3 sans égaliseur, par un
  seul état (50 blocs sur 58) dont le lien avec le bougé est PLAUSIBLE, non démontré. Avec
  l'égaliseur, R3 passe D2.8 : seule la perte de R1 bloque. La branche (ii) n'est pas évaluable
  (R2 non filmé) (T9).
- K2 : aucun rejeu réduit ne tient lieu de capture directe de façon cohérente ; le flou σ = 0,8 px,
  réglage par défaut, est rejeté en FF1 comme au labo (T5, T6).
- Surprises : 19 états de F-r6 perdus en entier (`STATUS.md` en comptait 2 + 9 = 11, les 8 jamais
  décodés à part) ; tout état vu seulement sur 3 marqueurs est perdu en 4K code 3 (au code 0, 3 des
  10 passent) ; l'égaliseur multiplie la GMI par 1,52 en R3 ; P4 est dépassée (1,995).
- Haar : aucun avantage mesuré sur C0. M3 (échelle par mode, entrée de la résolution minimale) :
  NON CONCLU ; résolution minimale M3 : NOT RUN.

## 1. La séance

### 1.1 Étapes filmées et non filmées

| étape | début | capture | contrôle | décodage fast-decode |
|---|---|---|---|---|
| cadrage (`A-reglage-cadrage-180110`) | 18:01:10 | 1920 × 1080 à 30 i/s, 32 images | ALERTE | - |
| A-m1 / A-m5 / A-m3 / A-m6 | 18:01:55 à 18:03:46 | 4K, 1440p, 1080p, 720p à 30 i/s, 374 images | ALERTE | - |
| A-d3 / A-d6 | 18:04:23, 18:05:01 | 1080p, 720p à 30 i/s, 386 images | ALERTE | - |
| F-r6 (code 3, tenue 6) | 18:34:38 | 3840 × 2160 à 30 i/s, 932 images | OK | PASS |
| F-t3 (code 0, tenue 6) | 18:54:50 | 1920 × 1080 à 30 i/s, 932 images | OK | PASS |
| F-z3 (code 0, tenue 8) | 18:55:41 | 1920 × 1080 à 30 i/s, 932 images | ALERTE | INCOMPLETE |
| F-z3b (code 0, tenue 8) | 18:56:33 | 1920 × 1080 à 60 i/s, 1 862 images | ALERTE | INCOMPLETE |

MESURE de séance ; pièce `seance/etapes.csv` (table complète : T1).

**NON filmées (NOT RUN)** : A-d1, A-d5, F-m3, F-z6, F-r1-c0, F-m5, F-z5, F-z6b, A-a2. Rien n'est
extrapolé pour ces étapes. Le plan disait de ne jamais couper F-r1-c0 (plan § 3.1) : elle manque.

### 1.2 Conduite réelle

- **À la main.** Le plan prévoyait un support et une seule pose (plan § 3.3). La séance s'est faite
  à la main. La mise au point, verrouillée dans chaque rafale, change d'une rafale à l'autre : de
  2,404 dpt (cadrage) à 3,748 dpt (F-r6) (MESURE, `seance/etapes.csv`).
- **Écran d'indice 0.** Les 11 rafales ont été émises sur l'écran 0 (MESURE, `run.json`, colonne
  `ecran` de `seance/etapes.csv`). Selon `STATUS.md`, `DISPLAY_A` a été corrigé à 0 pendant la
  séance (un seul écran).
- **Déchargement différé.** Le déchargement vers la machine de calcul va de 3,0 à 3,7 Mio/s, contre
  9,0 à 20,6 Mio/s pour le rapatriement depuis le téléphone (MESURE, `seance/etapes.csv`). Seul le
  cadrage a été déchargé pendant la séance (18 h 06). Les dix rafales l'ont été après, de 19 h 39 à
  21 h 13.
- **Bruts déplacés.** Après déchargement vérifié, les `luma.raw` ont été supprimés de D: (11 sur
  11 à l'écriture de ce rapport). Les dix rafales ont une copie de travail sur E:. Ce rapport les a
  rehachées : 10 sur 10 identiques au SHA-256 de référence (MESURE, `seance/copies_E.csv`). Les
  SHA-256 des 11 bruts sont dans `SHA256SUMS` (chemins relatifs au dossier de séance).
- **Chronologie de la paire de K4.** F-t3 suit F-r6 de 20 min 12 s (CALCUL sur les heures de
  début). Ce ne sont pas des prises successives au sens du plan.

### 1.3 Contrôles

- 0 image perdue sur les 11 rafales ; émetteur COUVERT 11 fois sur 11 ; HDR de l'écran inactif
  (MESURE, T1).
- Contrôles : OK 2 (F-r6, F-t3), ALERTE 9, ÉCHEC 0 (MESURE, T1). Les alertes du labo sont traitées
  au § 6 ; celles de F-z3 et F-z3b viennent du décodage INCOMPLETE (§ 2).
- Thermique en fin de rafale : LIGHT dès F-t3, puis F-z3 et F-z3b ; NONE avant (MESURE, T1).
  `STATUS.md` ne le signalait qu'à la fin de F-z3b.
- Identité du rejeu (test du lot A2) : le rejeu en coset du code affiché redonne `fast-decode` état
  par état, avec 0 écart de blocs perdus sur les quatre captures FF1 (REJEU contre MESURE ; pièce
  `ff1/identite.csv`). Le rejeu en coset ne compare que les blocs et les états ; le SHA-256 du
  fichier reconstruit vient de `fast-decode` (MESURE, § 2). Avec l'égaliseur, 0 état différent sur
  les états communs : 612 sur F-r6, où 2 états évalués par `fast-decode --neighbor-eq` (118 blocs,
  tous perdus) sont hors du rejeu `ff1-edge` (« états évalués 612, écartés 2 »,
  `ff1/pieces/F-r6_edge_summary.txt`) ; les taux de l'égaliseur sur les états évalués portent donc
  sur 612 états de F-r6, et non 614.

## 2. Décodages du produit (fast-decode, avec et sans `--neighbor-eq`)

MESURE de capture décodée hors ligne par le `vorqalux` figé de la séance ; pièce
`seance/fast_decode.csv` (T2).

| rafale | décodeur | statut | blocs décodés / affichés | pertes % (avec états jamais décodés) | itérations LDPC | débit de fichier (Kio/s) |
|---|---|---|---|---|---|---|
| F-r6 | produit | PASS, 96 / 96 fragments | 35 574 / 36 226 | 1,7998 (3,0628) | 6,69 | 1 631,1 |
| F-r6 | `--neighbor-eq` | PASS | 35 577 / 36 226 | 1,7915 (3,0547) | 3,01 | 1 634,8 |
| F-t3 | produit | PASS | 35 966 / 36 018 | 0,1444 | 7,96 | 857,3 |
| F-t3 | `--neighbor-eq` | PASS | 36 018 / 36 018 | 0,0000 | 2,94 | 860,3 |
| F-z3 | produit | INCOMPLETE, 0 / 96 | 27 025 / 27 028 | 0,0111 | 8,28 | - |
| F-z3 | `--neighbor-eq` | INCOMPLETE | 27 028 / 27 028 | 0,0000 | 2,83 | - |
| F-z3b | produit | INCOMPLETE, 0 / 96 | 27 028 / 27 028 | 0,0000 | 7,55 | - |
| F-z3b | `--neighbor-eq` | INCOMPLETE | 27 028 / 27 028 | 0,0000 | 2,46 | - |

- F-r6 et F-t3 reconstruisent le fichier, SHA-256 identique. Le débit de fichier est une MESURE ;
  il n'est jamais comparé à un NET D5 (ADR D1).
- Sur F-r6, l'égaliseur ne change presque rien aux pertes (1,80 % contre 1,79 %). Ces pertes ne
  viennent pas du canal : 8 états ne sont jamais décodés et les autres pertes se concentrent sur le
  début de rafale (2 états) et sur l'incident de la main (9 états) (§ 5.3).
- Sur F-t3, l'égaliseur supprime les 52 blocs perdus et divise les itérations par 2,7 (7,96 contre
  2,94 ; CALCUL).
- **F-z3 et F-z3b sont INCOMPLETE par erreur de plan, pas par le canal.** À 15 états/s, 31 s ne
  portent pas 24 Mio au code 0. CALCUL (T2) : F-z3 décode 466 états, soit au plus 466 × 173 =
  80 618 symboles au code 0, moins que les 98 504 symboles neufs qu'a demandés F-t3 pour finir le
  fichier ; NET calculé × 31 s = 17,8 Mio. Ces deux rafales valent comme mesures de pertes (3 et
  0 blocs perdus sur 27 028), pas comme transferts.

## 3. K1 : falaise par code et par mode

REJEU en coset de la capture directe, codes 0 à 6, avec le produit et avec l'égaliseur à voisinage ;
pertes comptées sur les états affichés ; NET D5 à ε = 10 % fixe (CALCUL). Pièces `ff1/codes.csv`,
`ff1/k1.csv`, `ff1/captures.csv` (T3, T4). Récepteurs = modes de capture du même appareil, en
séquence ; ils diffèrent aussi par le traitement d'image du téléphone (D5) ; chaque ligne est une
prise à la main distincte.

| capture | mode | tenue, i/s | GMI produit / égaliseur | falaise ≤ 1 %, produit (NET D5) | falaise ≤ 1 %, égaliseur (NET D5) |
|---|---|---|---|---|---|
| F-r6, toute la capture | R1 4K | 6, 30 | 0,7842 / 0,9230 | aucun | aucun |
| F-r6, sans les 20 états vus sur moins de 4 marqueurs ou jamais vus (sensibilité) | R1 4K | 6, 30 | 0,7956 / 0,9323 (sans ces états, `ff1-edge` en deux plages ; toute la capture : 0,7842 / 0,9230) | code 3 (1 601,3) | code 6 (1 991,5) |
| F-t3 | R3 1080p | 6, 30 | 0,4952 / 0,7528 | code 0 (783,9) | code 2 (1 354,9) |
| F-z3 | R3 1080p | 8, 30 | 0,4890 / 0,7696 | code 0 (587,6) | code 2 (1 015,6) |
| F-z3b | R4 1080p | 8, 60 | 0,5013 / 0,8054 | code 0 (588,0) | code 3 (1 199,7) |
| R2 (1440p), R5 (720p à 60 i/s) | - | - | NOT RUN | NOT RUN | NOT RUN |

- **R1.** Sur toute la capture, F-r6 perd au moins 2,412 % à tous les codes, avec ou sans
  égaliseur (T3). La cause est l'incident de cadrage dû à la main (§ 5.3). Sans les 20 états vus
  sur moins de 4 marqueurs ou jamais vus, le produit tient le code 3 et l'égaliseur le code 6.
  Cette règle est géométrique (nombre de marqueurs par image), mais elle a été rédigée après la
  localisation des pertes de F-r6 (`STATUS.md`, 19 h 20) ; elle retire 3 états du début de rafale
  (rangs 0 à 2) et 17 états autour de l'incident (rangs 214 à 230) (`ff1/incident_F-r6.csv`).
  C'est une sensibilité : K1 lit la capture entière. Les NET D5 de cette ligne gardent la cadence
  de toute la rafale (§ 7).
- **R3, tenue 6 contre 8** (F-t3 contre F-z3) : même falaise. Au code 3 avec l'égaliseur, 8,002 %
  contre 1,182 % de pertes. La tenue 6 donne 20 états/s au lieu de 15, d'où un NET D5 au code 0 de
  783,9 contre 587,6 Kio/s (CALCUL sur REJEU, T3). **Deux prises à la main** : échelles médianes
  en éq. 4K 0,9902 (F-t3) et 0,9912 (F-z3) ; étendue d'échelle image par image 4,50 % contre
  0,85 % ; vitesse du centre au 95ᵉ centile 230,7 contre 99,8 px éq. 4K/s (MESURE,
  `geometrie/bouge.csv`, T7). Les pertes de F-t3 au code 3 avec l'égaliseur se concentrent sur la
  fin de la rafale : 24,98 % sur les 121 derniers états, contre 1,00 à 5,97 % par tranche de 100
  états avant (CALCUL sur REJEU, T12) ; le centre de l'écran y descend (y de +21,5 à +50,9 px
  éq. 4K entre les secondes 23 et 29, `geometrie/pose_par_seconde.csv`). **L'effet de la tenue est
  confondu avec le mouvement de la main.**
- **60 contre 30 i/s** (F-z3b contre F-z3) : GMI du produit +2,5 %, de l'égaliseur +4,7 % (CALCUL,
  T4). La falaise avec l'égaliseur monte du code 2 au code 3 ; au code 4, 24,415 % contre 82,823 %
  de pertes (T3). Deux prises à la main : échelles 0,9904 et 0,9912 en éq. 4K, étendue d'échelle
  0,89 % et 0,85 % (`geometrie/bouge.csv`) ; l'écart de prise est faible ici, mais une seule
  rafale par condition.
- **Égaliseur.** Gain de GMI × 1,520 sur F-t3, × 1,574 sur F-z3, × 1,177 sur F-r6 (égaliseur
  `ff1-edge`, une cellule sur 4, rapporté au produit `ff1-run`, toutes les cellules) ; à
  échantillon égal (`ff1-edge` des deux côtés) : × 1,521, × 1,574 et × 1,172 (CALCUL sur REJEU,
  T4). Dans le rejeu, l'égaliseur du produit et le prototype de `ff1-edge` donnent les mêmes valeurs
  souples (0 différente sur 685 440 000 pour F-r6 ; `ff1/pieces/F-r6_edge_summary.txt`).
- **Repère R\*** = 2 048,4 × GMI Kio/s, recalculé (CALCUL, repère jamais critère, T4) : R3
  1 014,4 (produit) et 1 542,0 (égaliseur) sur F-t3 ; R1 1 606,4 et 1 890,7 sur F-r6.
  **eᵢ = Dᵢ / R\*ᵢ** (ADR D1), Dᵢ = NET D5 au code de la falaise K1 (CALCUL sur REJEU, T4) : F-t3
  0,773 (produit) et 0,879 (égaliseur) ; F-z3 0,587 et 0,644 ; F-z3b 0,573 et 0,727 ; F-r6 sur
  toute la capture : sans objet (aucun code ≤ 1 %) ; F-r6 sans les 20 états, 0,983 et **1,043**
  (eᵢ > 1, avec la GMI sans ces états et la cadence de toute la rafale).
- **Mots faux** du rejeu en coset (LDPC seul, sans le CRC du produit) : 1 au code 1 sur F-r6
  (REJEU, `ff1/pieces/F-r6_run_summary.txt`).
- **Synchronisation (condition du lot A2).** R4 tient le critère : 1 862 images verrouillées sur
  1 862, bandeau lu sur tous les états (MESURE, `geometrie/synchro.csv`, T7). R4 reste récepteur de
  référence. `synchro.csv` donne 466 compteurs lus pour 465 états de rafale (100,22 %) : selon
  `geometrie/synthese.txt` (point e), un état de bord est compté en plus par le décodeur
  (explication non revérifiée) ; le critère se lit « 100 % ». **R5 : décision reportée**, F-z6 et
  F-z6b non filmées (NOT RUN) ; R5 n'est ni confirmé ni retiré des récepteurs de référence.
- **Carte 8 × 5 du flou et placement de Z-30.** Sur F-r6, la diaphonie moyenne du pourtour dépasse
  celle de l'intérieur : 0,2445 contre 0,1861 en horizontal, 0,2238 contre 0,1615 en vertical
  (REJEU ff1-edge, T11, `ff1/pourtour_interieur.csv`). Le flou se concentre sur la colonne de
  gauche (diaphonie horizontale 0,317 à 0,497) et la rangée du bas (verticale 0,178 à 0,372)
  (`ff1/carte_8x5.csv`). Selon la règle de l'ADR D3 (4), **Z-30 garde le placement en anneau**.
  Choix provisoire : la carte de F-r1-c0 manque (NOT RUN), et la carte de F-r6 est une moyenne
  sur une rafale où la main déplace l'écran.
- **Décision G-0** (ADR D10 : un code où R1 perd moins de 0,1 % et un mode faible entre 20 et
  80 %) : **pas de G-0** sur C0. Sur toute la capture, R1 perd au moins 2,412 % à tous les codes.
  Seul F-z3b (R4, information) tombe dans la plage au code 4 avec l'égaliseur (24,415 %) (CALCUL
  sur REJEU, T11). R2 : NOT RUN.

## 4. K2 : rejeu réduit contre capture directe

### 4.1 FF1 : F-r6 réduite ÷2 contre F-t3 directe

REJEU (`vqlab downscale` ÷2, flou ajouté σ = 0 ; 0,4 ; 0,8 px, bruit 1 code, courbe sRGB supposée) ;
pièces `ff1/k2.csv`, `ff1/captures.csv` (T5).

- Sur toute la capture, aucun flou ne tient K2.
- Sans les 20 états de l'incident : σ = 0,4 tient K2 pour le produit (GMI −8,1 %, écarts de pertes
  de +0,35 point au plus, même classement). Dans cette sélection, seules les pertes sont recomptées :
  la GMI du rejeu réduit reste celle de toute la capture réduite (GMI réduite sans ces états :
  NOT RUN). Avec l'égaliseur, σ = 0,4 ne tient pas : écarts de
  −6,14 et −24,59 points aux codes 3 et 4. σ = 0 échoue au code 1 avec le produit (−7,90 points).
  σ = 0,8 échoue partout (GMI −58,7 % avec le produit).
- La capture directe tombe entre σ = 0 et σ = 0,4 pour la GMI du produit, entre σ = 0,4 et σ = 0,8
  pour celle de l'égaliseur. Aucun flou unique ne reproduit les deux décodeurs.
- **Limite : deux prises à la main.** Échelle médiane de la F-r6 réduite 0,5204 (REJEU, lue sur
  l'image réduite ; = 1,0407 / 2, soit 1,0408 en éq. 4K), de F-t3 0,4951 (MESURE ; 0,9902 en éq. 4K),
  soit +5,1 % (CALCUL ; T4, T5). La prise réduite voit environ 5 % de pixels capteur en plus par
  pixel d'écran.
- L'ADR veut un flou choisi sur A-m et A-d puis vérifié sur F-m, F-z, F-t. Seule F-t3 est
  disponible : la vérification sur F-m et F-z est NOT RUN.

### 4.2 Labo : A-m1 réduite contre A-m5, A-m3, A-m6

Lecture **adaptée** de K2 : information I à décision dure à ± 10 % classe par classe, blocs
RS(255,191) à ± 2 points, classement « passe ≥ 0,99 / échoue < 0,50 » identique. Ce n'est pas K2
(qui lit la GMI et les pertes FF1). REJEU NON VALIDÉ ; pièce `labo/validation_rejeu_resume.csv` (T6).

- Aucun réglage ne tient aux trois facteurs. À σ = 0, seul ÷2 contre A-m3 satisfait la lecture
  adaptée (écart médian de I −1,4 %, maximum 8,7 %, blocs 1,39 point, 9 / 9). Le même réglage
  (÷2, σ = 0) échoue contre A-d3, l'autre prise directe en 1080p (écart maximal de 18,4 %, « ne
  tient pas : I hors ± 10 % ») : la réussite contre A-m3 dépend de la prise de référence (T6).
- σ = 0,8 (défaut de l'outil et de la séance) est rejeté : écart médian de I −15,7 % (÷1,5),
  −31,6 % (÷2), −49,2 % (÷3).
- Facteurs appariés à l'échelle mesurée (écart d'échelle ≤ 0,09 %) : ÷1,976 contre A-m3 ne tient
  plus (maximum 11,2 %, blocs 2,49 points).
- **Plancher** : deux captures DIRECTES à la main du même mode s'écartent déjà de 15,9 % au plus en
  1080p (A-m3 / A-d3, échelles 0,5257 et 0,5092, soit +3,2 % ; classe `mix248-equi-rs` 2px) et de
  41,6 % en 720p (A-m6 / A-d6, échelles 0,3583 et 0,3335, soit +7,4 % ; classe `p1d3-c1-rs` E1)
  (MESURE ; CALCUL des statistiques, T6). Le critère de ± 10 % par classe n'est donc pas tenu entre
  deux prises directes à la main, qui diffèrent aussi d'échelle.

**Verdict K2** : aucun rejeu réduit ne sert à la présélection sur la base de C0 (ADR K2, dernière
phrase). Le seul cas qui passe (FF1, σ = 0,4, produit, sans l'incident) ne vaut ni pour l'égaliseur
ni pour la capture entière.

## 5. Géométrie : champ, dérive, incident, cadrage

Pièces `geometrie/` (T7) ; bords cachés de l'écran ESTIMÉS à ± 10 à 15 px éq. 4K. « éq. 4K » =
pixels d'une image 3840 × 2160.

### 5.1 Échelle par mode (champ de vue, entrée de la résolution minimale M3) : NON CONCLU

Dans l'ADR (D6), M3 est la **résolution minimale** : plus petit mode où la borne basse de D est
positive, et échelle mesurée où D tombe à 0, avec une pose à environ 1,5 à 2 fois la distance en
R1. Le plan (§ 3.4) y rattache le champ de vue de chaque mode. **Résolution minimale M3 : NOT RUN**
(pas de pose lointaine, une rafale par mode). Ce paragraphe ne traite que l'échelle par mode.

Échelles médianes en éq. 4K (MESURE, `geometrie/champ_modes.csv`) : cadrage 1,0252 ; A-m1 (4K)
1,0389 ; A-m5 (1440p) 1,0246 ; A-m3 (1080p) 1,0515 ; A-m6 (720p) 1,0749 ; A-d3 (1080p) 1,0184 ;
A-d6 (720p) 1,0006 ; F-r6 (4K) 1,0407 ; F-t3 (1080p) 0,9902 ; F-z3 0,9912 ; F-z3b 0,9904.

Les modes se chevauchent : 1080p de 0,990 à 1,052, 720p de 1,001 à 1,075. La distance change d'une
rafale à l'autre. **La comparaison de champ entre modes (M3) est NON CONCLUE sur cette séance.** Le constat (3) de `STATUS.md` (« champ du
mode 4K plus étroit d'environ 6,7 % ») est retiré : l'écart entre le cadrage (1,025) et le début de
F-r6 (1,094) vient d'abord du mouvement de la main : F-r6 commence 33 min 28 s après le cadrage
(CALCUL sur les heures de début). Le téléphone n'annonce
aucun mode de correction de distorsion (alerte « dc », § 6.3) : une inconnue de plus pour M3.

### 5.2 Dérive et mouvement pendant les rafales

MESURE, `geometrie/derive.csv` et `geometrie/bouge.csv` :

- F-r6 : 1,0886 au début, 1,0322 à la fin (−5,17 %) ; 1,0940 sur la première image. Centre de
  l'écran déplacé de 114 px éq. 4K en hauteur ; rotation jusqu'à 0,68°.
- F-t3 : 1,0230 au début, 0,9889 à la fin (−3,34 %). En échelle de capture, le « 0,5134 → 0,4913 »
  de `STATUS.md` est l'écart du maximum au minimum, pas du début à la fin (`ff1/captures.csv`).
- F-z3 : +0,12 % ; F-z3b : −0,49 %.
- Étendue d'échelle des moyennes par seconde, sur les 10 rafales dont les bords sont mesurés (hors
  cadrage, dont le brut est supprimé ; sur sa seule seconde, 0,3 %) : de 0,34 % (A-m5) à 4,85 %
  (F-r6). Vitesse du
  centre : jusqu'à 479,6 px éq. 4K/s (F-t3). Flou de bougé à 8 ms de pose : jusqu'à 1,90 cellule
  (F-t3) (CALCUL).

Ce que le récepteur FF1 a toléré **de fait**, à la main : sur F-r6, dans les 602 états vus avec les
quatre marqueurs, 3 blocs perdus sur 35 518 (0,008 %) malgré la dérive de 6,5 % (MESURE,
`geometrie/pertes_etats.csv`). Sur F-t3, 50 des 52 blocs perdus viennent d'un seul état (compteur
845409825, une seule image, vue sur 4 marqueurs, centre à 331 px éq. 4K/s). Le lien avec le bougé
est PLAUSIBLE, non démontré : 3 états plus rapides (plus de 400 px éq. 4K/s) ne perdent rien
(0 bloc sur 174). La cause de cette perte n'est pas établie (HYPOTHÈSE).

### 5.3 Incident de F-r6

MESURE et CALCUL, `ff1/incident_F-r6.csv`, `geometrie/incident.csv`, `geometrie/etats_perdus.csv` :

- Images 322 à 333 et 335 (13 images) non verrouillées ; 15 images verrouillées sur 3 marqueurs
  (0 à 2, 321, 334, 336 à 345). La main a décentré l'écran vers le bas (centre 52 à 62 px éq. 4K
  sous le centre de l'image) à une échelle de 1,057 à 1,067 ; les marqueurs du bas sont sortis.
- **19 états perdus en entier** : rangs 0 et 1 (début de rafale), 214, 215 à 222 (jamais
  observés), 223 à 230 (vus seulement sur 3 marqueurs). `STATUS.md` en comptait 2 + 9 = 11
  (décodés à 0 bloc : rangs 0, 1, 214 et 223 à 230), les 8 jamais décodés étant comptés à part.
  Total 19 × 59 + 3 = 1 124 blocs sur 36 698, soit 3,063 %, ce qui retrouve `summary.txt` (CALCUL).
- Tous les états vus seulement sur 3 marqueurs sont perdus en 4K code 3 : 10 états, 590 blocs sur
  590. En 1080p code 0 (F-t3), les 3 états de ce cas ne perdent rien (0 sur 174), mais cette
  comparaison mêle le code, le mode et la situation. **À code égal** (code 0 en 4K, REJEU en coset,
  T12) : 3 des 10 états vus sur 3 marqueurs passent (rangs 0 et 1 du début de rafale, rang 224 ;
  58 / 58 blocs, erreur dure 0,0795 à 0,0805) ; les 7 états de l'incident (rangs 223 et 225 à 230)
  sont perdus à tous les codes (0 / 58 au code 0, erreur dure 0,2594 à 0,3240), soit les 406 blocs
  perdus du code 0 (`ff1/codes.csv`). Cause supposée d'abord : un recalage sur 3 marqueurs ne
  corrige pas la perspective (trapèze mesuré 1,014 à 1,028) ; un simple défaut de perspective de
  cet ordre explique mal une erreur dure de 30 %. **HYPOTHÈSE non testée.**
- Selon le fait établi par l'utilisateur, la cause est le mouvement de la main. Aucune autre cause
  n'est recherchée.

### 5.4 Règle de cadrage proposée pour l'usage à la main

CALCUL sur MESURE (`geometrie/echelle_admise.csv`, `geometrie/regles.csv` ; HYPOTHÈSE sténopé, axe
optique au centre) : avec les mêmes mouvements de main, une échelle de cadrage de 0,986 aurait
gardé les quatre carrés noirs à 20 px éq. 4K du bord sur les 10 rafales (0,967 avec 40 px). F-r6
est la rafale limitante.

**Proposition** (non appliquée à `cadrage.py`) : à la main, viser 0,93 à 0,97 en éq. 4K au lieu de
1,00 à 1,05. Coût : 1,86 à 1,94 px capteur par cellule en 4K au lieu de 2,0 à 2,1. Effet sur les
pertes : NOT RUN.

L'agent géométrie proposait aussi un support fixe pour les mesures comparatives. L'utilisateur a
indiqué après la séance qu'il reste à la main (`STATUS.md`, réponses de 19 h 45). Cette partie
n'est pas retenue. À la place : rafales courtes, cadrage plus large, échelle de chaque prise publiée
à côté de toute comparaison, et prises répétées.

## 6. Labo : modulations par mode, K12 (a), alertes

Six rafales du labo, MESURE à la main ; outils figés de la séance (`multirecepteurs.py --nature
MESURE`). Pièces `labo/` (T8).

### 6.1 Modulations par mode

Débit utile RS(255,191) dur en Kio/s, ÷1 / ÷1,5 / ÷2 / ÷3 = A-m1 / A-m5 / A-m3 / A-m6 (MESURE,
`labo/multirecepteurs_m.csv`) :

- `bin-c4-rs` : 369,5 / 364,5 / 369,8 / 1,7 (passe jusqu'en 1080p, échoue en 720p) ;
- `bin-c8-rs` : 90,4 / 88,7 / 90,4 / 84,9 ;
- `p1d2-c2-rs` (Haar P1) : 80,1 / 79,7 / 83,3 / 70,1 ;
- `mix248-prop-b-rs` : 96,3 / 84,2 / 76,6 / 26,9.

Information sans code, `bin-c4-rs` : 503,9 / 500,8 / 504,3 / 472,5 Kio/s (MESURE,
`labo/information_directe.csv`).

Verdict de la règle MODULATIONS § 6.1 : les 4 paires P1 / témoin de la famille m sortent « non
tranché, puissance insuffisante » partout ; la famille d est « incomplet » faute de A-d1 et A-d5
(`labo/multirecepteurs_m.md`, `labo/multirecepteurs_d.md`). Une rafale par résolution ne suffit pas.
Le verdict à codes souples est NOT RUN (coût mesuré dans l'en-tête de `labo/codes_m.sh`).

**Haar.** La meilleure émission binaire ou PAM porte plus que la meilleure émission Haar dans 10 des
12 couples (rafale, critère) (MESURE, `labo/haar_contre_autres.csv`). Haar n'est devant qu'en
information brute à ÷1 (rapport 1,164) et ÷1,5 (1,047), avec `p1d3-c1-fins-rs`, qui ne livre que
10,0 et 2,4 Kio/s en débit utile. En débit utile, le rapport Haar / non Haar va de 0,217 à 0,900.

### 6.2 K12 (a) et P4

Sur A-d3 (R3, échelle 0,5092), `bin-c2` contre `bin-c4` : rapport 2 px / 4 px par unité de surface
1,995 en information dure, 1,956 en GMI (MESURE, `labo/k12_surface.csv`). **K12 (a) ne réfute pas la
thèse D0** (seuil 0,8). P4 (0,91 à 1,55) est dépassée par le haut. Sur A-m3 : NOT RUN, la campagne
n'a pas de binaire 2 px. En 720p (A-d6), le même rapport vaut 0,915, hors K12.

### 6.3 Alertes

CALCUL sur MESURE, `labo/alertes_resume.txt`, `labo/alertes_par_etape.csv` :

- **États prolongés de l'émetteur** : 6 à 11 sur 397 ou 412 par passage, dus à des rafraîchissements
  manqués du processeur graphique intégré (rendu jusqu'à 33,2 ms). Effet direct corrigé par
  `--txlog`. Effet indirect : chaque état prolongé décale la phase caméra / écran de 8,33 ms ; des
  8 bornes de plages longues d'images non identifiées (4 plages), 2 sont des débuts de rafale
  (A-m1, A-m6) et les 6 autres tombent à ± 1 état d'un état prolongé (6 des 8 bornes). C'est une
  coïncidence, pas une mesure de phase.
- **Images à 3 marqueurs (visée à la main)** : A-m3 52 images ; A-m6 166 images et 16 non
  verrouillées. Le débit utile de A-m6 est biaisé à la baisse (`mix248-equi-rs` 38,8 contre
  68,5 Kio/s sur A-d6) ; I par symbole reste presque intacte (0,558 contre 0,554).
- **Distorsion** : le téléphone n'annonce aucun mode de correction de distorsion (« dc : valeur par
  défaut du HAL »). L'alerte existait déjà en séance B. I et les débits n'en sont pas affectés
  (résidu d'homographie 0,41 à 1,28 px).
- A-m5 : 30 états dont les deux images sont sous 0,99 de rangées propres, par groupes périodiques.
  Cause NON ÉTABLIE.

## 7. Porte K4

CALCUL sur REJEU ; pièces `k4/verdict_k4.txt`, `k4/types_admis.csv`, `k4/verdict_k4.csv` (T9).

**K4 ne peut pas être prononcée maintenant.**

- **À la lettre** (toute la capture, D2.8 complet : perte ≤ 0,1 % ET R / GMI ≤ 0,80) : aucun
  programme 8-MR, avec ou sans égaliseur. **Branche (i) non tenue sur la paire C0.**
  - R1 : F-r6 perd au moins 2,41 % à tous les codes. 8 états affichés ne sont jamais observés,
    soit au moins 1,29 % de perte à n'importe quel code (CALCUL) : un code plus bas (lot A3) n'y
    change rien.
  - R3 sans égaliseur : le code 0 passe R / GMI (marge +18,85 %) mais perd 0,1444 % ; 50 des 52
    blocs perdus viennent d'un seul état (compteur 845409825, bougé PLAUSIBLE, cause non établie).
  - R3 avec égaliseur : D2.8 admet les codes 0 et 1. Dans cette branche, seule la perte de R1
    bloque.
- **Branche (ii)** : non évaluable, F-m5 et F-z5 non filmées. La branche (iii) ne peut donc pas
  non plus être prononcée.
- **Sensibilité** (sélection faite après coup, que K4 n'admet pas) : sans les 20 états vus sur
  moins de 4 marqueurs ou jamais vus, avec l'égaliseur en R1 et en R3, types code 1 et code 3,
  programme p = 7, k = 2 : D(R3) 340,5 Kio/s (+183,8 % sur 120), D(R1) 1 484,7 Kio/s (+38,1 % sur
  1 075,2). L'émulation état par état donne 341,6 et 1 484,0. **Ces débits gardent la cadence de
  toute la rafale** (622 états en 31,1 s) et comptent le temps de l'incident comme s'il avait porté
  des états utiles. **À cadence réelle** (602 états en 31,1 s ; `k4/resume_k4.txt` § 2 bis,
  sélection `sans_incident_cadence_reelle` de `k4/verdict_k4.csv` et `k4/programmes.csv`) : même
  programme, D(R1) 1 436,9 (proportionnel) et 1 436,3 (émulé), marge +33,6 % ; la règle de
  D3 (8) choisit alors p = 4, k = 1 : D(R3) 297,9 et D(R1) 1 451,0 Kio/s (+148,2 % et +35,0 %).
  La marge de K4 en R1 reste tenue.
- Ce n'est ni la GMI ni le débit qui fait échouer la lettre : c'est le seuil de perte de 0,1 %.
  R1 : seuil franchi par l'incident de cadrage dû à la main. R3 sans égaliseur : seuil franchi par
  un seul état (50 blocs sur 58) dont le lien avec le bougé est PLAUSIBLE, non démontré. Le
  verdict ne change pas : R1 suffit à refuser la branche (i) à la lettre.
- **Écart de pose** : F-r6 et F-t3 sont deux prises à la main, à des échelles médianes de 1,0407 et
  0,9902 en éq. 4K (5,1 % d'écart ; MESURE, `geometrie/champ_modes.csv`). La paire n'est pas « la
  même pose » de l'ADR : c'est une limite de K4.
- **Provisoire en plus** : menu non déclaré (lot A3 absent : codes 1/4 et 1/6, `ff1-multirate`,
  `ff1-complete`) ; émulation à la place de `ff1-multirate` ; t95 NOT RUN ; type dense fragile (GMI
  de l'égaliseur sans l'incident 0,9323, à 0,56 % du seuil du code 4).
- Le constat de `STATUS.md` « branche (i), type robuste = code 0 en R3 » n'est pas confirmé. Le
  857,3 Kio/s de F-t3 est un débit de fichier : K4 ne le lit pas.
- Décision à prendre par l'orchestrateur : refilmer la paire, ou réviser la règle de perte de D2.8
  pour l'usage à la main, à la révision de l'ADR 0013 après C0 (points laissés ouverts, dernière
  ligne de l'ADR), en l'écrivant avant toute nouvelle donnée.

## 8. Prédictions de l'ADR 0013 confrontées

Pièces indiquées ; T10 de `tableau.md`. Les vingt prédictions du registre D9 (P1 à P20, plus P15b)
sont listées : chacune est confrontée ou déclarée NOT RUN avec sa cause.

| n° | prédiction | C0 | verdict |
|---|---|---|---|
| P1 | code le plus haut ≤ 1 % en R3 : « aucun » ou « code 0 » | code 0 sans égaliseur (F-t3, F-z3) ; code 2 avec (REJEU, `ff1/k1.csv`) | tenue sans égaliseur ; P1 ne distingue pas les décodeurs, avec l'égaliseur elle est dépassée |
| P2 | idem en R2 : « aucun » à « code 2 » | R2 non filmé | non testable |
| P3 | GMI du produit en R3 : 0,203 à 0,537 | 0,4952 (F-t3), 0,4890 (F-z3) (REJEU, `ff1/captures.csv`) | tenue, près du bout « flou 0 » |
| P4 | rapport 2 px / 4 px par surface en R3 : 0,91 à 1,55 | 1,995 sur A-d3 (MESURE, `labo/k12_surface.csv`) | démentie, au-dessus |
| P5 | FF1 code 3, NET D5 R1 / R3 : 1 601,3 / 0 | R1 1 601,3 (publiable même avec l'incident : ε = 8,19 % sur toute la capture) ; R3 non publiable (100 % de pertes sans égaliseur, 8,0 % avec) (CALCUL sur REJEU, `ff1/codes.csv`) | tenue ; en R1, concordance par construction (NET à ε fixe = brut × 0,998 / 1,10, le brut ne dépendant que de la cadence de 20,000 états/s) : seul le seuil ε ≤ 10 % est testé |
| P6 | D(R1) pour 100 / 250 / 500 Kio/s en R3 : 1 497,3 / 1 341,2 / 1 081,1 sans égaliseur ; 1 663,5 / 1 471,1 / 1 150,2 avec égaliseur au fort | au critère R / GMI seul : 1 283,5 / 1 174,1 / 991,8 (−14,3 / −12,5 / −8,3 %) et 1 497,1 / 1 340,9 / 1 080,5 (−10,0 / −8,9 / −6,1 %) ; à la lettre de D2.8 sans égaliseur : aucun programme (CALCUL sur REJEU, `k4/p6.csv`) | dans la fourchette « flou 0 / flou 0,8 », mais sa base au fort (F-r3) est démentie : un code de moins en R1 à la main |
| P7, P8, P9 | 8-CH, 8-IR (annexe A, hors critères) | - | NOT RUN : outils du lot A16 non construits |
| P10 à P13 | H2{1,3} : information au fort, base en R3, contre binaire libre, contre partage libre | - | NOT RUN : H2{1,3} non construite (lots A3, A6), aucune émission en C0 |
| P14 | Haar-D1-E contre H2{1,3} | - | NOT RUN : variantes non construites |
| P15, P15b, P16 | ON-P4, ON-D9, ON-D4 | - | NOT RUN : variantes non construites |
| P17 | (7a), gain de base par groupe | - | NOT RUN : (7a) non construite ni filmée (S1, S2) |
| P18 | gain de l'égaliseur en R3 : inconnu ; modèle × 1,44 ; 4K × 1,08 à × 1,17 | × 1,520 (F-t3), × 1,574 (F-z3) ; 4K × 1,177 ; à échantillon égal × 1,521, × 1,574 et × 1,172 (CALCUL sur REJEU, T4) | au-dessus du modèle en R3 ; en 4K, 1,172 à 1,177 selon l'échantillon, à la limite haute de la plage |
| P19 | (6) chrominance : aucune prédiction chiffrée | - | NOT RUN : A-a2 non filmée |
| P20 | branche (i), type robuste code 0 en R3 (R / GMI), programme 8 / 3 à 294,3 / 1 295,1 ; « la perte ≤ 0,1 % suit R / GMI » | type robuste code 0 au critère R / GMI : oui ; perte : non (F-t3 code 0 : R / GMI 0,673, perte 0,1444 %) ; type dense code 3 / code 4 : non (code 2 / code 3) ; programme 8 / 3 retrouvé (294,0 / 1 295,1) seulement au critère R / GMI seul, égaliseur en R1 ; partie R2 non testable (`k4/verdict_k4.txt` § 4) | en partie tenue, en partie démentie ; l'hypothèse sur la perte est démentie |

## 9. Réponse révisée aux trois questions de l'audit

Les réponses du 2026-12-05 étaient « non, non, plafond vers 2 à 2,5 Mio/s » (directive, en-tête).
Seul ce que C0 change est écrit ici.

1. **Plusieurs récepteurs reçoivent-ils le même fichier depuis le même signal ?** Toujours **non
   démontré**. C0 montre, en MESURE à la main, qu'un récepteur 1080p reconstruit le fichier au
   code 0 (857,3 Kio/s de débit de fichier) et un récepteur 4K au code 3 (1 631,1 Kio/s). Ces
   récepteurs sont des modes de capture du même appareil, en séquence ; ils diffèrent aussi par le
   traitement d'image du téléphone (D5). Ce sont deux signaux différents, filmés en deux prises. Le programme 8-MR qui servirait les deux
   est un CALCUL sur REJEU (D(R3) 261,3 à 340,5 Kio/s selon les critères, § 7), jamais affiché. À
   la lettre de K4, ce chemin est bloqué en R1 par l'incident de cadrage dû à la main.
2. **La modulation fractale (Haar) a-t-elle un avantage ?** **Aucun avantage mesuré** sur C0
   (MESURE, § 6.1) : 10 couples sur 12 contre Haar. Haar n'est devant qu'en information brute à
   ÷1 et ÷1,5, avec une émission qui ne livre presque rien en débit utile. Une rafale par mode :
   intervalles larges, verdict « non tranché, puissance insuffisante ».
3. **Y a-t-il de la marge vers plusieurs Mo/s ?** C0 n'apporte aucune mesure de débit de fichier
   au-delà de 1 634,8 Kio/s (F-r6, `--neighbor-eq`, MESURE) ; ni plafond ni marge vers plusieurs
   Mo/s ne sont démontrés (HYPOTHÈSE). NET D5 le plus haut sur une capture entière : 1 932,5 Kio/s
   (F-r6, code 5 avec l'égaliseur, p = 3,2207 %, ε = 8,48 % ; CALCUL sur REJEU, `ff1/codes.csv`) ;
   1 991,5 Kio/s au code 6 avec la sélection faite après coup (1 927,5 à cadence réelle,
   `k4/resume_k4.txt` § 2 bis). En NET D5 à ε fixe, l'incident ne coûte rien tant que ε reste sous
   10 % : il fait seulement passer le code 6 de publiable à non publiable (ε = 10,72 %). Ce que C0
   ajoute : à la main, un incident de cadrage coûte 3 % des blocs d'une rafale de 31 s en 4K, et un
   cadrage plus large coûterait de la densité (§ 5.4, effet NOT RUN).

## 10. Ce que la prochaine séance doit filmer, par ordre de valeur

Toujours à la main, comme toutes les séances.

0. **La démonstration G elle-même** : un même signal 8-MR affiché, filmé en 3840 × 2160 puis en
   1920 × 1080 sur la même émission, sans changement de profil (ADR D10, KG). Pas possible à la
   prochaine séance : il faut d'abord le lot A3, la décision K4 et `registre_G.json` committés, puis
   le lot produit A5.
1. **La paire de K4 refaite** : F-r6 (4K, code 3, tenue 6) puis F-t3 (1080p, code 0, tenue 6),
   même fichier, cadrage plus large (§ 5.4), deux fois si possible pour voir si un incident de la
   main revient (HYPOTHÈSE de conduite).
2. **F-m5 et F-z5** (2560 × 1440, codes 1 et 0, tenue 8) et **A-d5** : branche (ii) de K4, P2,
   ancres R2 du registre de G.
3. **F-r1-c0** (4K, code 1, tenue 8) : K2 aux facteurs ÷1,5, ÷2, ÷3, carte du flou, effet de la
   tenue en R1.
4. **F-m3** (1080p, code 1, tenue 8) : falaise directe au code 1 en R3.
5. **F-z3 plus longue** (au moins 40 s, CALCUL : 98 504 symboles à 173 par état et 15 états/s
   demandent environ 38 s sans perte) **ou un fichier de 16 Mio au plus** : pour un transfert
   complet à tenue 8.
6. **Cadrage dans le mode cible** : la capture de cadrage dans le mode de la rafale qui suit, et non
   en 1080p ; l'échelle de chaque prise publiée.
7. A-d1 (ancres R1), F-z6 et F-z6b (R5, synchronisation à 60 i/s), A-a2 (premier essai de la
   chrominance).

## 11. Limites

- **Main** : aucune comparaison entre rafales n'est faite « à pose égale ». K2, la paire de K4, la
  tenue 6 contre 8 et 60 contre 30 i/s opposent des prises à la main (§ 3, § 4, § 7) ; l'échelle
  de chaque prise est donnée. M3 (échelle par mode) : NON CONCLU. Écart à D5 : pas de support ;
  M4d : NOT RUN.
- **Une rafale par condition** : estimations ponctuelles ; les intervalles par états se recouvrent
  au labo.
- **Sélection « sans l'incident »** : règle géométrique (moins de 4 marqueurs ou jamais vu), rédigée
  après la localisation des pertes de F-r6 (`STATUS.md`, 19 h 20) ; elle retire 3 états du début de
  rafale (dont le rang 2, décodé) et 17 autour de l'incident. Ses débits gardent la cadence de toute
  la rafale, soit une majoration d'un facteur 622 / 602 (§ 7) ; à cadence réelle (facteur
  0,96785) : `k4/resume_k4.txt` § 2 bis. C'est une
  sensibilité, jamais un verdict.
- **GMI** : celle du produit vient de `ff1-run`, celle de l'égaliseur de `ff1-edge` (une cellule sur
  4) ; le gain de l'égaliseur est aussi donné à échantillon égal (T4) ; les GMI sans l'incident
  viennent de deux plages `ff1-edge` (`k4/pieces/`) ; celle du rejeu réduit sans l'incident n'est
  pas recalculée (NOT RUN).
- **Rejeu réduit** : courbe sRGB supposée, bruit d'un code, graine 1. La lecture K2 du labo est une
  adaptation.
- **NOT RUN** : étapes non filmées (§ 1.1) ; R2, R5 ; codes 1/4 et 1/6 ; t95 ; registre de G ;
  surcoût de la famille (8) ; verdict du labo à codes souples ; K12 (a) sur A-m3 ; effet de la
  fenêtre de cadrage proposée ; carte du flou sur F-r1-c0 ; résolution minimale M3 (pas de pose
  lointaine) ; M4d (aucune prise sur support) ; K13 (6) (A-a2 non filmée) ; K3 (tableau de calage
  du simulateur non produit, lot A7 ; données du labo de C0 disponibles) ; P7 à P17 et P19 (§ 8) ;
  GMI du rejeu réduit sans l'incident.
- **HYPOTHÈSES** : perte des états vus sur 3 marqueurs par défaut de perspective (explique mal une
  erreur dure de 30 %) ; lien entre bougé et pertes sur F-t3 (un seul état, cause non établie) ; lien entre état prolongé et changement de phase (coïncidence
  6 sur 6) ; modèle sténopé de l'échelle admise.
- **Bords cachés** de l'écran estimés à ± 10 à 15 px éq. 4K : les marges négatives sont
  approximatives.
- **Hors ligne** : aucun décodage de ce rapport n'est du temps réel au téléphone.
- **Provenance** : décodages du produit par le `vorqalux` figé de la séance (4cfddb1) ; rejeux par
  `ff1-labreplay` (sous-commande `ff1-edge` complétée d'une sortie `variantes_etats.csv` par l'agent
  ff1, 11 tests passés ; aucun test ne couvre encore la nouvelle sortie) ; outils du labo figés de
  la séance.

## Pièces

- `tableau.py` : `--extraire [--verifier-copies]` lit la séance (lecture seule) et écrit
  `seance/etapes.csv`, `seance/fast_decode.csv`, `seance/copies_E.csv`, `SHA256SUMS` ; sans option,
  il régénère `tableau.md` (T1 à T11) depuis les pièces du dépôt.
- `ff1/` : rejeux FF1 (`rejeu_ff1.sh`, `tableau_ff1.py`, `resume.txt`, CSV, `pieces/`).
- `labo/` : rejeux et analyses du labo (`rejeu_reduit.sh`, `tableau_labo.py`, `resume_labo.txt`,
  `alertes_phase.py`, sorties de `multirecepteurs.py`).
- `geometrie/` : bords, bougé, incident, règles (`bords.sh`, `geometrie.py`, `bouge.py`,
  `synthese.txt`).
- `k4/` : porte P1 (`k4.py`, `gmi_sans_incident.sh`, `verdict_k4.txt`, CSV).
- Hors dépôt (lecture seule) : `D:/dev/VORQALUX/work/lab/seanceC0-20261205/`,
  `D:/dev/VORQALUX/work/ff1/C0/<étape>-neq/`, copies `E:/VORQALUX_debord/seanceC0-20261205/`.
- Correspondance avec les noms du plan (lot A2) : `falaise_directe.sh` → `ff1/rejeu_ff1.sh` (rejeux
  `ff1-run` et `ff1-edge` des captures directes) et `ff1/tableau_ff1.py` (pertes et NET D5 par
  code) ; `validation_rejeu.py` (K2) → `ff1/tableau_ff1.py` (`k2.csv`, FF1), `labo/rejeu_reduit.sh`
  et `labo/tableau_labo.py` (volet labo) ; `tableau.py` et `SHA256SUMS` : mêmes noms. Le test
  d'identité « blocs et SHA-256 » : blocs et états par le rejeu en coset (`ff1/identite.csv`),
  SHA-256 par `fast-decode` (MESURE, `seance/fast_decode.csv`).

## Corrections après relecture

Deux relectures adverses ont relevé 29 constats. Chacun a été revérifié sur les pièces avant d'être
suivi. Les nombres nouveaux sont produits par `tableau.py` (T2 à T7, T10, T12) et `k4/k4.py`
(sélection `sans_incident_cadence_reelle`, `resume_k4.txt` § 2 bis). Aucun nombre existant n'a
changé ; `geometrie/regles.csv` a été régénéré par `geometrie/bouge.py` (seule l'étiquette des
trois lignes « support » change, devenue « bouge_main » ; les sept autres sorties de `bouge.py`
sont identiques octet pour octet au rejeu).

| n° | constat | gravité | suite donnée |
|---|---|---|---|
| 1 | K4 : perte de R3 sans égaliseur attribuée à la main | important | Vérifié (`geometrie/pertes_etats.csv` : 3 états à plus de 400 px éq. 4K/s, 0 bloc perdu sur 174). § 0, § 5.2 et § 7 : R1 franchi par l'incident de cadrage dû à la main ; R3 par un seul état, bougé PLAUSIBLE, cause non établie |
| 2 | Tenue 6 contre 8 et 60 contre 30 i/s : deux prises à la main non signalées | important | Vérifié (tranches recalculées : 24,98 % sur les 121 derniers états, T12). § 3 : échelles, étendue d'échelle, vitesse du centre ; effet de la tenue confondu avec le mouvement de la main |
| 3 | Plancher du labo sans les échelles ; échec de ÷2, σ = 0 contre A-d3 tu | important | Vérifié (`labo/validation_rejeu_resume.csv` : 18,4 %). § 4.2 et T6 : échelles des deux prises, classes de l'écart maximal, échec contre A-d3 |
| 4 | « Règle fixée sans regarder le décodage » invérifiable | important | Vérifié (`STATUS.md` 19 h 20 ; `ff1/incident_F-r6.csv` : rangs 0 à 2 retirés). § 3, § 7, § 11, en-têtes de `ff1/tableau_ff1.py`, `k4/gmi_sans_incident.sh`, `k4/verdict_k4.txt` : règle rédigée après la localisation ; 3 états du début de rafale et 17 autour de l'incident |
| 5 | NET D5 le plus haut donné seulement avec la sélection après coup | important | Vérifié (`ff1/codes.csv` : 1 932,5 Kio/s au code 5, ε = 8,48 %). § 9, question 3 |
| 6 | Comparaison 4K code 3 contre 1080p code 0 des états à 3 marqueurs | mineur | Vérifié (T12 : rangs 0, 1 et 224 à 58 / 58 au code 0 ; 7 états de l'incident à 0 à tous les codes, erreur dure 0,2594 à 0,3240). § 5.3 ; l'HYPOTHÈSE reste non testée |
| 7 | « et non 9 » : `STATUS.md` comptait 2 + 9 = 11 | mineur | Vérifié (`STATUS.md` 19 h 20, constat (1)). § 0, § 2, § 5.3, `geometrie/synthese.txt` |
| 8 | `synthese.txt` et `regles.csv` recommandent encore un support fixe | mineur | Vérifié. Note en tête de `synthese.txt`, points a et d reformulés pour la main ; étiquette « bouge_main » dans `bouge.py` et `regles.csv` |
| 9 | Gain de l'égaliseur à échantillons différents | mineur | Vérifié (`ff1/captures.csv` : 0,9230 / 0,7874 = 1,172). T4 donne les deux gains ; § 3 et P18 : 1,172 à 1,177, à la limite haute de la plage |
| 10 | Débits « sans l'incident » à la cadence de toute la rafale | mineur | Vérifié et complété : même programme à cadence réelle, D(R1) 1 436,3 (émulé), +33,6 % ; la règle de D3 (8) choisit alors p = 4, k = 1 (D(R1) 1 451,0) ; code 6 : 1 927,5. `k4/k4.py`, § 7, § 9 |
| 11 | P5 concorde par construction | mineur | Vérifié. § 8 et T10 : seul le seuil ε ≤ 10 % est testé (ε = 8,19 %) |
| 12 | 81,7 % compare des symboles stockés à des symboles neufs | mineur | Vérifié. § 2 et T2 : borne 466 × 173 = 80 618 < 98 504 |
| 13 | T4 mêle deux unités d'échelle ; 0,5204 étiqueté MESURE | mineur | Vérifié. T4 : colonne éq. 4K et nature ; § 4.1 : 0,5204 est un REJEU |
| 14 | Étendue d'échelle et « 6 sur 6 » imprécis | mineur | Vérifié (le cadrage est exclu parce que ses bords ne sont pas mesurés, brut supprimé ; 4 plages, 8 bornes). § 5.2 et § 6.3 |
| 15 | Égaliseur : 2 états de F-r6 hors du rejeu `ff1-edge` | mineur | Vérifié (`ff1/identite.csv` : 2 états, 118 blocs). § 1.3 |
| 16 | P7 à P17 et P19 ni confrontées ni NOT RUN | important | Vérifié. § 8 et T10 : une ligne par prédiction, NOT RUN avec sa cause |
| 17 | Mention D5 absente ; écart à D5 et M4d non écrits | important | Vérifié. En-tête du rapport, § 3, § 9.1, § 11, `tableau.md` (en-tête et T3) |
| 18 | « Un seul état bougé » de F-t3 donné comme un fait | important | Vérifié (même preuve que le n° 1 ; état vu sur 4 marqueurs). § 0, § 7, `k4/verdict_k4.txt` § 2, 4 et 5 ; verdict K4 inchangé |
| 19 | GMI de toute la capture sur la ligne « sans l'incident » | mineur | Vérifié. § 3 et T3 : 0,7956 / 0,9323 ; GMI du rejeu réduit sans l'incident non recalculée (§ 4.1, T5, NOT RUN) |
| 20 | eᵢ = Dᵢ / R\*ᵢ non publié | mineur | Fait : T4 et § 3 (eᵢ de 0,573 à 1,043) |
| 21 | R5 sans décision écrite ; 466 / 465 états de F-z3b | mineur | § 3 et T7 : décision R5 reportée ; état surnuméraire expliqué selon `synthese.txt` (point e), explication non revérifiée |
| 22 | K3 et K13 (6) absents | mineur | Vérifié (plan § 3.4). § 11 : NOT RUN avec leur cause |
| 23 | M3 appelé « champ par mode » | mineur | Vérifié (ADR D6). § 0, § 5.1, § 11 : échelle par mode NON CONCLU, résolution minimale NOT RUN |
| 24 | « C0 ne change pas le plafond » | mineur | Vérifié (directive). § 9, question 3 reformulée |
| 25 | « Égaliseur aux deux récepteurs » | mineur | Vérifié (ADR, KG). § 7 et `k4/verdict_k4.txt` : « en R1 et en R3 » |
| 26 | Rattachement au lot A16 ambigu | mineur | Vérifié (plan, A16). § 7 et `k4/verdict_k4.txt` : révision de l'ADR 0013 après C0 (points laissés ouverts) |
| 27 | Noms des scripts du plan ; SHA-256 du test d'identité | mineur | § Pièces : correspondance plan → pièce ; § 1.3 : SHA-256 par `fast-decode` |
| 28 | Aucun test ne couvre `variantes_etats.csv` de `ff1-edge` | mineur | Non traité ici : la caisse `crates/fast/labreplay` est réservée à l'agent ff1. Signalé en § 11 (provenance) ; à faire par l'agent ff1 ou l'orchestrateur |
| 29 | `Cargo.lock` et `*.stackdump` dans l'arbre | mineur | Vérifié à la fin de cette correction : ni `crates/fast/labreplay/Cargo.lock` ni `*.stackdump` à la racine. Pour l'orchestrateur : commit par chemins précis, sans les fichiers d'un autre lot |

## Note du 2026-12-07 : pièces et tiret cadratin

Le 2026-12-07, par délégation du propriétaire, le caractère U+2014 (tiret cadratin) a été remplacé par
un trait d'union dans les pièces texte de `data/c0_calage/` : cinq sorties texte (`ff1/resume.txt`,
`geometrie/resume.txt`, `geometrie/synthese.txt`, `k4/resume_k4.txt`, `labo/alertes_resume.txt`),
les sorties de `multirecepteurs.py` (`labo/multirecepteurs_d.md`, `_m.md`, `_md.md`), `tableau.md` et
les scripts qui les écrivent, de sorte que chaque sortie reste celle de son script : `tableau.py`
régénère `tableau.md` identique à l'octet (TEST du 2026-12-07). Les pièces ne diffèrent des
originales que par ce caractère ; les originales restent dans l'historique du dépôt (commit
`c694979` et antérieurs). `SHA256SUMS`, qui ne porte que sur les bruts `luma.raw`, n'est pas concerné.
