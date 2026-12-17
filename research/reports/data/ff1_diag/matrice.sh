#!/usr/bin/env bash
# Matrice (iv) : même caméra synthétique (graine 1), émissions réelles à plusieurs codes.
set -u
LR=D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe
cd /d/dev/VORQALUX/work/ff1/prepB/diag
for spec in "1.15 2" "1.15 3" "1.15 4" "1.3 0" "1.3 2" "1.0 4"; do
  set -- $spec; b=$1; c=$2; d=m_b${b}_c$c
  mkdir -p $d && cp e1_c1_def/source.bin $d/
  ./cas.sh $d $c --blur $b > $d/cas.txt 2>&1
  (cd $d && $LR ff1-run --capture cap --file source.bin --txlog tx_txlog.jsonl --fast-decode dec/rapport --codes ff1 --out diag > ff1run.txt 2>&1; echo "$d rc=$?")
  rm -f $d/cap/luma.raw
done
echo FIN
