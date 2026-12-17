# Séance B : premier transfert de fichier FF1 filmé (procédure)

> Séance close. Ce document est laissé dans son état d'origine : ses commandes et ses chemins
> valent au commit `24c0d2f`, dernier commit avant le rangement du dépôt du 2026-12-17 (le labo
> et les rapports sont depuis sous `research/`). Pour les rejouer :
> `git worktree add <dossier> 24c0d2f`. Voir `research/README.md`, « Pièces figées ».

Date : 2026-12-04 (révisée après la relecture adverse des lots L4 à L6, puis réécrite le même jour
pour l'outillage du labo : une commande par rafale ; voir la dernière section).
Cadre : ADR 0012 (lot L7, « Décisions après le lot des hauts rendements », « Précisions » des lots
L4, L5, L6, « Intégration des lots L5 et L6 » et « Relecture adverse des lots L4 à L6 »). But : un
VRAI transfert de fichier, émis par `vorqalux-tx send --profile fast` en plein écran sur l'écran A,
filmé par l'application de labo (jeu `vqlab-capture-1`, 3840 × 2160, 30 i/s), décodé ensuite sur
PC par `vorqalux fast-decode`, **SHA-256 identique exigé**. Rien de ce qui suit n'a encore été
exécuté avec un téléphone : aucune trame FF1 n'a jamais été filmée, `vorqalux-tx` n'a jamais
affiché en plein écran. L'outillage (`lab/tools/lab-run.sh --ff1`) est TESTÉ sur doublures
seulement (faux `adb`, faux téléphone dont les jeux sont des SIMULATIONS vq-sim, faux
`vorqalux-tx`, faux `vorqalux`). Les débits « attendus » sont des SIMULATIONS (caméra synthétique
non calibrée, lots L4 et L6, essai croisé de l'intégration) ou des CALCULS ; ils ne prédisent pas
le canal réel.

> **Note du 2026-12-04, après la séance.** La séance B a eu lieu le 2026-12-04 : quatre rafales,
> quatre transferts réussis (SHA-256 identique), 977,8 à 1 745,4 Kio/s utiles aux codes du
> produit, 1 990,5 Kio/s au code 5 EXPÉRIMENTAL (sans marge) ; une rafale par réglage, sans
> répétition ; résultats, limites et incidents dans **`docs/reports/FF1_seanceB.md`** (pièces
> `docs/reports/data/ff1_seanceB/`). Le texte ci-dessous est la procédure telle qu'écrite avant la
> séance ; les passages périmés portent une note datée. **Leçons de cadrage** (rapport §6 et §8) :
> viser une échelle de **1,00 à 1,05** et ne filmer qu'après le verdict « bon » : les deux rafales
> filmées hors cible (0,946 et 0,964) ont eu plus d'erreurs dures (5,84 % et 4,40 %) que les deux
> filmées dans la cible (2,95 % et 3,58 % à 1,030 et 1,031) ; une rafale de chaque, avec téléphone
> reposé et mise au point différente entre elles : constat, pas un effet établi (pour F-r3,
> l'écart vient surtout d'une tache localisée : 3,84 % hors de ses deux zones, CALCUL sur
> `docs/reports/data/ff1_seanceB/F-r3/diag/zones.csv`). Exiger **les quatre marqueurs vus sur toutes les images** (colonne
> « marqueurs vus » de `cadrage.json`) ; si l'écran n'est pas localisé ou qu'un marqueur manque,
> **corriger d'abord la visée** (recentrer l'écran dans l'aperçu) **avant la distance** : après
> un écran non localisé, la consigne de l'outil (« éloignez un peu le téléphone et recentrez
> l'écran dans l'aperçu ») a été suivie surtout pour la distance, ce qui a mené à 0,900 avec un
> marqueur vu sur 19 images sur 32.

Présence de l'utilisateur : ≈ 4 à 5 min (HDR, pose du téléphone, cadrage, rafale 1), puis **ne
plus toucher au téléphone ni au PC pendant ≈ 15 min** : deux rafales principales, chacune une
commande d'≈ 1 min (ESTIMATION : contrôles adb, préparation du fichier par `vorqalux-tx` avant sa
première image, non mesurée à l'écran, puis 46 s d'émission) suivie de ≈ 6 min 34 s de
rapatriement (MESURE du 2026-12-03 pour 7,2 Gio ; CALCUL : 2 × ≈ 7,6 min ≈ 15 min), sans aucun
décodage entre elles. Les rafales 3 et 4 (facultatives) ne se font que si l'utilisateur accepte de
laisser le téléphone en place **≈ 60 min au total** : elles exigent de décharger d'abord les
rafales 1 et 2 vers la machine de calcul (disque, §4), durée de déchargement non mesurée. C'est
l'orchestrateur, pas un agent, qui lance les commandes de rafale (elles ouvrent l'émetteur en plein
écran).

## 0. Préparation sans téléphone (la veille ou juste avant)

Avertissement daté du 2026-12-09 (MIG-1b) : construire `-p vorqalux-desktop` (paquet de l'émetteur,
binaire `vorqalux-tx.exe`) ; `-p vorqalux-tx` désigne désormais la façade d'émission et laisse
l'ancien exécutable de l'émetteur en place, sans message.

```bash
cd D:/dev/VORQALUX/VORQALUX_V3 && source tools/env.sh
cargo build --release --offline -p vorqalux-tx -p vorqalux
cargo build --release --offline -p vq-fast --example ff1_bench
# Diagnostic référencé (§6), outil de labo HORS workspace, répertoire cible dédié ; le Cargo.lock
# non suivi qu'il crée est supprimé aussitôt :
(cd crates/fast/labreplay && CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-labreplay \
  cargo build --release --offline) && rm crates/fast/labreplay/Cargo.lock
TX=D:/dev/VORQALUX/.target/main/release/vorqalux-tx.exe    # = VQ_TX, défaut de lab-run.sh
RX=D:/dev/VORQALUX/.target/main/release/vorqalux.exe       # = VQ_RX, défaut de lab-run.sh
LR=D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe   # diagnostic référencé (§6)
R=D:/dev/VORQALUX/VORQALUX_V3/lab/tools/lab-run.sh
B=D:/dev/VORQALUX/work/ff1/seanceB && mkdir -p $B && cd $B
# Fichiers pseudo-aléatoires : 30 Mio (rafales T, T tenue 6, code 4) et 24 Mio (rafale R).
PYTHONIOENCODING=utf-8 python -I -X utf8 -c "import random; r=random.Random(30); open('f30m.bin','wb').write(r.randbytes(30<<20)); r=random.Random(24); open('f24m.bin','wb').write(r.randbytes(24<<20))"
sha256sum f30m.bin f24m.bin | tee sha256.txt
# Répétition de l'emboîtement émetteur → caméra synthétique → récepteur (aucune fenêtre) :
T=D:/dev/VORQALUX/VORQALUX_V3/tools/ff1_croise.sh
$T --work $B/repetition --no-build                                      # ≈ 1 min ; attendu : VERDICT : PASS
# Configuration de la séance : plusieurs chunks, caméra arrivée 2 s après la première image :
$T --work $B/repetition_tard --no-build --code 3 --size 600000 --states 130 --start-s 2   # ≈ 2 min ; PASS
# Outillage du labo (rien n'est lancé à l'écran, rien n'est envoyé au téléphone) :
PYTHONIOENCODING=utf-8 python -I -X utf8 D:/dev/VORQALUX/VORQALUX_V3/lab/tools/seance1/gen_campaigns.py --check  # « à jour »
$R --list | grep '^F-r'                                     # F-r1 à F-r4, 3840x2160, 932 images, 7.20 Gio
$TX --version && $RX --version
$R --session $B/essai_a_blanc --step F-r2 --ff1 $B/f30m.bin --iso 100 --defer-pull --dry-run
#   → affiche la commande exacte de l'émetteur : « send …/f30m.bin --profile fast --code 3 --hold 8
#     --loop --duration 46 --display N --txlog … --report … » (lit `vorqalux-tx displays`, sans fenêtre)
```

**Machine émettrice : session Windows OUVERTE et PC sur secteur (BLOQUANT, ajouté le
2026-12-04).** Constat de l'orchestrateur du 2026-12-04 : session Windows verrouillée, rendu 4 à
10 fois plus lent, cœurs à fréquence réduite ; **hypothèse non prouvée** d'un bridage lié au
verrouillage (aucune mesure comparée session ouverte / verrouillée). Indépendamment de cette
hypothèse, une session verrouillée n'affiche pas l'émetteur : l'écran de verrouillage le recouvre.
Relevé pendant l'écriture de l'outillage (TEST, 2026-12-04) : `LogonUI.exe` présent (indice d'un
écran de verrouillage affiché), PC sur secteur (`BatteryStatus` 2), plan « Utilisation normale ».

> **Note du 2026-12-04, après la séance B** : la lenteur s'explique pour l'essentiel par la
> session verrouillée, sur deux mesures (TEST, pièces
> `docs/reports/data/ff1_seanceB/session_verrouillee/`). Rendu (même binaire, même commande) :
> préparation d'un état p50 29,5 ms session verrouillée contre 5,0 ms session ouverte (≈ 5,9
> fois). Front de `fast-decode` (code du lot L6, binaires, commandes et images différents :
> campagne L6 d'un côté, essai croisé de 120 images synthétiques de l'autre ; machine chargée les
> deux fois) : 388 contre 48,8 ms par image (≈ 8 fois). Le micro-banc Python ne montre pas de
> ralentissement sur un cœur P ; le rendu sur un seul fil n'a pas été remesuré session ouverte
> (`STATUS.md`, `docs/reports/FF1_seanceB.md` §6, ADR 0012 « Précisions de la séance B »). Le
> contrôle « session ouverte » reste exigé.

```bash
export MSYS_NO_PATHCONV=1
tasklist /FI "IMAGENAME eq LogonUI.exe" /NH        # attendu : « aucune tâche en service ne correspond… »
powershell -NoProfile -Command "(Get-CimInstance Win32_Battery).BatteryStatus"   # attendu : 2 (secteur)
powercfg /getactivescheme                           # à noter dans le compte rendu
```

Critère : aucun `LogonUI.exe` (indice, pas une preuve) et `BatteryStatus` 2. Sinon : demander à
l'utilisateur d'ouvrir sa session Windows (et de brancher le secteur), attendre une minute, refaire
ces lignes, PUIS le contrôle bloquant ci-dessous, qui seul juge de la machine. `lab-run.sh` ne
contrôle pas le verrouillage de la session.

**Contrôle BLOQUANT de la machine émettrice** (ajout après relecture : le rendu FF1 est aujourd'hui
≈ 10 fois plus lent sur ce PC qu'au lot L3, cause non établie ; le p99 de préparation, 60,4 ms au
lot L5, est déjà proche de la limite de 66 ms d'un état en tenue 8). PC au repos (aucun autre lot,
secteur branché, session ouverte) :

```bash
# a. Émetteur réel, chemin hors écran CADENCÉ en temps réel, 400 états au code 3 (≈ 27 s) ; le
#    résumé en français ne sort que sur stdout (gardé dans controle_T8.txt), le critère se lit
#    dans les clés anglaises de summary.json :
$TX send f30m.bin --profile fast --code 3 --states 400 --offscreen $B/controle_T8 --paced \
    --report $B/controle_T8.json | tee $B/controle_T8.txt
PYTHONIOENCODING=utf-8 python -I -X utf8 -c "import json; p=json.load(open('$B/controle_T8/summary.json'))['presents']; print('états prolongés', p['states_prolonged'], 'sur', p['states_complete'], '; préparation p99', p['prep_ms']['p99'], 'ms')"
grep -E "prolongés|préparation" $B/controle_T8.txt     # mêmes valeurs, phrases du résumé
# b. Diagnostic (non bloquant seul) : banc de rendu du lot L3, fil unique, p50 attendu < 25 ms
#    (10,7 à 12,4 ms au lot L3 ; 118,7 à 122,7 ms le 2026-12-04 à 13–27 % de charge) :
D:/dev/VORQALUX/.target/main/release/examples/ff1_bench.exe render --out $B/bench --states 40
$TX displays          # index N de l'écran A : 3200×2000 px physiques, 120 Hz, « HDR actif non »
df -h /d              # ≥ 17 Gio libres (besoin exact et conduite : §4)
```

Critère du contrôle a : **aucun état prolongé hors amorçage** (`presents.states_prolonged` du bilan
`summary.json`, ou « N prolongés » du résumé `controle_T8.txt` ; un seul état prolongé au tout début, quand les encodeurs RaptorQ des 120 chunks se
construisent, est sans effet sur une caméra lancée après `first_present` + 1 s : refaire alors le
contrôle, qui doit donner 0) et p99 de préparation < 66 ms (`presents.prep_ms.p99`, ou
« préparation d'un état … p99 » du résumé). Les lignes ci-dessus ont été essayées le 2026-12-04
(TEST, vrai binaire hors écran, 30 états d'un fichier de 2 Mio) : la lecture par `python` et le
`grep` sur `controle_T8.txt` affichent bien les valeurs ; l'ancien `grep` sur les fichiers JSON
n'affichait rien (clés anglaises). Essai du 2026-12-04 pendant la
relecture (TEST hors écran, horloge simulée, machine chargée par la suite de tests) : 1 prolongé
sur 400 (préparation des deux premiers états : 520 et 647 ms), p99 41,3 ms ; refait : 0 sur 400,
p99 36,1 ms (`data/ff1_L5/controle_seanceB_essai*_summary.json`). S'il n'est pas tenu : ne pas
lancer la séance ; chercher la cause (session verrouillée, secteur, plan d'alimentation, chauffe,
autres processus) et refaire le contrôle. Le critère L5 à l'écran (≤ 2 % d'états prolongés) se lit
ensuite pour chaque rafale dans `check.txt` (« états prolongés (émetteur) », bilan
`tx_bilan.json`) et dans `tx_check.json` (états prolongés PENDANT la rafale).

Pourquoi 24 Mio pour la rafale R : au réglage R en tenue 8, 30 Mio demandent ≈ 469 états, soit
31,4 s à 14,95 états/s (CALCUL, lot L4) : plus qu'une rafale de 31 s. 24 Mio (96 chunks) en
demandent ≈ 375 (25,1 s ; 25,9 s à 14,475 états/s), ce qui laisse ≈ 6 s pour les pertes.

Session du labo (comme la « Séance courte » de `lab/docs/PROCEDURE.md`, réglages repris de la
dernière séance par `--set` : `SERIAL`, `EXPOSURE_US`, `ISO`, `FOCUS`, `DISPLAY_A` ; téléphone
branché, déverrouillé, application ouverte, **aucun jeu sur le téléphone** :
`lab/tools/pull-capture.sh <série> --list` vide) :

```bash
export VQLAB_SESSION=D:/dev/VORQALUX/work/lab/seanceB-AAAAMMJJ
$R --set ISO=… --set EXPOSURE_US=… --set FOCUS=… --set DISPLAY_A=N   # valeurs de la dernière séance
```

## 1. Avec l'utilisateur : HDR, pose, cadrage (≈ 3 min)

1. « Appuyez sur Win + Alt + B pour couper le HDR de l'écran du portable. » Contrôle :
   `$TX displays` → « HDR actif non ». (Chaque commande de rafale le revérifie : HDR actif = code
   25 avant toute capture ; `vorqalux-tx` refuse d'ailleurs un écran HDR actif.)
2. « Posez le téléphone sur son support, en paysage, à environ 28 cm, l'écran remplissant presque
   toute la HAUTEUR de l'image. »
3. Cadrage rapide du labo, répété jusqu'à « CONSIGNE : bon » sans « ALERTE exposition » :
   `$R --cadrage --play --hdr off --distance-cm 28`. Critère : **≥ 1,0 pixel capteur par pixel
   d'écran mesuré sur la hauteur** (fenêtre « bon » de `cadrage.py` : 1,00 à 1,05). Puis « C'est
   bon, ne touchez plus le téléphone. »

## 2. Les rafales : UNE commande par rafale (orchestrateur)

PC au repos (aucun autre lot, aucun `fast-decode` pendant la séance : la charge prolonge des
états). Chaque rafale est une étape dédiée du plan du labo (`F-r1` à `F-r4`, fin de
`lab/campaigns/seance1/plan.tsv`, générées par `gen_campaigns.py`) : réglages de capture de `A-r1`
(3840 × 2160, 30 i/s, 932 images, 31 s, 7,20 Gio), **aucune campagne lab-frame** (`run.json` →
`profile: "ff1"`, `campaign: null`). Les variantes sont FIXÉES D'AVANCE par le plan ; aucune ne
dépend du décodage d'une rafale précédente.

| Rafale | Étape | Statut | Fichier | Variante du plan (options de l'émetteur) | États nécessaires sans perte (CALCUL) | Attendu (SIMULATION, pas une mesure) |
|---|---|---|---|---|---|---|
| 1 : R, tenue 8 (défaut du produit) | `F-r1` | principale | `f24m.bin` | `--code 1 --hold 8` | ≈ 375 (25,1 s) | ≈ 976 Kio/s utiles |
| 2 : T, tenue 8 (« 1 Mio/s ») | `F-r2` | **principale, critère de réussite** | `f30m.bin` | `--code 3 --hold 8` | ≈ 352 (23,6 s) | ≈ 1 300 Kio/s |
| 3 : T, tenue 6 (EXPÉRIMENTAL) | `F-r3` | facultative, après déchargement | `f30m.bin` | `--code 3 --hold 6` | ≈ 352 (17,6 s à 19,96 états/s) | ≈ 1 600 à 1 740 |
| 4 : code expérimental 4 (3/4) | `F-r4` | facultative, après déchargement | `f30m.bin` | `--code 4 --hold 8 --experimental-codes` | ≈ 312 (20,9 s) | non simulé à cette taille |

La rafale 3 fournit ≈ 600 états en tenue 6, au-delà des ≥ 500 exigés par la décision 3 avant
d'adopter la tenue 6, **pour le seul code affiché (3)** : le rejeu coset couvrait tous les codes,
une trame produit n'en porte qu'un.

Ordre exact :

```bash
# Rafale 1 (utilisateur présent jusqu'à la fin de la commande) :
$R --step F-r1 --ff1 $B/f24m.bin --defer-pull
# « C'est fini pour vous. Laissez le téléphone branché, déverrouillé et sur son support pendant
#   environ 15 minutes (ou 60 si nous faisons les rafales facultatives) ; je vous dirai quand le
#   reprendre. »
$R --finish $VQLAB_SESSION/F-r1          # ≈ 6 min 34 s ; AVANT la rafale 2 (sinon code 27)
# Rafale 2 (critère de réussite) :
$R --step F-r2 --ff1 $B/f30m.bin --defer-pull
$R --finish $VQLAB_SESSION/F-r2
$R --status                              # rapatriement vérifié, téléphone vidé, émetteur COUVERT
```

Ce que fait chaque commande de rafale, dans l'ordre (détail : `lab-run.sh --help`, `lab/docs/
PROCEDURE.md` « Séance B ») :

1. refus IMMÉDIATS, sans rien lancer ni filmer : fichier absent, illisible ou vide (code 1) ; code
   ≥ 4 sans `--ff1-experimental` ; options sans objet pour une rafale FF1 (`--codes`, `--simulate`,
   `--hdr on`, `--from`, `--txlog`, `--drop-raw`…) ; SHA-256 et taille du fichier calculés ;
2. téléphone prêt (joignable, allumé, déverrouillé, application au premier plan : code 20 sinon),
   place et plafond, **garde-fou des rafales non rapatriées** (> 8 Gio : code 27, rien n'est
   lancé) ;
3. écran et HDR lus dans `vorqalux-tx displays` (sans fenêtre) : HDR actif = code 25 ;
4. `vorqalux-tx send <fichier> --profile fast --code N --hold H [--experimental-codes] --loop
   --duration 46 --display N --txlog <étape>/tx_log.jsonl --report <étape>/tx_bilan.json` en plein
   écran (carrousel continu ; 46 s = 6 + 1,5 + 3 + 31,07 + 4, CALCUL, comptées par l'émetteur
   depuis sa première image) ; attente de la ligne `"type":"first_present"` du journal (vidée
   aussitôt par l'émetteur), EXIGÉE, jusqu'à 60 s (`--tx-max`), puis 0,5 s de marge
   (`--tx-margin`). Si l'émetteur s'arrête avant sa première image (HDR refusé : code 25 ; options
   refusées, erreur : code 1) ou n'affiche rien en 60 s (code 1) : rien n'a été filmé, le dossier
   d'étape est mis de côté (`<étape>-avant-capture-HHMMSS`) et la MÊME commande peut être relancée ;
5. commande CAPTURE (le dossier d'étape, `run.json` et `PULL_PENDING` sont écrits avant : toute
   rafale envoyée reste suivie), attente de la fin de rafale, horloges reliées (`clock.json`) ;
6. fin de l'émetteur attendue au plus 46 + 15 s après sa première image, puis arrêt forcé ;
7. **contrôle « l'émetteur affichait pendant toute la rafale »** sur le journal
   `vorqalux-ff1-txlog-1` (`tx_check.json`) : du début du premier état présenté à la fin du dernier
   (lignes `state`, `t_first_ns` / `t_last_ns`, ancre QPC de `clock.json`, à défaut `unix_ms` de
   `first_present` ou `utc_ref` de `start`) contre les horodatages capteur de la rafale ; trous
   entre états > 100 ms comptés ; aussi le nombre et la part d'états prolongés PENDANT la rafale et
   la cadence d'états mesurée. Verdicts : COUVERT ; PARTIEL (≤ 5 % de la rafale en cause : ALERTE) ;
   NON COUVERT (code 23) ; INDÉTERMINÉ (journal hors écran, sans ligne `state`, lignes perdues,
   horloges non reliées) : jamais « couvert » sans lignes `state` qui le prouvent ; INDÉTERMINÉ
   avec un `vorqalux-tx` sorti seul en erreur : code 23 aussi, consigné dans `tx_check.json`
   (`a_refaire`, `verdict_lab_run`) et classé **ÉCHEC** par `check_run.py` au `--finish` (ni
   déchargement ni suppression locale : le statut de l'étape ne contredit plus le code 23) ;
8. `run.json` consigne `ff1` (fichier, taille, SHA-256, code, tenue, codes expérimentaux,
   variante du plan et écart éventuel, binaire et son SHA-256, `--version`, ligne de commande
   exacte), `tx_rc` (code de sortie de l'émetteur), `tx_check`.

**Marges par défaut et leur seule preuve.** La séance garde les marges par défaut de
`lab-run.sh` (`--tx-delay 6`, `--tx-margin 0,5`, `--tx-tail 4` : 46 s d'émission comptées depuis
la première image). Seule MESURE : séance A du 2026-12-03, `lab-tx`, même structure de 46 s
depuis la première présentation, mêmes marges (`A-r1` du matin et du soir, `tx_check.json`) :
avance 4,108 et 4,678 s, **marge de fin 10,851 et 10,28 s**, COUVERT. TEST sur doublures aux
mêmes marges (`test_seance.py` T14 `test_rafale_aux_marges_par_defaut`, 2026-12-04, PC peu
chargé) : COUVERT, avance 2,8 s, marge de fin 12,2 s ; relecture : avance 3,3 et 3,6 s, marge de
fin 11,4 et 11,8 s. Ces ≈ 10 s de marge de fin sont consommées par tout retard de la capture
après le signe d'affichage : un PC très chargé (jusqu'à 13 s observés entre le signe et la
première image du faux téléphone pendant l'écriture de l'outillage) les dépasserait, d'où PC au
repos. `vorqalux-tx` à l'écran n'a jamais tourné : sa propre avance n'est pas mesurée.

**Journal tamponné.** L'écrivain du journal FF1 garde jusqu'à 64 Kio en tampon
(`apps/desktop/src/fast_log.rs`, `BufWriter` de 64 Kio ; vidé sur `start`, `first_present`, à la
fin) : un `vorqalux-tx` TUÉ (arrêt forcé par `lab-run.sh` 15 s après sa durée, plantage) perd
jusqu'à ≈ 107 lignes `state` (≈ 610 octets chacune, ≈ 7 s en tenue 8). Le contrôle rend alors
NON COUVERT ou INDÉTERMINÉ, **jamais « couvert » à tort**, mais un NON COUVERT peut être dû au
seul tampon perdu : lire `vorqalux-tx.out`, `tx_rc` de `run.json` et la sortie de `lab-run.sh`
(« … : ARRÊTÉ (kill) ») avant de conclure. Le
faux émetteur des tests reproduit ce tampon depuis la correction du 2026-12-04.

| Code de sortie | Sens | Réaction (variantes fixées : jamais d'improvisation) |
|---|---|---|
| 0 | rafale filmée, émetteur COUVERT (ou PARTIEL / INDÉTERMINÉ signalés) | suite de l'ordre ci-dessus |
| 23 | l'émetteur n'affichait pas pendant toute la rafale (NON COUVERT), ou est sorti seul en erreur sans couverture établie | refaire TANT QUE l'utilisateur est là : d'abord `$R --finish <étape>` (**recommandé** : rapatriement vérifié ≈ 6,5 min ; une rafale non couverte reste une capture de carrousel qui peut se décoder), puis la MÊME commande avec `--suffix bis` ; `$R --discard <étape>` SEULEMENT si l'utilisateur ne peut pas attendre : **capture perdue** (supprimée du téléphone sans rapatriement). Réglage de la reprise selon `tx_check.json` : « avance » insuffisante → `--tx-margin 2` ; marge de FIN insuffisante (« cessé d'afficher avant la fin », émetteur arrêté seul par sa durée, cas le plus probable sur PC lent) → `--tx-tail 8` ; émetteur en erreur ou arrêté de force → lire `<étape>/vorqalux-tx.out` (un arrêt forcé perd jusqu'à ≈ 7 s de journal) |
| 25 | HDR actif (inventaire ou refus de `vorqalux-tx`) | « Appuyez sur Win + Alt + B », relancer la même commande |
| 27 | rafales non rapatriées sur le téléphone | `$R --finish $VQLAB_SESSION`, puis la même commande |
| 20 | téléphone pas prêt (message : quoi demander) | faire la demande, relancer |
| 1 | fichier, binaire, options, émetteur arrêté avant sa première image | lire le message ; rien n'a été filmé |

`--ff1-code N`, `--ff1-hold 8|6`, `--ff1-experimental` remplacent la variante du plan : écart
DÉLIBÉRÉ, signalé et consigné (`run.json` → `ff1.override`), par exemple une rafale refaite au
rendement inférieur (§6) ; un fichier dont le nom diffère de celui du plan est signalé de même.

## 3. Décodage (APRÈS la séance), critère de réussite

```bash
$R --finish $VQLAB_SESSION --ff1-decode       # chaque rafale FF1 dont le brut est local, ≈ 10 min chacune
cat $VQLAB_SESSION/F-r2/decode.json            # rc, status, useful_kio_s, summary_txt…
cat $VQLAB_SESSION/F-r2/decode/rapport/summary.txt
PYTHONIOENCODING=utf-8 python -I -X utf8 D:/dev/VORQALUX/VORQALUX_V3/tools/ff1_croise_txlog.py \
    --txlog $VQLAB_SESSION/F-r2/tx_log.jsonl --rapport $VQLAB_SESSION/F-r2/decode/rapport \
    --csv $VQLAB_SESSION/F-r2/recoupement.csv
# Diagnostic référencé de CHAQUE rafale filmée, réussie ou non (§6 ; après fast-decode, PC au
# repos ; CALCUL ≈ 3,3 à 3,8 min par rafale de 932 images sur ce PC peu chargé, d'après deux
# mesures en pleine résolution, 120 et 400 images ; 15 à 20 min s'il est aussi lent qu'aux lots
# L5 et L6 ; jamais mesuré sur 932 images ni sur une vraie capture) :
for S in F-r1 F-r2; do
  F=$B/f30m.bin; [ $S = F-r1 ] && F=$B/f24m.bin
  J=$VQLAB_SESSION/$S/capture/$(PYTHONIOENCODING=utf-8 python -I -X utf8 -c "import json; print(json.load(open('$VQLAB_SESSION/$S/run.json', encoding='utf-8'))['set'])")
  $LR ff1-run --capture $J --file $F --txlog $VQLAB_SESSION/$S/tx_log.jsonl \
      --fast-decode $VQLAB_SESSION/$S/decode/rapport --out $VQLAB_SESSION/$S/diag
  echo "$S : code de retour $?"   # 0 cohérente ; 3 INCOHÉRENTE ; 4 écarts rejeu/produit ; 5 rien décodé ; 6 PARTIELLEMENT incohérente
done
```

`--ff1-decode` lance `vorqalux fast-decode --capture <jeu> --out <étape>/decode --expect-sha256
<SHA-256 consigné dans run.json> [--experimental-codes pour F-r4]` (`--ff1-decode-arg A` ajoute
une option, par exemple `--progress-every 100`) et consigne code de retour, statut et résumé dans
`<étape>/decode.json` : 0 PASS, 2 INCOMPLETE, 3 FAIL, 4 REFUSED, 5 NOTHING_RECEIVED (un décodage
consigné n'est jamais refait ; `check.txt` le reprend ; il ne change pas le code de sortie de
l'étape). Sur une autre machine que ce PC, la commande directe reste :
`$RX fast-decode --capture <jeu> --out <dossier> --expect-sha256 <SHA-256 de sha256.txt>`.

`--expect-sha256` choisit la session : seul le manifeste qui porte cette empreinte est confirmé ;
une autre émission filmée en tête de capture (émetteur précédent encore à l'écran, répétition) est
ignorée et listée dans `foreign_manifest_list` de `summary.json` (`--tag ÉTIQUETTE` choisit la
session par son étiquette). Décodage : **≈ 9 à 12 min par rafale** sur ce PC (1,32 à 1,71 image/s
sur 32 fils au lot L6, machine chargée), après la séance, jamais pendant une rafale.

> **Note du 2026-12-04, après la séance B** : durées MESURÉES session ouverte sur les quatre
> rafales réelles de 932 images : décodage `fast-decode` **44,5 à 92,1 s** (10,1 à 20,9 images/s
> sur 32 fils), et non 9 à 12 min (estimation du lot L6, session vraisemblablement verrouillée) ; diagnostic
> `ff1-run` 143,0 à 247,1 s (2,4 à 4,1 min), contre « 3,3 à 3,8 min » calculés ci-dessus
> (`docs/reports/data/ff1_seanceB/F-rN/decode.out`, `diag/summary.txt`).

Le diagnostic (`ff1-labreplay ff1-run`, §6) ne décide RIEN du critère de réussite : c'est un
REJEU en coset référencé (mesure du canal et « qu'aurait donné chaque rendement » sur les images
filmées), pas un transfert. Il se publie à côté du résultat de chaque rafale. Il exige le brut
local de la rafale (pour une rafale déchargée : §4, `fetch-raw` d'abord), le fichier émis SOUS SON
NOM D'ORIGINE (`$B/f24m.bin`, `$B/f30m.bin` : le nom entre dans le manifeste) et le journal de
l'étape (`<étape>/tx_log.jsonl`) ; sa sortie (`<étape>/diag/`, quelques Mo de CSV) reste petite.
F-r3 et F-r4 se diagnostiquent de même (`f30m.bin` ; le journal de F-r4 porte le code
expérimental). Piège : F-r2, F-r3 et F-r4 émettent le MÊME fichier ; le journal d'une autre
rafale du même fichier donne le code 3 (TEST sur caméra identité : « compteurs filmés hors de
l'émission journalisée » sans recouvrement des compteurs ; « données » avec un recouvrement
partiel, TEST du relecteur avant la correction, règle inchangée depuis). Sans `decode/rapport`
(décodage pas encore fait), retirer `--fast-decode …` de la commande.

**Réussite de la séance** = la rafale 2 SEULE (T, tenue 8, réglage décidé) donne le code de retour
0 (SHA-256 relu identique au manifeste ET à l'attendu). **Résultat publié** pour CHAQUE rafale
filmée, échecs compris : statut, débit UTILE de fichier de `summary.txt` (octets ÷ temps capteur de
la première image utile à l'image qui complète le dernier chunk), pertes de blocs par code
(`codes.csv`), états jamais décodés, cadence mesurée, et, côté émetteur, la part d'états prolongés
(`<étape>/tx_bilan.json`, critère L5 ≤ 2 % ; `tx_check.json` pour la seule durée de la rafale) et
le verdict de couverture. L'objectif 1 Mio/s est **démontré sur un transfert** si la rafale 2
donne PASS et ≥ 1 024 Kio/s utiles ; un seul transfert reste une mesure ponctuelle (borne basse
statistique : lot L9). La rafale 3 (tenue 6) est publiée À PART, étiquetée « réglage
expérimental » : elle ne remplace pas la rafale 2 dans le critère, même si son débit est plus
élevé.

Lecture des pertes de blocs au réglage T : les comparer au seuil couvert par ε en un passage, pas
à ε lui-même. SIMULATION (lot L4, §6.1 ; 30 Mio, une fenêtre) : **ε = 10 % couvre ≈ 4 % de blocs
perdus indépendants au réglage T** (19 / 30 à 5 %) ; au réglage R, ≈ 4 à 5 %. Avec le carrousel
continu, des pertes au-delà ne font pas échouer le transfert : elles l'allongent (un second tour
partiel), ce que mesure le débit utile.

## 4. Disque

Chaque rafale pèse 7,20 Gio et `--finish` exige la rafale + 2 Gio libres (bloc « Place sur le
PC » de `lab-run.sh` : sinon code 1, **jeu laissé sur le téléphone**) ; le garde-fou du labo
refuse une rafale si plus de 8 Gio non rapatriés sont sur le téléphone (rapatrier chaque rafale
avant la suivante, c'est l'ordre du §2). **Besoin exact pour les deux rafales principales**
(CALCUL) : rapatriement de F-r1 = 7,2 + 2 = 9,2 Gio libres ; celui de F-r2, F-r1 déjà sur le
disque, encore 9,2 Gio : **≈ 16,4 Gio libres au début de la séance**, plus ≈ 0,07 Gio par
capture de cadrage gardée (66 Mo de brut chacune, `lab/docs/PROCEDURE.md` « Cadrage ») ; le
décodage d'après séance (`--ff1-decode` : 2 × fichier + 1 Gio, ≈ 1,06 Gio) et le diagnostic
(quelques Mo) tiennent ensuite dans la marge. Relevés : ≈ 18,0 Gio libres le 2026-12-04 (relecture
et correction de l'outillage) : la marge n'est que d'≈ 1,5 Gio. **Conduite** : si `df` donne moins
de ≈ 17 Gio la veille, libérer AVANT la séance (supprimer les captures de cadrage d'une séance
précédente et les temporaires de travail de `work/ff1/`, ou décharger une séance précédente par
`vqremote.sh offload`) ; aucun build ni calcul volumineux entre la préparation et la fin du
rapatriement de F-r2. Si F-r2 est refusée au rapatriement faute de place (code 1), son jeu reste
sur le téléphone : libérer de la place sans l'utilisateur, puis `$R --finish $VQLAB_SESSION/F-r2`.
**Deux rafales tiennent en local, pas trois**. Les rafales facultatives 3 et 4 exigent donc de
décharger d'abord le brut des rafales 1 et 2 vers la machine de calcul (mode B de
`lab/docs/PROCEDURE.md` §0), SANS les décoder avant :

```bash
$R --finish $VQLAB_SESSION --offload           # F-r1, F-r2 : copie vérifiée (taille et SHA-256 des deux côtés), PUIS suppression locale
$R --step F-r3 --ff1 $B/f30m.bin --defer-pull && $R --finish $VQLAB_SESSION/F-r3
$R --step F-r4 --ff1 $B/f30m.bin --defer-pull && $R --finish $VQLAB_SESSION/F-r4
```

Le déchargement d'une rafale FF1 est désormais autorisé SANS analyse lab-frame (le contrôle
`check_run.py` reste exigé ; une étape en ÉCHEC n'est ni déchargée ni supprimée) ; le brut local
n'est supprimé qu'après vérification des SHA-256 distants (TEST sur doublures : destination
locale, copie altérée détectée et brut gardé). Durée de déchargement **non mesurée**. Ne jamais
supprimer un brut filmé sans décision de l'utilisateur. Le décodage par `fast-decode` (sortie ≈ 2
fois le fichier, plus quelques Mo de CSV ; `--ff1-decode` exige 2 × fichier + 1 Gio libres) se
fait après la séance, sur la machine qui garde le brut. Pour une rafale déchargée (le brut local
est SUPPRIMÉ par `--offload`), le décodage et le diagnostic référencé (§6) exigent d'abord le
retour du brut : `lab/tools/remote/vqremote.sh fetch-raw <étape>` (7,2 Gio vérifiés : 7,2 Gio
libres de plus sur D:, donc une seule rafale rapatriée à la fois avec ≈ 18 Gio libres) puis
`$R --finish <étape> --ff1-decode`, puis `ff1-run` (§3), puis suppression du brut local sur
décision explicite (sa copie distante vérifiée reste) ; enchaînement NON testé.

## 5. Outillage du labo pour la séance B (`lab/tools`, 2026-12-04)

Ce qui manquait à `lab-run.sh` (version précédente de ce §5) est fait ; état de chaque point :

1. **Émetteur du produit** : `lab-run.sh --step F-rN --ff1 <fichier> [--ff1-code N] [--ff1-hold
   8|6] [--ff1-experimental]` construit et lance `vorqalux-tx send …` (§2) à la place de `lab-tx
   play` (`VQ_TX` : binaire) ; options, codes de retour (0 ; 1 erreur, HDR refusé compris ; 2
   options refusées) et format du journal relus dans `apps/desktop/src` ; calcul de la durée
   d'émission, attente du signe d'affichage et arrêt borné de l'émetteur : ceux du script. TEST
   (faux `vorqalux-tx`).
2. **Étapes FF1 dédiées** `F-r1` à `F-r4` dans `plan.tsv`, sans campagne ; toutes les campagnes
   existantes inchangées octet pour octet (95 fichiers sur 96 de `lab/campaigns/` de même SHA-256
   avant et après ; `plan.tsv` seul allongé, son ancien contenu en est le préfixe exact ;
   `gen_campaigns.py --check` : « à jour »).
3. **Contrôle de couverture** du journal `vorqalux-ff1-txlog-1` (`sessiontool.py txcheck`, reconnu
   par la ligne `start`) : §2, point 7. TEST sur journaux synthétiques et sur l'extrait d'un vrai
   journal du lot L5 (hors écran : INDÉTERMINÉ, jamais « couvert »).
4. **Post-capture sans analyse lab-frame** : `--finish` d'une rafale FF1 ne lance ni `vqlab
   analyze` ni `multires` ni `codes` ; `check_run.py` vérifie ce qui reste vérifiable (images,
   images perdues à l'écriture, cadence et horodatages capteur strictement croissants, pose,
   SHA-256 du rapatriement, HDR, couverture de l'émetteur, fichier émis consigné, états prolongés
   ≤ 2 % et erreur du bilan de l'émetteur, code de sortie de `vorqalux-tx`, décodage s'il est
   fait) ; `--ff1-decode` (§3). TEST (faux `vorqalux` : codes 0 et 2).
5. **Déchargement** sans analyse lab-frame (§4) ; `vqremote.sh` refuse aussi tout transfert
   pendant que `vorqalux-tx` tourne (comme pour `lab-tx`) et refuse `codes` / `equiv` sur une
   rafale FF1. TEST (`remote/test_offload.py`).

Non établi : l'affichage plein écran de `vorqalux-tx` (NOT RUN), la durée réelle de sa
préparation avant la première image pour 24 et 30 Mio, le décodage d'une vraie capture de
téléphone, la durée du déchargement. Le faux émetteur reproduit les champs du journal réel
(produit hors écran le 2026-12-04, chemin fenêtre lu dans le source) mais pas son comportement à
l'écran.

## 6. Si une rafale échoue

**Diagnostic référencé (`ff1-labreplay ff1-run`, 2026-12-04).** Une trame produit ne porte pas
de PRBS publique (symboles de fontaine codés, brouillés, permutés), mais l'émission est
**déterministe** : le fichier émis (SOUS SON NOM D'ORIGINE, qui entre dans le manifeste) et le
journal de l'étape (`<étape>/tx_log.jsonl`, ligne `start` : réglages et compteur initial)
suffisent à régénérer les bits de chaque cellule affichée (TEST du lot L5 : images reproduites
octet pour octet). `ff1-labreplay ff1-run` (`docs/reports/FF1_diagnostic_reference.md`) s'en
sert pour transformer CHAQUE rafale, réussie ou non, en mesure de labo : **mesure du canal**
(erreur dure et information mutuelle par cellule, par état et par zone de l'écran 8 × 5,
pilotes) et **REJEU EN COSET des douze codes** (FF1 0 à 6, LDPC(16128, ·)) sur les images
filmées : quel rendement aurait passé sur CETTE rafale, avec quelles pertes ; pour le code
affiché, il vérifie bloc à bloc l'accord avec le décodage du produit et, avec `--fast-decode`,
état par état avec `etats.csv`. Sans téléphone ni réseau, après `fast-decode` (§3), PC au repos :

```bash
S=F-r2; F=$B/f30m.bin                      # F-r1 : F=$B/f24m.bin ; F-r3, F-r4 : f30m.bin
J=$VQLAB_SESSION/$S/capture/$(PYTHONIOENCODING=utf-8 python -I -X utf8 -c "import json; print(json.load(open('$VQLAB_SESSION/$S/run.json', encoding='utf-8'))['set'])")
$LR ff1-run --capture $J --file $F --txlog $VQLAB_SESSION/$S/tx_log.jsonl \
    --fast-decode $VQLAB_SESSION/$S/decode/rapport --out $VQLAB_SESSION/$S/diag
echo "code de retour : $?"
# Débits NET des rendements rejoués (CALCUL sur REJEU, règle D5) :
PYTHONIOENCODING=utf-8 python -I -X utf8 D:/dev/VORQALUX/VORQALUX_V3/docs/reports/data/ff1_hauts_rendements/net_rates.py \
    table --repo D:/dev/VORQALUX/VORQALUX_V3 --name $S --lab $VQLAB_SESSION/$S/diag \
    --replay $VQLAB_SESSION/$S/diag --out $VQLAB_SESSION/$S/diag/net.csv
```

Entrées dans le dossier d'étape : jeu `<étape>/capture/<jeu>` (`run.json` → `set` ; brut LOCAL
exigé : après `--offload`, `vqremote.sh fetch-raw <étape>` d'abord, §4), journal
`<étape>/tx_log.jsonl`, rapport `<étape>/decode/rapport` (facultatif : sans `--fast-decode`, pas
de comparaison à `etats.csv`) ; le fichier est celui de `$B` (`run.json` → `ff1.tx_args[1]` en
donne le chemin exact). Durée : CALCUL ≈ 3,3 à 3,8 min par rafale de 932 images sur ce PC peu
chargé (mesures en pleine résolution : 30 s pour 120 images, 83,5 s et pic mémoire 420 Mo pour
400 images), ≈ 15 à 20 min si le PC est aussi lent qu'aux lots L5 et L6 ; jamais mesuré sur 932
images. Codes de retour : **0** référence cohérente ; **3 RÉFÉRENCE INCOHÉRENTE** (mauvais fichier,
mauvais journal, autre rafale du même fichier, réglage contraire : AUCUN tableau de rejeu écrit) ;
**4** écart entre rejeu et produit (défaut logiciel : tout garder) ; **5** aucun état décodé par le
produit ; **6 RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE** (quelques états filmés ne correspondent pas à
la référence ou sortent de l'émission journalisée : tableaux écrits SANS eux, compteurs listés ;
à expliquer avant tout usage). Lire `<étape>/diag/summary.txt` : erreur dure et carte par zones,
pilotes, observations « plus proches d'un état voisin » et « d'identité douteuse », puis le
tableau des codes : le rendement le plus élevé sans perte sur cette rafale, ses pertes, et son NET
par `net_rates.py`. Statut : **REJEU en coset référencé**, comme les rejeux du labo ; pas un
transfert ; seule la SHA-256 de `fast-decode` établit un transfert. Validé en SIMULATION
seulement (caméra identité et caméra synthétique : rejeu = produit bloc à bloc ; pertes prédites
pour un autre code à ≤ 2,3 points des pertes mesurées sur une vraie rafale à ce code) ; NOT RUN
sur une vraie capture de téléphone (durée, mémoire, images sans bandeau : non établis).

Pour comparer aussi les SHA-256 des images (le journal à l'écran n'en porte pas), ré-émettre
HORS ÉCRAN, sans fenêtre : `$TX send $F --profile fast --code N [--hold 6] [--experimental-codes]
--initial-counter <compteur initial de la ligne start> --offscreen $VQLAB_SESSION/$S/ref --states
<dernier rang du journal + 1>` puis ajouter `--tx-states $VQLAB_SESSION/$S/ref/states.jsonl` à
`ff1-run` (sans `--store raw` : 6,4 Mo par état sinon). Les empreintes ne contrôlent que la
régénération contre l'émission journalisée, pas ce que la caméra a filmé (TEST : capture mêlant
deux émissions du même fichier, empreintes toutes conformes, verdict 6 par la seule cohérence
données / pilotes).

Diagnostics fournis par `fast-decode` (dossier `rapport/`) :

| Symptôme | Où regarder | Conclusion probable |
|---|---|---|
| Code 5, aucune image verrouillée | `images.csv` (marqueurs, échelle, résidu) | cadrage, marqueur coupé, flou |
| Verrouillé, aucun bandeau lu | `images.csv` (colonnes `bandeau_*`, motif du refus) | amorçage, M ou géométrie ; « format » : code expérimental sans `--experimental-codes` |
| Code 2, « aucun manifeste conforme à --expect-sha256 » | `summary.json` (`foreign_manifest_list`) | empreinte attendue mal recopiée, ou autre fichier émis : comparer à `sha256.txt` ; `--tag` choisit une session listée |
| Code 2, états jamais décodés nombreux | `etats.csv` (compteurs) recoupé avec le journal (`ff1_croise_txlog.py`) | couverture : images perdues (`dropped_before`), états prolongés ou coupés côté émetteur |
| Code 2, blocs non convergents | `codes.csv`, `etats.csv` (non convergents, itérations, références en accord) ; `ff1-run` : `diag/summary.txt` (tableau des codes, carte par zones) | rendement trop haut pour ce canal : rafale suivante au rendement inférieur (T → R → S) ; « références en accord » (pilotes et bourrage connus) donne un taux d'erreur brut sur les cellules connues ; `ff1-run` donne le rendement le plus élevé sans perte sur CETTE rafale et dit si les erreurs se concentrent sur une zone (bord de l'écran, flou local) |
| Code 2 ou 5, rien ou presque décodé, images verrouillées et bandeaux lus | `ff1-run` : `diag/summary.txt` (erreur dure, pilotes, tableau des codes) | erreur dure et pilotes mesurés : canal trop mauvais pour le code affiché (codes inférieurs sans perte au rejeu) ou défaut logiciel (référence cohérente, erreur dure faible, produit en échec : code 4 ou à signaler) |
| `ff1-run` code 3 ou 6 | `diag/summary.txt` (motif du verdict, plages de compteurs filmés et journalisés, compteurs incohérents) | 3 : mauvais fichier (renommé ?), journal d'une autre rafale (F-r2 à F-r4 émettent le même fichier), réglage contraire ; 6 : quelques états ne correspondent pas à la référence (capture mêlant deux émissions, journal tronqué, défaut de régénération) : à expliquer avant d'utiliser les tableaux |
| CRC faux ou en-têtes rejetés nombreux | `etats.csv` | mauvaise identité d'état (compteur), à signaler : défaut logiciel probable |
| Code 3 (SHA-256 différent) | `summary.txt` | défaut grave : tout garder, ne rien relancer |
| Horodatages remplacés, images sautées (`luma_offset` aberrant) | `summary.txt` (ligne « session retenue par ») | jeu de capture abîmé : signaler au workflow du labo |
| Cadence reçue ≠ cadence du journal, prolongations > 2 % | `summary.txt`, `ff1_croise_txlog.py`, `<étape>/tx_bilan.json`, `tx_check.json` | émetteur (PC chargé, session verrouillée ?, VSync) |
| `lab-run.sh` code 23 (`tx_check.json` NON COUVERT, ou émetteur sorti en erreur) | `tx_check.json` (avance, marge de fin, trou), `vorqalux-tx.out` | rafale à refaire pendant la présence de l'utilisateur (§2) |

Courbes : `progression.csv` (chunks vérifiés en fonction du temps capteur) ; `--frames a..b`
isole une partie de la rafale.

## 7. Relecture adverse : ce qui a changé (2026-12-04)

- Temps d'immobilité annoncé : « ≈ 30 min » était incompatible avec la procédure (4 rafales
  ≈ 29 min sans les décodages et déchargements intermédiaires qu'elle imposait). Désormais deux
  rafales principales sans décodage intermédiaire (≈ 15 min), rafales 3 et 4 facultatives
  annoncées à ≈ 60 min au total, après déchargement, variantes fixées d'avance (la rafale 3 ne
  dépend plus du décodage de la rafale 2).
- Décodage : « 7 à 10 min » sous-estimé ; ≈ 9 à 12 min d'après les pièces du lot L6.
- Critère de réussite : la rafale 2 seule (réglage décidé) ; la rafale 3 (tenue 6, expérimentale)
  est publiée à part ; toutes les rafales sont publiées, échecs compris ; la rafale 3 ne vaut pour
  la décision 3 que pour le code affiché.
- Contrôle bloquant de la machine émettrice ajouté au §0 (rendu ≈ 10 fois plus lent qu'au lot L3,
  cause non établie).
- Répétition : un essai croisé avec plusieurs chunks et une caméra arrivée 2 s après la première
  image (configuration de la séance) ; il a donné PASS (SIMULATION, 3 chunks, code 3).
- Émetteur : le carrousel continu est devenu le défaut (`--loop` reste accepté ; `--single-pass`
  à proscrire en séance).
- Récepteur : `--expect-sha256` choisit la session (une autre émission en tête de capture ne fait
  plus échouer le transfert) ; `--tag` ajouté.
- Pertes de blocs au réglage T : seuil couvert par ε = 10 % en un passage ≈ 4 %, pas 10 %.

Outillage du labo (même jour, réécriture des §0 à §5) :

- **Une commande par rafale** (`lab-run.sh --step F-rN --ff1 <fichier> --defer-pull`) au lieu du
  lancement séparé de l'émetteur, de l'attente du signe à la main et de l'étape `A-r1` réutilisée
  (dont `run.json` citait la campagne lab-frame `profil_rapide_ecranA.json`, fausse pour une
  rafale FF1) ; étapes `F-r1` à `F-r4` dédiées, variantes fixées par le plan.
- Les garde-fous de la séance restent actifs et s'appliquent maintenant aux rafales FF1 : rafales
  non rapatriées (code 27), téléphone prêt, HDR (code 25, aussi quand `vorqalux-tx` refuse
  l'écran), contrôle « l'émetteur affichait pendant toute la rafale » (le contrôle était à sauter
  faute de lecteur du journal FF1 : il existe, code 23), rapatriement vérifié par SHA-256 et
  suppression contrôlée sur le téléphone. Un émetteur qui s'arrête avant sa première image ne
  laisse aucun dossier d'étape gênant : la même commande se relance.
- Décodage consigné (`--finish … --ff1-decode` → `decode.json`) ; déchargement des rafales FF1
  autorisé sans analyse lab-frame, suppression locale toujours après vérification des SHA-256
  distants.
- §0 : vérification « session Windows ouverte, PC sur secteur » (constat de l'orchestrateur du
  2026-12-04 : session verrouillée, rendu 4 à 10 fois plus lent, cœurs à fréquence réduite ;
  hypothèse non prouvée d'un bridage lié au verrouillage) ; essai à blanc `--dry-run` de la
  commande de rafale.
- Limites : tout cet outillage n'est TESTÉ que sur doublures (faux téléphone, faux émetteur, faux
  récepteur) ; aucune de ses commandes n'a tourné à l'écran ni avec le téléphone.

Relecture de l'outillage et du diagnostic référencé, puis corrections (même jour) :

- §0, contrôle bloquant a : l'ancien `grep` sur `summary.json` et le bilan ne trouvait rien (clés
  anglaises ; le résumé en français ne sortait que sur stdout) ; sortie gardée par `tee` et
  critère lu dans `presents.states_prolonged` et `presents.prep_ms.p99` (lignes essayées, TEST).
- §0 et §4, disque : besoin exact ≈ 16,4 Gio libres au début (et non « 2 × 9,2 »), marge ≈ 1,5
  Gio au relevé du jour, conduite si `df` est en dessous.
- §2 : marges par défaut justifiées par la seule mesure (séance A : marge de fin ≈ 10,3 à 10,9 s)
  et un test aux marges par défaut ajouté (T14) ; ligne du code 23 complétée (`--tx-tail 8` pour
  une marge de FIN insuffisante ; `--finish` recommandé, `--discard` = capture perdue) ; journal
  tamponné de 64 Kio (un émetteur tué perd ≈ 7 s de lignes : NON COUVERT possible à tort), faux
  émetteur aligné sur ce tampon ; INDÉTERMINÉ avec `vorqalux-tx` sorti en erreur désormais classé
  ÉCHEC par `check_run.py` (avant : ALERTE, étape déchargeable malgré le code 23).
- §3 et §6 : diagnostic référencé `ff1-labreplay ff1-run` intégré avec les chemins des étapes
  `F-rN` (le §6 disait qu'un tel outil « n'existait pas encore ») ; nouveaux codes de l'outil :
  6 (référence PARTIELLEMENT incohérente : auparavant, jusqu'à la moitié des états faux passait
  en « cohérente », code 0, ces états retirés des tableaux sans le dire) et 3 pour un journal
  d'une autre émission du même fichier (auparavant 5, « aucun état évalué »).

Après la séance B (note du 2026-12-04 ; rapport `docs/reports/FF1_seanceB.md`) :

- Les mentions « hypothèse non prouvée » d'un bridage par la session verrouillée (§0 et liste
  ci-dessus) sont périmées : la lenteur s'explique pour l'essentiel par la session verrouillée
  (rendu et front 6 à 8 fois plus lents sur deux mesures ; note du §0).
- Les durées de décodage « ≈ 9 à 12 min » (§3 et liste ci-dessus) sont périmées : 44,5 à 92,1 s
  mesurées session ouverte sur les quatre rafales (note du §3).
- La rafale 4 a été filmée HORS PLAN (code 5 expérimental à tenue 6 au lieu du code 4 à tenue 8),
  écart consigné par le labo ; le code 4 n'a pas été filmé.
- Deux rafales (F-r1, F-r3) ont été filmées à un cadrage jugé « trop loin » par l'outil, contre
  le §1 ; leçons de cadrage en tête de ce document.
