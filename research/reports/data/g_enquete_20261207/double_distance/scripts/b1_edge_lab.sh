#!/usr/bin/env bash
# B1 (DIAGNOSTIC, binaire gelé reconstruit sous Linux) : ff1-edge-lab sur les prises de G-C
# (largeur 10-90 % des bords des règles et des marqueurs, plateaux, échelles locales).
set -u
W=$TRAVAIL; D=$W/double_distance; LR=$W/target-labreplay/release/ff1-labreplay
B=$DONNEES
mkdir -p $D/b1; cd $D/b1
for p in "$@"; do
  CAP=$(ls -d $B/$p/capture/s1_${p}_*)
  /usr/bin/time -f "%e_s_%M_Kio" -o $p.time $LR ff1-edge-lab --capture "$CAP" --screen 3200x2000 --out $p.csv > $p.log 2>&1
  echo "$p code $? $(cat $p.time)" >> b1.done
done
echo FIN >> b1.done
