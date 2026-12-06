#!/usr/bin/env bash
# Série de mesures de durée (protocole de politesse) : attend l'absence de CALCUL_LOURD_B (20 min
# au plus), pose MESURE_EN_COURS_A, exécute chaque ligne du plan (arguments d'essai.sh), retire le
# drapeau (aussi en cas d'erreur ou d'interruption).
# Usage : serie.sh PLAN RESULTATS_CSV
set -u
plan="$1" res="$2"
wf=D:/dev/VORQALUX/work/wf
proto=D:/dev/VORQALUX/work/ff1/L8b/proto
n=0
until [ ! -e "$wf/CALCUL_LOURD_B" ]; do
  sleep 20; n=$((n + 20))
  if [ $n -ge 1200 ]; then echo "ATTENTION : CALCUL_LOURD_B toujours présent après 20 min, mesure quand même"; break; fi
done
[ $n -gt 0 ] && echo "attente de CALCUL_LOURD_B : ${n} s"
trap 'rm -f "$wf/MESURE_EN_COURS_A"' EXIT INT TERM
touch "$wf/MESURE_EN_COURS_A"
echo "début $(date +%H:%M:%S) ; LogonUI : $(tasklist 2>/dev/null | grep -ci logonui)"
while read -r lab exe speed ff rest; do
  case "$lab" in ''|'#'*) continue ;; esac
  # shellcheck disable=SC2086
  bash "$proto/essai.sh" "$lab" "$exe" "$speed" "$ff" "$res" $rest
done < "$plan"
echo "fin $(date +%H:%M:%S)"
