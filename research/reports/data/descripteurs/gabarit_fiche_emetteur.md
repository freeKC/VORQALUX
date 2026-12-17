# Fiche d'émetteur : <nom de la configuration>

Gabarit vierge. Méthodes : `docs/reports/DESCRIPTEURS_methodes_de_mesure.md` § 3 (règles R-1 à
R-9) et § 4 (E-1 à E-9). Une fiche par **configuration** (afficheur, façon d'émettre, mode,
réglages) : changer l'un de ces éléments fait une autre fiche (complément du 2026-12-06 : « Les
différentes configurations seront qualifiées séparément. »).

Règles de remplissage :

- chaque valeur porte « nominal », « mesuré » ou « déclaré » (indiqué par l'opérateur, sans relevé
  ni annonce du système ; ne juge aucun critère) ; une valeur mesurée cite sa méthode (E-n), la
  date et ses pièces ; une valeur calculée porte CALCUL et nomme ses entrées ;
- « inconnu » s'écrit sous l'une des quatre formes : « inconnu (NOT RUN) », « inconnu (instrument
  absent) », « inconnu (non exposé) », « inconnu (sans objet) » ; jamais une estimation à sa place ;
- incertitude et nombre de relevés pour toute valeur mesurée ; « mesure ponctuelle » s'il n'y en a
  qu'un ;
- aucun numéro de série, aucune adresse, aucun nom de compte, aucun chemin absolu de la machine.

## 1. Identification

| Champ | Valeur |
|---|---|
| Nom de la configuration (par exemple EM-N, EM-F, EU-REF plein écran) | |
| Classe (EU-REF, EU-N, EU-T, EU-V, autre) | |
| Afficheur : modèle (nom EDID ou fiche), type (E-5) | |
| Façon d'émettre (plein écran natif, fenêtre d'application, fenêtre de navigateur, autre) | |
| Système et version ; processeur graphique de sortie (identifiant PCI admis) | |
| Émetteur : binaire, version, SHA-256, commit | |
| Date et heure des relevés | |
| Conditions (R-6) : alimentation, session ouverte, calcul de fond, éclairage ambiant déclaré, reflets | |

## 2. Descripteurs (ADR 0017 § 4.1)

| Descripteur | Valeur | Unité | Nominal / mesuré | Méthode ou source | Incertitude | Relevés | Étiquette | Pièces |
|---|---|---|---|---|---|---|---|---|
| E-1 Surface réellement disponible (largeur × hauteur, position) | | px physiques | | E-1 | | | | |
| E-1 Contrôle de capture du bureau (pixels comparés, écarts) | | px | | E-1, étape 2 | | | | |
| E-2 Définition native de la dalle | | px | | E-2 | | | | |
| E-2 Mode du bureau ; taille du signal | | px | | E-2 | | | | |
| E-2 Facteur d'échelle du système | | sans unité | | E-2 | | | | |
| E-3 f_nom (rationnelle ; entière du système) | | Hz | nominal | E-3, étape 1 | | | | |
| E-3 f_mes (médiane et étendue des émissions témoins ; (presents − 1) / span_s) | | Hz | | E-3, étape 2 | | | | |
| E-3 C_exp(h) à la tenue h = … | | états/s | | E-3, étapes 2 et 3 | | | | |
| E-3 Part d'états prolongés ; prolongés incertains ; rafraîchissements manqués estimés | | % ; % ; nombre | | E-3 | | | | |
| E-3 C_vue(h) et états jamais vus (récepteur nommé ; convention de l'étape 4) | | états/s ; nombre | | E-3, étape 4 | | | | |
| E-3 États déchirés (mode de présentation ; comptage côté caméra) | | état ; nombre | | E-3, étape 2 | | | | |
| E-3 Fréquence réelle de la dalle (si contrôlée) | | Hz | | E-3, étape 5 | | | | |
| E-4 Orientation ; rotation (relevée ou déclarée) ; changements pendant l'émission | | catégorie ; degrés ; nombre | | E-4 | | | | |
| E-5 Type d'afficheur | | catégorie | déclaré | E-5 | | | | |
| E-6 Dimensions physiques de la surface | | mm × mm | | E-6 | | | | |
| E-6 Taille annoncée (EDID) | | cm × cm | nominal | E-6 | ± 0,5 cm | | | |
| E-7 Pas de pixel horizontal ; vertical | | mm | | E-7 | | | | |
| E-8 Luminance du blanc ; du noir (centre et quarts) | | cd/m² | | E-8 | | | | |
| E-8 Rapport relatif blanc / noir (substitut 1, linéarisé) | | sans unité | | E-8, substitut 1 | | | | |
| E-8 Réglage de luminosité ; luminosité automatique ; adaptation au contenu | | % ; oui ou non | | E-8 | | | | |
| E-9 Technologie (LCD, OLED, projection, autre) | | catégorie | | E-9, point 1 | | | | |
| E-9 Revêtement (brillant, mat) | | catégorie | | E-9, point 2 | | | | |
| E-9 HDR ; gestion automatique des couleurs ; VRR | | état | | E-9, point 6 | | | | |
| E-9 Modulation du rétroéclairage (fréquence ; profondeur estimée) | | Hz ; % | | E-9, point 3 | | | | |
| E-9 Réponse temporelle (transition 10 à 90 %) | | ms | | E-9, point 4 | | | | |
| E-9 Courbe de tons (pièce) | | | | E-9, point 5 | | | | |

## 3. Cas de la fenêtre (à remplir pour une fenêtre seulement, méthode § 4.10)

| Contrôle | Résultat | Pièce |
|---|---|---|
| 1. Mode de conscience du DPI du processus | | |
| 2. Taille de la zone cliente relue (px physiques) ; taille en unités logiques | | |
| 3. Capture du bureau comparée à l'image émise (écarts) | | |
| 4a. Mode du bureau = définition native de la dalle | | |
| 4b. Taille du signal = taille de la source | | |
| 4c. Damier de 1 pixel filmé de près (au moins 3 pixels capteur par pixel d'écran) : net, sans moiré | | |
| Position de la fenêtre dans l'écran | | |
| Fréquence de l'hôte pendant l'émission | | |

## 4. Ce qui reste inconnu et pourquoi

| Descripteur | Forme d'« inconnu » | Ce qui le fermera |
|---|---|---|
| | | |

## 5. Pièces et commandes

Commandes exactes, fichiers produits et leurs SHA-256, script qui régénère le tableau du § 2.
