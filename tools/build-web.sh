#!/usr/bin/env bash
# Construction du paquet Web `vorqalux-sender` (IND-I3-02, IND-I3-04), en une commande :
#
#   bash tools/build-web.sh [--sortie DOSSIER] [-j N]
#
# Produit un dossier de distribution AUTONOME contenant exactement quatre fichiers :
#   vorqalux-sender.js    composant <vorqalux-sender> (module ES, sert aussi de Worker)
#   vorqalux-sender.wasm  module WebAssembly d'émission (crates/web-tx, release, wasm32)
#   vorqalux-sender.html        page de démonstration statique
#   vorqalux-sender-notice.txt  licence du projet et avis des composants tiers (tools/web_notice.py)
# Noms en ASCII minuscule (exigence du dépôt SFTP du site), tous préfixés : le site fusionne sous /demo/ ce dossier et celui du récepteur Web, et
# s'arrête si deux fichiers de même nom diffèrent (index.html, NOTICE.txt).
# Contrat avec le site : ce dossier est servi tel quel sous /demo/ (web/sender/README.md).
#
# Dossier par défaut : "${CARGO_TARGET_DIR}-web-tx/demo" (hors du dépôt) ; il est vidé puis
# rempli. Construction hors ligne : le Cargo.lock du workspace est copié dans crates/web-tx (mêmes
# versions), puis supprimé (non suivi). Aucune dépendance npm, aucun outil JavaScript.
# Code de retour : 0 si le dossier est complet, 1 sinon.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
sortie="" j=4
while [ $# -gt 0 ]; do
  case "$1" in
    --sortie) sortie="${2:?--sortie : dossier attendu}"; shift 2 ;;
    -j) j="${2:?-j : nombre attendu}"; shift 2 ;;
    -h|--help) sed -n '2,17p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done

cd "$depot" || exit 1
# shellcheck disable=SC1091
source tools/env.sh > /dev/null 2>&1 || true
cible="${CARGO_TARGET_DIR:-$depot/target}"
cible="${cible%/}-web-tx"
[ -n "$sortie" ] || sortie="$cible/demo"
module="$cible/wasm32-unknown-unknown/release/vq_web_tx.wasm"

# Les messages de panique gardent le chemin des sources. Sans remplacement, le module publié
# décrirait l'arborescence du poste de construction et changerait d'un dossier de travail à l'autre.
natif() { if command -v cygpath > /dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
sep=$'\x1f'
drapeaux="--remap-path-prefix=$(natif "$depot")=."
[ -z "${CARGO_HOME:-}" ] || drapeaux="$drapeaux${sep}--remap-path-prefix=$(natif "$CARGO_HOME")=cargo"
[ -z "${RUSTUP_HOME:-}" ] || drapeaux="$drapeaux${sep}--remap-path-prefix=$(natif "$RUSTUP_HOME")=rustup"

cp Cargo.lock crates/web-tx/Cargo.lock || exit 1
rc=0
(cd crates/web-tx && CARGO_TARGET_DIR="$cible" CARGO_ENCODED_RUSTFLAGS="$drapeaux" \
  cargo build --release --target wasm32-unknown-unknown --offline -j "$j") || rc=$?
if [ "$rc" -eq 0 ]; then
  python -I -B -c 'import re,sys
d=open(sys.argv[1],"rb").read()
m=sorted(set(re.findall(rb"(?:(?<![A-Za-z])[A-Za-z]:(?:\\\\|/(?!/))|/Users/|/home/)[ -~]{0,80}",d)))
for x in m[:10]: print("build-web : chemin du poste dans le module :",x.decode("ascii","replace"),file=sys.stderr)
sys.exit(1 if m else 0)' "$module" || rc=1
fi
if [ "$rc" -eq 0 ]; then
  rm -rf "$sortie" && mkdir -p "$sortie" || rc=1
fi
if [ "$rc" -eq 0 ]; then
  cp web/sender/vorqalux-sender.js web/sender/vorqalux-sender.html "$sortie/" \
    && cp "$module" "$sortie/vorqalux-sender.wasm" \
    && PYTHONIOENCODING=utf-8 python -I -B -X utf8 tools/web_notice.py "$depot" > "$sortie/vorqalux-sender-notice.txt" \
    || rc=1
fi
rm -f crates/web-tx/Cargo.lock
if [ "$rc" -ne 0 ]; then
  echo "build-web : échec (code $rc)" >&2
  exit 1
fi
n=$(find "$sortie" -type f | wc -l)
echo "build-web : $sortie ($n fichiers)"
(cd "$sortie" && for f in vorqalux-sender.html vorqalux-sender-notice.txt vorqalux-sender.js vorqalux-sender.wasm; do
  printf '  %-28s %9s octets  sha256 %s\n' "$f" "$(wc -c < "$f" | tr -d ' ')" "$(sha256sum "$f" | cut -c1-16)…"
done)
[ "$n" -eq 4 ] || { echo "build-web : 4 fichiers attendus" >&2; exit 1; }
echo "Servir en local (exemple) : python -m http.server 8080 --bind 127.0.0.1 --directory \"$sortie\" (page : /vorqalux-sender.html)"
exit 0
