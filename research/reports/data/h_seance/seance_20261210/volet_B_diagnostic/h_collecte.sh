#!/usr/bin/env bash
# Séance H, volet B (DIAGNOSTIC) : rassemble les sorties compactes des trois commandes figées, par prise,
# dans <travail>/seanceH_B/compact/<prise>/, chemins de machine masqués (« <travail> », « <donnees> »),
# et applique k_incoh.py aux rejeux ff1-run (chaîne de diagnostic) et aux rejeux de G sur GC-E5 et GC-E5p.
# Variables OBLIGATOIRES : TRAVAIL, DONNEES.
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"
B=$TRAVAIL/seanceH_B; C=$B/compact; rm -rf "$C"; mkdir -p "$C"
m() { sed -e "s#$TRAVAIL#<travail>#g" -e "s#$DONNEES#<donnees>#g" -e "s#$HOME#~#g" "$1" > "$2"; }
ARGS=()
for p in HB-E5-1 HB-E5p-1 HB-E5p-2 HB-E5-2; do
  D=$C/$p; mkdir -p "$D/c_prise" "$D/c_prise_purete" "$D/r_prise"
  A=$TRAVAIL/arc3/prises/$p
  for f in resume.csv etats_en_baisse.csv journal.txt; do [ -f "$A/$f" ] && m "$A/$f" "$D/c_prise/$f"; done
  Q=$TRAVAIL/arc3/prises_purete/$p
  for f in resume.csv etats_en_baisse.csv ff1.csv journal.txt; do [ -f "$Q/$f" ] && m "$Q/$f" "$D/c_prise_purete/$f"; done
  for f in verdict.json summary.txt; do [ -f "$Q/ff1/0.70/$p/run/$f" ] && m "$Q/ff1/0.70/$p/run/$f" "$D/c_prise_purete/ff1_$f"; done
  ARGS+=("purete070_$p=$Q/ff1/0.70/$p/run")
  R=$TRAVAIL/rangees/prises/$p
  [ -f "$R/journal.txt" ] && m "$R/journal.txt" "$D/r_prise/journal.txt"
  for f in "$R"/resume/*; do [ -f "$f" ] && m "$f" "$D/r_prise/$(basename "$f")"; done
  for s in ref 0.80 0.70; do
    for f in verdict.json summary.txt; do [ -f "$R/runs/$s/$p/run/$f" ] && m "$R/runs/$s/$p/run/$f" "$D/r_prise/ff1_${s}_$f"; done
    ARGS+=("rangees_${s}_$p=$R/runs/$s/$p/run")
  done
done
ARGS+=("G_rangees_ref_GC-E5=$TRAVAIL/rangees/runs/ref/GC-E5/run" "G_rangees_ref_GC-E5p=$TRAVAIL/rangees/runs/ref/GC-E5p/run")
python3 -I "$B/k_incoh.py" "$C/incoherents_chaine_diagnostic.csv" "${ARGS[@]}"
echo "collecte code $? $(date -Is)" >> "$B/journal.txt"
