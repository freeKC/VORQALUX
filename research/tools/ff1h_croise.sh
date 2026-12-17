#!/usr/bin/env bash
# Essai CROISÉ d'une session FF1 à types mêlés (ADR 0012, révision FF1-H « 8-MR », lot A5),
# pleine résolution :
#
#   fichier pseudo-aléatoire
#     → `vorqalux send --profile fast --program … --offscreen` (VRAI émetteur, chemin hors
#       écran : même producteur d'états, même rendu, même journal --txlog qu'à l'écran ; images
#       brutes enregistrées ; aucune fenêtre)
#     → le MÊME signal filmé par plusieurs caméras SYNTHÉTIQUES `vorqalux-lab fast-synth --emitted`
#       (échelle de récepteurs du registre de G : E1 4K de près 0,95, E2 1440p 0,633, E3 1080p
#       0,475, E4 720p 0,317, E5' 640 × 360 0,158 ; flou 0,4 px par défaut), l'une après l'autre,
#       toutes depuis le début de l'émission
#     → `vorqalux-lab fast-decode --neighbor-eq` (VRAI récepteur hors ligne, configuration du verdict
#       au registre) sur chaque jeu, plus le décodage SANS égaliseur (publié), et pour E3 la
#       condition 5 du critère de G (`--types exclude-densest`) ; `ff1-labreplay ff1-run` sur la
#       prise E1 (option --ff1-run : GMI par type, rejeu en coset)
#     → bilan (`research/tools/ff1h_croise_bilan.py`) : par récepteur, types lus, SHA-256, débit de
#       fichier, NET D5 par type, D(r), plage dynamique P = D(E1) / D(r_min) et coût au plus fort,
#       concordance de types.csv avec le journal de l'émetteur.
#
# SIMULATION : les caméras ne sont calibrées sur aucun matériel (ni le téléphone, ni l'écran) ;
# l'essai valide la chaîne logicielle (émetteur → récepteur, types, géométries, décodeurs par
# cellule), JAMAIS une marge physique ni un débit du téléphone. Aucune mesure.
#
# Usage (Git Bash, depuis n'importe où) :
#   research/tools/ff1h_croise.sh --work DOSSIER [--program G-A|G-C|P-C|<texte>] [--size OCTETS]
#       [--rx "E1:3840x2160:0.95:17 E3:1920x1080:0.475:58"] [--blurs "0.4"] [--hold 6]
#       [--module 20] [--screen 3200x2000] [--seed 1] [--initial-counter N] [--ff1-run]
#       [--sans-egaliseur 0|1] [--no-build] [--keep]
# Récepteur : NOM:CAPTEURxH:ÉCHELLE:SECONDES (NOM sans espace ; E3 porte la condition 5).
# Défauts par programme (registre de G, ADR 0013 révision après C0, durées de prise § 6) :
#   G-A  c2:3x10,c2:0x6, 12 Mio, E1 13 s, E3 54 s, E4 20 s ;
#   G-C  c2:3x4,c2:2x3,c4:3x4,c8:0x5, 512 Kio, E1 17 s, E2 20 s, E3 58 s, E4 58 s, E5' 58 s ;
#   P-C  c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1 (pour mémoire, hors registre), 256 Kio,
#        E1 12 s, E3 20 s, E4 45 s.
# Disque (CALCUL) : 6,4 Mo par état émis (images brutes 3200 × 2000), plus le plus gros jeu
# filmé (8,3 Mo par image 4K) ; le script refuse si D: garderait moins de 6 Go libres. Les jeux
# filmés sont supprimés après leur décodage, les images brutes à la fin (sauf --keep).
# Code de retour : 0 si le bilan est PASS (critères SIMULATION du bilan), 1 sinon, 64 usage.
set -euo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/../.." && pwd)"
program=G-C size="" rx="" blurs="0.4" hold=6 module=20 screen="3200x2000" seed=1 counter=""
ff1run=0 sans_eq=1 build=1 keep=0 work=""

while [ $# -gt 0 ]; do
  case "$1" in
    --work) work="$2"; shift 2 ;;
    --program) program="$2"; shift 2 ;;
    --size) size="$2"; shift 2 ;;
    --rx) rx="$2"; shift 2 ;;
    --blurs) blurs="$2"; shift 2 ;;
    --hold) hold="$2"; shift 2 ;;
    --module) module="$2"; shift 2 ;;
    --screen) screen="$2"; shift 2 ;;
    --seed) seed="$2"; shift 2 ;;
    --initial-counter) counter="$2"; shift 2 ;;
    --ff1-run) ff1run=1; shift ;;
    --sans-egaliseur) sans_eq="$2"; shift 2 ;;
    --no-build) build=0; shift ;;
    --keep) keep=1; shift ;;
    -h|--help) sed -n '2,42p' "$0"; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
[ -n "$work" ] || { echo "--work DOSSIER exigé" >&2; exit 64; }

case "$program" in
  G-A) nom=G-A text="c2:3x10,c2:0x6" size="${size:-12582912}"
       rx="${rx:-E1:3840x2160:0.95:13 E3:1920x1080:0.475:54 E4:1280x720:0.3167:20}" ;;
  G-C) nom=G-C text="c2:3x4,c2:2x3,c4:3x4,c8:0x5" size="${size:-524288}"
       rx="${rx:-E1:3840x2160:0.95:17 E2:2560x1440:0.6333:20 E3:1920x1080:0.475:58 E4:1280x720:0.3167:58 E5p:640x360:0.1583:58}" ;;
  P-C) nom=P-C text="c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1" size="${size:-262144}"
       rx="${rx:-E1:3840x2160:0.95:12 E3:1920x1080:0.475:20 E4:1280x720:0.3167:45}" ;;
  *) nom=programme text="$program"
     [ -n "$size" ] && [ -n "$rx" ] || { echo "programme libre : --size et --rx exigés" >&2; exit 64; } ;;
esac
screen_w="${screen%x*}" screen_h="${screen#*x}"
case "$hold" in 6|8) ;; *) echo "--hold 6 ou 8" >&2; exit 64 ;; esac
states_per_s=$(( 120 / hold ))

# Récepteurs : contrôle de forme, durée la plus longue, plus gros jeu filmé (Mo).
max_s=0 cap_mb=0
for r in $rx; do
  IFS=: read -r rn rs rsc rsec <<< "$r"
  [[ "$rn" =~ ^[A-Za-z0-9_-]+$ && "$rs" =~ ^[0-9]+x[0-9]+$ && "$rsc" =~ ^[0-9.]+$ && "$rsec" =~ ^[0-9]+$ ]] \
    || { echo "récepteur mal formé : $r (NOM:LxH:ÉCHELLE:SECONDES)" >&2; exit 64; }
  [ "$rsec" -gt "$max_s" ] && max_s=$rsec
  mb=$(( (rsec + 1) * 30 * ${rs%x*} * ${rs#*x} / 1000000 + 1 ))
  [ "$mb" -gt "$cap_mb" ] && cap_mb=$mb
done
for b in $blurs; do
  [[ "$b" =~ ^[0-9.]+$ ]] || { echo "flou mal formé : $b" >&2; exit 64; }
done
states=$(( (max_s + 2) * states_per_s ))

# shellcheck disable=SC1091
source "$depot/tools/env.sh"
bin="$CARGO_TARGET_DIR/release"
if [ "$build" = 1 ]; then
  (cd "$depot" && cargo build --release --offline -j 8 -p vorqalux-desktop -p vorqalux-lab)
fi
labbin="${CARGO_TARGET_DIR%/*}/ff1-labreplay/release/ff1-labreplay.exe"
if [ "$ff1run" = 1 ] && [ ! -x "$labbin" ]; then
  echo "--ff1-run : $labbin absent (CARGO_TARGET_DIR=…/ff1-labreplay cargo build --release --offline --manifest-path crates/fast/labreplay/Cargo.toml)" >&2
  exit 64
fi

mkdir -p "$work"
cd "$work"
[ ! -e tx ] && [ ! -e rx ] || { echo "$work contient déjà tx/ ou rx/ : dossier de travail neuf exigé" >&2; exit 64; }

# Budget disque (CALCUL) : images brutes + le plus gros jeu filmé (+ 1 s de marge).
raw_mb=$(( states * screen_w * screen_h / 1000000 + 1 ))
libre_mb=$(df -m . | awk 'NR==2 {print $4}')
echo "budget disque : images brutes ≈ $raw_mb Mo ($states états), plus gros jeu filmé ≈ $cap_mb Mo ; libre $libre_mb Mo"
if [ $(( libre_mb - raw_mb - cap_mb )) -lt 6000 ]; then
  echo "refus : moins de 6 Go resteraient libres (réduire --size ou les durées --rx)" >&2
  exit 1
fi

py() { PYTHONIOENCODING=utf-8 python -I -X utf8 "$@"; }
t0=$(date +%s)

# 1. Fichier pseudo-aléatoire déterministe et son SHA-256.
py - "$size" "$seed" <<'EOF'
import random, sys
n, graine = int(sys.argv[1]), int(sys.argv[2])
r = random.Random(0xF1C8 ^ graine)
with open("source.bin", "wb") as f:
    reste = n
    while reste:
        k = min(reste, 1 << 20)
        f.write(r.randbytes(k))
        reste -= k
EOF
sha=$(sha256sum source.bin | cut -d' ' -f1)
echo "fichier source.bin : $size octets, SHA-256 $sha ; programme $nom ($text)"

# 2. Émetteur réel, chemin hors écran (carrousel continu, borné à N états).
tx_opts=(--profile fast --program "$text" --hold "$hold" --module "$module"
  --offscreen tx --screen "$screen" --store raw --states "$states"
  --max-raw-mb "$(( raw_mb + 1 ))" --loop --txlog tx_txlog.jsonl --report tx_report.json)
[ -n "$counter" ] && tx_opts+=(--initial-counter "$counter")
echo "émetteur : vorqalux send source.bin ${tx_opts[*]}"
"$bin/vorqalux.exe" send source.bin "${tx_opts[@]}" > tx_sortie.txt 2>&1 \
  || { cat tx_sortie.txt; echo "ÉCHEC de l'émetteur" >&2; exit 1; }
grep -E "programme|type [0-9]|table T|états :" tx_sortie.txt | head -12 || true

# 3. Récepteurs, l'un après l'autre (jeu filmé supprimé après décodage).
mkdir -p rx
printf '{"programme": "%s", "texte": "%s", "taille": %s, "sha256": "%s", "tenue": %s, "module": %s, "ecran": "%s", "etats_emis": %s, "recepteurs": [' \
  "$nom" "$text" "$size" "$sha" "$hold" "$module" "$screen" "$states" > recepteurs.json
first=1
for r in $rx; do
  IFS=: read -r rn rs rsc rsec <<< "$r"
  for b in $blurs; do
    d="rx/${rn}_b${b}"
    mkdir -p "$d"
    frames_mb=$(( (rsec + 1) * 30 * ${rs%x*} * ${rs#*x} / 1000000 + 64 ))
    synth_opts=(--capture "$d/cap" --emitted tx --emitted-txlog tx_txlog.jsonl --sensor "$rs"
      --scale "$rsc" --blur "$b" --seconds "$rsec" --seed "$seed" --max-bytes "${frames_mb}000000" --json)
    echo "caméra $rn (flou $b) : vorqalux-lab fast-synth ${synth_opts[*]}"
    "$bin/vorqalux-lab.exe" fast-synth "${synth_opts[@]}" > "$d/synth.json" 2> "$d/synth_progression.txt" \
      || { tail -5 "$d/synth_progression.txt"; echo "ÉCHEC de la caméra $rn" >&2; exit 1; }
    dec() { # dossier, options supplémentaires
      local out="$1"; shift
      set +e
      "$bin/vorqalux-lab.exe" fast-decode --capture "$d/cap" --out "$d/$out" --expect-sha256 "$sha" \
        --progress-every 0 --json "$@" > "$d/$out.json" 2> "$d/$out.err"
      local rc=$?
      set -e
      echo "  fast-decode $out ${*:-} : code $rc"
      rm -rf "$d/$out/store"
    }
    dec dec_eq --neighbor-eq
    [ "$sans_eq" = 1 ] && dec dec
    case "$rn" in E3*) dec dec_xd --neighbor-eq --types exclude-densest ;; esac
    if [ "$ff1run" = 1 ] && [[ "$rn" == E1* ]]; then
      set +e
      "$labbin" ff1-run --capture "$d/cap" --file source.bin --txlog tx_txlog.jsonl \
        --tx-states tx/states.jsonl --out "$d/ff1run" --codes affiche > "$d/ff1run.txt" 2>&1
      echo "  ff1-run (prise $rn, codes affichés) : code $?"
      set -e
    fi
    [ "$keep" = 1 ] || rm -f "$d/cap/luma.raw"
    [ "$first" = 1 ] || printf ',' >> recepteurs.json
    first=0
    printf '{"nom": "%s", "capteur": "%s", "echelle": %s, "flou": %s, "secondes": %s, "dossier": "%s"}' \
      "$rn" "$rs" "$rsc" "$b" "$rsec" "$d" >> recepteurs.json
  done
done
printf ']}\n' >> recepteurs.json
[ "$keep" = 1 ] || rm -f tx/states.raw source.bin
echo "durée de l'essai : $(( $(date +%s) - t0 )) s"

# 4. Bilan.
set +e
py "$depot/research/tools/ff1h_croise_bilan.py" --work . > bilan.txt
rc=$?
set -e
cat bilan.txt
exit $rc
