#!/bin/sh
# Correcteur L8c : rejeu en coset de F-r3 avec l'égaliseur du produit, ses variantes moins
# chères et le prototype (ff1-labreplay compilé sur l'arbre corrigé).
L=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3
export RAYON_NUM_THREADS=8
date "+%T debut"
./ff1-labreplay.exe ff1-edge --capture $L/capture/s1_F-r3_143150 \
  --file D:/dev/VORQALUX/work/ff1/seanceB/f30m.bin --txlog $L/tx_log.jsonl \
  --out edge_F-r3 --shift-every 0 \
  --variants produit,isi-aveugle+produit,isi-produit+produit,isi-produit:f32+produit,isi-produit:k2+produit,isi-produit:k4+produit,isi-produit:z1x1+produit,isi-produit:f32:k2+produit \
  > edge_F-r3.brut 2>&1
echo "rc=$?"
date "+%T fin"
