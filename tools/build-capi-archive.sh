#!/usr/bin/env bash
# Archive distribuable de l'interface C de VORQALUX, pour la machine hôte : les deux bibliothèques
# dynamiques vorqalux_rx et vorqalux_tx, vorqalux.h, les deux exemples C, un README, la licence, les
# avis des composants tiers et SHA256SUMS. Rien n'est publié ; rien n'est signé sans --signer.
#
#   bash tools/build-capi-archive.sh [--sortie DOSSIER] [--nom NOM] [--version X.Y.Z] [-j N] [--modifie]
#                                    [--conteneur] [--signer COMMANDE]
#       construit les bibliothèques (cargo, release, hors ligne, -j 2 par défaut), assemble l'archive,
#       la contrôle, puis l'écrit dans DOSSIER avec son empreinte, seulement si tout passe :
#       NOM-X.Y.Z-windows-x64.zip, ou NOM-X.Y.Z-<linux-x86_64|macos-x86_64|macos-arm64>.tar.gz, et le
#       même nom suivi de .sha256.
#   bash tools/build-capi-archive.sh --controles ARCHIVE [--conteneur] [--signee]
#       rejoue tous les contrôles sur une archive déjà faite pour cette machine ; n'écrit aucun livrable.
#
#   --sortie   hors du dépôt ; par défaut "${CARGO_TARGET_DIR:-<dépôt>/target}/capi-archive".
#   --nom      par défaut vorqalux-capi. --version : par défaut l'ABI de vorqalux.h suivie de « .0 ».
#              Ces deux défauts sont ceux des archives publiées (étiquette capi-vX.Y.Z, CHANGELOG.md).
#   --modifie  accepte un dépôt modifié, pour un essai.
#   --conteneur  Linux x86_64 seulement (refusé ailleurs, code 64). Construit les deux
#              bibliothèques dans le conteneur Debian 11 (glibc 2.31) des paquets de l'application
#              (tools/conteneur-debian11.sh), sans réseau, dans <construction>/capi-conteneur ; le reste se
#              fait sur l'hôte, essai de liaison compris. L'archive est refusée si elle exige une glibc plus
#              récente que 2.31, ou si elle contient un chemin du conteneur ; avec --controles, ces deux
#              contrôles sont ajoutés aux autres. Sans cette option, sous Linux, l'archive exige la glibc de
#              la machine de construction. Il faut podman (sans droits) ; seule la fabrication de l'image
#              emploie le réseau, et les crates doivent déjà être dans CARGO_HOME (cargo fetch --locked).
#              PODMAN : commande podman, options comprises (par défaut « podman ») ; RESEAU : mode réseau
#              pour fabriquer l'image, par exemple RESEAU=slirp4netns. Comme tools/build-linux-packages.sh.
#   --signer   Windows et macOS seulement (refusé sous Linux, code 64 : rien ne s'y signe). COMMANDE est
#              un seul programme, donné par son chemin ou cherché dans PATH : ni découpé, ni interprété, il
#              peut contenir des espaces. S'il lui faut des options, les mettre dans un petit script. Il est
#              lancé une fois par bibliothèque dynamique livrée (DLL ou .dylib), après sa construction et
#              avant tout calcul d'empreinte, avec un seul argument : le chemin absolu de la bibliothèque,
#              à signer en place ; de style Windows (C:\...) sous Windows. Un code non nul arrête tout
#              (code 1) et rien n'est livré. Ce script ne connaît ni clé, ni certificat.
#   --signee   avec --controles : l'archive est donnée pour signée, sa signature est contrôlée aussi.
#              --signer fait toujours ces contrôles. Refusé sous Linux (code 64).
#
# Contrôles, faits sur l'archive dépliée dans un dossier temporaire hors du dépôt :
#   - liste exacte des fichiers ; SHA256SUMS les couvre tous et chaque empreinte est relue ;
#   - en-tête, exemples, licence et avis identiques, octet pour octet, à ceux du dépôt ;
#   - symboles exportés : exactement les fonctions vqrx_ ou vqtx_ de vorqalux.h et les fonctions JNI de
#     RxNative.kt (aussi comparées à la liste figée crates/capi/rx/jni_rxnative.txt) ou de TxNative.kt ;
#   - bibliothèques du système : seulement celles d'une liste connue, aucune du réseau ; sous Linux et
#     macOS, aucune fonction réseau importée ; nom interne des bibliothèques sans chemin ;
#   - aucun chemin de la machine de construction ;
#   - README.txt : dit les bibliothèques signées si, et seulement si, --signer ou --signee est donné ;
#   - avec --signer ou --signee, signature de chaque bibliothèque. Windows : table des certificats de
#     l'en-tête PE présente et de type Authenticode, puis « signtool verify /pa » si le SDK Windows est à sa
#     place habituelle (sinon NOT RUN est écrit) ; seul signtool vérifie la signature elle-même. macOS :
#     « codesign --verify --strict », et une autorité « Developer ID Application », affichée ;
#   - essai de liaison : les deux exemples de l'archive sont compilés contre son en-tête et ses
#     bibliothèques seulement. Le récepteur reçoit le cas « petit » du corpus commun
#     (crates/capi/testsupport/corpus_n3.txt) : même fichier, mêmes empreintes de décodage. L'émetteur
#     émet ce fichier : mêmes images, au bit près. SIMULATION : ni caméra, ni écran.
#
# Avis des composants tiers : ceux de research/reports/data/notices_tierces, engendrés par
# tools/third_party_notices.py ; refusés s'ils ne sont pas ceux du Cargo.lock et de la chaîne Rust d'ici.
# Outils : cargo, python 3.8 ou plus récent, git ; Windows : MSVC (trouvé par vswhere) et unzip ; Linux :
# binutils et un compilateur C (CC, cc par défaut) ; macOS : outils en ligne de commande d'Apple.
# Code de retour : 0 si tout passe, 1 sinon, 64 pour un usage incorrect.
set -uo pipefail
export LC_ALL=C

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
capi=crates/capi
entete=$capi/include/vorqalux.h
usage() {
  echo "usage : $0 [--sortie DOSSIER] [--nom NOM] [--version X.Y.Z] [-j N] [--modifie] [--conteneur] [--signer COMMANDE] | --controles ARCHIVE [--conteneur] [--signee]" >&2
  exit 64
}
echec() { echo "build-capi-archive : ERREUR : $*" >&2; exit 1; }
dire() { echo "build-capi-archive : $*"; }

sortie="" base=vorqalux-capi version="" j=2 modifie=non archive="" conteneur=non signer="" signee=non
while [ $# -gt 0 ]; do
  case "$1" in
    --sortie|--nom|--version|-j|--controles|--signer)
      [ $# -ge 2 ] && [ -n "$2" ] || usage
      case "$1" in
        --sortie) sortie="$2" ;; --nom) base="$2" ;; --version) version="$2" ;;
        -j) j="$2" ;; --controles) archive="$2" ;; --signer) signer="$2" ;;
      esac
      shift 2 ;;
    --modifie) modifie=oui; shift ;;
    --conteneur) conteneur=oui; shift ;;
    --signee) signee=oui; shift ;;
    -h|--help) sed -n '2,/^set /p' "${BASH_SOURCE[0]}" | sed -n 's/^# \{0,1\}//p'; exit 0 ;;
    *) usage ;;
  esac
done
if [ "$conteneur" = oui ]; then
  if [ "$(uname -sm)" != "Linux x86_64" ]; then
    echo "build-capi-archive : --conteneur : Linux x86_64 seulement (construction dans Debian 11) ; ici, lancer sans cette option" >&2
    exit 64
  fi
  # shellcheck source=tools/conteneur-debian11.sh
  source "$ici/conteneur-debian11.sh" || echec "tools/conteneur-debian11.sh illisible"
fi
if [ -n "$signer" ] || [ "$signee" = oui ]; then
  if [ "$(uname -s)" = Linux ]; then
    echo "build-capi-archive : --signer, --signee : Windows et macOS seulement ; sous Linux, rien n'est signé" >&2
    exit 64
  fi
  # --signer signe ce qui vient d'être construit ; --signee ne vaut que pour une archive déjà faite.
  if [ -n "$signer" ]; then [ -z "$archive" ] || usage; else [ -n "$archive" ] || usage; fi
fi
if [ -n "$signer" ]; then
  # Chemin absolu, pris avant tout changement de dossier ou de PATH ; un chemin C:\... est admis.
  ! command -v cygpath > /dev/null 2>&1 || signer="$(cygpath -u "$signer")"
  case "$signer" in */*) f="$signer" ;; *) f="$(type -P "$signer")" ;; esac
  # Git Bash lance un .cmd ou un .bat, mais ne le dit pas exécutable.
  [ -f "$f" ] && { [ -x "$f" ] || [[ "$f" == *.cmd || "$f" == *.bat ]]; } \
    || echec "commande de signature introuvable ou non exécutable : $signer"
  signer="$(cd "$(dirname "$f")" && pwd)/$(basename "$f")"
  signee=oui
fi
if [ -n "$archive" ]; then
  [ -f "$archive" ] || echec "archive introuvable : $archive"
  archive="$(cd "$(dirname "$archive")" && pwd)/$(basename "$archive")"
fi
[ -z "$sortie" ] || { mkdir -p "$sortie" && sortie="$(cd "$sortie" && pwd)"; } \
  || echec "dossier de sortie impossible à créer : $sortie"

cd "$depot" || exit 1
# shellcheck disable=SC1091
source tools/env.sh > /dev/null 2>&1 || true
unset CARGO_BUILD_TARGET
for o in cargo rustc git; do command -v "$o" > /dev/null 2>&1 || echec "$o introuvable (source tools/env.sh)"; done
py=""
for o in python3 python; do
  if "$o" -c 'import sys; sys.exit(sys.version_info < (3, 8))' > /dev/null 2>&1; then py="$o"; break; fi
done
[ -n "$py" ] || echec "python 3.8 ou plus récent introuvable"

minimum=""
hote="$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')"
case "$hote" in
  x86_64-pc-windows-msvc) os=windows plateforme=windows-x64 ;;
  x86_64-unknown-linux-gnu) os=linux plateforme=linux-x86_64 ;;
  # Version minimale de macOS : celles de tools/build-macos-app.sh.
  x86_64-apple-darwin) os=macos plateforme=macos-x86_64 minimum=10.15 ;;
  aarch64-apple-darwin) os=macos plateforme=macos-arm64 minimum=11.0 ;;
  *) echec "machine hôte non prévue : $hote" ;;
esac
case "$os" in
  windows) ext=zip; mecanisme=Authenticode; fichiers_bib="bin/vorqalux_rx.dll bin/vorqalux_tx.dll lib/vorqalux_rx.dll.lib lib/vorqalux_tx.dll.lib" ;;
  linux) ext=tar.gz; mecanisme=""; fichiers_bib="lib/libvorqalux_rx.so lib/libvorqalux_tx.so" ;;
  macos) ext=tar.gz; mecanisme="Developer ID"; fichiers_bib="lib/libvorqalux_rx.dylib lib/libvorqalux_tx.dylib" ;;
esac
# Fichiers repris du dépôt sans changement : « chemin dans l'archive=chemin dans le dépôt ».
notices=research/reports/data/notices_tierces/THIRD_PARTY_NOTICES_vorqalux-capi
REPRIS="include/vorqalux.h=$entete
examples/vqrx_recevoir.c=$capi/examples/vqrx_recevoir.c
examples/vqtx_emettre.c=$capi/examples/vqtx_emettre.c
LICENSE.txt=apps/desktop/installer/LICENSE.txt
NOTICE.txt=apps/desktop/installer/NOTICE.txt
THIRD_PARTY_NOTICES_vorqalux_rx.txt=$notices-rx.txt
THIRD_PARTY_NOTICES_vorqalux_tx.txt=$notices-tx.txt"

cible="${CARGO_TARGET_DIR:-$depot/target}"
cible="${cible%/}"
empreinte() { if command -v sha256sum > /dev/null 2>&1; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi | cut -d' ' -f1; }
taille() { wc -c < "$1" | tr -d ' '; }
natif() { if [ "$os" = windows ]; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
bib() { # bib DOSSIER SENS : la bibliothèque dynamique
  case "$os" in
    windows) echo "$1/bin/vorqalux_$2.dll" ;; linux) echo "$1/lib/libvorqalux_$2.so" ;;
    macos) echo "$1/lib/libvorqalux_$2.dylib" ;;
  esac
}

# Dossier temporaire du système, hors du dépôt : essai de liaison et fichiers intermédiaires.
temp="$(mktemp -d "${TMPDIR:-/tmp}/vorqalux-capi.XXXXXX")" && temp="$(cd "$temp" && pwd -P)" \
  || echec "dossier temporaire impossible à créer"
trap 'rm -rf "${temp:?}"' EXIT
trap 'exit 1' INT TERM HUP
case "$temp/" in "$depot"/*) echec "dossier temporaire dans le dépôt ($temp) : changer TMPDIR" ;; esac

# ---------------------------------------------------------------------------------------- contrôles

refus=0
refuser() { echo "ÉCHEC : $*" >&2; refus=$((refus + 1)); }

# Commande des outils de MSVC (cl, dumpbin), dans l'environnement de vcvars64.bat et un PATH réduit au
# système. La télémétrie de Visual Studio est coupée : aucun accès réseau.
preparer_msvc() {
  local vswhere racine
  vswhere="$(cygpath -u "$(printenv 'ProgramFiles(x86)')")/Microsoft Visual Studio/Installer/vswhere.exe"
  [ -f "$vswhere" ] || echec "MSVC introuvable (vswhere.exe absent)"
  racine="$("$vswhere" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 \
    -property installationPath | tr -d '\r' | head -n 1)"
  [ -n "$racine" ] || echec "MSVC introuvable (outils C++ x64 de Visual Studio)"
  printf '%s\r\n' '@echo off' 'set "PATH=%SystemRoot%\System32;%SystemRoot%;%SystemRoot%\System32\Wbem;%ProgramFiles(x86)%\Microsoft Visual Studio\Installer"' \
    'set VSCMD_SKIP_SENDTELEMETRY=1' "call \"$racine\\VC\\Auxiliary\\Build\\vcvars64.bat\" > nul" \
    'if errorlevel 1 exit /b 1' '%*' 'exit /b %errorlevel%' > "$temp/msvc.cmd"
}
msvc() { MSYS2_ARG_CONV_EXCL='*' "$temp/msvc.cmd" "$@"; }

# Listes de référence, lues comme dans tools/build-android-sdk-libs.sh.
KT=apps/android/sdk/src/main/java/com/vorqalux/sdk/internal
jni_attendus() { # sens
  local classe=RxNative
  [ "$1" = tx ] && classe=TxNative
  tr -d '\r' < "$KT/$classe.kt" | sed -nE \
    "s/.*external[[:space:]]+fun[[:space:]]+([A-Za-z0-9_]+).*/Java_com_vorqalux_sdk_internal_${classe}_\1/p" | sort -u
}
c_attendus() { # sens
  tr -d '\r' < "$entete" | sed -e 's|/\*.*\*/||' -e '/\/\*/,/\*\//d' \
    | grep -oE "vq$1_[a-z0-9_]+[[:space:]]*\(" | tr -d ' \t(' | sort -u
}
comparer() { # libellé, attendus, vus
  local n manquants entrop
  n=$(printf '%s' "$2" | grep -c . || true)
  manquants=$(comm -23 <(printf '%s\n' "$2") <(printf '%s\n' "$3") | tr '\n' ' ')
  entrop=$(comm -13 <(printf '%s\n' "$2") <(printf '%s\n' "$3") | tr '\n' ' ')
  if [ "$n" -eq 0 ]; then refuser "$1 : référence vide"
  elif [ "$2" = "$3" ]; then echo "$1 : $n, identiques à la référence"
  else refuser "$1 : manquants [ $manquants], en trop [ $entrop]"; fi
}

exportes() { # bibliothèque
  case "$os" in
    # Lignes « ordinal hint RVA nom » de la table des exports.
    windows) msvc dumpbin /nologo /exports "$(natif "$1")" | tr -d '\r' \
      | awk '$1 ~ /^[0-9]+$/ && $2 ~ /^[0-9A-F]+$/ && $3 ~ /^[0-9A-F]+$/ && length($3) == 8 && NF >= 4 {print $4}' ;;
    linux) nm -D --defined-only "$1" | awk 'NF {print $NF}' | sed 's/@.*//' ;;
    macos) nm -gU "$1" | awk 'NF == 3 {print $3}' | sed 's/^_//' ;;
  esac | sort -u
}
dependances() { # bibliothèque
  case "$os" in
    windows) msvc dumpbin /nologo /dependents "$(natif "$1")" | tr -d '\r' \
      | awk 'NF == 1 && tolower($1) ~ /\.(dll|drv)$/ {print tolower($1)}' ;;
    linux) readelf -dW "$1" | awk '/\(NEEDED\)/ {gsub(/[][]/, "", $NF); print $NF}' ;;
    macos) otool -L "$1" | awk 'NR > 1 {print $1}' | grep -v "^@rpath/$(basename "$1")\$" ;;
  esac | sort -u
}
# Bibliothèques du système admises. Windows : noyau, tirage aléatoire, attente sur adresse, exécution de
# Visual C++ ; une bibliothèque du réseau (ws2_32, winhttp, wininet, dnsapi...) n'y est pas.
case "$os" in
  windows) ADMISES='(kernel32|ntdll|bcryptprimitives|vcruntime140|api-ms-win-core-synch-l1-2-0|api-ms-win-crt-[a-z]+-l1-1-0)\.dll' ;;
  linux) ADMISES='(libc\.so\.6|libm\.so\.6|libdl\.so\.2|libpthread\.so\.0|libgcc_s\.so\.1|ld-linux-x86-64\.so\.2)' ;;
  macos) ADMISES='/usr/lib/lib(System\.B|iconv\.2)\.dylib' ;;
esac
# Nom distinct de RESEAU, variable d'environnement du mode réseau de podman (--conteneur).
FONCTIONS_RESEAU='socket|socketpair|connect|bind|listen|accept4?|shutdown|send|sendto|sendmsg|sendmmsg|recv|recvfrom|recvmsg|recvmmsg|getaddrinfo|getnameinfo|gethostby[a-z0-9_]*|getsockopt|setsockopt|getsockname|getpeername|res_[a-z]+'

# glibc exigée : plus haute version de symbole demandée par les bibliothèques d'un dossier.
glibc_exigee() { objdump -T "$1"/*.so | grep -oE 'GLIBC_[0-9.]+' | sed 's/GLIBC_//' | sort -Vu | tail -n 1; }

controler_bib() { # bibliothèque, sens
  local vus deps hors net interne nomf
  nomf="$(basename "$1")"
  vus="$(exportes "$1")"
  comparer "$nomf, fonctions C exportées" "$(c_attendus "$2")" "$(grep -v '^Java_' <<< "$vus" || true)"
  comparer "$nomf, fonctions JNI exportées" "$(jni_attendus "$2")" "$(grep '^Java_' <<< "$vus" || true)"
  deps="$(dependances "$1")"
  [ -n "$deps" ] || refuser "$nomf : bibliothèques du système illisibles"
  echo "$nomf, bibliothèques du système : $(tr '\n' ' ' <<< "$deps")"
  hors="$(grep -vxE "$ADMISES" <<< "$deps" | tr '\n' ' ' || true)"
  [ -z "${hors// /}" ] || refuser "$nomf : bibliothèque non prévue : $hors"
  if [ "$os" != windows ]; then
    vus="$(if [ "$os" = linux ]; then nm -D --undefined-only "$1"; else nm -u "$1" | sed 's/^_//'; fi)"
    [ -n "$vus" ] || refuser "$nomf : importations illisibles"
    net="$(awk 'NF {print $NF}' <<< "$vus" | sed -e 's/[@$].*//' | grep -xE "$FONCTIONS_RESEAU" | sort -u | tr '\n' ' ' || true)"
    if [ -n "$net" ]; then refuser "$nomf : importations réseau : $net"; else echo "$nomf, importations réseau : aucune"; fi
    # Le nom interne est celui qu'un programme lié retient : un chemin y serait celui de cette machine.
    if [ "$os" = linux ]; then
      interne="$(readelf -dW "$1" | awk '/\(SONAME\)/ {gsub(/[][]/, "", $NF); print $NF}')"
    else
      interne="$(otool -D "$1" | sed -n '2s|^@rpath/||p')"
    fi
    [ "$interne" = "$nomf" ] || refuser "$nomf : nom interne « $interne »"
  fi
}

reserve=""
controler_signature() { # bibliothèque
  local nomf vu outil
  nomf="$(basename "$1")"
  if [ "$os" = macos ]; then
    codesign --verify --strict "$1" || { refuser "$nomf : signature absente ou refusée par codesign"; return; }
    vu="$(codesign -d --verbose=2 "$1" 2>&1 | sed -n 's/^Authority=//p')"
    echo "$nomf, signature : codesign --verify --strict passe ; autorité : $(head -n 1 <<< "$vu")"
    # Une signature ad hoc, ou d'un autre type, passe la ligne du dessus : README.txt dit Developer ID.
    case "$vu" in "Developer ID Application"*) ;; *) refuser "$nomf : signature sans autorité Developer ID Application" ;; esac
    return
  fi
  # Cinquième entrée des répertoires de l'en-tête PE : position dans le fichier et taille de la table.
  "$py" -I -X utf8 - "$(natif "$1")" << 'PYTHON' || { refuser "$nomf : pas de signature Authenticode"; return; }
import os, struct, sys
octets = open(sys.argv[1], "rb").read()
nom = os.path.basename(sys.argv[1])
try:
    pe = struct.unpack_from("<I", octets, 0x3C)[0]
    if octets[:2] != b"MZ" or octets[pe:pe + 4] != b"PE\0\0":
        sys.exit(f"  {nom} : en-tête PE illisible")
    debut = pe + 24
    repertoires = debut + {0x10B: 96, 0x20B: 112}[struct.unpack_from("<H", octets, debut)[0]]
    nombre = struct.unpack_from("<I", octets, repertoires - 4)[0]
    position, taille = struct.unpack_from("<II", octets, repertoires + 4 * 8) if nombre > 4 else (0, 0)
    if position == 0 or taille == 0:
        sys.exit(f"  {nom} : table des certificats absente ou vide")
    longueur, revision, genre = struct.unpack_from("<IHH", octets, position)
except (struct.error, KeyError):
    sys.exit(f"  {nom} : en-tête PE illisible")
# WIN_CERTIFICATE : 8 octets d'en-tête, puis la signature ; type 2, PKCS #7 (Authenticode).
if not 8 < longueur <= taille or position + taille > len(octets) or genre != 2:
    sys.exit(f"  {nom} : table des certificats incohérente")
print(f"{nom}, signature : table des certificats présente, {taille} octets")
PYTHON
  outil="$(printf '%s\n' "$(cygpath -u "$(printenv 'ProgramFiles(x86)')")/Windows Kits/10/bin"/10.*/x64/signtool.exe | sort -V | tail -n 1)"
  if [ ! -f "$outil" ]; then
    echo "$nomf, signtool verify /pa : NOT RUN (signtool absent du SDK Windows)"
    reserve=" ; signature non vérifiée : signtool verify NOT RUN"
  elif vu="$(MSYS2_ARG_CONV_EXCL='*' "$outil" verify /pa "$(natif "$1")" 2>&1)"; then
    echo "$nomf, signtool verify /pa : passe"
  else
    printf '%s\n' "$vu" >&2
    refuser "$nomf : signature refusée par signtool verify /pa"
  fi
}

# Les exemples de l'archive $1, compilés puis lancés dans $temp/essai, qui n'a rien d'autre du dépôt que
# les images du corpus.
essai_de_liaison() {
  local a="$1" e="$temp/essai" s prog cc images n
  mkdir -p "$e" "$temp/corpus" || echec "dossier d'essai"
  dire "images du corpus commun (cargo run --example corpus_n3)"
  cargo run -q --offline --locked -j "$j" -p vorqalux-capi-rx --example corpus_n3 -- "$(natif "$temp/corpus")" \
    || echec "générateur du corpus en échec"
  images="$temp/corpus/petit.vqframes"
  [ -s "$images" ] || echec "images du cas petit absentes"
  for s in rx tx; do
    if [ "$s" = rx ]; then prog=vqrx_recevoir; else prog=vqtx_emettre; fi
    if [ "$os" = windows ]; then
      # Options du README de l'archive, avertissements en erreurs. La DLL est mise à côté du programme.
      (cd "$e" && msvc cl /nologo /W4 /WX /utf-8 /D_CRT_SECURE_NO_WARNINGS "/I$(natif "$a/include")" \
        "$(natif "$a/examples/$prog.c")" /link "$(natif "$a/lib/vorqalux_$s.dll.lib")") \
        && cp "$a/bin/vorqalux_$s.dll" "$e/" || { refuser "compilation de $prog.c"; return; }
    else
      read -r -a cc <<< "${CC:-cc}"
      (cd "$e" && "${cc[@]}" -std=c11 -Wall -Wextra -Werror "-I$a/include" "$a/examples/$prog.c" "-L$a/lib" \
        "-lvorqalux_$s" "-Wl,-rpath,$a/lib" -o "$prog") || { refuser "compilation de $prog.c"; return; }
    fi
    echo "$prog.c : compilé et lié à l'archive seule"
  done

  (cd "$e" && ./vqrx_recevoir "$(natif "$images")" magasin --oui --json bilan.json) \
    || { refuser "réception du cas petit (code $?)"; return; }
  # Compare fichier et empreintes à la référence, et laisse le fichier reçu dans petit.bin.
  (cd "$e" && "$py" -I -X utf8 - "$(natif "$depot/$capi/testsupport/corpus_n3.txt")" "$(natif "$images")" << 'PYTHON'
import hashlib, json, sys
reference = {}
for ligne in open(sys.argv[1], encoding="utf-8"):
    if ligne.startswith("petit."):
        cle, valeur = ligne[len("petit."):].rstrip("\r\n").split(" ", 1)
        reference[cle] = valeur
reference.pop("cumul_par_image", None)  # image par image : le programme C ne le relève pas
bilan = json.load(open("bilan.json", encoding="utf-8"))
recu = open(bilan["final_file"]["path"], "rb").read()
trouve = {"images": bilan["snapshot"]["frames"]["accepted"],
          "images_sha256": hashlib.sha256(open(sys.argv[2], "rb").read()).hexdigest(),
          "nom": bilan["final_file"]["safe_name"], "taille": len(recu),
          "sha256": hashlib.sha256(recu).hexdigest()}
empreintes = ("states", "blocks_shown", "blocks_decoded", "decode_sha256", "blocks_sha256", "states_sha256")
for cle in empreintes:
    trouve[cle] = bilan["snapshot"]["fingerprint"][cle]
ecarts = 0
for cle in sorted(set(reference) | set(trouve)):
    vu, voulu = str(trouve.get(cle, "absent")), reference.get(cle, "absent")
    ecarts += vu != voulu
    print(f"  {cle} : {vu}" + ("" if vu == voulu else f" DIFFÉRENT de la référence {voulu}"))
if ecarts == 0:
    open("petit.bin", "wb").write(recu)
sys.exit(1 if ecarts else 0)
PYTHON
  ) || { refuser "réception du cas petit : écart avec la référence"; return; }
  echo "réception : fichier et six empreintes de décodage égaux à la référence"

  # Émission du même fichier, aux réglages du corpus (emit_frames de testsupport/corpus_n3.rs).
  n="$(sed -n 's/^petit\.images //p' "$capi/testsupport/corpus_n3.txt" | tr -d '\r')"
  (cd "$e" && ./vqtx_emettre petit.bin emis.vqframes --zone 1280x800 --hz 120 --etats "$n" --reglages \
    '{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,"initial_counter":4294967200}') \
    || { refuser "émission du cas petit (code $?)"; return; }
  n="$(sed -n 's/^petit\.images_sha256 //p' "$capi/testsupport/corpus_n3.txt" | tr -d '\r')"
  if [ -n "$n" ] && [ "$(empreinte "$e/emis.vqframes")" = "$n" ]; then
    echo "émission : images égales à celles de la référence, SHA-256 $n"
  else refuser "émission : images SHA-256 $(empreinte "$e/emis.vqframes"), référence $n"; fi
}

controler() { # archive
  local nom a attendus f src h s n=0 internes=()
  nom="$(basename "$1" ".$ext")"
  [ "$nom" != "$(basename "$1")" ] || echec "archive .$ext attendue sur cette machine : $1"
  dire "contrôles de $(basename "$1")"
  mkdir "$temp/deplie" || echec "dossier d'essai"
  if [ "$ext" = zip ]; then unzip -q "$1" -d "$temp/deplie"; else tar -xzf "$1" -C "$temp/deplie"; fi \
    || echec "archive illisible"
  a="$temp/deplie/$nom"

  attendus="$({ sed 's/=.*//' <<< "$REPRIS"; printf '%s\n' $fichiers_bib README.txt COPYRIGHT-library.html SHA256SUMS; } \
    | sed "s|^|$nom/|" | sort)"
  comparer "fichiers de l'archive" "$attendus" "$(cd "$temp/deplie" && find . ! -type d | sed 's|^\./||' | sort)"
  [ "$refus" = 0 ] || echec "contenu inattendu, contrôles suivants non faits"
  [ -z "$(find "$a" -type f ! -size +0)" ] || refuser "fichier vide"

  comparer "fichiers de SHA256SUMS" "$(grep -v '/SHA256SUMS$' <<< "$attendus")" \
    "$(sed -nE "s|^[0-9a-f]{64}  |$nom/|p" "$a/SHA256SUMS" | sort)"
  while read -r h f; do
    if [ "$(empreinte "$a/$f")" = "$h" ]; then n=$((n + 1)); else refuser "SHA256SUMS : $f ne correspond pas"; fi
  done < "$a/SHA256SUMS"
  echo "SHA256SUMS : $n empreintes relues et justes"
  while IFS='=' read -r f src; do
    cmp -s "$a/$f" "$src" || refuser "$f différent de $src"
  done <<< "$REPRIS"
  cmp -s "$a/include/vorqalux.h" "$entete" && echo "vorqalux.h : identique à celui du dépôt"
  ! grep -nE '@[A-Z]+@|^\[[a-z-]+\]' "$a/README.txt" || refuser "README.txt : champ non rempli"
  # Phrases de $capi/archive/README.txt, lignes [windows-signed], [macos-signed] et leurs contraires.
  if grep -qE 'The (DLLs|libraries) are signed' "$a/README.txt"; then
    [ "$signee" = oui ] || refuser "README.txt dit les bibliothèques signées : relancer avec --signee pour contrôler leur signature"
  elif [ "$signee" = oui ]; then refuser "README.txt ne dit pas les bibliothèques signées"; fi

  comparer "RxNative.kt et sa liste figée" \
    "$(tr -d '\r' < $capi/rx/jni_rxnative.txt | awk '/^Java_/ {print $1}' | sort -u)" "$(jni_attendus rx)"
  for s in rx tx; do controler_bib "$(bib "$a" "$s")" "$s"; done
  if [ "$signee" = oui ]; then
    for s in rx tx; do controler_signature "$(bib "$a" "$s")"; done
  fi

  if [ "$conteneur" = oui ]; then
    n="$(glibc_exigee "$a/lib")"
    if [ -z "$n" ]; then refuser "glibc exigée illisible"
    elif [ "$(printf '%s\n' "$n" "$GLIBC_MAX" | sort -V | tail -n 1)" = "$GLIBC_MAX" ]; then
      echo "glibc exigée : $n, au plus $GLIBC_MAX (Debian 11)"
    else refuser "glibc exigée : $n, plus récente que $GLIBC_MAX (Debian 11)"; fi
    # Chemins du conteneur. Pas /cargo/ seul : la bibliothèque standard de Rust, livrée compilée, porte
    # ceux de sa propre fabrication (/cargo/registry/<empreinte>/), qui ne sont pas les nôtres.
    internes=(/depot/ /travail/ /chaine/ /cargo/registry/src/)
  fi

  # Chemins de cette machine (dépôt, outillage Rust, dossier personnel), dans tout fichier de l'archive.
  "$py" -I -X utf8 - "$(natif "$a")" "$(natif "$depot")" "$(natif "$cible")" "$(natif "${CARGO_HOME:-$HOME/.cargo}")" \
    "$(natif "${RUSTUP_HOME:-$HOME/.rustup}")" "$(natif "$HOME")" ${internes[@]+"${internes[@]}"} << 'PYTHON' || refuser "chemin de la machine dans l'archive"
import os, sys
chemins = {v.lower().encode() for p in sys.argv[2:] for v in (p, p.replace("\\", "/")) if len(p) > 3}
trouves = 0
for racine, _, noms in os.walk(sys.argv[1]):
    for nom in noms:
        octets = open(os.path.join(racine, nom), "rb").read().lower()
        for c in sorted(chemins):
            if c in octets:
                print(f"  {nom} : {c.decode()}", file=sys.stderr)
                trouves += 1
sys.exit(1 if trouves else 0)
PYTHON

  # Pas d'essai de liaison sur une archive déjà refusée : sous Windows, une DLL sans les fonctions
  # attendues ouvrirait une boîte d'erreur et bloquerait le script.
  [ "$refus" = 0 ] || echec "$refus contrôle(s) en échec, essai de liaison non fait"
  essai_de_liaison "$a"
  [ "$refus" = 0 ] || echec "$refus contrôle(s) en échec"
  dire "tous les contrôles passent$reserve"
}

[ "$os" != windows ] || preparer_msvc
if [ -n "$archive" ]; then
  controler "$archive"
  exit 0
fi

# ------------------------------------------------------------------------------------- construction

macro() { sed -nE "s/^#define[[:space:]]+$1[[:space:]]+([0-9]+).*/\1/p" "$entete" | tr -d '\r'; }
abi="$(macro VQ_ABI_MAJOR).$(macro VQ_ABI_MINOR)"
printf '%s' "$abi" | grep -Eq '^[0-9]+\.[0-9]+$' || echec "numéro d'ABI illisible dans $entete"
[ "$(macro VQ_ABI_EXPERIMENTAL)" = 1 ] || echec "ABI qui n'est plus expérimentale : revoir $capi/archive/README.txt"
[ -n "$version" ] || version="$abi.0"
printf '%s' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9a-z.]+)?$' \
  || echec "version « $version » hors du format x.y.z[-préversion en minuscules]"
printf '%s' "$base" | grep -Eq '^[a-z0-9][a-z0-9-]*$' || echec "nom « $base » : minuscules, chiffres et tirets"
nom="$base-$version-$plateforme"

[ -n "$sortie" ] || { mkdir -p "$cible/capi-archive" && sortie="$(cd "$cible/capi-archive" && pwd)"; } \
  || echec "dossier de sortie impossible à créer"
case "$sortie/" in "$depot"/target/*) ;; "$depot"/*) echec "dossier de sortie dans le dépôt : $sortie" ;; esac
rm -f "${sortie:?}/${nom:?}.${ext:?}" "${sortie:?}/${nom:?}.${ext:?}.sha256"

commit="$(git rev-parse --short=7 HEAD)" && epoque="$(git log -1 --format=%ct)" || echec "commit git illisible"
if [ -n "$(git status --porcelain)" ]; then
  [ "$modifie" = oui ] || { git status --short >&2; echec "dépôt modifié : valider ou retirer ces fichiers (--modifie pour un essai)"; }
  commit="$commit-dirty"
fi

# Avis des composants tiers : ceux du Cargo.lock et de la chaîne Rust d'ici.
avis_std="$(rustc --print sysroot | tr -d '\r')/share/doc/rust/COPYRIGHT-library.html"
[ -s "$avis_std" ] || echec "notices de la bibliothèque standard de Rust absentes de la chaîne : $avis_std"
rust="$(rustc -vV | sed -n 's/^release: //p' | tr -d '\r')"
# Composants dont l'archive n'a pas le texte d'Apache-2.0, leur licence : LICENSE.txt en donne le texte.
TEXTES_ADMIS=" jni jni-macros jni-sys-macros "
for s in rx tx; do
  f="$notices-$s.txt"
  relancer="relancer tools/third_party_notices.py"
  grep -qx "Cargo.lock (SHA-256) : $(empreinte Cargo.lock)" "$f" || echec "$f ne correspond pas au Cargo.lock : $relancer"
  grep "^Paquet : vorqalux-capi-$s " "$f" | grep -qF "$hote" || echec "$f ne couvre pas $hote : $relancer"
  grep -qF "chaîne rustc $rust." "$f" || echec "$f cite une autre chaîne Rust que $rust : $relancer"
  grep -qF "COPYRIGHT-library.html (SHA-256 $(empreinte "$avis_std")," "$f" \
    || echec "$f cite un autre COPYRIGHT-library.html que celui de la chaîne : $relancer"
  for n in $(grep '^- .*TEXTE MANQUANT' "$f" | cut -d' ' -f2 | sort -u); do
    case "$TEXTES_ADMIS" in *" $n "*) ;; *) echec "texte de licence manquant pour $n ($f)" ;; esac
  done
done

# Les messages de panique gardent le chemin des sources : remplacé, comme pour les applications.
sep=$'\x1f'
drapeaux="--remap-path-prefix=$(natif "$depot")=."
drapeaux="$drapeaux${sep}--remap-path-prefix=$(natif "${CARGO_HOME:-$HOME/.cargo}")=cargo"
drapeaux="$drapeaux${sep}--remap-path-prefix=$(natif "${RUSTUP_HOME:-$HOME/.rustup}")=rustup"
r="$cible/release"
if [ "$conteneur" = oui ]; then
  # Mêmes remplacements, pour les chemins du conteneur. Dossier de construction à part : ce que l'hôte
  # compile exige sa glibc et ne se chargerait pas dans Debian 11.
  drapeaux="--remap-path-prefix=/depot=.${sep}--remap-path-prefix=/cargo=cargo${sep}--remap-path-prefix=/chaine=rustup"
  command -v "${podman[0]}" > /dev/null 2>&1 || echec "${podman[0]} introuvable (--conteneur)"
  chaine="$(rustc --print sysroot)"
  cargo_home="$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd -P)" && [ -d "$cargo_home/registry" ] \
    || echec "registre cargo introuvable (cargo fetch --locked)"
  travail="$cible/capi-conteneur"
  mkdir -p "$travail" && travail="$(cd "$travail" && pwd -P)" || echec "dossier de travail impossible à créer"
  r="$travail/release"
  image_construction
fi
[ "$os" != macos ] || export MACOSX_DEPLOYMENT_TARGET="$minimum"
a="$temp/$nom"
mkdir -p "$a/include" "$a/examples" "$a/lib" || echec "arborescence de l'archive"
[ "$os" != windows ] || mkdir "$a/bin" || echec "arborescence de l'archive"
for s in rx tx; do
  dire "construction de vorqalux_$s (ABI $abi, commit $commit, rustc $rust, $hote, -j $j)"
  # Chaque paquet seul : l'arbre construit est celui de ses avis. Hors Windows, le nom interne est fixé :
  # sans cela, un programme lié pourrait retenir le chemin de cette machine.
  lien=()
  case "$os" in
    linux) lien=(-- -C "link-arg=-Wl,-soname,libvorqalux_$s.so") ;;
    macos) lien=(-- -C "link-arg=-Wl,-install_name,@rpath/libvorqalux_$s.dylib" -C link-arg=-Wl,-S) ;;
  esac
  arguments=(rustc --release --offline --locked -p "vorqalux-capi-$s" --lib -j "$j" ${lien[@]+"${lien[@]}"})
  if [ "$conteneur" = oui ]; then
    dire "cargo rustc dans le conteneur Debian 11, sans réseau"
    en_conteneur -w /depot -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/travail \
      -e PATH=/chaine/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
      -e CARGO_ENCODED_RUSTFLAGS="$drapeaux" "localhost/$IMAGE_CONSTRUCTION" /chaine/bin/cargo "${arguments[@]}"
  else
    CARGO_TARGET_DIR="$cible" CARGO_ENCODED_RUSTFLAGS="$drapeaux" cargo "${arguments[@]}"
  fi || echec "cargo rustc en échec (vorqalux-capi-$s)"
  case "$os" in
    windows) cp "$r/vorqalux_$s.dll" "$a/bin/" && cp "$r/vorqalux_$s.dll.lib" "$a/lib/" ;;
    linux) strip --strip-unneeded -o "$a/lib/libvorqalux_$s.so" "$r/libvorqalux_$s.so" ;;
    macos) cp "$r/libvorqalux_$s.dylib" "$a/lib/" ;;
  esac || echec "copie de vorqalux_$s"
done
if [ "$os" = linux ]; then
  # Au plus celle de la machine de construction, ou de Debian 11 avec --conteneur : pour une archive
  # largement utilisable, employer --conteneur.
  minimum="$(glibc_exigee "$a/lib")"
  [ -n "$minimum" ] || echec "glibc exigée illisible"
elif [ "$os" = macos ]; then
  for f in "$a"/lib/*.dylib; do
    vu="$(otool -l "$f" | awk '/LC_BUILD_VERSION/{c="minos"} /LC_VERSION_MIN_MACOSX/{c="version"} c!="" && $1==c {print $2; exit}')"
    [ "$vu" = "$minimum" ] || echec "$(basename "$f") annonce macOS « $vu » au lieu de $minimum"
  done
fi

# Signature, en place, dans l'arborescence de l'archive : les fichiers de cargo ne changent pas. Tout ce
# qui suit (empreintes, assemblage, contrôles) porte sur les bibliothèques signées.
if [ -n "$signer" ]; then
  for s in rx tx; do
    f="$(bib "$a" "$s")"
    dire "signature de $(basename "$f")"
    "$signer" "$(natif "$f")" || echec "commande de signature en échec (code $?) sur $(basename "$f") : rien n'est livré"
    [ -s "$f" ] || echec "$(basename "$f") absent ou vide après la commande de signature"
  done
fi

while IFS='=' read -r f src; do cp "$src" "$a/$f" || echec "copie de $src"; done <<< "$REPRIS"
cp "$avis_std" "$a/COPYRIGHT-library.html" || echec "copie des notices de Rust"
# Modèle du README : une ligne marquée [windows], [linux] ou [macos] ne va que dans l'archive de ce système ;
# marquée [windows-signed] ou [windows-unsigned], de même pour macos, selon que l'archive est signée ou non.
if [ "$signee" = oui ]; then etat=signed; else etat=unsigned; fi
sed -e "s/^\[$os\(-$etat\)\{0,1\}\] \{0,1\}//" -e '/^\[[a-z-]*\]/d' -e "s/@VERSION@/$version/" -e "s/@ABI@/$abi/" \
  -e "s/@PLATFORM@/$plateforme/" -e "s/@MINIMUM@/$minimum/" $capi/archive/README.txt > "$a/README.txt" || echec "README.txt"
(cd "$a" && find . -type f | sed 's|^\./||' | sort | while read -r f; do
  printf '%s  %s\n' "$(empreinte "$f")" "$f"
done > "$temp/SHA256SUMS") && cp "$temp/SHA256SUMS" "$a/SHA256SUMS" || echec "SHA256SUMS"

# Ordre, dates (celle du commit), droits et propriétaires fixés : l'archive ne dépend que de ses fichiers.
"$py" -I -X utf8 - "$(natif "$temp")" "$nom" "$(natif "$temp/$nom.$ext")" "$epoque" << 'PYTHON' || echec "archive"
import gzip, os, sys, tarfile, time, zipfile
base, nom, sortie, date = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
fichiers = sorted(os.path.relpath(os.path.join(r, n), base).replace(os.sep, "/")
                  for r, _, noms in os.walk(os.path.join(base, nom)) for n in noms)
if sortie.endswith(".zip"):
    with zipfile.ZipFile(sortie, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for f in fichiers:
            info = zipfile.ZipInfo(f, time.gmtime(date)[:6])
            info.compress_type, info.create_system, info.external_attr = zipfile.ZIP_DEFLATED, 3, 0o100644 << 16
            with open(os.path.join(base, f), "rb") as source:
                z.writestr(info, source.read(), compresslevel=9)
else:
    with open(sortie, "wb") as brut, gzip.GzipFile("", "wb", 9, brut, date) as gz, \
            tarfile.open(fileobj=gz, mode="w", format=tarfile.GNU_FORMAT) as tar:
        for f in fichiers:
            info = tarfile.TarInfo(f)
            info.size, info.mtime = os.path.getsize(os.path.join(base, f)), date
            info.mode = 0o755 if f.endswith((".so", ".dylib")) else 0o644
            with open(os.path.join(base, f), "rb") as source:
                tar.addfile(info, source)
PYTHON

controler "$temp/$nom.$ext"

# Livraison : l'archive contrôlée, telle quelle, puis son empreinte.
h="$(empreinte "$temp/$nom.$ext")"
cp "$temp/$nom.$ext" "$sortie/$nom.$ext" && [ "$(empreinte "$sortie/$nom.$ext")" = "$h" ] \
  || echec "écriture dans $sortie : fichier incomplet, à ne pas employer"
printf '%s  %s\n' "$h" "$nom.$ext" > "$sortie/$nom.$ext.sha256" || echec "écriture de l'empreinte"
echo
echo "Archive : $sortie/$nom.$ext ($(taille "$sortie/$nom.$ext") octets), commit $commit"
echo "  SHA-256 : $h"
(cd "$a" && find . -type f | sed 's|^\./||' | sort | while read -r f; do printf '  %-40s %10s octets\n' "$f" "$(taille "$f")"; done)
if [ "$signee" = oui ]; then echo "Non publiée ; bibliothèques signées ($mecanisme)$reserve."; else echo "Non publiée, non signée."; fi
