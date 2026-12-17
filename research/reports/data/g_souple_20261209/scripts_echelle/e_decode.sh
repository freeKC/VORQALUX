#!/usr/bin/env bash
# REC-G-22, contrôle B1 (DIAGNOSTIC) : fast-decode --neighbor-eq au seuil de pureté du produit (0,95,
# aucune variable de pureté), avec l'échelle des LLR multipliée par <facteur> avant l'arrondi en i8
# (VQ_DIAG_ECHELLE) ; « sans » : aucune variable (contrôle d'identité).
# Usage : e_decode.sh <facteur|sans> <prise> <capture> <SHA-256 attendu>
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 2).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
P=$TRAVAIL/echelle; VQ=$P/target-vorqalux/release/vorqalux
M=$1; N=$2; CAP=$3; SHA=$4
O=$P/runs/$M/$N; rm -rf "$O"; mkdir -p "$O"
case $M in sans) EV=() ;; 0.*|1.*) EV=("VQ_DIAG_ECHELLE=$M") ;; *) exit 2 ;; esac
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_RULER_SEARCH -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR \
  -u VQ_DIAG_SOUPLE -u VQ_DIAG_POIDS -u VQ_DIAG_ECHELLE RAYON_NUM_THREADS=${FILS:-2} "${EV[@]}" \
  /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads ${FILS:-2} --out "$O/dec" --force > "$O/dec.log" 2>&1
rc=$?
F=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
[ -n "$F" ] && sha256sum "$F" | cut -d' ' -f1 > "$O/sha_fichier.txt"
rm -rf "$O/dec/store"
mkdir -p "$P/journal"; echo "fast-decode $M $N code $rc $(tail -1 "$O/time.txt")" >> "$P/journal/journal.txt"
