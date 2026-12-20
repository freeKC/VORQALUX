# Fiche Google Play de l'application Android

Contenu préparé pour la fiche Google Play de VORQALUX (`com.vorqalux.app`), écrit pour la
version 0.3.1. Ce dossier n'envoie rien à Google : tout se saisit ou se dépose dans le Play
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
l'approbation n'est pas connue (entre 22 h 15 et 0 h 25). NOT RUN : la 0.3.4 installée depuis
Google Play n'a pas encore été essayée sur un téléphone ; les trois réceptions sur trois du
2026-12-20 ont été faites avec le même code, signé avec la clé d'envoi et installé par câble.

| Élément | Contenu |
|---|---|
| `fiches/fr-FR.json`, `fiches/en-US.json` | titre (30 caractères au plus), description courte (80), description complète (4000) |
| `notes/fr-FR.txt`, `notes/en-US.txt` | notes de la première version publiée, 0.3.0 (500 caractères au plus) |
| `images/phone/fr-FR/` | quatre captures du téléphone, recadrées à 1440 × 2880 ou 2880 × 1440 (rapport 2:1) sans autre retouche |
| `images/feature-graphic/<langue>/01-presentation.png` | image de présentation 1024 × 500, en français et en anglais |
| `images/icone/icone-512.png` | icône 512 × 512, PNG 32 bits opaque, sans coins arrondis (la boutique applique son masque) |
| `DECLARATIONS.md` | réponses aux formulaires du Console, avec preuves dans le code, et points à décider |
| `fabriquer_images.py` | refait les images : `python fabriquer_images.py --captures <dossier des captures brutes>` (Pillow) |
| `verifier.py` | contrôle textes et images : `python verifier.py` (Pillow ; rend 0 si tout est conforme) |

Politique de confidentialité : `docs/PRIVACY.md` (anglais) et `docs/PRIVACY.fr.md` (français), à
publier dans le dépôt public avant de donner leur URL au Console.

Pas de captures anglaises : l'interface de l'application n'existe qu'en français. La fiche
anglaise le signale. Pour la fiche anglaise, reprendre les captures françaises ou n'en déposer
aucune, au choix du propriétaire.

L'image de présentation et l'icône reprennent à l'identique les formes, couleurs, épaisseurs et
opacités du kit graphique (`assets/brand/banner-*-dark.svg`, `assets/brand/app-icon-dark.svg`,
`assets/palette.json`), redessinées par `fabriquer_images.py` ; le texte est en Arial gras comme
dans le kit.
