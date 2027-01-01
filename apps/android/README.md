# VORQALUX Receiver (Android)

Récepteur optique unidirectionnel : la caméra lit l'écran de l'émetteur (application Windows
`vorqalux`, binaire nommé `vorqalux-tx` avant IND-I2-13). Aucune
permission réseau, aucun canal retour : l'émetteur ne sait jamais ce que ce téléphone a reçu.

- `applicationId` `com.vorqalux.app` (`com.vorqalux.receiver` jusqu'au renommage IND-I2-13 du
  2026-12-13 ; le `namespace` et les paquets Kotlin restent `com.vorqalux.receiver`, dont dépendent
  les symboles JNI). Construction de débogage : `com.vorqalux.app.debug`, nommée « VORQALUX
  debug », installée à côté de la version publiée sans la désinstaller (depuis le 2026-12-20 ;
  scripts adb de `research/tools`, `tools/pull-frames.sh` et `apps/android/tools` alignés,
  `VORQALUX_ANDROID_PKG` pour un autre identifiant). minSdk 26, compileSdk/targetSdk 36, ABI `arm64-v8a`
  (téléphones) et `x86_64` (émulateur).
- Kotlin (Kotlin intégré à AGP 9), Jetpack Compose Material 3 (thème sombre), Camera2 réel
  (`camera/Camera2Source.kt`). Réception FF1 et émission par le SDK Kotlin public `com.vorqalux.sdk` (module
  `:sdk`, `libvorqalux_rx.so` et `libvorqalux_tx.so`) depuis la révision `db0442a0` (2026-12-31, MIG-10f) ; la
  version publiée, 0.3.5, emploie encore ses ponts internes. L'ancien pont `libvq_ffi.so` (crate `crates/ffi`) reste pour
  le profil P0 et pour les outils de débogage.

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
./gradlew :app:assembleDebug              # APK debug signée avec la clé de débogage locale
./gradlew testDebugUnitTest               # tests JVM (logique pure + JSON natifs réels)
./gradlew lint                            # lint (variante debug)
./gradlew checkDebugApkPolicy             # contrôle permissions / allowBackup / alignement 16 Kio
```

APK : `app/build/outputs/apk/debug/app-debug.apk`.

L'application dépend du SDK Kotlin (module `:sdk`), qui demande ses propres bibliothèques natives
(`tools/build-android-sdk-libs.sh`, voir `sdk/README.md`). Sans le préfixe `:app:`, `assembleDebug` construit
aussi son AAR.

`SdkLoopbackTest` joue le parcours de l'application (réglages d'envoi, réception, consentement, reprise, lien) sur les
vraies bibliothèques du SDK de la machine hôte, images remises en mémoire ; sans `VQ_SDK_NATIVE_DIR`, il est ignoré
(l'étape `app_jvm` de `tools/ci.sh` lance tous ces essais et refuse un résultat ignoré) :

```bash
cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx --offline
VQ_SDK_NATIVE_DIR=$CARGO_TARGET_DIR/debug ./gradlew --offline :app:testDebugUnitTest
```

### Bibliothèques natives

Celles du SDK viennent du module `:sdk`, qui les contrôle (`syncVqSdkNativeLibs`). Pour l'ancien pont, la tâche
`syncVqNativeLibs` copie `crates/ffi/jniLibs/<abi>/libvq_ffi.so` dans un répertoire
généré, ajouté aux `jniLibs` de chaque variante, après contrôle : ELF64 de la bonne architecture,
chaque segment `PT_LOAD` aligné sur au moins 16 Kio. Pour les recompiler d'abord (appelle
`tools/build-android-libs.sh`, qui écrit dans `crates/ffi/jniLibs/`) :

```bash
./gradlew :app:assembleDebug -Pvq.buildNative=true
```

Empaquetage : `packaging.jniLibs.useLegacyPackaging = false` → `.so` non compressées, alignées
pour des pages de 16 Kio dans l'APK (vérifié par `zipalign -c -P 16 -v 4`).

### Politique « zéro réseau »

`check<Variante>ApkPolicy` s'exécute après chaque `assemble<Variante>` (et dans `check`). Il
analyse le manifeste FUSIONNÉ et l'APK final (`aapt2 dump permissions`) et échoue si une
permission hors liste blanche apparaît (INTERNET, ACCESS_NETWORK_STATE, Wi-Fi, Bluetooth,
RECORD_AUDIO… : y compris si une dépendance l'ajoute par fusion), si `allowBackup` n'est pas
`false`, si `libvq_ffi.so`, `libvorqalux_rx.so` ou `libvorqalux_tx.so` manque ou est compressée, si un avis de licence
manque dans `assets/licenses/`, ou si l'APK n'est pas aligné 16 Kio.
Rapport : `app/build/reports/vq/apk-policy-<variante>.txt`. Liste blanche : `CAMERA` et
`com.vorqalux.app.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` (identifiant de l'application suivi du
suffixe, niveau signature, ajoutée par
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
| `core/FastModels.kt`, `core/FastDisplay.kt` | mode rapide FF1 : instantané JSON (`snapshotJson` du SDK), bilan de finalisation, configuration, état de l'appareil, libellés |
| `camera/FastCameraPlan.kt`, `camera/FastCamera.kt` | caméra FF1 : 3840 × 2160 à 30 i/s, pose et ISO fixés, verrous AF/AWB (réglages du labo), fil des images sans attente |
| `engine/FastSession.kt`, `engine/BridgeFastEngine.kt` | ce que le relevé lit d'une session ; session par l'ancien pont, outils de débogage seulement |
| `engine/FastEngine.kt`, `engine/DeviceMetrics.kt` | session rapide par le récepteur du SDK (`VorqaluxReceiver`), fermeture sur un fil de fond (`NativeCloser`) ; relevé à 1 Hz (chauffe, batterie et branchement `EXTRA_PLUGGED`, énergie CALCUL sur les seuls intervalles débranchés, mémoire, CPU par fil) et trace JSONL de mesure |
| `ui/FastViewModel.kt`, `ui/FastScreen.kt` | écran « Rapide (FF1) » : réglages, capture, fin (SHA-256 relu), magasin `files/receiver-ff1` |
| `src/debug/…/bench/*` | banc de rejeu FF1 piloté par adb (DÉBOGAGE seulement, absent de l'APK de publication) : `research/tools/ff1_rx_phone.sh` |
| `ui/DeliveredContent.kt`, `ui/DeliveredBody.kt`, `ui/DeliveredActions.kt` | texte ou lien reçu (ADR 0019) : réponse de `DeliveredContent.classify` du SDK (règle du cœur), garde « seulement après le SHA-256 relu », contenu de l'écran de fin, gestes (« Copier », « Partager », « Ouvrir le lien » revalidé par le cœur, « Copier l'adresse ») appelés seulement dans des `onClick`, effets du système injectés |
| `start/PlainText.kt`, `start/UiLanguage.kt`, `res/values{,-en,-fr}/strings.xml` | textes du parcours grand public en français et en anglais (IND-I2-26) : `tr(français, anglais)` pour chaque texte, langue du système relue au début de `onCreate` de chaque activité (français pour un téléphone en français, anglais sinon) ; libellé de la feuille de partage en ressources, anglais en repli ; essais `PlainTextTest`, `UiLanguageTest`. « Détails » et Outils experts restent en français |
| `src/debug/…/preview/DeliveredPreviewActivity.kt`, `tools/test_delivered_preview.py` | aperçu de l'écran de fin d'un texte ou d'un lien sur émulateur, contenu donné par adb et reconnu par la vraie bibliothèque, gestes journalisés (DÉBOGAGE seulement) ; essai d'interface par adb : rien avant le toucher, un seul geste après |

Mode rapide FF1 et banc de rejeu : `research/reports/FF1_L8_android.md` (essai du script contre un
faux adb : `bash apps/android/tools/test_ff1_rx_phone.sh`).

## Émission par l'écran (« Envoyer », EXPÉRIMENTALE)

Accueil (`start/HomeActivity.kt`, lanceur) : « Envoyer », « Recevoir » (le récepteur existant,
`MainActivity`, inchangé, qui n'est plus le lanceur) et « Mode avancé » (réglages d'émission).
« Envoyer » (`tx/SendActivity.kt`) : fichier choisi par le sélecteur du système (aucune
permission de stockage), copié dans `files/tx/source/`, préparé par l'émetteur du SDK
(`VorqaluxSender`, `libvorqalux_tx.so`), trame prévue affichée AVANT le démarrage (prévisualisation native :
dimensions, module, programme, états par seconde, débit brut calculé, replis), avertissement de
scintillement à valider, puis écran d'émission en PAYSAGE (portrait en mode avancé) SOUS
L'HABILLAGE : barre d'application (rail du côté de l'encoche, bouton « Arrêter » toujours
visible), barre de navigation du système laissée en place, barre d'état masquée ; la trame
occupe une zone de taille FIXE calculée une fois au démarrage (pixels physiques : barres
visibles, encoche, coins arrondis, barre d'application, marge, `tx/TxZone.kt`) ; dans cette zone,
trame, origine, module et au besoin programme sont décidés par la règle PARTAGÉE de la façade
(`vorqalux_tx::runtime::surface::fit_surface`, la même que la fenêtre de l'application
Windows). Mode avancé : plein écran sans habillage (barres masquées), par la même règle.
Luminosité de la fenêtre au maximum, écran allumé, mode d'affichage de même résolution à la
fréquence la plus haute demandé puis relu, cadence MESURÉE sur ~1 s de synchronisations
verticales, durée d'état en TEMPS (50 ms par défaut), trame en pixels physiques exacts (refus si
la surface n'a pas la taille du mode ou si la résolution d'écran est réduite, sauf option d'essai
du mode avancé). Défauts : émission pour une webcam (programme `c2:3x4,c2:2x3,c4:3x4,c6:0x5`,
celui de la référence `c2:3x4,c2:2x3,c4:3x4,c8:0x5` avec c6:0 à la place de c8:0 depuis la
séance du 2026-12-13, module 20 demandé, en boucle). Le bouton « Arrêter », tout appui,
la touche retour, la mise en arrière-plan, la perte du focus, l'extinction ou un changement de
taille ou d'orientation de la fenêtre (écran partagé, pliage) arrêtent l'émission immédiatement
(image fixe sombre). Journal `vorqalux-ff1-txlog-1` et bilan dans `files/tx/journaux/`,
exportables.

| Fichier | Rôle |
|---|---|
| `tx/TxLibrary.kt` | chargement de la bibliothèque d'émission du SDK, horloge ancrée sur `System.nanoTime` |
| `tx/TxPresenter.kt` | présentation : `SurfaceView`, `lockHardwareCanvas` à chaque rafraîchissement, `Choreographer` sur un fil dédié, fil de travail pour l'état suivant |
| `tx/TxCadence.kt`, `tx/TxFrame.kt`, `tx/TxZone.kt`, `tx/TxFlow.kt`, `tx/TxReport.kt`, `tx/TxSettings.kt` | logique pure testée en JVM (`TxLogicTest`, `TxZoneTest`) : cadence, tenue, mode, zone sous l'habillage, états, arrêts, JSON |
| `tx/SendViewModel.kt`, `tx/SendScreens.kt`, `start/*` | écrans (kit graphique `assets/`) |

L'ancien pont d'émission `libvq_ffi_tx.so` (crate `crates/ffi-tx`, `tools/build-android-tx-libs.sh`) n'est plus embarqué ;
c'est celui de la version publiée 0.3.5. L'émission par le SDK a été essayée le
2027-01-01 sur un Galaxy S24+ : un fichier de 1 Mio, reçu dans un navigateur sur un PC avec sa webcam, d'après l'opérateur
(aucun journal de cette réception, SHA-256 non relevé, enregistrement du fichier non vérifié).

## Acquisition multicapteur (expérimentale, MS2)

**Incident du 2026-12-09 (S24+, essai « mixte »)** : trois flux physiques en 960 × 720, PRIVATE
par ImageReader pour s0 et s2 et YUV pour s1, sans use case : le TÉLÉPHONE A REDÉMARRÉ dans la
seconde suivant la requête répétée (isSessionConfigurationSupported vrai ; chargeur : RESET
CAUSE WATCHDOG RESET, pilote du capteur `[S5KGN3_P] … [ERR] NDONE` à la 13e image). L'essai
précédent, use cases distincts imposés (« trio-uc »), avait rendu le téléobjectif muet (4
redémarrages de la caméra puis repli). Cause exacte non établie. Désormais, le format PRIVATE
par ImageReader et les use cases imposés sont REFUSÉS par défaut (activité et script) ; seuls
`--ez vq_risque_redemarrage true` / `--risque-redemarrage` les lancent, délibérément ; ils ne
font plus partie des campagnes.

Directive : `docs/DIRECTIVE_2026-12-09_rx_multicapteur.md`. Code : `camera/multi/` (découverte,
plan, chien de garde et supervision en logique pure testée en JVM ; source Camera2 : UNE caméra
logique, un flux YUV_420_888 ou PRIVATE par capteur physique, plan Y remis sans copie au
`SensorFrameSink`). Aucun identifiant de caméra n'est codé : les sources sont numérotées par
focale croissante dans le groupe logique découvert (`s0`, `s1`, …). Le parcours de l'application
et le mode monocaméra ne changent pas ; l'essai est une activité de DÉBOGAGE
(`src/debug/…/multicam/`), lancée par adb, qui écrit `vq-multicam/<id>/` (decouverte.json,
trace.jsonl à 1 Hz, rapport.json) dans le stockage propre de l'application.

```bash
adb install -r -g app/build/outputs/apk/debug/app-debug.apk   # -g : CAMERA accordée (sinon refus immédiat) ; com.vorqalux.app.debug
adb shell am start -S -W -n com.vorqalux.app.debug/com.vorqalux.receiver.multicam.MultiCamActivity --ez vq_decouverte true --es vq_id d1
adb shell am start -S -W -n com.vorqalux.app.debug/com.vorqalux.receiver.multicam.MultiCamActivity \
    --es vq_capteurs 0,1,2 --es vq_tailles 960x720 --es vq_uc distincts --ei vq_secondes 60 --es vq_id trio-uc
adb logcat -s VQ-MC          # une ligne par seconde : i/s, abandons, état, décalages entre capteurs
```

Extras : `vq_capteurs` (tous, natif, 0,1,2…), `vq_tailles` (une ou une par capteur),
`vq_formats` (yuv, prive), `vq_uc` (aucun, distincts, 1,3,5), `vq_fps`, `vq_gabarit`
(apercu, video), `vq_reglages` manuel avec `vq_pose_us` et `vq_iso`, `vq_groupe`, `vq_secondes`,
`vq_seuil_ms` (chien de garde, 3 000), `vq_panne` (toutes@20 ; source1@20+5 ; puits@15+10),
`vq_panne_persistante`, `vq_pause` (15+5), `vq_id`. Verdict du rapport : `etat` « termine »
(plan tenu), « degrade » (un capteur abandonné en route : `ok` faux) ou « echec » (permission
absente, combinaison refusée, abandon).

Décodage (MS3, `engine/NativeMultiSink.kt`) : `--ez vq_decodage true` remet les images à UNE
session rapide native multi-sources (ABI 2.1, `abi_minor` ≥ 1 exigé ; source sK = source native
K ; la source native 0 créée d'office est arrêtée si s0 n'est pas choisi), consentement
automatique « first » (filtre `vq_empreinte_attendue`), défauts de caméra du mode rapide (pose
8 ms, ISO 110, gabarit vidéo) et 1920 × 1080 ; extras `vq_fils` (FRONT,LDPC par source),
`vq_budget_fils`, `vq_egaliseur`, `vq_config`, `vq_arret_fichier`, `vq_trace_native`. Statistiques
à 1 Hz et bilan recopiés des sections `sources` et `fusion` de l'instantané natif. Comparaison :
`research/tools/mc_rx_phone.sh campagne-decodage --empreinte SHA256 [--secondes 120] [--tailles 1920x1080]`
(natif au début et à la fin, natif à fils élargis et en 3840 × 2160, attente thermique avant
chaque essai, `--ordre-inverse`).

Protocole de mesure (avec décodage) : une session native de VISÉE jetable (consentement manuel,
veille coupée, magasin effacé) lit le bandeau ; après `vq_visee_s` (2) secondes consécutives où la
source `vq_visee_source` (principal par défaut) voit le bandeau (au moins la moitié des images
traitées par le front, vérifié toutes les 250 ms), elle est fermée et la session de MESURE est
créée NEUVE, caméra non rouverte : l'ORIGINE du chronomètre est sa création, aucun symbole n'est
reçu avant (la bascule et les images refusées pendant celle-ci sont tracées). Avant le départ,
l'écran affiche en grand « VISEZ L'ÉCRAN » et le compte à rebours ; sans visée stable en
`vq_visee_max_s` (60) s : échec « jamais visé ». Bip au départ et double bip à la fin (`vq_bip`).
Section `visee` du rapport : attente de visée, temps visé de la source de visée, pertes de visée
(images traitées sans bandeau) et gels (aucune image traitée) à part, temps jusqu'au fichier et
premier bloc jusqu'au fichier depuis l'origine, octets prouvés chaque seconde, débit et états par
seconde au temps visé ; le temps visé natif (union des sources) n'est pas employé. `vq_libelle` :
nom affiché en grand ; `vq_apercu visee` : vignette de la seule source de visée ; « VEILLE » sur la
vignette d'une source mise en veille par le natif. `vq_horodatage` : `image` (défaut) ou `physique`
(option : SENSOR_TIMESTAMP du capteur, exact ou estimé par l'écart du résultat précédent du même
capteur) ; l'écart physique − image est toujours tracé ; numérotation des captures sur
l'horodatage de l'image. Comparaison préparée : `research/tools/mc_rx_phone.sh comparaison --empreinte
SHA256 [--configs s1,s0s1,trio] [--repetitions 2] [--pause-entre 20] [--secondes 40] [--octets-a
20]` (`vq_comparaison` : répétitions en nombre PAIR, ordre A B C C B A, source de visée exemptée de
veille ou essai refusé, enregistrement brut refusé ; annonce et pause avant chaque essai, attente
thermique ; `bilan_comparaison.txt` : essais, réussis, échecs, dégradés et sans mesure à part,
temps jusqu'au fichier des réussis, octets prouvés à durée fixe pour tous les essais mesurés).

Enregistrement brut pour rejeu hors ligne : `vq_brut true` (`--brut`), `vq_brut_s` (20),
`vq_brut_source` : plan Y complet d'UNE source, en plus du décodage, à partir du départ réel, au
format `vqlab-capture-1` (`vq-multicam/<id>/brut/` : `luma.raw`, `frames.jsonl`, `meta.json` écrit
en dernier) ; file bornée, images abandonnées par l'enregistreur comptées, jamais d'attente sur le
fil des images ; refusé avant la caméra si l'espace libre ne garde pas 2 Gio de réserve.
`research/tools/mc_rx_phone.sh brut ID` rapatrie, vérifie la taille, puis efface du téléphone ; rejeu :
`vorqalux-lab fast-decode` sur le dossier.
Campagne pilotée :
`research/tools/mc_rx_phone.sh campagne [--secondes N] [--avec-pannes]` (numéro de série remplacé par
S24PLUS-A ; essai du script contre un faux adb : `bash apps/android/tools/test_mc_rx_phone.sh`).

Rapports : `research/reports/M3_android.md`, `research/reports/M4_recepteur_exposition.md` (pose plafonnée,
compteurs par tuile, images de diagnostic ; rapatriement : `tools/pull-frames.sh`). Paquet livré : `releases/rx-android/0.1.0/`.
