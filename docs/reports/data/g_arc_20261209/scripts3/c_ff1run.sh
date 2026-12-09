#!/usr/bin/env bash
# Troisième variante (DIAGNOSTIC) : ff1-run --neighbor-eq --codes affiche avec la forme (ii) gardée ET
# l'instrument par rangée (REC-G-21 : VQ_DIAG_RANGEES, VQ_DIAG_RANGEES_ERR), seuil du produit, rapport
# fast-decode de la variante. Usage : c_ff1run.sh <prise> <capture> <fichier émis> <tx_log.jsonl>
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 3).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
C3=$TRAVAIL/arc3; LR=$C3/target-labreplay/release/ff1-labreplay
N=$1; CAP=$2; F=$3; TX=$4
O=$C3/ff1/ref/$N; rm -rf "$O"; mkdir -p "$O"
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_RULER_SEARCH -u VQ_DIAG_RULER_ARC -u VQ_DIAG_RULER_PUR -u VQ_DIAG_PUR_SWEEP \
  -u VQ_DIAG_RULER_PROFILE -u VQ_DIAG_GUARD_DUMP -u VQ_DIAG_ARC_DUMP \
  RAYON_NUM_THREADS=${FILS:-3} VQ_DIAG_RULER_PURG=1 "VQ_DIAG_RANGEES=$O/rangees_front.csv" "VQ_DIAG_RANGEES_ERR=$O/rangees_err.csv" \
  /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
  --fast-decode "$C3/runs_c/purg/ref/$N/dec/rapport" > "$O/run.log" 2>&1
rc=$?
for f in rangees_front.csv rangees_err.csv; do [ -f "$O/$f" ] && gzip -f "$O/$f"; done
mkdir -p "$C3/journal"; echo "ff1-run purg $N code $rc $(tail -1 "$O/time.txt")" >> "$C3/journal/journal.txt"
