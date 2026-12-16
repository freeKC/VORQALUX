// Vérification de la page de démonstration du paquet Web dans un navigateur SANS TÊTE (Chrome ou
// Edge) : aucune fenêtre n'est ouverte, rien n'est affiché sur l'écran du poste. Depuis la
// relecture du 2026-12-16 (B2), l'étape 8 fait démarrer l'émission par des clics APPROUVÉS
// (protocole DevTools) dans ce navigateur sans fenêtre, pour reproduire le double appui.
//
//   node tools/web_page.mjs DOSSIER_DIST [NAVIGATEUR] [--echelle F]
//
// Chaque réponse porte la politique de sécurité du contenu du site (CSP sans 'unsafe-inline',
// `CSP` ci-dessous) ; les violations sont comptées dans la page. --sans-type-wasm : le .wasm est
// servi sans le type application/wasm (serveur qui ignorerait le .htaccess), pour éprouver le
// repli de compilation.
// --page-site : page servie comme celles du site (paquet sous /demo/, élément dans le flux).
// --echelle F : facteur d'échelle de l'écran imposé au navigateur (--force-device-scale-factor),
// pour contrôler que le tampon du canvas suit les pixels PHYSIQUES (devicePixelRatio 1,5, 2…).
//
// Sert DOSSIER_DIST sur 127.0.0.1 (port libre, boucle locale seulement), lance le navigateur sans
// tête (profil temporaire, sans extension) et le pilote par le protocole DevTools (WebSocket de
// Node, sans dépendance npm) :
//   1. chargement de vorqalux-sender.html : élément <vorqalux-sender> défini, module WebAssembly compilé,
//      moteur prêt dans un Worker (pas de repli sur le fil principal), langue de la page, tampon
//      du canvas égal à sa taille en pixels physiques (taille CSS × devicePixelRatio) ;
//   2. réseau coupé APRÈS le chargement (émulation DevTools), préparation d'un fichier de
//      300 000 octets par `prepare()` : événement vorqalux-ready, avertissement de scintillement
//      affiché, bouton de démarrage présent ;
//   3. clic PROGRAMMÉ (non approuvé, isTrusted faux) sur « démarrer » : refusé, aucun état ;
//   4. fichier au-delà de la taille maximale : refus (vorqalux-error) ;
//   5. textes en français par l'attribut lang ;
//   7. dépôt d'un fichier par glisser-déposer ;
//   8. bouton de démarrage inactif 1 s ; démarrage par un clic approuvé, trame en niveaux de gris
//      à la taille de la zone ; arrêt par un appui sur la zone puis appuis réflexes répétés (au
//      même endroit et sur « Envoyer de nouveau », encore inactif) : aucun redémarrage ; reprise
//      en deux gestes espacés, avertissement présenté de nouveau ; arrêt par Échap ; aucune
//      requête réseau pendant tout cela ;
//   9. retrait puis réinsertion de l'élément : retour à l'état initial ;
//   6. aucune violation de la politique de sécurité (témoin : un <style> en ligne est refusé),
//      aucune erreur de console ni exception ; style du composant appliqué.
// Code de retour : 0 si tout passe, 1 sinon, 2 si le navigateur ou le dossier manque.
import { createServer } from "node:http";
import { readFileSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { join, extname, normalize } from "node:path";
import { tmpdir } from "node:os";
import { spawn } from "node:child_process";

const args = process.argv.slice(2);
let echelle = null;
const iC = args.indexOf("--csp");
let cspArg = null;
if (iC >= 0) { cspArg = args[iC + 1]; args.splice(iC, 2); }
const iS = args.indexOf("--page-site");
const pageSite = iS >= 0;
if (iS >= 0) args.splice(iS, 1);
const iT = args.indexOf("--sans-type-wasm");
const sansTypeWasm = iT >= 0;
if (iT >= 0) args.splice(iT, 1);
const iE = args.indexOf("--echelle");
if (iE >= 0) { echelle = args[iE + 1]; args.splice(iE, 2); }
const [dist, navArg] = args;
const candidats = [navArg,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/google-chrome", "/usr/bin/chromium"].filter(Boolean);
const nav = candidats.find((c) => existsSync(c));
if (!dist || !existsSync(join(dist, "vorqalux-sender.html"))) {
  console.error("usage : node tools/web_page.mjs DOSSIER_DIST [NAVIGATEUR]");
  process.exit(2);
}
if (!nav) {
  console.error("aucun navigateur sans tête trouvé (Chrome ou Edge) : NOT RUN");
  process.exit(2);
}

let echecs = 0;
const controle = (ok, message) => {
  console.log(`${ok ? "OK    " : "ÉCHEC "} ${message}`);
  if (!ok) echecs += 1;
};

// Serveur statique minimal (types MIME du paquet).
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
  ".wasm": sansTypeWasm ? "application/octet-stream" : "application/wasm", ".txt": "text/plain; charset=utf-8" };
// Politique du site (lot site, 2026-12-16), en en-tête HTTP de chaque réponse.
// Politique EXACTE servie par le site (en-tête HTTP de son .htaccess, transmise par le lot site le
// 2026-12-16 ; sa balise meta est la même sans frame-ancestors) ; --csp la remplace (par exemple
// par le résumé du pilote : "default-src 'self'; script-src 'self' 'wasm-unsafe-eval';
// style-src 'self'; img-src 'self' data: blob:; frame-ancestors 'none'").
const CSP_META = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; "
  + "img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; worker-src 'self' blob:; "
  + "media-src 'self' blob:; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'";
const CSP = cspArg || `${CSP_META}; frame-ancestors 'none'`;
const requetes = [];
// --page-site : page comme celles du site (/try/), paquet servi sous /demo/, élément sans `fill`,
// script en fin de corps, langue écrite dans l'attribut.
const PAGE_SITE = `<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${CSP_META}"><title>Try</title></head>
<body>
<p>Site page (simulated): the sender below never uploads your file.</p>
<vorqalux-sender lang="en"></vorqalux-sender>
<script type="module" src="/demo/vorqalux-sender.js"></script>
</body>
</html>
`;
const serveur = createServer((req, res) => {
  let chemin = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname)).replace(/^[\\/]+/, "");
  if (pageSite && (chemin === "" || chemin === "index.html" || chemin === "try" || chemin.replace(/\\/g, "/") === "try/index.html")) {
    requetes.push("try/index.html");
    res.writeHead(200, { "content-type": TYPES[".html"], "content-security-policy": CSP });
    res.end(PAGE_SITE);
    return;
  }
  if (pageSite) {
    const c = chemin.replace(/\\/g, "/");
    if (!c.startsWith("demo/")) { requetes.push(chemin); res.writeHead(404); res.end(); return; }
    chemin = c.slice(5);
  }
  const f = join(dist, chemin === "" ? "vorqalux-sender.html" : chemin);
  requetes.push(chemin || "vorqalux-sender.html");
  if (!f.startsWith(normalize(dist)) || !existsSync(f)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { "content-type": TYPES[extname(f)] || "application/octet-stream",
    "content-security-policy": CSP });
  res.end(readFileSync(f));
});
await new Promise((r) => serveur.listen(0, "127.0.0.1", r));
// Mode fenêtre (#fenetre) : l'émission sans tête ne demande pas le plein écran.
const url = `http://127.0.0.1:${serveur.address().port}/${pageSite ? "try/index.html" : "vorqalux-sender.html"}#fenetre`;

const profil = mkdtempSync(join(tmpdir(), "vq-web-page-"));
const proc = spawn(nav, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profil}`,
  "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync",
  "--disable-background-networking", "--lang=en-US",
  ...(echelle ? [`--force-device-scale-factor=${echelle}`] : []), "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const wsUrl = await new Promise((resolve, reject) => {
  let tampon = "";
  const t = setTimeout(() => reject(new Error("DevTools : pas d'adresse")), 20000);
  proc.stderr.on("data", (d) => {
    tampon += d.toString();
    const m = tampon.match(/DevTools listening on (ws:\/\/\S+)/);
    if (m) { clearTimeout(t); resolve(m[1]); }
  });
});

const ws = new WebSocket(wsUrl);
await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
let id = 0;
const attente = new Map();
const consoleMsgs = [];
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && attente.has(m.id)) { attente.get(m.id)(m); attente.delete(m.id); return; }
  if (m.method === "Runtime.exceptionThrown") consoleMsgs.push(`exception : ${m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text}`);
  if (m.method === "Runtime.consoleAPICalled" && ["error", "warning", "assert"].includes(m.params.type)) consoleMsgs.push(`console.${m.params.type} : ${m.params.args.map((a) => a.value ?? a.description).join(" ")}`);
  // L'icône de la page (favicon.ico, demandée d'office par le navigateur) n'est pas dans le
  // paquet : son absence n'est pas une erreur du composant.
  if (m.method === "Log.entryAdded" && m.params.entry.level === "error" && !/favicon\.ico$/.test(m.params.entry.url || "")) consoleMsgs.push(`log : ${m.params.entry.text} ${m.params.entry.url || ""}`);
};
const cdp = (method, params = {}, sessionId) => new Promise((resolve, reject) => {
  id += 1;
  attente.set(id, (m) => (m.error ? reject(new Error(`${method} : ${m.error.message}`)) : resolve(m.result)));
  ws.send(JSON.stringify({ id, method, params, sessionId }));
});

let code = 0;
try {
  const { targetId } = await cdp("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await cdp("Target.attachToTarget", { targetId, flatten: true });
  const s = (m, p) => cdp(m, p, sessionId);
  await s("Runtime.enable");
  await s("Log.enable");
  await s("Network.enable");
  await s("Page.enable");
  // Violations de la politique comptées dès le chargement.
  await s("Page.addScriptToEvaluateOnNewDocument", { source:
    "window.__csp = []; document.addEventListener('securitypolicyviolation', e => window.__csp.push(e.violatedDirective + ' ' + e.blockedURI));" });
  // Onglet au premier plan : sans cela, un onglet sans tête peut rester « masqué » (aucune image
  // rendue, ni requestAnimationFrame ni ResizeObserver).
  await s("Page.bringToFront");
  const t0 = Date.now();
  await s("Page.navigate", { url });
  const ev = async (expr) => {
    const r = await s("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true, timeout: 60000 });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  // 1. Chargement.
  const r1 = await ev(`(async () => {
    for (let i = 0; i < 200 && document.readyState !== "complete"; i++) await new Promise(r => setTimeout(r, 25));
    await customElements.whenDefined("vorqalux-sender");
    const el = document.querySelector("vorqalux-sender");
    const t = performance.now();
    await el._ensureEngine();
    // Deux images rendues (ResizeObserver livré avant la seconde), bornées à 2 s.
    const raf = await Promise.race([
      new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(true)))),
      new Promise(r => setTimeout(() => r(false), 2000))]);
    const sr = el.shadowRoot;
    return { lang: document.documentElement.lang, state: el.state, inWorker: el._worker instanceof Worker,
      maxBytes: el._maxBytes, readyMs: performance.now() - t, sinceNav: performance.now(),
      canvas: [sr.querySelector("canvas").width, sr.querySelector("canvas").height],
      rect: [sr.querySelector("canvas").getBoundingClientRect().width, sr.querySelector("canvas").getBoundingClientRect().height],
      box: [sr.querySelector("canvas").clientWidth, sr.querySelector("canvas").clientHeight, el.clientWidth, el.clientHeight, JSON.stringify(el._phys), document.visibilityState, "raf " + raf],
      dpr: devicePixelRatio, title: sr.querySelector("h2")?.textContent,
      barBg: getComputedStyle(sr.querySelector(".bar")).backgroundColor,
      hostPos: getComputedStyle(el).position, adopted: sr.adoptedStyleSheets.length,
      buttons: [...sr.querySelectorAll("button")].filter(b => !b.hidden).map(b => b.textContent) };
  })()`);
  controle(r1.state === "idle" && r1.inWorker === true && r1.maxBytes === 33554432,
    `chargement : état ${r1.state}, moteur dans un Worker ${r1.inWorker}, taille maximale ${r1.maxBytes} octets, moteur prêt ${Math.round(r1.sinceNav)} ms après la navigation, langue ${r1.lang}, canvas ${r1.canvas.join("x")} (dpr ${r1.dpr}, boîtes ${r1.box.join(" ")}), boutons ${JSON.stringify(r1.buttons)}`);
  controle(r1.title === "VORQALUX sender (experimental)", `titre anglais : « ${r1.title} »`);
  controle(r1.barBg === "rgb(21, 23, 28)" && r1.hostPos === (pageSite ? "relative" : "fixed") && r1.adopted === 1,
    `style du composant appliqué sous la politique sans 'unsafe-inline' (feuille construite : ${r1.adopted}, fond de la barre ${r1.barBg}, attribut fill : position ${r1.hostPos})`);
  // Taille physique : celle que livre ResizeObserver (devicePixelContentBoxSize, entière), à moins
  // d'un pixel de la taille CSS fractionnaire × devicePixelRatio.
  controle(Math.abs(r1.canvas[0] - r1.rect[0] * r1.dpr) < 1 && Math.abs(r1.canvas[1] - r1.rect[1] * r1.dpr) < 1,
    `tampon du canvas à la taille physique : ${r1.canvas.join("x")} pour ${r1.rect.map((v) => v.toFixed(2)).join("x")} px CSS à dpr ${r1.dpr} (zone de trame ${r1.canvas[0] - 16}x${r1.canvas[1] - 16})`);

  // 2. Hors ligne après chargement, préparation sans émission.
  await s("Network.emulateNetworkConditions", { offline: true, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  const avant = requetes.length;
  const r2 = await ev(`(async () => {
    const el = document.querySelector("vorqalux-sender");
    const d = new Uint8Array(300000);
    for (let i = 0; i < d.length; i += 65536) crypto.getRandomValues(d.subarray(i, Math.min(d.length, i + 65536)));
    const prog = [];
    el.addEventListener("vorqalux-progress", e => prog.push(e.detail.phase));
    const fin = new Promise(res => {
      el.addEventListener("vorqalux-ready", e => res({ ok: true, d: e.detail }), { once: true });
      el.addEventListener("vorqalux-error", e => res({ ok: false, d: e.detail }), { once: true });
    });
    const t = performance.now();
    el.prepare(new Blob([d]), "essai.bin");
    const r = await fin;
    const sr = el.shadowRoot;
    return { ...r, ms: performance.now() - t, state: el.state, prog: [...new Set(prog)],
      warn: sr.querySelector(".warn")?.textContent || null,
      start: sr.querySelector('[data-act="start"]')?.textContent || null,
      panelHidden: sr.querySelector(".panel").hidden };
  })()`);
  controle(r2.ok && r2.state === "ready" && r2.d.size === 300000 && /^[0-9a-f]{64}$/.test(r2.d.sha256),
    `hors ligne après chargement : préparation de 300 000 octets en ${Math.round(r2.ms)} ms (${r2.d.chunks} chunks, manifeste ${String(r2.d.manifestId).slice(0, 16)}…), progression ${JSON.stringify(r2.prog)}, état ${r2.state}`);
  controle(requetes.length === avant, `aucune requête réseau pendant la préparation (${requetes.length - avant})`);
  controle(!!r2.warn && /flashing|flicker/i.test(r2.warn) && !!r2.start && r2.panelHidden === false,
    `avertissement avant démarrage affiché : « ${(r2.warn || "").slice(0, 90)}… » ; bouton « ${r2.start} »`);

  // 3. Clic programmé (non approuvé) : refusé.
  const r3 = await ev(`(async () => {
    const el = document.querySelector("vorqalux-sender");
    let demarre = false;
    el.addEventListener("vorqalux-start", () => { demarre = true; }, { once: true });
    el.shadowRoot.querySelector('[data-act="start"]').click();
    await new Promise(r => setTimeout(r, 1500));
    return { state: el.state, demarre, fullscreen: !!document.fullscreenElement };
  })()`);
  controle(r3.state === "ready" && !r3.demarre && !r3.fullscreen,
    `clic non approuvé sur « démarrer » refusé : état ${r3.state}, aucun démarrage, plein écran ${r3.fullscreen}`);

  // Clics et touches APPROUVÉS (isTrusted), produits par le protocole DevTools.
  const rect = (sel) => ev(`(() => {
    const t = document.querySelector("vorqalux-sender").shadowRoot.querySelector(${JSON.stringify(sel)});
    if (!t || t.hidden) return null;
    if (t.tagName !== "CANVAS") t.scrollIntoView({ block: "center", inline: "center" });
    const r = t.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2, disabled: !!t.disabled };
  })()`);
  const tap = async (p) => {
    await s("Input.dispatchMouseEvent", { type: "mousePressed", x: p.x, y: p.y, button: "left", clickCount: 1 });
    await s("Input.dispatchMouseEvent", { type: "mouseReleased", x: p.x, y: p.y, button: "left", clickCount: 1 });
  };
  const pause = (ms) => new Promise((r) => setTimeout(r, ms));
  const etat = () => ev(`document.querySelector("vorqalux-sender").state`);
  await ev(`(() => {
    const el = document.querySelector("vorqalux-sender");
    window.__etats = []; window.__departs = 0; window.__arrets = [];
    el.addEventListener("vorqalux-state", e => window.__etats.push(e.detail.state));
    el.addEventListener("vorqalux-start", () => { window.__departs += 1; });
    el.addEventListener("vorqalux-stop", e => window.__arrets.push(e.detail.reason));
  })()`);

  // 7. Dépôt par glisser-déposer (DataTransfer construit dans la page : l'événement n'est pas
  //    approuvé, le composant n'en exige pas pour un dépôt).
  const r7 = await ev(`(async () => {
    const el = document.querySelector("vorqalux-sender");
    const d = new Uint8Array(200000);
    for (let i = 0; i < d.length; i += 65536) crypto.getRandomValues(d.subarray(i, Math.min(d.length, i + 65536)));
    const f = new File([d], "depose.bin");
    const dt = new DataTransfer(); dt.items.add(f);
    const fin = new Promise(res => {
      el.addEventListener("vorqalux-ready", e => res({ ok: true, d: e.detail }), { once: true });
      el.addEventListener("vorqalux-error", e => res({ ok: false, d: e.detail }), { once: true });
    });
    el.dispatchEvent(new DragEvent("dragover", { dataTransfer: dt, bubbles: true, cancelable: true }));
    el.dispatchEvent(new DragEvent("drop", { dataTransfer: dt, bubbles: true, cancelable: true }));
    const r = await fin;
    return { ...r, state: el.state };
  })()`);
  controle(r7.ok && r7.d.name === "depose.bin" && r7.d.size === 200000 && r7.state === "ready",
    `dépôt d'un fichier : préparé (${r7.d.name}, ${r7.d.size} octets), état ${r7.state}`);

  // 8. Démarrage par un clic approuvé, puis double appui réflexe après l'arrêt (relecture B2).
  const avantEmission = requetes.length;
  let b = await rect('[data-act="start"]');
  controle(b && b.disabled === true, `bouton de démarrage inactif juste après l'avertissement (${b && b.disabled})`);
  await tap(b);
  await pause(300);
  controle((await etat()) === "ready", `clic approuvé pendant le délai d'activation : refusé (état ${await etat()})`);
  await pause(900);
  b = await rect('[data-act="start"]');
  await tap(b);
  let e8 = "";
  for (let i = 0; i < 60 && e8 !== "sending"; i += 1) { await pause(100); e8 = await etat(); }
  const vu = await ev(`(async () => {
    const el = document.querySelector("vorqalux-sender");
    if (!el._info) return { echec: el.state + " / " + el.shadowRoot.querySelector(".status").textContent + " / " + JSON.stringify(el._phys) + " " + JSON.stringify(el.shadowRoot.querySelector("canvas").getBoundingClientRect()) + " vv " + (window.visualViewport && visualViewport.scale) + " off " + el.shadowRoot.querySelector("canvas").offsetWidth };
    for (let i = 0; i < 40 && !window.__departs; i++) await new Promise(r => setTimeout(r, 50));
    const c = el.shadowRoot.querySelector("canvas");
    const g = c.getContext("2d");
    const i = el._info;
    const px = g.getImageData(8 + i.origin_x, 8 + i.origin_y, i.frame_width, i.frame_height).data;
    let gris = true, niveaux = new Set();
    for (let k = 0; k < px.length; k += 4 * 97) { if (px[k] !== px[k + 1] || px[k] !== px[k + 2] || px[k + 3] !== 255) gris = false; niveaux.add(px[k]); }
    const marge = g.getImageData(0, 0, 8, 8).data.every((v, k) => (k % 4 === 3 ? v === 255 : v === 0));
    return { departs: window.__departs, gris, niveaux: niveaux.size, marge, trame: [i.frame_width, i.frame_height], hz: el._hz, zone: [c.width - 16, c.height - 16] };
  })()`);
  if (vu.echec) console.log(`  émission sans info de trame : ${vu.echec}`);
  controle(!vu.echec && e8 === "sending" && vu.departs === 1 && vu.gris && vu.niveaux > 2 && vu.marge
    && vu.trame[0] === vu.zone[0] && vu.trame[1] === vu.zone[1],
    `émission sans tête (aucune fenêtre affichée) : état ${e8}, vorqalux-start ${vu.departs} fois, trame ${vu.trame.join("x")} en niveaux de gris (${vu.niveaux} niveaux relevés), marge noire, cadence mesurée ${vu.hz && vu.hz.toFixed(1)} Hz`);
  const centre = await rect("canvas");
  await tap(centre); // arrêt par un appui sur la zone
  const apresArret = await etat();
  for (const d of [120, 250, 400]) {
    await pause(d);
    await tap(centre); // appuis réflexes au même endroit
    const a = await rect('[data-act="again"]');
    if (a) await tap(a); // et sur le bouton de reprise, encore inactif
  }
  const r8 = await ev(`({ state: document.querySelector("vorqalux-sender").state, departs: window.__departs, arrets: window.__arrets.slice() })`);
  controle(apresArret === "stopped" && r8.state === "stopped" && r8.departs === 1,
    `double appui après l'arrêt : état ${r8.state}, aucun redémarrage (vorqalux-start ${r8.departs} fois), arrêts ${JSON.stringify(r8.arrets)}`);
  await pause(1700);
  await tap(await rect('[data-act="again"]'));
  await pause(150);
  const avert = await ev(`!!document.querySelector("vorqalux-sender").shadowRoot.querySelector(".warn")`);
  b = await rect('[data-act="start"]');
  await tap(b); // tout de suite : bouton encore inactif
  await pause(200);
  const r8b = await ev(`({ state: document.querySelector("vorqalux-sender").state, departs: window.__departs })`);
  controle(avert && r8b.state === "ready" && r8b.departs === 1,
    `reprise : « Envoyer de nouveau » (après 1,5 s) présente de nouveau l'avertissement ; appui immédiat sur « démarrer » refusé (état ${r8b.state})`);
  await pause(1100);
  await tap(await rect('[data-act="start"]'));
  e8 = "";
  for (let i = 0; i < 60 && e8 !== "sending"; i += 1) { await pause(100); e8 = await etat(); }
  await s("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
  await s("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
  await pause(100);
  const r8c = await ev(`({ state: document.querySelector("vorqalux-sender").state, arrets: window.__arrets.slice(), etats: window.__etats.slice() })`);
  controle(e8 === "sending" && r8c.state === "stopped" && r8c.arrets.at(-1) === "escape",
    `second démarrage puis arrêt par Échap : ${r8c.state} ; suite des états ${r8c.etats.join(" > ")}`);
  // Pixels inexacts (relecture C7) : élément mis à l'échelle par une transformation CSS de la
  // page : envoi suspendu avec un message ; transformation retirée : reprise ; arrêt par le bouton.
  await pause(1700);
  await tap(await rect('[data-act="again"]'));
  await pause(1200);
  const departsAvant = await ev(`window.__departs`);
  await ev(`document.querySelector("vorqalux-sender").style.transform = "scale(0.9)"`);
  await tap(await rect('[data-act="start"]'));
  let e8d = "";
  for (let i = 0; i < 40 && e8d !== "suspended"; i += 1) { await pause(100); e8d = await etat(); }
  const msgInexact = await ev(`document.querySelector("vorqalux-sender").shadowRoot.querySelector(".status").textContent`);
  const partiInexact = await ev(`window.__departs`);
  await ev(`(() => { const el = document.querySelector("vorqalux-sender"); el.style.transform = ""; window.visualViewport && visualViewport.dispatchEvent(new Event("resize")); })()`);
  let e8e = "";
  for (let i = 0; i < 60 && e8e !== "sending"; i += 1) { await pause(100); e8e = await etat(); }
  await tap(await rect("button.stop"));
  await pause(100);
  const r8e = await ev(`({ state: document.querySelector("vorqalux-sender").state, arrets: window.__arrets.slice(), departs: window.__departs })`);
  controle(e8d === "suspended" && /scal|échelle/i.test(msgInexact) && partiInexact === departsAvant && e8e === "sending" && r8e.state === "stopped" && r8e.arrets.at(-1) === "button",
    `pixels inexacts (transformation CSS) : envoi suspendu (« ${msgInexact.slice(0, 70)}… »), aucun état montré (vorqalux-start ${partiInexact - departsAvant} fois) ; transformation retirée : reprise (${e8e}), arrêts ${JSON.stringify(r8e.arrets)} ; arrêt par le bouton (${r8e.state})`);
  controle(requetes.length === avantEmission,
    `aucune requête réseau pendant les émissions et les arrêts (${requetes.length - avantEmission}) : le fichier du visiteur ne quitte pas le navigateur`);

  // 9. Retrait puis réinsertion de l'élément (relecture C2) : retour à l'état initial.
  const r9 = await ev(`(async () => {
    const el = document.querySelector("vorqalux-sender");
    const p = el.parentNode;
    el.remove();
    await new Promise(r => setTimeout(r, 50));
    p.append(el);
    await new Promise(r => setTimeout(r, 300));
    return { state: el.state, start: !!el.shadowRoot.querySelector('[data-act="start"]'), choose: !!el.shadowRoot.querySelector('[data-act="choose"]') };
  })()`);
  controle(r9.state === "idle" && !r9.start && r9.choose, `retrait puis réinsertion : état ${r9.state}, aucun bouton de démarrage, choix d'un fichier proposé`);

  // 4. Trop gros.
  const r4 = await ev(`(async () => {
    const el = document.querySelector("vorqalux-sender");
    const fin = new Promise(res => el.addEventListener("vorqalux-error", e => res(e.detail), { once: true }));
    el.prepare(new Blob([new Uint8Array(el._maxBytes + 1)]), "gros.bin");
    return await fin;
  })()`);
  controle(/too large/i.test(r4.message), `fichier au-delà de la taille maximale refusé : « ${r4.message} »`);

  // 5. Français.
  const r5 = await ev(`(async () => {
    const el = document.querySelector("vorqalux-sender");
    el.setAttribute("lang", "fr");
    await new Promise(r => setTimeout(r, 50));
    const sr = el.shadowRoot;
    return { title: sr.querySelector("h2")?.textContent, buttons: [...sr.querySelectorAll("button")].filter(b => !b.hidden).map(b => b.textContent) };
  })()`);
  controle(r5.title === "Émetteur VORQALUX (expérimental)", `textes français par lang="fr" : « ${r5.title} », boutons ${JSON.stringify(r5.buttons)}`);

  // 6. Politique de sécurité et console.
  const csp = await ev("window.__csp");
  controle(csp.length === 0, `violations de la politique de sécurité : ${csp.length ? csp.join(" | ") : "aucune"}${sansTypeWasm ? " (.wasm servi sans application/wasm)" : ""}`);
  controle(consoleMsgs.length === 0, `console : ${consoleMsgs.length ? consoleMsgs.join(" | ") : "aucune erreur ni exception"}`);
  // Témoin : la politique est bien appliquée (un <style> en ligne est refusé).
  const temoin = await ev(`(async () => {
    const d = document.createElement("div"); d.id = "temoin-csp";
    const st = document.createElement("style"); st.textContent = "#temoin-csp { color: rgb(1, 2, 3); }";
    document.body.append(d, st);
    await new Promise(r => setTimeout(r, 100));
    const refuse = getComputedStyle(d).color !== "rgb(1, 2, 3)";
    d.remove(); st.remove();
    return { refuse, violations: window.__csp.length };
  })()`);
  controle(temoin.refuse && temoin.violations > 0, `témoin : un <style> en ligne est refusé par la politique servie (${temoin.violations} violation relevée)`);
  console.log(`requêtes servies : ${JSON.stringify(requetes)} ; navigateur ${nav} ; ${Date.now() - t0} ms`);
} catch (e) {
  console.log(`ÉCHEC  ${e.message}`);
  code = 1;
} finally {
  try { ws.close(); } catch { /* fermé */ }
  proc.kill();
  serveur.close();
  await new Promise((r) => setTimeout(r, 500));
  try { rmSync(profil, { recursive: true, force: true }); } catch { /* verrou du navigateur */ }
}
if (echecs > 0) code = 1;
console.log(code === 0 ? "web_page : tout passe ; code 0" : `web_page : ${echecs} écart(s) ; code ${code}`);
process.exit(code);
