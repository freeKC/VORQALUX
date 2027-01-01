#!/usr/bin/env bash
# Banc de l'APPLICATION réceptrice FF1 sur le téléphone (lot L8, étape 2 : application Android).
# RÉSERVÉ À L'ORCHESTRATEUR (téléphone branché par adb). Rapport : research/reports/FF1_L8_android.md.
#
# L'APK de DÉBOGAGE de com.vorqalux.app.debug contient un banc de rejeu (activité
# .bench.BenchActivity, absente de l'APK de publication) : il rejoue un jeu `vqlab-capture-1`
# (meta.json, frames.jsonl, luma.raw) à cadence fixée à travers la session rapide de l'ANCIEN pont
# (nativeFastSubmitFrame, libvq_ffi.so ; depuis MIG-10f, l'application reçoit par le SDK,
# libvorqalux_rx.so : ce banc ne mesure plus sa bibliothèque), avec ou sans la caméra 4K en marche (images jetées), écrit
# une trace native, une trace de mesure (chauffe, batterie, mémoire, CPU par fil) et un rapport,
# puis se ferme. Aucune action sur l'écran du téléphone n'est nécessaire.
#
#   research/tools/ff1_rx_phone.sh install [--apk APK]
#       installe l'APK de débogage (adb install -r -g : accorde CAMERA, seule permission de
#       l'application), puis lance l'activité du banc en mode préparation (création de ses dossiers
#       dans son stockage externe propre, /sdcard/Android/data/com.vorqalux.app.debug/files/vq-bench).
#   research/tools/ff1_rx_phone.sh push [JEU_LOCAL] [--nom NOM]
#       pousse le jeu (défaut : D:/dev/VORQALUX/work/ff1/L8b/banc/prep/extrait, nom « extrait »)
#       dans vq-bench/jeux/NOM/ ; contrôle tailles et place ; repli automatique par run-as vers le
#       stockage interne de l'application si l'écriture externe est refusée.
#   research/tools/ff1_rx_phone.sh bench SECONDES VITESSE oui|non [--jeu NOM] [--id ID] [--config JSON]
#       [--strict] [--expect-decode SHA256] [--sans-attente]
#       SECONDES : durée du rejeu (0 = un passage) ; VITESSE : 1 = cadence capteur (30 i/s), 0 =
#       sans cadence ; oui|non : caméra 4K en marche pendant le rejeu. Lance l'intention
#       (am start -S -W : processus neuf), attend la fin (rapport.json), rapatrie trace, mesures et
#       rapport dans le dossier de sortie, relève avant et après, en LECTURE SEULE, `dumpsys
#       battery` et `dumpsys thermalservice`, imprime le résumé. --sans-attente : lance et rend la
#       main (mesure d'énergie câble USB débranché ; rapatrier ensuite par `pull ID`).
#   research/tools/ff1_rx_phone.sh reel SECONDES [--id ID] [--config JSON]
#       ESSAI RÉEL devant l'écran émetteur (téléphone posé, cadré, émetteur lancé) : les images de
#       la caméra 4K sont soumises à la session native (consentement automatique « first » ;
#       filtre conseillé : --config '{"expect_sha256":"<64 hex>"}'), arrêt au fichier vérifié
#       (SHA-256 relu) ou après SECONDES ; mêmes traces, mesures et rapport que bench.
#   research/tools/ff1_rx_phone.sh pull [ID]       rapatrie une sortie (ou toutes).
#   research/tools/ff1_rx_phone.sh clean [--sorties]
#       supprime du téléphone les jeux poussés (et, avec --sorties, les sorties du banc) ; vérifie.
#   research/tools/ff1_rx_phone.sh campagne [JEU_LOCAL]
#       install, push, puis : rejeu strict (identité du décodage avec le PC), 120 s ×1 sans caméra,
#       120 s ×1 avec caméra, 300 s ×1 avec caméra ; enfin clean --sorties (après rapatriement).
#
# Options communes : --adb CHEMIN (autre adb : faux adb de test), --dry-run (imprime les commandes
# sans rien exécuter), --out DOSSIER (défaut D:/dev/VORQALUX/work/ff1/L8/android/phone/<date>).
# Le numéro de série n'apparaît jamais dans les sorties ni le journal (masqué) ; exactement un
# appareil branché est exigé. Le script ne modifie AUCUN réglage du téléphone (ni settings, ni
# setprop, ni svc) ; il installe l'application, écrit dans son seul stockage propre, et n'arrête
# (am force-stop) que cette application, en cas de délai dépassé.
#
# Codes : 0 mesure complète (voir le résumé : « temps réel TENU » ou non) ; 1 étape en échec (adb,
# délai) ; 3 prérequis absent (aucun ou plusieurs appareils, APK ou jeu absent, place) ; 4 rapport
# en échec ou empreinte de décodage différente de celle attendue ; 5 nettoyage non vérifié ou
# numéro de série retrouvé dans les sorties ; 64 usage.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/../.." && pwd)"
# Identifiant de l'APK de DÉBOGAGE (com.vorqalux.app.debug depuis le 2026-12-20, installé à côté
# de la version publiée com.vorqalux.app ; les classes gardent le paquet Kotlin
# com.vorqalux.receiver) ; VORQALUX_ANDROID_PKG=com.vorqalux.app pour un APK de débogage antérieur.
PKG="${VORQALUX_ANDROID_PKG:-com.vorqalux.app.debug}"
ACT="$PKG/com.vorqalux.receiver.bench.BenchActivity"
EXT="/sdcard/Android/data/$PKG/files/vq-bench"
TMP=/data/local/tmp/vqff1rx
apk="$depot/apps/android/app/build/outputs/apk/debug/app-debug.apk"
jeu_local=D:/dev/VORQALUX/work/ff1/L8b/banc/prep/extrait
nom=extrait
out=""
adb_bin=""
dry=0
run_id=""
config=""
strict=0
expect=""
sorties=0
nowait=0
# Empreinte de décodage du rejeu strict de l'extrait F-r3 sur PC (rapport § 7.1).
DECODE_EXTRAIT=5062269c0c5cacafef24e221531013f615e5da0b25f237fbdd87ea180ab5d752

cmd="${1:-}"
[ $# -gt 0 ] && shift
pos=()
while [ $# -gt 0 ]; do
  case "$1" in
    --adb) adb_bin="$2"; shift 2 ;;
    --dry-run) dry=1; shift ;;
    --out) out="$2"; shift 2 ;;
    --apk) apk="$2"; shift 2 ;;
    --nom|--jeu) nom="$2"; shift 2 ;;
    --id) run_id="$2"; shift 2 ;;
    --config) config="$2"; shift 2 ;;
    --strict) strict=1; shift ;;
    --expect-decode) expect="$2"; shift 2 ;;
    --sorties) sorties=1; shift ;;
    --sans-attente) nowait=1; shift ;;
    -h|--help) sed -n '2,/^set -uo pipefail/p' "$0"; exit 0 ;;
    --*) echo "option inconnue : $1" >&2; exit 64 ;;
    *) pos+=("$1"); shift ;;
  esac
done

py() { PYTHONIOENCODING=utf-8 python -I -X utf8 "$@"; }
winpath() { if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi; }

stamp=$(date +%Y%m%d-%H%M%S)
[ -n "$out" ] || out="D:/dev/VORQALUX/work/ff1/L8/android/phone/$stamp"
[ "$dry" = 1 ] && out="$out-dry-run"
mkdir -p "$out"
journal="$out/journal.txt"
touch "$journal"

SERIAL=""
# Masque le numéro de série (valeur littérale) et toute adresse réseau (adb par Wi-Fi).
masque() {
  local l
  while IFS= read -r l || [ -n "$l" ]; do
    if [ -n "$SERIAL" ]; then l="${l//"$SERIAL"/<appareil>}"; fi
    printf '%s\n' "$l"
  done | sed -E 's/[0-9]{1,3}(\.[0-9]{1,3}){3}(:[0-9]+)?/<adresse>/g'
}
log() { printf '%s\n' "$*" | masque | tee -a "$journal"; }

# adb (ou son affichage en --dry-run), sortie masquée dans le journal et sur la console.
A() {
  if [ "$dry" = 1 ]; then printf '[dry-run] adb %s\n' "$*" | tee -a "$journal"; return 0; fi
  local rc
  MSYS_NO_PATHCONV=1 timeout --kill-after=10 "${STEP_TIMEOUT:-600}" "$ADB" "$@" 2>&1 | masque | tee -a "$journal"
  rc=${PIPESTATUS[0]}
  return "$rc"
}
# adb dont la sortie (masquée) va dans un fichier.
A_to() {
  local f="$1"; shift
  if [ "$dry" = 1 ]; then printf '[dry-run] adb %s > %s\n' "$*" "$f" | tee -a "$journal"; return 0; fi
  local rc
  MSYS_NO_PATHCONV=1 timeout --kill-after=10 "${STEP_TIMEOUT:-600}" "$ADB" "$@" 2>&1 | masque > "$f"
  rc=${PIPESTATUS[0]}
  return "$rc"
}
# adb silencieux, sortie brute rendue (pour tester une condition ; jamais journalisée telle quelle).
Q() { MSYS_NO_PATHCONV=1 timeout --kill-after=5 60 "$ADB" "$@" 2>/dev/null | tr -d '\r'; }

setup_adb() {
  # shellcheck disable=SC1091
  source "$depot/tools/env.sh" >/dev/null 2>&1 || true
  if [ -n "$adb_bin" ]; then ADB="$adb_bin"; else ADB="${ANDROID_HOME:-}/platform-tools/adb"; fi
}

# Exactement un appareil en état « device », arm64 ; numéro de série gardé pour le masquage.
device() {
  if [ "$dry" = 1 ]; then
    log "[dry-run] adb devices   (exactement un appareil en état « device » exigé, sinon code 3)"
    return 0
  fi
  local list n abi
  list=$(MSYS_NO_PATHCONV=1 "$ADB" devices 2>/dev/null | tr -d '\r' | awk 'NR>1 && $2=="device"{print $1}')
  n=$(printf '%s\n' "$list" | grep -c . || true)
  if [ "$n" -eq 0 ]; then log "aucun appareil adb en état « device » : NOT RUN"; return 3; fi
  if [ "$n" -gt 1 ]; then log "$n appareils branchés : n'en laisser qu'un"; return 3; fi
  SERIAL="$list"
  export ANDROID_SERIAL="$SERIAL"
  abi=$(Q shell getprop ro.product.cpu.abi)
  log "appareil : 1 (numéro de série masqué), ABI $abi"
  [ "$abi" = arm64-v8a ] || { log "ABI « $abi » : arm64-v8a attendue (les mesures ne vaudraient pas pour le S24+)"; }
  return 0
}

# Relevés en lecture seule de l'appareil (batterie, températures, état de l'écran).
probe() {
  local tag="$1" dir="$2"
  A_to "$dir/${tag}_battery.txt" shell dumpsys battery || true
  A_to "$dir/${tag}_thermique.txt" shell dumpsys thermalservice || true
  A_to "$dir/${tag}_ecran.txt" shell "dumpsys power | grep -E 'mWakefulness=|Display Power: state='" || true
}

# ---------------------------------------------------------------------------------------------
do_install() {
  [ -f "$apk" ] || { log "APK absent : $apk (cd apps/android && ./gradlew --offline assembleDebug)"; return 3; }
  log "APK : $(basename "$apk"), $(wc -c < "$apk") octets, SHA-256 $(sha256sum "$apk" | cut -d' ' -f1)"
  device || return $?
  A install -r -g "$(winpath "$apk")" || { log "ÉCHEC de l'installation"; return 1; }
  A shell am start -W -n "$ACT" --ez vq_preparer true || { log "ÉCHEC du lancement du banc (préparation)"; return 1; }
  if [ "$dry" = 1 ]; then A shell test -f "$EXT/pret.json"; return 0; fi
  local i
  for i in $(seq 1 30); do
    if [ "$(Q shell "test -f $EXT/pret.json && echo oui")" = oui ]; then log "banc prêt : $EXT"; return 0; fi
    sleep 1
  done
  log "ÉCHEC : $EXT/pret.json absent après 30 s"
  return 1
}

do_push() {
  local src="${pos[0]:-$jeu_local}"
  for f in meta.json frames.jsonl luma.raw; do
    [ -f "$src/$f" ] || { log "jeu incomplet : $src/$f absent"; return 3; }
  done
  [[ "$nom" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$ ]] || { log "nom de jeu invalide : $nom"; return 64; }
  local check
  check=$(py - "$src" <<'EOF'
import json, os, sys
d = sys.argv[1]
m = json.load(open(os.path.join(d, "meta.json"), encoding="utf-8"))
if m.get("format") != "vqlab-capture-1":
    print("ERREUR format", m.get("format")); sys.exit(1)
plane = m["width"] * m["height"]
n = sum(1 for l in open(os.path.join(d, "frames.jsonl"), encoding="utf-8") if l.strip())
size = os.path.getsize(os.path.join(d, "luma.raw"))
if n != m["frame_count"] or size < n * plane:
    print("ERREUR", n, "lignes,", m["frame_count"], "images annoncées,", size, "octets de luma.raw"); sys.exit(1)
print(f"{n} images {m['width']}x{m['height']}, {size} octets")
EOF
) || { log "jeu refusé : $check"; return 3; }
  local bytes; bytes=$(( $(wc -c < "$src/luma.raw") + $(wc -c < "$src/frames.jsonl") + $(wc -c < "$src/meta.json") ))
  log "jeu « $nom » : $check ($((bytes / 1048576)) Mio à pousser)"
  device || return $?
  if [ "$dry" = 0 ]; then
    local free_kb
    free_kb=$(Q shell df -k /sdcard | awk 'NR==2{print $4}')
    if [ -z "$free_kb" ] || [ "$free_kb" -lt $(( bytes / 1024 + 1024 * 1024 )) ]; then
      log "place insuffisante sur /sdcard (${free_kb:-?} Kio libres ; jeu + 1 Gio exigés)"; return 3
    fi
  fi
  local tp; tp=$(date +%s)
  local ok=1
  A shell mkdir -p "$EXT/jeux/$nom" || ok=0
  [ "$ok" = 1 ] && { A push "$(winpath "$src/meta.json")" "$(winpath "$src/frames.jsonl")" "$(winpath "$src/luma.raw")" "$EXT/jeux/$nom/" || ok=0; }
  if [ "$dry" = 1 ]; then log "[dry-run] contrôle de taille : adb shell stat -c %s $EXT/jeux/$nom/luma.raw"; return 0; fi
  local remote
  remote=$(Q shell stat -c %s "$EXT/jeux/$nom/luma.raw")
  if [ "$ok" = 1 ] && [ "$remote" = "$(wc -c < "$src/luma.raw")" ]; then
    log "jeu poussé dans le stockage externe de l'application en $(( $(date +%s) - tp )) s"
    return 0
  fi
  log "écriture dans $EXT refusée ou incomplète : repli par run-as vers le stockage interne"
  A shell "rm -rf $EXT/jeux/$nom; rm -rf $TMP && mkdir -p $TMP/$nom" || return 1
  A push "$(winpath "$src/meta.json")" "$(winpath "$src/frames.jsonl")" "$(winpath "$src/luma.raw")" "$TMP/$nom/" || return 1
  A shell "run-as $PKG sh -c 'mkdir -p files/vq-bench/jeux/$nom && cp $TMP/$nom/meta.json $TMP/$nom/frames.jsonl $TMP/$nom/luma.raw files/vq-bench/jeux/$nom/'" || true
  A shell rm -rf "$TMP" || true
  remote=$(Q shell "run-as $PKG stat -c %s files/vq-bench/jeux/$nom/luma.raw")
  if [ "$remote" = "$(wc -c < "$src/luma.raw")" ]; then
    log "jeu copié dans le stockage interne de l'application en $(( $(date +%s) - tp )) s"
    return 0
  fi
  log "ÉCHEC : jeu absent du téléphone après les deux méthodes"
  return 1
}

# Résumé d'un rapport rapatrié ; code 4 si rapport en échec ou empreinte différente.
summary() {
  local dir="$1"
  py - "$dir" "$expect" <<'EOF' | tee -a "$journal" "$dir/resume.txt"
import json, os, sys
sys.stdout.reconfigure(newline=chr(10))
d, expect = sys.argv[1], sys.argv[2]
try:
    r = json.load(open(os.path.join(d, "rapport.json"), encoding="utf-8"))
except Exception as e:
    print(f"rapport illisible : {e}"); sys.exit(4)
def g(o, *ks):
    for k in ks:
        if not isinstance(o, dict) or o.get(k) is None: return None
        o = o[k]
    return o
def n(v, f="{:.1f}"):
    return "-" if v is None else f.format(v)
fin = r.get("final") or {}
s = fin.get("snapshot") or {}
p = s.get("pipeline") or {}
c = p.get("counters") or {}
L = p.get("latency_ms") or {}
m = r.get("mesures") or {}
rj = r.get("rejeu") or r.get("reel") or {}
print(f"--- {r.get('run_id')} : {r.get('nature')}")
print(f"ok {r.get('ok')} ; erreurs : {'; '.join(r.get('erreurs') or []) or 'aucune'}")
print(f"paramètres : {json.dumps(r.get('parametres'), ensure_ascii=False)}")
print(f"final : {fin.get('status')} ({fin.get('reason')})")
print(f"temps réel {'TENU' if p.get('realtime_held') else 'NON TENU'} : états {g(s,'states','decoded')} décodés, "
      f"{c.get('states_lost')} perdus ({c.get('states_never_seen')} jamais vus) ; blocs {g(s,'blocks','decoded')} / {g(s,'blocks','shown')}")
if r.get("reel"):
    print(f"soumission : codes {json.dumps(rj.get('codes'), ensure_ascii=False)} ; appel JNI max {n(rj.get('appel_jni_max_ms'),'{:.2f}')} ms")
else:
  print(f"rejeu : {rj.get('tours')} tours, {rj.get('images_soumises')} images en {n(rj.get('duree_s'))} s "
        f"({n(rj.get('cadence_obtenue_i_s'),'{:.2f}')} i/s) ; codes {json.dumps(rj.get('codes'), ensure_ascii=False)} ; "
        f"retard de soumission max {n(rj.get('retard_soumission_max_ms'),'{:.2f}')} ms ; appel JNI max {n(rj.get('appel_jni_max_ms'),'{:.2f}')} ms")
for k in ("submit", "front", "calib", "ldpc", "state_total", "ingest"):
    x = L.get(k) or {}
    print(f"  {k:<12} p50 {n(x.get('p50'),'{:7.2f}')} ms  p95 {n(x.get('p95'),'{:7.2f}')} ms  max {n(x.get('max'),'{:7.2f}')} ms  (n = {x.get('n')})")
q = p.get("queues") or {}
print("files max (moy.) : " + ", ".join(f"{k} {g(q,k,'max')} ({n(g(q,k,'mean'),'{:.2f}')}) / {g(q,k,'capacity')}" for k in ("input", "calib", "ldpc")))
print(f"fils occupés {n(p.get('busy_threads'),'{:.2f}')} ; processus : RSS {g(s,'process','rss_bytes')} o (pic {g(s,'process','rss_peak_bytes')}), "
      f"cœurs moyens {n(g(s,'process','cpu_cores_avg'),'{:.2f}')}, fils {g(s,'process','threads')}")
print("images par cœur : " + ", ".join(f"{x['core']}:{x['frames']}" for x in (g(s,'cpu','frames_by_core') or [])))
print(f"thermique {m.get('thermique_debut')} → {m.get('thermique_fin')} ; marge 10 s {n(m.get('marge_thermique_10s_debut'),'{:.2f}')} → "
      f"{n(m.get('marge_thermique_10s_fin'),'{:.2f}')} ; batterie {n((m.get('batterie_temperature_dc_debut') or 0)/10 if m.get('batterie_temperature_dc_debut') is not None else None)} → "
      f"{n((m.get('batterie_temperature_dc_fin') or 0)/10 if m.get('batterie_temperature_dc_fin') is not None else None)} °C ; "
      f"énergie CALCUL {n(m.get('energie_calc_j'))} J ({n(m.get('energie_calc_puissance_moyenne_w'),'{:.2f}')} W ; "
      f"facteur d'unité du courant {m.get('courant_facteur_unite')}{' ; ' + m['energie_calc_motif_null'] if m.get('energie_calc_motif_null') else ''}) ; "
      f"branché (EXTRA_PLUGGED) {m.get('branchement_debut')} → {m.get('branchement_fin')} ; en charge {m.get('en_charge_debut')} → {m.get('en_charge_fin')}")
cam = r.get("camera")
if cam:
    cc = g(cam, "compteurs") or {}
    print(f"caméra : départ {g(cam,'depart','phase_au_depart')}, verrous confirmés {g(cam,'depart','verrous_confirmes')}, fin {cam.get('phase_a_la_fin')} ; "
          f"images reçues {cc.get('images_received')}, cadence {n(cc.get('fps_64'),'{:.2f}')} i/s, échecs {cc.get('capture_failures')}, tampons perdus {cc.get('buffers_lost')}")
ff = fin.get("final_file")
if ff:
    print(f"fichier : {ff.get('safe_name')}, {ff.get('size')} octets, SHA-256 {ff.get('sha256')}, relu {ff.get('sha256_reread')}")
if r.get("reel"):
    t = s.get("throughput") or {}
    print(f"essai réel : arrêt « {r['reel'].get('arret')} » après {n(r['reel'].get('duree_s'))} s ; débit utile moyen "
          f"{n((t.get('verified_bytes_per_s_avg') or 0)/1024 if t.get('verified_bytes_per_s_avg') is not None else None)} Kio/s")
fp = s.get("fingerprint") or {}
dec = fp.get("decode_sha256")
print(f"empreinte_decodage {dec}")
bad = not r.get("ok")
if expect:
    same = dec == expect
    print(f"empreinte attendue {expect} : {'IDENTIQUE' if same else 'DIFFÉRENTE'}")
    bad = bad or not same
sys.exit(4 if bad else 0)
EOF
  return "${PIPESTATUS[0]}"
}

do_bench() {
  local secs="${pos[0]:-}" speed="${pos[1]:-}" cam="${pos[2]:-}"
  [[ "$secs" =~ ^[0-9]+$ ]] || { log "SECONDES : entier attendu"; return 64; }
  [[ "$speed" =~ ^[0-9]+([.][0-9]+)?$ ]] || { log "VITESSE : nombre attendu (1 = cadence capteur, 0 = libre)"; return 64; }
  case "$cam" in oui) cam=true ;; non) cam=false ;; *) log "caméra : oui ou non"; return 64 ;; esac
  [ -n "$run_id" ] || run_id="b$(date +%Y%m%d-%H%M%S)-s${secs}-v${speed}-$([ "$cam" = true ] && echo cam || echo nocam)$([ "$strict" = 1 ] && echo -strict)"
  [[ "$run_id" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$ ]] || { log "identifiant invalide : $run_id"; return 64; }
  [[ "$config" != *"'"* ]] || { log "--config : apostrophe interdite"; return 64; }
  device || return $?
  local extra=""
  [ -n "$config" ] && extra="$extra --es vq_config '$config'"
  [ "$strict" = 1 ] && extra="$extra --ez vq_strict true"
  # Délai : durée du rejeu à la vitesse demandée + préchargement, caméra et finalisation.
  local budget
  budget=$(py -c "import sys; s=$secs; v=$speed; print(int((s/v if v>0 else s) + 240))")
  log "-- banc $run_id : rejeu de « $nom », ${secs} s, vitesse $speed, caméra $cam"
  launch "am start -S -W -n $ACT --es vq_rejeu $nom --ei vq_secondes $secs --ef vq_vitesse $speed --ez vq_camera $cam --es vq_id $run_id$extra" "$budget"
}

# Essai réel devant l'écran émetteur : la caméra 4K alimente la session (aucun rejeu).
do_reel() {
  local secs="${pos[0]:-}"
  [[ "$secs" =~ ^[1-9][0-9]*$ ]] || { log "SECONDES : durée maximale de l'essai (entier > 0)"; return 64; }
  [ -n "$run_id" ] || run_id="r$(date +%Y%m%d-%H%M%S)-s${secs}"
  [[ "$run_id" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$ ]] || { log "identifiant invalide : $run_id"; return 64; }
  [[ "$config" != *"'"* ]] || { log "--config : apostrophe interdite"; return 64; }
  device || return $?
  local extra=""
  [ -n "$config" ] && extra=" --es vq_config '$config'"
  log "-- essai réel $run_id : caméra 4K → session, ${secs} s au plus (arrêt au fichier vérifié)"
  launch "am start -S -W -n $ACT --ez vq_reel true --ei vq_secondes $secs --es vq_id $run_id$extra" "$((secs + 240))"
}

# Lance l'intention du banc, attend rapport.json, rapatrie, résume.
launch() {
  local remote="$1" budget="$2"
  local dir="$out/$run_id"
  mkdir -p "$dir"
  if [ "$dry" = 0 ] && [ "$(Q shell "test -e $EXT/sorties/$run_id && echo oui")" = oui ]; then
    log "la sortie $run_id existe déjà sur le téléphone : autre --id"; return 64
  fi
  local tstamp=""
  [ "$dry" = 1 ] || tstamp=$(Q shell date "'+%m-%d %H:%M:%S.000'")
  probe avant "$dir"
  [ "$dry" = 1 ] || log "   adb shell $remote"
  A_to "$dir/am_start.txt" shell "$remote" || { log "ÉCHEC de am start (voir am_start.txt)"; return 1; }
  [ "$dry" = 1 ] || cat "$dir/am_start.txt" >> "$journal"
  if [ "$dry" = 0 ] && grep -qE 'Error|Exception|Permission Denial' "$dir/am_start.txt"; then
    log "ÉCHEC : intention refusée ($(grep -m1 -E 'Error|Exception|Permission Denial' "$dir/am_start.txt"))"; return 1
  fi
  if [ "$nowait" = 1 ]; then
    log "banc $run_id lancé sans attente : débrancher le câble USB pendant la mesure (courant de batterie = consommation),"
    log "puis, une fois rebranché après au moins $budget s : research/tools/ff1_rx_phone.sh pull $run_id"
    return 0
  fi
  if [ "$dry" = 1 ]; then
    A shell test -f "$EXT/sorties/$run_id/rapport.json"
    log "[dry-run] attente de rapport.json (au plus $budget s), puis rapatriement"
    pull_run "$run_id" "$dir"
    A shell "logcat -d -v time -T '<date>' -s VQ-Banc:V VQ-Mesures:V VQ-FastCamera:V VQ-Fast:V AndroidRuntime:E"
    return 0
  fi
  local t0 done=0; t0=$(date +%s)
  while [ $(( $(date +%s) - t0 )) -lt "$budget" ]; do
    if [ "$(Q shell "test -f $EXT/sorties/$run_id/rapport.json && echo oui")" = oui ]; then done=1; break; fi
    sleep 5
    if [ $(( ($(date +%s) - t0) % 60 )) -lt 5 ]; then log "   … $(( $(date +%s) - t0 )) s"; fi
  done
  local status=0
  if [ "$done" = 0 ]; then
    log "ÉCHEC : pas de rapport après $budget s ; arrêt de l'application (am force-stop $PKG)"
    A shell am force-stop "$PKG" || true
    status=1
  else
    log "rapport présent après $(( $(date +%s) - t0 )) s"
    sleep 2
  fi
  pull_run "$run_id" "$dir" || status=1
  A_to "$dir/logcat.txt" shell "logcat -d -v time -T '$tstamp' -s VQ-Banc:V VQ-Mesures:V VQ-FastCamera:V VQ-Fast:V AndroidRuntime:E" || true
  probe apres "$dir"
  if [ -f "$dir/rapport.json" ]; then
    summary "$dir" || { [ "$status" = 0 ] && status=4; }
  else
    log "rapport.json non rapatrié"
    status=1
  fi
  if [ -n "$SERIAL" ] && grep -rqF -- "$SERIAL" "$out"; then log "ÉCHEC : numéro de série retrouvé dans $out"; return 5; fi
  return "$status"
}

# Rapatrie les fichiers d'une sortie (pas le magasin de session : données du fichier transmis).
# Échec seulement si rapport.json manque (un banc refusé n'écrit ni trace ni mesures).
pull_run() {
  local id="$1" dir="$2" f st=0
  mkdir -p "$dir"
  for f in rapport.json etat.json trace.jsonl metriques.jsonl; do
    if ! A pull "$EXT/sorties/$id/$f" "$(winpath "$dir")/$f" >/dev/null; then
      log "   $f non rapatrié"
      [ "$f" = rapport.json ] && st=1
    fi
  done
  return "$st"
}

do_pull() {
  device || return $?
  local ids
  if [ -n "${pos[0]:-}" ]; then
    ids="${pos[0]}"
  elif [ "$dry" = 1 ]; then
    A shell ls "$EXT/sorties"; ids="<id>"
  else
    ids=$(Q shell ls "$EXT/sorties")
  fi
  local id st=0
  for id in $ids; do
    [[ "$id" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$ ]] || continue
    pull_run "$id" "$out/$id" || st=1
    if [ "$dry" = 0 ] && [ -f "$out/$id/rapport.json" ]; then summary "$out/$id" || { [ "$st" = 0 ] && st=4; }; fi
  done
  [ "$st" = 1 ] && log "rapatriement incomplet"
  if [ -n "$SERIAL" ] && grep -rqF -- "$SERIAL" "$out"; then log "ÉCHEC : numéro de série retrouvé dans $out"; return 5; fi
  log "rapatrié dans $out"
  return "$st"
}

do_clean() {
  device || return $?
  local what="$EXT/jeux $EXT/pret.json"
  [ "$sorties" = 1 ] && what="$EXT"
  A shell "rm -rf $what $TMP" || true
  A shell "run-as $PKG rm -rf files/vq-bench" || true
  if [ "$dry" = 1 ]; then A shell ls "$EXT/jeux"; return 0; fi
  if [ "$(Q shell "test -e $EXT/jeux && echo oui")" = oui ] || [ "$(Q shell "test -e $TMP && echo oui")" = oui ]; then
    log "ATTENTION : des fichiers du banc subsistent sur le téléphone ($EXT/jeux ou $TMP)"; return 5
  fi
  log "téléphone nettoyé : jeux supprimés$([ "$sorties" = 1 ] && echo ", sorties supprimées")"
  return 0
}

# Échec de l'installation ou de l'envoi pendant la campagne : le banc a pu créer pret.json et ses
# dossiers, et un jeu partiel (jusqu'à 206 Mio) peut rester sur le téléphone ; on nettoie avant de
# rendre le code (sauf prérequis absent ou usage : rien n'a été fait sur l'appareil).
campagne_abort() { # campagne_abort ÉTAPE CODE
  local what="$1" rc="$2"
  log "campagne interrompue : $what en échec (code $rc)"
  if [ "$rc" != 3 ] && [ "$rc" != 64 ]; then
    sorties=1
    if do_clean; then log "téléphone nettoyé après l'échec"
    else log "nettoyage NON vérifié : lancer research/tools/ff1_rx_phone.sh clean --sorties"; fi
  fi
  return "$rc"
}

do_campagne() {
  local st=0 rc
  do_install; rc=$?
  [ "$rc" = 0 ] || { campagne_abort "installation" "$rc"; return $?; }
  do_push; rc=$?
  [ "$rc" = 0 ] || { campagne_abort "envoi du jeu" "$rc"; return $?; }
  local saved_id="$run_id"
  run_id="${saved_id:-c$stamp}-strict"; strict=1; expect="$DECODE_EXTRAIT"; pos=(0 0 non)
  do_bench; rc=$?; [ "$rc" = 0 ] || st=$rc
  strict=0; expect=""
  run_id="${saved_id:-c$stamp}-x1-120s-sans-camera"; pos=(120 1 non); do_bench; rc=$?; [ "$rc" = 0 ] || st=$rc
  run_id="${saved_id:-c$stamp}-x1-120s-camera"; pos=(120 1 oui); do_bench; rc=$?; [ "$rc" = 0 ] || st=$rc
  run_id="${saved_id:-c$stamp}-x1-300s-camera"; pos=(300 1 oui); do_bench; rc=$?; [ "$rc" = 0 ] || st=$rc
  sorties=1
  do_clean || { [ "$st" = 0 ] && st=5; }
  log "campagne terminée : code $st ; sorties dans $out"
  return "$st"
}

case "$cmd" in
  install|push|bench|reel|pull|clean|campagne) ;;
  -h|--help|"") sed -n '2,/^set -uo pipefail/p' "$0"; exit 0 ;;
  *) echo "sous-commande inconnue : $cmd" >&2; sed -n '2,/^set -uo pipefail/p' "$0"; exit 64 ;;
esac
setup_adb
log "== research/tools/ff1_rx_phone.sh $cmd ($stamp) : sorties $out =="
"do_$cmd"
rc=$?
[ "$dry" = 1 ] && log "dry-run : rien n'a été exécuté"
exit "$rc"
