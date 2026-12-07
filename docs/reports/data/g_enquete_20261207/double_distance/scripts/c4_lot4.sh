#!/usr/bin/env bash
# Lot 4 : recalage horizontal des règles (VQ_DIAG_RULER_SEARCH=1), pureté du verdict (0,95).
D=$TRAVAIL/double_distance; S=$D/scripts/c1_diag.sh
$S recherche GC-E5 VQ_DIAG_RULER_SEARCH=1
$S recherche GC-E5p VQ_DIAG_RULER_SEARCH=1
$S temoin2 GC-E5
echo FIN4 >> $D/c1/c1.done
