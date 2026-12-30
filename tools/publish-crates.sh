#!/usr/bin/env bash
# Publication des crates Rust sur crates.io : les façades vorqalux-tx et vorqalux-rx et leurs douze
# dépendances internes, dans l'ordre (dépendances d'abord).
#
#   bash tools/publish-crates.sh --liste
#   bash tools/publish-crates.sh --verifier [--hors-ligne] [--sans-projet] [-j N]
#   bash tools/publish-crates.sh --publier VERSION [-j N]
#
# --liste     : ordre de publication, versions et contrôle des manifestes ; ne compile rien. Refuse, dans
#               tous les modes, qu'une feature par défaut de vq-ff1 ou une autre crate publiée active
#               universal-candidate (profil universel candidat, ADR 0023 § 13.5).
# Ordre à tenir : fusion dans la branche principale, instantané public avec ses contrôles, puis ce
# script depuis un clone propre du dépôt PUBLIC. Chaque paquet porte l'identifiant du commit d'où il
# est fait : celui d'un commit privé ne se retrouverait nulle part.
#
# --verifier  : depuis n'importe quel clone. --liste, puis fabrique les quatorze paquets et compile
#               chacun depuis son contenu (cargo package, dans l'ordre), contrôle leur taille (10 Mo au plus) et l'absence de
#               chemin de poste, vérifie qu'un projet qui dépend des paquets avec leurs features par
#               défaut n'atteint pas le module du candidat, puis compile un projet neuf hors du dépôt qui dépend de ces paquets,
#               avec les dépendances externes que cargo choisit sans notre Cargo.lock, et y fait
#               passer un fichier de l'émission à la réception ; compile enfin ce projet avec la plus
#               ancienne version admise de serde. N'envoie rien.
#               --sans-projet : sans le projet neuf. --hors-ligne : cargo sans réseau, et sans le
#               projet neuf (le Cargo.lock du dépôt garde serde 1.0.229, retirée de crates.io : hors
#               de ce verrou, cargo doit pouvoir télécharger la suivante).
# --publier   : cargo publish de chaque crate dans l'ordre. DÉFINITIF : une version publiée ne se
#               remplace pas et ne s'efface pas (cargo yank la retire du choix, sans plus). VERSION
#               doit être celle du dépôt, écrite ici en toutes lettres. Exige un arbre git propre,
#               origin = https://github.com/freeKC/VORQALUX (ou sa forme ssh) et un commit contenu
#               dans origin/main.
#               Jeton lu par cargo dans CARGO_REGISTRY_TOKEN ; jamais écrit ni affiché ici.
#               Reprise : relancer la même commande DEPUIS LE MÊME COMMIT. Une crate déjà dans l'index
#               public est sautée si son empreinte est celle du paquet refait ici ; sinon le script
#               s'arrête : elle vient d'un autre commit. Une correction qui change une crate déjà
#               partie demande donc de monter la version des quatorze. Après chaque envoi, attend que
#               l'index donne la crate, avec la bonne empreinte, avant la suivante.
#               crates.io limite le nombre de NOUVELLES crates par période : sur ce refus (429), le
#               script attend dix minutes et recommence ; compter jusqu'à deux heures en tout.
#
# Exige cargo 1.90 ou plus (paquets qui dépendent l'un de l'autre, vérifiés avant publication),
# Python 3, et curl pour --publier. Répertoire de construction : CARGO_TARGET_DIR, sinon target/.
# Code de retour : 0 si tout passe, 1 sinon, 64 si la commande est mal écrite.
set -uo pipefail

CRATES=(vq-content vq-p0 vq-wire vq-softfec vq-ff1 vq-fountain vq-sched vorqalux-tx
  vq-frame vq-phy vq-fast vq-rx vq-sys vorqalux-rx)
TAILLE_MAX=10485760
ATTENTE_REFUS=610 ESSAIS_REFUS=12 ATTENTE_INDEX=600

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
mode="" demandee="" j=4 projet=1 reseau=()
while [ $# -gt 0 ]; do
  case "$1" in
    --liste|--verifier) [ -z "$mode" ] || { echo "un seul mode à la fois" >&2; exit 64; }; mode="${1#--}"; shift ;;
    --publier) [ -z "$mode" ] || { echo "un seul mode à la fois" >&2; exit 64; }
      mode=publier; demandee="${2:?--publier : version attendue}"; shift 2 ;;
    --hors-ligne) reseau=(--offline); projet=0; shift ;;
    --sans-projet) projet=0; shift ;;
    -j) j="${2:?-j : nombre attendu}"; shift 2 ;;
    -h|--help) sed -n '2,/^set -uo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
[ -n "$mode" ] || { echo "mode attendu : --liste, --verifier ou --publier VERSION (voir --help)" >&2; exit 64; }
case "$j" in ''|*[!0-9]*) echo "-j : entier attendu" >&2; exit 64 ;; esac

cd "$depot" || exit 1
# shellcheck disable=SC1091
source tools/env.sh > /dev/null 2>&1 || true
export CARGO_TERM_COLOR=never
echec() { echo "publish-crates : $*" >&2; exit 1; }
py=python
python -c 'import sys; sys.exit(sys.version_info[0] != 3)' > /dev/null 2>&1 || py=python3
command -v "$py" > /dev/null 2>&1 || echec "Python 3 introuvable"
command -v cargo > /dev/null 2>&1 || echec "cargo introuvable"
mineure="$(cargo --version | sed -n 's/^cargo 1\.\([0-9]*\)\..*/\1/p')"
[ "${mineure:-0}" -ge 90 ] || echec "cargo 1.90 ou plus exigé ($(cargo --version))"

temp="$(mktemp -d)" || exit 1
trap 'rm -rf "$temp"' EXIT
natif() { if command -v cygpath > /dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi; }

# Manifestes : la liste ci-dessus est exactement celle des crates publiables du workspace, chaque
# dépendance vient avant qui l'emploie, une seule version, exigée à l'identique entre crates internes.
cargo metadata --locked --no-deps --format-version 1 ${reseau[@]+"${reseau[@]}"} > "$temp/metadata.json" \
  || echec "cargo metadata en échec (Cargo.lock à jour ?)"
version="$("$py" -I -B -X utf8 -c '
import json, sys
from pathlib import Path
EXTRAITS = {"vorqalux-tx": ("send_states.rs", "send"), "vorqalux-rx": ("receive_states.rs", "receive")}
liste = sys.argv[2:]
paquets = {p["name"]: p for p in json.load(open(sys.argv[1], encoding="utf-8"))["packages"]}
erreurs = []
publiables = {n for n, p in paquets.items() if p["publish"] != []}
for n in sorted(publiables ^ set(liste)):
    erreurs.append(f"{n} : publiable et absente de la liste, ou l inverse")
versions = {paquets[n]["version"] for n in liste if n in paquets}
if len(versions) != 1:
    erreurs.append(f"versions différentes : {sorted(versions)}")
for i, n in enumerate(liste):
    p = paquets.get(n)
    if p is None:
        continue
    if n in EXTRAITS:
        fichier, ancre = EXTRAITS[n]
        dossier = Path(p["manifest_path"]).parent
        texte = (dossier / "examples" / fichier).read_text(encoding="utf-8")
        extrait = texte.split(f"// ANCHOR: {ancre}\n")[1].split(f"// ANCHOR_END: {ancre}\n")[0]
        if extrait not in (dossier / "README.md").read_text(encoding="utf-8"):
            erreurs.append(f"{n} : le code du README n est plus celui de examples/{fichier}")
    for champ in ("description", "license", "repository", "homepage", "readme", "rust_version"):
        if not p.get(champ):
            erreurs.append(f"{n} : champ {champ} absent")
    for d in p["dependencies"]:
        if d["name"] not in paquets or d["kind"] == "dev":
            continue
        if d["name"] not in liste[:i]:
            erreurs.append(f"{n} : dépend de {d['"'"'name'"'"']}, qui ne vient pas avant")
        if d["req"] != "=" + p["version"]:
            erreurs.append(f"{n} : exigence {d['"'"'req'"'"']} sur {d['"'"'name'"'"']}, ={p['"'"'version'"'"']} attendue")
# Profil universel candidat : jamais dans une version publiée sans une demande explicite de l utilisateur.
CANDIDAT = "universal-candidate"
if "vq-ff1" in paquets:
    f = paquets["vq-ff1"]["features"]
    if CANDIDAT not in f:
        erreurs.append(f"vq-ff1 : feature {CANDIDAT} absente (renommée ? adapter ce contrôle)")
    vues, reste = set(), ["default"]
    while reste:
        x = reste.pop()
        if x not in vues:
            vues.add(x)
            reste += f.get(x, [])
    if CANDIDAT in vues:
        erreurs.append(f"vq-ff1 : {CANDIDAT} est active par défaut")
for n, p in paquets.items():
    demandes = [x for d in p["dependencies"] if d["name"] == "vq-ff1" for x in d["features"]]
    demandes += [x for l in p["features"].values() for x in l if n != "vq-ff1"]
    if any(x.split("/")[-1] == CANDIDAT for x in demandes):
        erreurs.append(f"{n} : active {CANDIDAT} de vq-ff1")
for e in erreurs:
    print("  " + e, file=sys.stderr)
print(versions.pop() if len(versions) == 1 else "")
sys.exit(1 if erreurs else 0)' "$(natif "$temp/metadata.json")" "${CRATES[@]}")" \
  || echec "manifestes à corriger (ci-dessus)"
version="${version%$'\r'}"
echo "publish-crates : ${#CRATES[@]} crates en $version, dans l'ordre : ${CRATES[*]}"
[ "$mode" != liste ] || exit 0

# Une commande git en échec (archive sans .git, dossier d'un autre propriétaire) ne vaut pas arbre propre.
etat="$(git status --porcelain)" || echec "git status en échec : lancer le script depuis un clone git"
commit="$(git rev-parse --verify HEAD)" || echec "git rev-parse HEAD en échec : aucun commit"
propre=1
[ -z "$etat" ] || propre=0
cible="${CARGO_TARGET_DIR:-$depot/target}"
somme() { if command -v sha256sum > /dev/null 2>&1; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi | cut -d ' ' -f 1; }

# ------------------------------------------------------------------------------- vérification
if [ "$mode" = verifier ]; then
  sale=()
  [ "$propre" = 1 ] || { sale=(--allow-dirty); echo "arbre git modifié : paquets faits de l'état présent"; }
  choix=()
  for c in "${CRATES[@]}"; do choix+=(-p "$c"); done
  cargo package --locked ${sale[@]+"${sale[@]}"} ${reseau[@]+"${reseau[@]}"} -j "$j" "${choix[@]}" \
    || echec "cargo package en échec"
  mkdir -p "$temp/paquets" || exit 1
  for c in "${CRATES[@]}"; do
    f="$cible/package/$c-$version.crate"
    [ -f "$f" ] || echec "paquet absent : $f"
    taille="$(wc -c < "$f" | tr -d ' ')"
    [ "$taille" -le "$TAILLE_MAX" ] || echec "$c : $taille octets, plus de $TAILLE_MAX"
    tar xzf "$f" -C "$temp/paquets" || echec "$c : paquet illisible"
    if grep -rnE '(^|[^A-Za-z])[A-Za-z]:[\\/](dev|Users)[\\/]|/home/[a-z]|/Users/[A-Za-z]' "$temp/paquets/$c-$version"; then
      echec "$c : chemin de poste dans le paquet"
    fi
    printf '  %-12s %7s octets, %s fichiers\n' "$c" "$taille" "$(find "$temp/paquets/$c-$version" -type f | wc -l | tr -d ' ')"
  done
  # La reprise de --publier compare des empreintes : un paquet refait seul doit être le même.
  c="${CRATES[0]}"
  avant="$(somme "$cible/package/$c-$version.crate")"
  cargo package --no-verify --locked ${sale[@]+"${sale[@]}"} ${reseau[@]+"${reseau[@]}"} -p "$c" > "$temp/refait.txt" 2>&1 \
    || { cat "$temp/refait.txt" >&2; echec "$c : paquet non refait"; }
  [ "$avant" = "$(somme "$cible/package/$c-$version.crate")" ] || echec "$c : deux fabrications, deux empreintes"
  echo "  $c refait seul : même empreinte"
  # Profil universel candidat (ADR 0023, § 13.5) : la preuve est faite sur les paquets, façades comprises,
  # par un programme qui nomme le module. Deux témoins : le même programme sans cette ligne compile, et avec
  # la feature demandée il compile aussi (sinon un module renommé passerait pour un module absent).
  s="$temp/sonde"
  mkdir -p "$s/src" && cp Cargo.lock "$s/Cargo.lock" || exit 1
  {
    printf '[package]\nname = "sonde-candidat"\nversion = "0.0.0"\nedition = "2021"\n\n[workspace]\n\n[features]\n'
    printf 'nomme = []\ndemande = ["vq-ff1/universal-candidate"]\n\n[dependencies]\n'
    for c in vq-ff1 vorqalux-tx vorqalux-rx; do printf '%s = "%s"\n' "$c" "$version"; done
    printf '\n[patch.crates-io]\n'
    for c in "${CRATES[@]}"; do printf '%s = { path = "../paquets/%s-%s" }\n' "$c" "$c" "$version"; done
  } > "$s/Cargo.toml"
  printf '#[cfg(feature = "nomme")]\npub use vq_ff1::universal::render_state;\n' > "$s/src/lib.rs"
  sonde() { (cd "$s" && CARGO_TARGET_DIR="${cible%/}-publish-projet" cargo check ${reseau[@]+"${reseau[@]}"} -j "$j" "$@") > "$temp/sonde.txt" 2>&1; }
  sonde || { cat "$temp/sonde.txt" >&2; echec "sonde du candidat : ne compile pas sans nommer le module"; }
  sonde --features nomme,demande || { cat "$temp/sonde.txt" >&2; echec "sonde du candidat : module introuvable même avec sa feature"; }
  if sonde --features nomme; then
    echec "vq-ff1 : le profil universel candidat est atteignable avec les features par défaut (ADR 0023, § 13.5)"
  fi
  grep -q 'universal' "$temp/sonde.txt" || { cat "$temp/sonde.txt" >&2; echec "sonde du candidat : échec pour une autre raison"; }
  echo "  profil universel candidat : hors d'atteinte avec les features par défaut"
  if [ "$projet" = 0 ]; then
    echo "projet neuf : NOT RUN (--sans-projet ou --hors-ligne)"
    echo "publish-crates --verifier : paquets fabriqués et compilés ; rien n'a été envoyé"
    exit 0
  fi
  # Projet neuf, hors du dépôt et sans son Cargo.lock : les paquets remplacent crates.io.
  p="$temp/projet"
  mkdir -p "$p/src/bin" || exit 1
  cp "$temp/paquets/vorqalux-tx-$version/examples/send_states.rs" "$p/src/bin/envoyer.rs" \
    && cp "$temp/paquets/vorqalux-rx-$version/examples/receive_states.rs" "$p/src/bin/recevoir.rs" || exit 1
  ecrire_projet() {  # ecrire_projet [ligne de dépendance en plus]
    printf '[package]\nname = "essai-installation"\nversion = "0.0.0"\nedition = "2021"\n\n[workspace]\n\n'
    printf '[dependencies]\nvorqalux-tx = "%s"\nvorqalux-rx = "%s"\n%s\n\n' "$version" "$version" "${1:-}"
    printf '[profile.dev.package."*"]\nopt-level = 3\n\n'
    printf '[profile.dev.package.raptorq]\ndebug-assertions = false\noverflow-checks = false\n\n[patch.crates-io]\n'
    for c in "${CRATES[@]}"; do printf '%s = { path = "../paquets/%s-%s" }\n' "$c" "$c" "$version"; done
  }
  ecrire_projet > "$p/Cargo.toml"
  export CARGO_TARGET_DIR="${cible%/}-publish-projet"
  (cd "$p" && cargo build ${reseau[@]+"${reseau[@]}"} -j "$j") || echec "projet neuf : construction en échec"
  head -c 30000 /dev/urandom > "$temp/envoi.bin" || exit 1
  (cd "$p" && cargo run -q ${reseau[@]+"${reseau[@]}"} --bin envoyer -- "$(natif "$temp/envoi.bin")" "$(natif "$temp/images")" \
    && cargo run -q ${reseau[@]+"${reseau[@]}"} --bin recevoir -- "$(natif "$temp/images")" "$(natif "$temp/recu")") \
    || echec "projet neuf : émission ou réception en échec"
  trouve=0
  while IFS= read -r f; do cmp -s "$f" "$temp/envoi.bin" && trouve=1; done < <(find "$temp/recu" -type f -size 30000c)
  [ "$trouve" = 1 ] || echec "projet neuf : fichier reçu absent ou différent"
  echo "projet neuf : construit hors du dépôt, fichier de 30 000 octets reçu à l'identique"
  # Même projet avec la plus ancienne version admise de serde (celle du Cargo.lock du dépôt est
  # retirée de crates.io, la plus récente vient d'être essayée).
  plancher="$(sed -n 's/^serde = { version = "\([0-9.]*\)".*/\1/p' crates/rx/Cargo.toml | head -n 1)"
  [ -n "$plancher" ] || echec "exigence de serde introuvable dans crates/rx/Cargo.toml"
  ecrire_projet "serde = \"=$plancher\"" > "$p/Cargo.toml" && rm -f "$p/Cargo.lock" || exit 1
  (cd "$p" && cargo check -j "$j") || echec "projet neuf : ne compile pas avec serde $plancher"
  echo "projet neuf : compilé aussi avec serde $plancher"
  echo "publish-crates --verifier : tout passe ; rien n'a été envoyé"
  exit 0
fi

# ------------------------------------------------------------------------------- publication
[ "$demandee" = "$version" ] || echec "version demandée $demandee, version du dépôt $version"
[ "$propre" = 1 ] || echec "arbre git modifié : publier depuis un commit"
origine="$(git remote get-url origin 2> /dev/null)" || echec "aucun dépôt origin : publier depuis un clone du dépôt public"
printf '%s\n' "$origine" | grep -qiE '^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)freeKC/VORQALUX(\.git)?/?$' \
  || echec "origin n'est pas le dépôt public https://github.com/freeKC/VORQALUX : publier depuis un de ses clones"
git merge-base --is-ancestor "$commit" refs/remotes/origin/main 2> /dev/null \
  || echec "le commit $commit n'est pas dans origin/main : pousser d'abord l'instantané public"
[ ${#reseau[@]} -eq 0 ] || echec "--hors-ligne ne va pas avec --publier"
[ -n "${CARGO_REGISTRY_TOKEN:-}" ] || echec "CARGO_REGISTRY_TOKEN absent de l'environnement"
command -v curl > /dev/null 2>&1 || echec "curl introuvable"

# Index public de crates.io : 0 si la version y est (son empreinte est mise dans `lue`), 1 si elle n'y
# est pas, 2 si la réponse n'est pas exploitable. Les noms de la liste ont tous quatre lettres ou plus.
lue=""
dans_index() {
  local code
  lue=""
  code="$(curl -sS --max-time 30 -o "$temp/index" -w '%{http_code}' \
    -H 'Cache-Control: no-cache' "https://index.crates.io/${1:0:2}/${1:2:2}/$1")" || return 2
  case "$code" in
    200) ;;
    404|410|451) return 1 ;;
    *) echo "   index : HTTP $code" >&2; return 2 ;;
  esac
  lue="$("$py" -I -B -X utf8 -c '
import json, re, sys
for ligne in open(sys.argv[1], encoding="utf-8"):
    v = json.loads(ligne) if ligne.strip() else {}
    if v.get("vers") == sys.argv[2]:
        if not re.fullmatch("[0-9a-f]{64}", v["cksum"]):
            sys.exit("   index : version présente, empreinte illisible")
        print(v["cksum"])' "$(natif "$temp/index")" "$version")" || return 2
  lue="${lue%$'\r'}"
  [ -n "$lue" ]
}
# La crate présente dans l'index (empreinte `lue`) est-elle le paquet de CE commit ? Sinon, arrêt.
meme_paquet() {
  local c=$1 ici
  cargo package --no-verify --locked -p "$c" > "$temp/refait.txt" 2>&1 \
    || { cat "$temp/refait.txt" >&2; echec "$c : paquet non refait, empreinte non comparée ; rien d'autre n'est envoyé"; }
  ici="$(somme "$cible/package/$c-$version.crate")"
  [ "$ici" = "$lue" ] && return 0
  {
    echo "   $c $version sur crates.io : SHA-256 $lue"
    echo "   $c $version refaite ici   : SHA-256 $ici"
    echo "   Les crates déjà parties viennent d'un autre état du code (ou d'un autre auteur)."
    echo "   Soit reprendre depuis le commit qui les a publiées, soit monter la version des quatorze crates."
  } >&2
  echec "$c : le paquet publié n'est pas celui de ce commit ; rien d'autre n'est envoyé"
}
publier() {
  local c=$1 essai=1 rc debut
  dans_index "$c"; rc=$?
  if [ "$rc" -eq 0 ]; then
    meme_paquet "$c"
    echo "== $c $version : déjà publiée, même empreinte, sautée"
    return 0
  fi
  [ "$rc" -eq 1 ] || echec "$c : index de crates.io illisible ; relancer la même commande, depuis le même commit"
  while :; do
    echo "== $c $version : envoi (essai $essai)"
    cargo publish --locked -j "$j" -p "$c" 2>&1 | tee "$temp/envoi.txt"
    rc=${PIPESTATUS[0]}
    [ "$rc" -ne 0 ] || break
    # Un envoi accepté peut finir en erreur (réseau coupé pendant l'attente) : l'index fait foi.
    if dans_index "$c"; then
      meme_paquet "$c"
      echo "   $c : dans l'index malgré l'erreur, même empreinte"
      return 0
    fi
    grep -qiE 'status 429|too many requests' "$temp/envoi.txt" \
      || echec "$c : cargo publish en échec. Cause extérieure (réseau, jeton) : relancer la même commande depuis le même commit. S'il faut changer le code et que des crates sont déjà parties : monter la version des quatorze"
    [ "$essai" -lt "$ESSAIS_REFUS" ] || echec "$c : trop de refus 429 ; relancer la même commande plus tard, depuis le même commit"
    essai=$((essai + 1))
    echo "   crates.io demande d'attendre : reprise dans $ATTENTE_REFUS s"
    sleep "$ATTENTE_REFUS"
  done
  debut=$SECONDS
  until dans_index "$c"; do
    [ $((SECONDS - debut)) -lt "$ATTENTE_INDEX" ] \
      || echec "$c : envoyée, mais absente de l'index après $ATTENTE_INDEX s ; relancer la même commande, depuis le même commit"
    sleep 10
  done
  meme_paquet "$c"
  echo "   $c $version : dans l'index, même empreinte"
}
echo "publication depuis le commit $commit"
for c in "${CRATES[@]}"; do publier "$c"; done
echo "publish-crates --publier : ${#CRATES[@]} crates en $version sur crates.io"
