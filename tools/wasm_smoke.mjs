// Démonstration WebAssembly (MIG-9a, docs/product/SDK_ARCHITECTURE.md § 17) : charge le module
// produit par crates/wasm-smoke, vérifie qu'il n'importe AUCUNE fonction de l'hôte, appelle ses
// exports et compare la liste d'empreintes au fichier d'attendus (le même que le test natif).
//
//   node tools/wasm_smoke.mjs MODULE.wasm crates/wasm-smoke/attendu.txt
//
// Node seul, sans aucune dépendance npm ; aucun fichier écrit. Code de retour : 0 si tout
// concorde, 1 sinon, 2 si les arguments ou les fichiers sont illisibles.
import { readFileSync } from "node:fs";

const [chemin, cheminAttendu] = process.argv.slice(2);
if (!chemin || !cheminAttendu) {
  console.error("usage : node tools/wasm_smoke.mjs MODULE.wasm attendu.txt");
  process.exit(2);
}

let octets, attendu;
try {
  octets = readFileSync(chemin);
  attendu = readFileSync(cheminAttendu, "utf8");
} catch (e) {
  console.error(`lecture impossible : ${e.message}`);
  process.exit(2);
}

// Lignes utiles : ni commentaire ni ligne vide (même règle que tests/natif.rs).
const lignes = (texte) =>
  texte
    .split("\n")
    .map((l) => l.replace(/\r$/, ""))
    .filter((l) => l !== "" && !l.startsWith("#"));

let echecs = 0;
const controle = (ok, message) => {
  console.log(`${ok ? "OK    " : "ÉCHEC "} ${message}`);
  if (!ok) echecs += 1;
};

console.log(`node ${process.version} ; module ${chemin} : ${octets.length} octets`);

// Auto-essai du contrôle des imports sur deux modules témoins écrits à la main : l'un sans
// section d'import, l'autre important une fonction `hote.f` (type () -> ()).
const ENTETE = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
const TYPE_VIDE = [0x01, 0x04, 0x01, 0x60, 0x00, 0x00];
const IMPORT_F = [0x02, 0x0a, 0x01, 0x04, 0x68, 0x6f, 0x74, 0x65, 0x01, 0x66, 0x00, 0x00];
const temoinSans = WebAssembly.Module.imports(
  await WebAssembly.compile(new Uint8Array(ENTETE)));
const temoinAvec = WebAssembly.Module.imports(
  await WebAssembly.compile(new Uint8Array([...ENTETE, ...TYPE_VIDE, ...IMPORT_F])));
controle(temoinSans.length === 0 && temoinAvec.length === 1
  && temoinAvec[0].module === "hote" && temoinAvec[0].name === "f"
  && temoinAvec[0].kind === "function",
  `auto-essai du contrôle des imports : témoin sans import ${JSON.stringify(temoinSans)}, `
  + `témoin à un import ${JSON.stringify(temoinAvec)}`);

const module = await WebAssembly.compile(octets);
const imports = WebAssembly.Module.imports(module);
controle(imports.length === 0, `imports de l'hôte : ${JSON.stringify(imports)}`);
const exports = WebAssembly.Module.exports(module).map((e) => `${e.name}:${e.kind}`);
console.log(`exports : ${exports.join(" ")}`);

const instance = await WebAssembly.instantiate(module, {});
const { vq_smoke_calculer: calculer, vq_smoke_octet: octet } = instance.exports;
controle(typeof calculer === "function" && typeof octet === "function",
  "exports vq_smoke_calculer et vq_smoke_octet présents");
if (echecs > 0) process.exit(1);

const debut = performance.now();
const n = calculer() >>> 0;
const duree = performance.now() - debut;
const brut = new Uint8Array(n);
for (let i = 0; i < n; i += 1) brut[i] = octet(i) >>> 0;
controle((octet(n) >>> 0) === 0xffffffff, "fin de liste signalée après le dernier octet");
const calcule = lignes(new TextDecoder("utf-8", { fatal: true }).decode(brut));
const attendues = lignes(attendu);
console.log(`calcul : ${n} octets, ${calcule.length} empreintes en ${duree.toFixed(0)} ms`);

const max = Math.max(calcule.length, attendues.length);
for (let i = 0; i < max; i += 1) {
  const a = attendues[i] ?? "(absente)";
  const c = calcule[i] ?? "(absente)";
  controle(a === c, a === c ? c : `attendu « ${a} », calculé « ${c} »`);
}

console.log(echecs === 0
  ? `wasm_smoke : ${attendues.length} empreintes identiques aux attendus ; code 0`
  : `wasm_smoke : ${echecs} écart(s) ; code 1`);
process.exit(echecs === 0 ? 0 : 1);
