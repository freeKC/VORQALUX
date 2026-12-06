#!/usr/bin/env bash
# Contrôle de l'orchestrateur, lot L8b : identité hors ligne puis série temps réel dos à dos.
set -u
base=D:/dev/VORQALUX/work/ff1/L8b/orchestrateur
cap=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150
sha=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a
cd "$base" || exit 1
date
echo "LogonUI=$(tasklist 2>/dev/null | grep -ci logonui)"
rm -rf "$base/hl_avant" "$base/hl_lot"
D:/dev/VORQALUX/work/ff1/L8b/bin_avant/vorqalux.exe fast-decode --capture "$cap" --out "$base/hl_avant" --expect-sha256 "$sha" --progress-every 0 > "$base/hl_avant.txt" 2>&1; echo "avant=$?"
"$base/bin/vorqalux.exe" fast-decode --capture "$cap" --out "$base/hl_lot" --expect-sha256 "$sha" --progress-every 0 > "$base/hl_lot.txt" 2>&1; echo "lot=$?"
rm -rf "$base/hl_avant/store" "$base/hl_lot/store"
python -I -X utf8 D:/dev/VORQALUX/VORQALUX_V3/docs/reports/data/ff1_L8b/protocole/identite_hl.py "$base/hl_avant" bin_avant "$base/hl_lot" bin_lot
date
bash "$base/serie.sh"
echo FIN
