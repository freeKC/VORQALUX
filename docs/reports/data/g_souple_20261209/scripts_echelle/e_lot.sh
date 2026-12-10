#!/usr/bin/env bash
# REC-G-22, contrôle B1 (DIAGNOSTIC) : identité sans variable, décodages à échelle des LLR modifiée,
# résumé. Ordre de priorité : GC-E3, puis GA-E3, puis GC-E2.
# Variables OBLIGATOIRES : TRAVAIL, DONNEES (bruts, lecture seule).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"
export TRAVAIL
P=$TRAVAIL/echelle; X=$P/scripts
SG=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0; SA=fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287
cap() { ls -d $DONNEES/seanceG-20261206/$1/capture/s1_${1}_*; }
sha() { case $1 in GA-*) echo $SA ;; *) echo $SG ;; esac; }
mkdir -p "$P/journal"; J=$P/journal/journal.txt
echo "DEBUT $(date -Is)" >> "$J"
L=$P/journal/jobs.txt; : > "$L"
for x in "sans GC-E3" "0.99 GC-E3" "1.01 GC-E3" "0.995 GC-E3" "1.005 GC-E3" \
         "0.99 GA-E3" "1.01 GA-E3" "0.995 GA-E3" "1.005 GA-E3" "0.99 GC-E2" "1.01 GC-E2"; do
  set -- $x; echo "$1 $2 $(cap $2) $(sha $2)" >> "$L"; done
FILS=2 xargs -P 4 -L 1 "$X/e_decode.sh" < "$L"
echo "DECODAGES_FINIS $(date -Is)" >> "$J"
python3 -I "$X/e_resume.py" "$TRAVAIL" "$P/resume"
echo "FIN resume code $? $(date -Is)" >> "$J"
