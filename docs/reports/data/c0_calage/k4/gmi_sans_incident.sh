#!/usr/bin/env bash
# Tâche k4 (lot A4, ADR 0013) : GMI de F-r6 SANS les images de l'incident (REJEU ff1-edge, produit
# et égaliseur à voisinage isi-produit+produit), pour le critère R / GMI ≤ 0,80 de D2.8 en R1.
# L'agent ff1 n'a publié la GMI de l'égaliseur que sur toute la rafale (0,9230) ; le seuil du code 4
# est 0,9375 : la GMI sans l'incident décide si le code 4 serait admis comme type dense.
#
# Images retirées : 0 à 3 (états de rang 0 à 2) et 320 à 345 (états de rang 214 à 230), la règle
# géométrique de l'agent ff1 (incident_F-r6.csv), rédigée après la localisation des pertes de F-r6
# (STATUS.md, 19 h 20) : 3 états du début de rafale et 17 autour de l'incident. Deux plages
# rejouées séparément (--frames a..b, b exclu) : 4..320 et 346..932 ; la GMI des deux plages est
# combinée par k4.py, pondérée par le nombre de cellules échantillonnées (variantes_zones.csv).
# Téléphone TENU À LA MAIN pendant toute la séance : REJEU d'une capture de canal en usage à la main.
#
# Lecture seule de la copie vérifiée de E: ; sorties dans $W (hors dépôt) ; pièces copiées ici.
set -u
W=${W:-D:/dev/VORQALUX/work/c0/k4}
S=D:/dev/VORQALUX/work/lab/seanceC0-20261205
CAP=E:/VORQALUX_debord/seanceC0-20261205/F-r6/capture/s1_F-r6_183438
F=D:/dev/VORQALUX/work/ff1/seanceB/f24m.bin
# binaire de l'agent ff1 (SHA-256 11605dbf…feefdd), voir ../ff1/rejeu_ff1.sh
LR=${LR:-D:/dev/VORQALUX/work/c0/ff1/bin/ff1-labreplay2.exe}
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-6}
ICI=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$W" "$ICI/pieces" || exit 1
python -I -X utf8 -c "import json,os,sys; m=json.load(open(sys.argv[1]+'/meta.json',encoding='utf-8')); \
n=m['width']*m['height']*m['frame_count']; s=os.path.getsize(sys.argv[1]+'/luma.raw'); \
print('taille', s, 'attendue', n); sys.exit(0 if s==n else 1)" "$CAP" || { echo "copie incomplète"; exit 1; }
for pl in 4..320 346..932; do
  n=F-r6-edge-${pl/../_}
  if [ ! -f "$W/$n/summary.txt" ]; then
    date "+%F %T début ff1-edge $n"
    "$LR" ff1-edge --capture "$CAP" --file "$F" --txlog "$S/F-r6/tx_log.jsonl" \
      --out "$W/$n" --frames "$pl" --shift-every 0 --codes 0 \
      --variants produit,isi-produit+produit > "$W/$n.brut" 2>&1
    rc=$?; echo "code=$rc" >> "$W/$n.brut"; echo "ff1-edge $n : code $rc"
    [ "$rc" -eq 0 ] || exit 1
  fi
  cp "$W/$n/summary.txt" "$ICI/pieces/${n}_summary.txt"
  cp "$W/$n/variantes.csv" "$ICI/pieces/${n}_variantes.csv"
  cp "$W/$n/variantes_zones.csv" "$ICI/pieces/${n}_variantes_zones.csv"
done
