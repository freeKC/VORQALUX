# `vorqalux-receiver` : récepteur VORQALUX dans le navigateur (EXPÉRIMENTAL)

Paquet Web de réception (backlog IND-I3-01, IND-I3-03, moitié calcul de QUAL-WEB-01). Une page
ouvre la caméra du téléphone ou une webcam, filme un écran qui émet (émetteur Web
`<vorqalux-sender>`, application Android ou Windows) et décode le fichier en WebAssembly, dans
le navigateur. Rien ne part vers un serveur : ni image de la caméra, ni octet du fichier. Le
fichier n'est écrit qu'après « Recevoir » et n'est enregistré que par « Enregistrer ». Un texte ou un
lien reçu est montré comme tel (§ 3). Le site d'un lien n'est contacté que si le visiteur clique sur
« Ouvrir le lien » ; ce que cette garantie couvre est écrit au § 3.

**Statut** : prototype expérimental, en ligne depuis le 2026-12-28 sur la page Essayer de vorqalux.com
(https://vorqalux.com/fr/essayer/#recevoir, https://vorqalux.com/try/#receive), sur décision du propriétaire ;
ni archive sur GitHub, ni paquet npm publié. Contrôles passés sur le paquet mis en ligne :
`node tools/web_rx.mjs controle` et `corpus`, code 0 ; `node tools/web_rx_page.mjs`, 73 contrôles sans échec.
Reçu de bout en bout dans Chrome sans tête avec une fausse caméra (TEST, § 6). Aligné le 2026-12-23 sur Windows 0.3.2 et Android 0.3.5 (IND-I3-11) : petits
contenus reçus sans attendre un chunk entier (ADR 0022), texte ou lien reçu montré comme tel
(ADR 0019). L'essai physique du 2026-12-17 avait donné un fichier enregistré de
0 octet ; l'enregistrement est corrigé depuis, et le nouvel essai sur un téléphone est NOT RUN (§ 7, QUAL-WEB-03).
Aucune réception complète avec une vraie caméra n'a été contrôlée depuis. Le 2027-01-01, l'opérateur en a annoncé une, d'un
fichier de 1 Mio émis par l'écran d'un téléphone, dans un navigateur sur un PC avec sa webcam : aucun journal, SHA-256 non relevé,
enregistrement du fichier non vérifié. Les deux ajouts du 2026-12-23 n'ont
jamais été essayés sur un appareil. Premier essai avec une vraie webcam le 2026-12-30, sur la version en
ligne : fichier de 2,9 Mio reconnu, accepté, mais 2 % reçus après 40 s, environ 2 Kio/s ; causes et corrections au
§ 9. Second essai le même jour, version corrigée, webcam 1080p d'un PC filmant l'écran d'un téléphone : environ
5 Kio/s, 18 % d'un fichier de 2,1 Mio en une minute et demie, essai arrêté avant la fin.

## 1. Contenu

| Fichier (dépôt) | Rôle |
|---|---|
| `web/receiver/vorqalux-receiver.js` | composant `<vorqalux-receiver>` ; module ES sans dépendance, qui sert aussi de Worker |
| `web/receiver/vorqalux-receiver.html` | page de démonstration (13 lignes, sans script ni style en ligne) |
| `crates/web-rx/` | module WebAssembly de réception (Rust, hors workspace, sans wasm-bindgen) |
| `tools/build-web-rx.sh` | construction du dossier de distribution en une commande ; `--controles` lance tous les contrôles |
| `tools/web_rx_notice.mjs` | fichier de licence et d'avis du dossier de distribution |
| `tools/web_rx.mjs` | contrôles sous Node ; fabrication de la vidéo de fausse caméra (`y4m`) |
| `tools/web_rx_page.mjs` | réception de bout en bout dans un navigateur sans tête, fausse caméra |
| `tools/web_rx_webcam.mjs` | réglages d'une webcam rendus dans tous les cas, image en attente, navigateur trop ancien (sans tête) |
| `research/tools/web_rx_mesure.mjs` | mesure du coût du décodage (rapport `research/reports/WEB_reception_cout_wasm.md`) |

Construction : `bash tools/build-web-rx.sh [--sortie DOSSIER]` (Git Bash, racine du dépôt ;
répertoire de construction `$WEB_RX_TARGET`, sinon `${CARGO_TARGET_DIR}-web-rx` ; dossier par
défaut `<répertoire>/demo`). Les chemins du poste sont réécrits dans le module
(`--remap-path-prefix` pour la racine du dépôt, `CARGO_HOME` et `RUSTUP_HOME`) et la construction
échoue si le `.wasm` contient encore `D:\`, `C:\`, `D:/`, `C:/`, `/Users/`, `/home/` ou
`.toolchain`. Quatre fichiers, en ASCII minuscule, préfixés `vorqalux-receiver`, aucun du même nom
que ceux du paquet de l'émetteur (`vorqalux-sender.*`) : le site les fusionne sous `/demo/`
(`build.py --demo <émetteur> --demo <récepteur>`).

| Fichier | Taille (2026-12-28) |
|---|---|
| `vorqalux-receiver.js` | environ 132 Kio |
| `vorqalux-receiver.wasm` | environ 1 497 Kio (2026-12-30, instructions SIMD) |
| `vorqalux-receiver.html` | 348 octets |
| `vorqalux-receiver-notice.txt` | licence du projet (Apache-2.0) et avis des 19 composants tiers liés au module |

## 2. Contrat avec le site

Le site sert le dossier de distribution **tel quel** sous `/demo/`, à côté de l'émetteur, et
écrit dans sa page :

```html
<script type="module" src="/demo/vorqalux-receiver.js"></script>
<vorqalux-receiver lang="fr"></vorqalux-receiver>
```

Exigences d'hébergement :

- les fichiers dans le même dossier : le composant charge `vorqalux-receiver.wasm` à côté de lui
  et se relance lui-même comme Worker (`new Worker(import.meta.url, { type: "module" })`) ; le
  script doit venir de la **même origine** que la page. Sans Worker, le composant refuse de
  recevoir (erreur `init`) : aucun repli sur le fil principal, comme `<vorqalux-sender>` ;
- type MIME `application/wasm` conseillé (compilation en flux ; sans lui, compilation après
  téléchargement complet) ; aucun en-tête COOP ni COEP (un seul fil de calcul) ;
- **contexte sûr obligatoire** : HTTPS, ou `http://localhost` (la caméra n'existe pas ailleurs) ;
- l'élément prend la largeur offerte et la hauteur de son contenu, la page seule défile ; une hauteur plus petite fixée par
  la page est sans effet. À partir de 760 px de large, les actions sont à côté de l'aperçu ; en dessous, juste dessous (aussi dans un
  navigateur sans requêtes de conteneur : Chrome avant 105, Firefox avant 110). L'attribut `fill` lui fait couvrir la
  fenêtre (page de démonstration).

**Le `.js` et le `.wasm` vont ensemble.** Le composant exige la version exacte de l'interface du
module (`vq_rx_abi`) : 3 depuis le 2026-12-28 (fonctions `vq_rx_fingerprint` et `vq_rx_finish`
ajoutées pour les contrôles, que le composant n'appelle pas ; sans elles, l'état JSON est inchangé),
2 depuis le 2026-12-23 (`vq_rx_classify_delivered` ajoutée), 1 avant. Un `.wasm` d'avant, resté en
cache par exemple, donne `vorqalux-error` avec
`where: "init"` et « interface 2, 3 attendue » : remplacer les deux fichiers ensemble. Le visiteur lit
« Cette page n'est plus à jour : rechargez-la. » avec le bouton « Recharger la page » (la page entière,
sur son clic ; « Réessayer » n'y pourrait rien). Le composant redemande toujours au serveur si le `.wasm`
a changé (`cache: "no-cache"`) et, sur ce clic, redemande aussi le `.js` avant de recharger : sans cela, un
hôte qui laisse le `.js` en cache ferait tourner la page en rond. Le mieux reste de servir les deux avec
`Cache-Control: no-cache`. Pour une page qui
intègre l'élément, rien d'autre à changer : mêmes attributs, propriétés, méthodes, états et événements
(`vorqalux-file` compris, avec le même `blob`) ; seul l'écran de fin d'un texte ou d'un lien
diffère.

**Politique de sécurité du contenu** : le composant fonctionne sous celle du site, SANS AJOUT,
contrôlé sans tête sous ses deux formes (§ 6), la chaîne exacte transmise par le lot site :

```
Content-Security-Policy: default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; worker-src 'self' blob:; media-src 'self' blob:; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

et son résumé court (`default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src
'self'; img-src 'self' data: blob:; frame-ancestors 'none'`).

Pourquoi rien n'est à ajouter : le Worker relève de `worker-src` (ou, à défaut, `script-src
'self'`) ; le `.wasm` est chargé par `connect-src 'self'` (ou, à défaut, `default-src 'self'`) ;
l'aperçu (`<video>` sur un `MediaStream`) n'est pas un chargement d'URL ; l'enregistrement par
lien `blob:` est un téléchargement. `'wasm-unsafe-eval'` est indispensable (compilation du
module). Ni `eval`, ni script ou style en ligne : le style est une feuille construite
(`adoptedStyleSheets`), les positions du cadre de visée passent par le CSSOM. La page de
démonstration déclare `<link rel="icon" href="data:,">`, admis par `img-src … data:` (sans
lui, Chrome demande `/favicon.ico`).

**Permissions-Policy** : la page de réception doit autoriser la caméra pour elle-même :

```
Permissions-Policy: camera=(self)
```

Si le site garde `camera=()` sur cette page, le composant ne demande rien et affiche « Cette
page n'a pas le droit d'utiliser la caméra (réglage du site) » (contrôlé, § 6). Le plus simple :
`camera=(self)` sur la seule page de réception, `camera=()` ailleurs.

**Intégrateurs, cadres** : la page qui porte le composant doit interdire qu'on l'encadre ailleurs
(`frame-ancestors 'none'`, ou la liste de ses propres origines) : sinon une page tierce peut la
recouvrir et faire cliquer « Ouvrir la caméra », « Recevoir » ou « Enregistrer » à l'insu du
visiteur. Si elle doit être encadrée par une page de confiance, celle-ci délègue la caméra
(`<iframe allow="camera" …>`) ; `showSaveFilePicker` y est souvent refusé : le composant passe
alors au téléchargement (§ 3), et `save="download"` l'impose d'emblée. Pour un texte ou un lien
reçu, un cadre doit aussi déléguer le presse-papiers (`allow="clipboard-write"`), sinon la copie échoue
et le composant le dit ; un cadre `sandbox` sans `allow-popups` empêche d'ouvrir un lien, ce que la
page ne peut pas voir (l'adresse reste affichée et copiable).

### Attributs

| Attribut | Valeurs | Effet |
|---|---|---|
| `lang` | `fr`, `en` | langue des textes ; à défaut, `lang` du document, puis langue du navigateur ; tout ce qui ne commence pas par `fr` donne l'anglais ; le composant pose `lang` sur son propre contenu |
| `max-size` | octets | taille maximale de fichier acceptée, ramenée à celle du module (32 Mio) ; un fichier plus gros est annoncé (nom, taille) sans être proposé |
| `resolution` | `max` (défaut), `2160`, `1080`, `720` | résolution IDÉALE demandée à la caméra (3840 × 2160 pour `max`) ; le navigateur rend ce qu'il peut |
| `frame-path` | `auto` (défaut), `processor`, `callback`, `canvas`, `animation` | chemin de lecture des images (§ 4), forcé pour les essais ; un chemin absent du navigateur retombe sur le suivant |
| `camera-settings` | `auto` (défaut), `lock`, `none` | réglages de la caméra pendant que l'écran est accroché (§ 4) : `auto`, pose et gain du récepteur natif sur un ordinateur, réglages figés ailleurs ; `lock`, réglages figés partout tels que l'automatisme les a mis (politique d'avant le 2026-12-30) ; `none`, rien n'est changé. Pour comparer dans un essai |
| `save` | `auto` (défaut), `download`, `picker` | `auto` : téléchargement sur un appareil mobile (`navigator.userAgentData.mobile`), sous Android (`navigator.userAgentData.platform`, tablette avec stylet ou clavier, DeX) ou à écran tactile seul (ni `(any-pointer: fine)` ni `(any-hover: hover)`), sélecteur ailleurs ; `download` : toujours un téléchargement ; `picker` : toujours le sélecteur quand il existe (téléchargement sinon) |
| `fill` | présent ou absent | l'élément couvre toute la fenêtre (`position: fixed`) |

L'élément pose `data-state` (aussi propriété `state`) : `idle`, `opening`, `searching`,
`question`, `too_big`, `receiving`, `verifying`, `received`, `stopped`, `denied`, `error`,
`unsupported`.

### Propriétés et méthodes

- `file` : dernier fichier reçu et vérifié (`Blob`), ou `null` ;
- `diagnostics` : relevés de la réception (le JSON du panneau « Diagnostic », § 7) ;
- `stop()` : libère la caméra, ou annule son ouverture en cours ; ce qui est reçu est gardé,
  « Reprendre » poursuit ;
- `reset()` : oublie la session et le fichier, revient à l'état initial (les refus du visiteur
  restent gardés tant que la page reste ouverte).

Ce qui est garanti sur les gestes : le composant n'ouvre la caméra, n'accepte ou ne refuse un
fichier et n'enregistre que sur un événement `click` approuvé par le navigateur (`isTrusted` :
souris, toucher, ou touche Entrée ou Espace) reçu par SON bouton, pendant une activation
utilisateur quand le navigateur l'expose (`navigator.userActivation`) ; ces actions sont des
méthodes privées, qu'un script de la page ne peut pas appeler, et aucun clic programmé
(`element.click()`) ne les déclenche. Il en va de même pour copier un texte ou une adresse et pour
ouvrir un lien reçu. Ce n'est pas une frontière de sécurité : un script de la
page hôte peut appeler `getUserMedia` lui-même, ou recouvrir la page (voir « Intégrateurs »).

### Événements

Tous `CustomEvent`, `bubbles` et `composed`, détail dans `event.detail`. Les noms de fichier sont
toujours les noms ASSAINIS (règle `sanitize_name` de l'application Android : ni caractère de
contrôle, ni caractère de sens d'écriture, qui pourrait maquiller une extension).

| Événement | Quand | Détail |
|---|---|---|
| `vorqalux-state` | changement d'état | `state` |
| `vorqalux-camera` | caméra ouverte | `width`, `height`, `frameRate` (réglages rendus par le navigateur), `label`, `path`, `lowResolution` |
| `vorqalux-question` | « Recevoir ce fichier ? » posée (de nouveau à chaque nouvelle question) | `name`, `size` |
| `vorqalux-progress` | pourcentage changé | `percent` (jamais 100 avant la fin, jamais en recul pour un même fichier), `verifiedBytes`, `size`, `symbolsUseful`, `symbolsNeeded` (bourrage connu du dernier morceau déduit, ADR 0022 ; leur égalité ne veut pas dire fichier reçu) |
| `vorqalux-file` | fichier reçu et vérifié | `name`, `safeName`, `size`, `sha256`, `blob` |
| `vorqalux-error` | caméra refusée ou erreur | `where` (`camera`, `init`, `worker`, `open`, `frame`, `export`, `receiver`…), `message` |

### Tailles

- fichier : **32 Mio au plus** (module) ; au-delà, le fichier est annoncé « trop gros » sans
  question, rien n'est écrit. Raison : tout le stockage vit dans la mémoire du module (fichier en
  cours, symboles en attente) ; MESURE (calcul, poste, Node) pour 32 Mio : 132 Mio de mémoire du
  module au plus, 65 Mio de stockage (§ 6 du rapport de coût). Une instance neuve est créée à
  chaque session : la mémoire est rendue d'une session à l'autre. Pas d'OPFS : la reprise après
  rechargement de la page n'existe pas (IND-I3-01, reste à faire) ;
- images : 64 à 4096 pixels de côté ; tampon d'image de 40 Mio au plus (RGBA 3840 × 2160) ;
  15 images refusées de suite par le module (par exemple une image plus grande) mènent à l'état
  d'erreur, caméra éteinte.

### Navigateurs

Versions au moins nécessaires : **Chrome ou Edge 96, Firefox 114, Safari 16.4** (d'après webassembly.org pour
SIMD et les types référence, et les données de MDN pour les Workers de module ; non essayées). L'élément
essaie deux modules minimaux avant de charger le sien ; s'ils sont refusés, il affiche que le navigateur ne
convient pas. De même si le Worker ne sait pas lire un module. Fonctions employées : modules ES, Workers de type module, WebAssembly, `getUserMedia`,
`MediaStreamTrackProcessor` et `VideoFrame` (Chrome, Edge), sinon `requestVideoFrameCallback`,
`createImageBitmap` et `OffscreenCanvas` dans le Worker, sinon `requestAnimationFrame` et un
canvas lu sur le fil principal (lecture seulement ; le décodage reste dans le Worker) ;
`showSaveFilePicker` (Chrome, Edge) sinon téléchargement. Disponibilité par navigateur :
`docs/product/PLATFORM_INTEGRATION_MATRIX.md` § 4.1 (sources de l'éditeur, non vérifiées par
nous). Essayé : Chrome 159 sans tête sur Windows, fausse caméra, les quatre chemins forcés un à un ; Chrome 159
sur Windows avec une vraie webcam (§ 9). Firefox, Safari, Chrome Android, Edge : NOT RUN.

## 3. Utilisation (visiteur)

1. « Ouvrir la caméra » : le navigateur demande l'autorisation ; un refus est expliqué, avec
   « Réessayer ».
2. Viser l'écran qui émet : aperçu de la caméra, cadre de visée posé sur l'image réelle (en
   retrait de 5 %, comme l'application ; bleu, vert quand l'écran est trouvé), « Visez l'écran
   qui émet », et en tête des actions « Recherche de l'écran… » ou « Écran trouvé ». Si la caméra donne
   moins de 1080 lignes, le visiteur est prévenu que la réception sera lente, voire impossible,
   et invité à se rapprocher ; sinon, après 15 s sans écran trouvé, « Toujours rien ? » donne
   les conseils de visée. Un seul de ces avertissements à la fois. Pendant la
   réception, seule la ligne de lecture posée sur l'aperçu dit si l'image se lit bien (§ 4).
3. « Recevoir ce fichier ? » avec le nom assaini et la taille : « Recevoir » ou « Refuser »,
   actifs 0,8 s après l'apparition de la question (un toucher destiné au bouton précédent ne
   répond pas à la question suivante ; un appui commencé pendant ce délai ne compte pas, même relâché
   après), chacun lié au numéro de la question affichée. Rien n'est
   écrit avant la réponse ; un fichier refusé n'est plus proposé tant que la page reste ouverte,
   même après « Recevoir un autre fichier », « Réessayer » ou `reset()`.
4. « Réception… », barre et pourcentage (symboles réunis sur symboles nécessaires, jamais 100 %
   avant la fin). Un petit fichier ne demande que les symboles de son contenu, sans le bourrage connu
   (1 pour un texte de 55 octets, 40 pour 10 Kio) : il est souvent déjà complet à l'accord, et
   aucun pourcentage n'est alors montré. Aucun temps restant n'est affiché.
5. « Fichier reçu » (ou « Texte reçu », « Lien reçu », voir plus bas) : la caméra est libérée ; le SHA-256 est recalculé sur les octets remis et
   comparé à celui du manifeste (il n'est pas affiché ; l'événement `vorqalux-file` le porte ;
   un fichier dont l'empreinte diffère n'est jamais exposé, propriété `file` comprise) ;
   « Enregistrer », « Recevoir un autre fichier ». Celui-ci demande confirmation tant qu'aucune
   copie n'a été relue égale : « Ce fichier n'est pas enregistré : il sera perdu. » s'il n'a pas
   été enregistré, et une confirmation douce si seul un téléchargement a été demandé (« Le
   téléchargement a été demandé, mais cette page ne peut pas savoir s'il a abouti. Vérifiez que le
   fichier est dans vos téléchargements avant d'en recevoir un autre. »). Deux voies (attribut
   `save`, § 4) :
   - téléchargement (`a[download]`), voie par défaut sur un appareil mobile, sous Android ou à
     écran tactile seul : le gestionnaire de téléchargements du navigateur écrit le fichier, même si la page
     passe en arrière-plan ; message « Enregistrement demandé au navigateur, qui télécharge le
     fichier. Cette page ne peut pas savoir si le téléchargement a abouti : vérifiez le fichier
     dans vos téléchargements. » : la page ne voit pas le téléchargement et ne prétend rien de
     plus ; l'adresse `blob:` est gardée tant que le fichier reçu l'est, et rendue 60 s
     après son oubli (un navigateur peut lire le fichier après le clic) ; un second clic dans la seconde qui suit est ignoré (double clic) ;
   - sélecteur (`showSaveFilePicker`), voie par défaut ailleurs quand il existe. Dès le retour
     du sélecteur et jusqu'à la fin de la relecture : « Enregistrement en cours… », « Gardez
     cette page ouverte jusqu'à la fin de l'enregistrement. », bouton inactif, aucun autre
     bouton. Chromium crée ou vide le fichier choisi dès le retour du sélecteur et n'y pose le
     contenu qu'à la fin de `close()` : « Fichier enregistré et relu : identique. » ne paraît
     qu'après `close()` ET la copie relue égale (SHA-256). Échec de `createWritable`, `write` ou
     `close()`, copie différente, page masquée, quittée ou gelée (`visibilitychange`,
     `pagehide`, `freeze`) sans que l'enregistrement aboutisse (encore en cours 10 s après le
     retour : échec déclaré), ou enregistrement encore en cours après 60 s page visible : message
     d'échec, abandon de l'écriture demandé SANS l'attendre (derrière un `close()` pendant,
     `abort()` attend sa fin), retrait du fichier laissé VIDE tenté (`remove()` ; un fichier
     lu non vide n'est pas retiré, mais la lecture et le retrait ne sont pas atomiques : si
     `close()` aboutit entre les deux, le fichier complet peut être retiré, et la page annonce
     alors un échec et garde le fichier reçu ; un retrait encore en cours est attendu avant
     l'écriture suivante, qui peut viser le même fichier ; s'il ne peut être fait, verrou d'une
     écriture encore ouverte, `remove()` absent, fichier illisible pour une autre raison que
     son absence, ou retrait plus long que 3 s, le message ajoute « Un fichier vide portant ce nom a pu rester :
     supprimez-le ou remplacez-le. »), fichier reçu gardé tant que la page vit, « Enregistrer »
     de nouveau possible. Copie relue différente et non vide : « La copie enregistrée ne
     correspond pas au fichier reçu : ne l'utilisez pas et enregistrez-le à nouveau. ». Un
     enregistrement qui aboutit et se relit égal malgré une page masquée est annoncé réussi (la
     relecture fait foi) ; s'il aboutit APRÈS l'échec déclaré, il est relu et, égal, annoncé
     réussi à ce moment (jamais avant). Un second clic pendant le sélecteur ou l'enregistrement
     est ignoré. Si le sélecteur est refusé (cadre, réglage) : téléchargement ; fermé par le
     visiteur : rien ne change (noté au diagnostic).

**Texte ou lien reçu** (ADR 0019). Une fois le fichier vérifié, le module le passe à la règle du cœur
`classify_delivered` (crate `vq-rx`), la même que sous Android, Windows et dans l'interface C ; ni le
module ni le composant n'ont de règle à eux. Le reste de l'écran de fin ne change pas : nom, taille,
« Enregistrer », « Recevoir un autre fichier ».

- « Texte reçu » : rendu du cœur (caractères de contrôle et de sens d'écriture remplacés par U+FFFD),
  8 192 unités UTF-16 au plus, en lecture seule. « Copier » prend le texte entier, tel que reçu ; un
  texte qui contient U+0000 n'est pas copié (des presse-papiers le couperaient là), et c'est dit.
- « Lien reçu » : site seul sur sa ligne, en minuscules, adresse entière, « Vérifiez l'adresse avant
  d'ouvrir le lien. », « Ouvrir le lien » et « Copier l'adresse ». Le lien s'ouvre dans un nouvel onglet
  (`target="_blank"`, `rel="noopener noreferrer"`) ; `http` et `https` seulement (règle du cœur).
- Rien n'est ouvert ni copié sans un vrai clic (souris, toucher, ou Entrée ou Espace sur le bouton).
  Boutons inactifs 0,8 s à l'apparition ; un appui commencé pendant ce délai ne compte pas, même relâché
  après, comme sous Windows ; un double clic ou une touche Entrée maintenue n'ouvre qu'un onglet.
- « Ouvrir le lien » est un bouton, pas un lien : le lien est créé pendant le clic, suivi, puis retiré.
  Avant, l'adresse n'est dans la page que comme texte affiché. Raison : Chrome se connecte au site d'un
  vrai lien dès l'APPUI, avant le clic, même si l'on relâche ailleurs ; le site apprendrait l'adresse IP du
  visiteur sans que le lien soit ouvert.
- Juste avant l'ouverture, le composant vérifie que l'adresse et le site affichés sont toujours ceux du
  cœur, que l'adresse est en `http` ou `https`, sans identifiants, et que son site, lu par le navigateur, est
  celui qui est affiché. Sinon rien ne s'ouvre : « Le lien n'a pas pu être ouvert. ». Une adresse que le
  navigateur ne sait pas lire est refusée aussi ; Chrome 159 lit tous les liens des vecteurs du cœur,
  noms `xn--` invalides compris (il les ouvre, comme Android et Windows, sur sa page d'erreur). Ce message ne vient que de ces refus : la page ne
  peut pas savoir qu'un onglet a été bloqué par le navigateur.
- **Ce que la garantie couvre** : le composant lui-même ne fait contacter le site reçu par aucun moyen avant
  le clic. Observé dans Chrome 159 sans tête, à la souris : aucune connexion à l'affichage, au survol,
  pendant le délai, ni à un appui relâché ailleurs (§ 6). **Ce qu'elle ne couvre pas** : ce qu'une extension, un
  script de la page hôte ou le navigateur ferait de lui-même du texte affiché ; les autres navigateurs et
  l'écran tactile, non essayés. Après le clic, le site voit le visiteur comme pour tout lien ouvert, sans
  référent.
- Le contenu reçu est posé par `textContent`, jamais comme HTML.
- Texte vide ou fait de blancs, fichier ordinaire, classification en échec : l'écran « Fichier reçu »
  d'avant.
- Pas de « Partager », par choix, comme sous Windows : le composant n'a aucun canal de sortie, et un
  contrôle le tient (§ 6). « Copier » et « Enregistrer » laissent le visiteur en disposer lui-même.

**Présentation.** L'aperçu garde sa place, caméra éteinte comprise (un dessin l'occupe). Un seul bouton principal par écran ;
les autres sont en contour ou en lien. La consigne de visée et la qualité de lecture sont posées sur l'aperçu, les messages
et les réglages à rendre viennent sous l'action : rien ne la déplace. Texte reçu trop long : replié, « Tout
afficher ». « Diagnostic » est un lien en bas ; ouvert, « Copier le diagnostic » vient en tête, et son texte est le seul à défiler
dans son cadre. Couleurs de la charte, sur fond sombre dans les deux thèmes du site.

« Arrêter » est en tête des actions, à la même place pendant l'ouverture de la caméra, la
recherche, la question et la réception. La caméra est libérée par « Arrêter », à la fin de la
réception, quand l'onglet est masqué, à la fermeture de la page et au retrait de l'élément ; une
piste obtenue après un tel arrêt (ouverture encore en cours) est éteinte aussitôt. Après un arrêt
ou un onglet masqué, « Reprendre » rouvre la caméra et poursuit le même fichier. Le panneau n'est
reconstruit qu'aux changements d'état : boutons et focus clavier restent en place ; une région
vivante séparée annonce les changements d'état.

## 4. Ce qui est fait dans le navigateur

- **Format reçu** : celui du parcours simple d'Android et de l'émetteur Web (FF1 à types mêlés,
  programme `c2:3x4,c2:2x3,c4:3x4,c6:0x5`, 50 ms par état), EXPÉRIMENTAL comme lui.
- **Décodage** : la chaîne de l'application Android (session rapide FF1 de `vorqalux-rx`) sans
  ses fils : front, assemblage, étalonnage et LDPC de `vq-fast`, ingestion FF1 et récepteur
  persistant de `vq-rx` (preuves Merkle, SHA-256 final, limites `ff1_limits(128)` de
  l'application) sur un stockage en mémoire. Réglages du récepteur optique égaux champ par champ à
  ceux de l'application (test natif). Écarts propres au fil unique, sans effet sur les données :
  LDPC plafonné à 20 itérations, saut du LDPC d'un type qui échoue trois fois de suite (réessayé après
  2, 4… 64 de ses états, au plus tard après 16 s, et dès que l'écran perdu est retrouvé), tampon avant
  l'accord de 8 Mio au lieu de 32 (rapport de coût, § 5 et § 9). Le type le plus robuste du signal n'est
  jamais sauté, ni plafonné jusqu'à 16 blocs par état : c'est souvent le seul que lit une webcam.
- **Images** : un seul décodage à la fois dans le Worker ; pendant un décodage, une seule image
  attend, et part dès qu'il finit : la plus récente sur le chemin `processor` (celle qu'elle remplace est
  sautée, comptée et fermée), la première arrivée sur les autres, où convertir une image coûte. Images
  sautées et pertes estimées de la caméra sont transmises au module. Chemins (`frame-path`) : `processor`, `MediaStreamTrackProcessor`,
  la `VideoFrame` est transférée au Worker et copiée par `copyTo` directement dans la mémoire du
  module (NV12 ou I420 : plan Y tel quel ; RGBA, BGRA : luminance calculée par le module),
  horodatage de capture `VideoFrame.timestamp` ; `callback`, `requestVideoFrameCallback` puis
  `ImageBitmap` dessinée dans un `OffscreenCanvas` du Worker, horodatage `captureTime` quand le
  navigateur le donne, sinon `mediaTime` ; `canvas`, idem avec les pixels lus par un canvas du
  fil principal ; `animation`, `requestAnimationFrame` et canvas, horodatage d'arrivée seulement.
  Le diagnostic dit quel horodatage sert.
- **Caméra** : arrière de préférence (`facingMode: environment`), résolution idéale
  3840 × 2160, 30 images par seconde idéales. Politique de l'application Android
  (`LockPolicy`) : réglages automatiques au départ ; mise au point, exposition et balance des
  blancs figées (`applyConstraints`, mode `manual` à la valeur courante, sinon `single-shot`)
  quand l'écran émetteur est accroché depuis 1 s, relâchées (`continuous`) quand il est perdu
  depuis 3 s ; seulement les réglages que `getCapabilities` propose ; si le navigateur n'en
  propose aucun, rien n'est figé et le diagnostic le dit. Chaque essai, accepté ou refusé, est
  consigné. Webcam d'ordinateur : pose et gain du récepteur natif, voir plus bas.
- **Aperçu en miroir** : une caméra tournée vers la personne est montrée retournée, pour que l'écran qu'on déplace
  à gauche aille à gauche. Règle : `facingMode` de la piste, `user` oui, toute autre valeur non. S'il manque (cas
  ordinaire d'une webcam), oui sur un ordinateur, car sa webcam regarde presque toujours la personne, non sur un téléphone ou
  une tablette, où l'on filme d'ordinaire avec la caméra arrière. Ordinateur : ni mobile, ni Android d'après les
  indications client ; sans elles (Firefox, Safari), pointeur principal précis avec survol. Exclus aussi, faute de `facingMode` :
  un iPad avec souris, qui se présente comme un Mac, et « Linux » sans souris (téléphone Android en version pour ordinateur).
  Limites : une webcam détachée, tournée vers un autre écran, est retournée à tort ; un téléphone Android en version pour ordinateur AVEC
  une souris aussi, s'il ne donne pas `facingMode`. Seul l'affichage change (`scaleX(-1)` sur la vidéo ;
  le cadre est symétrique, la consigne reste lisible) : les images décodées et le diagnostic n'en savent rien.
- **Qualité de lecture** : une ligne posée au bas de l'aperçu, « bonne », « moyenne » ou « mauvaise », d'après la part des blocs lus
  du type le plus robuste sur les 4 dernières secondes (bonne dès 80 %, gardée jusqu'à 70 ; mauvaise sous 35 %, gardée
  jusqu'à 45 ; au moins 4 s par niveau). « Bonne » ne veut pas dire rapide : le type robuste seul est jugé, pas les types rapides
  qu'une webcam ne lit pas, ni les états que l'appareil n'a pas eu le temps de décoder. « Rien de nouveau reçu » : écran trouvé, mais au
  plus un état nouveau en 4 s (émetteur figé, caméra muette). Deux conseils, seulement quand la lecture est
  mauvaise, jamais ensemble. « Rapprochez la caméra et l'écran » : cellules de ce type sous 1,8 pixel de caméra, écran sur
  la moitié de l'image au plus, 30 % si l'image est étalée ou si « Éloignez » a déjà paru : obéir à l'un ne fait pas paraître l'autre sans fin.
  « Éloignez un peu la caméra et l'écran » : écran sur 45 % de la surface de l'image au moins (67 % de sa largeur à proportions égales) ET
  résidu géométrique d'au moins 1,4 pixel (image étalée). 45 % et 1,4 ne sont pas mesurés : ce sont des milieux raisonnables entre les tranches
  bien et mal lues d'UN essai, avec UNE webcam et UN téléphone (constantes `READ_NEAR_*` du composant). **Limites de ce conseil**, jamais essayées :
  un écran d'ordinateur occupe naturellement beaucoup de l'image à bonne distance ; si elle est étalée par autre chose (mise au point, main qui
  bouge, objectif sale), le conseil est faux, et le suivre peut faire baisser la lecture ; un objectif qui déforme donne le même résidu sur
  une image nette. Il cesse sous 40 % de l'image. Avec une caméra de moins de 1920 pixels de large, il paraît plus difficilement. Flou, mouvement et manque de
  contraste ne sont pas nommés : aucune mesure ne les sépare de façon sûre (`research/reports/WEB_reception_cout_wasm.md` § 9). « Écran
  non trouvé dans l'image » après 1 s et trois relevés de suite sans accroche. Seuils de lecture tirés des essais du 2026-12-30 et de simulations ; le conseil
  « Éloignez » n'a pas encore été essayé devant une vraie caméra. Pour un lecteur d'écran, seuls les conseils sont dits, une fois chacun par réception.
- **Surveillance** : une image en décodage sans réponse du Worker depuis 5 s (Worker tué) mène à
  l'état d'erreur, caméra éteinte. Erreur du module (piège WebAssembly) : l'instance est jetée ;
  « Réessayer » repart sur une instance neuve.

### Webcam : ce qui est changé et comment c'est rendu

Sur un ordinateur (indications client du navigateur : ni mobile, ni Android), la pose n'est pas figée à la valeur
de l'automatisme : le composant demande celle du récepteur natif (`apps/webcam-rx/src/recommended.rs`), 7,8 ms,
sinon la plus proche d'au plus 15,6 ms et, sous Windows, le gain maximal, que Chromium nomme
`exposureCompensation` (lu dans ses sources). Sous Linux et ChromeOS, ce nom désigne autre chose : la pose est
raccourcie sans que le gain compense, l'image peut être plus sombre ; jamais essayé. Gain déjà au
maximum : pas demandé. Pose refusée : figée comme ailleurs, gain laissé. Écran perdu deux fois dans les 8 s qui suivent : pose et gain abandonnés pour la session.

**Pourquoi une mémoire.** D'après les sources de Chromium, le pilote garde ce qu'une page lui a mis, même caméra
éteinte, et le navigateur refuse tout réglage à une page masquée. Un onglet masqué laisserait donc la webcam en pose
courte et gain maximal pour tous les programmes. Le composant écrit les réglages d'origine dans le stockage local du
site (`vorqalux-receiver-cameras`) avant de toucher à la caméra. Ce qui est gardé, par caméra : date, modes et
valeurs d'origine (pose, gain, balance des blancs, mise au point), réglages à rendre et valeurs que le composant y a
posées, message écarté ou non. La
caméra y est désignée par une empreinte (SHA-256 abrégé) de l'identifiant que le navigateur donne à ce site, pas par
l'identifiant ni par son nom. La fiche est effacée une fois la caméra rendue, ou au premier chargement de
la page plus de 90 jours après sa dernière écriture ; il reste alors une liste vide, écrite aussi quand rien n'a été changé.
Rien n'en sort de l'appareil, et le diagnostic ne la contient pas. Un site qui intègre le composant doit le dire dans sa
page de confidentialité.

| État | Ce qui le définit | Passages |
|---|---|---|
| **Intacte** | aucune fiche en mémoire | écran accroché 1 s : origine écrite en mémoire, puis réglage demandé → *Réglée* |
| **Réglée** | fiche en mémoire, caméra en marche | écran perdu 3 s, arrêt, fin, erreur, élément retiré → *À rendre* |
| **À rendre** | fiche en mémoire, rétablissement demandé (un seul appel, puis réglage par réglage) | accepté ET relu égal à l'origine (à 2 % près ; pour le gain, accepté suffit si la pose est relue automatique, car l'automatisme peut le mener) → *Intacte* ; refusé, relu différent, ou sans réponse après 1,5 s → *Due* |
| **Due** | fiche en mémoire, caméra éteinte ou réglages non confirmés | message et bouton « Rendre ses réglages à la caméra » ; clic sur ce bouton, « Reprendre » ou « Ouvrir la caméra » → *À rendre*, avant tout autre réglage |

- Page masquée : la caméra est éteinte tout de suite, le rétablissement est refusé, la webcam est *Due*. Dès que la
  page redevient visible, le message et le bouton sont là. La caméra n'est pas rallumée sans clic, comme partout
  dans ce composant : la rendre oblige à la rouvrir, environ une seconde, voyant allumé.
- Le message dit pourquoi (caméra réglée pour la réception, pas remise comme avant, ou sans l'avoir vérifié). Il reste
  jusqu'au retour confirmé, ou jusqu'à « Ne plus afficher » : la fiche est alors gardée et l'ouverture suivante rend
  quand même la caméra.
- Page visible fermée, rechargée ou quittée pour une autre adresse : le rétablissement est demandé avant de partir
  (`beforeunload` ; à `pagehide`, il arrivait souvent trop tard). Avec la caméra factice de Chromium, relue d'une autre
  fenêtre, elle a été rendue à chaque essai (rechargement et autre adresse, 13 sur 13 ; fermeture ordinaire, 8 sur
  8) ; fermeture forcée sans préavis, 12 sur 13. Un vrai pilote, plus lent, n'a pas été essayé. La page n'est plus là pour
  le vérifier : la fiche et le message restent.
- Page plantée, caméra débranchée : la fiche reste. Le message paraît au chargement suivant de la page si la caméra est
  branchée, et toute ouverture commence par la rendre.
- **Cas sans remède** : onglet masqué, puis jamais rouvert ici. La webcam garde la pose courte et le gain maximal
  jusqu'à la prochaine ouverture de la caméra sur cette page, ou jusqu'à ce qu'un autre programme la règle. Rendre
  avant d'éteindre ne marche pas : le navigateur refuse déjà dans l'événement qui annonce le masquage, et même à la
  perte du focus qui le précède, quand la page se croit encore visible (les deux contrôlés, § 6).
- Une valeur posée par le composant ne devient jamais l'origine : tant qu'une fiche existe, l'origine est celle de la
  fiche, pas ce que porte la caméra.
- Seuls sont rendus les réglages qui portent encore la valeur posée par le composant. Un réglage changé depuis, par la
  personne ou un autre programme, est laissé tel quel, et la fiche se referme.
- Réglage refusé par la caméra : il peut avoir eu un effet. L'origine est redemandée aussitôt, et le réglage n'est
  oublié que si la caméra, relue, porte l'origine.
- Bouton qui n'aboutit pas : la page dit pourquoi (caméra occupée, non autorisée, retour non confirmé), et les autres
  caméras à rendre sont essayées quand même.
- Pendant la réception, une phrase sous les actions demande de cliquer sur « Arrêter » avant de changer d'onglet.
- L'origine est rendue telle quelle, réglages manuels de la personne compris. Deux exceptions, où la caméra est trouvée
  réglée sans fiche. Elles sont traitées comme une fiche due : écrite, puis rendue dès l'ouverture, écran accroché ou non.
  - **Réception interrompue ailleurs** (autre navigateur, fenêtre privée, application de bureau) : la caméra porte
    exactement la pose ET le gain que le composant pose. Ses modes manuels sont rendus en automatique, et la page le dit.
    **La valeur d'origine du gain est perdue** : il reste au maximum, à baisser à la main.
  - **Version en ligne avant celle-ci**, qui figeait tous les modes réglables et ne les rendait pas : sur vorqalux.com
    seulement, jusqu'au 2027-03-31, si la mémoire n'a jamais été écrite, si la caméra était déjà autorisée avant ce clic,
    et si TOUS ces modes sont en manuel, ils sont rendus en automatique. Limite : une personne qui aurait elle-même mis
    tous ces modes en manuel a la même trace et perd ce choix ; une fois, ou à chaque visite si son navigateur vide les
    données du site en gardant l'autorisation.
- Le composant ne change RIEN si le stockage local est refusé, si la caméra ne dit pas comment revenir en arrière,
  ou si une autre page ou un autre élément la règle déjà (verrou `navigator.locks`, que le navigateur rend à la
  fermeture ou au plantage).
- Téléphone, ou navigateur sans indications client : ni pose, ni gain, ni mémoire, ni message ; les réglages figés sont
  relâchés à l'arrêt, au mieux.

Limites : effacer les données du site efface la mémoire ; un autre navigateur ne la voit pas ; un gain que le pilote
gérait en automatique est posé en manuel par Chromium, qui ne montre pas ce mode : il ne peut être ni vu, ni rendu ; une caméra qui
accepterait le retour à l'automatique mais se dirait toujours en manuel garderait le message.

## 5. Limites connues

- Résolution de la caméra : avec le cadrage du premier essai de l'émetteur Web, les cellules de
  moins d'environ 2 pixels caméra ne se décodent pas (SIMULATION, rapport de coût § 3) : en
  1920 × 1080, seuls les états c4 et c6 passent ; en 1280 × 720, seuls les c6. Ce que
  `getUserMedia` rend sur le S24+ est inconnu (NOT RUN).
- Coût : en 3840 × 2160, 60 à 93 ms par image sur le poste de développement (MESURE (calcul,
  poste, Node) : une image sur deux ou trois traitée) ; sur téléphone : NOT RUN.
- Mémoire : fichier entier en mémoire (32 Mio au plus) ; pas de reprise après rechargement.
- Sans Worker de module (script servi d'une autre origine), le composant ne reçoit pas. Après une
  erreur du Worker, « Réessayer » recrée le Worker, donc recharge le script : impossible si le
  réseau est coupé depuis le chargement (rechargement de la page nécessaire).
- Réglages de la caméra : pose et gain de webcam acceptés et relus sur une vraie webcam (Chrome sous Windows,
  2026-12-30) ; leur retour à l'origine n'y a pas encore été observé (NOT RUN), il est seulement simulé.

## 6. Vérifications (2026-12-16, après la relecture adverse ; complétées le 2026-12-23)

Commande unique : `bash tools/build-web-rx.sh --controles --tx MODULE_DE_L_EMETTEUR.wasm`
(aussi étape `web_rx` de `tools/ci.sh`). Passage du 2026-12-23 : 168 contrôles, sans échec, et 11 tests natifs.
Passage du 2026-12-28, composant et module inchangés : le contrôle de page « Enregistrer » échouait. Le
fichier attendu était bien dans le dossier de téléchargement, mais Chrome y laissait aussi un
`downloads.htm.crdownload`, et le contrôle ne lisait que le premier fichier du dossier. Contrôle corrigé le
même jour (`tools/web_rx_page.mjs` écarte les fichiers `.crdownload` et exige un seul fichier fini) ;
contrôle de page rejoué seul sur la vidéo 1920 × 1080 : 73 contrôles, sans échec. Second passage du
2026-12-28, module d'interface 3 : 12 tests natifs sans échec, 180 contrôles réussis et 2 en échec, sur la
vidéo `petit`, où `tools/web_rx_page.mjs` attendait encore l'interface 2 ; corrigé, étape rejouée seule :
16 contrôles, sans échec. Troisième passage du même jour, étapes jouées une à une sur un poste à court de
mémoire : 33 contrôles du module, 14 du corpus commun, puis les pages. Sur la vidéo 1920 × 1080, deux
contrôles de téléchargement (`[j]` et `[k]`) ont échoué une fois : un fichier `downloads.htm` fini, que la
page n'avait pas demandé, était dans le dossier. `tools/web_rx_page.mjs` ne compte désormais que les
téléchargements d'adresses `blob:` (les seuls que fait le composant) et cite les autres dans une ligne
`NOTE` ; l'origine de ce fichier n'est pas établie, et il ne s'est pas reproduit ensuite : 73, 16, 20 et
26 contrôles, sans échec.

Passage du 2026-12-30 (SIMD, webcam) : 13 tests natifs, module et corpus commun sans écart, puis 81
contrôles de page sur la vidéo 1920 × 1080, dont une webcam SIMULÉE. Un passage intermédiaire, sur un poste
surchargé, a échoué sur le contrôle de téléchargement `[j]` (fichier lu différent) ; il n'a pas échoué
ensuite, cause non établie.

Réglages d'une webcam et image en attente (`node tools/web_rx_webcam.mjs`, Chrome 159 sans tête, ajouté après
relecture) : chaque passage du tableau du § 4, avec la caméra factice de Chromium (onglet RÉELLEMENT masqué,
refus du navigateur) et avec une webcam simulée qui garde ses réglages d'une page à l'autre (onglet masqué puis
fermé, fermé visible, page plantée, quittée ; message écarté ; refus partiel, réponse absente, relecture différente ; seconde
fenêtre ; stockage refusé). Un décodage ralenti exige que des images partent après attente et que chaque image
remplacée soit fermée. La caméra simulée peut mener son gain
en automatique, appliquer un réglage puis le dire refusé, ou être prise par un autre programme. Treize versions
cassées exprès du composant y échouent ; une quatorzième, sans vérification au retour de la page, passe, car
l'extinction fait déjà cette vérification. La règle propre à vorqalux.com est jouée sur un sous-domaine mené au
contrôle. La persistance dans une vraie
webcam est déduite des sources de Chromium, pas mesurée.

Aperçu en miroir et qualité de lecture (ajoutés le 2026-12-30) : règle du miroir sur
11 cas ; niveaux rejoués sur les parts lues pendant l'essai réel, et sur une part qui oscille autour d'un seuil ; dans
Chrome sans tête, réception complète avec l'aperçu retourné, puis caméra frontale, arrière et sans indication.

Présentation (même jour), à 1366 × 647 (fenêtre utile d'un portable) et 390 × 844, de l'accueil au fichier reçu : aucun
défilement intérieur sauf le texte du diagnostic, au plus une action principale, toujours dans la fenêtre, « Arrêter » immobile,
bouton à la même place quand un message paraît, hauteur égale de l'ouverture à la réception (nom de fichier court ; un nom sur
plusieurs lignes allonge l'élément vers le bas) ; texte long replié puis déplié, aussi après une rotation ; hauteur fixée par la page sans effet.

**TEST** logiciel :

- `crates/web-rx` : `cargo fmt --check`, `clippy -D warnings` (natif et wasm32), 12 tests natifs :
  réglages égaux à ceux de l'application Android ; décodage du moteur identique à
  `Ff1Receiver::push_frame` image par image ; empreintes de décodage égales à celles de la session
  rapide de `vorqalux-rx` sur une émission à pertes, état JSON inchangé sans elles ; fichier de 300 000 octets émis par la façade
  d'émission (mêmes appels que l'émetteur Web) reçu, question avant toute écriture, octets
  remis égaux ; changement de taille de l'émetteur poursuivi ; refus et fichier trop gros sans
  écriture ; refus rejoué dans une session suivante ; nom hostile assaini (question, fichier reçu,
  trop gros) ; RGBA et BGRA égaux à la luminance ; images hors bornes refusées sans panique ; 55 octets
  et 10 Kio reconstruits avec 47 symboles lus (1 043 pour un chunk plein, le témoin) ; texte ou lien :
  réponse du module égale à l'octet à celle de la règle du cœur (8 contenus).
- `node tools/web_rx.mjs controle` (33 contrôles) : seule importation `vorqalux.now_ms` ; **le
  module de réception reconstruit des fichiers émis par le module de l'émetteur Web**
  (`crates/web-tx`), SHA-256 égal, aussi après un changement de taille 1904 × 1064 puis
  1264 × 704 (symboles d'avant le changement employés) ; refus ; trop gros ; RGBA, BGRA, I420
  décalé ; 12 refus propres sans piège ; protocole du Worker jusqu'au `Blob` ; piège simulé du
  module puis session neuve ; refus rejoué à l'ouverture d'une session ; nom hostile
  `rapport` + U+202E + `gpj.exe` assaini en `rapportgpj.exe` partout ; politique de verrouillage
  des réglages ; diagnostic sans `deviceId` ni `groupId` ; aucun canal de sortie dans le
  composant (au chargement, deux requêtes seulement : le `.wasm`, et le script lui-même pour le Worker ;
  ensuite, le script redemandé sur « Recharger la page ») ; petits contenus (10 Kio, texte de 55 octets, lien) reconstruits avant
  1 024 symboles lus ; classification transmise avec le fichier ; classification en échec, code négatif,
  JSON illisible ou piège du module : fichier vérifié toujours remis ; seconde barrière avant d'ouvrir :
  24 réponses falsifiées refusées (`javascript:`, `data:`, site différent…), et 158 des 162 liens des
  vecteurs du cœur admis. Les 4 autres (nom `xn--a`) sont refusés par Node 24, pas par Chrome : ce contrôle ne
  voit pas ce que lit un navigateur, que le contrôle de page compte (ci-dessous).
- `node tools/web_rx.mjs corpus` (14 contrôles, 2026-12-28) : corpus commun du croisement des
  liaisons (`crates/capi/README.md`, « Corpus commun »), les mêmes images que pour Rust, C et le SDK
  Kotlin, sans dégradation (`vq_rx_degrade(0, 0)`) ; après chaque image, nombres d'états, de blocs
  affichés et de blocs décodés égaux à la référence figée ; après la fin du flux (`vq_rx_finish`), six
  empreintes de décodage égales (`vq_rx_fingerprint`) ; puis fichier reçu, SHA-256 égal.
- `node tools/web_rx_page.mjs` sur trois vidéos courtes (`y4m --contenu petit`, `texte`, `lien` ;
  16, 20 et 26 contrôles, Chrome 159 sans tête, fausse caméra 1280 × 720) : la vidéo en boucle ne porte
  que 16 états, trop peu pour un chunk entier ; chaque contenu est pourtant reçu, SHA-256 calculé dans
  la page égal. Texte avec des balises HTML et U+202E : affiché comme texte, aucun élément créé. Rien d'ouvert ni de
  copié avant un geste, ni par un clic programmé, ni pendant le délai d'apparition ; adresse ou site affichés
  changés par un script, et sept réponses falsifiées du cœur : rien d'ouvert, message ; appui commencé pendant
  le délai et relâché après : ni onglet, ni copie, ni réponse à la question ; 162 liens admis sur les 162 des vecteurs du cœur, dans Chrome ; bouton atteint par Tab,
  annoncé « Ouvrir le lien », rôle bouton (arbre d'accessibilité de Chrome) ; Entrée maintenue 2,5 s : un
  onglet, Espace : un onglet ; vrai double clic : un seul onglet, à l'adresse
  affichée, `opener` nul, sans référent (servi par le contrôle lui-même : aucune requête ne sort du
  poste) ; copie exacte dans un presse-papiers SIMULÉ, refus dit ; fichier enregistré, SHA-256 égal ; module
  d'une autre version : « Recharger la page », qui recharge sur un vrai clic seulement ; script gardé en cache par l'hôte et site mis à
  jour entre deux visites : un clic redemande le script, et la page est prête.
  Connexions : l'hôte du lien a son propre serveur, qui compte les connexions TCP même sans requête. Aucune
  à l'affichage, au survol, pendant le délai, ni à un appui relâché ailleurs ; un vrai lien soumis au même
  geste (témoin) en provoque une, donc la mesure voit bien une connexion d'avance. Avant le geste, aucun
  élément de la page ni du composant ne porte l'adresse dans un attribut, et il n'y a ni `<a>`, ni image, ni
  cadre, ni `<link>` vers un site. Une résolution de nom sans connexion n'est pas vue par ce contrôle ; la
  relecture adverse n'en a trouvé aucune dans le journal réseau de Chrome (2026-12-23, hors des contrôles du dépôt).
  NOT RUN : l'écran tactile, un autre navigateur.
- `node tools/web_rx_page.mjs` (73 contrôles, Chrome 159 sans tête, **fausse caméra** : vidéo
  Y4M 1920 × 1080 à 30 i/s fabriquée avec les trames de l'émetteur Web, programme complet, fichier
  nommé `rapport` + U+202E + `gpj.exe` ; rien d'affiché à l'écran) :
  politique de sécurité du site en en-tête, résumé court puis chaîne complète (fichier reçu sous
  les deux), aucune violation (témoin : un `<style>` en ligne est refusé), aucune erreur de
  console ; page sans `lang`, navigateur en français : textes français ; gestes en méthodes
  privées ; accueil et titre sans mention « expérimental » ; avis « Copyright 2026 APROGSYS » ;
  aucune caméra demandée au chargement ; clic programmé refusé ; **réseau coupé après le
  chargement, aucune requête ensuite** (serveur et DevTools, page et Worker) ; question avec le
  nom assaini, sans caractère de sens d'écriture, rien d'écrit avant la réponse ; boutons inactifs
  à leur apparition puis armés, portant le numéro de la question ; panneau jamais reconstruit et
  focus clavier gardé pendant 3 s de question ; clic tenu 150 ms sur « Recevoir » pris ; fichier
  reçu, SHA-256 calculé dans la page égal ; c2, c4 et c6 décodés ; caméra libérée ; diagnostic
  sans identifiant de caméra, ni nom ni empreinte du fichier ; téléchargement sous le nom assaini,
  même fichier, message « Enregistrement demandé au navigateur » ; confirmation douce avant
  de recevoir un autre fichier qui n'a été que téléchargé, puis deux sessions de suite ;
  confirmation avant de perdre un fichier non enregistré ; « Arrêter » puis « Reprendre » ;
  enregistrement par un sélecteur SIMULÉ (faux `showSaveFilePicker` qui exige une activation de
  l'utilisateur, `SecurityError` sinon, crée le fichier vide et
  n'y pose le contenu qu'à la fin de `close()`, refuse un second sélecteur ouvert, fait attendre
  `abort()` derrière un `close()` pendant et refuse `remove()` tant qu'une écriture est
  ouverte) : [a] « Enregistrement en cours… » (bouton inactif, aucun autre bouton, aucun message
  de réussite) puis réussite relue égale ; [b] double clic pendant le sélecteur : un seul
  sélecteur, aucun téléchargement ; [c] `close()` qui lève : échec, fichier reçu gardé, fichier
  vide retiré ; [d] copie relue différente et non vide : « ne l'utilisez pas », copie gardée ;
  [e] page masquée puis gelée pendant `close()`, fichier resté vide : échec « interrompu »,
  fichier vide retiré ; [f] `close()` qui n'aboutit jamais, page masquée puis revenue : échec
  déclaré après le délai réel de 10 s, fichier vide signalé, puis nouvelle tentative réussie ;
  [g] aboutissement après l'échec déclaré : relu, annoncé réussi alors ; [h] `close()` bloqué
  page visible : échec après le délai de blocage (raccourci pour l'essai) ; [i] double clic en
  téléchargement : un seul téléchargement ; [j] appareil mobile simulé (`userAgentData.mobile` seul,
  plateforme non Android, DevTools), [m] tablette Android simulée (`platform` Android, `mobile` faux, pointeur fin) et
  [k] écran tactile seul simulé (émulation du toucher), attribut `save` absent :
  téléchargement écrit sous le nom assaini, SHA-256 égal, sélecteur jamais ouvert, message
  « ne peut pas savoir si le téléchargement a abouti » ; diagnostic des enregistrements sans nom
  ni empreinte ; [l] clic sur « Enregistrer » puis 6 s sans aucun geste : copie relue
  égale, aucun appel refusé faute d'activation, aucun téléchargement (une attente de plus de 5 s
  glissée avant le sélecteur le ferait échouer), puis faux sélecteur appelé sans geste :
  `SecurityError` ; cas de la relecture
  adverse : [R1] sélecteur fermé (rien ne change, aucun téléchargement), [R2] `createWritable()`
  qui lève, [R3] `createWritable()` et `getFile()` qui lèvent `NotAllowedError` (fichier vide
  signalé), [R4] `getFile()` qui lève à la relecture, [R5] `reset()` pendant l'enregistrement
  (aucun écouteur gardé), [R6] élément retiré pendant le sélecteur, [R7] aboutissement tardif
  d'une copie différente (« ne l'utilisez pas »), [R8] fichier de 0 octet, [R9] page masquée trois
  fois, [R10] `pagehide` persistant puis `pageshow`, [R11] téléchargement puis « Recevoir un
  autre fichier » (confirmation douce, adresse `blob:` gardée), [R12] retrait lent (plus de 3 s)
  puis nouvelle tentative sur le même fichier (jamais de réussite annoncée pour une copie
  retirée ensuite) ; [o] fichier remis non vérifié : état d'erreur, propriété `file` nulle. `--seul-enregistrement` limite l'essai au chargement, à la réception, à ces
  enregistrements et aux contrôles de politique, de console et de réseau ;
  **« Arrêter » tenu 100 ms, 20 clics pris sur 20** ; `stop()` puis onglet masqué pendant
  l'ouverture de la caméra (`getUserMedia` retardé de 1,5 s) : piste éteinte aussitôt ; onglet
  masqué ; élément retiré puis réinséré ; trop gros (`max-size`) ; les trois chemins de repli
  forcés jusqu'au fichier ; « Refuser » gardé dans une nouvelle session ; caméra refusée ; Worker
  tué : surveillance, état d'erreur, caméra éteinte ; caméra interdite par `camera=()` ; page comme
  celle du site à 390 px de large : « Arrêter » présent pendant la question, aucun recouvrement de
  boutons.

**SIMULATION** : la fausse caméra et les contrôles sous Node copient les pixels de la trame tels
quels (échelle 1, sans flou, sans bruit, sans perspective). L'onglet masqué pendant l'ouverture
est un événement `visibilitychange` simulé. Les jeux `fast-synth` du rapport de coût ajoutent un
canal optique synthétique non calibré.

**MESURE (calcul, poste, Node)** : durées et mémoire du module sous Node sur le poste de
développement seulement (`research/reports/WEB_reception_cout_wasm.md`) ; ce n'est pas une mesure
physique.

**NOT RUN** : petits contenus, texte et lien avec une vraie caméra ; presse-papiers réel et ouverture d'un
lien dans une fenêtre visible ; lecteur d'écran réel ; l'aperçu en miroir et la qualité de lecture avec une caméra réelle ; un fichier reçu en entier avec une caméra réelle, son SHA-256 relevé et le fichier enregistré contrôlé ; réception sur tout téléphone ; Firefox, Safari, Chrome Android ;
`showSaveFilePicker` réel (le contrôle le simule) ; téléchargement et voie choisie sur un vrai
téléphone ; page réellement gelée ou fermée pendant un enregistrement ; réglages figés de la caméra ;
avertissement de faible résolution (la fausse caméra donne 1080 lignes) ; fichier de plus de
1 Mio dans un navigateur ; clavier réel et lecteur d'écran.

## 7. Essai physique (procédure pour le pilote)

Matériel : le portable (émetteur Web dans Chrome, ou application Windows), un téléphone Android
(Galaxy S24+, Chrome) relié en USB, débogage USB actif. Avec les réglages par défaut, la page en ligne
(https://vorqalux.com/fr/essayer/#recevoir, depuis le 2026-12-28) dispense des étapes 1 et 2.

1. Construire : `bash tools/build-web-rx.sh` ; servir le dossier affiché :
   `python -m http.server 8080 --bind 127.0.0.1 --directory DOSSIER`.
2. Contexte sûr sur le téléphone sans certificat : `adb reverse tcp:8080 tcp:8080`, puis ouvrir
   dans Chrome du téléphone `http://localhost:8080/vorqalux-receiver.html`.
3. Émetteur : sur le portable, l'émetteur Web (`bash tools/build-web.sh`, page
   `vorqalux-sender.html`, sur un autre port) ou l'application Windows ; fichier de 1 Mio d'abord,
   SHA-256 noté.
4. Téléphone : « Ouvrir la caméra », accepter ; copier d'abord le diagnostic AVANT toute
   réception (réglages rendus, capacités, chemin des images) ; viser ; « Recevoir » ; attendre
   « Fichier reçu » ; « Enregistrer » ; comparer le SHA-256 du fichier enregistré à celui noté.
5. Relever par « Diagnostic », puis « Copier le diagnostic » (presse-papiers du téléphone ; aucun
   envoi réseau ; ni nom ni empreinte du fichier, ni identifiant de la caméra) : résolution et
   cadence obtenues de `getUserMedia` (`camera.settings`), capacités et réglages figés ou relâchés
   (`camera.capabilities`, `camera.locks`), chemin des images, conversion et horodatages, images
   reçues, traitées, sautées et perdues avant réception (estimation), durées de décodage
   (médiane, 95e centile, maximum, par étage), durée jusqu'au fichier (`completeS`), mémoire du
   module ; étapes en ms depuis l'ouverture de la caméra (`timelineMs` : `firstDecoded`,
   `firstLock`, `question`, `accept`, `receiving`, `complete`, `fileReady`) ; cadences sur le
   temps caméra allumée (`rates` : images reçues et décodées par seconde) ; enregistrements
   (`saves`, huit derniers : voie, capacités qui l'ont décidée `caps`, résultat `saved`,
   `mismatch`, `failed`, `timeout`, `cancelled`, `requested` pour un téléchargement,
   `saved-late` ; durées `pickerMs` et `ms`, interruption, sort du fichier vide `emptyFile`).
   Copier le diagnostic APRÈS l'enregistrement pour avoir `saves`.
6. Réglages figés : caméra ouverte tournée vers la table 3 s, PUIS viser l'écran ; comparer avec
   une ouverture faite en visant déjà l'écran (même fichier, même distance).
7. Recommencer avec `resolution` 1080 et 720 (attribut, page de démonstration modifiée à la main
   ou console) pour comparer ; distance, éclairage et écran notés à la main.
8. Arrêts : « Arrêter », bouton Accueil juste après « Ouvrir la caméra », changement
   d'application pendant la question, verrouillage de l'écran : le voyant de la caméra doit
   s'éteindre ; « Reprendre » doit poursuivre le même fichier.
9. Enregistrement (à refaire après l'essai du 2026-12-17 : fichier enregistré de 0 octet).
   Téléphone, attribut `save` absent : « Enregistrer » n'ouvre AUCUN sélecteur ; Chrome annonce
   le téléchargement ; la page dit « Enregistrement demandé au navigateur, qui télécharge le
   fichier. Cette page ne peut pas savoir si le téléchargement a abouti : vérifiez le fichier
   dans vos téléchargements. » ; quitter Chrome aussitôt 30 s, revenir : le fichier est dans
   Téléchargements à la bonne taille, `adb shell sha256sum /sdcard/Download/NOM` égal à celui
   noté ; deux touchers rapides ne donnent qu'un téléchargement ; « Recevoir un autre fichier »
   demande alors « Le téléchargement a été demandé, mais cette page ne peut pas savoir s'il a
   abouti… » avec les boutons « Enregistrer » et « Recevoir un autre fichier ». Sélecteur sur le
   téléphone (`save="picker"` posé par `chrome://inspect`) : après le choix du dossier, « Enregistrement
   en cours… » et « Gardez cette page ouverte… », bouton grisé, puis « Fichier enregistré et
   relu : identique. » ; recommencer en quittant Chrome dès le retour du sélecteur : au retour,
   réussite relue, ou au plus 10 s après « L'enregistrement a été interrompu… réessayez »
   (avec, si un fichier vide n'a pu être retiré, « Un fichier vide portant ce nom a pu
   rester… ») et « Enregistrer » de nouveau actif ; jamais de réussite annoncée pour un fichier
   de 0 octet. Ordinateur (Chrome ou Edge) : la fenêtre « Enregistrer sous » de Windows avec le
   nom assaini ; Annuler ne change rien ; après le choix, « Fichier enregistré et relu :
   identique. », `certutil -hashfile NOM SHA256` égal. Copier le diagnostic après chaque
   enregistrement : `saves` (voie, `caps`, résultat).

10. Petits contenus, texte et lien (jamais essayés sur un appareil) : envoyer un fichier de 10 Kio,
    un texte partagé et un lien partagé depuis l'application Android (`partage.txt`). Attendu : fin
    presque aussitôt après « Recevoir » ; « Texte reçu », « Copier » puis coller ailleurs, identique ;
    « Lien reçu », site en minuscules, rien avant l'appui, « Ouvrir le lien » ouvre un seul onglet à
    cette adresse ; « Enregistrer » écrit toujours le fichier `.txt`.

Webcam d'ordinateur : le diagnostic dit aussi, depuis le 2026-12-30, ce qui limite la réception.

- `receiver.states.by_type` : par type d'état, états décodés, blocs annoncés, lus, perdus par cause
  (`not_converged`, `crc`, `erased`), états sautés (`ldpc_skipped`, `front_skipped`), images employées
  (`frames`), et `reference_error`, part des cellules connues d'avance lues de travers (0 : image parfaite ;
  0,5 : hasard) ;
- `receiver.states.seen` et `span` : états vus et états émis pendant ce temps ;
- `receiver.signal` : taille de la trame émise (`screen`), pixels de caméra par pixel d'écran (`scale`),
  part des rangées qui ne mêlent pas deux états (`clean_rows` ; basse : pose trop longue) ;
- `frames` : images sautées par cause, images parties après une attente, et luminance au centre de l'image,
  `luma10_50_90` (valeurs sous lesquelles tombent 10, 50 et 90 % des points). SIMULATION : le type robuste se
  lit tant que 90 % et 10 % s'écartent d'au moins 10 ; moins d'écart près du maximum, image trop claire, près de
  zéro, trop sombre. La part de points saturés ne dirait rien : 40 % sur une image parfaite ;
- `camera.locks` : réglages voulus (`webcam`), trouvés à l'ouverture (`before`), à rendre (`origin`), état de la
  mémoire (`memory`), rendus ou non (`restored`), et journal des demandes avec la valeur lue. Le diagnostic reste
  lisible et copiable après « Arrêter » : le copier alors, le rétablissement y est ;
- `samples` : une ligne toutes les 5 s. Valeurs cumulées, sauf la luminance, la pose, le gain et les six dernières
  colonnes. Quatre moyennes depuis la ligne d'avant (après 200 s, une ligne sur deux est jetée, les moyennes couvrent l'intervalle entier) : `échelle` (pixels de caméra par pixel d'écran), `erreur_réf` (cellules
  de référence du type robuste lues de travers), `propres` (rangées sans mélange), `résidu` (écart géométrique, pixels). Puis ce que la personne
  a vu : `lecture`, le niveau affiché à cet instant (`good`, `fair`, `poor`, `near`, `far`, `still`, `lost`, ou `-` si la ligne est vide ou cachée), et
  `conseils_parus`, les conseils parus depuis la ligne d'avant (`near` : « Éloignez », `far` : « Rapprochez »).

## 8. Extraits d'intégration (page « SDK » du site)

Les extraits ne contiennent ni script ni style en ligne : ils fonctionnent sous la politique de
sécurité du site. Le code qui écoute les événements va dans un fichier de script du site.

### English

```html
<!-- Serve the four files of the distribution folder as-is under /demo/ (same origin, HTTPS).
     The page must allow the camera for itself (Permissions-Policy: camera=(self)) and refuse
     to be framed by other sites (Content-Security-Policy: frame-ancestors 'none'). -->
<script type="module" src="/demo/vorqalux-receiver.js"></script>
<script type="module" src="/js/receive.js"></script>
<vorqalux-receiver lang="en"></vorqalux-receiver>
```

```js
// /js/receive.js
const receiver = document.querySelector("vorqalux-receiver");
receiver.addEventListener("vorqalux-file", (e) => console.log("received", e.detail.name, e.detail.sha256));
receiver.addEventListener("vorqalux-error", (e) => console.log("error:", e.detail.where, e.detail.message));
```

The visitor opens the camera with a click and points it at the sending screen. Decoding runs in
this browser, in WebAssembly: no image and no byte of the file leaves the device. The file is
written only after the visitor accepts it, then checked against its SHA-256. A received text or
link is shown as such; nothing is copied or opened without a click. Same format as the
VORQALUX Android app and web sender; 32 MiB at most.

### Français

```html
<!-- Servir tels quels les quatre fichiers du dossier de distribution sous /demo/ (même origine,
     HTTPS). La page doit autoriser la caméra pour elle-même (Permissions-Policy: camera=(self))
     et refuser d'être encadrée par d'autres sites (Content-Security-Policy: frame-ancestors 'none'). -->
<script type="module" src="/demo/vorqalux-receiver.js"></script>
<script type="module" src="/js/recevoir.js"></script>
<vorqalux-receiver lang="fr"></vorqalux-receiver>
```

```js
// /js/recevoir.js
const recepteur = document.querySelector("vorqalux-receiver");
recepteur.addEventListener("vorqalux-file", (e) => console.log("reçu", e.detail.name, e.detail.sha256));
recepteur.addEventListener("vorqalux-error", (e) => console.log("erreur :", e.detail.where, e.detail.message));
```

Le visiteur ouvre la caméra d'un clic et vise l'écran qui émet. Le décodage se fait dans ce
navigateur, en WebAssembly : aucune image ni aucun octet du fichier ne quitte l'appareil. Le
fichier n'est écrit qu'après l'accord du visiteur, puis vérifié par son SHA-256. Un texte ou un lien
reçu est montré comme tel ; rien n'est copié ni ouvert sans un clic. Même format
que l'application Android VORQALUX et l'émetteur Web ; 32 Mio au plus.

## 9. Webcam d'ordinateur : l'essai du 2026-12-30 et ce qu'il a changé

MESURE (une seule prise, Chrome 159 sous Windows, webcam 1920 × 1080 à 30 images/s, version alors en ligne) :
321 symboles réunis sur 11 785 après 40 s de réception, environ 2 Kio/s. Seul le type robuste `c6:0` était
lu : 128 blocs sur 230 ; 0 bloc sur 858 pour les trois types rapides ; 397 images sautées sur 1 447.

- **Limite du signal, inchangée.** Ces nombres de blocs sont ceux d'une trame de la taille 2528 × 1344. Le
  type `c6:0` y porte 5 symboles par état, 6,25 états par seconde : 31 symboles par seconde au plus
  (CALCUL), soit plus de six minutes pour ces 2,9 Mio, même sans aucune perte. Une webcam qui ne lit que ce
  type ne peut pas faire mieux avec le signal publié.
- **Pertes du récepteur Web, corrigées.** Le module sautait aussi les états du type robuste après trois
  échecs, plafonnait son décodage à 20 itérations, et passait une part de son temps sur des types
  illisibles ; la page jetait toute image arrivée pendant un décodage. SIMULATION (webcam synthétique,
  même trame, coûts mesurés sur le poste) : débit 1,2 à 1,8 fois plus élevé selon la netteté, davantage sur une
  bande très étroite à la limite du lisible, rien au-delà ; `research/reports/WEB_reception_cout_wasm.md` § 9.
- **Réglages de capture, alignés sur le récepteur natif** (§ 4) : la page figeait la pose de l'automatisme,
  15,6 ms, et laissait le gain. Effet attendu d'après la séance native du 2026-12-13.

MESURE (second essai, le même jour, une seule prise, version corrigée ; même webcam filmant l'écran d'un téléphone ; fichier de
2,1 Mio) : 1 648 symboles sur 8 762 (18 %) en une minute et demie, essai arrêté avant la fin. Environ 5 Kio/s.
CALCUL : 182 de ces symboles étaient déjà gardés avant l'accord (`symbols_buffered`) ; les 1 466 autres, de 256 octets, sont
arrivés dans les 74,5 s suivantes, soit 4,9 Kio/s. Même calcul le matin : 298 symboles en 40,5 s, 1,8 Kio/s. 12 images sautées sur 2 619 ; 94 % des états robustes décodés (41 % le matin) ; 66 % de leurs
blocs lus (56 % le matin). Le plafond du signal, 7,8 Kio/s pour ce type, laisse au mieux un facteur 1,6. Fichier, distance et tenue
différaient d'un essai à l'autre : le rapport des débits n'est pas l'effet des seules corrections.
