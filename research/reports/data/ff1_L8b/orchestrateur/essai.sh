#!/usr/bin/env bash
# Contrôle de l'orchestrateur, lot L8b : un essai de rejeu cadencé de F-r3.
#   essai.sh ETIQUETTE BINAIRE VITESSE FILS_FRONT [options de fast-decode]
set -u
lab="$1" exe="$2" speed="$3" ff="$4"; shift 4
case "$lab" in ""|*/*|.*) echo "étiquette invalide" >&2; exit 2 ;; esac
base=D:/dev/VORQALUX/work/ff1/L8b/orchestrateur
cap=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150
sha=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a
out="$base/runs/$lab"
mkdir -p "$base/runs"
logon=$(tasklist 2>/dev/null | grep -ci logonui)
heure=$(date +%H:%M:%S)
rm -rf "$base/runs/$lab"
"$exe" fast-decode --capture "$cap" --out "$out" --realtime --speed "$speed" \
  --front-threads "$ff" --expect-sha256 "$sha" --progress-every 0 "$@" > "$out.txt" 2>&1
code=$?
rm -rf "$base/runs/$lab/store"
python -I -X utf8 "$base/extrait.py" "$base/resultats.csv" "$lab" "$heure" "$exe" "$speed" "$ff" "$logon" "$code" "$out/rapport/summary.json" "$*"
