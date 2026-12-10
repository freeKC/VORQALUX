#!/usr/bin/env bash
# Préalable de REC-G-22 (DIAGNOSTIC) : ff1-run --neighbor-eq --codes affiche avec le vidage souple
# (VQ_DIAG_SOUPLE), rapport fast-decode de l'étude de pureté au même seuil.
# Usage : s_ff1run.sh <souple|identite> <ref|0.90|0.80|0.70> <prise> <capture> <fichier émis> <tx_log.jsonl>
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 3).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
S=$TRAVAIL/souple; LR=$S/target-labreplay/release/ff1-labreplay
M=$1; T=$2; N=$3; CAP=$4; F=$5; TX=$6
case $M in
  souple) O=$S/runs/$T/$N; EV=("VQ_DIAG_SOUPLE=$O/v") ;;
  identite) O=$S/identite/$T/$N; EV=() ;;
  *) exit 2 ;;
esac
[ "$T" = ref ] || EV+=("VQ_DIAG_PURITY=$T")
rm -rf "$O"; mkdir -p "$O"
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_SOUPLE \
  RAYON_NUM_THREADS=${FILS:-3} "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
  --fast-decode "$TRAVAIL/purete/runs/$T/$N/dec/rapport" > "$O/run.log" 2>&1
rc=$?
[ -d "$O/v" ] && gzip -f "$O"/v/*.csv
mkdir -p "$S/journal"; echo "ff1-run $M $T $N code $rc $(tail -1 "$O/time.txt")" >> "$S/journal/journal.txt"
