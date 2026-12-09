#!/usr/bin/env bash
# Seconde variante (DIAGNOSTIC) : contrôles, balayage de pureté, profils ORACLE, décodages, résumé.
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G), DONNEES (bruts, lecture seule),
#   FICHIERS (fichiers émis des séances B et C0).
set -u
: "${TRAVAIL:?définir TRAVAIL}"; : "${DONNEES:?définir DONNEES}"; : "${FICHIERS:?définir FICHIERS}"
export TRAVAIL
B=$TRAVAIL/arc2; H=$TRAVAIL/hors_bruts/seanceG-20261206; X=$B/scripts
SG=f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0; SA=fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287
cap() { case $1 in F-r3) ls -d $DONNEES/seanceB-20261204/F-r3/s1_F-r3_* ;; *) ls -d $DONNEES/seanceG-20261206/$1/capture/s1_${1}_* ;; esac; }
sha() { case $1 in GA-*) echo $SA ;; *) echo $SG ;; esac; }
mkdir -p "$B/journal"; J=$B/journal/journal.txt; echo "DEBUT $(date -Is)" >> "$J"
# 1. Identité sans variable (fast-decode GC-E5p ; ff1-run F-r3 en tâche de fond).
"$X/b_decode.sh" sans ref GC-E5p "$(cap GC-E5p)" $SG
O=$B/identite/ff1run/F-r3; rm -rf "$O"; mkdir -p "$O"
( env -u VQ_DIAG_PURITY -u VQ_DIAG_RULER_SEARCH -u VQ_DIAG_RULER_ARC -u VQ_DIAG_RULER_PUR -u VQ_DIAG_PUR_SWEEP \
    -u VQ_DIAG_RULER_PROFILE -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_ARC_DUMP -u VQ_DIAG_DUMP RAYON_NUM_THREADS=2 \
    "$B/target-labreplay/release/ff1-labreplay" ff1-run --capture "$(cap F-r3)" --file "$FICHIERS/f30m.bin" \
    --txlog "$DONNEES/seanceB-20261204/F-r3/tx_log.jsonl" --out "$O/run" --neighbor-eq --codes affiche \
    --fast-decode "$TRAVAIL/purete/runs/ref/F-r3/dec/rapport" > "$O/run.log" 2>&1
  echo "ff1-run identite F-r3 code $?" >> "$J" ) &
# 2. Balayage de pureté (lecture du produit, vidage).
L=$B/journal/jobs_balayage.txt; : > "$L"
for p in GC-E5 GC-E5p GC-E3 GA-E3 GC-E4; do echo "balayage ref $p $(cap $p) $(sha $p)" >> "$L"; done
xargs -P 3 -L 1 "$X/b_decode.sh" < "$L"
echo "BALAYAGE_FINI $(date -Is)" >> "$J"
# 3. Profils ORACLE (règle figée dans b_oracle.py).
python3 -I "$X/b_oracle.py" "$B/runs_b/balayage/ref" "$TRAVAIL/arc/resume/arc_profils.csv" "$B/resume_b"
echo "ORACLE code $?" >> "$J"
prof() { awk -v p="$1" '$1 == p {print $2}' "$B/resume_b/profils_oracle.txt"; }
# 4. Décodages : GC-E5, GC-E5p, GC-E3, GA-E3 ; oracle et pur aux seuils 0,95 et 0,70 ; puis décalage
#    constant par image (comparaison), dans cet ordre de priorité.
L=$B/journal/jobs.txt; : > "$L"
for p in GC-E5 GC-E5p GC-E3 GA-E3; do for s in ref 0.70; do
  echo "oracle $s $p $(cap $p) $(sha $p) $(prof $p)" >> "$L"; echo "pur $s $p $(cap $p) $(sha $p)" >> "$L"; done; done
for p in GC-E5 GC-E5p GC-E3 GA-E3; do for s in ref 0.70; do echo "image $s $p $(cap $p) $(sha $p)" >> "$L"; done; done
xargs -P 3 -L 1 "$X/b_decode.sh" < "$L"
wait
echo "DECODAGES_FINIS $(date -Is)" >> "$J"
python3 -I "$X/b_resume.py" "$TRAVAIL" "$B/resume_b"
echo "FIN resume code $? $(date -Is)" >> "$J"
