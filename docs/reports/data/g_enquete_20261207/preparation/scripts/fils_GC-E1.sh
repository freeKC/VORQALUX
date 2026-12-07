#!/usr/bin/env bash
# DIAGNOSTIC : ff1-run --neighbor-eq sur GC-E1 avec 8 (repetition), 4 et 1 fils rayon, pour savoir si
# l ecart de GMI (1e-9) entre Windows (32 fils) et Linux (8 fils) suit le nombre de fils.
W=$TRAVAIL
S=$W/hors_bruts/seanceG-20261206
CAP=$(ls -d $DONNEES/GC-E1/capture/s1_GC-E1_*)
LR=$W/target-labreplay/release/ff1-labreplay
cd $W/rejeu/E20261206-223329-GC
mkdir -p fils
for J in 8 4 1; do
  O=fils/GC-E1_ff1run_eq_j$J
  RAYON_NUM_THREADS=$J /usr/bin/time -f %e_s_%M_Kio -o $O.time $LR ff1-run --capture "$CAP" --file "$S/gC_512k.bin" --txlog "$S/GC-E1/tx_log.jsonl" --out $O --neighbor-eq --codes affiche --fast-decode rx/GC-E1/dec_eq/rapport > $O.log 2>&1
  echo "j$J : code $? ; $(tail -1 $O.time)"
done
echo fini > $W/journaux/fils.fini
