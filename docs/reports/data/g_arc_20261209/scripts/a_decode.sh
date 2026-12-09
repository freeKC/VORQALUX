#!/usr/bin/env bash
# REC-G-14 / REC-G-23 (DIAGNOSTIC) : fast-decode --neighbor-eq avec la variante « arc » (recalage de la
# lecture des règles par rangée et par côté, VQ_DIAG_RULER_ARC) au seuil du produit (ref) ou 0,70.
# Usage : a_decode.sh <ref|0.70> <prise> <capture> <SHA-256 attendu> [options]
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G). FILS (défaut 4).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
A=$TRAVAIL/arc; VQ=$A/target-vorqalux/release/vorqalux
S=$1; N=$2; CAP=$3; SHA=$4; shift 4
O=$A/runs_arc/$S/$N; rm -rf "$O"; mkdir -p "$O"
EV=("VQ_DIAG_RULER_ARC=1" "VQ_DIAG_ARC_DUMP=$O/arc.csv"); [ "$S" = ref ] || EV+=("VQ_DIAG_PURITY=$S")
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_RULER_ARC -u VQ_DIAG_ARC_DUMP \
  RAYON_NUM_THREADS=${FILS:-4} "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads ${FILS:-4} "$@" --out "$O/dec" --force > "$O/dec.log" 2>&1
rc=$?
F=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
[ -n "$F" ] && sha256sum "$F" | cut -d' ' -f1 > "$O/sha_fichier.txt"
rm -rf "$O/dec/store"; gzip -f "$O/arc.csv" 2>/dev/null
mkdir -p "$A/journal"; echo "fast-decode arc $S $N code $rc $(tail -1 "$O/time.txt")" >> "$A/journal/journal.txt"
