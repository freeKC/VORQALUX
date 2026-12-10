#!/usr/bin/env bash
# Contrôles d'intégration du dépôt, en une commande (étape MIG-6 du plan de migration,
# docs/product/SDK_ARCHITECTURE.md § 17). Aucun service d'intégration continue hébergé n'existe à ce
# jour : ce script est le contrôle à lancer avant tout commit de code, et celui qu'un service
# lancerait tel quel.
#
#   tools/ci.sh [--rapide] [-j N] [--sortie DOSSIER]
#
# Étapes, toutes hors ligne (--locked --offline) :
#   1. cargo fmt --all -- --check
#   2. cargo clippy --workspace --all-targets -- -D warnings
#   3. cargo test --workspace --no-fail-fast            (sauté avec --rapide)
#   4. python tools/check_deps.py                        (rapport complet, pour information)
#   5. python tools/check_deps.py --strict --regles DEP-1,DEP-2      BLOQUANT :
#      le graphe normal de vorqalux-tx ne contient aucune crate de réception (DEP-1) et celui de
#      vorqalux-rx ni l'ordonnancement ni les runtimes d'émission (DEP-2).
#
# -j N : parallélisme de cargo et des tests (défaut 4). --sortie : dossier des journaux (défaut : un
# dossier temporaire, affiché). Le répertoire de construction est celui de l'environnement
# (CARGO_TARGET_DIR, sinon celui de tools/env.sh). Code de retour : 0 si tout passe, 1 sinon ; le
# bilan liste chaque étape avec son code. Hors de ce script : bancs et labo (hors workspace),
# application Android (gradle), relevé des empreintes (tools/empreintes_reference.py).
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
rapide=0 j=4 sortie=""
while [ $# -gt 0 ]; do
  case "$1" in
    --rapide) rapide=1; shift ;;
    -j) j="${2:?-j : nombre attendu}"; shift 2 ;;
    --sortie) sortie="${2:?--sortie : dossier attendu}"; shift 2 ;;
    -h|--help) sed -n '2,22p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
case "$j" in ''|*[!0-9]*) echo "-j : entier attendu" >&2; exit 64 ;; esac

cd "$depot" || exit 1
# shellcheck disable=SC1091
source tools/env.sh > /dev/null 2>&1 || true
[ -n "$sortie" ] || sortie="$(mktemp -d)"
mkdir -p "$sortie" || exit 1
py() { PYTHONIOENCODING=utf-8 python -I -B -X utf8 "$@"; }

echecs=0
bilan=()
etape() {  # etape <nom> <bloquant oui|non> <commande…>
  local nom=$1 bloquant=$2 rc=0; shift 2
  "$@" > "$sortie/$nom.txt" 2>&1 || rc=$?
  if [ "$rc" -ne 0 ] && [ "$bloquant" = oui ]; then echecs=$((echecs + 1)); fi
  bilan+=("$nom : code $rc$([ "$bloquant" = oui ] || echo ' (information)')")
  echo "   $nom : code $rc"
}

echo "== tools/ci.sh : journaux dans $sortie"
etape fmt oui cargo fmt --all -- --check
etape clippy oui cargo clippy --workspace --all-targets --locked --offline -j "$j" -- -D warnings
if [ "$rapide" = 1 ]; then
  bilan+=("tests : NOT RUN (--rapide)"); echo "   tests : NOT RUN (--rapide)"
else
  etape tests oui cargo test --workspace --locked --offline --no-fail-fast -j "$j" -- --test-threads="$j"
  grep "^test result" "$sortie/tests.txt" \
    | awk '{ok += $4; ko += $6; ig += $8} END {printf "      tests : %d réussis, %d en échec, %d ignorés\n", ok, ko, ig}'
fi
etape check_deps non py tools/check_deps.py
tail -1 "$sortie/check_deps.txt" | sed 's/^/      /'
etape check_deps_dep1_dep2 oui py tools/check_deps.py --strict --regles DEP-1,DEP-2

echo "== bilan"
printf '   %s\n' "${bilan[@]}"
if [ "$echecs" -eq 0 ]; then echo "tools/ci.sh : tout passe ; code 0"; exit 0; fi
echo "tools/ci.sh : $echecs étape(s) bloquante(s) en échec ; code 1"
exit 1
