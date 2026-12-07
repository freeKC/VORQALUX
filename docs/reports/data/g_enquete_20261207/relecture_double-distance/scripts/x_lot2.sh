#!/usr/bin/env bash
# Relecture adverse, témoin du lot 1 : GC-E4 réduit d'un pixel sur deux (repliement connu, sans
# préfiltre), puis flou horizontal σ 0,5 APRÈS réduction ; décodage avec les réglages du verdict.
# Question : un flou après échantillonnage aide-t-il une capture repliée ? DIAGNOSTIC, hors registre.
set -u
W=$TRAVAIL; X=$W/relecture_double-distance; RX=$W/double_distance/target-diag/release/vorqalux
B=$DONNEES
SHA=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0
DEC=$X/cap/e4_decimation
python3 -I $X/scripts/d2_reduire_copie.py $(ls -d $B/GC-E4/capture/s1_*) $DEC decimation >> $X/x.log 2>&1
for spec in "e4dec_h0.5:0.5:0"; do
  L=${spec%%:*}; r=${spec#*:}; sx=${r%%:*}; sy=${r#*:}
  CAP=$X/cap/$L; O=$X/c/$L; mkdir -p $O
  python3 -I $X/scripts/x_flou_aniso.py $DEC $CAP $sx $sy >> $X/x.log 2>&1
  env RAYON_NUM_THREADS=4 VQ_DIAG_DUMP=$O/diag_images.csv /usr/bin/time -f "%e_s_%M_Kio" -o $O/time.txt \
    $RX fast-decode --capture $CAP --expect-sha256 $SHA --neighbor-eq --threads 4 --out $O/dec --force > $O/dec.log 2>&1
  echo "$L GC-E4 code $? $(cat $O/time.txt)" >> $X/x.done
  rm -f $CAP/luma.raw
done
rm -f $DEC/luma.raw
echo FIN2 >> $X/x.done
