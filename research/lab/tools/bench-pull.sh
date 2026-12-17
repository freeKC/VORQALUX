#!/usr/bin/env bash
# Mesure comparée des méthodes de rapatriement de pull-capture.sh (cat, tar, pull) sur le
# téléphone branché, SANS l'utilisateur (téléphone posé, écran allumé, application au premier plan).
#
# Usage (Git Bash) :
#   research/lab/tools/bench-pull.sh [--serial S] [--out DIR] [--size LxH] [--mib N] [--reps N] [--keep]
#
#   1. Préalables (lab-lib.sh) : téléphone joignable, allumé, déverrouillé, application au premier
#      plan ; plafond et place du téléphone vérifiés pour deux jeux.
#   2. Deux rafales de contenu quelconque (exposition automatique), mêmes réglages : l'une dans le
#      stockage INTERNE (défaut des séances : run-as, méthodes cat et tar), l'autre dans le stockage
#      EXTERNE propre à l'application (extra storage=external : méthodes cat et pull).
#   3. Chaque méthode --reps fois, ordre alterné, dans <out>/<stockage>-<méthode>-<i>/ ; débit du
#      transfert seul (pull.json → mib_s), SHA-256 comparé à part ; la copie locale est effacée
#      aussitôt mesurée (une seule copie à la fois sur le PC ; tar en demande deux le temps de
#      l'extraction).
#   4. Contexte : `adb version`, `adb devices -l`, vitesse du lien USB si le téléphone la donne.
#   5. Suppression CONTRÔLÉE des deux jeux du téléphone (sauf --keep).
#   Résultat : <out>/bench_pull.json et un tableau. Seul le TRANSPORT est mesuré (aucune mesure
#   optique). Défauts : 3840x2160, 1024 Mio par jeu, 2 répétitions, out = <séance>/bench-pull-<date>.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
HERE=$(cygpath -m "$HERE" 2>/dev/null || echo "$HERE")
PY=${PYTHON:-python}
PKG=com.vorqalux.lab
export MSYS_NO_PATHCONV=1
py() { "$PY" -I -B -X utf8 "$@" | tr -d '\r'; }
die() { echo "bench-pull : $*" >&2; exit 1; }

SERIAL=${SERIAL:-S24PLUS-A} OUT="" SIZE=3840x2160 MIB=1024 REPS=2 KEEP=0
while [ $# -gt 0 ]; do
  case "$1" in
    --serial) SERIAL=$2; shift 2 ;;
    --out) OUT=$2; shift 2 ;;
    --size) SIZE=$2; shift 2 ;;
    --mib) MIB=$2; shift 2 ;;
    --reps) REPS=$2; shift 2 ;;
    --keep) KEEP=1; shift ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2 ;;
    *) die "option inconnue : $1" ;;
  esac
done
[[ "$SIZE" =~ ^[0-9]+x[0-9]+$ && "$MIB" =~ ^[0-9]+$ && "$REPS" =~ ^[1-9][0-9]*$ ]] || die "--size LxH, --mib N, --reps N"
[ -n "$OUT" ] || OUT=${VQLAB_SESSION:-D:/dev/VORQALUX/work/lab/seance1-$(date +%Y%m%d)}/bench-pull-$(date +%Y%m%d-%H%M%S)
OUT=$(cygpath -m "$OUT" 2>/dev/null || echo "$OUT")
mkdir -p "$OUT"
# shellcheck source=lab-lib.sh
. "$HERE/lab-lib.sh"
CMDLOG=$OUT/commands.log; : > "$CMDLOG"
run() { printf '+' >> "$CMDLOG"; printf ' %q' "$@" >> "$CMDLOG"; printf '\n' >> "$CMDLOG"; "$@"; }

W=${SIZE%x*}; H=${SIZE#*x}
FRAMES=$(( (MIB * 1048576 + W * H - 1) / (W * H) ))
BYTES=$((W * H * FRAMES))
echo "== bench-pull : $SERIAL, 2 jeux $SIZE × $FRAMES images ($((BYTES >> 20)) Mio chacun), $REPS répétition(s) → $OUT"
phone_ready || die "$PHONE_MSG"
phone_disk || die "état disque illisible : $PHONE_LINE"
[ $((DISK_FREE - 2 * BYTES)) -ge 2147483648 ] || die "place insuffisante sur le téléphone ($((DISK_FREE >> 30)) Gio libres)"
need=$((DISK_USED + 2 * BYTES + (64 << 20)))
if [ "$need" -gt "$DISK_CAP" ]; then
  phone_cmd CONFIG "bc$(date +%H%M%S)" --es cap_mib $(( (need + 1048575) / 1048576 )) || die "CONFIG : $PHONE_LINE"
fi
free_kib=$(df -Pk "$OUT" | awk 'NR == 2 { print $4 }')
[ $((free_kib * 1024)) -ge $((2 * BYTES + 2147483648)) ] || die "place insuffisante sur le PC"

STAMP=$(date +%H%M%S)
capture() {  # capture STOCKAGE JEU
  local storage=$1 set=$2 rid=b$STAMP$1 t=0 line
  phone_cmd CAPTURE "$rid" --es set "$set" --es size "$SIZE" --es fps 30 --es frames "$FRAMES" \
    --es preview false --es storage "$storage" --es notes bench=pull || die "CAPTURE $set : $PHONE_LINE"
  while :; do
    line=$(phone_status | py "$HERE/seance1/labstatus.py" "$rid" || echo NOSTATUS)
    case "$line" in DONE_OK*) echo "   $set : $line"; return 0 ;; DONE_FAIL*|REFUSED*) die "$set : $line" ;; esac
    t=$((t + 1)); [ "$t" -lt $((FRAMES / 30 + 60)) ] || die "$set : pas de résultat"
    sleep "${VQ_POLL:-1}"
  done
}
SET_INT=bp_int_$STAMP SET_EXT=bp_ext_$STAMP
# Écriture sur le téléphone, interne et externe (BENCH de l'application, 1 Gio, fichier effacé) :
# une rafale 4080×3060 à 30 i/s demande ≈ 357 Mio/s soutenus, 3840×2160 ≈ 237 Mio/s (CALCUL).
for s in internal external; do
  rid=bw$STAMP$s
  if phone_cmd BENCH "$rid" --es mib 1024 --es storage "$s"; then
    for _ in $(seq 1 120); do
      adb_s exec-out run-as "$PKG" cat files/diskbench.json > "$OUT/diskbench_$s.json" 2> /dev/null || true
      grep -q "\"$rid\"" "$OUT/diskbench_$s.json" && break
      sleep "${VQ_POLL:-1}"
    done
    echo "   écriture $s : $(tr -d '\n' < "$OUT/diskbench_$s.json" | head -c 300)"
  else
    echo "   BENCH $s : $PHONE_LINE" >&2
  fi
done
capture internal "$SET_INT"
capture external "$SET_EXT"

RES=$OUT/results.tsv; : > "$RES"
for i in $(seq 1 "$REPS"); do
  if [ $((i % 2)) = 1 ]; then order="internal:cat internal:tar external:cat external:pull"
  else order="external:pull external:cat internal:tar internal:cat"; fi
  for m in $order; do
    st=${m%%:*} me=${m#*:} set=$SET_INT; [ "$st" = external ] && set=$SET_EXT
    d=$OUT/$st-$me-$i
    rc=0; run "$HERE/pull-capture.sh" "$SERIAL" "$set" "$d" --method "$me" --sha256 > "$d.log" 2>&1 || rc=$?
    pj=$d/$set/pull.json
    if [ -f "$pj" ]; then printf '%s\t%s\t%s\t%s\t%s\n' "$st" "$me" "$i" "$rc" "$(cat "$pj")" >> "$RES"
    else printf '%s\t%s\t%s\t%s\t{}\n' "$st" "$me" "$i" "$rc" >> "$RES"; fi
    echo "   $st $me n°$i : code $rc $(sed -n 's/.*"mib_s":\([0-9.]*\).*/\1 Mio\/s/p' "$pj" 2> /dev/null)"
    rm -rf "${d:?}/$set"
  done
done
ADBV=$(adb version 2>&1 | head -2 | tr '\n' ' ' || true)
ADBL=$(adb devices -l 2>&1 | grep -F "$SERIAL" || true)
USB=$(adb_s shell 'cat /sys/class/udc/*/current_speed 2>/dev/null; getprop sys.usb.speed 2>/dev/null; getprop sys.usb.config 2>/dev/null' 2>/dev/null | tr -d '\r' | tr '\n' ' ' || true)
if [ "$KEEP" = 0 ]; then
  for s in "$SET_INT" "$SET_EXT"; do
    phone_delete "$s" && echo "   $s supprimé du téléphone (vérifié)" || echo "   $s NON supprimé : $PHONE_MSG" >&2
  done
fi
py - "$RES" "$OUT/bench_pull.json" "$SIZE" "$FRAMES" "$BYTES" "$ADBV" "$ADBL" "$USB" <<'EOF'
import json, statistics, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    st, me, i, rc, pj = line.rstrip("\n").split("\t", 4)
    rows.append({"storage": st, "method": me, "rep": int(i), "code": int(rc), "pull": json.loads(pj)})
summary = {}
for r in rows:
    k = f"{r['storage']}:{r['method']}"
    if r["code"] == 0 and r["pull"].get("verified_sha256"):
        summary.setdefault(k, []).append(r["pull"]["mib_s"])
out = {"format": "vqlab-bench-pull-1", "nature": "TEST de transport (adb, câble USB), aucune mesure optique",
       "size": sys.argv[3], "frames": int(sys.argv[4]), "bytes_per_set": int(sys.argv[5]),
       "adb_version": sys.argv[6], "adb_device": sys.argv[7], "usb_link": sys.argv[8], "runs": rows,
       "write_bench": {s: (json.load(open(f"{sys.argv[2].rsplit('/', 1)[0]}/diskbench_{s}.json", encoding="utf-8"))
                           if __import__("os").path.exists(f"{sys.argv[2].rsplit('/', 1)[0]}/diskbench_{s}.json") else None)
                       for s in ("internal", "external")},
       "median_mib_s": {k: statistics.median(v) for k, v in summary.items()}}
json.dump(out, open(sys.argv[2], "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print("méthode (stockage)        médiane Mio/s   essais vérifiés")
for k in ("internal:cat", "internal:tar", "external:cat", "external:pull"):
    v = summary.get(k, [])
    print(f"{k:24s} {statistics.median(v) if v else float('nan'):10.1f}   {len(v)}")
EOF
echo "== $OUT/bench_pull.json"
