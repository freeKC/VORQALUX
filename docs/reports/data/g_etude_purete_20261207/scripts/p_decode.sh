#!/usr/bin/env bash
# Étude de pureté (DIAGNOSTIC, postérieure aux mesures) : fast-decode --neighbor-eq comme le verdict,
# binaire de diagnostic (sources ec2a81c rustinées), seuil de pureté des rangées propres par
# VQ_DIAG_PURITY. Étiquette « ref » = AUCUNE variable de diagnostic (contrôle : doit redonner le
# décodage du binaire non rustiné).
# Usage : p_decode.sh <seuil|ref> <prise> <dossier de capture> <SHA-256 attendu> [options en plus]
set -u
# Variables à définir : TRAVAIL (<travail>), DONNEES (<données>), CHAINE (chaîne Rust), FICHIERS (fichiers émis).
W=$TRAVAIL; P=$W/purete; RX=$W/double_distance/target-diag/release/vorqalux
S=$1; N=$2; CAP=$3; SHA=$4; shift 4
O=$P/runs/$S/$N; rm -rf "$O"; mkdir -p "$O"
if [ "$S" = ref ]; then EV=(); else EV=("VQ_DIAG_PURITY=$S"); fi
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  RAYON_NUM_THREADS=4 "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$RX" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads 4 "$@" --out "$O/dec" --force > "$O/dec.log" 2>&1
rc=$?
(cd "$O/dec/rapport" 2>/dev/null && sha256sum codes.csv types.csv 2>/dev/null) > "$O/sha_rapport.txt"
F=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
if [ -n "$F" ]; then sha256sum "$F" | cut -d' ' -f1 > "$O/sha_fichier.txt"; fi
# Le magasin (symboles, fichier reconstruit) est effacé ; le rapport est gardé pour ff1-run.
rm -rf "$O/dec/store"
echo "$S $N code $rc $(tail -1 "$O/time.txt") $*" >> "$P/runs/journal.txt"
