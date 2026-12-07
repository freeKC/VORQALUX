#!/usr/bin/env bash
# Lot 6 : « GC-E5 synthétique » à partir de GC-E4 : flou gaussien (pixels 1280 × 720) puis un pixel
# sur deux ; et témoin flou puis moyenne 2 × 2. Décodage du verdict (binaire rustiné, sans réglage).
D=$TRAVAIL/double_distance; B=$DONNEES
for v in "decimation 1.04" "decimation 0.7" "moyenne 1.04"; do
  set -- $v
  CAPS=$D/d2/cap_GC-E4_$1_$2
  python3 -I $D/scripts/d2_reduire.py $(ls -d $B/GC-E4/capture/s1_*) $CAPS $1 $2 >> $D/d2/d2.log 2>&1
  O=$D/c1/reduit_$1_flou$2/GC-E4; mkdir -p $O
  env RAYON_NUM_THREADS=4 VQ_DIAG_DUMP=$O/diag_images.csv /usr/bin/time -f "%e_s_%M_Kio" -o $O/time.txt \
    $D/target-diag/release/vorqalux fast-decode --capture $CAPS --expect-sha256 f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0 --neighbor-eq --threads 4 --out $O/dec --force > $O/dec.log 2>&1
  echo "reduit_$1_flou$2 GC-E4 code $? $(cat $O/time.txt)" >> $D/c1/c1.done
  $TRAVAIL/target-labreplay/release/ff1-labreplay ff1-edge-lab --capture $CAPS --screen 3200x2000 --out $D/b1/GC-E4_reduit_$1_flou$2.csv > /dev/null 2>&1
  rm -rf $CAPS
done
echo FIN6 >> $D/c1/c1.done
