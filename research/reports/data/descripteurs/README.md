# docs/reports/data/descripteurs : pièces des méthodes de mesure des descripteurs (ETU-2)

Rapport : `docs/reports/DESCRIPTEURS_methodes_de_mesure.md` (ligne de backlog `QUAL-I2-05` ;
ADR 0017 § 4 ; arbitrage du 2026-12-06, § 1 et § 2, et son complément du même jour).

Rien ici ne vient d'une mesure nouvelle : ce sont des notes de lecture et des fiches vierges.

| Pièce | Contenu | Nature |
|---|---|---|
| `notes/01_ms_dpi_bureau.md` | conscience du DPI, pixels physiques, virtualisation des tailles (Windows) | lecture, 2026-12-07 |
| `notes/02_ms_wmi_taille_ecran.md` | taille d'image annoncée par le moniteur, au centimètre (WMI, d'après l'EDID) | lecture, 2026-12-07 |
| `notes/03_ms_signal_video.md` | fréquence verticale rationnelle et taille active du signal vidéo | lecture, 2026-12-07 |
| `notes/04_ms_pilote_uvc.md` | formats d'une webcam UVC (MJPEG, YUY2, NV12, H.264) | lecture, 2026-12-07 |
| `notes/05_ms_sous_types_video.md` | sous-types vidéo de Media Foundation | lecture, 2026-12-07 |
| `notes/06_ms_horodatage_capture.md` | horodatage de pilote des échantillons de capture (base QPC, 100 ns) | lecture, 2026-12-07 |
| `notes/07_android_caracteristiques_camera.md` | taille physique du capteur, source des horodatages, étalonnage de la mise au point et valeur des constantes, origine de la distance de mise au point (Camera2 : `CameraCharacteristics`, `CameraMetadata`, `CaptureRequest`) | lecture partielle, 2026-12-07 |
| `notes/08_android_metriques_ecran.md` | pas de pixel d'un écran Android (`xdpi`, `ydpi`) | lecture, 2026-12-07 |
| `notes/09_emva_1288.md` | rapport signal sur bruit de sortie, non-uniformités (EMVA 1288, 4.0 General) | lecture partielle, 2026-12-07 |
| `notes/10_sid_icdm_idms.md` | norme de mesure des afficheurs (IDMS) : page lue, texte NON VÉRIFIÉ | lecture, 2026-12-07 |
| `notes/11_iso_12233_non_verifie.md` | ISO 12233 : NON VÉRIFIÉ (403) | tentative, 2026-12-07 |
| `notes/12_imatest_nettete_source_secondaire.md` | réponse en fréquence spatiale, MTF50 et MTF10, bord incliné, effet de l'accentuation | source secondaire, lecture partielle, 2026-12-07 |
| `notes/13_vesa_eedid_non_verifie.md` | E-EDID : NON VÉRIFIÉ | non consultée |
| `gabarit_fiche_emetteur.md` | fiche vierge d'une configuration d'émetteur (E-1 à E-9, cas de la fenêtre) | gabarit |
| `gabarit_fiche_recepteur.md` | fiche vierge d'un récepteur (appareil et mode) et d'une prise (R-1 à R-8) | gabarit |

Sources déjà lues par le lot ETU-1 et citées par renvoi : CIE TN 006:2016 et IEEE Std 1789-2015
(`docs/reports/data/confort_visuel/notes/08_cie_tn006_2016.md` et `09_ieee_1789_2015.md`, lues le
2026-12-06).
