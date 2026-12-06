#!/usr/bin/env bash
# Rejeu multirésolution de la rafale réelle A-d1 (séance 1, 3840 × 2160, 386 images) : REJEU
# dégradé, NON VALIDÉ sur matériel (MODULATIONS.md §5). Binaire du labo FIGÉ de la séance
# (commit 1f871d2), mêmes options que l'analyse d'origine (recalage pilots, égalisation locale,
# pureté 0,95, fenêtre 0, journal de l'émetteur), courbe de tons estimée sur les rampes.
# Usage : [SIGMA=0.8] [MR_SEULEMENT=1] rejeu_multires_Ad1.sh <dossier de travail>
#   SIGMA : flou gaussien AJOUTÉ (px de sortie) aux facteurs > 1 ; défaut 0,8 (réglage du §5,
#   ajusté en simulation). Le point ÷1 n'est jamais flouté (jeu d'origine). Avec SIGMA ≠ 0.8,
#   les sorties sont suffixées « _s<SIGMA> » (mr_s0/, pts_s0/…). MR_SEULEMENT=1 : multires
#   seul (information et RS dur), sans les codes souples.
# Lecture seule du dossier de séance.
set -euo pipefail
W=${1:?dossier de travail}
SIGMA=${SIGMA:-0.8}
SUF=""; [ "$SIGMA" = 0.8 ] || SUF="_s$SIGMA"
SD=D:/dev/VORQALUX/work/lab/seance1-20261203
VQ=$SD/bin/vqlab.exe
CAMP=$SD/tools-1f871d2/lab/campaigns/seance1/modulations_ecranA.json
CAP=$SD/A-d1/capture/s1_A-d1_091552
TXLOG=$SD/A-d1/tx_log.jsonl
COMMON=(--campaign "$CAMP" --txlog "$TXLOG" --align pilots --eq local --purity 0.95 --window 0)
mkdir -p "$W"
# 1. multires : ÷1 (jeu d'origine, contrôle d'identité avec l'analyse de séance), ÷1,5, ÷2, ÷3
"$VQ" --threads 8 multires "$CAP" --out "$W/mr$SUF" --factors 1,1.5,2,3 --tone ramp \
  --sigma "$SIGMA" --noise 1.0 "${COMMON[@]}" 2>&1 | tr '\r' '\n' | grep -v '^analyse multi' > "$W/mr$SUF.log"
[ "${MR_SEULEMENT:-0}" = 1 ] && exit 0
# 2. jeux réduits (même réduction, graine 1) puis codes souples par classe sur les émissions
#    du verdict multi-récepteurs ; chaque jeu réduit est supprimé après usage.
CONDS=p1d2-c2-rs,mix248-prop-rs,mix248-equi-rs,mix248-prop-b-rs,p1d3-c1-rs,p1d3-c1-fins-rs,mix1248-prop-rs,bin-c4-rs,bin-c8-rs,bin-c2-rs,bin-c3-rs,p0-c2-rs,p1d2-c1-rs
for f in ${FACTEURS_CODES:-1.5 2 3}; do
  "$VQ" --threads 8 downscale "$CAP" --out "$W/jeu_x$f$SUF" --factor "$f" --sigma "$SIGMA" --noise 1.0 \
    --seed 1 --tone ramp --campaign "$CAMP" 2>&1 | tr '\r' '\n' | grep -v '^réduction' > "$W/downscale_x$f$SUF.log"
  "$VQ" --threads 8 codes "$W/jeu_x$f$SUF" --out "$W/pts$SUF/x$f/codes" "${COMMON[@]}" \
    --interleave aucun,etat --batch 3 --conds "$CONDS" 2>&1 | tr '\r' '\n' \
    | grep -v '^\(analyse\|codes\) [0-9]' > "$W/codes_x$f$SUF.log"
  rm -f "$W/jeu_x$f$SUF/luma.raw"
done
