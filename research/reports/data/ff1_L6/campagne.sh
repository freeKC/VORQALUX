#!/usr/bin/env bash
# Campagne pleine résolution du lot L6 (SIMULATION, caméra synthétique vq-sim, machine chargée).
# Un réglage à la fois : jeu écrit (≤ 4,2 Go), décodé, pièces copiées, jeu supprimé aussitôt.
# Chemins des rm écrits en LITTÉRAL.
set -u
B=/d/dev/VORQALUX/.target/main/release/vorqalux.exe
C=/d/dev/VORQALUX/work/ff1/L46/L6/camp
mkdir -p $C
charge() { powershell -NoProfile -Command "(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average" 2>/dev/null | tr -d '\r'; }

run_one() {
  local name=$1; shift
  local d=$C/$name
  mkdir -p $d
  local free
  free=$(df -k /d | tail -1 | awk '{print $4}')
  echo "[$(date +%T)] $name : $((free/1024/1024)) Go libres, charge $(charge) %" | tee -a $C/journal.txt
  if [ "$free" -lt 6291456 ]; then echo "ARRÊT : moins de 6 Go libres" | tee -a $C/journal.txt; return 1; fi
  "$B" fast-synth --capture $d/cap --sensor 3840x2160 "$@" --json > $d/synth_report.json 2> $d/synth.err
  echo "[$(date +%T)] $name : synth $? ; charge $(charge) %" | tee -a $C/journal.txt
  "$B" fast-decode --capture $d/cap --out $d/dec --progress-every 50 > $d/decode.txt 2>&1
  echo "[$(date +%T)] $name : decode $? ; charge $(charge) %" | tee -a $C/journal.txt
  "$B" fast-decode --capture $d/cap --out $d/dec_t2 --threads 2 --frames 0..120 --progress-every 0 > $d/decode_t2.txt 2>&1
  echo "[$(date +%T)] $name : decode 2 fils $? ; charge $(charge) %" | tee -a $C/journal.txt
  for f in meta.json frames.jsonl txlog.csv truth_sim.jsonl synth.json synth_channel.json; do cp $d/cap/$f $d/ 2>/dev/null; done
  du -sh $d/cap >> $C/journal.txt
}

run_one S --size 8Mio --code 0 --hold 8 --initial-counter 3000000000 --seed 11
rm -rf /d/dev/VORQALUX/work/ff1/L46/L6/camp/S/cap /d/dev/VORQALUX/work/ff1/L46/L6/camp/S/dec/store /d/dev/VORQALUX/work/ff1/L46/L6/camp/S/dec_t2/store
run_one R --size 11Mio --code 1 --hold 8 --initial-counter 3100000000 --seed 12
rm -rf /d/dev/VORQALUX/work/ff1/L46/L6/camp/R/cap /d/dev/VORQALUX/work/ff1/L46/L6/camp/R/dec/store /d/dev/VORQALUX/work/ff1/L46/L6/camp/R/dec_t2/store
run_one T --size 15Mio --code 3 --hold 8 --initial-counter 3200000000 --seed 13
rm -rf /d/dev/VORQALUX/work/ff1/L46/L6/camp/T/cap /d/dev/VORQALUX/work/ff1/L46/L6/camp/T/dec/store /d/dev/VORQALUX/work/ff1/L46/L6/camp/T/dec_t2/store
run_one R6 --size 15Mio --code 1 --hold 6 --initial-counter 3300000000 --seed 14
rm -rf /d/dev/VORQALUX/work/ff1/L46/L6/camp/R6/cap /d/dev/VORQALUX/work/ff1/L46/L6/camp/R6/dec/store /d/dev/VORQALUX/work/ff1/L46/L6/camp/R6/dec_t2/store
echo "[$(date +%T)] fin ; $(df -h /d | tail -1)" | tee -a $C/journal.txt
