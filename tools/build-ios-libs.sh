#!/usr/bin/env bash
# Construit la bibliothèque Rust de VORQALUX pour l'application iOS (macOS et Xcode requis).
#
#   tools/build-ios-libs.sh                          # appareil puis simulateur
#   VQ_IOS_TARGETS=device tools/build-ios-libs.sh    # appareil seulement (archive TestFlight)
#   VQ_IOS_PRELINK=off tools/build-ios-libs.sh       # sans pré-liage (voir plus bas)
#
# Sortie : apps/ios/RustLibs/ios/libvorqalux.a et apps/ios/RustLibs/ios-sim/libvorqalux.a,
# réception (vqrx_) et émission (vqtx_) réunies dans UNE bibliothèque statique, plus LIAISON.txt
# (mode de liaison retenu, bibliothèques natives demandées par Rust).
#
# Les crates vorqalux-capi-rx et vorqalux-capi-tx ne déclarent que crate-type = ["cdylib"] : on
# demande ici une bibliothèque statique à cargo (`cargo rustc --crate-type staticlib`, sans
# toucher aux Cargo.toml). Deux bibliothèques statiques Rust dans une même application portent
# chacune une copie de la bibliothèque standard et des crates communes (vq-abi, vq-capi,
# serde_json…) : l'éditeur de liens peut y voir des symboles en double.
#
# Mode « pré-lié » (VQ_IOS_PRELINK=auto, défaut) : chaque bibliothèque est pré-liée en un seul
# objet (`ld -r`, comme « Perform Single-Object Prelink » de Xcode) où seuls _vqrx_* (ou _vqtx_*)
# restent globaux ; les deux objets forment libvorqalux.a. Si `ld -r` échoue, le script le dit et
# passe au mode « séparé » pour TOUTES les cibles de l'appel.
# Mode « séparé » (VQ_IOS_PRELINK=off, ou repli) : les deux bibliothèques sont réunies telles
# quelles. Si l'édition de liens de l'application signale alors « duplicate symbol », le pré-liage
# est indispensable : relire l'erreur de `ld -r` affichée par ce script.
#
# Les deux flux Codemagic appellent ce script de la même façon (même mode, même ordre : appareil
# d'abord) ; ios-test construit en plus le simulateur et lie l'application pour l'appareil.
#
# Variables : RUST_TOOLCHAIN (défaut 1.100.1, celle du poste de développement),
# CARGO_TARGET_DIR (défaut target/ à la racine), IPHONEOS_DEPLOYMENT_TARGET (défaut 16.0).
#
# Sous `set -o pipefail`, tout maillon d'un tube qui peut légitimement ne rien trouver (grep) est
# écrit `{ grep … || true; }`.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/apps/ios/RustLibs"
HEADER="$ROOT/crates/capi/include/vorqalux.h"
TOOLCHAIN="${RUST_TOOLCHAIN:-1.100.1}"
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
WHICH="${VQ_IOS_TARGETS:-all}"
PRELINK="${VQ_IOS_PRELINK:-auto}"

case "$WHICH" in all | device | simulator) ;; *) echo "VQ_IOS_TARGETS : all, device ou simulator" >&2; exit 2 ;; esac
case "$PRELINK" in auto | off) ;; *) echo "VQ_IOS_PRELINK : auto ou off" >&2; exit 2 ;; esac

if [ "$(uname -s)" != "Darwin" ]; then
  echo "build-ios-libs.sh : macOS et Xcode sont nécessaires (compilateur et SDK iOS)." >&2
  exit 2
fi
command -v xcrun >/dev/null || { echo "xcrun introuvable : installer Xcode." >&2; exit 2; }
command -v rustup >/dev/null || { echo "rustup introuvable : https://rustup.rs" >&2; exit 2; }

rustup toolchain install "$TOOLCHAIN" --profile minimal >/dev/null
rustup target add --toolchain "$TOOLCHAIN" aarch64-apple-ios aarch64-apple-ios-sim >/dev/null
echo "rust : $(rustc "+$TOOLCHAIN" --version) ; xcode : $(xcodebuild -version | head -1) ; ld : $(xcrun ld -v 2>&1 | head -1)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Noms des fonctions déclarées par l'en-tête (contrôle final des symboles exportés).
{ grep -oE '(vqrx|vqtx)_[a-z_]+\(' "$HEADER" || true; } | tr -d '(' | sort -u > "$WORK/attendus.txt"
{ grep -E '^vqrx_' "$WORK/attendus.txt" || true; } | sed 's/^/_/' > "$WORK/rx.syms"
{ grep -E '^vqtx_' "$WORK/attendus.txt" || true; } | sed 's/^/_/' > "$WORK/tx.syms"
NRX="$(wc -l < "$WORK/rx.syms" | tr -d ' ')"
NTX="$(wc -l < "$WORK/tx.syms" | tr -d ' ')"
echo "fonctions de l'en-tête : $NRX vqrx_, $NTX vqtx_"
if [ "$NRX" -eq 0 ] || [ "$NTX" -eq 0 ]; then
  echo "aucune fonction lue dans $HEADER" >&2
  exit 1
fi

# Construit vorqalux-capi-$2 en bibliothèque statique pour la cible $1 ; rend son chemin.
cargo_lib() {
  local triple="$1" crate="$2"
  echo "== cargo : vorqalux-capi-$crate pour $triple" >&2
  if ! (cd "$ROOT" && cargo "+$TOOLCHAIN" rustc --locked --release -p "vorqalux-capi-$crate" --lib \
      --target "$triple" --crate-type staticlib -- --print native-static-libs) 2> "$WORK/cargo-$crate.log"; then
    cat "$WORK/cargo-$crate.log" >&2
    echo "échec de cargo pour vorqalux-capi-$crate ($triple)" >&2
    exit 1
  fi
  { grep -E 'native-static-libs' "$WORK/cargo-$crate.log" || true; } | sed 's/^/   /' >&2
  local lib="$CARGO_TARGET_DIR/$triple/release/libvorqalux_$crate.a"
  [ -f "$lib" ] || { echo "bibliothèque absente : $lib" >&2; exit 1; }
  echo "$lib"
}

# Pré-lie $1 en $4 (symboles de $2 seuls globaux) ; rend 1 si ld échoue (message dans $WORK/ld.log).
prelink() {
  local lib="$1" syms="$2" platform="$3" out="$4" sdk="$5" sdkver="$6"
  xcrun --sdk "$sdk" ld -r -arch arm64 \
    -platform_version "$platform" "$IPHONEOS_DEPLOYMENT_TARGET" "$sdkver" \
    -force_load "$lib" \
    -exported_symbols_list "$syms" \
    -o "$out" > "$WORK/ld.log" 2>&1
}

build() {
  local triple="$1" dir="$2" sdk="$3" platform="$4"
  local dest="$OUT/$dir" sdkver librx libtx mode
  sdkver="$(xcrun --sdk "$sdk" --show-sdk-version)"
  mkdir -p "$dest"
  rm -f "$dest/libvorqalux.a" "$dest/LIAISON.txt"
  librx="$(cargo_lib "$triple" rx)"
  cp "$WORK/cargo-rx.log" "$WORK/cargo-rx-$dir.log"
  libtx="$(cargo_lib "$triple" tx)"
  cp "$WORK/cargo-tx.log" "$WORK/cargo-tx-$dir.log"

  mode="séparé"
  if [ "$PRELINK" = "auto" ]; then
    echo "== pré-liage ($sdk, plateforme $platform, SDK $sdkver)"
    if prelink "$librx" "$WORK/rx.syms" "$platform" "$WORK/rx-$dir.o" "$sdk" "$sdkver" \
      && prelink "$libtx" "$WORK/tx.syms" "$platform" "$WORK/tx-$dir.o" "$sdk" "$sdkver"; then
      mode="pré-lié"
    else
      echo "!! le pré-liage (ld -r -exported_symbols_list) a échoué :" >&2
      cat "$WORK/ld.log" >&2
      echo "!! repli : bibliothèques réunies SANS pré-liage, pour toutes les cibles de cet appel." >&2
      echo "!! Si l'édition de liens de l'application signale « duplicate symbol », transmettre ce" >&2
      echo "!! message au pilote : il faut corriger le pré-liage (version de ld, options)." >&2
      PRELINK="off"
    fi
  fi
  if [ "$mode" = "pré-lié" ]; then
    xcrun --sdk "$sdk" libtool -static -o "$dest/libvorqalux.a" "$WORK/rx-$dir.o" "$WORK/tx-$dir.o"
  else
    xcrun --sdk "$sdk" libtool -static -o "$dest/libvorqalux.a" "$librx" "$libtx" 2> "$WORK/libtool.log" \
      || { cat "$WORK/libtool.log" >&2; exit 1; }
  fi

  # Contrôle : les fonctions de l'en-tête sont toutes globales et définies, et aucune autre vq*_.
  xcrun --sdk "$sdk" nm -gU "$dest/libvorqalux.a" > "$WORK/nm-$dir.txt" 2> "$WORK/nm.log" \
    || { cat "$WORK/nm.log" >&2; echo "nm a échoué sur $dest/libvorqalux.a" >&2; exit 1; }
  awk 'NF >= 3 { print $3 }' "$WORK/nm-$dir.txt" > "$WORK/globaux-$dir.txt"
  { grep -E '^_vq(rx|tx)_' "$WORK/globaux-$dir.txt" || true; } | sed 's/^_//' | sort -u > "$WORK/exportes-$dir.txt"
  if ! diff -u "$WORK/attendus.txt" "$WORK/exportes-$dir.txt"; then
    echo "symboles exportés différents de l'en-tête ($dir, mode $mode)" >&2
    exit 1
  fi
  local others
  others="$({ grep -vE '^_vq(rx|tx)_' "$WORK/globaux-$dir.txt" || true; } | wc -l | tr -d ' ')"
  {
    echo "mode : $mode"
    echo "cible : $triple ; SDK $sdk $sdkver ; iOS minimum $IPHONEOS_DEPLOYMENT_TARGET"
    echo "fonctions exportées : $(wc -l < "$WORK/exportes-$dir.txt" | tr -d ' ') ; autres symboles globaux : $others"
    { grep -hE 'native-static-libs' "$WORK/cargo-rx-$dir.log" "$WORK/cargo-tx-$dir.log" || true; } | sed 's/^.*native-static-libs: */bibliothèques natives : /'
  } > "$dest/LIAISON.txt"
  echo "== $dest/libvorqalux.a"
  sed 's/^/   /' "$dest/LIAISON.txt"
  ls -l "$dest/libvorqalux.a"
}

if [ "$WHICH" = "all" ] || [ "$WHICH" = "device" ]; then
  build aarch64-apple-ios ios iphoneos ios
fi
if [ "$WHICH" = "all" ] || [ "$WHICH" = "simulator" ]; then
  build aarch64-apple-ios-sim ios-sim iphonesimulator ios-simulator
fi
echo "fait : $OUT (pré-liage demandé : ${VQ_IOS_PRELINK:-auto} ; retenu en dernier : $PRELINK)"
