# Fonctions communes de lab-run.sh et bench-pull.sh (à SOURCER, pas à exécuter) : état du téléphone
# par adb, commandes vérifiées dans status.json, suppression contrôlée d'un jeu, attente de
# l'affichage de l'émetteur, ancres d'horloge. Variables attendues : SERIAL, PKG, HERE (research/lab/tools),
# fonction py (python -I -X utf8). Messages : PHONE_MSG (ce qu'il faut demander à l'utilisateur),
# PHONE_LINE (réponse de l'application).
#
# Règle : aucune commande n'est envoyée par diffusion (am broadcast) ; l'application n'exécute une
# diffusion que si son activité est au premier plan, sans erreur sinon (séance du 2026-12-03). Toute
# commande passe par `am start` (activité ramenée au premier plan) avec un req_id, et son effet est
# relu dans status.json (last_command), voire dans la liste des jeux (DELETE).
#
# Réglages (environnement, pour les tests surtout) : VQ_CMD_TIMEOUT (10 lectures de status.json),
# VQ_POLL (1 s), VQ_RECONNECT_WAIT (3 s), VQ_FG_WAIT (3 s), VQ_ADB_TIMEOUT (30 s : délai maximal de
# chaque appel adb COURT : état, status.json, dumpsys, liste, commande ; adb peut rester bloqué
# quand l'appareil passe « offline » ; les transferts longs ont leur propre garde, pull-capture.sh).

EXT_CAP=/sdcard/Android/data/${PKG:-com.vorqalux.lab}/files/captures
ADB_TIMEOUT=${VQ_ADB_TIMEOUT:-30}
# run (lab-run.sh) : consigne la commande, l'exécute ; un appel adb y reçoit le même délai maximal.
declare -F run > /dev/null || run() { if [ "$1" = adb ]; then timeout "$ADB_TIMEOUT" "$@"; else "$@"; fi; }
adb_s() { timeout "$ADB_TIMEOUT" adb -s "$SERIAL" "$@"; }
now_us() { local t=${EPOCHREALTIME//[.,]/}; echo "$t"; }

# « device », « offline », « unauthorized »… ou vide (appareil absent). get-state ne donne rien
# pour un appareil hors ligne : l'état est alors lu dans `adb devices`.
phone_state() {
  local st
  st=$(timeout 15 adb -s "$SERIAL" get-state 2> /dev/null | tr -d '\r' || true)
  [ -n "$st" ] || st=$(timeout 15 adb devices 2> /dev/null | tr -d '\r' | awk -v s="$SERIAL" '$1 == s { print $2; exit }' || true)
  echo "$st"
}

# 0 si l'appareil est « device » ; sinon UN `adb reconnect offline`, puis nouvel essai.
phone_reachable() {
  local st
  st=$(phone_state)
  [ "$st" = device ] && return 0
  echo "   téléphone $SERIAL : état « ${st:-absent} » ; adb reconnect offline (une fois)…" >&2
  timeout 20 adb reconnect offline > /dev/null 2>&1 || true
  sleep "${VQ_RECONNECT_WAIT:-3}"
  st=$(phone_state)
  [ "$st" = device ] && return 0
  PHONE_MSG="téléphone $SERIAL injoignable par adb (état « ${st:-absent} », même après « adb reconnect offline ») : DEMANDER à l'utilisateur de rebrancher le câble USB, de déverrouiller le téléphone et d'accepter le débogage USB s'il le demande ; puis relancer la même commande"
  return 1
}

# 0 si l'écran est allumé (dumpsys power : mWakefulness=Awake) et non verrouillé (dumpsys window).
# Écran éteint : un KEYCODE_WAKEUP est tenté une fois (sans effet sur un verrouillage par code).
phone_awake_unlocked() {
  local w kg
  w=$(adb_s shell dumpsys power 2> /dev/null | tr -d '\r' | grep -m1 -o 'mWakefulness=[A-Za-z]*' || true)
  if [ "$w" != mWakefulness=Awake ]; then
    echo "   écran du téléphone : ${w:-état illisible} ; réveil (KEYCODE_WAKEUP)…" >&2
    adb_s shell input keyevent KEYCODE_WAKEUP > /dev/null 2>&1 || true
    sleep 1
    w=$(adb_s shell dumpsys power 2> /dev/null | tr -d '\r' | grep -m1 -o 'mWakefulness=[A-Za-z]*' || true)
    if [ "$w" != mWakefulness=Awake ]; then
      PHONE_MSG="écran du téléphone éteint (${w:-dumpsys power illisible}) : la caméra est coupée et l'application gelée. DEMANDER à l'utilisateur d'allumer et de déverrouiller le téléphone, sans le déplacer ; puis relancer la même commande"
      return 1
    fi
  fi
  kg=$(adb_s shell dumpsys window 2> /dev/null | tr -d '\r' \
       | grep -ioE '(mKeyguardShowing|mShowingLockscreen|mDreamingLockscreen|isKeyguardShowing|keyguardShowing)=(true|false)' || true)
  if grep -qi '=true' <<<"$kg"; then
    PHONE_MSG="téléphone VERROUILLÉ (écran de verrouillage affiché) : la caméra est coupée. DEMANDER à l'utilisateur de déverrouiller le téléphone sans le déplacer (et de ne pas fermer l'application du labo) ; puis relancer la même commande"
    return 1
  fi
  [ -n "$kg" ] || echo "   (verrouillage non lisible dans dumpsys window : contrôle par l'activité au premier plan)" >&2
  return 0
}

phone_top() {
  adb_s shell dumpsys activity activities 2> /dev/null | tr -d '\r' \
    | grep -m1 -E 'topResumedActivity|mResumedActivity' | sed 's/^ *//' || true
}

# 0 si l'activité du labo est au premier plan ; sinon la relance (am start, sans commande) une fois.
phone_foreground() {
  local top
  top=$(phone_top)
  [[ "$top" == *"$PKG/.LabActivity"* ]] && return 0
  echo "   application du labo pas au premier plan (${top:-inconnu}) : relance…" >&2
  run adb -s "$SERIAL" shell am start -n "$PKG/.LabActivity" > /dev/null 2>&1 || true
  sleep "${VQ_FG_WAIT:-3}"
  top=$(phone_top)
  [[ "$top" == *"$PKG/.LabActivity"* ]] && return 0
  PHONE_MSG="l'application VORQALUX Lab Capture n'est pas au premier plan (au premier plan : ${top:-inconnu}) et ne revient pas par am start : DEMANDER à l'utilisateur de déverrouiller le téléphone et d'ouvrir « VORQALUX Lab Capture » (fermer le récepteur s'il est ouvert) ; puis relancer la même commande"
  return 1
}

# Préalable de chaque étape : joignable, allumé, déverrouillé, activité du labo au premier plan.
phone_ready() { phone_reachable && phone_awake_unlocked && phone_foreground; }

phone_status() { adb_s exec-out run-as "$PKG" cat files/status.json 2> /dev/null || true; }

# phone_cmd ACTION REQ_ID [extras…] : am start -a $PKG.ACTION, puis relit status.json jusqu'à ce
# que last_command.req_id = REQ_ID. Rend 0 (ACCEPTED), 1 (REFUSED), 2 (non pris en compte).
phone_cmd() {
  local action=$1 rid=$2 t=0 line
  shift 2
  run adb -s "$SERIAL" shell am start -n "$PKG/.LabActivity" -a "$PKG.$action" --es req_id "$rid" "$@" > /dev/null 2>&1 || true
  while :; do
    line=$(phone_status | py "$HERE/seance1/labstatus.py" --cmd "$rid" || echo NOSTATUS)
    case "$line" in
      ACCEPTED*) PHONE_LINE=${line#ACCEPTED }; return 0 ;;
      REFUSED*) PHONE_LINE=${line#REFUSED }; return 1 ;;
    esac
    t=$((t + 1))
    if [ "$t" -ge "${VQ_CMD_TIMEOUT:-10}" ]; then
      PHONE_LINE="commande $action ($rid) non prise en compte ($line)"
      return 2
    fi
    sleep "${VQ_POLL:-1}"
  done
}

# Plafond, occupé, libre (octets) et seq, lus dans un status.json republié (commande STATUS).
phone_disk() {
  local rid=st$(date +%H%M%S)$RANDOM
  phone_cmd STATUS "$rid" || return 1
  PHONE_DISK=$(phone_status | py "$HERE/seance1/labstatus.py" --disk)
  read -r DISK_CAP DISK_USED DISK_FREE _ <<<"$PHONE_DISK"
  [[ "$DISK_CAP" =~ ^[0-9]+$ && "$DISK_USED" =~ ^[0-9]+$ && "$DISK_FREE" =~ ^[0-9]+$ ]] || {
    PHONE_LINE="status.json sans champ disk lisible ($PHONE_DISK)"; return 1; }
}

# Noms des jeux présents sur le téléphone (stockage interne puis externe) ; 1 si pas de réponse.
phone_list_sets() {
  local a b
  a=$(adb_s exec-out "run-as $PKG sh -c 'ls files/captures 2>/dev/null; echo __FIN__'" 2> /dev/null | tr -d '\r') || return 1
  b=$(adb_s shell "ls $EXT_CAP 2>/dev/null; echo __FIN__" 2> /dev/null | tr -d '\r') || return 1
  grep -qx '__FIN__' <<<"$a" && grep -qx '__FIN__' <<<"$b" || return 1
  { grep -vx '__FIN__' <<<"$a"; grep -vx '__FIN__' <<<"$b"; } | grep -v '^$' || true
}

# « nom taille » des fichiers du jeu sur le téléphone (interne, sinon externe), comme pull-capture.sh.
# Rend 1 si le téléphone n'a pas répondu jusqu'au bout (marqueur __FIN__ absent : adb en échec,
# appareil débranché) : une liste VIDE n'est jamais confondue avec un échec de lecture.
phone_set_sizes() {
  local set=$1 a l
  a=$(adb_s exec-out "run-as $PKG sh -c 'cd files/captures/$set 2>/dev/null && stat -c \"%n %s\" *; echo __FIN__'" 2> /dev/null \
      | tr -d '\r') || true
  grep -qx '__FIN__' <<<"$a" || return 1
  l=$(grep -E '^[A-Za-z0-9._-]+ [0-9]+$' <<<"$a" || true)
  if [ -z "$l" ]; then
    a=$(adb_s shell "cd $EXT_CAP/$set 2>/dev/null && stat -c '%n %s' *; echo __FIN__" 2> /dev/null | tr -d '\r') || true
    grep -qx '__FIN__' <<<"$a" || return 1
    l=$(grep -E '^[A-Za-z0-9._-]+ [0-9]+$' <<<"$a" || true)
  fi
  printf '%s\n' "$l" | grep -v '^$' | sort || true
}

# Jeu en cours d'enregistrement d'après status.json (burst.set), « - » s'il n'y en a pas ; 1 si
# status.json est illisible.
phone_burst_set() {
  local b
  b=$(phone_status | py "$HERE/seance1/labstatus.py" --burst) || return 1
  [ -n "$b" ] && [ "$b" != NOSTATUS ] || return 1
  echo "$b"
}

# Bilan d'un jeu présent sur le téléphone, lu dans SES fichiers (status.json ne garde que la
# dernière rafale) : « complet [raison de fin] » (meta.json présent, stats.json sans "ok":false ;
# raison : finish_reason de stats.json), « partiel <raison> », ou 1 si illisible. Arguments : jeu,
# liste « nom taille » (phone_set_sizes).
phone_set_verdict() {
  local set=$1 listing=$2 stats reason=""
  if ! grep -q '^meta.json ' <<<"$listing"; then
    if grep -q '^meta.partial.json ' <<<"$listing"; then echo "partiel meta.partial.json (écriture interrompue)"
    else echo "partiel meta.json absent (rafale interrompue)"; fi
    return 0
  fi
  if grep -q '^stats.json ' <<<"$listing"; then
    stats=$(adb_s exec-out "run-as $PKG sh -c 'cat files/captures/$set/stats.json 2>/dev/null; echo; echo __FIN__'" 2> /dev/null | tr -d '\r') || true
    grep -qx '__FIN__' <<<"$stats" || return 1
    if ! grep -q '{' <<<"$stats"; then  # jeu du stockage externe
      stats=$(adb_s shell "cat $EXT_CAP/$set/stats.json 2>/dev/null; echo; echo __FIN__" 2> /dev/null | tr -d '\r') || true
      grep -qx '__FIN__' <<<"$stats" || return 1
    fi
    if grep -q '"ok": *false' <<<"$stats"; then
      echo "partiel stats.json en échec ($(sed -n 's/.*"error": *\("[^"]*"\).*/\1/p' <<<"$stats" | head -1))"
      return 0
    fi
    # Jeu complet mais peut-être ÉCOURTÉ (activité mise en arrière-plan, STOP) : raison de fin.
    reason=$(sed -n 's/.*"finish_reason": *"\([^"]*\)".*/\1/p' <<<"$stats" | head -1)
  fi
  echo "complet${reason:+ $reason}"
}

# Arrête la rafale du jeu SET si elle est en cours (STOP vérifié : burst.set n'est plus SET).
# Rend 0 (rien en cours, ou arrêtée), 1 (toujours en cours), 2 (status.json illisible).
phone_stop_if_recording() {
  local set=$1 b t=0
  b=$(phone_burst_set) || return 2
  [ "$b" = "$set" ] || return 0
  echo "   rafale $set EN COURS sur le téléphone : STOP…" >&2
  phone_cmd STOP "stop$(date +%H%M%S)$RANDOM" || true
  while [ "$t" -lt "${VQ_CMD_TIMEOUT:-10}" ]; do
    b=$(phone_burst_set) || b=""
    [ -n "$b" ] && [ "$b" != "$set" ] && return 0
    t=$((t + 1)); sleep "${VQ_POLL:-1}"
  done
  return 1
}

# Suppression CONTRÔLÉE d'un jeu : DELETE par am start, effet relu (status.json ET liste des jeux) ;
# sans effet : activité relancée, second essai. Rend 0 supprimé (absent de la liste), 1 toujours
# présent, 2 téléphone pas prêt (PHONE_MSG).
phone_delete() {
  local set=$1 try rc lst
  for try in 1 2; do
    phone_ready || return 2
    rc=0
    phone_cmd DELETE "d$(date +%Y%m%d%H%M%S)$try" --es set "$set" || rc=$?
    lst=$(phone_list_sets) || { PHONE_MSG="téléphone injoignable pendant le contrôle de la suppression de $set : rebrancher, relancer"; return 2; }
    if ! grep -qx -- "$set" <<<"$lst"; then
      [ "$rc" = 0 ] || PHONE_LINE="jeu absent de la liste (réponse : $PHONE_LINE)"
      return 0
    fi
    echo "   DELETE $set SANS EFFET (essai $try : $PHONE_LINE) ; l'application ignore une commande quand son activité n'est pas au premier plan : relance…" >&2
    run adb -s "$SERIAL" shell am start -n "$PKG/.LabActivity" > /dev/null 2>&1 || true
    sleep "${VQ_FG_WAIT:-3}"
  done
  PHONE_MSG="le jeu $set est TOUJOURS sur le téléphone après deux DELETE (application gelée ? téléphone verrouillé ?) : demander de déverrouiller le téléphone, puis relancer --finish (le jeu local vérifié est gardé)"
  return 1
}

# tx_wait_display PID JOURNAL SORTIE DÉLAI MAX EXIGER : attend que lab-tx AFFICHE.
# Signe d'affichage : ligne « "type":"first_present" » (ou « present ») dans le journal --log, ou
# ligne « lab-tx : première image présentée » sur sa sortie (lab-tx du lot C, 2026-12-03 : lignes
# start et first_present vidées sur disque dès leur écriture). Un lab-tx qui a vidé sa ligne
# « start » sait donner ce signe : on l'attend jusqu'à MAX s (TXWAIT_HOW=signe, ou échec 2). Un
# lab-tx plus ancien tamponne tout son journal (1 Mio, ≈ 20 s à 120 Hz) : on poursuit après
# DÉLAI s (TXWAIT_HOW=délai). EXIGER=1 : signe obligatoire dans tous les cas. MARGE : attente
# après le signe (lab-run.sh --tx-margin, défaut 0,5 s ; --tx-delay n'a alors plus d'effet). Rend
# 1 si lab-tx s'arrête.
tx_wait_display() {
  local pid=$1 log=$2 out=$3 delay=$4 max=$5 need=${6:-0} margin=${7:-${VQ_TX_SIGN_MARGIN:-0.5}} t0 el lim
  t0=$(now_us)
  while :; do
    lim=$delay
    if [ "$need" = 1 ] || { [ -f "$log" ] && grep -q '"type":"start"' "$log"; }; then lim=$max; need=1; fi
    if ! kill -0 "$pid" 2> /dev/null; then TXWAIT_HOW=arrêt; return 1; fi
    if { [ -f "$log" ] && grep -qE '"type":"(first_present|present)"' "$log"; } \
       || { [ -f "$out" ] && grep -qE 'lab-tx : première (image présentée|présentation)' "$out"; }; then
      TXWAIT_HOW=signe
      TXWAIT_S=$(awk -v a="$t0" -v b="$(now_us)" 'BEGIN { printf "%.1f", (b - a) / 1e6 }')
      sleep "$margin"
      return 0
    fi
    el=$(( ($(now_us) - t0) / 1000 ))
    if [ "$el" -ge "$(awk -v s="$lim" 'BEGIN { printf "%d", s * 1000 }')" ]; then
      TXWAIT_S=$(awk -v ms="$el" 'BEGIN { printf "%.1f", ms / 1000 }')
      if [ "$need" = 1 ]; then TXWAIT_HOW=aucun; return 2; fi
      TXWAIT_HOW=délai
      return 0
    fi
    sleep 0.2
  done
}

# Ancres d'horloge après une rafale : 3 encadrements de /proc/uptime du téléphone (CLOCK_BOOTTIME =
# horloge des horodatages capteur REALTIME) par l'heure du PC, elapsed_ms de status.json (contrôle
# croisé), ancre QPC ↔ heure du PC (journal lab-tx). Écrit un JSON (sessiontool.py txcheck).
clock_sample() {
  local out=$1 i b a up samples="" st stpc anchor
  for i in 1 2 3; do
    b=$(now_us)
    up=$(adb_s shell cat /proc/uptime 2> /dev/null | tr -d '\r' | head -1 || true)
    a=$(now_us)
    [[ "$up" =~ ^[0-9.]+ ]] && samples+="{\"pc_before_ns\":${b}000,\"pc_after_ns\":${a}000,\"uptime\":\"$up\"},"
  done
  stpc=$(now_us)
  st=$(phone_status | py -c 'import json,sys
try: print(int(json.load(sys.stdin).get("elapsed_ms")))
except Exception: print("null")' 2> /dev/null || echo null)
  anchor=$(py "$HERE/seance1/sessiontool.py" qpc-anchor 2> /dev/null || true)
  [[ "$anchor" == \{* ]] || anchor='{}'
  printf '{"phone_samples":[%s],"status_elapsed_ms":%s,"status_pc_ns":%s000,"qpc_anchor":%s}\n' \
    "${samples%,}" "${st:-null}" "$stpc" "$anchor" > "$out"
}
