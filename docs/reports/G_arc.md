# REC-G-14 et REC-G-23 : recalage des règles suivant l'arc (DIAGNOSTIC)

Pièces : `docs/reports/data/g_arc_20261209/` (les chemins de rustines, `scripts/` et `sorties/` de
cette note s'y lisent ; `SHA256SUMS.txt` y couvre les pièces telles que versées, pas cette note).

Note de DIAGNOSTIC du 2026-12-09, postérieure aux mesures : verdict de la séance G (commit `ec2a81c`)
et décodeur de production inchangés ; variante = rustine de la copie de DIAGNOSTIC, sur la machine de
calcul. Étiquettes : **DIAGNOSTIC**, **CALCUL**, **HYPOTHÈSE**, **NOT RUN**. `<travail>` = dossier de
l'enquête G ; « sans » = front du produit ; « arc » = variante ; 0,95 = seuil du produit.

## 1. Variante (figée avant tout décodage comparatif)

- `rustine.patch` (diff contre `<travail>/arc/src_depart`, sources de REC-G-21), SHA-256
  `5a7261b914971e7b0acf7939c77623b9783fd23995f1be642371431e9ba4ced2`, figée le 2026-12-09 à 13:12:53
  avec les scripts de lot et de résumé (`sorties/variante_figee.txt`). Seul essai préalable : GC-E1,
  hors comparaisons, PASS (déclaratif, sans pièce). Écrits après le figeage : `a_prise.sh`, `a_prise_resume.py`.
- `VQ_DIAG_RULER_ARC` (dans `read_rulers`, même échantillonnage que le front : mêmes bandes, trois
  points par bande, même homographie) : par image et par côté, une rangée de règle sur deux ; pour
  chaque décalage horizontal de -4 à +4 px écran au pas de 0,5, amplitude = somme sur les 6 bits de
  |bande paire - bande impaire| ; par dixième de hauteur, décalage d'amplitude maximale affiné par une
  parabole ; ajustement d(t) = a + b t + c t² (moindres carrés pondérés, puis second ajustement sans
  les tranches à plus de 1 px) ; chaque rangée est lue décalée de d(t) (borné à ±4 px).
  `VQ_DIAG_ARC_DUMP` : vidage par image des coefficients et des décalages par tranche.
- Corrige : un décalage HORIZONTAL de lecture variable selon la hauteur, estimé sur chaque image
  sans mémoire. Ne corrige pas : décalage vertical, autres déformations, phase sous-pixel (H4),
  bruit ; ne touche ni le seuil de pureté ni la lecture des cellules.
- Construction hors ligne, `--locked`, aucun avertissement : `vorqalux` `f6572d17…`,
  `ff1-labreplay` `c2c6d348…` (`sorties/construction.txt`).

## 2. Contrôles (DIAGNOSTIC, `sorties/controle_identite.txt`)

| Contrôle (aucune variable) | Résultat |
|---|---|
| fast-decode GC-E5p, binaire de la variante, contre la référence de l'étude de pureté (= MESURE) | `codes.csv`, `types.csv`, `progression.csv` identiques à l'octet ; durées et chemins seuls différents |
| ff1-run F-r3 contre la sortie stockée de l'étude de pureté | 13 fichiers identiques à l'octet (`observations.csv`, `states.csv`, `gmi.csv`…) ; `verdict.json` ne diffère que par le texte du chemin du rapport comparé (`<travail>/arc/../purete/…` contre `<travail>/purete/…`, même dossier) ; durées |
| Rejeux avec la variante (5) | `fast_decode` identique sur tous les états comparés (1 081 à 1 161) ; 0 charge fausse ; 0 bloc réel en désaccord ; 0 observation plus proche d'un voisin (`sorties/resume_rangees/ff1_verdicts.csv`) |
| `a_prise.sh` (GC-E1 en nouvelle prise) | « sans » : empreintes de la MESURE ; « arc » : même résultat que l'essai (`sorties/controle_a_prise.txt`) |

Décodages « sans » : ceux de l'étude de pureté (`<travail>/purete/runs`, identité à la MESURE établie).

## 3. L'arc trouvé (DIAGNOSTIC, `sorties/resume/arc_profils.csv`)

Médiane par image du décalage par dixième de hauteur (px écran, haut → bas), à comparer à E2
(enquête double distance, § 12, autre échantillonnage, une image sur 45) :

| Prise, règle | Variante (10 tranches) | E2, mi-hauteur |
|---|---|---|
| GC-E5 gauche | +1,0 +1,7 +2,2 +2,5 +2,7 +2,7 +2,5 +2,2 +1,7 +1,2 | +2,5 |
| GC-E5 droite | -0,4 -1,0 -1,4 -1,8 -2,0 -2,0 -1,9 -1,6 -1,2 -0,7 | -2,0 |
| GC-E5p gauche / droite | -0,9 … -1,4 … -0,8 / -0,4 … -1,5 … -0,4 | -1,0 à -1,5 / -1,5 |
| GC-E4 gauche / droite | +0,2 … +1,8 … +0,2 / -0,5 … -2,0 … -0,5 | +1,5 / -2,0 |

La variante retrouve l'arc de E2 avec l'échantillonnage du front. Sur GC-E3 et GA-E3, le profil de
gauche a une autre forme (GC-E3 : -1,1, +0,1 à mi-hauteur, -1,4) ; E2 n'a pas mesuré ces prises ; non
expliqué.

## 4. REC-G-14 : seuil du produit (0,95), avec et sans la variante (DIAGNOSTIC, `sorties/resume/`)

| Prise | Sans : statut ; rangées propres ; `c8:0` perdus / 1 086 | Arc | Recalage par image (§ 8 de l'enquête, rappel) |
|---|---|---|---|
| GC-E5 | INCOMPLETE 0 / 2 chunks ; 0,398 ; 622 | INCOMPLETE 0 / 2 ; 0,556 ; 495 | INCOMPLETE 1 / 2 ; 0,577 ; 312 |
| GC-E5p | PASS, 43,0 s ; 0,757 ; 40 | PASS, 41,4 s ; 0,794 ; 0 | PASS, 41,4 s ; 0,794 ; 0 |
| GC-E4 | PASS ; 0,907 ; 0 (sur 1 089) | PASS ; 0,911 ; 0 | NOT RUN |

Autres types inchangés ; 0 CRC faux partout. Hors des images à cheval (fenêtre 0,4-0,6 de la phase, méthode de l'étude
de pureté, `phase.csv`), GC-E5 passe de 0,456 à 0,636 de rangées propres (0,9996 au seuil 0,70),
GC-E5p de 0,904 à 0,948.

Par dixième de hauteur (contrôle de relecture, POSTÉRIEUR au figeage, vidages par rangée de GC-E5
à 0,95 ; le recalage par image a été refait avec le binaire de la variante et redonne 0,577 et 312) :
part des rangées propres ; décalage appliqué à gauche / à droite (px écran).

| Dixième | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | Total |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Sans | 0,188 | 0,386 | 0,471 | 0,428 | 0,386 | 0,384 | 0,418 | 0,468 | 0,487 | 0,373 | 0,398 |
| Arc d'amplitude | 0,575 | 0,596 | 0,589 | 0,585 | 0,574 | 0,551 | 0,545 | 0,532 | 0,516 | 0,495 | 0,556 |
| Par image (constant, +2,0 / -1,5) | 0,375 | 0,585 | 0,663 | 0,651 | 0,615 | 0,618 | 0,631 | 0,631 | 0,591 | 0,416 | 0,577 |

L'arc gagne aux extrémités (dixièmes 0 et 9, où il décale MOINS que le décalage constant : +1,0 /
-0,4) et perd des dixièmes 2 à 8 (où il décale PLUS : +2,2 à +2,7 / -1,4 à -2,0), des deux côtés.
L'estimation est stable selon son critère (écart tranche - courbe p90 0,20 / 0,06 px, contrôle de
relecture) : l'écart 495 contre 312 vient du profil de décalage, pas de la construction.

**Réponse (DIAGNOSTIC, CALCUL) : non tranché.** Montré : un recalage horizontal estimé par MAXIMUM
D'AMPLITUDE, constant (0,577 ; 312) ou suivant l'arc (0,556 ; 495), ne rétablit pas GC-E5 ; même
correction appliquée aux deux prises, l'écart de rangées propres passe de 0,359 à 0,238. Le recalage
horizontal en général : non établi (voir la seconde variante, § 6). HYPOTHÈSE principale : le maximum
d'amplitude n'est pas l'optimum de pureté (décalage surestimé en valeur absolue au milieu de la
règle). Autres HYPOTHÈSES non départagées : repliement H4, amplitude perdue, déformation non
horizontale.

## 5. REC-G-23 : variante et seuil de pureté (DIAGNOSTIC, CALCUL, `apport.csv`, `etats_en_baisse.csv`)

Part de l'apport du seuil 0,70 obtenue par la variante seule = (sans 0,95 - arc 0,95) / (sans 0,95 -
sans 0,70), sur les blocs perdus d'un type ou sur les rangées propres.

| Prise, grandeur | Sans 0,95 | Sans 0,70 | Arc 0,95 | Arc 0,70 | Part de l'apport par la variante seule |
|---|---|---|---|---|---|
| GC-E5 `c8:0` perdus | 622 | 0 | 495 | 0 | 20 % |
| GC-E5 rangées propres | 0,398 | 0,898 | 0,556 | 0,899 | 31 % |
| GC-E5p `c8:0` perdus | 40 | 0 | 0 | 0 | 100 % |
| GC-E3 `c2:2` perdus / 13 020 | 4 700 | 4 064 | 4 646 | 4 057 | 8 % |
| GC-E3 rangées propres | 0,935 | 1,000 | 0,934 | 1,000 | -1 % |
| GA-E3 `c2:3` perdus / 39 884 | 34 757 | 25 321 | 34 766 | 25 485 | 0 % |
| GA-E3 rangées propres ; fichier (s) | 0,784 ; 33,7 | 0,968 ; 18,5 | 0,782 ; 34,1 | 0,964 ; 18,9 | -1 % |

Pertes locales contre « sans 0,95 » (états en baisse, blocs) : voir le tableau du § 6 ; sans 0,70 :
GC-E3 `c2:2` 4 (8), 644 blocs gagnés dans 127 états ; arc 0,70 : 3 (5), 648 dans 128 ; GA-E3 1 (4).

**Réponse (DIAGNOSTIC, CALCUL) : non tranché pour le recalage en général ;** pour CETTE variante,
la part de l'apport du seuil bas est de 20 % des `c8:0` et 31 % des rangées propres sur GC-E5 (fichier
non reconstruit), 100 % sur GC-E5p ; variante plus seuil 0,70 égalent le seuil seul. Types denses :
aucun apport au solde et des pertes locales (49 états, 134 blocs sur GC-E3 `c2:2` ; 24 et 48 sur
GA-E3). Ce coût n'est pas propre à l'arc : tout recalage par maximum d'amplitude l'a, et le
décalage par image fait pire sur GC-E3 (contrôle de relecture, postérieur au figeage : `c2:2` 5 002
perdus, 79 états en baisse (346 blocs), solde -302 blocs, contre +54 pour l'arc) ; le classement arc
/ image s'inverse donc entre GC-E5 (image meilleure) et GC-E3 (arc meilleur). La mesure voit des
états qui perdent des blocs quand l'entrée du front change ; pourquoi : non établi (HYPOTHÈSE : types
à la limite de leur code, 31 à 36 % et 64 à 87 % de pertes). Le profil d'arc de GC-E3 et GA-E3
(gauche négatif aux extrémités, proche de 0 au milieu) est un autre motif que l'arc de E2 : non
expliqué.

Instrument par rangée (REC-G-21) sur les rejeux avec la variante (`sorties/resume_rangees/`) : parts
de rangées mêlées semblables à celles sans variante ; GC-E5 `c8:0` : 45 258 rangées admises contre
33 049, 0 mêlée ; ff1-run : 3 états incohérents contre 14.

## 6. Seconde variante, figée le 2026-12-09 à 14:49:35 (DIAGNOSTIC, `sorties2/`)

- `rustine2.patch` (diff contre `<travail>/arc2/src_depart` = sources de la première variante),
  SHA-256 `a4531cc98fdb42f43d3fd77e751a8e4b423cc6ed4882f24ad078a5b0abcb243f`, figée avec `b_lot.sh`,
  `b_decode.sh`, `b_oracle.py`, `b_resume.py` (`sorties2/variante_figee.txt`). Mise au point déclarée
  sur GC-E1 seulement : la première écriture de la forme (ii) donnait 0,730 de rangées propres
  (0,847 sans) en choisissant les bords des plateaux saturés ; corrigée (milieu du plateau), 0,8455.
  Écrits APRÈS le figeage : `b_ff1run.sh`, `b_prise.sh`, `b_prise_resume.py`.
- La lecture des règles du produit devient un cœur paramétré par un décalage par côté et par
  ordonnée. Mesure `VQ_DIAG_PUR_SWEEP` : sur chaque image (toutes, sans sous-échantillonnage), lecture
  refaite pour 33 décalages constants (-4 à +4 px écran, pas 0,25) appliqués à TOUTE l'image, gains
  sur une copie de la mémoire ; rangées dont la pureté de chaque côté atteint 0,95, par dixième.
- Forme (i), « profil fixe a posteriori » (appelée « oracle » dans les scripts ; `VQ_DIAG_RULER_PROFILE`) :
  optimum par dixième du balayage cumulé sur la capture (milieu du plateau à 0,5 %), interpolé ; fixé
  a posteriori, ni une méthode ni un plafond.
- Forme (ii) (`VQ_DIAG_RULER_PUR`) : par image, même balayage sur l'image seule ; par côté et dixième,
  décalage qui maximise les rangées pures (milieu du plateau à 5 %) ; ajustement quadratique comme
  l'arc. Choisie plutôt que l'arc d'amplitude ramené par un rapport, parce que ce rapport aurait été
  mesuré sur ces mêmes captures et parce que le critère est la grandeur visée. Coût : décodage
  environ deux fois plus long. Réglages (milieu de plateau, 5 %, 4 rangées) choisis sur une prise de
  près, non éprouvés ailleurs.
- Contrôles (`sorties2/controles.txt`) : sans variable, fast-decode GC-E5p = MESURE à l'octet, ff1-run
  F-r3 comme au § 2 ; balayage seul : `codes.csv`, `types.csv`, `progression.csv` identiques au
  produit sur les 5 prises (`passivite.txt`).

**Arc de pureté (DIAGNOSTIC, `resume_b/arc_purete.csv`).** GC-E5 à gauche : optimum +2,75 à +3,5
px sur les dixièmes 0 à 7 et 9 (+0,6 au dixième 8, plateau double) contre +1,0 à +2,7 pour l'arc
d'amplitude ; à droite -1,5 au milieu contre -2,0 (rapport 0,73 à 0,75). Mais la part pure varie peu entre
les deux au milieu (dixième 4 : 0,717 à l'arc d'amplitude, 0,723 à l'optimum, 0,643 à 0) ; l'écart
est fort aux extrémités (dixième 0 : 0,392 contre 0,600). GC-E5p : optimums -0,9 à -1,9 / +0,1 à
-1,25, à moins de 0,005 près de la part pure de l'arc d'amplitude au milieu. GC-E3, GA-E3, GC-E4 :
plateaux larges (GC-E4 droite, dixièmes 2 à 7 : 0,912 de -4 à +1 px) : l'optimum n'y est pas défini.
L'HYPOTHÈSE du § 4 (amplitude surestimée) ne se vérifie qu'à droite de GC-E5 ; limite : un décalage
constant sur toute l'image ne dit pas ce que donne un profil.

**Décodages au seuil 0,95 (DIAGNOSTIC, `resume_b/prises.csv`, `types.csv`, `etats_en_baisse.csv`).**
« Image » = décalage constant par image au maximum d'amplitude, refait avec ce binaire.

| Prise : statut ; rangées propres ; perdus | Sans | Arc d'amplitude | Image | Profil fixe (i) | Forme (ii) |
|---|---|---|---|---|---|
| GC-E5 : `c8:0` / 1 086 | INCOMPLETE ; 0,398 ; 622 | INCOMPLETE ; 0,556 ; 495 | INCOMPLETE 1/2 ; 0,577 ; 312 | INCOMPLETE ; 0,532 ; 368 | **PASS, 52,8 s ; 0,566 ; 203** |
| GC-E5p : `c8:0` | PASS ; 0,757 ; 40 | PASS ; 0,794 ; 0 | PASS ; 0,794 ; 0 | PASS ; 0,789 ; 0 | PASS ; 0,770 ; 0 |
| GC-E3 : `c2:2` / 13 020 (solde local) | 0,935 ; 4 700 | 0,934 ; 4 646 (+54) | 0,935 ; 5 002 (-302) | 0,908 ; 7 354 (-2 654) | 0,934 ; 4 703 (-3) |
| GA-E3 : `c2:3` / 39 884 ; `c2:0` / 23 490 | 0,784 ; 34 757 ; 0 | 0,782 ; 34 766 ; 0 | 0,781 ; 34 800 ; 0 | 0,711 ; 37 420 ; 0 | 0,744 ; 35 367 ; **1 319** |

0 CRC faux partout ; fichier reconstruit sur toutes les prises sauf GC-E5 sans, arc, image, profil fixe.
États en baisse (blocs) contre « sans 0,95 » : GC-E5 `c8:0` 6 (14), 0, 1 (3), 11 (33) ; GC-E3 `c2:2`
49 (134), 79 (346), 143 (2 663), 51 (145) ; GA-E3 `c2:3` 24 (48), 27 (61), 80 (2 721), 42 (675) et
`c2:0` 23 (1 319) pour la forme (ii). Seuil 0,70 : GC-E5 et GC-E5p 0 perdu partout sauf forme (ii)
sur GC-E5 (6) ; GC-E3 `c2:2` 4 057 à 4 073 (4 064 sans) ; GA-E3 `c2:3` 25 321 (sans), 25 485, 25 615, 25 762,
27 177 (forme (ii), rangées propres 0,944 contre 0,968). Rejeu ff1-run de GC-E5, forme (ii), 0,95
(postérieur aux décodages, `ff1run_pur_GC-E5.txt`) : 0 charge fausse, 0 bloc réel en désaccord,
`fast_decode` identique sur 1 121 états, 0 observation plus proche d'un voisin, 3 états incohérents
(14 sans variante, code 6 dans les deux cas) ; ce rejeu ne compte PAS les rangées mêlées admises
(instrument par rangée non activé) : leur coût éventuel est inclus, non isolé, dans les 11 états (33
blocs) en baisse.

**Décalages retenus par la forme (ii) (`resume_b/pur_profils.csv`, médianes par image).** GC-E5 à
gauche : +2,6 en haut puis +0,9 à +1,4 au milieu ; à droite -0,25 à -1,4, puis +0,75 à +0,9 en bas ;
dixièmes ignorés (sans estimation, courbe extrapolée) dans 111 à 335 images sur 1 742. C'est loin de
l'arc d'amplitude (+2,7 au milieu) ET de l'arc de pureté cumulé (+2,75 à +3,5) : le gain de la forme
(ii) ne s'explique donc PAS par « suivre l'optimum de pureté » ; mécanisme non établi (HYPOTHÈSES :
adaptation image par image ; règle du milieu de plateau).

**GA-E3 (contrôle de relecture sur pièces, postérieur, `etats.csv`).** Les 23 états `c2:0` sont perdus
par EFFACEMENT : 11 ne sont plus vus du tout, les 12 autres gardent 1,1 à 62 % des cellules observées
sans la variante (médiane 16 %), 0 CRC faux. Les pertes `c2:3` (42 états, 675 blocs) ont lieu à
couverture inchangée (médiane 0,995) : rangées mêlées admises, HYPOTHÈSE possible ; rejeu avec
l'instrument par rangée : NOT RUN. À gauche, dixièmes 0 à 2 ignorés dans 397 images sur 1 622.

**Réponses (DIAGNOSTIC, CALCUL).**
- GC-E5 au seuil du produit : avec le profil fixe, non (368 perdus) ; avec la forme (ii), OUI dans ce
  diagnostic (fichier au SHA-256 attendu, 203 `c8:0` perdus, 67 % de l'apport du seuil bas en blocs,
  34 % en rangées propres ; une exécution d'une prise, reproduite à l'octet par le relecteur).
  REC-G-14 : cette forme suffit ici à reconstruire GC-E5, pas à combler l'écart avec GC-E5p (0,566
  contre 0,770 ; 203 perdus contre 0) ; comme elle ne suit pas l'optimum de pureté, ce n'est pas une
  confirmation de H1 ; mécanisme et cause du reste : non établis.
- Le profil fixe a posteriori n'est pas un plafond (moins bon que la forme (ii) sur GC-E5, très
  coûteux sur GC-E3 et GA-E3) ; explication, HYPOTHÈSE : le balayage à décalage constant ne prédit pas
  l'effet d'un profil, et ses plateaux larges donnent des décalages arbitraires de près (sauts d'un
  dixième à l'autre dans `profils_oracle.txt`). Ce qu'il y a à gagner au mieux : NOT RUN.
- REC-G-23 : la forme (ii) ne rend pas le seuil bas inutile (203 contre 0 perdus) et le seuil bas y
  gagne moins (6 perdus à 0,70 contre 0). Sur les types denses, elle est neutre sur GC-E3 (-3) mais
  coûteuse sur GA-E3 (-610 `c2:3`, et 1 319 blocs `c2:0` perdus alors que le type était entièrement
  décodé ; 1 856 de plus perdus à 0,70) : pas utilisable telle quelle de près. Cause non établie
  (HYPOTHÈSE : plateaux saturés, lecture déplacée sans gain de pureté ; rejeu ff1-run : NOT RUN).

## 7. Mode d'emploi pour une nouvelle prise (commande unique)

`TRAVAIL=<travail> <travail>/arc2/scripts/b_prise.sh <nom> <dossier de capture> <fichier émis> ref 0.70`
(`TRAVAIL` obligatoire ; `ORACLE=1` ajoute le balayage et le profil fixe a posteriori ; `OPTIONS`, `FILS`). Par
seuil : fast-decode `--neighbor-eq` sans recalage, arc d'amplitude, décalage par image, forme (ii) ;
sorties dans `<travail>/arc2/prises/<nom>/` (`resume.csv`, `etats_en_baisse.csv`, `journal.txt`).
Essayé sur GC-E1 : « sans » = MESURE, 4 formes PASS (`sorties2/controles.txt`). 0,6 min par décodage
pour 570 images (1,8 pour la forme (ii)), 2 à 9 min pour 1 700. Rejeu : `b_ff1run.sh`.

## 8. Limites et NOT RUN

- Une prise par condition, téléphone tenu à la main, aucune répétition ; décisions sur un seul
  passage par prise. Valeurs souples non mesurées ; pertes locales comptées, pas expliquées.
- NOT RUN : rejeux ff1-run des formes (i) et (ii) hors GC-E5 0,95 (dont GA-E3) ; GC-E4 décodée avec
  les formes (i) et (ii) ; optimum par image et par côté (vrai plafond) ; mémoire entre images ;
  recalage par les pilotes ; transplantation ; préfiltre (H4).
- Coût : première variante 50 min ; seconde environ 70 min (balayage 18, décodages 36, rejeu 11, essais 5).

## 9. Pièces et corrections après relecture adverse (2026-12-09)

`rustine.patch`, `rustine2.patch` ; `scripts/`, `scripts2/` (`TRAVAIL`, `DONNEES`, `FICHIERS`, `CHAINE`
obligatoires) ; `sorties/`, `sorties2/` ; `SHA256SUMS.txt` ; sur la machine de calcul : rapports,
vidages, sources, binaires. Corrections : B1, B2, I1 → § 4 ; I2 → § 3, § 5 ; I3 → réponses « non
tranché » ; M1 à M5 → § 1, § 5, § 8 ; seconde passe → § 6 (décalages retenus, effacement GA-E3, rejeu sans instrument, profil fixe) ; apports du relecteur cités comme contrôles de relecture ;
seconde variante (§ 6) d'après la section 5 de la relecture.
