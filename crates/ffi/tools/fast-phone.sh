#!/usr/bin/env bash
# Session rapide FF1 native (lot L8, étape 1) sur le téléphone : budget de calcul RÉEL du cœur
# natif SANS caméra (REJEU d'un extrait filmé), par le même code que l'application
# (`vq_ffi::session::fast::FastSession`), en deux formes :
#   - `vq_ffi_fast_replay` (exemple Rust, processus natif) : pipeline temps réel + ingestion vq-rx
#     + disque, instantané complet (mémoire, temps CPU, fréquences des cœurs, cœur de chaque
#     image, files, retards), trace JSONL d'une ligne par seconde (tenue dans la durée) ;
#   - `FastJniHarness` sous ART (`app_process`) : les 11 fonctions `nativeFast…` à travers le vrai
#     JNI, plans Y dans des ByteBuffer directs, identité du décodage.
# Rapport : research/reports/FF1_L8_android.md.
#
#   crates/ffi/tools/fast-phone.sh prepare [--prep DOSSIER] [--extrait JEU]
#       SANS téléphone : compile pour aarch64-linux-android (cargo ndk, API 26, pages de 16 Kio,
#       hors ligne) l'exemple et libvq_ffi.so, contrôle les ELF (30 symboles JNI, aucune
#       importation réseau, segments LOAD ≥ 16 Kio), compile le banc JNI (javac + d8 →
#       classes.dex), écrit le manifeste (empreintes des binaires et des sources). Défaut :
#       D:/dev/VORQALUX/work/ff1/L8/ffi/phone-prep, extrait de la rafale F-r3 préparé au lot L8b.
#
#   crates/ffi/tools/fast-phone.sh run [--prep DOSSIER] [--out DOSSIER] [--adb CHEMIN]
#       [--seconds S] [--pin-config JSON] [--dry-run]
#       LA commande unique, téléphone branché (réservée au poste de conduite) : pousse binaire,
#       bibliothèque, dex et extrait dans /data/local/tmp/vqff1, puis
#         1. banc JNI sous ART (réglages stricts : identité du décodage avec le PC) ;
#         2. rejeu strict sans cadence (identité : 17 états, 1 003 blocs, empreinte_decodage) ;
#         3. rejeu ×1, 12 tours (≈ 10 s), réglages temps réel par défaut, trace ;
#         4. tenue : rejeu ×1 en boucle pendant S secondes (300 par défaut), trace ;
#         5. (si --pin-config) rejeu ×1, 12 tours, avec ce JSON fusionné aux réglages (épinglage
#            par étage, par exemple {"pin_front":[7,8,9],"pin_ldpc":[4,5],"pin_calib":[6]}) ;
#       relevés en LECTURE SEULE avant et après chaque étape (températures
#       /sys/class/thermal/thermal_zone*/temp, `dumpsys battery`) ; rapatrie tout dans un dossier
#       daté, supprime /data/local/tmp/vqff1, masque le numéro de série dans les sorties. Aucun
#       réglage du téléphone n'est modifié, rien n'est installé. --dry-run : affiche les commandes.
#
# Codes de retour : 0 tout passé et décodage identique au PC ; 1 étape en échec ; 3 prérequis
# absent (aucun ou plusieurs appareils, préparation absente) ; 4 décodage différent du PC ;
# 5 nettoyage non vérifié ; 64 usage.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/../../.." && pwd)"
DEV=/data/local/tmp/vqff1
prep=D:/dev/VORQALUX/work/ff1/L8/ffi/phone-prep
extrait=D:/dev/VORQALUX/work/ff1/L8b/banc/prep/extrait
out=""
adb_bin=""
dry=0
seconds=300
pin_config=""
# Référence PC de l'extrait (vq_fast_bench stages, réglage suivi_n2 ; refait par
# vq_ffi_fast_replay et FastJniHarness sur PC, research/reports/FF1_L8_android.md).
DECODE=5062269c0c5cacafef24e221531013f615e5da0b25f237fbdd87ea180ab5d752
STRICT='{"accept":"first","fingerprint":true,"input_queue":64,"degrade":false}'

cmd="${1:-}"
[ $# -gt 0 ] && shift
while [ $# -gt 0 ]; do
  case "$1" in
    --prep) prep="$2"; shift 2 ;;
    --extrait) extrait="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --adb) adb_bin="$2"; shift 2 ;;
    --seconds) seconds="$2"; shift 2 ;;
    --pin-config) pin_config="$2"; shift 2 ;;
    --dry-run) dry=1; shift ;;
    -h|--help) sed -n '2,/^set -uo pipefail/p' "$0"; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
case "$seconds" in ''|*[!0-9]*) echo "--seconds : entier attendu" >&2; exit 64 ;; esac

py() { PYTHONIOENCODING=utf-8 python -I -X utf8 "$@"; }

# Dossiers (relatifs au dépôt) des crates du graphe NORMAL d'un paquet : le paquet et ses
# dépendances par chemin, de proche en proche ([dependencies], [build-dependencies],
# [target.*.dependencies]), lues dans les Cargo.toml (tomllib ; ni cargo ni réseau). Une crate
# ajoutée au graphe (vq-frame à MIG-2, vq-ff1 à MIG-4, vq-p0 à MIG-5…) entre d'elle-même dans
# l'empreinte. Échec (code non nul, rien sur la sortie) si une dépendance passe par le
# workspace (`workspace = true`), forme que ce calcul ne suit pas.
crates_du_paquet() {
  (cd "$depot" && py - "$1" <<'PY'
import pathlib
import sys
import tomllib

racine = pathlib.Path.cwd().resolve()
vus, pile = set(), [(racine / sys.argv[1]).resolve()]
while pile:
    d = pile.pop()
    if d in vus:
        continue
    vus.add(d)
    with open(d / "Cargo.toml", "rb") as f:
        m = tomllib.load(f)
    tables = [m.get("dependencies", {}), m.get("build-dependencies", {})]
    tables += [t.get("dependencies", {}) for t in m.get("target", {}).values()]
    for t in tables:
        for nom, spec in t.items():
            if isinstance(spec, dict) and spec.get("workspace"):
                sys.exit(f"dépendance {nom} de {d.name} héritée du workspace : non suivie")
            if isinstance(spec, dict) and "path" in spec:
                pile.append((d / spec["path"]).resolve())
# Fins de ligne LF même sous Windows (sinon chaque dossier finirait par un retour chariot).
sys.stdout.reconfigure(newline="\n")
for d in sorted(vus):
    print(d.relative_to(racine).as_posix())
PY
  ) | tr -d '\r'
}

# Empreinte des sources (16 hex, consignée au manifeste) : sources (src/**/*.rs) et manifestes de
# toutes les crates du graphe de vq-ffi, exemples et sources Java de crates/ffi, Cargo.lock.
sources_fp() {
  local dirs d liste h
  dirs=$(crates_du_paquet crates/ffi) && [ -n "$dirs" ] \
    || { echo "ÉCHEC : graphe des crates de vq-ffi illisible (Cargo.toml)" >&2; return 1; }
  liste=$(cd "$depot" && { for d in $dirs; do
       find "$d/src" -type f -name '*.rs' || exit 1; echo "$d/Cargo.toml"; done
     find crates/ffi/examples crates/ffi/jvm -type f \( -name '*.rs' -o -name '*.java' \) || exit 1
     echo Cargo.lock; } | sort) \
    || { echo "ÉCHEC : sources de vq-ffi introuvables" >&2; return 1; }
  # Rien sur la sortie en cas d'échec (fichier absent) : jamais d'empreinte partielle.
  h=$(cd "$depot" && printf '%s\n' "$liste" | xargs sha256sum | sha256sum | cut -c1-16) \
    || { echo "ÉCHEC : empreinte des sources de vq-ffi incalculable" >&2; return 1; }
  echo "$h"
}

do_prepare() {
  set -e
  # shellcheck disable=SC1091
  source "$depot/tools/env.sh"
  export CARGO_TARGET_DIR="${VQ_ANDROID_TARGET_DIR:-D:/dev/VORQALUX/.target/android}"
  local page="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="$page"
  mkdir -p "$prep/bin" "$prep/lib" "$prep/dex"
  [ -f "$extrait/meta.json" ] || { echo "extrait absent : $extrait" >&2; exit 3; }
  echo "== compilation aarch64-linux-android (cargo ndk, API 26, release, hors ligne) =="
  (cd "$depot" && cargo ndk -t arm64-v8a --platform 26 build --release --offline -j 4 \
      -p vq-ffi --lib --example vq_ffi_fast_replay)
  local rel="$CARGO_TARGET_DIR/aarch64-linux-android/release"
  local ndk_bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin"
  local readelf="$ndk_bin/llvm-readelf.exe" nm="$ndk_bin/llvm-nm.exe" strip="$ndk_bin/llvm-strip.exe"
  "$strip" --strip-debug -o "$prep/bin/vq_ffi_fast_replay" "$rel/examples/vq_ffi_fast_replay"
  "$strip" --strip-unneeded -o "$prep/lib/libvq_ffi.so" "$rel/libvq_ffi.so"
  echo "== contrôle des ELF =="
  local status=0 f
  for f in "$prep/bin/vq_ffi_fast_replay" "$prep/lib/libvq_ffi.so"; do
    local bad; bad=$("$readelf" -lW "$f" | awk '$1=="LOAD"{a=strtonum($NF); if (a < 16384) print a}')
    if [ -n "$bad" ]; then echo "ÉCHEC : $f : segment LOAD sous 16 Kio" >&2; status=1; else echo "  $(basename "$f") : LOAD ≥ 16 Kio"; fi
    local net; net=$("$nm" -D --undefined-only "$f" | awk '{print $NF}' \
      | grep -E '^(socket|connect|bind|listen|accept4?|getaddrinfo|gethostbyname|sendto|recvfrom|sendmsg|recvmsg)(@.*)?$' || true)
    if [ -n "$net" ]; then echo "ÉCHEC : $f : importations réseau : $net" >&2; status=1; else echo "  $(basename "$f") : aucune importation réseau"; fi
  done
  local jni; jni=$("$nm" -D --defined-only "$prep/lib/libvq_ffi.so" | awk '{print $NF}' \
    | grep -c '^Java_com_vorqalux_receiver_core_NativeCore_' || true)
  echo "  symboles JNI exportés : $jni (attendu 30 : 19 P0 + 11 nativeFast…)"
  [ "$jni" -eq 30 ] || { echo "ÉCHEC : symboles JNI" >&2; status=1; }
  echo "== banc JNI (javac --release 11, d8) =="
  local classes="$prep/classes"
  mkdir -p "$classes"
  "$JAVA_HOME/bin/javac" --release 11 -encoding UTF-8 -d "$classes" \
    "$depot"/crates/ffi/jvm/com/vorqalux/receiver/core/*.java
  local d8; d8="$(ls -d "$ANDROID_HOME"/build-tools/*/lib/d8.jar | sort | tail -1)"
  "$JAVA_HOME/bin/java" -cp "$d8" com.android.tools.r8.D8 --min-api 26 --output "$prep/dex" \
    "$classes"/com/vorqalux/receiver/core/*.class
  [ "$status" = 0 ] || exit 1
  {
    echo "sources $(sources_fp)"
    (cd "$prep" && sha256sum bin/vq_ffi_fast_replay lib/libvq_ffi.so dex/classes.dex)
    echo "extrait $extrait"
    (cd "$extrait" && sha256sum meta.json frames.jsonl)
    echo "empreinte_decodage attendue $DECODE"
  } > "$prep/manifeste.txt"
  cat "$prep/manifeste.txt"
  echo "préparation terminée : $prep"
}

# ---------------------------------------------------------------------------------------------
SERIAL=""
journal=/dev/null

say() { echo "$*" | tee -a "$journal"; }

adbx() {
  if [ "$dry" = 1 ]; then echo "[dry-run] adb $*"; return 0; fi
  "$adb_bin" "$@"
}

# Étape distante bornée sur le téléphone (toybox timeout) et côté PC.
remote() {
  local name="$1" limit="$2"; shift 2
  say "== $name (≤ ${limit} s) =="
  if [ "$dry" = 1 ]; then echo "[dry-run] adb shell timeout $limit sh -c '$*'"; return 0; fi
  timeout $((limit + 20)) "$adb_bin" shell "timeout $limit sh -c '$*'; echo rc=\$?" \
    > "$out/$name.txt" 2>&1
  local rc; rc=$(tail -1 "$out/$name.txt" | sed -n 's/^rc=//p')
  say "  code de retour : ${rc:-inconnu}"
  [ "${rc:-1}" = 0 ]
}

probe() {
  local tag="$1"
  [ "$dry" = 1 ] && { echo "[dry-run] relevés $tag"; return 0; }
  "$adb_bin" shell 'for z in /sys/class/thermal/thermal_zone*; do echo "$(cat $z/type 2>/dev/null) $(cat $z/temp 2>/dev/null)"; done' \
    > "$out/thermique_$tag.txt" 2>&1 || true
  "$adb_bin" shell dumpsys battery > "$out/batterie_$tag.txt" 2>&1 || true
}

do_run() {
  # shellcheck disable=SC1091
  source "$depot/tools/env.sh"
  export MSYS_NO_PATHCONV=1
  [ -n "$adb_bin" ] || adb_bin="$ANDROID_HOME/platform-tools/adb"
  for f in bin/vq_ffi_fast_replay lib/libvq_ffi.so dex/classes.dex manifeste.txt; do
    [ -f "$prep/$f" ] || { echo "préparation absente ($prep/$f) : lancer prepare" >&2; exit 3; }
  done
  [ -f "$extrait/luma.raw" ] || { echo "extrait absent : $extrait" >&2; exit 3; }
  [ -n "$out" ] || out="D:/dev/VORQALUX/work/ff1/L8/ffi/phone-$(date +%Y%m%d-%H%M%S)"
  mkdir -p "$out"
  journal="$out/journal.txt"
  if [ "$dry" = 0 ]; then
    local n; n=$("$adb_bin" devices | awk 'NR>1 && $2=="device"' | wc -l)
    [ "$n" = 1 ] || { echo "appareils adb prêts : $n (1 attendu)" >&2; exit 3; }
    SERIAL=$("$adb_bin" get-serialno 2>/dev/null | tr -d '\r')
    local abi; abi=$("$adb_bin" shell getprop ro.product.cpu.abi | tr -d '\r')
    [ "$abi" = arm64-v8a ] || { echo "ABI $abi (arm64-v8a attendue)" >&2; exit 3; }
  fi
  say "préparation : $(head -1 "$prep/manifeste.txt") ; sources du dépôt : $(sources_fp)"
  adbx shell "rm -rf $DEV && mkdir -p $DEV/lib $DEV/extrait"
  adbx push "$prep/bin/vq_ffi_fast_replay" "$DEV/" >/dev/null
  adbx push "$prep/lib/libvq_ffi.so" "$DEV/lib/" >/dev/null
  adbx push "$prep/dex/classes.dex" "$DEV/harness.dex" >/dev/null
  adbx push "$extrait/meta.json" "$extrait/frames.jsonl" "$extrait/luma.raw" "$DEV/extrait/" >/dev/null
  adbx shell "chmod 755 $DEV/vq_ffi_fast_replay"
  local fails=0 diff=0
  local R="$DEV/vq_ffi_fast_replay --capture $DEV/extrait"
  probe avant
  remote jni 180 "cd $DEV && CLASSPATH=$DEV/harness.dex app_process -Djava.library.path=$DEV/lib $DEV com.vorqalux.receiver.core.FastJniHarness $DEV/extrait $DEV/s_jni $DECODE" || fails=$((fails + 1))
  probe apres_jni
  remote strict 180 "$R --store $DEV/s_strict --free --config '\''$STRICT'\'' --out $DEV/strict.json --expect-decode $DECODE --expect-states 17 --expect-blocks-decoded 1003" || diff=$((diff + 1))
  probe apres_strict
  remote x1 120 "$R --store $DEV/s_x1 --speed 1 --loops 12 --trace $DEV/x1.trace.jsonl --out $DEV/x1.json" || fails=$((fails + 1))
  probe apres_x1
  local loops=$(( (seconds * 1000 + 866) / 867 ))
  remote tenue $((seconds + 120)) "$R --store $DEV/s_tenue --speed 1 --loops $loops --trace $DEV/tenue.trace.jsonl --out $DEV/tenue.json" || fails=$((fails + 1))
  probe apres_tenue
  if [ -n "$pin_config" ]; then
    local merged; merged=$(py -c 'import json,sys; c=json.loads(sys.argv[1]); c.setdefault("accept","first"); c.setdefault("fingerprint",True); print(json.dumps(c,separators=(",",":")))' "$pin_config")
    remote epingle 120 "$R --store $DEV/s_pin --speed 1 --loops 12 --config '\''$merged'\'' --trace $DEV/epingle.trace.jsonl --out $DEV/epingle.json" || fails=$((fails + 1))
    probe apres_epingle
  fi
  for f in strict.json x1.json x1.trace.jsonl tenue.json tenue.trace.jsonl epingle.json epingle.trace.jsonl; do
    adbx pull "$DEV/$f" "$out/$f" >/dev/null 2>&1 || true
  done
  adbx shell "rm -rf $DEV"
  local clean=0
  if [ "$dry" = 0 ]; then
    "$adb_bin" shell "ls $DEV" >/dev/null 2>&1 && clean=1
    if [ -n "$SERIAL" ]; then
      py - "$out" "$SERIAL" <<'EOF'
import pathlib, sys
root, serial = pathlib.Path(sys.argv[1]), sys.argv[2]
for p in root.iterdir():
    if p.is_file():
        t = p.read_bytes()
        if serial.encode() in t:
            p.write_bytes(t.replace(serial.encode(), b"<serie-masquee>"))
EOF
    fi
  fi
  say "sorties : $out"
  [ "$clean" = 0 ] || { say "nettoyage NON vérifié : $DEV subsiste"; exit 5; }
  [ "$diff" = 0 ] || { say "décodage DIFFÉRENT du PC (ou rejeu strict en échec)"; exit 4; }
  [ "$fails" = 0 ] || exit 1
  exit 0
}

case "$cmd" in
  prepare) do_prepare ;;
  run) do_run ;;
  *) sed -n '2,/^set -uo pipefail/p' "$0"; exit 64 ;;
esac
