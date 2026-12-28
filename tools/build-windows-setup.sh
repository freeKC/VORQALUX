#!/usr/bin/env bash
# Installateur Windows de l'application VORQALUX (IND-I2-14), en deux temps pour que l'exécutable
# soit signé entre les deux (la signature se fait à la main, hors de ce script) :
#
#   bash tools/build-windows-setup.sh --exe [--preparation DOSSIER] [-j N]
#       construit vorqalux.exe (cargo, release, hors ligne, -j 2 par défaut) et rassemble dans
#       un dossier de préparation hors du dépôt tout ce que l'installateur embarque :
#       vorqalux.exe, LICENSE.txt, NOTICE.txt, THIRD_PARTY_NOTICES.txt (tools/third_party_notices.py),
#       COPYRIGHT-library.html (avis de la bibliothèque standard de Rust, pris dans la chaîne Rust),
#       vorqalux.ico (icône de l'installateur) et preparation.txt (version, commit).
#       Dossier par défaut : "${CARGO_TARGET_DIR}/windows-setup/preparation-<version>".
#
#   (signer DOSSIER/vorqalux.exe)
#
#   bash tools/build-windows-setup.sh --setup DOSSIER [--sortie DOSSIER]
#       lance ISCC (Inno Setup 6.5 ou plus récent) sur apps/desktop/installer/vorqalux.iss avec
#       ce dossier et écrit vorqalux-<version>-windows-x64-setup.exe (par défaut à côté du
#       dossier de préparation), puis affiche sa taille et son SHA-256. ISCC : variable ISCC,
#       sinon ISCC.exe du PATH, sinon le dossier d'installation standard d'Inno Setup 6.
#
# Version : celle du paquet vorqalux-desktop (cargo metadata), jamais recopiée à la main.
# Aucun accès réseau (cargo --offline). Code de retour : 0 si tout est produit, 1 sinon,
# 64 pour un usage incorrect. Mode d'emploi : apps/desktop/installer/README.md.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
iss="$depot/apps/desktop/installer/vorqalux.iss"
etape="" prep="" sortie="" j=2
while [ $# -gt 0 ]; do
  case "$1" in
    --exe) etape=exe; shift ;;
    --setup) etape=setup; prep="${2:?--setup : dossier de préparation attendu}"; shift 2 ;;
    --preparation) prep="${2:?--preparation : dossier attendu}"; shift 2 ;;
    --sortie) sortie="${2:?--sortie : dossier attendu}"; shift 2 ;;
    -j) j="${2:?-j : nombre attendu}"; shift 2 ;;
    -h|--help) sed -n '2,25p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
[ -n "$etape" ] || { echo "usage : $0 --exe [--preparation DOSSIER] [-j N] | --setup DOSSIER [--sortie DOSSIER]" >&2; exit 64; }

echec() { echo "build-windows-setup : ERREUR : $*" >&2; exit 1; }
natif() { if command -v cygpath > /dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
absolu() { mkdir -p "$1" && (cd "$1" && pwd); }
hors_depot() {
  case "$1/" in "$depot"/*) echec "$2 dans le dépôt ($1) : choisir un dossier hors du dépôt" ;; esac
}
# Fichiers que l'installateur embarque (noms attendus par vorqalux.iss).
FICHIERS=(vorqalux.exe LICENSE.txt NOTICE.txt THIRD_PARTY_NOTICES.txt COPYRIGHT-library.html vorqalux.ico preparation.txt)

cd "$depot" || exit 1
# shellcheck disable=SC1091
source tools/env.sh > /dev/null 2>&1 || true
command -v cargo > /dev/null 2>&1 || echec "cargo introuvable (source tools/env.sh)"
command -v python > /dev/null 2>&1 || echec "python introuvable"

# Version du paquet vorqalux-desktop, lue dans le manifeste (champ propre au paquet depuis 0.3.1).
version_paquet() {
  cargo metadata --no-deps --offline --format-version 1 2> /dev/null | python -I -c 'import json,sys
p=[p for p in json.load(sys.stdin)["packages"] if p["name"]=="vorqalux-desktop"]
print(p[0]["version"] if p else "")'
}
version="$(version_paquet)"
[ -n "$version" ] || echec "version du paquet vorqalux-desktop illisible (cargo metadata)"
# Nom de fichier en ASCII minuscule : version x.y.z, suffixe de préversion facultatif.
printf '%s' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9a-z.]+)?$' \
  || echec "version « $version » hors du format x.y.z[-préversion en minuscules]"
version_num="${version%%-*}"

if [ "$etape" = exe ]; then
  cible="${CARGO_TARGET_DIR:-$depot/target}"
  cible="${cible%/}"
  [ -n "$prep" ] || prep="$cible/windows-setup/preparation-$version"
  prep="$(absolu "$prep")" || echec "dossier de préparation impossible à créer : $prep"
  hors_depot "$prep" "dossier de préparation"
  # Seuls les fichiers d'une préparation précédente sont remplacés ; rien d'autre n'est effacé.
  for f in "${FICHIERS[@]}"; do rm -f "$prep/$f"; done
  rm -rf "$prep/.notices"
  [ -z "$(ls -A "$prep")" ] || echec "dossier de préparation non vide ($prep) : choisir un dossier vide"

  commit="$(git -C "$depot" rev-parse --short=7 HEAD 2> /dev/null)" || echec "commit git illisible"
  if [ -n "$(git -C "$depot" status --porcelain --untracked-files=no 2> /dev/null)" ]; then
    echo "build-windows-setup : ATTENTION : fichiers suivis modifiés, commit noté $commit-dirty" >&2
    commit="$commit-dirty"
  fi

  # Les messages de panique gardent le chemin des sources : remplacé, pour que l'exécutable
  # publié ne décrive pas l'arborescence du poste de construction.
  sep=$'\x1f'
  drapeaux="--remap-path-prefix=$(natif "$depot")=."
  [ -z "${CARGO_HOME:-}" ] || drapeaux="$drapeaux${sep}--remap-path-prefix=$(natif "$CARGO_HOME")=cargo"
  [ -z "${RUSTUP_HOME:-}" ] || drapeaux="$drapeaux${sep}--remap-path-prefix=$(natif "$RUSTUP_HOME")=rustup"
  echo "build-windows-setup : construction de vorqalux.exe $version (commit $commit, -j $j)"
  VORQALUX_GIT_COMMIT="$commit" CARGO_TARGET_DIR="$cible" CARGO_ENCODED_RUSTFLAGS="$drapeaux" \
    cargo build --release --offline --locked -p vorqalux-desktop --bin vorqalux -j "$j" \
    || echec "cargo build en échec"
  exe="$cible/release/vorqalux.exe"
  [ -f "$exe" ] || echec "exécutable absent après la construction : $exe"

  # Aucun chemin du poste dans l'exécutable (dépôt, outillage Rust, profil utilisateur).
  python -I -B -c 'import sys
d=open(sys.argv[1],"rb").read().lower()
bad=[]
for p in sys.argv[2:]:
    if not p: continue
    for v in {p, p.replace("\\","/")}:
        if len(v) > 3 and v.lower().encode("utf-8") in d: bad.append(v)
for b in sorted(set(bad)): print("build-windows-setup : chemin du poste dans l exécutable :", b, file=sys.stderr)
sys.exit(1 if bad else 0)' "$exe" "$(natif "$depot")" "$(natif "${CARGO_HOME:-}")" \
    "$(natif "${RUSTUP_HOME:-}")" "${USERPROFILE:-}" || echec "chemin du poste dans $exe"

  # Deux dispositions du dossier de construction selon la version de cargo :
  # build/vorqalux-desktop-<empreinte>/out et build/vorqalux-desktop/<empreinte>/out.
  ico="$(ls -t "$cible"/release/build/vorqalux-desktop-*/out/vorqalux.ico \
    "$cible"/release/build/vorqalux-desktop/*/out/vorqalux.ico 2> /dev/null | head -n 1)"
  [ -n "$ico" ] && [ -f "$ico" ] || echec "icône vorqalux.ico absente (apps/desktop/build.rs) sous $cible/release/build"

  cp "$exe" "$prep/vorqalux.exe" || echec "copie de l'exécutable"
  cp "$ico" "$prep/vorqalux.ico" || echec "copie de l'icône"
  cp apps/desktop/installer/LICENSE.txt apps/desktop/installer/NOTICE.txt "$prep/" || echec "copie de la licence"
  # Avis des composants tiers régénérés sur le Cargo.lock courant (produit vorqalux-tx de l'outil :
  # paquet vorqalux-desktop, binaire vorqalux.exe), écrits hors du dépôt.
  python -I -X utf8 tools/third_party_notices.py --sortie "$prep/.notices" > "$prep/.notices.log" 2>&1 \
    || { cat "$prep/.notices.log" >&2; echec "tools/third_party_notices.py en échec"; }
  cp "$prep/.notices/THIRD_PARTY_NOTICES_vorqalux-tx.txt" "$prep/THIRD_PARTY_NOTICES.txt" \
    || echec "avis des composants tiers absents"
  rm -rf "$prep/.notices" "$prep/.notices.log"
  # Avis de la bibliothèque standard de Rust, liée à l'exécutable : fichier de la chaîne qui l'a construit
  # (les avis ci-dessus disent de le joindre ; absent des installateurs jusqu'à la 0.3.3).
  avis_std="$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html"
  [ -s "$avis_std" ] || echec "COPYRIGHT-library.html absent de la chaîne Rust : $avis_std"
  cp "$avis_std" "$prep/COPYRIGHT-library.html" || echec "copie de COPYRIGHT-library.html"
  {
    echo "version=$version"
    echo "version_num=$version_num"
    echo "commit=$commit"
    echo "exe_sha256_avant_signature=$(sha256sum "$prep/vorqalux.exe" | cut -d' ' -f1)"
  } > "$prep/preparation.txt"
  # Avira met parfois en quarantaine un exécutable fraîchement copié : contrôle après coup.
  for f in "${FICHIERS[@]}"; do
    [ -s "$prep/$f" ] || echec "$f absent du dossier de préparation (antivirus ?) : changer de dossier par --preparation"
  done
  echo
  echo "Dossier de préparation : $prep"
  for f in "${FICHIERS[@]}"; do
    printf '  %-26s %10s octets\n' "$f" "$(wc -c < "$prep/$f" | tr -d ' ')"
  done
  echo
  echo "Étape suivante : signer $prep/vorqalux.exe, puis"
  echo "  bash tools/build-windows-setup.sh --setup \"$prep\""
  exit 0
fi

# --setup
[ -d "$prep" ] || echec "dossier de préparation introuvable : $prep"
prep="$(absolu "$prep")"
for f in "${FICHIERS[@]}"; do
  [ -s "$prep/$f" ] || echec "$f manquant dans $prep (relancer --exe ; antivirus ?)"
done
[ -f "$iss" ] || echec "script Inno Setup introuvable : $iss"
v_prep="$(sed -n 's/^version=//p' "$prep/preparation.txt" | tr -d '\r')"
[ "$v_prep" = "$version" ] \
  || echec "dossier préparé pour la version « $v_prep », dépôt en « $version » : relancer --exe"

# Signature Authenticode présente ? (répertoire de sécurité de l'en-tête PE non vide)
signe="$(python -I -B -c 'import struct,sys
d=open(sys.argv[1],"rb").read()
pe=struct.unpack_from("<I",d,0x3c)[0]
magic=struct.unpack_from("<H",d,pe+24)[0]
dd=pe+24+(112 if magic==0x20b else 96)
off,size=struct.unpack_from("<II",d,dd+4*8)
print("oui" if off and size else "non")' "$prep/vorqalux.exe")" || echec "en-tête PE illisible : $prep/vorqalux.exe"
[ "$signe" = oui ] || echo "build-windows-setup : ATTENTION : vorqalux.exe n'est PAS signé (installateur d'essai)" >&2

if [ -n "${ISCC:-}" ]; then
  iscc="$ISCC"
elif command -v ISCC.exe > /dev/null 2>&1; then
  iscc="$(command -v ISCC.exe)"
else
  iscc=""
  for racine in "$(printenv 'ProgramFiles(x86)' || true)" "${ProgramFiles:-}"; do
    [ -n "$racine" ] || continue
    c="$(cygpath -u "$racine" 2> /dev/null || printf '%s' "$racine")/Inno Setup 6/ISCC.exe"
    if [ -f "$c" ]; then iscc="$c"; break; fi
  done
fi
[ -n "$iscc" ] && [ -f "$iscc" ] || echec "ISCC.exe (Inno Setup 6) introuvable : l'installer ou donner son chemin par ISCC=..."

[ -n "$sortie" ] || sortie="$(dirname "$prep")"
sortie="$(absolu "$sortie")" || echec "dossier de sortie impossible à créer : $sortie"
hors_depot "$sortie" "dossier de sortie"
nom="vorqalux-$version-windows-x64-setup.exe"
rm -f "$sortie/$nom"
echo "build-windows-setup : $iscc"
# Sans conversion de chemins de Git Bash : /D... et /Q sont des options d'ISCC, pas des chemins.
MSYS2_ARG_CONV_EXCL='*' "$iscc" /Q \
  "/DAppVersion=$version" "/DAppVersionNum=$version_num" \
  "/DStagingDir=$(natif "$prep")" "/DOutputDir=$(natif "$sortie")" "$(natif "$iss")" \
  || echec "ISCC en échec"
setup="$sortie/$nom"
[ -s "$setup" ] || echec "installateur absent après ISCC (antivirus ?) : $setup"
echo
echo "Installateur : $setup"
echo "  taille  : $(wc -c < "$setup" | tr -d ' ') octets"
echo "  SHA-256 : $(sha256sum "$setup" | cut -d' ' -f1)"
echo "  exécutable signé : $signe"
echo "Étape suivante : signer l'installateur, puis recalculer son SHA-256."
