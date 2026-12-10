#!/usr/bin/env bash
# Seuil de pureté 0,70 (DIAGNOSTIC, volet B de la séance H) : une NOUVELLE prise décodée par la même chaîne
# que c_prise.sh (troisième variante, <travail>/arc3 : mêmes sources, mêmes binaires), au seuil du produit
# (0,95, aucune variable) et au seuil 0,70 (VQ_DIAG_PURITY=0.70 SEULE : ni recalage, ni pondération).
# Usage : c_prise_purete.sh <nom> <dossier de capture> <fichier émis> [tx_log.jsonl]
#   avec tx_log : rejeu ff1-run au seuil 0,70 (charges fausses, identité au produit rejoué).
# Sorties : <travail>/arc3/prises_purete/<nom>/ : sans/ref/<nom>/ (0,95), sans/0.70/<nom>/ (0,70),
#   resume.csv et etats_en_baisse.csv (c_prise_resume.py de c_prise.sh, inchangé), ff1/0.70/<nom>/ et
#   ff1.csv (si tx_log), journal.txt.
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G). OPTIONS, FILS (défaut 4).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
B=$TRAVAIL/arc3; VQ=$B/target-vorqalux/release/vorqalux; LR=$B/target-labreplay/release/ff1-labreplay
N=$1; CAP=$2; F=$3; TX=${4:-}
P=$B/prises_purete/$N; mkdir -p "$P"; J=$P/journal.txt; T=${FILS:-4}
SHA=$(sha256sum "$F" | cut -d' ' -f1)
SANS=(-u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH
      -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_RULER_ARC -u VQ_DIAG_ARC_DUMP -u VQ_DIAG_RULER_PUR
      -u VQ_DIAG_PUR_SWEEP -u VQ_DIAG_RULER_PROFILE -u VQ_DIAG_RULER_PURG -u VQ_DIAG_GUARD_DUMP
      -u VQ_DIAG_SOUPLE -u VQ_DIAG_POIDS -u VQ_DIAG_POIDS_NORM -u VQ_DIAG_ECHELLE)
dec() {  # dec <seuil : ref | 0.70>, même appel que dec() de c_prise.sh pour la forme « sans »
  local s=$1 O=$P/sans/$1/$N; rm -rf "$O"; mkdir -p "$O"
  local EV=(); [ "$s" = ref ] || EV+=("VQ_DIAG_PURITY=$s")
  env "${SANS[@]}" RAYON_NUM_THREADS=$T "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
    "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads $T ${OPTIONS:-} \
    --out "$O/dec" --force > "$O/dec.log" 2>&1
  echo "fast-decode sans $s code $? $(tail -1 "$O/time.txt")" >> "$J"
  local G=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
  [ -n "$G" ] && sha256sum "$G" | cut -d' ' -f1 > "$O/sha_fichier.txt"
  rm -rf "$O/dec/store"
}
echo "DEBUT $N $(date -Is) fichier $SHA" >> "$J"
dec ref
dec 0.70
python3 -I "$B/scripts/c_prise_resume.py" "$P" "$N"
echo "resume code $?" >> "$J"
if [ -n "$TX" ]; then
  O=$P/ff1/0.70/$N; rm -rf "$O"; mkdir -p "$O"
  env "${SANS[@]}" RAYON_NUM_THREADS=$T VQ_DIAG_PURITY=0.70 /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
    "$LR" ff1-run --capture "$CAP" --file "$F" --txlog "$TX" --out "$O/run" --neighbor-eq --codes affiche \
    --fast-decode "$P/sans/0.70/$N/dec/rapport" > "$O/run.log" 2>&1
  echo "ff1-run 0.70 code $? $(tail -1 "$O/time.txt")" >> "$J"
  python3 -I -c 'import json, sys
v = json.load(open(sys.argv[1])); a = v["agreement"]; f = v.get("fast_decode", {})
print("prise,code,charges_fausses,blocs_reel_desaccord,blocs_coset_desaccord,fast_decode_identiques,compares,etats_incoherents")
print(",".join(str(x) for x in (sys.argv[2], v["exit_code"], a["product_wrong_payload"], a["real_block_diff"],
      a.get("coset_block_diff", ""), f.get("identical", ""), f.get("compared", ""), v.get("states_incoherent", ""))))' \
    "$O/run/verdict.json" "$N" > "$P/ff1.csv" 2>> "$J"
fi
echo "FIN $N $(date -Is)" >> "$J"
