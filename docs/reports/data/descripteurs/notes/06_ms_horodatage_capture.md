# Note de lecture : horodatage de pilote des échantillons de capture (Media Foundation)

- Titre : « MFSampleExtension_DeviceTimestamp attribute (Mfidl.h) ».
- Adresse : https://learn.microsoft.com/en-us/windows/win32/medfound/mfsampleextension-devicetimestamp
  (page mise à jour par l'éditeur le 2021-01-07). Une première adresse essayée,
  https://learn.microsoft.com/en-us/windows/win32/medfound/mfsampleextension-device-timestamp, a
  répondu 404 ; la bonne adresse a été trouvée par une recherche restreinte au site de l'éditeur.
- Date de lecture : 2026-12-07 (page lue en entier).
- Nature : documentation officielle de l'éditeur du système.

## Points lus

- « Contains the time stamp from the device driver. » Type `UINT64`.
- « This attribute is set on media samples created by a media source for a capture device. This
  attribute's value is in the MFTIME domain, sharing an epoch with query performance counter (QPC)
  time and always expressed in 100ns units. »
- « To get the time stamp relative to the start of streaming, call the IMFSample::GetSampleTime
  method. »

## Ce que l'équipe en retient

1. Une webcam lue par Media Foundation peut fournir un horodatage de pilote dans la base du
   compteur de performance du PC, celle du journal de l'émetteur (`apps/desktop/src/fast_log.rs`
   l. 18-20, instants en nanosecondes de `QueryPerformanceCounter`). Sur une même machine
   (variante V-1 du protocole à deux récepteurs), les deux horloges seraient alors comparables.
2. Que cet horodatage reflète l'instant d'exposition, et non l'arrivée de l'image au pilote, n'est
   pas dit par la page : NON VÉRIFIÉ. La cadence utile d'une webcam se mesure donc aussi par la
   régularité des intervalles et par le compteur d'états vu dans les images (rapport § 5.5).
3. Le dépôt prévoit déjà la distinction entre horodatage mesuré et horodatage déduit d'une cadence
   déclarée (`crates/phy/src/frame.rs` l. 80-87, `TimestampOrigin`).
