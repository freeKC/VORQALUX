#!/usr/bin/env bash
# Séance C0, K12 (a) et P4 : GMI (LLR souples, `vqlab codes`, CODES.md §2.4) des binaires purs
# `bin-c1` à `bin-c8` de A-d3 (1920×1080, R3) et A-d6 (1280×720 à 30 i/s), en complément de
# l'information à décision dure de l'analyse de séance. Binaire `vqlab` FIGÉ de la séance, mêmes
# options que l'analyse ; décodage réduit au minimum (la GMI ne dépend pas des codes essayés) :
# LDPC 1/3 et 1/2 de 2016 bits, sans entrelacement, 200 blocs au plus.
#
# Usage : bash codes_gmi.sh <dossier de sortie>   (ex. D:/dev/VORQALUX/work/c0/labo2/codes)
set -euo pipefail
OUT=${1:?dossier de sortie}
S=D:/dev/VORQALUX/work/lab/seanceC0-20261205
E=E:/VORQALUX_debord/seanceC0-20261205
VQ=$S/bin/vqlab.exe
CD=$S/gel-4cfddb1/campaigns/seance1/modulations_ecranA.json
TH=${THREADS:-8}
CONDS=bin-c1,bin-c2,bin-c4,bin-c2-rs,bin-c3-rs,bin-c4-rs,bin-c8-rs

for step in A-d3 A-d6; do
  cap=$(ls -d "$E/$step/capture/"*/ | head -n 1); cap=${cap%/}
  python -I -X utf8 - "$cap" <<'PY'
import json, os, sys
d = sys.argv[1]
m = json.load(open(os.path.join(d, "meta.json"), encoding="utf-8"))
if os.path.getsize(os.path.join(d, "luma.raw")) != m["width"] * m["height"] * m["frame_count"]:
    sys.exit(f"luma.raw incomplet ({d})")
PY
  mkdir -p "$OUT/$step"
  echo "== codes $step"
  "$VQ" codes "$cap" --out "$OUT/$step" --campaign "$CD" --screen 3200x2000 --refresh 120 \
    --txlog "$S/$step/tx_log.jsonl" --threads "$TH" --conds "$CONDS" --rates 1/3,1/2 \
    --lengths 2016 --interleave aucun --max-blocks 200 > "$OUT/$step.log" 2>&1
  tail -n 2 "$OUT/$step.log"
done
