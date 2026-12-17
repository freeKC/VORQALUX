// Contrôle du récepteur Web dans un navigateur SANS TÊTE (Chrome ou Edge) avec une FAUSSE caméra :
// de l'ouverture de la caméra jusqu'au fichier reconstruit, sans aucune image affichée à l'écran
// du poste.
//
//   node tools/web_rx_page.mjs DOSSIER_DIST VIDEO.y4m INFO.json [NAVIGATEUR]
//
// VIDEO.y4m et INFO.json : produits par `node tools/web_rx.mjs y4m` (trames de l'émetteur Web
// placées dans une image caméra, SIMULATION « image directe »). Le navigateur est lancé avec
// `--use-fake-device-for-media-stream --use-file-for-fake-video-capture=VIDEO.y4m` (la vidéo
// tourne en boucle comme caméra) ; l'autorisation de la caméra est accordée, puis refusée, par le
// protocole DevTools (`Browser.setPermission`), sans aucune fenêtre.
//
// Chaque réponse porte EXACTEMENT la politique de sécurité du site (CSP ci-dessous) et
// `Permissions-Policy: camera=(self)` ; la page /bloque/ porte `camera=()`. Les clics du visiteur
// sont de vrais clics (`Input.dispatchMouseEvent`, isTrusted vrai) ; un clic programmé doit être
// refusé. Réseau coupé (émulation DevTools) après le chargement ; requêtes comptées par le serveur
// et par DevTools (page et Worker).
//
// Contrôles : chargement (élément, Worker, aucune caméra demandée, langue du navigateur, gestes
// en méthodes privées, accueil sans mention « expérimental », mention de droits de l'avis) ;
// clic programmé refusé ; réception complète (question avec le nom
// ASSAINI d'un fichier au nom hostile, boutons armés après un délai et liés au numéro de la
// question, panneau non reconstruit et focus gardé, clic tenu pris, rien d'écrit avant
// « Recevoir », c2, c4 et c6 décodés, SHA-256 égal, caméra libérée, diagnostic sans identifiant
// ni donnée du fichier, téléchargement sous le nom assaini) ; deux sessions de suite ;
// confirmation avant de perdre un fichier non enregistré ; arrêt puis « Reprendre » ; « Arrêter »
// tenu 100 ms, 20 fois ; arrêt et onglet masqué pendant l'ouverture de la caméra ; onglet
// masqué ; élément retiré puis réinséré ; fichier trop gros ; trois chemins de repli forcés ;
// « Refuser » gardé d'une session à l'autre ; caméra refusée ; Worker tué (surveillance) ;
// caméra interdite par le site ; politique longue ; page comme celle du site à 390 px ; aucune
// violation de la politique, aucune erreur de console, aucune requête réseau après le chargement.
// Code de retour : 0 si tout passe, 1 sinon, 2 si le navigateur ou un fichier manque.
import { createServer } from "node:http";
import { readFileSync, existsSync, mkdtempSync, rmSync, readdirSync } from "node:fs";
import { join, extname, normalize, resolve } from "node:path";
import { tmpdir } from "node:os";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";

const [dist, video, cheminInfo, navArg] = process.argv.slice(2);
const candidats = [navArg,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser",
  "/snap/bin/chromium"].filter(Boolean);
const nav = candidats.find((c) => existsSync(c));
if (!dist || !existsSync(join(dist, "vorqalux-receiver.html")) || !video || !existsSync(video) || !cheminInfo || !existsSync(cheminInfo)) {
  console.error("usage : node tools/web_rx_page.mjs DOSSIER_DIST VIDEO.y4m INFO.json [NAVIGATEUR]");
  process.exit(2);
}
if (!nav) {
  console.error("aucun navigateur sans tête trouvé (Chrome ou Edge) : NOT RUN");
  process.exit(2);
}
const info = JSON.parse(readFileSync(cheminInfo, "utf8"));
// Nom attendu à l'écran : celui de l'émetteur sans caractères de contrôle ni de sens d'écriture
// (règle de `sanitize_name` pour ces caractères ; la vidéo emploie un nom hostile, `rapport` +
// U+202E + `gpj.exe`, qui s'afficherait « rapportexe.jpg »).
const nomAssaini = info.name.replace(/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/g, "");

let echecs = 0;
const controle = (ok, message) => {
  console.log(`${ok ? "OK    " : "ÉCHEC "} ${message}`);
  if (!ok) echecs += 1;
};

// Politique du site (brief du 2026-12-16), en en-tête HTTP de chaque réponse, sans ajout.
const CSP = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; frame-ancestors 'none'";
// Chaîne complète transmise par le lot site (web/sender/README.md § 2), servie sous /longue/.
const CSP_LONGUE = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; "
  + "font-src 'self'; connect-src 'self'; worker-src 'self' blob:; media-src 'self' blob:; manifest-src 'self'; "
  + "object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
  ".wasm": "application/wasm", ".txt": "text/plain; charset=utf-8" };
const requetes = [];
// Page comme celle du site : extrait d'intégration du README (dossier servi sous /demo/, élément
// dans le flux de la page, aucun script ni style en ligne).
const PAGE_SITE = `<!doctype html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Recevoir</title>
<link rel="icon" href="data:,">
<script type="module" src="/demo/vorqalux-receiver.js"></script>
</head>
<body>
<h1>Recevoir un fichier</h1>
<vorqalux-receiver lang="fr"></vorqalux-receiver>
</body>
</html>
`;
const serveur = createServer((req, res) => {
  let chemin = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname)).replace(/^[\\/]+/, "");
  requetes.push(chemin || "vorqalux-receiver.html");
  if (chemin === join("site", "recevoir.html")) {
    res.writeHead(200, { "content-type": TYPES[".html"], "content-security-policy": CSP, "permissions-policy": "camera=(self)" });
    res.end(PAGE_SITE);
    return;
  }
  chemin = chemin.replace(/^demo[\\/]/, "");
  const bloque = chemin.startsWith("bloque");
  const longue = chemin.startsWith("longue");
  chemin = chemin.replace(/^(bloque|longue)[\\/]?/, "");
  const f = join(dist, chemin === "" ? "vorqalux-receiver.html" : chemin);
  if (!f.startsWith(normalize(dist)) || !existsSync(f)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { "content-type": TYPES[extname(f)] || "application/octet-stream",
    "content-security-policy": longue ? CSP_LONGUE : CSP, "permissions-policy": bloque ? "camera=()" : "camera=(self)" });
  res.end(readFileSync(f));
});
await new Promise((r) => serveur.listen(0, "127.0.0.1", r));
const origine = `http://127.0.0.1:${serveur.address().port}`;

const profil = mkdtempSync(join(tmpdir(), "vq-web-rx-"));
const telechargements = mkdtempSync(join(tmpdir(), "vq-web-rx-dl-"));
const proc = spawn(nav, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profil}`,
  "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync",
  "--disable-background-networking", "--lang=fr-FR", "--use-fake-device-for-media-stream",
  `--use-file-for-fake-video-capture=${resolve(video)}`,
  "--autoplay-policy=no-user-gesture-required", "--window-size=1000,900", "about:blank"],
{ stdio: ["ignore", "ignore", "pipe"] });
const wsUrl = await new Promise((res, rej) => {
  let tampon = "";
  const t = setTimeout(() => rej(new Error("DevTools : pas d'adresse")), 20000);
  proc.stderr.on("data", (d) => {
    tampon += d.toString();
    const m = tampon.match(/DevTools listening on (ws:\/\/\S+)/);
    if (m) { clearTimeout(t); res(m[1]); }
  });
});

const ws = new WebSocket(wsUrl);
await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
let id = 0;
const attente = new Map();
const consoleMsgs = [];
const reseau = [];
let reseauActif = false;
const ecouteurs = [];
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && attente.has(m.id)) { attente.get(m.id)(m); attente.delete(m.id); return; }
  if (m.method === "Runtime.exceptionThrown") consoleMsgs.push(`exception : ${m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text}`);
  if (m.method === "Runtime.consoleAPICalled" && ["error", "assert"].includes(m.params.type)) consoleMsgs.push(`console.${m.params.type} : ${m.params.args.map((a) => a.value ?? a.description).join(" ")}`);
  if (m.method === "Log.entryAdded" && m.params.entry.level === "error") consoleMsgs.push(`log : ${m.params.entry.text} ${m.params.entry.url || ""}`);
  if (m.method === "Network.requestWillBeSent" && reseauActif) reseau.push(m.params.request.url);
  for (const f of ecouteurs) f(m);
};
const cdp = (method, params = {}, sessionId) => new Promise((resolve2, reject) => {
  id += 1;
  attente.set(id, (m) => (m.error ? reject(new Error(`${method} : ${m.error.message}`)) : resolve2(m.result)));
  ws.send(JSON.stringify({ id, method, params, sessionId }));
});

let code = 0;
try {
  // Worker suivi par DevTools : ses requêtes réseau sont comptées aussi.
  ecouteurs.push((m) => {
    if (m.method === "Target.attachedToTarget") {
      const sid = m.params.sessionId;
      cdp("Network.enable", {}, sid).catch(() => {});
      cdp("Runtime.runIfWaitingForDebugger", {}, sid).catch(() => {});
    }
  });
  await cdp("Browser.setDownloadBehavior", { behavior: "allow", downloadPath: telechargements, eventsEnabled: true });
  await cdp("Browser.setPermission", { origin: origine, permission: { name: "camera" }, setting: "granted" });
  const { targetId } = await cdp("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await cdp("Target.attachToTarget", { targetId, flatten: true });
  const s = (m, p) => cdp(m, p, sessionId);
  await s("Runtime.enable");
  await s("Log.enable");
  await s("Network.enable");
  await s("Page.enable");
  await s("Target.setAutoAttach", { autoAttach: true, waitForDebuggerOnStart: false, flatten: true });
  await s("Page.addScriptToEvaluateOnNewDocument", { source: `
    window.__csp = [];
    document.addEventListener('securitypolicyviolation', e => window.__csp.push(e.violatedDirective + ' ' + e.blockedURI));
    window.__gum = 0; window.__streams = [];
    const g = navigator.mediaDevices && navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
    window.__gumDelay = 0;
    if (g) navigator.mediaDevices.getUserMedia = async (c) => { window.__gum += 1; const st = await g(c);
      if (window.__gumDelay) await new Promise(r => setTimeout(r, window.__gumDelay)); window.__streams.push(st); return st; };
    window.__events = [];
    for (const t of ['vorqalux-state','vorqalux-camera','vorqalux-question','vorqalux-progress','vorqalux-file','vorqalux-error'])
      document.addEventListener(t, e => window.__events.push([t, e.type === 'vorqalux-file' ? { ...e.detail, blob: e.detail.blob && e.detail.blob.size } : e.detail]));
  ` });
  await s("Page.bringToFront");
  const ev = async (expr, timeout = 120000) => {
    const r = await s("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true, timeout });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  const EL = `document.querySelector("vorqalux-receiver")`;
  /** Attend que l'état de l'élément soit l'un de `etats` (ms au plus). */
  const attendreEtat = (etats, ms = 60000) => ev(`(async () => {
    const el = ${EL}; const fin = performance.now() + ${ms};
    while (performance.now() < fin && !${JSON.stringify(etats)}.includes(el.state)) await new Promise(r => setTimeout(r, 50));
    return el.state;
  })()`, ms + 5000);
  /**
   * Vrai clic (isTrusted) au centre du bouton `data-act` du composant ; `tenir` : durée entre
   * l'appui et le relâchement (ms) ; `avant` : attente avant le clic (ms, boutons à armer).
   */
  const cliquer = async (act, tenir = 0, avant = 0) => {
    if (avant) await new Promise((r) => setTimeout(r, avant));
    const r = await ev(`(() => { const b = ${EL}.shadowRoot.querySelector('[data-act="${act}"]');
      if (!b) return null; b.scrollIntoView({ block: "center" }); const q = b.getBoundingClientRect();
      return [q.left + q.width / 2, q.top + q.height / 2]; })()`);
    if (!r) throw new Error(`bouton « ${act} » absent (état ${await ev(`${EL}.state`)})`);
    await s("Input.dispatchMouseEvent", { type: "mousePressed", x: r[0], y: r[1], button: "left", clickCount: 1 });
    if (tenir) await new Promise((res) => setTimeout(res, tenir));
    await s("Input.dispatchMouseEvent", { type: "mouseReleased", x: r[0], y: r[1], button: "left", clickCount: 1 });
  };
  const pistes = () => ev(`window.__streams.map(st => st.getVideoTracks().map(t => t.readyState).join()).join(" ")`);

  // 1. Chargement : page sans langue imposée, navigateur en français.
  reseauActif = false;
  await s("Page.navigate", { url: `${origine}/vorqalux-receiver.html` });
  const r1 = await ev(`(async () => {
    for (let i = 0; i < 200 && document.readyState !== "complete"; i++) await new Promise(r => setTimeout(r, 25));
    await customElements.whenDefined("vorqalux-receiver");
    const el = ${EL};
    await el._ensureEngine();
    const sr = el.shadowRoot;
    return { state: el.state, inWorker: el._engine.inWorker, maxBytes: el._caps.maxBytes, gum: window.__gum,
      title: sr.querySelector("h2")?.textContent, button: sr.querySelector('[data-act="open"]')?.textContent,
      rootLang: sr.querySelector(".root").lang, htmlLang: document.documentElement.getAttribute("lang"),
      adopted: sr.adoptedStyleSheets.length, secure: isSecureContext,
      prive: ["_openCamera", "_answer", "_save", "_another"].filter(k => k in el),
      panelBg: getComputedStyle(sr.querySelector(".panel")).backgroundColor,
      ecran: document.title + " " + sr.querySelector(".root").textContent };
  })()`);
  controle(r1.state === "idle" && r1.inWorker && r1.maxBytes === 33554432 && r1.gum === 0 && r1.secure,
    `chargement : état ${r1.state}, moteur dans un Worker ${r1.inWorker}, taille maximale ${r1.maxBytes} octets, caméra demandée ${r1.gum} fois, contexte sûr ${r1.secure}, bouton « ${r1.button} »`);
  controle(r1.adopted === 1 && r1.panelBg === "rgb(21, 23, 28)", `style appliqué sous la politique sans 'unsafe-inline' (feuille construite ${r1.adopted}, fond ${r1.panelBg})`);
  controle(r1.title === "Recevoir un fichier" && r1.rootLang === "fr" && r1.htmlLang === null,
    `langue : page sans attribut lang, navigateur fr-FR : « ${r1.title} », lang="${r1.rootLang}" posé dans le composant`);
  const avis = readFileSync(join(dist, "vorqalux-receiver-notice.txt"), "utf8").split(/\r?\n/);
  controle(!/exp[ée]riment/i.test(r1.ecran) && avis[1] === "Copyright 2026 APROGSYS" && !/freekc/i.test(avis.join("\n")),
    `accueil sans mention inutile (aucun « expérimental » dans le titre ni à l'écran) ; avis : « ${avis[1]} »`);
  controle(r1.prive.length === 0, `gestes du visiteur en méthodes privées : aucune de _openCamera, _answer, _save, _another accessible (${JSON.stringify(r1.prive)})`);
  await ev(`${EL}.setAttribute("save", "download")`);

  // Réseau coupé à partir d'ici ; toute requête est comptée.
  await s("Network.emulateNetworkConditions", { offline: true, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  const servisAvant = requetes.length;
  reseauActif = true;

  // 2. Clic programmé refusé.
  const r2 = await ev(`(async () => { const el = ${EL}; el.shadowRoot.querySelector('[data-act="open"]').click();
    await new Promise(r => setTimeout(r, 800)); return { state: el.state, gum: window.__gum }; })()`);
  controle(r2.state === "idle" && r2.gum === 0, `clic programmé sur « Ouvrir la caméra » refusé : état ${r2.state}, caméra demandée ${r2.gum} fois`);

  // 3. Réception complète (chemin MediaStreamTrackProcessor).
  const t3 = Date.now();
  await cliquer("open");
  const eq = await attendreEtat(["question", "error", "denied"], 60000);
  const q = await ev(`(async () => { const el = ${EL}; const sr = el.shadowRoot;
    const acc = sr.querySelector('[data-act="accept"]');
    const out = { q: el._status.question, storage: el._status.storage_bytes, text: sr.querySelector(".panel").textContent,
      disabled: acc && acc.disabled, seqBtn: acc && Number(acc.dataset.seq),
      cam: window.__events.filter(e => e[0] === "vorqalux-camera").map(e => e[1]).pop(),
      evq: window.__events.filter(e => e[0] === "vorqalux-question").map(e => e[1]).pop() };
    return out; })()`);
  controle(eq === "question" && q.q && q.q.name === nomAssaini && q.q.size === info.size && q.storage === 0
    && /Recevoir ce fichier/.test(q.text) && !q.text.includes("‮") && q.text.includes(nomAssaini) && q.evq && q.evq.name === nomAssaini,
    `question avec le nom ASSAINI « ${q.q?.name} » (émis : ${JSON.stringify(info.name)}), sans caractère de sens d'écriture, ${q.q?.size} octets, rien d'écrit (stockage ${q.storage}) en ${((Date.now() - t3) / 1000).toFixed(1)} s ; caméra ${JSON.stringify(q.cam)}`);
  controle(q.disabled === true && q.seqBtn === q.q.seq, `boutons de la question inactifs à leur apparition, portant le numéro de la question (${q.seqBtn})`);
  // Clic immédiat : ignoré (boutons pas encore armés).
  await cliquer("accept");
  const r3a = await ev(`(async () => { await new Promise(r => setTimeout(r, 200)); return ${EL}.state; })()`);
  controle(r3a === "question", `clic sur « Recevoir » avant ${800} ms : sans effet (état ${r3a})`);
  // Focus clavier sur « Refuser » : gardé (panneau non reconstruit).
  const r3b = await ev(`(async () => { const el = ${EL}; const sr = el.shadowRoot;
    await new Promise(r => setTimeout(r, 900));
    let changes = 0; const mo = new MutationObserver(ms => { changes += ms.filter(m => m.type === "childList").length; });
    mo.observe(sr.querySelector(".panel"), { childList: true, subtree: true });
    const b = sr.querySelector('[data-act="refuse"]'); b.focus();
    await new Promise(r => setTimeout(r, 3000));
    mo.disconnect();
    return { focus: sr.activeElement === b, changes, state: el.state, enabled: !b.disabled }; })()`);
  controle(r3b.focus && r3b.changes === 0 && r3b.enabled,
    `pendant 3 s de question : panneau jamais reconstruit (${r3b.changes} changement), focus clavier gardé sur « Refuser » (${r3b.focus})`);
  await cliquer("accept", 150);
  const er = await attendreEtat(["received", "error"], 120000);
  const r3 = await ev(`(async () => { const el = ${EL}; const f = el.file;
    const sha = f ? [...new Uint8Array(await crypto.subtle.digest("SHA-256", await f.arrayBuffer()))].map(b => b.toString(16).padStart(2, "0")).join("") : null;
    const d = el.diagnostics;
    return { state: el.state, sha, size: f && f.size, stream: !!el._stream, d, dtext: JSON.stringify(d),
      ev: window.__events.filter(e => e[0] === "vorqalux-file").map(e => e[1]).pop(),
      progress: window.__events.filter(e => e[0] === "vorqalux-progress").length,
      types: el._status.states.by_type,
      text: el.shadowRoot.querySelector(".panel").textContent }; })()`);
  const tracks = await pistes();
  controle(er === "received" && r3.sha === info.sha256 && r3.size === info.size && r3.ev && r3.ev.sha256 === info.sha256 && r3.ev.name === nomAssaini,
    `clic tenu 150 ms sur « Recevoir » pris ; fichier reçu : ${r3.size} octets, SHA-256 calculé dans la page égal à la source : ${r3.sha === info.sha256} ; ${r3.progress} événements de progression ; ${((Date.now() - t3) / 1000).toFixed(1)} s depuis le clic`);
  const c6 = (r3.types || []).find((t) => t.type === "c6:0");
  controle(c6 && c6.blocks_decoded > 0, `programme complet décodé dans le navigateur : ${JSON.stringify(r3.types)}`);
  controle(!r3.stream && !/live/.test(tracks), `caméra libérée à la réception (pistes : ${tracks})`);
  const d = r3.d;
  controle(d && d.frames.processed > 0 && d.camera.settings && d.check && d.check.verified && /capture/.test(d.frames.timestamps || ""),
    `diagnostic : chemin ${d?.frames.path} (${d?.frames.conversion}), horodatages ${d?.frames.timestamps}, caméra ${d?.camera.settings?.width}x${d?.camera.settings?.height} à ${d?.camera.settings?.frameRate} i/s, ${d?.frames.received} images reçues, ${d?.frames.processed} traitées, ${d?.frames.skipped} sautées, décodage médian ${d?.decodeMs.total.median} ms (95e centile ${d?.decodeMs.total.p95}), fichier en ${d?.completeS} s ; réglages : ${d?.camera.locks?.policy}`);
  const fuites = ["deviceId", "groupId", info.sha256, nomAssaini, "rapport"].filter((m) => r3.dtext.includes(m));
  controle(fuites.length === 0, `diagnostic copiable sans identifiant de caméra, ni nom ni empreinte du fichier (${fuites.length ? fuites.join(", ") : "aucune fuite"})`);
  // Enregistrement (téléchargement, attribut save="download") : message prudent, nom assaini.
  const dl = new Promise((res) => { ecouteurs.push((m) => { if (m.method === "Browser.downloadProgress" && m.params.state !== "inProgress") res(m.params.state); }); setTimeout(() => res("délai"), 15000); });
  await cliquer("save");
  const etatDl = await dl;
  const fichiers = readdirSync(telechargements);
  const ecrit = fichiers.length ? readFileSync(join(telechargements, fichiers[0])) : null;
  const shaEcrit = ecrit ? createHash("sha256").update(ecrit).digest("hex") : null;
  const r3s = await ev(`${EL}.shadowRoot.querySelector(".panel").textContent`);
  controle(etatDl === "completed" && shaEcrit === info.sha256 && fichiers[0] === nomAssaini && /Enregistrement demandé au navigateur/.test(r3s),
    `« Enregistrer » : téléchargement ${etatDl}, fichier « ${fichiers[0]} » (nom assaini) écrit, SHA-256 égal : ${shaEcrit === info.sha256} ; message « Enregistrement demandé au navigateur »`);

  // 4. Deuxième session de suite (fichier déjà enregistré : aucune confirmation).
  const t4 = Date.now();
  await cliquer("another");
  const e4 = await attendreEtat(["question", "error"], 60000);
  if (e4 === "question") await cliquer("accept", 0, 900);
  const e4b = await attendreEtat(["received", "error"], 120000);
  const sha4 = await ev(`(async () => { const f = ${EL}.file; return f ? [...new Uint8Array(await crypto.subtle.digest("SHA-256", await f.arrayBuffer()))].map(b => b.toString(16).padStart(2, "0")).join("") : null; })()`);
  controle(e4 === "question" && e4b === "received" && sha4 === info.sha256, `deuxième session de suite : question, fichier reçu, SHA-256 égal (${((Date.now() - t4) / 1000).toFixed(1)} s)`);

  // 5. Fichier reçu non enregistré : confirmation avant de le perdre.
  await cliquer("another");
  const r5 = await ev(`(async () => { await new Promise(r => setTimeout(r, 200)); const sr = ${EL}.shadowRoot;
    return { state: ${EL}.state, text: sr.querySelector(".panel").textContent, discard: !!sr.querySelector('[data-act="discard"]') }; })()`);
  controle(r5.state === "received" && r5.discard && /pas enregistré/.test(r5.text), `« Recevoir un autre fichier » sans avoir enregistré : confirmation demandée (« ${r5.text.match(/Ce fichier[^.]*\./)?.[0]} »)`);
  await cliquer("discard");
  const e5 = await attendreEtat(["question", "error"], 60000);
  controle(e5 === "question", `confirmation donnée : nouvelle réception jusqu'à la question (${e5})`);

  // 6. Arrêt en cours de réception, puis « Reprendre » : même fichier poursuivi.
  await cliquer("accept", 0, 900);
  const avant = await ev(`(async () => { const el = ${EL}; const fin = performance.now() + 20000;
    while (performance.now() < fin && !(el._status && el._status.file && el._status.file.symbols_useful > 0 && el.state === "receiving")) await new Promise(r => setTimeout(r, 20));
    return { state: el.state, useful: el._status.file && el._status.file.symbols_useful }; })()`);
  await cliquer("stop");
  const r6 = await ev(`(async () => { const el = ${EL}; await new Promise(r => setTimeout(r, 300));
    return { state: el.state, stream: !!el._stream, text: el.shadowRoot.querySelector(".panel").textContent }; })()`);
  const tr6 = await pistes();
  controle(avant.state === "receiving" && r6.state === "stopped" && !r6.stream && !/live/.test(tr6),
    `arrêt pendant la réception (${avant.useful} symboles réunis) : état ${r6.state}, caméra libérée ; « ${r6.text.slice(0, 60)}… »`);
  await cliquer("open");
  const e6 = await attendreEtat(["received", "error"], 120000);
  const r6b = await ev(`(() => { const el = ${EL}; return { resumes: el.diagnostics.resumes, final: el._status.final }; })()`);
  controle(e6 === "received" && r6b.resumes === 1 && r6b.final && r6b.final.sha256 === info.sha256,
    `« Reprendre » : même session poursuivie (reprises ${r6b.resumes}), fichier reçu, SHA-256 égal`);

  // 7. « Arrêter » à la souris, clic tenu 100 ms, 20 fois (états recherche, question ou réception).
  let pris = 0;
  const vus = new Set();
  for (let i = 0; i < 20; i += 1) {
    await ev(`${EL}.reset()`);
    await cliquer("open");
    const e = await attendreEtat(["searching", "question", "receiving", "too_big", "error"], 30000);
    vus.add(e);
    await new Promise((r) => setTimeout(r, 150 + 60 * i));
    await cliquer("stop", 100);
    const apres = await ev(`(async () => { await new Promise(r => setTimeout(r, 250)); return { s: ${EL}.state, live: window.__streams.some(st => st.getVideoTracks().some(t => t.readyState === "live")) }; })()`);
    if (apres.s === "stopped" && !apres.live) pris += 1;
  }
  controle(pris === 20, `« Arrêter » tenu 100 ms : ${pris} clics pris sur 20 (états au clic : ${[...vus].join(", ")})`);

  // 8. Course de l'ouverture : stop() puis onglet masqué pendant getUserMedia (retardé de 1,5 s).
  for (const cas of ["stop", "masque"]) {
    await ev(`${EL}.reset(); window.__gumDelay = 1500;`);
    await cliquer("open");
    const r8 = await ev(`(async () => { const el = ${EL};
      await new Promise(r => setTimeout(r, 300));
      const pendant = el.state;
      ${cas === "stop" ? "el.stop();" : 'Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true }); document.dispatchEvent(new Event("visibilitychange"));'}
      await new Promise(r => setTimeout(r, 2500));
      const out = { pendant, state: el.state, live: window.__streams.some(st => st.getVideoTracks().some(t => t.readyState === "live")), gum: window.__gum };
      delete document.visibilityState; window.__gumDelay = 0; return out; })()`);
    controle(r8.pendant === "opening" && r8.state === "stopped" && !r8.live,
      `${cas === "stop" ? "stop()" : "onglet masqué (événement simulé)"} pendant l'ouverture de la caméra : piste obtenue ensuite éteinte aussitôt (aucune piste vivante), état ${r8.state}`);
  }

  // 9. Onglet masqué pendant la recherche : caméra libérée.
  await ev(`${EL}.reset()`);
  await cliquer("open");
  await attendreEtat(["searching", "question"], 30000);
  const autre = await cdp("Target.createTarget", { url: "about:blank" });
  await cdp("Target.activateTarget", { targetId: autre.targetId });
  let r9 = await ev(`(async () => { const fin = performance.now() + 3000;
    while (performance.now() < fin && document.visibilityState === "visible") await new Promise(r => setTimeout(r, 50));
    await new Promise(r => setTimeout(r, 200));
    return { vis: document.visibilityState, state: ${EL}.state, stream: !!${EL}._stream }; })()`);
  let simule = false;
  if (r9.vis === "visible") {
    simule = true;
    r9 = await ev(`(async () => { Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true });
      document.dispatchEvent(new Event("visibilitychange")); await new Promise(r => setTimeout(r, 200));
      const out = { vis: document.visibilityState, state: ${EL}.state, stream: !!${EL}._stream };
      delete document.visibilityState; return out; })()`);
  }
  await cdp("Target.closeTarget", { targetId: autre.targetId });
  await s("Page.bringToFront");
  const tr9 = await pistes();
  controle(r9.state === "stopped" && !r9.stream && !/live/.test(tr9),
    `onglet masqué${simule ? " (événement simulé : l'onglet sans tête restait visible)" : " (autre onglet activé)"} : état ${r9.state}, caméra libérée`);

  // 10. Élément retiré puis réinséré.
  await cliquer("open");
  await attendreEtat(["searching", "question"], 30000);
  const r10 = await ev(`(async () => { const el = ${EL}; const parent = el.parentNode; el.remove();
    await new Promise(r => setTimeout(r, 300));
    const apres = { state: el.state, stream: !!el._stream, worker: !!el._worker,
      live: window.__streams.some(st => st.getVideoTracks().some(t => t.readyState === "live")) };
    parent.append(el); await el._ensureEngine();
    return { apres, reinsere: el.state, worker: el._engine.inWorker,
      button: el.shadowRoot.querySelector('[data-act="open"]')?.textContent }; })()`);
  controle(!r10.apres.stream && !r10.apres.worker && !r10.apres.live && r10.reinsere === "idle" && r10.worker && r10.button,
    `élément retiré : caméra libérée, Worker rendu sans instance ; réinséré : état ${r10.reinsere}, moteur prêt, bouton « ${r10.button} »`);
  await cliquer("open");
  const e10 = await attendreEtat(["question", "error"], 60000);
  controle(e10 === "question", `après réinsertion : réception relancée jusqu'à la question (${e10})`);

  // 11. Fichier trop gros (max-size plus petit que le fichier émis).
  await ev(`${EL}.reset(); ${EL}.setAttribute("max-size", "1000")`);
  await cliquer("open");
  const e11 = await attendreEtat(["too_big", "question", "error"], 60000);
  const r11 = await ev(`(() => { const el = ${EL}; return { tb: el._status.too_big, storage: el._status.storage_bytes, text: el.shadowRoot.querySelector(".panel").textContent }; })()`);
  controle(e11 === "too_big" && r11.tb && r11.tb.name === nomAssaini && r11.tb.max === 1000 && r11.storage === 0 && /Cette page reçoit/.test(r11.text) && !r11.text.includes("‮"),
    `fichier trop gros (max-size 1000) : état ${e11}, nom assaini, aucune question, stockage ${r11.storage} ; « ${r11.text.slice(0, 110)}… »`);
  await cliquer("stop");
  await ev(`${EL}.removeAttribute("max-size"); ${EL}.reset()`);

  // 12. Chemins de repli forcés : chacun jusqu'au fichier reçu.
  for (const chemin of ["callback", "canvas", "animation"]) {
    await ev(`${EL}.reset(); ${EL}.setAttribute("frame-path", "${chemin}")`);
    await cliquer("open");
    const e = await attendreEtat(["question", "error"], 60000);
    if (e === "question") await cliquer("accept", 0, 900);
    const e2 = await attendreEtat(["received", "error"], 120000);
    const r = await ev(`(() => { const d = ${EL}.diagnostics; return { path: d.frames.path, conv: d.frames.conversion, ts: d.frames.timestamps, p: d.frames.processed, s: d.frames.skipped, sha: ${EL}._status.final && ${EL}._status.final.sha256 }; })()`);
    controle(e2 === "received" && r.sha === info.sha256,
      `chemin ${r.path} (${r.conv}, horodatages ${r.ts}) : fichier reçu, SHA-256 égal ; ${r.p} images traitées, ${r.s} sautées`);
  }
  await ev(`${EL}.removeAttribute("frame-path"); ${EL}.reset()`);

  // 13. « Refuser » : plus proposé tant que la page reste ouverte, même dans une nouvelle session.
  await cliquer("open");
  await attendreEtat(["question"], 60000);
  await cliquer("refuse", 0, 900);
  await new Promise((r) => setTimeout(r, 4000));
  const r13 = await ev(`(() => { const el = ${EL}; return { state: el.state, storage: el._status && el._status.storage_bytes,
    text: el.shadowRoot.querySelector(".panel").textContent }; })()`);
  await ev(`${EL}.reset()`);
  await cliquer("open");
  await new Promise((r) => setTimeout(r, 5000));
  const r13b = await ev(`(() => { const el = ${EL}; return { state: el.state, storage: el._status && el._status.storage_bytes, refused: el._status && el._status.refused }; })()`);
  controle(r13.state === "searching" && r13.storage === 0 && /plus propos/.test(r13.text) && r13b.state === "searching" && r13b.storage === 0 && r13b.refused === 1,
    `« Refuser » : aucune nouvelle question en 4 s, ni dans une nouvelle session (5 s, refus rejoué : ${r13b.refused}), stockage ${r13b.storage}`);
  await cliquer("stop");

  // 14. Caméra refusée par le visiteur.
  await cdp("Browser.setPermission", { origin: origine, permission: { name: "camera" }, setting: "denied" });
  await ev(`${EL}.reset()`);
  await cliquer("open");
  const e14 = await attendreEtat(["denied", "searching", "error"], 15000);
  const t14 = await ev(`(() => ${EL}.shadowRoot.querySelector(".panel").textContent)()`);
  controle(e14 === "denied" && /Autorisez la caméra/.test(t14), `caméra refusée : état ${e14}, « ${t14.slice(0, 100)}… »`);
  await cdp("Browser.setPermission", { origin: origine, permission: { name: "camera" }, setting: "granted" });

  // 15. Politique de sécurité, console, réseau.
  const csp = await ev("window.__csp");
  controle(csp.length === 0, `violations de la politique de sécurité : ${csp.length ? csp.join(" | ") : "aucune"} (CSP servie : ${CSP})`);
  controle(consoleMsgs.length === 0, `console : ${consoleMsgs.length ? consoleMsgs.join(" | ") : "aucune erreur ni exception"}`);
  const servis = requetes.slice(servisAvant);
  controle(servis.length === 0 && reseau.length === 0,
    `aucune requête réseau après le chargement : serveur ${servis.length} (${JSON.stringify(servis)}), DevTools ${reseau.length} (${JSON.stringify(reseau.slice(0, 5))})`);
  const temoin = await ev(`(async () => { const d = document.createElement("div"); d.id = "temoin";
    const st = document.createElement("style"); st.textContent = "#temoin { color: rgb(1, 2, 3); }";
    document.body.append(d, st); await new Promise(r => setTimeout(r, 100));
    const refuse = getComputedStyle(d).color !== "rgb(1, 2, 3)"; d.remove(); st.remove(); return { refuse, n: window.__csp.length }; })()`);
  controle(temoin.refuse && temoin.n > 0, `témoin : un <style> en ligne est refusé par la politique servie`);

  // 16. Worker tué pendant la recherche : surveillance, caméra éteinte, état d'erreur.
  reseauActif = false;
  await s("Network.emulateNetworkConditions", { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  await ev(`${EL}.reset()`);
  await cliquer("open");
  await attendreEtat(["searching", "question"], 30000);
  const r16 = await ev(`(async () => { const el = ${EL}; el._worker.terminate();
    const fin = performance.now() + 9000;
    while (performance.now() < fin && el.state !== "error") await new Promise(r => setTimeout(r, 100));
    return { state: el.state, live: window.__streams.some(st => st.getVideoTracks().some(t => t.readyState === "live")),
      text: el.shadowRoot.querySelector(".panel").textContent }; })()`);
  controle(r16.state === "error" && !r16.live, `Worker tué : surveillance déclenchée, état ${r16.state}, caméra éteinte ; « ${r16.text.slice(0, 90)}… »`);

  // 17. Caméra interdite par le site (Permissions-Policy: camera=()).
  await s("Page.navigate", { url: `${origine}/bloque/vorqalux-receiver.html` });
  await ev(`(async () => { for (let i = 0; i < 200 && document.readyState !== "complete"; i++) await new Promise(r => setTimeout(r, 25));
    await customElements.whenDefined("vorqalux-receiver"); await ${EL}._ensureEngine(); })()`);
  await cliquer("open");
  const e17 = await attendreEtat(["denied", "searching", "error"], 15000);
  const r17 = await ev(`(() => ({ text: ${EL}.shadowRoot.querySelector(".panel").textContent, gum: window.__gum }))()`);
  controle(e17 === "denied" && /réglage du site/.test(r17.text) && !/Permissions-Policy/.test(r17.text) && r17.gum === 0,
    `caméra interdite par le site (camera=()) : état ${e17}, caméra demandée ${r17.gum} fois, « ${r17.text.slice(0, 90)}… »`);

  // 18. Politique longue du site : jusqu'au fichier reçu, aucune violation.
  await s("Page.navigate", { url: `${origine}/longue/vorqalux-receiver.html` });
  await ev(`(async () => { for (let i = 0; i < 200 && document.readyState !== "complete"; i++) await new Promise(r => setTimeout(r, 25));
    await customElements.whenDefined("vorqalux-receiver"); await ${EL}._ensureEngine(); })()`);
  await cliquer("open");
  const eL = await attendreEtat(["question", "error", "denied"], 60000);
  if (eL === "question") await cliquer("accept", 0, 900);
  const eL2 = await attendreEtat(["received", "error"], 120000);
  const rL = await ev(`(() => ({ csp: window.__csp.length, sha: ${EL}._status && ${EL}._status.final && ${EL}._status.final.sha256 }))()`);
  controle(eL2 === "received" && rL.sha === info.sha256 && rL.csp === 0,
    `politique longue du site (${CSP_LONGUE.split(";").length} directives) : fichier reçu, SHA-256 égal, ${rL.csp} violation`);

  // 19. Page comme celle du site : script sous /demo/, élément dans le flux, largeur 390 px.
  await s("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 3, mobile: true });
  await s("Page.navigate", { url: `${origine}/site/recevoir.html` });
  const r19 = await ev(`(async () => { for (let i = 0; i < 200 && document.readyState !== "complete"; i++) await new Promise(r => setTimeout(r, 25));
    await customElements.whenDefined("vorqalux-receiver"); const el = ${EL}; await el._ensureEngine();
    const b = el.getBoundingClientRect();
    return { inWorker: el._engine.inWorker, title: el.shadowRoot.querySelector("h2")?.textContent, h: Math.round(b.height), csp: window.__csp.length }; })()`);
  await cliquer("open");
  const e19 = await attendreEtat(["question", "error", "denied"], 60000);
  // Boutons visibles pendant la question : aucun recouvrement (« Arrêter » est dans la barre).
  const r19b = await ev(`(() => { const sr = ${EL}.shadowRoot;
    const r = (b) => { if (!b || b.hidden) return null; const q = b.getBoundingClientRect(); return [q.left, q.top, q.right, q.bottom]; };
    const bs = [...sr.querySelectorAll("button")].filter(b => !b.hidden && b.offsetParent !== null).map(b => [b.dataset.act, r(b)]);
    let over = 0;
    for (let i = 0; i < bs.length; i++) for (let j = i + 1; j < bs.length; j++) {
      const a = bs[i][1], c = bs[j][1];
      const w = Math.min(a[2], c[2]) - Math.max(a[0], c[0]), h = Math.min(a[3], c[3]) - Math.max(a[1], c[1]);
      if (w > 0 && h > 0) over += w * h;
    }
    return { acts: bs.map(b => b[0]), over }; })()`);
  controle(r19.inWorker && r19.title === "Recevoir un fichier" && r19.h >= 300 && e19 === "question" && r19.csp === 0,
    `page comme celle du site (/demo/vorqalux-receiver.js, élément dans le flux, ${r19.h} px de haut, 390 px de large) : moteur dans un Worker, « ${r19.title} », question atteinte (${e19}), aucune violation`);
  controle(r19b.acts.includes("stop") && r19b.acts.includes("accept") && r19b.over === 0,
    `à 390 px pendant la question : boutons ${JSON.stringify(r19b.acts)}, « Arrêter » présent, recouvrement ${r19b.over} px²`);
  console.log(`navigateur ${nav} ; vidéo ${video} (${info.camera.join("x")}, trame ${info.frame.join("x")}, M ${info.module}, ${info.program})`);
} catch (e) {
  console.log(`ÉCHEC  ${e.stack || e.message}`);
  code = 1;
} finally {
  try { ws.close(); } catch { /* fermé */ }
  proc.kill();
  serveur.close();
  await new Promise((r) => setTimeout(r, 700));
  for (const d of [profil, telechargements]) { try { rmSync(d, { recursive: true, force: true }); } catch { /* verrou */ } }
}
if (echecs > 0) code = 1;
console.log(code === 0 ? "web_rx_page : tout passe ; code 0" : `web_rx_page : ${echecs} écart(s) ; code ${code}`);
process.exit(code);
