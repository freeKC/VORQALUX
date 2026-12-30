// Contrôles du récepteur WebAssembly (crates/web-rx, IND-I3-01, IND-I3-03) sous Node, sans
// dépendance npm.
//
//   node tools/web_rx.mjs controle RX.wasm TX.wasm
//     (a) le module de réception reconstruit un fichier émis par le module de l'émetteur Web
//         (crates/web-tx, branche de l'émetteur Web) : SHA-256 du fichier remis égal à celui de
//         la source, aussi après un changement de taille de trame en cours d'émission
//         (`vq_web_restart`) ; SIMULATION « image directe » : caméra fixe, une image caméra
//         toutes les 33,3 ms, un état toutes les 50 ms, pixels de la trame copiés tels quels ;
//     interface : seule importation `vorqalux.now_ms` ; question avant toute écriture (stockage
//         vide), réponse à une question remplacée refusée, refus (« Refuser ») sans nouvelle
//         question ni écriture, fichier trop gros (session bornée) annoncé par son nom sans
//         question ni écriture, images RGBA et BGRA (pas de rangée élargi) et plan Y décalé
//         (disposition d'une VideoFrame I420) décodés comme la luminance, refus propres sans
//         piège (tampon nul ou trop grand, dimensions, bornes, format, remise avant la fin) ;
//     protocole du Worker : le moteur de web/receiver/vorqalux-receiver.js (createEngine, le
//         code exécuté dans le Worker du composant) ouvre une session, décode, transmet la
//         question, l'accord, remet le fichier en Blob (SHA-256 égal) ; une image d'une session
//         close est ignorée ; après un piège du module (simulé), l'erreur est fatale et la
//         session suivante repart sur une instance neuve ;
//     refus gardé par la page et rejoué à l'ouverture d'une session ; nom hostile (`rapport` +
//         U+202E + `gpj.exe`) assaini partout ;
//     petits contenus (ADR 0022) : 55 octets et 10 Kio reconstruits avant 1 024 symboles lus, SHA-256
//         égal ;
//     texte ou lien reçu (ADR 0019) : réponse de `vq_rx_classify_delivered` transmise avec le fichier ;
//         échec ou piège de la classification : fichier remis quand même, sans elle ;
//     règles pures du composant : écran d'un texte ou d'un lien (deliveredView), cadre de visée sur l'image (containRect), pourcentage jamais à
//         100 avant la fin (percentOf), politique de verrouillage des réglages de la caméra
//         (LockPolicy), pose et gain d'une webcam (webcamSettings), diagnostic sans identifiant de caméra (publicSettings), voie
//         d'enregistrement (saveWay).
//
//   node tools/web_rx.mjs y4m TX.wasm SORTIE.y4m [--taille OCTETS] [--cam LxH] [--secondes S] [--nom-hostile] [--contenu petit|texte|lien]
//     Vidéo Y4M (I420, 30 i/s ; défaut 1920 × 1080, trame 1904 × 1064 au programme complet, c6
//     compris) pour la fausse caméra de Chrome (--use-file-for-fake-video-capture) : 1 s noire
//     (recherche), puis la trame de l'émetteur Web (zone = image moins 8 pixels de chaque côté),
//     un état toutes les 50 ms. --nom-hostile : fichier nommé `rapport` + U+202E + `gpj.exe`. Rend
//     sur la sortie standard le JSON du fichier émis (nom, taille, SHA-256). Aucune image n'est
//     affichée. --contenu : petit contenu du contrôle de page (`petit` : 10 Kio ; `texte` : 55 octets,
//     balises HTML et U+202E ; `lien` : une adresse http), image 1280 × 720 et 0,8 s de signal par
//     défaut : la boucle ne porte que 16 états, trop peu pour réunir les 1 024 symboles d'un chunk.
//
//   node tools/web_rx.mjs corpus RX.wasm DOSSIER
//     Corpus commun du croisement des liaisons (N3) : les images de DOSSIER (écrites par
//     `cargo run -p vorqalux-capi-rx --example corpus_n3 -- DOSSIER`), les mêmes que pour Rust, C et
//     le SDK Kotlin, sont jouées par le module de réception et comparées à la référence figée
//     crates/capi/testsupport/corpus_n3.txt : SHA-256 des images ; après chaque image, cumul des
//     états décodés, des blocs affichés et des blocs décodés ; après la fin du flux
//     (`vq_rx_finish`), les six empreintes de décodage (`vq_rx_fingerprint`) ; fichier reçu.
//
// Code de retour : 0 si tout concorde, 1 sinon, 2 si les arguments ou fichiers sont illisibles.
import { readFileSync, openSync, readSync, writeSync, closeSync } from "node:fs";
import { createHash } from "node:crypto";
import { fileURLToPath, pathToFileURL } from "node:url";

const [mode, ...reste] = process.argv.slice(2);
const opt = (nom, defaut) => {
  const i = reste.indexOf(nom);
  if (i < 0) return defaut;
  const v = reste[i + 1];
  reste.splice(i, 2);
  return v;
};
if (!["controle", "y4m", "corpus"].includes(mode)) {
  console.error("usage : node tools/web_rx.mjs controle RX.wasm TX.wasm\n"
    + "        node tools/web_rx.mjs corpus RX.wasm DOSSIER\n"
    + "        node tools/web_rx.mjs y4m TX.wasm SORTIE.y4m [--taille OCTETS] [--cam LxH] [--secondes S] [--nom-hostile] [--contenu petit|texte|lien]");
  process.exit(2);
}

let echecs = 0;
const controle = (ok, message) => {
  console.log(`${ok ? "OK    " : "ÉCHEC "} ${message}`);
  if (!ok) echecs += 1;
};
const sha256 = (b) => createHash("sha256").update(b).digest("hex");
const lire = (chemin) => {
  try {
    return readFileSync(chemin);
  } catch (e) {
    console.error(`lecture impossible : ${e.message}`);
    process.exit(2);
  }
};

/** Fichier d'essai : xorshift32, octet de poids faible (même générateur que tools/web_tx.mjs). */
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

/** Émetteur Web (module crates/web-tx) : une émission par instance. */
async function emetteur(moduleTx, nom, data) {
  const inst = await WebAssembly.instantiate(moduleTx, { vorqalux: { progress() {} } });
  const x = inst.exports;
  const texte = () => new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.vq_web_text_ptr(), x.vq_web_text_len()));
  const p = x.vq_web_input(data.length);
  if (p === 0) throw new Error(texte());
  new Uint8Array(x.memory.buffer, p, data.length).set(data);
  const n = new TextEncoder().encode(nom);
  new Uint8Array(x.memory.buffer, x.vq_web_name(n.length), n.length).set(n);
  if (x.vq_web_prepare() !== 1) throw new Error(texte());
  const info = JSON.parse(texte());
  let v = null;
  return {
    info,
    demarrer(w, h, compteur) {
      if (x.vq_web_start(w, h, 60, compteur >>> 0) !== 1) throw new Error(texte());
      v = JSON.parse(texte());
      return v;
    },
    reprendre(w, h) {
      if (x.vq_web_restart(w, h, 60) !== 1) throw new Error(texte());
      v = JSON.parse(texte());
      return v;
    },
    /** État suivant (luminance) et sa trame. */
    suivant() {
      if (x.vq_web_next(1) !== 1) throw new Error(texte());
      return { img: new Uint8Array(x.memory.buffer, x.vq_web_frame_ptr(), x.vq_web_frame_len()).slice(), v };
    },
  };
}

/** Image caméra `cam` : zone centrée (zone = `zone`), trame à son origine, fond noir. */
function camera(cam, zone, etat, image = new Uint8Array(cam[0] * cam[1])) {
  image.fill(0);
  const { img, v } = etat;
  const ox = Math.floor((cam[0] - zone[0]) / 2) + v.origin_x;
  const oy = Math.floor((cam[1] - zone[1]) / 2) + v.origin_y;
  for (let r = 0; r < v.frame_height; r += 1) image.set(img.subarray(r * v.frame_width, (r + 1) * v.frame_width), (oy + r) * cam[0] + ox);
  return image;
}

/** Petits contenus du contrôle de page (`y4m --contenu`), repris par le mode `controle`. */
const CONTENUS = {
  petit: { nom: "petit.bin", data: fichier(10240, 0x0f4ce) },
  texte: { nom: "partage.txt", data: new TextEncoder().encode("<img src=x onerror=alert(1)> \u202Eété & <b>gras</b>\nfin") },
  lien: { nom: "partage.txt", data: new TextEncoder().encode("http://www.ExampIe.test/Page?x=1&y=%3Cb%3E#fin\n") },
};

if (mode === "y4m") {
  const [cheminTx, sortie] = reste;
  const genre = opt("--contenu", null);
  const contenu = genre === null ? null : CONTENUS[genre];
  const taille = contenu ? contenu.data.length : Number(opt("--taille", "65536"));
  const cam = (opt("--cam", contenu ? "1280x720" : "1920x1080")).split("x").map(Number);
  const iH = reste.indexOf("--nom-hostile");
  const nom = contenu ? contenu.nom : iH >= 0 ? "rapport\u202Egpj.exe" : "camera-web.bin";
  if (iH >= 0) reste.splice(iH, 1);
  const secondes = Number(opt("--secondes", contenu ? "0.8" : "6"));
  if (!cheminTx || !sortie || !(taille > 0) || cam.length !== 2 || contenu === undefined) {
    console.error("usage : node tools/web_rx.mjs y4m TX.wasm SORTIE.y4m [--taille OCTETS] [--cam LxH] [--secondes S] [--nom-hostile] [--contenu petit|texte|lien]");
    process.exit(2);
  }
  const moduleTx = await WebAssembly.compile(lire(cheminTx));
  const data = contenu ? contenu.data : fichier(taille, 0x0f4ce);
  const tx = await emetteur(moduleTx, nom, data);
  const zone = [cam[0] - 16, cam[1] - 16];
  const v = tx.demarrer(zone[0], zone[1], 0x2a2a2a2a);
  const fd = openSync(sortie, "w");
  writeSync(fd, Buffer.from(`YUV4MPEG2 W${cam[0]} H${cam[1]} F30:1 Ip A1:1 C420jpeg\n`, "latin1"));
  const chroma = Buffer.alloc((cam[0] / 2) * (cam[1] / 2) * 2, 128);
  const noir = new Uint8Array(cam[0] * cam[1]);
  const image = new Uint8Array(cam[0] * cam[1]);
  const entete = Buffer.from("FRAME\n", "latin1");
  let rang = -1;
  let etat = null;
  let n = 0;
  for (let k = 0; k < 30; k += 1, n += 1) writeSync(fd, entete), writeSync(fd, noir), writeSync(fd, chroma);
  for (let k = 0; k * 1000 / 30 < secondes * 1000; k += 1, n += 1) {
    const voulu = Math.floor((k * 1000 / 30) / 50);
    while (rang < voulu) { etat = tx.suivant(); rang += 1; }
    writeSync(fd, entete);
    writeSync(fd, camera(cam, zone, etat, image));
    writeSync(fd, chroma);
  }
  closeSync(fd);
  console.log(JSON.stringify({ name: nom, size: taille, sha256: sha256(data), frames: n,
    camera: cam, frame: [v.frame_width, v.frame_height], module: v.module, program: v.program, states: rang + 1,
    ...(contenu ? { contenu: genre, text: genre === "petit" ? null : new TextDecoder().decode(data) } : {}) }));
  process.exit(0);
}

// ---------------------------------------------------------------------- controle et corpus
const [cheminRx, cheminTx] = reste; // corpus : dossier des images à la place de l'émetteur
if (!cheminRx || !cheminTx) {
  console.error(`usage : node tools/web_rx.mjs ${mode} RX.wasm ${mode === "corpus" ? "DOSSIER" : "TX.wasm"}`);
  process.exit(2);
}
const octetsRx = lire(cheminRx);
const moduleRx = await WebAssembly.compile(octetsRx);
const moduleTx = mode === "corpus" ? null : await WebAssembly.compile(lire(cheminTx));
console.log(`node ${process.version} ; récepteur ${cheminRx} : ${octetsRx.length} octets ; ${mode === "corpus" ? "images" : "émetteur"} ${cheminTx}`);
const imports = WebAssembly.Module.imports(moduleRx);
controle(imports.length === 1 && imports[0].module === "vorqalux" && imports[0].name === "now_ms" && imports[0].kind === "function",
  `importations du récepteur : ${JSON.stringify(imports)}`);

/** Instance du récepteur et fonctions d'appel ; `corpus` : LDPC complet, aucun type sauté, empreintes du décodage. */
async function recepteur(maxFichier = 0, corpus = false) {
  const inst = await WebAssembly.instantiate(moduleRx, { vorqalux: { now_ms: () => performance.now() } });
  const x = inst.exports;
  const texte = () => new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.vq_rx_text_ptr(), x.vq_rx_text_len()));
  if (corpus) x.vq_rx_degrade(0, 0), x.vq_rx_fingerprint(1);
  if (x.vq_rx_open(maxFichier) !== 1) throw new Error(texte());
  const etat = () => { if (x.vq_rx_status() !== 1) throw new Error(texte()); return JSON.parse(texte()); };
  return {
    x, texte, etat,
    /** Écrit `octets` dans le tampon d'image et soumet ; rend le code. */
    soumettre(octets, fmt, w, h, decalage, pas, ts, perdues = 0) {
      const p = x.vq_rx_frame_buffer(octets.length);
      if (p === 0) return -100;
      new Uint8Array(x.memory.buffer, p, octets.length).set(octets);
      return x.vq_rx_submit(fmt, w, h, decalage, pas, ts, perdues);
    },
    exporter() {
      if (x.vq_rx_export_open() !== 1) throw new Error(texte());
      const info = JSON.parse(texte());
      const parts = [];
      for (;;) {
        const n = x.vq_rx_export_read(100_000);
        if (n < 0) throw new Error(texte());
        if (n === 0) break;
        parts.push(new Uint8Array(x.memory.buffer, x.vq_rx_out_ptr(), n).slice());
      }
      if (x.vq_rx_export_finish() !== 1) throw new Error(texte());
      return { info, data: Buffer.concat(parts), bilan: JSON.parse(texte()) };
    },
  };
}

if (mode === "corpus") {
  const reference = new Map(lire(new URL("../crates/capi/testsupport/corpus_n3.txt", import.meta.url)).toString("utf8")
    .split("\n").filter((l) => l && !l.startsWith("#")).map((l) => [l.slice(0, l.indexOf(" ")), l.slice(l.indexOf(" ") + 1)]));
  const cas = [...new Set([...reference.keys()].map((k) => k.slice(0, k.indexOf("."))))];
  const EMPREINTES = ["states", "blocks_shown", "blocks_decoded", "decode_sha256", "blocks_sha256", "states_sha256"];
  controle(cas.length > 0, `référence : ${cas.length} cas (${cas.join(", ")})`);
  for (const id of cas) {
    const attendu = (cle) => {
      const v = reference.get(`${id}.${cle}`);
      if (v === undefined) throw new Error(`référence sans ${id}.${cle}`);
      return v;
    };
    const chemin = `${cheminTx}/${id}.vqframes`;
    const somme = createHash("sha256");
    const rx = await recepteur(0, true);
    const cumul = [];
    let fd;
    try {
      fd = openSync(chemin, "r");
    } catch (e) {
      console.error(`lecture impossible : ${e.message}`);
      process.exit(2);
    }
    const entete = Buffer.alloc(16);
    if (readSync(fd, entete, 0, 16, null) !== 16 || entete.toString("latin1", 0, 8) !== "VQFRAMES") throw new Error(`${chemin} : pas un fichier vqframes`);
    somme.update(entete);
    const [w, h] = [entete.readUInt32LE(8), entete.readUInt32LE(12)];
    const image = Buffer.alloc(w * h);
    // Mêmes instants que les autres liaisons (une image toutes les 8,333333 ms). L'accord n'est donné
    // qu'après la dernière image : le module ne décode plus rien une fois le fichier publié.
    for (let i = 0; ; i += 1) {
      const lus = readSync(fd, image, 0, image.length, null);
      if (lus === 0) break;
      if (lus !== image.length) throw new Error(`${chemin} : image ${i} tronquée`);
      somme.update(image);
      if (rx.soumettre(image, 1, w, h, 0, w, i * 8.333333) !== 1) throw new Error(`image ${i} : ${rx.texte()}`);
      const s = rx.etat().states;
      cumul.push(`${s.decoded}/${s.blocks}/${s.blocks_decoded}`);
    }
    closeSync(fd);
    controle(somme.digest("hex") === attendu("images_sha256") && String(cumul.length) === attendu("images"),
      `${id} : ${cumul.length} images ${w}x${h}, SHA-256 de la référence`);
    const veut = attendu("cumul_par_image").split(" ");
    const ecart = veut.findIndex((v, i) => v !== cumul[i]);
    controle(veut.length === cumul.length && ecart < 0, `${id} : états/blocs affichés/blocs décodés après chaque image, dernier cumul ${cumul.at(-1)}`
      + (ecart < 0 ? "" : ` ; premier écart à l'image ${ecart} : ${cumul[ecart]}, référence ${veut[ecart]}`));
    if (rx.x.vq_rx_finish() !== 1) throw new Error(`fin du flux : ${rx.texte()}`);
    const q = rx.etat();
    const f = q.fingerprint || {};
    const autres = EMPREINTES.filter((c) => String(f[c]) !== attendu(c));
    controle(autres.length === 0, `${id} : six empreintes de décodage après la fin du flux, ${f.states} états, ${f.blocks_decoded}/${f.blocks_shown} blocs, decode ${String(f.decode_sha256).slice(0, 16)}…`
      + autres.map((c) => ` ; ${c} ${f[c]}, référence ${attendu(c)}`).join(""));
    if (q.phase === "question") rx.x.vq_rx_answer(q.question.seq, 1);
    const fin = rx.etat();
    const r = fin.phase === "complete" ? rx.exporter() : null;
    controle(q.phase === "question" && r && r.bilan.verified && r.info.name === attendu("nom")
      && String(r.data.length) === attendu("taille") && sha256(r.data) === attendu("sha256"),
      `${id} : question après la fin du flux (phase ${q.phase}), puis fichier reçu (phase ${fin.phase}), nom, taille et SHA-256 de la référence`);
  }
  console.log(echecs === 0 ? "web_rx corpus : tout concorde ; code 0" : `web_rx corpus : ${echecs} écart(s) ; code 1`);
  process.exit(echecs === 0 ? 0 : 1);
}

/**
 * Réception d'une émission : images caméra toutes les 33,3 ms (état toutes les 50 ms), accord à
 * la question ; `plan` : liste de [zone, nombre d'états] (le second segment et les suivants
 * reprennent l'émission, `vq_web_restart`). Rend le bilan.
 */
async function aller(nom, taille, cam, plan, opts = {}) {
  const data = opts.data || fichier(taille);
  const tx = await emetteur(moduleTx, nom, data);
  const rx = await recepteur(opts.max || 0);
  const image = new Uint8Array(cam[0] * cam[1]);
  let t = 0, question = null, stockageAvant = null, complet = null, images = 0, etats = 0;
  const trames = [];
  for (let s = 0; s < plan.length && complet === null; s += 1) {
    const [zone, nEtats] = plan[s];
    const v = s === 0 ? tx.demarrer(zone[0], zone[1], 0x7777aaaa) : tx.reprendre(zone[0], zone[1]);
    trames.push(`${zone.join("x")} → ${v.frame_width}x${v.frame_height} M ${v.module} ${v.program}`);
    let fin = t + nEtats * 50;
    let rang = -1, etat = null;
    const debut = t;
    for (; t < fin && complet === null; t += 1000 / 30) {
      const voulu = Math.floor((t - debut) / 50);
      while (rang < voulu) { etat = tx.suivant(); rang += 1; etats += 1; }
      const r = rx.soumettre(camera(cam, zone, etat, image), 1, cam[0], cam[1], 0, cam[0], t + 1, 0);
      if (r !== 1) throw new Error(`image : ${r} ${rx.texte()}`);
      images += 1;
      const e = rx.etat();
      if (e.phase === "question" && question === null) {
        question = e.question;
        stockageAvant = e.storage_bytes;
        if (!opts.refuser) rx.x.vq_rx_answer(e.question.seq, 1);
      }
      if (e.phase === "complete") complet = { images, s };
      if (opts.surImage) opts.surImage(rx, e);
    }
  }
  const e = rx.etat();
  let remise = null;
  if (e.phase === "complete") remise = rx.exporter();
  return { data, tx, rx, e, question, stockageAvant, complet, images, etats, trames, remise };
}

// (a) Aller-retour : une taille.
{
  const r = await aller("essai-web.bin", 300_000, [1280, 720], [[[1264, 704], 400]]);
  const ok = r.complet && r.remise && r.remise.bilan.verified && sha256(r.remise.data) === sha256(r.data)
    && r.remise.info.name === "essai-web.bin" && r.remise.info.size === 300_000;
  controle(ok, `(a) 300 000 octets, trame ${r.trames[0]} dans une image 1280x720 : question « ${r.question?.name} » (${r.question?.size} octets) avec un stockage de ${r.stockageAvant} octet(s), fichier reconstruit à l'image ${r.complet?.images} (${r.etats} états émis), SHA-256 remis ${r.remise ? sha256(r.remise.data).slice(0, 16) : "-"}… = source : ${!!ok}`);
  controle(r.stockageAvant === 0, `(a) rien n'est écrit avant l'accord (stockage ${r.stockageAvant} octet(s) à la question)`);
}
// (a) Changement de taille en cours d'émission : la réception poursuit le même fichier.
{
  const cam = [2000, 1160];
  const N1 = 36;
  const r = await aller("essai-web.bin", 300_000, cam, [[[1904, 1064], N1], [[1264, 704], 600]]);
  const seule = await aller("essai-web.bin", 300_000, cam, [[[1264, 704], 600]]);
  const ok = r.complet && r.remise && r.remise.bilan.verified && sha256(r.remise.data) === sha256(r.data);
  const apres = r.complet ? r.complet.images - Math.ceil(N1 * 50 / (1000 / 30)) : null;
  controle(ok && r.complet.s === 1, `(a) changement de taille (${r.trames.join(" puis ")}) : fichier reconstruit, SHA-256 égal : ${!!ok}, complet ${apres} images après le changement`);
  controle(ok && seule.complet && apres < seule.complet.images,
    `(a) symboles d'avant le changement employés : ${apres} images après le changement contre ${seule.complet?.images} pour la seconde taille seule`);
}
// Petits contenus (ADR 0022), puis texte ou lien reconnu par le cœur (ADR 0019).
{
  const { x, etat } = await recepteur();
  controle(x.vq_rx_abi() === 3 && x.vq_rx_classify_delivered() < 0 && !("fingerprint" in etat()),
    `interface ${x.vq_rx_abi()} ; aucune classification avant la fin d'une réception ; pas d'empreintes sans activation`);
  const attendus = {
    petit: { besoin: 40, json: { kind: "file" } },
    texte: { besoin: 1, json: { kind: "text", text: "<img src=x onerror=alert(1)> \u202Eété & <b>gras</b>\nfin",
      display: "<img src=x onerror=alert(1)> \uFFFDété & <b>gras</b>\nfin" } },
    lien: { besoin: 1, json: { kind: "link", url: "http://www.ExampIe.test/Page?x=1&y=%3Cb%3E#fin", host: "www.exampie.test" } },
  };
  for (const [genre, a] of Object.entries(attendus)) {
    const { nom, data } = CONTENUS[genre];
    const r = await aller(nom, data.length, [1280, 720], [[[1264, 704], 200]], { data });
    const f = r.e.file || {};
    const lus = r.e.transport.symbols;
    controle(r.complet && r.remise && r.remise.bilan.verified && sha256(r.remise.data) === sha256(data) && f.symbols_needed === a.besoin
      && f.symbols_useful === a.besoin && lus < 1024,
      `petit contenu « ${genre} » : ${data.length} octets reconstruits à l'image ${r.complet?.images} (${lus} symboles lus, moins que les 1 024 d'un chunk), ${f.symbols_useful}/${f.symbols_needed} symboles à réunir, SHA-256 égal`);
    const code = r.rx.x.vq_rx_classify_delivered();
    const j = code === 1 ? JSON.parse(r.rx.texte()) : {};
    const memes = Object.keys(j).length === Object.keys(a.json).length + 1 && Object.entries(a.json).every(([k, v]) => j[k] === v);
    controle(j.schema === "vorqalux-delivered-1" && memes, `« ${genre} » classé par le cœur : ${JSON.stringify(j)}`);
  }
}
// Refus : plus de question pour ce fichier, rien n'est écrit.
{
  let questions = 0;
  const r = await aller("refus.bin", 100_000, [1280, 720], [[[1264, 704], 200]], { refuser: true, surImage(rx, e) {
    if (e.phase === "question") { questions += 1; rx.x.vq_rx_answer(e.question.seq, 0); }
  } });
  controle(questions === 1 && r.e.phase === "searching" && r.e.storage_bytes === 0 && r.e.refused === 1 && !r.complet,
    `« Refuser » : ${questions} question, phase ${r.e.phase}, stockage ${r.e.storage_bytes} octet(s), ${r.images} images`);
}
// Fichier trop gros pour la session (taille maximale 65 536 octets).
{
  const r = await aller("gros.bin", 100_000, [1280, 720], [[[1264, 704], 60]], { max: 65536 });
  const tb = r.e.too_big;
  controle(r.question === null && r.e.phase === "too_big" && tb && tb.name === "gros.bin" && tb.size === 100_000 && tb.max === 65536 && r.e.storage_bytes === 0,
    `fichier trop gros : phase ${r.e.phase}, « ${tb?.name} » ${tb?.size} octets pour ${tb?.max} au plus, aucune question, stockage ${r.e.storage_bytes} octet(s)`);
}
// Formats de pixels : RGBA, BGRA à pas élargi, plan Y décalé (I420) : mêmes états que la luminance.
{
  const cam = [1280, 720], zone = [1264, 704];
  const data = fichier(50_000, 3);
  const empreinte = async (fmt) => {
    const tx = await emetteur(moduleTx, "rgba.bin", data);
    tx.demarrer(zone[0], zone[1], 5);
    const rx = await recepteur();
    for (let i = 0; i < 16; i += 1) {
      const l = camera(cam, zone, tx.suivant());
      let buf, code, dec = 0, pas;
      if (fmt === "luma") { buf = l; code = 1; pas = cam[0]; }
      else if (fmt === "i420") {
        pas = cam[0] + 64; dec = 0; code = 1;
        buf = new Uint8Array(pas * cam[1] + (cam[0] / 2) * (cam[1] / 2) * 2).fill(128);
        for (let r = 0; r < cam[1]; r += 1) buf.set(l.subarray(r * cam[0], (r + 1) * cam[0]), r * pas);
      } else {
        const bpp = 4;
        pas = cam[0] * bpp + (fmt === "bgra" ? 32 : 0);
        dec = 12; code = fmt === "rgba" ? 4 : 5;
        buf = new Uint8Array(dec + pas * cam[1]);
        for (let r = 0; r < cam[1]; r += 1) for (let c = 0; c < cam[0]; c += 1) {
          const v = l[r * cam[0] + c], o = dec + r * pas + c * bpp;
          buf[o] = v; buf[o + 1] = v; buf[o + 2] = v; buf[o + 3] = 255;
        }
      }
      if (rx.soumettre(buf, code, cam[0], cam[1], dec, pas, 50 * i + 1) !== 1) throw new Error(rx.texte());
    }
    const e = rx.etat();
    return `${e.states.decoded}/${e.states.blocks_decoded}/${e.transport.symbols}`;
  };
  const v = {};
  for (const f of ["luma", "rgba", "bgra", "i420"]) v[f] = await empreinte(f);
  controle(new Set(Object.values(v)).size === 1 && v.luma !== "0/0/0",
    `formats de pixels (états/blocs/symboles) : ${JSON.stringify(v)}`);
}
// Refus propres, sans piège.
{
  const rx = await recepteur();
  const x = rx.x;
  const r = [];
  r.push(["tampon nul", x.vq_rx_frame_buffer(0) === 0]);
  r.push(["tampon trop grand", x.vq_rx_frame_buffer(64 * 1024 * 1024) === 0]);
  const p = x.vq_rx_frame_buffer(1280 * 720);
  r.push(["image 5000 de large", x.vq_rx_submit(1, 5000, 720, 0, 5000, 1, 0) < 0]);
  r.push(["image hors du tampon", x.vq_rx_submit(1, 1280, 720, 1, 1280, 1, 0) < 0]);
  r.push(["pas trop court", x.vq_rx_submit(1, 1280, 720, 0, 100, 1, 0) < 0]);
  r.push(["format inconnu", x.vq_rx_submit(3, 1280, 720, 0, 1280, 1, 0) < 0]);
  r.push(["RGBA plus grand que le tampon", x.vq_rx_submit(4, 1280, 720, 0, 5120, 1, 0) < 0]);
  r.push(["réponse sans question", x.vq_rx_answer(7, 1) < 0]);
  r.push(["remise avant la fin", x.vq_rx_export_open() < 0]);
  r.push(["lecture sans remise", x.vq_rx_export_read(10) < 0]);
  r.push(["image noire acceptée", p !== 0 && x.vq_rx_submit(1, 1280, 720, 0, 1280, 1, 0) === 1]);
  r.push(["horodatage NaN", x.vq_rx_submit(1, 1280, 720, 0, 1280, NaN, 0) === 1]);
  const e = rx.etat();
  const ko = r.filter(([, ok]) => !ok).map(([n]) => n);
  controle(ko.length === 0 && e.phase === "searching" && e.frames.submitted === 2,
    `refus propres sans piège (${r.length} cas${ko.length ? ` ; en défaut : ${ko.join(", ")}` : ""}), état ${e.phase}`);
}

// Protocole du Worker : moteur du composant (createEngine) sur les mêmes modules.
{
  const composant = await import(pathToFileURL(fileURLToPath(new URL("../web/receiver/vorqalux-receiver.js", import.meta.url))).href);
  const recus = [];
  let reveil = null;
  const handle = composant.createEngine((m) => { recus.push(m); if (reveil) reveil(); });
  const attendre = async (pred, ms = 30000) => {
    const fin = Date.now() + ms;
    for (;;) {
      const i = recus.findIndex(pred);
      if (i >= 0) return recus.splice(i, 1)[0];
      if (Date.now() > fin) throw new Error(`moteur du Worker : délai dépassé (${JSON.stringify(recus.map((m) => m.t))})`);
      await new Promise((r) => { reveil = r; setTimeout(r, 50); });
    }
  };
  handle({ t: "init", module: moduleRx });
  const pret = await attendre((m) => m.t === "ready" || m.t === "error");
  const data = fichier(120_000, 11);
  const tx = await emetteur(moduleTx, "worker.bin", data);
  const cam = [1280, 720], zone = [1264, 704];
  tx.demarrer(zone[0], zone[1], 99);
  handle({ t: "open", sid: 3, maxBytes: 0 });
  const ouvert = await attendre((m) => m.t === "opened" || m.t === "error");
  // Une image d'une autre session : ignorée.
  handle({ t: "frame", sid: 2, seq: 1, kind: "luma", buffer: new Uint8Array(cam[0] * cam[1]).buffer, w: cam[0], h: cam[1], ts: 1 });
  const ignoree = await attendre((m) => m.t === "done" && m.seq === 1);
  let question = null, fichierRecu = null, n = 0, etat = null;
  for (let i = 0; i < 600 && !fichierRecu; i += 1) {
    if (i % 3 !== 2 || etat === null) etat = tx.suivant(); // 1,5 image par état
    const img = camera(cam, zone, etat).slice();
    handle({ t: "frame", sid: 3, seq: 10 + i, kind: "luma", buffer: img.buffer, w: cam[0], h: cam[1], ts: 33.3 * i + 1 });
    const d = await attendre((m) => (m.t === "done" && m.seq === 10 + i) || m.t === "error");
    if (d.t === "error") throw new Error(d.message);
    n += 1;
    if (d.status && d.status.phase === "question" && !question) {
      question = d.status.question;
      handle({ t: "answer", sid: 3, seq: question.seq, accept: true });
      await attendre((m) => m.t === "status");
    }
    if (d.status && d.status.phase === "complete") {
      handle({ t: "export", sid: 3 });
      fichierRecu = await attendre((m) => m.t === "file" || m.t === "error");
    }
  }
  const octets = fichierRecu && fichierRecu.blob ? new Uint8Array(await fichierRecu.blob.arrayBuffer()) : null;
  controle(pret.t === "ready" && ouvert.t === "opened" && ignoree.skipped === true && question && question.name === "worker.bin"
    && octets && sha256(octets) === sha256(data) && fichierRecu.check.verified,
    `protocole du Worker : prêt (taille maximale ${pret.maxBytes} octets), session ouverte, image d'une autre session ignorée, question « ${question?.name} », fichier remis en Blob après ${n} images, SHA-256 égal : ${!!octets && sha256(octets) === sha256(data)}`);

  controle(fichierRecu && fichierRecu.delivered && fichierRecu.delivered.kind === "file", `classification transmise avec le fichier : ${JSON.stringify(fichierRecu?.delivered)}`);

  // Classification en échec (code négatif, JSON illisible, piège) : fichier remis quand même, sans elle.
  {
    const { nom, data: texte } = CONTENUS.texte;
    const cas = { "aucun changement": null, "code négatif": () => -4, "JSON illisible": () => 1,
      piège() { throw new WebAssembly.RuntimeError("unreachable (simulé)"); } };
    const bilan = {};
    let sidC = 20;
    const vraie = WebAssembly.instantiate;
    for (const [cle, faux] of Object.entries(cas)) {
      sidC += 1;
      if (faux) {
        WebAssembly.instantiate = async (mod, imp) => {
          const inst = await vraie(mod, imp);
          // JSON illisible : le dernier texte du module est alors un message d'erreur.
          return { exports: { ...inst.exports, vq_rx_classify_delivered: () => { const c = faux(); if (c === 1) inst.exports.vq_rx_answer(0, 0); return c; } } };
        };
      }
      handle({ t: "open", sid: sidC, maxBytes: 0 });
      await attendre((m) => m.t === "opened" && m.sid === sidC);
      WebAssembly.instantiate = vraie;
      const txC = await emetteur(moduleTx, nom, texte);
      txC.demarrer(zone[0], zone[1], 500 + sidC);
      let fin = null;
      for (let i = 0; i < 100 && !fin; i += 1) {
        handle({ t: "frame", sid: sidC, seq: i, kind: "luma", buffer: camera(cam, zone, txC.suivant()).slice().buffer, w: cam[0], h: cam[1], ts: 50 * i + 1 });
        let st = (await attendre((m) => m.t === "done" && m.sid === sidC && m.seq === i)).status;
        if (st.phase === "question") {
          handle({ t: "answer", sid: sidC, seq: st.question.seq, accept: true });
          st = (await attendre((m) => m.t === "status" && m.sid === sidC)).status;
        }
        if (st.phase === "complete") {
          handle({ t: "export", sid: sidC });
          fin = await attendre((m) => m.sid === sidC && (m.t === "file" || m.t === "error"));
        }
      }
      const egal = fin && fin.t === "file" && fin.check.verified && sha256(new Uint8Array(await fin.blob.arrayBuffer())) === sha256(texte);
      bilan[cle] = egal ? (fin.delivered ? fin.delivered.kind : "fichier seul") : "ÉCHEC";
    }
    handle({ t: "open", sid: 30, maxBytes: 0 });
    const apresPiege = await attendre((m) => (m.t === "opened" && m.sid === 30) || m.t === "error");
    controle(JSON.stringify(Object.values(bilan)) === JSON.stringify(["text", "fichier seul", "fichier seul", "fichier seul"]) && apresPiege.t === "opened",
      `classification en échec : fichier vérifié toujours remis, écran de fin d'un fichier : ${JSON.stringify(bilan)} ; session suivante ouverte après le piège`);
  }

  // Piège simulé du module : erreur fatale, puis session neuve sur une instance neuve.
  const vraie = WebAssembly.instantiate;
  WebAssembly.instantiate = async (mod, imp) => {
    const inst = await vraie(mod, imp);
    const ex = { ...inst.exports, vq_rx_submit() { throw new WebAssembly.RuntimeError("unreachable (simulé)"); } };
    return { exports: ex };
  };
  handle({ t: "open", sid: 4, maxBytes: 0 });
  await attendre((m) => m.t === "opened" && m.sid === 4);
  handle({ t: "frame", sid: 4, seq: 1000, kind: "luma", buffer: new Uint8Array(cam[0] * cam[1]).buffer, w: cam[0], h: cam[1], ts: 1 });
  const piege = await attendre((m) => m.t === "error" || (m.t === "done" && m.seq === 1000));
  WebAssembly.instantiate = vraie;
  handle({ t: "frame", sid: 4, seq: 1001, kind: "luma", buffer: new Uint8Array(cam[0] * cam[1]).buffer, w: cam[0], h: cam[1], ts: 2 });
  const apres = await attendre((m) => m.t === "done" && m.seq === 1001);
  handle({ t: "open", sid: 5, maxBytes: 65536 });
  const neuf = await attendre((m) => (m.t === "opened" && m.sid === 5) || m.t === "error");
  handle({ t: "frame", sid: 5, seq: 1002, kind: "luma", buffer: camera(cam, zone, tx.suivant()).slice().buffer, w: cam[0], h: cam[1], ts: 3 });
  const marche = await attendre((m) => m.t === "done" && m.seq === 1002);
  controle(piege.t === "error" && piege.fatal === true && apres.skipped === true && neuf.t === "opened"
    && neuf.status.max_file === 65536 && marche.status && marche.status.frames.submitted === 1,
    `piège du module : erreur fatale (« ${piege.message} »), image suivante ignorée, session suivante sur une instance neuve (taille maximale ${neuf.status?.max_file}, image décodée)`);

  // Aucun canal de sortie dans le composant : deux requêtes, sans donnée (le module .wasm, au chargement ; ce
  // même script, redemandé par « Recharger la page »).
  const source = readFileSync(new URL("../web/receiver/vorqalux-receiver.js", import.meta.url), "utf8")
    .replace(/\/\/.*$/gm, "");
  const interdits = ["XMLHttpRequest", "sendBeacon", "WebSocket", "EventSource", "RTCPeerConnection",
    "importScripts", "navigator.share", "window.open", "location.href", "<form", "<img", "<iframe", "eval(", "new Function"];
  const trouves = interdits.filter((m) => source.includes(m));
  const fetchs = source.match(/\bfetch\(/g) || [];
  controle(trouves.length === 0 && fetchs.length === 2 && source.includes('fetch(import.meta.url, { cache: "reload" })') && source.includes('fetch(url, { cache: "no-cache" })') && source.includes('new URL("vorqalux-receiver.wasm", import.meta.url)'),
    `composant sans canal de sortie : ${fetchs.length} appels à fetch (le module .wasm, à côté du script ; le script lui-même avant « Recharger la page »), aucun de ${interdits.length} motifs (${trouves.join(", ") || "aucun trouvé"})`);

  // Refus rejoués à l'ouverture d'une session (refus gardés par la page) : aucune question.
  {
    const data2 = fichier(60_000, 21);
    const tx2 = await emetteur(moduleTx, "refus-page.bin", data2);
    tx2.demarrer(zone[0], zone[1], 4242);
    const id = (async () => {
      const rx = await recepteur();
      for (let i = 0; i < 80; i += 1) {
        rx.soumettre(camera(cam, zone, tx2.suivant()), 1, cam[0], cam[1], 0, cam[0], 50 * i + 1);
        const e = rx.etat();
        if (e.phase === "question") return e.question.manifest_id;
      }
      return null;
    })();
    const mid = await id;
    handle({ t: "open", sid: 9, maxBytes: 0, refused: [mid, "pas-un-identifiant"] });
    await attendre((m) => m.t === "opened" && m.sid === 9);
    let questions = 0, n = 0;
    for (let i = 0; i < 120; i += 1) {
      handle({ t: "frame", sid: 9, seq: 2000 + i, kind: "luma", buffer: camera(cam, zone, tx2.suivant()).slice().buffer, w: cam[0], h: cam[1], ts: 50 * i + 1 });
      const d = await attendre((m) => m.t === "done" && m.seq === 2000 + i);
      n += 1;
      if (d.status && d.status.phase === "question") questions += 1;
    }
    const fin = await (async () => { handle({ t: "frame", sid: 9, seq: 2999, kind: "luma", buffer: new Uint8Array(cam[0] * cam[1]).buffer, w: cam[0], h: cam[1], ts: 9000 }); return attendre((m) => m.t === "done" && m.seq === 2999); })();
    controle(mid && questions === 0 && fin.status.refused === 1 && fin.status.storage_bytes === 0,
      `refus gardé par la page, rejoué à l'ouverture d'une session (identifiant illisible ignoré) : ${n} images, ${questions} question, stockage ${fin.status.storage_bytes}`);
  }

  // Nom hostile : `rapport` + U+202E + `gpj.exe`, assaini partout où il est montré.
  {
    const hostile = "rapport\u202Egpj.exe";
    const r = await aller(hostile, 40_000, [1280, 720], [[[1264, 704], 300]]);
    const ok = r.question && r.question.name === "rapportgpj.exe" && r.question.raw_name === hostile
      && r.remise && r.remise.info.name === "rapportgpj.exe" && r.e.final.name === "rapportgpj.exe";
    controle(ok, `nom hostile ${JSON.stringify(hostile)} : question, fichier reçu et remise sous le nom assaini « ${r.question?.name} », nom brut seulement dans raw_name`);
    const tb = await aller(hostile, 40_000, [1280, 720], [[[1264, 704], 40]], { max: 1000 });
    controle(tb.e.too_big && tb.e.too_big.name === "rapportgpj.exe", `nom hostile d'un fichier trop gros : assaini aussi (« ${tb.e.too_big?.name} »)`);
  }

  // Politique de verrouillage des réglages de la caméra (celle de l'application Android).
  {
    const lp = new composant.LockPolicy(1000, 3000);
    const suite = [[0, false], [500, true], [1400, true], [1600, true], [3000, true], [3100, false], [5000, false], [6200, false], [6300, false], [7000, true], [8100, true]]
      .map(([t, v]) => lp.update(t, v));
    const attendu = [null, null, null, "lock", null, null, null, "release", null, null, "lock"];
    controle(JSON.stringify(suite) === JSON.stringify(attendu),
      `réglages figés après 1 s d'écran accroché, relâchés après 3 s d'écran perdu, jamais avant l'accroche : ${JSON.stringify(suite)}`);
    // Qualité de lecture sous l'aperçu : relevés fabriqués, un toutes les 100 ms ; 12,5 blocs robustes par seconde.
    const lecture = (suite, { taille = [1920, 1080], ecran = [2528, 1344, 20], type = "c6:0" } = {}) => {
      const g = new composant.ReadingGauge(); const st = { locked_recently: true, signal: { screen: ecran, sums: { frames: 0, scale: 0, clean_rows: 0, rms_px: 0 } },
        states: { by_type: [{ type: "c2:3", blocks: 0, blocks_decoded: 0 }, { type, blocks: 0, blocks_decoded: 0 }] } };
      const vus = []; let t = 0;
      for (const [duree, part, echelle = 0.478, flux = 1, residu = 0.8] of suite) for (let i = 0; i < duree * 10; i += 1, t += 100) {
        st.locked_recently = part !== null;
        if (part !== null) { const e = st.states.by_type[1]; e.blocks += 1.25 * flux; e.blocks_decoded += 1.25 * flux * part; st.states.by_type[0].blocks += 5 * flux; st.signal.sums.frames += 3; st.signal.sums.scale += 3 * echelle; st.signal.sums.rms_px += 3 * residu; }
        const n = g.update(t, structuredClone(st), taille);
        if (!vus.length || vus.at(-1)[1] !== n) vus.push([t / 1000, n]);
      }
      return vus;
    };
    const suiteDe = (v) => v.map((x) => x[1]).join(" ");
    // Parts lues par tranche de 5 s dans l'essai du 2026-12-30 (après-midi).
    const essai = lecture([0.88, 0.71, 0.65, 0.09, 0.48, 1, 0.45, 0.6, 0.78, 0.86, 0, 0.55, 0.66, 0.89, 0.87, 0.89].map((p) => [5, p]));
    const ecarts = essai.slice(2).map((x, i) => x[0] - essai[i + 1][0]);
    controle(suiteDe(essai) === " good fair poor fair good fair good fair poor fair good" && Math.min(...ecarts) >= 4,
      `qualité de lecture sur les parts de l'essai du 2026-12-30 : ${essai.map((x) => `${x[0]} s ${x[1]}`).join(", ")} ; quatre secondes au moins par niveau (${Math.min(...ecarts).toFixed(1)} s)`);
    const bord = [0.8, 0.35].map((m) => lecture([[4, m === 0.8 ? 0.95 : 0.1], ...Array.from({ length: 40 }, (_, i) => [1, m + (i % 2 ? 0.06 : -0.06)])]));
    controle(suiteDe(bord[0]) === " good" && suiteDe(bord[1]) === " poor", `part qui oscille autour d'un seuil pendant 40 s : aucun changement (${bord.map(suiteDe).join(" ;")})`);
    const loin = [lecture([[6, 0, 0.22]]), lecture([[6, 0, 0.478]]), lecture([[6, 1, 0.22]]), lecture([[6, 0, 0.22]], { taille: [640, 360] }), lecture([[6, 0, 0.22], [12, 0, 0.32], [6, 0, 0.36]]), lecture([[6, 1], [6, null], [6, 1]])].map(suiteDe);
    controle(loin.join("|") === " far| poor| good| poor| far poor| good lost  good",
      `« rapprochez » seulement si la lecture est mauvaise, les cellules petites et la place suffisante ; écran perdu puis retrouvé : ${loin.join(" |")}`);
    const releveDe = (blocks) => ({ locked_recently: true, signal: {}, states: { by_type: [{ type: "c6:0", blocks, blocks_decoded: blocks }] } });
    // Trop près : troisième essai du 2026-12-30 (blocs lus, blocs, échelle, résidu par tranche de 5 s), puis cas voisins.
    const soir = [[5, 16, 0.555, 2.083], [8, 56, 0.645, 2.339], [53, 64, 0.41, 0.652], [58, 62, 0.374, 0.511], [54, 62, 0.317, 0.431], [35, 62, 0.259, 0.426], [59, 64, 0.445, 0.764], [56, 62, 0.479, 0.811]];
    const vuSoir = lecture(soir.map(([l, b, e, r]) => [5, l / b, e, b / 62.5, r]));
    controle(suiteDe(vuSoir) === " near fair good fair good", `troisième essai du 2026-12-30 : ${vuSoir.map((x) => `${x[0]} s ${x[1]}`).join(", ")}`);
    const pres = [lecture([[6, 0, 0.645, 1, 0.85]]), lecture([[6, 0, 0.479, 1, 2.2]]), lecture([[6, 1, 0.645, 1, 2.4]]), lecture([[6, 0.5, 0.645, 1, 2.4]]), lecture([[6, 0, 0.645, 1, 2.4], [6, 0, 0.51, 1, 1.2], [6, 0, 0.45, 1, 1.2]]),
      lecture([[6, 0, 0.645, 1, 2.4], [10, 0, 0.22, 1, 0.9]]), lecture([[6, 0, 0.32, 1, 2.4]], { taille: [960, 540] }), lecture([[6, 0, 1.29, 1, 2.0]], { taille: [3840, 2160] })].map(suiteDe);
    controle(pres.join("|") === " poor| poor| good| fair| near poor| near poor far| near| poor",
      `« éloignez » seulement si la lecture est mauvaise, l'écran grand dans l'image et l'image étalée (résidu ramené à 1920 au-dessus de cette largeur, tel quel en dessous) :${pres.join(" |")}`);
    // Zone sans conseil entre « Rapprochez » et « Éloignez » : autre trame, autre caméra, cellules de 2 pixels ; personne qui obéit ; hystérésis.
    const uhd = [3840, 2160, 20], ech = (part, ecran, taille) => Math.sqrt((part * taille[0] * taille[1]) / (ecran[0] * ecran[1]));
    const parts = [0.25, 0.33, 0.44, 0.46, 0.52];
    const zones = [[uhd, [1920, 1080], "c6:0"], [uhd, [1280, 720], "c6:0"], [[2528, 1344, 20], [1920, 1080], "c2:3"]]
      .map(([ecran, taille, type]) => [2.2, 0.8].map((residu) => parts.map((a) => lecture([[6, 0, ech(a, ecran, taille), 1, residu]], { taille, ecran, type }).at(-1)[1]).join(" ")));
    const nettes = zones.map((z) => z[1]);
    controle(zones.every(([etalee]) => /^far poor poor near near$/.test(etalee)) && nettes.join("|") === "far far poor poor poor|far far far far poor|far far far far poor",
      `« Rapprochez » et « Éloignez » séparés (écran sur ${parts.join(", ")} de l'image) : étalée ${zones.map((z) => z[0]).join(" / ")} ; nette ${nettes.join(" / ")}`);
    const obeir = (residuDe) => { const g = new composant.ReadingGauge(), taille = [1920, 1080], dits = []; let part = 0.25; const u = { frames: 0, scale: 0, clean_rows: 0, rms_px: 0 }; let b = 0;
      for (let t = 0; t < 120_000; t += 100) { b += 1.25; const e = ech(part, uhd, taille); u.frames += 3; u.scale += 3 * e; u.rms_px += 3 * residuDe(part);
        const n = g.update(t, { locked_recently: true, signal: { screen: uhd, sums: { ...u } }, states: { by_type: [{ type: "c6:0", blocks: b, blocks_decoded: 0 }] } }, taille);
        if (n === "far") part = Math.min(0.9, part * 1.01); if (n === "near") part *= 0.99; if ((n === "far" || n === "near") && dits.at(-1) !== n) dits.push(n); }
      return dits.join(" "); };
    const suivis = [obeir(() => 2.2), obeir((a) => (a > 0.42 ? 2.4 : 0.8))];
    controle(suivis[0] === "far" && suivis[1] === "far near", `personne qui suit les conseils pendant 2 min, lecture toujours mauvaise : pas d'aller-retour (${suivis.join(" ; ")})`);
    const e47 = ech(0.47, [2528, 1344], [1920, 1080]), e42 = ech(0.42, [2528, 1344], [1920, 1080]);
    const hyst = [lecture([[8, 0, e47, 1, 2], [12, 0, e42, 1, 2]]), lecture([[8, 0, e47, 1, 2], [12, 0, e47, 1, 1.2]]), lecture([[8, 0, e47, 1, 2], [12, 0.4, e47, 1, 2]]), lecture([[12, 0, e42, 1, 2]]), lecture([[12, 0, e47, 1, 1.2]])].map(suiteDe);
    controle(hyst.join("|") === " near| near| near| poor| poor", `« Éloignez » gardé à 42 % de l'image, à un résidu de 1,2 et à 40 % de blocs lus, mais jamais donné d'emblée dans les deux premiers cas :${hyst.join(" |")}`);
    // Accroche manquée : deux relevés de suite ne disent rien, trois disent l'écran perdu.
    const manques = [1, 2, 3].map((k) => { const g = new composant.ReadingGauge(); g.update(0, releveDe(0)); g.update(1000, releveDe(12)); let n; for (let i = 1; i <= k; i += 1) n = g.update(3000 + i * 700, { ...releveDe(12), locked_recently: false }); return n; });
    controle(manques.join() === "good,good,lost", `« Écran non trouvé » au troisième relevé de suite sans accroche : ${manques.join(", ")}`);
    // Écran trouvé mais plus aucun état nouveau (émetteur figé) ; accroché sans rien lire dès le départ ; calcul lent ; caméra muette.
    const fige = lecture([[6, 1], [10, 1, 0.478, 0], [6, 1]]), rien = lecture([[10, 1, 0.478, 0]]), lent = lecture([[20, 1, 0.478, 0.2]]);
    const muette = new composant.ReadingGauge();
    muette.update(0, releveDe(0)); muette.update(1000, releveDe(12));
    const silence = [muette.level, muette.quiet(4900), muette.quiet(5100)];
    controle(suiteDe(fige) === " good still good" && fige[2][0] - 6 <= 5 && fige[3][0] - 16 <= 2 && suiteDe(rien) === " still" && suiteDe(lent) === " good" && silence.join() === "good,good,still",
      `plus rien de nouveau : dit ${(fige[2][0] - 6).toFixed(1)} s après l'arrêt, levé ${(fige[3][0] - 16).toFixed(1)} s après la reprise ; dit aussi à ${rien[1][0]} s si rien n'est jamais venu et sans image depuis 4 s ; un calcul lent n'est pas pris pour un arrêt`);
    // Aperçu en miroir : facingMode d'abord, sinon ordinateur seulement.
    const pc = { os: "Windows", mobile: false }, tel = { os: "Android", mobile: true }, tablette = { os: "Android", mobile: false }, tux = { os: "Linux", mobile: false };
    const cas = [["user", tel, false, false, true], ["user", null, false, true, true], ["environment", pc, true, false, false], ["environment", null, true, false, false], ["left", pc, true, false, false],
      [undefined, pc, false, false, true], [undefined, tel, true, false, false], [undefined, tablette, true, false, false], [undefined, null, true, false, true], [undefined, null, false, false, false], ["", pc, false, false, true],
      [undefined, tux, true, false, true], [undefined, tux, false, false, false], [undefined, null, true, true, false]];
    controle(cas.every(([f, h, m, i, v]) => composant.mirrored(f, h, m, i) === v), `aperçu en miroir : ${cas.length} cas (caméra frontale et ordinateur oui ; caméra arrière, téléphone, tablette, iPad avec souris ou téléphone en version pour ordinateur non)`);
    // Pose et gain d'une webcam : mêmes choix que le récepteur natif (`short_exposure_follows_the_driver_range`,
    // apps/webcam-rx/src/controls.rs), plages en log2 secondes traduites comme le fait Chromium sous Windows.
    const us = (n) => 10000 * 2 ** n;
    const pilote = (min, max, pas = 1) => ({ exposureMode: ["continuous", "manual"], exposureTime: { min: us(min), max: us(max), step: (2 ** pas - 1) * us(min) },
      exposureCompensation: { min: 0, max: 128, step: 1 } });
    const win = { os: "Windows", mobile: false };
    const pose = (caps, hote = win) => composant.webcamSettings(caps, hote);
    const log2 = [[-11, -3, 1, -7], [-13, -8, 1, -8], [-6, 0, 1, -6], [-12, -2, 2, -6], [-13, -1, 2, -7], [-8, 0, 1, -7]];
    const faux = log2.filter(([a, b, p, v]) => pose(pilote(a, b, p))?.exposureTime !== us(v));
    // Relevé du 2026-12-30 (USB2.0 FHD UVC WebCam, Chrome 159, Windows).
    const releve = pose({ exposureMode: ["continuous", "manual"], exposureTime: { max: 10000, min: 39.0625, step: 39.0625 }, exposureCompensation: { max: 128, min: 0, step: 1 } });
    const linux = pose({ exposureMode: ["manual", "continuous"], exposureTime: { min: 3, max: 2047, step: 1 }, exposureCompensation: { min: -2, max: 2, step: 0.1 } }, { os: "Linux", mobile: false });
    const nuls = [pose(pilote(-5, 0)), pose({ ...pilote(-11, -3), exposureMode: ["continuous"] }), pose({ ...pilote(-11, -3), exposureTime: undefined }), pose({}), pose(null),
      pose(pilote(-11, -3), { os: "Android", mobile: true }), pose(pilote(-11, -3), { os: "Android", mobile: false }), pose(pilote(-11, -3), null)];
    controle(faux.length === 0 && releve.exposureTime === 78.125 && releve.gain === 128 && linux.exposureTime === 78 && linux.gain === null && nuls.every((v) => v === null),
      `pose et gain de webcam : ${log2.length} plages du pilote comme le récepteur natif ; relevé du 2026-12-30 : ${JSON.stringify(releve)} ; Linux : ${JSON.stringify(linux)} ; ${nuls.length} cas laissés à l'automatisme (téléphone, système inconnu, pose non réglable ou trop longue)${faux.length ? ` ; en défaut : ${JSON.stringify(faux)}` : ""}`);
    // Réglages d'origine : rendus tels que trouvés ; un réglage impossible à rendre n'est pas dans l'origine.
    {
      const caps = { exposureMode: ["continuous", "manual"], whiteBalanceMode: ["manual"], focusMode: ["continuous", "single-shot"] };
      const auto = { exposureMode: "continuous", exposureTime: 156.25, exposureCompensation: 64, whiteBalanceMode: "none", colorTemperature: 4600, focusMode: "continuous" };
      const main = { ...auto, exposureMode: "manual", exposureTime: 312.5, whiteBalanceMode: "manual" };
      const o = composant.originOf(auto, caps), m = composant.originOf(main, caps), a = composant.originOf(main, caps, true);
      const j = JSON.stringify;
      controle(j(o) === '{"focusMode":"continuous","exposureMode":"continuous","exposureCompensation":64}'
        && j(m) === '{"focusMode":"continuous","exposureMode":"manual","exposureTime":312.5,"whiteBalanceMode":"manual","colorTemperature":4600,"exposureCompensation":64}'
        && a.exposureMode === "continuous" && a.exposureTime === undefined && a.whiteBalanceMode === "manual"
        && j(composant.originConstraint(m, "exposureMode")) === '{"exposureMode":"manual","exposureTime":312.5}' && j(composant.originConstraint(m, "exposureCompensation")) === '{"exposureCompensation":64}'
        && composant.isOrigin(main, m, "exposureMode") && !composant.isOrigin({ ...main, exposureTime: 78.125 }, m, "exposureMode") && !composant.isOrigin(auto, m, "exposureMode")
        && composant.isOrigin({ ...auto, exposureTime: 78.125 }, o, "exposureMode") && !composant.isOrigin({ exposureCompensation: 128 }, o, "exposureCompensation") && !composant.isOrigin({}, o, "exposureCompensation"),
        `réglages d'origine d'une webcam : automatiques ${j(o)} ; manuels ${j(m)} ; relecture exigée égale`);
    }
    // Trace de la version d'avant : tous les modes réglables en manuel, pose comprise ; relevé du 2026-12-30.
    {
      const caps = { exposureMode: ["continuous", "manual"], whiteBalanceMode: ["continuous", "manual"] };
      const releve = { exposureMode: "manual", exposureTime: 156.25, whiteBalanceMode: "manual", colorTemperature: 4600 };
      const f = composant.frozenByOldVersion;
      controle(f(releve, caps) && !f({ ...releve, whiteBalanceMode: "continuous" }, caps) && !f({ ...releve, exposureMode: "continuous" }, caps)
        && !f(releve, { whiteBalanceMode: ["continuous", "manual"] }) && !f({}, {}) && !f({ ...releve, focusMode: "continuous", focusDistance: 10 }, { ...caps, focusMode: ["continuous", "manual"] }),
        "trace de la version d'avant : relevé du 2026-12-30 reconnu ; un seul mode réglable resté automatique, pose non réglable ou caméra sans réglage : non");
    }
    // Sonde du navigateur : modules minimaux admis ici ; un module sans rapport avec eux est refusé.
    controle(composant.WASM_PROBES.length === 2 && composant.WASM_PROBES.every((b) => WebAssembly.validate(new Uint8Array(b))) && !WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1])),
      "sondes WebAssembly (SIMD, types référence) valides ici");
    const ps = composant.publicSettings({ width: 1920, height: 1080, deviceId: "abc", groupId: "def", frameRate: 30 });
    controle(!("deviceId" in ps) && !("groupId" in ps) && ps.width === 1920, `diagnostic sans deviceId ni groupId : ${JSON.stringify(ps)}`);
  }

  // Règles pures.
  const r = composant.containRect(1920, 1080, 400, 800);
  const r2 = composant.containRect(1280, 720, 1280, 720);
  controle(r[0] === 0 && Math.abs(r[2] - 400) < 1e-9 && Math.abs(r[3] - 225) < 1e-9 && Math.abs(r[1] - 287.5) < 1e-9
    && r2.join() === "0,0,1280,720" && composant.containRect(0, 0, 1, 1) === null,
    `cadre de visée posé sur l'image (object-fit: contain) : ${JSON.stringify(r)}`);
  const p = (useful, needed, phase = "receiving") => composant.percentOf({ phase, file: { symbols_useful: useful, symbols_needed: needed } });
  controle(p(0, 100) === 0 && p(50, 100) === 50 && p(100, 100) === 99 && p(100, 100, "complete") === 100 && p(1, 0) === 0,
    "pourcentage : symboles réunis sur nécessaires, jamais 100 avant « Fichier reçu »");
  const purge = { phase: "receiving", floor: 99, file: { symbols_useful: 0, symbols_needed: 1 } };
  controle(composant.percentOf(purge) === 99 && composant.percentOf({ ...purge, floor: undefined }) === 0,
    "pourcentage : jamais en recul pour un même fichier, même si un morceau est purgé");
  // Écran d'un texte ou d'un lien : réponse du cœur reprise telle quelle, deux règles d'écran.
  {
    const v = composant.deliveredView;
    const S = "vorqalux-delivered-1";
    const t = (text, display = text) => ({ schema: S, kind: "text", text, display });
    const nuls = [null, undefined, {}, { schema: S, kind: "file" }, { schema: S, kind: "lot" }, { schema: "autre", kind: "text", text: "a", display: "a" },
      { schema: S, kind: "link", url: "http://a/" }, { schema: S, kind: "text", text: "a" }, t(""), t(" \r\n\t\u00a0\u2028\u001c\u200d\u00ad")];
    const exact = v(t("a".repeat(8192)));
    const long = v(t("b" + "\u{1F600}".repeat(5000)));
    const nel = v(t("\u0085", "\ufffd"));
    const l = v({ schema: S, kind: "link", url: "http://A.example/", host: "a.example", autre: 1 });
    controle(nuls.every((d) => v(d) === null) && !exact.cut && exact.shown.length === 8192 && long.cut && long.shown.length === 8191
      && long.text.length === 10001 && !/[\ud800-\udbff]$/.test(long.shown) && nel.shown === "\ufffd"
      && JSON.stringify(l) === JSON.stringify({ kind: "link", url: "http://A.example/", host: "a.example" }),
      `écran d'un texte ou d'un lien : ${nuls.length} réponses sans rien à montrer, 8 192 unités UTF-16 au plus sans couper un caractère, texte entier gardé pour la copie`);
  }
  // Seconde barrière avant d'ouvrir : réponses du cœur justes (admises), puis falsifiées (refusées).
  {
    const o = (url, host) => composant.openable({ url, host });
    const justes = [["http://a.example/", "a.example"], ["https://www.ExampIe.test:8443/P?x=1#f", "www.exampie.test"], ["http://192.0.2.1/", "192.0.2.1"],
      ["http://localhost:80", "localhost"], ["http://[2001:DB8:0:0::1]:8080/", "[2001:db8:0:0::1]"], ["http://[::1]/", "[::1]"], ["https://xn--caf-dma.example/", "xn--caf-dma.example"]];
    const fausses = [["javascript:alert(1)", "x"], ["JavaScript://a.example/%0aalert(1)", "a.example"], ["data:text/html,<b>x</b>", "x"], ["data:text/html,x", ""],
      ["file:///C:/x", ""], ["blob:http://a.example/1", "a.example"], ["ms-settings:privacy", "x"], ["//a.example/", "a.example"], ["page.html", "x"], ["", ""],
      ["http://mauvais.example/", "banque.example"], ["http://a.example.mauvais.example/", "a.example"], ["http://banque.example@mauvais.example/", "banque.example"],
      ["http://banque.example@mauvais.example/", "mauvais.example"], ["http://mauvais.example/", "banque.example@mauvais.example"], ["http://mauvais.example/", "[::1]@mauvais.example"],
      ["http://mauvais.example/", "mauvais.example/banque"], [" http://a.example/", "a.example"], ["http://a.exa\nmple/", "a.example"], ["http://a.example/é", "a.example"],
      ["http://a.example/", ""], ["http://", ""], ["http://a.example/", undefined], [undefined, "a.example"]];
    const ko = [...justes.filter((c) => !o(...c)), ...fausses.filter((c) => o(...c))];
    controle(ko.length === 0, `seconde barrière avant d'ouvrir : ${justes.length} adresses justes admises, ${fausses.length} réponses falsifiées refusées (schéma, site différent, identifiants, adresse relative)${ko.length ? ` ; en défaut : ${JSON.stringify(ko)}` : ""}`);
    // Des liens attendus des vecteurs du cœur, elle ne refuse que ceux que `URL` ne sait pas lire ICI, sous Node.
    // Un navigateur peut en lire d'autres : Node 24 refuse `xn--a` (Punycode invalide), Chrome 159 le lit et
    // l'ouvre. Ce que fait le navigateur est compté par tools/web_rx_page.mjs (mode `lien`), pas ici.
    const texteDe = (v) => (typeof v === "string" ? v : v.map((p) => p.utf8.repeat(p.repeat ?? 1)).join(""));
    const liens = ["vecteurs", "corpus"].flatMap((f) => JSON.parse(readFileSync(new URL(`../crates/rx/tests/contenu_livre/${f}.json`, import.meta.url), "utf8")).classification)
      .filter((c) => c.expected.kind === "link").map((c) => [c.id, texteDe(c.expected.url), c.expected.host]);
    const refuses = liens.filter(([, url, host]) => !o(url, texteDe(host)));
    const lisibles = refuses.filter(([, url]) => URL.canParse(url));
    controle(liens.length > 50 && lisibles.length === 0, `seconde barrière : ${liens.length - refuses.length} liens admis sur ${liens.length} reconnus par le cœur dans ses vecteurs, ${refuses.length} refusés car illisibles par Node ${process.version} (navigateur : voir web_rx_page.mjs) (${[...new Set(refuses.map(([, , h]) => texteDe(h)))].join(", ")})${lisibles.length ? ` ; refusés à tort : ${JSON.stringify(lisibles)}` : ""}`);
  }
  // Voie d'enregistrement : [attribut save, capacités] -> voie attendue.
  const bureau = { picker: true, mobile: false, touchOnly: false };
  const voies = [
    [null, bureau, "picker"], ["auto", bureau, "picker"], [null, { ...bureau, mobile: null }, "picker"],
    [null, { ...bureau, mobile: true }, "download"], [null, { picker: true, mobile: null, touchOnly: true }, "download"],
    [null, { ...bureau, android: true }, "download"], ["picker", { ...bureau, android: true }, "picker"],
    [null, { picker: false, mobile: false, touchOnly: false }, "download"],
    ["picker", { picker: true, mobile: true, touchOnly: true }, "picker"], ["picker", { picker: false, mobile: false, touchOnly: false }, "download"],
    ["download", bureau, "download"],
  ];
  const ecarts = voies.filter(([a, c, v]) => composant.saveWay(a, c) !== v);
  controle(ecarts.length === 0,
    `voie d'enregistrement : sélecteur au bureau, téléchargement sur mobile, sous Android (tablette) ou sur écran tactile seul et sans sélecteur, attribut save qui force l'une ou l'autre (${voies.length - ecarts.length}/${voies.length})`);
}

console.log(echecs === 0 ? "web_rx controle : tout concorde ; code 0" : `web_rx controle : ${echecs} écart(s) ; code 1`);
process.exit(echecs === 0 ? 0 : 1);
