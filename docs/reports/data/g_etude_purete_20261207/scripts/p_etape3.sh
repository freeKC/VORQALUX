#!/usr/bin/env bash
# Étude de pureté, étape 3 (DIAGNOSTIC) : ff1-run --neighbor-eq au seuil de référence (contrôle),
# 0,80 et 0,70 sur GC-E1, GC-E3 et F-r3 ; plus le binaire NON rustiné de la préparation sur GA-E3
# (pour séparer la rustine d'un écart de plateforme dans le contrôle de GA-E3).
set -u
# Variables à définir : TRAVAIL (<travail>), DONNEES (<données>), CHAINE (chaîne Rust), FICHIERS (fichiers émis).
W=$TRAVAIL; P=$W/purete; B=$DONNEES; H=$W/hors_bruts/seanceG-20261206
F30=$FICHIERS/f30m.bin   # fichier émis de F-r3 (SHA-256 contrôlé = run.json)
mkdir -p "$P/ff1run"; J=$P/ff1run/jobs.txt; : > "$J"
for s in ref 0.80 0.70; do
  for p in GC-E1 GC-E3; do echo "$s $p $(ls -d $B/seanceG-20261206/$p/capture/s1_${p}_*) $H/gC_512k.bin $H/$p/tx_log.jsonl" >> "$J"; done
  echo "$s F-r3 $(ls -d $B/seanceB-20261204/F-r3/s1_F-r3_*) $F30 $B/seanceB-20261204/F-r3/tx_log.jsonl" >> "$J"
done
xargs -P 2 -L 1 "$P/scripts/p_ff1run.sh" < "$J"
# Binaire non rustiné (préparation), GA-E3, mêmes options que p_decode.sh.
O=$P/nonrustine/GA-E3; mkdir -p "$O"
env -u VQ_DIAG_PURITY RAYON_NUM_THREADS=8 /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
  "$W/target/release/vorqalux" fast-decode --capture "$(ls -d $B/seanceG-20261206/GA-E3/capture/s1_GA-E3_*)" \
  --expect-sha256 fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287 --neighbor-eq --threads 4 --out "$O/dec" --force > "$O/dec.log" 2>&1
echo "nonrustine GA-E3 code $?" >> "$P/ff1run/journal.txt"
(cd "$O/dec/rapport" && sha256sum codes.csv types.csv progression.csv) > "$O/sha_rapport.txt"
rm -rf "$O/dec/store"
echo FIN >> "$P/ff1run/journal.txt"
