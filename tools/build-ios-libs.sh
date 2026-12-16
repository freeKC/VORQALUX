#!/usr/bin/env bash
# Construit la bibliothèque Rust de VORQALUX pour l'application iOS (macOS et Xcode requis).
#
#   tools/build-ios-libs.sh            # appareil (aarch64-apple-ios) et simulateur (aarch64-apple-ios-sim)
#   VQ_IOS_TARGETS=device tools/build-ios-libs.sh   # appareil seulement (archive TestFlight)
#
# Sortie : apps/ios/RustLibs/ios/libvorqalux.a et apps/ios/RustLibs/ios-sim/libvorqalux.a,
# réception (vqrx_) et émission (vqtx_) réunies dans UNE bibliothèque statique.
#
# Pourquoi une seule bibliothèque pré-liée : les crates vorqalux-capi-rx et vorqalux-capi-tx ne
# déclarent que crate-type = ["cdylib"] (nom de fichier validé, aucune rlib en double avec les
# façades) ; on demande ici une bibliothèque statique à cargo (`cargo rustc --crate-type
# staticlib`, sans toucher aux Cargo.toml). Deux bibliothèques statiques Rust dans une même
# application portent chacune une copie de la bibliothèque standard et des crates communes
# (vq-abi, vq-capi, serde_json…) : l'éditeur de liens peut y voir des symboles en double. Chaque
# bibliothèque est donc pré-liée en un seul objet (`ld -r`, comme l'option « Perform Single-Object
# Prelink » de Xcode) où seuls les symboles _vqrx_* (ou _vqtx_*) restent globaux, tout le reste
# devenant local ; les deux objets forment ensuite libvorqalux.a.
#
# Variables : RUST_TOOLCHAIN (défaut 1.100.1, celle du poste de développement),
# CARGO_TARGET_DIR (défaut target/ à la racine), IPHONEOS_DEPLOYMENT_TARGET (défaut 16.0).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/apps/ios/RustLibs"
HEADER="$ROOT/crates/capi/include/vorqalux.h"
TOOLCHAIN="${RUST_TOOLCHAIN:-1.100.1}"
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
WHICH="${VQ_IOS_TARGETS:-all}"

if [ "$(uname -s)" != "Darwin" ]; then
  echo "build-ios-libs.sh : macOS et Xcode sont nécessaires (compilateur et SDK iOS)." >&2
  exit 2
fi
command -v xcrun >/dev/null || { echo "xcrun introuvable : installer Xcode." >&2; exit 2; }
command -v rustup >/dev/null || { echo "rustup introuvable : https://rustup.rs" >&2; exit 2; }

rustup toolchain install "$TOOLCHAIN" --profile minimal >/dev/null
rustup target add --toolchain "$TOOLCHAIN" aarch64-apple-ios aarch64-apple-ios-sim >/dev/null

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Noms des fonctions déclarées par l'en-tête (contrôle final des symboles exportés).
grep -oE '(vqrx|vqtx)_[a-z_]+\(' "$HEADER" | tr -d '(' | sort -u > "$WORK/attendus.txt"
grep -E '^vqrx_' "$WORK/attendus.txt" | sed 's/^/_/' > "$WORK/rx.syms"
grep -E '^vqtx_' "$WORK/attendus.txt" | sed 's/^/_/' > "$WORK/tx.syms"
echo "fonctions de l'en-tête : $(wc -l < "$WORK/rx.syms" | tr -d ' ') vqrx_, $(wc -l < "$WORK/tx.syms" | tr -d ' ') vqtx_"

build() {
  local triple="$1" dir="$2" sdk="$3" platform="$4"
  local dest="$OUT/$dir"
  local sdkver
  sdkver="$(xcrun --sdk "$sdk" --show-sdk-version)"
  mkdir -p "$dest"
  for crate in rx tx; do
    echo "== cargo : vorqalux-capi-$crate pour $triple"
    (cd "$ROOT" && cargo "+$TOOLCHAIN" rustc --locked --release -p "vorqalux-capi-$crate" --lib \
        --target "$triple" --crate-type staticlib -- --print native-static-libs) 2> "$WORK/cargo-$crate.log" \
      || { cat "$WORK/cargo-$crate.log" >&2; exit 1; }
    grep -E 'native-static-libs' "$WORK/cargo-$crate.log" | sed 's/^/   /' || true
    local lib="$CARGO_TARGET_DIR/$triple/release/libvorqalux_$crate.a"
    [ -f "$lib" ] || { echo "bibliothèque absente : $lib" >&2; exit 1; }
    echo "== pré-liage : vorqalux_$crate.o ($sdk)"
    xcrun --sdk "$sdk" ld -r -arch arm64 \
      -platform_version "$platform" "$IPHONEOS_DEPLOYMENT_TARGET" "$sdkver" \
      -force_load "$lib" \
      -exported_symbols_list "$WORK/$crate.syms" \
      -o "$WORK/vorqalux_$crate-$dir.o"
  done
  rm -f "$dest/libvorqalux.a"
  xcrun --sdk "$sdk" libtool -static -o "$dest/libvorqalux.a" "$WORK/vorqalux_rx-$dir.o" "$WORK/vorqalux_tx-$dir.o"

  # Contrôle : exactement les fonctions de l'en-tête sont globales et définies.
  xcrun --sdk "$sdk" nm -gU "$dest/libvorqalux.a" | awk 'NF >= 3 { print $3 }' | grep -E '^_vq(rx|tx)_' \
    | sed 's/^_//' | sort -u > "$WORK/exportes-$dir.txt"
  if ! diff -u "$WORK/attendus.txt" "$WORK/exportes-$dir.txt"; then
    echo "symboles exportés différents de l'en-tête ($dir)" >&2
    exit 1
  fi
  local others
  others="$(xcrun --sdk "$sdk" nm -gU "$dest/libvorqalux.a" | awk 'NF >= 3 { print $3 }' | grep -vE '^_vq(rx|tx)_' | wc -l | tr -d ' ')"
  echo "== $dest/libvorqalux.a : $(wc -l < "$WORK/exportes-$dir.txt" | tr -d ' ') fonctions, autres symboles globaux : $others"
  ls -l "$dest/libvorqalux.a"
}

if [ "$WHICH" = "all" ] || [ "$WHICH" = "device" ]; then
  build aarch64-apple-ios ios iphoneos ios
fi
if [ "$WHICH" = "all" ] || [ "$WHICH" = "simulator" ]; then
  build aarch64-apple-ios-sim ios-sim iphonesimulator ios-simulator
fi
echo "fait : $OUT"
