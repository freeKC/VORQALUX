#!/usr/bin/env bash
# Séance C0 (2026-12-05), volet « labo » du critère K2 : rejeu réduit des captures directes du
# labo par le binaire `vqlab` FIGÉ de la séance, mêmes options que l'analyse de séance
# (`commands.log` de chaque étape : recalage pilots, égalisation locale, pureté 0,95, fenêtre 0,
# journal de l'émetteur, courbe sRGB supposée par défaut), bruit 1 code, trois flous ajoutés
# (σ = 0, 0,4 et 0,8 px de sortie ; 0,8 est le défaut de `vqlab multires`).
#
#   - A-m1 (3840×2160) réduit à ÷1,5, ÷2, ÷3 (et ÷1 à σ 0 : contrôle d'identité avec l'analyse
#     de séance) : à comparer aux captures directes A-m5, A-m3, A-m6 (et, en contrôle croisé, à
#     A-d3 et A-d6) ;
#   - A-m3 et A-d3 (1920×1080) réduits à ÷1,5 (1280×720) : à comparer à A-m6 et A-d6.
# Téléphone TENU À LA MAIN : la source et la cible sont deux prises distinctes, à des échelles
# différentes (echelles.csv) ; l'écart de pose est une limite de chaque comparaison.
#
# Lecture seule des données de séance ; bruts lus sur les copies vérifiées de E: (le dossier de
# séance sur D: les perd au fil du déchargement). Une commande lourde à la fois, 8 fils au plus.
#
# Usage : bash rejeu_reduit.sh <dossier de sortie>   (ex. D:/dev/VORQALUX/work/c0/labo2/rejeu)
set -euo pipefail
OUT=${1:?dossier de sortie}
S=D:/dev/VORQALUX/work/lab/seanceC0-20261205
E=E:/VORQALUX_debord/seanceC0-20261205
VQ=$S/bin/vqlab.exe
CM=$S/gel-4cfddb1/campaigns/seance1/multirecepteurs_ecranA.json
CD=$S/gel-4cfddb1/campaigns/seance1/modulations_ecranA.json
TH=${THREADS:-8}

jeu() { # étape → dossier du jeu de captures (copie vérifiée de E:), contrôle de taille
  local step=$1 d
  d=$(ls -d "$E/$step/capture/"*/ | head -n 1)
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

mr() { # étape campagne facteurs sigma sortie [options supplémentaires]
  local step=$1 camp=$2 fac=$3 sig=$4 o=$5 cap
  shift 5
  cap=$(jeu "$step")
  mkdir -p "$o"
  echo "== $step ÷{$fac} σ $sig $* → $o"
  "$VQ" multires "$cap" --out "$o" --factors "$fac" --sigma "$sig" --noise 1 \
    --campaign "$camp" --screen 3200x2000 --refresh 120 --txlog "$S/$step/tx_log.jsonl" \
    --threads "$TH" "$@" > "$o.log" 2>&1
  tail -n 1 "$o.log"
}

mr A-m1 "$CM" 1,1.5,2,3 0   "$OUT/A-m1_s0"
mr A-m1 "$CM" 1.5,2,3   0.4 "$OUT/A-m1_s0.4"
mr A-m1 "$CM" 1.5,2,3   0.8 "$OUT/A-m1_s0.8"
for sig in 0 0.4 0.8; do
  mr A-m3 "$CM" 1.5 "$sig" "$OUT/A-m3_s$sig"
  mr A-d3 "$CD" 1.5 "$sig" "$OUT/A-d3_s$sig"
done
# Sensibilité au domaine d'intégration (ajout de la reprise) : courbe de tons estimée sur les
# rampes de la capture (`--tone ramp`, réglage de MULTIRECEPTEURS_preuves.md § 3.2) au lieu de la
# courbe sRGB supposée, σ 0.
mr A-m1 "$CM" 1.5,2,3 0 "$OUT/A-m1_ramp_s0" --tone ramp
