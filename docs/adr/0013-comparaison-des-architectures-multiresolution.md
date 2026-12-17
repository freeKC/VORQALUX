# ADR 0013 : Comparaison des architectures multirésolution (huit architectures, règles d'équité, critères écrits d'avance, démonstration du point G)

Date : 2026-12-05 ; Statut : proposé par le workflow de conception (trois propositions, trois
juges, deux travaux d'appui, synthèse), corrigé après cinq relectures adverses (tours 1 à 5),
simplifié par la décision D-j, prise par délégation du propriétaire (accumulation entre états sortie
des critères), et clos au tour 6 (quatre derniers constats ; section « Corrections après relecture » à la
fin). **À committer avant l'analyse de toute donnée de
la séance C0** : c'est l'enregistrement préalable des critères, des règles d'équité et des
prédictions. Rien n'est implémenté. Plan opérationnel : `research/reports/ARCHITECTURES_plan.md`.

**Lecture rapide.** Huit architectures sont construites et comparées dans les mêmes conditions :
(1) FF1 binaire dense, référence ; (2) Haar optimisé ; (3) densité contrôlée (bloc 2 × 2 {1,3} et
variantes) ; (4) hybride à allocation spatiale ; (5) oignon par densité ; (6) luminance haute
résolution et chrominance basse ; (7) plusieurs cadences ; (8) monocouche dense dont seul le code
change (8-MR : plusieurs rendements à motif fixe). Décidé : règles d'équité (même surface, tenue 6,
même dynamique, même menu de codes figés d'avance pour candidats, ancres et FF1*), métriques de la
frontière de Pareto, critères K1 à K16 et KG, prédictions, tous en régime M0 (au plus 2 états de
valeurs souples). Chemin vers G : C0 (calage, prête) → porte P1 (K4) sur la paire F-r6 / F-t3 → lot
produit 8-MR → séance G en 3840 × 2160 et 1920 × 1080 (« G démontré hors ligne », G-R admise) ; à
défaut, « G partielle » en 2560 × 1440 (non démonstrative), ou aucune G avec (8) ; en parallèle,
G-bis planifiée d'office pour la meilleure architecture à couches après S2. Non décidé : toute
accumulation entre états (régime M1 : 8-IR, 8-CH, couches accumulées), axe d'étude émulé hors
critères (annexe A) ; une révision nommée de cet ADR (lot A16, après C0 et S1) l'ouvrira ou non.

Étiquettes : **MESURE** (physique), **REJEU** (recalcul hors ligne sur une capture réelle),
**REJEU NON VALIDÉ** (capture 4K réduite numériquement pour émuler un récepteur moins défini),
**TEST**, **SIMULATION**, **CALCUL** (arithmétique explicite), **NOT RUN**, **HYPOTHÈSE**. Chaque
nombre renvoie à sa source ou à son calcul. Aucune durée de calcul n'est donnée comme performance ;
les durées de développement et de séance sont des estimations de conduite (HYPOTHÈSE).

Sources : `docs/DIRECTIVE_2026-12-05.md` (DIR) ; `STATUS.md` ; `research/reports/ANTERIORITE_multipriorite.md`
(ANT) ; `research/reports/CAPACITE_budget.md` (CAP) ; `research/reports/MULTIRECEPTEURS_preuves.md` (MR) et
`research/reports/data/multirecepteurs/falaise_ff1_codes.csv` ; `research/reports/FF1_L8_banc_S24.md` (BANC) ;
`research/reports/FF1_bord_gauche.md` § 10 (EG) ; `research/reports/FF1_seanceB.md` (SB) ;
`research/reports/ARCHITECTURES_mesures_preliminaires.md` (PRE) ; ADR 0012 ; `research/lab/docs/MODULATIONS.md`
(MOD), `CODES.md`, `FORMAT.md` ; calculs refaits à la relecture (CALC,
`research/reports/data/architectures_plan/`) : `famille_d1`, `volumes`, `tour2` à `tour5` (`.py` et
`.out`), régénérés par `commandes.txt` et la ligne d'usage de l'en-tête de chaque `tourN.py`
(`tour5` : seuils de GMI du menu élargi, P20, captures R2, mémoire à P = 2). Hors dépôt : les trois propositions
`D:/dev/VORQALUX/work/q123/conception/proposition_{information,modulation,reel}.md`, la note de
faisabilité du multi-rendement `D:/dev/VORQALUX/work/q123/conception/multi_rendement.md` (MRD) et le
plan de séance `D:/dev/VORQALUX/work/lab/seanceC0-20261205/plan_C0.tsv` (C0).

## Contexte

### Ce qui est acquis (non redémontré ici)

| Fait | Valeur | Étiquette, source |
|---|---|---|
| FF1, débit utile de fichier en 4K, quatre rafales, décodage hors ligne | 977,8 (F-r1, code 1, tenue 8) ; 1 303,5 (F-r2, code 3, tenue 8) ; 1 745,4 (F-r3, code 3, tenue 6) ; 1 990,5 Kio/s (F-r4, code 5 expérimental, tenue 6, 4,15 % de blocs perdus : la plus rapide) | MESURE, SB |
| FF1, NET D5 (ε = 10 %) si toute l'émission F-r3 était à un code, ÷1 | code 0 : 784,8 ; code 3 : 1 601,3 ; code 4 : 1 791,9 Kio/s | REJEU, MR § 4.2 |
| Information par cellule de 2 px, 4K | 0,81 à 0,91 (produit) ; 0,94 à 0,98 avec l'égaliseur à voisinage | REJEU, EG § 10 |
| GMI par cellule, récepteurs émulés | 0,704 / 0,537 (÷1,5 / ÷2, flou ajouté 0) ; 0,335 / 0,203 (flou ajouté 0,8 px) | REJEU NON VALIDÉ, MR § 4.2 |
| Falaise par code, ÷2 | flou 0 : code 0 sans perte, code 1 perd 96,9 % ; flou 0,8 : tous les codes perdent 100 % | REJEU NON VALIDÉ, MR § 4.2 |
| Haar sous contrainte de crête | 0,0 % de gain sur le meilleur schéma conventionnel | CALCUL, MR § 6 |
| Antériorité | principe ancien ; « densité + arrangement » antériorisé (US 5 153 418) ; bloc {1,3} = translaté du code de parité (0,75 bit par cellule, base à −6 dB) ; étalon = diffusion statique (Shulman et Feder 2000) | ANT § 0, § 3.2, § 4.2 |
| Bloc 2 × 2 {1,3} conditionné dans le champ i.i.d. de F-r3 | fort 0,720 contre 0,869 bit par cellule (−17 %), 0,715 contre 0,936 avec un détecteur conjoint (−24 %) ; bit de densité sur la moyenne du bloc 0,927 / 0,620 / 0,311 bit par bloc (÷2 flou 0, ÷2 flou 0,8, ÷3 flou 0,8) | REJEU et REJEU NON VALIDÉ, PRE § 0 |
| Cellule minoritaire au fort | noire seule dans un bloc blanc fausse à 24,3 %, blanche seule 5,9 % ; noire isolée (8 voisines blanches) 82,5 % | REJEU, PRE § 4 |
| Partage libre / super-blocs au récepteur ÷3 flou 0,8 | fort 0,774 à 0,895 bit par cellule pour le même débit faible, contre 0,72 pour {1,3} | CALCUL sur REJEU, PRE § 5.3 |
| Multi-rendement FF1 (part f d'états au code 0), NET D5 de D1 | programme que la règle D2.8 fixerait sur F-r3 : type dense code 3 sans égaliseur (GMI 0,866) → D(R1) 1 497,3 / 1 341,2 / 1 081,1 Kio/s pour 100 / 250 / 500 Kio/s garantis à ÷2 flou 0 ; code 4 avec égaliseur (GMI 0,944) → 1 663,5 / 1 471,1 / 1 150,2 ; rien ne sert le faible à flou 0,8 ; au meilleur code a posteriori (bornes, hors D2.8) : coût 7,2 / 17,9 / 35,8 % sans égaliseur, 7,7 / 19,3 / 38,6 % avec | CALCUL sur REJEU et REJEU NON VALIDÉ, CALC `tour2.out` § 3 et `famille_d1.out` (MRD § 0, à ε adaptatif, autre convention, non repris) |
| Récepteur actuel et changement de code d'un état à l'autre | traité comme une nouvelle émission (`same_session`, `crates/fast/src/ff1/banner.rs` l. 141-143) ; émetteur à un seul m et un seul B (`crates/sched/src/fast.rs`) ; effort d'un multi-rendement : révision de l'ADR 0012 (D1, D2, D4, D5, D10), ≈ 20 fichiers, 1 500 à 2 500 lignes, lot de la taille de L4 | lecture du code, HYPOTHÈSE d'effort, MRD § 0 |
| Téléphone | un seul S24+ ; temps réel FF1 tenu avec 4 fils de front une fois bridé, marge entre × 1,25 et × 1,5, mémoire 315 à 386 Mio | TEST, BANC § 0 |
| Résidu stable dans le temps | 83 à 89 % du résidu ne change pas d'une image à l'autre | REJEU, CAP § 2.2 |
| Décision de l'utilisateur (10 h 00) | deux récepteurs = le S24+ dans des modes de capture différents, en séquence | STATUS |

### Ce qui manque

- Aucune capture directe en 2560 × 1440, 1920 × 1080 ou 1280 × 720 : le flou réel des modes moins
  définis est inconnu et décide de tout (selon qu'il ressemble au rejeu « flou 0 » ou « flou 0,8 »,
  le code 0 passe à ÷2 ou rien ne passe). La séance C0 est prête et le mesure sans développement.
- Aucune émission à couches filmée à plus d'une définition ; aucune architecture (3), (5), (6), (7)
  ou (8) n'a jamais été affichée.
- Aucune chrominance filmée sur le téléphone réel (`chroma=true` jamais essayé hors émulateur).
- Aucune mesure d'énergie (impossible en charge USB, BANC § 5).

### Base retenue et greffes

Base : la proposition « contraintes du réel d'abord », classée première par les trois juges (8 ; 7,5 ;
8 sur 10). Greffes :

- de la proposition « théorie de l'information » : repère de diffusion statique et efficacité eᵢ par
  récepteur ; registre de prédictions et critère de réfutation de la thèse ; porte de décision sur
  l'axe codage avant tout développement produit ; famille de codes ouverte à toutes (rendements bas
  1/4 et 1/6) ; protocole énergétique à ordre tiré au sort ; son régime de mémoire M1 (accumulation)
  n'est, dans cette version, qu'un axe d'étude (annexe A) ;
- de la proposition « modulation et décodage d'abord » : variantes de densité contrôlée, Gray,
  démappeur conjoint en deux options, égaliseur cellule et bloc ; « oignon par densité » (champ
  exactement i.i.d.) ; Haar défendu à son meilleur ; témoin de fuite ; opérations par cellule ; mots
  uniformes réservés aux pilotes ; décodage à froid de chaque capture ;
- des travaux d'appui : PRE prime pour la piste (3) ; MRD fixe l'effort réel du multi-rendement.

### Erreurs relevées dans les propositions et corrigées ici

| Affirmation | Correction | Preuve |
|---|---|---|
| Plan C0 lu sans F-z5, F-z3, F-z6, « ≈ 28 Gio » (information) | Le plan contient F-z5, F-z3, F-z6 (code 0) : 21,4 Gio pour une rafale par étape, 28,6 avec le contrôle 4K F-r1 | somme de la colonne `gib` de C0 |
| Tous les modes faibles de C0 à 60 i/s ou mêlés | Toutes les étapes de C0 sont à 30 i/s, F-z6 (1280 × 720) compris ; R4 et R5 à 60 i/s n'y sont pas | C0, colonne `fps` |
| κ ∈ [0,81 ; 0,92] | Le seuil R / GMI se situe entre 0,863 (plus haut rapport qui passe) et 0,921 (plus bas qui échoue) ; 0,85 reste un choix prudent | `falaise_ff1_codes.csv` |
| « Kio/s utiles » de 1 765 et 1 975 (codes 3 et 4) | Débits BRUTS de code ; NET D5 : 1 601,3 et 1 791,9 ; débit de fichier mesuré au code 3 : 1 745,4 | MR § 4.2, SB |
| Étalon D* = 1 929 Kio/s « borne » | Sous le point NET du code 4 déjà atteint : ce n'est pas une borne ; renommé **repère** et exprimé en NET (D1) | CALCUL |
| Critère G « fort ≥ 1,5 × faible » | Critère déjà enregistré : faible ≤ 0,5 × fort (MR § 7.2) ; repris sans assouplissement | MR § 7.2 |
| Haar « niveaux 0,5 ∓ Δ_B, Δ_B + 3Σa = 0,5 » avec Δ_B = 0,5 | Convention unique ici : B = 0,5 ± Δ, Δ + 3Σa ≤ 0,5 ; « Δ_B = 0,5 » y vaut Δ = 0,25 | CALCUL |
| Mémoire de (8b) « 8 Mio à R = 0,15 : ≈ 450 Mbit » | 8 × 1 048 576 × 8 / 0,15 ≈ 447 millions de valeurs souples, ≈ 447 Mo en 8 bits | CALCUL |
| Coût LDPC de FF1 avec 2,42 itérations (tenue 8) | À 20 états/s (F-r3), 3,36 itérations : ≈ 8 × 3,8 × 3,36 ≈ 102 opérations par bit codé au lieu de ≈ 74 | CALCUL, STATUS |
| Modèle spatial « à 0,04 bit près » avec σ_n = 0,13 | Le tableau de calage publié est à σ_n = 0,12 ; tout modèle utilisé en présélection publie son calage au paramètre retenu (K3) | proposition « modulation » § 5 |
| Égaliseur linéaire au faible : × 1,34 à × 1,44 d'information (modèle) | Gain mesuré seulement en 4K : × 1,077 à × 1,167 ; sous la 4K, extrapolation non mesurée | EG § 10 |
| FF1-H : « quelques jours » | Lot de la taille de L4 (≈ 20 fichiers, 1 500 à 2 500 lignes) avec révision de l'ADR 0012 | MRD § 0 |
| Programmes FF1-H chiffrés à tenue 8 (F-r2) contre une référence à tenue 6 | Cadence commune tenue 6 (D4, E2) ; le sacrifice se mesure contre FF1 à tenue 6 | SB |
| G-0 réaliste en 1920 × 1080 | À ÷2 flou 0, le code 0 passe à 100 % et le code 1 à 3,1 % : aucune zone partielle 20 à 80 % ; G-0 n'est qu'un essai de protocole | MR § 4.2 |
| Capture 1080p60 de 90 s pour G | 10,4 Gio : au-delà des ≈ 10 Go écrits d'affilée par le téléphone ; règles : ≤ 7,2 Gio par capture, ≤ 8 Gio de rafales non rapatriées avant toute rafale (garde-fou `--max-unpulled-gib` de `research/lab/tools/lab-run.sh`, refus en code 27) | MR § 7, `lab-run.sh` l. 78-84 et 908-923, CALCUL |
| Fichier de G de 4 Mio | Le fort finirait en ≈ 2 à 3 s, débit dominé par l'acquisition ; règle de taille en D10 | CALCUL |
| Oignon à débit plein (ON-D9, O9) sans mention de Δw = 1 | Écart déclaré à ANT § 8 point 7 ; propagation mesurée (D3, (5)) | ANT § 8 |
| Chase « sans changement » du transport | Réémet les mêmes symboles, contre DIR C et ADR 0012 D5 : 8-CH n'est jamais le signal de G (D3, (8)) | DIR C, ADR 0012 D5 |
| « Lot T3 en parallèle de T1 », mesure de (5) et (8b) dès l'analyse de C0 (modulation) | Les décodeurs et émulateurs doivent d'abord exister ; ordre corrigé dans les lots | - |

## Décision

### D0 : Thèse de travail et ce qui la réfuterait

Thèse retenue, à mettre à l'épreuve et non à défendre : **jusqu'à 1920 × 1080, la compatibilité
multirésolution s'obtient d'abord par le codage d'une monocouche binaire dense (famille (8)) ; une
modulation à couches n'est prédite utile qu'en dessous (1280 × 720) ou sous un flou fort.** Appuis :
PRE (le binaire libre porte au faible au moins autant que la piste (3) avec un détecteur conjoint, sauf
au récepteur le plus faible) ; ANT § 4.2 ; rapports 2 px / 4 px par unité de surface de 1,55 (÷2 flou
0) et 0,91 (÷2 flou 0,8) (CALCUL sur MR § 3.3, REJEU NON VALIDÉ). Critère de réfutation : K12, jugé
en régime M0, des deux côtés aux codes du même menu. Aucune architecture n'est écartée par cette
thèse : toutes sont construites et filmées (D3, K5). Elle ne donne pas non plus d'accès privilégié
au point G : la famille (8) y accède par la porte P1 (K4) ; la meilleure architecture à couches y
accède par une séance G-bis planifiée d'office, sous la même borne de débit et sans avoir à passer
au-dessus de l'enveloppe (D10) ; chacune publie son surcoût avant sa séance.

### D1 : Conventions

- **Débits.** Deux grandeurs, jamais mêlées : (a) **débit de fichier** = taille du fichier /
  (horodatage capteur de l'image qui complète le dernier chunk − première image), SHA-256 vérifié
  (convention SB) ; (b) **NET D5** = débit brut de symboles de données × 0,998 / 1,10 (marge
  **ε = 10 % fixe**), publié seulement si ε = 10 % couvre les pertes mesurées par la règle D5 de
  l'ADR 0012 (ε_D5 ≤ 10 %), sinon « non publiable » (convention MR § 4.2, colonne `net_0.1` de
  `falaise_ff1_codes.csv`, redonnée à 0,04 Kio/s près par CALC `famille_d1.out`). Pour une émission
  à plusieurs couches ou types d'états, la règle s'applique **couche par couche** (une plage codée
  et un tourniquet par couche) ; le débit d'un récepteur est la somme des NET D5 des couches qu'il
  couvre. **Aucun autre NET n'est admis** (un NET à ε adaptatif, comme MRD § 2, n'est jamais comparé
  à un NET D5 ni utilisé dans un critère). **Un critère ne lit qu'une grandeur** : un seuil écrit en
  NET D5 (K4 et sa confirmation, K5 à K7, K16) n'est jamais confronté à un débit de fichier, ni
  l'inverse (le débit de fichier ne sert qu'à KG point 4 et au compte rendu de G). Un débit brut de
  code n'est jamais appelé « utile ». Kio/s = 1 024 octets par seconde.
- **Repère de diffusion statique** (nom imposé : ce n'est pas une borne ; publié comme repère,
  CALCUL, jamais comme critère). En NET D5 : R*ᵢ = 0,863 × 0,97 × GMIᵢ × 2 691,65 / 1,10 =
  **2 048,4 × GMIᵢ Kio/s**, où 0,863 est le plus haut rapport R / GMI mesuré qui passe (code 4 à
  ÷1), 0,97 le rendement de trame retenu, 2 691,65 Kio/s la valeur d'un bit par cellule à 20 états/s
  (1 102 500 cellules) et 1,10 la marge ε. Sur les GMI connues : 4K 1 780 (égaliseur 1 934) ; ÷1,5
  1 442 / 686 ; ÷2 1 100 / 416 (flou ajouté 0 / 0,8) (CALCUL sur REJEU et REJEU NON VALIDÉ),
  recalculé avec les GMI des captures directes de C0. Toute mesure est publiée avec eᵢ = Dᵢ / R*ᵢ ;
  eᵢ > 1 est possible et se dit.
- **Enveloppe de partage.** Dans chaque rafale, l'enveloppe convexe des points (débit R1 ; débit du
  mode faible) des ancres binaires 2, 3, 4 et 8 px, **chacune aux codes que la règle D2.7 lui fixe**
  pour les modes cibles R1, R3 et R5 (même registre que les candidats, avant la séance qui juge ;
  rejeu en coset ; pour le surcoût de la famille (8) publié avant G, codes de la règle D2.8 inscrits
  dans `registre_G.json`) : c'est la frontière du partage du temps ou de la surface (ANT § 7.1). Une
  architecture n'a d'intérêt que si son point passe au-dessus. L'enveloppe et les candidats « à tous
  les codes du menu, a posteriori » ne sont publiés que comme **bornes**, jamais dans un critère.
- **Régime de mémoire.** Tout point jugé par un critère est en régime **M0** : le récepteur garde au
  plus 2 états de valeurs souples. Exception déclarée : (7a) et (7b), dont la base est **affichée**
  4 états de suite, gardent les LLR de base de ces 4 états (cadence plus lente de la base, DIR C
  point 7, et non accumulation de passages d'un code). Toute accumulation de valeurs souples entre
  états (régime **M1**, à ne pas confondre avec la métrique M1 de D6) est hors de cette version :
  axe d'étude, annexe A.
- **Nomenclature de (8)**, unique (les trois propositions la numérotaient différemment) :

  | Nom ici | Construction | « information » | « modulation » | « réel » | Statut |
  |---|---|---|---|---|---|
  | **8-MR** | plusieurs rendements à motif fixe (types d'états), symboles nouveaux à chaque état ; M0 | 8c | 8a | 8a (FF1-H) | signal de G de la famille (8) (K4) |
  | **8-CH** | répétition des mêmes mots LDPC, combinaison de Chase chez le faible ; M1 | 8a | - | - | annexe A ; **jamais signal de G** (DIR C) |
  | **8-IR** | redondance incrémentale, parité neuve à chaque passage ; M1 | 8b | 8b | 8b | annexe A, hors critères |
  | **8-SR** | code sans rendement à décisions souples ; M1 | - | - | 8c | annexe A, facultatif |

### D2 : Contrat commun à toutes les architectures

1. **Symboles nouveaux du même fichier.** Chaque couche porte des blocs LDPC distincts dont la charge
   est faite de symboles RaptorQ distincts du même fichier (identifiants ESI disjoints entre couches) ;
   aucune priorité dans la fontaine (ANT § 8 point 5). Au labo, qui émet des suites pseudo-aléatoires,
   un bloc correct d'une couche compte pour autant de symboles nouveaux du même fichier (CALCUL
   appliqué à des blocs mesurés) ; seule l'architecture portée dans le produit est démontrée au
   SHA-256 (D10). Pour (2) à (7), « symboles nouveaux » et « la couche robuste reconstruit seule » ne
   sont donc au labo qu'une **convention de comptage** : toute affirmation de ce type (K8, K16,
   frontière) porte l'étiquette **« CALCUL (convention D2.1) »** tant que l'architecture n'a pas été
   démontrée au SHA-256 (G-bis).
2. **La couche la plus robuste reconstruit seule.** Carrousel continu : un récepteur qui ne décode que
   la couche robuste accumule assez de symboles (fragments RaptorQ) pour tout le fichier. Vérifié par
   un **décodeur limité** (`…_s0`, `…_sK` : les K + 1 couches les plus robustes) à chaque mode
   revendiqué, avec un test d'identité des décisions avec le décodeur complet (comme
   `noiseless_roundtrip_every_depth`).
3. **Décision par le succès du décodage** (CRC32C), jamais par la géométrie de l'image (ANT § 8
   point 3) : le récepteur tente toutes les couches et garde ce qui passe.
4. **Implémentation au labo** : une `DataModulation` de `research/lab/crates/vq-lab-core` (même front : marqueurs,
   bandeaux, règles, recalage, échantillonnage, égalisation), `symbol_classes` = une classe par couche,
   `coding_segments` = une plage codée par classe ; aucun bloc LDPC ne mélange deux couches.
5. **Codes : la même famille de rendements est ouverte aux deux côtés de toute comparaison**
   (candidats, ancres, FF1*, types de 8-MR) : le menu FF1 (codes 0 à 6 : 1/3, 1/2, 4/7, 2/3, 3/4,
   4/5, 5/6 ; `vq-softfec`, matrices identiques au labo), plus 1/4 et 1/6, construits comme les
   codes IRA du labo (`ldpc.rs`, CODES.md § 2.5), **si le lot outils les construit** et qu'ils
   passent son test ; le menu est **déclaré avant la séance qui juge** : dans le rapport du lot A3,
   committé avant la porte P1 (A4), pour le registre de G ; dans `rendements_S2.json` pour S2.
   CRC32C ; décodeur min-somme entier, lots de 16, 50 itérations au plus ; RaptorQ T = 256 ;
   ε = 10 % et règle D5.
6. **Pilotes** : même fraction de surface (1/64) pour tous, au granule de chaque modulation ; un pilote
   occupe un granule entier et porte un mot connu de la modulation ; bourrage connu publié comme
   surcoût.
7. **Rendements fixés avant l'émission par une seule règle, pour tous** : pour chaque couche de
   chaque candidat, **et pour chaque ancre binaire (2, 3, 4, 8 px) et FF1* à chacun des modes cibles
   R1, R3 et R5**, le plus haut rendement du menu dont la perte de blocs, au mode cible déclaré, est
   ≤ 1 % sur l'ensemble des données de sélection ET ≤ 5 % dans chaque pose de sélection (rejeu en
   coset). Modes cibles : couche fine → R1 ; couche robuste → R3 ; troisième couche éventuelle → R5 ;
   FF1* → R1. Ce code est celui d'une émission en un passage (régime M0). Le registre
   (`research/reports/data/architectures/rendements_S2.json`, avec son SHA-256 et le menu déclaré) est
   committé avant la séance de validation S2 ; les points de S2 (candidats, enveloppe, FF1*) sont
   tous calculés à ces codes. En S1, candidats et ancres sont pris aux codes que la même règle
   choisit sur S1. Les campagnes du labo émettent des données non codées (PRBS) : tous les codes
   s'évaluent en coset, ce qui rend le choix d'avance possible sans réémission. Le « meilleur code a
   posteriori » n'est publié que comme borne haute.
8. **Registre propre à la séance G** (une seule pose de sélection : C0). Pour les types de 8-MR, pour
   FF1* **et pour les ancres binaires 2, 3, 4 et 8 px de C0** (campagnes A-m1 / A-d1 en R1 ; A-m3 /
   A-d3 en R3 ; A-m5 / A-d5 en R2 pour la branche (ii) de K4 ; rejeu en coset ; `bin-c2` et `bin-c3`
   dans A-d seulement), le plus haut rendement du menu dont la perte de blocs dans la capture
   directe de C0 au mode cible est ≤ 0,1 % ET dont le rapport R / GMI mesuré au mode cible est
   ≤ 0,80 (marge supplémentaire, faute de plusieurs poses : 0,80 contre 0,863 ; seuils de GMI :
   1/6 ≥ 0,2083, 1/4 ≥ 0,3125, code 0 ≥ 0,4167, code 3 ≥ 0,8333, code 4 ≥ 0,9375, code 5 ≥ 1, donc
   jamais les codes 5 et 6 ; CALC `tour2.out` § 1, `tour5.out` § 1). Registre
   `research/reports/data/architectures/registre_G.json` (menu, codes et programme de 8-MR, FF1*,
   ancres, mode faible retenu, taille de fichier par la règle de D10, SHA-256 du fichier), produit
   à partir de C0 par le lot A4, committé **avant tout code du lot produit A5**. Le signal de G-bis
   prend les codes de `rendements_S2.json` (règle 7), repris avec la taille et le SHA-256 de son
   fichier dans `research/reports/data/architectures/registre_Gbis.json`, committé après A10 et **avant
   tout code du lot A5b**. **Aucun registre ne contient de programme d'accumulation** (annexe A). La
   session 1 de G (ou de G-bis) sert de pose de confirmation (K4, D10).

### D3 : Les huit architectures (spécification arrêtée)

Cellule de base : 2 px d'écran. Zone de données de la géométrie de la campagne (FF1 : M = 20,
2 800 × 1 600 px, 1 400 × 800 cellules). Tenue 6 (20 états/s). Les rendements numériques sont fixés
par la règle D2.7 ; seuls les modes cibles sont fixés ici. Tous les points jugés sont en M0 (D1).

#### (1) FF1 binaire dense monocouche : référence permanente

- Labo : `binary`, `cell_px` ∈ {2, 3, 4, 8} ; ancres `bin-c2`, `bin-c3`, `bin-c4`, `bin-c8` de toutes les
  campagnes. Produit : FF1 tel quel (ADR 0012), un code par session.
- Couche robuste : l'émission entière ; la compatibilité s'obtient en baissant le rendement de toute
  l'émission (au prix du fort) ou par la réception partielle et la fontaine (MR § 4.1 point 3).
- Points de la frontière : tous les codes du menu rejoués en coset sur chaque capture binaire, sans
  temps d'écran (borne a posteriori) ; dans les critères, seulement aux codes du registre (D2.7).
  **FF1*** = binaire 2 px, dans la même rafale, au code que la règle D2.7 fixe pour R1 (registre de
  S2 ; registre de G, D2.8, pour la séance G) ; FF1 au meilleur code a posteriori n'est qu'une borne.

#### (2) Haar hiérarchique optimisé : référence obligatoire, défendue à son meilleur

- Labo : `haar_p1`, `cell_px` 2. Convention d'amplitude unique : base B = 0,5 ± Δ en luminance
  linéaire, détails d'amplitude a_s par étage, contrainte de crête **Δ + 3 Σ a_s ≤ 0,5** (pleine
  excursion : égalité). Pré-distorsion par la courbe de tons mesurée (rampe R17, CAP § 9), la même que
  celle offerte à toute modulation multiniveau.
- Trois points enregistrés ici : **Haar-D1-E** (D = 1, Δ = 0,25, a = 0,0833 ; même base que {1,3}) ;
  **Haar-D1-R** (D = 1, Δ = 0,40, a = 0,0333) ; **Haar-D2** (D = 2, Δ = 0,20, a₁ = 0,06, a₂ = 0,04 :
  0,20 + 0,30 = 0,50). Si le simulateur satisfait K3, les points D2 sont remplacés par ceux qui
  maximisent le débit R1 à information de base imposée pour R3 (Haar-D2) et R5 (Haar-D2-R5), **par la
  même procédure que pour (3) et (4)**, figés avant S1 et relus par un relecteur adverse.
- Décodage : démappeur **conjoint** du bloc (16 mots analogiques en D1), égaliseur à voisinage par
  étage, linéarisation sur 8 niveaux de pilotes, seuil de base appris sur les pilotes (pas de
  k-moyennes sur les données, biais relevé en MOD § 6 point 5), une plage codée par étage
  (modification de `coding_segments` de `haar.rs`).
- Couche robuste : B ; décodeur `haar_p1_s0`. Jamais retiré des campagnes ; verdict par K9.

#### (3) Modulation hiérarchique binaire à densité contrôlée : construite et filmée, non prioritaire pour G

Nouvelle modulation `weight_class` (fichier `research/lab/crates/vq-lab-core/src/weight.rs`), qui sert aussi
le témoin de fuite et (7a).

```json
{"modulation": "weight_class", "cell_px": 2,
 "params": {"block": [2, 2], "classes": [[1], [3]], "nest": null,
            "label": "gray_ring", "words": "colex", "fixed_arrangement": false, "base_hold": 1}}
```

- Contraintes vérifiées au contrôle de campagne : Δw ≥ 2 entre classes voisines, classes symétriques
  {w, n − w}, mots uniformes (0…0 et 1…1) interdits en données et **réservés aux pilotes de bloc**
  (noir et blanc locaux, marge maximale pour le faible).
- **Variantes filmées** (S1) :

  | Nom | Bloc | Classes (poids) | Mots par classe (utilisés) | Bits base + arrangement | Bit par cellule | Cible de la base |
  |---|---|---|---|---|---|---|
  | **H2{1,3}** (exemple de la directive) | 2 × 2 | {1} {3} | 4 (4) | 1 + 2 | 0,750 | R3 (bloc de 4 px) |
  | **H3{2,7}** | 3 × 3 | {2} {7} | 36 (32) | 1 + 5 | 0,667 | R5 (bloc de 6 px) |
  | **R4** (récursif 2 × 2 dans 2 × 2) | 4 × 4 | 4 × 4 : {6} {10} ; 2 × 2 : {1} {3} | - | 1 + 2 + 8 | 0,688 | B0 → R5, B1 → R3, A → R1 |

  Variantes **évaluées par conditionnement a posteriori** sur les champs i.i.d. filmés (`bin-c2`,
  méthode de PRE, `ff1-blocs` étendu, A3), sans temps d'écran : H3{1,8}, H3{3,6}, G3{0‑3 | 6‑9},
  G3{0‑2 | 7‑9}, H4{4,12}, H4{6,10}, G4{0‑5 | 11‑16}, et (directive B) **H4{2,6,10,14}**, bloc 4 × 4 à
  **quatre classes de poids** (Δw = 4 ; 2 bits de base, arrangement de 6 bits dans {2} et {14},
  C(16, 2) = 120 mots, de 12 bits dans {6} et {10}, C(16, 6) = 8 008 mots ; 24,8 % des blocs d'un
  champ i.i.d., ≈ 3,5 millions sur 200 états, CALC), et **R8**, récursion de **profondeur 3**
  (bloc 8 × 8), chaque niveau conditionné **séparément** (le conditionnement strict, de probabilité
  ≈ 4,8 × 10⁻⁷, ne laisse que ≈ 1,7 bloc sur 200 états, CALC). Biais déclaré : les voisins n'y sont
  pas contraints comme dans une vraie émission (PRE § 7) ; seules les variantes filmées sont jugées
  par K5 à K8.
- **Table des mots H2{1,3}** (ordre des cellules : haut-gauche, haut-droite, bas-gauche, bas-droite ;
  1 = blanc). Bit de base u = 0 pour la classe {1} (une blanche), 1 pour {3} (trois blanches).
  Arrangement : position p de la cellule minoritaire, étiquette de Gray sur le cycle 0 → 1 → 3 → 2 :

  | p (minoritaire) | Étiquette (a₁a₀) | Mot u = 0 | Mot u = 1 |
  |---|---|---|---|
  | 0 haut-gauche | 00 | 1000 | 0111 |
  | 1 haut-droite | 01 | 0100 | 1011 |
  | 3 bas-droite | 11 | 0001 | 1110 |
  | 2 bas-gauche | 10 | 0010 | 1101 |

  Raison du Gray : sous flou, déplacer la minoritaire vers une voisine directe change moins l'image
  qu'en diagonale ; la confusion la plus probable ne coûte qu'un bit.
- **H3{2,7}** : rang énumératif colex r ∈ [0, 31] parmi les C(9, 2) = 36 paires de positions des deux
  blanches (classe {2}) ; la classe {7} est le complément ; étiquette = binaire naturel de r.
  Une table optimisée (permutation binaire sur la matrice des distances après flou) n'est admise que
  si K3 tient et qu'elle gagne ≥ 0,02 bit par cellule en simulation ; elle est alors figée avant S1
  avec des vecteurs dorés.
- **R4** : B0 = classe du bloc 4 × 4 (nombre de sous-blocs {3} : 1 ou 3) ; B1 = position du sous-bloc
  minoritaire (2 bits, Gray en anneau) ; A = 4 × 2 bits (Gray en anneau dans chaque sous-bloc).
- Classes de symboles et plages : `densite` (et `densite_2` pour R4), `arrangement` ; une plage codée
  par classe ; ordre : toute la base de l'état, puis tout l'arrangement.
- **Démappeur du fort, deux options mesurées** : (a) LLR par cellule du front (égaliseur à voisinage
  appliqué aux cellules) → métrique de chaque mot utilisé → LLR de base exact par log-somme-exp
  (fonctions symétriques élémentaires, ANT § 3.2 lecture 8) ; LLR d'arrangement conditionnés à la base
  décodée (décodage par étages, Wachsmann) ; (b) modèle de bloc par zone y = A·x + c (A appris sur les
  pilotes de bloc, c = apport des voisins, remplacé par leur densité **décodée** une fois la base
  passée au CRC). PRE § 4 impose l'option (b) comme réponse à la cellule minoritaire isolée (82,5 %
  d'erreur pour une noire isolée) : l'option (a) est la référence, (b) la défense.
- **Voie du faible** : moyenne de l'empreinte du bloc, égaliseur à voisinage à l'échelle du bloc
  (« cellule » = bloc ; mêmes équations que FF1), LLR de base sur un mélange gaussien étalonné sur les
  pilotes de bloc ; arrangement effacé. Distances : 2 dans une classe, Δw entre classes (ANT § 3.2).
- Couche robuste : base (B0 pour R4) ; décodeurs `weight_class_s0`, `_s1`.
- Statut : la mesure préliminaire (PRE § 0 point 8) déconseille d'en faire la couche du signal de G ;
  elle reste construite, filmée et jugée comme les autres (DIR B : « Mesure-la »).

#### (4) Hybride à allocation spatiale

- Labo : `binary_mix` existant. **Z-25** : classes 2 px et 4 px (`cells` [1, 2]), part 0,25 de 4 px,
  placement par la suite R2 de Roberts (existant : chaque classe voit tout le champ). **Z-30-anneau** :
  classes 2 px et 6 px (`cells` [1, 3]), part 0,30, nouvelle option `placement: "ring"` qui met la
  classe robuste sur les granules les plus proches des bords de la zone (règle fixe, sans retour).
  « Flou plus fort aux bords » est une **HYPOTHÈSE** (EG § 0 : flou anisotrope variable, origine non
  établie). Variante **Z-30-carte** à la place de l'anneau si la carte du flou 8 × 5 de C0 (A2,
  `ff1-edge`, F-r1-c0 et F-r6) ne montre pas des bords plus flous (diaphonie moyenne des 22 zones du
  pourtour ≤ celle des 18 intérieures) : classe robuste sur les 30 % de granules des zones les plus
  floues, placement figé avant S1 (A7), choix écrit dans le rapport de C0.
- Une plage codée par classe (codes LDPC par classe à brancher dans `vqlab codes`).
- Couche robuste : la classe grossière (cible R3 pour 4 px, R5 pour 6 px) ; décodeur `binary_mix_s0`.
- Le partage du temps pur n'est pas une condition : il se calcule exactement sur les ancres (D1).

#### (5) Modulation hiérarchique inspirée d'OnionCode : décodeurs sur champ i.i.d.

- Construction « oignon par densité » par inversion de polarité : bloc de n = 2m + 1 cellules, bit
  prioritaire u et 2m bits libres d ; si u = 1, émettre (d, 1) si poids(d) ≥ m, sinon (¬d, 0) ; si u = 0,
  émettre (d, 0) si poids(d) ≤ m, sinon (¬d, 1). Alors u est la **majorité** du bloc et (u, d) ↔ x est
  une bijection : le champ affiché est exactement i.i.d., identique à FF1. Bits fins :
  dᵢ = xᵢ ⊕ x_f ⊕ u (x_f : cellule de polarité, en bas à droite).
- Variantes : **ON-D9** (3 × 3, u = majorité) ; **ON-D4** (2 × 2, u = majorité des 3 cellules libres ;
  I(u ; poids) = 0,625 bit à RSB infini) ; **ON-P4** (parité d'OnionCode, référence d'antériorité, ANT
  § 8 point 1 prédit qu'elle est dominée).
- **Écart déclaré** à ANT § 8 point 7 : ON-D9 a Δw = 1 entre ses classes (poids 4 et 5) ; la propagation
  d'erreur est mesurée (taux d'erreur des bits fins sachant une erreur de base).
- Évaluation : décodeurs seulement (`ff1-onion`, lot A3), en coset sur `bin-c2` et sur les captures
  FF1, sans temps d'écran (le champ affiché est celui de `bin-c2`, ancre filmée dans toutes les
  rafales de S1 et de S2) ; un émetteur n'est écrit que si (5) est l'architecture de G-bis (D10).
  Pour que (5) ait le même accès à G-bis que les couches de `vqlab codes` (K16), `ff1-onion` écrit
  la **suite des blocs décodés état par état** du flux u au format commun de D10
  (`pose,etat,couche,blocs_emis,blocs_decodes`), pour le décodeur limité (u seul) et pour le
  décodeur complet (u et d), sur les captures `bin-c2` de S1 et S2 (R3 pour la faisabilité t95 de
  G-bis ; 122 500 bits u par état en ON-D9, 275 625 en ON-D4, CALC `tour3.out` § 3), aux codes de
  `rendements_S2.json` ; sans cette sortie, (5) ne peut pas être candidate de G-bis, ce qui est écrit.
- Couche robuste : le flux u, à bas rendement, débit en NET D5 (D1), Kio/s, pour toute la zone de
  données (u occupe toute la surface, comme la base de (3)) ; (5) est soumise à K5 comme toute
  variante et figure dans K12 (b).

#### (6) Luminance haute résolution et chrominance basse résolution : conditionnée à un essai de chrominance

```json
{"modulation": "luma_chroma", "cell_px": 2, "channels": "rgb",
 "params": {"luma_levels": [0.12, 0.88], "chroma_block_px": 8, "chroma_delta": 0.10,
            "chroma_alphabet": "uv_signs", "matrix": "bt709"}}
```

- Couche fine : binaire 2 px en luminance (Y0, Y1). Couche robuste : blocs chromatiques de 8 px
  (cible R3) ou 12 px (cible R5), 2 bits par bloc (signes de U et V, ± δ) à luminance constante (poids
  BT.709 : 0,2126 ; 0,7152 ; 0,0722), gamut contrôlé pour toutes les combinaisons. La crête par canal
  rapproche Y0 et Y1 (contraste ≈ 1 − 2·c_max) : cette perte est comptée contre (6).
- Pilotes de chrominance connue ; égalisation 3 × K en option (ANT § 7.2) ; lecture de `chroma.raw`
  (4:2:0) par l'analyse du labo. Plages codées de chrominance seules = couche robuste.
- **Préalable** : (i) l'essai `chroma=true` de C0 (A2) rend des plans U, V exploitables ; (ii) la
  campagne de capacité Y/U/V de CAP § 9 (C1) est filmée et analysée. Aucune ligne de `luma_chroma` n'est
  écrite avant (i).

#### (7) Multirésolution spatiale et plusieurs cadences

- **(7a)** H2{1,3} avec `base_hold` = 4 : la base reste affichée 4 états consécutifs (groupe =
  ⌊compteur / 4⌋), l'arrangement change à chaque état ; débit de base divisé par 4 ; le faible cumule
  les LLR de base des 4 états (exception déclarée de D1).
- **(7b)** `binary_mix` Z-25 dont la classe de 4 px est tenue 4 états (nouveau paramètre `holds` par
  classe).
- **(7c)** (séance ST, cadence 30 états/s) : classe robuste de 4 px renouvelée à chaque état (vue deux
  fois par état en R4 et R5), classe dense tenue 2 ; « deux auditoires » de Shulman et Feder à l'état
  d'HYPOTHÈSE. À 30 états/s, une capture à 30 i/s voit des mélanges de deux états : CAP § 0 et § 4
  demandent un **décodeur à deux prises** (treillis, « semaines »), qui n'existe pas. (7c) n'est
  filmée qu'après le lot A12 ; sans lui, **(7c) est NOT RUN** et la frontière le dit.
- CALCUL qui modère : moyenner 4 observations ne fait passer l'écart-type du résidu que de 10,6 à 10,2
  codes (≈ 0,4 dB, CAP § 2.2-2.3) ; l'intérêt attendu est la survie au mélange d'états et au
  mouvement, mesurée en S2 (main, défocalisation) et ST.
- Couche robuste : la classe tenue.

#### (8) Monocouche dense, seul le code change

Champ affiché : binaire 2 px i.i.d. (identique à FF1). Évaluation en coset sur `bin-c2` et sur les
captures FF1, sans temps d'écran ; outils du lot A3.

- **8-MR** (régime M0), **signal de G de la famille (8)**. Produit : **FF1-H** : programme périodique
  d'états typés (cellule, code), au plus deux types, période ≤ 8, symboles nouveaux à chaque état ;
  chaque état lit son type dans son propre bandeau (déjà porté : octet [7]) ; `same_session` sans la
  cellule ni le code ; drapeau bit 1 « session à types mêlés » ; carrousel à un tourniquet par type
  (anti-résonance, MRD) ; récepteur à deux géométries ; un type jamais décodé sur les N derniers
  états de ce type est sauté puis réessayé (économie de calcul, sans retour). **Règle de programme**,
  figée après C0 dans le registre de G (D2.8) : le type robuste est le (cellule, code) du menu (D2.5)
  qui porte le plus de bits par état parmi ceux que D2.8 admet au mode faible retenu par K4 (R3 sur
  F-t3, tenue 6 ; R2 sur F-z5 et F-m5 en branche (ii)) ; le type dense est celui que D2.8 admet en R1
  (F-r6, tenue 6) ; la période p (2 ≤ p ≤ 8) et le nombre k d'états robustes (1 ≤ k < p, répartis
  au plus régulièrement) sont ceux qui donnent **la plus petite part robuste k / p telle que
  D(faible) ≥ 0,2 × D(R1)**, puis, à égalité, la plus petite période (composition fixée au tour 6 :
  la formule d'avant, « la période la plus longue », ne disait pas combien d'états robustes elle
  contient ; CALC `tour6.out`). Sur les données
  connues (F-r3), la règle donne un type dense au code 3 sans égaliseur et au code 4 avec (CALC
  `tour2.out` § 2 et § 3). Couche robuste : les états robustes ; décodeur limité `--types robuste`.
  **Reprise persistante** (DIR, dernier paragraphe) : régime M0, les fragments RaptorQ persistés par
  le magasin du récepteur suffisent (aucune valeur souple gardée au-delà de 2 états) ; elle est
  exercée par la variante G-R (D10) et par `fast-decode --resume` (A5).
- **8-CH, 8-IR, 8-SR** (régime M1) : hors critères dans cette version ; émulés à titre d'information
  sur les captures FF1 longues (annexe A). 8-CH réémet les mêmes symboles d'un passage à l'autre
  (contre DIR C et ADR 0012 D5) : il n'est **jamais** le signal de G, quelle que soit la révision.

### D4 : Règles d'équité et budgets communs

- **E1 Surface** : même zone de données, mêmes marqueurs, bandeaux et règles (M = 20) ; pilotes 1/64 au
  granule ; classes réparties pour voir tout le champ (R2, anneau ou carte du flou, déclaré) ; marges
  perdues par un granule plus gros et bourrage connu publiés.
- **E2 Temps** : **tenue 6 (20 états/s) pour toutes les conditions de comparaison et pour G**, comme les
  deux rafales FF1 mesurées à tenue 6 (F-r3, code 3, 1 745,4 Kio/s ; F-r4, code 5 expérimental,
  1 990,5 Kio/s, la plus rapide, SB) ; (7) garde le même nombre de rafraîchissements et déclare ses
  tenues ; même nombre d'états par condition et par tour ; débits normalisés par occurrence
  d'affichage. Exception déclarée : C0, prête, filme FF1 surtout à tenue 8 ; son rôle est le calage
  (falaise, GMI, validation du rejeu), pas le surcoût ; deux rafales ajoutées à tenue 6 dans la même
  pose, F-r6 (4K) et F-t3 (R3), forment la paire de la porte P1 (K4) et mesurent l'effet de la tenue
  (contre F-r1-c0 et F-z3) ; la branche (ii) de K4 lit R2 à tenue 8 (F-z5, F-m5), écart déclaré.
- **E3 Dynamique** : niveaux dans [0, 255] par canal, HDR coupé (vérifié par `vorqalux-tx displays` avant
  chaque rafale), même luminosité ; contrainte de crête en lumière linéaire pour Haar ; gamut contrôlé
  pour (6) ; même pré-distorsion offerte à toute modulation multiniveau ; toute excursion réduite est
  déclarée et chiffrée.
- **E4 Correction d'erreurs** : D2.5 (même menu des deux côtés de toute comparaison, déclaré avant la
  séance qui juge) ; codes figés par D2.7 ou D2.8 ; même décodeur ; aucun point jugé ne combine des
  observations de plusieurs états au-delà de M0 (D1 ; annexe A).
- **E5 Rendements** : D2.7, D2.8.
- **E6 Mêmes images** : toutes les conditions d'une comparaison dans les mêmes rafales, à chaque mode,
  depuis la même pose ; ordre direct et ordre inverse alternés d'une pose à l'autre. Exception
  déclarée : (6) (campagne couleur) et (7c) (cadence 30 états/s), reliées aux autres par les ancres
  communes, avec une équité plus faible écrite dans chaque résultat.
- **E7 Récepteur** : même front, même étalonnage aveugle ; **égaliseur à voisinage en deux colonnes**
  (front seul ; front + égaliseur adapté) pour toutes ; une architecture sans égaliseur adapté n'est
  comparée qu'en première colonne ; démappeur conjoint pour toutes les modulations à blocs, Haar
  compris ; seuils appris sur les pilotes, jamais sur les données.
- **E8 Mémoire** : régime M0 pour tout point jugé ((7a), (7b) : 4 états de base, déclaré) ; taille de
  fichier déclarée (24 Mio par défaut pour les conversions).
- **E9 Calcul** : même banc (S24+ bridé, 4 fils de front au plus) ; le faible mesuré à part.

### D5 : Récepteurs de référence

R1 = 3840 × 2160 à 30 i/s ; R2 = 2560 × 1440 à 30 i/s ; R3 = 1920 × 1080 à 30 i/s ; R4 = 1920 × 1080
à 60 i/s ; R5 = 1280 × 720 à 60 i/s. Même S24+, même support, cadrage 4K 1,00 à 1,05, pose 8 ms, ISO de
séance, réduction de bruit et netteté OFF, OIS OFF, mise au point verrouillée et relevée. Chaque
résultat porte la mention : **« récepteurs = modes de capture du même appareil, en séquence ; ils
diffèrent aussi par le traitement d'image du téléphone »**. Pas de 960 × 540 (non offert) ; 4080 × 3060
hors comparaison ; 120 et 240 i/s exclus (aucune session haute vitesse dans l'application ;
HYPOTHÈSE : pas de flux YUV brut), NOT RUN. Deux récepteurs simultanés (flux concurrents de deux
caméras physiques de la caméra logique 0, qui regroupe les caméras physiques 2, 5 et 6 : la
caméra principale, focale 5,4 mm, et la caméra physique 2, focale 2,2 mm, qui voit ≈ 0,58 fois
l'échelle, CALCUL sur `probe.json` repris dans CALC) : option G+, NOT RUN, hors chemin critique.

### D6 : Métriques de la frontière de Pareto et protocole de chacune

| Métrique | Définition | Protocole | Étiquette |
|---|---|---|---|
| M1 Débit du fort | NET D5 à R1, rendements du registre ; en G, débit de fichier (KG point 4) et NET D5 rejoué sur la capture (confirmation de K4), jamais comparés entre eux (D1) | rejeu en coset des rafales R1 ; intervalle par états (Wilson sur m_eff) et par poses | MESURE + REJEU |
| M2 Débit du faible | vecteur D(R2), D(R3), D(R4), D(R5) ; couche robuste seule ET toutes couches décodables | idem, captures directes de la même émission | MESURE + REJEU |
| M3 Résolution minimale | plus petit mode où la borne basse de D > 0 ; échelle mesurée (pixels capteur par pixel d'écran, homographie) où D tombe à 0 | modes R1 à R5 ; une pose à ≈ 1,5 à 2 fois la distance en R1 | MESURE |
| M4a Flou naturel | pente de la GMI et du taux d'erreur par zone 8 × 5 contre la diaphonie mesurée de la zone | dans chaque rafale, sans prise de plus (`ff1-edge` étendu) | REJEU |
| M4b Flou provoqué | D et GMI sous défocalisation de + 0,5 et + 1,0 dioptrie (paramètre `focus`, sans geste) | une pose de S2, R1 et R3 | MESURE |
| M4c Flou synthétique | σ₅₀ : flou ajouté (0 ; 0,4 ; 0,8 ; 1,2 px) qui divise D(R3) par 2 | rejeu des captures directes R3 ; jamais présenté comme physique | REJEU NON VALIDÉ |
| M4d Mouvement | D(main) / D(support) en R1 et R3 (D(support) : pose sur support qui précède la rafale) | une rafale tenue à la main en S2 ; indication seulement, sauf le rapport en R3 de (7a) et (7b) à leur jumeau, qui ne peut que les garder (K13 (7)) | MESURE |
| M4e Distance | D(R1, pose lointaine) contre D(R3, pose normale) : réduction optique contre réduction du traitement d'image | une pose de S2 | MESURE |
| M5 Complexité | (a) opérations par cellule affichée (CALCUL, itérations mesurées à 20 états/s), **publiée pour toutes les variantes, celles que K5 retire comprises** ; (b) banc S24+ bridé : ms par état et par étage (p50, p95), fils de front pour la cadence, marge × 1,25 / × 1,5, mémoire de pointe ; fort et faible séparés | `vq_fast_bench` étendu, protocole BANC § 3-4 | CALCUL, TEST |
| M6 Mémoire | mémoire de pointe du récepteur (fort, faible) en M0, au banc ; la mémoire d'une accumulation entre états est publiée dans l'annexe A, hors critères | M5b | TEST |
| M7 Énergie | J par Mio reconstruit et puissance au-dessus de « caméra seule » | finalistes : sur batterie, mode avion, luminosité fixe, journal `BatteryManager` (courant, tension, 1 Hz) de l'application, 3 min de chauffe, 3 passes de 5 min par configuration (caméra seule, caméra + FF1, caméra + finaliste) en ordre tiré au sort, température de batterie de départ à ± 1 °C ; autres : indicateur provisoire « secondes-cœur par Mio » (TEST, pas une énergie) | MESURE (finalistes), NOT RUN d'ici là |
| M8 Surcoût de compatibilité | S = 1 − D(R1, X) / D(R1, FF1*), FF1* au code du registre (D2.7, D2.8) ; écart à l'enveloppe de partage (codes du registre) au même D(R3) ; eᵢ face au repère R* ; versions à tous les codes : bornes | calculé sur M1, M2 | CALCUL sur MESURE |
| M9 Arrivée en cours d'émission | temps jusqu'au fichier complet pour un récepteur arrivé à un instant quelconque (quantile 95 % t95, D10) ; interruption puis reprise sur deux captures, fragments persistés (`--resume`) | G et G-bis ; émulation : t95 par `ff1-complete` (A3) sur les suites de blocs de A3 (famille (8) ; flux u de (5) par `ff1-onion`) et de A6 (couches de (2), (3), (4), (7)) ; reprise en SIMULATION (A5, A5b) | MESURE, REJEU, SIMULATION |
| M10 Marge au seuil | GMI de la couche moins rendement figé, par couche et par mode (critère continu, plus puissant que le débit presque tout ou rien) | toutes les rafales | REJEU |

Présentation : pour chaque mode faible, en régime M0, un plan (D faible ; D fort) avec l'enveloppe de
partage des ancres et le repère R* ; un tableau des autres axes comme attributs de chaque point ;
l'ensemble non dominé **sur tous les axes mesurés conjointement** (débits M1 et M2, résolution
minimale M3, robustesse M4, complexité M5, énergie M7 ou son indicateur provisoire, surcoût M8), pas
sur le seul débit (DIR D). Les points d'accumulation (annexe A) sont publiés à part, marqués « hors
critères ». K16 choisit un candidat pour le produit ; il ne réduit pas la frontière publiée.

### D7 : Statistique

- **Unité de réplication : la pose** (l'utilisateur repose le téléphone : nouveau champ de flou,
  nouvelle phase). Les états d'une pose ne sont pas indépendants.
- **Appariement** : différence (ou logarithme du rapport) architecture − ancre, pose par pose, dans la
  même rafale.
- **Deux temps** : sélection (S1, 4 poses) puis validation (S2, ≥ 8 poses, données neuves). Aucun
  paramètre n'est choisi sur les données qui jugent.
- **Exception déclarée : la porte P1 (K4)** ne dispose que de la pose unique de C0. Ce n'est pas une
  inférence : des intervalles par états d'une seule pose n'y sont jamais utilisés comme preuve.
  K4 est une **décision de conduite** prise sur des estimations ponctuelles avec une marge écrite,
  sélection et jugement sur la même pose (déclaré), **confirmée ou infirmée par la session 1 de G**
  (pose neuve, registre figé, mêmes grandeurs NET D5 que K4) avant la session 2. Elle ne conclut
  rien sur la frontière.
- **Effectif** : 20 états par condition et par tour, un tour par mode et par pose ; en S2, ≥ 8 poses,
  soit ≥ 160 états par condition et par mode.
- **Puissance** (CALCUL, test apparié bilatéral à 5 %, puissance 80 %, approximation de Student) :

  | σ_d | δ = 0,10 | δ = 0,20 |
  |---|---|---|
  | 0,05 | 3 poses (4 au minimum) | 1 (4) |
  | 0,10 | 10 | 3 (4) |
  | 0,20 | 34 | 10 |
  | 0,30 | 73 | 20 |

  Repère : GMI du produit sur les quatre rafales de la séance B (poses différentes) 0,8143 / 0,9114 /
  0,8662 / 0,8952, écart-type relatif 4,9 % ; avec l'égaliseur 1,8 % (CALCUL sur EG § 10). Règle K15.

### D8 : Critères de décision écrits avant les résultats

Tous les critères lisent des points en régime M0 (D1), aux codes d'un registre tirés du même menu
pour les deux côtés (D2.5) ; aucun ne lit une grandeur d'accumulation entre états (annexe A).

- **K1 Falaise physique (après C0)** : pour chaque mode, le code le plus haut du menu dont la perte de
  blocs est ≤ 1 % au rejeu en coset de la capture directe ; publié avec la GMI, avec et sans égaliseur.
- **K2 Validité du rejeu réduit** : un rejeu ÷r de la 4K tient lieu du mode seulement si, contre la
  capture directe du même mode et de la même pose, la GMI est à ± 10 % (relatif), les pertes de blocs
  aux codes 0 à 4 à ± 2 points (absolu), et le classement « passe (< 1 %) / échoue (> 50 %) » des codes
  0 à 4 identique. Le flou du rejeu est choisi sur les campagnes A-m et A-d, puis vérifié sur F-m, F-z
  et F-t (données disjointes). Sinon aucun rejeu réduit ne sert à la présélection.
- **K3 Simulateur** : un simulateur (modèle de canal CAP § 2 ou modèle spatial) ne sert à la
  présélection que s'il redonne à ± 10 % la GMI de `bin-c2`, `bin-c3`, `bin-c4`, `bin-c8` dans chaque mode
  de C0, **au paramètre effectivement retenu**, tableau de calage publié. Sinon paramètres par défaut
  de D3 seulement.
- **K4 Porte P1 (signal de G de la famille (8) : 8-MR ; après les lots A2 et A3)**. Décision de
  conduite sur la pose unique de C0 (exception déclarée à D7) : paire **F-r6 (R1, 4K) / F-t3 (R3)**,
  toutes deux FF1 à **tenue 6**, `f24m.bin`, filmées dans la même pose l'une après l'autre ; rejeu
  en coset au menu déclaré en fin d'A3 (D2.5), codes du registre de G (D2.8) ; NET D5 de D1 ;
  **estimations ponctuelles** sur toute la capture, jamais d'intervalles par états ; **marge
  écrite** : seuils portant sur le mode faible × 1,2, sur R1 × 1,05 (le faible est près de sa falaise,
  le fort loin de la sienne ; écart-type relatif de la GMI entre poses 4,9 %, D7). R4 (F-z3b) est
  publié à titre d'information seulement. **Faisabilité de G** (D10) : t95(mode faible, 16 Mio),
  calculé pour le décodeur limité aux états robustes, ≤ 330 s en R3 (G en une capture si ≤ 110 s,
  sinon G-R en au plus 3 captures de 120 s) ou ≤ 300 s en R2 (une capture si ≤ 50 s, sinon au plus 6
  captures de 60 s ; CALC `tour5.out` § 6). Toutes les grandeurs de débit de K4 sont des NET D5 ;
  t95 est une durée ; aucun débit de fichier n'y entre.
  1. **(i)** si un type robuste du menu passe en R3 au sens de D2.8 sur F-t3, que le programme de la
     règle de D3 (8) donne D(R3) ≥ 1,2 × 100 = 120 Kio/s avec D(R1) ≥ 1,05 × 1 024 = 1 075 Kio/s, et
     que la faisabilité en R3 est tenue : lot produit 8-MR (A5), puis séance G, issue annoncée
     d'avance « sans gain sur le partage » ;
  2. **(ii)** sinon, si un type robuste du menu passe en R2 au sens de D2.8 sur F-z5 et F-m5 (tenue
     8, écart déclaré ; effet de la tenue lu en R3 sur F-t3 contre F-z3 et publié à côté), avec les
     mêmes seuils de débit (D(R2) ≥ 120, D(R1) ≥ 1 075 Kio/s) et la faisabilité en R2 : lot produit
     8-MR, puis **« G partielle »** avec R2 comme mode faible, déclarée comme telle : le rapport de
     définitions 3840 / 2560 = 1,5 ne satisfait pas le critère « au moins 2 » (KG point 3) ; elle ne
     vaut pas démonstration ;
  3. **(iii)** sinon : aucune G avec la famille (8) ; la démonstration attend une architecture à
     couches (G-bis, D10) ou un code plus bas (ajout au menu par une révision de cet ADR).
  **Confirmation par la session 1 de G** (pose neuve, registre figé), avant la session 2, **dans la
  grandeur de K4** : la session 1 satisfait KG (G partielle : points 1, 2, 4 et 5) et ses NET D5
  (journal par type de `fast-decode`, ou rejeu aux codes du registre ; en G-R, sur les N captures)
  atteignent **sans marge** D(faible) ≥ 100 et D(R1) ≥ 1 024 Kio/s ; le débit de fichier n'y entre
  pas (une G-R de 16 Mio finie en 330 s a ≈ 49,6 Kio/s de débit de fichier, CALC `tour2.out` § 4).
  Sinon pas de session 2 avec ce signal ; la porte est rejugée sur les deux poses, décision écrite.
  Avant G, le rapport de la porte publie le surcoût de (8) (S contre FF1*, écart à l'enveloppe au
  même D(faible), ancres aux codes D2.8 de `registre_G.json`, tenue 8 des campagnes A de C0
  déclarée ; à tous les codes : borne), sans effet sur la décision.
- **K5 Futilité (après S1)** : aucune variante n'est retirée sur le seul débit (DIR D). Une variante
  (hors FF1 et Haar, toujours gardés) est retirée de S2 seulement si les trois conditions tiennent :
  (a) **débit** : en R3 ET en R5, la borne haute de son écart apparié à l'enveloppe de partage est
  négative, au rendement choisi par la règle D2.7 sur S1 et en marge au seuil ; (b) **complexité** :
  ses opérations par cellule (M5a) sont au moins celles des ancres qui forment l'enveloppe au même
  D(R3) ; (c) **flou** : sa pente de flou (M4a, rejeu dans les mêmes rafales de S1) n'est pas
  meilleure que celle de ces ancres (intervalle de la différence appariée par poses ne l'excluant pas
  du côté favorable). Toute variante non dominée sur un axe mesurable en S1 reste en S2 ; une
  variante dont l'avantage revendiqué ne se mesure pas en S1 (mouvement : (7a), (7b)) reste en S2,
  **avec ses jumeaux non tenus H2{1,3} (de (7a)) et Z-25 (de (7b)), gardés d'office en S2** comme
  témoins de K13 (7) (sans changer leur verdict K5). Une architecture garde au moins sa meilleure
  variante en S2 (DIR C : construite et comparée). ON-D ((5), en coset sur `bin-c2` de S1) est
  soumise à K5 comme les autres.
- **K6 Au-dessus du partage (après S2)** : X est « au-dessus de l'enveloppe » si la borne basse à 95 %
  de l'écart apparié de D(R1, X) à l'enveloppe, au même D(R3), est positive sur les poses de S2, X et
  les ancres de l'enveloppe étant tous aux codes du registre (D2.7) ; la même comparaison à tous les
  codes (a posteriori, des deux côtés) est publiée comme borne seulement. Sinon « non démontré » (et
  « inférieur » seulement si la borne haute est négative). Dominance entre deux architectures :
  A ≥ B sur les deux débits et intervalle de la différence excluant 0 sur l'un ; sinon « non tranché ».
- **K7 Contre la famille (8)** (M0 seulement) : une architecture à couches n'est préférée à la
  meilleure variante (8) en M0 (8-MR, ou FF1 à un code du registre) que si elle la dépasse en D(R3) à
  S égal, ou atteint le même D(R3) avec un coût du fort (M5b) inférieur d'au moins 20 %.
- **K8 Couche robuste autonome** : à chaque mode revendiqué, le décodeur limité à la couche robuste
  reconstruit seul (rejeu : pertes couvertes par ε, règle D5). Pour (2) à (7), K8 est un **CALCUL
  (convention D2.1)** tant que l'architecture n'est pas démontrée au SHA-256 (G-bis). La fuite de
  l'arrangement dans la base (H2{1,3} contre son témoin à arrangement fixe) est publiée ; elle
  n'élimine pas.
- **K9 Haar** : « avantage de Haar mesuré » seulement si un point Haar n'est dominé par aucun point non
  Haar ET passe au-dessus de l'enveloppe des points non Haar à au moins un mode, à intervalles
  disjoints ; sinon « aucun avantage mesuré », Haar reste dans tous les tableaux. Aucune autre règle
  propre, ni pour ni contre.
- **K10 Faisabilité sur le téléphone** : un candidat n'est déclaré « temps réel » que si son récepteur
  fort coûte ≤ 1,2 × FF1 au banc bridé (4 fils de front au plus, 4 passes de 60 s sans état perdu, marge
  × 1,25 tenue) ; sinon « temps réel non tenu », point gardé sur la frontière.
- **K11 Énergie** : publiée comme axe de la frontière pour les finalistes (indicateur provisoire pour
  les autres) ; dans le choix de K16, elle ne départage que deux candidats « non tranchés » sur les
  débits.
- **K12 Réfutation de la thèse D0** (M0 seulement) : la thèse est déclarée réfutée, et écrite comme
  telle, si (a) en C0, le binaire 2 px porte au faible R3 moins de 0,8 fois l'information du binaire
  4 px par unité de surface ; ou (b) en S2, une architecture à couches ((2), (3), (4), (5), (6), (7))
  est au-dessus de l'enveloppe (K6) ET domine en R3 la meilleure variante (8) en M0, les deux côtés
  aux codes du même menu (D2.5). (5) y figure : bien que son champ affiché soit i.i.d. comme celui de
  (8), elle porte deux flux codés séparés (u et d) décodés par des récepteurs différents, donc une
  hiérarchie de couches, pas un simple code.
- **K13 Abandons, écrits d'avance** :
  - (1) et (2) : jamais abandonnées (références) ;
  - (3) : variante retirée par K5 ; architecture abandonnée comme candidate au produit si toutes ses
    variantes sont sous l'enveloppe en S2 (K6) ou si son démappeur dépasse K10 ;
  - (4) : idem ; Z-30-anneau abandonné si la carte du flou par zone 8 × 5 ne montre pas des bords plus
    flous que le centre (critère de D3, (4)) dans au moins 3 des 4 poses de S1 ; Z-30-carte abandonné
    si les zones les plus floues de C0 ne sont pas, dans au moins 3 des 4 poses de S1, plus floues
    que la médiane des zones ;
  - (5) : ON-P4 gardée comme référence d'antériorité en rejeu seulement ; ON-D soumise à K5 comme
    toute variante (débit de couche robuste : NET D5 du flux u, Kio/s, pour toute la zone) ;
    abandonnée comme candidate au produit si ses variantes sont sous l'enveloppe en S2 (K6) ou si son
    décodeur dépasse K10 ; la comparaison de sa base à celle de H2{1,3} est publiée, sans effet
    d'abandon ;
  - (6) : abandonnée sans développement si l'essai `chroma=true` de C0 ne rend pas de plans U, V
    verrouillables, ou si la campagne C1 donne en R3, pour des blocs de 8 px, une borne haute
    d'information de chrominance < 0,05 bit par cellule de 2 px (≈ 102 Kio/s au repère) ;
  - (7) : (7a) et (7b) **jugées après S2** (K5 les garde, avec leurs jumeaux H2{1,3} et Z-25) ;
    chacune est abandonnée si (i) **au repos** (R3 et R5, poses sur support de S1 et S2) la moyenne
    géométrique sur les poses du rapport « information de base par groupe tenu / celle du jumeau »
    (apparié, même rafale) est < 1,10 en R3 ET en R5, ET (ii) **à la main** (R3 seul, rafale de S2,
    M4d) son D(main) / D(support) (NET D5 de la couche robuste) est < 1,10 × celui du jumeau ; (ii),
    estimation ponctuelle sur une rafale, ne peut que garder ; R1 publié sans effet ; (7c) jugée en
    ST, NOT RUN sans le récepteur du lot A12 ;
  - 8-MR : candidate au produit par K16 comme toute architecture ; 8-CH, 8-IR, 8-SR : aucun critère
    dans cette version (annexe A) ; 8-CH jamais candidate au produit ni au signal de G (DIR C).
- **K14 Résultats négatifs** : toutes les conditions, tous les modes, tous les rendements enregistrés,
  les architectures dominées, les rejeux qui contredisent les modèles et les séances échouées sont
  publiés avec leur cause ; les bruts sont gardés sur la machine de calcul après somme de contrôle
  vérifiée des deux côtés.
- **K15 Effectif de S2** : 8 poses ; portées à 12 si l'écart-type apparié de la marge au seuil mesuré en
  S1 dépasse 0,15 ; si ≥ 12 poses ne suffisent pas à δ = 0,10, l'écart détectable est relevé à 0,20 ;
  décision écrite avant S2.
- **K16 Architecture retenue (après S2 ; M0 seulement)** : parmi celles qui satisfont K8 à R3
  (CALCUL, convention D2.1, pour (2) à (7)) et K10, avec une borne basse de D(R3) ≥ 100 Kio/s et de
  D(R1) ≥ 1 024 Kio/s, la plus petite S ; à égalité (non tranché) la moins coûteuse (M5b), puis K11,
  puis la plus simple. Si aucune ne satisfait ces contraintes, publier la frontière sans rien
  retenir. La taille de fichier maximale est écrite avec le choix. **Candidate de G-bis** (D10),
  désignée par le même ordre mais parmi les seules architectures à couches et **sans exiger K6 ni
  K10** : la plus petite S parmi celles qui satisfont K8 à R3, la même borne de débit que la famille
  (8) (D(R3) ≥ 100 Kio/s et D(R1) ≥ 1 024 Kio/s, NET D5, bornes basses à 95 % sur les poses de S2) et
  la faisabilité de G (D10 : t95(R3, 16 Mio) ≤ 330 s par `ff1-complete` sur la suite de blocs de la
  couche robuste produite par le lot A6 pour (2), (3), (4), (7), et par `ff1-onion` (A3) pour le flux
  u de (5), sur les captures R3 de S2 ; une architecture dont la suite n'a pas été produite n'est
  pas désignée, ce qui est écrit). Pour le produit comme pour G-bis, le signal porte des symboles
  nouveaux à toutes les couches (DIR C), en M0.
- **KG** : critère du point G, D10.

### D9 : Registre des prédictions (enregistré avant toute donnée de C0)

Chaque prédiction est confrontée à sa mesure (K14). Les fourchettes « flou 0 / flou 0,8 » encadrent le
résultat attendu ; une mesure hors fourchette réfute la prédiction, pas l'architecture. P7, P8 et P9
(8-CH, 8-IR, régime M1) sont dans l'annexe A, à titre d'information, hors critères.

| N° | Prédiction | Valeur | Base |
|---|---|---|---|
| P1 | Code FF1 le plus haut à ≤ 1 % de pertes en R3 (K1) | « aucun » ou « code 0 » | REJEU NON VALIDÉ, MR § 4.2 |
| P2 | Idem en R2 | de « aucun » à « code 2 » | idem |
| P3 | GMI du produit en R3 (capture directe) | 0,203 à 0,537 bit par cellule | idem |
| P4 | Rapport d'information 2 px / 4 px par unité de surface en R3 | 0,91 à 1,55 | CALCUL sur MR § 3.3 |
| P5 | FF1 code 3, NET D5 : R1 / R3 | 1 601,3 / 0 | MR § 4.2 |
| P6 | 8-MR, NET D5 de D1, D(R1) pour 100 / 250 / 500 Kio/s garantis en R3, **types fixés par la règle D2.8** (le programme que K4 juge est celui de la règle de D3 (8) : P20) | sans égaliseur (types code 0 + code 3 ; R / GMI du code 3 : 0,770) : 1 497,3 / 1 341,2 / 1 081,1 si flou 0 ; avec égaliseur au fort (code 0 + code 4 ; R / GMI 0,794) : 1 663,5 / 1 471,1 / 1 150,2 si flou 0 ; aucun programme si flou 0,8. Bornes a posteriori, hors D2.8 (code 4 sans égaliseur, R / GMI 0,866 ; code 6 avec, 0,883) : 1 663,5 / 1 471,1 / 1 150,2 et 1 837,7 / 1 607,1 / 1 222,7 | CALCUL sur REJEU (F-r3) et REJEU NON VALIDÉ (÷2), CALC `tour2.out` § 3 (programme D2.8) et `famille_d1.out` (bornes) |
| P10 | H2{1,3}, information au fort | 0,72 bit par cellule, −17 % sur `bin-c2` (−24 % avec détecteur conjoint) | REJEU, PRE |
| P11 | H2{1,3}, base lue par la moyenne en R3 | 0,62 à 0,93 bit par bloc ; ≈ 317 à 475 Kio/s au repère | REJEU NON VALIDÉ, PRE ; CALCUL |
| P12 | H2{1,3} contre binaire libre au faible, détecteur conjoint | binaire libre ≥ H2{1,3} à R2 et R3 ; H2{1,3} ≤ + 6 % au récepteur le plus faible | PRE § 0 point 5 |
| P13 | Partage libre / 4 px contre H2{1,3} au plus faible (R5) | partage au-dessus, fort 0,77 à 0,90 contre 0,72 bit par cellule | CALCUL sur REJEU NON VALIDÉ, PRE § 5.3 |
| P14 | Haar-D1-E contre H2{1,3} | base au faible à ± 10 % l'une de l'autre ; fort de Haar inférieur (0,461 contre 0,744 bit par cellule dans le canal équivalent) | CALCUL, proposition « modulation » § 3.3 |
| P15 | ON-P4 (parité), base lue sur la moyenne du bloc 2 × 2 | R3 : 0,02 à 0,23 bit par bloc (0,229 à ÷2 flou 0, 0,023 à ÷2 flou 0,8) ; R5 : ≈ 0 (0,001 à ÷3 flou 0,8, 0,042 à ÷3 flou 0) | REJEU NON VALIDÉ, PRE § 2.3 (colonne « parité ») |
| P15b | ON-D9 (u = majorité du bloc 3 × 3), base lue sur la moyenne du bloc | R3 : 0,50 à 0,65 bit par bloc de 9 cellules (0,646 à ÷2 flou 0, 0,503 à ÷2 flou 0,8) ; R5 : 0,32 à 0,52 | REJEU NON VALIDÉ, PRE § 2.3 (colonne « 3 × 3 seuil » {0‑4 \| 5‑9}, qui est exactement u ; ÷3 : 0,524 et 0,323) |
| P16 | ON-D4, base au faible | sous la base de H2{1,3} (I(u ; poids) = 0,625 < 1) | CALCUL |
| P17 | (7a), gain de base par groupe tenu au repos | ≤ 0,4 dB | CALCUL, CAP § 2.2 |
| P18 | Gain de l'égaliseur à voisinage en R3 | inconnu ; modèle × 1,44, mesuré en 4K × 1,08 à × 1,17 | CALCUL non validé / REJEU |
| P19 | (6) | aucune prédiction chiffrée (HYPOTHÈSE de borne ≈ 220 Kio/s au faible, non retenue) | NOT RUN |
| P20 | Branche de K4 (critère R / GMI ≤ 0,80 de D2.8 pour les types ; programme de la règle de D3 (8)) | flou 0 : branche (i), type robuste code 0 en R3 (GMI 0,537 ≥ 0,4167), programme de période 8 à 3 états robustes : D(R3) 294,3 et D(R1) 1 295,1 Kio/s sans égaliseur (type dense code 3), 1 414,2 avec égaliseur au fort (code 4) ; flou 0,8 : rien en R3, même 1/6 (0,80 × 0,203 = 0,162 < 1/6) ; en R2 (GMI 0,335), code 0 refusé, 1/4 admis : branche (ii) si A3 construit 1/4, programme de période 7 à 3 états robustes, D(R2) 252,3 et D(R1) 1 167,3 Kio/s (marge de 8,6 % sur le seuil de 1 075,2 ; HYPOTHÈSE de NET proportionnel au rendement), sinon branche (iii) ; **1/6 ne peut jamais être le type robuste d'un signal de G** sous cette règle (D(R1) 910,5 ou 992,2 < 1 075,2) | CALCUL `tour5.out` § 1 et 2 (types admis) et `tour6.out` (programme) sur REJEU NON VALIDÉ ; HYPOTHÈSE : la perte ≤ 0,1 % suit le critère R / GMI |

### D10 : Démonstration du point G

**Chemin de G.** C0 (calage) → A2 (analyse) → A3 (outils de l'axe codage, menu déclaré) → **porte
P1 (K4)**, avec le registre de G (D2.8) et le surcoût de la famille (8) publiés → A5 (un seul lot
produit, 8-MR, après la clôture des lots L8 et L8c qui modifient `crates/fast`, `crates/ffi` et
`apps/android`) → séance G, ou G partielle en branche (ii) (A13).

**Chemin de G-bis (planifié d'office, accès symétrique).** Le labo des architectures (2) à (7) avance
en parallèle et ne bloque pas G. Après S2, la candidate de G-bis est désignée par K16 (meilleure
architecture à couches satisfaisant K8 à R3, la même borne de débit que la famille (8) et la
faisabilité ci-dessous, **qu'elle passe ou non au-dessus de l'enveloppe** (K6), sans K10, symboles
nouveaux à toutes les couches, M0) ; son surcoût (S contre FF1*, écart à l'enveloppe, registre de S2)
est publié avant sa séance, comme celui de la famille (8) avant G ; `registre_Gbis.json` (D2.8) est
committé ; puis lot produit A5b (même contenu que A5 pour cette architecture, révision de l'ADR
0012) → séance G-bis (A13b), même protocole, même critère KG, même confirmation par la session 1
(dans la grandeur de K16 : NET D5, D(R3) ≥ 100 et D(R1) ≥ 1 024 Kio/s sans marge). Si aucune
architecture à couches ne satisfait ces conditions, G-bis n'a pas lieu et la raison est écrite avec
les chiffres.

**G-0 (facultatif, sans développement, non démonstratif)** : seulement si C0 montre un code où R1 perd
< 0,1 % des blocs et un mode faible entre 20 et 80 % (P1 prédit que R3 n'en a pas) ; jugé par KG,
publié comme répétition de protocole s'il échoue au rapport de définitions.

**Protocole de la séance G (et de G-bis ; G partielle : R2 à la place de R3)**

- Signal : 8-MR, codes et programme du registre de G (D2.8), tenue 6 ; jamais 8-CH ; G-bis :
  architecture désignée par K16, codes de `rendements_S2.json` repris dans `registre_Gbis.json`.
- **Durée de complétion prédite.** t95(X, F) = quantile à 95 % du temps de capture jusqu'au fichier
  complet (récepteur X, fichier de F Mio), par un seul outil, `ff1-complete` (A3), pour G comme pour
  G-bis : la suite des blocs décodés état par état (format commun : pose, état, couche ou type, blocs
  émis, blocs décodés) du **décodeur limité à la couche robuste** (KG point 5 ; toutes couches à
  côté) est prolongée par rééchantillonnage par blocs de 20 états, injectée dans le carrousel et la
  fontaine du produit (logique de `vorqalux fast-logical`), départ uniforme, 1 000 tirages. Entrées :
  G, rejeu de F-t3 (≈ 620 états, 31 blocs consécutifs, circulaire ; G partielle : F-z5, tenue 8) ;
  G-bis, suite de `vqlab codes` (A6) ou de `ff1-onion` (A3, flux u de (5)) sur les captures R3 de
  S2, une pose entière par bloc (20 états par condition et par pose ; tirage des poses avec remise,
  ≥ 8 blocs, CALC `tour2.out` § 7). Pour (8), la variabilité entre poses est confrontée par la
  session 1 (K4). **T_max = 120 s** par capture R3 (6,96 Gio, 7,47 Go) ; **60 s** par capture R2
  (6,19 Gio ; 120 s en feraient 12,37, au-delà de 7,2 Gio, CALC `tour5.out` § 6).
- **Fichier** : taille F, la plus grande de {16, 24, 32} Mio telle que t95(faible, F) ≤ T_max − 10 s
  (110 s en R3, 50 s en R2) ; SHA-256 noté et committé dans le registre de G avant le lot A5. À 16 Mio,
  le fort mesure son débit sur ≈ 10 s (16 × 1 024 / 1 601,3 = 10,2 s ; CALC). Repère indicatif à
  débit constant : t95 ≤ 110 s pour 16 Mio demande D(R3) ≳ 149 Kio/s (CALC ; la règle porte sur t95).
- **G-R (variante admise et déclarée, DIR : reprise persistante)** : si t95(faible, 16 Mio) dépasse
  la fenêtre d'une capture mais reste ≤ 330 s (R3) ou ≤ 300 s (R2), F = 16 Mio et le récepteur
  faible finit en N = ⌈t95 / 110 s⌉ ≤ 3 captures R3 (ou ⌈t95 / 50 s⌉ ≤ 6 captures R2) consécutives
  de la **même émission**, récepteur **persistant** entre elles (magasin de fragments RaptorQ de
  `vq-rx`), sans canal de retour, émetteur non touché ; un rapatriement vérifié sépare deux
  captures (le garde-fou interdit d'en enchaîner deux). D(faible) de G-R = F / temps de capture
  cumulé jusqu'à l'image qui complète le fichier (KG point 4 seulement) ; la durée murale est publiée
  à côté. La confirmation de K4 (ou de K16) lit le NET D5 de ces captures, jamais ce débit de
  fichier. Au-delà : pas de G ni de G-R avec ce signal. G-R est publiée comme telle.
- Une session d'émetteur par pose : une étiquette, jamais redémarrée, aucune commande après le
  lancement, journal `--txlog` conservé ; carrousel continu. `lab-run.sh --ff1` lançant et arrêtant
  l'émetteur à chaque étape, un mode « émetteur continu lancé à part » est un préalable outil de la
  séance G (plan § 5.6).
- Captures, téléphone sur support, émetteur non touché, ≤ 8 Gio non rapatriés avant chaque rafale
  (aucun `--allow-unpulled`) : R1 pendant min(29 s ; max(25 s ; 1,5 × F / D(R1) + 5 s)) (5,8 à
  6,7 Gio), rapatriement ; R3 120 s (6,96 Gio) ou R2 60 s (6,19 Gio), rapatriement (G-R : chaque
  capture suivie d'un rapatriement) ; R1 10 s (dérive, 2,33 Gio) et facultatif R5 60 s (3,09 Gio),
  rapatriement. Au plus 19,1 Gio par session en une capture R3 (CALC) ; décodage après la séance.
- Session 2 : l'utilisateur repose le téléphone, émetteur relancé (autre étiquette), ordre des modes
  inversé (mode faible d'abord). Elle n'a lieu qu'après la **confirmation par la session 1** (K4 pour
  G et G partielle ; K16 pour G-bis, avec D(R3) ≥ 100 et D(R1) ≥ 1 024 Kio/s en NET D5, somme des
  couches que le récepteur couvre, estimations ponctuelles sans marge) ; le débit de fichier n'y
  entre pas.
- Décodage hors ligne sur PC : chaque capture seule, à froid (récepteur vierge), par le même binaire
  (`vorqalux fast-decode --expect-sha256`), sans option propre au mode ; G-R : récepteur vierge au
  début de la première capture faible, puis repris tel quel pour les suivantes (`fast-decode
  --resume`, lot A5) ; puis décodage du faible refait avec le décodeur limité à la couche robuste ;
  journaux par couche ou par type d'état.
- Surcoût (sans effet sur le verdict) : S = 1 − D(R1) / D(R1, FF1*), FF1* au code du registre de G,
  obtenu par rejeu en coset de la capture R1 de G si toutes les cellules sont de 2 px, sinon par une
  rafale FF1* de 15 s à ce code filmée dans la même séance ; la valeur à tous les codes est une borne.

**Critère KG, écrit avant tout résultat.** « G démontré hors ligne » si, pour **chacune** des deux
sessions :

1. le journal de l'émetteur montre une seule session, une seule étiquette, un seul profil (ou
   programme), aucun redémarrage et aucune commande entre la première et la dernière capture ;
2. la capture R1 et la capture R3 reconstruisent chacune le fichier, SHA-256 identique à celui
   enregistré (G-R : la capture R1 et la suite des N captures R3, récepteur persistant) ;
3. la définition linéaire du mode faible est au plus la moitié de celle du fort (1920 face à 3840) ;
4. le débit de fichier du faible est au plus la moitié de celui du fort (G-R : sur le temps de capture
   cumulé) ;
5. le décodage du faible refait avec le décodeur limité à la couche robuste (8-MR : états robustes
   seuls ; architectures à couches : `_s0`, et pour (5) le flux u seul) reconstruit aussi le fichier.

Sinon « non démontré », avec la condition qui manque ; captures et journaux gardés. R5 est
complémentaire (même règle, son échec est publié sans invalider G). L'issue s'écrit toujours :
**« G démontré hors ligne : un appareil (Galaxy S24+), deux modes de capture (3840 × 2160 et
1920 × 1080), en séquence, décodage hors ligne sur PC, sur une même émission, sans retour ni
changement de profil »** (G-R : « … ; le récepteur 1920 × 1080 a fini en N captures consécutives de
la même émission, récepteur persistant »), suivie de « au-dessus du partage » ou « sans gain sur le
partage » selon K4 et K6. **G partielle** (branche (ii) de K4) s'écrit : « G partielle, non
démonstrative : un appareil (Galaxy S24+), deux modes de capture (3840 × 2160 et 2560 × 1440),
rapport de définitions 1,5, inférieur au critère de 2 (KG point 3 non satisfait) … » ; elle est jugée
sur les points 1, 2, 4 et 5 et ne remplace ni G ni G-bis. Rien ne s'écrit jamais « deux récepteurs »
ni « simultanés », ni « validation finale » : DIR F exclut que le décodage hors ligne soit la
validation finale. **G-2** refait le protocole avec décodage en temps réel sur le téléphone (après
L8 et le portage du signal retenu), même critère KG ; **seule G-2 peut être publiée comme
« validation finale »** (DIR F), à part. **G+** (simultané) reste NOT RUN.

## Conséquences

- Le produit ne change pas avant la porte P1 ; ensuite un seul lot (A5) révise l'ADR 0012 (D1, D2,
  D4, D5, D10) pour 8-MR : identité de session, programme de types, carrousel, reprise du récepteur
  entre captures (`fast-decode --resume`). Aucun nouveau profil ; P0 et FF1 à un code restent
  décodés à l'identique (tests de non-régression). G-bis ajoute, s'il a lieu, un second lot produit
  (A5b) pour l'architecture à couches désignée. Aucun code produit d'accumulation entre états n'est
  écrit dans cette version.
- Le labo reçoit `weight_class`, les plages codées par étage de Haar, les options `placement: "ring"`
  (et la variante par carte du flou) et `holds` de `binary_mix`, `luma_chroma` (sous condition), les
  codes LDPC par classe dans `vqlab codes` avec la suite des blocs décodés état par état (entrée de
  t95), les codes 1/4 et 1/6, les décodeurs limités ; `crates/fast/labreplay` reçoit `ff1-multirate`,
  `ff1-complete` (t95 pour G et G-bis), les décodeurs ON-D avec la suite des blocs du flux u et le
  conditionnement étendu (quatre classes, profondeur 3).
- Séances plus nombreuses et plus courtes (≤ 1 h de présence, ≤ 8 Gio non rapatriés avant toute
  rafale, ≤ 7,2 Gio par capture) ; bruts déchargés et vérifiés par SHA-256 ; ÉCHEC copié puis repris
  une fois ; décodages FF1 après la séance (plan § 2, § 3.2).
- Le surcoût se lit toujours contre FF1* filmé dans la même rafale, au code du registre.
- L'agrandissement de la zone (M = 12) n'est appliqué à aucune émission multirécepteur avant une rafale
  M = 12 filmée en R5 (2,6 pixels capteur par bande de règle, CALCUL de la proposition « réel » § 1.2).
- La directive (DIR G) est servie par une démonstration séquentielle sur un appareil, décodée hors
  ligne (G), puis en temps réel sur le téléphone (G-2, seule « validation finale », DIR F) ; la
  réponse « deux récepteurs physiques simultanés » reste ouverte tant que G+ n'est pas fait. La
  question de l'accumulation entre états reste ouverte jusqu'à la révision A16.

## Alternatives écartées

- **Régime M1 dans les critères** (versions des tours 1 à 4) : non émulable sur S1 et S2 (20 états
  consécutifs par condition), critères réglables par la fenêtre et par la famille de rendements, et,
  sous sa propre hypothèse, un programme 8-IR vaut en débit nominal le partage du temps entre deux
  rendements (CALC `tour4.out` § 2) ; remplacé par l'axe d'étude de l'annexe A (décision D-j).
- **G par 8-IR (branche 1 de l'ancienne K4)** : comparait 8-IR à une grille de rendements plus fine
  que le menu de 8-MR ; l'écart prédit venait de la grille. Sans objet dans cette version.
- **G par Chase (8-CH)** (proposition « information ») : réémet les mêmes symboles, contre DIR C et
  ADR 0012 D5 ; repose en outre sur l'HYPOTHÈSE d'indépendance des bruits alors que 83 à 89 % du
  résidu est stable. Exclu du signal de G dans toute révision.
- **G après une campagne de 74 Go de modulations** (proposition « modulation ») : 5 à 7 semaines avant
  tout résultat ; le labo avance en parallèle, G-bis planifiée d'office. **G-bis conditionnée à K6** :
  accès asymétrique ; remplacée par D10.
- **Critère G à « fort ≥ 1,5 × faible »**, ou **G en R2 donnée pour démonstration** : assouplissement
  d'un critère enregistré ; R2 ne sert qu'à la « G partielle », non démonstrative.
- **Fichier G de 4 Mio** (débit du fort dominé par l'acquisition) ; **règle « 2 × F / D(R3) ≤ 100 s »**
  (exigeait 327,7 Kio/s pour 16 Mio) ; **confirmation de K4 en débit de fichier** (infirmait d'avance
  toute G-R finissant après 163,8 s, CALC `tour2.out` § 4) ; **faible G en 1080p60 sur 90 s**
  (10,4 Gio d'une traite).
- **Tenue 8 pour les comparaisons** (sous-estimerait le surcoût) ; **effectif compté en états d'une
  pose** (la pose est l'unité ; seule exception déclarée : K4, confirmée par la session 1).
- **Codes des ancres et de FF1* choisis a posteriori** : biais contre les candidats ; même règle et
  même menu pour tous (D2.5, D2.7), version a posteriori comme borne.
- **Présélection excluant des architectures du tournage** : toutes sont filmées en S1 ; K5 ne retire
  que des variantes, jamais sur le seul débit.
- **Base de calibration « moyenne de bloc »** (sous-estime le fin d'un facteur 3 à 4) ; **modèle
  spatial calé sur des rejeux non validés** (seulement si K3).
- **Piste (3) comme couche du signal de G** : PRE (coût de 17 à 24 % au fort, cellule minoritaire
  fragile) ; candidate à G-bis si K16 la désigne. **G3 et blocs 4 × 4 non récursifs filmés** :
  démappeur ≈ 5 fois FF1 ; évalués par conditionnement. **Parité d'OnionCode comme bit
  prioritaire** : ANT § 8 point 1, PRE ; référence de rejeu.
- **`luma_chroma` avant tout essai de chrominance** ; **120 et 240 i/s** (pas de flux YUV,
  HYPOTHÈSE) ; **protection inégale dans la fontaine, région de Cover comme étalon, Δw = 1** (ANT
  § 8) ; **rendement adaptatif** (exige un retour).

## Lots de réalisation (dans l'ordre ; détail dans `research/reports/ARCHITECTURES_plan.md`)

Les efforts sont des HYPOTHÈSES de conduite. Chemin critique de G : A0 → A1 → A2 → A3 → A4 → A5 → A13.
Chemin de G-bis : A6 → A7 → A8 → A9 → A10 → A5b → A13b. Hors chemin critique : A16 (accumulation).

**A0 : Enregistrement.** Commit de cet ADR, du plan et du registre des prédictions D9 avant l'analyse de
C0. Critère : commit daté antérieur au premier fichier d'analyse de C0.

**A1 : Séance C0 (MESURE, prête).** Plan C0 plus les ajouts du plan (F-r1-c0 obligatoire ; **F-r6**
et F-t3 à tenue 6, paire de K4 ; F-z3b et F-z6b à 60 i/s ; A-a2 avec chrominance), sept groupes de
≤ 8 Gio. Préalables (plan § 2, § 3.2) : déchargement réglé et éprouvé avant toute rafale ;
≥ 20,38 Gio libres sur D: (CALC `tour4.out` § 1). Critères : chaque groupe fermé par `fin` en code 0
(ÉCHEC copié par `--include-failed`, reprise unique sous la règle cumulative ≤ 7,90 Gio) ; étapes
sans `run.json` mises de côté et reprises (`reste`) ; aucune rafale refusée par le garde-fou ;
bruts gardés ≤ 12 Go, bruts locaux ≤ 19,08 Gio ; HDR coupé vérifié ; décodages FF1 après la
séance ; ÉCHEC et reprises publiés (K14).

**A2 : Analyse de C0 (REJEU).** K1, K2, GMI par mode et par zone (avec et sans égaliseur),
synchronisation en R5, champ de vue, effet de la tenue (F-t3 contre F-z3, F-r6 contre F-r1-c0), carte
du flou 8 × 5 et choix anneau / carte pour (4), plans U, V de A-a2, repère R*. Critère : rapport
`research/reports/C0_calage.md` régénéré par script ; P1 à P4 et P18 confrontées.

**A3 : Outils de l'axe codage (`crates/fast/labreplay`, REJEU).** `ff1-multirate` (8-MR, NET D5),
`ff1-complete` (t95, seul outil pour G et G-bis, format commun, rééchantillonnage par blocs de 20
états ou par poses), `ff1-onion` (ON-D4, ON-D9, ON-P4 ; suite des blocs du flux u, décodeur limité
et complet), `ff1-blocs` étendu (dont H4{2,6,10,14} et R8, biais déclaré), LDPC 1/4 et 1/6.
Critères : à un seul code, CSV identiques octet pour octet à `ff1-run` ; 1/4 et 1/6 à ≤ 1 dB de la
limite à 1 % d'erreur de bloc (SIMULATION), sinon hors du menu ; t95 d'un motif synthétique à ± 2 %
de `vorqalux fast-logical` (SIMULATION) ; suites relues par `ff1-complete`, identité limité /
complet sur u (TEST) ; **menu déclaré** dans le rapport du lot, committé avant A4 (D2.5).

**A4 : Porte P1.** K4 sur F-r6 / F-t3 (et F-z5, F-m5 pour la branche (ii)) ; registre de G (D2.8) ;
surcoût de la famille (8) publié. Critère : décision, estimations ponctuelles en NET D5, marge, t95,
branche, seuils de confirmation sans marge et `registre_G.json` (SHA-256) committés avant tout code
du lot A5 ; P6 et P20 confrontées.

**A5 : Lot produit du signal de G (8-MR, FF1-H)** (après clôture de L8 et L8c ; branches (i) ou (ii)).
Révision de l'ADR 0012 ; `crates/fast`, `crates/sched`, `apps/desktop`, `apps/cli` (`fast-decode`,
`--resume`, `--types robuste`), `crates/fast/labreplay` ; lot de type L4 (HYPOTHÈSE MRD). Critères :
`vorqalux fast-logical` (SIMULATION) SHA-256 identique pour 16 et 100 Mio, pertes 0, 1, 3 %, arrivée en
cours d'émission, reprise sur deux captures (`--resume`, fragments persistés) ; décodeur limité aux
états robustes reconstruisant seul ; FF1 à un code et P0 inchangés (empreintes de F-r3 identiques).

**A5b : Lot produit de G-bis** (après A10 et `registre_Gbis.json`, si K16 désigne une candidate).
Même contenu et mêmes critères que A5 pour l'architecture à couches désignée.

**A6 : Labo, modulations et codes.** `weight_class` ((3), témoin, (7a)), Haar par étage et démappeur
conjoint, `binary_mix` (`ring`, carte du flou, `holds`), codes LDPC par classe dans `vqlab codes`
(menu de D2.5), décodeurs limités, **suite des blocs décodés état par état** par condition (limité et
complet, format commun). Critères : boucle sans canal à 0 bit faux ; vecteurs dorés ; identité `_sK`
/ complet ; suite relue par `ff1-complete` (TEST) ; `archi_v1` validée par `vqlab validate`. Sans la
suite de blocs, aucune de (2), (3), (4), (7) n'est désignable pour G-bis, ce qui est écrit.

**A7 : Simulateur et présélection.** K3 ; paramètres Haar-D2 et variantes (3), (4) par la même
procédure ; placement de Z-30 ; registre des paramètres figé. Critère : calage publié (ou « K3 non
tenu » et paramètres par défaut).

**A8 : Séance S1 (MESURE).** 4 poses × 5 modes, `archi_v1` (15 conditions, tenue 6), deux rapatriements
par pose (6,31 et 2,68 Gio ; CALC). Critères : ≥ 90 % des états identifiés par condition, ordre
direct / inverse alterné, aucune rafale refusée par le garde-fou.

**A9 : Analyse de S1.** K5, codes des couches, des ancres et de FF1* (D2.7, menu de D2.5) dans
`rendements_S2.json`, σ_d, effectif de S2 (K15). Critère : registre committé (SHA-256) avant S2.

**A10 : Séances S2 (MESURE).** ≥ 8 poses, survivants + ancres, (7a), (7b) et leurs jumeaux ; pose
défocalisée, pose lointaine, rafale à la main (R1 et R3). Critères : K6 à K9, K12, K13 (7), K16 et
candidate de G-bis publiés (M0) ; `registre_Gbis.json` committé si une candidate est désignée.

**A11 : Chrominance.** C1 (CAP § 9), puis `luma_chroma` et SC si K13 le permet. Critère : (6) jugée
par K5 à K8 ou abandonnée par K13.

**A12 : Cadences (point E).** ST1 : T5, T4a à T4c, M = 12 en R1 et R5 (CAP § 9) ; récepteurs en rejeu :
(a) état dominant (T5), (b) décodeur à deux prises (T4a à T4c, CAP § 4), chacun ≥ 0,9 fois le gain
calculé par CAP § 4, sinon « non tenu » ; ST2 : (7c) seulement si (b) tient, sinon NOT RUN.

**A13 : Séance G (MESURE).** D10. Critère : KG (« G démontré hors ligne », ou G-R ; en branche (ii),
« G partielle », non démonstrative). **A13b : Séance G-bis (MESURE).** D10, même critère.

**A14 : Banc de complexité et d'énergie (TEST, MESURE).** `vq_fast_bench` étendu aux finalistes,
journal `BatteryManager`. Critères : K10, M6 et M7 publiés pour chaque finaliste.

**A15 : Rapport final.** Frontières en M0 par mode et sur tous les axes, confrontation de D9, résultats
négatifs, points de l'annexe A à part, « Précisions » ajoutées à cet ADR. Critère : K14.

**A16 : Accumulation entre états, émulation puis révision M1 de cet ADR** (hors chemin critique ;
annexe A). (a) Émulation par rejeu sur les captures FF1 longues de C0 (puis de G), publiée « à titre
d'information, hors critères » ; (b) après C0 et S1, révision committée qui décide si M1 est ouvert,
sur un critère écrit dans la révision, avant toute séance qui jugerait un point M1.

## Annexe A : Accumulation entre états, axe d'étude hors critères

**A.1 Pourquoi hors critères (décision D-j).** Le régime M1 (8-IR, 8-CH, couches robustes
accumulées entre états) portait presque tous les défauts restants des tours 1 à 4 : (a) il n'est
pas émulable sur S1 et S2 (20 états consécutifs par condition et par pose ; un programme à deux
passages espacés de T_P = 20 états, dont la latence doit rester sous la moitié de la fenêtre, n'y
est pas publiable) ; (b) ses critères étaient réglables par la fenêtre et par la famille de
rendements (l'ancienne branche 1 de K4 comparait 8-IR sur une grille de poinçonnage à 8-MR sur le
menu) ; (c) sous sa propre hypothèse, un programme 8-IR vaut en débit nominal le partage du temps
entre ses deux rendements (CALC `tour4.out` § 2). Aucun critère, registre ou lot produit de cette
version ne lit une grandeur M1.

**A.2 Ce qui est émulé (lot A16 (a), REJEU, publié « à titre d'information, hors critères »).**
Sur les captures FF1 longues : F-r6 et F-t3 de C0 (31 s, ≈ 620 états à tenue 6), F-r1-c0, F-z3,
F-z5, F-m5 (tenue 8), les rafales F-r1 à F-r4 de la séance B, puis les captures R3 de 120 s de G.
Le champ y est binaire 2 px i.i.d., ce qui permet d'émuler en coset : 8-CH (v observations d'un même
mot prises dans des états et des positions différents, combinaison de Chase) ; 8-IR (famille
compatible en rendement prolongeant l'accumulateur IRA jusqu'à un mot mère de 1/6, repli 1/4 ;
premier passage au code de D2.8 ; parité neuve des lots protégés, P = 2, 3, 4, T_P = 20 états) ;
8-SR si l'outil existe ; et l'accumulation du flux u de (5), dont le champ est celui de FF1. Les
couches robustes de (2), (3), (4), (7) ne sont **pas** émulables sur S1 et S2 : NOT RUN dans cette
version. Chaque point publie son programme, la fenêtre, le nombre de lots comptés, et son
équivalent en partage du temps au même menu (même famille de rendements des deux côtés).

**A.3 Hypothèses déclarées.** Bruits indépendants entre passages (HYPOTHÈSE contredite en partie
par les 83 à 89 % de résidu stable, CAP § 2.2) ; permutation par compteur d'état émulée par des
observations prises en des positions différentes ; perte ≤ 0,1 % de la famille compatible dès que
ρ_P / GMI ≤ 0,80, et premier passage équivalent au code FF1 de même rendement ; NET D5 « en régime
permanent » (débit nominal du programme, règle D5 sur les seuls lots dont tous les passages sont
émis dans la fenêtre ; CALC `tour3.out` § 2 pour le biais de l'ancienne définition : 3,23 % à P = 2
sur 31 s). Le repère de diffusion statique R* reste publié comme repère (CALCUL, D1), sans être un
critère.

**A.4 Prédictions informatives (anciennes P7 à P9 ; hors critères).**

| N° | Prédiction | Valeur | Base |
|---|---|---|---|
| P7 | 8-CH code 3, NET D5 : R1 / R3 | 1 601,3 / 534 (v = 3 ; 801 si v = 2) à flou 0 ; 1 601,3 / 200 (v = 8) à flou 0,8 | CALCUL (κ 0,85, bruits indépendants, HYPOTHÈSE), proposition « information » § 2.2, convertie en NET (÷ v) |
| P8 | 8-CH code 4 : R1 / R3 | 1 791,9 / 597 (v = 3) ; 163 (v = 11) | idem |
| P9 | 8-IR, P = 2, T_P = 20 états, q au seuil 0,945 × D(R1, FF1*) | flou 0 : sans égaliseur (ρ₁ = 2/3, q = 0,105, ρ_P ≤ 0,430) 1 513,6 / 158,9 ; avec égaliseur (ρ₁ = 3/4, q = 0,078) 1 693,4 / 132,1 ; flou 0,8 : aucun programme (0,80 × 0,203 = 0,162 < 1/6). Ces débits valent nominalement le partage du temps entre ρ₁ et ρ_P (`tour4.out` § 2) | CALCUL `tour3.out` § 2 sur REJEU NON VALIDÉ (÷2), grille de ρ_P continue (borne haute) |

Mémoire du faible (CALCUL, valeurs souples sur 8 bits, 1 102 500 cellules par état, soit
1,0514 Mio) : à **P = 2**, M = T_P × f₁ × q × 1,05 Mio (lots protégés en attente de leur second
passage), plus au plus 2 états de travail, indépendante de la taille du fichier : 2,09 Mio sans
égaliseur, 1,55 Mio avec au programme de P9 (CALC `tour4.out` § 3, `tour5.out` § 5) ; la formule
n'est pas écrite pour P > 2. Accumulation sur tout le fichier (proposition « information » § 2.3) :
8-CH au code 3, 13,2 octets par octet de fichier ; 8-IR, 19 à 51 octets par octet.

**A.5 Ce qui déclenchera la révision (lot A16 (b)).** La révision est due après C0 et S1, quel que
soit le résultat de l'émulation. Elle décide si M1 est ouvert, sur un critère écrit dans la révision
avant toute donnée qui le jugera, et ne l'ouvre que si elle répond aux trois défauts de A.1 : (a)
des captures assez longues par condition pour tout programme jugé (séance dédiée nommée, ou captures
FF1 longues seulement) ; (b) des critères qui ne dépendent ni de la durée de la fenêtre ni d'une
famille de rendements propre à un côté (même menu des deux côtés, D2.5) ; (c) un gain mesuré
au-delà du partage du temps au même menu, lu au rejeu. Une couche accumulée par Chase, comme 8-CH,
ne sera jamais un signal de G ou de G-bis (DIR C). Jusqu'à cette révision : aucun point M1 dans une
frontière jugée, aucun programme dans un registre, aucun code produit d'accumulation.

**A.6 Reprise persistante.** Indépendante de M1, elle reste exigée et inchangée : fragments RaptorQ
persistés par le magasin du récepteur, variante G-R (D10), `fast-decode --resume` (A5, A5b).

## Corrections après relecture

Cinq relectures adverses le même jour (tours 1 à 5) ; décisions D-a à D-i (tours 1 à 4)
et D-j (tour 5), prises par délégation du propriétaire ; calculs refaits dans CALC. Aucun constat n'a été réfuté ; quatre preuves
ou corrections proposées ont été rectifiées (2-5 : 1 081,1 Kio/s et non « ≈ 897 » ; 2-7 : essai sur
le cadrage de la séance B, faute d'`offload.json` ailleurs ; 3-1 : contrôle final de `fin` sur la
séance entière ; 4-3 : `--check-only` ne rend pas l'étape éligible). « Remplacé par D-j » : la
correction d'alors portait sur le régime M1, désormais hors critères (annexe A).

| Constat | Gravité | Suite donnée (lieu) |
|---|---|---|
| 1-1. Groupes de C0 et pose de S1 au-delà du garde-fou de 8 Gio ; `--finish seance` invalide | bloquant | C0 en sept groupes ≤ 7,20 Gio, S1 en deux rapatriements par pose, règle unique « ≤ 8 Gio non rapatriés » (A1, A8, D10 ; plan § 2, § 3, § 5) |
| 1-2. P6 à ε adaptatif mêlé au NET D5 à ε fixe | important | Famille 8-MR recalculée dans D1 (`famille_d1.out`) ; un seul NET (D1, P6, K4) |
| 1-3. P15 contredit PRE ; ON-D9 sans prédiction | important | P15 corrigée, P15b ajoutée (D9) |
| 1-4. K4 sur une pose avec intervalles par états ; paire de tenues différentes | important | F-r6 ajoutée ; paire F-r6 / F-t3 ; décision de conduite à marge écrite, confirmée par la session 1 (D7, K4) |
| 1-5. Taille de G incompatible avec K4 ; reprise persistante inexploitée | important | t95 et variante G-R (D10, K4, A3, A5) |
| 1-6. 8-CH pouvait devenir le signal de G | important | 8-CH exclu (D-a) (D1, D3 (8), K13) |
| 1-7. Valeurs souples volatiles en M1 | important | Remplacé par D-j : aucune valeur souple persistée exigée ; la reprise persistante (fragments, G-R) reste (annexe A.6) |
| 1-8. Équité asymétrique des codes | important | Ancres et FF1* au même registre et au même menu que les candidats (D-g) (D1, D2.5, D2.7, D2.8) |
| 1-9. Accumulation des couches promise sans lot | important | Remplacé par D-j : non émulable sur S1 et S2, NOT RUN (annexe A.2) |
| 1-10. Accès à G asymétrique | important | G-bis planifiée d'office, même borne de débit (D-d) (D0, K16, D10) |
| 1-11. « G démontré » sur un décodage hors ligne | important | Formulation « G démontré hors ligne … », « validation finale » réservée à G-2 (D-b) (KG) |
| 1-12. K5 retirait sur le seul débit | important | K5 sur trois axes (D-h) (K5, D6) |
| 1-13. Abandon d'ON-D sans unité | important | NET D5 du flux u ; ON-D soumise à K5 (D3 (5), K13) |
| 1-14. K12 (b) omet (5) | mineur | (5) ajoutée (K12) |
| 1-15. Abandon de (7a), (7b) en S1 sans rafale à la main | mineur | Jugées après S2 (K5, K13 (7)) |
| 1-16. « Flou plus fort aux bords » donné pour un fait | mineur | HYPOTHÈSE ; variante Z-30-carte (D3 (4), K13) |
| 1-17. Registre de S2 exigé avant G | mineur | Registre propre à G, règle à une pose (D2.8) |
| 1-18. (7c) sans décodeur à deux prises | mineur | Lot A12 ; sinon NOT RUN (D3 (7c)) |
| 1-19. Directive B : deux classes, une profondeur | mineur | H4{2,6,10,14} et R8 conditionnés (D-i) (D3 (3), A3) |
| 1-20. Étiquettes, unités, caméras, durée de C0 | mineur | Corrigés (D2.1, E2, D5, D10) |
| 2-1. Confirmation de K4 lue en débit de fichier | important | Confirmation en NET D5 ; « un critère ne lit qu'une grandeur » (D1, K4, D10) |
| 2-2. Déchargement de C0 non réglé ; place disque fausse | important | Préalable `--set OFFLOAD_*` et essai réel ; place = plus grosse étape + 2 Gio + 12 Go (A1 ; plan § 2, § 3.2) |
| 2-3. Faisabilité t95 de G-bis sans outil | important | `ff1-complete` unique, format commun, rééchantillonnage par poses (K16, D10, A3, A6) |
| 2-4. Couche accumulée par Chase possible pour G-bis ; interruption-reprise exigée de 8-IR seul | important | Remplacé par D-j : aucune accumulation candidate ; Chase jamais signal (annexe A.5) |
| 2-5. P6 hors D2.8 ; « 3/4 attendu » pour 8-IR | mineur | P6 au programme D2.8, anciens chiffres en bornes (D9) ; 8-IR : remplacé par D-j |
| 2-6. Codes des ancres du surcoût de (8) sans règle | mineur | D2.8 étendue aux ancres (D2.8, K4) |
| 2-7. « Vérification à sec » inopérante ; 18 rafales | mineur | Essai réel du préalable ; 19 rafales (plan § 3.2, § 3.3) |
| 2-8. Abandon de (7a), (7b) réglable après coup | mineur | K13 (7) chiffré ; jumeaux gardés d'office (K5, K13) |
| 3-1. Étape en ÉCHEC jamais déchargée : séance bloquée | important | `--include-failed`, reprise `--suffix bis`, bornes des bruts gardés (A1 ; plan § 2, § 3.2) |
| 3-2. (5) sans suite de blocs pour G-bis | important | `ff1-onion` écrit la suite du flux u (D3 (5), K16, A3) ; son accumulation : remplacé par D-j |
| 3-3. NET D5 d'un récepteur à accumulation dépendant de la fenêtre | mineur | Remplacé par D-j : régime permanent gardé comme hypothèse d'émulation (annexe A.3) |
| 4-1. Programme des couches accumulées non fixé | important | Remplacé par D-j : aucun programme dans un registre (D2.7, D2.8, annexe A) |
| 4-2. Reprises jugées rafale par rafale | mineur | Règle cumulative ≤ 7,90 Gio ; étapes non filmées reprises (plan § 2, § 3.2) |
| 4-3. Rafale du labo sans analyse ; ÉCHEC encore en attente | mineur | Cas (a) : arrêt nommé ; cas (b) : `attente_admise` (plan § 2, § 3.2) |
| 4-4. Mémoire de 8-IR prise sur tout le fichier | mineur | Mémoire au programme, en annexe A.4 (hors critères) |
| 5-1. Programme P = 2, T_P = 20 états irréalisable sur S1 et S2, non publiable par D1 (iii) | important | Levé par D-j : accumulation des couches NOT RUN, hors critères (annexe A.1, A.2) |
| 5-2. En M1, côté (8) de K7 et K12 (b) réduit à un point | important | Levé par D-j : K7, K12 (b), K16 en M0 seulement, des deux côtés au même menu (D8) |
| 5-3. Branche 1 de K4 : deux familles de rendements | important | Levé par D-j : branche supprimée ; K4 à trois branches sur 8-MR, même menu des deux côtés (D2.5, K4, P20) |
| 5-4. `reste` prenait l'existence du dossier pour une étape filmée ; `lab-run.sh` crée le dossier avant `lab-tx` | mineur | `reste` teste `run.json` ; dossier sans `run.json` renommé `<étape>-avant-capture-HHMMSS` (convention de `lab-run.sh` l. 1360-1366), étape reprise sans suffixe ; boucle de décodage limitée aux dossiers à `run.json` (plan § 2, § 3.2) |
| 5-5. Formule de mémoire exacte pour P = 2 seulement | mineur | Écrite pour P = 2 seulement, en annexe A.4 (`tour5.out` § 5) |

**Restent non levés.** (i) La marge de K4 (× 1,2 au mode faible, × 1,05 en R1) est un choix écrit
d'avance, appuyé sur la dispersion de la GMI entre poses (4,9 %), vérifié seulement par la session 1.
(ii) La branche (ii) de K4 lit R2 à tenue 8 (F-z5, F-m5) pour un signal émis à tenue 6 ; l'effet de la
tenue n'est mesuré qu'en R3. (iii) La place disque de C0 (21,92 Gio relevés pour 20,38 exigés)
laisse 1,54 Gio de jeu, qui doit contenir les sorties d'analyse (HYPOTHÈSE). (iv) L'essai du
déchargement et la fonction `fin` réelle sont NOT RUN (réseau et téléphone) ; `fin`, `reste`,
`sans_controle` et `attente_admise` ne sont vérifiées que par `bash -n` et sur des séances factices
hors dépôt, outils remplacés par des bouchons. (v) Une rafale du labo dont l'analyse échoue arrête
encore la séance tant qu'un lot outil ne la rend pas éligible à `--include-failed`. (vi) P20 suppose
que la perte ≤ 0,1 % suit le critère R / GMI et, pour 1/4 et 1/6, un NET proportionnel au rendement.

**Tour 6 (par délégation du propriétaire, sans nouvelle relecture).** La vérification du tour 5 a laissé un constat
important et trois mineurs, traités directement :

| Constat | Gravité | Suite donnée (lieu) |
|---|---|---|
| 6-1. Les D(R1) de P20 étaient calculés pour la part robuste minimale donnant 120 Kio/s au faible, pas pour le programme que K4 juge ; la règle de période ne fixait pas le nombre d'états robustes | important | Composition du programme fixée (plus petite part robuste k / p, p ≤ 8, qui tient le rapport 0,2 ; puis plus petite période) ; P20 recalculée sur ce programme ; 1/6 exclu comme type robuste d'un signal de G ; libellé de P6 corrigé (D3 (8), D9 P6 et P20 ; CALC `tour6.py`, `tour6.out`) |
| 6-2. Une étape non filmée « reprise sans suffixe » : faux pour F-r1-c0 | mineur | « Même commande que la première fois, suffixe d'origine compris, jamais -bis » (plan § 2, § 3.2) |
| 6-3. Dans G2, l'arrêt de la première boucle n'empêchait pas la seconde | mineur | Les deux boucles sont enchaînées par un drapeau (plan § 3.2) |
| 6-4. Durée de rapatriement entre captures donnée pour R3 seulement | mineur | « 5,4 à 10,8 min (R3), 4,8 à 9,6 min (R2) » (plan § 5.6) |

Points laissés OUVERTS au tour 6, à reprendre à la révision d'après C0 (lot A16) : la branche (ii) de K4 lit R2 sur des rafales à tenue 8 pour un signal émis à tenue 6 ; (7a) et (7b) gardent 4 états de valeurs souples de base, déclarés comme cadence lente et non comme accumulation ; une rafale du labo dont l'analyse échoue arrête encore la séance ; les fonctions de conduite de séance du plan n'ont tourné que sur des séances factices.

## Révision après C0 (2026-12-05)

Révision datée, écrite **avant toute nouvelle donnée** (séance G et suivantes) ; elle dit ce qu'elle
remplace, où, et pourquoi. Faits établis (ils priment) : téléphone tenu à la main dans toutes les
séances, sans support (`STATUS.md`, 19 h 40 et 19 h 45) ; un appareil, modes filmés en séquence ;
l'utilisateur passe rarement (30 à 60 min) ; orientation du 2026-12-05 au soir : « La véritable
rupture de VORQALUX serait de fournir une plage dynamique de débits extrêmement large à partir d'un
signal optique unique. » Sources : `research/reports/C0_calage.md` (C0), `research/reports/data/c0_calage/` ;
calculs `apres_c0_regle`, `apres_c0_registre`, `apres_c0_seance` (`.py`, `.out`, CALC).
**Corrigée après relecture**, le même jour, avant toute donnée nouvelle (table finale, Rév. i) :
registre, échelle et règle de prédiction uniques, communs avec l'ADR 0012 ; planchers de la plage
dynamique ; règle d'admission statistique ; durée de séance fondée sur la conduite mesurée en C0.

### Rév. a : Ce que C0 a montré et démenti (détail : C0 § 0 à § 9)

- MESURE à la main, décodage hors ligne : `f24m.bin` (24 Mio) reconstruit en 1920 × 1080 au code 0
  (F-t3, 857,3 Kio/s de débit de fichier) et en 3840 × 2160 au code 3 (F-r6, 1 631,1 Kio/s). Deux
  signaux différents : ce n'est pas G.
- K1 (REJEU) : R3 tient le code 0 sans égaliseur, le code 2 avec ; R1 ne tient aucun code ≤ 1 % sur
  toute la capture, à cause d'un incident de cadrage dû à la main (19 états perdus, 3,06 %).
- K2 non tenu ; flou 0,8 px rejeté ; deux prises directes à la main du même mode s'écartent déjà de
  15,9 % (1080p) et 41,6 % (720p) en information par classe. K4 non prononçable à la lettre.
- Labo (MESURE, RS dur) : cellules de 4 px lues jusqu'en 1920 × 1080, de 8 px en 1280 × 720 ; Haar :
  aucun avantage mesuré (10 couples sur 12 contre lui).
- Démentis : P4 ; l'hypothèse de P20 « la perte ≤ 0,1 % suit R / GMI » ; « une seule pose » ; le
  constat « champ du mode 4K plus étroit de 6,7 % » (retiré par C0 § 5.1).

Prédictions de D9 (C0 § 8) : P1 tenue sans égaliseur (code 0), dépassée avec (code 2) ; P2 non
testable (R2 non filmé) ; P3 tenue (0,4952) ; P4 démentie (1,995) ; P5 tenue par construction ; P6
dans la fourchette au seul critère R / GMI, base démentie (un code de moins en R1 à la main) ; P7 à
P17 et P19 NOT RUN (variantes non construites, A-a2 non filmée) ; P18 au-dessus du modèle en R3
(× 1,520 et × 1,574), × 1,172 à × 1,177 en 4K ; P20 en partie tenue (robuste code 0, programme 8 / 3
retrouvé à 294,0 / 1 295,1 Kio/s au seul critère R / GMI), démentie pour la perte.

### Rév. b : Décisions D-k1 à D-k7

**D-k1 : La main est la condition de référence.** *Texte.* Toute prise est faite téléphone tenu à
la main. « Même pose » et « même support » se lisent « prises à la main répétées » ; l'unité de
réplication de D7 est la prise ; l'échelle médiane (éq. 4K), son étendue et la vitesse du centre de
chaque prise sont publiées avec toute comparaison ; M4d est sans objet. *Remplace.* D5 l. 478 ; E6
l. 463-464 ; M4d l. 498 ; D7 l. 516-527 ; K2 l. 550 ; K4 l. 560 ; K13 (7) l. 652-656 ; D10 l. 765 et
770 ; plan § 2 (l. 204-205) et § 3.3. *Motif.* Fait établi ; support refusé. *Conséquence chiffrée.*
Les 4,9 % d'écart-type relatif de la GMI entre rafales de la séance B (D7) étaient déjà un écart
entre prises à la main : le tableau de puissance de D7 reste valable. Deux prises directes d'un même
mode diffèrent de 3,2 % (1080p) et 7,4 % (720p) d'échelle (C0 § 4.2). K13 (7) : (i) se lit sur des
prises à la main ; (ii) est sans objet. *Retrait.* Support accepté par l'utilisateur. *Note.* Le rapport de la séance B écrit « Téléphone posé
sur son support » (`research/reports/FF1_seanceB.md` l. 80) ; `STATUS.md` (réponses de 19 h 45, point 1)
établit que toutes les séances antérieures étaient à la main. D-k1 et `STATUS.md` priment ; le
rapport n'est pas réécrit.

**D-k2 : Règle d'admission d'un type à la main** (remplace la condition de perte de D2.8 ; corrigée
après relecture : règle C3 de Rév. c). *Texte.* Un type (cellule, code) est admis à un mode cible si,
sur une capture directe à la main de ce mode : (a) R / GMI ≤ 0,80, la GMI du type étant lue par le
rejeu en coset (`ff1-run`, colonne `type`) ; (b) son NET D5 est publiable sur toute la capture
(ε_D5 ≤ 10 %, un état affiché jamais observé compte ses B blocs perdus) ; (c) la borne haute
unilatérale de Clopper-Pearson à 95 % de ses pertes sur les états vus en entier sur 4 marqueurs est
≤ 2 %, calculée sur au moins 300 blocs de ces états ; sous 300 blocs, le type est « non jugeable » à
cette prise et ne compte pas. La clause « ces états forment au moins 90 % des états affichés » de la
première rédaction est retirée : (b) compte déjà les états hors champ. *Remplace.* D2.8 l. 224-226
(« perte … ≤ 0,1 % ») et sa reprise dans K4 et A4 ; la clause (c) de la première rédaction (seuil
ponctuel de 1 %). *Motif.* À la main, un état hors champ est un effacement que la fontaine couvre ;
un seuil ponctuel est tranché par un seul bloc d'un type rare (1 perdu sur 96 : 1,04 %), et le seuil
de 1 % avait été choisi après avoir vu que 0,1 % refusait F-t3. *Conséquence chiffrée*
(`apres_c0_regle.out` § 4 et § 5, en information). C3 donne les mêmes codes que A sur les quatre
captures de C0, avec et sans égaliseur : R1 (F-r6) 0 à 2 sans, 0 à 3 avec ; R3 (F-t3) 0 sans, 0 à 2
avec. Séance B, code affiché : F-r1, F-r2 et F-r3 admis ; F-r4 (code 5) refusé (R / GMI 0,894,
ε_D5 10,53 %), alors que son fichier est reconstruit : la règle juge la publication d'un NET, pas la
reconstruction. Sous 2 %, il faut 149 blocs sans perte, 236 avec une perte, 313 avec deux.
*Retrait.* Un type admis par une prise de G et non publiable sur une seconde prise du même mode :
règle revue avant la suite.

**D-k3 : Le chemin vers G ne passe plus par une porte K4 bloquante.** *Texte.* (a) Le lot produit
A5 (8-MR, « FF1-H » ; conception : ADR 0012, révision FF1-H) démarre maintenant, avec un programme
paramétrable dans la grammaire `--program` de l'ADR 0012 : types (cellule, code), nombre d'états par
type, période p ∈ {16, 32, 64}, disposition par la règle de l'ADR 0012 § 1.2, sans rang explicite ;
dérogation écrite au critère « registre committé avant tout code du lot A5 ». (b) Le registre
provisoire est UNIQUE (Rév. d) : un seul `registre_G.json`, une seule échelle de récepteurs, une
seule règle de prédiction, communs avec l'ADR 0012 ; il est committé avec cette révision et figé
(SHA-256 des fichiers et du registre) avant la séance. Aucune capture physique
de FF1-H n'a lieu avant le gel. Toute modification du registre après le commit provisoire est datée,
motivée, et ne s'appuie que sur la SIMULATION ou sur des pièces déjà versées. (c) La séance G filme
chaque programme à la main sur l'échelle de récepteurs du registre (plan, révision après C0, R-2) ;
si le temps le permet, une seconde émission (réplication) et la paire témoin FF1 à un code. (d)
Critère : Rév. e. *Remplace.* D10 « Chemin de G » l. 711-714 ; K4 l. 558-590 (porte, confirmation
par la session 1, session 2) ; D2.8 l. 231 ; A4 l. 904-907 ; A5 l. 909 (« branches (i) ou (ii) ») ;
G-0 l. 728-730, sans objet. *Motif.* Les deux types d'un signal 8-MR ont chacun reconstruit le
fichier dans leur mode (MESURE) ; l'utilisateur vient rarement ; DIR G demande la preuve physique.
*Conséquence chiffrée.* K4 est calculée sur les prises de G, en information (seuils 120 et
1 075,2 Kio/s, NET D5) ; l'étape « porte P1 une à deux semaines après C0 » (plan § 6, HYPOTHÈSE)
disparaît. *Retrait.* Programme paramétrable impossible sans changer FF1 à un code (empreintes de
F-r3) : retour à un registre figé avant le code.

**D-k4 : Cadrage à la main.** *Texte.* Fenêtre d'échelle 0,93 à 0,97 éq. 4K (divisée par k à k fois
la distance), cadrage fait dans le mode de la rafale qui suit. *Remplace.* D5 l. 478 (« cadrage 4K
1,00 à 1,05 ») ; plan § 3.1 (cadrage en 1920 × 1080). *Motif.* À 0,986, les carrés noirs restaient
à 20 px du bord sur les dix rafales de C0 ; à 0,967, à 40 px (C0 § 5.4). *Conséquence chiffrée.*
Cellule de 2 px vue à 1,86 à 1,94 px capteur en 4K au lieu de 2,0 à 2,1 ; en 1280 × 720, cellule de
4 px à 1,27 px de mode au lieu de 1,33 à 1,43 : information prédite 0,802 (règle unique,
HYPOTHÈSE croisée : sous le plus petit point de 4 px) au lieu de 0,884 à 0,938 mesurés, code admis 2
au lieu de 3 (`apres_c0_registre.out` § 3). Effet sur les pertes : NOT RUN. Préalable outil :
`cadrage.py` vise 1,00 à 1,05 (l. 56-57), `lab-run.sh --cadrage` filme en 1920 × 1080. *Retrait.*
GMI avec égaliseur < 0,8333 (seuil du code 3) sur les prises E1 de G sans incident de cadrage.

**D-k5 : Aucun rejeu réduit ne vaut capture directe.** *Texte.* Tout résultat fondé sur un rejeu
réduit par logiciel reste REJEU NON VALIDÉ, en information, hors de tout critère, registre et choix
de code. *Remplace.* K2 l. 549-553 ; la présélection d'A7 se fait par K3 ou par défaut. *Motif.* K2
non tenu ; deux prises directes à la main s'écartent déjà de plus de ± 10 %. *Conséquence chiffrée.*
Les modes réduits se mesurent en capture directe (S1, S2, G) ; P1 à P3, P6, P11, P13, P15, P15b et
P20 gardent leur base REJEU NON VALIDÉ. *Retrait.* K2 reformulé contre la dispersion entre prises
directes, tenu sur deux séances.

**D-k6 : Durée d'une rafale de transfert.** *Texte.* Toute rafale destinée à un transfert complet
dure au moins 1,25 × F / D, D = NET D5 que le récepteur visé tire des types qu'il lit. Pour G, F est
choisi pour que le plus faible récepteur visé finisse en moins de 60 s ; une prise de E3 ou d'un
récepteur plus faible est dimensionnée pour le type le plus robuste qu'elle lit, seul (règle
complète : `apres_c0_registre.out` § 6). *Remplace.* D10 l. 748-751 (F de 16 à 32 Mio, capture R3 de
120 s) et l. 766-769. *Motif.* F-z3, F-z3b : 31 s à 587,6 Kio/s portent au plus 17,8 Mio < 24 Mio ; il
fallait 1,25 × 24 576 / 587,6 = 52,3 s. *Conséquence chiffrée.* G-A : 12 Mio, captures de 13 s (E1)
et 54 s (E3) ; G-C : 512 Kio (deux chunks), captures de 17 s (E1), 20 s (E2), 58 s (E3 à E5).
*Retrait.* t95 disponible (`ff1-complete`, A3) : la règle devient t95 ≤ 60 s.

**D-k7 : Plage dynamique d'un signal unique** (corrigée après relecture). *Texte.* Le signal de G
vise la plage dynamique la plus large que le matériel permette : programme périodique à N types
(2 ≤ N ≤ 6), type = (cellule de 2, 3, 4, 6, 8 ou 12 px, code du menu), symboles nouveaux du même
fichier, un tourniquet par type ; chaque récepteur décode tous les types qu'il peut ; le type le plus
robuste reconstruit seul. Grandeurs publiées, définies avant toute donnée :

- **D(r)** = somme des NET D5 (D1, cadence d'états mesurée) des types ADMIS à r par D-k2 sur la
  prise ; un type non admis ou non jugeable compte 0, même s'il a livré des blocs.
- Un récepteur r **compte** si : (i) sa prise reconstruit le fichier (SHA-256) ; (ii) tous les
  récepteurs filmés plus forts que lui dans l'échelle comptent (contiguïté ; un récepteur de
  priorité 2 non filmé est nommé) ; (iii) D(r) ≥ D_min = 1,25 × 2 chunks / 60 s = 10,67 Kio/s ;
  (iv) η_r ≥ 0,25, avec η_r = D(r) / (plus grand NET D5 plein temps des types du programme admis à
  r) ; (v) F ≥ 2 chunks (512 Kio).
- **P = D(E1) / D(r_min)**, r_min = le plus faible récepteur qui compte. P est toujours publiée avec
  D(r_min), F, la taille de l'écran émetteur, η_r de chaque récepteur, et η_r^menu = D(r) / D*(r),
  D*(r) étant le meilleur FF1 à un type prédit pour r par la fonction figée du registre (CALCUL), avec
  la décomposition P = [D*(E1) / D*(r_min)] × [η_E1^menu / η_rmin^menu].
- **S = 1 − D(E1) / NET*(E1)**, NET*(E1) = NET D5 plein temps du meilleur code de 2 px admis à E1,
  lu sur la MÊME prise E1 par le rejeu en coset de ses états de 2 px (c2:3 : 1 601,3 Kio/s à
  20 états/s). La paire témoin n'est qu'un contrôle (exception : M11).
- **Nature.** P et S en NET D5 sont un CALCUL conditionné à des décodages et des admissions
  mesurés : la séance ne mesure, par type et par récepteur, que l'événement « admis ou non » et la
  cadence d'états. Une plage en débit de fichier n'est mesurable que si le plus faible finit en au
  plus 60 s et le plus fort en au moins 5 s : P_fichier ≤ 60 / 5 = 12. Elle est publiée pour G-A.

*Remplace.* D3 (8) l. 420 (« au plus deux types, période ≤ 8 ») ; la règle de programme de D3 (8)
reste celle des programmes à deux types, exprimée en p = 16 (Rév. d) ; la première rédaction de D-k7
(P sans plancher, S à trois définitions). *Motif.* Orientation de l'utilisateur. Sans plancher, P
croît quand la part du type robuste baisse : à la relecture, P-C de l'ADR 0012 passait de 186,4 à
820 quand le plus faible tombait de 6,2 à 1,4 Kio/s. *Conséquence chiffrée* (Rév. d). P prédite
67,0 pour G-C (E1 / E5, HYPOTHÈSE croisée en E4 et au-delà), 4,4 pour G-A ; S 52,5 % et 19,1 %.
Écart physique prédit D*(E1) / D*(r) : 4,6 jusqu'à E4, 20,8 jusqu'à E5 (CALCUL, HYPOTHÈSE croisée) ;
avec η ≥ 0,25 aux deux bouts, un partage du temps ne dépasse pas environ 4 fois cet écart.
*Retrait.* Aucun ; le partage du temps est un départ (Rév. f). *Objection à F4 et à la rédaction
initiale de D-k7.* La définition posée par délégation du propriétaire (P = D(fort) / D(plus faible qui reconstruit),
sans plancher) se gonfle à volonté : d'où les conditions (iii) à (v) et la publication des η. Le
plancher (iv) porte sur les types du programme, seuls mesurés ; un plancher sur η^menu serait plus
juste, mais D*(r) est une prédiction croisée en E3 et au-delà : il est publié, pas exigé.

### Rév. c : Formulations candidates de D-k2 et effet sur C0 (CALCUL, en information)

Toutes gardent R / GMI ≤ 0,80. A : NET D5 publiable sur toute la capture. B : A + pertes ≤ 0,1 %
sur les états observés (forme proposée initialement). C1 : A + pertes ≤ 0,1 % sur les états
vus en entier sur 4 marqueurs (≥ 90 %). C2 : C1 avec 1 %. C3 (ajoutée après relecture) : A + borne
haute de Clopper-Pearson à 95 % ≤ 2 % sur les états vus en entier sur 4 marqueurs, au moins 300
blocs. Code le plus haut admis (`apres_c0_regle.out` § 2 et § 4 ; F-t3 : rangs 0 à 2 vus sur 3
marqueurs, HYPOTHÈSE contrôlée) :

| Capture (mode) | Produit / égaliseur : A | B | C1 | C2 | C3 |
|---|---|---|---|---|---|
| F-r6 (R1) | 2 / 3 | aucun / aucun | 2 / 3 | 2 / 3 | 2 / 3 |
| F-t3 (R3) | 0 / 2 | aucun / 1 | aucun / 1 | 0 / 2 | 0 / 2 |
| F-z3 (R3, tenue 8) et F-z3b (R4) | 0 / 2 | 0 / 2 | 0 / 2 | 0 / 2 | 0 / 2 |

B refuse tout code en R1 : les états de l'incident sont observés (sur 3 marqueurs) et perdus. C1
refuse le code 0 de F-t3, dont la capture a reconstruit le fichier (50 des 52 blocs perdus dans un
état). C2, retenue dans la première rédaction, n'a fait basculer aucun cas (mêmes codes que A sur C0
et sur la séance B) ; son seuil de 1 % a été fixé après avoir vu C0 ; sur un type rare de G, un seul
bloc perdu le dépasse. **Retenue : C3** (texte de D-k2) : mêmes codes que A sur C0 ; elle n'a pas été
réglée sur C0 (borne statistique, niveau et plafond choisis avant de la calculer) ; elle exige un
nombre de blocs écrit d'avance. Sur C0, aucun couple à R / GMI ≤ 0,80 ne perd plus de 0,1753 % sur
les états vus sur 4 marqueurs ; ε_D5 ≤ 10 % tolère au moins 3 % de pertes (m = 8) et 5 % (m = 3).

### Rév. d : Registre de G provisoire, UNIQUE (CALCUL ; figé avant la séance)

Corrigée après relecture. Ce registre REMPLACE le tableau G-A / G-B / G-C de la première rédaction
(p = 8, 4 et 10, rangs explicites : non émissibles par le produit conçu dans l'ADR 0012) et le
tableau P-A / P-C de l'ADR 0012 (§ 6 bis, marqué « remplacé »). Source unique :
`apres_c0_registre.py` et `.out` (« § n » ci-dessous).

**Échelle de récepteurs, déclarée d'avance.** Un appareil (Galaxy S24+), tenu à la main, modes filmés
en séquence ; s_mode = pixels de mode par pixel d'écran, visée 0,95 éq. 4K (D-k4). E1 3840 × 2160 de
près (0,950) ; E2 2560 × 1440 de près (0,633) ; E3 1920 × 1080 de près (0,475) ; E4 1280 × 720 de
près (0,317) ; E5' 640 × 360 de près (0,158) ; E5 1280 × 720 à double distance (0,158) ; E6
640 × 360 à double distance (0,079 ; marqueurs de 9,5 px, sous le seuil de 10 px : point négatif
prédit). Correction : la première rédaction disait « aucun mode sous 1280 × 720 ». C'est faux pour
le téléphone : le relevé `probe.json` de la séance 1 annonce 640 × 360, 352 × 288, 320 × 240,
256 × 144 et 176 × 144 (60 i/s au plus), et `CaptureFormat.kt` (l. 212-218) résout toute taille
annoncée ; seule la liste blanche de `lab-run.sh` (l. 318-319) l'impose, et une ligne du lot outil
l'étend à 640 × 360. E5' et E5 ont le même s_mode : leur comparaison sépare l'effet du mode de celui
de la distance (HYPOTHÈSE « distance = mode », testée dans la même séance).

**Bases** (§ 1 ; MESURE et REJEU versés).
- Cellule de 2 px : GMI des captures FF1 physiques à la main, produit et égaliseur, de C0 (F-r6, F-t3,
  F-z3, F-z3b) et de la séance B (F-r1 à F-r4, `ff1_L8c/quatre_rafales/`), sous la même étiquette
  REJEU. Échelle de la séance B : échelle locale au centre de la rafale (0,9713 à 1,0438), non celle
  du cadrage (0,9464 à 1,0306). GMI à 4K sur six prises : produit 0,7842 à 0,9114, égaliseur
  0,9230 à 0,9812. F-r6, base unique de la première rédaction, est la plus basse des six.
- Cellules de 3, 4 et 8 px : information dure du labo de C0, toutes les prises directes, A-m5
  (1440p) compris.
- C0 réfute « même information à pixels de mode égaux » à 2 px par cellule : cellule de 4 px du labo
  à 2,037 px, I = 0,9986 (A-d3) ; cellule de 2 px du produit à 2,081 px, GMI = 0,7842 (F-r6). Le seul
  décodage mesuré de 4 px en 720p (A-d6, A-m6, RS(255, 191) dur) a échoué ; c'est un code dur plus
  faible que le LDPC, mais c'est le seul point.

**Règle de prédiction unique** (HYPOTHÈSE déclarée ; fonction `info` du script, figée au gel).
x = s_mode × c. (1) Dans le domaine des points de même cellule : interpolation linéaire entre les deux
points qui encadrent x ; au-dessus du plus grand, sa valeur. (2) Sous le plus petit point de même
cellule : interpolation entre le point du labo immédiatement inférieur (toute cellule) et ce plus
petit point, étiquetée **HYPOTHÈSE croisée** ; 6 et 12 px, sans point propre : interpolation entre
points du labo, croisée. À x égal (0,01 px près), la valeur la plus basse. Code admis : R ≤ 0,80 × I,
codes décidés 0 à 3, pour toutes les cellules (la première rédaction ne l'appliquait pas aux 2 px).
Variante **prudente**, publiée à côté et jamais utilisée pour le verdict : point de même cellule
immédiatement inférieur, sinon point du labo immédiatement inférieur. Configuration de décodage du
verdict : `fast-decode --neighbor-eq` à toutes les prises (égaliseur EXPÉRIMENTAL du produit) ; le
décodage sans égaliseur est publié. Après la séance, la fonction est appliquée à l'échelle MÉDIANE
MESURÉE de chaque prise ; les valeurs ci-dessous sont calculées à 0,95.

Lecture à 0,95 (§ 3). En 1280 × 720 de près, AUCUN type n'est dans le domaine mesuré (cellule de 4 px
à 1,267 px contre 1,334 au plus bas, 8 px à 2,533 contre 2,668) : toute prédiction en E4 et au-delà
est croisée. En 1920 × 1080, la cellule de 2 px (0,950 px) est sous F-t3 (0,990 px) : croisée aussi.
Meilleur FF1 à un type prédit, D*(r) : E1 c2:3 1 601,3 ; E2 c2:2 1 356,4 ; E3 c2:1 1 193,1 (croisée) ;
E4 c3:0 349,3 (croisée) ; E5' et E5 c6:0 77,1 (croisée) ; E6 aucun (Kio/s).

**Programmes** (grammaire `--program` de l'ADR 0012 ; NET D5 en Kio/s, M = 20, 20 états/s, écran
3200 × 2000 ; § 4) :

| Programme | `--program` (p = 16) | F | D(E1) | D(E2) | D(E3) | D(E4) | D(E5') = D(E5) | D(E6) | P | S |
|---|---|---|---|---|---|---|---|---|---|---|
| **G-A** prudent | `c2:3x10,c2:0x6` | 12 Mio (48 chunks) | 1 295,1 | - | 294,3 (croisée) | 0 | - | - | 4,4 (E1 / E3) | 19,1 % |
| **G-C** plage large | `c2:3x4,c2:2x3,c4:3x4,c8:0x5` | 512 Kio (2 chunks) | 760,1 | 359,8 | 105,5 | 11,3 (croisée) | 11,3 (croisée) | 0 | 67,0 (E1 / E5) | 52,5 % |

- **Table T** (résidu du compteur → type ; règle de l'ADR 0012 § 1.2) : G-A, c2:0 aux résidus 0, 2,
  5, 8, 10, 13, c2:3 ailleurs ; G-C, c2:2 en 0, 5, 10 ; c4:3 en 1, 4, 8, 12 ; c8:0 en 2, 6, 9, 13,
  14 ; c2:3 en 3, 7, 11, 15. G-A suit la règle de D3 (8) (plus petite part robuste qui tient le
  rapport 0,2 ; 6 / 16). G-C est choisi pour tenir les planchers de D-k7 de E1 à E5 avec des types
  lus dans les deux variantes de la règle (c8:0 de E1 à E5 ; c4:3 en E2 et E3 ; c2:2 en E2).
- **Types lus** : G-A, E1 c2:3 et c2:0 ; E3 c2:0. G-C, E1 les quatre ; E2 c2:2, c4:3, c8:0 ; E3
  c4:3, c8:0 ; E4, E5' et E5 c8:0 seul ; E6 aucun.
- **Efficacités** η_r (types du programme) / η_r^menu : G-A, E1 0,809 / 0,809, E3 0,375 / 0,247.
  G-C, E1 0,475 / 0,475 ; E2 0,265 / 0,265 ; E3 0,280 / 0,088 ; E4 0,312 / 0,032 ; E5 0,312 / 0,147.
  Décomposition (valeurs arrondies) : G-C, P ≈ 20,8 × 0,475 / 0,147 ≈ 67 ; G-A, P ≈ 1,3 × 0,809 / 0,247 ≈ 4,4. En E3 et
  E4, G-C sert mal le récepteur (η^menu 0,088 et 0,032) : la plage vient de ce choix, et c'est écrit.
- **Planchers** : tenus par G-A (E1, E3) et par G-C (E1 à E5) ; E6 ne compte pas.
- **Variantes** (§ 4, § 5). Prudente : G-A ne lit rien en E3 à 0,95 (lit c2:0 aux échelles de C0) ;
  G-C inchangé. Sans égaliseur : G-C perd c2:2 en E2 (D(E2) 105,5). Cadrage 0,93 : inchangé ; 0,97 :
  G-C lit aussi c2:2 en E3 (359,8) et c4:3 en E4 (105,5). Échelles de C0 : G-C lit c4:3 en E4 (105,5).
- **G-B retiré** (`c2:3x12,c2:2x4`, calculé pour mémoire au § 4) : c2:2 n'est pas lu en E3 à 0,95
  par la règle unique (I = 0,684, croisée ; il faut 0,714) ; il l'est aux échelles de C0 (339,1).
- **Débit de fichier** : G-A, E1 en 9,5 s, E3 en 41,8 s : P_fichier mesurable. G-C : E1 finit en
  0,67 s : P se publie en NET D5 seulement (D-k7).
- **Fichiers** : aléatoires, 12 Mio (G-A) et 512 Kio (G-C) ; noms et SHA-256 dans `registre_G.json`,
  écrits au gel. Le § 8 du `.out` donne le registre proposé (programmes, table T, liste de la
  condition 5, configuration de décodage, prédictions à 0,95, planchers).
- **Durées de capture** (§ 6) : G-A, E1 13 s, E3 54 s ; G-C, E1 17 s (300 blocs de c8:0), E2 20 s,
  E3, E4, E5', E5 58 s (c8:0 seul : 1,25 F / D = 56,4 s), E6 20 s.
- **Synchronisation** (§ 2) : à M = 20, bande de règle de 4,12 / 2,06 / 1,03 px de mode en E4 / E5 /
  E6, limite ≈ 1,5 (FORMAT.md § 4.2) ; marqueurs de 38 / 19 / 9,5 px (seuil 10 px). Remède unique, si
  E6 devient visé : **M = 32**, par la règle de l'ADR 0012 § 4.4 (la première rédaction proposait
  M = 24 : remplacé). En 1280 × 720, le front du LABO a verrouillé 100 % (A-d6) et 95,7 % (A-m6) des
  images, bandeau lu sur 100 % et 75,1 % (MESURE, `geometrie/synchro.csv`) ; front FF1 : NOT RUN. La
  prise GC-E4 ouvre la séance et sert de porte d'interprétation de E4 à E6 (plan, R-2).
- **Exigé du produit (A5)** : cellules de 4 et 8 px dans un programme mêlé (`MAX_CELL_PX = 4`,
  `geometry.rs` l. 45) ; cellule et code par état ; identité de session sans cellule ni code ; un
  tourniquet par type ; `--types exclude-densest` (ADR 0012 § 4.6).
- **Écran émetteur** : la plage vaut pour 3200 × 2000. À M = 20, la cellule de 8 px n'a aucun bloc
  sur 1920 × 1080 (ADR 0012, `apres_c0_ff1h_programmes.out` § 9) : G-C y serait refusé.
- **16 px écarté** : représentable par une table du quartet de l'octet [7] (ADR 0012 § 1.1 corrigé),
  sans intérêt tant que M < 32 et que l'écran est sous 3840 × 2160 ((16,1) : un bloc par état,
  13,6 Kio/s à plein temps, M = 20, 3200 × 2000).
- **Fragments** : G-C n'a que deux chunks ; le critère (e) de l'ADR 0012 (couverture des chunks par le
  type robuste seul) est jugé sur G-A (48 chunks ; E3 ne lit que c2:0). G-R (reprise persistante) :
  séance suivante, une seule émission continue, plus courte que le rebouclage des ESI (§ 7 : 166 min
  pour G-C, 2 338 min pour G-A).

### Rév. e : Critère de G révisé (remplace KG l. 784-810 pour G ; G-bis le reprend)

« **G démontré hors ligne** » pour un programme du registre si, pour UNE émission :

1. le journal de l'émetteur montre une session, une étiquette, un programme, aucun redémarrage ni
   commande entre la première et la dernière prise de cette émission ;
2. la première prise valide (contrôle non ÉCHEC) en 3840 × 2160 et la première en 1920 × 1080 de
   cette émission reconstruisent chacune le fichier, SHA-256 identique au registre, décodées à froid ;
3. la définition linéaire du mode faible est au plus la moitié de celle du fort (1920 face à 3840) ;
4. le débit du mode faible est au plus la moitié de celui du fort : débit de fichier pour G-A (les
   deux durées dépassent 5 s) ; D(r) en NET D5 (D-k7) pour G-C ;
5. le décodage de la prise 1920 × 1080 refait avec `--types exclude-densest` (tous les types sauf le
   plus dense du programme ; liste écrite au registre : G-A `c2:0`, G-C `c2:2,c4:3,c8:0`) reconstruit
   aussi le fichier dans la durée de la prise.

« **G répliqué** » : une seconde émission du même programme, relancée et déclarée, satisfait aussi
les points 1 à 5. Une reprise (« -bis ») faite dans une nouvelle émission impose de refilmer l'autre
mode dans cette émission. Toute répétition qui échoue est écrite dans la conclusion. KG exigeait le
succès sur chacune de deux sessions : cette exigence devient « G répliqué » et n'est pas abandonnée.

« **Plage large démontrée** » (G-C seulement) : G démontré pour G-C, et E1, E3 et E4 comptent au sens
de D-k7 (contiguïté, D(r) ≥ 10,67 Kio/s, η_r ≥ 0,25, F ≥ 2 chunks) ; E2 aussi s'il est filmé. Sinon,
la conclusion écrit « plage large non démontrée » et nomme le récepteur et la condition qui manquent.
G démontré par G-A seul ne démontre pas la plage large.

**Prédictions et tolérances** (écrites avant G). Le registre fige la fonction de prédiction ; on
l'applique à l'échelle médiane mesurée de chaque prise. Prédiction binaire par type (admis ou non) :
« tenue » si l'ensemble des types admis est l'ensemble prédit, « dépassée » s'il y a un type de plus,
« démentie » s'il en manque un. D(r) prédit = somme des NET D5 plein temps des types prédits × leur
part × cadence d'états mesurée / 20 ; c'est sa seule variable continue. Les prédictions croisées sont
confrontées à part. Débit de fichier (G-A) : prédit dans la fourchette [NET D5 ; brut efficace]
(vérifiée sur C0 : F-t3 et F-r6).

Échec : une condition manque (« non démontré », condition nommée) ; le mode faible ne reconstruit
qu'avec le type dense ; émetteur relancé ou touché dans une émission ; mode, programme ou fichier
différent du registre. Pour chaque prise : par type, blocs, pertes, ε_D5, borne de Clopper-Pearson,
admission D-k2, NET D5 ; SHA-256 ou « non reconstruit » ; échelle médiane, étendue, vitesse du centre.
Conclusion imposée : « G démontré hors ligne : un appareil (Galaxy S24+), tenu à la main, deux modes
de capture (3840 × 2160 et 1920 × 1080) filmés en séquence, décodage hors ligne sur PC, sur une même
émission ; signal FF1-H : programme périodique de N types (cellule, code) en partage du temps, fixé
avant l'émission, une seule session et une seule étiquette ; sans retour ni changement de
programme », suivie de « répliqué » ou « non répliqué », puis, pour G-C, de « plage dynamique P = …
(NET D5, CALCUL sur décodages mesurés) de 3840 × 2160 de près à … ; D(r_min) = … ; F = … ; écran
3200 × 2000 ; η par récepteur … ; coût au plus fort S = … » ou de « plage large non démontrée : … ».
Pour G-C, la conclusion dit aussi que deux chunks n'exercent la reconstruction par fragments qu'au
minimum. Jamais « deux récepteurs », « simultanés », « temps réel » ni « validation finale »
(réservée à G-2).

### Rév. f : Plage dynamique des autres architectures, même mesure (M11, ajoutée à D6)

**M11 Plage dynamique** : échelle E1 à E6 du registre (E5' compris), captures directes à la main
d'une même émission ; D(r) = somme des NET D5 des couches ou types admis par D-k2 (D1, couche par
couche) ; P, planchers, η et η^menu comme dans D-k7 ; S = 1 − D(E1) / NET*(E1), une seule
définition : NET*(E1) = NET D5 plein temps du meilleur code de 2 px admis à E1 dans la même séance.
Il se lit par le rejeu en coset des états de 2 px de la prise E1 quand le signal en contient (partage
du temps) ; sinon (couches superposées, familles (2) à (7)), sur la paire témoin FF1 à un code
filmée dans la même séance, qui devient alors de priorité 1. Au labo, « reconstruit » se lit par K8
(CALCUL, convention D2.1) ; au produit, par le SHA-256. Les architectures (2) à (7) sont comparées au
partage du temps à D(r_min) égal, par S (lecture de K6) et par leur profil d'η. G-bis mesure M11 sur
la même échelle.

### Rév. g : Hors de cette révision

Inchangés : G-bis (D10), architectures (2) à (7), K5 à K16, annexe A, G-2. D-k1 touche D7, K15, A8 et
A10 (« poses » : prises à la main ; pose défocalisée M4b, pose lointaine M4e) ; D-k5 touche A7 (K3
seul sert la présélection) ; M11 s'ajoute à la frontière de Pareto (D6).

### Rév. h : Points laissés ouverts

Effet de la fenêtre D-k4 sur les pertes (NOT RUN) ; équivalence distance / mode (HYPOTHÈSE, testée par
E5' contre E5) ; front FF1 en 1280 × 720 et au-delà (NOT RUN ; porte d'interprétation GC-E4) ; t95
(A3) ; outils préalables de G (émetteur continu, cadrage en mode cible, taille 640 × 360 dans
`lab-run.sh`, plage AE fixe) ; codes courts pour les grandes cellules ; G-R en séance suivante ;
transitions de groupe de C0 (22,2 et 13,3 min hors rapatriement, `apres_c0_seance.out` § 1)
inexpliquées par les pièces ; conduite de séance éprouvée sur des séances factices seulement ;
η^menu comme plancher (prédiction croisée : publié seulement).

### Rév. i : Corrections après relecture (2026-12-05)

Relecture de la première rédaction (ADR 0013, plan, scripts `apres_c0_*` ; ADR 0012, révision FF1-H).
Chaque constat a été vérifié sur les pièces avant d'être suivi. Constats propres à l'ADR 0012 : table
de sa révision.

| Constat | Gravité | Suite donnée (lieu) |
|---|---|---|
| 1. Deux registres et deux échelles incompatibles ; registre de l'ADR 0013 non émissible (p = 8, 4, 10, rangs explicites ; E6, F, cellules, règles et plages divergents) | bloquant | Vérifié et suivi : registre unique en p = 16, grammaire et disposition de l'ADR 0012, une échelle E1 à E6 (E5' ajouté), une règle, un script ; tableau P-A / P-C de l'ADR 0012 marqué remplacé ; G-B retiré (Rév. d ; `apres_c0_registre`) |
| 2. P gonflable (pas de plancher, ni F minimale, ni efficacité) ; P en NET D5 fixé par le programme ; P_fichier ≤ 12 | bloquant | Vérifié et suivi : D(r) sur types admis ; planchers D_min, η ≥ 0,25, F ≥ 2 chunks, contiguïté ; η et η^menu publiés avec la décomposition ; nature de P écrite ; objection à F4 consignée (D-k7) |
| 3. Décodeur « limité aux types robustes » sans définition unique | important | Vérifié et suivi : `--types exclude-densest`, liste par programme au registre ; prise E3 dimensionnée pour le type le plus robuste seul (Rév. e point 5 ; Rév. d) |
| 4. Réplication de KG disparue sans être nommée ; reprise en nouvelle émission | important | Vérifié et suivi : « G démontré » sur une émission, « G répliqué » sur deux ; reprise en nouvelle émission ⇒ autre mode refilmé ; échec de répétition écrit (Rév. e) |
| 5. Prédictions de 4 et 8 px fondées sur des hypothèses que C0 contredit ; interpolation croisée ; A-m5 exclu | important | Vérifié et suivi : interpolation entre points de même cellule seulement ; hors domaine « HYPOTHÈSE croisée » ; variante prudente publiée ; A-m5 ajouté ; réfutation écrite ; E5' ajouté (Rév. d) |
| 6. Séance B ignorée ; base du type dense (F-r6) la plus basse | important | Vérifié et suivi : F-r1 à F-r4 versées (échelle au centre de la rafale, plus juste que celle du cadrage) ; GMI 4K publiée en plage ; phrase de l'ADR 0012 revue (Rév. d ; ADR 0012 § 6 bis) |
| 7. Clause (c) de C2 sans effet ; seuil choisi après C0 ; un bloc refuse un type rare | important | Vérifié (`apres_c0_regle.out` § 4) et suivi : C3 (Clopper-Pearson ≤ 2 %, ≥ 300 blocs) ; clause des 90 % retirée ; prise E1 de G-C à 17 s ; D(r) conditionné à l'admission (D-k2, D-k7) |
| 8. Durée de séance fondée sur une conduite non mesurée | important | Vérifié (40,8 min de conduite pour 11 prises en C0) et suivi : modèle par la conduite de C0, 3,71 min par prise ; priorité 1 : 34,5 à 40,7 min ; ≤ 2 : 51,5 à 59,1 min ; débits 9,0 à 20,6 Mio/s, 10,3 pour les petites prises (plan R-2 ; `apres_c0_seance`) |
| 9. Parade impossible : E4 de 20 s sans (4,2) | important | Vérifié et suivi : toute prise de E3 et au-delà dimensionnée pour le type le plus robuste seul (58 s pour G-C) ; parade de R-7 réécrite (plan R-2, R-7) |
| 10. « Aucun mode sous 1280 × 720 » faux | important | Vérifié (`probe.json`) et suivi : phrase corrigée ; E5' = 640 × 360 de près ; ligne du lot outil pour `lab-run.sh` (Rév. d ; plan R-1) |
| 11. Coût au plus fort à trois définitions ; témoin coupé en 2e | important | Vérifié et suivi : une définition (rejeu en coset de la même prise E1 ; témoin de contrôle, obligatoire seulement sans état de 2 px pur) (D-k7, M11 ; ADR 0012 § 6 bis) |
| 12. Prédictions sans tolérance ; G possible sur G-A seul sans écrire l'échec de la plage large | important | Vérifié et suivi : prédiction binaire par type à l'échelle médiane mesurée ; « plage large démontrée » sur E1, E3, E4 au moins, sinon écrite non démontrée (Rév. e) |
| 13. Risque de sur-ajustement entre le code et le gel | mineur | Suivi : aucune capture de FF1-H avant le gel ; modification datée, motivée, fondée sur la SIMULATION ou des pièces versées (D-k3) |
| 14. G-C en un seul chunk | mineur | Suivi : G-C à deux chunks, dit dans la conclusion ; critère (e) jugé par G-A ; G-R en séance suivante (Rév. d, Rév. e) |
| 15. `net_type` : R / GMI non appliqué aux 2 px | mineur | Vérifié et suivi : R ≤ 0,80 × I appliqué à toutes les cellules (script réécrit) |
| 16. Rapport de la séance B : « posé sur son support » | mineur | Vérifié (l. 80) et suivi : note dans D-k1, renvoi à `STATUS.md` ; rapport non réécrit |
| 17. `types.csv` ne permet pas l'admission D-k2 | mineur | Suivi : admission par `ff1-run` (colonne `type`) et `geometrie/` ; `types.csv` gagne trois colonnes « 4 marqueurs » (ADR 0012 § 4.6 ; plan R-4) |
| 18. Scripts non rejouables sous la console Windows | mineur | Vérifié et suivi : `sys.stdout.reconfigure(encoding="utf-8", newline="\n")` dans les quatre scripts ; usage `python -I <script> > <script>.out` |
| 19. Conclusion muette sur le partage du temps | mineur | Suivi : phrase ajoutée (Rév. e) |
| 20. Registre non émissible face à l'ADR 0012 (p, rangs, E6, M, F, types robustes) | bloquant | Vérifié et suivi avec 1 : option 1 (programmes réécrits en p = 16) ; M = 32 seul remède ; E6 = 640 × 360 à double distance (Rév. d) |

### Rév. j : Décisions datées du 2026-12-06, avant le gel du registre de G (note ajoutée)

Cinq choix que les textes ci-dessus laissaient ouverts, relevés par la relecture « registre » du lot
G0, ont été tranchés par des décisions prises le 2026-12-06 par délégation du propriétaire, avant le gel
du registre et avant toute capture de FF1-H : modifications datées et motivées au sens de D-k3 (b), fondées sur la SIMULATION et sur des
pièces versées (essai croisé republié, `docs/reports/data/ff1_A5/`). Les révisions b à i ne sont pas
réécrites ; là où elles divergent de cette note, la note fait foi. Texte complet, options écartées et
raisons : `registre_G.json → decisions` ; plan : `ARCHITECTURES_plan.md` R-9.

- **D1 : GMI de la clause (a) de D-k2 : celle de la chaîne du verdict.** R / GMI ≤ 0,80 se juge avec
  la GMI du récepteur du produit AVEC son égaliseur à voisinage (celui de `vorqalux fast-decode
  --neighbor-eq`), mesurée par `ff1-labreplay ff1-run --capture … --file … --txlog … --out …
  --neighbor-eq` (option ajoutée à `ff1-run`, type par type d'une capture mêlée), et non par `ff1-edge`.
  La GMI sans égaliseur est publiée à côté, pour information. Sans GMI avec égaliseur, le type est
  « non jugeable (a) » et compte 0. *Raison* : la clause mesure la marge du code face au canal vu par
  le décodeur ; juger avec une autre chaîne que celle du verdict serait incohérent. Précise D-k2 (a)
  (« GMI du type lue par le rejeu en coset ») ; cohérent avec la configuration de décodage du verdict
  (Rév. d) et avec la prédiction (configuration égaliseur aux 2 px).
- **D2 : Définition opérationnelle de la clause (c) : celle du produit.** Les « états vus en entier
  sur 4 marqueurs » se lisent dans les colonnes « 4 marqueurs » de `types.csv` telles que le produit les
  calcule (état décodé dont toutes les observations viennent d'images à 4 marqueurs : critère par image,
  sans condition sur les cellules observées ; ADR 0012, précisions du lot A5, § 4.6). ÉCART au texte de
  D-k2 (« vus en entier »), consigné ici comme décision datée. *Raison* : outil existant et figé ;
  lecture plus SÉVÈRE pour l'admission (les blocs perdus des états vus en partie comptent). Remplace,
  pour la clause (c), le recours aux scripts de `geometrie/` (plan R-4).
- **D3 : Contiguïté de D-k7 par rang ; E5' et E5 de même rang.** E5' (640 × 360 de près) et E5
  (1280 × 720 à double distance) ont la même échelle (0,158) : rang 5 (E1 1, E2 2, E3 3, E4 4, E6 6),
  chacun jugé contre la contiguïté de E1 à E4 seulement ; un récepteur d'un rang plus faible exige
  toujours que tous les récepteurs filmés des rangs plus forts comptent (D-k7 (ii) inchangé). Le bilan
  publie DEUX lectures de P en types admis : la **lecture retenue** (un récepteur du rang compte s'il
  remplit lui-même D-k7) et la **lecture stricte** (le rang ne compte que si TOUS ses récepteurs filmés
  comptent) ; aucune n'est cachée. À rang égal (E5' et E5), r_min est le récepteur de plus grand D(r)
  (lecture prudente : elle ne gonfle jamais P), l'autre récepteur étant publié à côté (précision
  d'application de D3 retenue le 2026-12-06, avant le gel et avant toute capture, par délégation du
  propriétaire ; voir la fin de cette note). Décision prise le 2026-12-06
  après la SIMULATION au flou 0,4, où E5' refuse c8:0 et E5 l'admet ; l'ordre entre deux récepteurs de
  même échelle n'était écrit nulle part et deux pièces de la chaîne le tranchaient en sens contraire.
  (Précision de pièces : E5 n'a pas été filmé dans l'essai croisé ; « E5 l'admet » vient du scénario de
  TEST de la relecture, résumés fabriqués sur la SIMULATION d'E5' ; E5 en SIMULATION : NOT RUN.)
  *Conséquence chiffrée* (prédiction à 0,95, CALCUL) : inchangée, P = 67,0 dans les deux lectures,
  r_min = E5 (E5' compte aussi, même D) ; sur le scénario de TEST de la relecture (résumés fabriqués,
  E5' refuse c8:0, E5 l'admet ; `lab/tools/test_seance.py`, T19), lecture retenue 67,3 (r_min E5),
  lecture stricte 7,2 (r_min E4).
- **D4 : GC-E1 à 19 s** (572 images, 4,42 Gio ; 17 s dans D-k6 et la Rév. d) : 300 blocs de c8:0
  attendus avec 18,75 % de marge (356,25, CALCUL) au lieu de 6,25 % (318,75). La durée de la fonction
  figée (`apres_c0_registre.out` § 6, 17 s) n'est pas réécrite ; le registre porte la durée révisée et la
  règle de la fonction à côté. *Conséquence chiffrée* (plan R-9) : groupe 1 5,91 Gio ; place exigée
  17,44 / 21,37 / 41,65 Gio (priorité 1 / ≤ 2 / tout) ; présence 34,9 à 41,3 min (priorité 1), 51,9 à
  59,7 (≤ 2), 107,4 à 123,4 (tout).
- **D5 : E5' gardé, prédiction gardée.** Signal et capture inchangés ; le registre garde la prédiction
  de sa règle pour E5' (c8:0 admis, HYPOTHÈSE croisée) et écrit à côté que la SIMULATION au flou 0,4 la
  contredit (c8:0 refusé, 60 / 1 089 blocs perdus sur 4 marqueurs, borne 0,0679 ; admis au flou 0) ; la
  séance tranchera ; un refus sera publié comme prédiction démentie. E5' n'est pas exigé pour « plage
  large démontrée » (Rév. e : E1, E3, E4, et E2 s'il est filmé). Options écartées : capture d'E5' à
  60 i/s (écart à la plage AE (30, 30), place insuffisante), tenue 8 pour G-C, ajout de c6:0 (NOT RUN).

Aucune autre règle n'est relâchée : seuils de D-k2 (0,80 ; 10 % ; Clopper-Pearson ≤ 2 % sur au moins
300 blocs), planchers et contiguïté de D-k7, critère de la Rév. e et règle de prédiction sont inchangés.

*Précisions d'application (relecture adverse du lot G0-bis, même jour, avant le gel).* D1 : la GMI
de la clause (a) n'est recevable que si le rejeu `ff1-run --neighbor-eq` est attesté identique à la
chaîne du verdict (`verdict.json` : code 0 ou 6, 0 état en désaccord, comparaison `--fast-decode` au
rapport du verdict identique) ; sinon la prise est « non jugeable (a) » ; elle se lit sur les seules
cellules codées (`gmi_cellules_codees_bits`, bourrage exclu). D3 : un récepteur filmé sans prise
valide compte comme filmé ne comptant pas (D-k7 (ii)) ; sans E1 valide, P est non calculable ;
r_min n'est jamais E1 ; la conclusion écrit les deux lectures de P, même égales, avec la phrase de
D3. La règle d'égalité de rang, « à rang égal (E5' et E5), r_min est le récepteur de plus grand D(r)
(lecture prudente : elle ne gonfle jamais P), l'autre récepteur étant publié à côté », n'était pas dans
le texte de la décision D3 : c'est une précision d'application de D3 retenue le 2026-12-06, avant le gel et avant
toute capture, par délégation du propriétaire. Aucun seuil ne change.
