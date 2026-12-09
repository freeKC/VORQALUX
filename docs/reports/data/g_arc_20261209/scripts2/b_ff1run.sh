#!/usr/bin/env bash
# Seconde variante (DIAGNOSTIC, POSTÉRIEUR aux décodages comparatifs) : ff1-run --neighbor-eq --codes affiche
# sur un décodage avec recalage, pour compter charges fausses et identité des états.
# Usage : b_ff1run.sh <forme pur|oracle|image> <ref|0.70> <prise> <capture> <fichier émis> <tx_log> [profil]
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 4).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
B=$TRAVAIL/arc2; LR=$B/target-labreplay/release/ff1-labreplay
M=$1; S=$2; N=$3; CAP=$4; F=$5; TX=$6; PROF=${7:-}
O=$B/ff1/$M/$S/$N; rm -rf "$O"; mkdir -p "$O"
case $M in pur) EV=(VQ_DIAG_RULER_PUR=1) ;; oracle) EV=("VQ_DIAG_RULER_PROFILE=$PROF") ;; image) EV=(VQ_DIAG_RULER_SEARCH=1) ;; *) exit 2 ;; esac
[ "$S" = ref ] || EV+=("VQ_DIAG_PURITY=$S")
env -u VQ_DIAG_PURITY -u VQ_DIAG_RULER_SEARCH -u VQ_DIAG_RULER_ARC -u VQ_DIAG_RULER_PUR -u VQ_DIAG_PUR_SWEEP \
  -u VQ_DIAG_RULER_PROFILE -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_ARC_DUMP -u VQ_DIAG_DUMP \
  RAYON_NUM_THREADS=${FILS:-4} "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
  --fast-decode "$B/runs_b/$M/$S/$N/dec/rapport" > "$O/run.log" 2>&1
echo "ff1-run $M $S $N code $? $(tail -1 "$O/time.txt")" >> "$B/journal/journal.txt"
