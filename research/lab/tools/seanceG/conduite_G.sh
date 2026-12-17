# Fonctions de conduite de la SÉANCE G (à SOURCER, pas à exécuter) : démonstration physique d'un
# signal FF1-H unique filmé par une échelle de récepteurs, téléphone TENU À LA MAIN.
# Référence : docs/reports/ARCHITECTURES_plan.md, révision après C0 (R-1 à R-8) ; mode d'emploi :
# docs/reports/G_seance_mode_emploi.md (fait foi) et lab/docs/SEANCE_G.md. Modèle : conduite_C0.sh de la séance C0 (hors dépôt), sans donnée privée.
#
# Chaque appel est autonome (aucun état de shell gardé entre deux commandes) :
#   . <séance>/env_G.sh && <fonction> [arguments]
# env_G.sh (écrit par preparer_seance, hors dépôt) exporte VQLAB_SESSION et DIST_PRES_CM, puis source
# ce fichier. Chaque fonction finit par UNE ligne « <fonction> … : <ce qui a été fait> ; code N » ; les
# sorties passent par `masque` (numéro de série, adresses IP, comptes retirés).
#
#   preparer_seance <dossier> <distance de près en cm>   écrit <dossier>/env_G.sh, copie plan_G.tsv,
#                                                     vérifie les fichiers gC_512k.bin, gA_12m.bin
#   emission_demarrer <GC|GA> [go]   sans « go » : avertissement et commande, RIEN n'est lancé (code 3) ;
#                                    avec « go » (donné par l'utilisateur) : émission continue PLEIN ÉCRAN
#   emission_etat                    vivante ? depuis quand ? états émis, rebouclage des ESI
#   emission_arreter                 arrêt propre (WM_CLOSE, comme Échap), forcé au-delà de 20 s
#   cadrer <étape> [cm]              cadrage sur le signal FF1-H dans le mode de la prise ; consigne
#   cap <étape> [cm]                 prise (capture différée) sur l'émission continue, distance consignée
#   fin                              rapatriement vérifié, contrôle, téléphone vidé ; SANS déchargement
#   reste <étapes…>                  étapes non filmées (à reprendre)
#   a_refaire                        prises en ÉCHEC au contrôle, à refaire une fois (« -bis »)
#   groupe <n>                       étapes du groupe n de R-2 et leur état
#   etat_seance                      état de chaque étape et de chaque émission
#   masque                           filtre : numéro de série, adresses IP, comptes → <…>
#   dire "<phrase>"                  phrase dite à voix haute par le PC (VQ_G_VOIX=1) : l'émission couvre
#                                    l'écran, l'utilisateur ne voit pas la conversation
#
# Verrou de séance (lab-run.sh, relecture du lot G0) : cadrer, cap et fin sont refusés (code 30) tant
# qu'une autre commande lab-run.sh pilote le téléphone (un « fin » en arrière-plan) : ATTENDRE sa fin.
#
# Le protocole reste strictement UNIDIRECTIONNEL : adb et les journaux sont un banc de mesure.

G_HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
G_HERE=$(cygpath -m "$G_HERE" 2> /dev/null || echo "$G_HERE")
R=${R:-$G_HERE/../lab-run.sh}
G_EMI=$G_HERE/emission.py
G_ST=$G_HERE/../seance1/sessiontool.py
VQ_PLAN=${VQ_PLAN:-$(cd "$G_HERE/../.." && pwd)/campaigns/seanceG/plan_G.tsv}
export VQ_PLAN MSYS_NO_PATHCONV=1
G_ECH='"verdict": "ÉCHEC"'

# Numéro de série (celui de session.env et la forme Samsung R + 10 caractères), adresses IPv4,
# comptes dans les chemins (Windows et Unix) retirés des sorties.
masque() {
  local s=""
  [ -n "${VQLAB_SESSION:-}" ] && [ -f "$VQLAB_SESSION/session.env" ] \
    && s=$(sed -n 's/^SERIAL=\([A-Za-z0-9]*\)\r\{0,1\}$/\1/p' "$VQLAB_SESSION/session.env" | tail -1)
  sed -E ${s:+-e "s/$s/<série>/g"} -e 's/\bR[0-9A-Z]{10}\b/<série>/g' \
      -e 's/\b[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\b/<ip>/g' \
      -e 's#([A-Za-z]:)?[\\/]+Users[\\/]+[^\\/ ]+#<compte>#g' -e 's#/home/[^/ ]+#<compte>#g' \
      -e 's/[A-Za-z0-9._-]+@[A-Za-z0-9._-]+/<compte>/g'
}

# Exécute une commande, sortie (stdout et stderr) masquée ; rend son code.
_g() {
  local f rc=0
  f=$(mktemp)
  "$@" > "$f" 2>&1 || rc=$?
  tr -d '\r' < "$f" | masque
  rm -f "$f"
  return "$rc"
}
_g_py() { python -I -B -X utf8 "$@"; }
# Consigne DITE À VOIX HAUTE par le PC (relecture du lot G0) : l'émission continue couvre l'UNIQUE écran,
# toujours au premier plan, et prend le clavier ; pendant toute une émission, l'utilisateur ne voit pas la
# conversation et ne peut pas y écrire (ses frappes iraient à l'émetteur ; Échap l'arrêterait). VQ_G_VOIX=1
# (défaut d'env_G.sh) : synthèse vocale LOCALE de Windows (System.Speech, voix française si installée ;
# aucun réseau, aucune fenêtre) ; 0 : rien n'est dit (second écran pour la conversation, par exemple).
# VQ_G_VOIX_FICHIER (tests) : le texte est ajouté à ce fichier au lieu d'être dit.
dire() {
  if [ -n "${VQ_G_VOIX_FICHIER:-}" ]; then printf '%s\n' "$1" >> "$VQ_G_VOIX_FICHIER"; return 0; fi
  [ "${VQ_G_VOIX:-0}" = 1 ] || return 0
  VQG_DIRE=$1 timeout 60 powershell -NoProfile -NonInteractive -Command 'Add-Type -AssemblyName System.Speech;
    $s = New-Object System.Speech.Synthesis.SpeechSynthesizer;
    try { $s.SelectVoiceByHints(0, 0, 0, [Globalization.CultureInfo]::GetCultureInfo("fr-FR")) } catch {};
    $s.Rate = -1; $s.Speak($env:VQG_DIRE)' < /dev/null > /dev/null 2>&1 || true
}
_g_need() {
  [ -n "${VQLAB_SESSION:-}" ] && [ -d "$VQLAB_SESSION" ] || { echo "$1 : VQLAB_SESSION absent (sourcer <séance>/env_G.sh) ; code 2"; return 2; }
  [ -f "$VQ_PLAN" ] || { echo "$1 : plan introuvable ($VQ_PLAN) ; code 2"; return 2; }
}
# Ligne du plan d'une étape (vide si absente).
_g_ligne() { awk -F'\t' -v s="$1" '$1 == s' "$VQ_PLAN"; }
# Distance de la prise en cm : argument, sinon DIST_PRES_CM × 2 si le plan dit « double distance ».
_g_dist() {
  local step=$1 given=$2 row k=1
  [ -n "$given" ] && { echo "${given/,/.}"; return 0; }
  [ -n "${DIST_PRES_CM:-}" ] || return 1
  row=$(_g_ligne "$step")
  case "$row" in *"double distance"*) k=2 ;; esac
  awk -v d="${DIST_PRES_CM/,/.}" -v k="$k" 'BEGIN { printf "%g", d * k }'
}

preparer_seance() {
  local d=$1 dist=$2 f rc=0
  [ -n "$d" ] && [[ "$dist" =~ ^[0-9]+([.,][0-9]+)?$ ]] || { echo "preparer_seance <dossier> <distance de près en cm> ; code 2"; return 2; }
  mkdir -p "$d" || { echo "preparer_seance : $d non créé ; code 1"; return 1; }
  d=$(cd "$d" && pwd); d=$(cygpath -m "$d" 2> /dev/null || echo "$d")
  cp "$VQ_PLAN" "$d/plan_G.tsv"
  # Valeurs entre guillemets (printf %q) : un chemin à espace cassait chaque « . env_G.sh » (code 127,
  # relecture du lot G0) ; env_G.sh est relu dans un sous-shell avant d'annoncer la séance prête.
  {
    echo "# Environnement de la séance G (écrit par preparer_seance le $(date +%Y-%m-%d\ %H:%M)) : à sourcer."
    printf 'export VQLAB_SESSION=%q\n' "$d"
    printf 'export VQ_PLAN=%q\n' "$d/plan_G.tsv"
    printf 'export DIST_PRES_CM=%q\n' "${dist/,/.}"
    echo "# Consignes dites à voix haute pendant l'émission (écran unique couvert) ; 0 : second écran disponible."
    echo "export VQ_G_VOIX=\${VQ_G_VOIX:-1}"
    echo "# Binaires figés de la séance (sinon ceux de D:/dev/VORQALUX/.target/main/release) :"
    printf '# export VQ_TX=%q VQ_RX=%q\n' "$d/bin/vorqalux-tx.exe" "$d/bin/vorqalux.exe"
    printf '. %q\n' "$G_HERE/conduite_G.sh"
  } > "$d/env_G.sh"
  if ! (unset VQLAB_SESSION; . "$d/env_G.sh" > /dev/null 2>&1 && [ "$VQLAB_SESSION" = "$d" ] && [ -f "$VQ_PLAN" ] \
        && declare -F cap > /dev/null); then
    echo "preparer_seance : $d/env_G.sh ILLISIBLE une fois sourcé (chemin ?) ; code 1"
    return 1
  fi
  for f in gC_512k.bin gA_12m.bin; do
    if [ -f "$d/$f" ]; then echo "   $f : $(stat -c %s "$d/$f") octets, SHA-256 $(sha256sum "$d/$f" | cut -d' ' -f1)"
    else echo "   $f ABSENT de $d (copier le fichier du registre_G.json)"; rc=1; fi
  done
  if [ -f "$d/fichiers_sha256.txt" ]; then
    (cd "$d" && sha256sum -c fichiers_sha256.txt) || rc=1
  else
    echo "   (fichiers_sha256.txt absent : SHA-256 non comparés au registre)"
  fi
  echo "preparer_seance : $d/env_G.sh écrit (distance de près $dist cm), plan copié ; code $rc"
  return "$rc"
}

emission_demarrer() {
  _g_need emission_demarrer || return $?
  local lab=$1 go=$2 row camp prog hold file disp rc=0
  case "$lab" in GC|GA) ;; *) echo "emission_demarrer <GC|GA> [go] ; code 2"; return 2 ;; esac
  row=$(awk -F'\t' -v p="$lab-" 'index($1, p) == 1 && $3 ~ /^ff1h:/ { print; exit }' "$VQ_PLAN")
  camp=$(cut -f3 <<<"$row")
  prog=$(sed -n 's/.*program=\([^,]*\).*/\1/p' <<<"$camp"); hold=$(sed -n 's/.*hold=\([0-9]*\).*/\1/p' <<<"$camp")
  file=$(sed -n 's/.*file=\([A-Za-z0-9._-]*\).*/\1/p' <<<"$camp")
  [ -n "$prog" ] && [ -n "$hold" ] && [ -n "$file" ] || { echo "emission_demarrer $lab : aucune ligne ff1h dans le plan ; code 2"; return 2; }
  disp=${VQ_G_DISPLAY:-$(sed -n 's/^DISPLAY_A=\([0-9]*\)\r\{0,1\}$/\1/p' "$VQLAB_SESSION/session.env" 2> /dev/null | tail -1)}
  [ -n "$disp" ] || { echo "emission_demarrer : écran A inconnu (lab-run.sh --set DISPLAY_A=0) ; code 2"; return 2; }
  _g _g_py "$G_EMI" start --session "$VQLAB_SESSION" --program "$prog" --hold "$hold" --file "$VQLAB_SESSION/$file" \
    --display "$disp" --label "$lab" --countdown "${VQ_G_COUNTDOWN:-3}" ${go:+--go} || rc=$?
  case "$rc" in
    0) echo "emission_demarrer $lab : émission continue lancée et vivante ; code 0" ;;
    3) echo "emission_demarrer $lab : RIEN lancé : demander le « go » de l'utilisateur (plein écran, scintillement), puis « emission_demarrer $lab go » ; code 3" ;;
    *) echo "emission_demarrer $lab : RIEN n'émet (voir ci-dessus) ; code $rc" ;;
  esac
  return "$rc"
}

emission_etat() {
  _g_need emission_etat || return $?
  local rc=0
  _g _g_py "$G_EMI" etat --session "$VQLAB_SESSION" || rc=$?
  return "$rc"
}

emission_arreter() {
  _g_need emission_arreter || return $?
  local rc=0
  _g _g_py "$G_EMI" stop --session "$VQLAB_SESSION" --grace "${VQ_G_STOP_GRACE:-20}" || rc=$?
  echo "emission_arreter : $([ "$rc" = 0 ] && echo "arrêt propre, journal complet" || echo "voir ci-dessus") ; code $rc"
  return "$rc"
}

# Phrase DITE pour une consigne de cadrage : seulement l'action, distance arrondie au centimètre (au moins 1) ;
# la ligne CONSIGNE complète (échelle, compteurs, estimation) reste écrite à l'écran et au journal.
_g_consigne_dite() {
  local c=${1#CONSIGNE*: } n u
  if [[ "$c" =~ ^(rapprochez-vous de l\'écran|reculez)\ d\'environ\ ([0-9]+([.,][0-9]+)?)\ cm ]]; then
    n=$(awk -v x="${BASH_REMATCH[2]/,/.}" 'BEGIN { n = int(x + 0.5); if (n < 1) n = 1; print n }')
    u=centimètres; [ "$n" = 1 ] && u=centimètre
    case "${BASH_REMATCH[1]}" in
      reculez) echo "Reculez de $n $u." ;;
      *) echo "Approchez-vous de $n $u." ;;
    esac
  elif [[ "$c" =~ décalez\ le\ téléphone\ ([^,\;]+)\ et\ ([^,\;]+), ]]; then
    echo "Décalez le téléphone ${BASH_REMATCH[1]} et ${BASH_REMATCH[2]}."
  elif [[ "$c" == "verrouillage insuffisant"* ]]; then
    echo "Tenez le téléphone plus immobile, face à l'écran."
  else
    echo "Corrigez le cadrage."
  fi
}

cadrer() {
  _g_need cadrer || return $?
  local step=$1 given="" d out rc=0
  shift
  [[ "${1:-}" =~ ^[0-9]+([.,][0-9]+)?$ ]] && { given=$1; shift; }
  [ -n "$(_g_ligne "$step")" ] || { echo "cadrer : étape « $step » absente du plan ; code 2"; return 2; }
  d=$(_g_dist "$step" "$given") || { echo "cadrer : DIST_PRES_CM inconnue (env_G.sh) ; code 2"; return 2; }
  out=$(_g bash "$R" --cadrage --step "$step" --distance-cm "$d" "$@") || rc=$?
  printf '%s\n' "$out"
  case "$rc" in
    0) dire "Bon. Ne bougez plus." ;;
    28) dire "$(_g_consigne_dite "$(printf '%s\n' "$out" | grep '^CONSIGNE' | tail -1)")" ;;
    1) dire "Je ne vois pas tout l'écran. Montrez ses quatre coins." ;;
    30) ;;
    *) dire "Un instant, je vérifie." ;;
  esac
  echo "cadrer $step ($d cm supposés) : $(printf '%s\n' "$out" | grep '^CONSIGNE' | tail -1) ; code $rc (0 bon, 28 à corriger, 1 non mesuré, 20 téléphone pas prêt, 29 émission absente ou différente, 30 « fin » en cours : attendre)"
  return "$rc"
}

cap() {
  _g_need cap || return $?
  local step=$1 given="" d rc=0 suf="" a run st
  shift
  [[ "${1:-}" =~ ^[0-9]+([.,][0-9]+)?$ ]] && { given=$1; shift; }
  [ -n "$(_g_ligne "$step")" ] || { echo "cap : étape « $step » absente du plan ; code 2"; return 2; }
  d=$(_g_dist "$step" "$given") || { echo "cap : distance inconnue (cap <étape> <cm>, ou DIST_PRES_CM dans env_G.sh) ; code 2"; return 2; }
  # Dossier de la prise (« --suffix X » : <étape>-X) : s'il existe, la prise a déjà été tentée (relecture
  # du lot G0 : « la même cap » finissait sur « existe déjà », code 1, sans consigne).
  local prev=""
  for a in "$@"; do [ "$prev" = --suffix ] && suf=$a; prev=$a; done
  run=$VQLAB_SESSION/$step${suf:+-$suf}
  if [ -e "$run" ]; then
    echo "cap $step : REFUS : le dossier $(basename "$run") existe déjà (prise déjà tentée) : « reste $step » dit si elle est filmée ; sinon reprise UNE fois : « cap $step --suffix bis » ; rien n'est filmé ; code 1"
    return 1
  fi
  dire "Ne bougez plus. Je filme, jusqu'au mot fini."
  _g bash "$R" --step "$step" --defer-pull --distance-cm "$d" --countdown "${VQ_G_COUNTDOWN:-3}" "$@" || rc=$?
  if [ "$rc" = 0 ]; then dire "Fini. Vous pouvez bouger."; else dire "Fini. Attendez la suite."; fi
  # CAPTURE envoyée sans fin de rafale constatée (codes 20 ou 1 « À VÉRIFIER ») : la même cap serait refusée.
  st=""
  [ "$rc" != 0 ] && [ -f "$run/run.json" ] && st=$(_g_py "$G_EMI" prises --session "$VQLAB_SESSION" --etapes "$step" | tr -d '\r' | cut -f2)
  case "$rc" in
    0) echo "cap $step ($d cm) : capture faite, jeu sur le téléphone (fin après le dernier pas du groupe) ; code 0" ;;
    23) echo "cap $step : capture faite mais ÉMETTEUR EN DÉFAUT (émission rompue ou non couverte) : fin, puis reprise « -bis » (voir ci-dessus) ; code 23" ;;
    27) echo "cap $step : REFUS, garde-fou des 8 Gio non rapatriés : fin d'abord ; code 27" ;;
    29) echo "cap $step : REFUS, émission continue absente, morte ou différente du plan : rien n'est filmé ; emission_etat, puis § 5 du mode d'emploi ; code 29" ;;
    30) echo "cap $step : REFUS : une autre commande pilote le téléphone (« fin » encore en cours ?) : ATTENDRE sa dernière ligne, puis la même cap ; rien n'est filmé ; code 30" ;;
    *)
      if [ "$st" = "à vérifier" ]; then
        echo "cap $step : capture À VÉRIFIER (commande CAPTURE envoyée, fin de rafale non constatée) : NE PAS relancer la même cap ; faire la demande ci-dessus (câble, déverrouillage), puis « fin » (lit le téléphone), puis « reste $step » : si À REPRENDRE, « cap $step --suffix bis » ; code $rc"
      elif [ "$rc" = 20 ]; then
        echo "cap $step : téléphone pas prêt, rien n'est filmé (voir la demande ci-dessus), puis la même cap ; code 20"
      else
        echo "cap $step : code $rc (voir ci-dessus) ; « reste $step » dit si la prise est filmée ; code $rc"
      fi ;;
  esac
  return "$rc"
}

# Prises à refaire UNE fois (« -bis ») : contrôle en ÉCHEC, ou étape close SANS JEU (CAPTURE jamais
# exécutée, jeu absent du téléphone : relecture du lot G0, une telle prise passait inaperçue). Une ligne
# « <dossier> (<raison>) » par prise ; un second échec est signalé sur la sortie d'erreur.
a_refaire() {
  _g_need a_refaire > /dev/null || return $?
  _g_py "$G_EMI" prises --session "$VQLAB_SESSION" --a-refaire | tr -d '\r'
}

# Étapes non filmées. Une étape ne compte comme filmée que si une rafale a été constatée (ou un jeu
# rapatrié vérifié) dans son dossier ou dans une reprise « <étape>-<suffixe> » ; une étape close SANS JEU
# ou en ÉCHEC au contrôle est à reprendre avec « cap <étape> --suffix bis » (relecture du lot G0) ; une
# étape « à vérifier » (CAPTURE envoyée, fin de rafale non constatée) attend « fin ».
reste() {
  _g_need reste || return $?
  local s d n="" bis="" verif="" st where
  for s in "$@"; do
    d=$VQLAB_SESSION/$s
    if [ -e "$d" ] && [ ! -f "$d/run.json" ]; then
      mv "$d" "$d-avant-capture-$(date +%H%M%S)" || { echo "reste : ARRÊT : $s : dossier sans run.json non déplaçable ; code 1"; return 1; }
    fi
  done
  while IFS=$'\t' read -r s st where; do
    [ -n "$s" ] || continue
    if [ "$where" = "-" ]; then echo "   $s : $st"; else echo "   $s : $st ($where)"; fi
    case "$st" in
      "non filmée") n="$n $s" ;;
      "sans jeu"|"à refaire") bis="$bis $s" ;;
      "à vérifier") verif="$verif $s" ;;
    esac
  done < <(_g_py "$G_EMI" prises --session "$VQLAB_SESSION" --etapes "$*" | tr -d '\r')
  if [ -z "$n$bis$verif" ]; then echo "reste : toutes filmées ; code 0"; return 0; fi
  echo "reste : ${n:+NON FILMÉES :$n (« cap <étape> ») ; }${bis:+À REPRENDRE EN « -bis » :$bis (« cap <étape> --suffix bis », une fois) ; }${verif:+À VÉRIFIER :$verif (« fin » avant tout, puis « reste ») ; }règle cumulative du § 2 ; code 0"
}

fin() {
  _g_need fin || return $?
  local rc=0 pend todo free raw
  # Rien n'est dit si une autre commande tient le verrou de séance (une prise peut être en cours).
  [ -d "$VQLAB_SESSION/.lab-run.verrou" ] || dire "Posez le téléphone, toujours branché."
  _g bash "$R" --finish "$VQLAB_SESSION" || rc=$?
  [ "$rc" = 30 ] || dire "Rapatriement fini."
  if [ "$rc" = 30 ]; then
    echo "fin : REFUS : une autre commande lab-run.sh pilote déjà le téléphone (un « fin » encore en cours ?) : ATTENDRE sa dernière ligne, puis relancer « fin » ; code 30"
    return 30
  fi
  pend=$(_g_py "$G_ST" pending "$VQLAB_SESSION" | tr -d '\r' | while read -r p; do basename "$p"; done | tr '\n' ' ')
  todo=$(a_refaire 2>&1 | tr '\n' ' ')
  free=$(df -Pk "$VQLAB_SESSION" | awk 'NR == 2 { printf "%.1f", $4 / 2^20 }')
  raw=$(du -cb "$VQLAB_SESSION"/*/capture/*/luma.raw 2> /dev/null | awk 'END { printf "%.2f", $1 / 2^30 }')
  if [ -n "${pend// /}" ]; then
    echo "fin : ARRÊT : étapes NON terminées : $pend(code $rc de --finish : 20 téléphone, 21 rapatriement, 22 suppression, 26 jeu partiel ; relancer « fin ») ; code 1"
    return 1
  fi
  echo "fin : rapatriement terminé (jeux vérifiés et effacés du téléphone, SANS déchargement) ; ${todo:+À REFAIRE (--suffix bis, une fois) : $todo; }bruts gardés $raw Gio, libre sur le disque de la séance $free Gio ; code 0"
  return 0
}

groupe() {
  _g_need groupe || return $?
  local n=$1 line steps s st where
  line=$(grep -m1 "^# groupe $n " "$VQ_PLAN") || { echo "groupe : groupe « $n » absent du plan ; code 2"; return 2; }
  echo "${line#\# }"
  steps=${line#* : }; steps=${steps%% ;*}
  while IFS=$'\t' read -r s st where; do
    [ -n "$s" ] || continue
    [ "$st" = "non filmée" ] && st="à filmer"
    if [ "$where" = "-" ]; then echo "   $s : $st"; else echo "   $s : $st ($where)"; fi
  done < <(_g_py "$G_EMI" prises --session "$VQLAB_SESSION" --etapes "$steps" | tr -d '\r')
  echo "groupe $n : $(wc -w <<<"$steps") étape(s) ; code 0"
}

etat_seance() {
  _g_need etat_seance || return $?
  _g bash "$R" --status "$VQLAB_SESSION"
  _g _g_py "$G_EMI" liste --session "$VQLAB_SESSION"
  echo "etat_seance : $VQLAB_SESSION ; code 0"
}
