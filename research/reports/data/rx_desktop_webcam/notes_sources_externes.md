# Notes de lecture : sources externes (étude de la réception sur ordinateur par webcam)

Lot ETU-2, lecture du 2026-12-07. Requêtes faites en termes génériques seulement (aucun nom de
projet, de personne ni de compte ; aucune donnée du dépôt). Chaque entrée dit ce qui a été lu, ce
qui en est retenu et ce qui reste **NON VÉRIFIÉ**. Rien ici n'est vérifié par un essai : ce sont des
textes d'éditeurs, lus. Les citations sont en anglais, telles que lues, et courtes.

Marques : **[DOC]** page officielle ouverte et lue ; **[DOC-RECH]** fait tiré d'un extrait obtenu
par un moteur de recherche, page officielle non ouverte : NON VÉRIFIÉ ; **[SEC]** source secondaire
(forum, article tiers) : indication, pas preuve ; **[REGISTRE]** fiche d'un registre de paquets
(champ déclaré par l'auteur du paquet, jamais vérifié dans les sources).

## E1. Capture vidéo dans Media Foundation [DOC]

https://learn.microsoft.com/en-us/windows/win32/medfound/audio-video-capture-in-media-foundation
(page mise à jour le 2025-04-15 ; lue le 2026-12-07)

- « Video capture devices are supported through the UVC class driver and must be compatible with
  UVC 1.1. »
- Énumération : `MFCreateAttributes`, attribut `MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE` à
  `MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID`, `MFEnumDeviceSources`, puis
  `IMFActivate::ActivateObject`. Nom convivial : `MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME` (« might
  not be unique ») ; lien symbolique : `..._VIDCAP_SYMBOLIC_LINK` (unique, « not a readable string »).
- Lecture : « use the Source Reader to get data from the device ».
- Arrêt : appeler `IMFMediaSource::Shutdown`, faute de quoi des ressources restent tenues.
- Retenu : voie de capture documentée par l'éditeur pour une webcam UVC. Le contenu du lien
  symbolique (identifiants USB, éventuel numéro de série) n'est pas décrit ici : **ne jamais
  l'écrire dans un fichier publié** (règle du dépôt sur les numéros de série).

## E2. `IMFSourceReader::ReadSample` [DOC]

https://learn.microsoft.com/en-us/windows/win32/api/mfreadwrite/nf-mfreadwrite-imfsourcereader-readsample
(mise à jour le 2025-11-25 ; lue le 2026-12-07)

- `pllTimestamp` : « The time is given in 100-nanosecond units. »
- Mode synchrone sans rappel (« The method blocks until the next sample is available ») ; mode
  asynchrone avec `IMFSourceReaderCallback::OnReadSample`.
- « If there is a gap in the stream, pdwStreamFlags receives the MF_SOURCE_READERF_STREAMTICK flag,
  ppSample is NULL, and pllTimestamp indicates the time when the gap occurred. »
- Retenu : un trou du flux est signalé ; ce que le pilote d'une webcam UVC signale effectivement
  comme trou (image perdue au capteur, sur le bus, dans la file) est **NON VÉRIFIÉ**.

## E3. `MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_MAX_BUFFERS` [DOC]

https://learn.microsoft.com/en-us/windows/win32/medfound/mf-devsource-attribute-source-type-vidcap-max-buffers
(lue le 2026-12-07)

- « By default, the video capture source buffers a maximum of one frame at a time. You can increase
  the buffer limit by setting this attribute. »
- Retenu : si le fil de lecture ne revient pas à temps, des images sont perdues (déduction de
  l'éditeur non écrite telle quelle : HYPOTHÈSE à confirmer par essai) ; l'outil d'enregistrement
  doit relever l'attribut et publier sa valeur.

## E4. `MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING` [DOC]

https://learn.microsoft.com/en-us/windows/win32/medfound/mf-source-reader-enable-video-processing
(mise à jour le 2021-01-07 ; lue le 2026-12-07)

- Conversion YUV vers RGB-32 et désentrelacement, en logiciel, « not optimized for playback ».
- Retenu : à ne pas activer ; le récepteur ne lit que la luminance (conversion inutile et coûteuse).
  Le décodage MJPEG par le Source Reader (insertion d'un décodeur quand on demande un type de sortie
  non compressé) n'est pas décrit par cette page : **NON VÉRIFIÉ**.

## E5. Sous-types vidéo [DOC]

https://learn.microsoft.com/en-us/windows/win32/medfound/video-subtype-guids
(mise à jour le 2025-12-12 ; lue le 2026-12-07)

- `MFVideoFormat_YUY2` : 4:2:2, « Packed », 8 bits ; `MFVideoFormat_NV12` : 4:2:0, « Planar »,
  8 bits ; `MFVideoFormat_MJPG` : FOURCC « MJPG », « Motion JPEG ».
- Retenu : plan Y direct en NV12 (pas de pixel 1) ; en YUY2, Y un octet sur deux (pas de pixel 2) ;
  en MJPEG, Y après décodage JPEG.

## E6. `MFSampleExtension_DeviceTimestamp` [DOC]

https://learn.microsoft.com/en-us/windows/win32/medfound/mfsampleextension-devicetimestamp
(mise à jour le 2021-01-07 ; lue le 2026-12-07)

- « This attribute's value is in the MFTIME domain, sharing an epoch with query performance
  counter (QPC) time and always expressed in 100ns units. »
- « To get the time stamp relative to the start of streaming, call the IMFSample::GetSampleTime
  method. »
- Retenu : horodatage du pilote sur l'horloge QPC, base aussi des instants du journal de
  l'émetteur FF1 (`apps/desktop/src/fast_log.rs` l. 17-20 : « base `QueryPerformanceCounter` » ;
  conversion en nanosecondes : `apps/desktop/src/win32.rs` l. 202-210). Sur une même machine
  (variante V-1 du protocole), les deux horloges seraient donc comparables sans correspondance par
  compteurs (HYPOTHÈSE : même époque QPC des deux côtés, à vérifier par essai). L'instant
  qu'il désigne (début de pose, fin de lecture, arrivée sur le bus) est **NON VÉRIFIÉ** et dépend du
  pilote (HYPOTHÈSE).

## E7. `IMFMediaSource` [DOC]

https://learn.microsoft.com/en-us/windows/win32/api/mfidl/nn-mfidl-imfmediasource
(mise à jour le 2025-10-31 ; lue le 2026-12-07)

- « For some device sources, such as cameras or microphones, the IMFMediaSource also implements the
  IKsControl which can be used by user mode applications to issue KSPROPERTY, KSEVENT and KSMETHOD
  operations to the underlying device driver. » ; « This interface is optional and may not be
  available. »
- Retenu : chemin documenté vers les propriétés de pilote (pose, gain, mise au point).

## E8. `IAMCameraControl` et `CameraControlProperty` [DOC]

https://learn.microsoft.com/en-us/windows/win32/api/strmif/ne-strmif-cameracontrolproperty et
https://learn.microsoft.com/en-us/windows/win32/api/strmif/nf-strmif-iamcameracontrol-set
(lues le 2026-12-07)

- DirectShow est marqué « legacy feature » ; l'éditeur recommande Media Foundation pour le code
  neuf.
- `CameraControl_Exposure` : « Specifies the exposure setting, in log base 2 seconds. »
  `CameraControl_Focus` : distance de mise au point « in millimeters », plage propre au périphérique.
- `IAMCameraControl::Set(Property, lValue, Flags)` ; drapeaux `CameraControl_Flags_Auto` ou
  manuel. « For a given property, a particular device might implement only a subset of the listed
  range. »
- Obtenir `IAMCameraControl` par `QueryInterface` sur l'`IMFMediaSource` d'une caméra : affirmé
  seulement par des sources secondaires [SEC] (fil de forum OSR, article Medium, extrait de code
  public), **NON VÉRIFIÉ** dans une page de l'éditeur.

## E9. `VideoProcAmpProperty` [DOC]

https://learn.microsoft.com/en-us/windows/win32/api/strmif/ne-strmif-videoprocampproperty
(lue le 2026-12-07)

- Membres : luminosité, contraste, teinte, saturation, netteté, gamma, couleur, balance des blancs,
  compensation de contre-jour, gain. `VideoProcAmp_Gain` : « Zero is normal. [...] The range of
  values depends on the device. » ; `VideoProcAmp_Sharpness` : 0 à 100.
- Retenu : gain et netteté réglables quand le pilote les expose ; unités du gain propres au
  périphérique (aucun équivalent ISO garanti). Fréquence du secteur (anti-scintillement) : aucune
  entrée dans cette énumération ; existence d'une propriété de pilote dédiée **NON VÉRIFIÉE**.

## E10. Propriétés de pilote de pose [DOC]

https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/ksproperty-cameracontrol-exposure
(mise à jour le 2023-02-27) et
https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/ksproperty-cameracontrol-extended-exposuremode
(mise à jour le 2024-05-23) ; lues le 2026-12-07.

- `KSPROPERTY_CAMERACONTROL_EXPOSURE` : « This property is optional. » ; valeur en « log base 2
  seconds » (table : −7 = 1/128 s ; −6 = 1/64 s ; −5 = 1/32 s).
- `KSPROPERTY_CAMERACONTROL_EXTENDED_EXPOSUREMODE` (depuis Windows 8.1) : modes `AUTO`, `MANUAL`,
  `LOCK` (« The current video processing method is locked to whatever value is currently
  programmed ») ; contrôle asynchrone.
- Retenu : la pose d'une webcam se règle, au mieux, par pas d'un facteur 2 avec la propriété
  classique (CALCUL dans `calculs_sortie.txt`, § 6 : 7,8 ms ou 15,6 ms, pas 8 ms) ; le verrouillage
  après convergence (`LOCK`) est la forme la plus proche de la politique du téléphone (pose
  automatique puis verrouillée), si le pilote l'expose : **NON VÉRIFIÉ** pour une webcam ancienne.
  L'unité de la valeur manuelle de la commande étendue n'a pas été lue (structure
  `KSCAMERA_EXTENDEDPROP_VIDEOPROCSETTING` non ouverte) : **NON VÉRIFIÉ**.

## E11. WinRT : `ExposureControl`, commandes manuelles, `MediaFrameReader` [DOC]

- https://learn.microsoft.com/en-us/uwp/api/windows.media.devices.exposurecontrol (mise à jour le
  2025-11-21) : `Supported`, `Auto`, `Min`, `Max`, `Step`, `Value`, `SetAutoAsync(Boolean)`,
  `SetValueAsync(TimeSpan)` ; repli sur `VideoDeviceController.Exposure` quand le contrôle n'est pas
  pris en charge.
- https://learn.microsoft.com/en-us/windows/apps/develop/camera/capture-device-controls-for-photo-and-video-capture
  (mise à jour le 2026-08-27) : « Automatic exposure mode is only supported while the preview stream
  is running. » ; même phrase pour la mise au point automatique.
- https://learn.microsoft.com/en-us/windows/apps/develop/camera/process-media-frames-with-mediaframereader
  (mise à jour le 2026-08-28) : mode d'acquisition par défaut `Realtime` (« the system will send
  your app the most recently acquired frame and drop additional frames waiting in the buffer ») ;
  mode `Buffered` (« when system's buffer for frames is filled, the system will stop acquiring new
  frames until your app completes the FrameArrived event »).
- https://learn.microsoft.com/en-us/uwp/api/windows.media.capture.frames.mediaframereference.systemrelativetime
  (mise à jour le 2025-11-21) : « This value uses 100ns interval QPC time. »
- Retenu : seconde voie possible ; perte silencieuse en mode `Realtime`, arrêt d'acquisition en mode
  `Buffered` : dans les deux cas une perte se lit seulement par les horodatages (HYPOTHÈSE de
  conception, à confirmer par essai). L'usage de ces API depuis une application de bureau non
  empaquetée et la présence de l'aperçu sans fenêtre : **NON VÉRIFIÉ**.

## E12. Commandes de caméra sous Linux (V4L2), pour la sémantique UVC [DOC]

https://www.kernel.org/doc/html/latest/userspace-api/media/v4l/ext-ctrls-camera.html (lue le
2026-12-07)

- `V4L2_CID_EXPOSURE_ABSOLUTE` : « Drivers should interpret the values as 100 µs units » ; « The
  exposure time is limited by the frame interval. »
- `V4L2_CID_EXPOSURE_AUTO_PRIORITY` : en pose automatique, « this control determines if the device
  may dynamically vary the frame rate. By default this feature is disabled (0) and the frame rate
  must remain constant. »
- Retenu (HYPOTHÈSE) : une webcam UVC peut abaisser sa cadence en pose automatique quand la scène est
  sombre ; la cadence réelle se mesure par les horodatages, jamais par la cadence demandée. Le
  comportement équivalent sous Windows n'est pas décrit par les pages lues : **NON VÉRIFIÉ**.

## E13. Spécifications UVC [DOC, sommaire seulement]

https://www.usb.org/document-library/video-class-v15-document-set (lue le 2026-12-07)

- Jeu de 13 documents daté du 2012-08-09, dont « USB Video Payload Uncompressed v1.5 », « USB
  Video Payload_MJPEG v1.5 », « USB Video Payload Frame Based v1.5 », « UVC v1.5 Class
  specification ».
- Le contenu des documents (archive) n'a pas été ouvert : formats de charge, commandes du terminal
  caméra et leurs unités : **NON VÉRIFIÉ**.

## E14. Bande passante isochrone de l'USB 2.0 [DOC-RECH]

Recherche « USB 2.0 specification high-bandwidth isochronous endpoint 3072 bytes per microframe »
(2026-12-07). Extraits attribués à la spécification USB 2.0 (§ 5.6.4 et § 5.9) : « A high-speed
endpoint can move up to 3072 bytes per microframe (or 192 Mb/s) ». Copies consultables seulement sur
des sites tiers ; la page de l'éditeur n'a pas été ouverte : **NON VÉRIFIÉ**. Utilisé dans
`calculs.py` § 2 avec cette réserve.

Transfert en masse (bulk), recherche « USB 2.0 high-speed bulk maximum 13 transactions 512 bytes per
microframe » (2026-12-07) : les extraits de pages de fabricants de composants et de forums
(Microchip Developer Help, wiki Trenz Electronic, wiki Renesas, forum TI E2E) donnent un maximum
théorique de 13 paquets de 512 octets par microtrame en grande vitesse, soit 53 248 000 o/s, et
signalent que les contrôleurs hôtes réels en tiennent moins (« 30-40 MB/sec is very normal »,
Microchip, extrait). Deux pages ouvertes n'ont rien rendu (délai dépassé ; page de support vide) ;
la spécification USB 2.0 n'a pas été lue : **NON VÉRIFIÉ**. Utilisé dans `calculs.py` § 2 avec
cette réserve.

## E15. JPEG [DOC partiel]

- https://www.itu.int/rec/T-REC-T.81-199209-I/en (lue le 2026-12-07) : Recommandation T.81 (09/92),
  « Digital compression and coding of continuous-tone still images », en vigueur ; texte payant,
  **non lu**.
- https://www.loc.gov/preservation/digital/formats/fdd/fdd000017.shtml (Bibliothèque du Congrès,
  fiche de format ; lue le 2026-12-07) : transformée en cosinus « applied to 8-by-8-pixel Minimum
  Coded Unit (MCU) blocks » ; « Lossy compression is variable and governed by a number of
  parameters » ; passage de RVB à luminance et chrominance avant compression.
- Ce qui n'a pas été lu : tables de quantification, sous-échantillonnage de la chrominance propre au
  MJPEG des webcams, réglage de qualité exposé par un pilote : **NON VÉRIFIÉ**.

## E16. Paquets Rust candidats [REGISTRE]

Fiches lues le 2026-12-07 par l'interface publique du registre (`https://crates.io/api/v1/crates/<nom>`).
Licence = champ déclaré de la version lue ; **non vérifiée dans les sources** (la règle du dépôt
exige la lecture des fichiers `Cargo.toml` et `LICENSE*` des sources téléchargées avant tout ajout).

| Paquet | Version lue | Licence déclarée | Dépôt | Ce que la fiche dit | Non vérifié |
|---|---|---|---|---|---|
| `windows` | la plus récente selon la fiche (numéro non recopié : lecture partielle d'une réponse longue) | MIT OR Apache-2.0 | github.com/microsoft/windows-rs | « Rust for Windows » | API Media Foundation couvertes, fonctionnalités à activer |
| `windows-sys` | idem | MIT OR Apache-2.0 | github.com/microsoft/windows-rs | idem | idem |
| `nokhwa` | 0.10.11 (0.10.9 et 0.10.10 : même licence) | Apache-2.0 | github.com/l1npengtul/nokhwa | « A Simple-to-use, cross-platform Rust Webcam Capture Library » ; dorsale Windows « MSMF » (fonctionnalité `input-native`) d'après le README lu sur la page du dépôt | accès au tampon natif (MJPEG, YUY2, NV12) sans conversion ; commandes de pose, de gain et de mise au point ; horodatage du pilote ; dépendances transitives ; maintenance |
| `zune-jpeg` | 0.5.15 stable (0.5.16-rc3 en préversion) | MIT OR Apache-2.0 OR Zlib | github.com/etemesi254/zune-image | « A fast, correct and safe jpeg decoder » | décodage de la seule luminance ; MJPEG sans table de Huffman (cas connu de certaines webcams : HYPOTHÈSE) |
| `jpeg-decoder` | 0.3.2 | MIT OR Apache-2.0 | github.com/image-rs/jpeg-decoder | « JPEG decoder » ; dernière mise à jour de la fiche : 2025-06-21 | idem |

Le dépôt épingle déjà `windows-sys` 0.61.2 (MIT OR Apache-2.0, vérifiée dans les sources selon
`apps/desktop/Cargo.toml` l. 14-20) et résout `windows` 0.62.2 dans `Cargo.lock` (l. 2601-2602).
Liaisons à libjpeg-turbo, à OpenCV ou à FFmpeg : non consultées, **NON VÉRIFIÉ**.

## E17. Sources secondaires citées [SEC]

- Fil « Implementing KSPROPERTYSETID_ExtendedCameraControl », forum OSR :
  https://community.osr.com/t/implementing-kspropertysetid-extendedcameracontrol/50418
- Article « How to Set Brightness and Exposure for a Webcam Using C# and MediaFoundation » :
  https://medium.com/home-wireless/how-to-control-a-webcam-using-c-and-mediafoundation-9fcb1a6f0eb8

Connus par l'extrait du moteur de recherche seulement (pages non ouvertes) : ils affirment que
`IAMCameraControl` et `IAMVideoProcAmp` s'obtiennent depuis l'`IMFMediaSource` d'une caméra.
Indication, pas preuve.

## E18. Réglages de confidentialité de la caméra sous Windows [DOC]

https://support.microsoft.com/en-us/windows/hardware/camera/camera-doesn-t-work-in-windows (aucune
date de mise à jour affichée ; lue le 2026-12-07)

- Windows 11 : garder « Let desktop apps access your camera » activé pour les applications qui ne
  viennent pas du Microsoft Store ; « You can't turn off camera access for individual desktop
  apps. » ; « Only apps that were installed from the Microsoft Store will appear in this list. »
- Windows 10 : réglage « Allow desktop apps to access your camera ».
- Retenu : l'accès d'un outil de bureau non empaqueté dépend d'un interrupteur global du système ;
  un refus peut se présenter à l'outil comme une absence de caméra ou comme une erreur d'accès.
  Forme exacte du refus vu par Media Foundation (énumération vide, échec d'activation, code
  d'erreur) : **NON VÉRIFIÉ** (un code « accès refusé » n'est cité que par des sources secondaires
  vues en extrait de recherche).
- work/i0/recherche_plateformes_natives.md (hors dépôt) § 3.7 évoque l'invite de consentement pour
  une application à identité de package ; ce cas n'est pas celui d'un outil de banc non empaqueté.

## E19. Transfert en masse dans la classe vidéo UVC [DOC-RECH]

Recherche « USB video class bulk endpoint video streaming interface isochronous or bulk »
(2026-12-07). Extraits attribués à la spécification UVC 1.1 : chaque interface de flux vidéo peut
avoir « one isochronous or bulk data endpoint » ; une interface à point d'accès en masse ne
déclare que le réglage alternatif 0 (pas de choix de bande par réglage alternatif). La copie de la
spécification n'était consultable que sur un site tiers, dont le certificat a été refusé : page
non ouverte ; l'archive de l'éditeur (E13) n'a pas été ouverte : **NON VÉRIFIÉ**. Retenu : le mode
de transfert d'une webcam donnée (isochrone ou en masse) ne se suppose pas ; il se relève sur
l'appareil (descripteurs USB), et la borne de bande du § 3.2 de l'étude en dépend.

## Sources du dépôt et hors dépôt relues pour mémoire

- work/i0/recherche_plateformes_natives.md (hors dépôt) § 3.7 : mêmes API, marquées DOC-RECH à
  l'époque ; les entrées E1, E3 et E11 ci-dessus en sont la relecture sur les pages de l'éditeur.
  § 6.6 : commandes V4L2 (E12).
- work/i0/audit_architecture.md (hors dépôt) § 6.1 et décision D4 : représentation d'image unique ;
  § 4.5 : duplication n° 4 (trois lecteurs de jeux de captures).
