#!/usr/bin/env bash
# Étude de pureté : balayage des seuils sur toutes les prises disponibles, deux décodages à la fois
# (4 fils chacun, 8 au plus). Données en lecture seule sous <données>.
set -u
# Variables à définir : TRAVAIL (<travail>), DONNEES (<données>), CHAINE (chaîne Rust), FICHIERS (fichiers émis).
W=$TRAVAIL; P=$W/purete; B=$DONNEES
SG=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0   # gC_512k.bin (émission G-C)
SA=fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287   # gA_12m.bin (émission G-A)
S24=ba396f0352739937f7e7ec178dedfdabe25fcd9923aa30cfbbcfb4dd6ec2eaeb  # f24m.bin (run.json)
S30=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a  # f30m.bin (run.json)
mkdir -p "$P/runs"; J=$P/runs/jobs.txt; : > "$J"
add() { for s in ref 0.90 0.85 0.80 0.70; do echo "$s $1 $2 $3" >> "$J"; done; }
for p in GC-E1 GC-E2 GC-E3 GC-E4 GC-E5 GC-E5p; do add $p "$(ls -d $B/seanceG-20261206/$p/capture/s1_${p}_*)" $SG; done
for p in GA-E1 GA-E3; do add $p "$(ls -d $B/seanceG-20261206/$p/capture/s1_${p}_*)" $SA; done
for p in F-t3 F-z3 F-z3b; do add $p "$(ls -d $B/seanceC0-20261205/$p/capture/s1_${p}_*)" $S24; done
add F-r1 "$(ls -d $B/seanceB-20261204/F-r1/s1_F-r1_*)" $S24
for p in F-r2 F-r3 F-r4; do add $p "$(ls -d $B/seanceB-20261204/$p/s1_${p}_*)" $S30; done
add F-r6 "$(ls -d $B/seanceC0-20261205/F-r6/capture/s1_F-r6_*)" $S24
# Contrôle d'abord (GC-E3 et F-r3 sans variable), puis le reste.
grep -E '^ref (GC-E3|F-r3) ' "$J" > "$P/runs/jobs_controle.txt"
grep -vE '^ref (GC-E3|F-r3) ' "$J" > "$P/runs/jobs_reste.txt"
xargs -P 2 -L 1 "$P/scripts/p_decode.sh" < "$P/runs/jobs_controle.txt"
echo CONTROLE_FINI >> "$P/runs/journal.txt"
xargs -P 2 -L 1 "$P/scripts/p_decode.sh" < "$P/runs/jobs_reste.txt"
echo FIN >> "$P/runs/journal.txt"
