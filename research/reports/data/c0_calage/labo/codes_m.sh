#!/usr/bin/env bash
# Séance C0, lot « labo », point (a), verdict « codes souples » (amendement 4 de MODULATIONS.md
# § 6.1) : `vqlab codes` du binaire FIGÉ de la séance sur les quatre rafales multirécepteurs, aux
# réglages de MULTIRECEPTEURS_preuves.md § 3.5 (codes par défaut, entrelacement aucun / état,
# lots de 3 conditions), mêmes options d'analyse que la séance. Rejeu à BITS CONNUS (LLR gaussiens
# étalonnés sur les bits connus, succès d'un bloc jugé par oracle : borne haute, CODES.md § 7).
#
# Disposition attendue par multirecepteurs.py (`--point` : dossier d'analyse, codes dans le
# dossier frère `codes/`) : <sortie>/<étape>/analyse = COPIE de l'analyse de séance (lecture seule
# à la source), <sortie>/<étape>/codes = sortie de `vqlab codes`. Bruts lus sur les copies vérifiées
# de E:. Une commande lourde à la fois, 8 fils au plus.
#
# État au 2026-12-05 : NOT RUN. Essai sur A-m6 (la plus petite) arrêté volontairement après ≈ 11 min,
# au lot 2 sur 3 (mémoire annoncée : 864 Mio de décisions + ≈ 799 Mio pour la plus grosse condition,
# processus à 1,25 Gio) : quatre rafales dépassent ce que permet le PC de la séance (2 à 3 Gio libres,
# autres analyses en cours) ; à lancer sur la machine de calcul, puis :
#   python -I -X utf8 <gel>/tools/seance1/multirecepteurs.py --point "÷1=<sortie>/A-m1/analyse" \
#     --point "÷1,5=<sortie>/A-m5/analyse" --point "÷2=<sortie>/A-m3/analyse" \
#     --point "÷3=<sortie>/A-m6/analyse" --probe docs/reports/data/lab_seance1_20261203/probe.json \
#     --nature "MESURE" --out <sortie>/mr_codes
#
# Usage : bash codes_m.sh <sortie> [étapes…]   (ex. D:/dev/VORQALUX/work/c0/labo2/cm A-m6 A-m3)
set -euo pipefail
OUT=${1:?dossier de sortie}
shift
STEPS=${*:-A-m6 A-m3 A-m5 A-m1}
S=D:/dev/VORQALUX/work/lab/seanceC0-20261205
E=E:/VORQALUX_debord/seanceC0-20261205
VQ=$S/bin/vqlab.exe
CM=$S/gel-4cfddb1/campaigns/seance1/multirecepteurs_ecranA.json
TH=${THREADS:-8}
for step in $STEPS; do
  cap=$(ls -d "$E/$step/capture/"*/ | head -n 1); cap=${cap%/}
  python -I -X utf8 - "$cap" <<'PY'
import json, os, sys
d = sys.argv[1]
m = json.load(open(os.path.join(d, "meta.json"), encoding="utf-8"))
if os.path.getsize(os.path.join(d, "luma.raw")) != m["width"] * m["height"] * m["frame_count"]:
    sys.exit(f"luma.raw incomplet ({d})")
PY
  mkdir -p "$OUT/$step/analyse"
  cp "$S/$step/analyse/"* "$OUT/$step/analyse/"
  echo "== codes $step"
  SECONDS=0
  "$VQ" codes "$cap" --out "$OUT/$step/codes" --campaign "$CM" --screen 3200x2000 --refresh 120 \
    --txlog "$S/$step/tx_log.jsonl" --threads "$TH" --interleave aucun,etat --batch 3 \
    > "$OUT/$step/codes.log" 2>&1
  echo "   $SECONDS s"
  tail -n 1 "$OUT/$step/codes.log"
done
