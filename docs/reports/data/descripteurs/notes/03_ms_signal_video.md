# Note de lecture : informations sur le signal vidéo d'un chemin d'affichage

- Titre : « DISPLAYCONFIG_VIDEO_SIGNAL_INFO structure (wingdi.h) ».
- Adresse : https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-displayconfig_video_signal_info
  (page mise à jour par l'éditeur le 2024-02-22).
- Date de lecture : 2026-12-07 (page lue en entier).
- Nature : documentation officielle de l'éditeur du système.

## Points lus

- Champs : `pixelRate` (« The pixel clock rate »), `hSyncFreq` et `vSyncFreq` (structures
  rationnelles `DISPLAYCONFIG_RATIONAL`), `activeSize` (« the width and height (in pixels) of the
  active portion of the video signal »), `totalSize` (« the entire video signal »),
  `scanLineOrdering` (progressif ou entrelacé).
- `vSyncFreqDivider` : propre aux sessions Miracast ; « For a non-Miracast target, the driver
  should set vSyncFreqDivider to zero. »

## Ce que l'équipe en retient

1. La fréquence verticale rationnelle est la cadence NOMINALE du signal, celle que le dépôt lit
   déjà (`apps/desktop/src/displays.rs` l. 31-34, `signal_vsync_hz` ; `apps/desktop/src/win32.rs`
   l. 229-232). Ce n'est pas une mesure de ce que la dalle affiche.
2. `activeSize` est la taille du signal envoyé au moniteur. Si elle diffère de la taille de la
   source (bureau), le processeur graphique met l'image à l'échelle ; le dépôt ne lit aujourd'hui
   que le rectangle de la source (`source_rect`, `win32.rs` l. 233-234) : la comparaison est à
   ajouter (backlog proposé `IND-I2-08`).
3. Même égale à la taille de la source, la taille du signal ne prouve pas qu'elle soit la
   définition native de la dalle (un moniteur peut encore mettre à l'échelle) : contrôle optique
   du rapport, § 4.10, point 4.
