#!/usr/bin/env bash
# Campagne HORS ÉCRAN du lot L5 (ADR 0012) : vérification octet par octet contre le rendu de
# référence et durées de préparation à 3200×2000. Aucune fenêtre, aucun GPU.
# Usage : BIN=…/release/vorqalux-tx.exe W=…/work/ff1/L46/L5 bash campagne.sh
# Entrées : $W/in/f30m.bin (30 Mio) et $W/in/f100m.bin (100 Mio), octets pseudo-aléatoires
# (Python random.Random(5).randbytes et random.Random(7), voir README.md).
set -u
: "${BIN:?BIN non défini}" "${W:?W non défini}"
run() { # nom, puis arguments de send après le fichier
  local name=$1 file=$2; shift 2
  echo "== $name"
  "$BIN" send "$W/in/$file" --profile fast --offscreen "$W/out/$name" \
    --txlog "$W/out/$name.jsonl" --report "$W/out/$name.json" "$@" \
    > "$W/out/$name.txt" 2> "$W/out/$name.err"
  echo "   code de sortie $?"
}
mkdir -p "$W/out"
# A. Critère « 0 octet d'écart sur 100 états » (codes 1 et 3) : 2 × 640 Mo d'images brutes,
# à supprimer à la main après coup (out/verify_c1/states.raw, out/verify_c3/states.raw).
run verify_c1 f30m.bin --code 1 --states 100 --store raw --verify --initial-counter 1
run verify_c3 f30m.bin --code 3 --states 100 --store raw --verify --initial-counter 1
# B. Préparation, un tour complet de 30 Mio, non cadencé (codes 1 et 3, fil unique).
run prep_c1 f30m.bin --code 1 --initial-counter 2
run prep_c3 f30m.bin --code 3 --initial-counter 2
# C. Même chose cadencé en temps réel (prolongations faute d'état prêt, sans écran).
run paced_c1 f30m.bin --code 1 --paced --initial-counter 3
run paced_c3 f30m.bin --code 3 --paced --initial-counter 3
run paced_c3_t6 f30m.bin --code 3 --hold 6 --paced --initial-counter 3
# D. 100 Mio, plusieurs fenêtres de 64 chunks (changements de fenêtre), 800 états.
run multi_c3 f100m.bin --code 3 --states 800 --initial-counter 4
run multi_c3_paced f100m.bin --code 3 --states 800 --paced --initial-counter 4
# E. Pool borné de 4 fils (comparaison).
run prep_c3_t4 f30m.bin --code 3 --render-threads 4 --initial-counter 2
