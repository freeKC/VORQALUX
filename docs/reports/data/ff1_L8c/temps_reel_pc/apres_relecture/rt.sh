#!/bin/sh
# Rejeu cadencé ×1 de F-r3 (3 fronts épinglés sur les cœurs P, lecture anticipée 32), sans puis
# avec l'égaliseur à voisinage, en alternance.
cap=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150
sha=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a
base=D:/dev/VORQALUX/work/ff1/L8c/correcteur/rt
bin=D:/dev/VORQALUX/work/ff1/L8c/correcteur/bin/vorqalux.exe
mkdir -p $base
for k in 1 2; do
  for v in coupe egal; do
    extra=""; [ $v = egal ] && extra="--neighbor-eq"
    date "+%T $v$k"
    $bin fast-decode --capture "$cap" --out "$base/${v}$k" --expect-sha256 "$sha" --progress-every 0 --force \
      --realtime --speed 1 --front-threads 3 --pin p-cores --read-ahead 32 $extra > "$base/${v}$k.txt" 2>&1
    echo "$v$k=$?"
  done
done
date "+%T fin"
