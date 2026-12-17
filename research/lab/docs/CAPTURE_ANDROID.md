# VORQALUX Lab Capture : application Android de capture brute

Application distincte du récepteur (`com.vorqalux.lab`, « VORQALUX Lab Capture »), sources dans
`research/lab/android/`. Elle enregistre des **rafales bornées d'images caméra brutes** au format
« jeu de captures » `vqlab-capture-1`, sans aucun décodage : l'analyse (géométrie, décodeurs,
métriques) est faite sur le PC par `vqlab`, sur des données rejouables à l'identique.

Le pilotage par adb et les fichiers d'état décrits ici forment un **banc de mesure**, pas le
protocole : rien n'est jamais émis vers l'écran filmé, l'émetteur ne reçoit aucune information,
et rien dans le format des captures ne suppose un canal de retour.

## 1. Construire, contrôler, installer

```bash
source tools/env.sh                    # JDK 17, ANDROID_HOME, GRADLE_USER_HOME sur D:
cd research/lab/android
./gradlew lint testDebugUnitTest assembleDebug
# APK : research/lab/android/app/build/outputs/apk/debug/app-debug.apk
adb -s <serie> install -r -g app/build/outputs/apk/debug/app-debug.apk   # -g : accorde CAMERA
```

- Versions reprises de `apps/android` : Gradle 9.9.3 (wrapper, SHA-256 de la distribution
  vérifié), AGP 9.5.3, Kotlin 2.4.21 (KGP épinglé par le classpath du script racine), compileSdk et
  targetSdk 36, minSdk 29, JDK 17. Catalogue : `research/lab/android/gradle/libs.versions.toml`.
- **Aucune bibliothèque tierce** dans l'APK : ni AndroidX, ni Compose, ni kotlinx (interface en
  vues Android natives, JSON écrit à la main). Seule la bibliothèque standard Kotlin est
  empaquetée. JUnit 4.13.2 sert aux seuls tests JVM.
- Contrôle de politique `checkDebugApkPolicy` (exécuté après chaque `assembleDebug`, rapport
  `app/build/reports/vq/apk-policy-debug.txt`) : manifeste fusionné et APK (`aapt2 dump
  permissions`) limités à `android.permission.CAMERA` ; aucune permission réseau, Bluetooth,
  micro ni stockage partagé ; `allowBackup=false` ; aucune bibliothèque native ; alignement
  `zipalign -c -P 16`.
- APK de débogage (débogable) : nécessaire au rapatriement par `run-as`.

## 2. Format produit

Un jeu = un répertoire `captures/<jeu>/`, dans le stockage interne de l'application
(`/data/user/0/com.vorqalux.lab/files/captures/`, défaut) ou dans son répertoire externe propre
(`/sdcard/Android/data/com.vorqalux.lab/files/captures/`, extra `storage=external`, lisible par
`adb pull` sans `run-as`). Aucune permission de stockage n'est nécessaire dans les deux cas.

Fichiers du CONTRAT `vqlab-capture-1` (champs exactement dans cet ordre) :

| Fichier | Contenu |
|---|---|
| `meta.json` | `{"format":"vqlab-capture-1","device","camera_id","width","height","chroma","fps_target","exposure_ns_requested","iso_requested","focus_mode","notes","frame_count"}`, écrit **en dernier** (fichier temporaire puis renommage) : un jeu sans `meta.json` est incomplet |
| `frames.jsonl` | une ligne par image enregistrée : `{"index","sensor_timestamp_ns","exposure_ns","iso","frame_duration_ns","rolling_shutter_skew_ns","focus_distance","luma_offset","chroma_offset","dropped_before"}` ; `null` = valeur non fournie par le HAL |
| `luma.raw` | plans Y 8 bits concaténés, `width×height` octets par image, sans bourrage de ligne |
| `chroma.raw` | (si `chroma=true`) plans U,V entrelacés (U puis V), `(width/2)×(height/2)×2` octets par image |

Précisions :

- `sensor_timestamp_ns` = `Image.getTimestamp()` = `SENSOR_TIMESTAMP` du résultat de capture
  (base de temps indiquée dans `stats.json` → `resolved.timestamp_source`, `REALTIME` =
  `elapsedRealtimeNanos`).
- Les valeurs `exposure_ns`, `iso`, `frame_duration_ns`, `rolling_shutter_skew_ns`,
  `focus_distance` (dioptries) sont celles **rapportées** par le `TotalCaptureResult` de l'image
  (associé par horodatage capteur), pas celles demandées.
- `dropped_before` = images perdues entre cette image et l'image enregistrée précédente, d'après
  les horodatages capteur : `round(Δt / période) − 1` (jamais négatif), la période étant le
  `frame_duration_ns` rapporté pour l'image (sinon la période nominale). Première image : 0.
  Cette définition compte ensemble les pertes du capteur/HAL et celles de l'application.
- `focus_mode` : `auto-locked` (AF puis verrou), `continuous`, `manual:<dioptries>` ou `fixed`
  (pas de mise au point réglable, ou distance manuelle ignorée).
- `exposure_ns_requested` / `iso_requested` : valeurs demandées par la commande (`null` en
  exposition automatique). Si l'une des deux a été **déduite** de la mesure de l'AE (produit
  pose × ISO conservé), c'est écrit dans `notes`.
- Extensions (tolérées par le contrat, lues par `vqlab`) : `settings_confirmed` (`false` si le
  verrouillage a expiré, § 3 étape 5 ; aussi dans `notes` et `stats.json`) et `incomplete: true`
  (jamais dans `meta.json`, voir ci-dessous).
- `fps_target` : cadence effective, `1e9 / frame_duration_ns` si une durée d'image est imposée
  (§ 4), sinon la cadence entière demandée.
- **`meta.json` n'est écrit que pour un jeu complet** (fil d'écriture terminé sans erreur) : sa
  présence vaut « complet » pour `pull-capture.sh --list` et pour `vqlab`. Après une erreur
  d'écriture, les métadonnées vont dans `meta.partial.json` (avec `"incomplete": true`) ;
  `luma.raw` peut alors contenir une image partielle au-delà de `frame_count × plan`, ce que
  `vqlab` signale (`CaptureSet::warnings`) si le jeu est rouvert après renommage.

Fichiers supplémentaires (hors contrat, ignorés par les lecteurs du contrat) :

- `stats.json` (`vqlab-capture-stats-1`) : commande reçue (`spec`), mode résolu (taille, cadence,
  plage AE, aperçu, `timestamp_source`), réglages appliqués (`applied`), valeurs effectives de la
  première et de la dernière image (modes AE/AF/AWB, NR, accentuation, OIS, stabilisation vidéo,
  correction de distorsion), durées de chauffe et de verrouillage, compteurs (`written`,
  `dropped_total`, `gaps_with_drops`, `max_dropped_run`, `pool_drops`, `capture_failures`,
  `buffers_lost`, `reader_errors`, `meta_missing`), cadences (`recorded_fps`, `sensor_fps`),
  résumés (min/médiane/moyenne/max/valeurs les plus fréquentes) des intervalles, poses, ISO,
  durées d'image, `rolling_shutter_skew` et distances de mise au point, écriture (octets, débit
  pendant les appels d'écriture, débit sur la durée de la rafale, fsync), thermique au début et à
  la fin, ancrage d'horloge (`elapsedRealtimeNanos` et heure murale au début de l'enregistrement).
  Champ `settings_confirmed` : `false` si les réglages (pose, ISO, AE/AWB/AF) n'ont pas été
  confirmés avant l'enregistrement. `vqlab analyze` lit `stats.json` s'il est présent et recopie
  `ok: false`, `settings_confirmed: false` et les avertissements dans `report.json` → `warnings`.
- `pull.json` (ajouté sur le PC par `pull-capture.sh`) : mesure du transfert. `pull-capture.sh`
  conclut **ÉCHEC** si `stats.json` contient `"ok":false`, `"settings_confirmed":false` ou un
  avertissement « verrouillage incomplet », ou si `meta.partial.json` est présent.

Définitions de cadence dans `stats.json` : `recorded_fps` = (images enregistrées − 1) / durée
entre première et dernière image enregistrée ; `sensor_fps` = (images enregistrées − 1 + images
perdues) / même durée.

## 3. Déroulement d'une rafale

1. **Validation** contre les capacités annoncées (aucune valeur présumée) : taille
   YUV_420_888 annoncée ; durée minimale de la taille compatible avec la cadence et plage AE de
   borne haute `fps` (sinon refus, sauf `force=true`) ; modes NR/accentuation/correction de
   distorsion demandés annoncés (sinon refus, sauf `force=true`) ; pose/ISO dans les plages
   annoncées et `MANUAL_SENSOR` présent ; nom de jeu libre (sauf `overwrite=true`) ; budget
   disque (voir § 5).
2. **Réserve de tampons** directs réutilisés d'une rafale à l'autre (taille par défaut :
   60 % du tas libre, plafonnée à 1,5 Gio, `pool_mib` pour l'imposer ; `largeHeap`). Si la rafale
   entière tient dans la réserve, l'écriture ne peut pas faire perdre d'image.
3. **Session** Camera2 : ImageReader YUV_420_888 à la taille demandée (6 images au plus en
   vol) + aperçu facultatif (TextureView, même rapport d'aspect, ≤ 1920×1080).
4. **Chauffe** (`warmup_ms`, 1 500 ms par défaut) : AE automatique (plage AE `[fps,fps]`), AF
   continu (vidéo), AWB automatique ; stabilisations OFF ; NR, accentuation, correction de
   distorsion au mode demandé (OFF par défaut) ; flash éteint ; zoom 1,0.
5. **Verrouillage** : soit pose et ISO manuels (`CONTROL_AE_MODE_OFF`, `SENSOR_FRAME_DURATION` =
   `frame_duration_ns` si imposée, sinon période de la cadence), soit `CONTROL_AE_LOCK` ;
   `CONTROL_AWB_LOCK` ; AF : déclenchement `AF_TRIGGER_START` en mode continu (verrou immédiat)
   ou distance manuelle (`AF_MODE_OFF` + `LENS_FOCUS_DISTANCE`). L'enregistrement commence quand
   les résultats de capture confirment les verrous (états `LOCKED`, pose et ISO rapportés à ±3 % /
   ±5 %) sur au moins 4 résultats. Expiration après 3 s (`LockPolicy`) :
   - **mode manuel** (pose ou ISO demandés) : rafale **refusée** (`ok:false`, « réglages manuels
     non confirmés ») ; avec `force=true`, elle est gardée mais n'admet aucune image avant le
     premier résultat dont pose ET ISO sont dans la tolérance (jamais d'images à pose ou ISO non
     demandés en tête de rafale) ;
   - mode automatique : rafale gardée ;
   dans les deux cas gardés, `settings_confirmed: false` dans `meta.json`, `notes` et
   `stats.json`, et l'avertissement de verrou dans `stats.json`.
6. **Enregistrement** : seules les images d'horodatage ≥ celui du résultat qui a confirmé les
   verrous (ou, en mode manuel forcé, du premier résultat conforme) sont admises. Fil lecteur : copie du plan Y (et U,V entrelacés) dans un tampon libre,
   fermeture immédiate de l'Image ; s'il n'y a plus de tampon libre, l'image est comptée
   `pool_drops`. Fil d'écriture : écriture séquentielle de `luma.raw`/`chroma.raw` et d'une ligne
   `frames.jsonl` par image. Fin : nombre d'images atteint, durée atteinte (horodatages capteur),
   commande STOP, erreur, ou délai de garde (1,5 × durée prévue + 5 s).
7. **Fin** : vidage, `fsync`, `meta.json` puis `stats.json`, retour à l'aperçu automatique.

## 4. Pilotage par adb (sans toucher l'écran)

Toujours `export MSYS_NO_PATHCONV=1` sous Git Bash et `adb -s <serie>`. Première installation :
`-g` à l'installation, ou `adb -s <serie> shell pm grant com.vorqalux.lab android.permission.CAMERA`.

Deux voies équivalentes (mêmes extras, valeurs de tout type adb : `--es`, `--ei`, `--ez`…) :

```bash
# 1) Intent d'activité : ramène l'application au premier plan (nécessaire pour la caméra).
adb -s $S shell am start -n com.vorqalux.lab/.LabActivity -a com.vorqalux.lab.<ACTION> [extras]
# 2) Diffusion : seulement quand l'activité est déjà visible (pas de changement de premier plan).
adb -s $S shell am broadcast -a com.vorqalux.lab.COMMAND -p com.vorqalux.lab --es cmd <ACTION> [extras]
```

L'activité garde la caméra ouverte de `onStart` à `onStop` : un `am start` sur l'activité déjà
visible (cycle onPause/onNewIntent/onResume) n'interrompt pas une rafale en cours.

| Action | Effet | Extras |
|---|---|---|
| `CAPTURE` | une rafale | voir tableau suivant |
| `PREVIEW` | aperçu de cadrage (AE/AF auto) à la taille/cadence/caméra données | `camera`, `size`, `fps`, `preview` |
| `STOP` | termine la rafale en cours (le jeu reste valide, `finish_reason`) | - |
| `PROBE` | écrit `probe.json` : toutes les caméras, toutes les capacités utiles | - |
| `BENCH` | débit d'écriture séquentielle (fichier temporaire supprimé) → `diskbench.json` | `mib` (1 024), `storage` |
| `LIST` | écrit `sets.json` (jeux, emplacement, octets, complet) | - |
| `DELETE` | supprime un jeu ou tous (`all`) | `set` |
| `CONFIG` | plafond disque persistant | `cap_mib` |
| `STATUS` | republie `status.json` | - |

Tout extra inconnu fait refuser la commande (faute de frappe détectée). `req_id` (texte libre)
est recopié dans l'état, le bilan et `stats.json` pour corréler commande et résultat.

Extras de `CAPTURE` (défauts entre parenthèses) :

| Extra | Valeurs |
|---|---|
| `set` | nom du jeu `[A-Za-z0-9][A-Za-z0-9._-]{0,63}` (`cap-AAAAMMJJ-HHMMSS`) |
| `camera` | identifiant Camera2 (première caméra arrière) |
| `size` ou `width`+`height` | `LxH` ou `max` = plus grande taille YUV annoncée (`1920x1080`) |
| `fps` | cadence visée (30) |
| `frames` ou `seconds` | nombre d'images ou durée capteur (90 images) |
| `exposure_ns` / `exposure_us`, `iso` | pose et/ou ISO manuels ; l'un sans l'autre : l'autre est déduit de l'AE (auto puis verrouillée) |
| `frame_duration_ns` | durée d'image imposée, **mode manuel seulement** (pose ou ISO requis), 1 ms à 1 s, ≥ durée minimale de la taille (sinon refus, sauf `force`), ≥ pose : `SENSOR_FRAME_DURATION`, période nominale de `dropped_before`, délai de garde. Cadence non entière : `33400000` = 29,94 i/s pour le balayage de phase RZ-1 (RESONANCE.md §6) |
| `focus` | `auto` = AF puis verrou, `continuous`, `infinity`, ou dioptries (`2.5`) (`auto`) |
| `ois`, `vstab` | `on`/`off` (`off`) |
| `nr` | `off`, `fast`, `hq`, `minimal`, `zsl` (`off`) |
| `edge` | `off`, `fast`, `hq`, `zsl` (`off`) |
| `dc` | correction de distorsion `off`, `fast`, `hq` (`off`) |
| `chroma` | `true` : écrit aussi `chroma.raw` (`false`) |
| `warmup_ms` | chauffe AE/AF/AWB avant verrouillage (1 500) |
| `preview` | `false` : pas de flux d'aperçu (moins de charge) (`true`) |
| `storage` | `internal` ou `external` (`internal`) |
| `pool_mib` | taille de la réserve de tampons (automatique) |
| `template` | `record`, `preview`, `manual` (`record`) |
| `force` | tente une combinaison non annoncée (avertissement consigné) (`false`) |
| `overwrite` | remplace un jeu existant (`false`) |
| `notes` | texte libre recopié dans `meta.json` |

Exemples :

```bash
export MSYS_NO_PATHCONV=1; S=S24PLUS-A; A="shell am start -n com.vorqalux.lab/.LabActivity"
adb -s $S $A -a com.vorqalux.lab.PROBE
adb -s $S $A -a com.vorqalux.lab.CAPTURE --es set p1_1080p30 --es size 1920x1080 --ei fps 30 --ei frames 300 --es req_id r1
adb -s $S $A -a com.vorqalux.lab.CAPTURE --es set k4_lock --es size 3840x2160 --ei fps 30 --es seconds 10 \
    --el exposure_ns 2000000 --ei iso 400 --es focus auto --ez chroma false --es req_id r2
adb -s $S $A -a com.vorqalux.lab.BENCH --ei mib 2048
adb -s $S $A -a com.vorqalux.lab.DELETE --es set p1_1080p30
```

### Lire l'état

- **logcat**, étiquette `VQLAB`, lignes à clés : `RECV …`, `CMD req=… cmd=… accepted=true|false
  msg=…`, `STATE state=<état> set=… error=…`, `RECORDING …`, `PROGRESS set=… admitted=… written=…
  queued=… dropped=… pool_drops=… fps=…` (chaque seconde), `DONE set=… ok=… frames=… dropped=…
  pool_drops=… capture_failures=… buffers_lost=… recorded_fps=… sensor_fps=… bytes=…
  write_mib_s=… wall_mib_s=… reason="…" error=…`, `DISKBENCH {…}`, `PROBE …`, `ERROR …`.
  `adb -s $S logcat -s VQLAB:*`
- **`status.json`** (réécrit à chaque changement d'état et chaque seconde) :
  `adb -s $S exec-out run-as com.vorqalux.lab cat files/status.json`, ou sans `run-as` :
  `adb -s $S shell cat /sdcard/Android/data/com.vorqalux.lab/files/status.json`. Champs :
  `state` (`idle`, `opening`, `ready`, `configuring`, `warmup`, `locking`, `recording`,
  `flushing`, `error`), `error`, `last_command` (`req_id`, `accepted`, `message`), `camera`
  (taille, cadence, `reader_fps` mesurée), `frame` (pose, ISO, durée, skew, mise au point, états
  AE/AF/AWB de la dernière image), `sharpness`, `mean_luma`, `burst` (progression, pertes),
  `last_result` (bilan de la dernière rafale ou mesure disque), `disk` (plafond, occupé, libre),
  `thermal` (statut thermique Android, marge à 10 s, température batterie).

Attendre la fin d'une rafale (exemple) :

```bash
until adb -s $S exec-out run-as com.vorqalux.lab cat files/status.json | grep -q '"req_id":"r1","ok"'; do sleep 1; done
```

### Aide au cadrage

L'aperçu montre l'image entière (sans recadrage). La surimpression affiche l'état, la cadence
mesurée, la **netteté** (moyenne des gradients absolus au pas de `largeur/480` px sur la moitié
centrale de l'image, sans unité, à maximiser) avec une barre, la luminance moyenne, la pose,
l'ISO, la durée d'image, le `rolling_shutter_skew`, les états AE/AF et la distance de mise au
point. Netteté et luminance sont aussi dans `status.json`.

## 5. Disque

- **Plafond strict** pour la somme des jeux (interne + externe) : 8 192 Mio par défaut,
  modifiable (`CONFIG --el cap_mib N`), affiché à l'écran et dans `status.json`. Une rafale est
  refusée **avant** de commencer si `occupé + prévu > plafond` (prévu = images prévues × octets
  par image ; en mode `seconds`, `ceil(s × fps) + 2` images) ou si l'espace libre restant
  passerait sous 2 Gio.
- Rien n'est supprimé automatiquement : `DELETE` après rapatriement.

## 6. Rapatriement : `research/lab/tools/pull-capture.sh`

```bash
research/lab/tools/pull-capture.sh <serie> --list
research/lab/tools/pull-capture.sh <serie> <jeu> <destination> [--method auto|cat|tar|pull] [--sha256] [--partial]
```

Copie le jeu dans `<destination>/<jeu>/`, vérifie que chaque fichier distant est présent avec la
même taille, que `frames.jsonl` a `frame_count` lignes et que `luma.raw`/`chroma.raw` ont
exactement la taille du contrat, affiche la somme des `dropped_before`, compare les SHA-256 avec
`--sha256`, et écrit `pull.json` (octets, secondes, Mio/s). Méthodes : `cat` (`adb exec-out
run-as … cat` par fichier, défaut pour le stockage interne), `tar` (archive locale puis
extraction), `pull` (`adb pull`, défaut pour le stockage externe). Lecture seule sur le téléphone.

## 7. Mesures

### 7.1 Validation logicielle (PC)

`./gradlew lint testDebugUnitTest assembleDebug` (research/lab/android, 02/12/2026) : BUILD SUCCESSFUL ;
27 tests JVM, 0 échec (`CommandTest` 9, `FormatTest` 11, `PlaneAndWriterTest` 7 : analyse des
commandes, format exact des lignes `frames.jsonl` et de `meta.json`, `dropped_before`, budget
disque, résolution des modes contre des capacités de la forme de celles du S24+, copie Y avec
bourrage, entrelacement U,V en NV21 et I420, écriture complète d'un jeu avec pertes et
métadonnée manquante, mesure disque) ; lint sans erreur (relancé après les corrections de relecture : 0 erreur,
2 avertissements justifiés : targetSdk 36, `getUsableSpace`) ; `checkDebugApkPolicy` : permissions
`[android.permission.CAMERA]` (manifeste fusionné et `aapt2`), `allowBackup=false`, aucune
bibliothèque native, `zipalign -c -P 16` OK ; APK de 3 284 479 octets, SHA-256
`ffa48d4cd52fbf238eaa9b963255e140be34afc9d42550e7c951559835cf9572` (`./gradlew --offline
testDebugUnitTest assembleDebug` du 2026-12-02 20:46 après les corrections de relecture, puis
`sha256sum app/build/outputs/apk/debug/app-debug.apk` ; 27 tests JVM) ; dépendance d'exécution
unique `kotlin-stdlib 2.4.21` (`./gradlew :app:dependencies --configuration
debugRuntimeClasspath`), KGP 2.4.21 (`./gradlew buildEnvironment`).

### 7.2 Émulateur (AVD osv35, API 35, caméra arrière émulée) : NON PHYSIQUE

Ces chiffres valident la chaîne logicielle ; ils ne disent rien de la caméra ni du stockage du
téléphone.

| Essai (commande) | Résultat (logcat `DONE` / `stats.json`) |
|---|---|
| `PROBE` | 1 caméra (id 1) : YUV max 1856×1392, toutes tailles à 30,0014 i/s au plus, plages AE [15,15] [5,30] [15,30] [30,30], `MANUAL_SENSOR`, NR OFF/FAST/HQ/ZSL, EDGE OFF/FAST/HQ/ZSL, aucune correction de distorsion annoncée, horodatage `REALTIME` |
| `CAPTURE size=1280x720 frames=60 chroma=true` | 60 images, 0 perdue, 28,79 i/s enregistrées, 82 944 000 octets ; `pull-capture.sh --sha256` (cat, interne) : 5 fichiers identiques, 21,9 Mio/s |
| `CAPTURE size=max seconds=3 chroma=true storage=external exposure_us=8000 iso=200 focus=2.0` | 54 images, 35 perdues (`sensor_fps` 29,45, `recorded_fps` 17,74 ; intervalle max 434 ms : l'émulateur cale après la reconfiguration) ; verrouillage incomplet après 3 s consigné (les 2 premières images ont encore 7,0 et 6,4 ms / ISO 100, les 52 suivantes 8 000 000 ns / ISO 200) ; `pull-capture.sh` (adb pull, externe) 81,2 Mio/s |
| `CAPTURE seconds=5`, puis `STATUS` et une 2ᵉ `CAPTURE` par `am start` pendant la rafale | rafale terminée normalement (145 images, 0 perdue) ; 2ᵉ capture refusée « occupé » |
| `STOP` par diffusion pendant une rafale de 600 images | `finish_reason="arrêt demandé"`, 130 images, jeu complet |
| `BENCH mib=256` (interne) | 313,6 Mio/s (stockage de l'émulateur, sur le disque du PC) |
| refus | plafond disque, espace libre sous la réserve, 60 i/s non annoncé (« maximum 30.001416 i/s ») |

Défaut trouvé et corrigé grâce à ces essais : un `am start` sur l'activité déjà visible
déclenchait onPause et fermait la caméra (une rafale en cours aurait été interrompue). La caméra
suit désormais onStart/onStop.

### 7.3 Téléphone réel (Galaxy S24+, `S24PLUS-A`) : NOT RUN

Le 02/12/2026, de 18 h 32 à 19 h 12, `com.vorqalux.receiver` (autre agent) est resté l'activité
au premier plan (`dumpsys activity activities` → `topResumedActivity`), puis l'appareil a
disparu d'`adb devices` vers 18 h 50 ; la règle de partage interdisait tout essai. **Aucune
valeur physique n'a été mesurée** : cadence obtenue, images perdues, débit d'écriture, durée
maximale d'une rafale 4K sans perte, pose/ISO appliqués, `rolling_shutter_skew` et température
restent à mesurer.

Protocole prêt à exécuter (caméra libre et récepteur hors du premier plan vérifiés avant chaque
étape par `dumpsys media.camera` et `dumpsys window`), contenu d'image quelconque :

```bash
export MSYS_NO_PATHCONV=1; S=S24PLUS-A; A="shell am start -n com.vorqalux.lab/.LabActivity"
adb -s $S install -r -g research/lab/android/app/build/outputs/apk/debug/app-debug.apk
adb -s $S $A -a com.vorqalux.lab.PROBE      # puis : adb -s $S exec-out run-as com.vorqalux.lab cat files/probe.json
adb -s $S $A -a com.vorqalux.lab.BENCH --ei mib 4096                  # débit disque soutenu (segments de 256 Mio)
adb -s $S $A -a com.vorqalux.lab.CAPTURE --es set t1080_30 --es size 1920x1080 --ei fps 30 --ei frames 300 --es req_id a
adb -s $S $A -a com.vorqalux.lab.CAPTURE --es set t1080_60 --es size 1920x1080 --ei fps 60 --ei frames 600 --es req_id b
adb -s $S $A -a com.vorqalux.lab.CAPTURE --es set t4k_30 --es size 3840x2160 --ei fps 30 --ei frames 300 --es req_id c
adb -s $S $A -a com.vorqalux.lab.CAPTURE --es set t4k_60 --es size 3840x2160 --ei fps 60 --ei frames 300 --es req_id d   # si annoncé
adb -s $S $A -a com.vorqalux.lab.CAPTURE --es set t4k_man --es size 3840x2160 --ei fps 30 --ei frames 150 --el exposure_ns 2000000 --ei iso 400 --es req_id e
# durée maximale sans perte en 4K : rafales de 10, 20, 30 s avec une petite réserve (débit disque seul)
adb -s $S $A -a com.vorqalux.lab.CAPTURE --es set t4k_20s --es size 3840x2160 --ei fps 30 --es seconds 20 --ei pool_mib 64 --es req_id f
research/lab/tools/pull-capture.sh $S t1080_30 D:/dev/VORQALUX/.target/labcap --sha256     # débit de rapatriement
adb -s $S $A -a com.vorqalux.lab.DELETE --es set all
adb -s $S shell input keyevent KEYCODE_HOME                                        # rend la caméra
```

Attendre la fin de chaque rafale (§ 4) avant la suivante. Relever dans chaque `stats.json` :
`timing.sensor_fps`, `frames.dropped_total`, `frames.pool_drops`, `write.*`,
`effective_first`/`effective_last` (pose, ISO, NR, accentuation, OIS, stabilisation),
`rolling_shutter_skew_ns`, `thermal_start`/`thermal_end`.

## 8. Limites connues

- **Téléphone non mesuré** (§ 7.3) : aucune cadence, perte, débit ou durée de rafale 4K n'est
  établie sur le matériel réel.
- La caméra exige l'activité visible (pas de service caméra : il faudrait la permission
  `FOREGROUND_SERVICE_CAMERA`, hors politique). L'écran reste allumé ; une mise en veille ou le
  passage à une autre application termine la rafale (`finish_reason`).
- `write_mib_s_calls` mesure surtout l'écriture vers le cache de pages ; le débit soutenu du
  stockage se lit avec `BENCH` (fsync tous les 256 Mio) et, pour une rafale, par l'absence de
  `pool_drops` avec une petite réserve.
- La réserve de tampons vit dans le tas Java (`largeHeap`) : sa taille dépend de
  `Runtime.maxMemory()` de l'appareil ; une rafale plus longue que la réserve dépend du débit
  disque.
- Verrouillage non confirmé en 3 s : la rafale démarre quand même, avec un avertissement ; les
  valeurs réelles de chaque image sont dans `frames.jsonl` (à filtrer à l'analyse si besoin).
- Une taille non annoncée ou une cadence au-delà de la durée minimale annoncée est refusée, sauf
  `force=true` ; le HAL peut alors abaisser la cadence (visible dans `sensor_fps`).
- Après une rafale, la session reste à la taille de la rafale (aperçu automatique) pour
  enchaîner sans reconfiguration ; en 4K, cela chauffe le téléphone : `PREVIEW --es size
  1920x1080` ou `KEYCODE_HOME` pour réduire.
- `dropped_before` ne distingue pas une image sautée par le capteur (durée d'image allongée)
  d'une image perdue en route ; `pool_drops`, `capture_failures` et `buffers_lost` dans
  `stats.json` donnent la part due à l'application et au HAL.
- La diffusion `com.vorqalux.lab.COMMAND` est exportée tant que l'activité est visible
  (nécessaire pour `am broadcast` depuis le shell) : une autre application du téléphone pourrait
  déclencher une rafale, bornée par le plafond disque. C'est un outil de laboratoire, à ne pas
  laisser installé hors campagne.
