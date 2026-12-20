#!/usr/bin/env bash
# Compile libvq_ffi.so (crate vq-ffi) pour Android arm64-v8a et x86_64, API 26, en release,
# puis vérifie et livre les bibliothèques dans crates/ffi/jniLibs/<abi>/ (à copier dans
# app/src/main/jniLibs/ de l'application).
#
# Vérifications (échec = code de sortie non nul) :
#   - les 34 symboles JNI Java_com_vorqalux_receiver_core_NativeCore_* sont exportés (19 du
#     profil P0, 11 du profil rapide FF1, 3 des sources multiples expérimentales depuis l'ABI 2.1
#     et nativeClassifyDelivered depuis l'ABI 2.6) ;
#   - chaque segment PT_LOAD est aligné sur au moins 16 Kio (pages 16 Kio, Android 15+) ;
#   - aucune importation de fonction réseau (socket, connect, getaddrinfo, sendto, …) ;
#   - dépendances dynamiques limitées aux bibliothèques système d'Android (pas de libc++_shared).
#
# Usage (Git Bash, depuis n'importe où) : tools/build-android-libs.sh
# Prérequis : tools/env.sh (Rust hors PATH, NDK 29), cargo-ndk 4.1.2, cibles rustup
# aarch64-linux-android et x86_64-linux-android.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
# shellcheck source=tools/env.sh
source tools/env.sh
export CARGO_TARGET_DIR="${VQ_ANDROID_TARGET_DIR:-D:/dev/VORQALUX/.target/android}"

OUT="$ROOT/crates/ffi/jniLibs"
API=26
ABIS=(arm64-v8a x86_64)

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

# Pages de 16 Kio : imposé explicitement à l'éditeur de liens (le NDK r28+ le fait déjà par
# défaut ; le drapeau rend le résultat indépendant de la version du NDK).
PAGE_FLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="$PAGE_FLAGS"
export CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS="$PAGE_FLAGS"

echo "== cargo ndk (API $API, release) =="
cargo ndk --version
TARGET_ARGS=()
for abi in "${ABIS[@]}"; do TARGET_ARGS+=(-t "$abi"); done
cargo ndk "${TARGET_ARGS[@]}" --platform "$API" -o "$OUT" build --release -p vq-ffi

EXPECTED_JNI=34
status=0
for abi in "${ABIS[@]}"; do
  so="$OUT/$abi/libvq_ffi.so"
  [ -f "$so" ] || { echo "absent : $so" >&2; exit 1; }
  # Retire les informations de débogage (les tables de lignes restent dans le répertoire de
  # build) ; la table dynamique des symboles exportés est conservée.
  "$STRIP" --strip-unneeded "$so"
  echo
  echo "== $abi : $so ($(wc -c < "$so") octets) =="
  sha256sum "$so" | cut -d' ' -f1 | sed 's/^/sha256 /'

  jni=$("$NM" -D --defined-only "$so" | awk '{print $NF}' | grep -c '^Java_com_vorqalux_receiver_core_NativeCore_' || true)
  echo "symboles JNI exportés : $jni (attendu $EXPECTED_JNI)"
  "$NM" -D --defined-only "$so" | awk '{print "  " $NF}' | grep 'Java_' || true
  [ "$jni" -eq "$EXPECTED_JNI" ] || { echo "ÉCHEC : symboles JNI" >&2; status=1; }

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
