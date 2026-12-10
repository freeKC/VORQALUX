#!/usr/bin/env bash
# REC-G-22 (DIAGNOSTIC) : attend la fin du lot souple, puis identité, décodages pondérés, rejeux, résumé.
# Variables OBLIGATOIRES : TRAVAIL, DONNEES (bruts, lecture seule).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"
export TRAVAIL
P=$TRAVAIL/poids; H=$TRAVAIL/hors_bruts/seanceG-20261206; X=$P/scripts
SG=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0; SA=fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287
cap() { ls -d $DONNEES/seanceG-20261206/$1/capture/s1_${1}_*; }
sha() { case $1 in GA-*) echo $SA ;; *) echo $SG ;; esac; }
emis() { case $1 in GA-*) echo "$H/gA_12m.bin $H/$1/tx_log.jsonl" ;; *) echo "$H/gC_512k.bin $H/$1/tx_log.jsonl" ;; esac; }
mkdir -p "$P/journal"; J=$P/journal/journal.txt
for i in $(seq 2000); do grep -q "^FIN" "$TRAVAIL/souple/journal/journal.txt" 2>/dev/null && break; sleep 10; done
echo "DEBUT $(date -Is)" >> "$J"
L=$P/journal/jobs_fd.txt; : > "$L"
for p in GC-E5 GC-E3 GA-E3 GC-E5p; do echo "poids $p $(cap $p) $(sha $p)" >> "$L"; done
echo "sans GC-E5p $(cap GC-E5p) $(sha GC-E5p)" >> "$L"
xargs -P 3 -L 1 "$X/p_decode.sh" < "$L"
echo "DECODAGES_FINIS $(date -Is)" >> "$J"
L=$P/journal/jobs_ff1.txt; : > "$L"
for p in GC-E5 GC-E3 GA-E3 GC-E5p; do echo "$p $(cap $p) $(emis $p)" >> "$L"; done
xargs -P 3 -L 1 "$X/p_ff1run.sh" < "$L"
echo "REJEUX_FINIS $(date -Is)" >> "$J"
python3 -I "$X/p_resume.py" "$TRAVAIL" "$P/resume"
echo "FIN resume code $? $(date -Is)" >> "$J"
