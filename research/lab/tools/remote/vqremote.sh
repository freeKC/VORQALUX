#!/usr/bin/env bash
# Machine de calcul du labo (mode B de PROCEDURE.md §0) : déchargement vérifié des captures brutes,
# codes souples à distance, rapatriement du brut, build et équivalence de `vqlab` distant.
# Enveloppe Git Bash de vqremote.py : fournit le client ssh de Git Bash (VQ_SSH_BIN), convertit les
# chemins /d/… en D:/… et lance Python en mode isolé, sans __pycache__.
#
#   research/lab/tools/remote/vqremote.sh build | check-build
#   research/lab/tools/remote/vqremote.sh offload <étape|séance> [--keep-raw] [--include-failed] [--verify]
#   research/lab/tools/remote/vqremote.sh verify <étape|séance>
#   research/lab/tools/remote/vqremote.sh codes <étape|séance> [--force] [--threads N]
#   research/lab/tools/remote/vqremote.sh fetch-raw <étape> [--force-disk]
#   research/lab/tools/remote/vqremote.sh equiv <étape> [--no-codes] [--rel-tol R] [--abs-tol A]
#   research/lab/tools/remote/vqremote.sh status <étape|séance>
#
# Destination : OFFLOAD_SSH, OFFLOAD_DIR, OFFLOAD_LAB, OFFLOAD_TOOLCHAIN… (environnement, sinon
# <séance>/session.env ; `lab-run.sh --set OFFLOAD_SSH=…`). Détail, codes de sortie : vqremote.py.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
PY=${PYTHON:-python}
args=()
if command -v cygpath > /dev/null 2>&1; then
  HERE=$(cygpath -m "$HERE")
  if [ -z "${VQ_SSH_BIN:-}" ] && command -v ssh > /dev/null 2>&1; then
    VQ_SSH_BIN=$(cygpath -m "$(command -v ssh)"); export VQ_SSH_BIN
  fi
  for a in "$@"; do
    if [[ "$a" == /* ]] && [ -e "$a" ]; then args+=("$(cygpath -m "$a")"); else args+=("$a"); fi
  done
else
  args=("$@")
fi
export MSYS_NO_PATHCONV=1
exec "$PY" -I -B -X utf8 "$HERE/vqremote.py" "${args[@]}"
