#!/usr/bin/env bash
# Enchaîne UNE étape de mesure du labo : capture par adb (VORQALUX Lab Capture), attente de la fin
# de la rafale, rapatriement vérifié, suppression contrôlée sur le téléphone, `vqlab analyze` (et
# `multires`), critères de validité : tout rangé dans un dossier de séance daté sous
# D:/dev/VORQALUX/work/lab/. Avec --defer-pull : CAPTURER D'ABORD (l'étape s'arrête dès la rafale
# enregistrée sur le téléphone), RAPATRIER ENSUITE (--finish, sans l'utilisateur).
#
# Usage (Git Bash, depuis n'importe où) :
#   research/lab/tools/lab-run.sh --step A-b1 [options]            étape du plan research/lab/campaigns/seance1/plan.tsv
#   research/lab/tools/lab-run.sh --list                           liste les étapes du plan
#   research/lab/tools/lab-run.sh --set ISO=400 [--set FOCUS=3.1]  écrit les réglages de séance (session.env) :
#                        SERIAL, EXPOSURE_US, ISO, FOCUS, DISPLAY_A, DISPLAY_B ; machine de calcul
#                        (mode B, tools/remote/vqremote.sh) : OFFLOAD_SSH, OFFLOAD_DIR, OFFLOAD_LAB,
#                        OFFLOAD_TOOLCHAIN, OFFLOAD_THREADS, OFFLOAD_MARGIN_GIB (« ~ » entre apostrophes)
#   research/lab/tools/lab-run.sh --check-only <dossier d'étape>   recalcule les critères de validité
#   research/lab/tools/lab-run.sh --status [séance|étape]          où en est chaque étape : capturée, rapatriée,
#                        téléphone vidé, analysée, contrôlée, codes, déchargée (défaut : --session)
#   research/lab/tools/lab-run.sh --finish <étape|séance> [--codes] [--offload] [--pull-method M] [--keep-on-phone]
#                        termine les étapes différées, DANS L'ORDRE DE CAPTURE : téléphone joignable ?
#                        rapatriement vérifié (tailles et SHA-256, dans capture/.incoming puis renommé),
#                        SUPPRESSION du jeu sur le téléphone seulement après vérification et CONTRÔLÉE
#                        (am start DELETE, status.json et liste des jeux relus), analyse (rejeux multires
#                        par défaut du plan), contrôle check_run.py, puis --codes / --offload. Reprise
#                        sûre après toute interruption : relancer la même commande (un jeu non vérifié
#                        n'est jamais supprimé du téléphone, un jeu local vérifié jamais écrasé)
#   research/lab/tools/lab-run.sh --discard <étape>                supprime du téléphone le jeu d'une étape en
#                        attente SANS le rapatrier (rafale à refaire : émetteur en retard, rafale
#                        interrompue…), après l'avoir arrêtée (STOP) si elle est encore en cours ;
#                        décision de l'opérateur, consignée dans finish.json ; l'étape est CLOSE
#                        (plus jamais reprise par --finish, --codes, --offload)
#   lab-run.sh --cadrage [--target-size 3840x2160|…|640x360] [--distance-cm 32] [--play]
#                        CADRAGE RAPIDE (≈ 30 s au lieu des ≈ 45 s de A-reglage, ESTIMATION) : capture
#                        d'environ 1 s (32 images) de la mire de A-reglage en 1920×1080 (en 4080×3060
#                        si --target-size est 4:3 : ligne A-r0b du plan), émission écourtée (défauts
#                        --tx-delay 2 avec signe d'affichage exigé, --tx-tail 1 : lab-tx --seconds 9
#                        au lieu de 17), rapatriement, analyse, contrôle (check.txt, sans
#                        l'afficher), puis seance1/cadrage.py : échelle ramenée à la taille cible,
#                        verrouillage, marqueurs vus, marges ESTIMÉES, et UNE consigne (« bon »,
#                        « rapprochez / éloignez d'environ N cm », « marqueur coupé … », « écran non
#                        localisé … »), plus « ALERTE exposition » si le blanc est écrêté ou la
#                        dynamique < 80 ; marqueurs comptés sur les images verrouillées (recalage
#                        rejeté : marqueur probablement hors champ) ; --distance-cm : distance
#                        actuelle supposée pour l'estimation (défaut 32). stderr fusionnée dans
#                        stdout. Dossier <A-reglage>-cadrage-HHMMSS ; jamais différé
#
# Rafales FF1 de la séance B (transfert de FICHIER par l'émetteur du PRODUIT ; étapes F-r1 à F-r4
# du plan, sans campagne lab-frame) :
#   lab-run.sh --step F-r2 --ff1 FICHIER [--ff1-code N] [--ff1-hold 8|6] [--ff1-experimental] --defer-pull
#                        lance `vorqalux send FICHIER --profile fast --code N --hold H [--experimental-codes]
#                        --loop --duration S --display N --txlog <étape>/tx_log.jsonl --report
#                        <étape>/tx_bilan.json` (VQ_TX, défaut D:/dev/VORQALUX/.target/main/release/
#                        vorqalux.exe, application nommée vorqalux-tx.exe avant IND-I2-13) à la place de lab-tx, PLEIN ÉCRAN sur l'écran de l'étape ; code,
#                        tenue et codes expérimentaux : ceux de la variante du plan (colonne campaign
#                        « ff1:code=…,hold=… ») sauf --ff1-* (écart signalé et consigné) ; fichier absent,
#                        code ≥ 4 sans --ff1-experimental, écran HDR actif : refus AVANT toute capture.
#                        Même déroulé que --play : place et garde-fous du téléphone, HDR (`vorqalux
#                        displays`), durée d'émission S (délai + chauffe + verrouillage + rafale + marge),
#                        signe d'affichage EXIGÉ (ligne first_present du journal, attendue jusqu'à
#                        --tx-max, défaut 60 s pour une rafale FF1 : préparation du fichier), capture,
#                        arrêt borné de l'émetteur, contrôle de couverture sur le journal
#                        vorqalux-ff1-txlog-1 (tx_check.json : COUVERT, PARTIEL, NON COUVERT → code 23,
#                        INDÉTERMINÉ ; états prolongés, cadence d'états mesurée). run.json → profile
#                        « ff1 », ff1 (fichier, taille, SHA-256, options, binaire, version), tx_rc ; jamais
#                        de campagne ni d'analyse vqlab (--no-analyze implicite)
#   lab-run.sh --finish <étape|séance> [--ff1-decode [--ff1-decode-arg A]…] [--offload]
#                        rafale FF1 : rapatriement vérifié, suppression contrôlée, check_run.py (sans
#                        analyse : images, pertes, horodatages, pose, SHA-256 du rapatriement, couverture
#                        de l'émetteur, états prolongés) ; --ff1-decode : PUIS `vorqalux-lab fast-decode
#                        --capture <jeu> --out <étape>/decode --expect-sha256 <SHA-256 consigné>
#                        [--experimental-codes]` (VQ_RX, défaut D:/dev/VORQALUX/.target/main/release/
#                        vorqalux-lab.exe, outil nommé vorqalux.exe avant IND-I2-13 ; ≈ 10 min par rafale : HORS présence de l'utilisateur), code de
#                        retour et résumé consignés dans <étape>/decode.json (0 PASS, 2 INCOMPLETE,
#                        3 FAIL, 4 REFUSED, 5 NOTHING_RECEIVED), jamais refait s'il existe ; --offload :
#                        déchargement SANS analyse lab-frame (brut local supprimé seulement après
#                        vérification des SHA-256 distants), après le décodage s'il est demandé
#
# Prises FF1-H de la séance G (ARCHITECTURES_plan.md, révision après C0, R-1.2 ; plan
# research/lab/campaigns/seanceG/plan_G.tsv, colonne campaign « ff1h:program=c2:3x4+…,hold=6,file=… », le
# « + » devenant la virgule de --program) : la prise est filmée sur l'ÉMISSION CONTINUE en cours,
# lancée UNE fois par research/lab/tools/seanceG/emission.py start (conduite : seanceG/conduite_G.sh) ;
# lab-run.sh ne lance ni n'arrête jamais l'émetteur :
#   lab-run.sh --step GC-E4 --distance-cm 32 --defer-pull [--countdown N]
#                        REFUS (code 29, rien n'est filmé) sans émission vivante, ou si son programme,
#                        sa tenue ou son fichier diffèrent de la ligne du plan ; --distance-cm EXIGÉ
#                        (consigné dans run.json → distance_cm) ; 30 i/s sans durée d'image imposée
#                        (plage AE (30, 30) ; contrôlée après coup dans stats.json → resolved.ae_range).
#                        Avant ET après la capture : même émission (identifiant, processus : numéro et
#                        instant de création, ligne start du journal), émetteur vivant ; sinon la prise
#                        est en ÉCHEC (code 23, emission_prise.json). La portion du journal continu qui
#                        couvre la prise est extraite dans <étape>/tx_log.jsonl (attente du vidage du
#                        tampon de 64 Kio de vorqalux-tx, quelques secondes) puis contrôlée comme une
#                        rafale FF1 (tx_check.json) ; journal en retard : contrôle refait par --finish
#   lab-run.sh --cadrage --step GC-E4 [--distance-cm 32] [--fenetre 0.93:0.97]
#                        CADRAGE SUR LE SIGNAL FF1-H, dans le mode de la prise : 0,4 à 2 s filmées
#                        (12 images en 4K, 30 en 1440p, 46 en 1080p, 62 en 720p et 640×360), rapatriées
#                        et supprimées du téléphone aussitôt, échelle lue par `vorqalux-lab fast-decode
#                        --types robust --threads 2` (images.csv), puis seanceG/cadrage_g.py : échelle
#                        en éq. 4K, images verrouillées et à 4 marqueurs, UNE consigne (« bon »,
#                        « rapprochez-vous … », « reculez … », « un coin de l'écran sort … ») en dernière
#                        ligne ; fenêtre par défaut 0,93 à 0,97 éq. 4K, 0,465 à 0,485 si la description
#                        de l'étape dit « double distance » (ADR 0013, D-k4) ; brut du cadrage effacé après
#                        lecture (VQ_G_KEEP_CADRAGE_RAW=1 : gardé) ; code 0 bon, 28 à corriger, 1 non mesuré
#   Toute étape qui lance un émetteur (--play, --ff1) est refusée (code 29) tant qu'une émission
#   continue est vivante (un seul émetteur sur l'écran). Toute rafale FF1 ou FF1-H est refusée si sa
#   cadence de capture est inférieure à la cadence d'états (rafraîchissement / tenue : 20 états/s
#   à la tenue 6) : battement caméra / états (ADR 0012, tests).
#
# Garde-fous de capture (étapes physiques, avant la commande CAPTURE) :
#   --max-unpulled-gib N refuse (code 27) une rafale si les rafales NON RAPATRIÉES encore sur le
#                        téléphone (status.json → disk.used_bytes) plus le volume prévu de l'étape
#                        dépassent N Gio (défaut 8, ou VQ_MAX_UNPULLED_GIB) : le 2026-12-03, l'écriture
#                        s'est effondrée après ≈ 10,7 Go écrits d'affilée (midi) et une rafale lancée
#                        avec ≈ 15 Go non rapatriés a perdu 337 images (séance A). Rapatrier d'abord
#                        (--finish) ; --allow-unpulled : décision contraire explicite (consignée) ;
#                        --cadrage : sa capture (rapatriée et supprimée aussitôt) n'est pas comptée
#   --countdown N        compte à rebours de N s (0 à 120) dans la sortie, juste avant de lancer
#                        l'émetteur et la capture (ni émetteur ni CAPTURE encore envoyés, aucun dossier
#                        d'étape : Ctrl-C annule ; le plafond de l'application a pu être relevé). Règle :
#                        une rafale TENUE À LA MAIN ne part jamais sans un « go » explicite de
#                        l'utilisateur, et toujours avec --countdown
#
# Le dossier d'étape, run.json (pull_state « capture en cours »), finish.json et PULL_PENDING sont
# écrits AVANT l'envoi de la commande CAPTURE : toute rafale envoyée est visible de --finish,
# --status et --discard, même si lab-run.sh est interrompu ou sort en erreur pendant la rafale
# (adb hors ligne, téléphone verrouillé, émetteur lent à s'arrêter, fenêtre fermée). Une capture
# dont la fin n'a pas été constatée est « À VÉRIFIER » : --finish lit alors le téléphone ; jeu
# absent (rien d'enregistré : étape close), rafale encore en cours (reprise plus tard), jeu complet
# (rapatrié comme les autres) ou jeu partiel / en échec (code 26 : --discard, ou --accept-partial).
#
# Options :
#   --session DIR        dossier de séance (défaut : $VQLAB_SESSION, sinon
#                        D:/dev/VORQALUX/work/lab/seance1-AAAAMMJJ) ; contient session.env
#   --serial S           série adb (défaut : SERIAL de session.env, sinon S24PLUS-A)
#   --exposure-us E      pose de séance en µs (défaut : EXPOSURE_US de session.env, sinon 8000)
#   --iso I              ISO de séance (défaut : ISO de session.env ; absent = déduit de l'AE)
#   --focus F            auto | continuous | infinity | dioptries (défaut : FOCUS, sinon auto)
#   --frames N           remplace le nombre d'images du plan (essais)
#   --suffix X           suffixe du dossier d'étape (refaire une étape en ÉCHEC : --suffix bis ;
#                        multirecepteurs.py ne garde alors que la dernière capture de la répétition)
#   --rep N              répétition N (≥ 1) de l'étape : dossier <étape>-rN (N ≥ 2), run.json →
#                        repetition ; rejoue l'étape SANS écraser les précédentes. Colonnes du plan
#                        « repetitions_s1 » (palier de la séance 1) et « repetitions » (cible de
#                        puissance 80 %), MODULATIONS.md §6.1, amendement 5. Campagne multi-récepteurs,
#                        N ≥ 2 : variante campaigns/seance1/repetitions/<campagne>_rNN.json (mêmes
#                        conditions, autre graine : autres données affichées) ; en simulation, graine
#                        du canal et début de rafale tirés de « <étape>-rN »
#   --play               lance AUSSI l'émetteur plein écran lab-tx pendant la capture (jamais sans
#                        cette option) ; --display N (défaut : DISPLAY_A / DISPLAY_B de session.env,
#                        sinon l'unique écran de la résolution de l'étape dans `lab-tx displays`)
#   --tx-delay S         la commande CAPTURE part quand lab-tx AFFICHE : ligne « first_present » de son
#                        journal ou « lab-tx : première image présentée » sur sa sortie (lab-tx qui vide
#                        sa ligne « start » : signe attendu jusqu'à --tx-max S, défaut 30 s, échec
#                        sinon) ; lab-tx plus ancien (journal tamponné) : délai fixe de S s (défaut 6 :
#                        séance 1, `sleep 3` + 1,2 s de retard mesuré + 1,8 s de marge)
#   --tx-margin S        attente après le signe d'affichage avant la commande CAPTURE (défaut 0,5 s ;
#                        avec un lab-tx qui donne le signe, --tx-delay n'a plus d'effet : c'est CETTE
#                        option qu'il faut allonger si tx_check.json dit « avance » insuffisante)
#   --tx-need-sign       exige ce signe dans tous les cas (échec après --tx-max S ; toujours exigé
#                        pour une rafale FF1)
#   --reserve-for / --phone-cap-gib sans --step : préalable autonome (place et plafond du téléphone)
#   --tx-tail S          marge de fin d'émission (défaut 4 s) : lab-tx --seconds = délai + rafale +
#                        chauffe + 3 s de verrouillage + S (+ l'excédent de --tx-margin sur 0,5 s) ;
#                        lab-tx est attendu au plus --seconds + 15 s après son lancement, puis arrêté
#   --from C --to C      sous-plage de conditions jouée par lab-tx (avec --play ; à indiquer aussi
#                        sans --play si l'émetteur lancé à part joue une sous-plage)
#   --txlog FICHIER      journal lab-tx à passer à l'analyse (émetteur lancé à part)
#   --hdr on|off|any     état HDR exigé de l'écran (displays.json, contrôlé AVANT la rafale et par
#                        check_run.py). Défaut : off pour A-r<chiffre>… (séance A, ADR 0012) et A-a2, on pour
#                        A-a1, any ailleurs
#   --defer-pull         (ou VQ_DEFER_PULL=1) l'étape s'arrête dès la rafale enregistrée sur le
#                        téléphone : run.json (pull_state « en attente »), marqueur PULL_PENDING et
#                        finish.json ; ni rapatriement, ni suppression, ni analyse (--finish ensuite)
#   --reserve-for E1,E2… avant la première étape différée : place de TOUTE la série (somme des volumes
#                        du plan des étapes pas encore filmées) ; plafond de l'application relevé
#                        (CONFIG cap_mib) et vérifié dans status.json, espace libre réel du téléphone
#                        vérifié (série + 2 Gio de réserve de l'application) ; refus clair sinon
#   --phone-cap-gib N    plafond explicite de l'application (CONFIG cap_mib), vérifié dans status.json
#   --pull-method M      auto | cat | tar | pull (pull-capture.sh ; pull exige --extra storage=external)
#   --no-analyze         rapatrie sans analyser (implicite pour une rafale FF1)
#   --multires F         facteurs de rejeu réduit en plus de l'analyse (ex. « 2 », « none »). Défaut
#                        (1re répétition seulement) : 2 pour *-b1 et *-d2 (recalage contre la capture
#                        1080p) ; 1.5,2 pour *-d1, *-d3, *-m1, *-m3 (rejeux de REMPLACEMENT des tailles
#                        non annoncées : ÷1,5 de ÷1, ÷1,5 et ÷2 de ÷2 pour ÷3 et ÷4 ; NON VALIDÉS,
#                        jamais dans un verdict, MODULATIONS.md §5, §8.3 et §6.1)
#   --codes              lance aussi `vqlab codes` (rejeu du codage, CODES.md) sur le jeu, dans
#                        <étape>/codes/ (défaut : --interleave aucun,etat --batch 3 ; verdict à codes
#                        souples, amendement 4 de MODULATIONS.md §6.1) ; avant --drop-raw
#   --codes-arg A        option de `vqlab codes` remplaçant ce défaut (répétable)
#   --analyze-arg A      option supplémentaire de `vqlab analyze` (répétable, ex. --analyze-arg --exclude-off-target)
#   --keep-on-phone      ne supprime pas le jeu du téléphone après rapatriement vérifié
#   --accept-partial     (--finish) rapatrie AUSSI un jeu partiel ou en échec d'une capture « à
#                        vérifier » (sinon code 26 : décision de l'opérateur) ; check_run.py dira ÉCHEC
#   --extra CLÉ=VAL      extra supplémentaire de la commande CAPTURE (répétable ; ex. warmup_ms=3000,
#                        nr=fast, ois=on, storage=external ; CAPTURE_ANDROID.md §4 : l'application
#                        refuse les clés inconnues)
#   --force-disk         ignore le contrôle d'espace libre sur le PC
#   --simulate [CANAL]   RÉPÉTITION SANS MATÉRIEL : `vqlab simulate` (canal typical par défaut)
#                        remplace la capture adb ; aucun appel à adb ni à lab-tx
#   --drop-raw           supprime luma.raw (et chroma.raw) après l'analyse. En simulation : toujours.
#                        En capture (mesure physique) : exige --codes, et ne supprime que si l'analyse
#                        (report.json) et `vqlab codes` (codes_states.csv) ont abouti et que l'étape
#                        n'est pas en ÉCHEC ; rejeu d'autres décodeurs alors IMPOSSIBLE : à n'employer
#                        que sur décision de l'utilisateur (disque, PROCEDURE.md §0, mode A)
#   --offload            MODE B (défaut de la séance, PROCEDURE.md §0) : APRÈS l'analyse et le contrôle
#                        check_run.py, décharge le jeu brut vers la machine de calcul
#                        (`tools/remote/vqremote.sh offload <étape>` : OFFLOAD_SSH / OFFLOAD_DIR de
#                        session.env ou de l'environnement), vérifie taille et SHA-256 de chaque fichier
#                        des deux côtés, écrit <étape>/offload.json et SEULEMENT ALORS supprime
#                        luma.raw / chroma.raw en local. Étape en ÉCHEC : rien n'est déchargé ni
#                        supprimé. Déchargement en échec : brut gardé, étape valide, code de sortie
#                        de vqremote.sh (2 réglage OFFLOAD_* invalide ; 3 à 13 : liste dans
#                        vqremote.py et PROCEDURE.md §7), reprise par
#                        `vqremote.sh offload <étape | séance>`. Exclusif de --drop-raw. Rafale FF1 :
#                        après le contrôle check_run.py seul (aucune analyse lab-frame n'existe)
#   --dry-run            affiche les commandes sans rien exécuter
#
# Codes de sortie : 0 fait ; 1 ÉCHEC du contrôle ou erreur ; 2 à 13 déchargement (vqremote.sh) ;
# 20 téléphone pas prêt (injoignable, éteint, verrouillé, application pas au premier plan, commande
# non prise en compte : le message dit quoi demander à l'utilisateur) ; 21 rapatriement non vérifié
# (jeu laissé sur le téléphone) ; 22 suppression sur le téléphone non faite (jeu local vérifié) ;
# 23 l'émetteur n'affichait pas pendant toute la rafale ; 24 place ou plafond insuffisant sur le
# téléphone ; 25 état HDR de l'écran contraire à l'étape (rafale FF1 : aussi vorqalux-tx qui refuse
# un écran HDR actif ; rien n'est filmé) ; 26 (--finish) capture « à vérifier »
# dont le jeu est partiel ou en échec sur le téléphone : --discard <étape> (libère le téléphone)
# ou --finish <étape> --accept-partial (le rapatrie quand même) ; 27 trop de rafales non rapatriées
# sur le téléphone (--max-unpulled-gib : --finish d'abord, ou --allow-unpulled) ; 28 (--cadrage)
# cadrage à corriger (la consigne est la dernière ligne de la sortie) ; 29 émission continue
# absente, morte ou différente du plan (étape ff1h), ou vivante alors que l'étape lancerait un autre
# émetteur : rien n'est filmé.
#
# Le pilotage par adb et le journal de l'émetteur forment un BANC DE MESURE : rien n'est renvoyé à
# l'émetteur, le protocole reste strictement unidirectionnel. Le script n'exécute lab-tx qu'avec
# --play (plein écran sur l'écran choisi : prévenir l'utilisateur avant) et `lab-tx displays`
# (inventaire des écrans, sans fenêtre) en capture ; l'application vorqalux (VQ_TX, nommée
# vorqalux-tx avant IND-I2-13 ; libellé « vorqalux-tx » gardé dans les messages et run.json) qu'avec
# --ff1 (plein écran, même règle) et `displays` / `--version` (sans fenêtre) ; l'outil de
# recherche vorqalux-lab (VQ_RX ; fast-decode, hors ligne) qu'avec --ff1-decode.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
LAB=$(cd "$HERE/.." && pwd)
# Chemins Windows (D:/…) : python, vqlab et lab-tx sont des programmes Windows natifs.
HERE=$(cygpath -m "$HERE" 2>/dev/null || echo "$HERE")
LAB=$(cygpath -m "$LAB" 2>/dev/null || echo "$LAB")
PLAN=${VQ_PLAN:-$LAB/campaigns/seance1/plan.tsv}
CAMPDIR=$LAB/campaigns
VQLAB=${VQLAB:-D:/dev/VORQALUX/.target/lab/release/vqlab.exe}
LABTX=${LABTX:-D:/dev/VORQALUX/.target/lab/release/lab-tx.exe}
# Rafales FF1 (--ff1) : émetteur et récepteur hors ligne du PRODUIT (workspace principal).
# Binaires renommés à IND-I2-13 : vorqalux-tx.exe -> vorqalux.exe, vorqalux.exe -> vorqalux-lab.exe.
VQ_TX=${VQ_TX:-D:/dev/VORQALUX/.target/main/release/vorqalux.exe}
VQ_RX=${VQ_RX:-D:/dev/VORQALUX/.target/main/release/vorqalux-lab.exe}
PY=${PYTHON:-python}
PKG=com.vorqalux.lab
export MSYS_NO_PATHCONV=1

die() { echo "lab-run : $*" >&2; exit 1; }
die_code() { local c=$1; shift; echo "lab-run : $*" >&2; exit "$c"; }
usage() { awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; }
# Python Windows écrit des fins de ligne CRLF : retirées (mapfile, read), code de sortie conservé (pipefail).
py() { "$PY" -I -B -X utf8 "$@" | tr -d '\r'; }
gib() { awk -v b="$1" 'BEGIN { printf "%.2f", b / 2^30 }'; }
ST=$HERE/seance1/sessiontool.py

STEP="" SESSION=${VQLAB_SESSION:-} SERIAL="" EXP_US="" ISO="" FOCUS="" FRAMES_OVR="" SUFFIX=""
PLAY=0 DISPLAY_IDX="" FROM="" TO="" TXLOG="" ANALYZE=1 MULTIRES="" KEEP=0 FORCE_DISK=0 REP=1
SIMULATE="" DROP_RAW=0 DRY=0 LIST=0 CHECK_ONLY="" CODES=0 SETS=() ANARGS=() EXTRAS=() CODARGS=() OFFLOAD=0
DEFER=0 FINISH="" STATUS_OF="" DO_STATUS=0 DISCARD="" RESERVE_FOR="" PHONE_CAP_GIB="" PULL_METHOD=auto
TX_DELAY=6 TX_TAIL=4 TX_NEED_SIGN=0 TX_MAX=30 HDR_REQ="" SERIAL_OPT="" MULTIRES_SET=0
TX_MARGIN=${VQ_TX_SIGN_MARGIN:-0.5} ACCEPT_PARTIAL=0
CADRAGE=0 TARGET_SIZE=3840x2160 DIST_CM=32 COUNTDOWN=0 MAX_UNPULLED_GIB=${VQ_MAX_UNPULLED_GIB:-8} ALLOW_UNPULLED=0
TX_TAIL_SET=0 TX_DELAY_SET=0 CHECK_QUIET=0 UNPULLED_BEFORE="" UNPULLED_OVERRIDE=0
# FF1 : options (--ff1…), étape FF1 du plan, émetteur lancé (lab-tx ou vorqalux-tx), état relu de run.json.
FF1_FILE="" FF1_CODE="" FF1_HOLD="" FF1_EXP=0 FF1_DECODE=0 FF1_DECARGS=() FF1_STEP=0 FF1_JSON=""
TX_MAX_SET=0 NOANALYZE_CLI=0 TXNAME=lab-tx TXBIN=$LABTX TXOUT="" TX_ENDED=0 TX_KILLED=0
RUN_PROFILE="" RUN_FF1_FILE="" RUN_FF1_SHA="" RUN_FF1_EXP=0 RUN_FF1_SIZE=""
# Séance G (étapes ff1h) : émission continue (seanceG/emission.py), distance relevée, cadrage FF1-H.
FF1H=0 RUN_FF1H=0 DIST_SET=0 FENETRE="" CADRAGE_G=0 DIST_CLASSE="" EM_ID=""
EMI=$HERE/seanceG/emission.py
[ "${VQ_DEFER_PULL:-0}" = 1 ] && DEFER=1
while [ $# -gt 0 ]; do
  case "$1" in
    --step) STEP=$2; shift 2 ;;
    --session) SESSION=$2; shift 2 ;;
    --serial) SERIAL=$2; SERIAL_OPT=$2; shift 2 ;;
    --exposure-us) EXP_US=$2; shift 2 ;;
    --iso) ISO=$2; shift 2 ;;
    --focus) FOCUS=$2; shift 2 ;;
    --frames) FRAMES_OVR=$2; shift 2 ;;
    --suffix) SUFFIX=$2; shift 2 ;;
    --rep) REP=$2; shift 2 ;;
    --codes) CODES=1; shift ;;
    --codes-arg) CODARGS+=("$2"); shift 2 ;;
    --play) PLAY=1; shift ;;
    --display) DISPLAY_IDX=$2; shift 2 ;;
    --tx-delay) TX_DELAY=$2; TX_DELAY_SET=1; shift 2 ;;
    --tx-tail) TX_TAIL=$2; TX_TAIL_SET=1; shift 2 ;;
    --cadrage) CADRAGE=1; shift ;;
    --target-size) TARGET_SIZE=$2; shift 2 ;;
    --distance-cm) DIST_CM=$2; DIST_SET=1; shift 2 ;;
    --fenetre) FENETRE=$2; shift 2 ;;
    --countdown) COUNTDOWN=$2; shift 2 ;;
    --max-unpulled-gib) MAX_UNPULLED_GIB=$2; shift 2 ;;
    --allow-unpulled) ALLOW_UNPULLED=1; shift ;;
    --tx-need-sign) TX_NEED_SIGN=1; shift ;;
    --tx-max) TX_MAX=$2; TX_MAX_SET=1; shift 2 ;;
    --ff1) FF1_FILE=$2; shift 2 ;;
    --ff1-code) FF1_CODE=$2; shift 2 ;;
    --ff1-hold) FF1_HOLD=$2; shift 2 ;;
    --ff1-experimental) FF1_EXP=1; shift ;;
    --ff1-decode) FF1_DECODE=1; shift ;;
    --ff1-decode-arg) FF1_DECARGS+=("$2"); shift 2 ;;
    --tx-margin) TX_MARGIN=$2; shift 2 ;;
    --accept-partial) ACCEPT_PARTIAL=1; shift ;;
    --from) FROM=$2; shift 2 ;;
    --to) TO=$2; shift 2 ;;
    --txlog) TXLOG=$2; shift 2 ;;
    --hdr) HDR_REQ=$2; shift 2 ;;
    --no-analyze) ANALYZE=0; NOANALYZE_CLI=1; shift ;;
    --multires) MULTIRES=$2; MULTIRES_SET=1; shift 2 ;;
    --analyze-arg) ANARGS+=("$2"); shift 2 ;;
    --keep-on-phone) KEEP=1; shift ;;
    --force-disk) FORCE_DISK=1; shift ;;
    --simulate)
      if [ $# -ge 2 ] && [[ "$2" != --* ]]; then SIMULATE=$2; shift 2; else SIMULATE=typical; shift; fi ;;
    --drop-raw) DROP_RAW=1; shift ;;
    --offload) OFFLOAD=1; shift ;;
    --defer-pull) DEFER=1; shift ;;
    --finish) FINISH=$2; shift 2 ;;
    --discard) DISCARD=$2; shift 2 ;;
    --status)
      DO_STATUS=1
      if [ $# -ge 2 ] && [[ "$2" != --* ]]; then STATUS_OF=$2; shift 2; else shift; fi ;;
    --reserve-for) RESERVE_FOR=$2; shift 2 ;;
    --phone-cap-gib) PHONE_CAP_GIB=$2; shift 2 ;;
    --pull-method) PULL_METHOD=$2; shift 2 ;;
    --dry-run) DRY=1; shift ;;
    --list) LIST=1; shift ;;
    --set) SETS+=("$2"); shift 2 ;;
    --check-only) CHECK_ONLY=$2; shift 2 ;;
    --extra) EXTRAS+=("$2"); shift 2 ;;
    -h|--help) usage ;;
    *) die "option inconnue : $1" ;;
  esac
done
case "$PULL_METHOD" in auto|cat|tar|pull) ;; *) die "--pull-method : auto, cat, tar ou pull" ;; esac
case "$HDR_REQ" in ""|on|off|any) ;; *) die "--hdr : on, off ou any" ;; esac
[[ "$TX_DELAY" =~ ^[0-9]+(\.[0-9]+)?$ && "$TX_TAIL" =~ ^[0-9]+(\.[0-9]+)?$ && "$TX_MAX" =~ ^[0-9]+(\.[0-9]+)?$ \
   && "$TX_MARGIN" =~ ^[0-9]+(\.[0-9]+)?$ ]] \
  || die "--tx-delay / --tx-tail / --tx-max / --tx-margin : nombre de secondes attendu"
[ -z "$PHONE_CAP_GIB" ] || [[ "$PHONE_CAP_GIB" =~ ^[0-9]+(\.[0-9]+)?$ ]] || die "--phone-cap-gib : nombre de Gio attendu"
[[ "$MAX_UNPULLED_GIB" =~ ^[0-9]+(\.[0-9]+)?$ ]] || die "--max-unpulled-gib : nombre de Gio attendu"
[[ "$COUNTDOWN" =~ ^[0-9]{1,3}$ ]] && COUNTDOWN=$((10#$COUNTDOWN)) && [ "$COUNTDOWN" -le 120 ] \
  || die "--countdown : nombre entier de secondes, 0 à 120"   # 10# : « 08 » n'est pas de l'octal
[[ "$DIST_CM" =~ ^[0-9]+([.,][0-9]+)?$ ]] || die "--distance-cm : nombre de centimètres attendu"
DIST_CM=${DIST_CM/,/.}
[[ "$TARGET_SIZE" =~ ^(3840x2160|1920x1080|2560x1440|1280x720|640x360|4080x3060|4000x3000)$ ]] \
  || die "--target-size : 3840x2160, 2560x1440, 1920x1080, 1280x720, 640x360, 4080x3060 ou 4000x3000"
[ -z "$FENETRE" ] || [[ "$FENETRE" =~ ^[0-9]+([.,][0-9]+)?:[0-9]+([.,][0-9]+)?$ ]] \
  || die "--fenetre : LO:HI en éq. 4K attendu (ex. 0.93:0.97)"
FENETRE=${FENETRE//,/.}
[ -z "$FF1_CODE" ] || [[ "$FF1_CODE" =~ ^[0-6]$ ]] || die "--ff1-code : 0 à 6 (4 à 6 : avec --ff1-experimental)"
[ -z "$FF1_HOLD" ] || [[ "$FF1_HOLD" =~ ^(6|8)$ ]] || die "--ff1-hold : 8 (défaut du produit) ou 6 (EXPÉRIMENTAL)"
if [ -z "$FF1_FILE" ] && { [ -n "$FF1_CODE$FF1_HOLD" ] || [ "$FF1_EXP" = 1 ]; }; then
  die "--ff1-code / --ff1-hold / --ff1-experimental : avec --ff1 <fichier> seulement"
fi
[ ${#FF1_DECARGS[@]} = 0 ] || [ "$FF1_DECODE" = 1 ] || die "--ff1-decode-arg : avec --ff1-decode seulement"

if [ -n "$CHECK_ONLY" ]; then
  py "$HERE/seance1/check_run.py" "$CHECK_ONLY"; exit $?
fi
if [ "$LIST" = 1 ]; then
  grep -v '^#' "$PLAN" | cut -f1,2,4,5,6,7,8,9,10,12,13,14,15,16 | column -t -s $'\t'
  exit 0
fi

[ -n "$SESSION" ] || SESSION=D:/dev/VORQALUX/work/lab/seance1-$(date +%Y%m%d)
SESSION=$(cygpath -m "$SESSION" 2>/dev/null || echo "$SESSION")
ENVF=$SESSION/session.env

if [ "$DO_STATUS" = 1 ]; then
  T=${STATUS_OF:-$SESSION}
  if [ ! -d "$T" ] && [ -d "$SESSION/$T" ]; then T=$SESSION/$T; fi
  [ -d "$T" ] || die "--status : dossier introuvable : $T"
  py "$ST" status "$(cygpath -m "$T" 2>/dev/null || echo "$T")" --seuil-gib "$MAX_UNPULLED_GIB"; exit $?
fi

# Réglages de séance : lignes CLÉ=valeur (lues sans exécution de code).
sess_get() { [ -f "$ENVF" ] && sed -n "s/^$1=\([A-Za-z0-9._:-]*\)\r\{0,1\}\$/\1/p" "$ENVF" | tail -1 || true; }
if [ ${#SETS[@]} -gt 0 ]; then
  mkdir -p "$SESSION"; touch "$ENVF"
  for kv in "${SETS[@]}"; do
    k=${kv%%=*}; v=${kv#*=}
    case "$k" in
      SERIAL|EXPOSURE_US|ISO|FOCUS|DISPLAY_A|DISPLAY_B)
        [[ "$v" =~ ^[A-Za-z0-9._:-]*$ ]] || die "--set : valeur invalide « $v »" ;;
      # Machine de calcul (tools/remote/vqremote.sh) : commande ssh complète, dossiers distants.
      # Valeurs privées (compte, adresse, clé) : dans session.env seulement, jamais dans le dépôt.
      # « ~ » entre apostrophes (--set 'OFFLOAD_DIR=~/…'), sinon Git Bash le développe en local.
      OFFLOAD_SSH|OFFLOAD_DIR|OFFLOAD_LAB|OFFLOAD_TOOLCHAIN|OFFLOAD_THREADS|OFFLOAD_MARGIN_GIB)
        [[ "$v" =~ ^[A-Za-z0-9._:/@~=\ -]*$ ]] || die "--set : valeur invalide « $v »" ;;
      *) die "--set : clé inconnue $k" ;;
    esac
    grep -v "^$k=" "$ENVF" > "$ENVF.tmp" || true
    echo "$k=$v" >> "$ENVF.tmp"; mv "$ENVF.tmp" "$ENVF"
  done
  echo "== $ENVF =="; cat "$ENVF"
  [ -z "$STEP" ] && exit 0
fi

# Verrou de SÉANCE (relecture du lot G0) : une seule commande lab-run.sh pilote le téléphone à la fois
# dans une séance (capture, cadrage, --finish, --discard, réserve) ; un rapatriement de fin lancé en
# arrière-plan ne court jamais sous un cadrage ou une prise (2026-12-03 : écriture du téléphone
# effondrée, images perdues), et deux --finish ne transfèrent jamais le même jeu. Dossier
# <séance>/.lab-run.verrou créé atomiquement (pid, date, commande) ; tenu par un processus vivant :
# refus, code 30 ; orphelin (processus disparu) : repris. Libéré à la sortie (trap EXIT).
VERROU=""
verrou_liberer() { [ -n "$VERROU" ] && rm -rf "$VERROU"; VERROU=""; return 0; }
verrou_prendre() {
  local d=$SESSION/.lab-run.verrou pid i
  mkdir -p "$SESSION"
  for i in 1 2 3 4; do
    if mkdir "$d" 2> /dev/null; then
      printf '%s\n%s\n%s\n' "$$" "$(date +%Y-%m-%dT%H:%M:%S)" "$1" > "$d/info"
      VERROU=$d
      trap verrou_liberer EXIT
      return 0
    fi
    pid=$(sed -n 1p "$d/info" 2> /dev/null || true)
    if [ -z "$pid" ] && [ "$i" -lt 3 ]; then sleep 1; continue; fi   # verrou en cours d'écriture
    if [ -n "$pid" ] && kill -0 "$pid" 2> /dev/null; then
      die_code 30 "séance OCCUPÉE : « $(sed -n 3p "$d/info" 2> /dev/null) » (lab-run.sh, pid $pid, depuis $(sed -n 2p "$d/info" 2> /dev/null | cut -c12-)) pilote déjà le téléphone (rapatriement de « fin » en arrière-plan ?) : ATTENDRE sa fin (dernière ligne « ; code N »), puis relancer ; rien n'a été lancé ni filmé"
    fi
    rm -rf "$d"                                                       # orphelin : repris
  done
  die_code 30 "verrou de séance $d impossible à prendre : rien n'a été lancé ni filmé"
}
if [ "$DRY" = 0 ] && { [ -n "$FINISH$DISCARD$RESERVE_FOR$PHONE_CAP_GIB" ] || { { [ -n "$STEP" ] || [ "$CADRAGE" = 1 ]; } && [ -z "$SIMULATE" ]; }; }; then
  [ "$CADRAGE" = 1 ] && [ -z "$STEP" ] && STEP_V=cadrage || STEP_V=${STEP:-}
  verrou_prendre "${FINISH:+--finish $(basename "$FINISH")}${DISCARD:+--discard $(basename "$DISCARD")}${STEP_V:+--step $STEP_V}$([ "$CADRAGE" = 1 ] && echo " --cadrage")"
fi

[ -n "$SERIAL" ] || SERIAL=$(sess_get SERIAL); [ -n "$SERIAL" ] || SERIAL=S24PLUS-A
[ "$OFFLOAD" = 1 ] && [ "$DROP_RAW" = 1 ] && die "--offload (mode B : brut gardé sur la machine de calcul) et --drop-raw (mode A : brut détruit) s'excluent"
# --offload --no-analyze : refusé pour une étape lab-frame (contrôlé après lecture du plan pour --step) ;
# une rafale FF1 n'est jamais analysée par vqlab : --finish <étape> --offload suffit.
if [ "$OFFLOAD" = 1 ] && [ "$ANALYZE" = 0 ] && [ -z "$STEP" ]; then
  die "--offload exige l'analyse locale (le brut n'est déchargé qu'après analyse et contrôle) ; rafale FF1 : --finish <étape> --offload, sans --no-analyze"
fi
# Cadrage rapide : une courte capture de la mire de réglage, rapatriée et analysée tout de suite.
if [ "$CADRAGE" = 1 ]; then
  # Une seule sortie (erreurs comprises, processus fils aussi) : la consigne reste la dernière ligne
  # même quand stdout et stderr sont recueillis séparément puis mis bout à bout.
  exec 2>&1
  [ -z "$FINISH$DISCARD$RESERVE_FOR$PHONE_CAP_GIB" ] || die "--cadrage : sans --finish, --discard, --reserve-for ni --phone-cap-gib"
  [ -z "$FF1_FILE" ] && [ "$FF1_DECODE" = 0 ] || die "--cadrage : sans --ff1 ni --ff1-decode (le cadrage filme la mire lab-frame)"
  [ "$DEFER" = 0 ] || die "--cadrage : jamais différé (la consigne exige le rapatriement et l'analyse tout de suite)"
  [ "$ANALYZE" = 1 ] && [ "$CODES" = 0 ] && [ "$OFFLOAD" = 0 ] && [ "$DROP_RAW" = 0 ] && [ "$REP" = 1 ] \
    || die "--cadrage : sans --no-analyze, --codes, --offload, --drop-raw ni --rep"
  # Séance G : cadrage SUR LE SIGNAL FF1-H d'une étape ff1h, dans le mode de la prise (l'émission
  # continue occupe l'écran : la mire lab-frame ne peut pas être affichée). Images par mode : 0,4 à 2 s,
  # 4K bornée pour rester sous 30 s au total au débit de rapatriement le plus bas de C0 (9,0 Mio/s ;
  # seanceG/plan_g.py --couts).
  CAD_ROW=""
  [ -z "$STEP" ] || CAD_ROW=$(awk -F'\t' -v s="$STEP" '$1 == s' "$PLAN" 2> /dev/null || true)
  case "$(cut -f3 <<<"$CAD_ROW")" in ff1h:*) CADRAGE_G=1 ;; esac
  if [ "$CADRAGE_G" = 1 ]; then
    if [ -z "$FRAMES_OVR" ]; then
      case "$(cut -f5 <<<"$CAD_ROW")" in
        3840x2160) FRAMES_OVR=12 ;; 2560x1440) FRAMES_OVR=30 ;; 1920x1080) FRAMES_OVR=46 ;; *) FRAMES_OVR=62 ;;
      esac
    fi
  else
    case "$TARGET_SIZE" in
      4080x3060|4000x3000) CAD_STEP=A-r0b ;;   # champ 4:3 : se juge sur une capture 4:3 (ligne A-r0b, 1 s)
      *) CAD_STEP=A-reglage ;;                 # champ 16:9 : 1920×1080, mire de réglage
    esac
    if [ -z "$STEP" ]; then STEP=$CAD_STEP
    else
      case "$STEP" in *-reglage|A-r0a|A-r0b) ;; *) die "--cadrage : --step attendu *-reglage, A-r0a, A-r0b ou une étape ff1h du plan de la séance G (reçu $STEP)" ;; esac
    fi
    [ -n "$FRAMES_OVR" ] || FRAMES_OVR=32       # ≈ 1 s à 30 i/s
    [ "$TX_TAIL_SET" = 1 ] || TX_TAIL=1         # l'émetteur n'a pas à durer après la rafale : rapatriement plus tôt
    # lab-tx compte --seconds depuis sa première présentation (play.rs, t_start) et la commande CAPTURE
    # part au signe d'affichage (+ --tx-margin) : 2 s suffisent au lieu des 6 s du délai fixe (MESURE du
    # 2026-12-03 au soir, A-reglage-c2 : première image filmée 3,06 s après la première présentation).
    # Signe EXIGÉ : un lab-tx sans signe partirait trop tôt (échec net plutôt qu'une mire absente).
    if [ "$TX_DELAY_SET" = 0 ]; then TX_DELAY=2; TX_NEED_SIGN=1; fi
  fi
  SUFFIX=${SUFFIX:+$SUFFIX-}cadrage-$(date +%H%M%S)
  MULTIRES=none MULTIRES_SET=1 CHECK_QUIET=1
fi
# shellcheck source=lab-lib.sh
. "$HERE/lab-lib.sh"

CMDLOG=/dev/null
run() {
  printf '+' >> "$CMDLOG"; printf ' %q' "$@" >> "$CMDLOG"; printf '\n' >> "$CMDLOG"
  if [ "$DRY" = 1 ]; then { printf '[dry-run]'; printf ' %q' "$@"; printf '\n'; } >&2; return 0; fi
  # Appel adb court (commande, état) : délai maximal (adb peut rester bloqué, appareil « offline »).
  if [ "$1" = adb ]; then timeout "${VQ_ADB_TIMEOUT:-30}" "$@"; else "$@"; fi
}
mark() {
  [ "$DRY" = 1 ] && return 0
  py "$ST" mark "$RUN" "$@" > /dev/null || echo "   (finish.json : consignation de « $1 » impossible)" >&2
}
# État consigné dans finish.json → stages (pas dans l'historique).
has_stage() { [ -f "$RUN/finish.json" ] && [[ $'\n'"$(py "$ST" stages "$RUN")"$'\n' == *$'\n'"$1"$'\n'* ]]; }
is_closed() { has_stage discarded || has_stage capture_absent; }

# ================================================================== analyse, contrôle, codes, déchargement
# Variables : RUN, SET, CAMP, SCREEN_WH, REFRESH, TXLOG, ANARGS, CARGS, MULTIRES, CODES, ANALYZE,
# SIMULATE, DROP_RAW, OFFLOAD, DRY, TRACK (finish.json tenu). RESUME=1 : ne refait pas ce qui est fait.
# Résultat dans POST_STATUS (0, 1 ÉCHEC ou erreur, 2 à 13 déchargement) ; rend toujours 0.
post_capture() {
  local resume=${1:-0} CAPDIR=$RUN/capture/$SET ostatus
  POST_STATUS=0; CODES_OK=0
  if [ "$ANALYZE" = 1 ]; then
    AARGS=(--campaign "$CAMP" --screen "$SCREEN_WH" --refresh "$REFRESH")
    [ -n "$TXLOG" ] && [ -f "$TXLOG" ] && AARGS+=(--txlog "$TXLOG")
    AARGS+=("${ANARGS[@]}")
    local redo_multires=1
    if [ "$resume" = 1 ] && [ -f "$RUN/analyse/report.json" ] && has_stage analyzed; then
      echo "   analyse déjà faite (finish.json)"
      # Rejeux multires : étape distincte de finish.json (un rejeu interrompu APRÈS l'analyse est refait).
      if [ -z "$MULTIRES" ] || has_stage multires; then redo_multires=0
      else echo "   rejeux multires ($MULTIRES) absents ou interrompus : refaits"; fi
    elif [ "$DRY" = 1 ]; then
      run "$VQLAB" analyze "$CAPDIR" --out "$RUN/analyse" "${AARGS[@]}"
    else
      [ "$resume" = 1 ] && rm -rf "$RUN/analyse"   # analyse interrompue : refaite
      if ! run "$VQLAB" analyze "$CAPDIR" --out "$RUN/analyse" "${AARGS[@]}" 2>&1 | tr '\r' '\n' \
          | { grep -v '^analyse [0-9]' || true; } > "$RUN/analyse.log"; then
        echo "lab-run : vqlab analyze en échec (voir $RUN/analyse.log)" >&2
        POST_STATUS=1; return 0
      fi
      [ "$TRACK" = 1 ] && mark analyzed
    fi
    if [ "$DRY" = 0 ] && [ -n "$MULTIRES" ] && [ "$redo_multires" = 1 ]; then
      rm -rf "$RUN/multires"
      if run "$VQLAB" multires "$CAPDIR" --out "$RUN/multires" --factors "$MULTIRES" "${AARGS[@]}" 2>&1 | tr '\r' '\n' \
          | { grep -v '^\(analyse\|multires\) [0-9]' || true; } > "$RUN/multires.log"; then
        [ "$TRACK" = 1 ] && mark multires "$MULTIRES"
      else
        echo "   vqlab multires en échec (voir $RUN/multires.log ; refait au prochain --finish)" >&2
      fi
    fi
    [ "$DRY" = 1 ] && [ -n "$MULTIRES" ] && run "$VQLAB" multires "$CAPDIR" --out "$RUN/multires" --factors "$MULTIRES" "${AARGS[@]}"
    if [ "$CODES" = 1 ]; then
      if [ "$resume" = 1 ] && [ -f "$RUN/codes/codes_states.csv" ]; then
        echo "   codes déjà faits"; CODES_OK=1
      elif [ "$DRY" = 1 ]; then run "$VQLAB" codes "$CAPDIR" --out "$RUN/codes" "${AARGS[@]}" "${CARGS[@]}"; else
        run "$VQLAB" codes "$CAPDIR" --out "$RUN/codes" "${AARGS[@]}" "${CARGS[@]}" 2>&1 | tr '\r' '\n' \
          | { grep -v '^analyse (lot' || true; } > "$RUN/codes.log" \
          && CODES_OK=1 || echo "   vqlab codes en échec (voir $RUN/codes.log)" >&2
        [ "$CODES_OK" = 1 ] && [ "$TRACK" = 1 ] && mark codes
      fi
    fi
  fi
  if [ "$DRY" = 1 ]; then
    [ "$RUN_PROFILE" = ff1 ] && [ "$FF1_DECODE" = 1 ] && ff1_decode
    [ "$OFFLOAD" = 1 ] && run "$HERE/remote/vqremote.sh" offload "$RUN"
    return 0
  fi
  # Rafale FF1 : décodage hors ligne (facultatif) AVANT le contrôle (qui le relit) et AVANT le
  # déchargement (qui supprime le brut local).
  [ "$RUN_PROFILE" = ff1 ] && [ "$FF1_DECODE" = 1 ] && ff1_decode
  if [ "$CHECK_QUIET" = 1 ]; then
    py "$HERE/seance1/check_run.py" "$RUN" --quiet || POST_STATUS=$?
  else
    py "$HERE/seance1/check_run.py" "$RUN" || POST_STATUS=$?
  fi
  [ "$TRACK" = 1 ] && mark checked "$(py -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8")).get("verdict"))' "$RUN/check.json" 2>/dev/null || echo '?')"
  if [ "$DROP_RAW" = 1 ]; then
    if [ -n "$SIMULATE" ]; then
      rm -f "$CAPDIR/luma.raw" "$CAPDIR/chroma.raw"
    elif [ "$POST_STATUS" = 0 ] && [ "${CODES_OK:-0}" = 1 ] && [ -f "$RUN/analyse/report.json" ] && [ -f "$RUN/codes/codes_states.csv" ]; then
      rm -f "$CAPDIR/luma.raw" "$CAPDIR/chroma.raw"
      echo "   --drop-raw : luma.raw supprimé (analyse et codes faits ; rejeu d'autres décodeurs impossible)"
    else
      echo "   --drop-raw : luma.raw CONSERVÉ (contrôle d'étape non nul, ou analyse / codes absents ou en échec)" >&2
    fi
  fi
  # Mode B : déchargement vérifié APRÈS analyse et contrôle, l'émetteur arrêté (jamais en arrière-plan
  # de l'étape suivante). Échec : brut gardé en local, étape valide, code de sortie de vqremote (2 à 13).
  if [ "$OFFLOAD" = 1 ]; then
    if [ "$POST_STATUS" = 0 ]; then
      ostatus=0
      printf '+ %q offload %q\n' "$HERE/remote/vqremote.sh" "$RUN" >> "$CMDLOG"
      "$HERE/remote/vqremote.sh" offload "$RUN" || ostatus=$?
      if [ "$ostatus" != 0 ]; then
        echo "   --offload : déchargement NON fait (code $ostatus) ; brut CONSERVÉ en local, étape valide." >&2
        echo "   Reprise : $HERE/remote/vqremote.sh offload $RUN" >&2
        POST_STATUS=$ostatus
      elif [ "$TRACK" = 1 ]; then
        mark offloaded
      fi
    else
      echo "   --offload : étape non valide (code $POST_STATUS) : brut ni déchargé ni supprimé (étape à refaire)" >&2
    fi
  fi
  return 0
}

# Rafale FF1 : `vorqalux-lab fast-decode` sur le jeu rapatrié (≈ 10 min par rafale de 932 images sur ce
# PC : jamais pendant la présence de l'utilisateur), SHA-256 attendu = celui consigné à l'émission
# (run.json → ff1.sha256). Code de retour, statut et résumé consignés dans <étape>/decode.json ;
# jamais refait si decode.json existe. Le décodage est un RÉSULTAT : il ne change pas le code de
# sortie de l'étape (décodage impossible : message, rien de consigné, à refaire). Variables : RUN,
# SET, RUN_FF1_SHA, RUN_FF1_EXP, RUN_FF1_SIZE, FF1_DECARGS, VQ_RX, DRY, FORCE_DISK, TRACK.
ff1_decode() {
  local cap=$RUN/capture/$SET rc=0 t0 t1 ver need free_kib line
  local args=(fast-decode --capture "$cap" --out "$RUN/decode" --expect-sha256 "$RUN_FF1_SHA")
  [ "$RUN_FF1_EXP" = 1 ] && args+=(--experimental-codes)
  args+=("${FF1_DECARGS[@]}")
  if [ "$DRY" = 1 ]; then run "$VQ_RX" "${args[@]}"; return 0; fi
  if [ -f "$RUN/decode.json" ]; then
    echo "   fast-decode déjà fait (decode.json : $(sed -n 's/.*"status": *"\([^"]*\)".*/\1/p' "$RUN/decode.json" | head -1)) ;" \
         "pour le refaire : supprimer $RUN/decode.json et $RUN/decode"
    return 0
  fi
  if [ ! -f "$cap/luma.raw" ]; then
    echo "   --ff1-decode : brut absent en local (déchargé ?) : décodage NON lancé ; le faire sur la machine qui garde" \
         "le brut : vorqalux-lab fast-decode --capture <jeu> --out <dossier> --expect-sha256 $RUN_FF1_SHA" >&2
    return 0
  fi
  if ! [[ "$RUN_FF1_SHA" =~ ^[0-9a-f]{64}$ ]]; then
    echo "   --ff1-decode : SHA-256 du fichier émis absent de run.json : décodage NON lancé" >&2
    return 0
  fi
  if ! [ -x "$VQ_RX" ] && ! command -v "$VQ_RX" > /dev/null 2>&1; then
    echo "   --ff1-decode : vorqalux-lab introuvable ($VQ_RX ; construire : cargo build --release --offline -p vorqalux-lab," \
         "ou VQ_RX=…) : décodage NON lancé" >&2
    return 0
  fi
  # Place : fichier reconstruit et magasin ≈ 2 fois le fichier, plus les CSV (lot L6) ; 1 Gio de marge.
  need=$(( 2 * ${RUN_FF1_SIZE:-0} + 1073741824 ))
  free_kib=$(df -Pk "$RUN" | awk 'NR == 2 { print $4 }')
  if [ "$FORCE_DISK" = 0 ] && [ $((free_kib * 1024)) -lt "$need" ]; then
    echo "   --ff1-decode : espace libre $(gib $((free_kib * 1024))) Gio < $(gib "$need") Gio (2 × fichier + 1 Gio) :" \
         "décodage NON lancé (--force-disk pour passer outre)" >&2
    return 0
  fi
  if [ -e "$RUN/decode" ]; then   # décodage interrompu (decode.json absent) : gardé à côté, jamais réutilisé
    mv "$RUN/decode" "$RUN/decode.interrompu-$(date +%Y%m%d-%H%M%S)"
  fi
  echo "   décodage FF1 : vorqalux-lab fast-decode (≈ 10 min par rafale de 932 images sur ce PC, MESURE du lot L6 ;" \
       "hors présence de l'utilisateur)…"
  t0=$(date +%s)
  run "$VQ_RX" "${args[@]}" > "$RUN/decode.log" 2>&1 || rc=$?
  t1=$(date +%s)
  ver=$("$VQ_RX" --version 2> /dev/null | tr -d '\r' | head -1 || true)
  line=$(py - "$RUN/decode.json" "$rc" "$((t1 - t0))" "$VQ_RX" "$ver" "$RUN/decode" "${args[@]}" <<'EOF'
import json, os, sys, time
out, rc, secs, binary, ver, ddir = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], sys.argv[5], sys.argv[6]
argv = sys.argv[7:]
names = {0: "PASS", 2: "INCOMPLETE", 3: "FAIL", 4: "REFUSED", 5: "NOTHING_RECEIVED"}
d = {"format": "vqlab-ff1-decode-1", "nature": "décodage hors ligne de la capture (vorqalux-lab fast-decode)",
     "date": time.strftime("%Y-%m-%dT%H:%M:%S"), "rc": rc, "status": names.get(rc, "ERREUR"), "reason": None,
     "seconds": secs, "binary": binary, "version": ver or None, "command": argv,
     "summary_txt": None, "summary_json": None}
rep = os.path.join(ddir, "rapport")
for k in ("summary_txt", "summary_json"):
    p = os.path.join(rep, k.replace("_", "."))
    if os.path.exists(p):
        d[k] = p.replace("\\", "/")
if d["summary_json"]:
    try:
        s = json.load(open(d["summary_json"], encoding="utf-8"))
        d["status"] = s.get("status") or d["status"]
        for k in ("reason", "useful_kio_s", "file_size", "chunk_count", "chunks_verified", "states_missing",
                  "block_loss", "frames", "frames_locked", "states_decoded", "sha256_out", "sha256_expected",
                  "expected_match", "sha_match", "states_per_s"):
            d[k] = s.get(k)
    except (OSError, ValueError) as e:
        d["reason"] = f"summary.json illisible : {e}"
elif rc not in names:
    d["reason"] = "erreur de vorqalux (voir decode.log)"
with open(out, "w", encoding="utf-8", newline="\n") as fh:
    json.dump(d, fh, ensure_ascii=False, indent=1)
    fh.write("\n")
print(f"fast-decode : code {rc} ({d['status']}) en {secs} s ; débit utile {d.get('useful_kio_s')} Kio/s ; "
      f"résumé {d['summary_txt'] or 'absent (voir decode.log)'}")
EOF
) || line="fast-decode : code $rc ; decode.json NON écrit (erreur de consignation)"
  echo "   $line"
  [ -f "$RUN/decode/rapport/summary.txt" ] && echo "   $(head -1 "$RUN/decode/rapport/summary.txt" | tr -d '\r')"
  [ "$TRACK" = 1 ] && [ -f "$RUN/decode.json" ] && mark decoded "code $rc"
  return 0
}

# ================================================================== rapatriement différé : une étape
pulled_ok() {  # pull.json du jeu local : tailles ET SHA-256 vérifiés
  [ -f "$1/pull.json" ] && grep -q '"verified_sizes":true' "$1/pull.json" && grep -q '"verified_sha256":true' "$1/pull.json"
}
offloaded_size() {  # taille attestée par offload.json (copie vérifiée) pour un fichier de l'étape
  py -c 'import json,sys
try:
    d = json.load(open(sys.argv[1], encoding="utf-8"))
    assert d.get("verified") is True
    print(next(f["size"] for f in d["files"] if f.get("path") == sys.argv[2] and f.get("remote_verified")))
except Exception:
    pass' "$RUN/offload.json" "$1" 2> /dev/null || true
}
# Contrôle juste avant la suppression : chaque fichier du jeu sur le téléphone existe en local avec
# la même taille (ou dans une copie déchargée vérifiée).
same_sizes() {
  local name size l bad=0
  while read -r name size; do
    [ -n "$name" ] || continue
    if [ -f "$CAPDIR/$name" ]; then l=$(stat -c %s "$CAPDIR/$name"); else l=$(offloaded_size "capture/$SET/$name"); fi
    [ "$l" = "$size" ] || { echo "   TAILLE différente : $name téléphone $size ≠ local ${l:-absent}" >&2; bad=1; }
  done <<<"$1"
  return $bad
}

# Capture « à vérifier » (commande CAPTURE envoyée, fin de rafale non constatée : adb hors ligne,
# téléphone verrouillé, délai dépassé, lab-run.sh interrompu…) : le téléphone dit ce qu'il en est,
# d'après SES fichiers (status.json ne garde que la dernière rafale). FIN_RC : 0 jeu complet
# (marqué capturé) ou étape close (aucun jeu : FIN_RC 1, étape à refaire) ; 20 téléphone pas prêt ou
# rafale encore en cours ; 26 jeu partiel ou en échec, sans --accept-partial (décision).
verify_unsure_capture() {
  local b listing lst verdict
  echo "   capture À VÉRIFIER (fin de la rafale non constatée par lab-run.sh) : lecture du téléphone…"
  if ! phone_ready; then
    echo "lab-run : $PHONE_MSG" >&2
    echo "   rien n'est marqué ; reprise : $0 --finish $RUN" >&2
    FIN_RC=20; return 0
  fi
  if ! phone_cmd STATUS "st$(date +%H%M%S)$RANDOM"; then
    echo "lab-run : l'application ne répond pas ($PHONE_LINE) : DEMANDER de déverrouiller le téléphone et d'ouvrir « VORQALUX Lab Capture » ; reprise : $0 --finish $RUN" >&2
    FIN_RC=20; return 0
  fi
  if b=$(phone_burst_set) && [ "$b" = "$SET" ]; then
    echo "lab-run : la rafale $SET est ENCORE EN COURS sur le téléphone : relancer --finish après sa fin" \
         "(l'abandonner : $0 --discard $RUN, qui l'arrête puis la supprime)" >&2
    FIN_RC=20; return 0
  fi
  if ! listing=$(phone_set_sizes "$SET") || ! lst=$(phone_list_sets); then
    echo "lab-run : liste des jeux du téléphone illisible (adb sans réponse complète) : reprise : $0 --finish $RUN" >&2
    FIN_RC=20; return 0
  fi
  if ! grep -qxF -- "$SET" <<<"$lst"; then
    echo "lab-run : AUCUN jeu $SET sur le téléphone : rien n'a été enregistré (commande CAPTURE non exécutée," \
         "ou jeu supprimé à la main) ; étape CLOSE, à refaire avec --suffix si besoin" >&2
    mark capture_absent "jeu absent du téléphone (constaté par --finish)"
    rm -f "$RUN/PULL_PENDING"
    FIN_RC=1; return 0
  fi
  if [ -z "$listing" ]; then
    verdict="partiel jeu vide"
  elif ! verdict=$(phone_set_verdict "$SET" "$listing"); then
    echo "lab-run : bilan du jeu $SET illisible sur le téléphone (stats.json) : reprise : $0 --finish $RUN" >&2
    FIN_RC=20; return 0
  fi
  if [[ "$verdict" == complet* ]]; then
    local reason=${verdict#complet}; reason=${reason# }
    echo "   jeu $SET COMPLET sur le téléphone (meta.json, stats.json ; fin : ${reason:-non dite}) : rapatrié comme une capture constatée"
    case "$reason" in
      ""|"nombre d'images atteint"|"durée atteinte") ;;
      *) echo "   ATTENTION : rafale ÉCOURTÉE ($reason) : moins d'images que prévu (check_run.py le dira)" >&2 ;;
    esac
    mark captured "constaté par --finish : jeu complet sur le téléphone (fin : ${reason:-non dite})"
    FIN_RC=0; return 0
  fi
  if [ "$ACCEPT_PARTIAL" = 1 ]; then
    echo "   jeu $SET PARTIEL (${verdict#partiel }) : rapatrié sur décision de l'opérateur (--accept-partial) ; check_run.py dira ÉCHEC"
    mark partial_accepted "${verdict#partiel }"
    mark captured "jeu partiel accepté (--accept-partial)"
    FIN_RC=0; return 0
  fi
  echo "lab-run : rafale $SET PARTIELLE ou en ÉCHEC sur le téléphone (${verdict#partiel }) : DÉCISION de l'opérateur :" \
       "$0 --discard $RUN (supprime le jeu du téléphone, étape close ; refaire l'étape avec --suffix)," \
       "ou $0 --finish $RUN --accept-partial (rapatrié quand même, check_run.py dira ÉCHEC)" >&2
  FIN_RC=26
}

# Contrôle de l'émetteur fait APRÈS COUP (lab-run.sh interrompu avant tx_check.json) : horodatages
# capteur du jeu rapatrié, journal lab-tx, ancres d'horloge prises maintenant (/proc/uptime du
# téléphone et QPC du PC sont continus depuis leur démarrage : invalides après un redémarrage).
late_txcheck() {
  local rc=0 verdict
  [ -f "$RUN/tx_log.jsonl" ] && [ ! -f "$RUN/tx_check.json" ] && [ -f "$CAPDIR/frames.jsonl" ] || return 0
  [ -f "$RUN/clock.json" ] || { phone_reachable && clock_sample "$RUN/clock.json"; } || return 0
  echo "   contrôle de l'émetteur (après coup) :"
  py "$ST" txcheck --txlog "$RUN/tx_log.jsonl" --frames "$CAPDIR/frames.jsonl" --clock "$RUN/clock.json" \
    --out "$RUN/tx_check.json" | sed 's/^/   /' || rc=$?
  verdict=$(sed -n 's/.*"verdict": *"\([^"]*\)".*/\1/p' "$RUN/tx_check.json" 2> /dev/null | head -1)
  if [ "$rc" = 1 ]; then mark tx_not_covered "$verdict (après coup)"; LATE_TXBAD=1; fi
  return 0
}

# Prise FF1-H dont la portion du journal n'était pas encore sur disque à la fin de la capture (tampon de
# 64 Kio de vorqalux-tx) : extraite de nouveau et contrôlée ; NON COUVERT → étape en ÉCHEC (code 23).
# Prise FF1-H « À VÉRIFIER » (sortie APRÈS l'envoi de CAPTURE : adb hors ligne, délai…), donc sans
# contrôle « après » (relecture du lot G0) : la continuité de l'émission est jugée A POSTERIORI
# (seanceG/emission.py apres --differe : ligne start intacte et même processus encore vivant, ou état du
# journal présenté après la fin de la prise ; horloges relevées maintenant si clock.json manque) ; non
# établie → emission_prise.json « NON ÉTABLIE », étape en ÉCHEC (code 23) ; jamais « couverte » à tort.
ff1h_recheck() {
  local rc=0 verdict out frames
  case "$(basename "$RUN")" in *-cadrage-*) return 0 ;; esac
  frames=$RUN/phone_frames.jsonl
  [ -s "$frames" ] || frames=$RUN/capture/$SET/frames.jsonl
  if [ ! -f "$RUN/emission_prise.json" ] && [ -f "$RUN/emission_avant.json" ] && has_stage captured; then
    echo "   prise FF1-H « à vérifier » : continuité de l'émission jugée a posteriori (processus, journal) :"
    [ -f "$RUN/clock.json" ] || clock_sample "$RUN/clock.json" || true
    out=$(py "$EMI" apres --session "$SESSION" --run "$RUN" --differe 2>&1) || rc=$?
    printf '%s\n' "$out" | sed 's/^/   /'
    if [ "$rc" = 23 ]; then
      mark emission_rompue "continuité de l'émission non établie a posteriori (emission_prise.json)"
      LATE_TXBAD=1
    fi
    if [ -f "$RUN/tx_log.jsonl" ] && [ -f "$RUN/clock.json" ]; then
      py "$ST" txcheck --txlog "$RUN/tx_log.jsonl" --frames "$frames" --clock "$RUN/clock.json" \
        --out "$RUN/tx_check.json" | sed 's/^/   /' || true
      verdict=$(sed -n 's/.*"verdict": *"\([^"]*\)".*/\1/p' "$RUN/tx_check.json" 2> /dev/null | head -1)
      if [ "$verdict" = "NON COUVERT" ]; then mark tx_not_covered "$verdict (journal relu)"; LATE_TXBAD=1; fi
    fi
    return 0
  fi
  [ -f "$RUN/emission_prise.json" ] && grep -q '"complet": false' "$RUN/emission_prise.json" || return 0
  [ -f "$RUN/clock.json" ] || return 0
  echo "   prise FF1-H : portion du journal de l'émission relue (journal en retard à la capture) :"
  py "$EMI" couverture --session "$SESSION" --run "$RUN" --wait-max 0 | sed 's/^/   /' || true
  py "$ST" txcheck --txlog "$RUN/tx_log.jsonl" --frames "$frames" --clock "$RUN/clock.json" \
    --out "$RUN/tx_check.json" | sed 's/^/   /' || rc=$?
  verdict=$(sed -n 's/.*"verdict": *"\([^"]*\)".*/\1/p' "$RUN/tx_check.json" 2> /dev/null | head -1)
  if [ "$verdict" = "NON COUVERT" ]; then mark tx_not_covered "$verdict (journal relu)"; LATE_TXBAD=1; fi
  return 0
}

# finish_step <dossier d'étape> : rapatrie (vérifié), supprime du téléphone (contrôlé), analyse,
# contrôle, codes, déchargement. Idempotent. Résultat dans FIN_RC (0, 1, 2 à 13, 20, 21, 22, 23, 26).
finish_step() {
  RUN=$1; FIN_RC=0; local deleted_ok=1 rc listing pj
  local ENVTXT
  ENVTXT=$(py "$ST" runenv "$RUN") || { echo "lab-run : run.json illisible dans $RUN" >&2; FIN_RC=1; return 0; }
  eval "$ENVTXT"
  CMDLOG=$RUN/commands.log; TRACK=1
  [ -n "$SERIAL_OPT" ] || SERIAL=${RUN_SERIAL:-$SERIAL}
  ANALYZE=$RUN_ANALYZE; [ "$FIN_NO_ANALYZE" = 1 ] && ANALYZE=0
  if [ "$MULTIRES_SET" = 1 ]; then MULTIRES=$FIN_MULTIRES; else MULTIRES=$RUN_MULTIRES; fi
  [ "$MULTIRES" = none ] && MULTIRES=""
  TXLOG=$RUN_TXLOG
  ANARGS=("${RUN_ANARGS[@]}" "${FIN_ANARGS[@]}")
  CARGS=(--interleave aucun,etat --batch 3)
  [ ${#RUN_CARGS[@]} -gt 0 ] && CARGS=("${RUN_CARGS[@]}")
  [ ${#CODARGS[@]} -gt 0 ] && CARGS=("${CODARGS[@]}")
  CODES=$FIN_CODES; [ "$RUN_CODES" = 1 ] && CODES=1
  if [ "$RUN_PROFILE" = ff1 ]; then   # rafale FF1 : ni analyse, ni rejeux, ni codes vqlab
    [ "$CODES" = 1 ] && echo "   --codes : sans objet pour une rafale FF1 (vqlab ne lit pas la trame du produit ; --ff1-decode)"
    ANALYZE=0 MULTIRES="" CODES=0
  fi
  SIMULATE=""; [ "$RUN_MODE" = simulate ] && SIMULATE=${RUN_CHANNEL:-typical}
  local keep=$KEEP
  grep -q '"keep_on_phone": true' "$RUN/run.json" && keep=1
  CAPDIR=$RUN/capture/$SET
  echo "== --finish $(basename "$RUN") : jeu $SET"
  if is_closed; then
    echo "   étape CLOSE ($(has_stage discarded && echo "abandonnée par --discard" || echo "aucun jeu enregistré")) : rien à faire"
    rm -f "$RUN/PULL_PENDING"
    return 0
  fi
  # Capture dont la fin n'a pas été constatée par lab-run.sh : le téléphone dit ce qu'il en est.
  if [ -z "$SIMULATE" ] && has_stage capture_sent && ! has_stage captured; then
    verify_unsure_capture
    [ "$FIN_RC" = 0 ] || return 0
    if is_closed; then return 0; fi
  fi
  if [ -n "$SIMULATE" ]; then
    echo "   simulation : rien sur le téléphone"
  elif [ -f "$CAPDIR/pull.json" ] && pulled_ok "$CAPDIR"; then
    echo "   déjà rapatrié et vérifié (tailles, SHA-256 : pull.json)"
    rm -f "$RUN/PULL_PENDING"; has_stage pulled || mark pulled "déjà vérifié"
  elif [ -f "$RUN/offload.json" ] && grep -q '"verified": *true' "$RUN/offload.json"; then
    echo "   brut déjà déchargé et vérifié (offload.json) : pas de rapatriement"
    rm -f "$RUN/PULL_PENDING"
  else
    if [ -e "$CAPDIR" ]; then
      local aside=$RUN/capture/$SET.non-verifie-$(date +%Y%m%d-%H%M%S)
      mv "$CAPDIR" "$aside"
      echo "   jeu local NON vérifié mis de côté (jamais supprimé par l'outil) : $aside" >&2
    fi
    if ! phone_reachable; then
      echo "lab-run : $PHONE_MSG" >&2
      echo "   rien n'est marqué fait ; reprise : $0 --finish $RUN" >&2
      FIN_RC=20; return 0
    fi
    rm -rf "$RUN/capture/.incoming"   # rapatriement interrompu : fichier partiel NON vérifié, jamais utilisé
    mkdir -p "$RUN/capture"
    # Place sur le PC : le jeu (tailles lues sur le téléphone) + 2 Gio de marge.
    local setb free_kib
    setb=$(phone_set_sizes "$SET" | awk '{ s += $2 } END { printf "%.0f", s + 0 }') || setb=0
    free_kib=$(df -Pk "$RUN" | awk 'NR == 2 { print $4 }')
    if [ "$FORCE_DISK" = 0 ] && [ $((free_kib * 1024)) -lt $((setb + 2147483648)) ]; then
      echo "lab-run : espace libre sur le PC $(gib $((free_kib * 1024))) Gio < jeu $(gib "$setb") Gio + 2 Gio de marge :" \
           "libérer (mode B : vqremote.sh offload de la séance) ou --force-disk ; jeu laissé sur le téléphone" >&2
      FIN_RC=1; return 0
    fi
    echo "   rapatriement de $SET (méthode $PULL_METHOD, vérification des tailles et SHA-256)…"
    rc=0
    local partial_opt=()
    has_stage partial_accepted && partial_opt=(--partial)
    run "$LAB/tools/pull-capture.sh" "$SERIAL" "$SET" "$RUN/capture/.incoming" --sha256 --method "$PULL_METHOD" "${partial_opt[@]}" || rc=$?
    pj=$RUN/capture/.incoming/$SET
    # Code 3 de pull-capture.sh : transfert vérifié, mais rafale signalée par l'application (stats.json,
    # meta.partial.json) : le jeu est rapatrié, check_run.py dira ÉCHEC.
    if { [ "$rc" = 0 ] || [ "$rc" = 3 ]; } && pulled_ok "$pj"; then
      mv "$pj" "$CAPDIR"
      rmdir "$RUN/capture/.incoming" 2> /dev/null || true
      rm -f "$RUN/PULL_PENDING"
      mark pulled "$(cat "$CAPDIR/pull.json")"
    else
      mark pull_failed "code $rc"
      if [ "$(phone_state)" != device ]; then
        echo "lab-run : téléphone débranché ou hors ligne PENDANT le rapatriement de $SET : fichier partiel" \
             "($RUN/capture/.incoming, non vérifié, ne sera pas utilisé). DEMANDER de rebrancher le téléphone ;" \
             "puis relancer : $0 --finish $RUN (le rapatriement reprend au début ; le jeu reste sur le téléphone)" >&2
        FIN_RC=20
      else
        echo "lab-run : rapatriement de $SET NON vérifié (code $rc : tailles ou SHA-256, voir ci-dessus) ;" \
             "jeu laissé sur le téléphone ; relancer : $0 --finish $RUN" >&2
        FIN_RC=21
      fi
      return 0
    fi
  fi
  # Suppression sur le téléphone : seulement un jeu vérifié en local, contrôlée.
  if [ -n "$SIMULATE" ]; then :
  elif [ "$keep" = 1 ]; then
    echo "   jeu gardé sur le téléphone (--keep-on-phone)"
  elif has_stage phone_deleted; then
    echo "   jeu déjà supprimé du téléphone (vérifié)"
  else
    if ! pulled_ok "$CAPDIR" && ! { [ -f "$RUN/offload.json" ] && grep -q '"verified": *true' "$RUN/offload.json"; }; then
      echo "lab-run : jeu local non vérifié : suppression sur le téléphone REFUSÉE" >&2
      deleted_ok=0
    elif ! phone_reachable; then
      echo "lab-run : $PHONE_MSG (suppression de $SET à reprendre)" >&2
      mark phone_delete_pending "téléphone injoignable"; deleted_ok=0
    else
      local lst=""
      if ! listing=$(phone_set_sizes "$SET"); then
        echo "lab-run : contenu du jeu $SET illisible sur le téléphone (adb sans réponse complète) : suppression à reprendre (--finish)" >&2
        mark phone_delete_pending "liste illisible"; deleted_ok=0
      elif [ -z "$listing" ] && lst=$(phone_list_sets) && ! grep -qxF -- "$SET" <<<"$lst"; then
        echo "   jeu absent du téléphone (déjà supprimé ; liste des jeux relue)"
        mark phone_deleted "absent de la liste"
      elif [ -z "$listing" ]; then
        echo "lab-run : jeu $SET vide ou liste des jeux illisible : NON supprimé, à reprendre (--finish)" >&2
        mark phone_delete_pending "jeu vide ou liste illisible"; deleted_ok=0
      elif ! same_sizes "$listing"; then
        echo "lab-run : le jeu du téléphone ne correspond pas au jeu local vérifié : NON supprimé" >&2
        mark phone_delete_pending "tailles différentes"; deleted_ok=0
      else
        rc=0; phone_delete "$SET" || rc=$?
        if [ "$rc" = 0 ]; then
          echo "   jeu $SET supprimé du téléphone, vérifié ($PHONE_LINE)"
          mark phone_deleted "$PHONE_LINE"
        else
          echo "lab-run : ${PHONE_MSG:-suppression de $SET non faite}" >&2
          mark phone_delete_pending "${PHONE_LINE:-}"; deleted_ok=0
        fi
      fi
    fi
  fi
  LATE_TXBAD=0
  [ -n "$SIMULATE" ] || late_txcheck
  [ -n "$SIMULATE" ] || [ "${RUN_FF1H:-0}" != 1 ] || ff1h_recheck
  post_capture 1
  FIN_RC=$POST_STATUS
  if [ "$deleted_ok" = 0 ] && [ "$FIN_RC" = 0 ]; then FIN_RC=22; fi
  if [ "$LATE_TXBAD" = 1 ] && [ "$FIN_RC" = 0 ]; then FIN_RC=23; fi
  return 0
}

# ------------------------------------------------------------------ préalables (avant de créer l'étape)
# Place sur le téléphone : la série (--reserve-for) ou cette étape ; plafond de l'application relevé
# (CONFIG cap_mib) et relu dans status.json ; espace libre réel du téléphone vérifié.
RESERVE_JSON=""
phone_reserve() {
  local need=$BYTES series="" remaining="" s out target cap_mib res=2147483648 margin=$((64 << 20))
  phone_disk || die_code 20 "lecture de l'état disque du téléphone impossible : $PHONE_LINE"
  # Étape de capture : rafales non rapatriées vérifiées AVANT tout changement de plafond.
  if [ -n "$STEP" ]; then unpulled_guard; fi
  if [ -n "$RESERVE_FOR" ]; then
    # Étapes de la série pas encore filmées dans cette séance (l'étape courante comprise).
    for s in ${RESERVE_FOR//,/ }; do
      if [ "$s" = "$STEP" ] || [ ! -f "$SESSION/$s/run.json" ]; then remaining+="$s,"; fi
    done
    [ -z "$STEP" ] || [[ ",$RESERVE_FOR," == *",$STEP,"* ]] || echo "   (attention : $STEP n'est pas dans --reserve-for $RESERVE_FOR)" >&2
    remaining=${remaining%,}
    if [ -n "$remaining" ]; then
      out=$(py "$ST" plan-bytes "$PLAN" "$remaining") || die_code 24 "--reserve-for : étapes absentes du plan ($remaining)"
      need=$(head -1 <<<"$out"); series=$remaining
      [ -z "$STEP" ] || [[ ",$remaining," == *",$STEP,"* ]] || need=$((need + BYTES))
    fi
  elif [ "$DEFER" = 1 ] && [ ! -f "$SESSION/phone_reserve.jsonl" ]; then
    echo "   (première étape différée sans --reserve-for : place vérifiée pour cette étape seulement)" >&2
  fi
  echo "   téléphone : plafond $(gib "$DISK_CAP") Gio, occupé $(gib "$DISK_USED") Gio, libre $(gib "$DISK_FREE") Gio ;" \
       "${series:+série $series : }$(gib "$need") Gio prévus"
  if [ $((DISK_FREE - need)) -lt "$res" ]; then
    die_code 24 "place insuffisante SUR LE TÉLÉPHONE : $(gib "$DISK_FREE") Gio libres pour $(gib "$need") Gio prévus${series:+ (série $series)} + 2 Gio de réserve exigés par l'application. Libérer d'abord : $0 --finish $SESSION (rapatrie puis supprime les jeux en attente), ou réduire la série"
  fi
  if [ -n "$PHONE_CAP_GIB" ]; then
    target=$(awk -v g="$PHONE_CAP_GIB" 'BEGIN { printf "%.0f", g * 2^30 }')
    [ "$target" -ge $((DISK_USED + need)) ] || die_code 24 "--phone-cap-gib $PHONE_CAP_GIB : plafond < occupé $(gib "$DISK_USED") Gio + prévu $(gib "$need") Gio"
  else
    target=$((DISK_USED + need + margin))
    [ "$target" -le "$DISK_CAP" ] && target=$DISK_CAP   # jamais abaissé
  fi
  cap_mib=$(( (target + 1048575) / 1048576 ))
  if [ $((cap_mib * 1048576)) != "$DISK_CAP" ]; then
    phone_cmd CONFIG "c$(date +%H%M%S)$RANDOM" --es cap_mib "$cap_mib" \
      || die_code 24 "CONFIG cap_mib=$cap_mib refusé ou non pris en compte : $PHONE_LINE"
    phone_disk || die_code 20 "relecture de status.json impossible : $PHONE_LINE"
    [ "$DISK_CAP" = $((cap_mib * 1048576)) ] \
      || die_code 24 "plafond NON appliqué : status.json donne $(gib "$DISK_CAP") Gio au lieu de $(gib $((cap_mib * 1048576))) Gio"
    echo "   plafond de l'application porté à $(gib "$DISK_CAP") Gio ($cap_mib Mio), vérifié dans status.json ($PHONE_LINE)"
  fi
  RESERVE_JSON=$(printf '{"date":"%s","step":"%s","series":"%s","need_bytes":%s,"cap_bytes":%s,"used_bytes":%s,"free_bytes":%s}' \
    "$(date +%Y-%m-%dT%H:%M:%S)" "$STEP" "$series" "$need" "$DISK_CAP" "$DISK_USED" "$DISK_FREE")
  printf '%s\n' "$RESERVE_JSON" >> "$SESSION/phone_reserve.jsonl"
}

# Garde-fou « rafales non rapatriées » (appelé par phone_reserve juste après la relecture de
# status.json, avant tout CONFIG) : les jeux encore sur le téléphone (disk.used_bytes) plus cette
# rafale ne dépassent pas --max-unpulled-gib. Constats
# du 2026-12-03 : appels d'écriture tombés de ≈ 1 370 à 401 Mio/s après 10,7 Go écrits en 3 min 35 s
# (midi, 138 images perdues) ; rafale A-r1-main2 lancée avec 15,2 Go non rapatriés : 337 images
# perdues (séance A). Défaut 8 Gio (8,6 Go) : sous le plus bas de ces seuils avec ≈ 20 % de marge,
# et assez pour R0 + R1 (0,62 + 7,20 Gio) d'affilée ; R2 après R1 exige un --finish entre les deux,
# une reprise de R0 (--suffix bis) un --finish de R0 avant R1 (0,62 + 0,25 + 7,20 > 8).
# --cadrage : sa capture (≤ 0,37 Gio, rapatriée et supprimée aussitôt) n'est pas comptée ; seul le
# volume déjà présent l'arrête (le cadrage 4:3 du tour 4 de la séance A passe après R0 + R1).
unpulled_guard() {
  local lim tot add=$BYTES
  [ "$CADRAGE" = 1 ] && add=0
  lim=$(awk -v g="$MAX_UNPULLED_GIB" 'BEGIN { printf "%.0f", g * 2^30 }')
  tot=$((DISK_USED + add))
  UNPULLED_BEFORE=$DISK_USED
  [ "$tot" -gt "$lim" ] || return 0
  if [ "$ALLOW_UNPULLED" = 1 ]; then
    UNPULLED_OVERRIDE=1
    echo "   ATTENTION (--allow-unpulled, décision consignée dans run.json) : $(gib "$DISK_USED") Gio non rapatriés" \
         "sur le téléphone + $(gib "$add") Gio prévus > seuil $MAX_UNPULLED_GIB Gio : risque d'écriture ralentie et" \
         "d'images perdues (2026-12-03 : 337 perdues)" >&2
    return 0
  fi
  die_code 27 "RAFALES NON RAPATRIÉES : $(gib "$DISK_USED") Gio encore sur le téléphone + $(gib "$add") Gio prévus pour $STEP$([ "$CADRAGE" = 1 ] && echo " (cadrage : capture non comptée)") = $(gib "$tot") Gio > seuil $MAX_UNPULLED_GIB Gio (--max-unpulled-gib). Le 2026-12-03, l'écriture du téléphone s'est effondrée après ≈ 10,7 Go écrits d'affilée et une rafale lancée avec ≈ 15 Go non rapatriés a perdu 337 images. Rien n'a été filmé. RAPATRIER D'ABORD (sans l'utilisateur s'il le faut) : $0 --finish $SESSION (rapatrie, vérifie, puis supprime les jeux du téléphone ; jeux d'une autre séance : $HERE/pull-capture.sh $SERIAL --list) ; ou relancer avec --allow-unpulled (décision explicite, consignée)"
}

if [ -z "$STEP" ] && [ -z "$FINISH" ] && [ -z "$DISCARD" ] && { [ -n "$RESERVE_FOR" ] || [ -n "$PHONE_CAP_GIB" ]; }; then
  # Préalable autonome (sans --step, sans l'utilisateur) : place de la série et plafond de l'application.
  BYTES=0 STEP="" DEFER=1
  command -v adb > /dev/null || die "adb introuvable"
  mkdir -p "$SESSION"
  phone_ready || die_code 20 "$PHONE_MSG"
  phone_reserve
  echo "== téléphone prêt pour ${RESERVE_FOR:-un plafond de $PHONE_CAP_GIB Gio} (plafond et place vérifiés dans status.json)"
  exit 0
fi

needs_work() {  # étape suivie (finish.json) où il reste quelque chose à faire ; jamais une étape close
  RUN=$1
  is_closed && return 1
  [ -n "$(py "$ST" pending "$1")" ] && return 0
  if grep -q '"profile": *"ff1h\{0,1\}"' "$1/run.json"; then
    # Rafale FF1 : --ff1-decode ajoute du travail tant que decode.json manque et que le brut est local.
    [ "$FF1_DECODE" = 1 ] && [ ! -f "$1/decode.json" ] && compgen -G "$1/capture/*/luma.raw" > /dev/null && return 0
  else
    [ "$FIN_CODES" = 1 ] && [ ! -f "$1/codes/codes_states.csv" ] && return 0
  fi
  [ "$OFFLOAD" = 1 ] && ! { [ -f "$1/offload.json" ] && grep -q '"verified": *true' "$1/offload.json"; } && return 0
  return 1
}

if [ -n "$FINISH" ] || [ -n "$DISCARD" ]; then
  FIN_CODES=$CODES FIN_NO_ANALYZE=$((1 - ANALYZE)) FIN_MULTIRES=$MULTIRES FIN_ANARGS=("${ANARGS[@]}")
  ANALYZE=1
  T=${FINISH:-$DISCARD}
  if [ ! -d "$T" ] && [ -d "$SESSION/$T" ]; then T=$SESSION/$T; fi
  [ -d "$T" ] || die "dossier introuvable : $T (étape ou séance)"
  T=$(cygpath -m "$T" 2>/dev/null || echo "$T"); T=${T%/}
  if [ -n "$DISCARD" ]; then
    RUN=$T
    [ -f "$RUN/run.json" ] || die "--discard : $RUN n'est pas un dossier d'étape (run.json absent : aucune commande CAPTURE n'en est partie ; jeux du téléphone : $HERE/pull-capture.sh $SERIAL --list)"
    eval "$(py "$ST" runenv "$RUN")"
    [ -n "$SERIAL_OPT" ] || SERIAL=${RUN_SERIAL:-$SERIAL}
    CMDLOG=$RUN/commands.log
    if is_closed; then echo "== $(basename "$RUN") : étape déjà close (finish.json) ; rien à faire"; rm -f "$RUN/PULL_PENDING"; exit 0; fi
    pulled_ok "$RUN/capture/$SET" 2>/dev/null && die "--discard : $SET est rapatrié et vérifié ; utiliser --finish"
    phone_ready || die_code 20 "$PHONE_MSG"
    # Rafale encore en cours (capture « à vérifier ») : arrêtée d'abord, l'application refusant de
    # supprimer un jeu en cours d'enregistrement.
    rc=0; phone_stop_if_recording "$SET" || rc=$?
    case "$rc" in
      1) die_code 22 "la rafale $SET est toujours en cours après STOP : rien n'est supprimé ; relancer --discard (ou attendre sa fin)" ;;
      2) echo "   (status.json illisible : rafale en cours non vérifiée)" >&2 ;;
    esac
    rc=0; phone_delete "$SET" || rc=$?
    [ "$rc" = 0 ] || die_code $((rc == 2 ? 20 : 22)) "${PHONE_MSG:-suppression de $SET non faite}"
    rm -f "$RUN/PULL_PENDING"
    mark discarded "jeu $SET supprimé du téléphone SANS rapatriement (décision de l'opérateur) : $PHONE_LINE"
    echo "== $(basename "$RUN") : jeu $SET supprimé du téléphone sans rapatriement ; étape ABANDONNÉE (refaire avec --suffix)"
    exit 0
  fi
  mapfile -t RUNS < <(py "$ST" pending "$T")
  if [ -f "$T/run.json" ] && [ ${#RUNS[@]} = 0 ]; then
    if [ -f "$T/finish.json" ] || [ -f "$T/PULL_PENDING" ]; then RUNS=("$T"); fi
  elif [ ! -f "$T/run.json" ]; then
    # Séance : étapes en attente, plus les étapes suivies auxquelles --codes / --offload ajoutent du travail.
    for r in "$T"/*/; do
      r=${r%/}
      [ -f "$r/finish.json" ] || continue
      printf '%s\n' "${RUNS[@]}" | grep -xF -- "$r" > /dev/null && continue   # sans -q : pas de SIGPIPE (pipefail)
      needs_work "$r" && RUNS+=("$r")
    done
    mapfile -t RUNS < <(for r in "${RUNS[@]}"; do
      printf '%s\t%s\n' "$(sed -n 's/.*"captured_unix": *\([0-9]*\).*/\1/p' "$r/run.json" | head -1)" "$r"; done \
      | sort -n | cut -f2)
  fi
  if [ ${#RUNS[@]} = 0 ]; then echo "== aucune étape à terminer dans $T"; py "$ST" status "$T" --seuil-gib "$MAX_UNPULLED_GIB" || true; exit 0; fi
  echo "== --finish : ${#RUNS[@]} étape(s), dans l'ordre de capture : $(for r in "${RUNS[@]}"; do printf '%s ' "$(basename "$r")"; done)"
  if [ "$DRY" = 1 ]; then exit 0; fi
  worst=0
  for r in "${RUNS[@]}"; do
    t0=$(date +%s)
    finish_step "$r"
    echo "   $(basename "$r") : code $FIN_RC en $(( $(date +%s) - t0 )) s"
    [ "$FIN_RC" != 0 ] && { [ "$worst" = 0 ] || [ "$FIN_RC" -gt "$worst" ]; } && worst=$FIN_RC
    if [ "$FIN_RC" = 20 ]; then
      echo "lab-run : téléphone injoignable : arrêt ; reprise : $0 --session $SESSION --finish $T" >&2
      break
    fi
  done
  echo "== état :"
  py "$ST" status "$([ -f "$T/run.json" ] && dirname "$T" || echo "$T")" --seuil-gib "$MAX_UNPULLED_GIB" || true
  exit "$worst"
fi

# ================================================================== une étape : capture
[ -n "$STEP" ] || usage
ROW=$(awk -F'\t' -v s="$STEP" '$1 == s' "$PLAN")
[ -n "$ROW" ] || die "étape « $STEP » absente de $PLAN (--list)"
IFS=$'\t' read -r _ PRIO CAMPREL SCREEN SIZE FPS FDUR EXPCOL CHROMA SECONDS TOUR FRAMES GIB REPS REPS1 DESC <<<"$ROW"
[[ "$REP" =~ ^[1-9][0-9]*$ ]] || die "--rep : entier ≥ 1 attendu (reçu « $REP »)"
case "$CAMPREL" in ff1:*) FF1_STEP=1 ;; ff1h:*) FF1_STEP=1 FF1H=1 ;; esac
if [ "$FF1_STEP" = 0 ]; then
  [ -z "$FF1_FILE" ] || die "--ff1 : étape FF1 attendue (F-r1 à F-r4, lab-run.sh --list) ; $STEP affiche une campagne lab-frame ($CAMPREL)"
  [ "$OFFLOAD" = 1 ] && [ "$NOANALYZE_CLI" = 1 ] && die "--offload exige l'analyse locale (le brut n'est déchargé qu'après analyse et contrôle)"
  # Répétition N ≥ 2 d'une étape multi-récepteurs : variante à graine distincte (amendement 5).
  case "$CAMPREL" in
    seance1/multirecepteurs_*)
      if [ "$REP" != 1 ]; then
        CAMPREL=seance1/repetitions/$(basename "$CAMPREL" .json)_r$(printf '%02d' "$REP").json
        [ -f "$CAMPDIR/$CAMPREL" ] || die "variante absente : $CAMPDIR/$CAMPREL (au-delà des ${REPS:-1} répétitions visées : relever REPETITIONS dans gen_campaigns.py, le relancer)"
      fi ;;
  esac
  CAMP=$CAMPDIR/$CAMPREL
  [ -f "$CAMP" ] || die "campagne absente : $CAMP"
elif [ "$FF1H" = 1 ]; then
  # Prise FF1-H de la séance G : filmée sur l'ÉMISSION CONTINUE en cours (seanceG/emission.py), jamais
  # relancée ici. Tout ce qui peut être refusé l'est ICI, avant tout appel adb et tout dossier d'étape.
  CAMPREL_PLAN=$CAMPREL P_PROG="" P_HOLD="" P_FILE=""
  IFS=, read -ra FF1_PARTS <<<"${CAMPREL#ff1h:}"
  for p in "${FF1_PARTS[@]}"; do
    case "$p" in
      program=*) P_PROG=${p#program=} ;; hold=*) P_HOLD=${p#hold=} ;; file=*) P_FILE=${p#file=} ;;
      *) die "plan : variante FF1-H illisible « $CAMPREL » ($STEP)" ;;
    esac
  done
  [[ "$P_PROG" =~ ^c(2|3|4|6|8|12):[0-9]x[0-9]{1,9}(\+c(2|3|4|6|8|12):[0-9]x[0-9]{1,9}){0,5}$ && "$P_HOLD" =~ ^(6|8)$ \
     && "$P_FILE" =~ ^[A-Za-z0-9._-]{1,128}$ ]] || die "plan : variante FF1-H illisible « $CAMPREL » ($STEP)"
  P_PROGRAM=${P_PROG//+/,}
  [ -z "$FF1_FILE$FF1_CODE$FF1_HOLD" ] && [ "$FF1_EXP" = 0 ] \
    || die "étape ff1h $STEP : --ff1, --ff1-code, --ff1-hold et --ff1-experimental sans objet (émission continue lancée UNE fois : seanceG/emission.py start ; conduite : emission_demarrer)"
  [ -z "$SIMULATE" ] || die "étape ff1h : --simulate sans objet (répétition sans téléphone : research/tools/ff1h_croise.sh)"
  [ "$CODES" = 0 ] && [ ${#CODARGS[@]} = 0 ] && [ ${#ANARGS[@]} = 0 ] \
    || die "étape ff1h : --codes, --codes-arg et --analyze-arg sans objet (vqlab ne lit pas la trame du produit)"
  [ -z "$FROM$TO$TXLOG" ] || die "étape ff1h : --from, --to et --txlog sans objet (journal de l'émission continue)"
  [ "$DROP_RAW" = 0 ] || die "étape ff1h : --drop-raw refusé (le brut est la seule source du décodage)"
  [ "$PLAY" = 0 ] || die "étape ff1h : --play sans objet (l'émetteur n'est jamais relancé par une prise)"
  [ -z "$MULTIRES" ] || [ "$MULTIRES" = none ] || die "étape ff1h : --multires sans objet"
  [ "$DEFER" = 1 ] && [ "$FF1_DECODE" = 1 ] && die "--ff1-decode : se donne à --finish (hors présence de l'utilisateur)"
  case "$HDR_REQ" in
    on) die "étape ff1h : --hdr on refusé (vorqalux-tx refuse un écran HDR actif)" ;;
    "") HDR_REQ=off ;;
  esac
  # Distance de la prise (R-1.2 (c)) : classe lue dans la description du plan (« double distance »),
  # valeur exigée en cm pour une prise (consignée dans run.json), supposée pour un cadrage.
  case "$DESC" in *"double distance"*) DIST_CLASSE=double ;; *) DIST_CLASSE="de près" ;; esac
  if [ "$CADRAGE" = 0 ] && [ "$DIST_SET" = 0 ]; then
    die "étape ff1h $STEP : --distance-cm <cm> requis (distance de la prise, $DIST_CLASSE, consignée dans run.json ; R-1.2 (c))"
  fi
  if [ "$CADRAGE" = 1 ]; then
    [ "$DIST_SET" = 1 ] || { [ "$DIST_CLASSE" = double ] && DIST_CM=$(awk -v d="$DIST_CM" 'BEGIN { print 2 * d }'); }
    if [ -z "$FENETRE" ]; then
      if [ "$DIST_CLASSE" = double ]; then FENETRE=0.465:0.485; else FENETRE=0.93:0.97; fi
    fi
    TARGET_SIZE=$SIZE
  fi
  # Émission continue vivante, même programme, même tenue, même fichier (refus 29 sinon).
  EMCHK=$SESSION/.emission-check-$$.json
  mkdir -p "$SESSION"
  if ! EMLINE=$(py "$EMI" check --session "$SESSION" --program "$P_PROGRAM" --hold "$P_HOLD" --file-name "$P_FILE" --out "$EMCHK"); then
    rm -f "$EMCHK"
    die_code 29 "étape ff1h $STEP : ${EMLINE#emission check : }"
  fi
  eval "$(py -c 'import json, shlex, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
f, t = d["file"], d["tx"]
for k, v in (("EM_ID", d["id"]), ("EM_PID", d["pid"]), ("EM_DISPLAY", d.get("display")), ("FF1_ABS", f["path"]),
             ("FF1_SHA", f["sha256"]), ("FF1_SIZE", f["size"]), ("EM_TXBIN", t.get("binary")),
             ("TX_BIN_SHA", t.get("sha256") or ""), ("TX_VERSION", t.get("version") or ""), ("EM_MODULE", d.get("module"))):
    print(k + "=" + shlex.quote("" if v is None else str(v)))' "$EMCHK")"
  rm -f "$EMCHK"
  FF1_NAME=$(basename "$FF1_ABS") FF1_NAME_OK=1 FF1_HOLD_EFF=$P_HOLD FF1_EXP_EFF=0 FF1_OVERRIDE=0
  [ -n "$DISPLAY_IDX" ] || DISPLAY_IDX=$EM_DISPLAY
  CAMP="" CAMPREL="" ANALYZE=0 MULTIRES="none" PLAY=0 TXNAME=vorqalux-tx TXBIN=$VQ_TX
  RUN_PROFILE=ff1 RUN_FF1H=1 RUN_FF1_FILE=$FF1_ABS RUN_FF1_SHA=$FF1_SHA RUN_FF1_EXP=0 RUN_FF1_SIZE=$FF1_SIZE
else
  # Rafale FF1 (séance B) : émetteur du PRODUIT, aucune campagne ni analyse lab-frame. Tout ce qui
  # peut être refusé l'est ICI, avant tout appel adb, tout émetteur et tout dossier d'étape.
  CAMPREL_PLAN=$CAMPREL FF1_SPEC=${CAMPREL#ff1:} P_CODE="" P_HOLD="" P_EXP=0 P_FILE=""
  IFS=, read -ra FF1_PARTS <<<"$FF1_SPEC"
  for p in "${FF1_PARTS[@]}"; do
    case "$p" in
      code=*) P_CODE=${p#code=} ;; hold=*) P_HOLD=${p#hold=} ;; experimental) P_EXP=1 ;; file=*) P_FILE=${p#file=} ;;
      *) die "plan : variante FF1 illisible « $CAMPREL » ($STEP)" ;;
    esac
  done
  [[ "$P_CODE" =~ ^[0-6]$ && "$P_HOLD" =~ ^(6|8)$ ]] || die "plan : variante FF1 illisible « $CAMPREL » ($STEP)"
  [ -n "$FF1_FILE" ] || die "étape FF1 $STEP : --ff1 <fichier> requis (fichier à émettre${P_FILE:+, attendu : $P_FILE}) ; c'est lab-run.sh qui lance vorqalux-tx"
  [ -z "$SIMULATE" ] || die "étape FF1 : --simulate sans objet (vqlab simulate ne produit pas de trame FF1 ; répétition sans téléphone : research/tools/ff1_croise.sh)"
  [ "$CODES" = 0 ] && [ ${#CODARGS[@]} = 0 ] && [ ${#ANARGS[@]} = 0 ] \
    || die "étape FF1 : --codes, --codes-arg et --analyze-arg sans objet (vqlab ne lit pas la trame du produit ; décodage : --ff1-decode)"
  [ -z "$FROM$TO$TXLOG" ] || die "étape FF1 : --from, --to et --txlog sans objet (lab-run.sh lance l'émetteur et tient son journal)"
  [ "$DROP_RAW" = 0 ] || die "étape FF1 : --drop-raw refusé (le brut est la seule source du décodage)"
  [ -z "$MULTIRES" ] || [ "$MULTIRES" = none ] || die "étape FF1 : --multires sans objet"
  [ "$DEFER" = 1 ] && [ "$FF1_DECODE" = 1 ] && die "--ff1-decode : se donne à --finish (rapatriement différé ; ≈ 10 min par rafale, hors présence de l'utilisateur)"
  case "$HDR_REQ" in
    on) die "étape FF1 : --hdr on refusé (vorqalux-tx refuse un écran HDR actif)" ;;
    "") HDR_REQ=off ;;
  esac
  FF1_CODE_EFF=${FF1_CODE:-$P_CODE} FF1_HOLD_EFF=${FF1_HOLD:-$P_HOLD} FF1_EXP_EFF=$P_EXP
  [ "$FF1_EXP" = 1 ] && FF1_EXP_EFF=1
  if [ "$FF1_CODE_EFF" -ge 4 ] && [ "$FF1_EXP_EFF" = 0 ]; then
    die "code FF1 $FF1_CODE_EFF EXPÉRIMENTAL : --ff1-experimental requis (vorqalux-tx le refuserait, code 2) ; rien n'a été lancé"
  fi
  FF1_OVERRIDE=0
  [ "$FF1_CODE_EFF/$FF1_HOLD_EFF/$FF1_EXP_EFF" = "$P_CODE/$P_HOLD/$P_EXP" ] || FF1_OVERRIDE=1
  [ -f "$FF1_FILE" ] && [ -r "$FF1_FILE" ] \
    || die "--ff1 : fichier à émettre introuvable ou illisible : $FF1_FILE (rien n'a été lancé ni filmé)"
  FF1_SIZE=$(stat -c %s "$FF1_FILE")
  [ "$FF1_SIZE" -gt 0 ] || die "--ff1 : fichier vide : $FF1_FILE"
  FF1_ABS=$(cd "$(dirname "$FF1_FILE")" && pwd)/$(basename "$FF1_FILE")
  FF1_ABS=$(cygpath -m "$FF1_ABS" 2>/dev/null || echo "$FF1_ABS")
  FF1_NAME=$(basename "$FF1_FILE")
  FF1_NAME_OK=1; [ -n "$P_FILE" ] && [ "$FF1_NAME" != "$P_FILE" ] && FF1_NAME_OK=0
  FF1_SHA=$(sha256sum "$FF1_FILE" | cut -d' ' -f1)
  [[ "$FF1_SHA" =~ ^[0-9a-f]{64}$ ]] || die "--ff1 : SHA-256 de $FF1_FILE incalculable"
  if [ "$DRY" = 0 ] && ! [ -x "$VQ_TX" ] && ! command -v "$VQ_TX" > /dev/null 2>&1; then
    die "vorqalux-tx introuvable : $VQ_TX (application vorqalux.exe : cargo build --release --offline -p vorqalux-desktop, ou VQ_TX=…) ; rien n'a été lancé"
  fi
  TX_VERSION=$("$VQ_TX" --version 2> /dev/null | tr -d '\r' | head -1 || true)
  TX_BIN_SHA=$(sha256sum "$(command -v "$VQ_TX" 2> /dev/null || echo "$VQ_TX")" 2> /dev/null | cut -d' ' -f1 || true)
  CAMP="" CAMPREL="" ANALYZE=0 MULTIRES="none" PLAY=1 TX_NEED_SIGN=1 TXNAME=vorqalux-tx TXBIN=$VQ_TX
  [ "$TX_MAX_SET" = 1 ] || TX_MAX=60   # préparation du fichier (SHA-256, Merkle, encodeurs) avant la 1re image
  RUN_PROFILE=ff1 RUN_FF1_FILE=$FF1_ABS RUN_FF1_SHA=$FF1_SHA RUN_FF1_EXP=$FF1_EXP_EFF RUN_FF1_SIZE=$FF1_SIZE
fi
if [ "$DROP_RAW" = 1 ] && [ -z "$SIMULATE" ] && [ "$CODES" = 0 ]; then
  die "--drop-raw en capture exige --codes (les codes souples ne pourraient plus être évalués)"
fi
[ -n "$SIMULATE" ] && [ "$DEFER" = 1 ] && die "--defer-pull : sans objet en simulation (aucun jeu sur un téléphone)"
[ "$DEFER" = 1 ] && [ "$DROP_RAW" = 1 ] && die "--defer-pull : --drop-raw se donne à --finish"
# Options effectives de `vqlab codes` (lab-run.sh --codes, ou plus tard sur la machine de calcul :
# vqremote.sh codes relit run.json → codes_args et analyze_args).
CARGS=(--interleave aucun,etat --batch 3)
[ ${#CODARGS[@]} -gt 0 ] && CARGS=("${CODARGS[@]}")
case "$SCREEN" in
  A) SCREEN_WH=3200x2000; REFRESH=120 ;;
  B) SCREEN_WH=1920x1080; REFRESH=74.97 ;;
  *) die "écran inconnu $SCREEN" ;;
esac
[ -n "$FRAMES_OVR" ] && FRAMES=$FRAMES_OVR
if [ -z "$MULTIRES" ] && [ "$REP" = 1 ]; then
  case "$STEP" in
    *-b1|*-d2) MULTIRES=2 ;;
    *-d1|*-d3|*-m1|*-m3) MULTIRES=1.5,2 ;;
  esac
fi
[ "$MULTIRES" = none ] && MULTIRES=""
if [ -z "$HDR_REQ" ]; then
  case "$STEP" in A-r[0-9]*|A-a2) HDR_REQ=off ;; A-a1) HDR_REQ=on ;; *) HDR_REQ=any ;; esac
fi

[ -n "$EXP_US" ] || EXP_US=$(sess_get EXPOSURE_US); [ -n "$EXP_US" ] || EXP_US=8000
[ -n "$ISO" ] || ISO=$(sess_get ISO)
[ -n "$FOCUS" ] || FOCUS=$(sess_get FOCUS); [ -n "$FOCUS" ] || FOCUS=auto
[ -n "$DISPLAY_IDX" ] || DISPLAY_IDX=$(sess_get DISPLAY_$SCREEN)

# Pose de l'étape : « S » = pose de séance ; sinon µs, ISO ajusté pour conserver pose × ISO.
if [ "$EXPCOL" = S ]; then
  E_US=$EXP_US; E_ISO=$ISO
else
  E_US=$EXPCOL
  if [ -n "$ISO" ]; then
    E_ISO=$(awk -v i="$ISO" -v e0="$EXP_US" -v e="$E_US" 'BEGIN { printf "%d", i * e0 / e + 0.5 }')
  else
    E_ISO=""
  fi
fi
case "$STEP" in *-reglage) ;; *) [ -n "$E_ISO" ] || [ -n "$SIMULATE" ] || [ "$CADRAGE" = 1 ] || die "ISO de séance inconnu : faire l'étape de réglage puis --set ISO=… (PROCEDURE.md §3)" ;; esac
if [ "$FDUR" != "-" ]; then
  RATE=$(awk -v d="$FDUR" 'BEGIN { printf "%.6f", 1e9 / d }')
  [ "$E_US" -le $((FDUR / 1000)) ] || die "pose $E_US µs > durée d'image $FDUR ns"
else
  RATE=$FPS
fi
# Rafale FF1 ou FF1-H : cadence de capture ≥ cadence d'états (R-1.2 (f) ; à 15 i/s et 20 états/s,
# battement caméra / états de 4 états : espacement de types rares, ADR 0012 § 7) ; séance G : 30 i/s
# sans durée d'image imposée, d'où la plage AE (30, 30) choisie par l'application.
if [ "$FF1_STEP" = 1 ]; then
  STATES_HZ=$(awk -v r="$REFRESH" -v h="${FF1_HOLD_EFF:-8}" 'BEGIN { printf "%.3f", r / h }')
  if awk -v a="$RATE" -v b="$STATES_HZ" 'BEGIN { exit !(a + 1e-6 < b) }'; then
    die "cadence de capture $RATE i/s < cadence d'états $STATES_HZ états/s (tenue ${FF1_HOLD_EFF:-8} à $REFRESH Hz) : REFUSÉ (battement caméra / états ; R-1.2 (f)) ; rien n'a été lancé ni filmé"
  fi
  if [ "$FF1H" = 1 ] && { [ "$FPS" != 30 ] || [ "$FDUR" != "-" ]; }; then
    die "étape ff1h $STEP : 30 i/s sans durée d'image imposée exigés (plage AE (30, 30) pour toutes les prises de G, R-1.2 (f)) ; plan : $FPS i/s, frame_duration_ns $FDUR"
  fi
fi
STORAGE=internal WARMUP_MS=1500
for kv in "${EXTRAS[@]}"; do
  [[ "$kv" =~ ^[a-z_]+=[A-Za-z0-9._:-]+$ ]] || die "--extra invalide : $kv"
  case "$kv" in storage=*) STORAGE=${kv#*=} ;; warmup_ms=*) WARMUP_MS=${kv#*=} ;; esac
done
[ "$PULL_METHOD" = pull ] && [ "$STORAGE" != external ] && die "--pull-method pull : exige --extra storage=external (adb pull ne lit pas le stockage interne)"

# Volume attendu (CALCULÉ) et contrôle d'espace libre sur le PC.
CHROMA_EFF=$CHROMA; [ -n "$SIMULATE" ] && CHROMA_EFF=false   # vq-sim : luma seule
W=${SIZE%x*}; H=${SIZE#*x}
BYTES=$(awk -v w="$W" -v h="$H" -v n="$FRAMES" -v c="$CHROMA_EFF" 'BEGIN { printf "%.0f", w * h * n * (c == "true" ? 1.5 : 1) }')
NEED_KIB=$(awk -v b="$BYTES" 'BEGIN { printf "%.0f", b / 1024 + 2 * 1048576 }')
mkdir -p "$SESSION"
FREE_KIB=$(df -Pk "$SESSION" | awk 'NR == 2 { print $4 }')
GIB_EXP=$(awk -v b="$BYTES" 'BEGIN { printf "%.2f", b / 2^30 }')
if [ "$FREE_KIB" -lt "$NEED_KIB" ] && [ "$FORCE_DISK" = 0 ] && [ "$DEFER" = 0 ]; then
  die "espace libre $((FREE_KIB / 1048576)) Gio < $GIB_EXP Gio prévus + 2 Gio de marge (--force-disk pour passer outre)"
fi

# Tour incomplet attendu : réglage, nombre d'images imposé, sous-plage de conditions.
PARTIAL=0
case "$STEP" in *-reglage) PARTIAL=1 ;; esac
if [ -n "$FRAMES_OVR" ] || [ -n "$FROM" ] || [ -n "$TO" ]; then PARTIAL=1; fi
REPTAG=""; [ "$REP" != 1 ] && REPTAG=r$REP
RUN=$SESSION/$STEP${REPTAG:+-$REPTAG}${SUFFIX:+-$SUFFIX}
[ -e "$RUN" ] && [ "$DRY" = 0 ] && die "$RUN existe déjà (--suffix pour refaire l'étape)"
STAMP=$(date +%Y%m%d-%H%M%S)
SET=s1_${STEP}${REPTAG:+_$REPTAG}${SUFFIX:+_$SUFFIX}_${STAMP#*-}
RID=r${STAMP//-/}
if [ "$FF1H" = 1 ]; then
  NOTES="step=$STEP,profile=ff1h,program=$P_PROG,hold=$P_HOLD,emission=$EM_ID,session=$(basename "$SESSION")"
  CONDS=""
elif [ "$FF1_STEP" = 1 ]; then
  NOTES="step=$STEP,profile=ff1,code=$FF1_CODE_EFF,hold=$FF1_HOLD_EFF,session=$(basename "$SESSION")"
  CONDS=""
else
  NOTES="step=$STEP,campaign=$(basename "$CAMP" .json),session=$(basename "$SESSION")"
  CONDS=$(py -c 'import json,sys; print(",".join(c["label"] for c in json.load(open(sys.argv[1], encoding="utf-8"))["conditions"]))' "$CAMP")
fi
TRACK=0; [ -z "$SIMULATE" ] && TRACK=1

echo "== étape $STEP (priorité $PRIO, répétition $REP ; séance 1 : ${REPS1:-1}, cible 80 % : ${REPS:-1}) : $DESC"
if [ "$FF1H" = 1 ]; then
  echo "   émission CONTINUE $EM_ID (vivante, NON relancée) : vorqalux-tx --profile fast --program $P_PROGRAM --hold $P_HOLD, écran $SCREEN $SCREEN_WH à $REFRESH Hz (index $DISPLAY_IDX)"
  echo "   fichier $FF1_NAME : $FF1_SIZE octets, SHA-256 $FF1_SHA ; distance $DIST_CM cm ($DIST_CLASSE$([ "$DIST_SET" = 1 ] || echo ", SUPPOSÉE"))"
elif [ "$FF1_STEP" = 1 ]; then
  echo "   émission FF1 (aucune campagne lab-frame) : vorqalux-tx --profile fast --code $FF1_CODE_EFF --hold $FF1_HOLD_EFF$([ "$FF1_EXP_EFF" = 1 ] && echo " --experimental-codes"), écran $SCREEN $SCREEN_WH à $REFRESH Hz"
  echo "   fichier $FF1_NAME : $FF1_SIZE octets, SHA-256 $FF1_SHA ; émetteur ${TX_VERSION:-version inconnue} ($VQ_TX)"
  [ "$FF1_OVERRIDE" = 1 ] && echo "   ATTENTION : variante DIFFÉRENTE du plan ($CAMPREL_PLAN → code $FF1_CODE_EFF, tenue $FF1_HOLD_EFF$([ "$FF1_EXP_EFF" = 1 ] && echo ", codes expérimentaux")) : consignée dans run.json (ff1.override)" >&2
  [ "$FF1_NAME_OK" = 0 ] && echo "   ATTENTION : fichier « $FF1_NAME » ≠ « $P_FILE » prévu par le plan pour $STEP (consigné dans run.json)" >&2
else
  echo "   campagne $CAMPREL, écran $SCREEN $SCREEN_WH à $REFRESH Hz, tour $TOUR s"
fi
echo "   capture $SIZE, $RATE i/s, $FRAMES images, pose $E_US µs, ISO ${E_ISO:-AE}, mise au point $FOCUS, chroma $CHROMA_EFF"
echo "   volume prévu $GIB_EXP Gio ; libre $((FREE_KIB / 1048576)) Gio ; dossier $RUN"
[ -n "$SIMULATE" ] && echo "   MODE RÉPÉTITION : SIMULATION (canal $SIMULATE), aucune mesure physique"
[ "$DEFER" = 1 ] && echo "   RAPATRIEMENT DIFFÉRÉ : l'étape s'arrête à la rafale enregistrée (puis lab-run.sh --finish)"
[ "$CADRAGE" = 1 ] && echo "   CADRAGE RAPIDE : $FRAMES images, cible en $TARGET_SIZE, distance supposée $DIST_CM cm ; consigne en dernière ligne"

DISPLAYS_TMP=""
HDR_STATE="" HDR_LINE=""
# --dry-run : rien n'est envoyé au téléphone, mais l'inventaire des écrans (`lab-tx displays`, sans
# fenêtre) est lu pour afficher l'index réel ; les contrôles HDR y sont des avertissements.
hdr_fail() { if [ "$DRY" = 1 ]; then echo "[dry-run] ATTENTION (code $1 en vrai) : $2" >&2; else die_code "$@"; fi; }
# Un seul émetteur sur l'écran : aucune étape qui lance lab-tx ou vorqalux-tx pendant une émission continue.
if [ "$PLAY" = 1 ] && [ -z "$SIMULATE" ] && EMLINE=$(py "$EMI" etat --session "$SESSION" 2> /dev/null); then
  die_code 29 "émission continue VIVANTE (${EMLINE#emission etat : }) : l'étape $STEP lancerait un second émetteur sur l'écran ; arrêter l'émission d'abord (seanceG/emission.py stop ; conduite : emission_arreter) ; rien n'a été lancé ni filmé"
fi
if [ -z "$SIMULATE" ]; then
  if [ "$DRY" = 0 ]; then
    command -v adb > /dev/null || die "adb introuvable"
    phone_ready || die_code 20 "$PHONE_MSG"
    phone_reserve   # garde-fou des rafales non rapatriées compris (unpulled_guard)
  fi
  # Écrans : index de l'écran de l'étape et état HDR, lus dans `lab-tx displays` (sans fenêtre) ;
  # rafale FF1 : dans `vorqalux-tx displays`, l'inventaire de l'émetteur qui sera lancé.
  if [ -x "$TXBIN" ] || command -v "$TXBIN" > /dev/null 2>&1; then
    DISPLAYS_TMP=$SESSION/.displays-$STAMP-$$.json
    "$TXBIN" displays --json > "$DISPLAYS_TMP" 2> /dev/null || rm -f "$DISPLAYS_TMP"
  fi
  if [ -n "$DISPLAYS_TMP" ] && [ -s "$DISPLAYS_TMP" ]; then
    if HDR_LINE=$(py "$ST" display "$DISPLAYS_TMP" "$SCREEN_WH" "$DISPLAY_IDX"); then
      read -r D_IDX HDR_STATE _ <<<"$HDR_LINE"
      if [ -z "$DISPLAY_IDX" ]; then
        DISPLAY_IDX=$D_IDX
        echo "   écran $SCREEN = index $DISPLAY_IDX ($SCREEN_WH), lu dans $TXNAME displays"
      fi
      echo "   écran $SCREEN (index $DISPLAY_IDX) : HDR actif $HDR_STATE ; exigé : $HDR_REQ"
    else
      [ "$PLAY" = 1 ] && [ "$DRY" = 0 ] && die "écran $SCREEN introuvable ou ambigu dans $TXNAME displays (--display N, voir $DISPLAYS_TMP)"
    fi
  elif [ "$HDR_REQ" != any ]; then
    hdr_fail 25 "état HDR de l'écran non vérifiable ($TXNAME displays indisponible) alors que l'étape exige HDR $HDR_REQ"
  fi
  [ "$DRY" = 1 ] && [ -n "$DISPLAYS_TMP" ] && rm -f "$DISPLAYS_TMP" && DISPLAYS_TMP=""
  if [ "$HDR_REQ" = off ] && [ "$HDR_STATE" = oui ]; then
    hdr_fail 25 "HDR ACTIF sur l'écran $SCREEN (index $DISPLAY_IDX) : l'étape exige le HDR COUPÉ. DEMANDER à l'utilisateur : « appuyez sur Win + Alt + B » (ou Paramètres > Affichage > HDR) ; contrôle : $TXBIN displays → « HDR actif non » ; puis relancer la même commande"
  fi
  if [ "$HDR_REQ" = on ] && [ "$HDR_STATE" = non ]; then
    hdr_fail 25 "HDR INACTIF sur l'écran $SCREEN (index $DISPLAY_IDX) : l'étape exige le HDR actif (Win + Alt + B pour le rétablir), puis relancer"
  fi
  if [ "$HDR_REQ" != any ] && [ "$HDR_STATE" != oui ] && [ "$HDR_STATE" != non ]; then
    hdr_fail 25 "état HDR de l'écran $SCREEN inconnu (displays.json) alors que l'étape exige HDR $HDR_REQ"
  fi
  if [ "$DRY" = 1 ] && [ "$PLAY" = 1 ] && [ -z "$DISPLAY_IDX" ]; then
    DISPLAY_IDX="<index-lu-dans-lab-tx-displays>"
    echo "[dry-run] écran $SCREEN non trouvé dans lab-tx displays : en vrai, --display N ou --set DISPLAY_$SCREEN=N requis" >&2
  fi
fi

# Compte à rebours (--countdown) : après tous les contrôles, avant toute écriture dans le dossier
# d'étape et tout envoi (émetteur, CAPTURE) : Ctrl-C pendant le décompte n'a lancé ni l'émetteur
# ni la rafale (seul le plafond de l'application a pu être relevé par phone_reserve, sans effet sur
# les jeux) ; l'inventaire des écrans (.displays-*.json) est alors effacé.
if [ "$COUNTDOWN" -gt 0 ] && [ -z "$SIMULATE" ]; then
  if [ "$DRY" = 1 ]; then
    echo "[dry-run] compte à rebours de $COUNTDOWN s avant l'émetteur et la capture (non joué)" >&2
  else
    countdown_abort() {
      [ -n "$DISPLAYS_TMP" ] && rm -f "$DISPLAYS_TMP"
      echo "lab-run : compte à rebours interrompu : ni émetteur ni rafale lancés, aucun dossier d'étape" >&2
      exit 130
    }
    trap countdown_abort INT TERM
    echo "   COMPTE À REBOURS : rafale dans $COUNTDOWN s - l'utilisateur doit être EN PLACE et avoir dit « go »" \
         "(Ctrl-C annule : ni émetteur ni rafale encore lancés)"
    for ((cd_i = COUNTDOWN; cd_i > 0; cd_i--)); do echo "   … $cd_i"; sleep "${VQ_COUNTDOWN_TICK:-1}"; done
    trap - INT TERM
    echo "   PARTEZ ($(date +%H:%M:%S)) : émetteur et capture lancés"
  fi
fi

if [ "$DRY" = 0 ]; then
  mkdir -p "$RUN/capture"
  CMDLOG=$RUN/commands.log
  : > "$CMDLOG"
  [ -n "$DISPLAYS_TMP" ] && [ -f "$DISPLAYS_TMP" ] && mv "$DISPLAYS_TMP" "$RUN/displays.json"
fi

# Paramètres de l'étape (run.json) : tout ce qu'il faut pour rejouer l'analyse. Capture : écrit
# AVANT l'envoi de la commande CAPTURE (pull_state « capture en cours » : toute rafale envoyée est
# visible de --finish, --status et --discard), réécrit dès la rafale constatée (« en attente »),
# puis avec le contrôle de l'émetteur ; jamais après le rapatriement (PROCEDURE.md §7).
TXWAIT_HOW="" TXWAIT_S="" TX_SECONDS="" TXCHECK="" CAPT_UNIX=""
PULL_STATE=immédiat; [ "$DEFER" = 1 ] && PULL_STATE="en attente"
write_run_json() {
  [ "$DRY" = 0 ] || return 0
  [ -n "$CAPT_UNIX" ] || CAPT_UNIX=$(date +%s)   # ordre de capture : heure du premier enregistrement
  VQ_FF1_JSON=$FF1_JSON py - "$RUN/run.json" "${#ANARGS[@]}" "${ANARGS[@]}" "${CARGS[@]}" <<EOF
import json, os, sys
n_an = int(sys.argv[2])


def emission_of(run):
    def rd(n):
        try:
            return json.load(open(os.path.join(run, n), encoding="utf-8"))
        except (OSError, ValueError):
            return None
    pr, av = rd("emission_prise.json"), rd("emission_avant.json")
    if pr:
        return {"id": pr.get("emission_id"), "identite": pr.get("identite"), "identite_ok": pr.get("identite_ok"),
                "couverture": pr.get("couverture"), "avant": pr.get("avant"), "apres": pr.get("apres")}
    if av:
        return {"id": av.get("id"), "avant": av}
    return {"id": "$EM_ID" or None}


d = {
  "format": "vqlab-run-1", "step": "$STEP", "priority": $PRIO, "description": """$DESC""",
  "mode": "simulate" if "$SIMULATE" else "capture", "channel": "$SIMULATE" or None,
  "session": "$SESSION", "campaign": "$CAMP" or None, "campaign_rel": "$CAMPREL" or None,
  "conditions": [c for c in "$CONDS".split(",") if c], "screen": "$SCREEN", "screen_wh": "$SCREEN_WH", "refresh_hz": $REFRESH,
  "size": "$SIZE", "fps": $FPS, "frame_duration_ns": None if "$FDUR" == "-" else int("$FDUR"),
  "rate_hz": $RATE, "frames": $FRAMES, "exposure_us": $E_US, "iso": int("$E_ISO") if "$E_ISO" else None,
  "focus": "$FOCUS", "chroma": "$CHROMA_EFF" == "true", "set": "$SET", "req_id": "$RID", "serial": "$SERIAL",
  "play": $PLAY == 1, "display": "$DISPLAY_IDX" or None, "play_range": ("$FROM" or "$TO") or None,
  "partial_tour": $PARTIAL == 1,
  "txlog": "$TXLOG" or None, "gib_planned": float("$GIB_EXP"), "tour_s": None if "$TOUR" == "-" else float("$TOUR"),
  "analyze": $ANALYZE == 1, "multires": "$MULTIRES" or None, "repetition": $REP,
  "repetitions_planned": int("${REPS:-1}"), "repetitions_s1": int("${REPS1:-1}"), "codes": $CODES == 1,
  "started_unix": $T0, "captured_unix": $CAPT_UNIX,
  # Options exactes d'analyse et de codes (rejeu à l'identique, vqremote.sh codes).
  "analyze_args": sys.argv[3:3 + n_an], "codes_args": sys.argv[3 + n_an:], "offload": $OFFLOAD == 1,
  # Capturer d'abord, rapatrier ensuite (lab-run.sh --defer-pull / --finish) ; état de l'écran.
  "deferred_pull": $DEFER == 1, "pull_state": "$PULL_STATE",
  "keep_on_phone": $KEEP == 1, "pull_method": "$PULL_METHOD", "storage": "$STORAGE",
  "hdr_required": {"on": True, "off": False}.get("$HDR_REQ"), "hdr_active": {"oui": True, "non": False}.get("$HDR_STATE"),
  "tx_delay_s": float("$TX_DELAY"), "tx_margin_s": float("$TX_MARGIN"), "tx_wait": "$TXWAIT_HOW" or None, "tx_wait_s": float("$TXWAIT_S") if "$TXWAIT_S" else None,
  "tx_seconds": int("$TX_SECONDS") if "$TX_SECONDS" else None, "tx_check": "$TXCHECK" or None,
  # Garde-fous (2026-12-03) : rafales non rapatriées sur le téléphone avant la rafale, seuil, décision
  # contraire (--allow-unpulled) ; compte à rebours ; cadrage rapide (taille cible, distance supposée).
  "phone_used_bytes_before": int("$UNPULLED_BEFORE") if "$UNPULLED_BEFORE" else None,
  "max_unpulled_gib": float("$MAX_UNPULLED_GIB"), "unpulled_override": $UNPULLED_OVERRIDE == 1,
  "countdown_s": $COUNTDOWN,
  # Cadrage sur mire : objet inchangé ; cadrage sur le signal FF1-H (séance G) : signal et fenêtre en plus.
  "cadrage": dict({"target_size": "$TARGET_SIZE", "distance_cm": float("$DIST_CM")},
                  **({"signal": "FF1-H", "fenetre_eq4k": [float(x) for x in "$FENETRE".split(":")]} if $CADRAGE_G == 1
                     else {})) if $CADRAGE == 1 else None,
  # Distance de la prise (R-1.2 (c)) : donnée par --distance-cm (null sinon) ; classe du plan (séance G).
  "distance_cm": float("$DIST_CM") if $DIST_SET == 1 else None, "distance_classe": "$DIST_CLASSE" or None,
  # Prise FF1-H : émission continue (identifiant, instantanés avant / après, portion du journal).
  "emission": emission_of(os.path.dirname(sys.argv[1])) if $FF1H == 1 else None,
  "cadence_etats_nominale": float("${STATES_HZ:-0}") or None,
  # Émetteur lancé par lab-run.sh (lab-tx avec --play, vorqalux-tx avec --ff1) et son code de sortie.
  "tx_program": "$TXNAME" if $PLAY == 1 else None, "tx_rc": int("$TXRC") if $TX_ENDED == 1 else None,
  # Rafale FF1 (séance B) : émetteur du produit, fichier émis (taille, SHA-256), options, binaire.
  "profile": ("ff1h" if $FF1H == 1 else "ff1") if $FF1_STEP == 1 else None,
  "ff1": json.loads(os.environ["VQ_FF1_JSON"]) if os.environ.get("VQ_FF1_JSON") else None,
}
json.dump(d, open(sys.argv[1], "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=1)
EOF
}

# --cadrage : consigne tirée de l'analyse (seance1/cadrage.py), puis sortie. Code : celui de l'étape
# s'il signale une panne (20 à 23 : téléphone, rapatriement, suppression, émetteur ; la consigne est
# alors à prendre avec prudence ou absente), sinon 0 (bon), 28 (cadrage à corriger), 1 (non mesuré).
cadrage_end() {
  local base=$1 rc=0
  if [ "$DRY" = 1 ]; then
    run "$PY" "$HERE/seance1/cadrage.py" "$RUN" --target-size "$TARGET_SIZE" --distance-cm "$DIST_CM"
    exit 0
  fi
  echo "   contrôle complet (non affiché) : $RUN/check.txt"
  # Avertissement AVANT la consigne et sur la sortie standard (comme elle) : la consigne reste la
  # dernière ligne, même quand les deux sorties sont recueillies séparément puis mises bout à bout.
  case "$base" in
    0|1) ;;
    *) echo "lab-run : --cadrage : étape en erreur (code $base, voir plus haut) : consigne ci-dessous absente ou à prendre avec prudence" ;;
  esac
  py "$HERE/seance1/cadrage.py" "$RUN" --target-size "$TARGET_SIZE" --distance-cm "$DIST_CM" || rc=$?
  case "$base" in 0|1) ;; *) exit "$base" ;; esac
  case "$rc" in 0) exit 0 ;; 1) exit 28 ;; *) exit 1 ;; esac
}

# --cadrage d'une étape ff1h (séance G) : échelle lue par le front du produit sur la capture courte
# (fast-decode, types robustes seulement, 2 fils : le PC émet en même temps), consigne de
# seanceG/cadrage_g.py, brut effacé après lecture (VQ_G_KEEP_CADRAGE_RAW=1 : gardé). Code : celui de
# l'étape s'il signale une panne (20 à 23), sinon 0 bon, 28 à corriger, 1 non mesuré.
cadrage_g_end() {
  local base=$1 rc=0 cap=$RUN/capture/$SET
  echo "   contrôle complet (non affiché) : $RUN/check.txt"
  case "$base" in
    0|1) ;;
    *) echo "lab-run : --cadrage : étape en erreur (code $base, voir plus haut) : consigne ci-dessous absente ou à prendre avec prudence" ;;
  esac
  if [ -f "$cap/luma.raw" ] && { [ -x "$VQ_RX" ] || command -v "$VQ_RX" > /dev/null 2>&1; }; then
    run "$VQ_RX" fast-decode --capture "$cap" --out "$RUN/decode" --types robust --threads 2 > "$RUN/cadrage_decode.log" 2>&1 \
      || echo "   fast-decode : code $? (lecture du front seulement : voir cadrage_decode.log)"
  elif [ ! -f "$cap/luma.raw" ]; then
    echo "   capture de cadrage absente en local : échelle non lue"
  else
    echo "   vorqalux-lab introuvable ($VQ_RX ; VQ_RX=…) : échelle non lue"
  fi
  [ "${VQ_G_KEEP_CADRAGE_RAW:-0}" = 1 ] || rm -f "$cap/luma.raw" "$cap/chroma.raw"
  py "$HERE/seanceG/cadrage_g.py" "$RUN" --fenetre "$FENETRE" --distance-cm "$DIST_CM" || rc=$?
  case "$base" in 0|1) ;; *) exit "$base" ;; esac
  case "$rc" in 0) exit 0 ;; 1) exit 28 ;; *) exit 1 ;; esac
}

T0=$(date +%s)
TXPID="" TX_T0="" TXRC=0
# Fin de lab-tx lancé par --play, attendue AU PLUS --seconds + 15 s (VQ_TX_GRACE) après son
# lancement : au-delà (émetteur bloqué, fenêtre figée), il est arrêté avec un message.
tx_wait_end() {
  [ -n "$TXPID" ] || return 0
  local grace=${VQ_TX_GRACE:-15} deadline
  deadline=$(( ${TX_T0:-$(date +%s)} + ${TX_SECONDS:-0} + grace ))
  while kill -0 "$TXPID" 2> /dev/null; do
    if [ "$(date +%s)" -ge "$deadline" ]; then
      echo "   $TXNAME tourne encore $(( $(date +%s) - ${TX_T0:-0} )) s après son lancement (--seconds $TX_SECONDS + $grace s) : ARRÊTÉ (kill)" >&2
      TX_KILLED=1
      kill "$TXPID" 2> /dev/null || true
      sleep 1
      kill -9 "$TXPID" 2> /dev/null || true
      break
    fi
    sleep 0.5
  done
  TXRC=0; wait "$TXPID" 2> /dev/null || TXRC=$?
  TXPID="" TX_ENDED=1
}
# Jamais d'émetteur orphelin : à toute sortie, fin de l'émetteur attendue (au plus le délai ci-dessus).
tx_reap() { if [ -n "$TXPID" ] && kill -0 "$TXPID" 2> /dev/null; then echo "   attente de la fin de $TXNAME…" >&2; tx_wait_end; fi; }
# Rafale FF1 : vorqalux-tx arrêté AVANT la capture (refus, HDR, aucun signe d'affichage) : rien n'a été
# filmé, aucune commande CAPTURE n'est partie ; le dossier d'étape (journal, sortie de l'émetteur) est
# mis de côté pour que la MÊME commande puisse être relancée, puis sortie avec le code donné.
ff1_abort_before_capture() {
  local code=$1 msg=$2 aside
  aside=$RUN-avant-capture-$(date +%H%M%S)
  if mv "$RUN" "$aside" 2> /dev/null; then
    msg="$msg ; dossier mis de côté (rien n'a été filmé) : $aside ; relancer la même commande"
  fi
  die_code "$code" "$msg"
}
trap 'tx_reap; verrou_liberer' EXIT   # émetteur attendu, puis verrou de séance libéré
if [ -n "$SIMULATE" ]; then
  # Rafraîchissement de départ dérivé du nom d'étape : la rafale commence n'importe où dans le tour.
  # Répétition N ≥ 2 : début et graine du canal tirés de « <étape>-rN » (autre bruit, autre phase).
  TOUR_REF=$(awk -v t="$TOUR" -v f="$REFRESH" 'BEGIN { printf "%d", t * f + 0.5 }')
  SIMKEY=$STEP${REPTAG:+-$REPTAG}
  SR=$(( $(printf '%s' "$SIMKEY" | cksum | cut -d' ' -f1) % (TOUR_REF > 0 ? TOUR_REF : 1) ))
  SEEDARGS=()
  [ -n "$REPTAG" ] && SEEDARGS=(--seed "$(printf '%s' "$SIMKEY" | cksum | cut -d' ' -f1)")
  EXP_MS=$(awk -v e="$E_US" 'BEGIN { printf "%.3f", e / 1000 }')
  SIMLOG=/dev/null; [ "$DRY" = 0 ] && SIMLOG=$RUN/simulate.log
  run "$VQLAB" simulate "$CAMP" --out "$RUN/capture/$SET" --screen "$SCREEN_WH" --refresh "$REFRESH" \
    --channel "$SIMULATE" --sensor "$SIZE" --fps "$RATE" --exposure-ms "$EXP_MS" --frames "$FRAMES" \
    --start-refresh "$SR" "${SEEDARGS[@]}" > "$SIMLOG" 2>&1 || die "vqlab simulate en échec (voir $SIMLOG)"
  write_run_json
  T1=$(date +%s)
  post_capture 0
  T2=$(date +%s)
  [ "$CADRAGE" = 1 ] && cadrage_end "$POST_STATUS"
  [ "$DRY" = 1 ] && exit 0
  echo "   durées : simulation $((T1 - T0)) s, analyse $((T2 - T1)) s"
  exit "$POST_STATUS"
fi

# ------------------------------------------------------------------ capture physique
if [ "$PLAY" = 1 ]; then
  [ -n "$DISPLAY_IDX" ] || die "--play : --display N requis (ou --set DISPLAY_$SCREEN=N ; index lu dans lab-tx displays)"
  # Durée d'émission : délai avant CAPTURE + chauffe + 3 s de verrouillage au plus + rafale + marge
  # (+ l'excédent de --tx-margin sur 0,5 s : attente plus longue après le signe d'affichage).
  TX_SECONDS=$(awk -v n="$FRAMES" -v r="$RATE" -v d="$TX_DELAY" -v w="$WARMUP_MS" -v t="$TX_TAIL" -v m="$TX_MARGIN" \
    'BEGIN { x = d + (m > 0.5 ? m - 0.5 : 0) + w / 1000 + 3 + n / r + t; printf "%d", (x == int(x)) ? x : int(x) + 1 }')
  if [ "$FF1_STEP" = 1 ]; then
    # Émetteur du produit : carrousel continu (--loop, défaut du produit, explicite), arrêt seul
    # après --duration s comptées depuis sa première image (comme lab-tx --seconds).
    TXARGS=(send "$FF1_ABS" --profile fast --code "$FF1_CODE_EFF" --hold "$FF1_HOLD_EFF")
    [ "$FF1_EXP_EFF" = 1 ] && TXARGS+=(--experimental-codes)
    TXARGS+=(--loop --duration "$TX_SECONDS" --display "$DISPLAY_IDX" --txlog "$RUN/tx_log.jsonl" --report "$RUN/tx_bilan.json")
    TXOUT=$RUN/vorqalux-tx.out
  else
    TXARGS=(play "$CAMP" --display "$DISPLAY_IDX" --seconds "$TX_SECONDS" --log "$RUN/tx_log.jsonl" --report "$RUN/tx_bilan.json")
    [ -n "$FROM" ] && TXARGS+=(--from "$FROM")
    [ -n "$TO" ] && TXARGS+=(--to "$TO")
    TXOUT=$RUN/lab-tx.out
  fi
  echo "   émetteur : $TXNAME PLEIN ÉCRAN sur l'écran $DISPLAY_IDX pendant $TX_SECONDS s"
  if [ "$DRY" = 1 ]; then run "$TXBIN" "${TXARGS[@]}"; else
    { printf '+'; printf ' %q' "$TXBIN" "${TXARGS[@]}"; printf ' &\n'; } >> "$CMDLOG"
    "$TXBIN" "${TXARGS[@]}" > "$TXOUT" 2>&1 &
    TXPID=$! TX_T0=$(date +%s)
    rc=0
    tx_wait_display "$TXPID" "$RUN/tx_log.jsonl" "$TXOUT" "$TX_DELAY" "$TX_MAX" "$TX_NEED_SIGN" "$TX_MARGIN" || rc=$?
    if [ "$FF1_STEP" = 1 ] && [ "$rc" != 0 ]; then
      if [ "$rc" = 2 ]; then kill "$TXPID" 2> /dev/null || true; sleep 1; kill -9 "$TXPID" 2> /dev/null || true; fi
      TXRC=0; wait "$TXPID" 2> /dev/null || TXRC=$?
      TXPID=""
      sed 's/^/   vorqalux-tx : /' "$TXOUT" >&2
      if grep -q 'HDR actif' "$TXOUT"; then
        ff1_abort_before_capture 25 "vorqalux-tx REFUSE l'écran $DISPLAY_IDX : HDR ACTIF (code $TXRC). DEMANDER à l'utilisateur : « appuyez sur Win + Alt + B » ; contrôle : $VQ_TX displays → « HDR actif non »"
      elif [ "$rc" = 2 ]; then
        ff1_abort_before_capture 1 "aucune première image de vorqalux-tx après $TX_MAX s (--tx-max) : émetteur arrêté, rien n'a été filmé"
      elif [ "$TXRC" = 2 ]; then
        ff1_abort_before_capture 1 "vorqalux-tx a REFUSÉ ses options (code 2, voir ci-dessus)"
      elif grep -q '"type":"first_present"' "$RUN/tx_log.jsonl" 2> /dev/null; then
        ff1_abort_before_capture 1 "vorqalux-tx s'est arrêté juste après sa première image, AVANT la capture (code $TXRC, voir ci-dessus)"
      else
        ff1_abort_before_capture 1 "vorqalux-tx s'est arrêté avant sa première image (code $TXRC, voir ci-dessus)"
      fi
    fi
    case "$rc" in
      1) cat "$TXOUT" >&2; die "lab-tx s'est arrêté au démarrage" ;;
      2) kill "$TXPID" 2> /dev/null || true   # émetteur sans affichage : arrêté tout de suite
         die "aucun signe d'affichage de lab-tx après $TX_MAX s (--tx-need-sign) : lab-tx arrêté, rien n'a été filmé ; voir $TXOUT" ;;
    esac
    # Durée d'émission comptée depuis la première image (préparation du fichier exclue).
    [ "$FF1_STEP" = 1 ] && TX_T0=$(date +%s)
    if [ "$TXWAIT_HOW" = signe ]; then
      echo "   émetteur : affichage constaté après $TXWAIT_S s (journal) + $TX_MARGIN s de marge ; capture"
    else
      echo "   émetteur : aucun signe d'affichage lisible (journal tamponné) : délai fixe de $TX_DELAY s écoulé ; capture"
    fi
  fi
  TXLOG=$RUN/tx_log.jsonl
else
  if [ "$FF1H" = 1 ]; then
    echo "   émetteur : émission continue $EM_ID, lancée une fois (seanceG/emission.py), jamais relancée par une prise"
  else
    echo "   émetteur : lancé SÉPARÉMENT (doit afficher $(basename "$CAMP")${FROM:+ de $FROM}${TO:+ à $TO})"
  fi
fi
CAPARGS=(shell am start -n "$PKG/.LabActivity" -a "$PKG.CAPTURE" --es set "$SET" --es size "$SIZE"
  --es fps "$FPS" --es frames "$FRAMES" --es exposure_us "$E_US" --es focus "$FOCUS"
  --es chroma "$CHROMA" --es preview true --es req_id "$RID" --es notes "$NOTES")
[ -n "$E_ISO" ] && CAPARGS+=(--es iso "$E_ISO")
[ "$FDUR" != "-" ] && CAPARGS+=(--es frame_duration_ns "$FDUR")
for kv in "${EXTRAS[@]}"; do
  CAPARGS+=(--es "${kv%%=*}" "${kv#*=}")
done
if [ "$DRY" = 1 ]; then
  run adb -s "$SERIAL" "${CAPARGS[@]}"
  if [ "$DEFER" = 1 ]; then echo "[dry-run] rapatriement DIFFÉRÉ : $0 --finish $RUN" >&2; exit 0; fi
  run "$LAB/tools/pull-capture.sh" "$SERIAL" "$SET" "$RUN/capture/.incoming" --sha256 --method "$PULL_METHOD"
  post_capture 0
  [ "$CADRAGE" = 1 ] && cadrage_end 0
  exit 0
fi
# Prise FF1-H : l'émission continue est relue JUSTE AVANT la commande CAPTURE (après le compte à
# rebours) : vivante, même processus, même journal, conforme au plan ; instantané « avant » de la prise.
if [ "$FF1H" = 1 ]; then
  if ! EMLINE=$(py "$EMI" check --session "$SESSION" --program "$P_PROGRAM" --hold "$P_HOLD" --file-name "$P_FILE" \
                --sha "$FF1_SHA" --out "$RUN/emission_avant.json"); then
    aside=$RUN-avant-capture-$(date +%H%M%S)
    msg=" ; rien n'a été filmé"
    mv "$RUN" "$aside" 2> /dev/null && msg="$msg ; dossier mis de côté : $aside"
    die_code 29 "étape ff1h $STEP : ${EMLINE#emission check : }$msg"
  fi
  grep -q "\"id\": \"$EM_ID\"" "$RUN/emission_avant.json" \
    || { mv "$RUN" "$RUN-avant-capture-$(date +%H%M%S)" 2> /dev/null; die_code 29 "étape ff1h $STEP : émission changée pendant les contrôles ($EM_ID) : rien n'a été filmé"; }
  # Prises de la même séance filmées dans une AUTRE émission du même programme (relance) : signalé.
  OTHER_EM=$(py "$EMI" autres --session "$SESSION" --program "$P_PROGRAM" --sauf "$EM_ID" || true)
  [ -z "$OTHER_EM" ] || echo "   ATTENTION : prises du même programme filmées dans une AUTRE émission : $OTHER_EM ; point 1 du critère de G jugé par émission (reprise en nouvelle émission : l'autre mode du critère refilmé, ADR 0013 Rév. e)" >&2
  FF1_JSON=$(py -c 'import json, sys
a = sys.argv[1:]
print(json.dumps({"file": a[0], "file_name": a[1], "size": int(a[2]), "sha256": a[3], "program": a[4], "hold": int(a[5]),
                  "module": int(a[6]) if a[6] else None, "continuous": True, "emission_id": a[7],
                  "plan": {"spec": a[8], "program": a[9], "hold": int(a[5]), "file_name": a[10]},
                  "override": False, "file_name_matches_plan": a[1] == a[10],
                  "tx_binary": a[11], "tx_binary_sha256": a[12] or None, "tx_version": a[13] or None}, ensure_ascii=False))' \
    "$FF1_ABS" "$FF1_NAME" "$FF1_SIZE" "$FF1_SHA" "$P_PROGRAM" "$P_HOLD" "$EM_MODULE" "$EM_ID" "$CAMPREL_PLAN" \
    "$P_PROGRAM" "$P_FILE" "$EM_TXBIN" "$TX_BIN_SHA" "$TX_VERSION")
# Rafale FF1 : ce qui a été émis (consigné dans run.json → ff1 : fichier, taille, SHA-256, options
# effectives et du plan, binaire, version, ligne de commande exacte de l'émetteur).
elif [ "$FF1_STEP" = 1 ]; then
  FF1_JSON=$(py -c 'import json, sys
a = sys.argv[1:]
print(json.dumps({"file": a[0], "file_name": a[1], "size": int(a[2]), "sha256": a[3], "code": int(a[4]), "hold": int(a[5]),
                  "experimental": a[6] == "1", "loop": True, "duration_s": int(a[7]),
                  "plan": {"spec": a[8], "code": int(a[9]), "hold": int(a[10]), "experimental": a[11] == "1",
                           "file_name": a[12] or None},
                  "override": a[13] == "1", "file_name_matches_plan": a[14] == "1",
                  "tx_binary": a[15], "tx_binary_sha256": a[16] or None, "tx_version": a[17] or None,
                  "tx_args": a[18:]}, ensure_ascii=False))' \
    "$FF1_ABS" "$FF1_NAME" "$FF1_SIZE" "$FF1_SHA" "$FF1_CODE_EFF" "$FF1_HOLD_EFF" "$FF1_EXP_EFF" "$TX_SECONDS" \
    "$CAMPREL_PLAN" "$P_CODE" "$P_HOLD" "$P_EXP" "$P_FILE" "$FF1_OVERRIDE" "$FF1_NAME_OK" \
    "$VQ_TX" "$TX_BIN_SHA" "$TX_VERSION" "${TXARGS[@]}")
fi
# Consignation AVANT l'envoi : quoi qu'il arrive ensuite (adb hors ligne, téléphone verrouillé,
# interruption, émetteur lent à s'arrêter), le jeu envoyé est suivi par --finish / --status / --discard.
PULL_STATE="capture en cours"
write_run_json
mark capture_sent "jeu $SET, req $RID"
printf '%s\n' "$SET" > "$RUN/PULL_PENDING"
# Sortie sur une capture dont la fin n'est pas constatée : étape « À VÉRIFIER » (jamais « perdue ») ;
# --finish lira le téléphone (jeu complet : rapatrié ; partiel : décision ; absent : étape close).
unsure_exit() {
  local code=$1 why=$2
  shift 2
  mark capture_unsure "$why"
  echo "lab-run : $*" >&2
  echo "   capture « À VÉRIFIER » ($why) : jeu $SET suivi (run.json, PULL_PENDING) ; plus tard, sans l'utilisateur :" \
       "$0 --finish $RUN lit le téléphone (jeu complet : rapatrié ; partiel ou en échec : code 26, --discard ou" \
       "--accept-partial ; absent : étape close) ; état : $0 --status" >&2
  exit "$code"
}
run adb -s "$SERIAL" "${CAPARGS[@]}" > /dev/null \
  || unsure_exit 20 "envoi CAPTURE en échec" "envoi de la commande CAPTURE impossible (adb) : téléphone débranché ? (adb devices) ; DEMANDER de rebrancher le câble, puis refaire l'étape avec --suffix bis"
LIMIT=$(awk -v n="$FRAMES" -v r="$RATE" -v w="$WARMUP_MS" 'BEGIN { printf "%d", n / r * 1.5 + w / 1000 + 45 }')
LIMIT=${VQ_BURST_LIMIT:-$LIMIT}   # lectures de status.json (tests : plus court)
SEEN_LIMIT=${VQ_SEEN_TIMEOUT:-15} STALE_LIMIT=${VQ_STALE_S:-10}
# t : tours d'attente ; rt : lectures LISIBLES de status.json ; off : lectures sans appareil.
# Un status.json illisible (adb hors ligne, câble) n'est PAS un gel de l'application : la rafale
# continue sur le téléphone ; un seul `adb reconnect offline` par épisode, attente jusqu'à LIMIT.
t=0; last=""; seen=0; seq_last=""; stale=0; rt=0; off=0; reconn=0
while :; do
  line=$(phone_status | py "$HERE/seance1/labstatus.py" "$RID" || echo NOSTATUS)
  if [ "$off" -gt 0 ] && [ "$line" != NOSTATUS ]; then
    echo "   [$t s] téléphone de nouveau joignable (hors ligne pendant ≈ $off lectures)"; off=0; reconn=0
  fi
  case "$line" in
    DONE_OK*) echo "   $line"; break ;;
    REFUSED*)
      echo "   $line" >&2
      mark capture_absent "commande CAPTURE refusée : ${line#REFUSED }"
      rm -f "$RUN/PULL_PENDING"
      die "rafale $SET : ${line} (PROCEDURE.md §6.1) ; rien n'a été filmé, étape close ; refaire avec --suffix bis" ;;
    DONE_FAIL*)
      echo "   $line" >&2
      unsure_exit 1 "rafale en échec (DONE_FAIL)" "rafale $SET : ${line} (PROCEDURE.md §6.1) ; jeu partiel possible sur le téléphone ; refaire l'étape avec --suffix bis" ;;
  esac
  seq=x; [[ "$line" =~ seq=([0-9]+) ]] && seq=${BASH_REMATCH[1]}
  if [ "$seq" = x ]; then
    pst=$(phone_state)
    if [ "$pst" != device ]; then
      off=$((off + 1))
      [ "$off" = 1 ] && echo "   [$t s] téléphone « ${pst:-absent} » pour adb PENDANT la rafale : la rafale continue sur le téléphone ; attente (jusqu'à $LIMIT s)…" >&2
      if [ "$reconn" = 0 ]; then reconn=1; timeout 20 adb reconnect offline > /dev/null 2>&1 || true; fi
    fi
  else
    rt=$((rt + 1))
    [[ "$line" == *" vu=1"* ]] && seen=1
    if [ "$seq" = "$seq_last" ]; then stale=$((stale + 1)); else stale=0; seq_last=$seq; fi
  fi
  [ "$line" != "$last" ] && { echo "   [$t s] $line"; last=$line; }
  if [ "$seen" = 0 ] && [ "$rt" -ge "$SEEN_LIMIT" ]; then
    phone_awake_unlocked || true
    unsure_exit 20 "commande CAPTURE non prise en compte" "commande CAPTURE ($RID) non prise en compte après $t s : ${PHONE_MSG:-application pas au premier plan ou gelée} - rien n'a sans doute été filmé ; faire la demande affichée, puis refaire l'étape avec --suffix bis"
  fi
  if [ "$stale" -ge "$STALE_LIMIT" ]; then
    unsure_exit 20 "status.json figé (seq $seq_last)" "status.json FIGÉ depuis $stale lectures (seq $seq_last) alors que le téléphone répond : application gelée - téléphone verrouillé ou écran éteint ? DEMANDER à l'utilisateur de déverrouiller sans déplacer le téléphone ; la rafale $SET est sans doute interrompue (jeu partiel possible) : refaire l'étape avec --suffix bis"
  fi
  t=$((t + 1))
  if [ "$t" -ge "$LIMIT" ]; then
    if [ "$off" -gt 0 ]; then
      unsure_exit 20 "téléphone injoignable pendant la rafale" "téléphone injoignable par adb depuis ≈ $off lectures (état « ${pst:-absent} ») : la rafale a peut-être abouti sur le téléphone. DEMANDER de rebrancher le câble USB (sans bouger le téléphone) ; puis $0 --finish $RUN la vérifie"
    fi
    unsure_exit 1 "pas de résultat après $LIMIT s" "rafale $SET : pas de résultat après $LIMIT s (STOP : adb -s $SERIAL shell am start -n $PKG/.LabActivity -a $PKG.STOP --es req_id stop1)"
  fi
  sleep "${VQ_POLL:-1}"
done
# Rafale constatée : consignée TOUT DE SUITE (avant l'attente de lab-tx et le contrôle de l'émetteur).
mark captured "jeu $SET, req $RID"
PULL_STATE="en attente"
T1=$(date +%s)
write_run_json
if [ "$DRY" = 0 ]; then
  phone_status > "$RUN/status_end.json" || true
  # Horloges reliées (contrôle de l'émetteur) et horodatages capteur de la rafale (petit fichier).
  if [ "$PLAY" = 1 ] || { [ "$FF1H" = 1 ] && [ "$CADRAGE_G" = 0 ]; }; then
    clock_sample "$RUN/clock.json" || true
    if [ "$STORAGE" = external ]; then
      adb_s shell cat "$EXT_CAP/$SET/frames.jsonl" > "$RUN/phone_frames.jsonl" 2> /dev/null || true
    else
      adb_s exec-out run-as "$PKG" cat "files/captures/$SET/frames.jsonl" > "$RUN/phone_frames.jsonl" 2> /dev/null || true
    fi
  fi
  if [ "$W" -gt 1920 ]; then  # session 4K laissée ouverte : chauffe (CAPTURE_ANDROID.md §8)
    phone_cmd PREVIEW "p$RID" --es size 1920x1080 --es fps 30 \
      || echo "   (aperçu 1080p non confirmé : $PHONE_LINE)" >&2
  fi
fi
TXBAD=0
if [ "$FF1H" = 1 ] && [ "$CADRAGE_G" = 1 ]; then
  # Cadrage : seule l'échelle compte ; ni attente du journal ni contrôle de couverture (quelques secondes
  # gagnées par cadrage). L'émission a été vérifiée juste avant la capture.
  echo "   cadrage : émission $EM_ID vérifiée avant la capture ; couverture non contrôlée (sans objet pour un cadrage)"
elif [ "$FF1H" = 1 ]; then
  # Émission continue : même émission et émetteur vivant APRÈS la capture (sinon ÉCHEC, code 23), puis
  # portion du journal qui couvre la prise, extraite dès qu'elle est sur disque, et contrôle de couverture.
  rc=0
  EMLINE=$(py "$EMI" apres --session "$SESSION" --run "$RUN") || rc=$?
  echo "$EMLINE" | sed 's/^/   /'
  if [ "$rc" = 23 ]; then
    TXBAD=1 TXCHECK="ÉMISSION ROMPUE pendant la prise (emission_prise.json)"
    echo "   !!! L'ÉMISSION A ÉTÉ ROMPUE PENDANT LA PRISE (émetteur mort, relancé ou arrêté) : prise en ÉCHEC (point 1 du" \
         "critère de G) ; relancer une NOUVELLE émission déclarée (emission_demarrer), y refaire la prise (--suffix bis)" \
         "ET l'autre mode du critère de G (E1 ou E3) dans cette émission (ADR 0013, Rév. e)" >&2
  fi
  if [ -f "$RUN/tx_log.jsonl" ]; then
    rc2=0
    py "$ST" txcheck --txlog "$RUN/tx_log.jsonl" --frames "$RUN/phone_frames.jsonl" --clock "$RUN/clock.json" \
      --out "$RUN/tx_check.json" || rc2=$?
    [ "$TXBAD" = 1 ] || TXCHECK=$(sed -n 's/.*"verdict": *"\([^"]*\)".*/\1/p' "$RUN/tx_check.json" 2> /dev/null | head -1)
    case "$rc2" in
      1) TXBAD=1
         echo "   !!! L'ÉMETTEUR N'AFFICHAIT PAS PENDANT TOUTE LA PRISE ($TXCHECK, tx_check.json) : refaire la prise TANT QUE" \
              "L'UTILISATEUR EST LÀ (--suffix bis, après --finish)" >&2 ;;
      3) echo "   ! émetteur : couverture PARTIELLE (≤ 5 % de la prise, tx_check.json) : ALERTE, prise gardée" >&2 ;;
      2) [ "$rc" = 2 ] && echo "   ! journal de l'émission en retard : couverture INDÉTERMINÉE pour l'instant, contrôle refait par --finish" >&2 ;;
    esac
  fi
  if [ "$TXBAD" = 1 ] && [ "$rc" = 23 ]; then
    py - "$RUN/tx_check.json" "$TXCHECK" <<'EOF' || echo "   (tx_check.json : consignation impossible)" >&2
import json, os, sys
p = sys.argv[1]
d = json.load(open(p, encoding="utf-8")) if os.path.exists(p) else {"format": "vqlab-txcheck-1", "verdict": "INDÉTERMINÉ", "raisons": []}
d["verdict_lab_run"] = sys.argv[2]
d["a_refaire"] = True
json.dump(d, open(p, "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=1)
EOF
  fi
elif [ -n "$TXPID" ]; then
  echo "   rafale consignée (run.json, PULL_PENDING) ; attente de la fin de $TXNAME (au plus $(( TX_T0 + TX_SECONDS + ${VQ_TX_GRACE:-15} - $(date +%s) )) s)…"
  tx_wait_end
  [ "$TXRC" = 0 ] || echo "   $TXNAME : code $TXRC (voir $(basename "$TXOUT"))" >&2
  rc=0
  py "$ST" txcheck --txlog "$RUN/tx_log.jsonl" --frames "$RUN/phone_frames.jsonl" --clock "$RUN/clock.json" \
    --out "$RUN/tx_check.json" || rc=$?
  TXCHECK=$(sed -n 's/.*"verdict": *"\([^"]*\)".*/\1/p' "$RUN/tx_check.json" 2> /dev/null | head -1)
  case "$rc" in
    1) TXBAD=1
       if [ "$FF1_STEP" = 1 ]; then
         echo "   !!! L'ÉMETTEUR N'AFFICHAIT PAS PENDANT TOUTE LA RAFALE ($TXCHECK, tx_check.json) : refaire la rafale" \
              "TANT QUE L'UTILISATEUR EST LÀ, avec la MÊME commande et --suffix bis, après $0 --finish $RUN (garde-fou" \
              "des 8 Gio ; RECOMMANDÉ : la capture, même non couverte, peut se décoder) - $0 --discard $RUN seulement si" \
              "l'utilisateur ne peut pas attendre (CAPTURE PERDUE) ; « avance » insuffisante : --tx-margin 2 ; « cessé" \
              "d'afficher avant la fin » : voir vorqalux-tx.out (erreur ? arrêt ?), --tx-tail 8 si l'émetteur s'est arrêté seul" \
              "(un vorqalux-tx tué perd jusqu'à 64 Kio de journal, ≈ 7 s : NON COUVERT possible à tort)" >&2
       else
         echo "   !!! L'ÉMETTEUR N'AFFICHAIT PAS PENDANT TOUTE LA RAFALE ($TXCHECK, tx_check.json) : refaire l'étape" \
              "TANT QUE L'UTILISATEUR EST LÀ (--suffix bis ; « avance » insuffisante : --tx-margin 2 si lab-tx donne le signe" \
              "d'affichage, sinon --tx-delay 9 ; « arrêté avant la fin » : --tx-tail 8 ; $0 --discard $RUN libère le téléphone)" >&2
       fi ;;
    3) echo "   ! émetteur : couverture PARTIELLE (≤ 5 % de la rafale, tx_check.json) : ALERTE, étape gardée" >&2 ;;
    2) if [ "$FF1_STEP" = 1 ] && [ "$TXRC" != 0 ] && [ "$TX_KILLED" = 0 ]; then
         # vorqalux-tx sorti SEUL en erreur avant sa durée et couverture non établie : jamais « couvert ».
         TXBAD=1 TXCHECK="INDÉTERMINÉ, vorqalux-tx sorti en erreur (code $TXRC)"
         # Consigné AUSSI dans tx_check.json (lu par check_run.py : ÉCHEC, ni déchargement ni
         # suppression), pour que le statut de l'étape ne contredise pas le code de sortie 23.
         py - "$RUN/tx_check.json" "$TXCHECK" <<'EOF' || echo "   (tx_check.json : consignation impossible)" >&2
import json, sys
p = sys.argv[1]
d = json.load(open(p, encoding="utf-8"))
d["verdict_lab_run"] = sys.argv[2]
d["a_refaire"] = True
json.dump(d, open(p, "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=1)
EOF
         echo "   !!! vorqalux-tx est SORTI EN ERREUR (code $TXRC, vorqalux-tx.out) et sa couverture n'est pas établie" \
              "(tx_check.json → a_refaire ; l'étape sera en ÉCHEC au contrôle) : rafale à refaire TANT QUE" \
              "L'UTILISATEUR EST LÀ (--suffix bis, après --finish de $RUN, recommandé ; --discard : capture perdue)" >&2
       else
         echo "   ! émetteur : couverture INDÉTERMINÉE (horloges non reliées, journal incomplet : tx_check.json)" >&2
       fi ;;
  esac
fi
[ -n "$TXCHECK$TXWAIT_HOW" ] && write_run_json   # contrôle de l'émetteur ajouté à run.json
[ "$TXBAD" = 1 ] && mark tx_not_covered "$TXCHECK"
if [ "$DEFER" = 1 ]; then
  echo "== $STEP : capture faite en $((T1 - T0)) s ; jeu $SET sur le téléphone, rapatriement DIFFÉRÉ" \
       "(lab-run.sh --finish $RUN, ou --finish de la séance)"
  [ "$TXBAD" = 1 ] && exit 23
  exit 0
fi
# Étape non différée : rapatriement vérifié, suppression contrôlée et analyse tout de suite, par le
# même chemin que --finish (options de l'étape relues dans run.json).
FIN_CODES=$CODES FIN_NO_ANALYZE=0 FIN_MULTIRES=$MULTIRES FIN_ANARGS=()
finish_step "$RUN"
T2=$(date +%s)
echo "   durées : capture $((T1 - T0)) s, rapatriement + analyse $((T2 - T1)) s"
[ "$FIN_RC" = 0 ] && [ "$TXBAD" = 1 ] && FIN_RC=23
[ "$CADRAGE_G" = 1 ] && cadrage_g_end "$FIN_RC"
[ "$CADRAGE" = 1 ] && cadrage_end "$FIN_RC"
exit "$FIN_RC"
