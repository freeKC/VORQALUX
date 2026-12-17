# Émetteur Web : premiers essais physiques, navigateur vers téléphone (2026-12-16)

Deux essais à la main, le 2026-12-16 vers 11 h 10, de l'émetteur Web expérimental
(`web/sender`, module WebAssembly `crates/web-tx`, branche `lot/web-emission` à `ae936f5`) vers
l'application Android. Ce sont les premières trames de cet émetteur affichées par un navigateur
et les premières reçues par une caméra : ligne QUAL-WEB-02 du backlog.

Nature des résultats : MESURE physique pour la réception (fichier reconstruit, empreinte relue
sur le téléphone) ; ESTIMATION pour la durée et le débit du second essai (bornes ci-dessous).
Exécutions uniques, sans répétition : aucun de ces nombres n'est une moyenne.

## Matériel et réglages

| Élément | Valeur |
|---|---|
| Émetteur | page `index.html` du paquet (`bash tools/build-web.sh`), servie en local, adresse `#fenetre` (émission dans la fenêtre, pas en plein écran) |
| Navigateur | Chrome 159, fenêtre d'environ 3174 × 1606 pixels physiques |
| Écran | dalle du portable, 3200 × 2000, 120 Hz, échelle Windows 200 %, HDR inactif |
| Format émis | celui du parcours simple « Envoyer » d'Android (programme `c2:3x4,c2:2x3,c4:3x4,c6:0x5`, 50 ms par état), sans réglage |
| Récepteur | Samsung Galaxy S24+ (SM-S926B), Android 17, application `com.vorqalux.app` 0.3.1 de débogage (main à `5f3393c`), bouton « Recevoir », réglages par défaut |
| Tenue | téléphone tenu à la main, face à l'écran, de l'ordre de 40 à 60 cm (non mesuré) |
| Fichiers | octets aléatoires, 614 400 octets puis 8 388 608 octets |

## Résultats

| Essai | Fichier | Verdict du récepteur | Empreinte SHA-256 | Côté navigateur |
|---|---|---|---|---|
| 1 | 600 Kio | PASS, fichier reconstruit | `71c3f7a9…b144`, identique à celle affichée par la page | 501 images montrées à l'arrêt, 0 prolongée, écran mesuré à 120,0 Hz |
| 2 | 8 Mio | PASS, fichier reconstruit ; le récepteur note « temps réel non tenu : 67 états perdus (0 abandonné, 67 jamais vus) » | `10799dbb…ae53`, identique | 1001 images montrées au relevé, 0 prolongée, 120,0 Hz |

Essai 1 : fichier complet 3,7 s après la confirmation des verrous de la caméra (la caméra avait
été relancée plusieurs fois pendant la mise en place ; l'instant du début d'émission n'a pas été
relevé). Pas de débit calculé.

Essai 2 : l'émission a commencé entre 11 h 12 min 00,2 s et 11 h 12 min 03,9 s (horloge du
poste : instants pris avant et après le clic de démarrage) ; le fichier a été déclaré complet à
11 h 12 min 38,55 s (horloge du téléphone, en avance de 0,13 s sur celle du poste, écart mesuré
après l'essai à 0,15 s près). Durée de bout en bout : 34,5 à 38,3 s, soit un débit utile de
fichier de **214 à 237 Kio/s** (ESTIMATION bornée, 8 192 Kio divisés par la durée). L'accord de
réception a été donné sur le téléphone 4 à 7 s après le début de l'émission.

L'arrêt par le bouton « Arrêter » de la page a été immédiat dans les deux essais.

## Revalidation après correction, le même jour vers 11 h 55

Paquet reconstruit à la tête corrigée de la branche (après la relecture : conformité à la
politique de sécurité du site, plus de redémarrage par double appui, robustesse). Mêmes appareils.

| Essai | Résultat |
|---|---|
| Plein écran, fichier de 1 Mio (trame de 3158 × 1614 pixels, module 20) | PASS, fichier reconstruit, SHA-256 `83a07592…9fa4` identique ; émission commencée entre 11 h 53 min 09,3 s et 12,7 s, fichier complet à 11 h 53 min 14,0 s : moins de 5 s ; 0 état prolongé |
| Arrêt par la touche Échap pendant l'émission en plein écran | arrêt immédiat, sortie du plein écran, état « arrêté », aucun bouton de démarrage affiché |
| Arrêt par appui au centre de la zone, puis trois appuis au même endroit 0,14, 0,27 et 0,39 s plus tard (clics bruts aux coordonnées, fenêtre réelle) | aucun redémarrage ; boutons « Envoyer de nouveau… » et « Choisir un autre fichier » inactifs juste après l'arrêt, actifs 2,5 s plus tard ; un appui tardif au même endroit ne redémarre rien |

Le redimensionnement de la fenêtre pendant une réception n'a pas été essayé à l'écran : NOT RUN
(contrôle logiciel seulement).

## Ce que ces essais ne disent pas

- Une seule configuration : un navigateur, un écran, un téléphone, une distance, la main.
- Un seul essai en plein écran (1 Mio, revalidation ci-dessus) ; pas de redimensionnement en
  cours d'émission, pas d'écran à 60 Hz, pas de Firefox ni de Safari, pas de téléphone comme
  émetteur Web : NOT RUN.
- Les 67 états jamais vus du second essai ne sont pas expliqués (cadrage à la main, cadence de
  capture, ou présentation du navigateur) : à examiner avec la trace du récepteur.
- Le débit est celui du réglage par défaut grand public, pas celui des réglages denses des
  séances de laboratoire ; les deux ne se comparent pas.

## Pièces

Hors dépôt, sur le poste : `C:/vorqalux_tmp/essai_web/` (journaux du téléphone
`logcat_essai1.txt` et `logcat_essai2.txt`, enregistrements de l'écran du téléphone et de
l'écran du poste pendant le second essai, fichiers d'essai et leurs empreintes).
