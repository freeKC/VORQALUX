#!/usr/bin/env bash
D=$TRAVAIL/double_distance; S=$D/scripts/c1_diag.sh
$S temoin GC-E5
$S temoin GC-E5p
$S temoin GC-E4
$S purete090 GC-E5 VQ_DIAG_PURITY=0.90
$S purete080 GC-E5 VQ_DIAG_PURITY=0.80
$S purete070 GC-E5 VQ_DIAG_PURITY=0.70
$S purete080 GC-E5p VQ_DIAG_PURITY=0.80
echo FIN >> $D/c1/c1.done
