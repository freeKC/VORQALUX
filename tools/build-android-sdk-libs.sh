#!/usr/bin/env bash
# Compile les deux bibliothèques natives du SDK Kotlin (com.vorqalux.sdk, apps/android/sdk) pour
# Android arm64-v8a et x86_64, API 26, en release : libvorqalux_rx.so (crate vorqalux-capi-rx) et
# libvorqalux_tx.so (crate vorqalux-capi-tx), les mêmes que l'interface C (vorqalux.h). Puis les
# contrôle et les livre dans crates/capi/jniLibs/<abi>/ (non suivi par git), avec un relevé
# d'empreintes que relit le module Gradle :sdk avant d'en faire un AAR, et les notices de la
# bibliothèque standard de Rust de la chaîne employée (COPYRIGHT-library.html), jointes à l'AAR.
#
# Contrôles (échec = code de sortie non nul, et aucun relevé écrit, donc aucun AAR possible) :
#   - symboles JNI exportés (Java_*) : exactement les « external fun » de RxNative.kt (réception,
#     aussi comparées à la liste figée crates/capi/rx/jni_rxnative.txt) et de TxNative.kt
#     (émission) ; les autres symboles exportés : exactement les fonctions vqrx_ ou vqtx_ que
#     déclare crates/capi/include/vorqalux.h ;
#   - chaque segment PT_LOAD est aligné sur au moins 16 Kio (pages de 16 Kio, Android 15+) ;
#   - RELRO complet (IND-I1-12) : segment GNU_RELRO présent, liaison immédiate (BIND_NOW), et
#     fin de GNU_RELRO multiple de 16 Kio, ou sans donnée inscriptible après elle dans son segment
#     LOAD (critère de https://developer.android.com/guide/practices/page-sizes) ;
#   - aucun chemin du poste (dépôt, CARGO_HOME, RUSTUP_HOME) dans la bibliothèque ;
#   - aucune importation de fonction réseau (socket, connect, getaddrinfo, sendto, …) ;
#   - dépendances dynamiques limitées à libc, libm, libdl et liblog (système Android ; pas de
#     libc++_shared).
# Rien n'est exécuté sur un appareil : ces contrôles lisent les fichiers.
#
# Usage (Git Bash, depuis n'importe où) :
#   tools/build-android-sdk-libs.sh                       construit, contrôle, livre
#   tools/build-android-sdk-libs.sh --controle <dossier>  contrôle seulement <dossier>/<abi>/*.so
# Prérequis : ceux de tools/build-android-libs.sh (tools/env.sh, NDK 29, cargo-ndk 4.1.2, cibles
# rustup aarch64-linux-android et x86_64-linux-android).
# Dossier de construction : VQ_ANDROID_SDK_TARGET_DIR. Parallélisme : CARGO_BUILD_JOBS.
set -euo pipefail
export LC_ALL=C

seulement=""
case "${1:-}" in
  "") ;;
  --controle)
    [ -n "${2:-}" ] || { echo "usage : $0 [--controle <dossier>]" >&2; exit 2; }
    seulement="$(cd "$2" && pwd)" ;;
  *) echo "usage : $0 [--controle <dossier>]" >&2; exit 2 ;;
esac

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
# shellcheck source=tools/env.sh
source tools/env.sh

OUT="$ROOT/crates/capi/jniLibs"
RELEVE="$OUT/empreintes.txt"
API=26
ABIS=(arm64-v8a x86_64)
SENS=(rx tx)
PAGE=16384
KT=apps/android/sdk/src/main/java/com/vorqalux/sdk/internal
ENTETE=crates/capi/include/vorqalux.h
LISTE_RX=crates/capi/rx/jni_rxnative.txt

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) HOST=windows-x86_64; EXE=.exe; RACINE="$(cygpath -m "$ROOT")"
    cible_defaut=D:/dev/VORQALUX/.target/sdk-android ;;
  Darwin*) HOST=darwin-x86_64; EXE=; RACINE="$ROOT"; cible_defaut="$ROOT/target/sdk-android" ;;
  *) HOST=linux-x86_64; EXE=; RACINE="$ROOT"; cible_defaut="$ROOT/target/sdk-android" ;;
esac
export CARGO_TARGET_DIR="${VQ_ANDROID_SDK_TARGET_DIR:-$cible_defaut}"
NDK_BIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST/bin"
READELF="$NDK_BIN/llvm-readelf$EXE"
NM="$NDK_BIN/llvm-nm$EXE"
STRIP="$NDK_BIN/llvm-strip$EXE"
# Chemins du poste, que les messages de panique garderaient : remplacés à la construction, puis cherchés.
natif() { if [ "$HOST" = windows-x86_64 ]; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
POSTE=("$(natif "$ROOT")" "$(natif "${CARGO_HOME:-$HOME/.cargo}")" "$(natif "${RUSTUP_HOME:-$HOME/.rustup}")")
for t in "$READELF" "$NM" "$STRIP"; do
  [ -x "$t" ] || { echo "outil NDK introuvable : $t" >&2; exit 1; }
done

# ------------------------------------------------------------------ contrôles d'une bibliothèque

status=0
echec() { echo "ÉCHEC : $*" >&2; status=1; }

# Symboles JNI attendus pour un sens (rx, tx), triés.
jni_attendus() {
  local classe=RxNative
  [ "$1" = tx ] && classe=TxNative
  tr -d '\r' < "$KT/$classe.kt" | sed -nE \
    "s/.*external[[:space:]]+fun[[:space:]]+([A-Za-z0-9_]+).*/Java_com_vorqalux_sdk_internal_${classe}_\1/p" | sort -u
}

# Fonctions C attendues pour un sens : appels « vqrx_nom( » de l'en-tête, commentaires écartés.
c_attendus() {
  tr -d '\r' < "$ENTETE" | sed -e 's|/\*.*\*/||' -e '/\/\*/,/\*\//d' \
    | grep -oE "\bvq$1_[a-z0-9_]+[[:space:]]*\(" | tr -d ' \t(' | sort -u
}

# compare <libellé> <attendus> <vus>
compare() {
  local n manquants entrop
  n=$(printf '%s' "$2" | grep -c . || true)
  manquants=$(comm -23 <(printf '%s\n' "$2") <(printf '%s\n' "$3") | tr '\n' ' ')
  entrop=$(comm -13 <(printf '%s\n' "$2") <(printf '%s\n' "$3") | tr '\n' ' ')
  if [ "$n" -eq 0 ]; then echec "$1 : aucun symbole attendu lu dans les sources"
  elif [ "$2" = "$3" ]; then echo "$1 : $n, identiques aux attendus"
  else echec "$1 : manquants [ $manquants], en trop [ $entrop]"; fi
}

controle_so() { # <sens> <fichier>
  local sens="$1" so="$2" exportes entetes dyn
  exportes=$("$NM" -D --defined-only "$so" | tr -d '\r' | awk 'NF{print $NF}' | sort -u)
  compare "symboles JNI" "$(jni_attendus "$sens")" "$(grep '^Java_' <<< "$exportes" || true)"
  compare "fonctions C" "$(c_attendus "$sens")" "$(grep -v '^Java_' <<< "$exportes" || true)"

  # En-têtes de programme : type, décalage, adresse, adresse physique, taille fichier, taille
  # mémoire, droits (un à trois champs), alignement (dernier champ).
  entetes=$("$READELF" -lW "$so" | tr -d '\r' | awk '$1=="LOAD"||$1=="GNU_RELRO"{print $1, $3, $6, $NF}')
  echo "segments (type, adresse, taille en mémoire, alignement) :"
  sed 's/^/  /' <<< "$entetes"
  local type adr mem ali loads=0 bas=0 relro="" fin_relro=0
  while read -r type adr mem ali; do
    case "$type" in
      LOAD) loads=$((loads + 1)); if [ $((ali)) -lt "$PAGE" ]; then bas=$((bas + 1)); fi ;;
      GNU_RELRO) relro="$adr"; fin_relro=$((adr + mem)) ;;
    esac
  done <<< "$entetes"
  if [ "$loads" -eq 0 ]; then echec "aucun segment LOAD"
  elif [ "$bas" -gt 0 ]; then echec "$bas segment(s) LOAD aligné(s) sous 16 Kio"
  else echo "alignement des $loads segments LOAD ≥ 16 Kio : OK"; fi

  dyn=$("$READELF" -dW "$so" | tr -d '\r')
  if [ -z "$relro" ]; then
    echec "RELRO : aucun segment GNU_RELRO"
  else
    local seul=non
    while read -r type adr mem ali; do
      if [ "$type" = LOAD ] && [ $((adr)) -le $((relro)) ] && [ $((adr + mem)) -eq "$fin_relro" ]; then seul=oui; fi
    done <<< "$entetes"
    if [ $((fin_relro % PAGE)) -eq 0 ] || [ "$seul" = oui ]; then
      printf 'RELRO : fin à 0x%x, reste modulo 16 Kio %d, dernier de son segment LOAD : %s : OK\n' \
        "$fin_relro" $((fin_relro % PAGE)) "$seul"
    else
      echec "$(printf 'RELRO : fin à 0x%x, non multiple de 16 Kio et suivie de données inscriptibles' "$fin_relro")"
    fi
  fi
  if grep -qE '\((FLAGS|FLAGS_1|BIND_NOW)\).*(BIND_NOW|NOW)' <<< "$dyn"; then echo "RELRO : liaison immédiate (BIND_NOW) : OK"
  else echec "RELRO partiel : pas de liaison immédiate (BIND_NOW)"; fi

  local p vus=""
  for p in "${POSTE[@]}"; do
    if grep -qaF -- "$p" "$so"; then vus="$vus $p"; fi
  done
  if [ -n "$vus" ]; then echec "chemins du poste :$vus"; else echo "chemins du poste : aucun"; fi

  local net
  net=$("$NM" -D --undefined-only "$so" | tr -d '\r' | awk 'NF{print $NF}' | sed 's/@.*//' \
    | grep -E '^(socket|socketpair|connect|bind|listen|accept4?|shutdown|send|sendto|sendmsg|sendmmsg|recv|recvfrom|recvmsg|recvmmsg|getaddrinfo|getnameinfo|gethostby[a-z0-9_]*|getsockopt|setsockopt|getsockname|getpeername|res_[a-z]+|android_(getaddrinfo|res_n|setsocknetwork|setprocnetwork)[a-z]*)$' \
    | tr '\n' ' ' || true)
  if [ -n "$net" ]; then echec "importations réseau : $net"; else echo "importations réseau : aucune"; fi

  local deps etrangeres
  deps=$(awk '/\(NEEDED\)/{gsub(/[][]/, "", $NF); print $NF}' <<< "$dyn")
  etrangeres=$(grep -vxE 'lib(c|m|dl|log)\.so' <<< "$deps" | tr '\n' ' ' || true)
  echo "dépendances dynamiques : $(tr '\n' ' ' <<< "$deps")"
  if [ -n "${etrangeres// /}" ]; then echec "dépendances hors système : $etrangeres"; fi
}

controle_tout() { # <dossier>
  local figee abi s so
  figee=$(tr -d '\r' < "$LISTE_RX" | awk '/^Java_/{print $1}' | sort -u)
  echo "== listes attendues =="
  compare "RxNative.kt et $LISTE_RX" "$figee" "$(jni_attendus rx)"
  for abi in "${ABIS[@]}"; do
    for s in "${SENS[@]}"; do
      so="$1/$abi/libvorqalux_$s.so"
      echo
      if [ ! -f "$so" ]; then echec "absent : $so"; continue; fi
      echo "== $abi : $so ($(wc -c < "$so" | tr -d ' ') octets) =="
      echo "sha256 $(sha256sum "$so" | cut -d' ' -f1 | tr -d '\\')"
      controle_so "$s" "$so"
    done
  done
}

if [ -n "$seulement" ]; then
  controle_tout "$seulement"
  exit $status
fi

# ------------------------------------------------------------------ empreintes des sources

# Dossiers des crates du dépôt liées dans les deux bibliothèques, relatifs à la racine.
crates_liees() {
  local cible
  for cible in aarch64-linux-android x86_64-linux-android; do
    cargo tree -p vorqalux-capi-rx -p vorqalux-capi-tx -e normal,build --target "$cible" \
      --prefix none --locked --offline -f '{p}'
  done | tr -d '\r' | tr '\\' '/' | awk -v r="($RACINE/" \
    '{i = index($0, r); if (i) {s = substr($0, i + length(r)); sub(/\).*/, "", s); print s}}' | sort -u
}

# Relevé des sources : « dossier <chemin> » (tout fichier de ce dossier est relevé, le module :sdk
# refuse un fichier ajouté ou retiré), puis « source <sha256> <chemin> ».
releve_sources() {
  local c f crates
  crates=$(crates_liees)
  [ "$(grep -c . <<< "$crates")" -ge 2 ] || { echo "crates du dépôt introuvables (cargo tree)" >&2; return 1; }
  while read -r c; do echo "dossier $c/src"; done <<< "$crates"
  {
    printf '%s\n' Cargo.toml Cargo.lock tools/build-android-sdk-libs.sh "$ENTETE" "$LISTE_RX" \
      "$KT/RxNative.kt" "$KT/TxNative.kt"
    while read -r c; do
      echo "$c/Cargo.toml"
      if [ -f "$c/build.rs" ]; then echo "$c/build.rs"; fi
      find "$c/src" -type f
    done <<< "$crates"
  } | sort -u | while read -r f; do echo "source $(sha256sum < "$f" | cut -d' ' -f1) $f"; done
}

# ------------------------------------------------------------------ construction

# Pages de 16 Kio, comme tools/build-android-libs.sh ; RELRO complet demandé explicitement (c'est
# déjà le défaut de Rust pour ces cibles : le drapeau rend le résultat indépendant de ce défaut).
FLAGS="-C relro-level=full -C link-arg=-Wl,-z,max-page-size=$PAGE -C link-arg=-Wl,-z,common-page-size=$PAGE"
case "${POSTE[*]}" in *" "*" "*" "*) echo "chemin avec une espace : ${POSTE[*]}" >&2; exit 1 ;; esac
FLAGS="$FLAGS --remap-path-prefix=${POSTE[0]}=. --remap-path-prefix=${POSTE[1]}=cargo --remap-path-prefix=${POSTE[2]}=rustup"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="$FLAGS"
export CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS="$FLAGS"

# Avis de libunwind, que le NDK lie : celui des notices (tools/third_party_notices.py) doit être celui-ci.
avis_ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST/NOTICE"
cmp -s "$avis_ndk" tools/licences_amont/ndk-29.0.14033849-llvm-NOTICE.txt || {
  echo "ÉCHEC : avis LLVM de ce NDK différent de celui des notices : $avis_ndk (NDK_LLVM de tools/third_party_notices.py)" >&2; exit 1; }
avis_ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST/sysroot/NOTICE"
grep -qF "$(sha256sum < "$avis_ndk" | cut -d' ' -f1)" tools/third_party_notices.py || {
  echo "ÉCHEC : avis bionic de ce NDK différent de celui des notices : $avis_ndk (NDK_BIONIC de tools/third_party_notices.py)" >&2; exit 1; }

# Livraison précédente retirée d'abord : un échec ne laisse ni bibliothèque ni relevé.
rm -f "$RELEVE" "$OUT/COPYRIGHT-library.html"
for abi in "${ABIS[@]}"; do
  for s in "${SENS[@]}"; do rm -f "$OUT/$abi/libvorqalux_$s.so"; done
done
sources=$(releve_sources)

echo "== cargo ndk (API $API, release) =="
cargo ndk --version
TARGET_ARGS=()
for abi in "${ABIS[@]}"; do TARGET_ARGS+=(-t "$abi"); done
cargo ndk "${TARGET_ARGS[@]}" --platform "$API" -o "$OUT" \
  build --release --locked --offline -p vorqalux-capi-rx -p vorqalux-capi-tx

# Retire les informations de débogage (elles restent dans le dossier de construction) ; la table
# dynamique des symboles exportés est conservée.
for abi in "${ABIS[@]}"; do
  for s in "${SENS[@]}"; do
    so="$OUT/$abi/libvorqalux_$s.so"
    [ -f "$so" ] || { echo "absent : $so" >&2; exit 1; }
    "$STRIP" --strip-unneeded "$so"
  done
done

controle_tout "$OUT"
if [ "$status" -ne 0 ]; then
  echo "ÉCHEC : contrôles, aucun relevé d'empreintes écrit (le module :sdk refusera ces fichiers)" >&2
  exit "$status"
fi
if [ "$(releve_sources)" != "$sources" ]; then
  echo "ÉCHEC : sources modifiées pendant la construction, relancer" >&2
  exit 1
fi

avis_std="$(rustc --print sysroot | tr -d '\r')/share/doc/rust/COPYRIGHT-library.html"
[ -s "$avis_std" ] || { echo "ÉCHEC : notices de la bibliothèque standard de Rust absentes : $avis_std" >&2; exit 1; }
cp "$avis_std" "$OUT/COPYRIGHT-library.html"

{
  echo "# Écrit par tools/build-android-sdk-libs.sh après ses contrôles, relu par apps/android/sdk/build.gradle.kts."
  echo "# Ne pas modifier à la main."
  for abi in "${ABIS[@]}"; do
    for s in "${SENS[@]}"; do
      echo "biblio $(sha256sum < "$OUT/$abi/libvorqalux_$s.so" | cut -d' ' -f1) $abi/libvorqalux_$s.so"
    done
  done
  echo "avis $(sha256sum < "$OUT/COPYRIGHT-library.html" | cut -d' ' -f1) COPYRIGHT-library.html"
  printf '%s\n' "$sources"
} > "$RELEVE.tmp"
mv "$RELEVE.tmp" "$RELEVE"
echo
echo "relevé : $RELEVE ($(grep -c '^source ' "$RELEVE") sources, $(grep -c '^biblio ' "$RELEVE") bibliothèques)"
