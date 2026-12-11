#!/usr/bin/env bash
# Préparation de la SÉANCE I, sans le propriétaire ni le téléphone (aucun adb, aucune fenêtre).
# Mode d'emploi : docs/reports/I_seance_mode_emploi.md ; registre : docs/reports/data/i_seance/.
#
#   bash lab/tools/seanceI/preparer_seance_I.sh binaires --seance DOSSIER [--compiler] [--simulation]
#     --compiler : construit d'abord, UNE commande lourde à la fois, -j 4, hors ligne, depuis ce commit :
#       tools/build-android-libs.sh (libvq_ffi.so, ABI 2.3), gradlew --offline assembleDebug (APK),
#       cargo build --release --locked --offline -p vorqalux -p vorqalux-desktop, puis le test de l'hôte
#       « ruler_purity » de vorqalux-rx ; cibles dans CARGO_TARGET_DIR (défaut C:/vorqalux_tmp/msnatif/target) ;
#     sans --compiler : prend les produits de la dernière construction (mêmes chemins) ;
#     puis copie vorqalux-tx.exe, vorqalux.exe et app-debug.apk dans DOSSIER/bin, SHA256SUMS.txt,
#     revision.json (commit, arbre, SHA-256, libvq_ffi.so de l'APK = celle de crates/ffi/jniLibs, chaîne
#     ruler_purity présente, permissions de l'APK sans INTERNET) ; engendre gC_512k.bin et gA_12m.bin
#     (geler_registre_H.py --engendrer) et fichiers_sha256.txt. Code 3 si un contrôle échoue.
#
#   bash lab/tools/seanceI/preparer_seance_I.sh finaliser --seance DOSSIER [--provisoire] [--simulation]
#     registre docs/reports/data/i_seance/registre_I.json FIGÉ et vérifié ; --provisoire (avant le gel) ou
#     --simulation : registre PROVISOIRE écrit dans DOSSIER, aucun bloc compté (bloc_I : code 32), mise en
#     route permise ; relancer finaliser SANS option après le gel ; copie figée des outils dans DOSSIER/gel-<commit>/ ;
#     env_I.sh (relu) ; écran 3200 × 2000 cherché dans la liste entière (hors simulation, sans fenêtre).
#
# --simulation (essai à blanc) : rien n'est construit ni lancé ; doublures texte si un binaire manque ;
# un dossier de simulation ne sert jamais à filmer. Codes : 0 prêt ; 2 usage ; 3 contrôle refusé ; 1 autre.
set -euo pipefail
export MSYS_NO_PATHCONV=1
ICI=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
DEPOT=$(cd "$ICI/../../.." && pwd)
ICI=$(cygpath -m "$ICI" 2> /dev/null || echo "$ICI")
DEPOT=$(cygpath -m "$DEPOT" 2> /dev/null || echo "$DEPOT")
CIBLE=${CARGO_TARGET_DIR_SEANCE:-C:/vorqalux_tmp/msnatif/target}
PY() { python -I -B -X utf8 "$@" | tr -d '\r'; }
fin() { echo "preparer_seance_I $PHASE : $2 ; code $1"; exit "$1"; }

PHASE=${1:-}
[ $# -gt 0 ] && shift
S="" SIMU=0 COMP=0 PROV=0
while [ $# -gt 0 ]; do
  case "$1" in
    --seance) S=$2; shift 2 ;;
    --simulation) SIMU=1; shift ;;
    --compiler) COMP=1; shift ;;
    --provisoire) PROV=1; shift ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2 ;;
    *) fin 2 "option inconnue $1" ;;
  esac
done
case "$PHASE" in binaires|finaliser) ;; *) PHASE=?; fin 2 "phase « binaires » ou « finaliser » attendue" ;; esac
[ -n "$S" ] || fin 2 "--seance DOSSIER exigé"
case "$S" in *" "*) fin 2 "--seance : chemin SANS espace exigé" ;; esac
mkdir -p "$S/bin" || fin 1 "$S non créé"
S=$(cd "$S" && pwd); S=$(cygpath -m "$S" 2> /dev/null || echo "$S")
[ "$SIMU" = 1 ] && echo "== SIMULATION : rien n'est construit ni lancé ; ce dossier ne sert jamais à filmer"
commit=$(git -C "$DEPOT" rev-parse HEAD)
sale=$(git -C "$DEPOT" status --porcelain --untracked-files=no | wc -l)

# ======================================================================== binaires
if [ "$PHASE" = binaires ]; then
  APK_SRC=$DEPOT/apps/android/app/build/outputs/apk/debug/app-debug.apk
  if [ "$COMP" = 1 ] && [ "$SIMU" = 0 ]; then
    [ "$sale" = 0 ] || fin 3 "arbre modifié ($sale fichier(s) suivi(s)) : committer d'abord"
    E="cd $DEPOT && source tools/env.sh && export CARGO_TARGET_DIR=$CIBLE VQ_ANDROID_TARGET_DIR=$CIBLE CARGO_BUILD_JOBS=4 CARGO_NET_OFFLINE=true"
    bash -c "$E && bash tools/build-android-libs.sh" > "$S/bin/construction_libs.log" 2>&1 || fin 3 "build-android-libs.sh en échec ($S/bin/construction_libs.log)"
    bash -c "$E && cd apps/android && ./gradlew --offline assembleDebug" > "$S/bin/construction_apk.log" 2>&1 || fin 3 "gradle en échec ($S/bin/construction_apk.log)"
    bash -c "$E && cargo build --release --locked --offline -j 4 -p vorqalux -p vorqalux-desktop" > "$S/bin/construction_exe.log" 2>&1 || fin 3 "cargo en échec"
    bash -c "$E && cargo test --locked --offline -j 4 -p vorqalux-rx --lib ruler_purity" > "$S/bin/test_hote.log" 2>&1 || fin 3 "test de l'hôte ruler_purity en échec"
    echo "   construit ; démon gradle laissé en marche : l'arrêter si la mémoire manque (le sien seulement)"
  fi
  [ "$(git -C "$DEPOT" status --porcelain --untracked-files=no | wc -l)" = "$sale" ] || fin 3 "la construction a modifié des fichiers suivis"
  : > "$S/bin/SHA256SUMS.txt"
  for n in vorqalux-tx.exe vorqalux.exe app-debug.apk; do
    case "$n" in app-debug.apk) src=$APK_SRC ;; *) src=$CIBLE/release/$n ;; esac
    if [ -f "$src" ]; then cp "$src" "$S/bin/$n"
    else
      [ "$SIMU" = 1 ] || fin 3 "$n introuvable : $src"
      printf 'DOUBLURE DE SIMULATION (%s absent)\n' "$n" > "$S/bin/$n"
    fi
    echo "$(sha256sum "$S/bin/$n" | cut -d' ' -f1)  $n" >> "$S/bin/SHA256SUMS.txt"
  done
  aapt=""
  [ "$SIMU" = 1 ] || aapt=$(bash -c "source '$DEPOT/tools/env.sh' > /dev/null 2>&1; ls -d \"\$(cygpath -u \"\$ANDROID_HOME\")\"/build-tools/*/aapt2.exe 2> /dev/null | tail -1")
  perms=$([ -n "$aapt" ] && "$aapt" dump permissions "$S/bin/app-debug.apk" 2> /dev/null | tr -d '\r' | tr '\n' ' ' || echo "non lu")
  PY - "$S/bin" "$commit" "$sale" "$SIMU" "$DEPOT" "$perms" <<'EOF' || fin 3 "contrôle des binaires refusé (ci-dessus)"
import hashlib, json, os, sys, time, zipfile
b, commit, sale, simu, depot, perms = sys.argv[1:7]
sha = lambda d: hashlib.sha256(d).hexdigest()
r = {"commit": commit, "arbre_propre": sale == "0", "simulation": simu == "1", "date": time.strftime("%Y-%m-%dT%H:%M:%S"),
     "sha256": {}, "controles": {}}
for n in ("vorqalux-tx.exe", "vorqalux.exe", "app-debug.apk"):
    r["sha256"][n] = sha(open(os.path.join(b, n), "rb").read())
ok = True
try:
    z = zipfile.ZipFile(os.path.join(b, "app-debug.apk"))
    for abi in ("arm64-v8a", "x86_64"):
        so = z.read(f"lib/{abi}/libvq_ffi.so")
        ref = os.path.join(depot, "crates", "ffi", "jniLibs", abi, "libvq_ffi.so")
        same = os.path.isfile(ref) and sha(open(ref, "rb").read()) == sha(so)
        r["controles"][f"libvq_ffi_{abi}"] = {"sha256_apk": sha(so), "egale_jniLibs": same, "ruler_purity_present": b"ruler_purity" in so,
                                             "date_jniLibs": time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(os.path.getmtime(ref))) if os.path.isfile(ref) else None}
        ok &= same and b"ruler_purity" in so
except (zipfile.BadZipFile, KeyError, OSError) as e:
    r["controles"]["apk"] = f"illisible : {e}"
    ok = False
r["controles"]["permissions_apk"] = perms.strip()
r["controles"]["sans_INTERNET"] = "android.permission.INTERNET" not in perms and perms.strip() not in ("", "non lu")
ok &= r["controles"]["sans_INTERNET"]
json.dump(r, open(os.path.join(b, "revision.json"), "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=1)
for k, v in r["controles"].items():
    print(f"   {k} : {v}")
sys.exit(0 if ok or simu == "1" else 1)
EOF
  PY "$ICI/../seanceH/geler_registre_H.py" --engendrer "$S" | sed 's/^/   /'
  PY "$ICI/../seanceH/geler_registre_H.py" --sha256-fichiers > "$S/fichiers_sha256.txt"
  fin 0 "$S/bin prêt (commit ${commit:0:12}, arbre $([ "$sale" = 0 ] && echo propre || echo "MODIFIÉ"))$([ "$SIMU" = 1 ] && echo ', SIMULATION') ; ensuite : seance_I.py --figer --seance $S"
fi

# ======================================================================== finaliser
[ -f "$S/bin/revision.json" ] || fin 3 "$S/bin/revision.json absent : phase « binaires » d'abord"
if [ "$SIMU" = 1 ] || [ "$PROV" = 1 ]; then
  REG=$S/registre_I_provisoire.json
  rm -f "$REG"
  PY "$ICI/seance_I.py" --provisoire --seance "$S" --sortie "$REG" | sed 's/^/   /' || fin 3 "registre provisoire refusé"
else
  REG=$DEPOT/docs/reports/data/i_seance/registre_I.json
  [ -f "$REG" ] || fin 3 "registre_I.json absent : seance_I.py --figer, commit du registre SEUL, puis finaliser"
  PY "$ICI/seance_I.py" --verifier --registre "$REG" --seance "$S" | sed 's/^/   /' || fin 3 "registre non vérifié"
fi
st=$(PY -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["statut"])' "$REG")
cp "$REG" "$S/registre_I.json"
GEL=$S/gel-${commit:0:7}$([ "$sale" = 0 ] || echo -modifie)
if [ ! -d "$GEL" ]; then
  mkdir -p "$GEL.partiel/lab/tools" "$GEL.partiel/tools"
  cp -r "$DEPOT/lab/tools/seanceI" "$DEPOT/lab/tools/seanceH" "$DEPOT/lab/tools/seanceG" "$DEPOT/lab/tools/seance1" "$GEL.partiel/lab/tools/"
  cp "$DEPOT/lab/tools/lab-run.sh" "$GEL.partiel/lab/tools/" 2> /dev/null || true
  cp "$DEPOT/tools/mc_rx_phone.sh" "$DEPOT/tools/env.sh" "$GEL.partiel/tools/"
  find "$GEL.partiel" -name __pycache__ -type d -prune -exec rm -rf {} +
  mv "$GEL.partiel" "$GEL"
else
  # Copie figée déjà là (même commit) : elle doit être identique aux outils de l'arbre (sinon : périmée).
  for o in seanceI seanceH seanceG; do
    diff -rq -x __pycache__ "$DEPOT/lab/tools/$o" "$GEL/lab/tools/$o" > /dev/null \
      || fin 3 "$GEL : copie figée ≠ lab/tools/$o de l'arbre (outils modifiés depuis) : committer, ou retirer $GEL et relancer"
  done
  cmp -s "$DEPOT/tools/mc_rx_phone.sh" "$GEL/tools/mc_rx_phone.sh" || fin 3 "$GEL : mc_rx_phone.sh figé ≠ arbre"
fi
echo "   outils figés : $GEL"
printf 'step\tdescription\n# Séance I : aucune prise par lab-run.sh (essais en temps réel par mc_rx_phone.sh)\n' > "$S/plan_I.tsv"
[ -f "$S/session.env" ] || printf '# Séance I : aucun numéro de série écrit ici (mc_rx_phone.sh le masque lui-même)\n' > "$S/session.env"
shaof() { awk -v n="$1" '$2 == n { print $1 }' "$S/fichiers_sha256.txt"; }
{
  echo "# Environnement de la séance I (preparer_seance_I.sh finaliser, $(date +%Y-%m-%d\ %H:%M), commit ${commit:0:7}, registre $st) : à sourcer."
  printf 'export VQLAB_SESSION=%q\n' "$S"
  printf 'export VQ_PLAN=%q\n' "$S/plan_I.tsv"
  echo "export VQ_G_VOIX=\${VQ_G_VOIX:-1}"
  printf 'export VQ_TX=%q VQ_RX=%q VQ_APK=%q\n' "$S/bin/vorqalux-tx.exe" "$S/bin/vorqalux.exe" "$S/bin/app-debug.apk"
  printf 'export VQ_REGISTRE=%q\n' "$S/registre_I.json"
  printf 'export F_GC=%q SHA_GC=%q\n' "$S/gC_512k.bin" "$(shaof gC_512k.bin)"
  printf 'export H_GEL=%q MC=%q\n' "$GEL" "$GEL/tools/mc_rx_phone.sh"
  [ "$SIMU" = 1 ] && echo "export VQ_I_SIMULATION=1"
  printf 'S=%q\n' "$S"
  printf '. %q\n' "$GEL/lab/tools/seanceI/conduite_I.sh"
} > "$S/env_I.sh"
( unset VQLAB_SESSION; . "$S/env_I.sh" > /dev/null 2>&1 && [ "$VQLAB_SESSION" = "$S" ] && [ -f "$MC" ] \
  && declare -F bloc_I mise_en_route_I emission_I ecran_I depouiller_I > /dev/null ) || fin 1 "$S/env_I.sh illisible une fois sourcé"
echo "   env_I.sh écrit et relu (fonctions ecran_I, emission_I, installer_I, mise_en_route_I, bloc_I, depouiller_I)"
if [ "$SIMU" = 1 ]; then
  echo "   écran : NOT RUN (simulation)"
else
  ( . "$S/env_I.sh" > /dev/null 2>&1 && ecran_I ) | sed 's/^/   /'
  [ "${PIPESTATUS[0]}" = 0 ] || fin 3 "dalle 3200 × 2000 introuvable ou ambiguë dans vorqalux-tx displays"
fi
fin 0 "$S prêt (registre $st)$([ "$SIMU" = 1 ] && echo ', SIMULATION : ne sert jamais à filmer') ; à sourcer : . $S/env_I.sh"
