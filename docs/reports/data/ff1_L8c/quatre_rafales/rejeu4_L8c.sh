#!/bin/sh
# Lot L8c : rejeu en coset (ff1-labreplay ff1-edge) des quatre rafales de la séance B avec
# l'égaliseur à voisinage du PRODUIT (variante isi-produit+produit), comparé au prototype
# (isi-aveugle+produit, recalculé sur la même piste et comparé au bit près : produit_prototype.csv)
# et à l'étalonnage du produit seul (produit). Codes 3 à 6. Recherche de décalage coupée
# (--shift-every 0) : sans effet sur ces variantes, elle ne sert qu'aux variantes « recale ».
# Variantes moins chères du produit mesurées en plus (gain) : application en f32
# (isi-produit:f32+produit) et apprentissage un état sur deux (isi-produit:k2+produit).
# Facultatif : fast-decode --neighbor-eq hors ligne de chaque rafale (fichier reconstruit,
# SHA-256 contrôlé contre le fichier émis par --expect-sha256, blocs perdus au code affiché) si
# le binaire vorqalux est donné.
#
# Usage : rejeu4_L8c.sh FF1_LABREPLAY DOSSIER_CAPTURES DOSSIER_FICHIERS [SORTIE] [VORQALUX]
#   FF1_LABREPLAY     binaire ff1-labreplay compilé sur l'arbre du lot L8c (crates/fast/labreplay,
#                     Cargo.lock du labo : voir crates/fast/src/lib.rs)
#   DOSSIER_CAPTURES  dossier de la séance B : F-rN/tx_log.jsonl et le jeu de capture
#                     F-rN/<jeu> ou F-rN/capture/<jeu>
#   DOSSIER_FICHIERS  fichiers émis : f24m.bin (F-r1), f30m.bin (F-r2 à F-r4)
#   SORTIE            dossier de sortie (défaut : ./rejeu_L8c) ; un sous-dossier par rafale
#   VORQALUX          binaire vorqalux (facultatif) : fast-decode --neighbor-eq en plus
# Fils : RAYON_NUM_THREADS (défaut 8). Aucun accès réseau ; lecture seule des captures.
# Code de sortie : 0 si tout a réussi ; 1 si un jeu manque ou si ff1-labreplay ou fast-decode a
# rendu un code non nul (code de l'outil relevé AVANT le filtrage de sa sortie).
set -u
[ $# -ge 3 ] || { sed -n 2,23p "$0"; exit 64; }
LR=$1
D=$2
F=$3
OUT=${4:-./rejeu_L8c}
VQ=${5:-}
: "${RAYON_NUM_THREADS:=8}"
export RAYON_NUM_THREADS
V=produit,isi-aveugle+produit,isi-produit+produit,isi-produit:f32+produit,isi-produit:k2+produit
mkdir -p "$OUT" || exit 1
jeu() { # rafale jeu → chemin du jeu
  if [ -d "$D/$1/$2" ]; then echo "$D/$1/$2"; else echo "$D/$1/capture/$2"; fi
}
rc_all=0
run() { # rafale jeu fichier
  cap=$(jeu "$1" "$2")
  [ -f "$cap/meta.json" ] || { echo "$1 : jeu introuvable ($cap)"; rc_all=1; return; }
  date "+%F %T debut $1"
  # Sortie brute d'abord (code de ff1-labreplay relevé), filtrage ensuite.
  "$LR" ff1-edge --capture "$cap" --file "$F/$3" --txlog "$D/$1/tx_log.jsonl" \
    --out "$OUT/$1" --shift-every 0 --variants "$V" > "$OUT/$1.brut" 2>&1
  rc=$?
  grep -v "^images" "$OUT/$1.brut" > "$OUT/$1.log"
  [ "$rc" -eq 0 ] || rc_all=1
  echo "rc=$rc $1"; tail -1 "$OUT/$1.log"
  if [ -n "$VQ" ]; then
    sha=$(sha256sum "$F/$3" | cut -c1-64)
    "$VQ" fast-decode --capture "$cap" --out "$OUT/$1_fast-decode_egal" --neighbor-eq \
      --expect-sha256 "$sha" --experimental-codes --progress-every 0 --force \
      > "$OUT/$1_fast-decode_egal.txt" 2>&1
    rcf=$?
    [ "$rcf" -eq 0 ] || rc_all=1
    echo "fast-decode --neighbor-eq $1 : rc=$rcf ; $(head -1 "$OUT/$1_fast-decode_egal.txt")"
  fi
}
run F-r3 s1_F-r3_143150 f30m.bin
run F-r4 s1_F-r4_150245 f30m.bin
run F-r2 s1_F-r2_115645 f30m.bin
run F-r1 s1_F-r1_114839 f24m.bin
date "+%F %T FIN rc=$rc_all"
# Contrôles à lire : dans chaque F-rN/summary.txt, « égaliseur du produit contre prototype :
# 0 valeurs souples différentes » pour isi-produit+produit à chaque code, et ses pertes égales à
# celles de isi-aveugle+produit (sauf états écartés de la fenêtre : colonne etats_ecartes). Les
# variantes isi-produit:f32 et isi-produit:k2 sont marquées « réglages différents » : leur écart
# au prototype est attendu ; leurs pertes et leur GMI sont dans variantes.csv.
exit $rc_all
