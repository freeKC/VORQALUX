#!/usr/bin/env bash
# Seconde variante (DIAGNOSTIC) : fast-decode --neighbor-eq avec un recalage de la lecture des règles.
# Usage : b_decode.sh <forme> <ref|0.70> <prise> <capture> <SHA-256 attendu> [profil ORACLE]
#   forme balayage : lecture du produit + vidage du balayage de pureté (VQ_DIAG_PUR_SWEEP) ;
#   forme oracle   : profil fixé par prise (VQ_DIAG_RULER_PROFILE = 6e argument) ;
#   forme pur      : recalage estimé par image sur la pureté (VQ_DIAG_RULER_PUR) ;
#   forme image    : décalage constant par image au maximum d'amplitude (VQ_DIAG_RULER_SEARCH, § 8) ;
#   forme sans     : aucune variable (contrôle d'identité).
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G). FILS (défaut 3).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
B=$TRAVAIL/arc2; VQ=$B/target-vorqalux/release/vorqalux
M=$1; S=$2; N=$3; CAP=$4; SHA=$5; PROF=${6:-}
O=$B/runs_b/$M/$S/$N; rm -rf "$O"; mkdir -p "$O"
case $M in
  balayage) EV=("VQ_DIAG_PUR_SWEEP=$O/sweep.csv") ;;
  oracle) EV=("VQ_DIAG_RULER_PROFILE=$PROF") ; echo "$PROF" > "$O/profil.txt" ;;
  pur) EV=("VQ_DIAG_RULER_PUR=1" "VQ_DIAG_ARC_DUMP=$O/arc.csv") ;;
  image) EV=("VQ_DIAG_RULER_SEARCH=1") ;;
  sans) EV=() ;;
  *) exit 2 ;;
esac
[ "$S" = ref ] || EV+=("VQ_DIAG_PURITY=$S")
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_RULER_ARC -u VQ_DIAG_ARC_DUMP -u VQ_DIAG_RULER_PUR \
  -u VQ_DIAG_PUR_SWEEP -u VQ_DIAG_RULER_PROFILE \
  RAYON_NUM_THREADS=${FILS:-3} "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads ${FILS:-3} --out "$O/dec" --force > "$O/dec.log" 2>&1
rc=$?
F=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
[ -n "$F" ] && sha256sum "$F" | cut -d' ' -f1 > "$O/sha_fichier.txt"
rm -rf "$O/dec/store"; for f in sweep.csv arc.csv; do [ -f "$O/$f" ] && gzip -f "$O/$f"; done
mkdir -p "$B/journal"; echo "fast-decode $M $S $N code $rc $(tail -1 "$O/time.txt")" >> "$B/journal/journal.txt"
