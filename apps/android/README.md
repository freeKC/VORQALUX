# VORQALUX Receiver (Android)

Récepteur optique unidirectionnel : la caméra lit l'écran de l'émetteur `vorqalux-tx`. Aucune
permission réseau, aucun canal retour : l'émetteur ne sait jamais ce que ce téléphone a reçu.

- `applicationId` `com.vorqalux.receiver`, minSdk 26, compileSdk/targetSdk 36, ABI `arm64-v8a`
  (téléphones) et `x86_64` (émulateur).
- Kotlin (Kotlin intégré à AGP 9), Jetpack Compose Material 3 (thème sombre), Camera2 réel
  (`camera/Camera2Source.kt`), cœur natif Rust `libvq_ffi.so` (crate `crates/ffi`) via JNI.

## Versions épinglées (`gradle/libs.versions.toml`)

| Élément | Version |
|---|---|
| Gradle (wrapper, SHA-256 de la distribution vérifié) | 9.9.3 |
| Android Gradle Plugin | 9.5.3 |
| Kotlin (KGP aligné par les plugins compose/serialization) | 2.4.21 |
| Compose BOM | 2026.06.01 (Compose UI 1.11.4) |
| activity-compose / core-ktx / lifecycle | 1.13.0 / 1.18.0 / 2.10.0 |
| kotlinx-serialization-json / kotlinx-coroutines | 1.13.0 / 1.11.0 |
| JUnit (tests JVM) | 4.13.2 |

Les versions plus récentes d'AndroidX (Compose UI ≥ 1.12, core 1.19, lifecycle 2.11) exigent
compileSdk 37 (métadonnées AAR `minCompileSdk`) : elles sont volontairement écartées tant que
compileSdk reste 36.

## Construire

```bash
source tools/env.sh                       # JDK 17, ANDROID_HOME, GRADLE_USER_HOME sur D:
cd apps/android
./gradlew assembleDebug                   # APK debug signée avec la clé de débogage locale
./gradlew testDebugUnitTest               # tests JVM (logique pure + JSON natifs réels)
./gradlew lint                            # lint (variante debug)
./gradlew checkDebugApkPolicy             # contrôle permissions / allowBackup / alignement 16 Kio
```

APK : `app/build/outputs/apk/debug/app-debug.apk`.

### Bibliothèques natives

La tâche `syncVqNativeLibs` copie `crates/ffi/jniLibs/<abi>/libvq_ffi.so` dans un répertoire
généré, ajouté aux `jniLibs` de chaque variante, après contrôle : ELF64 de la bonne architecture,
chaque segment `PT_LOAD` aligné sur au moins 16 Kio. Pour les recompiler d'abord (appelle
`tools/build-android-libs.sh`, qui écrit dans `crates/ffi/jniLibs/`) :

```bash
./gradlew assembleDebug -Pvq.buildNative=true
```

Empaquetage : `packaging.jniLibs.useLegacyPackaging = false` → `.so` non compressées, alignées
pour des pages de 16 Kio dans l'APK (vérifié par `zipalign -c -P 16 -v 4`).

### Politique « zéro réseau »

`check<Variante>ApkPolicy` s'exécute après chaque `assemble<Variante>` (et dans `check`). Il
analyse le manifeste FUSIONNÉ et l'APK final (`aapt2 dump permissions`) et échoue si une
permission hors liste blanche apparaît (INTERNET, ACCESS_NETWORK_STATE, Wi-Fi, Bluetooth,
RECORD_AUDIO… — y compris si une dépendance l'ajoute par fusion), si `allowBackup` n'est pas
`false`, si `libvq_ffi.so` manque ou est compressée, ou si l'APK n'est pas aligné 16 Kio.
Rapport : `app/build/reports/vq/apk-policy-<variante>.txt`. Liste blanche : `CAMERA` et
`com.vorqalux.receiver.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` (niveau signature, ajoutée par
androidx.core).

## Organisation du code

| Fichier | Rôle |
|---|---|
| `core/NativeCore.kt` | copie exacte du contrat JNI `crates/ffi/kotlin/NativeCore.kt` |
| `core/Snapshot.kt` | modèle de l'instantané JSON natif (aucune valeur calculée) |
| `core/Format.kt`, `core/NativeSupport.kt` | mise en forme (unités binaires), erreurs natives, configuration, conseils de cadrage |
| `camera/CameraProbe.kt` | lecture exacte de `CameraCharacteristics` |
| `camera/CaptureModes.kt` | modes candidats issus des combinaisons annoncées (720p/1080p/2160p × 30/60) |
| `camera/ControlPolicy.kt` | verrous AE/AWB/AF après accrochage, calculs du mode manuel |
| `camera/ExposureCap.kt` | plafonnement de la pose des modes automatiques (mesure AE, pose/ISO manuels, régulation sur la luminance du plan Y) |
| `camera/FramePlumbing.kt` | file « dernière image » comptée, association métadonnées ↔ image |
| `camera/Camera2Source.kt` | session Camera2 (aperçu TextureView + ImageReader YUV_420_888) |
| `engine/ReceiverEngine.kt` | propriétaire du handle natif, appels disque hors fil principal |
| `engine/FrameDumps.kt` | enregistreur d'images caméra (opt-in) : réglages, dossiers `diagnostics/frames/<horodatage>/`, suppression |
| `engine/Export.kt` | export SAF en continu avec SHA-256 et relecture |
| `ui/*` | Compose : accueil, capture, fin, reprise, réglages, diagnostics ; géométrie de l'overlay |
| `core/FastModels.kt`, `core/FastDisplay.kt` | mode rapide FF1 : instantané de `nativeFastSnapshotJson`, bilan de finalisation, configuration, état de l'appareil, libellés |
| `camera/FastCameraPlan.kt`, `camera/FastCamera.kt` | caméra FF1 : 3840 × 2160 à 30 i/s, pose et ISO fixés, verrous AF/AWB (réglages du labo), fil des images sans attente |
| `engine/FastEngine.kt`, `engine/DeviceMetrics.kt` | session native rapide, fermeture sur un fil de fond (`NativeCloser`) ; relevé à 1 Hz (chauffe, batterie et branchement `EXTRA_PLUGGED`, énergie CALCUL sur les seuls intervalles débranchés, mémoire, CPU par fil) et trace JSONL de mesure |
| `ui/FastViewModel.kt`, `ui/FastScreen.kt` | écran « Rapide (FF1) » : réglages, capture, fin (SHA-256 relu), magasin `files/receiver-ff1` |
| `src/debug/…/bench/*` | banc de rejeu FF1 piloté par adb (DÉBOGAGE seulement, absent de l'APK de publication) : `tools/ff1_rx_phone.sh` |

Mode rapide FF1 et banc de rejeu : `docs/reports/FF1_L8_android.md` (essai du script contre un
faux adb : `bash apps/android/tools/test_ff1_rx_phone.sh`).

Rapports : `docs/reports/M3_android.md`, `docs/reports/M4_recepteur_exposition.md` (pose plafonnée,
compteurs par tuile, images de diagnostic ; rapatriement : `tools/pull-frames.sh`). Paquet livré : `releases/rx-android/0.1.0/`.
