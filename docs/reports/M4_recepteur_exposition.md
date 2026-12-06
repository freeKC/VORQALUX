# M4 — Récepteur : pose plafonnée, compteurs par tuile, images de diagnostic

Date : 2026-12-02, 17 h 30 – 18 h 05 ; corrections après relecture le même jour (§8 : les
mesures sur téléphone des §1 et §3 ont été faites AVANT ces corrections). Nature des preuves :
tests Rust et JVM sur PC
(**simulation** vq-sim pour les images), banc JNI sur la JVM du PC, et **matériel réel** pour la
caméra (Samsung Galaxy S24+, SM-S926B, `adb -s S24PLUS-A`). Le téléphone était posé sur un
bureau, sans écran émetteur dans le champ : **aucune réception n'a été tentée** ; seuls le
comportement de la caméra, de l'application et des diagnostics ont été mesurés.

Point de départ (`M3_physique_essai2.md`) : l'auto-exposition est restée à 20,0 ms pendant tout
l'essai 2, alors que les états des voies de détail durent 50 ms et que la caméra prend une image
toutes les 33,3 ms ; 20 à 30 % de paquets perdus sur toutes les voies téléphone en main. Dans cet
essai (16 chunks), 93,8 % = 15/16 chunks : la longue attente finale venait surtout de la queue du
carrousel (cause 1 du rapport, côté émetteur, hors de ce lot) ; les compteurs ajoutés ici
permettent de distinguer, seconde par seconde, une attente sans symbole nouveau (ordonnancement)
d'une perte de paquets (tuiles en échec RS).

## 1. Pose plafonnée en mode Auto (et Stable, Turbo)

Fichiers : `apps/android/app/src/main/java/com/vorqalux/receiver/camera/ExposureCap.kt` (logique
pure, testée sur JVM), `Camera2Source.kt` (application), réglage dans `engine/AppSettings.kt`,
affichage dans `ui/SettingsScreens.kt` et `ui/CaptureScreen.kt`.

Méthode (DOSSIER §10.1 : manuel seulement après mesure, valeurs effectives des CaptureResult) :

1. **Mesure** : AE ON ; dès que `CONTROL_AE_STATE` vaut CONVERGED ou LOCKED après au moins
   10 résultats (au plus tard après 3 s, sur la dernière mesure), on lit `SENSOR_EXPOSURE_TIME` et
   `SENSOR_SENSITIVITY` du TotalCaptureResult (gain = pose × ISO). Plafond automatique (défaut) :
   la fréquence du secteur est déduite à cet instant (§8.3) et fixe le plafond.
2. **Bascule** : `CONTROL_AE_MODE_OFF`, pose = min(plafond, gain / ISO min), ISO = gain / pose
   (arrondi supérieur), bornés aux plages annoncées ; `SENSOR_FRAME_DURATION` = durée du mode
   (33,3 ms à 30 i/s). Même gain que l'AE, pose courte : les PGM réels de l'essai B donnent
   112,4 juste avant la bascule et 112,1 à 112,5 juste après (§8.1).
3. **Référence** : la luminance cible est la moyenne du plan Y (grille 64×36, `LumaMeter`) sur
   la première période de 500 ms suivant la bascule, après 500 ms d'attente (images encore en
   traitement), donc au gain de l'AE convergée. Les luminances de la phase de mesure ne servent
   plus (§8.1).
4. **Régulation** : toutes les 500 ms, luminance moyenne mesurée comparée à la cible ; hors d'une
   zone morte de ±10 %, gain corrigé (pas borné à ×2 / ÷2, gain borné à la plage réalisable),
   pose toujours ≤ plafond. Cible minimale 40/255 (voir §5, défaut trouvé sur le téléphone).
   Figée tant que l'écran émetteur est accroché et stable (même règle que le verrou AE de
   `LockPolicy` : accroché depuis 1 s, relâché après 3 s de perte ; §8.4).
5. **Contrôle** : chaque résultat de capture postérieur à la bascule (10 premiers exclus, latence
   du pipeline) dont la pose dépasse le plafond de plus de 2 % est compté et affiché.
6. **Dégradation** : sans `MANUAL_SENSOR`, sans `CONTROL_AE_MODE_OFF`, sans plages
   d'exposition/ISO, sans pose/ISO dans les résultats, ou si la requête manuelle est refusée
   (`IllegalArgumentException`), l'auto-exposition reste libre et l'état « indisponible » est
   affiché avec la raison.

Réglage « Plafond de pose » : désactivé, automatique selon le secteur (défaut : 1/100 s en
50 Hz, 1/120 s en 60 Hz), 1/60, 1/100, 1/120, 1/240 s. La valeur 1/120 s mémorisée par la
version précédente (ancien défaut) devient « automatique » au premier chargement ; une valeur
choisie avec la nouvelle version est conservée. Le mode Manuel existant est inchangé (il
n'utilise pas le plafond). Le verrou AE de `LockPolicy` n'est pas demandé quand la pose est
plafonnée (AE OFF) ; la régulation est figée à sa place (`LockPolicy.exposureHold`).

### Mesures réelles sur le S24+ (caméra 0, 1920×1080 à 30 i/s, mode Auto, plafond 1/120 s, code d'AVANT les corrections du §8)

Source : `adb logcat -s VQ VQ-Camera VQ-App` (ligne périodique toutes les 2 s), captures d'écran
de l'écran Diagnostics, trace JSONL rapatriée par `adb exec-out run-as … cat`.

| Grandeur | Essai A (17:59:18, objectif contre le bureau) | Essai B (18:02:35, après correction) |
|---|---|---|
| Mesure de l'AE au moment de la bascule | 30,006 ms × ISO 3200 | **19,99 ms × ISO 702** |
| Délai ouverture → bascule | 2,14 s | 2,27 s |
| Plan appliqué à la bascule | 8,333 ms / ISO 3200 | 8,333 ms / ISO 1684 |
| Pose réelle des résultats de capture ensuite | 8 333 000 ns, puis dérive (défaut §5) | 8 333 000 ns |
| Régulation | défaut : gain réduit jusqu'à 85 µs / ISO 25 | 2 réajustements → ISO 1232, luminance cible 94, mesurée 97 (**défaut** : cible prise sur la rampe de l'AE, image assombrie, §8.1) |
| Pose réelle > plafond | 0 sur 500 résultats | **0 sur 1976 résultats** |
| Cadence capteur (`fps_capteur_5s`) / caméra (résultats) | 30,0 / 30,0 i/s | 30,0 / 30,0 i/s |
| Cadence de traitement natif (`fps_traitement_5s`, régime établi) | 29,8 – 30,3 i/s | 29,9 – 30,2 i/s |
| Démodulation, moyenne 5 s / maximum | 8,3 – 15,9 ms / 32,8 ms | 13,5 – 19,2 ms / 34,5 ms |
| Images abandonnées (application / natif) | 0 / 0 | 0 / 0 |
| Images sans métadonnées associées | — | 6 sur 1992 |

La mesure de l'AE de l'essai B (19,99 ms) reproduit celle de l'essai physique 2 (20,0 ms) ; la
pose effectivement appliquée devient 8,333 ms sans perte de cadence (30,0 i/s). Les temps de
démodulation ont été mesurés **sans écran dans le champ** (détection de marqueurs seulement,
aucune image verrouillée) : ils ne représentent pas une image verrouillée (voir M3_ffi_arm.md).
Trace de l'essai B : 410 lignes ; couple (`exposure_ns`, `iso`) = (8 333 000, 1232) sur 390
lignes, (19 990 000, 712) sur 6 (avant bascule), (8 333 000, 1684) sur 6, null sur 8 (avant la
première image).

Effet sur le taux de paquets valides avec un émetteur : **NOT RUN** (aucun écran émetteur filmé).

## 2. Compteurs par voie et par tuile (crates/ffi)

* `Telemetry::record_tiles` (`crates/ffi/src/session/telemetry.rs`) cumule, pour chacune des
  18 tuiles et des 4 voies, sur les images verrouillées : `valid` (paquet CRC valide), `rs_fail`
  (voie active, SNR ≥ `min_decode_snr`, aucun paquet : RS + CRC tenté et en échec) et `low_snr`
  (voie active sous le seuil). vq-phy ne rend pas l'indicateur « tenté » par tuile (hors
  périmètre de ce lot) : la classification passe par le SNR ; pour H, V, D la somme des `rs_fail`
  sur les tuiles égale exactement l'échec de la voie (vérifié par test), pour B le repli par
  bandes de lignes tente aussi des tuiles classées `low_snr`.
* Instantané JSON : `tiles[18]`, `tiles_overflow`, `frame_dump`. Trace JSONL : ligne `tiles`
  chaque seconde (champ `tiles`), et `exposure_ns`, `iso`, `frame_duration_ns` sur **chaque**
  ligne (null avant la première image). L'événement `tiles` est une **extension** de ce projet :
  il ne figure pas dans la liste de BENCHMARK.md (`start, lock, progress, pause, resume,
  complete, fail`). Depuis §8.5, ses compteurs de progression (`packets_valid`,
  `unique_symbols`, `verified_bytes`, …) valent `null` ; une agrégation doit de toute façon
  filtrer sur `event` (les lignes `progress` par voie répètent aussi les compteurs globaux).
* Diagnostics Android : tableau par tuile « valides/échecs RS (sous le seuil) » et pose/ISO de la
  dernière image vue par le natif.

## 3. Enregistreur d'images caméra (opt-in, local)

* Natif : `crates/ffi/src/session/framedump.rs`. JNI `nativeStartFrameDump(handle, dir, everyN,
  maxFrames)` et `nativeStopFrameDump(handle)` (19 symboles JNI au lieu de 17). Le thread caméra
  copie le plan Y sans le remplissage de ligne dans un tampon d'une réserve bornée (4 tampons au
  plus pour tout l'enregistrement) et le dépose par `try_send` dans une file de 3 images vers le
  thread `vq-frame-dump` ; file pleine : image sautée et comptée (`dropped_full`). Plafonds
  stricts : `maxFrames` (1..10000) et `maxBytes` (budget fixé par l'application, ramené à 1 Gio
  au plus, 0 ou négatif refusé ; §8.2), octets réservés avant envoi (PGM + 1024 octets de ligne
  JSONL). Signature JNI depuis §8.2 : `nativeStartFrameDump(handle, dir, everyN, maxFrames,
  maxBytes)`. Erreur d'écriture : rapportée dans `frame_dump.error`, réception intacte. Arrêt
  aussi à la destruction du handle.
* Format : `frame_NNNNNN.pgm` (P5, 8 bits) + `frames.jsonl` : `index, file, frame_seq,
  session_ms, width, height, rotation_deg, sensor_timestamp_ns, exposure_ns, iso,
  frame_duration_ns, readout_skew_ns, demod:{status, markers_found, markers_mask,
  packets_valid[4], tiles_attempted[4], tiles_active[4], macro_cell_px, proc_ms}`.
* Android : Réglages › « Enregistrer des images caméra » (désactivé par défaut ; une sur 1, 5, 10
  ou 30 ; 20, 100, 300 ou 1000 images, taille maximale affichée selon la résolution), dossier
  `filesDir/diagnostics/frames/<AAAAMMJJ-HHMMSS>/`, compteur pendant la capture et dans
  Diagnostics, bouton « Supprimer les images enregistrées ». Un échec de démarrage n'empêche pas
  la réception. Budget disque global (§8.2) : 1 Gio par enregistrement, 2 Gio pour le cumul des
  enregistrements présents, 1 Gio d'espace libre laissé aux réceptions ; budget insuffisant
  (< 8 Mio) : enregistrement non démarré, raison affichée.
* PC : `tools/pull-frames.sh <serie-adb> <dossier> [horodatage]` et `--list` (lecture seule ;
  `MSYS_NO_PATHCONV=1`, commande distante passée en une seule chaîne, `ls -1`, `tar
  --force-local` pour les chemins `D:/…`).

### Essais réels (code d'avant §8.2)

| Essai | Résultat |
|---|---|
| A : 1 sur 5, 20 au plus | 20 images, `frames.jsonl` 20 lignes, `dropped_full` 0 ; `pull-frames.sh` : archive 41 503 744 octets, 20 PGM de 2 073 617 octets (`P5 1920 1080 255`), luminance moyenne 1,5–1,7 (objectif contre le bureau) ; pose 30 006 000 ns sur les images 1–3, 8 333 000 ns à partir de l'image 4 (frame_seq 20) |
| B : idem | 20 images ; `pull-frames.sh … 20261202-180235` : archive 41 503 232 octets, 20 PGM, 20 lignes ; `--list` : 2 enregistrements de 40 576 Kio ; horodatage absent : refus, code 1 |
| Suppression depuis l'application | dossier `files/diagnostics/frames` vide ensuite (`run-as … ls -1`), sessions de réception conservées |

Coût de l'enregistreur sur le temps de traitement d'une image du téléphone : NOT RUN (mesure
comparative non faite ; sur PC, le test `slow_writer_never_blocks_the_camera_thread` impose < 50 ms
pour l'offre la plus lente avec un écrivain artificiellement bloqué 200 ms par image).

## 4. Commandes et résultats

Lot initial (avant §8). Les résultats après corrections sont au §8.7.

| Commande | Résultat |
|---|---|
| `cargo test -p vq-ffi` (sched de HEAD, copie `git archive HEAD` + crates/ffi de ce lot) | 24 tests, tous ok |
| `cargo test -p vq-ffi` (arbre de travail courant) | 23 ok, 1 échec : `resume_after_destroy_and_recreate_keeps_verified_chunks` (`assertion failed: !listed[0].finalized`), dû aux modifications en cours de crates/sched par un autre lot (le test suppose l'ordre séquentiel du carrousel) ; passe avec crates/sched de HEAD |
| `cargo clippy -p vq-ffi --all-targets -- -D warnings` | aucun avertissement |
| `cargo fmt -p vq-ffi -- --check` | conforme |
| `tools/build-android-libs.sh` | arm64-v8a 2 022 344 octets (sha256 `3cf4ccdf…a845`), x86_64 2 273 544 octets (`71670747…f4e0`) ; 19 symboles JNI (attendu 19), LOAD ≥ 16 Kio, aucune importation réseau, dépendances libdl/libm/libc |
| `./gradlew lint testDebugUnitTest assembleDebug checkDebugApkPolicy` (apps/android) | BUILD SUCCESSFUL ; 45 tests JVM (dont 10 nouveaux `DiagnosticsLogicTest`), 0 échec ; lint : 2 avertissements préexistants (ChromeOsAbiSupport, OldTargetApi) ; politique APK OK (aucune permission réseau) |
| `syncVqNativeLibs` (Gradle) | nouveau contrôle : symboles JNI de `.dynsym` identiques aux `external fun` de NativeCore.kt (19 = 19 pour les deux ABI) |
| Banc JNI PC (`JniHarness`, 2000 présentations exportées, 1792×1024) | `RESULT PASS`, 35 contrôles ok, dont enregistreur (4 PGM, 4 lignes), PGM sans bourrage, lignes `tiles` |
| `python reference_vectors.py --check`, `research_vectors.py --check`, `v3_vectors.py --check` | PASS, PASS, PASS |
| `adb -s S24PLUS-A install -r app-debug.apk` | Success (données et sessions conservées) |

Tests ajoutés : Rust `framedump.rs` (stride > largeur, PGM relu identique, échantillonnage et
plafond d'images, plafond d'octets égal aux octets sur disque, écrivain lent sans blocage,
erreur d'écriture rapportée), `tests/diagnostics_e2e.rs` (sommes par tuile = compteurs par voie
sur canal typique simulé, lignes `tiles` et pose/ISO dans la trace, enregistrement à travers la
session avec stride 64) ; JVM `DiagnosticsLogicTest` (bascule après convergence, pose déjà courte,
délai et absence de métadonnées, régulation et zone morte, scène noire sans emballement, cible
de première période, mesure de luminance avec stride, réglages et inventaire de l'enregistreur,
analyse de deux JSON réels du cœur natif `snapshot_diagnostics_tiles.json` et
`snapshot_frame_dump.json`).

## 5. Défaut trouvé sur le téléphone et corrigé

Essai A (objectif contre le bureau, luminance 2/255) : l'AE en butée (30 ms × ISO 3200) donnait
une cible de luminance dans le bruit ; la régulation a abaissé le gain jusqu'à la pose minimale
(85 µs, ISO 25) en ~15 s, la luminance restant à 2. Correction : cible minimale 40/255 et gain
borné à la plage réalisable ; test JVM `capInTheDarkNeverDrivesGainDownAndDoesNotWindUp`
(reproduit le cas, puis vérifie la remontée en ≤ 16 périodes). Essai B après correction : voir §1.

## 6. Utilisation des diagnostics

1. Réglages : « Plafond de pose » sur « automatique selon le secteur » (défaut ; vérifier dans
   Diagnostics la ligne « Plafond automatique » : secteur retenu et raison). Aucune mesure ne
   départage aujourd'hui 1/100 s et 1/120 s sur le débit (NOT RUN, aucune réception) ; l'ancien
   conseil « laisser 1/120 s » n'était pas étayé et est retiré (§8.3). Activer « Traces de
   diagnostic » et, si besoin, « Enregistrer des images caméra » (par exemple 1 sur 10,
   100 images ≈ 198 Mio en 1080p).
2. Pendant la capture : panneau « Caméra et traitement » (pose réelle, ISO réel, état du plafond,
   images enregistrées) ; Diagnostics : mesure de l'AE, pose/ISO imposés, luminance cible/mesurée,
   « pose réelle > plafond », tableau par tuile.
3. Rapatriement : `tools/pull-frames.sh S24PLUS-A D:/dev/VORQALUX/work/frames` ; trace :
   `MSYS_NO_PATHCONV=1 adb -s S24PLUS-A exec-out run-as com.vorqalux.receiver cat
   files/diagnostics/trace-<horodatage>.jsonl > trace.jsonl`.
4. Lecture : filtrer sur `event` ; différence de deux lignes `tiles` successives = pertes de la
   seconde, par tuile et par voie ; `unique_symbols` des lignes `progress` sans `lane` qui stagne
   alors que `packets_valid` croît = blocs déjà complets rediffusés (queue du carrousel), pas une
   perte optique.
5. Supprimer les images depuis Réglages après usage (elles montrent l'écran émetteur).

## 7. Limites

* Aucune réception réelle avec ce code : gain de paquets valides dû au plafond **NOT RUN**.
* Régulation sur la luminance moyenne de toute l'image (pas de la zone de l'écran émetteur) ;
  figée pendant l'accrochage (§8.4), elle reste active écran perdu.
* Plafond automatique : la détection du secteur repose sur `STATISTICS_SCENE_FLICKER`,
  `CONTROL_AE_ANTIBANDING_MODE` ou les poses de l'AE (multiples de 10 ms : 50 Hz) ; repli
  1/100 s si rien ne tranche. Effet de bandes résiduelles sur les paquets : non mesuré (NOT RUN).
* ISO élevé = bruit plus fort : effet sur le SNR des voies de détail non mesuré ; « ISO en butée »
  est affiché quand le gain voulu sort de la plage.
* Pas de nouvelle mesure de l'AE après la bascule (seule la luminance régule) ; elle a lieu à
  chaque ouverture de la caméra ou changement de réglage, et la référence de luminance avec.
* Les corrections du §8 n'ont **pas** été essayées sur le téléphone (NOT RUN) : APK compilé,
  non installé.
* `rs_fail` par tuile pour la voie B est un minorant (voir §2).
* Les 2 enregistrements de test ont été supprimés ; le réglage d'enregistrement est laissé
  désactivé (1 sur 5, 20 images mémorisés). L'application installée est la dernière compilée.

## 8. Corrections après relecture (2 décembre 2026)

Six défauts signalés, tous vérifiés et fondés. Les tests « avant » ont été lancés sur le code
d'avant correction ; ceux qui utilisent une API ajoutée (plafond automatique, gel, budget
d'octets) ne compilaient pas avant : leur échec « avant » est un échec de compilation.

### 8.1 Cible de luminance prise sur la rampe de convergence de l'AE (majeur)

Vérification : luminance moyenne des 20 PGM réels de l'essai B
(`python -I D:/dev/VORQALUX/work/rxfix/pgmmean.py D:/dev/VORQALUX/work/rxlot/pulled2/20261202-180235`,
moyenne d'un octet sur 97 du plan) :

| Images (frame_seq) | Pose / ISO (frames.jsonl) | Luminance |
|---|---|---|
| 0, 5, 10, 15, 20 | 19,99 ms / 595, 717, 702, 702, 702 | 75,5 ; 100,4 ; 108,1 ; 111,0 ; 112,4 |
| 25, 30, 35 | 8,333 ms / 1684 (bascule, même gain) | 112,1 ; 112,3 ; 112,5 |
| 40 à 55 | 8,333 ms / 1418 | 109,2 → 103,7 |
| 60 à 95 | 8,333 ms / 1232 | 95,7 – 95,8 |

Même gain = même luminosité (112,4 → 112,1–112,5) ; la cible 94 venait de la rampe (75 → 112)
et la régulation a assombri l'image d'environ 15 %. Correction (`ExposureCap.kt`) : la
luminance de la phase de mesure n'est plus retenue ; la cible est la moyenne de la première
période de 500 ms après 500 ms d'attente suivant la bascule. Test
`capTargetIgnoresAeConvergenceRampAndStaysStill` (rampe 75,5 → 112,4 pendant la mesure, puis
112,2 ± 0,3) : **avant** échec `aucun réajustement à luminance stable (t = 1500) expected null,
but was: ExposurePlan(exposureNs=8333333, iso=1450)` ; **après** ok (cible 112,2 ± 0,5,
0 réajustement). Test ajouté `capReferenceSkipsSettleTimeAfterSwitch`.

### 8.2 Disque des images de diagnostic non borné globalement (majeur)

Vérification : `startCapture` créait un dossier par ouverture du moteur, sans contrôle du cumul
ni de l'espace libre ; le budget des sessions ignorait ces images. Correction :
`FrameDumps.budget(cumul, espace libre)` = min(1 Gio, 2 Gio − cumul des enregistrements
présents, espace libre − 1 Gio) ; sous 8 Mio, enregistrement non démarré (message affiché).
Ce budget est retranché de l'espace libre transmis comme `disk_budget_bytes` à la session, et
passé au natif : `nativeStartFrameDump(..., maxBytes)` (`maxBytes` ramené à 1 Gio, 0 ou négatif
refusé). Tests : JVM `frameDumpBudgetIsBoundedGloballyAndByFreeSpace` (10 réceptions : cumul
2 Gio exactement, puis refus), Rust `frame_dump_respects_the_byte_budget_given_by_the_app`
(budget de 3,5 images : au plus 3 écrites, octets sur disque ≤ budget ; `u64::MAX` ramené à
1 Gio), unitaires `framedump.rs` (0 refusé), banc JNI (`maxBytes` 0 et −1 refusés). Avant :
non compilables (paramètre absent).

### 8.3 Plafond par défaut 1/120 s non adapté au secteur 50 Hz (mineur)

Vérification : poses de l'AE relevées 19,99 ms (essai B), 30,006 ms (essai A), 20,0 ms
(essai 2) : multiples de 10 ms (anti-scintillement 50 Hz). Une pose de 8,333 ms sous un
scintillement de 100 Hz laisse |sin(π·0,833)/(π·0,833)| ≈ 0,19 de la profondeur de modulation
(calcul, pas une mesure). Correction : défaut « automatique » (`AUTO_CAP_NS`) ; à la bascule,
`detectMains` retient 50 ou 60 Hz selon `STATISTICS_SCENE_FLICKER`, puis
`CONTROL_AE_ANTIBANDING_MODE` imposé, puis la pose de l'AE (multiple de 10 ms ou de 8,333 ms,
pas des deux, tolérance 150 µs) ; plafond 1/100 s (50 Hz) ou 1/120 s (60 Hz), repli 1/100 s.
Secteur et raison affichés (Diagnostics, journal). Migration : l'ancien défaut 1/120 s mémorisé
devient automatique (`storedCap`). Tests `autoCapFollowsMainsFrequency` (19,99 / 30,006 /
20,0 ms → 50 Hz ; 16,667 et 25 ms → 60 Hz ; 50 ms et 4 ms → indéterminé ; bascule de l'essai B
→ 10 ms × ISO 1404) et `storedCapMigratesOldDefaultToAutomatic`. Recommandation du §6.1
corrigée. Aucune bande n'a été mesurée ici (NOT RUN).

### 8.4 Exposition plus figée pendant la réception (mineur)

Vérification : avec la pose plafonnée, `LockPolicy.update(..., autoExposure = false)` ne
verrouille plus l'AE et `onLumaSample` corrigeait le gain à chaque sortie de zone morte, écran
accroché ou non. Le verrou AE s'appliquait aux trois modes automatiques (pas seulement Stable).
Correction : `LockPolicy.exposureHold` (accroché depuis 1 s, relâché après 3 s de perte, même
règle que le verrou AE mais indépendante de l'AE) ; `Camera2Source.onScreenLockState` appelle
`ExposureCapController.setHold` : aucune correction de gain pendant l'accrochage (la référence
reste mesurée si elle ne l'est pas encore). Affiché : « figée, écran accroché ». Tests
`capRegulationFrozenWhileScreenHeld` et `lockPolicyHoldsExposureWhileScreenLockedEvenWithoutAe`.

### 8.5 Ligne de trace `tiles` recopiant les compteurs de `progress` (mineur)

Vérification sur la trace réelle `D:/dev/VORQALUX/work/rxlot/trace-180235.jsonl` (comptage
Python des événements) : 410 lignes, 341 `progress`, 68 `tiles`, 1 `start` ; les lignes `tiles`
pèsent 193 151 octets sur 621 901. Correction : `TraceRecord::tiles_line` ne reprend que
l'identification (run, instant, `frame_id`, pose, ISO, durée d'image, ROI, manifeste) et
`tiles` ; compteurs de progression à `null`. Extension documentée (trace.rs, §2, README de
crates/ffi). Test `tile_counters_add_up_to_lane_counters_and_reach_the_trace` complété :
**avant** échec `packets_valid dans une ligne tiles : {…"packets_valid":857…}` ; **après** ok.
Banc JNI : contrôle « lignes tiles sans compteurs de progression recopiés ».

### 8.6 Fins de ligne CRLF → LF sur 5 fichiers (mineur)

Vérification : `AppViewModel.kt`, `CaptureScreen.kt`, `SettingsScreens.kt`, `AppSettings.kt`,
`JniHarness.java` en CRLF à HEAD et en LF dans l'arbre. Correction : remis en CRLF (ainsi que
`ControlPolicy.kt`, CRLF à HEAD, modifié ici). Contrôle : pour chaque fichier modifié, nombre de
CR à HEAD et dans l'arbre cohérent (aucun écart) ; `git diff --stat` et `git diff --stat
--ignore-cr-at-eol` donnent le même total (39 fichiers, 2215+/133−, arbre partagé avec d'autres
lots) ; périmètre de ce lot (`apps/android crates/ffi tools`) : 22 fichiers suivis, 928+/26−
dans les deux cas (avant correction : 2570+/1781− contre 812+/23− selon le relecteur).

### 8.7 Commandes après corrections

| Commande | Résultat |
|---|---|
| `cargo test -p vq-ffi` (arbre courant, `CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/rxfix`) | 25 tests, tous ok (11 unitaires, 1, 3 `diagnostics_e2e`, 10) |
| `cargo clippy -p vq-ffi --all-targets -- -D warnings` | aucun avertissement |
| `cargo fmt -p vq-ffi -- --check` | conforme |
| Banc JNI PC (`JniHarness`, présentations de `D:/dev/VORQALUX/work/rxlot/f`, 1792×1024) | `RESULT PASS`, 38 contrôles ok |
| `tools/build-android-libs.sh` (`VQ_ANDROID_TARGET_DIR=D:/dev/VORQALUX/.target/android-rxfix`) | arm64-v8a 2 023 256 octets (sha256 `ff58df8f…a806`), x86_64 2 275 056 octets (`cc842bda…3128`) ; 19 symboles JNI, LOAD ≥ 16 Kio, aucune importation réseau ; compilé avec l'arbre courant (dont crates/sched modifié par un autre lot) |
| `./gradlew --offline lint testDebugUnitTest assembleDebug checkDebugApkPolicy` | BUILD SUCCESSFUL ; 51 tests JVM (16 `DiagnosticsLogicTest`), 0 échec ; lint : 2 avertissements préexistants (ChromeOsAbiSupport, OldTargetApi) ; politique APK OK |
| `python reference_vectors.py --check`, `research_vectors.py --check`, `v3_vectors.py --check` | PASS, PASS, PASS |
| Installation et essai sur le S24+ | NOT RUN |
