#!/usr/bin/env bash
# Rejoue sur la machine de calcul, a l identique de decoder.sh (binaires Linux construits depuis ec2a81c),
# les deux commandes d une prise : fast-decode --neighbor-eq (verdict) puis ff1-run --neighbor-eq.
# Usage : rejouer_prise.sh <emission> <prise> <SHA-256 attendu> <fichier emis> [sortie]
set -u
W=$TRAVAIL
EM=$1; P=$2; SHA=$3; FIC=$4; OUT=${5:-$W/rejeu/$EM}
S=$W/hors_bruts/seanceG-20261206
CAP=$(ls -d $DONNEES/$P/capture/s1_${P}_*)
RX=$W/target/release/vorqalux
LR=$W/target-labreplay/release/ff1-labreplay
export RAYON_NUM_THREADS=8
mkdir -p $OUT/rx/$P; cd $OUT
TM="/usr/bin/time -f %e_s_%M_Kio"
t0=$(date +%s.%N)
$TM -o rx/$P/dec_eq.time $RX fast-decode --capture "$CAP" --expect-sha256 $SHA --neighbor-eq --out rx/$P/dec_eq --force > rx/$P/dec_eq.log 2>&1
echo "rx/$P/dec_eq : code $? ; $(cat rx/$P/dec_eq.time)"
$TM -o rx/$P/ff1run_eq.time $LR ff1-run --capture "$CAP" --file "$S/$FIC" --txlog "$S/$P/tx_log.jsonl" --out rx/$P/ff1run_eq --neighbor-eq --codes affiche --fast-decode rx/$P/dec_eq/rapport > rx/$P/ff1run_eq.log 2>&1
echo "rx/$P/ff1run_eq : code $? ; $(cat rx/$P/ff1run_eq.time)"
