#!/usr/bin/env bash
# Préparation de la SÉANCE H, sans le propriétaire ni le téléphone (aucun adb, aucune fenêtre).
# Mode d'emploi : docs/reports/H_seance_mode_emploi.md ; registre : docs/reports/data/h_seance/.
#
# Deux phases, autour du gel du registre (lab/tools/seanceH/geler_registre_H.py) :
#
#   bash lab/tools/seanceH/preparer_seance_H.sh construire --seance DOSSIER [--binaires-G DOSSIER_BIN_G]
#        [-j 4] [--simulation]
#     1. arbre PROPRE exigé sur les chemins suivis (geler_registre_H.py --suivis) ; révision git relevée ;
#     2. CONSTRUIT LUI-MÊME, depuis ce commit (source tools/env.sh dans chaque commande) :
#        cargo build --release --offline -p vorqalux -p vorqalux-desktop   (vorqalux.exe, vorqalux-tx.exe :
#          le paquet de l'émetteur s'appelle vorqalux-desktop ; « -p vorqalux-tx » ne reconstruit PAS
#          l'exécutable de l'émetteur et laisserait un vieux binaire en place, sans message) ;
#        ff1-labreplay (--manifest-path crates/fast/labreplay/Cargo.toml, son propre CARGO_TARGET_DIR ;
#          Cargo.lock créé par la construction retiré s'il n'existait pas) ;
#        APK de débogage : gradlew assembleDebug -Pvq.buildNative=true (apps/android) ;
#        chaque exécutable est pris au chemin que CETTE commande cargo déclare (--message-format json) :
#        un exécutable absent de la déclaration arrête tout (code 3) ;
#     3. arbre toujours propre après la construction ; binaires copiés dans DOSSIER/bin, SHA-256
#        (SHA256SUMS.txt), versions, commandes, commit : DOSSIER/bin/revision.json ;
#        --binaires-G : copie des binaires figés de G dans DOSSIER/bin/G, SHA-256 comparés à registre_G.json ;
#     4. fichiers émis gA_12m.bin et gC_512k.bin engendrés dans DOSSIER, fichiers_sha256.txt.
#     Ensuite : geler_registre_H.py --figer --seance DOSSIER, commit du registre SEUL, publication.
#
#   bash lab/tools/seanceH/preparer_seance_H.sh finaliser --seance DOSSIER [--mise-en-route] [--reglages-de
#        session.env | --serie SÉRIE] [--ecran N] [--distance-cm 32] [--simulation]
#     --mise-en-route (le jour même, AVANT le gel) : registre PROVISOIRE calculé sur l'arbre propre, env_H.sh
#     pour la seule mise en route du volet A (VQ_H_PHASE=mise_en_route : rien de compté) ; après le gel,
#     relancer finaliser SANS cette option (registre FIGÉ) avant le premier essai compté ;
#     1. registre docs/reports/data/h_seance/registre_H.json FIGÉ et vérifié (--verifier --seance, code 0) ;
#     2. copie figée des outils dans DOSSIER/gel-<commit>/ (lab/tools, lab/campaigns, tools/mc_rx_phone.sh,
#        tools/env.sh, h_seance), registre copié, plan des prises copié (VQ_PLAN) ;
#     3. session.env (série reprise sans l'afficher, pose 8 ms, ISO 110, écran) et env_H.sh (relu) ;
#     4. écran A et HDR lus SANS fenêtre (vorqalux-tx displays --json) ; place libre contre la place exigée.
#
# --simulation (essai à blanc) : RIEN n'est construit (commandes imprimées) ; binaires pris dans VQ_TX,
# VQ_RX, VQ_LABREPLAY, VQ_APK ou aux chemins de construction habituels s'ils existent, sinon doublures
# texte ; arbre modifié admis (marqué) ; finaliser emploie un registre PROVISOIRE écrit dans DOSSIER
# (--sans-sources si l'arbre est modifié) ; écrans non lus. Un dossier de simulation ne sert jamais à filmer.
# Codes : 0 prêt ; 2 usage ; 3 arbre, registre ou construction refusés ; 4 place insuffisante ; 1 autre.
set -euo pipefail
export MSYS_NO_PATHCONV=1

ICI=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
DEPOT=$(cd "$ICI/../../.." && pwd)
ICI=$(cygpath -m "$ICI" 2> /dev/null || echo "$ICI")
DEPOT=$(cygpath -m "$DEPOT" 2> /dev/null || echo "$DEPOT")
GELER=$ICI/geler_registre_H.py
# Répertoires de construction : à côté du dépôt (comme tools/env.sh), surchargeables.
CIBLES=${VQ_TARGET_BASE:-$(cd "$DEPOT/.." && pwd)/.target}
CIBLES=$(cygpath -m "$CIBLES" 2> /dev/null || echo "$CIBLES")
REG_DEPOT=$DEPOT/docs/reports/data/h_seance/registre_H.json
PY() { python -I -B -X utf8 "$@" | tr -d '\r'; }
fin() { echo "preparer_seance_H $PHASE : $2 ; code $1"; exit "$1"; }
# VQ_H_GIT (essais à blanc seulement) : script bash qui remplace git (arbre propre, HEAD avancé).
git() { if [ -n "${VQ_H_GIT:-}" ]; then bash "$VQ_H_GIT" "$@"; else command git "$@"; fi; }

PHASE=${1:-}
[ $# -gt 0 ] && shift
S="" SIMU=0 BING="" J=4 REGLAGES="" SERIE="" ECRAN=0 DIST=32 MER=0
while [ $# -gt 0 ]; do
  case "$1" in
    --seance) S=$2; shift 2 ;;
    --simulation) SIMU=1; shift ;;
    --mise-en-route) MER=1; shift ;;
    --binaires-G) BING=$2; shift 2 ;;
    -j) J=$2; shift 2 ;;
    --reglages-de) REGLAGES=$2; shift 2 ;;
    --serie) SERIE=$2; shift 2 ;;
    --ecran) ECRAN=$2; shift 2 ;;
    --distance-cm) DIST=$2; shift 2 ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2 ;;
    *) fin 2 "option inconnue $1" ;;
  esac
done
case "$PHASE" in construire|finaliser) ;; *) PHASE=? ; fin 2 "phase « construire » ou « finaliser » attendue" ;; esac
[ -n "$S" ] || fin 2 "--seance DOSSIER exigé"
case "$S" in *" "*) fin 2 "--seance : chemin SANS espace exigé" ;; esac
[[ "$J" =~ ^[1-9][0-9]?$ ]] || fin 2 "-j : entier attendu"
[[ "$ECRAN" =~ ^[0-9]+$ ]] || fin 2 "--ecran : index attendu"
[[ "$DIST" =~ ^[0-9]+([.][0-9]+)?$ ]] || fin 2 "--distance-cm : nombre attendu"
[ -z "$SERIE" ] || [[ "$SERIE" =~ ^[A-Za-z0-9._:-]+$ ]] || fin 2 "--serie : valeur invalide"
mkdir -p "$S" || fin 1 "$S non créé"
S=$(cd "$S" && pwd); S=$(cygpath -m "$S" 2> /dev/null || echo "$S")
[ "$SIMU" = 1 ] && echo "== SIMULATION : rien n'est construit ; ce dossier ne sert jamais à filmer"

mapfile -t SUIVIS < <(PY "$GELER" --suivis)
# Relecture B1 : « grep -v » sans ligne rend 1 ; sous set -euo pipefail l'affectation quittait le script en silence
# quand l'arbre était PROPRE (seul cas admis hors simulation).
etat_arbre() { git -C "$DEPOT" status --porcelain --untracked-files=all -- "${SUIVIS[@]}" | { grep -v 'docs/reports/data/h_seance/registre_H.json$' || true; } | wc -l; }

# ======================================================================== construire
if [ "$PHASE" = construire ]; then
  [ -e "$S/bin/revision.json" ] && fin 1 "$S/bin existe déjà : dossier de séance neuf exigé"
  commit=$(git -C "$DEPOT" rev-parse HEAD)
  sale=$(etat_arbre)
  propre=true
  if [ "$sale" -gt 0 ]; then
    [ "$SIMU" = 1 ] || fin 3 "$sale fichier(s) modifié(s) ou nouveau(x) sous les chemins suivis : committer d'abord (geler_registre_H.py --suivis)"
    propre=false
    echo "   arbre MODIFIÉ ($sale fichier(s)) : admis en simulation seulement"
  fi
  echo "   commit $commit, arbre $([ "$propre" = true ] && echo propre || echo modifié)"
  mkdir -p "$S/bin"
  T0=$(date +%s)
  LOCK_AVANT=0; [ -e "$DEPOT/crates/fast/labreplay/Cargo.lock" ] && LOCK_AVANT=1
  C1="cd $DEPOT && source tools/env.sh && cargo build --release --offline -j $J -p vorqalux -p vorqalux-desktop --message-format json-render-diagnostics"
  C2="cd $DEPOT && source tools/env.sh && CARGO_TARGET_DIR=$CIBLES/ff1-labreplay cargo build --release --offline -j $J --manifest-path crates/fast/labreplay/Cargo.toml --message-format json-render-diagnostics"
  C3="cd $DEPOT/apps/android && source ../../tools/env.sh && ./gradlew assembleDebug -Pvq.buildNative=true"
  declare -A SRC=()
  # Chemin d'un exécutable déclaré par la sortie JSON de cargo (artefact de cible « bin » de ce nom).
  exe_de() {
    PY - "$1" "$2" <<'EOF'
import json, sys
nom, f = sys.argv[1], sys.argv[2]
exe = None
for ln in open(f, encoding="utf-8", errors="replace"):
    if not ln.startswith("{"):
        continue
    try:
        m = json.loads(ln)
    except ValueError:
        continue
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m["target"]["name"] == nom \
            and "bin" in m["target"]["kind"]:
        exe = m["executable"]
print(exe or "")
EOF
  }
  if [ "$SIMU" = 1 ]; then
    printf '   [simulation] %s\n' "$C1" "$C2" "$C3"
    SRC[vorqalux.exe]=${VQ_RX:-$CIBLES/main/release/vorqalux.exe}
    SRC[vorqalux-tx.exe]=${VQ_TX:-$CIBLES/main/release/vorqalux-tx.exe}
    SRC[ff1-labreplay.exe]=${VQ_LABREPLAY:-$CIBLES/ff1-labreplay/release/ff1-labreplay.exe}
    SRC[app-debug.apk]=${VQ_APK:-$DEPOT/apps/android/app/build/outputs/apk/debug/app-debug.apk}
  else
    echo "   construction 1/3 : vorqalux et vorqalux-desktop"
    bash -c "$C1" > "$S/bin/cargo_main.jsonl" 2> "$S/bin/cargo_main.err" || fin 3 "cargo (vorqalux, vorqalux-desktop) en échec : $S/bin/cargo_main.err"
    SRC[vorqalux.exe]=$(exe_de vorqalux "$S/bin/cargo_main.jsonl")
    SRC[vorqalux-tx.exe]=$(exe_de vorqalux-tx "$S/bin/cargo_main.jsonl")
    echo "   construction 2/3 : ff1-labreplay"
    bash -c "$C2" > "$S/bin/cargo_labreplay.jsonl" 2> "$S/bin/cargo_labreplay.err" || fin 3 "cargo (ff1-labreplay) en échec : $S/bin/cargo_labreplay.err"
    SRC[ff1-labreplay.exe]=$(exe_de ff1-labreplay "$S/bin/cargo_labreplay.jsonl")
    if [ "$LOCK_AVANT" = 0 ] && [ -e "$DEPOT/crates/fast/labreplay/Cargo.lock" ] \
       && ! git -C "$DEPOT" ls-files --error-unmatch crates/fast/labreplay/Cargo.lock > /dev/null 2>&1; then
      rm -f "$DEPOT/crates/fast/labreplay/Cargo.lock"
      echo "   crates/fast/labreplay/Cargo.lock créé par la construction : retiré (ni suivi ni ignoré)"
    fi
    echo "   construction 3/3 : APK de débogage (bibliothèque native reconstruite)"
    bash -c "$C3" > "$S/bin/gradle.out" 2>&1 || fin 3 "gradle assembleDebug en échec : $S/bin/gradle.out"
    SRC[app-debug.apk]=$DEPOT/apps/android/app/build/outputs/apk/debug/app-debug.apk
    for n in vorqalux.exe vorqalux-tx.exe ff1-labreplay.exe; do
      [ -n "${SRC[$n]}" ] || fin 3 "$n : aucun exécutable de ce nom déclaré par la commande cargo (nom de paquet ? « -p vorqalux-tx » ne reconstruit pas l'émetteur)"
    done
    sale2=$(etat_arbre)
    [ "$sale2" -gt 0 ] && fin 3 "la construction a modifié $sale2 fichier(s) suivi(s) (git status) : rien n'est gardé"
  fi
  : > "$S/bin/SHA256SUMS.txt"
  declare -A SHA=() VER=() FRAIS=()
  for n in vorqalux.exe vorqalux-tx.exe ff1-labreplay.exe app-debug.apk; do
    src=${SRC[$n]}
    if [ -f "$src" ]; then
      cp "$src" "$S/bin/$n"
      m=$(stat -c %Y "$src")
      FRAIS[$n]=$([ "$SIMU" = 1 ] && echo "non construit, simulation" || { [ "$m" -ge "$T0" ] && echo écrit || echo "inchangé, déjà à jour"; })
    else
      [ "$SIMU" = 1 ] || fin 1 "$n introuvable : $src"
      printf 'DOUBLURE DE SIMULATION (%s absent)\n' "$n" > "$S/bin/$n"
      FRAIS[$n]=doublure
    fi
    SHA[$n]=$(sha256sum "$S/bin/$n" | cut -d' ' -f1)
    echo "${SHA[$n]}  $n" >> "$S/bin/SHA256SUMS.txt"
    VER[$n]=""
    case "$n" in vorqalux.exe|vorqalux-tx.exe)
      [ "${FRAIS[$n]}" = doublure ] || VER[$n]=$("$S/bin/$n" --version 2> /dev/null | head -1 | tr -d '\r' || true) ;;
    esac
    echo "   $n : SHA-256 ${SHA[$n]} (${FRAIS[$n]}${VER[$n]:+, ${VER[$n]}})"
  done
  vqlab=$CIBLES/lab/release/vqlab.exe
  vqlab_sha=$([ -f "$vqlab" ] && sha256sum "$vqlab" | cut -d' ' -f1 || echo absent)
  cargo_v=$([ "$SIMU" = 1 ] && echo "non lu (simulation)" || bash -c "cd $DEPOT && source tools/env.sh && cargo -V" 2> /dev/null | tr -d '\r')
  PY - "$S/bin/revision.json" "$commit" "$propre" "$SIMU" "$cargo_v" "$vqlab_sha" "$C1" "$C2" "$C3" \
       "vorqalux.exe=${SHA[vorqalux.exe]}=${VER[vorqalux.exe]}=${FRAIS[vorqalux.exe]}" \
       "vorqalux-tx.exe=${SHA[vorqalux-tx.exe]}=${VER[vorqalux-tx.exe]}=${FRAIS[vorqalux-tx.exe]}" \
       "ff1-labreplay.exe=${SHA[ff1-labreplay.exe]}==${FRAIS[ff1-labreplay.exe]}" \
       "app-debug.apk=${SHA[app-debug.apk]}==${FRAIS[app-debug.apk]}" <<'EOF'
import json, sys, time
out, commit, propre, simu, cargo, vqlab, c1, c2, c3, *bins = sys.argv[1:]
r = {"commit": commit, "arbre_propre": propre == "true", "simulation": simu == "1", "cargo": cargo,
     "date": time.strftime("%Y-%m-%dT%H:%M:%S"), "commandes": [c1, c2, c3],
     "vqlab_exe_sha256": vqlab, "vqlab_note": "outil de capture du labo, non reconstruit (comme en séance G)",
     "sha256": {}, "versions": {}, "fraicheur": {}}
for b in bins:
    n, sha, ver, frais = b.split("=", 3)
    r["sha256"][n], r["versions"][n], r["fraicheur"][n] = sha, ver or None, frais
json.dump(r, open(out, "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=1)
EOF
  if [ -n "$BING" ]; then
    mkdir -p "$S/bin/G"
    for n in vorqalux.exe vorqalux-tx.exe ff1-labreplay.exe; do
      [ -f "$BING/$n" ] || fin 1 "--binaires-G : $BING/$n absent"
      cp "$BING/$n" "$S/bin/G/$n"
    done
    PY - "$DEPOT/docs/reports/data/g_seance/registre_G.json" "$S/bin/G" <<'EOF' || fin 3 "binaires de G : SHA-256 ≠ registre_G.json"
import hashlib, json, os, sys
reg, d = json.load(open(sys.argv[1], encoding="utf-8")), sys.argv[2]
ok = True
for n, b in reg["binaires"].items():
    sha = hashlib.sha256(open(os.path.join(d, n), "rb").read()).hexdigest()
    print(f"   G/{n} : SHA-256 {'= registre_G' if sha == b['sha256'] else '≠ REGISTRE_G'}")
    ok &= sha == b["sha256"]
sys.exit(0 if ok else 1)
EOF
  fi
  PY "$GELER" --engendrer "$S" | sed 's/^/   /'
  PY "$GELER" --sha256-fichiers > "$S/fichiers_sha256.txt"
  fin 0 "$S/bin prêt (commit ${commit:0:12}$([ "$SIMU" = 1 ] && echo ', SIMULATION')) ; ensuite : python -I -B -X utf8 lab/tools/seanceH/geler_registre_H.py --figer --seance $S"
fi

# ======================================================================== finaliser
[ -f "$S/bin/revision.json" ] || fin 3 "$S/bin/revision.json absent : phase « construire » d'abord"
# --mise-en-route : AVANT le gel, registre PROVISOIRE (mise en route seulement, rien de compté) ; arbre propre exigé
# hors simulation. Sans --mise-en-route : registre FIGÉ du dépôt exigé (hors simulation).
if [ "$SIMU" = 1 ] || [ "$MER" = 1 ]; then
  REG=$S/registre_H_provisoire.json
  vopt=()
  if [ "$(etat_arbre)" -gt 0 ]; then
    [ "$SIMU" = 1 ] || fin 3 "mise en route : arbre modifié sous les chemins suivis : committer d'abord"
    vopt=(--sans-sources)
  fi
  rm -f "$REG"
  PY "$GELER" --provisoire --seance "$S" --sortie "$REG" "${vopt[@]}" | sed 's/^/   /' || fin 3 "registre provisoire non écrit"
else
  REG=$REG_DEPOT
  [ -f "$REG" ] || fin 3 "registre_H.json absent : geler d'abord (--figer), committer, publier"
  st=$(PY -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["statut"])' "$REG")
  [ "$st" = "FIGÉ" ] || fin 3 "registre $st (pas FIGÉ)"
  vopt=()
fi
PY "$GELER" --verifier --registre "$REG" --seance "$S" "${vopt[@]}" | sed 's/^/   /' || fin 3 "registre non vérifié (écarts ci-dessus)"
cp "$REG" "$S/registre_H.json"

commit=$(git -C "$DEPOT" rev-parse --short HEAD)
[ "$(etat_arbre)" -gt 0 ] && commit="$commit-modifie"
GEL=$S/gel-$commit
if [ ! -d "$GEL" ]; then
  mkdir -p "$GEL.partiel/lab" "$GEL.partiel/tools"
  cp -r "$DEPOT/lab/tools" "$GEL.partiel/lab/tools"
  cp -r "$DEPOT/lab/campaigns" "$GEL.partiel/lab/campaigns"
  cp "$DEPOT/tools/mc_rx_phone.sh" "$DEPOT/tools/env.sh" "$GEL.partiel/tools/"
  cp -r "$DEPOT/docs/reports/data/h_seance" "$GEL.partiel/h_seance"
  find "$GEL.partiel" -name __pycache__ -type d -prune -exec rm -rf {} +
  mv "$GEL.partiel" "$GEL"
fi
echo "   outils figés : $GEL"
cp "$GEL/h_seance/plan_H_lab.tsv" "$S/plan_H_lab.tsv"

ENVF=$S/session.env
if [ ! -f "$ENVF" ]; then
  [ -z "$REGLAGES" ] || [ -f "$REGLAGES" ] || fin 2 "--reglages-de : $REGLAGES introuvable"
  {
    if [ -n "$REGLAGES" ]; then { grep -E '^(SERIAL|OFFLOAD_[A-Z_]+)=' "$REGLAGES" || true; } | tr -d '\r'
    elif [ -n "$SERIE" ]; then echo "SERIAL=$SERIE"; fi
    echo "EXPOSURE_US=8000"; echo "ISO=110"; echo "DISPLAY_A=$ECRAN"
  } > "$ENVF"
  echo "   session.env écrit ($(grep -q '^SERIAL=' "$ENVF" && echo 'série reprise, non affichée' || echo 'SANS série')) : pose 8 ms, ISO 110, écran $ECRAN"
else
  echo "   session.env présent : gardé tel quel"
fi
shaof() { awk -v n="$1" '$2 == n { print $1 }' "$S/fichiers_sha256.txt"; }
# Émetteur selon la décision « binaires » (choix, sinon plan_suppose) : G_emetteur : vorqalux-tx figé de G.
choix_bin=$(PY -c 'import json,sys; d=[x for x in json.load(open(sys.argv[1], encoding="utf-8"))["decisions_avant_gel"] if x["cle"]=="binaires"][0]; print(d.get("choix") or d["plan_suppose"])' "$REG")
if [ "$choix_bin" = G_emetteur ]; then
  TX=$S/bin/G/vorqalux-tx.exe
  if [ ! -f "$TX" ]; then
    [ "$SIMU" = 1 ] || fin 3 "décision binaires = G_emetteur : $TX absent (construire --binaires-G)"
    TX=$S/bin/vorqalux-tx.exe
    echo "   SIMULATION : émetteur de G absent (construire sans --binaires-G) : émetteur de H employé à sa place"
  fi
else
  TX=$S/bin/vorqalux-tx.exe
fi
echo "   émetteur : $TX (décision binaires = $choix_bin)"
{
  echo "# Environnement de la séance H (preparer_seance_H.sh finaliser, $(date +%Y-%m-%d\ %H:%M), commit $commit) : à sourcer."
  printf 'export VQLAB_SESSION=%q\n' "$S"
  printf 'export VQ_PLAN=%q\n' "$S/plan_H_lab.tsv"
  printf 'export DIST_PRES_CM=%q\n' "$DIST"
  echo "export VQ_G_VOIX=\${VQ_G_VOIX:-1}"
  printf 'export VQ_TX=%q VQ_RX=%q VQ_LABREPLAY=%q VQ_APK=%q\n' "$TX" "$S/bin/vorqalux.exe" "$S/bin/ff1-labreplay.exe" "$S/bin/app-debug.apk"
  printf 'export VQ_REGISTRE=%q\n' "$S/registre_H.json"
  printf 'export F_GA=%q SHA_GA=%q F_GC=%q SHA_GC=%q\n' "$S/gA_12m.bin" "$(shaof gA_12m.bin)" "$S/gC_512k.bin" "$(shaof gC_512k.bin)"
  printf 'export H_GEL=%q MC=%q\n' "$GEL" "$GEL/tools/mc_rx_phone.sh"
  [ "$SIMU" = 1 ] && echo "export VQ_H_SIMULATION=1"
  echo "export VQ_H_PHASE=$([ "$MER" = 1 ] && echo mise_en_route || echo comptee)"
  printf 'S=%q\n' "$S"
  printf '. %q\n' "$GEL/lab/tools/seanceH/conduite_H.sh"
} > "$S/env_H.sh"
( unset VQLAB_SESSION; . "$S/env_H.sh" > /dev/null 2>&1 && [ "$VQLAB_SESSION" = "$S" ] && [ -f "$VQ_PLAN" ] && [ -f "$MC" ] \
  && declare -F comparaison_A cap_H emission_H decoder_B > /dev/null ) || fin 1 "$S/env_H.sh illisible une fois sourcé"
echo "   env_H.sh écrit et relu (fonctions emission_H, comparaison_A, cadrer_H, cap_H, decoder_B)"

if [ "$SIMU" = 1 ]; then
  echo "   écrans : NOT RUN (simulation ; aucune fenêtre, aucun binaire lancé)"
else
  dj=$("$TX" displays --json 2> /dev/null || true)
  printf '%s' "$dj" | PY -c '
import json, sys
try:
    ds = json.load(sys.stdin)
except ValueError:
    print("   écrans : liste illisible"); sys.exit(3)
e = [d for d in ds if str(d.get("index")) == sys.argv[1]]
if not e:
    print(f"   écran {sys.argv[1]} ABSENT : corriger DISPLAY_A dans session.env"); sys.exit(3)
w, h = e[0].get("width"), e[0].get("height")
t = f"{w}x{h}"
print(f"   écran A (index {sys.argv[1]}) : {t}" + ("" if t == "3200x2000" else " ≠ 3200x2000 du registre") + " ; HDR "
      + {True: "ACTIF : Win + Alt + B avant la séance", False: "coupé"}.get(e[0].get("hdr_enabled"), "inconnu"))
sys.exit(0 if t == "3200x2000" and e[0].get("hdr_enabled") is False else 3)
' "$ECRAN" || fin 3 "écran A absent, différent de 3200 × 2000 ou HDR actif (relecture M9) : corriger (--ecran, Win + Alt + B), relancer"
fi
libre=${VQ_H_LIBRE_GIO:-$(df -Pk "$S" | awk 'NR == 2 { printf "%.2f", $4 / 2^20 }')}
read -r pc pk < <(PY - "$GEL/lab/tools/seanceH/plan_h.py" <<'EOF'
import importlib.util, sys
s = importlib.util.spec_from_file_location("p", sys.argv[1]); m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
print(*(f"{sum(g for _, g in m.volumes(v)) + 2:.2f}" for v in ("courte", "complete")))
EOF
)
echo "   place libre : $libre Gio ; exigée : courte $pc Gio, complète $pk Gio (bruts du volet B + 2 Gio de réserve)"
awk -v a="$libre" -v b="$pc" 'BEGIN { exit !(a + 0 >= b + 0) }' || fin 4 "place insuffisante même pour la variante courte"
awk -v a="$libre" -v b="$pk" 'BEGIN { exit !(a + 0 >= b + 0) }' || echo "   ATTENTION : place insuffisante pour la variante complète : variante courte au plus (règle de place)"
fin 0 "$S prêt$([ "$SIMU" = 1 ] && echo ' (SIMULATION : ne sert jamais à filmer)')$([ "$MER" = 1 ] && echo ' pour la MISE EN ROUTE seulement (registre provisoire) : geler puis refaire finaliser avant tout essai compté') ; à sourcer : . $S/env_H.sh"
