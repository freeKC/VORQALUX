#!/usr/bin/env bash
# Série dos à dos de l'orchestrateur : à chaque tour, chaque réglage une fois, ordre tourné.
set -u
base=D:/dev/VORQALUX/work/ff1/L8b/orchestrateur
AV=D:/dev/VORQALUX/work/ff1/L8b/bin_avant/vorqalux.exe
NV=$base/bin/vorqalux.exe
run() { # reglage vitesse(etiquette) vitesse tour
  local r="$1" vl="$2" v="$3" t="$4" lab
  lab=$(printf "%s_%s_%02d" "$r" "$vl" "$t")
  case "$r" in
    A2)   bash $base/essai.sh "$lab" "$AV" "$v" 2 ;;
    N2P)  bash $base/essai.sh "$lab" "$NV" "$v" 2 --pin p-cores --read-ahead 32 ;;
    N3)   bash $base/essai.sh "$lab" "$NV" "$v" 3 --read-ahead 32 ;;
    N3P)  bash $base/essai.sh "$lab" "$NV" "$v" 3 --pin p-cores --read-ahead 32 ;;
    N3P0) bash $base/essai.sh "$lab" "$NV" "$v" 3 --pin p-cores ;;
  esac
}
tour() { # vitesse(etiquette) vitesse nb_tours reglages...
  local vl="$1" v="$2" n="$3"; shift 3
  local -a R=("$@"); local k=${#R[@]} t i
  for ((t=1; t<=n; t++)); do
    for ((i=0; i<k; i++)); do run "${R[$(( (i + t - 1) % k ))]}" "$vl" "$v" "$t"; done
  done
}
date
tour x1   1    5 A2 N2P N3 N3P N3P0
tour x2   2    5 N3P N3 N2P N3P0
tour x15  1.5  4 N3P N3 N2P
tour x25  2.5  3 N3P
date
