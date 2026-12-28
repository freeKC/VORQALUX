#!/usr/bin/env bash
# Paquets npm @vorqalux/tx (<vorqalux-sender>) et @vorqalux/rx (<vorqalux-receiver>), assemblés depuis
# des dossiers de distribution DÉJÀ construits par tools/build-web.sh et tools/build-web-rx.sh.
#
#   bash tools/build-npm-packages.sh [--tx DOSSIER] [--rx DOSSIER] --sortie DOSSIER
#
# Au moins un des deux dossiers. Ne compile rien, ne contacte aucun registre, ne publie rien. Pour
# chacun, dans DOSSIER de sortie :
#   tx/, rx/                          contenu du paquet : les quatre fichiers de la distribution tels
#                                     quels, package.json et README.md (web/npm/), LICENSE
#   vorqalux-tx-X.Y.Z.tgz, vorqalux-rx-X.Y.Z.tgz   archives de npm pack
# Contrôles : version du package.json égale à celle du composant (Cargo.toml de crates/web-tx ou de
# crates/web-rx) et à celle qu'écrit le fichier d'avis de la distribution ; interface du .js et du
# .wasm identiques ; aucun chemin de poste dans le module ; contenu de l'archive exactement celui
# attendu ; paquet importé sous Node par son nom.
# Le composant ne marche que servi par l'origine de la page (web/npm/*/README.md) : pas depuis un CDN.
# Code de retour : 0 si tout passe, 1 sinon, 64 si la commande est mal écrite.
set -uo pipefail

ici="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
depot="$(cd "$ici/.." && pwd)"
tx="" rx="" sortie=""
while [ $# -gt 0 ]; do
  case "$1" in
    --tx) tx="${2:?--tx : dossier attendu}"; shift 2 ;;
    --rx) rx="${2:?--rx : dossier attendu}"; shift 2 ;;
    --sortie) sortie="${2:?--sortie : dossier attendu}"; shift 2 ;;
    -h|--help) sed -n '2,/^set -uo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "option inconnue : $1" >&2; exit 64 ;;
  esac
done
[ -n "$tx$rx" ] && [ -n "$sortie" ] || { echo "--sortie et au moins --tx ou --rx attendus (voir --help)" >&2; exit 64; }
echec() { echo "build-npm-packages : $*" >&2; exit 1; }
command -v node > /dev/null 2>&1 && command -v npm > /dev/null 2>&1 || echec "node et npm exigés"
mkdir -p "$sortie" && sortie="$(cd "$sortie" && pwd)" || exit 1
somme() { if command -v sha256sum > /dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1; }

paquet() {  # paquet <tx|rx> <dossier de distribution> <préfixe des fichiers> <export de version du module>
  local sens=$1 source=$2 nom=$3 export=$4 dossier="$sortie/$1" version composant f archive
  local fichiers=("$nom.js" "$nom.wasm" "$nom.html" "$nom-notice.txt")
  for f in "${fichiers[@]}"; do [ -s "$source/$f" ] || echec "$f absent ou vide dans $source"; done
  version="$(node -p 'JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")).version' "$depot/web/npm/$sens/package.json")" || exit 1
  composant="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$depot/crates/web-$sens/Cargo.toml" | head -n 1)"
  [ "$version" = "$composant" ] || echec "$sens : package.json en $version, crates/web-$sens en $composant"
  grep -qF "vq-web-$sens $version" "$source/$nom-notice.txt" \
    || echec "$sens : le fichier d'avis de $source ne nomme pas vq-web-$sens $version (autre version construite ?)"

  # Dossier refait à chaque fois ; seul un dossier fait par ce script est effacé.
  if [ -e "$dossier" ]; then
    grep -qF "\"@vorqalux/$sens\"" "$dossier/package.json" 2> /dev/null || echec "$dossier existe et n'est pas un paquet de ce script"
    rm -rf "$dossier"
  fi
  mkdir -p "$dossier" || exit 1
  for f in "${fichiers[@]}"; do cp "$source/$f" "$dossier/" || exit 1; done
  cp "$depot/web/npm/$sens/package.json" "$depot/web/npm/$sens/README.md" "$depot/crates/vorqalux-$sens/LICENSE" "$dossier/" || exit 1

  (cd "$dossier" && node -e '
    const fs = require("fs");
    const [nom, exporte] = process.argv.slice(1);
    const octets = fs.readFileSync(`${nom}.wasm`);
    const motifs = octets.toString("latin1").match(/(?<![A-Za-z])[A-Za-z]:(?:\\|\/(?!\/))[ -~]{0,60}|\/(?:Users|home)\/[ -~]{0,60}/g);
    if (motifs) { console.error(`chemin de poste dans ${nom}.wasm : ${motifs[0]}`); process.exit(1); }
    const attendue = Number((fs.readFileSync(`${nom}.js`, "utf8").match(/^const ABI = (\d+);$/m) || [])[1]);
    const module = new WebAssembly.Module(octets);
    const imports = {};
    for (const i of WebAssembly.Module.imports(module)) (imports[i.module] ??= {})[i.name] = () => 0;
    const lue = new WebAssembly.Instance(module, imports).exports[exporte]();
    if (lue !== attendue) { console.error(`${nom} : interface ${lue} pour le .wasm, ${attendue} pour le .js`); process.exit(1); }
    console.log(`${nom} : interface ${lue}, la même pour le .js et le .wasm`);
  ' "$nom" "$export") || echec "$sens : module refusé"

  echo "== @vorqalux/$sens $version"
  (cd "$dossier" && npm pack --dry-run --offline --ignore-scripts 2>&1) || echec "npm pack --dry-run ($sens)"
  (cd "$dossier" && npm pack --offline --ignore-scripts --silent --pack-destination "$sortie") > /dev/null || echec "npm pack ($sens)"
  archive="$sortie/vorqalux-$sens-$version.tgz"
  [ -f "$archive" ] || echec "archive absente : $archive"
  diff <(tar tzf "$archive" | tr -d '\r' | sort) \
    <(printf 'package/%s\n' LICENSE README.md package.json "${fichiers[@]}" | sort) || echec "$sens : contenu de l'archive inattendu"

  # Le paquet tel qu'il sera installé : importé et résolu par son nom.
  local essai="$sortie/essai-$sens"
  rm -rf "$essai" && mkdir -p "$essai/node_modules/@vorqalux/$sens" \
    && tar xzf "$archive" -C "$essai/node_modules/@vorqalux/$sens" --strip-components 1 || exit 1
  printf 'const m = await import("@vorqalux/%s");\nif (!m.createEngine) throw new Error("module inattendu");\nconst u = new URL(import.meta.resolve("@vorqalux/%s/%s.wasm"));\n(await import("node:fs")).accessSync(u);\n' \
    "$sens" "$sens" "$nom" > "$essai/essai.mjs"
  (cd "$essai" && node essai.mjs) || echec "$sens : paquet non importable sous Node"
  rm -rf "$essai"
  echo "$(basename "$archive") : $(wc -c < "$archive" | tr -d ' ') octets, SHA-256 $(somme "$archive")"
}
[ -z "$tx" ] || paquet tx "$tx" vorqalux-sender vq_web_abi
[ -z "$rx" ] || paquet rx "$rx" vorqalux-receiver vq_rx_abi
echo "build-npm-packages : paquets dans $sortie ; rien n'a été publié"
