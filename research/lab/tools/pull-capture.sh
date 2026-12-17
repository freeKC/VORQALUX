#!/usr/bin/env bash
# Rapatrie sur le PC un jeu de captures de VORQALUX Lab Capture (format vqlab-capture-1),
# vérifie les tailles (et, sur demande, les SHA-256) et mesure le débit du transfert.
#
# Usage (Git Bash) :
#   research/lab/tools/pull-capture.sh <serie-adb> <jeu> <destination> [--method auto|cat|tar|pull] [--sha256] [--partial]
#   research/lab/tools/pull-capture.sh <serie-adb> --list
#
#   Le jeu est copié dans <destination>/<jeu>/ (meta.json, frames.jsonl, luma.raw, chroma.raw,
#   stats.json) ; un fichier pull.json y consigne la mesure du transfert (verified_sizes,
#   verified_sha256 : le TRANSFERT ; capture_ok : le bilan de l'application).
#   Code de sortie : 0 transfert vérifié et rafale saine ; 1 transfert NON vérifié (fichier absent,
#   taille, SHA-256, incohérence avec meta.json, téléphone débranché…) ; 3 transfert vérifié mais
#   rafale signalée par l'application : stats.json en échec (ok:false), réglages non confirmés
#   (settings_confirmed:false, verrouillage incomplet), ou meta.partial.json présent.
#   Pour un fichier de plusieurs Gio dans le stockage interne, cat est attendu au moins aussi
#   rapide que tar (même flux adb, mais tar écrit deux fois sur le PC et y double l'espace
#   occupé) ; pull n'est possible que si la rafale a été écrite dans le stockage externe (extra
#   storage=external) : mesure comparée par research/lab/tools/bench-pull.sh.
#   --method : cat  = `adb exec-out run-as … cat` fichier par fichier (stockage interne, défaut) ;
#              tar  = `adb exec-out run-as … tar` dans une archive locale puis extraction ;
#              pull = `adb pull` (stockage externe propre à l'application, défaut s'il y est) ;
#              auto = pull si le jeu est dans le stockage externe, sinon cat.
#   --sha256 : compare aussi les SHA-256 calculés sur le téléphone et sur le PC (lent en 4K).
#   --partial: accepte un jeu sans meta.json (enregistrement interrompu).
#
# Lecture seule sur le téléphone : rien n'y est modifié ni supprimé (suppression : action DELETE
# de l'application, voir research/lab/docs/CAPTURE_ANDROID.md). Transfert par le câble USB, aucun réseau.
# Pièges Git Bash/MSYS évités : MSYS_NO_PATHCONV=1, destination convertie en D:/… (cygpath -m),
# flux binaires redirigés vers des fichiers (pas de tube), commandes distantes en une seule chaîne.
set -euo pipefail

PKG=com.vorqalux.lab
INT_REL=files/captures
EXT_ABS=/sdcard/Android/data/$PKG/files/captures

usage() {
  awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"
  exit 2
}

[ $# -ge 2 ] || usage
SERIAL=$1
SET=$2
shift 2
export MSYS_NO_PATHCONV=1
# Délais maximaux (adb peut rester bloqué quand l'appareil passe « offline ») : appels courts
# VQ_ADB_TIMEOUT (30 s) ; SHA-256 calculé sur le téléphone VQ_SHA_TIMEOUT (1800 s) ; transfert :
# arrêté s'il ne progresse plus pendant VQ_PULL_STALL_S (60 s) : jamais de délai fixe sur un
# transfert qui avance (7 Gio à 4,5 Mio/s ≈ 27 min).
adb_s() { timeout "${VQ_ADB_TIMEOUT:-30}" adb -s "$SERIAL" "$@"; }
adb_long() { adb -s "$SERIAL" "$@"; }
STALL=${VQ_PULL_STALL_S:-60}
# transfer_watch PID CHEMIN : attend la fin du transfert PID ; l'arrête (code 1) si la taille de
# CHEMIN (fichier ou dossier) n'a pas augmenté pendant STALL s.
transfer_watch() {
  local pid=$1 path=$2 last=-1 cur t_last
  t_last=$(date +%s)
  while kill -0 "$pid" 2> /dev/null; do
    cur=$(du -sb "$path" 2> /dev/null | cut -f1)
    if [ "${cur:-0}" != "$last" ]; then
      last=${cur:-0}; t_last=$(date +%s)
    elif [ $(( $(date +%s) - t_last )) -ge "$STALL" ]; then
      echo "transfert BLOQUÉ : $path sans progrès depuis $STALL s ($last octets) : arrêté" >&2
      kill "$pid" 2> /dev/null || true; sleep 1; kill -9 "$pid" 2> /dev/null || true
      wait "$pid" 2> /dev/null || true
      return 1
    fi
    sleep 0.5
  done
  wait "$pid"
}
[ "$(adb_s get-state 2>/dev/null || true)" = "device" ] || { echo "appareil $SERIAL absent d'adb" >&2; exit 1; }

if [ "$SET" = "--list" ]; then
  echo "== interne ($PKG/$INT_REL) =="
  adb_s exec-out "run-as $PKG sh -c 'cd $INT_REL 2>/dev/null && for d in *; do [ -d \"\$d\" ] && echo \"\$d \$(du -sk \"\$d\" | cut -f1) Kio \$( [ -f \"\$d/meta.json\" ] && echo complet || { [ -f \"\$d/meta.partial.json\" ] && echo INCOMPLET-erreur || echo INCOMPLET; })\"; done'" | tr -d '\r' || true
  echo "== externe ($EXT_ABS) =="
  adb_s shell "cd $EXT_ABS 2>/dev/null && for d in *; do [ -d \"\$d\" ] && echo \"\$d \$(du -sk \"\$d\" | cut -f1) Kio \$( [ -f \"\$d/meta.json\" ] && echo complet || { [ -f \"\$d/meta.partial.json\" ] && echo INCOMPLET-erreur || echo INCOMPLET; })\"; done" | tr -d '\r' || true
  exit 0
fi

[ $# -ge 1 ] || usage
DEST=$1
shift
METHOD=auto
SHA=0
PARTIAL=0
while [ $# -gt 0 ]; do
  case "$1" in
    --method) METHOD=${2:-}; shift 2 ;;
    --sha256) SHA=1; shift ;;
    --partial) PARTIAL=1; shift ;;
    *) echo "option inconnue : $1" >&2; usage ;;
  esac
done
case "$METHOD" in auto|cat|tar|pull) ;; *) echo "--method : auto, cat, tar ou pull" >&2; exit 2 ;; esac
[[ "$SET" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$ ]] || { echo "nom de jeu invalide : $SET" >&2; exit 2; }

# Emplacement du jeu : liste « nom taille » des fichiers, côté interne puis externe.
int_list=$(adb_s exec-out "run-as $PKG sh -c 'cd $INT_REL/$SET 2>/dev/null && stat -c \"%n %s\" *'" | tr -d '\r' | grep -E '^[A-Za-z0-9._-]+ [0-9]+$' || true)
ext_list=$(adb_s shell "cd $EXT_ABS/$SET 2>/dev/null && stat -c '%n %s' *" | tr -d '\r' | grep -E '^[A-Za-z0-9._-]+ [0-9]+$' || true)
if [ -n "$int_list" ] && [ -n "$ext_list" ]; then
  echo "le jeu $SET existe dans les deux emplacements : ambigu" >&2; exit 1
elif [ -n "$int_list" ]; then
  WHERE=internal; LIST=$int_list
  [ "$METHOD" = auto ] && METHOD=cat
  [ "$METHOD" = pull ] && { echo "--method pull impossible : jeu dans le stockage interne (run-as)" >&2; exit 2; }
elif [ -n "$ext_list" ]; then
  WHERE=external; LIST=$ext_list
  [ "$METHOD" = auto ] && METHOD=pull
  [ "$METHOD" = tar ] && { echo "--method tar : réservé au stockage interne" >&2; exit 2; }
else
  echo "jeu $SET introuvable sur $SERIAL (research/lab/tools/pull-capture.sh $SERIAL --list)" >&2; exit 1
fi
if ! grep -q '^meta.json ' <<<"$LIST"; then
  [ "$PARTIAL" = 1 ] || { echo "jeu $SET incomplet (meta.json absent) : --partial pour le rapatrier quand même" >&2; exit 1; }
fi

mkdir -p "$DEST"
DEST_W=$(cygpath -m "$DEST" 2>/dev/null || echo "$DEST")
OUT="$DEST_W/$SET"
[ -e "$OUT" ] && { echo "$OUT existe déjà : choisir une autre destination" >&2; exit 1; }
total=$(awk '{s+=$2} END {print s+0}' <<<"$LIST")
nfiles=$(wc -l <<<"$LIST")
echo "== $SERIAL : $SET ($WHERE, $nfiles fichiers, $total octets) -> $OUT, méthode $METHOD =="

t0=$(date +%s%N)
case "$METHOD" in
  cat)
    mkdir -p "$OUT"
    while read -r name size; do
      if [ "$WHERE" = internal ]; then
        adb_long exec-out "run-as $PKG cat $INT_REL/$SET/$name" > "$OUT/$name" &
      else
        adb_long exec-out "cat $EXT_ABS/$SET/$name" > "$OUT/$name" &
      fi
      transfer_watch $! "$OUT/$name" || { echo "transfert de $name interrompu ou bloqué" >&2; exit 1; }
    done <<<"$LIST"
    ;;
  tar)
    ARCHIVE="$DEST_W/.pull-capture-$$.tar"
    trap 'rm -f "$ARCHIVE"' EXIT
    adb_long exec-out "run-as $PKG tar -cf - -C $INT_REL $SET" > "$ARCHIVE" &
    transfer_watch $! "$ARCHIVE" || { echo "transfert (tar) interrompu ou bloqué" >&2; exit 1; }
    # --force-local : sans lui, tar de Git Bash lit « D:/… » comme « hôte:chemin ».
    tar --force-local -xf "$ARCHIVE" -C "$DEST_W"
    rm -f "$ARCHIVE"
    ;;
  pull)
    adb_long pull "$EXT_ABS/$SET" "$DEST_W/" > /dev/null &
    transfer_watch $! "$DEST_W/$SET" || { echo "transfert (adb pull) interrompu ou bloqué" >&2; exit 1; }
    ;;
esac
t1=$(date +%s%N)

# 1. Tailles : chaque fichier distant présent localement avec la même taille.
# status : TRANSFERT (code 1) ; qstatus : bilan de l'application (code 3, transfert vérifié).
status=0 qstatus=0
while read -r name size; do
  if [ ! -f "$OUT/$name" ]; then echo "ABSENT : $name" >&2; status=1; continue; fi
  lsize=$(stat -c %s "$OUT/$name")
  if [ "$lsize" != "$size" ]; then echo "TAILLE : $name local $lsize ≠ distant $size" >&2; status=1; fi
done <<<"$LIST"

# 2. Cohérence avec meta.json (contrat vqlab-capture-1).
# JSON compact (application) ou indenté (vqlab simulate) : espaces tolérés après « : ».
num() { sed -n "s/.*\"$1\": *\([0-9][0-9]*\).*/\1/p" "$OUT/meta.json" | head -1; }
if [ -f "$OUT/meta.json" ]; then
  w=$(num width); h=$(num height); n=$(num frame_count)
  chroma=$(grep -q '"chroma": *true' "$OUT/meta.json" && echo 1 || echo 0)
  lines=$(wc -l < "$OUT/frames.jsonl")
  [ "$lines" = "$n" ] || { echo "frames.jsonl : $lines lignes ≠ frame_count $n" >&2; status=1; }
  exp_l=$((w * h * n))
  [ "$(stat -c %s "$OUT/luma.raw")" = "$exp_l" ] || { echo "luma.raw ≠ $w×$h×$n = $exp_l octets" >&2; status=1; }
  if [ "$chroma" = 1 ]; then
    exp_c=$(((w / 2) * (h / 2) * 2 * n))
    [ "$(stat -c %s "$OUT/chroma.raw")" = "$exp_c" ] || { echo "chroma.raw ≠ $exp_c octets" >&2; status=1; }
  fi
  echo "meta.json : ${w}×${h}, $n images, chroma=$chroma ; frames.jsonl $lines lignes"
  dropped=$(sed -n 's/.*"dropped_before": *\([0-9][0-9]*\).*/\1/p' "$OUT/frames.jsonl" | awk '{s+=$1} END {print s+0}')
  echo "images perdues (somme de dropped_before) : $dropped"
fi

# 2 bis. Bilan de l'application (stats.json, hors contrat) : rafale en échec ou réglages manuels
# non confirmés (verrou expiré) → ÉCHEC, même si les tailles sont cohérentes.
if [ -f "$OUT/stats.json" ]; then
  if grep -q '"ok": *false' "$OUT/stats.json"; then
    echo "stats.json : rafale en ÉCHEC ($(sed -n 's/.*"error": *\("[^"]*"\).*/\1/p' "$OUT/stats.json" | head -1))" >&2; qstatus=1
  fi
  if grep -q '"settings_confirmed": *false' "$OUT/stats.json"; then
    echo "stats.json : réglages manuels NON CONFIRMÉS (settings_confirmed:false)" >&2; qstatus=1
  fi
  if grep -q 'verrouillage incomplet' "$OUT/stats.json"; then
    echo "stats.json : avertissement de verrou : $(grep -o 'verrouillage incomplet[^"]*' "$OUT/stats.json" | head -1)" >&2; qstatus=1
  fi
elif [ -f "$OUT/meta.json" ]; then
  echo "stats.json absent : bilan de l'application non vérifié" >&2
fi
if [ -f "$OUT/meta.partial.json" ]; then echo "meta.partial.json : écriture interrompue, jeu INCOMPLET" >&2; qstatus=1; fi

# 3. SHA-256 (optionnel).
if [ "$SHA" = 1 ]; then
  while read -r name size; do
    if [ "$WHERE" = internal ]; then
      remote=$(timeout "${VQ_SHA_TIMEOUT:-1800}" adb -s "$SERIAL" exec-out "run-as $PKG sha256sum $INT_REL/$SET/$name" | tr -d '\r' | cut -d' ' -f1) || remote="(téléphone sans réponse)"
    else
      remote=$(timeout "${VQ_SHA_TIMEOUT:-1800}" adb -s "$SERIAL" shell "sha256sum $EXT_ABS/$SET/$name" | tr -d '\r' | cut -d' ' -f1) || remote="(téléphone sans réponse)"
    fi
    # hashlib : ≈ 3 fois plus rapide que sha256sum de Git Bash sur ce PC (TEST du 2026-12-03,
    # 1 Gio : 2,5 s contre 7,2 s) ; sha256sum en repli.
    localh=$("${PYTHON:-python}" -I -B -c 'import hashlib, sys
h = hashlib.sha256()
with open(sys.argv[1], "rb") as f:
    for b in iter(lambda: f.read(8 << 20), b""):
        h.update(b)
print(h.hexdigest())' "$OUT/$name" 2> /dev/null | tr -d '\r' || true)
    [[ "$localh" =~ ^[0-9a-f]{64}$ ]] || localh=$(sha256sum "$OUT/$name" | cut -d' ' -f1)
    if [ "$remote" = "$localh" ]; then echo "sha256 $name $localh identique"; else echo "SHA-256 DIFFÉRENT : $name" >&2; status=1; fi
  done <<<"$LIST"
fi

ns=$((t1 - t0))
rate=$(awk -v b="$total" -v ns="$ns" 'BEGIN { if (ns > 0) printf "%.1f", b / 1048576 / (ns / 1e9); else print "nan" }')
secs=$(awk -v ns="$ns" 'BEGIN { printf "%.3f", ns / 1e9 }')
printf '{"set":"%s","serial":"%s","storage":"%s","method":"%s","files":%d,"bytes":%d,"seconds":%s,"mib_s":%s,"verified_sizes":%s,"verified_sha256":%s,"capture_ok":%s}\n' \
  "$SET" "$SERIAL" "$WHERE" "$METHOD" "$nfiles" "$total" "$secs" "$rate" \
  "$([ $status = 0 ] && echo true || echo false)" "$([ $SHA = 1 ] && [ $status = 0 ] && echo true || echo false)" \
  "$([ $qstatus = 0 ] && echo true || echo false)" > "$OUT/pull.json"
echo "transfert : $total octets en $secs s = $rate Mio/s ($METHOD, $WHERE) ; vérification $([ $status = 0 ] && echo OK || echo ÉCHEC)$([ $qstatus = 0 ] || echo " ; rafale SIGNALÉE par l'application (code 3)")"
[ "$status" = 0 ] || exit 1
[ "$qstatus" = 0 ] || exit 3
exit 0
