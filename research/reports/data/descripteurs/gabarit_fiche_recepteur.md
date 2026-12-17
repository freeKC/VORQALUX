# Fiche de récepteur : <appareil>, prise <identifiant>

Gabarit vierge. Méthodes : `docs/reports/DESCRIPTEURS_methodes_de_mesure.md` § 3 (règles R-1 à
R-9) et § 5 (R-1 à R-8). La partie A décrit **l'appareil dans un mode** ; la partie B décrit
**une prise** (surface effective, résolution optique réelle, bruit, cadence utile et mouvement
changent d'une prise à l'autre). Arbitrage § 1 : « La résolution nominale ne suffit pas à
caractériser un récepteur. »

Règles de remplissage : celles du gabarit d'émetteur (nominal, mesuré ou déclaré ; quatre formes
d'« inconnu » ; incertitude et nombre de relevés ; aucun numéro de série ni adresse). Une valeur
hors ligne (repli, décodage sur PC) se publie sous ce nom, jamais comme une valeur temps réel.

## A. Appareil et mode

| Champ | Valeur | Nominal / mesuré | Source | Étiquette |
|---|---|---|---|---|
| Classe (RU-REF, RU-W, RU-N, RU-T, RU-A, RU-I, RU-X, autre) | | | | |
| Modèle ; système et version ; pilote ou micrologiciel ; interface (USB 2 ou 3) | | | | |
| Logiciel de réception : nom, version, SHA-256 ; voie (temps réel ou enregistrement puis hors ligne) | | | | |
| Capteur : photosites ; dimensions physiques ; focale ; ouverture | | nominal | | |
| Source des horodatages (mesurée, déduite d'une cadence ; base de temps) | | | | |
| Pose et ISO manuels possibles ; traitements offerts (NR, accentuation, stabilisation, distorsion) | | nominal | | |
| R-1 Modes offerts (taille, cadence, format) | | nominal | | |
| R-6 Formats offerts pour le mode retenu (brut, MJPEG, H.264…) | | nominal | | |
| R-8 Processeur : cœurs, classes, fréquences nominales ; mémoire | | nominal | | |
| R-8 R_calc (CU-4) : un fil, toute la chaîne, état bridé, pire de trois | | | | |
| R-8 Coût par étage (p50, p95), fils occupés, mémoire du processus, état thermique | | | | |

## B. Prise

| Descripteur | Valeur | Unité | Nominal / mesuré | Méthode | Incertitude | Relevés | Étiquette | Pièces |
|---|---|---|---|---|---|---|---|---|
| Émission filmée (configuration d'émetteur, fiche citée) ; étiquette ; programme ; tenue d'états | | | | | | | | |
| Distance écran-caméra mesurée (mètre ruban, ± 1 cm) ou « inconnu (NOT RUN) » ; éclairage et reflets déclarés | | cm | mesuré ; déclaré | R-3, point 4 | ± 1 cm | | | |
| R-1 Demandé (taille, cadence, format) | | | nominal | R-1 | | | | |
| R-1 Obtenu (taille lue dans les images ; cadence capteur) | | | mesuré | R-1, R-5 | | | | |
| R-2 Échelle s : médiane, minimum, maximum (pixels de mode par pixel d'écran) | | sans unité | | R-2 | | | | |
| R-2 Échelle en équivalent 4K | | sans unité | | R-2 | | | | |
| R-2 Contrôle de cohérence : la colonne d'échelle varie d'une image à l'autre ; étendue | oui / non ; % | | | R-2 | | | | |
| R-2 Parts de la largeur et de la hauteur couvertes | | % | CALCUL | R-2 | | | | |
| R-2 Images verrouillées ; images à quatre marqueurs ; résidu de recalage | | % ; % ; px | | R-2 | | | | |
| R-3 w50 et w10, barres verticales et horizontales (px d'écran ; px de mode) | | px | | R-3 | | | | |
| R-3 Même chose sur les images à faible flou de bougé (statique) | | px | | R-3, point 3 | | | | |
| R-3 Distance de mise au point rapportée et son étendue ; distance mesurée (mètre ruban) | | dioptries ; cm | | R-3, point 4 | | | | |
| R-3 Traitements effectifs (NR, accentuation, stabilisation, distorsion) | | état | | R-3, point 5 | | | | |
| R-3 Indice opérationnel : plus petite cellule décodée sans perte de bloc | | px | | R-3, point 6 | | | | |
| R-4 σ par niveau ; SNR blanc / noir | | codes ; dB | | R-4 | | | | |
| R-4 Erreur dure ; information mutuelle par cellule (taille de cellule) | | % ; bit | | R-4 | | | | |
| R-5 Cadence capteur ; cadence enregistrée ; cadence utile | | i/s | | R-5 | | | | |
| R-5 Intervalles (médiane, p99, maximum) ; images perdues ; plus longue série | | ms ; nombre | | R-5 | | | | |
| R-5 États jamais vus | | nombre | | R-5 | | | | |
| R-6 Codec effectif ; débit binaire (médiane, p10, p90) ; bits par pixel ; tables de quantification (pièce) | | Mbit/s ; octets par image | | R-6 | | | | |
| R-7 Tenue | | catégorie | déclaré | R-7 | | | | |
| R-7 Brut de la prise disponible pour `bords.py` (sinon vitesse, rotation et flou : « inconnu (NOT RUN) ») | oui / non | | | R-7 | | | | |
| R-7 Vitesse du centre (médiane, p95, maximum) | | px éq. 4K/s | | R-7 | | | | |
| R-7 Étendue d'échelle par seconde ; rotation | | % ; degrés | | R-7 | | | | |
| R-7 Flou de bougé à la pose de la prise | | px d'écran | CALCUL | R-7 | | | | |
| R-7 Obturateur déroulant (durée de lecture) | | ms | | R-7 | | | | |
| R-8 État thermique et températures début et fin ; charge de calcul pendant la prise | | °C ; fils | | R-8 | | | | |

## C. Ce qui reste inconnu et pourquoi

| Descripteur | Forme d'« inconnu » | Ce qui le fermera |
|---|---|---|
| | | |

## D. Pièces et commandes

Commandes exactes, jeux de capture (ou leur empreinte), rapports de décodage, script qui régénère
les tableaux A et B.
