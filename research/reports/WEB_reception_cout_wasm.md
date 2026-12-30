# Réception Web : coût du décodage WebAssembly sur un seul fil (QUAL-WEB-01, moitié calcul)

Lot « réception Web » du 2026-12-16 (branche `lot/web-reception`). Objet : savoir, avant de
construire le composant `<vorqalux-receiver>`, ce que coûte le décodage d'une image de caméra par
le cœur de réception compilé en `wasm32-unknown-unknown`, sur un seul fil, et ce qui tiendra à
30 images par seconde.

Nature des résultats, sans mélange :

- **MESURE (calcul, poste, Node)** : durées et mémoire du module sur le poste de développement,
  sous Node ; ce n'est PAS une mesure physique (aucun téléphone, aucune caméra, aucun navigateur
  réel). Le poste était partagé avec d'autres lots (charge CPU relevée à 24 et 35 %) : les durées
  varient d'une exécution à l'autre (§ 6).
- **SIMULATION** (images) : aucune image de caméra réelle. Deux sources : la caméra synthétique
  `vq-sim` de `vorqalux-lab fast-synth` (perspective, flou, vignetage, bruit, obturateur
  déroulant, non calibrée sur un appareil) et l'« image directe » (trames du module de
  l'émetteur Web copiées telles quelles dans l'image).
- **SIMULATION** (temps réel) : un ordonnancement calculé à partir des coûts mesurés, avec une
  lenteur supposée de l'appareil (HYPOTHÈSE : facteurs 2 et 4).
- **TEST** (navigateur) : le contrôle du paquet dans Chrome sans tête avec une fausse caméra
  (image directe), § 4 bis ; il chronomètre le chemin complet du composant, copie comprise.
- **NOT RUN** : coût sur le Galaxy S24+ ou tout autre téléphone ; caméra réelle dans un navigateur
  (résolution et cadence que rend `getUserMedia`) ; navigateurs autres que Chrome sans tête.

## 1. Ce qui est mesuré

Le module mesuré est celui du lot, `crates/web-rx` (release, `panic = "abort"`, LTO mince),
1 438 120 octets, SHA-256 `8e311aacdd0914b4…`. Il enchaîne, pour chaque image, exactement les
étages du récepteur de l'application Android (session rapide FF1 de `vorqalux-rx`, réglages
égaux champ par champ, test natif `configuration_egale_a_celle_d_android`) :

| Étage | Contenu |
|---|---|
| front | marqueurs, suivi, amorçage, bandeaux, règles, démodulation (`Ff1Front::process`) |
| assemblage | états et époques (`Ff1Assembly::push_frame`) |
| étalonnage | combinaison, étalonnage aveugle, π⁻¹ (`Ff1DecodeStage::prepare`) |
| LDPC | décodage des blocs (`PreparedState::finish_with`) |
| transport | ingestion FF1, consentement, RaptorQ et Merkle (`vq_rx`), complétion |

Le module lit l'horloge de l'hôte (`vorqalux.now_ms`, ici `performance.now()`) entre les étages.
Le temps CPU du processus pendant l'appel est relevé aussi (`process.cpuUsage`) : il ne compte
pas les moments où un autre travail du poste occupe le cœur, mais il est arrondi par Windows à des
pas de 15,6 ms (juste en moyenne, grossier image par image).

Outil : `research/tools/web_rx_mesure.mjs` (Node seul, aucune dépendance). Deux passes par jeu :
toutes les images dans l'ordre (coûts, complétion, mémoire), puis le temps réel simulé : une
image n'est traitée que si la précédente est finie, sinon elle est sautée (jamais mise en file),
comme dans le composant ; coût d'une image = temps CPU mesuré × lenteur.

## 2. Jeux d'images

Émission du parcours simple (application Android, émetteur Web) : programme
`c2:3x4,c2:2x3,c4:3x4,c6:0x5`, module 20, 50 ms par état (tenue 6 à 120 Hz), fichier de 1 Mio.

| Jeu | Source | Image | Écran vu |
|---|---|---|---|
| `a720`, `a1080`, `a2160` | `fast-synth` (SIMULATION vq-sim), 30 i/s, 30 s, 30 s et 20 s filmées | 1280 × 720, 1920 × 1080, 3840 × 2160 | trame 3174 × 1590 (la fenêtre du premier essai physique de l'émetteur Web, `WEB_premiers_essais.md`), même cadrage aux trois résolutions : 0,349, 0,5235 et 1,047 pixel capteur par pixel écran ; lacet 3°, tangage −2°, flou σ = 1 pixel capteur, pose 8 ms |
| `directe-*` | module de l'émetteur Web (crates/web-tx, branche de l'émetteur Web), image directe, 30 i/s, 40 s | 1280 × 720, 1920 × 1080, 3840 × 2160 | zone = image moins 8 pixels de chaque côté : trames 1264 × 704 (M 7, programme réduit `c2:3x4,c2:2x3,c4:3x9`), 1904 × 1064 et 3824 × 2144 (M 20, programme complet), une image écran = un pixel caméra |

Taille d'une cellule de données dans l'image des jeux `a*` (cellule c2 = 2 pixels écran) :

| Image | c2 | c4 | c6 |
|---|---|---|---|
| 1280 × 720 | 0,70 pixel | 1,40 pixel | 2,09 pixels |
| 1920 × 1080 | 1,05 pixel | 2,09 pixels | 3,14 pixels |
| 3840 × 2160 | 2,09 pixels | 4,19 pixels | 6,28 pixels |

## 3. Coût par image (MESURE (calcul, poste, Node), Node 24.11.1, un fil ; images SIMULÉES)

Processeur Intel Core i9-13980HX (le fil de Node peut tomber sur un cœur rapide ou un cœur
économe : non maîtrisé). Durées murales en ms, médiane / 95e centile, sur les images traitées
jusqu'à la complétion (toutes si le fichier n'est pas complet). Exécution du 2026-12-16 vers
12 h 00, module avec la dégradation du fil unique (§ 5).

| Jeu | front | étalonnage | LDPC | transport | total | CPU médian | images ≤ 33,3 ms (CPU) | blocs décodés / tentés |
|---|---|---|---|---|---|---|---|---|
| a720 | 15,7 / 68,1 | 1,7 / 15,0 | 0,0 / 13,2 | 0,0 / 0,1 | 24,9 / 90,1 | 31 | 64 % | 748 / 1 912 |
| a1080 | 27,8 / 64,7 | 2,2 / 15,2 | 0,0 / 28,1 | 0,0 / 0,2 | 42,0 / 94,3 | 47 | 47 % | 858 / 1 467 |
| a2160 | 30,1 / 60,5 | 1,7 / 13,6 | 0,8 / 74,0 | 0,1 / 0,6 | 59,6 / 118,9 | 62 | 32 % | 772 / 772 |
| directe 1280 × 720 | 6,4 / 13,4 | 0,6 / 3,0 | 1,0 / 1,3 | 0,0 / 0,2 | 9,5 / 16,7 | 15 | 100 % | 760 / 760 |
| directe 1920 × 1080 | 10,8 / 22,3 | 0,6 / 4,1 | 0,8 / 1,5 | 0,0 / 0,2 | 15,4 / 25,2 | 16 | 99 % | 769 / 769 |
| directe 3840 × 2160 | 46,8 / 130,4 | 2,8 / 24,3 | 1,0 / 7,6 | 0,1 / 7,0 | 80,7 / 130,4 | 93 | 21 % | 754 / 754 |

Le LDPC médian est nul quand la plupart des images ne closent aucun état (un état dure 50 ms, une
image 33,3 ms) ; la complétion d'un chunk (RaptorQ, 256 Kio) coûte 30 à 50 ms sur une image.
Pointes de front (95e centile) : réamorçage des marqueurs et recalage.

Ce que montrent les blocs décodés : avec ce cadrage, **les cellules de moins d'environ
2 pixels caméra ne se décodent pas**. En 1280 × 720, seuls les états c6 passent ; en
1920 × 1080, c4 et c6 ; en 3840 × 2160, tous les types. Ce n'est pas une question de calcul :
c'est la définition de l'image. SIMULATION seulement (canal vq-sim non calibré).

## 4. Fichier de 1 Mio : complétion (SIMULATION, coûts MESURÉS sur le poste)

Deux exécutions complètes du jeu entier, dans des conditions différentes : la première avec le
module SANS la dégradation du § 5 et le coût d'une image compté en durée murale ; la seconde
avec le module livré (dégradation du § 5) et le coût compté en temps CPU (arrondi par Windows à
15,6 ms près, juste en moyenne). Chaque case donne ce que les exécutions ont rendu, sans en
retenir la plus favorable. « Non » : fichier non complet à la fin du jeu (30 s pour `a720` et
`a1080`, 10 puis 20 s pour `a2160`, 12 puis 40 s pour les jeux directs).

| Jeu | Toutes les images traitées | Temps réel simulé ×1 (ce poste) | ×2 (HYPOTHÈSE) | ×4 (HYPOTHÈSE) |
|---|---|---|---|---|
| a720 | non | non, non | non, non | non, non |
| a1080 | 11,5 s | non ; 19,7 s (et, module livré, durée murale : 29,6 s, non, 28,3 s) | non, non | non, non |
| a2160 | 1,7 s | 5,4 s ; 3,6 s | non (jeu de 10 s) ; 6,6 s | non (jeu de 10 s) ; 12,4 s |
| directe 1280 × 720 | 8,3 s | 8,4 s ; 8,3 s | 9,0 s ; 8,3 s | 16,8 s ; 10,0 s |
| directe 1920 × 1080 | 5,7 s | 6,6 s ; 5,8 s | 13,4 s ; 6,1 s | 19,7 s ; 8,5 s |
| directe 3840 × 2160 | 0,9 s | 5,2 s ; 1,9 s | 21,1 s ; 2,8 s | non ; 5,1 s |

Une seule exécution par condition : l'écart entre les deux colonnes de chaque case (jusqu'à un
facteur 7) est l'ordre de grandeur de l'incertitude, pas une amélioration du module seule.
« Non » en 1280 × 720 : seuls les états c6 portent des données (11 symboles de 256 octets par
état, 5 états sur 16) : il faudrait de l'ordre d'une minute de réception sans perte pour 1 Mio
(CALCUL, non simulé).

Ce que la simulation ne compte PAS : la copie de la `VideoFrame` dans la mémoire du module (sur
téléphone, lecture depuis la mémoire graphique, coût inconnu), la conversion RGBA en luminance des
chemins de repli, `createImageBitmap` et `getImageData` (33 Mio par image en 4K), l'état JSON et
les messages entre fils, l'affichage de l'aperçu. Hypothèses favorables des jeux `a*` : écran qui
remplit 87 % de la largeur, flou σ = 1 pixel, pose de 8 ms, aucune main qui bouge, aucune
exposition automatique, question acceptée dès qu'elle paraît.

## 4 bis. Dans un navigateur (TEST, Chrome 159 sans tête, fausse caméra, image directe)

Contrôle du paquet (`tools/web_rx_page.mjs`), vidéo Y4M 1920 × 1080 à 30 i/s, trame 1904 × 1064
au programme complet (c2, c4 et c6 : chaque type décodé, compté par le module), fichier de
64 Kio, dernière exécution : chemin `MediaStreamTrackProcessor` (VideoFrame I420 copiée dans le
module), décodage médian 14,5 ms (95e centile 42,5) copie comprise, 132 images traitées et 32
sautées sur 164, fichier en 5,5 s. Chemins de repli forcés, même vidéo, jusqu'au fichier :
`requestVideoFrameCallback` puis `ImageBitmap` dans le Worker, 50 images traitées et 68 sautées ;
`requestVideoFrameCallback` puis canvas du fil principal, 46 et 61 ; `requestAnimationFrame` puis
canvas, 52 et 234 (le rappel tourne plus vite que la vidéo). Un seul passage, poste chargé.

## 5. Dégradation propre au fil unique

Première exécution (module sans dégradation, LDPC à 50 itérations) : en 720p et 1080p, un état
c2 indécodable coûte jusqu'à une seconde de LDPC (95e centile du LDPC : 355 ms en 720p, 906 ms en
1080p ; maximum 1,6 s) ; pendant ce temps toutes les images sont sautées, et le temps réel simulé
×1 du jeu 1080p ne finit pas le fichier en 30 s (54 images traitées sur 901). La politique de
saut de `vq-fast`, faite pour un récepteur à plusieurs fils, ne suffit pas : elle reprend chaque
type au plus tard après 2 s, et jamais ne saute un type qui a décodé un bloc depuis 30 s.

Le module ajoute donc deux règles (`Degrade`, `crates/web-rx/src/moteur.rs`), sans effet sur les
données (blocs contrôlés par CRC, chunks par Merkle, fichier par SHA-256) :

1. plafond de 20 itérations LDPC pour chaque état : la règle (3) du pipeline temps réel de
   l'application, appliquée là seulement quand des états attendent (écart à l'application) ;
2. saut du LDPC d'un type après 3 états de suite sans aucun bloc décodé, réessai après 2, 4…
   jusqu'à 64 états du type, et au plus tard après 4 s.

Jeu a1080, temps réel simulé ×1, poste chargé, une exécution par variante : sans dégradation,
non complet en 30 s ; plafond seul, 28,0 s ; saut seul, non complet ; plafond et saut, 29,6 s,
non complet et 28,3 s (trois exécutions, coût d'une image compté en durée murale, sensible à la
charge), puis 19,7 s (coût compté en temps CPU, § 4). Ces nombres ne départagent pas finement
les variantes ; ils montrent qu'aucune ne finit sans le plafond.

Autres écarts du module à l'application, tous sans effet sur les données : tampon des symboles
avant l'accord de 8 Mio (32 sur Android) ; limites du récepteur logique celles de l'application
(`ff1_limits(128)`, depuis la relecture ; le module mesuré ci-dessus employait `ff1_limits(64)`,
sans effet sur ces jeux d'un seul chunk de fenêtre). En image directe aucun état n'échoue : décodage identique à
`Ff1Receiver::push_frame` (test natif `moteur_egal_au_recepteur_hors_ligne`, avec et sans
dégradation).

## 6. Mémoire et variabilité (MESURE (calcul, poste, Node))

Mémoire linéaire du module au plus haut : 31 à 62 Mio pour un fichier de 1 Mio en 720p et 1080p,
68 à 111 Mio en 3840 × 2160 (images de 8 Mio, tampons du front). Fichier de 32 Mio (la taille
maximale du module) en image directe 1920 × 1080, une image par état : 3 700 images, fichier
reconstruit, SHA-256 égal à la source, **mémoire du module 130,9 Mio au plus, stockage en
mémoire 64,9 Mio au plus** (fichier en cours et symboles en attente) ; refait avec le module
d'après la relecture (`ff1_limits(128)`) : 132,4 et 64,9 Mio. Le composant crée une
instance neuve à chaque session : la mémoire d'une session est rendue à la suivante.

Variabilité des durées : le même jeu a1080 a donné un front médian de 13,6 à 37,7 ms selon
l'exécution (sept exécutions), sans changement du front entre elles. Les nombres du § 3 sont ceux
d'une seule exécution complète ; ils situent un ordre de grandeur, pas une performance garantie.

## 7. Conclusions

- **Ce qui tient à 30 images par seconde sur ce poste** (MESURE (calcul, poste, Node), images
  SIMULÉES) : l'image directe en 1280 × 720 et 1920 × 1080 (99 à 100 % des images sous 33,3 ms
  de CPU). Avec le canal optique synthétique, 47 à 64 % seulement en 720p et 1080p
  (réamorçages, états qui échouent). Dans Chrome sans tête (TEST, image directe 1080p), 132
  images sur 164 traitées.
- **Ce qui saute des images** : toute image 3840 × 2160 (60 à 93 ms médians sur ce poste : une
  image sur deux ou trois est traitée ; davantage sur un téléphone, NOT RUN). Le composant ne
  garde jamais de file : il prend l'image la plus récente quand le décodage précédent est fini.
- **La résolution compte plus que la cadence** (SIMULATION) : en 3840 × 2160, 1 Mio en 3,6 à
  5,4 s (×1) et jusqu'à 12,4 s (×4) ; en 1920 × 1080, les états c2 sont perdus, 11,5 s même en
  traitant tout, 19,7 à 29,6 s en temps réel simulé ×1 (une fois non complet en 30 s) ; en
  1280 × 720, presque rien ne passe. Le composant demande donc la plus haute résolution (idéal
  3840 × 2160) et 30 images par seconde, saute ce qu'il ne peut traiter, et prévient le visiteur
  quand la caméra donne moins de 1080 lignes.
- **Pour le pilote** : la résolution réellement rendue par `getUserMedia` sur le S24+ (Chrome)
  décide de tout. Si elle plafonne à 1920 × 1080, le récepteur Web restera un récepteur lent des
  couches robustes (c4 et c6) : à rapprocher le téléphone de l'écran, ou à prévoir un programme
  d'émission plus robuste pour les récepteurs Web (décision de format, hors de ce lot).
- Coût sur téléphone : NOT RUN. Le facteur de lenteur réel du S24+ face à ce poste est inconnu ;
  les colonnes ×2 et ×4 du § 4 ne sont que des hypothèses.

## 8. Reproduire (résultats du 2026-12-16)

```bash
# Module (Git Bash, racine du dépôt) : bash tools/build-web-rx.sh affiche son chemin.
# Jeux synthétiques (vorqalux-lab construit depuis le workspace) :
CLI=…/vorqalux-lab.exe
P="--size 1Mio --width 3174 --height 1590 --module 20 --program c2:3x4,c2:2x3,c4:3x4,c6:0x5 --hold 6 --refresh 120 --json"
$CLI fast-synth --capture a720  $P --sensor 1280x720  --scale 0.349  --seconds 30
$CLI fast-synth --capture a1080 $P --sensor 1920x1080 --scale 0.5235 --seconds 30
$CLI fast-synth --capture a2160 $P --sensor 3840x2160 --scale 1.047  --seconds 20
node research/tools/web_rx_mesure.mjs RX.wasm --tx TX.wasm --lenteur 1,2,4 a720 a1080 a2160
node research/tools/web_rx_mesure.mjs RX.wasm --tx TX.wasm --memoire 33554432 --lenteur 1
```

Depuis le 2026-12-30, le temps réel simulé fait attendre l'image la plus récente, comme le composant ;
`--sans-attente` rejoue la règle d'avant.

Jeux et sorties brutes : hors dépôt (`D:/dev/VORQALUX/work/webrx/`, 5 Go d'images), non archivés.

## 9. Webcam d'ordinateur (2026-12-30)

Origine : premier essai du récepteur en ligne avec une vraie webcam (`web/receiver/README.md` § 9). Une
seule prise. MESURE : 14,3 ms médians par image (95e centile 68,3), 27 % des images sautées, seul `c6:0` lu,
128 blocs sur 230 ; 115 états `c6:0` décodés, quand l'écran en a émis environ 280 pendant ce temps (CALCUL,
à 20 états par seconde).

**Trois défauts du module, un de la page :**

1. Le saut du LDPC (§ 5, règle 2) s'appliquait aussi au type le plus robuste, que la politique de
   `vq-fast` ne saute jamais. Trois états `c6:0` manqués de suite suffisaient à en sauter jusqu'à 64, pendant
   4 s au plus.
2. Le plafond de 20 itérations (§ 5, règle 1) s'appliquait aussi à ce type. SIMULATION, image juste à la
   limite, toutes les images traitées : 80 blocs sur 100 à 20 itérations, 100 sur 100 à 50.
3. Module construit sans instructions SIMD, alors que le LDPC décode 16 blocs à la fois : quatre à cinq fois
   plus lent (part du LDPC, mêmes images : 117 % du temps réel sans, 24 à 26 % avec ; TEST, Node, poste chargé).
4. La page sautait toute image arrivée pendant un décodage, même fini une milliseconde plus tard.

**Corrections** : type le plus robuste jamais sauté, 50 itérations jusqu'à 16 blocs par état ; un état sauté
compte comme un échec pour `vq-fast`, qui évite alors aussi sa démodulation ; réessai d'un type illisible au
plus tard après 16 s (4 s avant), ou dès que l'écran perdu est retrouvé ; module en SIMD 128 bits ; une image,
la plus récente, attend la fin du décodage. Sans dégradation, le décodage reste identique au bit près (corpus
commun, `node tools/web_rx.mjs corpus`).

**SIMULATION** : trame 2528 × 1344, image 1920 × 1080, 0,6 pixel de caméra par pixel d'écran, pose 15,6 ms,
obturateur déroulant 25 ms, 24 s, 720 images. Coût d'une image : durée murale sous Node × 0,4, plus 6,6 ms de
copie, facteur choisi pour retrouver les durées de l'essai (médiane 14 à 16 ms, 95e centile 66 à 81 ms sur
l'image limite). Trois passes pour la première ligne, deux pour les autres : la troisième, faite sur un poste
surchargé (coûts cinq à dix fois plus élevés), est écartée. Plafond du signal : 31,3 symboles par seconde.

| Module et page | Image nette (flou σ 2,0) | Image limite (flou σ 2,78) |
|---|---|---|
| en ligne le 2026-12-28 | 28,0 à 29,0 symboles/s ; 101 à 139 images sautées | 0,4 à 0,7 ; 108 à 167 |
| même code, SIMD | 31,1 à 31,3 ; 16 à 56 | 0,6 à 1,5 ; 40 à 54 |
| corrigé, sans attente | 31,3 ; 4 à 21 | 26,5 à 26,7 ; 66 à 76 |
| corrigé | 31,3 ; 0 | 27,2 ; 1 |

Appareil plus lent (HYPOTHÈSE, une passe) : à coût 2,5 fois plus élevé, l'image nette passe de 21,7 à
31,3 symboles par seconde et l'image limite de 0,9 à 24,3 ; à coût cinq fois plus élevé, de 11,3 à 28,6, et de
rien à 12,1.

**Balayage du flou** (relecture adverse du 2026-12-30, même trame, même facteur, 12 s, une passe), symboles par
seconde :

| Flou σ | En ligne le 2026-12-28 | Corrigé | Rapport |
|---|---:|---:|---:|
| 2,4 | 27,2 | 31,3 | 1,2 |
| 2,6 | 24,1 | 31,3 | 1,3 |
| 2,7 | 17,2 | 30,9 | 1,8 |
| 2,78 | 3,2 | 28,4 | 9 |
| 2,9 | 0 | 0 | sans objet |

Lecture : le gain vaut 1,2 à 1,8 fois presque partout. L'écart énorme du tableau précédent n'existe que sur un
dixième de pixel de flou, là où 20 itérations échouent et 50 passent ; au-delà, rien n'est lu dans les deux cas.
L'essai réel (56 % des blocs `c6:0` lus) tombe entre 2,7 et 2,78 ; ces nombres ne prédisent pas son débit. La pose de 7,8 ms n'a pas d'effet net dans
cette simulation : son intérêt vient de la séance native du 2026-12-13 (`SEANCE_webcam_2026-12-13.md`) et reste
à montrer isolément : l'essai réel de l'après-midi (ci-dessous) change tout à la fois. Dans Chrome sans tête, même contrôle qu'au § 4 bis : 0 image
sautée sur 164 dans deux passages, 9 sur 166 dans un troisième (32 sur 164 le 2026-12-16).

**Essai réel avec la version corrigée** (MESURE, 2026-12-30 après-midi, une prise, même webcam filmant un téléphone) : 5,3 ms
médians par image (95e centile 37,4), 12 images sautées sur 2 619, 494 états `c6:0` décodés sur environ 527 émis (94 %,
contre 41 % le matin ; CALCUL), 657 blocs lus sur 988 (66 %, contre 56 %). Les états rattrapés expliquent un facteur 2,3,
les blocs mieux lus 1,2. Débit après l'accord : 1 466 symboles de 256 octets en 74,5 s, 4,9 Kio/s (298 en 40,5 s le matin,
1,8 Kio/s), sans compter ceux gardés avant l'accord (182 et 23). Dans le second facteur, la pose, le gain, les 50 itérations et la visée ne se séparent pas.

**Ce qui dit pourquoi une lecture est mauvaise** (SIMULATION, 2026-12-30, même trame, pose 7,8 ms, 2,5 s, une passe, toutes
les images traitées ; dérive de 0,5 pixel par seconde sauf mention) :

| Cas | Pixels par pixel d'écran | Blocs `c6:0` lus | Erreur sur les cellules de référence | Rangées propres | Résidu géométrique (pixels) |
|---|---:|---:|---:|---:|---:|
| loin, flou σ 1 | 0,42 | 30/30 | 0,011 | 0,91 | 0,81 |
| loin, flou σ 1 | 0,30 | 30/30 | 0,114 | 0,94 | 0,82 |
| loin, flou σ 1 | 0,26 | 30/30 | 0,175 | 0,95 | 0,89 |
| loin, flou σ 1 | 0,22 | 0/30 | 0,231 | 0,96 | 1,07 |
| flou σ 2 | 0,48 | 30/30 | 0,166 | 0,90 | 1,64 |
| flou σ 2,5 | 0,48 | 0/30 | 0,237 | 0,90 | 2,19 |
| flou σ 3 | 0,70 | 30/30 | 0,167 | 0,91 | 2,38 |
| flou σ 4 | 0,70 | 0/30 | 0,259 | 0,90 | 3,37 |
| dérive de 200 pixels/s, flou σ 1 | 0,48 | 30/30 | 0,001 | 0,85 | 0,91 |

L'erreur de référence dit SI la lecture passe (limite entre 0,18 et 0,23), pas pourquoi. L'échelle désigne à elle seule
l'éloignement. Le résidu suit le flou ici, mais une vraie optique déforme aussi l'image ; la dérive, qui déplace l'écran d'une
image à l'autre sans l'étaler pendant la pose, ne gêne pas la lecture. À l'échelle moyenne de l'essai réel, 0,48, la simulation lit tout avec un flou σ de 1 : ses pertes ne viennent sans
doute pas de l'éloignement (HYPOTHÈSE ; le canal n'est pas calibré).

**Troisième essai réel** (MESURE, 2026-12-30 au soir, une prise de 44,7 s copiée pendant la réception, même webcam 1920 × 1080, même
téléphone, Galaxy S24+) : 932 symboles de 256 octets en 39,3 s après l'accord, 5,9 Kio/s ; 378 blocs `c6:0` lus sur 506. Par tranche de 5 s :

| Fin (s) | Pixels par pixel d'écran | Part de l'image occupée | Blocs lus | Erreur de référence | Résidu (pixels) |
|---:|---:|---:|---:|---:|---:|
| 5 | 0,555 | 0,51 | 5/16 | 0,212 | 2,08 |
| 10 | 0,645 | 0,68 | 8/56 | 0,224 | 2,34 |
| 15 | 0,410 | 0,28 | 53/64 | 0,189 | 0,65 |
| 20 | 0,374 | 0,23 | 58/62 | 0,177 | 0,51 |
| 25 | 0,317 | 0,17 | 54/62 | 0,184 | 0,43 |
| 30 | 0,259 | 0,11 | 35/62 | 0,196 | 0,43 |
| 35 | 0,445 | 0,32 | 59/64 | 0,189 | 0,76 |
| 40 | 0,479 | 0,38 | 56/62 | 0,192 | 0,81 |

**Trop près ou bougé ?** SIMULATION, même trame, 2 à 2,5 s, une passe ; mouvement appliqué pendant la pose de 7,8 ms :

| Cas | Pixels par pixel d'écran | Blocs lus | Résidu (pixels) |
|---|---:|---:|---:|
| net (flou σ 1), pose 7,8, 33 ou 60 ms | 0,64 | 30/30 | 0,85 |
| flou σ 3 | 0,64 | 25/30 | 2,46 |
| flou σ 3,5 | 0,64 | 0/30 | 2,98 |
| flou σ 3 | 0,55 | 0/30 | 2,63 |
| flou σ 2 | 0,41 | 0/30 | 1,75 |
| mouvement de 1 000 pixels/s, flou σ 1 | 0,65 | 24/24 | 1,69 |
| mouvement de 1 500 pixels/s, flou σ 1 | 0,65 | 24/24 | 2,61 |
| mouvement de 1 500 pixels/s, flou σ 2 | 0,65 | 0/24 | 2,96 |
| mouvement de 1 000 pixels/s, flou σ 1 | 0,41 | 0/24 | 1,87 |
| écran qui sort du cadre de quelques pixels | 0,64 | aucune accroche | sans objet |

- Le résidu mesure l'étalement de l'image, quelle qu'en soit la cause : flou et mouvement donnent les mêmes valeurs. Seul, il ne
  désigne pas « trop près ». Il n'a pas de composante distincte dans le module : c'est l'écart moyen des coins des quatre marqueurs.
- La taille de l'écran dans l'image désigne « près », pas la cause : à 0,64, une image nette se lit en entier et garde un résidu de 0,85.
- Un écran qui sort du cadre n'explique pas ces relevés : il fait perdre l'accroche.
- Les deux tranches réelles « près » ont un résidu élevé (2,1 et 2,3). Une mise au point fixe est l'explication la plus simple (HYPOTHÈSE) ; ces
  deux tranches sont aussi les premières de l'essai. La distorsion de l'optique n'est pas simulée : CALCUL de la relecture, une déformation en
  barillet de 3 à 5 % au coin suffit à donner 1,5 pixel sur une image nette.
- Le composant conseille d'éloigner quand la lecture est mauvaise, l'écran grand ET l'image étalée. Ses seuils (45 % de l'image,
  1,4 pixel) ne sont pas mesurés : milieux raisonnables entre les tranches bien et mal lues de ce seul essai, une webcam et un téléphone.
- **Limite du conseil.** Si l'étalement ne vient pas de la proximité, s'éloigner fait BAISSER la lecture : à flou égal en pixels (σ 3), 25/30 à
  0,64 et 0/30 à 0,55 ; à mouvement égal (1 000 pixels/s), 24/24 à 0,65 et 0/24 à 0,41. C'est le cas à craindre avec un écran d'ordinateur, grand
  dans l'image à bonne distance (jamais essayé). Le conseil cesse sous 40 % de l'image.
- L'essai de l'après-midi n'a pas d'échelle par tranche : qu'il s'explique ainsi reste une hypothèse. Sa luminance va dans ce sens
  (`lum10` au-dessus de 80 : 0 à 66 % de blocs lus ; le soir, elle monte avec l'échelle), sans expliquer ses tranches à 45, 60 et 78 %, où elle est nulle.

Jeux : `vorqalux-lab fast-synth --size 3013709 --width 2528 --height 1344 --module 20 --program
c2:3x4,c2:2x3,c4:3x4,c6:0x5 --hold 6 --refresh 120 --sensor 1920x1080 --scale 0.6 --exposure-ms 15.625
--readout-ms 25 --blur 2.0 (ou 2.78) --seconds 24 --phase-ms 7`.
