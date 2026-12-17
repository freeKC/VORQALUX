#!/usr/bin/env bash
# Séance H, volet B (DIAGNOSTIC) : les trois commandes figées du registre, une prise à la fois, dans
# l'ordre filmé ; pour chaque prise, c_prise.sh, c_prise_purete.sh et r_prise.sh lancés ensemble, puis
# attente de leur fin avant la prise suivante. Aucun script figé n'est modifié (empreintes contrôlées).
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G), DONNEES (bruts, lecture seule).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"
export TRAVAIL
A=$TRAVAIL/arc3/scripts; R=$TRAVAIL/rangees/scripts_H; H=$TRAVAIL/hors_bruts/seanceH-20261210
F=$TRAVAIL/hors_bruts/seanceG-20261206/gC_512k.bin
J=$TRAVAIL/seanceH_B/journal.txt; mkdir -p "$TRAVAIL/seanceH_B"
ok() { [ "$(sha256sum "$1" | cut -d' ' -f1)" = "$2" ] || { echo "EMPREINTE FAUSSE $1" >> "$J"; exit 3; }; }
ok "$A/c_prise.sh" 9a1dc6bdbb658a9a28c1959f67aa061044ddb610d9fac17a90f1e80d92f77bd5
ok "$A/c_prise_purete.sh" 98dfee28248ff44614465adbfd05d11f12fed55db597d7e06394c42ee63521c1
ok "$A/c_prise_resume.py" 933f2023d25e1afc9118074093e15b69f3b1be5b9c54a19bb46485b23243f42c
ok "$R/r_prise.sh" 60b136b51835a94e5b7f1990e10d97e432396722d09e3c0e2de61d0e773c2afc
ok "$F" f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0
echo "DEBUT $(date -Is)" >> "$J"
for p in HB-E5-1 HB-E5p-1 HB-E5p-2 HB-E5-2; do
  C=$(ls -d "$DONNEES"/seanceH-20261210/$p/capture/s1_${p}_*); X=$H/$p/tx_log.jsonl
  echo "PRISE $p $(date -Is)" >> "$J"
  FILS=2 bash "$A/c_prise.sh" "$p" "$C" "$F" ref > "$TRAVAIL/seanceH_B/c_$p.out" 2>&1 &
  FILS=2 bash "$A/c_prise_purete.sh" "$p" "$C" "$F" "$X" > "$TRAVAIL/seanceH_B/p_$p.out" 2>&1 &
  FILS=4 bash "$R/r_prise.sh" "$p" "$C" "$F" "$X" ref 0.80 0.70 > "$TRAVAIL/seanceH_B/r_$p.out" 2>&1 &
  wait
  echo "PRISE_FINIE $p $(date -Is)" >> "$J"
done
echo "FIN $(date -Is)" >> "$J"
