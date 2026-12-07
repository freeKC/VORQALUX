# Note de lecture : mise à l'échelle des applications de bureau sous Windows (DPI)

- Titre : « High DPI Desktop Application Development on Windows ».
- Adresse : https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows
  (page datée du 2026-09-10 par l'éditeur).
- Date de lecture : 2026-12-07 (page lue en entier).
- Nature : documentation officielle de l'éditeur du système.

## Points lus

- « By default, the system considers desktop applications DPI unaware and bitmap-stretches their
  windows. »
- Mode « DPI Unaware » : rendu à 96 DPI (100 %) ; sur un écran à plus de 96 DPI, « Windows will
  stretch the application bitmap to the expected physical size. This results in the application
  appearing blurry. »
- Mode « System DPI Awareness » : l'application prend le DPI de l'écran principal à l'ouverture de
  session ; déplacée vers un écran d'une autre échelle, elle est de nouveau étirée.
- Mode « Per-Monitor V2 » : « The application seeing the raw pixels of each display » ; « The
  application never being bitmap scaled by Windows ».
- Mode « Per-Monitor V1 » : « The application sees all displays in physical pixels (see
  virtualization) ».
- Virtualisation : « if a DPI-unaware thread queries the screen size while running on a high-DPI
  display, Windows will virtualize the answer given to the application as if the screen were in 96
  DPI units » ; l'éditeur reconnaît que la liste des appels qui rendent des valeurs virtualisées
  « is not currently sufficiently documented by Microsoft ».
- Appels qui dépendent du DPI : `GetDpiForMonitor`, `GetDpiForWindow`, `GetSystemMetricsForDpi`,
  `AdjustWindowRectExForDpi`.

## Ce que l'équipe en retient

1. Une fenêtre n'est faite de pixels physiques que si le processus est au moins « per-monitor
   DPI aware » ; sinon Windows l'étire et la mire émise n'arrive pas pixel pour pixel sur l'écran.
2. Une taille lue par un fil non « per-monitor » peut être virtualisée : la taille de la fenêtre
   se relit dans un contexte « per-monitor » et se confirme par une capture du bureau (méthode
   E-1 du rapport).
3. La page ne dit rien du cas où le mode d'affichage du bureau diffère de la définition native de
   la dalle (mise à l'échelle par le processeur graphique ou par le moniteur) : ce cas se traite
   à part (rapport, § 4.10, point 4), sans source de l'éditeur lue ici : NON VÉRIFIÉ.
