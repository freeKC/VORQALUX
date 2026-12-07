#!/usr/bin/env bash
R=$TRAVAIL/relecture_coset
bash $R/scripts/rejouer.sh E20261206-223329-GC GC-E2 gC_512k.bin brut
bash $R/scripts/rejouer.sh E20261206-223329-GC GC-E3 gC_512k.bin eq
echo fini > $R/journaux/file.fini
