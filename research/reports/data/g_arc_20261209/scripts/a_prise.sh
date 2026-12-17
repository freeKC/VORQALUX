#!/usr/bin/env bash
# REC-G-14 (DIAGNOSTIC) : une NOUVELLE prise décodée avec et sans la variante « arc », en une commande.
# Usage : a_prise.sh <nom> <dossier de capture> <fichier émis> [seuils, défaut : ref ; ex. ref 0.70]
# Pour chaque seuil : fast-decode --neighbor-eq sans variante, puis avec VQ_DIAG_RULER_ARC (vidage de
# l'arc par image) ; enfin a_prise_resume.py. Sorties : <travail>/arc/prises/<nom>/ (sans/, arc/,
# resume.csv, etats_en_baisse.csv, journal.txt).
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G). OPTIONS (options ajoutées, par exemple
#   --experimental-codes), FILS (défaut 4).
set -u
: "${TRAVAIL:?définir TRAVAIL}"
A=$TRAVAIL/arc; VQ=$A/target-vorqalux/release/vorqalux
N=$1; CAP=$2; F=$3; shift 3; SEUILS=${*:-ref}
P=$A/prises/$N; mkdir -p "$P"; J=$P/journal.txt; T=${FILS:-4}
SHA=$(sha256sum "$F" | cut -d' ' -f1)
SANS=(-u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH
      -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_RULER_ARC -u VQ_DIAG_ARC_DUMP)
echo "DEBUT $N $(date -Is) fichier $SHA" >> "$J"
for s in $SEUILS; do
  for v in sans arc; do
    O=$P/$v/$s/$N; rm -rf "$O"; mkdir -p "$O"
    EV=(); [ "$s" = ref ] || EV+=("VQ_DIAG_PURITY=$s")
    [ $v = arc ] && EV+=("VQ_DIAG_RULER_ARC=1" "VQ_DIAG_ARC_DUMP=$O/arc.csv")
    env "${SANS[@]}" RAYON_NUM_THREADS=$T "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
      "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads $T ${OPTIONS:-} \
      --out "$O/dec" --force > "$O/dec.log" 2>&1
    echo "fast-decode $v $s code $? $(tail -1 "$O/time.txt")" >> "$J"
    G=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
    [ -n "$G" ] && sha256sum "$G" | cut -d' ' -f1 > "$O/sha_fichier.txt"
    rm -rf "$O/dec/store"; [ -f "$O/arc.csv" ] && gzip -f "$O/arc.csv"
  done
done
python3 -I "$A/scripts/a_prise_resume.py" "$P" "$N"
echo "FIN $N $(date -Is) resume code $?" >> "$J"
