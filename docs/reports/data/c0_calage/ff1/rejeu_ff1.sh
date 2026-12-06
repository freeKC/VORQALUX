#!/usr/bin/env bash
# Lot A2 (ADR 0013), tâche « ff1 » : rejeu en coset des quatre captures FF1 DIRECTES de la séance
# C0 (2026-12-05 ; F-r6, F-t3, F-z3, F-z3b) aux codes 0 à 6, produit actuel (ff1-run,
# étalonnage figé a-hist64x2-w8) puis égaliseur à voisinage du produit (ff1-edge, variante
# isi-produit+produit, implémentation du lot L8c), et rejeu RÉDUIT de F-r6 ÷2 (vqlab downscale,
# courbe sRGB supposée, bruit 1 code, graine 1 : commande de MULTIRECEPTEURS_preuves.md § 4.2 et
# de docs/reports/data/multirecepteurs/falaise_ff1_codes.sh) aux flous σ = 0, 0,4 et 0,8 px de
# sortie, pour K2 (contre F-t3 direct).
#
# Nature : REJEU hors ligne de captures physiques prises TÉLÉPHONE TENU À LA MAIN (pas un
# transfert). Lecture seule des données de séance et des copies vérifiées de E: ; rien n'est écrit
# hors de $W et $WE.
# Usage : bash rejeu_ff1.sh [étapes…]   (défaut : directes reduites nets)
#   directes : ff1-run puis ff1-edge sur F-t3, F-z3, F-z3b, F-r6 (sorties $W/runs/<étape>-run,
#              <étape>-edge) ; une sortie déjà faite (summary.txt présent) est sautée
#   reduites : F-r6 ÷2 aux flous $SIGMAS (jeu réduit sur $WE, luma.raw supprimé après usage)
#   nets     : net_rates.py table (CALCUL, NET D5 du produit) sur chaque sortie ff1-run
# Puis : python -I -X utf8 tableau_ff1.py (tables et verdicts de ce dossier).
# Fils : RAYON_NUM_THREADS=8 (mémoire du PC courte), une commande lourde à la fois.
# Binaire : ff1-labreplay compilé en release sur l'arbre 4cfddb1 (aucune différence de crates/ ni
# de lab/ jusqu'à fc4b52c) PLUS la sortie variantes_etats.csv de ff1-edge (pertes par état évalué,
# ajoutée par cette tâche ; aucun autre changement ; SHA-256 11605dbf…feefdd), copié dans
# $W/bin/ff1-labreplay2.exe. Les sorties F-t3-run, F-z3-run et F-z3b-run viennent du binaire de
# 4cfddb1 sans cet ajout ($W/bin/ff1-labreplay.exe, SHA-256 095d4b81…c31c33f ; ff1-run n'est pas
# touché par l'ajout) ; F-t3-edge a été refaite avec le nouveau binaire, l'ancienne sortie gardée
# dans $W/runs/F-t3-edge_bin4cfddb1 redonne les mêmes lignes de rejeu (contrôlé par diff).
set -u
W=${W:-D:/dev/VORQALUX/work/c0/ff1}
WE=${WE:-E:/VORQALUX_debord/travail_c0/ff1}
S=D:/dev/VORQALUX/work/lab/seanceC0-20261205
E=E:/VORQALUX_debord/seanceC0-20261205
F=D:/dev/VORQALUX/work/ff1/seanceB/f24m.bin
LR=${LR:-$W/bin/ff1-labreplay2.exe}
VQ=$S/bin/vqlab.exe
REPO=$(cd "$(dirname "$0")/../../../../.." && pwd)
NR=$REPO/docs/reports/data/ff1_hauts_rendements/net_rates.py
SIGMAS=${SIGMAS:-0 0.8 0.4}
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-8}
mkdir -p "$W/runs" "$WE" || exit 1
jeu() { case $1 in
  F-r6) echo s1_F-r6_183438 ;; F-t3) echo s1_F-t3_185450 ;;
  F-z3) echo s1_F-z3_185541 ;; F-z3b) echo s1_F-z3b_185633 ;; esac; }
verifie() { # jeu → 0 si luma.raw a la taille annoncée par meta.json
  python -I -X utf8 -c "import json,os,sys; m=json.load(open(sys.argv[1]+'/meta.json',encoding='utf-8')); \
n=m['width']*m['height']*m['frame_count']; s=os.path.getsize(sys.argv[1]+'/luma.raw'); \
print('taille', s, 'attendue', n); sys.exit(0 if s==n else 1)" "$1"
}
rc_all=0
run_pair() { # étape capture nom
  local e=$1 cap=$2 n=$3 fd=""
  [ "$n" = "$e" ] && fd="--fast-decode $S/$e/decode/rapport"
  if [ ! -f "$W/runs/$n-run/summary.txt" ]; then
    date "+%F %T début ff1-run $n"
    # shellcheck disable=SC2086
    "$LR" ff1-run --capture "$cap" --file "$F" --txlog "$S/$e/tx_log.jsonl" \
      --out "$W/runs/$n-run" --codes ff1 $fd > "$W/runs/$n-run.out" 2>&1
    rc=$?; echo "code=$rc" >> "$W/runs/$n-run.out"; echo "ff1-run $n : code $rc"
    # code 4 (écart rejeu / produit) est un résultat à publier, pas une panne
    [ "$rc" -eq 0 ] || [ "$rc" -eq 4 ] || [ "$rc" -eq 6 ] || rc_all=1
  fi
  if [ ! -f "$W/runs/$n-edge/summary.txt" ]; then
    date "+%F %T début ff1-edge $n"
    "$LR" ff1-edge --capture "$cap" --file "$F" --txlog "$S/$e/tx_log.jsonl" \
      --out "$W/runs/$n-edge" --shift-every 0 --codes 0,1,2,3,4,5,6 \
      --variants produit,isi-produit+produit > "$W/runs/$n-edge.brut" 2>&1
    rc=$?; echo "code=$rc" >> "$W/runs/$n-edge.brut"; echo "ff1-edge $n : code $rc"
    grep -v "^images" "$W/runs/$n-edge.brut" > "$W/runs/$n-edge.log"
    [ "$rc" -eq 0 ] || rc_all=1
  fi
}
directes() {
  for e in F-t3 F-z3 F-z3b F-r6; do
    cap=$E/$e/capture/$(jeu $e)
    verifie "$cap" || { echo "$e : copie incomplète, sautée"; rc_all=1; continue; }
    run_pair "$e" "$cap" "$e"
  done
}
reduites() {
  src=$E/F-r6/capture/$(jeu F-r6)
  verifie "$src" || { echo "F-r6 : copie incomplète"; rc_all=1; return; }
  for s in $SIGMAS; do
    n=F-r6_x2_s$s
    if [ -f "$W/runs/$n-run/summary.txt" ] && [ -f "$W/runs/$n-edge/summary.txt" ]; then continue; fi
    j=$WE/jeu_$n
    if [ ! -f "$j/luma.raw" ]; then
      date "+%F %T début downscale $n"
      "$VQ" downscale "$src" --threads 8 --out "$j" --factor 2 --sigma "$s" --noise 1.0 \
        --seed 1 --tone srgb 2>&1 | tr '\r' '\n' | grep -v '^réduction' > "$W/runs/downscale_$n.log"
    fi
    verifie "$j" || { echo "$n : jeu réduit incomplet"; rc_all=1; continue; }
    run_pair F-r6 "$j" "$n"
    rm -f "$j/luma.raw"
  done
}
nets() {
  for d in "$W"/runs/*-run; do
    [ -f "$d/summary.txt" ] || continue
    n=$(basename "$d" -run)
    PYTHONIOENCODING=utf-8 python -I -X utf8 "$NR" table --repo "$REPO" --name "$n" --lab "$d" \
      --replay "$d" --out "$d/net.csv" > "$d.net.log" 2>&1 || { echo "net $n : échec"; rc_all=1; }
  done
}
for step in ${*:-directes reduites nets}; do "$step"; done
date "+%F %T FIN rc=$rc_all"
exit $rc_all
