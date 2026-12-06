#!/usr/bin/env bash
# Mesures préliminaires par REJEU pour la piste (3) et les super-blocs (rapport
# docs/reports/ARCHITECTURES_mesures_preliminaires.md) : `ff1-labreplay ff1-blocs` sur les
# 300 premières images (200 états) de la rafale réelle F-r3 (séance B, code 3, tenue 6, 4K),
# récepteur FORT = capture d'origine (REJEU), récepteurs FAIBLES = capture réduite par
# `vqlab downscale` (intégration surfacique en lumière linéaire, courbe sRGB SUPPOSÉE, bruit
# 1 code, graine 1) : REJEU NON VALIDÉ (aucune capture directe à ces définitions).
# Usage : prelim.sh <dossier de travail> [ff1-labreplay.exe]
# Sous-ensemble COPIÉ (head -c, lecture seule du brut de séance) dans <travail>/src300 (2,5 Gio),
# jeux réduits supprimés dès qu'ils ont servi, src300 supprimé à la fin. Place disque au plus
# 2,5 + 1,1 Gio.
set -euo pipefail
W=${1:?dossier de travail}
LR=${2:-D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe}
CAP=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150
TXLOG=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/tx_log.jsonl
FILE=D:/dev/VORQALUX/work/ff1/seanceB/f30m.bin   # fichier émis, nom d'origine (manifeste)
VQ=D:/dev/VORQALUX/.target/lab/release/vqlab.exe
N=300
FRAME_BYTES=$((3840 * 2160))
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-6}
mkdir -p "$W"
S=$W/src300
if [ ! -f "$S/luma.raw" ]; then
  mkdir -p "$S"
  head -n $N "$CAP/frames.jsonl" > "$S/frames.jsonl"
  python -I -X utf8 -c "import json,sys; m=json.load(open(sys.argv[1],encoding='utf-8')); \
m['frame_count']=int(sys.argv[3]); m['notes']=m.get('notes','')+',sous-ensemble=0..'+sys.argv[3]+' (prelim, copie)'; \
json.dump(m,open(sys.argv[2],'w',encoding='utf-8'),ensure_ascii=False)" "$CAP/meta.json" "$S/meta.json" $N
  head -c $((N * FRAME_BYTES)) "$CAP/luma.raw" > "$S/luma.raw"
fi
run() {  # run <jeu> <sortie>
  set +e
  "$LR" ff1-blocs --capture "$1" --file "$FILE" --txlog "$TXLOG" --out "$2" > "$2.out" 2>&1
  echo "code=$?" >> "$2.out"
  set -e
}
[ -f "$W/x1/summary.txt" ] || run "$S" "$W/x1"
for SIGMA in 0 0.8; do
  for f in 1.5 2 3; do
    n=x${f}_s$SIGMA
    [ -f "$W/$n/summary.txt" ] && continue
    df -h /d | tail -1
    "$VQ" --threads "$RAYON_NUM_THREADS" downscale "$S" --out "$W/jeu_$n" --factor "$f" \
      --sigma "$SIGMA" --noise 1.0 --seed 1 --tone srgb 2>&1 | tr '\r' '\n' \
      | grep -v '^réduction' > "$W/downscale_$n.log"
    run "$W/jeu_$n" "$W/$n"
    rm -f "$W/jeu_$n/luma.raw"
  done
done
rm -f "$S/luma.raw"
