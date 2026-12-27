# vq-webcam-rx : récepteur VORQALUX par webcam (Windows)

**EXPÉRIMENTAL.** Second récepteur de l'expérience à deux récepteurs : une webcam USB (ou
intégrée) filme l'écran de l'émetteur et reconstruit le fichier, sans canal retour ni adaptation
de l'émission. Réception par la **session rapide native** de la façade `vorqalux-rx`
(`vorqalux_rx::runtime::fast::FastSession`) : la même chaîne que le téléphone (pipeline FF1 temps
réel, ingestion, magasin persistant, reprise, SHA-256 relu). Étapes W-1 (réduite) et W-3b de
`research/reports/RX_DESKTOP_webcam_etude.md`.

Le paquet est une bibliothèque (`vq_webcam_rx`, `src/lib.rs`) et ce binaire. L'écran Recevoir de
l'application de bureau (`apps/desktop`, binaire `vorqalux`) emploie la même bibliothèque :
même ouverture de la source (`open_source`), même réception (`rx::run_with`, dont `rx::run` est la
version console) ; seul le destinataire des messages change. Pour cet écran seulement, des
replis de format sont donnés (`CaptureRequest::mode_fallbacks`, essayés dans l'ordre si la
caméra n'annonce pas la demande ; sans effet sur la ligne de commande). Son parcours simple
applique les réglages recommandés pour webcam (`src/recommended.rs`, issus de la séance du
2026-12-13) : 1920x1080 à 30 i/s, sinon 1280x720 à 30 i/s, sinon le choix par défaut ; pose
manuelle -7 si le pilote l'admet (sinon la valeur admise la plus proche au plus égale à -6) ;
gain au maximum de la plage. Ses outils experts gardent 1280x720 à 30 i/s (repli sur le choix
par défaut) et les commandes inchangées, sauf choix « Réglages recommandés pour webcam ».

## Construire

```sh
source tools/env.sh
cargo build --release -p vq-webcam-rx --locked --offline
```

Un seul exécutable, `vq-webcam-rx.exe`, copiable tel quel sur un autre ordinateur Windows 10 ou
11 (Media Foundation fait partie du système ; les éditions « N » demandent le Media Feature
Pack). Il importe `VCRUNTIME140.dll` (Visual C++ 2015-2022, présent sur la plupart des
postes) ; pour un exécutable qui ne l'importe pas, construire avec
`RUSTFLAGS="-C target-feature=+crt-static"` dans un répertoire cible à part. Hors Windows, le
programme compile et la source simulée fonctionne ; la capture sous Linux est décrite plus
bas (ailleurs, elle répond « capture non disponible sur cette plateforme »).

Accès à la caméra : Paramètres > Confidentialité et sécurité > Caméra > « Autoriser les
applications de bureau à accéder à votre caméra ». Sans cet accès, `--list` ne voit aucune
caméra ou l'activation échoue ; le message le dit sans affirmer l'absence de caméra.

## Usage

```sh
vq-webcam-rx --list                       # caméras, types de média natifs, commandes
vq-webcam-rx --list --camera "FHD"        # n'active que la caméra dont le nom contient FHD
vq-webcam-rx --probe --camera 0 --seconds 5   # statistiques de capture, rien n'est enregistré
vq-webcam-rx --camera 0 --size 1280x720 --fps 30 --store magasin --out recus
vq-webcam-rx --sim DOSSIER_JEU --store magasin --out recus --expect-sha256 HEX
```

Réception : une ligne par seconde, par exemple

```text
[   12 s] images 360 (30 i/s) perdues 0 refusées 0 | trame vue 100 % bandeau lu 97 % | états 230 (+20/s) | blocs c4:3 120/300 | prouvés 123456 / 524288 o (23.5 %) | débit 42.1 Kio/s | reste ≈ 9 s | Y moy 87
```

* `trame vue` et `bandeau lu` : part des images de la dernière seconde où le front a verrouillé
  les marqueurs et lu le bandeau. C'est l'aperçu de cadrage : viser 100 % des deux.
* `perdues` : images manquantes déduites des horodatages ou signalées par la plateforme.
* `refusées` : images que la session n'a pas prises (file pleine : le PC ne tient pas le débit).
* `Y moy` : luminance moyenne (0 à 255) ; près de 255, l'image sature (baisser la pose).

Le programme s'arrête quand le fichier est reconstruit (sauf `--keep-running`), à `--seconds` ou
par Ctrl+C (un second Ctrl+C sort immédiatement ; le magasin reste cohérent). Relancé sur le
même `--store`, il reprend la session interrompue dès que l'émission repasse son manifeste.

Codes de sortie : 0 fichier reconstruit (et conforme à `--expect-sha256`), 1 erreur, 2 usage,
3 arrêt sans fichier complet, 4 SHA-256 différent de l'attendu.

## Options

| Option | Rôle |
|---|---|
| `--camera N\|NOM` | caméra par rang (`--list`) ou partie du nom (défaut 0) |
| `--size LxH`, `--fps F`, `--format nv12\|yuy2\|mjpg` | mode natif exigé ; défaut : le plus grand mode d'au moins 24,5 i/s, NV12 puis YUY2 puis MJPG à taille égale |
| `--exposure auto\|LOG2` | pose automatique, ou manuelle en log2 secondes (-7 = 7,8 ms, -8 = 3,9 ms) |
| `--gain auto\|V`, `--focus auto\|V` | gain et mise au point (unités du pilote) |
| `--max-buffers N` | tampons de la source Media Foundation |
| `--timestamps auto\|device\|sample` | origine des horodatages passés à la session |
| `--sim DOSSIER`, `--sim-speed X`, `--sim-free` | source simulée : rejoue un jeu `vqlab-capture-1` |
| `--store DOSSIER` | magasin persistant (défaut `magasin-vq-webcam-rx`) |
| `--config JSON` | réglages de la session fusionnés aux défauts, par exemple `{"ruler_purity":0.70}` |
| `--seconds S`, `--keep-running` | durée maximale ; ne pas s'arrêter au fichier reconstruit |
| `--out DOSSIER` | copie du fichier reconstruit et SHA-256 relu (défaut `recus`) ; nom déjà pris : `nom (1).ext`, `nom (2).ext`…, aucun fichier déjà présent n'est écrasé par la copie |
| `--expect-sha256 HEX` | SHA-256 attendu, comparé à la fin (jamais donné à la session) |
| `--bilan FICHIER` | bilan JSON (défaut `<out>/bilan-vq-webcam-rx.json`) |
| `--journal FICHIER` | journal par image (JSONL) |
| `--trace FICHIER` | trace JSONL de la session |
| `--record DOSSIER` | enregistre aussi un jeu `vqlab-capture-1` relisible par `vorqalux-lab fast-decode --capture` |
| `--probe` | capture sans session ni écriture d'image : mode, cadence, horodatages, trous, luminance |
| `--test-abort-at F` | essai : arrêt brutal du processus quand la fraction F est prouvée |

Réglages par défaut de la session : ceux du produit (`FastConfig` par défaut, donc
`ruler_purity` 0,70 depuis le 2026-12-12), plus `accept: "first"` (premier manifeste valide,
aucune information de l'émission donnée au récepteur) et `fingerprint: true` (empreintes de
décodage, sans effet sur le décodage).

## Capture (Media Foundation)

* Énumération `MFEnumDeviceSources`, Source Reader synchrone, Media Foundation démarré sans
  sockets. Seul le nom convivial de la caméra est publié, jamais son lien symbolique.
* NV12 et YUY2 natifs : luminance lue sans conversion ni rééchelonnage. MJPG natif : la sortie
  demandée au Source Reader est YUY2 puis NV12 ; le décodeur MJPEG du système est alors inséré,
  à moins que le Source Reader ne retienne un autre type natif de même taille (vu sur une
  webcam intégrée qui annonce aussi du NV12 à 30 i/s). Le bilan dit le sous-type natif relu sur
  la source, le sous-type livré et la conversion.
* Horodatage : `MFSampleExtension_DeviceTimestamp` (pilote, horloge QPC) ; à défaut temps
  d'échantillon, origine écrite au bilan. Seul un horodatage strictement croissant est passé à la
  session (sinon `None`, compté par cause) ; jamais l'instant d'arrivée.
* Pertes : trous signalés (`STREAMTICK`, discontinuité ; le tick du démarrage n'en est pas un)
  et images manquantes déduites des horodatages (écart de plus de 1,5 période, médiane glissante
  de 31 écarts, rien avant 5 écarts : la cadence réelle d'une webcam en pose automatique peut
  être bien sous celle du mode) ; passées à la session comme `dropped_before`.
* Commandes : pose, mise au point (`IAMCameraControl`) et gain (`IAMVideoProcAmp`), quand la
  source les expose ; plages, valeurs avant, demandées et relues (au réglage et à la fin). Un
  refus du pilote est publié et n'arrête pas la réception. Chaque commande modifiée par la
  réception est remise dans son état d'avant (mode automatique ou manuel, et valeur) à la fin
  de la réception, ou à la destruction de la source (erreur, panique) ; les autres ne sont pas
  touchées. Le bilan dit ce qui a été rétabli (`commandes_retablies`) ou l'échec du
  rétablissement. Un second Ctrl+C (sortie immédiate) ou un arrêt brutal du processus ne
  rétablit rien.
* Le fil de capture ne fait ni E/S disque ni attente : enregistrement et journal passent par un
  fil d'écriture et une file bornée (image non enregistrée comptée si la file est pleine).
* Code non sûr confiné au module `src/mf.rs` (sous Linux : `src/linux.rs`), chaque bloc justifié ;
  le reste du paquet est sous `unsafe_code = "deny"`.

## Capture sous Linux (V4L2) : jamais essayée sur une vraie webcam

Ce code (IND-I2-42) est celui de l'écran Recevoir de l'application Linux 0.3.4. Il n'a tourné que contre un
faux pilote ; rien ne dit encore qu'une vraie webcam se comporte ainsi. L'outil `vq-webcam-rx` lui-même
n'est pas livré pour Linux.

* `src/v4l2.rs` porte la logique, sans code non sûr, et ses essais tournent sur tout système ;
  `src/linux.rs` fait les appels du noyau (Linux 64 bits).
* Formats lus : NV12, YUYV (nommé `yuy2`) et GREY (`--format grey`), lus tels quels ; MJPEG
  (`--format mjpg`), décodé par l'application en luminance seule (IND-I2-43). Beaucoup de webcams
  n'offrent le 1920x1080 à 30 i/s qu'en MJPEG (à vérifier). Choix : la même règle que sous Windows
  (`src/mode.rs`), GREY en plus. À taille et cadence égales, un format lu tel quel passe avant le
  MJPEG. Avec `--size` sans `--fps`, il passe avant même s'il est plus lent : ajouter `--fps 30`.
* MJPEG : `src/mjpeg.rs` contrôle l'en-tête de chaque image (taille du mode, codage, échantillonnage)
  avant de rien réserver en mémoire, et `src/mjpeg_linux.rs` la décode par `zune-jpeg`. Les images sans
  tables de Huffman ou sans marque de fin sont admises. Refusées : image d'une autre taille,
  progressive, en 4:4:0, et incomplète dans presque tous les cas (quelques coupes proches de la fin
  passent ; au pire vu, les huit dernières rangées sont fausses). Images d'essai toutes fabriquées ; aucune ne vient d'une webcam.
* Image illisible : sautée et comptée (`images_illisibles`, `derniere_erreur_image`) ; au bout de 150
  de suite, la réception s'arrête avec une erreur ; en MJPEG, elle nomme un format sans compression de
  la caméra à essayer (par exemple `--format yuy2`), s'il y en a un. En MJPEG, le bilan donne le temps de décodage
  (`decodage_mjpeg` : nombre d'images, moyenne et maximum en millisecondes).
* Pose : `--exposure` reste en log2 secondes ; le pilote compte en pas de 100 µs (-7 devient 78,
  exact à 0,2 % près). L'arrondi se sent sur les poses très courtes : -18 % à -12 et -13. Le bilan
  publie l'état dans l'unité du pilote, sous la clé `pose_100us`. Le mode de pose exact, la valeur
  et la priorité à l'exposition sont remis comme avant ; le format et la cadence, non.
* Pertes : numéro de séquence du pilote ; à défaut, déduites des horodatages comme sous Windows.
* Arrêt propre par Ctrl+C, demande de fin (`SIGTERM`) ou fermeture du terminal (`SIGHUP`) : session
  finalisée, bilan écrit, webcam remise en état. Restent sur les réglages modifiés : un second Ctrl+C,
  Ctrl+\, un arrêt forcé (`SIGKILL`) ; et, tant que le programme est suspendu, Ctrl+Z.
* Accès : le compte doit pouvoir ouvrir `/dev/videoN` (session à l'écran ou groupe `video`).

## Dépendances

Côté moteur, la seule façade `vorqalux-rx` (règle DEP-4, contrôlée par `tools/check_deps.py`) ;
`serde_json` 1.0.154 ; sous Windows, `windows` 0.62.2 (MIT OR Apache-2.0), déjà résolu dans
`Cargo.lock` ; sous Linux, `libc` 0.2.191 (MIT OR Apache-2.0), de même, et `zune-jpeg` 0.5.17 avec sa
seule dépendance `zune-core` 0.5.5 (MIT OR Apache-2.0 OR Zlib), Rust pur, qui n'entrent ni sous Windows
ni sous macOS. Ces deux-là n'ont aucun code non sûr sans les fonctionnalités `x86` et `neon` : vérifié
pour ces versions, à refaire à chaque changement. Aucune API réseau.

## Limites (à lire avant un essai)

* Aucune fenêtre d'aperçu : le cadrage se règle avec `trame vue` et `bandeau lu` de la ligne de
  progression.
* Le flux natif MJPEG n'est pas gardé (`--record` écrit la luminance décodée) ;
  l'outil d'enregistrement complet O-4 (étape W-2 de l'étude) n'est pas fait.
* Pas de journal par état O-1 ni de limitation aux types dans la session (étape W-3a) ; le
  verrou de magasin entre processus est celui de l'outil (fichier `.verrou-vq-webcam-rx` ouvert
  sans partage sous Windows, verrouillé par `flock` sous Linux), pas celui de la session.
* Pose : propriété classique en log2 secondes seulement (pas de mode étendu `LOCK`) ; un pilote
  peut ignorer une commande acceptée : se fier aux valeurs relues.
* Cadence : se fier à la cadence mesurée (bilan, `--probe`), pas à celle du mode ; une webcam
  en pose automatique dans une pièce sombre peut livrer bien moins d'images qu'annoncé, sous la
  cadence d'états de l'émetteur.
* Tenue du temps réel sur un PC donné : à vérifier par la ligne `refusées` et le bilan
  (`realtime_held`).
