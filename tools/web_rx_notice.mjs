// Fichier de licence et d'avis du paquet Web `vorqalux-receiver` (vorqalux-receiver-notice.txt
// du dossier de distribution), écrit sur la sortie standard. Appelé par tools/build-web-rx.sh.
//
//   node tools/web_rx_notice.mjs RACINE_DU_DEPOT
//
// Même méthode que tools/web_notice.py (paquet de l'émetteur Web), pour crates/web-rx :
// composants donnés par `cargo tree -e normal --target wasm32-unknown-unknown --prefix depth
// --no-dedupe -f "{p}|{l}"` (le Cargo.lock du workspace est copié dans crates/web-rx par
// l'appelant) ; sous-arbres des macros procédurales (exécutées à la compilation, non liées au
// module) écartés et cités à part ; crates du dépôt (dépendances par chemin) sous la licence du
// projet ; pour chaque composant du registre, fichiers LICENSE*, LICENCE*, COPYING*, NOTICE*,
// COPYRIGHT*, UNLICENSE* de sa racine dans le cache cargo (`$CARGO_HOME/registry/src/*/`),
// reproduits une seule fois par texte identique. Node seul ; aucune écriture, aucun accès réseau.
// Ce n'est PAS l'outil de référence des notices (tools/third_party_notices.py) : relecture
// juridique NOT RUN. Code de retour : 0, ou 1 si un texte de licence manque.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync, existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { homedir } from "node:os";
import { createHash } from "node:crypto";

const racine = resolve(process.argv[2] || ".");
const MOTIFS = ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"];

const sortie = execFileSync("cargo", ["tree", "--manifest-path", join(racine, "crates", "web-rx", "Cargo.toml"),
  "-e", "normal", "--offline", "--target", "wasm32-unknown-unknown", "--prefix", "depth", "--no-dedupe",
  "-f", "{p}|{l}"], { encoding: "utf8", maxBuffer: 1 << 26 });

const lies = new Map();
const macros = new Map();
const projet = new Set();
let seuil = null;
for (const ligne of sortie.split(/\r?\n/)) {
  const m = ligne.match(/^(\d+)(.*)$/);
  if (!m) continue;
  const prof = Number(m[1]);
  const [pBrut, lic = ""] = m[2].split("|");
  const p = pBrut.trim();
  const estMacro = p.includes("(proc-macro)");
  const local = /\(([A-Za-z]:\\|\/)/.test(p);
  const nomVersion = p.replace(/\s*\(.*$/, "").trim();
  const [nom, version] = nomVersion.split(" v");
  if (seuil !== null && prof <= seuil) seuil = null;
  const cible = seuil !== null || estMacro ? macros : lies;
  if (estMacro && seuil === null) seuil = prof;
  if (local) projet.add(`${nom} ${version}`);
  else if (!cible.has(`${nom} ${version}`)) cible.set(`${nom} ${version}`, lic.trim());
}
for (const k of macros.keys()) if (lies.has(k)) macros.delete(k);

function textes(nom, version) {
  const base = join(process.env.CARGO_HOME || join(homedir(), ".cargo"), "registry", "src");
  if (!existsSync(base)) return null;
  for (const index of readdirSync(base).sort()) {
    const d = join(base, index, `${nom}-${version}`);
    if (existsSync(d) && statSync(d).isDirectory()) {
      return readdirSync(d).sort()
        .filter((f) => MOTIFS.some((mo) => f.toUpperCase().startsWith(mo)) && statSync(join(d, f)).isFile())
        .map((f) => [f, readFileSync(join(d, f), "utf8")]);
    }
  }
  return null;
}

const p = [];
const w = (l = "") => p.push(l);
w("VORQALUX : vorqalux-receiver (récepteur Web, EXPÉRIMENTAL / Web receiver, EXPERIMENTAL)");
w("Copyright 2026 APROGSYS");
w();
w("Licence du projet / Project license : Apache-2.0 (texte en section 3 / text in section 3).");
w("Fichiers / Files : vorqalux-receiver.js, vorqalux-receiver.wasm, vorqalux-receiver.html.");
w(`Crates du projet compilées dans le module / Project crates in the module : ${[...projet].sort().join(", ")}.`);
w();
w("Le module contient aussi la bibliothèque standard de Rust (std, core, alloc et leurs");
w("dépendances pour wasm32-unknown-unknown, dont dlmalloc), sous MIT OR Apache-2.0 /");
w("The module also contains the Rust standard library (MIT OR Apache-2.0).");
w();
w(`1. Composants tiers liés au module / Third-party components linked into the module (${lies.size})`);
w();
for (const [k, lic] of [...lies].sort()) w(`  ${k} : ${lic}`);
w();
w(`2. Utilisés à la compilation seulement, non liés, cités par prudence / Build-time only (${macros.size})`);
w();
for (const [k, lic] of [...macros].sort()) w(`  ${k} : ${lic}`);
w();
w("3. Textes de licence et mentions des composants liés / License texts and notices");
w("   (chaque texte une seule fois, avec les composants qui le portent / each text once)");
const vus = new Map();
const manquants = [];
let apache = null;
for (const k of [...lies.keys()].sort()) {
  const [nom, version] = k.split(" ");
  const t = textes(nom, version);
  if (!t || !t.length) { manquants.push(k); continue; }
  for (const [fichier, contenu] of t) {
    const net = contenu.replace(/\r\n/g, "\n").trim();
    const h = createHash("sha256").update(net).digest("hex");
    if (!vus.has(h)) vus.set(h, [net, []]);
    vus.get(h)[1].push(`${k} (${fichier})`);
    if (apache === null && net.includes("Apache License") && net.includes("Version 2.0, January 2004")) apache = h;
  }
}
if (apache !== null) vus.get(apache)[1].unshift("VORQALUX (licence du projet / project license)");
for (const [net, qui] of vus.values()) {
  w();
  w("-".repeat(78));
  w(`Pour / For : ${qui.join("; ")}`);
  w("-".repeat(78));
  w(net);
}
w();
if (manquants.length) w(`TEXTES ABSENTS DU CACHE CARGO (à reprendre à la source amont) : ${manquants.join(", ")}`);
if (apache === null) w("TEXTE DE LA LICENCE APACHE-2.0 ABSENT : à joindre avant publication.");
w("Engendré par tools/web_rx_notice.mjs ; relecture juridique NOT RUN.");
process.stdout.write(`${p.join("\n")}\n`);
process.exit(manquants.length || apache === null ? 1 : 0);
