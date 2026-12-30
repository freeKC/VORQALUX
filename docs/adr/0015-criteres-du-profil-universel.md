# ADR 0015 : Critères du profil universel obligatoire, gelés avant toute mesure

Date : 2026-12-06. Statut : accepté. **Critères écrits le 2026-12-06 par délégation du
propriétaire, révisables par lui** (consigne du propriétaire du 2026-12-06, 14 h 20 : « en fait pas
besoin de mes validations, tu fais juste attention, et tu poursuis en autonomie ») ; **arbitrage du
propriétaire intégré le même jour, avant le commit de gel** (texte du propriétaire du 2026-12-06,
`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`, cité « arbitrage § n »). Les sept seuils
et conditions laissés **OUVERTS** à la rédaction (OU-1 à OU-7), qui dépendaient d'un choix de
produit que seul le propriétaire peut faire, ont été tranchés ou requalifiés par lui (arbitrage
§ 1 à § 7) ; le § U8 dit, pour chacun, ce qui devient EXIGENCE FERME, ce qui est OBJECTIF
EXPÉRIMENTAL et ce qui reste DÉCISION APRÈS MESURES (arbitrage § 9), et ce qui reste ouvert. Le
fichier n'étant pas encore committé, l'arbitrage est intégré dans le texte même, sans révision
ajoutée en fin de fichier (lecture précisée par délégation, révisable par le propriétaire : le
« texte d'origine » que le § U9, point 2, interdit de réécrire est le texte de référence du § U9,
point 1, celui du commit qui ajoute ce fichier ; avant ce commit, il n'existe pas encore).
**Complément du propriétaire reçu le même jour vers 20 h 10, avant le gel** (même fichier, dernière
section, cité « complément du 2026-12-06 ») : il valide l'ensemble avec deux corrections, portées de
la même façon dans le texte (émetteur minimal défini par sa surface physique effective d'émission et
ses caractéristiques optiques, § U3 ; second récepteur sans obligation d'être plus lent que le
Galaxy S24+, § U6 et OU-7), confirme deux lectures faites par délégation (rangement de 1 Mio/s,
OU-3 ; consignes de travail, § U8 ; lectures identifiées par la note de contexte qui suit le
complément) et admet l'abandon justifié d'une piste démontrée inefficace
(§ U8). Tranche
DEC-04 (`docs/product/INDUSTRIALIZATION_ROADMAP.md` § 9, option (a)), IP3
(`docs/product/INTEROPERABILITY_PLAN.md` § 9) et D9 de l'audit du protocole du lot I0
(work/i0/audit_protocole.md (hors dépôt) § 6.3 et § 11). Lot I1-0 (lignes IND-I1-00 et REC-PU-01
de `docs/backlog.csv`). La validation par le propriétaire qu'exigent DEC-04 (décideur :
« propriétaire, sur proposition de l'équipe ») et la ligne REC-PU-01 (« Critères validés par le
propriétaire ») avait été donnée **par délégation**, au titre de la même consigne. La définition
préalable des critères (DEC-04, option (a) : critères écrits et gelés avant les mesures) est
**décidée par délégation le 2026-12-06, validée par le propriétaire le même jour (arbitrage,
préambule)**. Lecture retenue (précisé par délégation, révisable par le propriétaire) : cette
validation porte sur la décision de définir les critères avant les mesures ; elle ne fait pas des
seuils techniques choisis par délégation (R_calc ≥ 1,25 et fil unique de CU-4, rapport 0,90 de
CU-3, assouplissement du § U9 point 3, sort d'une série du § U7) des décisions du propriétaire :
ils restent marqués « décidé par délégation, révisable par lui ».

**Dépendance de commit.** La « Rév. j » de l'ADR 0013 (décisions D1 à D5) et le paragraphe « Essai
croisé republié » de l'ADR 0012 appartiennent au lot G0-bis, en cours à la date de rédaction et non
encore committé. Cet ADR se committe après ce lot ou dans le même commit ; les numéros de ligne cités
(ADR 0012 l. 431, l. 1350-1352, l. 1618-1636) se revérifient au commit.

**Rien n'est mesuré ici, rien n'est implémenté.** Aucun code, aucun format, aucun registre, aucun
identifiant n'est modifié. Les chiffres cités sont recopiés de leurs sources avec leur étiquette ;
les seuls nombres nouveaux sont des CALCULS (arithmétique écrite à côté).

**Lecture rapide.** Le profil universel est ce que tout récepteur qui se dit compatible doit savoir
recevoir, et ce que tout flux conforme doit contenir. **Aucun candidat n'est démontré aujourd'hui** :
P0 est le seul profil reçu en temps réel sur un appareil, à 11,3 Kio/s, sur un seul téléphone, et ne
peut pas cohabiter avec les types rapides dans un même flux ; les types FF1-H à grosses cellules
n'ont que des mesures du laboratoire et des SIMULATIONS ; webcam, navigateur, téléphone d'entrée de
gamme et second récepteur physique : NOT RUN. Cet ADR gèle, avant toute mesure, douze critères
mesurables (CU-1 à CU-12) et une condition préalable non mesurable (CU-13, propriété
intellectuelle), les classes de récepteurs et d'émetteurs qui les jugent, les conditions matérielles
minimales (au moins deux récepteurs physiques différents), les causes de disqualification et la
règle de gel. Les règles statistiques de l'ADR 0013 (D-k2 admission, D-k6 durée de rafale, D-k7
plage dynamique) sont reprises par renvoi, sans recopie, **dans leur texte figé au commit qui ajoute
cet ADR** (§ U9, point 1). L'arbitrage du propriétaire (§ U8) fixe le bas d'échelle visé (capture
effective de 640 × 360 à 15 i/s, objectif expérimental), l'émetteur minimal (1280 × 720 pixels
physiques à 60 Hz, défini par sa surface physique effective d'émission et ses caractéristiques
optiques, complément du 2026-12-06), le premier objectif de débit de produit (1 Mio/s utile soutenu sur un couple écran-caméra
grand public performant, dans une véritable réception temps réel), l'absence de
partage figé entre voies robustes et rapides avant les résultats physiques, le confort visuel comme
exigence de produit, le statut provisoire de RaptorQ et le profil du second récepteur ; il ne
désigne aucun candidat et ne change pas le constat ci-dessus.

Étiquettes : **MESURE** (physique), **REJEU** (recalcul hors ligne sur une capture réelle),
**REJEU NON VALIDÉ** (capture réduite par logiciel), **SIMULATION**, **CALCUL**, **TEST**,
**HYPOTHÈSE**, **NOT RUN**. Kio/s = 1 024 octets par seconde.

Sources : `docs/DIRECTIVE_2026-12-06_produit.md` (DIR-P) § 2, § 7, § 17, § 18, § 24, § 26 ;
`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md` (arbitrage) préambule, § 1 à § 9, et son
complément (complément du 2026-12-06) ;
`docs/DIRECTIVE_2026-12-05.md` point G ; ADR 0017 (principe général de normalisation, même lot) ;
ADR 0012 (D10, révision FF1-H, précisions du lot A5) ; ADR 0013 (D1, D2, D10, révision après C0 :
D-k1 à D-k7, Rév. d, Rév. e, Rév. j) ; `docs/product/INTEROPERABILITY_PLAN.md` (niveaux N1 à N8,
§ 7) ;
`docs/product/INDUSTRIALIZATION_ROADMAP.md` (DEC-04, DEC-09, DEC-29, DEC-48) ; rapports cités ligne
par ligne ci-dessous. Les numéros de ligne des ADR 0012 et 0013 sont ceux de la rédaction ; ces deux
fichiers évoluent : les renvois par nom de section font foi, **dans le texte de ces fichiers au commit
qui ajoute cet ADR**, et non dans une version postérieure (§ U9, point 1).

## Contexte

### Ce que demandent les textes

- DIR-P § 7 : « Définis un profil universel obligatoire permettant l'interopérabilité entre toutes
  les implémentations qui revendiquent sa prise en charge. » ; « Ne confonds pas les profils
  expérimentaux actuels avec un standard définitivement stabilisé. »
- DIR-P § 2 : « Un même flux universel exploitable par plusieurs récepteurs hétérogènes » ; « La
  compatibilité universelle ne doit jamais être sacrifiée uniquement pour obtenir un record de
  débit. » ; aucun canal de retour, aucun appairage, aucun acquittement, aucun serveur ; réception à
  tout instant ; interruption et reprise ; plusieurs gigaoctets.
- DIR-P § 26 : « Les récepteurs faibles et performants peuvent exploiter le même flux universel » ;
  « Prévois des tests avec plusieurs récepteurs physiques lorsque le matériel est disponible » ;
  NOT RUN explicite.
- DIR-P § 24 : catégories de débit à ne jamais mélanger.
- DEC-04 : critères « écrits et gelés **avant** les mesures webcam, navigateur et téléphone d'entrée
  de gamme » ; « la recherche peut les amender avant toute mesure, jamais après ». Le § U9, point 3,
  **assouplit** cette recommandation : après une mesure, aucune modification en place, mais une
  révision publiée reste possible pour des motifs limités (erreur de définition, fait matériel
  nouveau, fermeture d'un OU), qui laisse visibles les verdicts antérieurs. Assouplissement décidé le
  2026-12-06 par délégation du propriétaire, révisable par lui ; raison : un critère gelé qui se
  révèle mal défini ou inapplicable au matériel réel ne doit pas bloquer à jamais la qualification,
  pourvu que le changement soit public et ne vise pas un résultat. La ligne DEC-04 de
  `INDUSTRIALIZATION_ROADMAP.md` sera alignée quand DEC-04 y sera marquée tranchée.
- Arbitrage du propriétaire (2026-12-06) : il valide la définition préalable des critères
  expérimentaux (préambule), arbitre OU-1 à OU-7 (§ 1 à § 7, repris au § U8), demande de distinguer
  « les exigences fermes des objectifs expérimentaux et des décisions qui restent à prendre après
  mesures » et de conserver « la traçabilité des hypothèses et des résultats négatifs » (§ 9). Son
  § 8 (« Ne confonds pas le protocole public avec un profil optique particulier ») est développé par
  l'ADR 0017, auquel le présent ADR renvoie (§ U0).

### Ce que le dépôt dit déjà, et ce qu'il faut lire autrement

- ADR 0012 D10 (l. 431) : « P0 reste le profil universel ». Au sens de DIR-P § 7, aucun profil
  universel n'est désigné ; cette phrase se lit « P0 reste la référence fonctionnelle ». L'ADR 0012
  n'est pas réécrit (un autre lot le modifie) ; la présente lecture fait foi pour la suite.
- DEC-48 (proposition) : P0 serait le « profil de référence expérimental » activé par défaut dans
  chaque version, parce que c'est le seul profil reçu en temps réel. Profil par défaut et profil
  universel sont deux notions distinctes : la première est un réglage d'une version, la seconde une
  obligation de la spécification.
- **Décision V1, reprise telle quelle** (audit du protocole, § 4.3, tableau V1 à V6 ; écrite dans
  l'ADR 0014 du même lot, § 1) : l'octet 0xF1 et tous les identifiants de FF1 et FF1-H sont gelés comme
  « profil expérimental historique » ; le futur profil public ne réutilisera jamais 0xF1 ; les
  binaires de la séance G ne changent pas. Gel des identifiants historiques décidé par délégation
  le 2026-12-06, validé par le propriétaire le même jour (arbitrage, préambule ; § 8 : « Les
  identifiants des profils historiques restent gelés. »).

### Candidats connus et niveau de preuve au 2026-12-06

| Candidat | Meilleure preuve disponible | Étiquette | Source | Ce qui manque |
|---|---|---|---|---|
| **P0** (trame propre, 18 tuiles, Haar 4 voies, RS(96, 60)), expérimental historique | Fichier de 1 Mio reconstruit en temps réel sur le téléphone (PASS, débit compris entre 11,6 et 15,1 Kio/s, durée non mesurée) ; 4 Mio avec arrêt forcé et reprise : 4 096 Kio en 363 s, **11,3 Kio/s** ; un Galaxy S24+ tenu à la main, HDR actif, écran 3200 × 2000 | MESURE (une exécution chacun) | `research/reports/M3_physique_essai1.md` l. 1-40 ; `research/reports/M3_physique_essai2.md` l. 35 et l. 91-92 | Tout autre récepteur ; **cohabitation avec les types rapides impossible en l'état** : trame différente de FF1, mêmes marqueurs 0 à 3, aucun en-tête commun (audit du protocole § 3 et § 6.3) |
| P0, plafond | B seul : ≤ 5,23 Kio/s pour 4 Mio sans perte | CALCUL | `research/reports/MULTIRECEPTEURS_preuves.md` l. 439 | sans objet |
| **Type binaire à cellule de 8 px, code 0** (`c8:0`, type robuste du programme G-C de FF1-H) | (1) Trame du LABORATOIRE, même géométrie que FF1, M = 20, 1280 × 720 : 198 / 198 blocs RS dur vérifiés, 90,4 Kio/s utiles (A-d6) ; 589 / 627 (A-m6, états captés proprement 0,632). (2) Essai croisé FF1-H, caméra synthétique à 0,158 (E5'), `c8:0` seul : fichier de G-C en 41,2 s au flou 0 (12,4 Kio/s) et 44,1 s au flou 0,4 (11,6 Kio/s), mais **refusé par D-k2 au flou 0,4** (60 / 1 089 blocs perdus sur 4 marqueurs, borne de Clopper-Pearson 0,0679 > 2 %) | (1) MESURE du labo, prise à la main, décodage hors ligne, front du labo et non FF1. (2) SIMULATION, caméra « trop clémente » | (1) `research/reports/data/c0_calage/labo/information_directe.csv` l. 109 et 236. (2) ADR 0012, précisions du lot A5, « Essai croisé republié » (l. 1618-1636) | Toute capture FF1-H (séance G NOT RUN) ; temps réel FF1-H sur l'appareil NOT RUN ; **aucun bloc sur un écran de 1920 × 1080 à M = 20** (CALCUL, ADR 0012 § 6 bis, l. 1350-1352), donc aucun non plus sur l'émetteur minimal de 1280 × 720 (§ U7, point 6) |
| Types à cellule de 4 px (`c4:0` à `c4:3`) | Cellules de 4 px lues jusqu'en 1920 × 1080 au labo ; en 1280 × 720 : information 0,888 bit par symbole, **0 bloc RS dur** sur 810 (A-d6), 12 / 2 565 (A-m6) | MESURE du labo | ADR 0013 Rév. a ; `information_directe.csv` l. 108 et 235 | Toute capture FF1-H ; prédictions en E4 et au-delà « HYPOTHÈSE croisée » (ADR 0013 Rév. d) |
| Types à cellule de 6 ou 12 px | Aucun point mesuré propre ; prédictions par interpolation entre points du labo | HYPOTHÈSE croisée | ADR 0013 Rév. d (« 6 et 12 px, sans point propre ») ; Rév. j D5 (`c6:0` NOT RUN) | Tout |
| Type robuste à code simple, sans matrice à construire | Aucune construction | NOT RUN | DEC-29 (b) ; audit du protocole § 6.3, remarque finale | Tout |
| Couche robuste d'une architecture à couches (ADR 0013, familles (2) à (7)) | Aucune émise par le produit ; G-bis : NOT RUN ; Haar sans avantage mesuré au labo (10 couples sur 12 contre lui) | MESURE du labo (Haar) ; NOT RUN (le reste) | ADR 0013 Rév. a, D10 | Tout |
| *Non candidats* : types denses de 2 px (`c2:0` à `c2:3`) | 1280 × 720 : information 0,203 bit par symbole, 0 bloc RS (A-d6) ; ce sont les types rapides | MESURE du labo | `information_directe.csv` l. 220 et 233 | sans objet |

**Conclusion : aucun candidat n'est démontré.** Aucun n'a été essayé sur un récepteur autre que le
Galaxy S24+ ; aucun type à grosses cellules n'a été filmé sous sa forme FF1-H ; le seul profil reçu
en temps réel (P0) ne peut pas être émis dans le même flux que les types rapides. À 11,3 Kio/s, un
fichier de 1 Gio demande environ 25,8 h (CALCUL : 1 048 576 / 11,3 / 3 600).

### Ce que la séance G apportera, et ce qu'elle n'apportera pas

La séance G (ADR 0013, Rév. d et Rév. e) filme, sur un seul téléphone tenu à la main, des modes de
capture en séquence, décodés hors ligne. Elle peut fournir les premières admissions D-k2 de `c8:0` et
de `c4:3` sous leur forme FF1-H, aux échelles E3 à E5 : c'est une **information préalable** au choix
du profil universel. Elle ne peut satisfaire ni CU-1 ni CU-3 (temps réel sur l'appareil), ni U6
(deux récepteurs physiques différents) : par construction, elle ne qualifie aucun candidat.

## Décision

### U0. Objet et portée

Cet ADR fixe la **règle du jeu** du choix du profil universel ; il ne choisit pas de profil. Il
s'applique à tout candidat, sous quelque forme qu'il soit proposé (type d'un programme FF1-H, couche
d'une architecture de l'ADR 0013, profil nouveau). La désignation sera l'objet d'un ADR séparé
(§ U9, point 7).

**Renvoi à l'ADR 0017.** L'ADR 0017 (`docs/adr/0017-principe-general-de-normalisation.md`, même lot)
fait foi pour les huit domaines de normalisation DN-1 à DN-8, pour le mécanisme d'identification
des familles de codes, pour les descripteurs des classes de capacités d'émission et de réception et
pour les cinq paliers de qualification produit QP-1 à QP-5 ; le présent ADR ne les définit pas. Il
fixe les critères qu'un candidat doit tenir pour être désigné profil universel ; ce que chaque
palier QP exige, et la place de ces critères dans les paliers, se lisent dans l'ADR 0017. Les
classes RU et EU du § U3 sont des familles d'appareils qui jugent les critères ; chacune se décrit
par les descripteurs de l'ADR 0017. Les paliers QP ne se confondent ni avec les niveaux
d'interopérabilité N1 à N8 de `docs/product/INTEROPERABILITY_PLAN.md`, que les critères lisent
(N1, N2, N5, N6, N7, N8), ni avec les couches 0 à 4 des crates de
`docs/product/SDK_ARCHITECTURE.md`.

### U1. Définition du profil universel

1. **Obligation du récepteur.** Toute implémentation qui revendique la compatibilité avec la
   spécification publique sait recevoir le profil universel : depuis n'importe quel flux conforme,
   y compris un flux qui porte aussi des types qu'elle ne connaît pas, elle reconstruit le fichier
   exact (SHA-256 du manifeste) **à l'aide du seul type universel**, sans aide de l'émetteur.
   EXIGENCE FERME, tranchée par le propriétaire le 2026-12-06 (arbitrage § 1) : un récepteur faible
   peut reconstruire intégralement le même contenu qu'un récepteur performant, même si cela prend
   beaucoup plus de temps ; aucune partie indispensable du fichier n'est exclusivement accessible
   aux récepteurs haut de gamme.
2. **Obligation de l'émetteur.** Tout flux public conforme contient le type universel, en
   permanence, à une part fixée avant l'émission ; les types rapides s'y ajoutent, ils ne le
   remplacent jamais (DIR-P § 2 : « un même flux universel »). Le flux universel reste identique
   pour tous les récepteurs présents, sans aucune négociation avec eux (EXIGENCE FERME, tranchée
   par le propriétaire le 2026-12-06, arbitrage § 4). La part de chaque émission est fixée avant
   elle, mais aucun pourcentage définitif n'est figé dans le protocole avant l'analyse des
   résultats physiques (arbitrage § 4 ; § U8, OU-4).
3. **Contenu normatif.** Le profil universel comprend tout ce qu'un tiers doit écrire pour le
   recevoir : géométrie, marqueurs, en-tête à l'écran, cellule, modulation, code correcteur,
   brouillage, pilotes, unité de transport, manifeste, fontaine, reconstruction et vérification. Les
   algorithmes de réception (amorçage, égaliseurs, décodeurs) restent non normatifs (frontière
   normatif / non normatif de l'ADR 0014 § 3, DEC-03) ; seuls leurs résultats sont exigés. La
   famille de reconstruction (fontaine et codes) y est identifiée explicitement, par le mécanisme
   de l'ADR 0017 ; aucune famille n'est présumée, RaptorQ compris (arbitrage § 6 ; CU-13).
4. **Identifiants.** Le profil universel a ses propres identifiants publics ; il ne réutilise jamais
   0xF1 ni aucun identifiant expérimental (V1). Un candidat issu d'un type FF1-H est re-spécifié sous
   ces identifiants. Les mesures faites sur sa forme expérimentale restent des preuves recevables
   seulement si la forme re-spécifiée est identique à l'en-tête près (géométrie, cellule, code,
   pilotes, brouillage et charge inchangés), ce que des vecteurs doivent montrer ; sinon elles sont à
   refaire.
5. **Ce qu'il n'est pas.** Ni un profil rapide, ni le profil par défaut d'une version (DEC-48), ni
   un profil expérimental (P0, P1, FF1, FF1-H restent expérimentaux historiques), ni le protocole
   public lui-même : il doit constituer « un contrat d'interopérabilité précis », et le protocole
   doit survivre « aux changements de modulation, aux évolutions des codes de reconstruction et aux
   nouvelles générations matérielles » (arbitrage § 8 ; domaines DN de l'ADR 0017). Il ne doit
   pas empêcher inutilement l'introduction ultérieure de profils plus efficaces (arbitrage § 4).

### U2. Statut des candidats

Le tableau du contexte fait foi à la date de cet ADR. Il est tenu à jour par des révisions datées
(§ U9), jamais par réécriture. Un candidat n'y entre qu'avec sa définition écrite (assez précise
pour être émise) et sa meilleure preuve étiquetée. Toute preuve de catégorie SIMULATION, REJEU NON
VALIDÉ, CALCUL ou HYPOTHÈSE y reste « en information » ; elle ne tient lieu d'aucun critère qui
exige une réception physique. Répartition exacte (§ U4) :

- **jugés sur réception physique** : CU-1, CU-3, CU-6 et CU-8 (MESURE) ; CU-2 et CU-5, qui sont un
  CALCUL conditionné à des décodages et des admissions mesurés sur ces réceptions (D-k7,
  « Nature ») : ce CALCUL n'est recevable que s'il part de réceptions physiques de la série ;
- **jugé sur l'appareil sans réception** : CU-4 (TEST de coût, rejeu en boucle d'un enregistrement) ;
- **jugés sans optique** : CU-9 (SIMULATION logique), CU-10 et CU-11 (TEST), CU-12 (a) (CALCUL sur
  les images émises) ;
- **mesure photométrique sur l'écran physique** : CU-12 (b) (MESURE), méthode à venir (arbitrage
  § 5), NOT RUN ;
- **en information seulement** : CU-7 (b) (REJEU NON VALIDÉ) ;
- **hors mesure** : CU-13 (condition juridique préalable).

### U3. Classes de récepteurs et d'émetteurs qui jugent

**Récepteurs.**

| Classe | Définition | État |
|---|---|---|
| RU-REF | Galaxy S24+, application Android, modes 3840 × 2160 à 640 × 360 | seul récepteur physique disponible |
| RU-W | Webcam USB 720p à 30 i/s (MJPEG possible, exposition automatique), sur PC ; d'ancienne génération pour le second récepteur (préférence du propriétaire, arbitrage § 7) | NOT RUN : ni webcam, ni récepteur PC (réception sur ordinateur par webcam : étude à venir, arbitrage § 7) |
| RU-N | Navigateur, `getUserMedia` sans réglage manuel, sur téléphone et sur PC | NOT RUN : aucun récepteur Web (DEC-45g) |
| RU-T | Téléphone d'entrée de gamme, capture 1080p à 30 i/s | NOT RUN : pas de matériel |
| RU-A | Téléphone Android ancien, application Android (préférence du propriétaire pour le second récepteur, au même rang que RU-W, arbitrage § 7) | NOT RUN : pas de matériel |
| RU-I | iPhone (cible importante après le second récepteur, arbitrage § 7) | NOT RUN : aucun récepteur iOS, pas de matériel |
| RU-X | Lunettes ou casque (source souvent compressée, DIR-P § 17 ; lunettes connectées : cible importante après le second récepteur, arbitrage § 7) | NOT RUN : pas de matériel |

L'échelle de capture se lit en pixels de mode par pixel d'écran (s), sur l'échelle E1 à E6 du
registre de G (ADR 0013 Rév. d : E1 0,950 ; E3 0,475 ; E4 0,317 ; E5 0,158 ; E6 0,079), pour que
les résultats de G et ceux de la qualification se lisent sur un même axe.

**Caractérisation d'un récepteur.** La résolution nominale ne suffit pas à caractériser un
récepteur : chaque réception jugée documente aussi la surface effective capturée, la résolution
optique réelle, le bruit, la cadence utile, la compression, le mouvement et les capacités de calcul
(EXIGENCE FERME, tranchée par le propriétaire le 2026-12-06, arbitrage § 1). Ces grandeurs sont les
descripteurs des classes de capacités de réception de l'ADR 0017, qui les définit ; elles entrent
dans la fiche de chaque prise (§ U4, règles communes).

**Bas d'échelle visé.** Capture effective de 640 × 360 à 15 i/s : OBJECTIF EXPÉRIMENTAL, tranché
par le propriétaire le 2026-12-06 (arbitrage § 1 : « cible expérimentale de bas d'échelle »). C'est
un point de capacité, non une famille d'appareils : un mode réduit de téléphone, une webcam ou un
navigateur peuvent s'y trouver. Sur l'axe s, sous l'HYPOTHÈSE d'un écran qui remplit l'image dans
sa plus grande dimension utile : avec la surface de 1280 × 720 pixels physiques de l'émetteur
minimal (écran natif ou fenêtre), s = 0,5 (CALCUL :
640 / 1280 = 360 / 720 = 0,5), juste au-dessus de E3 (0,475) ; avec EU-REF (3200 × 2000),
s = 0,18 (CALCUL : min(640 / 3200 ; 360 / 2000) = min(0,20 ; 0,18)), entre E5 et E4. La séance G
prévoit des prises en 640 × 360 à 30 i/s (E5' et E6, ADR 0013 Rév. d ; lignes GC-E5p et GC-E6 du
registre de `research/reports/ARCHITECTURES_plan.md` ; NOT RUN), aucune à 15 i/s : aucune MESURE
n'existe au bas d'échelle visé. À la cible indicative de ce mode (10 Kio/s, § U3 bis), un fichier
de 1 Gio demanderait environ 29,1 h (CALCUL : 1 048 576 / 10 / 3 600).

**Décidé** : l'ensemble des classes obligatoires contient au moins une classe autre que RU-REF, et
chaque classe obligatoire est jugée à une échelle s déclarée avant la mesure. Les classes
obligatoires et leur échelle se fixent en référence au bas d'échelle visé ; une révision qui
retiendrait un bas plus haut le dit, avec sa raison et les mesures qui la motivent (précisé par
délégation, révisable par le propriétaire). **Reste ouvert** : quelles classes, à quelle échelle s,
et si le plancher D_min de CU-2 s'applique à la classe du bas d'échelle (§ U8, OU-1 reste).

**Émetteurs.**

| Classe | Définition | État |
|---|---|---|
| EU-REF | Windows, rendu wgpu DX12, écran 3200 × 2000 (actuel) | existe |
| EU-N | Navigateur (canvas, `requestAnimationFrame`, cadence non garantie) | NOT RUN : aucun émetteur Web |
| EU-T | Écran de téléphone, en portrait et en paysage | NOT RUN : aucun émetteur Android |
| EU-V | Vidéoprojecteur | NOT RUN : aucun essai |

**Émetteur minimal** : 1280 × 720 à 60 Hz, tranché par le propriétaire le 2026-12-06 (arbitrage
§ 2 : « La cible minimale du produit est un écran 1280 × 720 à 60 Hz. ») et corrigé par lui avant
le gel (complément du 2026-12-06 : « L'émetteur minimal doit être défini par sa surface physique
effective d'émission et ses caractéristiques optiques, pas uniquement par la résolution native de
l'écran. Une fenêtre de 1280 × 720 pixels physiques sur un écran plus grand doit être admissible.
Les différentes configurations seront qualifiées séparément. »). Lecture retenue (précisé par
délégation, révisable par le propriétaire) : « cible minimale du produit », opposée à la
« compatibilité expérimentale » en dessous, se lit comme une EXIGENCE FERME du produit.

L'émetteur minimal est défini par sa **surface physique effective d'émission** et ses
**caractéristiques optiques** (complément du 2026-12-06) : une surface d'émission de 1280 × 720
pixels physiques, avec une cadence réellement exploitable de 60 Hz, décrite par les descripteurs
de l'ADR 0017 (§ 4.1), dont ceux de la surface physique et de son optique (dimensions physiques de
la surface émettrice, pas de pixel, luminance, comportement optique de l'afficheur ; liste
précisée par délégation, révisable par le propriétaire). La définition native de l'écran qui porte
cette surface est publiée à côté ; elle ne suffit pas seule à définir l'émetteur minimal. Une
fenêtre de 1280 × 720 pixels physiques ouverte sur un écran plus grand est admissible (complément
du 2026-12-06), au même titre qu'un écran dont la définition native est de 1280 × 720 ; les pixels
de la fenêtre se comptent en pixels physiques de l'afficheur, échelle d'affichage du système
déduite (précisé par délégation, révisable par le propriétaire). Le complément ne dit pas si
« écran plus grand » s'entend en pixels ou en dimensions physiques. Lecture retenue (précisé par
délégation, révisable par le propriétaire) : « écran plus grand » s'entend en pixels physiques, un
afficheur dont la définition native contient la fenêtre de 1280 × 720 pixels physiques et la
dépasse, quelles que soient ses dimensions physiques, qui sont publiées comme descripteur ; une
fenêtre de 1280 × 720 sur un petit écran très dense (un téléphone, par exemple) est donc
admissible, comme configuration distincte. La lecture antérieure de ce
paragraphe, selon laquelle une telle fenêtre n'en tenait pas lieu, est annulée par le complément du
2026-12-06.

**Configurations qualifiées séparément** (complément du 2026-12-06 : « Les différentes
configurations seront qualifiées séparément. »). Mise en œuvre (précisé par délégation, révisable
par le propriétaire) : une configuration de l'émetteur minimal est un afficheur et une façon d'y
émettre (par exemple écran natif de 1280 × 720 ; fenêtre de 1280 × 720 pixels physiques sur un
écran plus grand, comme celui d'EU-REF ; fenêtre de navigateur) ; chaque
configuration jugée est déclarée au registre de la campagne (§ U9, point 5) avec ses descripteurs
mesurés ou nominaux ; le verdict de CU-6 et du § U7, point 6, obtenu dans une configuration ne vaut
que pour elle, jamais pour une autre. Le registre déclare aussi quelles configurations sont
**exigées** pour la campagne (au moins une, § U6, point 3) ; la portée d'un échec en découle (CU-6,
« Nombre et borne », et § U7, point 6). La ou les classes qui portent l'émetteur minimal dans une
campagne sont déclarées au même registre. C'est l'émetteur de CU-6 et du § U7, point 6.

**En dessous** : compatibilité expérimentale avec des écrans de résolution inférieure, notamment
640 × 480 (OBJECTIF EXPÉRIMENTAL, arbitrage § 2) ; les grandeurs de CU-6 y sont publiées en
information, jamais éliminatoires. **Au-dessus** : aucun plafond architectural inutile ; le profil
doit pouvoir évoluer vers des écrans Full HD, QHD, 4K, 8K et des fréquences élevées (EXIGENCE
FERME, arbitrage § 2). Les écrans de téléphone en portrait et en paysage, les fenêtres de
navigateur, les vidéoprojecteurs et les écrans de dimensions inhabituelles sont à prendre en compte
(arbitrage § 2) : la spécification d'un candidat dit comment le type universel s'émet sur ces
surfaces ; les essais qui s'y font sont publiés en information et aucun n'est éliminatoire tant
qu'une révision ne l'a pas décidé (précisé par délégation, révisable par le propriétaire).

**Capacités d'émission et de réception distinguées** (EXIGENCE FERME, arbitrage § 2) : les classes
EU et RU sont jugées séparément, et les applications et bibliothèques s'adaptent à la surface
disponible et à la fréquence réellement exploitable. Les descripteurs des classes de capacités
d'émission sont ceux de l'ADR 0017. **Reste ouvert** : la ou les classes et les configurations qui
portent l'émetteur minimal dans la campagne, et la façon dont le type universel s'adapte à la
surface (§ U8, OU-2 reste).

### U3 bis. Cibles indicatives de débit utile par mode de capture

Tableau tranché par le propriétaire le 2026-12-06 (arbitrage § 1), recopié avec ses valeurs
(« FPS » écrit « i/s ») :

| Mode de capture | Cible indicative de débit utile |
|---|---|
| 360p à 15 i/s | 10 Kio/s |
| 480p à 30 i/s | 30 Kio/s |
| 720p à 30 i/s | 100 Kio/s |
| 1080p à 30 i/s | 300 Kio/s |
| 4K à 30 i/s | 1 Mio/s |
| 4K à 60 i/s | 3 Mio/s |
| Matériel futur | 10 Mio/s et davantage |

**Statut** : OBJECTIF EXPÉRIMENTAL. « Ces valeurs sont des cibles de recherche et de qualification,
pas des performances garanties » (arbitrage § 1). Ce ne sont ni des seuils d'admission, ni des
critères, ni des performances annoncées. Aucune réception n'est mesurée sur un récepteur autre que
RU-REF ; sur RU-REF, la seule réception temps réel est celle de P0 (11,3 Kio/s, MESURE, contexte) ;
aucune réception temps réel de FF1 ou FF1-H n'existe sur l'appareil (NOT RUN).

**Articulation avec les critères** (précisé par délégation, révisable par le propriétaire) :

1. Aucun critère CU ne lit ce tableau ; un candidat n'est ni disqualifié parce qu'il reste sous une
   cible, ni qualifié parce qu'il l'atteint (§ U7).
2. Une cible se confronte seulement à un débit utile mesuré dans sa catégorie du § 24 (débit utile
   temps réel ou débit soutenu, § U5), au mode de capture effectif de la prise, décrit par les
   descripteurs de l'ADR 0017. Jamais au NET D5 de CU-2 et CU-5, ni à un débit d'émission, ni à un
   rejeu hors ligne, ni à une rafale.
3. Le tableau ne dit pas si la cible porte sur le seul type universel ou sur tous les types que le
   récepteur décode. Lecture retenue : débit utile total qu'un récepteur de ce mode tire du flux
   universel, identique pour tous, parce que la cible en 4K à 30 i/s coïncide avec le débit de
   produit de 1 Mio/s (arbitrage § 3). Le débit utile temps réel de chaque prise de CU-2, tiré du
   seul type universel, est publié à côté de la cible de son mode, en information, avec cette
   différence écrite.
4. Tension possible avec CU-2, signalée et non tranchée : au bas d'échelle, la cible (10 Kio/s de
   débit utile) est inférieure au plancher D_min de CU-2 (10,67 Kio/s de NET D5). Les deux grandeurs
   ne sont pas de même catégorie (§ U5) et ne se comparent pas directement ; mais si la classe du
   bas d'échelle devient obligatoire, un candidat qui n'atteint que la cible pourrait échouer à
   CU-2, alors que l'arbitrage § 1 admet qu'un récepteur faible prenne « beaucoup plus de temps ».
   Ce point reste ouvert (§ U8, OU-1 reste) ; D_min n'est pas modifié ici.

### U4. Critères

Douze critères mesurables (CU-1 à CU-12) et une condition préalable non mesurable (CU-13). Chaque
critère mesurable donne sa grandeur, son seuil, sa méthode, son nombre de prises, de blocs ou
d'exécutions, sa borne statistique (ou « aucune », avec la raison), sa catégorie et son état
(décidé, ouvert, ou les deux).

Règles communes, décidées :

- **Un critère ne lit qu'une grandeur** (ADR 0013 D1) ; sa catégorie (§ U5) est écrite.
- **Main** : téléphones tenus à la main (D-k1) ; webcam dans sa position d'usage, déclarée.
- **Aucun rejeu réduit ne vaut capture directe** (D-k5) ; CU-1 à CU-3, CU-5, CU-6 et CU-8 ne se
  jugent que sur des réceptions physiques.
- **Règles de l'ADR 0013 reprises** : D1 (NET D5), D2.2 (décodeur limité), D-k1, D-k2, D-k5, D-k6,
  D-k7, M11, Rév. e point 1 et Rév. j D1, dans leur texte au commit qui ajoute cet ADR (§ U9,
  point 1). Une révision postérieure de l'ADR 0013, faite pour la recherche (par exemple le
  « Retrait » prévu de D-k6, « la règle devient t95 ≤ 60 s », ou celui de D-k2, « règle revue avant
  la suite »), ne s'applique au profil universel que par une révision de cet ADR, soumise au § U9.
- **Enregistrement sans perte dédié** : un récepteur temps réel de RU-W, RU-N, RU-T, RU-A ou RU-I
  ne garde pas ses images. Le registre de campagne prévoit donc, pour chaque classe obligatoire,
  au moins un enregistrement sans perte du même mode (même appareil si la classe sait enregistrer
  sans perte ; sinon un appareil qui le sait, à la même définition, à la même échelle s et devant
  la même émission), fait en prise déclarée hors série. Il alimente CU-4 et CU-7 (b) ; il ne
  compte pour aucun critère de réception.
- **Série déclarée d'avance** : chaque série (classe, candidat, nombre de prises, fichiers, chaîne
  de décodage) est inscrite au registre de la campagne, gelé avant la première prise (§ U9). Toute
  prise lancée compte ; une prise n'est écartée que par un contrôle objectif écrit au registre avant
  la séance (comme la « prise valide (contrôle non ÉCHEC) » de l'ADR 0013 Rév. e).
- **Fichiers** : données aléatoires à graine publiée, SHA-256 au registre.
- **Fiche publiée** : chaque prise remplit la fiche de `docs/product/INTEROPERABILITY_PLAN.md` § 7.1 ;
  un champ inconnu s'écrit « inconnu ». La fiche porte aussi les descripteurs du récepteur et de
  l'émetteur (ADR 0017 ; § U3, caractérisation d'un récepteur, arbitrage § 1).

**CU-1. Reconstruction exacte par le seul type universel, à chaque classe obligatoire.**
- Grandeur : événement « fichier reconstruit sur l'appareil, SHA-256 identique au registre », par un
  récepteur qui ne décode que le type universel (au sens du décodeur limité de l'ADR 0013 D2.2), sur
  une émission qui porte aussi au moins un type rapide (CU-5).
- Seuil : toutes les prises de la série réussissent.
- Méthode : fichier de 1 Mio (4 chunks) ; chaque prise démarre à un instant non choisi par rapport au
  carrousel (compteur initial tiré par l'émetteur) ; récepteur vierge au départ ; durée de prise par
  **D-k6** (renvoi), D étant le NET D5 que ce récepteur tire du seul type universel. Au plancher de
  CU-2, 1 Mio demande au moins 120 s (CALCUL : 1,25 × 1 024 / 10,67 = 119,96 s).
- Nombre : 5 prises par classe obligatoire et par candidat (comme N7), sur au moins 2 émissions
  distinctes (émetteur relancé, étiquettes différentes).
- Borne : borne basse unilatérale de Clopper-Pearson à 95 % du taux de réussite, publiée : 5 sur 5
  donne 0,549 (CALCUL : 0,05^(1/5)). Elle dit ce qu'une série courte prouve ; ce n'est pas un seuil.
- Catégorie : transfert complet de fichier.
- Écart à l'audit du protocole (§ 6.3 : « Fichier de 1 Mio puis 10 Mio reconstruit, SHA-256
  identique, 3 répétitions ») : 5 prises au lieu de 3, pour aligner sur N7
  (`INTEROPERABILITY_PLAN.md`) et publier une borne moins faible (3 sur 3 ne donne que 0,368,
  CALCUL : 0,05^(1/3)) ; le fichier de 10 Mio passe à CU-3, réception longue, pour ne pas multiplier
  par dix la durée de chaque prise de la série.
- État : décidé.

**CU-2. Débit plancher du type universel au récepteur obligatoire.**
- Grandeur : D_U(r) = NET D5 (ADR 0013 D1 ; ε = 10 % fixe) du type universel **admis à r par
  D-k2** (renvoi : clauses (a), (b), (c), GMI de la chaîne du verdict selon Rév. j D1) ; un type non
  admis ou non jugeable compte 0. Le débit utile temps réel de la même prise (octets vérifiés sur
  l'appareil / durée) est publié à côté, dans sa catégorie du § 24, et n'entre pas dans le
  plancher décidé ; il est publié en regard de la cible indicative de son mode de capture
  (§ U3 bis), en information.
- Seuil : **décidé** : D_U(r) ≥ D_min = 10,67 Kio/s, plancher (iii) de **D-k7** (renvoi), à chaque
  prise de la série de CU-1. C'est un plancher de sens (au-dessous, 1 Gio demande plus de 27,3 h :
  CALCUL, 1 048 576 / 10,67 / 3 600), pas une ambition. Aucun seuil de produit du type universel
  n'est fixé au-dessus de ce plancher. L'arbitrage § 3 fixe le premier objectif de produit
  (1 Mio/s utile soutenu sur un couple écran-caméra grand public performant) sans parler du type
  universel ; lecture retenue (précisé par délégation, révisable par le propriétaire) : cet objectif
  ne devient pas un seuil du type universel, et les cibles du § U3 bis ne sont pas des seuils non
  plus (§ U8, OU-3). L'application de D_min à la classe du bas d'échelle reste ouverte (§ U3 bis,
  point 4 ; § U8, OU-1 reste).
- Méthode : prises de CU-1. Un récepteur temps réel qui ne garde pas ses images (RU-W, RU-N, RU-T,
  RU-A, RU-I) doit publier lui-même, par type, les blocs, les pertes, les états vus sur 4 marqueurs
  et la GMI du type (instrumentation à construire, à la manière de `types.csv`, ADR 0012,
  précisions du lot A5, § 4.6). Sans ces grandeurs, la prise est « non jugeable » et CU-2 n'est
  pas tenu.
- Nombre : au moins 300 blocs du type universel par prise (D-k2 (c)).
- Borne : celle de D-k2 (Clopper-Pearson unilatérale à 95 %, ≤ 2 %) ; taux d'admission sur la
  série publié avec sa borne basse (5 sur 5 : 0,549).
- Catégorie : NET D5, CALCUL conditionné à des décodages et des admissions mesurés (D-k7,
  « Nature ») ; grandeur de verdict hors des catégories du § 24, jamais publiée comme débit (§ U5).
- État : plancher D_min décidé ; pas de seuil de produit du type universel (lecture de l'arbitrage
  § 3 précisée par délégation, révisable par le propriétaire ; § U8, OU-3) ; application de D_min
  au bas d'échelle ouverte (OU-1 reste).

**CU-3. Temps réel sur l'appareil récepteur, tenu dans la durée.**
- Grandeur : (a) la reconstruction de CU-1 a lieu pendant la capture, sur l'appareil, sans
  décodage différé ; (b) sur une réception continue d'au moins 10 min (fichier de 10 Mio, ou
  jusqu'à sa reconstruction si elle est plus longue), rapport des états du type universel décodés
  par seconde, 5 dernières minutes sur 5 premières.
- Seuil : (a) obligatoire ; (b) ≥ 0,90, et D-k2 admet le type sur chacune des deux moitiés. Le
  0,90 est un choix technique nouveau, décidé le 2026-12-06 par délégation du propriétaire,
  révisable par lui ; il n'est repris d'aucun texte. Raison : sur le S24+, le coût d'une image dans
  le front FF1 double une fois le téléphone bridé, en 2 à 3 minutes (`FF1_L8_banc_S24.md` § 0,
  TEST) ; une perte de plus de 10 % de la cadence de décodage entre le début et la fin d'une
  réception de 10 min signale un récepteur qui ne tient pas dans la durée. La dispersion naturelle
  de ce rapport n'est pas connue (NOT RUN) : si elle dépasse 10 %, le seuil se révise selon le § U9.
- Méthode : horodatages capteur ; état thermique au début et à la fin ; charge éventuelle déclarée
  (elle chauffe : `research/reports/FF1_L8_banc_S24.md` § 0).
- Nombre : une réception par classe obligatoire, en plus de la série de CU-1.
- Borne : aucune ; mesure ponctuelle, déclarée comme telle.
- Catégorie : débit utile temps réel. Le débit soutenu (au moins 30 min, `INTEROPERABILITY_PLAN.md` § 7.2)
  reste une publication distincte, hors critère. Les essais de transferts complets, de reprise
  persistante, d'endurance et de consommation thermique que demande l'arbitrage § 3 relèvent du
  débit de produit (§ U8, OU-3) et ne changent pas CU-3.
- État : décidé.

**CU-4. Coût de calcul.**
- Grandeur : R_calc = images traitées par seconde par **toute la chaîne de réception** du récepteur
  limité au type universel (front par image compris : marqueurs, recalage, échantillonnage ; tri
  des états des autres types ; décodage du type universel ; fontaine et reconstruction), avec un
  seul fil de calcul, rapportée à la cadence de capture de la classe, sur un flux qui porte aussi les
  types rapides (émission de CU-5).
- Seuil : R_calc ≥ 1,25 sur deux cibles : (i) code natif sur un appareil de la classe obligatoire la
  plus faible ; (ii) WebAssembly sans SIMD, dans un navigateur, sur le même appareil. Le facteur
  1,25 et le fil unique sont un **choix décidé le 2026-12-06 par délégation du propriétaire,
  révisable par lui**, et non une reprise : la seule mesure de référence est celle de FF1 sur le
  S24+, multifil, où la marge du téléphone bridé est « entre 1,25 et 1,5 » avec 3 et 4 fils de
  front, et où 2 fils ne tiennent plus la cadence nominale une fois le téléphone bridé
  (`FF1_L8_banc_S24.md` § 0, TEST). Raison du fil unique : c'est l'hypothèse la plus prudente pour le
  récepteur le plus faible et pour le Web sans fils partagés. Que le type universel le tienne sur un
  appareil faible n'est démontré nulle part (NOT RUN) ; le coût du front, dominant pour FF1 (p50 de
  32,6 à 67 ms par image une fois bridé, même source), est compté.
- Méthode : rejeu en boucle, à cadence fixée, de l'enregistrement sans perte dédié de la classe (§ U4,
  règles communes) ; ce rejeu mesure un coût, pas une réception, et D-k5 ne s'y oppose pas. Appareil
  à l'état bridé (au moins 3 min de charge préalable : bridage installé en 2 à 3 minutes, même
  source).
- Nombre : au moins 600 états du type universel par exécution, 3 exécutions ; la plus lente fait foi.
- Borne : aucune ; mesure de coût répétée, la pire des trois fait foi (pas de taux à borner).
- Catégorie : charge de calcul (TEST de coût), jamais un débit.
- État : décidé.

**CU-5. Cohabitation obligatoire dans le même flux.**
- Grandeur : sur UNE émission (une session, une étiquette, un programme, aucun redémarrage ni
  commande : ADR 0013 Rév. e point 1) : (a) le récepteur le plus fort de l'échelle compte au sens de
  D-k7 avec les types rapides ; (b) chaque classe obligatoire reconstruit avec le seul type
  universel (CU-1) ; (c) le coût au plus fort S = 1 − D(E1) / NET*(E1) et la part du type universel
  sont publiés (définitions de **D-k7** et de M11, renvoi).
- Seuil : (a) et (b) obligatoires (décidé). η_r au récepteur obligatoire le plus faible (définition
  de D-k7 (iv), renvoi) est publié, avec S et la part du type universel ; **ni plancher de η_r, ni
  coût maximal S_max** ne sont fixés avant l'analyse des résultats physiques (tranché par le
  propriétaire le 2026-12-06, arbitrage § 4 : « Ne fige le partage définitif qu'après analyse des
  résultats physiques » ; § U8, OU-4). Le plancher 0,25 de D-k7 et la relation ci-dessous
  deviennent des éléments de la grille d'évaluation du partage, non des seuils (précisé par
  délégation, révisable par le propriétaire). Relation : en multiplexage temporel, un récepteur
  faible qui n'admet que le type universel a η_r ≈ s_U, la part de temps du type universel ; une
  part s_U impose S ≥ s_U × (1 − NET_U / NET*), où NET_U est le NET D5 plein temps du type
  universel. Pour les autres mécanismes de l'arbitrage § 4 (allocation spatiale, modulation
  hiérarchique, ondelettes, luminance et chrominance, hybrides), cette relation n'est pas établie
  (HYPOTHÈSE) : chacun se lit par ses propres grandeurs mesurées. Exemple (CALCUL, ordre de
  grandeur) : avec `c8:0` (environ 36,2 Kio/s plein temps, d'après 11,3 Kio/s NET D5 à 5 états sur
  16 dans G-C, ADR 0013 Rév. d, HYPOTHÈSE croisée) et NET* = 1 601,3 Kio/s (D-k7), le point 25 % de
  la grille donnerait S ≥ 0,25 × (1 − 36,2 / 1 601,3) ≈ 24 %. La valeur 0,25 de D-k7 est un
  rapport de débits (η_r), la grille porte sur une part des ressources optiques : les deux ne
  coïncident qu'en multiplexage temporel (CALCUL sous l'hypothèse η_r ≈ s_U) ; pour les autres
  mécanismes, la correspondance entre η_r = 0,25 et le point 25 % reste une HYPOTHÈSE. Dans D-k7, ce
  plancher empêchait de gonfler P pour la démonstration G ; ici, une part minimale du flux réservée
  au type universel serait un choix de produit (DIR-P § 2), que l'arbitrage § 4 renvoie après les
  résultats physiques.
- Méthode : celle de CU-1, sur une émission qui porte le type universel et au moins un type rapide ;
  au moins une émission commune à RU-REF en E1 et aux classes obligatoires ; S par le rejeu en coset
  de la même prise E1 (D-k7, M11).
- Nombre : celui de CU-1 pour (b) ; au moins une prise valide de RU-REF en E1 sur l'émission commune
  pour (a) et (c).
- Borne : celle de D-k2 pour chaque admission (renvoi) ; S et η_r sont publiés sans borne propre
  (CALCUL conditionné).
- Catégorie : NET D5 (CALCUL conditionné), comme D-k7 ; grandeur de verdict, jamais publiée comme
  débit (§ U5).
- État : (a) et (b) décidés ; partage définitif, et avec lui tout plancher de η_r ou tout S_max,
  DÉCISION APRÈS MESURES (OU-4, arbitrage § 4).
- Un candidat qu'aucun moyen spécifié ne permet d'émettre dans le même flux que les types rapides
  ne satisfait pas CU-5, par construction (cas de P0 aujourd'hui).

**CU-6. Émetteur minimal.**
- Grandeur : CU-1 et CU-2 avec l'émetteur minimal (surface d'émission de 1280 × 720 pixels
  physiques à 60 Hz, écran natif ou fenêtre sur un écran plus grand, § U3, arbitrage § 2 et
  complément du 2026-12-06) au lieu d'EU-REF, reçus par RU-REF et par
  au moins une autre classe obligatoire ; états sautés et états déchirés comptés par le récepteur
  (compteur d'états, horodatages) et publiés.
- Seuil : CU-1 et CU-2 tenus. Les états sautés ou déchirés n'ont pas de seuil propre : leur effet
  est déjà dans D_U et dans la réussite ; leur nombre est publié.
- Méthode : celle de CU-1 et CU-2, l'émetteur minimal remplaçant EU-REF ; compteur d'états du flux et
  horodatages capteur, comparés au journal de l'émetteur.
- Nombre et borne : ceux de CU-1 et CU-2, par classe d'émetteur obligatoire et par configuration
  de l'émetteur minimal déclarée au registre ; chaque configuration est jugée séparément et son
  verdict ne vaut pas pour une autre (complément du 2026-12-06 ; mise en œuvre, § U3, précisée
  par délégation, révisable par le propriétaire). Portée (précisé par délégation, révisable par
  le propriétaire) : CU-6 est tenu si et seulement s'il l'est dans chaque configuration que le
  registre de la campagne déclare exigée ; un échec dans une configuration non exigée est publié
  pour elle seule, sans élimination. Les configurations exigées pour la désignation restent
  ouvertes (§ U8, OU-2 reste).
- Catégorie : transfert complet (CU-1) et NET D5 (CU-2), lus séparément.
- Écart à l'audit du protocole (§ 6.3 : « Aucun état sauté ou rendu partiel visible au récepteur ;
  tenue d'état robuste à ±1 rafraîchissement ») : remplacé par une publication sans seuil propre.
  Raison : un émetteur Web n'a pas de cadence garantie (même source) ; un état sauté est un
  effacement que la fontaine couvre ; un seuil à zéro état sauté serait tranché par un seul
  incident d'affichage, sans lien avec la réception du fichier, que CU-1 et CU-2 jugent déjà.
- Compatibilité expérimentale en dessous de 1280 × 720 (dont 640 × 480, arbitrage § 2) : mêmes
  grandeurs publiées en information, jamais éliminatoires (OBJECTIF EXPÉRIMENTAL).
- État : critère décidé ; émetteur minimal tranché par le propriétaire le 2026-12-06 (arbitrage
  § 2) et défini par sa surface physique effective d'émission (complément du 2026-12-06) ; classe
  ou classes et configurations qui le portent déclarées au registre de la campagne (§ U8, OU-2
  reste).

**CU-7. Sources compressées et observations intermittentes.**
- Grandeur : (a) intermittence (DIR-P § 17 : « Regarder un écran, recevoir les données, détourner le
  regard, revenir et reprendre. ») : jugée par CU-8 ; (b) compression : décodage limité au type
  universel (reconstruction et grandeurs de D-k2) sur l'enregistrement sans perte dédié de chaque
  classe (§ U4), réencodé par un codec vidéo courant à des débits binaires déclarés au registre.
- Seuil : (a) celui de CU-8 ; (b) aucun : résultats publiés en information, **REJEU NON VALIDÉ**
  (capture dégradée par logiciel, hors de tout critère selon D-k5), non éliminatoires, tant qu'aucune
  classe à source compressée (RU-X) n'est obligatoire. Si RU-X le devient (OU-1 reste), elle est
  jugée en capture directe par CU-1 à CU-3 comme les autres.
- Méthode : (a) celle de CU-8 ; (b) codec, réglages et débits binaires écrits au registre avant la
  campagne ; même chaîne de décodage que le verdict.
- Nombre : (a) celui de CU-8 ; (b) un enregistrement par classe obligatoire, au moins trois débits
  binaires.
- Borne : (a) aucune (événements comptés) ; (b) sans objet (information).
- Catégorie : (a) transfert complet de fichier ; (b) REJEU NON VALIDÉ, en information.
- État : décidé.

**CU-8. Reprise et arrivée à tout instant.**
- Grandeur : niveau N6 (`INTEROPERABILITY_PLAN.md` § 2 et § 5) avec le seul type universel :
  coupure à 15, 60 et 95 % de la réception (processus tué, puis appareil redémarré), reprise ;
  reprise devant un autre émetteur du même fichier.
- Méthode : fichier de CU-1 ; état de reprise conservé par le récepteur ; à chaque point, le
  processus est tué puis l'appareil redémarré avant la reprise ; la reprise devant l'autre émetteur
  part de l'état laissé par une coupure.
- Seuil : aucun bloc vérifié perdu ; SHA-256 identique ; 3 coupures sur 3 et la reprise devant
  l'autre émetteur réussies.
- Nombre : une exécution par point, sur une classe obligatoire au moins (et sur RU-REF).
- Borne : aucune ; événements comptés.
- Catégorie : transfert complet de fichier.
- État : décidé.

**CU-9. Gros fichiers (carrousel).**
- Grandeur : rapport de complétion r = durée de complétion / durée idéale
  `C · (K + 2) / (débit de symboles du type)` à 0 % de pertes, pour un récepteur limité au type
  universel, fichier de 1 Gio (donc plusieurs fenêtres), par le modèle de comptage du carrousel
  (modèle contrôlé contre le carrousel, comme `crates/sched/tests/criterion_e.rs`).
- Seuil : r ≤ 1,15 (critère (e) de l'ADR 0012 § 6 bis, repris).
- Méthode : SIMULATION logique, aucune optique ; 24 arrivées réparties sur deux tours (méthode de
  la relecture du lot G0, ADR 0012, précisions du lot A5, « Critère (e) au-delà d'une fenêtre ») ;
  la pire fait foi. **L'outil actuel ne couvre pas cette méthode** :
  `FastCarousel::criterion_e_prediction` (`crates/sched/src/fast.rs` l. 613) ne simule que 3 arrivées
  (0 ; 0,37 ; 1,71 tour) et sa pire valeur est « un MINORANT du pire cas » (même source) ; un outil
  à 24 arrivées est un préalable. Même sur 24 arrivées, le résultat reste un minorant du pire cas
  sur toutes les arrivées ; il est publié comme tel. Le budget d'états de la simulation est fixé au
  registre de campagne, assez grand pour un fichier de 1 Gio ; si le budget est atteint (au-delà,
  les rapports sont des minorants : budget actuel de 20 000 000 états, même source), le critère est
  « non jugeable » et n'est pas tenu.
- Nombre : 24 arrivées, pour chaque compteur initial déclaré au registre (au moins 3) ; un fichier
  de 1 Gio à la taille de fenêtre de l'émetteur de référence.
- Borne : aucune ; pire cas d'un balayage déterministe (minorant écrit).
- Remarque : sur le carrousel actuel, ce critère n'est pas tenu au-delà d'une fenêtre par certains
  types (G-A : `c2:0` de 1,13 à 1,23, `c2:3` de 1,35 à 1,65 ; SIMULATION et CALCUL, ADR 0012,
  précisions du lot A5, « Critère (e) au-delà d'une fenêtre »). Le critère juge le couple (type,
  carrousel) : un candidat peut le tenir avec un autre ordonnancement, qui reste non normatif.
- Catégorie : SIMULATION, jamais publiée comme débit.
- État : décidé.

**CU-10. Réimplémentabilité par un tiers.**
- Grandeur : (a) un récepteur de référence indépendant, écrit depuis la seule spécification (modèle :
  `tools/sim/p0_reference.py`), décode le corpus N1 et N2 du candidat ; (b) toute constante, table,
  matrice et tout générateur nécessaires sont publiés comme données ou formules (DEC-29) ; (c) les
  vecteurs sont produits ou recoupés par une implémentation indépendante
  (`INTEROPERABILITY_PLAN.md` § 1 point 2).
- Seuil : 100 % du corpus identique octet pour octet ; aucun élément défini seulement par le code.
- Méthode : (a) le récepteur indépendant est écrit sans lire le code de l'implémentation de
  référence (spécification et vecteurs seulement), et décode le corpus ; comparaison octet pour
  octet des sorties ; (b) relecture de la spécification, élément par élément, contre la liste des
  constantes et tables du code ; (c) régénération des vecteurs par l'implémentation indépendante.
- Nombre : corpus complet ; au moins 3 enregistrements sans perte de bout en bout du candidat, dont
  un avec une dégradation déclarée.
- Borne : aucune ; exigence de 100 % sur un corpus fini, chaque échec est nommé.
- Catégorie : TEST.
- État : décidé.

**CU-11. Types et extensions inconnus.**
- Grandeur : niveau N5 : face à un flux qui porte des types ou des drapeaux inconnus déclarés
  ignorables, le récepteur universel reçoit ; face à un élément critique inconnu, il refuse
  proprement avec un diagnostic qui nomme la cause.
- Seuil : 100 % des vecteurs N5.
- Méthode : vecteurs N5 du corpus de conformité (flux à types et drapeaux inconnus, ignorables et
  critiques), passés au récepteur limité au type universel de chaque implémentation candidate ;
  sorties comparées aux sorties attendues écrites avec les vecteurs.
- Nombre : tous les vecteurs N5 ; au moins un vecteur par drapeau ignorable et par drapeau critique
  défini, et au moins un flux portant un type inconnu.
- Borne : aucune ; exigence de 100 % sur un corpus fini.
- Préalable : principe des drapeaux critiques et ignorables (ADR 0014 § 3.1) et en-tête commun à
  l'écran (IND-I3-00).
- Catégorie : TEST.
- État : décidé.

**CU-12. Confort visuel : caractérisation.**
- Statut : le confort visuel est une exigence de produit, pas une optimisation cosmétique
  facultative (EXIGENCE FERME, tranchée par le propriétaire le 2026-12-06, arbitrage § 5). Une
  luminance globale constante n'est pas supposée suffire à garantir la sécurité visuelle (même
  source).
- Grandeur : (a) sur les images émises (rendu hors écran, CALCUL exact) : variation de la luminance
  moyenne de l'écran entre états successifs (en part de la plage), part de la surface qui change
  d'un état au suivant, nombre de changements par seconde, à la part du type universel déclarée ;
  et, pour suivre la liste de l'arbitrage § 5 : variation de luminance locale, fréquence et
  amplitude des transitions, surface concernée par les flashs, transitions de rouge saturé ;
  (b) sur l'écran physique : stabilité photométrique et effets de la fréquence réelle de
  rafraîchissement (arbitrage § 5), qui ne se calculent pas sur les images émises. Le découpage
  entre (a) et (b) est précisé par délégation, révisable par le propriétaire.
- Seuil : publication obligatoire de (a), pour chaque émetteur obligatoire (décidé) ; méthode de
  (b) et seuils chiffrés d'acceptation : DÉCISION APRÈS MESURES (§ U8, OU-5 reste). Aucune
  promesse d'innocuité n'est écrite, et aucun profil n'est présenté comme qualifié pour le grand
  public sans évaluation appropriée (EXIGENCE FERME, arbitrage § 5).
- Méthode : (a) rendu hors écran de l'émetteur, à la définition et à la cadence de chaque émetteur
  obligatoire ; luminance relative calculée depuis les valeurs de pixels émises (pas depuis l'écran
  physique). Les définitions des grandeurs locales, des flashs et du rouge saturé suivent l'analyse
  des critères WCAG 2.2, notamment 2.3.1, et des méthodes d'évaluation des scintillements et
  transitions lumineuses demandée par l'arbitrage § 5 ; cette analyse et les outils de
  caractérisation des séquences affichées sont à venir (NOT RUN) ; tant qu'ils manquent, seules
  les trois grandeurs d'origine de (a) ont une définition écrite (l'outil qui les calcule n'existe
  pas non plus, voir les conséquences). (b) méthode à écrire par la même étude
  (NOT RUN) ; l'écran physique n'est pas mesuré ici.
- Nombre : au moins une période complète du programme d'émission et 60 s d'émission, pour chaque
  émetteur obligatoire.
- Borne : aucune ; (a) est un CALCUL exact sur des images déterministes.
- Catégorie : (a) CALCUL ; (b) MESURE, NOT RUN.
- Démonstrations Web : action volontaire avant le démarrage du signal optique et arrêt
  immédiatement accessible (EXIGENCE FERME, arbitrage § 5) ; un émetteur EU-N utilisé en campagne
  les respecte.
- État : publication de (a) décidée ; méthode de (b) et seuils DÉCISION APRÈS MESURES (OU-5
  reste).

### U4 bis. Condition préalable non mesurable

**CU-13. Propriété intellectuelle des codes et de la fontaine.**
- Ce n'est pas une mesure, et ce n'est pas un des critères mesurables du § U4 : c'est une condition
  préalable à la désignation (§ U9, point 7). Le profil universel ne doit dépendre d'aucun mécanisme
  dont l'usage reste juridiquement incertain sans solution de repli. À la rédaction des critères, la
  portée exacte de la déclaration IPR n° 2554 sur RFC 6330 (RaptorQ) n'était pas vérifiée. L'audit
  du protocole (§ 7.5) en résume le texte (licences pour un appareil qui implémente aussi une norme
  cellulaire, non-assertion pour les autres) et écrit : « Portée exacte : NON VÉRIFIÉE, question
  pour un conseil juridique ». L'octet FEC du manifeste permet une fontaine alternative.
- Arbitrage (tranché par le propriétaire le 2026-12-06, arbitrage § 6) : RaptorQ est conservé pour
  le développement et les bancs actuels, mais ne doit pas devenir une dépendance architecturale
  irréversible (EXIGENCE FERME) ; une abstraction propre du moteur de codage et de reconstruction
  permet de substituer plusieurs familles (EXIGENCE FERME) ; les futurs formats identifient
  explicitement la famille de codes (EXIGENCE FERME ; mécanisme : ADR 0017) ; une bibliothèque
  open source n'implique pas à elle seule la liberté d'exploitation des brevets correspondants ; le
  choix normatif d'un code obligatoire tiendra compte des performances, de l'interopérabilité et de
  la situation juridique (DÉCISION APRÈS MESURES). Les déclarations RFC 6330, IPR n° 2554 et IPR
  n° 1958 seront étudiées dans un rapport distinct, `research/reports/PI_codes_de_reconstruction.md`
  (même lot ; présence à vérifier au commit), dont les conclusions seront documentaires et jamais
  une expertise juridique. La comparaison des familles (RaptorQ, codes LT, Sparse RLNC, codes à
  réparation locale, codes produits, réparation inter-chunks, autres alternatives documentées) en
  débit utile, redondance, complexité, mémoire, accès disque et fin de transfert est demandée par
  l'arbitrage § 6, à venir, NOT RUN ; l'abstraction du moteur dans le code, exigée ci-dessus, est
  elle aussi à venir (NOT RUN).
- Fait vérifié dans le code : le manifeste V1 porte un octet FEC qui vaut 1 pour RaptorQ
  (`crates/wire/src/manifest.rs`, l. 7 du commentaire de tête, ligne du décalage 9) et le parseur
  refuse toute autre valeur (même fichier, l. 132-134) ; « permet une fontaine alternative » se lit donc comme un point
  de bascule réservé pour un format futur, non comme une alternative reçue aujourd'hui.
- Méthode, nombre, borne : sans objet.
- État : condition décidée ; sa levée reste **OUVERTE** (§ U8, OU-6 reste) : conclusion juridique
  et choix normatif du code obligatoire.

### U5. Catégories à ne jamais mélanger (DIR-P § 24)

Débit brut ; débit utile hors ligne ; débit utile temps réel ; débit soutenu ; records de courtes
rafales ; transferts complets de fichiers ; simulations ; objectifs de recherche. Définitions et
exemples : `docs/product/INTEROPERABILITY_PLAN.md` § 7.2 (REJEU et CALCUL sur rejeu y sont hors
catégories publiables).

**Le NET D5 de CU-2 et CU-5 n'est pas une de ces huit catégories.** C'est une grandeur de verdict :
un CALCUL conditionné à des admissions mesurées, qui passe par la GMI du rejeu en coset de la chaîne
du verdict (D-k2 (a), Rév. j D1). Il n'est **jamais publié comme débit**, ni dans un tableau de
débits (cohérent avec `INTEROPERABILITY_PLAN.md` § 7.2, qui met « REJEU et CALCUL sur rejeu » hors
des catégories publiables) ; il figure dans le dossier de qualification, à côté du verdict qu'il
fonde. Pour chaque prise, le débit publiable est le débit utile temps réel de la même prise, dans
sa catégorie.

| Critère | Catégorie lue | Jamais confronté à |
|---|---|---|
| CU-1, CU-8 | transfert complet de fichier (événement SHA-256) | un débit |
| CU-2, CU-5 | NET D5, grandeur de verdict hors catégories du § 24 (CALCUL conditionné à des admissions mesurées) ; débit utile temps réel de la même prise publié à côté | un débit de fichier, un débit brut ; jamais publié comme débit |
| CU-3 | débit utile temps réel (cadence de décodage sur l'appareil) | un débit hors ligne |
| CU-4 | charge de calcul | un débit |
| CU-6 | comme CU-1 et CU-2, lus séparément | un débit d'émission |
| CU-7 (b) | REJEU NON VALIDÉ, en information (D-k5) | un critère |
| CU-9 | SIMULATION logique | une mesure physique |
| CU-10, CU-11 | TEST | une mesure physique |
| CU-12 | (a) CALCUL sur les images émises ; (b) MESURE sur l'écran physique (NOT RUN) | une mesure de perception |

Règles décidées : un débit d'émission n'est jamais présenté comme un débit de réception (DIR-P § 4) ;
un chiffre natif n'est jamais attribué au Web ni à une autre plateforme ; un résultat hors ligne ne
tient jamais lieu de temps réel ; les objectifs de recherche (100, 500, 1 000 Kio/s utiles soutenus)
visent les profils rapides et ne sont **pas** des seuils du profil universel ; les cibles
indicatives du § U3 bis et le débit de produit de 1 Mio/s (§ U8, OU-3, lecture précisée par
délégation, révisable par le propriétaire) ne le sont pas davantage ;
le débit de produit compte des octets uniques reconstruits, vérifiés et écrits sur disque, dans
une véritable réception temps réel, jamais un débit théorique, un rejeu hors ligne ou une courte
rafale (arbitrage § 3) ; les résultats négatifs sont publiés à côté des positifs.

### U6. Conditions matérielles minimales

Décidé :

1. **Au moins deux récepteurs physiques différents** : deux appareils distincts, à capteurs
   distincts, dont au moins un d'une classe obligatoire autre que RU-REF. Deux modes de capture ou
   deux distances du même appareil comptent pour UN récepteur physique (ils restent des échelons de
   l'échelle s, comme dans la séance G).
2. **Une émission commune** : au moins une émission de CU-5 est reçue par les deux récepteurs
   physiques. La réception **simultanée** (niveau N8 de `INTEROPERABILITY_PLAN.md`) est exigée pour
   la désignation ; des réceptions successives d'une même émission sont publiées sous un autre nom
   (`INTEROPERABILITY_PLAN.md` § 8, remarque sur N8).
3. **Émetteurs** : EU-REF et l'émetteur minimal (surface d'émission de 1280 × 720 pixels
   physiques à 60 Hz, § U3, arbitrage § 2 et complément du 2026-12-06), dans au moins une
   configuration déclarée au registre, chaque configuration jugée séparément (nombre minimal
   précisé par délégation, révisable par le propriétaire).
4. **Conditions déclarées** : distance et échelle s, éclairage, HDR de l'écran, tenue (main ou
   position d'usage), température, version et commit des deux côtés (fiche § 7.1).

Second récepteur physique, tranché par le propriétaire le 2026-12-06 (arbitrage § 7) : il est
volontairement hétérogène par rapport au Galaxy S24+ (EXIGENCE FERME) ; préférence pour une webcam
USB 720p d'ancienne génération (RU-W) ou un téléphone Android ancien (RU-A) ; un iPhone (RU-I) et
des lunettes connectées (RU-X) seront ensuite des cibles importantes (OBJECTIF EXPÉRIMENTAL).
Correction du propriétaire avant le gel (complément du 2026-12-06) : « Le second récepteur n'a pas
l'obligation d'être plus lent que le S24+. Il doit être hétérogène et capable de reconstruire le
même fichier à partir de la même émission, sans changement de profil ni canal retour. » ; la
démonstration du multi-débit exige un écart de performances significatif, indépendamment de
l'identité du récepteur le plus rapide (texte reçu : « multid débit », lu « multi-débit »). Aucun
critère ne suppose donc un ordre entre les deux récepteurs : l'hétérogénéité se décrit par les
fiches des deux appareils (descripteurs de l'ADR 0017 § 4.2), et l'écart de performances se juge
par un critère symétrique, fixé avant la mesure dans le protocole de l'expérience (seuil et
grandeur précisés par délégation, révisables par le propriétaire).
L'expérience simultanée demandée (un seul écran émetteur, une seule séquence optique, aucun
changement de profil en cours de réception, aucun canal de retour, deux récepteurs physiques
distincts, des débits potentiellement très différents, SHA-256 final identique, durée complète de
reconstruction mesurée, interruption et reprise sur au moins un récepteur : les neuf conditions de
l'arbitrage § 7) est décrite dans `research/reports/DEUX_RECEPTEURS_protocole.md` (même lot), qui fait
foi pour elle ; NOT RUN. Elle ne vaut qualification que si elle est conduite
sous un registre de campagne gelé (§ U9, point 5) avec un candidat et une émission de CU-5 ;
sinon ses résultats sont publiés en information (précisé par délégation, révisable par le
propriétaire). Si le matériel manque, les outils et protocoles se préparent sans inventer de
résultats (arbitrage § 7).

Reste ouvert : **quel** appareil précis, et quand il est disponible (§ U8, OU-7 reste ; DEC-09).
Tant qu'il manque, aucun candidat ne peut être désigné ; les mesures sur RU-REF seul restent en
information.

### U7. Ce qui disqualifie un candidat

Décidé. Un seul de ces faits suffit ; il est publié avec sa preuve.

1. Un fichier faux publié par un récepteur (SHA-256 différent accepté) : gravité maximale.
2. CU-5 impossible par construction : le candidat ne peut pas être émis dans le même flux que les
   types rapides.
3. Réemploi de 0xF1 ou d'un autre identifiant expérimental (V1, U1 point 4).
4. Dépendance à un canal de retour, à une négociation, à un appairage, à un acquittement ou à un
   serveur (DIR-P § 2).
5. Échec de CU-1 ou de CU-2 sur une classe obligatoire, sur une série déclarée d'avance.
6. Type universel non émissible sur la surface d'émission de l'émetteur minimal (1280 × 720 pixels
   physiques à 60 Hz, § U3, arbitrage § 2 et complément du 2026-12-06), dans la configuration
   jugée : par exemple, à M = 20, la cellule de 8 px n'a aucun bloc sur 1920 × 1080
   (CALCUL, ADR 0012 § 6 bis : D = 15 886 < 16 576) ; une surface de 1280 × 720 pixels en a 2,25 fois
   moins (CALCUL : (1920 × 1080) / (1280 × 720)), donc, sous la même géométrie, aucun bloc
   non plus (CALCUL d'ordre de grandeur ; le calcul de capacité de l'ADR 0012 n'est pas refait
   ici) : `c8:0` sous sa forme FF1-H à M = 20 tombe sous ce point. Un changement de M ou de taille
   de bloc fait un autre candidat, à mesurer comme tel. Un écran de compatibilité expérimentale
   (sous 1280 × 720, dont 640 × 480) ne disqualifie pas. Portée (précisé par délégation, révisable
   par le propriétaire) : ce point ne disqualifie le candidat que dans une configuration que le
   registre de la campagne déclare exigée (§ U3, « Configurations qualifiées séparément ») ; un
   défaut d'émissibilité dans une configuration non exigée est publié pour elle seule, sans
   élimination. Les configurations exigées pour la désignation restent ouvertes (§ U8, OU-2 reste).
7. Spécification non réimplémentable sans notre code (échec de CU-10).
8. Tenue d'un critère physique obtenue seulement en SIMULATION, en REJEU NON VALIDÉ, ou hors ligne là
   où le temps réel est exigé.
9. Tenue obtenue seulement avec une option marquée EXPÉRIMENTALE dans la chaîne de réception (par
   exemple l'égaliseur à voisinage tant qu'il l'est), sauf si cette option devient partie de la
   chaîne déclarée du récepteur de référence avant la campagne.
10. Verdict obtenu avec un seuil modifié après la mesure sans révision publiée (§ U9).

Ne disqualifient pas : un débit faible au-dessus des planchers ; un débit sous la cible indicative
de son mode (§ U3 bis) ; un coût au plus fort élevé tant que le partage définitif n'est pas fixé
(il est publié ; OU-4, arbitrage § 4) ; un échec de CU-7 (b) ; un échec sur un écran de
compatibilité expérimentale (point 6).

**Sort d'une série où une prise échoue** (décidé le 2026-12-06 par délégation du propriétaire,
révisable par lui). Une prise valide (non écartée par un contrôle écrit d'avance, § U4) qui échoue
fait échouer la série. Le candidat est alors disqualifié **sous cette forme** pour la campagne en
cours ; l'échec est publié avec la prise, sa fiche et la cause supposée, étiquetée HYPOTHÈSE tant
qu'elle n'est pas démontrée. Une seconde série du même candidat, inchangé, n'est admise que si le
registre de la campagne l'a prévue avant la première prise (nombre de prises, et règle qui combine
les deux séries, écrits d'avance, à la manière des règles « -bis » et « G répliqué » de l'ADR 0013
Rév. e) ; les deux séries sont alors publiées et jugées ensemble par cette règle, jamais la
seconde seule. Sans cette prévision, seul un candidat modifié (définition nouvelle, différence
écrite) peut être présenté à une campagne suivante ; l'échec du premier reste publié. Raison : une
série de 5 prises ne prouve qu'une borne basse de 0,549 (CU-1) ; une reprise choisie après coup
reviendrait à garder la meilleure série.

### U8. Points OU-1 à OU-7 : arbitrage du propriétaire et ce qui reste ouvert

À la rédaction des critères, sept seuils et conditions étaient laissés **OUVERTS** au propriétaire.
Il les a tranchés ou requalifiés le 2026-12-06 (arbitrage § 1 à § 7), avant le commit de gel. Le
§ U8.1 garde la question posée et la proposition antérieure (traçabilité, arbitrage § 9) ; le
§ U8.2 range l'arbitrage selon les trois statuts EXIGENCE FERME, OBJECTIF EXPÉRIMENTAL et DÉCISION
APRÈS MESURES (arbitrage § 9) ; le § U8.3 dit ce qui reste ouvert. Ce qui est tranché s'écrit
« tranché par le propriétaire le 2026-12-06 (arbitrage § n) » ; ce qui est ajouté ici pour rendre
l'arbitrage applicable est « précisé par délégation, révisable par le propriétaire » et n'est pas
de ses mots.

**Consignes de travail** (classement d'abord précisé par délégation, confirmé par le propriétaire
le 2026-12-06 (complément) : « Je confirme tes deux autres interprétations. »). L'arbitrage donne à l'impératif des consignes d'étude ou d'outillage (« Documente », « Prévois »,
« Évalue », « Compare », « Construis », « Analyse », « Développe », « Explore », « Mesure »,
« Étudie », « Vérifie », « Crée », « Prépare »). Pour chacune, le § U8.2 distingue trois choses :
l'obligation de conduire l'étude ou de préparer l'outil, demandée par le propriétaire, rangée en
EXIGENCE FERME de travail (à venir, NOT RUN tant qu'elle n'est pas faite) ; les résultats visés,
rangés en OBJECTIF EXPÉRIMENTAL ; les décisions qui en découleront, rangées en DÉCISION APRÈS
MESURES. Une étude demandée n'est donc jamais facultative, même quand son résultat n'est qu'un
objectif.

**Abandon d'une piste** (complément du 2026-12-06 : « Les travaux demandés doivent être évalués
sérieusement, mais une piste démontrée inefficace peut être abandonnée avec justification. »).
Conditions, toutes requises (précisé par délégation, révisable par le propriétaire) :

1. **Évaluation sérieuse** : la piste a été réellement conduite, selon le plan ou les critères
   écrits avant les essais quand le travail en prévoit (par exemple `REC-PART-01`, partage robuste
   et rapide ; `REC-CODES-01`, familles de codes) ; un abandon avant toute évaluation n'est pas un
   abandon au sens de cette règle, c'est un travail non fait, qui reste NOT RUN.
2. **Inefficacité démontrée** : par des résultats étiquetés (MESURE, REJEU, SIMULATION, CALCUL ou
   TEST), avec leur portée écrite ; un résultat obtenu dans un modèle ou sur une configuration ne
   démontre l'inefficacité que dans ce modèle ou cette configuration, et l'abandon le dit.
3. **Justification écrite et publiée** : rapport ou révision datée qui nomme la piste, les
   résultats, la raison et la décision ; le résultat négatif est conservé et publié avec la
   condition qui manque (arbitrage § 9 : « Conserve la traçabilité des hypothèses et des résultats
   négatifs » ; § U9, point 6).

Une piste abandonnée peut être reprise par un travail ultérieur, qui cite l'abandon et dit ce qui a
changé. La règle ne change aucun critère CU, aucun seuil ni aucun statut du § U8.2.

#### U8.1 Question posée et proposition antérieure (pour mémoire)

| # | Question posée à la rédaction | Proposition antérieure | Ce qu'en fait l'arbitrage |
|---|---|---|---|
| OU-1 | Classes de récepteurs obligatoires (RU-W, RU-N, RU-T, RU-X) et échelle minimale s de chacune | Proposition de l'audit : webcam 720p30, navigateur sans réglage, téléphone d'entrée de gamme 1080p30 | Bas d'échelle visé fixé (§ 1) ; liste des classes obligatoires non fixée |
| OU-2 | Émetteur minimal : classe, taille d'écran, cadence | Proposition de l'audit : navigateur, 1920 × 1080 à 60 Hz | Écran de 1280 × 720 à 60 Hz (§ 2), plus petit que la proposition ; complément du 2026-12-06 : défini par sa surface physique effective d'émission et ses caractéristiques optiques, fenêtre de 1280 × 720 pixels physiques sur un écran plus grand admissible, configurations qualifiées séparément |
| OU-3 | Débit de produit du type universel au-dessus du plancher de 10,67 Kio/s, par classe obligatoire | Aucune valeur proposée | Premier objectif de produit : 1 Mio/s utile soutenu sur un couple écran-caméra grand public performant (§ 3), sans mention du type universel ; lecture retenue (précisé par délégation, révisable par le propriétaire) : pas un seuil du type universel |
| OU-4 | S_max et plancher η_min de η_r | η_min = 0,25 (plancher (iv) de D-k7), S_max à fixer | Aucun ratio définitif avant les résultats physiques (§ 4) |
| OU-5 | Seuil de confort visuel de CU-12 | Aucune valeur proposée ; référence externe à consulter | Exigence de produit, liste de grandeurs, seuils après étude (§ 5) |
| OU-6 | Propriété intellectuelle de la fontaine et des codes | Avis d'un conseil, ou fontaine de repli | RaptorQ provisoire, abstraction, identification, rapport distinct (§ 6) |
| OU-7 | Quel second récepteur physique, et quand | Aucune ici ; IP10 de `INTEROPERABILITY_PLAN.md` cite une webcam Windows ou un second téléphone d'une autre gamme | Profil de l'appareil et expérience simultanée fixés (§ 7) ; appareil précis non fixé ; complément du 2026-12-06 : aucune obligation d'être plus lent que le S24+, écart de performances significatif quel que soit le plus rapide |

#### U8.2 Arbitrage rangé par statut

**OU-1. Bas d'échelle** (arbitrage § 1 ; § U1, § U3, § U3 bis).
- EXIGENCE FERME : un récepteur faible peut reconstruire intégralement le même contenu qu'un
  récepteur performant, même si cela prend beaucoup plus de temps ; aucune partie indispensable du
  fichier n'est exclusivement accessible aux récepteurs haut de gamme (§ U1, point 1). Chaque
  récepteur est documenté par la surface effective capturée, la résolution optique réelle, le
  bruit, la cadence utile, la compression, le mouvement et les capacités de calcul, et non par sa
  seule résolution nominale (§ U3 ; descripteurs de l'ADR 0017).
- OBJECTIF EXPÉRIMENTAL : bas d'échelle visé, capture effective de 640 × 360 à 15 i/s ; tableau des
  cibles indicatives de débit utile (§ U3 bis).
- DÉCISION APRÈS MESURES : classes de réception obligatoires pour la désignation et échelle s de
  chacune, fixées en référence au bas d'échelle (§ U3) ; application du plancher D_min de CU-2 à la
  classe du bas d'échelle (§ U3 bis, point 4).

**OU-2. Émetteur minimal** (arbitrage § 2 ; § U3, CU-6, § U6, § U7 point 6).
- EXIGENCE FERME : 1280 × 720 à 60 Hz (lecture retenue de « cible minimale du produit », § U3) ;
  émetteur minimal défini par sa surface physique effective d'émission et ses caractéristiques
  optiques, pas uniquement par la résolution native de l'écran ; une fenêtre de 1280 × 720 pixels
  physiques sur un écran plus grand est admissible ; les différentes configurations sont qualifiées
  séparément (complément du 2026-12-06 ; descripteurs et portée des verdicts, § U3, précisés par
  délégation, révisables par le propriétaire) ; aucun plafond architectural inutile vers Full HD,
  QHD, 4K, 8K et les fréquences élevées ; capacités d'émission distinguées des capacités de
  réception ; applications et bibliothèques adaptées à la surface disponible et à la fréquence
  réellement exploitable.
- EXIGENCE FERME de travail : prévoir une compatibilité expérimentale avec des écrans de résolution
  inférieure, notamment 640 × 480 ; prendre en compte les écrans de téléphone en portrait et en
  paysage, les fenêtres de navigateur, les vidéoprojecteurs et les écrans de dimensions
  inhabituelles (la spécification d'un candidat dit comment le type universel s'y émet, § U3).
- OBJECTIF EXPÉRIMENTAL : réception effective sur ces écrans et ces surfaces, dont 640 × 480
  (essais publiés en information, non éliminatoires, § U3).
- DÉCISION APRÈS MESURES : aucune sur la valeur. La classe et les configurations qui portent
  l'émetteur minimal se déclarent au registre de chaque campagne, et l'adaptation du type universel
  à la surface reste à écrire (§ U8.3).

**OU-3. Débit de produit** (arbitrage § 3 ; CU-2, CU-3, § U5).
- EXIGENCE FERME : le débit de produit compte des octets uniques reconstruits, vérifiés et écrits
  sur disque, dans une véritable réception temps réel ; jamais un débit théorique, un rejeu hors
  ligne ou une courte rafale (§ U5). La qualification distingue les cinq paliers que nomme
  l'arbitrage § 3 (QP-1 à QP-5, définis par l'ADR 0017).
- EXIGENCE FERME de travail : prévoir des essais de transferts complets, de reprise persistante,
  d'endurance et de consommation thermique (à venir, NOT RUN).
- OBJECTIF EXPÉRIMENTAL : « Le premier objectif de produit est un débit utile soutenu de 1 Mio/s
  sur un couple écran-caméra grand public performant » (arbitrage § 3, mots du propriétaire).
  Son rangement parmi les objectifs, et non parmi les exigences fermes de l'arbitrage § 9, d'abord
  précisé par délégation, est confirmé par le propriétaire le 2026-12-06 (complément : « Je
  confirme tes deux autres interprétations. ») ; 1 Mio/s est le premier objectif de produit et non
  une exigence bloquante. Cette lecture s'appuie sur la phrase « ne bloque
  pas une première publication expérimentale uniquement parce que ces objectifs ne sont pas encore
  atteints », qui suit les ambitions de 3, 5 et 10 Mio/s et que cette lecture étend au premier
  objectif de 1 Mio/s. Ce que chaque palier QP en exige se lit dans l'ADR 0017. Ambitions de 3, 5
  et 10 Mio/s et davantage lorsque le matériel le permet, conservées (arbitrage § 3).
- DÉCISION APRÈS MESURES : déclarer l'objectif de 1 Mio/s atteint, sur un couple nommé, au vu de
  ces essais.
- Effet sur les critères (précisé par délégation, révisable par le propriétaire) : aucun seuil de
  produit du type universel n'est fixé au-dessus du plancher D_min (CU-2) ; le débit de produit
  n'est pas un critère du profil universel (§ U5).

**OU-4. Partage entre voies robustes et rapides** (arbitrage § 4 ; § U1 point 2, CU-5, § U7).
- EXIGENCE FERME : flux universel identique pour tous les récepteurs présents, aucune négociation
  avec eux ; critères d'évaluation fixés avant les essais ; partage définitif figé seulement après
  analyse des résultats physiques ; règles d'interopérabilité du futur profil public définies
  précisément, sans empêcher inutilement l'introduction ultérieure de profils plus efficaces.
- EXIGENCE FERME de travail (plan d'évaluation et essais à venir, NOT RUN) : évaluer les
  configurations consacrant 5, 10, 15, 20, 25 et 30 % des ressources optiques aux voies robustes ;
  comparer le multiplexage temporel, l'allocation spatiale, la modulation hiérarchique binaire, les
  ondelettes lorsque leur intérêt est démontré, le multiplexage luminance et chrominance, les
  combinaisons hybrides et d'autres mécanismes de dégradation progressive ; construire une
  frontière de Pareto entre le débit du meilleur récepteur, celui du plus faible et le coût de la
  compatibilité universelle.
- OBJECTIF EXPÉRIMENTAL : les résultats de cette évaluation, c'est-à-dire la place de chaque
  mécanisme et de chaque point de la grille sur la frontière de Pareto.
- DÉCISION APRÈS MESURES : mécanisme et part définitifs ; avec eux, tout plancher de η_r et tout
  S_max.
- Effet sur les critères (précisé par délégation, révisable par le propriétaire) : la proposition
  η_min = 0,25 et la relation S ≥ s_U × (1 − NET_U / NET*) deviennent des éléments de la grille
  d'évaluation, non des seuils (CU-5). La relation est une lecture du coût en multiplexage
  temporel ; η_min = 0,25 ne correspond au point 25 % de la grille qu'en multiplexage temporel
  (CALCUL sous l'hypothèse η_r ≈ s_U), et cette correspondance reste une HYPOTHÈSE pour les autres
  mécanismes.

**OU-5. Confort et sécurité visuelle** (arbitrage § 5 ; CU-12).
- EXIGENCE FERME : le confort visuel est une exigence de produit ; une luminance globale constante
  n'est pas supposée suffire ; aucun profil présenté comme qualifié pour le grand public sans
  évaluation appropriée ; démonstrations Web à action volontaire avant le démarrage du signal
  optique, avec arrêt immédiatement accessible.
- EXIGENCE FERME de travail (à venir, NOT RUN) : analyser les critères WCAG 2.2, notamment 2.3.1,
  et les méthodes d'évaluation des scintillements et transitions lumineuses ; développer des outils
  de caractérisation des séquences affichées (luminance globale et locale, fréquence et amplitude
  des transitions, surface des flashs, rouge saturé, stabilité photométrique, fréquence réelle de
  rafraîchissement) ; explorer les modulations à densité constante, les contraintes de transition
  spatiale et temporelle et la répartition des variations lumineuses ; mesurer les compromis entre
  débit, contraste optique, robustesse et confort.
- OBJECTIF EXPÉRIMENTAL : les résultats de ces travaux, c'est-à-dire la caractérisation publiée
  des séquences de chaque candidat et les compromis chiffrés entre débit, contraste optique,
  robustesse et confort.
- DÉCISION APRÈS MESURES : seuils chiffrés d'acceptation de CU-12 et méthode de mesure sur l'écran
  physique.

**OU-6. Propriété intellectuelle et indépendance de RaptorQ** (arbitrage § 6 ; § U1 point 3,
CU-13).
- Tranché, à titre provisoire : RaptorQ est conservé pour le développement et les bancs actuels.
- EXIGENCE FERME : RaptorQ ne devient pas une dépendance architecturale irréversible ; abstraction
  du moteur de codage et de reconstruction ; identification explicite des familles de codes dans
  les futurs formats (mécanisme : ADR 0017) ; une bibliothèque open source n'implique pas à elle
  seule la liberté d'exploitation des brevets.
- EXIGENCE FERME de travail : étudier les déclarations officielles (RFC 6330, IPR n° 2554,
  IPR n° 1958) et vérifier les familles de brevets, leur statut, leur portée et les conditions de
  licence applicables, notamment sur smartphone, dans un rapport de propriété intellectuelle
  distinct (`research/reports/PI_codes_de_reconstruction.md`, même lot, présence à vérifier au commit),
  dont les conclusions documentaires ne sont pas une expertise juridique ; créer l'abstraction du
  moteur dans le code (à venir, NOT RUN) ; étudier et comparer les familles de codes (CU-13), à
  venir, NOT RUN.
- OBJECTIF EXPÉRIMENTAL : les résultats de cette comparaison, en débit utile, taux de redondance,
  complexité, mémoire, accès disque et comportement de fin de transfert.
- DÉCISION APRÈS MESURES : choix normatif d'un code obligatoire dans le futur profil public, selon
  les performances, l'interopérabilité et la situation juridique.

**OU-7. Second récepteur physique** (arbitrage § 7 et complément du 2026-12-06 ; § U3, § U6).
- EXIGENCE FERME : second récepteur volontairement hétérogène par rapport au Galaxy S24+, sans
  obligation d'être plus lent que lui ; capable de reconstruire le même fichier à partir de la
  même émission, sans changement de profil ni canal de retour ; la démonstration du multi-débit
  exige un écart de performances significatif, indépendamment de l'identité du récepteur le plus
  rapide (complément du 2026-12-06, § U6). Grandeur et seuil de cet écart : précisés par
  délégation, révisables par le propriétaire, fixés avant la mesure dans
  `research/reports/DEUX_RECEPTEURS_protocole.md` (condition C-8).
- EXIGENCE FERME de travail : préparer l'expérience simultanée, décrite dans
  `research/reports/DEUX_RECEPTEURS_protocole.md` ; préparer la réception sur ordinateur par webcam
  (« RX Desktop pour webcam », arbitrage § 7), à venir, NOT RUN ; si le matériel manque, préparer
  les outils et protocoles sans inventer de résultats.
- Préférence du propriétaire, qui oriente le choix sans être une exigence : webcam USB 720p
  d'ancienne génération (RU-W) ou téléphone Android ancien (RU-A).
- OBJECTIF EXPÉRIMENTAL : démontrer que le même flux optique universel permet à deux appareils de
  capacités très différentes de reconstruire intégralement le même fichier (objectif prioritaire,
  arbitrage § 7) ; l'écart de performances effectivement mesuré entre les deux, quel que soit le
  plus rapide ; puis iPhone et lunettes connectées ; progresser vers l'interopérabilité de PC à
  PC et de téléphone à PC.
- DÉCISION APRÈS MESURES : aucune sur le profil de l'appareil ; le choix précis dépend du matériel
  disponible (§ U8.3).

#### U8.3 Ce qui reste ouvert

Chacun se ferme par une révision datée de cet ADR (§ U9, point 4), **avant** la première prise de
la campagne qui le lit ; cette révision s'appuie sur les pièces de la colonne « Ce qui le
fermera » (registre de campagne, spécification, protocole, rapport, mesures), qui ne ferment
jamais un point à elles seules. Une mesure faite tant qu'il est ouvert est publiée « en
information » et ne peut servir à désigner.

| # | Objet qui reste ouvert | Pourquoi | Ce qui le fermera | Qui |
|---|---|---|---|---|
| OU-1 reste | Classes de réception obligatoires et échelle s de chacune, en référence au bas d'échelle de 640 × 360 à 15 i/s ; application du plancher D_min de CU-2 à la classe du bas d'échelle (§ U3 bis, point 4) | Le bas d'échelle est un objectif expérimental ; aucune mesure sur un récepteur autre que RU-REF ; tension possible entre la cible de 10 Kio/s et D_min | Révision datée qui nomme les classes, leur échelle s et leurs descripteurs (ADR 0017), au vu de la séance G et de l'expérience à deux récepteurs, et qui dit si D_min s'applique au bas d'échelle | propriétaire, sur proposition de l'équipe |
| OU-2 reste | Classe ou classes, et configurations (écran natif, fenêtre sur un écran plus grand), qui portent l'émetteur minimal dans la campagne ; façon dont le type universel s'adapte à la surface (portrait, fenêtre, dimensions inhabituelles) | Aucun émetteur Web, Android ni vidéoprojecteur essayé ; géométrie normative (§ U1, point 3) à concilier avec l'adaptation à la surface | Révision datée qui nomme la ou les classes et la ou les configurations exigées pour la désignation (décrites par les descripteurs de l'ADR 0017) et renvoie à la spécification du candidat pour l'adaptation à la surface ; le registre de chaque campagne déclare ensuite la classe et les configurations utilisées, et celles qui sont exigées (§ U3) | équipe, révisable par le propriétaire |
| OU-3 reste | Couple écran-caméra de référence et conditions des essais du débit de produit (fichiers, durée, endurance, thermique) | Hors critères du profil universel ; aucun essai de ce type | Révision datée qui nomme le couple de référence et renvoie au protocole d'essais du débit de produit et au palier QP de l'ADR 0017 concerné | propriétaire, sur proposition de l'équipe |
| OU-4 reste | Partage définitif : mécanisme et part du flux pour les voies robustes ; tout plancher de η_r ou tout S_max | L'arbitrage § 4 le renvoie après les résultats physiques | Révision datée qui consigne la décision, au vu du plan d'évaluation (critères fixés avant les essais), des essais physiques sur la grille de 5 à 30 % et de la frontière de Pareto publiée | propriétaire |
| OU-5 reste | Seuils chiffrés de confort (CU-12) et méthode de mesure sur l'écran physique | Analyse WCAG 2.2 et outils de caractérisation à venir ; aucune référence consultée ici | Révision datée qui écrit la méthode et les seuils, au vu de l'étude de confort (références citées avec leur date de consultation), des outils et des mesures | propriétaire, avec un avis compétent |
| OU-6 reste | Conclusion juridique et choix normatif du code obligatoire (levée de CU-13) | Question juridique ; comparaison des familles à venir | Révision datée qui consigne la levée de CU-13 et le choix, au vu du rapport de propriété intellectuelle (documentaire), de la comparaison des familles et de l'avis d'un conseil | propriétaire, avec un conseil |
| OU-7 reste | Appareil précis du second récepteur, et date de disponibilité | Matériel du propriétaire (achat ou prêt) ; DEC-09 | Révision datée qui nomme l'appareil disponible, sa classe et ses descripteurs (ADR 0017) ; le registre de la campagne le reprend | propriétaire |

### U9. Règle de gel

1. **Date du gel** : 2026-12-06. Le texte de référence est celui du commit qui ajoute ce fichier.
   Les règles reprises par renvoi (ADR 0013 : D1, D2.2, D-k1, D-k2, D-k5, D-k6, D-k7, M11, Rév. e
   point 1, Rév. j D1 ; ADR 0012 : critère (e) du § 6 bis et précisions du lot A5) le sont dans
   leur texte à ce même commit (lisible par `git show <commit>:<chemin>`). Le registre de chaque
   campagne inscrit ce commit et le SHA-256 des ADR 0012, 0013 et 0015 à ce commit. Une révision
   postérieure des ADR 0012 ou 0013 ne change pas ces critères ; elle ne s'applique au profil
   universel que par une révision de cet ADR, soumise aux points 2 à 4.
2. **Avant toute mesure de qualification** (première prise d'un registre de campagne du profil
   universel), les critères peuvent être amendés, toujours par une révision datée et motivée ajoutée
   en fin de fichier ; le texte d'origine n'est jamais réécrit.
3. **Après une mesure**, toute modification d'un critère, d'un seuil, d'un nombre de prises ou d'une
   méthode se publie comme « Révision n (date) » avec : son motif ; la liste des mesures déjà faites
   qui lisent ce critère ; le verdict de chaque candidat avant et après. Les deux verdicts restent
   publiés. Le motif ne peut pas être le résultat que la révision change (motifs admis : erreur de
   définition, fait matériel nouveau, fermeture d'un OU) ; la révision s'applique à tous les
   candidats, jamais à un seul. Ce point assouplit la recommandation de DEC-04 (« jamais après ») :
   voir le contexte, assouplissement décidé par délégation et révisable. Il ne rouvre pas une
   disqualification prononcée sous l'ancien texte : le candidat disqualifié le reste pour la
   campagne en cours (§ U7, sort d'une série) ; le verdict « après » est publié et ne vaut que pour
   une campagne suivante.
4. **Fermeture d'un OU** : par révision datée, avant la première prise de la campagne qui le lit
   (§ U8.3, points qui restent ouverts après l'arbitrage).
5. **Registre de campagne** : avant la première prise, un registre fixe candidats, classes,
   échelles, émetteurs, fichiers et leurs SHA-256, chaîne de décodage du verdict, séries et
   contrôles d'invalidation, enregistrements sans perte dédiés (§ U4), séries de réplication
   éventuelles (§ U7) ; il est committé et figé par son SHA-256 avant la première prise, à la manière
   du registre de G (ADR 0013 D-k3 (b) : « committé avec cette révision et figé (SHA-256 des
   fichiers et du registre) »). Aucune capture d'un candidat dans sa forme jugée n'a lieu avant ce
   gel.
6. **Résultats négatifs** : publiés, avec la condition qui manque, comme pour G (ADR 0013 Rév. e).
7. **Désignation** : par un ADR séparé, seulement si tous les critères décidés sont tenus, tous les
   OU qu'ils lisent sont fermés, la condition CU-13 est levée (OU-6) et U6 est rempli. Cet ADR
   attribue les identifiants publics (jamais 0xF1). Si plusieurs candidats passent, l'ADR de
   désignation choisit sur des grandeurs publiées (D_U à la classe la plus faible, S, CU-4,
   CU-10), sans ajouter de critère éliminatoire.

## Conséquences

- La recherche reste libre : les profils expérimentaux, la séance G et les architectures de l'ADR
  0013 continuent sans contrainte ; leurs résultats entrent ici comme information, puis comme preuve
  quand une campagne de qualification les reprend.
- Les jalons I1 à I6 ne dépendent pas de cet ADR (ils livrent des profils expérimentaux étiquetés) ;
  I8 en dépend entièrement (`INDUSTRIALIZATION_ROADMAP.md`, vague V6).
- Préalables d'outillage nés de ces critères, aucun n'existe : récepteur limité au type universel en
  temps réel sur l'appareil, avec publication par type (CU-2) ; récepteurs webcam et Web ; mesure de
  coût en WebAssembly sans SIMD (CU-4) ; corpus N1, N2 et N5 du candidat et récepteur de référence
  indépendant (CU-10, CU-11) ; calcul des grandeurs de CU-12 sur les images émises ; modèle du
  carrousel à 24 arrivées avec budget d'états suffisant pour 1 Gio (CU-9) ; mesure de R_calc sur
  toute la chaîne, front compris, à un fil (CU-4).
- Études annoncées par l'arbitrage, préalables à la fermeture des points du § U8.3, à venir et
  NOT RUN : outils de caractérisation du confort visuel (arbitrage § 5) ; comparaison des familles
  de codes et abstraction du moteur de reconstruction dans le code (arbitrage § 6) ; plan
  d'évaluation du partage robuste et rapide avec frontière de Pareto (arbitrage § 4) ; réception
  sur ordinateur par webcam (arbitrage § 7) ; essais du débit de produit (transferts complets,
  reprise persistante, endurance, thermique, arbitrage § 3).
- `c8:0` sous sa forme FF1-H à M = 20 n'est pas émissible sur l'émetteur minimal de 1280 × 720
  (§ U7, point 6, CALCUL d'ordre de grandeur) ; un candidat à cellule de 8 px demandera une autre
  géométrie, à mesurer comme un autre candidat.
- La qualification exige le propriétaire : présence en séance, matériel (OU-7 reste), décisions
  qui restent ouvertes au § U8.3.
- Aucune publication de binaire n'est décidée ni préparée ici : l'arbitrage § 9 n'en admet pas
  avant validation des dépendances, de la sécurité et des conditions de distribution.
- P0 reste la référence fonctionnelle et, si DEC-48 est confirmée, le profil par défaut des versions
  expérimentales ; il n'est pas candidat tant qu'aucun moyen de l'émettre dans le même flux que les
  types rapides n'est spécifié (CU-5).
- Le chapitre « profil universel » de la spécification `1.0-draft` (I5) reste marqué « à venir » ;
  il peut renvoyer à cet ADR pour les critères.

## Alternatives écartées

| Alternative | Raison |
|---|---|
| Choisir les critères après les mesures (DEC-04 (b)) | Choix rétrospectif ; N8 sans référence |
| Désigner P0 maintenant | 11,3 Kio/s sur un seul téléphone ; ne cohabite pas avec les types rapides (CU-5) |
| Désigner `c8:0` maintenant | SIMULATION et mesures du labo seulement ; refusé par D-k2 au flou 0,4 en SIMULATION ; aucun bloc sur 1920 × 1080 à M = 20, donc aucun sur l'émetteur minimal de 1280 × 720 (§ U7, point 6) |
| Compter deux modes du même téléphone comme deux récepteurs | Contraire à DIR-P § 26 et au point G (« deux récepteurs de capacités différentes ») ; c'est le cas de la séance G, qui ne qualifie rien |
| Fixer maintenant un débit de produit (par exemple 100 Kio/s) | Ce serait inventer un choix de produit (OU-3) ; 100 Kio/s est un objectif de recherche des profils rapides. Après l'arbitrage § 3 : le premier objectif de produit (1 Mio/s) porte sur un couple écran-caméra grand public performant ; lecture retenue (précisé par délégation, révisable par le propriétaire) : aucun seuil de produit du type universel n'est fixé |
| Faire des cibles indicatives du § U3 bis des seuils d'admission | Arbitrage § 1 : « cibles de recherche et de qualification, pas des performances garanties » |
| Figer dès maintenant un partage entre voies robustes et rapides | Arbitrage § 4 : partage définitif seulement après analyse des résultats physiques |
| Juger le confort sur la seule luminance globale | Arbitrage § 5 : « Ne suppose pas qu'une luminance globale constante suffit à garantir la sécurité visuelle » |
| Seuil ponctuel de perte par prise | Tranché par un seul bloc d'un type rare ; D-k2 (Clopper-Pearson, nombre de blocs écrit d'avance) le remplace déjà |
| Exiger 10 prises par classe (borne basse 0,741 à 10 sur 10, CALCUL : 0,05^(1/10)) | Coût en présence du propriétaire (3,71 min de conduite par prise mesurés en C0, ADR 0013 Rév. i) ; 5 prises, comme N7, avec la borne publiée ; une révision peut l'augmenter avant toute mesure |
| Juger la compression vidéo comme critère éliminatoire dès maintenant | Le réencodage dégrade une capture par logiciel : REJEU NON VALIDÉ, hors de tout critère (D-k5) ; seule une capture directe d'une classe à source compressée, si elle devient obligatoire (OU-1), est éliminatoire |
| Reprendre tel quel le seuil d'émetteur de l'audit (§ 6.3 : aucun état sauté, ±1 rafraîchissement) | Un état sauté est un effacement couvert par la fontaine ; seuil tranché par un seul incident ; publication sans seuil propre (CU-6) |
| Reprendre « 1 Mio puis 10 Mio, 3 répétitions » de l'audit (§ 6.3) | 3 sur 3 ne prouve qu'une borne basse de 0,368 ; 5 prises de 1 Mio (CU-1), 10 Mio en réception longue (CU-3) |
| Garder η_r ≥ 0,25 de D-k7 comme seuil décidé | Fixerait la part minimale du type universel, donc une borne basse de S, choix de produit : rattaché à OU-4 ; après l'arbitrage § 4, 0,25 devient un élément de la grille d'évaluation, non un seuil (précisé par délégation, révisable par le propriétaire) ; il ne correspond au point 25 % de la grille qu'en multiplexage temporel (HYPOTHÈSE pour les autres mécanismes, CU-5) |

## Ce qui reste NOT RUN au 2026-12-06

Toute mesure de qualification du profil universel ; séance G ; réception FF1 ou FF1-H en temps réel
sur l'appareil ; webcam, navigateur, téléphone d'entrée de gamme, lunettes ; émetteur Web et émetteur
Android ; second récepteur physique ; réception simultanée par deux appareils ; corpus de conformité
d'un candidat ; récepteur de référence indépendant d'un candidat ; caractérisation de confort
visuel ; examen juridique de RaptorQ (le rapport `research/reports/PI_codes_de_reconstruction.md`,
même lot, présence à vérifier au commit, en donnera des conclusions documentaires, pas une
expertise juridique) ; iPhone et réception sur
ordinateur par webcam ; expérience à deux récepteurs de `research/reports/DEUX_RECEPTEURS_protocole.md` ;
toute mesure au bas d'échelle de 640 × 360 à 15 i/s et toute émission sur l'émetteur minimal de
1280 × 720 à 60 Hz au sens de CU-6 ; comparaison des familles de codes ; abstraction du moteur de
reconstruction ; évaluation du partage sur la grille de 5 à 30 % ; essais du débit de produit.

## Historique des révisions

La Rév. j de l'ADR 0013 a reçu le 2026-12-06, après le commit de cet ADR et avant le gel du registre
de G, une précision d'application de D3 (égalité de rang) et un changement de formulation, étendu le
même jour à d'autres passages de l'ADR 0013 (préambule, corrections après relecture et tour 6,
Rév. b dont D-k3 (b), Rév. c et d), sans effet sur les règles reprises par cet ADR.

### Révision 1 (2026-12-30) : OU-2 fermé en partie, OU-1 proposé, OU-7 ouvert, tableau des candidats

**Motif** : état des points ouverts (§ U9, point 4), demandé par l'ADR 0023 (§ 8, lot 0). **Mesures de qualification déjà
faites** : aucune ; cette révision relève du § U9, point 2. Aucun critère CU-1 à CU-13, aucun seuil, aucun nombre de prises n'est
changé, et le texte d'origine n'est pas réécrit.

**D'où vient ce contenu.** Le propriétaire a répondu le 2026-12-30 « go pour le profil universel » à une phrase qui renvoyait aux onze
questions de l'ADR 0023 (§ 10), sans les détailler. Le pilote du projet y lit l'accord sur les recommandations ; c'est sa lecture,
révisable par le propriétaire (ADR 0023, § 13.1). Ce qui suit reprend les propositions de l'ADR 0023, § 4.2, **dans la limite des pièces
que le § U8.3 exige : rien n'est fermé sans elles**. Une mesure faite sur un point encore ouvert reste en information (§ U8.3).

**OU-1, classes de réception obligatoires : PROPOSÉ, non fermé.** Liste proposée :

| Classe | Appareil | Rôle proposé |
|---|---|---|
| RU-REF | Galaxy S24+ | obligatoire |
| RU-I | iPhone du propriétaire | obligatoire |
| RU-W | webcam USB 720p, **à acquérir** | obligatoire |
| RU-W, webcam intégrée du portable | présente | en information ; elle devient obligatoire si l'achat est refusé (ADR 0023, § 7.1) |
| RU-N, RU-T, RU-A, RU-X | | non obligatoires |

Deux conditions de cet ADR ne sont pas tenues :

1. **la décision vient avant les mesures.** Le § U8.2 range les classes obligatoires en « DÉCISION APRÈS MESURES », et le § U8.3 demande
   une révision « au vu de la séance G et de l'expérience à deux récepteurs ». La seconde (`QUAL-2RX-02`) est NOT RUN ;
2. **le bas d'échelle est relevé sans mesure.** Le § U3 veut, pour un bas plus haut que 640 × 360 à 15 images par seconde, la raison « et
   les mesures qui la motivent ». La raison est un CALCUL (ci-dessous) ; il n'y a pas de mesure.

Il manque en outre l'échelle s et les descripteurs de chaque classe (ADR 0017), que le § U8.3 exige et qui attendent l'inventaire PU-0.
OU-1 se ferme par une révision datée, après l'expérience à deux récepteurs et PU-0, avant la première prise de la campagne.

Contenu de la proposition :

- L'échec d'une seule classe obligatoire disqualifierait le candidat (§ U7, point 5). Une classe autre que RU-REF y figure, comme
  l'exige le § U3.
- **Bas d'échelle.** La capture de 640 × 360 à 15 images par seconde reste un OBJECTIF EXPÉRIMENTAL : publiée en information, elle
  ne serait portée par aucune classe obligatoire, et D_min ne s'y appliquerait donc pas. Le bas proposé pour la qualification est plus
  haut que le bas visé : c'est la webcam USB 720p à 30 images par seconde. Raison (CALCUL, ADR 0023, § 3) : avec des états de 50 ms, une
  caméra à 15 images par seconde ne voit jamais un quart des états, alors que D-k2 (b) n'admet que 10 % de réserve.

**OU-2, émetteur minimal : fermé pour la surface et la cadence visées, ouvert pour l'écran et ses descripteurs.** Fermé : une fenêtre de
1280 × 720 pixels physiques, à 60 Hz. Ouvert : l'écran qui la porte. Le § U8.3 veut une configuration « décrite par les descripteurs de
l'ADR 0017 » ; aucun n'est relevé (PU-0 NOT RUN). L'écran pressenti est celui de l'iMac, mais il est relevé à 59 Hz et l'émission depuis
l'iMac n'est pas encore établie (ADR 0023, § 7.1) ; à défaut, l'écran externe du portable, relevé à 75 Hz, si PU-0 lui trouve un mode à
60 Hz. Une révision datée nommera l'écran et ses descripteurs, et dira si 59 Hz convient, avant la première prise. Le verdict de CU-6
ne vaut que pour la configuration jugée (§ U3). Un écran natif de 1280 × 720 n'est pas exigé. L'adaptation du type universel à la
surface (portrait, fenêtre, dimensions inhabituelles) est celle de la spécification du candidat (`docs/spec/1.0/16-universal-profile.md`,
section 16.5), provisoire. Décision de l'équipe, révisable par le propriétaire.

**OU-7, second récepteur : non fermé.** La classe est choisie (RU-W, webcam USB 720p, préférence écrite du propriétaire), mais
l'appareil n'est pas acheté : ni modèle, ni date, ni descripteurs. L'achat est une action du propriétaire, non faite au 2026-12-30.
Une révision datée nommera l'appareil. L'iPhone, disponible, sert à l'expérience à deux récepteurs sur le signal actuel
(`QUAL-2RX-02`).

**OU-3, OU-4, OU-5 et OU-6 : inchangés.** Les parts de 4, 6 et 9 états universels sur 16 sont acceptées à titre provisoire ; OU-4 se
ferme après les mesures.

**Tableau des candidats** (contexte et § U2), mis à jour au 2026-12-30. Les lignes du 2026-12-06 restent lisibles à leur place.
Toutes ces preuves sont **en information** : aucune n'a été obtenue sous un registre gelé, ni sous la forme du candidat.

| Candidat | Définition écrite | Meilleure preuve disponible | Étiquette | Ce qui manque |
|---|---|---|---|---|
| **Profil universel, révision 1 (candidat)** : `c8:0`, `c6:0` ou `c4:0` selon la trame, avec `c2:3`, `c2:2` et `c4:3` | ADR 0023, § 3 et § 5 ; spécification, section 16 | débit du type universel d'au moins 10,89 Kio/s par construction de la règle | CALCUL | toute réception ; tous les critères physiques |
| dont `c8:0`, grandes trames | la même | forme FF1-H : 512 Kio reconstruits 4 fois sur 4 en temps réel sur le S24+, au seul type `c8:0` ; au plus 5 blocs perdus sur 783 au seuil de pureté 0,70 (`research/reports/I_seance.md`) | MESURE, en information | les autres récepteurs ; un registre gelé |
| dont `c6:0`, trames moyennes | la même | forme FF1-H : 1 Mio reconstruit une fois par une webcam, au seul type `c6:0` ; pertes de 4,0 à 15,5 % des blocs vus selon la série, pour une limite de 2 % (`research/reports/SEANCE_webcam_2026-12-13.md` ; ADR 0023, § 4.3) | MESURE, en information | une admission D-k2 ; un module autre que 20 |
| dont `c4:0`, petites trames | la même | aucun bloc lu par une webcam, sur 105, devant une trame de 2938 × 1344 | MESURE, en information, défavorable | tout essai sur 1280 × 720 |
| Signal publié tel quel (`c6:0` à 5 états sur 16) | FF1-H | 2,84 Kio/s sur 1280 × 720, sous D_min | CALCUL | écarté par l'ADR 0023, § 2.1 |
| P0 | inchangée | inchangée ; ne cohabite pas avec les types rapides (CU-5) | MESURE | écarté par l'ADR 0023, § 2.1 |

**Conclusion inchangée : aucun candidat n'est démontré.**
