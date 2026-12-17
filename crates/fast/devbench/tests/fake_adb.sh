#!/usr/bin/env bash
# FAUX adb pour éprouver research/tools/ff1_bench_phone.sh SANS téléphone (aucun appareil, aucun réseau).
#
#   FAKE_ROOT=/d/dev/VORQALUX/work/ff1/banc_v2/fakephone FAKE_BIN=<prep>/bin/vq_fast_bench.exe \
#     research/tools/ff1_bench_phone.sh run --adb crates/fast/devbench/tests/fake_adb.sh
#   (scénarios complets : crates/fast/devbench/tests/bench_phone_test.sh)
#
# Un « téléphone » est simulé par le dossier FAKE_ROOT : /data/local/tmp y est réécrit en
# $FAKE_ROOT/data/local/tmp dans les commandes `shell`, `push` et `pull`, qui s'exécutent
# LOCALEMENT ; /sys/devices/system/cpu est réécrit en $FAKE_ROOT/sys/devices/system/cpu dans les
# commandes et dans les scripts .sh poussés (fausses fréquences : deux groupes de cœurs). Le
# binaire poussé sous le nom vq_fast_bench est le binaire Windows (FAKE_BIN, bin/vq_fast_bench.exe
# de la préparation) : il est copié en vq_fast_bench_windows.exe, avec un lanceur vq_fast_bench.
# Les commandes Android absentes de Git Bash sont simulées dans $FAKE_ROOT/fakebin : dumpsys
# (battery avec lignes d'historique, thermalservice), pidof et pkill (par NOM, limités aux
# processus du faux téléphone ; `pkill -f` est REFUSÉ, code 99 : il tuerait le shell distant).
#
# Le faux appareil a un numéro de série de test (FAKE0SERIAL0123) que le script doit masquer
# partout : `devices`, `get-serialno` et les messages d'erreur le contiennent.
#
# Variables : FAKE_ROOT (obligatoire), FAKE_BIN (binaire Windows à substituer au binaire Android
# poussé), FAKE_DEVICES (nombre d'appareils listés, 1 par défaut ; 0 ou 2 pour éprouver les refus),
# FAKE_ABI (arm64-v8a par défaut), FAKE_FAIL_PULL=1 (échec des pull), FAKE_PULL_DELAY=S (chaque
# pull attend S secondes : rapatriement lent, pour éprouver un second signal), FAKE_FAIL_MATCH=MOTIF
# (toute commande `shell` contenant MOTIF échoue, code 1), FAKE_CUT_ON=MOTIF (la première
# commande `shell` contenant MOTIF COUPE la liaison : elle et toutes les suivantes échouent comme
# un câble débranché, jusqu'à suppression de $FAKE_ROOT/.coupure). Fichiers d'état :
# $FAKE_ROOT/.coupure (liaison coupée), $FAKE_ROOT/alimentation (USB, AC ou non : source
# d'alimentation rapportée par dumpsys battery ; USB par défaut), $FAKE_ROOT/.appels (journal des
# appels).
set -uo pipefail
unset MSYS_NO_PATHCONV
: "${FAKE_ROOT:?FAKE_ROOT exigé}"
SERIAL=FAKE0SERIAL0123
devices="${FAKE_DEVICES:-1}"
mkdir -p "$FAKE_ROOT/data/local/tmp"
root_u=$(cygpath -u "$FAKE_ROOT" 2>/dev/null || printf '%s' "$FAKE_ROOT")
map() {
  local s="$1"
  s="${s//\/data\/local\/tmp/$FAKE_ROOT/data/local/tmp}"
  printf '%s' "${s//\/sys\/devices\/system\/cpu/$FAKE_ROOT/sys/devices/system/cpu}"
}
printf '%s\n' "$*" >> "$FAKE_ROOT/.appels"

# Faux /sys : deux groupes de cœurs. Dans une fonction : `set --` n'y touche pas aux arguments
# de ce faux adb.
policy() { # numéro cœurs… max_nominal max_permis courante
  local d="$FAKE_ROOT/sys/devices/system/cpu/cpufreq/policy$1" cpus=""
  shift
  mkdir -p "$d"
  while [ $# -gt 3 ]; do cpus="$cpus $1"; shift; done
  echo "${cpus# }" > "$d/related_cpus"; echo "$1" > "$d/cpuinfo_max_freq"
  echo "$2" > "$d/scaling_max_freq"; echo "$3" > "$d/scaling_cur_freq"
}
if [ ! -d "$FAKE_ROOT/sys/devices/system/cpu/cpufreq" ]; then
  policy 0 0 1 2 3 1959000 1536000 768000
  policy 4 4 5 6 1824000 1632000 1056000
fi

# Fausses commandes Android.
fb="$FAKE_ROOT/fakebin"
if [ ! -x "$fb/pkill" ]; then
  mkdir -p "$fb"
  cat > "$fb/dumpsys" <<EOF
#!/usr/bin/env bash
case "\${1:-}" in
  battery)
    a=\$(cat "$FAKE_ROOT/alimentation" 2>/dev/null || echo USB)
    echo "Current Battery Service state:"
    echo "  AC powered: \$([ "\$a" = AC ] && echo true || echo false)"
    echo "  USB powered: \$([ "\$a" = USB ] && echo true || echo false)"
    echo "  Wireless powered: false"
    echo "  Dock powered: false"
    echo " Time when the latest updated value of the voltage was sent via battery changed broadcast: 0"
    echo "  status: \$([ "\$a" = non ] && echo 3 || echo 2)"
    echo "  level: 64"
    echo "  voltage: 4044"
    echo "  temperature: 369"
    echo "  current now: 422"
    echo "12-05 09:32:06.469  Sending ACTION_BATTERY_CHANGED: level:58, status:2, ac:true, usb:false (ligne d'historique, à ne pas relever)"
    ;;
  thermalservice)
    echo "IsStatusOverride: false"
    echo "Thermal Status: 1"
    echo "Cached temperatures:"
    echo "	Temperature{mValue=50.0, mType=0, mName=AP, mStatus=0}"
    echo "	Temperature{mValue=36.6, mType=2, mName=BAT, mStatus=0}"
    echo "	Temperature{mValue=42.1, mType=12, mName=CP, mStatus=0}"
    echo "Current temperatures from HAL:"
    echo "	Temperature{mValue=47.3, mType=0, mName=AP, mStatus=0}"
    echo "	Temperature{mValue=36.9, mType=2, mName=BAT, mStatus=0}"
    echo "	Temperature{mValue=38.2, mType=3, mName=SKIN, mStatus=0}"
    echo "	Temperature{mValue=0.0, mType=2, mName=SUBBAT, mStatus=0}"
    ;;
  *) echo "faux dumpsys : service non simulé : \$*" >&2; exit 1 ;;
esac
EOF
  # Processus du faux téléphone dont le NOM est \$1 (le binaire Windows s'appelle
  # vq_fast_bench_windows) ; jamais ceux d'un autre banc de la machine.
  cat > "$fb/pidof" <<EOF
#!/usr/bin/env bash
r=\$(ps | awk -v root="$root_u/" -v n="\$1" 'index(\$NF, root) == 1 { b = \$NF; sub(/.*\\//, "", b); sub(/\\.exe\$/, "", b); if (b == n || b == n "_windows") print \$1 }')
[ -n "\$r" ] && echo \$r
EOF
  cat > "$fb/pkill" <<EOF
#!/usr/bin/env bash
if [ "\${1:-}" = -f ]; then echo "faux pkill : -f REFUSÉ (tuerait le shell distant porteur de la commande)" >&2; exit 99; fi
p=\$("$fb/pidof" "\$1") || exit 1
kill \$p
EOF
  chmod +x "$fb/dumpsys" "$fb/pidof" "$fb/pkill"
fi

cut() {
  echo "error: device '$SERIAL' not found" >&2
  exit 1
}
[ -e "$FAKE_ROOT/.coupure" ] && [ "${1:-}" != version ] && [ "${1:-}" != devices ] && cut

case "${1:-}" in
  version) echo "Android Debug Bridge version 0.0.0 (FAUX adb de test)" ;;
  devices)
    echo "List of devices attached"
    if [ ! -e "$FAKE_ROOT/.coupure" ]; then
      for i in $(seq 1 "$devices"); do printf '%s%s\tdevice\n' "$SERIAL" "$([ "$i" = 1 ] || echo "$i")"; done
    fi
    echo ;;
  get-serialno) echo "$SERIAL" ;;
  get-state) [ "$devices" -ge 1 ] && echo device || { echo "error: no devices/emulators found" >&2; exit 1; } ;;
  shell)
    shift
    c="$*"
    if [ -n "${FAKE_CUT_ON:-}" ] && [[ "$c" == *"$FAKE_CUT_ON"* ]]; then
      : > "$FAKE_ROOT/.coupure"; cut
    fi
    if [ -n "${FAKE_FAIL_MATCH:-}" ] && [[ "$c" == *"$FAKE_FAIL_MATCH"* ]]; then
      echo "faux adb ($SERIAL) : échec simulé de « $FAKE_FAIL_MATCH »" >&2; exit 1
    fi
    case "$c" in
      "getprop ro.product.cpu.abi") echo "${FAKE_ABI:-arm64-v8a}"; exit 0 ;;
      "df -k /data/local/tmp")
        echo "Filesystem 1K-blocks Used Available Use% Mounted on"
        echo "/dev/block/fake 100000000 1000000 99000000 1% /data"; exit 0 ;;
    esac
    c=$(map "$c")
    PATH="$fb:$PATH" bash -c "$c"
    ;;
  push)
    shift
    args=("$@")
    dst=$(map "${args[-1]}")
    unset 'args[-1]'
    for s in "${args[@]}"; do
      if [[ "$dst" == */ ]]; then t="$dst$(basename "$s")"; else t="$dst"; fi
      if [ "$(basename "$t")" = vq_fast_bench ]; then
        # Pas de « vq_fast_bench.exe » à côté du lanceur : sous MSYS, écrire « vq_fast_bench »
        # écraserait « vq_fast_bench.exe » (lanceur qui se relancerait lui-même sans fin).
        cp "${FAKE_BIN:?FAKE_BIN exigé}" "${t}_windows.exe"
        printf '#!/usr/bin/env bash\nexec "%s_windows.exe" "$@"\n' "$t" > "$t"
      elif [[ "$t" == *.sh ]]; then
        # Scripts poussés : chemins de /sys réécrits vers le faux /sys (copie, source intacte).
        map "$(cat "$s")" > "$t" && printf '\n' >> "$t" \
          || { echo "adb: error: failed to copy '$s' to '$SERIAL:${args[-1]:-?}'" >&2; exit 1; }
      else
        cp "$s" "$t" || { echo "adb: error: failed to copy '$s' to '$SERIAL:${args[-1]:-?}'" >&2; exit 1; }
      fi
      echo "$s: 1 file pushed (FAUX adb)"
    done ;;
  pull)
    [ "${FAKE_FAIL_PULL:-0}" = 1 ] && { echo "adb: error: device '$SERIAL' not found" >&2; exit 1; }
    [ -z "${FAKE_PULL_DELAY:-}" ] || sleep "$FAKE_PULL_DELAY"
    src=$(map "$2"); dst="$3"
    cp -r "$src" "$dst" && echo "$2: 1 file pulled (FAUX adb)" ;;
  *) echo "faux adb : commande non simulée : $*" >&2; exit 1 ;;
esac
