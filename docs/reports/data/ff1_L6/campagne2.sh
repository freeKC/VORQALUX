#!/usr/bin/env bash
# Lot L6, complément : réglage T avec 10 % d'images perdues (SIMULATION), puis lecture en flux du
# jeu RÉEL A-r1 du soir (7,2 Go, trame lab-frame v2, pas de FF1 : REJEU, « rien reçu » attendu ;
# lecture seule). Chemins des rm en LITTÉRAL.
set -u
B=/d/dev/VORQALUX/.target/main/release/vorqalux.exe
C=/d/dev/VORQALUX/work/ff1/L46/L6/camp
d=$C/Tdrop
mkdir -p $d
echo "[$(date +%T)] Tdrop : $(df -h /d | tail -1)" | tee -a $C/journal.txt
"$B" fast-synth --capture $d/cap --sensor 3840x2160 --size 15Mio --code 3 --hold 8 --drop 0.10 --seconds 16 --initial-counter 3400000000 --seed 15 --json > $d/synth_report.json 2> $d/synth.err
echo "[$(date +%T)] Tdrop : synth $?" | tee -a $C/journal.txt
"$B" fast-decode --capture $d/cap --out $d/dec --progress-every 50 > $d/decode.txt 2>&1
echo "[$(date +%T)] Tdrop : decode $?" | tee -a $C/journal.txt
for f in meta.json frames.jsonl txlog.csv truth_sim.jsonl synth.json synth_channel.json; do cp $d/cap/$f $d/ 2>/dev/null; done
rm -rf /d/dev/VORQALUX/work/ff1/L46/L6/camp/Tdrop/cap /d/dev/VORQALUX/work/ff1/L46/L6/camp/Tdrop/dec/store
r=/d/dev/VORQALUX/work/ff1/L46/L6/reel_soir_complet
"$B" fast-decode --capture /d/dev/VORQALUX/work/lab/soir-20261203/A-r1/capture/s1_A-r1_174902 --out $r --progress-every 100 > $r.txt 2>&1
echo "[$(date +%T)] reel soir complet : $?" | tee -a $C/journal.txt
echo "[$(date +%T)] fin2 ; $(df -h /d | tail -1)" | tee -a $C/journal.txt
