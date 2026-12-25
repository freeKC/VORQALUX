# `vorqalux-sender` : émetteur VORQALUX dans le navigateur

Paquet Web d'émission (backlog IND-I3-02, démonstrateur IND-I3-04, part WebAssembly de
IND-I2-11). Une page prend un fichier choisi par le visiteur et l'émet en lumière sur un
`<canvas>`, sans serveur de traitement : l'application Android VORQALUX (bouton « Recevoir »,
réglages par défaut) doit pouvoir le recevoir. Rien ne quitte le navigateur : le fichier n'est
envoyé nulle part, aucun canal retour, aucune requête réseau après le chargement de la page.

**Statut** : prototype de recherche ; format EXPÉRIMENTAL (§ 4), ce que l'interface ne dit plus
au visiteur (textes allégés à la demande du propriétaire, 2026-12-16) : ce fichier le dit. Des
réceptions réussies sur un seul téléphone, un Galaxy S24+, dont le 2026-12-16 (MESURE, § 6) et le
2026-12-20 avec la 0.3.0, le 2026-12-22 avec la 0.4.0 (ci-dessous). Le reste de l'essai physique
est NOT RUN (§ 6 et § 7).

**Version 0.4.0** (2026-12-20, ligne `IND-I3-06` du backlog, demandes R4 et R17 d'un
intégrateur) : textes fournis par la page hôte (`setTexts`, § 2), la ligne d'avertissement
restant celle du composant ; événement `vorqalux-lap` (tours réels du carrousel, cumulés à
travers les arrêts et les reprises) ; champs `run`, `counterContinued`, `manifestId` et `laps`
ajoutés à `vorqalux-start` (sens de `restart` inchangé, précisé au § 2) ; vitesse `webcam`
(programme `c6:0x16`, § 4), refusée dans une zone où c6:0 ne tient pas, jamais essayée face à une
webcam (NOT RUN). Interface du module : version 3 (vitesse 2, code −5, export
`vq_web_state_tours`) : le `.js` et le `.wasm` de 0.4.0 vont ensemble (§ 1). Aucun changement du
format émis ni des trames
des vitesses `standard` et `fast` (§ 6). La première ligne de `vorqalux-sender-notice.txt` garde
« EXPÉRIMENTAL / EXPERIMENTAL » : la décision qui permettrait de l'en retirer (ligne `IND-I5-43`)
n'est pas prise.

**Publiée le 2026-12-21** : le site vorqalux.com sert la 0.4.0 sous `/demo/` (pages Essayer et
accueil, en français et en anglais, avec `speed="fast"` comme avant : pas de choix « Webcam »), et
son archive est la release GitHub `web-v0.4.0` (§ 1). Aucune réception PHYSIQUE de la 0.4.0 au
moment de la publication (NOT RUN, ni « Standard », ni « Rapide », ni « Webcam ») : les réceptions
physiques consignées avant elle (2026-12-16 et 2026-12-20) ont été faites avec la 0.3.0.

**Reçue physiquement le 2026-12-22** depuis la page en ligne, par l'application Android 0.3.4 sur un
Galaxy S24+ tenu à la main (un seul jeu d'appareils, une exécution chacune) : 4 Mio en « Rapide »,
16 Mio après un arrêt puis « Recommencer l'envoi », 4 Mio en « Standard » ; SHA-256 identique les
trois fois. Vitesse « Webcam » : toujours NOT RUN.

Projet VORQALUX d'APROGSYS (https://www.aprogsys.com) : site https://vorqalux.com, code source
https://github.com/freeKC/VORQALUX, contact helpdesk@aprogsys.com. Licence Apache-2.0, mention
« Copyright 2026 APROGSYS » dans `vorqalux-sender-notice.txt` (`tools/web_notice.py`).

## Démarrage en trois étapes

1. Télécharger l'archive `vorqalux-sender-0.4.0.zip` et la décompresser.
2. Copier `vorqalux-sender.js` et `vorqalux-sender.wasm` dans un même dossier du site.
3. Coller dans une page de ce dossier :

```html
<script type="module" src="vorqalux-sender.js"></script>
<vorqalux-sender lang="auto"></vorqalux-sender>
```

Pour proposer un fichier du site :

```html
<vorqalux-sender lang="auto" src="sample.txt" name="sample.txt"></vorqalux-sender>
```

Réglages du serveur :

- servir les fichiers `.wasm` avec le type `application/wasm` ;
- avec une politique de sécurité (`Content-Security-Policy`), `script-src` doit contenir
  `'wasm-unsafe-eval'`, et l'origine de la page doit être admise par `connect-src` (le `.wasm`)
  et `worker-src` (le composant se lance lui-même comme Worker) ;
- servir la page par un serveur Web (HTTPS ou HTTP) : une page ouverte comme fichier local
  (`file://`) ne fonctionne pas.

L'archive contient aussi deux pages d'exemple complètes (moins de 20 lignes, rien d'autre que le
composant) : `choose-a-file.html` (le visiteur choisit un fichier) et `send-this-file.html`
(fichier du site, attributs `src` et `name`, avec le petit `sample.txt` qu'elle envoie : elle
marche telle quelle), et un court `readme.txt` en anglais et en français. Les blocs ci-dessus sont ceux de `readme.txt` et des exemples, mot pour mot.

## 1. Contenu

| Fichier (dépôt) | Rôle |
|---|---|
| `web/sender/vorqalux-sender.js` | composant `<vorqalux-sender>` ; module ES sans dépendance, qui sert aussi de Worker |
| `web/sender/vorqalux-sender.html` | page de démonstration (12 lignes, sans script, style ni image en ligne) |
| `web/sender/examples/` | `choose-a-file.html`, `send-this-file.html` : pages d'exemple de l'archive (12 lignes) |
| `web/sender/readme.txt` | court mode d'emploi de l'archive, anglais et français |
| `crates/web-tx/` | module WebAssembly d'émission (Rust, hors workspace, sans wasm-bindgen) |
| `tools/build-web.sh` | construction du dossier de distribution et de l'archive, en une commande |
| `tools/web_archive.py` | archive ZIP déterministe (ordre des noms, date et droits fixes) |
| `tools/web_notice.py` | fichier de licence et d'avis du dossier de distribution |
| `tools/web_tx.mjs` | contrôles sous Node (trames, protocole du Worker, présentation, aller-retour) |
| `tools/web_page.mjs` | page dans un navigateur sans tête (aucune fenêtre), sous la politique de sécurité du site : chargement, préparation, dépôt, démarrage par clics approuvés, plein écran, arrêts ; `--exemples` : les deux pages d'exemple |

Construction : `bash tools/build-web.sh [--sortie DOSSIER] [--archive]` (Git Bash, racine du
dépôt ; `CARGO_TARGET_DIR` de l'environnement, dossier par défaut
`${CARGO_TARGET_DIR}-web-tx/demo`). Le dossier produit contient exactement quatre fichiers, tous
préfixés `vorqalux-sender` (le site fusionne sous `/demo/` ce dossier et celui du récepteur Web,
et s'arrête si deux fichiers de même nom diffèrent) :

| Fichier | Taille |
|---|---|
| `vorqalux-sender.js` | environ 70 Kio en 0.4.0 |
| `vorqalux-sender.wasm` | environ 870 Kio ; en 0.3.0, 890 535 octets sous Windows et 890 459 sous Linux (voir plus bas ; la taille exacte dépend aussi du chemin du dépôt) |
| `vorqalux-sender.html` | 344 octets |
| `vorqalux-sender-notice.txt` | licence du projet (Apache-2.0) et avis des 25 composants tiers liés au module |

`--archive` construit en plus, à côté de ce dossier, `vorqalux-sender-<version>.zip` (version de
`crates/web-tx/Cargo.toml`, aujourd'hui 0.4.0) : les quatre fichiers, `readme.txt` et les deux
exemples sous un dossier `vorqalux-sender-0.4.0/` (gardé aussi décompressé à côté, pour le
contrôle des exemples) ; noms en ASCII minuscule ; date (1980-01-01), droits (0644) et ordre fixes
: deux constructions donnent la même archive, octet pour octet (TEST : deux constructions dans
deux dossiers, même SHA-256 ; même Python, même zlib). Le SHA-256 de l'archive est affiché.

**Le `.js` et le `.wasm` vont ensemble.** Le composant vérifie la version de l'interface du
module à son chargement (3 en 0.4.0, 2 en 0.3.0) et refuse tout autre : un `vorqalux-sender.js`
de 0.4.0 avec un `vorqalux-sender.wasm` de 0.3.0 (ou l'inverse, par exemple un `.wasm` resté en
cache) ne prépare aucun fichier, et la page reçoit `vorqalux-error` avec `where: "init"` et le
message « module : interface 2, 3 attendue » (en français, venu du composant). Changer les deux
fichiers ensemble, et ne pas servir le `.wasm` avec un cache plus long que le `.js`.

Cette égalité vaut **à système de construction égal et à chemin du dépôt égal**. Chemin : deux
copies de travail du même commit, à deux chemins différents sur le même poste Windows, donnent
deux archives différentes (seul `vorqalux-sender.wasm` diffère), et chacune est reproduite à
l'identique par deux constructions depuis son propre chemin (MESURE du 2026-12-20). Cause
VÉRIFIÉE le 2026-12-21 : dans le module, les empreintes des 8 crates du dépôt (dans les noms de
symboles) changent avec le chemin, celles des 20 crates du registre non. Ce ne sont pas les
drapeaux `--remap-path-prefix` : une construction depuis le second chemin avec EXACTEMENT les
drapeaux du premier donne les mêmes empreintes que celle avec ses propres drapeaux (le remappage
ne peut donc pas corriger). C'est l'identité que Cargo donne aux dépendances par chemin situées
HORS de la racine du workspace de `crates/web-tx` (son propre workspace) : le chemin absolu y
entre. Essai : `crates/web-tx` rendu membre du workspace racine (modification temporaire, non
gardée), deux copies de travail à deux chemins donnent un `.wasm` identique octet pour octet,
sans aucun chemin absolu dedans. Ce changement n'est pas fait (ligne `IND-I3-10` de
`docs/backlog.csv`). D'ici là, pour retrouver l'empreinte d'une archive publiée, il faut la
construire depuis le même chemin, sur le même système ; l'empreinte publiée est celle de
l'archive construite pour la publication. Archive publiée de la 0.4.0 (release GitHub
`web-v0.4.0`, 2026-12-21) : `vorqalux-sender-0.4.0.zip`, 447 370 octets, SHA-256
`5be6d20341d22ecd48a918badafb300da9e8900b46e53747806341512897c464`, construite sous Windows ;
deux constructions depuis le même chemin du dépôt ont donné cette empreinte. Système : entre Linux et Windows, sept fichiers sur
huit sont identiques et seul `vorqalux-sender.wasm` diffère (MESURE du 2026-12-18, même commit) :
le module garde, pour ses messages de panique, 78 chemins de sources relatifs écrits à la façon du
système qui l'a construit (`./crates/...` sous Linux, `.\crates\...` sous Windows). Les chemins
absolus sont déjà retirés par `tools/build-web.sh` (`--remap-path-prefix`) : le module ne contient
ni dossier local ni nom de compte. Aucun réglage connu du compilateur stable n'unifie ces
séparateurs (`--remap-path-prefix` ne réécrit que le début d'un chemin). Les archives publiées
(`web-v0.3.0`, `web-v0.4.0`) et le module servi par le site sont construits sous Windows : pour retrouver leur
empreinte, construire sous Windows ; une construction sous Linux part des mêmes sources et donne
une autre empreinte (ligne `IND-I3-05` de `docs/backlog.csv`).

## 2. Contrat avec le site

Le site sert le dossier de distribution **tel quel** sous `/demo/` et écrit dans sa page :

```html
<script type="module" src="/demo/vorqalux-sender.js"></script>
<vorqalux-sender lang="fr"></vorqalux-sender>
```

Exigences d'hébergement :

- les quatre fichiers dans le même dossier : le composant charge `vorqalux-sender.wasm` à côté de
  lui (`new URL("vorqalux-sender.wasm", import.meta.url)`) et se relance lui-même comme Worker
  (`new Worker(import.meta.url, { type: "module" })`) : le script doit venir de la **même
  origine** que la page. Sans Worker, le composant refuse d'émettre (erreur `init`) : aucun repli
  sur le fil principal, où le rendu retarderait l'arrêt ;
- type MIME `application/wasm` pour `.wasm` conseillé (compilation en flux) ; sans lui, le module
  est compilé après téléchargement complet (contrôlé) ;
- aucun en-tête COOP ni COEP exigé (aucune mémoire partagée, un seul fil de calcul) ; HTTPS ou
  `localhost` conseillé (maintien de l'écran allumé, Wake Lock, réservé aux contextes sûrs) ;
- **taille du cadre** : le cadre ne déborde jamais de son conteneur ni de la fenêtre. Largeur :
  100 % du conteneur. Hauteur : celle des proportions (16:9 par défaut), bornée à la hauteur
  visible de la fenêtre (`100dvh`) moins ce que la page réserve (variable
  `--vorqalux-reserved-height`, 0 par défaut : la page y met la hauteur de son en-tête collant
  par exemple) ; quand la place manque, la proportion s'efface. Hauteur minimale 240 px (variable
  `--vorqalux-min-height`, elle-même bornée à la hauteur visible), qui ne force jamais la
  largeur. La page peut changer les proportions (`aspect-ratio` de l'élément, ou la variable
  `--vorqalux-aspect-ratio`) ou donner une hauteur (`vorqalux-sender { height: 70vh; }` : la
  borne de la fenêtre s'applique encore). Contrôlé sans réglage à 360 × 640, 1366 × 657 et
  1600 × 870 : aucun débordement (§ 6). Plus le cadre est grand, plus la trame est grande ; dans
  un petit cadre, le panneau dit « Plus rapide en plein écran. » (§ 2, Plan de la trame) ;
- **jamais d'émission à moitié visible** : au départ dans la page, le cadre est amené dans la
  fenêtre (`scrollIntoView` centré) avant la première trame ; pendant l'émission, dès qu'une
  partie de la zone (marge noire de 8 px tolérée) sort de la fenêtre ou d'un conteneur qui la
  coupe (`IntersectionObserver`), l'envoi se suspend (« En pause : une partie de la zone est
  hors de l'écran. Faites défiler ou passez en plein écran. ») et reprend tout seul quand elle
  est de nouveau entière. Ce contrôle ne voit pas un élément de la page posé PAR-DESSUS la zone
  (en-tête collant, grain décoratif) : à la page de ne rien poser sur le cadre.

**Comme un lecteur vidéo.** L'émission démarre DANS le cadre de l'élément (bouton « Démarrer ») ;
une barre de 32 px en haut du cadre, hors de la zone du signal, montre « Arrêter », « Plein
écran » et l'avancement (nom du fichier, « tour n : p % »). « Plein écran » met l'élément en plein
écran et « Quitter le plein écran » le ramène dans la page SANS arrêter le transfert : la zone
change de taille, l'émission se suspend 400 ms, puis reprend dans une trame recalculée pour la
nouvelle zone (même fichier, même manifeste, compteur continué) ; un récepteur commencé dans la
page finit en plein écran (SIMULATION, § 6, essai (d)). Avant le départ, un second bouton discret
« Démarrer en plein écran » part directement en plein écran. Toute autre sortie du plein écran
(touche Échap, geste du système) ARRÊTE l'émission (raison `fullscreen-exit`) : Échap reste une
touche d'arrêt.

**Politique de sécurité du contenu.** Le composant fonctionne sous celle que sert le site
(chaîne exacte transmise par le lot site le 2026-12-16 ; en-tête HTTP, la balise meta étant la
même sans `frame-ancestors`) : `default-src 'self'; script-src 'self' 'wasm-unsafe-eval';
style-src 'self'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; worker-src
'self' blob:; media-src 'self' blob:; manifest-src 'self'; object-src 'none'; base-uri 'none';
form-action 'none'; frame-ancestors 'none'`, et sous son résumé plus court (`default-src 'self';
script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:;
frame-ancestors 'none'`) : contrôlé sans tête, aucune violation (§ 6). Il n'emploie ni `eval`,
ni `new Function`, ni script, style, attribut `style` ou image en ligne, ni gestionnaire écrit
dans du HTML : style par feuille construite (`adoptedStyleSheets`), taille du canvas par le
CSSOM. Ses seuls besoins : `'wasm-unsafe-eval'`, le Worker de module à la même origine
(`worker-src`, ou à défaut `script-src 'self'`), et `connect-src 'self'` (ou `default-src
'self'`) pour charger le `.wasm`. Sans feuilles construites (Safari antérieur à 16.4), un élément
`<style>` est essayé, refusé par cette politique : le composant y est sans mise en forme, le
canvas garde sa taille (NOT RUN dans un tel navigateur).

**Le fichier ne quitte pas le navigateur.** Le composant ne fait que trois sortes de requêtes :
le module `.wasm` et son propre script (Worker) au chargement, et le fichier de l'attribut `src`
au clic sur son bouton. Le contenu d'un fichier choisi, déposé ou passé par `prepare` va au
Worker du composant (même page) et nulle part ailleurs : aucun `fetch`, aucun envoi (contrôlé :
aucune requête vers le serveur pendant la préparation, les émissions et les arrêts, réseau coupé ;
aucune violation de `connect-src`).

**Fichier fourni par la page** : attribut `src` (bouton « Envoyer « nom » », `fetch` au clic,
même origine ou CORS), ou script de la page qui le récupère elle-même et le passe par
`prepare(blob, name)` ; le visiteur peut aussi en choisir ou en déposer un. Exemple (script du
site, fichier séparé) :

```js
const res = await fetch("/demo-files/exemple.pdf");
await document.querySelector("vorqalux-sender").prepare(await res.blob(), "exemple.pdf");
```

`prepare` n'affiche aucun signal ; le démarrage reste un geste du visiteur (§ 2, Méthodes).

### Attributs

| Attribut | Valeurs | Effet |
|---|---|---|
| `lang` | `fr`, `en`, `auto` | langue des textes ; absent : `lang` du document, puis langue du navigateur ; `auto` : langue du navigateur ; tout ce qui ne commence pas par `fr` donne l'anglais |
| `src` | URL | fichier proposé par le site (bouton « Envoyer « nom » ») ; lu par `fetch` seulement au clic, soumis à CORS |
| `name` | texte | nom annoncé pour `src` (défaut : dernier segment de l'URL) |
| `speed` | `standard` (défaut), `fast`, `webcam` | vitesse cochée par défaut dans le panneau (§ 4, « Vitesses ») ; le visiteur peut la changer avant de démarrer, son choix l'emporte ensuite ; une autre valeur vaut `standard`. `webcam` (depuis 0.4.0) ajoute un troisième choix, « Webcam », aux deux autres, qui restent proposés ; sans cet attribut, le panneau n'en montre que deux. La vitesse d'une émission est FIGÉE à son départ : un changement de l'attribut pendant une émission ou une suspension n'a d'effet qu'au départ suivant, voulu par le visiteur |
| `no-picker` | présent ou absent | pas de bouton « Choisir un fichier » dans le panneau d'accueil (la page pose le sien et appelle `prepare`) ; le dépôt d'un fichier sur l'élément reste possible |
| `no-fullscreen` | présent ou absent | aucun bouton de plein écran (ni « Démarrer en plein écran », ni « Plein écran » pendant l'émission), ni la phrase « Plus rapide en plein écran. » : émission dans la page seulement |
| `details` | présent ou absent | détails techniques à l'écran (SHA-256 du fichier, trame, module, programme, états montrés et prolongés, cadence) ; même effet si l'adresse de la page finit par `#essai` (essais physiques, § 7) |
| `fill` | présent ou absent | l'élément couvre toute la fenêtre (`position: fixed`, proportions ignorées) : page de démonstration |

Propriétés CSS de l'élément lues par le composant : `aspect-ratio` (16:9 par défaut, ou la
variable `--vorqalux-aspect-ratio`), `--vorqalux-reserved-height` (hauteur de la fenêtre
réservée par la page, 0 par défaut), `--vorqalux-min-height` (240 px par défaut). Les boutons
de plein écran n'apparaissent que si le navigateur le permet (`document.fullscreenEnabled` :
pas dans une `iframe` sans `allow="fullscreen"`).

**Hôte déjà en plein écran** (application qui montre la page dans une vue web embarquée, par
exemple) : `<vorqalux-sender fill no-fullscreen>`. `fill` fait couvrir toute la fenêtre à
l'élément, `no-fullscreen` retire tout bouton de plein écran et la phrase « Plus rapide en plein
écran. » ; si la vue web n'autorise pas le plein écran, ces boutons se cachent d'eux-mêmes
(ci-dessus). LU dans le code (`_fsAllowed` et la règle `:host([fill])` de `vorqalux-sender.js`),
présents depuis `web-v0.3.0` ; jamais essayé dans une vue web embarquée (NOT RUN).

**État** : attribut `data-state` posé par l'élément, propriété `state`, et événement
`vorqalux-state` à chaque changement. Pour une page qui affiche « prêt », « en cours », « arrêté » :

| État | Sens | Affichage proposé |
|---|---|---|
| `idle` | aucun fichier | « choisissez un fichier » |
| `reading`, `preparing` | lecture, empreintes | « préparation » |
| `ready` | fichier préparé, rien n'est émis | « prêt » |
| `arming` | mesure de la cadence (écran noir) | « en cours » |
| `sending` | émission | « en cours » |
| `suspended` | émission interrompue : changement de taille (dont le passage au plein écran et retour), zone trop petite, zone en partie hors de la fenêtre, pixels inexacts, cadence changée (reprise automatique) | « en pause » |
| `stopped` | arrêté (raison dans `vorqalux-stop`) | « arrêté » |
| `error` | erreur (détail dans `vorqalux-error`) ; fichier à choisir de nouveau | « erreur » |

**Plan de la trame** : dès qu'un fichier est prêt, et à chaque changement de vitesse ou de taille
du cadre avant le départ, l'élément publie la trame prévue dans sa zone : événement
`vorqalux-plan` et attribut `data-reduced` (`true` ou `false`). Zone réduite (`reduced`) : la
règle `fit_surface` a réduit le module sous le module demandé (20) ou retiré des types du
programme ; le panneau dit alors « Plus rapide en plein écran. » (aussi rappelé dans la barre
pendant une émission dans la page). La page hôte peut s'en servir pour agrandir le cadre.

### Méthodes

- `prepare(blob, name)` : prépare un `File` ou un `Blob` (lecture, empreintes, manifeste) ;
  n'affiche aucun signal. Deux appels rapprochés : seul le dernier compte (chaque préparation
  porte un numéro). Nom tronqué à 128 octets UTF-8 (limite du manifeste).
- `stop()` : arrêt immédiat (sans effet hors émission).
- propriété `speed` (lecture) : vitesse du prochain démarrage, `standard`, `fast` ou `webcam`.
- `setTexts(texts)` (depuis 0.4.0) : textes de la page hôte (ci-dessous) ; `setTexts(null)`
  revient aux textes du composant. Propriété `texts` (lecture) : copie gelée des textes de l'hôte
  en vigueur, ou `null`.
- propriété `laps` (lecture, depuis 0.4.0) : tours du carrousel achevés pour le fichier préparé,
  cumulés à travers les arrêts, les reprises et les changements de taille (0 après chaque
  nouvelle préparation).

Il n'existe volontairement **aucune** méthode de démarrage. L'émission ne commence que par un clic
réel (`isTrusted`) sur « Démarrer » ou « Démarrer en plein écran », boutons actifs une seconde
après l'affichage du panneau, l'appui devant commencer après leur activation.

### Textes fournis par la page hôte (depuis 0.4.0)

Une application qui embarque l'élément peut lui donner ses propres textes, dans sa langue et avec
ses mots (« ouvrez MonApplication ou VORQALUX », par exemple) :

```js
const emetteur = document.querySelector("vorqalux-sender");
emetteur.setAttribute("lang", "de"); // langue de la page (la ligne d'avertissement reste en anglais)
emetteur.setTexts({
  intro: "Wählen Sie eine Datei oder legen Sie sie hier ab.",
  choose: "Datei wählen",
  phone: "Auf dem Telefon: die App öffnen und auf dieses Bild richten.",
  start: "Starten",
  resume: "Erneut senden",
  lap: "Runde {n}: {pct} %",
  sizeUnit: ["B", "KiB", "MiB"],
  decimal: ",",
});
```

- Clés (toutes facultatives ; une clé absente garde le texte du composant dans la langue de
  `lang`) : `title`, `intro`, `choose`, `useSrc` (gabarit `{name}`), `reading`, `preparing`,
  `cancel`, `tooBig` (gabarit `{max}`), `empty`, `phone`, `start`, `startFs`, `resume`,
  `another`, `speedLegend`, `speedStandard`, `speedStandardHint`, `speedFast`,
  `speedFastHint`, `speedWebcam`, `speedWebcamHint`, `fasterFs`, `measuring`, `stop`,
  `fullscreen`, `exitFullscreen`, `lap` (gabarits `{n}`, `{pct}`), `stopped`, `resized`,
  `cadence`, `tooSmall`, `inexact`, `offscreen`, `error`, `noWorker`, `unsupported`, `sep`
  (séparateur avant un détail, « : » en anglais, « : » précédé d'une espace en français),
  `sizeUnit` (trois unités : octets, Kio, Mio) et `decimal` (séparateur décimal des tailles).
  Le texte de chaque clé est celui de `TEXTS` dans `vorqalux-sender.js`.
- Clés `webcamZone` (vitesse « Webcam » refusée dans la zone, § 4), `webcamFs` (« Pour une
  webcam, passez en plein écran. », à la place de `fasterFs` quand la vitesse « Webcam » tient à
  un module réduit, § 4) et `warningHidden` (départ refusé parce que la ligne d'avertissement
  n'est pas entière, ci-dessous) : messages (200 caractères au plus).
- Refus, levés par `setTexts` sans rien appliquer : clé inconnue, la clé `warn`, valeur qui
  n'est pas une chaîne (`sizeUnit` : tableau de trois chaînes de 8 caractères au plus), texte vide
  ou fait d'espaces (sauf `sep`), texte qui contient un caractère de contrôle ou de sens
  d'écriture (U+0000 à U+001F, U+007F à U+009F, U+061C, U+200E, U+200F, U+2028, U+2029, U+202A à
  U+202E, U+2066 à U+2069), et texte trop long pour sa famille : 40 caractères pour les libellés
  de bouton et les libellés courts (`title`, `choose`, `reading`, `preparing`, `cancel`, `start`,
  `startFs`, `resume`, `another`, `speedLegend`, `speedStandard`, `speedFast`, `speedWebcam`,
  `stop`, `fullscreen`, `exitFullscreen`, `lap`, `error`), 60 pour `useSrc` (avant le nom), 80
  pour les indications des vitesses (`speedStandardHint`, `speedFastHint`, `speedWebcamHint`), 4
  pour `sep` et `decimal`, 200 pour les messages (toutes les autres clés). `decimal` est posé tel
  quel (aucun motif de remplacement interprété). Les textes du composant respectent ces bornes
  (contrôlé, § 6).
- **La ligne d'avertissement de scintillement n'est pas remplaçable** dans cette version : le
  propriétaire n'a pas donné son accord. Elle reste celle du composant, en français si `lang`
  commence par `fr`, en anglais sinon (avec son propre attribut `lang`), jamais vide, et elle est
  affichée dans le panneau de chaque bouton de départ, avant chaque départ, quels que soient les
  textes de l'hôte. Une page dans une autre langue montre donc cette ligne en anglais.
- **Toujours visible avec le bouton de départ** : la ligne et les boutons de départ
  (« Démarrer », « Démarrer en plein écran », « Recommencer l'envoi ») forment un bloc, la ligne
  juste au-dessus des boutons, placé en dernier dans le panneau : aucun défilement ne peut montrer
  un bouton de départ en ayant fait sortir la ligne par le haut. Le bloc est collé au bas de la
  partie visible du panneau (`position: sticky`). Ses boutons ont une cible d'au moins 44 px de
  haut pour le doigt ; le composant mesure le bloc à chaque rendu du panneau et à chaque
  changement de taille, et ne passe à une forme COMPACTE (texte de 14 px, environ 30 px de haut,
  marges réduites) que si le bloc ne tiendrait pas dans la hauteur utile du panneau. Avec des
  libellés d'hôte de 40 caractères (le maximum), le bloc tient ainsi dans le plus petit panneau
  (208 px de haut, cadre de 240 px) dès 280 px de large, et reste visible, ligne entière, à toute
  position de défilement (contrôlé sans tête en 280 × 240, 320 × 240, 360 × 300, 360 × 640 et
  1280 × 900, § 6 ; forme normale et boutons d'au moins 44 px en 1280 × 900 et en 360 × 640,
  forme compacte en 280 × 240 et 320 × 240). Au clic, le composant vérifie
  encore que la ligne est entièrement dans la partie visible du panneau et de la fenêtre ; sinon,
  aucun départ, et le refus est DIT : message `warningHidden` en tête du panneau (« Envoi non
  démarré : l'avertissement au-dessus du bouton doit être entièrement visible. Agrandissez la
  zone, puis recommencez. »), un `vorqalux-error` `where: "warning-hidden"` par clic refusé,
  boutons de nouveau inactifs pendant leur délai et ligne ramenée en vue. Cela n'arrive plus que
  dans un cadre plus bas que le bloc (par exemple une page qui force 110 px de haut), où aucun
  départ n'est possible.
- Effet immédiat hors émission ; pendant une émission, la barre change tout de suite et le
  panneau au prochain affichage. Les messages d'erreur venus du module (préparation, zone) restent
  en français, après le texte `error`.
- Langue : avec des textes de l'hôte, l'attribut `lang` de la racine du composant prend celui de
  l'élément (ou du document) ; sans eux, `fr` ou `en`.

**Avertissement de scintillement** (arbitrage du pilote après la relecture du 2026-12-16) : c'est
le seul avertissement du composant, une ligne courte (« Attention : cette zone clignote vite et
peut provoquer des crises chez les personnes épileptiques photosensibles. »), sans encadré ni
étape de plus. Elle est dans le panneau de TOUT bouton de départ, à chaque départ : panneau
« prêt » (aussi pour un second fichier) et panneau d'arrêt (« Recommencer l'envoi ») ; un écran
partagé (salon, salle de réunion) reste couvert. Le composant refuse de démarrer si elle n'est
pas dans le panneau du bouton (contrôlé : chaque départ précédé de la ligne à l'écran moins de
250 ms avant, `tools/web_page.mjs`). Après un arrêt, le panneau, placé en haut à gauche (loin du
doigt qui vient d'arrêter), montre « Recommencer l'envoi » et « Choisir un autre fichier », actifs
après 1,5 s : un appui réflexe ne redémarre rien.

### Événements

Tous `CustomEvent`, `bubbles` et `composed`, détail dans `event.detail`. Écoutez-les sur
l'élément : l'arrêt `removed` est émis par un élément déjà retiré, qui ne le fait plus remonter
au `document`.

| Événement | Quand | Détail |
|---|---|---|
| `vorqalux-progress` | lecture puis préparation du fichier | `phase` (`read`, `prepare`), `done`, `total` (octets) |
| `vorqalux-ready` | fichier préparé | `name`, `size`, `sha256`, `manifestId`, `chunks`, `prepareMs` |
| `vorqalux-plan` | trame prévue, avant le départ (§ 2, Plan de la trame) | `ok` ; si `ok` : `reduced`, `speed`, `frameWidth`, `frameHeight`, `zoneWidth`, `zoneHeight` (pixels physiques), `module`, `moduleRequested`, `program`, `requestedProgram`, `level` ; sinon `message` (zone trop petite) et, depuis 0.4.0, `webcam` (vrai : zone refusée pour la vitesse « Webcam ») |
| `vorqalux-state` | à chaque changement d'état | `state`, `previous` |
| `vorqalux-start` | premier état MONTRÉ, au démarrage et à chaque reprise (changement de taille, plein écran, cadence) ; jamais pour une trame refusée | `restart`, `frameWidth`, `frameHeight`, `zoneWidth`, `zoneHeight` (pixels physiques), `module`, `moduleRequested`, `program`, `requestedProgram`, `level` (`requested`, `reduced`, `fallback`), `reduced`, `fullscreen`, `hz` (cadence mesurée), `hold`, `stateMs`, `netKiBs` et `minSeconds` (CALCULÉS, jamais affichés au visiteur), `initialCounter`, `speed` (`standard`, `fast`, `webcam` : celle figée au départ), `exactPixels`, `experimental` ; depuis 0.4.0 : `run`, `counterContinued`, `manifestId`, `laps`, `lapStates` (ci-dessous) |
| `vorqalux-lap` (depuis 0.4.0) | un tour du carrousel achevé, à l'affichage de l'état qui porte le dernier groupe de symboles du tour (ci-dessous, « Tours du carrousel », et ses limites) | `laps` (tours achevés pour ce fichier, cumulés à travers les arrêts, les reprises et les changements de taille), `completed` (tours achevés par cet état, 1 en pratique), `statesInLap` (états montrés depuis le début de ce tour), `counter` (compteur de cet état), `run`, `speed`, `fullscreen` |
| `vorqalux-stop` | arrêt | `reason` (`button`, `pointer`, `escape`, `hidden`, `pagehide`, `fullscreen-exit`, `removed`, `new-file`, `api`, `error` ; depuis 0.4.0 `webcam-zone` : reprise refusée en vitesse « Webcam » pendant une émission qui avait montré des états ; jamais pour un départ refusé avant tout état), `statesShown`, `statesProlonged`, `seconds`, `hz` ; depuis 0.4.0 : `laps` |
| `vorqalux-error` | erreur | `where` (`init`, `read`, `prepare`, `fit`, `start`, `render`, `worker`, `canvas`, `calibration` ; depuis 0.4.0 `webcam-zone` : vitesse « Webcam » refusée dans la zone, fichier gardé, panneau « prêt » ; `warning-hidden` : départ refusé, ligne d'avertissement pas entièrement visible), `message` |

Sens des champs de départ de `vorqalux-start` :

- `restart` (inchangé depuis `web-v0.3.0`) : vrai quand cette trame suit une autre trame du MÊME
  départ, après une suspension reprise toute seule (changement de taille, passage au plein écran
  et retour, cadence changée, zone revenue dans la fenêtre) ; faux au premier état montré d'un
  départ par un bouton, « Recommencer l'envoi » compris. C'est ce qu'a relevé la séance du
  2026-12-20 (`restart: false` à la reprise après « Arrêter ») ; ce champ ne dit donc PAS si le
  récepteur peut poursuivre la session.
- `run` : rang du départ voulu par le visiteur pour ce fichier préparé (1 au premier
  « Démarrer », 2 au premier « Recommencer l'envoi »…).
- `counterContinued` : vrai quand au moins un état de ce fichier préparé a déjà été montré : le
  compteur de cette trame suit alors le dernier état montré (reprise automatique, « Recommencer
  l'envoi ») ; faux tant qu'aucun état n'a été montré pour ce fichier (premier départ, ou départ
  refusé ou suspendu avant tout état), le compteur étant celui tiré au hasard.
- `manifestId` : identifiant du manifeste (SHA-256 hexadécimal, comme `vorqalux-ready`) ; le
  même à chaque départ d'un même fichier préparé.
- `laps` : tours achevés jusque-là (comme la propriété `laps`).
- `lapStates` : états d'un tour, CALCULÉS par le module pour cette trame (ci-dessous).

Une page qui veut savoir si un récepteur peut poursuivre lit `counterContinued` et `manifestId`,
pas `restart`.

**Tours du carrousel** (depuis 0.4.0). Le module émet le fichier en carrousel. Le manifeste fixe
le nombre de symboles d'un chunk, K = 1 024 symboles de 256 octets (256 Kio) ; tous les chunks
comptent pour K, y compris le dernier, plus court, et le chunk unique d'un petit fichier. Un TOUR
est achevé quand chaque chunk a reçu, depuis le tour précédent, son quota de symboles :
`⌈(K + 2)(1 + ε)⌉`, soit 1 129 symboles par chunk en session mêlée (ε = 0,10), arrondi au
multiple de la taille de bloc en session à un type. Ce quota est celui d'un chunk entier, même pour
un petit fichier. Android jusqu'à la 0.3.4, iPhone 0.3.2 et Windows jusqu'à la 0.3.1
attendent toujours les K symboles du chunk, même pour un petit fichier : pour eux, rien ne change, et
un tour reçu sans perte suffit, avec 10 % de marge. L'application Windows 0.3.2,
l'application Android 0.3.5 et l'application iPhone 0.3.3 peuvent reconstruire un petit fichier plus tôt (ADR 0022) : vu en
simulation, et dans quelques prises par webcam le 2026-12-23 (rapport
`research/reports/SEANCE_petits_contenus_2026-12-23.md`) ; sur un téléphone Android, de petits fichiers ont
été reçus ce jour-là, sans mesure d'un gain de temps, ni sur un iPhone depuis. L'émission est la même dans les deux cas. Le compte vient du carrousel lui-même
(`FastCarousel::tour` de `crates/sched`, rendu avec chaque état par `vq_web_state_tours`) ; un
essai le recalcule d'après les seuls groupes de symboles émis et trouve les mêmes frontières,
état par état (§ 6). Chaque démarrage, « Recommencer l'envoi » et reprise après une suspension
ouvre une nouvelle session dont le carrousel repart de sa première fenêtre : le tour en cours à
ce moment n'est pas compté, et le composant cumule les tours achevés de chaque émission
(`laps`). Un tour compté est un passage complet et sans interruption ; un récepteur arrivé en
cours de route, ou qui perd des états, a besoin de plus d'un tour. Pour arrêter après N tours :
écouter `vorqalux-lap` et appeler `stop()` quand `laps` atteint N.

Limites de `laps` après une reprise :

- vitesse « Webcam » (session à un type) : la nouvelle session repart des MÊMES symboles que la
  précédente (aucun décalage de tour tiré du compteur à un type ; TEST
  `reprise_a_un_type_reemet_le_debut_du_tour`, § 6). Après une reprise, un « Recommencer
  l'envoi » ou un passage au plein écran (le bouton « Plein écran » de la barre déclenche une
  reprise), un tour n'apporte rien de neuf à un récepteur qui suivait déjà, tant qu'il n'a pas
  dépassé ce qui avait été émis avant ; `laps` compte pourtant ce tour : il SURESTIME alors ce
  que le récepteur a reçu de neuf. Correction prévue dans le cœur, pas dans cette version (ligne
  `IND-I3-08` de `docs/backlog.csv`) ;
- « Standard » et « Rapide » (sessions mêlées) : le tour de départ suit le compteur, et les
  symboles émis après une reprise sont neufs (TEST sur 40 états avant la reprise et 8 après). Au
  bout d'une émission longue, la suite des tours reboucle (`⌊2²⁴/E⌋` tours, E le pas des tours,
  environ 7 400 tours pour le fichier d'essai de 300 000 octets) : une reprise après un nombre
  d'états de cet ordre (une centaine de tours en « Standard » pour ce fichier) peut retomber sur
  des symboles déjà émis (DÉDUIT de `crates/sched/src/fast.rs`, non essayé).

La barre montre « tour n : p % » : `n` est le numéro du tour en
cours (tours achevés plus un), `p` une ESTIMATION (états montrés depuis le début du tour rapportés
à `lapStates`, plafonnée à 99 %). `lapStates` (champ de `vorqalux-start`, CALCUL du module) :
nombre de chunks × quota d'un chunk ÷ symboles de données d'un état. `minSeconds` (taille du
fichier au débit NET) n'est donc pas la durée d'un tour : fichier de 300 000 octets en
1904 × 1064, « Standard », tour de 61 à 64 états relevés pour 62,6 d'après `lapStates` et 35,8
d'après `minSeconds` (TEST, § 6).

### Textes montrés au visiteur

Allégés (demande du propriétaire, 2026-12-16) : ce qu'il faut faire (« Choisissez ou déposez un
fichier. Il reste dans ce navigateur. » ; « Sur le téléphone : ouvrez VORQALUX, touchez
« Recevoir » et visez cet écran. » ; en anglais « tap “Recevoir” (Receive) », l'application
n'existant qu'en français), le nom et la taille du fichier (sans caractères de contrôle ni de sens
d'écriture), la vitesse, la ligne d'avertissement, les boutons, l'avancement « tour n : p % » et les messages d'arrêt ou de pause. Ni
« expérimental », ni format, ni réception non confirmée, ni précision technique : ces détails sont
dans ce fichier (et à l'écran avec `details` ou `#essai`). Anglais et français, choisis par
`lang`, ou textes de la page hôte (`setTexts`, ci-dessus), sauf la ligne d'avertissement.

### Tailles

- fichier : 32 Mio au plus (refus avant lecture au-delà, et vide refusé). Raison : le fichier
  entier vit dans la mémoire du module, et la durée : au débit NET CALCULÉ d'une trame
  1904 × 1064 à 20 états par seconde (164 Kio/s), un tour de 32 Mio dure environ 3 minutes 20 ;
  dans une trame 1264 × 704 (114 Kio/s), environ 4 minutes 45, sans compter les pertes réelles
  (débits jamais mesurés depuis un navigateur). Mémoire du module MESURÉE sous Node : 37 Mio pour
  un fichier de 4 Mo, 151 Mio pour 32 Mio (trame 1904 × 1064) ;
- zone d'émission : la surface du canvas (le cadre sous la barre de 32 px) en pixels PHYSIQUES
  moins 8 pixels de chaque côté (la marge de l'application Android) ; la trame est décidée par la
  règle partagée `fit_surface` : plus petite surface acceptée 518 × 291 (au-dessous : envoi
  suspendu, « agrandissez la fenêtre »), plus grande 8192 × 8192 (trame ramenée à 5120 × 2880 si
  besoin).

### Navigateurs

Fonctions employées : modules ES, Workers de type module, WebAssembly, `ResizeObserver` avec la
boîte `device-pixel-content-box`, `requestAnimationFrame`, `putImageData`, `Fullscreen API`,
`aspect-ratio`, Wake Lock (facultatif). Disponibilité par navigateur :
`docs/product/PLATFORM_INTEGRATION_MATRIX.md` § 4.1 (sources de l'éditeur, non vérifiées par
nous). Safari n'expose pas `devicePixelContentBoxSize` : la taille physique y est arrondie depuis
la taille CSS × `devicePixelRatio`, et l'émission n'a lieu que si cette taille tombe juste (sinon
: envoi suspendu, « pixels inexacts ») ; le plein écran d'un élément n'existe pas sur iPhone
(aucun bouton de plein écran, émission dans la page). Essayé : Chrome 159 et Edge 160 sans tête
(un seul moteur, Chromium, aucune fenêtre affichée) ; Chrome 159 en émission réelle, fenêtre sur
la dalle d'un portable vers un téléphone (§ 6). Firefox, Safari et les navigateurs mobiles : NOT
RUN. Versions minimales des navigateurs : non établies (aucun essai hors des deux versions
ci-dessus). Une construction pour moteurs anciens (Worker classique au lieu d'un Worker de module,
par exemple dans le navigateur d'un téléviseur) est reportée : aucun appareil de ce type ni aucun
essai possible ici.

## 3. Utilisation (visiteur)

1. « Choisir un fichier » (ou le déposer sur l'élément, ou « Envoyer « nom » » si la page en
   propose un) : lecture puis préparation, barre de progression et bouton « Annuler ».
2. Panneau « prêt » : nom et taille du fichier, la phrase du téléphone, la vitesse
   (« Standard » ou « Rapide », en mots simples), « Plus rapide en plein écran. » si la zone est
   réduite, la ligne d'avertissement, « Démarrer » et, plus discret, « Démarrer en plein écran »,
   actifs après une seconde.
3. Le cadre est amené dans la fenêtre ; mesure de la cadence de l'écran (environ 1 s, écran
   noir), puis émission dans le cadre (ou en plein écran). La barre du haut (hors de la zone du signal) montre « Arrêter », « Plein écran »
   (ou « Quitter le plein écran ») et l'avancement.
4. Sur le téléphone : VORQALUX, « Recevoir », viser la zone.
5. Passage au plein écran et retour pendant l'émission, sans arrêt (§ 2, « Comme un lecteur
   vidéo »).
6. Arrêt immédiat par : « Arrêter », un clic ou un appui sur la zone, Échap, une sortie du plein
   écran qui ne vient pas du bouton, le masquage de l'onglet, la fermeture de la page, le retrait
   de l'élément. L'écran redevient noir dans le gestionnaire de l'événement, avant toute autre
   action. Le panneau d'arrêt dit la cause ; « Recommencer l'envoi » est actif après 1,5 s.
   Après un arrêt, « Recommencer l'envoi » émet le même fichier sous le même manifeste (même
   identifiant, même étiquette), avec le compteur qui suit le dernier état montré : le manifeste ne
   dépend que de la taille, du SHA-256, de la racine de Merkle et du nom, sans aléa ni date ; la
   vitesse peut changer d'un départ à l'autre, pas le manifeste. Un récepteur qui garde encore la
   session de ce fichier peut donc la poursuivre. LU dans le code (`_stop`, `_start` et
   `_requestStart` de `vorqalux-sender.js` ; `Engine::start` de `crates/web-tx/src/moteur.rs`,
   nouvelle session sur les mêmes octets et le même nom). TEST (`crates/web-tx/tests/natif.rs`) :
   compteur continué après un arrêt, et états émis après une reprise identiques, octet pour octet,
   à ceux d'une émission Android neuve du même fichier (reprise après un changement de taille) ;
   page sans tête : reprise par le bouton (§ 6). MESURE du 2026-12-20, une fois : pendant la
   réception d'un fichier de 16 Mio par l'application Android (build de débogage, Galaxy S24+),
   arrêt de 12,7 s puis « Recommencer l'envoi » ; le téléphone a poursuivi la même session sans
   aucun geste et reconstruit le fichier, SHA-256 identique. L'arrêt fait sortir du plein écran :
   la reprise se fait dans la page (le bouton « Plein écran » de la barre y ramène ensuite sans
   arrêt). L'événement `vorqalux-start` de cette reprise porte `restart: false` : ce champ ne vaut
   que pour les reprises automatiques d'un même départ (§ 2, Événements) ; depuis 0.4.0,
   `counterContinued: true`, `run` et `manifestId` disent qu'il s'agit du même fichier, compteur
   continué (essai sans tête, § 6). NOT RUN : un arrêt plus long ; la durée pendant laquelle un
   récepteur garde une session sans signal n'est pas relevée ici. Vitesse `webcam` (session à un
   type) : la nouvelle session repart des MÊMES symboles que le départ précédent (TEST
   `reprise_a_un_type_reemet_le_debut_du_tour` de `crates/web-tx/tests/natif.rs`) ; un récepteur
   qui poursuit la session n'y gagne de nouveaux symboles qu'au-delà de ce qu'il avait déjà reçu,
   et `laps` surestime alors le neuf. Même effet après un changement de taille ou un passage au
   plein écran dans cette vitesse ; « Standard » et « Rapide » : symboles neufs après une reprise,
   avec la limite du rebouclage (§ 2, « Tours du carrousel »). Après une erreur (état `error`) ou le retrait de
   l'élément, « Recommencer l'envoi » n'est pas proposé et le fichier est à choisir de nouveau :
   préparé de nouveau sous le même nom, il garde le même manifeste, mais le compteur est tiré de
   nouveau.
7. Interruptions sans arrêt (état `suspended`, écran noir, reprise automatique) : changement de
   taille de la zone, dont le passage au plein écran et retour (reprise 400 ms après la fin du
   geste, cadence remesurée), changement de cadence de l'écran de plus de 5 % (fenêtre passée sur
   un autre écran : nouvelle mesure), mise à l'échelle par le navigateur (zoom à deux doigts,
   transformation CSS d'un ancêtre : reprise quand les pixels redeviennent exacts ; le zoom de la
   page, lui, change la zone en pixels physiques et garde des pixels exacts), zone trop petite,
   zone en partie hors de la fenêtre (défilement : reprise quand elle est de nouveau entière).

## 4. Ce qui est émis

- **Format** : exactement celui de l'émetteur Android (FF1, session à types mêlés, révision
  FF1-H), sans aucun changement ; marqué EXPÉRIMENTAL comme lui (ADR 0014 § 1). L'en-tête commun
  à l'écran (IND-I3-00, DEC-27) n'existe pas encore et ne bloque pas ce paquet (décision du pilote
  du 2026-12-16).
- **Réglages** : ceux du parcours simple « Envoyer » d'Android (`crates/ffi-tx/src/settings.rs`) :
  codes décidés 0 à 3, module demandé 20, ε = 0,10, ρ = 0, carrousel continu, compteur initial
  tiré au hasard (`crypto.getRandomValues`) ; programme selon la vitesse (ci-dessous). Le test
  natif `reglages_egaux_a_ceux_d_android` vérifie l'égalité champ par champ avec Android, pour
  les deux programmes.
- **Vitesses** (choix du visiteur avant le départ, défaut `standard` ou attribut `speed` ;
  « Standard » s'appelait « Sûr » avant la relecture du 2026-12-16, nom qui pouvait se lire
  « sans danger » à côté de l'avertissement) :

  | Vitesse | Programme | D'où il vient | Ce qui est établi |
  |---|---|---|---|
  | « Standard » (`standard`) | `c2:3x4,c2:2x3,c4:3x4,c6:0x5` | défaut du téléphone émetteur (décision du 2026-12-13) ; G-C des séances avec c6:0 à la place de c8:0 | G-C reçu EN TEMPS RÉEL sur le S24+ à 534 à 797 Kio/s (MESURE, séance H, plein écran 3200 × 2000, débit sur Q, `research/reports/H_seance.md` § 5.1) ; ce programme depuis un navigateur : 214 à 237 Kio/s de bout en bout, dans une fenêtre (MESURE, `research/reports/WEB_premiers_essais.md`) ; c6:0 lu par une webcam de portable de près (séance du 2026-12-13) |
  | « Rapide » (`fast`) | `c2:3x10,c2:0x6` | G-A « prudent » des séances (ADR 0012, ADR 0013 § 4) : cellules de 2 px seulement | fichier de 12 Mio reconstruit HORS LIGNE à 1 401,7 Kio/s, prise en 3840 × 2160 de près (MESURE, séance G, `research/reports/G_seance.md` § 3.2) ; en 1920 × 1080, c2:3 perdu à 87 % ; émis par un navigateur et reçu en temps réel par le Galaxy S24+, 4 Mio en plein écran, SHA-256 identique : le 2026-12-20 avec la 0.3.0 (MESURE, `research/reports/SEANCE_android_2026-12-20.md`) et le 2026-12-22 avec la 0.4.0 (MESURE, une fois) |
  | « Webcam » (`webcam`, depuis 0.4.0, seulement si la page pose `speed="webcam"`) | `c6:0x16` (un seul type : session FF1 à un type, comme l'émission Android de ce programme) | étape 5 de la séance du 2026-12-13 (`research/reports/SEANCE_webcam_2026-12-13.md`) : l'APPLICATION ANDROID émettait ce programme, la webcam intégrée d'un portable recevait (application Windows) | ce programme émis par un navigateur et reçu par une webcam : jamais essayé, NOT RUN ; aucun débit n'est annoncé pour cette vitesse. Ce qui est essayé : trames du module identiques à celles de l'émission Android du même programme (TEST, § 6) ; trames relues par la session de « Recevoir » d'Android (SIMULATION, § 6). Zone : voir ci-dessous. Reprise : voir § 3, point 6 |

  Plans CALCULÉS par la règle du module (`vq_web_fit`, cadence 60 Hz, 20 états par seconde ;
  zone = surface du canvas sous la barre de 32 px CSS, moins 8 pixels physiques de chaque côté ;
  symboles par seconde = Σ symboles de données par état × états par seconde de chaque type ;
  débit NET D5). Jamais affichés au visiteur : l'interface ne promet aucun débit tant que rien
  n'est mesuré dans le navigateur.

  | Écran, cadre | Zone (px physiques) | Vitesse | Module (demandé 20) | Programme | Symboles/s | NET Kio/s |
  |---|---|---|---|---|---|---|
  | dalle 3200 × 2000 à 200 %, plein écran | 3184 × 1920 | Standard | 20 | `c2:3x4,c2:2x3,c4:3x4,c6:0x5` | 3 261 | 739,7 |
  | dalle 3200 × 2000 à 200 %, plein écran | 3184 × 1920 | Rapide | 20 | `c2:3x10,c2:0x6` | 5 418 | 1 228,8 |
  | cadre 1280 × 720 physiques dans la page | 1264 × 704 | Standard | 7 (réduit) | `c2:3x4,c2:2x3,c4:3x9` | 505 | 114,5 |
  | cadre 1280 × 720 physiques dans la page | 1264 × 704 | Rapide | 7 (réduit) | `c2:3x10,c2:0x6` | 760 | 172,4 |
  | écran 1920 × 1080 à 100 %, plein écran | 1904 × 1032 | Standard | 20 | `c2:3x4,c2:2x3,c4:3x4,c6:0x5` | 674 | 152,8 |
  | écran 1920 × 1080 à 100 %, plein écran | 1904 × 1032 | Rapide | 20 | `c2:3x10,c2:0x6` | 1 150 | 260,8 |

  La vitesse « Webcam » n'a pas de ligne dans ce tableau : rien n'est mesuré pour elle, et aucun
  débit n'en est annoncé.

  **Vitesse « Webcam » et taille de la zone.** Dans une petite zone, la règle partagée
  `fit_surface` remplacerait c6:0 par un type à cellules de 2 px (c2:0, c2:1), que la webcam de la
  séance du 2026-12-13 ne lisait pas (elle ne lisait que c8:0 et c6:0). Le module REFUSE alors
  la vitesse « Webcam » (code −5) : `vorqalux-plan` porte `ok: false` et `webcam: true` et le
  panneau dit le message `webcamZone` (« Zone trop petite pour la vitesse Webcam. Passez en plein
  écran sur un plus grand écran, ou choisissez une autre vitesse. »). Dans le panneau « prêt »,
  « Démarrer » reste INACTIF tant que le plan de la zone du cadre est refusé (ou pas encore
  connu), et « Démarrer en plein écran » tant que le plan de la zone du plein écran (taille de
  l'écran, en pixels physiques, moins la barre et la marge) l'est : un clic ne lance alors ni
  mesure de cadence ni événement. Voies qui mènent encore à un refus après l'écran noir de la
  mesure de cadence (environ 0,5 s, aucun état) : la zone qui rétrécit entre l'affichage du
  panneau et le clic, avant le nouveau plan (400 ms après la fin du changement de taille) ; un
  plein écran plus petit que l'écran annoncé, dont une fenêtre passée sur un écran plus petit
  sans changer de taille (plan du plein écran périmé, DÉDUIT : il n'est recalculé qu'au
  changement de taille, de vitesse, de `no-fullscreen` ou de fichier ; vers un écran plus grand,
  le bouton reste inactif jusque-là, ligne `IND-I3-09`) ; « Recommencer l'envoi » (panneau d'arrêt, où aucun
  plan n'est calculé) dans une zone devenue trop petite. Le refus y donne `vorqalux-error`
  (`where: "webcam-zone"`) et le retour au panneau « prêt », fichier gardé, SANS `vorqalux-stop`
  (aucun état montré). Une reprise automatique (changement de taille, passage au plein écran et
  retour) d'une émission en cours dans une telle zone l'arrête : `vorqalux-error` et
  `vorqalux-stop` (raison `webcam-zone`). Quand c6:0 tient à un module réduit, l'émission démarre
  et le dit (`reduced`, `module`) ; le panneau et la barre disent alors « Pour une webcam, passez
  en plein écran. » (clé `webcamFs`, à la place de « Plus rapide en plein écran. ») : un module
  sous 20 n'a jamais été filmé par une webcam, et seule une réception par webcam, jamais
  essayée, dirait ce qui est lisible.
  « Standard » et « Rapide » ne changent pas. Plans relevés par le module (TEST
  `plans_webcam_par_zone`, valeurs figées), plein écran de l'élément (zone = écran moins 16 px de
  large, moins la barre de 32 px CSS et 16 px de haut, pixels physiques) :

  | Écran (échelle) | Zone | Vitesse « Webcam » |
  |---|---|---|
  | 1280 × 720 (100 %) | 1264 × 672 | refusée |
  | 1280 × 800 (100 %) | 1264 × 752 | c6:0, module 7 |
  | 1366 × 768 (100 %) | 1350 × 720 | c6:0, module 7 |
  | 1440 × 900, 1536 × 864, 1600 × 900 (100 %) | 1424 × 852, 1520 × 816, 1584 × 852 | c6:0, module 8 |
  | 1680 × 1050 (100 %) | 1664 × 1002 | c6:0, module 10 |
  | 1920 × 1080 (100 %, 125 %, 150 %), 1920 × 1200, 2560 × 1440, 2560 × 1600, 3200 × 2000, 3840 × 2160 | de 1904 × 1016 à 3824 × 2096 | c6:0, module 20 |

  Zones 16:9 (largeurs paires de 518 à 3 840, hauteur = largeur × 9 / 16) : la plus large zone
  refusée est 1 270 × 714, toutes les zones plus larges sont acceptées ; la plus large sous le
  module 20 est 1 678 × 943, toutes les zones plus larges ont c6:0 au module 20. En dessous, la
  règle n'est pas monotone (1264 × 704 est refusée, 1264 × 752 donne c6:0 au module 7). Dans un cadre de page, la zone est le cadre
  moins la barre et la marge : un cadre 1280 × 720 physiques (zone 1264 × 704) est refusé.

  Dans une petite zone, la règle `fit_surface` réduit le module et, en « Standard », retire c6:0 et
  donne 9 états sur 16 à c4:3 (cellules de 4 px, « gros motifs ») ; « Rapide » y garde ses deux
  types à cellules de 2 px. Un module sous 20 n'a jamais été filmé (relu seulement en
  simulation) : d'où « Plus rapide en plein écran. » quand la zone est réduite.
- **Durée d'un état** : 50 ms en TEMPS. La cadence est MESURÉE sur 60 intervalles de
  `requestAnimationFrame` (même règle que `TxCadence.measure`), la tenue en rafraîchissements
  en découle (`hold_for` d'Android : 3 à 60 Hz, 4 à 75 Hz, 6 à 120 Hz, 8 à 144 Hz) ; l'état
  suivant est montré au premier rappel où la durée est atteinte à une demi-période près. Un état
  n'est jamais sauté : s'il n'est pas prêt, l'état affiché est prolongé (compté).
- **Pixels** : la trame est écrite en RGBA `(l, l, l, 255)` (comme le `Bitmap` Android) par
  `putImageData` à un décalage entier, dans un canvas opaque sRGB dont le tampon a exactement la
  taille physique de l'élément (`devicePixelContentBoxSize`) ; `image-rendering: pixelated` ;
  fond noir autour.
- **Changement de taille** (fenêtre, zoom, rotation, passage au plein écran et retour) : l'image FF1 est
  effacée tout de suite (le tampon du canvas est redimensionné dans le rappel de
  `ResizeObserver`, avant l'affichage : jamais de trame étirée), puis, après 400 ms sans
  changement et une nouvelle mesure de la cadence, l'émission reprend dans la nouvelle zone :
  nouvelle session sur les mêmes octets (même manifeste, même étiquette), compteur qui suit le
  dernier état MONTRÉ (les états préparés d'avance et jamais montrés sont écartés sans trou de
  compteur), comme la fenêtre redimensionnable de l'émetteur Windows. Que le récepteur poursuive
  le même fichier n'est montré qu'en SIMULATION (image directe, § 6, essais (c) et (d)) ; à
  l'écran, NOT RUN.
- **Garde de durée** : un état n'est jamais remplacé avant 45 ms (90 % de 50 ms), même si la
  cadence mesurée est fausse ; la cadence est surveillée en continu et remesurée si elle change.
- **Calcul** : préparation et rendu dans un Worker (module `.wasm` mono-fil) ; au plus 4 états
  prêts d'avance ; le fil principal ne fait que dessiner. Une erreur fatale du module (piège)
  jette le Worker, qui est recréé à la préparation suivante (le fichier est à choisir de nouveau).

## 5. Limites connues

- Format expérimental, pas d'en-tête commun ; aucun contrôle de réception (sans canal retour,
  l'émetteur ne sait jamais si le fichier est arrivé).
- Sans Worker (script d'une autre origine, Worker de module refusé), aucune émission (choix de
  sécurité : sur le fil principal, le rendu retarderait l'arrêt).
- « Rapide » : plus de calcul par état. Rendu RGBA par état sous Node sur ce poste (machine
  partagée avec d'autres lots) : 8,1 ms de médiane en 1904 × 1064, 29,5 ms (95ᵉ centile 45 ms)
  en 3184 × 1896, pour 50 ms par état : marge faible en plein écran sur un ordinateur modeste,
  risque d'états prolongés (compteur de la barre) ; jamais mesuré dans un navigateur. Lecture :
  téléphone récent filmant en 3840 × 2160 (« Recevoir » d'Android le fait), de près ; une webcam
  ou une caméra 1080p ne lit pas c2:3.
- Grandes trames : à 3824 × 2144 (4K), 25 ms de rendu médian par état sous Node sur ce poste, et
  33 Mio copiés par `putImageData` à chaque état : risque d'états prolongés (compteur de la
  barre) ; NOT RUN dans un navigateur.
- Cadence : `requestAnimationFrame` suit l'écran, mais certains navigateurs le brident
  (économie d'énergie, Safari à 60 Hz sur écran 120 Hz selon une source tierce) ; la cadence est
  surveillée par fenêtres de 120 rafraîchissements : un changement de plus de 5 % interrompt et
  remesure (jusqu'à 2 s à l'ancienne tenue, garde de 45 ms).
- Couleurs : canvas sRGB, mais la gestion des couleurs du système (écran large gamme, HDR,
  filtre de lumière bleue, mode nuit) peut changer les niveaux de gris affichés : NON VÉRIFIÉ.
- Préparation : le fichier est lu en entier en mémoire (32 Mio au plus). « Annuler » rend la main
  tout de suite mais GARDE le Worker (depuis le troisième tour du lot 0.4.0) : la préparation en
  cours y finit (moins d'une seconde mesurée pour 32 Mio sous Node sur le poste de développement),
  sa réponse est ignorée, puis le fichier est libéré. Avant, « Annuler » jetait le Worker, et le
  suivant rechargeait le script par le réseau : servi en `no-cache` (comme sur le site), il doit
  être revalidé, ce qui échoue hors ligne (essai du 2026-12-21 sur un Worker de module : refait
  hors ligne, il échoue sous `no-cache` ou sans en-tête de cache, réussit sous `max-age`), et la
  page « hors ligne après chargement » ne pouvait plus rien préparer. Restent hors ligne : une
  erreur fatale du module (Worker recréé) et un élément retiré puis réinséré plus de 10 s après
  (Worker libéré) ; le message dit alors « Worker bloqué ou script d'un autre site », à tort
  (ligne `IND-I3-09` de `docs/backlog.csv`).
- Remarques de la relecture du 2026-12-16 laissées en l'état : R1 (preuve des trames : une
  cadence, un fichier de 2 chunks, 16 états par zone ; la façade sans features n'est éprouvée
  que par le `.wasm`) ; R2 (coût des grandes trames : pistes `OffscreenCanvas` ou texture de
  luminance WebGL, non faites) ; R8 (l'importation `progress` ne doit rappeler aucun export :
  écrit dans `exports.rs`) ; R9 (l'hôte écrit dans un tampon que Rust tient pour immuable : écrit
  dans `exports.rs`, à remplacer par un `Vec` converti à la préparation si besoin) ; R11
  (`vorqalux-sender-notice.txt` par un script dédié, pas par `tools/third_party_notices.py`, qui ne couvre pas
  une crate hors workspace ; `check_deps.py` ne couvre pas non plus `crates/web-tx`) ; R12 (un
  futur dépendant de la façade sans ses features par défaut perdrait `p0::FramePipeline` et
  `runtime::offscreen` sans avertissement) ; R14 (`tools/ci.sh` et `tools/build-web.sh` copient
  le même `crates/web-tx/Cargo.lock` : ne pas les lancer en même temps).

## 6. Vérifications (2026-12-16 ; ajouts de la version 0.4.0 le 2026-12-20)

**Version 0.4.0, 2026-12-20** (TEST logiciel, poste de développement Windows, Chrome 159 sans
tête ; résultats relevés ce jour-là, après la relecture adverse du lot) :

- trames : `crates/web-tx/attendu.txt` garde ses 196 lignes utiles d'avant sans retouche et en
  reçoit 109 nouvelles pour la vitesse « webcam » (programme `c6:0x16`) : cinq zones où c6:0 tient
  (1904 × 1064, 3184 × 1896 et 1704 × 960 au module 20, 1264 × 752 au module 7, portrait
  1064 × 1904 au module 10) de 16 états et un changement de taille 3184 × 1896 vers 1904 × 1064 de
  2 × 10 états, relevés sur l'émission NATIVE d'Android au même programme (`vq_ffi_tx::TxEngine`) ;
  le moteur compilé en natif (`tests/natif.rs`) et le module `.wasm` (`node tools/web_tx.mjs
  controle`) rendent les 280 trames, octet pour octet ; `reglages_egaux_a_ceux_d_android` couvre la
  vitesse « webcam » (session à un type des deux côtés) ;
- refus de la vitesse « webcam » (`plans_webcam_par_zone`, valeurs figées, tableau du § 4) :
  plein écran de 17 écrans courants, zones 1264 × 704, 704 × 1264 et 518 × 291 refusées (code
  −5), balayage des zones 16:9 ; le moteur refuse aussi une reprise dans une telle zone et ne
  produit plus aucun état ; « Standard » et « Rapide » acceptent les mêmes zones ; dans le
  `.wasm` : plan, démarrage et reprise refusés en 1264 × 704, aucun état ensuite ;
- tours du carrousel, zone 1904 × 1064, fichier de 300 000 octets, en natif et dans le `.wasm` :
  tours achevés aux états 61, 124 et 188 en « Standard » (`lap_states` CALCULÉ : 62,6), 37, 73
  et 109 en « Rapide » (36,2), 1 132, 2 264 et 3 396 en « Webcam » (1 131,0) ; en natif, le
  compte du moteur est égal, état par état, au compte recalculé d'après les seuls groupes de
  symboles émis (chaque chunk à son quota) ; remis à 0 par une reprise ;
- reprise d'une session à un type (`reprise_a_un_type_reemet_le_debut_du_tour`) : après une
  reprise au compteur continué, 8 blocs sur 8 sont des blocs déjà émis en « Webcam », 0 sur 48 en
  « Standard » et 0 sur 104 en « Rapide » (40 états avant la reprise) ;
- lecture par la session de « Recevoir » (SIMULATION en image directe, `tests/reception.rs`) :
  « Webcam », canvas 1920 × 1080 (c6:0, module 20), fichier d'un chunk entier
  (262 144 octets) reconstruit dans le premier tour, SHA-256 identique ; petit fichier (20 000
  octets) reconstruit avant la fin du tour par le récepteur des sources (ADR 0022, publié depuis dans
  l'application Windows 0.3.2) ;
- textes de l'hôte (`checkHostTexts`, sous Node) : 40 clés remplaçables au second tour (42 depuis
  le troisième, avec `webcamFs` et `warningHidden` ; `web_tx.mjs` contrôle que la liste du § 2
  est celle du code), `warn` refusée ; textes
  du composant dans les bornes ; 8 textes au-delà de leur borne et 8 caractères de contrôle ou de
  sens d'écriture refusés ; séparateur décimal `$'` posé tel quel ;
- page sans tête (`node tools/web_page.mjs`, 48 contrôles), en plus des contrôles d'avant : textes
  allemands d'essai donnés par `setTexts` et 9 refus sans effet ; HTML actif
  (`<img src=x onerror=…>`) dans chaque texte de l'hôte, rendu littéral dans l'accueil, le panneau
  « prêt » et le panneau d'arrêt, aucun élément créé ; sans `speed="webcam"`, deux choix
  seulement ; `speed="webcam"` : troisième choix, « Webcam » choisi d'un clic approuvé ; fenêtre
  1280 × 720 (zone 1264 × 672 quand l'élément couvre la fenêtre) : plan refusé, départ refusé
  avant tout état (aucun `vorqalux-start`, `vorqalux-error` `webcam-zone`, retour au panneau
  « prêt ») ; fenêtre 1600 × 1000 : départ en c6:0 (module 9, ou 8 avec l'élément dans le flux
  d'une page du site), un `vorqalux-lap` (566 états) ; « Erneut senden » :
  `restart: false`, `counterContinued: true`, même `manifestId`, tour suivant cumulé ; fenêtre
  réduite à 1280 × 720 pendant l'émission : reprise refusée (`vorqalux-stop` `webcam-zone`) ;
  nouveau fichier : `laps` remis à 0 ; « Rapide », passage au plein écran au milieu d'un tour du
  premier départ : `restart: true`, `counterContinued: true`, `laps` gardé, tour suivant de 84
  états pour `lapStates` 82,9 ; « Annuler » : `laps` remis à 0 ; textes de l'hôte les plus longs
  acceptés dans des fenêtres 360 × 300, 360 × 640 et 1280 × 900 : à chaque position de défilement,
  un bouton de départ est visible et la ligne d'avertissement l'est entièrement (panneau « prêt »
  et panneau d'arrêt) ; fenêtre de 110 px de haut : clic approuvé sur « Recommencer » refusé ;
  chaque départ précédé de la ligne d'avertissement à l'écran (8 sur 8) ; aucune violation de la
  politique de sécurité, aucune erreur de console. Même page avec `--page-site`, et pages
  d'exemple de l'archive (`--exemples`) : tout passe ;
- mutations : chacune des mutations du composant et du moteur relevées par la relecture (tours lus
  avant la production de l'état, choix « Webcam » toujours proposé, compte du tour non remis à 0
  à une reprise, texte `phone` non échappé, `counterContinued` faux aux reprises du premier
  départ, `laps` non remis à 0 par un nouveau fichier), et trois de plus (contrôle de visibilité
  de l'avertissement retiré, bloc de départ non collé au bas, refus webcam traité comme une zone
  trop petite), fait tomber au moins un de ces essais ;
- archive `vorqalux-sender-0.4.0.zip` construite deux fois depuis le même chemin du dépôt : même
  SHA-256 ; depuis un autre chemin, une autre empreinte (§ 1).

**Troisième tour, 2026-12-21** (après la seconde passe de relecture ; mêmes conditions) : page
sans tête, 51 contrôles, et 51 avec `--page-site`, dont :

- fenêtre et écran 1280 × 720 en vitesse « Webcam » : « Démarrer » et « Démarrer en plein
  écran » inactifs, message `webcamZone` ; un clic approuvé ne change pas d'état et n'émet aucun
  événement ;
- fenêtre rétrécie entre l'affichage et le clic : mesure de cadence puis refus, un
  `vorqalux-error` `webcam-zone`, aucun `vorqalux-stop`, aucun `vorqalux-start` ;
- barre en « Webcam » à module réduit : « For a webcam, use full screen. » ;
- toujours hors ligne, préparation après « Annuler » : réussie, aucune requête ;
- textes de l'hôte les plus longs acceptés en 280 × 240 et 320 × 240 (panneau de 208 px) : bloc
  de départ visible et ligne entière à toutes les positions de défilement ; en 280 × 240, panneau
  défilé tout en bas, le premier clic approuvé démarre (aucun refus) ;
- cadre de 110 px : clic refusé, un `vorqalux-error` `warning-hidden` et le message dans le
  panneau.

Chacune de ces corrections retirée (copie mutée du composant) fait tomber au moins un de ces
contrôles. Essais natifs, `web_tx.mjs controle` et pages d'exemple : inchangés et passants.

**Quatrième retouche, 2026-12-21** (composant seulement, module `.wasm` inchangé) : page sans
tête, 54 contrôles, et 54 avec `--page-site`, dont : boutons de départ en forme normale, 44 px de
haut, en 1280 × 900 avec les textes du composant, et en 1280 × 900 et 360 × 640 avec les textes de
l'hôte les plus longs ; forme compacte en 280 × 240 et 320 × 240 ; sans plein écran
(`no-fullscreen`), zone redevenue assez grande sans nouveau rendu du panneau : « Démarrer » de
nouveau actif à l'arrivée du plan. `web_tx.mjs controle` : la liste des clés du § 2 est celle du
code (42). Bascule retirée dans un sens (toujours compacte) ou dans l'autre (jamais compacte), et
réexamen des boutons à l'arrivée du plan retiré : un contrôle tombe dans chaque cas.

`aller-retour` (b), (c) et (d) avec le récepteur `vorqalux-lab` : passé dans `tools/ci.sh
--wasm-seul` sur le résultat de la fusion du lot dans `main` (relevé du pilote, 2026-12-21).

NOT RUN pour la version 0.4.0 : Edge ; politique de sécurité courte (`--csp`) ; construction sous
Linux ; une webcam devant la vitesse « Webcam » ; les textes de l'hôte dans une vue web embarquée
(« Rapide » et « Standard » ont été reçues physiquement le 2026-12-22, voir en tête).

**Version 0.3.0, 2026-12-16** :

TEST logiciel (commandes dans `tools/ci.sh --wasm-seul`, étapes `web_*`) :

- **(a) trames identiques** : `crates/web-tx/tests/natif.rs` relève, par l'émission native du
  téléphone (`vq_ffi_tx::TxEngine`, chemin de l'application Android), les SHA-256 de 180 trames
  RGBA dans `crates/web-tx/attendu.txt` : en « Standard », six zones de 518 × 291 à 3824 × 2144,
  portrait compris, et un changement de taille dont le compteur passe par 2³² − 1 ; en « Rapide »
  (référence native : même émission Android avec le programme G-A), quatre zones de 518 × 291 à
  3184 × 1896 ; le moteur du module compilé en natif rend les mêmes ; `node tools/web_tx.mjs
  controle` vérifie que le module `.wasm` rend exactement ces 180 trames, octet pour octet, et que le moteur du Worker du composant
  (`createEngine`) rend les mêmes 16 premières sous contrôle de crédits ;
- **(b) réception** (SIMULATION en image directe) : `node tools/web_tx.mjs aller-retour` écrit 160 trames du module (zone
  1264 × 704 dans une image caméra 1280 × 720, une image par état) en jeu `vqlab-capture-1` ; le
  récepteur natif existant (`vorqalux-lab fast-decode`, hors ligne puis `--realtime`) reconstruit
  le fichier, SHA-256 identique, aux deux vitesses ;
- **lecture sans réglage par la session de « Recevoir »** (SIMULATION en image directe) :
  `crates/web-tx/tests/reception.rs` fait lire les trames du module, aux deux vitesses, par
  `vorqalux_rx::runtime::fast::FastSession` (la session temps réel de l'application Android) aux
  réglages par défaut, sauf l'accord automatique et la file large du banc : le récepteur lit
  module, cellule et code dans le bandeau de chaque état ; fichier de 600 000 octets reconstruit,
  SHA-256 identique ; images nécessaires (une par état) : 127 en « Standard » et 85 en « Rapide » dans
  un canvas 1280 × 720, 89 et 53 en 1920 × 1080 ;
- **(c) changement de taille** (SIMULATION en image directe) : 24 états en 1904 × 1064 puis 160 en 1264 × 704 (caméra fixe
  2000 × 1160) : même manifeste, compteur continué, fichier reconstruit (SHA-256 identique) à
  l'image 80, soit 56 images après le changement, alors que la seconde taille seule demande
  84 images : des symboles reçus avant le changement servent après lui ;
- protocole du Worker (`createEngine`, sous Node) : préparation étiquetée (numéro rendu), reprise
  au compteur qui suit le dernier état montré (aucun trou), refus de zone distingué d'une erreur
  (code −2), nom de 6 003 octets tronqué à 128 octets avant écriture, troncature UTF-8 sans
  caractère coupé ; module : tampon du nom réservé à la longueur exacte, refusé au-delà de
  1 024 octets (test natif, non-régression de la relecture C3) ;
- présentation : règle d'échéance simulée à 60, 75, 120 et 144 Hz, avec gigue et 3 % de rappels
  manqués (durée médiane égale à la durée visée, aucun état sauté) ; cadence mal mesurée (60 Hz
  supposés, 144 Hz réels) : état le plus court 48,6 ms grâce à la garde (41,7 sans elle) ;
  mesure de cadence ;
- page : `node tools/web_page.mjs DOSSIER [NAVIGATEUR] [--echelle F] [--sans-type-wasm]
  [--page-site] [--csp CHAINE]`, Chrome 159 et Edge 160 sans tête (aucune fenêtre affichée sur le
  poste), chaque réponse servie avec l'en-tête EXACT du site (témoin : un `<style>` en ligne est
  bien refusé), en plus de sa balise meta dans la page comme celles du site, aussi avec le
  résumé court du pilote, le `.wasm` sans le type `application/wasm`, aux échelles 1, 1,5 et 2,
  et dans une page comme celles du site (paquet sous `/demo/`, élément dans le flux, script en
  fin de corps) : aucune violation, aucune erreur de console ; style appliqué ; moteur dans un
  Worker ; tampon du canvas à la taille physique ; textes allégés (ni « experimental » ni
  « confirm ») ; préparation par `prepare()` appelée par la page, réseau coupé ; dépôt d'un
  fichier ; avertissement court (au plus 200 caractères) dans le panneau des deux boutons de
  départ ; clic programmé refusé ; bouton de démarrage inactif 1 s (clic approuvé refusé pendant
  ce délai) ; vitesse : défaut « Standard », attribut `speed="fast"`, choix « Rapide » par un clic
  approuvé, départ au programme G-A ; plan publié (`vorqalux-plan`, `data-reduced`) et phrase
  « Faster in full screen. » si et seulement si la zone est réduite ; départ DANS la page par
  clic approuvé, trame en niveaux de gris à la taille de la zone, marge noire ; « Plein écran »
  puis « Quitter le plein écran » pendant l'émission : aucun arrêt, deux reprises au compteur
  continué ; **double appui** : arrêt par un appui sur la zone puis appuis réflexes (au même
  endroit et sur « Recommencer l'envoi » inactif) : aucun redémarrage, ligne d'avertissement avec
  le bouton de reprise ; reprise par « Recommencer l'envoi » après 1,5 s ; arrêt par Échap ;
  transformation CSS de l'élément : envoi suspendu (« pixels inexacts »), aucun état montré,
  reprise quand elle est retirée, arrêt par le bouton ; second fichier dans la même page : ligne
  d'avertissement présente ; **chaque départ précédé de la ligne d'avertissement à l'écran**
  (moins de 250 ms avant ; témoin posé au chargement de la page, relevé toutes les 20 ms) ; **aucune requête vers le serveur**
  pendant les préparations, les émissions et les arrêts ; retrait puis réinsertion : retour à
  l'état initial ; fichier trop gros refusé ; textes français ;
- **(d) de la page au plein écran** (SIMULATION en image directe, comme un lecteur vidéo) : en
  « Rapide », 30 états dans le cadre de la page (zone 1264 × 704, module 7) puis 160 en plein
  écran d'un écran 1920 × 1080 (zone 1904 × 1032, module 20), caméra fixe 1920 × 1080 : même
  manifeste, compteur continué, fichier reconstruit (SHA-256 identique) à l'image 56, soit 26
  images après le passage, alors que le plein écran seul en demande 37 : le récepteur commencé
  dans la page finit en plein écran ;
- **exemples et archive** : `bash tools/build-web.sh --archive` puis `node tools/web_page.mjs
  DOSSIER_DE_L_ARCHIVE --exemples` : chaque page d'exemple telle quelle (12 lignes), l'archive
  servie sans rien y ajouter, sous la politique du site : composant chargé, moteur dans un Worker,
  cadre en 16:9 ; `choose-a-file` : fichier préparé ; cadre sans réglage à 360 × 640 (344 × 240),
  1366 × 657 (1335 × 657) et 1600 × 870 (1569 × 870) : aucun débordement, haut du panneau et
  bouton de départ atteignables ; départ avec le cadre à −120 px : cadre amené dans la fenêtre,
  émission ; défilement de 200 px : envoi suspendu (« part of the area is off the screen »),
  aucun état montré en 0,5 s ; attribut `speed="fast"` posé par la page pendant la suspension,
  puis cadre de nouveau entier : reprise, vitesse gardée (`standard`) ; arrêt par Échap, ligne
  d'avertissement sur le panneau de reprise ; `send-this-file` : bouton « Send “sample.txt” »,
  clic approuvé, `sample.txt` de l'archive récupéré et préparé sous son nom ; aucune réponse
  404 ; avertissement dans le panneau du bouton de départ ; aucune violation, aucune erreur de
  console. Deux constructions de l'archive : même SHA-256.
  Étapes `web_paquet`, `web_page` et `web_exemples` de `tools/ci.sh` (bloquantes ; sans
  navigateur, échec).

Mesures (durées murales du poste de développement, Node 24, mono-fil ; pas une mesure sur
téléphone ni dans un navigateur) : module 890 856 octets, compilé en 2 à 13 ms ; préparation de
300 000 octets en 14 ms, de 4 Mo en 23 ms, de 32 Mio en 173 ms ; reprise après changement de
taille en 22 ms (300 000 octets) ; rendu RGBA par état, médiane (maximum sur 16) : 2,1 ms
(10,2) en 1264 × 704, 5,0 ms (10,8) en 1904 × 1064, 9,2 ms (18,2) en 2544 × 1424, 24,6 ms (39,0)
en 3824 × 2144 ; avec un fichier de 32 Mio, pointes jusqu'à 46 ms (changement de chunk).

SIMULATION : (b), (c) et (d) copient les pixels de la trame tels quels dans l'image caméra (échelle
1, sans flou, sans bruit, sans perspective) ; aucun canal optique n'est validé.

MESURE physique (essais du pilote, 2026-12-16 vers 11 h 10, paquet construit à `ae936f5` ;
rapport `research/reports/WEB_premiers_essais.md`) : Chrome 159, page
`index.html#fenetre` (nom de la page à ce commit ; `vorqalux-sender.html` depuis ; dans la fenêtre, environ 3174 × 1606 pixels physiques, pas en plein
écran), dalle d'un portable 3200 × 2000 à 120 Hz, échelle Windows 200 %, HDR inactif ; récepteur
Galaxy S24+, application 0.3.1, « Recevoir » aux réglages par défaut, téléphone tenu à la main
à 40 à 60 cm environ (non mesuré). Exécutions uniques :

| Essai | Fichier | Réception | Côté navigateur (barre : « images montrées » = états montrés) |
|---|---|---|---|
| 1 | 600 Kio | fichier reconstruit, SHA-256 identique à celui affiché par la page | 501 états montrés, 0 prolongé, cadence mesurée 120,0 Hz |
| 2 | 8 Mio | fichier reconstruit, SHA-256 identique ; le récepteur note 67 états jamais vus (cause inconnue : cadrage à la main, cadence de capture ou présentation du navigateur) | 1001 états montrés au relevé, 0 prolongé, 120,0 Hz |

Essai 2 : durée de bout en bout de 34,5 à 38,3 s, soit 214 à 237 Kio/s de débit utile de
fichier (ESTIMATION bornée par les horloges du poste et du téléphone, pas une moyenne). Arrêt par
le bouton « Arrêter » immédiat dans les deux essais. Aucune trame n'a été affichée par un
navigateur pendant le développement de ce lot (contrôles sans tête sans émission).

NOT RUN à la date de ces essais (2026-12-16) : plein écran ; passage de la page au plein écran et
retour pendant une réception à l'écran ; redimensionnement à l'écran pendant une réception ;
émission depuis l'interface allégée (départ dans la page, avertissement unique) ; écran à 60 Hz (ou
autre que 120 Hz) ; autre écran, autre téléphone, autre distance, téléphone sur support ;
Firefox, Safari, navigateurs mobiles ; arrêts par Échap, clic sur la zone et changement
d'onglet à l'écran ; essai physique du paquet à `6c263e9` (feuille de style construite, attribut
`fill`, page sans script en ligne : seulement contrôlé sans tête) ; repli sans Worker dans un
navigateur ; gestion des couleurs (écran large gamme) ; grande trame 4K ; cause des 67 états
jamais vus.

## 7. Essai physique (procédure)

Fait le 2026-12-16 dans une configuration (§ 6 : dans la fenêtre, 120 Hz, Chrome 159, paquet à
`ae936f5`, étapes 1 à 6 et arrêt par le bouton). Depuis, la relecture a changé le démarrage et
l'arrêt (double appui, reprise, pixels inexacts, cadence), la vitesse « Rapide » est venue, et
l'interface est celle d'un lecteur vidéo (départ dans la page, bouton « Plein écran »,
avertissement unique) : tout est à refaire sur le paquet le plus récent. Les réceptions du
2026-12-20 et du 2026-12-22 (en tête de ce fichier) ne remplacent pas cette procédure. Page d'essai :
`vorqalux-sender.html#essai` (détails techniques à l'écran : SHA-256, trame, module, programme,
états montrés et prolongés, cadence ; c'est la seule différence avec la page publique).

**Essai des vitesses** (le plus utile, avec le propriétaire) : même écran, même téléphone, même
distance, même fichier, une vitesse puis l'autre, en PLEIN ÉCRAN (« Démarrer en plein écran »),
luminosité au maximum, page `#essai`.

1. Fichier : 8 Mio d'octets aléatoires (comme le second essai du 2026-12-16), SHA-256 relevé
   sur la page.
2. Ordre : « Standard », « Rapide », « Standard », « Rapide » (deux essais par vitesse, alternés).
3. Téléphone : VORQALUX 0.3.1, « Recevoir », réglages par défaut, tenu à la main de 30 à 50 cm,
   la trame entière dans le cadre (si possible sur un support, distance mesurée).
4. Relever pour chaque essai : vitesse ; cadence affichée dans la barre (Hz) ; trame, module
   et programme affichés dans la barre (`#essai`) ; instant du clic « Démarrer en plein écran »
   (horloge du poste) ; instant
   de l'accord sur le téléphone ; instant « fichier complet » (horloge du téléphone, écart des
   deux horloges relevé une fois) ; SHA-256 du fichier reçu (égal ou non) ; « états perdus »
   (jamais vus, abandonnés) dans le bilan du récepteur ; états montrés et prolongés dans la
   barre au moment du « complet » ; trace du récepteur gardée (hors dépôt).
5. Débit utile = taille ÷ (complet − accord) et taille ÷ (complet − démarrage), les deux, comme
   ESTIMATION bornée par l'écart des horloges.
6. Si « Rapide » échoue (rien après 60 s), le noter tel quel, puis essayer plus près.

Puis, dans l'ordre : (1) étape 7, de la page au plein écran pendant une réception ; (2) étape 9,
double appui ; (3) étape 8 en entier ; (4) étape 7 bis, redimensionnement pendant une
réception ; (5) étape 10, zoom ; (6) un écran à 60 Hz ; (7) Firefox, puis Safari et un
navigateur mobile.

Matériel : un PC (Windows, Chrome ou Edge), un téléphone Android avec VORQALUX 0.3.1.

1. Construire dans un dossier d'essai à soi : `bash tools/build-web.sh --archive --sortie
   D:/dev/VORQALUX/.target/web-lot/demo` (jamais dans le dossier du paquet de production,
   construit depuis `main` : `D:/dev/VORQALUX/.target/prod-web/demo`).
2. Servir en local : `python -m http.server 8080 --bind 127.0.0.1 --directory DOSSIER`, puis
   ouvrir `http://127.0.0.1:8080/vorqalux-sender.html#essai` (la page publique est la même sans
   `#essai`). Le serveur de Python sert `.wasm` en `application/wasm`.
3. Réglages de l'écran : luminosité au maximum ; mise à l'échelle de Windows et zoom du
   navigateur quelconques (noter les valeurs ; 100 % pour le premier essai) ; éclairage nocturne
   et HDR désactivés ; fréquence de rafraîchissement d'origine (noter la cadence affichée dans la
   barre).
4. Choisir un fichier de 0,3 à 2 Mo, noter son SHA-256 (affiché avec `#essai`) ; lire
   l'avertissement (premier départ de la page seulement), « Démarrer » (dans la page) ou
   « Démarrer en plein écran ».
5. Téléphone : VORQALUX, « Recevoir », réglages par défaut ; viser l'écran à une distance où
   toute la trame (bord noir compris) tient dans le cadre de visée avec un peu de marge, de
   l'ordre de 40 à 70 cm pour un écran de 24 pouces en plein écran (à ajuster).
6. Observer : progression puis fin sur le téléphone, SHA-256 du fichier reçu égal à celui de la
   page ; durée ; dans la barre du PC, nombre d'états prolongés (attendu proche de 0) et cadence.
7. De la page au plein écran : « Démarrer » dans la page (fenêtre non maximisée), attendre
   l'accord du téléphone et quelques pour-cent, puis « Plein écran » ; la zone devient noire,
   reprend 0,4 s après ; le téléphone, recadré sur l'écran entier, doit finir le MÊME fichier
   (SHA-256 égal). Relever les pourcentages du téléphone avant et après, et refaire en
   revenant à la page (« Quitter le plein écran ») au milieu.
   7 bis. Redimensionnement : pendant la réception dans la page, redimensionner la fenêtre :
   même comportement (environ 8 images perdues au changement, constat du récepteur en image
   directe).
8. Arrêts : vérifier que le bouton, Échap (dans la page et en plein écran), un clic sur la
   zone et le changement d'onglet arrêtent l'émission aussitôt, et que le panneau d'arrêt en dit
   la cause.
9. Double appui : pendant l'émission, toucher la zone (arrêt) puis la retoucher aussitôt, deux
   ou trois fois, comme par réflexe, au même endroit puis en haut à gauche : rien ne doit
   redémarrer ; « Recommencer l'envoi » ne répond qu'après 1,5 s (la ligne d'avertissement est
   dans son panneau).
10. Zoom : pendant l'émission, zoomer la page (Ctrl + molette) : la zone change de taille en
   pixels physiques, l'envoi s'interrompt puis reprend dans une trame recalculée (pixels toujours
   exacts) ; zoom à deux doigts sur le pavé tactile : l'envoi s'interrompt avec le message
   « pixels inexacts » et reprend quand le zoom est annulé.

Points de risque à observer : cadence réelle de `requestAnimationFrame` (écrans à 60 Hz : tenue
de 3 images, aucune marge si une image est manquée ; écrans variables) ; mise à l'échelle par le
navigateur (zoom fractionnaire, Safari) ; gestion des couleurs (écran large gamme) ; grande trame
4K (états prolongés) ; reflets et moiré ; distance (module de 7 pixels dans une petite fenêtre).

## 8. Extraits d'intégration (page « SDK » du site)

Conformes à la politique de sécurité du site : ni script ni style en ligne. La hauteur va dans
la feuille de style du site, les écouteurs dans un module JavaScript du site.

### English

```html
<!-- Serve the four files of the distribution folder as-is under /demo/ (same origin). -->
<vorqalux-sender lang="en"></vorqalux-sender>
<script type="module" src="/demo/vorqalux-sender.js"></script>
<script type="module" src="/js/try.js"></script>
```

```css
/* site stylesheet */
vorqalux-sender { height: 70vh; }
```

```js
// /js/try.js
const sender = document.querySelector("vorqalux-sender");
sender.addEventListener("vorqalux-state", (e) => console.log("state:", e.detail.state));
sender.addEventListener("vorqalux-ready", (e) => console.log("ready:", e.detail.sha256));
// Optional demonstration file, fetched by the page itself (same origin):
const res = await fetch("/demo-files/sample.pdf");
await sender.prepare(await res.blob(), "sample.pdf");
```

The visitor chooses or drops a file; it never leaves the browser. Sending starts in the page,
like a video, after one click; a Full screen button can make it faster without stopping
the transfer. A one-line flashing-screen warning stands next to every start button. Stop at
once with the Stop button, a click on the area or Escape. Receive with the VORQALUX app's
“Recevoir” (Receive) button. No server, no account, no feedback channel.

### Français

```html
<!-- Servir tels quels les quatre fichiers du dossier de distribution sous /demo/ (même origine). -->
<vorqalux-sender lang="fr"></vorqalux-sender>
<script type="module" src="/demo/vorqalux-sender.js"></script>
<script type="module" src="/js/essayer.js"></script>
```

```css
/* feuille de style du site */
vorqalux-sender { height: 70vh; }
```

```js
// /js/essayer.js
const emetteur = document.querySelector("vorqalux-sender");
emetteur.addEventListener("vorqalux-state", (e) => console.log("état :", e.detail.state));
emetteur.addEventListener("vorqalux-ready", (e) => console.log("prêt :", e.detail.sha256));
// Fichier de démonstration facultatif, récupéré par la page elle-même (même origine) :
const res = await fetch("/demo-files/exemple.pdf");
await emetteur.prepare(await res.blob(), "exemple.pdf");
```

Le visiteur choisit ou dépose un fichier, qui ne quitte jamais le navigateur. L'envoi démarre
dans la page, comme une vidéo, d'un clic ; le bouton « Plein écran » peut l'accélérer sans
interrompre le transfert. Une ligne d'avertissement d'écran clignotant accompagne chaque bouton
de départ. Arrêt immédiat par le bouton « Arrêter », un clic sur la zone ou Échap. Réception
avec le bouton « Recevoir » de l'application VORQALUX. Ni serveur, ni compte, ni canal retour.
