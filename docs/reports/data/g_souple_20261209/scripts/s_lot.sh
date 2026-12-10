#!/usr/bin/env bash
# Préalable de REC-G-22 (DIAGNOSTIC) : identité sans variable (F-r3), rejeux avec le vidage souple, résumé.
# Variables OBLIGATOIRES : TRAVAIL, DONNEES (bruts, lecture seule), FICHIERS (fichiers émis B et C0).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"; : "${FICHIERS:?définir FICHIERS}"
export TRAVAIL
S=$TRAVAIL/souple; H=$TRAVAIL/hors_bruts/seanceG-20261206; X=$S/scripts
cap() { case $1 in F-r3) ls -d $DONNEES/seanceB-20261204/F-r3/s1_F-r3_* ;; *) ls -d $DONNEES/seanceG-20261206/$1/capture/s1_${1}_* ;; esac; }
emis() { case $1 in F-r3) echo "$FICHIERS/f30m.bin $DONNEES/seanceB-20261204/F-r3/tx_log.jsonl" ;;
  GA-*) echo "$H/gA_12m.bin $H/$1/tx_log.jsonl" ;; *) echo "$H/gC_512k.bin $H/$1/tx_log.jsonl" ;; esac; }
mkdir -p "$S/journal"; J=$S/journal/journal.txt; echo "DEBUT $(date -Is)" >> "$J"
L=$S/journal/jobs.txt; : > "$L"
echo "identite ref F-r3 $(cap F-r3) $(emis F-r3)" >> "$L"
for x in "ref GC-E3" "ref GA-E3" "ref GC-E5" "0.70 GC-E3" "0.70 GA-E3" "0.70 GC-E5" "0.90 GC-E3" "0.90 GA-E3" \
         "ref GC-E1" "0.70 GC-E1" "ref GC-E5p" "0.70 GC-E5p" "ref F-r3" "0.70 F-r3"; do
  set -- $x; echo "souple $1 $2 $(cap $2) $(emis $2)" >> "$L"; done
xargs -P 3 -L 1 "$X/s_ff1run.sh" < "$L"
echo "REJEUX_FINIS $(date -Is)" >> "$J"
python3 -I "$X/s_resume.py" "$S/runs" "$S/resume"
echo "FIN resume code $? $(date -Is)" >> "$J"
