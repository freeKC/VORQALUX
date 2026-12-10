#!/usr/bin/env bash
# Contrôle AVANT figeage de c_prise_purete.sh sur des prises de la séance G (DIAGNOSTIC) :
# GC-E5, GC-E5p, GC-E1 (décodages 0,95 et 0,70) et GC-E3 (avec rejeu ff1-run au seuil 0,70), en parallèle,
# puis comparaison à l'octet avec les sorties de c_prise.sh « sans » et de l'étude de pureté (k_compare.py).
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G), DONNEES (bruts, lecture seule).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"
export TRAVAIL
B=$TRAVAIL/arc3; H=$TRAVAIL/hors_bruts/seanceG-20261206; X=$B/scripts
cap() { ls -d $DONNEES/seanceG-20261206/$1/capture/s1_${1}_*; }
mkdir -p "$B/prises_purete"; J=$B/prises_purete/controle_journal.txt
echo "DEBUT $(date -Is)" >> "$J"
FILS=2 bash "$X/c_prise_purete.sh" ctl-GC-E3 "$(cap GC-E3)" "$H/gC_512k.bin" "$H/GC-E3/tx_log.jsonl" &
for p in GC-E5 GC-E5p GC-E1; do FILS=2 bash "$X/c_prise_purete.sh" ctl-$p "$(cap $p)" "$H/gC_512k.bin" & done
wait
echo "PRISES_FINIES $(date -Is)" >> "$J"
python3 -I "$X/k_compare.py" "$TRAVAIL" "$B/prises_purete/controle"
echo "FIN compare code $? $(date -Is)" >> "$J"
