#!/usr/bin/env bash
# Contrôles d'intégration du dépôt, en une commande (étape MIG-6 du plan de migration,
# docs/product/SDK_ARCHITECTURE.md § 17). Aucun service d'intégration continue hébergé n'existe à ce
# jour : ce script est le contrôle à lancer avant tout commit de code, et celui qu'un service
# lancerait tel quel.
#
#   tools/ci.sh [--rapide | --wasm-seul] [-j N] [--sortie DOSSIER]
#
# Étapes, toutes hors ligne (--locked --offline ; --offline seul pour la démonstration) :
#   1. cargo fmt --all -- --check
#   2. cargo clippy --workspace --all-targets -- -D warnings
#   3. cargo test --workspace --no-fail-fast            (sauté avec --rapide)
#   4. python tools/check_deps.py                        (rapport complet, pour information)
#   5. python tools/check_deps.py --strict --regles DEP-1,DEP-2,DEP-3      BLOQUANT :
#      le graphe normal de vorqalux-tx ne contient aucune crate de réception (DEP-1), celui de
#      vorqalux-rx ni l'ordonnancement ni les runtimes d'émission (DEP-2), et les couches 0 à 2
#      n'emploient ni fil, ni horloge, ni fichier, ni rayon hors de leurs features (DEP-3, depuis
#      MIG-9c).
#   6. WebAssembly (MIG-9a), BLOQUANT : cargo build --target wasm32-unknown-unknown
#      --no-default-features de vq-wire, vq-content, vq-fountain, vq-frame, vq-softfec, vq-p0,
#      vq-ff1, vq-sched (depuis MIG-9b), vq-phy et vq-fast (depuis MIG-9d), vq-rx (depuis MIG-9c),
#      vq-abi (depuis MIG-10a), vorqalux-tx (émetteur Web, IND-I3-02) ;
#      démonstration crates/wasm-smoke (hors workspace) : fmt, clippy et test natif, module
#      .wasm, puis node tools/wasm_smoke.mjs (Node requis : son absence est un échec) ;
#      émetteur Web crates/web-tx (hors workspace, IND-I3-02) : fmt, clippy (natif et wasm32) et
#      tests natifs (trames de l'émission native du téléphone, attendu.txt), module .wasm, puis
#      node tools/web_tx.mjs controle (trames du module identiques à l'émission native) et
#      aller-retour (trames du module relues par `vorqalux-lab fast-decode`, construit ici :
#      fichier reconstruit, changement de taille poursuivi).
#
# --wasm-seul : étape 6 seule (démonstration WebAssembly en une commande). -j N : parallélisme de
# cargo et des tests (défaut 4). --sortie : dossier des journaux (défaut : un
# dossier temporaire, affiché). Le répertoire de construction est celui de l'environnement
# (CARGO_TARGET_DIR, sinon celui de tools/env.sh). Code de retour : 0 si tout passe, 1 sinon ; le
# bilan liste chaque étape avec son code. Hors de ce script : bancs et labo (hors workspace),
# application Android (gradle), relevé des empreintes (tools/empreintes_reference.py).
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
rapide=0 wasm_seul=0 j=4 sortie=""
while [ $# -gt 0 ]; do
  case "$1" in
    --rapide) rapide=1; shift ;;
    --wasm-seul) wasm_seul=1; shift ;;
    -j) j="${2:?-j : nombre attendu}"; shift 2 ;;
    --sortie) sortie="${2:?--sortie : dossier attendu}"; shift 2 ;;
    -h|--help) sed -n '2,30p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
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

# Démonstration WebAssembly (MIG-9a) : crate hors workspace, Cargo.lock copié du workspace (mêmes
# versions, résolution hors ligne) puis supprimé ; répertoire de construction à part.
smoke=crates/wasm-smoke
cible_smoke="${CARGO_TARGET_DIR:-$depot/target}"
cible_smoke="${cible_smoke%/}-wasm-smoke"
module_smoke="$cible_smoke/wasm32-unknown-unknown/release/vq_wasm_smoke.wasm"
smoke_natif() {
  cp Cargo.lock "$smoke/Cargo.lock" || return 1
  local rc=0
  (cd "$smoke" && export CARGO_TARGET_DIR="$cible_smoke" \
    && cargo fmt -- --check \
    && cargo clippy --all-targets --offline -j "$j" -- -D warnings \
    && cargo test --offline -j "$j" -- --test-threads="$j") || rc=$?
  rm -f "$smoke/Cargo.lock"
  return "$rc"
}
smoke_module() {
  cp Cargo.lock "$smoke/Cargo.lock" || return 1
  local rc=0
  (cd "$smoke" && CARGO_TARGET_DIR="$cible_smoke" \
    cargo build --release --target wasm32-unknown-unknown --offline -j "$j") || rc=$?
  rm -f "$smoke/Cargo.lock"
  [ "$rc" -eq 0 ] && ls -l "$module_smoke"
  return "$rc"
}
smoke_node() {
  if ! command -v node > /dev/null 2>&1; then
    echo "Node absent (commande node introuvable) : démonstration WebAssembly NON EXÉCUTÉE"
    return 1
  fi
  node tools/wasm_smoke.mjs "$module_smoke" "$smoke/attendu.txt"
}
# Émetteur Web (IND-I3-02) : même schéma que la démonstration (crate hors workspace, Cargo.lock
# copié puis supprimé, répertoire de construction à part).
web=crates/web-tx
cible_web="${CARGO_TARGET_DIR:-$depot/target}"
cible_web="${cible_web%/}-web-tx"
module_web="$cible_web/wasm32-unknown-unknown/release/vq_web_tx.wasm"
web_natif() {
  cp Cargo.lock "$web/Cargo.lock" || return 1
  local rc=0
  (cd "$web" && export CARGO_TARGET_DIR="$cible_web" \
    && cargo fmt -- --check \
    && cargo clippy --all-targets --offline -j "$j" -- -D warnings \
    && cargo clippy --target wasm32-unknown-unknown --offline -j "$j" -- -D warnings \
    && cargo test --offline -j "$j" -- --test-threads="$j") || rc=$?
  rm -f "$web/Cargo.lock"
  return "$rc"
}
web_module() {
  cp Cargo.lock "$web/Cargo.lock" || return 1
  local rc=0
  (cd "$web" && CARGO_TARGET_DIR="$cible_web" \
    cargo build --release --target wasm32-unknown-unknown --offline -j "$j") || rc=$?
  rm -f "$web/Cargo.lock"
  [ "$rc" -eq 0 ] && ls -l "$module_web"
  return "$rc"
}
web_node() {
  command -v node > /dev/null 2>&1 || { echo "Node absent : émetteur Web NON EXÉCUTÉ"; return 1; }
  node tools/web_tx.mjs controle "$module_web" "$web/attendu.txt"
}
web_aller_retour() {
  command -v node > /dev/null 2>&1 || { echo "Node absent : aller-retour Web NON EXÉCUTÉ"; return 1; }
  cargo build -p vorqalux-lab --locked --offline -j "$j" || return 1
  local cli="${CARGO_TARGET_DIR:-$depot/target}"
  cli="${cli%/}/debug/vorqalux-lab"
  [ -x "$cli" ] || cli="$cli.exe"
  node tools/web_tx.mjs aller-retour "$module_web" "$cli" "$sortie/web_aller_retour"
}
etapes_wasm() {
  local c
  for c in vq-wire vq-content vq-fountain vq-frame vq-softfec vq-p0 vq-ff1 vq-sched vq-phy vq-fast vq-rx vq-abi vorqalux-tx; do
    etape "wasm_$c" oui cargo build -p "$c" --target wasm32-unknown-unknown --no-default-features \
      --locked --offline -j "$j"
  done
  etape wasm_smoke_natif oui smoke_natif
  etape wasm_smoke_module oui smoke_module
  etape wasm_smoke_node oui smoke_node
  tail -1 "$sortie/wasm_smoke_node.txt" | sed 's/^/      /'
  etape web_natif oui web_natif
  etape web_module oui web_module
  etape web_node oui web_node
  tail -1 "$sortie/web_node.txt" | sed 's/^/      /'
  etape web_aller_retour oui web_aller_retour
  tail -1 "$sortie/web_aller_retour.txt" | sed 's/^/      /'
}

echo "== tools/ci.sh : journaux dans $sortie"
if [ "$wasm_seul" = 0 ]; then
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
  etape check_deps_strict oui py tools/check_deps.py --strict --regles DEP-1,DEP-2,DEP-3
fi
etapes_wasm

echo "== bilan"
printf '   %s\n' "${bilan[@]}"
if [ "$echecs" -eq 0 ]; then echo "tools/ci.sh : tout passe ; code 0"; exit 0; fi
echo "tools/ci.sh : $echecs étape(s) bloquante(s) en échec ; code 1"
exit 1
