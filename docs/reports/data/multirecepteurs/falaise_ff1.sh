#!/usr/bin/env bash
# Falaise du profil FF1 à une couche : versions réduites (capteur moins défini simulé) des 600
# premières images de la rafale réelle F-r3 (séance B, code 3, tenue 6, 3840 × 2160, cadrage
# 0,964), décodées par le récepteur du produit. REJEU dégradé NON VALIDÉ sur matériel
# (MODULATIONS.md §5) ; la référence ÷1 est le décodage du même sous-ensemble sans réduction.
# Usage : [SIGMA=0.8] falaise_ff1.sh <dossier de travail> [facteurs…]   (défaut : 1.1 1.25 1.5 2)
# SIGMA : flou gaussien ajouté (px de sortie) ; défaut 0,8 (réglage du §5) ; avec SIGMA=0 les
# sorties sont suffixées « _s0 » (intégration surfacique seule, bruit 1 code).
# Courbe de tons SUPPOSÉE sRGB (--tone srgb) pour l'intégration en lumière linéaire : la courbe
# réelle de la caméra (HDR actif) n'est pas sRGB ; le rejeu de A-d1 emploie --tone ramp.
# Le sous-ensemble <travail>/src600 (meta.json à 600 images, 600 premières lignes de
# frames.jsonl, luma.raw) doit exister :
#   mkdir src600 ; head -n 600 <brut>/frames.jsonl > src600/frames.jsonl ;
#   meta.json recopié avec frame_count = 600 ;
#   head -c $((600 * 3840 * 2160)) <brut>/luma.raw > src600/luma.raw   (COPIE, 4,6 Gio)
# Le premier passage (2026-12-05) a employé un LIEN PHYSIQUE vers le brut (ln) au lieu d'une
# copie : aucune écriture n'a eu lieu (lien supprimé, date du brut inchangée), mais un lien
# physique donne accès en écriture au brut de séance ; ne pas le refaire. Voir aussi
# falaise_ff1_codes.sh (copie de 300 images, supprimée à la fin).
set -euo pipefail
W=${1:?dossier de travail}; shift
FACT=${*:-1.1 1.25 1.5 2}
SHA=8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a
CAP=D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/capture/s1_F-r3_143150
VQ=D:/dev/VORQALUX/.target/lab/release/vqlab.exe
RX=D:/dev/VORQALUX/.target/main/release/vorqalux.exe
dec() {  # dec <jeu> <sortie> [options]
  local set=$1 out=$2; shift 2
  set +e
  "$RX" fast-decode --capture "$set" --out "$out" --expect-sha256 "$SHA" --progress-every 0 \
    --threads 8 "$@" > "$out.out" 2>&1
  echo "code=$?" >> "$out.out"
  set -e
  rm -rf "$out/store"
}
[ -d "$W/ref600" ] || dec "$CAP" "$W/ref600" --frames 0..600
SIGMA=${SIGMA:-0.8}
SUF=""; [ "$SIGMA" = 0.8 ] || SUF="_s$SIGMA"
for f in $FACT; do
  n=x$f$SUF
  [ -d "$W/$n" ] && continue
  "$VQ" --threads 8 downscale "$W/src600" --out "$W/jeu_$n" --factor "$f" --sigma "$SIGMA" \
    --noise 1.0 --seed 1 --tone srgb 2>&1 | tr '\r' '\n' | grep -v '^réduction' > "$W/downscale_$n.log"
  dec "$W/jeu_$n" "$W/$n"
  rm -f "$W/jeu_$n/luma.raw"
done
