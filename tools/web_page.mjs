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
// --exemples : DOSSIER_DIST est le dossier de l'archive (tools/build-web.sh --archive) ; contrôle
// des deux pages d'exemple telles quelles (choose-a-file.html, send-this-file.html et son
// sample.txt, rien d'ajouté : aucune réponse 404), du cadre sans réglage aux tailles 360 × 640,
// 1366 × 657 et 1600 × 870 (aucun débordement, panneau atteignable), du départ dans la page
// (cadre amené dans la fenêtre, suspension quand la zone en sort) et de la vitesse figée au
// départ, au lieu de la page de démonstration.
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
//   8. bouton de démarrage inactif 1 s ; démarrage dans la page par un clic approuvé, trame en
//      niveaux de gris à la taille de la zone ; plein écran et retour sans arrêt ; arrêt par un
//      appui sur la zone puis appuis réflexes répétés (au même endroit et sur « Recommencer
//      l'envoi », encore inactif) : aucun redémarrage ; reprise après 1,5 s ; arrêt par Échap ;
//      chaque départ précédé de la ligne d'avertissement à l'écran ; aucune requête réseau ;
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
const iX = args.indexOf("--exemples");
const exemples = iX >= 0;
if (iX >= 0) args.splice(iX, 1);
const iE = args.indexOf("--echelle");
if (iE >= 0) { echelle = args[iE + 1]; args.splice(iE, 2); }
const [dist, navArg] = args;
const candidats = [navArg,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser",
  "/snap/bin/chromium"].filter(Boolean);
const nav = candidats.find((c) => existsSync(c));
const EXEMPLES = ["choose-a-file.html", "send-this-file.html"];
if (!dist || !existsSync(join(dist, "vorqalux-sender.html"))
  || (exemples && !EXEMPLES.every((f) => existsSync(join(dist, f))))) {
  console.error("usage : node tools/web_page.mjs DOSSIER_DIST [NAVIGATEUR] [--exemples] [--page-site] [--echelle F]");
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
// --exemples : fichier de l'attribut `src` de send-this-file.html, servi tel qu'il est dans
// l'archive (rien n'est ajouté) ; toute réponse 404 est relevée.
const FICHIER_SRC = "sample.txt";
const introuvables = [];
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
  if (!f.startsWith(normalize(dist)) || !existsSync(f)) {
    if (chemin !== "favicon.ico") introuvables.push(chemin);
    res.writeHead(404); res.end(); return;
  }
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
  "--disable-background-networking", "--lang=en-US", "--window-size=1280,900",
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

// Pages d'exemple de l'archive, chargées telles quelles : composant défini, moteur prêt dans un
// Worker, choix d'un fichier (choose-a-file) ou fichier du site par un clic approuvé
// (send-this-file), avertissement affiché avec le bouton de démarrage ; politique et console
// propres. Les clics viennent du protocole DevTools (approuvés).
async function controleExemples(s) {
  const ev = async (expr) => {
    const r = await s("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true, timeout: 60000 });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  const pause = (ms) => new Promise((r) => setTimeout(r, ms));
  // Journal des départs (window.__departs) : l'émetteur passe à « sending » à la réponse du Worker,
  // mais n'émet vorqalux-start qu'au premier état AFFICHÉ, une image d'animation plus tard. On
  // attend donc le journal lui-même (au plus `ms`), jamais l'état seul. Rend le nombre de départs.
  const attendreDeparts = (n, ms = 3000) => ev(`(async () => { const fin = performance.now() + ${ms};
    while (performance.now() < fin && window.__departs.length < ${n}) await new Promise(r => setTimeout(r, 25));
    return window.__departs.length; })()`);
  const tap = async (p) => {
    await s("Input.dispatchMouseEvent", { type: "mousePressed", x: p.x, y: p.y, button: "left", clickCount: 1 });
    await s("Input.dispatchMouseEvent", { type: "mouseReleased", x: p.x, y: p.y, button: "left", clickCount: 1 });
  };
  // Centre d'un élément du composant, sans faire défiler la page.
  const centre = (sel) => ev(`(() => { const t = document.querySelector("vorqalux-sender").shadowRoot.querySelector(${JSON.stringify(sel)});
    if (!t || t.hidden) return null; const q = t.getBoundingClientRect();
    return { x: q.left + q.width / 2, y: q.top + q.height / 2, text: t.textContent, disabled: t.disabled }; })()`);
  const base = `http://127.0.0.1:${serveur.address().port}/`;
  const tailleSrc = existsSync(join(dist, FICHIER_SRC)) ? readFileSync(join(dist, FICHIER_SRC)).length : -1;
  for (const page of EXEMPLES) {
    const lignes = readFileSync(join(dist, page), "utf8").split("\n").filter((l) => l.trim()).length;
    controle(lignes < 20, `${page} : ${lignes} lignes`);
    await s("Page.navigate", { url: base + page });
    const r = await ev(`(async () => {
      for (let i = 0; i < 200 && document.readyState !== "complete"; i++) await new Promise(r => setTimeout(r, 25));
      await customElements.whenDefined("vorqalux-sender");
      const el = document.querySelector("vorqalux-sender");
      await el._ensureEngine();
      await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
      const sr = el.shadowRoot;
      window.__pret = new Promise(res => {
        el.addEventListener("vorqalux-ready", e => res({ ok: true, d: e.detail }), { once: true });
        el.addEventListener("vorqalux-error", e => res({ ok: false, d: e.detail }), { once: true });
      });
      window.__departs = [];
      el.addEventListener("vorqalux-start", (e) => window.__departs.push(e.detail));
      const h = el.getBoundingClientRect().height, w = el.getBoundingClientRect().width;
      return { state: el.state, inWorker: el._worker instanceof Worker, w, h, src: el.getAttribute("src"),
        buttons: [...sr.querySelectorAll("button")].filter(b => !b.hidden).map(b => b.textContent) };
    })()`);
    controle(r.state === "idle" && r.inWorker && r.h >= 240 && Math.abs(r.w / r.h - 16 / 9) < 0.02,
      `${page} : composant chargé (état ${r.state}, Worker ${r.inWorker}, cadre ${Math.round(r.w)}x${Math.round(r.h)}), boutons ${JSON.stringify(r.buttons)}`);
    if (page === "send-this-file.html") {
      const b = await centre('[data-act="src"]');
      controle(!!b && /sample\.txt/.test(b.text), `${page} : bouton du fichier du site « ${b && b.text} »`);
      if (b) await tap(b);
    } else {
      controle(r.buttons.length >= 1, `${page} : bouton de choix présent`);
      await ev(`(() => { const d = new Uint8Array(120000); for (let i = 0; i < d.length; i += 65536) crypto.getRandomValues(d.subarray(i, i + 65536));
        document.querySelector("vorqalux-sender").prepare(new Blob([d]), "notes.txt"); })()`);
    }
    const p = await ev(`(async () => {
      const r = await Promise.race([window.__pret, new Promise(res => setTimeout(() => res({ ok: false, d: "délai" }), 30000))]);
      const sr = document.querySelector("vorqalux-sender").shadowRoot;
      const warn = sr.querySelector(".warn"), start = sr.querySelector('[data-act="start"]');
      return { ...r, state: document.querySelector("vorqalux-sender").state, warn: warn ? warn.textContent : null,
        memePanneau: !!(warn && start && warn.closest(".panel") === start.closest(".panel")) };
    })()`);
    const nomAttendu = page === "send-this-file.html" ? FICHIER_SRC : "notes.txt";
    const tailleAttendue = page === "send-this-file.html" ? tailleSrc : 120000;
    controle(p.ok && p.state === "ready" && p.d.name === nomAttendu && p.d.size === tailleAttendue && !!p.warn && p.memePanneau,
      `${page} : fichier prêt (${p.ok ? `${p.d.name}, ${p.d.size} octets` : JSON.stringify(p.d)}), avertissement dans le panneau du bouton de démarrage : ${p.memePanneau}`);

    if (page === "choose-a-file.html") {
      // C1 et C8 : cadre sans réglage de la page, à trois tailles de fenêtre (émulation DevTools).
      for (const [w, h, mobile] of [[360, 640, true], [1366, 657, false], [1600, 870, false]]) {
        await s("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: 0, mobile });
        await pause(400);
        const c = await ev(`(() => {
          const el = document.querySelector("vorqalux-sender"), q = el.getBoundingClientRect();
          const panel = el.shadowRoot.querySelector(".panel"), pq = panel.getBoundingClientRect();
          panel.scrollTop = 0;
          const fichier = el.shadowRoot.querySelector(".card p").getBoundingClientRect();
          panel.scrollTop = panel.scrollHeight;
          const dep = el.shadowRoot.querySelector('[data-act="start"]').getBoundingClientRect();
          const pq2 = panel.getBoundingClientRect();
          panel.scrollTop = 0;
          return { vw: innerWidth, vh: innerHeight, w: q.width, h: q.height, left: q.left, right: q.right,
            sw: document.documentElement.scrollWidth, haut: fichier.top >= pq.top - 0.5,
            bas: dep.bottom <= pq2.bottom + 0.5 && dep.top >= pq2.top - 0.5 };
        })()`);
        controle(c.right <= c.vw + 0.5 && c.left >= -0.5 && c.sw <= c.vw && c.h <= c.vh && c.haut && c.bas,
          `cadre sans réglage dans une fenêtre ${c.vw}x${c.vh} : ${Math.round(c.w)}x${Math.round(c.h)}, aucun débordement (largeur du document ${c.sw}) ; panneau atteignable (haut ${c.haut}, bouton de départ ${c.bas})`);
      }
      await s("Emulation.clearDeviceMetricsOverride");
      await pause(400);

      // C2 : départ dans la page avec le cadre en partie hors de la fenêtre : le cadre y est
      // amené avant la première trame ; puis défilement pendant l'émission : suspension, reprise.
      await ev(`(() => { const d = document.createElement("div"); d.id = "espace"; d.style.height = "2000px";
        document.body.append(d); const el = document.querySelector("vorqalux-sender");
        window.scrollTo(0, el.getBoundingClientRect().top + scrollY + 120); })()`);
      await pause(1300);
      const b = await centre('[data-act="start"]');
      const avant = await ev(`document.querySelector("vorqalux-sender").getBoundingClientRect().top`);
      if (b) await tap(b);
      let etat = "";
      for (let i = 0; i < 60 && etat !== "sending"; i += 1) { await pause(100); etat = await ev(`document.querySelector("vorqalux-sender").state`); }
      await attendreDeparts(1);
      const vu = await ev(`(() => { const q = document.querySelector("vorqalux-sender").shadowRoot.querySelector("canvas").getBoundingClientRect();
        return { top: q.top, bottom: q.bottom, vh: innerHeight, departs: window.__departs.length }; })()`);
      controle(avant < -100 && etat === "sending" && vu.top >= 0 && vu.bottom <= vu.vh && vu.departs === 1,
        `départ dans la page, cadre d'abord à ${Math.round(avant)} px : amené dans la fenêtre (canvas ${Math.round(vu.top)} à ${Math.round(vu.bottom)} pour ${vu.vh}), état ${etat}`);
      await ev(`window.scrollBy(0, 200)`);
      await pause(500);
      const hors = await ev(`(async () => { const el = document.querySelector("vorqalux-sender"); const n0 = el._shown;
        await new Promise(r => setTimeout(r, 500));
        return { state: el.state, msg: el.shadowRoot.querySelector(".status").textContent, montres: el._shown - n0 }; })()`);
      controle(hors.state === "suspended" && /off the screen/.test(hors.msg) && hors.montres === 0,
        `zone en partie hors de la fenêtre pendant l'émission : état ${hors.state}, « ${hors.msg} », ${hors.montres} état montré en 0,5 s`);
      // C4 : la page change l'attribut speed pendant la suspension : sans effet sur cette émission.
      const departsSuspendu = await ev(`window.__departs.length`);
      await ev(`(() => { const el = document.querySelector("vorqalux-sender"); el.setAttribute("speed", "fast");
        el.scrollIntoView({ block: "center" }); })()`);
      etat = "";
      for (let i = 0; i < 60 && etat !== "sending"; i += 1) { await pause(100); etat = await ev(`document.querySelector("vorqalux-sender").state`); }
      await attendreDeparts(departsSuspendu + 1); // la reprise : un départ de plus, au premier état affiché
      const rep = await ev(`window.__departs.map(d => ({ speed: d.speed, program: d.program, restart: d.restart }))`);
      controle(etat === "sending" && rep.length >= 2 && rep.every((d) => d.speed === "standard") && rep.at(-1).restart,
        `zone de nouveau entière : reprise (état ${etat}) ; attribut speed="fast" posé par la page pendant l'émission : vitesse gardée ${JSON.stringify(rep.map((d) => d.speed))}`);
      await s("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
      await s("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
      await pause(300);
      const fin = await ev(`(() => { const el = document.querySelector("vorqalux-sender");
        return { state: el.state, warn: !!el.shadowRoot.querySelector(".warn"), speed: el.speed }; })()`);
      controle(fin.state === "stopped" && fin.warn && fin.speed === "fast",
        `arrêt par Échap : état ${fin.state} ; ligne d'avertissement sur le panneau de reprise ${fin.warn} ; vitesse du prochain départ ${fin.speed}`);
    }
    const csp = await ev("window.__csp");
    controle(csp.length === 0, `${page} : violations de la politique de sécurité : ${csp.length ? csp.join(" | ") : "aucune"}`);
  }
  controle(requetes.includes(FICHIER_SRC) && introuvables.length === 0,
    `fichier de l'exemple servi depuis l'archive (${FICHIER_SRC}, ${tailleSrc} octets) ; réponses 404 : ${introuvables.length ? introuvables.join(", ") : "aucune"}`);
  controle(consoleMsgs.length === 0, `console : ${consoleMsgs.length ? consoleMsgs.join(" | ") : "aucune erreur ni exception"}`);
  console.log(`requêtes servies : ${JSON.stringify(requetes)} ; navigateur ${nav}`);
}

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
  // Témoin de l'avertissement, dès le chargement : dernier instant où sa ligne est vue à l'écran
  // (relevé toutes les 20 ms) et, pour chaque départ voulu par le visiteur (passage de « prêt »
  // ou « arrêté » à la mesure de la cadence), si elle l'était juste avant (moins de 250 ms).
  await s("Page.addScriptToEvaluateOnNewDocument", { source: `
    window.__avertVu = null; window.__departsAvert = [];
    setInterval(() => {
      const w = document.querySelector("vorqalux-sender")?.shadowRoot?.querySelector(".warn");
      if (w && w.getClientRects().length > 0 && w.textContent.trim()) window.__avertVu = performance.now();
    }, 20);
    document.addEventListener("vorqalux-state", (e) => {
      if (e.detail.state === "arming" && (e.detail.previous === "ready" || e.detail.previous === "stopped"))
        window.__departsAvert.push(window.__avertVu !== null && performance.now() - window.__avertVu < 250);
    }, true);` });
  // Onglet au premier plan : sans cela, un onglet sans tête peut rester « masqué » (aucune image
  // rendue, ni requestAnimationFrame ni ResizeObserver).
  await s("Page.bringToFront");
  if (exemples) {
    await controleExemples(s);
  } else {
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
        dpr: devicePixelRatio, title: sr.querySelector(".status")?.textContent,
        texte: sr.querySelector(".card").textContent,
        barBg: getComputedStyle(sr.querySelector(".bar")).backgroundColor,
        hostPos: getComputedStyle(el).position, adopted: sr.adoptedStyleSheets.length,
        buttons: [...sr.querySelectorAll("button")].filter(b => !b.hidden).map(b => b.textContent) };
    })()`);
    controle(r1.state === "idle" && r1.inWorker === true && r1.maxBytes === 33554432,
      `chargement : état ${r1.state}, moteur dans un Worker ${r1.inWorker}, taille maximale ${r1.maxBytes} octets, moteur prêt ${Math.round(r1.sinceNav)} ms après la navigation, langue ${r1.lang}, canvas ${r1.canvas.join("x")} (dpr ${r1.dpr}, boîtes ${r1.box.join(" ")}), boutons ${JSON.stringify(r1.buttons)}`);
    controle(r1.title === "VORQALUX" && /Choose or drop a file/.test(r1.texte) && !/experimental|confirm/i.test(r1.texte),
      `textes allégés : titre « ${r1.title} », accueil « ${r1.texte.slice(0, 80)} »`);
    controle(r1.barBg === "rgb(21, 23, 28)" && r1.hostPos === (pageSite ? "relative" : "fixed") && r1.adopted === 1,
      `style du composant appliqué sous la politique sans 'unsafe-inline' (feuille construite : ${r1.adopted}, fond de la barre ${r1.barBg}, attribut fill : position ${r1.hostPos})`);
    // Taille physique : celle que livre ResizeObserver (devicePixelContentBoxSize, entière), à moins
    // d'un pixel de la taille CSS fractionnaire × devicePixelRatio.
    controle(Math.abs(r1.canvas[0] - r1.rect[0] * r1.dpr) < 1 && Math.abs(r1.canvas[1] - r1.rect[1] * r1.dpr) < 1,
      `tampon du canvas à la taille physique : ${r1.canvas.join("x")} pour ${r1.rect.map((v) => v.toFixed(2)).join("x")} px CSS à dpr ${r1.dpr} (zone de trame ${r1.canvas[0] - 16}x${r1.canvas[1] - 16} ; barre de 32 px CSS au-dessus)`);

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
        startFs: sr.querySelector('[data-act="start-fs"]')?.textContent || null,
        texte: sr.querySelector(".card").textContent,
        panelHidden: sr.querySelector(".panel").hidden };
    })()`);
    controle(r2.ok && r2.state === "ready" && r2.d.size === 300000 && /^[0-9a-f]{64}$/.test(r2.d.sha256),
      `hors ligne après chargement : préparation de 300 000 octets en ${Math.round(r2.ms)} ms (${r2.d.chunks} chunks, manifeste ${String(r2.d.manifestId).slice(0, 16)}…), progression ${JSON.stringify(r2.prog)}, état ${r2.state}`);
    controle(requetes.length === avant, `aucune requête réseau pendant la préparation (${requetes.length - avant})`);
    controle(!!r2.warn && /flash/i.test(r2.warn) && r2.warn.length <= 200 && !!r2.start && !!r2.startFs && r2.panelHidden === false
      && !/experimental|confirm/i.test(r2.texte),
      `avertissement court (${r2.warn && r2.warn.length} caractères) dans le panneau des boutons « ${r2.start} » et « ${r2.startFs} » : « ${(r2.warn || "").slice(0, 70)}… » ; aucune mention technique`);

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
      window.__details = []; window.__plans = [];
      el.addEventListener("vorqalux-plan", (e) => window.__plans.push(e.detail));
      el.addEventListener("vorqalux-start", (e) => { window.__departs += 1; window.__details.push(e.detail); });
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

    // 7 bis. Vitesse : attribut `speed` (défaut de la page), choix du visiteur dans le panneau.
    const v7 = await ev(`(async () => {
      const el = document.querySelector("vorqalux-sender");
      const a = el.speed;
      el.setAttribute("speed", "fast");
      await new Promise(r => setTimeout(r, 300));
      const b = el.speed;
      const coche = el.shadowRoot.querySelector('input[name="vq-speed"]:checked')?.value;
      el.setAttribute("details", "");
      await new Promise(r => setTimeout(r, 300));
      const plan = el.shadowRoot.querySelector(".plan")?.textContent;
      el.removeAttribute("details");
      el.removeAttribute("speed");
      await new Promise(r => setTimeout(r, 300));
      return { a, b, coche, plan, c: el.speed, conseil: /full screen|plein écran/i.test(el.shadowRoot.querySelector(".card").textContent) };
    })()`);
    controle(v7.a === "standard" && v7.b === "fast" && v7.coche === "fast" && /c2:3x10,c2:0x6/.test(v7.plan || "") && v7.c === "standard" && v7.conseil,
      `vitesse : défaut ${v7.a} ; attribut speed="fast" : ${v7.b}, choix coché ${v7.coche}, trame prévue (attribut details) « ${(v7.plan || "").slice(0, 90)} » ; attribut retiré : ${v7.c} ; plein écran proposé ${v7.conseil}`);
    const plans = await ev(`({ plans: window.__plans.slice(-3), attr: document.querySelector("vorqalux-sender").getAttribute("data-reduced"),
      phrase: document.querySelector("vorqalux-sender").shadowRoot.querySelector(".plan")?.textContent })`);
    const dernier = plans.plans.at(-1);
    const phraseAttendue = dernier && dernier.reduced ? "Faster in full screen." : "";
    controle(!!dernier && dernier.ok && typeof dernier.reduced === "boolean" && dernier.moduleRequested === 20 && plans.attr === String(dernier.reduced)
      && plans.phrase === phraseAttendue,
      `plan publié pour la page hôte (vorqalux-plan) : réduit ${dernier && dernier.reduced}, module ${dernier && dernier.module} sur ${dernier && dernier.moduleRequested} demandé, programme ${dernier && dernier.program} ; data-reduced="${plans.attr}" ; phrase du panneau « ${plans.phrase} »`);
    // Page qui coche « Rapide » d'avance (speed="fast", comme les pages du site depuis le
    // 2026-12-20) : le visiteur repasse à « Standard » d'un clic approuvé, l'attribut toujours posé.
    await ev(`document.querySelector("vorqalux-sender").setAttribute("speed", "fast")`);
    await pause(300);
    await tap(await rect('fieldset.speed label:nth-of-type(1)'));
    await pause(300);
    const repli = await ev(`(() => {
      const el = document.querySelector("vorqalux-sender");
      return { v: el.speed, attr: el.getAttribute("speed"),
        coche: el.shadowRoot.querySelector('input[name="vq-speed"]:checked')?.value };
    })()`);
    controle(repli.v === "standard" && repli.attr === "fast" && repli.coche === "standard",
      `attribut speed="${repli.attr}" posé par la page, « Standard » choisi par un clic approuvé : vitesse ${repli.v}, choix coché ${repli.coche}`);
    await ev(`document.querySelector("vorqalux-sender").removeAttribute("speed")`);
    await pause(300);
    // Le visiteur choisit « Rapide » d'un clic approuvé.
    await tap(await rect('fieldset.speed label:nth-of-type(2)'));
    const choisi = await ev(`document.querySelector("vorqalux-sender").speed`);
    controle(choisi === "fast", `choix « Rapide » par un clic approuvé sur son libellé : ${choisi}`);
    await pause(300);

    // 8. Démarrage par un clic approuvé, puis double appui réflexe après l'arrêt (relecture B2).
    const avantEmission = requetes.length;
    let b = await rect('[data-act="start"]');
    controle(b && b.disabled === true, `bouton de démarrage inactif juste après l'avertissement (${b && b.disabled})`);
    const avertAvant = await ev(`!!document.querySelector("vorqalux-sender").shadowRoot.querySelector(".warn")`);
    controle(avertAvant, `premier départ : l'avertissement est à l'écran dans le même panneau que le bouton`);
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
    const d8 = await ev(`window.__details[0] || null`);
    controle(!!d8 && d8.speed === "fast" && d8.program === "c2:3x10,c2:0x6",
      `démarrage à la vitesse choisie : ${d8 && d8.speed}, programme ${d8 && d8.program}, trame ${d8 && d8.frameWidth}x${d8 && d8.frameHeight}, M ${d8 && d8.module}`);
    controle(!vu.echec && e8 === "sending" && vu.departs === 1 && vu.gris && vu.niveaux > 2 && vu.marge
      && vu.trame[0] === vu.zone[0] && vu.trame[1] === vu.zone[1],
      `émission sans tête (aucune fenêtre affichée) : état ${e8}, vorqalux-start ${vu.departs} fois, trame ${vu.trame.join("x")} en niveaux de gris (${vu.niveaux} niveaux relevés), marge noire, cadence mesurée ${vu.hz && vu.hz.toFixed(1)} Hz`);
    // Plein écran pendant l'émission, puis retour dans la page, par le bouton de la barre : le
    // transfert continue (même manifeste, compteur continué), aucun arrêt.
    await tap(await rect("button.fs"));
    let fs1 = false;
    for (let i = 0; i < 50 && !fs1; i += 1) { await pause(100); fs1 = await ev(`document.fullscreenElement === document.querySelector("vorqalux-sender") && document.querySelector("vorqalux-sender").state === "sending" && window.__departs >= 2`); }
    await tap(await rect("button.fs"));
    let fs2 = false;
    for (let i = 0; i < 50 && !fs2; i += 1) { await pause(100); fs2 = await ev(`!document.fullscreenElement && document.querySelector("vorqalux-sender").state === "sending" && window.__departs >= 3`); }
    const rfs = await ev(`({ d: window.__details.map(x => ({ c: x.initialCounter, r: x.restart, fs: x.fullscreen, w: x.frameWidth, h: x.frameHeight })), arrets: window.__arrets.length, etats: window.__etats.slice() })`);
    controle(fs1 && fs2 && rfs.arrets === 0 && rfs.d.length >= 3 && rfs.d[1].fs === true && rfs.d[2].fs === false && rfs.d[1].r && rfs.d[2].r
      && rfs.d[1].c !== rfs.d[0].c && rfs.d[2].c !== rfs.d[1].c,
      `plein écran puis retour pendant l'émission (bouton de la barre) : aucun arrêt, trames ${rfs.d.map(x => x.w + "x" + x.h + (x.fs ? " (plein écran)" : "")).join(" puis ")}, compteur continué (${rfs.d.map(x => x.c).join(", ")}) ; l'écran sans tête mesure 800 × 600, d'où une trame plein écran plus petite ici`);
    const centre = await rect("canvas");
    await tap(centre); // arrêt par un appui sur la zone
    const apresArret = await etat();
    for (const d of [120, 250, 400]) {
      await pause(d);
      await tap(centre); // appuis réflexes au même endroit
      const a = await rect('[data-act="resume"]');
      if (a) await tap(a); // et sur le bouton de reprise, encore inactif
    }
    const r8 = await ev(`({ state: document.querySelector("vorqalux-sender").state, departs: window.__departs, arrets: window.__arrets.slice(), warn: !!document.querySelector("vorqalux-sender").shadowRoot.querySelector(".warn") })`);
    const departsArret = r8.departs;
    controle(apresArret === "stopped" && r8.state === "stopped" && !!r8.warn,
      `double appui après l'arrêt : état ${r8.state}, aucun redémarrage, arrêts ${JSON.stringify(r8.arrets)} ; ligne d'avertissement avec le bouton de reprise`);
    await pause(1700);
    await tap(await rect('[data-act="resume"]'));
    e8 = "";
    for (let i = 0; i < 60 && e8 !== "sending"; i += 1) { await pause(100); e8 = await etat(); }
    await s("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await s("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await pause(100);
    const r8c = await ev(`({ state: document.querySelector("vorqalux-sender").state, arrets: window.__arrets.slice(), etats: window.__etats.slice() })`);
    controle(e8 === "sending" && r8c.state === "stopped" && r8c.arrets.at(-1) === "escape",
      `reprise par « ${await ev(`document.querySelector("vorqalux-sender")._t.resume`)} » (actif après 1,5 s, sans nouvel avertissement), puis arrêt par Échap : ${r8c.state} ; suite des états ${r8c.etats.join(" > ")}`);
    // Pixels inexacts (relecture C7) : élément mis à l'échelle par une transformation CSS de la
    // page : envoi suspendu avec un message ; transformation retirée : reprise ; arrêt par le bouton.
    await pause(1700);
    const departsAvant = await ev(`window.__departs`);
    await ev(`document.querySelector("vorqalux-sender").style.transform = "scale(0.9)"`);
    await tap(await rect('[data-act="resume"]'));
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
    // Second fichier dans la même page : la ligne d'avertissement est de nouveau là (à chaque départ).
    const r8f = await ev(`(async () => {
      const el = document.querySelector("vorqalux-sender");
      const fin = new Promise(res => el.addEventListener("vorqalux-ready", () => res(true), { once: true }));
      el.prepare(new Blob([new Uint8Array(1000).fill(7)]), "second.bin");
      await fin;
      const sr = el.shadowRoot;
      return { warn: !!sr.querySelector(".warn"), start: !!sr.querySelector('[data-act="start"]') };
    })()`);
    controle(r8f.warn && r8f.start, `second fichier dans la même page : ligne d'avertissement et bouton de départ présents`);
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
      return { title: sr.querySelector(".card").textContent, buttons: [...sr.querySelectorAll("button")].filter(b => !b.hidden).map(b => b.textContent) };
    })()`);
    controle(/Choisissez ou déposez un fichier/.test(r5.title) && r5.buttons.includes("Choisir un fichier"), `textes français par lang="fr" : « ${r5.title.slice(0, 80)} », boutons ${JSON.stringify(r5.buttons)}`);

    // Aucun départ sans la ligne d'avertissement à l'écran juste avant, à chaque départ.
    const da = await ev("window.__departsAvert");
    controle(da.length >= 3 && da.every(Boolean),
      `chaque départ précédé de la ligne d'avertissement à l'écran (moins de 250 ms avant) : ${da.filter(Boolean).length} départs sur ${da.length}`);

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
  }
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
