# Note de lecture : technique G176 (WCAG 2.2)

- Adresse : https://www.w3.org/WAI/WCAG22/Techniques/general/G176
- Titre : « Keeping the flashing area small enough ».
- Mention de mise à jour lue sur la page : « Updated 15 July 2025 ».
- Date de lecture : 2026-12-06 (texte intégral téléchargé et lu).
- Nature : technique suffisante, non normative.

## Points lus

- Principe : un contenu qui flashe plus de trois fois par seconde passe si la surface qui flashe
  est inférieure à 25 % de 10° de champ visuel.
- Justification donnée : « The 10 degree of visual field represents the central area of vision in
  the eye. [...] Flashing on other areas of the eye (which have far fewer sensors) has much less
  effect on the cortex. »
- Formule 1 (contenu Web général) : écran de 1024 × 768 de 15 à 17 pouces vu à 22 à 26 pouces,
  champ de 10° ≈ 341 × 256 px ; un flash isolé plus petit qu'une aire contiguë de 21 824 px²
  (« any shape ») passe. Les utilisateurs d'écrans moins denses, ou qui agrandissent, ou qui
  regardent de près, courent un risque plus élevé ; pour eux, la technique renvoie à G19.
- Formule 2 (écran connu) : approximation rectangulaire 4:3 du champ central de 10° de large et
  7,5° de haut (75 degrés carrés, contre 78,5 pour un cercle de 10°). Largeur = distance × 0,1745 ;
  hauteur = distance × 0,1309 ; conversion en pixels par la résolution de l'écran ; puis
  « Multiply the width of the rectangle by the height and divide by 4. »
- Exemple : écran d'accueil d'entreprise, calcul fait à la distance la plus courte où une personne
  peut se tenir.

## Ce que l'équipe en retient

La formule 2 est celle de la géométrie « physique » de l'outil (définition D4). La distance à
retenir est la plus courte distance plausible, pas une distance moyenne : c'est une donnée de
chaque configuration d'émission, qualifiée séparément (complément du 2026-12-06 : l'émetteur
minimal se définit par sa surface physique effective d'émission).
