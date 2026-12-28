# Site officiel vorqalux.com

Site statique de VORQALUX, en anglais (langue par défaut, à la racine) et en français (sous
`/fr/`). HTML, CSS et trois petits scripts sans dépendance ; aucune requête vers un tiers, aucun
cookie, aucune mesure d'audience. Il se dépose tel quel sur un hébergement mutualisé.

## Direction artistique

« Data travels as light. » Sombre d'abord (Deep Space `#071827`), lumière Photon Blue et Spectrum,
verre dépoli à liseré lumineux, très grande typographie d'affichage (pile système de la charte).
Le bandeau d'accueil est une scène dessinée sur `<canvas>` (`static/js/hero.js`) : un écran émet,
des particules suivent des faisceaux jusqu'à l'objectif d'un téléphone, un fichier s'y recompose.
La page 404 reprend la scène en « signal perdu ». Pas de légende visible : le texte destiné aux
lecteurs d'écran (`aria-label`) dit ce que montre le dessin.
Deux compositions seulement, jamais de recouvrement : `hero.js` mesure le bord droit réel du texte
(lignes composées, boutons, étiquettes) et place l'écran et le téléphone à sa droite quand il reste
au moins 440 px ; sinon la scène passe sous le texte (classe `is-stacked`, comme sur téléphone).
Contrôle : `captures.mjs --overlap 1` (voir plus bas).

Les autres pages reprennent ce langage en petites scènes (`static/js/scenes.js`, un seul moteur
piloté par un catalogue) : un appareil émet, des particules suivent les faisceaux, chaque récepteur
recompose le fichier. Catalogue : `pc-phone`, `phone-phone`, `phone-webcam`, `web-phone`,
`kiosk-phone`, `airgap-phone`, `one-to-many`, `glasses`, `headset`. Macro `{{scene:NOM}}` (ou
`{{scene:NOM|small}}`) ; une cible de `targets.json` sans capture prend sa scène par le champ
`scene`. Chaque figure porte un `<canvas>` et, dessous, la vignette SVG de `art.py` la plus
proche : c'est elle qui s'affiche sans JavaScript. Ajouter une scène : une entrée dans `SCENES`
de `scenes.js`, son texte et sa vignette dans `SCENES` de `build.py`. Le script n'est chargé que
sur les pages qui en contiennent. Au plus deux scènes tournent à la fois (les plus visibles), à
30 images par seconde au plus, avec moins de particules si les images tardent ; mouvement réduit,
pause de l'en-tête et émission en cours les figent sur une image fixe.

Sécurité photosensible : aucune animation ne clignote. Cellules qui « respirent » en 3 à 7 s, à
faible amplitude ; apparitions en 0,7 s au moins ; jamais plus de trois variations par seconde sur
une grande surface. La préférence système « réduire les animations » et le bouton de pause de
l'en-tête arrêtent tout et laissent une image fixe (fichier reçu). La scène s'arrête hors écran
et quand l'onglet est masqué, et réduit d'elle-même sa charge si les images tardent.

Thème sombre par défaut ; le bouton de l'en-tête passe au thème clair. Ce choix et la pause des
animations sont gardés dans le stockage local du navigateur (`vq-theme`, `vq-motion`), jamais
envoyés ; les mentions légales le disent.

## Construire, contrôler, servir

Python 3.9 ou plus récent, bibliothèque standard seulement.

```sh
python site/build.py                 # construit site/dist/
python site/check.py                 # contrôle site/dist/ et les sources (code 1 si erreur)
python site/build.py --serve         # construit puis sert sur http://127.0.0.1:8000/
python site/build.py --serve --port 8765
python site/build.py --media <dossier des films>   # avec les films (voir Films)
```

Le contenu de `site/dist/` est tout le site : c'est ce dossier, avec son `.htaccess`, qui part sur
l'hébergement. `site/dist/` n'est pas versionné.

`check.py` vérifie : liens internes et ancres résolus ; aucune ressource chargée depuis un autre
hôte (seuls les liens `<a>` sortants sont permis, en `rel="noopener"`) ; aucun script en ligne
(sauf les données JSON-LD), aucun élément `<style>` ni attribut `style` (politique de sécurité du
contenu) ; `.htaccess` complet ; noms de fichiers en ASCII minuscule ; aucun tiret cadratin ;
aucune mention interdite par les règles du projet (comparée par empreintes SHA-256 : le script ne
contient pas les mots qu'il refuse) ni lien réservé aux testeurs de Google Play ; mots et tournures bannis
par les règles d'écriture, en anglais et en français (expression `banned` de `check.py`, dont les
qualificatifs de sécurité qui ne sont pas acquis : « sécurisé », « certifié », « inviolable », « diode de données »…, et les
promesses de confidentialité ou de sens unique « physique » retirées après relecture) ;
aucun titre en question rhétorique hors de la FAQ ; poids hors films sous 20 Mio (avertissement si le site seul, hors vidéo, films et démonstration, dépasse 5 Mio), poids total de `dist/` sous la limite de l'hébergement (100 Mo : erreur au-delà de 95 Mo, avertissement au-delà de 80 Mo, 1 Mo = 10^6 octets) ; films (voir Films) ; CSS sous
120 Ko et scripts sous 150 Ko ; chaque page dans les deux langues avec `lang`, titre et
description uniques (titre de 15 à 75 caractères, description de 70 à 160), un seul `h1`, `canonical`, `hreflang`
réciproques, JSON-LD valide et textes alternatifs ; `sitemap.xml` cohérent avec les pages ;
chaque page liée depuis au moins deux autres.

Typographie française : à la construction, le texte des pages françaises reçoit une espace fine
insécable avant ; ? ! et entre les groupes de chiffres, une espace insécable avant : , à
l'intérieur des guillemets et entre un nombre et son unité, et l'apostrophe typographique (jamais
dans le code, les scripts ni les attributs). Les sources gardent des espaces et apostrophes simples.

Captures (facultatif, Node 22 ou plus récent et Chrome ou Edge) : servir le site, puis

```sh
MSYS_NO_PATHCONV=1 node site/tools/captures.mjs --out <dossier> --base http://127.0.0.1:8765 --pages /,/fr/
```

(`MSYS_NO_PATHCONV=1` empêche Git Bash de changer `/` en chemin Windows.) Le script fait, en clair
et en sombre, en largeur téléphone (390 px) et bureau (1440 px), une capture du premier écran
(`_ecran`) et une pleine page ; `--mid 1` ajoute une capture à 30 % du défilement, `--reduced 1`
émule « réduire les animations », `--fps 1` mesure la fluidité du bandeau (téléphone 390 px,
processeur normal puis ralenti 4 fois). `--widths 1024x768,1280x800,1920x1080` remplace les deux
tailles par défaut, `--schemes dark` limite les thèmes, `--first 1` ne garde que le premier écran,
et `--at <sélecteur>` ajoute une capture `_zone` une fois l'élément en haut de l'écran, une taille
`1440x900@2` capture en double densité, et `--overlap 1` écrit pour chaque taille si le texte du bandeau recouvre la scène (« aucun
recouvrement » attendu). Il signale les erreurs de la console (dont les refus de la politique de
sécurité) et échoue s'il voit une requête vers un autre hôte.

## Organisation

| Chemin | Rôle |
|---|---|
| `data/targets.json` | **statut des cibles et des SDK** : le seul fichier à modifier à chaque release |
| `data/site.json` | domaine, dépôt, pages et leurs adresses par langue, navigation et colonnes du pied de page, libellés communs, éditeur (APROGSYS) et hébergeur (OVH) des mentions légales, vidéo, vérification Search Console |
| `data/compare.json` | tableau comparatif (méthodes, critères, valeurs `y`, `n`, `v` ou texte, colonne courte de l'accueil par `short`) employé par `{{compare:short}}` et `{{compare:full}}` ; n'y mettre que des faits vérifiables sur les autres méthodes |
| `data/films.json` | films du projet (fichiers par langue, taille, durée, date de publication, titre et description EN et FR), placés par `{{film:ID}}` ; voir Films |
| `static/film/` | sous-titres `.vtt` des films (les `.mp4` et les affiches `.jpg` restent hors dépôt) |
| `data/media.json` | captures et schémas dérivés (nom, taille, cadre de téléphone, textes alternatifs EN et FR) employés par `{{shot:ID|légende}}` |
| `content/en/*.html`, `content/fr/*.html` | corps de chaque page ; en-tête `title:`, `description:`, `keywords:` (facultatif), `hero: on` (scène du bandeau), `head: demo` (page de démonstration), puis une ligne `---` |
| `content/404.html` | page d'erreur bilingue |
| `templates/base.html` | gabarit commun (en-tête, navigation, pied de page, métadonnées) |
| `templates/hero-art.svg` | partie droite de la bannière du kit (lignes de propagation et symbole), recopiée trait pour trait, couleurs claires ou sombres par la feuille de style |
| `static/css/site.css` | feuille de style unique (palette de `assets/palette.json`, sombre par défaut, clair au choix) |
| `static/js/theme.js` | chargé dans `<head>` : applique avant le rendu le thème et l'état des animations choisis |
| `static/js/site.js` | différé : boutons thème et pause, menu mobile, apparitions au défilement, compteurs, parallaxe, reflets, repli de la démonstration |
| `static/js/hero.js` | différé, accueil et 404 : scène du bandeau sur `<canvas>` |
| `static/js/scenes.js` | différé, pages qui ont des `{{scene:…}}` : petites scènes animées |
| `art.py` | icônes, en-têtes illustrés et vignettes de scènes en SVG, graphiques de mesures en points, coloration du code Rust à la construction |
| `static/img/` | images dérivées en WebP et PNG de repli (captures de l'application, schémas de la fiche Play, schéma de principe, icônes), refaites par `tools/derive_images.py` (Pillow, facultatif) |
| `build.py`, `check.py` | construction et contrôle |
| `tools/captures.mjs` | captures par un navigateur sans tête |

Ressources prises telles quelles dans le dépôt à la construction :

- tout `assets/brand/` (copié dans `dist/assets/brand/`) : symbole clair et sombre dans l'en-tête,
  logotype horizontal dans le pied de page, bannière de la langue sur les pages Identité visuelle
  et 404, image de partage `social-preview-<langue>.png` (Open Graph et Twitter), icône
  `app-icon-dark.svg` en `favicon.svg`, et téléchargement de chaque logo en SVG et PNG sur la page
  Identité visuelle ;
- les six schémas `assets/diagrams/0[1-6]-*.svg`, variante claire ou sombre selon le thème,
  anglaise ou française selon la langue, chacun avec sa légende de maturité ;
- `assets/palette.json` (pastilles de la page Identité visuelle) ;
- la politique de confidentialité `docs/PRIVACY.md` et `docs/PRIVACY.fr.md` (pages `/privacy/` et
  `/fr/confidentialite/`, utilisables comme adresse de politique dans le Play Console).

Images dérivées une fois par `tools/derive_images.py` : les six images de la fiche Play
(`apps/android/store/images/phone/<langue>/`, schémas portrait traduits, captures de
l'interface en français dans les deux langues du site), le schéma `assets/diagrams/07-principe-<langue>.png`, et les icônes PNG 32, 180,
192 et 512 px tirées de `assets/brand/app-icon-dark.png` (favicon PNG, icône Apple, manifeste Web).

Macros des pages : `{{url:page}}` (adresse d'une page dans la langue courante), `{{report:NOM}}`
(rapport `research/reports/NOM.md` sur GitHub ; la construction échoue si le rapport n'existe pas),
`{{repo}}` et `{{repo:chemin}}`, `{{diagram:ID|texte alternatif}}`, `{{shot:ID|légende}}`
(image de `media.json`, dans un cadre de téléphone dessiné en CSS si demandé), `{{banner}}`, et les
blocs engendrés depuis les données : `{{status-grid}}`, `{{targets}}`, `{{sdk}}`,
`{{demo-install}}`, `{{owner}}`, `{{privacy-policy}}`, `{{brand-assets}}`, `{{palette}}`,
`{{marquee}}` (bandeau défilant des cibles), `{{breadcrumb}}`, `{{video}}`, `{{film:ID}}` (section d'un film de `films.json`), `{{hero-art}}`,
`{{icon:NOM}}`, `{{head-art:NOM}}` et `{{vignette:NOM}}` (dessins de `art.py`), `{{scene:NOM}}`, `{{plate}}` (vraie
trame FF1 annotée), `{{chart:h}}` et `{{chart:i}}` (mesures des séances H et I redessinées en
points), `{{conversions}}` (durées calculées à partir des débits mesurés, libellées comme calcul),
`{{compare:short}}` et `{{compare:full}}`, `{{stay}}` (bloc « Rester informé » : étoile et
releases GitHub, sans formulaire), `{{demo-file}}` et `{{demo-choice}}` (bouton et texte du
fichier de démonstration, présents seulement si le fichier existe).

Pages par public : accueil (index « Pour qui ? »), Cas d'usage (`/use-cases/`, `/fr/cas-usage/`,
scènes par famille d'appareils avec leur maturité : possible aujourd'hui, en développement,
imaginé), Entreprises (`/business/`, `/fr/entreprises/`), Développeurs (`/developers/`,
`/fr/developpeurs/`, avec la section « Implémenter le protocole »), Comparatif (`/compare/`,
`/fr/comparatif/`). Chaque page se termine par une action ; le contact passe par les « issues »
GitHub.

Référencement, sans tiers ni traceur : titre et description propres à chaque page et à chaque
langue, `keywords` courts, `canonical`, `hreflang` en, fr et `x-default`, Open Graph et carte
Twitter avec l'image de partage de la langue, données structurées JSON-LD engendrées par
`build.py` (`WebSite`, `Organization` APROGSYS (`#aprogsys`, auteur et éditeur), `SoftwareSourceCode`,
`SoftwareApplication` Android, Windows, Linux et macOS avec leur statut réel, `BreadcrumbList`, `FAQPage` tirée
des questions de la page FAQ), fil d'Ariane, `sitemap.xml` avec `lastmod` et alternates, référencé
par `robots.txt`. Les liens sortants reçoivent `rel="noopener"` à la construction.

Vidéo de démonstration : déposer le fichier (8 Mo au plus) et son affiche dans `static/video/`,
puis renseigner `video.file`, `video.poster` (et les sous-titres `.vtt` facultatifs) dans
`data/site.json`. L'emplacement apparaît alors sur l'accueil et la page de démonstration, derrière
un avertissement de photosensibilité, sans lecture automatique (`preload="none"`). Tant que le
fichier n'existe pas, rien n'apparaît.

## Films

Deux films d'animation avec voix off, en anglais et en français : le film de 72 s (1920 × 1080) sur
l'accueil, sous le bandeau défilant, et sa version courte de 30 s, verticale (720 × 1280), sur la
page Télécharger, après les images de l'application Android (le visiteur y arrive souvent depuis
un téléphone). Une seule occurrence de chaque film par langue.

- Les `.mp4` (de 4 à 15 Mo chacun) et les affiches `.jpg` ne sont pas dans le dépôt : ils restent dans le
  dossier des films du propriétaire (fichiers `.mp4`, affiches et sous-titres de même nom), et
  `python site/build.py --media <dossier>` copie ceux que déclare `data/films.json` vers
  `dist/media/` (films) et `dist/assets/film/` (affiches). Un fichier déclaré mais absent, ou dont la durée (à
  une seconde près) ou la taille diffère des données, arrête la construction avant qu'elle
  n'efface la précédente ; un index MP4 placé
  après les données donne un avertissement (réencoder avec `-movflags +faststart`).
- Sans `--media`, le site se construit sans aucune section film, et la construction comme
  `check.py` le signalent par un avertissement.
- Les sous-titres `.vtt` (texte fourni par le propriétaire, à ne pas réécrire) sont dans
  `static/film/`, copiés vers `dist/assets/film/` avec les films.
- Chaque section : lecteur natif (`controls`, `preload="none"`, `playsinline`, affiche, largeur et
  hauteur), sous-titres de la langue (`<track kind="captions" default>`), jamais de lecture
  automatique, aucun script ni service tiers ; la politique de sécurité (`media-src 'self' blob:`)
  suffit. Dessous, la transcription dans un `<details>`, tirée du `.vtt` à la construction, sans
  horodatages : un nouveau paragraphe après un silence d'au moins 0,5 s entre deux répliques. Les
  répliques des films s'enchaînent souvent à 0,1 ou 0,2 s : le film de 72 s donne 7 (EN) et
  8 (FR) paragraphes, le film de 30 s un seul. Pas d'avertissement de photosensibilité.
- Référencement : `VideoObject` dans le JSON-LD de la page (nom, description, affiche, date et
  heure de publication avec fuseau, durée ISO 8601, adresse du fichier, langue, transcription), balises `og:video` (l'`og:image`
  reste), extension vidéo de Google dans `sitemap.xml` (`video:video`) ; `.htaccess` avec
  `AddType video/mp4` et `text/vtt`, et un cache d'un an (`immutable`) pour les films copiés,
  nommés un par un.
- YouTube : champ facultatif `youtube` par film et par langue (`null` tant que la version n'y est
  pas). Renseigné, il ajoute un lien discret « Voir sur YouTube » sous le lecteur (lien simple, ni
  lecteur intégré ni script de YouTube, la politique de sécurité ne change pas) et un `sameAs` au
  `VideoObject` ; `contentUrl` reste le fichier du site, sans `embedUrl`. La chaîne du projet
  (`youtube` de `site.json`) donne une pastille « YouTube » dans le pied de page, à côté des liens
  GitHub, et le `sameAs` du bloc `WebSite` (la chaîne est celle de VORQALUX, pas de l'éditeur).
  `check.py` n'exige aucune de ces adresses.
- `check.py` vérifie les sous-titres de chaque film déclaré ; si `dist/media/` existe :
  que l'affiche de chaque film est dans `dist/assets/film/`,
  qu'il ne contient que des films déclarés, que chaque film déclaré y est, dans chaque langue, avec
  un lecteur sur une page et un `VideoObject` dont `contentUrl` vise son `.mp4` ; sur chaque page,
  un `VideoObject` par lecteur de film (source sous `/media/` ; un `<video>` de la macro `{{video}}`
  ne compte pas) et `og:video` ; que les adresses du JSON-LD, d'`og:video` et du plan du site
  mènent à des fichiers de `dist/` ; le cache long et les types du `.htaccess`. Les films sont lus
  dans les sources (`data/films.json`) : contrôler un `dist/` construit depuis une autre révision
  le compare aux données courantes.
- Poids : environ 62 Mo de films ; `dist/` complet (démonstration comprise) pèse environ 69 Mo.

Remplacer un film : encoder le nouveau fichier (H.264 et AAC, `-movflags +faststart`) sous un
**nouveau nom** (le cache des `.mp4` dure un an), le déposer dans le dossier des films avec son
affiche (même nom, `.jpg`) ; copier les sous-titres dans `static/film/` ; mettre à
jour `files`, `width`, `height`, `duration_seconds` et `published` dans `data/films.json`, puis
reconstruire avec `--media` et contrôler. Retirer les anciens sous-titres de `static/film/`.

Google Search Console : après la mise en ligne, renseigner `search_console.meta_content` (balise
meta) ou `search_console.file_name` (fichier `google….html` écrit à la racine).

## À chaque release : modifier `data/targets.json`

1. Mettre `updated` à la date du jour (affichée en pied de page et dans `sitemap.xml`).
2. Pour la cible concernée : `version`, `status` (`available`, `beta`, `experimental`,
   `in_progress`, `planned`), `summary` en anglais et en français (une ou deux phrases honnêtes).
3. Pour chaque canal publié (`channels`) : mettre l'`url` publique (https), et `sha256` pour un
   fichier hors boutique (64 chiffres hexadécimaux, exigé par la construction). L'état « visé »
   saisi avant publication disparaît alors de lui-même (« Publié », ou le texte de
   `state_published`) ; le bouton de téléchargement, l'empreinte, les instructions `install` de la
   page Télécharger et le lien de la page Essayer apparaissent seuls. Exemple, APK Android sur
   GitHub Releases : canal `direct` d'`android`, `url` de la release et `sha256` de l'APK, rien
   d'autre à toucher. Si le résumé d'avant publication dit « rien n'est encore
   publié », écrire à l'avance `summary_published` (anglais et français) : il remplace `summary`
   sur la page Télécharger et dans les données structurées dès qu'un canal de la cible a une `url`
   (cas de Windows : installateur signé, installation sans droits d'administrateur, « Envoyer
   vers »).
   Empreinte pas encore connue : écrire 64 zéros dans `sha256`. Le site se construit, pour relecture,
   et `check.py` échoue en nommant chaque empreinte à remplir ; elle ne s'écrit qu'à cet endroit.
4. Construire, puis contrôler avec les fichiers à publier sous la main :

   ```sh
   python site/build.py --demo <dossier> --media <dossier>
   python site/check.py --livrables <dossier des fichiers publiés>
   ```

   **Ne déposer `site/dist/` que si `check.py --livrables` sort avec le code 0.** L'option recalcule le
   SHA-256 de chaque fichier de `targets.json` présent dans le dossier et le compare à celui du site ; elle
   exige tous les fichiers publiés pour Linux et macOS (canaux qui ont une `url`), et refuse un `dist/`
   construit avant la dernière modification de `targets.json` (empreinte notée dans `dist/build.json`).
   Elle se répète si les fichiers sont dans plusieurs dossiers. Sans elle, `check.py` ne compare aucun
   fichier et une empreinte fausse mais bien formée passe.

Règles : ne jamais mettre d'URL pour un canal non publié ; ne jamais mettre le lien réservé aux
testeurs de Google Play (la construction et le contrôle le refusent) ; `available` exige au moins
un canal public. Les exemples de code des SDK ne s'affichent que s'ils existent dans le dépôt : la
construction vérifie que chaque ligne montrée figure dans le fichier source indiqué. Un exemple
d'une branche pas encore fusionnée porte `pending_ref` : il est alors lu dans git, avec un
avertissement, jusqu'à la fusion. Tout lien `{{repo:chemin}}` vers un fichier absent de la copie
locale donne aussi un avertissement à la construction (à vérifier avant publication).

Champs facultatifs d'une entrée `sdk` : `requirements` (systèmes demandés), `release` (`url` de la release
GitHub et `label` : un bouton de téléchargement paraît sur la page SDK) et `example_note` (phrase qui remplace
« Pas encore d'exemple d'intégration » quand les exemples sont ailleurs que dans `examples`).

## Contrat de la démonstration

La page de démonstration (`/try/` et `/fr/essayer/`) accueille le composant `<vorqalux-sender>`
construit depuis `web/sender` et `crates/web-tx` :

- le site sert sous `/demo/` un dossier de distribution qui contient `vorqalux-sender.js` (module
  ES) et son `.wasm` ; `python site/build.py --demo <dossier>` le copie vers `dist/demo/` (il
  exige `vorqalux-sender.js` à la racine, avertit s'il n'y a pas de `.wasm`) ;
- la page écrit `<vorqalux-sender lang="en" speed="fast">` (ou `lang="fr"`) puis, en fin de corps,
  `<script type="module" src="/demo/vorqalux-sender.js"></script>` ;
- vitesse : le site coche d'avance « Rapide » (`speed="fast"`, décision du propriétaire du
  2026-12-20 : le signal le plus rapide en avant par défaut) ; le visiteur peut toujours cocher
  « Standard » avant de démarrer, et une ligne sous l'écran le lui dit. Le défaut du composant
  sans attribut reste « Standard » pour les sites qui l'intègrent. Relevé du 2026-12-20, un seul
  téléphone (Galaxy S24+, dalle 3200 × 2000 à 120 Hz) : « Rapide » en plein écran, 1 007,6 Kio/s
  annoncés par la page, 4 Mio reçus environ 4 s après l'acceptation ; dans la page hors plein
  écran, 482 Kio/s annoncés, 4 Mio reçus environ 7,5 s après l'acceptation ;
- le composant affiche lui-même son avertissement de photosensibilité et ne démarre que sur un
  geste ; la page affiche avant lui les trois étapes, les conseils de visée et son propre
  avertissement ;
- tant que l'élément n'est pas défini (dossier `/demo/` absent, script bloqué, JavaScript coupé),
  un texte de repli s'affiche à sa place ; il disparaît quand `customElements.whenDefined`
  se résout ;
- politique de sécurité du contenu, la même pour tout le site (voir Hébergement) : pas de style
  en ligne, donc pas d'élément `<style>` dans le shadow DOM du composant (refusé par Chrome ;
  `adoptedStyleSheets`, un `<link>` vers un `.css` de `/demo/` ou les propriétés posées par le
  CSSOM passent) ; pas d'`eval` ; le composant ne charge que des fichiers de `/demo/` (le `.wasm`
  par une URL relative au module, avec repli `WebAssembly.instantiate` si le type MIME manque).

Fichier de démonstration : `static/demo-media/vorqalux-demo.mp4` (716 306 octets, 9 s, 960 × 540,
H.264 et AAC ; 1 Mio au plus ; nom, durée et description dans les deux langues sous `demo_media` de
`data/site.json`). Il est fabriqué par `tools/fabriquer_demo.py` (Pillow, numpy et ffmpeg ; logo
pris dans `assets/brand/`, polices du système en paramètre `--gras` et `--normal`) :

```sh
python -B site/tools/fabriquer_demo.py <dossier de sortie>
```

Images et son sont déterministes ; les octets du `.mp4` peuvent varier avec la version de ffmpeg
(refabriqué le 16 décembre 2026 : 270 images et piste son identiques octet pour octet, fichier
final de 717 029 octets au lieu de 716 306). La page affiche alors « Envoyer le fichier
de démonstration » : le navigateur lit le fichier sur le site puis le passe au composant par
`prepare(blob, nom)`. Sans fichier, le bouton et sa mention dans les étapes n'apparaissent pas. La
page suit aussi l'événement `vorqalux-state` pour afficher l'état de l'émetteur, et
`vorqalux-error`. Elle n'appelle pas `prepare()` pendant une émission (`state` vaut `arming`,
`sending` ou `suspended`) : le composant l'arrêterait ; elle demande d'abord de l'arrêter.

Zone d'envoi : la macro `{{sender-zone}}` (page Essayer, en haut) et `{{sender-zone:lazy}}`
(accueil, juste sous le bandeau, ancre `#send` ou `#envoyer` du bouton principal) écrivent la même
zone : fichier de démonstration, composant (« Rapide » coché d'avance), repli, ligne sur le repli
vers « Standard », lien vers l'application qui reçoit. Sur l'accueil, `site.js` ne charge `/demo/vorqalux-sender.js` (et donc le `.wasm`) qu'au
premier défilement vers la zone ou à la première interaction avec elle ; sans paquet, la page ne lie
aucun script de `/demo/` et garde le repli. Le site n'emploie que les attributs, méthodes et
événements publics du composant.

La zone est présentée comme l'écran du site (toute la largeur utile, sans marge intérieure ni rien
par-dessus la trame). Le composant tient lui-même son cadre en 16:9 (`aspect-ratio` de l'élément,
hauteur minimale 240 px), borné à la hauteur visible moins `--vorqalux-reserved-height`, et se
recentre au départ (`scrollIntoView`). `site.js` mesure ce que la page réserve (marge de défilement
du haut, au moins la hauteur de l'en-tête collant ; rangée du fichier de démonstration et ligne
d'état ; bordure, écart et pied de l'écran) et le donne au composant, ainsi que comme marges de
défilement de l'élément : l'écran entier, son pied et le bouton du fichier de démonstration restent
dans la fenêtre avant et après « Démarrer » (contrôlé à 1366 × 657, 1440 × 900, 1600 × 870,
1920 × 1080 et 360 × 640). Sous 24 rem, l'en-tête reste sur une ligne. « Choisir un fichier », les commandes (Démarrer, Démarrer en plein écran, Plein écran,
Arrêter) et l'avertissement unique sont dans le composant ; le site garde le bouton du fichier de
démonstration et le dépôt d'un fichier autour de l'écran, qui passent par `prepare()`. Pendant l'émission (états `arming`, `sending`, `suspended` de `vorqalux-state`), la
page coupe ses animations et les rétablit ensuite.

Trame exacte au pixel : aucun calque décoratif ne recouvre l'écran d'émission, à aucun moment. Le
grain du site (`body::before`, fixe, `z-index` 100) n'existe pas sur les pages qui portent la zone :
`build.py` leur donne la classe `has-sender` et la feuille de style y supprime le grain ;
`check.py` vérifie les deux. Preuve : `tools/trame_pixels.mjs` (émission réelle dans la page,
boucle d'affichage figée, capture d'écran de la zone du canvas) et `tools/trame_pixels.py`
(comparaison au contenu du canvas) ; attendu : 0 pixel différent, aux échelles 1, 1,25 et 1,5, en
clair et en sombre.

Mettre l'émetteur sur un autre site : `{{web-embed}}` (page Développeurs, ancre `#embed`) écrit le
pas-à-pas en trois étapes ; `{{web-embed:short}}` en donne le rappel. Le lien de téléchargement du
paquet vient de `sdk` › `web` › `package` (`url` et `sha256`) de `data/targets.json` ; vide, la page
renvoie à la construction depuis le dépôt. Les extraits portent `data-check="web-sender"` :
`check.py` vérifie leurs attributs (dont `speed`), fichiers, ligne de style et besoins du serveur
contre le README du composant. Le pas-à-pas suit l'archive du composant : deux fichiers à copier
(`vorqalux-sender.js`, `vorqalux-sender.wasm`), et les deux pages d'exemple `choose-a-file.html` et
`send-this-file.html`. Un bouton « Copier » est ajouté par `site.js` aux blocs `data-copy`.

Chemins du dépôt : toujours `{{repo:@clé}}` (lien) et `{{repo-path:@clé}}` (texte), clés de la table
`repo_paths` de `data/site.json` ; `check.py` refuse un chemin écrit en dur dans les pages ou dans
`targets.json`. Bloc des bibliothèques : `{{libraries}}`.

Réception dans le navigateur (prototype expérimental, en ligne depuis le 2026-12-28) : la page porte un
second volet « Recevoir avec ce navigateur » avec `<vorqalux-receiver lang>`, servi lui aussi sous `/demo/`. Le script
`/demo/vorqalux-receiver.js` n'est écrit dans la page que si le fichier a été copié ; sinon le
volet garde son texte de repli. `--demo` peut être donné deux fois (émetteur, puis récepteur) ; les
fichiers de même nom doivent être identiques. Un fichier dont le nom porte des majuscules est
copié sous son nom en minuscules (dépôt SFTP), à condition qu'aucun script ni page du paquet ne le
cite ; sinon la construction s'arrête. Quand le récepteur est installé, le `.htaccess`
permet la caméra au site lui-même sur `/try/` et `/fr/essayer/` seulement
(`Permissions-Policy: camera=(self)`), et `check.py` le vérifie.

Sans `--demo`, `check.py` signale l'absence de `/demo/vorqalux-sender.js` en avertissement, pas en
erreur : la page reste correcte.

## Hébergement

Apache mutualisé (OVH), HTTPS actif, racine du site = contenu de `dist/`, dépôt par SFTP (pas de
lien symbolique ; noms de fichiers en ASCII minuscule sans espace, contrôlés par `check.py`).
`dist/.htaccess`, engendré par `build.py` :

- `AddType application/wasm .wasm` (indispensable à la démonstration), page `ErrorDocument 404`,
  `Options -Indexes` ;
- redirections permanentes de http vers https et de `www.vorqalux.com` vers `vorqalux.com` (la
  première ne joue que si la variable HTTPS, le port 80 et l'en-tête `X-Forwarded-Proto` disent
  tous http, pour ne pas boucler si le TLS est terminé en amont) ;
- en-têtes sous `<IfModule mod_headers.c>` : `Content-Security-Policy` (`default-src 'self'`,
  `script-src 'self' 'wasm-unsafe-eval'`, `style-src 'self'`, `img-src 'self' data: blob:`,
  `frame-ancestors 'none'`, aucun tiers), `X-Content-Type-Options: nosniff`,
  `Referrer-Policy: no-referrer`, `Permissions-Policy` sans caméra, micro ni géolocalisation
  (caméra permise au site lui-même sur la page Essayer, dans un bloc `<If>`, si le récepteur est
  installé) ; `Strict-Transport-Security` (un an), envoyé sans condition parce que le TLS se termine chez l'hébergeur en amont d'Apache (un navigateur l'ignore en http, RFC 6797 § 8.1) ;
- cache : un an (`immutable`) pour `site.<empreinte>.css`, `demo.<empreinte>.js` et les films de
  `/media/`, un jour pour les autres fichiers, `no-cache` pour le HTML ; types `video/mp4` et
  `text/vtt` déclarés ;
- compression `mod_deflate` sous `<IfModule>`.

Prudence au premier dépôt : si l'hébergeur refuse une directive (`Options -MultiViews`, bloc `<If>`
qui exige Apache 2.4), tout le site répond 500 ; essayer d'abord le fichier dans un sous-dossier.

Si Apache ignore ce fichier, le site reste correct : chaque page porte la même politique de
sécurité en balise `meta` (sans `frame-ancestors`, sans effet en `meta`), aucune page n'a de script
ni de style en ligne (contrôlé), tous les liens sont absolus depuis la racine. Seul le type MIME
du `.wasm` manquerait (le composant a un repli quand le type MIME manque).

À vérifier une fois en ligne : `curl -I http://vorqalux.com/` et `curl -I https://www.vorqalux.com/`
(301 vers `https://vorqalux.com/`), `curl -I https://vorqalux.com/` (en-têtes présents),
`curl -I https://vorqalux.com/n-existe-pas` (404).

## Éditeur et hébergeur

Décision du propriétaire du 2026-12-16 : le site et le projet sont crédités à APROGSYS
(https://www.aprogsys.com), contact helpdesk@aprogsys.com. Le dépôt GitHub reste
https://github.com/freeKC/VORQALUX et ses liens ne changent pas. Hébergeur : OVH SAS, 2 rue
Kellermann, 59100 Roubaix, France. Ces données sont dans `data/site.json` (bloc `owner`), reprises
par le pied de page, la balise `author`, les données structurées, les mentions légales et les
macros `{{publisher}}` (lien vers le site de l'éditeur) et `{{contact}}` (lien `mailto:`). Les
champs `legal_form`, `head_office`, `registration` et `publication_director` restent à `null` tant
que le propriétaire ne les a pas donnés ; chacun ne s'affiche que s'il est rempli.

`check.py` échoue si l'éditeur ou l'hébergeur manque, si l'ancien nom du compte apparaît ailleurs
que dans l'adresse du dépôt, ou si une adresse électronique autre que `contact_email` est publiée.
Il refuse aussi les formules de contournement (« interdit … passez », « contourner », « bypass »),
« aucune onde radio » et ses variantes (on écrit « aucune liaison radio nécessaire au transfert »),
et toute phrase qui accole SHA-256 à « confidentiel », « secret » ou « protégé » : SHA-256 dit
l'intégrité, pas la confidentialité. Dans le texte des SVG servis, il refuse « onde radio », « no radio », « prototype de
recherche » et leurs variantes ; les images matricielles (PNG, WebP) se vérifient à l'œil, et
l'écran « À propos » de l'application n'est plus repris parce qu'il affiche « Prototype de
recherche ». Le schéma de principe `assets/diagrams/07-principe-{fr,en}.png` est produit par
`apps/android/store/sources/legender.py` à partir de `schema-illustration.png` (illustration sans
texte), puis réduit par `tools/derive_images.py`.
