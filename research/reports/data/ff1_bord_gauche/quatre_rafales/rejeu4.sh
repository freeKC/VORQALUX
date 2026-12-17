#!/bin/sh
# Rejeu ff1-edge (lot L8b) des quatre rafales de la séance B, arbre de travail du lot L8b.
B=$HOME/vorqalux-lab/L8b
D=$HOME/vorqalux-lab/data/seanceB-20261204
V=produit,aveugle:8x1,aveugle:8x5,aveugle:16x5,aveugle:8x5:16,oracle:2x2,oracle:8x1,oracle:8x5,isi-aveugle+produit,isi-aveugle+aveugle:8x5,isi-aveugle-gauche+produit,isi-aveugle-gauche+aveugle:8x5,isi-oracle+oracle:8x5,recale+produit,recale+aveugle:8x5
cd $B/out || exit 1
run() { # rafale jeu fichier
  date "+%F %T debut $1"
  RAYON_NUM_THREADS=8 $B/target/release/ff1-labreplay ff1-edge --capture $D/$1/$2 --file $B/files/$3 --txlog $D/$1/tx_log.jsonl --out $1 --variants $V 2>&1 | grep -v "^images" > $1.log
  echo "rc=$? $1"; tail -1 $1.log
}
run F-r3 s1_F-r3_143150 f30m.bin
run F-r4 s1_F-r4_150245 f30m.bin
run F-r2 s1_F-r2_115645 f30m.bin
run F-r1 s1_F-r1_114839 f24m.bin
date "+%F %T FIN"
