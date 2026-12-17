# Note de lecture : Understanding Success Criterion 2.3.1 (WCAG 2.2)

- Adresse : https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html
- Mention de mise à jour lue sur la page : « Updated 17 September 2025 ».
- Date de lecture : 2026-12-06 (texte intégral téléchargé et lu).
- Nature : document explicatif, non normatif (« Informative explanations, not required to meet
  WCAG »). Citations en anglais, mot pour mot.

## Points lus

- Origine : les critères viennent de spécifications de la télédiffusion « adapted for desktop
  monitors, where content is viewed from a closer distance (using a larger angle of vision) ».
- Responsabilité : « Flashing can be caused by the display, the computer rendering the image or by
  the content being rendered. The author has no control of the first two. » Le critère vise le
  scintillement causé par le contenu lui-même.
- Historique : le critère remplace celui de WCAG 1.0, qui interdisait tout scintillement, « even of
  a single pixel », dans une bande de 3 à 50 Hz.
- Champ de 10° : 341 × 256 px sur un écran de référence de 1024 × 768 ; « The 10 degree field is
  taken from the original specifications and represents the central vision portion of the eye,
  where people are most susceptible to photo stimuli. »
- Pixels CSS : l'aire combinée des flashs devient « 341 x 256 CSS pixels, or a flashing area of
  87,296 CSS pixels ». Glossaire de la page : un pixel CSS correspond à un angle visuel d'environ
  0,0213 degré.
- Échelle d'analyse : « Content should be analyzed at the largest scale at which a user may view
  the content », par exemple en plein écran pour une vidéo qui peut passer en plein écran.
- Autres espaces de couleur que sRGB : la définition industrielle d'un flash général est « a
  change in luminance of 20 cd/m2 or more where the darker image is below 160 cd/m2 (ITU-R
  BT.1702) », pour SDR et HDR ; pour le HDR avec l'état sombre à 160 cd/m² ou plus, contraste de
  Michelson de 1/17 ou plus.
- Boucles : un court extrait bouclé s'analyse en boucle.
- Note sur la distance : « The specification cannot account for the actual viewing distance that
  a person chooses. Users that are closer to their screens than the idealized viewing distance
  will be affected by flashing areas that normatively pass. » Même problème avec le zoom et les
  loupes d'écran.
- Aire combinée : « the total area that is actually flashing at the same time. It is calculated by
  adding up the contiguous area that is flashing simultaneously within any 10 degree angle of
  view. »
- Clignotement et flash : un flash « cannot be allowed even for a second or it could cause a
  seizure. And turning the flash off is also not an option since the seizure could occur faster
  than most users could turn it off. »
- Rouge saturé (note nouvelle de WCAG 2.2) : différence de chromaticité
  `SQRT((u'1 - u'2)^2 + (v'1 - v'2)^2)`, avec `u' = 4X / (X + 15Y + 3Z)` et
  `v' = 9Y / (X + 15Y + 3Z)`, et la matrice sRGB vers XYZ : X = 0,4124564 R + 0,3575761 G +
  0,1804375 B ; Y = 0,2126729 R + 0,7151522 G + 0,0721750 B ; Z = 0,0193339 R + 0,1191920 G +
  0,9503041 B, « where R, G, & B are values that range from 0-1 as specified in "relative
  luminance" definition ».
- Techniques suffisantes : G19, G176, G15 (notes séparées).
- Ressources citées, non lues ici : Harding FPA, outil PEAT du Trace Center, Epilepsy Action,
  Epilepsy Foundation (NON VÉRIFIÉ : contenu non consulté).

## Ce que l'équipe en retient

1. La phrase sur la distance de vision rend toute conclusion dépendante d'une hypothèse de
   géométrie : l'outil la prend en paramètre et l'écrit dans chaque sortie.
2. « Analysé à la plus grande échelle » : un signal plein écran s'évalue en plein écran.
3. L'arrêt par l'utilisateur ne rend pas un flash admissible (citation ci-dessus) : il ne remplace
   pas l'évaluation des seuils (voir le rapport, § 6).
4. Ambiguïté relevée : « values that range from 0-1 as specified in "relative luminance"
   definition » peut viser les valeurs linéarisées ; l'outil linéarise avant de calculer le
   rapport R/(R + G + B) et la chromaticité (interprétation D7 de l'outil).
