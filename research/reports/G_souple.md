# Préalable de REC-G-22 : contamination des valeurs souples, et pondération par la pureté (DIAGNOSTIC)

Pièces : `research/reports/data/g_souple_20261209/` (les chemins de rustines, de scripts et de `sorties/` de
cette note s'y lisent ; `SHA256SUMS.txt` y couvre les pièces telles que versées, pas cette note).

Note de DIAGNOSTIC du 2026-12-09, corrigée après relecture adverse et complétée par les contrôles B1 et
B2 : verdict de la séance G (commit `ec2a81c`) et décodeur de production inchangés ; rustines de copies
de DIAGNOSTIC, sur la machine de calcul. Étiquettes : **DIAGNOSTIC**, **CALCUL**, **HYPOTHÈSE**, **NOT
RUN**. `<travail>` = dossier de l'enquête G ; « 0,95 » = seuil de pureté du produit.

## 1. Instrument (figé le 2026-12-09 à 18:27:11, avant tout décompte)

- `rustine.patch` (contre `<travail>/souple/src_depart` = sources de REC-G-21), SHA-256 `97c4aea3…`,
  figée avec `s_lot.sh`, `s_ff1run.sh` et `s_resume.py` (règles de mesure dans sa docstring ;
  `variante_figee.txt` ; preuve déclarative : empreintes et horodatages). Mise au point déclarée : un
  ff1-run sur les images 0 à 150 de GC-E1. La rustine ne touche que `ff1run.rs` ; `VQ_DIAG_SOUPLE`
  écrit : `souple_obs` (par rangée admise de chaque observation, valeurs SOUPLES du front par couple
  (bit de c, bit du voisin c ± 1 régénéré), compteurs durs de REC-G-21) ; `souple_etat_rangees` (par
  rangée de chaque état, LLR REMIS AU DÉCODEUR après combinaison, égaliseur et étalonnage figé commun :
  |LLR|, signes faux contre c, groupes par voisin, observations contributrices et leur pureté
  minimale) ; `souple_etats` (par état, dans l'ordre de décodage : erreurs brutes et égalisées, GMI,
  références, LLR des cellules codées, blocs, itérations, fenêtres RÉELLES de l'égaliseur et de
  l'étalonnage).
- Mélange souple contre un voisin v : moyennes mu_ab des valeurs y par couple (bit de c = a, bit de
  v = b), 8 cellules au moins par groupe ; A = mu_11 - mu_00 > 0 ; m_v = ((mu_01 - mu_00) + (mu_11 -
  mu_10)) / (2 A) : 0 pour une rangée de c seul, 1 pour une rangée de v (modèle linéaire). m* = max des
  deux voisins (biaisé vers le haut) ; la moyenne de m_p et m_s est sans biais pour (m_p + m_s) / 2, soit
  la MOITIÉ du mélange quand un seul voisin est en cause. Étrangère : amplitude contre c sous le quart
  de la médiane des rangées >= 0,95 du type, et m* < 0,5. Le bit du voisin vient de la sonde de REC-G-21
  (+/- 0,5 px écran, bit majoritaire) : m est mesuré EN UNITÉS DE LA SONDE, au plus rho fois le mélange
  vrai (rho = corrélation entre bit sondé et contenu du voisin sous l'empreinte, non mesurée).
- Voit : la position des valeurs souples entre c et c ± 1, l'échelle et le signe des LLR, la première
  grandeur qui diffère entre deux rejeux. Ne voit pas : un mélange avec c ± 2 ou autre (« étrangère »
  seulement), les LLR des sessions à un type (F-r3). Contrôle sans variable (F-r3) : 12 fichiers
  identiques à l'octet, les autres ne diffèrent que par un texte de chemin ou des durées.

## 2. Mesures (DIAGNOSTIC, `sorties/resume/`)

Quinze rejeux ff1-run `--neighbor-eq` : GC-E3 et GA-E3 aux seuils 0,95, 0,90 et 0,70 ; GC-E5, GC-E5p,
GC-E1 et F-r3 à 0,95 et 0,70 (72 min). Plancher (rangées >= 0,95) : m* moyen 0,006 à 0,012 sur les types
robustes de près, 0,016 à 0,029 sur les types de 2 px de près, 0,021 à 0,023 sur `c8:0` de GC-E5 et
GC-E5p ; moyennes de m_p et m_s <= 0,009 partout sur ces rangées.

**Mélange souple des rangées d'observation (m* moyen ; part à m* >= 0,10), rejeu au seuil 0,70.**

| Prise, type | >= 0,95 | 0,90-0,95 | 0,80-0,90 | 0,70-0,80 |
|---|---|---|---|---|
| GC-E3 `c2:2` | 0,027 ; 3,3 % | 0,110 ; 51 % | 0,199 ; 91 % | 0,351 ; 95 % (261) |
| GC-E3 `c8:0` | 0,006 ; 0 | 0,042 ; 1,1 % | 0,078 ; 27 % | 0,119 ; 69 % (136) |
| GA-E3 `c2:3` | 0,021 ; 0,3 % | 0,053 ; 4,2 % | 0,093 ; 42 % | 0,168 ; 98 % |
| GC-E1 `c2:2` | 0,029 ; 6,5 % | 0,121 ; 57 % | 0,201 ; 93 % | 0,239 ; 99 % |
| GC-E1 `c8:0` | 0,008 ; 0 | 0,056 ; 4,4 % | 0,115 ; 56 % | 0,152 ; 78 % |
| F-r3 `c2:3` | 0,016 ; 0,1 % | 0,090 ; 33 % | 0,147 ; 96 % | 0,202 ; 99,5 % |
| GC-E5 `c8:0` | 0,023 ; 1,1 % | 0,022 ; 1,2 % | 0,023 ; 1,2 % | 0,064 ; 17 % |
| GC-E5p `c8:0` | 0,021 ; 0,4 % | 0,023 ; 0,5 % | 0,029 ; 1,5 % | 0,064 ; 11 % |

Lecture (DIAGNOSTIC). De près, le mélange souple sondé croît régulièrement quand la pureté baisse, pour
tous les types : en 0,80-0,90, les rangées `c8:0`, toutes « nettes » au sens dur (REC-G-21), sont
mêlées en moyenne à 0,08 à 0,12 (27 à 56 % au-delà de 0,10), les `c4:3` à 0,073 (GC-E3, 7,5 %) et 0,074
(GC-E1). Les décisions dures ne le voyaient pas. Types de 2 px de GC-E5 et GC-E5p (erreur dure 0,41) :
m instables, non interprétés. Étrangères (`etrangeres.csv`) : au plus 1 rangée par bande sur GA-E3.
LLR par rangée d'état (`llr_etat_rangees.csv`, bande = pureté minimale des observations), GC-E3 `c2:2`
à 0,70, de >= 0,95 à 0,70-0,80 : |LLR| 3,29, 3,64, 3,36, 3,01 ; signes faux 10,0, 8,6, 10,3, 13,0 % ; m
sur les LLR 0,014 à 0,106 ; GA-E3 `c2:3` : m 0,014 à 0,075, signes faux 8,7 à 6,7 %.

## 3. Question (a) : les rangées « nettes » de `c8:0` de GC-E5 portent-elles un mélange souple ?

**Réponse (DIAGNOSTIC).** Au-dessus de 0,80 : pas de mélange au-dessus du bruit EN UNITÉS DE LA SONDE.
Les 60 024 rangées `c8:0` récupérées en 0,80-0,95 (rejeu 0,70, toutes nettes au sens dur) ont m* = 0,022
à 0,023 comme les rangées >= 0,95, m_p de 0,002 à 0,003 et m_s de -0,001 à -0,002. En 0,70-0,80 (2 378
rangées) : OUI, faible, avec c + 1 (m_s 0,048 ; 17 % à m* >= 0,10 ; |LLR| 4,70 contre 6,24, signes faux
2,5 % contre 0,4 %). GC-E5p de même. Au bas d'échelle, le seuil bas récupère surtout des rangées mal
lues mais non mêlées, comme le disait l'analyse de phase de l'étude de pureté (§ 4.3, indépendante).
Réserve de puissance : les voisins d'un `c8:0` du programme GC sont plus fins (`c2`, `c4`) et le front lit
la cellule de 8 px sur une empreinte plus large que la sonde : le mélange VRAI n'est pas borné ici
(borne = plancher / rho, rho non mesuré, probablement plus faible à double distance). La sonde a de la
puissance (0,078 à 0,115 sur `c8:0` de près ; m_s 0,048 en 0,70-0,80 sur GC-E5). Avec un plancher de
0,022 (0,006 de près), un mélange sondé de moins d'environ 5 % n'est pas séparé du bruit à GC-E5.

## 4. Question (b) : où les pertes locales de GC-E3 et GA-E3 deviennent-elles visibles ?

Règle figée (`s_resume.py`) : pour chaque état en baisse (décodés au seuil s < décodés à 0,95), PREMIÈRE
grandeur qui diffère entre les deux rejeux dans un ordre fixé : front (cellules et erreurs brutes),
égaliseur (erreurs égalisées), étalonnage (références, |LLR|, signes faux et LLR nuls des cellules
codées), sinon décodage. Règle d'ORDRE, pas de cause ni d'importance : une seule erreur de différence
désigne une étape (`etats_en_baisse_etapes.csv`). États en baisse (blocs) et première grandeur :
GC-E3 `c2:2` à 0,90, 13 (34) dont 12 « égaliseur » et 1 « front » ; à 0,70, 4 (8) dont 3 et 1 ; GA-E3
`c2:3` à 0,90, 7 (16), tous « front » ; à 0,70, 1 (4), « front ». Jamais « étalonnage » ni « décodage ».

**Ce qui est montré (DIAGNOSTIC, CALCUL).**
- GC-E3, 15 états sur 17 (« égaliseur ») : entrée de front identique aux deux seuils, valeurs souples
  comprises (799 rangées d'observation par état, mêmes sommes s0, s1, ss et mêmes erreurs : contrôle de
  la relecture, `<travail>/souple/relecture/`) ; fenêtres de même composition, dont les autres états
  portent plus de rangées nouvelles (433 à 493 contre 370 en moyenne à 0,90 ; 668 à 776 contre 632 à
  0,70 ; calcul postérieur au figeage). L'égaliseur sort MEILLEUR : erreurs égalisées en baisse dans
  les 15 états (de 70 à 322), GMI inchangée à 2e-4 près. Ce qui bouge est la sortie de l'étalonnage :
  |LLR| des cellules codées en baisse de 0,37 à 0,89 % dans 10 des 12 états à 0,90 (hausse de 0,56 et
  1,18 % dans 2), de 1,1 à 1,4 % dans les 3 états à 0,70 ; signes faux de -5,1 % à +5,1 % selon l'état.
  L'étalonnage apprend sur la même fenêtre que l'égaliseur : la règle ne sépare pas les deux.
  L'hypothèse de la première version (« les rangées mêlées des autres états contaminent
  l'apprentissage de l'égaliseur ») est CONTREDITE dans son sens.
- GA-E3, 8 cas (7 états ; 3909474083 aux deux seuils) : 4 états (3909473270, 278, 340, 500 ; 9 blocs)
  sont dégradés par leurs propres rangées nouvelles (75 à 82 rangées, signes faux +1,2 à +5,9 %, GMI
  -0,0007 à -0,0165). Les 4 autres cas (11 blocs) n'ont qu'une ou deux rangées changées sur environ
  1 600, une entrée égale ou meilleure et une GMI en HAUSSE (+0,00009 à +0,00025).
- La première version écartait le décodage à la limite parce que « chaque état en baisse a une entrée
  différente » : erreur de logique, une entrée différente est la CONDITION de cet aléa. Le critère
  pertinent est « l'entrée est-elle pire ? » : non pour 15 états de GC-E3 et 4 cas de GA-E3.

**Réponse.** La règle ne localise pas de cause. Selon le contrôle B1 (§ 6), ces pertes locales sont
compatibles avec l'aléa d'un décodage à la limite ; seuls 4 états de GA-E3 (9 blocs) ont une entrée dégradée par
leurs propres rangées nouvelles, et ils sont eux aussi sensibles à 1 % d'échelle.

## 5. Première réalisation de la pondération : rétrécissement vers 0,5 (figée le 2026-12-09 à 19:12:34)

Décidée sur les résultats provisoires des § 2 et 4 ; `rustine_poids.patch` (`f1b42e93…`), loi et critère
figés avant tout décodage comparé (`variante_figee_poids.txt`) ; mise au point : GC-E1 à 0,70.
- Ce qui a été RÉALISÉ (`VQ_DIAG_POIDS`, `assemble.rs`) n'est PAS une moyenne pondérée : rangées admises
  dès 0,70, poids w (nul sous 0,70, (p - 0,70) / 0,25, plein au-dessus de 0,95), chaque observation entre
  pour 0,5 + w (y - 0,5) et la somme est divisée par le NOMBRE d'observations. Une observation de poids
  presque nul divise par deux l'amplitude d'une cellule déjà vue par une bonne observation et la fait
  passer dans la classe « deux observations ou plus » de l'étalonnage ; la réduction s'applique avant
  l'égaliseur et l'étalonnage, pilotes compris.
- Critère : GC-E3 et GA-E3 sans état en baisse contre 0,95 ; GC-E5 reconstruit avec au plus les pertes
  `c8:0` du seuil 0,70 ; 0 charge fausse. Sans variable, GC-E5p identique à l'octet. Résultats : colonne
  « Réal. 1 » du tableau du § 7 ; rejeux ff1-run : 0 charge fausse, 0 écart de bloc réel (code 4 sur
  GC-E3 et GA-E3 par le seul rejeu en coset, comme au seuil 0,95).
- **Verdict : NON pour CETTE RÉALISATION seulement** ((2), (3) remplis ; (1) non : 12 états (22 blocs)
  sur GC-E3 `c2:2`, 2 (6) sur GA-E3) ; critère inatteignable (§ 6). La lecture « elle ne cible pas le
  mélange » est retirée ; la moyenne normalisée (§ 7) corrige l'essentiel de son retard sur 0,70.

## 6. Contrôle B1 : aléa de décodage à la limite (figé le 2026-12-09 à 20:25:33)

Variante et règle de lecture figées AVANT tout décodage (`variante_figee_echelle.txt`, docstring de
`e_resume.py`) ; aucune mise au point. `rustine_echelle.patch` (SHA-256 `207d17f9…`, contre les sources du
§ 5) : `VQ_DIAG_ECHELLE = f` multiplie les LLR des tables de l'étalonnage par f AVANT l'arrondi en
`i8` et la saturation (modèle par cases et repli gaussien) ; rien d'autre ne change. Référence au
seuil 0,95, variante inactive ; f = 0,99, 1,01, 0,995, 1,005 sur GC-E3 et GA-E3, 0,99 et 1,01 sur
GC-E2 ; même comptage état par état que pour les seuils. Contrôle sans variable (GC-E3) : `codes.csv`,
`types.csv`, `progression.csv` identiques à l'octet, décodés identiques dans les 1 161 états. 12 min.

| Prise, type | f = 0,99 | f = 1,01 | f = 0,995 | f = 1,005 | Seuil 0,90 | Seuil 0,70 |
|---|---|---|---|---|---|---|
| GC-E3 `c2:2` | 49 (67) ; -23 | 40 (51) ; +3 | 49 (59) ; -10 | 38 (48) ; 0 | 13 (34) | 4 (8) |
| GC-E3 `c2:3` | 3 (4) ; -4 | 1 (2) ; -2 | 2 (3) ; -2 | 1 (2) ; +1 | 0 | 0 |
| GA-E3 `c2:3` | 16 (24) ; -8 | 17 (24) ; +1 | 21 (29) ; -12 | 20 (30) ; -9 | 7 (16) | 1 (4) |

États en baisse (blocs perdus localement) ; solde global. `c4:3`, `c8:0`, `c2:0` et tout GC-E2 : 0.

**Lecture selon la règle figée (DIAGNOSTIC, `resume_echelle/lecture.csv`).** Une variation de 1 % de
l'échelle des LLR, à entrée identique, crée PLUS d'états en baisse que l'abaissement du seuil :
bruit à 1 % = 49 états (67 blocs) sur GC-E3 `c2:2`, 17 (24) sur GA-E3 `c2:3`. Les pertes locales des
seuils 0,90 et 0,70 sont toutes « dans le bruit » (rapports 0,06 à 0,67). Sur GC-E3 `c2:2`, 10 des 13
états en baisse à 0,90 et 3 des 4 à 0,70 changent aussi sous f = 0,99 ou 1,01 (107 états `c2:2` y
changent) ; sur GA-E3, les 7 états (y compris les 4 dont l'entrée est dégradée) changent aussi.
Les états qui perdent sous 1 % décodent à la limite (26,9 à 49,8 itérations par bloc en moyenne dans
la référence ; 60 blocs par état sur GC-E3, 59 sur GA-E3). Le bruit à 0,5 % est du même ordre qu'à 1 %
(49 (59) ; 21 (30)) : toute petite perturbation des LLR redistribue les succès, sans proportionnalité.
**Conclusion : les pertes locales de GC-E3 et de GA-E3 sont compatibles avec un aléa de décodage à
la limite ; cette mesure ne permet de les attribuer ni aux rangées ni à la pureté.**
Ce bruit (variation « 1 % » de `bruit.csv`) sert désormais de référence aux critères (§ 7).
- Rétrospectivement, en information seulement (verdicts rendus inchangés) : la variante de recalage
  gardée (NOTE_arc § 10), +6 blocs sur GC-E3 `c2:2` (7 états, 12 blocs), est dans ce bruit ; sur GC-E2
  (bruit 0 pour tous les types), ses +14 blocs `c4:3` (effacement d'un état) restent au-dessus. La
  réalisation 1 (§ 5) est dans le bruit contre 0,95, au-dessus contre 0,70 sur GA-E3 (176 états).

## 7. Contrôle B2 : pondération normalisée (figé le 2026-12-09 à 20:38:23, après B1, avant tout décodage B2)

`rustine_norme.patch` (SHA-256 `6d4868ae…`, contre les sources de B1), `n_resume.py` (critère),
`variante_figee_norme.txt` ; rustine écrite et construite pendant B1, avant ses résultats ; mise au
point : un passage du résumé sans décodage B2, corrigé une fois (verdict à vide « NON ÉTABLI »).
- `VQ_DIAG_POIDS_NORM` (avec admission dès 0,70) : cellule de données = somme des w y / somme des w sur
  les observations de poids w > 0 (même loi qu'au § 5), effectif `nobs` = nombre de ces observations ;
  aucune valeur ramenée vers 0,5. Pilotes : moyenne simple du produit sur les observations admises.
- Ce que voit l'apprentissage : l'égaliseur (moindres carrés sur pilotes et bourrage de sa fenêtre) et
  l'étalonnage (histogrammes par zone et classe d'effectif, pilotes et bourrage) voient des pilotes NON
  pondérés et NON réduits, ceux du seuil 0,70 ; le bourrage, cellule de données, en moyenne pondérée
  normalisée (non réduite) ; classe d'effectif des données = celle du seuil 0,70 (à la pureté 0,70 près).
- Critère écrit APRÈS B1, AVANT tout décodage B2, relatif au bruit B1 à 1 % : (1) GC-E3 et GA-E3, états
  en baisse et blocs perdus localement contre 0,95 dans le bruit ; (1b) blocs perdus <= ceux de 0,95 +
  bruit ; (2) GC-E5 PASS, `c8:0` perdus <= ceux de 0,70 ; (3) 0 charge fausse. Le seuil 0,70 seul remplit
  (1) et (1b) : lecture d'avance contre 0,70 (meilleure, équivalente, pire ; bruit global = max |solde|).

| Prise, type | Perdus 0,95 | 0,70 | Réal. 1 | Normalisée | Baisse contre 0,95 | Baisse contre 0,70 | Bruit B1 |
|---|---|---|---|---|---|---|---|
| GC-E5 `c8:0` | 622 (INCOMPLETE) | 0 | 0 | 0 (PASS, 41,4 s) | 0 | 0 | non mesuré |
| GC-E5p `c8:0` | 40 | 0 | 0 | 0 | 0 | 0 | non mesuré |
| GC-E3 `c2:2` | 4 700 | 4 064 | 4 165 | 4 062 | 6 (13) | 35 (48) | 49 (67) ; 23 |
| GC-E3 `c2:3` | 17 157 | 16 381 | 16 400 | 16 387 | 0 | 11 (19) | 3 (4) ; 4 |
| GA-E3 `c2:3` | 34 757 | 25 321 | 29 234 | 26 421 | 2 (2) | 122 (1 310) | 17 (24) ; 8 |

États en baisse (blocs) ; bruit B1 : états (blocs) ; bruit global. Réal. 1 : contre 0,95, 12 (22), 0 et 2
(6) ; contre 0,70, 65 (133), 16 (25) et 176 (3 941). GA-E3 normalisée : 18,9 s utiles (18,5 à 0,70).

**Verdict selon le critère : REMPLI** (`resume_norme/critere.txt`) : (1), (1b), (2) remplis ; (3) 0
charge fausse et 0 écart de bloc réel dans les 4 rejeux ff1-run, `fast-decode` identique sur tous les
états comparés (code 4 sur GC-E3 et GA-E3 par le seul rejeu en coset : 10 et 2 blocs). Contrôle sans
variable (GC-E3) identique à l'octet. **Lecture contre 0,70 (règle d'avance) :** GC-E3 `c2:2`
équivalente (4 062 contre 4 064) ; GC-E3 `c2:3` « pire » de 6 blocs pour un bruit global de 4 (à la
marge) ; GA-E3 `c2:3` nettement PIRE : 1 100 blocs de plus (bruit global 8). Ce que la mesure sépare : la
moyenne normalisée corrige l'essentiel du défaut de la première réalisation (GA-E3 : 26 421 perdus
contre 29 234), mais n'apporte rien au-delà du seuil 0,70 et perd sur GA-E3. HYPOTHÈSE : sur GA-E3,
les rangées de 0,70 à 0,95 portent une information utile que la pondération sous-estime face à une
observation plus pure (la moyenne simple du seuil 0,70 fait mieux). **REC-G-22 reste OUVERT** : une loi, une prise par
condition ; aucune des deux réalisations n'a montré d'apport sur le seuil 0,70.

## 8. Limites et NOT RUN

- Une prise par condition, téléphone tenu à la main ; une exécution par configuration (décodage
  déterministe : exécutions sans variable identiques à l'octet aux références sur F-r3, GC-E5p, GC-E3).
- m suppose un mélange linéaire ; sur les LLR (saturés) il n'est qu'un indicateur ; m* biaisé par le
  maximum ; plancher dépendant du rapport signal sur bruit ; unités de la sonde (§ 1).
- Fenêtre réelle reconstruite par miroir : composition, pas poids appris. Dans
  `fenetres_etats_en_baisse.csv`, `etats_fenetre` des lignes « autres (moyenne) » = NOMBRE d'états moyennés.
- Le bruit B1 est celui d'une perturbation de l'échelle des LLR, pas d'une répétition de prise ; il
  borne l'aléa du décodage, pas la variabilité optique.
- NOT RUN : seuil 0,80 ; GC-E4, GA-E1 ; B1 sur GC-E5, GC-E5p, GC-E1 et à 0,995 et 1,005 sur GC-E2 ; LLR
  de F-r3 ; information mutuelle par rangée ; séparation de l'égaliseur et de l'étalonnage (geler l'un,
  rejouer l'autre) ; autres lois de poids ; pondération sur GC-E1 et F-r3 ; analyse des vidages
  souples des rejeux pondérés ; répétitions de prise.
- Coût : lot initial environ 135 min ; B1 12 min ; B2 27 min ; constructions 3 min (budget 120 min de
  la suite). Verdict de la séance G inchangé : rien de ce lot n'est une mesure gelée.

## 9. Pièces

Rustines `rustine.patch`, `rustine_poids.patch`, `rustine_echelle.patch`, `rustine_norme.patch` ;
scripts `scripts/` (`s_*`), `scripts_poids/` (`p_*`), `scripts_echelle/` (`e_build.sh` sert aussi à B2,
`e_decode.sh`, `e_lot.sh`, `e_resume.py`), `scripts_norme/` (`n_decode.sh`, `n_ff1run.sh`, `n_lot.sh`,
`n_resume.py`), à variables obligatoires (`TRAVAIL`, `DONNEES`, `CHAINE`, `LOT`, `FICHIERS` selon le
script) ; `sorties/` : `variante_figee*.txt` (quatre figeages), `controle_identite.txt`,
`construction*.txt`, `journal*.txt`, `resume/`, `resume_poids/`, `resume_echelle/`, `resume_norme/` ;
`SHA256SUMS.txt`. Restent sur la machine de calcul (`<travail>/souple/`, `poids/`, `echelle/`, `norme/`) :
vidages (environ 2 Go), rapports de décodage, rejeux, sources, binaires.
