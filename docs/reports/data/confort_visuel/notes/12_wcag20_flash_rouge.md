# Note de lecture : WCAG 2.0, seuils de flash et définition de travail du flash rouge

- Adresse : https://www.w3.org/TR/WCAG20/ (glossaire, « general flash and red flash thresholds »).
- Statut lu en tête du document : « W3C Recommendation 11 December 2008 ». Texte remplacé par
  WCAG 2.1 puis 2.2 ; cité ici comme historique.
- Date de lecture : 2026-12-06 (seule la définition des seuils et ses notes ont été relues, par
  extraction de la page ; le reste du document n'a pas été relu pour cette note).
- Nature : texte normatif de son temps. Citations courtes, en anglais, mot pour mot.

## Points lus

- Seuils, flash général, flash rouge (« any pair of opposing transitions involving a saturated
  red ») et exception du motif fin : même contenu que dans WCAG 2.2 (note 01).
- Note 3, définition de travail du flash rouge : pour l'un des deux états ou les deux,
  « R/(R+ G + B) >= 0.8 », et « the change in the value of (R-G-B)x320 is > 20 » ; les valeurs
  négatives de (R − G − B) × 320 sont ramenées à zéro ; R, G et B vont de 0 à 1 comme dans la
  définition de la luminance relative (composantes linéarisées).

## Ce que l'équipe en retient

WCAG 2.2 a remplacé la seconde condition par une différence de chromaticité de plus de 0,2 dans le
diagramme CIE 1976 UCS (note 01). La condition de WCAG 2.0 excluait les rouges très sombres :
entre le noir et un rouge pur (G = B = 0), il faut R linéaire > 20 / 320 = 0,0625, soit un code
rouge de 71 ou plus (CALCUL ; code 70 : 0,0612 ; code 71 : 0,0630). L'outil applique WCAG 2.2 avec
la convention D7 (noir à la chromaticité du blanc D65), ce qui fait compter comme flash rouge une
alternance entre le noir et un rouge de code 20 (TEST t12) : faux positif documenté, choix
conservateur gardé (rapport, § 7).
