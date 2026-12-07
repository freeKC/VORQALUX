# Note de lecture : caractéristiques d'une caméra Android (Camera2)

- Titres et adresses (référence de l'API Android) :
  - « CameraCharacteristics » :
    https://developer.android.com/reference/android/hardware/camera2/CameraCharacteristics
  - « CameraMetadata » (valeurs des constantes) :
    https://developer.android.com/reference/android/hardware/camera2/CameraMetadata
  - « CaptureRequest » (champs d'une requête de capture) :
    https://developer.android.com/reference/android/hardware/camera2/CaptureRequest
- Date de lecture : 2026-12-07. **Lecture partielle** : `CameraCharacteristics`, les 100 000
  premiers caractères (tableau de synthèse) sur environ 240 000 ; `CameraMetadata`, le tableau de
  synthèse et le détail des constantes `LENS_INFO_FOCUS_DISTANCE_CALIBRATION_*` ; `CaptureRequest`,
  le tableau de synthèse (ligne `LENS_FOCUS_DISTANCE`), pas le détail du champ.
- Nature : documentation officielle de l'éditeur du système.

## Points lus

- `SENSOR_INFO_PHYSICAL_SIZE` : « The physical dimensions of the full pixel array. »
- `SENSOR_INFO_TIMESTAMP_SOURCE` : `REALTIME`, « Timestamps from android.sensor.timestamp are in
  the same timebase as SystemClock.elapsedRealtimeNanos(), and they can be compared to other
  timestamps using that base » ; `UNKNOWN`, horodatages « in nanoseconds and monotonic, but can not
  be compared to timestamps from other subsystems ».
- `LENS_INFO_FOCUS_DISTANCE_CALIBRATION` : `UNCALIBRATED` (« The lens focus distance is not
  accurate, and the units used for android.lens.focusDistance do not correspond to any physical
  units »), `APPROXIMATE` (« measured in diopters »), `CALIBRATED` (« measured in diopters, and is
  calibrated »).
- Valeurs des constantes (`CameraMetadata`, « Constant Value ») :
  `LENS_INFO_FOCUS_DISTANCE_CALIBRATION_UNCALIBRATED` = 0, `..._APPROXIMATE` = 1,
  `..._CALIBRATED` = 2.
- `LENS_FOCUS_DISTANCE` (`CaptureRequest`) : « Desired distance to plane of sharpest focus,
  measured from frontmost surface of the lens. »

## Ce que l'équipe en retient

1. La taille physique du capteur, la focale et la qualité d'étalonnage de la distance de mise au
   point sont des valeurs NOMINALES annoncées par le système ; l'application de capture du labo les
   relève déjà (`lab/android/app/src/main/java/com/vorqalux/lab/CameraCaps.kt` l. 81-123), et le
   sondage du Galaxy S24+ est archivé (`docs/reports/data/lab_seance1_20261203/probe.json`).
2. Le sondage du S24+ rend `focus_distance_calibration = 2`, soit `CALIBRATED` (valeur lue sur
   `CameraMetadata` le 2026-12-07) : la distance de mise au point est annoncée en dioptries et
   étalonnée par le fabricant ; cet étalonnage n'est pas contrôlé par le projet.
3. La distance de mise au point se compte depuis la surface avant de l'objectif, pas depuis le plan
   principal : l'estimation optique du pas de pixel du rapport (§ 4.7) assimile les deux
   (HYPOTHÈSE, écart de quelques millimètres) et suppose le module principal actif, la caméra 0
   étant logique (`LOGICAL_MULTI_CAMERA`, modules physiques 2, 5 et 6 dans `probe.json`). Elle
   reste une HYPOTHÈSE.
4. Les horodatages `REALTIME` du téléphone et ceux du PC ne partagent aucune horloge : la
   simultanéité se rattache par les compteurs d'état vus dans les images (protocole à deux
   récepteurs, § 4.4).
