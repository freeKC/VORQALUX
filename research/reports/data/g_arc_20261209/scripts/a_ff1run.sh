#!/usr/bin/env bash
# REC-G-21 appliqué aux décodages avec variante (DIAGNOSTIC) : ff1-run --neighbor-eq --codes affiche,
# VQ_DIAG_RULER_ARC posée, vidages par rangée (VQ_DIAG_RANGEES, VQ_DIAG_RANGEES_ERR), rapport fast-decode
# de la variante au même seuil. Mode identite : AUCUNE variable, sortie identite/<prise>.
# Usage : a_ff1run.sh <arc|identite> <ref|0.70> <prise> <capture> <fichier émis> <tx_log.jsonl> [rapport]
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 3).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
A=$TRAVAIL/arc; LR=$A/target-labreplay/release/ff1-labreplay
M=$1; S=$2; N=$3; CAP=$4; F=$5; TX=$6; FD=${7:-$A/runs_arc/$S/$N/dec/rapport}
case $M in
  arc) O=$A/ff1/$S/$N; EV=("VQ_DIAG_RULER_ARC=1" "VQ_DIAG_RANGEES=$O/rangees_front.csv" "VQ_DIAG_RANGEES_ERR=$O/rangees_err.csv")
       [ "$S" = ref ] || EV+=("VQ_DIAG_PURITY=$S") ;;
  identite) O=$A/identite/ff1run/$N; EV=() ;;
  *) exit 2 ;;
esac
rm -rf "$O"; mkdir -p "$O"
FDO=(); [ -d "$FD" ] && FDO=(--fast-decode "$FD")
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_RULER_ARC -u VQ_DIAG_ARC_DUMP \
  RAYON_NUM_THREADS=${FILS:-3} "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche "${FDO[@]}" > "$O/run.log" 2>&1
rc=$?
for f in rangees_front.csv rangees_err.csv; do [ -f "$O/$f" ] && gzip -f "$O/$f"; done
mkdir -p "$A/journal"; echo "ff1-run $M $S $N code $rc $(tail -1 "$O/time.txt")" >> "$A/journal/journal.txt"
