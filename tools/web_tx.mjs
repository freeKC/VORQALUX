// Contrôles de l'émetteur WebAssembly (crates/web-tx, IND-I3-02) sous Node, sans dépendance npm.
//
//   node tools/web_tx.mjs controle MODULE.wasm crates/web-tx/attendu.txt
//     (a) trames du module identiques octet pour octet à celles de l'émission native du
//         téléphone : SHA-256 des images RGBA comparés à attendu.txt (relevé par le test natif
//         crates/web-tx/tests/natif.rs sur vq_ffi_tx::TxEngine) ; changement de taille compris ;
//         trois vitesses (standard, rapide, webcam : programme à un type c6:0x16) ; tours du
//         carrousel rendus avec chaque état (vq_web_state_tours) ; textes de la page hôte
//         (checkHostTexts : avertissement non remplaçable) ;
//         seule importation admise : vorqalux.progress ; mesures de taille, de préparation et de
//         rendu par état (durées murales de CE poste, Node, mono-fil) ;
//     protocole du Worker : le moteur de web/sender/vorqalux-sender.js (createEngine, le code
//         exécuté dans le Worker du composant) prépare, démarre, rend 16 états RGBA identiques à
//         attendu.txt sous contrôle de crédits, puis s'arrête net (halt) ;
//     présentation : règle d'échéance (isDue) simulée sur des rappels requestAnimationFrame à
//         60, 75, 120 et 144 Hz, avec gigue et rappels manqués : durée de chaque état en temps,
//         aucun état sauté ; mesure de cadence (measureHz) sur des instants bruités.
//
//   node tools/web_tx.mjs aller-retour MODULE.wasm CLI DOSSIER
//     (b) trames du module (luminance) relues par le récepteur natif existant (CLI
//         `vorqalux-lab fast-decode`, hors ligne puis --realtime) : fichier reconstruit, SHA-256
//         identique ; (c) changement de taille en cours d'émission : la réception poursuit le
//         MÊME fichier et le finit plus tôt que la seule seconde taille (symboles acquis avant le
//         changement employés) ; (d) comme un lecteur vidéo, émission « Rapide » commencée
//         dans le cadre de la page puis passée en plein écran : même preuve. SIMULATION « image
//         écran directe » : caméra fixe, une image par état, chaque pixel de la trame copié tel
//         quel, rien d'optique. DOSSIER (hors dépôt)
//         reçoit les jeux vqlab-capture-1 (effacés après décodage, car volumineux) et les résumés.
//
// Code de retour : 0 si tout concorde, 1 sinon, 2 si les arguments ou fichiers sont illisibles.
import { readFileSync, writeFileSync, mkdirSync, openSync, writeSync, closeSync, rmSync } from "node:fs";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const [mode, cheminModule, ...reste] = process.argv.slice(2);
if (!["controle", "aller-retour"].includes(mode) || !cheminModule) {
  console.error("usage : node tools/web_tx.mjs controle MODULE.wasm attendu.txt\n"
    + "        node tools/web_tx.mjs aller-retour MODULE.wasm CLI DOSSIER");
  process.exit(2);
}

let echecs = 0;
const controle = (ok, message) => {
  console.log(`${ok ? "OK    " : "ÉCHEC "} ${message}`);
  if (!ok) echecs += 1;
};
const hex = (b) => Buffer.from(b).toString("hex");
const sha256 = (b) => createHash("sha256").update(b).digest("hex");
const mediane = (v) => [...v].sort((a, b) => a - b)[Math.floor(v.length / 2)];
const centile = (v, p) => [...v].sort((a, b) => a - b)[Math.min(v.length - 1, Math.floor(v.length * p))];
const ms = (x) => x.toFixed(1).replace(".", ",");

let octets;
try {
  octets = readFileSync(cheminModule);
} catch (e) {
  console.error(`lecture impossible : ${e.message}`);
  process.exit(2);
}

// Fichier d'essai : xorshift32 de graine 0x5EB0C0DE, octet de poids faible (même générateur que
// crates/web-tx/tests/natif.rs).
function fichier(taille, graine = 0x5eb0c0de) {
  const d = new Uint8Array(taille);
  let x = graine >>> 0;
  for (let i = 0; i < taille; i += 1) {
    x ^= x << 13; x >>>= 0;
    x ^= x >>> 17;
    x ^= x << 5; x >>>= 0;
    d[i] = x & 0xff;
  }
  return d;
}

// Module : une instance par émission (comme un Worker du composant).
const t0 = performance.now();
const module = await WebAssembly.compile(octets);
const compileMs = performance.now() - t0;
const imports = WebAssembly.Module.imports(module);

async function instance() {
  const prog = [];
  const inst = await WebAssembly.instantiate(module, {
    vorqalux: { progress: (lus, total) => prog.push([lus, total]) },
  });
  const x = inst.exports;
  const texte = () => new TextDecoder("utf-8", { fatal: true }).decode(
    new Uint8Array(x.memory.buffer, x.vq_web_text_ptr(), x.vq_web_text_len()));
  const json = () => JSON.parse(texte());
  return {
    x, prog, texte, json,
    preparer(nom, data) {
      const p = x.vq_web_input(data.length);
      if (p === 0) throw new Error(texte());
      new Uint8Array(x.memory.buffer, p, data.length).set(data);
      const n = new TextEncoder().encode(nom);
      const q = x.vq_web_name(n.length);
      new Uint8Array(x.memory.buffer, q, n.length).set(n);
      const r = x.vq_web_prepare();
      if (r !== 1) throw new Error(`préparation : code ${r} : ${texte()}`);
      return json();
    },
    // vitesse : 0 standard (défaut), 1 rapide, 2 webcam.
    demarrer(w, h, hz, compteur, vitesse = 0) {
      const r = x.vq_web_start(w, h, hz, compteur >>> 0, vitesse);
      if (r !== 1) throw new Error(`démarrage ${w}x${h} : code ${r} : ${texte()}`);
      return json();
    },
    reprendre(w, h, hz) {
      const r = x.vq_web_restart(w, h, hz);
      if (r !== 1) throw new Error(`reprise ${w}x${h} : code ${r} : ${texte()}`);
      return json();
    },
    // État suivant : image (copie), compteur, type.
    suivant(format) {
      const r = x.vq_web_next(format);
      if (r !== 1) throw new Error(`état : code ${r} : ${texte()}`);
      const img = new Uint8Array(x.memory.buffer, x.vq_web_frame_ptr(), x.vq_web_frame_len()).slice();
      return { img, compteur: x.vq_web_state_counter() >>> 0, type: x.vq_web_state_type(), tours: x.vq_web_state_tours() };
    },
  };
}

console.log(`node ${process.version} ; module ${cheminModule} : ${octets.length} octets ; compilation ${ms(compileMs)} ms`);
controle(imports.length === 1 && imports[0].module === "vorqalux" && imports[0].name === "progress"
  && imports[0].kind === "function", `importations : ${JSON.stringify(imports)}`);

const NOM = "essai-web.bin";
const TAILLE = 300_000;
const HZ = 60;

if (mode === "controle") {
  const attenduChemin = reste[0];
  let attendu;
  try {
    attendu = readFileSync(attenduChemin, "utf8").split("\n").map((l) => l.replace(/\r$/, ""))
      .filter((l) => l !== "" && !l.startsWith("#"));
  } catch (e) {
    console.error(`lecture impossible : ${e.message}`);
    process.exit(2);
  }
  // Mêmes cas et même ordre que tests/natif.rs.
  const ZONES = [[1264, 704], [1904, 1064], [2544, 1424], [3824, 2144], [704, 1264], [518, 291]];
  const ETATS = 16, COMPTEUR = 0x2468ace0;
  const CHANGEMENT = [[1904, 1064], [1264, 704]], ETATS_CHANGEMENT = 10, COMPTEUR_CHANGEMENT = 0xfffffff6;
  const data = fichier(TAILLE);
  const m = await instance();
  const calc = [`fichier ${NOM} ${TAILLE} octets sha256 ${sha256(data)}`];
  const tp = performance.now();
  const info = m.preparer(NOM, data);
  const prepMs = performance.now() - tp;
  calc.push(`manifeste ${info.manifest_id} etiquette ${info.tag}`);
  const mesures = [];
  const emettre = (zone, v, n) => {
    calc.push(`trame ${zone[0]}x${zone[1]} : ${v.frame_width}x${v.frame_height} origine ${v.origin_x},${v.origin_y} M ${v.module} programme ${v.program}`);
    const d = [];
    for (let i = 0; i < n; i += 1) {
      const t = performance.now();
      const s = m.suivant(4);
      d.push(performance.now() - t);
      calc.push(`etat ${zone[0]}x${zone[1]} ${i} compteur ${s.compteur.toString(16).padStart(8, "0")} type ${s.type < 0 ? "-" : s.type} sha256 ${sha256(s.img)}`);
    }
    return d;
  };
  for (const z of ZONES) {
    const t = performance.now();
    const v = m.demarrer(z[0], z[1], HZ, COMPTEUR);
    const demMs = performance.now() - t;
    const d = emettre(z, v, ETATS);
    mesures.push(`${z[0]}x${z[1]} (trame ${v.frame_width}x${v.frame_height}, M ${v.module}, ${v.program}) : démarrage ${ms(demMs)} ms ; état RGBA médiane ${ms(mediane(d))} ms, 95e centile ${ms(centile(d, 0.95))} ms, max ${ms(Math.max(...d))} ms`);
  }
  calc.push("changement de taille");
  const v1 = m.demarrer(CHANGEMENT[0][0], CHANGEMENT[0][1], HZ, COMPTEUR_CHANGEMENT);
  emettre(CHANGEMENT[0], v1, ETATS_CHANGEMENT);
  const tr = performance.now();
  const v2 = m.reprendre(CHANGEMENT[1][0], CHANGEMENT[1][1], HZ);
  const repMs = performance.now() - tr;
  controle(v2.initial_counter === ((COMPTEUR_CHANGEMENT + ETATS_CHANGEMENT) >>> 0)
    && v2.file.manifest_id === v1.file.manifest_id && v2.file.tag === v1.file.tag,
    `changement de taille : même manifeste ${v2.file.manifest_id.slice(0, 16)}…, compteur continué ${v2.initial_counter}`);
  emettre(CHANGEMENT[1], v2, ETATS_CHANGEMENT);

  // Mode « Rapide » (programme G-A), mêmes zones que tests/natif.rs (ZONES_RAPIDE).
  calc.push("vitesse rapide");
  for (const z of [[1264, 704], [1904, 1064], [3184, 1896], [518, 291]]) {
    const t = performance.now();
    const v = m.demarrer(z[0], z[1], HZ, COMPTEUR, 1);
    const demMs = performance.now() - t;
    const d = emettre(z, v, ETATS);
    mesures.push(`rapide ${z[0]}x${z[1]} (trame ${v.frame_width}x${v.frame_height}, M ${v.module}, ${v.program}) : démarrage ${ms(demMs)} ms ; état RGBA médiane ${ms(mediane(d))} ms, 95e centile ${ms(centile(d, 0.95))} ms, max ${ms(Math.max(...d))} ms ; débit brut CALCULÉ ${ms(v.raw_kio_s)} Kio/s, NET ${ms(v.net_kio_s)} Kio/s à 20 états/s`);
  }
  // Vitesse « webcam » (programme à un type c6:0x16), mêmes zones et même ordre que
  // tests/natif.rs (ZONES_WEBCAM), puis un changement de taille.
  calc.push("vitesse webcam");
  for (const z of [[1904, 1064], [3184, 1896], [1704, 960], [1264, 752], [1064, 1904]]) {
    const v = m.demarrer(z[0], z[1], HZ, COMPTEUR, 2);
    controle(v.speed === "webcam" && v.single_type === true && v.requested_program === "c6:0x16",
      `webcam ${z[0]}x${z[1]} : vitesse ${v.speed}, session à un type ${v.single_type}, programme ${v.program}, M ${v.module}`);
    emettre(z, v, ETATS);
  }
  calc.push("changement de taille webcam");
  const COMPTEUR_CHANGEMENT_WEBCAM = 0x0badcafe;
  const CHANGEMENT_WEBCAM = [[3184, 1896], [1904, 1064]];
  const w1 = m.demarrer(CHANGEMENT_WEBCAM[0][0], CHANGEMENT_WEBCAM[0][1], HZ, COMPTEUR_CHANGEMENT_WEBCAM, 2);
  emettre(CHANGEMENT_WEBCAM[0], w1, ETATS_CHANGEMENT);
  const w2 = m.reprendre(CHANGEMENT_WEBCAM[1][0], CHANGEMENT_WEBCAM[1][1], HZ);
  controle(w2.speed === "webcam" && w2.initial_counter === ((COMPTEUR_CHANGEMENT_WEBCAM + ETATS_CHANGEMENT) >>> 0)
    && w2.file.manifest_id === w1.file.manifest_id,
    `changement de taille webcam : vitesse gardée ${w2.speed}, même manifeste, compteur continué ${w2.initial_counter}`);
  emettre(CHANGEMENT_WEBCAM[1], w2, ETATS_CHANGEMENT);
  // Refus de la vitesse webcam quand la règle remplacerait c6:0 (code −5), avant tout état :
  // plan, démarrage et reprise ; « Standard » accepte la même zone.
  {
    const r = await instance();
    r.preparer(NOM, data);
    const plan = r.x.vq_web_fit(1264, 704, HZ, 2);
    const planTexte = r.texte();
    const dem = r.x.vq_web_start(1264, 704, HZ, 1, 2);
    const apresDem = r.x.vq_web_next(4);
    r.demarrer(1904, 1064, HZ, 1, 2);
    const rep = r.x.vq_web_restart(1264, 704, HZ);
    const apresRep = r.x.vq_web_next(4);
    const std = r.x.vq_web_fit(1264, 704, HZ, 0);
    controle(plan === -5 && /c6:0/.test(planTexte) && dem === -5 && apresDem < 0 && rep < 0 && apresRep < 0 && std === 1,
      `webcam refusée en 1264x704 (c2:0) : plan ${plan}, démarrage ${dem}, état ensuite ${apresDem}, reprise ${rep}, état ensuite ${apresRep} ; Standard accepté (${std}) ; « ${planTexte.slice(0, 90)}… »`);
  }

  // Débits CALCULÉS des deux vitesses sur la même zone (plein écran d'une dalle 3200 × 2000 sous
  // la barre à 200 %), pour le compte rendu.
  for (const vit of [0, 1]) {
    m.x.vq_web_fit(3184, 1896, 120, vit);
    const f = m.json();
    mesures.push(`trame CALCULÉE ${vit ? "rapide" : "standard"} 3184x1896 à 120 Hz : ${f.program}, M ${f.module}, brut ${ms(f.raw_kio_s)} Kio/s, NET D5 ${ms(f.net_kio_s)} Kio/s`);
  }

  const max = Math.max(calc.length, attendu.length);
  let ecarts = 0;
  for (let i = 0; i < max; i += 1) {
    if (calc[i] !== attendu[i]) {
      ecarts += 1;
      if (ecarts <= 5) console.log(`  attendu « ${attendu[i] ?? "(absente)"} »\n  calculé « ${calc[i] ?? "(absente)"} »`);
    }
  }
  const etats = calc.filter((l) => l.startsWith("etat ")).length;
  controle(ecarts === 0, `(a) ${attendu.length} lignes d'attendu.txt, ${etats} trames RGBA identiques octet pour octet à l'émission native, vitesses standard, rapide et webcam (${ecarts} écart(s))`);

  // Tours du carrousel (vq_web_state_tours) : 0 au départ, jamais en recul, au plus un de plus
  // par état, remis à 0 par une reprise ; longueur d'un tour comparée au CALCUL du composant.
  for (const vit of [0, 1, 2]) {
    const g = await instance();
    g.preparer(NOM, data);
    const v = g.demarrer(1904, 1064, HZ, 0x13579bdf, vit);
    const calcule = v.lap_states;
    let prec = 0, ok = true;
    const fins = [];
    for (let i = 0; i < 6000 && fins.length < 3; i += 1) {
      const t = g.suivant(1).tours;
      if (t < prec || t > prec + 1) ok = false;
      if (t > prec) fins.push(i + 1);
      prec = t;
    }
    g.x.vq_web_halt();
    const avantEtat = g.x.vq_web_state_tours();
    g.reprendre(1264, 752, HZ);
    const apres = g.suivant(1).tours;
    const longueurs = fins.map((f, k) => f - (k ? fins[k - 1] : 0));
    // Fins de tour relevées le 2026-12-20 par tests/natif.rs (recalculées d'après les groupes de
    // symboles émis) : le module .wasm doit donner les mêmes.
    const attendues = [[61, 124, 188], [37, 73, 109], [1132, 2264, 3396]][vit];
    ok = ok && JSON.stringify(fins) === JSON.stringify(attendues) && apres === 0 && avantEtat === -1
      && longueurs.every((l) => l / calcule >= 0.9 && l / calcule <= 1.1);
    controle(ok, `tours du carrousel, vitesse ${v.speed} 1904x1064 (${v.program}) : achevés aux états ${fins.join(", ")} (longueurs ${longueurs.join(", ")} ; CALCUL lap_states ${ms(calcule)}) ; sans état ${avantEtat} ; après une reprise ${apres}`);
  }
  controle(m.prog.length > 0 && m.prog.at(-1)[0] === TAILLE && m.prog.at(-1)[1] === TAILLE,
    `progression de la préparation relayée par l'importation (${m.prog.length} appels)`);

  // Protocole du Worker : moteur du composant (createEngine) sur le même module.
  {
    const composant = await import(pathToFileURL(fileURLToPath(new URL("../web/sender/vorqalux-sender.js", import.meta.url))).href);
    const recus = [];
    let reveil = null;
    const handle = composant.createEngine((msg) => { recus.push(msg); if (reveil) reveil(); });
    const attendre = async (pred, ms = 20000) => {
      const fin = Date.now() + ms;
      for (;;) {
        const i = recus.findIndex(pred);
        if (i >= 0) return recus.splice(i, 1)[0];
        if (Date.now() > fin) throw new Error("moteur du Worker : délai dépassé");
        await new Promise((r) => { reveil = r; setTimeout(r, 50); });
      }
    };
    await handle({ t: "init", module });
    const pret = await attendre((x) => x.t === "ready" || x.t === "error");
    const buf = data.slice().buffer;
    await handle({ t: "prepare", req: 41, name: NOM, buffer: buf });
    const prep = await attendre((x) => x.t === "prepared" || x.t === "error");
    const progres = recus.filter((x) => x.t === "progress").length;
    const z = [1264, 704];
    await handle({ t: "start", gen: 7, credits: 4, w: z[0], h: z[1], hz: HZ, counter: COMPTEUR });
    const dem = await attendre((x) => x.t === "started" || x.t === "error");
    const lignesW = [];
    let enAvance = 0;
    let toursLus = true;
    for (let i = 0; i < 16; i += 1) {
      const st = await attendre((x) => x.t === "state" || x.t === "error");
      if (st.t !== "state") throw new Error(st.message);
      if (typeof st.tours !== "number" || st.tours < 0) toursLus = false;
      enAvance = Math.max(enAvance, recus.filter((x) => x.t === "state").length + 1);
      lignesW.push(`etat ${z[0]}x${z[1]} ${i} compteur ${st.counter.toString(16).padStart(8, "0")} type ${st.type < 0 ? "-" : st.type} sha256 ${sha256(new Uint8Array(st.buffer))}`);
      await handle({ t: "credit", gen: 7, buffer: st.buffer });
    }
    await handle({ t: "halt" });
    await new Promise((r) => setTimeout(r, 200));
    recus.splice(0, recus.length);
    await handle({ t: "credit", gen: 7 });
    await new Promise((r) => setTimeout(r, 200));
    const apresHalt = recus.filter((x) => x.t === "state").length;
    const ref = attendu.filter((l) => l.startsWith(`etat ${z[0]}x${z[1]} `)).slice(0, 16);
    controle(pret.t === "ready" && prep.t === "prepared" && prep.req === 41 && dem.t === "started" && progres > 0
      && JSON.stringify(lignesW) === JSON.stringify(ref) && enAvance <= 4 && apresHalt === 0 && toursLus,
      `protocole du Worker (createEngine) : prêt, préparé (demande 41 rendue, ${progres} progressions), démarré, 16 états RGBA identiques à attendu.txt (tours rendus avec chaque état : ${toursLus}), au plus ${enAvance} d'avance pour 4 crédits, ${apresHalt} état après halt`);

    // Textes de la page hôte (checkHostTexts, appelé par setTexts) : clés acceptées, refus sans
    // rien appliquer de la ligne d'avertissement, d'une clé inconnue, d'un texte vide ou d'un
    // type faux ; gabarits.
    const essai = (t) => { try { return { ok: true, v: composant.checkHostTexts(t) }; } catch (e) { return { ok: false, e: `${e.name}: ${e.message}` }; } };
    const bon = essai({ intro: "Wählen Sie eine Datei.", start: "Starten", useSrc: "„{name}“ senden", sizeUnit: ["B", "KiB", "MiB"], decimal: ",", sep: ": " });
    const refusWarn = essai({ start: "Starten", warn: "Achtung" });
    const refusVide = essai({ start: "  " });
    const refusInconnue = essai({ demarrer: "x" });
    const refusType = essai({ lap: () => "x" });
    const refusUnites = essai({ sizeUnit: ["B", "KiB"] });
    const nul = essai(null);
    const cles = composant.HOST_TEXT_KEYS;
    controle(bon.ok && Object.isFrozen(bon.v) && bon.v.start === "Starten" && !refusWarn.ok && /warn/.test(refusWarn.e)
      && !refusVide.ok && !refusInconnue.ok && !refusType.ok && !refusUnites.ok && nul.ok && nul.v === null
      && !cles.includes("warn") && cles.includes("phone") && Object.isFrozen(cles)
      && composant.tpl("„{name}“ senden", { name: "a.pdf" }) === "„a.pdf“ senden" && composant.tpl("tour {n} : {pct} %", { n: 2, pct: 40 }) === "tour 2 : 40 %",
      `textes de l'hôte : ${cles.length} clés remplaçables (sans warn), objet gelé ; refus : warn (« ${refusWarn.e} »), vide, clé inconnue, fonction, deux unités ; null accepté ; gabarits`);
    // Liste des clés du README (§ 2, « Textes fournis par la page hôte ») : la même que le code.
    {
      const readme = readFileSync(fileURLToPath(new URL("../web/sender/README.md", import.meta.url)), "utf8");
      const debut = readme.indexOf("- Clés (toutes facultatives");
      const fin = readme.indexOf("- Refus, levés par `setTexts`");
      const docs = new Set([...readme.slice(debut, fin).matchAll(/`([a-z][A-Za-z]*)`/g)].map((m) => m[1]).filter((k) => k !== "lang"));
      const code = new Set(cles);
      const manquent = [...code].filter((k) => !docs.has(k)), enTrop = [...docs].filter((k) => !code.has(k));
      controle(debut > 0 && fin > debut && manquent.length === 0 && enTrop.length === 0,
        `clés des textes de l'hôte : ${code.size} dans le code, ${docs.size} dans la liste du README (manquent ${JSON.stringify(manquent)}, en trop ${JSON.stringify(enTrop)})`);
    }
    // Bornes par famille de clés : les textes du composant les respectent ; au-delà, refus ;
    // caractères de contrôle et de sens d'écriture refusés ; séparateur décimal posé tel quel.
    const T = composant.TEXTS_FOR_CHECKS;
    const borne = (k) => composant.HOST_TEXT_LIMITS[k] || composant.HOST_TEXT_MESSAGE_MAX;
    const horsBorne = [];
    for (const lang of ["fr", "en"]) {
      for (const k of cles) {
        if (k === "sizeUnit") continue;
        if (T[lang][k].length > borne(k)) horsBorne.push(`${lang}.${k}`);
      }
    }
    const auBord = essai({ start: "x".repeat(borne("start")), phone: "y".repeat(borne("phone")) });
    const audela = ["start", "startFs", "resume", "another", "choose", "phone", "intro", "speedFastHint"].map((k) => essai({ [k]: "z".repeat(borne(k) + 1) }));
    const controles = ["\u202e", "\u2066", "\u200f", "\u0000", "\u001b", "\u0085", "\u061c", "\u2028"].map((c) => essai({ stopped: `Envoi ${c}arrêté` }));
    const tailles = [composant.fmtSize(1572864, { ...T.en, decimal: "$'" }), composant.fmtSize(1572864, { ...T.fr, decimal: "$&" })];
    controle(horsBorne.length === 0 && auBord.ok && audela.every((r) => !r.ok) && controles.every((r) => !r.ok)
      && tailles[0] === "1$'5 MiB" && tailles[1] === "1$&5 Mio" && Object.isFrozen(T) && Object.isFrozen(T.fr),
      `bornes des textes : textes du composant dans leurs bornes (${horsBorne.length ? horsBorne.join(", ") : "toutes"}), texte à la borne accepté, ${audela.filter((r) => !r.ok).length} sur ${audela.length} refusés au-delà (libellés de bouton ${borne("start")}, messages ${borne("phone")}) ; ${controles.filter((r) => !r.ok).length} sur ${controles.length} caractères de contrôle ou de sens d'écriture refusés ; séparateur décimal littéral : « ${tailles.join(" », « ")} »`);

    // Reprise (relecture C5) : 4 états produits d'avance, 2 « montrés » ; la reprise part du
    // compteur qui suit le dernier état MONTRÉ, sans trou.
    await handle({ t: "start", gen: 8, credits: 4, w: 1904, h: 1064, hz: HZ, counter: 0xfffffffe });
    await attendre((x) => x.t === "started" && x.gen === 8);
    const produits = [];
    for (let i = 0; i < 4; i += 1) produits.push(await attendre((x) => x.t === "state" && x.gen === 8));
    const suivant = (produits[1].counter + 1) >>> 0;
    await handle({ t: "start", gen: 9, credits: 1, w: 1264, h: 704, hz: HZ, counter: suivant });
    const rep9 = await attendre((x) => x.t === "started" && x.gen === 9);
    const premier = await attendre((x) => x.t === "state" && x.gen === 9);
    const ecartes = recus.filter((x) => x.t === "state" && x.gen === 8).length;
    controle(premier.counter === 0 && rep9.info.file.manifest_id === dem.info.file.manifest_id,
      `reprise après changement de taille : produits ${produits.map((x) => x.counter.toString(16)).join(", ")} ; les 2 premiers montrés, premier état repris ${premier.counter.toString(16)} (attendu 0), même manifeste, ${ecartes} état(s) de l'ancienne trame en file`);

    // Zone refusée (code −2, relecture C1) distinguée d'une erreur ; nom de 6 000 octets
    // (relecture C3) : tronqué à 128 octets avant écriture, préparation correcte.
    await handle({ t: "start", gen: 10, credits: 1, w: 300, h: 200, hz: HZ, counter: 1 });
    const refus = await attendre((x) => x.t === "error" && x.gen === 10);
    const longNom = "é".repeat(2999) + "x.bin"; // 6 003 octets UTF-8
    await handle({ t: "prepare", req: 42, name: longNom, buffer: data.slice().buffer });
    const prepLong = await attendre((x) => (x.t === "prepared" || x.t === "error") && x.req === 42);
    const nomOctets = prepLong.info ? Buffer.byteLength(prepLong.info.file_name) : -1;
    controle(refus.zone === true && !refus.fatal && prepLong.t === "prepared" && nomOctets > 0 && nomOctets <= 128
      && prepLong.info.file_sha256 === sha256(data),
      `zone 300x200 : refus de zone (zone ${refus.zone}, non fatal) ; nom de ${Buffer.byteLength(longNom)} octets : préparé, nom du manifeste ${nomOctets} octets, SHA-256 juste`);
    const tu8 = composant.truncUtf8("aé€😀", 7); // 1 + 2 + 3 octets, puis 4 : coupe avant 😀
    controle(new TextDecoder("utf-8", { fatal: true }).decode(tu8) === "aé€" && tu8.length === 6,
      `troncature UTF-8 sans caractère coupé : ${tu8.length} octets « ${new TextDecoder().decode(tu8)} »`);

    // Présentation : rappels requestAnimationFrame simulés (gigue ±0,6 ms, 3 % de rappels manqués).
    const STATE_MS = 50;
    let gr = 0x2545f491;
    const alea = () => { gr ^= gr << 13; gr >>>= 0; gr ^= gr >>> 17; gr ^= gr << 5; gr >>>= 0; return gr / 4294967296; };
    for (const hz of [60, 75, 120, 144]) {
      const hold = Math.max(1, Math.abs(STATE_MS * hz / 1000 - Math.round(STATE_MS * hz / 1000)) < 0.02 ? Math.round(STATE_MS * hz / 1000) : Math.ceil(STATE_MS * hz / 1000));
      const stateMs = hold * 1000 / hz;
      for (const manques of [0, 0.03]) {
        let shownAt = null, montres = 0;
        const durees = [];
        for (let k = 1; k < hz * 20; k += 1) {
          if (alea() < manques) continue; // rappel manqué : l'image affichée reste
          const ts = k * 1000 / hz + (alea() - 0.5) * 1.2;
          if (composant.isDue(ts, shownAt, stateMs, hz)) {
            if (shownAt !== null) durees.push(ts - shownAt);
            shownAt = ts; montres += 1;
          }
        }
        const min = Math.min(...durees), med = mediane(durees);
        const ok = min >= stateMs - 1000 / hz / 2 - 1.3 && Math.abs(med - stateMs) < 1.3;
        controle(ok, `présentation ${hz} Hz${manques ? ", 3 % de rappels manqués" : ""} : tenue ${hold}, ${montres} états en 20 s, durée médiane ${ms(med)} ms (visée ${ms(stateMs)}), minimum ${ms(min)} ms`);
      }
    }
    // Cadence mal mesurée (60 Hz supposés, écran réel à 144 Hz) : garde de 45 ms.
    {
      let shownAt = null;
      const durees = [];
      for (let k = 1; k < 144 * 10; k += 1) {
        const ts = k * 1000 / 144;
        if (composant.isDue(ts, shownAt, 50, 60)) { if (shownAt !== null) durees.push(ts - shownAt); shownAt = ts; }
      }
      controle(Math.min(...durees) >= 45, `cadence mal mesurée (60 Hz supposés, 144 Hz réels) : état le plus court ${ms(Math.min(...durees))} ms (garde 45 ms, au lieu de 41,7 sans garde)`);
    }
    const instants = (hz, n, bruit) => Array.from({ length: n }, (_, k) => k * 1000 / hz + (alea() - 0.5) * bruit);
    const t1 = instants(59.94, 61, 0.8);
    const t2 = instants(144, 61, 0.4).filter((_, k) => k % 17 !== 5); // rappels manqués
    const h1 = composant.measureHz(t1), h2 = composant.measureHz(t2);
    controle(Math.abs(h1 - 59.94) < 0.2 && Math.abs(h2 - 144) < 0.6 && composant.measureHz(t1.slice(0, 20)) === null,
      `mesure de cadence : ${h1.toFixed(2)} Hz pour 59,94 ; ${h2.toFixed(2)} Hz pour 144 avec rappels manqués ; refus sous 30 intervalles`);
  }

  // Refus propres.
  const r = await instance();
  const maxOctets = r.x.vq_web_max_file_bytes();
  controle(r.x.vq_web_input(maxOctets + 1) === 0 && r.texte().includes("refusé"),
    `refus au-delà de ${maxOctets} octets : « ${r.texte()} »`);
  controle(r.x.vq_web_fit(300, 200, 60, 0) < 0, `zone 300x200 refusée : « ${r.texte().slice(0, 120)} »`);

  console.log("mesures (durées murales de ce poste, Node, mono-fil) :");
  console.log(`  module ${octets.length} octets ; compilation ${ms(compileMs)} ms`);
  console.log(`  préparation de ${TAILLE} octets : ${ms(prepMs)} ms ; reprise après changement de taille : ${ms(repMs)} ms`);
  for (const l of mesures) console.log(`  ${l}`);
  for (const taille of [4_000_000, maxOctets]) {
    const g = await instance();
    const d = fichier(taille, 0x1234567);
    const t = performance.now();
    g.preparer("gros.bin", d);
    const p = performance.now() - t;
    const t2 = performance.now();
    g.demarrer(1904, 1064, 60, 1);
    const dem = performance.now() - t2;
    const dd = [];
    for (let i = 0; i < 48; i += 1) { const t3 = performance.now(); g.suivant(4); dd.push(performance.now() - t3); }
    console.log(`  fichier de ${taille} octets : préparation ${ms(p)} ms, démarrage 1904x1064 ${ms(dem)} ms, état médiane ${ms(mediane(dd))} ms, max ${ms(Math.max(...dd))} ms sur 48, mémoire du module ${(g.x.memory.buffer.byteLength / 1048576).toFixed(0)} Mio`);
  }
}

if (mode === "aller-retour") {
  const [cli, dossier] = reste;
  if (!cli || !dossier) {
    console.error("usage : node tools/web_tx.mjs aller-retour MODULE.wasm CLI DOSSIER");
    process.exit(2);
  }
  mkdirSync(dossier, { recursive: true });
  const data = fichier(TAILLE);
  const attenduSha = sha256(data);
  const PERIODE_NS = 50_000_000; // une image caméra par état (20 états/s)

  // Jeu vqlab-capture-1 : caméra fixe `cam`, chaque état copié à la position `pos(i)`, fond noir.
  function capture(nom, cam, plan) {
    const dir = join(dossier, nom);
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    const fdL = openSync(join(dir, "luma.raw"), "w");
    const lignes = [];
    const image = new Uint8Array(cam[0] * cam[1]);
    let n = 0;
    for (const seg of plan) {
      for (const { img, w, h, x, y } of seg) {
        image.fill(0);
        for (let r = 0; r < h; r += 1) image.set(img.subarray(r * w, (r + 1) * w), (y + r) * cam[0] + x);
        writeSync(fdL, image);
        lignes.push(JSON.stringify({ index: n, sensor_timestamp_ns: n * PERIODE_NS, exposure_ns: null,
          iso: null, frame_duration_ns: PERIODE_NS, rolling_shutter_skew_ns: null, focus_distance: null,
          luma_offset: n * cam[0] * cam[1], chroma_offset: null, dropped_before: 0 }));
        n += 1;
      }
    }
    closeSync(fdL);
    writeFileSync(join(dir, "frames.jsonl"), lignes.join("\n") + "\n");
    writeFileSync(join(dir, "meta.json"), JSON.stringify({ format: "vqlab-capture-1",
      device: "synthétique (tools/web_tx.mjs, trames du module WebAssembly)", camera_id: "synth",
      width: cam[0], height: cam[1], chroma: false, fps_target: 20, frame_count: n,
      focus_mode: "synthetic" }, null, 1));
    return { dir, n };
  }

  // Trames du module : `n` états dans la zone `zone` (luminance), placés dans la caméra comme le
  // canvas les montre (zone au centre de la caméra, trame à son origine dans la zone).
  function etats(m, v, cam, zone, n) {
    const out = [];
    const zx = Math.floor((cam[0] - zone[0]) / 2), zy = Math.floor((cam[1] - zone[1]) / 2);
    for (let i = 0; i < n; i += 1) {
      const s = m.suivant(1);
      out.push({ img: s.img, w: v.frame_width, h: v.frame_height, x: zx + v.origin_x, y: zy + v.origin_y });
    }
    return out;
  }

  function decoder(nom, dir, extra) {
    const sortie = join(dossier, `${nom}-sortie`);
    rmSync(sortie, { recursive: true, force: true });
    const rapport = join(dossier, `${nom}-pieces`); // dossier des pièces (summary.json, CSV)
    rmSync(rapport, { recursive: true, force: true });
    const args = ["fast-decode", "--capture", dir, "--out", sortie, "--expect-sha256", attenduSha,
      "--report", rapport, "--stop-when-complete", ...extra];
    const t = performance.now();
    const r = spawnSync(cli, args, { encoding: "utf8", maxBuffer: 1 << 26 });
    const duree = performance.now() - t;
    let resume = null;
    try { resume = JSON.parse(readFileSync(join(rapport, "summary.json"), "utf8")); } catch { /* absent */ }
    return { code: r.status, resume, duree, stderr: (r.stderr || "").slice(-2000), stdout: (r.stdout || "").slice(-2000) };
  }

  const cliOk = spawnSync(cli, ["--version"], { encoding: "utf8" });
  controle(cliOk.status === 0, `récepteur natif : ${cli} (${(cliOk.stdout || "").trim()})`);
  if (cliOk.status !== 0) process.exit(1);

  // (b) une taille : canvas 1280 × 720 (zone 1264 × 704 après la marge de 8 px), caméra du
  // format du canvas.
  for (const vitesse of [0, 1]) {
    const m = await instance();
    m.preparer(NOM, data);
    const cam = [1280, 720], zone = [1264, 704];
    const v = m.demarrer(zone[0], zone[1], HZ, 0x0b0b0b0b, vitesse);
    const suffixe = vitesse ? "-rapide" : "";
    const { dir, n } = capture(`b-1264x704${suffixe}`, cam, [etats(m, v, cam, zone, 160)]);
    for (const [nom, extra] of [[`b-hors-ligne${suffixe}`, []], [`b-temps-reel${suffixe}`, ["--realtime"]]]) {
      const r = decoder(nom, dir, extra);
      const s = r.resume;
      const ok = r.code === 0 && s && s.sha_match === true && s.expected_match === true && s.sha256_out === attenduSha;
      const image = s && s.t_complete_ns != null ? s.t_complete_ns / PERIODE_NS : null;
      controle(ok, `(b) ${nom} : ${n} images (${v.program}, M ${v.module}) ; code ${r.code} ; SHA-256 relu ${s?.sha256_out?.slice(0, 16)}… = source : ${ok} ; complet à l'image ${image} ; ${ms(r.duree)} ms`);
      if (!ok) console.log(r.stdout, r.stderr);
    }
    rmSync(dir, { recursive: true, force: true }); // images brutes (des centaines de Mo) : résumés gardés
  }

  // Changement de taille en cours d'émission : `N1` états dans la zone `za`, puis la zone `zb`
  // jusqu'au bout (même fichier, compteur continué), caméra fixe `cam` ; preuve de poursuite :
  // la seconde zone seule exige plus d'images après le changement.
  async function changement(nom, cam, za, zb, N1, N2, vitesse, c0) {
    const m = await instance();
    m.preparer(NOM, data);
    const va = m.demarrer(za[0], za[1], HZ, c0, vitesse);
    const a = etats(m, va, cam, za, N1);
    const vb = m.reprendre(zb[0], zb[1], HZ);
    const b = etats(m, vb, cam, zb, N2);
    controle(vb.file.manifest_id === va.file.manifest_id && vb.initial_counter === ((c0 + N1) >>> 0),
      `(${nom}) changement ${za.join("x")} (M ${va.module}, ${va.program}) vers ${zb.join("x")} (M ${vb.module}, ${vb.program}) : même manifeste, compteur continué (${vb.initial_counter})`);
    const complet = capture(`${nom}-changement`, cam, [a, b]);
    const seule = capture(`${nom}-seconde-taille-seule`, cam, [b]);
    for (const extra of [[], ["--realtime"]]) {
      const lib = extra.length ? "temps réel" : "hors ligne";
      const r1 = decoder(`${nom}-changement${extra.length ? "-tr" : ""}`, complet.dir, extra);
      const r2 = decoder(`${nom}-seule${extra.length ? "-tr" : ""}`, seule.dir, extra);
      const s1 = r1.resume, s2 = r2.resume;
      const ok1 = r1.code === 0 && s1 && s1.sha_match === true && s1.expected_match === true;
      const i1 = s1?.t_complete_ns != null ? s1.t_complete_ns / PERIODE_NS : null;
      const i2 = s2?.t_complete_ns != null ? s2.t_complete_ns / PERIODE_NS : null;
      controle(ok1, `(${nom}) ${lib} : ${complet.n} images (${N1} à la première taille) ; SHA-256 relu = source : ${ok1} ; complet à l'image ${i1} (soit ${i1 === null ? "?" : i1 - N1} images après le changement)`);
      const apres1 = i1 === null ? null : i1 - N1;
      const preuve = apres1 !== null && (i2 === null || i2 > apres1);
      controle(preuve, `(${nom}) ${lib} : seconde taille seule complète à l'image ${i2} ; avec la première taille, ${apres1} images après le changement suffisent : symboles d'avant le changement employés : ${preuve}`);
      if (!ok1) console.log(r1.stdout, r1.stderr);
    }
    for (const d of [complet.dir, seule.dir]) rmSync(d, { recursive: true, force: true });
  }
  // (c) canvas 1920 × 1080 (zone 1904 × 1064) puis 1280 × 720 (zone 1264 × 704), « Standard ».
  await changement("c", [2000, 1160], [1904, 1064], [1264, 704], 24, 160, 0, 0xfffffff0);
  // (d) comme un lecteur vidéo : émission commencée dans le cadre de la page (zone 1264 × 704),
  // puis passage en plein écran d'un écran 1920 × 1080 (zone 1904 × 1032 sous la barre de 32 px),
  // « Rapide » : le récepteur qui a commencé dans la page finit en plein écran.
  await changement("d", [1920, 1080], [1264, 704], [1904, 1032], 30, 160, 1, 0x0d0d0d0d);
}

console.log(echecs === 0 ? `web_tx ${mode} : tout concorde ; code 0` : `web_tx ${mode} : ${echecs} écart(s) ; code 1`);
process.exit(echecs === 0 ? 0 : 1);
