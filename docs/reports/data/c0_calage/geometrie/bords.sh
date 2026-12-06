#!/usr/bin/env bash
# Régénère bords/bords_<étape>.csv (MESURE : bords de l'écran lus sur les luma.raw de la séance C0).
# Lit les copies vérifiées E:/VORQALUX_debord/seanceC0-20261205/<étape>/capture/<jeu>/ (luma.raw,
# frames.jsonl, meta.json) ; bords.py refuse un luma.raw dont la taille ne vaut pas
# largeur × hauteur × frame_count (meta.json). Aucune image n'est écrite. ≈ 2 min sur ce PC (2026-12-05).
# Le luma.raw du cadrage (A-reglage-cadrage-180110) n'existe plus (supprimé après analyse) : NOT RUN.
set -euo pipefail
ICI="$(cd "$(dirname "$0")" && pwd)"
E="${C0_BRUTS:-/e/VORQALUX_debord/seanceC0-20261205}"
mkdir -p "$ICI/bords"
r() {
  local st=$1; shift
  local cap
  cap=$(ls -d "$E/$st"/capture/*/)
  echo "$(date +%T) $st"
  python -I -X utf8 "$ICI/bords.py" "${cap%/}" "$ICI/bords/bords_$st.csv" "$@"
}
r F-t3 --pas 3 --plages 0-30
r A-m3 --pas 1
r A-m6 --pas 1
r F-z3 --pas 3
r F-z3b --pas 6 --plages 0-30
r A-d3 --pas 2
r A-d6 --pas 1
r A-m5 --pas 2
r F-r6 --pas 3 --plages 0-30,300-360
r A-m1 --pas 2
python -I -X utf8 -B "$ICI/geometrie.py"
python -I -X utf8 -B "$ICI/bouge.py"
