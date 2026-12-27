#!/usr/bin/env bash
# Paquets Linux de l'application VORQALUX (IND-I2-45) : vorqalux_<version>_amd64.deb et
# vorqalux-<version>-linux-x86_64.tar.gz, avec leurs empreintes (SHA256SUMS).
#
#   bash tools/build-linux-packages.sh [--travail DOSSIER] [--sortie DOSSIER] [-j N] [--modifie]
#
# À lancer sur une machine Linux x86_64 qui a podman (sans droits) et l'outillage Rust. Rien n'y est
# installé : tout se fait dans deux conteneurs, dont les images sont désignées par leur empreinte et les
# paquets Debian pris dans l'archive datée de ces images (snapshot.debian.org).
#
#   1. Debian 11 (glibc 2.31) : construction de l'exécutable (cargo, release, hors ligne), sans réseau ;
#      relevé de la glibc exigée et des bibliothèques liées ou chargées à l'exécution : une bibliothèque
#      que la liste BIBLIOTHEQUES ne connaît pas arrête le script.
#   2. Debian 13 : icônes, notices des composants tiers (Python 3.11 exigé, absent de Debian 11),
#      paquet .deb, archive, puis desktop-file-validate et lintian, sans réseau.
#
#   --travail  construction et fichiers intermédiaires (par défaut
#              "${CARGO_TARGET_DIR:-<dépôt>/target}/linux-packages") ; gardé d'une fois sur l'autre.
#   --sortie   livrables (par défaut <travail>/livrables) : les trois fichiers n'y arrivent qu'ensemble,
#              une fois tous les contrôles passés.
#   --modifie  accepte un dépôt modifié, pour un essai : le commit est alors noté « -dirty ».
#   PODMAN     commande podman, options comprises (par défaut « podman »), par exemple
#              PODMAN="podman --root /ailleurs/stockage --runroot /ailleurs/run".
#   RESEAU     mode réseau pour fabriquer les images (par défaut celui de podman), par exemple
#              RESEAU=slirp4netns.
#
# Version : celle du paquet vorqalux-desktop (cargo metadata), jamais recopiée à la main. Seule la
# fabrication des images emploie le réseau ; les crates doivent déjà être dans CARGO_HOME (sinon
# `cargo fetch --locked`). Rust : la version RUST ci-dessous, exigée. Dates prises au commit, pour que
# deux fabrications se comparent ; que les livrables soient alors identiques n'est pas encore vérifié.
# Les symboles retirés de l'exécutable restent dans <travail>/exe/vorqalux.debug : à garder avec chaque
# version publiée, une trace de plantage est illisible sans eux.
# Code de retour : 0 si tout est produit, 1 sinon, 64 pour un usage incorrect.
set -Eeuo pipefail

# Images de base : version amd64, désignée par son empreinte.
BASE_CONSTRUCTION="docker.io/library/debian:11-slim@sha256:70509c95d1857a3704c0a5d92ee2e0adac95f612a9386889d70760bfd7c1ebba"
BASE_PAQUETS="docker.io/library/debian:13-slim@sha256:110eb7328fd5fe79e6ffe98b9049db1d444f645f6978f5b3575aefdf998d4dea"
# Version de Rust, celle des autres constructions du projet.
RUST=1.100.1
# glibc de la première : l'exécutable ne doit rien demander de plus récent.
GLIBC_MAX=2.31
CIBLE=x86_64-unknown-linux-gnu

# Bibliothèques chargées à l'exécution (dlopen) : nom cherché dans l'exécutable, paquet Debian (même nom
# sous Ubuntu), qui la charge. Établi en lisant les sources des crates, contrôlé sur l'exécutable. Limite :
# un nom court peut être rangé par morceaux dans le code (libvulkan.so.1) ; une bibliothèque nouvelle
# chargée ainsi échapperait à ce contrôle. À recouper par LD_DEBUG=libs, fenêtre ouverte.
BIBLIOTHEQUES=(
  "libvulkan.so.1        libvulkan1         ash (wgpu)"
  "libX11.so.6           libx11-6           x11-dl (winit)"
  "libX11-xcb.so.1       libx11-xcb1        x11-dl (winit)"
  "libXcursor.so.1       libxcursor1        x11-dl (winit)"
  "libXi.so.6            libxi6             x11-dl (winit)"
  "libxcb.so.1           libxcb1            x11rb (winit)"
  "libxkbcommon.so.0     libxkbcommon0      xkbcommon-dl (winit)"
  "libxkbcommon-x11.so.0 libxkbcommon-x11-0 xkbcommon-dl (winit)"
  "libdbus-1.so.3        libdbus-1-3        rfd (portail du bureau)"
)
# Noms présents dans l'exécutable et sans dépendance à déclarer :
#   librenderdoc.so : outil de mise au point graphique, cherché par wgpu, employé seulement s'il est là ;
#   lib<nom>.so sans numéro : second essai des crates ci-dessus, même bibliothèque.
SANS_PAQUET="librenderdoc.so"
# Nom rangé par morceaux dans le code : cherché par ses 8 derniers caractères.
EN_MORCEAUX="libvulkan.so.1"

# Composants dont l'archive n'a pas le texte d'Apache-2.0, leur licence : il est reproduit dans le même
# fichier de notices pour d'autres composants. Tout autre « TEXTE MANQUANT » arrête la fabrication.
TEXTES_ADMIS="ecolor egui egui-wgpu egui-winit emath epaint epaint_default_fonts profiling"

echec() { echo "build-linux-packages : ERREUR : $*" >&2; exit 1; }
dire() { echo "build-linux-packages : $*"; }
trap 'echo "build-linux-packages : ERREUR : ligne $LINENO" >&2' ERR
# Aucun des fichiers ou dossiers donnés ne contient le motif ; une lecture impossible est un échec.
sans() { # motif (texte exact), fichiers ou dossiers
  local n=0
  grep -rqaF -- "$@" || n=$?
  [ "$n" = 1 ]
}

# ---------------------------------------------------------------------------------------------------
# Étape 1, dans le conteneur Debian 11 : /depot, /cargo et /chaine (Rust) en lecture seule, /travail.
construire() {
  export CARGO_HOME=/cargo CARGO_TARGET_DIR=/travail/cible HOME=/tmp
  export PATH="/chaine/bin:$PATH"
  cd /depot || exit 1
  # Chemins du conteneur retirés des messages de panique, comme pour Windows.
  local sep=$'\x1f' d
  d="--remap-path-prefix=/depot=.${sep}--remap-path-prefix=/cargo=cargo${sep}--remap-path-prefix=/chaine=rustup"
  cargo --version; rustc --version; gcc --version | sed -n 1p; ldd --version | sed -n 1p
  CARGO_ENCODED_RUSTFLAGS="$d" cargo build --release --offline --locked --target "$CIBLE" \
    -p vorqalux-desktop --bin vorqalux -j "$TACHES" || echec "cargo build en échec"
  local brut="/travail/cible/$CIBLE/release/vorqalux" exe=/travail/exe/vorqalux
  rm -rf /travail/exe && mkdir -p /travail/exe || exit 1
  # Table des symboles et numéros de lignes à part : ils ne sont pas livrés.
  objcopy --only-keep-debug "$brut" /travail/exe/vorqalux.debug || echec "objcopy"
  strip --strip-unneeded -o "$exe" "$brut" || echec "strip"
  chmod 755 "$exe"

  # glibc exigée : plus haute version de symbole demandée par l'exécutable.
  local glibc
  objdump -T "$exe" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu > /travail/exe/glibc_symboles.txt
  glibc="$(tail -n 1 /travail/exe/glibc_symboles.txt | sed 's/GLIBC_//')"
  [ -n "$glibc" ] || echec "glibc exigée illisible"
  [ "$(printf '%s\n' "$glibc" "$GLIBC_MAX" | sort -V | tail -n 1)" = "$GLIBC_MAX" ] \
    || echec "l'exécutable exige glibc $glibc, plus récente que $GLIBC_MAX"
  echo "$glibc" > /travail/exe/glibc.txt

  # Bibliothèques liées, et noms de bibliothèques présents dans l'exécutable.
  objdump -p "$exe" | awk '$1 == "NEEDED" {print $2}' | sort > /travail/exe/liees.txt
  strings -a "$exe" | grep -oE 'lib[A-Za-z0-9_+-]+\.so(\.[0-9]+)*' | sort -u > /travail/exe/noms.txt
  local ligne nom paquet reste connus=" $SANS_PAQUET " depend=""
  for ligne in "${BIBLIOTHEQUES[@]}"; do
    read -r nom paquet reste <<< "$ligne"
    grep -qxF "$nom" /travail/exe/noms.txt \
      || { [ "$nom" = "$EN_MORCEAUX" ] && grep -qaF "${nom: -8}" "$exe"; } \
      || echec "$nom ($reste) n'est plus dans l'exécutable : revoir BIBLIOTHEQUES"
    connus="$connus$nom ${nom%.so.*}.so "
    depend="$depend, $paquet"
  done
  while read -r nom; do
    grep -qxF "$nom" /travail/exe/liees.txt && continue
    case "$connus" in *" $nom "*) ;; *) echec "bibliothèque $nom citée par l'exécutable et inconnue : revoir BIBLIOTHEQUES" ;; esac
  done < /travail/exe/noms.txt
  # Bibliothèques liées : paquets et versions exigées, d'après les tables de symboles de Debian.
  rm -rf /tmp/shlib && mkdir -p /tmp/shlib/debian && cd /tmp/shlib || exit 1
  printf 'Source: vorqalux\n\nPackage: vorqalux\nArchitecture: amd64\n' > debian/control
  local lies
  lies="$(dpkg-shlibdeps -O "$exe" | sed -n 's/^shlibs:Depends=//p')"
  [ -n "$lies" ] || echec "dpkg-shlibdeps n'a rien rendu"
  echo "$lies$depend" > /travail/exe/depends.txt
  dire "glibc exigée : $glibc ; bibliothèques liées : $(tr '\n' ' ' < /travail/exe/liees.txt)"
}

# ---------------------------------------------------------------------------------------------------
# Étape 2, dans le conteneur Debian 13 : mêmes dossiers.
empaqueter() {
  export CARGO_HOME=/cargo HOME=/tmp LC_ALL=C.UTF-8
  export PATH="/chaine/bin:$PATH"
  local linux=/depot/apps/desktop/linux inst=/depot/apps/desktop/installer
  local exe=/travail/exe/vorqalux glibc depend arbre=/travail/arbre pret=/travail/a-livrer f n
  glibc="$(cat /travail/exe/glibc.txt)"
  depend="$(cat /travail/exe/depends.txt)"
  [ -n "$glibc" ] && [ -n "$depend" ] || echec "étape 1 incomplète"
  cd /depot || exit 1
  rm -rf "$arbre" "$pret" /travail/notices
  mkdir -p "$arbre" "$pret" /travail/notices

  # Fichiers communs aux deux livrables.
  python3 -I -B -X utf8 tools/third_party_notices.py --sortie /travail/notices > /travail/notices/journal.txt 2>&1 \
    || { cat /travail/notices/journal.txt >&2; echec "tools/third_party_notices.py en échec"; }
  local notices=/travail/notices/THIRD_PARTY_NOTICES_vorqalux-linux.txt
  [ -s "$notices" ] || echec "notices de Linux absentes"
  { grep '^- .*TEXTE MANQUANT' "$notices" || true; } | cut -d' ' -f2 | sort -u > /travail/notices/manquants.txt
  while read -r n; do
    case " $TEXTES_ADMIS " in *" $n "*) ;; *) echec "texte de licence manquant pour $n (tools/third_party_notices.py)" ;; esac
  done < /travail/notices/manquants.txt
  # Notices de la bibliothèque standard de Rust, liée à l'exécutable : le fichier de la chaîne, tel quel.
  [ -s /chaine/share/doc/rust/COPYRIGHT-library.html ] || echec "COPYRIGHT-library.html absent de la chaîne Rust"
  local version_rust; version_rust="$(rustc --version)"

  local usr="$arbre/usr"
  install -Dm755 "$exe" "$usr/bin/vorqalux"
  # Les commentaires d'en-tête sont pour le dépôt.
  grep -v '^#' "$linux/com.vorqalux.app.desktop" | install -Dm644 /dev/stdin "$usr/share/applications/com.vorqalux.app.desktop"
  for n in 16 22 24 32 48 64 128 256 512; do
    f="$usr/share/icons/hicolor/${n}x$n/apps/com.vorqalux.app.png"
    mkdir -p "$(dirname "$f")"
    rsvg-convert -w "$n" -h "$n" -o "$f" assets/brand/app-icon-dark.svg || echec "icône $n"
    chmod 644 "$f"
  done
  sed "s/@VERSION@/$VERSION/" "$linux/vorqalux.1" | install -Dm644 /dev/stdin "$usr/share/man/man1/vorqalux.1"
  desktop-file-validate "$usr/share/applications/com.vorqalux.app.desktop" || echec "desktop-file-validate"
  dire "desktop-file-validate : conforme"

  # Archive : mêmes fichiers sous bin/ et share/, textes à la racine (noms de l'installateur Windows).
  local nom="vorqalux-$VERSION-linux-x86_64" a
  a="/travail/archive/$nom"
  rm -rf /travail/archive && mkdir -p "$a" && cp -r "$usr/bin" "$usr/share" "$a/" || echec "copie dans l'archive"
  sed -e "s/@VERSION@/$VERSION/" -e "s/@GLIBC@/$glibc/" "$linux/README.txt" > "$a/README.txt" || echec "README.txt"
  install -m644 "$inst/LICENSE.txt" "$inst/NOTICE.txt" "$a/" || echec "licence du projet"
  install -m644 "$notices" "$a/THIRD_PARTY_NOTICES.txt" || echec "notices"
  install -m644 /chaine/share/doc/rust/COPYRIGHT-library.html "$a/COPYRIGHT-library.html" \
    || echec "notices de Rust"
  for n in @VERSION@ @GLIBC@; do
    sans "$n" "$a/README.txt" "$a/share/man" || echec "champ $n non rempli"
  done
  chmod -R u=rwX,go=rX "$a"
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" --format=gnu \
    -C /travail/archive -cf - "$nom" | gzip -9n > "$pret/$nom.tar.gz" || echec "archive"

  # Paquet Debian. /usr/share/common-licenses porte déjà le texte de la licence du projet.
  local doc="$usr/share/doc/vorqalux" deb="$pret/vorqalux_${VERSION}_amd64.deb"
  install -Dm644 "$linux/copyright" "$doc/copyright"
  install -m644 "$a/THIRD_PARTY_NOTICES.txt" "$a/COPYRIGHT-library.html" "$inst/NOTICE.txt" "$doc/" \
    || echec "documents du paquet"
  gzip -9n "$usr/share/man/man1/vorqalux.1"
  printf 'vorqalux (%s) unstable; urgency=medium\n\n  * VORQALUX %s. Changes: https://github.com/freeKC/VORQALUX/releases\n\n -- APROGSYS <helpdesk@aprogsys.com>  %s\n' \
    "$VERSION" "$VERSION" "$(date -u -R -d "@$SOURCE_DATE_EPOCH")" | gzip -9n > "$doc/changelog.gz"
  chmod 644 "$doc/changelog.gz"
  # Taille des seuls fichiers : celle des dossiers dépend du système de fichiers.
  local taille
  taille="$(find "$usr" -type f -printf '%s\n' | awk '{t += int(($1 + 1023) / 1024)} END {print t}')"
  mkdir -p "$arbre/DEBIAN"
  cat > "$arbre/DEBIAN/control" << FIN
Package: vorqalux
Version: $VERSION
Architecture: amd64
Maintainer: APROGSYS <helpdesk@aprogsys.com>
Installed-Size: $taille
Depends: $depend
Recommends: mesa-vulkan-drivers | vulkan-icd, wl-clipboard, xclip | xsel, xdg-utils, xdg-desktop-portal
Suggests: gnome-session-bin, zenity
Section: utils
Priority: optional
Homepage: https://vorqalux.com
Description: transfer files through a screen and a camera
 VORQALUX shows a file on the screen as a moving pattern for a camera to read,
 or reads such a pattern with a webcam. The transfer uses no network.
 .
 The window needs X11, or XWayland in a Wayland session, and a Vulkan driver.
FIN
  (cd "$arbre" && find usr -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum > DEBIAN/md5sums)
  chmod -R u=rwX,go=rX "$arbre"
  find "$arbre" -print0 | xargs -0 touch -h -d "@$SOURCE_DATE_EPOCH"
  dpkg-deb --root-owner-group -Zxz --build "$arbre" "$deb" || echec "dpkg-deb"

  # Aucun chemin de la machine dans ce qui est livré. La bibliothèque standard de Rust, livrée compilée,
  # porte ceux de sa propre fabrication (/cargo/registry/<empreinte>/, /rustc/) : ce ne sont pas les nôtres.
  local p
  for p in "$HOTE_DEPOT" "$HOTE_CARGO" "$HOTE_RUSTUP" "$HOTE_HOME" /depot/ /travail/ /cargo/registry/src/; do
    [ -n "$p" ] || continue
    sans "$p" "$arbre" "$a" || echec "chemin de construction dans un fichier livré : $p"
  done

  # Contenu exact des deux livrables, relu dans les livrables eux-mêmes.
  local communs="bin/vorqalux share/applications/com.vorqalux.app.desktop"
  for n in 16 22 24 32 48 64 128 256 512; do
    communs="$communs share/icons/hicolor/${n}x$n/apps/com.vorqalux.app.png"
  done
  local documents="copyright changelog.gz NOTICE.txt THIRD_PARTY_NOTICES.txt COPYRIGHT-library.html"
  {
    for f in $communs share/man/man1/vorqalux.1.gz; do echo "usr/$f"; done
    for f in $documents; do echo "usr/share/doc/vorqalux/$f"; done
  } | sort > /travail/attendu-deb.txt
  for f in $communs share/man/man1/vorqalux.1 README.txt LICENSE.txt NOTICE.txt THIRD_PARTY_NOTICES.txt \
    COPYRIGHT-library.html; do echo "$nom/$f"; done | sort > /travail/attendu-archive.txt
  dpkg-deb --fsys-tarfile "$deb" | tar -tf - | sed -e '/\/$/d' -e 's#^\./##' | sort > /travail/contenu-deb.txt
  tar -tzf "$pret/$nom.tar.gz" | sed '/\/$/d' | sort > /travail/contenu-archive.txt
  diff /travail/attendu-deb.txt /travail/contenu-deb.txt || echec "contenu du .deb inattendu"
  diff /travail/attendu-archive.txt /travail/contenu-archive.txt || echec "contenu de l'archive inattendu"
  [ -z "$(find "$arbre" "$a" -type f -empty)" ] || echec "fichier vide dans un livrable"

  dire "lintian :"
  # Paquet fourni par son éditeur, hors de l'archive Debian : pas de rapport de bogue « ITP » à citer.
  lintian --allow-root --info --display-info --suppress-tags initial-upload-closes-no-bugs \
    --fail-on error "$deb" > /travail/lintian.txt 2>&1 && n=0 || n=$?
  grep -v '^N:' /travail/lintian.txt || echo "  (aucune remarque)"
  [ "$n" = 0 ] || echec "lintian (code $n)"
  (cd "$pret" && sha256sum "vorqalux_${VERSION}_amd64.deb" "$nom.tar.gz" > SHA256SUMS) || echec "empreintes"
  local empreinte; empreinte="$(sha256sum "$exe" | cut -d' ' -f1)"
  {
    echo "version=$VERSION"
    echo "commit=$VORQALUX_GIT_COMMIT"
    echo "rustc=$version_rust"
    echo "glibc_minimale=$glibc"
    echo "exe_sha256=$empreinte"
    echo "depends=$depend"
  } > /travail/preparation.txt
}

case "${1:-}" in
  --etape-construire) construire; exit 0 ;;
  --etape-empaqueter) empaqueter; exit 0 ;;
esac

# ---------------------------------------------------------------------------------------------------
# Sur la machine.
ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd -P)"
travail="" sortie="" j=4 modifie=non
while [ $# -gt 0 ]; do
  case "$1" in
    --travail) travail="${2:?--travail : dossier attendu}"; shift 2 ;;
    --sortie) sortie="${2:?--sortie : dossier attendu}"; shift 2 ;;
    --modifie) modifie=oui; shift ;;
    -j) j="${2:?-j : nombre attendu}"; shift 2 ;;
    -h|--help) sed -n '2,33p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
[ "$(uname -sm)" = "Linux x86_64" ] || echec "machine Linux x86_64 exigée"
cd "$depot" || exit 1
# shellcheck disable=SC1091
source tools/env.sh > /dev/null 2>&1 || true
read -r -a podman <<< "${PODMAN:-podman}"
for o in "${podman[0]}" cargo rustc git python3; do
  command -v "$o" > /dev/null 2>&1 || echec "$o introuvable"
done

version="$(cargo metadata --no-deps --offline --locked --format-version 1 2> /dev/null | python3 -I -c 'import json,sys
print([p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="vorqalux-desktop"][0])')"
printf '%s' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || echec "version « $version » hors du format x.y.z"
commit="$(git rev-parse --short=7 HEAD)" && epoque="$(git log -1 --format=%ct)" || echec "commit git illisible"
if [ -n "$(git status --porcelain)" ]; then
  git status --short >&2
  [ "$modifie" = oui ] || echec "dépôt modifié : valider ou retirer ces fichiers (--modifie pour un essai)"
  commit="$commit-dirty"
fi
case "$(rustc --version)" in
  "rustc $RUST "*) ;;
  *) echec "Rust $RUST exigé, trouvé : $(rustc --version)" ;;
esac
chaine="$(rustc --print sysroot)"
cargo_home="$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd -P)" || echec "CARGO_HOME introuvable"
rustup_home="$(cd "${RUSTUP_HOME:-$HOME/.rustup}" 2> /dev/null && pwd -P)" || rustup_home="$chaine"
[ -n "$travail" ] || travail="${CARGO_TARGET_DIR:-$depot/target}/linux-packages"
mkdir -p "$travail" && travail="$(cd "$travail" && pwd -P)" || echec "dossier de travail impossible à créer"
[ -n "$sortie" ] || sortie="$travail/livrables"
mkdir -p "$sortie" && sortie="$(cd "$sortie" && pwd -P)" || echec "dossier de sortie impossible à créer"
livrables=("vorqalux_${version}_amd64.deb" "vorqalux-$version-linux-x86_64.tar.gz" SHA256SUMS)
for f in "${livrables[@]}"; do rm -f "$sortie/$f"; done

# Images : base désignée par son empreinte, paquets de l'archive datée que l'image cite elle-même.
reseau=(); [ -z "${RESEAU:-}" ] || reseau=(--network "$RESEAU")
image() { # nom, base, commande qui choisit l'archive datée, paquets
  dire "image $1"
  "${podman[@]}" build -q "${reseau[@]}" -t "localhost/$1" - << FIN || echec "image $1"
FROM $2
RUN $3 \\
 && echo 'Acquire::Check-Valid-Until "false";' > /etc/apt/apt.conf.d/90date \\
 && apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends $4 \\
 && rm -rf /var/lib/apt/lists/* /var/cache/apt/archives/*.deb
FIN
}
image vorqalux-construction "$BASE_CONSTRUCTION" \
  "sed -i -e 's/^deb /#deb /' -e 's/^# deb http/deb http/' /etc/apt/sources.list && grep -q '^deb http://snapshot' /etc/apt/sources.list" \
  "gcc libc6-dev binutils dpkg-dev"
image vorqalux-paquets "$BASE_PAQUETS" \
  "sed -i -e '/^URIs:/d' -e 's/^# http/URIs: http/' /etc/apt/sources.list.d/debian.sources && grep -q '^URIs: http://snapshot' /etc/apt/sources.list.d/debian.sources" \
  "python3 git librsvg2-bin desktop-file-utils lintian"

dans() { # image, étape
  "${podman[@]}" run --rm --network none --log-driver=none --security-opt label=disable \
    -v "$depot:/depot:ro" -v "$cargo_home/registry:/cargo/registry:ro" -v "$chaine:/chaine:ro" \
    -v "$travail:/travail" \
    -e VERSION="$version" -e VORQALUX_GIT_COMMIT="$commit" -e SOURCE_DATE_EPOCH="$epoque" -e TACHES="$j" \
    -e HOTE_DEPOT="$depot" -e HOTE_CARGO="$cargo_home" -e HOTE_RUSTUP="$rustup_home" -e HOTE_HOME="$HOME" \
    "localhost/$1" bash /depot/tools/build-linux-packages.sh "$2" || echec "$2"
}
dire "vorqalux $version (commit $commit, -j $j)"
dans vorqalux-construction --etape-construire
dans vorqalux-paquets --etape-empaqueter
# Tout est contrôlé : les empreintes sont relues, puis les livrables déplacés, SHA256SUMS en dernier.
(cd "$travail/a-livrer" && sha256sum -c --quiet SHA256SUMS) || echec "empreintes des livrables"
for f in "${livrables[@]}"; do
  mv "$travail/a-livrer/$f" "$sortie/$f" || echec "livrable absent ou non déplacé : $f"
done
dire "livrables dans $sortie ; symboles à garder : $travail/exe/vorqalux.debug"
cat "$travail/preparation.txt" "$sortie/SHA256SUMS"
(cd "$sortie" && wc -c ./*.deb ./*.tar.gz)
