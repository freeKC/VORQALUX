#!/usr/bin/env bash
# REC-G-22, contrôle B2 (DIAGNOSTIC) : identité sans variable, décodages à moyenne normalisée, rejeux,
# résumé. Priorité : GC-E3 et GC-E5, puis GA-E3 et GC-E5p.
# Variables OBLIGATOIRES : TRAVAIL, DONNEES (bruts, lecture seule).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"
export TRAVAIL
P=$TRAVAIL/norme; H=$TRAVAIL/hors_bruts/seanceG-20261206; X=$P/scripts
SG=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0; SA=fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287
cap() { ls -d $DONNEES/seanceG-20261206/$1/capture/s1_${1}_*; }
sha() { case $1 in GA-*) echo $SA ;; *) echo $SG ;; esac; }
emis() { case $1 in GA-*) echo "$H/gA_12m.bin $H/$1/tx_log.jsonl" ;; *) echo "$H/gC_512k.bin $H/$1/tx_log.jsonl" ;; esac; }
mkdir -p "$P/journal"; J=$P/journal/journal.txt
echo "DEBUT $(date -Is)" >> "$J"
L=$P/journal/jobs_fd.txt; : > "$L"
for x in "norme GC-E3" "norme GC-E5" "sans GC-E3" "norme GA-E3" "norme GC-E5p"; do
  set -- $x; echo "$1 $2 $(cap $2) $(sha $2)" >> "$L"; done
FILS=2 xargs -P 4 -L 1 "$X/n_decode.sh" < "$L"
echo "DECODAGES_FINIS $(date -Is)" >> "$J"
L=$P/journal/jobs_ff1.txt; : > "$L"
for p in GC-E3 GC-E5 GA-E3 GC-E5p; do echo "$p $(cap $p) $(emis $p)" >> "$L"; done
FILS=2 xargs -P 4 -L 1 "$X/n_ff1run.sh" < "$L"
echo "REJEUX_FINIS $(date -Is)" >> "$J"
python3 -I "$X/n_resume.py" "$TRAVAIL" "$P/resume"
echo "FIN resume code $? $(date -Is)" >> "$J"
