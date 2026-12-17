#!/usr/bin/env bash
# Lot 5 : GC-E4 réduit en 640 × 360 (moyenne 2 × 2, puis un pixel sur deux), décodage du verdict
# (binaire rustiné sans réglage modifié, vidage par image).
D=$TRAVAIL/double_distance; B=$DONNEES
mkdir -p $D/d2
for mode in moyenne decimation; do
  CAPS=$D/d2/cap_GC-E4_$mode
  python3 -I $D/scripts/d2_reduire.py $(ls -d $B/GC-E4/capture/s1_*) $CAPS $mode >> $D/d2/d2.log 2>&1
  O=$D/c1/reduit_$mode/GC-E4; mkdir -p $O
  env RAYON_NUM_THREADS=4 VQ_DIAG_DUMP=$O/diag_images.csv /usr/bin/time -f "%e_s_%M_Kio" -o $O/time.txt \
    $D/target-diag/release/vorqalux fast-decode --capture $CAPS --expect-sha256 f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0 --neighbor-eq --threads 4 --out $O/dec --force > $O/dec.log 2>&1
  echo "reduit_$mode GC-E4 code $? $(cat $O/time.txt)" >> $D/c1/c1.done
  rm -rf $CAPS
done
echo FIN5 >> $D/c1/c1.done
