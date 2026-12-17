#!/usr/bin/env bash
# Séance du 2026-12-03 : copie un jeu brut vers la machine de calcul, vérifie le SHA-256 des deux
# côtés et écrit <étape>/offload_manuel.json. Ne supprime RIEN en local (décision séparée).
# Usage : offload_ai1.sh <étape> [<étape> …]   (destination lue dans l'environnement : VQ_SSH)
set -uo pipefail
export MSYS_NO_PATHCONV=1
SD=D:/dev/VORQALUX/work/lab/seance1-20261203
: "${VQ_SSH:?VQ_SSH (commande ssh complète) requis}"
REMOTE_BASE='vorqalux-lab/data/seance1-20261203'
for step in "$@"; do
  cap=$(ls -d "$SD/$step"/capture/s1_* 2> /dev/null | head -1)
  [ -n "$cap" ] || { echo "$step : pas de jeu"; continue; }
  set_name=$(basename "$cap")
  echo "== $step : $set_name, début $(date +%H:%M:%S)"
  $VQ_SSH "mkdir -p ~/$REMOTE_BASE/$step/$set_name" || { echo "   machine injoignable"; exit 3; }
  ok=1
  for f in luma.raw frames.jsonl meta.json stats.json; do
    [ -f "$cap/$f" ] || continue
    l=$(sha256sum "$cap/$f" | cut -c1-64)
    r=$($VQ_SSH "sha256sum ~/$REMOTE_BASE/$step/$set_name/$f 2>/dev/null | cut -c1-64" || true)
    if [ "$l" != "$r" ]; then
      $VQ_SSH "cat > ~/$REMOTE_BASE/$step/$set_name/$f.part && mv ~/$REMOTE_BASE/$step/$set_name/$f.part ~/$REMOTE_BASE/$step/$set_name/$f" < "$cap/$f"
      r=$($VQ_SSH "sha256sum ~/$REMOTE_BASE/$step/$set_name/$f | cut -c1-64")
    fi
    if [ "$l" = "$r" ]; then echo "   $f $l identique"; else echo "   $f DIFFÉRENT ($l / $r)"; ok=0; fi
    printf '%s %s %s\n' "$f" "$(stat -c %s "$cap/$f")" "$l" >> "$SD/$step/.offload_tmp"
  done
  for f in tx_log.jsonl run.json; do
    [ -f "$SD/$step/$f" ] && $VQ_SSH "cat > ~/$REMOTE_BASE/$step/$f" < "$SD/$step/$f"
  done
  if [ "$ok" = 1 ]; then
    { echo "{\"destination\": \"machine de calcul : ~/$REMOTE_BASE/$step/$set_name\", \"date\": \"$(date +%Y-%m-%dT%H:%M:%S)\", \"verifie_sha256\": true, \"fichiers\": ["
      sed 's/^\([^ ]*\) \([^ ]*\) \([^ ]*\)$/  {"nom": "\1", "octets": \2, "sha256": "\3"},/' "$SD/$step/.offload_tmp" | sed '$ s/,$//'
      echo "]}"; } > "$SD/$step/offload_manuel.json"
    echo "   $step : copié et vérifié, fin $(date +%H:%M:%S)"
  else
    echo "   $step : NON vérifié" >&2
  fi
  rm -f "$SD/$step/.offload_tmp"
done
