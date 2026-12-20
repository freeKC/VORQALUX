# Web

Avec l'élément `<vorqalux-sender>`, une page web envoie un fichier choisi par le visiteur vers un
téléphone équipé de VORQALUX : quatre fichiers statiques à servir, deux balises dans la page, rien
côté serveur. L'élément est dans la ligne principale du dépôt depuis le 2026-12-16 (`web/sender/`,
module construit depuis `crates/web-tx`). La réception dans un navigateur n'est qu'un prototype,
non publié.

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

La réception dans un navigateur n'est pas publiée : un prototype est dans le dépôt (voir plus bas).
Les noms de paquets `@vorqalux/tx` et `@vorqalux/rx` sont prévus et non publiés.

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
jamais le navigateur.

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

Attributs : `lang` (`fr`, `en`, `auto`), `src` (un fichier proposé par votre site, téléchargé
seulement au clic), `name`, `no-fullscreen`, `fill`. Une application qui montre déjà la page en
plein écran, dans une vue web embarquée par exemple, peut écrire
`<vorqalux-sender fill no-fullscreen>` : l'élément couvre la fenêtre et n'affiche aucun bouton de
plein écran. Les deux attributs sont dans le code depuis la première version publiée de
l'élément ; aucun n'a été essayé dans une vue web embarquée. La propriété `state` et l'attribut
`data-state` prennent les valeurs `idle`, `reading`, `preparing`, `ready`, `arming`, `sending`,
`suspended`, `stopped`, `error`. Les événements, des `CustomEvent` qui remontent :
`vorqalux-progress`, `vorqalux-ready` (nom, taille, SHA-256, identifiant du manifeste),
`vorqalux-state`, `vorqalux-start`, `vorqalux-stop` (avec la raison) et `vorqalux-error`.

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

Un prototype est dans le dépôt, non publié : l'élément `<vorqalux-receiver>` (`web/receiver/`)
et son module WebAssembly (`crates/web-rx`). Il lit la caméra par `getUserMedia`, décode dans un
Worker et demande l'accord avant d'écrire le fichier. Il reçoit de bout en bout dans un Chrome
sans tête avec une fausse caméra (TEST). Sous Node, sur le poste de développement, une image
3840 × 2160 coûte de 60 à 93 ms de calcul ; sur un téléphone, rien n'est mesuré. L'enregistrement
du fichier reçu a été corrigé le 2026-12-18 et n'a pas été réessayé sur un vrai téléphone.
`web/receiver/README.md` fait foi pour le prototype.

Le module de réception emploie les couches de décodage, pas la crate `vorqalux-rx`, qui ne compile
pas en WebAssembly telle quelle. L'essai sous Node `crates/wasm-smoke` reconstruit toujours un
fichier de 30 000 octets à partir d'images FF1, en mémoire et sans caméra.
