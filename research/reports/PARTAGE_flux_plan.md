# Partage du flux entre voies robustes et voies rapides : plan d'évaluation préenregistré

Date : 2026-12-06. Lot ETU-1, piste RECHERCHE, ligne REC-PART-01 de `docs/backlog.csv`. Statut :
**plan préenregistré**, corrigé après relecture adverse, avant gel. Les critères, les grandeurs,
les règles d'abandon et le premier jeu de configurations sont écrits **avant tout essai** ; aucun
essai n'a été lancé pour ce plan, aucun résultat nouveau n'y figure. Les seuls nombres nouveaux sont
des CALCULS (géométrie, codes et table de programme du produit), produits par un script archivé et
rejouable (§ 9).

Textes qui commandent ce plan : texte du propriétaire du 2026-12-06,
`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`, cité « arbitrage § n », et son
complément du même soir, cité « complément du 2026-12-06 » ; `docs/DIRECTIVE_2026-12-05.md`, cité
« DIR » avec la lettre du point (B, C, D, E, G). Ce qui est ajouté ici pour rendre l'arbitrage
applicable est écrit « précisé par délégation, révisable par le propriétaire » et n'est jamais de ses
mots.

Étiquettes : **MESURE** (physique), **REJEU** (recalcul hors ligne sur une capture réelle),
**REJEU NON VALIDÉ** (capture réduite par logiciel), **SIMULATION**, **CALCUL**, **TEST**,
**HYPOTHÈSE**, **NOT RUN**. Kio/s = 1 024 octets par seconde. Les ADR 0012 et 0013 (en révision par
un autre lot), 0015, 0016 et 0017 (non committés à cette date, en cours de retouche) sont cités par
numéro de section, jamais par numéro de ligne ; les renvois se lisent dans leur texte au commit qui
les fige, et tout raccord à ces textes est **à vérifier au texte du commit qui fige**.

Statuts (ADR 0015 § U8, consignes de travail) :

| Élément | Statut |
|---|---|
| Conduire l'évaluation de la grille 5 à 30 % et des mécanismes listés, avec frontière de Pareto, critères fixés avant les essais | EXIGENCE FERME de travail (arbitrage § 4 ; ADR 0015 § U8.2, OU-4) |
| Flux universel identique pour tous les récepteurs présents, aucune négociation ; aucun pourcentage définitif figé avant les résultats physiques | EXIGENCE FERME (arbitrage § 4) |
| Place de chaque mécanisme et de chaque point de la grille sur la frontière | OBJECTIF EXPÉRIMENTAL |
| Mécanisme et part définitifs, tout plancher de η_r, tout coût maximal S_max | DÉCISION APRÈS MESURES, par le propriétaire (ADR 0015 § U8.3, « OU-4 reste ») |
| Abandon d'une piste démontrée inefficace | admis avec justification (complément du 2026-12-06), aux trois conditions de l'ADR 0015 § U8, « Abandon d'une piste » ; application à ce plan au § 6.5, écrite avant les essais |

## Lecture rapide

1. **Question** (arbitrage § 4) : quelle part des ressources optiques consacrer aux voies robustes,
   et par quel mécanisme, pour qu'un même flux serve à la fois le meilleur récepteur et le plus
   faible, au moindre coût pour le premier. **Grille minimale** (arbitrage § 4 : « Évalue
   notamment ») : 5, 10, 15, 20, 25 et 30 % ; des points supplémentaires sont déclarés d'avance au
   § 7 (précisé par délégation, révisable par le propriétaire).
2. **Ressource.** « x % » n'a de sens commun qu'entre le multiplexage temporel et l'allocation
   spatiale, qui partagent la même ressource (cellules-états de 2 px). Pour les autres mécanismes
   (densité, oignon, ondelettes, superposition, chrominance), la part se définit dans leur propre
   ressource (bits du bloc, excursion, dimension de couleur) et la comparaison se fait **à coût
   égal ou à débit faible égal**, jamais à « x % » égal, avec un prédicteur de coût déclaré
   mécanisme par mécanisme (§ 2.4).
3. **Ce qui existe.** Le produit sait déjà émettre un multiplexage temporel de types (FF1-H, période
   16, 32 ou 64) ; le laboratoire sait émettre une allocation spatiale (`binary_mix`) et Haar ; ni
   la densité contrôlée, ni l'oignon, ni la chrominance ne sont construits. Résultats négatifs déjà
   versés : Haar (0,0 % de gain en CALCUL, aucun avantage mesuré au laboratoire), densité contrôlée
   (−17 à −24 % au fort ; gain au faible seulement avec des LLR par cellule), parité d'OnionCode
   (s'effondre), chrominance (aucune capture) (§ 3).
4. **CALCULS clés** (§ 7, script du § 9).
   - Sur l'écran actuel, en multiplexage temporel, la part minimale du type robuste n'est pas
     libre : elle est fixée par le récepteur le plus faible visé et le plancher D_min = 10,67 Kio/s.
     Avec `c8:0`, il faut au moins 19/64 (29,7 %) des états ; avec `c6:0`, 9/64 ; avec `c4:3`,
     2/64.
   - **Capture à 15 i/s face à 20 états/s** : la caméra manque, à chaque phase, tous les états d'un
     même résidu modulo 4. Un programme dont les états robustes tombent tous sur un même résidu
     (4/16, 8/32 ou 16/64 à deux types, donc le point 25 %) n'en voit **aucun** à certaines phases
     (TEST du dépôt, `apps/cli/tests/ff1h_e2e.rs` l. 798-846). La vraie borne haute de D(faible) reste
     s × NET ; la moyenne sous phase uniforme (0,75 × s × NET) n'est qu'une HYPOTHÈSE ; la part
     **garantie** à toute phase pour `c8:0` est 27/64 (42,2 %), hors de la grille minimale. Critère
     R-15 de choix des programmes, écrit avant les essais (§ 7).
   - **Émetteur minimal de 1280 × 720** : le format **refuse M = 20** sur cette surface
     (L ≥ 84 · M, `crates/fast/src/ff1/geometry.rs` l. 165-167) ; la géométrie retenue est M = 15
     (`Ff1Format::default_for`, l. 130-138). Les types de 2, 3 et 4 px y ont 1 à 6 blocs par état,
     ceux de 6 et 8 px aucun. À 10 états/s (60 Hz), D_min demande 33,6 % des états avec `c2:0` (hors
     de la grille), 20,5 % avec `c2:1`, 19,6 % avec `c2:2`. La règle de prédiction figée de G admet
     les types de 2 px au code 2 à l'échelle s = 0,5 du bas d'échelle qui cadre cette surface
     (HYPOTHÈSE de transfert) : l'angle « émetteur minimal et bas d'échelle » n'est **pas** prédit
     négatif ; la contrainte qui lie est la géométrie et la cadence.
5. **Étapes** : CALCUL, puis SIMULATION, puis REJEU quand il est valide, puis séances physiques ;
   seule la dernière peut fixer un partage (arbitrage § 4). Un mécanisme n'est abandonné qu'aux
   conditions de l'ADR 0015 § U8, appliquées au § 6.5, dans la portée démontrée.

## 0. Ce que les documents existants fixent déjà, et où ce plan s'y raccorde

Ce plan **ne refait pas** la comparaison des architectures de l'ADR 0013 ; il en reprend les
règles par renvoi et ajoute seulement ce que l'arbitrage § 4 demande en plus : la grille de parts,
la définition de la ressource, la lecture du coût sur des récepteurs hétérogènes et sur l'émetteur
minimal, et l'application à la grille de la règle d'abandon de l'ADR 0015 § U8.

| Document | Ce qu'il fixe déjà (repris par renvoi, sans recopie) | Raccord de ce plan |
|---|---|---|
| ADR 0013, D1 | NET D5 à ε = 10 % fixe, couche par couche ; un critère ne lit qu'une grandeur ; repère de diffusion statique R* ; **enveloppe de partage** (partage du temps ou de la surface entre ancres binaires aux codes du registre) ; régime M0 | Toutes les grandeurs de débit sont des NET D5 au sens de D1 ; l'enveloppe de partage de D1 est la ligne de référence de la frontière (§ 4.4) |
| ADR 0013, D2 | Contrat commun : symboles nouveaux du même fichier, couche robuste qui reconstruit seule (décodeur limité), décision par le succès du décodage, même menu de codes des deux côtés (D2.5), règle de rendement (D2.7, D2.8) | Repris tel quel pour toute configuration de la grille |
| ADR 0013, D3 | Huit architectures, dont (1) FF1, (2) Haar, (3) densité contrôlée, (4) allocation spatiale, (5) oignon, (6) luminance et chrominance, (7) cadences, (8) multi-rendement ; variantes et décodeurs | Les mécanismes de l'arbitrage § 4 sont rattachés à ces architectures (§ 3) ; aucune variante n'est redéfinie ici |
| ADR 0013, D4 | Règles d'équité E1 à E9 (surface, temps, dynamique, codes, mêmes images, récepteur, mémoire, calcul) | Mêmes budgets pour toutes les configurations (§ 4.3) |
| ADR 0013, D6, Rév. f | Métriques M1 à M10 de la frontière de Pareto ; M11 (plage dynamique) | Axes de la frontière (§ 4.2) |
| ADR 0013, D7, D8 | Statistique (unité de réplication : la pose ; appariement ; puissance) ; critères K1 à K16, dont K5 (futilité), K6 (au-dessus du partage), K9 (Haar), K13 (abandons écrits d'avance), K14 (résultats négatifs) | Le test d'invariance du § 4.5 suit D7 ; un abandon dans la grille (§ 6.5) ne retire rien des tableaux de l'ADR 0013 |
| ADR 0013, Rév. a, Rév. b (D-k1 à D-k7), Rév. d, Rév. e, Rév. j | Dispersion entre deux prises à la main du même mode (15,9 % en 1080p, 41,6 % en 720p, en information par classe) ; main comme condition de référence ; admission d'un type (D-k2) ; aucun rejeu réduit ne vaut capture directe (D-k5) ; durée de rafale (D-k6) ; plage dynamique P, planchers, η, S (D-k7) ; échelle E1 à E6 et E5' ; registre de G et **règle de prédiction unique** (information des types FF1 binaires par taille de cellule) ; décisions D1 à D5 | Définitions de D(r), P, η, η^menu, S, D_min reprises par renvoi (§ 4.1) ; échelle E reprise (§ 5) ; la règle de prédiction ne sert qu'aux types FF1 binaires (§ 2.4, § 5.3) |
| `research/reports/ARCHITECTURES_plan.md` | Lots A0 à A16 ; séances C0, S1, S2, C1 (chrominance), ST (cadences), G, G-bis ; R-1 à R-9 | Ce plan ne crée aucune séance de comparaison des architectures ; ses séances propres (§ 6.4) sont des séances de **grille**, sous registre gelé, à la manière de G |
| `research/reports/FF1_A5_types_meles.md` | Programmes FF1-H G-A, G-C, P-C ; essai croisé en SIMULATION ; limites (caméra trop clémente avec l'égaliseur, § 5) | Outil et limites du premier jeu de SIMULATION (§ 7) |
| ADR 0015, § U1 point 2, CU-5, § U8.2 OU-4 | Le type universel est présent en permanence à une part fixée avant l'émission ; relation S ≥ s_U × (1 − NET_U / NET*) en multiplexage temporel ; η_min = 0,25 et cette relation deviennent des éléments de la grille, non des seuils | Ce plan est « le plan d'évaluation (critères fixés avant les essais) » que réclame la ligne « OU-4 reste » du § U8.3 ; il ne fixe ni part ni S_max |
| ADR 0015, § U3 (dont « Émetteur minimal » et « Configurations qualifiées séparément »), § U3 bis, CU-6, CU-12, § U7 point 6, OU-1, OU-2 | Classes de récepteurs et d'émetteurs ; bas d'échelle 640 × 360 à 15 i/s ; émetteur minimal défini par sa surface physique effective d'émission et ses caractéristiques optiques, fenêtre de 1280 × 720 pixels physiques sur un écran plus grand admissible, configurations qualifiées séparément (complément du 2026-12-06) ; application de D_min au bas d'échelle ouverte (OU-1 reste) ; cibles indicatives ; confort | Échelle du § 5 ; écran natif et fenêtre traités comme deux configurations (§ 5.2) ; règle A-2 suspendue au bas d'échelle et sur l'émetteur minimal tant qu'OU-1 est ouvert (§ 6.5) ; confort publié comme attribut (§ 4.2) |
| ADR 0015, § U8, « Abandon d'une piste » | Trois conditions, toutes requises : évaluation sérieuse ; inefficacité démontrée par MESURE, REJEU, SIMULATION, CALCUL ou TEST, avec sa portée ; justification écrite et publiée, résultat négatif conservé | Règles B-1 à B-4 du § 6.5, qui appliquent ces conditions à la grille sans les durcir |
| ADR 0017, § 4.1, § 4.2, § 4.3 | Descripteurs d'émetteur, dont dimensions physiques de la surface émettrice, pas de pixel, luminance et comportement optique (ajoutés après le complément du 2026-12-06), et cas de la fenêtre ; descripteurs de récepteur ; rattachement des classes nommées | Fiches des configurations (§ 5) ; seuls la courbe de tons et la réponse temporelle sont ajoutés ici (§ 5.2) |
| `research/reports/MULTIRECEPTEURS_preuves.md` | Falaise de FF1 à une couche (§ 4) ; rejeu multirésolution de A-d1 (§ 3) ; P0 à voies (§ 5) ; CALCUL « même fichier » sous les hypothèses H1 à H6 : Haar 0,0 % (§ 6) | Résultats négatifs, ordres de grandeur, prédicteur de la superposition (§ 2.4, § 3) |
| `research/reports/ANTERIORITE_multipriorite.md` | Étalon de la diffusion statique (§ 4.2) ; effet de la crête (§ 4.3) ; liste « ne pas faire » (§ 8) | Repris par renvoi ; aucune configuration de ce plan n'y contrevient |
| `research/reports/ARCHITECTURES_mesures_preliminaires.md` | Piste (3) au fort et au faible, selon le détecteur ; cellule minoritaire ; marges de décision ; partage de surface face à la densité (§ 0, § 2.2, § 5.3, § 6) | Résultats négatifs et positifs conditionnels du § 3.3 ; prédicteur de coût de la densité (§ 2.4) |
| `research/reports/DEUX_RECEPTEURS_protocole.md` § 4.1, § 4.5, C-8 | Programme G-C par défaut (part du type robuste 5/16, « pas une proposition de partage ») ; un programme adapté à 15 i/s « relève de l'étude du partage » ; écart de performances significatif : rapport d'au moins 2 entre les débits utiles de fichier, quel que soit le plus rapide (C-8) | Le § 5 et le § 7 répondent au renvoi de § 4.5 (critère R-15) ; l'écart significatif renvoie à C-8 (§ 4.1) ; ce plan ne change pas ce protocole |

Aucun de ces documents n'est contredit. Deux points demandent une lecture écrite :

- **Haar et FF1 « jamais abandonnées »** (ADR 0013, K13 (1) et (2)) : ils restent dans toutes les
  tables de l'ADR 0013, et Haar y reste jugé par K9. Ce plan ne dépense pas de points de grille pour
  les ondelettes tant que leur intérêt n'est pas démontré (arbitrage § 4 : « Ondelettes lorsque
  leur intérêt est démontré » ; § 3.4). Un abandon prononcé dans la grille de ce plan (§ 6.5) ne
  retire ni FF1 ni Haar des tableaux de l'ADR 0013. Le multiplexage temporel est la **référence de
  la grille** de ce plan (il la définit, § 2.4) ; ce n'est pas une référence au sens de K13.
- **Fenêtre de 1280 × 720 sur un écran plus grand.** L'ADR 0015 (§ U3, « Émetteur minimal » et
  « Configurations qualifiées séparément » ; § U8.1 et § U8.2, OU-2 ; CU-6) admet la fenêtre, définit
  l'émetteur minimal par sa surface physique effective et ses caractéristiques optiques et qualifie
  chaque configuration séparément, conformément au complément du 2026-12-06 ; l'ADR 0017 (§ 4.1,
  § 4.3) contient déjà les descripteurs de surface physique et d'optique et le cas de la fenêtre. Ce
  plan s'y raccorde (§ 5.2) ; ces textes étant en cours de retouche, le raccord est à vérifier au
  texte du commit qui les fige.

## 1. La question, dans les mots de l'arbitrage

Arbitrage § 4, recopié : « Je ne souhaite pas figer arbitrairement un pourcentage définitif de
répartition dans le protocole. Évalue notamment des configurations consacrant 5, 10, 15, 20, 25 et
30 % des ressources optiques aux voies robustes. Compare les mécanismes suivants : Multiplexage
temporel. Allocation spatiale. Modulation hiérarchique binaire. Ondelettes lorsque leur intérêt est
démontré. Multiplexage luminance/chrominance. Combinaisons hybrides. Autres mécanismes permettant
une dégradation progressive. Construis une frontière de Pareto mettant en relation le débit du
meilleur récepteur, celui du plus faible et le coût de la compatibilité universelle. Fixe les
critères d'évaluation avant les essais. Ne fige le partage définitif qu'après analyse des résultats
physiques. […] Le flux universel doit rester identique pour tous les récepteurs présents. Il ne doit
exister aucune négociation avec eux. »

« Notamment » fait des six parts une **grille minimale**, non une liste fermée : ce plan y ajoute
des points déclarés avant les essais (§ 7) là où le CALCUL montre que la zone utile au faible en
déborde (précisé par délégation, révisable par le propriétaire).

Exigences qui encadrent toute configuration (arbitrage § 1, § 4 ; DIR C) :

- **Même flux pour tous** : chaque configuration est un programme d'émission fixé avant
  l'émission, inscrit au registre de la séance, sans réglage pendant l'émission, sans canal de
  retour, sans information du récepteur vers l'émetteur.
- **Reconstruction intégrale par le faible** : la voie la plus robuste reconstruit seule le
  fichier (ADR 0013 D2.2 ; ADR 0015 § U1 point 1) ; « aucune partie indispensable du fichier ne
  doit être exclusivement accessible aux récepteurs haut de gamme » (arbitrage § 1), « même si cela
  prend beaucoup plus de temps » (même paragraphe).
- **Symboles nouveaux** sur toutes les voies, du même fichier (DIR C ; ADR 0013 D2.1).
- **Évolutivité** : le futur profil public « ne devra pas inutilement empêcher l'introduction
  ultérieure de profils plus efficaces » (arbitrage § 4) ; d'où l'attribut « types inconnus » du
  § 4.2.

Ce plan ne produit **aucune** part définitive. Il produit, pour le propriétaire, une frontière
publiée par émetteur et par paire de récepteurs, avec les résultats négatifs, et une proposition
de lecture (§ 6.6).

## 2. Ressources optiques : définition opératoire

### 2.1 Ressource de référence

Précisé par délégation, révisable par le propriétaire. La ressource optique d'une émission est
décrite par quatre dimensions, chacune mesurable sur les images émises :

| Dimension | Unité | Valeur de référence sur EU-REF (CALCUL, § 9) |
|---|---|---|
| Temps | états par seconde | 20 (tenue 6 à 120 Hz) |
| Surface | cellules de données de 2 px (zone hors marqueurs, bandeaux et pilotes) | 1 102 500 à M = 20 |
| Excursion | écart de luminance linéaire entre niveaux extrêmes, dans [0 ; 1] (ADR 0013 D4, E3) | pleine excursion, HDR coupé |
| Couleur | canaux émis (luminance seule, ou trois canaux) | luminance seule (FF1) |

Le produit « temps × surface » donne la **cellule-état de 2 px** : 1 102 500 × 20 = 22 050 000
cellules-états par seconde sur EU-REF (CALCUL). C'est l'unité qui rend « x % » comparable entre
multiplexage temporel et allocation spatiale.

### 2.2 Ce que vaut « x % » pour chaque mécanisme

| Mécanisme (architecture de l'ADR 0013 D3) | Ressource partagée | « x % aux voies robustes » | Granularité réelle | Exemples chiffrés (CALCUL, § 9) |
|---|---|---|---|---|
| Multiplexage temporel (8-MR, FF1-H ; (1), (8)) | temps | part k / p des états du type robuste | p ∈ {16, 32, 64} (`crates/fast/src/ff1/program.rs` l. 34) | grille réalisée : 3/64 = 4,69 % ; 3/32 = 9,38 % ; 5/32 = 15,63 % ; 13/64 = 20,31 % ; 4/16 = 25 % ; 19/64 = 29,69 % |
| Allocation spatiale ((4), `binary_mix`) | surface | part f des cellules de données en classe robuste, comptée en surface | granule de la plus grande cellule ; un bloc entier par état et par classe | `c8:0` n'a aucun bloc par état sous f = 27,2 % sur EU-REF |
| Modulation hiérarchique binaire à densité contrôlée ((3)) | alphabet du bloc | part des bits bruts du bloc portée par la couche de densité | discrète, par construction du bloc | H2{1,3} 33,3 % ; H3{2,7} 16,7 % ; H4{2,6,10,14} 18,2 % ; R4 9,1 % |
| Oignon par densité ((5), ON-D) | alphabet du bloc (champ affiché i.i.d.) | part des bits bruts portée par le bit u | discrète : 1 / n | ON-D4 25 % ; ON-D9 11,1 % ; bloc 5 × 5 4 % (extension, HYPOTHÈSE hors ADR 0013) |
| Ondelettes ((2), Haar) et superposition d'amplitudes | excursion | part de l'excursion crête donnée à la base Δ / (Δ + 3 Σ a) ; part de la variance publiée à côté | continue | Haar-D1-E 50 % (variance 75 %) ; Haar-D1-R 80 % (98 %) ; Haar-D2 40 % (71,9 %) |
| Luminance et chrominance ((6), `luma_chroma`) | couleur et excursion | part de l'excursion de luminance concédée à la chrominance ; bits robustes par cellule de 2 px publiés à côté | continue (δ), discrète (taille de bloc) | niveaux 0,12 / 0,88, δ = 0,10, blocs de 8 px : 24 % d'excursion concédés, 0,125 bit robuste par cellule de 2 px |
| Cadences multiples ((7)) | temps | part des rafraîchissements donnée à la couche tenue | tenues entières | voir § 3.7 |

### 2.3 Ce qui est comparable

- **Temps et surface** partagent la cellule-état : à x % égal, ils retirent la même ressource au
  type dense. Dans le modèle « même fichier » à canal linéaire de `MULTIRECEPTEURS_preuves.md` § 6
  (hypothèses H1 à H6), « partage de surface et partage du temps donnent la même région »
  (conclusion du modèle, énoncée après H6 ; ce n'est pas H6). Ils diffèrent par quatre effets que
  seule la mesure départage : (a) la **quantification en blocs** : en allocation spatiale, la
  classe robuste doit porter au moins un bloc LDPC entier par état ; sur EU-REF, f_min vaut 6,8 %
  pour `c4:0`, 15,3 % pour `c6:0`, 27,2 % pour `c8:0`, 61,4 % pour `c12:0` (CALCUL, § 2 du `.out`) ;
  en temporel, un état robuste porte la grille entière et cette contrainte n'existe pas ; (b) la
  **continuité** : en spatial, la voie robuste est présente à chaque état (latence et mélange
  d'états différents pour un récepteur lent) ; (c) la **variation du flou dans le champ** (anneau ou
  carte du flou, ADR 0013 D3 (4)) ; (d) le **repliement** d'une capture plus lente que la cadence
  d'états, qui frappe le temporel selon la disposition de la table T (§ 7) et pas le spatial.
- Écart de quantification chiffré (CALCUL, § 5 du `.out`, hypothèses écrites à côté) : à 30 %,
  D(faible) vaut 9,07 Kio/s en spatial contre 10,77 en temporel pour `c8:0`, 104,34 contre 111,78
  pour `c4:3` ; à 5 %, la classe spatiale de `c4:3` n'a aucun bloc.

### 2.4 Ce qui ne l'est pas, et la règle de mise en correspondance

Les mécanismes de la ligne « alphabet », « excursion » ou « couleur » ne partagent pas la
cellule-état : chacun occupe **toute** la surface et **tout** le temps, et cède une autre ressource.
Leur « x % » ne retire pas la même chose au type dense : 33 % des bits du bloc H2{1,3} coûtent
25 % d'alphabet au fort (0,75 bit par cellule au lieu de 1) ; 50 % de l'excursion de Haar-D1-E
laissent aux détails la moitié de l'amplitude ; l'oignon ne coûte rien à l'alphabet (champ i.i.d.)
mais tout au codage du bit u. Comparer « à x % égal » serait donc arbitraire.

**Règle de mise en correspondance** (précisé par délégation, révisable par le propriétaire),
fixée avant les essais :

1. La grille est **définie exactement** dans le multiplexage temporel (parts k / p du § 2.2) et dans
   l'allocation spatiale (part f de surface), qui en sont les deux mécanismes de référence.
2. Pour tout autre mécanisme, on publie ses configurations **natives** (§ 2.2) et, pour chaque point
   x de la grille, la configuration native dont le **coût S prédit** par le prédicteur déclaré
   ci-dessous est le plus proche du coût du multiplexage temporel au même x, pour le même type
   robuste visé (« point iso-coût »). Les cibles de coût du temporel sont au § 9 du `.out` (par
   exemple, avec `c8:0` : 4,58 ; 9,16 ; 15,27 ; 19,85 ; 24,43 ; 29,01 %). La règle de prédiction
   figée du registre de G (ADR 0013 Rév. d) ne sert **pas** ici : elle ne prédit que l'information
   et l'admission de types FF1 binaires par taille de cellule.

   | Mécanisme | Prédicteur de S déclaré | Étiquette |
   |---|---|---|
   | Allocation spatiale | relation du temporel corrigée de la quantification en blocs (§ 5 du `.out`) | CALCUL |
   | Densité contrôlée (H2{1,3}, H3, H4, R4) et super-blocs | 1 − I_fort(alphabet) / I_fort(binaire libre), informations par cellule conditionnées sur F-r3 (`ARCHITECTURES_mesures_preliminaires.md` § 3.1, § 3.2, § 5.3) ; deux colonnes, LLR du produit et détecteur conjoint | REJEU (fort) |
   | Oignon ON-D | part des bits u × (1 − R_u / R_dense), le fort lisant les bits u comme les autres (analogue de la relation de CU-5) | CALCUL, HYPOTHÈSE |
   | Superposition et Haar | part d'excursion, puis capacités du modèle de `MULTIRECEPTEURS_preuves.md` § 6 (qui surestime le binaire aux petites cellules) | CALCUL dans un modèle |
   | Chrominance | aucun (aucune prédiction chiffrée, ADR 0013 D9, P19) | sans objet |

   À défaut de prédicteur, ou si le S mesuré s'écarte de la prédiction de plus de 2 points, le
   point iso-coût se lit **a posteriori** sur le S mesuré : interpolation linéaire, déclarée ici,
   entre les deux configurations natives mesurées qui encadrent la cible ; hors de leur intervalle,
   aucun point iso-coût n'est publié pour ce x (« non encadré »).
3. Les comparaisons se lisent **à D(r_min) égal** (écart de D(r_max), lecture de K6 de l'ADR 0013)
   et **à S égal** (écart de D(r_min)) ; jamais à « x % » égal entre deux mécanismes de ressources
   différentes.
4. La correspondance η_r ≈ s_U de l'ADR 0015 (CU-5) ne vaut qu'en multiplexage temporel ; pour les
   autres mécanismes, η_r est publié tel qu'il est mesuré, sans conversion.

## 3. Mécanismes : ce qui existe, ce qui est mesuré, ce qui est négatif, ce qu'il faut construire

Chaque fait sur le code a été vérifié dans le code le 2026-12-06 (fichier et ligne). Les chiffres
cités sont recopiés de leur source, avec leur étiquette.

### 3.1 Multiplexage temporel (référence du partage)

- **Code** : programme FF1-H de 1 à 6 types (`MAX_TYPES`, `crates/fast/src/ff1/program.rs` l. 32),
  période 16, 32 ou 64 (`PERIODS`, l. 34), cellules {2, 3, 4, 6, 8, 12} (`PROGRAM_CELLS`, l. 40),
  codes 0 à 3 (`crates/softfec/src/code.rs` l. 53-56 et 65-68) ; table T par la règle de
  disposition `dispose` (program.rs l. 226-294), type d'un état = T[compteur mod p] (l. 419-422) ;
  un état ne mêle jamais deux types (`FF1_A5_types_meles.md` § 2, point 5) ; émetteur
  `vorqalux-tx send --program`, récepteur `fast-decode --types`, simulation logique
  `fast-logical --program --rx-types --type-block-loss`, caméra synthétique `fast-synth` (même
  rapport, § 1 et § 2). Tenue limitée à 8 (défaut) ou 6 (expérimentale)
  (`apps/desktop/src/fast_args.rs` l. 58, 60 et 385-390) : 20 états/s à 120 Hz, 10 états/s à
  60 Hz. Module par défaut de l'émetteur : 20 (`fast_args.rs` l. 505), avec refus explicite d'un
  écran trop petit (l. 535-539) : sur 1280 × 720, `--module 15` doit être donné.
- **Mesuré, simulé ou testé** : C0, MESURE à la main, décodage hors ligne : `f24m.bin` reconstruit en
  1920 × 1080 au code 0 (F-t3) et en 3840 × 2160 au code 3 (F-r6), **deux signaux différents**
  (ADR 0013 Rév. a) ; essai croisé FF1-H, SIMULATION : G-C reconstruit par les cinq récepteurs de
  l'échelle, P = 67,0 en types lus, 7,2 en types admis par D-k2 sans la clause (a), au flou 0,4
  (`c8:0` refusé en E5'), S = 52,5 % ; G-A, S = 19,1 % (`FF1_A5_types_meles.md` § 0 et § 4) ;
  programmes du registre de G prédits par CALCUL (ADR 0013 Rév. d) ; TEST de battement :
  P-A (`c2:3x12,c2:0x4`) filmé à 15 i/s face à 20 états/s ne voit jamais le type robuste à la phase
  testée, et le voit en entier à 30 et 60 i/s (`apps/cli/tests/ff1h_e2e.rs` l. 798-846 ; TEST du
  dépôt, non relancé pour ce plan).
- **Négatifs connus** : caméra synthétique trop clémente avec l'égaliseur (même rapport, § 5,
  limite 1) ; critère (e) du carrousel non tenu au-delà d'une fenêtre par certains types (ADR 0015,
  CU-9 : G-A `c2:0` de 1,13 à 1,23, `c2:3` de 1,35 à 1,65, SIMULATION et CALCUL) ; une capture plus
  lente que la cadence d'états perd des états, et tous ceux d'un même résidu modulo 4 à 15 i/s face
  à 20 états/s (TEST ci-dessus ; § 7).
- **À construire** : rien pour la grille sur EU-REF (programmes à deux types exprimables) ; pour la
  SIMULATION du bas d'échelle et de l'émetteur à 60 Hz, transmettre `--hz` à l'émetteur hors écran
  (`fast_args.rs` l. 451-453) et `--fps`, `--refresh` à `fast-synth`
  (`apps/cli/src/fastsynth.rs` l. 1721-1725) depuis `research/tools/ff1h_croise.sh`, dont l'usage (l. 26-28)
  ne les offre pas ; pour une capture physique à 15 i/s, lever le refus des outils de G (cadence de
  capture inférieure à la cadence d'états ; plage AE imposée à (30, 30) : `research/lab/docs/SEANCE_G.md`
  § 1, item (f) ; `research/lab/tools/lab-run.sh` l. 86), pour les seules prises déclarées au registre avec
  un programme qui tient R-15 (§ 7).

### 3.2 Allocation spatiale

- **Code** : au laboratoire seulement, `binary_mix` (`research/lab/crates/vq-lab-core/src/mixed.rs` l. 1-50) :
  deux à cinq classes de cellules, parts de surface `shares`, granules entrelacés par la suite R2,
  granule et pilotes à la taille de la plus grande cellule (l. 14-21), une plage codée par classe,
  décodeurs limités `binary_mix_sK`. Dans le produit : **aucun** (un état FF1-H porte un seul type).
- **Mesuré ou simulé** : témoins `mix248-*` et `mix1248-prop-rs` filmés à une seule définition
  (A-d1, MESURE en RS dur ; REJEU en codes souples) et rejoués à ÷1,5, ÷2, ÷3 (REJEU NON VALIDÉ),
  aucun écart significatif, ordre dépendant du flou supposé (`MULTIRECEPTEURS_preuves.md` § 3.3 à
  § 3.6) ; SIMULATION : 8 verdicts « non tranché » (même rapport, § 2). Partage de surface
  binaire libre et super-blocs, CALCUL sur REJEU NON VALIDÉ : fort 0,774 à 0,895 bit par cellule
  au même débit faible, contre 0,72 pour la densité contrôlée, au récepteur ÷3 flou 0,8
  (`ARCHITECTURES_mesures_preliminaires.md` § 5.3).
- **Négatifs connus** : à σ 0, trois témoins mixtes dominés à intervalles disjoints par `bin-c3-rs`
  et `bin-c4-rs` (lecture manuelle sur rejeu, pas un verdict, `MULTIRECEPTEURS_preuves.md` § 3.5) ;
  « flou plus fort aux bords » reste une HYPOTHÈSE (ADR 0013 D3 (4)).
- **À construire** : codes LDPC par classe dans `vqlab codes` (ADR 0013 D3 (4), lot A6) ; variantes
  `ring` et carte du flou (A6) ; dans le produit, un état à plusieurs classes de cellules
  (révision de l'ADR 0012, hors de ce plan) ou, à défaut, l'allocation spatiale reste un
  mécanisme de laboratoire jugé par REJEU et SIMULATION, sans point physique au SHA-256 ; codes
  plus courts si la grille doit descendre sous f_min (§ 2.3).

### 3.3 Modulation hiérarchique binaire (densité contrôlée) et oignon par densité

- **Code** : aucune émission. `weight_class` (ADR 0013 D3 (3)) n'existe pas (aucun fichier
  `research/lab/crates/vq-lab-core/src/weight.rs`, aucune occurrence dans `research/lab/crates`) ; les modulations
  enregistrées sont `pam`, `pam_dd`, Haar et `binary_mix` (`research/lab/crates/vq-lab-core/src/modulation.rs`
  l. 538-546). Conditionnement a posteriori sur champ i.i.d. : `ff1-labreplay ff1-blocs`
  (`crates/fast/labreplay/src/ff1blocs.rs` l. 1-11). Décodeurs de l'oignon `ff1-onion` : absents
  (commandes de `crates/fast/labreplay/src/main.rs` l. 100-111 : `ff1-run`, `ff1-edge`, `ff1-cap`,
  `ff1-blocs`).
- **Mesuré** (REJEU au fort, REJEU NON VALIDÉ aux faibles émulés, conditionnement sur F-r3) :
  H2{1,3} porte 0,720 bit par cellule au fort contre 0,869 (−17 %), 0,715 contre 0,936 avec un
  détecteur conjoint (−24 %) ; bit de densité 0,93 / 0,62 / 0,31 bit par bloc (÷2 sans flou, ÷2
  flou 0,8, ÷3 flou 0,8) (`ARCHITECTURES_mesures_preliminaires.md` § 0 points 3 et 4).
- **Positifs conditionnels connus** : avec les LLR par cellule du produit, la piste (3) donne au
  faible plus que le binaire libre (+6 % à ÷2 sans flou, +17 % à ÷2 avec flou, +18 % à ÷3 avec
  flou ; REJEU NON VALIDÉ, même rapport, § 0 point 5) ; à ÷2 avec flou 0,8 et LLR du produit,
  « {1,3} au-dessus » des deux alphabets purs, et au-dessus du partage au même débit faible (même
  rapport, § 5.3 ; CALCUL sur REJEU NON VALIDÉ). Ces gains disparaissent avec un détecteur conjoint
  par bloc, sauf au plus faible (+6 %) ; le rapport recommande de comparer les pistes avec un
  détecteur conjoint (§ 6).
- **Négatifs connus** : cellule minoritaire noire isolée fausse à 82,5 % au fort (§ 0 point 7) ;
  avec un détecteur conjoint, la densité n'apporte pas plus d'information que le binaire libre au
  récepteur qui lit la moyenne, sauf au plus faible (+6 %) (§ 0 points 5 et 6) ; **parité
  d'OnionCode effondrée** (0,001 bit par bloc à ÷3 flou 0,8, § 0 point 4) ; blocs 4 × 4 {7,9} et
  seuil 3 × 3 sans marge pour une couche robuste (4,6 % et 6,7 % d'erreur dès le fort, § 2.2 et
  § 6) ; antériorité directe (US 5 153 418 ; `ANTERIORITE_multipriorite.md` § 0 point 2) ; « ne pas
  autoriser Δw = 1 » (même rapport, § 8 point 7), écart déclaré pour ON-D9 (ADR 0013 D3 (5)).
- **À construire** : `weight_class` et son démappeur (lot A6) ; `ff1-onion` et la suite des blocs du
  flux u (lot A3). Les parts sont discrètes (§ 2.2) : la grille n'est couverte que par des points
  iso-coût (§ 2.4), chacun jugé avec les deux détecteurs (LLR par cellule et conjoint par bloc).

### 3.4 Ondelettes (Haar), « lorsque leur intérêt est démontré »

- **Code** : produit, P0 à voies B, H, V, D (`crates/phy/src/haar.rs`) ; laboratoire, Haar à
  moyenne préservée de profondeur D (`research/lab/crates/vq-lab-core/src/haar.rs` l. 1-25).
- **Mesuré** : C0, laboratoire, RS dur : aucun avantage mesuré, 10 couples sur 12 contre Haar
  (ADR 0013 Rév. a) ; P0, MESURE : les voies de détail échouent 1,8 à 5,5 fois plus souvent que B
  par capture, échelle et cadence confondues (`MULTIRECEPTEURS_preuves.md` § 5).
- **Négatifs connus** : CALCUL « même fichier » sous contrainte de crête, 0,0 % de gain sur le
  meilleur schéma conventionnel dans tous les régimes testés (même rapport, § 6) ; contamination de
  la couche prioritaire par les hautes fréquences (Mase et al. 2008, `ANTERIORITE_multipriorite.md`
  § 0 point 5).
- **Condition d'entrée dans la grille** (précisé par délégation, révisable par le propriétaire) :
  les ondelettes ne reçoivent de points de grille que si K9 de l'ADR 0013 prononce « avantage de
  Haar mesuré » (S1 ou S2) ; d'ici là, leurs points de l'ADR 0013 figurent sur la frontière tels
  quels, à leur part d'excursion (§ 2.2), et aucune configuration nouvelle ne leur est consacrée.
  Justification écrite : trois résultats négatifs concordants de nature différente (CALCUL,
  laboratoire, antériorité). Ce n'est pas un abandon : Haar reste jugé par l'ADR 0013 (K9, K13 (2)).

### 3.5 Multiplexage luminance et chrominance

- **Code** : le format du laboratoire a des canaux `rgb`, `r`, `g`, `b` (`Channels`,
  `research/lab/crates/vq-lab-core/src/campaign.rs` l. 34-46) ; `luma_chroma` (ADR 0013 D3 (6)) n'existe pas ;
  l'application du laboratoire enregistre la chrominance (`chroma=true`), essayé seulement sur
  émulateur (`CAPACITE_budget.md` § 6).
- **Mesuré** : rien ; aucune capture avec chrominance sur le téléphone ; l'étape A-a2 de C0 n'a pas
  été filmée (`C0_calage.md` § 1.1).
- **Négatifs ou bornes connus** : levier de la couleur × 1,0 à ≤ × 1,5 sur l'information, sans la
  perte de luminance (CALCUL prudent, NOT RUN, `CAPACITE_budget.md` § 6 et § 7.1) ; « bien moins
  que × 3 », abandon d'un mode 8 couleurs instable dans une bibliothèque publiée
  (`ANTERIORITE_multipriorite.md` § 0 point 8) ; aucune prédiction chiffrée (ADR 0013 D9, P19).
- **Condition d'entrée** : celle de l'ADR 0013, K13 (6) (plans U, V verrouillables à l'essai A-a2 ;
  borne d'information de chrominance ≥ 0,05 bit par cellule de 2 px en R3 à la campagne C1). Tant
  qu'elle n'est pas remplie : NOT RUN, aucun point de grille. Un échec de cette condition est un
  abandon au sens de K13 (6) de l'ADR 0013, prononcé par cet ADR, non par ce plan.

### 3.6 Combinaisons hybrides

- **Existant** : le programme G-C (`c2:3x4,c2:2x3,c4:3x4,c8:0x5`) est déjà un hybride temporel de
  tailles de cellule et de codes ; P-C aussi (`FF1_A5_types_meles.md` § 4). Aucun hybride temporel et
  spatial, ni temporel et hiérarchique, n'est construit.
- **Hybrides retenus pour la suite, sous condition** (précisé par délégation, révisable) : (H-a)
  temporel à trois types (dense, intermédiaire, robuste), pour servir deux classes faibles à la fois ;
  (H-b) temporel avec type robuste tenu plusieurs états (§ 3.7), pour une capture plus lente que la
  cadence d'états ; (H-c) temporel et spatial (états robustes à classe de grosses cellules en anneau),
  seulement si l'allocation spatiale n'est pas abandonnée au § 6.5.

### 3.7 Autres mécanismes à dégradation progressive

| Mécanisme | Existant | Résultats connus | Place dans ce plan |
|---|---|---|---|
| Multi-rendement à même cellule (8-MR, ex. G-A `c2:3x10,c2:0x6`) | produit FF1-H | SIMULATION G-A ; C0 : deux codes, deux signaux (Rév. a) | cas particulier du temporel (robuste `c2:0`) |
| Cadences multiples, couche tenue plusieurs états ((7a), (7b)) | aucun (paramètres `base_hold` et `holds` à écrire, ADR 0013 D3 (7)) | moyenner 4 observations ne gagne que ≈ 0,4 dB (CALCUL, `CAPACITE_budget.md` § 2.2) ; P0 : B à 10 états/s, détails à 20, échelle et cadence confondues (MESURE) | hybride H-b, pour le bas d'échelle à 15 i/s |
| Superposition hiérarchique d'amplitudes (PAM hiérarchique) | `pam` multiniveau au laboratoire | CALCUL : au-dessus du partage binaire quand le faible demande une grande part de son maximum (+5,6 % à +35,1 % à ÷2), modèle qui surestime le binaire aux petites cellules ; `pam4-c4-rs` : 0 bloc en RS dur à A-d1 malgré 711,2 Kio/s d'information (`MULTIRECEPTEURS_preuves.md` § 3.3, § 3.4, § 6) ; niveaux multiples seulement avec égaliseur (`ANTERIORITE_multipriorite.md` § 8 point 8) | points iso-coût par part d'excursion, après l'égaliseur multiniveau ; NOT RUN |
| Redondance incrémentale ou accumulation entre états (8-IR, 8-SR ; régime M1) | aucun | hors critères (ADR 0013, annexe A) ; sous sa propre hypothèse, vaut nominalement le partage du temps entre ses rendements | hors de ce plan tant que la révision A16 n'a pas ouvert M1 ; publié à part, « hors critères » |
| Répétition des mêmes symboles (8-CH) | aucun | contraire à DIR C | exclu |

## 4. Grandeurs, coût de la compatibilité universelle, frontière de Pareto

### 4.1 Définitions (reprises par renvoi, et ce qui est ajouté)

Reprises de l'ADR 0013, dans leur texte au commit qui fige ce plan : D(r) (somme des NET D5 des voies
**admises** à r par D-k2, Rév. j D1 et D2 compris) ; « compte » (D-k7 (i), (ii), (iii), (v)) ;
P ; η_r ; η_r^menu ; D_min = 10,67 Kio/s ; NET*(E1) et S de D-k7.

Ajouts (précisé par délégation, révisable par le propriétaire) :

- **NET*_r** (capacité monocouche du récepteur r) : NET D5 plein temps du **meilleur type du menu**
  (D2.5 : cellules de 2 à 12 px, codes 0 à 3, toutes cellules confondues) **admis à r** par D-k2. Il
  se lit (a) sur **la même prise** pour les types présents dans l'émission (leurs états purs ; les
  autres codes de la même cellule par le rejeu en coset `ff1-run`) ; (b) sinon sur la **paire
  témoin monocouche** filmée dans la même séance par le même récepteur (règle de M11, Rév. f,
  étendue de E1 à tout récepteur ; la paire est le meilleur type prédit pour r et le type
  immédiatement plus robuste du menu). Si aucun type du menu n'est admis à r, NET*_r est nul et r
  ne lit rien : il ne compte pas, et son C_U est « sans objet ».
- **Ordre des récepteurs** (pour r_max, r_min et la contiguïté de D-k7 (ii)) : sur l'échelle du S24+
  (E1 à E6, E5'), le rang de la Rév. j D3 ; entre récepteurs physiques hétérogènes, NET*_r
  décroissant, à égalité l'échelle s mesurée (surface effective capturée, ADR 0017 § 4.2). L'ordre
  ne dépend donc pas de la configuration jugée ; il est inscrit au registre de la séance avant la
  première prise, avec les NET*_r prédits, et relu sur les NET*_r mesurés (écart publié).
- **r_max** : le récepteur de plus grand D(r) parmi ceux qui comptent sur l'émission, **quelle que
  soit son identité** (complément du 2026-12-06 : écart de performances significatif
  « indépendamment de l'identité du récepteur le plus rapide ») ; ce peut être le S24+ en
  3840 × 2160, ou un autre appareil, par exemple une webcam rapide mais peu résolue qui n'admet aucun
  type de 2 px (son NET*_r est alors celui de son meilleur type admis).
- **r_min** : le plus faible récepteur qui compte, au sens de D-k7 avec la contiguïté selon l'ordre
  ci-dessus ; **pour la grille, le plancher (iv) η_r ≥ 0,25 n'exclut pas** : η_r est publié, et P
  est publiée en deux lectures, « D-k7 complet » et « sans le plancher (iv) » (ADR 0015, OU-4 : 0,25
  devient un élément de la grille). En multiplexage temporel, η_faible ≈ s : les points 5 à 20 % ne
  passeraient jamais le plancher (iv), qui, appliqué, viderait la grille. Au bas d'échelle et sur
  l'émetteur minimal, le plancher (iii) D_min n'exclut pas non plus tant qu'OU-1 est ouvert : D(r)
  sous D_min y est publié comme résultat (§ 6.5, A-2).
- **Écart de performances significatif** : pour toute revendication du multi-débit entre deux
  récepteurs physiques, la condition C-8 de `DEUX_RECEPTEURS_protocole.md` (rapport d'au moins 2
  entre les débits utiles de fichier, même catégorie, quel que soit le plus rapide). Dans la grille,
  P = D(r_max) / D(r_min) en NET D5 est publiée ; elle n'est pas de la même catégorie que C-8 et ne
  la remplace pas.
- **Débit du meilleur récepteur** : D(r_max), NET D5. **Débit du plus faible** : D(r_min), NET D5.
  Le débit de fichier et le débit utile temps réel de chaque prise sont publiés à côté, chacun
  dans sa catégorie (ADR 0015 § U5), jamais dans un critère de ce plan.
- **Coût de la compatibilité universelle** : C_U(r) = 1 − D(r ; configuration) / NET*_r. Le coût
  publié sur la frontière est **C_U(r_max)**. Pour r = E1, lorsque le meilleur type admis est de
  2 px (c'est le cas prédit : `c2:3`), NET*_E1 est le NET*(E1) de D-k7 et C_U(E1) est exactement le
  S de D-k7. **C_U(r_min)** est publié à côté, comme coût du partage pour le faible lui-même, avec
  1 − η_r (coût rapporté aux seuls types du programme) et η_r^menu (prédiction croisée de D*(r)) ;
  il n'entre dans aucune règle de ce plan.
- **Relation de contrôle** (CALCUL, multiplexage temporel à deux types) : C_U(r_max) = s ×
  (1 − N_rob / N_dense) si r_max admet les deux types et que N_dense = NET*_{r_max} (ADR 0015, CU-5) ;
  tout écart mesuré à cette relation (par exemple un type admis seul et non en programme) est publié
  comme résultat.

### 4.2 Axes de la frontière

Axes jugés conjointement (DIR D ; ADR 0013 D6 « Présentation ») :

| Axe | Grandeur | Source de la définition |
|---|---|---|
| Débit du meilleur récepteur | D(r_max) | § 4.1 |
| Débit du plus faible | D(r_min) | § 4.1 |
| Coût de la compatibilité universelle | C_U(r_max) (et C_U(r_min) à côté) | § 4.1 |
| Résolution minimale exploitable | plus petite échelle s (et plus petit mode) où le récepteur compte | ADR 0013 M3, échelle E de la Rév. d |
| Robustesse au flou, à la distance, au mouvement | M4a (flou naturel par zone), M4b (défocalisation), M4c (flou synthétique, REJEU NON VALIDÉ), M4e (distance) ; M4d sans objet (D-k1 : tout est à la main) ; vitesse du centre et étendue d'échelle publiées par prise (D-k1) | ADR 0013 D6, Rév. b |
| Complexité de décodage | M5a (opérations par cellule), M5b (banc), M6 (mémoire) | ADR 0013 D6 ; ADR 0015 CU-4 pour le fil unique |
| Consommation énergétique | M7 pour les finalistes ; « secondes-cœur par Mio » d'ici là (TEST, pas une énergie) | ADR 0013 D6 |
| Surcoût de la compatibilité | M8, écart à l'enveloppe de partage au même D(r_min) | ADR 0013 D6 |

Attributs publiés pour chaque point, sans être des axes de dominance (précisé par délégation,
révisable) : t95 et reprise (M9) ; marge au seuil (M10) ; plage dynamique (M11) ; **confort** :
grandeurs de CU-12 (a) de l'ADR 0015 calculées sur les images émises dès que l'outil REC-CONF-02
existe (NOT RUN d'ici là ; HYPOTHÈSE à vérifier : de grosses cellules robustes changent la
luminance locale sur des surfaces plus grandes que les cellules de 2 px) ; **types inconnus** :
un récepteur qui ignore les voies qu'il ne connaît pas décode-t-il encore la voie robuste (vrai par
construction en temporel, types annoncés au bandeau ; à spécifier pour l'allocation spatiale et la
superposition ; ADR 0015 CU-11) ; **repliement** : part des états robustes vus à la phase la plus
défavorable pour chaque cadence de capture déclarée (§ 7) ; part réelle de la ressource (§ 2.2),
mesurée sur les images émises. Tout axe ou attribut non mesuré pour un point est publié « non
mesuré », jamais omis.

### 4.3 Mêmes budgets pour tous

Règles E1 à E9 de l'ADR 0013 D4 reprises par renvoi (surface, tenue, dynamique, menu de codes et
règle de rendement, mêmes images, même récepteur et deux colonnes d'égaliseur, M0, même banc).
Ajouts (précisé par délégation, révisable) :

- **Un émetteur, une frontière** : les points de deux configurations d'émetteur (EU-REF, écran
  natif de 1280 × 720, fenêtre de 1280 × 720 px physiques, 640 × 480) ne sont jamais réunis sur une
  même frontière (complément du 2026-12-06 : « qualifiées séparément »).
- **Même module M** pour toutes les configurations d'un même émetteur, contrôlé valide par le
  format avant tout lancement (L ≥ 84 · M, H ≥ 30 · M, `geometry.rs` l. 165-167).
- **Même cadence d'états** pour toutes les configurations d'un même émetteur ; une configuration
  « tenue » (H-b) déclare ses tenues et garde le même nombre de rafraîchissements (E2).
- **Même fichier, même taille** pour toutes les configurations d'une séance de grille ; durée de
  prise par D-k6 et par la règle des 300 blocs de D-k2 (c) pour le type le plus robuste lu par le
  récepteur visé (§ 7, dimensionnement).
- **Programme figé au registre** avant l'émission ; l'opérateur ne choisit pas la phase (compteur
  initial tiré par l'émetteur).

### 4.4 Construction et publication de la frontière

Pour chaque configuration d'émetteur et chaque classe faible visée : un plan (D(r_min) ; D(r_max))
où figurent (a) l'**enveloppe de partage** de l'ADR 0013 D1 (ligne de référence) ; (b) le repère
R* ; (c) tous les points mesurés, marqués par mécanisme et par part ; (d) les points CALCUL et
SIMULATION en symboles distincts, jamais reliés aux points mesurés. L'ensemble non dominé est
calculé sur **tous** les axes du § 4.2 mesurés conjointement, pas sur le seul débit. Un point
« au-dessus de l'enveloppe » se juge par K6 (borne basse à 95 % de l'écart apparié positive) ;
sinon « non démontré ». Les points négatifs (aucun récepteur faible qui compte, voie robuste non
admise, configuration non émissible, format refusé) sont publiés dans la même table, avec leur
cause (K14).

### 4.5 Statistique et invariance à la part

Renvoi : ADR 0013 D7 (unité de réplication : la pose ; appariement pose par pose ; puissance) lu
avec D-k1 (prises à la main) et D-k2 (admission, Clopper-Pearson unilatérale à 95 %, au moins
300 blocs).

**Hypothèse d'invariance à la part (H-INV)**, test fixé avant les essais (précisé par délégation,
révisable). En multiplexage temporel, la séance ne mesure, par type et par récepteur, que
l'admission et la cadence d'états (D-k7, « Nature ») ; si l'admission d'un type ne dépend pas de sa
part, un même programme suffit à calculer D(r) pour toutes les parts de la grille. Le bruit entre
prises est grand (15,9 % en 1080p et 41,6 % en 720p entre deux prises à la main du même mode, en
information par classe, ADR 0013 Rév. a ; écart-type relatif de la GMI entre poses 4,9 %, 1,8 %
avec l'égaliseur, en 4K, D7) : un test sans réplication ne démontre ni l'invariance ni son absence.
D'où :

- **Plan** : deux programmes de mêmes types, part basse 3/64 et part haute 19/64 du type robuste ;
  à chaque récepteur visé, **6 poses** ; dans chaque pose, les deux programmes filmés l'un après
  l'autre, dans un ordre tiré au registre ; appariement par pose.
- **Grandeurs** : par pose et par type commun, d = ln(GMI à la part haute) − ln(GMI à la part
  basse), GMI de la chaîne du verdict lue par `ff1-run` ; décision D-k2 à chaque prise.
- **Marge** : δ = ln(1,10) (± 10 % relatifs sur la GMI), celle de l'ancienne règle K2 de l'ADR
  0013, dont D-k5 constate qu'elle n'est pas tenue entre deux prises directes à la main ; fixée ici
  avant les essais, révisable avant PT-1 seulement.
- **Issue « tenue »** : l'intervalle de confiance à 90 % de la moyenne de d est inclus dans
  [−δ ; δ] (deux tests unilatéraux à 5 %), ET la décision D-k2 est la même aux deux parts dans
  chaque pose.
- **Issue « non tenue »** : l'intervalle à 95 % de la moyenne de d est entièrement hors de
  [−δ ; δ], OU les décisions D-k2 discordent dans le même sens dans au moins 6 poses sur 6 (test
  du signe bilatéral, p = 0,031).
- **Sinon « non tranchée »**, jamais lue comme « non tenue ». Puissance (CALCUL par la table de D7) :
  avec σ_d ≈ 0,05, 6 poses suffisent pour δ = 0,10 ; avec σ_d ≈ 0,20 (dispersion des modes réduits),
  il en faudrait de l'ordre de 34 : l'issue « non tranchée » est donc probable aux récepteurs
  faibles.
- **Conséquence** : si H-INV est tenue à un récepteur, les six points de la grille temporelle s'y
  calculent sur PT-1 et une prise de contrôle à 13/64 vérifie la prédiction ; si elle est non tenue
  ou non tranchée, chaque point de la grille temporelle est filmé à ce récepteur. H-INV ne
  s'applique à aucun autre mécanisme (le spatial et la superposition changent ce que voit chaque
  cellule).

## 5. Échelle de récepteurs et d'émetteurs

### 5.1 Récepteurs

| Récepteur | Définition | Rôle dans la grille | État |
|---|---|---|---|
| E1 à E6, E5' (ADR 0013 Rév. d) | S24+ tenu à la main, 3840 × 2160 de près (s = 0,950) à 640 × 360 à double distance (0,079) | échelle commune avec G ; E1 candidat r_max | NOT RUN (séance G à venir) |
| Bas d'échelle visé | capture effective 640 × 360 à **15 i/s** (arbitrage § 1 ; ADR 0015 § U3) ; s = 0,18 face à EU-REF, s = 0,5 face à l'émetteur minimal qui remplit l'image (CALCUL, ADR 0015 § U3 ; § 7 du `.out`) | classe faible de référence ; programmes soumis à R-15 (§ 7) | NOT RUN ; capture à 15 i/s sur le S24+ jamais essayée, refusée par les outils de G (§ 3.1) |
| RU-W, RU-A, RU-T, RU-N, RU-I, RU-X (ADR 0015 § U3) | webcam, téléphone ancien, téléphone d'entrée de gamme, navigateur, iPhone, lunettes | récepteurs hétérogènes, rangés par NET*_r (§ 4.1) | NOT RUN, pas de matériel ni de récepteur |
| Second récepteur physique (ADR 0015 § U6, OU-7 ; complément du 2026-12-06) | hétérogène, **pas forcément plus lent** que le S24+, reconstruit le même fichier à partir de la même émission, sans changement de profil ni canal retour | r_max ou r_min selon les débits mesurés ; écart jugé par C-8 | NOT RUN (OU-7 reste) |

Chaque prise porte les descripteurs de l'ADR 0017 § 4.2 (surface effective capturée, résolution
optique réelle, bruit, cadence utile, compression, mouvement, calcul). Deux modes ou deux distances
du même appareil restent **un** récepteur physique (ADR 0015 § U6) : toute frontière tracée sur le
seul S24+ porte la mention de l'ADR 0013 D5.

### 5.2 Émetteurs

| Configuration | Définition | Statut |
|---|---|---|
| EU-REF | écran actuel, 3200 × 2000, 120 Hz, rendu wgpu DX12 ; M = 20 | référence ; grille complète |
| EM-N | émetteur minimal, **écran natif** de 1280 × 720 à 60 Hz (arbitrage § 2 ; ADR 0015 § U3) ; M = 15 | qualifié séparément ; NOT RUN, aucun écran de ce type essayé |
| EM-F | émetteur minimal, **fenêtre de 1280 × 720 pixels physiques** sur un écran plus grand, admissible (complément du 2026-12-06 ; ADR 0015 § U3) ; M = 15 | qualifié séparément d'EM-N ; la fréquence est celle de l'écran hôte, déclarée ; 60 Hz pour représenter l'émetteur minimal, 120 Hz faisant une autre configuration (précisé par délégation, révisable par le propriétaire) |
| 640 × 480 | compatibilité expérimentale (arbitrage § 2) ; M = 7 (`default_for`) | en information, jamais éliminatoire |
| Écran de téléphone, navigateur, vidéoprojecteur, dimensions inhabituelles | arbitrage § 2 | en information ; NOT RUN |

**Surface physique et caractéristiques optiques** (complément du 2026-12-06 : l'émetteur minimal
est défini « par sa surface physique effective d'émission et ses caractéristiques optiques, pas
uniquement par la résolution native »). La fiche de chaque configuration porte les descripteurs de
l'ADR 0017 § 4.1, qui comprennent déjà la surface réellement disponible, la définition et l'échelle
d'affichage du système, la cadence réellement exploitable, les dimensions physiques de la surface
émettrice, le pas de pixel, la luminance et le comportement optique (dont la modulation du
rétroéclairage quand elle est connue), avec le cas de la fenêtre. Ce plan y **ajoute** seulement,
pour ses séances (précisé par délégation, révisable par le propriétaire) : la **courbe de tons**
(rampe de niveaux mesurée) et la **réponse temporelle** de l'afficheur (temps de transition entre
niveaux extrêmes), parce que la tenue et le seuil binaire en dépendent. Les méthodes de mesure de
tous ces descripteurs restent à écrire (QUAL-I2-05). Le CALCUL de capacité ne dépend que des
pixels : EM-N et EM-F y sont identiques ; leurs différences (taille physique, donc distance à
laquelle une même échelle s est obtenue, luminance, réponse) ne se lisent qu'en séance.

### 5.3 Ce que la géométrie actuelle permet sur chaque émetteur (CALCUL, § 2, § 6 et § 10 du `.out`)

- **EU-REF, M = 20** : tous les types admis par la grammaire ont au moins un bloc par état ;
  `c12:0` n'en a qu'un (9,1 Kio/s plein temps à 20 états/s).
- **1920 × 1080, M = 20** (format valide) : `c8` et `c12` n'ont aucun bloc (D = 15 886 < 16 576,
  comme l'ADR 0015 § U7 point 6).
- **1280 × 720 (EM-N et EM-F)** : **M = 20 est refusé par le format** (84 × 20 = 1 680 > 1 280,
  `geometry.rs` l. 165-167), de même que tout M ≥ 16 ; `Ff1Format::default_for` y choisit M = 15
  (l. 130-138), géométrie retenue. À M = 15 : `c2:0` 5 blocs par état, `c2:1` 6, `c2:2` et `c2:3` 5,
  `c3:0` à `c3:3` 2, `c4:0` à `c4:3` 1 ; aucun bloc en 6, 8 ou 12 px. Type dense `c2:3` : 131,6 Kio/s
  plein temps à 20 états/s, 65,8 à 10 états/s (tenue 6 à 60 Hz). Part minimale du type robuste pour
  D_min : à 10 états/s, `c2:0` 33,6 % (hors de la grille), `c2:1` 20,5 %, `c2:2` 19,6 %, `c3:3`
  42,8 %, `c3:0` et `c4:3` 94,1 % ; à 20 états/s (EM-F sur un hôte à 120 Hz), `c2:0` 16,8 %, `c2:1`
  10,2 %, `c2:2` 9,8 %, `c3:3` 21,4 %, `c3:0` et `c4:3` 47,0 %. Repères de trame à s = 0,5 :
  bandeau 7,5 px et bande de règle 5,0 px, au-dessus du repère mesuré A-d6 (6,67 et 4,34 px) ;
  verrouillage à M = 15 jamais éprouvé (NOT RUN). À M = 12, pour mémoire (verrouillage NOT RUN ;
  bandeau 6,0 px et règle 4,0 px à s = 0,5, sous le repère mesuré) : `c2:0` demande 27,7 % à
  10 états/s.
- **640 × 480** : refusé à M = 20 et à M = 12 (tout M ≥ 8) ; à M = 7 (`default_for`), les types de
  2 px ont 2 blocs par état et `c3:1`, `c3:2` un bloc ; `c2:3` 49,9 Kio/s plein temps à 20 états/s,
  24,9 à 10.

**Prédiction au bas d'échelle face à l'émetteur minimal** (CALCUL par la règle de prédiction figée
de l'ADR 0013 Rév. d, § 10 du `.out` ; HYPOTHÈSE de transfert). Une capture de 640 × 360 qui cadre
la surface de 1280 × 720 est à s = 0,5 : la cellule de 2 px y vaut x = 0,5 × 2 = 1,0 px de mode,
juste au-dessus des points F-t3, F-z3 et F-z3b (0,990 et 0,991 px, captures 1080p de l'écran actuel ;
`f24m.bin` reconstruit au code 0 sur F-t3, Rév. a). La règle interpolée donne I = 0,754 (entre F-t3
et F-r6), la variante prudente I = 0,753 (F-t3) : code admis 2 dans les deux cas. Les cellules de 3,
4 et 8 px sont prédites au code 3 (règle interpolée ; code 0 pour 3 px avec la variante prudente).
La première rédaction de ce plan citait 0,203 bit par symbole (A-d6) : ce point est une capture
720p de l'écran de 3200 × 2000 à l'échelle médiane 0,3335, soit 0,667 px de mode par cellule de 2 px,
et non 1 px ; il ne soutient pas une prédiction négative, qui est retirée. Ni le mode 640 × 360 à
15 i/s, ni sa compression, ni l'optique d'un autre afficheur ne sont représentés par F-t3 : la
prédiction se vérifie en SIMULATION puis en séance.

Lecture (CALCUL, HYPOTHÈSES du `.out`) : sur l'émetteur minimal, la grille minimale ne donne de
points utiles au faible, à 60 Hz, qu'avec un type robuste de 2 px à code fort (`c2:1`, `c2:2`) aux
parts de 20 à 30 % ; ce n'est pas un résultat sur le partage mais sur la géométrie (marges de
20 M px, longueur des blocs, tenue). Ce qui le changerait est listé au § 8 (codes courts, M plus
petit éprouvé, tenue 3 à 60 Hz, blocs sur plusieurs états hors M0).

## 6. Étapes, ce qu'elles permettent de conclure, critères d'arrêt et d'abandon

### 6.1 CALCUL (fait pour le premier jeu, § 7 ; script du § 9)

- Permet : validité du format et émissibilité exacte (blocs par état), NET plein temps, parts
  représentables, table T et repliement par programme, vraies bornes hautes de D(r_min) sous
  l'hypothèse d'admission, coût S par la relation de CU-5, durées de prise par D-k6 et par la règle
  des 300 blocs, états émis et disque, part minimale pour D_min ; conversions des parts entre
  ressources ; prédiction d'information par la règle figée (types FF1 binaires seulement).
- Ne permet pas : aucune admission, aucune perte, aucune GMI mesurée, aucun effet de flou, de
  mouvement, de compression, d'interférence entre voies ; une conclusion sur un mécanisme ne vaut
  que dans le modèle du calcul (par exemple « non émissible sous cette forme », « plancher
  inaccessible sous cette géométrie »), avec cette portée écrite.

### 6.2 SIMULATION

- **Logique** (`fast-logical`, carrousel, pertes par type, arrivées, reprise ; CU-9) : permet de
  conclure sur le transport (couverture par le seul type robuste, t95, critère (e), reprise) ; ne dit
  rien de l'optique.
- **Optique synthétique** (`research/tools/ff1h_croise.sh`, `fast-synth`, `vqlab simulate`) : permet de
  vérifier que la chaîne reconstruit (PASS ou FAIL logiciel), de vérifier le repliement prédit à
  15 i/s, de dimensionner les prises et d'ordonner grossièrement des configurations **sous le modèle
  déclaré** ; ne permet aucune conclusion de marge ni d'admission physique (caméra trop clémente
  avec l'égaliseur, `FF1_A5_types_meles.md` § 5) ; un classement par simulateur n'est admis que si
  K3 de l'ADR 0013 est tenu (calage publié).

### 6.3 REJEU sur captures existantes

Valide (REJEU) seulement quand le champ affiché par la configuration est **identique** à un champ
filmé :

- codes du menu en coset sur les captures FF1 à cellule de 2 px i.i.d. (multi-rendement, oignon ON-D,
  famille (8)) ; outils `ff1-run` (existant) et `ff1-multirate`, `ff1-onion` (lot A3, à construire) ;
- information des cellules de 3, 4 et 8 px sur les captures directes du laboratoire de C0 et de A-d1
  (ancres `bin-c3`, `bin-c4`, `bin-c8`) ;
- conditionnement a posteriori (densité, super-blocs) : valide avec son biais déclaré (voisins non
  contraints, `ARCHITECTURES_mesures_preliminaires.md` § 7).

Jamais valide comme preuve physique : tout rejeu réduit par logiciel (REJEU NON VALIDÉ, D-k5) ; tout
mélange de tailles de cellule dans un état qui n'a pas été filmé ; la chrominance (aucune capture) ;
une cadence d'états ou de capture non filmée. Le REJEU permet de prédire l'admission par type aux
modes filmés ; il ne dit rien de l'interférence entre voies dans un même état (spatial,
superposition), ni du mouvement propre à une prise future.

### 6.4 Séances physiques

Seules elles peuvent fixer un partage (arbitrage § 4). Ordre (précisé par délégation, révisable) :

1. **Séance G** (déjà planifiée, ADR 0013 Rév. d et Rév. e ; NOT RUN) : premiers points physiques
   du temporel, en information pour ce plan (parts de G-C : `c8:0` 5/16, `c4:3` 4/16, `c2:2` 3/16 ;
   G-A : `c2:0` 6/16) ; elle ne remplace aucune séance de grille.
2. **Séance PT-1, invariance à la part** (§ 4.5) : sur EU-REF, deux programmes de mêmes types
   (`c2:3` et le type robuste retenu au § 7) à 3/64 et 19/64 ; E1 et les deux classes faibles
   visées ; 6 poses par récepteur, appariées. Issue : H-INV tenue, non tenue ou non tranchée.
3. **Séances PT-2, grille temporelle** : si H-INV est tenue à un récepteur, les six points s'y
   calculent sur PT-1 et une prise de contrôle à 13/64 vérifie la prédiction ; sinon les six points
   y sont filmés, 10 %, 20 % et 30 % d'abord, puis les points supplémentaires du § 7.
4. **Séance PB, bas d'échelle à 15 i/s** (après l'outillage du § 3.1) : programmes qui tiennent
   R-15 ; au moins les points extrêmes 3/64 et 19/64, les points supplémentaires du § 7 et un
   programme témoin qui ne tient pas R-15 (4/16) ; critère : reconstruction du fichier (SHA-256),
   D(r_min) publié même sous D_min (§ 6.5, A-2).
5. **Séances EM-N et EM-F**, à M = 15, à part, après les outils (§ 8), sous leur propre registre ;
   même règle pour les points extrêmes.
6. **Séances PS, allocation spatiale** : seulement après le lot A6 (codes par classe) ; aux parts où
   la classe robuste a au moins un bloc par état (§ 2.3).
7. **Points iso-coût** des autres mécanismes (§ 2.4), au fil des lots A3, A6, A11, sous les
   critères de l'ADR 0013.

Chaque séance : registre de campagne gelé avant la première prise (ADR 0015 § U9 point 5 ; règles
« -bis » et réplication de l'ADR 0013 Rév. e), module M et format contrôlés valides, toute prise
lancée compte, contrôles d'invalidation écrits d'avance, résultats négatifs publiés. Une prise de
plus de 6 min à la main (par exemple `c8:0` à 3/64 : 377 s, § 7) pose une question de conduite
(fatigue, dérive du cadrage) : le registre déclare d'avance soit une rafale continue, soit un
découpage en reprises (`--resume`) avec sa règle de jonction ; NOT RUN.

### 6.5 Critères d'arrêt et d'abandon, écrits avant les essais

**Arrêt d'un point de grille** (précisé par délégation, révisable) :

- A-1 **Non émissible** : un point dont le format est refusé (`geometry.rs` l. 165-167) ou dont la
  voie robuste n'a aucun bloc par état sur l'émetteur (CALCUL exact) n'est ni simulé ni filmé ; il
  est publié « non émissible sous cette forme » avec la géométrie et le code. Ce n'est pas un
  abandon du mécanisme.
- A-2 **Plancher inaccessible** : un point dont la **vraie borne haute** CALCUL de D(r_min)
  (min(s ; f_capture / f_états) × NET plein temps du type robuste, toutes voies robustes admises)
  est sous D_min n'est pas filmé pour la classe faible concernée ; il est publié comme négatif par
  CALCUL. La moyenne sous phase uniforme n'est jamais employée ici. A-2 **ne s'applique ni à la
  classe du bas d'échelle ni à l'émetteur minimal** tant qu'OU-1 n'est pas fermé (ADR 0015 § U3 bis
  point 4 ; § U8.3) : on y filme au moins les points extrêmes 3/64 et 19/64, avec la reconstruction
  comme critère, et D(r_min) sous D_min est publié comme résultat, sans exclusion. Un point non
  filmé pour la classe faible reste filmé pour les classes plus fortes s'il y est utile.
- A-3 **Échec physique** : à une séance, un point dont la voie robuste n'est admise par D-k2 à aucun
  récepteur faible visé, sur toutes les poses prévues, est publié « non admis » ; les parts plus
  basses du même type robuste ne sont plus filmées pour ce récepteur seulement si H-INV y est tenue ;
  sinon elles restent à filmer.

**Abandon d'un mécanisme « démontré inefficace »** : application à la grille de la règle de l'ADR
0015 § U8, « Abandon d'une piste » (complément du 2026-12-06), sans la durcir (précisé par
délégation, révisable). Toutes les conditions sont requises :

- B-1 **Évaluation sérieuse** (condition 1 de § U8) : le mécanisme a été réellement conduit selon
  ce plan, au moins jusqu'à l'étape que ses outils permettent (CALCUL ; SIMULATION avec sa meilleure
  variante quand l'outil existe ; REJEU quand il est valide au sens du § 6.3 ; séance quand elle
  est possible), aux codes du registre (D2.5, D2.7) et dans les deux colonnes d'égaliseur (E7) ;
  ses propres conditions d'entrée (ondelettes : K9 ; chrominance : K13 (6)) remplies ou constatées
  impossibles, ce qui est écrit. Un mécanisme jamais conduit n'est pas abandonné : il reste
  NOT RUN, avec la raison (outil absent, condition d'entrée non remplie).
- B-2 **Inefficacité démontrée, avec sa portée** (condition 2 de § U8) : par MESURE, REJEU,
  SIMULATION, CALCUL ou TEST, le mécanisme est sous l'enveloppe de partage au même D(r_min) à tous
  les points évalués. Avec des données appariées (MESURE, REJEU), la borne haute à 95 % de l'écart
  apparié est négative (lecture de K5 (a) et K6 de l'ADR 0013) ; avec un CALCUL ou une SIMULATION,
  l'écart est négatif dans le modèle, sous ses hypothèses écrites. L'abandon ne vaut que **dans la
  portée démontrée** (modèle, émetteur, récepteurs, parts, détecteur), écrite dans la décision :
  par exemple « abandonné en SIMULATION sur EU-REF, récepteurs E1 à E5', détecteur conjoint ».
- B-3 **Aucun avantage mesuré ailleurs** : il n'est meilleur sur aucun axe ni attribut du § 4.2
  **effectivement mesuré** pour lui. Les axes non mesurés (énergie, confort, types inconnus, par
  exemple) sont publiés « non mesurés » et listés comme ce qui pourrait rouvrir la piste ; ils
  n'empêchent pas l'abandon.
- B-4 **Justification écrite et conservée** (condition 3 de § U8) : rapport daté qui nomme la
  piste, cite les pièces, publie tous les points (K14), donne la portée et dit quelle variante ou
  quelle condition pourrait rouvrir la piste ; une variante nouvelle (différence écrite) peut être
  présentée plus tard, l'échec de la précédente restant publié.

Le multiplexage temporel n'est pas soumis aux règles B : il définit la grille et l'enveloppe de ce
plan (§ 2.4). Cela ne lui donne aucun statut dans K13 de l'ADR 0013. Un abandon prononcé dans la
grille de ce plan ne retire ni FF1 ni Haar des tableaux de l'ADR 0013 (K9, K13 (1) et (2)) ; les
abandons de K13 restent ceux de l'ADR 0013.

### 6.6 Après les mesures : ce qui est remis au propriétaire

Une proposition de lecture, jamais une décision (OU-4 reste : « propriétaire »). Règle de lecture
proposée, fixée maintenant (précisé par délégation, révisable par le propriétaire) : pour chaque
émetteur et chaque classe faible visée, la configuration de plus petit C_U(r_max) parmi celles où
r_min compte (D-k7 (i), (ii), (iii), (v)) ; à égalité (« non tranché »), la moins coûteuse en calcul
(M5b), puis la moins exigeante en confort (CU-12 (a)), puis la plus simple ; si aucune ne fait
compter r_min, la frontière est publiée sans proposition. La décision se consigne par révision datée
de l'ADR 0015 (§ U8.3, § U9 point 4), avant la première prise de la campagne qui la lit.

## 7. Premier jeu de configurations à simuler, chiffré, et ordre de priorité

Tous les chiffres de cette section sont des **CALCULS** (§ 9), sous les hypothèses écrites dans le
`.out` : le fort admet les deux types, le faible le seul type robuste ; aucune admission n'est
prédite ici sauf au § 10 du `.out`. D_min = 10,67 Kio/s (NET D5) sert au sens de D-k7 (iii) et de
la règle A-2 ; la cible indicative du bas d'échelle, 10 Kio/s de débit utile, est d'une autre
catégorie et n'est pas un seuil de ce plan (ADR 0015 § U3 bis point 4). L'application de D_min à la
classe du bas d'échelle restant ouverte (OU-1 reste), la règle A-2 n'y arrête rien (§ 6.5).

**NET D5 plein temps par type** (EU-REF, M = 20, 20 états/s, Kio/s) : `c2:3` 1 601,3 (= NET*) ;
`c2:0` 784,8 ; `c3:0` 349,3 ; `c4:3` 376,5 ; `c4:0` 186,0 ; `c6:0` 77,1 ; `c8:0` 36,3 ; `c12:0` 9,1.
Meilleur type monocouche prédit par récepteur (ADR 0013 Rév. d, CALCUL, HYPOTHÈSE croisée en E3 et
au-delà) : E1 `c2:3` ; E2 `c2:2` ; E3 `c2:1` ; E4 `c3:0` ; E5' et E5 `c6:0` ; E6 aucun.

**Multiplexage temporel à deux types sur EU-REF** (`c2:3` + robuste), parts de la grille minimale
réalisées (3/64, 3/32, 5/32, 13/64, 4/16, 19/64), capture qui voit tous les états :

| Robuste | Part minimale pour D_min | D(faible) aux six points (Kio/s) | C_U(r_max) = S aux six points | Classe faible visée |
|---|---|---|---|---|
| `c4:3` | 2,83 % (2/64) | 17,65 ; 35,30 ; 58,83 ; 76,48 ; 94,13 ; 111,78 | 3,59 ; 7,17 ; 11,95 ; 15,54 ; 19,12 ; 22,71 % | E3, E4 |
| `c3:0` | 3,05 % (2/64) | 16,37 ; 32,75 ; 54,58 ; 70,95 ; 87,33 ; 103,70 | 3,67 ; 7,33 ; 12,22 ; 15,88 ; 19,55 ; 23,21 % | E4 |
| `c6:0` | 13,83 % (9/64) | 3,61 ; 7,23 ; 12,05 ; 15,66 ; 19,28 ; 22,89 | 4,46 ; 8,92 ; 14,87 ; 19,33 ; 23,80 ; 28,26 % | E5', E5, bas d'échelle |
| `c8:0` | 29,39 % (19/64) | 1,70 ; 3,40 ; 5,67 ; 7,37 ; 9,07 ; 10,77 | 4,58 ; 9,16 ; 15,27 ; 19,85 ; 24,43 ; 29,01 % | E5', E5, bas d'échelle |
| `c2:0` (8-MR) | 1,36 % | 36,79 ; 73,57 ; 122,62 ; 159,41 ; 196,20 ; 232,98 | 2,39 ; 4,78 ; 7,97 ; 10,36 ; 12,75 ; 15,14 % | E3 (prédiction croisée) |

Lecture : avec `c8:0`, seul le point 30 % passe D_min (de 0,1 Kio/s) ; avec `c6:0`, les points 15 à
30 % ; la part minimale est imposée par la classe faible visée et non choisie.

**Capture à 15 i/s** (bas d'échelle ; § 7 du `.out`). HYPOTHÈSES : prise instantanée, rapport
exact des cadences, phase fixe sur la prise et uniforme sur l'ensemble des prises (compteur initial
tiré par l'émetteur). À 20 états/s, la caméra voit 3 états sur 4 et manque, à chaque phase, tous
les états d'un même résidu modulo 4 (p ∈ {16, 32, 64} est multiple de 4) ; la règle de disposition
place les états d'un type à écarts ⌊p/k⌋ ou ⌈p/k⌉ (`program.rs` l. 226-229). Conséquences :

- **vraie borne haute** : D(faible) ≤ min(s ; 15 / f) × NET plein temps, soit s × NET pour s ≤ 0,75 ;
  la part minimale pour D_min en phase favorable est celle du tableau ci-dessus (29,4 % pour
  `c8:0`) ;
- **moyenne sous phase uniforme** (HYPOTHÈSE, pas une borne) : 0,75 × s × NET, d'où 18,4 % (`c6:0`)
  et 39,2 % (`c8:0`) ; la première rédaction de ce plan la présentait à tort comme une borne haute ;
- **part garantie à toute phase** (deux types, p ∈ {16, 32, 64}) : `c4:3` 3/64 (4,7 %), `c3:0` 3/64,
  `c6:0` 13/64 (20,3 %), `c8:0` 27/64 (42,2 %, hors de la grille minimale) ; à 15 états/s (tenue 8 à
  120 Hz), tous les états sont vus et le NET baisse d'autant (`c8:0` : 13/32, 40,6 %) ; à 10 états/s
  (60 Hz), `c8:0` 19/32 (59,4 %) ;
- **programmes du registre de G** (information) : G-C voit au pire 40 % de ses états `c8:0` et 25 %
  de ses états `c4:3` ; G-A au pire 66,7 % de ses états `c2:0` ; P-A (4/16) aucun, comme le montre le
  TEST du dépôt. Avec une dérive des horloges, la phase tourne et la moyenne s'approche de 75 % sur
  une longue prise, avec des coupures de durée non calculée.

**Critère R-15** (écrit avant les essais ; précisé par délégation, révisable par le propriétaire) :
un programme destiné à une capture à 15 i/s face à 20 états/s n'est retenu que si (a) aucun résidu
modulo 4 ne porte plus de ⌈k/4⌉ de ses k états robustes et (b) k ≥ 3, ce qui garantit à toute phase
au moins k − ⌈k/4⌉ états robustes vus par période (au moins 60 %). Parmi les candidats voisins d'un
point (§ 3 du `.out`), le plus proche qui tient R-15 est pris ; à défaut, la part la plus proche qui
le tient, avec l'écart publié. Résultat : 3/64, 3/32, 5/32, 13/64 et 19/64 tiennent R-15 ; **aucune
part de 25 % ne le tient** (4/16, 8/32 et 16/64 mettent tous les états robustes sur un même
résidu) : 15/64 (23,4 %) la remplace pour ces prises, et 4/16 reste filmé comme témoin négatif.

**Points supplémentaires déclarés avant les essais** (grille minimale, arbitrage § 4 :
« notamment » ; précisé par délégation, révisable par le propriétaire) : part minimale pour D_min
de chaque type robuste (`c2:0` 1/64, `c4:3` et `c3:0` 2/64, `c6:0` 9/64, `c8:0` 19/64, déjà au point
30 %) ; pour la capture à 15 i/s, 35 % et 40 % (réalisés 11/32 = 34,4 % et 13/32 = 40,6 %, qui
tiennent R-15) et la part garantie de `c8:0`, 27/64 (42,2 %) ; sur l'émetteur minimal à 10 états/s,
la part minimale pour D_min de `c2:0`, 22/64 (34,4 %).

**Priorités du premier jeu de SIMULATION** (précisé par délégation, révisable ; aucune n'est lancée
par ce plan) :

| Priorité | Configuration | Outil (existant ou à adapter) | But |
|---|---|---|---|
| 1 | Temporel EU-REF, `c2:3` + `c4:3`, six parts ; récepteurs E1, E3, E4 | `research/tools/ff1h_croise.sh --program "c2:3x61,c4:3x3"` … (existant) | courbe complète d'un type robuste lu jusqu'en E4 ; contrôle de la relation de CU-5 |
| 1 | Temporel EU-REF, `c2:3` + `c6:0` et `c2:3` + `c8:0`, six parts ; E1, E4, E5' | idem | coût de la classe la plus faible ; points sous D_min publiés comme tels |
| 2 | Caméra à 15 i/s en E5' : programmes qui tiennent R-15 (3/64, 3/32, 5/32, 13/64, 15/64, 19/64, 11/32, 13/32, 27/64) et le témoin 4/16 ; programme à tenue 8 (15 états/s) | `fast-synth --fps` (existant) ; option à passer par `ff1h_croise.sh` (à adapter, § 3.1) | vérifier le repliement prédit ; hybride H-b à concevoir si l'écart est fort |
| 2 | EM-N / EM-F en pixels : 1280 × 720, **M = 15** puis 12 (pour mémoire), `c2:3` + `c2:0`, `c2:1`, `c2:2`, `c3:3` ; 20 et 10 états/s ; récepteur à s = 0,5 | `--screen 1280x720 --module 15` (existant) ; `--hz 60` à passer (à adapter) | confirmer en SIMULATION le constat de géométrie et la prédiction du § 5.3 ; formats contrôlés valides avant lancement |
| 3 | Temporel à trois types (H-a), `c2:3` + `c4:3` + `c8:0`, robustes à 13/64 et 19/64 | `ff1h_croise.sh` (existant) | servir E4 et E5' à la fois ; comparer à G-C |
| 3 | Spatial au laboratoire, `binary_mix` 2 px + 4 px et 2 px + 8 px, f ∈ {10, 20, 30 %} | `vqlab simulate` (existant, information et RS dur seulement ; codes par classe : lot A6) | position face au temporel à part égale ; quantification en blocs |
| 4 | Points iso-coût : ON-D9, ON-D4 (REJEU en coset, après A3) ; H2{1,3} (après A6) ; superposition (après l'égaliseur multiniveau) | lots A3, A6 | règle du § 2.4 |
| hors jeu | Ondelettes ; chrominance | conditions d'entrée du § 3.4 et du § 3.5 | NOT RUN tant qu'elles ne sont pas remplies |

**Dimensionnement** (CALCUL, § 11 du `.out` ; F = 512 Kio, minimum de D-k7 (v) ; prise d'un récepteur
= max(D-k6 ; 300 blocs de chaque type qu'il juge, D-k2 (c)) ; états émis = (prise la plus longue
+ 2) × 20, `research/tools/ff1h_croise.sh` l. 96 ; images brutes de 6,4 Mo par état, `--store raw`, l. 143 ;
refus si moins de 6 Go resteraient libres, l. 115-121) :

| Programme | Prises (E1 ; faibles) | États émis | Images brutes | Plus gros jeu filmé | Pointe de disque |
|---|---|---|---|---|---|
| `c2:3` + `c4:3`, 30 % → 5 % | 4 à 23 s ; 6 à 37 s | 160 à 780 | 1,0 à 5,0 Go | 1,2 à 6,0 Go | 2,3 à 11,0 Go |
| `c2:3` + `c6:0`, 30 % → 5 % | 9 à 54 s ; 28 à 178 s | 600 à 3 600 | 3,8 à 23,0 Go | 2,5 à 13,7 Go | 6,3 à 36,7 Go |
| `c2:3` + `c8:0`, 30 % → 5 % | 17 à 107 s ; 60 à 377 s | 1 240 à 7 580 | 7,9 à 48,5 Go | 4,5 à 26,9 Go | 12,4 à 75,4 Go |

Les 18 programmes émettent 28 920 états, soit 24,1 fois G-C (1 200 états), et écrivent 185,1 Go
d'images brutes au total (supprimées après chaque programme). La durée de calcul n'est pas
mesurée : si elle suit le nombre d'états émis (HYPOTHÈSE, repère G-C à deux flous ≈ 56 min,
`FF1_A5_types_meles.md` § 3), elle serait de l'ordre de 22 h ; l'estimation de 8,5 à 16,9 h de la
première rédaction, qui extrapolait des prises de 13 à 58 s, est retirée. Ordre de lancement : par
pointe de disque croissante (30 % vers 5 %, `c4:3`, puis `c6:0`, puis `c8:0`), le premier programme
servant à mesurer la durée réelle avant les autres ; un programme dont la pointe dépasse le disque
libre de la machine n'est pas lancé et est publié « non lancé faute de disque », ce qui n'est pas un
résultat sur le mécanisme. Tout lancement attend la fin de la reconstruction des binaires en cours.

## 8. Ce qui reste ouvert, ce qui le fermera

| Point ouvert | Ce qui le fermera | Qui |
|---|---|---|
| Partage définitif (mécanisme, part, plancher de η_r, S_max) | séances du § 6.4, frontière publiée, révision datée de l'ADR 0015 (OU-4 reste) | propriétaire |
| H-INV (invariance de l'admission à la part) | séance PT-1, test du § 4.5 | équipe |
| Application de D_min au bas d'échelle et sur l'émetteur minimal (règle A-2 suspendue) | révision datée de l'ADR 0015 fermant OU-1 | propriétaire, sur proposition de l'équipe |
| Points utiles sur l'émetteur minimal (EM-N, EM-F) | outils : codes courts pour grandes cellules (ADR 0013 Rév. h, « codes courts pour les grandes cellules »), M = 15 puis plus petit éprouvé en verrouillage, tenue 3 à 60 Hz ou cadence équivalente ; puis SIMULATION et séance | équipe ; décision de format dans l'espace expérimental (DEC-02) |
| Raisonnement « à M = 20 » de l'ADR 0015 § U7 point 6 sur la surface de 1280 × 720, où le format refuse M = 20 (sa conclusion pour `c8:0` tient à M = 15 et 12, sans bloc de 8 px : CALCUL, § 6 du `.out`) | lot qui révise l'ADR 0015 ; à vérifier au texte du commit qui fige | lot ADR |
| Capture à 15 i/s | adaptation des outils de G (§ 3.1) limitée aux programmes qui tiennent R-15 ; vérification que le S24+ offre 640 × 360 à 15 i/s (NON VÉRIFIÉ) | équipe |
| Méthodes de mesure des descripteurs d'émetteur (ADR 0017 § 4.1), et des deux ajouts de ce plan (courbe de tons, réponse temporelle) | QUAL-I2-05 ; fiches de QUAL-I2-06 | équipe |
| Allocation spatiale dans le produit | décision après les séances PS ; révision de l'ADR 0012 si retenue | équipe, puis propriétaire |
| Ondelettes, chrominance | K9 ; K13 (6) de l'ADR 0013 | équipe |
| Accumulation entre états (M1) | révision A16 de l'ADR 0013 | équipe |
| Confort des configurations | outil REC-CONF-02, puis seuils (OU-5 reste) | équipe, puis propriétaire |
| Second récepteur hétérogène | matériel (OU-7 reste) ; écart jugé par C-8 | propriétaire |

**Lignes de backlog** (rendues mot pour mot dans le compte rendu du lot ; le fichier
`docs/backlog.csv` n'est pas modifié par ce plan) : modification de REC-PART-01 ; création de
REC-PART-02 à REC-PART-08.

## 9. Régénérer

Script et sortie : `research/reports/data/partage_flux/plan_grille.py` et `plan_grille.out` (Python
standard, aucune lecture de capture). Les assertions du § 1 contrôlent la géométrie contre la table
D4 de l'ADR 0012, les comptes de cellules de `FF1_A5_types_meles.md` § 4, NET* = 1 601,3 et
`c8:0` × 5/16 = 11,3 Kio/s de la Rév. d, la validité du format (`geometry.rs` l. 165-167) et
`default_for` (l. 130-138) sur les quatre écrans, la table T contre les vecteurs G-A, G-C, P-A et
P-C des tests de `program.rs` (l. 505-535), et le battement de P-A à 15 i/s contre le TEST de
`ff1h_e2e.rs` (l. 798-846). Toute combinaison refusée par le format est imprimée « REFUSÉ par le
format » sans capacité.

```text
cd research/reports/data/partage_flux
python -I -B -X utf8 plan_grille.py > plan_grille.out
```

Empreintes SHA-256 au moment de la rédaction : `plan_grille.py`
e3bb218bcfae5793d1359040fe9e07a7f162811b4003ff5958c1a9fcc76b912d ; `plan_grille.out`
787cd8d2561dd45ae80a8e2d02bd67c1dbc1cfe9722ff138056fc41057f3a259. Le gel du plan inscrit les empreintes du plan, du script et de la sortie au commit
qui les ajoute.
