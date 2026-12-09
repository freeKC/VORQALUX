#!/usr/bin/env bash
# REC-G-14 / REC-G-23 (DIAGNOSTIC) : contrôle d'identité (sans variable), décodages avec la variante,
# puis rejeux ff1-run avec l'instrument par rangée (REC-G-21) sur GC-E3 et GA-E3, enfin GC-E5.
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G), DONNEES (bruts, lecture seule),
#   FICHIERS (fichiers émis des séances B et C0).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"; : "${FICHIERS:?définir FICHIERS}"
export TRAVAIL
A=$TRAVAIL/arc; H=$TRAVAIL/hors_bruts/seanceG-20261206; X=$A/scripts
SG=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0; SA=fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287
cap() { case $1 in F-r3) ls -d $DONNEES/seanceB-20261204/F-r3/s1_F-r3_* ;; *) ls -d $DONNEES/seanceG-20261206/$1/capture/s1_${1}_* ;; esac; }
sha() { case $1 in GA-*) echo $SA ;; *) echo $SG ;; esac; }
emis() { case $1 in F-r3) echo "$FICHIERS/f30m.bin $DONNEES/seanceB-20261204/F-r3/tx_log.jsonl" ;;
  GA-*) echo "$H/gA_12m.bin $H/$1/tx_log.jsonl" ;; *) echo "$H/gC_512k.bin $H/$1/tx_log.jsonl" ;; esac; }
mkdir -p "$A/journal"; J=$A/journal/journal.txt; echo "DEBUT $(date -Is)" >> "$J"
# 1. Identité : aucune variable.
O=$A/identite/fastdecode/GC-E5p; rm -rf "$O"; mkdir -p "$O"
env -u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH \
  -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_RULER_ARC -u VQ_DIAG_ARC_DUMP RAYON_NUM_THREADS=4 \
  "$A/target-vorqalux/release/vorqalux" fast-decode --capture "$(cap GC-E5p)" --expect-sha256 $SG --neighbor-eq --threads 4 \
  --out "$O/dec" --force > "$O/dec.log" 2>&1
echo "identite fast-decode GC-E5p code $?" >> "$J"; rm -rf "$O/dec/store"
"$X/a_ff1run.sh" identite ref F-r3 "$(cap F-r3)" $(emis F-r3) "$TRAVAIL/purete/runs/ref/F-r3/dec/rapport" &
# 2. Décodages avec la variante (3 à la fois).
L=$A/journal/jobs_fd.txt; : > "$L"
for p in GC-E5 GC-E5p GC-E4; do echo "ref $p $(cap $p) $(sha $p)" >> "$L"; done
for p in GC-E5 GC-E3; do echo "0.70 $p $(cap $p) $(sha $p)" >> "$L"; done
for p in GC-E3 GA-E3; do echo "ref $p $(cap $p) $(sha $p)" >> "$L"; done
for p in GA-E3 GC-E5p; do echo "0.70 $p $(cap $p) $(sha $p)" >> "$L"; done
FILS=3 xargs -P 2 -L 1 "$X/a_decode.sh" < "$L"
wait
echo "DECODAGES_FINIS $(date -Is)" >> "$J"
# 3. Instrument par rangée sur les décodages avec variante.
L=$A/journal/jobs_ff1.txt; : > "$L"
for s in ref 0.70; do for p in GC-E3 GA-E3; do echo "arc $s $p $(cap $p) $(emis $p)" >> "$L"; done; done
echo "arc ref GC-E5 $(cap GC-E5) $(emis GC-E5)" >> "$L"
xargs -P 3 -L 1 "$X/a_ff1run.sh" < "$L"
echo "FIN $(date -Is)" >> "$J"
