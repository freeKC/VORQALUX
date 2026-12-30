// Coût du récepteur WebAssembly (crates/web-rx) sous Node, mono-fil (QUAL-WEB-01, moitié calcul).
//
//   node research/tools/web_rx_mesure.mjs RX.wasm [--tx TX.wasm] [--lenteur F,F…] [JEU…]
//
// JEU : dossier vqlab-capture-1 (meta.json, frames.jsonl, luma.raw), par exemple produit par
// `vorqalux-lab fast-synth` (caméra SYNTHÉTIQUE vq-sim : perspective, flou, bruit, obturateur
// déroulant ; SIMULATION, non calibrée). --tx : ajoute des jeux « image directe » fabriqués en
// mémoire avec le module de l'émetteur Web (zone = image caméra moins 8 pixels de chaque côté,
// une image caméra toutes les 33,3 ms, un état toutes les 50 ms ; aucun effet optique).
//
// Pour chaque jeu, deux passes sur le même module :
//   1. toutes les images, dans l'ordre : durée par image et par étage (front, assemblage,
//      étalonnage, LDPC, transport ; horloge de l'hôte lue par le module entre les étages),
//      mémoire du module, image et instant de la complétion (accord donné à la question) ;
//   2. temps réel SIMULÉ : les images arrivent à leur horodatage ; pendant un décodage, seule la
//      plus récente attend (une nouvelle la remplace, sautée), comme le composant depuis le
//      2026-12-30 ; --sans-attente : toute image arrivée pendant un décodage est sautée ; durée de traitement = temps CPU mesuré du décodage × F (F = 1 : ce poste ;
//      F > 1 : appareil supposé F fois plus lent, HYPOTHÈSE). Rend les images traitées et
//      sautées et l'instant de la complétion.
// Durées murales de CE poste (Node, mono-fil) : pas une mesure sur téléphone ni dans un
// navigateur. Aucun fichier écrit. Code de retour : 0, ou 2 si un argument manque.
import { readFileSync, openSync, readSync, closeSync, existsSync } from "node:fs";
import { join, basename } from "node:path";
import { createHash } from "node:crypto";

const args = process.argv.slice(2);
const opt = (nom) => {
  const i = args.indexOf(nom);
  if (i < 0) return null;
  const v = args[i + 1];
  args.splice(i, 2);
  return v;
};
const cheminTx = opt("--tx");
const lenteurs = (opt("--lenteur") || "1,2,4").split(",").map(Number);
// --degrade PLAFOND,SAUT : dégradation du fil unique (plafond d'itérations LDPC, 0 = 50 ; saut du
// LDPC des types qui échouent, 1 ou 0) ; défaut : celle du module (20,1).
const degrade = opt("--degrade");
// --memoire OCTETS : en plus, fichier de cette taille émis par le module de l'émetteur Web (zone
// 1904 × 1064, image caméra 1920 × 1080, une image par état, image directe) jusqu'à la
// complétion : mémoire du module et stockage au plus haut (mémoire bornée, taille maximale).
const memoire = opt("--memoire");
const iAttente = args.indexOf("--sans-attente");
if (iAttente >= 0) args.splice(iAttente, 1);
const [cheminRx, ...jeux] = args;
if (!cheminRx) {
  console.error("usage : node research/tools/web_rx_mesure.mjs RX.wasm [--tx TX.wasm] [--lenteur F,F…] [JEU…]");
  process.exit(2);
}

const STAGES = ["front", "assemblage", "etalonnage", "ldpc", "transport", "total"];
const ms = (x) => (x == null || Number.isNaN(x) ? "-" : x.toFixed(1).replace(".", ","));
const quant = (v, p) => {
  if (!v.length) return NaN;
  const s = [...v].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor(s.length * p))];
};
const sha256 = (b) => createHash("sha256").update(b).digest("hex");

const moduleRx = await WebAssembly.compile(readFileSync(cheminRx));
const moduleTx = cheminTx ? await WebAssembly.compile(readFileSync(cheminTx)) : null;

/** Instance du récepteur : une session, fonctions d'appel. */
async function recepteur(maxFichier = 0) {
  const inst = await WebAssembly.instantiate(moduleRx, { vorqalux: { now_ms: () => performance.now() } });
  const x = inst.exports;
  const texte = () => new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.vq_rx_text_ptr(), x.vq_rx_text_len()));
  if (degrade) { const [c, k] = degrade.split(",").map(Number); x.vq_rx_degrade(c, k); }
  if (x.vq_rx_open(maxFichier) !== 1) throw new Error(texte());
  return {
    x,
    texte,
    etat() { if (x.vq_rx_status() !== 1) throw new Error(texte()); return JSON.parse(texte()); },
    /** Soumet un plan de luminance compact ; rend les durées par étage. */
    soumettre(luma, w, h, tsMs, perdues = 0) {
      const p = x.vq_rx_frame_buffer(luma.length);
      if (p === 0) throw new Error(texte());
      new Uint8Array(x.memory.buffer, p, luma.length).set(luma);
      const c0 = process.cpuUsage();
      const r = x.vq_rx_submit(1, w, h, 0, w, tsMs, perdues);
      const c = process.cpuUsage(c0);
      if (r !== 1) throw new Error(`image : code ${r} : ${texte()}`);
      // Durées murales par étage, puis temps CPU du processus pendant l'appel (ms).
      return [...STAGES.map((_, i) => x.vq_rx_timing(i)), (c.user + c.system) / 1000];
    },
    repondre(seq, oui) { return x.vq_rx_answer(seq, oui ? 1 : 0); },
    memoire() { return x.memory.buffer.byteLength; },
    /** Fichier remis (octets) et bilan de la remise. */
    exporter() {
      if (x.vq_rx_export_open() !== 1) throw new Error(texte());
      const parts = [];
      for (;;) {
        const n = x.vq_rx_export_read(1 << 20);
        if (n < 0) throw new Error(texte());
        if (n === 0) break;
        parts.push(new Uint8Array(x.memory.buffer, x.vq_rx_out_ptr(), n).slice());
      }
      if (x.vq_rx_export_finish() !== 1) throw new Error(texte());
      return { data: Buffer.concat(parts), bilan: JSON.parse(texte()) };
    },
  };
}

/** Jeu vqlab-capture-1 lu sur disque : liste d'images { ts (ms), perdues, lire() }. */
function jeuDisque(dir) {
  const meta = JSON.parse(readFileSync(join(dir, "meta.json"), "utf8"));
  const lignes = readFileSync(join(dir, "frames.jsonl"), "utf8").split("\n").filter((l) => l.trim() !== "");
  const fd = openSync(join(dir, "luma.raw"), "r");
  const n = meta.width * meta.height;
  const tampon = Buffer.alloc(n);
  const images = lignes.map((l) => {
    const f = JSON.parse(l);
    return {
      ts: f.sensor_timestamp_ns / 1e6,
      perdues: f.dropped_before || 0,
      lire() { readSync(fd, tampon, 0, n, f.luma_offset); return tampon; },
    };
  });
  let source = null;
  try { source = sha256(readFileSync(join(dir, "source_synth.bin"))); } catch { /* absent */ }
  let synth = null;
  try {
    const j = JSON.parse(readFileSync(join(dir, "synth.json"), "utf8"));
    synth = j.bilan || j;
  } catch { /* absent */ }
  return { nom: basename(dir), w: meta.width, h: meta.height, images, source, synth, fermer() { closeSync(fd); } };
}

/** Jeu « image directe » fabriqué avec le module de l'émetteur Web, en mémoire : chaque passe
 * relance la même émission (même fichier, même compteur initial) et rend les états à la demande. */
async function jeuDirect(cam, taille, secondes, parEtat = false) {
  const data = new Uint8Array(taille);
  let g = 0x5eb0c0de;
  for (let i = 0; i < taille; i += 1) { g ^= g << 13; g >>>= 0; g ^= g >>> 17; g ^= g << 5; g >>>= 0; data[i] = g & 0xff; }
  const zone = [cam[0] - 16, cam[1] - 16];
  let x = null, v = null, rang = -1;
  const texte = () => new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.vq_web_text_ptr(), x.vq_web_text_len()));
  async function demarrer() {
    const inst = await WebAssembly.instantiate(moduleTx, { vorqalux: { progress() {} } });
    x = inst.exports;
    const p = x.vq_web_input(taille);
    new Uint8Array(x.memory.buffer, p, taille).set(data);
    const nom = new TextEncoder().encode("mesure.bin");
    new Uint8Array(x.memory.buffer, x.vq_web_name(nom.length), nom.length).set(nom);
    if (x.vq_web_prepare() !== 1) throw new Error(texte());
    if (x.vq_web_start(zone[0], zone[1], 60, 0x13579bdf) !== 1) throw new Error(texte());
    v = JSON.parse(texte());
    rang = -1;
  }
  await demarrer();
  const image = Buffer.alloc(cam[0] * cam[1]);
  const images = [];
  const pas = parEtat ? 50 : 1000 / 30;
  for (let k = 0; k * pas < secondes * 1000; k += 1) {
    const t = k * pas;
    const voulu = Math.floor(t / 50);
    images.push({ ts: t + 1, perdues: 0, lire() {
      while (rang < voulu) {
        if (x.vq_web_next(1) !== 1) throw new Error(texte());
        rang += 1;
      }
      const e = new Uint8Array(x.memory.buffer, x.vq_web_frame_ptr(), x.vq_web_frame_len());
      const ox = 8 + v.origin_x, oy = 8 + v.origin_y;
      image.fill(0);
      for (let r = 0; r < v.frame_height; r += 1) image.set(e.subarray(r * v.frame_width, (r + 1) * v.frame_width), (oy + r) * cam[0] + ox);
      return image;
    } });
  }
  return { nom: `directe-${cam[0]}x${cam[1]}`, w: cam[0], h: cam[1], images, source: sha256(data),
    synth: { program: v.program, module: v.module, format: { width: v.frame_width, height: v.frame_height } },
    rejouer: demarrer, fermer() {} };
}

/** Passe 1 : toutes les images. */
async function passeComplete(jeu) {
  const rx = await recepteur();
  const durees = [...STAGES, "cpu"].map(() => []);
  let complet = null;
  let memMax = rx.memoire();
  let question = null;
  for (let i = 0; i < jeu.images.length; i += 1) {
    const im = jeu.images[i];
    const d = rx.soumettre(im.lire(), jeu.w, jeu.h, im.ts, im.perdues);
    d.forEach((v, k) => durees[k].push(v));
    memMax = Math.max(memMax, rx.memoire());
    const e = rx.etat();
    if (e.phase === "question") { question = question ?? i; rx.repondre(e.question.seq, true); }
    if (e.phase === "complete") { complet = { image: i, ts: im.ts - jeu.images[0].ts, etat: e }; break; }
  }
  const e = rx.etat();
  let remise = null;
  if (e.phase === "complete") {
    const { data, bilan } = rx.exporter();
    remise = { ok: bilan.verified && (!jeu.source || sha256(data) === jeu.source), octets: data.length };
  }
  return { durees, complet, question, memMax, e, remise, stockage: e.storage_bytes };
}

/** Passe 2 : temps réel simulé, sauts d'images quand le décodage est en retard. */
async function passeTempsReel(jeu, lenteur) {
  if (jeu.rejouer) await jeu.rejouer();
  const rx = await recepteur();
  let libre = -Infinity;
  let traitees = 0, sautees = 0, perduesDepuis = 0;
  let complet = null, attend = null;
  const t0 = jeu.images[0].ts;
  const traiter = (im, debut) => {
    // Coût : temps CPU du processus pendant le décodage (moins sensible que la durée murale aux
    // autres travaux du poste), multiplié par la lenteur supposée.
    const d = rx.soumettre(im.lire(), jeu.w, jeu.h, im.ts, perduesDepuis + im.perdues);
    const e = rx.etat();
    if (e.phase === "question") rx.repondre(e.question.seq, true);
    libre = debut + d[6] * lenteur;
    perduesDepuis = 0;
    traitees += 1;
    if (e.phase === "complete") complet = (libre - t0) / 1000;
  };
  for (const im of jeu.images) {
    if (attend && libre <= im.ts) { const a = attend; attend = null; traiter(a, libre); }
    if (complet !== null) break;
    if (im.ts >= libre) { traiter(im, im.ts); if (complet !== null) break; continue; }
    const perdue = iAttente >= 0 ? im : attend;
    if (perdue) { sautees += 1; perduesDepuis += 1 + perdue.perdues; }
    if (iAttente < 0) attend = im;
  }
  const types = rx.etat().states.by_type.map((t) => `${t.type} ${t.blocks_decoded}/${t.blocks} (${t.states} états)`).join(", ");
  return { traitees, sautees, complet, types };
}

console.log(`node ${process.version} ; récepteur ${cheminRx} (${readFileSync(cheminRx).length} octets)${cheminTx ? ` ; émetteur ${cheminTx}` : ""} ; dégradation ${degrade || "du module (20,1)"}`);
const tous = [];
for (const d of jeux) {
  if (!existsSync(join(d, "meta.json"))) { console.error(`jeu illisible : ${d}`); process.exit(2); }
  tous.push(() => jeuDisque(d));
}
if (moduleTx) {
  for (const cam of [[1280, 720], [1920, 1080], [3840, 2160]]) tous.push(() => jeuDirect(cam, 1 << 20, 40));
}
if (moduleTx && memoire) {
  const taille = Number(memoire);
  const jeu = await jeuDirect([1920, 1080], taille, Math.ceil(taille / 1024 / 150) + 60, true);
  const rx = await recepteur();
  let memMax = 0, stockMax = 0, n = 0, e = null;
  const t0 = performance.now();
  for (const im of jeu.images) {
    rx.soumettre(im.lire(), jeu.w, jeu.h, im.ts, 0);
    n += 1;
    memMax = Math.max(memMax, rx.memoire());
    if (n % 20 === 0 || n < 10) {
      e = rx.etat();
      if (e.phase === "question") rx.repondre(e.question.seq, true);
      stockMax = Math.max(stockMax, e.storage_bytes);
      if (e.phase === "complete") break;
    }
  }
  e = rx.etat();
  stockMax = Math.max(stockMax, e.storage_bytes);
  let remise = "-";
  if (e.phase === "complete") {
    const { data, bilan } = rx.exporter();
    remise = bilan.verified && sha256(data) === jeu.source ? `SHA-256 égal à la source (${data.length} octets)` : "ÉCART";
    memMax = Math.max(memMax, rx.memoire());
  }
  console.log(`\n== mémoire : fichier de ${taille} octets, ${n} images (une par état, 1920x1080, image directe) en ${((performance.now() - t0) / 1000).toFixed(0)} s ; phase ${e.phase} ; remise ${remise}`);
  console.log(`  mémoire du module au plus haut ${(memMax / 1048576).toFixed(1).replace(".", ",")} Mio ; stockage au plus haut ${(stockMax / 1048576).toFixed(1).replace(".", ",")} Mio (relevé toutes les 20 images)`);
}
for (const fabrique of tous) {
  const jeu = await fabrique();
  const s = jeu.synth;
  const fmt = s && (s.format || {});
  console.log(`\n== ${jeu.nom} : image ${jeu.w}x${jeu.h}, ${jeu.images.length} images${s ? `, trame ${fmt.width}x${fmt.height} M ${fmt.module ?? s.module}, programme ${s.program ?? "-"}${s.scale ? `, échelle ${s.scale}` : ""}` : ""}`);
  const p = await passeComplete(jeu);
  const tot = p.durees[6];
  console.log(`  passe complète : ${[...STAGES, "cpu"].map((n, k) => `${n} ${ms(quant(p.durees[k], 0.5))}/${ms(quant(p.durees[k], 0.95))}`).join(" ; ")} (ms, médiane/95e centile ; durées murales, puis temps CPU)`);
  console.log(`  temps CPU par image : max ${ms(Math.max(...tot))} ms ; images sous 33,3 ms : ${(100 * tot.filter((v) => v <= 1000 / 30).length / tot.length).toFixed(0)} % ; sous 50 ms : ${(100 * tot.filter((v) => v <= 50).length / tot.length).toFixed(0)} %`);
  const e = p.e;
  console.log(`  images verrouillées ${e.frames.locked}/${e.frames.submitted}, avec bandeau ${e.frames.banner} ; états ${e.states.decoded} (LDPC sauté ${e.states.ldpc_skipped}), blocs ${e.states.blocks_decoded}/${e.states.blocks} ; question à l'image ${p.question} ; complet : ${p.complet ? `image ${p.complet.image} (${(p.complet.ts / 1000).toFixed(2).replace(".", ",")} s)` : "NON"} ; remise ${p.remise ? (p.remise.ok ? `SHA-256 égal à la source (${p.remise.octets} octets)` : "ÉCART") : "-"}`);
  console.log(`  mémoire du module : ${(p.memMax / 1048576).toFixed(1).replace(".", ",")} Mio au plus ; stockage en fin : ${(p.stockage / 1048576).toFixed(2).replace(".", ",")} Mio`);
  for (const f of lenteurs) {
    const r = await passeTempsReel(jeu, f);
    console.log(`  temps réel simulé ×${f} : ${r.traitees} images traitées, ${r.sautees} sautées ; complet ${r.complet === null ? "NON (fin du jeu)" : `en ${r.complet.toFixed(2).replace(".", ",")} s`} ; ${r.types}`);
  }
  jeu.fermer();
}
