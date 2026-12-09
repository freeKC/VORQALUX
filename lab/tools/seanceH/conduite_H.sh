# Fonctions de conduite de la SÉANCE H (à SOURCER, pas à exécuter), téléphone TENU À LA MAIN.
# Mode d'emploi : docs/reports/H_seance_mode_emploi.md ; registre : docs/reports/data/h_seance/.
# Reprend les fonctions de la séance G (lab/tools/seanceG/conduite_G.sh : dire, cadrer, cap, fin, reste,
# emission_etat, emission_arreter, masque) avec le plan des prises du volet B (plan_H_lab.tsv) et ajoute :
#
#   emission_H <A|B20|B32> [go]   sans « go » : avertissement et commande, RIEN n'est lancé (code 3) ;
#                                 avec « go » (donné par le propriétaire) : émission continue PLEIN ÉCRAN,
#                                 programme G-C, tenue 6 ; A : gA_12m.bin, M = 20 ; B20 / B32 : gC_512k.bin
#   module_courant <M> <fichier>  l'émission courante est-elle vivante, de module M, avec ce fichier ? (0 ou 29)
#   comparaison_A <courte|complete>  volet A : tools/mc_rx_phone.sh comparaison (copie figée) avec les
#                                 arguments du registre ; annonces dites ; émission contrôlée avant et après
#   cadrer_H <étape> / cap_H <étape>  module contrôlé (description du plan : « M = 20 » ou « M = 32 »), puis
#                                 cadrer / cap de la séance G
#   decoder_B <étape…>            APRÈS la séance, aucune émission vivante : décodages du verdict, admission par
#                                 type (ff1-run) et référence G, une prise à la fois
#   etat_seance_H                 état des émissions, des prises et du volet A
#
# Chaque fonction finit par UNE ligne « … ; code N ». VQ_H_DRY=1 (essais à blanc) : comparaison_A passe
# --dry-run et le faux adb VQ_H_FAKE_ADB à mc_rx_phone.sh ; decoder_B imprime ses commandes sans les lancer.

H_HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
H_HERE=$(cygpath -m "$H_HERE" 2> /dev/null || echo "$H_HERE")
# shellcheck source=../seanceG/conduite_G.sh
. "$H_HERE/../seanceG/conduite_G.sh"
H_PROG=c2:3x4,c2:2x3,c4:3x4,c8:0x5

_h_reg() { # _h_reg <expression python sur r> : valeur lue dans le registre de la séance
  python -I -B -X utf8 -c 'import json, sys; r = json.load(open(sys.argv[1], encoding="utf-8")); v = eval(sys.argv[2]); print("\n".join(v) if isinstance(v, list) else v)' "$VQ_REGISTRE" "$1" | tr -d '\r'
}

emission_H() {
  _g_need emission_H || return $?
  local quoi=$1 go=$2 file mod lab disp rc=0
  case "$quoi" in
    A) file=gA_12m.bin mod=20 lab=H-A ;;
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
  m=$(_h_module_etape "$step")
  [ -n "$m" ] || { echo "cap_H : étape « $step » absente du plan ou sans module ; code 2"; return 2; }
  module_courant "$m" gC_512k.bin > /dev/null || { echo "cap_H $step : émission courante absente ou différente (M = $m, gC_512k.bin attendus) : RIEN n'est filmé ; code 29"; return 29; }
  cap "$@"
}

_h_nom_parle() {
  case "$1" in
    NATIF-4K) echo "caméra native 4 K" ;; S1) echo "capteur principal seul" ;; S0S1) echo "deux capteurs" ;;
    *) echo "$1" ;;
  esac
}

comparaison_A() {
  _g_need comparaison_A || return $?
  local v=$1 reps out rc=1 a l i n c
  case "$v" in courte|complete) ;; *) echo "comparaison_A <courte|complete> ; code 2"; return 2 ;; esac
  reps=$(_h_reg "r['volet_A']['commande_repetitions']['$v']") || { echo "comparaison_A : registre illisible ; code 2"; return 2; }
  [ -f "${MC:-}" ] && [ -f "${VQ_APK:-}" ] || { echo "comparaison_A : MC ou VQ_APK absent (env_H.sh) ; code 2"; return 2; }
  module_courant 20 gA_12m.bin || { echo "comparaison_A : émission H-A absente, morte ou différente : rien n'est lancé ; code 29"; return 29; }
  out=$VQLAB_SESSION/volet_A${VQ_H_SUFFIXE:+-$VQ_H_SUFFIXE}
  { [ -e "$out" ] || [ -e "$out.controle" ]; } && { echo "comparaison_A : $out existe déjà (comparaison déjà lancée) : reprise déclarée par VQ_H_SUFFIXE=bis ; code 1"; return 1; }
  mkdir -p "$out.controle"
  cp "$VQLAB_SESSION/emission_courante" "$out.controle/emission_courante_avant.txt"
  _g _g_py "$G_EMI" etat --session "$VQLAB_SESSION" > "$out.controle/etat_avant.txt" 2>&1 || true
  mapfile -t a < <(_h_reg "r['volet_A']['commande']")
  local dry=()
  [ "${VQ_H_DRY:-0}" = 1 ] && dry=(--dry-run --adb "${VQ_H_FAKE_ADB:?VQ_H_FAKE_ADB exigé avec VQ_H_DRY=1}")
  dire "Volet A : $((reps * 3)) essais. Suivez l'écran du téléphone : visez l'écran, il bipe au départ et à la fin."
  while IFS= read -r l; do
    case "$l" in __rc=*) rc=${l#__rc=}; continue ;; esac
    printf '%s\n' "$l"
    case "$l" in
      "== ESSAI "*)
        i=$(sed -n 's/^== ESSAI \([0-9]*\)\/\([0-9]*\) : \([^ ]*\) .*/\1/p' <<<"$l")
        n=$(sed -n 's/^== ESSAI \([0-9]*\)\/\([0-9]*\) : \([^ ]*\) .*/\2/p' <<<"$l")
        c=$(sed -n 's/^== ESSAI \([0-9]*\)\/\([0-9]*\) : \([^ ]*\) .*/\3/p' <<<"$l")
        dire "Essai $i sur $n : $(_h_nom_parle "$c"). Replacez-vous, puis visez l'écran." &
        ;;
    esac
  done < <(bash "$MC" "${a[@]}" --repetitions "$reps" --apk "$VQ_APK" --out "$out" "${dry[@]}" 2>&1 | tr -d '\r' | masque; echo "__rc=${PIPESTATUS[0]}")
  wait
  dire "Comparaison terminée. Vous pouvez baisser le téléphone."
  cp "$VQLAB_SESSION/emission_courante" "$out.controle/emission_courante_apres.txt" 2> /dev/null || true
  _g _g_py "$G_EMI" etat --session "$VQLAB_SESSION" > "$out.controle/etat_apres.txt" 2>&1 || true
  if ! cmp -s "$out.controle/emission_courante_avant.txt" "$out.controle/emission_courante_apres.txt" \
     || ! module_courant 20 gA_12m.bin > "$out.controle/module_apres.txt"; then
    echo "comparaison_A : ATTENTION : émission H-A différente ou morte à la fin : essais postérieurs à sa fin HORS CRITÈRE (registre, exclusions)"
    [ "$rc" = 0 ] && rc=23
  fi
  echo "comparaison_A $v : $((reps * 3)) essais ($reps répétitions), sorties $out (bilan_comparaison.txt), contrôle de l'émission $out.controle ; code $rc"
  return "$rc"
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
  ls -d "$VQLAB_SESSION"/volet_A* 2> /dev/null | sed 's/^/   volet A : /'
  echo "etat_seance_H : $VQLAB_SESSION ; code 0"
}
