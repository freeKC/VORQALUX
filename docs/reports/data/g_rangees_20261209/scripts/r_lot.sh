#!/usr/bin/env bash
# REC-G-21 (DIAGNOSTIC) : contrôle d'identité (sans variable) puis décomptes (variables posées).
# Variables : TRAVAIL (dossier de l'enquête G), DONNEES (bruts des séances, lecture seule),
#   FICHIERS (fichiers émis des séances B et C0).
set -u
W=${TRAVAIL:?definir TRAVAIL}; R=$W/rangees; B=${DONNEES:?definir DONNEES}
H=$W/hors_bruts/seanceG-20261206; F30=${FICHIERS:?definir FICHIERS}/f30m.bin
X=$R/scripts/r_ff1run.sh; mkdir -p "$R/journal"
cap() { case $1 in F-r3) ls -d $B/seanceB-20261204/F-r3/s1_F-r3_* ;; *) ls -d $B/seanceG-20261206/$1/capture/s1_${1}_* ;; esac; }
emis() { case $1 in F-r3) echo "$F30 $B/seanceB-20261204/F-r3/tx_log.jsonl" ;;
  GA-*) echo "$H/gA_12m.bin $H/$1/tx_log.jsonl" ;; *) echo "$H/gC_512k.bin $H/$1/tx_log.jsonl" ;; esac; }
echo "DEBUT $(date -Is)" >> "$R/journal/ff1run.txt"
# 1. Contrôle d'identité : aucune variable de diagnostic.
"$X" identite ref F-r3 "$(cap F-r3)" $(emis F-r3) &
"$X" identite ref GC-E5p "$(cap GC-E5p)" $(emis GC-E5p) &
LR=$W/purete/target-labreplay-diag/release/ff1-labreplay NOM_LR=purete "$X" identite ref GC-E5p "$(cap GC-E5p)" $(emis GC-E5p) &
wait
O=$R/identite/fastdecode/GC-E5p; rm -rf "$O"; mkdir -p "$O"
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR RAYON_NUM_THREADS=4 /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$R/target-vorqalux/release/vorqalux" fast-decode --capture "$(cap GC-E5p)" \
  --expect-sha256 f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0 --neighbor-eq --threads 4 \
  --out "$O/dec" --force > "$O/dec.log" 2>&1
echo "identite fast-decode GC-E5p code $? $(tail -1 "$O/time.txt")" >> "$R/journal/ff1run.txt"
rm -rf "$O/dec/store"
echo "IDENTITE_FINIE $(date -Is)" >> "$R/journal/ff1run.txt"
# 2. Décomptes (acceptation REC-G-21 d'abord, puis 0,90 sur GC-E3 et GA-E3, puis GC-E5 et GC-E5p).
J=$R/journal/jobs.txt; : > "$J"
for s in ref 0.80 0.70; do for p in GC-E3 GA-E3 GC-E1 F-r3; do echo "decompte $s $p $(cap $p) $(emis $p)" >> "$J"; done; done
for p in GC-E3 GA-E3; do echo "decompte 0.90 $p $(cap $p) $(emis $p)" >> "$J"; done
for s in ref 0.80 0.70; do for p in GC-E5 GC-E5p; do echo "decompte $s $p $(cap $p) $(emis $p)" >> "$J"; done; done
xargs -P 3 -L 1 "$X" < "$J"
echo "FIN $(date -Is)" >> "$R/journal/ff1run.txt"
