#!/usr/bin/env bash
# Banc soutenu du récepteur FF1 sur le téléphone (orchestrateur, 2026-12-05) : complète
# tools/ff1_bench_phone.sh run par (1) cinq passes temps réel ×1 de 60 s à la suite (dérive,
# chauffe, mémoire), (2) un balayage vitesse × fils de front (marge sur l'appareil).
# Lecture seule côté réglages : dumpsys battery / thermalservice, /proc, /sys en lecture ;
# rien n'est installé ni réglé. Tout est poussé dans /data/local/tmp/vqbench puis supprimé.
set -u
cd /d/dev/VORQALUX/VORQALUX_V3 || exit 1
source tools/env.sh >/dev/null 2>&1
ADB="$ANDROID_HOME/platform-tools/adb"
DEV=/data/local/tmp/vqbench
prep=D:/dev/VORQALUX/work/ff1/L8b/banc/prep
out=D:/dev/VORQALUX/work/ff1/L8b/banc/soutenu2
mkdir -p "$out"
SERIAL=$("$ADB" get-serialno 2>/dev/null | tr -d '\r')
[ -n "$SERIAL" ] && [ "$SERIAL" != unknown ] || { echo "aucun appareil" ; exit 3; }
masque() { sed "s/$SERIAL/<série masquée>/g"; }
A() { MSYS_NO_PATHCONV=1 "$ADB" "$@" 2>&1 | masque; return "${PIPESTATUS[0]}"; }
releve() { # étiquette
  {
    echo "=== $1 $(date +%H:%M:%S)"
    A shell "dumpsys battery | grep -E 'temperature|level|status|current|voltage|powered'; \
      dumpsys thermalservice 2>/dev/null | grep -E 'Thermal Status|Temperature\{' | head -30; \
      p=\$(pidof vq_fast_bench); if [ -n \"\$p\" ]; then grep -E 'VmRSS|VmHWM|Threads' /proc/\$p/status; fi; \
      for c in 0 4 7 9; do echo cpu\$c \$(cat /sys/devices/system/cpu/cpu\$c/cpufreq/scaling_cur_freq 2>/dev/null); done"
  } >> "$out/releves.txt"
}
echo "== envoi $(date +%H:%M:%S)"
A shell "rm -rf $DEV && mkdir -p $DEV/extrait $DEV/out" || exit 1
A push "$(cygpath -m "$prep/bin/vq_fast_bench")" "$DEV/vq_fast_bench" | tail -1
A shell "chmod 755 $DEV/vq_fast_bench"
A push "$(cygpath -m "$prep/extrait/meta.json")" "$(cygpath -m "$prep/extrait/frames.jsonl")" \
  "$(cygpath -m "$prep/extrait/luma.raw")" "$DEV/extrait/" | tail -1
: > "$out/releves.txt"
releve "avant"
passe() { # étiquette secondes options...
  local lab="$1" s="$2"; shift 2
  MSYS_NO_PATHCONV=1 timeout --kill-after=10 $((s + 60)) "$ADB" shell \
    "cd $DEV && timeout $((s + 45)) ./vq_fast_bench realtime --capture $DEV/extrait --seconds $s --label $lab --out $DEV/out $*" \
    2>&1 | masque > "$out/${lab}_console.txt"
  echo "$lab rc=${PIPESTATUS[0]} : $(grep -E '^temps réel' "$out/${lab}_console.txt") ; $(grep -E '^  front ' "$out/${lab}_console.txt")"
}
echo "== soutenu : 5 passes de 60 s à ×1, 3 fronts, sans épinglage $(date +%H:%M:%S)"
for k in 1 2 3 4 5; do
  ( sleep 30; releve "f3_soutenu_$k (milieu)" ) &
  passe "f3_soutenu_$k" 60 --speed 1 --front-threads 3
  wait
  releve "f3_soutenu_$k (fin)"
done
echo "== soutenu : 4 passes de 60 s à ×1, 4 fronts, sans épinglage $(date +%H:%M:%S)"
for k in 1 2 3 4; do
  ( sleep 30; releve "f4_soutenu_$k (milieu)" ) &
  passe "f4_soutenu_$k" 60 --speed 1 --front-threads 4
  wait
  releve "f4_soutenu_$k (fin)"
done
releve "fin"
echo "== rapatriement et nettoyage $(date +%H:%M:%S)"
mkdir -p "$out/json"
A pull "$DEV/out/." "$(cygpath -m "$out/json")" | tail -1
# « pkill -f » tuerait aussi le shell distant qui porte ce nom dans sa ligne de commande (défaut de
# la première version : le dossier restait sur le téléphone) : pkill sans -f, et suppression à part.
A shell "pkill vq_fast_bench"
A shell "rm -rf $DEV; ls -d $DEV 2>&1; pidof vq_fast_bench || echo aucun_processus"
grep -rl "$SERIAL" "$out" && echo "ATTENTION : numéro de série dans les sorties" || echo "aucun numéro de série dans les sorties"
echo "FIN $(date +%H:%M:%S)"
