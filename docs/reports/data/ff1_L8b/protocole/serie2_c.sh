#!/usr/bin/env bash
# Série de mesures de durée (protocole de politesse) : attend l'absence de CALCUL_LOURD_B (20 min
# au plus), pose MESURE_EN_COURS_A, exécute chaque ligne du plan (arguments d'essai.sh), retire le
# drapeau (aussi en cas d'erreur ou d'interruption). Session verrouillée (LogonUI) avant un
# essai : le drapeau est retiré et la série attend le déverrouillage (aucune mesure session
# verrouillée), puis reprend le protocole. Fichier drapeau STOP_SERIE_A dans le dossier de
# travail : arrêt propre avant l'essai suivant.
# Usage : serie2.sh PLAN RESULTATS_CSV
set -u
plan="$1" res="$2"
wf=D:/dev/VORQALUX/work/wf
proto=D:/dev/VORQALUX/work/ff1/L8b/corrections/proto
attendre_b() {
  local n=0
  until [ ! -e "$wf/CALCUL_LOURD_B" ]; do
    sleep 20; n=$((n + 20))
    if [ $n -ge 1200 ]; then echo "ATTENTION : CALCUL_LOURD_B toujours présent après 20 min, mesure quand même"; break; fi
  done
  [ $n -gt 0 ] && echo "attente de CALCUL_LOURD_B : ${n} s"
  return 0
}
trap 'rm -f "$wf/MESURE_EN_COURS_A"' EXIT INT TERM
attendre_b
touch "$wf/MESURE_EN_COURS_A"
echo "début $(date +%H:%M:%S) ; LogonUI : $(tasklist 2>/dev/null | grep -ci logonui)"
while read -r lab exe speed ff rest; do
  case "$lab" in ''|'#'*) continue ;; esac
  [ -e D:/dev/VORQALUX/work/ff1/L8b/corrections/STOP_SERIE_A ] && { echo "arrêt demandé avant $lab"; break; }
  if [ "$(tasklist 2>/dev/null | grep -ci logonui)" != "0" ]; then
    rm -f "$wf/MESURE_EN_COURS_A"
    echo "session verrouillée à $(date +%H:%M:%S) : attente du déverrouillage"
    while [ "$(tasklist 2>/dev/null | grep -ci logonui)" != "0" ]; do sleep 30; done
    echo "déverrouillée à $(date +%H:%M:%S)"
    attendre_b
    touch "$wf/MESURE_EN_COURS_A"
  fi
  if [ -e "$wf/CALCUL_LOURD_B" ]; then
    echo "CALCUL_LOURD_B apparu avant $lab : attente"
    rm -f "$wf/MESURE_EN_COURS_A"
    attendre_b
    touch "$wf/MESURE_EN_COURS_A"
  fi
  # shellcheck disable=SC2086
  bash "$proto/essai.sh" "$lab" "$exe" "$speed" "$ff" "$res" $rest < /dev/null
done < "$plan"
echo "fin $(date +%H:%M:%S)"
