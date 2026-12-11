# Fonctions de conduite de la SÉANCE I (à SOURCER, pas à exécuter), téléphone TENU À LA MAIN.
# Objet : pureté des règles latérales 0,70 (variante P) contre défaut 0,95 (variante D), en temps réel sur
# le téléphone. Mode d'emploi : docs/reports/I_seance_mode_emploi.md ; registre : docs/reports/data/i_seance/.
# Réutilise lab/tools/seanceH/conduite_H.sh (et par lui seanceG/conduite_G.sh) : dire, masque, emission_etat,
# emission_arreter, module_courant, nettoyer_H, attente thermique ; ajoute :
#
#   ecran_I                 index de la dalle 3200 × 2000 cherché dans la liste ENTIÈRE de vorqalux-tx displays
#                           (sans fenêtre) ; code 25 si elle est absente ou si plusieurs écrans conviennent
#   emission_I [go]         sans « go » : avertissement et commande, RIEN n'est lancé (code 3) ; avec « go »
#                           (donné par le propriétaire) : émission continue PLEIN ÉCRAN I-B20 (programme G-C,
#                           tenue 6, M = 20, gC_512k.bin) sur l'écran trouvé par ecran_I
#   emission_hors_ecran_I [N]  même commande d'émission par le chemin HORS ÉCRAN (--offscreen, N états,
#                           aucune fenêtre) : contrôle de la commande et du binaire
#   installer_I             adb install -r -g de l'APK de la séance (mc_rx_phone.sh install) : à lancer SEULEMENT
#                           après avoir prévenu le propriétaire
#   accueil_I               heure d'accueil (règle de temps du bloc 2)
#   mise_en_route_I         HORS COMPTE : un essai P du bloc 1 (30 s) ; vérifie que la pureté effective vaut 0,7
#   bloc_I <1|2> [--depuis K]  bloc COMPTÉ (registre FIGÉ) : essais alternés du registre, attente thermique,
#                           annonce, pause, mc_rx_phone.sh essai (copie figée), classement immédiat ;
#                           « jamais visé » refait une fois ; arrêts 31 (pureté non appliquée), 30 (deux nuls
#                           techniques de suite d'une variante), 23 (émission absente), 33 (bloc 2 hors temps)
#   depouiller_I            APRÈS la séance : tableau par essai et verdict (seance_I.py --depouiller)
#   etat_seance_I           émission, blocs faits, registre
#
# Chaque fonction finit par UNE ligne « … ; code N ». Essai à blanc : VQ_I_DRY=1 et VQ_H_ADB=<faux adb> (le
# faux adb simule l'application) ; aucune attente ni pause ; VQ_I_ECRANS_JSON remplace la liste des écrans.

I_HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
I_HERE=$(cygpath -m "$I_HERE" 2> /dev/null || echo "$I_HERE")
# shellcheck source=../seanceH/conduite_H.sh
. "$I_HERE/../seanceH/conduite_H.sh"
I_PY=$I_HERE/seance_I.py
I_PROG=c2:3x4,c2:2x3,c4:3x4,c8:0x5
_i_dry() { [ "${VQ_I_DRY:-0}" = 1 ]; }
_i_mc_adb() { if [ -n "${VQ_H_ADB:-}" ]; then printf '%s\n' --adb "$VQ_H_ADB"; fi; }

ecran_I() {
  local out rc=0 f
  f=$(mktemp)
  if [ -n "${VQ_I_ECRANS_JSON:-}" ]; then cat "$VQ_I_ECRANS_JSON" > "$f"; else "${VQ_TX:?VQ_TX (env_I.sh)}" displays --json > "$f" 2> /dev/null; fi
  out=$(_g_py - "$(cygpath -m "$f" 2> /dev/null || echo "$f")" <<'EOF'
import json, sys
try:
    ds = json.load(open(sys.argv[1], encoding="utf-8"))
except (OSError, ValueError):
    print("liste des écrans illisible"); sys.exit(25)
tous = ", ".join(f"{d.get('index')}={d.get('width')}x{d.get('height')}@{d.get('refresh_hz_winit')}" for d in ds)
c = [d for d in ds if (d.get("width"), d.get("height")) == (3200, 2000)]
if len(c) != 1:
    print(f"{len(c)} écran(s) 3200 × 2000 dans la liste entière ({tous}) : aucun choix"); sys.exit(25)
d = c[0]
print(f"{d['index']} {d.get('refresh_hz_exact', d.get('refresh_hz_winit'))} Hz, HDR {d.get('hdr_enabled')} ; liste {tous}")
EOF
  ) || rc=$?
  rm -f "$f"
  out=${out//$'\r'/}
  if [ "$rc" = 0 ]; then
    I_ECRAN=${out%% *}
    echo "ecran_I : dalle 3200 × 2000 = index $I_ECRAN (${out#* }) ; code 0"
  else
    echo "ecran_I : $out ; code 25"
  fi
  return "$rc"
}

emission_I() {
  _g_need emission_I || return $?
  local go=$1 rc=0
  [ -z "$go" ] || [ "$go" = go ] || { echo "emission_I : argument « go » ou rien ; code 2"; return 2; }
  ecran_I > /dev/null || { echo "emission_I : dalle 3200 × 2000 introuvable ou ambiguë (ecran_I) : RIEN n'est lancé ; code 25"; return 25; }
  _g _g_py "$G_EMI" start --session "$VQLAB_SESSION" --program "$I_PROG" --hold 6 --module 20 \
    --file "$VQLAB_SESSION/gC_512k.bin" --display "$I_ECRAN" --label I-B20 --countdown "${VQ_G_COUNTDOWN:-3}" ${go:+--go} || rc=$?
  case "$rc" in
    0) echo "emission_I : émission continue I-B20 lancée et vivante (gC_512k.bin, M = 20, écran $I_ECRAN) ; code 0" ;;
    3) echo "emission_I : RIEN lancé : dire l'avertissement (plein écran, scintillement), attendre le « go », puis « emission_I go » ; code 3" ;;
    *) echo "emission_I : RIEN n'émet (voir ci-dessus ; 25 : HDR, 120 Hz ou écran ; 29 : une émission vit déjà) ; code $rc" ;;
  esac
  return "$rc"
}

emission_hors_ecran_I() {
  _g_need emission_hors_ecran_I || return $?
  local n=${1:-120} d rc=0
  d=$VQLAB_SESSION/hors_ecran-$(date +%H%M%S)
  _g "$VQ_TX" send "$VQLAB_SESSION/gC_512k.bin" --profile fast --program "$I_PROG" --hold 6 --module 20 \
    --offscreen "$d" --states "$n" --screen 3200x2000 > "$d.log" || rc=$?
  echo "emission_hors_ecran_I : même commande que emission_I par le chemin HORS ÉCRAN ($n états, aucune fenêtre) ; $(ls "$d" 2> /dev/null | tr '\n' ' '); journal $d.log ; code $rc"
  return "$rc"
}

installer_I() {
  _g_need installer_I || return $?
  local rc=0 out=$VQLAB_SESSION/installation-$(date +%H%M%S) a=()
  mapfile -t a < <(_i_mc_adb)
  bash "$MC" install --apk "$VQ_APK" --out "$out" "${a[@]}" 2>&1 | tr -d '\r' | masque | sed 's/^/   /'
  rc=${PIPESTATUS[0]}
  echo "installer_I : com.vorqalux.receiver remplacé (adb install -r -g : données gardées), APK $(sha256sum "$VQ_APK" | cut -c1-16)… ; code $rc"
  return "$rc"
}

accueil_I() {
  _g_need accueil_I || return $?
  [ -f "$VQLAB_SESSION/accueil.txt" ] || date +%s > "$VQLAB_SESSION/accueil.txt"
  echo "accueil_I : accueil à $(date -d "@$(cat "$VQLAB_SESSION/accueil.txt")" +%H:%M:%S) (règle de temps du bloc 2) ; code 0"
}

# Actions COMPTÉES : registre FIGÉ exigé (sauf essai à blanc ou dossier de simulation).
_i_compte_permis() {
  _i_dry && return 0
  [ "${VQ_I_SIMULATION:-0}" = 1 ] && return 0
  local st
  st=$(_h_reg "r['statut']")
  [ "$st" = "FIGÉ" ] || { echo "$1 : registre $st (pas FIGÉ) : rien n'est compté ; code 32"; return 32; }
}

# Un essai : _i_essai <dossier> <bloc> <variante> <id> <compte> <i> <n> [secondes] ; classe dans I_CLASSE.
_i_essai() {
  local out=$1 b=$2 v=$3 id=$4 compte=$5 i=$6 n=$7 secs=${8:-} tailles cfg av ap em rc=0 a=() eff
  mapfile -t a < <(_h_reg "r['commande_commune']")
  tailles=$(_h_reg "r['blocs']['$b']['tailles']")
  [ -n "$secs" ] || secs=$(_h_reg "r['blocs']['$b']['secondes']")
  cfg=$(_h_reg "r['variantes']['$v']['config'] or ''")
  [ -n "$cfg" ] && a+=(--config "$cfg")
  mapfile -t -O "${#a[@]}" a < <(_i_mc_adb)
  av=$(module_courant 20 gC_512k.bin > /dev/null 2>&1 && echo vivante || echo ABSENTE)
  _h_thermique "$out/$id" "$(_h_reg "r['regles']['thermique_max']")" "$(_h_reg "r['regles']['attente_max_s']")"
  dire "Essai $i sur $n. Visez l'écran." &
  _i_dry || sleep "$(_h_reg "r['regles']['pause_entre_s']")"
  echo "-- essai $i/$n : variante $v ($id, $compte)"
  bash "$MC" essai natif --tailles "$tailles" --secondes "$secs" --libelle "$v-$i" --id "$id" --out "$out" "${a[@]}" 2>&1 \
    | tr -d '\r' | masque | sed 's/^/   /'
  rc=${PIPESTATUS[0]}
  ap=$(module_courant 20 gC_512k.bin > /dev/null 2>&1 && echo vivante || echo ABSENTE)
  [ "$av" = vivante ] && [ "$ap" = vivante ] && em=vivante || em=ABSENTE
  read -r I_CLASSE eff < <(_g_py "$I_PY" --classer "$out/$id" --variante "$v" --registre "$VQ_REGISTRE" --emission "$em" --code "$rc" | tr -d '\r')
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$i" "$b" "$v" "$id" "$compte" "$I_CLASSE" "$av" "$ap" "$(date +%H:%M:%S)" "$rc" >> "$out/essais.tsv"
  echo "   essai $id : classe $I_CLASSE, pureté effective $eff, mc_rx_phone.sh code $rc, émission $av → $ap"
}

_i_nouveau_dossier() {
  [ -e "$1" ] && return 1
  mkdir -p "$1" && printf 'ordre\tbloc\tvariante\tid\tcompte\tclasse\temission_avant\temission_apres\theure\tcode\n' > "$1/essais.tsv"
}

mise_en_route_I() {
  _g_need mise_en_route_I || return $?
  local out=$VQLAB_SESSION/mise_en_route rc=0
  [ -f "${MC:-}" ] || { echo "mise_en_route_I : MC absent (env_I.sh) ; code 2"; return 2; }
  module_courant 20 gC_512k.bin > /dev/null || { echo "mise_en_route_I : émission I-B20 absente ou différente : rien n'est lancé ; code 29"; return 29; }
  _i_nouveau_dossier "$out" || { echo "mise_en_route_I : $out existe déjà ; code 1"; return 1; }
  dire "Mise en route. Environ soixante-quatre centimètres. Visez l'écran jusqu'au double bip."
  _i_essai "$out" 1 P I-MR-1-P mise_en_route 1 1 30
  wait
  dire "Terminé. Baissez le téléphone."
  case "$I_CLASSE" in
    nul_reglage) rc=31; echo "mise_en_route_I : pureté effective ≠ 0,7 (bibliothèque installée ? vq_config transmis ?) : AUCUN bloc compté ; code 31" ;;
    nul_technique) rc=1; echo "mise_en_route_I : essai en échec technique (journal $out) : refaire une fois, sinon séance reportée ; code 1" ;;
    jamais_vise) rc=0; echo "mise_en_route_I : jamais visé (aucune conclusion sur le réglage) : refaire une fois avec VQ_I_SUFFIXE=bis si le temps le permet ; code 0" ;;
    *) echo "mise_en_route_I : pureté 0,7 appliquée, caméra 0 en 1280 × 720 tenue (classe $I_CLASSE, NE COMPTE PAS) ; code 0" ;;
  esac
  return "$rc"
}

bloc_I() {
  _g_need bloc_I || return $?
  local b=$1 depuis=1 out ordre i n v stop=0 t0 lim acc
  declare -A tech=()
  [ "${2:-}" = --depuis ] && depuis=${3:-1}
  [[ "$depuis" =~ ^[1-9][0-9]*$ ]] || { echo "bloc_I : --depuis K, K entier ≥ 1 ; code 2"; return 2; }
  case "$b" in 1|2) ;; *) echo "bloc_I <1|2> [--depuis K] ; code 2"; return 2 ;; esac
  _i_compte_permis bloc_I || return $?
  [ -f "${MC:-}" ] || { echo "bloc_I : MC absent (env_I.sh) ; code 2"; return 2; }
  if [ "$b" = 2 ]; then
    [ "$(_h_reg "[d['choix'] for d in r['decisions_avant_gel'] if d['cle'] == 'bloc_2'][0]")" = oui_si_temps ] \
      || { echo "bloc_I 2 : décision bloc_2 du registre ≠ oui_si_temps : bloc 2 non lancé ; code 33"; return 33; }
    if ! _i_dry; then
      lim=$(_h_reg "r['regles']['bloc2_presence_max_min']")
      acc=$(cat "$VQLAB_SESSION/accueil.txt" 2> /dev/null) || { echo "bloc_I 2 : accueil_I jamais fait : règle de temps non applicable ; code 33"; return 33; }
      [ $(( ($(date +%s) - acc) / 60 )) -le "$lim" ] || { echo "bloc_I 2 : plus de $lim min de présence depuis l'accueil : bloc 2 OMIS (règle écrite, non liée aux résultats) ; code 33"; return 33; }
    fi
  fi
  module_courant 20 gC_512k.bin > /dev/null || { echo "bloc_I : émission I-B20 absente, morte ou différente : rien n'est lancé ; code 29"; return 29; }
  out=$VQLAB_SESSION/bloc_$b${VQ_I_SUFFIXE:+-$VQ_I_SUFFIXE}
  _i_nouveau_dossier "$out" || { echo "bloc_I : $out existe déjà (bloc lancé) : reprise déclarée par VQ_I_SUFFIXE=bis et --depuis K ; code 1"; return 1; }
  mapfile -t ordre < <(_h_reg "r['blocs']['$b']['ordre']")
  n=${#ordre[@]}
  if [ "$b" = 1 ]; then dire "$n essais. Environ soixante-quatre centimètres, l'écran entier dans l'aperçu."
  else dire "$n essais. Rapprochez-vous : environ trente-deux centimètres, l'écran entier dans l'aperçu."; fi
  for (( i = depuis; i <= n; i++ )); do
    v=${ordre[i - 1]}
    if ! module_courant 20 gC_512k.bin > /dev/null; then date +%H:%M:%S > "$out/emission_absente.txt"; stop=23; break; fi
    _i_essai "$out" "$b" "$v" "I-b$b-$i-$v" oui "$i" "$n"
    if [ "$I_CLASSE" = jamais_vise ]; then
      dire "On recommence cet essai. Visez l'écran." &
      _i_essai "$out" "$b" "$v" "I-b$b-$i-$v-reprise" oui "$i" "$n"
    fi
    [ "$I_CLASSE" = nul_reglage ] && { stop=31; break; }
    if [ "$I_CLASSE" = nul_technique ]; then tech[$v]=$(( ${tech[$v]:-0} + 1 )); else tech[$v]=0; fi
    [ "${tech[$v]}" -ge 2 ] && { stop=30; break; }
  done
  wait
  if [ "$stop" = 0 ]; then dire "Terminé. Baissez le téléphone."; else dire "Arrêt. Baissez le téléphone."; fi
  case "$stop" in
    0) echo "bloc_I $b : essais $depuis à $n faits, sorties $out (essais.tsv ; aucun résultat à dire) ; code 0" ;;
    23) echo "bloc_I $b : ARRÊT avant l'essai $i : émission absente ou différente (emission_absente.txt) ; essais faits gardés ; code 23" ;;
    30) echo "bloc_I $b : ARRÊT à l'essai $i : deux nuls techniques de suite pour $v (règle écrite) ; code 30" ;;
    31) echo "bloc_I $b : ARRÊT à l'essai $i : pureté effective non conforme ($v) : défaut de préparation, rien n'est conclu ; code 31" ;;
  esac
  return "$stop"
}

depouiller_I() {
  _g_need depouiller_I || return $?
  local d blocs=() rc=0
  for d in "$VQLAB_SESSION"/bloc_*/; do [ -f "${d}essais.tsv" ] && blocs+=("${d%/}"); done
  [ "${#blocs[@]}" -gt 0 ] || { echo "depouiller_I : aucun bloc ; code 1"; return 1; }
  _g_py "$I_PY" --depouiller "${blocs[@]}" --registre "$VQ_REGISTRE" --json "$VQLAB_SESSION/depouillement_I.json" \
    | tr -d '\r' | tee "$VQLAB_SESSION/depouillement_I.txt" || rc=$?
  echo "depouiller_I : ${#blocs[@]} bloc(s), sorties $VQLAB_SESSION/depouillement_I.* ; code $rc"
  return "$rc"
}

etat_seance_I() {
  _g_need etat_seance_I || return $?
  _g _g_py "$G_EMI" liste --session "$VQLAB_SESSION" | tail -3
  ls -d "$VQLAB_SESSION"/mise_en_route "$VQLAB_SESSION"/bloc_* 2> /dev/null | while read -r d; do
    echo "   $(basename "$d") : $(($(wc -l < "$d/essais.tsv") - 1)) essai(s)"; done
  echo "etat_seance_I : $VQLAB_SESSION, registre $(_h_reg "r['statut']") ; code 0"
}
