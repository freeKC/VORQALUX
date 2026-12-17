#!/usr/bin/env bash
# Troisième variante (DIAGNOSTIC) : fast-decode --neighbor-eq au seuil du produit.
# Usage : c_decode.sh <purg|sans|sans2> <prise> <capture> <SHA-256 attendu>
#   purg : forme (ii) gardée (VQ_DIAG_RULER_PURG, vidages de la garde et du profil) ;
#   sans, sans2 : aucune variable (identité, répétition pour le bruit de répétition).
# Variables OBLIGATOIRES : TRAVAIL. FILS (défaut 3).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
C3=$TRAVAIL/arc3; VQ=$C3/target-vorqalux/release/vorqalux
M=$1; N=$2; CAP=$3; SHA=$4
O=$C3/runs_c/$M/ref/$N; rm -rf "$O"; mkdir -p "$O"
case $M in
  purg) EV=(VQ_DIAG_RULER_PURG=1 "VQ_DIAG_GUARD_DUMP=$O/garde.csv" "VQ_DIAG_ARC_DUMP=$O/arc.csv") ;;
  sans|sans2) EV=() ;;
  *) exit 2 ;;
esac
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_RULER_ARC -u VQ_DIAG_ARC_DUMP -u VQ_DIAG_RULER_PUR \
  -u VQ_DIAG_PUR_SWEEP -u VQ_DIAG_RULER_PROFILE -u VQ_DIAG_RULER_PURG -u VQ_DIAG_GUARD_DUMP \
  RAYON_NUM_THREADS=${FILS:-3} "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads ${FILS:-3} --out "$O/dec" --force > "$O/dec.log" 2>&1
rc=$?
F=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
[ -n "$F" ] && sha256sum "$F" | cut -d' ' -f1 > "$O/sha_fichier.txt"
rm -rf "$O/dec/store"; for f in garde.csv arc.csv; do [ -f "$O/$f" ] && gzip -f "$O/$f"; done
mkdir -p "$C3/journal"; echo "fast-decode $M $N code $rc $(tail -1 "$O/time.txt")" >> "$C3/journal/journal.txt"
