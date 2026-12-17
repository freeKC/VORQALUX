# Réception sur ordinateur par webcam (« RX Desktop pour webcam ») : étude et plan de réalisation

Date : 2026-12-07. Lot ETU-2. **Étude écrite avant toute réalisation : aucun code ne change, rien
n'est mesuré, aucune webcam n'a été branchée (NOT RUN).** Backlog : `IND-I2-05`.

Source principale : arbitrage du propriétaire du 2026-12-06
(`docs/DIRECTIVE_2026-12-06_arbitrage_profil_universel.md`, cité « arbitrage § n ») et son
complément reçu le même jour (même fichier, dernière section, cité « complément du 2026-12-06 »).
Demande traitée, arbitrage § 7 : « Prépare également le RX Desktop pour webcam afin de faciliter
cette validation et de progresser vers l'interopérabilité PC vers PC et smartphone vers PC. »

Autres textes lus : ADR 0015 (critères du profil universel, § U3, § U4, § U6, § U8), ADR 0017
(domaines DN, § 4 descripteurs des classes de capacités, § 5 paliers QP),
`research/reports/DEUX_RECEPTEURS_protocole.md` (cité « protocole § n » : étapes O-1 à O-8, fiche du
§ 2.3, critères C-1 à C-8), `docs/product/SDK_ARCHITECTURE.md` (§ 5 règles DEP, § 7, § 9.3, § 11,
§ 12, § 17 plan MIG, § 20 décision A17), `docs/product/PLATFORM_INTEGRATION_MATRIX.md`,
`docs/backlog.csv` (IND-I2-02, IND-I2-05, IND-I2-07, QUAL-I2-05, QUAL-2RX-00 à 02),
`research/reports/FF1_A5_types_meles.md`, `STATUS.md` (entrée « ÉTAT À 00 h 55 le 2026-12-07 »),
work/i0/recherche_plateformes_natives.md (hors dépôt) et work/i0/audit_architecture.md (hors
dépôt), et le code (`crates/rx`, `crates/fast`, `crates/ffi`, `crates/phy`, `apps/cli`,
`apps/android`, `apps/desktop`, `research/lab/`).

Notes de lecture jointes, qui portent le détail et les preuves :
`research/reports/data/rx_desktop_webcam/notes_code.md` (faits du code, fichier et ligne, cités
« C n »), `notes_sources_externes.md` (documentation officielle lue le 2026-12-07, citée « E n »),
`calculs.py` et sa sortie `calculs_sortie.txt` (CALCUL, cités « calculs § n »).

Étiquettes : **MESURE** (physique ; le décodage hors ligne d'une capture réelle faite pour la
mesure en fait partie, convention de `STATUS.md`, entrée de 00 h 55, et du projet de rapport de la
séance G), **REJEU** (nouveau passage d'une capture existante dans une autre chaîne, à une autre
cadence ou avec d'autres réglages, par exemple le rejeu cadencé), **SIMULATION**, **CALCUL** (arithmétique écrite à côté), **TEST** (test automatisé ou contrôle
d'outil), **HYPOTHÈSE**, **NOT RUN**. Statuts (ADR 0015 § U8) : **EXIGENCE FERME**, **OBJECTIF
EXPÉRIMENTAL**, **DÉCISION APRÈS MESURES**. Kio/s = 1 024 octets par seconde ; Mio = 1 048 576
octets ; Gio = 1 073 741 824 octets.

**Qui décide quoi.** Ce que l'arbitrage tranche s'écrit « tranché par le propriétaire le
2026-12-06 (arbitrage § n) ». Tout ce que cette étude ajoute pour rendre l'arbitrage applicable
(architecture, formats de fichiers, règles de comptage, critères d'acceptation des outils, ordre des
étapes, lignes de backlog) est **précisé par délégation, révisable par le propriétaire**.

## Lecture rapide

- **Ce qui existe** : tout ce qui est en aval de l'image. Le décodage hors ligne d'un jeu
  `vqlab-capture-1` (`vorqalux fast-decode`, C2), sa reprise de magasin (`--resume`), le rejeu
  cadencé, et surtout la session rapide native `FastSession`, « en Rust pur (aucun JNI, aucun
  `unsafe`) », déjà pilotée sur PC par l'exemple `vq_ffi_fast_replay` (C6) : c'est la même chaîne
  que celle du téléphone (pipeline temps réel FF1, ingestion, récepteur persistant, reprise,
  SHA-256 relu).
- **Ce qui n'existe pas** : tout ce qui est en amont de l'image sur un ordinateur. Aucune capture
  webcam, aucune commande de caméra, aucun horodatage de pilote, aucun journal par image (C3, C8).
- **Capture sous Windows** : Media Foundation (énumération, Source Reader) est la voie que l'éditeur
  documente pour une caméra UVC (E1, E2) ; horodatage du pilote sur l'horloge QPC en unités de
  100 ns (E6) ; trou du flux signalé par `MF_SOURCE_READERF_STREAMTICK` (E2) ; une seule image en
  tampon par défaut (E3). Pose réglable, quand le pilote l'expose, par pas d'un facteur 2 seulement
  avec la propriété classique (E8, E10, calculs § 6).
- **Fait dimensionnant** (CALCUL conditionné à une valeur NON VÉRIFIÉE, calculs § 2) : 1280 × 720
  à 30 i/s en YUY2 demande 52,73 Mio/s, 2,25 fois la bande en transfert isochrone d'un point
  d'accès USB 2.0 grande vitesse (23,44 Mio/s selon un extrait de la spécification, E14). En
  transfert isochrone, une webcam 720p USB 2.0 ne peut donc livrer ce mode qu'en MJPEG, ou en YUY2
  à 13,3 i/s au plus, sous la cadence de 20 états/s du programme G-C. UVC admet aussi le transfert
  en masse (E19), dont le maximum théorique (50,78 Mio/s, valeur NON VÉRIFIÉE, E14) reste sous le
  YUY2 720p à 30 i/s mais pas sous le NV12. **La compression est donc probablement imposée par le
  matériel** (HYPOTHÈSE à vérifier sur l'appareil : liste des types de média et mode de transfert).
- **Prédiction avant mesure** (HYPOTHÈSE, § 6) : webcam cadrée sur tout l'écran de l'émetteur,
  s ≈ 0,342 ; les cellules de 2 px tombent sous la limite d'échantillonnage (période 1,37 px
  capteur, inférieure à 2 px : CALCUL) ; leur lecture est très improbable (raisonnement, HYPOTHÈSE
  forte, cohérente avec la perte totale de `c2:*` au téléphone en E4 que rapporte le projet de
  rapport de la séance G) ; celles de 4 px (1,37 px) sont incertaines ; celles de 8 px (2,74 px)
  sont le type le plus plausible. Le téléphone en 1280 × 720 a lu `c4:3` et `c8:0` (séance G, prise
  GC-E4, MESURE physique décodée hors ligne sur PC, résultats provisoires de `STATUS.md`) ; la webcam n'a ni son optique, ni son traitement d'image,
  ni sa source non compressée : l'extrapolation n'est qu'une hypothèse.
- **Plan** (§ 7) : W-1 module de capture et source simulée ; W-2 outil d'enregistrement O-4 ;
  W-3 réception temps réel O-5 sur `FastSession` (même chaîne que le téléphone), avec le journal
  par état O-1 fait une fois pour les deux ; W-4 essais sur une vraie webcam quand le propriétaire
  la fournit. Tout se fait sans matériel jusqu'à W-3 compris ; W-4 attend `QUAL-2RX-01`.

## 1. Ce que l'expérience à deux récepteurs attend de ce récepteur

### 1.1 Les mots du propriétaire

Arbitrage § 7 : « Le second récepteur doit être volontairement hétérogène par rapport au Galaxy
S24+. » ; « Ma préférence va à une webcam USB 720p d'ancienne génération ou à un smartphone Android
ancien. » ; « Prépare également le RX Desktop pour webcam afin de faciliter cette validation et de
progresser vers l'interopérabilité PC vers PC et smartphone vers PC. » ; « Si le matériel n'est pas
disponible, prépare les outils et protocoles expérimentaux sans inventer de résultats. »

Complément du 2026-12-06 : « Le second récepteur n'a pas l'obligation d'être plus lent que le S24+.
Il doit être hétérogène et capable de reconstruire le même fichier à partir de la même émission,
sans changement de profil ni canal retour. »

Arbitrage § 1 : « La résolution nominale ne suffit pas à caractériser un récepteur. Documente
également la surface effective capturée, la résolution optique réelle, le bruit, la cadence utile,
la compression, le mouvement et les capacités de calcul. »

### 1.2 Rôle de ce récepteur dans le protocole

Le protocole range les outils de la webcam en deux étapes (protocole § 3.5) : **O-4**, outil
d'enregistrement (« énumération, choix du mode, flux natif gardé tel quel, horodatages,
conversion en jeu `vqlab-capture-1` par segments » ; preuve : TEST contre une source factice) ;
**O-5**, réception temps réel (« source webcam, `Ff1Realtime`, `Ff1Ingest`, `vq_rx::Receiver`
persistant (même chaîne que `FastSession`), sans fenêtre au premier plan, journal O-1, arrêt forcé
et relance » ; preuve : TEST par `ReplaySource` et rejeu cadencé). Si O-5 n'est pas prêt quand
l'appareil arrive, la webcam passe par le repli (O-4 puis décodage hors ligne, protocole § 3.3).

Ce que chaque critère du protocole (§ 6.1) exige de la webcam :

| Critère | Exigence sur le récepteur webcam | Outil qui la porte |
|---|---|---|
| C-1 émission unique | ne rien recevoir d'autre que la lumière de l'écran ; aucun redémarrage côté émetteur | O-4, O-5 (aucune entrée réseau ni fichier de l'émetteur) |
| C-2 hétérogénéité, rapport d'échelles ≥ 2 | publier l'échelle s mesurée par prise (médiane et étendue), et la fiche du § 2.3 du protocole | lecture d'échelle du front (`images.csv`, colonne `echelle`, C2) ; journal O-5 |
| C-3 simultanéité par compteurs | journal par état : compteur du bandeau de chaque état décodé, premier verrouillage, complétion, arrêt et relance, horodatés localement | O-1 porté dans O-5 ; en repli, `etats.csv` (C2) |
| C-4 reconstruction | fichier publié, SHA-256 calculé sur l'ordinateur récepteur et relu sur disque | `FastSession::finalize` (C6) ; `fast-decode` en repli |
| C-5 durées | durée (a) du départ à la vérification, durée (b) depuis le verrouillage, en temps mural et en temps actif | journal O-5 |
| C-6 reprise | arrêt forcé du **processus**, au moins 60 s, relance sur le même magasin, aucun chunk vérifié perdu | `Receiver::open` et reprise de `FastSession` (C6, C7) ; en repli, `--resume` |
| C-7 aucune aide de l'émetteur | aucune option dépendant de l'émission avant la fin (ni étiquette ni SHA-256) | consentement `first` de `FastSession` (C6) ; exception déclarée du repli (`--resume` exige `--expect-sha256` ou `--tag`, C2) |
| C-8 débits différents, rapport ≥ 2 | débit utile de fichier dans la même catégorie que l'autre récepteur | journal O-5 (temps réel) ; repli : débit hors ligne, jamais comparé à un débit temps réel |

Fiche du récepteur (protocole § 2.3, descripteurs de l'ADR 0017 § 4.2) : chaque champ se déclare
mesuré (avec sa méthode) ou nominal. Les méthodes de mesure de l'ADR 0017 restent à écrire
(`QUAL-I2-05`, TODO). Ce que l'outil O-4 peut relever de lui-même est au § 4.5.

### 1.3 Ce qu'une webcam 720p d'ancienne génération apporte comme hétérogénéité

Comparaison descripteur par descripteur (ADR 0017 § 4.2). Colonne RX-REF : faits du dépôt.
Colonne webcam : rien n'est mesuré ; tout est HYPOTHÈSE ou NON VÉRIFIÉ sauf mention.

| Descripteur | RX-REF (Galaxy S24+) | Webcam USB 720p ancienne (attendu, à mesurer) |
|---|---|---|
| Résolution nominale | temps réel FF1 : 3840 × 2160 à 30 i/s seulement (`FastCameraPlan.kt` l. 83-108, C8) | 1280 × 720 ; cadence annoncée par type de média ; tailles et cadences réellement offertes : NON VÉRIFIÉ |
| Surface effective capturée | cadrage visé 0,93 à 0,97 éq. 4K (protocole § 2.3) | s ≈ 0,342 si l'écran EU-REF (3200 × 2000, 16:10) remplit 95 % de la hauteur (CALCUL, protocole § 2.2 ; calculs § 3) ; la largeur laisse de la marge (0,380) |
| Résolution optique réelle | capteur de téléphone haut de gamme, mise au point automatique puis verrouillée | optique à focale fixe, souvent à mise au point fixe (HYPOTHÈSE) ; capteur à matrice de Bayer : la luminance d'un pixel est interpolée entre photosites voisins (dématriçage), d'où une résolution de luminance inférieure au nombre de pixels (HYPOTHÈSE, non chiffrée) ; traitement d'image du module (accentuation, réduction de bruit) inconnu |
| Bruit | pose 8 ms, ISO 110 par défaut | petit capteur, gain automatique (HYPOTHÈSE) ; le gain se règle, quand le pilote l'expose, en unités propres au périphérique (E9), sans équivalent ISO garanti |
| Cadence utile | 30 i/s demandés ; tenue avec aperçu actif : NOT RUN | cadence nominale du type de média ; en pose automatique, une webcam UVC peut abaisser sa cadence en scène sombre (sémantique décrite par la documentation V4L2, E12 ; comportement sous Windows NON VÉRIFIÉ) |
| Compression | aucune : plan Y de `YUV_420_888` | MJPEG probable en 720p à 30 i/s (HYPOTHÈSE renforcée par le CALCUL de bande USB 2.0 du § 3.2) ; débit binaire inconnu, à relever image par image |
| Mouvement | tenu à la main (D-k1) | fixe, sur pied ou pince (position d'usage déclarée, ADR 0015 § U4) ; obturateur déroulant probable, décalage de lecture non rapporté par l'API (HYPOTHÈSE) |
| Capacités de calcul | téléphone ; quatre fils de front nécessaires bridé pour 4K | celles de l'ordinateur récepteur ; en variante V-1, partagées avec l'émetteur (protocole § 7) |

Ce qu'ajoute la webcam par rapport à la séance G (protocole § 1.4) : un capteur, une optique, un
traitement d'image et un calcul différents, et la **compression**, qu'aucune réception du dépôt n'a
encore subie (la classe RU-W est NOT RUN, ADR 0015 § U3). C'est exactement l'hétérogénéité que
l'arbitrage § 1 demande de documenter.

### 1.4 Statut des éléments

| Élément | Statut | Origine |
|---|---|---|
| Préparer la réception sur ordinateur par webcam | EXIGENCE FERME de travail (consigne « Prépare », classée par l'ADR 0015 § U8, OU-7, confirmée par le propriétaire) | arbitrage § 7 ; ADR 0015 § U8.2 OU-7 |
| Second récepteur hétérogène, capable de reconstruire le même fichier de la même émission, sans changement de profil ni canal de retour | EXIGENCE FERME | arbitrage § 7 ; complément du 2026-12-06 |
| Webcam USB 720p d'ancienne génération ou téléphone Android ancien | préférence du propriétaire, qui oriente sans obliger | arbitrage § 7 ; ADR 0015 § U6 |
| Interopérabilité PC vers PC et téléphone vers PC | OBJECTIF EXPÉRIMENTAL | arbitrage § 7 ; ADR 0015 § U8.2 OU-7 |
| Réussite de la réception par la webcam, débit obtenu, types lus | OBJECTIF EXPÉRIMENTAL ; rien n'en est promis ici | § 6 de cette étude |
| Appareil précis, date | DÉCISION du propriétaire (ADR 0015 § U8.3, OU-7 reste) | `QUAL-2RX-01` |
| Classe RU-W obligatoire ou non pour le profil universel | DÉCISION APRÈS MESURES (OU-1 reste) | ADR 0015 § U8.3 |
| Architecture, formats, règles et critères des outils de ce document | précisés par délégation, révisables par le propriétaire | cette étude |

## 2. État du code (vérifié, fichiers et lignes dans `notes_code.md`)

### 2.1 Lire des images et décoder hors ligne sur ordinateur

- **Format d'entrée unique du FF1 hors ligne** : jeu `vqlab-capture-1`, un répertoire avec
  `meta.json` (écrit en dernier ; sans lui le jeu est incomplet), `frames.jsonl` (une ligne par
  image) et `luma.raw` (plans Y 8 bits concaténés, `width × height` octets, sans bourrage)
  (`apps/cli/src/capture.rs` l. 1-13 ; `research/lab/docs/FORMAT.md` l. 312-326). La chrominance n'est pas
  lue. Le chemin P0 lit en outre des dossiers PNG ou PGM (`apps/cli/src/framedir.rs` l. 1-15).
- **Écrivain existant** : `CaptureWriter` écrit ce format en flux, `meta.json` en dernier par
  renommage (`apps/cli/src/capture.rs` l. 376-508). Il est écrit pour la caméra synthétique : il
  force `iso` et `focus_distance` à `null` et un `device` « synthétique » (l. 470, 473, 490).
  Un outil webcam peut l'appeler (la bibliothèque de la CLI est déjà employée hors de la CLI :
  dépendances de développement de `vq-ffi`, `crates/ffi/Cargo.toml`), ou en écrire une variante qui
  remplit les champs connus.
- **Décodage** : `vorqalux fast-decode` lit une image à la fois, chaîne `Ff1Receiver` → `Ff1Ingest`
  → `vq-rx`, publie le fichier et relit son SHA-256 (`apps/cli/src/fastdecode.rs` l. 1-8) ; sorties
  `images.csv` (avec l'échelle par image), `etats.csv` (avec le compteur du bandeau),
  `codes.csv`, `progression.csv` (l. 22-28, 663-672, 698). `--resume` rouvre le magasin, exige
  `--expect-sha256` ou `--tag` (l. 866-876) et cumule le temps de capture.
- **Rejeu cadencé** : `fast-decode --realtime` soumet un jeu enregistré au pipeline temps réel à la
  cadence de ses horodatages ; « REJEU CADENCÉ », pas une source vivante
  (`apps/cli/src/fastrealtime.rs` l. 1-13) ; il refuse `--types` et `--resume`
  (`apps/cli/src/cli.rs` l. 604-613).

### 2.2 Métadonnées exigées par image

| Champ | Exigé par la lecture ? | Effet dans le décodage FF1 | Fichier et lignes |
|---|---|---|---|
| `meta.json` : `format`, `width`, `height` | oui (refus sinon) | dimensions des plans | `capture.rs` l. 132-183 |
| `meta.json` : `fps_target` | non | période d'estimation des horodatages manquants ou aberrants (33,3 ms par défaut) | `fastdecode.rs` l. 985-989 |
| `frames.jsonl` : `index` | oui (ligne ignorée et comptée sinon) | rang | `capture.rs` l. 317-325 |
| `sensor_timestamp_ns` | non ; s'il manque, recule ou saute de plus de 60 s, fast-decode le remplace par une estimation pour SA base de temps (débit, progression) et le compte, mais le front reçoit la valeur brute du jeu (`fastdecode.rs` l. 1220-1223 ; même chose dans `FastSession`, `session/fast/mod.rs` l. 617) | **lu par le front** (valeur brute) : estimation de la cadence d'états (pente compteur / temps) et référence de l'image précédente (`crates/fast/src/ff1/front.rs` l. 606-630 et 1444-1456) ; avant toute estimation, 15 états/s (`crates/fast/src/ff1/mod.rs` l. 133) ; base du débit utile en temps capteur | `fastdecode.rs` l. 18-20, 1193-1227 |
| `dropped_before` | non (0 si absent) | **lu par le front** : écart de rangs entre deux images, pour la référence de l'image précédente | `fastdecode.rs` l. 1191 ; `front.rs` l. 1444-1456 |
| `luma_offset` | non (`index × plan` si absent) | position du plan | `capture.rs` l. 340-373 |
| `exposure_ns`, `iso`, `frame_duration_ns`, `rolling_shutter_skew_ns` | non | lus et gardés, **non employés** par le décodage FF1 (aucun champ correspondant dans `FrameInput`, `crates/fast/src/front.rs` l. 1039-1053) ; utiles aux fiches | `capture.rs` l. 61-82 |

Conséquence pour une webcam : l'horodatage et les pertes déclarées ne sont pas décoratifs ; ils
entrent dans l'attribution des rangées aux états. Un horodatage d'arrivée sur l'hôte, gigué, ou un
compte de pertes faux, peut dégrader le décodage (HYPOTHÈSE : l'effet n'est pas mesuré ; aucun
essai du dépôt ne dégrade les horodatages d'un jeu réel). Aucun filtre ne s'interpose : ni
`fast-decode` ni `FastSession` ne corrigent l'horodatage transmis au front, dont la seule
protection est de faire repartir la pente quand l'horodatage recule (`crates/fast/src/ff1/front.rs`
l. 609-612) ; un horodatage gigué ou non monotone entre donc tel quel (règle de l'outil O-5 au
§ 5.2).

### 2.3 Ce qui existe côté Android et n'existe pas côté ordinateur

| Fonction | Android (récepteur) | Ordinateur |
|---|---|---|
| Source de capture | Camera2, `ImageReader` YUV_420_888, plan Y avec pas de ligne et de pixel (`FastCamera.kt` l. 48-50, 584-587) | **aucune** ; seule trace `SourceKind::Webcam` et l'annonce d'une `WebcamSource` (`crates/phy/src/frame.rs` l. 3-4, 35-46) ; aucune occurrence de Media Foundation, `MediaCapture`, V4L2, MJPEG, YUY2 ni NV12 dans le code (recherche du 2026-12-07, C3) |
| Plan de capture | taille, cadence, pose et ISO manuels exigés, refus motivé (`FastCameraPlan.kt` l. 83-108) | aucun |
| Réglages de la caméra | pose 8 ms, ISO 110, chauffe automatique puis verrouillage (`FastCameraPlan.kt` l. 6-30) ; régulation de pose, secteur 50/60 Hz (`ExposureCap.kt` l. 11-20) | aucun |
| Horodatage et pertes | `SENSOR_TIMESTAMP` et numéro d'image du résultat de capture ; pertes déduites d'un écart d'horodatage (`FastCamera.kt` l. 477-479, 584-587) | aucun |
| Journal par image | enregistreur PGM opt-in pour la session P0 seulement (`crates/ffi/src/session/framedump.rs` l. 1-21 ; branché dans `session/mod.rs` l. 28, 60, 159) ; application de capture du labo qui écrit `vqlab-capture-1` | aucun |
| Journal par état | aucun non plus (état haché dans une empreinte, `ingest.rs` l. 155-173) : O-1 manque des deux côtés | aucun |
| Session temps réel et reprise | `FastSession` (Rust pur) appelée par JNI | **la même `FastSession` est utilisable sur PC** (exemple `vq_ffi_fast_replay`, C6), mais aucun binaire ne l'alimente avec une caméra |
| Épinglage des fils | `vq-ffi`, Android et Linux seulement (`crates/ffi/src/affinity.rs` l. 45-63) | module Windows de la CLI (`apps/cli/src/affinity.rs` l. 33, 568-569, 649), non branché à `FastSession` |

### 2.4 Ce que la réception P0 et la réception FF1 exigent du flux d'images

**FF1 et FF1-H** (chaîne de `fast-decode` et de `FastSession`) :

1. **Luminance 8 bits seulement.** `FramePlane` (temps réel) prend un plan Y avec pas de ligne, sans
   pas de pixel (`crates/fast/src/ff1/realtime.rs` l. 189-206) ; `FastSession` refuse
   `pixel_stride ≠ 1` (`crates/ffi/src/session/fast/mod.rs` l. 590-598). Un plan Y de NV12 se soumet
   tel quel ; un YUY2 doit être désentrelacé par l'hôte (une copie de 921 600 octets par image,
   26,37 Mio/s à 30 i/s, calculs § 8) ; un MJPEG doit être décodé par l'hôte.
2. **Horodatage monotone de bonne qualité et pertes déclarées exactes** (§ 2.2).
3. **Cadence de capture au moins égale à la cadence d'états** pour un programme conçu comme G-C :
   les outils de G refusent une rafale plus lente que les états (protocole § 4.5) ; à 20 états/s,
   une capture à 30 i/s donne 1,5 image par état ; à 15 i/s, au moins 25 % des états ne sont jamais
   capturés (calculs § 5).
4. **Pose plus courte qu'un état** : un état dure 50 ms à 20 états/s (calculs § 5) ; la règle du
   téléphone vise 8 ms, et la régulation Android plafonne la pose parce qu'une pose longue
   « mélange deux états et ajoute du flou de bougé » (`ExposureCap.kt` l. 11-16). Une webcam en pose
   automatique, dans une pièce peu éclairée, peut monter vers la période d'image (HYPOTHÈSE).
5. **Marqueurs et bandeau visibles** : le bandeau est fait de cellules de M × M px écran
   (`crates/fast/src/ff1/banner.rs` l. 1-4), soit 6,84 px capteur à M = 20 et s = 0,342 (calculs
   § 3).
6. **Écran entier dans l'image** : le comportement du suivi FF1 avec des marqueurs hors champ est
   NON VÉRIFIÉ (`SDK_ARCHITECTURE.md` § 7.3).

**P0** (référence simple, non employée par l'expérience, protocole § 4.1) : la démodulation prend un
`FrameMeta` quelconque (pas de pixel accepté, copie compacte si besoin) et traite chaque image
seule (`crates/phy/src/demod.rs` l. 1-22) ; elle n'emploie pas l'horodatage pour décoder. Sur EU-REF,
le canevas P0 est mis à l'échelle par un facteur entier de 7 px écran par sous-cellule, soit
2,39 px capteur par sous-cellule à s = 0,342 (CALCUL, calculs § 4 ; `crates/phy/src/srgb.rs`
l. 105-125). Aucune réception P0 n'a été faite à une telle échelle : NOT RUN.

## 3. Capture sous Windows

### 3.1 API disponibles

| API | Ce que l'éditeur documente (lu le 2026-12-07) | Intérêt ici | Réserve |
|---|---|---|---|
| **Media Foundation, Source Reader** (Win32, COM) | caméras UVC 1.1 par le pilote de classe ; `MFEnumDeviceSources`, `ActivateObject`, Source Reader ; `ReadSample` synchrone ou asynchrone, horodatage en unités de 100 ns, trou signalé par `STREAMTICK` (E1, E2) ; une image en tampon par défaut, réglable (E3) ; horodatage du pilote `MFSampleExtension_DeviceTimestamp` sur l'horloge QPC (E6) ; `IKsControl` facultatif sur la source pour les propriétés du pilote (E7) | voie recommandée par l'éditeur pour le code neuf (E8) ; accès au type de média natif (MJPEG, YUY2, NV12) ; même horloge QPC que le journal de l'émetteur (`apps/desktop/src/fast_log.rs` l. 17-20) | décodage MJPEG inséré par le Source Reader quand on demande une sortie non compressée : NON VÉRIFIÉ ; ne pas activer `MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING` (conversion RVB logicielle, E4) |
| **WinRT `MediaCapture` et `MediaFrameReader`** | `ExposureControl` (`Supported`, `Min`, `Max`, `Step`, `SetValueAsync(TimeSpan)`, `SetAutoAsync`) ; « Automatic exposure mode is only supported while the preview stream is running » ; mode `Realtime` qui jette les images en attente, mode `Buffered` qui arrête l'acquisition quand le tampon est plein ; `SystemRelativeTime` en QPC 100 ns (E11) | pose en durée (TimeSpan) plutôt qu'en puissance de 2 | dépendance à un flux d'aperçu pour l'automatique ; usage sans fenêtre depuis une application de bureau non empaquetée : NON VÉRIFIÉ |
| **DirectShow** (`IAMCameraControl`, `IAMVideoProcAmp`) | « legacy feature » ; l'éditeur recommande Media Foundation (E8) | les interfaces de commande restent la forme la plus documentée des propriétés de pose, de mise au point et de gain | obtention de ces interfaces depuis une source Media Foundation : sources secondaires seulement (E8, E17), NON VÉRIFIÉ |
| **Propriétés de pilote (KS)** par `IKsControl` | `KSPROPERTY_CAMERACONTROL_EXPOSURE` facultative, en log2 secondes ; `KSPROPERTY_CAMERACONTROL_EXTENDED_EXPOSUREMODE` (Windows 8.1 et suivants) avec `AUTO`, `MANUAL`, `LOCK` (E10) | `LOCK` (pose automatique puis figée) reproduit la politique du téléphone (chauffe automatique puis verrouillage) | prise en charge par une webcam ancienne : NON VÉRIFIÉ ; unité de la valeur manuelle étendue non lue |

Le service de partage de caméra de Windows et l'accès simultané de deux applications à une même
webcam : NON VÉRIFIÉ (work/i0/recherche_plateformes_natives.md (hors dépôt) § 3.7).

Accès d'une application de bureau non empaquetée : il dépend d'un interrupteur global des réglages
de confidentialité de la caméra (« Let desktop apps access your camera », sans réglage par
application de bureau, E18) ; work/i0/recherche_plateformes_natives.md (hors dépôt) § 3.7 ne traite
que l'invite de consentement d'une application à identité de package. Forme du refus vue par Media
Foundation (énumération vide, échec d'activation, code d'erreur) : NON VÉRIFIÉ. Règle proposée
(précisée par délégation, révisable par le propriétaire) : l'outil distingue dans `journal.jsonl`
et dans `--list` un refus d'accès d'une absence de caméra, et quand il ne peut pas les distinguer,
il l'écrit (« aucune caméra vue ; accès peut-être refusé par les réglages de confidentialité »)
plutôt que d'affirmer l'absence.

### 3.2 Formats natifs d'une webcam UVC

| Format (sous-type) | Structure (E5) | Octets par image 1280 × 720 | Débit à 30 i/s (CALCUL, calculs § 1) | Luminance pour le récepteur |
|---|---|---|---|---|
| YUY2 | 4:2:2, compact (Y0 U Y1 V) | 1 843 200 | 52,73 Mio/s (442,4 Mbit/s) | un octet sur deux, sans perte (pas de pixel 2) |
| NV12 | 4:2:0, plan Y puis plan UV entrelacé | 1 382 400 | 39,55 Mio/s (331,8 Mbit/s) | plan Y direct, sans perte |
| MJPEG | une image JPEG par échantillon | variable, inconnue | inconnu (dépend de la scène et du réglage de qualité du module) | décodage JPEG de la composante Y, avec perte en amont |

**Bande du bus** (CALCUL conditionné, calculs § 2) : un point d'accès isochrone USB 2.0 grande
vitesse transporte au plus 3 072 octets par microtrame de 125 µs, soit 24 576 000 o/s
(23,44 Mio/s), selon un extrait attribué à la spécification USB 2.0, page de l'éditeur non ouverte
(E14, **NON VÉRIFIÉ**). Sous cette borne : YUY2 720p à 30 i/s en demande 2,25 fois plus ; la
cadence YUY2 720p la plus haute possible est 13,3 i/s ; NV12 720p à 30 i/s en demande 1,69 fois
plus. En transfert isochrone, une webcam 720p sur USB 2.0 ne peut donc offrir 30 i/s qu'en format
compressé (si la borne se confirme).

Calcul fait pour un point d'accès isochrone. UVC admet aussi le transfert en masse (E19, NON
VÉRIFIÉ) ; son maximum théorique en USB 2.0 grande vitesse (13 × 512 octets par microtrame,
53 248 000 o/s, 50,78 Mio/s, CALCUL, calculs § 2 ; valeur NON VÉRIFIÉE dans la spécification, E14)
reste sous le YUY2 720p à 30 i/s (rapport 1,04 ; 28,9 i/s au plus) mais pas sous le NV12 720p à
30 i/s (rapport 0,78). Les contrôleurs hôtes réels tiennent moins que ce maximum (extraits de
fabricants, E14, NON VÉRIFIÉ). Mode de transfert de l'appareil : NON VÉRIFIÉ, à relever par O-4
(ou par un outil système si l'API de capture ne le dit pas). L'appareil réel dira quels types de
média il annonce : l'outil O-4 doit les lister tous (§ 4).

### 3.3 Ce que la compression MJPEG fait à des cellules de quelques pixels (raisonnement)

Aucun chiffre n'est avancé : aucune mesure ni simulation de MJPEG n'existe dans le dépôt
(`ADR 0015` CU-7 (b) prévoit un réencodage déclaré, NOT RUN).

1. **Découpage en blocs de 8 × 8 pixels** avec transformée en cosinus (E15). À s ≈ 0,342, une
   cellule de 8 px écran couvre 2,74 px capteur : un bloc JPEG contient environ 2,9 cellules par côté
   (calculs § 3), donc des transitions franches de noir à blanc à l'intérieur de chaque bloc. Ce
   sont des composantes de haute fréquence spatiale.
2. **Quantification réglée par la qualité** : la compression « is variable and governed by a number
   of parameters » (E15). Une quantification forte des hautes fréquences arrondit les bords des
   cellules, crée des oscillations autour des transitions et des discontinuités aux frontières des
   blocs (raisonnement sur le principe de la transformée ; ampleur inconnue, NON VÉRIFIÉ, tables
   de quantification non lues).
3. **Effet attendu selon la taille de cellule** (HYPOTHÈSE) : une grande cellule (2,7 px et plus)
   laisse une moyenne de cellule assez stable, que l'étalonnage aveugle du front peut encore
   séparer ; une cellule de 1,37 px est dominée par les fréquences que la quantification touche le
   plus ; une cellule sous 1 px tombe sous la limite d'échantillonnage avant même la compression,
   et sa lecture est très improbable (§ 6).
4. **Dépendance au contenu** : le même réglage de qualité ne donne pas la même erreur sur une image
   uniforme et sur un motif dense ; un module qui adapte sa qualité pour tenir un débit sur le bus
   dégrade davantage les états les plus denses (HYPOTHÈSE).
5. **Chrominance** : FF1 émet des niveaux 0 et 255 (`LEVEL_CODES`, `crates/fast/src/ff1/mod.rs`
   l. 117) et ne lit que la luminance ; le sous-échantillonnage de la chrominance ne touche donc
   pas directement les profils actuels, mais toucherait un futur multiplexage luminance et
   chrominance (arbitrage § 4) (raisonnement).
6. **Ce qu'il faut garder** : le flux MJPEG natif tel qu'il sort du bus (« flux natif gardé tel
   quel », protocole § 3.5, O-4) ; c'est le seul enregistrement « sans perte » possible d'une
   source compressée à la source, et il permet de redécoder avec un autre décodeur. Deux décodeurs
   JPEG peuvent rendre des luminances qui diffèrent légèrement (arrondis de la transformée
   inverse) : HYPOTHÈSE ; d'où la règle du § 4.4 (nom et version du décodeur écrits dans le jeu, même
   décodeur hors ligne et en temps réel).

### 3.4 Contrôle de la pose, du gain, de la mise au point et de la cadence

| Grandeur | Moyen documenté | Unités et limites lues | Conséquence |
|---|---|---|---|
| Pose | `CameraControl_Exposure` (DirectShow) ou `KSPROPERTY_CAMERACONTROL_EXPOSURE` (pilote), toutes deux « log base 2 seconds » (E8, E10) ; mode étendu `AUTO` / `MANUAL` / `LOCK` (E10) ; WinRT `ExposureControl` en `TimeSpan` (E11) | pas d'un facteur 2 : 3,9 ms, 7,8 ms, 15,6 ms, 31,3 ms (calculs § 6) ; propriété facultative pour le pilote | la pose de 8 ms du téléphone n'a pas d'équivalent exact ; 7,8 ms est la plus proche ; une webcam sans pose manuelle reste en automatique (admis par `SDK_ARCHITECTURE.md` § 9.3 et § 11) |
| Gain | `VideoProcAmp_Gain` (E9) | « Zero is normal » ; plage propre au périphérique | relevé, jamais traduit en ISO |
| Netteté, réduction de bruit | `VideoProcAmp_Sharpness` 0 à 100 (E9) ; réduction de bruit : aucune propriété lue | | couper l'accentuation si le pilote le permet, comme sur le téléphone (`FastCameraPlan.kt` l. 6-12) ; à mesurer, pas à supposer |
| Mise au point | `CameraControl_Focus` en millimètres, plage propre au périphérique (E8) ; mise au point automatique WinRT seulement avec l'aperçu (E11) | | souvent fixe sur une webcam ancienne (HYPOTHÈSE) : la distance de pose doit alors rester dans sa profondeur de champ |
| Cadence | cadence du type de média négocié ; en pose automatique, la cadence peut baisser (sémantique UVC décrite pour V4L2, E12 ; Windows : NON VÉRIFIÉ) | | **la cadence utile se mesure par les horodatages**, jamais par la cadence demandée (`SDK_ARCHITECTURE.md` § 7.2, règle d'horodatage) |
| Fréquence du secteur (anti-scintillement) | aucune entrée dans les énumérations lues | | NON VÉRIFIÉ ; relever l'éclairage ambiant (protocole § 5.2) |

Règle proposée pour les outils O-4 et O-5 (précisée par délégation, révisable par le propriétaire) :
chaque commande est **demandée, puis relue** ; l'outil publie la valeur relue (ou « inconnu ») et
jamais la valeur demandée à sa place, comme l'application de capture du labo qui distingue valeurs
demandées et rapportées (`research/lab/docs/CAPTURE_ANDROID.md` l. 56-58 et 65-67). Par défaut : pose automatique
pendant une chauffe, puis verrouillage (`LOCK`) si le pilote l'offre, sinon pose manuelle la plus
proche de 8 ms si elle est offerte, sinon automatique déclarée. Ce choix n'est pas une mesure de
la meilleure politique : il reprend celle du téléphone faute de mieux (HYPOTHÈSE).

### 3.5 Horodatage des images

| Source | Horloge | Ce qu'il date | État |
|---|---|---|---|
| `MFSampleExtension_DeviceTimestamp` | QPC, 100 ns (E6) | instant fourni par le pilote | **à préférer** ; instant exact (début de pose, fin de lecture, arrivée) : NON VÉRIFIÉ |
| `IMFSample::GetSampleTime` / `pllTimestamp` | relatif au début du flux, 100 ns (E2, E6) | | repli |
| `SystemRelativeTime` (WinRT) | QPC, 100 ns (E11) | | repli de la voie WinRT |
| Instant d'arrivée dans l'outil (QPC lu par l'outil) | QPC | réception par l'application | toujours relevé à côté, jamais à la place ; sert à mesurer la latence et la gigue de l'hôte |

L'origine de l'horodatage retenu s'écrit dans le jeu, comme `TimestampOrigin` le prévoit
(`crates/phy/src/frame.rs` l. 82-87). Sur la même machine que l'émetteur (variante V-1 du
protocole § 7), l'horodatage du pilote et le journal de l'émetteur partagent la base QPC : une
correspondance directe deviendrait possible, en plus de celle par compteurs, qui reste la référence
(protocole § 4.4) ; même époque QPC des deux côtés : HYPOTHÈSE à vérifier par essai.

### 3.6 Pertes d'images

Trois causes à compter séparément (précisé par délégation, révisable par le propriétaire) :

1. **Signalées par la plateforme** : trou `STREAMTICK` du Source Reader (E2) ; ce qu'un pilote
   UVC signale effectivement : NON VÉRIFIÉ.
2. **Déduites des horodatages** : écart entre deux images supérieur à la période. Piège propre aux
   webcams : si la cadence baisse en pose automatique (E12), un calcul fondé sur la période
   nominale compterait des pertes qui n'en sont pas. Règle proposée : période de référence =
   médiane glissante des 31 derniers écarts quand la pose est automatique, période nominale du type
   de média quand la pose est manuelle et la cadence fixe ; la règle et la période employées
   s'écrivent dans le jeu.
3. **Faites par l'outil** : image reçue mais jetée parce que la file vers le disque ou vers le
   pipeline est pleine ; l'outil la connaît exactement et l'ajoute au `dropped_before` de l'image
   suivante.

Le Source Reader ne garde par défaut qu'une image (E3) et la voie WinRT en mode `Realtime` jette
les images en attente (E11) : un fil de lecture lent perd des images sans erreur (HYPOTHÈSE de
fonctionnement). D'où la règle du téléphone reprise telle quelle : **le fil de capture ne fait
jamais d'E/S disque et n'attend jamais** (`crates/ffi/src/session/framedump.rs` l. 9-14 pour
l'enregistreur Android ; `SDK_ARCHITECTURE.md` § 9.1).

### 3.7 Depuis Rust : paquets candidats

Aucun choix n'est fait ici : la décision appartient à l'équipe (A17, `SDK_ARCHITECTURE.md` § 20) et
toute dépendance nouvelle passe par le contrôle des dépendances et la lecture des licences dans les
sources (règle des manifestes du dépôt, par exemple `apps/desktop/Cargo.toml` l. 14-24).

| Paquet | Rôle | Licence déclarée (fiche du registre, E16) | Ce qui est connu | NON VÉRIFIÉ |
|---|---|---|---|---|
| `windows` (windows-rs) | liaisons Media Foundation, COM, WinRT | MIT OR Apache-2.0 | résolu en 0.62.2 dans `Cargo.lock` l. 2601-2602 | fonctionnalités à activer pour Media Foundation ; coût de compilation |
| `windows-sys` | liaisons C brutes | MIT OR Apache-2.0 | 0.61.2 épinglé pour l'émetteur, licence vérifiée dans les sources (`apps/desktop/Cargo.toml` l. 14-20) | couverture des interfaces COM de Media Foundation (paquet sans COM de haut niveau : HYPOTHÈSE) |
| `nokhwa` | capture multiplateforme, dorsale Windows « MSMF » | Apache-2.0 (0.10.9 à 0.10.11) | README : dorsale `input-native` ; décodage vers RVB dans l'exemple | accès au tampon natif sans conversion, commandes de pose, de gain et de mise au point, horodatage du pilote, dépendances transitives, maintenance |
| `zune-jpeg` | décodage JPEG en Rust | MIT OR Apache-2.0 OR Zlib | « A fast, correct and safe jpeg decoder » | décodage de la seule luminance ; MJPEG sans table de Huffman |
| `jpeg-decoder` | décodage JPEG en Rust | MIT OR Apache-2.0 | fiche mise à jour le 2025-06-21 | idem |
| liaisons libjpeg-turbo, OpenCV, FFmpeg | décodage, capture | non lues | | tout |

Critères de choix, fixés avant tout essai (précisés par délégation, révisables par le
propriétaire) :

1. **Tampon natif** : accès à l'échantillon tel qu'il sort du pilote (MJPEG, YUY2, NV12), sans
   conversion imposée ; c'est la condition de l'enregistrement « flux natif gardé tel quel ».
2. **Horodatage du pilote** (`MFSampleExtension_DeviceTimestamp`) et signalement des trous.
3. **Commandes** : pose (classique et étendue), gain, netteté, mise au point, relues après écriture.
4. **Règle DEP-7** : `unsafe` confiné au module système de l'outil ou de l'application
   (`SDK_ARCHITECTURE.md` § 5) ; un paquet qui l'encapsule ne dispense pas de l'audit.
5. **Licence** permissive lue dans les sources, version épinglée exactement, arbre transitif relevé
   (méthode de `docs/SBOM.md` § 1), **aucune API réseau** (même contrôle).
6. **Version minimale de Rust** compatible avec 1.85 si le code doit rejoindre une bibliothèque
   (décision A13), sinon déclarée.
7. **Décodeur JPEG** : déterministe (même entrée, même sortie), version figée, décodage de la seule
   composante Y si possible ; identique en O-4 et en O-5.

## 4. Étape O-4 : outil d'enregistrement sans perte d'images

Spécification précisée par délégation, révisable par le propriétaire. Nom provisoire :
`vq-webcam-rec`.

### 4.1 Objet

Enregistrer, sans en perdre par sa faute, les images brutes d'une webcam telles que le pilote les
livre, avec leurs horodatages et leurs pertes comptées par cause ; les convertir, pendant ou après
la capture, en jeux `vqlab-capture-1` par segments que `vorqalux fast-decode` lit sans
modification ; relever ce que la webcam dit d'elle-même pour la fiche du récepteur. Usages :
repli de l'expérience (protocole § 3.3), enregistrement sans perte dédié de la classe RU-W
(ADR 0015 § U4), corpus de rejeu pour O-5.

### 4.2 Entrées

| Option | Sens |
|---|---|
| `--list` | énumère les caméras (index, nom convivial) et, pour chacune, **tous** les types de média annoncés (sous-type, taille, cadences) et les commandes exposées avec leurs plages ; n'enregistre rien |
| `--device N` | caméra par son index dans l'énumération (jamais par son lien symbolique sur la ligne de commande ni dans un fichier publié) |
| `--mode 1280x720@30:MJPG` | type de média demandé ; refus motivé s'il n'est pas annoncé (comme `FastCameraPlan.kt` l. 83-108) |
| `--out DIR` | répertoire de sortie, absent ou vide (jamais d'écrasement) |
| `--duration S` ou arrêt par signal | durée maximale ; un arrêt propre ferme le segment en cours |
| `--segment-seconds S` | durée d'un segment de conversion (défaut proposé : 60 s) |
| `--convert live\|after\|none` | conversion en luminance pendant la capture, après, ou jamais (flux natif seul) |
| `--keep-native on\|off` | garde le flux natif (défaut : `on` en MJPEG ; `on` aussi en YUY2 et NV12, avec l'avertissement de débit du § 4.6) |
| `--exposure auto\|lock-after:MS\|manual:LOG2` ; `--gain auto\|V` ; `--sharpness V` ; `--focus auto\|fixed\|MM` | commandes demandées (§ 3.4) ; chacune relue et publiée |
| `--max-buffers N` | valeur de `MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_MAX_BUFFERS` (E3) ; relue et publiée |
| `--disk-budget GIO` | budget disque ; arrêt propre avant dépassement |
| `--source simulee:DIR` | **source simulée** (tests, § 4.7) : rejoue un jeu `vqlab-capture-1` ou une suite d'échantillons natifs à la cadence de leurs horodatages, à travers la même file et le même écrivain que la vraie caméra |

### 4.3 Sorties

```text
DIR/
  session.json            identité de l'outil (version, SHA-256 du binaire), API employée, caméra
                          (nom convivial, jamais de lien symbolique ni de numéro de série), types de
                          média annoncés, type demandé et obtenu, commandes demandées et relues,
                          MAX_BUFFERS, règle de comptage des pertes, origine des horodatages,
                          décodeur JPEG (nom, version), instants de début et de fin (QPC et UTC)
  journal.jsonl           événements : démarrage, changement de type de média, trous signalés,
                          files pleines, segment fermé, arrêt (cause), bilan
  native/native_0000.bin  échantillons natifs concaténés tels que livrés (octets du pilote)
  native/native_0000.jsonl une ligne par échantillon : rang global, position et longueur dans le
                          .bin, horodatage du pilote (100 ns), temps d'échantillon (100 ns),
                          arrivée (QPC, ns), drapeaux, pertes avant (par cause)
  seg_0000/               jeu vqlab-capture-1 complet : meta.json (en dernier), frames.jsonl,
                          luma.raw, et le fichier hors contrat frames_webcam.jsonl
  seg_0001/ …
  bilan.json              comptes finaux (images reçues, écrites, perdues par cause), débits
                          binaires natifs, régularité des horodatages
```

**`meta.json`** de chaque segment : champs du contrat (`research/lab/docs/FORMAT.md` l. 312-326) ; `device` =
nom convivial ; `camera_id` = `webcam:<index>` ; `chroma` = `false` ; `fps_target` = cadence
nominale du type de média ; `exposure_ns_requested` et `iso_requested` = valeur demandée ou `null`
(`iso_requested` toujours `null` : pas d'ISO sur une webcam) ; `focus_mode` = `fixed`, `auto` ou
`manual-mm:<valeur>` (écart déclaré au vocabulaire du téléphone, qui compte en dioptries) ;
`notes` ; `frame_count`. Champs supplémentaires, tolérés par le contrat : `source_subtype`
(`MJPG`, `YUY2`, `NV12`), `jpeg_decoder`, `timestamp_source`, `segment`, `first_rank_global`,
`capture_api`.

**`frames.jsonl`** : strictement les dix champs du contrat, dans leur ordre. `sensor_timestamp_ns`
= horodatage du pilote × 100 (ou repli, origine dans `meta.json`), `null` s'il est absent ou non
strictement croissant (règle du § 5.2, valeur brute gardée dans `frames_webcam.jsonl`) ; `exposure_ns` = pose relue si
connue, sinon `null` ; `iso`, `rolling_shutter_skew_ns`, `focus_distance`, `chroma_offset` =
`null` ; `frame_duration_ns` = `null` (aucune durée rapportée par image n'a été lue dans les API :
NON VÉRIFIÉ) ; `luma_offset` = position réelle ; `dropped_before` = somme des trois causes du § 3.6.
Les données propres à la webcam (temps d'échantillon, arrivée, drapeaux, pertes par cause, position
dans le flux natif, taille de l'échantillon MJPEG) vont dans `frames_webcam.jsonl`, fichier hors
contrat que les lecteurs du contrat ignorent (`research/lab/docs/FORMAT.md` l. 325-326). Raison : le lecteur
de la CLI ignore déjà les clés inconnues (`apps/cli/src/capture.rs` l. 308-336), mais la tolérance
de `vqlab` à des clés supplémentaires par ligne n'a pas été vérifiée.

### 4.4 Conversion en luminance

| Sous-type | Conversion | Perte |
|---|---|---|
| NV12 | copie du plan Y, ligne par ligne (pas de ligne du pilote retiré) | aucune |
| YUY2 | un octet sur deux | aucune pour Y ; chrominance gardée seulement dans le flux natif |
| MJPEG | décodage JPEG de la composante Y par le décodeur déclaré | aucune ajoutée par l'outil ; la perte est en amont, dans la caméra |

Règle : le décodeur JPEG de O-4 et celui de O-5 sont **le même**, même version, pour qu'un rejeu
hors ligne et une réception temps réel voient les mêmes pixels ; tout changement de décodeur se
déclare et se rejoue sur les flux natifs gardés. La plage des échantillons (pleine ou limitée)
n'est pas supposée : elle s'écrit « inconnue » sauf si le type de média la déclare ; l'étalonnage
aveugle du front FF1 n'a pas besoin de la connaître (HYPOTHÈSE de conception : aucune mesure du
dépôt ne compare les deux plages).

### 4.5 Ce que l'outil relève pour la fiche du récepteur

Relevés nominaux (déclarés par le système) : nom convivial, types de média, type obtenu, plages des
commandes, valeurs relues. Relevés mesurés par l'outil, avec leur méthode écrite dans `bilan.json` :
cadence utile (images distinctes par seconde d'horloge du pilote), écarts d'horodatage (médiane,
p95, p99, maximum), pertes par cause, débit binaire du flux MJPEG (somme des tailles d'échantillon
par seconde : grandeur « Compression » de l'ADR 0017 § 4.2), latence de l'hôte (arrivée moins
horodatage du pilote). L'échelle s, la résolution optique et le bruit ne relèvent pas de l'outil :
ils se lisent en décodant (échelle par image de `fast-decode`) ou sur une mire (méthodes de
`QUAL-I2-05`, à écrire).

### 4.6 Débit disque (CALCUL, calculs § 1)

| Contenu écrit à 1280 × 720 et 30 i/s | Débit | 45 min (T_max du protocole) | 1 h |
|---|---|---|---|
| Flux natif YUY2 | 52,73 Mio/s (442,4 Mbit/s) | 139,05 Gio | 185,39 Gio |
| Flux natif NV12 | 39,55 Mio/s | 104,28 Gio | 139,05 Gio |
| Luminance seule (`luma.raw`) | 26,37 Mio/s | 69,52 Gio | 92,70 Gio |
| Flux natif MJPEG | inconnu (à mesurer, § 4.5) | inconnu | inconnu |

Conséquences : en YUY2, garder le flux natif ET la luminance demande 79,1 Mio/s ; une prise de
45 min ne tient sur disque qu'avec de la place de l'ordre de 200 Gio (CALCUL : 139,05 + 69,52 =
208,57 Gio). En MJPEG, la conversion se fait après la séance, segment par segment, chaque segment
décodé avec `--resume` puis supprimé (protocole § 3.3) ; seul le flux natif reste pendant la prise.
L'outil vérifie la place libre au départ et s'arrête proprement au budget (option
`--disk-budget`). Que le disque de la machine tienne 52,73 Mio/s en écriture continue pendant que
l'émetteur tourne : NOT RUN (session Windows ouverte exigée, mesure à faire hors séance).

### 4.7 Critères d'acceptation

Écrits avant toute réalisation (précisés par délégation, révisables par le propriétaire). Les
critères sans webcam sont des **TEST** sur une source simulée ; aucun n'est une mesure de webcam.

**Sans webcam (TEST)**, source simulée alimentée par un jeu de la caméra synthétique
(`vorqalux fast-synth`, programme G-C, 1280 × 720 : SIMULATION) encodé en YUY2, NV12 et MJPEG
par un encodeur de test (dépendance de développement seulement) :

| N° | Critère | Vérification |
|---|---|---|
| T4-1 | NV12 et YUY2 : `luma.raw` identique octet pour octet aux plans Y source | SHA-256 de `luma.raw` égal |
| T4-2 | NV12 et YUY2 : `fast-decode` sur le jeu écrit donne les mêmes `etats.csv` et le même SHA-256 de fichier que sur le jeu source | comparaison des sorties |
| T4-3 | MJPEG : deux conversions du même flux natif donnent le même `luma.raw` ; le décodeur et sa version sont écrits | SHA-256 égal ; champ présent |
| T4-4 | segments : décodage segment par segment avec `--resume` reconstruit le fichier ; temps cumulé = somme des durées des segments | rapport de `fast-decode` |
| T4-5 | pertes injectées par la source simulée (trou signalé, écart d'horodatage, cadence qui baisse sans perte) : chaque image écrite porte le bon `dropped_before`, cause par cause ; aucune perte fictive quand la cadence baisse en pose automatique | comparaison au scénario injecté |
| T4-6 | disque lent simulé : le fil de capture ne bloque jamais (temps par appel borné, relevé), les images jetées par l'outil sont comptées, aucune image écrite deux fois | compteurs et index |
| T4-7 | arrêt forcé du processus en cours de segment : les segments fermés ont leur `meta.json`, le segment ouvert n'en a pas (incomplet selon le contrat), l'index natif est cohérent jusqu'au dernier enregistrement complet | relecture par `CaptureReader` |
| T4-8 | budget disque : arrêt propre avant dépassement, bilan écrit | taille du répertoire |
| T4-9 | confidentialité : avec une caméra simulée dont le lien symbolique contient un faux numéro de série, aucun fichier de sortie ne le contient | recherche dans les sorties |
| T4-10 | horodatages hostiles (recul, saut, absence) : écrits tels quels dans `frames_webcam.jsonl`, `null` dans `frames.jsonl` quand ils sont absents ou non strictement croissants (§ 5.2), jamais remplacés par l'instant d'arrivée ; origine et cas comptés par cause, aucune panique | test adverse |
| T4-11 | aucune API réseau dans l'arbre de l'outil | méthode de `docs/SBOM.md` § 1 |

**Avec une webcam (NOT RUN tant qu'aucune n'est disponible)** : W4-1 `--list` publie les types de
média et les commandes ; W4-2 enregistrement de 10 min dans le mode retenu, pertes par cause,
régularité des horodatages, cadence utile, débit binaire MJPEG ; W4-3 commandes demandées puis
relues (pose, gain, mise au point), écarts publiés ; W4-4 enregistrement de l'émetteur en mode
mire puis en G-C, décodé par `fast-decode` (MESURE décodée hors ligne, information seulement,
jamais présentée comme une réception temps réel) ; W4-5 même
enregistrement pendant que l'émetteur tourne sur la même machine (variante V-1) : états prolongés
de l'émetteur comparés à une période témoin (protocole § 7). Chaque résultat est publié, y compris
négatif.

## 5. Étape O-5 : réception temps réel sur ordinateur

### 5.1 Trois voies, et celle qui est proposée

`SDK_ARCHITECTURE.md` § 9.3 et la décision A17 (§ 20) nomment deux voies ; la lecture du code en
fait apparaître une troisième.

| Voie | Contenu | Pour | Contre |
|---|---|---|---|
| A. Source vive dans la CLI (chemin court de A17) | remplacer le lecteur de `fastrealtime.rs` par la capture ; ajouter types et reprise | aucune nouvelle arête interne (CLI sous dérogation DEP-4) | duplique la chaîne du téléphone (duplications n° 1 et 2 de l'audit, soldées seulement à MIG-7) ; `--types` et `--resume` à lever (`cli.rs` l. 604-613) ; journal O-1 à écrire une seconde fois ; Windows et caméra entrent dans la CLI de recherche |
| B. Outil sur `FastSession` (proposée) | binaire hors workspace qui alimente `vq_ffi::session::fast::FastSession` (Rust pur) avec la capture du § 3 | **même chaîne que le téléphone** : pipeline, ingestion, magasin persistant, reprise, trace, finalisation et SHA-256 déjà écrits et éprouvés sur PC par `vq_ffi_fast_replay` (C6) ; le journal par état O-1, prévu « pour le pont natif d'abord, puis pour O-5 » (protocole § 3.5), s'écrit **une fois** dans `FastSession` pour les deux ; à MIG-7, `session/**` descend par `git mv` dans le runtime de `vorqalux-rx` (`SDK_ARCHITECTURE.md` § 4, § 17) : l'outil change un chemin d'import | dépend de `vq-ffi`, qui n'est pas une façade ; l'outil n'est pas une application du produit et relèverait du statut des outils de banc (comme `crates/fast/devbench`), statut que la décision A17 doit confirmer explicitement, avec l'extension de `tools/check_deps.py` ; ce n'est pas une levée de DEP-4 ; tire `jni` dans un binaire Windows (code inutilisé) ; `FastFrame` exige `pixel_stride = 1` (YUY2 désentrelacé par l'hôte) ; aucune option de types dans la configuration (C6) ; épinglage Windows absent de `vq-ffi` |
| C. Application sur le runtime de `vorqalux-rx` après MIG-7 | capture dans le module système de l'application (DEP-7), `FrameView` vers le runtime (`SDK_ARCHITECTURE.md` § 9.3) | voie du produit (`IND-I2-02`), règles DEP tenues | attend MIG-7 (`IND-I1-08`) ; la validation à deux récepteurs ne doit pas l'attendre (A17, colonne « coût d'attendre ») |

Proposition (précisée par délégation, révisable par le propriétaire ; la décision A17 reste à
l'équipe et sa ligne devrait nommer la voie B) : **B pour l'expérience, C pour le produit**, le
module de capture écrit une fois et repris tel quel de B à C. A reste possible si l'équipe préfère
ne pas lier un outil à `vq-ffi` ; ses coûts sont écrits ci-dessus.

Place de l'outil (précisé par délégation, révisable par le propriétaire) : une crate hors
workspace, sur le modèle de `crates/fast/devbench` (hors des membres de `Cargo.toml` l. 3-16),
avec son propre verrou, par exemple sous `tools/webcam/`, qui porte deux binaires (`vq-webcam-rec`
pour O-4, `vq-webcam-rx` pour O-5) et un module `capture` partagé, seul endroit où `unsafe` est
permis (règle DEP-7 appliquée par analogie au module système d'une application). Raisons : le
produit et son SBOM ne changent pas ; le registre gelé de la séance G prend l'empreinte de
`Cargo.toml`, `Cargo.lock`, `crates`, `apps/cli`, `apps/desktop` et `research/lab/tools`
(`research/reports/data/g_seance/geler_registre_G.py` l. 68-69), qu'un outil sous `tools/webcam/`
avec son propre verrou ne touche pas ; `tools/check_deps.py` doit alors être étendu à ce
répertoire (sinon l'outil échappe au contrôle).

### 5.2 Architecture de `vq-webcam-rx`

```text
fil capture (Media Foundation, module système)
   ReadSample → horodatage pilote, pertes par cause → (MJPEG : décodage Y ; YUY2 : désentrelacement ;
   NV12 : plan Y) dans un tampon recyclé → FastSession::submit (ne bloque jamais)
                                    │
FastSession (vq-ffi, Rust pur) : Ff1Realtime (front × F, étalonnage × 1, LDPC × L)
   → fil vq-ff1-ingest : Ff1Ingest → vq_rx::Receiver (magasin persistant, fsync) → SHA-256 relu
                                    │
fil relevé (1 Hz) : instantané, trace JSONL, journal par état (O-1), état thermique et charge
```

- **Fils** : la capture ne fait ni E/S disque ni attente (règle du téléphone, `SDK_ARCHITECTURE.md`
  § 9.1) ; le décodage MJPEG se fait soit dans le fil de capture (simple, mais il retarde la
  lecture suivante alors que le pilote ne garde qu'une image par défaut, E3), soit dans un fil
  dédié avec une file bornée d'échantillons natifs (proposé : ne pas retarder `ReadSample`). Coût
  du décodage JPEG d'une image 720p : NOT RUN.
- **Horodatage passé à `FastSession`** (précisé par délégation, révisable par le propriétaire) :
  `FastSession` transmet l'horodatage au front sans contrôle (`session/fast/mod.rs` l. 617, § 2.2).
  L'outil O-5 ne lui passe donc que l'horodatage du pilote (`MFSampleExtension_DeviceTimestamp`,
  ou son repli déclaré du § 3.5, le temps d'échantillon, origine écrite) converti en
  nanosecondes ; s'il est absent ou non strictement croissant par rapport au dernier passé,
  l'outil passe `None` pour cette image et compte le cas par cause (absent, recul, égalité) ; il ne
  passe jamais l'instant d'arrivée à sa place. La valeur brute et l'instant d'arrivée restent
  relevés à côté, dans le journal par image (§ 5.4). Le même choix vaut pour la conversion de O-4 :
  `frames.jsonl` porte l'horodatage retenu ou `null`, jamais l'arrivée ; la valeur brute va dans
  `frames_webcam.jsonl` (T4-10).
- **Consentement** : `accept: first` (premier manifeste valide), comme les bancs : aucune
  information de l'émission n'est passée au récepteur (C-7).
- **Sans fenêtre** : en variante V-1, l'émetteur couvre l'écran ; l'outil ne dessine rien et ses
  jalons se lisent dans ses journaux (protocole § 7) ; l'aperçu exigé par la pose automatique
  WinRT (E11) est une raison de préférer Media Foundation.
- **Épinglage** : non requis au départ ; s'il l'est, reprendre le module Windows de la CLI
  (`apps/cli/src/affinity.rs`) par les crochets de démarrage de fil de `RealtimeConfig`
  (`on_thread_start`, `crates/fast/src/ff1/realtime.rs` l. 133-136).
- **Coût** : sur PC, le temps réel FF1 n'est pas acquis en 4K (`SDK_ARCHITECTURE.md` § 12, REJEU +
  TEST) ; une image 720p a neuf fois moins de pixels qu'une image 4K (CALCUL : 3840 × 2160 /
  (1280 × 720) = 9), mais le coût du front ne suit pas forcément le nombre de pixels : tenue
  du temps réel en 720p, HYPOTHÈSE, NOT RUN. Elle se mesure d'abord par rejeu cadencé d'un
  enregistrement O-4 (`vq_ffi_fast_replay --speed`), puis en direct.

### 5.3 Reprise persistante

- Mécanisme existant : `FastSession::create` ouvre le magasin par `Receiver::open`, qui inventorie
  les sessions persistées ; la session interrompue reprend quand son manifeste réapparaît
  (`crates/ffi/src/session/fast/mod.rs` l. 32-38, 472-476 ; `crates/rx/src/receiver.rs`
  l. 164-168) ; un chunk vérifié n'est jamais perdu (`crates/rx/src/lib.rs` l. 8-12).
- Ce que le protocole exige en plus (C-6) : un **arrêt forcé du processus**, pas une fermeture
  propre. La garantie de `vq-rx` (journal après `fsync`) vaut pour ce cas par construction ; la
  preuve sur PC par un arrêt forcé réel du processus manque (à faire en TEST, § 5.6).
- Défaut à corriger avant l'expérience : le bail du magasin est une liste du **processus**
  (`crates/ffi/src/session/store.rs` l. 29-45) ; deux processus, par exemple une relance faite
  avant que l'ancien soit mort, pourraient ouvrir le même magasin. L'outil doit poser son propre
  verrou de fichier exclusif sur le magasin (ou `vq-ffi` doit le faire : changement de code à
  décider).
- Comptes publiés à la relance : octets et chunks déjà vérifiés (`resumed_verified_bytes`, protocole
  § 3.4), délai de reverrouillage, durée d'arrêt.

### 5.4 Journal par état (O-1) et journal par image

Contenu attendu (protocole § 3.5, O-1) : pour chaque état décodé, compteur et époque du bandeau,
étiquette, type (cellule et code), blocs, décodés, pertes par cause, horodatage local de la
dernière image qui y contribue ; pour chaque image, rang, horodatage du pilote, arrivée, pertes
par cause, verrouillage, échelle, coût du front ; le compteur de l'état qui complète le fichier.
Ces grandeurs existent dans le pipeline (événements `Frame` et `State`,
`crates/fast/src/ff1/realtime.rs` l. 300-307 ; colonnes de `etats.csv` et `images.csv` de
`fast-decode`, C2) mais `FastSession` ne les écrit pas (ligne d'état hachée seulement,
`ingest.rs` l. 155-173). Les écrire dans `FastSession` sert le téléphone et la webcam à la fois
(ligne `IND-I2-07`). Format proposé : JSONL, colonnes de `etats.csv` reprises à l'identique pour
que le script d'analyse O-6 lise le repli et le temps réel de la même façon.

### 5.5 Ce qui est partagé avec le récepteur Android

| Élément | Partagé | Propre à la webcam |
|---|---|---|
| Pipeline FF1 temps réel, sessions à types mêlés, politique de saut | oui (`Ff1Realtime`) | |
| Ingestion, magasin, reprise, SHA-256, consentement, instantané, trace | oui (`FastSession`, `vq-rx`) | |
| Journal par état O-1 | oui, s'il est écrit dans `FastSession` (voie B) | |
| Limitation aux types (`--types`) | à ajouter une fois dans la configuration de `FastSession` (le filtre existe dans `Ff1ReceiverConfig::types`, `crates/fast/src/ff1/receiver.rs` l. 67-68) | |
| Source de capture, commandes, horodatage, pertes par cause | | module `capture` (Media Foundation) ; côté Android, Kotlin |
| Conversion de format | | désentrelacement YUY2, décodage MJPEG |
| Politique de pose | règles à porter plus tard en recommandations du moteur (`SDK_ARCHITECTURE.md` § 11, après parité) | traduction en commandes UVC (§ 3.4) |
| Épinglage | | Windows (module de la CLI à reprendre) |

### 5.6 Critères d'acceptation de O-5 sans matériel (TEST)

| N° | Critère |
|---|---|
| T5-1 | Source simulée rejouant un enregistrement O-4 (ou un jeu de `fast-synth`) à sa cadence : empreintes de décodage (`states_sha256`, blocs) identiques à celles de `vq_ffi_fast_replay` sur le même jeu, à défaut d'images refusées (rejouer sans perte, puis à cadence accélérée en publiant les refus) |
| T5-2 | Arrêt forcé du processus à 30 à 70 % des octets vérifiés, attente, relance sur le même magasin : fichier final au SHA-256 attendu, chunks vérifiés à la relance au moins égaux à ceux de l'arrêt |
| T5-3 | Seconde instance lancée sur le même magasin pendant que la première vit : refus |
| T5-4 | Journal par état : chaque compteur décodé présent une fois ; compteur de complétion présent ; lecture par le script O-6 identique à celle d'un `etats.csv` de repli sur le même jeu |
| T5-5 | Consentement `first`, aucune option dépendant de l'émission ; ligne de commande et journaux publiés (canal caché exclu, protocole § 7) |
| T5-6 | Coût : rejeu cadencé d'un jeu 720p à ×1 et ×1,25, refus et retards publiés (TEST de coût, jamais présenté comme une réception) |
| T5-7 | Horodatages hostiles injectés par la source simulée (absence, recul, égalité, saut, gigue) : aucune panique ; `FastSession` ne reçoit que l'horodatage retenu ou `None`, jamais l'instant d'arrivée (§ 5.2) ; comptes par cause publiés dans le journal |

Avec une webcam (NOT RUN) : réception de l'émetteur en mode mire puis en G-C, en V-2 puis en V-1,
avec arrêt forcé et relance ; c'est la répétition O-7 côté RX-2.

## 6. Ce qu'on peut prédire avant toute mesure

### 6.1 Échelle et cellules (CALCUL, calculs § 3)

Webcam 720p cadrée sur l'écran EU-REF à 95 % de la hauteur : s = 0,342. Période d'un motif alterné
(deux cellules de valeurs opposées) en pixels capteur :

| Type de G-C | Cellule (px écran) | Cellule vue (px capteur) | Période du motif alterné (px capteur) | Lecture du théorème d'échantillonnage |
|---|---|---|---|---|
| `c2:3`, `c2:2` | 2 | 0,68 | 1,37 | sous 2 px (CALCUL) : le motif est échantillonné avec repliement ; la non-lecture qui en est attendue est un raisonnement, pas un calcul (une grille connue lue avec un code correcteur n'est pas exclue par le seul critère) |
| `c4:3` | 4 | 1,37 | 2,74 | au-dessus de 2 px, mais proche de la limite : la réponse de l'optique, du dématriçage et de la compression décide |
| `c8:0` | 8 | 2,74 | 5,47 | nettement au-dessus de la limite |

Repères du dépôt à une échelle voisine (s = 0,317, prise E4 du registre de G, 1280 × 720) :

| Source | Récepteur | Résultat | Étiquette |
|---|---|---|---|
| `research/reports/FF1_A5_types_meles.md` l. 167-171 | caméra synthétique, E4 1280 × 720 | PASS ; types lus et admis `c4:3`, `c8:0` ; D = 105,5 Kio/s ; fichier de 512 Kio en 4,7 s (109,7 Kio/s) | SIMULATION (« la caméra synthétique est trop clémente avec l'égaliseur », l. 150-151) ; D : CALCUL (somme des NET D5 des types admis, l. 159), pas un débit de fichier |
| `STATUS.md`, entrée « ÉTAT À 00 h 55 le 2026-12-07 » | Galaxy S24+ tenu à la main, prise GC-E4 en 1280 × 720 | PASS ; `c4:3` et `c8:0` admis ; D = 105,5 | MESURE physique décodée hors ligne sur PC (décodages) ; D : CALCUL (somme des NET D5 des types admis), pas un débit de fichier ; résultats provisoires de `STATUS.md`, rapport de la séance G non encore publié ni relu |
| même entrée | Galaxy S24+, GC-E5 en 1280 × 720 à double distance (s = 0,158) | INCOMPLETE ; `c8:0` à 57 % de pertes | MESURE physique décodée hors ligne sur PC ; résultats provisoires de `STATUS.md` |
| même entrée | Galaxy S24+, GC-E5' en 640 × 360 de près (s = 0,158) | PASS, fichier en 43,0 s (11,9 Kio/s) ; `c8:0` lu à 3,68 % de pertes, non admis | MESURE physique décodée hors ligne sur PC (le débit de 11,9 Kio/s est un débit de fichier hors ligne) ; résultats provisoires de `STATUS.md` |

Réserve : le rapport de la séance G (`research/reports/G_seance.md`) était en cours de rédaction, non
committé, au moment de cette étude ; dès sa publication, ses chiffres et ses échelles mesurées font
foi et remplacent ceux de `STATUS.md` repris ici, dont les échelles sont les valeurs nominales du
registre de G.

Lecture : à s = 0,158 (nominale), la même cellule de 8 px vue à 1,26 px capteur a donné 3,68 % de pertes
dans un mode 640 × 360 de près et 57 % dans un mode 1280 × 720 à double distance, sur le même
téléphone et la même émission. **L'échelle seule ne prédit donc pas la lisibilité** : à échelle
égale, le mode de capture, la distance, le traitement d'image et la tenue changent le résultat
(cause de l'écart : HYPOTHÈSE, non démontrée ; le rapport de la séance G la discutera).

### 6.2 Prédiction (HYPOTHÈSE, à confronter à la mesure)

| Type | Prédiction pour une webcam 720p ancienne en MJPEG à s ≈ 0,342 | Force de l'argument |
|---|---|---|
| `c2:*` | non lus | forte : limite d'échantillonnage (période : CALCUL ; non-lecture : raisonnement) ; cohérent avec E4 en SIMULATION, où ils ne sont pas lus, et avec GC-E4 sur le téléphone, où seuls `c4:3` et `c8:0` sont rapportés admis par `STATUS.md` ; le projet de rapport de la séance G (`research/reports/G_seance.md`, non committé ni relu au moment de cette étude) donne 100 % de pertes sur `c2:3` et `c2:2` à E4 (MESURE décodée hors ligne, son tableau d'admission, l. 174-175) |
| `c4:3` | incertain, plutôt non lu ou lu avec pertes | faible : le téléphone le lit à 1,27 px, mais avec une meilleure optique, une source non compressée et un mode 720p obtenu par le traitement d'un capteur bien plus défini que 720p (fait de matériel : HYPOTHÈSE, le mode de réduction du téléphone n'est pas documenté dans le dépôt) |
| `c8:0` | lu ; reconstruction du fichier par ce type seul plausible | moyenne : 2,74 px capteur, plus que les 2,54 px de E4 ; mais compression, bruit et pose automatique inconnus |
| Bandeau et marqueurs | lus (cellule de bandeau à 6,84 px) | moyenne |

Ordres de grandeur pour le fichier de 4 Mio de l'expérience (CALCUL sur des NET D5 en SIMULATION,
calculs § 7 ; ce ne sont pas des débits de fichier) : `c8:0` seul, environ 362 s ; `c4:3` et
`c8:0`, environ 39 s ; les deux restent sous T_max = 45 min. Rapport avec un récepteur qui lit les
quatre types (759,4 Kio/s en SIMULATION à E1) : 7,2 ou 67,2, au-dessus du seuil de 2 de C-8 dans
les deux cas (CALCUL sur SIMULATION : la condition C-8 se juge sur des débits mesurés, jamais sur
ce calcul).

### 6.3 Pourquoi l'extrapolation depuis le téléphone en 1280 × 720 n'est qu'une hypothèse

1. **Optique** : focale fixe et petite lentille d'une webcam ancienne contre l'optique d'un
   téléphone récent ; mise au point souvent fixe ; la profondeur de champ à la distance de pose est
   inconnue.
2. **Capteur et traitement** : le mode 1280 × 720 du téléphone est produit par son traitement
   d'image à partir d'un capteur bien plus défini (réduction, réduction de bruit, accentuation :
   non documentés ici) ; une webcam 720p ancienne a un capteur natif proche de 720p, dématricé à
   pleine définition : sa résolution de luminance est vraisemblablement plus basse à nombre de
   pixels égal.
3. **Compression** : le téléphone livre un plan Y brut ; la webcam livrera probablement du MJPEG
   (§ 3.2), dont l'effet sur les cellules de 1,4 à 2,7 px n'est mesuré nulle part (§ 3.3).
4. **Bruit et pose** : pose manuelle de 8 ms et ISO 110 sur le téléphone ; pose et gain
   automatiques probables sur la webcam, avec un risque de pose longue (mélange d'états) et de
   cadence qui baisse (E12).
5. **Cadence et horodatage** : horodatage capteur du téléphone contre horodatage de pilote dont la
   sémantique n'est pas documentée (E6) ; pertes signalées différemment (§ 3.6).
6. **Tenue** : le téléphone est tenu à la main (flou de bougé possible), la webcam est fixe : cet
   écart joue dans le sens favorable à la webcam.
7. **Échelle réelle** : s = 0,342 suppose l'écran à 95 % de la hauteur ; le champ de vision réel de
   la webcam fixe la distance nécessaire, inconnue.
8. **L'échelle ne suffit pas** : à échelle égale, deux modes du même téléphone ont donné 3,68 % et
   57 % de pertes sur `c8:0` (§ 6.1).

Toute affirmation sur la lisibilité par la webcam attend donc la mesure (W4-4, puis O-7) ; une
prédiction démentie est publiée avec la prise qui la dément (protocole § 8).

## 7. Plan de réalisation

### 7.1 Étapes (précisées par délégation, révisables par le propriétaire)

| Étape | Contenu | Dépend de | Preuve | Matériel |
|---|---|---|---|---|
| W-0 | Relecture de cette étude ; décision A17 (voie B proposée) ; choix du paquet de capture et du décodeur JPEG par la grille du § 3.7, licences lues dans les sources | cette étude | décision écrite | aucun |
| W-1 | Module `capture` : énumération, types de média, Source Reader, horodatage du pilote, trous, commandes relues ; **source simulée** qui rejoue des échantillons natifs à cadence | W-0 | TEST (source simulée ; énumération sur une machine sans caméra : liste vide sans erreur ; accès refusé simulé : distingué d'une absence de caméra dans `--list` et dans `journal.jsonl`, § 3.1) | aucun |
| W-2 | Outil O-4 `vq-webcam-rec` (§ 4) | W-1 | T4-1 à T4-11 (TEST) | aucun |
| W-3a | Journal par état O-1 dans `FastSession` ; option de types dans sa configuration ; verrou de magasin entre processus | `IND-I2-07` (O-1) | TEST et REJEU sur PC, empreintes inchangées | aucun |
| W-3b | Outil O-5 `vq-webcam-rx` sur `FastSession` (§ 5) | W-1, W-3a | T5-1 à T5-7 (TEST) | aucun |
| W-4 | Essais sur une vraie webcam : W4-1 à W4-5, fiche du récepteur, réception temps réel de la mire puis de G-C, arrêt forcé et relance | W-2, W-3b, `QUAL-2RX-01`, méthodes `QUAL-I2-05` | MESURE (hors série) | webcam ; écran ; propriétaire pour tout plein écran (« go » écrit, protocole § 5.1) |
| W-5 | Répétition O-7 et séance O-8 de l'expérience | W-4, `IND-I2-07` | MESURE | S24+, webcam, propriétaire |
| W-6 | Réception webcam du produit (voie C) | MIG-7 (`IND-I1-08`), W-4 | niveaux 5 Android vers Windows et Windows vers Windows (`IND-I2-02`) | webcam |

Sans le second récepteur : W-0 à W-3b. Une webcam intégrée à un ordinateur portable peut servir à
éprouver W-1 et W-2 (TEST de l'outil), jamais de récepteur de l'expérience (protocole § 2.2).

### 7.2 Risques

| Risque | Effet | Parade |
|---|---|---|
| La webcam n'offre 720p à 30 i/s qu'en MJPEG (§ 3.2) | cellules dégradées, RX-2 qui ne lit que `c8:0`, ou rien | c'est l'hétérogénéité visée : publier ; garder le flux natif pour rejouer avec d'autres décodeurs |
| Pas de pose manuelle ni de verrouillage | pose longue, états mélangés, cadence qui baisse | relever pose et cadence par image ; éclairage ambiant déclaré ; résultat publié tel quel |
| Horodatage du pilote absent ou de sémantique inconnue | attribution des rangées dégradée, pertes mal comptées | repli sur le temps d'échantillon, origine écrite ; test adverse T4-10 ; comparer à l'arrivée |
| Fil de capture trop lent (une image en tampon, E3) | pertes silencieuses | décodage hors du fil de capture ; `MAX_BUFFERS` relevé ; pertes par cause |
| Variante V-1 : émetteur et RX-2 sur la même machine | états prolongés, pertes | mesurer contre une période témoin (protocole § 7) ; préférer V-2 si une seconde machine est disponible |
| Deux processus sur un même magasin à la relance | corruption possible | verrou entre processus (W-3a), T5-3 |
| Dépendance nouvelle (capture, JPEG) | licence, réseau, `unsafe`, taille | grille du § 3.7 ; outil hors workspace ; contrôle `tools/check_deps.py` étendu |
| Ajout sous `crates/`, `apps/cli`, `apps/desktop` ou `research/lab/tools` | empreinte du registre gelé de G changée | outil sous `tools/webcam/` avec son verrou ; tout changement de `vq-ffi` (W-3a) par commit dédié, annoncé |
| Disque insuffisant ou trop lent en YUY2 | enregistrement incomplet | budget et vérification au départ (§ 4.6) ; MJPEG natif seul pendant la prise |
| Réception temps réel non tenue sur le PC | O-5 en échec | repli O-4 et décodage hors ligne, publié comme tel (protocole § 3.3 et § 6.1) |
| Confidentialité (lien symbolique, numéro de série) | fuite dans un fichier publié | jamais écrit ; T4-9 |

### 7.3 Ce qui reste ouvert

1. Décision A17 : la voie B n'y figure pas encore (`SDK_ARCHITECTURE.md` § 20) ; à trancher par
   l'équipe, avec la place de l'outil (`tools/webcam/` proposé).
2. Paquet de capture et décodeur JPEG : choix après lecture des licences dans les sources et essai
   de la grille du § 3.7.
3. Sémantique de l'horodatage du pilote, signalement des trous et prise en charge des commandes
   (pose étendue, verrouillage) par une webcam ancienne : NON VÉRIFIÉ, se fermera sur l'appareil.
4. Borne de bande USB 2.0 : lire la spécification de l'éditeur (E14, NON VÉRIFIÉ) ; mode de
   transfert de l'appareil (isochrone ou en masse, E19) : à relever, il change la borne (§ 3.2).
5. Méthodes de mesure des descripteurs (résolution optique, bruit, échelle) : `QUAL-I2-05`.
6. Appareil précis et date : `QUAL-2RX-01`, décision du propriétaire.
7. Dépendances de `QUAL-2RX-02` : elle ne dépend aujourd'hui que de `IND-I2-07` pour les outils ;
   si RX-2 est une webcam, elle dépend aussi des outils O-4 et O-5. La ligne n'est pas modifiée
   ici, l'appareil n'étant pas choisi ; à revoir quand `QUAL-2RX-01` sera rempli.
8. Programme adapté au bas d'échelle (15 i/s) : hors de cette étude (protocole § 4.5).
9. Accès d'un outil de bureau non empaqueté à la caméra selon les réglages de confidentialité
   (E18) : forme exacte du refus vue par Media Foundation NON VÉRIFIÉE ; l'outil ne doit pas
   confondre refus et absence (§ 3.1, W-1).
10. Horodatage transmis au front sans filtre par `fast-decode` et par `FastSession` (§ 2.2) : la
    règle du § 5.2 protège les outils webcam ; un filtre dans `FastSession` elle-même (pour le
    téléphone aussi) serait un changement de code à décider à part, hors de cette étude.
11. Identifiants de backlog : `IND-I2-08` est déjà proposé par l'étude parallèle du même lot
    (`research/reports/DESCRIPTEURS_methodes_de_mesure.md`, « Outils de relevé des descripteurs ») ;
    cette étude propose donc `IND-I2-10` (O-4), `IND-I2-09` (O-5) et `QUAL-2RX-03`. Les deux jeux
    de lignes sont à porter ensemble, en vérifiant qu'aucun autre lot n'a pris ces numéros entre
    temps.

### 7.4 Lignes de backlog proposées

Précisées par délégation, révisables par le propriétaire. Format du fichier (8 champs, point-virgule
au lieu de virgule dans un champ).

Modification de `IND-I2-05` (l'étude est écrite ; l'outillage passe aux deux lignes neuves) :

```text
IND-I2-05,I2,P0,Étude de la réception sur ordinateur par webcam (RX Desktop) pour l'expérience à deux récepteurs et l'interopérabilité PC vers PC et smartphone vers PC (arbitrage § 7); outillage porté par IND-I2-10 (O-4) et IND-I2-09 (O-5),IND-I1-25,research/reports/RX_DESKTOP_webcam_etude.md relu et committé avec ses notes (research/reports/data/rx_desktop_webcam/): API de capture; formats dont MJPEG; exposition; cadence réelle; descripteurs de l'ADR 0017 § 4.2 pour la classe RU-W; chemin vers IND-I2-02; aucune mesure inventée,EN_COURS,INDUSTRIALISATION
```

Lignes neuves :

```text
IND-I2-10,I2,P0,Outil d'enregistrement webcam O-4 (protocole QUAL-2RX-00 § 3.5; étude IND-I2-05 § 4): énumération et types de média; flux natif gardé tel quel; horodatage du pilote; pertes comptées par cause; commandes demandées puis relues; conversion en jeux vqlab-capture-1 par segments; source simulée,IND-I2-05,Critères T4-1 à T4-11 de l'étude tenus par TEST contre la source simulée; aucun lien symbolique ni numéro de série dans les sorties; licences des dépendances lues dans les sources; capture d'une vraie webcam NOT RUN tant que le matériel manque,TODO,INDUSTRIALISATION
IND-I2-09,I2,P0,Réception temps réel sur ordinateur par webcam O-5 sur la session rapide native (même chaîne que le téléphone; étude IND-I2-05 § 5): source vive; journal par état O-1 de IND-I2-07 branché sur la source webcam; horodatage du pilote seul passé à la session (None sinon; jamais l'arrivée); limitation aux types et verrou de magasin entre processus (étape W-3a de l'étude); arrêt forcé et relance,IND-I2-10;IND-I2-07,Critères T5-1 à T5-7 de l'étude tenus par TEST et REJEU sur PC; empreintes de décodage identiques à celles du rejeu de la session native; réception d'une vraie webcam NOT RUN tant que le matériel manque; aucun résultat inventé,TODO,INDUSTRIALISATION
QUAL-2RX-03,I2,P1,Fiche du second récepteur webcam (classe RU-W) et essais hors série W4-1 à W4-5 de l'étude IND-I2-05: types de média; cadence utile; pertes par cause; débit binaire MJPEG; commandes relues; enregistrement de l'émetteur décodé hors ligne,QUAL-2RX-01;IND-I2-10;QUAL-I2-05,Fiche publiée selon les descripteurs de l'ADR 0017 § 4.2 (mesuré ou nominal); résultats négatifs publiés; aucun résultat présenté comme réception temps réel s'il vient d'un décodage hors ligne,NOT_RUN,QUALIFICATION
```

Modification de `IND-I2-02` (dépendance ajoutée : l'outil O-5 précède la réception du produit) :

```text
IND-I2-02,I2,P0,Réception par webcam sous Windows (Media Foundation; plusieurs caméras); RX Desktop préparé afin de faciliter l'expérience à deux récepteurs et de progresser vers l'interopérabilité PC vers PC et smartphone vers PC (arbitrage § 7),IND-I1-08;QUAL-2RX-01;IND-I2-05;IND-I2-09,Niveau 5 Android vers Windows; niveau 5 Windows vers Windows (PC vers PC),TODO,INDUSTRIALISATION
```

## 8. Ce que cette étude ne fait pas

Elle ne mesure rien, ne branche aucune caméra, ne choisit ni paquet ni décodeur, ne modifie aucun
code, aucun ADR ni le backlog (les lignes du § 7.4 sont des propositions), ne désigne ni ne qualifie
aucun profil (ADR 0015 § U9, point 7), et ne présente aucun débit comme une performance : les seuls
nombres sont des CALCUL (sur des constantes écrites, ou sur des résultats de SIMULATION et des
décodages hors ligne déjà publiés dans le dépôt, cités avec leur étiquette).
