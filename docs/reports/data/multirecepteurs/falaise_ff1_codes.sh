#!/usr/bin/env bash
# Levier « codage » pour un récepteur moins défini (ajouté après relecture) : pertes de blocs
# PAR CODE FF1 (0 à 6) sur des versions réduites de la rafale réelle F-r3, par le rejeu en coset
# de `ff1-labreplay ff1-run` (binaire figé de la séance B, SHA-256 7de6125e…). REJEU dégradé
# NON VALIDÉ sur matériel (MODULATIONS.md §5) : réduction surfacique en lumière linéaire
# (courbe sRGB SUPPOSÉE), flou ajouté σ (défaut 0 ; SIGMA=0.8 pour le réglage du §5), bruit
# 1 code, graine 1.
# Usage : [SIGMA=0] falaise_ff1_codes.sh <dossier de travail> [facteurs…]   (défaut : 1.5 2)
# Sous-ensemble : les 300 premières images de F-r3 (200 états), COPIÉES (head -c, lecture seule
# du brut de séance ; aucun lien physique) dans <travail>/src300, supprimées à la fin.
# Place disque : 2,5 Gio pour src300 + 1,1 Gio (÷1,5) ou 0,6 Gio (÷2) par jeu réduit.
set -euo pipefail
W=${1:?dossier de travail}; shift
FACT=${*:-1.5 2}
CAP=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150
REPO=$(cd "$(dirname "$0")/../../../.." && pwd)
TXLOG=$REPO/docs/reports/data/ff1_seanceB/F-r3/tx_log.jsonl
FILE=D:/dev/VORQALUX/work/ff1/seanceB/f30m.bin   # le fichier émis, nom d'origine (manifeste)
VQ=D:/dev/VORQALUX/.target/lab/release/vqlab.exe
LR=D:/dev/VORQALUX/work/ff1/seanceB/bin/ff1-labreplay.exe
N=300
SIGMA=${SIGMA:-0}
FRAME_BYTES=$((3840 * 2160))
mkdir -p "$W"
S=$W/src300
if [ ! -f "$S/luma.raw" ]; then
  mkdir -p "$S"
  head -n $N "$CAP/frames.jsonl" > "$S/frames.jsonl"
  python -I -X utf8 -c "import json,sys; m=json.load(open(sys.argv[1],encoding='utf-8')); \
m['frame_count']=int(sys.argv[3]); m['notes']=m.get('notes','')+',sous-ensemble=0..'+sys.argv[3]+' (multirx, copie)'; \
json.dump(m,open(sys.argv[2],'w',encoding='utf-8'),ensure_ascii=False)" "$CAP/meta.json" "$S/meta.json" $N
  head -c $((N * FRAME_BYTES)) "$CAP/luma.raw" > "$S/luma.raw"
fi
run() {  # run <jeu> <sortie>
  set +e
  "$LR" ff1-run --capture "$1" --file "$FILE" --txlog "$TXLOG" --out "$2" --codes ff1 > "$2.out" 2>&1
  echo "code=$?" >> "$2.out"
  set -e
  # débits NET par code (CALCUL, convention de FF1_seanceB.md : net_rates.py table)
  PYTHONIOENCODING=utf-8 python -I -X utf8 "$REPO/docs/reports/data/ff1_hauts_rendements/net_rates.py" \
    table --repo "$REPO" --name "F-r3-$(basename "$2")" --lab "$2" --replay "$2" --out "$2/net.csv" \
    > "$2.net.log" 2>&1
}
[ -d "$W/codes_ref300" ] || run "$S" "$W/codes_ref300"
for f in $FACT; do
  n=codes_x${f}_s$SIGMA
  [ -d "$W/$n" ] && continue
  "$VQ" --threads 8 downscale "$S" --out "$W/jeu_$n" --factor "$f" --sigma "$SIGMA" \
    --noise 1.0 --seed 1 --tone srgb 2>&1 | tr '\r' '\n' | grep -v '^réduction' > "$W/downscale_$n.log"
  run "$W/jeu_$n" "$W/$n"
  rm -f "$W/jeu_$n/luma.raw"
done
rm -f "$S/luma.raw"
