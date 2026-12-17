#!/usr/bin/env bash
# Lance E2 sur GC-E5, GC-E5p et GC-E4 (3 processus, 1 fil chacun), journal et témoin de fin.
W=$TRAVAIL; C=$W/correction_double-distance; B=$DONNEES
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1
mkdir -p $C/e2; rm -f $C/e2/e2.done
for p in GC-E5 GC-E5p GC-E4; do
  CAP=$(ls -d $B/$p/capture/s1_${p}_*)
  ( python3 -I $C/scripts/e2_profil_decalage.py "$CAP" $W/double_distance/c1/temoin/$p/diag_images.csv 45 > $C/e2/$p.txt 2> $C/e2/$p.err; echo "$p code $?" >> $C/e2/e2.done ) &
done
wait
echo FIN >> $C/e2/e2.done
