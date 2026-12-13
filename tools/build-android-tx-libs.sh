#!/usr/bin/env bash
# Compile libvq_ffi_tx.so (crate vq-ffi-tx, liaison JNI d'ÉMISSION expérimentale) pour Android
# arm64-v8a et x86_64, API 26, en release, puis vérifie et livre les bibliothèques dans
# crates/ffi-tx/jniLibs/<abi>/ (non suivi par git ; la tâche Gradle syncVqTxNativeLibs les copie
# dans l'APK). Bibliothèque DISTINCTE de libvq_ffi.so (réception, tools/build-android-libs.sh) :
# règles DEP-1 et DEP-2 de docs/product/SDK_ARCHITECTURE.md § 5.
#
# Vérifications (mêmes contrôles que tools/build-android-libs.sh ; échec = code non nul) :
#   - les 14 symboles JNI Java_com_vorqalux_receiver_tx_TxNative_* sont exportés, et aucun
#     symbole JNI de la réception (Java_com_vorqalux_receiver_core_*) : aucun symbole commun ;
#   - chaque segment PT_LOAD est aligné sur au moins 16 Kio (pages 16 Kio, Android 15+) ;
#   - aucune importation de fonction réseau (socket, connect, getaddrinfo, sendto, …) ;
#   - dépendances dynamiques limitées aux bibliothèques système d'Android (pas de libc++_shared).
#
# Usage (Git Bash, depuis n'importe où) : tools/build-android-tx-libs.sh
# Prérequis : ceux de tools/build-android-libs.sh (tools/env.sh, NDK 29, cargo-ndk 4.1.2, cibles
# rustup aarch64-linux-android et x86_64-linux-android).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
# shellcheck source=tools/env.sh
source tools/env.sh
export CARGO_TARGET_DIR="${VQ_ANDROID_TARGET_DIR:-D:/dev/VORQALUX/.target/android}"

OUT="$ROOT/crates/ffi-tx/jniLibs"
API=26
ABIS=(arm64-v8a x86_64)
LIB=libvq_ffi_tx.so
PREFIX=Java_com_vorqalux_receiver_tx_TxNative_

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) HOST=windows-x86_64; EXE=.exe ;;
  Darwin*) HOST=darwin-x86_64; EXE= ;;
  *) HOST=linux-x86_64; EXE= ;;
esac
NDK_BIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST/bin"
READELF="$NDK_BIN/llvm-readelf$EXE"
NM="$NDK_BIN/llvm-nm$EXE"
STRIP="$NDK_BIN/llvm-strip$EXE"
for t in "$READELF" "$NM" "$STRIP"; do
  [ -x "$t" ] || { echo "outil NDK introuvable : $t" >&2; exit 1; }
done

# Pages de 16 Kio, comme tools/build-android-libs.sh.
PAGE_FLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="$PAGE_FLAGS"
export CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS="$PAGE_FLAGS"

echo "== cargo ndk (API $API, release) =="
cargo ndk --version
TARGET_ARGS=()
for abi in "${ABIS[@]}"; do TARGET_ARGS+=(-t "$abi"); done
cargo ndk "${TARGET_ARGS[@]}" --platform "$API" -o "$OUT" build --release --locked --offline -p vq-ffi-tx

EXPECTED_JNI=14
status=0
for abi in "${ABIS[@]}"; do
  so="$OUT/$abi/$LIB"
  [ -f "$so" ] || { echo "absent : $so" >&2; exit 1; }
  "$STRIP" --strip-unneeded "$so"
  echo
  echo "== $abi : $so ($(wc -c < "$so") octets) =="
  sha256sum "$so" | cut -d' ' -f1 | sed 's/^/sha256 /'

  jni=$("$NM" -D --defined-only "$so" | awk '{print $NF}' | grep -c "^$PREFIX" || true)
  echo "symboles JNI exportés : $jni (attendu $EXPECTED_JNI)"
  "$NM" -D --defined-only "$so" | awk '{print "  " $NF}' | grep 'Java_' || true
  [ "$jni" -eq "$EXPECTED_JNI" ] || { echo "ÉCHEC : symboles JNI" >&2; status=1; }
  other=$("$NM" -D --defined-only "$so" | awk '{print $NF}' | grep '^Java_' | grep -v "^$PREFIX" || true)
  if [ -n "$other" ]; then echo "ÉCHEC : symboles JNI étrangers : $other" >&2; status=1; else echo "symboles JNI de la réception : aucun"; fi

  echo "segments LOAD (alignement) :"
  "$READELF" -lW "$so" | awk '$1=="LOAD"{print "  " $0}'
  bad=$("$READELF" -lW "$so" | awk '$1=="LOAD"{a=strtonum($NF); if (a < 16384) print a}')
  if [ -n "$bad" ]; then echo "ÉCHEC : segment LOAD aligné sous 16 Kio" >&2; status=1; else echo "  alignement ≥ 16 Kio : OK"; fi

  net=$("$NM" -D --undefined-only "$so" | awk '{print $NF}' | grep -E '^(socket|connect|bind|listen|accept4?|getaddrinfo|gethostbyname|sendto|recvfrom|sendmsg|recvmsg)(@.*)?$' || true)
  if [ -n "$net" ]; then echo "ÉCHEC : importations réseau : $net" >&2; status=1; else echo "importations réseau : aucune"; fi

  echo "dépendances dynamiques :"
  "$READELF" -dW "$so" | awk '/NEEDED/{print "  " $NF}'
  if "$READELF" -dW "$so" | grep -q 'c++_shared'; then echo "ÉCHEC : libc++_shared requise" >&2; status=1; fi
done
exit $status
