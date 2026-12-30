// Contrôle du récepteur Web dans un navigateur SANS TÊTE (Chrome ou Edge) avec une FAUSSE caméra :
// de l'ouverture de la caméra jusqu'au fichier reconstruit, sans aucune image affichée à l'écran
// du poste.
//
//   node tools/web_rx_page.mjs DOSSIER_DIST VIDEO.y4m INFO.json [NAVIGATEUR] [--seul-enregistrement]
//
// Si INFO.json vient de `y4m --contenu petit|texte|lien`, seuls passent le chargement et les contrôles de ce
// petit contenu (ADR 0022, ADR 0019) : reçu alors que la vidéo en boucle ne porte pas un chunk
// entier de symboles, SHA-256 égal ; texte ou lien montré en `textContent`, rien d'ouvert ni de copié
// sans un vrai clic ; lien ouvert dans un nouvel onglet, sans `opener` ni référent, à l'adresse
// affichée ; fichier toujours enregistrable. Aucune requête ne sort du poste : tous les noms d'hôte
// mènent aux serveurs de ce contrôle (`--host-resolver-rules`) ; presse-papiers SIMULÉ (celui du poste
// n'est jamais touché). L'hôte du lien a son propre serveur, qui compte les CONNEXIONS, même sans requête
// (Chrome se connecte d'avance à un lien dès l'appui) : aucune à l'affichage, au survol, pendant le délai, à
// l'appui relâché ailleurs ; un témoin (vrai lien, appuyé puis relâché ailleurs) montre que la mesure en
// voit une. Prouvé pour ce Chrome sans tête et la souris seulement ; une résolution de nom sans
// connexion ne serait pas vue. Réponses falsifiées du cœur : rien d'ouvert ; liens des vecteurs du cœur comptés
// dans le navigateur. Avec `petit` : module d'une autre version, « Recharger la page », aussi quand
// l'hôte laisse le script en cache.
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
// pourcentage jamais en recul pour un même fichier (états du Worker remis au composant réel) ;
// clic programmé refusé ; réception complète (question avec le nom
// ASSAINI d'un fichier au nom hostile, boutons armés après un délai et liés au numéro de la
// question, panneau non reconstruit et focus gardé, clic tenu pris, rien d'écrit avant
// « Recevoir », c2, c4 et c6 décodés, SHA-256 égal, caméra libérée, diagnostic sans identifiant
// ni donnée du fichier, téléchargement sous le nom assaini) ; deux sessions de suite ;
// confirmation avant de perdre un fichier non enregistré ; arrêt puis « Reprendre » ;
// enregistrement par un sélecteur SIMULÉ (état « en cours » puis réussite relue, double clic
// pendant le sélecteur, close() qui lève, copie relue différente, fichier vide retiré après une
// page masquée et gelée, close() qui n'aboutit jamais puis page masquée et revenue : échec après
// 10 s et nouvelle tentative, aboutissement tardif relu, blocage page visible), double clic en
// téléchargement, voie téléchargement sur un appareil mobile et sur un écran tactile seul
// simulés ; « Arrêter »
// tenu 100 ms, 20 fois ; arrêt et onglet masqué pendant l'ouverture de la caméra ; onglet
// masqué ; élément retiré puis réinséré ; fichier trop gros ; trois chemins de repli forcés ; réglages
// d'une webcam simulée (pose, gain, refus, abandon, rétablissement avant extinction ; le reste dans tools/web_rx_webcam.mjs) ;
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

const args = process.argv.slice(2);
// --seul-enregistrement : chargement, réception, enregistrement (§ 6 bis) et contrôles de la
// politique, de la console et du réseau (§ 15) seulement ; pour les essais du code cassé exprès.
const seul = args.includes("--seul-enregistrement");
const [dist, video, cheminInfo, navArg] = args.filter((a) => !a.startsWith("--"));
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
// Serveur de l'hôte du lien d'essai (petits contenus seulement) : connexions, puis requêtes.
const visites = [];
let connexions = 0;
const cible = createServer((req, res) => {
  visites.push({ host: req.headers.host, url: req.url, referer: req.headers.referer ?? null });
  res.writeHead(200, { "content-type": "text/html; charset=utf-8", connection: "close" });
  res.end('<!doctype html><meta charset="utf-8"><link rel="icon" href="data:,"><title>site ouvert</title>');
});
cible.on("connection", () => { connexions += 1; });
await new Promise((r) => cible.listen(0, "127.0.0.1", r));
// Module factice d'une autre version, servi sous /vieux/ : `vq_rx_abi` rend 1, rien d'autre.
const MODULE_VIEUX = Buffer.from([0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 127, 3, 2, 1, 0, 7, 13, 1, 9,
  118, 113, 95, 114, 120, 95, 97, 98, 105, 0, 0, 10, 6, 1, 4, 0, 65, 1, 11]);
const vieux = [];
// Site servi sous /cache/, script gardé en cache une heure : d'abord une version d'interface 1, puis (`neuf`)
// la version actuelle. Rend compte des scripts et modules demandés.
const cache = { neuf: false, demandes: [] };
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
  // Requêtes que Chrome fait de lui-même (mises à jour, wpad), menées ici par la règle des noms d'hôte.
  if (info.contenu && !String(req.headers.host).startsWith("127.0.0.1")) { res.writeHead(404); res.end(); return; }
  if (/^\/cache\/vorqalux-receiver\.(js|wasm)$/.test(req.url)) {
    const js = req.url.endsWith(".js");
    cache.demandes.push(`${js ? "js" : "wasm"} ${cache.neuf ? "neuf" : "ancien"}`);
    const corps = readFileSync(join(dist, js ? "vorqalux-receiver.js" : "vorqalux-receiver.wasm"));
    res.writeHead(200, { "content-type": TYPES[js ? ".js" : ".wasm"], "cache-control": "max-age=3600", "content-security-policy": CSP });
    res.end(cache.neuf ? corps : js ? corps.toString("utf8").replace(/^const ABI = \d+;$/m, "const ABI = 1;") : MODULE_VIEUX);
    return;
  }
  if (req.url === "/vieux/vorqalux-receiver.wasm") {
    vieux.push(req.headers["cache-control"] ?? null);
    res.writeHead(200, { "content-type": TYPES[".wasm"], "cache-control": "max-age=3600" });
    res.end(MODULE_VIEUX);
    return;
  }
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
  chemin = chemin.replace(/^(bloque|longue|vieux|cache)[\\/]?/, "");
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
// Téléchargements que la page n'a pas demandés (le composant ne télécharge que des adresses « blob: ») :
// Chrome en lance parfois un de lui-même (vu : « downloads.htm »). Identifiant vers nom et adresse ; ils ne
// comptent ni dans les débuts, ni dans les fins attendues, ni dans les fichiers, et le bilan les cite.
const telechargementsEtrangers = new Map();
// Fichiers finis du dossier de téléchargement. Chrome y laisse parfois un fichier « .crdownload »
// (téléchargement en cours) : ce n'est jamais un fichier fini, il est écarté, comme les fichiers des
// téléchargements étrangers à la page.
const fichiersTelecharges = () => {
  const etrangers = new Set([...telechargementsEtrangers.values()].map((t) => t.nom));
  return readdirSync(telechargements).filter((f) => !f.endsWith(".crdownload") && !etrangers.has(f)).sort();
};
const proc = spawn(nav, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profil}`,
  "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync",
  // Petits contenus : réseau d'arrière-plan laissé actif, pour ne pas brider les connexions d'avance.
  ...(info.contenu ? [] : ["--disable-background-networking"]), "--lang=fr-FR", "--use-fake-device-for-media-stream",
  `--use-file-for-fake-video-capture=${resolve(video)}`,
  ...(info.contenu ? [`--host-resolver-rules=MAP *.exampie.test 127.0.0.1:${cible.address().port}, MAP * 127.0.0.1:${serveur.address().port}`] : []),
  // Sans "--disable-gpu", le service de capture de Chrome plante parfois sur ce poste (voir web_rx_webcam.mjs).
  "--disable-gpu", "--autoplay-policy=no-user-gesture-required", "--window-size=1000,900", "about:blank"],
{ stdio: ["ignore", "ignore", "pipe"] });
// Services de Chrome plantés (capture vidéo, réseau) : vus sur un poste à court de mémoire, cités au bilan. Un
// contrôle qui échoue alors est à rejouer, il ne dit rien du composant.
const plantages = [];
proc.stderr.on("data", (d) => { for (const l of String(d).split("\n")) if (/service.*crash|crash.*service/i.test(l)) plantages.push(l.trim().slice(0, 160)); });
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
      if (window.__gumDelay) await new Promise(r => setTimeout(r, window.__gumDelay)); if (window.__webcam) window.__webcam.poser(st.getVideoTracks()[0]); window.__streams.push(st); return st; };
    window.__events = [];
    for (const t of ['vorqalux-state','vorqalux-camera','vorqalux-question','vorqalux-progress','vorqalux-file','vorqalux-error'])
      document.addEventListener(t, e => window.__events.push([t, e.type === 'vorqalux-file' ? { ...e.detail, blob: e.detail.blob && e.detail.blob.size } : e.detail]));
  ` });
  if (info.contenu) await s("Page.addScriptToEvaluateOnNewDocument", { source: `
    window.__copies = []; window.__copieRefusee = false; window.__alertes = 0;
    window.alert = () => { window.__alertes += 1; };
    Object.defineProperty(navigator, "clipboard", { value: { writeText: async (t) => {
      if (window.__copieRefusee) throw new DOMException("refus simulé", "NotAllowedError");
      window.__copies.push(t); } } });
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
  /** Téléchargements : débuts comptés ; `attendre` rend l'état du prochain téléchargement fini. */
  const telecharges = { debuts: 0, attentes: [],
    attendre(ms) { return new Promise((res) => { this.attentes.push(res); setTimeout(() => res("délai"), ms); }); } };
  ecouteurs.push((m) => {
    if (m.method === "Browser.downloadWillBegin") {
      if (String(m.params.url).startsWith("blob:")) telecharges.debuts += 1;
      else telechargementsEtrangers.set(m.params.guid, { nom: m.params.suggestedFilename, url: String(m.params.url).slice(0, 120) });
    }
    if (m.method === "Browser.downloadProgress" && m.params.state !== "inProgress" && !telechargementsEtrangers.has(m.params.guid)) for (const f of telecharges.attentes.splice(0)) f(m.params.state);
  });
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
      panelBg: getComputedStyle(el).backgroundColor,
      ecran: document.title + " " + sr.querySelector(".root").textContent };
  })()`);
  controle(r1.state === "idle" && r1.inWorker && r1.maxBytes === 33554432 && r1.gum === 0 && r1.secure,
    `chargement : état ${r1.state}, moteur dans un Worker ${r1.inWorker}, taille maximale ${r1.maxBytes} octets, caméra demandée ${r1.gum} fois, contexte sûr ${r1.secure}, bouton « ${r1.button} »`);
  controle(r1.adopted === 1 && r1.panelBg === "rgb(7, 24, 39)", `style appliqué sous la politique sans 'unsafe-inline' (feuille construite ${r1.adopted}, fond ${r1.panelBg})`);
  controle(r1.title === "Recevoir un fichier" && r1.rootLang === "fr" && r1.htmlLang === null,
    `langue : page sans attribut lang, navigateur fr-FR : « ${r1.title} », lang="${r1.rootLang}" posé dans le composant`);
  const avis = readFileSync(join(dist, "vorqalux-receiver-notice.txt"), "utf8").split(/\r?\n/);
  controle(!/exp[ée]riment/i.test(r1.ecran) && avis[1] === "Copyright 2026 APROGSYS" && !/freekc/i.test(avis.join("\n")),
    `accueil sans mention inutile (aucun « expérimental » dans le titre ni à l'écran) ; avis : « ${avis[1]} »`);
  controle(r1.prive.length === 0, `gestes du visiteur en méthodes privées : aucune de _openCamera, _answer, _save, _another accessible (${JSON.stringify(r1.prive)})`);
  await ev(`${EL}.setAttribute("save", "download")`);

  // 1 bis. Plancher du pourcentage, par le composant réel (élément neuf hors de la page, états du
  // Worker remis à son écouteur) : le compte baisse après une purge, le pourcentage montré et annoncé
  // non ; un autre fichier repart de son propre compte.
  const pl = await ev(`(async () => {
    const el = document.createElement("vorqalux-receiver");
    const annonces = [];
    el.addEventListener("vorqalux-progress", (e) => annonces.push(e.detail.percent));
    await el._ensureEngine();
    el._running = true;
    const montres = [["a", 60], ["a", 10], ["a", 70], ["a", 0], ["a", 100], ["a", 0], ["b", 5]].map(([id, n]) => {
      el._worker.onmessage({ data: { t: "status", status: { phase: "receiving", locked_recently: false,
        file: { manifest_id: id, name: "f.bin", size: 25600, verified_bytes: 0, symbols_useful: n, symbols_needed: 100 } } } });
      return Number(el.shadowRoot.querySelector("progress").value);
    });
    el._running = false;
    el._dropEngine();
    return { montres, annonces };
  })()`);
  controle(JSON.stringify(pl.montres) === "[60,60,70,70,99,99,5]" && JSON.stringify(pl.annonces) === "[60,70,99,5]",
    `pourcentage jamais en recul après une purge, repris à son compte pour un autre fichier : montré ${JSON.stringify(pl.montres)}, annoncé ${JSON.stringify(pl.annonces)}`);

  // Réseau coupé à partir d'ici ; toute requête est comptée.
  await s("Network.emulateNetworkConditions", { offline: true, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  const servisAvant = requetes.length;
  reseauActif = true;

  // 2. Clic programmé refusé.
  const r2 = await ev(`(async () => { const el = ${EL}; el.shadowRoot.querySelector('[data-act="open"]').click();
    await new Promise(r => setTimeout(r, 800)); return { state: el.state, gum: window.__gum }; })()`);
  controle(r2.state === "idle" && r2.gum === 0, `clic programmé sur « Ouvrir la caméra » refusé : état ${r2.state}, caméra demandée ${r2.gum} fois`);

  // 2 bis. Petit contenu, texte ou lien (`y4m --contenu`) : ces contrôles seulement.
  suite: {
  if (info.contenu) {
    await cdp("Target.setDiscoverTargets", { discover: true });
    const onglets = async () => (await cdp("Target.getTargets")).targetInfos.filter((t) => t.type === "page" && t.targetId !== targetId);
    const avantOnglets = (await onglets()).length;
    const ouverts = async (ms = 700) => { await new Promise((r) => setTimeout(r, ms)); return (await onglets()).length - avantOnglets; };
    const tP = Date.now();
    await cliquer("open");
    const eP = await attendreEtat(["question", "error", "denied"], 60000);
    const qP = await ev(`${EL}._status && ${EL}._status.question`);
    if (eP === "question" && info.contenu === "petit") {
      // Appui commencé pendant le délai de la question, tenu, relâché sur le bouton devenu actif : ne compte pas.
      const tenusQ = {};
      for (const act of ["accept", "refuse"]) {
        const p = await ev(`(() => { const el = ${EL}; el._renderKey = null; el._render(); const b = el.shadowRoot.querySelector('[data-act="${act}"]');
          if (!b) return null; const q = b.getBoundingClientRect(); return [q.left + q.width / 2, q.top + q.height / 2]; })()`);
        if (!p) { tenusQ[act] = ["bouton absent"]; continue; }
        const inactif = () => ev(`${EL}.shadowRoot.querySelector('[data-act="${act}"]')?.disabled ?? null`);
        await s("Input.dispatchMouseEvent", { type: "mousePressed", x: p[0], y: p[1], button: "left", clickCount: 1 });
        const appui = await inactif();
        await new Promise((r) => setTimeout(r, 1100));
        const relache = await inactif();
        await s("Input.dispatchMouseEvent", { type: "mouseReleased", x: p[0], y: p[1], button: "left", clickCount: 1 });
        await new Promise((r) => setTimeout(r, 400));
        tenusQ[act] = [appui, relache, ...await ev(`[${EL}.state, ${EL}._status.storage_bytes]`)];
      }
      controle(Object.values(tenusQ).every((v) => v.join() === "true,false,question,0"),
        `question : appui commencé pendant le délai et relâché après, sur le bouton devenu actif : ni accord, ni refus, rien d'écrit (inactif à l'appui, inactif au relâchement, état, stockage : ${JSON.stringify(tenusQ)})`);
    }
    if (eP === "question" && await ev(`${EL}.state`) === "question") await cliquer("accept", 0, 900);
    const eP2 = await attendreEtat(["received", "error"], 30000);
    /** Écran de fin tel que le visiteur le voit. */
    const ecran = () => ev(`(async () => { const el = ${EL}; const sr = el.shadowRoot; const p = sr.querySelector(".panel"); const f = el.file;
      const t = (c) => { const n = p.querySelector(c); return n && !n.hidden ? n.textContent : null; };
      const a = p.querySelector('[data-act="open-link"]');
      // Tout élément de la page ou du composant qui porte l'adresse dans un attribut, ou qui charge ou relie.
      const porteurs = [...document.querySelectorAll("*"), ...sr.querySelectorAll("*")].filter((e) =>
        [...e.attributes].some((x) => /exampie/i.test(x.value)) || /^(A|AREA|IMG|IFRAME|OBJECT|EMBED|FORM|BASE)$/i.test(e.tagName)
        || (e.tagName === "LINK" && e.getAttribute("href") !== "data:,") || (e.tagName === "SCRIPT" && e.type !== "module")).map((e) => e.outerHTML.slice(0, 120)); const c = p.querySelector('[data-act="copy-received"]');
      return { state: el.state, titre: t("h2"), boite: !!p.querySelector(".delivered"), texte: t(".text"), hote: t(".host"), url: t(".url"), probleme: t(".problem"),
        enfants: [...p.querySelectorAll(".text, .host, .url")].reduce((n, e) => n + e.childElementCount, 0), images: p.querySelectorAll("img, script").length,
        porteurs, lien: a && { balise: a.tagName, type: a.type, inactif: a.disabled, attributs: a.getAttributeNames(), libelle: a.textContent },
        copie: c && { libelle: c.textContent, inactif: c.disabled }, panneau: p.textContent, annonce: sr.querySelector(".sr").textContent,
        enregistrer: p.querySelector('[data-act="save"]')?.textContent, large: p.scrollWidth <= p.clientWidth,
        copies: window.__copies, alertes: window.__alertes, dtext: JSON.stringify(el.diagnostics),
        pcts: window.__events.filter(e => e[0] === "vorqalux-progress").map(e => e[1].percent),
        sha: f ? [...new Uint8Array(await crypto.subtle.digest("SHA-256", await f.arrayBuffer()))].map(b => b.toString(16).padStart(2, "0")).join("") : null,
        transport: el._status.transport, needed: el._status.file && el._status.file.symbols_needed }; })()`);
    const p1 = await ecran();
    controle(eP === "question" && qP.name === info.name && qP.size === info.size && eP2 === "received" && p1.sha === info.sha256
      && p1.needed === Math.ceil(info.size / 256),
      `petit contenu « ${info.contenu} » : ${info.size} octets reçus, SHA-256 calculé dans la page égal, ${p1.needed} symbole(s) à réunir ; la vidéo en boucle ne porte que ${info.states} états (un chunk plein en demande 43 sans perte) ; ${((Date.now() - tP) / 1000).toFixed(1)} s depuis « Ouvrir la caméra », ${p1.pcts.length} pourcentage(s) annoncé(s) ${JSON.stringify(p1.pcts)}`);
    controle(p1.copies.length === 0 && p1.alertes === 0 && (await ouverts()) === 0 && visites.length === 0 && connexions === 0 && p1.porteurs.length === 0,
      `rien d'ouvert ni de copié avant un geste ; aucun élément ne porte l'adresse ni ne relie ailleurs (${JSON.stringify(p1.porteurs)})`);
    controle(p1.enregistrer === "Enregistrer" && p1.panneau.includes(info.name) && p1.large, `fichier « ${info.name} » toujours offert par « ${p1.enregistrer} »`);
    if (info.contenu === "petit") {
      controle(p1.titre === "Fichier reçu" && !p1.boite && /Le fichier est complet et vérifié/.test(p1.panneau) && p1.annonce === "Fichier reçu",
        `fichier ordinaire : écran de fin d'avant (« ${p1.titre} »), sans cadre de texte ni de lien`);
    } else {
      const lien = info.contenu === "lien";
      const adresse = info.text.trim();
      const copiable = lien ? adresse : info.text;
      controle(p1.enfants === 0 && p1.images === 0 && p1.annonce === p1.titre && /Pour garder aussi le fichier/.test(p1.panneau)
        && (lien ? p1.titre === "Lien reçu" && p1.hote === "www.exampie.test" && p1.url === adresse && p1.lien.balise === "BUTTON"
          && p1.lien.type === "button" && p1.lien.libelle === "Ouvrir le lien"
          : p1.titre === "Texte reçu" && p1.texte === info.text.replace("\u202E", "\uFFFD") && p1.lien === null),
        lien ? `« ${p1.titre} » : site « ${p1.hote} » (minuscules), adresse entière « ${p1.url} », « ${p1.lien?.libelle} » est un bouton sans adresse (${p1.lien?.attributs})`
          : `« ${p1.titre} » : ${JSON.stringify(p1.texte)} posé comme texte (aucun élément créé, aucune alerte), U+202E rendu visible`);
      const fuitesP = [info.name, info.sha256, "ExampIe", "exampie", "onerror"].filter((m) => p1.dtext.includes(m));
      controle(fuitesP.length === 0, `diagnostic sans nom, empreinte ni contenu reçu (${fuitesP.join(", ") || "aucune fuite"})`);

      // Réseau rétabli : la coupure simulée cacherait une connexion, et vaut aussi pour l'onglet ouvert.
      await s("Network.emulateNetworkConditions", { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      // Boutons inactifs à l'apparition (délai rejoué : le premier est passé).
      await ev(`(() => { const el = ${EL}; el.setAttribute("lang", "en"); el._panel.replaceChildren(); el.setAttribute("lang", "fr"); })()`);
      const inactif = await ecran();
      if (lien) await cliquer("open-link");
      await cliquer("copy-received");
      const tot = { copies: await ev("window.__copies.length"), onglets: await ouverts(900) };
      const arme = await ecran();
      controle(inactif.copie.inactif && (!lien || inactif.lien.inactif) && tot.copies === 0 && tot.onglets === 0 && !arme.copie.inactif && (!lien || !arme.lien.inactif) && connexions === 0,
        `boutons inactifs à leur apparition (clic aussitôt sans effet : ${tot.copies} copie, ${tot.onglets} onglet, ${connexions} connexion à l'hôte du lien), puis armés`);
      // Appui commencé pendant le délai, tenu, relâché sur le bouton devenu actif : ne compte pas.
      const tenus = {};
      for (const act of lien ? ["open-link", "copy-received"] : ["copy-received"]) {
        const [x, y] = await ev(`(() => { const el = ${EL}; el._renderKey = null; el._panel.replaceChildren(); el._render();
          const q = el.shadowRoot.querySelector('[data-act="${act}"]').getBoundingClientRect(); return [q.left + q.width / 2, q.top + q.height / 2]; })()`);
        await s("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1 });
        const inactifA = await ev(`${EL}.shadowRoot.querySelector('[data-act="${act}"]').disabled`);
        await new Promise((r) => setTimeout(r, 1100));
        const inactifR = await ev(`${EL}.shadowRoot.querySelector('[data-act="${act}"]').disabled`);
        await s("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1 });
        tenus[act] = [inactifA, inactifR, await ouverts(), await ev("window.__copies.length")];
      }
      controle(Object.values(tenus).every((v) => v.join() === "true,false,0,0") && connexions === 0,
        `appui commencé pendant le délai et relâché après, sur le bouton devenu actif : ni onglet, ni copie, ni connexion (inactif à l'appui, inactif au relâchement, onglets, copies : ${JSON.stringify(tenus)})`);
      // Clic programmé : sans effet.
      await ev(`${EL}.shadowRoot.querySelectorAll('[data-act="open-link"], [data-act="copy-received"]').forEach(b => b.click())`);
      controle((await ouverts()) === 0 && (await ev("window.__copies.length")) === 0 && connexions === 0, "clic programmé par un script : rien d'ouvert ni de copié");

      if (lien) {
        const souris = (type, x, y, plus = {}) => s("Input.dispatchMouseEvent", { type, x, y, ...plus });
        /** Survol (1,5 s), appui (0,5 s), relâchement ailleurs, sur l'élément rendu par `expr` ; rend les connexions vues. */
        const survolPuisAbandon = async (expr) => {
          const avant = connexions;
          const [x, y] = await ev(`(() => { const q = (${expr}).getBoundingClientRect(); return [q.left + q.width / 2, q.top + q.height / 2]; })()`);
          await souris("mouseMoved", x, y);
          await new Promise((r) => setTimeout(r, 1500));
          const survol = connexions - avant;
          await souris("mousePressed", x, y, { button: "left", clickCount: 1 });
          await new Promise((r) => setTimeout(r, 500));
          await souris("mouseMoved", 5, 5, { button: "left", buttons: 1 });
          await souris("mouseReleased", 5, 5, { button: "left", clickCount: 1 });
          return { survol, appui: (await ouverts()) === 0 ? connexions - avant - survol : "onglet ouvert" };
        };
        const abandon = await survolPuisAbandon(`${EL}.shadowRoot.querySelector('[data-act="open-link"]')`);
        await ev(`(() => { const a = document.createElement("a"); a.id = "temoin-lien"; a.href = "http://temoin.exampie.test/"; a.textContent = "témoin";
          document.body.append(a); a.style.cssText = "position:fixed;left:300px;top:300px;z-index:9;padding:20px"; })()`);
        const temoinLien = await survolPuisAbandon(`document.querySelector("#temoin-lien")`);
        await ev(`document.querySelector("#temoin-lien").remove()`);
        controle(abandon.survol === 0 && abandon.appui === 0 && temoinLien.appui >= 1 && visites.length === 0,
          `survol, puis appui relâché ailleurs : connexions à l'hôte du lien ${JSON.stringify(abandon)} ; témoin, un vrai lien au même geste : ${JSON.stringify(temoinLien)}`);
        const connexionsAvant = connexions;

        // Site ou adresse affichés changés par un script, puis réponses falsifiées du cœur : rien d'ouvert, et c'est dit.
        const refus = {};
        const refuser = async (cle, preparer) => {
          await ev(`(() => { const el = ${EL}; const sr = el.shadowRoot; el._renderKey = null; el._panel.replaceChildren(); el._render(); ${preparer} })()`);
          await cliquer("open-link", 0, 900);
          refus[cle] = [await ouverts(500), (await ecran()).probleme];
        };
        await refuser("adresse affichée changée", `sr.querySelector(".url").textContent = "http://autre.example/";`);
        await refuser("site affiché changé", `sr.querySelector(".host").textContent = "autre.example";`);
        const vraie = await ev(`${EL}._file.delivered`);
        for (const [url, host] of [["javascript:alert(1)", "x"], ["data:text/html,<title>x</title>", "x"], ["file:///C:/x", ""],
          ["http://mauvais.exampie.test/", "banque.example"], ["http://banque.example@mauvais.exampie.test/", "banque.example"], ["//mauvais.exampie.test/", "mauvais.exampie.test"], ["page.html", "x"]]) {
          const base = await ev(`(() => { const el = ${EL}; const b = el._file; const d = { schema: "vorqalux-delivered-1", kind: "link", url: ${JSON.stringify(url)}, host: ${JSON.stringify(host)} };
            el._worker.onmessage({ data: { t: "file", sid: el._sid, info: b.info, check: b.check, blob: b.blob, delivered: d } }); return el._file.delivered.url; })()`);
          await refuser(`${url} (${host})`, "");
          if (base !== url) refus[url] = "réponse non prise";
        }
        await ev(`(() => { const el = ${EL}; const b = el._file; el._worker.onmessage({ data: { t: "file", sid: el._sid, info: b.info, check: b.check, blob: b.blob,
          delivered: { schema: "vorqalux-delivered-1", ...${JSON.stringify(vraie)} } } }); el._renderKey = null; el._panel.replaceChildren(); el._render(); })()`);
        controle(Object.keys(refus).length === 9 && Object.values(refus).every((v) => v[0] === 0 && v[1] === "Le lien n'a pas pu être ouvert.") && connexions === connexionsAvant && (await ev("window.__alertes")) === 0,
          `affichage changé et réponses falsifiées du cœur : rien d'ouvert, aucune connexion, « Le lien n'a pas pu être ouvert. » : ${JSON.stringify(Object.keys(refus))}${Object.values(refus).some((v) => v[0] !== 0 || !v[1]) ? ` ; ${JSON.stringify(refus)}` : ""}`);

        // Liens attendus des vecteurs du cœur, lus par CE navigateur : aucun refusé s'il sait le lire.
        const segments = (v) => (typeof v === "string" ? v : v.map((p) => p.utf8.repeat(p.repeat ?? 1)).join(""));
        const attendus = ["vecteurs", "corpus"].flatMap((f) => JSON.parse(readFileSync(new URL(`../crates/rx/tests/contenu_livre/${f}.json`, import.meta.url), "utf8")).classification)
          .filter((c) => c.expected.kind === "link").map((c) => ({ url: segments(c.expected.url), host: segments(c.expected.host) }));
        const lus = await ev(`(async () => { const { openable } = await import(document.querySelector('script[type="module"]').src);
          const l = ${JSON.stringify(attendus)}; return { admis: l.filter(openable).length, illisibles: l.filter((d) => !URL.canParse(d.url)).length, xn: URL.canParse("http://xn--a/") }; })()`);
        controle(attendus.length > 50 && lus.admis + lus.illisibles === attendus.length,
          `liens reconnus par le cœur dans ses vecteurs, dans ce navigateur : ${lus.admis} admis sur ${attendus.length}, ${lus.illisibles} illisible(s) ; « http://xn--a/ » lisible : ${lus.xn}`);

        // Clavier : bouton atteint par Tab, nommé ; Entrée maintenue 2,5 s puis Espace, un onglet chacun.
        await new Promise((r) => setTimeout(r, 900));
        const touche = (type, key, code, plus = {}) => s("Input.dispatchKeyEvent", { type, key, code: key === " " ? "Space" : key, windowsVirtualKeyCode: code, ...plus });
        const atteint = await (async () => {
          for (let i = 0; i < 25; i += 1) {
            await touche("keyDown", "Tab", 9);
            await touche("keyUp", "Tab", 9);
            if (await ev(`${EL}.shadowRoot.activeElement?.dataset.act === "open-link"`)) return i + 1;
          }
          return 0;
        })();
        const { result } = await s("Runtime.evaluate", { expression: `${EL}.shadowRoot.querySelector('[data-act="open-link"]')` });
        const noeud = (await s("Accessibility.getPartialAXTree", { objectId: result.objectId, fetchRelatives: false })).nodes[0];
        /** Ferme les onglets ouverts ; rend leur nombre. */
        const fermer = async () => { const o = (await onglets()).filter((t) => /exampie/i.test(t.url)); for (const t of o) await cdp("Target.closeTarget", { targetId: t.targetId }); await s("Page.bringToFront"); await new Promise((r) => setTimeout(r, 300)); return o.length; };
        for (let i = 0; i < 75; i += 1) { await touche("keyDown", "Enter", 13, { text: "\r", autoRepeat: i > 0 }); await new Promise((r) => setTimeout(r, 33)); }
        await touche("keyUp", "Enter", 13);
        await new Promise((r) => setTimeout(r, 700));
        const parEntree = await fermer();
        const focusApres = await ev(`${EL}.shadowRoot.activeElement?.dataset.act`);
        await touche("keyDown", " ", 32, { text: " " });
        await touche("keyUp", " ", 32);
        await new Promise((r) => setTimeout(r, 700));
        const parEspace = await fermer();
        controle(atteint > 0 && noeud.role.value === "button" && noeud.name.value === "Ouvrir le lien" && parEntree === 1 && parEspace === 1 && focusApres === "open-link",
          `clavier : bouton atteint par Tab, annoncé « ${noeud.name.value} » (rôle ${noeud.role.value}) ; Entrée maintenue 2,5 s : ${parEntree} onglet ; Espace : ${parEspace} onglet ; focus gardé (${focusApres})`);
        visites.length = 0;
        await new Promise((r) => setTimeout(r, 1000));

        // Vrai double clic : un seul onglet, à l'adresse affichée, sans opener ni référent.
        await cliquer("open-link");
        await cliquer("open-link");
        const n = await ouverts(2500);
        const restes = (await ecran()).porteurs;
        const nouveau = (await onglets()).find((t) => /exampie/i.test(t.url));
        let vu = null;
        if (nouveau) {
          const a = await cdp("Target.attachToTarget", { targetId: nouveau.targetId, flatten: true });
          vu = (await cdp("Runtime.evaluate", { expression: "({ opener: window.opener === null, referent: document.referrer, url: location.href })", returnByValue: true }, a.sessionId)).result.value;
        }
        controle(n === 1 && visites.length === 1 && visites[0].url === "/Page?x=1&y=%3Cb%3E" && visites[0].host === "www.exampie.test" && visites[0].referer === null
          && vu && vu.opener && vu.referent === "" && vu.url === new URL(adresse).href && restes.length === 0,
          `« Ouvrir le lien », vrai double clic : ${n} nouvel onglet, ${JSON.stringify(vu)}, requête ${JSON.stringify(visites)} (serveur de ce contrôle)`);
        const po = await ecran();
        controle(po.state === "received" && po.probleme === null && po.sha === info.sha256, "page de réception inchangée après l'ouverture, fichier toujours là");
        if (nouveau) await cdp("Target.closeTarget", { targetId: nouveau.targetId });
        await s("Page.bringToFront");
      }
      // Copie : contenu exact, « Copié » 2 s, échec dit.
      await cliquer("copy-received");
      const c1 = await ev(`(async () => { await new Promise(r => setTimeout(r, 200)); const b = ${EL}.shadowRoot.querySelector('[data-act="copy-received"]');
        const l = b.textContent; await new Promise(r => setTimeout(r, 2200)); return { copies: window.__copies, l, apres: b.textContent }; })()`);
      await ev("window.__copieRefusee = true");
      await cliquer("copy-received");
      await new Promise((r) => setTimeout(r, 200));
      const c2 = await ecran();
      controle(c1.copies.length === 1 && c1.copies[0] === copiable && c1.l === "Copié" && c1.apres === (lien ? "Copier l'adresse" : "Copier")
        && c2.probleme === "La copie n'a pas pu se faire." && c2.copie.libelle === c1.apres,
        `« ${c1.apres} » : ${JSON.stringify(c1.copies)} copié tel que reçu, bouton « ${c1.l} » 2 s ; refus du presse-papiers : « ${c2.probleme} »`);
      // Anglais.
      const en = await ev(`(() => { const el = ${EL}; el.setAttribute("lang", "en"); const t = el.shadowRoot.querySelector(".panel").textContent; el.setAttribute("lang", "fr"); return t; })()`);
      controle((lien ? ["Link received", "Website", "Full address", "Open the link", "Copy the address"] : ["Text received", "Copy"]).every((t) => en.includes(t)), "textes anglais");

      // Écran de fin inchangé si la classification manque ; texte long coupé, texte blanc (états remis au composant réel).
      const autres = await ev(`(async () => { const el = ${EL}; const base = el._file; const vus = {};
        const cas = { absente: null, blanc: { schema: "vorqalux-delivered-1", kind: "text", text: " \\n", display: " \\n" },
          long: { schema: "vorqalux-delivered-1", kind: "text", text: "a".repeat(9000), display: "a".repeat(9000) } };
        for (const [k, delivered] of Object.entries(cas)) {
          el._worker.onmessage({ data: { t: "file", sid: el._sid, info: base.info, check: base.check, blob: base.blob, delivered } });
          el._renderKey = null; el._render();
          const p = el.shadowRoot.querySelector(".panel");
          vus[k] = { h2: p.querySelector("h2").textContent, n: p.querySelector(".text")?.textContent.length ?? 0, long: /Le texte est long/.test(p.textContent), save: !!p.querySelector('[data-act="save"]') };
        }
        return vus; })()`);
      controle(autres.absente.h2 === "Fichier reçu" && autres.blanc.h2 === "Fichier reçu" && autres.long.h2 === "Texte reçu" && autres.long.n === 8192 && autres.long.long
        && Object.values(autres).every((v) => v.save), `classification absente ou texte blanc : écran d'un fichier ; texte long : début montré et dit : ${JSON.stringify(autres)}`);
    }
    // Fichier enregistré comme avant.
    await ev(`${EL}.setAttribute("save", "download")`);
    const fini = telecharges.attendre(15000);
    await cliquer("save");
    const etatP = await fini;
    const finisP = fichiersTelecharges();
    const f0 = finisP[0];
    controle(etatP === "completed" && finisP.length === 1 && f0 === info.name && createHash("sha256").update(readFileSync(join(telechargements, f0))).digest("hex") === info.sha256,
      `« Enregistrer » : téléchargement ${etatP}, « ${f0} », SHA-256 égal`);
    const cspP = await ev("window.__csp");
    controle(cspP.length === 0 && consoleMsgs.length === 0 && requetes.length === servisAvant && reseau.length === 0,
      `politique de sécurité, console et réseau : ${JSON.stringify([cspP, consoleMsgs, requetes.slice(servisAvant), reseau])}`);

    // Module d'une autre version (paire dépareillée) : la page propose de recharger, pas de réessayer.
    if (info.contenu === "petit") {
      reseauActif = false;
      await s("Network.emulateNetworkConditions", { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      await s("Page.navigate", { url: `${origine}/vieux/vorqalux-receiver.html` });
      const ecranVieux = () => ev(`(async () => { for (let i = 0; i < 200 && document.readyState !== "complete"; i++) await new Promise(r => setTimeout(r, 25));
        await customElements.whenDefined("vorqalux-receiver"); const el = ${EL}; const fin = performance.now() + 10000;
        while (performance.now() < fin && el.state !== "error") await new Promise(r => setTimeout(r, 50));
        const p = el.shadowRoot.querySelector(".panel"); const de = () => p.querySelector("p").textContent + " | " + p.querySelector("button").textContent;
        const fr = de(); el.setAttribute("lang", "en"); const boutons = [...p.querySelectorAll("button")].map(b => b.dataset.act); el.removeAttribute("lang");
        window.__marque = (window.__marque || 0) + 1;
        return { state: el.state, fr, detail: p.querySelector(".small").textContent, boutons, annonce: el.shadowRoot.querySelector(".sr").textContent,
          ev: window.__events.filter(e => e[0] === "vorqalux-error").map(e => e[1]) }; })()`);
      const v1 = await ecranVieux();
      await ev(`${EL}.shadowRoot.querySelector('[data-act="reload"]')?.click()`);
      await new Promise((r) => setTimeout(r, 700));
      const programme = await ev("window.__marque");
      const lus = vieux.length;
      if (v1.boutons.includes("reload")) await cliquer("reload");
      await new Promise((r) => setTimeout(r, 1000));
      const v2 = await ecranVieux();
      const marque = await ev("window.__marque");
      controle(v1.state === "error" && v1.fr === "Cette page n'est plus à jour : rechargez-la. | Recharger la page" && v1.detail === "init : interface 1, 3 attendue"
        && v1.boutons.join() === "reload" && v1.annonce.startsWith("Cette page n'est plus à jour") && v1.ev.length === 1 && v1.ev[0].where === "init"
        && programme === 1 && marque === 1 && v2.state === "error" && lus === 1 && vieux.length === 2 && vieux.every((c) => c !== null),
        `module d'une autre version : « ${v1.fr} » (${v1.detail}), pas de « Réessayer » ; clic programmé sans effet ; vrai clic : page rechargée, module redemandé au serveur malgré le cache (${JSON.stringify(vieux)})`);

      // Script gardé en cache par l'hôte, site mis à jour entre deux visites : un clic suffit.
      const visite = async () => { await s("Page.navigate", { url: `${origine}/cache/vorqalux-receiver.html` }); await new Promise((r) => setTimeout(r, 1500)); };
      const etatCache = () => ev(`(async () => { const el = ${EL}; const fin = performance.now() + 8000;
        while (performance.now() < fin && el.state !== "error" && !(el._caps && el._caps.maxBytes)) await new Promise(r => setTimeout(r, 50));
        return { state: el.state, bouton: el.shadowRoot.querySelector(".panel button")?.dataset.act, detail: el.shadowRoot.querySelector(".panel .small")?.textContent ?? null }; })()`);
      await visite();
      cache.neuf = true;
      cache.demandes.length = 0;
      await visite();
      const k1 = await etatCache();
      const avantClic = [...cache.demandes];
      if (k1.bouton === "reload") await cliquer("reload");
      await new Promise((r) => setTimeout(r, 2000));
      const k2 = await etatCache();
      controle(k1.state === "error" && k1.detail === "init : interface 3, 1 attendue" && k1.bouton === "reload" && !avantClic.some((d) => d.startsWith("js"))
        && k2.state === "idle" && k2.bouton === "open" && cache.demandes.includes("js neuf"),
        `script gardé en cache, site mis à jour : « ${k1.detail} » (demandé au serveur : ${avantClic.join(", ")}) ; un clic sur « Recharger la page » redemande le script (${cache.demandes.slice(avantClic.length).join(", ")}) et la page est prête (état ${k2.state})`);
    }
    break suite;
  }

  // 3. Réception complète (chemin MediaStreamTrackProcessor).
  const t3 = Date.now();
  await cliquer("open");
  const eq = await attendreEtat(["question", "error", "denied"], 60000);
  if (eq !== "question") throw new Error(`aucune question : état ${eq}, ${await ev(`JSON.stringify(${EL}._message)`)}`);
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
  // Aperçu et qualité de lecture pendant la réception, relevés à chaque image affichée.
  await ev(`(() => { const el = ${EL}, sr = el.shadowRoot; window.__vue = { miroir: new Set(), lecture: [] };
    const pas = () => { if (el.state === "receiving") { window.__vue.miroir.add(getComputedStyle(sr.querySelector("video")).transform);
      const p = sr.querySelector(".read"), l = p.hidden ? "(caché)" : p.textContent; if (window.__vue.lecture.at(-1) !== l) window.__vue.lecture.push(l); }
      if (el.state === "receiving" || el.state === "question") requestAnimationFrame(pas); }; pas(); })()`);
  const er = await attendreEtat(["received", "error"], 120000);
  const vue3 = await ev(`({ miroir: [...window.__vue.miroir], lecture: window.__vue.lecture })`);
  controle(vue3.miroir.join() === "matrix(-1, 0, 0, 1, 0, 0)" && er === "received",
    `aperçu en miroir pendant toute la réception (${vue3.miroir.join(" ; ")}), fichier reçu quand même : les images décodées ne sont pas retournées`);
  controle(vue3.lecture.includes("Lecture : bonne") && vue3.lecture.every((l) => l === "" || l === "Lecture : bonne"),
    `qualité de lecture sous l'aperçu, vidéo nette : ${JSON.stringify(vue3.lecture)}`);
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
  const dl = new Promise((res) => { ecouteurs.push((m) => { if (m.method === "Browser.downloadProgress" && m.params.state !== "inProgress" && !telechargementsEtrangers.has(m.params.guid)) res(m.params.state); }); setTimeout(() => res("délai"), 15000); });
  await cliquer("save");
  const etatDl = await dl;
  const fichiers = fichiersTelecharges();
  const ecrit = fichiers.length === 1 ? readFileSync(join(telechargements, fichiers[0])) : null;
  const shaEcrit = ecrit ? createHash("sha256").update(ecrit).digest("hex") : null;
  const r3s = await ev(`${EL}.shadowRoot.querySelector(".panel").textContent`);
  controle(etatDl === "completed" && shaEcrit === info.sha256 && fichiers[0] === nomAssaini && /Enregistrement demandé au navigateur/.test(r3s),
    `« Enregistrer » : téléchargement ${etatDl}, fichier « ${fichiers[0]} » (nom assaini) écrit, SHA-256 égal : ${shaEcrit === info.sha256} ; message « Enregistrement demandé au navigateur »`);

  if (!seul) { // sections 4 à 6 : sautées avec --seul-enregistrement
    // 4. Deuxième session de suite. Le fichier n'a été que téléchargé (la page ne sait pas si le
    // téléchargement a abouti) : confirmation douce, puis nouvelle réception.
    const t4 = Date.now();
    await cliquer("another");
    const r4c = await ev(`(async () => { await new Promise(r => setTimeout(r, 200)); const sr = ${EL}.shadowRoot;
      return { state: ${EL}.state, text: sr.querySelector(".panel").textContent, discard: sr.querySelector('[data-act="discard"]')?.textContent,
        err: !!sr.querySelector(".panel p.err") }; })()`);
    controle(r4c.state === "received" && r4c.discard === "Recevoir un autre fichier" && /ne peut pas savoir s'il a abouti/.test(r4c.text) && !/il sera perdu/.test(r4c.text) && !r4c.err,
      `« Recevoir un autre fichier » après un téléchargement seulement demandé : confirmation douce (« ${r4c.text.match(/Le téléchargement a été demandé[^.]*\./)?.[0]} »), bouton « ${r4c.discard} »`);
    await cliquer("discard");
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
  }

  // 6 bis. Enregistrement par le sélecteur, SIMULÉ : un faux showSaveFilePicker qui imite
  // Chromium (activation de l'utilisateur exigée, SecurityError sinon ; fichier créé vide au retour du sélecteur, contenu posé seulement quand close()
  // aboutit ; un seul sélecteur à la fois, sinon NotAllowedError ; abort() pendant close()
  // attend la fin de close(), comme le veut la norme des flux ; remove() refusé tant qu'une
  // écriture est ouverte, NoModificationAllowedError). close() retenu (jamais relâché, ou relâché
  // tard), en échec, sans contenu, ou avec une copie altérée.
  await ev(`(() => {
    const P = window.__sel = { mode: "ok", gate: null, files: [], removed: 0, aborted: 0, appels: 0, actifs: 0, refusActif: 0, delai: 0, sansGeste: 0 };
    P.retenir = () => { let r; const g = new Promise((x) => { r = x; }); P.gate = g; return () => { if (P.gate === g) P.gate = null; r(); }; };
    window.showSaveFilePicker = async (o) => {
      P.appels += 1;
      // Comme Chromium : sans activation transitoire de l'utilisateur, SecurityError.
      if (!(navigator.userActivation && navigator.userActivation.isActive)) { P.sansGeste += 1; throw new DOMException("Must be handling a user gesture to show a file picker.", "SecurityError"); }
      if (P.actifs > 0) { P.refusActif += 1; throw new DOMException("File picker already active.", "NotAllowedError"); }
      P.actifs += 1;
      try { if (P.delai) await new Promise((r) => setTimeout(r, P.delai)); } finally { P.actifs -= 1; }
      const h = { name: o && o.suggestedName, data: new Uint8Array(0), removed: false, ouverts: 0 };
      P.files.push(h);
      return {
        kind: "file", name: h.name,
        async createWritable() {
          if (h.removed) throw new DOMException("absent", "NotFoundError");
          const parts = []; let fermeture = null; let fini = false;
          h.ouverts += 1;
          const lacher = () => { if (!fini) { fini = true; h.ouverts -= 1; } };
          return {
            async write(b) { parts.push(new Uint8Array(await new Blob([b]).arrayBuffer())); },
            close() {
              const g = P.gate;
              fermeture = (async () => {
                try {
                  if (g) await g;
                  const mode = P.mode;
                  if (mode === "echec") throw new DOMException("échec simulé de close()", "AbortError");
                  if (mode === "vide") return;
                  const all = new Uint8Array(parts.reduce((a, p) => a + p.length, 0));
                  let k = 0; for (const p of parts) { all.set(p, k); k += p.length; }
                  if (mode === "corrompu" && all.length) all[0] ^= 0xff;
                  h.removed = false; h.data = all;
                } finally { lacher(); }
              })();
              return fermeture;
            },
            abort() { P.aborted += 1; if (fermeture) return fermeture.then(() => {}, () => {}); lacher(); return Promise.resolve(); },
          };
        },
        async getFile() { if (h.removed) throw new DOMException("absent", "NotFoundError"); return new File([h.data], h.name || "f"); },
        async remove() {
          if (h.removed) throw new DOMException("absent", "NotFoundError");
          if (h.ouverts > 0) throw new DOMException("écriture ouverte", "NoModificationAllowedError");
          h.removed = true; P.removed += 1;
        },
      };
    };
    ${EL}.setAttribute("save", "picker");
  })()`);
  /** État du panneau pendant ou après un enregistrement. */
  const etatSauvegarde = (attente = 0) => ev(`(async () => {
    await new Promise(r => setTimeout(r, ${attente})); const el = ${EL}; const sr = el.shadowRoot; const b = sr.querySelector('[data-act="save"]');
    const P = window.__sel; const h = P.files[P.files.length - 1];
    const sha = h ? [...new Uint8Array(await crypto.subtle.digest("SHA-256", h.data))].map(b => b.toString(16).padStart(2, "0")).join("") : null;
    const d = el.diagnostics; const last = d && d.saves.length ? d.saves[d.saves.length - 1] : null;
    return { state: el.state, saving: !!el._saving, h2: sr.querySelector(".panel h2")?.textContent, text: sr.querySelector(".panel").textContent,
      msg: sr.querySelector(".panel p.err, .panel p.ok")?.textContent || "", live: sr.querySelector(".sr").textContent,
      saveDisabled: b ? b.disabled : null, another: !!sr.querySelector('[data-act="another"]'),
      file: el.file ? el.file.size : null, removed: P.removed, aborted: P.aborted, appels: P.appels, refusActif: P.refusActif,
      fichiers: P.files.length, h: h ? { name: h.name, size: h.data.length, removed: h.removed, ouverts: h.ouverts, sha } : null,
      last, saves: d ? d.saves.map(x => x.result + (x.interrupted ? "+interrompu" : "")) : [] }; })()`);
  /** Attend la fin de l'enregistrement (ms au plus) ; vrai s'il est fini. */
  const finSauvegarde = (ms) => ev(`(async () => { const el = ${EL}; const fin = performance.now() + ${ms};
    while (performance.now() < fin && el._saving) await new Promise(r => setTimeout(r, 50)); return !el._saving; })()`, ms + 5000);
  /** Page masquée (événements simulés : l'onglet sans tête reste visible), puis revenue. */
  const masquerPuisRevenir = (gel) => ev(`(async () => { await new Promise(r => setTimeout(r, 200));
    Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true }); document.dispatchEvent(new Event("visibilitychange"));
    ${gel ? 'document.dispatchEvent(new Event("freeze"));' : ""} await new Promise(r => setTimeout(r, 200));
    delete document.visibilityState; document.dispatchEvent(new Event("visibilitychange")); })()`);
  const relache = new Map(); // close() retenus : fonction qui les relâche
  const retenir = async (nom) => { await ev(`window.__relache_${nom} = window.__sel.retenir()`); relache.set(nom, () => ev(`window.__relache_${nom}()`)); };
  const DEFAUT_SAUVE = "« Enregistrer » de nouveau actif";

  // a. Réussite : « Enregistrement en cours… » visible pendant close(), puis réussite après la relecture.
  await new Promise((r) => setTimeout(r, 1100)); // au-delà de l'anti-double-clic d'un téléchargement précédent
  await ev(`window.__sel.mode = "ok"`);
  await retenir("a");
  await cliquer("save");
  const sa = await etatSauvegarde(400);
  controle(sa.saving && sa.h2 === "Enregistrement en cours…" && /Gardez cette page ouverte/.test(sa.text) && sa.saveDisabled === true && !sa.another
    && !/enregistré et relu/.test(sa.text) && sa.live === "Enregistrement en cours…",
    `[a] enregistrement en cours (close() retenu) : « ${sa.h2} », « Gardez cette page ouverte… », bouton inactif, aucun autre bouton, aucun message de réussite ; annoncé à la région vivante`);
  await relache.get("a")();
  await finSauvegarde(10000);
  const sa2 = await etatSauvegarde(100);
  controle(!sa2.saving && /Fichier enregistré et relu : identique/.test(sa2.msg) && sa2.h.sha === info.sha256 && sa2.h.name === nomAssaini && sa2.last?.result === "saved",
    `[a] réussite : « ${sa2.msg} » seulement après close() et la relecture ; copie égale (SHA-256), nom assaini, diagnostic « ${sa2.last?.result} » (voie ${sa2.last?.way})`);

  // b. Double clic sur « Enregistrer » pendant le sélecteur (sélecteur lent, 400 ms).
  const debutsB = telecharges.debuts;
  await ev(`window.__sel.delai = 400`);
  await cliquer("save");
  await cliquer("save");
  await new Promise((r) => setTimeout(r, 700));
  await finSauvegarde(10000);
  const sb = await etatSauvegarde(300);
  await ev(`window.__sel.delai = 0`);
  controle(sb.appels - sa2.appels === 1 && sb.refusActif === 0 && telecharges.debuts === debutsB && sb.fichiers - sa2.fichiers === 1 && /enregistré et relu/.test(sb.msg),
    `[b] double clic pendant le sélecteur : sélecteur ouvert ${sb.appels - sa2.appels} fois (refus « déjà ouvert » : ${sb.refusActif}), téléchargements ${telecharges.debuts - debutsB}, un seul fichier, « ${sb.msg} »`);

  // c. close() qui lève : échec net, fichier reçu gardé, fichier vide retiré, nouvelle tentative possible.
  await ev(`window.__sel.mode = "echec"`);
  await cliquer("save");
  await finSauvegarde(5000);
  const sc = await etatSauvegarde(100);
  controle(sc.state === "received" && !sc.saving && /n'a pas abouti/.test(sc.msg) && !/vide/.test(sc.msg) && sc.file === info.size
    && sc.removed - sb.removed === 1 && sc.saveDisabled === false && sc.last?.result === "failed" && sc.last?.emptyFile === "removed",
    `[c] close() qui lève (AbortError) : « ${sc.msg} », fichier reçu gardé (${sc.file} octets), fichier vide retiré (${sc.removed - sb.removed}), ${DEFAUT_SAUVE} ; diagnostic ${sc.last?.result}, ${sc.last?.error}`);

  // d. Copie relue différente et non vide : « ne l'utilisez pas », copie gardée (jamais retirée).
  await ev(`window.__sel.mode = "corrompu"`);
  await cliquer("save");
  await finSauvegarde(5000);
  const sd = await etatSauvegarde(100);
  controle(!sd.saving && /ne correspond pas/.test(sd.msg) && sd.h.size === info.size && !sd.h.removed && sd.removed === sc.removed && sd.file === info.size
    && sd.saveDisabled === false && sd.last?.result === "mismatch" && sd.last?.emptyFile === "not-empty",
    `[d] copie relue différente (un octet altéré) : « ${sd.msg} », copie non vide gardée, fichier reçu gardé, ${DEFAUT_SAUVE}`);

  // e. Page masquée puis gelée pendant close(), qui aboutit sans contenu : échec « interrompu », fichier vide retiré.
  await ev(`window.__sel.mode = "vide"`);
  await retenir("e");
  await cliquer("save");
  await masquerPuisRevenir(true);
  await relache.get("e")();
  await finSauvegarde(5000);
  const se = await etatSauvegarde(100);
  controle(!se.saving && /interrompu/.test(se.msg) && !/vide/.test(se.msg) && se.file === info.size && se.removed - sd.removed === 1 && se.h.removed && se.saveDisabled === false,
    `[e] page masquée puis gelée (événements simulés) pendant close(), fichier resté vide : « ${se.msg} », fichier vide retiré (${se.removed - sd.removed}), ${DEFAUT_SAUVE}`);

  // f. close() qui n'aboutit JAMAIS, page masquée puis revenue : échec déclaré après le délai
  // réel (10 s), sans attendre close() ; fichier vide resté (écriture ouverte) signalé ;
  // nouvelle tentative réussie alors que l'ancienne écriture est toujours pendante.
  await ev(`window.__sel.mode = "ok"`);
  await retenir("f");
  await cliquer("save");
  const tf = Date.now();
  await masquerPuisRevenir(false);
  const finiF = await finSauvegarde(25000);
  const dureeF = (Date.now() - tf) / 1000;
  const sf = await etatSauvegarde(0);
  controle(finiF && dureeF >= 9.5 && dureeF < 20 && /interrompu/.test(sf.msg) && /fichier vide/.test(sf.msg) && sf.file === info.size && !sf.h.removed
    && sf.h.ouverts === 1 && sf.aborted > se.aborted && sf.saveDisabled === false && sf.last?.result === "timeout" && sf.last?.interrupted === true,
    `[f] close() jamais abouti, page masquée puis revenue : échec déclaré après ${dureeF.toFixed(1)} s (abandon demandé sans l'attendre), « ${sf.msg} », fichier reçu gardé, ${DEFAUT_SAUVE}`);
  await ev(`window.__sel.gate = null`); // nouvelle tentative non retenue ; l'ancienne reste pendante
  await cliquer("save");
  await finSauvegarde(10000);
  const sf2 = await etatSauvegarde(100);
  await relache.get("f")(); // l'ancienne écriture aboutit enfin : sans effet sur la réussite annoncée
  const sf3 = await etatSauvegarde(300);
  controle(/enregistré et relu/.test(sf2.msg) && sf2.h.sha === info.sha256 && /enregistré et relu/.test(sf3.msg) && !sf3.saves.includes("saved-late"),
    `[f] nouvelle tentative : « ${sf2.msg} », copie égale ; aboutissement tardif de l'ancienne écriture sans effet (${JSON.stringify(sf3.saves.slice(-3))})`);

  // g. Aboutissement tardif : échec déclaré (délai raccourci à 1 s), puis close() aboutit et la
  // copie relue est égale : réussite annoncée alors, jamais avant.
  await ev(`${EL}._saveLimits.graceMs = 1000`);
  await retenir("g");
  await cliquer("save");
  await masquerPuisRevenir(false);
  await finSauvegarde(10000);
  const sg = await etatSauvegarde(100);
  await relache.get("g")();
  const sg2 = await etatSauvegarde(400);
  await ev(`${EL}._saveLimits.graceMs = 10000`);
  controle(/interrompu/.test(sg.msg) && !/enregistré et relu/.test(sg.msg) && /Fichier enregistré et relu : identique/.test(sg2.msg) && sg2.h.sha === info.sha256 && sg2.last?.result === "saved-late",
    `[g] échec déclaré (« ${sg.msg.slice(0, 50)}… »), puis close() abouti et copie relue égale : « ${sg2.msg} », diagnostic ${sg2.last?.result}`);

  // h. Enregistrement bloqué sans que la page soit masquée : échec déclaré après le délai de
  // blocage (raccourci à 1,5 s ; 60 s réels), jamais d'état « en cours » sans fin.
  await ev(`${EL}._saveLimits.stallMs = 1500`);
  await retenir("h");
  await cliquer("save");
  const th = Date.now();
  const finiH = await finSauvegarde(8000);
  const dureeH = (Date.now() - th) / 1000;
  const sh = await etatSauvegarde(0);
  await ev(`${EL}._saveLimits.stallMs = 60000`);
  await relache.get("h")();
  await etatSauvegarde(300);
  controle(finiH && /n'a pas abouti/.test(sh.msg) && !/interrompu/.test(sh.msg) && sh.saveDisabled === false && sh.last?.result === "timeout",
    `[h] close() bloqué, page restée visible : échec déclaré après ${dureeH.toFixed(1)} s, « ${sh.msg.slice(0, 60)}… », ${DEFAUT_SAUVE}`);

  // i. Double clic sur « Enregistrer » par téléchargement : un seul téléchargement.
  await ev(`${EL}.setAttribute("save", "download")`);
  const debutsI = telecharges.debuts;
  await cliquer("save");
  await cliquer("save");
  await new Promise((r) => setTimeout(r, 1500));
  controle(telecharges.debuts - debutsI === 1, `[i] double clic, voie téléchargement : ${telecharges.debuts - debutsI} téléchargement demandé`);

  // j, k. Voie automatique sur un appareil mobile simulé (indications client mobile), puis sur un
  // écran tactile seul (aucun pointeur fin ni survol) : téléchargement, sélecteur jamais ouvert,
  // message qui dit que la page ne sait pas si le téléchargement a abouti.
  for (const [cas, avant, apres] of [
    ["j", () => s("Emulation.setUserAgentOverride", { userAgent: "Mozilla/5.0 (Linux; Android 14; SM-S926B) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
      userAgentMetadata: { platform: "Linux", platformVersion: "6.1.0", architecture: "", model: "SM-S926B", mobile: true, brands: [{ brand: "Chromium", version: "131" }] } }),
    () => s("Emulation.setUserAgentOverride", { userAgent: "" })],
    ["m", () => s("Emulation.setUserAgentOverride", { userAgent: "Mozilla/5.0 (Linux; Android 14; SM-X916B) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
      userAgentMetadata: { platform: "Android", platformVersion: "14.0.0", architecture: "", model: "SM-X916B", mobile: false, brands: [{ brand: "Chromium", version: "131" }] } }),
    () => s("Emulation.setUserAgentOverride", { userAgent: "" })],
    ["k", () => s("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 }),
      () => s("Emulation.setTouchEmulationEnabled", { enabled: false })],
  ]) {
    await ev(`${EL}.removeAttribute("save")`);
    for (const f of readdirSync(telechargements)) rmSync(join(telechargements, f), { force: true });
    await avant();
    const caps = await ev(`({ mobile: navigator.userAgentData && navigator.userAgentData.mobile, platform: navigator.userAgentData && navigator.userAgentData.platform, fine: matchMedia("(any-pointer: fine)").matches, hover: matchMedia("(any-hover: hover)").matches })`);
    const appels = (await etatSauvegarde(0)).appels;
    const fin = telecharges.attendre(15000);
    await new Promise((r) => setTimeout(r, 1100)); // au-delà de l'anti-double-clic du cas précédent
    await cliquer("save");
    const etat = await fin;
    const sj = await etatSauvegarde(200);
    await apres();
    const noms = fichiersTelecharges();
    const ecritJ = noms.length === 1 ? readFileSync(join(telechargements, noms[0])) : null;
    const shaJ = ecritJ ? createHash("sha256").update(ecritJ).digest("hex") : null;
    controle(etat === "completed" && shaJ === info.sha256 && noms[0] === nomAssaini && sj.appels === appels && sj.last?.way === "download"
      && /ne peut pas savoir si le téléchargement a abouti/.test(sj.text),
      `[${cas}] ${{ j: "appareil mobile simulé (userAgentData.mobile seul, plateforme non Android)", m: "tablette Android simulée (platform Android, mobile faux, pointeur fin)", k: "écran tactile seul simulé" }[cas]} ${JSON.stringify(caps)}, attribut save absent : téléchargement ${etat}, « ${noms[0]} », SHA-256 égal : ${shaJ === info.sha256}, sélecteur ouvert ${sj.appels - appels} fois ; « ${sj.msg || sj.text.match(/Enregistrement demandé[^.]*\.[^.]*\./)?.[0]} »`);
  }
  const fuitesS = await ev(`JSON.stringify(${EL}.diagnostics.saves)`);
  controle(![nomAssaini, info.sha256, "rapport"].some((m) => fuitesS.includes(m)),
    `diagnostic des enregistrements sans nom ni empreinte : ${fuitesS.slice(0, 400)}…`);
  // l. Le faux sélecteur exige une activation de l'utilisateur, comme Chromium (activation
  // transitoire de 5 s, renouvelée par chaque geste). Un clic sur « Enregistrer » suivi de 6 s sans
  // aucun geste : le composant appelle le sélecteur pendant l'activation (aucun refus, aucun
  // téléchargement, copie relue égale) ; une attente glissée avant le sélecteur le ferait refuser.
  // Puis le faux appelé sans geste : SecurityError ; avec un geste (DevTools userGesture) : accepté.
  await ev(`window.__sel.mode = "ok"; window.__sel.gate = null; window.__sel.delai = 0; ${EL}.setAttribute("save", "picker")`);
  const debutsL = telecharges.debuts;
  await new Promise((r) => setTimeout(r, 1100));
  await cliquer("save");
  await new Promise((r) => setTimeout(r, 6000)); // aucun geste pendant ce temps
  const sl = await etatSauvegarde(0);
  const sansGesteComposant = await ev(`window.__sel.sansGeste`);
  const l1 = await ev(`navigator.userActivation.isActive ? "activation encore active" : window.showSaveFilePicker({ suggestedName: "x" }).then(() => "accepté", (e) => e.name)`);
  const l2 = (await s("Runtime.evaluate", { expression: `window.showSaveFilePicker({ suggestedName: "x" }).then(() => "accepté", (e) => e.name)`,
    awaitPromise: true, returnByValue: true, userGesture: true })).result.value;
  controle(sansGesteComposant === 0 && telecharges.debuts === debutsL && /enregistré et relu/.test(sl.msg) && sl.last?.result === "saved" && l1 === "SecurityError" && l2 === "accepté",
    `[l] clic puis 6 s sans geste : « ${sl.msg} », téléchargements ${telecharges.debuts - debutsL}, appels du composant refusés faute d'activation ${sansGesteComposant} ; faux sélecteur sans geste « ${l1} », avec geste « ${l2} »`);
  // R1 à R12 : cas de la relecture adverse du 2026-12-17, repris tels quels sauf R11 (rendu
  // assertif) et l'activation exigée. Faux sélecteur étendu (même structure que window.__sel) :
  // annulation, createWritable qui lève, getFile qui lève, remove() lent, même fichier rendu deux fois.
  const installerFauxEtendu = () => ev(`(() => {
    const P = window.__sel = { mode: "ok", gate: null, files: [], removed: 0, aborted: 0, appels: 0, actifs: 0, refusActif: 0, delai: 0,
      annule: false, cwErreur: null, gfErreur: null, gfEchecs: 0, rmErreur: null, removeDelai: 0, memeFichier: false, sansGeste: 0 };
    P.retenir = () => { let r; const g = new Promise((x) => { r = x; }); P.gate = g; return () => { if (P.gate === g) P.gate = null; r(); }; };
    window.showSaveFilePicker = async (o) => {
      P.appels += 1;
      if (!(navigator.userActivation && navigator.userActivation.isActive)) { P.sansGeste += 1; throw new DOMException("Must be handling a user gesture to show a file picker.", "SecurityError"); }
      if (P.actifs > 0) { P.refusActif += 1; throw new DOMException("File picker already active.", "NotAllowedError"); }
      P.actifs += 1;
      try { if (P.delai) await new Promise((r) => setTimeout(r, P.delai)); } finally { P.actifs -= 1; }
      if (P.annule) throw new DOMException("The user aborted a request.", "AbortError");
      let h = P.memeFichier && P.files.length ? P.files[P.files.length - 1] : null;
      if (h) { h.removed = false; h.data = new Uint8Array(0); } // Chromium : fichier choisi vidé au retour du sélecteur
      else { h = { name: o && o.suggestedName, data: new Uint8Array(0), removed: false, ouverts: 0 }; P.files.push(h); }
      return {
        kind: "file", name: h.name,
        async createWritable() {
          if (P.cwErreur) throw new DOMException("échec simulé de createWritable", P.cwErreur);
          if (h.removed) throw new DOMException("absent", "NotFoundError");
          const parts = []; let fermeture = null; let fini = false;
          h.ouverts += 1;
          const lacher = () => { if (!fini) { fini = true; h.ouverts -= 1; } };
          return {
            async write(b) { parts.push(new Uint8Array(await new Blob([b]).arrayBuffer())); },
            close() {
              const g = P.gate;
              fermeture = (async () => {
                try {
                  if (g) await g;
                  const mode = P.mode;
                  if (mode === "echec") throw new DOMException("échec simulé de close()", "AbortError");
                  if (mode === "vide") return;
                  const all = new Uint8Array(parts.reduce((a, p) => a + p.length, 0));
                  let k = 0; for (const p of parts) { all.set(p, k); k += p.length; }
                  if (mode === "corrompu" && all.length) all[0] ^= 0xff;
                  h.removed = false; h.data = all;
                } finally { lacher(); }
              })();
              return fermeture;
            },
            abort() { P.aborted += 1; if (fermeture) return fermeture.then(() => {}, () => {}); lacher(); return Promise.resolve(); },
          };
        },
        async getFile() {
          if (P.gfErreur) throw new DOMException("échec simulé de getFile", P.gfErreur);
          if (P.gfEchecs > 0) { P.gfEchecs -= 1; throw new DOMException("échec simulé de getFile", "NotReadableError"); }
          if (h.removed) throw new DOMException("absent", "NotFoundError");
          return new File([h.data], h.name || "f");
        },
        async remove() {
          if (P.rmErreur) throw new DOMException("échec simulé de remove", P.rmErreur);
          const d = P.removeDelai;
          if (d) await new Promise((r) => setTimeout(r, d)); // remove() lent (support lent, verrou attendu)
          if (h.removed) throw new DOMException("absent", "NotFoundError");
          if (h.ouverts > 0) throw new DOMException("écriture ouverte", "NoModificationAllowedError");
          h.removed = true; P.removed += 1;
        },
      };
    };
    ${EL}.setAttribute("save", "picker");
  })()`);
  /** Écouteurs posés sur document et window (DOMDebugger), pour voir s'il en reste. */
  const ecouteursPage = async () => {
    const out = {};
    for (const cible of ["document", "window"]) {
      const { result } = await s("Runtime.evaluate", { expression: cible });
      const { listeners } = await s("DOMDebugger.getEventListeners", { objectId: result.objectId });
      for (const l of listeners) if (["visibilitychange", "pagehide", "freeze"].includes(l.type)) out[`${cible}.${l.type}`] = (out[`${cible}.${l.type}`] || 0) + 1;
    }
    return JSON.stringify(out);
  };
  const dormir = (ms) => new Promise((r) => setTimeout(r, ms));
  const recevoirDeNouveau = async () => {
    const st = await ev(`${EL}.state`);
    if (st === "idle" || st === "stopped") await cliquer("open");
    const e = await attendreEtat(["question", "error", "received"], 60000);
    if (e === "question") await cliquer("accept", 0, 900);
    return attendreEtat(["received", "error"], 120000);
  };
  const R = (nom, ok, msg) => controle(ok, `[R${nom}] ${msg}`);

  await installerFauxEtendu();
  await ev(`${EL}._saveLimits.graceMs = 10000; ${EL}._saveLimits.stallMs = 60000`);
  await dormir(1100);
  const base = await ecouteursPage();
  const debuts0 = telecharges.debuts;

  // R1. Sélecteur fermé par le visiteur (AbortError) : rien ne change, aucun téléchargement.
  await ev(`window.__sel.annule = true; window.__sel.delai = 200`);
  const avantR1 = await etatSauvegarde(0);
  await cliquer("save");
  const z1s = await etatSauvegarde(800);
  await ev(`window.__sel.annule = false; window.__sel.delai = 0`);
  R(1, z1s.state === "received" && !z1s.saving && telecharges.debuts === debuts0 && z1s.msg === avantR1.msg && z1s.last?.result === "cancelled" && z1s.saveDisabled === false,
    `sélecteur fermé : état ${z1s.state}, téléchargements ${telecharges.debuts - debuts0}, message « ${z1s.msg} » (avant « ${avantR1.msg} »), diagnostic ${z1s.last?.result}/${z1s.last?.pickerError}`);

  // R2. createWritable qui lève (quota) : échec, fichier vide retiré, nouvelle tentative possible.
  await ev(`window.__sel.cwErreur = "QuotaExceededError"`);
  await cliquer("save");
  await finSauvegarde(6000);
  const z2s = await etatSauvegarde(100);
  await ev(`window.__sel.cwErreur = null`);
  R(2, /n'a pas abouti/.test(z2s.msg) && z2s.h?.removed && z2s.last?.emptyFile === "removed" && z2s.saveDisabled === false && z2s.file === info.size,
    `createWritable QuotaExceededError : « ${z2s.msg} », fichier vide retiré ${z2s.h?.removed} (${z2s.last?.emptyFile}), erreur ${z2s.last?.error}`);

  // R3. Permission retirée : createWritable ET getFile lèvent NotAllowedError. Le fichier vide
  // créé par le sélecteur reste sur le disque : le visiteur doit en être averti.
  await ev(`window.__sel.cwErreur = "NotAllowedError"; window.__sel.gfErreur = "NotAllowedError"`);
  await cliquer("save");
  await finSauvegarde(6000);
  const z3s = await etatSauvegarde(100).catch((e) => ({ msg: String(e) }));
  const z3h = await ev(`(() => { const h = window.__sel.files[window.__sel.files.length - 1]; return { removed: h.removed, size: h.data.length }; })()`);
  await ev(`window.__sel.cwErreur = null; window.__sel.gfErreur = null`);
  R(3, /fichier vide/.test(z3s.msg) || z3h.removed,
    `permission retirée (createWritable et getFile NotAllowedError) : fichier vide resté sur le disque (retiré ${z3h.removed}, ${z3h.size} octet), message « ${z3s.msg} », diagnostic emptyFile ${z3s.last?.emptyFile}`);

  // R4. getFile qui lève à la relecture (une fois) : jamais de réussite annoncée.
  await ev(`window.__sel.gfEchecs = 1`);
  await cliquer("save");
  await finSauvegarde(6000);
  const z4s = await etatSauvegarde(100);
  R(4, !/enregistré et relu/.test(z4s.msg) && /n'a pas abouti/.test(z4s.msg) && !z4s.h?.removed && z4s.h?.size === info.size && z4s.saveDisabled === false,
    `getFile NotReadableError à la relecture : « ${z4s.msg} », copie complète gardée (${z4s.h?.size} octets, retirée ${z4s.h?.removed}), diagnostic ${z4s.last?.result}/${z4s.last?.emptyFile}`);

  // R7. Aboutissement tardif avec une copie DIFFÉRENTE : jamais annoncé réussi.
  await ev(`${EL}._saveLimits.graceMs = 1000; window.__sel.mode = "ok"`);
  await retenir("z7");
  await cliquer("save");
  await masquerPuisRevenir(false);
  await finSauvegarde(8000);
  const z7a = await etatSauvegarde(100);
  await ev(`window.__sel.mode = "corrompu"`);
  await relache.get("z7")();
  const z7b = await etatSauvegarde(500);
  await ev(`window.__sel.mode = "ok"; ${EL}._saveLimits.graceMs = 10000`);
  R(7, /interrompu/.test(z7a.msg) && !/enregistré et relu/.test(z7b.msg) && /ne correspond pas/.test(z7b.msg) && z7b.last?.result === "mismatch-late",
    `tardif mais copie altérée : avant « ${z7a.msg.slice(0, 40)}… », après « ${z7b.msg} », diagnostic ${z7b.last?.result}`);

  // R9. Page masquée puis revenue trois fois : délai compté depuis le PREMIER retour (non réarmé).
  await ev(`${EL}._saveLimits.graceMs = 1500`);
  await retenir("z9");
  await cliquer("save");
  const t9 = Date.now();
  await masquerPuisRevenir(false);
  const t9retour = Date.now();
  await dormir(600); await masquerPuisRevenir(false);
  await dormir(200); const pendant9 = await etatSauvegarde(0); await masquerPuisRevenir(true);
  await finSauvegarde(8000);
  const d9 = (Date.now() - t9retour) / 1000;
  const z9a = await etatSauvegarde(0);
  const ec9 = await ecouteursPage();
  await relache.get("z9")();
  const z9b = await etatSauvegarde(500);
  await ev(`${EL}._saveLimits.graceMs = 10000`);
  R(9, pendant9.saving && /interrompu/.test(z9a.msg) && /enregistré et relu/.test(z9b.msg) && z9b.last?.result === "saved-late" && ec9 === base,
    `trois retours : échec ${d9.toFixed(1)} s après le premier retour (${((Date.now() - t9) / 1000).toFixed(1)} s en tout), puis tardif relu égal « ${z9b.msg} » ; écouteurs après l'échec ${ec9} (base ${base})`);

  // R10. pagehide (persisted) puis pageshow et retour visible (cache avant/arrière simulé).
  await ev(`${EL}._saveLimits.graceMs = 1000`);
  await retenir("z10");
  await cliquer("save");
  await ev(`(async () => { await new Promise(r => setTimeout(r, 200));
    window.dispatchEvent(new PageTransitionEvent("pagehide", { persisted: true }));
    document.dispatchEvent(new Event("freeze"));
    await new Promise(r => setTimeout(r, 200));
    document.dispatchEvent(new Event("resume"));
    window.dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true }));
    document.dispatchEvent(new Event("visibilitychange")); })()`);
  await finSauvegarde(8000);
  const z10a = await etatSauvegarde(0);
  await relache.get("z10")();
  const z10b = await etatSauvegarde(500);
  await ev(`${EL}._saveLimits.graceMs = 10000`);
  R(10, /interrompu/.test(z10a.msg) && /enregistré et relu/.test(z10b.msg) && z10b.state === "received",
    `pagehide persisted puis pageshow : « ${z10a.msg.slice(0, 50)}… » puis « ${z10b.msg} », état ${z10b.state}`);

  // R12. remove() lent (> 3 s) puis nouvelle tentative sur LE MÊME fichier : la suppression
  // tardive de l'ancien essai ne doit pas effacer la copie annoncée « enregistrée et relue ».
  await ev(`window.__sel.memeFichier = true; window.__sel.mode = "echec"; window.__sel.removeDelai = 4500`);
  await cliquer("save");
  await finSauvegarde(8000);
  const z12a = await etatSauvegarde(0);
  await ev(`window.__sel.mode = "ok"; window.__sel.removeDelai = 0`);
  await cliquer("save");
  await finSauvegarde(6000);
  const z12b = await etatSauvegarde(0);
  const z12c = await etatSauvegarde(2500);
  await ev(`window.__sel.memeFichier = false`);
  R(12, !(/enregistré et relu/.test(z12c.msg) && z12c.h?.removed),
    `remove() lent : premier essai « ${z12a.msg.slice(0, 60)}… » (${z12a.last?.emptyFile}) ; second « ${z12b.msg} » (copie ${z12b.h?.size} octets) ; 2,5 s plus tard copie retirée ${z12c.h?.removed}, message toujours « ${z12c.msg} »`);

  // R8. Fichier reçu de 0 octet (légitime) : réussite relue, jamais retiré ; échec : retiré ;
  // tardif avec retrait refusé (écriture ouverte) : réussite annoncée.
  await ev(`(async () => { const el = ${EL}; const f = el._file;
    const vide = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    el._file = { blob: new Blob([]), info: { ...f.info, size: 0 }, check: { ...f.check, sha256: vide }, saved: false };
    el._renderKey = null; el._render(); })()`);
  await cliquer("save");
  await finSauvegarde(6000);
  const z8a = await etatSauvegarde(100);
  await ev(`${EL}._saveLimits.stallMs = 1000`);
  await retenir("z8");
  await cliquer("save");
  await finSauvegarde(8000);
  const z8b = await etatSauvegarde(0);
  await relache.get("z8")();
  const z8c = await etatSauvegarde(500);
  await ev(`${EL}._saveLimits.stallMs = 60000`);
  R(8, /enregistré et relu/.test(z8a.msg) && z8a.h?.size === 0 && !z8a.h?.removed && z8a.last?.result === "saved"
    && /n'a pas abouti/.test(z8b.msg) && /enregistré et relu/.test(z8c.msg) && !z8c.h?.removed,
    `fichier de 0 octet : « ${z8a.msg} » (retiré ${z8a.h?.removed}) ; bloqué : « ${z8b.msg} » (${z8b.last?.emptyFile}) ; tardif : « ${z8c.msg} » (retiré ${z8c.h?.removed})`);

  // R5. reset() pendant l'enregistrement : rien d'annoncé ensuite, aucun écouteur ni minuteur gardé.
  await retenir("z5");
  await cliquer("save");
  const z5a = await etatSauvegarde(300);
  await ev(`${EL}.reset()`);
  const ec5 = await ecouteursPage();
  await relache.get("z5")();
  const z5b = await ev(`(async () => { await new Promise(r => setTimeout(r, 600)); const el = ${EL};
    return { state: el.state, saving: !!el._saving, text: el.shadowRoot.querySelector(".panel").textContent }; })()`);
  R(5, z5a.saving && z5b.state === "idle" && !z5b.saving && !/enregistr/i.test(z5b.text) && ec5 === base,
    `reset() pendant l'enregistrement : état ${z5b.state}, panneau « ${z5b.text.slice(0, 60)} », écouteurs ${ec5} (base ${base})`);

  // R11. Téléchargement puis « Recevoir un autre fichier » aussitôt : confirmation douce (la page ne
  // sait pas si le téléchargement a abouti) ; après confirmation, adresse blob: PAS rendue tout de
  // suite (Firefox et Safari peuvent lire le fichier après le clic).
  await ev(`(() => { if (!window.__revokes) { window.__revokes = []; const r = URL.revokeObjectURL.bind(URL);
    URL.revokeObjectURL = (u) => { window.__revokes.push(u); r(u); }; } })()`);
  const e11r = await recevoirDeNouveau();
  await ev(`${EL}.setAttribute("save", "download")`);
  await dormir(1100);
  const fin11 = telecharges.attendre(15000);
  await cliquer("save");
  const url11 = await ev(`${EL}._file && ${EL}._file.url`);
  await cliquer("another");
  const z11 = await ev(`(async () => { await new Promise(r => setTimeout(r, 100)); const el = ${EL};
    return { state: el.state, confirm: !!el.shadowRoot.querySelector('[data-act="discard"]'), file: !!el._file, text: el.shadowRoot.querySelector(".panel").textContent }; })()`);
  const etat11 = await fin11;
  if (z11.confirm) await cliquer("discard");
  const z11b = await ev(`(async () => { await new Promise(r => setTimeout(r, 1000)); const el = ${EL};
    return { state: el.state, file: !!el._file, revoked: window.__revokes.includes(${JSON.stringify(url11)}) }; })()`);
  R(11, e11r === "received" && etat11 === "completed" && z11.confirm && z11.file && z11.state === "received" && /ne peut pas savoir s'il a abouti/.test(z11.text)
    && !z11b.file && z11b.state !== "received" && !!url11 && !z11b.revoked,
    `téléchargement puis « Recevoir un autre fichier » : confirmation douce ${z11.confirm}, fichier gardé ${z11.file} ; confirmé : fichier oublié, état ${z11b.state}, adresse blob: rendue 1 s après : ${z11b.revoked} ; téléchargement Chrome ${etat11}`);

  // R6. Élément retiré pendant le sélecteur : fichier vide créé par le sélecteur retiré, rien d'annoncé.
  const e6r = await recevoirDeNouveau();
  await installerFauxEtendu();
  await ev(`window.__sel.delai = 800`);
  await dormir(1100);
  await cliquer("save");
  const z6 = await ev(`(async () => { const el = ${EL}; const parent = el.parentNode;
    await new Promise(r => setTimeout(r, 200)); el.remove();
    await new Promise(r => setTimeout(r, 1500));
    const P = window.__sel; const h = P.files[P.files.length - 1];
    const out = { appels: P.appels, fichiers: P.files.length, removed: h ? h.removed : null, saving: !!el._saving, picking: el._picking };
    parent.append(el); await el._ensureEngine(); out.reinsere = el.state; return out; })()`);
  const ec6 = await ecouteursPage();
  R(6, z6.appels === 1 && z6.removed === true && !z6.saving && !z6.picking && z6.reinsere === "idle",
    `après réception ${e6r} : élément retiré pendant le sélecteur : fichier vide retiré ${z6.removed}, enregistrement ${z6.saving}, réinséré ${z6.reinsere} ; écouteurs ${ec6}`);
  await ev(`window.__sel.delai = 0`);

  // o. Fichier remis par le moteur avec une empreinte différente du manifeste (message simulé) :
  // état d'erreur, et la propriété `file` ne rend jamais ce Blob.
  const ro = await ev(`(async () => { const el = ${EL}; await el._ensureEngine();
    el._worker.onmessage({ data: { t: "file", sid: el._sid, info: { name: "x", safe_name: "x", size: 1 },
      check: { verified: false, bytes: 1, sha256: "00" }, blob: new Blob(["x"]) } });
    await new Promise(r => setTimeout(r, 200));
    return { state: el.state, file: el.file }; })()`);
  controle(ro.state === "error" && ro.file === null, `[o] fichier remis non vérifié : état ${ro.state}, propriété file ${ro.file === null ? "nulle" : "NON NULLE"}`);
  await ev(`${EL}.reset()`);
  await ev(`${EL}.setAttribute("save", "download")`);

  if (!seul) { // sections 7 à 14 : sautées avec --seul-enregistrement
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

    // 12 ter. Miroir selon la caméra (facingMode SIMULÉ sur la piste de la fausse caméra) : l'image seule est
    // retournée ; cadre symétrique, consigne lisible.
    {
      const vues = [];
      for (const f of ["user", "environment", null]) {
        await ev(`(() => { const p = MediaStreamTrack.prototype; window.__gs = window.__gs || p.getSettings; const v = ${JSON.stringify(f)};
          p.getSettings = function () { const s = { ...window.__gs.call(this) }; if (v) s.facingMode = v; else delete s.facingMode; return s; }; })()`);
        await cliquer("open");
        const e = await attendreEtat(["question", "error"], 60000);
        vues.push(await ev(`(() => { const sr = ${EL}.shadowRoot, t = (q) => getComputedStyle(sr.querySelector(q)).transform;
          const c = sr.querySelector(".frame").getBoundingClientRect(), z = sr.querySelector(".stage").getBoundingClientRect();
          return { e: "${e}", video: t("video"), cadre: t(".frame"), consigne: t(".aim"), ecart: Math.abs((c.left - z.left) - (z.right - c.right)) }; })()`));
        await cliquer("stop");
        await ev(`${EL}.reset()`);
      }
      await ev(`MediaStreamTrack.prototype.getSettings = window.__gs`);
      const m = vues.map((v) => v.video.startsWith("matrix(-1"));
      controle(vues.every((v) => v.e === "question" && v.cadre === "none" && !v.consigne.startsWith("matrix(-1") && v.ecart < 1) && m.join() === "true,false,true",
        `aperçu en miroir : caméra frontale ${m[0]}, arrière ${m[1]}, sans indication sur un ordinateur ${m[2]} ; question atteinte à chaque fois, consigne non retournée, cadre centré`);
    }

    // 12 bis. Réglages d'une webcam SIMULÉE : plages relevées par le propriétaire le 2026-12-30 (Chrome sous
    // Windows), posées sur la piste de la fausse caméra ; l'image ne change pas. Accroche réelle, sur la vidéo ; les
    // autres passages (page masquée, mémoire, caméra muette) sont dans tools/web_rx_webcam.mjs.
    {
      await ev(`(() => {
        window.__uad = Object.getOwnPropertyDescriptor(Navigator.prototype, "userAgentData");
        Object.defineProperty(navigator, "userAgentData", { value: { mobile: false, platform: "Windows" }, configurable: true });
        window.__webcam = { journal: [], refuser: () => false, poser(tr) {
          const w = this; w.journal = [];
          w.etat = { exposureMode: "continuous", exposureTime: 156.25, exposureCompensation: 64, whiteBalanceMode: "continuous", colorTemperature: 4600 };
          const caps = tr.getCapabilities.bind(tr), set = tr.getSettings.bind(tr), stop = tr.stop.bind(tr);
          tr.getCapabilities = () => ({ ...caps(), exposureMode: ["continuous", "manual"], exposureTime: { min: 39.0625, max: 10000, step: 39.0625 },
            exposureCompensation: { min: 0, max: 128, step: 1 }, whiteBalanceMode: ["continuous", "manual"], colorTemperature: { min: 2800, max: 6500, step: 10 } });
          tr.getSettings = () => ({ ...set(), ...w.etat });
          tr.applyConstraints = async (c) => { const a = c.advanced[0];
            if (tr.readyState !== "live") throw new DOMException("piste éteinte", "InvalidStateError");
            await new Promise(r => setTimeout(r, 20));
            if (w.refuser(a)) { w.journal.push("refus " + JSON.stringify(a)); throw new DOMException("refus simulé", "OverconstrainedError"); }
            // L'automatisme rendu reprend sa pose.
            Object.assign(w.etat, a, a.exposureMode === "continuous" ? { exposureTime: 156.25 } : {}); w.journal.push(JSON.stringify(a)); };
          tr.stop = () => { if (tr.readyState === "live") w.journal.push("éteinte"); stop(); };
        } };
      })()`);
      const POSE = '{"exposureMode":"manual","exposureTime":78.125}';
      const GAIN = '{"exposureCompensation":128}';
      const BLANCS = '{"whiteBalanceMode":"manual","colorTemperature":4600}';
      const RENDU = '{"exposureMode":"continuous","exposureCompensation":64,"whiteBalanceMode":"continuous"}';
      /** Ouvre, attend la question et `n` lignes au journal, arrête, attend l'extinction. */
      const essai = async (avant, n) => {
        await ev(`${EL}.reset(); ${avant}`);
        await cliquer("open");
        await attendreEtat(["question", "error"], 60000);
        return ev(`(async () => { const el = ${EL}, w = window.__webcam; const tr = window.__streams.at(-1).getVideoTracks()[0];
          const jusqua = async (f, ms) => { const fin = performance.now() + ms; while (!f() && performance.now() < fin) await new Promise(r => setTimeout(r, 10)); };
          await jusqua(() => w.journal.length >= ${n}, 8000); await new Promise(r => setTimeout(r, 200));
          const pendant = [...w.journal]; const regles = { ...w.etat };
          const t0 = performance.now(); el.stop(); const etat = el.state;
          await jusqua(() => tr.readyState === "ended", 3000);
          return { pendant, regles, etat, ms: Math.round(performance.now() - t0), piste: tr.readyState, fin: w.journal.slice(pendant.length), apres: { ...w.etat }, d: el.diagnostics.camera.locks }; })()`, 80000);
      };
      const w1 = await essai("", 3);
      controle(JSON.stringify(w1.pendant) === JSON.stringify([POSE, GAIN, BLANCS]) && w1.d.webcam.exposureTime === 78.125 && w1.d.before.exposureCompensation === 64,
        `webcam simulée, écran accroché : pose de 7,8 ms, gain au maximum, blancs figés (${w1.pendant.join(" ; ")})`);
      controle(w1.etat === "stopped" && JSON.stringify(w1.fin) === JSON.stringify([RENDU, "éteinte"]) && w1.apres.exposureMode === "continuous" && w1.apres.exposureCompensation === 64 && w1.piste === "ended",
        `« Arrêter » : réglages rendus d'un seul appel, PUIS caméra éteinte, en ${w1.ms} ms (${w1.fin.join(" ; ")})`);
      const w2 = await essai("window.__webcam.refuser = (a) => a.exposureTime === 78.125 || Object.values(a).filter((v) => v === 'continuous').length > 1;", 4);
      controle(w2.pendant[0] === `refus ${POSE}` && w2.pendant[1] === '{"exposureMode":"continuous"}' && w2.pendant[2] === '{"exposureMode":"manual","exposureTime":156.25}' && !w2.pendant.includes(GAIN)
        && w2.fin.length === 4 && w2.fin[0].startsWith("refus") && w2.fin.at(-1) === "éteinte" && w2.apres.exposureMode === "continuous" && w2.apres.whiteBalanceMode === "continuous",
        `pose refusée : origine redemandée (le refus peut avoir eu un effet), pose courante figée, gain laissé ; rendus un par un, puis caméra éteinte (${[...w2.pendant, ...w2.fin].join(" ; ")})`);
      // Écran perdu deux fois juste après la pose et le gain de webcam : abandonnés (états remis au composant).
      await ev(`window.__webcam.refuser = () => false; ${EL}.reset()`);
      await cliquer("open");
      await attendreEtat(["question", "error"], 60000);
      const w6 = await ev(`(async () => { const el = ${EL}, w = window.__webcam; const pause = (ms) => new Promise(r => setTimeout(r, ms));
        const vrai = el._worker.onmessage; let accroche = true;
        el._worker.onmessage = (e) => { if (e.data.status) e.data.status.locked_recently = accroche; vrai(e); };
        for (let i = 0; i < 2; i += 1) { accroche = true; await pause(2000); accroche = false; await pause(3600); }
        accroche = true; await pause(2000);
        el._worker.onmessage = vrai; const out = { journal: [...w.journal], events: el.diagnostics.camera.locks.events, samples: el.diagnostics.samples };
        el.stop(); return out; })()`, 40000);
      controle(w6.journal.filter((l) => l === POSE).length === 2 && w6.journal.at(-2) === '{"exposureMode":"manual","exposureTime":156.25}' && w6.events.some((e) => /abandonnés/.test(e)),
        `écran perdu deux fois juste après ces réglages : abandonnés, l'automatisme est figé ensuite (${w6.journal.length} appels)`);
      controle(w6.samples.rows.length >= 1 && w6.samples.rows.every((l) => l.split(" ").length === w6.samples.columns.split(" ").length),
        `relevé périodique du diagnostic : « ${w6.samples.columns} » : ${w6.samples.rows.join(" | ")}`);
      await ev(`${EL}.reset(); window.__webcam = null; delete navigator.userAgentData;`);
    }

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
  }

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

  if (!seul) { // sections 16 à 19 : sautées avec --seul-enregistrement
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

    // 20. Présentation : hauteur du contenu, aucun défilement intérieur (sauf le texte du diagnostic), action principale
    // unique et dans la fenêtre, rien qui bouge quand l'étape change ou qu'un message paraît.
    for (const [L, H, mobile] of [[1366, 647, false], [390, 844, true]]) {
      await s("Emulation.setDeviceMetricsOverride", { width: L, height: H, deviceScaleFactor: 1, mobile });
      await s("Page.navigate", { url: `${origine}/site/recevoir.html` });
      await ev(`(async () => { for (let i = 0; i < 200 && document.readyState !== "complete"; i++) await new Promise(r => setTimeout(r, 25));
        await customElements.whenDefined("vorqalux-receiver"); await ${EL}._ensureEngine(); })()`);
      const vues = [];
      const voir = async (nom) => vues.push(await ev(`(() => { const el = ${EL}, sr = el.shadowRoot; ${EL}.scrollIntoView({ block: "start" });
        const vu = (n) => n.checkVisibility({ contentVisibilityAuto: true }); const z = el.getBoundingClientRect();
        const bs = [...sr.querySelectorAll("button")].filter(vu); const fort = bs.filter((b) => !b.classList.length), q = (fort[0] || sr.querySelector(".stop")).getBoundingClientRect();
        return { nom: "${nom}", etat: el.state, h: Math.round(z.height), forts: fort.length, dedans: q.top >= 0 && q.bottom <= innerHeight, y: Math.round(q.top - z.top), apercu: Math.round(sr.querySelector(".stage").getBoundingClientRect().height),
          stop: vu(sr.querySelector(".stop")) ? Math.round(sr.querySelector(".stop").getBoundingClientRect().top - z.top) : null, large: document.documentElement.scrollWidth <= innerWidth,
          defile: [...sr.querySelectorAll("*")].filter((n) => vu(n) && /auto|scroll/.test(getComputedStyle(n).overflowY)).map((n) => n.localName) }; })()`));
      await voir("avant");
      await ev(`(() => { const el = ${EL}; el._message = { text: "Un message qui paraît après coup.", err: true }; el._debt = true; el._render(); })()`);
      await voir("message");
      await ev(`(() => { const el = ${EL}; el._message = null; el._debt = false; el._render(); })()`);
      await cliquer("open");
      await attendreEtat(["searching", "question"], 30000);
      await voir("camera");
      await attendreEtat(["question", "error"], 60000);
      await voir("question");
      await cliquer("accept", 0, 900);
      await attendreEtat(["receiving", "received"], 20000);
      await voir("reception");
      await attendreEtat(["received", "error"], 120000);
      await voir("recu");
      await ev(`${EL}.shadowRoot.querySelector("summary").click()`);
      await voir("diagnostic");
      const parNom = Object.fromEntries(vues.map((v) => [v.nom, v])); const live = vues.filter((v) => v.stop !== null);
      const suite20 = ["avant", "camera", "question", "reception"].map((n) => parNom[n].h);
      controle(vues.every((v) => v.large && v.dedans && v.forts <= 1 && v.defile.join() === (v.nom === "diagnostic" ? "pre" : "")) && new Set(vues.map((v) => v.apercu)).size === 1
        && new Set(live.map((v) => v.stop)).size === 1 && parNom.avant.y === parNom.message.y && Math.max(...suite20) - Math.min(...suite20) <= 2,
        `présentation à ${L} × ${H} : aucun défilement intérieur sauf le diagnostic ouvert, au plus une action principale, toujours dans la fenêtre ; aperçu ${parNom.avant.apercu} px partout, « Arrêter » immobile, `
        + `bouton à la même place quand un message paraît (${parNom.avant.y} et ${parNom.message.y} px), hauteur ${suite20.join(", ")} px de l'ouverture à la réception ; ${vues.map((v) => `${v.nom} ${v.h}`).join(", ")}`);
    }
    // Texte long : replié dans la page, déplié à la demande, sans défilement intérieur.
    const r20 = await ev(`(() => { const el = ${EL}, base = el._file; el._file = { ...base, delivered: { kind: "text", shown: "Une ligne assez longue pour être repliée. ".repeat(80), cut: false } };
      el._renderKey = null; el._render(); const p = el.shadowRoot.querySelector(".panel"), t = p.querySelector(".text"), b = p.querySelector('[data-act="unfold"]');
      const a = [t.clientHeight, b.hidden, b.textContent, b.getAttribute("aria-expanded")]; b.click(); const c = [t.clientHeight >= t.scrollHeight, b.textContent, b.getAttribute("aria-expanded")];
      const o = getComputedStyle(t).overflowY; b.click(); return { a, c, o, fin: t.clientHeight, forts: [...p.querySelectorAll("button")].filter((x) => !x.classList.length).map((x) => x.dataset.act) }; })()`);
    // Même texte, court en largeur, long une fois l'écran tourné ; hauteur fixée par la page ; conseil dit une fois ; lignes jetées du relevé.
    const tourne = async (w) => { await s("Emulation.setDeviceMetricsOverride", { width: w, height: 740, deviceScaleFactor: 1, mobile: true });
      return ev(`(async () => { await new Promise((r) => setTimeout(r, 300)); const p = ${EL}.shadowRoot.querySelector(".panel"), t = p.querySelector(".text"); return { coupe: t.scrollHeight > t.clientHeight + 1, bouton: !p.querySelector('[data-act="unfold"]').hidden }; })()`); };
    await ev(`(() => { const el = ${EL}; el._file = { ...el._file, delivered: { kind: "text", shown: "Une ligne assez longue. ".repeat(14), cut: false } }; el._renderKey = null; el._render(); })()`);
    const rot = [await tourne(740), await tourne(360), await tourne(740)];
    controle(!rot[0].coupe && !rot[0].bouton && rot[1].coupe && rot[1].bouton && !rot[2].coupe && !rot[2].bouton,
      `texte qui tient à 740 px de large et plus à 360 : « Tout afficher » paraît quand l'écran tourne, disparaît au retour (${JSON.stringify(rot)})`);
    const r21 = await ev(`(async () => { const el = ${EL}, sr = el.shadowRoot;
      const libre = el.getBoundingClientRect().height; el.style.height = "200px"; const bas = sr.querySelector("details").getBoundingClientRect().bottom - el.getBoundingClientRect().bottom; const fixe = el.getBoundingClientRect().height; el.style.height = "";
      const live = sr.querySelector(".sr"), dits = [], mo = new MutationObserver(() => dits.push(live.textContent)); mo.observe(live, { childList: true });
      const etat = el._state, st = el._status; el._state = "receiving"; el._said.clear(); for (const n of ["far", "good", "far", "near", "far", "poor", "near"]) { el._gauge.level = n; el._render(); await 0; } mo.disconnect(); el._state = etat; el._gauge.reset(); el._render();
      const d = el._diag, garde = d.samples; const l = (f, shown = null, advice = []) => ({ line: "x", shown, advice: new Set(advice), sums: { type: "c6:0", frames: f, scale: f * f, clean: f, rms: 0, cells: f, agreeing: f } });
      d.samples = Array.from({ length: 40 }, (_, i) => l(10 * (i + 1), "good", i === 0 ? ["near"] : i === 3 ? ["far"] : [])); const suite = [d.nextSample, d.sampleMs]; d.nextSample = 0;
      el._worker.onmessage({ data: { t: "done", sid: el._sid, skipped: true, status: st } }); const lignes = el.diagnostics.samples.rows.slice(0, 3); d.samples = garde; [d.nextSample, d.sampleMs] = suite;
      // Caméra 720p, état « recherche » : écran accroché et trop près, puis plus accroché.
      const res = el._lowRes, vu = (n) => !!n && n.checkVisibility(); el._state = "searching"; el._lowRes = [1280, 720];
      const etape = (locked_recently) => { el._status = { ...st, phase: "searching", locked_recently }; el._gauge.level = "near"; el._render(); const p = sr.querySelector(".low"), r = sr.querySelector(".read");
        sr.querySelector(".stage").classList.add("live"); const v = { bas: vu(p) ? p.textContent : "", ligne: vu(r) ? r.textContent : "" }; sr.querySelector(".stage").classList.remove("live"); return v; };
      const faible = [etape(false), etape(true)]; el._state = etat; el._status = st; el._lowRes = res; el._gauge.reset(); el._render();
      return { libre, fixe, bas, dits, lignes, faible }; })()`);
    controle(Math.abs(r21.fixe - r21.libre) < 1 && r21.bas <= 1, `hauteur de 200 px fixée par la page : l'élément garde celle de son contenu (${Math.round(r21.fixe)} px), rien ne passe sous la suite`);
    controle(r21.dits.filter((t) => /Rapprochez la caméra/.test(t)).length === 1 && r21.dits.filter((t) => /Éloignez un peu/.test(t)).length === 1 && !r21.dits.some((t) => /Lecture : (bonne|moyenne|mauvaise)$/.test(t)), `chaque conseil de distance dit une seule fois aux lecteurs d'écran, les niveaux jamais (${JSON.stringify(r21.dits)})`);
    controle(r21.lignes.join("|") === "x 20 0 1 0 good near|x 60 0 1 0 good far|x 100 0 1 0 good -", `relevé éclairci : moyennes et conseils parus couvrent tout l'intervalle depuis la ligne gardée d'avant, niveau affiché en clair (${r21.lignes.join(" | ")})`);
    controle(/Rapprochez-vous/.test(r21.faible[0].bas) && !r21.faible[0].ligne && !r21.faible[1].bas && /Éloignez un peu/.test(r21.faible[1].ligne),
      `caméra 1280 × 720 : « Rapprochez-vous » affiché avant l'accroche, caché dès l'accroche, jamais avec « Éloignez » (${JSON.stringify(r21.faible)})`);
    controle(!r20.a[1] && r20.a[2] === "Tout afficher" && r20.a[3] === "false" && r20.c[0] && r20.c[1] === "Réduire" && r20.c[2] === "true" && r20.o === "visible" && r20.fin === r20.a[0] && r20.forts.join() === "copy-received",
      `texte long : replié (${r20.a[0]} px), « Tout afficher » puis « Réduire », aucun défilement intérieur ; « Copier » seule action principale`);
  }
  } // suite
  console.log(`navigateur ${nav} ; vidéo ${video} (${info.camera.join("x")}, trame ${info.frame.join("x")}, M ${info.module}, ${info.program})`);
} catch (e) {
  console.log(`ÉCHEC  ${e.stack || e.message}`);
  code = 1;
} finally {
  try { ws.close(); } catch { /* fermé */ }
  proc.kill();
  serveur.close();
  cible.close();
  await new Promise((r) => setTimeout(r, 700));
  for (const d of [profil, telechargements]) { try { rmSync(d, { recursive: true, force: true }); } catch { /* verrou */ } }
}
if (echecs > 0) code = 1;
if (telechargementsEtrangers.size) console.log(`NOTE   téléchargements que la page n'a pas demandés, écartés : ${[...telechargementsEtrangers.values()].map((t) => `« ${t.nom} » (${t.url})`).join(", ")}`);
if (plantages.length) console.log(`NOTE   services de Chrome plantés pendant le contrôle : ${plantages.join(" | ")}`);
console.log(code === 0 ? "web_rx_page : tout passe ; code 0" : `web_rx_page : ${echecs} écart(s) ; code ${code}`);
process.exit(code);
