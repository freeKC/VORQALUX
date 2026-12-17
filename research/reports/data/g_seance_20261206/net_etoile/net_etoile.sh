#!/usr/bin/env bash
# NET*(E1) : ff1-run --codes tous (registre_G.json -> decodage.net_etoile_E1), binaire gelé, un à la fois.
S=<séance>
W=<travail>/net
LR=$S/bin/ff1-labreplay.exe
date > $W/GC-E1.debut
"$LR" ff1-run --capture $S/GC-E1/capture/s1_GC-E1_223942 --file $S/gC_512k.bin --txlog $S/GC-E1/tx_log.jsonl --out $W/GC-E1 --codes tous > $W/GC-E1.log 2>&1
echo "code $?" > $W/GC-E1.fin; date >> $W/GC-E1.fin
date > $W/GA-E1.debut
"$LR" ff1-run --capture $S/GA-E1/capture/s1_GA-E1_231633 --file $S/gA_12m.bin --txlog $S/GA-E1/tx_log.jsonl --out $W/GA-E1 --codes tous > $W/GA-E1.log 2>&1
echo "code $?" > $W/GA-E1.fin; date >> $W/GA-E1.fin
echo fini > $W/tout.fin
