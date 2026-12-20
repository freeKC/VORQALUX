#!/usr/bin/env bash
# FAUX adb pour éprouver research/tools/ff1_rx_phone.sh SANS téléphone (aucun appareil, aucun réseau).
# Le faux adb de crates/fast/devbench/tests/fake_adb.sh ne simule ni `install`, ni `am start`, ni
# le stockage externe de l'application (/sdcard/Android/data) : celui-ci les simule, sur le même
# principe (un « téléphone » = le dossier FAKE_ROOT ; les commandes `shell` s'exécutent LOCALEMENT
# après réécriture des chemins).
#
# Variables : FAKE_ROOT (obligatoire) ; FAKE_FINAL (JSON `nativeFastFinalize` à recopier dans le
# rapport simulé, par exemple research/reports/data/ff1_L8/natif_extrait_strict.json) ; FAKE_DEVICES
# (1 par défaut ; 0 ou 2 pour éprouver les refus) ; FAKE_REFUSE_EXT=1 (écriture refusée dans
# /sdcard/Android/data : éprouve le repli par run-as) ; FAKE_FAIL_PUSH=1 (tout envoi échoue
# après avoir laissé un fichier partiel : éprouve le nettoyage de la campagne).
#
# Le faux appareil a un numéro de série de test (FAKE0SERIAL0123) que le script doit masquer
# partout : `devices`, `am start`, `logcat` et les messages d'erreur le contiennent.
set -uo pipefail
unset MSYS_NO_PATHCONV
: "${FAKE_ROOT:?FAKE_ROOT exigé}"
SERIAL=FAKE0SERIAL0123
PKG="${VORQALUX_ANDROID_PKG:-com.vorqalux.app.debug}"
devices="${FAKE_DEVICES:-1}"
EXT="$FAKE_ROOT/sdcard/Android/data/$PKG/files/vq-bench"
INTERNAL="$FAKE_ROOT/data/data/$PKG"
mkdir -p "$FAKE_ROOT/data/local/tmp" "$FAKE_ROOT/sdcard" "$INTERNAL"
map() {
  local s="$1"
  s="${s//\/data\/local\/tmp/$FAKE_ROOT/data/local/tmp}"
  s="${s//\/sdcard/$FAKE_ROOT/sdcard}"
  printf '%s' "$s"
}
extra() { # valeur d'un extra d'am start : extra NOM « ligne »
  printf '%s\n' "$2" | sed -nE "s/.*--(es|ei|ef|ez) $1 ('[^']*'|[^ ]+).*/\2/p" | tr -d "'"
}

# Simule l'activité du banc : préparation, ou rejeu terminé (rapport et traces).
bench() {
  local line="$1"
  echo "Starting: Intent { cmp=$PKG/com.vorqalux.receiver.bench.BenchActivity } on $SERIAL"
  if [[ "$line" == *vq_preparer* ]]; then
    mkdir -p "$EXT/jeux" "$EXT/sorties"
    printf '{"pret":true}\n' > "$EXT/pret.json"
    echo "Status: ok"
    return 0
  fi
  local id set secs speed cam strict reel
  id=$(extra vq_id "$line"); set=$(extra vq_rejeu "$line"); secs=$(extra vq_secondes "$line")
  speed=$(extra vq_vitesse "$line"); cam=$(extra vq_camera "$line"); strict=$(extra vq_strict "$line")
  reel=$(extra vq_reel "$line")
  local o="$EXT/sorties/$id"
  mkdir -p "$o/magasin"
  printf '{"run_id":"%s","etat":"en_cours"}\n' "$id" > "$o/etat.json"
  if [ "$reel" != true ] && [ ! -f "$EXT/jeux/$set/meta.json" ] && [ ! -f "$INTERNAL/files/vq-bench/jeux/$set/meta.json" ]; then
    printf '{"format":"vq-ff1-banc-1","run_id":"%s","ok":false,"erreurs":["jeu %s absent"]}\n' "$id" "$set" > "$o/rapport.json"
    echo "Status: ok"; return 0
  fi
  printf '{"event":"start"}\n{"event":"progress"}\n' > "$o/trace.jsonl"
  printf '{"format":"vq-ff1-app-1","event":"start"}\n' > "$o/metriques.jsonl"
  PYTHONIOENCODING=utf-8 python -I -X utf8 - "$o" "$id" "$set" "${secs:-0}" "${speed:-1}" "${cam:-false}" "${strict:-false}" "${FAKE_FINAL:-}" "${reel:-false}" <<'EOF'
import json, os, sys
o, rid, s, secs, speed, cam, strict, final, reel = sys.argv[1:10]
if reel == "true":
    cam = "true"
fin = json.load(open(final, encoding="utf-8")) if final else {"status": "INCOMPLETE", "reason": "simulé", "snapshot": {}}
r = {
    "format": "vq-ff1-banc-1", "nature": "SIMULATION (faux adb)", "run_id": rid, "ok": True, "erreurs": [],
    "parametres": {"vq_rejeu": s, "vq_secondes": int(secs), "vq_vitesse": float(speed), "vq_camera": cam == "true", "vq_strict": strict == "true"},
    "rejeu": {"tours": 1, "images_soumises": 26, "codes": {"ACCEPTED": 26}, "duree_s": 0.9, "cadence_obtenue_i_s": 29.9,
              "retard_soumission_max_ms": 0.4, "appel_jni_max_ms": 3.1},
    "mesures": {"thermique_debut": 0, "thermique_fin": 0, "energie_calc_j": 1.0, "en_charge_debut": True, "en_charge_fin": True},
    "camera": ({"depart": {"phase_au_depart": "RUNNING", "verrous_confirmes": True}, "phase_a_la_fin": "RUNNING",
                "compteurs": {"images_received": 30, "fps_64": 30.0}} if cam == "true" else None),
    "final": fin,
}
if reel == "true":
    r["reel"] = r.pop("rejeu")
    r["reel"]["arret"] = "fichier vérifié (SHA-256)"
    ff = {"path": "/x/final/f30m.bin", "size": 31457280, "sha256": "8c12" + "0" * 60, "safe_name": "f30m.bin", "sha256_reread": "8c12" + "0" * 60}
    r["final"] = dict(fin, status="PASS", final_file=ff)
tmp = os.path.join(o, "rapport.json.tmp")
open(tmp, "w", encoding="utf-8").write(json.dumps(r, ensure_ascii=False) + "\n")
os.replace(tmp, os.path.join(o, "rapport.json"))
EOF
  printf '{"run_id":"%s","etat":"termine"}\n' "$id" > "$o/etat.json"
  echo "Status: ok"
}

case "${1:-}" in
  version) echo "Android Debug Bridge version 0.0.0 (FAUX adb de test)" ;;
  devices)
    echo "List of devices attached"
    for i in $(seq 1 "$devices"); do printf '%s%s\tdevice\n' "$SERIAL" "$([ "$i" = 1 ] || echo "$i")"; done
    echo ;;
  install)
    apk="${*: -1}"
    [ -f "$apk" ] || { echo "adb: failed to stat $apk on $SERIAL" >&2; exit 1; }
    mkdir -p "$INTERNAL"; echo "Performing Streamed Install"; echo "Success" ;;
  shell)
    shift
    c="$*"
    case "$c" in
      "getprop ro.product.cpu.abi") echo "${FAKE_ABI:-arm64-v8a}"; exit 0 ;;
      "df -k /sdcard")
        echo "Filesystem 1K-blocks Used Available Use% Mounted on"
        echo "/dev/fuse 200000000 1000000 199000000 1% /storage/emulated"; exit 0 ;;
      "am start"*) bench "$c"; exit 0 ;;
      "am force-stop"*) exit 0 ;;
      "dumpsys battery") printf 'Current Battery Service state:\n  AC powered: false\n  USB powered: true\n  level: 80\n  temperature: 310\n'; exit 0 ;;
      "dumpsys thermalservice") printf 'IsStatusOverride: false\nThermal Status: 0\n'; exit 0 ;;
      "dumpsys power"*) printf '  mWakefulness=Awake\n'; exit 0 ;;
      date*) echo "12-05 11:00:00.000"; exit 0 ;;
      logcat*) echo "12-05 11:00:01.000 I/VQ-Banc( 1234): VQBENCH DONE run=x ok=true ($SERIAL)"; exit 0 ;;
      "run-as $PKG "*)
        rest="${c#run-as $PKG }"
        (cd "$INTERNAL" && bash -c "$(map "$rest")"); exit $? ;;
    esac
    bash -c "$(map "$c")"
    ;;
  push)
    shift
    args=("$@")
    raw="${args[-1]}"
    dst=$(map "$raw")
    unset 'args[-1]'
    if [ "${FAKE_FAIL_PUSH:-0}" = 1 ]; then
      mkdir -p "$dst" 2>/dev/null; [[ "$dst" == */ ]] && printf 'partiel' > "${dst}luma.raw"
      echo "adb: error: failed to copy to '$SERIAL:$raw': connexion perdue (FAUX adb)" >&2; exit 1
    fi
    if [ "${FAKE_REFUSE_EXT:-0}" = 1 ] && [[ "$raw" == /sdcard/Android/data/* ]]; then
      echo "adb: error: failed to copy to '$SERIAL:$raw': Permission denied" >&2; exit 1
    fi
    for s in "${args[@]}"; do
      if [[ "$dst" == */ ]]; then t="$dst$(basename "$s")"; else t="$dst"; fi
      mkdir -p "$(dirname "$t")"
      cp "$s" "$t" || { echo "adb: error: failed to copy '$s' to '$SERIAL:$raw'" >&2; exit 1; }
      echo "$s: 1 file pushed (FAUX adb)"
    done ;;
  pull)
    src=$(map "$2"); dst="$3"
    [ -e "$src" ] || { echo "adb: error: remote object '$2' does not exist ($SERIAL)" >&2; exit 1; }
    cp -r "$src" "$dst" && echo "$2: 1 file pulled (FAUX adb)" ;;
  *) echo "faux adb : commande non simulée : $*" >&2; exit 1 ;;
esac
