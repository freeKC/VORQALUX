# Web

Avec l'élément `<vorqalux-sender>`, une page web envoie un fichier choisi par le visiteur vers un
téléphone équipé de VORQALUX : quatre fichiers statiques à servir, deux balises dans la page, rien
côté serveur. L'élément est dans la ligne principale du dépôt depuis le 2026-12-16 (`web/sender/`,
module construit depuis `crates/web-tx`). La réception dans un navigateur est un prototype
expérimental, en ligne sur la page Essayer de vorqalux.com depuis le 2026-12-28.

[Vue d'ensemble](index.md) · [Rust](rust.md) · [C et C++](c-cpp.md) · [Android](android.md) · Web ·
[Autres plateformes](other-platforms.md) · [Protocole](protocol.md) · [Référence](reference.md)

## Statut

L'émission est expérimentale, comme le format qu'elle envoie. Le 2026-12-16, l'élément a été
essayé face à un vrai téléphone : Chrome 159 sur un portable (dalle 3200 × 2000 à 120 Hz),
Galaxy S24+ avec l'application VORQALUX 0.3.1, tenu à la main. Des fichiers de 600 Kio et 8 Mio
sont arrivés avec le bon SHA-256 depuis une fenêtre ; après les corrections de la relecture, un
fichier de 1 Mio est passé en plein écran en moins de 5 secondes, et des appuis juste après un
arrêt n'ont pas relancé le signal. Un seul jeu d'appareils, une exécution chacun. Le compte rendu
est `research/reports/WEB_premiers_essais.md` ; `web/sender/README.md` fait foi pour l'élément.

Version publiée : 0.4.0, depuis le 2026-12-21, toujours expérimentale. Le site vorqalux.com la sert
sous `/demo/`, et son archive `vorqalux-sender-0.4.0.zip` est la release GitHub `web-v0.4.0` du
dépôt public, avec un lien de téléchargement sur https://vorqalux.com/fr/developpeurs/#embed
(447 370 octets, SHA-256 `5be6d20341d22ecd48a918badafb300da9e8900b46e53747806341512897c464`). Les
essais sur téléphone ci-dessus ont été faits avec la version 0.3.0. Avec la 0.4.0, le 2026-12-22, un
Galaxy S24+ tenu à la main (application 0.3.4) a reçu trois fichiers envoyés depuis la page en
ligne, une fois chacun, avec le bon SHA-256 : 4 Mio en « Rapide », 16 Mio après un arrêt puis une
reprise, 4 Mio en « Standard ». La vitesse `webcam` n'a pas encore été reçue depuis un navigateur.

Le récepteur est en ligne sur le site, en prototype expérimental ; il n'a pas d'archive publiée (voir plus bas).
Deux paquets npm, `@vorqalux/tx` 0.4.0 et `@vorqalux/rx` 0.3.0, sont préparés dans le dépôt (`web/npm/`) et
non publiés.

## Le construire

La construction demande la cible Rust `wasm32-unknown-unknown` et Python 3, et elle compile hors
ligne : récupérez d'abord une fois les dépendances.

```sh
rustup target add wasm32-unknown-unknown
cargo fetch
bash tools/build-web.sh
```

Le script affiche le dossier qu'il remplit ; par défaut `<répertoire cible de Cargo>-web-tx/demo`,
soit `target-web-tx/demo` dans un clone neuf, et `--sortie DOSSIER` en choisit un autre. Il y
écrit quatre fichiers à servir tels quels, depuis la même origine que votre page :
`vorqalux-sender.js` (environ 51 Kio), `vorqalux-sender.wasm` (environ 870 Kio), la page de
démonstration `vorqalux-sender.html` et l'avis de licences `vorqalux-sender-notice.txt`. `bash tools/ci.sh --wasm-seul` lance les contrôles
de l'élément (étapes `web_*`) sans le reste de l'intégration.

## Le mettre dans une page

Ces extraits sont recopiés de `web/sender/README.md` § 8 et contrôlés mot pour mot contre lui ;
les tests du projet ne les exécutent pas. Ils ne contiennent ni script ni style en
ligne et fonctionnent donc sous une politique de sécurité stricte : la hauteur va dans votre
feuille de style, les écouteurs dans un module à vous.

<!-- snippet: web/sender/README.md from="<!-- Servir tels quels" to="/js/essayer.js" -->
```html
<!-- Servir tels quels les quatre fichiers du dossier de distribution sous /demo/ (même origine). -->
<vorqalux-sender lang="fr"></vorqalux-sender>
<script type="module" src="/demo/vorqalux-sender.js"></script>
<script type="module" src="/js/essayer.js"></script>
```

<!-- snippet: web/sender/README.md from="/* feuille de style du site */" to="height: 70vh" -->
```css
/* feuille de style du site */
vorqalux-sender { height: 70vh; }
```

<!-- snippet: web/sender/README.md from="// /js/essayer.js" to="await emetteur.prepare(" -->
```js
// /js/essayer.js
const emetteur = document.querySelector("vorqalux-sender");
emetteur.addEventListener("vorqalux-state", (e) => console.log("état :", e.detail.state));
emetteur.addEventListener("vorqalux-ready", (e) => console.log("prêt :", e.detail.sha256));
// Fichier de démonstration facultatif, récupéré par la page elle-même (même origine) :
const res = await fetch("/demo-files/exemple.pdf");
await emetteur.prepare(await res.blob(), "exemple.pdf");
```

Le script doit venir de l'origine de la page : l'élément se relance lui-même en Worker de module
et refuse d'émettre sans. Votre politique de sécurité du contenu doit autoriser
`'wasm-unsafe-eval'` et un Worker de même origine ; aucun en-tête `COOP` ni `COEP` n'est
nécessaire. Servez la page en HTTPS pour que l'élément puisse garder l'écran allumé. Plus
l'élément est grand, plus la trame l'est.

## Ce que fait l'élément

Il émet exactement ce qu'émet l'application Android : du FF1 à types d'états mêlés, avec les
réglages de l'écran « Envoyer » de l'application, les codes LDPC 0 à 3 et 50 ms par état. Avant le
premier état, il mesure la cadence de l'écran (environ une seconde d'écran noir). La trame est
ajustée à l'élément par la même règle que sous Windows et Android, `fit_surface` ; la plus petite
zone acceptée fait 518 × 291 pixels physiques.

Le fichier vient du visiteur (choisi ou déposé) ou de votre script par `prepare(blob, name)`. Il
est limité à 32 Mio, parce qu'il tient tout entier dans la mémoire du module, et il ne quitte
jamais le navigateur. Depuis la version 0.4.0, le bouton « Annuler » pendant la préparation garde
le Worker de l'élément : le fichier suivant peut être préparé sans réseau (essayé hors ligne dans
un navigateur sans tête).

Il n'y a pas de méthode de démarrage, et c'est voulu. Seul un vrai clic du visiteur, sur le bouton
placé sous l'avertissement de scintillement, lance le signal, et ce bouton reste inactif une
seconde après l'apparition de l'avertissement. `stop()`, le bouton d'arrêt, un appui sur le signal,
Échap, la sortie du plein écran, le masquage de l'onglet, la fermeture de la page et le retrait de
l'élément l'arrêtent ; le canvas devient noir dans le gestionnaire de l'événement même.

Après un arrêt, « Recommencer l'envoi » émet le même fichier sous le même manifeste (même
identifiant, même étiquette), avec le compteur qui suit le dernier état montré : le manifeste ne
dépend que de la taille, du SHA-256, de la racine de Merkle et du nom du fichier. Un récepteur qui
garde encore la session de ce fichier peut donc la poursuivre. C'est lu dans le code et couvert
par les essais natifs du module (compteur continué après un arrêt, états d'une reprise identiques
octet pour octet à une émission neuve de l'application Android). Un essai physique l'a vu une
fois, le 2026-12-20 : l'application Android (build de débogage, Galaxy S24+) a poursuivi la
réception d'un fichier de 16 Mio après un arrêt de 12,7 s et la reprise, sans aucun geste, avec
un SHA-256 identique. L'arrêt fait sortir du plein écran : la reprise se fait dans la page. Un
arrêt plus long n'a pas été essayé. Après une erreur, ou une fois l'élément retiré, le fichier
est à choisir de nouveau.

Le champ `restart` de `vorqalux-start` ne couvre qu'une reprise automatique dans un même départ
(changement de taille, plein écran et retour, cadence changée) ; il vaut `false` après
« Recommencer l'envoi », comme relevé le 2026-12-20. Pour savoir si un récepteur peut poursuivre,
lisez les champs ajoutés dans la version 0.4.0 : `counterContinued` (`true` dès qu'un état de ce
fichier préparé a été montré, le compteur le suivant alors), `manifestId` (le même à chaque départ
d'un fichier préparé) et `run` (1 au premier départ, 2 après le premier « Recommencer l'envoi »).
En vitesse `webcam`, une reprise, un « Recommencer l'envoi » ou un passage au plein écran (le
bouton « Plein écran » de la barre déclenche une reprise) repart des mêmes symboles que
l'émission précédente (essai natif du module) : un récepteur qui poursuit n'y gagne de nouveaux
symboles qu'au-delà de ce qu'il avait déjà reçu.

Les fichiers `.js` et `.wasm` d'une version vont ensemble : l'élément vérifie la version de
l'interface du module à son chargement (3 en version 0.4.0, 2 en 0.3.0). Avec une paire mélangée,
par exemple un `.wasm` resté en cache, aucun fichier ne peut être préparé et la page reçoit
`vorqalux-error` avec `where: "init"` et le message « module : interface 2, 3 attendue ».
Remplacez les deux fichiers ensemble.

Attributs : `lang` (`fr`, `en`, `auto`), `src` (un fichier proposé par votre site, téléchargé
seulement au clic), `name`, `speed`, `no-fullscreen`, `fill`. `speed` coche une vitesse d'avance :
`standard` (le défaut), `fast` ou, depuis la version 0.4.0, `webcam`, qui ajoute un troisième
choix pour une webcam d'ordinateur (programme `c6:0x16`, celui que l'application Android a émis
vers la webcam d'un portable le 2026-12-13) ; le visiteur peut toujours en choisir une autre.
Aucune webcam n'a reçu cette vitesse depuis un navigateur : elle n'est pas essayée, et aucun débit
n'en est donné. Dans une petite zone, la règle d'ajustement commune remplacerait `c6:0` par des
cellules de 2 pixels, que la webcam de cette séance ne lisait pas : l'élément refuse alors la
vitesse `webcam`. Dans le panneau « prêt », il le dit et garde les boutons de départ inactifs tant
que le plan du cadre (ou du plein écran, pour le bouton de plein écran) est refusé. Si la zone
rétrécit entre l'affichage du panneau et le clic, le départ est refusé après le court écran noir
de mesure de la cadence, avant tout état, avec `vorqalux-error` (`where: "webcam-zone"`) et sans
`vorqalux-stop`, retour au panneau « prêt », fichier gardé ; une reprise automatique d'une
émission en cours dans une telle zone l'arrête, avec les deux événements. Quand `c6:0` tient à
un module réduit, le panneau dit « Pour une webcam, passez en plein écran. » au lieu de « Plus
rapide en plein écran. ». En plein écran à 100 %,
1280 × 720 est refusé, de 1280 × 800 à 1680 × 1050 la trame est `c6:0` à un module réduit (7 à
10, jamais filmé par une webcam), et à partir de 1920 × 1080, `c6:0` au module 20 (tableau dans
`web/sender/README.md`). Une application qui montre déjà la page en
plein écran, dans une vue web embarquée par exemple, peut écrire
`<vorqalux-sender fill no-fullscreen>` : l'élément couvre la fenêtre et n'affiche aucun bouton de
plein écran. Les deux attributs sont dans le code depuis la première version publiée de
l'élément ; aucun n'a été essayé dans une vue web embarquée. La propriété `state` et l'attribut
`data-state` prennent les valeurs `idle`, `reading`, `preparing`, `ready`, `arming`, `sending`,
`suspended`, `stopped`, `error`. Les événements, des `CustomEvent` qui remontent :
`vorqalux-progress`, `vorqalux-ready` (nom, taille, SHA-256, identifiant du manifeste),
`vorqalux-state`, `vorqalux-start`, `vorqalux-lap`, `vorqalux-stop` (avec la raison) et
`vorqalux-error`.

Depuis la version 0.4.0, `vorqalux-lap` part à chaque tour achevé du carrousel, à l'affichage de
l'état qui porte le dernier groupe de symboles du tour. Un tour donne à chaque chunk le quota d'un
chunk entier de 256 Kio, (K + 2) × 1,1 symboles avec K = 1 024, même pour le dernier chunk, plus
court, ou pour le chunk unique d'un petit fichier. Android jusqu'à la 0.3.4, iPhone 0.3.2 et Windows
jusqu'à la 0.3.1 attendent toujours les K symboles du chunk, même pour un petit
fichier : pour eux, rien ne change, et un tour reçu sans perte suffit, avec 10 % de marge. L'application
Windows 0.3.2, l'application Android 0.3.5 et l'application iPhone 0.3.3 peuvent reconstruire un petit fichier plus tôt
(ADR 0022) : vu en simulation, et dans quelques prises par webcam le 2026-12-23
([rapport](../../../research/reports/SEANCE_petits_contenus_2026-12-23.md)) ; sur un téléphone
Android, de petits fichiers ont été reçus ce jour-là, sans mesure d'un gain de temps, ni sur un iPhone depuis. L'émission est la même dans
les deux cas. Son champ `laps`, comme la propriété `laps`, cumule les tours d'un fichier préparé à
travers les arrêts, les reprises et les changements de taille ; un tour interrompu par un arrêt
n'est pas compté. Pour arrêter après un nombre de tours réels plutôt qu'au bout d'un temps,
appelez `stop()` quand `laps` l'atteint. En vitesse `webcam`, un tour qui suit une reprise
n'apporte rien de neuf à un récepteur qui suivait déjà, tant qu'il n'a pas dépassé ce qui avait
été émis avant : `laps` surestime alors le neuf. Aux autres vitesses, les symboles émis après une
reprise sont neufs, jusqu'au rebouclage de la suite des tours au bout d'une longue émission
(déduit du code, non essayé). Le compte vient du carrousel lui-même ; le pourcentage de la barre
est une estimation.

Depuis la version 0.4.0, une page hôte peut donner ses propres textes par `setTexts({ ... })` :
tous les textes de l'élément sauf l'avertissement de scintillement, avec les gabarits `{name}`,
`{max}`, `{n}` et `{pct}` ; `setTexts(null)` revient aux textes de l'élément. L'avertissement
n'est pas remplaçable : il reste en français ou en anglais (en français quand `lang` commence par
`fr`), n'est jamais vide et accompagne chaque bouton de départ, avant chaque départ ;
l'avertissement et les boutons de départ forment un bloc tenu au bas de la partie visible du
panneau ; ses boutons font au moins 44 pixels de haut, et ne deviennent compacts que si le bloc
ne tiendrait pas autrement, si bien qu'il tient dans un élément de 240 pixels de haut dès 280
pixels de large avec les libellés les plus longs acceptés ; un clic est refusé si l'avertissement n'est pas
entièrement visible, avec un message dans le panneau et `vorqalux-error`
(`where: "warning-hidden"`). `setTexts` lève
une erreur, sans rien appliquer, pour la clé `warn`, une clé inconnue, un texte vide, un texte
plus long que la borne de sa famille de clés (40 caractères pour les libellés de bouton, 200 pour
les messages) ou un caractère de contrôle ou de sens d'écriture. La liste des clés et des bornes
est dans `web/sender/README.md`.

## Navigateurs

Chrome 159 et Edge 160 ont passé les contrôles automatiques sans fenêtre ; Chrome 159 a fait les
essais physiques. Firefox, Safari et les navigateurs mobiles n'ont pas été essayés. Les fonctions
de navigateur dont l'élément a besoin sont listées dans `web/sender/README.md` ; les versions
minimales des navigateurs ne sont pas établies. L'élément exige un Worker de module, sans repli ;
une construction pour moteurs anciens, comme le navigateur d'un téléviseur, est reportée, faute
d'un tel appareil pour l'essayer.

Certains navigateurs brident `requestAnimationFrame` ; une source tierce dit que Safari reste à
60 Hz sur un écran à 120 Hz. L'élément mesure la cadence, ne saute jamais un état et compte ceux
qu'il a dû prolonger. Si le navigateur met l'élément à l'échelle (zoom à deux doigts,
transformation CSS), l'envoi se suspend jusqu'au retour de pixels exacts. Safari ne donne pas la
taille exacte d'un élément en pixels de l'appareil : il n'émet que si la taille calculée tombe
juste. Sur iPhone, un élément ne peut pas passer en plein écran. Écrans à large gamut, HDR ou mode
nuit peuvent changer les niveaux de gris ; personne ne l'a vérifié.

## Recevoir dans un navigateur

Un prototype expérimental est dans le dépôt : l'élément `<vorqalux-receiver>` (`web/receiver/`)
et son module WebAssembly (`crates/web-rx`). Depuis le 2026-12-28, il est en ligne sur
https://vorqalux.com/fr/essayer/#recevoir, et là seulement. Il lit la caméra par
`getUserMedia`, décode dans un Worker et demande l'accord avant d'écrire le fichier. Il reçoit de bout en bout dans un Chrome
sans tête avec une fausse caméra (TEST). Sous Node, sur le poste de développement, une image
3840 × 2160 coûte de 60 à 93 ms de calcul ; sur un téléphone, rien n'est mesuré. L'enregistrement
du fichier reçu a été corrigé le 2026-12-18 ; aucune réception complète avec une vraie caméra n'a été contrôlée depuis. Le 2027-01-01,
l'opérateur en a annoncé une, d'un fichier de 1 Mio émis par l'écran d'un téléphone, dans un navigateur sur un PC avec sa webcam :
aucun journal, SHA-256 non relevé, enregistrement du fichier non vérifié. Le 2026-12-30, avec la webcam 1080p d'un PC filmant l'écran d'un téléphone, il a reçu à environ
5 Kio/s (MESURE, une prise : 1 466 symboles de 256 octets en 74,5 s après l'accord, 18 % d'un fichier de 2,1 Mio en une minute et
demie, essai arrêté avant la fin) ; la version du matin recevait à environ 2 Kio/s. Sur l'aperçu, une ligne
dit si la lecture est bonne, moyenne ou mauvaise ; l'aperçu d'une caméra tournée vers la personne est en miroir. Le
composant demande Chrome ou Edge 96, Firefox 114, Safari 16.4 au moins. Avec une webcam d'ordinateur, il change
la pose et le gain, en garde les valeurs d'origine dans le stockage local du site et les rend.

Depuis le 2026-12-23, le prototype suit les applications sur deux points, essayés seulement dans un
Chrome sans tête avec une fausse caméra (TEST), sur aucun appareil. Un petit fichier est reconstruit
sans attendre un chunk entier ([ADR 0022](../../adr/0022-petits-contenus-bourrage-connu.md)). Un texte
ou un lien reçu est montré comme tel, reconnu par la même règle du cœur que sous Android et Windows
([ADR 0019](../../adr/0019-textes-et-liens-partages.md)) : « Copier », ou « Ouvrir le lien » dans un
nouvel onglet, sur un clic seulement ; le fichier reste enregistrable. L'interface du module, passée à 2 ce
jour-là, est la 3 depuis le 2026-12-28 : le `.js` et le `.wasm` se remplacent ensemble ;
attributs et événements ne changent pas.

`web/receiver/README.md` fait foi pour le prototype.

Le module de réception emploie les couches de décodage, pas la crate `vorqalux-rx`, qui ne compile
pas en WebAssembly telle quelle. L'essai sous Node `crates/wasm-smoke` reconstruit toujours un
fichier de 30 000 octets à partir d'images FF1, en mémoire et sans caméra.
