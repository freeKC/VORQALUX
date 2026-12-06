#!/usr/bin/env bash
# Préparation du dossier de la SÉANCE G, sans l'utilisateur (ARCHITECTURES_plan.md, révision après C0,
# R-1.3 à R-1.5 ; mode d'emploi : docs/reports/G_seance_mode_emploi.md). Modèle : dossier de la séance
# C0 (copie figée des outils du labo, binaires, plan, fichiers à émettre, env à sourcer, session.env).
# Ne lance RIEN sur le téléphone, n'ouvre AUCUNE fenêtre (la liste des écrans est lue sans fenêtre).
#
# Usage (Git Bash, depuis n'importe où) :
#   bash docs/reports/data/g_seance/preparer_seance_G.sh --seance DOSSIER [--distance-cm 32]
#        [--reglages-de <session.env d'une séance précédente> | --serie <série adb>] [--ecran 0]
#        [--registre registre_G.json] [--essai [--plan plan.tsv]]
#
#   1. registre : statut FIGÉ exigé (sauf --essai) et `geler_registre_G.py --verifier` (code 0 exigé) ;
#   2. arbre : lab/tools, lab/campaigns, docs/reports/data/g_seance, tools/ff1h_croise_bilan.py et
#      docs/reports/data/c0_calage/geometrie sans modification non committée (sauf --essai) ; copie figée
#      dans DOSSIER/gel-<commit>/ (tools, campaigns, g_seance, bilan, geometrie : la chaîne d'analyse
#      d'APRÈS la séance est figée avec le reste, relecture du lot G0) ;
#   3. binaires : vorqalux-tx.exe, vorqalux.exe, ff1-labreplay.exe copiés dans DOSSIER/bin, SHA-256
#      comparés au registre (bin/SHA256SUMS.txt) ; --essai : doublures de VQ_TX, VQ_RX (non comparées) ;
#   4. fichiers gA_12m.bin et gC_512k.bin engendrés dans DOSSIER, comparés au registre,
#      fichiers_sha256.txt ; copie du registre ;
#   5. session.env (écrit s'il n'existe pas) : SERIAL et OFFLOAD_* repris de --reglages-de (jamais
#      affichés), ou --serie ; EXPOSURE_US=8000, ISO=110 (pose de C0) ; DISPLAY_A=--ecran (0) ;
#   6. preparer_seance (seanceG/conduite_G.sh de la copie figée) : env_G.sh et plan_G.tsv, puis ajout
#      à env_G.sh des binaires figés, du registre, des SHA-256 et des chemins des fichiers ;
#   7. écrans (`vorqalux-tx displays --json`, sans fenêtre) : taille et HDR de l'écran A, information ;
#   8. place libre sur le disque de DOSSIER contre la place exigée du registre (R-1.4 révisé par R-9,
#      décision D4 du 2026-12-06 : priorité 1 17,44 Gio ; ≤ 2 21,37 Gio ; tout 41,65 Gio) et ce qu'il
#      reste à libérer pour chaque niveau.
#
# --essai : séance FACTICE contre les doublures du dépôt (lab/tools/fakephone) : registre provisoire
# admis, arbre modifié admis, binaires pris dans VQ_TX / VQ_RX / VQ_LABREPLAY sans comparaison,
# vérification du registre sans binaires ni sources, --plan (plan réduit des tests) admis.
# VQ_G_LIBRE_GIO (tests seulement) : remplace la place libre lue par df.
# Codes : 0 prêt (priorité 1 au moins tient sur le disque) ; 2 usage ; 3 registre ou arbre refusé ;
# 4 place insuffisante pour la priorité 1 (dossier prêt quand même) ; 1 autre échec.
set -euo pipefail
export MSYS_NO_PATHCONV=1

ICI=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
DEPOT=$(cd "$ICI/../../../.." && pwd)
ICI=$(cygpath -m "$ICI" 2> /dev/null || echo "$ICI")
DEPOT=$(cygpath -m "$DEPOT" 2> /dev/null || echo "$DEPOT")
GELER=$ICI/geler_registre_G.py
PY() { python -I -B -X utf8 "$@" | tr -d '\r'; }
fin() { echo "preparer_seance_G : $2 ; code $1"; exit "$1"; }

S="" DIST=32 REGLAGES="" SERIE="" ECRAN=0 REG=$ICI/registre_G.json ESSAI=0 PLAN=""
while [ $# -gt 0 ]; do
  case "$1" in
    --seance) S=$2; shift 2 ;;
    --distance-cm) DIST=$2; shift 2 ;;
    --reglages-de) REGLAGES=$2; shift 2 ;;
    --serie) SERIE=$2; shift 2 ;;
    --ecran) ECRAN=$2; shift 2 ;;
    --registre) REG=$2; shift 2 ;;
    --essai) ESSAI=1; shift ;;
    --plan) PLAN=$2; shift 2 ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2 ;;
    *) fin 2 "option inconnue $1" ;;
  esac
done
[ -n "$S" ] || fin 2 "--seance DOSSIER exigé"
[[ "$DIST" =~ ^[0-9]+([.][0-9]+)?$ ]] || fin 2 "--distance-cm : nombre attendu"
[[ "$ECRAN" =~ ^[0-9]+$ ]] || fin 2 "--ecran : index attendu"
[ -z "$SERIE" ] || [[ "$SERIE" =~ ^[A-Za-z0-9._:-]+$ ]] || fin 2 "--serie : valeur invalide"
[ -n "$PLAN" ] && [ "$ESSAI" = 0 ] && fin 2 "--plan n'est admis qu'avec --essai (séance réelle : plan figé du dépôt)"
[ -f "$REG" ] || fin 3 "registre introuvable : $REG"
echo "== séance G : $S"
# 1. Registre.
statut=$(PY -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["statut"])' "$REG")
if [ "$statut" != "FIGÉ" ]; then
  [ "$ESSAI" = 1 ] || fin 3 "registre $statut (pas FIGÉ) : le geler d'abord (geler_registre_G.py --figer, puis commit) ; aucune capture de FF1-H avant le gel (D-k3)"
  echo "   registre $statut : admis pour une séance FACTICE (--essai) seulement"
fi
vopts=(--verifier --registre "$REG")
[ "$ESSAI" = 1 ] && vopts+=(--sans-binaires --sans-sources)
if ! PY "$GELER" "${vopts[@]}" | sed 's/^/   /'; then fin 3 "registre non vérifié (écarts ci-dessus)"; fi

# 2. Arbre et copie figée des outils.
commit=$(git -C "$DEPOT" rev-parse --short HEAD)
SUIVIS_GEL=(lab/tools lab/campaigns docs/reports/data/g_seance tools/ff1h_croise_bilan.py docs/reports/data/c0_calage/geometrie)
sale=$(git -C "$DEPOT" status --porcelain --untracked-files=all -- "${SUIVIS_GEL[@]}" | wc -l)
if [ "$sale" -gt 0 ]; then
  [ "$ESSAI" = 1 ] || fin 3 "$sale fichier(s) non committé(s) sous ${SUIVIS_GEL[*]} : committer d'abord"
  commit="$commit-modifie"
fi

mkdir -p "$S" || fin 1 "$S non créé"
S=$(cd "$S" && pwd); S=$(cygpath -m "$S" 2> /dev/null || echo "$S")
for d in "$S"/*/; do
  [ -f "${d}run.json" ] && fin 1 "$S contient déjà des prises ($(basename "$d")) : dossier de séance neuf exigé"
done
# 2 bis. Copie figée des outils.
GEL=$S/gel-$commit
if [ -d "$GEL" ]; then
  echo "   copie figée déjà présente : $GEL"
else
  mkdir -p "$GEL.partiel/g_seance"
  cp -r "$DEPOT/lab/tools" "$GEL.partiel/tools"
  cp -r "$DEPOT/lab/campaigns" "$GEL.partiel/campaigns"
  cp "$ICI"/*.py "$ICI"/*.sh "$GEL.partiel/g_seance/"
  mkdir -p "$GEL.partiel/bilan"
  cp "$DEPOT/tools/ff1h_croise_bilan.py" "$GEL.partiel/bilan/"
  cp -r "$DEPOT/docs/reports/data/c0_calage/geometrie" "$GEL.partiel/geometrie"
  find "$GEL.partiel" -name __pycache__ -type d -prune -exec rm -rf {} +
  mv "$GEL.partiel" "$GEL"
  echo "   outils du labo figés au commit $commit : $GEL"
fi

# 3. Binaires figés.
mkdir -p "$S/bin"
declare -A SRC=()
if [ "$ESSAI" = 1 ]; then
  SRC[vorqalux-tx.exe]=${VQ_TX:-D:/dev/VORQALUX/.target/main/release/vorqalux-tx.exe}
  SRC[vorqalux.exe]=${VQ_RX:-D:/dev/VORQALUX/.target/main/release/vorqalux.exe}
  SRC[ff1-labreplay.exe]=${VQ_LABREPLAY:-D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe}
else
  for n in vorqalux-tx.exe vorqalux.exe ff1-labreplay.exe; do
    SRC[$n]=$(PY -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["binaires"][sys.argv[2]]["chemin_gel"])' "$REG" "$n")
  done
fi
declare -A DST=()
: > "$S/bin/SHA256SUMS.txt"
for n in vorqalux-tx.exe vorqalux.exe ff1-labreplay.exe; do
  src=${SRC[$n]}
  if [ ! -f "$src" ]; then
    [ "$ESSAI" = 1 ] && [ "$n" = ff1-labreplay.exe ] && { echo "   $n absent ($src) : séance factice, ignoré"; continue; }
    fin 1 "binaire introuvable : $src"
  fi
  dst=$S/bin/$(basename "$src")
  cp "$src" "$dst"
  DST[$n]=$dst
  sha=$(sha256sum "$dst" | cut -d' ' -f1)
  echo "$sha  $(basename "$dst")" >> "$S/bin/SHA256SUMS.txt"
  if [ "$ESSAI" = 0 ]; then
    attendu=$(PY -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["binaires"][sys.argv[2]]["sha256"])' "$REG" "$n")
    [ "$sha" = "$attendu" ] || fin 3 "$n copié : SHA-256 $sha ≠ registre $attendu (binaire reconstruit après le gel ?)"
    echo "   $n : SHA-256 = registre"
  else
    echo "   $n : doublure $(basename "$src") (séance factice, non comparée au registre)"
  fi
done

# 4. Fichiers à émettre et registre.
PY "$GELER" --engendrer "$S" --registre "$REG" | sed 's/^/   /' || fin 3 "fichiers à émettre non conformes au registre"
PY "$GELER" --sha256-fichiers --registre "$REG" > "$S/fichiers_sha256.txt"
cp "$REG" "$S/registre_G.json"

# 5. session.env (jamais affiché : il porte le numéro de série).
ENVF=$S/session.env
if [ -f "$ENVF" ]; then
  echo "   session.env présent : gardé tel quel (DISPLAY_A=$(sed -n 's/^DISPLAY_A=\([0-9]*\)\r\{0,1\}$/\1/p' "$ENVF" | tail -1))"
else
  [ -z "$REGLAGES" ] || [ -f "$REGLAGES" ] || fin 2 "--reglages-de : $REGLAGES introuvable"
  {
    if [ -n "$REGLAGES" ]; then
      { grep -E '^(SERIAL|OFFLOAD_[A-Z_]+)=' "$REGLAGES" || true; } | tr -d '\r'
    elif [ -n "$SERIE" ]; then
      echo "SERIAL=$SERIE"
    fi
    echo "EXPOSURE_US=8000"
    echo "ISO=110"
    echo "DISPLAY_A=$ECRAN"
  } > "$ENVF"
  grep -q '^SERIAL=' "$ENVF" && s_ok="série reprise (non affichée)" || s_ok="SANS série (lab-run.sh prendra son défaut : --serie ou --reglages-de conseillé)"
  echo "   session.env écrit : $s_ok, EXPOSURE_US=8000, ISO=110, DISPLAY_A=$ECRAN$(grep -q '^OFFLOAD_SSH=' "$ENVF" && echo ', réglages de déchargement repris')"
fi

# 6. env_G.sh par la conduite FIGÉE, puis binaires, registre et fichiers.
[ -n "$PLAN" ] || PLAN=$GEL/campaigns/seanceG/plan_G.tsv
out=$(VQ_PLAN=$PLAN bash -c '. "$1/tools/seanceG/conduite_G.sh" && preparer_seance "$2" "$3"' bash "$GEL" "$S" "$DIST" 2>&1) \
  || { printf '%s\n' "$out" | sed 's/^/   /'; fin 1 "preparer_seance (conduite figée) en échec"; }
printf '%s\n' "$out" | sed 's/^/   /'
shaof() { PY -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["fichiers"][sys.argv[2]]["sha256"])' "$REG" "$1"; }
# Valeurs entre guillemets (printf %q : un chemin à espace cassait env_G.sh, relecture du lot G0), puis
# env_G.sh relu dans un sous-shell.
{
  echo "# Ajouté par preparer_seance_G.sh ($(date +%Y-%m-%d\ %H:%M), commit $commit) : binaires FIGÉS, registre, fichiers."
  printf 'export VQ_TX=%q\n' "${DST[vorqalux-tx.exe]}"
  printf 'export VQ_RX=%q\n' "${DST[vorqalux.exe]}"
  [ -n "${DST[ff1-labreplay.exe]:-}" ] && printf 'export VQ_LABREPLAY=%q\n' "${DST[ff1-labreplay.exe]}"
  printf 'export VQ_REGISTRE=%q\n' "$S/registre_G.json"
  printf 'export F_GA=%q SHA_GA=%q\n' "$S/gA_12m.bin" "$(shaof gA_12m.bin)"
  printf 'export F_GC=%q SHA_GC=%q\n' "$S/gC_512k.bin" "$(shaof gC_512k.bin)"
  printf 'export G_GEL=%q\n' "$GEL"
  printf 'S=%q\n' "$S"
} >> "$S/env_G.sh"
( unset VQLAB_SESSION; . "$S/env_G.sh" > /dev/null 2>&1 && [ "$VQLAB_SESSION" = "$S" ] && [ -f "$VQ_TX" ] && [ "$S" = "$VQLAB_SESSION" ] ) \
  || fin 1 "$S/env_G.sh illisible une fois sourcé (chemin ?)"
echo "   env_G.sh : binaires figés (bin/), registre, F_GA, F_GC, SHA_GA, SHA_GC, G_GEL (copie figée) ajoutés ; relu"

# 7. Écrans (lecture seule, sans fenêtre).
tx=${DST[vorqalux-tx.exe]}
case "$tx" in *.exe) dj=$("$tx" displays --json 2> /dev/null || true) ;; *) dj=$(bash "$tx" displays --json 2> /dev/null || true) ;; esac
printf '%s' "$dj" | PY -c '
import json, sys
try:
    ds = json.load(sys.stdin)
except ValueError:
    print("   écrans : liste illisible (vorqalux-tx displays) : contrôle refait par emission_demarrer"); sys.exit(0)
e = [d for d in ds if str(d.get("index")) == sys.argv[1]]
if not e:
    print(f"   écran {sys.argv[1]} ABSENT de vorqalux-tx displays : corriger DISPLAY_A dans session.env"); sys.exit(0)
w, h, hdr = e[0].get("width"), e[0].get("height"), e[0].get("hdr_enabled")
taille = f"{w}x{h}"
etat = {True: "ACTIF : demander « Win + Alt + B » avant la séance", False: "coupé"}.get(hdr, "inconnu")
print(f"   écran A (index {sys.argv[1]}) : {taille}" + ("" if taille == "3200x2000" else " ≠ 3200x2000 DU REGISTRE")
      + " ; HDR " + etat)
' "$ECRAN"

# 8. Place libre (R-1.4).
libre=${VQ_G_LIBRE_GIO:-$(df -Pk "$S" | awk 'NR == 2 { printf "%.2f", $4 / 2^20 }')}
read -r p1 p2 pt < <(PY -c 'import json,sys; p=json.load(open(sys.argv[1], encoding="utf-8"))["place_exigee_gio"]; print(p["priorite_1"], p["priorite_le_2"], p["tout"])' "$REG")
ok() { awk -v a="$libre" -v b="$1" 'BEGIN { exit !(a + 0 >= b + 0) }'; }
plafond="aucune priorité"; rc=4
ok "$p1" && { plafond="priorité 1 seulement"; rc=0; }
ok "$p2" && plafond="priorités 1 et 2"
ok "$pt" && plafond="toutes les priorités"
echo "   place libre sur le disque de la séance : $libre Gio ; exigé (R-1.4 révisé, R-9) : priorité 1 $p1, ≤ 2 $p2, tout $pt Gio → $plafond"
manque() { awk -v a="$libre" -v b="$1" 'BEGIN { d = b - a; if (d > 0) printf "%.2f Gio", d; else printf "rien" }'; }
echo "   à libérer AVANT la séance (déplacement vérifié de bruts vers E:, accord écrit de l'utilisateur) : priorité 1 $(manque "$p1") ; ≤ 2 $(manque "$p2") ; tout $(manque "$pt")"
[ "$rc" = 0 ] || fin 4 "$S préparé, mais PLACE INSUFFISANTE pour la priorité 1 ($libre < $p1 Gio) : libérer de la place (accord de l'utilisateur pour E:)"
fin 0 "$S prêt ($( [ "$ESSAI" = 1 ] && echo 'séance FACTICE, ')place : $plafond) ; à sourcer : . \"$S/env_G.sh\""
