#!/usr/bin/env bash
# REC-G-22 (DIAGNOSTIC) : fast-decode --neighbor-eq avec la pondération des rangées par leur pureté
# (VQ_DIAG_POIDS, rangées admises dès 0,70 : VQ_DIAG_PURITY=0.70) ; forme sans : aucune variable.
# Usage : p_decode.sh <poids|sans> <prise> <capture> <SHA-256 attendu>
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 3).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
P=$TRAVAIL/poids; VQ=$P/target-vorqalux/release/vorqalux
M=$1; N=$2; CAP=$3; SHA=$4
O=$P/runs/$M/$N; rm -rf "$O"; mkdir -p "$O"
case $M in poids) EV=(VQ_DIAG_POIDS=1 VQ_DIAG_PURITY=0.70) ;; sans) EV=() ;; *) exit 2 ;; esac
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_RULER_SEARCH -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR \
  -u VQ_DIAG_SOUPLE -u VQ_DIAG_POIDS RAYON_NUM_THREADS=${FILS:-3} "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads ${FILS:-3} --out "$O/dec" --force > "$O/dec.log" 2>&1
rc=$?
F=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
[ -n "$F" ] && sha256sum "$F" | cut -d' ' -f1 > "$O/sha_fichier.txt"
rm -rf "$O/dec/store"
mkdir -p "$P/journal"; echo "fast-decode $M $N code $rc $(tail -1 "$O/time.txt")" >> "$P/journal/journal.txt"
