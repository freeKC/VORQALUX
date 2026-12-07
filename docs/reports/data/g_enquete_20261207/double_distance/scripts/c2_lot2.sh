#!/usr/bin/env bash
# Lot 2 : vidage par rangée (réglages du verdict) puis transplantation de bruit sur GC-E5p.
D=$TRAVAIL/double_distance; S=$D/scripts/c1_diag.sh
B=$DONNEES
for p in GC-E5 GC-E5p GC-E4; do
  $S rangees $p VQ_DIAG_ROWS=$D/c1/rangees/$p/rangees.csv VQ_DIAG_ROWS_EVERY=25
done
mkdir -p $D/d1
for v in "apparie 1.4 0.93 0" "double 2.8 1.9 0"; do
  set -- $v
  CAPS=$D/d1/cap_GC-E5p_$1
  python3 -I $D/scripts/d1_bruiter.py $(ls -d $B/GC-E5p/capture/s1_*) $CAPS $2 $3 $4 >> $D/d1/d1.log 2>&1
  # c1_diag.sh lit la capture sous $B ; ici on appelle le binaire directement
  O=$D/c1/bruit_$1/GC-E5p; mkdir -p $O
  env RAYON_NUM_THREADS=4 VQ_DIAG_DUMP=$O/diag_images.csv /usr/bin/time -f "%e_s_%M_Kio" -o $O/time.txt \
    $D/target-diag/release/vorqalux fast-decode --capture $CAPS --expect-sha256 f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0 --neighbor-eq --threads 4 --out $O/dec --force > $O/dec.log 2>&1
  echo "bruit_$1 GC-E5p code $? $(cat $O/time.txt)" >> $D/c1/c1.done
  rm -f $CAPS/luma.raw
done
echo FIN2 >> $D/c1/c1.done
