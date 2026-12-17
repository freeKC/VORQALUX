# VORQALUX Optical Lab : procédure des séances (mesures physiques)

Marche à suivre exacte pour l'orchestrateur, avec l'utilisateur qui pose (ou tient) le téléphone
devant l'écran. Les questions et les décisions sont dans `PLAN_EXPERIENCES.md` ; ce document dit
**quoi lancer, dans quel ordre, quoi demander à l'utilisateur et quand refaire une capture**.

Séances possibles : **séance courte (utilisateur présent 5 minutes), juste ci-dessous**, après la
règle de cadrage et les garde-fous tirés des séances du 2026-12-03 ; la **séance B (transfert de
fichier FF1 par l'émetteur du produit, une commande par rafale)** ; la séance A (ADR 0012) ; puis
la séance 1 complète (§0 à §9), réorganisée selon le même principe (capturer d'abord, rapatrier
ensuite).

> Première séance physique le 2026-12-03 au matin (`research/reports/LAB_seance1_premier_contact.md`) :
> une rafale exploitée (A-d1), séance interrompue. Ce qu'elle a démenti est corrigé ici (index
> de l'écran, HDR, retard de l'émetteur, DELETE ignoré, rapatriement lent, 960 × 540 absent). Les
> outils de rapatriement différé (§A) sont TESTÉS sans téléphone (faux `adb`,
> `research/lab/tools/test_seance.py`) ; leur premier usage réel sera la séance A.

Le protocole reste **strictement unidirectionnel** : `lab-tx` affiche une campagne déterministe,
la caméra filme, l'analyse relit l'identité de chaque image dans l'image. `adb`, `status.json`
et le journal de `lab-tx` ne servent qu'au banc de mesure.

Conventions (Git Bash) :

```bash
cd D:/dev/VORQALUX/VORQALUX_V3
export MSYS_NO_PATHCONV=1
export S=S24PLUS-A                                              # série adb du Galaxy S24+
export VQLAB_SESSION=D:/dev/VORQALUX/work/lab/seance1-$(date +%Y%m%d)   # dossier de séance
V=D:/dev/VORQALUX/.target/lab/release/vqlab.exe
TX=D:/dev/VORQALUX/.target/lab/release/lab-tx.exe
R=research/lab/tools/lab-run.sh
Q=research/lab/tools/remote/vqremote.sh                                    # machine de calcul (mode B, §0)
A="shell am start -n com.vorqalux.lab/.LabActivity"
```

`lab-run.sh --step <étape>` fait tout le reste pour une étape : contrôle d'espace disque, capture
par adb, attente de la fin de rafale, rapatriement vérifié (`pull-capture.sh`), suppression du jeu
sur le téléphone, `vqlab analyze` (et, à la première répétition, `vqlab multires` : ÷2 pour A-b1
et A-d2 [recalage du rejeu contre la capture 1080p], ÷1,5 et ÷2 pour A-d1, A-d3, A-m1, A-m3 ;
rejeux de REMPLACEMENT d'une taille que l'application refuserait, publiés NON VALIDÉS et jamais
comptés dans un verdict, MODULATIONS.md §5, §8.3, §6.1), avec `--codes` `vqlab codes` dans
`<étape>/codes/`, puis critères de validité (`check.txt`). `--rep N` filme la N-ième répétition
d'une étape dans `<étape>-rN/` sans toucher aux précédentes (colonnes `repetitions_s1` du plan :
palier de la séance 1, et `repetitions` : cible de puissance) ; pour une étape multi-récepteurs,
N ≥ 2 affiche la variante `repetitions/<campagne>_rNN.json` (autre graine, MODULATIONS.md §6.1,
amendement 5) : l'émetteur lancé par `--play` la reçoit, un émetteur lancé à part doit l'afficher.
`--offload` (mode B, défaut de la séance, §0) décharge ensuite le jeu brut vers la machine de
calcul, vérifié par SHA-256 des deux côtés, puis seulement supprime `luma.raw` / `chroma.raw` en
local (`offload.json`) ; étape en ÉCHEC : rien n'est déchargé ni supprimé ; déchargement en
échec : brut gardé en local, code de sortie de `vqremote.sh` (2 à 13, liste au §7).
`--drop-raw` en capture (avec `--codes` seulement) supprime `luma.raw` une fois l'analyse et les
codes faits et l'étape non ÉCHEC : mode A, seulement si l'utilisateur l'a décidé (§0). Avec `--play`, il
lance **aussi** `lab-tx play` en plein écran
pendant la capture (et seulement avec cette option). `lab-run.sh --list` affiche le plan ;
`--dry-run` affiche les commandes sans rien exécuter.

Rangement : `$VQLAB_SESSION/<étape>/` contient `run.json` (paramètres), `commands.log`,
`capture/<jeu>/` (jeu `vqlab-capture-1` + `stats.json`, `pull.json`), `analyse/` (rapport
`vqlab`), `multires/` éventuel, `tx_log.jsonl` et `tx_bilan.json` (avec `--play`),
`displays.json` (état des écrans, HDR compris), `status_end.json`, `check.txt` / `check.json`,
`offload.json` (mode B : destination logique, fichiers, tailles, SHA-256, durée, débit, date),
`codes/remote.json` (codes calculés sur la machine de calcul : où, quand, binaire, commit),
`finish.json` (états de l'étape : capturée, rapatriée, téléphone vidé, analysée, contrôlée, codes,
déchargée), `PULL_PENDING` (rapatriement différé en attente), `clock.json`, `phone_frames.jsonl`
et `tx_check.json` (avec `--play` : l'émetteur affichait-il pendant toute la rafale ?).

Depuis la séance 1, toute étape (différée ou non) rapatrie avec vérification des tailles ET des
SHA-256, ne supprime le jeu du téléphone qu'après cette vérification et CONTRÔLE la suppression
(`am start … DELETE`, `status.json` et liste des jeux relus : l'application ignore sans erreur une
diffusion `am broadcast` quand son activité n'est pas au premier plan) ; avant chaque étape,
`lab-run.sh` vérifie que le téléphone est joignable (un `adb reconnect offline`), allumé,
déverrouillé, l'application au premier plan (relancée sinon), la place et le plafond de
l'application, l'index et l'état HDR de l'écran (`lab-tx displays`). Codes de sortie : 20
téléphone pas prêt (le message dit quoi demander à l'utilisateur), 21 rapatriement non vérifié,
22 suppression non faite, 23 émetteur absent pendant la rafale, 24 place ou plafond du téléphone,
25 HDR contraire à l'étape, 26 capture « à vérifier » dont le jeu est partiel (décision :
`--discard` ou `--accept-partial`), 27 trop de rafales non rapatriées sur le téléphone
(`--max-unpulled-gib`, ci-dessous), 28 (`--cadrage`) cadrage à corriger ; `lab-run.sh --status`
dit où en est chaque étape et rappelle le volume non rapatrié.

## Cadrage : règle générale et cadrage rapide (`--cadrage`), corrigés le 2026-12-03

**La consigne « l'écran occupe 92 à 95 % de la LARGEUR » était fausse pour la capture
3840 × 2160.** Une image 16:9 (3840 × 2160) est proportionnellement plus large que l'écran 16:10
(3200 × 2000) : c'est la **HAUTEUR** qui limite. MESURES du 2026-12-03 au soir : 0,4467 pixel
capteur par pixel d'écran en 1920 × 1080 (= 0,89 en 4K) au cadrage de départ, trop large ; après un
rapprochement d'environ 4 cm, 0,5242 en 1080p (= 1,047 en 4K), l'écran occupant 97 % de la
hauteur de l'image : 932 images verrouillées sur 932 (`A-r1` du soir). En 4080 × 3060 (4:3), c'est
au contraire la **LARGEUR** qui limite, et le champ est plus serré : à position égale, l'échelle y
est 1,071 fois celle du 3840 × 2160 (MESURE, `A-r0b` / `A-r0a` de la séance A).

Règle générale (écran de `sw × sh` pixels, image de `W × H`) :

- échelle à laquelle l'écran remplit exactement la dimension limitante :
  `s_plein = min(W / sw, H / sh)` : 1,08 en 3840 × 2160 (hauteur), 1,275 en 4080 × 3060 (largeur) ;
- marqueurs et leur anneau blanc aux bords de l'image (écran centré, droit) :
  `s_max = min(W / (sw − 2M), H / (sh − 2M))`, `M` = module de la mise en page (20 px pour
  3200 × 2000), 1,102 en 3840 × 2160 ; constat du 2026-12-03 : **au-delà de ≈ 1,07 les marqueurs
  sortent** (centrage et rotation jamais parfaits) ;
- **cible : 92,6 à 97,2 % de `s_plein`**, soit **1,00 à 1,05 pixel capteur par pixel d'écran en
  3840 × 2160 (0,50 à 0,525 lu en 1920 × 1080), l'écran occupant 93 à 97 % de la HAUTEUR de
  l'image** ; en 4080 × 3060 : 1,18 à 1,24, l'écran occupant 93 à 97 % de la LARGEUR (CALCUL par
  la même règle, non mesuré).

**Cadrage rapide** (au lieu de rejouer `A-reglage`, ≈ 45 s : mire 17 s, capture 2 s, rapatriement,
analyse complète, puis lecture de `check.txt`) :

```bash
$R --cadrage --play [--target-size 3840x2160] [--distance-cm 32] [--hdr off]
```

capture d'environ 1 s (32 images) de la mire de `A-reglage` en 1920 × 1080 (en 4080 × 3060, ligne
`A-r0b`, si la taille cible est 4:3), émission écourtée (`--tx-delay 2` avec signe d'affichage
EXIGÉ et `--tx-tail 1` par défaut : `lab-tx --seconds 9` au lieu de 17, `lab-tx` comptant ses
secondes depuis sa première présentation), rapatriement, analyse et contrôle (`check.txt` écrit,
non affiché), puis `research/lab/tools/seance1/cadrage.py` : échelle ramenée à la taille cible,
verrouillage, marqueurs vus, marges ESTIMÉES, exposition (`ramp_white_y`, `ramp_black_y`, ISO, pose,
mise au point, tirés de `check.json`), et **une seule consigne en dernière ligne** (code 0
« bon », 28 à corriger ; une étape en panne, codes 20 à 23, garde son code, l'avertissement étant
imprimé avant la consigne). Le cadrage est filmé à la pose et à l'ISO de séance, comme la rafale
qui suit : **si la consigne contient « ALERTE exposition »** (blanc écrêté, `ramp_white_y` ≥ 250,
ou dynamique < 80), le cadrage peut être bon mais la rafale ne part pas : baisser l'ISO (`--set
ISO=…`) et relancer `--cadrage`. Durée ESTIMÉE ≈ 30 s, non chronométrée (contrôles adb ≈ 5 s ; lancement de
`lab-tx` jusqu'à sa première présentation 5,6 à 5,9 s, MESURÉ le 2026-12-03 au soir ; 9 s de mire ;
rapatriement de 66 Mo ≈ 4 à 7 s à 9,7 à 18,7 Mio/s ; suppression contrôlée ≈ 3 s ; analyse de 32
images et contrôle quelques secondes). Un `lab-tx` qui ne donne pas le signe d'affichage fait
échouer `--cadrage` (relancer avec `--tx-delay 6`). Dossier `A-reglage-cadrage-HHMMSS` (66 Mo de brut gardé : à supprimer
après la séance si la place manque). Consignes possibles et **phrases à dire à l'utilisateur** :

| Dernière ligne de `--cadrage` | Phrase à dire |
|---|---|
| `CONSIGNE : bon - …` | « C'est bon, ne touchez plus le téléphone. » |
| `CONSIGNE : rapprochez le téléphone de l'écran d'environ N cm …` | « Rapprochez le téléphone de l'écran d'environ N cm, sans le tourner. » |
| `CONSIGNE : éloignez le téléphone de l'écran d'environ N cm …` | « Éloignez le téléphone de l'écran d'environ N cm, sans le tourner. » |
| `CONSIGNE : marqueur coupé en bas à droite … décalez le téléphone vers le bas et vers la droite …` | « Décalez un peu le téléphone vers le bas et vers la droite de l'écran (ou orientez-le ainsi), à la même distance. » |
| `CONSIGNE : marqueur coupé, lequel : inconnu - recalage rejeté …` | « Éloignez un peu le téléphone et recentrez l'écran dans l'aperçu. » |
| `CONSIGNE : distance bonne, mais recalage rejeté …` (verdict « marqueur au bord ») | « Recentrez un peu l'écran dans l'aperçu, à la même distance. » |
| `CONSIGNE : distance bonne, mais N image(s) verrouillée(s) …` | « Ne bougez plus le téléphone ; y a-t-il un reflet sur l'écran ? » |
| `CONSIGNE : écran non localisé …` | « Éloignez un peu le téléphone et recentrez l'écran dans l'aperçu. » |
| `… ; ALERTE exposition : …` (ajoutée à l'une des lignes ci-dessus) | rien à dire : l'orchestrateur baisse l'ISO et relance `--cadrage` |

puis relancer `--cadrage`, jusqu'à « bon » sans ALERTE. Les centimètres sont une **ESTIMATION**
(sténopé : échelle inversement proportionnelle à la distance ; distance actuelle supposée
`--distance-cm`, défaut 32 cm, la distance du cadrage de A-d1) : appliquée après coup au cadrage du
soir (0,4467 en 1080p), elle donne « rapprochez d'environ 4 cm », le déplacement effectivement fait
(un seul point, rétrospectif ; l'accord est en partie fortuit, voir ci-dessous). **La distance
absolue n'est pas connue** : le seul couple mesuré (≈ 4 cm de rapprochement font passer l'échelle de
0,4467 à 0,5242) place, par le même sténopé, le départ à ≈ 27 cm (4 / (1 − 0,4467 / 0,5242)) et le
bon cadrage vers ≈ 23 cm (23,1 cm à l'échelle obtenue, 23,6 cm au milieu de la cible), alors que
la distance supposée de 32 cm le place vers ≈ 28 cm (32 × 0,893 / 1,025). Le bon cadrage est donc entre ≈ 23 et 28 cm (ESTIMATION) ; la boucle
`--cadrage` corrige, l'erreur sur N étant proportionnelle à l'erreur sur la distance supposée.
Ce que les sorties actuelles de `vqlab analyze` NE donnent PAS (rien n'est inventé) : la position
des marqueurs et l'homographie (`frames.csv` n'a que l'échelle au centre de la zone de données, le
masque des marqueurs trouvés et une remarque). La marge aux bords est donc estimée (écran supposé
centré et sans rotation). Les marqueurs sont comptés sur les seules images VERROUILLÉES : le masque
d'une image au « recalage rejeté » compte un faux marqueur (motif de données pris pour un marqueur
sorti du champ) et ne dit pas lequel manque ; « faux marqueur N écarté » désigne en revanche le
marqueur N comme absent. Le côté coupé n'est donc nommé que si l'écran est verrouillé sur 3
marqueurs ; avec 2 marqueurs ou moins, `frames.csv` dit seulement « écran non localisé ».

## Garde-fous de capture (leçons du 2026-12-03)

- **Rafales non rapatriées : `lab-run.sh` refuse de filmer (code 27)** si les jeux encore sur le
  téléphone (`status.json` → `disk.used_bytes`, relu avant chaque rafale) plus le volume prévu de
  l'étape dépassent `--max-unpulled-gib` (défaut **8 Gio**, ou `VQ_MAX_UNPULLED_GIB`). Constats :
  à midi, appels d'écriture tombés de ≈ 1 370 à 401 Mio/s après 10,7 Go écrits en 3 min 35 s
  (138 images perdues) ; en séance A, `A-r1-main2` lancée avec 15,2 Go non rapatriés : 337 images
  perdues (`A-r2`, 8,4 Go non rapatriés + 3,7 Go, et `A-r1-main`, 11,5 + 3,7 Go, n'ont rien
  perdu : le seuil n'est pas net). 8 Gio = 8,6 Go reste sous le plus bas des seuils constatés
  avec ≈ 20 % de marge et laisse passer R0 + R1 (0,62 + 7,20 = 7,82 Gio) d'affilée, mais avec
  0,18 Gio d'avance seulement : **R2 après R1 est refusée** tant que `A-r1` n'est pas rapatriée
  (`--finish`), et **une reprise de R0** (`--suffix bis`, + 0,25 ou 0,37 Gio) **fait refuser
  `A-r1`** : faire alors `$R --finish $VQLAB_SESSION` (R0 seules, 0,62 Gio : ≈ 34 s de rapatriement
  à 18,7 Mio/s, CALCUL, plus leur analyse) avant `A-r1`.
  Toute série enchaînée en `--defer-pull` est concernée : au-delà de 8 Gio cumulés, `--finish`
  entre deux rafales, ou `--allow-unpulled` décidé À L'AVANCE (pas en pleine présence de
  l'utilisateur). **`--cadrage` ne compte pas sa propre capture** (≤ 0,37 Gio, rapatriée et
  supprimée aussitôt) : seul le volume déjà présent l'arrête (le cadrage 4:3 après R0 + R1 passe).
  Le refus arrive avant toute commande de capture ou de plafond (seul `status.json` a été relu) ;
  rien n'est filmé. Passer outre : `--allow-unpulled` (décision explicite de l'orchestrateur,
  consignée dans `run.json` → `unpulled_override`, `phone_used_bytes_before`). `--status` rappelle
  le volume non rapatrié d'après le SUIVI de la séance et le dernier relevé de `status.json`
  (`phone_reserve.jsonl`), même pour une séance neuve ; il ne relit pas le téléphone : les jeux
  d'une autre séance ne se voient que par `research/lab/tools/pull-capture.sh $S --list` (`lab-run.sh`, lui,
  relit l'occupation réelle avant chaque rafale).
- **Utilisateur prêt : `--countdown N`** affiche un compte à rebours de N s (« COMPTE À REBOURS
  … 3 … 2 … 1 … PARTEZ ») après tous les contrôles et juste avant de lancer l'émetteur et la
  capture ; pendant le décompte, ni l'émetteur ni la rafale ne sont lancés et aucun dossier d'étape
  n'existe (Ctrl-C annule, code 130 ; seul le plafond de l'application a pu être relevé, sans effet
  sur les jeux). **Règle : ne
  jamais lancer une rafale tenue à la main sans un « go » explicite de l'utilisateur**, et alors
  toujours avec `--countdown 10` (le 2026-12-03, `A-r1-main` est partie avant que l'utilisateur
  soit en place : 0 image verrouillée). Phrase : « Dites "go" quand vous êtes en place ; la rafale
  partira dix secondes après. »

## Séance courte (utilisateur présent 5 minutes)

But : une rafale principale 3840 × 2160 de 31 s (`A-r1`, campagne `profil_rapide_ecranA.json`) au
bon cadrage, rapatriée tout de suite. HDR coupé, téléphone **sur son support**, PC au repos.
Préalables sans l'utilisateur : ceux de la séance A (plan, `gen_campaigns.py --check`, `--set
SERIAL / EXPOSURE_US / DISPLAY_A / ISO / FOCUS` de la dernière séance, téléphone branché,
déverrouillé, application ouverte, **aucun jeu sur le téléphone** : `research/lab/tools/pull-capture.sh $S
--list` vide [c'est le seul contrôle qui relit le téléphone ; `$R --status` ne connaît que le suivi
de la séance], sinon `$R --finish <séance qui les a filmés>` d'abord).

Ordre exact :

```bash
# 1. Cadrage rapide, répété jusqu'à « CONSIGNE : bon » SANS « ALERTE exposition » (chaque essai
#    ≈ 30 s, ESTIMÉ) ; distance supposée : celle où le téléphone a été posé (28 cm, puis corrigée
#    de chaque déplacement conseillé)
$R --cadrage --play --hdr off --distance-cm 28
# 2. Rafale principale (capture seule : 43 s MESURÉES le 2026-12-03 au soir), compte à rebours si
#    l'utilisateur doit s'écarter ; dès le retour : « c'est fini pour vous »
$R --step A-r1 --play --defer-pull --countdown 5
# 3. Rapatriement IMMÉDIAT, avant toute autre rafale (7,2 Gio en 6 min 34 s à 18,7 Mio/s, MESURÉ
#    le 2026-12-03 au soir), suppression contrôlée du jeu, analyse (≈ 2 min, MESURÉ) ; le téléphone
#    est libéré dès « jeu … supprimé du téléphone, vérifié », avant la fin de l'analyse
$R --finish $VQLAB_SESSION/A-r1          # mode B : ajouter --offload (brut de 7,2 Gio déchargé)
$R --status
```

Place sur D: : ≥ 9,2 Gio (rafale + 2 Gio de marge exigés par `--finish`) ; avec `--offload`, la
rafale est déchargée puis supprimée en local après vérification.

Durée de présence (CALCUL ; cadrage ESTIMÉ) : accueil et Win + Alt + B 20 s ; téléphone posé 30 s ;
cadrage 2 à 3 essais ≈ 1 min 30 s à 2 min 30 s (essais + déplacements) ; rafale 43 s ; latence de
l'orchestrateur ≈ 15 s par tour (ESTIMÉE) sur 4 à 5 tours ≈ 1 min à 1 min 15 s : **≈ 4 min 03 s à
5 min 18 s**. Le rapatriement (6 min 34 s) et l'analyse (≈ 2 min) se font sans l'utilisateur ; il
ne doit ni débrancher ni verrouiller le téléphone avant la fin du rapatriement.

Ce que l'on dit à l'utilisateur :

- « Appuyez sur Win + Alt + B pour couper le HDR de l'écran du portable. »
- « Posez le téléphone sur son support, en paysage, objectif face à l'écran, à environ 28 cm :
  l'écran doit remplir presque toute la HAUTEUR de l'image, les quatre carrés noirs des coins bien
  visibles. » (28 cm : point de départ ESTIMÉ, le haut de la fourchette ≈ 23 à 28 cm de « Cadrage »
  plus haut ; partir un peu trop loin donne une consigne chiffrée « rapprochez … », partir trop près
  coupe des marqueurs ; `--cadrage` corrige.)
- Pendant le cadrage : la phrase du tableau ci-dessus correspondant à la consigne ; à la fin :
  « C'est bon, ne touchez plus le téléphone. »
- Avant la rafale : « Je lance la rafale de 31 secondes ; ne touchez à rien jusqu'à ce que je vous
  le dise. »
- Après la rafale : « C'est fini pour vous. Laissez le téléphone branché et déverrouillé environ
  7 minutes, le temps de rapatrier la rafale ; je vous dirai quand le reprendre. »
- Après « supprimé du téléphone, vérifié » : « Vous pouvez reprendre le téléphone. »

**Rafale R3 (1920 × 1080 à 60 i/s, `A-r3`, priorité 1 ; `A-r3b` à 59,17 i/s, priorité 2)** :
seulement si l'utilisateur dispose d'une minute de plus, APRÈS le rapatriement de `A-r1` (le
garde-fou l'exige de toute façon au-delà de 8 Gio), même position : `$R --step A-r3 --play
--defer-pull` (3,48 Gio, 1 802 images, rafale de 30 s, pose 4 ms et ISO doublé pour garder
pose × ISO), puis `$R --finish $VQLAB_SESSION/A-r3` (≈ 3 min 10 s à 18,7 Mio/s, CALCUL). Campagne
`profil_rapide_ecranA_60.json` : binaire 4 px et 3 px d'écran (≈ 2 et 1,5 pixels capteur à
0,50–0,525 en 1080p ; 2 px d'écran ne ferait que 1 pixel capteur), tenues 4 et 3 trames à
120 Hz (30 et 40 états/s, 2 et 1,5 images par état), 300 / 300 / 150 / 150 états. Attendu (CALCUL,
rien de mesuré) : débit brut affiché 1 009,5 (4 px, tenue 4) à 2 389,9 Kio/s (3 px, tenue 3), soit
0,50 à 1,18 fois le binaire 2 px tenue 8 en 4K ; états entièrement captés (modèle de RESONANCE.md,
`predict_temps.py --plan A-r3 --scale 0.5125`, obturateur 6,54 ms et temps de réponse de la dalle
τ SUPPOSÉS) : 100 % à la tenue 4, 96 / 84 / 69 % à la tenue 3 pour τ = 0 / 2 / 4,5 ms ; erreur
spatiale du 4 px attendue proche de celle du binaire 2 px en 4K au cadrage serré (2,75 %, même
nombre de pixels capteur par cellule), celle du 3 px plus forte. HYPOTHÈSE à vérifier dans
`check.txt` : le 1080p à 60 i/s a le même champ que le 1080p à 30 i/s (même échelle que le
cadrage).

## Séance B (transfert de fichier FF1), ajoutée le 2026-12-04

But, critère de réussite, contrôle bloquant de la machine émettrice, lecture des pertes et
diagnostics : `research/reports/FF1_seanceB_procedure.md`. Ici, les commandes. **Rien de ceci n'a
encore tourné avec un téléphone ni à l'écran** : l'outillage est TESTÉ sur doublures seulement
(faux `adb`, faux téléphone dont les jeux sont des SIMULATIONS vq-sim, FAUX `vorqalux-tx` qui écrit
un journal `vorqalux-ff1-txlog-1` au QPC réel, FAUX `vorqalux` ; `test_seance.py` T13 et T14,
`remote/test_offload.py` FF1Tests).

Étapes du plan (fin de `plan.tsv`, `$R --list`) : mêmes réglages de capture que `A-r1`
(3840 × 2160, 30 i/s, 31 s, 932 images, 7,20 Gio), **aucune campagne lab-frame** ; la variante
d'émission est FIXÉE par le plan (colonne `campaign` : `ff1:code=…,hold=…`) :

| Étape | Variante | Fichier attendu | Statut |
|---|---|---|---|
| `F-r1` | code 1 (R, 1/2), tenue 8 | `f24m.bin` | principale |
| `F-r2` | code 3 (T, 2/3), tenue 8 | `f30m.bin` | principale, **critère de réussite** |
| `F-r3` | code 3, tenue 6 (EXPÉRIMENTALE) | `f30m.bin` | facultative |
| `F-r4` | code 4 (3/4, EXPÉRIMENTAL, `--experimental-codes` ajouté seul) | `f30m.bin` | facultative |

(« F- » : les étapes « B-… » du plan désignent l'écran B.) **Une commande par rafale** :
`$R --step F-rN --ff1 <fichier> --defer-pull`. Elle fait, dans l'ordre : refus immédiats (fichier
absent ou vide, code ≥ 4 sans `--ff1-experimental`, `--codes`, `--simulate`, `--hdr on`… : rien
n'est lancé), SHA-256 et taille du fichier, téléphone prêt, place et **garde-fou des rafales non
rapatriées** (code 27), écran et HDR lus dans `vorqalux displays` (HDR actif : code 25),
`vorqalux send <fichier> --profile fast --code N --hold H [--experimental-codes] --loop
--duration S --display N --txlog <étape>/tx_log.jsonl --report <étape>/tx_bilan.json` en plein
écran (S = 6 + 1,5 + 3 + 31,07 + 4 = 45,6 → **46 s**, CALCUL, comptées depuis la première image),
attente de la ligne `first_present` du journal (EXIGÉE, jusqu'à 60 s : préparation du fichier)
plus 0,5 s, commande CAPTURE, fin de rafale, arrêt borné de l'émetteur, **contrôle de couverture**
sur le journal FF1 (`tx_check.json` : COUVERT ; PARTIEL ≤ 5 % ; NON COUVERT ou émetteur sorti en
erreur sans couverture établie → code 23 ; INDÉTERMINÉ ; plus le nombre et la part d'états
prolongés et la cadence d'états mesurée pendant la rafale). `run.json` consigne `profile: "ff1"`,
`ff1` (fichier, taille, SHA-256, code, tenue, variante du plan et écart éventuel, binaire, son
SHA-256, `--version`, ligne de commande exacte) et `tx_rc` ; jamais de campagne. Un refus de
l'émetteur avant sa première image (HDR, options) met le dossier d'étape de côté
(`<étape>-avant-capture-HHMMSS`, rien n'a été filmé) : relancer la MÊME commande. `VQ_TX` et
`VQ_RX` désignent les binaires (défauts : `D:/dev/VORQALUX/.target/main/release/vorqalux.exe`,
l'application, et `vorqalux-lab.exe`, l'outil de recherche ; noms antérieurs à IND-I2-13 :
`vorqalux-tx.exe` et `vorqalux.exe` ; les messages et `run.json` gardent le libellé « vorqalux-tx »). `--ff1-code`, `--ff1-hold`, `--ff1-experimental` : écart DÉLIBÉRÉ au plan
(signalé, consigné dans `run.json` → `ff1.override`), par exemple pour refaire une rafale au
rendement inférieur ; jamais en improvisation.

Ordre exact (orchestrateur ; l'utilisateur n'est présent que jusqu'à la fin de la rafale 1) :

```bash
B=D:/dev/VORQALUX/work/ff1/seanceB                       # f24m.bin, f30m.bin, sha256.txt (préparation)
export VQLAB_SESSION=D:/dev/VORQALUX/work/lab/seanceB-$(date +%Y%m%d)
# Avec l'utilisateur : Win + Alt + B, téléphone posé, cadrage jusqu'à « CONSIGNE : bon »
$R --cadrage --play --hdr off --distance-cm 28
$R --step F-r1 --ff1 $B/f24m.bin --defer-pull            # rafale 1 ; puis « c'est fini pour vous »
# Sans l'utilisateur (téléphone sur son support, branché, déverrouillé ; PC au repos) :
$R --finish $VQLAB_SESSION/F-r1                          # ≈ 6 min 34 s ; F-r2 serait refusée (27) avant
$R --step F-r2 --ff1 $B/f30m.bin --defer-pull            # rafale 2 (critère de réussite)
$R --finish $VQLAB_SESSION/F-r2
$R --status                                              # colonne « analyse » : « sans objet (FF1) »
# Après la séance (≈ 10 min par rafale sur ce PC, PC au repos, jamais pendant une rafale) :
$R --finish $VQLAB_SESSION --ff1-decode
# Puis le diagnostic référencé de chaque rafale (mesure du canal, rejeu en coset des douze codes ;
# CALCUL ≈ 3,3 à 3,8 min par rafale sur ce PC peu chargé ; commande complète et lecture :
# research/reports/FF1_seanceB_procedure.md §3 et §6) ; exemple pour F-r2 :
LR=D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe
$LR ff1-run --capture $VQLAB_SESSION/F-r2/capture/<jeu de run.json → set> --file $B/f30m.bin \
    --txlog $VQLAB_SESSION/F-r2/tx_log.jsonl --fast-decode $VQLAB_SESSION/F-r2/decode/rapport \
    --out $VQLAB_SESSION/F-r2/diag      # 0 cohérente, 3 incohérente, 4 écarts, 5 rien, 6 partielle
```

`--finish` d'une rafale FF1 : rapatriement vérifié (tailles et SHA-256), suppression contrôlée sur
le téléphone, `check_run.py` SANS analyse lab-frame (nombre d'images, images perdues à
l'écriture, cadence et horodatages capteur strictement croissants, pose, rapatriement, HDR,
couverture de l'émetteur, fichier émis consigné, états prolongés du bilan de l'émetteur ≤ 2 %,
code de sortie de l'émetteur). `--ff1-decode` lance ensuite `vorqalux-lab fast-decode --capture
<jeu> --out <étape>/decode --expect-sha256 <SHA-256 consigné> [--experimental-codes]`
(`--ff1-decode-arg A` ajoute une option) et consigne code de retour, statut et résumé dans
`<étape>/decode.json` (0 PASS, 2 INCOMPLETE, 3 FAIL, 4 REFUSED, 5 NOTHING_RECEIVED ; résumé
`<étape>/decode/rapport/summary.txt`) ; un décodage consigné n'est jamais refait ; le décodage est
un RÉSULTAT, il ne change pas le code de sortie de l'étape. `--status` affiche « fast-decode
PASS (code 0) » dans la colonne « codes ».

Codes de sortie et réaction : 23 → la rafale est à refaire TANT QUE l'utilisateur est là
(`--finish` de l'étape, RECOMMANDÉ : une rafale non couverte reste une capture de carrousel qui
peut se décoder ; `--discard` seulement si l'utilisateur ne peut pas attendre : capture PERDUE ;
puis la même commande avec `--suffix bis` ; avance insuffisante : `--tx-margin 2`, marge de fin
insuffisante : `--tx-tail 8`) ; une couverture INDÉTERMINÉE avec un `vorqalux-tx` sorti seul en
erreur (code 23 aussi) est consignée dans `tx_check.json` (`a_refaire`) et classée ÉCHEC au
`--finish` (ni déchargement ni suppression locale) ; un `vorqalux-tx` tué perd jusqu'à 64 Kio de
journal (≈ 7 s de lignes `state`) : NON COUVERT possible à tort, lire `vorqalux-tx.out` ; 25 → « appuyez
sur Win + Alt + B », relancer la même commande ; 27 → `--finish` de la rafale précédente d'abord ;
20 → la demande affichée ; 1 → message (fichier, binaire, options).

**Rafales facultatives 3 et 4** (téléphone en place ≈ 60 min au total) : décharger d'abord F-r1 et
F-r2 SANS les décoder, `$R --finish $VQLAB_SESSION --offload` (mode B, §0 : brut local supprimé
seulement après vérification des SHA-256 distants ; durée non mesurée), puis `$R --step F-r3 --ff1
$B/f30m.bin --defer-pull`, `$R --finish $VQLAB_SESSION/F-r3`, de même pour `F-r4`. Une rafale
déchargée se décode, et se diagnostique par `ff1-run`, après rapatriement vérifié de son brut
(supprimé en local par `--offload`) : `$Q fetch-raw <étape>` (7,2 Gio sur D:) puis `$R --finish
<étape> --ff1-decode`, puis `ff1-run` (enchaînement NON testé). `vqremote.sh codes` et `equiv` refusent une rafale FF1
(code 8 : `vqlab` ne lit pas la trame du produit).

## Séance A (ADR 0012) : ≤ 10 minutes de présence, capturer d'abord, rapatrier ensuite

But (ADR 0012, « Prochaine séance physique ») : R0 (3840 × 2160 puis 4080 × 3060, ≈ 1 s chacune),
R1 (3840 × 2160, 31 s ; écrit « cadrage de A-d1, 32 cm » par l'ADR, corrigé depuis : écran sur
93 à 97 % de la HAUTEUR, 1,00 à 1,05, « Cadrage » plus haut), R2 (4080 × 3060, 20 s, téléphone rapproché),
campagnes `seance1/profil_rapide_ecranA.json` (R0, R1) et `seance1/profil_rapide_ecranA_4080.json`
(R2), étapes du plan `A-r0a`, `A-r0b`, `A-r1`, `A-r2` (32, 32, 932 et 602 images : 0,25 + 0,37 +
7,20 + 7,00 = 14,82 Gio, CALCUL d'après `plan.tsv`), HDR COUPÉ. Pendant la présence de
l'utilisateur, les rafales sont seulement ENREGISTRÉES sur le téléphone (`--defer-pull`) ; le
rapatriement (14,82 Gio : ≈ 18 min à 14 Mio/s, PC au repos, ≈ 56 min à 4,5 Mio/s, PC chargé ;
CALCUL d'après les débits mesurés le 2026-12-03), l'analyse, le déchargement et les codes se font
APRÈS, téléphone simplement branché.

> Jouée le 2026-12-03 de 15 h 53 à 16 h 08 (`research/reports/LAB_seanceA.md`). Corrections reportées
> ci-dessous depuis : cadrage par la HAUTEUR en 3840 × 2160 (« Cadrage » plus haut : le « cadrage
> de A-d1 », 0,46 en 1080p, est trop large ; viser 0,50 à 0,525 en 1080p par `--cadrage`) ;
> garde-fou des rafales non rapatriées (code 27 : `A-r2` est refusée tant que `A-r1` n'est pas
> rapatriée) ; compte à rebours et « go » explicite avant toute rafale tenue à la main.

**Trois consignes tirées de la salve du 2026-12-03 à midi** (rapport de séance, §9.1) :

1. **Le téléphone reste sur son support pendant TOUTE la série.** À midi, téléphone
   vraisemblablement tenu ou déplacé après la première rafale : 3 rafales sur 5 perdues (échelle de
   0,73 à 0,99 pendant `A-d2`, 161 et 156 images verrouillées sur 386 pour `A-d1-r3` et `A-d8`). Le
   dire à l'utilisateur avant la première rafale, et vérifier après chaque étape rapatriée que
   l'échelle de `frames.csv` reste stable (écart de quelques pour cent au plus).
2. **Ne pas enchaîner les grosses rafales.** Après 10,7 Go écrits en 3 min 35 s, les appels
   d'écriture du téléphone sont tombés de ≈ 1 370 à 401 Mio/s (138 images perdues sur 386 en
   4080 × 3060), puis à 166 Mio/s après 15,5 Go (hypothèse non vérifiée : cache d'écriture rapide
   de la mémoire flash épuisé ; batterie à 35–37 °C). `A-r1` puis `A-r2` font 7,20 + 7,00 Gio :
   **rapatrier `A-r1` et supprimer son jeu (`--finish`) avant de filmer `A-r2`**, ou laisser
   plusieurs minutes entre les deux, et lire `write_mib_s_calls` et `pool_drops` dans le bilan de
   chaque rafale. Si l'utilisateur ne peut pas attendre, filmer `A-r2` un autre jour plutôt que de
   la perdre. **Depuis le soir du 2026-12-03, `lab-run.sh` l'impose** (code 27 au-delà de 8 Gio non
   rapatriés + rafale : « Garde-fous de capture » plus haut).
3. **Rafale 1920 × 1080 à 60 i/s, 30 états/s** (question de l'utilisateur : le 60 i/s irait-il plus
   vite ?) : non filmée le 2026-12-03 ; **campagne et étapes créées depuis** (`A-r3`, `A-r3b`,
   `profil_rapide_ecranA_60.json`, binaire 4 et 3 px, tenues 4 et 3 : « Rafale R3 » plus haut).
   NOT RUN.

Toute rafale envoyée est suivie : `lab-run.sh` écrit `run.json` (« capture en cours »),
`finish.json` et `PULL_PENDING` AVANT la commande CAPTURE. Si la fin de la rafale n'est pas
constatée (adb hors ligne jusqu'au délai, téléphone verrouillé, `lab-run.sh` interrompu), l'étape
est « À VÉRIFIER » (`--status`) et `--finish` lit le téléphone : jeu complet → rapatrié ; jeu
partiel ou en échec → code 26 (décision : `--discard` ou `--accept-partial`) ; aucun jeu → étape
close (code 1, à refaire). Une coupure d'adb PENDANT la rafale n'est plus prise pour un gel de
l'application : la rafale continue sur le téléphone, `lab-run.sh` attend son résultat.

```bash
cd D:/dev/VORQALUX/VORQALUX_V3
export MSYS_NO_PATHCONV=1 S=S24PLUS-A
export VQLAB_SESSION=D:/dev/VORQALUX/work/lab/seanceA-$(date +%Y%m%d)
R=research/lab/tools/lab-run.sh; Q=research/lab/tools/remote/vqremote.sh
V=D:/dev/VORQALUX/.target/lab/release/vqlab.exe; TX=D:/dev/VORQALUX/.target/lab/release/lab-tx.exe
A="shell am start -n com.vorqalux.lab/.LabActivity"
I=<index de l'écran 3200 × 2000 lu dans « $TX displays », préalable 3>
```

**Préalables, sans l'utilisateur** (téléphone branché, déverrouillé, application ouverte) :

1. Plan et campagne : `$R --list | grep -E '^A-r'` (A-r0a, A-r0b, A-r1, A-r2) ;
   `python -I -X utf8 research/lab/tools/seance1/gen_campaigns.py --check` ;
   `for f in research/lab/campaigns/seance1/profil_rapide_ecranA*.json; do $V validate $f | tail -1; done`.
2. PC au repos (aucun lot d'autres agents : 25 % d'états prolongés le 2026-12-03, PC chargé) ;
   `df -h /d` : ≥ 9 Gio libres avec `--finish --offload` (une rafale à la fois sur D:), ≥ 17 Gio
   sans.
3. Écran A : `$TX displays` → index de l'écran 3200 × 2000 (le 2026-12-03 : **index 1**, pas 0) ;
   `$R --set SERIAL=$S --set EXPOSURE_US=8000 --set DISPLAY_A=<index lu>`. Sans `DISPLAY_A`,
   `lab-run.sh --play` prend l'unique écran 3200 × 2000 de `lab-tx displays`.
4. Téléphone : `$R --reserve-for A-r0a,A-r0b,A-r1,A-r2` (sans `--step`) relève le plafond de
   l'application à la série (14,82 Gio + l'occupé, CONFIG `cap_mib` relu dans `status.json`)
   et refuse (code 24) si l'espace libre du téléphone est sous la série + 2 Gio ; facultatif :
   `research/lab/tools/bench-pull.sh --serial $S` (≈ 2 × 1 Gio, 5 à 10 min) pour choisir la méthode de
   `--finish` (§A, « Rapatriement »).
5. Mode B : réglages `OFFLOAD_*` (§0, 1 bis) et `$Q check-build`.
6. Si l'utilisateur l'autorise (plein écran ≈ 20 s, il n'a pas besoin d'être là) : `$TX selftest
   research/lab/campaigns/seance1/profil_rapide_ecranA.json --display <index> --report
   $VQLAB_SESSION/selftest_profil_rapide_A.json` (puis de même `profil_rapide_ecranA_4080.json`)
   → « RÉSULTAT : RÉUSSI ».
7. Vérification à blanc des commandes de présence (rien n'est lancé ; seul `lab-tx displays`,
   sans fenêtre, est lu pour l'index de l'écran) : `$R --step A-r1 --play --defer-pull --iso 100
   --dry-run` → `--display <index>`, `lab-tx --seconds 46`, CAPTURE par `am start`,
   « rapatriement DIFFÉRÉ ».

**Ce que l'on demande à l'utilisateur** (une phrase par action) :

- « Appuyez sur Win + Alt + B pour couper le HDR de l'écran du portable. »
- « Posez le téléphone sur son support, en paysage, objectif face à l'écran, à environ 28 cm :
  l'écran doit remplir presque toute la HAUTEUR de l'image, les quatre carrés noirs des coins bien
  visibles ; puis ne le touchez plus. » (Corrigé : la séance A disait « à environ 32 cm comme ce
  matin », soit 0,89 à 0,92 pixel capteur par pixel d'écran en 4K, trop large ; 28 cm est un point
  de départ ESTIMÉ, bon cadrage entre ≈ 23 et 28 cm : régler ensuite par `$R --cadrage --play
  --distance-cm 28` et les phrases de « Cadrage » plus haut.)
- Avant R2 (4080 × 3060, 4:3 : c'est la LARGEUR qui limite) : « Rapprochez le téléphone de l'écran
  jusqu'à ce que l'écran occupe presque toute la LARGEUR de l'image (93 à 97 %), les quatre carrés
  noirs des coins bien visibles, puis ne le touchez plus. » (`$R --cadrage --play --target-size
  4080x3060` le vérifie sur une capture 4:3 ; le garde-fou ne compte pas cette capture, il passe
  donc après R0 + R1, 7,82 Gio.) **Cette consigne ne vaut que pour le 4:3** : en 3840 × 2160, la
  même phrase donnerait un écran coupé en haut et en bas.
- « C'est fini pour vous : laissez le téléphone branché, déverrouillé, application ouverte. »
- Seulement si `lab-run.sh` le demande (code 20) : « Déverrouillez le téléphone sans le
  déplacer. »

**Suite exacte des commandes** (utilisateur présent ; ne rien lancer d'autre en parallèle). CINQ
tours de l'orchestrateur, chacun une seule commande enchaînée (`I` : index lu au préalable 3) ;
entre deux tours, seulement les décisions qui en demandent une (HDR, cadrage, ISO, rapprochement) :

```bash
# Tour 1 - après « Win + Alt + B » et le téléphone posé : HDR, aperçu 1080p, mire de cadrage 60 s
$TX displays | grep -iE 'HDR|3200'; adb -s $S $A -a com.vorqalux.lab.PREVIEW --es size 1920x1080 --es fps 30 \
  --es req_id pv1; $TX play research/lab/campaigns/seance1/photometrie_ecranA.json --display $I --seconds 60
# Tour 2 - réglage (non différé, ≈ 1 min) ; lire check.txt : sensor_px_per_screen_px 0,50 à 0,525
#   (corrigé ; la séance A visait ≈ 0,46, cadrage de A-d1, trop large), ramp_white_y < 250,
#   verrouillage ; iso_median, focus_distance_median_dpt. Recadrage : $R --cadrage --play --hdr off
$R --step A-reglage --play --hdr off
# Tour 3 - réglages de séance PUIS les trois rafales R0, R0, R1 sans tour de décision (≈ 2 min) ;
#   la boucle s'arrête à la première étape en échec et dit laquelle
$R --set ISO=<iso_median> --set FOCUS=<focus_distance_median_dpt> && for s in A-r0a A-r0b A-r1; do
  $R --step $s --play --defer-pull --reserve-for A-r0a,A-r0b,A-r1,A-r2 || { echo "ARRÊT à $s (code $?)"; break; }; done
# Tour 4 - « rapprochez le téléphone » : aperçu 4:3 pour juger la largeur, mire 45 s
adb -s $S $A -a com.vorqalux.lab.PREVIEW --es size 4080x3060 --es fps 30 --es req_id pv2; \
  $TX play research/lab/campaigns/seance1/photometrie_ecranA.json --display $I --seconds 45
# Tour 5 - R2 (mise au point faite et verrouillée par l'application pendant la chauffe), puis l'état :
#   4 étapes « EN ATTENTE » → l'utilisateur peut partir. Depuis le soir du 2026-12-03 : REFUSÉE
#   (code 27) tant que A-r1 est sur le téléphone ; « $R --finish $VQLAB_SESSION/A-r1 » d'abord
#   (≈ 6 min 34 s, téléphone sur son support), sinon R2 un autre jour
$R --step A-r2 --play --defer-pull --focus auto --reserve-for A-r0a,A-r0b,A-r1,A-r2; $R --status
```

Réglage rapproché (mise au point mesurée avant R2) : seulement s'il reste au moins 2 min 30 s sur
les 10 minutes à la fin du tour 4 (CALCUL ci-dessous) ; il s'intercale alors comme un tour :
`$R --step A-reglage --suffix r2 --play --hdr off --focus auto`, puis le tour 5 avec `--focus
<focus_distance_median_dpt de A-reglage-r2>` au lieu de `--focus auto`.

Chaque `--defer-pull` s'arrête dès la rafale enregistrée sur le téléphone (`run.json` →
`pull_state` « en attente », `PULL_PENDING`, `finish.json`). Boucle du tour 3 arrêtée, ou étape
seule en échec : lire le message, puis reprendre la boucle aux étapes restantes (`for s in A-r0b
A-r1; …`). **Une R0 refaite (`--suffix bis`) fait refuser `A-r1` par le garde-fou** (code 27 :
0,62 + 0,25 + 7,20 > 8 Gio) : `$R --finish $VQLAB_SESSION` (≈ 34 s de rapatriement, CALCUL) avant
de relancer `A-r1`. Code 20 (téléphone : faire la demande affichée ; une rafale déjà envoyée reste suivie,
« À VÉRIFIER » : refaire l'étape avec `--suffix bis`, `--finish` tranchera plus tard), 25 (HDR
actif : Win + Alt + B, relancer la même commande), 24 (place du téléphone : rien n'a été filmé),
23 (l'émetteur n'affichait pas pendant la rafale, `tx_check.json` → `raisons` : refaire tout de
suite avec `--suffix bis`, et `--tx-margin 2` si l'avance manque avec un lab-tx qui donne le
signe d'affichage « affichage constaté », `--tx-delay 9` avec un lab-tx qui ne le donne pas
« délai fixe », `--tx-tail 8` si l'émetteur s'est arrêté avant la fin ; `$R --discard
$VQLAB_SESSION/<étape>` libère la place du jeu raté, sans l'utilisateur, plus tard), 1 avec
« REFUSED » (rien de filmé, étape close) ou « DONE_FAIL » (§6.1).

**Durée de présence** (CALCUL ; durées d'actions de l'utilisateur ESTIMÉES ; commandes : défauts
de `lab-run.sh` [`--tx-delay 6`, chauffe 1,5 s, verrouillage ≤ 3 s, `--tx-tail 4`], première
présentation de `lab-tx` ≈ 6,2 s après son lancement (5,03 s MESURÉS le 2026-12-03 entre le début
du journal et la première présentation, A-reglage et A-d1, + ≈ 1,2 s de démarrage estimé),
contrôles adb ≈ 5 s avant et ≈ 4 s après chaque rafale (estimés, non chronométrés) ; latence de
l'orchestrateur entre deux tours (lire la sortie, décider, lancer le tour suivant) ≈ 15 s par
tour, ESTIMÉE, NON MESURÉE) :

| Action | Durée |
|---|---|
| Accueil, Win + Alt + B (tour 1 : contrôle `lab-tx displays`) | 0 min 20 s |
| Téléphone posé, cadrage (tour 1 : aperçu, mire 60 s) | 2 min 00 s |
| `A-reglage` (tour 2 : rafale 2,1 s, `lab-tx --seconds 17`, rapatriement 0,12 Gio ≈ 9 s, analyse) | 1 min 15 s |
| `A-r0a` (tour 3 : `--set`, puis ≈ 1,1 s de rafale, `--seconds 16`) | 0 min 31 s |
| `A-r0b` (tour 3 : ≈ 1,1 s, `--seconds 16`) | 0 min 31 s |
| `A-r1` (tour 3 : 932 images ≈ 31 s, `--seconds 46`) | 1 min 01 s |
| Rapprochement, cadrage 4:3 (tour 4 : mire 45 s) | 1 min 30 s |
| `A-r2` (tour 5 : 602 images ≈ 20 s, `--seconds 35`) et `--status` | 0 min 50 s |
| Fin, consignes | 0 min 10 s |
| Latence de l'orchestrateur : 5 tours × ≈ 15 s (ESTIMÉE) | 1 min 15 s |
| **Total** | **≈ 9 min 23 s** |
| Réglage rapproché en plus (`A-reglage --suffix r2` ≈ 1 min 00 s + 1 tour ≈ 15 s) | **≈ 10 min 38 s** : ne tient PAS |

Marge sous les 10 minutes : ≈ 37 s, si la latence par tour est bien de l'ordre de 15 s (non
mesurée : à chronométrer à la séance A). Le réglage rapproché ne se fait donc que si le tour 4
se termine avec au moins 2 min 30 s de reste (A-r2 + fin + 1 tour ≈ 1 min 15 s, réglage
rapproché ≈ 1 min 15 s). Avant l'enchaînement du tour 3 (une commande par étape, une décision par
étape), le compte était de 13 commandes, soit ≈ 3 min 15 s de latence à 15 s : la présence ne
tenait pas. Avec le lab-tx du lot C (ligne `first_present` vidée sur disque), la commande CAPTURE
part à la première image réellement présentée (+ `--tx-margin` 0,5 s) au lieu du délai fixe :
± 1 s par rafale selon le démarrage réel de l'émetteur. Une rafale à refaire (code 23 ou 20)
coûte sa ligne du tableau plus un tour ; au-delà, abandonner R2 plutôt que de dépasser (R1 est la
rafale prioritaire).

**Après le départ de l'utilisateur** (téléphone branché, déverrouillé, application ouverte) :

```bash
$R --finish $VQLAB_SESSION --offload        # dans l'ordre de capture : rapatriement vérifié (tailles,
                                            # SHA-256), suppression contrôlée sur le téléphone,
                                            # analyse (rejeux multires du plan), contrôle, déchargement
$R --status                                 # capturée / rapatriée / téléphone vidé / analysée / contrôlée / codes / déchargée
$Q codes $VQLAB_SESSION                     # codes souples sur la machine de calcul
$Q status $VQLAB_SESSION
```

`--finish` se relance sans risque après toute interruption (téléphone débranché en plein
rapatriement comme le 2026-12-03 : code 20, fichier partiel laissé dans `capture/.incoming`,
jamais utilisé, jeu laissé sur le téléphone ; transfert sans progrès pendant 60 s : arrêté, même
code) : un jeu non vérifié n'est jamais supprimé du téléphone, un jeu local vérifié n'est jamais
écrasé ni recopié. Code 22 : jeu local vérifié, mais suppression sur le téléphone non faite
(application gelée, téléphone verrouillé, liste des jeux illisible) : relancer `--finish`
téléphone déverrouillé. Code 26 : capture « À VÉRIFIER » dont le jeu est partiel ou en échec sur
le téléphone : `$R --discard $VQLAB_SESSION/<étape>` (étape close) ou `$R --finish
$VQLAB_SESSION/<étape> --accept-partial` (rapatrié, ÉCHEC au contrôle). Une étape abandonnée
(`--discard`) ou sans jeu n'est plus jamais reprise par `--finish`, `--codes` ni `--offload`. Sans machine de calcul : `--finish` sans `--offload`, puis
`--codes` (52 min pour la rafale 4K A-d1 sur le PC chargé le 2026-12-03, TEST). Le plafond de
l'application reste relevé : le rétablir si besoin par `adb -s $S $A -a com.vorqalux.lab.CONFIG
--es cap_mib 8192 --es req_id cap8192` (vérifier `status.json` → `disk.cap_bytes`).

**Rapatriement : quelle méthode ?** Jeu dans le stockage interne (défaut) : `cat` et `tar` passent
par le même flux `adb exec-out run-as` ; `tar` écrit en plus l'archive sur le PC puis l'extrait
(TEST sur ce PC, sans téléphone : copie séquentielle de 1 Gio 2,85 s, extraction `tar` de 1 Gio
4,44 s supplémentaires, soit ≈ 31 s de plus pour 7 Gio, CALCUL, et 7 Gio de place en plus) :
**`cat` (défaut) ne peut pas être plus lent que `tar`**. `adb pull` (protocole de synchronisation
d'adb) n'est possible que si la rafale est écrite dans le stockage externe propre à l'application
(`--extra storage=external --pull-method pull`) ; sur l'ÉMULATEUR (CAPTURE_ANDROID.md §7.2, NON
physique, jeux différents) `pull` a donné 81,2 Mio/s contre 21,9 Mio/s pour `cat` : piste à
mesurer, pas un résultat. Compression adb (`-z`) : extraits de la rafale A-d1 compressés par zlib
niveau 1 à 0,85 de leur taille (TEST) : gain ≤ 15 %, écarté. Mesure à faire, téléphone branché,
sans l'utilisateur : `research/lab/tools/bench-pull.sh --serial $S --reps 2` (interne : `cat`, `tar` ;
externe : `cat`, `pull` ; débit d'écriture interne / externe de l'application, nécessaire en
4080 × 3060 : ≈ 357 Mio/s soutenus, CALCUL ; vitesse du lien USB si le téléphone la donne). Le
lien lui-même (câble et port USB 3, `adb devices -l`) est à vérifier : 14 Mio/s est bien en
dessous d'un lien USB 3.

## 0. Préparation sans l'utilisateur (PC seul)

1. **Disque et mode de traitement.** `df -h /d`. Volumes (CALCULÉ, `plan.tsv`, 2026-12-03) : une
   rafale par étape : priorité 1 : 16,7 Gio ; priorités 1 + 2 : 28,2 Gio ; tout : 50,6 Gio. **Au
   palier de la séance 1** de la campagne dédiée (PLAN_EXPERIENCES.md §0.2 et §(d),
   MODULATIONS.md §6.1, amendement 5) : priorité 1 : 47,6 Gio (46 rafales) ; 1 + 2 : 60,6 Gio ; à
   la cible de puissance 80 % : 106,9 et 125,7 Gio. D: avait 37 Gio libres le 2026-12-03 à 6 h 40,
   31 à 35 Gio entre 7 h 30 et 8 h (autres agents) : **le palier ne tient pas sur D: si les jeux y
   restent**. Mode de traitement (décision de l'orchestrateur du 2026-12-03) :
   - **(B), PAR DÉFAUT : captures brutes CONSERVÉES sur la machine de calcul (ai1).**
     `lab-run.sh … --offload` décharge chaque étape JUSTE APRÈS son analyse locale et son contrôle
     `check_run.py` (l'émetteur est alors arrêté), vérifie taille et SHA-256 de chaque fichier des
     deux côtés, écrit `<étape>/offload.json`, et seulement alors supprime `luma.raw` /
     `chroma.raw` en local (`research/lab/tools/remote/vqremote.sh`, §4, §7, §9). `vqlab codes` tourne sur
     la machine de calcul après coup ou en parallèle de la séance (`vqremote.sh codes`), avec
     exactement les options de `lab-run.sh --codes` ; tout autre décodeur reste rejouable
     (`vqremote.sh fetch-raw`). Espace local occupé au plus : une rafale (≤ 2,98 Gio) + les
     rapports (≈ 8 Mio par étape) ; `lab-run.sh` exige en plus 2 Gio de marge, soit **≈ 5 Gio
     libres suffisent** tant que les déchargements réussissent. Durée de la série du palier
     (CALCUL à partir des TESTS de transport du §8.3) : ≈ 1 h 40 à 2 h 50 (≈ 1 h 25 à 2 h 30 de
     capture et d'analyse + 12 à 16 min de déchargement) ; codes ensuite sur la machine de calcul
     (§8.3, §9) : ≈ 20 min par rafale sur la machine libre (8 fils), 54 min sur 2 fils tant qu'un
     autre travail l'occupe (TEST sur une rafale 720p simulée), soit ≈ 13 h 30 à 37 h pour les 41
     rafales du palier (CALCUL) : le verdict à codes souples attend ces calculs, le verdict RS dur
     non.
   - (A) **sur décision explicite de l'utilisateur seulement** : `--codes --drop-raw` sur chaque
     étape A-m* (codes juste après l'analyse, puis `luma.raw` DÉTRUIT ; une rafale sur le disque à
     la fois ; rejeu d'autres décodeurs IMPOSSIBLE pour ces jeux, contraire au principe de rejeu ;
     série du palier ≈ 5 h 30 à 8 h 40).
   - (C) inchangé : libérer au moins 15 Gio de plus sur D:, série du palier ≈ 1 h 25 à 2 h 30,
     puis codes en local après la séance (≈ 4 à 6 h).
   Ne rien supprimer sur D: sans l'accord de l'utilisateur (jeux simulés régénérables de
   `D:/dev/VORQALUX/work/lab/corrections/`, 14 Go, par exemple).
1 bis. **Machine de calcul (mode B)**, sans l'utilisateur, avant la séance :
   ```bash
   # Valeurs PRIVÉES (compte, adresse, clé) : dans session.env seulement, jamais dans le dépôt.
   # Apostrophes obligatoires autour de « ~ » : sinon Git Bash le remplace par le dossier LOCAL
   # (/c/Users/…), que vqremote.sh refuse (code 2).
   $R --set "OFFLOAD_SSH=ssh -i <clé> -o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=30 <compte>@<machine>" \
      --set 'OFFLOAD_LAB=~/vorqalux-lab' --set 'OFFLOAD_DIR=~/vorqalux-lab/data' \
      --set 'OFFLOAD_TOOLCHAIN=<dossier distant contenant rustup/ et cargo/bin>'
   $Q build --env $VQLAB_SESSION/session.env        # sources suivies + registre cargo local → vqlab release (hors ligne)
   $Q check-build --env $VQLAB_SESSION/session.env  # refusé (code 7) si les sources locales ont changé depuis
   ```
   `build` enregistre dans `$OFFLOAD_LAB/build.json` le commit, l'empreinte des sources et celle
   du binaire ; `codes` et `equiv` refusent un binaire construit sur d'autres sources (code 7 :
   relancer `build`). Si un travail prioritaire tourne sur la machine de calcul (`OFFLOAD_BUSY`,
   défaut « vorqalux-lab logical|vorqalux logical|t09_volume »), cargo et vqlab y tournent en `nice -n 19` sur 2 fils
   et les heures sont notées. Contrôle d'équivalence (fait le 2026-12-03, §8.3) : sur une étape
   simulée gardée en local, `$Q equiv <étape>` rejoue `analyze` et `codes` sur la machine de
   calcul et compare champ par champ (`compare_runs.py`).
2. **Binaires** (aucune fenêtre) :
   ```bash
   source tools/env.sh && export CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/lab
   (cd research/lab && cargo build --offline --release -p vqlab -p lab-tx)
   (cd research/lab/android && ./gradlew --offline assembleDebug)    # APK de capture
   ```
3. **Campagnes et plan** à jour et valides :
   ```bash
   python -I -X utf8 research/lab/tools/seance1/gen_campaigns.py --check          # « à jour »
   for f in research/lab/campaigns/seance1/*.json; do $V validate $f | tail -1; done
   $R --list
   ```
4. **Répétition rapide** (SIMULATION, ≈ 1 min, sans matériel) :
   `$R --session D:/dev/VORQALUX/work/lab/seance1_repetition/avant --step A-b2 --simulate --drop-raw`
   → doit finir par `== A-b2 : ALERTE (SIMULATION) ==` (les alertes viennent des pertes
   d'images simulées). Mode B : même commande avec `--offload` à la place de `--drop-raw` (après
   avoir copié `session.env` dans le dossier de répétition) → `vérifié des deux côtés`, puis
   `[OK] déchargé, vérifié` dans le contrôle relancé.

## 1. Téléphone branché (l'utilisateur branche et déverrouille)

Demander : « Branchez le Galaxy S24+ en USB et déverrouillez-le. »

```bash
adb devices                                              # $S doit être « device » (la liaison décroche : lab-run.sh tente « adb reconnect offline » avant chaque étape)
adb -s $S shell dumpsys activity activities | grep -m1 topResumedActivity   # pas com.vorqalux.app (com.vorqalux.receiver avant IND-I2-13)
adb -s $S install -r -g research/lab/android/app/build/outputs/apk/debug/app-debug.apk
adb -s $S $A -a com.vorqalux.lab.PROBE
adb -s $S exec-out run-as com.vorqalux.lab cat files/probe.json > $VQLAB_SESSION/probe.json
adb -s $S $A -a com.vorqalux.lab.BENCH --es mib 4096 --es req_id bench1      # ≈ 4 Gio écrits puis effacés
until adb -s $S exec-out run-as com.vorqalux.lab cat files/status.json | grep -q '"req_id":"bench1","storage"'; do sleep 2; done
adb -s $S exec-out run-as com.vorqalux.lab cat files/diskbench.json > $VQLAB_SESSION/diskbench.json
$R --set SERIAL=$S
```

Si l'application `com.vorqalux.app` (`com.vorqalux.receiver` avant IND-I2-13) est au premier plan, il tient la caméra : demander à
l'utilisateur de le quitter (ou `adb -s $S shell input keyevent KEYCODE_HOME`). Séance 1 : le
téléphone se verrouille si l'application est tuée (réinstallation) et la caméra est coupée écran
verrouillé : **ne pas réinstaller en séance** ; `lab-run.sh` vérifie avant chaque étape
`mWakefulness=Awake`, l'écran de verrouillage et l'activité au premier plan (code 20 et la phrase
à dire à l'utilisateur sinon).

Probe du Galaxy S24+ (2026-12-03) : 4080 × 3060, 4000 × 3000, 3840 × 2160, 2560 × 1440 à 30 i/s ;
1920 × 1080, 1280 × 720, 640 × 480 à 60 i/s ; **960 × 540 n'est pas offert** (A-m7, A-d7, B-m7 à
retirer des séries).

Vérifier dans `probe.json` (caméra arrière principale) et noter dans le rapport :
- tailles YUV 3840 × 2160 et 1920 × 1080 annoncées à 30 i/s, 1920 × 1080 à 60 i/s : sinon
  supprimer les étapes A-c3, A-c4, B-c3 (60 i/s) ;
- `MANUAL_SENSOR`, plage de pose couvrant 4 à 12 ms, plage d'ISO ;
- base de temps `REALTIME`.

Dans `diskbench.json` : débit d'écriture soutenu. **En dessous de ≈ 250 Mio/s**, une rafale 4K de
377 images (2,91 Gio) dépassera la réserve de tampons : faire A-b1 quand même et regarder
`pool_drops` ; s'il y en a, filmer les campagnes 4K en deux sous-plages (`--from/--to`, deux
étapes `--suffix p1`, `--suffix p2`).

## 2. Émetteur (prévenir l'utilisateur : plein écran)

```bash
$TX displays                      # index de l'écran A (3200×2000), fréquence exacte, « HDR actif oui/non »
$R --set DISPLAY_A=<index lu>     # le 2026-12-03 : 1 (et non 0) ; écran B : --set DISPLAY_B=N
DA=<index lu>                     # pour les commandes lab-tx ci-dessous
```

L'index n'est jamais écrit en dur : il dépend des écrans branchés. Sans `DISPLAY_A`,
`lab-run.sh --play` prend l'unique écran de la résolution de l'étape dans `lab-tx displays` et
vérifie qu'un index donné a bien cette résolution.

Demander : « Je vais afficher des mires en plein écran sur l'écran du portable pendant environ
20 s ; ne touchez pas au PC (Échap arrête). » Puis l'auto-test plein écran (octets affichés
identiques au rendu du cœur, tolérance 0) :

```bash
$TX selftest research/lab/campaigns/seance1/modulations_ecranA.json --display $DA \
    --conditions bin-c1,pam4-c2,p1d3-c1,bin-c2-rs,mix1248-prop-rs --report $VQLAB_SESSION/selftest_modulations_A.json
$TX selftest research/lab/campaigns/seance1/photometrie_ecranA.json --display $DA \
    --conditions aplats-33-srgb,aplats-9-r,pam16-c8 --report $VQLAB_SESSION/selftest_photometrie_A.json
```

Exiger « RÉSULTAT : RÉUSSI » (code 0). En cas d'échec : ne pas filmer ; consigner les écarts
(`--save DIR` pour les images) et s'arrêter (EMETTEUR.md §5).

## 3. Cadrage et réglage de séance

Demander : « Posez le téléphone **en paysage** sur un support stable, objectif principal face à
l'écran du portable, à environ 25–35 cm, de sorte que l'écran remplisse presque toute la hauteur de
l'image ; évitez les reflets (lampe derrière vous, pas face à l'écran). »

Aide au cadrage (2 min de mire plein écran, aperçu sur le téléphone) :

```bash
adb -s $S $A -a com.vorqalux.lab.PREVIEW --es size 1920x1080 --es fps 30
$TX play research/lab/campaigns/seance1/photometrie_ecranA.json --display $DA --seconds 120 &
```

L'utilisateur ajuste jusqu'à : quatre marqueurs entièrement visibles avec une marge, écran à 93 à
97 % de la hauteur de l'image (« Cadrage » au début de ce document ; « ≈ 90 % » avant le
2026-12-03), image droite (rotation ≲ 3°), téléphone parallèle à l'écran, netteté
maximale dans la surimpression (`status.json` → `sharpness` pour la relever). Plus rapide : la
boucle `$R --cadrage --play` (une consigne chiffrée par essai). Attendre la fin de
`lab-tx` (ou Échap), puis l'étape de réglage : pose de séance 8 ms, ISO **déduit de l'exposition
automatique** (aucun ISO dans `session.env` à ce stade) :

```bash
$R --step A-reglage --play
```

Lire `$VQLAB_SESSION/A-reglage/check.txt` :
- `sensor_px_per_screen_px` entre 0,40 et 0,54 (1080p, écran A ; fenêtre de validité de la
  séance 1), sinon recadrer ; **cible depuis le 2026-12-03 : 0,50 à 0,525** (1,00 à 1,05 en 4K) ;
  au-dessus de ≈ 0,535, les marqueurs sortent de l'image 3840 × 2160 ;
- `iso_median` (ISO déduit), `focus_distance_median_dpt` (mise au point verrouillée) ;
- `ramp_white_y` < 250 et `ramp_white_y − ramp_black_y` ≥ 80.

Figer les réglages de séance (l'ISO arrondi à la valeur effective, la mise au point en dioptries
pour que toutes les étapes, 4K comprises, aient la même) :

```bash
$R --set EXPOSURE_US=8000 --set ISO=<iso_median> --set FOCUS=<focus_distance_median_dpt>
$R --step A-reglage --suffix fixe --play     # vérifie le verrouillage avec ISO et mise au point manuels
```

Blanc écrêté (`ramp_white_y` ≥ 250) : ISO ÷ 2 (`--set ISO=…`) et refaire `--suffix fixe2`.
Dynamique < 80 : ISO × 2. Si la mise au point fixe donne une image moins nette (netteté de
`status.json` nettement plus faible qu'en `auto`), revenir à `--set FOCUS=auto`.

## 4. Étapes de mesure

Chaque commande dure ≈ 30 s de plein écran et de capture (rafale ≈ 11–13 s + chauffe et
verrouillage), puis le rapatriement et l'analyse sans écran (1080p : 1 à 2 min ; 4K : plusieurs
minutes, §8) et, en mode B (§0), le déchargement vérifié : **ajouter `--offload` à chaque
commande `$R --step …` du tableau** (≈ 40 à 55 s pour une rafale 4K de 2,89 Gio, ≈ 15 à 20 s en
1080p, CALCUL d'après les TESTS du §8.3). Dire à l'utilisateur « capture » avant, « terminé »
après : **ne pas toucher le téléphone pendant la capture**, ni entre les deux captures d'une même
paire 4K / 1080p.

**Aucun transfert pendant l'affichage plein écran.** Le déchargement se fait APRÈS la capture,
dans la même commande, l'émetteur arrêté (`lab-run.sh` attend la fin de `lab-tx` lancé par
`--play`), jamais en arrière-plan de l'étape suivante : ne pas lancer `$Q offload` dans un autre
terminal pendant une capture. Si l'émetteur a été lancé à part (`$TX play … &`), `vqremote.sh`
refuse de transférer tant que `lab-tx.exe` tourne (code 9) : décharger ensuite, émetteur arrêté,
par `$Q offload $VQLAB_SESSION` (reprise idempotente de toutes les étapes non encore déchargées).

**Séance réorganisée (après la séance 1)** : le rapatriement (≈ 14 Mio/s, 3,6 min par rafale 4K de
3 Gio PC au repos) domine la durée et n'exige pas l'utilisateur. Filmer les étapes de la présence
avec `--defer-pull` (la première avec `--reserve-for <étapes de la série>` : place et plafond du
téléphone), puis, l'utilisateur parti, `$R --finish $VQLAB_SESSION --offload` (§A). **Limite
depuis le 2026-12-03 : le garde-fou des rafales non rapatriées** (« Garde-fous de capture » au
début de ce document, code 27) refuse toute rafale qui porterait le non-rapatrié au-delà de 8 Gio,
seuil que la série du tableau (A-b1 2,91 Gio, A-b2, A-d1, A-d3, série 8 bis…) dépasse vite. Prévoir
donc, AVANT la séance, des `$R --finish $VQLAB_SESSION` entre les paquets de ≤ 8 Gio (téléphone sur
son support, l'utilisateur n'a rien à faire ; ≈ 7 min 20 s par paquet de 8 Gio à 18,7 Mio/s,
CALCUL), ou `--allow-unpulled` décidé à l'avance et assumé (le 2026-12-03 : 337 images perdues
avec ≈ 15 Go non rapatriés) ; jamais une décision prise au moment du refus. Une rafale
ratée se voit sans rapatriement : code de sortie, `tx_check.json` (émetteur), `status_end.json`
(bilan de l'application) ; l'analyse, elle, vient après `--finish`.

| # | Commande | Ce que fait l'utilisateur | Priorité |
|---|---|---|---|
| 1 | `$R --step A-a1 --play` | rien (HDR ACTIF exigé : `lab-run.sh` le vérifie dans `lab-tx displays` avant la rafale, code 25 sinon) | 1 |
| 2 | - | **désactiver le HDR** de l'écran du portable (Win + Alt + B, ou Paramètres > Affichage > HDR) ; contrôle : `$TX displays` → « HDR actif non » | 1 |
| 3 | `$R --step A-a2 --play` | rien (HDR INACTIF exigé, vérifié de même) | 1 |
| 4 | - | choix de l'état HDR pour la suite (PLAN §(a), décision 2 : comparer `pam16-c16` et `aplats-17-lin` dans les deux `check.txt`) ; si « actif » est retenu, le faire réactiver et vérifier ; donner ensuite `--hdr on` ou `--hdr off` à chaque étape (la séance 1 du 2026-12-03 a filmé A-d1 HDR ACTIF, A-a1 / A-a2 n'ayant pas été faites) | 1 |
| 5 | `$R --step A-b1 --play` | rien ; ne plus toucher le téléphone jusqu'à la ligne 9 comprise | 1 |
| 6 | `$R --step A-b2 --play` | rien | 1 |
| 7 | `$R --step A-d1 --play` | rien | 1 |
| 8 | `$R --step A-d3 --play` | rien | 1 |
| 8 bis | Verdict multi-récepteurs, campagne dédiée (19 états par condition), **tours de répétitions au palier de la séance 1** : série ci-dessous (A-m1 ×8, A-m5 ×3, A-m3 ×3, A-m6 ×22, A-m7 ×1 si `probe.json` annonce 960 × 540 ; A-m2 ×1 et A-m4 ×3, ordre inverse, au tour 2). Une capture en ÉCHEC se refait avec le même `--rep` et `--suffix bis` (l'ÉCHEC est écarté) ; **ne jamais refaire une capture qui n'est pas en ÉCHEC** : la refaire l'AJOUTE (amendement 5). Une taille refusée par l'application, sautée ou toute en ÉCHEC : **toutes les paires sortent « incomplet »** (sauf taille non annoncée par `probe.json`) | rien ; prévenir de la durée de la série (mode B : ≈ 1 h 40 à 2 h 50 avec les déchargements ; mode A : ≈ 5 h 30 à 8 h 40 avec `--codes`, §0) | 1 (A-m2, A-m4 : 2) |
| 9 | `$R --step A-d5 --play`, `A-d6`, `A-d2`, `A-d4` (campagne générale : lecture par famille aux autres tailles, contrôle de dérive de la campagne générale ; reclassées le 2026-12-03, MODULATIONS.md §6.1, amendement 3) ; `A-d7` en priorité 3 | rien | 2 |
| 10 | `$R --step A-c1 --play` | rien | 1 |
| 11 | `$R --step A-c3 --play` | rien | 1 |
| 12 | `$R --step A-c2 --play`, `A-c4`, `A-c5` | rien | 2 |
| 13 | - | brancher l'écran B, le mettre à 74,973 Hz ; `$TX displays` ; `$R --set DISPLAY_B=N` ; recadrer sur l'écran B (§3 avec `photometrie_ecranB.json`, `--display N`) | 3 |
| 14 | `$R --step B-reglage --play`, puis `--set ISO=… --set FOCUS=…` (valeurs propres à l'écran B) | rien | 3 |
| 15 | `$R --step B-a1 --play`, `B-b1`, `B-b2`, `B-d1`, `B-d3`, `B-d2`, `B-c1`, `B-c3` | rien ; pas de mouvement entre B-b1/B-b2 et B-d1/B-d3 | 3 |

Série 8 bis (mode de traitement `M` du §0 : `M="--offload"` pour (B), le défaut ;
`M="--codes --drop-raw"` pour (A), sur décision explicite ; vide pour (C)) : tours n = 1, 2, … ;
chaque étape tant que n ne dépasse pas sa colonne `repetitions_s1` ; les ordres inverses au tour
2 ; A-m7 retirée (960 × 540 n'est pas offert par le Galaxy S24+, probe du 2026-12-03) :

```bash
M="--offload"
step() {  # 0 : fait ; 1 ou 2 : ÉCHEC ou erreur (arrêt ; 2 vient aussi d'un réglage OFFLOAD_* invalide :
          # étape valide, brut gardé, corriger session.env) ; 3 à 13 : étape valide, déchargement à reprendre
  $R "$@" --play $M; rc=$?
  [ $rc -ge 3 ] && echo "== déchargement à reprendre ($*, code $rc) : brut gardé en local" && rc=0
  return $rc
}
for n in $(seq 1 22); do
  for s in A-m1 A-m5 A-m3 A-m6; do
    k=$(awk -F'\t' -v s=$s '$1 == s { print $15 }' research/lab/campaigns/seance1/plan.tsv)
    [ "$n" -le "$k" ] || continue
    step --step $s --rep $n || break 2
  done
  if [ "$n" = 2 ]; then
    step --step A-m2 --rep 1; for i in 1 2 3; do step --step A-m4 --rep $i; done
  fi
done
$Q offload $VQLAB_SESSION     # mode B : reprend les déchargements en échec (idempotent, rien n'est recopié) ;
                              # bilan par étape, code 8 si un brut reste en local sans copie vérifiée (ÉCHEC)
$Q verify $VQLAB_SESSION      # relit les SHA-256 de chaque copie distante (status ne lit que offload.json)
$Q status $VQLAB_SESSION      # où est chaque brut, quelles étapes ont leurs codes
```

Une étape en ÉCHEC arrête la série (`break 2`) : la refaire (`--rep n --suffix bis`), puis relancer
la boucle à partir du tour n (`lab-run.sh` refuse de refaire une répétition dont le dossier
existe déjà). Un déchargement en échec (machine injoignable, transfert interrompu, espace
distant insuffisant…) n'arrête pas la série : le brut reste en local et `lab-run.sh` refuse
l'étape suivante quand D: n'a plus la place d'une rafale + 2 Gio ; reprendre alors
`$Q offload $VQLAB_SESSION` entre deux étapes (jamais pendant une capture).
Codes en parallèle de la séance (mode B, facultatif) : dans un autre terminal, `$Q codes
$VQLAB_SESSION` ne fait que lancer `vqlab codes` SUR LA MACHINE DE CALCUL pour les étapes déjà
déchargées puis rapatrier les petits fichiers de résultats (quelques Mio) : il ne charge pas le PC
de capture ; le relancer à la fin pour les dernières étapes (les étapes faites sont sautées).

Après chaque étape, lire la dernière ligne de `lab-run.sh` (`== <étape> : OK | ALERTE | ÉCHEC`) et
`check.txt` (§5). Une étape en **ÉCHEC** se refait avec `--suffix bis` (l'ancien dossier est
gardé). Pour enchaîner plusieurs étapes sans `--play` (émetteur lancé à part en boucle) :
`$TX play <campagne> --display $DA --seconds 600 --log $VQLAB_SESSION/tx_<campagne>.jsonl &` puis
`$R --step … --txlog $VQLAB_SESSION/tx_<campagne>.jsonl` ; l'émetteur doit alors afficher la
campagne de l'étape.

Lancer l'émetteur à part est aussi la voie pour une **sous-plage** (`--from/--to` de `lab-tx`) :
passer les mêmes `--from/--to` à `lab-run.sh` pour que les critères tiennent compte d'un tour
partiel.

## 5. Critères de validité d'une capture (`check.txt`, `check_run.py`)

| Critère | Exigé | Sinon |
|---|---|---|
| taille de capture | celle de l'étape | ÉCHEC : refaire |
| volume `luma.raw` (et `chroma.raw`) | exactement images × plan ; brut déchargé (mode B) : taille enregistrée dans `offload.json`, vérifiée des deux côtés → « déchargé, vérifié » | ÉCHEC : rapatriement corrompu, refaire `pull-capture.sh` (§7) ; brut absent SANS `offload.json` vérifié : ÉCHEC |
| réglages confirmés | `settings_confirmed` ≠ false, `stats.json` ok | ÉCHEC : §6.1 |
| pose effective | médiane à ± 2 % de la demande | ÉCHEC : §6.1 |
| images perdues | ≤ 1 % (`dropped_before`) | ALERTE jusqu'à 5 %, ÉCHEC au-delà (disque, chauffe : `pool_drops`, `thermal_end`) |
| cadence capteur | ± 1 % de la cadence visée | ALERTE (noter `sensor_fps`) |
| mise au point stable | écart ≤ 0,05 dioptrie | ALERTE |
| verrouillage géométrique | ≥ 95 % des images | ALERTE ; ÉCHEC sous 80 % : §6.2 |
| identification | ≥ 90 % des images | ALERTE ; ÉCHEC sous 50 % : §6.3 |
| résidu d'homographie | médiane ≤ 2 px capteur | ALERTE (bougé, reflet sur un marqueur) |
| blanc non écrêté | Y caméra de la plage 255 < 250 | ALERTE : baisser l'ISO pour la suite |
| dynamique | Y(255) − Y(0) ≥ 80 | ALERTE : monter l'ISO |
| tour complet | toutes les conditions de la campagne vues | ÉCHEC (rafale trop courte, émetteur arrêté trop tôt, mauvaise campagne affichée) |
| états captés (cadence sûre) | `fraction_states_clean` ≥ 0,95 aux cadences ≤ f_caméra / 2 | ALERTE : pose trop longue, image perdue ou mouvement ; à expliquer, pas à refaire d'office |
| avertissements de l'analyse | aucun | ALERTE : lire `analyse/summary.txt` |

Une étape « temps » (c) a par construction des conditions sous 0,95 aux cadences rapides : seules
celles à ≤ f_caméra / 2 sont contrôlées. Une capture ALERTE est gardée ; son défaut est écrit dans
le rapport à côté de chaque chiffre qui en dépend.

## 6. Que faire si le verrouillage échoue

### 6.1 Verrouillage des réglages caméra (`REFUSED`, `DONE_FAIL`, `settings_confirmed: false`)

1. Lire le message (`lab-run.sh` l'affiche ; `status.json` → `last_command`, `last_result`).
   Refus à la validation (taille, cadence, pose ou ISO hors des plages de `probe.json`, budget
   disque) : corriger le paramètre, ne pas forcer.
2. « réglages manuels non confirmés » (pose et ISO non confirmés en 3 s) : refaire une fois
   (`--suffix bis`) ; puis allonger la chauffe (`--extra warmup_ms=3000` ; ce n'est PAS le remède
   d'un émetteur en retard, qui est `--tx-delay`, §7) ; puis vérifier que l'ISO
   demandé est un ISO annoncé (arrondir à une valeur ronde : 100, 200, 400, 800…).
3. Mise au point non verrouillée (AF sur une mire qui change) : passer en dioptries
   (`--focus <dpt>` ou `--set FOCUS=<dpt>` avec la valeur du réglage), ou `--focus infinity` à
   plus d'un mètre.
4. Ne jamais garder une rafale `settings_confirmed: false` pour une comparaison : les premières
   images n'auraient pas la pose demandée.

### 6.2 Verrouillage géométrique (`frames_locked` faible)

Les marqueurs ArUco ne sont pas trouvés. Vérifier dans `analyse/frames.csv` la colonne `markers`
et `rms_px` : (1) cadrage (les quatre marqueurs entiers, avec une marge, l'écran pas coupé par le
bord) ; (2) reflets ou plage saturée sur un coin (tourner légèrement le téléphone, baisser l'ISO) ;
(3) netteté (refaire la mise au point, `FOCUS=auto` puis réglage) ; (4) trop loin (en 1080p,
le côté d'un marqueur doit dépasser ≈ 10 px capteur, ≈ 58 px attendus sur A). Refaire l'étape.

### 6.3 Identification (en-têtes ou règles illisibles)

`frames.csv` : `header_top`, `header_bottom`, `foreign_headers`, `ruler_rows`,
`clean_row_fraction`. En-têtes « étrangers » : l'émetteur affiche une autre campagne, un autre
écran ou une autre cadence : vérifier la commande `lab-tx` et le `--screen/--refresh` de
l'analyse (`run.json`). Règles illisibles : téléphone en portrait (refaire en paysage), flou de
bougé (support), pose trop longue pour la cadence (rangées toutes mélangées : voir la pose dans
`check.txt`). Moiré sur les en-têtes : éloigner ou rapprocher légèrement.

## 7. Incidents

- **Téléphone pas prêt** (code 20 de `lab-run.sh`) : le message dit quoi demander
  (rebrancher le câble, déverrouiller sans bouger le téléphone, rouvrir l'application) ; relancer
  la même commande. Une rafale déjà envoyée n'est jamais perdue de vue : `run.json`,
  `finish.json` et `PULL_PENDING` sont écrits avant la commande CAPTURE. `status.json` figé
  pendant une rafale alors que le téléphone répond (téléphone verrouillé, application gelée :
  rafale écourtée ou partielle) : faire déverrouiller, refaire l'étape avec `--suffix bis` ;
  l'étape interrompue est « À VÉRIFIER » et `--finish` tranchera plus tard (jeu complet écourté :
  rapatrié ; partiel : code 26 ; absent : étape close), ou `$R --discard
  $VQLAB_SESSION/<étape>` la libère (téléphone déverrouillé ; une rafale encore en cours est
  d'abord arrêtée par STOP). adb « offline » ou câble PENDANT une rafale : ce n'est pas un gel,
  `lab-run.sh` tente un `adb reconnect offline` et attend le résultat jusqu'au délai de la rafale
  (1,5 × durée + chauffe + 45 s) ; au-delà, code 20 « À VÉRIFIER » : faire rebrancher, puis
  `--finish`. `pull-capture.sh $S --list` montre les jeux présents.
- **Rapatriement en échec ou interrompu** (codes 20, 21) : le jeu reste sur le téléphone, `run.json`
  est écrit. Reprendre : `$R --finish $VQLAB_SESSION/<étape>` (ou la séance) : rapatriement
  vérifié (tailles, SHA-256), suppression contrôlée, analyse, contrôle. Jamais de DELETE par
  `am broadcast` (ignoré sans erreur quand l'activité n'est pas au premier plan, séance 1) :
  `adb -s $S $A -a com.vorqalux.lab.DELETE --es set <jeu> --es req_id <id>`, puis vérifier
  `status.json` (`last_command`) et `pull-capture.sh $S --list`.
- **Émetteur en retard** (code 23, `tx_check.json` « NON COUVERT » ; le 2026-12-03 : affichage
  1,2 s après le début de la capture avec `sleep 3`) : refaire l'étape tout de suite avec
  `--suffix bis` et, selon `tx_check.json` → `raisons` : avance insuffisante → `--tx-margin 2`
  avec un lab-tx qui donne le signe d'affichage (sortie « affichage constaté » ; `--tx-delay` n'a
  alors AUCUN effet), `--tx-delay 9` avec un binaire qui ne le donne pas (« délai fixe ») ;
  émetteur arrêté avant la fin → `--tx-tail 8`. « PARTIEL » (≤ 5 % de la rafale) : ALERTE, étape
  gardée. `lab-run.sh` attend la première image présentée : ligne `first_present` du journal ou
  ligne « lab-tx : première image présentée » (lab-tx du lot C, 2026-12-03, qui vide aussi sa
  ligne `start` : le signe est alors attendu jusqu'à `--tx-max`, 30 s, puis lab-tx est arrêté) ;
  un binaire plus ancien tamponne tout son journal (1 Mio) : délai fixe `--tx-delay` (6 s). La
  couverture est contrôlée APRÈS la rafale par le journal et les horodatages capteur (horloges
  reliées par `/proc/uptime` du téléphone et le QPC du PC, à défaut `first_present.unix_ms`) ;
  si `lab-run.sh` a été interrompu avant, `--finish` fait ce contrôle après coup (ancres prises
  alors, valables tant que ni le PC ni le téléphone n'ont redémarré). lab-tx encore en marche
  `--seconds` + 15 s après son lancement : arrêté par `lab-run.sh` (la rafale est déjà consignée).
- **`lab-tx` s'arrête** (code 1, `lab-tx.out`) : lire le message (écran introuvable, erreur
  graphique) ; ne pas relancer en boucle.
- **Chauffe** (`status.json` → `thermal`, `check.txt` → `thermal_end`) : au-delà de
  « moderate », faire une pause écran du téléphone éteint ; une étape 4K laisse l'aperçu en
  1080p (`lab-run.sh` l'y remet).
- **Espace disque** : `lab-run.sh` refuse l'étape ; libérer (§0) avant de continuer (mode B :
  d'abord `$Q offload $VQLAB_SESSION`, qui décharge les étapes restées en local).
- **Déchargement en échec** (mode B ; l'étape reste valide, le brut reste en local, rien n'est
  supprimé ; `$Q offload <étape | séance>` reprend sans recopier ce qui est déjà vérifié). Codes
  de sortie de `lab-run.sh --offload` et de `vqremote.sh` : 2 réglage invalide (`OFFLOAD_SSH`
  absent, `~` développé en local, destination qui est la source elle-même ou se trouve dans la
  séance : corriger `session.env`) ; 3 machine de calcul injoignable (réseau, machine éteinte :
  vérifier `OFFLOAD_SSH`, reprendre plus tard) ; 4 espace insuffisant sur la machine de calcul
  (`df -h`, libérer `$OFFLOAD_DIR`) ; 5 vérification de taille ou de SHA-256 en échec (copie
  écartée, refaire `offload` ; si le brut n'est plus en local et que la copie distante est
  altérée : `verify` le dit, `fetch-raw` refuse d'écrire, l'étape est à refaire), OU fichier
  local différent de l'empreinte attestée par `offload.json` (brut rapatrié puis modifié), OU
  fichier déjà présent avec un autre contenu sur la destination (autre séance de même nom) :
  rien n'est copié, écrasé ni supprimé ; 6 transfert interrompu ou erreur d'entrée-sortie (les
  `.part` distants ne sont jamais pris pour des copies : reprendre) ; 7 binaire distant construit
  sur d'autres sources (`$Q build`) ; 8 étape non éligible (ÉCHEC : à refaire, jamais déchargée
  par défaut ni supprimée ; brut local non conforme à `meta.json` ; analyse ou contrôle absents)
  et, pour une séance entière, « un brut reste en local sans copie vérifiée » (bilan affiché) ;
  9 l'émetteur `lab-tx` tourne (décharger après) ; 10 espace local insuffisant pour `fetch-raw` ;
  11 commande distante (cargo, vqlab) en échec ; 12 équivalence hors tolérance ; 13 une autre
  commande `vqremote.sh` travaille déjà sur cette étape (verrou `<étape>/.vqremote.lock`,
  libéré à la fin de cette commande, même tuée).
  **Jamais d'écrasement silencieux** : `offload` ne remplace un fichier distant existant que s'il
  diffère de l'empreinte attestée alors que le fichier local la respecte (réparation d'une copie
  altérée) ; dans tout autre cas il faut `--replace`, décision explicite de l'utilisateur, et
  l'ancienne copie distante est gardée à côté (`<fichier>.remplace-<date>`). De même `fetch-raw`
  n'écrase jamais un fichier local présent et différent (`--replace` : gardé à côté,
  `<fichier>.avant-rapatriement-<date>`).
  Un `offload.json` atteste une copie vérifiée À SA DATE : `check_run.py`, `bilan.py` et
  `$Q status` ne relisent pas la copie distante ; `codes` et `fetch-raw` la revérifient (SHA-256)
  avant de s'en servir, `$Q verify $VQLAB_SESSION` le fait à la demande et **précède toute
  décision de nettoyage** ; ne supprimer aucun jeu de `$OFFLOAD_DIR` sans décision de
  l'utilisateur (le brut n'existe plus ailleurs).
- **Arrêt d'une rafale** : `adb -s $S $A -a com.vorqalux.lab.STOP --es req_id stop1` (vérifier `status.json`).

## 8. Répétition générale (SIMULATION, 2026-12-02)

Toutes les étapes du plan ont été exécutées avec `--simulate` (canal `typical` de `vq-sim` :
flou 1 px, vignettage, reflets, lecture 20 ms, temps de réponse 3 ms, pertes d'images),
`vqlab` de `D:/dev/VORQALUX/.target/lab/release/`, session
`D:/dev/VORQALUX/work/lab/seance1_repetition/sim1` (rapports gardés, `luma.raw` supprimés par
`--drop-raw`). **Aucun chiffre de ce paragraphe n'est une mesure physique.**

Commande type : `research/lab/tools/lab-run.sh --session D:/dev/VORQALUX/work/lab/seance1_repetition/sim1 --step <étape> --simulate --drop-raw`.

Résultat : **23 étapes sur 23 enchaînées** (simulation → analyse → multirésolution ÷ 2 pour les
4K → critères), aucune en ÉCHEC, tous les tours complets, volume de `luma.raw` exactement égal au
volume prévu (`vq-sim` n'écrit que la luminance : le volume « avec chroma » des étapes (a), 0,97
et 1,03 Gio, n'est pas répété). Durée totale par étape = simulation (à la place de capture +
rapatriement) + analyse, sur le portable partagé avec d'autres agents.

| Étape | Capture | Images | Volume (Gio) mesuré / prévu | Durée (s) | Verrouillées / identifiées / analysées | Verdict (SIMULATION) |
|---|---|---|---|---|---|---|
| A-reglage | 1920x1080 à 30,00 i/s | 62 | 0,12 / 0,12 | 9 | 62 / 62 / 62 | ALERTE : états captés proprement (tour partiel) |
| A-a1 | 1920x1080 à 30,00 i/s | 335 | 0,65 / 0,65 | 42 | 335 / 335 / 335 | ALERTE : images perdues, états captés proprement |
| A-a2 | 1920x1080 à 30,00 i/s | 335 | 0,65 / 0,65 | 33 | 335 / 335 / 335 | ALERTE : images perdues |
| A-b1 | 3840x2160 à 30,00 i/s | 377 | 2,91 / 2,91 | 131 | 377 / 377 / 377 | ALERTE : images perdues, états captés proprement |
| A-b2 | 1920x1080 à 30,00 i/s | 377 | 0,73 / 0,73 | 53 | 377 / 377 / 377 | ALERTE : images perdues, états captés proprement |
| A-c1 | 1920x1080 à 29,41 i/s | 323 | 0,62 / 0,62 | 45 | 323 / 320 / 323 | ALERTE : images perdues |
| A-c2 | 1920x1080 à 29,41 i/s | 323 | 0,62 / 0,62 | 74 | 323 / 309 / 323 | ALERTE : images perdues |
| A-c3 | 1920x1080 à 59,17 i/s | 647 | 1,25 / 1,25 | 57 | 647 / 635 / 647 | ALERTE : images perdues, états captés proprement |
| A-c4 | 1920x1080 à 59,17 i/s | 647 | 1,25 / 1,25 | 66 | 647 / 630 / 647 | ALERTE : images perdues, états captés proprement |
| A-c5 | 1920x1080 à 30,00 i/s | 329 | 0,64 / 0,64 | 47 | 329 / 329 / 329 | ALERTE : images perdues |
| A-d1 | 3840x2160 à 30,00 i/s | 374 | 2,89 / 2,89 | 201 | 374 / 374 / 374 | ALERTE : images perdues, états captés proprement |
| A-d2 | 3840x2160 à 30,00 i/s | 374 | 2,89 / 2,89 | 183 | 374 / 374 / 374 | ALERTE : images perdues, états captés proprement |
| A-d3 | 1920x1080 à 30,00 i/s | 374 | 0,72 / 0,72 | 109 | 374 / 374 / 374 | ALERTE : images perdues, états captés proprement |
| A-d4 | 1920x1080 à 30,00 i/s | 374 | 0,72 / 0,72 | 91 | 374 / 374 / 374 | ALERTE : images perdues, états captés proprement |
| B-reglage | 1920x1080 à 30,00 i/s | 62 | 0,12 / 0,12 | 5 | 62 / 62 / 62 | ALERTE : avertissement, durée observée ≠ nominale (tour partiel) |
| B-a1 | 1920x1080 à 30,00 i/s | 356 | 0,69 / 0,69 | 24 | 356 / 356 / 356 | ALERTE : images perdues, états captés proprement |
| B-b1 | 3840x2160 à 30,00 i/s | 386 | 2,98 / 2,98 | 72 | 386 / 386 / 386 | ALERTE : images perdues, états captés proprement |
| B-b2 | 1920x1080 à 30,00 i/s | 386 | 0,74 / 0,75 | 37 | 386 / 386 / 386 | ALERTE : images perdues, états captés proprement |
| B-c1 | 1920x1080 à 30,00 i/s | 275 | 0,53 / 0,53 | 19 | 275 / 275 / 275 | ALERTE : images perdues |
| B-c3 | 1920x1080 à 60,00 i/s | 548 | 1,06 / 1,06 | 30 | 548 / 548 / 548 | ALERTE : images perdues, états captés proprement |
| B-d1 | 3840x2160 à 30,00 i/s | 374 | 2,89 / 2,89 | 99 | 374 / 374 / 374 | ALERTE : images perdues, états captés proprement |
| B-d2 | 3840x2160 à 30,00 i/s | 374 | 2,89 / 2,89 | 101 | 374 / 374 / 374 | ALERTE : images perdues, états captés proprement |
| B-d3 | 1920x1080 à 30,00 i/s | 374 | 0,72 / 0,72 | 33 | 374 / 374 / 374 | ALERTE : images perdues, états captés proprement |

Lecture :
- Les ALERTE viennent du canal simulé (pertes d'images de Gilbert-Elliott, 1,4 à 2,4 %, au-dessus
  du seuil de 1 % ; une image perdue prive un état de sa meilleure pose). Elles montrent que les
  critères se déclenchent ; elles ne disent rien du téléphone.
- Analyse 4K (sur machine partagée) : 33 à 128 s par étape, `multires ÷ 2` compris ; 1080p : 4 à
  60 s ; les étapes (d) sont les plus longues (décodeurs Haar). Avec le rapatriement réel (≈ 14 Mio/s
  mesurés le 2026-12-03 PC au repos, 4,5 Mio/s PC chargé), compter 4 à 14 min par étape 4K.
- `bilan.py` sur cette session (`sim1/bilan/bilan.md`) : meilleur `utile_final` simulé `bin-c3-rs`
  654,7 Kio/s en 4K (A-d1) ; les tableaux « famille » et « départage » sortent comme prévu.
- Défauts trouvés par la répétition et corrigés : (1) `lab-run.sh` appelait `python` avec des
  chemins `/d/…` illisibles par Python Windows (passage par `cygpath -m`) ; (2) en mode `--dry-run`
  les commandes adb n'étaient pas affichées ; (3) `check_run.py` échouait sur un jeu dont
  `luma.raw` a été supprimé ; (4) `run.json` est désormais écrit avant le rapatriement (reprise,
  §7) ; (5) `research/lab/tools/resonance/timing_model.py` déclarait mélangées un tiers des poses propres sur
  un horizon long (rapport de cadences non rationnel, α_max = 0) par simple arrondi : tolérance
  portée de 10⁻¹² à 10⁻⁹ (12 tests `test_resonance` toujours verts). Une étape (A-c2) a échoué une
  fois parce que le script avait été modifié pendant son exécution ; refaite (`--suffix rep`).
- Validation de `predict_temps.py` sur canal contrôlé : PLAN_EXPERIENCES.md §(c).

### 8.1 Répétition des étapes (d) avec les témoins `binary_mix` (SIMULATION, 2026-12-03)

Campagne `modulations_ecranA.json` à 28 conditions de données (témoins compris), `vqlab` de
`D:/dev/VORQALUX/.target/lab-mix/release/` (`VQLAB=…`), session
`D:/dev/VORQALUX/work/lab/phase3-mix/sim`, canal `typical`, `--simulate --drop-raw` ; machine
partagée avec d'autres agents (durées dispersées). **Aucun chiffre n'est une mesure physique.**

| Étape | Capteur | Images | Volume (Gio) mesuré / prévu | Durée simulation + analyse (s) | Verrouillées / identifiées | Verdict (SIMULATION) |
|---|---|---|---|---|---|---|
| A-d1 | 3840 × 2160 | 386 | 2,98 / 2,98 | 57 + 181 (`multires ÷ 2` compris) | 386 / 386 | ALERTE : images perdues, états captés |
| A-d5 | 2560 × 1440 | 386 | 1,33 / 1,33 | 37 + 49 | 386 / 386 | ALERTE : images perdues, états captés |
| A-d3 | 1920 × 1080 | 386 | 0,75 / 0,75 | ≈ 98 au total | 386 / 386 | ALERTE : images perdues, états captés |
| A-d6 | 1280 × 720 | 386 | 0,33 / 0,33 | 86 + 46 | 386 / 384 | ALERTE : images perdues, états captés |
| A-d7 | 960 × 540 | 386 | 0,19 / 0,19 | 75 + 20 | 386 / 362 | ALERTE : images perdues, états captés |

Les ALERTE viennent des pertes d'images simulées (2,03 %), qui privent quelques conditions de
leur meilleure pose (`fraction_states_clean` < 0,95, davantage aux petites tailles de capteur où
l'identification perd aussi des images) ; tous les tours sont complets, aucune ÉCHEC. Puis
`python -I -X utf8 research/lab/tools/seance1/multirecepteurs.py D:/dev/VORQALUX/work/lab/phase3-mix/sim`
→ `sim/bilan/multirecepteurs.md` (tableau, frontière, verdicts : MODULATIONS.md §8.7). Le rejeu
des mêmes étapes avec les décodeurs à seuils adaptés (`--analyze-arg --decoder --analyze-arg
'mix248-prop-rs=binary_mix_dd' …`, session `…/phase3-mix/sim-dd`, `--multires none`) a redonné
octet pour octet les mêmes résultats sur les conditions non rejouées (simulation déterministe).

**Version 2 (après relecture adverse, même jour)** : campagnes amendées (`mix248-prop-b-rs` à la
place de `mix248-equi` non codée, MODULATIONS.md §6.1, amendement 2), `vqlab` reconstruit avec
les intervalles par grappes d'états, session `D:/dev/VORQALUX/work/lab/phase3-mix/sim2`, étapes
A-d1, **A-d2**, A-d5, A-d3, **A-d4**, A-d6, A-d7 (ordre inverse compris, pour exercer le contrôle de
dérive). Volumes mesurés 2,98 / 2,98 / 1,33 / 0,75 / 0,75 / 0,33 / 0,19 Gio (= prévus, `luma.raw`
conformes) ; durées totales (simulation + analyse, `multires ÷ 2` compris pour A-d1 et A-d2)
8 min 02 s, 7 min 23 s, 3 min 00 s, 3 min 48 s, 3 min 05 s, 5 min 01 s, 3 min 18 s ; images
identifiées 386 partout sauf A-d6 (384) et A-d7 (362) ; toutes ALERTE (pertes simulées), aucune
ÉCHEC. `multirecepteurs.py` lit désormais A-d2 et A-d4 : aucun verdict suspendu ; verdicts et
tableau : MODULATIONS.md §8.7 (version 2). Rendu de la condition ajoutée : `vqlab --threads 8
bench-render` 120,7 états/s sur A (461,2 sur B ; `bin-c1` 128,5 et 441,8 dans la même mesure),
`lab-tx verify --conditions mix248-prop-b-rs,mix248-prop-rs` (hors écran) : 0 écart sur les trois
adaptateurs.

Rendu (`vqlab --threads 8 bench-render … --screen 3200x2000 --refresh 120 --states 20 --format
bgra`) : témoins 127 à 242 états/s sur A (≥ 451 sur B), contre 15 exigés ; `lab-tx verify` (hors
écran, sans fenêtre) : rendu GPU identique octet pour octet au cœur pour les six témoins et
`p1d3-c1-rs` sur les trois adaptateurs ; `lab-tx bench --jobs 4` (hors écran) : 62,6 à 173,9 états
soutenus par seconde pour les témoins (pics p95 dus à la machine partagée, `bin-c1` 61,6).

### 8.2 Répétition de la campagne dédiée multi-récepteurs, avec répétitions et codes (SIMULATION, 2026-12-03)

Campagne `multirecepteurs_ecranA.json` (et `_inverse`), 19 états par condition, `vqlab` de
`D:/dev/VORQALUX/.target/lab-c/release/` (`VQLAB=…`), session
`D:/dev/VORQALUX/work/lab/phase3c/sim`, canal `typical`, `lab-run.sh --step <étape> [--rep 2]
--simulate --drop-raw --codes` (script `run_sim.sh` hors dépôt), une étape à la fois (un seul
`luma.raw` sur le disque, ≤ 2,89 Gio) ; machine partagée. **Aucun chiffre n'est une mesure
physique.**

| Étape | Capteur | Images identifiées | Volume prévu (Gio) | Simulation (s) | Analyse + rejeux + codes (s) | Verdict (SIMULATION) |
|---|---|---|---|---|---|---|
| A-m1 | 3840 × 2160 | 374 / 374 | 2,89 | 49 | 512 (rejeux ÷1,5 et ÷2 compris) | ALERTE : images perdues, états captés |
| A-m1 `--rep 2` (variante r02, version 2) | 3840 × 2160 | 374 / 374 | 2,89 | 49 | 529 | ALERTE : images perdues |
| A-m5 | 2560 × 1440 | 374 / 374 | 1,28 | 35 | 497 | ALERTE : images perdues, états captés |
| A-m3 | 1920 × 1080 | 374 / 374 | 0,72 | 28 | 628 (rejeux compris) | ALERTE : images perdues, états captés |
| A-m3 `--rep 2` (variante r02, version 2) | 1920 × 1080 | 374 / 374 | 0,72 | 28 | 465 | ALERTE : images perdues |
| A-m6 | 1280 × 720 | 371 / 374 | 0,32 | 53 | 484 | ALERTE : images perdues, états captés |
| A-m7 | 960 × 540 | 341 / 374 | 0,18 | 50 | 374 | ALERTE : images perdues, états captés |
| A-m2 (inverse) | 3840 × 2160 | 374 / 374 | 2,89 | 49 | 474 | ALERTE : images perdues, états captés |
| A-m4 (inverse) | 1920 × 1080 | 374 / 374 | 0,72 | 31 | 571 | ALERTE : images perdues, états captés |

`luma.raw` conformes (contrôle de volume), puis supprimés ; dossier de séance 70 Mio à la fin.
`vqlab codes --interleave aucun,etat --batch 3` représente l'essentiel de la colonne « analyse »
(≈ 6 à 8 min par étape, estimé par différence avec les analyses du §8.1, quelle que soit la
taille du capteur ; la mémoire des décisions dépend de
l'écran, ≈ 1,3 Gio + 1,6 Gio pour le lot `mix248-prop-b-rs`, `p1d3-c1-rs`, `p1d3-c1-fins-rs`) ;
sans `--codes`, une étape prend 1 à 4 min de plus que la capture. Les secondes répétitions ont
leur propre graine de canal (pertes 1,06 % au lieu de 2,09 %) et un autre début de rafale.
`multirecepteurs.py` cumule bien les deux répétitions (`m_eff` 38 à ÷1 et ÷2) et lit A-m2, A-m4 :
aucun verdict suspendu ; tableaux et verdicts : MODULATIONS.md §8.8. **Version 2** (troisième
relecture, amendement 5) : A-m1 `--rep 2` et A-m3 `--rep 2` refaites de 6 h 40 à 6 h 58 avec les
variantes à graine distincte (`repetitions/multirecepteurs_ecranA_r02.json`, choisies par
`lab-run.sh`) : ALERTE (pertes 1,06 %), 374 / 374 images identifiées, simulation 49 s et 28 s,
analyse 39 s et 25 s, `vqlab codes` 490 s et 440 s ; les anciennes secondes répétitions (mêmes
données) sont rangées hors session. **Part de `vqlab codes`**, mesurée par les dates des fichiers
(`analyse.log` / `multires.log` → `codes.log`) sur les onze étapes simulées : 351 à 537 s par
rafale (6 à 9 min), machine partagée. **Durée d'une séance réelle** (CALCULÉ) : capture +
rapatriement + analyse sans codes ≈ 1 min 30 à 3 min par rafale 1080p, 4 à 6 min en 4K ; + 6 à
9 min de codes par rafale, pendant (`--codes`) ou après la séance (§0).

### 8.3 Mode B : machine de calcul, déchargement vérifié, codes à distance (SIMULATION + TEST de transport, 2026-12-03)

Outil `research/lab/tools/remote/vqremote.sh` (et `lab-run.sh --offload`), machine de calcul ai1 (Linux,
8 cœurs) pendant qu'un test de 100 Gio du projet y tournait : toutes les commandes lourdes y ont
tourné en `nice -n 19` sur 2 fils (règle `OFFLOAD_BUSY`, heures ci-dessous). Les captures sont
des SIMULATIONS (`vq-sim`, canal `typical`) ; le transport, les empreintes et les pannes sont des
TESTS réels sur le réseau local. **Aucun chiffre n'est une mesure optique.** Sessions et journaux :
`D:/dev/VORQALUX/work/lab/phase3d-offload/` (hors dépôt).

**Build distant** (TEST) : `vqremote.sh build` copie les 126 fichiers suivis nécessaires (Cargo.toml
racine, `crates/phy|wire|sim`, `research/lab/` sans données) et le registre cargo local (726 fichiers,
copie hors ligne, aucun accès réseau sortant), vérifie leurs SHA-256 sur la machine de calcul, puis
`cargo build --offline --locked --release -p vqlab -j 2` en `nice -n 19` : 44,7 s (7 h 27 min 39 s
→ 7 h 28 min 22 s), rustc 1.100.1 des deux côtés ; `build.json` : commit `a36b1cf` + modifications
locales (le `Cargo.toml` racine modifié par un autre lot fait partie de l'empreinte), empreinte des
sources `da22c660…`, binaire `6ca8b7af…`. Refus d'un binaire périmé (TEST) : un fichier ajouté
sous `research/lab/crates/` change l'empreinte locale → `check-build` code 7 ; fichier retiré → conforme.

**Débit** (TEST, fichier aléatoire de 2 958 Mio = une rafale 4K de 374 images,
`vqremote.sh offload` puis `fetch-raw`) : copie 24,1 à 38,6 s (77 à 123 Mio/s, trois passages),
41,7 s de bout en bout (empreinte locale 4,1 s, copie 29,7 s, contrôle des `.part` et
vérification finale ≈ 5 s, contrôle relancé) ; rapatriement 24,9 à 37,3 s, SHA-256 identique.
Référence : `scp` 19,8 s (149 Mio/s), `cat | ssh` depuis Git Bash 20,5 s. Une première version
qui faisait passer les octets par un tube Python plafonnait à 39,6 Mio/s en envoi et 23,6 Mio/s en
retour : le fichier est désormais donné directement à ssh.

**Pannes** (TEST réel sur le même fichier) : transfert tué côté machine de calcul en cours de copie
(`pkill`, 612 Mio reçus sur 2 958) → code 6, `luma.raw` local intact (SHA-256 relu), pas d'`offload.json`,
seuls des `.part` distants ; reprise → copie complète et vérifiée, brut local supprimé ;
relance → « déjà déchargé », rien de recopié ; un octet altéré dans la copie distante →
`verify` code 5, `fetch-raw` code 5 sans rien écrire en local, `offload --verify` code 5
(« absent en local et DIFFÉRENT sur la destination »). Machine injoignable : ci-dessous.

**Équivalence Windows / machine de calcul** (TEST sur un jeu SIMULÉ ; `vqremote.sh equiv`) :
étape A-m6 (1280 × 720, 374 images, 0,32 Gio) simulée par `lab-run.sh --simulate --codes` (brut
gardé), analysée et évaluée en local par `vqlab.exe` de `D:/dev/VORQALUX/.target/lab/release/`
(32 fils), puis le MÊME `luma.raw` (SHA-256 vérifié) rejoué sur la machine de calcul par le
binaire Linux construit ci-dessus, mêmes options (`--threads 2`, `nice -n 19`) : `analyze` 81,7 s
(7 h 40 min 27 s → 7 h 41 min 49 s), `codes` 3 266,8 s (7 h 41 min 50 s → 8 h 36 min 17 s, 2 fils
pendant le test de 100 Gio ; en local ≈ 14 min sur 32 fils partagés). Comparaison champ par champ
de 28 610 valeurs (analyse) et 960 909 valeurs (codes), seuls exclus les chronométrages
(`wall_s`, `decode_mbit_s*`, 3 450 valeurs) :
- **identiques octet pour octet** : `conditions.csv`, `frames.csv`, `stages.csv`, `confusion.csv`,
  `error_map.csv`, `ramp.csv`, `transfer.csv`, `codes_states.csv` (808 808 valeurs), `best.csv` ;
  `codes.csv` identique hors colonne de chronométrage `decode_mbit_s_per_thread` (1 716 cellules,
  exclue) ; `summary_codes.txt` ne diffère que par les durées et les Mbit/s ; **aucun entier ne
  diffère** (blocs décodés, corrects, symboles, images) ;
- flottants écrits en pleine précision dans les JSON : `report.json` 162 valeurs (gain, amplitude,
  `snr_db`, `noise_std` des étages Haar, `rms_px`, `scale` : écart relatif ≤ 2,0·10⁻¹⁰),
  `best.json` 2 (`gmi_bit_s`, ≤ 5,8·10⁻¹⁴), `codes.json` 46 (GMI ≤ 2,1·10⁻¹¹ ; `s_opt` ≤ 2,1·10⁻⁶),
  `gmi.csv` 5 (`s_opt_gauss`, `s_opt_hist` ≤ 2,0·10⁻⁶ : abscisse du maximum d'une courbe de GMI
  plate, la GMI elle-même ne bouge que de 2·10⁻¹¹). Origine : arrondis de la bibliothèque
  mathématique et ordre des réductions ; ces champs ne servent ni au décodage ni à un verdict
  (les verdicts lisent `conditions.csv`, `codes_states.csv`, `gmi.csv → calib_split` et les
  entiers de `report.json`, tous identiques).
**Tolérance du contrôle** (fixée sur ce jeu, `compare_runs.py`) : entiers et chaînes exacts,
flottants à 10⁻⁹ en relatif, champs `s_opt*` à 10⁻⁵ → « ÉQUIVALENTS à la tolérance » (code 0) ;
`--strict` (égalité exacte) → code 12. `vqremote.sh equiv <étape> [--compare-only]` refait ce
contrôle. Limites : une seule étape, un seul jeu simulé ; le binaire Windows n'a pas d'empreinte
de sources enregistrée (celui du dossier `.target/lab/release/`, construit à 7 h 07 par un autre
lot) ; la simulation elle-même n'a pas été rejouée sur la machine de calcul (NOT RUN : le rejeu
porte sur un brut identique, pas sur la reproduction du simulateur).

**Répétition de bout en bout** (SIMULATION des captures + TEST réel du transport ; session
`…/phase3d-offload/e2e`, script `run_e2e.sh` hors dépôt ; PC chargé à 100 % par d'autres lots) :
1. Réglages par `lab-run.sh --set` : défaut trouvé ; `--set OFFLOAD_DIR=~/…` sans apostrophes,
   Git Bash écrit le dossier LOCAL (`/c/Users/…`) ; le déchargement de A-m6 a échoué sans rien
   supprimer (code 11, brut gardé, étape valide) ; corrigé : `vqremote.sh` refuse désormais un tel
   chemin (code 2) et la procédure met `~` entre apostrophes.
2. A-m7 `--simulate` puis `vqremote.sh offload <étape>` (commande autonome, après coup) :
   0,18 Gio, 10 s de bout en bout (copie 3,2 s), brut supprimé, contrôle relancé « [OK] déchargé,
   vérifié … = 960×540×374 : conforme » (copie locale du brut gardée à part pour la suite).
3. A-m6 `--rep 2 --simulate --offload` avec `OFFLOAD_SSH` sur un MAUVAIS PORT : « machine de calcul
   injoignable (connexion) », code 3, brut gardé, étape valide (ALERTE de simulation).
4. `vqremote.sh offload <séance>` : A-m6 et A-m6-r2 déchargés (copie 9,0 et 8,6 s, 37 et 38 Mio/s
   avec le PC saturé), A-m7 « déjà déchargé », rien de recopié ; `vqremote.sh status` : trois bruts
   « déchargé, vérifié ».
5. `vqremote.sh codes <séance>` (2 fils, `nice -n 19`, test de 100 Gio en cours) : A-m6 3 330,4 s
   (8 h 37 min 00 s → 9 h 32 min 30 s), A-m6-r2 3 461,7 s (9 h 32 min 42 s → 10 h 30 min 24 s),
   A-m7 2 343,8 s (10 h 30 min 29 s → 11 h 09 min 33 s) ; brut distant revérifié avant chaque calcul,
   16 fichiers rapatriés et vérifiés par étape, `codes/remote.json` (machine, dates, commande avec
   chemins logiques `$OFFLOAD_DIR/…`, binaire `6ca8b7af…`, commit, empreinte des sources et du
   brut). Les codes de A-m6 sont IDENTIQUES (`compare_runs.py --strict`) à ceux du contrôle
   d'équivalence : la simulation A-m6 a redonné le même `luma.raw` (SHA-256 `075bdacc…`) dans les
   deux sessions, et le calcul distant est reproductible ; ÉQUIVALENTS (tolérance ci-dessus) à
   ceux de Windows. Relance : « codes déjà présents », rien n'est refait.
6. `multirecepteurs.py <séance>` lit les codes rapatriés SANS changement : ÷3 cumulé sur deux
   répétitions (`m_eff` 33,8 à 38), ÷4 sur une ; ligne « Provenance des codes : 3 évaluation(s)
   faite(s) sur la machine de calcul » ; verdicts « incomplet » (÷1, ÷1,5, ÷2 non simulées dans
   cette répétition, amendement 5) : attendu. `bilan.py` : colonne « Brut » = « déchargé, vérifié ».
7. `vqremote.sh fetch-raw` de A-m7 : 0,18 Gio en 3,2 s, SHA-256 `df13d509…` identique à la copie
   gardée (`cmp` : identiques octet pour octet), contrôle « 193881600 octets = 960×540×374 :
   conforme » ; puis `offload` : rien de recopié, brut local supprimé à nouveau.
8. Machine de calcul LIBRE (test de 100 Gio terminé) : A-m6 resimulée (même SHA-256), `--offload`
   (copie 3,8 s, 87,5 Mio/s), `vqremote.sh codes` sur les 8 fils sans `nice` : 1 179,6 s
   (11 h 17 min 56 s → 11 h 37 min 35 s), résultats IDENTIQUES (`--strict`) à ceux obtenus sur 2
   fils : le nombre de fils ne change rien, sous Linux comme entre Windows et Linux.
Non-régression : `lab-run.sh --step A-m7 --simulate --drop-raw` sans `--offload` : ALERTE
(SIMULATION), code 0, `luma.raw` supprimé comme avant, `run.json` porte désormais `analyze_args`,
`codes_args` et `offload`.

**Relecture adverse et correctifs** (2026-12-03 ; TEST sans réseau sur données SYNTHÉTIQUES, puis
TEST réel vers la machine de calcul sur des captures SIMULÉES ; session `…/phase3d-offload/revue2`,
script `run_revue2.sh` hors dépôt). La relecture avait reproduit deux pertes silencieuses du brut
(code 0, `offload.json` réécrit « vérifié », contrôle « déchargé, vérifié ») ; toutes deux sont
corrigées, avec des tests qui échouaient avant le correctif :
1. Brut rapatrié (`fetch-raw`) puis modifié d'un octet, puis `offload` « pour libérer D: » :
   l'original vérifié était écrasé sur la machine de calcul, puis le brut local supprimé.
   Désormais : code 5, les deux empreintes affichées (TEST réel : local `466a80e7…` ≠ attesté
   `df13d509…`), rien n'est copié ni supprimé, `verify` code 0 (copie distante intacte), bilan
   « brut local DIFFÉRENT de la copie vérifiée, gardé ». `--replace` (décision explicite) : code 0,
   l'ancienne copie est gardée à côté (`luma.raw.remplace-20261203-120417`, `df13d509…`).
   `fetch-raw` n'écrase plus non plus un brut local présent et différent.
2. Destination = la source (`OFFLOAD_DIR` = dossier parent de la séance, destination locale) :
   l'unique copie était supprimée. Désormais : code 2 avant toute copie (chemins réels comparés ;
   une destination DANS la séance est refusée aussi), et une sonde au nom aléatoire écrite côté
   destination ne doit pas apparaître dans l'étape (jonction Windows : refusée, TEST) ; avant de
   supprimer, `samefile` doit être faux.
3. Même nom de séance dans un autre dossier : `run.json` (puis le brut) de la première séance
   étaient écrasés. Désormais un fichier distant existant et différent n'est jamais remplacé
   (contrôle avant copie, puis `mv -n` lors de la mise en place) : code 5, « run.json distant
   `8f30dc3e…` ≠ local `d2ce5828…` », brut de la seconde séance gardé, `verify` de la première
   séance code 0 (TEST réel). Mise en place sur la machine de calcul testée directement dans les
   quatre modes (nouveau, identique, existant différent → refusé, mise de côté).
4. Brut tronqué après le contrôle : il était envoyé, « vérifié » contre lui-même, puis supprimé.
   Désormais la taille est recontrôlée contre `meta.json` et `run.json` AVANT la copie (code 8,
   « NON conforme », rien copié) et encore juste avant la suppression ; le message de fin dit ce
   qui est réellement resté en local (bilan relu sur le disque).
5. `offload <séance>` rendait 0 avec des étapes sautées : il affiche maintenant un bilan par étape
   et rend 8 si un brut reste en local sans copie vérifiée (TEST : étape en ÉCHEC → 8 ;
   `--include-failed` → 0, brut copié et gardé). Le §9 ajoute `$Q verify` (relecture des SHA-256
   distants) avant toute décision de nettoyage.
6. Traces Python hors de la table des codes : valeurs de `session.env` entre guillemets
   acceptées ; toute erreur d'entrée-sortie → code 6 ; verrou `<étape>/.vqremote.lock` : deux
   déchargements simultanés de A-m6 (TEST réel) → l'un code 0 (0,32 Gio, copie 2,0 s,
   164,2 Mio/s), l'autre code 13, aucune trace, copie conforme ; liste des codes corrigée (2 à 13).
7. L'affirmation « `codes.csv` identique octet pour octet » ci-dessus était inexacte (colonne de
   chronométrage) : corrigée.
Répétés en TEST réel après correctif : `fetch-raw` de A-m6 (0,32 Gio en 1,6 s, identique à la copie
gardée) puis `offload` : rien recopié, brut supprimé ; mauvais port → code 3, brut gardé ;
`offload <séance>` → bilan « déchargé, vérifié, supprimé » pour les trois étapes, code 0 ;
`verify <séance>` code 0. Débits observés : 0,18 Gio copiés en 1,1 à 1,2 s (160 à 169 Mio/s).

## 9. Après la séance

```bash
for d in $VQLAB_SESSION/*-c[0-9]*; do python -I -X utf8 research/lab/tools/seance1/predict_temps.py $d; done
python -I -X utf8 research/lab/tools/seance1/bilan.py $VQLAB_SESSION       # colonne « Brut » : local / déchargé, vérifié / absent
# Mode B (défaut) : tout déchargé ? `offload` affiche un bilan par étape et rend 8 si un brut
# reste en local sans copie vérifiée (étape en ÉCHEC : la refaire, ou --include-failed pour la
# copier sans la supprimer) ; `verify` RELIT le SHA-256 de chaque copie distante (status,
# check_run et bilan ne lisent que offload.json) : à faire avant toute décision de nettoyage.
# Puis codes souples (amendement 4) SUR LA MACHINE DE CALCUL, avec les options exactes de
# lab-run.sh --codes (run.json), brut vérifié contre offload.json avant chaque calcul, résultats
# rapatriés et vérifiés dans <étape>/codes/ (+ codes/remote.json).
$Q offload $VQLAB_SESSION; $Q verify $VQLAB_SESSION; $Q status $VQLAB_SESSION
$Q check-build && $Q codes $VQLAB_SESSION     # étapes déjà pourvues de codes sautées (--force pour refaire)
# Mode C (brut gardé en local), si lab-run.sh n'a pas eu --codes : dans l'ORDRE des répétitions
# (r1, r2, …) - le verdict ne lit que le préfixe évalué (amendement 5), jamais un choix.
for d in $(ls -d $VQLAB_SESSION/A-m[0-9]* | sort -V); do
  [ -d $d/codes ] || $V codes $d/capture/s1_* --out $d/codes \
      --campaign "$(python -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["campaign"])' $d/run.json)" \
      --screen 3200x2000 --refresh 120 --interleave aucun,etat --batch 3
done
python -I -X utf8 research/lab/tools/seance1/multirecepteurs.py $VQLAB_SESSION   # verdicts P1 / témoins (MODULATIONS.md §6.1), RS dur et codes souples
$R --status                                          # aucune étape en attente (rapatriement différé)
adb -s $S $A -a com.vorqalux.lab.DELETE --es set all --es req_id fin   # puis vérifier status.json et pull-capture.sh $S --list
adb -s $S shell input keyevent KEYCODE_HOME          # rend la caméra
```

Puis les rejeux de décodeurs de la question (d) (PLAN §(d)), le rapport (nature de chaque chiffre,
commande citée) et la mise à jour de `STATUS.md`. Rejouer un autre décodeur sur un jeu déchargé
(mode B) : `$Q fetch-raw $VQLAB_SESSION/<étape>` (brut rapatrié, SHA-256 contrôlé contre
`offload.json` ; ≈ 30 s pour 2,89 Gio, TEST §8.3 ; un fichier local présent et différent n'est
jamais écrasé), `$V analyze … --decoder …` (le rejeu LIT le brut, il ne le modifie pas), puis
`$Q offload $VQLAB_SESSION/<étape>` pour libérer à nouveau D: (rien n'est recopié ; si le brut
local ne correspond plus à l'empreinte attestée, `offload` refuse, avec le code 5 et les deux empreintes
affichées, et ne touche ni à la copie distante ni au brut local). Les jeux
restent sur la machine de calcul (`$OFFLOAD_DIR/<séance>/`) jusqu'à décision de l'utilisateur. L'application de capture n'est pas à laisser
installée hors campagne (CAPTURE_ANDROID.md §8) : `adb -s $S uninstall com.vorqalux.lab` quand
l'utilisateur le souhaite.
