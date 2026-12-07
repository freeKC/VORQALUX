#!/usr/bin/env bash
# RELECTURE : rejoue ff1-run (binaire de relecture, hors gel) avec VQ_EGALITE0=1, 4 fils, mêmes
# options que decoder.sh. Usage : rejouer.sh <émission> <prise> <fichier émis> <eq|brut>
set -u
R=$TRAVAIL/relecture_coset
W=$TRAVAIL
S=$W/hors_bruts/seanceG-20261206
EM=$1; P=$2; FIC=$3; EQ=$4
CAP=$(ls -d $DONNEES/$P/capture/s1_${P}_*)
export RAYON_NUM_THREADS=4 VQ_EGALITE0=1
OUT=$R/rejeu/$P/${EQ}_egalite0
rm -rf $OUT; mkdir -p $R/rejeu/$P
if [ "$EQ" = eq ]; then
  OPTS="--neighbor-eq --codes affiche --fast-decode $S/analyse/$EM/rx/$P/dec_eq/rapport"
else
  OPTS="--codes affiche"
fi
/usr/bin/time -f "%e_s_%M_Kio" -o $OUT.time $R/target/release/ff1-labreplay ff1-run --capture "$CAP" \
  --file "$S/$FIC" --txlog "$S/$P/tx_log.jsonl" --out $OUT $OPTS > $OUT.log 2>&1
rc=$?
echo "$P $EQ egalite0 : code $rc ; $(cat $OUT.time)" > $OUT.fini
