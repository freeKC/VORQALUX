#!/usr/bin/env bash
# REC-G-21 (DIAGNOSTIC) : instrument par rangée appliqué à une NOUVELLE prise, en une commande.
# Usage : r_prise.sh <nom> <dossier de capture> <fichier émis> <tx_log.jsonl> [seuils]
#   seuils : parmi ref 0.90 0.80 0.70 (défaut : ref 0.80 0.70 ; ref = 0,95 du produit, sans variable).
# Pour chaque seuil : fast-decode --neighbor-eq (binaire rustiné, VQ_DIAG_PURITY), puis ff1-run
# --neighbor-eq --codes affiche avec VQ_DIAG_RANGEES et VQ_DIAG_RANGEES_ERR ; enfin r_resume.py.
# Sorties : <travail>/rangees/prises/<nom>/ : fd/ (rapports fast-decode), runs/ (rejeux, vidages
# gzip), resume/ (decompte.csv, croisement.csv, etats_en_baisse_detail.csv, front_issues.csv),
# journal.txt (codes de retour, durées).
# Variables : TRAVAIL (dossier de l'enquête G), OPTIONS (options ajoutées aux deux commandes, par
#   exemple --experimental-codes), FILS (fils, défaut 4).
set -u
W=${TRAVAIL:?definir TRAVAIL}; R=$W/rangees
N=$1; CAP=$2; F=$3; TX=$4; shift 4; SEUILS=${*:-ref 0.80 0.70}
P=$R/prises/$N; mkdir -p "$P"; J=$P/journal.txt
LR=$R/target-labreplay/release/ff1-labreplay; VQ=$R/target-vorqalux/release/vorqalux
SHA=$(sha256sum "$F" | cut -d' ' -f1); T=${FILS:-4}
SANS=(-u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN
      -u VQ_DIAG_RULER_SEARCH -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR)
echo "DEBUT $N $(date -Is) fichier $SHA" >> "$J"
for s in $SEUILS; do
  EV=(); [ "$s" = ref ] || EV=("VQ_DIAG_PURITY=$s")
  D=$P/fd/$s/$N; rm -rf "$D"; mkdir -p "$D"
  env "${SANS[@]}" RAYON_NUM_THREADS=$T "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$D/time.txt" \
    "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads $T ${OPTIONS:-} \
    --out "$D/dec" --force > "$D/dec.log" 2>&1
  echo "fast-decode $s code $? $(tail -1 "$D/time.txt")" >> "$J"
  rm -rf "$D/dec/store"
  O=$P/runs/$s/$N; rm -rf "$O"; mkdir -p "$O"
  env "${SANS[@]}" RAYON_NUM_THREADS=$T "${EV[@]}" VQ_DIAG_RANGEES="$O/rangees_front.csv" \
    VQ_DIAG_RANGEES_ERR="$O/rangees_err.csv" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
    "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
    --fast-decode "$D/dec/rapport" ${OPTIONS:-} > "$O/run.log" 2>&1
  echo "ff1-run $s code $? $(tail -1 "$O/time.txt")" >> "$J"
  for f in rangees_front.csv rangees_err.csv; do [ -f "$O/$f" ] && gzip -f "$O/$f"; done
done
python3 -I "$R/scripts/r_resume.py" "$P/runs" "$P/fd" "$P/resume"
echo "FIN $N $(date -Is) resume code $?" >> "$J"
