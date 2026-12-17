#!/usr/bin/env bash
# Banc du récepteur FF1 sur le téléphone (ADR 0012 D6, lots L6, L8a et L8c : `vq_fast_bench`).
# RÉSERVÉ À L'ORCHESTRATEUR pour `run`, `soutenu` et `rapatrier` (téléphone branché par adb).
# Rapports : research/reports/FF1_L8a_banc_appareil.md (banc d'origine) et
# research/reports/FF1_banc_telephone_v2.md (option égaliseur, tenue soutenue, reprise, durées).
#
#   research/tools/ff1_bench_phone.sh prepare [--capture JEU --frames a..b] [--prep DOSSIER] [--no-build]
#       [--neighbor-eq]
#       SANS téléphone, à faire AVANT (et à REFAIRE après tout changement du récepteur : `run` et
#       `soutenu` refusent une préparation périmée) : compile vq_fast_bench pour Windows et pour
#       aarch64-linux-android (cargo ndk, API 26, pages de 16 Kio, exécutable PIE, -j 8, hors
#       ligne), contrôle l'ELF (type DYN, segments LOAD alignés sur 16 Kio, dépendances
#       libc/libm/libdl, aucune importation réseau), écrit l'extrait à pousser (≈ 26 images
#       ≈ 216 Mo) et la référence PC (`stages` sur l'extrait, détection complète ET suivi côte à
#       côte ; empreintes LDPC à 16 et 32 blocs ; `realtime` ×1 pour information).
#       --neighbor-eq : référence `stages` SANS et AVEC l'égaliseur à voisinage et ses variantes
#       (réglages complet, complet_egal, complet_egal_f32, complet_egal_k2, et de même pour
#       suivi_n2) ; `realtime` ×1 du PC sans et avec l'option. Exigée par `run --neighbor-eq`.
#       Dossier par défaut : D:/dev/VORQALUX/work/ff1/banc_v2/prep.
#
#   research/tools/ff1_bench_phone.sh verifier [--prep DOSSIER] [--neighbor-eq]
#       SANS téléphone : la préparation est-elle complète et à jour (sources du dépôt, binaire
#       tel que dans le manifeste, référence de l'égaliseur si --neighbor-eq) ? Code 0 ou 3.
#
#   research/tools/ff1_bench_phone.sh run [--prep DOSSIER] [--out DOSSIER] [--adb CHEMIN] [--dry-run]
#       [--thermal S] [--quick] [--allow-stale] [--neighbor-eq]
#       Banc court, téléphone branché : vérifie la préparation (sinon refus, code 3, sauf
#       --allow-stale), pousse le binaire et l'extrait dans /data/local/tmp/vqbench/, lance info,
#       realtime (×1 sans épinglage, ×1 avec l'allocation de D6 si au moins trois classes de
#       cœurs, ×1 avec 3 fils de front), stages (une passe par classe de cœur, détection complète
#       et suivi côte à côte), ldpc (par classe, 1 et 2 fils), ingest, (thermal si --thermal S),
#       rapatrie les sorties, arrête le banc, supprime /data/local/tmp/vqbench, VÉRIFIE la
#       suppression, compare au PC.
#       --neighbor-eq (lot L8c, § 8.2) : stages de chaque classe avec `--neighbor-eq les-deux`
#       (classe la plus rapide : `les-deux,oui:f32,oui:k2`) ; deux étapes realtime de plus à
#       cadence nominale avec l'option, 3 puis 4 fils de front (x1_f3_egal, x1_f4_egal) ;
#       empreintes de CHAQUE réglage comparées au PC ; identité arm64 de l'égaliseur jugée AU BIT
#       (empreintes des blocs et des états, itérations comprises : sur l'extrait F-r3 tous les
#       réglages décodent tous les blocs, l'empreinte de décodage seule ne distingue rien) :
#       code 4 si elle diffère ou n'est pas établie. Délai global porté à 420 s.
#       --out DOSSIER : dossier neuf ou vide (sinon refus, code 64), comme pour `soutenu`.
#       Chaque commande distante est bornée sur le téléphone (`timeout` de toybox,
#       STEP_TIMEOUT − 10 s) et côté PC (STEP_TIMEOUT, 180 s). --quick : une répétition, budgets
#       réduits ; --thermal S : charge soutenue S secondes en fin de banc, HORS délai global.
#
#   research/tools/ff1_bench_phone.sh soutenu [--prep D] [--out D] [--adb CHEMIN] [--dry-run]
#       [--allow-stale] [--plan P] [--balayage V] [--balayage-fils F] [--passe-s S]
#       [--balayage-s S] [--releve-s S] [--minutes M] [--detache]
#       Tenue dans la durée, téléphone branché : passes `realtime` enchaînées à cadence nominale
#       (plan P, défaut « 2:4,3:4,4:4,4e:4 » : 4 passes de 60 s avec 2 fils de front, puis 4
#       avec 3, puis 4 avec 4, puis 4 avec 4 fils ET l'égaliseur ; « e » = --neighbor-eq), puis
#       balayage de vitesses V (défaut « 1.25,1.5,2 » ; « aucun » pour s'en passer) pour chaque
#       nombre de fils F (défaut « 2,3,4 »), sans PUIS avec l'option, passes de 20 s. Un script
#       poussé sur le téléphone enchaîne les passes et fait les RELEVÉS toutes les --releve-s
#       secondes (30) et à la fin de chaque passe : état thermique et températures SKIN / BAT /
#       AP (dumpsys thermalservice), niveau, état de charge et source d'alimentation (branché ou
#       non) de dumpsys battery SANS les lignes d'historique, mémoire du processus (/proc),
#       fréquences courante, maximale permise et nominale de chaque groupe de cœurs (/sys). La
#       durée totale est ANNONCÉE avant de commencer ; --minutes M borne le plan (passes au-delà :
#       NOT RUN, code 6). Puis rapatriement, nettoyage vérifié, tableau final
#       (research/reports/data/ff1_L8_banc_S24/tableau.py, `tableau.md` dans le dossier de sortie).
#       Mise en veille : par passe, durée murale (`date`, horloge qui continue pendant la veille)
#       moins durée du rejeu (`replay_wall_s` + amorçage + vidange, mesurées par `Instant`, soit
#       CLOCK_MONOTONIC, arrêtée pendant la veille) : colonne « Hors rejeu » du tableau, marquée
#       « VEILLE ? » au-delà de 5 s (coût normal ≈ 1 à 2 s : chargement, écriture).
#       --detache : lance le plan puis rend la main (code 10) ; on peut alors débrancher le
#       câble (tenue sans la chauffe de la charge USB), rebrancher, et `rapatrier`. Le script du
#       téléphone efface lui-même le binaire et l'extrait à la fin de son plan. Le script ne peut
#       PAS empêcher la mise en veille sans réglage : garder l'écran allumé à la main.
#
#   research/tools/ff1_bench_phone.sh rapatrier --out DOSSIER [--adb CHEMIN] [--attente-max S] [--dry-run]
#       Reprise : après un `soutenu --detache`, une coupure de liaison, un arrêt forcé du PC ou un
#       nettoyage non vérifié. Attend la fin du plan si un `soutenu` tourne encore (au plus S
#       secondes, défaut : fin annoncée + 10 min), rapatrie les fichiers manquants (ceux déjà
#       présents, même taille, ne sont pas repris), nettoie et vérifie, puis fait la synthèse
#       (comparaison au PC pour `run`, tableau pour `soutenu`). Avec un DOSSIER neuf (sans
#       etat_banc.txt) : banc de provenance inconnue laissé sur le téléphone (« reliquat ») : il est
#       arrêté, ses sorties rapatriées, le dossier supprimé et la suppression vérifiée.
#
# ACC-02 (profilage avec la politique de production active : saut adaptatif des types hors de
# portée, dégradation, plafond LDPC 20 en retard) : extraits FF1-H nommés de la séance G.
#   research/tools/ff1_bench_phone.sh prepare --extrait NOM [--prep D] [--no-build]
#   research/tools/ff1_bench_phone.sh verifier --extrait NOM
#   research/tools/ff1_bench_phone.sh run --extrait NOM [--out D] [--adb CHEMIN] [--dry-run] [--court]
#       [--classes auto|toutes|cA,cB] [--chauffe S] [--allow-stale]
#   NOM : GC-E1 (3840 × 2160, images 100..220, 4 s, ≈ 995 Mo), GC-E3 (1920 × 1080, 300..900,
#   20 s, ≈ 1 244 Mo), GC-E5p (640 × 360, 300..1200, 30 s, ≈ 207 Mo) ; prises lues sous
#   VQB_CAPTURES (défaut : dossier « lab » voisin de « ff1 », celui des séances) ; préparation
#   dans banc_acc02/NOM, à côté de banc_v2 (--prep pour un autre dossier) ; --extrait vaut --saut.
#   prepare : référence PC `stages --markers suivi --skip-policy les-deux` (réglage du temps réel
#   suivi_n2 sans PUIS avec la politique de saut, une répétition, --no-preload au-delà de
#   500 Mo) et `realtime --single-pass` (une passe sans boucle, politique active puis coupée) ;
#   pas de référence LDPC synthétique ; tableau de la référence PC (tableau_saut.md).
#   run : vérifie la mémoire disponible du téléphone (MemAvailable ≥ extrait × 1,5 + 512 Mio,
#   le temps réel charge tout l'extrait), annonce la durée, puis : info, (--chauffe S : charge
#   de S secondes AVANT les mesures, pour un profil bridé), realtime une passe politique active
#   (réglages du produit : 2 fronts, saut, dégradation, plafond 20), realtime une passe
#   politique coupée (sauf --court), stages par classe de cœurs (de la plus rapide à la plus
#   lente ; défaut « auto » : toutes sauf la plus lente s'il y en a au moins trois, la plus
#   rapide seule avec --court ; « toutes » ; ou une liste) avec et sans saut, un fil épinglé,
#   une répétition ; délais par étape tirés de la durée de flux et du temps de la référence
#   PC ; rapatriement, nettoyage vérifié, comparaison au PC (mêmes empreintes de décodage par
#   réglage), tableau ACC-02 (tableau_saut.md : par classe et réglage, ms par seconde de flux,
#   parts front / LDPC / autres, états sautés, itérations ; temps réel une passe : tenu, perdus,
#   sautés, fils occupés). Sorties par défaut : banc_acc02/mesures/NOM/<horodatage>.
# ACC-02, collecteur multicapteur (`FastSession::fusion_timing`) sur l'appareil :
#   research/tools/ff1_bench_phone.sh prepare --multi [--prep D] [--no-build]
#   research/tools/ff1_bench_phone.sh verifier --multi
#   research/tools/ff1_bench_phone.sh run --multi [--out D] [--adb CHEMIN] [--dry-run] [--allow-stale]
#   prepare : compile l'exemple vq_ffi_multi_replay (crate vq-ffi, workspace principal) pour
#   aarch64-linux-android (cargo ndk, API 26, pages de 16 Kio, --locked ; répertoire cible
#   VQB_MULTI_TARGET_DIR, sinon CARGO_TARGET_DIR de tools/env.sh), contrôle l'ELF comme celui du
#   banc, écrit trois sources 720p de 600 images (prises de la séance G, sous VQB_CAPTURES :
#   GC-E4 images 0..600, GC-E5 0..600, GC-E4 600..1200 ; ≈ 553 Mo chacune), dans banc_acc02/multi.
#   Empreinte des sources : contenu des fichiers de crates/, apps/, Cargo.toml et Cargo.lock
#   (indépendante des commits). Pas de référence PC ici : celle du 2026-12-11 (mêmes sources, même exemple)
#   est research/reports/data/accel_20261211/collecteur.txt.
#   run : pousse l'exemple SOUS LE NOM vq_fast_bench (arrêt, nettoyage et vérification par nom
#   s'appliquent tels quels) et les trois sources, puis rejoue 1, 2 puis 3 sources (ordre
#   entrelacé à 2 et 3, comme sur PC ; une passe chacune, sans cadence), rapatrie, nettoie et
#   vérifie, et résume (resume_multi.txt : statut, durée, états, chronométrage du collecteur).
# VQB_JOBS : fils de compilation de prepare (défaut 8).
#
# Garanties : aucun réglage du téléphone n'est modifié (ni settings, ni setprop, ni svc, ni
# racine), rien n'est installé ; seules sont lues `dumpsys battery`, `dumpsys thermalservice`,
# /proc et /sys ; tout est poussé dans /data/local/tmp/vqbench. `run` et `soutenu` REFUSENT
# (code 3, rien poussé) si ce dossier existe déjà sur le téléphone (banc précédent, peut-être en
# cours) : `rapatrier` d'abord. Un piège (trap) NETTOIE le téléphone à TOUTE sortie (erreur,
# Ctrl-C, signal) : les signaux suivants sont alors IGNORÉS ; arrêt d'abord (fichier STOP, script
# du soutenu par son numéro vérifié, banc par son NOM : `pkill vq_fast_bench`, jamais `pkill -f`,
# qui viserait aussi le shell distant porteur de la commande), rapatriement BORNÉ (60 s,
# VQB_PULL_MAX_S) de ce qui peut l'être, suppression dans une commande SÉPARÉE, vérification de
# l'absence du dossier et de tout processus du banc. Seul un arrêt sans piège (SIGKILL, arrêt
# forcé de l'arbre de processus sous Windows) laisse le dossier : `rapatrier --out` du même
# dossier (le journal n'a alors pas de ligne finale « == FIN DU BANC »). Seule exception voulue :
# après un `soutenu --detache` réussi, le dossier reste jusqu'au `rapatrier`.
# Le numéro de série est masqué dans toutes les sorties et le journal, et cherché à la fin.
# --adb CHEMIN : autre adb (faux adb de test : crates/fast/devbench/tests/fake_adb.sh) ;
# --dry-run : affiche les commandes sans rien exécuter ni toucher à adb, n'écrit rien dans un
# dossier de banc existant (classes de cœurs HYPOTHÉTIQUES) ; --allow-stale : accepte une
# préparation périmée (chiffres d'un autre récepteur).
# DURÉE : `run --neighbor-eq` et `soutenu` dépassent 10 min dans le pire cas : les lancer EN
# ARRIÈRE-PLAN depuis un outil qui coupe les commandes au premier plan.
#
# Codes de retour :
#   0  terminé ; pour `run` : même décodage que le PC sur chaque classe et chaque réglage,
#      épinglage effectif partout ;
#   1  une étape ou une passe a échoué, ou le script du téléphone s'est arrêté avant la fin
#      (résultats partiels rapatriés si possible, nettoyage VÉRIFIÉ) ;
#   3  prérequis absent (aucun appareil, plusieurs appareils, ABI non arm64, place insuffisante,
#      préparation absente, incomplète ou PÉRIMÉE, banc précédent présent sur le téléphone) :
#      rien n'a été poussé ;
#   4  `run` : décodage différent du PC, empreinte non comparée (référence absente), réglage
#      avec l'égaliseur (_egal) non identique AU BIT au PC, ou calcul non reproductible entre
#      répétitions (`stages`, code 4) ; prioritaire sur 1 ;
#   5  nettoyage du téléphone tenté mais NON VÉRIFIÉ (liaison perdue, dossier ou processus du
#      banc subsistant) : rebrancher puis `rapatrier --out DOSSIER` ;
#   6  partiel : délai global de `run` atteint, ou plan du `soutenu` borné par --minutes ; le
#      reste est concordant ;
#   7  `run` : épinglage demandé mais NON EFFECTIF sur au moins une étape ;
#   9  numéro de série retrouvé dans les sorties (à ne pas diffuser) ;
#  10  `soutenu --detache` : plan lancé sur le téléphone, rien n'est encore rapatrié ;
#  64  usage ; 130 interruption (Ctrl-C, signal), nettoyage vérifié (sinon 5).
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/../.." && pwd)"
DEV=/data/local/tmp/vqbench
# Répertoire cible du banc (VQ_BENCH_TARGET_DIR : autre répertoire, par exemple pour un essai
# sur une copie du dépôt).
TARGET_DIR="${VQ_BENCH_TARGET_DIR:-D:/dev/VORQALUX/.target/ff1-devbench}"
BASE=D:/dev/VORQALUX/work/ff1/banc_v2
prep=$BASE/prep
# ACC-02 : préparations et mesures à côté de banc_v2 ; prises de la séance G sous VQB_CAPTURES.
ACC02="${BASE%/*}/banc_acc02"
CAPTURES="${VQB_CAPTURES:-${BASE%/ff1/*}/lab}"
JOBS="${VQB_JOBS:-8}"
prep_set=0
saut=0
extrait_nom=""
classes_opt=auto
chauffe=0
court=0
multi=0
out=""
adb_bin=""
dry=0
quick=0
thermal=0
build=1
stale_ok=0
capture=""
frames=""
neq=0
plan_spec="2:4,3:4,4:4,4e:4"
sweep_spec="1.25,1.5,2"
sweep_fils="2,3,4"
passe_s=60
sweep_s=20
releve_s=30
minutes=0
detache=0
attente_max=""

usage() { sed -n '2,/^set -uo pipefail/p' "$0"; }

cmd="${1:-}"
[ $# -gt 0 ] && shift
need_arg() { [ $# -ge 2 ] || { echo "option $1 : valeur exigée" >&2; exit 64; }; }
while [ $# -gt 0 ]; do
  case "$1" in
    --prep) need_arg "$@"; prep="$2"; prep_set=1; shift 2 ;;
    --saut) saut=1; shift ;;
    --extrait) need_arg "$@"; extrait_nom="$2"; saut=1; shift 2 ;;
    --classes) need_arg "$@"; classes_opt="$2"; shift 2 ;;
    --chauffe) need_arg "$@"; chauffe="$2"; shift 2 ;;
    --court) court=1; shift ;;
    --multi) multi=1; shift ;;
    --out) need_arg "$@"; out="$2"; shift 2 ;;
    --adb) need_arg "$@"; adb_bin="$2"; shift 2 ;;
    --dry-run) dry=1; shift ;;
    --quick) quick=1; shift ;;
    --thermal) need_arg "$@"; thermal="$2"; shift 2 ;;
    --no-build) build=0; shift ;;
    --allow-stale) stale_ok=1; shift ;;
    --capture) need_arg "$@"; capture="$2"; shift 2 ;;
    --frames) need_arg "$@"; frames="$2"; shift 2 ;;
    --neighbor-eq) neq=1; shift ;;
    --plan) need_arg "$@"; plan_spec="$2"; shift 2 ;;
    --balayage) need_arg "$@"; sweep_spec="$2"; shift 2 ;;
    --balayage-fils) need_arg "$@"; sweep_fils="$2"; shift 2 ;;
    --passe-s) need_arg "$@"; passe_s="$2"; shift 2 ;;
    --balayage-s) need_arg "$@"; sweep_s="$2"; shift 2 ;;
    --releve-s) need_arg "$@"; releve_s="$2"; shift 2 ;;
    --minutes) need_arg "$@"; minutes="$2"; shift 2 ;;
    --detache) detache=1; shift ;;
    --attente-max) need_arg "$@"; attente_max="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
entier() { case "$2" in ''|*[!0-9]*) echo "$1 : entier attendu (« $2 »)" >&2; exit 64 ;; esac; }
entier --thermal "$thermal"; entier --passe-s "$passe_s"; entier --balayage-s "$sweep_s"
entier --releve-s "$releve_s"; entier --minutes "$minutes"; entier --chauffe "$chauffe"
case "$JOBS" in ''|*[!0-9]*|0) echo "VQB_JOBS : entier positif attendu (« $JOBS »)" >&2; exit 64 ;; esac
# Extraits nommés d'ACC-02 : prise (relative à VQB_CAPTURES) et plage d'images.
preset() {
  case "$1" in
    GC-E1) echo "seanceG-20261206/GC-E1/capture/s1_GC-E1_223942 100..220" ;;
    GC-E3) echo "seanceG-20261206/GC-E3/capture/s1_GC-E3_224903 300..900" ;;
    GC-E5p) echo "seanceG-20261206/GC-E5p/capture/s1_GC-E5p_225226 300..1200" ;;
    *) return 1 ;;
  esac
}
if [ -n "$extrait_nom" ]; then
  pr=$(preset "$extrait_nom") || { echo "--extrait « $extrait_nom » : GC-E1, GC-E3 ou GC-E5p" >&2; exit 64; }
  [ "$prep_set" = 1 ] || prep="$ACC02/$extrait_nom"
  # Prise et plage : seulement pour créer l'extrait (prepare, extrait absent).
  if [ "$cmd" = prepare ] && [ -z "$capture" ] && [ ! -f "$prep/extrait/meta.json" ]; then
    capture="$CAPTURES/${pr%% *}"; frames="${pr##* }"
  fi
fi
if [ "$multi" = 1 ]; then
  [ "$saut" = 0 ] && [ "$neq" = 0 ] || { echo "--multi exclut --extrait, --saut et --neighbor-eq" >&2; exit 64; }
  [ "$prep_set" = 1 ] || prep="$ACC02/multi"
fi
case "$classes_opt" in auto|toutes) ;; *)
  [[ "$classes_opt" =~ ^c[0-9]+(,c[0-9]+)*$ ]] || { echo "--classes : auto, toutes ou une liste cA,cB" >&2; exit 64; } ;;
esac
[ -z "$attente_max" ] || entier --attente-max "$attente_max"
[ "$releve_s" -ge 1 ] || { echo "--releve-s : au moins 1" >&2; exit 64; }

host_bin="$prep/bin/vq_fast_bench.exe"
android_bin="$prep/bin/vq_fast_bench"
excerpt="$prep/extrait"
ref="$prep/reference_pc/stages_pc.json"
# Réglages de l'égaliseur : sur chaque classe, et (variantes moins chères) sur la plus rapide.
EQ_CLASS="les-deux"
EQ_FAST="les-deux,oui:f32,oui:k2"

py() { PYTHONIOENCODING=utf-8 python -I -X utf8 "$@"; }

# Dossiers (relatifs au dépôt) des crates du graphe NORMAL d'un paquet : le paquet et ses
# dépendances par chemin, de proche en proche ([dependencies], [build-dependencies],
# [target.*.dependencies]), lues dans les Cargo.toml (tomllib ; ni cargo ni réseau). Une crate
# ajoutée au graphe (vq-frame à MIG-2, vq-ff1 à MIG-4, vq-p0 à MIG-5…) entre d'elle-même dans
# l'empreinte. Échec (code non nul, rien sur la sortie) si une dépendance passe par le
# workspace (`workspace = true`), forme que ce calcul ne suit pas.
crates_du_paquet() {
  (cd "$depot" && py - "$1" <<'PY'
import pathlib
import sys
import tomllib

racine = pathlib.Path.cwd().resolve()
vus, pile = set(), [(racine / sys.argv[1]).resolve()]
while pile:
    d = pile.pop()
    if d in vus:
        continue
    vus.add(d)
    with open(d / "Cargo.toml", "rb") as f:
        m = tomllib.load(f)
    tables = [m.get("dependencies", {}), m.get("build-dependencies", {})]
    tables += [t.get("dependencies", {}) for t in m.get("target", {}).values()]
    for t in tables:
        for nom, spec in t.items():
            if isinstance(spec, dict) and spec.get("workspace"):
                sys.exit(f"dépendance {nom} de {d.name} héritée du workspace : non suivie")
            if isinstance(spec, dict) and "path" in spec:
                pile.append((d / spec["path"]).resolve())
# Fins de ligne LF même sous Windows (sinon chaque dossier finirait par un retour chariot).
sys.stdout.reconfigure(newline="\n")
for d in sorted(vus):
    print(d.relative_to(racine).as_posix())
PY
  ) | tr -d '\r'
}

# Empreinte des sources compilées (16 hex) : sources (src/**/*.rs) et manifestes de toutes les
# crates du graphe du banc (crates/fast/devbench), et Cargo.lock du dépôt (versions des
# dépendances). Graphe illisible : code non nul et rien sur la sortie (préparation refusée ou
# déclarée périmée).
sources_fp() {
  local dirs d liste h
  dirs=$(crates_du_paquet crates/fast/devbench) && [ -n "$dirs" ] \
    || { echo "ÉCHEC : graphe des crates du banc illisible (Cargo.toml)" >&2; return 1; }
  liste=$(cd "$depot" && { for d in $dirs; do
       find "$d/src" -type f -name '*.rs' || exit 1; echo "$d/Cargo.toml"; done
     echo Cargo.lock; } | sort) \
    || { echo "ÉCHEC : sources du banc introuvables" >&2; return 1; }
  # Rien sur la sortie en cas d'échec (fichier absent) : jamais d'empreinte partielle.
  h=$(cd "$depot" && printf '%s\n' "$liste" | xargs sha256sum | sha256sum | cut -c1-16) \
    || { echo "ÉCHEC : empreinte des sources du banc incalculable" >&2; return 1; }
  echo "$h"
}

# ---------------------------------------------------------------------------------------------
# prepare : sans téléphone.
# ---------------------------------------------------------------------------------------------
# Contrôle d'un exécutable Android (type DYN, PIE et linker64, segments LOAD alignés sur 16 Kio,
# pas de TEXTREL, dépendances libc/libm/libdl, aucune importation réseau). $1 : binaire
# dépouillé ; $2 : binaire complet (taille seulement). Rend 0 si tout est conforme.
elf_check() {
  local f="$1" full="$2"
  local ndk_bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin"
  local readelf="$ndk_bin/llvm-readelf.exe" nm="$ndk_bin/llvm-nm.exe"
  local status=0
  local type; type=$("$readelf" -hW "$f" | awk -F: '/Type:/{gsub(/^ +/,"",$2); print $2}')
  echo "type : $type"
  case "$type" in DYN*) echo "  type DYN : OK" ;;
    *) echo "ÉCHEC : type ELF $type (DYN attendu)" >&2; status=1 ;; esac
  if "$readelf" -dW "$f" | grep -q 'FLAGS_1.*PIE' \
     && "$readelf" -lW "$f" | grep -q 'interpreter: /system/bin/linker64'; then
    echo "  exécutable PIE (FLAGS_1 PIE, interpréteur /system/bin/linker64) : OK"
  else
    echo "ÉCHEC : drapeau PIE ou interpréteur linker64 absent" >&2; status=1
  fi
  "$readelf" -lW "$f" | awk '$1=="LOAD"{print "  " $0}'
  local bad; bad=$("$readelf" -lW "$f" | awk '$1=="LOAD"{a=strtonum($NF); if (a < 16384) print a}')
  if [ -n "$bad" ]; then echo "ÉCHEC : segment LOAD aligné sous 16 Kio" >&2; status=1; else echo "  alignement des segments LOAD ≥ 16 Kio : OK"; fi
  if "$readelf" -lW "$f" | awk '$1=="TLS"' | grep -q .; then
    echo "  segment TLS présent (bionic exige un alignement ≥ 64 octets) :"; "$readelf" -lW "$f" | awk '$1=="TLS"{print "  " $0}'
  else
    echo "  aucun segment TLS"
  fi
  if "$readelf" -dW "$f" | grep -q TEXTREL; then echo "ÉCHEC : relocations de texte (TEXTREL)" >&2; status=1; else echo "  aucune TEXTREL : OK"; fi
  echo "dépendances dynamiques :"
  "$readelf" -dW "$f" | awk '/NEEDED/{print "  " $NF}'
  local extra; extra=$("$readelf" -dW "$f" | awk '/NEEDED/{print $NF}' | tr -d '[]' \
    | grep -vE '^(libc|libm|libdl)\.so$' || true)
  if [ -n "$extra" ]; then echo "ÉCHEC : dépendances hors libc/libm/libdl : $extra" >&2; status=1; else echo "  limitées à libc, libm, libdl : OK"; fi
  local net; net=$("$nm" -D --undefined-only "$f" | awk '{print $NF}' \
    | grep -E '^(socket|connect|bind|listen|accept4?|getaddrinfo|gethostbyname|sendto|recvfrom|sendmsg|recvmsg)(@.*)?$' || true)
  if [ -n "$net" ]; then echo "ÉCHEC : importations réseau : $net" >&2; status=1; else echo "  importations réseau : aucune"; fi
  echo "taille : $(wc -c < "$f") octets (dépouillé), $(wc -c < "$full") octets (complet)"
  return "$status"
}

# Empreinte des sources de l'exemple multicapteur (16 hex) : contenu des fichiers suivis ou
# non ignorés de crates/, apps/, Cargo.toml et Cargo.lock (indépendante des commits).
multi_fp() {
  (cd "$depot" && git ls-files -c -o --exclude-standard -- crates apps Cargo.toml Cargo.lock | sort -u \
    | while IFS= read -r f; do if [ -f "$f" ]; then sha256sum "$f"; fi; done) | sha256sum | cut -c1-16
}

# Sources du collecteur (nom, prise relative à VQB_CAPTURES, plage).
MULTI_SOURCES="e4a:seanceG-20261206/GC-E4/capture/s1_GC-E4_223710:0..600 e5:seanceG-20261206/GC-E5/capture/s1_GC-E5_225601:0..600 e4b:seanceG-20261206/GC-E4/capture/s1_GC-E4_223710:600..1200"

do_prepare_multi() {
  set -e
  # shellcheck disable=SC1091
  source "$depot/tools/env.sh"
  local mt="${VQB_MULTI_TARGET_DIR:-$CARGO_TARGET_DIR}" fp; fp=$(multi_fp)
  local mbin="$prep/bin/vq_ffi_multi_replay" full="$mt/aarch64-linux-android/release/examples/vq_ffi_multi_replay"
  mkdir -p "$prep/bin" "$prep/sources"
  if [ "$build" = 1 ]; then
    echo "== compilation de vq_ffi_multi_replay pour aarch64-linux-android (cargo ndk, API 26, pages de 16 Kio, -j $JOBS, --locked ; sources $fp) =="
    (cd "$depot" && \
      CARGO_TARGET_DIR="$mt" \
      CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384" \
      cargo ndk -t arm64-v8a --platform 26 build --release --offline --locked -j "$JOBS" -p vq-ffi --example vq_ffi_multi_replay)
  fi
  local ndk_bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin"
  "$ndk_bin/llvm-strip.exe" --strip-debug -o "$mbin" "$full"
  echo "== contrôle de l'ELF Android (vq_ffi_multi_replay) =="
  elf_check "$mbin" "$full" || exit 1
  # Extraits : outil `excerpt` du banc (binaire Windows du répertoire cible du banc).
  local xb="$TARGET_DIR/release/vq_fast_bench.exe" it nom cap fr
  for it in $MULTI_SOURCES; do
    nom="${it%%:*}"; cap="${it#*:}"; fr="${cap##*:}"; cap="${cap%:*}"
    if [ ! -f "$prep/sources/$nom/meta.json" ]; then
      [ -x "$xb" ] || { echo "$xb absent : compiler d'abord le banc (prepare --extrait GC-E5p)" >&2; exit 3; }
      echo "== source $nom : images $fr de $(basename "$cap") =="
      "$xb" excerpt --capture "$CAPTURES/$cap" --frames "$fr" --out "$prep/sources/$nom"
    fi
  done
  {
    echo "sources $fp"
    echo "commit $(git -C "$depot" rev-parse --short HEAD 2>/dev/null || echo inconnu) (pour information ; l'empreinte des sources fait foi)"
    echo "mode multi"
    (cd "$prep" && sha256sum bin/vq_ffi_multi_replay)
    for it in $MULTI_SOURCES; do
      nom="${it%%:*}"
      (cd "$prep" && sha256sum "sources/$nom/meta.json" "sources/$nom/frames.jsonl")
      echo "source $nom ${it#*:} luma.raw $(wc -c < "$prep/sources/$nom/luma.raw") octets"
    done
  } > "$prep/manifeste.txt"
  cat "$prep/manifeste.txt"
  echo "préparation terminée : $prep"
}

# Préparation de `run --multi` complète et à jour ? (0, ou 3 avec un message)
check_prep_multi() {
  local f nom it
  [ -f "$prep/bin/vq_ffi_multi_replay" ] && [ -f "$prep/manifeste.txt" ] \
    || { log "prérequis absent dans $prep (lancer d'abord : research/tools/ff1_bench_phone.sh prepare --multi)"; return 3; }
  grep -qx "mode multi" "$prep/manifeste.txt" || { log "$prep n'est pas une préparation --multi"; return 3; }
  for it in $MULTI_SOURCES; do
    nom="${it%%:*}"
    for f in meta.json frames.jsonl luma.raw; do
      [ -f "$prep/sources/$nom/$f" ] || { log "prérequis absent : $prep/sources/$nom/$f (prepare --multi)"; return 3; }
    done
  done
  local now; now=$(sha256sum "$prep/bin/vq_ffi_multi_replay" | cut -c1-64)
  if [ "$now" != "$(awk '{f=$2; sub(/^\*/,"",f)} f=="bin/vq_ffi_multi_replay"{print $1}' "$prep/manifeste.txt")" ]; then
    log "préparation INCOHÉRENTE : bin/vq_ffi_multi_replay ne correspond pas au manifeste ; relancer prepare --multi"; return 3
  fi
  local fp_now fp_prep; fp_now=$(multi_fp); fp_prep=$(awk '$1=="sources"{print $2}' "$prep/manifeste.txt")
  if [ "$fp_now" != "$fp_prep" ]; then
    if [ "$stale_ok" = 1 ]; then log "ATTENTION : préparation --multi PÉRIMÉE (sources $fp_prep, dépôt $fp_now) acceptée par --allow-stale"
    else log "préparation --multi PÉRIMÉE : sources $fp_prep, dépôt $fp_now ; relancer prepare --multi (ou --allow-stale)"; return 3; fi
  else
    log "préparation --multi à jour (sources $fp_now) : $prep"
  fi
  return 0
}

do_prepare() {
  if [ "$multi" = 1 ]; then do_prepare_multi; return; fi
  set -e
  # shellcheck disable=SC1091
  source "$depot/tools/env.sh"
  export CARGO_TARGET_DIR="$TARGET_DIR"
  mkdir -p "$prep/bin" "$prep/reference_pc"
  local fp; fp=$(sources_fp)
  export VQ_BENCH_SOURCES="$fp"
  lock="$depot/crates/fast/devbench/Cargo.lock"
  made_lock=0
  # Le Cargo.lock copié (non versionné) est retiré même si la compilation échoue.
  trap 'if [ "$made_lock" = 1 ]; then rm -f "$lock"; fi' EXIT
  if [ "$build" = 1 ]; then
    if [ ! -e "$lock" ]; then cp "$depot/Cargo.lock" "$lock"; made_lock=1; fi
    echo "== compilation Windows (release, hors ligne, -j $JOBS ; sources $fp) =="
    (cd "$depot/crates/fast/devbench" && cargo build --release --offline -j "$JOBS")
    echo "== compilation aarch64-linux-android (cargo ndk, API 26, pages de 16 Kio, -j $JOBS) =="
    local page="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
    (cd "$depot/crates/fast/devbench" && \
      CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="$page" \
      cargo ndk -t arm64-v8a --platform 26 build --release --offline -j "$JOBS")
    if [ "$made_lock" = 1 ]; then rm -f "$lock"; made_lock=0; fi
  fi
  cp "$TARGET_DIR/release/vq_fast_bench.exe" "$host_bin"
  local ndk_bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin"
  local readelf="$ndk_bin/llvm-readelf.exe" nm="$ndk_bin/llvm-nm.exe" strip="$ndk_bin/llvm-strip.exe"
  # Copie dépouillée des informations de débogage (poussée sur le téléphone) ; le binaire
  # complet (tables de lignes) reste dans le répertoire cible.
  "$strip" --strip-debug -o "$android_bin" "$TARGET_DIR/aarch64-linux-android/release/vq_fast_bench"
  # Les deux binaires portent l'empreinte des sources avec laquelle ils ont été compilés
  # (VQ_BENCH_SOURCES, lue par option_env! dans main.rs) : elle doit être celle du dépôt, sans
  # quoi (--no-build, répertoire cible partagé compilé depuis un autre arbre) le manifeste
  # mentirait.
  local b
  for b in "$host_bin" "$android_bin"; do
    if ! grep -aqF "$fp" "$b"; then
      echo "ÉCHEC : $(basename "$b") ne porte pas l'empreinte des sources du dépôt ($fp) : compilé depuis d'autres sources ; relancer prepare sans --no-build" >&2
      exit 1
    fi
  done
  echo "empreinte des sources $fp portée par les deux binaires : OK"
  echo "== contrôle de l'ELF Android =="
  elf_check "$android_bin" "$TARGET_DIR/aarch64-linux-android/release/vq_fast_bench" || exit 1

  if [ -n "$capture" ]; then
    [ -n "$frames" ] || { echo "--capture exige --frames a..b" >&2; exit 64; }
    [ ! -e "$excerpt" ] || { echo "$excerpt existe déjà : le supprimer d'abord" >&2; exit 64; }
    echo "== extrait $frames de $(basename "$capture") =="
    "$host_bin" excerpt --capture "$capture" --frames "$frames" --out "$excerpt"
    printf 'jeu source : %s, images %s\n' "$(basename "$capture")" "$frames" > "$prep/extrait_source.txt"
  fi
  [ -f "$excerpt/meta.json" ] || { echo "extrait absent ($excerpt) : --capture JEU --frames a..b" >&2; exit 3; }
  rm -f "$prep"/reference_pc/*.json "$prep"/reference_pc/*.txt "$prep"/reference_pc/*.md
  if [ "$saut" = 1 ]; then
    prepare_saut_reference
    return
  fi
  local eqarg=() eqtxt="sans l'égaliseur"
  if [ "$neq" = 1 ]; then eqarg=(--neighbor-eq "$EQ_FAST"); eqtxt="sans et avec l'égaliseur ($EQ_FAST)"; fi
  echo "== référence PC : stages sur l'extrait (Windows, sans épinglage ; complet et suivi côte à côte ; $eqtxt) =="
  "$host_bin" stages --capture "$excerpt" --repeat 3 "${eqarg[@]}" --out "$prep/reference_pc" --label pc
  echo "== référence PC : empreintes LDPC (1 fil, 32 et 16 blocs, codes 0 à 3) =="
  "$host_bin" ldpc --threads 1 --blocks 32 --passes 1 --out "$prep/reference_pc" --label pc
  "$host_bin" ldpc --threads 1 --blocks 16 --passes 1 --out "$prep/reference_pc" --label pc16
  echo "== PC, pour information : realtime ×1 (10 s, sans épinglage) =="
  "$host_bin" realtime --capture "$excerpt" --seconds 10 --out "$prep/reference_pc" --label pc || true
  if [ "$neq" = 1 ]; then
    echo "== PC, pour information : realtime ×1 avec l'égaliseur (10 s, 3 fils de front) =="
    "$host_bin" realtime --capture "$excerpt" --seconds 10 --front-threads 3 --out "$prep/reference_pc" --label pc_f3 || true
    "$host_bin" realtime --capture "$excerpt" --seconds 10 --front-threads 3 --neighbor-eq --out "$prep/reference_pc" --label pc_f3_egal || true
  fi
  {
    echo "sources $fp"
    echo "commit $(git -C "$depot" rev-parse --short HEAD 2>/dev/null || echo inconnu) (pour information ; l'empreinte des sources fait foi)"
    (cd "$prep" && sha256sum bin/vq_fast_bench bin/vq_fast_bench.exe extrait/meta.json extrait/frames.jsonl)
    echo "luma.raw $(wc -c < "$excerpt/luma.raw") octets"
    [ -f "$prep/extrait_source.txt" ] && cat "$prep/extrait_source.txt"
    echo "egaliseur $([ "$neq" = 1 ] && echo oui || echo non)"
    echo "reglages_reference $(ref_settings "$ref" | tr '\n' ' ')"
  } > "$prep/manifeste.txt"
  cat "$prep/manifeste.txt"
  echo "préparation terminée : $prep"
}

# Extrait de plus de 500 Mo : `stages --no-preload` (images relues à chaque passage, lecture
# exclue des étages) ; le temps réel charge toujours tout l'extrait.
preload_arg() {
  if [ "$(wc -c < "$excerpt/luma.raw")" -gt 524288000 ]; then echo "--no-preload"; fi
}

# Répétitions de `stages` en ACC-02 selon la longueur de l'extrait (mêmes sur le PC et le
# téléphone) : 3 jusqu'à 150 images (5 s), 2 jusqu'à 360 (12 s), 1 au-delà.
saut_repeat() {
  local n; n=$(grep -c . "$excerpt/frames.jsonl")
  if [ "$n" -le 150 ]; then echo 3; elif [ "$n" -le 360 ]; then echo 2; else echo 1; fi
}

# Référence PC d'ACC-02 (politique de saut) et manifeste ; appelée par do_prepare.
prepare_saut_reference() {
  local np rp; np=$(preload_arg); rp=$(saut_repeat)
  echo "== référence PC (ACC-02) : stages, réglage du temps réel suivi_n2 sans PUIS avec la politique de saut, $rp répétition(s)${np:+, $np} =="
  "$host_bin" stages --capture "$excerpt" --markers suivi --skip-policy les-deux --repeat "$rp" $np \
    --out "$prep/reference_pc" --label pc
  echo "== référence PC (ACC-02) : realtime une passe, politique active (réglages du produit) =="
  "$host_bin" realtime --capture "$excerpt" --single-pass --out "$prep/reference_pc" --label pc_une_passe || true
  echo "== référence PC (ACC-02) : realtime une passe, politique coupée =="
  "$host_bin" realtime --capture "$excerpt" --single-pass --no-skip-policy --out "$prep/reference_pc" --label pc_une_passe_sans_saut || true
  local flux_s pc_s
  flux_s=$(json_get "$ref" parametres.duree_flux_s)
  pc_s=$(json_get "$ref" duree_mesure_s)
  {
    echo "sources $fp"
    echo "commit $(git -C "$depot" rev-parse --short HEAD 2>/dev/null || echo inconnu) (pour information ; l'empreinte des sources fait foi)"
    (cd "$prep" && sha256sum bin/vq_fast_bench bin/vq_fast_bench.exe extrait/meta.json extrait/frames.jsonl)
    echo "luma.raw $(wc -c < "$excerpt/luma.raw") octets"
    [ -f "$prep/extrait_source.txt" ] && cat "$prep/extrait_source.txt"
    echo "egaliseur non"
    echo "mode saut"
    echo "extrait_nom ${extrait_nom:-$(basename "$prep")}"
    echo "duree_flux_s $flux_s"
    echo "duree_stages_pc_s $pc_s"
    echo "repetitions_stages $rp"
    echo "reglages_reference $(ref_settings "$ref" | tr '\n' ' ')"
  } > "$prep/manifeste.txt"
  cat "$prep/manifeste.txt"
  tableau_saut "" "$prep/reference_pc" > "$prep/reference_pc/tableau_saut.md" || true
  cat "$prep/reference_pc/tableau_saut.md"
  echo "préparation terminée : $prep"
}

# Valeur d'un champ (chemin a.b.c) d'un JSON ; vide si absent.
json_get() {
  py - "$1" "$2" <<'EOF'
import json, sys
sys.stdout.reconfigure(newline=chr(10))
try:
    v = json.load(open(sys.argv[1], encoding="utf-8"))
    for k in sys.argv[2].split("."):
        v = v[k]
    print(v)
except Exception:
    pass
EOF
}

# Tableau ACC-02 (Markdown) : sorties du téléphone ($1, vide : aucune) et référence PC ($2).
tableau_saut() {
  py - "$1" "$2" <<'EOF'
import glob, json, os, sys
sys.stdout.reconfigure(newline=chr(10))
dev, refdir = sys.argv[1], sys.argv[2]
def load(p):
    try:
        return json.load(open(p, encoding="utf-8"))
    except Exception:
        return None
src = [("PC", p) for p in sorted(glob.glob(os.path.join(refdir, "stages_*.json")))]
if dev:
    src += [("téléphone", p) for p in sorted(glob.glob(os.path.join(dev, "stages_*.json")))]
print("## Coût par étage, un fil (stages ; MESURE, ms de calcul par seconde de flux)\n")
print("| Machine | Classe | Cœurs | Réglage | Total ms/s | Front (6 étages) | dont optique | LDPC | Autres | États sautés | Itérations LDPC | Blocs décodés / affichés | Empreinte |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
for m, p in src:
    j = load(p)
    if not j:
        continue
    lab = os.path.basename(p)[7:-5]
    aff = j.get("affinite") or {}
    cores = aff.get("coeurs") or "-"
    for r in j.get("reglages", []):
        f = r.get("par_seconde_de_flux")
        if not f:
            continue
        sk = sum(t.get("etats_sautes", 0) for t in (r.get("par_type") or {}).values())
        it = sum(t.get("iterations_ldpc", 0) for t in (r.get("par_type") or {}).values())
        d = r.get("decodage") or {}
        pct = lambda x: f"{100 * x:.1f} %"
        print(f"| {m} | {lab} | {cores} | {r['nom']} | {f['total_ms_par_s']:.1f} | {pct(f['part_front'])} | {pct(f['part_front_optique'])} | "
              f"{pct(f['part_ldpc'])} | {pct(f['part_autres'])} | {sk} | {it} | {d.get('blocs_decodes', '-')} / {d.get('blocs_affiches', '-')} | "
              f"{(d.get('empreinte_decodage') or '-')[:16]} |")
print("\n## Par type (premier passage ; MESURE)\n")
print("| Machine | Classe | Réglage | Type | États décodés | Sautés | Blocs décodés / affichés | Itérations LDPC | LDPC ms/s |")
print("|---|---|---|---|---|---|---|---|---|")
for m, p in src:
    j = load(p)
    if not j:
        continue
    lab = os.path.basename(p)[7:-5]
    for r in j.get("reglages", []):
        for k, t in (r.get("par_type") or {}).items():
            print(f"| {m} | {lab} | {r['nom']} | {k} | {t['etats_decodes']} | {t['etats_sautes']} | {t['blocs_decodes']} / {t['blocs_affiches']} | "
                  f"{t['iterations_ldpc']} | {t['ldpc_ms_par_s']:.1f} |")
rts = [("PC", p) for p in sorted(glob.glob(os.path.join(refdir, "realtime_*.json")))]
if dev:
    rts += [("téléphone", p) for p in sorted(glob.glob(os.path.join(dev, "realtime_*.json")))]
print("\n## Temps réel, une passe (realtime --single-pass ; REJEU cadencé, MESURE)\n")
print("Avec la politique active, les états sautés ne sont jamais clos : le pipeline les compte parmi les « jamais vus », donc parmi les perdus, et `realtime_held` devient faux. Colonne « hors sautés » : perdus moins états sautés distincts, borné à 0 (CALCUL).\n")
print("| Machine | Passe | Politique | Durée s | Tenu (indicateur du pipeline) | États clos / décodés | Perdus (jamais vus ; abandonnés) | Perdus hors sautés (CALCUL) | Sautés (états ; images × états) | LDPC plafonné | Fils occupés | Front p50 / p95 ms | État p95 ms | Itérations LDPC |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
for m, p in rts:
    j = load(p)
    if not j or "politique_de_saut" not in j:
        continue
    b, L = j["politique_de_saut"], j["latency_ms"]
    lost_ab = j["abandoned_before_calibration"] + j["abandoned_before_ldpc"]
    print(f"| {m} | {os.path.basename(p)[9:-5]} | {'active' if b['active'] else 'coupée'} | {j['replay_wall_s']:.1f} | {'oui' if j['realtime_held'] else 'NON'} | "
          f"{j['states_closed']} / {j['states_decoded']} | {j['states_lost']} ({j['states_never_seen']} ; {lost_ab}) | {max(0, j['states_lost'] - b['etats_sautes'])} | {b['etats_sautes']} ; {b['type_skipped']} | "
          f"{j['ldpc_capped_states']} | {j['busy_threads_equivalent']:.2f} | {L['front']['p50']:.1f} / {L['front']['p95']:.1f} | {L['state_total']['p95']:.1f} | {b['iterations_ldpc']} |")
EOF
}

# Noms des réglages d'une sortie stages (un par ligne).
ref_settings() {
  py - "$1" <<'EOF'
import json, sys
sys.stdout.reconfigure(newline=chr(10))
try:
    for s in json.load(open(sys.argv[1], encoding="utf-8")).get("reglages", []):
        print(s["nom"])
except Exception:
    pass
EOF
}

# ---------------------------------------------------------------------------------------------
# Outils communs de run, soutenu et rapatrier.
# ---------------------------------------------------------------------------------------------
SERIAL=""
journal=/dev/null
ADB=""
phone_dirty=0   # 1 : quelque chose de ce banc est (peut-être) sur le téléphone
pulled=0        # 1 : rapatriement complet
status=0 partial=0 pin_fail=0 repro_fail=0 link_lost=0 cleaned=0 t0=0

# Masque le numéro de série (valeur littérale, sans expression rationnelle) et toute adresse
# réseau (adb par Wi-Fi) dans un flux.
masque() {
  local l
  while IFS= read -r l || [ -n "$l" ]; do
    if [ -n "$SERIAL" ]; then l="${l//"$SERIAL"/<appareil>}"; fi
    printf '%s\n' "$l"
  done | sed -E 's/[0-9]{1,3}(\.[0-9]{1,3}){3}(:[0-9]+)?/<adresse>/g'
}

log() { printf '%s\n' "$*" | masque | tee -a "$journal"; }

# Exécute adb (ou l'affiche en --dry-run) ; sortie masquée dans le journal et sur la console.
A() {
  if [ "$dry" = 1 ]; then
    printf '[dry-run] adb %s\n' "$*" | tee -a "$journal"
    return 0
  fi
  local rc
  MSYS_NO_PATHCONV=1 timeout --kill-after=10 "${ADB_TIMEOUT:-300}" "$ADB" "$@" 2>&1 | masque | tee -a "$journal"
  rc=${PIPESTATUS[0]}
  return "$rc"
}

# Comme A, sortie gardée dans un fichier (masquée) au lieu de la console.
A_to() {
  local f="$1"; shift
  if [ "$dry" = 1 ]; then
    printf '[dry-run] adb %s > %s\n' "$*" "$f" | tee -a "$journal"
    return 0
  fi
  local rc
  # Garde-fou côté PC : une étape qui ne rend pas la main dans STEP_TIMEOUT secondes est arrêtée
  # (le binaire a ses propres budgets, la commande distante son `timeout` ; ceci couvre un adb
  # bloqué).
  MSYS_NO_PATHCONV=1 timeout --kill-after=10 "${STEP_TIMEOUT:-180}" "$ADB" "$@" 2>&1 | masque > "$f"
  rc=${PIPESTATUS[0]}
  return "$rc"
}

# Sortie d'une commande distante courte (sans console ni journal), masquée ; « » si adb échoue.
Q() {
  MSYS_NO_PATHCONV=1 timeout --kill-after=5 30 "$ADB" shell "$1" 2>/dev/null | tr -d '\r' | masque
}

# La liaison adb répond-elle ?
link_alive() {
  [ "$dry" = 1 ] && return 0
  Q "echo LIAISON_OK" | grep -qx LIAISON_OK
}

# Fichier d'état du banc (reprise par `rapatrier`) : lignes « clé valeur ».
etat_set() {
  [ -n "$out" ] && [ "$dry" = 0 ] || return 0
  local f="$out/etat_banc.txt"
  touch "$f"
  { grep -v "^$1 " "$f" || true; printf '%s %s\n' "$1" "$2"; } > "$f.tmp" && mv -f "$f.tmp" "$f"
}
etat_get() { awk -v k="$1" '$1==k{sub(/^[^ ]+ /,""); v=$0} END{print v}' "$out/etat_banc.txt" 2>/dev/null; }

# Exactement un appareil en état « device », ABI arm64 ; place libre si $1 (octets à pousser).
# Le numéro de série est gardé en mémoire pour le masquage, jamais affiché.
device_check() {
  local need_bytes="${1:-0}"
  if [ "$dry" = 1 ]; then
    log "[dry-run] adb devices   (exactement un appareil en état « device » exigé, sinon code 3)"
    log "[dry-run] adb shell getprop ro.product.cpu.abi   (arm64-v8a exigée, sinon code 3)"
    [ "$need_bytes" = 0 ] || log "[dry-run] adb shell df -k /data/local/tmp   (≥ $(( need_bytes / 1048576 + 400 )) Mio libres exigés, sinon code 3)"
    return 0
  fi
  local list n
  list=$(MSYS_NO_PATHCONV=1 timeout 30 "$ADB" devices 2>/dev/null | tr -d '\r' | awk 'NR>1 && $2=="device"{print $1}')
  n=$(printf '%s\n' "$list" | grep -c . || true)
  if [ "$n" -eq 0 ]; then log "aucun appareil adb en état « device » : NOT RUN"; return 3; fi
  if [ "$n" -gt 1 ]; then log "$n appareils branchés : n'en laisser qu'un"; return 3; fi
  SERIAL="$list"
  export ANDROID_SERIAL="$SERIAL"
  local abi; abi=$(Q "getprop ro.product.cpu.abi")
  if [ "$abi" != "arm64-v8a" ]; then log "ABI « $abi » : arm64-v8a exigée"; return 3; fi
  if [ "$need_bytes" != 0 ]; then
    local free_kb; free_kb=$(Q "df -k /data/local/tmp" | awk 'NR==2{print $4}')
    case "$free_kb" in ''|*[!0-9]*) free_kb=0 ;; esac
    if [ "$free_kb" -lt $(( need_bytes / 1024 + 400 * 1024 )) ]; then
      log "place insuffisante sur /data/local/tmp ($free_kb Kio libres)"; return 3
    fi
    log "appareil : 1 (numéro de série masqué), ABI $abi, /data/local/tmp : $((free_kb / 1024)) Mio libres"
  else
    log "appareil : 1 (numéro de série masqué), ABI $abi"
  fi
  return 0
}

# Préparation complète et à jour ? (rend 0, ou 3 avec un message)
check_prep() {
  local need=("$android_bin" "$excerpt/meta.json" "$excerpt/frames.jsonl" "$excerpt/luma.raw" "$prep/manifeste.txt")
  if [ "$cmd" != soutenu ] && [ "$saut" = 1 ]; then
    need+=("$host_bin" "$ref")
  elif [ "$cmd" != soutenu ]; then
    need+=("$host_bin" "$ref" "$prep/reference_pc/ldpc_pc.json" "$prep/reference_pc/ldpc_pc16.json")
  fi
  for f in "${need[@]}"; do
    [ -f "$f" ] || { log "prérequis absent : $f (lancer d'abord : research/tools/ff1_bench_phone.sh prepare)"; return 3; }
  done
  local fp_now fp_prep
  fp_now=$(sources_fp); fp_prep=$(awk '$1=="sources"{print $2}' "$prep/manifeste.txt")
  # Binaires tels que dans le manifeste : Android toujours ; Windows (référence et comparaisons)
  # dès qu'il sert.
  local bins=(vq_fast_bench) bn bin_now bin_prep
  [ "$cmd" = soutenu ] || bins+=(vq_fast_bench.exe)
  for bn in "${bins[@]}"; do
    bin_now=$(sha256sum "$prep/bin/$bn" | cut -c1-64)
    bin_prep=$(awk -v n="bin/$bn" '{f=$2; sub(/^\*/,"",f)} f==n{print $1}' "$prep/manifeste.txt")
    if [ "$bin_now" != "$bin_prep" ]; then
      log "préparation INCOHÉRENTE : bin/$bn ne correspond pas au manifeste ; relancer prepare"
      return 3
    fi
  done
  if [ "$fp_now" != "$fp_prep" ]; then
    if [ "$stale_ok" = 1 ]; then
      log "ATTENTION : préparation PÉRIMÉE (sources $fp_prep, dépôt $fp_now) acceptée par --allow-stale"
    else
      log "préparation PÉRIMÉE : sources $fp_prep, dépôt $fp_now ; relancer research/tools/ff1_bench_phone.sh prepare (ou --allow-stale)"
      return 3
    fi
  else
    log "préparation à jour (sources $fp_now) : $prep"
  fi
  if [ "$saut" = 1 ]; then
    if ! grep -qx "mode saut" "$prep/manifeste.txt"; then
      log "préparation sans la référence ACC-02 (politique de saut) : relancer research/tools/ff1_bench_phone.sh prepare --extrait NOM (ou --saut)"
      return 3
    fi
    local have_s; have_s=$(ref_settings "$ref" | tr '\n' ' ')
    local rs
    for rs in suivi_n2 suivi_n2_saut; do
      case " $have_s" in *" $rs "*) ;; *)
        log "référence PC sans le réglage $rs : relancer prepare --extrait NOM"; return 3 ;;
      esac
    done
    log "référence PC d'ACC-02 présente ($have_s)"
  elif [ "$cmd" != soutenu ] && grep -qx "mode saut" "$prep/manifeste.txt"; then
    log "préparation ACC-02 (politique de saut) : la lancer avec --extrait NOM ou --saut"
    return 3
  fi
  if [ "$neq" = 1 ] && [ "$cmd" != soutenu ]; then
    local have; have=$(ref_settings "$ref" | tr '\n' ' ')
    for s in complet_egal complet_egal_f32 complet_egal_k2 suivi_n2_egal suivi_n2_egal_f32 suivi_n2_egal_k2; do
      case " $have" in *" $s "*) ;; *)
        log "référence PC sans le réglage $s : relancer research/tools/ff1_bench_phone.sh prepare --neighbor-eq"
        return 3 ;;
      esac
    done
    log "référence PC de l'égaliseur présente ($have)"
  fi
  return 0
}

# Le script du soutenu écrit dans soutenu.pid « numéro date_de_départ » (champ 22 de
# /proc/PID/stat, en tops d'horloge depuis le démarrage) : un numéro réattribué depuis à un autre
# processus n'a pas la même date de départ, il n'est ni tué ni pris pour le script. Fragment de
# commande distante : « VIVANT numéro départ » si le script tourne encore.
SCRIPT_VIVANT="set -- \$(cat $DEV/soutenu.pid 2>/dev/null); if [ -n \"\${2:-}\" ] && [ \"\$(cut -d' ' -f22 /proc/\$1/stat 2>/dev/null)\" = \"\$2\" ]; then echo VIVANT \$1 \$2; fi"
spid="" sstart=""

# Arrêt de tout ce qui tourne du banc (sans rien supprimer) : fichier STOP (lu par le script du
# soutenu avant chaque passe), script du soutenu par son numéro VÉRIFIÉ, banc par son NOM (pkill
# sans -f : ne vise pas ce shell distant), puis seconde passe après un délai de grâce. Retient
# le numéro du script (spid, sstart) pour la vérification finale.
stop_dev() {
  local stop="touch $DEV/STOP 2>/dev/null; $SCRIPT_VIVANT; if [ -n \"\${2:-}\" ] && [ \"\$(cut -d' ' -f22 /proc/\$1/stat 2>/dev/null)\" = \"\$2\" ]; then kill \$1 2>/dev/null; fi; pkill vq_fast_bench 2>/dev/null; echo ARRET_OK"
  if [ "$dry" = 1 ]; then
    A shell "$stop"
    A shell "sleep 2; pkill vq_fast_bench 2>/dev/null; true"
    return 0
  fi
  local r
  r=$(Q "$stop")
  if [ -z "$spid" ]; then
    spid=$(printf '%s\n' "$r" | awk '$1=="VIVANT"{print $2}'); sstart=$(printf '%s\n' "$r" | awk '$1=="VIVANT"{print $3}')
  fi
  Q "sleep 2; pkill vq_fast_bench 2>/dev/null; true" >/dev/null
}

# Arrête tout ce qui tourne du banc sur le téléphone, supprime son dossier (commande SÉPARÉE) et
# VÉRIFIE l'absence du dossier et de tout processus du banc. Rend 0 si vérifié, 1 sinon.
# $1 = « deja_arrete » : l'arrêt vient d'être fait (piège de sortie).
cleanup_dev() {
  log "-- nettoyage du téléphone"
  local verify="if [ -e $DEV ]; then echo DOSSIER_SUBSISTE; fi; if pidof vq_fast_bench >/dev/null 2>&1; then echo PROCESSUS_SUBSISTE; fi; echo VERIF_OK"
  if [ "$dry" = 1 ]; then
    [ "${1:-}" = deja_arrete ] || stop_dev
    A shell "rm -rf $DEV"
    A shell "$verify"
    return 0
  fi
  # 1. Arrêt (sauf s'il vient d'être fait). 2. Suppression, À PART. 3. Vérification.
  [ "${1:-}" = deja_arrete ] || stop_dev
  Q "rm -rf $DEV" >/dev/null
  local v; v=$(Q "$verify${spid:+; if [ \"\$(cut -d' ' -f22 /proc/$spid/stat 2>/dev/null)\" = \"$sstart\" ]; then echo SCRIPT_SUBSISTE; fi}")
  if ! printf '%s\n' "$v" | grep -qx VERIF_OK; then
    log "ATTENTION : nettoyage NON VÉRIFIÉ (liaison adb perdue) : $DEV et un processus du banc peuvent subsister ;"
    log "  rebrancher puis : research/tools/ff1_bench_phone.sh rapatrier --out $out"
    return 1
  fi
  if printf '%s\n' "$v" | grep -qE '^(DOSSIER|PROCESSUS|SCRIPT)_SUBSISTE$'; then
    log "ATTENTION : nettoyage incomplet ($(printf '%s\n' "$v" | grep _SUBSISTE | tr '\n' ' ')) ;"
    log "  relancer : research/tools/ff1_bench_phone.sh rapatrier --out $out (ou adb shell pkill vq_fast_bench, puis adb shell rm -rf $DEV)"
    return 1
  fi
  log "téléphone nettoyé ($DEV supprimé, aucun processus du banc)"
  return 0
}

# Rapatrie $DEV/out dans $out/json : d'abord le dossier entier en UN appel (comme les scripts du
# matin : `adb pull $DEV/out/.`) vers un dossier d'attente, puis contrôle fichier par fichier
# contre la liste du téléphone (taille) ; ce qui manque ou diffère est repris un par un. Reprend
# là où un rapatriement précédent s'est arrêté (fichier déjà présent avec la même taille : non
# repris). $1 : budget en secondes (0 : sans borne ; piège de sortie : borné). 0 si complet.
pull_out() {
  local budget="${1:-0}" tp; tp=$(date +%s)
  if [ "$dry" = 1 ]; then
    A shell "cd $DEV/out && for f in *; do echo F \$(wc -c < \$f) \$f; done; echo LISTE_OK"
    A pull "$DEV/out/." "$(cygpath -m "$out")/json.part"
    log "[dry-run] (puis, pour chaque fichier absent de json.part ou de taille différente : adb pull $DEV/out/<fichier> <sortie>/json/<fichier>.part)"
    return 0
  fi
  mkdir -p "$out/json"
  local list
  list=$(Q "if cd $DEV/out 2>/dev/null; then for f in *; do if [ -f \"\$f\" ]; then echo \"F \$(wc -c < \"\$f\") \$f\"; fi; done; fi; echo LISTE_OK")
  if ! printf '%s\n' "$list" | grep -qx LISTE_OK; then
    log "rapatriement impossible : liaison adb perdue (reprise : research/tools/ff1_bench_phone.sh rapatrier --out $out)"
    return 1
  fi
  local n_ok=0 n_skip=0 n_fail=0 n_late=0 tag sz name dst stage="$out/json.part" to=300
  [ "$budget" -gt 0 ] && to="$budget"
  dst=$(cygpath -m "$out/json")
  rm -rf "$stage"; mkdir -p "$stage"
  if printf '%s\n' "$list" | grep -q '^F '; then
    ADB_TIMEOUT="$to" A pull "$DEV/out/." "$(cygpath -m "$stage")" >/dev/null || true
  fi
  while read -r tag sz name; do
    [ "$tag" = F ] || continue
    case "$name" in ''|*[!A-Za-z0-9._+-]*) continue ;; esac
    case "$sz" in ''|*[!0-9]*) continue ;; esac
    if [ -f "$out/json/$name" ] && [ "$(wc -c < "$out/json/$name")" -eq "$sz" ]; then n_skip=$((n_skip + 1)); continue; fi
    if [ -f "$stage/$name" ] && [ "$(wc -c < "$stage/$name")" -eq "$sz" ]; then
      mv -f "$stage/$name" "$out/json/$name"; n_ok=$((n_ok + 1)); continue
    fi
    if [ "$budget" -gt 0 ] && [ $(( $(date +%s) - tp )) -ge "$budget" ]; then n_late=$((n_late + 1)); n_fail=$((n_fail + 1)); continue; fi
    if A pull "$DEV/out/$name" "$dst/$name.part" >/dev/null && [ -f "$out/json/$name.part" ] \
       && [ "$(wc -c < "$out/json/$name.part")" -eq "$sz" ]; then
      mv -f "$out/json/$name.part" "$out/json/$name"; n_ok=$((n_ok + 1))
    else
      rm -f "$out/json/$name.part"; n_fail=$((n_fail + 1))
    fi
  done <<< "$list"
  rm -rf "$stage"
  log "rapatriement : $n_ok fichier(s) rapatrié(s), $n_skip déjà présent(s), $n_fail en échec$([ "$n_late" = 0 ] || echo " (dont $n_late non tentés : budget de $budget s épuisé)") ($(( $(date +%s) - tp )) s)"
  if [ "$n_fail" = 0 ]; then pulled=1; etat_set rapatrie 1; return 0; fi
  return 1
}

# Piège : à TOUTE sortie, si le téléphone porte encore quelque chose de ce banc : ARRÊTER, puis
# rapatrier dans un temps borné ce qui peut l'être, puis supprimer et vérifier. Les signaux
# suivants (second Ctrl-C, TERM d'un outil qui arrête la commande) sont IGNORÉS pendant ce temps.
on_exit() {
  local rc=$?
  trap '' INT TERM HUP
  trap - EXIT
  if [ "$phone_dirty" = 1 ] && [ "$dry" = 0 ]; then
    log "== sortie avant la fin (code $rc) : arrêt du banc, rapatriement borné ($PULL_MAX_S s), nettoyage du téléphone =="
    stop_dev
    if [ "$pulled" != 1 ] && link_alive; then pull_out "$PULL_MAX_S" || true; fi
    if cleanup_dev deja_arrete; then
      phone_dirty=0; etat_set nettoye 1
      [ "$rc" = 0 ] && rc=1
    else
      rc=5
    fi
  fi
  [ "$journal" = /dev/null ] || log "== FIN DU BANC : code $rc ($(date +%H:%M:%S)) =="
  exit "$rc"
}
PULL_MAX_S="${VQB_PULL_MAX_S:-60}"
on_signal() { trap '' INT TERM HUP; log "INTERRUPTION ($1)"; exit 130; }
arm_trap() {
  trap on_exit EXIT
  trap 'on_signal INT' INT
  trap 'on_signal TERM' TERM
  trap 'on_signal HUP' HUP
}

# Le téléphone porte-t-il déjà un banc (dossier $DEV) ? Si oui : REFUS (code 3), rien n'est
# touché (ce banc peut tourner encore : soutenu détaché non rapatrié, arrêt forcé du PC).
previous_check() {
  local q="if [ -e $DEV ]; then echo PRESENT; cat $DEV/origine.txt 2>/dev/null; $SCRIPT_VIVANT; fi; echo LIAISON_OK"
  if [ "$dry" = 1 ]; then
    A shell "$q"
    log "[dry-run] (si PRESENT : banc précédent sur le téléphone, refus, code 3, rien n'est poussé)"
    return 0
  fi
  local r; r=$(Q "$q")
  printf '%s\n' "$r" | grep -qx LIAISON_OK || { log "liaison adb sans réponse"; return 3; }
  printf '%s\n' "$r" | grep -qx PRESENT || return 0
  local o; o=$(printf '%s\n' "$r" | awk '$1=="out"{sub(/^out /,""); print}')
  log "REFUS : un banc précédent est sur le téléphone ($DEV$(printf '%s\n' "$r" | grep -q '^VIVANT' && echo ", son script TOURNE ENCORE")$([ -n "$o" ] && echo ", lancé vers $o") ; rien n'a été poussé."
  log "  Le rapatrier et nettoyer d'abord : research/tools/ff1_bench_phone.sh rapatrier --out ${o:-<dossier du banc, ou dossier NEUF pour un reliquat>}"
  return 3
}

push_common() {
  local tp; tp=$(date +%s)
  phone_dirty=1
  # Le dossier est absent (previous_check) : création seule, et note de provenance (dossier de
  # sortie du PC) pour un `rapatrier` ultérieur.
  A shell "mkdir -p $DEV/extrait $DEV/out && printf 'out %s\nmode %s\n' '$(cygpath -m "$out")' '$cmd' > $DEV/origine.txt" \
    || { log "adb shell impossible"; return 1; }
  A push "$(cygpath -m "$android_bin")" "$DEV/vq_fast_bench" || return 1
  A shell "chmod 755 $DEV/vq_fast_bench" || return 1
  A push "$(cygpath -m "$excerpt/meta.json")" "$(cygpath -m "$excerpt/frames.jsonl")" \
    "$(cygpath -m "$excerpt/luma.raw")" "$DEV/extrait/" || return 1
  log "envoi : $(( $(date +%s) - tp )) s"
}

serial_leak() {
  [ -n "$SERIAL" ] && grep -rqF -- "$SERIAL" "$out"
}

setup_out() {
  # shellcheck disable=SC1091
  source "$depot/tools/env.sh"
  if [ -n "$adb_bin" ]; then ADB="$adb_bin"; else ADB="$ANDROID_HOME/platform-tools/adb"; fi
  stamp=$(date +%Y%m%d-%H%M%S)
  [ -n "$out" ] || out="${2:-$BASE}/$1/$stamp"
  if [ "$dry" = 1 ]; then out="$out-dry-run"; fi
  # Un dossier déjà rempli mêlerait deux bancs (fichiers « déjà présents » non rapatriés, état de
  # reprise d'un autre banc) : refus (sauf en --dry-run, qui n'écrit que son journal).
  if [ "$dry" = 0 ] && [ -d "$out" ] && [ -n "$(ls -A "$out" 2>/dev/null)" ]; then
    echo "dossier de sortie non vide : $out (en choisir un neuf ; reprise d'un banc : rapatrier --out)" >&2
    exit 64
  fi
  mkdir -p "$out"
  journal="$out/journal.txt"
  : > "$journal"
}

# ---------------------------------------------------------------------------------------------
# run : banc court.
# ---------------------------------------------------------------------------------------------
do_run() {
  if [ "$multi" = 1 ]; then setup_out mesures/multi "$ACC02"
  elif [ "$saut" = 1 ]; then setup_out "mesures/$(basename "$prep")" "$ACC02"; else setup_out mesures; fi
  arm_trap
  if [ "$multi" = 1 ]; then run_multi; return $?; fi
  local repeat=2 st_budget=20 ld_budget=15 ld_blocks=32 ld_passes=2 rt_s=15
  if [ "$quick" = 1 ]; then repeat=1 st_budget=10 ld_budget=8 ld_blocks=16 ld_passes=1 rt_s=10; fi
  rt_s="${RT_SECONDS:-$rt_s}"
  log "== banc FF1 sur l'appareil ($stamp) : sorties $out ; égaliseur à voisinage : $([ "$neq" = 1 ] && echo OUI || echo non)$([ "$saut" = 1 ] && echo " ; ACC-02, politique de saut : extrait $(basename "$prep")") =="
  check_prep || return 3
  local ex_bytes; ex_bytes=$(( $(wc -c < "$excerpt/luma.raw") + $(wc -c < "$android_bin") ))
  log "à pousser : $((ex_bytes / 1048576)) Mio (binaire + extrait)"
  t0=$(date +%s)
  device_check "$ex_bytes" || return 3
  if [ "$saut" = 1 ]; then memory_check || return 3; fi
  previous_check || return 3
  etat_set mode run; etat_set prep "$prep"; etat_set neighbor_eq "$neq"; etat_set debut_unix "$t0"
  etat_set saut "$saut"
  local deadline="${DEADLINE:-$([ "$neq" = 1 ] && echo 420 || echo 255)}"
  local step_s="${STEP_TIMEOUT:-180}"
  local remote_s=$(( step_s - 10 ))
  run_step() {
    # run_step [--no-deadline] NOM FICHIER_SORTIE arguments de vq_fast_bench…
    local nodl=0
    if [ "$1" = "--no-deadline" ]; then nodl=1; shift; fi
    local step="$1" f="$2"; shift 2
    local ts; ts=$(date +%s)
    if [ "$link_lost" = 1 ]; then log "-- $step : NOT RUN (liaison perdue)"; partial=1; return 0; fi
    # Délai global : au-delà de DEADLINE secondes de connexion, les étapes restantes ne sont pas
    # lancées (NOT RUN, code 6) ; info et l'envoi passent toujours ; thermal en est exempté.
    if [ "$dry" = 0 ] && [ "$nodl" = 0 ] && [ $(( ts - t0 )) -gt "$deadline" ]; then
      log "-- $step : NOT RUN (délai de ${deadline} s atteint)"; partial=1; return 0
    fi
    log "-- $step"
    # Borne sur le téléphone même (toybox `timeout`) : rien ne survit à l'étape.
    local remote="cd $DEV && if command -v timeout >/dev/null 2>&1; then timeout -k 5 $remote_s ./vq_fast_bench $*; else ./vq_fast_bench $*; fi"
    local rc=0
    A_to "$f" shell "$remote" || rc=$?
    case "$rc" in
      0) ;;
      5) log "ÉPINGLAGE NON EFFECTIF à l'étape $step (voir $(basename "$f")) : chiffres non attribuables à la classe"; pin_fail=1 ;;
      4) log "ÉCHEC de l'étape $step : calcul NON REPRODUCTIBLE entre répétitions (code 4, voir $(basename "$f"))"; status=1; repro_fail=1 ;;
      124|137) log "ÉCHEC de l'étape $step : délai de $remote_s s dépassé (code $rc)"; status=1 ;;
      *) log "ÉCHEC de l'étape $step (code $rc, voir $(basename "$f"))"; status=1 ;;
    esac
    [ "$dry" = 1 ] || tail -n 40 "$f" | tee -a "$journal"
    if [ "$rc" != 0 ] && [ "$rc" != 5 ] && ! link_alive; then
      log "LIAISON ADB PERDUE après l'étape $step : étapes restantes NOT RUN"; link_lost=1; etat_set liaison_perdue 1
    fi
    etat_set statut_etapes "$status"; etat_set partiel "$partial"; etat_set epinglage_echec "$pin_fail"
    etat_set non_reproductible "$repro_fail"
    log "   ($(( $(date +%s) - ts )) s)"
  }
  # 1. Envoi.
  if ! push_common; then log "envoi incomplet : banc arrêté"; status=1; etat_set statut_etapes 1; finish_run; return $?; fi
  # 2. info, puis classes de cœurs.
  run_step info "$out/info_console.txt" "info --out $DEV/out"
  local classes
  if [ "$dry" = 1 ]; then classes="c0 c1 c2 c3"; log "classes de cœurs : HYPOTHÈSE $classes (info non lancé en dry-run)"
  else classes=$(grep -oE '^  classe c[0-9]+' "$out/info_console.txt" 2>/dev/null | awk '{print $2}' | tr '\n' ' ')
    [ -n "$classes" ] || { log "aucune classe de cœurs lue : stages et ldpc sans épinglage"; classes="aucune"; }
    log "classes de cœurs : $classes"
  fi
  local ncls; ncls=$(echo "$classes" | wc -w)
  local first last
  first=$(echo "$classes" | awk '{print $1}'); last=$(echo "$classes" | awk '{print $NF}')
  if [ "$saut" = 1 ]; then
    run_saut_steps
    finish_run
    return $?
  fi
  # 3. realtime : la question de D6 (tient-on ×1 ?) d'abord.
  run_step "realtime ×1 sans épinglage" "$out/realtime_x1_console.txt" \
    "realtime --capture $DEV/extrait --seconds $rt_s --speed 1 --label x1 --out $DEV/out"
  if [ "$ncls" -ge 3 ] && [ "$classes" != "aucune" ]; then
    # Allocation de D6 (fils à grain grossier) : front × 2 sur l'avant-dernière classe (deux cœurs
    # moyens rapides sur l'Exynos 2400), étalonnage sur la plus rapide, LDPC × 2 sur la classe
    # précédente, soumission (« caméra ») sur la plus lente. HYPOTHÈSE d'allocation, à juger.
    local cf cc cl
    cc="$last"; cf=$(echo "$classes" | awk '{print $(NF-1)}'); cl=$(echo "$classes" | awk '{print $(NF-2)}')
    run_step "realtime ×1 allocation D6" "$out/realtime_x1_d6_console.txt" \
      "realtime --capture $DEV/extrait --seconds $rt_s --speed 1 --affinity-front $cf --affinity-calib $cc --affinity-ldpc $cl --affinity-submit $first --label x1_d6 --out $DEV/out"
  fi
  run_step "realtime ×1, 3 fils de front" "$out/realtime_x1_f3_console.txt" \
    "realtime --capture $DEV/extrait --seconds $rt_s --speed 1 --front-threads 3 --label x1_f3 --out $DEV/out"
  if [ "$neq" = 1 ]; then
    # Lot L8c, § 8.2 : égaliseur à voisinage à cadence nominale, 3 puis 4 fils de front.
    run_step "realtime ×1, 3 fils de front, égaliseur" "$out/realtime_x1_f3_egal_console.txt" \
      "realtime --capture $DEV/extrait --seconds $rt_s --speed 1 --front-threads 3 --neighbor-eq --label x1_f3_egal --out $DEV/out"
    run_step "realtime ×1, 4 fils de front, égaliseur" "$out/realtime_x1_f4_egal_console.txt" \
      "realtime --capture $DEV/extrait --seconds $rt_s --speed 1 --front-threads 4 --neighbor-eq --label x1_f4_egal --out $DEV/out"
  fi
  # 4. stages : une passe par classe (un fil épinglé), de la plus lente à la plus rapide ;
  #    détection complète et suivi + recalage amorti côte à côte ; avec --neighbor-eq, sans PUIS
  #    avec l'égaliseur (et ses variantes moins chères sur la classe la plus rapide).
  for c in $classes; do
    local eqs=""
    if [ "$neq" = 1 ]; then
      if [ "$c" = "$last" ]; then eqs=" --neighbor-eq $EQ_FAST"; else eqs=" --neighbor-eq $EQ_CLASS"; fi
    fi
    run_step "stages $c" "$out/stages_${c}_console.txt" \
      "stages --capture $DEV/extrait --affinity $c --repeat $repeat --budget-s $st_budget$eqs --label $c --out $DEV/out"
  done
  # 5. ldpc : par classe, 1 et 2 fils (2 fils NOT RUN sur une classe d'un seul cœur), codes 0 à 3.
  for c in $classes; do
    run_step "ldpc $c" "$out/ldpc_${c}_console.txt" \
      "ldpc --affinity $c --threads 1,2 --blocks $ld_blocks --passes $ld_passes --budget-s $ld_budget --label $c --out $DEV/out"
  done
  # 6. ingest : réglage T, 30 Mio, sur la classe la plus lente puis la plus rapide (un seul fil).
  for c in $(printf '%s\n' "$first" "$last" | awk '!s[$0]++'); do
    run_step "ingest $c" "$out/ingest_${c}_console.txt" \
      "ingest --code 3 --size-mib 30 --affinity $c --label $c --out $DEV/out --work $DEV/ingest_tmp"
  done
  # 7. thermal (facultatif, hors délai global).
  if [ "$thermal" != 0 ]; then
    local saved_step="${STEP_TIMEOUT:-}" saved_remote="$remote_s"
    export STEP_TIMEOUT=$((thermal + 60)); remote_s=$((thermal + 50))
    run_step --no-deadline "thermal" "$out/thermal_console.txt" \
      "thermal --seconds $thermal --threads 5 --interval-s 10 --out $DEV/out"
    remote_s="$saved_remote"
    if [ -n "$saved_step" ]; then export STEP_TIMEOUT="$saved_step"; else unset STEP_TIMEOUT; fi
  fi
  finish_run
}

# Mémoire disponible du téléphone (ACC-02) : le temps réel charge tout l'extrait ; exige
# MemAvailable ≥ extrait × 1,5 + 512 Mio (sinon code 3, rien poussé). Lecture de /proc seulement.
memory_check() {
  local lb need_kb avail
  lb=$(wc -c < "$excerpt/luma.raw")
  need_kb=$(( lb / 1024 * 3 / 2 + 524288 ))
  if [ "$dry" = 1 ]; then
    log "[dry-run] adb shell grep MemAvailable /proc/meminfo   (≥ $(( need_kb / 1024 )) Mio exigés, sinon code 3)"
    return 0
  fi
  avail=$(Q "grep MemAvailable /proc/meminfo" | awk '{print $2}')
  case "$avail" in ''|*[!0-9]*) log "MemAvailable illisible : contrôle de mémoire non fait"; return 0 ;; esac
  if [ "$avail" -lt "$need_kb" ]; then
    log "mémoire insuffisante : $(( avail / 1024 )) Mio disponibles, $(( need_kb / 1024 )) Mio exigés (extrait chargé en entier par le temps réel) : fermer des applications et relancer"
    return 3
  fi
  log "mémoire du téléphone : $(( avail / 1024 )) Mio disponibles, $(( need_kb / 1024 )) Mio exigés : OK"
}

# Facteur de durée d'une classe de cœurs par rapport au PC de la référence (CALCUL sur le profil
# du 2026-12-10, extrait F-r3 : grand cœur ≈ PC, moyens × 1,5 à 1,8, petits × 10 ; majoré).
class_factor() { # classe dernière première → facteur (texte décimal)
  if [ "$1" = "$2" ]; then echo 1.3; elif [ "$1" = "$3" ]; then echo 12; else echo 2.2; fi
}

# Étapes d'ACC-02 (appelée par do_run, dont elle partage run_step, classes, first et last).
run_saut_steps() {
  local flux_s pc_s np rp sel c k t_rt t_st f
  flux_s=$(awk '$1=="duree_flux_s"{print $2}' "$prep/manifeste.txt")
  pc_s=$(awk '$1=="duree_stages_pc_s"{print $2}' "$prep/manifeste.txt")
  np=$(preload_arg); rp=$(saut_repeat)
  # Classes mesurées, de la plus rapide à la plus lente.
  if [ "$classes" = aucune ]; then sel=aucune
  elif [ "$classes_opt" = toutes ]; then sel=$(echo "$classes" | tr ' ' '\n' | grep . | tac | tr '\n' ' ')
  elif [ "$classes_opt" = auto ]; then
    if [ "$court" = 1 ]; then sel="$last"
    elif [ "$ncls" -ge 3 ]; then sel=$(echo "$classes" | tr ' ' '\n' | grep . | grep -vx "$first" | tac | tr '\n' ' ')
    else sel=$(echo "$classes" | tr ' ' '\n' | grep . | tac | tr '\n' ' '); fi
  else
    sel=""
    for c in ${classes_opt//,/ }; do
      case " $classes " in *" $c "*) ;; *) log "--classes : $c absente de l'appareil ($classes) : ignorée" ;; esac
    done
    # Classes demandées présentes sur l'appareil, de la plus rapide à la plus lente.
    for c in $(echo "$classes" | tr ' ' '
' | grep . | tac); do
      case ",$classes_opt," in *",$c,"*) sel="$sel $c" ;; esac
    done
    [ -n "$sel" ] || { log "--classes : aucune classe retenue"; status=1; return 0; }
  fi
  # Délais (CALCUL) : temps réel = durée de flux + 90 s ; stages = 60 s + 2 × estimation
  # (référence PC × facteur de classe) ; annonce = somme des estimations.
  t_rt=$(awk -v f="$flux_s" 'BEGIN{printf "%d", f + 90}')
  local announce; announce=$(awk -v f="$flux_s" -v c="$chauffe" -v k="$court" 'BEGIN{printf "%d", c + (f + 8) * (k == 1 ? 1 : 2) + 45}')
  local push_s=$(( ex_bytes / 31457280 + 5 ))
  for c in $sel; do
    [ "$c" = aucune ] && f=1.3 || f=$(class_factor "$c" "$last" "$first")
    announce=$(awk -v a="$announce" -v p="$pc_s" -v f="$f" 'BEGIN{printf "%d", a + p * f}')
  done
  log "ACC-02 : extrait $(basename "$prep") ($(awk -v f="$flux_s" 'BEGIN{printf "%.1f", f}') s de flux), référence PC stages $pc_s s ($rp répétition(s)) ; classes mesurées : $sel ; chauffe ${chauffe} s"
  log "DURÉE ANNONCÉE (CALCUL, majorant) : envoi ≈ $push_s s (fait), puis ≈ $(mmss "$announce") de mesures, rapatriement et nettoyage ; délais par étape : temps réel $t_rt s, stages 60 s + 2 × estimation"
  etat_set estimation_s "$announce"
  deadline="${DEADLINE:-$(( announce * 3 + 600 ))}"
  local saved_step="${STEP_TIMEOUT:-}" saved_remote="$remote_s"
  if [ "$chauffe" != 0 ]; then
    export STEP_TIMEOUT=$(( chauffe + 60 )); remote_s=$(( chauffe + 50 ))
    run_step "chauffe ($chauffe s, 5 fils)" "$out/thermal_chauffe_console.txt" \
      "thermal --seconds $chauffe --threads 5 --interval-s 10 --label chauffe --out $DEV/out"
  fi
  export STEP_TIMEOUT="$t_rt"; remote_s=$(( t_rt - 10 ))
  run_step "realtime une passe, politique active (réglages du produit)" "$out/realtime_une_passe_console.txt" \
    "realtime --capture $DEV/extrait --single-pass --speed 1 --label une_passe --out $DEV/out"
  if [ "$court" = 0 ]; then
    run_step "realtime une passe, politique coupée" "$out/realtime_une_passe_sans_saut_console.txt" \
      "realtime --capture $DEV/extrait --single-pass --no-skip-policy --speed 1 --label une_passe_sans_saut --out $DEV/out"
  fi
  for c in $sel; do
    [ "$c" = aucune ] && f=1.3 || f=$(class_factor "$c" "$last" "$first")
    t_st=$(awk -v p="$pc_s" -v f="$f" 'BEGIN{t = 60 + 2 * p * f; if (t < 180) t = 180; printf "%d", t}')
    export STEP_TIMEOUT="$t_st"; remote_s=$(( t_st - 10 ))
    local affarg=""; [ "$c" = aucune ] || affarg="--affinity $c "
    k=$([ "$c" = aucune ] && echo pc_libre || echo "$c")
    run_step "stages $k, sans puis avec la politique de saut (délai $t_st s)" "$out/stages_${k}_console.txt" \
      "stages --capture $DEV/extrait ${affarg}--markers suivi --skip-policy les-deux --repeat $rp --budget-s $(( t_st - 30 )) ${np:+$np }--label $k --out $DEV/out"
  done
  remote_s="$saved_remote"
  if [ -n "$saved_step" ]; then export STEP_TIMEOUT="$saved_step"; else unset STEP_TIMEOUT; fi
  return 0
}

# run --multi : collecteur multicapteur sur l'appareil (exemple vq_ffi_multi_replay poussé sous
# le nom vq_fast_bench : arrêt, nettoyage et vérification par nom inchangés).
run_multi() {
  log "== collecteur multicapteur sur l'appareil ($stamp) : sorties $out =="
  check_prep_multi || return 3
  local it nom ex_bytes; ex_bytes=$(wc -c < "$prep/bin/vq_ffi_multi_replay")
  for it in $MULTI_SOURCES; do ex_bytes=$(( ex_bytes + $(wc -c < "$prep/sources/${it%%:*}/luma.raw") )); done
  log "à pousser : $((ex_bytes / 1048576)) Mio (exemple + trois sources 720p)"
  log "DURÉE ANNONCÉE (CALCUL, majorant) : envoi ≈ $(( ex_bytes / 31457280 + 5 )) s, puis trois rejeux (1, 2, 3 sources ; 10 à 25 s chacun sur le PC, délai 600 s chacun), rapatriement et nettoyage ≈ 30 s"
  t0=$(date +%s)
  device_check "$ex_bytes" || return 3
  previous_check || return 3
  etat_set mode run; etat_set prep "$prep"; etat_set multi 1; etat_set debut_unix "$t0"
  phone_dirty=1
  A shell "mkdir -p $DEV/out $DEV/src && printf 'out %s\nmode %s\n' '$(cygpath -m "$out")' 'run --multi' > $DEV/origine.txt" \
    || { log "adb shell impossible"; status=1; finish_multi; return $?; }
  local tp; tp=$(date +%s)
  if ! A push "$(cygpath -m "$prep/bin/vq_ffi_multi_replay")" "$DEV/vq_fast_bench" || ! A shell "chmod 755 $DEV/vq_fast_bench"; then
    log "envoi incomplet : arrêt"; status=1; finish_multi; return $?
  fi
  for it in $MULTI_SOURCES; do
    nom="${it%%:*}"
    if ! A shell "mkdir -p $DEV/src/$nom" || ! A push "$(cygpath -m "$prep/sources/$nom/meta.json")" "$(cygpath -m "$prep/sources/$nom/frames.jsonl")" \
        "$(cygpath -m "$prep/sources/$nom/luma.raw")" "$DEV/src/$nom/"; then
      log "envoi incomplet : arrêt"; status=1; finish_multi; return $?
    fi
  done
  log "envoi : $(( $(date +%s) - tp )) s"
  local k srcs order step_s=600
  for k in 1 2 3; do
    srcs=""; order=""
    for nom in $(echo $MULTI_SOURCES | tr ' ' '\n' | head -n "$k" | cut -d: -f1); do srcs="$srcs --source $DEV/src/$nom"; done
    [ "$k" -gt 1 ] && order=" --order interleaved"
    local f="$out/multi_s${k}_console.txt" rc=0 ts; ts=$(date +%s)
    if [ "$link_lost" = 1 ]; then log "-- multi $k source(s) : NOT RUN (liaison perdue)"; partial=1; continue; fi
    log "-- multi $k source(s)"
    STEP_TIMEOUT="$step_s" A_to "$f" shell "cd $DEV && if command -v timeout >/dev/null 2>&1; then timeout -k 5 $(( step_s - 10 )) ./vq_fast_bench --store $DEV/store_s$k$srcs$order --out $DEV/out/multi_s$k.json; else ./vq_fast_bench --store $DEV/store_s$k$srcs$order --out $DEV/out/multi_s$k.json; fi" || rc=$?
    case "$rc" in
      0) ;;
      124|137) log "ÉCHEC : délai de $step_s s dépassé (code $rc)"; status=1 ;;
      *) log "ÉCHEC du rejeu à $k source(s) (code $rc : 2 INCOMPLETE, 3 autre statut, 1 erreur ; voir $(basename "$f"))"; status=1 ;;
    esac
    [ "$dry" = 1 ] || grep -E "^(statut|nature|collecteur|chronométrage)" "$f" | masque | tee -a "$journal"
    if [ "$rc" != 0 ] && ! link_alive; then log "LIAISON ADB PERDUE : étapes restantes NOT RUN"; link_lost=1; etat_set liaison_perdue 1; fi
    etat_set statut_etapes "$status"
    log "   ($(( $(date +%s) - ts )) s)"
  done
  finish_multi
}

# Rapatriement, nettoyage vérifié et résumé de `run --multi`.
finish_multi() {
  pull_out || status=1
  if cleanup_dev; then cleaned=1; etat_set nettoye 1; else cleaned=0; fi
  phone_dirty=0
  log "durée de connexion : $(( $(date +%s) - t0 )) s"
  [ "$dry" = 1 ] && { log "dry-run : rien n'a été exécuté"; return 0; }
  {
    echo "Collecteur multicapteur sur l'appareil (REJEU sans cadence, vq_ffi_multi_replay, MESURE) ;"
    echo "référence PC du 2026-12-11 : research/reports/data/accel_20261211/collecteur.txt (mêmes sources)."
    local f
    for f in "$out"/multi_s*_console.txt; do
      [ -f "$f" ] || continue
      echo "== $(basename "$f" _console.txt)"
      grep -E "^(statut|nature|collecteur|chronométrage)" "$f" || echo "(aucun bilan : voir $(basename "$f"))"
    done
  } | masque > "$out/resume_multi.txt"
  tee -a "$journal" < "$out/resume_multi.txt"
  if [ "$cleaned" != 1 ]; then log "nettoyage du téléphone NON VÉRIFIÉ : code 5"; return 5; fi
  if serial_leak; then log "ÉCHEC : numéro de série retrouvé dans $out : code 9"; return 9; fi
  if [ "$status" != 0 ]; then log "un rejeu a échoué ou n'a pas été lancé : code 1"; return 1; fi
  log "collecteur multicapteur : trois rejeux faits, téléphone nettoyé"
  return 0
}

# Rapatriement, nettoyage vérifié, comparaison au PC et code de retour de `run`.
finish_run() {
  pull_out || status=1
  if cleanup_dev; then cleaned=1; etat_set nettoye 1; else cleaned=0; fi
  phone_dirty=0
  log "durée de connexion du banc : $(( $(date +%s) - t0 )) s"
  [ "$dry" = 1 ] && { log "dry-run : rien n'a été exécuté"; return 0; }
  # Décodage : chaque classe et chaque réglage contre la référence PC.
  local cmp_status=0
  rm -rf "$out/compare"
  for j in "$out"/json/stages_*.json; do
    [ -f "$j" ] || continue
    if "$host_bin" compare --stages "$j" --other "$ref" --out "$out/compare" \
        --label "$(basename "$j" .json)" 2>&1 | masque | tee -a "$journal"; then :; else cmp_status=4; fi
  done
  # Aucune sortie stages : désaccord, sauf si le délai ou la liaison les a empêchées (partiel).
  # (incomplet : délai atteint, liaison perdue ou étape en échec : l'absence n'est pas un désaccord)
  local incomplete=0
  if [ "$partial" = 1 ] || [ "$status" != 0 ]; then incomplete=1; fi
  if ! ls "$out"/json/stages_*.json >/dev/null 2>&1 && [ "$incomplete" = 0 ]; then cmp_status=4; fi
  # Résumé ; empreintes LDPC contre la référence PC (mêmes mots : bruit portable) ; identité
  # arm64 des réglages avec l'égaliseur.
  py - "$out/json" "$prep/reference_pc" "$out/compare" "$neq" "$incomplete" <<'EOF' | masque | tee -a "$journal" "$out/resume.txt"
import glob, json, os, sys
sys.stdout.reconfigure(newline=chr(10))  # fins de ligne LF aussi sous Windows
d, refdir, cmpdir, neq, partial = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4] == "1", sys.argv[5] == "1"
ref = {}
for name in ("ldpc_pc.json", "ldpc_pc16.json"):
    try:
        for m in json.load(open(os.path.join(refdir, name), encoding="utf-8"))["mesures"]:
            if "empreinte" in m:
                ref[(m["code"], m["point"], m["plafond_iterations"], m["blocs_par_passe_et_par_fil"])] = m["empreinte"]
    except Exception:
        pass
ldpc_bad = ldpc_missing = pin_bad = 0
def load(p):
    try:
        return json.load(open(p, encoding="utf-8"))
    except Exception:
        return None
def g(s, k="p50"):
    return "-" if s is None or s.get(k) is None else f"{s[k]:.1f}"
def pins(j):
    r = j.get("epinglage_resume") or {}
    return "effectif" if r.get("ok", True) else "NON EFFECTIF"
print("--- résumé (TEST sur l'appareil, REJEU des images de l'extrait ; sans caméra en marche, adb shell) ---")
for p in sorted(glob.glob(os.path.join(d, "realtime_*.json"))):
    j = load(p)
    if not j: continue
    pin_bad += int(not (j.get("epinglage_resume") or {}).get("ok", True))
    L = j["latency_ms"]
    busy = {t["name"]: t.get("busy_fraction") for t in j.get("thread_busy", [])}
    occ = busy.get("vq-ff1-etalonnage")
    print(f"realtime {os.path.basename(p)[9:-5]:<10} ×{j['parametres']['speed']} : {'TENU' if j['realtime_held'] else 'NON TENU'} "
          f"({j['states_lost']} état(s) perdu(s), {j['states_never_seen']} jamais vus) ; égaliseur {'OUI' if j['parametres'].get('egaliseur_voisinage') else 'non'} ; "
          f"images : {j['submitted']} soumises, {j['evicted_predicted_covered']} retirées, {j['refused_queue_full']} refusées, {j['lost_consecutive']} pertes consécutives ; "
          f"front p50 {g(L['front'])} / p95 {g(L['front'],'p95')} ms ; étalonnage p50 {g(L.get('calib'))} / p95 {g(L.get('calib'),'p95')} ms "
          f"(fil occupé {'-' if occ is None else f'{occ:.2f}'}) ; LDPC p50 {g(L.get('ldpc'))} ms ; copie p50 {g(L['copy'])} ms ; total par état p95 {g(L['state_total'],'p95')} ms ; "
          f"fils occupés {j['busy_threads_equivalent']:.2f} ; épinglage {pins(j)}")
for p in sorted(glob.glob(os.path.join(d, "stages_*.json"))):
    j = load(p)
    if not j: continue
    pin_bad += int(not (j.get("epinglage_resume") or {}).get("ok", True))
    for s in j.get("reglages", []):
        pf, pe = s["par_image_ms"], s["par_etat_ms"]
        eq = pe.get("egaliseur_voisinage_compris_dans_etalonnage") if s.get("egaliseur_voisinage") else None
        print(f"stages {os.path.basename(p)[7:-5]:<6} {s['nom']:<17} coeurs {j['affinite']['coeurs']} (épinglage {pins(j)}) : "
              f"marqueurs p50 {g(pf['marqueurs'])} ms ; front moy. {g(pf['front_total'],'moyenne')} / p95 {g(pf['front_total'],'p95')} ms ; "
              f"LDPC/état p50 {g(pe['ldpc'])} ms ; étalonnage p50 {g(pe['etalonnage'])} ms"
              + (f" (dont égaliseur à voisinage p50 {g(eq)} ms)" if eq is not None else "")
              + f" ; cœurs à 30 i/s et 15 états/s : {s['charge_calculee_30_images_15_etats']['coeurs_total']} ; "
              f"empreinte_decodage {s['decodage']['empreinte_decodage'][:16] if s.get('decodage') else '-'}")
for p in sorted(glob.glob(os.path.join(d, "ldpc_*.json"))):
    j = load(p)
    if not j: continue
    pin_bad += int(not (j.get("epinglage_resume") or {}).get("ok", True))
    for m in j["mesures"]:
        if "non_lance" in m:
            print(f"ldpc {os.path.basename(p)[5:-5]:<6} code {m['code']} {m['point']:<6} {m['fils']} fil(s) : NOT RUN ({m['non_lance']})")
            continue
        r = ref.get((m["code"], m["point"], m["plafond_iterations"], m["blocs_par_passe_et_par_fil"]))
        if r is None:
            verdict = "NON COMPARÉ (pas de référence PC)"; ldpc_missing += 1
        elif r == m["empreinte"]:
            verdict = "= PC"
        else:
            verdict = "DIFFÉRENTE du PC"; ldpc_bad += 1
        print(f"ldpc {os.path.basename(p)[5:-5]:<6} code {m['code']} {m['point']:<6} {m['fils']} fil(s) sur {m['coeurs']}, plafond {m['plafond_iterations']} : "
              f"{m['mbit_s_codes_agrege']['p50']} Mbit/s, {m['etats_par_s_equivalents_mediane']} états/s équivalents, empreinte {m['empreinte'][:16]} ({verdict})")
for p in sorted(glob.glob(os.path.join(d, "ingest_*.json"))):
    j = load(p)
    if not j: continue
    pin_bad += int(not (j.get("epinglage_resume") or {}).get("ok", True))
    print(f"ingest {os.path.basename(p)[7:-5]:<6} : {j['symboles_par_s']:.0f} symboles/s ({j['etats_par_s']:.1f} états/s), "
          f"besoin {j['besoin_symboles_par_s_15_etats']:.0f} à 15 états/s ; SHA-256 identique {j['sha256_identique']} ; épinglage {pins(j)}")
# Identité arm64 de l'égaliseur : réglages « _egal » de chaque comparaison au PC.
eq_rows = []
for p in sorted(glob.glob(os.path.join(cmpdir, "compare_*.json"))):
    j = load(p) or {}
    for r in (j.get("autre") or {}).get("reglages", []):
        if "_egal" in r.get("reglage", ""):
            eq_rows.append((os.path.basename(p)[len("compare_"):-5], r))
# Critère : identité AU BIT (empreintes des blocs et des états, itérations comprises). Sur
# l'extrait F-r3 tous les réglages décodent tous les blocs : l'empreinte de décodage seule est la
# même avec et sans l'égaliseur, elle ne dirait rien de l'arithmétique de l'égaliseur sur arm64.
eq_bit = sum(1 for _, r in eq_rows if r.get("compare") and r.get("identique_au_bit"))
eq_same = sum(1 for _, r in eq_rows if r.get("compare") and r.get("meme_decodage"))
eq_bad = [f"{n}/{r.get('reglage')}" for n, r in eq_rows if not (r.get("compare") and r.get("identique_au_bit"))]
if eq_rows:
    print(f"identité arm64 de l'égaliseur (critère : au bit près) : {len(eq_rows)} réglage(s) _egal comparé(s) au PC, {eq_bit} identiques au bit, "
          f"{eq_same} de même décodage ; différents au bit ou non comparés : {', '.join(eq_bad) if eq_bad else 'aucun'}")
base_rows = [(n, r) for p in sorted(glob.glob(os.path.join(cmpdir, "compare_*.json")))
             for n in [os.path.basename(p)[len("compare_"):-5]]
             for r in ((load(p) or {}).get("autre") or {}).get("reglages", []) if "_egal" not in r.get("reglage", "")]
if base_rows:
    print(f"chaîne sans l'égaliseur : {len(base_rows)} réglage(s) comparé(s) au PC, "
          f"{sum(1 for _, r in base_rows if r.get('compare') and r.get('meme_decodage'))} de même décodage dont "
          f"{sum(1 for _, r in base_rows if r.get('compare') and r.get('identique_au_bit'))} identiques au bit")
eq_fail = bool(eq_bad) or (neq and not eq_rows and not partial)
if neq and not eq_rows:
    print("identité arm64 de l'égaliseur : NON ÉTABLIE (aucun réglage _egal comparé"
          + (" : banc incomplet, délai, liaison perdue ou étape en échec)" if partial else ")"))
print(f"empreintes LDPC différentes du PC : {ldpc_bad} ; non comparées : {ldpc_missing} ; sorties à épinglage non effectif : {pin_bad}")
sys.exit(4 if (ldpc_bad or ldpc_missing or eq_fail) else (7 if pin_bad else 0))
EOF
  case "${PIPESTATUS[0]}" in 0) ;; 7) pin_fail=1 ;; *) cmp_status=4 ;; esac
  if [ "$saut" = 1 ]; then
    tableau_saut "$out/json" "$prep/reference_pc" > "$out/tableau_saut.md" 2>&1 || log "tableau ACC-02 en échec (voir $out/tableau_saut.md)"
    masque < "$out/tableau_saut.md" | tee -a "$journal" >/dev/null
    log "tableau ACC-02 : $out/tableau_saut.md"
  fi
  if [ "$cleaned" != 1 ]; then log "nettoyage du téléphone NON VÉRIFIÉ : code 5"; return 5; fi
  if serial_leak; then log "ÉCHEC : numéro de série retrouvé dans $out : code 9"; return 9; fi
  if [ "$repro_fail" = 1 ]; then log "calcul non reproductible sur l'appareil (stages, code 4 de l'étape) : code 4"; return 4; fi
  if [ "$cmp_status" != 0 ]; then log "décodage différent du PC (ou non comparé), dont l'identité au bit de l'égaliseur : code 4"; return 4; fi
  if [ "$status" != 0 ]; then log "une étape a échoué : code 1"; return 1; fi
  if [ "$pin_fail" = 1 ]; then log "épinglage NON EFFECTIF sur au moins une étape : chiffres de classe non attribuables ; code 7"; return 7; fi
  if [ "$partial" = 1 ]; then log "banc PARTIEL (délai atteint ou liaison perdue) : même décodage que le PC sur ce qui a tourné ; code 6"; return 6; fi
  log "banc complet : même décodage que le PC sur toutes les classes et tous les réglages, épinglage effectif"
  return 0
}

# ---------------------------------------------------------------------------------------------
# soutenu : tenue dans la durée (script poussé sur le téléphone).
# ---------------------------------------------------------------------------------------------
# Coût fixe estimé par passe (chargement de l'extrait, écriture des sorties, relevé de fin) :
# 1,2 s mesuré le 2026-12-05 (5 passes de 60 s en 306 s, 9 de 20 s en 193 s) ; arrondi à 2 s.
PASS_OVERHEAD_S=2
# Coûts fixes de connexion (CALCUL) : contrôles ≈ 3 s, envoi (216 Mo à ≈ 33 Mo/s) ≈ 7 s, info et
# relevé « avant » ≈ 3 s, attente après le lancement 3 s, retard de l'interrogation qui voit FIN
# ≤ 15 s (VQB_POLL_S), rapatriement en un appel ≈ 2 s (28 fichiers en 0,1 s le matin) et
# contrôle, nettoyage ≈ 5 s (dont 2 s de grâce), tableau ≈ 2 s : ≈ 40 s, arrondi à 45 s. Si le
# rapatriement en un appel échoue, la reprise fichier par fichier ajoute ≈ 0,5 s par fichier
# (3 par passe + 8).
FIXED_S=45

# Script exécuté sur le téléphone (sh d'Android, mksh) : lit plan.txt (« étiquette secondes
# options… » par ligne), enchaîne les passes realtime, fait les relevés. N'écrit que sous son
# dossier ; ne lit que dumpsys battery, dumpsys thermalservice, /proc et /sys.
phone_script() {
  cat <<'EOS'
# soutenu_appareil.sh : généré par research/tools/ff1_bench_phone.sh soutenu (VORQALUX, banc FF1).
# Aucun réglage modifié : lit dumpsys battery, dumpsys thermalservice, /proc et /sys ; n'écrit
# que sous son propre dossier ; efface le binaire et l'extrait à la fin du plan.
D=${0%/*}
cd "$D" || exit 1
D=$(pwd)
O=$D/out
R=__RELEVE_S__
# Numéro et date de départ (champ 22 de /proc/PID/stat) : le PC ne tue ce numéro que s'il
# désigne encore CE script.
echo "$$ $(cut -d' ' -f22 /proc/$$/stat 2>/dev/null)" > $D/soutenu.pid
T=timeout
command -v timeout >/dev/null 2>&1 || T=
av() { echo "$*" >> $O/avancement.txt; }
releve() {
  {
    echo "=== $1 | $(date +%s) | $(date +%H:%M:%S)"
    dumpsys battery 2>/dev/null | grep -E '^ *(AC powered|USB powered|Wireless powered|Dock powered|status|level|temperature|voltage|current now|Charge counter): '
    dumpsys thermalservice 2>/dev/null | grep -E 'Thermal Status|emperatures|Temperature\{.*mName=(SKIN|BAT|AP),'
    for q in $(pidof vq_fast_bench 2>/dev/null); do
      echo "processus $(grep -E '^(VmRSS|VmHWM|Threads):' /proc/$q/status 2>/dev/null | tr '\t\n' '  ' | tr -s ' ')"
    done
    for p in /sys/devices/system/cpu/cpufreq/policy*; do
      [ -d "$p" ] || continue
      echo "frequence ${p##*/} coeurs $(cat $p/related_cpus 2>/dev/null | tr ' ' ',') cur $(cat $p/scaling_cur_freq 2>/dev/null) max_permis $(cat $p/scaling_max_freq 2>/dev/null) max_nominal $(cat $p/cpuinfo_max_freq 2>/dev/null)"
    done
  } >> $O/releves.txt 2>/dev/null
}
cp $D/plan.txt $O/plan.txt
echo "# releves v2" > $O/releves.txt
av "DEBUT $(date +%s)"
./vq_fast_bench info --out $O > $O/info_console.txt 2>&1 < /dev/null
releve "avant"
while read lab secs args; do
  case "$lab" in ''|'#'*) continue ;; esac
  if [ -e $D/STOP ]; then av "ARRET_DEMANDE $lab $(date +%s)"; break; fi
  if [ ! -x $D/vq_fast_bench ]; then av "BINAIRE_ABSENT $lab $(date +%s)"; break; fi
  t0=$(date +%s)
  av "debut $lab $t0"
  if [ -n "$T" ]; then
    $T -k 5 $((secs + 45)) ./vq_fast_bench realtime --capture $D/extrait --seconds $secs --label $lab --out $O $args > $O/${lab}_console.txt 2>&1 < /dev/null &
  else
    ./vq_fast_bench realtime --capture $D/extrait --seconds $secs --label $lab --out $O $args > $O/${lab}_console.txt 2>&1 < /dev/null &
  fi
  bp=$!
  n=0
  while kill -0 $bp 2>/dev/null; do
    sleep 1
    n=$((n + 1))
    if [ $((n % R)) -eq 0 ]; then releve "$lab +${n}s"; fi
  done
  wait $bp
  rc=$?
  t1=$(date +%s)
  av "fin $lab $t1 rc=$rc mur_s=$((t1 - t0))"
  releve "$lab fin"
  if [ $rc -ne 0 ]; then echo "$lab $rc" >> $O/echecs.txt; fi
done < $D/plan.txt
releve "fin"
rm -f $D/vq_fast_bench
rm -rf $D/extrait
av "FIN $(date +%s)"
rm -f $D/soutenu.pid
EOS
}

# Plan : une ligne « étiquette secondes options… » par passe, dans $1 ; durée estimée dans
# plan_est_s, passes écartées par --minutes dans $2.
build_plan() {
  local f="$1" nr="$2" n=0 item fr cnt eq k lab v
  : > "$f"; : > "$nr"
  local budget=$(( minutes * 60 )) cum=$FIXED_S
  plan_est_s=$FIXED_S; plan_n=0; plan_nr=0
  add() { # étiquette secondes options
    local c=$(( $2 + PASS_OVERHEAD_S ))
    if [ "$budget" -gt 0 ] && [ $(( cum + c )) -gt "$budget" ]; then
      printf '%s %s %s\n' "$1" "$2" "$3" >> "$nr"; plan_nr=$((plan_nr + 1)); return
    fi
    cum=$(( cum + c )); printf '%s %s %s\n' "$1" "$2" "$3" >> "$f"; plan_n=$((plan_n + 1))
  }
  for item in ${plan_spec//,/ }; do
    fr="${item%%:*}"; cnt="${item#*:}"; eq=0
    [ "$item" != "$fr" ] || { echo "--plan : « $item » : FILS[e]:PASSES attendu" >&2; return 64; }
    case "$fr" in *e) eq=1; fr="${fr%e}" ;; esac
    case "$fr$cnt" in ''|*[!0-9]*) echo "--plan : « $item » illisible" >&2; return 64 ;; esac
    [ "$fr" -ge 1 ] && [ "$fr" -le 8 ] && [ "$cnt" -ge 1 ] || { echo "--plan : « $item » : 1 à 8 fils, au moins une passe" >&2; return 64; }
    for ((k = 1; k <= cnt; k++)); do
      n=$((n + 1))
      lab=$(printf 's%02d_f%s%s' "$n" "$fr" "$([ "$eq" = 1 ] && echo _egal)")
      add "$lab" "$passe_s" "--speed 1 --front-threads $fr$([ "$eq" = 1 ] && echo " --neighbor-eq")"
    done
  done
  if [ "$sweep_spec" != aucun ]; then
    for fr in ${sweep_fils//,/ }; do
      case "$fr" in ''|*[!0-9]*) echo "--balayage-fils : « $fr » illisible" >&2; return 64 ;; esac
      for v in ${sweep_spec//,/ }; do
        [[ "$v" =~ ^[0-9]+(\.[0-9]+)?$ ]] || { echo "--balayage : « $v » illisible" >&2; return 64; }
        for eq in 0 1; do
          n=$((n + 1))
          lab=$(printf 'b%02d_v%s_f%s%s' "$n" "$v" "$fr" "$([ "$eq" = 1 ] && echo _egal)")
          add "$lab" "$sweep_s" "--speed $v --front-threads $fr$([ "$eq" = 1 ] && echo " --neighbor-eq")"
        done
      done
    done
  fi
  plan_est_s=$cum
  [ "$plan_n" -ge 1 ] || { echo "plan vide (--minutes trop court ?)" >&2; return 64; }
}

mmss() { printf '%d min %02d s' $(( $1 / 60 )) $(( $1 % 60 )); }

# Attend la fin du plan sur le téléphone. 0 : FIN ; 1 : script arrêté sans FIN ; 2 : liaison
# perdue ; 3 : attente maximale dépassée.
wait_soutenu() {
  local maxw="$1" start fails=0 last="" r line poll="${VQB_POLL_S:-15}"
  start=$(date +%s)
  if [ "$dry" = 1 ]; then
    A shell "tail -n 1 $DEV/out/avancement.txt 2>/dev/null; $SCRIPT_VIVANT; echo LIAISON_OK"
    log "[dry-run] (toutes les $poll s, jusqu'à la ligne FIN, au plus $(mmss "$maxw"))"
    return 0
  fi
  while true; do
    r=$(Q "tail -n 1 $DEV/out/avancement.txt 2>/dev/null; $SCRIPT_VIVANT; echo LIAISON_OK")
    if printf '%s\n' "$r" | grep -qx LIAISON_OK; then
      fails=0
      line=$(printf '%s\n' "$r" | grep -vE '^(LIAISON_OK|VIVANT( .*)?)$' | tail -n 1)
      if [ -n "$line" ] && [ "$line" != "$last" ]; then log "   téléphone : $line ($(( $(date +%s) - start )) s)"; last="$line"; fi
      case "$line" in FIN*) return 0 ;; esac
      if ! printf '%s\n' "$r" | grep -q '^VIVANT '; then
        sleep 2
        r=$(Q "tail -n 1 $DEV/out/avancement.txt 2>/dev/null")
        case "$r" in FIN*) log "   téléphone : $r"; return 0 ;; esac
        log "le script du téléphone s'est arrêté avant la fin (dernière ligne : ${r:-aucune})"; return 1
      fi
    else
      fails=$((fails + 1))
      log "   liaison adb sans réponse ($fails/3)"
      [ "$fails" -ge 3 ] && return 2
    fi
    if [ $(( $(date +%s) - start )) -gt "$maxw" ]; then log "attente maximale ($(mmss "$maxw")) dépassée"; return 3; fi
    sleep "$poll" & wait $!
  done
}

do_soutenu() {
  setup_out soutenu
  arm_trap
  log "== tenue soutenue FF1 sur l'appareil ($stamp) : sorties $out =="
  check_prep || return 3
  mkdir -p "$out/appareil"
  build_plan "$out/appareil/plan.txt" "$out/appareil/plan_non_lance.txt" || return 64
  local s; s=$(phone_script); s="${s//__RELEVE_S__/$releve_s}"
  printf '%s\n' "$s" > "$out/appareil/soutenu_appareil.sh"
  log "plan : $plan_n passe(s) (« $plan_spec », $passe_s s ; balayage « $sweep_spec » × fils « $sweep_fils », sans puis avec l'égaliseur, $sweep_s s) ; relevés toutes les $releve_s s"
  sed 's/^/   /' "$out/appareil/plan.txt" | tee -a "$journal"
  if [ "$plan_nr" -gt 0 ]; then
    log "borné par --minutes $minutes : $plan_nr passe(s) NOT RUN :"; sed 's/^/   NOT RUN /' "$out/appareil/plan_non_lance.txt" | tee -a "$journal"
  fi
  log "DURÉE ANNONCÉE : $(mmss "$plan_est_s") de connexion (CALCUL : passes + ${PASS_OVERHEAD_S} s chacune + ${FIXED_S} s de contrôles, envoi, rapatriement et nettoyage ; jusqu'à $(mmss $(( plan_est_s + (3 * plan_n + 8) / 2 ))) si le rapatriement doit se faire fichier par fichier)$([ "$detache" = 1 ] && echo " ; DÉTACHÉ : connexion ≈ 20 s au lancement, puis $(mmss $(( plan_est_s - FIXED_S ))) de plan sans liaison, puis ≈ 30 s au rapatrier")"
  local ex_bytes; ex_bytes=$(( $(wc -c < "$excerpt/luma.raw") + $(wc -c < "$android_bin") ))
  t0=$(date +%s)
  device_check "$ex_bytes" || return 3
  previous_check || return 3
  etat_set mode soutenu; etat_set prep "$prep"; etat_set debut_unix "$t0"; etat_set estimation_s "$plan_est_s"
  etat_set detache "$detache"; etat_set non_lance "$plan_nr"
  if ! push_common \
     || ! A push "$(cygpath -m "$out/appareil/soutenu_appareil.sh")" "$(cygpath -m "$out/appareil/plan.txt")" "$DEV/"; then
    log "envoi incomplet : soutenu arrêté"; status=1; finish_soutenu; return $?
  fi
  # Lancement DÉTACHÉ du terminal adb (nohup, setsid si présent) : le plan survit à la fin de
  # cette commande et à un débranchement ; le PC suit l'avancement par interrogations courtes.
  # Seul le sous-shell détaché porte les redirections : aucun descripteur de la session adb ne
  # reste ouvert, la commande rend la main aussitôt.
  A shell "rm -f $DEV/STOP; (cd $DEV && if command -v setsid >/dev/null 2>&1; then setsid nohup sh $DEV/soutenu_appareil.sh; else nohup sh $DEV/soutenu_appareil.sh; fi) > $DEV/out/soutenu_sortie.txt 2>&1 < /dev/null & echo LANCE"
  if [ "$dry" = 0 ]; then
    sleep 3
    if ! Q "$SCRIPT_VIVANT" | grep -q '^VIVANT ' \
       && ! Q "tail -n 1 $DEV/out/avancement.txt 2>/dev/null" | grep -q '^FIN'; then
      if link_alive; then log "le script du téléphone n'a pas démarré"
      else link_lost=1; log "LIAISON ADB PERDUE au lancement : le plan a pu démarrer ; rebrancher puis : research/tools/ff1_bench_phone.sh rapatrier --out $out"; fi
      status=1; finish_soutenu; return $?
    fi
  fi
  etat_set lance_unix "$(date +%s)"
  log "plan lancé sur le téléphone ($(date +%H:%M:%S)) ; fin annoncée vers $(date -d "@$(( $(date +%s) + plan_est_s - FIXED_S ))" +%H:%M:%S)"
  if [ "$detache" = 1 ]; then
    phone_dirty=0
    log "DÉTACHÉ : le plan tourne seul ; débrancher si voulu (les relevés notent la source d'alimentation),"
    log "  rebrancher après la fin annoncée, puis : research/tools/ff1_bench_phone.sh rapatrier --out $out"
    log "  (abandon : research/tools/ff1_bench_phone.sh rapatrier --out $out --attente-max 0 : arrête, rapatrie, nettoie)"
    [ "$dry" = 1 ] && { log "dry-run : rien n'a été exécuté"; return 0; }
    if serial_leak; then log "ÉCHEC : numéro de série retrouvé dans $out : code 9"; return 9; fi
    return 10
  fi
  local w; wait_soutenu $(( plan_est_s + 300 )); w=$?
  case "$w" in
    0) ;;
    1) status=1 ;;
    2) link_lost=1; status=1; log "LIAISON ADB PERDUE : le plan continue sur le téléphone ; rebrancher puis : research/tools/ff1_bench_phone.sh rapatrier --out $out" ;;
    3) status=1 ;;
  esac
  finish_soutenu
}

# Rapatriement, nettoyage vérifié, tableau et code de retour de `soutenu`.
finish_soutenu() {
  pull_out || status=1
  if cleanup_dev; then cleaned=1; etat_set nettoye 1; else cleaned=0; fi
  phone_dirty=0
  log "durée de connexion : $(( $(date +%s) - t0 )) s"
  [ "$dry" = 1 ] && { log "dry-run : rien n'a été exécuté"; return 0; }
  local tab="$depot/research/reports/data/ff1_L8_banc_S24/tableau.py"
  if ls "$out"/json/realtime_*.json >/dev/null 2>&1; then
    py "$tab" "$out/json" > "$out/tableau.md" 2>&1 || log "tableau.py en échec (voir $out/tableau.md)"
    masque < "$out/tableau.md" | tee -a "$journal"
    log "tableau : $out/tableau.md"
  else
    log "aucune passe rapatriée : pas de tableau"
  fi
  local ech=0
  if [ -s "$out/json/echecs.txt" ]; then ech=1; log "passes en échec (étiquette, code) : $(tr '\n' ';' < "$out/json/echecs.txt")"; fi
  if [ -f "$out/json/avancement.txt" ] && ! grep -q '^FIN' "$out/json/avancement.txt"; then status=1; log "plan inachevé sur le téléphone"; fi
  if [ "$cleaned" != 1 ]; then log "nettoyage du téléphone NON VÉRIFIÉ : code 5"; return 5; fi
  if serial_leak; then log "ÉCHEC : numéro de série retrouvé dans $out : code 9"; return 9; fi
  if [ "$status" != 0 ] || [ "$ech" = 1 ]; then log "soutenu incomplet ou passe en échec : code 1"; return 1; fi
  if [ "$(etat_get non_lance)" != "" ] && [ "$(etat_get non_lance)" != 0 ]; then log "plan borné par --minutes : passes NOT RUN ; code 6"; return 6; fi
  log "soutenu complet"
  return 0
}

# ---------------------------------------------------------------------------------------------
# rapatrier : reprise après détachement, coupure ou nettoyage non vérifié.
# ---------------------------------------------------------------------------------------------
do_rapatrier() {
  [ -n "$out" ] || { echo "rapatrier : --out DOSSIER exigé (celui du banc ; dossier NEUF pour un reliquat de provenance inconnue)" >&2; return 64; }
  local mode=reliquat
  if [ -f "$out/etat_banc.txt" ]; then
    mode=$(etat_get mode)
  elif [ -d "$out" ] && [ -n "$(ls -A "$out" 2>/dev/null)" ]; then
    echo "rapatrier : $out n'est ni le dossier d'un banc (etat_banc.txt absent) ni un dossier neuf ou vide" >&2; return 64
  fi
  # shellcheck disable=SC1091
  source "$depot/tools/env.sh"
  if [ -n "$adb_bin" ]; then ADB="$adb_bin"; else ADB="$ANDROID_HOME/platform-tools/adb"; fi
  # --dry-run : rien n'est écrit dans le dossier du banc (journal sur la console seulement),
  # aucune commande adb n'est lancée.
  if [ "$dry" = 1 ]; then journal=/dev/null; else mkdir -p "$out"; journal="$out/journal.txt"; fi
  arm_trap
  if [ "$mode" != reliquat ]; then
    prep=$(etat_get prep); host_bin="$prep/bin/vq_fast_bench.exe"; ref="$prep/reference_pc/stages_pc.json"
    neq=$(etat_get neighbor_eq); neq=${neq:-0}
    saut=$(etat_get saut); saut=${saut:-0}
    multi=$(etat_get multi); multi=${multi:-0}
    status=$(etat_get statut_etapes); status=${status:-0}
    partial=$(etat_get partiel); partial=${partial:-0}
    pin_fail=$(etat_get epinglage_echec); pin_fail=${pin_fail:-0}
    repro_fail=$(etat_get non_reproductible); repro_fail=${repro_fail:-0}
    [ "$(etat_get liaison_perdue)" = 1 ] && partial=1
  fi
  t0=$(date +%s)
  log "== rapatrier ($(date +%Y%m%d-%H%M%S)) : $mode, $out$([ "$dry" = 1 ] && echo " (dry-run)") =="
  device_check 0 || return 3
  local q="if [ -d $DEV ]; then echo PRESENT; cat $DEV/origine.txt 2>/dev/null; $SCRIPT_VIVANT; fi; echo LIAISON_OK"
  local present
  if [ "$dry" = 1 ]; then
    A shell "$q"
    log "[dry-run] (hypothèse : dossier PRESENT$([ "$mode" = soutenu ] && echo ", plan en cours"))"
    present=$'PRESENT\nLIAISON_OK'
  else
    phone_dirty=1
    present=$(Q "$q")
    printf '%s\n' "$present" | grep -qx LIAISON_OK || { log "liaison adb sans réponse : rebrancher et relancer la même commande"; return 5; }
  fi
  if [ "$mode" = reliquat ]; then
    etat_set mode reliquat; etat_set debut_unix "$t0"
    if printf '%s\n' "$present" | grep -qx PRESENT; then
      log "reliquat sur le téléphone : $(printf '%s\n' "$present" | grep -E '^(out|mode) ' | tr '\n' ' ')$(printf '%s\n' "$present" | grep -q '^VIVANT ' && echo "(script du soutenu EN COURS : arrêté)")"
    fi
  fi
  if ! printf '%s\n' "$present" | grep -qx PRESENT; then
    log "$DEV absent du téléphone : rien à rapatrier"
  elif [ "$mode" = soutenu ]; then
    local est lance maxw
    est=$(etat_get estimation_s); lance=$(etat_get lance_unix)
    # --attente-max S : au plus S secondes (0 : abandon, le plan est arrêté au nettoyage) ;
    # par défaut, jusqu'à la fin annoncée + 10 min.
    maxw="$attente_max"
    if [ -z "$maxw" ]; then
      maxw=600
      if [ -n "${est:-}" ] && [ -n "${lance:-}" ]; then
        maxw=$(( lance + est + 600 - $(date +%s) )); [ "$maxw" -gt 60 ] || maxw=60
      fi
    fi
    if [ "$maxw" = 0 ]; then
      log "--attente-max 0 : abandon, le plan est arrêté sans attendre"; status=1
    else
      log "attente de la fin du plan (au plus $(mmss "$maxw"))"
      local w; wait_soutenu "$maxw"; w=$?
      [ "$w" = 0 ] || status=1
    fi
  fi
  case "$mode" in
    soutenu) finish_soutenu ;;
    reliquat) finish_reliquat ;;
    *) if [ "$multi" = 1 ]; then finish_multi; else finish_run; fi ;;
  esac
}

# Reliquat de provenance inconnue : rapatriement, nettoyage vérifié, rien à comparer.
finish_reliquat() {
  pull_out || status=1
  if cleanup_dev; then cleaned=1; etat_set nettoye 1; else cleaned=0; fi
  phone_dirty=0
  [ "$dry" = 1 ] && { log "dry-run : rien n'a été exécuté"; return 0; }
  if [ "$cleaned" != 1 ]; then log "nettoyage du téléphone NON VÉRIFIÉ : code 5"; return 5; fi
  if serial_leak; then log "ÉCHEC : numéro de série retrouvé dans $out : code 9"; return 9; fi
  if [ "$status" != 0 ]; then log "reliquat rapatrié en partie seulement, téléphone nettoyé : code 1"; return 1; fi
  log "reliquat rapatrié dans $out/json, téléphone nettoyé"
  return 0
}

case "$cmd" in
  -h|--help) usage; exit 0 ;;
  prepare) do_prepare ;;
  verifier)
    journal=/dev/null
    if [ "$multi" = 1 ]; then check_prep_multi; else check_prep; fi; rc=$?
    exit "$rc" ;;
  run) do_run; exit $? ;;
  soutenu) do_soutenu; exit $? ;;
  rapatrier) do_rapatrier; exit $? ;;
  *) usage; exit 64 ;;
esac
