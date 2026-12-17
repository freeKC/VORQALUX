# M3 : Application Android « VORQALUX Receiver » 0.1.0

Date : 02/12/2026. Projet : `apps/android/` ; paquet : `releases/rx-android/0.1.0/`.
Toutes les valeurs ci-dessous ont été mesurées ou observées pendant cette étape ; ce qui n'a pas
été exécuté est marqué **NOT RUN** avec la raison et la procédure.

## 1. Synthèse

| Exigence | État | Preuve |
|---|---|---|
| Projet Gradle, wrapper, versions épinglées | FAIT | Gradle 9.9.3 (SHA-256 distribution `4f2135b7…2b1e4b` et wrapper `621008af…cdaf8` = valeurs publiées), catalogue `gradle/libs.versions.toml` |
| `assembleDebug` | PASS | APK `vorqalux-receiver-0.1.0-debug.apk`, 16 656 752 octets, sha256 `fdd6f155…2e58fc`, signée « Android Debug » (`apksigner verify` : OK) |
| `lint` | PASS | 0 erreur, 2 avertissements (OldTargetApi : targetSdk 36 imposé ; ChromeOsAbiSupport) |
| Tests JVM | PASS 35/35 | `./gradlew testDebugUnitTest` (4 classes, détail §4) |
| Zéro réseau (manifeste fusionné + APK) | PASS | `checkDebugApkPolicy` ; essai négatif : INTERNET injecté → build en échec (§5) |
| 16 Kio / useLegacyPackaging=false | PASS | `.so` non compressées ; `zipalign -c -P 16 -v 4` : « Verification successful » ; segments LOAD ≥ 16 Kio contrôlés par `syncVqNativeLibs` |
| Essai sur Galaxy S24+ | **NOT RUN** | téléphone vu « offline » puis absent d'adb pendant toute la campagne (§6) |
| Essai de fumée émulateur x86_64 (AVD `osv35`, API 35) | PASS | pas d'UnsatisfiedLinkError ni de crash ; ≈ 30 images/s démodulées, 3–5 ms/image natives (§6) |
| Transfert physique 1 Mio / 100 Mio, interruption/reprise | **NOT RUN** | protocole manuel §8 |

## 2. Versions exactes

| Élément | Version | Remarque |
|---|---|---|
| Gradle | 9.9.3 | « current » de services.gradle.org au 02/12/2026 |
| Android Gradle Plugin | 9.5.3 | dernière stable ; Gradle ≥ 9.6.0 requis ; API max 37 |
| Kotlin (KGP, intégré à AGP 9) | 2.4.21 | aligné par `org.jetbrains.kotlin.plugin.compose` / `.serialization` |
| Compose BOM | 2026.06.01 | Compose UI 1.11.4, Material 3 du BOM |
| androidx.activity:activity-compose | 1.13.0 | minCompileSdk 36 |
| androidx.core:core-ktx | 1.18.0 | minCompileSdk 36 |
| androidx.lifecycle (runtime/viewmodel-compose) | 2.10.0 | minCompileSdk 35 |
| kotlinx-serialization-json / kotlinx-coroutines-android | 1.13.0 / 1.11.0 | |
| JUnit | 4.13.2 | tests JVM uniquement |
| SDK / build-tools / JDK | compileSdk 36, targetSdk 36, minSdk 26 / 36.0.0 / Microsoft JDK 17.0.17 | |
| Cœur natif | `crates/ffi/jniLibs` (vq-ffi 0.1.0, abi 1) | arm64 `c5c2efeb…a7f256`, x86_64 `8a97eac6…1b8357` (non recompilés dans cette étape) |

Choix de versions : le premier build avec les toutes dernières versions (BOM 2026.11.01,
core 1.19.1, lifecycle 2.11.1) a échoué à `checkDebugAarMetadata` : ces AAR déclarent
`minCompileSdk=37` (Compose UI 1.13 : 37.1). Vérifié dans les métadonnées des AAR
téléchargées : Compose UI 1.12.x → 37, 1.11.0 → 35 ; core 1.19.0 → 37, 1.18.0 → 36 ;
lifecycle-*-compose 2.11.0 → 37, 2.10.0 → 35. Les versions retenues sont les plus récentes
compatibles avec compileSdk 36 (exigence de la mission).

Licences : AGP, AndroidX, Compose, Kotlin, kotlinx : Apache-2.0 ; JUnit 4.13.2 : EPL-1.0 et
Hamcrest 1.3 : BSD-3-Clause (tests uniquement, absents de l'APK). Dépôts utilisés au build
seulement : `google()` et `mavenCentral()` (plugins compris, `FAIL_ON_PROJECT_REPOS`).

## 3. Réalisation

- **Camera2 réel** (`camera/Camera2Source.kt`, pas CameraX) : énumération de toutes les caméras,
  lecture exacte des `CameraCharacteristics` (`camera/CameraProbe.kt` : orientation, niveau
  matériel, capacités, tailles YUV_420_888 + `getOutputMinFrameDuration`, plages AE, plages
  exposition/ISO, durée d'image max, distance minimale de mise au point, focales, modes AF,
  stabilisation vidéo/OIS, NR/contours, source d'horodatage, verrous AE/AWB, régions AF, caméras
  physiques, tailles haute vitesse, clés de requête). Caméra par défaut : première caméra
  arrière de la liste offrant un mode.
- **Modes candidats** (`camera/CaptureModes.kt`) : 1280×720, 1920×1080, 3840×2160 × 30/60 i/s,
  seulement si la taille YUV est annoncée, si sa durée minimale tient dans la cadence et si une
  plage AE `[f,f]` (ou de borne haute f) existe. Défaut 1080p30. Échec de session → repli
  automatique vers le candidat plus léger, signalé (« mode X refusé… repli sur Y »).
- **Session** : aperçu TextureView (taille SurfaceTexture de même format ≤ 1080p) + ImageReader
  YUV_420_888 `maxImages = 4`, `acquireLatestImage`, file « dernière image » de longueur 1 vers
  le fil `vq-frame-proc` : une image en attente remplacée est fermée et COMPTÉE
  (`imagesDroppedLate`) ; `image.close()` en `finally` après le retour de `nativeProcessFrame`
  (tampon direct du plan Y, `rowStride`, `pixelStride`, rotation, horodatage réels). Les valeurs
  du `TotalCaptureResult` (exposition, ISO, durée d'image, `SENSOR_ROLLING_SHUTTER_SKEW`, états
  AE/AF/AWB, distance de mise au point) sont associées par `SENSOR_TIMESTAMP` (attente ≤ 10 ms,
  sinon `-1` et compteur `metaUnmatched`).
- **Réglages** : auto (AE, AF `CONTINUOUS_VIDEO`, AWB) puis, écran accroché depuis 1 s et AE/AWB
  convergés : `CONTROL_AE_LOCK`/`CONTROL_AWB_LOCK` si annoncés, verrou AF (`AF_TRIGGER_START`) ;
  écran perdu 3 s → tout relâché. Toucher l'aperçu = région AF (si `CONTROL_MAX_REGIONS_AF > 0`)
  et nouveau point. Manuel (si MANUAL_SENSOR) appliqué APRÈS mesure de l'AE : `AE_MODE_OFF`,
  exposition parmi 1/60, 1/120, 1/240, 1/480 s valides, ISO le plus bas conservant le produit
  exposition × ISO de l'AE, `SENSOR_FRAME_DURATION` cohérent ; valeurs effectives affichées.
  Stabilisation vidéo, OIS : OFF ; NR et contours : OFF sinon FAST, seulement si annoncés.
  Flash OFF ; `CONTROL_ZOOM_RATIO = 1.0` si la clé existe (aucun zoom numérique).
- **Cycle de vie** : caméra relâchée en pause et en arrière-plan (`nativePause` + `nativeFlush`),
  reprise propre ; `FLAG_KEEP_SCREEN_ON` seulement quand la capture tourne ; refus de permission
  géré (explication + lien vers les paramètres) ; toutes les E/S natives hors fil principal.
- **Interface** (Compose Material 3, sombre), rafraîchie à 5 Hz depuis `nativeSnapshotJson` ;
  aucune grandeur de réception calculée côté Kotlin hors mise en forme (le temps restant est
  octets restants / débit utile moyen natif, « indéterminée » si nul). Écrans : Accueil,
  Capture (aperçu + quadrilatère, état, FPS, conseils, fichier, progression vérifiée, carte des
  chunks ≤ 512 cellules, débits, voies B/H/V/D, caméra), confirmation explicite avant toute
  écriture (nom, taille, espace requis/libre StatFs, SHA annoncé), Fichier vérifié (SHA, export
  SAF avec relecture + SHA), Reprendre, Réglages, Diagnostics. Avertissement de scintillement au
  premier scan.
- **Stockage** : `filesDir/receiver` (privé) ; budget disque transmis à `nativeCreate` =
  min(plafond utilisateur, espace libre StatFs) ; traces JSONL opt-in dans `filesDir/diagnostics`.

## 4. Commandes exécutées et résultats

```bash
source tools/env.sh && cd apps/android
./gradlew assembleDebug            # BUILD SUCCESSFUL ; « Politique APK : OK »
./gradlew lint testDebugUnitTest assembleDebug   # BUILD SUCCESSFUL ; lint 0 erreur, 2 avertissements
```

Tests JVM (35, tous PASS) :

| Classe | Tests | Contenu |
|---|---:|---|
| `SnapshotParsingTest` | 9 | analyse de 7 JSON RÉELS du cœur natif (états SEARCHING, AWAIT_CONFIRMATION, RECEIVING, COMPLETE, liste de sessions, version, finalisation) ; `quad_display` natif = notre rotation ; conseils ; configuration JSON ; codes d'erreur |
| `OverlayGeometryTest` | 7 | rotation capteur/affichage, formule identique à `to_display` de vq-phy, inverses, recadrage centré, cohérence matrice TextureView ↔ quadrilatère pour 2 orientations capteur × 4 rotations × 3 formes de vue |
| `CameraLogicTest` | 12 | modes candidats (plages AE du S24+), repli, politique de verrous, mode manuel, file « dernière image » (y compris 10 000 images concurrentes : rien perdu, abandons comptés), association métadonnées, mesure de cadence |
| `FormatTest` | 7 | unités binaires, virgule française, ETA « indéterminée », expositions |

Provenance des JSON réels (`app/src/test/resources/native-fixtures/`) : `vorqalux
export-frames` (2 400 présentations, échelle 4, voies BHVD) d'un fichier aléatoire de 200 000
octets, rejouées par JNI dans `vq_ffi.dll` (même code Rust que `libvq_ffi.so`, compilé sur PC
dans `D:/dev/VORQALUX/.target/android`) par un petit programme Java hors dépôt ; 1 460 images
jusqu'à COMPLETE ; SHA-256 final `21b74171…6650f62a` = SHA du fichier source. Ce sont des images
rendues, pas des captures caméra.

## 5. Politique « zéro réseau » (Q33, T06)

Rapport `app/build/reports/vq/apk-policy-debug.txt` (extrait réel) :

```text
manifeste fusionné : [android.permission.CAMERA, com.vorqalux.receiver.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION]
application android:allowBackup=false
composant activity : com.vorqalux.receiver.MainActivity exported=true
composant receiver : androidx.profileinstaller.ProfileInstallReceiver exported=true
composant provider : androidx.startup.InitializationProvider exported=false
aapt2 dump permissions : [android.permission.CAMERA, com.vorqalux.receiver.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION]
lib/arm64-v8a/libvq_ffi.so : 1983288 octets, non compressée
lib/x86_64/libvq_ffi.so : 2230688 octets, non compressée
zipalign -c -P 16 -v 4 : code 0, Verification successful
```

Essai négatif (exécuté puis annulé) : ajout temporaire de
`<uses-permission android:name="android.permission.INTERNET"/>` dans un manifeste
`src/debug/AndroidManifest.xml` (fusionné comme celui d'une dépendance) →
`:app:checkDebugApkPolicy FAILED` avec « manifeste fusionné : permission interdite
android.permission.INTERNET » et « APK : permission interdite android.permission.INTERNET » ;
après suppression du fichier : « Politique APK : OK ».

Sur l'émulateur, `adb shell dumpsys package com.vorqalux.receiver | grep -i permission` :
permissions demandées `DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` (signature) et
`android.permission.CAMERA` uniquement. `aapt2 dump badging` : `uses-permission` CAMERA et
DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION seulement ; `native-code: 'arm64-v8a' 'x86_64'`.

## 6. Essais sur appareil

### Galaxy S24+ : NOT RUN

`adb devices` a montré `S24PLUS-A offline` ; `adb reconnect offline` l'a rendu `device`
quelques secondes, puis il a disparu et n'est jamais revenu (attentes répétées de 1 à 2 min au
cours de la campagne, la dernière en fin d'étape). Aucune installation sur le téléphone n'a pu
être faite. Procédure à exécuter quand il est visible (Git Bash, racine du dépôt) :

```bash
source tools/env.sh; ADB="$ANDROID_HOME/platform-tools/adb"
"$ADB" devices -l                                         # SM_S926B ... device
"$ADB" install -r releases/rx-android/0.1.0/vorqalux-receiver-0.1.0-debug.apk
"$ADB" shell pm grant com.vorqalux.receiver android.permission.CAMERA
"$ADB" logcat -c
"$ADB" shell am start -W -n com.vorqalux.receiver/.MainActivity
# Toucher « Scanner », « J'ai compris », viser n'importe quoi 30 s, puis :
"$ADB" logcat -d | grep -E " VQ |VQ-|FATAL|UnsatisfiedLinkError"
"$ADB" exec-out screencap -p > s24_capture.png
"$ADB" shell dumpsys package com.vorqalux.receiver | grep -i permission
"$ADB" shell dumpsys media.camera | grep -A3 "Active Camera Clients"
```

Attendu dans le journal `VQ` (une ligne toutes les 2 s) : `fps_traitement_5s` > 0,
`proc_ms_moy_5s`, `taille=1920x1080`, `expo_ns`, `iso`, codes de retour. À relever aussi dans
Diagnostics : mode obtenu, plage AE effective, NR/contours/OIS effectifs, cadence caméra.

Remarque : l'étape vq-ffi a laissé `/data/local/tmp/vq-ffi-m3` (≈ 165 Mo) sur le téléphone ;
non supprimé ici (pas un fichier de cette étape, téléphone absent).

### Émulateur x86_64 (AVD `osv35`, Android 15 / API 35) : PASS (test de fumée)

Lancé par `$ANDROID_HOME/emulator/emulator -avd osv35 -no-snapshot -no-audio -no-boot-anim`
(caméra arrière « emulated »), puis avec `-camera-back virtualscene` (scène 3D).

- `adb install -r` : Success ; `pm grant … CAMERA` ; `am start -W` : Status ok, démarrage à
  froid 2 672 ms.
- Journal : `libvq_ffi chargée : {"abi":1,"crate_name":"vq-ffi","version":"0.1.0",…,
  "target_arch":"x86_64","target_os":"android","build_profile":"release",…}` ;
  `nativeCreate …/files/receiver {"disk_budget_bytes":4436615168,…} -> handle 1`. Aucune ligne
  `FATAL` ni `UnsatisfiedLinkError` (journal complet de l'essai final : 0 occurrence).
- Images réellement traitées (lignes `VQ` réelles, essai final) :

```text
état=SEARCHING images_traitées=737 verrouillées=0 fps_traitement_5s=29,8 fps_capteur_5s=30,0
proc_ms_moy_5s=3,46 proc_ms_max=43,34 taille=1280x720 rot=90 expo_ns=10000000 iso=200 |
app: images=737 abandonnées_retard=0 soumises=737 fps_caméra=30,0 jni_ms=14,87 codes={OK=737}
```

  Mode obtenu : 1280×720 à 30 i/s (seul mode candidat annoncé par la caméra émulée : YUV
  1856×1392, 1280×720, … ≤ 30 i/s ; plages AE [15,15] [5,30] [15,30] [30,30]).
  Démodulation native 3–5 ms/image en moyenne sur 5 s (x86_64 émulé, aucun écran à trouver) ;
  pendant un essai, 48 images abandonnées par la file « dernière image » ont été comptées lors
  d'un pic à 259,8 ms (hôte chargé).
- Pause : `dumpsys media.camera` montre la déconnexion du client `com.vorqalux.receiver` ;
  Reprendre : reconnexion. Arrière-plan (HOME) : « Active Camera Clients: [] » ; retour : caméra
  rouverte, `KEEP_SCREEN_ON` présent sur la fenêtre de capture.
- Orientation : scène virtuelle droite en portrait (rotation passée au natif 90°) et après
  rotation physique de l'appareil virtuel (`adb emu rotate`, rotation passée 180°), aperçu
  droit et non déformé (captures ci-dessous). L'écran émetteur n'a pas pu être placé dans la
  scène virtuelle (pas de commande console pour la vidéo du téléviseur ni pour déplacer la
  caméra) : **quadrilatère superposé et confirmation de manifeste non vus sur appareil**
  (validés seulement par les tests JVM sur JSON réels et la géométrie).
- Fin de réception et export : une session complète produite sur PC par le cœur natif (même
  format de magasin) a été copiée dans le stockage privé de l'application de l'émulateur
  (`run-as`, essai uniquement). « Reprendre » l'a listée (195 Kio, 100 %, 1/1 chunk, fichier
  vérifié) ; « Ouvrir / enregistrer » → écran Fichier vérifié → SAF (Downloads) : journal
  `export : 200000 octets, source 21b74171…, relu 21b74171…, vérifié true` ; `sha256sum` sur
  l'appareil : `21b74171c5d13ad9128ec5ef970e5de3eafc5e53b18cde8ccaed4b096650f62a`. Suppression de
  la session ensuite : répertoire `files/receiver/sessions` vide.

Captures conservées (`research/reports/img/`, émulateur) :

| Fichier | Écran |
|---|---|
| `m3_android_accueil.png` | accueil |
| `m3_android_scintillement.png` | avertissement de scintillement |
| `m3_android_capture_emulee.png`, `m3_android_capture_panneau.png` | capture (caméra émulée), panneau voies/caméra |
| `m3_android_capture_scene_portrait.png`, `m3_android_capture_scene_paysage.png` | scène virtuelle, portrait et paysage |
| `m3_android_pause.png` | pause, caméra relâchée |
| `m3_android_diagnostics_mode.png`, `m3_android_diagnostics_camera.png` | mode réellement obtenu, capacités caméra |
| `m3_android_reglages_1.png`, `m3_android_reglages_2.png` | réglages |
| `m3_android_reprendre.png` | sessions persistées |
| `m3_android_fichier_verifie.png` | fichier vérifié, copie SAF relue et vérifiée |

Défauts d'interface vus sur captures et corrigés pendant l'étape : titre noir sur fond sombre
(couleur de contenu absente → `Surface` racine) ; icônes de barre d'état sombres
(`SystemBarStyle.dark`) ; boutons tonals violets (palette) ; aperçu débordant sous la barre
d'état (`clipToBounds`) ; libellés collés aux valeurs ; FPS figé affiché en pause ; exposition
minimale « 0,00 ms » (affichage en µs) ; « temps actif 0 s » sur une session rouverte déjà
complète (masqué).

## 7. Limites

- Aucune mesure sur le S24+ (NOT RUN) ; aucune réception d'un écran réel ; quadrilatère et
  boîte de confirmation non observés sur appareil.
- Boucle adaptative DOSSIER §10.2 non implémentée : Turbo = mode annoncé le plus lourd
  (pixels × cadence), Stable = 1080p30 et 1 thread de décodage ; pas de comparaison de candidats
  par octets utiles/s.
- Seuils de conseils (3 et 5 px par macro-cellule, CRC B < 30 %) non calibrés.
- Orientation : formule de rotation de l'aperçu TextureView valable pour un appareil dont
  l'orientation naturelle est portrait (téléphones) ; caméra avant (miroir) non essayée.
- Pas d'usage des caméras physiques d'une caméra logique ni des sessions haute vitesse.
- Les `.so` intégrées sont celles livrées par l'étape vq-ffi ; une correction ultérieure des
  crates cœur exige de les régénérer (`./gradlew assembleDebug -Pvq.buildNative=true`).

## 8. Protocole manuel du transfert physique (NOT RUN, à faire avec l'utilisateur)

Matériel : PC Windows avec `releases/tx-windows/0.1.0/vorqalux-tx.exe`, Galaxy S24+ avec l'APK
installée (§6). Wi-Fi/Bluetooth/données mobiles du téléphone COUPÉS (mode avion, caméra
autorisée) pour la qualification Q33 ; câble USB débranché pendant la réception ou utilisé
seulement pour `adb logcat`.

### 8.1 Préparer les fichiers (PC, Git Bash)

```bash
mkdir -p D:/dev/VORQALUX/work/m3phys && cd D:/dev/VORQALUX/work/m3phys
head -c 1048576   /dev/urandom > test-1MiB.bin
head -c 104857600 /dev/urandom > test-100MiB.bin
sha256sum test-1MiB.bin test-100MiB.bin | tee attendu.sha256
D:/dev/VORQALUX/.target/android/release/vorqalux.exe inspect test-1MiB.bin     # C=4, durées théoriques
```

Bornes théoriques (`vorqalux inspect`, 60 Hz, sans perte, PAS des mesures) : 1 Mio : cycle
243 s en voie B, 122 s par voie H/V/D ; 100 Mio (C = 400) : 24 330 s en voie B, 12 165 s par
voie de détail ; avec les quatre voies et aucune perte, au mieux ≈ 45–50 min.

### 8.2 Essai 1 Mio

1. PC : `vorqalux-tx.exe displays` ; puis
   `vorqalux-tx.exe send test-1MiB.bin --display N --lanes bhvd --report tx-1MiB.json`
   (écran 1920×1080 externe ou interne ; HDR désactivé ; luminosité moyenne).
2. Téléphone : Réglages → mode Auto, 1920×1080 à 30 i/s, traces JSONL activées. Accueil →
   Scanner → cadrer l'écran entier à 0,3–0,6 m (quadrilatère vert, macro-cellule ≥ 5 px).
   Relever : temps d'accrochage, voies actives, FPS capteur/traitement, démodulation ms.
3. Au manifeste : vérifier nom `test-1MiB.bin`, taille 1 048 576 octets, SHA annoncé = ligne de
   `attendu.sha256` → Accepter.
4. Interruption : à ≈ 50 % vérifiés, appuyer sur Pause 30 s (caméra relâchée), Reprendre ;
   puis à ≈ 75 %, quitter l'application (bouton Quitter, puis balayer l'application des
   récents), relancer → Reprendre → la session listée affiche le même pourcentage → la
   réception continue quand le manifeste réapparaît.
5. À « Fichier vérifié » : comparer le SHA affiché à `attendu.sha256`, Enregistrer… dans
   Téléchargements, attendre « Copie vérifiée ». Vérification indépendante :
   `adb shell sha256sum /sdcard/Download/test-1MiB.bin`.
6. Relever : temps actif, débit utile moyen, temps mur, images abandonnées (app/natif),
   statut thermique ; exporter la trace JSONL (Réglages → Traces → Exporter) ; arrêter
   l'émetteur (Échap) et conserver `tx-1MiB.json`.

### 8.3 Essai 100 Mio

Même procédure avec `test-100MiB.bin`, trépied recommandé, alimentation branchée (le câble ne
transporte aucune donnée de session). Interruptions : (a) Pause 2 min à ≈ 20 % ; (b) retour à
l'accueil + écran du téléphone éteint 5 min à ≈ 50 % ; (c) arrêt forcé
(`adb shell am force-stop com.vorqalux.receiver`, ou balayage des récents) à ≈ 80 %, relance,
Reprendre. Critères : aucun chunk vérifié perdu à chaque reprise (comparer « Chunks
vérifiés »), SHA final identique à `attendu.sha256`, copie SAF vérifiée. Consigner médiane du
débit utile, durée de la traîne 95 → 100 %, température (statut thermique), images
abandonnées, et tous les échecs.

## Addendum du 2026-12-02 (vérification indépendante après le lot)

Les `libvq_ffi.so` de `crates/ffi/jniLibs/` dataient de 14 h 58, avant la fin des correctifs de
`vq-phy` (15 h 04). Elles ont été régénérées par `tools/build-android-libs.sh` depuis l'arbre
final (arm64 1989256 octets, sha256 `1e408a0f3bfcf50989da50214b4fa936ea9d8b376fdbf1a90e702779a5bd2452` ;
x86_64 2237272 octets, sha256 `ab8e4bc8fe825aae02e72260c03d79356a508ea2e1d052afbf96a431a66b0b36`), puis
l'APK reconstruite par `./gradlew lint testDebugUnitTest assembleDebug checkDebugApkPolicy` :
BUILD SUCCESSFUL, 35 tests JVM, 0 échec, politique APK OK (permissions : CAMERA et la
permission interne d'androidx.core, rien d'autre). L'APK livrée est cette reconstruction :
18899764 octets, sha256 `69fd3aeabd8b31c1e6c9798e5a5cecf515a7a04d6a170369cf27856dd62e741e`. Les valeurs de taille et d'empreinte citées
plus haut décrivent la construction précédente. Les essais sur émulateur décrits plus haut ont
été faits avec la construction précédente et n'ont pas été rejoués sur celle-ci.

