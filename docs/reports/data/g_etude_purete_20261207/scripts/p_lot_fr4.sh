#!/usr/bin/env bash
# Étude de pureté : F-r4 (code 5 EXPÉRIMENTAL) n'est lu par le binaire ec2a81c qu'avec
# --experimental-codes (sinon NOTHING_RECEIVED) ; même balayage, seule option ajoutée.
set -u
# Variables à définir : TRAVAIL (<travail>), DONNEES (<données>), CHAINE (chaîne Rust), FICHIERS (fichiers émis).
W=$TRAVAIL; P=$W/purete; B=$DONNEES
S30=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a
CAP=$(ls -d $B/seanceB-20261204/F-r4/s1_F-r4_*)
for s in ref 0.90 0.85 0.80 0.70; do echo "$s F-r4 $CAP $S30 --experimental-codes"; done > "$P/runs/jobs_fr4.txt"
xargs -P 2 -L 1 "$P/scripts/p_decode.sh" < "$P/runs/jobs_fr4.txt"
echo FIN_FR4 >> "$P/runs/journal.txt"
