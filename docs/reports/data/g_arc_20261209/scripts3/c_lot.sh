#!/usr/bin/env bash
# Troisième variante (DIAGNOSTIC) : identité, répétitions, décodages, rejeux avec instrument, résumé.
# Variables OBLIGATOIRES : TRAVAIL, DONNEES (bruts, lecture seule), FICHIERS (fichiers émis B et C0).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"; : "${FICHIERS:?définir FICHIERS}"
export TRAVAIL
C3=$TRAVAIL/arc3; H=$TRAVAIL/hors_bruts/seanceG-20261206; X=$C3/scripts
SG=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0; SA=fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287
cap() { case $1 in F-r3) ls -d $DONNEES/seanceB-20261204/F-r3/s1_F-r3_* ;; *) ls -d $DONNEES/seanceG-20261206/$1/capture/s1_${1}_* ;; esac; }
sha() { case $1 in GA-*) echo $SA ;; *) echo $SG ;; esac; }
emis() { case $1 in GA-*) echo "$H/gA_12m.bin $H/$1/tx_log.jsonl" ;; *) echo "$H/gC_512k.bin $H/$1/tx_log.jsonl" ;; esac; }
mkdir -p "$C3/journal"; J=$C3/journal/journal.txt; echo "DEBUT $(date -Is)" >> "$J"
# 1. Décodages avec la variante, priorité GC-E5, GA-E3, GC-E3 ; puis les autres ; puis identité et
#    répétitions sans variable (bruit de répétition).
L=$C3/journal/jobs_fd.txt; : > "$L"
for p in GC-E5 GA-E3 GC-E3 GC-E5p GC-E4 GC-E2 GC-E1 GA-E1; do echo "purg $p $(cap $p) $(sha $p)" >> "$L"; done
for p in GC-E5p GC-E2 GA-E1; do echo "sans $p $(cap $p) $(sha $p)" >> "$L"; done
echo "sans2 GA-E1 $(cap GA-E1) $(sha GA-E1)" >> "$L"
xargs -P 3 -L 1 "$X/c_decode.sh" < "$L"
echo "DECODAGES_FINIS $(date -Is)" >> "$J"
# 2. Rejeux ff1-run avec l'instrument par rangée.
L=$C3/journal/jobs_ff1.txt; : > "$L"
for p in GC-E5 GA-E3 GC-E3; do echo "$p $(cap $p) $(emis $p)" >> "$L"; done
xargs -P 3 -L 1 "$X/c_ff1run.sh" < "$L"
echo "REJEUX_FINIS $(date -Is)" >> "$J"
python3 -I "$TRAVAIL/rangees/scripts/r_resume.py" "$C3/ff1" "$C3/runs_c/purg" "$C3/resume_c/rangees"
python3 -I "$X/c_resume.py" "$TRAVAIL" "$C3/resume_c"
echo "FIN $(date -Is)" >> "$J"
