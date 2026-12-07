#!/usr/bin/env bash
# Étude de pureté (DIAGNOSTIC) : ff1-labreplay ff1-run --neighbor-eq (rejeu avec régénération des
# états émis, GMI par type, accord avec le rapport fast-decode du MÊME seuil), front de diagnostic.
# Usage : p_ff1run.sh <seuil|ref> <prise> <dossier de capture> <fichier émis> <tx_log.jsonl>
set -u
# Variables à définir : TRAVAIL (<travail>), DONNEES (<données>), CHAINE (chaîne Rust), FICHIERS (fichiers émis).
W=$TRAVAIL; P=$W/purete; LR=$P/target-labreplay-diag/release/ff1-labreplay
S=$1; N=$2; CAP=$3; F=$4; TX=$5
O=$P/ff1run/$S/$N; rm -rf "$O"; mkdir -p "$O"
if [ "$S" = ref ]; then EV=(); else EV=("VQ_DIAG_PURITY=$S"); fi
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  RAYON_NUM_THREADS=4 "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
  --fast-decode "$P/runs/$S/$N/dec/rapport" > "$O/run.log" 2>&1
echo "$S $N code $? $(tail -1 "$O/time.txt")" >> "$P/ff1run/journal.txt"
