#!/usr/bin/env bash
# File d'attente des rejeux de diagnostic, l'un après l'autre (4 fils chacun).
C=$TRAVAIL/coset
R=$C/scripts/rejouer_diag.sh
GC=E20261206-223329-GC; GA=E20261206-231249-GA
for job in "$@"; do
  set -- $job
  case $1 in GC-*) EM=$GC; F=gC_512k.bin;; GA-*) EM=$GA; F=gA_12m.bin;; esac
  bash $R $EM $1 $F $2 $3
done
echo fini > $C/journaux/file_$(date +%H%M%S).fini
