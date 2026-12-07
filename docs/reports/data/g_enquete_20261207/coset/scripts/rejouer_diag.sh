#!/usr/bin/env bash
# Rejoue ff1-run avec le binaire DE DIAGNOSTIC (hors gel), 4 fils, sur une prise, dans
# coset/rejeu/<prise>/<variante>. Variantes :
#   trace : rejeu en coset d'origine (mot nul) + trace des blocs du code affiché (VQ_TRACE_DIR) ;
#   cible : rejeu en coset du code affiché vers le mot émis (VQ_COSET_CIBLE=emis), sans trace.
# Usage : rejouer_diag.sh <émission> <prise> <fichier émis> <eq|brut> <trace|cible>
# Témoin : <sortie>.fini (code de retour, durée, pic mémoire).
set -u
C=$TRAVAIL/coset
W=$TRAVAIL
S=$W/hors_bruts/seanceG-20261206
EM=$1; P=$2; FIC=$3; EQ=$4; VAR=$5
CAP=$(ls -d $DONNEES/$P/capture/s1_${P}_*)
LR=$C/target-diag/release/ff1-labreplay
export RAYON_NUM_THREADS=4
OUT=$C/rejeu/$P/${EQ}_${VAR}
rm -rf $OUT; mkdir -p $C/rejeu/$P
if [ "$EQ" = eq ]; then
  OPTS="--neighbor-eq --codes affiche --fast-decode $S/analyse/$EM/rx/$P/dec_eq/rapport"
else
  OPTS="--codes affiche"
fi
unset VQ_TRACE_DIR VQ_COSET_CIBLE
if [ "$VAR" = trace ]; then export VQ_TRACE_DIR=$OUT.trace; rm -rf $OUT.trace; fi
if [ "$VAR" = cible ]; then export VQ_COSET_CIBLE=emis; fi
/usr/bin/time -f "%e_s_%M_Kio" -o $OUT.time $LR ff1-run --capture "$CAP" --file "$S/$FIC" \
  --txlog "$S/$P/tx_log.jsonl" --out $OUT $OPTS > $OUT.log 2>&1
rc=$?
echo "$P $EQ $VAR : code $rc ; $(cat $OUT.time)" > $OUT.fini
