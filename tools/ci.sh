#!/usr/bin/env bash
# Contrôles d'intégration du dépôt, en une commande (étape MIG-6 du plan de migration,
# docs/product/SDK_ARCHITECTURE.md § 17). Aucun service d'intégration continue hébergé n'existe à ce
# jour : ce script est le contrôle à lancer avant tout commit de code, et celui qu'un service
# lancerait tel quel.
#
#   tools/ci.sh [--rapide | --wasm-seul] [-j N] [--sortie DOSSIER]
#
# Étapes, toutes hors ligne (--locked --offline ; --offline seul pour la démonstration) :
#   1. cargo fmt --all -- --check
#   2. cargo clippy --workspace --all-targets -- -D warnings
#   3. cargo test --workspace --no-fail-fast            (sauté avec --rapide)
#   3 bis. Profil universel candidat (ADR 0023), BLOQUANT : clippy puis essais de vq-ff1 avec la feature
#      universal-candidate, que rien d'autre n'active : les étapes 2 et 3 ne voient pas ce module. Les essais
#      sont nommés un à un : sans la feature, cargo refuse la commande au lieu de les sauter. Essais sautés
#      avec --rapide, clippy gardé.
#   4. python tools/check_deps.py                        (rapport complet, pour information)
#   5. python tools/check_deps.py --strict --regles DEP-1,DEP-2,DEP-3,DEP-4   BLOQUANT :
#      le graphe normal de vorqalux-tx ne contient aucune crate de réception (DEP-1), celui de
#      vorqalux-rx ni l'ordonnancement ni les runtimes d'émission (DEP-2), les couches 0 à 2
#      n'emploient ni fil, ni horloge, ni fichier, ni rayon hors de leurs features (DEP-3, depuis
#      MIG-9c), et les applications et les exemples des SDK ne dépendent que des façades (DEP-4,
#      bloquante depuis le 2026-12-16).
#   5 bis. python tools/check_sdk_docs.py --strict     BLOQUANT (depuis le 2026-12-16) : chaque
#      extrait de code de docs/sdk/ est identique à sa source (exemples exécutés à l'étape 3),
#      pages en/ et fr/ appariées, tableaux de statut issus de docs/sdk/status.json, cohérents
#      avec site/data/targets.json ; aucun extrait NOT RUN admis.
#   5 ter. python tools/test_controles_sdk.py          BLOQUANT : essais négatifs du contrôle de
#      la documentation et de DEP-4 (faux dépôt et copie des manifestes, dossiers temporaires).
#   5 quater. python tools/check_links.py             BLOQUANT : liens relatifs des .md (cible
#      suivie par git, ancre des .md à la manière de GitHub), liens GitHub vers main dans tous
#      les fichiers texte suivis, tables de chemins (repo_paths de site/data/site.json,
#      docs/sdk/paths.json, paths de site/data/targets.json), références du site au dépôt,
#      anciens chemins du rangement sous toutes leurs formes, sections figées par un registre
#      (SHA-256 recalculé) ; exemptions explicites et commentées dans le script, comptées au
#      bilan ; un contrôle à vide (aucun fichier, exemption ou section sans effet) échoue.
#   5 quinquies. python tools/test_check_links.py     BLOQUANT : essais négatifs du contrôle des
#      liens (lien, ancre, chemin GitHub, table de chemins cassés ; faux dépôt git temporaire).
#      De même : python tools/test_maven_central.py, essais du contrôle du lot Maven Central du SDK
#      Kotlin sur un faux lot (ni Gradle ni gpg exigés ; le vrai lot est contrôlé à sa fabrication).
#   5 sexies. python crates/rx/tests/contenu_livre/oracle.py --check   BLOQUANT (depuis le
#      2026-12-18) : oracle Python indépendant de la règle du contenu livré (ADR 0019), relu sur
#      les vecteurs écrits à la main et sur le corpus engendré ; sans python dans le PATH : NOT
#      RUN au bilan (les autres contrôles Python échouent alors de toute façon).
#      Même étape depuis le lot 1 de l'ADR 0022 : python crates/rx/tests/petits_contenus/oracle.py
#      --check   BLOQUANT : encodeur RaptorQ réécrit depuis le texte de la RFC 6330 ; symboles émis
#      et symbole auquel le récepteur doit finir un petit contenu (vecteurs relus par l'essai Rust
#      crates/rx/tests/petits_contenus.rs, joué à l'étape 3, ou seul avec --rapide : étape
#      recepteur_oracle).
#   5 septies. python tools/check_chemins_essais.py  BLOQUANT (IND-I1-34) : aucune lettre de
#      lecteur en dur (« D:/… », « C:\\… ») dans les littéraux de chaîne du code Rust de crates/,
#      apps/ et examples/ (hors Windows, ce serait un dossier relatif créé dans l'arbre source par
#      les essais) ; exemptions courtes et commentées dans le script.
#   5 octies. python tools/test_check_chemins_essais.py  BLOQUANT : essais négatifs de ce contrôle
#      (faux dépôt git temporaire).
#   6. WebAssembly (MIG-9a), BLOQUANT : cargo build --target wasm32-unknown-unknown
#      --no-default-features de vq-wire, vq-content, vq-fountain, vq-frame, vq-softfec, vq-p0,
#      vq-ff1, vq-sched (depuis MIG-9b), vq-phy et vq-fast (depuis MIG-9d), vq-rx (depuis MIG-9c),
#      vq-abi (depuis MIG-10a), vorqalux-tx (émetteur Web, IND-I3-02) ;
#      démonstration crates/wasm-smoke (hors workspace) : fmt, clippy et test natif, module
#      .wasm, puis node tools/wasm_smoke.mjs (Node requis : son absence est un échec) ;
#      émetteur Web crates/web-tx (hors workspace, IND-I3-02) : fmt, clippy (natif et wasm32) et
#      tests natifs (trames de l'émission native du téléphone, attendu.txt), module .wasm, puis
#      node tools/web_tx.mjs controle (trames du module identiques à l'émission native) et
#      aller-retour (trames du module relues par `vorqalux-lab fast-decode`, construit ici :
#      fichier reconstruit, changement de taille poursuivi, passage de la page au plein écran) ;
#      paquet Web : tools/build-web.sh --archive (quatre fichiers et archive à télécharger),
#      puis node tools/web_page.mjs dans un navigateur SANS TÊTE (Chrome ou Edge ; son absence
#      est un échec) sur la page de démonstration et sur les deux pages d'exemple de l'archive ;
#      récepteur Web crates/web-rx (hors workspace, IND-I3-03) : bash tools/build-web-rx.sh
#      --controles (fmt, clippy, tests natifs, paquet, node tools/web_rx.mjs controle avec le
#      module de l'émetteur, node tools/web_rx.mjs corpus sur le corpus commun N3, puis Chrome ou Edge sans tête avec une fausse caméra :
#      tools/web_rx_page.mjs ; sans navigateur, l'étape échoue).
#   7. SDK Kotlin (relecture MIG-10, C2) : bibliothèques hôtes vorqalux_rx et vorqalux_tx
#      construites, puis essais JVM du SDK (gradle :sdk:testDebugUnitTest, hors ligne) sur elles,
#      corpus commun N3 compris ;
#      BLOQUANT quand Java et apps/android/gradlew sont là (au moins un essai, aucun ignoré,
#      aucun échec), NOT RUN écrit au bilan sinon (sauté aussi avec --rapide).
#      Puis, aux mêmes conditions, essais JVM de l'application Android (app_jvm, gradle
#      :app:testDebugUnitTest) sur les mêmes bibliothèques : ses décisions et son parcours envoyer puis
#      recevoir par le SDK, images remises en mémoire ; ni téléphone, ni caméra, ni APK construit.
#   8. Cibles de fuzzing (IND-I5-04) : essais stables de fuzz/cibles (tools/fuzz.sh --essais : graines,
#      mutations pseudo-aléatoires à graine fixe, entrées de non-régression) ; BLOQUANT ; sauté avec
#      --rapide. La campagne guidée par la couverture ne fait pas partie de la suite.
#   Corpus commun du croisement des liaisons (N3) : les mêmes images, contre la même référence figée
#   (crates/capi/testsupport/corpus_n3.txt), sont jouées par Rust et par C à l'étape 3 (essai
#   corpus_n3 de vorqalux-capi-rx), par WebAssembly à l'étape 6 (web_rx) et par le SDK Kotlin à
#   l'étape 7 (sdk_jvm) ; images écrites par l'exemple corpus_n3 dans le dossier des journaux.
#   Contrôles C de vorqalux.h (essais entete et exemples C de l'étape 3) : sans compilateur C,
#   échec ; VQ_CAPI_SANS_COMPILATEUR posé autorise leur saut, et le bilan le dit (NOT RUN possible).
#   Application de bureau (vorqalux-desktop) : dans les étapes 2 et 3 sous Windows et, depuis
#   IND-I2-41, sous Linux, depuis IND-I2-46, sous macOS ; écartée ailleurs (NOT RUN écrit au bilan). Le bilan dit quelle carte
#   graphique a servi aux essais de rendu hors écran. Sans carte : échec ; VQ_SANS_CARTE_GRAPHIQUE
#   posée autorise leur saut, et le bilan le dit (NOT RUN). Sous Linux,
#   les essais qui exigent un serveur d'affichage ne tournent que si DISPLAY est posée (étape
#   bureau_ecran), sinon NOT RUN au bilan. Aucun de ces essais ne montre une fenêtre. Sous macOS,
#   ils sont toujours NOT RUN ici : ils mettraient l'application au premier plan.
#   Hors Windows : python3 à défaut de python 3 ; une étape sans navigateur sans tête reste en échec,
#   marquée NOT RUN.
#   macOS (IND-I2-46) : une étape dont l'outil manque (Node, cible wasm32 de Rust, Python 3.11) est
#   NOT RUN avec sa raison, sans compter comme échec ; si rien d'autre n'échoue, le script rend 2.
#   Ailleurs, l'absence de ces outils reste un échec.
#
# --wasm-seul : étape 6 seule (démonstration WebAssembly en une commande). -j N : parallélisme de
# cargo et des tests (défaut 4). --sortie : dossier des journaux (défaut : un
# dossier temporaire, affiché). Le répertoire de construction est celui de l'environnement
# (CARGO_TARGET_DIR, sinon celui de tools/env.sh). Code de retour : 0 si tout passe, 1 si une étape
# échoue, 2 sous macOS si rien n'échoue mais qu'au moins une étape est NOT RUN faute de Node, de la
# cible wasm32 ou de Python 3.11. Une étape sans navigateur sans tête, marquée NOT RUN elle aussi,
# compte comme un échec (code 1), sur tout système. Les NOT RUN restants (sdk_jvm et app_jvm
# sans Java, bureau_ecran, --rapide, essais sautés par une variable) ne changent pas le code : lire le bilan. Le
# bilan liste chaque étape avec son code. Hors de ce script : bancs et labo (hors workspace),
# APK de l'application Android (gradle ; seuls les essais JVM sont ici), relevé des empreintes (tools/empreintes_reference.py).
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
rapide=0 wasm_seul=0 j=4 sortie=""
while [ $# -gt 0 ]; do
  case "$1" in
    --rapide) rapide=1; shift ;;
    --wasm-seul) wasm_seul=1; shift ;;
    -j) j="${2:?-j : nombre attendu}"; shift 2 ;;
    --sortie) sortie="${2:?--sortie : dossier attendu}"; shift 2 ;;
    -h|--help) sed -n '2,/^set -uo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
case "$j" in ''|*[!0-9]*) echo "-j : entier attendu" >&2; exit 64 ;; esac

cd "$depot" || exit 1
# shellcheck disable=SC1091
source tools/env.sh > /dev/null 2>&1 || true
# Journaux de cargo sans couleur : compte_essais y reconnaît les lignes « Running ».
export CARGO_TERM_COLOR=never
[ -n "$sortie" ] || sortie="$(mktemp -d)"
mkdir -p "$sortie" || exit 1
# Images du corpus commun N3 : chemin absolu, lisible par Java et par cargo sous Windows.
corpus="$(cd "$sortie" && pwd)/corpus_n3"
corpus="$(cygpath -m "$corpus" 2> /dev/null || echo "$corpus")"
# Hors Windows : python, sinon python3 (Linux et macOS récents n'ont souvent que python3 ; le python
# de macOS 10.15 est un Python 2) ; une
# commande python qui le relaie est mise en tête du PATH pour les scripts appelés (build-web.sh).
# vorqalux-desktop se construit sous Windows, sous Linux (IND-I2-41 : x11 de winit, vulkan de wgpu,
# xdg-portal de rfd, qui n'emploie pas GTK ; bibliothèques du système chargées à l'exécution, aucun
# fichier de développement à installer) et sous macOS (IND-I2-46 : metal de wgpu ; outils en ligne de
# commande d'Apple, SDK 11 au moins). Ailleurs il est écarté de clippy et des tests.
windows=0 linux=0 mac=0
case "$(uname -s 2> /dev/null)" in MINGW*|MSYS*|CYGWIN*) windows=1 ;; Linux) linux=1 ;; Darwin) mac=1 ;; esac
sans_bureau=()
if [ "$windows" = 0 ] && command -v python3 > /dev/null 2>&1 \
  && ! python -c 'import sys; sys.exit(sys.version_info[0] != 3)' > /dev/null 2>&1; then
  mkdir -p "$sortie/.python" || exit 1
  printf '#!/bin/sh\nexec python3 "$@"\n' > "$sortie/.python/python" && chmod +x "$sortie/.python/python" || exit 1
  export PATH="$sortie/.python:$PATH"
  echo "   python 3 absent sous le nom python : python3 employé à sa place"
fi
[ "$windows" = 1 ] || [ "$linux" = 1 ] || [ "$mac" = 1 ] || sans_bureau=(--exclude vorqalux-desktop)
py() { PYTHONIOENCODING=utf-8 python -I -B -X utf8 "$@"; }

echecs=0
bilan=()
non_executees=0
sans_outil=0
# Sous macOS seulement : raison qui empêche une étape de tourner, d'après les outils qu'elle exige
# (node, wasm32, python311) ; vide si rien ne manque, et toujours vide ailleurs.
manque() {
  [ "$mac" = 1 ] || return 0
  local o
  for o in $1; do
    case "$o" in
      node) command -v node > /dev/null 2>&1 || { echo "Node absent"; return; } ;;
      wasm32) [ -d "$(rustc --print target-libdir --target wasm32-unknown-unknown 2> /dev/null)" ] \
        || { echo "cible Rust wasm32-unknown-unknown absente"; return; } ;;
      python311) py -c 'import tomllib' > /dev/null 2>&1 \
        || { echo "Python 3.11 exigé, $(py -c 'import platform; print(platform.python_version())') trouvé"; return; } ;;
    esac
  done
}
etape_si() {  # etape_si "<outils exigés>" <nom> <bloquant> <commande…> : etape, ou NOT RUN (manque)
  local raison; raison="$(manque "$1")"; shift
  if [ -z "$raison" ]; then etape "$@"; return; fi
  sans_outil=$((sans_outil + 1))
  : > "$sortie/$1.txt"
  bilan+=("$1 : NOT RUN ($raison)"); echo "   $1 : NOT RUN ($raison)"
}
etape() {  # etape <nom> <bloquant oui|non> <commande…>
  local nom=$1 bloquant=$2 rc=0 note=""; shift 2
  "$@" > "$sortie/$nom.txt" 2>&1 || rc=$?
  if [ "$rc" -ne 0 ] && [ "$bloquant" = oui ]; then echecs=$((echecs + 1)); fi
  # Navigateur sans tête absent (tools/web_page.mjs, tools/web_rx_page.mjs : code 2 « NOT RUN ») :
  # l'étape reste comptée en échec, jamais en succès, et le bilan dit qu'elle n'a pas tourné.
  if [ "$rc" -ne 0 ] && grep -q 'aucun navigateur sans tête trouvé.*NOT RUN' "$sortie/$nom.txt" 2> /dev/null; then
    note=" ; NOT RUN déclaré (aucun navigateur sans tête), compté en échec"
    non_executees=$((non_executees + 1))
  fi
  bilan+=("$nom : code $rc$([ "$bloquant" = oui ] || echo ' (information)')$note")
  echo "   $nom : code $rc$note"
}

# Décompte des essais. Un binaire d'essai tombé en route (plantage, arrêt par un signal) n'écrit pas
# son « test result » : ses essais manquent au décompte, qui dirait « 0 en échec ». Chaque lancement
# annoncé par cargo sans résultat est donc nommé, ici et au bilan.
compte_essais() {  # compte_essais <journal de cargo test>
  local tombes ligne
  awk '/^test result/ {ok += $4; ko += $6; ig += $8}
    END {printf "      tests : %d réussis, %d en échec, %d ignorés\n", ok, ko, ig}' "$1"
  tombes="$(awk '
    function clot() { if (nom != "") { printf "%s%s", sep, nom; sep = " ; " } nom = "" }
    /^ +Running / || /^ +Doc-tests / { clot(); nom = $0; sub(/^ +/, "", nom); sub(/ \(.*[\/\\]/, " (", nom) }
    /^test result/ { nom = "" }
    END { clot() }' "$1")"
  [ -n "$tombes" ] || return 0
  ligne="tests : binaire d'essai TOMBÉ avant son résultat, essais absents du décompte : $tombes ; $(
    grep -o '([^()]*signal[^()]*)\|(exit code: 0x[^()]*)' "$1" | sort -u | paste -sd ' ' -)"
  bilan+=("$ligne"); echo "      $ligne"
}

# Essais de l'application de bureau dont le résultat dépend de la machine : cartes graphiques lues
# dans le journal des tests (lignes « essai graphique … », apps/desktop/src/gpu.rs), puis essais qui
# exigent un serveur d'affichage. Rien n'est compté réussi sans avoir tourné : le bilan le dit.
essais_bureau() {
  local lus nuls ligne
  lus="$(grep -o 'essai graphique .*' "$sortie/tests.txt" | sed 's/ (poser .*//' | sort -u)"
  nuls="$(printf '%s\n' "$lus" | grep -c ' : NOT RUN')"
  if [ -z "$lus" ]; then
    ligne="essais graphiques du bureau : NOT RUN (aucune ligne « essai graphique » dans tests.txt)"
  elif [ "$nuls" -gt 0 ]; then
    ligne="essais graphiques du bureau : $nuls NOT RUN sur $(printf '%s\n' "$lus" | wc -l | tr -d ' ') (aucune carte utilisable ; $([ -n "${VQ_SANS_CARTE_GRAPHIQUE:-}" ] && echo "VQ_SANS_CARTE_GRAPHIQUE posée : cargo les compte réussis" || echo "comptés en échec à l'étape tests"))"
  else
    ligne="essais graphiques du bureau : $(printf '%s\n' "$lus" | wc -l | tr -d ' ') exécutés hors écran, carte : $(printf '%s\n' "$lus" | sed 's/^essai graphique [^ ]* : //' | sort -u | paste -sd ';' -)"
  fi
  bilan+=("$ligne"); echo "   $ligne"
  if [ "$mac" = 1 ]; then
    ligne="bureau_ecran : NOT RUN (macOS : ces essais mettent l'application au premier plan ; en séance)"
    bilan+=("$ligne"); echo "   $ligne"
  fi
  [ "$linux" = 1 ] || return 0
  if [ -n "${DISPLAY:-}" ]; then
    etape bureau_ecran oui essais_bureau_ecran
  else
    ligne="bureau_ecran : NOT RUN (DISPLAY absente : aucun serveur d'affichage)"
    bilan+=("$ligne"); echo "   $ligne"
  fi
}
essais_bureau_ecran() {
  # --workspace : mêmes fonctionnalités qu'à l'étape des tests, donc aucune reconstruction.
  cargo test --workspace --test cli --locked --offline -j "$j" -- --ignored --exact \
    displays_json_lists_physical_modes send_unknown_display_fails_before_fullscreen || return 1
  grep -q '^test result: ok\. 2 passed' "$sortie/bureau_ecran.txt" \
    || { echo "les deux essais n'ont pas tourné"; return 1; }
}

# Démonstration WebAssembly (MIG-9a) : crate hors workspace, Cargo.lock copié du workspace (mêmes
# versions, résolution hors ligne) puis supprimé ; répertoire de construction à part.
smoke=crates/wasm-smoke
cible_smoke="${CARGO_TARGET_DIR:-$depot/target}"
cible_smoke="${cible_smoke%/}-wasm-smoke"
module_smoke="$cible_smoke/wasm32-unknown-unknown/release/vq_wasm_smoke.wasm"
smoke_natif() {
  cp Cargo.lock "$smoke/Cargo.lock" || return 1
  local rc=0
  (cd "$smoke" && export CARGO_TARGET_DIR="$cible_smoke" \
    && cargo fmt -- --check \
    && cargo clippy --all-targets --offline -j "$j" -- -D warnings \
    && cargo test --offline -j "$j" -- --test-threads="$j") || rc=$?
  rm -f "$smoke/Cargo.lock"
  return "$rc"
}
smoke_module() {
  cp Cargo.lock "$smoke/Cargo.lock" || return 1
  local rc=0
  (cd "$smoke" && CARGO_TARGET_DIR="$cible_smoke" \
    cargo build --release --target wasm32-unknown-unknown --offline -j "$j") || rc=$?
  rm -f "$smoke/Cargo.lock"
  [ "$rc" -eq 0 ] && ls -l "$module_smoke"
  return "$rc"
}
smoke_node() {
  if ! command -v node > /dev/null 2>&1; then
    echo "Node absent (commande node introuvable) : démonstration WebAssembly NON EXÉCUTÉE"
    return 1
  fi
  node tools/wasm_smoke.mjs "$module_smoke" "$smoke/attendu.txt"
}
# Corpus commun N3 (exemple corpus_n3 de vorqalux-capi-rx) : images écrites dans le dossier des
# journaux, jouées en Rust et comparées à la référence figée ; une seule fois par lancement.
corpus_fait=0
corpus_n3() {
  [ "$corpus_fait" = 1 ] && return 0
  cargo run -p vorqalux-capi-rx --example corpus_n3 --locked --offline -j "$j" -- "$corpus" || return 1
  corpus_fait=1
}
# Récepteur Web : contrôles de tools/build-web-rx.sh, corpus commun compris.
web_rx() {
  corpus_n3 || return 1
  bash tools/build-web-rx.sh --controles --tx "$module_web" --corpus "$corpus" -j "$j"
}
# SDK Kotlin (relecture MIG-10, C2) : vraies bibliothèques de la machine hôte, résultats JUnit
# relus (un essai ignoré, faute de bibliothèque, est un échec ici).
sdk_jvm() {
  corpus_n3 || return 1
  essais_jvm sdk "essais JVM du SDK"
}
# Application Android : mêmes bibliothèques et même exigence. Les bibliothèques Android ne servent pas ici.
app_jvm() { essais_jvm app "essais JVM de l'application"; }
essais_jvm() {  # $1 : module gradle ; $2 : libellé du compte
  cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx --locked --offline -j "$j" || return 1
  local natif="${CARGO_TARGET_DIR:-$depot/target}"
  natif="${natif%/}/debug"
  local res="apps/android/$1/build/test-results/testDebugUnitTest"
  rm -rf "$res"
  (cd apps/android && VQ_SDK_NATIVE_DIR="$natif" VQ_SDK_CORPUS_DIR="$corpus" ./gradlew --offline --no-daemon -q ":$1:testDebugUnitTest") \
    || return 1
  cat "$res"/*.xml 2> /dev/null | grep -o '<testsuite [^>]*>' | awk -v nom="$2" '
    { for (i = 1; i <= NF; i++) { split($i, kv, "=\""); v = kv[2] + 0
        if (kv[1] == "tests") t += v; else if (kv[1] == "skipped") s += v
        else if (kv[1] == "failures" || kv[1] == "errors") f += v } }
    END { printf "%s : %d, ignorés %d, échecs %d\n", nom, t, s, f; exit !(t > 0 && s == 0 && f == 0) }'
}
sdk_prerequis() {  # vide si l'étape peut tourner, sinon la raison du NOT RUN
  [ -x apps/android/gradlew ] || { echo "apps/android/gradlew absent ou non exécutable"; return; }
  if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/java" -o -x "$JAVA_HOME/bin/java.exe" ]; then return; fi
  # macOS : /usr/bin/java existe toujours et, sans Java, ouvre une boîte de dialogue ; ne pas l'appeler.
  if [ "$mac" = 1 ]; then
    /usr/libexec/java_home > /dev/null 2>&1 || echo "Java absent"
    return
  fi
  command -v java > /dev/null 2>&1 || echo "Java absent (ni JAVA_HOME ni java)"
}

# Émetteur Web (IND-I3-02) : même schéma que la démonstration (crate hors workspace, Cargo.lock
# copié puis supprimé, répertoire de construction à part).
web=crates/web-tx
cible_web="${CARGO_TARGET_DIR:-$depot/target}"
cible_web="${cible_web%/}-web-tx"
module_web="$cible_web/wasm32-unknown-unknown/release/vq_web_tx.wasm"
web_natif() {
  cp Cargo.lock "$web/Cargo.lock" || return 1
  local rc=0
  (cd "$web" && export CARGO_TARGET_DIR="$cible_web" \
    && cargo fmt -- --check \
    && cargo clippy --all-targets --offline -j "$j" -- -D warnings \
    && cargo clippy --target wasm32-unknown-unknown --offline -j "$j" -- -D warnings \
    && cargo test --offline -j "$j" -- --test-threads="$j") || rc=$?
  rm -f "$web/Cargo.lock"
  return "$rc"
}
web_module() {
  cp Cargo.lock "$web/Cargo.lock" || return 1
  local rc=0
  (cd "$web" && CARGO_TARGET_DIR="$cible_web" \
    cargo build --release --target wasm32-unknown-unknown --offline -j "$j") || rc=$?
  rm -f "$web/Cargo.lock"
  [ "$rc" -eq 0 ] && ls -l "$module_web"
  return "$rc"
}
web_node() {
  command -v node > /dev/null 2>&1 || { echo "Node absent : émetteur Web NON EXÉCUTÉ"; return 1; }
  node tools/web_tx.mjs controle "$module_web" "$web/attendu.txt"
}
web_aller_retour() {
  command -v node > /dev/null 2>&1 || { echo "Node absent : aller-retour Web NON EXÉCUTÉ"; return 1; }
  cargo build -p vorqalux-lab --locked --offline -j "$j" || return 1
  local cli="${CARGO_TARGET_DIR:-$depot/target}"
  cli="${cli%/}/debug/vorqalux-lab"
  [ -x "$cli" ] || cli="$cli.exe"
  node tools/web_tx.mjs aller-retour "$module_web" "$cli" "$sortie/web_aller_retour"
}
web_paquet() {
  bash tools/build-web.sh --archive --sortie "$sortie/web_paquet/demo" -j "$j"
}
web_page() {
  command -v node > /dev/null 2>&1 || { echo "Node absent : page Web NON EXÉCUTÉE"; return 1; }
  node tools/web_page.mjs "$sortie/web_paquet/demo"
}
web_exemples() {
  command -v node > /dev/null 2>&1 || { echo "Node absent : exemples Web NON EXÉCUTÉS"; return 1; }
  local d
  d="$(find "$sortie/web_paquet" -maxdepth 1 -type d -name 'vorqalux-sender-*' | head -n 1)"
  [ -n "$d" ] || { echo "dossier de l'archive absent"; return 1; }
  node tools/web_page.mjs "$d" --exemples
}
etapes_wasm() {
  local c
  for c in vq-wire vq-content vq-fountain vq-frame vq-softfec vq-p0 vq-ff1 vq-sched vq-phy vq-fast vq-rx vq-abi vorqalux-tx; do
    etape_si "wasm32" "wasm_$c" oui cargo build -p "$c" --target wasm32-unknown-unknown --no-default-features \
      --locked --offline -j "$j"
  done
  etape wasm_smoke_natif oui smoke_natif
  etape_si "wasm32" wasm_smoke_module oui smoke_module
  etape_si "wasm32 node" wasm_smoke_node oui smoke_node
  tail -1 "$sortie/wasm_smoke_node.txt" | sed 's/^/      /'
  etape_si "wasm32" web_natif oui web_natif
  etape_si "wasm32" web_module oui web_module
  etape_si "wasm32 node" web_node oui web_node
  tail -1 "$sortie/web_node.txt" | sed 's/^/      /'
  etape_si "wasm32 node" web_aller_retour oui web_aller_retour
  tail -1 "$sortie/web_aller_retour.txt" | sed 's/^/      /'
  etape_si "wasm32 node" web_paquet oui web_paquet
  grep -E '^vorqalux-sender-.*\.zip' "$sortie/web_paquet.txt" | sed 's/^/      /'
  etape_si "wasm32 node" web_page oui web_page
  tail -1 "$sortie/web_page.txt" | sed 's/^/      /'
  etape_si "wasm32 node" web_exemples oui web_exemples
  tail -1 "$sortie/web_exemples.txt" | sed 's/^/      /'
  etape_si "wasm32 node" web_rx oui web_rx
  tail -1 "$sortie/web_rx.txt" | sed 's/^/      /'
}

echo "== tools/ci.sh : journaux dans $sortie"
if [ "$wasm_seul" = 0 ]; then
  etape fmt oui cargo fmt --all -- --check
  if [ "${#sans_bureau[@]}" -gt 0 ]; then
    bilan+=("vorqalux-desktop : NOT RUN sur ce système (clippy et tests ; moteur graphique non activé)")
    echo "   vorqalux-desktop : NOT RUN sur ce système (clippy et tests ; moteur graphique non activé)"
  fi
  etape clippy oui cargo clippy --workspace ${sans_bureau[@]+"${sans_bureau[@]}"} --all-targets --locked --offline -j "$j" -- -D warnings
  etape candidat_clippy oui cargo clippy -p vq-ff1 --features universal-candidate --all-targets --locked --offline -j "$j" -- -D warnings
  if [ "$rapide" = 1 ]; then
    bilan+=("tests : NOT RUN (--rapide)"); echo "   tests : NOT RUN (--rapide)"
    bilan+=("candidat : NOT RUN (--rapide)"); echo "   candidat : NOT RUN (--rapide)"
    # Seul essai Rust gardé : le récepteur réel contre l'oracle des petits contenus (ADR 0022).
    etape recepteur_oracle oui cargo test -p vq-rx --test petits_contenus --locked --offline -j "$j"
  else
    etape tests oui cargo test --workspace ${sans_bureau[@]+"${sans_bureau[@]}"} --locked --offline --no-fail-fast -j "$j" -- --test-threads="$j"
    compte_essais "$sortie/tests.txt"
    etape candidat oui cargo test -p vq-ff1 --features universal-candidate --test universal_candidate \
      --test ff1_candidate_unread --locked --offline --no-fail-fast -j "$j" -- --test-threads="$j"
    compte_essais "$sortie/candidat.txt"
    [ "${#sans_bureau[@]}" -gt 0 ] || essais_bureau
  fi
  etape_si "python311" check_deps non py tools/check_deps.py
  tail -1 "$sortie/check_deps.txt" | sed 's/^/      /'
  etape_si "python311" check_deps_strict oui py tools/check_deps.py --strict --regles DEP-1,DEP-2,DEP-3,DEP-4
  # Cibles de fuzzing (IND-I5-04, fuzz/cibles, hors workspace) : essais stables sur les graines et sur
  # leurs mutations pseudo-aléatoires, plus les entrées de non-régression. Ce n'est pas la campagne
  # guidée par la couverture (tools/fuzz.sh --toutes, Linux et chaîne nightly), qui ne tourne pas ici.
  if [ "$rapide" = 1 ]; then
    bilan+=("fuzz_essais : NOT RUN (--rapide)"); echo "   fuzz_essais : NOT RUN (--rapide)"
  else
    etape fuzz_essais oui bash tools/fuzz.sh --essais
  fi
  raison="$(sdk_prerequis)"
  [ "$rapide" = 1 ] && raison="--rapide"
  if [ -n "$raison" ]; then
    for e in sdk_jvm app_jvm; do bilan+=("$e : NOT RUN ($raison)"); echo "   $e : NOT RUN ($raison)"; done
  else
    for e in sdk_jvm app_jvm; do
      etape "$e" oui "$e"
      tail -1 "$sortie/$e.txt" | sed 's/^/      /'
    done
  fi
  if [ -n "${VQ_CAPI_SANS_COMPILATEUR:-}" ]; then
    bilan+=("contrôles C de vorqalux.h : NOT RUN possible (VQ_CAPI_SANS_COMPILATEUR posé, voir tests.txt)")
  fi
  etape check_sdk_docs oui py tools/check_sdk_docs.py --strict
  tail -1 "$sortie/check_sdk_docs.txt" | sed 's/^/      /'
  etape_si "python311" test_controles_sdk oui py tools/test_controles_sdk.py
  tail -1 "$sortie/test_controles_sdk.txt" | sed 's/^/      /'
  etape check_links oui py tools/check_links.py
  grep -E '^(exemptés|check_links)' "$sortie/check_links.txt" | sed 's/^/      /'
  etape_si "python311" test_check_links oui py tools/test_check_links.py
  tail -1 "$sortie/test_check_links.txt" | sed 's/^/      /'
  etape check_chemins_essais oui py tools/check_chemins_essais.py
  tail -1 "$sortie/check_chemins_essais.txt" | sed 's/^/      /'
  etape_si "python311" test_check_chemins_essais oui py tools/test_check_chemins_essais.py
  tail -1 "$sortie/test_check_chemins_essais.txt" | sed 's/^/      /'
  etape_si "python311" test_maven_central oui py tools/test_maven_central.py
  if command -v python > /dev/null 2>&1; then
    etape oracle_contenu_livre oui py crates/rx/tests/contenu_livre/oracle.py --check
    tail -2 "$sortie/oracle_contenu_livre.txt" | sed 's/^/      /'
    etape oracle_petits_contenus oui py crates/rx/tests/petits_contenus/oracle.py --check
    tail -2 "$sortie/oracle_petits_contenus.txt" | sed 's/^/      /'
  else
    bilan+=("oracle_contenu_livre : NOT RUN (python absent du PATH)")
    echo "   oracle_contenu_livre : NOT RUN (python absent du PATH)"
    bilan+=("oracle_petits_contenus : NOT RUN (python absent du PATH)")
    echo "   oracle_petits_contenus : NOT RUN (python absent du PATH)"
  fi
fi
etapes_wasm

echo "== bilan"
printf '   %s\n' "${bilan[@]}"
if [ "$echecs" -eq 0 ] && [ "$sans_outil" -gt 0 ]; then
  echo "tools/ci.sh : aucun échec, mais $sans_outil étape(s) NOT RUN faute d'outil ; code 2"; exit 2
fi
if [ "$echecs" -eq 0 ]; then echo "tools/ci.sh : tout passe ; code 0"; exit 0; fi
[ "$non_executees" -eq 0 ] || echo "   dont $non_executees NOT RUN déclarée(s) (navigateur sans tête absent)"
echo "tools/ci.sh : $echecs étape(s) bloquante(s) en échec ; code 1"
exit 1
