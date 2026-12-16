# Fiche Google Play de l'application Android

Contenu préparé pour la fiche Google Play de VORQALUX (`com.vorqalux.app`, version 0.3.1).
**Rien n'a été envoyé à Google** : aucune console, aucun compte, aucun identifiant n'a été
utilisé. Tout se saisit ou se dépose à la main dans le Play Console.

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
