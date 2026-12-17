# Note de lecture : WCAG 2.2, Recommandation du W3C

- Adresse : https://www.w3.org/TR/WCAG22/ (version datée : https://www.w3.org/TR/2024/REC-WCAG22-20241212/)
- Statut lu en tête du document : « W3C Recommendation 12 December 2024 ».
- Date de lecture : 2026-12-06 (texte intégral téléchargé et lu).
- Nature : texte normatif. Citations en anglais, mot pour mot ; traductions et commentaires de l'équipe.

## Critère 2.3.1 « Three Flashes or Below Threshold » (niveau A)

Texte : « Web pages do not contain anything that flashes more than three times in any one second
period, or the flash is below the general flash and red flash thresholds. »

Note du critère : tout contenu de la page doit y satisfaire, même s'il ne sert à satisfaire aucun
autre critère, renvoi à l'exigence de conformité 5 (non-interférence).

## Critère 2.3.2 « Three Flashes » (niveau AAA)

Texte : « Web pages do not contain anything that flashes more than three times in any one second
period. » Aucune exception de surface ni d'intensité.

## Critère 2.3.3 « Animation from Interactions » (niveau AAA)

Texte : « Motion animation triggered by interaction can be disabled, unless the animation is
essential to the functionality or the information being conveyed. » (Mouvement, pas flash ; lu
pour mémoire.)

## Critère 2.2.2 « Pause, Stop, Hide » (niveau A)

Pour une information en mouvement, clignotante ou défilante qui (1) démarre automatiquement,
(2) dure plus de cinq secondes et (3) est présentée en parallèle d'autres contenus : « there is a
mechanism for the user to pause, stop, or hide it unless the movement, blinking, or scrolling is
part of an activity where it is essential ».

## Exigence de conformité 5.2.5 « Non-Interference »

Les critères 1.4.2, 2.1.2, 2.3.1 et 2.2.2 « apply to all content on the page, including content
that is not otherwise relied upon to meet conformance ». Note : « If a page cannot conform (for
example, a conformance test page or an example page), it cannot be included in the scope of
conformance or in a conformance claim. »

## Glossaire : « flash »

« a pair of opposing changes in relative luminance that can cause seizures in some people if it is
large enough and in the right frequency range ». Note 1 : renvoi aux seuils. Note 2 : voir
« blinking ».

## Glossaire : « general flash and red flash thresholds » (définition complète)

« a flash or rapidly changing image sequence is below the threshold (i.e., content passes) if any
of the following are true:
- there are no more than three general flashes and / or no more than three red flashes within any
  one-second period; or
- the combined area of flashes occurring concurrently occupies no more than a total of .006
  steradians within any 10 degree visual field on the screen (25% of any 10 degree visual field on
  the screen) at typical viewing distance

where:
- A general flash is defined as a pair of opposing changes in relative luminance of 10% or more of
  the maximum relative luminance (1.0) where the relative luminance of the darker image is below
  0.80; and where "a pair of opposing changes" is an increase followed by a decrease, or a
  decrease followed by an increase, and
- A red flash is defined as any pair of opposing transitions involving a saturated red

Exception: Flashing that is a fine, balanced, pattern such as white noise or an alternating
checkerboard pattern with "squares" smaller than 0.1 degree (of visual field at typical viewing
distance) on a side does not violate the thresholds. »

- Note 1 : « using a 341 x 256 pixel rectangle anywhere on the displayed screen area when the
  content is viewed at 1024 x 768 pixels will provide a good estimate of a 10 degree visual field
  for standard screen sizes and viewing distances (e.g., 15-17 inch screen at 22-26 inches) ». La
  note ajoute que cette résolution de 75 à 85 ppi est plus prudente que le pixel CSS de 96 ppi et
  que les écrans plus denses montrent des images plus petites, « and thus safer ».
- Note 2 : « A transition is the change in relative luminance (or relative luminance/color for
  red flashing) between adjacent peaks and valleys in a plot of relative luminance [...]
  measurement against time. A flash consists of two opposing transitions. »
- Note 3 : définition de travail de la paire de transitions de rouge saturé : un des états a
  « R/(R + G + B) that is greater than or equal to 0.8 », et la différence entre états dépasse
  0,2 dans le diagramme de chromaticité CIE 1976 UCS (référence ISO 9241-391).
- Note 4 : des outils analysent les captures vidéo ; aucun outil n'est nécessaire si le contenu
  flashe au plus trois fois par seconde.

## Glossaire : « relative luminance »

« the relative brightness of any point in a colorspace, normalized to 0 for darkest black and 1
for lightest white ». Note 1 : « L = 0.2126 * R + 0.7152 * G + 0.0722 * B », avec, pour chaque
composante, « if RsRGB <= 0.04045 then R = RsRGB/12.92 else R = ((RsRGB+0.055)/1.055) ^ 2.4 » et
« RsRGB = R8bit/255 ». Note 2 : la valeur 0,04045 remplace 0,03928 depuis mai 2021, sans effet
pratique. Note 3 : évaluer en sRGB sauf espace connu différent. Note 4 : pour des couleurs tramées
à la source, « the average values of the colors that are dithered should be used (average R,
average G, and average B) ».

## Glossaire : « blinking »

« switch back and forth between two visual states in a way that is meant to draw attention ». La
note précise qu'un clignotement assez grand, assez lumineux et à la bonne fréquence est aussi un
flash.

## Ce que l'équipe en retient pour l'outil

Seuils 0,10 et 0,80, part de 25 % d'un champ de 10°, trois flashs par seconde, rouge saturé
(0,8 et 0,2), luminance relative sRGB, exception du motif fin de moins de 0,1° : constantes de
`tools/confort_visuel/caracteriser.py`. Les mots « fine » et « balanced » ne sont pas chiffrés par
le texte ; leur lecture outillée est une interprétation (définition D8 de l'outil).
