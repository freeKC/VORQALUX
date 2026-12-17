#!/usr/bin/env bash
W=$TRAVAIL
SHA=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0
for P in GC-E1 GC-E3; do $W/scripts/rejouer_prise.sh E20261206-223329-GC $P $SHA gC_512k.bin; done
echo fini > $W/journaux/rejeu_GC.fini
