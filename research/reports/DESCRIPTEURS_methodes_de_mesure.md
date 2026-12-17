# Descripteurs des classes de capacités d'émission et de réception : méthodes de mesure

Date : 2026-12-07. Lot ETU-2, ligne de backlog `QUAL-I2-05`. **Méthodes écrites avant toute mesure
qui les emploie : rien n'est mesuré ici.** Les valeurs citées dans la fiche d'exemple (§ 7) sont
celles que le dépôt contient déjà, chacune avec sa source et son étiquette.

Textes qui font foi : arbitrage du propriétaire du 2026-12-06
(`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`, cité « arbitrage § n ») et son
complément reçu le même jour (même fichier, dernière section, cité « complément du 2026-12-06 ») ;
ADR 0017, § 4 (descripteurs, cité « ADR 0017 § 4.1 » et « § 4.2 ») ; ADR 0015 révisé (§ U3, § U4,
CU-4, CU-6, § U6, § U8.2). Autres textes lus : `research/reports/DEUX_RECEPTEURS_protocole.md` (fiche
du § 2.3, étapes O-1 à O-7, conditions C-1 à C-8), `docs/product/INTEROPERABILITY_PLAN.md` § 7.1,
`docs/product/SDK_ARCHITECTURE.md` § 9.3, `docs/product/PLATFORM_INTEGRATION_MATRIX.md` § 3.1,
§ 3.6 et § 5.3, `research/reports/PARTAGE_flux_plan.md` § 5.2, `research/reports/CONFORT_VISUEL_analyse.md`
§ 4.3 et § 9, `research/reports/FF1_L8_banc_S24.md`, `docs/backlog.csv` (lignes `IND-I2-02`,
`IND-I2-05`, `IND-I2-06`, `IND-I2-07`, `QUAL-I2-05`, `QUAL-I2-06`, `QUAL-2RX-00` à `02`,
`REC-CONF-04`), les audits work/i0/recherche_plateformes_natives.md (hors dépôt) et
work/i0/audit_architecture.md (hors dépôt), et le code (`apps/desktop`, `apps/cli`, `crates/fast`,
`crates/phy`, `crates/ffi`, `apps/android`, `research/lab/`). Notes de lecture des sources publiques :
`research/reports/data/descripteurs/notes/`. Gabarits de fiche : `research/reports/data/descripteurs/`.

## 0. Statuts, étiquettes et qui décide quoi

Étiquettes : **MESURE** (physique), **REJEU** (recalcul hors ligne sur une capture réelle),
**SIMULATION**, **CALCUL** (arithmétique écrite à côté), **TEST** (test automatisé ou banc sur
l'appareil sans réception), **HYPOTHÈSE**, **NOT RUN**. Statuts (arbitrage § 9 ; ADR 0015 § U8) :
**EXIGENCE FERME**, **OBJECTIF EXPÉRIMENTAL**, **DÉCISION APRÈS MESURES**.

- **Tranché par le propriétaire le 2026-12-06** : la résolution nominale ne suffit pas à
  caractériser un récepteur, qui se documente aussi par « la surface effective capturée, la
  résolution optique réelle, le bruit, la cadence utile, la compression, le mouvement et les
  capacités de calcul » (arbitrage § 1) ; « Distingue les capacités de l'émetteur des capacités du
  récepteur » et adaptation « à la surface disponible et à la fréquence réellement exploitable »
  (arbitrage § 2) ; émetteur minimal « défini par sa surface physique effective d'émission et ses
  caractéristiques optiques », fenêtre de 1280 × 720 pixels physiques sur un écran plus grand
  admissible, « Les différentes configurations seront qualifiées séparément » (complément du
  2026-12-06). EXIGENCE FERME.
- **Précisé par délégation le 2026-12-06, révisable par le propriétaire** (ADR 0017 § 4 et § 7) :
  la liste et les définitions des descripteurs ; la règle « un descripteur se déclare mesuré (avec
  sa méthode) ou nominal ; seule une valeur mesurée sert à juger un critère ».
- **Précisé par délégation, révisable par le propriétaire (ce document)** : toutes les définitions
  opératoires, méthodes, nombres de relevés, incertitudes attendues, formes d'écriture
  d'« inconnu », gabarits de fiche et lignes de backlog proposées ci-dessous. Ce sont des choix pour
  rendre l'arbitrage applicable, pas ses mots. Statut : EXIGENCE FERME pour les fiches publiées une
  fois ce texte relu et committé, révisable ; aucun seuil d'acceptation n'est fixé ici (les seuils
  sont ceux des critères de l'ADR 0015, ou une DÉCISION APRÈS MESURES).

## Lecture rapide

- **Objet** : pour chacun des neuf descripteurs d'émetteur (ADR 0017 § 4.1) et des huit
  descripteurs de récepteur (§ 4.2), une définition opératoire, une grandeur et son unité, la
  valeur nominale (d'où elle vient), la méthode de mesure pas à pas avec les outils du dépôt,
  l'instrument manquant et son substitut, l'incertitude attendue, le nombre de relevés, et la façon
  d'écrire « inconnu ».
- **Ce que le projet sait déjà relever** : définition, échelle d'affichage, fréquence rationnelle,
  HDR, GPU de sortie (`vorqalux-tx displays`) ; cadence des libérations de la chaîne d'échange,
  rafraîchissements manqués et états prolongés (bilan et journal de l'émetteur) ; échelle en
  pixels capteur par pixel d'écran, marqueurs, résidu de recalage (front du produit,
  `images.csv`) ; échelle en équivalent 4K et consigne de cadrage (`cadrage_g.py`) ; dérive,
  vitesse et flou de bougé (`bouge.py` de C0) ; pose, ISO, obturateur déroulant, mise au point,
  traitements effectifs, images perdues (application de capture du labo) ; aplats, rampe, damiers,
  mire de fréquences spatiales et échelons temporels (`vqlab`, jamais filmés : NOT RUN) ; coût de
  calcul sur le téléphone (banc `vq_fast_bench`, TEST).
- **Ce qui manque** : luminancemètre, photodiode rapide, mire imprimée de résolution ; lecture de la
  taille EDID, du mode du signal et de l'orientation dans l'émetteur ; **émission en fenêtre** (FF1
  n'émet qu'en plein écran à la définition native : `apps/desktop/src/main.rs` l. 26-30,
  `apps/desktop/src/fast_window.rs` l. 267-275) ; capture webcam (aucune dans le dépôt) ; mesure de
  R_calc à un fil sur toute la chaîne.
- **Fenêtre de 1280 × 720 pixels physiques** (§ 4.10) : admise par le complément du 2026-12-06 ;
  pixels physiques établis par quatre contrôles (processus « per-monitor », taille relue, capture
  du bureau identique au pixel près, mode du bureau égal à la définition native de la dalle) ;
  dimensions et pas de pixel sont ceux de l'écran hôte ; configuration qualifiée séparément.
  Aujourd'hui non émissible par FF1 (point ouvert).
- **Fiche d'exemple** (§ 7) : écran intégré de l'ordinateur de développement (EU-REF) et Galaxy
  S24+ (RU-REF, prise F-r3 de la séance B). Dimensions physiques, pas de pixel, luminance,
  technologie de la dalle, R_calc et résolution optique mesurée : **inconnus**.

## 1. Ce que demandent les textes

- Arbitrage § 1 : « La résolution nominale ne suffit pas à caractériser un récepteur. Documente
  également la surface effective capturée, la résolution optique réelle, le bruit, la cadence
  utile, la compression, le mouvement et les capacités de calcul. »
- Arbitrage § 2 : « La cible minimale du produit est un écran 1280 × 720 à 60 Hz. » ; « Prends en
  compte les écrans de smartphones en portrait et paysage, les fenêtres de navigateur, les
  vidéoprojecteurs et les écrans de dimensions inhabituelles. » ; « Distingue les capacités de
  l'émetteur des capacités du récepteur. » ; « Les applications et bibliothèques doivent pouvoir
  s'adapter à la surface disponible et à la fréquence réellement exploitable. »
- Complément du 2026-12-06 : « L'émetteur minimal doit être défini par sa surface physique
  effective d'émission et ses caractéristiques optiques, pas uniquement par la résolution native
  de l'écran. Une fenêtre de 1280 × 720 pixels physiques sur un écran plus grand doit être
  admissible. Les différentes configurations seront qualifiées séparément. »
- ADR 0017 § 4 : « un descripteur se déclare **mesuré** (avec sa méthode) ou **nominal** (annoncé
  par le système) ; seule une valeur mesurée sert à juger un critère ; la méthode de mesure de
  chaque descripteur reste à écrire (NOT RUN) ». Ce document écrit ces méthodes.
- ADR 0015 § U4, règles communes : « un champ inconnu s'écrit « inconnu » » ; la fiche porte les
  descripteurs du récepteur et de l'émetteur. `INTEROPERABILITY_PLAN.md` § 7.1 : fréquence
  d'affichage « Mesurée (ex. 74,973 Hz et non « 75 Hz ») » ; caractérisation de l'émetteur et
  caractérisation effective de la capture.
- `DEUX_RECEPTEURS_protocole.md` § 2.3 : ses méthodes de relevé sont provisoires et « une fois
  écrites, [les méthodes de l'ADR 0017] remplacent celles-ci ». Le § 5 ci-dessous les remplace ;
  la correspondance champ par champ est au § 5.9.

## 2. Matériel et outils du projet (vérifiés dans le code)

### 2.1 Ce que les outils existants relèvent déjà

| Outil | Ce qu'il relève | Où (fichier, lignes) | État |
|---|---|---|---|
| `vorqalux-tx displays [--json]` | définition en pixels physiques, position, échelle Windows, fréquence entière (winit) et rationnelle (`QueryDisplayConfig`), fréquence du signal, HDR, gestion automatique des couleurs, GPU de sortie | `apps/desktop/src/displays.rs` l. 11-44 et l. 118-158 ; `apps/desktop/src/win32.rs` l. 222-240 | en service (relevé archivé : `research/reports/M3_desktop.md` § 3) |
| Avertissements de l'émetteur | HDR actif, gestion des couleurs imposée, fréquence variable (VRR) non définie, écart entre fréquence de la cible et du signal > 5 % | `apps/desktop/src/displays.rs` l. 75-115 | en service |
| Contrôle de taille du plein écran | refus si la fenêtre ne mesure pas exactement la définition physique (« mise à l'échelle DPI ou plein écran refusé ») ; FF1 exige trame = écran | `apps/desktop/src/fast_window.rs` l. 267-289 ; `apps/desktop/src/broadcast.rs` l. 497-515 | en service |
| Auto-test de rendu (`selftest`) | capture GDI du rectangle physique de l'écran, comparaison pixel à pixel avec l'image émise | `research/reports/M3_desktop.md` § 4 ; capture : `apps/desktop/src/win32.rs` l. 444-447 | P0 seulement ; 0 écart sur les deux écrans (TEST, 2026-12-02) |
| Cadence mesurée de P0 | fréquence moyenne et récente des libérations de la chaîne d'échange, écart à la nominale, alerte au-delà de 2 % ; « pas un horodatage matériel de présentation » | `apps/desktop/src/broadcast.rs` l. 15-21, l. 172-230, l. 970-992 | en service |
| Journal FF1 `vorqalux-ff1-txlog-1` | par état présenté : compteur, présentations, rafraîchissements manqués estimés (borne haute), état prolongé ou incertain, instants (QPC) | `apps/desktop/src/fast_log.rs` l. 1-23 ; `apps/desktop/src/fast_present.rs` l. 60-121 et l. 263-300 | en service |
| Contrôle de couverture d'une rafale (`tx_check.json`) | cadence d'états mesurée et nominale, états prolongés pendant la rafale, trou maximal, avance de l'émetteur | exemple : `research/reports/data/ff1_seanceB/F-r3/tx_check.json` | en service (séances B, C0, G) |
| Front du produit, `fast-decode` → `images.csv` | par image : horodatage, images perdues avant, verrouillage, masque des marqueurs, **échelle** (pixels capteur par pixel d'écran), résidu de recalage, bandeaux lus, coût du front | `apps/cli/src/fastdecode.rs` l. 693-702 | en service |
| Cadrage sur le signal (`cadrage_g.py`) | échelle médiane, minimale et maximale en **équivalent 4K** (échelle × 3840 / largeur de capture), taux d'images verrouillées et à quatre marqueurs, consigne pour la main | `research/lab/tools/seanceG/cadrage_g.py` l. 48-129 ; `research/lab/docs/SEANCE_G.md` § 1, item (b) | en service (séance G) |
| Géométrie et bougé de C0 (`bords.py`, `geometrie.py`, `bouge.py`) | dérive d'échelle, étendue par seconde ; avec les bords lus sur les images brutes (`luma.raw`) par `bords.py` : vitesse du centre en px éq. 4K/s, rotation, **flou de bougé** à la pose donnée (CALCUL) ; maxima et centiles par rafale, pas de sortie par image | `research/reports/data/c0_calage/geometrie/geometrie.py` l. 1-26 ; `bouge.py` l. 9-11 et l. 278-287 | MESURE sur C0 (`research/reports/C0_calage.md` § 5.2) |
| Application de capture du labo | par image : horodatage capteur, pose, ISO, durée d'image, **obturateur déroulant**, distance de mise au point, images perdues ; par rafale : NR, accentuation, stabilisation, distorsion effectives, cadences enregistrée et capteur, thermique | `research/lab/docs/CAPTURE_ANDROID.md` § 2 ; `research/lab/android/app/src/main/java/com/vorqalux/lab/CaptureEngine.kt` l. 1050-1059 et l. 1106-1119 | MESURE sur les séances 1, A, B, C0, G |
| Sondage de la caméra (`probe.json`) | taille et dimensions physiques du capteur, focales, ouvertures, plages de pose et d'ISO, modes NR, accentuation, distorsion, stabilisation, source des horodatages | `research/lab/android/app/src/main/java/com/vorqalux/lab/CameraCaps.kt` l. 21-34 et l. 81-123 ; `research/reports/data/lab_seance1_20261203/probe.json` | NOMINAL (annoncé par Camera2) |
| Étalonnages de `vqlab` | aplats (moyenne, bruit résiduel, uniformité, bruit temporel des moyennes de cases), rampe, damiers, **mire de fréquences spatiales** (barres de 1, 2, 3, 4, 6, 8, 12 et 16 cellules, deux orientations), échelons temporels | `research/lab/crates/vq-lab-core/src/calib.rs` l. 1-26 ; `research/lab/docs/METRIQUES.md` § 4 et § 6 ; campagnes `research/lab/campaigns/seance1/photometrie_ecranA.json`, `densite_ecranA.json`, `temps_ecranA.json` | TEST et SIMULATION ; **jamais filmés** (« NOT RUN : photométrie, densité, temps », `STATUS.md`, ligne « Optical Lab, séance 1 ») |
| Diagnostic référencé (`ff1-labreplay ff1-run`) | erreur dure et information mutuelle par cellule, cartes par zones | `research/reports/FF1_seanceB_procedure.md` § 3 et § 6 ; exemple `research/reports/data/ff1_seanceB/F-r3/diag/summary.txt` | REJEU en coset sur MESURE |
| Banc du téléphone (`vq_fast_bench`, `research/tools/ff1_bench_phone.sh`) | coût par étage et par classe de cœurs, tenue de cadence à vitesses ×1 à ×2, fils occupés, fréquences permises, état thermique, mémoire | `research/tools/ff1_bench_phone.sh` l. 1-60 ; `research/reports/FF1_L8_banc_S24.md` | TEST sur l'appareil, caméra arrêtée |
| Compteurs du temps réel FF1 | images soumises, acceptées, refusées, retirées, traitées ; états jamais vus ; coût par étage ; occupation des fils ; durée | `crates/fast/src/ff1/realtime.rs` l. 388-474 | TEST et REJEU sur PC ; appareil : NOT RUN |
| Description générique d'une image | nature de la source (dont `Webcam`), codec traversé (dont `Jpeg`), origine de l'horodatage (mesuré ou déduit d'une cadence), obturateur déroulant | `crates/phy/src/frame.rs` l. 32-46, l. 59-97, l. 111-152, l. 376-399 | type défini ; aucune source webcam |

### 2.2 Ce que le projet n'a pas

| Instrument ou outil | Sert à | Substitut praticable (§ 4 et § 5) | Limite du substitut |
|---|---|---|---|
| Luminancemètre (cd/m²) | luminance du blanc et du noir | caméra du S24+ en pose et ISO fixes : luminance **relative** ; estimation absolue par l'équation d'exposition | relative seulement, ou absolue à ± 30 % au mieux (HYPOTHÈSE, § 4.8) |
| Photodiode rapide et numériseur (≥ 20 kHz, CIE TN 006 § 4.2.2, note `research/reports/data/confort_visuel/notes/08_cie_tn006_2016.md`) | modulation du rétroéclairage, réponse temporelle | obturateur déroulant du S24+ en pose courte sur un aplat blanc (bandes) | bande utile environ 150 Hz à quelques kHz (CALCUL, § 4.9) ; profondeur peu précise |
| Mire de résolution imprimée ou à bord incliné | résolution optique réelle | mire de fréquences spatiales affichée par `lab-tx` (`spatial_freq`) | réponse en contraste par barres, pas une MTF ; dépend de l'écran autant que de la caméra |
| Règle graduée au millimètre ou pied à coulisse | dimensions physiques | instrument courant, non inventorié dans le dépôt ; sinon taille EDID au centimètre | ± 0,5 mm (règle) ; ± 0,5 cm (EDID) |
| Lecture EDID, mode du signal, orientation dans l'émetteur | descripteurs E-2, E-4, E-6 | Paramètres de Windows lus à la main et déclarés | valeur déclarée, pas relevée par l'outil |
| Mode fenêtré de l'émetteur FF1 | configuration EM-F (fenêtre) | aucun (le plein écran ne la remplace pas) | configuration non émissible aujourd'hui |
| Capture webcam | récepteur RU-W | aucune ; étude `IND-I2-05` à venir | tout le § 5 pour RU-W est NOT RUN |

## 3. Règles communes (précisé par délégation, révisable par le propriétaire)

- **R-1 Nominal, mesuré ou déclaré.** Chaque valeur porte l'un des trois mots. **Nominal** :
  annoncé par le système, le pilote, le fabricant ou une fiche technique, source citée (appel,
  champ, document). **Mesuré** : obtenu par une méthode de ce document, citée par son numéro (E-n,
  R-n), avec la date et les pièces. **Déclaré** : catégorie ou valeur indiquée par l'opérateur ou
  le propriétaire, sans relevé par un outil ni annonce du système ; elle ne juge aucun critère.
  Une valeur calculée à partir d'autres valeurs porte CALCUL et nomme ses entrées et leur nature
  (une valeur calculée à partir d'une valeur nominale reste nominale).
- **R-2 Inconnu.** Quatre formes seulement, toujours avec la raison :
  « inconnu (NOT RUN) » : méthode écrite, pas encore appliquée ; « inconnu (instrument absent) » :
  méthode exige un instrument que le projet n'a pas et aucun substitut n'a été appliqué ;
  « inconnu (non exposé) » : le système ou le pilote ne donne pas la valeur et la mesure n'est pas
  possible ; « inconnu (sans objet) » : le descripteur n'a pas de sens pour cette configuration
  (par exemple la compression d'un flux brut s'écrit « aucune », pas « inconnu »). Jamais une
  estimation sans étiquette ; une estimation étiquetée (CALCUL sur HYPOTHÈSE) peut figurer **à
  côté** de « inconnu », jamais à sa place.
- **R-3 Incertitude.** Toute valeur mesurée porte une incertitude, écrite comme une étendue ou un
  écart-type et sa nature : dispersion des relevés répétés (type A) ou limite de l'instrument ou de
  la méthode (type B). Une valeur sans répétition s'écrit « mesure ponctuelle »
  (`INTEROPERABILITY_PLAN.md` § 7.1, « Répétitions »).
- **R-4 Nombre de relevés.** Celui que fixe chaque méthode ; s'il n'est pas atteint, la valeur se
  publie avec le nombre réel et la mention « relevés insuffisants ».
- **R-5 Configuration.** Un descripteur d'émetteur vaut pour **une configuration** : un afficheur,
  une façon d'y émettre (plein écran, fenêtre, navigateur), un mode (définition, fréquence,
  orientation), un réglage (luminosité, HDR, VRR, gestion des couleurs) ; changer l'un de ces
  éléments fait une autre configuration, qualifiée séparément (complément du 2026-12-06). Un
  descripteur de récepteur vaut pour **un appareil dans un mode** (taille, cadence, pose, ISO,
  traitements) et, pour la surface effective, la résolution optique réelle, le bruit, la cadence
  utile et le mouvement, pour **une prise**.
- **R-6 Conditions déclarées.** Éclairage ambiant (déclaré : lumière du jour, plafonnier, obscurité),
  reflets visibles, température si relevée, alimentation (secteur ou batterie), session Windows
  ouverte (une session verrouillée ralentit la machine : `STATUS.md`, et mémoire du projet), charge
  de calcul de fond (aucune pendant une mesure de cadence).
- **R-7 Pièces.** Toute mesure laisse ses fichiers bruts ou leur empreinte et la commande exacte ;
  un script régénère le tableau publié à partir des pièces (`INTEROPERABILITY_PLAN.md` § 7.1).
- **R-8 Confidentialité.** Jamais de numéro de série, d'adresse, de nom de compte ni de chemin
  absolu de la machine dans une fiche ; un modèle d'appareil et un identifiant PCI de processeur
  graphique sont admis (ils figurent déjà dans `research/reports/M3_desktop.md` § 3).
- **R-9 Ordre.** Une valeur de cette fiche ne juge un critère que si elle est mesurée (ADR 0017 § 4)
  et que sa méthode était écrite et committée avant la prise qui la relève.

## 4. Descripteurs d'émission (ADR 0017 § 4.1)

Chaque section donne : définition opératoire ; grandeur et unité ; valeur nominale ; méthode pas à
pas ; instrument manquant ; incertitude attendue et nombre de relevés ; « inconnu ». Les quatre
derniers descripteurs (E-6 à E-9) ont été ajoutés à l'ADR 0017 après le complément du 2026-12-06
(« surface physique effective d'émission et ses caractéristiques optiques ») ; leur liste et leurs
définitions sont précisées par délégation, révisables par le propriétaire (ADR 0017 § 4.1 et § 7).

### 4.1 E-1 Surface réellement disponible

- **Définition opératoire** : rectangle, en pixels physiques de l'afficheur, dans lequel l'émetteur
  dessine et dont chaque pixel arrive tel quel à l'afficheur ; on en retire les barres du système,
  le cadre de fenêtre, les zones réservées (encoche, coins arrondis, barre des tâches) et toute zone
  recouverte. Pour un plein écran : la définition du mode. Pour une fenêtre : sa zone cliente.
- **Grandeur, unité** : largeur × hauteur en pixels physiques ; position dans l'afficheur (pixels).
- **Nominal** : taille demandée par l'application (fenêtre) ou définition du mode (plein écran),
  lue par l'émetteur (`displays.rs` l. 128-136, `m.size()`, pixels physiques selon winit).
- **Méthode** (MESURE, sans instrument) :
  1. Relire la taille intérieure de la fenêtre en pixels physiques après création, dans un
     processus « per-monitor DPI aware » (winit le configure : `research/reports/M3_desktop.md` l. 36 ;
     note `01_ms_dpi_bureau.md`). Le plein écran actuel le fait et refuse un écart
     (`fast_window.rs` l. 277-289).
  2. Capturer le rectangle du bureau correspondant (capture GDI en pixels physiques,
     `win32.rs` l. 444-447) pendant l'affichage d'une image figée, et la comparer à l'image émise,
     tolérance 0 : c'est l'auto-test de P0 (`M3_desktop.md` § 4), à étendre à FF1 et à la fenêtre.
     Résultat : nombre de pixels comparés, écarts. Toute bande non identique (bord, barre,
     recouvrement) est retirée de la surface.
  3. Côté caméra, contrôle de cohérence : les quatre marqueurs sont lus sur toutes les images d'un
     cadrage (`cadrage_g.py`, taux à quatre marqueurs) ; un marqueur absent alors que l'écran est
     dans le champ signale une surface tronquée.
- **Instrument manquant** : aucun. Outil manquant : l'auto-test en fenêtre et pour FF1.
- **Incertitude, relevés** : exacte au pixel si l'étape 2 rend 0 écart ; un relevé au lancement de
  chaque émission (la taille peut changer d'une session à l'autre), plus un à chaque changement
  d'orientation ou de taille de fenêtre.
- **Inconnu** : « inconnu (non exposé) » pour une fenêtre de navigateur sans taille en pixels
  physiques exacte (`PLATFORM_INTEGRATION_MATRIX.md` § 3.6, `devicePixelContentBoxSize` absent de
  Safari) ; la taille en pixels CSS × facteur d'échelle est alors une valeur nominale, publiée comme
  telle.

### 4.2 E-2 Définition

- **Définition opératoire** : nombre de pixels physiques de la dalle (définition native) ; mode
  d'affichage du système en cours ; facteur d'échelle d'affichage du système ; et le constat que le
  mode du bureau est, ou n'est pas, la définition native.
- **Grandeur, unité** : définition native (px × px) ; mode du bureau (px × px) ; facteur d'échelle
  (sans unité, par exemple 2,00 pour 200 %).
- **Nominal** : définition native par la fiche du fabricant ou le mode « recommandé » du système ;
  mode du bureau et facteur d'échelle par `vorqalux-tx displays` (`displays.rs` l. 20-27).
- **Méthode** : (1) relever `displays --json` ; (2) relever le mode recommandé dans les paramètres
  d'affichage (déclaré) ; (3) comparer la taille de la source à celle du signal
  (`DISPLAYCONFIG_VIDEO_SIGNAL_INFO.activeSize`, note `03_ms_signal_video.md`) : à ajouter à
  l'outil, le dépôt ne lit que le rectangle de la source (`win32.rs` l. 233-234) ; (4) contrôle
  optique de la correspondance pixel du bureau = pixel de dalle (§ 4.10, point 4).
- **Incertitude, relevés** : valeurs entières exactes ; un relevé par configuration.
- **Inconnu** : « inconnu (non exposé) » pour la définition native si ni la fiche ni le système ne
  la donnent ; alors le contrôle optique (§ 4.10, point 4) dit seulement si le mode est natif.

### 4.3 E-3 Cadence réellement exploitable

- **Définition opératoire** (ADR 0017 § 4.1) : nombre d'états distincts effectivement présentés par
  seconde à la tenue h utilisée, mesuré, avec les états sautés ou déchirés comptés. Elle se
  décompose en trois grandeurs, publiées ensemble :
  - **f_nom** : fréquence nominale du mode, rationnelle (`QueryDisplayConfig`), par exemple
    119,99988 Hz, et la valeur entière du système (« 120 Hz ») à côté ;
  - **f_mes** : fréquence mesurée des présentations, côté PC, sur les libérations successives de
    la chaîne d'échange (`broadcast.rs` l. 15-21, l. 984-991) ;
  - **C_exp(h)** : états complets présentés divisés par la durée qui les couvre, au journal de
    l'émetteur, avec la part d'états prolongés (affichés plus longtemps que leur tenue), la part
    d'états prolongés incertains et le nombre de rafraîchissements manqués estimés
    (`fast_present.rs` l. 86-97 ; règle : un intervalle d'acquisition supérieur à 1,5 période compte
    round(Δt / période) − 1 manqués, l. 263-275) ; et, côté caméra, **C_vue(h)** : compteurs d'état
    distincts vus par seconde d'horloge capteur, avec les états jamais vus.
- **Grandeur, unité** : Hz (f_nom, f_mes) ; états par seconde (C_exp, C_vue) ; parts en % ; nombres
  entiers (manqués, jamais vus).
- **Nominal** : f_nom ; C_nom(h) = f_nom / h (CALCUL).
- **Méthode** (MESURE ; PC sur secteur, session ouverte, HDR et VRR déclarés, aucun calcul de fond) :
  1. Relever f_nom, la fréquence du signal et l'alerte VRR (`displays --json`).
  2. Émission témoin de 60 s, sans caméra, dans la configuration exacte (plein écran ou fenêtre,
     tenue de la prise) avec `--txlog` et `--report` ; f_mes = (presents − 1) / span_s, lus dans
     `window.presents` du bilan (formule de `apps/desktop/src/fast_window.rs` l. 600 ; le bilan
     JSON de FF1 ne publie pas `measured_hz_mean`, il faut le recalculer) ; lire aussi les
     présentations en retard, les manqués estimés, la part d'états prolongés (bilan) et C_exp(h)
     (journal ; le contrôle `tx_check.json` des séances le calcule déjà : `cadence_etats_mesuree`,
     `etats_prolonges_rafale`). **États déchirés** : présentation Fifo relevée (`tx_bilan.json`,
     `window.gpu.present_mode`) : aucun déchirement par construction (HYPOTHÈSE, non mesurable par
     le journal, qui ne voit pas la dalle) ; côté caméra, une image dont deux bandes portent deux
     compteurs n'est comptée comme déchirée que si la frontière ne suit pas le défilement de
     l'obturateur déroulant (méthode à écrire, NOT RUN).
  3. Pendant chaque prise, mêmes grandeurs sur la portion du journal qui la couvre (outils de G :
     `research/lab/docs/SEANCE_G.md` § 1, item (a)).
  4. Contrôle optique : C_vue(h) par le récepteur (compteurs de `etats.csv`, recoupés avec le
     journal par `research/tools/ff1_croise_txlog.py`). Convention de C_vue et C_exp (précisée par
     délégation, révisable par le propriétaire) : (états distincts vus − 1) / (instant de la
     dernière première vue − instant de la première première vue), en horloge capteur côté
     caméra et en horloge du journal côté émetteur, sur la même portion d'émission. L'écart entre
     C_exp et C_vue est publié avec sa convention ; il mêle la quantification au pas d'image et
     les pertes. Le désaccord des horloges du PC et du téléphone n'est **pas** mesuré par ces
     grandeurs (NOT RUN) : deux oscillateurs à quartz divergent typiquement de quelques dizaines
     de ppm (HYPOTHÈSE), bien en dessous de la résolution d'une telle mesure sur 30 s.
  5. **Fréquence réelle de la dalle** (si le doute existe, par exemple VRR ou mode dynamique) :
     filmer en cadence élevée un échelon temporel de tenue 1 (`temporal_step` du labo, campagne
     `temps_ecranA.json`) ; le Galaxy S24+ annonce 1280 × 720 et 1920 × 1080 à 120 et 240 i/s en
     vidéo à haute cadence (`probe.json`, `high_speed_video`), mais l'application de capture du labo
     n'ouvre pas de session à haute cadence (aucune occurrence de
     `createConstrainedHighSpeedCaptureSession` dans `research/lab/android`, recherche du 2026-12-07) :
     outil à prévoir ; à défaut, la phase désaccordée du plan de la séance 1 (`frame_duration_ns`
     imposée, `research/lab/docs/PLAN_EXPERIENCES.md` (c)) donne la cadence par le glissement de phase.
- **Limite** : f_mes est mesurée sur les acquisitions du tampon, pas sur la présentation matérielle
  (wgpu n'expose pas les statistiques DXGI, `broadcast.rs` l. 15-21 ; audit
  work/i0/recherche_plateformes_natives.md (hors dépôt) § 3.8) : une image composée mais non
  affichée par la dalle échappe au journal. Seuls C_vue et l'étape 5 voient la dalle.
- **Incertitude, relevés** : sur 60 s à 120 Hz, environ 7 200 intervalles ; la résolution de
  l'horloge du journal (fréquence du compteur de performance non relevée dans le journal FF1,
  HYPOTHÈSE 100 ns ; le journal de P0 la publie : `apps/desktop/src/txlog.rs` l. 81 et l. 127)
  est négligeable devant la variabilité observée d'un essai à l'autre (de 119,316 à 119,936 Hz sur
  trois essais du même écran, `M3_desktop.md` l. 135-137, MESURE) ; donc **trois émissions
  témoins de 60 s**, médiane et étendue publiées, plus le relevé de chaque prise. En séance B, le
  récepteur publie 19,978 états/s et l'émetteur 20,000 (`FF1_seanceB.md` l. 157-158). 19,978 est
  (621 − 1) / 31,034 s, soit 620 intervalles de compteur rapportés à la durée de la capture
  (CALCUL, retrouve `states_per_s` de `F-r3/decode/rapport/summary.json` ; code :
  `apps/cli/src/fastdecode.rs` l. 1456-1462). L'écart vient d'une convention de comptage (première
  et dernière image tombent au milieu d'un état), pas des horloges ; d'où la convention de
  l'étape 4.
- **Inconnu** : f_mes et C_exp ne sont jamais inconnus si l'émetteur du projet a tourné dans la
  configuration ; sinon « inconnu (NOT RUN) ». Pour un émetteur Web (EU-N), aucune API ne dit quelle
  image a été présentée (`PLATFORM_INTEGRATION_MATRIX.md` § 3.6) : C_exp « inconnu (non exposé) »,
  seul C_vue est mesurable.

### 4.4 E-4 Orientation

- **Définition opératoire** : orientation de la surface pendant l'émission (paysage si largeur >
  hauteur, portrait sinon), rotation du système appliquée (0, 90, 180, 270 degrés), et si un
  changement d'orientation est possible ou survenu pendant l'émission.
- **Grandeur, unité** : catégorie ; degrés ; nombre de changements pendant l'émission.
- **Nominal** : rotation du système (paramètres d'affichage sous Windows ; rotation de l'écran sous
  Android). L'émetteur de bureau ne la relève pas aujourd'hui (aucun champ dans `DisplayInfo`,
  `displays.rs` l. 13-44) : déclarée à la main, outil à ajouter.
- **Méthode** : relever la rotation du chemin d'affichage par `QueryDisplayConfig` (champ
  `rotation` de la cible du chemin ; outil à ajouter, `IND-I2-08`) ; d'ici là, la déclarer. Le
  masque `marqueurs` de `images.csv` ne contrôle que la **présence** des quatre marqueurs, pas
  l'orientation : il est construit par `mask |= 1 << id` (`crates/fast/src/front.rs` l. 135-137)
  et l'homographie absorbe une rotation de l'affichage (un affichage tourné de 180 degrés rend
  aussi 15). Compter les changements de taille de surface au journal (à ajouter à l'émetteur :
  ligne d'événement).
- **Incertitude, relevés** : exacte ; un relevé par émission.
- **Inconnu** : « inconnu (non exposé) » pour un navigateur qui ne la donne pas ; jamais pour le
  bureau (déclarable).

### 4.5 E-5 Type d'afficheur

- **Définition opératoire** : catégorie de l'arbitrage § 2 : écran fixe d'ordinateur (intégré ou
  externe), écran de smartphone, fenêtre de navigateur, vidéoprojecteur, écran de dimensions
  inhabituelles ; et la façon d'y émettre (plein écran natif, fenêtre d'application, fenêtre de
  navigateur).
- **Grandeur** : catégorie déclarée, plus le modèle (nom EDID quand il existe, `displays.rs`
  l. 17-19).
- **Méthode** : déclaration ; « dimensions inhabituelles » se dit d'un rapport largeur / hauteur
  de la surface hors de 4:3 à 16:9 (1,333 à 1,778), dans l'une ou l'autre orientation, ou d'une
  diagonale inférieure à 5 pouces (seuils précisés par délégation, révisables par le
  propriétaire), après E-6.
- **Inconnu** : jamais ; la catégorie se déclare toujours.

### 4.6 E-6 Dimensions physiques de la surface émettrice

- **Définition opératoire** : largeur et hauteur, en millimètres, de la surface réellement
  disponible (E-1), mesurées sur la dalle allumée ; pour une fenêtre, celles de sa zone cliente.
- **Grandeur, unité** : mm × mm.
- **Nominal** : taille d'image EDID au centimètre près (note `02_ms_wmi_taille_ecran.md`,
  `MaxHorizontalImageSize`) ou fiche du fabricant (diagonale en pouces et format) ; pour un
  téléphone, définition / `xdpi` (note `08_android_metriques_ecran.md`). Une fenêtre : pas nominal
  × pixels de la fenêtre (CALCUL).
- **Méthode** (MESURE ; règle graduée au millimètre ou pied à coulisse) :
  1. Afficher une mire de bord : fond noir, cadre blanc de 1 pixel sur le pourtour exact de la
     surface, et deux lignes blanches de 1 pixel à des positions connues (par exemple aux pixels
     100 et largeur − 101). Outil à prévoir ; `lab-tx` affiche des mires mais pas ce cadre.
  2. Mesurer à la règle, à plat contre la dalle, la distance entre les deux lignes intérieures
     (elles évitent l'incertitude du bord physique et du cadre de la dalle) ; trois lectures
     horizontales (haut, milieu, bas) et trois verticales.
  3. Dimensions = distance mesurée × (pixels de la surface / pixels entre les lignes) (CALCUL).
- **Substitut sans règle** : le pas nominal EDID (± 0,5 cm sur la largeur) ; ou l'estimation
  optique du § 4.7, étape « substitut ».
- **Incertitude, relevés** : règle lue à ± 0,5 mm sur environ 300 mm, soit ± 0,2 % (CALCUL) ;
  parallaxe de lecture comprise si l'œil est à l'aplomb ; six lectures, moyenne et étendue publiées.
- **Inconnu** : « inconnu (NOT RUN) » tant que la règle n'a pas servi ; la valeur EDID se publie à
  côté, « nominale ».

### 4.7 E-7 Pas de pixel

- **Définition opératoire** : distance entre centres de deux pixels physiques voisins,
  horizontalement et verticalement, sur la dalle.
- **Grandeur, unité** : mm (trois décimales au moins).
- **Nominal** : 25,4 / ppp annoncé ; ou largeur EDID / définition (CALCUL sur nominal).
- **Méthode** : pas = dimension mesurée en E-6 / nombre de pixels entre les lignes (CALCUL sur
  MESURE), horizontalement et verticalement ; contrôle de l'égalité des deux (pixels carrés).
- **Substitut optique, sans règle** (CALCUL sur MESURE et HYPOTHÈSES) : avec la caméra du S24+ dont
  les grandeurs nominales sont connues (`probe.json` : capteur 4080 × 3060 de 8,16 × 6,12 mm, soit
  2,0 µm par photosite ; focale 5,4 mm), l'échelle s mesurée par le front et la distance de mise au
  point rapportée (`focus_distance`, dioptries), le modèle de lentille mince donne
  pas ≈ s × p_mode × (d − f) / f, où p_mode est la taille d'un pixel du mode de capture rapportée au
  capteur et d = 1 / focus_distance. Hypothèses : distance comptée depuis la surface avant de
  l'objectif (documentation de `CaptureRequest`, `LENS_FOCUS_DISTANCE`, lue le 2026-12-07, note
  `07_android_caracteristiques_camera.md`), assimilée à la distance au plan principal (HYPOTHÈSE,
  écart de quelques millimètres) ; module principal actif à l'agrandissement 1 (HYPOTHÈSE : la
  caméra 0 est logique, `LOGICAL_MULTI_CAMERA`, modules physiques 2, 5 et 6 dans `probe.json`, et
  la focale de 5,4 mm suppose le module principal) ; distance étalonnée
  (`focus_distance_calibration = 2`, soit `CALIBRATED` d'après la référence `CameraMetadata`, lue
  le 2026-12-07, note 07 ; étalonnage annoncé par le fabricant, non contrôlé) ; construction du mode
  3840 × 2160 à partir du capteur inconnue (recadrage seul, p_mode = 2,0 µm, ou réduction de toute
  la largeur, p_mode = 8,16 mm / 3840 = 2,125 µm). Exemple d'application aux données déjà archivées
  (CALCUL illustratif, **pas une mesure**) : prise A-d1 de la séance 1 (s = 0,924, 3,083 dioptries :
  `research/reports/LAB_seance1_premier_contact.md` l. 27-28) : pas de 0,109 à 0,116 mm ; prise F-r3 de
  la séance B (s = 0,9732, médiane de la colonne `echelle` de la rafale,
  `F-r3/decode/rapport/images.csv` ; 3,264 dioptries, mise au point de la même rafale :
  `research/reports/data/ff1_seanceB/F-r3/capture/stats.json`, `effective_first.focus_distance`) : 0,108
  à 0,115 mm (avec l'échelle du cadrage qui précède la rafale, s = 0,964, CONTRÔLE : 0,107 à
  0,114 mm). Plage d'ensemble : 0,108 à 0,116 mm. Les deux prises concordent ; l'incertitude de la
  méthode, dominée par les hypothèses, est d'au moins ± 10 % (HYPOTHÈSE). Ce substitut sert à
  repérer une erreur grossière, jamais à remplacer E-6.
- **Incertitude, relevés** : celle d'E-6 (± 0,2 %) ; un calcul par direction.
- **Inconnu** : « inconnu (NOT RUN) » tant qu'E-6 n'est pas mesuré ; l'estimation optique peut être
  publiée à côté, étiquetée CALCUL sur HYPOTHÈSES.

### 4.8 E-8 Luminance

- **Définition opératoire** : luminance émise par la surface au niveau blanc (octet 255) et au
  niveau noir (octet 0), au centre et aux quatre quarts, dans la direction de la caméra, au réglage
  de luminosité de la prise ; et ce réglage.
- **Grandeur, unité** : cd/m² ; rapport blanc / noir (sans unité) ; réglage de luminosité (% du
  système) ; uniformité (minimum / maximum des cinq points).
- **Nominal** : luminance maximale de la fiche du fabricant (souvent « nits »), sans réglage associé.
- **Méthode de référence** (MESURE, NOT RUN, instrument absent) : luminancemètre à visée,
  perpendiculaire à la dalle, aplats plein écran 255 puis 0, cinq points, trois lectures chacun ;
  procédures normalisées de l'IDMS non lues (note `10_sid_icdm_idms.md`), à confronter avant usage.
- **Substitut 1, luminance relative** (MESURE, outils existants) : caméra du S24+ en pose et ISO
  manuels fixes, réduction de bruit et accentuation coupées, à la distance de la prise ; campagne
  d'aplats et de rampe du labo (`photometrie_ecranA.json`, lecture `report.json` → `calibration`,
  `ramp.csv`, `research/lab/docs/METRIQUES.md` § 4 et § 6) ; on publie les niveaux captés (codes 0 à 255) du
  blanc, du noir et des paliers, et leur rapport **après linéarisation** par la rampe, jamais les
  codes bruts comme une luminance. Limites : courbe de réponse du capteur et du traitement inconnue
  au-delà de ce que la rampe en dit, voile optique qui relève le noir, saturation (le plan exige
  un blanc capté sous 250, `PLAN_EXPERIENCES.md` (a)).
- **Substitut 2, ordre de grandeur absolu** (CALCUL sur MESURE et HYPOTHÈSE) : équation
  d'exposition des appareils photo, luminance ≈ K × N² / (t × S), avec l'ouverture N = 1,8, la pose
  t, la sensibilité S rapportée et une constante d'étalonnage K de l'ordre de 12,5 cd·s/m² ;
  source de cette constante non lue (norme de posemètre, NON VÉRIFIÉ) ; le code capté visé doit être
  celui d'un gris moyen, ce que l'exposition automatique du S24+ donne en chauffe
  (`stats.json` → `applied.ae_reference`). Incertitude : au moins ± 30 % (HYPOTHÈSE). Publiée
  « ordre de grandeur », jamais comme une luminance mesurée.
- **Réglage et automatismes** : relever le pourcentage de luminosité du système et l'état de la
  luminosité automatique et de l'adaptation au contenu (déclarés) ; contrôle par la caméra en pose
  fixe : un carré blanc de 10 % de la surface sur fond noir, puis la surface entière blanche ; si le
  niveau capté du carré change entre les deux, la dalle limite sa luminance selon le contenu, ce
  qui est publié dans E-9.
- **Incertitude, relevés** : luminancemètre, celle de l'instrument (fiche) et trois lectures ;
  substitut 1, écart-type temporel des moyennes de cases (`temporal_std_of_bin_means`) sur au moins
  60 images par palier.
- **Inconnu** : « inconnu (instrument absent) » en cd/m² tant qu'aucun luminancemètre n'a servi ;
  le rapport relatif du substitut 1 se publie à côté, sous son nom.

### 4.9 E-9 Comportement optique

- **Définition opératoire** : ensemble de propriétés de la dalle qui changent ce que la caméra
  reçoit : technologie (LCD, OLED, projection, autre), revêtement (brillant ou mat), mode HDR ou
  SDR, gestion automatique des couleurs, luminosité automatique ou adaptée au contenu, modulation
  du rétroéclairage (fréquence, profondeur), et, ajoutées par `PARTAGE_flux_plan.md` § 5.2 pour ses
  séances, courbe de tons et réponse temporelle.
- **Nominal** : technologie et revêtement par la fiche du fabricant ; HDR, gestion des couleurs et
  VRR par `displays` (`displays.rs` l. 35-39, l. 75-115).
- **Méthodes** (MESURE) :
  1. **Technologie** : macrophotographie de la dalle par le S24+ à sa distance minimale de mise au
     point (10 dioptries, soit 10 cm, `probe.json`), aplats rouge, vert, bleu : structure des
     sous-pixels publiée en image ; un noir de dalle OLED est éteint (niveau capté au plancher du
     capteur en pose longue), un noir LCD laisse passer le rétroéclairage. Déclaration confirmée ou
     « inconnu ».
  2. **Revêtement** : reflet d'une source ponctuelle (lampe) sur la dalle éteinte : image nette
     (brillant) ou diffuse (mat) ; photographie publiée.
  3. **Modulation du rétroéclairage, substitut à la photodiode** : aplat blanc à luminosité
     de la prise, capture du S24+ en pose minimale (85 µs, `probe.json`, `exposure_range_ns`) ;
     une modulation apparaît en bandes horizontales parce que les lignes du capteur sont lues l'une
     après l'autre. Fréquence = bandes par image / durée de lecture : en 3840 × 2160, l'obturateur
     déroulant rapporté vaut 6,54 ms (`stats.json` de F-r3, `rolling_shutter_skew_ns` 6 540 750),
     soit environ 3,0 µs par ligne (CALCUL : 6,541 / 2 160). Bande utile (CALCUL) : au moins une
     période dans la lecture, f ≥ 1 / 6,54 ms ≈ 153 Hz ; la pose de 85 µs atténue fortement au-delà
     de l'ordre de 1 / 85 µs ≈ 11,8 kHz (premier zéro de la moyenne glissante). Profondeur publiée
     comme (max − min) / (max + min) des codes linéarisés, « estimée ». Hors de cette bande, ou pour
     une profondeur sous quelques pour cent : « inconnu (instrument absent) » ; la mesure de
     référence reste la photodiode (CIE TN 006 § 4.2.2 et § 4.2.3, note
     `research/reports/data/confort_visuel/notes/08_cie_tn006_2016.md`, lue le 2026-12-06 ; ligne
     `REC-CONF-04`).
  4. **Réponse temporelle** : échelons temporels du labo (`temporal_step`, `step_rows.csv` :
     pureté prédite contre valeur mesurée par ligne capteur, `METRIQUES.md` § 6) en phase
     désaccordée ; temps de transition 10 à 90 % estimé par la pente des bandes de mélange.
  5. **Courbe de tons** : rampe de 17 paliers et aplats de 33 codes (`photometrie_ecranA.json`),
     linéarisés comme au § 4.8.
  6. **HDR, gestion des couleurs, VRR** : relevés à chaque émission (déjà faits par les outils de
     séance : refus si HDR actif, `research/lab/docs/SEANCE_G.md` § 1, « Garde-fous »).
- **Incertitude, relevés** : catégories, exactes une fois établies ; modulation, trois rafales de
  60 images, médiane ; réponse temporelle, celle de la campagne (`temps_ecranA.json`).
- **Inconnu** : chaque propriété séparément, avec sa forme de R-2.

### 4.10 Cas traité expressément : fenêtre de 1280 × 720 pixels physiques sur un écran plus grand

Admise par le complément du 2026-12-06 ; configurations qualifiées séparément (ADR 0015 révisé § U3 ;
`PARTAGE_flux_plan.md` § 5.2, configuration EM-F ; backlog `QUAL-I2-06`). Lecture de l'ADR 0015
révisé : « écran plus grand » s'entend en pixels physiques. Méthode, précisée par délégation,
révisable par le propriétaire :

1. **Le processus voit des pixels physiques** : processus « per-monitor DPI aware » (v2 de
   préférence) ; un processus non conscient du DPI est étiré par Windows et voit des tailles
   virtualisées (note `01_ms_dpi_bureau.md`). Relevé : mode de conscience du DPI du processus
   (outil à ajouter ; winit le règle aujourd'hui, `M3_desktop.md` l. 36).
2. **La fenêtre mesure 1280 × 720 pixels physiques** : taille de la zone cliente relue en pixels
   physiques (comme `fast_window.rs` l. 277-289 le fait pour le plein écran) ; avec un facteur
   d'échelle de 200 %, c'est une fenêtre de 640 × 360 en unités logiques (CALCUL), ce qui se publie
   pour éviter toute confusion.
3. **Les pixels émis arrivent tels quels au bureau** : capture GDI du rectangle de la zone cliente
   pendant une image figée, comparée à l'image émise, tolérance 0 (méthode E-1, étape 2). Un seul
   écart invalide la configuration (filtrage, étirement, composition).
4. **Le pixel du bureau est un pixel de la dalle** : (a) le mode du bureau égale la définition
   native de la dalle (E-2) ; (b) la taille du signal égale celle de la source
   (`activeSize`, note `03_ms_signal_video.md`) ; une taille différente signifie une mise à
   l'échelle par le processeur graphique (note 03, point 2) ; (c) contrôle optique : damier de
   1 pixel dans la fenêtre, filmé de près (macro, § 4.9, point 1) à au moins 3 pixels capteur par
   pixel d'écran, pour que le moiré propre à l'échantillonnage de la caméra ne se confonde pas avec
   une mise à l'échelle : un damier net, sans battement à grande échelle, confirme la
   correspondance ; un moiré régulier ou un flou signale une mise à l'échelle par le processeur
   graphique ou le moniteur. Si (a), (b) ou (c) échoue, la configuration n'est pas une « fenêtre
   de 1280 × 720 pixels physiques » et se publie sous un autre nom (par exemple « fenêtre de
   1280 × 720 pixels du bureau, mode non natif »). L'exigence « pixel du bureau = pixel de dalle »
   est une lecture ajoutée à l'ADR 0015 § U3 (qui ne retire que l'échelle d'affichage du système),
   précisée par délégation, révisable par le propriétaire.
5. **Descripteurs** : surface réellement disponible (E-1) et dimensions physiques (E-6) de la
   fenêtre ; dimensions = 1280 × pas et 720 × pas (CALCUL sur le pas mesuré de l'hôte, E-7) ;
   définition, luminance et comportement optique de l'écran hôte (ADR 0017 § 4.1, dernier alinéa) ;
   la cadence (E-3) est celle de l'hôte, mesurée dans la fenêtre : une fenêtre peut passer par la
   composition du bureau alors que le plein écran l'évite (modèle « flip », audit
   work/i0/recherche_plateformes_natives.md (hors dépôt) § 3.8, sources marquées « à relire ») :
   la cadence du plein écran ne vaut pas pour la fenêtre. Position de la fenêtre dans l'écran
   publiée (centre, coin) : la luminance et la réponse peuvent varier selon la zone.
6. **Fréquence de l'hôte** : l'émetteur minimal est à 60 Hz ; une fenêtre sur un hôte à 120 Hz est
   une autre configuration (`PARTAGE_flux_plan.md` l. 566, précisé par délégation, révisable par
   le propriétaire). Aucun écran à 60 Hz n'a été essayé (`STATUS.md`, « Blocages et limites
   connus » ; `M3_desktop.md` l. 154) ; si l'écran hôte offre un mode à 60 Hz, ce mode fait la
   configuration EM-F à 60 Hz (relevé par E-3, jamais supposé).
7. **État du code** : l'émetteur FF1 n'émet qu'en plein écran à la définition native
   (`apps/desktop/src/main.rs` l. 26-30 ; `fast_window.rs` l. 267-275, refus si la trame diffère de
   l'écran) ; le chemin hors écran `--screen LxH` (`main.rs` l. 30-31) produit des images sans
   affichage. **La configuration EM-F n'est donc pas émissible aujourd'hui** ; elle dépend de
   l'adaptation à la surface (`IND-I2-06`, qui nomme la fenêtre). Simuler la fenêtre par un plein
   écran qui n'allume qu'un rectangle de 1280 × 720 ferait une autre configuration (bureau masqué,
   pas de cadre ni de composition de fenêtre), publiable sous son propre nom seulement.

### 4.11 Écrans de téléphone, fenêtres de navigateur, vidéoprojecteurs (arbitrage § 2)

Les mêmes méthodes s'appliquent, avec ces différences (NOT RUN partout, aucun émetteur de ces
types : ADR 0015 § U3) : téléphone, pas nominal par `xdpi` et `ydpi` (note
`08_android_metriques_ecran.md`), surface par les métriques de fenêtre, orientation relevée à chaque
changement (E-4) ; navigateur, surface et cadence avec les limites de E-1 et E-3 ; vidéoprojecteur,
E-6 et E-7 mesurés sur l'image projetée à la distance d'usage (le pas dépend de la distance de
projection : chaque distance est une configuration), E-8 en luminance de l'écran de projection
(instrument absent) et E-9 avec la technologie du projecteur.

## 5. Descripteurs de réception (ADR 0017 § 4.2)

### 5.1 R-1 Résolution nominale

- **Définition opératoire** : taille et cadence **demandées** et **obtenues** du flux livré par la
  source, et format de pixel ; jamais suffisante seule (arbitrage § 1).
- **Grandeur, unité** : px × px ; images par seconde ; format (YUV_420_888, NV12, YUY2, MJPEG…).
- **Nominal** : modes annoncés (`probe.json` → `yuv_420_888_sizes` ; Media Foundation : types de
  média de la source).
- **Méthode** : relever la demande et le mode résolu (`stats.json` → `spec`, `resolved` ;
  `meta.json` → `width`, `height`, `fps_target`) ; obtenu, lu dans les images (taille du plan) et
  dans les horodatages (cadence capteur, § 5.5).
- **Inconnu** : jamais pour la taille ; cadence obtenue « inconnu (non exposé) » si la source ne
  donne aucun horodatage (origine `DeclaredCadence`, `crates/phy/src/frame.rs` l. 80-87).

### 5.2 R-2 Surface effective capturée

- **Définition opératoire** (ADR 0017 § 4.2) : pixels du capteur occupés par la surface utile de
  l'émetteur, et échelle s en pixels de mode par pixel d'écran.
- **Grandeur, unité** : s (pixels de mode par pixel d'écran) et s en équivalent 4K (s × 3840 /
  largeur du mode, modes 16:9 : `geometrie.py` l. 25-26) ; part de la largeur et de la hauteur de
  l'image couverte par la surface (%) ; images à quatre marqueurs (%) ; résidu de recalage (px).
- **Nominal** : aucun (propriété de la prise) ; une échelle visée (fenêtre D-k4, 0,93 à 0,97 éq. 4K
  de près) est une consigne, pas une valeur.
- **Méthode** (MESURE, outils existants) : `fast-decode` sur la prise, colonnes `verrouillee`,
  `marqueurs`, `echelle`, `rms_px` de `images.csv` (`fastdecode.rs` l. 698-702) ; ou, avant la
  prise, `cadrage_g.py` (échelle médiane, minimum et maximum en éq. 4K). Parts couvertes : (largeur
  de la surface en pixels d'écran × s) / largeur du mode, et de même en hauteur (CALCUL).
- **Contrôle de cohérence** (ajouté par ce document) : relever si la colonne `echelle` varie d'une
  image à l'autre et publier son étendue. La colonne est une mesure par image : homographie ajustée
  sur les marqueurs de l'image, échelle = racine du jacobien au centre de la zone de données
  (`crates/fast/src/front.rs` l. 131-160 ; affectée par `crates/fast/src/ff1/front.rs`
  l. 1372-1378 ; écrite par `apps/cli/src/fastdecode.rs` l. 1297). Dans la séance B, elle varie
  sur F-r4 (1,0162 à 1,0243) et reste à 0,9698-0,9699 sur F-r1, 1,0413-1,0414 sur F-r2 et
  0,9731-0,9732 sur F-r3 (CALCUL sur `research/reports/data/ff1_seanceB/F-r*/decode/rapport/images.csv`),
  alors que le cadrage avant la rafale F-r3 donnait 0,964 et que, à la main sur C0, l'étendue va
  de 0,34 % à 4,85 % par seconde (`C0_calage.md` § 5.2). Sa constance à 0,01 % près sur F-r1 à F-r3
  est un fait de ces prises, à expliquer (tenue, voir R-7 et § 7.2).
- **Incertitude, relevés** : médiane, minimum et maximum sur toutes les images verrouillées de la
  prise ; à la main, l'étendue est la grandeur utile (de 0,34 % à 4,85 % par seconde sur C0,
  `C0_calage.md` § 5.2).
- **Inconnu** : « inconnu (NOT RUN) » si aucune image n'est verrouillée (la prise se publie alors
  comme non verrouillée, pas avec une échelle supposée) ; pour une source sans décodeur du projet
  (webcam aujourd'hui), « inconnu (NOT RUN) ».

### 5.3 R-3 Résolution optique réelle, y compris pour un récepteur tenu à la main

- **Définition opératoire** : plus petit détail de l'écran effectivement résolu après optique, mise
  au point, bougé, dématriçage et traitement de l'image. Mesurée par la **réponse en contraste** à
  des barres : pour chaque largeur de barre w (pixels d'écran) et chaque orientation, rapport de
  contraste RC(w) = (moyenne haute − moyenne basse) / (rampe(haut) − rampe(bas)) mesuré sur les
  cellules centrales des barres (`research/lab/docs/METRIQUES.md` § 6, `spatial_freq`). La résolution
  optique réelle est publiée comme **w50 et w10** : plus petites largeurs de barre, en pixels
  d'écran et en pixels de mode (w × s), dont RC dépasse 0,5 et 0,1 (seuils précisés par délégation,
  révisables par le propriétaire ; analogues des usages MTF50 et MTF10 décrits par la source
  secondaire, note `12_imatest_nettete_source_secondaire.md`, qui avertit que le bruit pèse
  fortement au seuil de 10 %). Ce n'est **pas une MTF** : barres en créneaux, sans linéarisation complète (`METRIQUES.md` § 6 le dit), et l'écran y contribue autant
  que la caméra.
- **Grandeur, unité** : w50, w10 en pixels d'écran et en pixels de mode, par orientation ; RC par
  bande (sans unité) ; distribution sur les images.
- **Nominal** : aucun ; la taille du mode n'en est pas un (une définition nominale de 1280 × 720
  peut résoudre bien moins de 1280 lignes).
- **Méthode** (MESURE ; mire `spatial_freq` de `lab-tx`, largeurs 1, 2, 3, 4, 6, 8, 12 et 16 cellules,
  `calib.rs` l. 25-26 ; à cellule de 1 pixel d'écran, ces largeurs sont des pixels d'écran) :
  1. Prise dans le mode et à l'échelle s de l'usage déclaré (même distance que la prise de
     réception), avec la tenue d'usage (main pour un téléphone, D-k1 ; position d'usage pour une
     webcam), réglages caméra de la prise ; traitements (NR, accentuation) **relevés** et, si la
     caméra les offre, coupés ; une prise de contrôle avec les traitements actifs mesure leur
     effet (l'accentuation gonfle le contraste apparent, note 12).
  2. Au moins 300 images (10 s à 30 i/s) ; RC calculé **image par image** (le labo moyenne
     aujourd'hui sur les images : `contrast_mean`, `contrast_std` des damiers ; à étendre à la mire
     de fréquences).
  3. **Séparer les causes de flou à la main** : pour chaque image, vitesse du centre et vitesse
     d'échelle, pose, distance de mise au point (`frames.jsonl`) ; flou de bougé = vitesse × pose
     (CALCUL). `bouge.py` calcule ces grandeurs à partir des bords lus par `bords.py` sur les images
     brutes (`luma.raw`), mais ne publie qu'un **maximum par rafale**
     (`flou_bouge_max_cellules_a_8ms_CALCUL`, `bouge.py` l. 278-287) : le tri par image exige
     d'étendre `bouge.py` à une sortie par image (outil, `IND-I2-08`). Publier w50 et w10 (a) sur
     les images dont le flou de bougé est inférieur à 0,25 pixel d'écran (résolution « statique » :
     optique, mise au point, traitement) et (b) sur toutes les images (résolution « d'usage »).
     L'écart entre (a) et (b) est l'effet du mouvement. Si moins de 30 images remplissent (a), on
     l'écrit.
  4. **Mise au point** : publier la distance de mise au point rapportée, son étendue sur la prise et
     la distance écran-caméra mesurée au mètre ruban, déclarée avec ± 1 cm ; à défaut, écrire
     « inconnu (NOT RUN) ». L'estimation de `cadrage_g.py` (l. 117-120) repose sur une distance
     supposée (`--distance-cm`, champ `distance_supposee_cm`, l. 52) et ne sert pas de distance
     mesurée (en séance B, « 26 à 28 cm selon l'outil de cadrage (ESTIMATION) »,
     `FF1_seanceB.md` l. 79). La distance rapportée par Camera2 se compte depuis la surface avant
     de l'objectif (`CaptureRequest`, `LENS_FOCUS_DISTANCE`, lue le 2026-12-07, note 07) ; un écart
     de plus de quelques centimètres avec la distance au mètre ruban signale une défocalisation ou
     une distance mal relevée.
  5. **Traitement du téléphone** : publier les modes effectifs (NR, accentuation, stabilisation,
     correction de distorsion : `stats.json` → `effective_first`, `effective_last`) ; un mode
     « non annoncé » se publie tel quel (avertissement « dc » de F-r3).
  6. **Contrôle croisé opérationnel** : plus petite taille de cellule binaire décodée sans erreur
     de bloc à la même échelle (campagne `densite_ecranA.json`, ou types du programme de la prise) ;
     publiée à côté, jamais à la place de w50.
- **Instrument manquant** : mire imprimée ou à bord incliné ; la mire affichée est le substitut,
  limité par l'écran (ses pixels, sa réponse) ; une mire imprimée filmée dans les mêmes conditions
  séparerait l'écran de la caméra (outil à prévoir, non nécessaire pour décrire le couple).
- **Incertitude, relevés** : dispersion de RC sur les images (p10, médiane, p90) ; trois prises par
  mode et par distance pour une valeur publiée ; à la main, chaque prise est une nouvelle pose.
- **Inconnu** : « inconnu (NOT RUN) » tant que la mire n'a pas été filmée ; un indice opérationnel
  déjà mesuré (cellule décodée) se publie à côté, sous son nom.

### 5.4 R-4 Bruit

- **Définition opératoire** : écart-type temporel du niveau capté sur un aplat de l'écran, pour
  chaque niveau émis, dans les conditions déclarées de la prise ; et le rapport signal sur bruit
  SNR = (μ_blanc − μ_noir) / σ, à la manière du rapport de sortie de l'EMVA 1288 (note
  `09_emva_1288.md`), mais **à travers l'objectif et l'écran** : ce n'est pas une mesure EMVA 1288.
  Indicateurs opérationnels publiés à côté : erreur dure et information mutuelle par cellule à la
  taille de cellule de la prise (diagnostic référencé).
- **Grandeur, unité** : σ en codes (0 à 255) par niveau ; SNR (sans unité, et en dB = 20 log10) ;
  bruit spatial résiduel (`noise_std`) ; erreur dure (%) ; information mutuelle (bit par cellule).
- **Nominal** : aucun.
- **Méthode** (MESURE, outils existants, jamais appliqués à l'écran) : campagne d'aplats du labo
  (`photometrie_ecranA.json`) dans le mode, la pose, l'ISO et à l'échelle de la prise ; lire
  `report.json` → `calibration` → `flat` (`noise_std`, `temporal_std_of_bin_means`,
  `uniformity_min_over_max`) et `transfer.csv` (`resid_std` par niveau) (`METRIQUES.md` § 4.1 et
  § 6) ; SNR par CALCUL. Pour une prise de réception FF1 : diagnostic référencé
  (`ff1-labreplay ff1-run`, erreur dure, information mutuelle, carte par zones).
- **Incertitude, relevés** : au moins 60 images par palier ; une campagne par mode et par réglage ;
  l'erreur dure se publie avec son nombre de cellules (par exemple 30 062 665 sur 682 669 750 pour
  F-r3, `diag/summary.txt`).
- **Inconnu** : « inconnu (NOT RUN) » pour σ et SNR tant que les aplats n'ont pas été filmés ;
  l'indicateur opérationnel, s'il existe, se publie à côté.

### 5.5 R-5 Cadence utile

- **Définition opératoire** : images par seconde **réellement livrées au décodeur**, distinctes de la
  cadence obtenue de la caméra : images reçues de la source, moins les images perdues par la source,
  refusées ou retirées par le pipeline, divisées par la durée d'horloge capteur ; avec la régularité
  des intervalles et les états jamais vus qui en résultent.
- **Grandeur, unité** : i/s (cadence capteur, cadence enregistrée, cadence utile) ; intervalles
  (médiane, p99, maximum, en ms) ; images perdues (nombre, plus longue série) ; états jamais vus.
- **Nominal** : cadence demandée (`spec.fps`).
- **Méthode** (MESURE) :
  - **Hors ligne** (application de capture du labo) : `stats.json` → `timing.sensor_fps`,
    `recorded_fps`, `frames.dropped_total`, `max_dropped_run`, `pool_drops` ; intervalles par
    `frames.jsonl` (`dropped_before`) ; tout ce qui est enregistré est livré au décodeur hors ligne :
    cadence utile = cadence enregistrée.
  - **Temps réel** (application ou réception sur ordinateur) : compteurs du pipeline
    (`crates/fast/src/ff1/realtime.rs` l. 388-474 : `submitted`, `accepted`, `refused_queue_full`,
    `evicted_predicted_covered`, `frames_processed`, `states_never_seen`, `wall_s`) ; cadence
    utile = `frames_processed` / durée capteur de la prise ; publiée avec la cadence capteur.
  - **Webcam** : horodatages de pilote des échantillons (`MFSampleExtension_DeviceTimestamp`,
    100 ns, base QPC : note `06_ms_horodatage_capture.md`) quand ils existent ; sinon images
    livrées comptées à leur arrivée dans l'application, horodatées par le compteur de performance
    du PC (origine `DeclaredCadence` pour la source, `crates/phy/src/frame.rs` l. 80-87 ; instant
    d'arrivée publié comme tel, pas comme instant de capture) ; C_vue de E-3 en contrôle (il compte
    des états par seconde, pas des images).
- **Incertitude, relevés** : sur toute la prise (au moins 60 s pour une valeur publiée seule) ;
  médiane et p99 des intervalles.
- **Inconnu** : « inconnu (NOT RUN) » pour la cadence utile en temps réel sur l'appareil tant que la
  réception temps réel n'a pas tourné (`QUAL-RT-02`) ; la cadence hors ligne se publie à part, sous
  ce nom.

### 5.6 R-6 Compression, dont la webcam MJPEG

- **Définition opératoire** : codec par lequel l'image est passée avant le décodeur, son débit
  binaire, son sous-échantillonnage de chrominance, et sa qualité quand on peut la lire ; plus les
  traitements non réversibles qui ne sont pas un codec (réduction de bruit, accentuation) au
  descripteur R-3.
- **Grandeur, unité** : codec (catégorie de `CodecKind`, `crates/phy/src/frame.rs` l. 59-78 : brut,
  PNG, JPEG ou MJPEG, H.264…) ; débit binaire mesuré (Mbit/s et octets par image : médiane, p10,
  p90) ; bits par pixel (CALCUL : octets × 8 / pixels) ; tables de quantification (MJPEG).
- **Nominal** : sous-type du type de média ouvert (`MF_MT_SUBTYPE` : `MFVideoFormat_MJPG`,
  `YUY2`, `NV12`, `H264`, note `05_ms_sous_types_video.md`) ; formats qu'une webcam UVC peut livrer
  (MJPEG, YUY2, NV12, H.264 en UVC 1.5, note `04_ms_pilote_uvc.md`).
- **Méthode, webcam MJPEG** (MESURE, NOT RUN, outil `IND-I2-05` étape O-4 à écrire) :
  1. Énumérer les types de média de la source et publier la liste (taille, cadence, sous-type) :
     elle dit si un même mode existe en non compressé.
  2. Pendant la prise, garder le flux natif tel qu'il sort (aucun réencodage : protocole à deux
     récepteurs, § 3.3) et relever la taille de chaque échantillon : débit = somme des tailles /
     durée (horodatages) ; distribution par image.
  3. Extraire les tables de quantification (segments DQT) d'un échantillon par seconde et les
     publier ; leur changement pendant la prise signale une qualité variable selon le contenu.
  4. **Effet de la compression** : si la webcam offre le même mode en YUY2 ou NV12, deux prises
     consécutives, même position, même émission, l'une en MJPEG, l'autre en non compressé ;
     comparer erreur dure et information mutuelle par type (diagnostic référencé) et la réponse en
     contraste (R-3). Sinon, comparer au même programme filmé par un récepteur non compressé à la
     même échelle s (par exemple la prise GC-E4 de la séance G, protocole § 1.4), en information
     seulement (deux capteurs diffèrent aussi).
- **Méthode, téléphone** : `ImageReader` YUV_420_888 ; seul le plan de luminance est lu : codec
  « aucun (brut de l'ISP) », publié « aucune compression » (pas « inconnu »), avec les traitements
  effectifs (R-3, point 5).
- **Incertitude, relevés** : débit sur toute la prise ; un relevé de tables par seconde.
- **Inconnu** : débit « inconnu (non exposé) » pour une source qui livre des images déjà décodées
  sans dire leur codec (navigateur, lunettes) ; codec « inconnu (non exposé) » dans ce cas, avec
  l'indice que donnerait une analyse des artefacts de blocs (HYPOTHÈSE, publiée comme telle).

### 5.7 R-7 Mouvement

- **Définition opératoire** : tenue (main, support, porté), mouvement mesuré de l'écran dans
  l'image pendant la prise (vitesse du centre, vitesse et étendue d'échelle, rotation), flou de
  bougé à la pose de la prise, et obturateur déroulant (durée de lecture), qui déforme un écran en
  mouvement.
- **Grandeur, unité** : tenue (catégorie déclarée) ; vitesse du centre (px éq. 4K/s : médiane, p95,
  maximum) ; étendue d'échelle (% par seconde) ; rotation (degrés) ; flou de bougé (cellules ou
  pixels d'écran, CALCUL : vitesse × pose) ; obturateur déroulant (ms).
- **Nominal** : obturateur déroulant rapporté par Camera2 (`rolling_shutter_skew_ns`) ; aucune
  valeur nominale de mouvement.
- **Méthode** (MESURE ; outils de C0, `research/reports/data/c0_calage/geometrie/`) : `bords.py` sur
  les images brutes (`luma.raw`) de la prise, puis `geometrie.py` et `bouge.py` sur `images.csv`,
  `frames.jsonl` et `bords_<étape>.csv` (`bouge.py` l. 9-11) ; colonnes de `bouge.csv` (`bouge.py`
  l. 278-287 ; maxima et centiles par rafale). Sans le brut, seule la dérive d'échelle (colonne
  `echelle` de `images.csv`) est mesurable ; vitesse du centre, rotation et flou : « inconnu
  (NOT RUN) », brut supprimé ou absent (cas déjà rencontré : « NOT RUN (luma.raw du cadrage
  supprimé après analyse) », `bouge.csv` de C0). Pour une webcam : mêmes calculs une fois le
  front du projet appliqué au flux ; une webcam fixée a un mouvement faible mais non nul (vibration,
  mise au point automatique), mesuré de la même façon.
- **Incertitude, relevés** : toute la prise ; le pas de lecture de `bouge.py` (une image sur 1, 2,
  3 ou 6) est publié.
- **Inconnu** : tenue jamais inconnue ; mouvement « inconnu (NOT RUN) » si la prise n'a pas été
  analysée ; obturateur « inconnu (non exposé) » pour une source qui ne le rapporte pas
  (`Capabilities.reports_readout_skew`, `crates/phy/src/frame.rs` l. 395-396).

### 5.8 R-8 Capacités de calcul

- **Définition opératoire** : coût de la chaîne de réception rapporté à la cadence, soit la grandeur
  R_calc de CU-4 (ADR 0015) : images traitées par seconde par **toute la chaîne** du récepteur
  limité au type universel, **un seul fil de calcul**, divisées par la cadence de capture de la
  classe ; mesurée à l'état bridé. À côté, en NOMINAL : processeur, cœurs et fréquences, mémoire.
- **Grandeur, unité** : R_calc (sans unité) ; coût par étage (ms par image ou par état, p50 et p95) ;
  fils occupés ; état thermique et températures ; mémoire du processus (Mio).
- **Nominal** : fiche du système (cœurs, fréquences nominales, mémoire ; le banc les relève :
  `FF1_L8_banc_S24.md` § 1).
- **Méthode** (TEST de coût, jamais un débit ; CU-4) :
  1. Enregistrement sans perte de la classe (ADR 0015 § U4, règles communes), d'une émission qui
     porte aussi les types rapides (CU-4 : « sur un flux qui porte aussi les types rapides
     (émission de CU-5) »), rejoué en boucle par
     le banc (`research/tools/ff1_bench_phone.sh`, sous-commandes `prepare`, `run`, `soutenu`) ;
  2. trois minutes de charge préalable (bridage installé en 2 à 3 minutes,
     `FF1_L8_banc_S24.md` § 0) ;
  3. **un fil** de front et toute la chaîne ; R_calc = débit d'images tenu sans perte / cadence de
     capture, obtenu par un balayage de vitesses (×1, ×1,25, ×1,5, ×2, déjà prévu par le banc)
     resserré autour du dernier palier tenu ; trois exécutions, la plus lente fait foi (CU-4) ;
  4. relevés thermiques et de fréquences du banc (`soutenu`, toutes les 30 s).
  Pour un ordinateur (webcam), le même binaire de banc compilé pour Windows
  (`ff1_bench_phone.sh prepare` le construit) sur le rejeu de l'enregistrement de la webcam.
- **Limite** : le banc mesure aujourd'hui FF1 4K, plusieurs fils de front, caméra arrêtée, processus
  lancé par adb (`FF1_L8_banc_S24.md` § 5) ; le type universel n'est pas désigné : R_calc au sens de
  CU-4 est NOT RUN.
- **Incertitude, relevés** : trois exécutions d'au moins 600 états du type universel (CU-4) ; pire
  des trois.
- **Inconnu** : « inconnu (NOT RUN) » ; une borne tirée d'une autre mesure peut être publiée à côté
  (exemple au § 7.2).

### 5.9 Correspondance avec la fiche provisoire du protocole à deux récepteurs

Les méthodes ci-dessus remplacent celles du § 2.3 de `DEUX_RECEPTEURS_protocole.md`, comme ce
protocole le prévoit : « Résolution nominale » → R-1 ; « Surface effective capturée » → R-2 (avec
le contrôle de la colonne `echelle`) ; « Résolution optique réelle » → R-3 (w50 et w10 au lieu de
« information par taille de cellule », qui devient le contrôle croisé du point 6) ; « Bruit » → R-4 ;
« Cadence utile » → R-5 ; « Compression » → R-6 ; « Mouvement » → R-7 ; « Capacités de calcul » →
R-8. Les champs « Identité » et « pose et gain » restent des champs ajoutés hors descripteurs.
Aucune modification de ce protocole n'est faite ici (fichier suivi) ; la phrase de son § 2.3 qui
annonce le remplacement suffit, et la ligne de backlog proposée (§ 9) le consigne.

## 6. Références publiques des méthodes classiques

| Domaine | Référence | Adresse | Lue le | État |
|---|---|---|---|---|
| Pixels physiques et DPI (Windows) | High DPI Desktop Application Development on Windows | https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows | 2026-12-07 | lue (note 01) |
| Taille annoncée du moniteur | WmiMonitorBasicDisplayParams | https://learn.microsoft.com/en-us/windows/win32/wmicoreprov/wmimonitorbasicdisplayparams | 2026-12-07 | lue (note 02) |
| Signal vidéo (fréquence, taille active) | DISPLAYCONFIG_VIDEO_SIGNAL_INFO | https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-displayconfig_video_signal_info | 2026-12-07 | lue (note 03) |
| Webcam UVC | USB Video Class Driver Overview | https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/usb-video-class-driver-overview | 2026-12-07 | lue (note 04) ; spécification UVC : NON VÉRIFIÉ |
| Formats de capture | Video Subtype GUIDs | https://learn.microsoft.com/en-us/windows/win32/medfound/video-subtype-guids | 2026-12-07 | lue (note 05) |
| Horodatage webcam | MFSampleExtension_DeviceTimestamp | https://learn.microsoft.com/en-us/windows/win32/medfound/mfsampleextension-devicetimestamp | 2026-12-07 | lue (note 06) |
| Caméra Android | CameraCharacteristics | https://developer.android.com/reference/android/hardware/camera2/CameraCharacteristics | 2026-12-07 | lue en partie (note 07) |
| Caméra Android, valeurs des constantes | CameraMetadata | https://developer.android.com/reference/android/hardware/camera2/CameraMetadata | 2026-12-07 | lue en partie : valeurs de `LENS_INFO_FOCUS_DISTANCE_CALIBRATION_*` (note 07) |
| Caméra Android, distance de mise au point | CaptureRequest | https://developer.android.com/reference/android/hardware/camera2/CaptureRequest | 2026-12-07 | lue en partie : définition de `LENS_FOCUS_DISTANCE` (note 07) |
| Écran Android | DisplayMetrics | https://developer.android.com/reference/android/util/DisplayMetrics | 2026-12-07 | lue (note 08) |
| Bruit et sensibilité d'une caméra | EMVA 1288 Release 4.0 General | https://www.emva.org/wp-content/uploads/EMVA1288General_4.0Release.pdf | 2026-12-07 | lue en partie (note 09) |
| Mesure des afficheurs | ICDM, IDMS | https://www.sid.org/Standards/ICDM | 2026-12-07 | page lue ; norme NON VÉRIFIÉ (note 10) |
| Réponse en fréquence spatiale | ISO 12233 | https://www.iso.org/standard/71696.html | 2026-12-07 | 403 : NON VÉRIFIÉ (note 11) |
| Réponse en fréquence spatiale (secondaire) | Sharpness (éditeur de logiciel) | https://www.imatest.com/docs/sharpness/ | 2026-12-07 | lue en partie, source secondaire (note 12) |
| Identification des moniteurs | VESA E-EDID | aucune | non consultée | NON VÉRIFIÉ (note 13) |
| Scintillement, échantillonnage d'une photodiode | CIE TN 006:2016 | https://files.cie.co.at/Pubs/TN/CIE_TN_006-2016.pdf | 2026-12-06 (lot ETU-1) | lue en partie : `research/reports/data/confort_visuel/notes/08_cie_tn006_2016.md` ; non relue le 2026-12-07 |
| Modulation des LED | IEEE Std 1789-2015 | https://standards.ieee.org/ieee/1789/4479/ | 2026-12-06 (lot ETU-1) | texte NON VÉRIFIÉ (payant) : `research/reports/data/confort_visuel/notes/09_ieee_1789_2015.md` |
| Constante d'étalonnage des posemètres (§ 4.8) | norme de posemètre | aucune | non consultée | NON VÉRIFIÉ |

## 7. Fiche remplie à titre d'exemple : couple de référence

Ce que le dépôt sait **déjà**, sans aucune mesure nouvelle. Gabarits vierges :
`research/reports/data/descripteurs/gabarit_fiche_emetteur.md` et `gabarit_fiche_recepteur.md`.

### 7.1 Émetteur : écran intégré de l'ordinateur de développement (classe EU-REF), plein écran

Configuration : plein écran sans bordure, définition native, émetteur `vorqalux-tx` (wgpu, DX12,
présentation Fifo). Colonne « information » : écran externe du même poste, pour montrer l'écart
entre valeur nominale et valeur mesurée ; il ne fait pas partie du couple de référence.

| Descripteur | Valeur (EU-REF) | Nominal / mesuré | Source dans le dépôt | Étiquette | Écran externe (information) |
|---|---|---|---|---|---|
| E-1 Surface réellement disponible | 3200 × 2000 px physiques, plein écran | mesuré (taille relue et refus en cas d'écart ; capture du bureau identique au pixel, P0) | `fast_window.rs` l. 277-289 ; `M3_desktop.md` § 4 (0 écart, échelle 7) | TEST | 1920 × 1080, 0 écart (même source) |
| E-2 Définition | 3200 × 2000 ; échelle Windows 200 % ; mode natif : inconnu (NOT RUN), contrôle E-2 point 4 non fait | nominal (système) | `M3_desktop.md` l. 78 ; `FF1_seanceB.md` l. 60-61 | lu par l'outil | 1920 × 1080 ; 100 % (`M3_desktop.md` l. 77) |
| E-3 f_nom | 119,99988 Hz (winit : 120) | nominal (`QueryDisplayConfig`) | `M3_desktop.md` l. 78 ; `F-r3/diag/summary.txt` (119,99988141542548 Hz) | lu par l'outil | 74,973 Hz (winit : 75) |
| E-3 f_mes | 119,936 Hz (30 s, 2 retards) ; 119,316 et 119,505 Hz à d'autres essais ; HDR actif à ces essais | mesuré (libérations de la chaîne d'échange, P0) | `M3_desktop.md` l. 135-137 | MESURE (P0, 2026-12-02) | 74,945 et 74,934 Hz (l. 138-139) |
| E-3 f_mes, FF1, configuration de l'exemple | 119,930 Hz = (5 518 − 1) / 46,002 s ; 3 présentations en retard, 3 rafraîchissements manqués estimés ; HDR inactif ; mesure ponctuelle | mesuré (libérations de la chaîne d'échange) | `research/reports/data/ff1_seanceB/F-r3/tx_bilan.json` (`window.presents`) ; formule de `apps/desktop/src/fast_window.rs` l. 600 | CALCUL sur MESURE (séance B, 2026-12-04) | inconnu (NOT RUN) |
| E-3 f_mes, autre condition | 115,8 Hz (−3,5 %), HDR actif, PC chargé, 116 rafraîchissements manqués estimés en 28 s | mesuré (`lab-tx`) | `LAB_seance1_premier_contact.md` l. 26 et l. 31 | MESURE (2026-12-03) ; cause supposée (calcul de fond) : HYPOTHÈSE du rapport | sans objet |
| E-3 C_exp(6) | 20,000 états/s (nominal 19,99998), 0 état prolongé sur 622 pendant la rafale, 2 sur 920 sur l'émission ; HDR inactif | mesuré (journal FF1) | `research/reports/data/ff1_seanceB/F-r3/tx_check.json` | MESURE (séance B, 2026-12-04) | inconnu (NOT RUN) |
| E-3 C_vue(6) | 19,978 états/s (horloge du téléphone), soit (621 − 1) / 31,034 s : 620 intervalles de compteur rapportés à la durée de la capture, pas la convention de l'étape 4 ; l'écart avec C_exp vient du comptage, pas des horloges | mesuré (récepteur) | `FF1_seanceB.md` l. 157-158 ; `F-r3/decode/rapport/summary.json` (`states_per_s`) ; `apps/cli/src/fastdecode.rs` l. 1456-1462 | MESURE (décodage hors ligne) ; décomposition : CALCUL | inconnu (NOT RUN) |
| E-3 à 60 Hz | inconnu (NOT RUN) : aucun mode à 60 Hz essayé | sans objet | `STATUS.md`, « Blocages et limites connus » | NOT RUN | sans objet |
| E-4 Orientation | paysage (3200 > 2000, définition relue) ; rotation 0 degré déclarée, non relevée par l'outil ; aucun changement déclaré | nominal (définition) et déclaré (rotation) | `displays.rs` l. 13-44 (aucun champ de rotation) ; le masque 15 sur 932 images de F-r3 ne dit que la présence des marqueurs (§ 4.4) | déclaré | paysage (définition relue) |
| E-5 Type d'afficheur | écran fixe intégré d'ordinateur portable, plein écran natif | déclaré | `FF1_seanceB.md` l. 60 (« Écran intégré du portable ») | déclaré | écran externe (PL2792H) |
| E-6 Dimensions physiques | inconnu (NOT RUN) ; taille EDID non relevée (aucun outil) | sans objet | `CONFORT_VISUEL_analyse.md` l. 294-295 (« Le pas de l'écran d'EU-REF n'est pas écrit dans le dépôt ») | NOT RUN | inconnu (NOT RUN) |
| E-7 Pas de pixel | inconnu (NOT RUN). À côté, ordre de grandeur optique 0,108 à 0,116 mm (§ 4.7), soit une diagonale de 409 à 438 mm (CALCUL : 0,1085 et 0,1160 × 3 773,6 pixels de diagonale), **non retenu comme mesure** | sans objet | § 4.7 ci-dessus | CALCUL sur HYPOTHÈSES | inconnu (NOT RUN) |
| E-8 Luminance | cd/m² : inconnu (instrument absent). Relatif : blanc de la rampe capté 206, noir 7,6 (codes, pose 8 ms, ISO 77, HDR actif ; non linéarisés, pas une luminance) | mesuré (substitut 1, partiel) | `LAB_seance1_premier_contact.md` l. 144 ; `PLAN_EXPERIENCES.md` (a) (« la luminance absolue (pas de photomètre) ») | MESURE (codes captés) | inconnu (NOT RUN) |
| E-8 Réglage de luminosité, luminosité automatique | inconnu (NOT RUN) | sans objet | aucune pièce | NOT RUN | inconnu (NOT RUN) |
| E-9 Technologie, revêtement | inconnu (NOT RUN) | sans objet | aucune pièce | NOT RUN | inconnu (NOT RUN) |
| E-9 HDR | actif par défaut ; coupé pour les séances B, C0, G (contrôle à chaque rafale) | nominal (système) | `M3_desktop.md` l. 78 ; `FF1_seanceB.md` l. 61 ; `research/lab/docs/SEANCE_G.md` § 1 | lu par l'outil | couleur avancée inactive, gamut étendu imposé (l. 77) |
| E-9 VRR | « non défini » (fréquence variable non vérifiée) | nominal (registre) | `M3_desktop.md` l. 80-82 ; `FF1_seanceB.md` l. 62-63 | lu par l'outil | idem |
| E-9 Modulation du rétroéclairage, réponse temporelle, courbe de tons | inconnu (NOT RUN) ; campagnes `temps` et `photometrie` écrites, jamais filmées | sans objet | `STATUS.md`, ligne « Optical Lab, séance 1 » | NOT RUN | inconnu (NOT RUN) |
| Processeur graphique de sortie | Intel 8086:A788 | nominal | `M3_desktop.md` l. 78 | lu par l'outil | NVIDIA 10DE:28A0 |

Configuration « fenêtre de 1280 × 720 pixels physiques » sur cet écran (EM-F) : non émissible
aujourd'hui (§ 4.10, point 7) ; tous ses descripteurs : inconnu (NOT RUN). Dimensions attendues si
l'ordre de grandeur optique se confirmait : environ 139 à 148 mm × 78 à 84 mm (CALCUL :
1280 × 0,1085 à 0,1160 ; 720 × 0,1085 à 0,1160), **non publiables** avant E-6.

### 7.2 Récepteur : Galaxy S24+ (classe RU-REF), prise F-r3 de la séance B

Appareil : Samsung SM-S926B, Android 17 (API 37), caméra arrière principale (`FF1_seanceB.md`
l. 73-74). Prise : F-r3, 2026-12-04, application de capture du labo (pas l'application du
produit), 3840 × 2160 en luminance seule, décodée hors ligne sur PC (`FF1_seanceB.md` § 1 et
§ 2). Tenue : à la main, selon le rectificatif consigné dans `STATUS.md` (« Réponses de
l'utilisateur (19 h 45) » : toutes les séances antérieures, séance B comprise, étaient à la main) ;
le rapport de la prise écrit au contraire « Téléphone posé sur son support » (`FF1_seanceB.md`
l. 80), et l'échelle de F-r3 est constante à 0,01 % près : les sources se contredisent (ligne R-7
et § 8) ; la déclaration du propriétaire reste la valeur publiée.

| Descripteur | Valeur | Nominal / mesuré | Source dans le dépôt | Étiquette |
|---|---|---|---|---|
| R-1 Résolution nominale (prise) | demandé 3840 × 2160 à 30 i/s, YUV_420_888, luminance seule ; obtenu 3840 × 2160, AE [30, 30], durée d'image 33 333 000 ns | nominal (demande) et mesuré (rapporté) | `F-r3/capture/stats.json` (`spec`, `resolved`, `effective_first`) | MESURE |
| R-1 Modes offerts | 23 tailles YUV_420_888 annoncées, de 4080 × 3060 à 176 × 144 ; 30 i/s au plus jusqu'à 2560 × 1440 (et 2336 × 1080), 60 i/s pour 1920 × 1440 et en dessous, dont 1920 × 1080, 1280 × 720, 640 × 480 et 640 × 360 ; 960 × 540 non offert ; vidéo à haute cadence 1280 × 720 et 1920 × 1080 à 120 et 240 i/s | nominal (annoncé) | `research/reports/data/lab_seance1_20261203/probe.json` (`yuv_420_888_sizes`, `high_speed_video`) | lu par l'outil |
| R-1 Application du produit, temps réel FF1 | 3840 × 2160 à 30 i/s seulement, pose manuelle exigée | nominal (code) | `apps/android/app/src/main/java/com/vorqalux/receiver/camera/FastCameraPlan.kt` l. 83-108 | lu dans le code |
| Capteur (caractéristiques) | 4080 × 3060 photosites, 8,16 × 6,12 mm (2,0 µm, CALCUL), focale 5,4 mm, f/1,8, pose 85 µs à 100 ms, ISO 25 à 3200, horodatages REALTIME, `MANUAL_SENSOR` ; aucune correction de distorsion annoncée | nominal (Camera2) | `research/reports/data/lab_seance1_20261203/probe.json` | lu par l'outil |
| R-2 Surface effective capturée | rafale : s = 0,9732 (médiane), 0,9731 à 0,9732 (constance à expliquer, § 5.2) ; 932 images verrouillées sur 932, toutes à quatre marqueurs ; parts couvertes 81,1 % de la largeur et 90,1 % de la hauteur (CALCUL : 3200 × 0,9732 / 3840 ; 2000 × 0,9732 / 2160). Cadrage avant la rafale (CONTRÔLE) : 0,964 | mesuré | `F-r3/decode/rapport/images.csv` ; cadrage : `FF1_seanceB.md` l. 47 | MESURE ; parts : CALCUL |
| R-3 Résolution optique réelle (w50, w10) | inconnu (NOT RUN) : mire de fréquences jamais filmée | sans objet | `STATUS.md`, ligne « Optical Lab, séance 1 » | NOT RUN |
| R-3 Indice opérationnel | cellules de 2 px décodées sans perte de bloc (code 3) à s ≈ 0,964 ; à s = 0,92 (séance 1), binaire de 1 px : erreur symbole 30 %, 0,15 bit par symbole, non décodable ; étages Haar de 1 px perdus | mesuré | `FF1_seanceB.md` l. 47 ; `LAB_seance1_premier_contact.md` l. 129-136 | MESURE (décodage hors ligne ; séance 1 : PRÉLIMINAIRE) |
| R-3 Traitements effectifs | réduction de bruit OFF, accentuation OFF, OIS 0, stabilisation vidéo 0, correction de distorsion non annoncée (avertissement « dc ») ; mise au point verrouillée à 3,264 dioptries | mesuré (rapporté par le résultat de capture) | `F-r3/capture/stats.json` (`effective_first`, `effective_last`, `warnings`) | MESURE |
| R-4 Bruit (σ, SNR sur aplats) | inconnu (NOT RUN) | sans objet | aucune campagne d'aplats filmée | NOT RUN |
| R-4 Indicateurs opérationnels | erreur dure 4,404 % (30 062 665 cellules sur 682 669 750), pilotes 4,226 % ; information mutuelle 0,8620 bit par cellule ; bord gauche 9,24 %, centre 0,27 à 0,95 % | mesuré | `F-r3/diag/summary.txt` ; `FF1_seanceB.md` l. 223-233 | REJEU en coset sur MESURE |
| R-5 Cadence utile, hors ligne | 932 images enregistrées sur 932, 0 perdue ; cadence capteur et enregistrée 29,99977 i/s ; toutes livrées au décodeur hors ligne | mesuré | `F-r3/capture/stats.json` (`frames`, `timing`) | MESURE |
| R-5 Cadence utile, temps réel sur l'appareil | inconnu (NOT RUN) ; tenue de 30 i/s avec aperçu actif non vérifiée | sans objet | `FF1_L8_android.md` § 12.2 ; backlog `QUAL-RT-02` | NOT RUN |
| R-6 Compression | aucune (plan Y de YUV_420_888, brut de l'ISP) | nominal (format) | `stats.json` (`spec.chroma` faux, `resolved`) ; `research/lab/docs/CAPTURE_ANDROID.md` § 2 | lu par l'outil |
| R-7 Mouvement, tenue | à la main, déclaration du propriétaire (`STATUS.md`, 19 h 45). Le rapport de la prise écrit « posé sur son support » (`FF1_seanceB.md` l. 80). L'échelle de F-r3 est constante à 0,01 % près sur 932 images, contre 0,34 à 4,85 % par seconde à la main sur C0 : les sources se contredisent, à trancher par le propriétaire | déclaré | `STATUS.md` (rectificatif cité ci-dessus) ; `FF1_seanceB.md` l. 80 ; `F-r3/decode/rapport/images.csv` ; `C0_calage.md` § 5.2 | déclaré |
| R-7 Mouvement mesuré, F-r3 | dérive d'échelle : 0,9731 à 0,9732 sur la rafale (colonne `echelle`) ; vitesse du centre, rotation, flou : inconnu (NOT RUN), `bords.py` et `bouge.py` non appliqués à la séance B ; disponibilité du brut de F-r3 à vérifier (`check.txt` : « brut = local », 7,2 Gio) | mesuré (échelle) | `F-r3/decode/rapport/images.csv` ; `F-r3/check.txt` | MESURE (échelle) ; NOT RUN (le reste) |
| R-7 Mouvement mesuré, autres prises à la main (C0) | vitesse du centre jusqu'à 479,6 px éq. 4K/s ; étendue d'échelle par seconde 0,34 % à 4,85 % ; rotation jusqu'à 0,68 degré ; flou de bougé jusqu'à 1,90 cellule à 8 ms | mesuré (C0) | `C0_calage.md` § 5.2 | MESURE ; flou : CALCUL |
| R-7 Obturateur déroulant | 6,54 ms en 3840 × 2160 (8,72 ms en 4080 × 3060) | mesuré (rapporté par Camera2) | `F-r3/capture/stats.json` ; `LAB_seanceA.md` l. 100 | MESURE (valeur rapportée) |
| R-8 Matériel | dix cœurs en quatre classes (1 959, 2 592, 2 900, 3 207 MHz nominaux), 11,2 Gio | nominal (relevé par le banc) | `FF1_L8_banc_S24.md` § 0 et § 1 | TEST |
| R-8 R_calc (CU-4) | inconnu (NOT RUN). Ordre de grandeur pour FF1 4K (pas le type universel) : bridé, ≈ 14,9 images par seconde à un fil pour le front seul (1 000 / 67, coût **médian** du front, réglage `suivi_n2`, plusieurs fronts en parallèle ; le coût moyen n'est pas publié), d'où R_calc de l'ordre de 0,5 au plus à 30 i/s pour la chaîne FF1 (CALCUL sur TEST, borne indicative : elle ne tient que si le coût moyen dépasse le médian, ce que suggère p95 = 125 ms sans le démontrer) | sans objet | `FF1_L8_banc_S24.md` § 0, § 1 (l. 54, réglage) et § 3 (l. 87-94) | CALCUL sur TEST |
| R-8 Tenue multifil (information) | FF1 4K, 20 états/s, code 3 : tenu dans la durée avec 4 fils de front ; marge du téléphone bridé entre ×1,25 et ×1,5 ; pic mémoire 315 à 386 Mio | mesuré (banc, caméra arrêtée) | `FF1_L8_banc_S24.md` § 0 | TEST |

## 8. Ce qui reste ouvert

| Point | État | Ce qui le fermera |
|---|---|---|
| Relevés des descripteurs du couple de référence selon ces méthodes | NOT RUN | `QUAL-I2-07` proposée (§ 9) |
| Luminancemètre et photodiode rapide | absents | décision du propriétaire (`QUAL-I2-08` proposée) ; d'ici là, substituts du § 4.8 et du § 4.9 |
| Lecture de la taille EDID, du mode du signal, de l'orientation et du mode DPI dans l'émetteur ; auto-test de rendu pour FF1 et pour une fenêtre ; mire de bord ; analyse de la mire de fréquences image par image | outils absents | `IND-I2-08` proposée |
| Émission FF1 en fenêtre (configuration EM-F) | impossible aujourd'hui (`fast_window.rs` l. 267-275) | adaptation à la surface (`IND-I2-06`) ; dépendance proposée de `QUAL-I2-06` |
| Écran à 60 Hz | aucun essayé | mode à 60 Hz d'un écran du poste, s'il existe, ou écran natif de 1280 × 720 (matériel du propriétaire) |
| Colonne `echelle` constante sur F-r1 à F-r3 (variable sur F-r4) | mesure par image (§ 5.2) ; constance à expliquer | confrontation avec la tenue déclarée (ligne suivante) |
| Tenue de la séance B | `FF1_seanceB.md` l. 80 (« posé sur son support ») et l'échelle constante de F-r1 à F-r3 contredisent le rectificatif de `STATUS.md` (« à la main ») | question au propriétaire, sans conclure ; sa déclaration reste la valeur publiée |
| C_vue et C_exp | conventions de comptage différentes dans les pièces existantes (§ 4.3) ; désaccord des horloges PC et téléphone non mesuré | convention de l'étape 4 du § 4.3 appliquée par l'outil d'extraction (`IND-I2-08`) |
| Exemple « 74,973 Hz et non « 75 Hz » » de l'ADR 0017 § 4.1 et d'`INTEROPERABILITY_PLAN.md` § 7.1 | c'est une fréquence nominale rationnelle (`QueryDisplayConfig`, `M3_desktop.md` § 3), pas une mesure | révision du libellé à proposer au propriétaire (fichiers suivis, hors de ce lot) |
| États déchirés (ADR 0017 § 4.1) | aucune méthode de comptage côté caméra (§ 4.3, étape 2) | méthode à écrire (frontière entre deux compteurs contre défilement de l'obturateur) |
| Capture webcam (R-5, R-6 pour RU-W) | aucune | `IND-I2-05` (O-4, O-5) ; webcam (`QUAL-2RX-01`) ; un fichier `research/reports/RX_DESKTOP_webcam_etude.md`, non committé, existe dans l'arbre de travail au moment de ce lot et n'a pas été lu : sa cohérence avec R-5 et R-6 est à contrôler à l'intégration |
| R_calc à un fil, toute la chaîne, type universel | NOT RUN | désignation d'un candidat, enregistrement sans perte, banc à un fil (CU-4) |
| Texte de l'IDMS, d'ISO 12233, de la spécification UVC, d'E-EDID | NON VÉRIFIÉ | lecture par une voie admise ; confrontation des méthodes E-6, E-8, E-9 et R-3 |
| Hypothèse de 14 pouces pour EU-REF dans l'analyse du confort (pas de 0,0942 mm, `CONFORT_VISUEL_analyse.md` l. 299) | l'ordre de grandeur optique du § 4.7 suggère un pas plus grand (0,108 à 0,116 mm), sans le démontrer | mesure E-6 et E-7 ; si elle confirme, les distances du motif fin de ce rapport sont à recalculer (hors de ce lot) |
| Recouvrement avec `REC-CONF-04` (luminance, modulation, pas, surface, cadence de l'écran physique) | deux lignes de backlog décrivent les mêmes mesures | dépendance et renvoi proposés (§ 9) |
| Tenue de la séance 1 | le rapport écrit « téléphone posé », le rectificatif de `STATUS.md` dit « à la main » pour toutes les séances antérieures | à corriger dans le rapport de la séance 1 par un lot qui le relit (hors de ce lot) |
| Résultats de la séance G (2026-12-06) | rapport en cours de rédaction, non committé | les fiches des prises de G se rempliront avec ces méthodes quand le rapport sera publié |

## 9. Lignes de backlog à créer ou modifier

Rendues mot pour mot, huit champs (`id,jalon,priorite,travail,dependances,acceptation,etat,piste`),
point-virgule dans les champs ; aucune n'est écrite dans `docs/backlog.csv` par ce lot.

Modification de `QUAL-I2-05` (méthodes écrites ; relecture et commit à faire) :

```
QUAL-I2-05,I2,P1,Méthodes de mesure des descripteurs des classes de capacités d'émission et de réception (ADR 0017 § 4; arbitrage § 1 et § 2; DEC-51),IND-I1-25,Méthode écrite pour chaque descripteur des § 4.1 et § 4.2 de l'ADR 0017 avant toute mesure qui l'emploie; valeur mesurée distinguée de la valeur nominale; reprise par la fiche de INTEROPERABILITY_PLAN.md § 7.1 et par le protocole à deux récepteurs (§ 2.3) qui remplace alors ses méthodes provisoires; aucune mesure inventée; écrit dans research/reports/DESCRIPTEURS_methodes_de_mesure.md avec notes de lecture et gabarits dans research/reports/data/descripteurs/ (lot ETU-2; 2026-12-07); relecture adverse faite et constats corrigés; commit à faire,EN_COURS,QUALIFICATION
```

Modification de `QUAL-I2-06` (dépendance à l'émission en fenêtre) :

```
QUAL-I2-06,I2,P1,Émetteur minimal qualifié par configuration: écran natif de 1280 × 720 à 60 Hz; fenêtre de 1280 × 720 pixels physiques sur un écran plus grand; autres configurations déclarées (arbitrage § 2; complément du 2026-12-06),QUAL-I2-05;IND-I2-06,Une fiche par configuration avec les descripteurs de l'ADR 0017 § 4.1 dont dimensions physiques; pas de pixel; luminance et comportement optique (mesurés ou nominaux); chaque configuration jugée séparément et son résultat jamais étendu à une autre; pixels physiques de la fenêtre établis par les quatre contrôles de DESCRIPTEURS_methodes_de_mesure.md § 4.10; aucune mesure inventée,NOT_RUN,QUALIFICATION
```

Modification de `REC-CONF-04` (renvoi aux méthodes communes) :

```
REC-CONF-04,R,P0,Méthode de mesure sur l'écran physique pour CU-12 (b): luminance des niveaux émis en cd/m²; modulation du rétroéclairage et réponse temporelle par photodiode rapide (CIE TN 006 § 4.2.2 et § 4.2.3); cadence réellement tenue; pas réel; surface effective d'émission et distance minimale plausible de chaque configuration; aperçu caméra du récepteur (arbitrage § 5; research/reports/CONFORT_VISUEL_analyse.md § 9),REC-CONF-01;QUAL-I2-05,Protocole écrit et figé avant la première prise; instruments et réglages nommés; méthodes de luminance; de pas; de surface et de cadence reprises de research/reports/DESCRIPTEURS_methodes_de_mesure.md (E-1; E-3; E-6 à E-9) ou écart justifié par écrit; résultats étiquetés MESURE; aucun seuil d'acceptation fixé hors de la révision datée du propriétaire avec un avis compétent (ADR 0015 § U8.3 OU-5 reste),TODO,RECHERCHE
```

Création de `QUAL-I2-07` (premiers relevés du couple de référence) :

```
QUAL-I2-07,I2,P1,Relevés des descripteurs du couple de référence (écran intégré EU-REF et Galaxy S24+) selon DESCRIPTEURS_methodes_de_mesure.md: d'abord sans plein écran (relevés système; journaux et captures déjà archivés); puis avec le propriétaire (règle; macrophotographie; aplats; rampe; mire de fréquences; pose courte pour la modulation; émissions témoins de 60 s) (ADR 0017 § 4; arbitrage § 1 et § 2),QUAL-I2-05;IND-I2-08,Fiches émetteur et récepteur remplies avec les gabarits de research/reports/data/descripteurs/; chaque valeur nominale; mesurée ou déclarée avec sa méthode ou sa source; nombre de relevés et incertitude publiés; inconnu écrit sous l'une des quatre formes; accord du propriétaire et avertissement de scintillement avant tout plein écran; aucune mesure inventée,TODO,QUALIFICATION
```

Création de `QUAL-I2-08` (instruments, décision du propriétaire) :

```
QUAL-I2-08,I2,P2,Instruments de mesure de l'écran: luminancemètre (cd/m²) et photodiode rapide avec numériseur (au moins 20 kHz; CIE TN 006 § 4.2.2); accès au texte de l'IDMS par une voie admise (DESCRIPTEURS_methodes_de_mesure.md § 2.2 et § 8),QUAL-I2-05,Décision du propriétaire écrite (acquérir; emprunter; ou s'en tenir aux substituts avec leurs limites publiées); si acquis: modèle et étalonnage déclarés; méthodes E-8 et E-9 relues contre l'IDMS,A_ETABLIR,QUALIFICATION
```

Création de `IND-I2-08` (outils de relevé) :

```
IND-I2-08,I2,P1,Outils de relevé des descripteurs: vorqalux-tx displays étendu (taille EDID au centimètre; taille du signal contre taille de la source; rotation du chemin d'affichage par QueryDisplayConfig; mode de conscience du DPI); auto-test de rendu pour FF1 et pour une fenêtre; mire de bord pour la règle; analyse image par image de la mire de fréquences spatiales et des aplats du labo; sortie par image de bouge.py (vitesse; flou de bougé); extraction des descripteurs de réception d'une prise (échelle; parts couvertes; cadence utile; mouvement) et de C_vue et C_exp selon la convention du § 4.3 étape 4 à partir des pièces existantes (DESCRIPTEURS_methodes_de_mesure.md § 2.2 et § 8),QUAL-I2-05,TEST contre des doublures et sur les pièces archivées des séances B et C0 (résultats identiques aux tableaux publiés); aucune lecture de numéro de série; aucun réseau; contrôle des dépendances pour tout appel système nouveau,TODO,INDUSTRIALISATION
```

## Pièces

| Pièce | Contenu |
|---|---|
| `research/reports/data/descripteurs/README.md` | index des pièces |
| `research/reports/data/descripteurs/notes/01` à `13` | une note par source : adresse, date de lecture (2026-12-07), citations courtes, ce que l'équipe en retient ; NON VÉRIFIÉ marqué |
| `research/reports/data/descripteurs/gabarit_fiche_emetteur.md` | fiche vierge d'une configuration d'émetteur (E-1 à E-9, conditions, pièces) |
| `research/reports/data/descripteurs/gabarit_fiche_recepteur.md` | fiche vierge d'un récepteur et d'une prise (R-1 à R-8, conditions, pièces) |

Calculs de ce rapport : arithmétique écrite à côté de chaque valeur ; les estimations du § 4.7, les
parts couvertes et les étendues de la colonne `echelle` du § 5.2 et du § 7.2, la décomposition de
C_vue (§ 4.3) et f_mes de FF1 (§ 7.1) ont été refaites par de petits scripts Python, non archivés,
dont les formules sont celles du texte et les entrées les pièces citées.
