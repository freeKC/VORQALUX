#!/usr/bin/env bash
# Un essai de rejeu cadencé de F-r3 (lot L8b). Usage :
#   essai.sh ETIQUETTE BINAIRE VITESSE FILS_FRONT RESULTATS_CSV [options supplémentaires de fast-decode]
# Relève avant l'essai : session verrouillée (LogonUI), charge du processeur (typeperf, 3 s),
# puis lance `fast-decode --realtime` en relevant PENDANT l'essai, chaque seconde, le
# « pourcentage de performances » de chaque fil logique (fréquence effective rapportée à la
# fréquence nominale) et le « % de la limite de performances » (typeperf, en arrière-plan) ;
# garde rapport/ (CSV + summary.json), supprime store/, ajoute une ligne au CSV de résultats
# (python extrait.py).
set -u
lab="$1" exe="$2" speed="$3" ff="$4" res="$5"; shift 5
case "$lab" in ""|*/*|.*) echo "étiquette invalide : « $lab »" >&2; exit 2 ;; esac
cap=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150
sha=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a
runs=D:/dev/VORQALUX/work/ff1/L8b/runs
proto=D:/dev/VORQALUX/work/ff1/L8b/proto
out="$runs/$lab"
while [ -e D:/dev/VORQALUX/work/wf/PAUSE_SEANCE ]; do sleep 20; done
logon=$(tasklist 2>/dev/null | grep -ci logonui)
load=$(timeout 20 typeperf "\Processeur(_Total)\% temps processeur" -sc 3 2>/dev/null \
  | grep '^"[0-9]' | tail -3 | cut -d, -f2 | tr -d '"' | awk '{s+=$1;n++} END {if(n) printf "%.1f", s/n; else print "NA"}')
heure=$(date +%H:%M:%S)
rm -rf "$out" "$out.perf.csv"
typeperf "\Informations sur le processeur(*)\Pourcentage de performances du processeur" \
  "\Informations sur le processeur(_Total)\% de la limite de performances" \
  "\Processeur(_Total)\% temps processeur" -si 1 -sc 400 -f CSV -o "$out.perf.csv" -y >/dev/null 2>&1 &
tp=$!
"$exe" fast-decode --capture "$cap" --out "$out" --realtime --speed "$speed" \
  --front-threads "$ff" --expect-sha256 "$sha" --progress-every 0 "$@" > "$out.txt" 2>&1
code=$?
kill $tp 2>/dev/null; wait $tp 2>/dev/null
rm -rf "$out/store"
python -I -X utf8 "$proto/extrait.py" "$res" "$lab" "$heure" "$exe" "$speed" "$ff" "$load" "$logon" "$code" "$out/rapport/summary.json" "$*" "$out.perf.csv"
