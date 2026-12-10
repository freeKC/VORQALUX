#!/usr/bin/env bash
# run_p.sh MASQUE JOURNAL commande... : lance la commande et pose, dès son apparition, l'affinité
# (masque hexadécimal) du processus nommé $PROC (défaut vq_fast_bench). Windows : sur ce PC
# hybride, le masque 5555 = un fil logique par cœur P (fils 0, 2, ..., 14), aucun cœur E.
mask=$1; log=$2; shift 2
"$@" > "$log" 2>&1 &
pid=$!
powershell -NoProfile -Command "for(\$i=0;\$i -lt 200;\$i++){ \$p=Get-Process ${PROC:-vq_fast_bench} -ErrorAction SilentlyContinue; if(\$p){ foreach(\$x in \$p){ \$x.ProcessorAffinity=[IntPtr]0x$mask }; 'affinite posee ' + (\$p | % { \$_.ProcessorAffinity }); break }; Start-Sleep -Milliseconds 20 }"
wait $pid; echo "code $?"
