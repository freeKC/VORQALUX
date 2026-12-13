# Essais du 2026-12-13 : téléphone vers webcam intégrée d'un PC

Date : 2026-12-13. Nature de la preuve : **matériel réel** (écran du téléphone filmé par la webcam
intégrée d'un portable). Verdict : la chaîne fonctionne de bout en bout au niveau du type le plus
robuste ; **aucun fichier reconstruit** dans ce sens à cette date.

## Montage

| Élément | Valeur |
|---|---|
| Émetteur | Galaxy S24+ tenu à la main, application Android, émission FF1-H sous l'habillage de l'application |
| Trame | 2528 × 1344, module 20, programme de référence `c2:3x4,c2:2x3,c4:3x4,c8:0x5` |
| Cadence | 119,88 Hz, environ 20 états par seconde |
| Récepteur | écran Recevoir de l'application Windows, webcam intégrée d'un portable, 1280 × 720 à 29 images/s |
| Réglage | seuil de pureté par défaut 0,70 |

## Essai 1 : sans aperçu de la caméra (visée à l'aveugle)

- MESURE : 549,9 s, 16 009 images ; trame verrouillée sur 2 096 images (13 %), bandeau lu sur 633 (4 %).
- MESURE : 453 états décodés ; 121 blocs décodés sur 2 984 montrés (2 730 non convergés, 133 effacés,
  0 CRC faux), soit 242 symboles.
- MESURE : manifeste reçu ; fichier annoncé de 76 727 505 octets (293 chunks), 0 chunk vérifié.

## Essai 2 : avec l'aperçu de la caméra

- MESURE : 148 s, 4 405 images ; trame verrouillée sur 88 % des images, bandeau lu sur 72 %.
- MESURE : 1 037 états ; 526 blocs décodés, soit 1 052 symboles utiles sur 8 200 nécessaires.
- MESURE : fichier de 1 933 548 octets (8 chunks) ; essai arrêté à la main avant la fin.
- CALCUL : environ 7 symboles par seconde, environ 1,8 Kio/s.

## Lecture

- MESURE : dans les deux essais, seuls des blocs du type le plus robuste (c8:0) sont décodés.
- CALCUL : sous l'habillage, ce type porte 1 bloc de 2 symboles par état, sur 5 états de 16, soit au
  mieux 2 × 5/16 × 20 = 12,5 symboles par seconde.
- L'aperçu règle la visée (13 % puis 88 % d'images verrouillées) ; la limite devient la part du type
  robuste dans le programme et la résolution de la capture.
- Aucun fichier reconstruit dans ce sens (téléphone vers webcam) à cette date.

## Suites prévues (sans résultat à ce jour)

- Émission en plein écran, sans habillage.
- Capture en 1920 × 1080.
- Programme à plus forte part de type robuste.

## Origine des chiffres

Bilans écrits par l'application Windows sur le poste d'essai, non versés au dépôt.
