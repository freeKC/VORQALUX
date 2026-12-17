# Note de lecture : sous-types vidéo de Media Foundation

- Titre : « Video Subtype GUIDs ».
- Adresse : https://learn.microsoft.com/en-us/windows/win32/medfound/video-subtype-guids
  (page mise à jour par l'éditeur le 2025-12-12).
- Date de lecture : 2026-12-07 (page lue en entier).
- Nature : documentation officielle de l'éditeur du système.

## Points lus

- Le sous-type se lit dans l'attribut `MF_MT_SUBTYPE` du type de média.
- `MFVideoFormat_MJPG`, FOURCC « MJPG » : « Motion JPEG. »
- `MFVideoFormat_YUY2` : YUV 4:2:2, entrelacé, 8 bits par canal ; `MFVideoFormat_NV12` : YUV
  4:2:0, planaire, 8 bits par canal.
- `MFVideoFormat_H264` : « Each sample contains one complete picture, either one field or one
  frame. »

## Ce que l'équipe en retient

1. Le descripteur « compression » d'une webcam se relève d'abord par le sous-type du type de média
   effectivement ouvert (NOMINAL : annoncé par la source), puis par la taille des échantillons
   reçus (MESURE du débit binaire, rapport § 5.6).
2. YUY2 et NV12 ne sont pas compressés au sens d'un codec, mais leur chrominance est
   sous-échantillonnée ; le récepteur actuel ne lit que la luminance
   (`crates/phy/src/frame.rs` l. 111-113, « Métadonnées d'une image de luminance »).
