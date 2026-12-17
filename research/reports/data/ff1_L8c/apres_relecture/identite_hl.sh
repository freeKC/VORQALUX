#!/bin/sh
# Correcteur L8c : identité hors ligne option coupée (bin_avant contre binaire final) puis
# décodage avec l'option, F-r3.
cap=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150
sha=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a
base=D:/dev/VORQALUX/work/ff1/L8c/correcteur/hl
bin=D:/dev/VORQALUX/work/ff1/L8c/correcteur/bin/vorqalux.exe
mkdir -p $base
date "+%T avant"
D:/dev/VORQALUX/work/ff1/L8b/bin_avant/vorqalux.exe fast-decode --capture "$cap" --out "$base/avant" --expect-sha256 "$sha" --progress-every 0 --force > "$base/avant.txt" 2>&1; echo "avant=$?"
date "+%T lot"
$bin fast-decode --capture "$cap" --out "$base/lot" --expect-sha256 "$sha" --progress-every 0 --force > "$base/lot.txt" 2>&1; echo "lot=$?"
date "+%T egal"
$bin fast-decode --capture "$cap" --out "$base/egal" --expect-sha256 "$sha" --progress-every 0 --force --neighbor-eq > "$base/egal.txt" 2>&1; echo "egal=$?"
date "+%T fin"
