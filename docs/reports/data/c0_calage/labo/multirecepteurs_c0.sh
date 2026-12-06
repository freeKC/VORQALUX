#!/usr/bin/env bash
# Séance C0 (2026-12-05), lot « labo », point (a) : règle d'équité de MODULATIONS.md § 6.1
# (amendements 1 à 5) appliquée aux captures DIRECTES du labo par l'outil FIGÉ de la séance
# (`gel-4cfddb1/tools/seance1/multirecepteurs.py`), nature « MESURE », comme le prévoit le lot A2
# (ARCHITECTURES_plan.md § 4) et MULTIRECEPTEURS_preuves.md § 7.3.
#
# Téléphone TENU À LA MAIN pendant toute la séance : chaque résolution est une prise distincte, à
# une distance différente (échelles dans echelles.csv) ; « même position » est une approximation.
#
#   m  : campagne multirécepteurs, ÷1 = A-m1 (3840×2160), ÷1,5 = A-m5 (2560×1440),
#        ÷2 = A-m3 (1920×1080), ÷3 = A-m6 (1280×720), une rafale chacune ;
#   d  : campagne modulations, ÷2 = A-d3, ÷3 = A-d6 ; A-d1 (÷1) et A-d5 (÷1,5) NON FILMÉES :
#        toutes les paires sortent « incomplet » (amendement 5) ;
#   md : lecture complémentaire, A-m et A-d cumulées à ÷2 et ÷3 (mêmes émissions « -rs »).
# R exigé : ÷1, ÷1,5, ÷2, ÷3 (960×540 non annoncé par probe.json, même téléphone qu'à la séance 1).
# Verdict à codes souples : NON CALCULÉ ici (aucun `vqlab codes` sur ces rafales ; voir resume).
#
# Usage (racine du dépôt) : bash docs/reports/data/c0_calage/labo/multirecepteurs_c0.sh <sortie>
set -euo pipefail
OUT=${1:?dossier de sortie}
S=D:/dev/VORQALUX/work/lab/seanceC0-20261205
MR=$S/gel-4cfddb1/tools/seance1/multirecepteurs.py
PR=docs/reports/data/lab_seance1_20261203/probe.json
P=docs/reports/data/c0_calage/labo
run() { python -I -X utf8 "$MR" "$@" --probe "$PR" --nature "MESURE"; }

run --point "÷1=$S/A-m1/analyse" --point "÷1,5=$S/A-m5/analyse" --point "÷2=$S/A-m3/analyse" \
    --point "÷3=$S/A-m6/analyse" --out "$OUT/mr_m"
run --point "÷2=$S/A-d3/analyse" --point "÷3=$S/A-d6/analyse" --out "$OUT/mr_d"
run --point "÷1=$S/A-m1/analyse" --point "÷1,5=$S/A-m5/analyse" --point "÷2=$S/A-m3/analyse" \
    --point "÷2=$S/A-d3/analyse" --point "÷3=$S/A-m6/analyse" --point "÷3=$S/A-d6/analyse" \
    --out "$OUT/mr_md"
for k in m d md; do
  cp "$OUT/mr_$k/multirecepteurs.md" "$P/multirecepteurs_$k.md"
  cp "$OUT/mr_$k/multirecepteurs.csv" "$P/multirecepteurs_$k.csv"
done
