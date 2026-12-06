#!/usr/bin/env bash
# Séance C0, volet « labo » de K2, complément : rejeu réduit à facteur APPARIÉ À L'ÉCHELLE MESURÉE
# (et non au facteur nominal du mode). Les échelles médianes des images verrouillées
# (`echelles.csv`, `tableau_labo.py`) diffèrent d'un mode à l'autre et d'une rafale à l'autre
# (téléphone TENU À LA MAIN : distance différente à chaque rafale ; la mise au point, verrouillée au
# début de chaque rafale, change avec elle) ; le facteur nominal ÷1,5, ÷2, ÷3 laisse donc un écart
# d'échelle de 1,4 %, 1,2 % et 3,4 % avec A-m5, A-m3, A-m6.
# Facteurs = échelle(A-m1) / échelle(cible) : 1,0389 / 0,6831, / 0,5257, / 0,3583 ; et
# échelle(A-m3) / échelle(A-m6) = 0,5257 / 0,3583, échelle(A-d3) / échelle(A-d6) = 0,5092 / 0,3335.
# Mêmes options que rejeu_reduit.sh ; σ = 0 seulement (meilleur accord au facteur nominal).
#
# Usage : bash rejeu_echelle.sh <dossier de sortie>   (ex. D:/dev/VORQALUX/work/c0/labo2/rejeu)
set -euo pipefail
OUT=${1:?dossier de sortie}
S=D:/dev/VORQALUX/work/lab/seanceC0-20261205
E=E:/VORQALUX_debord/seanceC0-20261205
VQ=$S/bin/vqlab.exe
CM=$S/gel-4cfddb1/campaigns/seance1/multirecepteurs_ecranA.json
CD=$S/gel-4cfddb1/campaigns/seance1/modulations_ecranA.json
TH=${THREADS:-8}

jeu() {
  local d
  d=$(ls -d "$E/$1/capture/"*/ | head -n 1)
  d=${d%/}
  python -I -X utf8 - "$d" <<'PY'
import json, os, sys
d = sys.argv[1]
m = json.load(open(os.path.join(d, "meta.json"), encoding="utf-8"))
want = m["width"] * m["height"] * m["frame_count"]
got = os.path.getsize(os.path.join(d, "luma.raw"))
if got != want:
    sys.exit(f"luma.raw incomplet : {got} octets, {want} attendus ({d})")
PY
  echo "$d"
}

mr() { # étape campagne facteurs sortie
  local cap
  cap=$(jeu "$1")
  mkdir -p "$4"
  echo "== $1 ÷{$3} σ 0 → $4"
  "$VQ" multires "$cap" --out "$4" --factors "$3" --sigma 0 --noise 1 --campaign "$2" \
    --screen 3200x2000 --refresh 120 --txlog "$S/$1/tx_log.jsonl" --threads "$TH" > "$4.log" 2>&1
  tail -n 1 "$4.log"
}

f() { python -I -X utf8 -c "print(f'{$1/$2:.4f}')"; }
mr A-m1 "$CM" "$(f 1.0389 0.6831),$(f 1.0389 0.5257),$(f 1.0389 0.3583)" "$OUT/A-m1_ech_s0"
mr A-m3 "$CM" "$(f 0.5257 0.3583)" "$OUT/A-m3_ech_s0"
mr A-d3 "$CD" "$(f 0.5092 0.3335)" "$OUT/A-d3_ech_s0"
