#!/usr/bin/env bash
# Campagne de mesures sur un téléphone Android arm64 relié par adb (rapport
# research/reports/M3_ffi_arm.md). Reproductible : mêmes commandes, résultats bruts dans $WORK/out.
#
#   crates/ffi/tools/arm-measure.sh            # tout : build, export, push, mesures, nettoyage
#   KEEP=1 crates/ffi/tools/arm-measure.sh     # garde les fichiers poussés sur l'appareil
#
# Étapes :
#   1. compile (release, API 26) : vorqalux-lab (apps/cli) et l'exemple vq_ffi_bench pour
#      aarch64-linux-android ; libvq_ffi.so via tools/build-android-libs.sh ; banc JNI Java
#      (javac --release 11 puis d8 → classes.dex) ;
#   2. exporte un fichier de 48 Kio (graine fixe) en PNG : 2000 présentations à l'échelle 4
#      (1792×1024, classe 1080p) et à l'échelle 8 (3584×2048, classe 4K) ;
#   3. pousse tout dans /data/local/tmp/vq-ffi-m3 ;
#   4. exécute sur l'appareil : vorqalux-lab bench (2 fois), vorqalux-lab decode-frames (1080p, 4K),
#      vq_ffi_bench (demod_threads 0/2/4/8 × 1080p/4K), banc JNI sous ART via app_process
#      (1080p, 4K) ;
#   5. rapatrie les sorties et supprime le répertoire de l'appareil.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$ROOT"
# shellcheck source=../../../tools/env.sh
source tools/env.sh
export MSYS_NO_PATHCONV=1
ADB="$ANDROID_HOME/platform-tools/adb"
WORK="${WORK:-D:/dev/VORQALUX/work/ffi-arm}"
DEV=/data/local/tmp/vq-ffi-m3
OUT="$WORK/out"
mkdir -p "$WORK" "$OUT"

"$ADB" get-state >/dev/null 2>&1 || { echo "aucun appareil adb : mesures NOT RUN" >&2; exit 3; }

echo "== 1. compilation =="
bash tools/build-android-libs.sh > "$OUT/build-android-libs.txt" 2>&1
export CARGO_TARGET_DIR="${VQ_ANDROID_TARGET_DIR:-D:/dev/VORQALUX/.target/android}"
PAGE_FLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="$PAGE_FLAGS"
cargo ndk -t arm64-v8a --platform 26 build --release -p vorqalux-lab --bin vorqalux-lab
cargo ndk -t arm64-v8a --platform 26 build --release -p vq-ffi --example vq_ffi_bench
BIN="$CARGO_TARGET_DIR/aarch64-linux-android/release"
HOST_TARGET="${VQ_HOST_TARGET_DIR:-D:/dev/VORQALUX/.target/ffi}"
CARGO_TARGET_DIR="$HOST_TARGET" cargo build --release -p vorqalux-lab --bin vorqalux-lab
HOST_CLI="$HOST_TARGET/release/vorqalux-lab"
rm -rf "$WORK/jvm-classes" "$WORK/dex" && mkdir -p "$WORK/dex"
"$JAVA_HOME/bin/javac" --release 11 -encoding UTF-8 -d "$WORK/jvm-classes" \
  crates/ffi/jvm/com/vorqalux/receiver/core/*.java
D8_JAR="$(ls -d "$ANDROID_HOME"/build-tools/*/lib/d8.jar | sort | tail -1)"
"$JAVA_HOME/bin/java" -cp "$D8_JAR" com.android.tools.r8.D8 --min-api 26 \
  --output "$WORK/dex" "$WORK"/jvm-classes/com/vorqalux/receiver/core/*.class
{
  echo "sources (sha256 des .rs de crates/ et apps/cli, 16 hex) : $(find crates apps/cli -name '*.rs' -path '*src*' | sort | xargs sha256sum | sha256sum | cut -c1-16)"
  sha256sum "$BIN/vorqalux-lab" "$BIN/examples/vq_ffi_bench" crates/ffi/jniLibs/arm64-v8a/libvq_ffi.so "$WORK/dex/classes.dex"
} > "$OUT/artifacts.txt"

echo "== 2. export des images =="
python -c "import random;random.seed(20261202);open(r'$WORK/payload48k.bin','wb').write(bytes(random.getrandbits(8) for _ in range(49152)))"
rm -rf "$WORK/f1080" "$WORK/f4k"
"$HOST_CLI" export-frames "$WORK/payload48k.bin" --out "$WORK/f1080" --count 2000 --scale 4
"$HOST_CLI" export-frames "$WORK/payload48k.bin" --out "$WORK/f4k" --count 2000 --scale 8
sha256sum "$WORK/payload48k.bin" > "$OUT/payload.sha256"

echo "== 3. envoi sur l'appareil =="
"$ADB" shell "rm -rf $DEV && mkdir -p $DEV/lib"
"$ADB" push "$BIN/vorqalux-lab" "$BIN/examples/vq_ffi_bench" "$DEV/"
"$ADB" push crates/ffi/jniLibs/arm64-v8a/libvq_ffi.so "$DEV/lib/"
"$ADB" push "$WORK/dex/classes.dex" "$DEV/harness.dex"
"$ADB" push "$WORK/f1080" "$WORK/f4k" "$DEV/"
"$ADB" shell "chmod 755 $DEV/vorqalux-lab $DEV/vq_ffi_bench"

echo "== 4. mesures =="
{
  "$ADB" shell getprop ro.product.model
  "$ADB" shell getprop ro.build.version.release
  "$ADB" shell getprop ro.build.version.sdk
  "$ADB" shell getprop ro.soc.model
  "$ADB" shell "cat /proc/cpuinfo | grep 'CPU part' | sort | uniq -c"
  "$ADB" shell "dumpsys battery | grep -E '^ +(temperature|level|AC powered|USB powered):'"
  "$ADB" shell "dumpsys thermalservice | grep 'Thermal Status'"
} > "$OUT/device.txt" 2>&1
for k in 1 2; do
  "$ADB" shell "mkdir -p $DEV/bench && cd $DEV && ./vorqalux-lab bench --prepare-mib 64 --reps 10 --work-dir $DEV/bench --out $DEV/bench$k.json >/dev/null && cat $DEV/bench$k.json" > "$OUT/bench$k.json"
done
for r in f1080 f4k; do
  "$ADB" shell "cd $DEV && rm -rf st_$r && ./vorqalux-lab decode-frames $DEV/$r --store $DEV/st_$r --progress-every 0 --json; echo rc=\$?; sha256sum $DEV/st_$r/sessions/*/final/*" > "$OUT/decode_$r.txt" 2>&1
done
for r in f1080 f4k; do
  for t in 0 2 4 8; do
    "$ADB" shell "cd $DEV && ./vq_ffi_bench --frames $DEV/$r --store $DEV/sb --demod-threads $t --pad 64" > "$OUT/ffi_bench_${r}_t$t.json" 2>&1
  done
done
for r in f1080 f4k; do
  "$ADB" shell "cd $DEV && CLASSPATH=$DEV/harness.dex app_process -Djava.library.path=$DEV/lib $DEV com.vorqalux.receiver.core.JniHarness $DEV/$r $DEV/jni_store_$r 0 64; echo rc=\$?" > "$OUT/jni_$r.txt" 2>&1
done
"$ADB" shell "dumpsys battery | grep -E '^ +temperature:'; dumpsys thermalservice | grep 'Thermal Status'" > "$OUT/device_after.txt" 2>&1

echo "== 5. nettoyage =="
if [ "${KEEP:-0}" != 1 ]; then
  "$ADB" shell "rm -rf $DEV"
  "$ADB" shell "ls $DEV" >/dev/null 2>&1 && echo "ATTENTION : $DEV subsiste" || echo "appareil nettoyé ($DEV supprimé)"
fi
echo "sorties : $OUT"
