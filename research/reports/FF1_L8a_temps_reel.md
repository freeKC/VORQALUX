# FF1, lot L8a : cœur temps réel du récepteur (PC seulement)

Date : 2026-12-04. Base : `25238e0`. ADR : `docs/adr/0012-profil-rapide-binaire-dense-ldpc.md` (D6,
« Budget temps réel », lots L6 et L8). Pièces : `research/reports/data/ff1_L8a/`.

> **Révision après relecture adverse (même jour, §12).** Deux relecteurs ont trouvé des pertes
> d'états non comptées, une règle (1) contraire à D6, un test instable et une marge mesurée
> seulement sur images synthétiques. Corrections faites et REMESURÉES sur les vraies rafales FF1
> de la séance B (F-r1 : code 1, tenue 8 ; F-r3 : code 3, tenue 6 ; REJEU, lecture seule) : voir
> §12, qui PRIME sur les §0 à §11 partout où ils diffèrent. Le §13 (contrôle de l'orchestrateur à
> l'intégration) nuance à son tour le §12 : ×1 n'a été tenu que 2 fois sur 5. En bref : marge réelle sur ce PC
> **1,0** (×1 tenu, ×1,25 non tenu), pas 1,5 ; recalage amorti ramené de N = 4 à **N = 2** (N = 4
> perd 0,805 % des blocs sur F-r3) ; états jamais vus comptés ; règle (1) qui retire d'abord une
> image prédite couverte.

**Nature des résultats.** Tout ce qui suit a tourné sur CE PC (Intel i9-13980HX, 8 cœurs P et 16
cœurs E, 32 fils ; fils non épinglés), session Windows déverrouillée (vérifié avant chaque mesure :
`LogonUI.exe` absent), **machine chargée** (un autre agent compilait et mesurait en même temps ;
charge relevée avant chaque essai : 1 à 37 %). Les jeux décodés viennent de la caméra
SYNTHÉTIQUE (`research/tools/ff1_croise.sh --mode pleine` : vrai émetteur hors écran → `vorqalux fast-synth
--emitted` → 3840 × 2160, 30 i/s) : **SIMULATION**. Les §1 à §11 n'utilisent comme images réelles
que la rafale A-r1 du soir (trame du LABO, pas FF1) pour la détection des marqueurs : **REJEU**.
Les rafales FF1 réelles de la séance B (filmées par le téléphone le 2026-12-04) ne sont utilisées
qu'au §12 (REJEU sur PC). **Rien de ce lot n'a tourné sur le téléphone : tout coût « sur
l'appareil » est NOT RUN.**

Ce PC n'a pas une vitesse stable : à machine presque au repos, le même banc a donné des durées
≈ 1,35 fois plus longues à 13 h qu'à 12 h (cause non établie : fréquence, chaleur ?). Toute
comparaison ci-dessous est donc faite DOS À DOS (binaires alternés dans la même boucle), répétée
3 fois, médiane publiée.

## 0. Résumé

| Point de la tâche | Résultat | Statut |
|---|---|---|
| 1. État des lieux, un fil, pleine résolution | marqueurs 19,7–21,6 ms (A-r1 réel : 21,1 ms médian) ; recalage 19–21 ; échantillonnage 18–20 ; égalisation 21–23 ms par image ; étalonnage + π⁻¹ 12–14 ms, LDPC 19–20 ms (code 3) par état (§1) | TEST, SIMULATION / REJEU |
| 2. Suivi des marqueurs par région | 1,35 ms (synthétique) et 1,40 ms (A-r1 réel) médians par image suivie contre 18,5 et 21,1 ms : **cible ≤ 4 ms atteinte** ; coins IDENTIQUES au bit près à la détection complète sur 932 images réelles et 3 × 120 synthétiques ; blocs décodés identiques (empreintes) ; repli testé (saut, marqueur masqué, image noire, retour) | TEST, REJEU, SIMULATION |
| 3. Recalage amorti | ~~N = 4 retenu par défaut~~ : sur la rafale RÉELLE F-r3 (code 3, tenue 6), N = 4 perd 0,805 % des blocs (36 344 / 36 639), N = 1 et N = 2 aucun ; **défaut ramené à N = 2** (§12). Synthétique : recalage 19,3 → 9,5 ms par image à N = 4, 0 bloc perdu (§3) | SIMULATION, puis REJEU (§12) |
| 4. Pipeline temps réel | `vq_fast::ff1::realtime` : 2 fils de front + 1 d'étalonnage + 2 LDPC, files bornées, aucun fork-join, entrée jamais bloquante, dégradation (1)–(4) comptée ; mêmes états et mêmes blocs que `Ff1Receiver` (petit format : F, L ∈ 1..4, deux répétitions ; pleine résolution : 4 combinaisons de fils) | TEST |
| 5. Coûts restants du lot L6 | étage d'étalonnage (combinaison + étalonnage + π⁻¹) 29,6–35,0 → 18,7–19,8 ms ; égalisation ÷ 4,8 ; échantillonnage ÷ 1,9 ; LDPC à mémoire gardée − 5 % ; **0 bit décodé changé** (sorties hors ligne identiques à `HEAD`, vecteurs dorés inchangés) | TEST |
| 6. Rejeu cadencé, X = 1, 2 + 1 + 2 fils | ~~0 état abandonné~~ : ce compte ignorait les états JAMAIS VUS (toutes leurs images refusées), désormais comptés (§12). Rafales réelles, binaire corrigé : F-r3 ×1 **tenu** 3 essais sur 3 (0 état perdu, 36 639 / 36 639 blocs, SHA-256 identique) ; F-r1 ×1 tenu 2 essais sur 2 (0 état perdu malgré 139 à 170 images retirées, 30 756 / 30 756 blocs) | REJEU + TEST (§12) |
| 6. Marge (plus grand X sans état perdu ni bloc perdu) | ~~1,5 / 1,75~~ (images synthétiques, pertes non comptées). **Rafales réelles : 1,0** (×1 tenu ; ×1,25 non tenu : F-r3 9 états perdus, F-r1 1 état perdu) ; 3 fils de front : 1,25 sur F-r3. **Marge ≥ 3 : NON ATTEINTE.** Étage limitant : le front | REJEU + TEST (§12) |
| 7. Validation | voir §7 (première version) et §12.6 (après corrections : 692 / 0 / 17) | TEST |

## 1. État des lieux (avant toute modification)

Mesures sur UN fil (`vorqalux fast-decode --threads 1`, binaire de `HEAD` gardé à part), jeu
`c3` : `research/tools/ff1_croise.sh --mode pleine --code 3 --size 3000000 --states 60 --keep` (120 images,
60 états, 0 bloc perdu, PASS). Quatre passages entre 11 h 47 et 12 h 05, session déverrouillée
(un passage interrompu par la pause de la séance physique a été refait).

| Étage (moyenne) | `HEAD`, un fil | Remarque |
|---|---|---|
| Marqueurs (détection complète + homographie) | 19,7 à 21,6 ms par image | une image sur deux seulement est démodulée en entier (l'autre est à cheval sur deux états) |
| Bandeaux | 0,08 à 0,09 ms | |
| Règles | 3,7 à 4,1 ms | |
| Recalage par pilotes | 19,0 à 20,6 ms par image (≈ 35 ms par image propre) | |
| Échantillonnage | 18,1 à 20,4 ms (≈ 34 ms par image propre, ≈ 31 ns par cellule) | |
| Égalisation | 21,2 à 22,8 ms (≈ 39 ms par image propre) | |
| Étalonnage + π⁻¹ (par état) | 12,3 à 14,0 ms | |
| LDPC, code 3 (par état) | 18,7 à 20,2 ms | |
| Ingestion `vq-rx` (par état) | 1,5 ms (max 61 ms) | |
| Image entière (`push_frame`) | 100 à 111 ms ; 8,6 à 9,6 images/s | |

Le « 12 fois trop lent » du rapport L6 (§6) ne s'y retrouve pas : session déverrouillée, la
détection des marqueurs coûte ≈ 20 ms sur un fil (constat de l'orchestrateur : session verrouillée
la nuit). L'assemblage n'était pas mesuré à part à `HEAD` : son code n'a pas changé de calcul au lot
L8a, il coûte 0,01 ms par image (banc `ff1_rt`).

**Marqueurs sur de vraies images** (REJEU, lecture seule,
`work/lab/soir-20261203/A-r1/capture/`, 932 images 3840 × 2160) : détection complète 21,1 ms
médiane (p95 22,5, max 26,8) : même ordre que les 22,9 ms du rapport L1 §8 sur A-d1.
*Comparabilité* (vérifiée dans le code) : la trame du labo a les MÊMES marqueurs que FF1 :
ArUco `DICT_4X4_50` d'identifiants 0..3, même détecteur `vq_phy::detect`, module
`M = max(6, ⌊min(L, H)/100⌋) = 20` pour l'écran 3200 × 2000 (`FrameLayout::new`), donc carrés de
6 modules aux mêmes positions que FF1 à M = 20 ; seuls diffèrent le bandeau (centré au labo, ancré
à `x = 10M` en FF1) et le contenu des données (texture, donc nombre de faux candidats) ; optique,
flou et bruit sont réels. Le coût de la détection est donc comparable ; le décodage FF1, lui, ne
l'est pas (ces images ne portent pas de trame FF1).

## 2. Suivi des marqueurs par région

Module `crates/fast/src/ff1/track.rs` (`MarkerTracker`, `TrackingOptions`), activé par
`FrontOptions::tracking` (désactivé par défaut : comportement de `HEAD`).

- **Fenêtre** : boîte des coins du marqueur à l'image précédente élargie de la marge de dérive
  (48 px capteur par défaut) ET d'une marge de contexte de `r + 2` blocs de seuillage du détecteur
  (112 px en 3840 de large : rayon `r` = 5 blocs de 8 px sur l'image réduite 2 × 2), alignée sur la
  grille des blocs (16 px). Les moyennes de blocs et les seuils qui touchent la composante du
  marqueur sont alors ceux de la détection complète, la lecture et le raffinement sous-pixel se
  font sur l'image pleine résolution : **les coins rendus sont les mêmes nombres**. La règle de la
  passe permissive de `Locator::detect` est reproduite dans les fenêtres. Quatre fenêtres ≈ 10 %
  des pixels.
- **Taille justifiée par la dérive mesurée** : déplacement d'un marqueur d'une image à la
  suivante sur A-r1 (REJEU, 3 724 couples) : médiane 2,1 px, p95 6,2 px, **max 20,2 px** ; marge de
  48 px = 2,4 fois le maximum. Synthétique : 0,005 px médian (dérive par sauts d'une seconde).
- **Repli sur la détection complète** (`LocateMode`) : aucune image précédente à au moins trois
  marqueurs (démarrage, image noire) ; un marqueur suivi absent de sa fenêtre ; incohérence
  (déplacement > marge ou côté changé de plus de 15 %) ; contrôle périodique toutes les 30 images
  suivies. Verrouillage sur trois marqueurs (quatrième hors champ : cadrage serré) : le quatrième
  n'est recherché qu'au contrôle suivant (la détection complète le retrouverait plus tôt ; écart
  borné à 30 images). Le suivi ne prédit aucune position : chaque marqueur est relu et identifié à
  chaque image.

| Jeu | Détection complète p50 | Suivi p50 (images suivies) | Moyenne toutes images | Écart des coins | Images suivies |
|---|---|---|---|---|---|
| A-r1, 932 images réelles (REJEU) | 21,1 ms | **1,40 ms** (p95 1,51, max 2,51) | 2,04 ms | **0 px sur 932** | 901 (30 contrôles, 1 démarrage) |
| c3 synthétique, 120 images | 18,5 ms | **1,34 ms** | 1,97 ms | 0 px | 116 |
| dérive 10 px/s, 120 images | 19,5 ms | 1,36 ms | 1,98 ms | 0 px | 116 |
| dérive 40 px/s (un marqueur sort du capteur), 120 images | 39,6 ms (passe permissive à chaque image) | 2,18 ms (trois marqueurs) | 3,15 ms | 0 px | 116 |

Pièce : `marqueurs.csv`. **Cible ≤ 4 ms par image sur un fil en régime suivi : atteinte** (1,3 à
2,2 ms ; la moyenne incluant les contrôles périodiques reste ≤ 3,2 ms). Blocs décodés : empreintes
FNV identiques avec et sans suivi sur c3, d10 et d40 (`recalage_amorti.csv`, colonne
`empreinte_blocs`, lignes « détection complète » contre N = 1) ; test cargo
`tracking_gives_the_same_blocks_as_full_detection`. Tolérance retenue pour les positions : 0 (égalité
exacte), justifiée par la construction des fenêtres ; elle tient sur toutes les images mesurées.
Tests du repli (`tests/ff1_realtime.rs`, `tracking_falls_back_and_never_keeps_a_false_lock`) : à
chaque image d'une séquence (démarrage, dérive de 7 px, saut de 90 px, saut de 360 px, retour,
marqueur masqué, image noire, retour), les marqueurs rendus par le suivi sont exactement ceux de la
détection complète de la même image ; aucun verrouillage n'est maintenu sur une image noire.

## 3. Recalage amorti (D6)

`FrontOptions::register_every` = N. Une image « ancre » recalcule le champ de décalages (recalage
par pilotes) ; une ancre est due toutes les N images démodulées, sur une image dont une observation
couvre au moins la moitié des rangées (sinon au plus tard après 2N) : sans cette condition, les
ancres tombaient toujours sur les images de transition (images propres et de transition
alternent) et le champ venait d'une bande étroite. Toute image qui suit un repli de la détection,
un changement de session ou un déplacement de l'écran de plus de la marge de dérive devient ancre
et coupe la chaîne. Les autres images réutilisent le champ de la dernière ancre antérieure d'au
moins `REGISTER_LAG` = 3 images (règle fixe : le résultat ne dépend ni de F ni de
l'entrelacement) ; l'ancre publie son champ dès son recalage, avant l'échantillonnage (avec un
retard de 2, les images suivantes attendaient l'ancre 13 ms en moyenne dans le pipeline ; avec 3
et la publication anticipée : 0,01 ms). L'homographie, elle, reste recalculée à chaque image à
partir des marqueurs suivis (coût négligeable ; elle suit la dérive) : D6 parle d'homographie
« figée », ce lot ne la fige pas : rien à gagner, et elle suit ainsi la dérive.

Effet de N (SIMULATION, un fil, suivi actif ; dérive de `fast-synth` par sauts d'une seconde ;
pièce `recalage_amorti.csv`) :

| Dérive | N | Recalage, ms par image | Erreurs dures, cellules de référence | Itérations LDPC moyennes | Blocs perdus |
|---|---|---|---|---|---|
| 0,5 px/s | 1 | 19,3 | 5,245 % | 3,551 | 0 / 3 540 |
| 0,5 px/s | 2 | 18,7 | 5,246 % | 3,550 | 0 |
| 0,5 px/s | 4 | 9,5 | 5,274 % | 3,540 | 0 |
| 0,5 px/s | 8 | 4,9 | 5,287 % | 3,538 | 0 |
| 10 px/s | 1 / 2 / 4 / 8 | 19,6 / 18,5 / 9,3 / 4,8 | 5,256 / 5,257 / 5,291 / 5,323 % | 3,549 / 3,548 / 3,551 / 3,556 | 0 |
| 40 px/s | 1 / 2 / 4 / 8 | 19,9 / 21,7 / 11,6 / 4,9 | 5,259 / 5,258 / 5,297 / 5,318 % | 3,549 / 3,548 / 3,548 / 3,567 | 0 |

(N = 2 ne gagne presque rien : une image sur deux seulement est démodulée en entier.) **Proposition
prudente : N = 4 par défaut du temps réel** (`DEFAULT_REGISTER_EVERY`) : recalage ÷ 2, erreurs dures
+ 0,03 à 0,04 point, itérations inchangées, 0 bloc perdu ; N = 1 reste possible (réglage) ; N = 8
gagne encore 4,6 ms par image pour + 0,01 à 0,03 point d'erreurs dures de plus. Sur de vraies
images, l'effet de N sur le champ de décalages est **non établi** : A-r1 est une trame du labo
(pilotes et format différents), seul le mouvement des marqueurs y a été mesuré (§2 : 2,1 px médian,
20 px max d'une image à l'autre, bien plus agité que la dérive synthétique) ; à mesurer sur les
rafales FF1 de la séance B.

## 4. Pipeline temps réel (`crates/fast/src/ff1/realtime.rs`)

```text
submit() ──► [entrée : 3 images] ──► front × F ──► [étalonnage : 4 états] ──► étalonnage × 1
                                                    ──► [LDPC : 4 états] ──► LDPC × L ──► remise en ordre ──► événements
```

- **Front × F** (2 par défaut) : chaque fil prend la plus ancienne image et la traite de bout en
  bout. `Ff1Front` est découpé sans changer un résultat en analyse (`analyze_head` /
  `analyze_tail` : suivi, bandeaux, règles, attribution des rangées, plan du recalage),
  démodulation (`Ff1FramePlan::demodulate`, sur n'importe quel fil) et finalisation
  (`Ff1Front::finalize`). L'analyse passe dans l'ordre des images (variable de condition) ; seule
  une image SANS bandeau attend la finalisation de la précédente ; la finalisation et l'assemblage
  (`Ff1Assembly`, extrait de `Ff1Receiver` sans changement) se font dans l'ordre par un tampon de
  remise en ordre : le fil qui dépose l'image attendue finalise toutes les images consécutives
  prêtes (la première version faisait attendre le fil le plus rapide : 25 ms d'attente moyenne par
  image).
- **Étalonnage × 1** (`Ff1DecodeStage`) : combinaison, étalonnage aveugle (fenêtre glissante),
  π⁻¹, graines ; **LDPC × L** (2) : un état entier par fil (`PreparedState::finish_with`, mémoire de
  lots gardée, `LdpcWorker`).
- **Aucun fork-join par image** : inventaire de `rayon` à `HEAD`, soit `read_rulers` (rangées),
  `register` (tuiles), échantillonnage (rangées), égalisation (rangées), `decode_blocks` (lots
  LDPC) ; l'émetteur (`render.rs`) n'est pas concerné. Ces sites passent par `vq_fast::par`, qui
  calcule en séquentiel sur le fil appelant dans un `serial_scope` (tous les fils du pipeline) et
  garde `rayon` ailleurs (outils hors ligne inchangés). Les deux modes rendent les mêmes valeurs
  (éléments indépendants, ordre de collecte conservé). Les attentes sont toutes des variables de
  condition ; `finish()` (ou la destruction) arrête l'entrée, vide les files, clôt les états
  ouverts comme `Ff1Receiver::flush` et rejoint tous les fils (tests `pipeline_stops_cleanly`,
  destruction sans arrêt explicite).
- **Entrée** `submit(FramePlane { luma, width, height, row_stride, index, ts, dropped_before })` :
  copie dans un tampon recyclé (pool de `file + F` tampons, aucune allocation en régime établi),
  ne bloque JAMAIS sur le traitement ; image refusée et comptée si la file est pleine.
  `row_stride` (Camera2) est respecté (test `row_stride_is_honoured`).
- **Sortie** : `RealtimeEvent::Frame` (bilan d'image, ordre des images), `State` (état décodé et
  retards) et `Abandoned`, dans l'ORDRE de clôture, celui de `Ff1Receiver` ; `Ff1Ingest` (`vq-rx`)
  reste chez le consommateur (`take_events()` pour un fil d'ingestion).
- **Dégradation graduée, dans l'ordre de D6, une cause par compteur** : (1) file d'entrée pleine →
  image refusée (`refused_queue_full`) ; (2) ≥ 2 images en attente → une observation dont toutes les
  rangées propres sont déjà couvertes par une image précédente du même état n'est pas démodulée
  (`observations_skipped_covered`) ; (3) ≥ 2 états en attente du LDPC → itérations plafonnées à 20
  (`ldpc_capped_states`) : **le décodeur n'a pas de seconde passe** (D3 la mentionne « si retenue » :
  non réalisée), rien à supprimer ; (4) file d'étalonnage ou LDPC pleine → l'état en attente le plus
  ancien est abandonné en entier (`abandoned_before_calibration`, `abandoned_before_ldpc`). Les
  abandons par changement d'époque (existants) sont comptés à part (`abandoned_epoch`).
- **Équivalence** (TEST) : sans surcharge, mêmes états, mêmes blocs, mêmes itérations que
  `Ff1Receiver` aux mêmes réglages : petit format (1280 × 800, M = 8, 28 images, caméra dégradée à
  obturateur déroulant) pour (F, L) = (1, 1), (2, 2), (3, 2), (4, 3), (2, 1), deux répétitions
  chacun (`pipeline_matches_the_offline_receiver_whatever_the_threads`) ; pleine résolution (c3) :
  `etats.csv` (17 colonnes : compteur, blocs, itérations, accord des références…) identique pour
  (F, L) = (2, 2) deux fois, (3, 1), (1, 2) au réglage temps réel, et identique au `fast-decode` de
  `HEAD` aux réglages hors ligne (empreinte `8d2da9ac`). Test CLI
  `realtime_replay_matches_the_offline_decoder`.
- **Copie de l'image** : 8,3 Mo (3840 × 2160) copiés par l'appelant en 2,7 à 3,5 ms (p50 ; max 7,2
  à 9,2 ms) sur ce PC. Côté Android (NOT RUN) : ne pas copier ; garder l'`Image` de l'`ImageReader`
  (plan Y en `ByteBuffer` direct, `rowStride`) jusqu'à la fin de son front et la rendre ensuite
  (`MAX_IMAGES` = 6, D6) ; ou un pool de `ByteBuffer` directs recyclés. L'interface actuelle copie
  toujours ; une variante qui emprunte le plan et signale sa libération est à ajouter avec la
  `FastSession` de `vq-ffi` (lot L8).

## 5. Coûts restants signalés par le lot L6

Tous ces changements gardent les sorties au bit près : `fast-decode` hors ligne rend le même
`etats.csv` et le même `images.csv` (hors durées) que le binaire de `HEAD` sur c3 et c1, à chaque
répétition ; tests dorés et vecteurs inchangés.

| Poste | Correction | Effet (dos à dos, médiane de 3) |
|---|---|---|
| Égalisation | coefficients locaux par tables colonne / rangée, décision binaire sans tampon de 256 cases remis à zéro par cellule, pilotes sautés sans division | 28,1 → 5,8 ms par image (code 3) |
| Échantillonnage | interpolation du champ par tables, projection en trois passes par rangée (sans branche, vectorisable) | 26,0 → 13,5 ms par image |
| Étalonnage | zones par tables (deux divisions 64 bits par cellule évitées), positions des cellules gardées par le décodeur | 18,7 → 10,0 ms par état |
| Combinaison des observations | moyenne cellule par cellule sans tableau f64 de 8,8 Mo | étage complet (combinaison + étalonnage + π⁻¹) 29,6–35,0 → 18,7–19,8 ms par état |
| Préparation des tampons LDPC | mémoire de lots gardée par fil (`LdpcWorker`) au lieu d'une par lot `rayon` | 21,7 → 20,5 ms par état (code 3, − 5 %) ; 16,5 → 15,4 (code 1) |

## 6. Rejeu cadencé (`vorqalux fast-decode --realtime`)

`fast-decode --realtime [--front-threads 2] [--ldpc-threads 2] [--speed X] [--register-every N]
[--no-tracking] [--input-queue 3] [--calib-queue 4] [--ldpc-queue 4] [--no-degrade]
[--capped-iterations 20]` : images soumises au rythme de leurs horodatages capteur divisés par X,
sans jamais attendre le pipeline ; un fil consommateur fait l'ingestion `vq-rx`. Rapport
(`summary.json`, `etats.csv`, `images.csv`) : images refusées, états abandonnés par cause, retards
par étage (p50, p95, max), occupation des files et des fils, débit utile de fichier (horloge
capteur), SHA-256 relu. Le mode hors ligne est inchangé (fonction `fastdecode::run` intacte ; les
nouvelles options n'agissent qu'avec `--realtime`).

Résultats (SIMULATION + TEST ; 2 + 1 + 2 fils, suivi, N = 4, dégradation active ; 3 essais par
point ; pièce `rejeu_cadence.csv`) :

| Jeu | X | Images refusées | États abandonnés | SHA-256 | Occupation (équivalent fils) |
|---|---|---|---|---|---|
| c3 (code 3, tenue 8) | 1 | 1 / 0 / 0 (au démarrage) | **0 / 0 / 0** | identique 3 / 3 | 2,07 à 2,20 |
| c3 | 1,25 | 0 / 0 / 0 | 0 | 3 / 3 | 2,42 à 2,47 |
| c3 | 1,5 | 4 / 1 / 5 | **0 / 0 / 0** | 3 / 3 | 2,90 à 2,99 |
| c3 | 1,75 | 23 / 19 / 19 | 0 / 3 / 6 | 3 / 3 | 3,45 à 3,90 |
| c3 | 2 | 30 à 34 | 4 à 10 | 2 / 3 | 3,57 à 4,04 |
| c1 (code 1, tenue 8) | 1 | 0 / 1 / 1 | 0 | 3 / 3 | 2,02 à 2,08 |
| c1 | 1,5 | 2 / 10 / 2 | 0 | 3 / 3 | 2,88 à 3,16 |
| c1 | 1,75 | 14 / 17 / 14 | **0 / 0 / 0** | 3 / 3 | 3,51 à 3,71 |
| c1 | 2 | 29 à 33 | 2 à 9 | 3 / 3 | 3,56 à 3,97 |
| c3, tenue 6 (20 états/s) | 1 | 2 / 2 / 0 | 0 | 3 / 3 | 2,47 à 2,54 |
| c3, tenue 6 | 1,5 | 11 à 17 | **0** | 3 / 3 | 3,13 à 3,35 |
| c3, tenue 6 | 1,75 | 31 à 35 | 0 / 1 / 0 | 3 / 3 | 3,46 à 3,76 |
| c3, file d'entrée 5 | 1 et 1,25 | **0** (6 essais) | 0 | 6 / 6 | 2,07 à 2,59 |
| c3, N = 8 | 1,5 / 1,75 / 2 | 0–1 / 4–11 / 23 | 0 / 0–1 / 1–6 | | |
| c3, 3 fils de front | 1,5 / 2 / 2,5 | 0–1 / 10–16 / 31–41 | 0 / 0–2 / 0–3 | | |

À X = 1 (c3, trois essais) : front p50 39,8 à 40,9 ms par image (p95 121 à 132, max 161 à 183, la
première image amorce) ; étalonnage p50 21 à 23 ms par état (p95 36 à 38) ; LDPC p50 22,7 à 24,1 ms
(p95 30,6 à 32,0) ; retard « soumission de l'image qui clôt l'état → état rendu » p50 94 à 103 ms, p95
172 à 219 ms, max 204 à 337 ms ; ingestion p95 4,6 à 13,1 ms ; files max : entrée 3 / 3, étalonnage
2 / 4, LDPC 1 / 4 ; occupation par fil : front 0,69 à 0,75 chacun, étalonnage 0,34 à 0,36, LDPC 0,15
à 0,21 chacun ; débit utile 1 187,8 Kio/s (1 156,6 avec l'image refusée). Les durées par étage
dans le pipeline sont ≈ 1,3 à 2 fois celles du banc sur un fil (cœurs E, fréquence tous cœurs,
contention mémoire, autre agent : non départagé).

**Marge** (plus grand X sans aucun état abandonné sur les trois essais, 2 + 1 + 2 fils) : **1,5**
au code 3 (tenue 8 et tenue 6), **1,75** au code 1 ; sans aucune image refusée : 1,25 sur 3 essais,
mais ce n'est pas une garantie : un 4ᵉ essai à X = 1 avec le binaire définitif (corrections de
clippy, aucun changement de calcul ; charge 15 %) a refusé 2 images en cours de rejeu (images 99 et
109), sans abandonner d'état, SHA-256 identique. **Critère « X = 1 sans abandon, SHA-256
identique, 2 + 1 + 2 fils » : atteint** (4 essais sur 4 pour les états ; des images isolées peuvent
être refusées sous la charge du moment). **Marge ≥ 3 : non
atteinte (1,5).** **Étage limitant : le front** (à ×1,5, ses deux fils sont occupés à 0,87–0,94,
l'étalonnage à 0,45, le LDPC à 0,28–0,42). Au-delà, une cascade : images refusées → états vus par
une seule image de transition → blocs non convergents à 50 itérations → LDPC p95 ≈ 250 ms → file
LDPC pleine → plafonnement (règle 3) puis abandons (règle 4) ; le plafond de 20 itérations,
déclenché à 2 états en attente, ne suffit pas à l'éviter. La règle (2) ne joue presque pas
(1 observation par essai) : sous surcharge, les images sont refusées à l'entrée avant toute
analyse, donc avant qu'on sache si leurs rangées sont couvertes.

Pour le téléphone (CALCUL, hypothèse non mesurée) : à ×1,5 de marge sur des cœurs P de PC, des
cœurs A720 plusieurs fois plus lents ne tiendraient PAS 30 images/s avec 2 fils de front ; il faudra
soit plus de fils de front, soit moins de travail par image (N plus grand, moins de références de
recalage, échantillonnage moins coûteux), soit démoduler une image sur deux quand l'état est déjà
couvert. **NOT RUN : à établir par le banc sur l'appareil.**

## 7. Validation

- `cargo fmt -p vq-fast -p vq-softfec -p vq-sched -p vq-rx -p vorqalux -p vorqalux-tx -- --check` :
  propre. `git diff --stat` = `git diff --stat --ignore-cr-at-eol` (fins de ligne conservées ;
  nouveaux fichiers en LF).
- `cargo clippy --workspace --all-targets --offline -- -D warnings` : propre.
- `cargo test --workspace --offline --no-fail-fast` : **687 réussis, 0 échec, 17 ignorés** (référence
  677 / 0 / 17 ; + 10 tests : 8 dans `crates/fast/tests/ff1_realtime.rs`, 1 dans
  `crates/fast/src/par.rs`, 1 dans `apps/cli/tests/ff1_decode.rs`) ; 17 min 25 s, machine chargée.
- `crates/fast/labreplay` : `cargo build --release --offline` (cible `.target/ff1-labreplay`)
  compile ; `Cargo.lock` non suivi supprimé.
- `research/tools/ff1_croise.sh` (petit format, binaires définitifs) : **PASS** (SHA-256 identique, 70 états
  sur 70, recoupement concordant). `fast-decode` hors ligne sur c3 (pool `rayon` de 32 fils) :
  `etats.csv` identique à `HEAD` (empreinte `8d2da9ac`).
- Confidentialité : aucune adresse, aucun compte, aucun chemin de clé ni de profil utilisateur, aucun numéro
  de série dans les fichiers ajoutés ; aucune image ; pièces < 20 Kio.
- Temporaires (`work/ff1/L8a/coeur/`) : captures pleine résolution supprimées à la fin.

## 8. Limites

- **PC seulement ; téléphone NOT RUN** (coûts par classe de cœur, chaleur, affinités : rien de
  mesuré). Les fils ne sont pas épinglés sous Windows ; le PC mélange cœurs P et E ; sa vitesse a
  varié de ≈ 35 % dans l'heure sans cause établie.
- Jeux synthétiques (caméra non calibrée, dérive par sauts d'une seconde, 120 images ≈ 4 s, un seul
  fichier par code) ; les seules images réelles (A-r1) ne portent pas de trame FF1 : le suivi y est
  validé, pas le décodage.
- Égalité exacte des marqueurs suivis : établie sur les images mesurées ; elle repose sur la
  construction des fenêtres (contexte ≥ `r + 2` blocs) et cesse si un marqueur touche le bord d'une
  fenêtre (il est alors repris par le repli dès qu'il sort de la marge de dérive). Verrouillage à
  trois marqueurs : le quatrième n'est retrouvé qu'au contrôle périodique.
- L'équivalence pipeline / hors ligne vaut SANS surcharge ; dès qu'une règle de dégradation joue,
  les résultats dépendent du minutage (c'est voulu, chaque cause est comptée).
- Recalage amorti : effet sur de vraies images non établi ; règle d'ancre (moitié des rangées,
  retard 3) choisie sur la caméra synthétique.
- Le rejeu cadencé tient la cadence (retard de soumission p95 < 1 ms) mais la lecture des images
  depuis le disque partage la machine avec le pipeline.

## 9. Paramètres laissés au banc sur l'appareil

| Paramètre | Valeur proposée (PC) | Où |
|---|---|---|
| N du recalage amorti | ~~4~~ **2** après le rejeu de F-r3 (N = 4 y perd 0,805 % des blocs, §12.4) ; 1 possible ; 8 perd aussi | `FrontOptions::register_every`, `--register-every` |
| Fils de front / étalonnage / LDPC | 2 / 1 / 2 ; le front est l'étage limitant ; 3 fils de front : marge 1,25 au lieu de 1,0 sur F-r3 (§12.4) | `RealtimeConfig`, `--front-threads`, `--ldpc-threads` |
| Affinités par classe de cœur | non réglées (Windows) ; à épingler sur l'appareil (front et étalonnage sur A720, LDPC sur A720 ou A520 ?) | NOT RUN |
| Plafond d'itérations (règle 3) et son déclenchement | 20 itérations à 2 états en attente : insuffisant sous forte surcharge | `ldpc_capped_iterations`, `ldpc_cap_backlog` |
| Taille des files | entrée 3 (D6) : 5 absorbe le démarrage ; étalonnage 4 ; LDPC 4 | `input_queue`, `calib_queue`, `ldpc_queue` |
| Seuil de la règle (2) | 2 images en attente | `skip_covered_backlog` |
| Suivi : marge de dérive, contrôle | 48 px ; contrôle toutes les 30 images | `TrackingOptions` |

## 10. Texte proposé pour l'ADR 0012, section « Précisions du lot L8a » (non inséré)

(Version d'avant la relecture : les lignes « D6 : homographie figée… », « D6 : dégradation (1) à (4) » et « Temps réel, PC » sont REMPLACÉES par le §12.7.)

> ## Précisions du lot L8a (2026-12-04)
>
> Ajout du lot L8a (cœur temps réel du récepteur, sur PC) ; les décisions ci-dessus ne sont pas
> réécrites. Preuves : `research/reports/FF1_L8a_temps_reel.md` et `research/reports/data/ff1_L8a/`.
> Rien n'a tourné sur le téléphone (NOT RUN) ; jeux synthétiques (SIMULATION) sauf la détection des
> marqueurs sur A-r1 (REJEU, trame du labo).
>
> | Point de l'ADR | Précision ou contradiction | Preuve |
> |---|---|---|
> | Budget : « 2 à 4 ms avec suivi par région » (marqueurs) | Réalisé (`ff1::track`) : 1,40 ms médian par image suivie sur 932 images réelles A-r1 (21,1 ms en détection complète), coins identiques au bit près, repli sur détection complète (perte, incohérence, contrôle toutes les 30 images, image noire) ; verrouillage à 3 marqueurs | rapport §2 (REJEU, TEST) |
> | D6 : « homographie figée et champ de décalages recalculé une image sur N » | Champ recalculé sur des images ancres (une image démodulée sur N couvrant au moins la moitié des rangées, réutilisé avec un retard fixe de 3 images) ; l'homographie n'est PAS figée : recalculée à chaque image sur les marqueurs suivis (coût négligeable). N = 4 proposé : recalage ÷ 2, erreurs dures + 0,03 à 0,04 point, 0 bloc perdu jusqu'à 40 px/s de dérive synthétique ; effet sur vraies images non établi | rapport §3 (SIMULATION) |
> | D6 : fils à grain grossier, sans fork-join par image | Réalisé (`ff1::realtime`) : front × 2 (images en alternance, analyse et assemblage dans l'ordre), étalonnage × 1, LDPC × 2, files bornées ; `rayon` confiné hors du temps réel (`vq_fast::par`) ; sans surcharge, mêmes états et mêmes blocs que `Ff1Receiver` quel que soit le nombre de fils | rapport §4 (TEST) |
> | D6 : dégradation (1) à (4) | Réalisée et comptée par cause ; pas de seconde passe LDPC à supprimer (non réalisée) ; sous surcharge, (2) ne joue presque pas (images refusées avant analyse) et (3) n'empêche pas la cascade images refusées → états mal vus → LDPC lent → abandons | rapport §4, §6 |
> | L6 : coût de l'étalonnage + π⁻¹ et des lots LDPC | Corrigés sans changer un bit : étage d'étalonnage 29,6–35,0 → 18,7–19,8 ms par état ; égalisation ÷ 4,8 ; échantillonnage ÷ 1,9 ; LDPC à mémoire gardée − 5 % | rapport §5 (TEST) |
> | Temps réel, PC, 2 + 1 + 2 fils | X = 1 : 0 état abandonné, SHA-256 identique (3 essais sur 3, codes 1 et 3, tenue 8 et 6) ; marge 1,5 (code 3) à 1,75 (code 1) ; **marge ≥ 3 non atteinte** ; étage limitant : le front. Téléphone : NOT RUN | rapport §6 (SIMULATION + TEST) |
> | PARAMÈTRES de D6 | Valeurs PC proposées (N = 4, 2 + 1 + 2 fils, files 3 / 4 / 4, plafond 20) ; affinités et classes de cœur à fixer par le banc sur l'appareil | rapport §9 |

## 11. Interface ajoutée à `vq-fast` (ajouts seulement)

- `FrontOptions::{tracking, register_every}` (défauts : suivi coupé, N = 1 = comportement de
  `HEAD`) ; `ff1::{TrackingOptions, MarkerTracker, LocateMode, TrackingStats}` ;
  `Ff1FrameOutput::{locate_mode, seq, offsets_from, register_anchor, geometry, session}`.
- `Ff1Front::{analyze_head, analyze_tail, finalize, tracking_stats, options}`,
  `Ff1Analysis`, `Ff1FramePlan`, `Ff1Demodulated`, `REGISTER_LAG`, `ANCHOR_MIN_ROWS`.
- `ff1::{Ff1Assembly, AssemblyStep, DecodeJob, Ff1DecodeStage}`, `Ff1Receiver::{front, config}`.
- `Ff1StateDecoder::prepare`, `PreparedState::{finish, finish_with}`, `LdpcWorker`,
  `decode_blocks_serial` ; `PilotCalibrator::calibrate_with_known_at` ;
  `front::{demodulate_binary_with, observation_offsets}` ; `Equalizer::{soft_row, column_table}`.
- `ff1::realtime::{Ff1Realtime, RealtimeConfig, FramePlane, Submit, RealtimeEvent, FrameEvent,
  StateEvent, AbandonEvent, AbandonCause, RealtimeStats, Latency, QueueStats, ThreadBusy,
  DEFAULT_REGISTER_EVERY, MAX_THREADS}` ; `vq_fast::par::{serial_scope, is_serial}`.
- Banc `cargo run --release -p vq-fast --example ff1_rt -- stages|markers --capture DIR …`.

## 12. Corrections après relecture adverse (2026-12-04, après-midi)

Deux relecteurs ont tout refait (rapport de la relecture : constats R1-1 à R1-7 pour le cœur
temps réel, R2-1 à R2-12 pour le banc, ce dernier traité dans `FF1_L8a_banc_appareil.md` §11).
Cette section PRIME sur les §0 à §11. Mesures : CE PC, session déverrouillée vérifiée avant chaque
essai (`LogonUI.exe` absent), machine chargée par d'autres agents sauf mention ; charge relevée
avant chaque essai dans `rejeu_reel.csv` n'est pas publiée par essai (relevé `wmic` instable) :
plage 0 à 71 %. Les essais `fr3x1_old_a`, `fr3x1_new_a`, `fr3x1_new_b` ont tourné PENDANT la
suite de tests du workspace (machine très chargée) et ne servent pas de référence.

### 12.1 Jeux réels utilisés (REJEU, lecture seule)

| Jeu | Contenu | Hors ligne (`fast-decode`, séance B) |
|---|---|---|
| F-r1 (`seanceB-20261204/F-r1`) | code 1, tenue 8 (15 états/s), 932 images, cadrage 0,946 | 466 états, 30 756 / 30 756 blocs, PASS |
| F-r3 (`seanceB-20261204/F-r3`) | code 3 (réglage T), **tenue 6** (20 états/s), 932 images | 621 états, 36 639 / 36 639 blocs, PASS |

Le brut de F-r1 a été supprimé du PC pendant la séance (copié sur la machine de calcul) : les
essais F-r1 de cette section datent d'avant (binaire « v1 » : règle (1) et compteurs corrigés,
N = 4) et n'ont pas pu être répétés. Aucune rafale réelle en tenue 8 au code 3 n'est disponible
sur ce PC (F-r2 supprimée de même) : la marge en tenue 8 au code 3 est **non établie** sur images
réelles.

### 12.2 Sort de chaque constat du cœur temps réel

| Constat | Vérification | Correction | Preuve |
|---|---|---|---|
| R1-1 (bloquant) : un état dont toutes les images sont refusées n'est jamais clos ni compté ; « 0 état abandonné », « 0,000 % perdus » et la marge l'ignoraient | **fondé** : dans le code, aucun compteur ne voit un tel état ; les pièces `rejeu_cadence.csv` montrent 73 à 79 états clos sur 80 avec 0 abandon | `RealtimeStats::states_never_seen` : trous de compteur entre états clos d'une même époque (un trou comblé plus tard est décompté) ; `states_lost()` = abandons (4) + jamais vus ; `fast-decode --realtime` publie `states_never_seen`, `states_lost`, `realtime_held` (« TEMPS RÉEL TENU / NON TENU »), `block_loss` = pertes états perdus compris (`block_loss_decoded_states` garde l'ancien sens) et l'écrit dans le motif du verdict | tests `never_seen_states_are_the_counter_holes_of_an_epoch`, `a_state_whose_frames_are_all_lost_is_counted_never_seen` ; §12.3 |
| R1-2 (important) : marge non transposable aux images réelles | **fondé** : sur F-r3 (code 3, tenue 6), ×1,25 n'est tenu par aucune version (ancienne : 27 et 2 états perdus ; corrigée : 9 à 18) ; front p50 36 à 48 ms par image contre 38 ms en synthétique au même moment | marge redéfinie (aucun état perdu ET aucun bloc perdu de plus que hors ligne) et remesurée sur images réelles : **1,0** ; pistes mesurées (§12.4) : 3 fils de front → 1,25 ; N = 8 n'aide pas | `rejeu_reel.csv` |
| R1-3 (important) : la règle (1) refuse à l'aveugle l'image la plus récente, avant toute règle (2) | **fondé** | file pleine → `choose_victim` : retirer la plus ancienne image en file dont l'image précédente et l'image suivante sont gardées (rangées prédites couvertes : en tenue 8 chaque rangée d'un état est vue par deux images consécutives) ; sinon refuser l'arrivante ; deux images consécutives ne sont perdues que faute d'autre choix (`lost_consecutive`) ; compteurs `evicted_predicted_covered`, `refused_queue_full`, `lost_consecutive` | test de surcharge `overload_below_twice_the_front_capacity_loses_no_state` (rafales de 4 images, débit moyen ≤ 2 × capacité du front) : **5 sur 5** avec la nouvelle règle ; avec l'ancienne (même test, règle forcée par une variable d'essai retirée ensuite) **3 échecs sur 3**, 7 pertes consécutives chacun ; F-r1 ×1 : 0 état perdu (2 / 2) au lieu de 6 à 10 (relecteur, ancienne règle, charge comparable) |
| R1-4 (important) : test CLI instable (PASS exigé à ×4 en debug) | **fondé** (le relecteur : 2 échecs sur 3) | le test n'exige plus que des invariants indépendants du minutage (soumises = lues ; acceptées + refusées = soumises ; traitées + retirées = acceptées ; clos = décodés + abandonnés + non décodables ; perdus = abandons + jamais vus ; 5 fils ; aucun fil en panique ; SHA-256 juste SI le fichier est relu) | suite du workspace 2 fois (§12.6) |
| R1-5 (mineur) : bilans d'images envoyés hors du verrou du front, ordre non garanti | **fondé** (lecture du code ; non observé) | envoi sous le verrou du front (canal non borné, aucune attente) | `run_pipeline` des tests exige maintenant les bilans dans l'ordre des images (5 combinaisons de fils × 2) ; consommateur du banc : `frame_events_out_of_order` |
| R1-6 (mineur) : attente sans fin du champ d'une ancre si son fil panique | **fondé** | `FieldRegistry::close` (attentes réveillées, champ absent) ; `Shared::fail` le ferme sans prendre le verrou du front (registre gardé à part, `Ff1Front::field_registry`) | revue de code ; aucune panique provoquée en test |
| R1-7 (mineur) : rapport périmé (F-r1 existe), N = 4 choisi sur dérive synthétique | **fondé** | en-tête et §12 ; N remesuré sur images réelles : **N = 4 perd des blocs sur F-r3**, défaut ramené à N = 2 (§12.4) | `rejeu_reel.csv`, `un_fil_reel.csv` |

Trouvé en plus, par le rejeu en boucle du banc (`vq_fast_bench realtime`) : la règle (2) gardait la
couverture d'un état par son compteur seul ; quand le compteur repasse par les mêmes valeurs
(nouvelle époque, émetteur relancé, rejeu en boucle), toutes les observations du nouvel état
étaient sautées et l'état n'était jamais clos (7 à 33 états jamais vus sur 10 s de rejeu en boucle
à ×1,15–×1,3). Corrigé : seule une couverture récente (≤ 4 rangs d'analyse) compte (test
`coverage_only_counts_recent_frames`) ; après correction, 0 état jamais vu à ×1, ×1,15 et ×1,3.
Sans effet sur les rejeux non bouclés ci-dessous (compteurs croissants).

### 12.3 Rejeu cadencé des rafales réelles (REJEU + TEST, 2 + 1 + 2 fils, suivi actif)

« Perdus » = abandonnés (4) + jamais vus (compteur du binaire corrigé ; pour l'ancien binaire,
CALCULÉ : états attendus − clos + abandonnés). Pièce `rejeu_reel.csv` (un essai par ligne).

| Jeu | X | Binaire, N | Essais | Images retirées / refusées | États perdus | Blocs décodés | Front p50 (ms) |
|---|---|---|---|---|---|---|---|
| F-r1 (tenue 8, code 1) | 1 | v1, N = 4 | 2 | 139 et 170 / 0 | **0, 0** | 30 756 / 30 756 (2 / 2) | 69 – 70 |
| F-r1 | 1,25 | v1, N = 4 | 1 | 362 / 8 (2 pertes consécutives) | 1 | 30 689 / 30 690 | 78 |
| F-r1 | 1,5 / 2 | v1, N = 4 | 1 + 1 | 315 / 137 ; 129 / 458 | 14 ; 120 | - | 76 ; 79 |
| F-r3 (tenue 6, code 3) | 1 | ancien (lot A), N = 4 | 4 | 0 | 0 | **36 344 / 36 639** | 32 – 47 |
| F-r3 | 1 | corrigé, N = 4 | 3 | 0 | 0 | **36 344 / 36 639** | 32 – 39 |
| F-r3 | 1 | **final, N = 2** | 3 | 0 / 0 | **0, 0, 0** | **36 639 / 36 639** (3 / 3), SHA-256 identique | 36 – 38 |
| F-r3 | 1 | corrigé, N = 1 | 2 | 156 – 176 / 0 | 16 ; 27 | - | 84 |
| F-r3 | 1,25 | ancien, N = 4 | 2 | - / 47 ; 3 | 27 ; 2 | - | 36 – 47 |
| F-r3 | 1,25 | corrigé, N = 4 | 2 | 26 ; 34 / 0 | 12 ; 18 | - | 45 – 46 |
| F-r3 | 1,25 | final / corrigé, N = 2 | 3 | 32 – 182 / 0 – 8 | 9 ; 33 ; 72 | - | 45 – 53 |
| F-r3 | 1,5 | ancien / corrigé, N = 4 | 2 + 2 | 99 – 144 refusées / 112 – 129 retirées | 38 – 63 / 40 – 55 | - | 39 – 45 |

À ×1 (F-r3, binaire final, 3 essais) : front p50 36 à 38 ms (p95 97 à 99), étalonnage p50 13 ms,
LDPC p50 18 ms, retard par état p50 72 ms (p95 125 ms), copie de l'image p50 0,7 ms, occupation :
fronts 0,64 à 0,70, étalonnage 0,28, LDPC 0,17 à 0,20 ; débit utile 1 745,4 Kio/s ; retard de
soumission p95 0,65 ms. À ×1 sur F-r1 (machine chargée : copie p50 4 ms), les deux fils de front
étaient occupés à 0,97 : 15 à 18 % des images ont été retirées, une sur deux au plus, sans perte
d'état : c'est la règle (1) corrigée qui tient ×1 ce jour-là ; avec l'ancienne règle, le relecteur
avait perdu 6 à 10 états dans les mêmes conditions de charge (essais non dos à dos : F-r1 a été
supprimée avant que la comparaison puisse être refaite).

**En tenue 6, aucune image n'est redondante** (1,5 image par état) : la prédiction « rangées
couvertes par les deux voisines » ne vaut plus, toute image perdue coûte des rangées, et la
nouvelle règle (1) ne fait ni mieux ni moins bien que l'ancienne (×1,25 et ×1,5 ci-dessus). Seule
la capacité du front compte.

**Marge** (plus grand X sans état perdu ET sans bloc perdu de plus que hors ligne, sur tous les
essais) : **1,0 sur F-r3** (×1 : 3 / 3 ; ×1,25 : 0 / 3) et **1,0 sur F-r1** (×1 : 2 / 2 ; ×1,25 :
1 état perdu, 1 essai). **Marge ≥ 3 : NON ATTEINTE** ; la marge 1,5 du §6 venait d'images
synthétiques moins coûteuses ET ne comptait pas les états jamais vus. Sans aucune image retirée
ni refusée : < 1 sur F-r1 (machine chargée), 1,0 sur F-r3.

### 12.4 Pistes pour le front (REJEU F-r3, mêmes conditions)

| Réglage | ×1 | ×1,25 | ×1,5 | Blocs |
|---|---|---|---|---|
| 2 fronts, N = 2 (défaut final) | tenu 5 / 5 | non tenu (3 / 3) | - | 36 639 / 36 639 à ×1 |
| 2 fronts, N = 4 (ancien défaut) | tenu 3 / 3 (hors essais sous la suite de tests) | non tenu (2 / 2) | non tenu | **36 344 / 36 639** (295 perdus) |
| 2 fronts, N = 8 | - | non tenu (3 et 9 perdus) | - | pertes |
| 2 fronts, N = 1 | non tenu (16 et 27 perdus) | - | - | - |
| **3 fronts, N = 2** | - | **tenu** (1 / 1) | non tenu (54 et 58) | 36 639 / 36 639 à ×1,25 |
| 3 fronts, N = 4 | - | tenu (2 / 2) | tenu (2 / 2) | **36 344 / 36 639** |

Lecture : N = 4 tient mieux la cadence mais perd 0,805 % des blocs sur cette rafale réelle au code
3 (les 295 mêmes blocs à chaque essai : effet déterministe du champ réutilisé) ; N = 2 ne perd rien
et tient ×1 ; N = 1 ne tient pas ×1 (recalage à chaque image). **Défaut ramené à N = 2**
(`DEFAULT_REGISTER_EVERY`). En tenue 8, N = 2 gagnait peu sur image synthétique (§3 : 18,7 contre
19,3 ms de recalage) : son coût en tenue 8 sur images réelles est **non établi** (aucune rafale
réelle en tenue 8 disponible après la séance). Un troisième fil de front apporte ≈ 25 % de marge
sur ce PC ; sur le téléphone (D6 : 2 fils de front), à mesurer (`vq_fast_bench realtime
--front-threads 3`, prévu dans `research/tools/ff1_bench_phone.sh run`).

### 12.5 Coûts par étage sur un fil, avant / après (TEST, PC, images RÉELLES)

`vq_fast_bench stages` sur l'extrait RÉEL de F-r3 (26 images, rangs 300 à 325, 17 états, 1 003
blocs ; code 3, tenue 6), un fil non épinglé (Windows), 2 répétitions par passage ; binaire de
HEAD e3ba121 (banc préparé avant ce lot) et binaire final, ALTERNÉS trois fois dos à dos
(session déverrouillée, charge relevée 0 à 26 %) ; médiane des trois passages (moyennes par image
ou par état), plage entre crochets dans `un_fil_reel.csv`.

| Étage (moyenne) | HEAD, détection complète | Final, détection complète (sortie identique) | Final, suivi + recalage N = 2 (temps réel) |
|---|---|---|---|
| marqueurs | 19,15 ms | 19,74 ms | **1,57 ms** |
| bandeaux | 0,07 | 0,07 | 0,08 |
| règles | 3,28 | 3,17 | 3,21 |
| recalage | 27,22 | 27,38 | **13,29** |
| échantillonnage | 25,53 | **12,25** | 12,23 |
| égalisation | 30,31 | **4,79** | 4,61 |
| **front par image** | **105,56** | **66,61** | **34,66** |
| `push_frame` (front + assemblage + décodage des états clos) | 128,44 | 84,36 | 52,38 |
| étalonnage, par état | 11,49 | **6,79** | 6,79 |
| π⁻¹ et débrouillage, par état | 0,64 | 0,94 | 1,02 |
| LDPC, par état (code 3) | 16,10 | 16,06 | 16,23 |
| cœurs de ce PC à 30 images/s et 15 états/s (CALCUL) | 3,76 | 2,46 | **1,50** |
| décodage | 1 003 / 1 003 | 1 003 / 1 003, empreinte des états = HEAD | 1 003 / 1 003, même `empreinte_decodage` |

π⁻¹ et débrouillage passent de 0,64 à 0,94 ms par état (+ 0,3 ms : les positions de cellules sont
désormais calculées une fois par décodeur, au prix d'un parcours de plus ; négligeable devant le
gain de l'étalonnage). Sur un fil, le front réel coûte 34,7 ms par image au réglage temps réel :
à 30 images/s, il faut 1,04 cœur de ce PC pour le front seul, d'où la marge 1,0 à deux fils
(occupés aussi par l'assemblage, l'attente d'ordre et la contention).

### 12.6 Validation après corrections

- `cargo fmt -p vq-fast -p vq-softfec -p vq-sched -p vq-rx -p vorqalux -p vorqalux-tx -- --check` :
  propre ; `cargo clippy --workspace --all-targets --offline -- -D warnings` : propre.
- `cargo test --workspace --offline --no-fail-fast` : **692 réussis, 0 échec, 17 ignorés**
  (référence 677 / 0 / 17 ; + 10 tests du lot A, + 5 de cette correction : 3 dans
  `ff1::realtime::tests`, 2 dans `tests/ff1_realtime.rs`) ; 841 s, machine chargée. Passée deux
  fois (la première avant la correction de la couverture : 691 / 0 / 17).
- `crates/fast/labreplay` compile (`.target/ff1-labreplay`) ; `Cargo.lock` non suivi supprimé.
- `research/tools/ff1_croise.sh` en petit format : voir le compte rendu de la correction (PASS exigé).
- Fins de ligne : tous les fichiers touchés sont en LF (vérifié octet par octet) ; `git diff --stat`
  = `git diff --stat --ignore-cr-at-eol`.
- Pièces ajoutées : `rejeu_reel.csv` (un essai de rejeu cadencé par ligne), `un_fil_reel.csv`.

### 12.7 Texte proposé pour l'ADR (remplace la ligne « Temps réel, PC » et la ligne « D6 : homographie figée » du §10)

> | D6 : champ de décalages recalculé une image sur N | Réalisé (ancres) ; N = 4 perd 0,805 % des blocs sur la rafale réelle F-r3 (code 3, tenue 6 ; 36 344 / 36 639), N = 1 et N = 2 aucun : **N = 2 par défaut** ; coût de N = 2 en tenue 8 sur images réelles non établi | rapport §12.4 (REJEU) |
> | D6 : dégradation (1) | File pleine : retirer d'abord l'image en file dont les deux voisines sont gardées (rangées prédites couvertes en tenue 8), jamais deux images consécutives tant qu'un autre choix existe ; en tenue 6 aucune image n'est redondante. États jamais vus (toutes leurs images perdues) comptés comme perdus | rapport §12.2 (TEST) |
> | Temps réel, PC, 2 + 1 + 2 fils | Rafales réelles (REJEU) : ×1 tenu (F-r3 code 3 tenue 6 : 0 état et 0 bloc perdus, 3 essais ; F-r1 code 1 tenue 8 : 0 état perdu, 2 essais) ; **marge 1,0** (×1,25 non tenu) ; 3 fils de front : 1,25 ; **marge ≥ 3 non atteinte** ; étage limitant : le front. Téléphone : NOT RUN | rapport §12.3 |

### 12.8 Interface ajoutée par la correction (ajouts seulement)

- `ff1::realtime::{Victim, choose_victim}` ; `RealtimeStats::{evicted_predicted_covered,
  lost_consecutive, states_never_seen, states_lost(), frames_dropped_queue_full()}` (le sens de
  `accepted` change : images entrées en file, y compris celles retirées ensuite) ;
  `RealtimeConfig::on_thread_start` (crochet appelé au démarrage de chaque fil : épinglage,
  priorité) ; `DEFAULT_REGISTER_EVERY` = 2.
- `FieldRegistry::close`, `Ff1Front::field_registry`.
- `fast-decode --realtime` : `summary.json` gagne `evicted_predicted_covered`, `lost_consecutive`,
  `states_never_seen`, `states_lost`, `realtime_held`, `blocks_per_state`,
  `block_loss_decoded_states` ; `block_loss` compte désormais les états perdus.

## 13. Contrôle de l'orchestrateur à l'intégration (2026-12-04, 16 h 34 à 16 h 38) : ×1 n'est PAS tenu de façon répétable

Rejeu refait par l'orchestrateur avec le binaire release de l'arbre intégré
(`vorqalux fast-decode --realtime --speed X` sur la rafale réelle F-r3, code 3, tenue 6, réglages
par défaut : 2 + 1 + 2 fils, N = 2), session déverrouillée, aucun autre lot en cours (charge
relevée ≈ 1,6 cœur sur 32 fils : navigateur, cache d'un outil git), sur secteur. Les deux
premiers essais suivent de quelques secondes neuf minutes de compilation et de tests à pleine
charge (échauffement possible, non mesuré). Statut : REJEU + TEST. Pièce : `rejeu_orchestrateur.csv`.

| Essai | X | Fils de front | Temps réel | États perdus (sur 621) | Images retirées / refusées | Blocs décodés | Front p50 / p95 (ms) | Fichier |
|---|---|---|---|---|---|---|---|---|
| x1_a | 1 | 2 | NON TENU | 5 | 29 / 0 | 36 167 / 36 344 | 49,0 / 121,0 | PASS, SHA-256 identique |
| x1_b | 1 | 2 | NON TENU | 78 | 144 / 0 | 29 854 / 32 037 | 52,0 / 167,5 | PASS |
| x1_c | 1 | 2 | NON TENU | 58 | 86 / 36 | 31 506 / 33 217 | 53,5 / 166,0 | PASS |
| x1_d | 1 | 2 | **TENU** | 0 | 0 / 0 | 36 639 / 36 639 | 44,5 / 106,0 | PASS |
| x1_e | 1 | 2 | **TENU** | 0 | 0 / 0 | 36 639 / 36 639 | 49,4 / 112,6 | PASS |
| x1_f3 | 1 | 3 | NON TENU | 1 | 3 / 0 | 36 462 / 36 580 | 50,3 / 122,0 | PASS |
| x125 | 1,25 | 2 | NON TENU | 107 | 255 / 18 | 25 783 / 30 326 | 57,0 / 167,6 | PASS |

Lecture : à ×1 et 2 fils de front, **2 essais tenus sur 5** ; le front y coûte 44 à 54 ms médian
par image (36 à 38 ms dans les essais « tenu 3 sur 3 » du §12.3, faits plus tôt dans la journée).
La « marge 1,0 » du §12 est donc une borne haute : sur ce PC, le pipeline est AU BORD de la
cadence, et il bascule d'un essai à l'autre. Cause de la dispersion non établie (fils non
épinglés sur un processeur à cœurs P et E, échauffement, fréquence : rien de mesuré). Dans les
sept essais le fichier est tout de même reconstruit avec un SHA-256 identique, parce que le
carrousel et RaptorQ rattrapent les états perdus : c'est un transfert plus lent (à ×1 : 1 298,0 à
1 745,4 Kio/s utiles affichés par l'outil), pas un échec ; mais ce n'est pas le critère de D6.

Conséquence : avant le banc sur l'appareil, le critère « temps réel tenu à ×1 » ne doit pas être
considéré comme acquis même sur PC ; le coût du front (recalage et échantillonnage) et l'épinglage
des fils sont les deux leviers à mesurer en premier.
