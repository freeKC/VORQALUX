#!/usr/bin/env bash
# Essais d'ACQUISITION MULTICAPTEUR de l'application réceptrice sur le téléphone (directive du
# 2026-12-09, étape MS2). RÉSERVÉ À L'ORCHESTRATEUR (téléphone branché par adb).
#
# L'APK de DÉBOGAGE de com.vorqalux.app.debug contient l'activité .multicam.MultiCamActivity
# (absente de l'APK de publication) : découverte des caméras, capture Camera2 multicapteur
# supervisée (chien de garde, redémarrages, replis), puits de STATISTIQUES seules (aucun
# décodage), une ligne de statistiques par seconde, puis rapport et fermeture. Aucune action sur
# l'écran du téléphone n'est nécessaire.
#
#   research/tools/mc_rx_phone.sh install [--apk APK]
#       installe l'APK de débogage (adb install -r -g : accorde CAMERA, seule permission).
#   research/tools/mc_rx_phone.sh decouverte [--id ID]
#       découverte seule (aucune caméra ouverte) : rapatrie decouverte.json.
#   research/tools/mc_rx_phone.sh essai CAPTEURS [--tailles T] [--formats F] [--uc U] [--secondes N]
#       [--fps N] [--gabarit apercu|video] [--reglages auto|manuel] [--pose-us N] [--iso N]
#       [--seuil-ms N] [--panne P] [--persistante] [--pause D+N] [--id ID]
#       CAPTEURS : tous, natif, ou indices de source (rang par focale croissante) : 0 ; 0,1 ; 0,1,2.
#       T : 960x720 (tous) ou une taille par capteur ; F : yuv, prive ou un par capteur ;
#       U : aucun, distincts (PREVIEW, VIDEO_RECORD, VIDEO_CALL si annoncés) ou 1,3,5 ;
#       P : toutes@20, source1@20+5, puits@15+10 (pannes injectées côté application ; plusieurs
#       séparées par « ; ») ; --persistante : la panne d'une source survit aux redémarrages.
#   research/tools/mc_rx_phone.sh campagne [--secondes N] [--avec-pannes]
#       install, découverte, puis (N s chacun, 60 par défaut) : chaque capteur seul, chaque paire,
#       les trois, natif, à 960 × 720 en YUV ;
#       tailles différentes ; trois capteurs en 1280 × 960 puis 1920 × 1440 ; natif 4000 × 3000.
#       --avec-pannes : quatre essais de plus (blocage total, source persistante, puits lent, pause).
#   Décodage (MS3) : essai … --decodage [--empreinte SHA256] [--fils F,L] [--budget-fils N]
#       [--egaliseur] [--config JSON] [--sans-arret-fichier] : images soumises à la session rapide
#       native multi-sources (consentement automatique « first », filtré par --empreinte) ; défauts
#       de caméra du mode rapide FF1 (pose 8 ms, ISO 110, gabarit vidéo) et 1920 × 1080 ; arrêt dès
#       le fichier reconstruit ; bilan : SHA-256 relu, contribution de chaque capteur (instantané natif).
#   research/tools/mc_rx_phone.sh campagne-decodage --empreinte SHA256 [--secondes N] [--tailles T]
#       [--egaliseur] [--fils F,L] [--thermique-max N] [--attente-max S] [--ordre-inverse]
#       [--sans-empreinte]
#       install puis, MÊME durée (120 s par défaut), MÊMES tailles et réglages : natif (début),
#       s0, s1, s2, s0+s1, s0+s2, s1+s2, les trois, natif avec autant de fils que le trio,
#       natif en 3840 × 2160, natif (fin) ; avant chaque essai, attente d'un statut thermique
#       ≤ N (1) au plus S s (600), tracée ; tableau comparatif bilan_campagne.txt. --empreinte
#       exigée (sinon --sans-empreinte : conformité « non vérifié »).
#   Aperçu de visée (essais interactifs) : vignettes tirées des images déjà capturées, aucun flux
#       en plus ; --sans-apercu le coupe ; --apercu-visee : vignette de la seule source de visée ;
#       --rotation 0|90|180|270 s'ajoute si l'image n'est pas droite ; coupé dans les campagnes de
#       capture et de décodage, réduit à la source de visée dans la comparaison.
#   Protocole de mesure (essais avec --decodage) : une session native de VISÉE jetable lit le
#       bandeau ; après --visee-s N (2) secondes consécutives de bandeau sur la source --visee-source
#       K (principal par défaut), elle est fermée et effacée, et la session de MESURE est créée NEUVE :
#       l'origine du chronomètre est sa création (aucun symbole d'avance, par construction ; caméra
#       non rouverte). L'écran affiche « VISEZ L'ÉCRAN » et le compte à rebours ; sans visée stable
#       en --visee-max S (60) s : échec « jamais visé » ; bip au départ et à la fin (--sans-bip) ;
#       --visee-s 0 : pas de protocole. Bilan : temps jusqu'au fichier depuis l'origine, premier
#       bloc jusqu'au fichier, octets prouvés chaque seconde, débits au temps visé ; attente, pertes
#       de visée et gels à part. --libelle L : nom affiché en grand avant le départ.
#       --horodatage physique : SENSOR_TIMESTAMP physique remis au natif (option ; défaut : horodatage
#       de l'image ; l'écart physique − image est toujours tracé).
#   research/tools/mc_rx_phone.sh comparaison --empreinte SHA256 [--configs s1,s0s1,trio] [--repetitions 2]
#       [--pause-entre 20] [--secondes 40] [--octets-a 20] [--tailles T] [--fils F,L] [--egaliseur] …
#       install puis, par paire de répétitions, les configurations en ordre ALTERNÉ (A B C C B A) ;
#       nombre de répétitions PAIR (2, 4…) ; avant chaque essai : attente thermique, annonce (journal ;
#       nom en grand sur le téléphone), pause pour se replacer ; protocole de visée ; source de visée
#       exemptée de veille (essai refusé si la bibliothèque native ne le permet pas) ; --brut refusé.
#       Tableau bilan_comparaison.txt : par configuration, essais, réussis, échecs, dégradés (à part),
#       sans mesure (jamais visé, refusé) ; temps jusqu'au fichier des réussis ; octets prouvés à --octets-a s pour tous les
#       essais visés non dégradés. Configurations : natif, s0, s1, s2, s0s1, s0s2, s1s2, trio, natif-4k.
#   Enregistrement brut : essai … --brut [--brut-secondes N (20)] [--brut-source K] : plan Y complet
#       d'une source (principal ou source de visée par défaut) écrit au format vqlab-capture-1 à partir
#       du départ réel, en plus du décodage ; refusé si la place manque (réserve 2 Gio).
#   research/tools/mc_rx_phone.sh brut ID : rapatrie <ID>/brut (luma.raw, frames.jsonl, meta.json), vérifie la
#       taille de luma.raw, puis l'EFFACE du téléphone et vérifie l'effacement. Rejeu hors ligne :
#       vorqalux-lab fast-decode sur le dossier rapatrié.
#   --risque-redemarrage : seule façon de lancer --formats prive ou --uc imposés (le 2026-12-09,
#       « mixte » a fait redémarrer le téléphone et « trio-uc » a rendu un capteur muet).
#   `top` à mi-parcours : processus triés par CPU, liste entière (le HAL caméra y figure).
#   research/tools/mc_rx_phone.sh pull [ID]        rapatrie une sortie (ou toutes), sans l'enregistrement brut.
#   research/tools/mc_rx_phone.sh clean            supprime du téléphone les sorties (vq-multicam) ; vérifie.
#
# Options communes : --adb CHEMIN (faux adb de test), --dry-run (imprime sans exécuter), --out
# DOSSIER (défaut : ../work/multicam/phone/<date> à côté du dépôt), --apk APK.
# Le numéro de série n'apparaît jamais dans les sorties ni le journal (remplacé par le libellé
# S24PLUS-A) ; exactement un appareil branché est exigé. Le script ne modifie AUCUN réglage du
# téléphone ; il installe l'application, lit `dumpsys` et `top` (lecture seule), et n'arrête
# (am force-stop) que cette application, en cas de délai dépassé.
#
# Codes : 0 essais complets, plan TENU ; 1 étape en échec (adb, délai) ; 3 prérequis absent (aucun ou
# plusieurs appareils, APK absent) ; 4 rapport en échec (permission absente, combinaison refusée,
# abandon) ; 6 essai DÉGRADÉ (plan non tenu : capteur abandonné en route ou repli monocaméra au
# plan ; les mesures ne valent pas pour le plan demandé) ; 5 numéro de série retrouvé dans les
# sorties ou nettoyage non vérifié ; 64 usage.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/../.." && pwd)"
# Identifiant de l'APK de DÉBOGAGE (com.vorqalux.app.debug depuis le 2026-12-20, installé à côté
# de la version publiée com.vorqalux.app ; les classes gardent le paquet Kotlin
# com.vorqalux.receiver) ; VORQALUX_ANDROID_PKG=com.vorqalux.app pour un APK de débogage antérieur.
PKG="${VORQALUX_ANDROID_PKG:-com.vorqalux.app.debug}"
ACT="$PKG/com.vorqalux.receiver.multicam.MultiCamActivity"
EXT="/sdcard/Android/data/$PKG/files/vq-multicam"
LABEL=S24PLUS-A
apk="$depot/apps/android/app/build/outputs/apk/debug/app-debug.apk"
out=""
adb_bin=""
dry=0
run_id=""
secs=60
tailles=""
formats=""
uc=""
fps=""
gabarit=""
reglages=""
pose=""
iso=""
seuil=""
panne=""
persist=0
pause=""
pannes=0
decodage=0
empreinte=""
fils=""
budget=""
egaliseur=0
config=""
arret_fichier=1
secs_set=0
sans_empreinte=0
thermique_max=1
attente_max=600
ordre_inverse=0
risque=0
apercu=1
rotation=""
visee_s=""
visee_max=""
visee_source=""
bip=1
libelle=""
horodatage=""
brut=0
brut_s=""
brut_source=""
configs="s1,s0s1,trio"
reps=2
octets_a=20
comparaison=0
pause_entre=20

cmd="${1:-}"
[ $# -gt 0 ] && shift
pos=()
while [ $# -gt 0 ]; do
  case "$1" in
    --adb) adb_bin="$2"; shift 2 ;;
    --dry-run) dry=1; shift ;;
    --out) out="$2"; shift 2 ;;
    --apk) apk="$2"; shift 2 ;;
    --id) run_id="$2"; shift 2 ;;
    --secondes) secs="$2"; secs_set=1; shift 2 ;;
    --tailles) tailles="$2"; shift 2 ;;
    --formats) formats="$2"; shift 2 ;;
    --uc) uc="$2"; shift 2 ;;
    --fps) fps="$2"; shift 2 ;;
    --gabarit) gabarit="$2"; shift 2 ;;
    --reglages) reglages="$2"; shift 2 ;;
    --pose-us) pose="$2"; shift 2 ;;
    --iso) iso="$2"; shift 2 ;;
    --seuil-ms) seuil="$2"; shift 2 ;;
    --panne) panne="$2"; shift 2 ;;
    --persistante) persist=1; shift ;;
    --pause) pause="$2"; shift 2 ;;
    --avec-pannes) pannes=1; shift ;;
    --decodage) decodage=1; shift ;;
    --empreinte) empreinte="$2"; shift 2 ;;
    --fils) fils="$2"; shift 2 ;;
    --budget-fils) budget="$2"; shift 2 ;;
    --egaliseur) egaliseur=1; shift ;;
    --config) config="$2"; shift 2 ;;
    --sans-arret-fichier) arret_fichier=0; shift ;;
    --sans-empreinte) sans_empreinte=1; shift ;;
    --thermique-max) thermique_max="$2"; shift 2 ;;
    --attente-max) attente_max="$2"; shift 2 ;;
    --ordre-inverse) ordre_inverse=1; shift ;;
    --risque-redemarrage) risque=1; shift ;;
    --sans-apercu) apercu=0; shift ;;
    --apercu-visee) apercu=visee; shift ;;
    --rotation) rotation="$2"; shift 2 ;;
    --visee-s) visee_s="$2"; shift 2 ;;
    --visee-max) visee_max="$2"; shift 2 ;;
    --visee-source) visee_source="$2"; shift 2 ;;
    --sans-bip) bip=0; shift ;;
    --libelle) libelle="$2"; shift 2 ;;
    --horodatage) horodatage="$2"; shift 2 ;;
    --brut) brut=1; shift ;;
    --brut-secondes) brut_s="$2"; shift 2 ;;
    --brut-source) brut_source="$2"; shift 2 ;;
    --configs) configs="$2"; shift 2 ;;
    --repetitions) reps="$2"; shift 2 ;;
    --pause-entre) pause_entre="$2"; shift 2 ;;
    --octets-a) octets_a="$2"; shift 2 ;;
    -h|--help) sed -n '2,/^set -uo pipefail/p' "$0"; exit 0 ;;
    --*) echo "option inconnue : $1" >&2; exit 64 ;;
    *) pos+=("$1"); shift ;;
  esac
done

py() { PYTHONIOENCODING=utf-8 python -I -X utf8 "$@"; }
winpath() { if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi; }

stamp=$(date +%Y%m%d-%H%M%S)
[ -n "$out" ] || out="$(cd "$depot/.." && pwd)/work/multicam/phone/$stamp"
[ "$dry" = 1 ] && out="$out-dry-run"
mkdir -p "$out"
journal="$out/journal.txt"
touch "$journal"

SERIAL=""
# Remplace le numéro de série (valeur littérale) par le libellé, et toute adresse réseau.
masque() {
  local l
  while IFS= read -r l || [ -n "$l" ]; do
    if [ -n "$SERIAL" ]; then l="${l//"$SERIAL"/$LABEL}"; fi
    printf '%s\n' "$l"
  done | sed -E 's/[0-9]{1,3}(\.[0-9]{1,3}){3}(:[0-9]+)?/<adresse>/g'
}
log() { printf '%s\n' "$*" | masque | tee -a "$journal"; }
A() {
  if [ "$dry" = 1 ]; then printf '[dry-run] adb %s\n' "$*" | tee -a "$journal"; return 0; fi
  local rc
  MSYS_NO_PATHCONV=1 timeout --kill-after=10 "${STEP_TIMEOUT:-600}" "$ADB" "$@" 2>&1 | masque | tee -a "$journal"
  rc=${PIPESTATUS[0]}
  return "$rc"
}
A_to() {
  local f="$1"; shift
  if [ "$dry" = 1 ]; then printf '[dry-run] adb %s > %s\n' "$*" "$f" | tee -a "$journal"; return 0; fi
  local rc
  MSYS_NO_PATHCONV=1 timeout --kill-after=10 "${STEP_TIMEOUT:-600}" "$ADB" "$@" 2>&1 | masque > "$f"
  rc=${PIPESTATUS[0]}
  return "$rc"
}
Q() { MSYS_NO_PATHCONV=1 timeout --kill-after=5 60 "$ADB" "$@" 2>/dev/null | tr -d '\r'; }

setup_adb() {
  # shellcheck disable=SC1091
  source "$depot/tools/env.sh" >/dev/null 2>&1 || true
  if [ -n "$adb_bin" ]; then ADB="$adb_bin"; else ADB="${ANDROID_HOME:-}/platform-tools/adb"; fi
}

device() {
  if [ "$dry" = 1 ]; then
    log "[dry-run] adb devices   (exactement un appareil en état « device » exigé, sinon code 3)"
    return 0
  fi
  [ -n "$SERIAL" ] && return 0
  local list n abi
  list=$(MSYS_NO_PATHCONV=1 "$ADB" devices 2>/dev/null | tr -d '\r' | awk 'NR>1 && $2=="device"{print $1}')
  n=$(printf '%s\n' "$list" | grep -c . || true)
  if [ "$n" -eq 0 ]; then log "aucun appareil adb en état « device » : NOT RUN"; return 3; fi
  if [ "$n" -gt 1 ]; then log "$n appareils branchés : n'en laisser qu'un"; return 3; fi
  SERIAL="$list"
  export ANDROID_SERIAL="$SERIAL"
  abi=$(Q shell getprop ro.product.cpu.abi)
  log "appareil : $LABEL (numéro de série masqué), ABI $abi"
  return 0
}

probe() {
  local tag="$1" dir="$2"
  A_to "$dir/${tag}_battery.txt" shell dumpsys battery || true
  A_to "$dir/${tag}_thermique.txt" shell dumpsys thermalservice || true
}

# ---------------------------------------------------------------------------------------------
do_install() {
  [ -f "$apk" ] || { log "APK absent : $apk (cd apps/android && ./gradlew --offline assembleDebug)"; return 3; }
  log "APK : $(basename "$apk"), $(wc -c < "$apk") octets, SHA-256 $(sha256sum "$apk" | cut -d' ' -f1)"
  device || return $?
  A install -r -g "$(winpath "$apk")" || { log "ÉCHEC de l'installation"; return 1; }
  return 0
}

check_id() {
  [[ "$run_id" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$ ]] || { log "identifiant invalide : $run_id"; return 64; }
  return 0
}

do_decouverte() {
  [ -n "$run_id" ] || run_id="d$(date +%Y%m%d-%H%M%S)"
  check_id || return $?
  device || return $?
  log "-- découverte $run_id"
  launch "am start -S -W -n $ACT --ez vq_decouverte true --es vq_id $run_id" 60 0
}

# Extras de l'intention ; rien de ce qui suit n'est interprété par le shell du téléphone
# (valeurs contrôlées : aucun espace, aucune apostrophe).
extras() {
  # « ; » n'est permis que dans vq_panne, seule valeur passée entre apostrophes au shell du téléphone.
  local caps="$1" e="" v re='^[A-Za-z0-9_.,+@-]*$' rep='^[A-Za-z0-9_.,+@;-]*$'
  for v in "$caps" "$tailles" "$formats" "$uc" "$pause" "$fps" "$gabarit" "$reglages" "$pose" "$iso" "$seuil"; do
    [[ "$v" =~ $re ]] || { log "valeur refusée (caractères permis : lettres, chiffres, . , + @ -) : $v" >&2; return 64; }
  done
  [[ "$panne" =~ $rep ]] || { log "--panne refusée (caractères permis : lettres, chiffres, . , + @ ; -) : $panne" >&2; return 64; }
  # Incident du 2026-12-09 : PRIVATE par ImageReader ou use cases imposés = redémarrage du téléphone
  # (« mixte ») ou capteur muet (« trio-uc ») ; seulement avec --risque-redemarrage.
  if [[ ",$formats," =~ ,(prive|private|privé), ]] || { [ -n "$uc" ] && [ "$uc" != aucun ] && [ "$uc" != non ]; }; then
    if [ "$risque" != 1 ]; then
      log "REFUS : --formats prive et --uc imposés ont fait redémarrer le téléphone le 2026-12-09 (essai « mixte ») ou rendu un capteur muet (« trio-uc ») ; --risque-redemarrage pour les lancer délibérément" >&2
      return 64
    fi
    log "ATTENTION : configuration à risque lancée délibérément (--risque-redemarrage)" >&2
  fi
  e="--es vq_capteurs $caps --ei vq_secondes $secs"
  [ -n "$tailles" ] && e="$e --es vq_tailles $tailles"
  [ -n "$formats" ] && e="$e --es vq_formats $formats"
  [ -n "$uc" ] && e="$e --es vq_uc $uc"
  [ -n "$fps" ] && e="$e --ei vq_fps $fps"
  [ -n "$gabarit" ] && e="$e --es vq_gabarit $gabarit"
  [ -n "$reglages" ] && e="$e --es vq_reglages $reglages"
  [ -n "$pose" ] && e="$e --ei vq_pose_us $pose"
  [ -n "$iso" ] && e="$e --ei vq_iso $iso"
  [ -n "$seuil" ] && e="$e --ei vq_seuil_ms $seuil"
  [ -n "$panne" ] && e="$e --es vq_panne '$panne'"
  [ "$persist" = 1 ] && e="$e --ez vq_panne_persistante true"
  [ -n "$pause" ] && e="$e --es vq_pause $pause"
  [ "$risque" = 1 ] && e="$e --ez vq_risque_redemarrage true"
  [ "$apercu" = 0 ] && e="$e --ez vq_apercu false"
  [ "$apercu" = visee ] && e="$e --es vq_apercu visee"
  if [ -n "$libelle" ]; then
    [[ "$libelle" =~ ^[A-Za-z0-9][A-Za-z0-9._+-]{0,47}$ ]] || { log "--libelle : [A-Za-z0-9._+-], 48 caractères au plus" >&2; return 64; }
    e="$e --es vq_libelle $libelle"
  fi
  if [ "$brut" = 1 ]; then
    for v in "$brut_s" "$brut_source"; do [[ "$v" =~ ^[0-9]*$ ]] || { log "--brut-secondes, --brut-source : entiers" >&2; return 64; }; done
    e="$e --ez vq_brut true"
    [ -n "$brut_s" ] && e="$e --ei vq_brut_s $brut_s"
    [ -n "$brut_source" ] && e="$e --ei vq_brut_source $brut_source"
  elif [ -n "$brut_s$brut_source" ]; then
    log "--brut-secondes, --brut-source exigent --brut" >&2; return 64
  fi
  if [ -n "$rotation" ]; then
    [[ "$rotation" =~ ^(0|90|180|270)$ ]] || { log "--rotation : 0, 90, 180 ou 270" >&2; return 64; }
    e="$e --ei vq_rotation $rotation"
  fi
  if [ "$decodage" = 1 ]; then
    for v in "$fils" "$budget"; do
      [[ "$v" =~ $re ]] || { log "valeur refusée : $v" >&2; return 64; }
    done
    [ -z "$empreinte" ] || [[ "$empreinte" =~ ^[0-9a-fA-F]{64}$ ]] || { log "--empreinte : 64 chiffres hexadécimaux" >&2; return 64; }
    [[ "$config" != *"'"* ]] || { log "--config : apostrophe interdite" >&2; return 64; }
    e="$e --ez vq_decodage true"
    [ -n "$empreinte" ] && e="$e --es vq_empreinte_attendue $empreinte"
    [ -n "$fils" ] && e="$e --es vq_fils $fils"
    [ -n "$budget" ] && e="$e --ei vq_budget_fils $budget"
    [ "$egaliseur" = 1 ] && e="$e --ez vq_egaliseur true"
    [ -n "$config" ] && e="$e --es vq_config '$config'"
    [ "$arret_fichier" = 0 ] && e="$e --ez vq_arret_fichier false"
    for v in "$visee_s" "$visee_max" "$visee_source"; do [[ "$v" =~ ^[0-9]*$ ]] || { log "--visee-s, --visee-max, --visee-source : entiers" >&2; return 64; }; done
    [ -n "$visee_s" ] && e="$e --ei vq_visee_s $visee_s"
    [ -n "$visee_max" ] && e="$e --ei vq_visee_max_s $visee_max"
    [ -n "$visee_source" ] && e="$e --ei vq_visee_source $visee_source"
    [ "$bip" = 0 ] && e="$e --ez vq_bip false"
    [ "$comparaison" = 1 ] && e="$e --ez vq_comparaison true"
    if [ -n "$horodatage" ]; then
      [[ "$horodatage" =~ ^(physique|image)$ ]] || { log "--horodatage : physique ou image" >&2; return 64; }
      e="$e --es vq_horodatage $horodatage"
    fi
  elif [ -n "$empreinte$fils$budget$config$visee_s$visee_max$visee_source$horodatage" ] || [ "$egaliseur" = 1 ] || [ "$bip" = 0 ]; then
    log "--empreinte, --fils, --budget-fils, --egaliseur, --config, --visee-*, --sans-bip, --horodatage exigent --decodage" >&2; return 64
  fi
  printf '%s' "$e"
}

do_essai() {
  local caps="${pos[0]:-}"
  [ -n "$caps" ] || { log "CAPTEURS exigé : tous, natif, ou indices (0 ; 0,1 ; 0,1,2)"; return 64; }
  [[ "$secs" =~ ^[1-9][0-9]*$ ]] || { log "--secondes : entier > 0"; return 64; }
  [ -n "$run_id" ] || run_id="e$(date +%Y%m%d-%H%M%S)-$(printf '%s' "$caps" | tr ',+' '--')"
  check_id || return $?
  local e
  e=$(extras "$caps") || return 64
  device || return $?
  log "-- essai $run_id : capteurs $caps, ${secs} s${tailles:+, tailles $tailles}${formats:+, formats $formats}${uc:+, use cases $uc}${panne:+, panne $panne}${pause:+, pause $pause}${libelle:+, libellé $libelle}"
  # Avec décodage, l'attente de visée (au plus --visee-max, 60 s) précède la durée mesurée.
  local wait=0
  [ "$decodage" = 1 ] && wait="${visee_max:-60}"
  launch "am start -S -W -n $ACT $e --es vq_id $run_id" "$((secs + 90 + wait))" "$((secs + wait))"
}

# Lance l'intention, attend rapport.json (relevé `top` à mi-parcours), rapatrie, résume.
launch() {
  local remote="$1" budget="$2" half=$(( ${3:-0} / 2 ))
  local dir="$out/$run_id"
  mkdir -p "$dir"
  if [ "$dry" = 0 ] && [ "$(Q shell "test -e $EXT/$run_id && echo oui")" = oui ]; then
    log "la sortie $run_id existe déjà sur le téléphone : autre --id"; return 64
  fi
  local tstamp=""
  [ "$dry" = 1 ] || tstamp=$(Q shell date "'+%m-%d %H:%M:%S.000'")
  probe avant "$dir"
  log "   adb shell $remote"
  A_to "$dir/am_start.txt" shell "$remote" || { log "ÉCHEC de am start (voir am_start.txt)"; return 1; }
  if [ "$dry" = 1 ]; then
    log "[dry-run] attente de $EXT/$run_id/rapport.json (au plus $budget s), top à mi-parcours, puis rapatriement"
    pull_run "$run_id" "$dir"
    return 0
  fi
  cat "$dir/am_start.txt" >> "$journal"
  if grep -qE 'Error|Exception|Permission Denial' "$dir/am_start.txt"; then
    log "ÉCHEC : intention refusée ($(grep -m1 -E 'Error|Exception|Permission Denial' "$dir/am_start.txt"))"; return 1
  fi
  local t0 done=0 topdone=0; t0=$(date +%s)
  while [ $(( $(date +%s) - t0 )) -lt "$budget" ]; do
    if [ "$(Q shell "test -f $EXT/$run_id/rapport.json && echo oui")" = oui ]; then done=1; break; fi
    if [ "$topdone" = 0 ] && [ "$half" -gt 0 ] && [ $(( $(date +%s) - t0 )) -ge "$half" ]; then
      # Deux itérations à 1 s : la seconde donne un taux sur l'intervalle ; colonnes imposées
      # (ligne de commande entière : nom du processus du HAL) ; tri par %CPU (2e colonne, -s 2) et
      # liste ENTIÈRE (pas de -m) : le HAL caméra y figure même s'il n'est pas en tête. Le résumé
      # retrie lui-même la dernière itération. À vérifier sur l'appareil.
      A_to "$dir/top_mi_parcours.txt" shell top -b -n 2 -d 1 -s 2 -o PID,%CPU,CMDLINE || true
      topdone=1
    fi
    sleep 2
  done
  local status=0
  if [ "$done" = 0 ]; then
    log "ÉCHEC : pas de rapport après $budget s ; arrêt de l'application (am force-stop $PKG)"
    A shell am force-stop "$PKG" || true
    status=1
  fi
  pull_run "$run_id" "$dir" || status=1
  A_to "$dir/logcat.txt" shell "logcat -d -v time -T '$tstamp' -s VQ-MC:V AndroidRuntime:E" || true
  probe apres "$dir"
  if [ -f "$dir/rapport.json" ]; then
    summary "$dir"; local src=$?
    [ "$src" != 0 ] && [ "$status" = 0 ] && status=$src
  else
    log "rapport.json non rapatrié"
    status=1
  fi
  if [ -n "$SERIAL" ] && grep -rqF -- "$SERIAL" "$out"; then log "ÉCHEC : numéro de série retrouvé dans $out"; return 5; fi
  return "$status"
}

pull_run() {
  local id="$1" dir="$2" f st=0
  mkdir -p "$dir"
  for f in rapport.json etat.json decouverte.json trace.jsonl trace_natif.jsonl; do
    if ! A pull "$EXT/$id/$f" "$(winpath "$dir")/$f" >/dev/null; then
      [ "$f" = rapport.json ] && { log "   rapport.json non rapatrié"; st=1; }
    fi
  done
  # Les fichiers rapatriés passent eux aussi par le masque (le système peut y écrire le numéro).
  if [ "$dry" = 0 ] && [ -n "$SERIAL" ]; then
    for f in "$dir"/*.json "$dir"/*.jsonl; do
      [ -f "$f" ] || continue
      if grep -qF -- "$SERIAL" "$f"; then masque < "$f" > "$f.tmp" && mv "$f.tmp" "$f"; fi
    done
  fi
  return "$st"
}

# Résumé d'un rapport et de sa trace ; code 4 si rapport en échec.
summary() {
  local dir="$1"
  py - "$dir" <<'EOF' | tee -a "$journal" "$dir/resume.txt"
import json, os, statistics, sys
sys.stdout.reconfigure(newline=chr(10))
d = sys.argv[1]
try:
    r = json.load(open(os.path.join(d, "rapport.json"), encoding="utf-8"))
except Exception as e:
    print(f"rapport illisible : {e}"); sys.exit(4)
def n(v, f="{:.1f}"):
    return "-" if v is None else f.format(v)
print(f"--- {r.get('run_id')} : {r.get('nature')}")
print(f"ok {r.get('ok')} ; état {r.get('etat')} ; plan tenu {r.get('plan_tenu')} ; erreurs : {'; '.join(r.get('erreurs') or []) or 'aucune'}")
p = r.get("parametres") or {}
print("paramètres : " + ", ".join(f"{k}={p[k]}" for k in ("vq_capteurs", "vq_tailles", "vq_formats", "vq_uc", "vq_secondes", "vq_panne", "vq_pause") if k in p))
dec = r.get("decouverte") or {}
if dec:
    print(f"découverte : groupes {dec.get('groupes')}, défaut {dec.get('groupe_par_defaut')}, synchronisation {dec.get('synchronisation')}, "
          f"use cases {dec.get('stream_use_cases')}, concurrentes {dec.get('concurrentes')}")
plan = r.get("plan") or {}
for f in plan.get("flux") or []:
    print(f"  flux source {f.get('source')} : capteur {f.get('id_physique') or 'natif'}, f = {f.get('focale_mm')} mm, {f.get('taille')} {f.get('format')}, use case {f.get('use_case_nom')}")
for note in plan.get("notes") or []:
    print(f"  note : {note}")
c = r.get("cumuls") or {}
for s in c.get("sources") or []:
    print(f"source {s.get('source')} : {n(s.get('fps_moyen'), '{:.2f}')} i/s sur {n(s.get('temps_actif_s'))} s d'activité, reçues {s.get('recues')}, livrées {s.get('livrees')}, "
          f"abandonnées par le puits {s.get('abandonnees_puits')}, masquées (injection) {s.get('masquees_injection')}, "
          f"métadonnées exactes {s.get('meta_exactes')} / non disponibles à l'image {s.get('meta_non_dispo_image')} (dont tardives possibles ; tardives vues {s.get('meta_tardives')}), "
          f"valeurs du résultat précédent {s.get('meta_precedentes')}, écart horodatage physique − image {s.get('ecart_ts_physique_image_moy_us')} µs, "
          f"horodatage égal au logique {s.get('ts_egal_logique')}, horodatage physique exact / estimé {s.get('horodatage_physique_exact')} / {s.get('horodatage_physique_estime')}, "
          f"résultat physique absent {s.get('resultat_physique_absent')}, tampons perdus {s.get('tampons_perdus')}")
# Synchronisation : moyenne et dispersion des décalages par paire sur toutes les secondes.
pairs = {}
pairs_img = {}
try:
    for line in open(os.path.join(d, "trace.jsonl"), encoding="utf-8"):
        o = json.loads(line)
        if o.get("t") != "stats":
            continue
        for q in o.get("sync") or []:
            if q.get("decalage_moy_us") is not None:
                pairs.setdefault((q["source"], q["ref"]), []).append(q["decalage_moy_us"])
        for q in o.get("sync_images") or []:
            if q.get("decalage_moy_us") is not None:
                pairs_img.setdefault((q["source"], q["ref"]), []).append((q["decalage_moy_us"], q.get("appariees"), q.get("images_ref")))
except FileNotFoundError:
    pass
for (s, ref), v in sorted(pairs.items()):
    sd = statistics.pstdev(v) if len(v) > 1 else 0.0
    print(f"décalage s{s} − s{ref} (métadonnées, synchronisation {c.get('type_synchronisation')}) : moyenne {statistics.fmean(v):+.1f} µs, dispersion des moyennes à la seconde {sd:.1f} µs, min {min(v):+.1f}, max {max(v):+.1f} ({len(v)} s)")
for (s, ref), v in sorted(pairs_img.items()):
    m = [x[0] for x in v]
    app = sum(x[1] or 0 for x in v)
    tot = sum(x[2] or 0 for x in v)
    print(f"décalage s{s} − s{ref} (horodatages d'images) : moyenne {statistics.fmean(m):+.1f} µs, min {min(m):+.1f}, max {max(m):+.1f} ; "
          f"images appariées à moins d'une demi-période {app} / {tot}")
print(f"redémarrages {c.get('redemarrages')}, replis {c.get('replis')}, abandon {r.get('abandon')} ; configuration {r.get('configuration_ms')} ms ; "
      f"première image {r.get('premiere_image_ms')} ms ; récupération {r.get('recuperation_ms')} ms ; fermeture {r.get('fermeture_ms')} ms")
for x in r.get("redemarrages") or []:
    print(f"  redémarrage à {x.get('s')} s : {x.get('incident')} ({x.get('motif')}), sources {x.get('sources')}, abandonnée {x.get('abandonnee')}, "
          f"silence avant décision {x.get('silence_avant_decision_ms')} ms, délai {x.get('delai_ms')} ms")
if r.get("fermetures_bloquees_ms") or r.get("fil_controle_retards_ms"):
    print(f"  ATTENTION : fermetures encore bloquées à la réouverture {r.get('fermetures_bloquees_ms')} ms ; retards du fil de contrôle {r.get('fil_controle_retards_ms')} ms")
for x in r.get("controles_session") or []:
    print(f"  isSessionConfigurationSupported (gén. {x.get('gen')}) : {x.get('isSessionConfigurationSupported')} {x.get('detail') or ''}")
dc = r.get("decodage") or {}
if dc:
    b = dc.get("bilan") or {}
    print(f"DÉCODAGE : {b.get('statut')} ({b.get('motif')}) ; fichier {b.get('fichier')} {b.get('taille')} octets ; SHA-256 relu {b.get('sha256_relu')} ; "
          f"attendu {b.get('sha256_attendu')} : {b.get('conforme_attendu')} ; arrêt : {r.get('arret')}")
    fin = dc.get("final") or {}
    g = fin.get("global") or {}
    print(f"  global : états distincts {g.get('etats_distincts')}, communs {g.get('etats_communs')}, uniques {g.get('etats_uniques')} ; contradictions {g.get('contradictions')} ; "
          f"octets prouvés {g.get('octets_prouves')} ; temps utile jusqu'au fichier {g.get('temps_utile_reconstruction_s')} s (ouverture {g.get('ouverture_premiere_image_ms')} ms à part) ; débit utile moyen {g.get('debit_utile_moyen_o_s')} o/s ; "
          f"recouvrement des états {g.get('recouvrement_etats')} (ordre {g.get('ordre_matrices')})")
    for x in fin.get("sources") or []:
        print(f"  s{x.get('source')} : images {x.get('images_soumises')} soumises / {x.get('images_acceptees')} acceptées, états vus {x.get('etats_vus')} "
              f"(exclusifs {x.get('etats_exclusifs')}, partagés {x.get('etats_partages')}), blocs valides {x.get('blocs_valides')}, symboles « premiers arrivés » {x.get('symboles_premiers_arrives')} "
              f"(doublons soi {x.get('doublons_soi')}, autrui {x.get('doublons_autrui')}), codes {x.get('codes_soumission')}")
    if dc.get("source_native_0_arretee"):
        print("  source native 0 (créée d'office) arrêtée : s0 non choisi")
    for x in fin.get("sources") or []:
        if x.get("horodatage_remis_physique") is not None or x.get("jamais_vus") is not None:
            print(f"  s{x.get('source')} : horodatage physique remis {x.get('horodatage_remis_physique')} images (écart moyen au logique {x.get('ecart_remis_image_moy_us')} µs) ; "
                  f"jamais vus {x.get('jamais_vus')} (sans bandeau {x.get('jamais_vus_sans_bandeau')}, entre états vus {x.get('jamais_vus_entre_etats_vus')}, pendant une veille {x.get('jamais_vus_pendant_veille')}) ; "
                  f"veille exemptée {x.get('veille_exemptee')}, réveils {x.get('reveils')} (images ignorées au réveil {x.get('images_ignorees_au_reveil')}, au plus {x.get('images_ignorees_au_reveil_max')}) ; "
                  f"veille {x.get('images_ignorees_veille')} images ignorées ; secondes visées (natif) {x.get('secondes_visees_natif')} ; gels {x.get('gels')}")
v = r.get("visee") or {}
if v:
    print(f"VISÉE : {v.get('etat')} sur s{v.get('source')} ({v.get('n_s')} s de bandeau exigées, au plus {v.get('max_s')} s) ; attente de visée {v.get('attente_visee_s')} s ; "
          f"temps visé {v.get('temps_vise_s')} s ; pertes de visée {v.get('pertes_visee_s')} s {v.get('pertes_visee')} ; gels {v.get('gels_s')} s ; temps jusqu'au fichier (depuis l'origine) {v.get('temps_jusqu_au_fichier_s')} s ; "
          f"premier bloc → fichier {v.get('premier_bloc_jusqu_au_fichier_s')} s ; débit utile au temps visé {v.get('debit_utile_vise_o_s')} o/s ; symboles avant l'origine {v.get('symboles_recus_avant_origine')}")
    if v.get("bascule"):
        print(f"  bascule visée → mesure : {v.get('bascule')}")
    for x in v.get("sources") or []:
        print(f"  s{x.get('source')} : {x.get('etats_par_s_vise')} états/s et {x.get('blocs_par_s_vise')} blocs/s au temps visé")
b = r.get("enregistrement_brut") or {}
if b:
    print(f"ENREGISTREMENT BRUT : s{b.get('source')} {b.get('largeur')}x{b.get('hauteur')}, {b.get('images_ecrites')} images écrites, "
          f"{b.get('images_abandonnees_enregistreur')} abandonnées par l'enregistreur, incomplet {b.get('incomplet')}, erreur {b.get('erreur')} "
          f"(rapatrier puis effacer : research/tools/mc_rx_phone.sh brut {r.get('run_id')})")
m = r.get("mesures") or {}
if m:
    print(f"thermique {m.get('thermique_debut')} → {m.get('thermique_fin')} ; marge 10 s {m.get('marge_thermique_10s_debut')} → {m.get('marge_thermique_10s_fin')} ; "
          f"CPU de l'application {n(m.get('cpu_processus_coeurs_moyens'), '{:.2f}')} cœur")
top = os.path.join(d, "top_mi_parcours.txt")
if os.path.exists(top):
    # Dernière itération (après la dernière ligne d'en-tête « PID »), retriée par %CPU ici même.
    rows, hal = [], None
    for l in open(top, encoding="utf-8", errors="replace"):
        f = l.split()
        if len(f) >= 3 and f[0] == "PID":
            rows, hal = [], None
            continue
        if len(f) >= 3 and f[0].isdigit():
            try:
                cpu = float(f[1])
            except ValueError:
                continue
            rows.append((cpu, " ".join(f)))
            if "camera" in l.lower() and "provider" in l.lower():
                hal = " ".join(f)
    rows.sort(key=lambda x: -x[0])
    if rows:
        print("top (dernière itération, par %CPU) : " + " | ".join(x[1] for x in rows[:8]))
    print("top (HAL caméra) : " + (hal or "absent de la liste"))
if r.get("ok"):
    sys.exit(0)
if r.get("etat") == "degrade":
    print("ESSAI DÉGRADÉ : plan non tenu, mesures à ne pas attribuer au plan demandé")
    sys.exit(6)
sys.exit(4)
EOF
  return "${PIPESTATUS[0]}"
}

do_pull() {
  device || return $?
  local ids
  if [ -n "${pos[0]:-}" ]; then
    ids="${pos[0]}"
  elif [ "$dry" = 1 ]; then
    A shell ls "$EXT"; ids="<id>"
  else
    ids=$(Q shell ls "$EXT")
  fi
  local id st=0
  for id in $ids; do
    [[ "$id" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$ ]] || continue
    [ "$id" = decouverte.json ] && continue
    pull_run "$id" "$out/$id" || st=1
    if [ "$dry" = 0 ] && [ -f "$out/$id/rapport.json" ]; then summary "$out/$id"; rc=$?
      # Un échec (4) l'emporte sur un essai dégradé (6).
      if [ "$rc" != 0 ] && { [ "$st" = 0 ] || { [ "$rc" = 4 ] && [ "$st" = 6 ]; }; }; then st=$rc; fi
    fi
  done
  if [ -n "$SERIAL" ] && grep -rqF -- "$SERIAL" "$out"; then log "ÉCHEC : numéro de série retrouvé dans $out"; return 5; fi
  log "rapatrié dans $out"
  return "$st"
}

do_clean() {
  device || return $?
  A shell rm -rf "$EXT" || true
  if [ "$dry" = 1 ]; then return 0; fi
  if [ "$(Q shell "test -e $EXT && echo oui")" = oui ]; then log "ATTENTION : $EXT subsiste sur le téléphone"; return 5; fi
  log "téléphone nettoyé : $EXT supprimé"
  return 0
}

# Un essai de la campagne : réglages remis à zéro, identifiant préfixé.
camp_run() {
  local label="$1" caps="$2"; shift 2
  tailles=""; formats=""; uc=""; panne=""; persist=0; pause=""; libelle=""
  while [ $# -gt 0 ]; do
    case "$1" in
      tailles=*) tailles="${1#tailles=}" ;;
      libelle=*) libelle="${1#libelle=}" ;;
      formats=*) formats="${1#formats=}" ;;
      uc=*) uc="${1#uc=}" ;;
      panne=*) panne="${1#panne=}" ;;
      persistante) persist=1 ;;
      pause=*) pause="${1#pause=}" ;;
    esac
    shift
  done
  run_id="${camp_prefix}-$label"
  pos=("$caps")
  # Campagnes : aperçu de visée coupé (rendu à l'écran 8 fois par seconde : coût CPU et GPU qui
  # fausserait la comparaison) ; viser d'abord avec un essai interactif. Comparaison : vignette de
  # la seule source de visée (même coût d'une configuration à l'autre, camp_apercu=visee).
  apercu="${camp_apercu:-0}"
  do_essai
}

# Code le plus grave d'une suite d'essais : un échec (4) l'emporte sur un essai dégradé (6).
pire() { # pire ACTUEL NOUVEAU
  local st="$1" rc="$2"
  if [ "$rc" != 0 ] && { [ "$st" = 0 ] || { [ "$rc" = 4 ] && [ "$st" = 6 ]; }; }; then echo "$rc"; else echo "$st"; fi
}

# Attente thermique avant un essai : statut courant (dumpsys thermalservice, lecture seule) ≤
# --thermique-max, au plus --attente-max s ; au-delà l'essai part quand même, et c'est tracé.
attente_thermique() { # attente_thermique DOSSIER_DE_L_ESSAI
  local dir="$1" t0 st waited
  mkdir -p "$dir"
  if [ "$dry" = 1 ]; then log "[dry-run] attente thermique : statut ≤ $thermique_max, au plus $attente_max s"; return 0; fi
  t0=$(date +%s)
  while :; do
    st=$(Q shell dumpsys thermalservice | awk -F': *' '/^Thermal Status:/{print $2; exit}')
    waited=$(( $(date +%s) - t0 ))
    if [[ "$st" =~ ^[0-9]+$ ]] && [ "$st" -le "$thermique_max" ]; then
      log "   thermique $st ≤ $thermique_max après $waited s d'attente"
      printf '{"statut_thermique":%s,"seuil":%s,"attente_s":%s,"depasse":false}\n' "$st" "$thermique_max" "$waited" > "$dir/attente_thermique.json"
      return 0
    fi
    if [ "$waited" -ge "$attente_max" ]; then
      log "   ATTENTION : thermique « ${st:-?} » au-dessus de $thermique_max après $waited s : essai lancé quand même"
      printf '{"statut_thermique":"%s","seuil":%s,"attente_s":%s,"depasse":true}\n' "${st:-?}" "$thermique_max" "$waited" > "$dir/attente_thermique.json"
      return 0
    fi
    sleep "${MC_THERMAL_POLL:-10}"
  done
}

# Campagne de décodage : même durée, mêmes tailles, mêmes réglages ; seule la sélection change.
# Références monocaméra au début ET à la fin (dérive thermique visible), plus deux références
# « honnêtes » : natif avec autant de fils que le trio au total, natif en 3840 × 2160.
do_campagne_decodage() {
  local st=0 rc
  camp_prefix="${run_id:-cd$stamp}"
  [ "$secs_set" = 1 ] || secs=120
  local t="${tailles:-1920x1080}" f="${fils:-2,2}" b0="$budget"
  if [ -z "$empreinte" ] && [ "$sans_empreinte" = 0 ]; then
    log "campagne-decodage : --empreinte SHA256 exigée (consentement automatique filtré, SHA-256 relu vérifié) ; --sans-empreinte pour s'en passer"
    return 64
  fi
  [ -n "$empreinte" ] || log "ATTENTION : campagne SANS empreinte attendue : premier manifeste valide accepté, conformité « non vérifié »"
  [[ "$f" =~ ^[1-8],[1-8]$ ]] || { log "--fils : F,L de 1 à 8"; return 64; }
  # Natif « fils élargis » : autant de fils de pipeline que le trio au total (bornés à 8 + 1 + 8).
  local fr="${f%,*}" ld="${f#*,}" tot wf wl
  tot=$(( 3 * (fr + 1 + ld) ))
  wf=$(( (tot - 1 + 1) / 2 )); [ "$wf" -gt 8 ] && wf=8
  wl=$(( tot - 1 - wf )); [ "$wl" -gt 8 ] && wl=8
  local wb=$(( wf + 1 + wl )); [ -n "$b0" ] && [ "$b0" -gt "$wb" ] && wb="$b0"; [ "$wb" -lt 16 ] && wb=16
  decodage=1
  do_install; rc=$?
  [ "$rc" = 0 ] || { log "campagne interrompue : installation en échec (code $rc)"; return "$rc"; }
  local middle=("s0|0" "s1|1" "s2|2" "s0s1|0,1" "s0s2|0,2" "s1s2|1,2" "trio|0,1,2")
  if [ "$ordre_inverse" = 1 ]; then
    local k rev=(); for (( k=${#middle[@]}-1; k>=0; k-- )); do rev+=("${middle[$k]}"); done; middle=("${rev[@]}")
  fi
  local runs=("natif-debut|natif|$t|$f|$b0" )
  local m; for m in "${middle[@]}"; do runs+=("$m|$t|$f|$b0"); done
  runs+=("natif-fils|natif|$t|$wf,$wl|$wb" "natif-4k|natif|3840x2160|$f|$b0" "natif-fin|natif|$t|$f|$b0")
  log "campagne de décodage : ${#runs[@]} essais de $secs s, ordre $([ "$ordre_inverse" = 1 ] && echo inversé || echo direct), attente thermique ≤ $thermique_max (au plus $attente_max s)"
  local r label caps rt rf rb ids=()
  for r in "${runs[@]}"; do
    IFS='|' read -r label caps rt rf rb <<< "$r"
    attente_thermique "$out/${camp_prefix}-dec-$label"
    fils="$rf"; budget="$rb"
    camp_run "dec-$label" "$caps" "tailles=$rt"; rc=$?
    ids+=("${camp_prefix}-dec-$label")
    [ "$rc" = 0 ] || log "   essai $label : code $rc"
    st=$(pire "$st" "$rc")
  done
  fils="$f"; budget="$b0"
  [ "$dry" = 1 ] || py - "$out" "${ids[@]}" <<'EOF' | tee -a "$journal" "$out/bilan_campagne.txt"
import json, os, sys
out, ids = sys.argv[1], sys.argv[2:]
print("Comparaison : même durée de capture (depuis la première image de toutes les sources), mêmes réglages de caméra ;")
print("« utile s » = throughput.seconds_useful_to_complete du natif (temps capteur de la première vue de l'émission à la reconstruction) ;")
print("« ouverture ms » = première image acceptée depuis la création de la session (ouverture de la caméra comprise), à part ;")
print("« premiers arrivés » = symboles nouveaux crédités au premier arrivé (PAS une contribution marginale : comparer les essais entre eux).")
print("« visée » = protocole (fichier en s depuis l'origine de la visée stable / débit utile au temps visé en Kio/s / attente de visée s / pertes de visée s).")
print("essai | taille | fils | état | décodage | utile s | ouverture ms | octets prouvés | états distincts | communs | états exclusifs par source | premiers arrivés par source | thermique début→fin (marge) | attente thermique s | visée | SHA-256 conforme")
for i in ids:
    try:
        r = json.load(open(os.path.join(out, i, "rapport.json"), encoding="utf-8"))
    except Exception:
        print(f"{i} | rapport absent"); continue
    p = r.get("parametres") or {}
    dc = r.get("decodage") or {}
    b = dc.get("bilan") or {}
    fin = dc.get("final") or {}
    g = fin.get("global") or {}
    src = fin.get("sources") or []
    excl = ", ".join(f"s{x.get('source')}={x.get('etats_exclusifs')}" for x in src)
    prem = ", ".join(f"s{x.get('source')}={x.get('symboles_premiers_arrives')}" for x in src)
    m = r.get("mesures") or {}
    th = f"{m.get('thermique_debut')}→{m.get('thermique_fin')} ({m.get('marge_thermique_10s_debut')}→{m.get('marge_thermique_10s_fin')})"
    try:
        at = json.load(open(os.path.join(out, i, "attente_thermique.json"), encoding="utf-8"))
        att = f"{at.get('attente_s')}{' DÉPASSÉE' if at.get('depasse') else ''}"
    except Exception:
        att = "-"
    conf = b.get("conforme_attendu")
    conf = "non vérifié" if conf is None else conf
    v = r.get("visee") or {}
    rate = v.get("debit_utile_vise_o_s")
    vis = f"{v.get('etat')} {v.get('temps_jusqu_au_fichier_s')} / {None if rate is None else round(rate / 1024, 1)} / {v.get('attente_visee_s')} / {v.get('pertes_visee_s')}" if v else "-"
    print(f"{i} | {p.get('vq_tailles')} | {p.get('vq_fils')} | {r.get('etat')} | {b.get('statut')} | {g.get('temps_utile_reconstruction_s')} | "
          f"{g.get('ouverture_premiere_image_ms')} | {g.get('octets_prouves')} | {g.get('etats_distincts')} | {g.get('etats_communs')} | {excl} | {prem} | {th} | {att} | {vis} | {conf}")
print("Réglages communs : pose 8 ms, ISO 110, gabarit vidéo, réduction de bruit, accentuation et stabilisations coupées si annoncées.")
print("Différences restantes avec le chemin de production monocaméra (FastCamera) : pas de chauffe AE/AF/AWB suivie du verrouillage AF et AWB ;")
print("AF continu du gabarit ; numérotation des images identique (écarts d'horodatage).")
EOF
  log "campagne de décodage terminée : ${#runs[@]} essais de $secs s, tailles $t, code $st ; sorties dans $out"
  return "$st"
}

# Rapatrie l'enregistrement brut d'un essai, vérifie, puis l'efface du téléphone.
do_brut() {
  local id="${pos[0]:-}"
  [[ "$id" =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$ ]] || { log "brut : identifiant d'essai exigé (research/tools/mc_rx_phone.sh brut ID)"; return 64; }
  device || return $?
  local rem="$EXT/$id/brut" dir="$out/$id/brut"
  mkdir -p "$out/$id"
  if [ "$dry" = 1 ]; then
    A pull "$rem" "$(winpath "$out/$id")"; A shell rm -rf "$rem"; return 0
  fi
  if [ "$(Q shell "test -f $rem/meta.json && echo oui")" != oui ]; then
    log "brut : $rem/meta.json absent (pas d'enregistrement, ou enregistrement incomplet) : rien n'est effacé"; return 1
  fi
  local rsize lsize
  rsize=$(Q shell "stat -c %s $rem/luma.raw")
  A pull "$rem" "$(winpath "$out/$id")" >/dev/null || { log "brut : ÉCHEC du rapatriement : rien n'est effacé"; return 1; }
  lsize=$(wc -c < "$dir/luma.raw" 2>/dev/null || echo -1)
  if ! [[ "$rsize" =~ ^[0-9]+$ ]] || [ "$lsize" != "$rsize" ] || [ ! -f "$dir/meta.json" ] || [ ! -f "$dir/frames.jsonl" ]; then
    log "brut : vérification en échec (luma.raw $lsize octets rapatriés pour ${rsize:-?} sur le téléphone) : rien n'est effacé"; return 1
  fi
  if [ -n "$SERIAL" ] && grep -qF -- "$SERIAL" "$dir/meta.json"; then masque < "$dir/meta.json" > "$dir/meta.json.tmp" && mv "$dir/meta.json.tmp" "$dir/meta.json"; fi
  log "brut : $id rapatrié dans $dir ($lsize octets de luma.raw, $(wc -l < "$dir/frames.jsonl") images) ; rejeu : vorqalux-lab fast-decode"
  A shell rm -rf "$rem" || true
  if [ "$(Q shell "test -e $rem && echo oui")" = oui ]; then log "ATTENTION : $rem subsiste sur le téléphone"; return 5; fi
  log "brut : effacé du téléphone"
  return 0
}

# Comparaison préparée pour la main : ordre ALTERNÉ, répétitions, annonce, pause, protocole de visée.
do_comparaison() {
  local st=0 rc
  camp_prefix="${run_id:-cmp$stamp}"
  [ "$secs_set" = 1 ] || secs=40
  if [ -z "$empreinte" ] && [ "$sans_empreinte" = 0 ]; then
    log "comparaison : --empreinte SHA256 exigée ; --sans-empreinte pour s'en passer"; return 64
  fi
  # Ordre équilibré seulement avec un nombre PAIR de répétitions (A B C C B A) : rangs moyens égaux.
  [[ "$reps" =~ ^(2|4|6|8|10)$ ]] || { log "--repetitions : nombre PAIR de 2 à 10 (A B C C B A par paire ; un nombre impair déséquilibre l'ordre)"; return 64; }
  [[ "$octets_a" =~ ^[1-9][0-9]*$ ]] || { log "--octets-a : entier > 0 (s)"; return 64; }
  [ "$brut" = 1 ] && { log "comparaison : --brut refusé (l'écriture du plan Y chargerait certains essais seulement) ; faire un essai dédié hors tableau"; return 64; }
  [[ "$pause_entre" =~ ^[0-9]+$ ]] && [ "$pause_entre" -le 600 ] || { log "--pause-entre : 0 à 600 s"; return 64; }
  local t="${tailles:-1920x1080}" c caps tt
  local -a cfgs order=()
  IFS=',' read -r -a cfgs <<< "$configs"
  [ "${#cfgs[@]}" -ge 1 ] || { log "--configs : au moins une configuration"; return 64; }
  for c in "${cfgs[@]}"; do
    case "$c" in natif|s0|s1|s2|s0s1|s0s2|s1s2|trio|natif-4k) ;; *) log "--configs : « $c » inconnue (natif, s0, s1, s2, s0s1, s0s2, s1s2, trio, natif-4k)"; return 64 ;; esac
  done
  local r k
  for (( r=1; r<=reps; r++ )); do
    if (( r % 2 == 1 )); then for c in "${cfgs[@]}"; do order+=("$c|$r"); done
    else for (( k=${#cfgs[@]}-1; k>=0; k-- )); do order+=("${cfgs[$k]}|$r"); done; fi
  done
  decodage=1
  comparaison=1
  camp_apercu=visee
  do_install; rc=$?
  [ "$rc" = 0 ] || { log "comparaison interrompue : installation en échec (code $rc)"; return "$rc"; }
  local n=${#order[@]} i=0 item rr ids=()
  log "comparaison : ${#cfgs[@]} configuration(s) × $reps répétition(s) = $n essais de $secs s visées, ordre alterné : $(printf '%s ' "${order[@]%%|*}")"
  log "   protocole : ${visee_s:-2} s de bandeau sur la source de visée avant le départ, attente au plus ${visee_max:-60} s ; pause de $pause_entre s avant chaque essai"
  for item in "${order[@]}"; do
    c="${item%%|*}"; rr="${item##*|}"; i=$((i + 1))
    case "$c" in
      natif) caps=natif; tt="$t" ;; natif-4k) caps=natif; tt=3840x2160 ;;
      s0) caps=0; tt="$t" ;; s1) caps=1; tt="$t" ;; s2) caps=2; tt="$t" ;;
      s0s1) caps=0,1; tt="$t" ;; s0s2) caps=0,2; tt="$t" ;; s1s2) caps=1,2; tt="$t" ;; trio) caps=0,1,2; tt="$t" ;;
    esac
    attente_thermique "$out/${camp_prefix}-$c-r$rr"
    log "== ESSAI $i/$n : ${c^^} (répétition $rr/$reps) : REPLACEZ-VOUS, puis visez l'écran ; lancement dans $pause_entre s =="
    [ "$dry" = 1 ] || sleep "$pause_entre"
    camp_run "$c-r$rr" "$caps" "tailles=$tt" "libelle=$c-r$rr"; rc=$?
    ids+=("${camp_prefix}-$c-r$rr")
    [ "$rc" = 0 ] || log "   essai $c-r$rr : code $rc"
    st=$(pire "$st" "$rc")
  done
  camp_apercu=0
  comparaison=0
  [ "$dry" = 1 ] || py - "$out" "$camp_prefix" "$octets_a" "$reps" "$secs" "${ids[@]}" <<'EOF' | tee -a "$journal" "$out/bilan_comparaison.txt"
import json, os, statistics, sys
out, prefix, T, reps, secs, ids = sys.argv[1], sys.argv[2], float(sys.argv[3]), int(sys.argv[4]), float(sys.argv[5]), sys.argv[6:]
def f(v, fmt="{:.1f}"):
    return "-" if v is None else fmt.format(v)
def bytes_at(v, t):
    # Octets prouvés à t s de l'origine : fichier entier s'il est reconstruit avant t, sinon dernier relevé ≤ t.
    tf = v.get("temps_jusqu_au_fichier_s")
    if tf is not None and tf <= t and v.get("octets_prouves_fin") is not None:
        return v.get("octets_prouves_fin")
    pts = [p for p in (v.get("octets_prouves_serie") or []) if p[0] <= t]
    return pts[-1][1] if pts else (0 if v.get("origine_s") is not None else None)
print("Comparaison, protocole de visée : session de MESURE neuve créée à l'origine (aucun symbole d'avance) ; temps visé = celui de la source de visée.")
print(f"essai | config | rép. | état | visée | décodage | fichier s | premier bloc → fichier s | octets prouvés à {T:g} s | débit visé Kio/s | attente visée s | pertes visée s | gels s | veille exemptée | thermique")
rows_by = {}
for i in ids:
    cfg, rep = i[len(prefix) + 1:].rsplit("-r", 1)
    try:
        r = json.load(open(os.path.join(out, i, "rapport.json"), encoding="utf-8"))
    except Exception:
        rows_by.setdefault(cfg, []).append({"cat": "echec", "visee": None})
        print(f"{i} | {cfg} | {rep} | rapport absent"); continue
    v = r.get("visee") or {}
    b = (r.get("decodage") or {}).get("bilan") or {}
    m = r.get("mesures") or {}
    etat, vis, statut = r.get("etat"), v.get("etat"), b.get("statut")
    if vis == "jamais_visee" or (vis != "visee" and etat != "degrade"):
        cat = "jamais_vise"
    elif etat == "degrade":
        cat = "degrade"
    elif statut == "PASS" and etat == "termine":
        cat = "reussi"
    else:
        cat = "echec"
    rate = v.get("debit_utile_vise_o_s")
    tf, fb = v.get("temps_jusqu_au_fichier_s"), v.get("premier_bloc_jusqu_au_fichier_s")
    ba = bytes_at(v, T) if v else None
    ex = (v.get("veille_source_de_visee") or {}).get("exemptee")
    row = {"cat": cat, "fichier": tf if cat == "reussi" else None, "premier": fb if cat == "reussi" else None,
           "octets": ba if cat in ("reussi", "echec") else None, "debit": None if rate is None else rate / 1024,
           "attente": v.get("attente_visee_s"), "pertes": v.get("pertes_visee_s"), "gels": v.get("gels_s"), "rep": rep, "id": i}
    rows_by.setdefault(cfg, []).append(row)
    print(f"{i} | {cfg} | {rep} | {etat} | {vis} | {statut} | {f(tf)} | {f(fb)} | {f(ba, '{:.0f}')} | {f(row['debit'])} | {f(row['attente'])} | "
          f"{f(row['pertes'])} | {f(row['gels'])} | {ex} | {m.get('thermique_debut')}→{m.get('thermique_fin')}")
print()
def agg(rows, k):
    xs = [x[k] for x in rows if x.get(k) is not None]
    if not xs:
        return "-"
    return f"{statistics.fmean(xs):.1f} [{min(xs):.1f} – {max(xs):.1f}] ({len(xs)})"
print("Par configuration : moyenne [min – max] (n). Essais DÉGRADÉS (plan non tenu) et SANS MESURE (jamais visé, essai refusé) comptés à part, jamais moyennés.")
print(f"config | essais | réussis | échecs | dégradés | sans mesure | fichier s (réussis) | premier bloc → fichier s (réussis) | octets prouvés à {T:g} s (réussis et échecs) | pertes visée s | gels s")
for cfg, rows in rows_by.items():
    c = {k: [x for x in rows if x["cat"] == k] for k in ("reussi", "echec", "degrade", "jamais_vise")}
    kept = c["reussi"] + c["echec"]
    print(f"{cfg} | {len(rows)} | {len(c['reussi'])} | {len(c['echec'])} | {len(c['degrade'])} | {len(c['jamais_vise'])} | {agg(c['reussi'], 'fichier')} | "
          f"{agg(c['reussi'], 'premier')} | {agg(kept, 'octets')} | {agg(kept, 'pertes')} | {agg(kept, 'gels')}")
    for x in c["degrade"]:
        print(f"   dégradé, hors moyennes : {x['id']}")
print()
if T > secs:
    print(f"ATTENTION : --octets-a {T:g} s dépasse la durée mesurée ({secs:g} s) : octets au dernier relevé.")
print("Fichier reconstruit avant la visée stable : impossible (session de mesure neuve à l'origine).")
print("Fils : la forme --fils F,L s'applique PAR SOURCE ; un essai à trois sources a trois fois plus de fils de pipeline qu'un essai à une source.")
balanced = reps % 2 == 0
print("RAPPEL : UNE séance, téléphone tenu À LA MAIN ; moyennes et étendues de cette séance seulement, sans barre d'erreur au-delà"
      + (" ; ordre équilibré (A B C C B A) : compense une dérive LINÉAIRE (chauffe, fatigue), pas une dérive quelconque." if balanced else " ; ordre NON équilibré."))
EOF
  log "comparaison terminée : $n essais, code $st ; sorties dans $out (bilan_comparaison.txt)"
  return "$st"
}

do_campagne() {
  local st=0 rc
  camp_prefix="${run_id:-c$stamp}"
  do_install; rc=$?
  [ "$rc" = 0 ] || { log "campagne interrompue : installation en échec (code $rc)"; return "$rc"; }
  run_id="$camp_prefix-decouverte"; do_decouverte; rc=$?; [ "$rc" = 0 ] || st=$rc
  local base="tailles=960x720"
  local runs=(
    "s0|0|$base" "s1|1|$base" "s2|2|$base"
    "s0s1|0,1|$base" "s0s2|0,2|$base" "s1s2|1,2|$base"
    "trio|0,1,2|$base" "natif|natif|$base"
    "tailles-diff|0,1,2|tailles=960x720,1920x1440,960x720"
    "trio-1280|0,1,2|tailles=1280x960" "trio-1920|0,1,2|tailles=1920x1440"
    "natif-4000|natif|tailles=4000x3000"
  )
  if [ "$pannes" = 1 ]; then
    runs+=(
      "panne-totale|0,1,2|$base panne=toutes@20"
      "panne-source|0,1,2|$base panne=source2@20 persistante"
      "puits-lent|0,1,2|$base panne=puits@20+10"
      "pause|0,1,2|$base pause=20+5"
    )
  fi
  local r label caps opts
  for r in "${runs[@]}"; do
    IFS='|' read -r label caps opts <<< "$r"
    # shellcheck disable=SC2086
    camp_run "$label" "$caps" $opts; rc=$?
    [ "$rc" = 0 ] || log "   essai $label : code $rc"
    st=$(pire "$st" "$rc")
  done
  log "campagne terminée : ${#runs[@]} essais, code $st ; sorties dans $out (nettoyage du téléphone : research/tools/mc_rx_phone.sh clean)"
  return "$st"
}

do_campagne-decodage() { do_campagne_decodage; }

case "$cmd" in
  install|decouverte|essai|pull|clean|campagne|campagne-decodage|comparaison|brut) ;;
  -h|--help|"") sed -n '2,/^set -uo pipefail/p' "$0"; exit 0 ;;
  *) echo "sous-commande inconnue : $cmd" >&2; sed -n '2,/^set -uo pipefail/p' "$0"; exit 64 ;;
esac
setup_adb
log "== research/tools/mc_rx_phone.sh $cmd ($stamp) : sorties $out =="
"do_$cmd"
rc=$?
[ "$dry" = 1 ] && log "dry-run : rien n'a été exécuté"
if [ -n "$SERIAL" ] && grep -rqF -- "$SERIAL" "$out"; then log "ÉCHEC : numéro de série retrouvé dans $out"; exit 5; fi
exit "$rc"
