# Fonctions de conduite de la SÉANCE H (à SOURCER, pas à exécuter), téléphone TENU À LA MAIN.
# Mode d'emploi : docs/reports/H_seance_mode_emploi.md ; registre : docs/reports/data/h_seance/.
# Reprend les fonctions de la séance G (lab/tools/seanceG/conduite_G.sh : dire, cadrer, cap, fin, reste,
# emission_etat, emission_arreter, masque) avec le plan des prises du volet B (plan_H_lab.tsv) et ajoute :
#
#   emission_H <A|B20|B32> [go]   sans « go » : avertissement et commande, RIEN n'est lancé (code 3) ;
#                                 avec « go » (donné par le propriétaire) : émission continue PLEIN ÉCRAN,
#                                 programme G-C, tenue 6 ; A : gA_12m.bin, M = 20 (étiquette H-A-MR pendant la
#                                 mise en route) ; B20 / B32 : gC_512k.bin
#   module_courant <M> <fichier>  l'émission courante est-elle vivante, de module M, avec ce fichier ? (0 ou 29)
#   mise_en_route_A <courte|complete>  HORS REGISTRE (avant le gel) : installation, capture seule de la
#                                 combinaison 3840 × 2160 + 1920 × 1080, un essai de décodage par configuration,
#                                 puis règle écrite de durée d'essai et de repli (analyse_H_A.py --mise-en-route)
#   comparaison_A <principal|secondaire> [--depuis K]  bloc COMPTÉ (registre FIGÉ) : pour chaque essai du bloc,
#                                 émission contrôlée, attente thermique, annonce, pause, mc_rx_phone.sh essai
#                                 (copie figée), classement immédiat ; « jamais visé » refait une fois ; arrêt
#                                 sur refus (31), sur deux échecs techniques de suite d'une configuration (30),
#                                 sur émission absente (23) ; essais.tsv et bilan (analyse_H_A.py)
#   cadrer_H <étape> / cap_H <étape>  module contrôlé (« M = 20 » ou « M = 32 » du plan) ; cap_H exige le
#                                 registre FIGÉ (phase comptée)
#   place_H                       place libre du dossier de séance et variante permise (règle de place)
#   nettoyer_H                    à l'accueil : mc_rx_phone.sh clean (identifiants d'essai fixes)
#   analyse_A [courte|complete]   APRÈS le volet A : un seul appel de analyse_H_A.py sur TOUS les blocs volet_A-*
#   decoder_B <étape…>            APRÈS la séance, aucune émission vivante : décodages du verdict, admission par
#                                 type (ff1-run) et référence G, une prise à la fois
#   etat_seance_H                 état des émissions, des prises, du volet A et de la place
#
# Chaque fonction finit par UNE ligne « … ; code N ». VQ_H_DRY=1 (essais à blanc) : mc_rx_phone.sh reçoit
# --dry-run et le faux adb VQ_H_FAKE_ADB, aucune attente ni pause ; les classes des essais sont lues dans
# VQ_H_CLASSES (liste séparée par des virgules) au lieu des rapports ; decoder_B imprime ses commandes.

H_HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
H_HERE=$(cygpath -m "$H_HERE" 2> /dev/null || echo "$H_HERE")
# shellcheck source=../seanceG/conduite_G.sh
. "$H_HERE/../seanceG/conduite_G.sh"
H_PROG=c2:3x4,c2:2x3,c4:3x4,c8:0x5
H_ANALYSE=$H_HERE/analyse_H_A.py
H_K=0

_h_reg() { # _h_reg <expression python sur r> : valeur lue dans le registre de la séance
  python -I -B -X utf8 -c 'import json, sys; r = json.load(open(sys.argv[1], encoding="utf-8")); v = eval(sys.argv[2]); print("\n".join(map(str, v)) if isinstance(v, list) else v)' "$VQ_REGISTRE" "$1" | tr -d '\r'
}
_h_dry() { [ "${VQ_H_DRY:-0}" = 1 ]; }

# Actions COMPTÉES (comparaison_A, cap_H) : registre FIGÉ et phase comptée exigés (sauf essai à blanc).
_h_compte_permis() {
  _h_dry && return 0
  [ "${VQ_H_SIMULATION:-0}" = 1 ] && return 0
  local st
  [ "${VQ_H_PHASE:-}" = comptee ] || { echo "$1 : phase de MISE EN ROUTE : rien n'est compté avant le gel (geler, puis preparer_seance_H.sh finaliser sans --mise-en-route) ; code 32"; return 32; }
  st=$(_h_reg "r['statut']")
  [ "$st" = "FIGÉ" ] || { echo "$1 : registre $st (pas FIGÉ) : rien n'est compté ; code 32"; return 32; }
}

emission_H() {
  _g_need emission_H || return $?
  local quoi=$1 go=$2 file mod lab disp rc=0
  case "$quoi" in
    A) file=gA_12m.bin mod=20 lab=H-A; [ "${VQ_H_PHASE:-}" = mise_en_route ] && lab=H-A-MR ;;
    B20) file=gC_512k.bin mod=20 lab=H-B20 ;;
    B32) file=gC_512k.bin mod=32 lab=H-B32 ;;
    *) echo "emission_H <A|B20|B32> [go] ; code 2"; return 2 ;;
  esac
  [ -z "$go" ] || [ "$go" = go ] || { echo "emission_H : second argument « go » ou rien ; code 2"; return 2; }
  disp=${VQ_G_DISPLAY:-$(sed -n 's/^DISPLAY_A=\([0-9]*\)\r\{0,1\}$/\1/p' "$VQLAB_SESSION/session.env" 2> /dev/null | tail -1)}
  [ -n "$disp" ] || { echo "emission_H : écran A inconnu (DISPLAY_A de session.env) ; code 2"; return 2; }
  _g _g_py "$G_EMI" start --session "$VQLAB_SESSION" --program "$H_PROG" --hold 6 --module "$mod" \
    --file "$VQLAB_SESSION/$file" --display "$disp" --label "$lab" --countdown "${VQ_G_COUNTDOWN:-3}" ${go:+--go} || rc=$?
  case "$rc" in
    0) echo "emission_H $quoi : émission continue $lab lancée et vivante ($file, M = $mod) ; code 0" ;;
    3) echo "emission_H $quoi : RIEN lancé : dire l'avertissement (plein écran, scintillement), attendre le « go » écrit, puis « emission_H $quoi go » ; code 3" ;;
    *) echo "emission_H $quoi : RIEN n'émet (voir ci-dessus) ; code $rc" ;;
  esac
  return "$rc"
}

module_courant() {
  _g_need module_courant || return $?
  local m=$1 f=$2 out rc=0
  out=$(_g_py - "$VQLAB_SESSION" "$m" "$f" <<'EOF'
import json, os, sys
s, m, f = sys.argv[1:4]
try:
    eid = open(os.path.join(s, "emission_courante"), encoding="utf-8").read().strip()
    em = json.load(open(os.path.join(s, "emissions", eid, "emission.json"), encoding="utf-8"))
except (OSError, ValueError):
    print("aucune émission courante lisible"); sys.exit(29)
mod, nom = str(em.get("module")), (em.get("file") or {}).get("name")
if mod != m or nom != f:
    print(f"émission {eid} : M = {mod}, {nom} ≠ attendu M = {m}, {f}"); sys.exit(29)
print(f"émission {eid} : M = {mod}, {nom}")
EOF
  ) || rc=$?
  if [ "$rc" = 0 ]; then
    _g _g_py "$G_EMI" etat --session "$VQLAB_SESSION" > /dev/null 2>&1 || { out="$out, mais pas VIVANTE (emission_etat)"; rc=29; }
  fi
  echo "module_courant : $(printf '%s' "$out" | tr -d '\r') ; code $rc"
  return "$rc"
}

_h_module_etape() { # module (20 ou 32) lu dans la description du plan
  _g_ligne "$1" | cut -f16 | sed -n 's/.*M = \([0-9][0-9]*\),.*/\1/p'
}

cadrer_H() {
  _g_need cadrer_H || return $?
  local step=$1 m
  m=$(_h_module_etape "$step")
  [ -n "$m" ] || { echo "cadrer_H : étape « $step » absente du plan ou sans module ; code 2"; return 2; }
  module_courant "$m" gC_512k.bin > /dev/null || { echo "cadrer_H $step : émission courante absente ou différente (M = $m, gC_512k.bin attendus) : RIEN n'est filmé ; code 29"; return 29; }
  cadrer "$@"
}

cap_H() {
  _g_need cap_H || return $?
  local step=$1 m
  _h_compte_permis cap_H || return $?
  m=$(_h_module_etape "$step")
  [ -n "$m" ] || { echo "cap_H : étape « $step » absente du plan ou sans module ; code 2"; return 2; }
  module_courant "$m" gC_512k.bin > /dev/null || { echo "cap_H $step : émission courante absente ou différente (M = $m, gC_512k.bin attendus) : RIEN n'est filmé ; code 29"; return 29; }
  cap "$@"
}

_h_nom_parle() {
  case "$1" in
    R) echo "capteur principal 4 K seul" ;; M) echo "principal 4 K et grand-angle" ;;
    S) echo "capteur principal 1080 seul" ;; P) echo "deux capteurs en 1080" ;; *) echo "$1" ;;
  esac
}

_h_adb() {
  if [ -n "${VQ_H_ADB:-}" ]; then echo "$VQ_H_ADB"; return 0; fi
  ( . "$H_GEL/tools/env.sh" > /dev/null 2>&1; echo "${ANDROID_HOME:-}/platform-tools/adb" )
}

# Attente thermique (lecture seule, dumpsys thermalservice) : statut ≤ max, au plus att s ; tracée.
_h_thermique() {
  local d=$1 max=$2 att=$3 t0 st w adb
  mkdir -p "$d"
  if _h_dry; then echo '{"simulation": true}' > "$d/attente_thermique.json"; return 0; fi
  adb=$(_h_adb)
  t0=$(date +%s)
  while :; do
    st=$(MSYS_NO_PATHCONV=1 timeout 60 "$adb" shell dumpsys thermalservice 2> /dev/null | tr -d '\r' | awk -F': *' '/^Thermal Status:/ { print $2; exit }')
    w=$(( $(date +%s) - t0 ))
    if [[ "$st" =~ ^[0-9]+$ ]] && [ "$st" -le "$max" ]; then
      printf '{"statut_thermique": %s, "seuil": %s, "attente_s": %s, "depasse": false}\n' "$st" "$max" "$w" > "$d/attente_thermique.json"; return 0
    fi
    if [ "$w" -ge "$att" ]; then
      printf '{"statut_thermique": "%s", "seuil": %s, "attente_s": %s, "depasse": true}\n' "${st:-?}" "$max" "$w" > "$d/attente_thermique.json"; return 0
    fi
    sleep 10
  done
}

# Un essai : _h_essai_A <out> <config|capture> <id> <compte> <i> <n> ; classe dans H_CLASSE ; ligne dans essais.tsv.
_h_essai_A() {
  local out=$1 cfg=$2 id=$3 compte=$4 i=$5 n=$6 caps tailles fils rc=0 av ap q=""
  local dry=() args=()
  _h_dry && dry=(--dry-run --adb "${VQ_H_FAKE_ADB:?VQ_H_FAKE_ADB exigé avec VQ_H_DRY=1}")
  av=$(module_courant 20 gA_12m.bin > /dev/null 2>&1 && echo vivante || echo ABSENTE)
  if [ "$cfg" = capture ]; then
    caps=0,1 tailles=1920x1080,3840x2160 fils=""
    args=(--secondes 20)
  else
    caps=$(_h_reg "r['volet_A']['configurations']['$cfg']['capteurs']")
    tailles=$(_h_reg "r['volet_A']['configurations']['$cfg']['tailles']")
    fils=$(_h_reg "r['volet_A']['configurations']['$cfg']['fils']")
    mapfile -t args < <(_h_reg "r['volet_A']['commande_essai']")
    args+=(--fils "$fils")
  fi
  _h_thermique "$out/$id" "$(_h_reg "r['volet_A']['regles']['thermique_max']")" "$(_h_reg "r['volet_A']['regles']['attente_max_s']")"
  dire "Essai $i sur $n : $(_h_nom_parle "$cfg"). Replacez-vous, puis visez l'écran." &
  _h_dry || sleep "$(_h_reg "r['volet_A']['regles']['pause_entre_s']")"
  echo "-- essai $i/$n : $cfg ($id, $compte)"
  bash "$MC" essai "$caps" --tailles "$tailles" --libelle "$cfg-$i" --id "$id" --out "$out" "${args[@]}" "${dry[@]}" 2>&1 \
    | tr -d '\r' | masque | sed 's/^/   /'
  rc=${PIPESTATUS[0]}
  if [ "$cfg" = capture ]; then
    H_CLASSE=-
  elif _h_dry; then
    H_K=$((H_K + 1))
    H_CLASSE=$(cut -d, -f"$H_K" <<<"${VQ_H_CLASSES:-}")
    H_CLASSE=${H_CLASSE:-technique}
  else
    read -r H_CLASSE q < <(_g_py "$H_ANALYSE" --classer "$out/$id" --registre "$VQ_REGISTRE" --config "$cfg" | tr -d '\r')
  fi
  ap=$(module_courant 20 gA_12m.bin > /dev/null 2>&1 && echo vivante || echo ABSENTE)
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$i" "${H_BLOC:-}" "$cfg" "$id" "$compte" "$H_CLASSE" "$av" "$ap" \
    "$(date +%H:%M:%S)" "$rc" >> "$out/essais.tsv"
  echo "   essai $id : classe $H_CLASSE, mc_rx_phone.sh code $rc, émission $av → $ap"
}

_h_nouveau_dossier() { # dossier : refuse s'il existe ; écrit l'en-tête d'essais.tsv
  [ -e "$1" ] && { echo "$1 existe déjà"; return 1; }
  mkdir -p "$1" && printf 'ordre\tbloc\tconfig\tid\tcompte\tclasse\temission_avant\temission_apres\theure\tcode\n' > "$1/essais.tsv"
}

_h_installer() { # dossier
  local dry=()
  _h_dry && dry=(--dry-run --adb "$VQ_H_FAKE_ADB")
  bash "$MC" install --apk "$VQ_APK" --out "$1" "${dry[@]}" 2>&1 | tr -d '\r' | masque | sed 's/^/   /'
  return "${PIPESTATUS[0]}"
}

mise_en_route_A() {
  _g_need mise_en_route_A || return $?
  local v=$1 out cfgs c k=0 n rc=0
  case "$v" in courte|complete) ;; *) echo "mise_en_route_A <courte|complete> ; code 2"; return 2 ;; esac
  [ -f "${MC:-}" ] && [ -f "${VQ_APK:-}" ] || { echo "mise_en_route_A : MC ou VQ_APK absent (env_H.sh) ; code 2"; return 2; }
  module_courant 20 gA_12m.bin > /dev/null || { echo "mise_en_route_A : émission H-A-MR absente ou différente : rien n'est lancé ; code 29"; return 29; }
  out=$VQLAB_SESSION/mise_en_route
  _h_nouveau_dossier "$out" > /dev/null || { echo "mise_en_route_A : $out existe déjà ; code 1"; return 1; }
  dire "Mise en route : rien ne compte encore. Suivez l'écran du téléphone."
  _h_installer "$out" || { echo "mise_en_route_A : installation en échec : volet A NON lancé (registre) ; code 1"; return 1; }
  mapfile -t cfgs < <(_h_reg "r['volet_A']['mise_en_route']['$v']")
  n=$(( ${#cfgs[@]} + 1 ))
  H_BLOC=mise_en_route
  _h_essai_A "$out" capture H-MR-1-capture mise_en_route 1 "$n"
  for c in "${cfgs[@]}"; do
    k=$((k + 1))
    _h_essai_A "$out" "$c" "H-MR-$((k + 1))-$c" mise_en_route "$((k + 1))" "$n"
  done
  wait
  _h_dry || { _g_py "$H_ANALYSE" --mise-en-route "$out" --registre "$VQ_REGISTRE" | tr -d '\r' | tee "$out/resume_mise_en_route.txt"; }
  dire "Mise en route terminée. Vous pouvez baisser le téléphone."
  echo "mise_en_route_A $v : $n essais NE COMPTANT PAS, sorties $out (resume_mise_en_route.txt : durée d'essai et bloc par la règle écrite) ; code $rc"
  return "$rc"
}

comparaison_A() {
  _g_need comparaison_A || return $?
  local bloc=$1 depuis=1 out ordre i n cfg stop=0
  declare -A tech=()
  [ "${2:-}" = --depuis ] && depuis=${3:-1}
  [[ "$depuis" =~ ^[1-9][0-9]*$ ]] || { echo "comparaison_A : --depuis K, K entier ≥ 1 ; code 2"; return 2; }
  case "$bloc" in principal|secondaire) ;; *) echo "comparaison_A <principal|secondaire> [--depuis K] ; code 2"; return 2 ;; esac
  _h_compte_permis comparaison_A || return $?
  [ -f "${MC:-}" ] && [ -f "${VQ_APK:-}" ] || { echo "comparaison_A : MC ou VQ_APK absent (env_H.sh) ; code 2"; return 2; }
  module_courant 20 gA_12m.bin > /dev/null || { echo "comparaison_A : émission H-A absente, morte ou différente : rien n'est lancé ; code 29"; return 29; }
  out=$VQLAB_SESSION/volet_A-$bloc${VQ_H_SUFFIXE:+-$VQ_H_SUFFIXE}
  _h_nouveau_dossier "$out" > /dev/null || { echo "comparaison_A : $out existe déjà (bloc lancé) : reprise déclarée par VQ_H_SUFFIXE=bis et --depuis K ; code 1"; return 1; }
  mapfile -t ordre < <(_h_reg "r['volet_A']['blocs']['$bloc']")
  n=${#ordre[@]}
  dire "Volet A, bloc $bloc : $n essais. Suivez l'écran du téléphone : visez l'écran, il bipe au départ et à la fin."
  _h_installer "$out" || { echo "comparaison_A : installation en échec ; code 1"; return 1; }
  H_BLOC=$bloc
  for (( i = depuis; i <= n; i++ )); do
    cfg=${ordre[i - 1]}
    if ! module_courant 20 gA_12m.bin > /dev/null; then
      date +%H:%M:%S > "$out/emission_absente.txt"; stop=23; break
    fi
    _h_essai_A "$out" "$cfg" "H-${bloc:0:3}-$i-$cfg" oui "$i" "$n"
    if [ "$H_CLASSE" = jamais_vise ]; then
      dire "Écran jamais visé : le même essai, une seconde et dernière fois." &
      _h_essai_A "$out" "$cfg" "H-${bloc:0:3}-$i-$cfg-reprise" oui "$i" "$n"
    fi
    [ "$H_CLASSE" = refuse ] && { stop=31; break; }
    if [ "$H_CLASSE" = technique ]; then tech[$cfg]=$(( ${tech[$cfg]:-0} + 1 )); else tech[$cfg]=0; fi
    [ "${tech[$cfg]}" -ge 2 ] && { stop=30; break; }
  done
  wait
  case "$stop" in
    0) dire "Bloc terminé. Vous pouvez baisser le téléphone." ;;
    *) dire "Bloc arrêté. Baissez le téléphone, attendez la suite." ;;
  esac
  # Bilan d'INFORMATION : un seul appel sur TOUS les blocs de la séance (une famille, relecture K4).
  _h_dry || _g_py "$H_ANALYSE" --volet $(_h_blocs_A) --registre "$VQ_REGISTRE" --json "$out/bilan_H_A.json" | tr -d '\r' > "$out/bilan_H_A.txt"
  case "$stop" in
    0) echo "comparaison_A $bloc : essais $depuis à $n faits, sorties $out (essais.tsv, bilan_H_A.txt : information ; analyse comptée après la séance) ; code 0" ;;
    23) echo "comparaison_A $bloc : ARRÊT avant l'essai $i : émission H-A absente ou différente (heure dans emission_absente.txt) ; essais faits gardés ; code 23" ;;
    30) echo "comparaison_A $bloc : ARRÊT à l'essai $i : deux échecs techniques de suite pour $cfg (règle écrite) : volet A arrêté, à dire ; code 30" ;;
    31) echo "comparaison_A $bloc : ARRÊT à l'essai $i : essai REFUSÉ ($cfg : exemption de veille ou configuration refusée) : défaut de préparation, rien n'est conclu ; code 31" ;;
  esac
  return "$stop"
}

# Tous les blocs du volet A de la séance (dossiers volet_A-* qui portent un essais.tsv) : l'analyse n'en accepte pas d'autre liste.
_h_blocs_A() {
  local d
  for d in "$VQLAB_SESSION"/volet_A-*/; do [ -f "${d}essais.tsv" ] && printf '%s\n' "${d%/}"; done
}

analyse_A() {
  _g_need analyse_A || return $?
  local v=${1:-courte} rc=0
  case "$v" in courte|complete) ;; *) echo "analyse_A [courte|complete] ; code 2"; return 2 ;; esac
  _g_py "$H_ANALYSE" --volet $(_h_blocs_A) --registre "$VQ_REGISTRE" --variante "$v" --json "$VQLAB_SESSION/analyse_H_A.json" \
    | tr -d '\r' | tee "$VQLAB_SESSION/analyse_H_A.txt" || rc=$?
  echo "analyse_A $v : TOUS les blocs du volet A ($(_h_blocs_A | wc -l)), une seule famille ; sorties $VQLAB_SESSION/analyse_H_A.* ; code $rc"
  return "$rc"
}

# Identifiants d'essai FIXES (H-MR-…, H-pri-…) : mc_rx_phone.sh refuse un identifiant déjà présent sur le téléphone ;
# à l'accueil (et à toute reprise un autre jour), les sorties anciennes de l'application sont effacées, effacement vérifié.
nettoyer_H() {
  _g_need nettoyer_H || return $?
  local dry=() rc=0
  _h_dry && dry=(--dry-run --adb "$VQ_H_FAKE_ADB")
  bash "$MC" clean --out "$VQLAB_SESSION/nettoyage-$(date +%H%M%S)" "${dry[@]}" 2>&1 | tr -d '\r' | masque | sed 's/^/   /'
  rc=${PIPESTATUS[0]}
  echo "nettoyer_H : sorties anciennes de l'application effacées du téléphone (mc_rx_phone.sh clean) ; code $rc"
  return "$rc"
}

place_H() {
  _g_need place_H || return $?
  local libre pc pk
  libre=${VQ_H_LIBRE_GIO:-$(df -Pk "$VQLAB_SESSION" | awk 'NR == 2 { printf "%.2f", $4 / 2^20 }')}
  read -r pc pk < <(_g_py - "$H_HERE/plan_h.py" <<'EOF'
import importlib.util, sys
s = importlib.util.spec_from_file_location("p", sys.argv[1]); m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
print(*(f"{sum(g for _, g in m.volumes(v)) + 2:.2f}" for v in ("courte", "complete")))
EOF
  )
  if awk -v a="$libre" -v b="$pk" 'BEGIN { exit !(a + 0 >= b + 0) }'; then echo "place_H : $libre Gio libres : toutes variantes permises (complète exige $pk) ; code 0"
  elif awk -v a="$libre" -v b="$pc" 'BEGIN { exit !(a + 0 >= b + 0) }'; then echo "place_H : $libre Gio libres < $pk : variante COURTE au plus (règle de place) ; code 0"
  else echo "place_H : $libre Gio libres < $pc : volet B RETIRÉ (règle de place) ; code 4"; return 4; fi
}

decoder_B() {
  _g_need decoder_B || return $?
  local step cap d rc=0 r run k
  if _g _g_py "$G_EMI" etat --session "$VQLAB_SESSION" > /dev/null 2>&1; then
    echo "decoder_B : une émission est VIVANTE : aucun décodage pendant une émission (emission_arreter d'abord) ; code 29"
    return 29
  fi
  for step in "$@"; do
    cap=$(dirname "$(ls -d "$VQLAB_SESSION/$step"/capture/*/luma.raw 2> /dev/null | head -1)")
    d=$VQLAB_SESSION/decodages/$step
    if [ ! -f "$cap/luma.raw" ] && [ "${VQ_H_DRY:-0}" != 1 ]; then echo "   $step : capture absente (fin d'abord)"; rc=1; continue; fi
    run=(
      "$VQ_RX fast-decode --capture $cap --out $d/dec_eq --expect-sha256 $SHA_GC --neighbor-eq"
      "$VQ_RX fast-decode --capture $cap --out $d/dec --expect-sha256 $SHA_GC"
      "$VQ_LABREPLAY ff1-run --capture $cap --file $F_GC --txlog $VQLAB_SESSION/$step/tx_log.jsonl --out $d/ff1run_eq --neighbor-eq --codes affiche --fast-decode $d/dec_eq/rapport"
    )
    [ -f "$VQLAB_SESSION/bin/G/vorqalux.exe" ] && run+=("$VQLAB_SESSION/bin/G/vorqalux.exe fast-decode --capture $cap --out $d/dec_eq_G --expect-sha256 $SHA_GC --neighbor-eq")
    mkdir -p "$d"
    k=0
    for r in "${run[@]}"; do
      k=$((k + 1))
      echo "   $step : $r" | masque
      [ "${VQ_H_DRY:-0}" = 1 ] && continue
      # Chemins sans espace (dossier de séance SANS espace, exigé par la préparation).
      # shellcheck disable=SC2086
      $r > "$d/commande_$k.log" 2>&1 || { echo "   $step : commande $k en code $? (journal $d/commande_$k.log)"; rc=1; }
    done
  done
  echo "decoder_B : $# prise(s) ; variante et instrument par rangée sur la machine de calcul (mode d'emploi § 6) ; code $rc"
  return "$rc"
}

etat_seance_H() {
  _g_need etat_seance_H || return $?
  etat_seance | sed '$d'
  ls -d "$VQLAB_SESSION"/mise_en_route "$VQLAB_SESSION"/volet_A-* 2> /dev/null | sed 's/^/   volet A : /'
  place_H | sed 's/^/   /'
  echo "etat_seance_H : $VQLAB_SESSION, phase ${VQ_H_PHASE:-?}, registre $(_h_reg "r['statut']") ; code 0"
}
