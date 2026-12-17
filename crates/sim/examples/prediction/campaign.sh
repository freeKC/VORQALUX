#!/usr/bin/env bash
# Campagne de PRÉDICTION (SIMULATION vq-sim) du premier transfert physique.
# Rapport : research/reports/M3_prediction_physique.md.
#
# Usage : campaign.sh <binaire vq-prediction> <répertoire de travail> [jobs]
#   - jobs : nombre de processus simultanés (défaut 4), chacun mono-thread (RAYON_NUM_THREADS=1).
# Produit <travail>/jobs.txt (une exécution par ligne) et <travail>/results.jsonl (une ligne JSON
# par exécution). Les exécutions déjà présentes dans results.jsonl (même tag) sont sautées.
set -euo pipefail
BIN=${1:?binaire vq-prediction}
WORK=${2:?répertoire de travail}
JOBS=${3:-4}
mkdir -p "$WORK"
JOBFILE="$WORK/jobs.txt"
: > "$JOBFILE"

# Ajoute une exécution : tag unique (arguments normalisés) + arguments.
add() {
    local args="$*"
    local tag
    tag=$(echo "$args" | tr ' =' '_-' )
    echo "tag=$tag $args" >> "$JOBFILE"
}

# Transferts complets 1 Mio (C = 4, K = 1025), les plus longs d'abord.
for S in A B; do
    add mode=transfer screen=$S lanes=b seed=1 max_seconds=900
    for seed in 1 2; do
        add mode=transfer screen=$S lanes=bhvd seed=$seed max_seconds=900
    done
    add mode=transfer screen=$S lanes=bhvd cadence=slow seed=1 max_seconds=900
    add mode=transfer screen=$S lanes=bhvd occ=0.5 sigma=2.0 seed=1 max_seconds=900
done

# Taux par voie : 4 s simulées, 4 graines (phases écran/caméra différentes).
# Référence : 1080p30, occupation 0,7, sigma 1,0, bruit typ, exposition 1/120 s, voies BHVD.
for S in A B; do
  for seed in 1 2 3 4; do
    C="screen=$S seed=$seed seconds=4"
    for mode in "res=1080 fps=30" "res=2160 fps=30" "res=1080 fps=60"; do
        for occ in 0.5 0.6 0.7 0.8 0.9; do add $C $mode occ=$occ; done
    done
    for sg in 0.5 1.5 2.0 2.5 3.0; do add $C res=1080 fps=30 occ=0.7 sigma=$sg; done
    for sg in 0.5 1.5 2.0; do add $C res=1080 fps=30 occ=0.5 sigma=$sg; done
    for sg in 2.0 3.0 4.0; do add $C res=2160 fps=30 occ=0.7 sigma=$sg; done
    for nz in low high; do add $C res=1080 fps=30 occ=0.7 noise=$nz; done
    for nz in low high; do add $C res=1080 fps=30 occ=0.5 noise=$nz; done
    for ex in 0.000085 0.001 0.002083 0.004167 0.016667 0.033; do add $C res=1080 fps=30 occ=0.7 expo=$ex; done
    for ro in 0.005 0.010 0.030; do add $C res=1080 fps=30 occ=0.7 readout=$ro; done
    add $C res=1080 fps=30 occ=0.7 cadence=slow
    add $C res=1080 fps=30 occ=0.5 sigma=2.0 cadence=slow
    add $C res=1080 fps=30 occ=0.7 expo=0.016667 cadence=slow
    add $C res=1080 fps=30 occ=0.5 sigma=2.0
    add $C res=1080 fps=30 occ=0.7 lanes=b
    add $C res=1080 fps=30 occ=0.5 sigma=2.0 lanes=b
    add $C res=1080 fps=30 occ=0.7 vx=40 vy=-25
    add $C res=1080 fps=30 occ=0.7 vx=150 vy=-100
    add $C res=1080 fps=30 occ=0.7 vx=400 vy=-250
    add $C res=1080 fps=30 occ=0.7 resp=0.0005
    add $C res=1080 fps=30 occ=0.7 resp=0.010
    add $C res=1080 fps=30 occ=0.7 gamma=1.8
    add $C res=1080 fps=30 occ=0.7 gamma=2.6
    add $C res=1080 fps=30 occ=0.7 black=0.03 peak=0.6
    add $C res=1080 fps=30 occ=0.7 rot=12 yaw=25 pitch=-15
  done
done
# Échantillonnage physique (sous-pixels + Bayer + ISP) et PWM : très coûteux, écran B seulement,
# 1 s simulée.
for seed in 1 2; do
    add screen=B seed=$seed seconds=1 res=1080 fps=30 occ=0.7 structured=1
    add screen=B seed=$seed seconds=1 res=1080 fps=30 occ=0.7 structured=1 pwm=240
done
add screen=B seed=1 seconds=4 res=1080 fps=30 occ=0.7 pwm=240
add screen=A seed=1 seconds=4 res=1080 fps=30 occ=0.7 pwm=240

touch "$WORK/results.jsonl"
DONE=$(python3 -c "
import json,sys
for l in open('$WORK/results.jsonl'):
    try: print(json.loads(l)['tag'])
    except Exception: pass
" | sort -u)
TODO="$WORK/todo.txt"
: > "$TODO"
while read -r line; do
    tag=${line%% *}; tag=${tag#tag=}
    if ! grep -qxF "$tag" <<< "$DONE"; then echo "$line" >> "$TODO"; fi
done < "$JOBFILE"
echo "exécutions : $(wc -l < "$JOBFILE") au total, $(wc -l < "$TODO") à faire"

export BIN WORK
export RAYON_NUM_THREADS=1
# Chaque exécution écrit sa ligne JSON d'un bloc (flock) dans results.jsonl.
xargs -P "$JOBS" -L 1 bash -c '
    out=$(nice -n 10 "$BIN" "$@" work="$WORK/w" 2>>"$WORK/stderr.log") || true
    flock "$WORK/results.lock" bash -c "echo \"\$0\" >> \"$WORK/results.jsonl\"" "$out"
' _ < "$TODO"
echo "campagne terminée"
