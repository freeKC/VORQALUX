#!/usr/bin/env bash
# REC-G-21 (DIAGNOSTIC) : ff1-labreplay ff1-run --neighbor-eq --codes affiche, comme l'étude de pureté
# (p_ff1run.sh), avec le binaire rustiné.
# Usage : r_ff1run.sh <mode> <seuil|ref> <prise> <capture> <fichier émis> <tx_log.jsonl> [rapport fast-decode]
#   mode decompte : VQ_DIAG_RANGEES (front) et VQ_DIAG_RANGEES_ERR (ff1-run) posées, sortie runs/<seuil>/<prise>
#   mode identite : AUCUNE variable de diagnostic, sortie identite/<binaire>/<prise>
#   seuil ref = pas de VQ_DIAG_PURITY (0,95 du produit) ; sinon VQ_DIAG_PURITY=<seuil>.
#   Rapport fast-decode par défaut : celui de l'étude de pureté au même seuil.
# Variables : TRAVAIL (dossier de l'enquête G), LR (binaire ff1-labreplay, défaut : celui de rangees),
#   NOM_LR (étiquette du binaire en mode identite), FILS (fils rayon, défaut 3).
set -u
W=${TRAVAIL:?definir TRAVAIL}; R=$W/rangees
LR=${LR:-$R/target-labreplay/release/ff1-labreplay}
M=$1; S=$2; N=$3; CAP=$4; F=$5; TX=$6; FD=${7:-$W/purete/runs/$S/$N/dec/rapport}
case $M in
  decompte) O=$R/runs/$S/$N; EV=("VQ_DIAG_RANGEES=$O/rangees_front.csv" "VQ_DIAG_RANGEES_ERR=$O/rangees_err.csv") ;;
  identite) O=$R/identite/${NOM_LR:-rustine}/$S/$N; EV=() ;;
  *) echo "mode inconnu $M"; exit 2 ;;
esac
[ "$S" = ref ] || EV+=("VQ_DIAG_PURITY=$S")
# Périmètre réduit le 2026-12-09 pendant le lot (coût) : GC-E5 et GC-E5p au seuil 0,80 non lancés.
if [ "$M" = decompte ] && [ "$S" = 0.80 ] && { [ "$N" = GC-E5 ] || [ "$N" = GC-E5p ]; }; then
  mkdir -p "$R/journal"; echo "$M $S $N NOT RUN (perimetre reduit)" >> "$R/journal/ff1run.txt"; exit 0
fi
rm -rf "$O"; mkdir -p "$O"
FDO=(); [ -d "$FD" ] && FDO=(--fast-decode "$FD")
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR \
  RAYON_NUM_THREADS=${FILS:-3} "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
  "${FDO[@]}" > "$O/run.log" 2>&1
rc=$?
for f in rangees_front.csv rangees_err.csv; do [ -f "$O/$f" ] && gzip -f "$O/$f"; done
mkdir -p "$R/journal"
echo "$M $S $N code $rc $(tail -1 "$O/time.txt") ${NOM_LR:-rustine}" >> "$R/journal/ff1run.txt"
