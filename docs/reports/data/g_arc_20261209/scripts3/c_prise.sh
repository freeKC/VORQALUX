#!/usr/bin/env bash
# Troisième variante (DIAGNOSTIC) : une NOUVELLE prise décodée sans recalage et avec chaque recalage de la
# lecture des règles, en une commande (écrit après le figeage, hors comparaisons).
# Usage : c_prise.sh <nom> <dossier de capture> <fichier émis> [seuils, défaut : ref ; ex. ref 0.70]
# Formes : sans ; amplitude (arc d'amplitude, VQ_DIAG_RULER_ARC) ; image (décalage constant par image,
# VQ_DIAG_RULER_SEARCH) ; pur (estimation par image fondée sur la pureté, VQ_DIAG_RULER_PUR) ; purg (forme (ii) gardée, VQ_DIAG_RULER_PURG). Avec
# ORACLE=1 : balayage de pureté puis profil ORACLE fixé a posteriori (plafond approché, pas une méthode).
# Sorties : <travail>/arc3/prises/<nom>/ (<forme>/<seuil>/<nom>/, resume.csv, etats_en_baisse.csv,
# profils_oracle.txt, journal.txt).
# Variables OBLIGATOIRES : TRAVAIL (dossier de l'enquête G). OPTIONS, FILS (défaut 4), ORACLE.
set -u
: "${TRAVAIL:?définir TRAVAIL}"
B=$TRAVAIL/arc3; VQ=$B/target-vorqalux/release/vorqalux
N=$1; CAP=$2; F=$3; shift 3; SEUILS=${*:-ref}
P=$B/prises/$N; mkdir -p "$P"; J=$P/journal.txt; T=${FILS:-4}
SHA=$(sha256sum "$F" | cut -d' ' -f1)
SANS=(-u VQ_DIAG_PURITY -u VQ_DIAG_DUMP -u VQ_DIAG_ROWS -u VQ_DIAG_ROWS_EVERY -u VQ_DIAG_AMIN -u VQ_DIAG_RULER_SEARCH
      -u VQ_DIAG_RANGEES -u VQ_DIAG_RANGEES_ERR -u VQ_DIAG_RULER_ARC -u VQ_DIAG_ARC_DUMP -u VQ_DIAG_RULER_PUR
      -u VQ_DIAG_PUR_SWEEP -u VQ_DIAG_RULER_PROFILE -u VQ_DIAG_RULER_PURG -u VQ_DIAG_GUARD_DUMP)
dec() {  # dec <forme> <seuil> [variables...]
  local v=$1 s=$2; shift 2
  local O=$P/$v/$s/$N; rm -rf "$O"; mkdir -p "$O"
  local EV=("$@"); [ "$s" = ref ] || EV+=("VQ_DIAG_PURITY=$s")
  env "${SANS[@]}" RAYON_NUM_THREADS=$T "${EV[@]}" /usr/bin/time -f "%e_s_%M_Kio" -o "$O/time.txt" \
    "$VQ" fast-decode --capture "$CAP" --expect-sha256 "$SHA" --neighbor-eq --threads $T ${OPTIONS:-} \
    --out "$O/dec" --force > "$O/dec.log" 2>&1
  echo "fast-decode $v $s code $? $(tail -1 "$O/time.txt")" >> "$J"
  local G=$(ls "$O"/dec/store/sessions/*/final/* 2>/dev/null | head -1)
  [ -n "$G" ] && sha256sum "$G" | cut -d' ' -f1 > "$O/sha_fichier.txt"
  rm -rf "$O/dec/store"; for f in sweep.csv arc.csv garde.csv; do [ -f "$O/$f" ] && gzip -f "$O/$f"; done
}
echo "DEBUT $N $(date -Is) fichier $SHA" >> "$J"
if [ "${ORACLE:-0}" = 1 ]; then
  dec balayage ref "VQ_DIAG_PUR_SWEEP=$P/balayage/ref/$N/sweep.csv"
  python3 -I "$B/scripts/b_oracle.py" "$P/balayage/ref" /dev/null "$P/oracle_profil" 2>> "$J"
fi
for s in $SEUILS; do
  dec sans "$s"
  dec amplitude "$s" VQ_DIAG_RULER_ARC=1 "VQ_DIAG_ARC_DUMP=$P/amplitude/$s/$N/arc.csv"
  dec image "$s" VQ_DIAG_RULER_SEARCH=1
  dec pur "$s" VQ_DIAG_RULER_PUR=1 "VQ_DIAG_ARC_DUMP=$P/pur/$s/$N/arc.csv"
  dec purg "$s" VQ_DIAG_RULER_PURG=1 "VQ_DIAG_GUARD_DUMP=$P/purg/$s/$N/garde.csv" "VQ_DIAG_ARC_DUMP=$P/purg/$s/$N/arc.csv"
  if [ "${ORACLE:-0}" = 1 ] && [ -f "$P/oracle_profil/profils_oracle.txt" ]; then
    dec oracle "$s" "VQ_DIAG_RULER_PROFILE=$(awk -v p="$N" '$1 == p {print $2}' "$P/oracle_profil/profils_oracle.txt")"
  fi
done
python3 -I "$B/scripts/c_prise_resume.py" "$P" "$N"
echo "FIN $N $(date -Is) resume code $?" >> "$J"
