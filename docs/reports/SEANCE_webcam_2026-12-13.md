# Séance du 2026-12-13 au soir : téléphone vers webcam intégrée d'un PC

Date : 2026-12-13. Nature de la preuve : **matériel réel** (écran du téléphone filmé par la webcam
intégrée d'un portable). Verdict : un fichier de 1 048 576 octets **reconstruit**, SHA-256 identique,
à 36,7 Kio/s sur les secondes utiles, sans aucun changement du format optique. Essais informels, non
préenregistrés. Antécédent : [les deux essais du même jour](ESSAIS_telephone_webcam_2026-12-13.md),
sans fichier reconstruit dans ce sens.

## Montage commun

| Élément | Valeur |
|---|---|
| Émetteur | Galaxy S24+ tenu à la main, application Android, FF1-H en plein écran sans habillage |
| Trame | 2938 × 1344, module 20, environ 20 états par seconde, 119,9 Hz |
| Récepteur | application Windows, webcam intégrée d'un portable, décodage en temps réel sur le PC |
| Réglage | seuil de pureté 0,70 |
| Fichiers | aléatoires, d'empreinte SHA-256 connue, un fichier neuf par essai |
| Règle de mesure | débit compté seulement quand la caméra reçoit : depuis l'attache, ou sur les secondes utiles du bilan |

## Étapes

**Étape 1.** Programme de référence `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, capture 1280 × 720 à 30 i/s, pose
automatique.
- MESURE : fichier de 200 000 octets reconstruit, SHA-256 identique, en 205,7 s ; premier fichier
  reconstruit dans ce sens. CALCUL : environ 1 Kio/s.
- MESURE : 6 126 images, trame verrouillée sur 95 %, bandeau lu sur 83 % ; 513 blocs décodés, tous
  c8:0 ; 8 835 blocs des types fins non convergés ; 0 CRC faux. Blocs par état côté émetteur : c2:3
  31, c2:2 32, c4:3 7 (41 symboles), c8:0 1 (2 symboles). Seuls 41 % des états robustes émis sont
  captés.

**Essai écarté.** Le même fichier réémis a été rendu en moins d'une seconde par la reprise du magasin
persistant (session reprise) : pas une mesure. D'où la règle d'un fichier neuf par essai.

**Étape 2.** Même programme, capture 1920 × 1080 à 30 i/s, pose manuelle -7 (7,8 ms).
- MESURE : 100,7 s, arrêt à la main à 802 symboles sur 1 024. c8:0 401 blocs décodés sur 430
  (430 états vus, environ 98 % des états robustes émis après l'attache) ; c4:3 0 sur 306 ; c2:3 0
  sur 1 482.
- MESURE : 11,4 symboles/s sur 70 s, 12,6 en fin d'essai. CALCUL : plafond de 12,5 symboles/s
  (2 symboles × 5 états sur 16 × 20 états/s).
- Lecture : la pose automatique, trop longue, mêlait deux états successifs de 50 ms ; le 1080p ne
  rend pas c4:3 lisible.

**Étape 3.** Programme sonde `c4:0x4,c6:0x4,c8:0x4,c8:3x4`, mêmes réglages de capture, fichier de
200 000 octets.
- MESURE : fichier reconstruit. c8:0 82 blocs sur 86 ; c6:0 219 sur 258 ; c8:3 0 sur 15 ; c4:0 0
  sur 105.
- Réserve : session reprise, 304 symboles étaient déjà en magasin. MESURE : 720 symboles neufs en
  16,5 s (CALCUL : environ 44 symboles/s). Aucun débit de fichier n'est retenu pour cet essai.

**Étape 4.** Programme `c6:0x12,c6:1x2,c6:2x2`, fichier de 1 048 576 octets, session neuve.
- MESURE : fichier reconstruit, SHA-256 identique. c6:0 1 607 blocs sur 1 830 (88 %) ; c6:1 0 sur 69 ;
  c6:2 0 sur 72.
- MESURE : session attachée à 41,5 s (l'opérateur se replaçait), fichier complet à 81,6 s.
  CALCUL : 25,5 Kio/s depuis l'attache ; 20,6 Kio/s sur les 49,7 s utiles du bilan.

**Étape 5.** Programme `c6:0x16`, gain de la webcam au maximum du pilote (128), fichier de
1 048 576 octets, session neuve.
- MESURE : fichier reconstruit, SHA-256 identique. c6:0 1 613 blocs sur 1 680 (96 %) ; 560 états
  décodés, 13 jamais vus ; luminance moyenne 53,5 (25 à l'étape 4).
- MESURE : attachée à 6,4 s, complet à 33,3 s. CALCUL : 38,0 Kio/s depuis l'attache ; 36,7 Kio/s sur
  les 27,9 s utiles du bilan.
- CALCUL de l'émetteur : débit net de ce programme 36,3 Kio/s ; le plafond du programme est atteint.

## Récapitulatif

| Étape | Programme | Capture | Fichier | Résultat | Débit retenu |
|---|---|---|---|---|---|
| 1 | référence | 720p, pose auto | 200 000 o | reconstruit en 205,7 s | environ 1 Kio/s |
| 2 | référence | 1080p, pose -7 | 1 024 symboles requis | arrêté à 802 | 11,4 à 12,6 symboles/s |
| 3 | sonde | 1080p, pose -7 | 200 000 o | reconstruit, session reprise | aucun |
| 4 | `c6:0x12,c6:1x2,c6:2x2` | 1080p, pose -7 | 1 048 576 o | reconstruit | 20,6 Kio/s utiles |
| 5 | `c6:0x16` | 1080p, pose -7, gain 128 | 1 048 576 o | reconstruit | 36,7 Kio/s utiles |

## Lecture et limites

- Cette webcam lit c8:0 et c6:0, aucun code plus dense ni aucun c4.
- Trois leviers, tous hors format : pose courte, 1080p et gain côté récepteur ; programme adapté
  côté émetteur.
- Limites : une seule webcam, un seul téléphone, une seule séance ; opérateur à main levée ;
  distance non relevée ; essais non préenregistrés (informels).

## Suites (sans résultat à ce jour)

- Réglages de capture par défaut du récepteur Windows.
- Part de c6:0 dans le programme émis par défaut : à décider, avec mesure de régression sur un
  téléphone récepteur.

Origine des chiffres : bilans écrits par l'application Windows sur le poste d'essai, non versés au
dépôt.
