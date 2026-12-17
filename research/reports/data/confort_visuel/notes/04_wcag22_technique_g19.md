# Note de lecture : technique G19 (WCAG 2.2)

- Adresse : https://www.w3.org/WAI/WCAG22/Techniques/general/G19
- Titre : « Ensuring that no component of the content flashes more than three times in any
  1-second period ».
- Mention de mise à jour lue sur la page : « Updated 16 November 2026 ».
- Date de lecture : 2026-12-06 (texte intégral téléchargé et lu).
- Nature : technique suffisante, non normative.

## Points lus

- La technique est plus stricte que 2.3.1, mais plus simple à vérifier : « all failure thresholds
  in the Level A success criteria involve flashing 3.5 flashes or more within one second ».
- Compte des transitions : « if there are seven transitions from dark to light or light to dark,
  it would be 3.5 flashes, which is more than the allowed three flashes (six transitions). »
- Procédure : (1) au plus trois flashs par période d'une seconde ; (2) s'il y en a trois, l'état
  clair ou sombre à la fin de la seconde est le même qu'au début.

## Ce que l'équipe en retient

Règle de comptage de l'outil (définition D3) : un dépassement est constaté dès que sept
transitions tiennent dans une fenêtre de moins d'une seconde. Essais : une alternance à 3 Hz
(six transitions par seconde) passe, une demi-période de 9 rafraîchissements à 60 Hz (sept
transitions en 0,9 s) dépasse (`test_alternance_3hz_ne_depasse_pas`,
`test_alternance_3_33hz_depasse`).
