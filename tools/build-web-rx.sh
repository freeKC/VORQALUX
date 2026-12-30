#!/usr/bin/env bash
# Construction du paquet Web `vorqalux-receiver` (IND-I3-03), en une commande :
#
#   bash tools/build-web-rx.sh [--sortie DOSSIER] [-j N] [--controles [--tx TX.wasm] [--corpus DOSSIER]]
#
# Produit un dossier de distribution AUTONOME contenant exactement quatre fichiers :
#   vorqalux-receiver.js           composant <vorqalux-receiver> (module ES, sert aussi de Worker)
#   vorqalux-receiver.wasm         module WebAssembly de réception (crates/web-rx, release, wasm32)
#   vorqalux-receiver.html         page de démonstration statique
#   vorqalux-receiver-notice.txt   licence du projet et avis des composants tiers (tools/web_rx_notice.mjs)
# Noms tous préfixés, comme le paquet de l'émetteur (tools/build-web.sh) : le site fusionne les
# deux dossiers sous /demo/ sans conflit de noms. Contrat avec le site : web/receiver/README.md.
#
# Répertoire de construction : $WEB_RX_TARGET, sinon "${CARGO_TARGET_DIR}-web-rx" (hors du
# dépôt) ; dossier par défaut : "<répertoire de construction>/demo", vidé puis rempli.
# Construction hors ligne : le Cargo.lock du workspace est copié dans crates/web-rx (mêmes
# versions), puis supprimé (non suivi). Aucune dépendance npm, aucun outil JavaScript.
#
# --controles : en plus, contrôles du paquet (web/receiver/README.md § 6) : fmt, clippy (natif
# et wasm32) et tests natifs de crates/web-rx ; node tools/web_rx.mjs controle (module de
# l'émetteur Web : --tx, sinon celui de tools/build-web.sh s'il existe, construit au besoin
# depuis crates/web-tx) ; node tools/web_rx.mjs corpus (corpus commun du croisement des liaisons,
# N3 : images de --corpus, sinon écrites ici par l'exemple corpus_n3 de vorqalux-capi-rx) ; vidéo de
# fausse caméra (tools/web_rx.mjs y4m, dans le répertoire de construction) puis
# node tools/web_rx_page.mjs (navigateur sans tête, fausse caméra) ; node tools/web_rx_webcam.mjs (réglages
# d'une webcam rendus dans tous les cas, image en attente).
# Code de retour : 0 si le dossier est complet (et les contrôles passent), 1 sinon.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
sortie="" j=4 controles=0 tx="" corpus=""
while [ $# -gt 0 ]; do
  case "$1" in
    --sortie) sortie="${2:?--sortie : dossier attendu}"; shift 2 ;;
    -j) j="${2:?-j : nombre attendu}"; shift 2 ;;
    --controles) controles=1; shift ;;
    --tx) tx="${2:?--tx : module attendu}"; shift 2 ;;
    --corpus) corpus="${2:?--corpus : dossier attendu}"; shift 2 ;;
    -h|--help) sed -n '2,26p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done

cd "$depot" || exit 1
# shellcheck disable=SC1091
source tools/env.sh > /dev/null 2>&1 || true
# SHA-256 d'un fichier : sha256sum (Git Bash, Linux), sinon shasum -a 256 (macOS).
somme() { if command -v sha256sum > /dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi; }
cible="${WEB_RX_TARGET:-}"
if [ -z "$cible" ]; then
  cible="${CARGO_TARGET_DIR:-$depot/target}"
  cible="${cible%/}-web-rx"
fi
[ -n "$sortie" ] || sortie="$cible/demo"
module="$cible/wasm32-unknown-unknown/release/vq_web_rx.wasm"
crate=crates/web-rx

# Commande cargo dans crates/web-rx avec le Cargo.lock du workspace (copié puis supprimé).
cargo_rx() {
  cp Cargo.lock "$crate/Cargo.lock" || return 1
  local rc=0
  (cd "$crate" && CARGO_TARGET_DIR="$cible" "$@") || rc=$?
  rm -f "$crate/Cargo.lock"
  return "$rc"
}

# Chemins du poste retirés du module publié (messages de panique : chemins des sources) : racine
# du dépôt, CARGO_HOME (registre) et RUSTUP_HOME (bibliothèque standard) réécrits en noms neutres.
# Drapeaux passés par CARGO_ENCODED_RUSTFLAGS (séparateur 0x1f), sans souci d'espaces.
chemins() {  # chemins <dossier> : formes Windows (\ et /) et Unix d'un même dossier
  local d="$1" w
  [ -n "$d" ] || return 0
  w="$(cygpath -w "$d" 2> /dev/null || echo "$d")"
  printf '%s\n' "$w" "${w//\\//}" "$(cygpath -u "$d" 2> /dev/null || echo "$d")"
}
drapeaux=""
ajoute() { drapeaux="${drapeaux:+$drapeaux$'\x1f'}--remap-path-prefix=$1=$2"; }
while IFS= read -r p; do [ -n "$p" ] && ajoute "$p" vorqalux; done < <(chemins "$depot")
while IFS= read -r p; do [ -n "$p" ] && ajoute "$p" cargo; done < <(chemins "${CARGO_HOME:-$HOME/.cargo}")
while IFS= read -r p; do [ -n "$p" ] && ajoute "$p" rustup; done < <(chemins "${RUSTUP_HOME:-$HOME/.rustup}")

# Instructions vectorielles de WebAssembly (SIMD 128 bits) : décodage LDPC plusieurs fois plus rapide, mêmes
# résultats au bit près (corpus commun, étape de contrôle). Le module exige aussi les types référence (cible
# wasm32 de Rust). Au total, avec le Worker de module : Chrome ou Edge 96, Firefox 114, Safari 16.4 ; avant,
# le composant dit que le navigateur ne convient pas.
drapeaux="${drapeaux:+$drapeaux$'\x1f'}-Ctarget-feature=+simd128"

rc=0
CARGO_ENCODED_RUSTFLAGS="$drapeaux" cargo_rx cargo build --release --target wasm32-unknown-unknown --offline -j "$j" || rc=$?
# Contrôle : aucun chemin absolu du poste dans le module.
if [ "$rc" -eq 0 ]; then
  node -e '
    const b = require("fs").readFileSync(process.argv[1]).toString("latin1");
    const motifs = ["D:\\", "C:\\", "D:/", "C:/", "/Users/", "/home/", ".toolchain"];
    const t = motifs.filter((m) => b.includes(m));
    if (t.length) { console.error(`build-web-rx : chemins du poste dans le module : ${t.join(", ")}`); process.exit(1); }
    console.log(`build-web-rx : aucun chemin du poste dans le module (${motifs.length} motifs cherchés)`);
  ' "$module" || rc=1
fi
if [ "$rc" -eq 0 ]; then
  rm -rf "$sortie" && mkdir -p "$sortie" || rc=1
fi
if [ "$rc" -eq 0 ]; then
  cp web/receiver/vorqalux-receiver.js web/receiver/vorqalux-receiver.html "$sortie/" \
    && cp "$module" "$sortie/vorqalux-receiver.wasm" || rc=1
fi
if [ "$rc" -eq 0 ]; then
  cp Cargo.lock "$crate/Cargo.lock" && node tools/web_rx_notice.mjs "$depot" > "$sortie/vorqalux-receiver-notice.txt" || rc=1
  rm -f "$crate/Cargo.lock"
fi
if [ "$rc" -ne 0 ]; then
  echo "build-web-rx : échec (code $rc)" >&2
  exit 1
fi
n=$(find "$sortie" -type f | wc -l)
echo "build-web-rx : $sortie ($n fichiers)"
(cd "$sortie" && for f in vorqalux-receiver.html vorqalux-receiver-notice.txt vorqalux-receiver.js vorqalux-receiver.wasm; do
  printf '  %-30s %9s octets  sha256 %s\n' "$f" "$(wc -c < "$f" | tr -d ' ')" "$(somme "$f" | cut -c1-16)…"
done)
[ "$n" -eq 4 ] || { echo "build-web-rx : 4 fichiers attendus" >&2; exit 1; }
echo "Servir en local (exemple) : python -m http.server 8080 --bind 127.0.0.1 --directory \"$sortie\" (page : /vorqalux-receiver.html)"
[ "$controles" -eq 1 ] || exit 0

# ------------------------------------------------------------------------------- contrôles
echec=0
etape() {
  local nom="$1"; shift
  echo "== $nom"
  if "$@"; then echo "   $nom : OK"; else echo "   $nom : ÉCHEC"; echec=1; fi
}
etape "crates/web-rx : fmt, clippy, tests natifs" cargo_rx sh -c "cargo fmt -- --check \
  && cargo clippy --all-targets --offline -j $j -- -D warnings \
  && cargo clippy --target wasm32-unknown-unknown --offline -j $j -- -D warnings \
  && cargo test --release --offline -j $j -- --test-threads=$j"

if [ -z "$tx" ]; then
  tx="${CARGO_TARGET_DIR:-$depot/target}"
  tx="${tx%/}-web-tx/wasm32-unknown-unknown/release/vq_web_tx.wasm"
  if [ ! -f "$tx" ] && [ -f crates/web-tx/Cargo.toml ]; then
    cp Cargo.lock crates/web-tx/Cargo.lock
    (cd crates/web-tx && CARGO_TARGET_DIR="$(dirname "$(dirname "$(dirname "$tx")")")" \
      cargo build --release --target wasm32-unknown-unknown --offline -j "$j")
    rm -f crates/web-tx/Cargo.lock
  fi
fi
if [ ! -f "$tx" ]; then
  echo "module de l'émetteur Web absent ($tx) : contrôles d'aller-retour NOT RUN" >&2
  exit 1
fi
echo "émetteur Web : $tx"
etape "node tools/web_rx.mjs controle" node tools/web_rx.mjs controle "$module" "$tx"
# Corpus commun (N3) : mêmes images et même référence que Rust, C et le SDK Kotlin.
if [ -z "$corpus" ]; then
  corpus="$cible/corpus-n3"
  etape "images du corpus commun" cargo run -p vorqalux-capi-rx --example corpus_n3 --locked --offline -j "$j" -- "$corpus"
fi
etape "node tools/web_rx.mjs corpus" node tools/web_rx.mjs corpus "$module" "$corpus"
y4m="$cible/fausse-camera.y4m"
# Un chunk plein : un fichier plus court finirait avant l'arrêt essayé en cours de réception (bourrage
# connu du récepteur, ADR 0022).
etape "vidéo de fausse caméra (1920 × 1080, nom hostile)" sh -c "node tools/web_rx.mjs y4m \"$tx\" \"$y4m\" --taille 262144 --nom-hostile > \"$cible/fausse-camera.json\""
etape "node tools/web_rx_page.mjs (navigateur sans tête, fausse caméra)" \
  node tools/web_rx_page.mjs "$sortie" "$y4m" "$cible/fausse-camera.json"
rm -f "$y4m"
etape "node tools/web_rx_webcam.mjs (réglages d'une webcam, image en attente, caméra factice)" \
  node tools/web_rx_webcam.mjs "$sortie"
# Petits contenus, texte et lien reçus (ADR 0022, ADR 0019) : une vidéo courte chacun (environ 75 Mo).
for genre in petit texte lien; do
  etape "vidéo de fausse caméra ($genre)" sh -c "node tools/web_rx.mjs y4m \"$tx\" \"$y4m\" --contenu $genre > \"$cible/fausse-camera.json\""
  etape "node tools/web_rx_page.mjs ($genre reçu, navigateur sans tête)" \
    node tools/web_rx_page.mjs "$sortie" "$y4m" "$cible/fausse-camera.json"
  rm -f "$y4m"
done
[ "$echec" -eq 0 ] && echo "build-web-rx --controles : tout passe ; code 0" || echo "build-web-rx --controles : ÉCHEC ; code 1"
exit "$echec"
