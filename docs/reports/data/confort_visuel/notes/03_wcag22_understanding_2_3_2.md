# Note de lecture : Understanding Success Criterion 2.3.2 (WCAG 2.2)

- Adresse : https://www.w3.org/WAI/WCAG22/Understanding/three-flashes.html
- Mention de mise à jour lue sur la page : « Updated 09 March 2026 ».
- Date de lecture : 2026-12-06 (texte intégral téléchargé et lu).
- Nature : document explicatif, non normatif. Citations en anglais, mot pour mot.

## Points lus

- But : « further reduce the chance of seizures. Seizures cannot be completely eliminated since
  some people are so sensitive. »
- Différence avec 2.3.1 : ce critère « does not allow any flashing that occurs at a frequency
  greater than 3 per second, regardless of brightness or size. As a result, even a single flashing
  pixel would violate this criterion. »
- Raison : « since an unknown amount of magnification or high contrast setting may be applied, the
  prohibition is against any flashing. »
- Clignotement et flash : le clignotement est un problème de distraction, admissible un temps s'il
  s'arrête ou peut être arrêté ; le flash « is a seizure trigger and cannot be allowed ».

## Ce que l'équipe en retient

Un signal optique de données renouvelé plus de trois fois par seconde contrevient à 2.3.2 (AAA)
par construction, dès qu'un pixel y fait une paire de transitions opposées dans le délai. L'outil
le mesure par pixel (définition D9). Le texte ne chiffre pas l'amplitude minimale d'un « flash »
pour 2.3.2 ; l'outil reprend le seuil de 0,10 du flash général (interprétation).
