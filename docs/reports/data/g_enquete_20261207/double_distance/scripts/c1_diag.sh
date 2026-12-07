#!/usr/bin/env bash
# C1 (DIAGNOSTIC, binaire rustiné, hors registre) : fast-decode --neighbor-eq comme le verdict,
# avec vidage par image (VQ_DIAG_DUMP) et, selon l'étiquette, des seuils de règle modifiés.
# Usage : c1_diag.sh <étiquette> <prise> [VAR=valeur ...]
set -u
W=$TRAVAIL; D=$W/double_distance; RX=$D/target-diag/release/vorqalux
B=$DONNEES
SHA=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0
L=$1; P=$2; shift 2
CAP=$(ls -d $B/$P/capture/s1_${P}_*)
O=$D/c1/$L/$P; mkdir -p $O
env RAYON_NUM_THREADS=4 VQ_DIAG_DUMP=$O/diag_images.csv "$@" /usr/bin/time -f "%e_s_%M_Kio" -o $O/time.txt \
  $RX fast-decode --capture "$CAP" --expect-sha256 $SHA --neighbor-eq --threads 4 --out $O/dec --force > $O/dec.log 2>&1
echo "$L $P code $? $(cat $O/time.txt) $*" >> $D/c1/c1.done
