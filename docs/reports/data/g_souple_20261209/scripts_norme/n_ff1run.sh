#!/usr/bin/env bash
# REC-G-22, contrôle B2 (DIAGNOSTIC) : ff1-run --neighbor-eq --codes affiche avec la moyenne normalisée
# (charges fausses, identité au produit rejoué), rapport fast-decode de la même variante.
# Usage : n_ff1run.sh <prise> <capture> <fichier émis> <tx_log.jsonl>
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 2).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
P=$TRAVAIL/norme; LR=$P/target-labreplay/release/ff1-labreplay
N=$1; CAP=$2; F=$3; TX=$4
O=$P/ff1/$N; rm -rf "$O"; mkdir -p "$O"
env -u VQ_DIAG_DUMP -u VQ_DIAG_RULER_SEARCH -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_SOUPLE -u VQ_DIAG_POIDS \
  -u VQ_DIAG_ECHELLE RAYON_NUM_THREADS=${FILS:-2} VQ_DIAG_POIDS_NORM=1 VQ_DIAG_PURITY=0.70 /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
  --fast-decode "$P/runs/norme/$N/dec/rapport" > "$O/run.log" 2>&1
rc=$?
mkdir -p "$P/journal"; echo "ff1-run norme $N code $rc $(tail -1 "$O/time.txt")" >> "$P/journal/journal.txt"
