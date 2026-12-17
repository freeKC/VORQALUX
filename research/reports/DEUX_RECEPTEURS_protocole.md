# Deux récepteurs physiques simultanés sur une même émission : protocole préenregistré

Date : 2026-12-06. Lot ARB-1. **Protocole écrit avant toute mesure : rien n'est exécuté (NOT RUN),
aucun résultat n'est rapporté ici.** Source principale : arbitrage du propriétaire du 2026-12-06
(`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`, cité « arbitrage § n »), § 7, et son
complément reçu le même jour avant le gel (même fichier, dernière section, cité « complément du
2026-12-06 » ; porté par le lot ARB-2 : § 1.1, § 1.3, § 2.1, § 2.4, § 3.5, § 4.2, § 5.0, § 5.3,
§ 5.4, § 6, § 8) ; directive
du 2026-12-05, point G (`docs/DIRECTIVE_2026-12-05.md`). Autres textes lus : directive produit du
2026-12-06 (§ 2, § 10, § 24, § 26), ADR 0013 (D10, révision après C0 : D-k1 à D-k7, Rév. e),
ADR 0015 (révisé dans ce lot), `docs/product/INTEROPERABILITY_PLAN.md` (N6, N8, § 7),
`research/reports/MULTIRECEPTEURS_preuves.md`, `research/lab/docs/SEANCE_G.md`,
`research/reports/G_seance_mode_emploi.md`, `research/reports/FF1_L8_android.md`,
`research/reports/FF1_L8_banc_S24.md`, `docs/backlog.csv`, et l'audit work/i0/recherche_plateformes_natives.md
(hors dépôt) pour la capture par webcam sous Windows. Les ADR 0015 et 0017 et le backlog sont
révisés dans ce même lot : en cas d'écart, ils font foi et ce protocole s'aligne sur eux.

Étiquettes : **MESURE** (physique), **REJEU** (recalcul hors ligne sur une capture réelle),
**SIMULATION**, **CALCUL** (arithmétique écrite à côté), **TEST** (test automatisé ou contrôle
d'outil), **HYPOTHÈSE**, **NOT RUN**. Kio/s = 1 024 octets par seconde ; 1 Mio = 1 048 576 octets.

**Qui décide quoi.** Ce que l'arbitrage tranche s'écrit « tranché par le propriétaire le 2026-12-06
(arbitrage § n) ». La définition des critères avant toute mesure est « décidée par délégation le
2026-12-06, validée par le propriétaire le même jour (arbitrage, préambule) ». Tout le reste
(programme, fichier, seuils, fenêtres, nombre de prises, contrôles) est **précisé par délégation,
révisable par le propriétaire** : ce sont des choix de l'équipe pour rendre l'arbitrage applicable,
pas ses mots.

## Lecture rapide

- **Objet** : démontrer qu'une seule émission optique, sans canal de retour ni changement de
  programme, est reconstruite intégralement, au même SHA-256, par deux récepteurs physiques
  distincts et volontairement hétérogènes qui la filment **en même temps**, avec la durée complète
  de reconstruction mesurée pour chacun et une interruption suivie d'une reprise sur au moins l'un
  d'eux (arbitrage § 7).
- **État** : jamais tenté (NOT RUN). Le second récepteur n'est pas disponible. Aucune réception
  temps réel FF1 ni FF1-H n'a jamais eu lieu devant un écran ; aucune réception par webcam n'existe
  dans le code (§ 3).
- **Différence avec la séance G** : G filme une émission avec UN téléphone, en plusieurs modes de
  capture successifs, décodés hors ligne ; elle ne peut rien dire de deux récepteurs physiques ni de
  la simultanéité (§ 1.4).
- **Signal proposé** : le programme G-C de la séance G (types mêlés, type robuste `c8:0`), émis
  avec un autre fichier que celui de G (aléatoire, 4 Mio, 16 chunks) sous un registre propre à
  l'expérience, une émission continue par prise (§ 4).
- **Ce qui manque, dans l'ordre** : journal par état sur les récepteurs ; session à types mêlés par
  le pont natif et APK reconstruit ; essai temps réel sur le téléphone ; outil d'enregistrement
  webcam ; réception sur ordinateur par webcam ; outil de conduite et d'analyse (§ 3.5). Sans le
  second récepteur, tout se fait sauf la répétition (O-7) et la séance (O-8) ; sans le téléphone
  ni le propriétaire, tout sauf l'essai sur le téléphone (O-3), O-7 et O-8.
- **Issues écrites d'avance** : « démontré en temps réel », « démontré avec au moins un décodage
  hors ligne », « non démontré », chacune suivie de « répliqué » ou non ; un repli hors ligne n'est
  jamais présenté comme une réception temps réel (§ 6).

## 1. Objectif et énoncé à démontrer

### 1.1 Les mots du propriétaire

Arbitrage § 7 (texte du propriétaire, tranché le 2026-12-06) : « Le second récepteur doit être
volontairement hétérogène par rapport au Galaxy S24+. » ; « L'objectif prioritaire est de démontrer
que le même flux optique universel permet à deux appareils de capacités très différentes de
reconstruire intégralement le même fichier. » ; « Prépare une expérience simultanée : » un seul
écran émetteur ; une seule séquence optique ; aucun changement de profil en cours de réception ;
aucun canal retour ; deux récepteurs physiques distincts ; des débits potentiellement très
différents ; une empreinte SHA-256 finale identique ; une mesure de la durée complète de
reconstruction ; une interruption et une reprise sur au moins un récepteur. « Si le matériel n'est
pas disponible, prépare les outils et protocoles expérimentaux sans inventer de résultats. »

Complément du 2026-12-06 (correction du propriétaire avant le gel) : « Le second récepteur n'a pas
l'obligation d'être plus lent que le S24+. Il doit être hétérogène et capable de reconstruire le
même fichier à partir de la même émission, sans changement de profil ni canal retour. La
démonstration du multid débit exige un écart de performances significatif, indépendamment de
l'identité du récepteur le plus rapide. » (« multid débit » : texte reçu, lu « multi-débit ».)
Aucune règle de ce protocole ne suppose donc que RX-2 soit le plus lent : les rôles qui dépendent
de la vitesse (récepteur interrompu, intervalle le plus court de C-3, sens du rapport de C-8) se
fixent sur ce qui est observé pendant la prise, et l'ordre de départ sur ce qui est mesuré à la
répétition O-7 (§ 5.4), quel que soit le récepteur le plus rapide.

Arbitrage § 1 : « L'exigence fondamentale est qu'un récepteur faible puisse reconstruire
intégralement le même contenu qu'un récepteur performant, même si cela prend beaucoup plus de
temps. » Arbitrage § 4 : « Le flux universel doit rester identique pour tous les récepteurs
présents. Il ne doit exister aucune négociation avec eux. »

Directive du 2026-12-05, point G : « démontrer physiquement qu'un même signal optique, diffusé sans
changement de profil et sans canal retour, permet à deux récepteurs de capacités différentes de
reconstruire intégralement le même fichier à des débits différents » ; « Le rejeu et la réduction
synthétique de résolution […] ne remplacent pas cette validation physique. » Point F : « Le décodage
hors ligne ne peut pas constituer notre validation finale. »

### 1.2 Énoncé opérationnel (précisé par délégation, révisable par le propriétaire)

Pour UNE émission (un processus émetteur, une étiquette, un programme, un fichier, aucun
redémarrage ni commande entre le premier verrouillage du premier récepteur et la dernière
vérification), deux récepteurs physiques distincts, RX-REF (Galaxy S24+) et RX-2 (second
récepteur), qui ne reçoivent de l'émetteur que la lumière de l'écran et qui la filment pendant un
intervalle commun établi par les compteurs d'états (§ 4.4) :

1. reconstruisent chacun le fichier, SHA-256 identique à celui du registre de l'expérience ;
2. publient chacun la durée complète de reconstruction (§ 6.4) ;
3. l'un d'eux au moins (celui qui n'a pas fini quand l'autre finit, quel qu'il soit, § 5.4) est
   interrompu, processus arrêté, puis relancé, et finit sans perdre un bloc vérifié.

« Flux optique universel » : **aucun profil universel n'est désigné** (ADR 0015). Le signal employé
est un programme expérimental FF1-H (§ 4.1). Une réussite montre la propriété pour ce programme ;
elle ne désigne ni ne qualifie aucun candidat (désignation par un ADR séparé, ADR 0015 § U9,
point 7 ; paliers de qualification QP-1 à QP-5 de l'ADR 0017, qui fixe seul la contribution d'un
tel résultat à un palier).

### 1.3 Statut des éléments (arbitrage § 9)

| Élément | Statut | Origine |
|---|---|---|
| Un écran, une séquence, aucun changement de profil, aucun canal de retour, deux récepteurs physiques distincts, SHA-256 identique, durée mesurée, interruption et reprise sur au moins un récepteur ; second récepteur volontairement hétérogène par rapport au Galaxy S24+, sans obligation d'être plus lent que lui, capable de reconstruire le même fichier à partir de la même émission, sans changement de profil ni canal de retour | EXIGENCE FERME pour cette expérience | tranché par le propriétaire le 2026-12-06 (arbitrage § 7 ; complément du 2026-12-06 ; ADR 0015 § U6) |
| Reconstruction intégrale par le récepteur faible, même lentement ; flux identique pour tous, sans négociation | EXIGENCE FERME | tranché par le propriétaire le 2026-12-06 (arbitrage § 1 et § 4) |
| Débits très différents entre les deux récepteurs | OBJECTIF EXPÉRIMENTAL : « potentiellement », mesuré et publié. La démonstration du multi-débit exige un écart de performances significatif, indépendamment de l'identité du récepteur le plus rapide (EXIGENCE FERME pour toute revendication du multi-débit, complément du 2026-12-06) : la mention « à débits différents » est soumise à la condition C-8 (§ 6.1), symétrique. Le classement de l'écart effectivement obtenu en OBJECTIF EXPÉRIMENTAL, la grandeur et le seuil de C-8 sont précisés par délégation, révisables par le propriétaire | arbitrage § 7 ; complément du 2026-12-06 ; directive du 2026-12-05, point G |
| Nature du second récepteur : webcam USB 720p d'ancienne génération ou téléphone Android ancien ; ensuite iPhone et lunettes connectées | préférence tranchée par le propriétaire le 2026-12-06 (arbitrage § 7) ; modèle exact : nommé au registre quand il sera disponible | arbitrage § 7 ; ADR 0015 (second récepteur physique) |
| Part des ressources optiques donnée aux voies robustes | DÉCISION APRÈS MESURES ; cette expérience n'en fige aucune | arbitrage § 4 ; ADR 0015 |
| Cibles indicatives de débit utile par mode de capture, débit de produit | renvoi à l'ADR 0015, qui fait foi pour leur statut ; aucune n'est un critère de cette expérience | arbitrage § 1 et § 3 |
| Critères fixés avant la mesure | principe décidé par délégation le 2026-12-06, validé par le propriétaire le même jour (arbitrage, préambule) | § 6 ci-dessous |
| Programme, fichier, T_max, fenêtre d'interruption, ordre de départ et marge de durée (§ 5.4), rapports C-2 et C-8, nombre de prises, contrôles | précisés par délégation, révisables par le propriétaire ; figés au registre de l'expérience avant la première prise | § 4 à § 6 |

### 1.4 Ce que la séance G prouve et ce qu'elle ne prouve pas

La séance G (outils : `research/lab/docs/SEANCE_G.md` ; conduite : `research/reports/G_seance_mode_emploi.md` ;
critère : ADR 0013, Rév. e) est en préparation, NOT RUN.

| Point | Séance G | Cette expérience |
|---|---|---|
| Appareils | un seul : Galaxy S24+ tenu à la main | deux appareils distincts, à capteurs distincts |
| Ce qui varie entre « récepteurs » | le mode de capture (3840 × 2160 à 640 × 360) et la distance, même capteur, même optique, même traitement d'image, même processeur | capteur, optique, compression, cadence, calcul, tenue : tout ce qu'énumère l'arbitrage § 1 |
| Simultanéité | non : prises successives sur une émission continue | oui : intervalle commun établi par les compteurs d'états |
| Décodage | hors ligne sur PC, à froid, après la séance | temps réel sur chaque appareil (issue visée) ; hors ligne seulement en repli, publié comme tel |
| Interruption et reprise | aucune (une reprise « -bis » est une nouvelle prise, pas une reprise de magasin) | processus arrêté puis relancé sur au moins un récepteur, magasin persistant |
| Durée de reconstruction | durée de capture jusqu'au fichier complet, hors ligne | durée complète, du départ du récepteur à la vérification relue sur disque, sur l'appareil (§ 6.4) |
| Grandeur de verdict | admissions D-k2, D(r) et P en NET D5 (CALCUL conditionné), SHA-256 | SHA-256 et durées ; NET D5 en information seulement |
| Conclusion permise | « G démontré hors ligne : un appareil (Galaxy S24+) […] en séquence » ; jamais « deux récepteurs », « simultanés », « temps réel » (ADR 0013, Rév. e) | issues du § 6.1 |

**Si elle réussit, la séance G prouve** qu'une émission FF1-H continue porte, pour un même capteur
filmé à des échelles très différentes, de quoi reconstruire le fichier en 3840 × 2160 et
1920 × 1080 (« G démontré »), et en E1, E3 et E4 si la plage large est démontrée, avec les types
autres que le plus dense (`c2:2,c4:3,c8:0` pour G-C), qui reconstruisent sans `c2:3` (point 5 de
la Rév. e) ; la reconstruction par `c8:0` seul n'est pas un critère de G (D-k7 la vise par
conception ; les grandeurs par type de chaque prise, dont `types.csv`, la renseignent en
information). Elle mesure aussi une plage P en NET D5.
**Elle ne prouve pas** : que deux appareils différents reconstruisent (deux modes du même appareil
comptent pour UN récepteur physique, ADR 0015 § U6, point 1) ; que la réception est simultanée ;
qu'un capteur moins bon, compressé ou à cadence irrégulière lit le type robuste ; que le type le
plus robuste reconstruit seul ; que la réception tient en temps réel ; qu'un récepteur interrompu
reprend. C'est l'issue « un appareil en séquence » de `MULTIRECEPTEURS_preuves.md` § 7.2, qui y
est décrite comme une preuve de principe du signal, « pas une réponse à Q1 ».

**Ce que G apporte à ce protocole** : le programme G-C et sa tenue, figés par registre, des outils
d'émission continue éprouvés contre des doublures (TEST), et un point de comparaison. Le fichier
n'est pas celui de G : G-C y émet `gC_512k.bin` (2 chunks), et les outils d'émission de G refusent
un fichier dont le SHA-256 diffère de leur registre (code 2, `G_seance_mode_emploi.md` § 1) ; cette
expérience émet un fichier de 4 Mio (16 chunks, § 4.2) sous un registre qui lui est propre (O-6).
Le nombre de chunks et le comportement du carrousel diffèrent donc : la comparaison avec G se fait
par type (admissions, blocs, pertes, échelle), en information, jamais sur les durées. La prise
GC-E4 (1280 × 720, de près, échelle E4 = 0,317) filme le même programme à une échelle voisine de
celle d'une webcam 720p cadrée sur tout l'écran (environ 0,34, CALCUL du § 2.2) : la comparaison
par type sépare, en information, l'effet de l'appareil de celui de l'échelle.

### 1.5 Place dans les autres documents

Cette expérience est le niveau N8 « simultané » (`INTEROPERABILITY_PLAN.md` § 2 et § 5 ; essai
Q-N8-02, NOT RUN) ; l'issue « deux récepteurs physiques simultanés » de
`MULTIRECEPTEURS_preuves.md` § 7.2 ; ce que l'ADR 0013 (D10) appelle « G+ (simultané) », resté
NOT RUN. Au backlog, ce protocole est la ligne QUAL-2RX-00 et l'expérience la ligne QUAL-2RX-02
(dépend de QUAL-2RX-00, de QUAL-2RX-01, second récepteur, et de IND-I2-07, outils de l'expérience).
La ligne QUAL-I8-01 est un essai N8 ultérieur, avec le profil universel désigné, qui suit
QUAL-2RX-02 et ne se confond pas avec elle. L'ADR 0015 (§ U6, point 2) exige une réception simultanée par deux récepteurs physiques
pour toute désignation du profil universel ; une campagne de qualification de l'ADR 0015 a son
propre registre et ses propres séries (§ U9, point 5) : ce protocole ne la remplace pas.

## 2. Matériel

### 2.1 Récepteur de référence RX-REF : Galaxy S24+

Classe RU-REF (ADR 0015 § U3). Tenu à la main, en paysage, sans support (D-k1). En réception temps
réel FF1, l'application ne filme qu'en 3840 × 2160 à 30 i/s et refuse toute caméra qui n'annonce pas
cette taille, cette cadence et la pose manuelle (`apps/android/app/src/main/java/com/vorqalux/receiver/camera/FastCameraPlan.kt`
l. 83-84 et 96-108) : RX-REF filme donc, en temps réel, en 3840 × 2160 seulement ; cela ne présume pas qu'il soit le récepteur le plus rapide, et aucune règle ne le
suppose (complément du 2026-12-06). Faits connus
(TEST sur l'appareil, `FF1_L8_banc_S24.md` § 0 et § 1, caméra arrêtée) : dix cœurs en quatre
classes ; 11,2 Gio de mémoire ; bridage installé en 2 à 3 minutes, coût du front doublé une fois
bridé ; quatre fils de front nécessaires pour tenir la cadence nominale bridé (défaut de
l'application depuis le contrôle du lot L8, `FF1_L8_android.md` § 16).

### 2.2 Second récepteur RX-2

Préférence du propriétaire (arbitrage § 7) : une webcam USB 720p d'ancienne génération ou un
téléphone Android ancien ; ensuite un iPhone et des lunettes connectées. **Aucun n'est disponible
au 2026-12-06** (ADR 0015, second récepteur physique ; backlog QUAL-2RX-01, TODO).

| Candidat | Ce que le logiciel actuel permet | Ce qu'il faut |
|---|---|---|
| Webcam USB 720p (classe RU-W de l'ADR 0015) | rien : aucune capture webcam dans le code (§ 3.2) | outil d'enregistrement et réception sur ordinateur par webcam (§ 3.5, O-4 et O-5 ; backlog IND-I2-05). Capture sous Windows : Media Foundation (énumération, Source Reader) ou WinRT `MediaCapture` ; réglage manuel de la pose selon le pilote seulement (work/i0/recherche_plateformes_natives.md (hors dépôt) § 3.7, sources marquées DOC-RECH : à relire) |
| Téléphone Android ancien (classe RU-A de l'ADR 0015) | l'application exige Android 8.0 (API 26, `apps/android/app/build.gradle.kts` l. 28) et une architecture arm64-v8a (seules arm64-v8a et x86_64 sont construites, `tools/build-android-libs.sh` l. 26) ; le mode FF1 temps réel refuse toute caméra sans 3840 × 2160 à 30 i/s ni pose manuelle (ci-dessus) ; l'application de capture du labo exige l'API 29 (`research/lab/android/app/build.gradle.kts` l. 18) et la pose manuelle seulement si une pose ou un ISO sont imposés (`research/lab/android/app/src/main/java/com/vorqalux/lab/CaptureEngine.kt` l. 395-398) | un plan de capture FF1 adapté (autres tailles, pose automatique) ; un téléphone 32 bits seulement est exclu sans nouvelle construction |
| iPhone (classe RU-I) | rien : aucun code iOS (`apps/` ne contient que `android`, `cli`, `desktop`) | cible ultérieure (arbitrage § 7) |
| Lunettes connectées (classe RU-X) | rien | cible ultérieure (arbitrage § 7) |

Ordre d'outillage proposé (précisé par délégation, révisable par le propriétaire) : la voie webcam
d'abord, parce que l'arbitrage § 7 demande aussi de préparer la réception sur ordinateur par webcam
« afin de faciliter cette validation et de progresser vers l'interopérabilité PC vers PC et
smartphone vers PC ». Le choix de l'appareil reste celui du propriétaire quand il sera disponible.

Une webcam intégrée à l'ordinateur émetteur ne peut pas filmer son propre écran : elle ne sert, au
mieux, qu'à éprouver l'outil de capture (TEST), jamais de récepteur.

**Échelle attendue d'une webcam 720p (CALCUL, ordre de grandeur, à remplacer par la mesure).**
L'écran émetteur fait 3200 × 2000 (format 16:10) ; dans une image 1280 × 720 (16:9), c'est la
hauteur qui limite : écran sur 95 % de la hauteur, s = 0,95 × 720 / 2000 = 0,342 pixel de mode par
pixel d'écran (entre E3 = 0,475 et E4 = 0,317 de l'échelle du registre de G). Rapport avec RX-REF
cadré à 0,95 : 0,95 / 0,342 = 2,78. Cellules vues : 8 px → 2,74 px capteur ; 4 px → 1,37 ; 2 px →
0,68.

### 2.3 Fiche à remplir pour chaque récepteur

Les champs suivent les dimensions que l'arbitrage § 1 demande de documenter (« La résolution
nominale ne suffit pas à caractériser un récepteur ») ; **les noms, définitions et unités qui font
foi sont ceux des descripteurs des classes de capacités de réception (domaine DN-6) de l'ADR 0017** :
si l'ADR 0017 nomme ou découpe autrement, la fiche le suit. Chaque prise remplit en outre la fiche
de `INTEROPERABILITY_PLAN.md` § 7.1. Un champ inconnu s'écrit « inconnu », jamais estimé sans le
dire. Chaque valeur se déclare **mesurée** (avec sa méthode) ou **nominale** (annoncée par le
système) ; seule une valeur mesurée sert à juger un critère (ADR 0017 § 4). La colonne
« Mesuré / nominal » et les méthodes ci-dessous sont précisées par délégation, révisables par le
propriétaire ; les méthodes de mesure de l'ADR 0017 restent à écrire (NOT RUN) et, une fois
écrites, remplacent celles-ci.

| Champ | Méthode de relevé | Mesuré / nominal | RX-REF (état au 2026-12-06) | RX-2 |
|---|---|---|---|---|
| Identité (champ ajouté, hors descripteurs de l'ADR 0017) | modèle, système et version, pilote ou micrologiciel, interface (USB 2 ou 3) ; jamais de numéro de série | déclaré | Galaxy S24+, Android, application `com.vorqalux.receiver` | inconnu |
| Résolution nominale | mode demandé ET obtenu (Camera2, type de média de la source, `meta.json`) | nominal (demandé), mesuré (obtenu, lu dans les images) | temps réel : 3840 × 2160 à 30 i/s seulement ; capture du labo : 3840 × 2160 à 640 × 360 annoncés (960 × 540 non offert) | inconnu |
| Surface effective capturée | échelle s médiane et étendue par prise, lue par le front du produit (lecture d'échelle du cadrage de G), part de l'image couverte par l'écran, quatre marqueurs vus ou non | mesuré, méthode citée | à relever à chaque prise (cadrage visé 0,93 à 0,97 éq. 4K, D-k4) | à relever (environ 0,34 attendu, CALCUL ci-dessus) |
| Résolution optique réelle | information par taille de cellule sur une mire du labo filmée à la même échelle, ou sur un enregistrement sans perte dédié (ADR 0015 § U4) ; prise hors série | mesuré, méthode citée | inconnu pour FF1-H (séance G NOT RUN) | inconnu |
| Bruit | rapport signal sur bruit par classe de cellule, même mire | mesuré, méthode citée | inconnu à cette échelle | inconnu |
| Cadence utile | images distinctes par seconde d'horloge capteur, images perdues et dupliquées, régularité des horodatages | mesuré (la cadence demandée est nominale) | 30 i/s demandés ; tenue avec aperçu actif : NOT RUN (`FF1_L8_android.md` § 12.2) | inconnu ; horodatage par la source sous Windows : NON VÉRIFIÉ |
| Compression | format du flux (YUV brut, MJPEG, H.264…), débit binaire si connu | nominal (format annoncé), mesuré (débit binaire relevé) | aucune : plan Y de YUV_420_888 | inconnu (MJPEG probable en 720p à 30 i/s : HYPOTHÈSE à vérifier) |
| Mouvement (tenue, flou de bougé, obturateur déroulant, ADR 0017 § 4.2) | tenue (main ou support), vitesse du centre et étendue d'échelle par prise (D-k1) ; obturation déroulante si connue ; pose manuelle possible ou non, pose et gain réels (la pose et le gain sont un champ ajouté, hors descripteurs de l'ADR 0017) | tenue déclarée ; vitesse, étendue, pose et gain mesurés quand le flux les donne, sinon nominaux | à la main ; pose manuelle 8 ms, ISO 110 par défaut (`FF1_L8_android.md` § 12.2) | position d'usage, déclarée (ADR 0015 § U4) ; pose inconnue, automatique probable (HYPOTHÈSE) |
| Capacités de calcul | processeur, cœurs, fréquences, mémoire ; images traitées par seconde par toute la chaîne de réception (grandeur R_calc de l'ADR 0015, CU-4) ; état thermique début et fin | matériel nominal ; R_calc et état thermique mesurés | voir § 2.1 ; R_calc FF1-H : NOT RUN | inconnu (celles de l'ordinateur qui reçoit) |

### 2.4 Émetteur

Émetteur de référence (classe EU-REF de l'ADR 0015) : Windows, rendu wgpu DX12, écran 3200 × 2000.
Les outils de la séance G exigent 120 Hz et contrôlent la cadence d'états (`research/lab/docs/SEANCE_G.md`,
« Relecture du lot G0 ») : même exigence ici. PC sur secteur, HDR coupé, session Windows ouverte
(verrouillée, la machine est plusieurs fois plus lente), aucune construction ni aucun calcul de fond
pendant la séance. L'émetteur minimal tranché par le propriétaire (1280 × 720 à 60 Hz,
arbitrage § 2 ; défini par sa surface physique effective d'émission, écran natif ou fenêtre de
1280 × 720 pixels physiques sur un écran plus grand, complément du 2026-12-06 ; ADR 0015) n'est pas
employé ici : le programme G-C n'y est pas émissible tel quel (à
M = 20, la cellule de 8 px n'a aucun bloc sur 1920 × 1080, CALCUL cité par l'ADR 0015 § U7, point 6 ;
a fortiori sur 1280 × 720, non recalculé ici). Une variante à l'émetteur minimal est une expérience
distincte, à écrire, une par configuration (les configurations sont qualifiées séparément,
complément du 2026-12-06).

### 2.5 Disponible au 2026-12-06

| Élément | État |
|---|---|
| Émetteur FF1-H continu, journal par état | existe (outils de G testés contre des doublures, TEST ; vrai émetteur en émission continue : NOT RUN) |
| Galaxy S24+ | disponible quand le propriétaire le branche (tenu à la main) |
| Second récepteur | **absent** |
| Réception temps réel FF1-H sur le téléphone devant un écran | **jamais faite** (§ 3.2) |
| Réception par webcam | **n'existe pas** (§ 3.2) |
| Décodage hors ligne d'un jeu `vqlab-capture-1`, reprise de magasin | existe (`vorqalux fast-decode`, § 3.2) |

## 3. Ce qui manque dans le logiciel (vérifié dans le code)

### 3.1 Vue d'ensemble

| Fonction | Existe | Preuve dans le code | Manque |
|---|---|---|---|
| Émission continue d'un programme FF1-H, journal par état | oui | `vorqalux-tx send … --program … --loop --duration … --txlog …` (`research/lab/docs/SEANCE_G.md` § 1, item (a)) ; journal `vorqalux-ff1-txlog-1` : une ligne `state` par état réellement présenté, avec le compteur du bandeau et les instants (`apps/desktop/src/fast_log.rs` l. 1-23) ; compteur initial tiré au hasard sans `--initial-counter` (`apps/desktop/src/fast_offscreen.rs` l. 199, chemin de la fenêtre par `apps/desktop/src/app.rs` l. 297 ; tirage : `apps/desktop/src/fast_args.rs` l. 670-678) | rien pour l'émission ; extension des outils de conduite à deux récepteurs (O-6) |
| Réception temps réel sur le téléphone | en partie | `FastSession` (`crates/ffi/src/session/fast/mod.rs` l. 1-2, l. 468-477) ; le pipeline temps réel accepte les sessions à types mêlés (`crates/fast/src/ff1/realtime.rs` l. 75-82) | essai réel devant l'écran jamais fait ; APK antérieur au lot A5 ; aucun test FF1-H par le pont natif ; aucun journal par état sur l'appareil (§ 3.2) |
| Réception sur ordinateur par webcam | **non** | seule trace : la variante `Webcam` de `SourceKind` et un commentaire qui annonce une future `WebcamSource` (`crates/phy/src/frame.rs` l. 3-4 et 38-39) ; aucune occurrence de Media Foundation, `MediaCapture`, V4L2 ni d'une bibliothèque de capture dans les sources Rust, Kotlin ou Python du dépôt (recherche du 2026-12-06) | tout : capture, enregistrement, réception temps réel (O-4, O-5) |
| Décodage hors ligne | oui | `vorqalux fast-decode` lit un jeu `vqlab-capture-1` (`apps/cli/src/capture.rs` l. 1-13 ; `apps/cli/src/fastdecode.rs` l. 52 et 885) | un convertisseur du flux webcam vers ce format (O-4) |
| Reprise persistante | oui, selon la voie (§ 3.4) | `vq_rx::Receiver::open` (`crates/rx/src/receiver.rs` l. 164-168) ; `fast-decode --resume` (`apps/cli/src/fastdecode.rs` l. 197-205 et 866-876) | reprise sur l'appareil jamais exercée (Q-N6-04, NOT RUN) |

### 3.2 Détail

**Téléphone (RX-REF).** La session native rapide possède un `Ff1Realtime` et la chaîne de transport
persistante (`crates/ffi/src/session/fast/mod.rs` l. 1-2 ; `FastSession::create` ouvre le magasin
par `Receiver::open`, l. 472-476). Le pipeline hérite des sessions à types mêlés
(`crates/fast/src/ff1/realtime.rs` l. 75-82). Les codes du programme G-C (0, 2 et 3) font partie du
jeu décidé, codes 0 à 3 (`FF1_CODES`, `crates/softfec/src/code.rs` l. 64 ; jeu `Decided`, sans les
codes expérimentaux 4 à 6, l. 96-103), que la session native choisit par défaut
(`crates/ffi/src/session/fast/config.rs` l. 253-260). Manques :

1. **Aucun essai réel** : « Tout ce qui demande l'appareil » est NOT RUN, dont « essai réel devant
   l'écran » et « reprise après fermeture sur l'appareil » (`FF1_L8_android.md` § 12.9 ; backlog
   QUAL-RT-01 et QUAL-RT-02, NOT_RUN). Le seul temps réel sur appareil jamais mesuré est celui du
   profil P0 (ADR 0015, « Candidats connus »), qui ne peut pas partager un flux avec les types
   rapides.
2. **APK antérieur au lot A5** : l'APK de débogage décrit par le rapport L8 (SHA-256 `6fd99e7c…`,
   § 16) précède le commit `4c47c51` du lot A5, qui modifie `crates/fast/src/ff1/realtime.rs` ; la
   bibliothèque native doit être reconstruite depuis l'arbre courant (dette 1 du § 12.10 du
   rapport L8).
3. **Aucun test FF1-H par le pont natif** : aucune occurrence de « mêl », « mixed » ni « program »
   dans `crates/ffi/src`, `crates/ffi/tests` et `apps/android/app/src` (recherche du 2026-12-06).
4. **Pas de journal par état sur l'appareil** : chaque état décodé n'entre que dans une empreinte
   (`state_line`, `crates/ffi/src/session/fast/ingest.rs` l. 155-173, hachée) ; la trace écrit un
   instantané par événement et une ligne `progress` par seconde (`trace_line`, même fichier,
   l. 867-894). L'instantané donne l'instant de complétion en temps de session et en temps capteur
   (`complete_ms`, `seconds_useful_to_complete`, `crates/ffi/src/session/fast/snapshot.rs` l. 393 et
   578), mais pas le compteur d'état qui l'a provoqué. Sans les compteurs, la simultanéité ne se
   rattache pas à l'horloge de l'émetteur (§ 4.4).
5. **Coût** : temps réel tenu au banc, caméra arrêtée, avec quatre fils de front une fois bridé
   (`FF1_L8_banc_S24.md` § 3) ; coût de la capture 4K concurrente et de FF1-H : NOT RUN.

**Ordinateur par webcam (RX-2).** Aucune source webcam n'est implémentée : `crates/phy/src/frame.rs`
n'en contient que le nom (l. 3-4, l. 38-39) et fournit une source de test `FakeSource` et une source
de rejeu `ReplaySource` (l. 25-29), utiles pour éprouver une future réception sans matériel. La CLI
ne lit que des jeux `vqlab-capture-1` (`apps/cli/src/capture.rs` l. 1-13) et des dossiers PNG ou PGM
(`apps/cli/src/framedir.rs` l. 42-45). `fast-decode --realtime` est un « REJEU CADENCÉ d'un jeu »
enregistré (`apps/cli/src/fastrealtime.rs` l. 1-5), pas une source vivante, et il refuse `--types`
et `--resume` (`apps/cli/src/cli.rs` l. 604-613). Un écrivain de jeux `vqlab-capture-1` existe
(`CaptureWriter`, `apps/cli/src/capture.rs` l. 376-378, écrit pour la caméra synthétique) : un outil
d'enregistrement webcam peut s'appuyer dessus. Le backlog porte l'étude et l'outillage de la
réception sur ordinateur par webcam, outil d'enregistrement (O-4) puis réception temps réel (O-5)
(IND-I2-05, TODO), et la réception par webcam sous Windows du produit (IND-I2-02, TODO, dépendant
de IND-I1-08, de QUAL-2RX-01 et de IND-I2-05). L'étude « réception sur ordinateur par webcam »
annoncée par ce lot est **à venir** (NOT RUN).

### 3.3 Repli : enregistrement et décodage hors ligne

Si la réception temps réel d'un récepteur n'est pas prête au moment où le matériel l'est, ce
récepteur enregistre (application de capture du labo pour le téléphone ; outil O-4 pour la webcam),
et l'enregistrement est décodé après la séance par `vorqalux fast-decode`, à froid, avec le binaire
figé, **sans** `--expect-sha256` ni `--tag` quand `--resume` n'est pas employé ; la comparaison au
registre se fait après coup par le script d'analyse (C-7). Seul le décodage avec `--resume`, qui
exige l'une de ces deux options, en reçoit une : exception déclarée de C-7.

Quand le repli porte la reprise, l'exigence « une interruption et une reprise sur au moins un
récepteur » (arbitrage § 7) n'est tenue qu'en repli : c'est une reprise de magasin hors ligne,
aucun processus de réception n'est interrompu, et l'issue publiée le dit (§ 6.1).

| Le repli permet de conclure | Le repli ne permet pas de conclure |
|---|---|
| que deux appareils physiquement distincts, filmant la même émission au même moment, ont chacun capté de quoi reconstruire le fichier, décodé par le récepteur du produit | qu'il y a eu **réception temps réel** : un décodage hors ligne n'en est pas une (directive du 2026-12-05, point F ; par analogie avec l'arbitrage § 3, qui dit du débit de produit : « Il ne doit pas correspondre à un débit théorique, à un rejeu hors ligne ou à une courte rafale ») |
| la durée de capture jusqu'au fichier complet (secondes capteur) et un débit utile **hors ligne** | la durée complète de reconstruction en conditions de réception (calcul, disque, chauffe, fils), le coût de calcul sur l'appareil, le débit de produit |
| la reprise du magasin entre deux enregistrements de la même émission (`fast-decode --resume`, exige `--expect-sha256` ou `--tag` : `apps/cli/src/fastdecode.rs` l. 866-876) | l'arrêt d'un processus de réception en cours et sa relance sur l'appareil |
| les grandeurs par type (admissions D-k2, NET D5), en information | « validation finale » (réservée par l'ADR 0013 au temps réel sur le téléphone, G-2) |

Contraintes du repli (CALCUL) : une rafale 4K du téléphone est bornée par le garde-fou des 8 Gio non
rapatriés (31 s font 7,2 Gio, `MULTIRECEPTEURS_preuves.md` § 7) ; RX-REF doit donc finir dans une
rafale, soit au moins 4 096 / 31 = 132 Kio/s pour le fichier de 4 Mio (sinon reprise sur plusieurs
rafales, à la manière de G-R de l'ADR 0013, publiée comme telle). Une webcam 720p à 30 i/s enregistrée
en luminance brute produit 1 280 × 720 × 30 = 27 648 000 octets/s, soit 26,4 Mio/s et 69,5 Gio pour
45 min : il faut garder le flux natif de la webcam tel qu'il sort (sans le réencoder) et le convertir
en luminance par segments, chaque segment décodé avec `--resume` puis supprimé.

### 3.4 Reprise après interruption, selon la voie

| Voie | Mécanisme | Preuve existante | État |
|---|---|---|---|
| Téléphone, mode FF1 temps réel | magasin persistant ; session reprise sans confirmation quand son manifeste réapparaît, après fermeture de l'application ou mort du processus ; octets déjà prouvés comptés à part (`resumed_verified_bytes`, `snapshot.rs` l. 387) | pause et reprise dans un même processus exercées par le vrai pont natif sur la JVM du PC (`FF1_L8_android.md` § 15, TEST) | sur l'appareil : NOT RUN (Q-N6-04) |
| Téléphone, mode P0 | même récepteur `vq-rx` | arrêt forcé à 43,8 %, relance, « Repris du disque : 1,75 Mio », SHA-256 identique (MESURE, une exécution, `MULTIRECEPTEURS_preuves.md` § 1) | mesuré une fois, P0 seulement |
| Ordinateur par webcam, temps réel | `Receiver::open` sur le même magasin inventorie les sessions persistées, rechargées quand leur manifeste est revu (`crates/rx/src/receiver.rs` l. 164-168) ; reprise explicite `resume_session` (l. 602-605) ; un chunk vérifié n'est jamais perdu (`crates/rx/src/lib.rs` l. 8-12) | aucune : la réception n'existe pas | à construire (O-5) |
| Hors ligne | `fast-decode --resume` sur le même magasin, temps de capture cumulé (`apps/cli/src/fastdecode.rs` l. 197-205 (option) et 209-253 (temps cumulé, `seconds_cumulative`)) | essai croisé et outils du lot A5 (TEST, SIMULATION) | reprise de magasin, pas d'un processus vivant |

### 3.5 Ordre de réalisation proposé (précisé par délégation, révisable par le propriétaire)

Sans le second récepteur : toutes les étapes sauf O-7 et O-8. Sans le téléphone ni le
propriétaire : toutes sauf O-3, O-7 et O-8. Backlog : O-1, O-2 et O-6 sont IND-I2-07 ; O-4, O-5 et
l'étude « réception sur ordinateur par webcam » (à venir) sont IND-I2-05 ; O-3 relève de
QUAL-RT-01 et QUAL-RT-02 ; O-8 est QUAL-2RX-02.

| Étape | Contenu | Preuve attendue | Matériel |
|---|---|---|---|
| O-1 | Journal par état sur chaque récepteur temps réel : compteur et époque du bandeau, étiquette, type, blocs, horodatage local de l'image ; compteur de l'état qui complète le fichier. Pour le pont natif d'abord, puis pour O-5 | TEST et REJEU sur PC (identité des empreintes inchangée) | aucun |
| O-2 | Session FF1-H par le pont natif : test de `crates/ffi` sur une capture à types mêlés (synthétique du lot A5, puis capture de la séance G) ; reconstruction de la bibliothèque et de l'APK depuis l'arbre courant | TEST, REJEU | aucun |
| O-3 | Essai réel FF1 puis FF1-H temps réel sur le Galaxy S24+ (QUAL-RT-01, QUAL-RT-02), avec arrêt du processus et reprise | MESURE | S24+, propriétaire |
| O-4 | Outil d'enregistrement webcam : énumération, choix du mode, flux natif gardé tel quel, horodatages, conversion en jeu `vqlab-capture-1` par segments | TEST contre une source factice ; sur une vraie webcam : NOT RUN tant qu'aucune n'est disponible | aucun pour l'outil |
| O-5 | Réception sur ordinateur par webcam, temps réel : source webcam, `Ff1Realtime`, `Ff1Ingest`, `vq_rx::Receiver` persistant (même chaîne que `FastSession`), sans fenêtre au premier plan, journal O-1, arrêt forcé et relance | TEST par `ReplaySource` et par rejeu cadencé de jeux réels | aucun pour l'outil |
| O-6 | Conduite et analyse : extension des outils de G (émission continue, contrôles avant et après) à deux récepteurs ; registre de l'expérience, que l'outil d'émission doit accepter (fichier de 4 Mio et son SHA-256, au lieu de ceux du registre de G) ; script d'analyse (recouvrement par compteurs, durées, critères du § 6) ; prédiction des durées de `c8:0` pour 4 Mio par `vorqalux fast-logical` (SIMULATION logique) avant de figer F et T_max | TEST contre des doublures ; SIMULATION | aucun |
| O-7 | Répétition : réglage des positions sur une image fixe (outil à prévoir, aucun scintillement), puis une prise de RX-REF seul et une prise courte de RX-2 seul sur l'émission continue, avec le fichier de l'expérience, hors série ; relevés de chacun : délai du départ au premier verrouillage (attente de l'accord comprise) et durée de reconstruction depuis le verrouillage, qui fixent l'ordre de départ et la marge de durée (§ 5.4) | MESURE hors série | S24+, RX-2, propriétaire |
| O-8 | Séance (§ 5) | MESURE | S24+, RX-2, propriétaire |

Si O-5 n'est pas prêt quand RX-2 arrive, RX-2 passe par le repli (O-4 et § 3.3) ; si O-3 ne l'est
pas, RX-REF passe par l'application de capture du labo. L'issue se nomme alors selon le § 6.1.

## 4. Signal

### 4.1 Programme d'émission (précisé par délégation, révisable par le propriétaire)

Par défaut : le **programme G-C** du registre de la séance G, `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, tenue 6,
période de 16 états, à 120 Hz : 120 / 6 = 20 états/s (CALCUL ; plan `research/lab/campaigns/seanceG/plan_G.tsv`,
lignes GC-…). Raisons : programme à types mêlés dont le type le plus robuste (`c8:0`) est conçu
pour reconstruire seul (D-k7) ; registre et fichiers figés par SHA-256 avant toute capture (D-k3) ;
outils d'émission continue existants ; comparaison avec les prises GC-E1 à GC-E5 de G, par type et
en information seulement, le fichier étant différent (§ 1.4, § 4.2). Part
de temps du type robuste : 5 / 16 = 31,25 % des états (CALCUL). Cette part n'est pas une
proposition de partage : l'arbitrage § 4 ne fige aucun ratio et en renvoie le choix après mesures ;
l'étude du partage robuste et rapide avec frontière de Pareto est **à venir** (NOT RUN). Un autre
programme issu de cette étude peut remplacer G-C, mais seulement avant le gel du registre de
l'expérience, jamais après la première prise.

Non retenus : le programme G-A (`c2:3x10,c2:0x6`), sans grosse cellule, prédit négatif à E4 dans le
plan de G ; P0, seul profil reçu en temps réel sur un téléphone, mais qui ne peut pas partager un
flux avec les types rapides (ADR 0015) et qu'aucune réception par webcam ne lit davantage que FF1-H.

### 4.2 Fichier (précisé par délégation, révisable par le propriétaire)

Données aléatoires à graine publiée, SHA-256 au registre de l'expérience (règle de l'ADR 0015
§ U4) ; **4 Mio** (4 194 304 octets, 16 chunks de 256 Kio). Ce n'est pas le fichier de G
(`gC_512k.bin`, 2 chunks) : le programme G-C est repris, le fichier et le registre sont propres à
l'expérience (O-6). Le fichier de 512 Kio de G-C est trop court : un
récepteur à 512 Kio/s le recevrait en une seconde (CALCUL), durée trop brève pour être mesurée.
Ordres de grandeur (CALCUL) : au plancher de sens de 10,67 Kio/s (D-k7), 4 096 / 10,67 = 384 s ;
avec la marge 1,25 de D-k6, 480 s. **T_max = 45 min** (2 700 s), commun aux deux récepteurs quel
que soit le plus rapide (complément du 2026-12-06), compté en **temps mural** du premier départ
(pas P4) à la vérification relue sur disque de chacun, interruption comprise. Avec l'arrêt d'au
moins 60 s du § 5.4, il reste au plus 2 640 s de réception active au récepteur parti le premier :
T_max admet des débits de fichier descendant jusqu'à environ 4 096 / 2 640 = 1,55 Kio/s (CALCUL ;
4 096 / 2 700 = 1,52 sans interruption), acquisition comprise ; un peu moins de temps reste au
récepteur parti au pas P5, l'écart entre les deux départs étant publié ; plus lent, « non
reconstruit dans T_max ». T_max est une
borne pratique de séance, pas un seuil de qualité (arbitrage § 1 : « même si cela prend beaucoup
plus de temps »). Un récepteur fort au-dessus de 4 096 / 5 = 819 Kio/s finirait en moins de 5 s :
son débit est alors publié avec cette réserve (D-k7, « Nature ») ; la marge de durée du § 5.4,
appliquée au gel sur les mesures de la répétition O-7, agrandit alors F. La prédiction de durée du type
robuste pour 16 chunks sur plusieurs fenêtres du carrousel (O-6) peut faire réviser F et T_max avant
le gel ; le comportement du carrousel au-delà d'une fenêtre n'est connu qu'en SIMULATION (ADR 0015,
CU-9).

### 4.3 Durée d'émission

Une émission continue par prise prévue (`--loop --duration 6000`, comme G, arrêt automatique à
100 min) ; aucun rebouclage des ESI pendant une prise (contrôlé par l'état de l'émission,
`research/lab/docs/SEANCE_G.md` § 2.2). La réplication se fait sur une seconde émission, relancée et
déclarée, d'une autre étiquette.

Budget de temps d'une émission (CALCUL ; la durée de mise en place est une HYPOTHÈSE à remplacer
par celle de la répétition O-7) : une prise dure au plus T_max = 45 min de P4 à P9, plus environ
10 min pour P1 à P3 et P10, soit 55 min ; deux prises demanderaient 110 min, plus que les 100 min
de l'émission. Une émission ne porte donc qu'une prise prévue. Une prise « -bis » (après une prise
écartée, § 6.2) ne se fait dans la même émission que si le temps d'émission restant, lu dans l'état
de l'émission au moment de la décider, est d'au moins T_max + 10 min ; sinon l'émission est arrêtée
et la « -bis » se fait dans une nouvelle émission, relancée et déclarée, qui prend la place de
l'émission dont la prise a été écartée (précisé par délégation, révisable par le propriétaire).

### 4.4 Même émission, au même moment

1. **Même émission** : un seul processus émetteur ; ligne `start` du journal intacte, aucune ligne
   `end`, même numéro et même instant de création du processus, contrôlés avant et après chaque
   prise par les outils de G (`research/lab/docs/SEANCE_G.md` § 1, item (a)) ; rafraîchissement à 120 Hz et
   cadence d'états à 5 % près.
2. **Même session** : les deux récepteurs décodent la même étiquette (champ `tag` du bandeau, avec le
   compteur d'état : `crates/fast/src/ff1/banner.rs` l. 27-38) et le même manifeste.
3. **Même moment, sans horloge commune** : chaque état décodé porte le compteur du bandeau ; le journal
   de l'émetteur donne, pour chaque compteur, ses instants de présentation (`fast_log.rs` l. 1-23).
   Le premier verrouillage, l'arrêt, la relance et la complétion de chaque récepteur se reportent
   ainsi sur l'horloge de l'émetteur, quelles que soient les horloges du téléphone et de
   l'ordinateur. Cela exige le journal par état (O-1) ; en repli, le `etats.csv` de `fast-decode`
   porte le compteur.
4. **Journal de séance** : instants des actions (départ, arrêt, relance, fin) en heure du PC.

Aucun signal de départ n'est donné aux récepteurs : chacun démarre à un instant que l'opérateur ne
choisit pas par rapport au carrousel (compteur initial tiré au hasard). Les récepteurs ne reçoivent
ni l'étiquette ni le SHA-256 attendu avant la fin (§ 6.1, C-7).

### 4.5 Limites connues du signal pour un récepteur faible

- **Bas d'échelle à 15 i/s** (arbitrage § 1 ; ADR 0015) : à 20 états/s, un récepteur à 15 i/s ne
  voit au mieux que 15 états par seconde, soit au moins 1 − 15 / 20 = 25 % d'états jamais capturés
  (CALCUL), sans compter les images à cheval sur deux états. G-C est conçu pour des captures d'au
  moins 20 i/s : les outils de G refusent toute rafale dont la cadence de capture est inférieure à
  la cadence d'états (`research/lab/docs/SEANCE_G.md` § 1, item (f)). **Cette expérience ne teste donc pas le
  bas d'échelle** ; un programme adapté à 15 i/s relève de l'étude du partage (à venir), DÉCISION
  APRÈS MESURES.
- `c8:0` a été refusé par la règle d'admission D-k2 au flou 0,4 en SIMULATION à l'échelle E5'
  (ADR 0015, « Candidats connus ») ; le critère de cette expérience est la reconstruction, pas
  l'admission, publiée en information.
- Effet de la compression d'une webcam sur les cellules de 2,7 px capteur (CALCUL du § 2.2) :
  inconnu, NOT RUN.

## 5. Déroulé pas à pas

### 5.0 Préalables, sans le propriétaire

1. **Registre de l'expérience** committé et figé par SHA-256 avant la première prise (comme le
   registre de G, D-k3 (b)) : programme, tenue, fichier et SHA-256, binaires et leurs SHA-256
   (émetteur, deux récepteurs, décodeur de repli), appareils et fiches (§ 2.3), distances et échelles
   visées, F, T_max, fenêtre d'interruption, mode d'accord du téléphone, ordre de départ des deux
   récepteurs et mesures de la répétition O-7 qui le fixent (§ 5.4), ordre des prises, nombre de
   prises, contrôles d'invalidation (§ 6.2), voie de chaque récepteur (temps réel ou repli).
2. Outils O-1 à O-6 éprouvés (TEST) ; place disque suffisante pour la voie choisie (§ 3.3).
3. PC : sur secteur, 120 Hz, HDR coupé, session ouverte, haut-parleurs audibles, aucune construction
   ni aucun calcul de fond (marque de pause des travaux, comme pour la séance G, mode d'emploi § 1).
4. Magasins des deux récepteurs vides de toute session de ce fichier (liste relevée).

### 5.1 Sécurité de la séance

- **Accord explicite avant tout plein écran** : avant chaque émission, écran libre, dire « Je vais
  lancer l'émission EN PLEIN ÉCRAN sur l'écran principal. Avertissement : la diffusion fait
  scintiller des motifs de 5 à 20 Hz ; déconseillée aux personnes photosensibles ; ne fixez pas
  l'écran. Échap l'arrête à tout moment. Répondez « go » pour lancer. » Sans « go » écrit du
  propriétaire, rien n'est lancé (règle de la séance G, mode d'emploi § 0 et § 2).
- Pendant une émission, l'écran est couvert et le clavier pris : aucune question écrite ; les
  consignes sont dites par le PC. Un arrêt par Échap est toujours légitime : la prise est en ÉCHEC
  d'émission, publiée, refaite au plus une fois (« -bis »).
- Pauses entre émissions. Cette séance n'est pas une démonstration publique ; rien ici ne
  caractérise ni ne qualifie le confort visuel, exigence de produit tranchée par le propriétaire
  (arbitrage § 5) dont les outils sont **à venir**.

### 5.2 Mise en place

RX-2 dans sa position d'usage, déclarée (webcam sur son pied ou fixée), l'écran entier et ses quatre
marqueurs dans l'image ; RX-REF tenu à la main en paysage, à la distance de près de G (32 cm,
cadrage 0,93 à 0,97 éq. 4K), sans masquer RX-2. Positions réglées à la répétition (O-7) ; distances,
angle de RX-2, éclairage ambiant et reflets relevés.

### 5.3 Séquence d'une prise

| Pas | Action | Relevés |
|---|---|---|
| P1 | État initial | magasins vides (liste) ; SHA-256 des binaires ; mode et format de RX-2 ; état thermique et batterie du téléphone ; heure du PC |
| P2 | Phrase, « go », lancement de l'émission, contrôle « vivante » | ligne `start`, `first_present`, identité du processus |
| P3 | Cadrage de chaque récepteur | échelle s, quatre marqueurs vus (affichage du récepteur ou lecture d'échelle) |
| P4 | Départ du premier récepteur dans l'ordre fixé au registre sur la mesure de la répétition O-7 (§ 5.4), à un instant non choisi par rapport au carrousel | heure du départ ; premier verrouillage (compteur, horodatage local) |
| P5 | Départ de l'autre récepteur après le premier verrouillage du premier et avant que celui-ci atteigne 30 % des octets vérifiés ; s'il l'a déjà atteint, l'écrire et partir aussitôt | heure ; premier verrouillage ; pour RX-REF avec le mode d'accord `manual`, attente de l'accord relevée à part (`FF1_L8_android.md` § 5) |
| P6 | Fin du premier récepteur qui finit, quel qu'il soit : fichier publié, SHA-256 relu sur disque | instant et compteur de complétion ; SHA-256 ; états, blocs et images perdus ; température |
| P7 | Interruption de l'autre récepteur, qui n'a pas encore fini (§ 5.4) | instant, octets et chunks vérifiés, dernier compteur décodé |
| P8 | Relance du récepteur interrompu, même binaire, mêmes réglages, même magasin | instant ; reverrouillage ; octets et chunks repris |
| P9 | Fin du récepteur interrompu : SHA-256 relu, ou arrêt à T_max | instant et compteur de complétion, ou « non reconstruit dans T_max » |
| P10 | Contrôle de continuité de l'émission après la prise ; extraction du journal de l'émetteur ; rapatriement des traces | contrôle « après » des outils de G ; journaux ; arrêt de l'émission après la dernière prise |
| P11 | Analyse après la séance, sans le propriétaire | script O-6 : critères du § 6, tableau des grandeurs |

En repli : le départ de RX-2 (P4 ou P5) lance son enregistrement ; celui de RX-REF est une rafale
4K par l'application de capture du labo, rattachée à l'émission continue comme une prise de G
(plusieurs rafales si une seule ne suffit pas, § 3.3) ; P7 et P8 arrêtent puis relancent
l'enregistrement du récepteur interrompu ; P11 décode RX-REF à froid (rafale par rafale avec
`--resume` s'il en a plusieurs), puis RX-2 segment par segment avec `--resume`.

### 5.4 Interruption et reprise (précisé par délégation, révisable par le propriétaire)

**Aucun ordre de vitesse n'est supposé** (complément du 2026-12-06) : le récepteur interrompu est
celui des deux qui n'a pas encore fini quand l'autre finit (la réception la plus longue, observée
pendant la prise), que ce soit RX-2 ou RX-REF.

**Ordre de départ** (P4, P5), fixé au registre avant la première prise sur une mesure, jamais sur
une présomption : le récepteur dont la durée de reconstruction depuis le verrouillage (b, § 6.4),
relevée à la répétition O-7 avec le fichier de l'expérience, est la plus longue part le premier
(P4) ; l'autre part au pas P5. Cette règle peut placer RX-2 comme RX-REF en tête. À égalité, ou si
l'écart relevé à O-7 est inférieur à 10 % de la plus courte des deux durées, RX-2 part le premier,
pour une raison de conduite seulement (RX-2 est fixe dans sa position d'usage, RX-REF est tenu à la
main). Raison de la règle : C-3 exige que le premier qui finit achève sa reconstruction après le
premier verrouillage de l'autre ; si le plus rapide partait le premier, il pourrait finir avant
que l'autre ait verrouillé, et C-3 échouerait du seul fait de la conduite. Ordre de grandeur
(CALCUL sur une SIMULATION et une MESURE) : au débit de fichier de G-C en E1, 731,6 Kio/s
(SIMULATION, caméra synthétique, `research/reports/FF1_A5_types_meles.md` l. 167), 4 Mio se reçoivent
en 4 096 / 731,6 = 5,6 s depuis le verrouillage, alors que le seul premier verrouillage mesuré sur
le Galaxy S24+ en temps réel a pris 4,35 s depuis l'ouverture de la caméra, attente de l'accord non
comprise (MESURE, une exécution, P0, `research/reports/M3_physique_essai2.md` l. 30).

**Marge de durée** : avant le gel, si la plus courte des deux durées (b) relevées à O-7 est
inférieure à 10 fois le plus long des délais du départ au premier verrouillage relevés à O-7
(attente de l'accord comprise), le fichier F est agrandi, et T_max revu en conséquence (§ 4.2),
jusqu'à tenir ce rapport, tant que la durée prévue du récepteur le plus lent reste compatible avec
la durée d'une émission (§ 4.3). Raison du facteur 10 : le délai de verrouillage n'est connu que par
une exécution, sa dispersion est inconnue, et la marge doit couvrir un écart d'ordre de départ ou
de verrouillage d'une prise à l'autre. Si les deux contraintes ne peuvent être tenues ensemble, le
registre l'écrit avant la première prise et l'ordre de départ reste la seule garde de C-3 ; l'issue
le rappelle.

Ces deux règles, leur seuil de 10 % et leur facteur 10 sont précisés par délégation, révisables par
le propriétaire, écrits avant la répétition O-7 et appliqués au gel du registre, avant la
première prise.

**Interruption** : déclenchement quand les octets vérifiés du récepteur interrompu sont entre 30
et 70 % du fichier ET que l'autre a fini ; arrêt du **processus** (arrêt forcé du processus de
réception sur l'ordinateur ; arrêt forcé de l'application par le banc adb pour un téléphone),
jamais une simple pause ; **au moins 60 s** d'arrêt, émission intacte ; relance.

Cas écrit d'avance : si le récepteur encore en réception dépasse 70 % avant la fin de l'autre (par
exemple parce que RX-REF attend son accord `manual`, ou parce que les deux débits sont proches), il
est interrompu aussitôt après la fin de l'autre (P6), tant que son fichier n'est pas complet ;
l'interruption compte alors comme faite dans la fenêtre, et l'écart (octets vérifiés à l'arrêt) est
publié. Si les deux finissent avant qu'une interruption soit possible dans la fenêtre (le second à
finir complète avant d'avoir été arrêté), C-6 n'est pas tenu pour cette prise. Toute autre
interruption faite hors de la fenêtre laisse C-6 non tenu pour cette prise (issue « non démontré »,
condition nommée) ; elle est publiée comme telle, et la reprise n'est jamais empruntée à une autre
prise. Une seconde interruption de l'autre récepteur (regard détourné ou processus arrêté) est
facultative et publiée à part.

### 5.5 Relevés

| Source | Contenu | Horloge |
|---|---|---|
| Émetteur | journal `vorqalux-ff1-txlog-1` (états présentés, compteurs, instants, états prolongés), bilan d'arrêt, état de l'émission | monotone du PC |
| RX-REF temps réel | trace native (une ligne par seconde, événements), trace de l'application, instantané final, verdict de finalisation (SHA-256 relu), journal par état (O-1), état thermique et batterie | session et capteur du téléphone |
| RX-2 temps réel | mêmes grandeurs que RX-REF (O-5), charge du processeur, mémoire | monotone de l'ordinateur récepteur |
| Repli | jeux `vqlab-capture-1` (`meta.json`, `frames.jsonl` avec horodatages, luminance), flux natif de la webcam, rapports de `fast-decode` (`etats.csv`, `types.csv`) | capteur |
| Séance | journal des actions, distances, angle, éclairage, fiches, binaires | heure du PC |

Rien de ce qui porte un numéro de série ou une adresse n'est copié dans le dépôt.

## 6. Critères, écrits avant toute mesure

Principe : critères définis avant la mesure, décidé par délégation le 2026-12-06, validé par le
propriétaire le même jour (arbitrage, préambule). Contenu ci-dessous : précisé par délégation,
révisable par le propriétaire, **avant** le gel du registre de l'expérience ; après la première
prise, toute modification suit la règle de révision publiée de l'ADR 0015 (§ U9, point 3).

### 6.1 Conditions et issues

Une prise est jugée sur les conditions suivantes.

- **C-1 Émission unique** : une session, une étiquette, un programme, un fichier ; aucun redémarrage
  ni commande entre le premier verrouillage du premier récepteur et la dernière vérification
  (comme le point 1 de la Rév. e de l'ADR 0013) ; contrôles avant et après conformes.
- **C-2 Deux récepteurs physiques hétérogènes** : deux appareils distincts, à capteurs distincts
  (ADR 0015 § U6, point 1) ; rapport des échelles médianes mesurées s(RX-REF) / s(RX-2) ≥ 2 (ou
  l'inverse), à la manière du point 3 de la Rév. e et de `MULTIRECEPTEURS_preuves.md` § 7.2. Ce
  rapport d'échelles est une condition de conduite de cette expérience, précisée par délégation,
  révisable par le propriétaire (seuil de 2 compris) ; il ne définit pas l'hétérogénéité, qui se
  décrit par les fiches des deux appareils (§ 2.3), conformément à l'ADR 0015 § U6, qui fait foi.
  L'échelle seule ne caractérise pas l'hétérogénéité (arbitrage § 1) : la fiche du § 2.3 la publie
  selon tous les descripteurs (dont compression, cadence utile, calcul), en information. Si C-2 n'est
  tenu qu'en éloignant ou en rapprochant l'un des appareils, les distances sont publiées avec
  l'issue, et la part de l'écart de C-8 qui peut tenir à la distance est publiée avec elle,
  étiquetée HYPOTHÈSE tant qu'aucune mesure ne la sépare (deux
  distances d'un même appareil ne font pas une hétérogénéité, ADR 0015 § U6, point 1).
- **C-3 Simultanéité** (symétrique) : reporté sur l'horloge de l'émetteur par les compteurs, le
  récepteur qui finit le premier, quel qu'il soit, achève sa reconstruction pendant que l'autre
  reçoit : sa complétion se place après le premier verrouillage de l'autre, avant la complétion de
  l'autre et hors de son interruption ; le second départ a eu lieu selon le pas P5 (§ 5.3). Le
  recouvrement des deux intervalles (premier verrouillage, complétion) est publié (§ 6.4). Ce
  critère remplace celui du lot ARB-1, qui exigeait l'intervalle de RX-REF compris dans celui de
  RX-2 et supposait donc RX-2 plus lent (complément du 2026-12-06 ; forme symétrique précisée par
  délégation, révisable par le propriétaire).
- **C-4 Reconstruction** : chaque récepteur publie un fichier dont le SHA-256 est celui du registre,
  calculé là où il a reçu et relu sur disque ; aucun fichier faux accepté.
- **C-5 Durées** : la durée complète de reconstruction de chacun est relevée (§ 6.4).
- **C-6 Reprise** : le récepteur désigné est arrêté (processus) dans la fenêtre (§ 5.4, cas écrit
  d'avance compris), reste arrêté au
  moins 60 s, est relancé et finit ; à la relance, les chunks vérifiés sont au moins ceux de l'arrêt
  (« aucun bloc vérifié perdu », niveau N6 de `INTEROPERABILITY_PLAN.md`).
- **C-7 Aucune aide de l'émetteur** : aucun canal de retour, aucune négociation ; aucun récepteur ne
  reçoit d'option qui dépende de l'émission (étiquette, SHA-256, programme) avant sa fin ; la
  comparaison au registre se fait après coup par le script d'analyse. Exception déclarée, la seule :
  le décodage hors ligne avec `--resume` exige `--expect-sha256` ou `--tag` (§ 3.3) ; tout autre
  décodage hors ligne se fait sans ces options. L'issue nomme le récepteur concerné.
- **C-8 Débits différents (écart de performances significatif)** : rapport du plus grand au plus
  petit des deux débits utiles de fichier (§ 6.4), dans la même catégorie, d'au moins 2, quel que
  soit le récepteur le plus rapide, qui est nommé dans l'issue. C'est la condition de toute
  démonstration du multi-débit (complément du 2026-12-06 : écart « significatif »,
  « indépendamment de l'identité du récepteur le plus rapide »). Le propriétaire n'a pas chiffré
  « significatif » : la grandeur (débit utile de fichier) et le seuil de 2 sont précisés par
  délégation, révisables par le propriétaire, fixés avant toute mesure et figés au registre de
  l'expérience ; raison du seuil : c'est celui du point 4 de la Rév. e de l'ADR 0013 (« le débit du
  mode faible est au plus la moitié de celui du fort ») et celui du rapport d'échelles de C-2, et un
  seuil choisi après la mesure ne serait plus un critère.

Issues :

| Issue | Conditions |
|---|---|
| « **Démontré en temps réel, deux récepteurs physiques simultanés** » | C-1 à C-7 tenus ; les deux récepteurs décodent pendant la capture, sur l'appareil |
| « **Démontré avec décodage hors ligne de <RX-…>, deux récepteurs physiques simultanés** » | C-1 à C-7 tenus ; au moins un récepteur en repli, nommé ; si le repli porte la reprise, C-6 se lit « reprise de magasin hors ligne » et le libellé publié de l'issue ajoute : « reprise de magasin hors ligne, aucun processus de réception interrompu » |
| suivie de « **à débits différents** » | C-8 tenu ; « débits non différenciés (rapport = …) » si les deux débits sont de la même catégorie et le rapport inférieur à 2 ; « rapport non calculable (catégories différentes) » si l'un est en temps réel et l'autre hors ligne |
| suivie de « **répliqué** » ou « **non répliqué** » | première prise valide de la seconde émission, mêmes conditions |
| « **Non démontré** » | une condition de C-1 à C-7 manque ; elle est nommée |

Une issue ne s'écrit jamais « validation finale », « profil universel », « qualifié » ni « débit de
produit ». La conclusion nomme les deux appareils, la voie de chacun (temps réel ou hors ligne), le
programme, le fichier, l'écran et sa cadence.

### 6.2 Contrôles d'invalidation (prise écartée, publiée, une reprise « -bis » au plus)

Une prise lancée compte. Elle n'est écartée que par l'un de ces contrôles objectifs :
émission non continue ou différente du registre (C-1 en défaut pour une cause d'émission, Échap
compris) ; rafraîchissement hors de 120 Hz ± 0,5 ou cadence d'états à plus de 5 % de la nominale ;
HDR actif ; binaire dont le SHA-256 diffère du registre ; appareil autre que celui du registre ;
magasin non vide de ce fichier au départ ; repli dont l'enregistrement est incomplet (`meta.json`
absent). Une seconde prise écartée de la même émission est publiée et n'est pas reprise.

### 6.3 Échecs (jamais écartés, toujours publiés)

Fichier non reconstruit dans T_max ; SHA-256 différent publié par un récepteur (gravité maximale :
la chaîne de ce récepteur est arrêtée jusqu'à explication) ; chunk vérifié perdu à la reprise ;
recouvrement C-3 absent ; récepteur qui n'a jamais verrouillé. Chaque échec est publié avec la prise,
ses fiches, ses journaux et la cause supposée, étiquetée HYPOTHÈSE tant qu'elle n'est pas démontrée.
Aucune série n'est relancée pour remplacer une série échouée : dans l'esprit de l'ADR 0015 § U7
(« Sort d'une série »), seules comptent les émissions prévues au registre avant la première prise
(§ 6.5) ; un dispositif modifié est une expérience nouvelle, publiée avec la première.

### 6.4 Grandeurs publiées et catégories

Catégories de la directive produit § 24 (`INTEROPERABILITY_PLAN.md` § 7.2), jamais mélangées.

| Grandeur | Définition | Catégorie |
|---|---|---|
| SHA-256 par récepteur | attendu, obtenu, lieu du calcul | transfert complet de fichier |
| Durée complète de reconstruction (a) | du départ du récepteur (lancement du processus ou de la réception, P4 ou P5, attente de l'accord comprise) à la vérification finale relue sur disque, en temps mural : c'est la durée complète au sens de l'arbitrage § 7 ; pour le récepteur interrompu, publiée en temps mural interruption comprise et en temps actif cumulé hors interruption | transfert complet de fichier |
| Durée de reconstruction depuis le verrouillage (b) | du premier verrouillage (première image portant le bandeau du fichier) à la même vérification ; mêmes deux lectures pour le récepteur interrompu. Le découpage (a) et (b) est précisé par délégation, révisable par le propriétaire | transfert complet de fichier |
| Débit utile de fichier | taille / durée (b) en temps actif cumulé hors interruption ; en repli, les durées sont des secondes capteur de l'enregistrement, décodage non compris, publiées comme telles | **débit utile temps réel** si décodé sur l'appareil pendant la capture ; **débit utile hors ligne** en repli ; jamais l'un pour l'autre |
| Rapport des débits | plus grand des deux débits / plus petit, quel que soit le récepteur le plus rapide, qui est nommé (C-8) ; seulement si les deux sont de la même catégorie ; avec la réserve des 5 s (§ 4.2) | même catégorie que les deux débits |
| Reprise | octets et chunks vérifiés à l'arrêt et à la relance, durée d'arrêt, délai de reverrouillage | transfert complet de fichier |
| Recouvrement | intervalles de chaque récepteur sur l'horloge de l'émetteur | CALCUL sur journaux mesurés |
| Par récepteur | états vus et décodés par type, blocs et pertes par type, images perdues, cadence effective, échelle s, état thermique, mémoire, charge de calcul | MESURE ; fiche § 7.1 |
| Émetteur | états présentés, états prolongés, rafraîchissement, débit d'émission | débit brut ; **jamais présenté comme un débit de réception** |
| Admissions D-k2, NET D5 (repli seulement) | règles de l'ADR 0013 | hors catégories publiables, en information (ADR 0015 § U5) |

Aucune cible indicative de débit (ADR 0015) n'est un critère ici ; un débit mesuré peut y être
comparé en information, dans sa catégorie.

### 6.5 Nombre de prises

Deux émissions distinctes, prévues au registre, émetteur relancé entre elles, étiquettes
différentes ; une prise prévue par émission, au plus une « -bis » après une prise écartée, dans la
même émission ou dans une émission qui la remplace selon le budget du § 4.3. « Démontré » se juge sur la première prise
valide de la première émission, « répliqué » sur la première prise valide de la seconde ; les autres
prises sont publiées à part. Si la première émission échoue et la seconde réussit, l'issue est « non
démontré ; une émission sur deux réussie ». Aucune borne statistique n'est revendiquée : deux
succès sur deux ne donnent qu'une borne basse unilatérale de 0,224 à 95 % (CALCUL : 0,05^(1/2)),
publiée.

## 7. Variante à un seul ordinateur, ou à deux

RX-2 par webcam peut tourner sur l'ordinateur émetteur (variante V-1) ou sur un second ordinateur
(variante V-2). La variante est écrite au registre.

| Point | V-1 : émetteur et RX-2 sur la même machine | V-2 : deux machines |
|---|---|---|
| Calcul | concurrence du processeur, du GPU et de la mémoire : l'émetteur peut prolonger des états, RX-2 peut perdre des images ; les outils de G interdisent de décoder pendant une émission pour cette raison | aucune concurrence |
| Mesure du biais | états prolongés comptés dans le journal de l'émetteur et comparés à une période témoin où RX-2 ne tourne pas, dans la même émission ; affinité et priorité de RX-2 déclarées | sans objet |
| Horloge | horloge monotone commune (avantage) ; la correspondance par compteurs reste la référence | horloges distinctes : correspondance par compteurs seulement |
| Premier plan | l'émetteur couvre l'écran et prend le clavier : RX-2 tourne sans fenêtre ; ses jalons sont dits par le PC | RX-2 peut afficher sa progression sur l'autre machine |
| Canal caché | même système de fichiers, même utilisateur : il faut montrer que RX-2 n'a rien reçu d'autre que les images (processus distinct, dossier distinct, ligne de commande et journaux publiés, fichier source jamais passé à RX-2, comparaison au registre faite après coup) | aucune connexion réseau entre les deux machines n'est employée pendant le transfert (directive produit § 2) ; journaux rapatriés après |
| Chauffe et alimentation | une machine porte les deux charges ; port USB et alimentation de la webcam partagés | séparées |
| Ce que la variante représente | partage d'un poste entre émission et réception : cas de test, pas d'usage | « PC vers PC » (arbitrage § 7) |

Dans les deux variantes, la webcam reste une caméra qui filme l'écran ; rien ne passe par la sortie
vidéo, le presse-papiers ou le réseau. Un résultat obtenu en V-1 porte la mention « émetteur et
récepteur sur la même machine ».

## 8. Ce qui reste ouvert et ce qui le fermera

| Point | État | Ce qui le fermera |
|---|---|---|
| Second récepteur | absent (ADR 0015, second récepteur physique ; QUAL-2RX-01) | appareil fourni par le propriétaire, nommé au registre, fiche remplie |
| Réception temps réel FF1-H sur le téléphone | jamais faite | O-1 et O-2 (IND-I2-07), puis O-3 (QUAL-RT-01, QUAL-RT-02 ; MESURE) |
| Réception sur ordinateur par webcam | inexistante ; étude annoncée par ce lot, à venir | l'étude de la réception sur ordinateur par webcam et les outils O-4 et O-5 (IND-I2-05), puis la réception du produit (IND-I2-02) |
| Journal par état et simultanéité par compteurs | absent sur l'appareil | O-1 (IND-I2-07) |
| Taille du fichier, T_max, budget d'une émission et ordre de départ | proposés (4 Mio, 45 min en temps mural, une prise prévue par émission) ; ordre de départ et marge de durée : règles écrites (§ 5.4), valeurs inconnues | prédiction de O-6 (IND-I2-07 ; SIMULATION logique), durée de mise en place, délais de verrouillage et durées de reconstruction relevés à la répétition O-7, puis gel du registre |
| Programme | G-C par défaut | étude du partage robuste et rapide (à venir), avant le gel seulement |
| Bas d'échelle à 15 i/s | hors de portée de G-C (§ 4.5) | un programme adapté, puis une expérience écrite pour lui |
| Émetteur minimal (1280 × 720 à 60 Hz, écran natif ou fenêtre de 1280 × 720 pixels physiques sur un écran plus grand, complément du 2026-12-06) | non employé | une expérience distincte à l'émetteur minimal, une par configuration, chacune qualifiée séparément |
| Confort visuel | outils à venir (arbitrage § 5) | caractérisation des séquences ; aucun profil n'est présenté comme qualifié pour le grand public sans évaluation appropriée (arbitrage § 5) ; une démonstration Web exigerait une action volontaire avant le signal et un arrêt immédiatement accessible (même paragraphe) |
| iPhone et lunettes | aucun code | cibles ultérieures (arbitrage § 7) |
| Résultats de la séance G | NOT RUN | séance G ; ses prises GC-E4 et GC-E5 servent de comparaison par type, en information (fichier différent, § 1.4) |
| Aucun binaire publié | aucune publication décidée ni préparée par ce protocole (arbitrage § 9) | sans objet ici |

Hypothèses à garder en vue (HYPOTHÈSE, à confronter à la mesure) : une webcam 720p ancienne livre
du MJPEG à 30 i/s avec pose automatique ; sa compression laisse lisibles des cellules de 8 px vues à
environ 2,7 px capteur ; un récepteur sur ordinateur suit la cadence d'une webcam 720p sans perte
d'image ; la reprise automatique sur le téléphone se comporte sur l'appareil comme sur la JVM du PC.
Chacune peut se révéler fausse : son démenti est publié avec la prise qui le montre.
