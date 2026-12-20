#!/usr/bin/env bash
# Essai de research/tools/ff1_rx_phone.sh contre le faux adb apps/android/tools/fake_adb_rx.sh (aucun
# téléphone, aucun réseau). Tout est écrit sous TEST_ROOT (hors dépôt par défaut).
#
#   bash apps/android/tools/test_ff1_rx_phone.sh [TEST_ROOT]
#
# Vérifie : --dry-run de chaque sous-commande ; install, push (et repli run-as), bench sans et avec
# caméra, empreinte attendue identique puis différente (code 4), pull, clean ; refus sans appareil
# ou avec deux appareils (code 3) ; usage (code 64) ; numéro de série de test absent de toutes les
# sorties.
set -uo pipefail
# Identifiant d'application par défaut des scripts (com.vorqalux.app.debug), quel que soit l'environnement.
unset VORQALUX_ANDROID_PKG
ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/../../.." && pwd)"
root="${1:-D:/dev/VORQALUX/work/ff1/L8/android/test-script}"
rm -rf "$root"
mkdir -p "$root"
export FAKE_ROOT="$root/telephone"
export FAKE_FINAL="$ici/fixtures/natif_extrait_strict.json"
S="$depot/research/tools/ff1_rx_phone.sh"
FAKE="$ici/fake_adb_rx.sh"
DEC=5062269c0c5cacafef24e221531013f615e5da0b25f237fbdd87ea180ab5d752
pass=0
fail=0
check() { # check NOM CODE_ATTENDU commande…
  local name="$1" want="$2"; shift 2
  local got
  "$@" > "$root/last.txt" 2>&1
  got=$?
  if [ "$got" = "$want" ]; then pass=$((pass + 1)); echo "OK    $name (code $got)"
  else fail=$((fail + 1)); echo "ÉCHEC $name : code $got, attendu $want"; tail -n 15 "$root/last.txt"; fi
}
has() { # has NOM MOTIF FICHIER
  if grep -qE -- "$2" "$3"; then pass=$((pass + 1)); echo "OK    $1"; else fail=$((fail + 1)); echo "ÉCHEC $1 : « $2 » absent de $3"; fi
}

# Jeu minuscule au format vqlab-capture-1 (3 images 4 × 2).
jeu="$root/jeu"
mkdir -p "$jeu"
printf '{"format":"vqlab-capture-1","width":4,"height":2,"frame_count":3,"fps_target":30}\n' > "$jeu/meta.json"
for i in 0 1 2; do printf '{"index":%d,"sensor_timestamp_ns":%d,"luma_offset":%d,"dropped_before":0}\n' "$i" "$((1000000000 + i * 33333333))" "$((i * 8))"; done > "$jeu/frames.jsonl"
head -c 24 /dev/zero > "$jeu/luma.raw"
apk="$root/app-debug.apk"
printf 'faux apk\n' > "$apk"
O="$root/sorties"

check "dry-run install" 0 bash "$S" install --dry-run --adb "$FAKE" --apk "$apk" --out "$O/dry"
check "dry-run push" 0 bash "$S" push "$jeu" --dry-run --adb "$FAKE" --out "$O/dry"
check "dry-run bench" 0 bash "$S" bench 300 1 oui --dry-run --adb "$FAKE" --out "$O/dry" --config '{"pin_front":[7,8,9]}'
check "dry-run clean" 0 bash "$S" clean --sorties --dry-run --adb "$FAKE" --out "$O/dry"
has "dry-run : am start du banc imprimé" 'am start -S -W -n com.vorqalux.app.debug/com.vorqalux.receiver.bench.BenchActivity --es vq_rejeu extrait --ei vq_secondes 300 --ef vq_vitesse 1 --ez vq_camera true' "$O/dry-dry-run/journal.txt"
has "dry-run : rien d'exécuté" "dry-run : rien n'a été exécuté" "$O/dry-dry-run/journal.txt"
[ -d "$FAKE_ROOT/sdcard/Android" ] && { fail=$((fail + 1)); echo "ÉCHEC dry-run : le faux téléphone a été modifié"; } || { pass=$((pass + 1)); echo "OK    dry-run : faux téléphone intact"; }

check "usage : sous-commande inconnue" 64 bash "$S" lancer --adb "$FAKE" --out "$O/u"
check "usage : caméra peut-être" 64 bash "$S" bench 10 1 peutetre --adb "$FAKE" --out "$O/u"
check "aucun appareil" 3 env FAKE_DEVICES=0 bash "$S" install --adb "$FAKE" --apk "$apk" --out "$O/d0"
check "deux appareils" 3 env FAKE_DEVICES=2 bash "$S" install --adb "$FAKE" --apk "$apk" --out "$O/d2"
check "APK absent" 3 bash "$S" install --adb "$FAKE" --apk "$root/absent.apk" --out "$O/a"

check "install" 0 bash "$S" install --adb "$FAKE" --apk "$apk" --out "$O/i"
check "push (stockage externe)" 0 bash "$S" push "$jeu" --adb "$FAKE" --out "$O/p"
[ -f "$FAKE_ROOT/sdcard/Android/data/com.vorqalux.app.debug/files/vq-bench/jeux/extrait/luma.raw" ] && { pass=$((pass + 1)); echo "OK    jeu présent sur le faux téléphone"; } || { fail=$((fail + 1)); echo "ÉCHEC jeu absent"; }
check "push refusé en externe : repli run-as" 0 env FAKE_REFUSE_EXT=1 bash "$S" push "$jeu" --nom interne --adb "$FAKE" --out "$O/p2"
[ -f "$FAKE_ROOT/data/data/com.vorqalux.app.debug/files/vq-bench/jeux/interne/luma.raw" ] && { pass=$((pass + 1)); echo "OK    jeu copié en interne"; } || { fail=$((fail + 1)); echo "ÉCHEC jeu interne absent"; }

check "bench strict, empreinte identique" 0 bash "$S" bench 0 0 non --strict --id t-strict --expect-decode "$DEC" --adb "$FAKE" --out "$O/b"
has "bench : rapport rapatrié" '"run_id": ?"t-strict"' "$O/b/t-strict/rapport.json"
has "bench : résumé" 'empreinte attendue .* : IDENTIQUE' "$O/b/t-strict/resume.txt"
has "bench : temps réel" 'temps réel TENU : états 17 décodés, 0 perdus' "$O/b/t-strict/resume.txt"
has "bench : relevés en lecture seule" 'level: 80' "$O/b/t-strict/avant_battery.txt"
[ -e "$O/b/t-strict/magasin" ] && { fail=$((fail + 1)); echo "ÉCHEC magasin rapatrié"; } || { pass=$((pass + 1)); echo "OK    magasin de session non rapatrié"; }
check "bench caméra" 0 bash "$S" bench 2 1 oui --id t-cam --adb "$FAKE" --out "$O/b"
has "bench caméra : résumé caméra" 'caméra : départ RUNNING' "$O/b/t-cam/resume.txt"
check "bench : empreinte différente" 4 bash "$S" bench 0 0 non --id t-diff --expect-decode 00 --adb "$FAKE" --out "$O/b"
check "bench : identifiant déjà pris" 64 bash "$S" bench 0 0 non --id t-diff --adb "$FAKE" --out "$O/b"
check "bench : jeu absent (rapport en échec)" 4 bash "$S" bench 0 1 non --jeu inconnu --id t-absent --adb "$FAKE" --out "$O/b"
check "essai réel" 0 bash "$S" reel 600 --id t-reel --config '{"expect_sha256":"8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a"}' --adb "$FAKE" --out "$O/b"
has "essai réel : fichier et SHA-256 relus" 'fichier : f30m.bin, 31457280 octets' "$O/b/t-reel/resume.txt"
has "essai réel : intention" "--ez vq_reel true --ei vq_secondes 600 --es vq_id t-reel --es vq_config '" "$O/b/journal.txt"
check "essai réel : durée nulle refusée" 64 bash "$S" reel 0 --adb "$FAKE" --out "$O/u"
check "pull d'une sortie" 0 bash "$S" pull t-cam --adb "$FAKE" --out "$O/pull1"
check "pull de tout (dont t-absent, rapport en échec)" 4 bash "$S" pull --adb "$FAKE" --out "$O/pull"
check "bench sans attente (mesure câble débranché)" 0 bash "$S" bench 60 1 non --id t-nowait --sans-attente --adb "$FAKE" --out "$O/b"
has "sans attente : consigne de rapatriement" 'research/tools/ff1_rx_phone.sh pull t-nowait' "$O/b/journal.txt"
[ -f "$O/pull/t-cam/rapport.json" ] && { pass=$((pass + 1)); echo "OK    pull de toutes les sorties"; } || { fail=$((fail + 1)); echo "ÉCHEC pull"; }
check "clean --sorties" 0 bash "$S" clean --sorties --adb "$FAKE" --out "$O/c"
[ -e "$FAKE_ROOT/sdcard/Android/data/com.vorqalux.app.debug/files/vq-bench" ] && { fail=$((fail + 1)); echo "ÉCHEC vq-bench subsiste"; } || { pass=$((pass + 1)); echo "OK    faux téléphone nettoyé"; }
check "campagne complète" 0 bash "$S" campagne "$jeu" --adb "$FAKE" --apk "$apk" --out "$O/camp" --id k
check "campagne : envoi du jeu en échec" 1 env FAKE_FAIL_PUSH=1 bash "$S" campagne "$jeu" --adb "$FAKE" --apk "$apk" --out "$O/camp2" --id k2
has "campagne en échec : nettoyage journalisé" 'téléphone nettoyé après l.échec' "$O/camp2/journal.txt"
[ -e "$FAKE_ROOT/sdcard/Android/data/com.vorqalux.app.debug/files/vq-bench" ] && { fail=$((fail + 1)); echo "ÉCHEC jeu partiel ou pret.json laissé sur le téléphone"; } || { pass=$((pass + 1)); echo "OK    rien ne reste sur le téléphone après l'échec"; }

if grep -rqF FAKE0SERIAL0123 "$O"; then fail=$((fail + 1)); echo "ÉCHEC numéro de série retrouvé :"; grep -rlF FAKE0SERIAL0123 "$O" | head
else pass=$((pass + 1)); echo "OK    numéro de série absent de toutes les sorties"; fi
echo "RÉSULTAT : $pass réussis, $fail en échec"
[ "$fail" = 0 ]
