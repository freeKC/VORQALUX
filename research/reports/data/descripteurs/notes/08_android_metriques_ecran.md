# Note de lecture : métriques d'affichage Android

- Titre : « DisplayMetrics » (référence de l'API Android).
- Adresse : https://developer.android.com/reference/android/util/DisplayMetrics
- Date de lecture : 2026-12-07 (page lue en entier).
- Nature : documentation officielle de l'éditeur du système.

## Points lus

- « For UI layout, obtain WindowMetrics from WindowManager.getCurrentWindowMetrics(). DisplayMetrics
  should only be used for obtaining display related properties, such as xdpi and ydpi ».
- `xdpi`, `ydpi` : « The exact physical pixels per inch of the screen in the X dimension » (et Y).
- `density` : « The logical density of the display » ; « This value does not exactly follow the
  real screen size (as given by xdpi and ydpi) ».
- `densityDpi` : densité exprimée en points par pouce, prise parmi des valeurs quantifiées
  (`DENSITY_…`).

## Ce que l'équipe en retient

1. Pour un émetteur sur téléphone (classe EU-T), le pas de pixel NOMINAL se déduit de `xdpi` et
   `ydpi` (pas = 25,4 / xdpi mm), jamais de `density` ni de `densityDpi`, qui sont des valeurs
   d'interface quantifiées.
2. « exact » est le mot de la documentation ; la valeur reste annoncée par le fabricant et se
   confirme par la mesure (méthode E-7 du rapport), comme sur ordinateur.
3. La surface réellement disponible d'une application se lit dans les métriques de fenêtre
   (`WindowMetrics`), qui retirent les zones réservées du système selon la documentation citée par
   la page ; le détail de `WindowMetrics` n'a pas été lu ici : NON VÉRIFIÉ.
