# `vorqalux-sender` : émetteur VORQALUX dans le navigateur (EXPÉRIMENTAL)

Paquet Web d'émission (backlog IND-I3-02, démonstrateur IND-I3-04, part WebAssembly de
IND-I2-11). Une page prend un fichier choisi par le visiteur et l'émet en lumière sur un
`<canvas>`, sans serveur de traitement : l'application Android VORQALUX (bouton « Recevoir »,
réglages par défaut) doit pouvoir le recevoir. Rien ne quitte le navigateur : le fichier n'est
envoyé nulle part, aucun canal retour, aucune requête réseau après le chargement de la page.

**Statut** : prototype de recherche. Le format émis est EXPÉRIMENTAL (voir § 4). Deux réceptions
réussies sur un téléphone, dans une seule configuration (MESURE du 2026-12-16, § 6) ; tout le
reste de l'essai physique est NOT RUN (§ 7).

## 1. Contenu

| Fichier (dépôt) | Rôle |
|---|---|
| `web/sender/vorqalux-sender.js` | composant `<vorqalux-sender>` ; module ES sans dépendance, qui sert aussi de Worker |
| `web/sender/vorqalux-sender.html` | page de démonstration (12 lignes, sans script, style ni image en ligne) |
| `crates/web-tx/` | module WebAssembly d'émission (Rust, hors workspace, sans wasm-bindgen) |
| `tools/build-web.sh` | construction du dossier de distribution en une commande |
| `tools/web_notice.py` | fichier de licence et d'avis du dossier de distribution |
| `tools/web_tx.mjs` | contrôles sous Node (trames, protocole du Worker, présentation, aller-retour) |
| `tools/web_page.mjs` | page dans un navigateur sans tête (aucune fenêtre), sous la politique de sécurité du site : chargement, préparation, dépôt, démarrage par clics approuvés, double appui, arrêts |

Construction : `bash tools/build-web.sh [--sortie DOSSIER]` (Git Bash, racine du dépôt ;
`CARGO_TARGET_DIR` de l'environnement, dossier par défaut `${CARGO_TARGET_DIR}-web-tx/demo`). Le
dossier produit contient exactement quatre fichiers, tous préfixés `vorqalux-sender` (le site
fusionne sous `/demo/` ce dossier et celui du récepteur Web, et s'arrête si deux fichiers de même
nom diffèrent) :

| Fichier | Taille (2026-12-16) |
|---|---|
| `vorqalux-sender.js` | environ 51 Kio |
| `vorqalux-sender.wasm` | 891 147 octets |
| `vorqalux-sender.html` | 344 octets |
| `vorqalux-sender-notice.txt` | licence du projet (Apache-2.0) et avis des 25 composants tiers liés au module |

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
- l'élément a besoin d'une hauteur, donnée par la feuille de style du site (`min-height: 320px`
  par défaut) ; plus il est grand, plus la trame est grande. En émission, il demande le plein
  écran (sauf `no-fullscreen`).

**Politique de sécurité du contenu.** Le composant fonctionne sous celle que sert le site
(chaîne exacte transmise par le lot site le 2026-12-16 ; en-tête HTTP, la balise meta étant la
même sans `frame-ancestors`) : `default-src 'self'; script-src 'self' 'wasm-unsafe-eval';
style-src 'self'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; worker-src
'self' blob:; media-src 'self' blob:; manifest-src 'self'; object-src 'none'; base-uri 'none';
form-action 'none'; frame-ancestors 'none'`, et sous son résumé plus court (`default-src 'self';
script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:;
frame-ancestors 'none'`) : contrôlé sans tête, aucune violation (§ 6). Il n'emploie ni `eval`, ni `new Function`, ni script, style, attribut `style`
ou image en ligne, ni gestionnaire écrit dans du HTML : style par feuille construite
(`adoptedStyleSheets`), taille du canvas par le CSSOM. Ses seuls besoins : `'wasm-unsafe-eval'`,
le Worker de module à la même origine (`worker-src`, ou à défaut `script-src 'self'`), et
`connect-src 'self'` (ou `default-src 'self'`) pour charger le `.wasm`. Sans feuilles construites
(Safari antérieur à 16.4), un élément `<style>` est essayé, refusé par cette politique : le
composant y est sans mise en forme, le canvas garde sa taille (NOT RUN dans un tel navigateur).

**Le fichier ne quitte pas le navigateur.** Le composant ne fait que trois sortes de requêtes :
le module `.wasm` et son propre script (Worker) au chargement, et le fichier de l'attribut `src`
au clic sur son bouton. Le contenu d'un fichier choisi, déposé ou passé par `prepare` va au
Worker du composant (même page) et nulle part ailleurs : aucun `fetch`, aucun envoi (contrôlé :
aucune requête vers le serveur pendant la préparation, les émissions et les arrêts, réseau coupé ;
aucune violation de `connect-src`).

**Fichier fourni par la page** (« fichier de démonstration » du site) : la page le récupère elle-même
(`fetch` de même origine) et le passe par `prepare(blob, name)` ; le visiteur peut aussi en choisir
ou en déposer un. Exemple (script du site, fichier séparé) :

```js
const res = await fetch("/demo-files/exemple.pdf");
await document.querySelector("vorqalux-sender").prepare(await res.blob(), "exemple.pdf");
```

`prepare` n'affiche aucun signal ; le démarrage reste un geste du visiteur sous l'avertissement.

### Attributs

| Attribut | Valeurs | Effet |
|---|---|---|
| `lang` | `fr`, `en`, `auto` | langue des textes ; absent : `lang` du document, puis langue du navigateur ; `auto` : langue du navigateur ; tout ce qui ne commence pas par `fr` donne l'anglais |
| `src` | URL | fichier proposé par le site (bouton « Envoyer « nom » ») ; lu par `fetch` seulement au clic, soumis à CORS |
| `name` | texte | nom annoncé pour `src` (défaut : dernier segment de l'URL) |
| `no-fullscreen` | présent ou absent | émettre dans la page, sans demander le plein écran (même effet si l'adresse de la page finit par `#fenetre` ou `#window`) |
| `fill` | présent ou absent | l'élément couvre toute la fenêtre (`position: fixed`) : page de démonstration |

**État** : attribut `data-state` posé par l'élément, propriété `state`, et événement
`vorqalux-state` à chaque changement. Pour une page qui affiche « prêt », « en cours », « arrêté » :

| État | Sens | Affichage proposé |
|---|---|---|
| `idle` | aucun fichier | « choisissez un fichier » |
| `reading`, `preparing` | lecture, empreintes | « préparation » |
| `ready` | fichier préparé, avertissement affiché, rien n'est émis | « prêt » |
| `arming` | mesure de la cadence (écran noir) | « en cours » |
| `sending` | émission | « en cours » |
| `suspended` | émission interrompue : changement de taille, zone trop petite, pixels inexacts, cadence changée (reprise automatique) | « en pause » |
| `stopped` | arrêté (raison dans `vorqalux-stop`) | « arrêté » |
| `error` | erreur (détail dans `vorqalux-error`) ; fichier à choisir de nouveau | « erreur » |

### Méthodes

- `prepare(blob, name)` : prépare un `File` ou un `Blob` (lecture, empreintes, manifeste) ;
  n'affiche aucun signal. Deux appels rapprochés : seul le dernier compte (chaque préparation
  porte un numéro). Nom tronqué à 128 octets UTF-8 (limite du manifeste).
- `stop()` : arrêt immédiat (sans effet hors émission).

Il n'existe volontairement **aucune** méthode de démarrage. L'émission ne commence que par un clic
réel (`isTrusted`) sur le bouton placé sous l'avertissement de scintillement, ce bouton n'étant
actif qu'une seconde après l'affichage de l'avertissement et l'appui devant commencer après son
activation. Après tout arrêt, le panneau ne montre pas de bouton de démarrage : il faut
« Envoyer de nouveau » (actif après 1,5 s, placé en haut à gauche, loin du doigt qui vient
d'arrêter), qui présente de nouveau l'avertissement et son bouton (actif après 1 s).

### Événements

Tous `CustomEvent`, `bubbles` et `composed`, détail dans `event.detail`.

| Événement | Quand | Détail |
|---|---|---|
| `vorqalux-progress` | lecture puis préparation du fichier | `phase` (`read`, `prepare`), `done`, `total` (octets) |
| `vorqalux-ready` | fichier préparé | `name`, `size`, `sha256`, `manifestId`, `chunks`, `prepareMs` |
| `vorqalux-state` | à chaque changement d'état | `state`, `previous` |
| `vorqalux-start` | premier état MONTRÉ, au démarrage et à chaque reprise (changement de taille, cadence) | `restart`, `frameWidth`, `frameHeight`, `zoneWidth`, `zoneHeight` (pixels physiques), `module`, `program`, `level` (`requested`, `reduced`, `fallback`), `hz` (cadence mesurée), `hold`, `stateMs`, `netKiBs` et `minSeconds` (CALCULÉS), `initialCounter`, `exactPixels`, `experimental` |
| `vorqalux-stop` | arrêt | `reason` (`button`, `pointer`, `escape`, `hidden`, `pagehide`, `fullscreen-exit`, `removed`, `new-file`, `api`, `error`), `statesShown`, `statesProlonged`, `seconds`, `hz` |
| `vorqalux-error` | erreur | `where` (`init`, `read`, `prepare`, `fit`, `start`, `render`, `worker`, `canvas`, `calibration`), `message` |

### Tailles

- fichier : 32 Mio au plus (refus avant lecture au-delà, et vide refusé). Raison : le fichier
  entier vit dans la mémoire du module, et la durée : au débit NET CALCULÉ d'une trame
  1904 × 1064 à 20 états par seconde (164 Kio/s), un tour de 32 Mio dure environ 3 minutes 20 ;
  dans une trame 1264 × 704 (114 Kio/s), environ 4 minutes 45, sans compter les pertes réelles
  (débits jamais mesurés depuis un navigateur). Mémoire du module MESURÉE sous Node : 37 Mio pour
  un fichier de 4 Mo, 151 Mio pour 32 Mio (trame 1904 × 1064) ;
- zone d'émission : la surface du canvas en pixels PHYSIQUES moins 8 pixels de chaque côté (la
  marge de l'application Android) ; la trame est décidée par la règle partagée `fit_surface` :
  plus petite surface acceptée 518 × 291 (au-dessous : envoi suspendu, « agrandissez la
  fenêtre »), plus grande 8192 × 8192 (trame ramenée à 5120 × 2880 si besoin). Le panneau
  « prêt » montre la trame prévue dans la zone (taille, module, programme, « réduit » si des
  types sont retirés), la barre la rappelle pendant l'émission.

### Navigateurs

Fonctions employées : modules ES, Workers de type module, WebAssembly, `ResizeObserver` avec la
boîte `device-pixel-content-box`, `requestAnimationFrame`, `putImageData`, `Fullscreen API`,
Wake Lock (facultatif). Disponibilité par navigateur : `docs/product/PLATFORM_INTEGRATION_MATRIX.md`
§ 4.1 (sources de l'éditeur, non vérifiées par nous). Safari n'expose pas
`devicePixelContentBoxSize` : la taille physique y est arrondie depuis la taille CSS × `devicePixelRatio`,
et l'émission n'a lieu que si cette taille tombe juste (sinon : envoi suspendu, « pixels
inexacts ») ; le plein
écran d'un élément n'existe pas sur iPhone (émission dans la page). Essayé : Chrome 159 et
Edge 160 sans tête (un seul moteur, Chromium, aucune fenêtre affichée) ; Chrome 159 en émission réelle,
fenêtre sur la dalle d'un portable vers un téléphone (§ 6). Firefox, Safari et les navigateurs
mobiles : NOT RUN.

## 3. Utilisation (visiteur)

1. « Choisir un fichier » (ou le déposer sur l'élément) : lecture puis préparation, barre de
   progression et bouton « Annuler » ; le SHA-256 du fichier et la trame prévue sont affichés.
2. L'avertissement de scintillement est affiché ; « J'ai compris, démarrer l'envoi », actif après
   une seconde.
3. Plein écran, mesure de la cadence de l'écran (environ 1 s, écran noir), puis émission. La
   barre du haut (hors de la zone du signal) montre le bouton « Arrêter », la trame, le nombre
   d'états montrés, d'états prolongés et la cadence mesurée.
4. Sur le téléphone : VORQALUX, « Recevoir », viser la zone.
5. Arrêt immédiat par : le bouton, un clic ou un appui sur la zone, Échap, la sortie du plein
   écran, le masquage de l'onglet, la fermeture de la page, le retrait de l'élément. L'écran
   redevient noir dans le gestionnaire de l'événement, avant toute autre action. Le panneau
   d'arrêt dit la cause ; reprendre demande deux gestes espacés et présente de nouveau
   l'avertissement (§ 2, Méthodes).
6. Interruptions sans arrêt (état `suspended`, écran noir, reprise automatique) : changement de
   taille de la zone (reprise 400 ms après la fin du geste, cadence remesurée), changement de
   cadence de l'écran de plus de 5 % (fenêtre passée sur un autre écran : nouvelle mesure), mise
   à l'échelle par le navigateur (zoom à deux doigts, transformation CSS d'un ancêtre : reprise
   quand les pixels redeviennent exacts ; le zoom de la page, lui, change la zone en pixels
   physiques et garde des pixels exacts), zone trop petite.

## 4. Ce qui est émis

- **Format** : exactement celui de l'émetteur Android (FF1, session à types mêlés, révision
  FF1-H), sans aucun changement ; marqué EXPÉRIMENTAL comme lui (ADR 0014 § 1). L'en-tête commun
  à l'écran (IND-I3-00, DEC-27) n'existe pas encore et ne bloque pas ce paquet (décision du pilote
  du 2026-12-16).
- **Réglages** : ceux du parcours simple « Envoyer » d'Android (`crates/ffi-tx/src/settings.rs`) :
  programme `c2:3x4,c2:2x3,c4:3x4,c6:0x5`, codes décidés 0 à 3, module demandé 20, ε = 0,10,
  ρ = 0, carrousel continu, compteur initial tiré au hasard (`crypto.getRandomValues`). Le test
  natif `reglages_egaux_a_ceux_d_android` vérifie l'égalité champ par champ.
- **Durée d'un état** : 50 ms en TEMPS. La cadence est MESURÉE sur 60 intervalles de
  `requestAnimationFrame` (même règle que `TxCadence.measure`), la tenue en rafraîchissements
  en découle (`hold_for` d'Android : 3 à 60 Hz, 4 à 75 Hz, 6 à 120 Hz, 8 à 144 Hz) ; l'état
  suivant est montré au premier rappel où la durée est atteinte à une demi-période près. Un état
  n'est jamais sauté : s'il n'est pas prêt, l'état affiché est prolongé (compté).
- **Pixels** : la trame est écrite en RGBA `(l, l, l, 255)` (comme le `Bitmap` Android) par
  `putImageData` à un décalage entier, dans un canvas opaque sRGB dont le tampon a exactement la
  taille physique de l'élément (`devicePixelContentBoxSize`) ; `image-rendering: pixelated` ;
  fond noir autour.
- **Changement de taille** (fenêtre, zoom, rotation, passage en plein écran) : l'image FF1 est
  effacée tout de suite (le tampon du canvas est redimensionné dans le rappel de
  `ResizeObserver`, avant l'affichage : jamais de trame étirée), puis, après 400 ms sans
  changement et une nouvelle mesure de la cadence, l'émission reprend dans la nouvelle zone :
  nouvelle session sur les mêmes octets (même manifeste, même étiquette), compteur qui suit le
  dernier état MONTRÉ (les états préparés d'avance et jamais montrés sont écartés sans trou de
  compteur), comme la fenêtre redimensionnable de l'émetteur Windows. Que le récepteur poursuive
  le même fichier n'est montré qu'en SIMULATION (image directe, § 6, essai (c)) ; à l'écran,
  NOT RUN.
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
- Grandes trames : à 3824 × 2144 (4K), 25 ms de rendu médian par état sous Node sur ce poste, et
  33 Mio copiés par `putImageData` à chaque état : risque d'états prolongés (compteur de la
  barre) ; NOT RUN dans un navigateur.
- Cadence : `requestAnimationFrame` suit l'écran, mais certains navigateurs le brident
  (économie d'énergie, Safari à 60 Hz sur écran 120 Hz selon une source tierce) ; la cadence est
  surveillée par fenêtres de 120 rafraîchissements : un changement de plus de 5 % interrompt et
  remesure (jusqu'à 2 s à l'ancienne tenue, garde de 45 ms).
- Couleurs : canvas sRGB, mais la gestion des couleurs du système (écran large gamme, HDR,
  filtre de lumière bleue, mode nuit) peut changer les niveaux de gris affichés : NON VÉRIFIÉ.
- Préparation : le fichier est lu en entier en mémoire (32 Mio au plus) ; « Annuler » arrête le
  Worker (seul moyen d'interrompre le calcul).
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

## 6. Vérifications (2026-12-16)

TEST logiciel (commandes dans `tools/ci.sh --wasm-seul`, étapes `web_*`) :

- **(a) trames identiques** : `crates/web-tx/tests/natif.rs` relève, par l'émission native du
  téléphone (`vq_ffi_tx::TxEngine`, chemin de l'application Android), les SHA-256 de 116 trames
  RGBA (six zones de 518 × 291 à 3824 × 2144, portrait compris, et un changement de taille dont le
  compteur passe par 2³² − 1) dans `crates/web-tx/attendu.txt` ; le moteur du module compilé en
  natif rend les mêmes ; `node tools/web_tx.mjs controle` vérifie que le module `.wasm` rend
  exactement ces 116 trames, octet pour octet, et que le moteur du Worker du composant
  (`createEngine`) rend les mêmes 16 premières sous contrôle de crédits ;
- **(b) réception** (SIMULATION en image directe) : `node tools/web_tx.mjs aller-retour` écrit 160 trames du module (zone
  1264 × 704 dans une image caméra 1280 × 720, une image par état) en jeu `vqlab-capture-1` ; le
  récepteur natif existant (`vorqalux-lab fast-decode`, hors ligne puis `--realtime`) reconstruit
  le fichier, SHA-256 identique, complet à l'image 83 ;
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
  résumé court du pilote, le `.wasm` sans le type
  `application/wasm`, aux échelles 1, 1,5 et 2, et dans une page comme celles du site (paquet sous
  `/demo/`, élément dans le flux, script en fin de corps) : aucune violation, aucune erreur de
  console ; style appliqué ; moteur dans un Worker ; tampon du canvas à la taille physique ;
  préparation par `prepare()` appelée par la page, réseau coupé ; dépôt d'un fichier ;
  avertissement affiché ; clic programmé refusé ; bouton de démarrage inactif 1 s (clic approuvé
  refusé pendant ce délai) ; démarrage par clic approuvé, trame en niveaux de gris à la taille de
  la zone, marge noire ; **double appui** : arrêt par un appui sur la zone puis trois appuis
  réflexes (au même endroit et sur « Envoyer de nouveau » inactif) : aucun redémarrage ; reprise
  en deux gestes espacés avec l'avertissement de nouveau, appui immédiat sur « démarrer » refusé ;
  arrêt par Échap ; transformation CSS de l'élément : envoi suspendu (« pixels inexacts »), aucun
  état montré, reprise quand elle est retirée, arrêt par le bouton ; **aucune requête vers le
  serveur** pendant les préparations, les émissions et les arrêts ; retrait puis réinsertion :
  retour à l'état initial ; fichier trop gros refusé ; textes français.

Mesures (durées murales du poste de développement, Node 24, mono-fil ; pas une mesure sur
téléphone ni dans un navigateur) : module 890 856 octets, compilé en 2 à 13 ms ; préparation de
300 000 octets en 14 ms, de 4 Mo en 23 ms, de 32 Mio en 173 ms ; reprise après changement de
taille en 22 ms (300 000 octets) ; rendu RGBA par état, médiane (maximum sur 16) : 2,1 ms
(10,2) en 1264 × 704, 5,0 ms (10,8) en 1904 × 1064, 9,2 ms (18,2) en 2544 × 1424, 24,6 ms (39,0)
en 3824 × 2144 ; avec un fichier de 32 Mio, pointes jusqu'à 46 ms (changement de chunk).

SIMULATION : (b) et (c) copient les pixels de la trame tels quels dans l'image caméra (échelle
1, sans flou, sans bruit, sans perspective) ; aucun canal optique n'est validé.

MESURE physique (essais du pilote, 2026-12-16 vers 11 h 10, paquet construit à `ae936f5` ;
rapport `docs/reports/WEB_premiers_essais.md` sur `main`, commit `fc069a9`) : Chrome 159, page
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

NOT RUN : plein écran ; redimensionnement à l'écran pendant une réception ; écran à 60 Hz (ou
autre que 120 Hz) ; autre écran, autre téléphone, autre distance, téléphone sur support ;
Firefox, Safari, navigateurs mobiles ; arrêts par Échap, clic sur la zone et changement
d'onglet à l'écran ; essai physique du paquet à `6c263e9` (feuille de style construite, attribut
`fill`, page sans script en ligne : seulement contrôlé sans tête) ; repli sans Worker dans un
navigateur ; gestion des couleurs (écran large gamme) ; grande trame 4K ; cause des 67 états
jamais vus.

## 7. Essai physique (procédure)

Fait le 2026-12-16 dans une configuration (§ 6 : dans la fenêtre, 120 Hz, Chrome 159, paquet à
`ae936f5`, étapes 1 à 6 et arrêt par le bouton). Depuis, la relecture a changé le démarrage et
l'arrêt (double appui, reprise, pixels inexacts, cadence) : tout est à refaire sur le paquet le
plus récent. Ordre conseillé : (1) étapes 1 à 6 en plein écran (adresse sans `#fenetre`) ;
(2) étape 9, double appui ; (3) étape 8 en entier ; (4) étape 7, redimensionnement pendant une
réception ; (5) étape 10, zoom ; (6) un écran à 60 Hz ; (7) téléphone sur support à distance
mesurée, avec la trace du récepteur (états jamais vus) ; (8) Firefox, puis Safari et un
navigateur mobile.

Matériel : un PC (Windows, Chrome ou Edge), un téléphone Android avec VORQALUX 0.3.1.

1. Construire : `bash tools/build-web.sh` ; le dossier est affiché (par défaut
   `D:/dev/VORQALUX/.target/web-web-tx/demo` si `CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/web`).
2. Servir en local : `python -m http.server 8080 --bind 127.0.0.1 --directory DOSSIER`, puis
   ouvrir `http://127.0.0.1:8080/vorqalux-sender.html` (plein écran) ou
   `http://127.0.0.1:8080/vorqalux-sender.html#fenetre` (dans la
   fenêtre, pour l'essai de redimensionnement).
3. Réglages de l'écran : luminosité au maximum ; mise à l'échelle de Windows et zoom du
   navigateur quelconques (noter les valeurs ; 100 % pour le premier essai) ; éclairage nocturne
   et HDR désactivés ; fréquence de rafraîchissement d'origine (noter la cadence affichée dans la
   barre).
4. Choisir un fichier de 0,3 à 2 Mo, noter son SHA-256 (affiché) ; lire l'avertissement,
   « J'ai compris, démarrer l'envoi ».
5. Téléphone : VORQALUX, « Recevoir », réglages par défaut ; viser l'écran à une distance où
   toute la trame (bord noir compris) tient dans le cadre de visée avec un peu de marge, de
   l'ordre de 40 à 70 cm pour un écran de 24 pouces en plein écran (à ajuster).
6. Observer : progression puis fin sur le téléphone, SHA-256 du fichier reçu égal à celui de la
   page ; durée ; dans la barre du PC, nombre d'états prolongés (attendu proche de 0) et cadence.
7. Redimensionnement (`#fenetre`) : pendant la réception, redimensionner la fenêtre : la zone
   devient noire, reprend 0,4 s après la fin du geste ; le téléphone doit poursuivre le même
   fichier (environ 8 images perdues au changement, constat du récepteur en image directe).
8. Arrêts : vérifier que le bouton, Échap, un clic sur la zone et le changement d'onglet
   arrêtent l'émission aussitôt, et que le panneau d'arrêt en dit la cause.
9. Double appui : pendant l'émission, toucher la zone (arrêt) puis la retoucher aussitôt, deux
   ou trois fois, comme par réflexe, au même endroit puis en haut à gauche : rien ne doit
   redémarrer ; « Envoyer de nouveau » ne répond qu'après 1,5 s et présente de nouveau
   l'avertissement, dont le bouton ne répond qu'après 1 s.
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

The visitor picks or drops a file; it never leaves the browser. Sending starts only after a click
below a flashing-screen warning and stops at once (Stop button, click, Escape, tab hidden).
Experimental format, the same as the VORQALUX Android app; receive it with the app's “Receive”
button. No server, no account, no feedback channel: the sender cannot know whether the file
arrived.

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

Le visiteur choisit ou dépose un fichier, qui ne quitte jamais le navigateur. L'envoi ne démarre
qu'après un clic sous un avertissement d'écran clignotant et s'arrête aussitôt (bouton
« Arrêter », clic, Échap, onglet masqué). Format expérimental, celui de l'application Android
VORQALUX ; on le reçoit avec son bouton « Recevoir ». Ni serveur, ni compte, ni canal retour :
l'émetteur ne peut pas savoir si le fichier est arrivé.
