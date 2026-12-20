# Séance physique du 2026-12-20 au soir : mise au point Android corrigée, émetteur Web du site

Séance guidée par la voix, le 2026-12-20 de 20 h 01 à 20 h 26, téléphone tenu à la main par le
propriétaire. Elle fait suite à celle de l'après-midi (application 0.3.3 du Play Store, sessions de
réception aveugles, entrée « SÉANCE PHYSIQUE du 2026-12-20, état vers 16 h 50 » de `STATUS.md`) et
essaie sur téléphone la correction de la mise au point Android (ligne IND-I2-27 du backlog), puis
plusieurs demandes du premier intégrateur (ligne QUAL-I2-09 : R3, R7, R17).

Nature des résultats : **MESURE** quand le fait est lu dans le journal du téléphone (étiquettes
`VQ-Fast`, `VQ-FastVM`, `VQ-FastCamera`) ou dans les événements de la page émettrice ; **DÉDUIT**
quand il en est tiré par raisonnement ; **ESTIMATION** pour les deux débits calculés ; **NOT RUN**
pour ce qui n'a pas été fait. Chaque essai a été fait une fois : aucun nombre n'est une moyenne.
L'horloge du téléphone et celle du poste ne sont pas recalées entre elles ; les durées ci-dessous
sont prises sur une seule horloge, sauf mention contraire.

## Matériel et réglages

| Élément | Valeur |
|---|---|
| Émetteur | page « Essayer » de vorqalux.com (émetteur Web en ligne), Chrome du poste, dalle du portable 3200 × 2000 à 120 Hz (la page relève 119,93 à 120,02 Hz) |
| Trame | plein écran 3184 × 1650 ; dans la page 2880 × 1094 ; module 20, 50 ms par état |
| Programmes | Standard `c2:3x4,c2:2x3,c4:3x4,c6:0x5` : 604,1 à 604,6 Kio/s annoncés (`netKiBs`) en plein écran, 285,4 dans la page ; Rapide `c2:3x10,c2:0x6` : 1007,6 Kio/s en plein écran, 482,0 dans la page |
| Récepteur | Samsung Galaxy S24+ (SM-S926B), tenu à la main |
| Application corrigée | `vorqalux-debug-mise-au-point-6.apk`, paquet `com.vorqalux.app.debug` (« VORQALUX debug », versionName 0.3.3, versionCode 7), build `debug`, SHA-256 `24e2ea52fbc793a4d5d8815477d6591e8d467f9f6c766cf8031c34c1984e8407` (relu sur le fichier après la séance) ; construite depuis `861c41d`, même code que `0af76a4` (qui n'ajoute que le CHANGELOG et le backlog) et que la fusion `f11b681` ; contient l'écran texte et lien de l'ADR 0019 |
| Application publiée | VORQALUX 0.3.3 (versionCode 7) de Google Play, installée à côté |
| Fichiers | démonstration 716 306 octets (`b2efec55…2375`) ; aléatoires 4 194 304 octets (`4ada8e01…5c27`) et 16 777 216 octets (`dc01bf73…be92`) ; note de texte de 76 octets (`50e91dbd…0e1c`) ; lien de 37 octets (`e5e19df7…5f8b`) |

Pour chaque réception réussie, l'empreinte relue par le téléphone (`sha256_relu` de la ligne
« fin : PASS ») est celle que la page a calculée en préparant le fichier (événement `vorqalux-ready`) :
MESURE. Chaque fichier a ensuite été copié dans Téléchargements avec la taille attendue (ligne
« copie dans Téléchargements vérifiée »).

## Résultats

« Accepté » est l'appui sur « Accepter » relevé par le téléphone. La caméra recueille des états avant
cet appui : la durée « accepté → PASS » n'est donc pas une durée de transfert. « États perdus » reprend
la mention « temps réel NON TENU : N état(s) perdu(s) » de la ligne de fin ; « aucune » veut dire que
la ligne de fin n'en porte pas.

| Essai | Application | Émission | Fichier | Accepté (tél.) | Fin | Accepté → PASS | États perdus |
|---|---|---|---|---|---|---|---|
| exp5 A1, posé à plat puis visé | debug | Standard, plein écran | démonstration | 20:03:53.864 | PASS | 5,55 s | 90 (0 abandonné, 90 jamais vus) |
| exp5 B1, visé avant « Recevoir » | debug | idem | démonstration | 20:04:13.327 | PASS | 0,46 s | aucune |
| exp5 A2, posé à plat puis visé | debug | idem | démonstration | 20:05:46.509 | PASS | 1,28 s | aucune |
| exp5 B2, visé avant « Recevoir » | debug | idem | démonstration | 20:06:05.941 | PASS | 7,27 s | 47 (0, 47) |
| exp6, session restée ouverte (hors protocole) | debug | Standard, plein écran | démonstration | 20:08:43.935 | PASS | 0,43 s | aucune |
| exp6 C1, de près puis recul | debug | idem | démonstration | 20:09:10.300 | PASS | 1,41 s | 2 (1, 1) |
| exp6 C2, de près puis recul | debug | idem | démonstration | 20:09:45.183 | PASS | 1,42 s | 4 (3, 1) |
| exp6 D1, de près puis recul | Play 0.3.3 | idem | démonstration | jamais | rien en 30 s | sans objet | sans objet |
| exp6 D2, de près puis recul | Play 0.3.3 | idem | démonstration | jamais | rien en 30 s | sans objet | sans objet |
| exp6 C3, de près puis recul | debug | idem | démonstration | 20:12:44.509 | PASS | 0,52 s | 6 (4, 2) |
| exp7, détour de 15 s | debug | Standard, plein écran | 16 Mio | 20:17:28.611 | PASS | 47,86 s | 395 (0, 395) |
| exp7, note de texte | debug | idem | 76 octets | 20:18:37.730 | PASS, « contenu livré : Text » | 0,43 s | 1 (0, 1) |
| exp7, lien | debug | idem | 37 octets | 20:19:07.444 | PASS, « contenu livré : Link » | 0,49 s | aucune |
| exp8, Rapide plein écran | debug | Rapide, plein écran | 4 Mio | 20:23:53.959 | PASS | 4,15 s | aucune |
| exp8, Rapide dans la page | debug | Rapide, dans la page | 4 Mio | 20:24:21.974 | PASS | 7,51 s | aucune |
| exp8, arrêt puis reprise | debug | Standard plein écran, puis dans la page | 16 Mio | 20:24:55.722 | PASS | 65,34 s | aucune |

Bilan : application corrigée, 14 réceptions sur 14 sessions ouvertes, toutes avec SHA-256 identique
(dont deux essais nuls comme preuve, voir § 1) ; application 0.3.3 du Play Store, 0 sur 2 dans le
scénario de la contre-épreuve.

## 1. Viser après avoir touché « Recevoir » : la correction et la contre-épreuve

**exp5 (fiche d'essai du lot, étape 1).** Téléphone posé à plat sur le bureau au moment de
« Recevoir », puis visée de l'écran. Les deux essais A1 et A2 sont NULS comme preuve : relever le
téléphone a fait pivoter l'écran, donc relancé la caméra (une paire « caméra rapide relâchée » puis
« démarrage » à 20:03:52.757 et à 20:05:42.744, une seule à chaque fois, pas de boucle). La réception
a ensuite réussi, mais après une relance, ce que la 0.3.3 faisait déjà. MESURE du point pendant A1 :
8,41 dioptries au départ, téléphone à plat, objectif vers la table, puis l'AF a bougé seul à
5,13 et 4,13 dioptries ; après la relance, face à l'écran, 3,11 puis 3,04 dioptries au verrou. Pendant
A2, le point valait 3,03 puis 1,58 dioptries pendant la recherche, 2,83 puis 2,98 après la relance.
Les essais témoins B1 et B2 (visée avant « Recevoir », étape 4) ont été vus et acceptés en 1 et 3 s
selon le script, points à 3,04 et 1,95 dioptries.

**exp6 (contre-épreuve sans rotation).** Téléphone en paysage, collé à environ dix centimètres de
l'écran au moment de « Recevoir » (le point se fait de près), puis recul à distance normale sans le
tourner ; émission ininterrompue de 262,5 s (événement `vorqalux-stop`). MESURE :

- application corrigée, 3 sur 3 : point de départ 8,65, 12,64 et 13,04 dioptries (de près), encore
  10,08, 11,47 et 12,75 dioptries juste avant le recul ; au recul, l'AF a suivi seul et « signal vu »
  a été noté à 3,43, 2,98 et 3,48 dioptries ; le script a vu l'acceptation 2, 3 et 2 s après la fin
  de la consigne vocale de recul (relevé à la seconde, appui compris) ; « signal vu » est daté par le
  téléphone 6,4, 7,1 et 2,8 s après le début de cette consigne (deux horloges) ;
- application 0.3.3 du Play Store, 0 sur 2 : aucun fichier proposé dans les 30 s qui ont suivi la
  consigne de recul ; journal de la 0.3.3 : « capture : verrous confirmés » puis plus rien jusqu'à la
  fermeture. Le propriétaire a constaté de lui-même que l'image restait floue au recul (constat
  rapporté, pas dans le journal).

C'est la reproduction du défaut de l'après-midi sur la 0.3.3 et sa disparition avec la correction,
dans les mêmes conditions et la même émission (MESURE, une série, un téléphone).

Écart au protocole : une session de l'application corrigée, ouverte avant le début du journal de
exp6, a reçu le fichier de démonstration dès le départ de l'émission (20:08:44.360, PASS). Elle n'est
pas comptée dans la contre-épreuve.

## 2. Ce que le journal dit de la mise au point corrigée

- Chemin pris (MESURE) : « point continu sous pose manuelle » dans toutes les sessions de
  l'application corrigée. L'AF continu vit sous pose manuelle sur le S24+ : 11 balayages conformes
  « sautés » parce que l'objectif a bougé seul de 0,14 à 9,14 dioptries. Deux balayages conformes
  réels (20:05:41 et 20:12:35), revenus à la pose manuelle après 26 ms et 5 ms (le plafond est de
  1,5 s), point laissé continu.
- Verrou au signal (MESURE) : 14 verrous pris au signal ; 11 au cas « point net », 3 au cas « AF en
  mouvement » suivi d'un « point net après 176, 82 et 56 ms d'attente » ; aucun au cas « AF toujours
  en mouvement après 1000 ms : verrou quand même ». Sur les 14 lignes « verrous du point confirmés »,
  9 à `af_state=4` (FOCUSED_LOCKED) et 5 à `af_state=5` avec « NOT_FOCUSED_LOCKED accepté (signal
  vu) » : ces 5 réceptions ont toutes réussi.
- Aucune ligne « verrous NON confirmés », « échecs de capture répétés », « session de capture fermée
  par le système », « caméra rapide sans image » ni « texture d'aperçu remplacée » de toute la
  séance (MESURE). Les quatre relances de caméra (A1, A2, la session hors protocole de exp6 à
  20:08:34, et une avant l'acceptation en exp8 Rapide plein écran) ont pris le chemin ordinaire
  « relâchée » puis « démarrage » dans la même milliseconde, suivies d'une capture 2,5 à 2,6 s plus
  tard ; aucune n'est venue du chien de garde, qui n'a rien écrit (DÉDUIT).

## 3. Réception interrompue (exp7, étape 2 de la fiche)

Fichier de 16 Mio, Standard plein écran (au moins 27,1 s d'émission d'après la page). Accepté à
20:17:28.611. Consigne « Détournez le téléphone » à 20:17:35, puis 15 s d'attente, consigne de retour
à 20:17:55. MESURE : « nouveau balayage de la mise au point (aucun signal) » à 20:17:44.258 ; point à
0,76 dioptrie face au mur ; « signal vu » de nouveau à 20:17:58.787, environ 4 s après le début de
la consigne de retour ; fin PASS à 20:18:16.472, 47,86 s après l'acceptation, SHA-256 `dc01bf73…be92`
identique, 395 états perdus (tous « jamais vus », DÉDUIT : ceux émis pendant le détour).

## 4. Texte et lien (écran de l'ADR 0019, premier essai sur téléphone)

MESURE : la note de 76 octets est livrée comme « Text », le lien de 37 octets comme « Link », SHA-256
identiques, copies dans Téléchargements en `text/plain`. Le propriétaire dit avoir lu le texte et vu
le lien vers vorqalux à l'écran (constat rapporté). Les gestes de l'écran (copier, partager, « Ouvrir
le lien ») n'ont pas été essayés : NOT RUN.

## 5. Signal « Rapide » (exp8)

| Émission | Annoncé | Accepté → PASS | Début de capture → PASS | Débit utile de bout en bout (ESTIMATION) |
|---|---|---|---|---|
| Rapide, plein écran, 3184 × 1650 | 1007,6 Kio/s, au moins 4,1 s | 4,15 s | 5,14 s | 797 Kio/s au moins |
| Rapide, dans la page, 2880 × 1094 | 482,0 Kio/s, au moins 8,5 s | 7,51 s | 8,70 s | 471 Kio/s au moins |

« Début de capture » : ligne « capture : verrous confirmés (exposition) », à partir de laquelle les
images vont au cœur de réception (LU : `FastCamera.kt`, fonction `running`). Débit : 4 096 Kio
divisés par cette durée, horloge du téléphone ; c'est une borne basse, car la durée comprend la mise
en place de la visée. Aucune réception n'a perdu d'état. Une relance de caméra a eu lieu avant
l'acceptation en plein écran (§ 2).

## 6. Arrêt puis reprise de l'émission (R17)

Fichier de 16 Mio, Standard plein écran. MESURE :

- accepté à 20:24:55.722 (téléphone) ; arrêt par le bouton « Arrêter » à 20:25:04.540 (page), soit
  environ 8,8 s après l'acceptation (deux horloges) ; l'arrêt fait sortir du plein écran ;
- le téléphone relève « nouveau balayage de la mise au point (aucun signal) » à 20:25:10.256 ;
- reprise par « Recommencer l'envoi » 12,7 s après l'arrêt (émission de nouveau à 20:25:17.234) ; elle
  se fait dans la page (2880 × 1094, 285,4 Kio/s annoncés) ; l'événement `vorqalux-start` porte
  `restart: false` ;
- « signal vu » à 20:25:17.955 (téléphone), même session (aucune nouvelle session, aucune nouvelle
  question d'acceptation) ; fin PASS à 20:26:01.057, 65,34 s après l'acceptation et 43,8 s après la
  reprise, SHA-256 `dc01bf73…be92` identique, aucun état perdu mentionné ; aucun geste sur le
  téléphone pendant l'arrêt et la reprise.

Un seul arrêt, de 12,7 s. Un arrêt plus long, et la durée pendant laquelle l'application garde une
session sans signal, n'ont pas été essayés : NOT RUN.

## 7. Erreur de préparation (pas un défaut)

À 20:15:51, un fichier de 34 Mio prévu pour l'application Windows a été donné par erreur à la page :
refusé avant toute émission (« Fichier trop gros : 32,0 Mio au plus. », événement `vorqalux-error`,
`where: prepare`). C'est la limite écrite de l'émetteur Web (32 Mio, `web/sender/README.md`).

## 8. Contrôle du paquet de publication 0.3.4 (exp9, 22 h 11 à 22 h 14)

Ajouté après la séance du soir. Paquet essayé : `vorqalux-0.3.4-8-release-cle-envoi.apk`, build
`release` de la 0.3.4 (versionCode 8) signé avec la clé d'envoi, 19 540 863 octets, SHA-256
`319cbbf3f46a226203759f48cd751032dbdccb1a9fc458f44224a15c84731a90` (relu sur le fichier), même
code et mêmes bibliothèques que le bundle envoyé à Google Play (`vorqalux-0.3.4-8.aab`, SHA-256
`5e545046…1071` ; d'après la préparation du paquet, hors dépôt). Le Play Store du téléphone ne
proposait pas la mise à jour du canal de test interne (DÉDUIT de l'absence du bouton : le compte du
téléphone n'y est pas testeur). À la demande du propriétaire, « VORQALUX debug » a été désinstallée
(ses traces gardées hors dépôt), puis la 0.3.3 du Play Store, dont la signature diffère de la clé
d'envoi ; le paquet a été installé à la place (installation et permission de la caméra données par
`adb`, rapporté par le pilote, hors journal). Cette copie ne recevra pas les mises à jour de la
boutique.

Émission : Rapide plein écran (trame 3184 × 1650, 1007,8 Kio/s annoncés), ininterrompue de
22:11:51 à 22:13:29 (99,6 s) pour P1 et P2, puis la note de texte. MESURE :

| Essai | Fichier | Consigne de recul (poste) | Signal vu (tél.) | Accepté (tél.) | Fin | Accepté → PASS | États perdus |
|---|---|---|---|---|---|---|---|
| P1, de près à environ 10 cm puis recul sans tourner | 4 Mio | 22:12:45 | 22:12:50.560 | 22:12:52.265 | PASS | 3,58 s | 9 (1 abandonné, 8 jamais vus) |
| P2, idem | 4 Mio | 22:13:13 | 22:13:17.683 | 22:13:18.452 | PASS | 4,17 s | 2 (2, 0) |
| Note de texte, visée directe | 76 octets | sans objet | 22:13:45.913 | 22:13:45.625 | PASS, « contenu livré : Text » | 0,57 s | aucune |

Trois réceptions sur trois sessions ; SHA-256 relu identique à celui de la page (`4ada8e01…5c27` deux
fois, `50e91dbd…0e1c`). Point de mise au point : 11,30 et 13,71 dioptries de près, 3,06 et 2,92
dioptries au « signal vu » ; P1 au cas « AF en mouvement » puis « point net après 28 ms d'attente »,
P2 au cas « point net » ; verrous confirmés en `af_state=4` les deux fois. « Signal vu » 5,6 et 4,7 s
après le début de la consigne de recul (deux horloges).

Erreur de la caméra à la première ouverture (MESURE, vue une fois) : dans P1, à 22:12:40.344, une
seconde après le premier démarrage de la caméra depuis l'installation, « caméra : création de session
impossible : CAMERA_ERROR (3) : … Error configuring streams: Broken pipe (-32) », puis 0,24 s plus
tard « caméra rapide relâchée » et « démarrage de la caméra rapide », et une capture normale à
22:12:43.126. L'application s'en est remise seule, avant la consigne de recul : ce n'est pas une
rotation (le bilan automatique du script classe P1 « caméra relancée (rotation), essai nul » : erreur
de classement du script, l'essai est valide). Cause non établie (première ouverture après
l'installation et l'octroi de la permission par `adb` ?) ; à surveiller.

Google Play (hors séance, journaux d'envoi hors dépôt) : le bundle signé `vorqalux-0.3.4-8.aab` a été
posé sur le canal de test interne, puis promu en production sans nouvel envoi du bundle vers 22 h 15 ;
la Vue d'ensemble de la publication a été lue avant chaque envoi (dernière publication le
18 décembre, rien en examen) ; relecture après la promotion : la production porte le versionCode 8.
État : EN EXAMEN chez Google, pas en ligne ; la 0.3.3 reste la version publique jusqu'à
l'approbation.

## Ce que cette séance ne dit pas (NOT RUN)

- R7 : aucun fichier de plus de 30 Mio (ni de 30 à 32 Mio depuis le navigateur, ni depuis
  l'application Windows en émetteur) ; pas d'écran à 60 Hz ; pas de téléphone vers téléphone ; pas de
  téléphone de milieu de gamme ; pas de webcam.
- R18 : aucun iPhone.
- Build `release` de la correction sur téléphone : NOT RUN au soir, MESURÉ ensuite avec le paquet de
  publication 0.3.4 (§ 8, trois réceptions sur trois).
- Paquet 0.3.4 installé depuis Google Play : NOT RUN (pas encore en ligne).
- Émission « Envoyer » avec le paquet 0.3.4 : NOT RUN.
- Aucun autre téléphone que le S24+, aucune autre distance ni lumière que celles du bureau du
  propriétaire.
- L'application du Play Store reste la 0.3.3, avec le défaut, tant que la 0.3.4 n'est pas approuvée
  et en ligne.
- Rotation volontaire en paysage puis en portrait pendant une recherche (étape 3 de la fiche) : vue
  seulement à travers les relances involontaires de A1 et A2.

## Contrôles du code essayé (faits par le pilote avant la fusion)

Essais JVM Android rejoués sur `0af76a4` : 321 essais, 0 échec, 0 erreur, 0 ignoré. Suite complète
Linux sur `0af76a4` : 1078 réussis, 0 en échec, 19 ignorés ; trois étapes Web NOT RUN faute de
navigateur sans tête sur la machine Linux, et `sdk_jvm` NOT RUN là-bas.

## Pièces

Hors dépôt, sur le poste : `D:/dev/VORQALUX/work/seance_2026-12-20/journaux/` (`exp5.log` à
`exp8.log` : voix du poste, événements de la page, lignes `TEL` du journal du téléphone ; scripts
`exp5.py` à `exp8.py` ; `evenements_exp5.json` à `evenements_exp8.json`, événements cumulés de la page
depuis l'après-midi ; pour le § 8 : `exp9.log`, `exp9.py`, `evenements_exp9.json`). Paquet 0.3.4 et
journaux d'envoi à Google Play : `D:/dev/VORQALUX/work/release_android_8/` (`PREPARATION.md`,
`envoi_test_interne.txt`, `envoi_production.txt`). Fiche d'essai : `D:/dev/VORQALUX/work/lot_mise_au_point/COMPTE_RENDU.md`, § 6.
Diagnostic du défaut : `D:/dev/VORQALUX/work/seance_2026-12-20/DIAGNOSTIC_non_detection.md`.
Pièces de l'après-midi : `C:/vorqalux_tmp/seance20/`.
