#!/usr/bin/env bash
# Paquet macOS de l'application VORQALUX (IND-I2-48). La signature et la notarisation se font ailleurs,
# hors de ce script. À lancer sur un Mac, dans cet ordre :
#
#   app [--sortie DOSSIER] [-j N]
#       construit vorqalux (cargo, release, hors ligne, -j 2 par défaut) pour Intel et pour Apple
#       Silicon, en fait un binaire universel, assemble VORQALUX.app NON SIGNÉE et l'archive dans
#       VORQALUX-<version>-macos-app-non-signee.tar (droits gardés, aucun nom de compte).
#   essai CHEMIN/VORQALUX.app [--sortie DOSSIER]
#       image d'essai VORQALUX-<version>-macos-essai.dmg : application non signée ou signée ad hoc.
#   dmg CHEMIN/VORQALUX.app [--sortie DOSSIER]
#       image à publier VORQALUX-<version>-macos.dmg. Exige, sur les deux moitiés, une signature
#       « Developer ID Application » horodatée avec exécution renforcée, et un ticket agrafé.
#   controle CHEMIN/VORQALUX-<version>-macos.dmg
#       en dernier, sur l'image signée, notarisée et agrafée : la fait juger par macOS, elle et son
#       application, avec l'attribut des fichiers téléchargés, puis écrit son SHA-256.
#
# Dossier de sortie par défaut : "${CARGO_TARGET_DIR:-target}/macos-paquet". Version : celle de
# apps/desktop/Cargo.toml. Aucun accès réseau demandé, aucune fenêtre. SDK : SDKROOT s'il est donné,
# sinon celui de macOS 11.1 des outils en ligne de commande d'Apple, sinon celui de xcrun.
# Code de retour : 0 si tout est produit, 1 sinon, 64 pour un usage incorrect.
# Mode d'emploi : apps/desktop/macos/README.md.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
macos="$depot/apps/desktop/macos"
nom=VORQALUX
# Version de macOS la plus ancienne annoncée par chaque moitié du binaire. 10.15 : la plus ancienne
# essayée ; 11.0 : la première qui existe sur Apple Silicon.
MIN_INTEL=10.15
MIN_ARM=11.0
usage() {
  echo "usage : $0 app [--sortie DOSSIER] [-j N] | essai APP [--sortie DOSSIER] |" \
    "dmg APP [--sortie DOSSIER] | controle IMAGE" >&2
  exit 64
}
echec() { echo "build-macos-app : ERREUR : $*" >&2; exit 1; }

etape="${1:-}"
[ $# -eq 0 ] || shift
objet="" sortie="" j=2
case "$etape" in
  app) ;;
  essai|dmg|controle) objet="${1:-}"; [ -n "$objet" ] || usage; shift ;;
  -h|--help) sed -n '2,/^set /p' "${BASH_SOURCE[0]}" | sed -n 's/^# \{0,1\}//p'; exit 0 ;;
  *) usage ;;
esac
while [ $# -gt 0 ]; do
  case "$1" in
    --sortie) [ $# -ge 2 ] && [ "$etape" != controle ] || usage; sortie="$2"; shift 2 ;;
    -j) [ $# -ge 2 ] && [ "$etape" = app ] || usage; j="$2"; shift 2 ;;
    *) usage ;;
  esac
done
[ "$(uname -s)" = Darwin ] || echec "à lancer sur un Mac"

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$depot/apps/desktop/Cargo.toml" | head -n 1)"
printf '%s' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' \
  || echec "version « $version » de apps/desktop/Cargo.toml hors du format x.y.z"
cible="${CARGO_TARGET_DIR:-$depot/target}"
[ "$etape" != controle ] || sortie="$(dirname "$objet")"
[ -n "$sortie" ] || sortie="$cible/macos-paquet"
mkdir -p "$sortie" && sortie="$(cd "$sortie" && pwd)" || echec "dossier de sortie impossible à créer : $sortie"
umask 022
travail="$(mktemp -d "$sortie/.travail.XXXXXX")" || echec "dossier de travail impossible à créer"
monte=""
demonter() {
  [ -n "$monte" ] || return 0
  hdiutil detach -quiet "$monte" || hdiutil detach -quiet -force "$monte" || return 1
  monte=""
}
# Une image encore montée n'est jamais effacée avec le dossier de travail : il est alors laissé.
nettoyer() { if demonter; then rm -rf "$travail"; else echo "image restée montée : $monte" >&2; fi; }
trap nettoyer EXIT
trap 'exit 1' INT TERM HUP

cle() { plutil -extract "$2" xml1 -o - "$1/Contents/Info.plist" | sed -n 's|^<string>\(.*\)</string>$|\1|p'; }
empreinte() { shasum -a 256 "$1" | cut -d' ' -f1; }

# Contrôle commun : le paquet a ses fichiers et ses droits, et le binaire annonce ce qu'il doit.
controler_app() {
  local a="$1" exe="$1/Contents/MacOS/vorqalux" f v
  for f in Info.plist PkgInfo MacOS/vorqalux Resources/$nom.icns Resources/LICENSE.txt \
           Resources/NOTICE.txt Resources/THIRD_PARTY_NOTICES.txt Resources/COPYRIGHT-library.html; do
    [ -s "$a/Contents/$f" ] || echec "Contents/$f absent de $a"
  done
  [ -x "$exe" ] || echec "exécutable sans droit d'exécution : l'application est passée par un système de
  fichiers qui ne le garde pas ; la reprendre depuis l'archive et la signer de nouveau"
  plutil -lint -s "$a/Contents/Info.plist" || echec "Info.plist refusé par plutil"
  [ "$(cle "$a" CFBundleIdentifier)" = com.vorqalux.app ] || echec "identifiant inattendu dans Info.plist"
  v="$(cle "$a" CFBundleShortVersionString)"
  [ "$v" = "$version" ] || echec "application en version « $v », dépôt en « $version »"
  lipo "$exe" -verify_arch x86_64 arm64 || echec "binaire non universel : $(lipo -info "$exe")"
  version_min "$exe" x86_64 "$MIN_INTEL"
  version_min "$exe" arm64 "$MIN_ARM"
}
# Version minimale annoncée par une moitié (LC_BUILD_VERSION : minos ; LC_VERSION_MIN_MACOSX : version).
version_min() {
  local vu
  vu="$(otool -arch "$2" -l "$1" | awk '/LC_BUILD_VERSION/{c="minos"} /LC_VERSION_MIN_MACOSX/{c="version"} c!="" && $1==c {print $2; exit}')"
  [ "$vu" = "$3" ] || echec "$2 annonce macOS « $vu » au lieu de $3"
}

# Signature de l'application, lue sur CHAQUE moitié (sans architecture, codesign ne décrit que celle
# de la machine). Pose `signature` : absente, adhoc ou developer-id. Une signature fausse, sans
# exécution renforcée, ou différente d'une moitié à l'autre est toujours refusée.
signature=""
lire_signature() {
  local a="$1" arch detail vue
  if [ ! -d "$a/Contents/_CodeSignature" ]; then signature=absente; return; fi
  codesign --verify --deep --strict --all-architectures "$a" || echec "signature de l'application refusée"
  for arch in x86_64 arm64; do
    detail="$(codesign -d --verbose=2 --architecture "$arch" "$a" 2>&1)" || echec "signature $arch illisible"
    printf '%s\n' "$detail" | grep -Eq '^CodeDirectory .*flags=0x[0-9a-f]*\([^)]*runtime' \
      || echec "moitié $arch signée sans exécution renforcée : la notarisation la refuserait"
    if printf '%s\n' "$detail" | grep -q '^Signature=adhoc'; then vue=adhoc
    elif printf '%s\n' "$detail" | grep -q '^Authority=Developer ID Application:' \
      && printf '%s\n' "$detail" | grep -q '^Timestamp='; then vue=developer-id
    else echec "moitié $arch signée sans « Developer ID Application » horodaté"; fi
    [ -z "$signature" ] || [ "$signature" = "$vue" ] || echec "les deux moitiés n'ont pas la même signature"
    signature="$vue"
    printf '%s\n' "$detail" | grep -E '^(Authority|TeamIdentifier|Timestamp|Signature=adhoc|CodeDirectory)' \
      | sed "s/^/  $arch : /"
  done
}

if [ "$etape" = app ]; then
  cd "$depot" || exit 1
  command -v cargo > /dev/null 2>&1 || echec "cargo introuvable"
  [ ! -e "$sortie/$nom.app/Contents/_CodeSignature" ] \
    || echec "$sortie/$nom.app est signée : la déplacer, ou choisir un autre dossier par --sortie"
  if [ -z "${SDKROOT:-}" ]; then
    SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX11.1.sdk
    [ -d "$SDKROOT" ] || SDKROOT="$(xcrun --sdk macosx --show-sdk-path)" || echec "aucun SDK de macOS"
  fi
  export SDKROOT
  sdk="$(plutil -extract Version xml1 -o - "$SDKROOT/SDKSettings.plist" | sed -n 's|^<string>\(.*\)</string>$|\1|p')"
  [ -n "$sdk" ] || sdk="$(xcrun --sdk "$SDKROOT" --show-sdk-version)"
  [ "${sdk%%.*}" -ge 11 ] 2> /dev/null || echec "SDK « $sdk » ($SDKROOT) : il en faut un de macOS 11 ou plus récent"
  commit="$(git rev-parse --short=7 HEAD 2> /dev/null)" || echec "commit git illisible"
  # Le commit est inscrit dans l'exécutable : un paquet ne se fabrique que d'un arbre commité.
  [ -z "$(git status --porcelain --untracked-files=no)" ] || echec "fichiers suivis modifiés : commiter d'abord"

  # Avis des composants tiers : le fichier du dépôt, engendré par tools/third_party_notices.py (qui
  # demande Python 3.11, absent de certains Mac). Refusé s'il n'est pas celui du Cargo.lock, de la
  # version et de la chaîne Rust d'ici.
  avis=research/reports/data/notices_tierces/THIRD_PARTY_NOTICES_vorqalux-macos.txt
  relancer="relancer tools/third_party_notices.py"
  grep -qx "Cargo.lock (SHA-256) : $(empreinte Cargo.lock)" "$avis" \
    || echec "$avis ne correspond pas au Cargo.lock courant : $relancer"
  grep -q "^Paquet : vorqalux-desktop $version ; cibles : x86_64-apple-darwin, aarch64-apple-darwin$" "$avis" \
    || echec "$avis n'est pas celui de la version $version : $relancer"
  rust="$(rustc -vV | sed -n 's/^release: //p')"
  grep -qF "chaîne rustc $rust." "$avis" || echec "$avis cite une autre chaîne Rust que $rust : $relancer"
  # Notices de la bibliothèque standard de Rust, liée à l'exécutable : le fichier de la chaîne qui
  # construit, celui dont les avis citent l'empreinte.
  avis_std="$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html"
  [ -s "$avis_std" ] || echec "notices de la bibliothèque standard de Rust absentes de la chaîne : $avis_std"
  grep -qF "COPYRIGHT-library.html (SHA-256 $(empreinte "$avis_std")," "$avis" \
    || echec "$avis cite un autre COPYRIGHT-library.html que celui de la chaîne : $relancer"

  # Les messages de panique gardent le chemin des sources : remplacé, pour que l'exécutable publié ne
  # décrive pas la machine de construction. -S : l'éditeur de liens n'écrit pas la carte de
  # débogage, qui nomme les fichiers objets de cette machine (l'exécutable n'est pas modifié après).
  sep=$'\x1f'
  drapeaux="--remap-path-prefix=$depot=."
  drapeaux="$drapeaux${sep}--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
  drapeaux="$drapeaux${sep}--remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=rustup"
  drapeaux="$drapeaux${sep}-Clink-arg=-Wl,-S"
  construire() { # construire CIBLE VERSION_MINIMALE
    echo "build-macos-app : construction de vorqalux $version pour $1 (macOS $2, SDK $sdk, commit $commit, -j $j)"
    MACOSX_DEPLOYMENT_TARGET="$2" VORQALUX_GIT_COMMIT="$commit" CARGO_TARGET_DIR="$cible" \
      CARGO_ENCODED_RUSTFLAGS="$drapeaux" cargo build --release --offline --locked \
      -p vorqalux-desktop --bin vorqalux --target "$1" -j "$j" || echec "cargo build en échec ($1)"
  }
  construire x86_64-apple-darwin "$MIN_INTEL"
  construire aarch64-apple-darwin "$MIN_ARM"

  a="$travail/$nom.app"
  mkdir -p "$a/Contents/MacOS" "$a/Contents/Resources" || echec "arborescence de l'application"
  lipo -create "$cible/x86_64-apple-darwin/release/vorqalux" \
    "$cible/aarch64-apple-darwin/release/vorqalux" -output "$a/Contents/MacOS/vorqalux" || echec "lipo"
  if LC_ALL=C grep -aqF -e "$depot" -e "$HOME" "$a/Contents/MacOS/vorqalux"; then
    echec "chemin de la machine de construction dans l'exécutable"
  fi

  sed -e "s/@VERSION@/$version/g" -e "s/@MACOS_MIN@/$MIN_INTEL/g" -e '/^<!-- Modèle/,/-->$/d' \
    "$macos/Info.plist" > "$a/Contents/Info.plist" || echec "Info.plist"
  ! grep -q '@' "$a/Contents/Info.plist" || echec "champ non rempli dans Info.plist"
  printf 'APPL????' > "$a/Contents/PkgInfo" || echec "PkgInfo"

  # Icône : le « V » du kit (512 x 512), réduit par sips. Pas d'image de 1024 pixels : le kit n'en a
  # pas, et agrandir celle de 512 n'apporterait rien ; macOS le fait lui-même.
  icones="$travail/$nom.iconset"
  mkdir "$icones" || echec "dossier des icônes"
  for n in 16 32 128 256 512; do
    sips -z $n $n assets/brand/app-icon-dark.png --out "$icones/icon_${n}x${n}.png" > /dev/null || echec "sips"
    [ $n = 512 ] || sips -z $((2 * n)) $((2 * n)) assets/brand/app-icon-dark.png \
      --out "$icones/icon_${n}x${n}@2x.png" > /dev/null || echec "sips"
  done
  iconutil -c icns "$icones" -o "$a/Contents/Resources/$nom.icns" || echec "iconutil"

  cp apps/desktop/installer/LICENSE.txt apps/desktop/installer/NOTICE.txt "$a/Contents/Resources/" \
    || echec "copie de la licence"
  cp "$avis" "$a/Contents/Resources/THIRD_PARTY_NOTICES.txt" \
    && cp "$avis_std" "$a/Contents/Resources/COPYRIGHT-library.html" || echec "copie des avis"
  find "$a" -type d -exec chmod 755 {} + && find "$a" -type f -exec chmod 644 {} + \
    && chmod 755 "$a/Contents/MacOS/vorqalux" || echec "droits des fichiers"
  xattr -cr "$a" || echec "attributs étendus"
  controler_app "$a"

  archive="$sortie/$nom-$version-macos-app-non-signee.tar"
  # Sans les fichiers « ._ » d'Apple ni le nom du compte de construction.
  COPYFILE_DISABLE=1 tar --format ustar --uid 0 --gid 0 --uname root --gname wheel \
    -cf "$archive" -C "$travail" "$nom.app" || echec "tar"
  rm -rf "${sortie:?}/$nom.app" && mv "$a" "$sortie/$nom.app" || echec "mise en place de l'application"
  echo
  echo "Application NON SIGNÉE : $sortie/$nom.app"
  (cd "$sortie/$nom.app" && find . -type f | sort | while read -r f; do
    printf '  %-46s %10s octets\n' "$f" "$(stat -f %z "$f")"; done)
  echo "  exécutable : SHA-256 $(empreinte "$sortie/$nom.app/Contents/MacOS/vorqalux"), commit $commit, SDK $sdk"
  echo "Archive : $archive"
  echo "  SHA-256 : $(empreinte "$archive")"
  echo "Étape suivante : signer, notariser et agrafer l'application (apps/desktop/macos/README.md), puis"
  echo "  bash tools/build-macos-app.sh dmg CHEMIN/$nom.app"
  exit 0
fi

# Monte l'image $1, en lecture seule et sans Finder, sous le dossier de travail.
monter() {
  local point="$travail/volume"
  mkdir -p "$point" || echec "point de montage"
  monte="$point"
  hdiutil attach -quiet -nobrowse -readonly -noautoopen -mountpoint "$point" "$1" \
    || { monte=""; echec "hdiutil attach"; }
}

if [ "$etape" = controle ]; then
  [ "$(basename "$objet")" = "$nom-$version-macos.dmg" ] || echec "image à publier attendue : $nom-$version-macos.dmg"
  [ -s "$objet" ] || echec "image introuvable : $objet"
  dmg="$sortie/$(basename "$objet")"
  rm -f "$dmg.sha256"
  hdiutil verify -quiet "$dmg" || echec "hdiutil verify"
  codesign --verify --strict "$dmg" || echec "signature de l'image absente ou refusée"
  codesign -d --verbose=2 "$dmg" 2>&1 | grep -E '^(Authority=Developer ID Application:|Timestamp=)' | sort -u | grep -c . \
    | grep -qx 2 || echec "image signée sans « Developer ID Application » horodaté"

  # Copies portant l'attribut que pose un navigateur : macOS les juge comme des fichiers téléchargés.
  # Rien n'est lancé. Preuve et limites : apps/desktop/macos/README.md.
  marque="0081;$(printf %x "$(date +%s)");Safari;$(uuidgen)"
  cp "$dmg" "$travail/telechargee.dmg" && xattr -w com.apple.quarantine "$marque" "$travail/telechargee.dmg" \
    || echec "copie de l'image"
  juger() { # juger QUOI ARGUMENTS_DE_SPCTL...
    local quoi="$1" avis_mac; shift
    avis_mac="$(spctl --assess --verbose=2 "$@" 2>&1)" || { printf '%s\n' "$avis_mac" >&2; echec "$quoi refusée par macOS"; }
    printf '%s\n' "$avis_mac" | grep -q 'source=Notarized Developer ID' \
      || { printf '%s\n' "$avis_mac" >&2; echec "$quoi acceptée, mais pas comme notarisée"; }
    echo "$quoi : acceptée, Notarized Developer ID"
  }
  juger "image" --type open --context context:primary-signature "$travail/telechargee.dmg"
  monter "$dmg"
  ditto "$monte/$nom.app" "$travail/$nom.app" || echec "copie de l'application"
  demonter || echec "hdiutil detach"
  controler_app "$travail/$nom.app"
  lire_signature "$travail/$nom.app"
  [ "$signature" = developer-id ] || echec "application de l'image : signature $signature"
  [ -s "$travail/$nom.app/Contents/CodeResources" ] || echec "application de l'image sans ticket agrafé"
  xattr -wr com.apple.quarantine "$marque" "$travail/$nom.app" || echec "attribut de l'application"
  juger "application" --type execute "$travail/$nom.app"

  (cd "$sortie" && shasum -a 256 "$(basename "$dmg")" > "$(basename "$dmg").sha256") || echec "empreinte"
  echo
  echo "Image à publier : $dmg"
  echo "  taille  : $(stat -f %z "$dmg") octets"
  echo "  SHA-256 : $(empreinte "$dmg") (écrit dans $(basename "$dmg").sha256)"
  echo "Ne plus la modifier : toute signature ou tout agrafage ultérieur change cette empreinte."
  exit 0
fi

# essai et dmg
[ -d "$objet" ] || echec "application introuvable : $objet"
[ "$(basename "$objet")" = "$nom.app" ] || echec "l'application doit s'appeler $nom.app : $objet"
image="$travail/image"
a="$image/$nom.app"
mkdir "$image" && ditto "$objet" "$a" && xattr -cr "$a" || echec "copie de l'application"
controler_app "$a"
lire_signature "$a"
if [ "$etape" = dmg ]; then
  [ "$signature" = developer-id ] || echec "signature $signature : image à publier refusée (étape essai pour un essai)"
  [ -s "$a/Contents/CodeResources" ] || echec "aucun ticket de notarisation agrafé à l'application"
  dmg="$sortie/$nom-$version-macos.dmg"
else
  [ "$signature" != developer-id ] || echec "application signée pour la publication : employer l'étape dmg"
  dmg="$sortie/$nom-$version-macos-essai.dmg"
fi

ln -s /Applications "$image/Applications" || echec "lien vers /Applications"
rm -f "$dmg" "$dmg.sha256" || echec "image précédente impossible à remplacer"
hdiutil create -quiet -volname "$nom" -srcfolder "$image" -fs HFS+ -format UDZO \
  -imagekey zlib-level=9 -nospotlight "$dmg" || echec "hdiutil create"
hdiutil verify -quiet "$dmg" || echec "hdiutil verify"

# Relecture : même contenu que l'application donnée, sans ouvrir le Finder.
monter "$dmg"
diff -r "$a" "$monte/$nom.app" && [ "$(readlink "$monte/Applications")" = /Applications ] \
  && [ -x "$monte/$nom.app/Contents/MacOS/vorqalux" ]
relu=$?
demonter || echec "hdiutil detach"
[ $relu -eq 0 ] || echec "l'image relue diffère de l'application"
echo
echo "Image : $dmg"
echo "  taille  : $(stat -f %z "$dmg") octets"
echo "  signature de l'application : $signature"
if [ "$etape" = dmg ]; then
  echo "Étape suivante : signer l'image, la faire notariser et agrafer, puis"
  echo "  bash tools/build-macos-app.sh controle CHEMIN/$(basename "$dmg")"
else
  echo "  SHA-256 : $(empreinte "$dmg")"
  echo "Image D'ESSAI : ne pas publier."
fi
