#!/usr/bin/env bash
# Relecture adverse : flou ajouté à GC-E5 (H1 « repliement sans moyennage » contre H2 « flou »),
# décodage avec les réglages du verdict (binaire de diagnostic de l'enquêteur, sans variable de
# réglage, vidage par image seulement), 4 fils. DIAGNOSTIC, hors registre.
set -u
W=$TRAVAIL; X=$W/relecture_double-distance; RX=$W/double_distance/target-diag/release/vorqalux
B=$DONNEES
SHA=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0
SRC=$(ls -d $B/GC-E5/capture/s1_GC-E5_*)
for spec in "h0.5:0.5:0" "iso0.5:0.5:0.5" "h0.35:0.35:0" "h0.8:0.8:0"; do
  L=${spec%%:*}; r=${spec#*:}; sx=${r%%:*}; sy=${r#*:}
  CAP=$X/cap/$L; O=$X/c/$L; mkdir -p $O
  python3 -I $X/scripts/x_flou_aniso.py $SRC $CAP $sx $sy >> $X/x.log 2>&1
  env RAYON_NUM_THREADS=4 VQ_DIAG_DUMP=$O/diag_images.csv /usr/bin/time -f "%e_s_%M_Kio" -o $O/time.txt \
    $RX fast-decode --capture $CAP --expect-sha256 $SHA --neighbor-eq --threads 4 --out $O/dec --force > $O/dec.log 2>&1
  echo "$L GC-E5 code $? $(cat $O/time.txt)" >> $X/x.done
  rm -f $CAP/luma.raw
done
echo FIN >> $X/x.done
