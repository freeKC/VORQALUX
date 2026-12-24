# Fiche Google Play de l'application Android

Contenu préparé pour la fiche Google Play de VORQALUX (`com.vorqalux.app`), écrit d'abord
pour la 0.3.1, tenu à jour depuis (états ci-dessous). Ce dossier n'envoie rien à Google : tout se saisit ou se dépose dans le Play
Console.

État au 2026-12-19 : l'application est publiée sur Google Play
(https://play.google.com/store/apps/details?id=com.vorqalux.app). Version 0.3.2 (versionCode 6)
publiée en production le 2026-12-16 ; version 0.3.3 (versionCode 7) en ligne depuis le
2026-12-18, seul changement : l'écran À propos simplifié (mention de prototype retirée).

État au 2026-12-20 : la 0.3.3 installée depuis Google Play a été essayée sur un Galaxy S24+
(fichiers reçus, mais des sessions de réception restées aveugles :
`research/reports/SEANCE_android_2026-12-20.md`). La 0.3.4 (versionCode 8, mise au point
corrigée et écran des textes et liens reçus), essayée sur le même téléphone en build `release`,
a été envoyée à l'examen de Google Play pour la production le 2026-12-20 vers 22 h 15.

État au 2026-12-21 : la 0.3.4 (versionCode 8) est en ligne sur Google Play depuis le
2026-12-20. Constat du 2026-12-21 à 0 h 25 : la Vue d'ensemble de la publication du Play Console
indique « Dernière publication le 20 décembre 2026 » et plus aucune modification en examen ; la
fiche publique du Play Store, lue à la même heure, affiche la version 0.3.4. L'heure de
l'approbation n'est pas connue (entre 22 h 15 et 0 h 25). NOT RUN à cette date : la 0.3.4
installée depuis Google Play (essayée depuis, voir l'état au 2026-12-22) ; les trois réceptions
sur trois du 2026-12-20 ont été faites avec le même code, signé avec la clé d'envoi et installé
par câble.

État au 2026-12-22 : la 0.3.5 (versionCode 9) est préparée et pas encore publiée ; Google Play sert
toujours la 0.3.4. La fiche anglaise et les notes de ce dossier sont écrites pour la 0.3.5
(interface en français et en anglais) : les saisir avec elle, pas avant, la 0.3.4 étant en
français seulement. La 0.3.4 installée depuis Google Play a été essayée le 2026-12-22 sur un
Galaxy S24+ : trois fichiers reçus de l'émetteur Web 0.4.0 en ligne (deux de 4 Mio, un de 16 Mio),
SHA-256 identique à chaque fois.

État au 2026-12-23 : la 0.3.5 est repréparée, sous le même numéro, avec les petits contenus (ADR
0022) et le refus d'un partage illisible (IND-I2-35) ; toujours pas publiée. Les deux fiches et les
notes le disent : à saisir avec elle, pas avant. Le soir, accord du propriétaire pour la soumettre à
Google Play, avec une diffusion dans tous les pays ; pas encore soumise. Petits contenus reçus par un
Galaxy S24+ le même soir (un texte et un fichier de 10 Kio, une prise chacun), avec un paquet de
débogage qui porte la même bibliothèque de réception.

État au 2026-12-24 : la 0.3.5 (versionCode 9) est en ligne sur Google Play depuis le 2026-12-23,
envoyée à l'examen pour la production le même jour vers 18 h 30, avec les deux fiches, les notes et les
images de ce dossier. Constat du 2026-12-24 au matin : le Play Console indique « Dernière publication
le 23 décembre 2026 » et plus rien en examen ; la fiche publique affiche la version 0.3.5. L'heure de
l'approbation n'est pas connue. Avant l'envoi, le paquet de publication signé, posé par câble sur un
Galaxy S24+, a reçu de l'émetteur Web 0.4.0 en ligne un texte de 55 octets et un fichier de 4 Mio
(SHA-256 identiques) ; partage d'un texte : avertissement, émission, arrêt ; interface en anglais vue à
l'accueil. NOT RUN à cette date : la 0.3.5 installée depuis Google Play ; le partage d'un fichier
lisible depuis une autre application ; tout autre téléphone.

| Élément | Contenu |
|---|---|
| `fiches/fr-FR.json`, `fiches/en-US.json` | titre (30 caractères au plus), description courte (80), description complète (4000) |
| `notes/fr-FR.txt`, `notes/en-US.txt` | notes de la version en ligne, 0.3.5 (500 caractères au plus) |
| `images/phone/fr-FR/` | deux schémas (`00a`, `00b`) et quatre captures du téléphone (`01` à `04`), recadrées à 1440 × 2880 ou 2880 × 1440 (rapport 2:1) sans autre retouche |
| `images/phone/en-US/` | les deux schémas en anglais et quatre captures, mêmes boîtes de recadrage ; `03` montre encore l'interface en français (voir plus bas) |
| `images/feature-graphic/<langue>/01-presentation.png` | image de présentation 1024 × 500, en français et en anglais |
| `images/icone/icone-512.png` | icône 512 × 512, PNG 32 bits opaque, sans coins arrondis (la boutique applique son masque) |
| `DECLARATIONS.md` | réponses aux formulaires du Console, avec preuves dans le code, et points à décider |
| `fabriquer_images.py` | refait les images : `python fabriquer_images.py --captures <dossier des captures brutes>` ; captures anglaises seules : `--captures-en <dossier>` ; dossier incomplet : ajouter `--seulement <noms>` (Pillow) |
| `verifier.py` | contrôle textes et images : `python verifier.py` (Pillow ; rend 0 si tout est conforme) |

Politique de confidentialité : `docs/PRIVACY.md` (anglais) et `docs/PRIVACY.fr.md` (français), à
publier dans le dépôt public avant de donner leur URL au Console.

État des captures au 2026-12-23. Les nouvelles viennent d'un Galaxy S24+ et d'un paquet de DÉBOGAGE de la
révision `681052d` (version affichée 0.3.5). Elles ont été regardées : aucune marque de débogage. Déposées
avec la 0.3.5 le 2026-12-23 ; les trois anciennes du tableau sont parties telles quelles et restent à refaire.

| Capture | `fr-FR` | `en-US` |
|---|---|---|
| `01-accueil.png` | 0.3.5 | 0.3.5 |
| `02-envoi.png` | ancienne, **à reprendre** sur la 0.3.5 | 0.3.5 |
| `03-envoi-termine.png` | ancienne, **à reprendre** sur la 0.3.5 | **à faire** : c'est encore l'ancienne capture de l'interface en français |
| `04-a-propos.png` | 0.3.5 | 0.3.5 |

Consigne pour `03-envoi-termine.png`, dans les deux langues : neutraliser la barre d'état avant la capture
(ni heure réelle, ni icône de notification), car le recadrage la garde. L'ancienne capture montre l'heure et
des icônes. Ensuite, pour un dossier qui ne contient que cette image :
`python fabriquer_images.py --captures-en <dossier> --seulement 03-envoi-termine.png`.

L'image de présentation et l'icône reprennent à l'identique les formes, couleurs, épaisseurs et
opacités du kit graphique (`assets/brand/banner-*-dark.svg`, `assets/brand/app-icon-dark.svg`,
`assets/palette.json`), redessinées par `fabriquer_images.py` ; le texte est en Arial gras comme
dans le kit.
