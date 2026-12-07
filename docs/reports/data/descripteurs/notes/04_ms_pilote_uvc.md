# Note de lecture : pilote de classe vidéo USB (UVC) de Windows

- Titre : « USB Video Class Driver Overview ».
- Adresse : https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/usb-video-class-driver-overview
  (page mise à jour par l'éditeur le 2025-03-25).
- Date de lecture : 2026-12-07 (page lue en entier).
- Nature : documentation officielle de l'éditeur du système.

## Points lus

- Le pilote système `Usbvideo.sys` prend en charge les caméras de classe UVC sans pilote propre.
- Versions : UVC 1.0 et 1.1 prises en charge ; UVC 1.5 (H.264) à partir de Windows 8.
- Fonctions : « Compressed formats: MJPEG, DV » ; « Uncompressed formats: YUY2, NV12 » ;
  « Stream-based and frame-based formats » ; « H.264 video codec » (Windows 8 et suivants) ;
  négociation des paramètres de flux par « probe commit controls ».
- La spécification de la classe est publiée par l'USB Implementers Forum (https://www.usb.org/documents) :
  NON VÉRIFIÉ ici (texte non lu).

## Ce que l'équipe en retient

1. Une webcam UVC livre au système soit des images non compressées (YUY2, NV12), soit du MJPEG,
   soit (UVC 1.5) du H.264 ; le format réellement employé est celui du type de média choisi, qui se
   relève et se publie (méthode R-6 du rapport).
2. Quels modes (taille, cadence) sont offerts en non compressé et en MJPEG dépend de la caméra :
   rien ici ne permet de le supposer pour un modèle donné (NON VÉRIFIÉ par modèle).
