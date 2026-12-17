#!/usr/bin/env bash
# Lot 3 : transplantation de flou gaussien sur GC-E5p (sans bruit ajouté), décodage du verdict
# (binaire rustiné sans réglage modifié, vidage par image) et bords mesurés par ff1-edge-lab.
D=$TRAVAIL/double_distance; W=$TRAVAIL
B=$DONNEES
for s in 0.2 0.35 0.5; do
  CAPS=$D/d1/cap_GC-E5p_flou$s
  python3 -I $D/scripts/d1_bruiter.py $(ls -d $B/GC-E5p/capture/s1_*) $CAPS 0 0 $s >> $D/d1/d1.log 2>&1
  O=$D/c1/flou$s/GC-E5p; mkdir -p $O
  env RAYON_NUM_THREADS=4 VQ_DIAG_DUMP=$O/diag_images.csv /usr/bin/time -f "%e_s_%M_Kio" -o $O/time.txt \
    $D/target-diag/release/vorqalux fast-decode --capture $CAPS --expect-sha256 f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0 --neighbor-eq --threads 4 --out $O/dec --force > $O/dec.log 2>&1
  echo "flou$s GC-E5p code $? $(cat $O/time.txt)" >> $D/c1/c1.done
  $W/target-labreplay/release/ff1-labreplay ff1-edge-lab --capture $CAPS --screen 3200x2000 --out $D/b1/GC-E5p_flou$s.csv > $D/b1/GC-E5p_flou$s.log 2>&1
  rm -f $CAPS/luma.raw
done
echo FIN3 >> $D/c1/c1.done
