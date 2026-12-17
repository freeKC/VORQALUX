#!/usr/bin/env bash
# Séance du 2026-12-03 (après-midi) : rapatrie les jeux capturés en différé (PULL_PENDING),
# vérifie par SHA-256, puis supprime le jeu du téléphone en contrôlant la suppression.
# Usage : finish_pending.sh <étape> [<étape> …]
set -uo pipefail
export MSYS_NO_PATHCONV=1
SD=D:/dev/VORQALUX/work/lab/seance1-20261203
T=$SD/tools-1f871d2/lab/tools
S=S24PLUS-A
P=com.vorqalux.lab
for step in "$@"; do
  RUN=$SD/$step
  [ -f "$RUN/PULL_PENDING" ] || { echo "$step : rien en attente"; continue; }
  SET=$(tr -d '\r\n' < "$RUN/PULL_PENDING")
  echo "== $step : $SET, début $(date +%H:%M:%S)"
  for i in 1 2 3 4 5; do
    [ "$(adb devices | grep "$S" | awk '{print $2}')" = device ] && break
    adb reconnect offline > /dev/null 2>&1; sleep 3
  done
  if [ -d "$RUN/capture/$SET" ] && [ ! -f "$RUN/capture/$SET/pull.json" ]; then
    mv "$RUN/capture" "$RUN/capture-interrompu-$(date +%H%M%S)"
  fi
  if [ ! -f "$RUN/capture/$SET/pull.json" ]; then
    bash "$T/pull-capture.sh" "$S" "$SET" "$RUN/capture" --sha256 2>&1 | tail -3
  fi
  if grep -q '"verified_sha256":true' "$RUN/capture/$SET/pull.json" 2> /dev/null; then
    adb -s "$S" shell am start -n "$P/.LabActivity" -a "$P.DELETE" --es set "$SET" --es req_id "del_$step" > /dev/null
    sleep 4
    if adb -s "$S" exec-out run-as "$P" ls files/captures 2> /dev/null | tr -d '\r' | grep -qx "$SET"; then
      echo "   ATTENTION : $SET toujours sur le téléphone (suppression non constatée)"
    else
      rm -f "$RUN/PULL_PENDING"
      echo "   $step : rapatrié, vérifié, supprimé du téléphone, fin $(date +%H:%M:%S)"
    fi
  else
    echo "   $step : rapatriement NON vérifié, jeu laissé sur le téléphone" >&2
  fi
done
