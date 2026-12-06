#!/usr/bin/env bash
# Cas de validation (SIMULATION) : émetteur hors écran → caméra synthétique → fast-decode → ff1-run.
# Usage : cas.sh DOSSIER CODE [options fast-synth supplémentaires…]
# Variables : MODE (petit|pleine), STATES, SIZE, SEED, COUNTER, KEEP=1 (garder luma.raw)
set -euo pipefail
d="$1"; code="$2"; shift 2
MODE="${MODE:-petit}"; SEED="${SEED:-1}"; COUNTER="${COUNTER:-4294967270}"
BIN=D:/dev/VORQALUX/.target/main/release
LR=D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe
if [ "$MODE" = petit ]; then sw=1280 sh=800 mod=8 sensor=1408x880 geo="--yaw 2 --pitch -1.5"; STATES="${STATES:-60}"; SIZE="${SIZE:-307200}"
else sw=3200 sh=2000 mod=20 sensor=3840x2160 geo=""; STATES="${STATES:-60}"; SIZE="${SIZE:-6000000}"; fi
mkdir -p "$d"; cd "$d"
[ -f source.bin ] || PYTHONIOENCODING=utf-8 python -I -X utf8 -c "import random,sys; r=random.Random(0xF1C0^1); open('source.bin','wb').write(r.randbytes(int(sys.argv[1])))" "$SIZE"
sha=$(sha256sum source.bin | cut -d' ' -f1)
exp=""; [ "$code" -ge 4 ] && exp="--experimental-codes"
rm -rf tx cap dec
raw_mb=$(( STATES * sw * sh / 1000000 + 2 ))
"$BIN/vorqalux-tx.exe" send source.bin --profile fast --code "$code" --module $mod --offscreen tx --screen ${sw}x${sh} \
  --store raw --states "$STATES" --max-raw-mb $raw_mb --txlog tx_txlog.jsonl --report tx_report.json \
  --initial-counter "$COUNTER" $exp > tx_sortie.txt 2>&1 || { tail -5 tx_sortie.txt; exit 1; }
"$BIN/vorqalux.exe" fast-synth --capture cap --emitted tx --emitted-txlog tx_txlog.jsonl --sensor $sensor --seed "$SEED" $geo "$@" --json > synth.json 2> synth_err.txt || { tail -5 synth_err.txt; exit 1; }
rm -f tx/states.raw
set +e
"$BIN/vorqalux.exe" fast-decode --capture cap --out dec --expect-sha256 "$sha" --progress-every 0 --json $exp > decode.json 2> decode_err.txt
echo "fast-decode : $?"
set -e
rm -rf dec/store
echo "sha=$sha"
