#!/bin/sh
# Correcteur L8c : coût par étage (banc vq_fast_bench stages, un fil), extrait réel de F-r3
# (images 300 à 325), réglage suivi_n2 : sans égaliseur, égaliseur livré, variantes moins chères.
# Passes : a, b, c (argument : liste des passes).
B=D:/dev/VORQALUX/work/ff1/L8c/correcteur/vq_fast_bench.exe
X=D:/dev/VORQALUX/work/ff1/L8a/banc/prep/extrait
for p in ${*:-a b c}; do
  date "+%T debut $p"
  $B stages --capture $X --markers suivi \
    --neighbor-eq non,oui,oui:f32,oui:k2,oui:f32:k2,oui:z1x1 \
    --repeat 6 --out stages_$p --label pc_$p > stages_$p.txt 2>&1
  echo "rc=$? $p"
done
date "+%T fin"
