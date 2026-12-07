#!/usr/bin/env bash
# Rejoue GC-E3 et GA-E3 avec égaliseur par ff1-labreplay corrigé par (a) seul (copie hors gel),
# 4 fils : attendu code 7, 12 états c2:2 (GC-E3), 1 état c2:3 (GA-E3).
set -u
C=$TRAVAIL/coset; W=$TRAVAIL; S=$W/hors_bruts/seanceG-20261206
export RAYON_NUM_THREADS=4; unset VQ_TRACE_DIR VQ_COSET_CIBLE
for job in "GC-E3 E20261206-223329-GC gC_512k.bin" "GA-E3 E20261206-231249-GA gA_12m.bin"; do
  set -- $job; P=$1; EM=$2; F=$3
  CAP=$(ls -d $DONNEES/$P/capture/s1_${P}_*)
  OUT=$C/rejeu/$P/eq_patch_a; rm -rf $OUT
  /usr/bin/time -f "%e_s_%M_Kio" -o $OUT.time $C/target-a/release/ff1-labreplay ff1-run --capture "$CAP" \
    --file "$S/$F" --txlog "$S/$P/tx_log.jsonl" --out $OUT --neighbor-eq --codes affiche \
    --fast-decode $S/analyse/$EM/rx/$P/dec_eq/rapport > $OUT.log 2>&1
  echo "$P eq patch a : code $? ; $(cat $OUT.time)" > $OUT.fini
done
echo 0 > $C/journaux/patch_a_E3.fini
