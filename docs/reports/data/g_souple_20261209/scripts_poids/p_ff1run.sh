#!/usr/bin/env bash
# REC-G-22 (DIAGNOSTIC) : ff1-run --neighbor-eq --codes affiche avec la pondération (charges fausses,
# identité, vidage souple VQ_DIAG_SOUPLE), rapport fast-decode de la pondération.
# Usage : p_ff1run.sh <prise> <capture> <fichier émis> <tx_log.jsonl>
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 3).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
P=$TRAVAIL/poids; LR=$P/target-labreplay/release/ff1-labreplay
N=$1; CAP=$2; F=$3; TX=$4
O=$P/ff1/$N; rm -rf "$O"; mkdir -p "$O"
env -u VQ_DIAG_DUMP -u VQ_DIAG_RULER_SEARCH -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR \
  RAYON_NUM_THREADS=${FILS:-3} VQ_DIAG_POIDS=1 VQ_DIAG_PURITY=0.70 "VQ_DIAG_SOUPLE=$O/v" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
  --fast-decode "$P/runs/poids/$N/dec/rapport" > "$O/run.log" 2>&1
rc=$?
[ -d "$O/v" ] && gzip -f "$O"/v/*.csv
mkdir -p "$P/journal"; echo "ff1-run poids $N code $rc $(tail -1 "$O/time.txt")" >> "$P/journal/journal.txt"
