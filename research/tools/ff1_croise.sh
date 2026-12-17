#!/usr/bin/env bash
# Essai CROISÉ des deux binaires du profil rapide FF1 (ADR 0012, intégration des lots L5 et L6) :
#
#   fichier pseudo-aléatoire
#     → `vorqalux send --profile fast --offscreen` (VRAI émetteur, chemin hors écran : même
#       producteur d'états, même rendu, même journal --txlog qu'à l'écran ; images brutes
#       enregistrées)
#     → `vorqalux-lab fast-synth --emitted` (caméra SYNTHÉTIQUE vq-sim du lot L6 : 30 i/s, obturateur
#       déroulant, perspective, flou, bruit, vignetage, dérive ; elle filme les images exactes de
#       l'émetteur, présentation par présentation selon son journal)
#     → jeu `vqlab-capture-1`
#     → `vorqalux-lab fast-decode --expect-sha256` (VRAI récepteur hors ligne) → fichier
#     → SHA-256 identique exigé, puis recoupement journal de l'émetteur / rapport du récepteur
#       (`research/tools/ff1_croise_txlog.py` : cadence, état affiché de chaque état décodé).
#
# SIMULATION : la caméra n'est calibrée sur aucun matériel ; l'essai valide l'emboîtement des deux
# binaires et la chaîne logicielle, pas le canal optique. Aucune fenêtre n'est ouverte.
#
# Usage (Git Bash, depuis n'importe où) :
#   research/tools/ff1_croise.sh --work DOSSIER [--mode petit|pleine] [--code 1] [--hold 8|6]
#       [--size OCTETS] [--states N] [--seed 1] [--drop P] [--initial-counter N]
#       [--start-s S] [--phase-ms MS] [--experimental-codes] [--no-build] [--keep]
# --start-s : arrivée de la caméra S secondes après la première image (émetteur en carrousel
# continu, cas de la séance B) ; --phase-ms : phase de la caméra par rapport aux états.
# Défauts : mode petit (écran 1280×800, M = 8, capteur 1408×880, 300 Kio, 70 états, compteur
# initial 4294967270 pour exercer le rebouclage du compteur) ; mode pleine : écran 3200×2000,
# M = 20, capteur 3840×2160, --size et --states à donner (≈ 6,4 Mo par état enregistré et
# ≈ 8,3 Mo par image filmée : le script refuse si D: garderait moins de 6 Go libres).
# Les gros fichiers (images brutes de l'émetteur, luma.raw, fichier reconstruit) sont supprimés
# dès qu'ils ne servent plus, sauf --keep.
# Code de retour : 0 si SHA-256 identique et recoupement concordant, 1 sinon, 64 usage.
set -euo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/../.." && pwd)"
mode=petit code=1 hold=8 size="" states="" work="" seed=1 drop=0 counter="" exp=0 build=1 keep=0
start_s=0 phase_ms=0

while [ $# -gt 0 ]; do
  case "$1" in
    --mode) mode="$2"; shift 2 ;;
    --code) code="$2"; shift 2 ;;
    --hold) hold="$2"; shift 2 ;;
    --size) size="$2"; shift 2 ;;
    --states) states="$2"; shift 2 ;;
    --work) work="$2"; shift 2 ;;
    --seed) seed="$2"; shift 2 ;;
    --drop) drop="$2"; shift 2 ;;
    --initial-counter) counter="$2"; shift 2 ;;
    --start-s) start_s="$2"; shift 2 ;;
    --phase-ms) phase_ms="$2"; shift 2 ;;
    --experimental-codes) exp=1; shift ;;
    --no-build) build=0; shift ;;
    --keep) keep=1; shift ;;
    -h|--help) sed -n '2,30p' "$0"; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
[ -n "$work" ] || { echo "--work DOSSIER exigé" >&2; exit 64; }

case "$mode" in
  petit)
    screen_w=1280 screen_h=800 module=8 sensor="1408x880" sensor_w=1408 sensor_h=880
    geo=(--yaw 2 --pitch -1.5)
    size="${size:-307200}" states="${states:-70}" counter="${counter:-4294967270}" ;;
  pleine)
    screen_w=3200 screen_h=2000 module=20 sensor="3840x2160" sensor_w=3840 sensor_h=2160
    geo=()
    [ -n "$size" ] && [ -n "$states" ] || { echo "mode pleine : --size et --states exigés" >&2; exit 64; } ;;
  *) echo "mode $mode inconnu (petit, pleine)" >&2; exit 64 ;;
esac

# shellcheck disable=SC1091
source "$depot/tools/env.sh"
bin="$CARGO_TARGET_DIR/release"
if [ "$build" = 1 ]; then
  (cd "$depot" && cargo build --release --offline -p vorqalux-desktop -p vorqalux-lab)
fi

mkdir -p "$work"
cd "$work"
for d in tx cap dec; do
  [ ! -e "$d" ] || { echo "$work/$d existe déjà : dossier de travail neuf exigé" >&2; exit 64; }
done

# Budget disque (CALCUL) : images brutes de l'émetteur + jeu filmé (+ 1 s de marge).
raw_mb=$(( states * screen_w * screen_h / 1000000 + 1 ))
cap_mb=$(( (states * hold * 30 / 120 + 30) * sensor_w * sensor_h / 1000000 ))
libre_mb=$(df -m . | awk 'NR==2 {print $4}')
echo "budget disque : images brutes ≈ $raw_mb Mo, jeu filmé ≈ $cap_mb Mo ; libre $libre_mb Mo"
if [ $(( libre_mb - raw_mb - cap_mb )) -lt 6000 ]; then
  echo "refus : moins de 6 Go resteraient libres" >&2
  exit 1
fi

py() { PYTHONIOENCODING=utf-8 python -I -X utf8 "$@"; }

# 1. Fichier pseudo-aléatoire déterministe et son SHA-256.
py - "$size" "$seed" <<'EOF'
import random, sys
n, graine = int(sys.argv[1]), int(sys.argv[2])
r = random.Random(0xF1C0 ^ graine)
with open("source.bin", "wb") as f:
    reste = n
    while reste:
        k = min(reste, 1 << 20)
        f.write(r.randbytes(k))
        reste -= k
EOF
sha=$(sha256sum source.bin | cut -d' ' -f1)
echo "fichier source.bin : $size octets, SHA-256 $sha"

# 2. Émetteur réel, chemin hors écran (carrousel continu, défaut du produit, borné à N états ;
#    --loop est le défaut et reste accepté).
tx_opts=(--profile fast --code "$code" --hold "$hold" --module "$module"
  --offscreen tx --screen "${screen_w}x${screen_h}" --store raw --states "$states"
  --max-raw-mb "$(( raw_mb + 1 ))" --loop --txlog tx_txlog.jsonl --report tx_report.json)
[ -n "$counter" ] && tx_opts+=(--initial-counter "$counter")
[ "$exp" = 1 ] && tx_opts+=(--experimental-codes)
echo "émetteur : vorqalux send source.bin ${tx_opts[*]}"
"$bin/vorqalux.exe" send source.bin "${tx_opts[@]}" > tx_sortie.txt 2>&1 \
  || { cat tx_sortie.txt; echo "ÉCHEC de l'émetteur" >&2; exit 1; }
grep -E "fichier|carrousel|états :" tx_sortie.txt || true

# 3. Caméra synthétique sur les images de l'émetteur.
synth_opts=(--capture cap --emitted tx --emitted-txlog tx_txlog.jsonl --sensor "$sensor"
  --seed "$seed" --drop "$drop" --start-s "$start_s" --phase-ms "$phase_ms" "${geo[@]}" --json)
echo "caméra : vorqalux-lab fast-synth ${synth_opts[*]}"
"$bin/vorqalux-lab.exe" fast-synth "${synth_opts[@]}" > synth.json 2> synth_progression.txt \
  || { tail -5 synth_progression.txt; echo "ÉCHEC de la caméra synthétique" >&2; exit 1; }
[ "$keep" = 1 ] || rm -f tx/states.raw

# 4. Récepteur hors ligne réel.
dec_opts=(--capture cap --out dec --expect-sha256 "$sha" --progress-every 0 --json)
[ "$exp" = 1 ] && dec_opts+=(--experimental-codes)
echo "récepteur : vorqalux-lab fast-decode ${dec_opts[*]}"
set +e
"$bin/vorqalux-lab.exe" fast-decode "${dec_opts[@]}" > decode.json 2> decode_erreurs.txt
rc_dec=$?
set -e
echo "fast-decode : code de retour $rc_dec"

# 5. Recoupement journal de l'émetteur / rapport du récepteur.
set +e
py "$depot/research/tools/ff1_croise_txlog.py" --txlog tx_txlog.jsonl --rapport dec/rapport \
  --csv recoupement.csv --json > recoupement.json
rc_rec=$?
set -e

if [ "$keep" != 1 ]; then
  rm -f cap/luma.raw
  rm -rf dec/store
fi

py - "$rc_dec" "$rc_rec" <<'EOF'
import json, sys
rc_dec, rc_rec = int(sys.argv[1]), int(sys.argv[2])
d = json.load(open("dec/rapport/summary.json", encoding="utf-8"))
r = json.load(open("recoupement.json", encoding="utf-8")) if rc_rec in (0, 1) else {}
f =lambda v, n=1: "-" if v is None else f"{v:.{n}f}"
print("--- bilan de l'essai croisé (SIMULATION : caméra synthétique non calibrée) ---")
print(f"statut fast-decode : {d['status']} ({d['reason']}) ; SHA-256 relu {d.get('sha256_out')}")
print(f"images filmées {d['frames']}, verrouillées {d['frames_locked']}, avec bandeau {d['frames_banner']} ; "
      f"états décodés {d['states_decoded']}, jamais décodés {d['states_missing']} ; pertes de blocs "
      f"{100*d['block_loss']:.3f} % (avec états jamais décodés {100*d['block_loss_with_missing_states']:.3f} %)")
print(f"débit UTILE de fichier {f(d.get('useful_kio_s'))} Kio/s en {f(d.get('seconds_useful_to_complete'),3)} s capteur "
      f"({d.get('file_size')} octets) ; cadence reçue {f(d.get('states_per_s'),3)} états/s, émise "
      f"{f(r.get('cadence_emetteur_etats_s'),3)} ; NET CALCULÉ {f(d.get('net_calc_kio_s'))} Kio/s")
print(f"recoupement : {r.get('etats_decodes_retrouves')} / {r.get('etats_decodes')} états décodés retrouvés dans le "
      f"journal (rangs {r.get('seq_premier_decode')} à {r.get('seq_dernier_decode')}), {r.get('etats_affiches_jamais_decodes_dans_l_intervalle')} "
      f"affichés jamais décodés, étiquette concordante {r.get('etiquette_concorde')}")
ok = rc_dec == 0 and rc_rec == 0
print("VERDICT :", "PASS" if ok else "FAIL", f"(fast-decode {rc_dec}, recoupement {rc_rec})")
sys.exit(0 if ok else 1)
EOF
