# Note de lecture : classe WMI des paramètres de base d'un moniteur

- Titre : « WmiMonitorBasicDisplayParams class ».
- Adresse : https://learn.microsoft.com/en-us/windows/win32/wmicoreprov/wmimonitorbasicdisplayparams
  (page mise à jour par l'éditeur le 2021-01-07).
- Date de lecture : 2026-12-07 (page lue en entier).
- Nature : documentation officielle de l'éditeur du système.

## Points lus

- « Data in this class corresponds to data in the Basic Display Parameters/Features block of Video
  Electronics Standard Association (VESA) Enhanced Extended Display Identification Data (E-EDID)
  standard. »
- `MaxHorizontalImageSize`, `MaxVerticalImageSize` : « Maximum horizontal image size in
  centimeters » (entiers sur 8 bits).
- Remarque : ces valeurs sont les dimensions d'image maximales que le moniteur sait afficher pour
  l'ensemble de ses modes ; la dimension « is rounded to the nearest centimeter » ; « if either or
  both of these fields are zero, then the system makes no assumptions about the display size. For
  example, the size of a projection display may be undetermined. »
- `DisplayTransferCharacteristic` : « Display transfer characteristic (100*Gamma-100) ».

## Ce que l'équipe en retient

1. La taille annoncée par le moniteur est une valeur NOMINALE, au centimètre près : sur une
   largeur de l'ordre de 30 cm, l'arrondi seul fait jusqu'à ± 0,5 cm, soit environ ± 1,7 % sur le
   pas de pixel qu'on en déduit (CALCUL : 0,5 / 30).
2. Une valeur nulle se publie « inconnu (non annoncé par l'afficheur) », jamais 0 mm.
3. Le bloc des descripteurs détaillés de l'EDID porterait, selon des sources secondaires non lues
   ici, une taille en millimètres : NON VÉRIFIÉ (texte VESA non lu, note 13).
4. Aucun appel à WMI n'existe dans le dépôt (`apps/desktop/src/displays.rs` ne lit que le nom du
   moniteur par `QueryDisplayConfig`) : outil à ajouter (backlog proposé `IND-I2-08`).
