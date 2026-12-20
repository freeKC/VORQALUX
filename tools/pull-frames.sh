#!/usr/bin/env bash
# Rapatrie sur le PC les images caméra de diagnostic enregistrées par le récepteur Android
# (réglage « Enregistrer des images caméra ») : stockage privé de l'application
# files/diagnostics/frames/<horodatage>/{frame_NNNNNN.pgm, frames.jsonl}.
#
# Usage (Git Bash) :
#   tools/pull-frames.sh <serie-adb> <dossier-destination> [horodatage]
#       sans horodatage : tous les enregistrements présents ; sinon le seul dossier demandé
#   tools/pull-frames.sh <serie-adb> --list
#       liste les enregistrements présents sur le téléphone
#
# Lecture seule sur le téléphone (rien n'y est modifié ni supprimé : la suppression se fait dans
# l'application, Réglages). Nécessite l'APK de débogage (run-as). Transfert par le câble USB
# (adb exec-out … tar), aucun réseau.
#
# Pièges Git Bash/MSYS évités : MSYS_NO_PATHCONV=1 (sinon les chemins Android sont convertis en
# chemins Windows) ; destination convertie en D:/… (cygpath -m) ; l'archive binaire est écrite
# dans un fichier local puis extraite (pas de tube altéré). adb transmet la commande distante
# comme UNE chaîne réanalysée par le shell du téléphone : les commandes composées sont donc
# passées entre apostrophes dans un seul argument.
set -euo pipefail

# Identifiant de l'APK de DÉBOGAGE (com.vorqalux.app.debug depuis le 2026-12-20, installé à côté
# de la version publiée com.vorqalux.app ; les classes gardent le paquet Kotlin
# com.vorqalux.receiver) ; VORQALUX_ANDROID_PKG=com.vorqalux.app pour un APK de débogage antérieur.
PKG="${VORQALUX_ANDROID_PKG:-com.vorqalux.app.debug}"
REMOTE=files/diagnostics/frames

usage() {
  sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'
  exit 2
}

[ $# -ge 2 ] || usage
SERIAL=$1
DEST=$2
STAMP=${3:-}
export MSYS_NO_PATHCONV=1

adb_s() { adb -s "$SERIAL" "$@"; }
[ "$(adb_s get-state 2>/dev/null || true)" = "device" ] || { echo "appareil $SERIAL absent d'adb" >&2; exit 1; }

# Enregistrements présents (noms de dossiers AAAAMMJJ-HHMMSS).
names=$(adb_s exec-out "run-as $PKG sh -c 'ls -1 $REMOTE 2>/dev/null'" | tr -d '\r' | grep -E '^[0-9]{8}-[0-9]{6}$' || true)

if [ "$DEST" = "--list" ]; then
  if [ -z "$names" ]; then echo "aucun enregistrement sur $SERIAL"; exit 0; fi
  for n in $names; do
    adb_s exec-out "run-as $PKG sh -c 'd=$REMOTE/$n; echo \"$n \$(ls \$d | grep -c pgm) images \$(du -sk \$d | cut -f1) Kio\"'" | tr -d '\r'
  done
  exit 0
fi

if [ -n "$STAMP" ]; then
  printf '%s\n' "$names" | grep -qx -- "$STAMP" || { echo "enregistrement $STAMP absent de $SERIAL (présents : $(echo $names))" >&2; exit 1; }
  WHAT=$STAMP
else
  [ -n "$names" ] || { echo "aucun enregistrement sur $SERIAL" >&2; exit 1; }
  WHAT=.
fi

mkdir -p "$DEST"
DEST_W=$(cygpath -m "$DEST" 2>/dev/null || echo "$DEST")
ARCHIVE="$DEST_W/.pull-frames-$$.tar"
trap 'rm -f "$ARCHIVE"' EXIT

echo "== $SERIAL : $PKG/$REMOTE/$WHAT -> $DEST_W =="
adb_s exec-out "run-as $PKG tar -cf - -C $REMOTE $WHAT" > "$ARCHIVE"
size=$(wc -c < "$ARCHIVE")
[ "$size" -gt 1024 ] || { echo "archive vide ou refusée ($size octets) :" >&2; head -c 300 "$ARCHIVE" >&2; exit 1; }
# --force-local : sans lui, tar de Git Bash lit « D:/… » comme « hôte:chemin ».
tar --force-local -xf "$ARCHIVE" -C "$DEST_W"
echo "archive : $size octets"

# Bilan par dossier rapatrié et contrôle de cohérence images / index.
status=0
for n in $names; do
  if [ -n "$STAMP" ] && [ "$n" != "$STAMP" ]; then continue; fi
  dir="$DEST_W/$n"
  [ -d "$dir" ] || { echo "$n : absent après extraction" >&2; status=1; continue; }
  pgm=$(find "$dir" -maxdepth 1 -name 'frame_*.pgm' | wc -l)
  lines=0
  [ -f "$dir/frames.jsonl" ] && lines=$(wc -l < "$dir/frames.jsonl")
  bytes=$(du -sb "$dir" | cut -f1)
  echo "$n : $pgm images PGM, $lines lignes frames.jsonl, $bytes octets"
  if [ "$pgm" -ne "$lines" ]; then
    echo "  ATTENTION : images et index diffèrent (enregistrement en cours ou interrompu ?)" >&2
    status=1
  fi
done
exit $status
