// Réglages d'une webcam par le récepteur Web : chaque passage de la machine d'états de
// web/receiver/README.md § 4 (« Webcam : ce qui est changé et comment c'est rendu »), et image en attente,
// dans un navigateur SANS TÊTE (Chrome ou Edge) avec la caméra factice de Chromium. Rien n'est affiché.
//
//   node tools/web_rx_webcam.mjs DOSSIER_DIST [NAVIGATEUR]
//
// Deux caméras :
//   native : la caméra factice de Chromium, qui a une pose et une mise au point réglables ; les demandes
//     passent par le vrai navigateur, qui refuse celles d'une page masquée (onglet réellement masqué) ;
//   simulée : les réglages de la même piste sont remplacés par ceux d'une webcam sous Windows (plages
//     relevées le 2026-12-30) qui GARDE ce qu'on lui a mis après l'extinction, la fermeture de l'onglet et le
//     rechargement, comme un vrai pilote d'après les sources de Chromium ; elle refuse aussi une page masquée.
//     Sur demande (`__regle`) : gain mené par l'automatisme, réglage appliqué mais annoncé refusé, pose
//     appliquée de travers, caméra prise par un autre programme, réponse absente ou lente.
// La règle propre à vorqalux.com est jouée sur http://essai.vorqalux.com, mené à ce contrôle : rien ne sort du
// poste.
// L'écran émetteur n'est pas filmé : le composant réel reçoit les états de son Worker avec « écran accroché ».
// Code de retour : 0 si tout passe, 1 sinon, 2 si le navigateur ou le paquet manque.
import { createServer } from "node:http";
import { readFileSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { join, extname, normalize } from "node:path";
import { tmpdir } from "node:os";
import { spawn } from "node:child_process";

const [dist, navArg] = process.argv.slice(2);
const nav = [navArg, "C:/Program Files/Google/Chrome/Application/chrome.exe", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser", "/snap/bin/chromium"].filter(Boolean).find((c) => existsSync(c));
if (!dist || !existsSync(join(dist, "vorqalux-receiver.html"))) {
  console.error("usage : node tools/web_rx_webcam.mjs DOSSIER_DIST [NAVIGATEUR]");
  process.exit(2);
}
if (!nav) { console.error("aucun navigateur sans tête trouvé (Chrome ou Edge) : NOT RUN"); process.exit(2); }

let echecs = 0;
const controle = (ok, message) => { console.log(`${ok ? "OK    " : "ÉCHEC "} ${message}`); if (!ok) echecs += 1; };
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const j = JSON.stringify;

const CSP = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; frame-ancestors 'none'";
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".wasm": "application/wasm" };
const serveur = createServer((req, res) => {
  const chemin = normalize(new URL(req.url, "http://x").pathname).replace(/^[\\/]+/, "");
  const f = join(dist, chemin);
  if (!f.startsWith(normalize(dist)) || !existsSync(f) || chemin === "") { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { "content-type": TYPES[extname(f)] || "application/octet-stream", "content-security-policy": CSP, "permissions-policy": "camera=(self)" });
  res.end(readFileSync(f));
});
await new Promise((r) => serveur.listen(0, "127.0.0.1", r));
const origine = `http://127.0.0.1:${serveur.address().port}`;
const origineSite = `http://essai.vorqalux.com:${serveur.address().port}`;

const profil = mkdtempSync(join(tmpdir(), "vq-web-rx-cam-"));
const proc = spawn(nav, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profil}`, "--no-first-run", "--no-default-browser-check",
  "--disable-extensions", "--disable-sync", "--disable-background-networking", "--lang=fr-FR", "--use-fake-device-for-media-stream=device-count=2",
  "--host-resolver-rules=MAP * 127.0.0.1", `--unsafely-treat-insecure-origin-as-secure=${origineSite}`,
  // Sans cette option, le service de capture de ce Chrome plantait un essai sur deux ou trois (poste Windows).
  "--disable-gpu", "--autoplay-policy=no-user-gesture-required", "--window-size=1000,900", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const wsUrl = await new Promise((res, rej) => {
  let tampon = "";
  const t = setTimeout(() => rej(new Error("DevTools : pas d'adresse")), 30000);
  proc.stderr.on("data", (d) => { tampon += d; const m = tampon.match(/DevTools listening on (ws:\/\/\S+)/); if (m) { clearTimeout(t); res(m[1]); } });
});
const ws = new WebSocket(wsUrl);
await new Promise((r, k) => { ws.onopen = r; ws.onerror = k; });
let id = 0;
const attente = new Map();
const erreurs = [];
ws.onmessage = (e) => {
  const m = JSON.parse(e.data);
  if (m.id && attente.has(m.id)) { attente.get(m.id)(m); attente.delete(m.id); return; }
  if (m.method === "Runtime.exceptionThrown") erreurs.push(m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text);
};
const cdp = (method, params = {}, sessionId) => new Promise((res, rej) => {
  id += 1;
  attente.set(id, (m) => (m.error ? rej(new Error(`${method} : ${m.error.message}`)) : res(m.result)));
  ws.send(j({ id, method, params, sessionId }));
});

/** Posé dans chaque page avant ses scripts : journal, et webcam simulée si localStorage.__sim est là. */
const INJECTION = `(() => {
  const lire = (k, d) => { try { const v = localStorage.getItem(k); return v === null ? d : JSON.parse(v); } catch { return d; } };
  window.__gum = 0; window.__j = []; window.__pistes = [];
  const sim = lire("__sim", null);
  if (sim) Object.defineProperty(navigator, "userAgentData", { value: sim.hote, configurable: true });
  if (sim && sim.jour) { const v = Date.now, d = sim.jour - v(); Date.now = () => v() + d; }
  if (sim && sim.nonAutorisee) navigator.permissions.query = async () => ({ state: "prompt" }); // avant la demande
  if (sim && sim.sansStockage) { // refusé au composant seulement : la simulation garde le sien
    const vrai = Storage.prototype.setItem;
    Storage.prototype.setItem = function (k, v) { if (k.startsWith("vorqalux") && !window.__libre) throw new DOMException("plein", "QuotaExceededError"); vrai.call(this, k, v); };
  }
  if (!navigator.mediaDevices) return;
  const g = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
  navigator.mediaDevices.getUserMedia = async (c) => { window.__gum += 1; const r = lire("__regle", {});
    if (r.prise && window.__gum <= (r.prises || 1e9)) throw new DOMException("prise", r.prise); // autre programme, ou autorisation retirée
    const st = await g(c); poser(st.getVideoTracks()[0]); return st; };
  const memoire = () => localStorage.getItem("vorqalux-receiver-cameras") || "";
  function poser(tr) {
    window.__pistes.push(tr);
    const note = (t) => window.__j.push(t);
    const caps = tr.getCapabilities.bind(tr), set = tr.getSettings.bind(tr), vrai = tr.applyConstraints.bind(tr), stop = tr.stop.bind(tr);
    const pilote = () => lire("__pilote", null);
    if (sim) {
      tr.getCapabilities = () => ({ ...caps(), focusMode: undefined, exposureMode: ["continuous", "manual"], exposureTime: { min: 39.0625, max: 10000, step: 39.0625 },
        exposureCompensation: { min: 0, max: 128, step: 1 }, whiteBalanceMode: ["continuous", "manual"], colorTemperature: { min: 2800, max: 6500, step: 10 } });
      tr.getSettings = () => ({ ...set(), focusMode: undefined, ...pilote(),
        // Gain mené par l'automatisme tant que la pose est automatique.
        ...(lire("__regle", {}).gainVivant && pilote().exposureMode === "continuous" ? { exposureCompensation: lire("__regle", {}).gainVivant } : {}) });
    }
    tr.applyConstraints = async (c) => {
      const a = c.advanced[0]; const quoi = JSON.stringify(a);
      // Un réglage qui n'est pas un retour à l'automatisme n'est demandé que caméra déjà en mémoire.
      const ecrit = Object.keys(a).some((k) => memoire().includes('"' + k + '"') && memoire().includes('"changed"')) ? "" : " SANS MÉMOIRE";
      const r = lire("__regle", {});
      try {
        if (!sim) await vrai(c);
        else {
          if (r.muet) { note("muet " + quoi); return new Promise(() => {}); }
          await new Promise((f) => setTimeout(f, r.lent || 20));
          if (tr.readyState !== "live") throw new DOMException("éteinte", "OperationError");
          if (document.visibilityState !== "visible" || (r.refus && quoi.includes(r.refus)) || (r.groupe && Object.keys(a).length > 2)) throw new DOMException("refus", "UnknownError");
          if (!r.menteur) localStorage.setItem("__pilote", JSON.stringify({ ...pilote(), ...a, ...(a.exposureMode === "continuous" ? { exposureTime: 156.25 } : {}),
            ...(r.derive && a.exposureMode === "manual" ? { exposureTime: a.exposureTime * r.derive } : {}) }));
          if (r.appliquePuisRefuse && quoi.includes(r.appliquePuisRefuse)) throw new DOMException("refus après effet", "UnknownError");
        }
        note("ok " + quoi + ecrit);
      } catch (e) { note("refus " + document.visibilityState + " " + quoi); throw e; }
    };
    tr.stop = () => { if (tr.readyState === "live") note("éteinte"); stop(); };
  }
})();`;

const EL = `document.querySelector("vorqalux-receiver")`;
/** Onglet neuf sur la page de démonstration (ou sur l'adresse donnée). */
async function onglet(url = `${origine}/vorqalux-receiver.html`, fenetre = false) {
  const { targetId } = await cdp("Target.createTarget", { url: "about:blank", ...(fenetre ? { newWindow: true } : {}) });
  const { sessionId } = await cdp("Target.attachToTarget", { targetId, flatten: true });
  const s = (m, p) => cdp(m, p, sessionId);
  await s("Runtime.enable");
  await s("Page.enable");
  await s("Page.addScriptToEvaluateOnNewDocument", { source: INJECTION });
  const ev = async (expr, timeout = 60000) => {
    const r = await s("Runtime.evaluate", { expression: `(async () => (${expr}))()`, awaitPromise: true, returnByValue: true, timeout });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  const jusqua = async (expr, ms = 15000) => {
    const fin = Date.now() + ms;
    for (;;) { if (await ev(expr)) return true; if (Date.now() > fin) return false; await pause(50); }
  };
  const p = { targetId, s, ev, jusqua,
    async charger() {
      await s("Page.navigate", { url });
      await jusqua(`document.readyState === "complete" && !!customElements.get("vorqalux-receiver") && !!${EL} && ["idle", "unsupported"].includes(${EL}.state)`);
      // Petite image : ces contrôles ne lisent pas l'écran émetteur.
      if (await ev(`${EL}.state === "idle"`)) await ev(`(${EL}.setAttribute("resolution", "720"), ${EL}._ensureEngine().then(() => true))`);
      await pause(200); // lecture de la mémoire
    },
    /** Onglet mis au premier plan, et visible depuis 0,6 s : une autre activation peut encore arriver. */
    async activer() {
      for (let suite = 0, i = 0; suite < 6 && i < 100; i += 1) {
        if (await ev(`document.visibilityState === "visible"`)) { suite += 1; await pause(100); continue; }
        suite = 0;
        await cdp("Target.activateTarget", { targetId });
        await s("Page.bringToFront");
        await pause(100);
      }
    },
    async cliquer(act) {
      const r = await ev(`(() => { const b = ${EL}.shadowRoot.querySelector('[data-act="${act}"]'); if (!b) return null; b.scrollIntoView({ block: "center" });
        const q = b.getBoundingClientRect(); return [q.left + q.width / 2, q.top + q.height / 2]; })()`);
      if (!r) throw new Error(`bouton « ${act} » absent (état ${await ev(`${EL}.state`)})`);
      for (const type of ["mousePressed", "mouseReleased"]) await s("Input.dispatchMouseEvent", { type, x: r[0], y: r[1], button: "left", clickCount: 1 });
    },
    /** « Ouvrir » (ou « Reprendre »), écran dit accroché ; attend que \`n\` réglages soient demandés. */
    async ouvrir(n = 0, accroche = true) {
      await ev(`(window.__j = [], window.__accroche = ${accroche}, 1)`);
      await p.cliquer("open");
      await jusqua(`!!${EL}._track`);
      await ev(`(() => { const el = ${EL}; if (el.__pose === el._worker) return 1; const vrai = el._worker.onmessage; el.__pose = el._worker;
        el._worker.onmessage = (e) => { if (e.data.status) e.data.status.locked_recently = window.__accroche; vrai(e); }; return 1; })()`);
      if (n) { await jusqua(`window.__j.length >= ${n}`); await pause(150); }
      return p.journal();
    },
    journal: () => ev("[...window.__j]"),
    /** Attend l'extinction de toutes les pistes et la fin du rétablissement. */
    async eteinte() { const t = Date.now(); await jusqua(`window.__pistes.every((t) => t.readyState === "ended") && !${EL}._restoring`); await pause(100); return Date.now() - t; },
    vue: () => ev(`(() => { const r = ${EL}.shadowRoot; return { etat: ${EL}.state, dette: !!r.querySelector('[data-act="restore-camera"]'), garde: r.querySelector(".keep").hidden ? "" : r.querySelector(".keep").textContent, texte: r.querySelector(".panel").textContent, gum: window.__gum }; })()`),
    async reparer() { await p.cliquer("restore-camera"); await p.jusqua(`!${EL}._repairing`); await pause(250); },
    fermer: () => cdp("Target.closeTarget", { targetId }) };
  await cdp("Target.activateTarget", { targetId });
  await p.activer();
  await p.charger();
  return p;
}
const FICHES = `Object.values(JSON.parse(localStorage.getItem("vorqalux-receiver-cameras") || '{"cams":{}}').cams)`;
const PILOTE = `JSON.parse(localStorage.getItem("__pilote"))`;
const AUTO = { exposureMode: "continuous", exposureTime: 156.25, exposureCompensation: 64, whiteBalanceMode: "continuous", colorTemperature: 4600 };
const POSE = '{"exposureMode":"manual","exposureTime":78.125}';
const GAIN = '{"exposureCompensation":128}';
const BLANCS = '{"whiteBalanceMode":"manual","colorTemperature":4600}';
const RENDU = '{"exposureMode":"continuous","exposureCompensation":64,"whiteBalanceMode":"continuous"}';
const REGLEE = [`ok ${POSE}`, `ok ${GAIN}`, `ok ${BLANCS}`];
const DETTE = /réglée pour la réception, et cette page n'a pas pu la remettre comme avant/;
const egal = (a, b) => j(a) === j(b);
/** Webcam simulée remise à neuf (état \`etat\`), mémoire du composant déjà employée ou vierge. */
const neuve = (p, { etat = AUTO, regle = {}, hote = { mobile: false, platform: "Windows" }, vierge = false, sansStockage = false, jour = 0, nonAutorisee = false } = {}) => p.ev(`(window.__libre = true, localStorage.clear(),
  localStorage.setItem("__sim", ${j(j({ hote, sansStockage, jour, nonAutorisee }))}), localStorage.setItem("__pilote", ${j(j(etat))}), localStorage.setItem("__regle", ${j(j(regle))}),
  ${vierge ? "1" : `localStorage.setItem("vorqalux-receiver-cameras", '{"v":1,"cams":{}}')`}, 1)`).then(() => p.charger());
const regle = (p, r) => p.ev(`(localStorage.setItem("__regle", ${j(j(r))}), 1)`);

let code = 0;
try {
  for (const o of [origine, origineSite]) await cdp("Browser.setPermission", { origin: o, permission: { name: "camera" }, setting: "granted" });
  const vide = (await cdp("Target.createTarget", { url: "about:blank" })).targetId;
  const masquer = async (p) => { await cdp("Target.activateTarget", { targetId: vide }); return p.jusqua(`document.visibilityState === "hidden"`, 5000); };

  // --- Caméra native de Chromium ---------------------------------------------------------------
  // Elle ne lit jamais « automatique » (Chromium ignore le mode, pas les valeurs) : son origine est manuelle.
  // Mémoire déjà employée, pour que ces modes manuels ne soient pas pris pour un reste d'une version d'avant.
  let p = await onglet();
  await p.ev(`(localStorage.setItem("vorqalux-receiver-cameras", '{"v":1,"cams":{}}'), 1)`);
  await p.charger();
  let r = await p.ouvrir(2);
  let f = await p.ev(FICHES);
  controle(r.length === 2 && r.every((l) => l.startsWith("ok") && !l.includes("SANS")) && f.length === 1 && f[0].changed.includes("exposureMode"),
    `native, écran accroché : origine écrite en mémoire avant chaque réglage (${r.join(" ; ")}) ; à rendre : ${f[0]?.changed}`);
  await p.cliquer("stop");
  await p.eteinte();
  r = await p.journal();
  controle(r.length === 4 && r[2].startsWith("ok") && r[3] === "éteinte" && egal(await p.ev(FICHES), []) && !(await p.vue()).dette,
    `native, « Arrêter » page visible : rendue, relue, éteinte, mémoire effacée, aucun message (${r.slice(2).join(" ; ")})`);

  await p.charger();
  await p.ouvrir(2);
  const masquee = await masquer(p);
  await p.eteinte();
  r = await p.journal();
  f = await p.ev(FICHES);
  controle(masquee && r.slice(2, -1).length === 3 && r.slice(2, -1).every((l) => l.startsWith("refus hidden")) && r.at(-1) === "éteinte" && f.length === 1 && f[0].changed.length === 2,
    `native, onglet réellement masqué : le navigateur refuse tout (${r.slice(2, -1).length} refus), caméra éteinte quand même, mémoire gardée`);
  await p.activer();
  await p.jusqua(`!!${EL}.shadowRoot.querySelector('[data-act="restore-camera"]')`, 3000);
  let v = await p.vue();
  controle(v.etat === "stopped" && v.dette && DETTE.test(v.texte) && v.gum === 1, `native, page de nouveau visible : message et bouton ; caméra non rouverte sans clic (${v.gum} ouverture)`);
  await p.cliquer("restore-camera");
  await p.jusqua(`!${EL}._repairing`);
  await pause(200);
  r = await p.journal();
  v = await p.vue();
  controle(r.at(-2).startsWith("ok") && r.at(-1) === "éteinte" && !v.dette && /a retrouvé ses réglages/.test(v.texte) && egal(await p.ev(FICHES), []) && v.gum === 2 && v.etat === "stopped",
    `native, clic sur « Rendre ses réglages » : rouverte, rendue, éteinte ; message levé, « Reprendre » toujours là (${r.slice(-3).join(" ; ")} ; ${v.gum} ouvertures, état ${v.etat})`);
  // Diagnostic après l'arrêt : lisible, journal du rétablissement compris, sans identifiant.
  const d = await p.ev(`(async () => { const t = JSON.stringify(${EL}.diagnostics); const ids = (await navigator.mediaDevices.enumerateDevices()).map((i) => i.deviceId).filter(Boolean);
    const h = [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode("vorqalux-receiver " + ids[0])))].map((b) => b.toString(16).padStart(2, "0")).join("").slice(0, 16);
    return { d: JSON.parse(t), fuite: ids.some((i) => t.includes(i)) || t.includes(h) || /deviceId|groupId/.test(t), copier: !!${EL}.shadowRoot.querySelector('[data-act="copy"]') }; })()`);
  controle(d.d.receiver && d.d.receiver.states && d.d.camera.locks.events.some((e) => /release .*accepté/.test(e)) && d.d.stopReason === "hidden" && !d.fuite && d.copier,
    `diagnostic après l'arrêt : états du récepteur, journal du rétablissement et bouton de copie présents ; ni identifiant de caméra, ni son empreinte`);
  await p.ev(`(localStorage.clear(), 1)`);

  // --- Webcam simulée, qui garde ses réglages ---------------------------------------------------
  await neuve(p);
  r = await p.ouvrir(3);
  controle(egal(r, REGLEE), `simulée, écran accroché : pose, gain et blancs demandés, mémoire écrite avant chacun (${r.join(" ; ")})`);
  await p.cliquer("stop");
  let ms = await p.eteinte();
  controle(egal((await p.journal()).slice(3), [`ok ${RENDU}`, "éteinte"]) && egal(await p.ev(PILOTE), AUTO) && egal(await p.ev(FICHES), []), `simulée, « Arrêter » : tout rendu PUIS éteinte (${ms} ms)`);

  // Onglet fermé alors qu'il est masqué ; plantage (onglet tué) ; rechargement : rendue à l'ouverture suivante.
  for (const [cas, finir] of [
    ["onglet masqué puis fermé", async () => { await masquer(p); await p.eteinte(); await p.fermer(); }],
    ["onglet visible fermé", () => p.fermer()],
    ["page plantée", async () => { p.s("Page.crash").catch(() => {}); await pause(800); await p.fermer(); }],
    ["page rechargée", async () => { await p.s("Page.navigate", { url: "about:blank" }); await pause(300); await p.fermer(); }],
  ]) {
    await neuve(p);
    await p.ouvrir(3);
    await finir();
    p = await onglet();
    const laissee = await p.ev(PILOTE);
    v = await p.vue();
    f = await p.ev(FICHES);
    const due = f.length === 1;
    // Fermeture visible ou rechargement : le navigateur a pu rendre la webcam au passage ; la mémoire reste.
    controle(due && f[0].origin.exposureCompensation === 64 && v.dette && v.gum === 0 && v.etat === "idle",
      `${cas} : gain laissé à ${laissee.exposureCompensation}, origine 64 en mémoire, message dès le chargement, caméra non ouverte`);
    r = await p.ouvrir(4);
    controle(r[0] === `ok ${RENDU}` && egal(r.slice(1), REGLEE), `${cas}, caméra rouverte : rendue d'abord, réglée ensuite (${r.length} appels)`);
    await p.cliquer("stop");
    await p.eteinte();
    controle(egal(await p.ev(PILOTE), AUTO) && egal(await p.ev(FICHES), []) && !(await p.vue()).dette, `${cas}, puis « Arrêter » : gain revenu à 64, jamais 128 pris pour l'origine`);
  }

  // Refus page visible, puis « Reprendre » ; refus groupé ; réponse absente ; caméra qui accepte sans appliquer.
  await neuve(p);
  await p.ouvrir(3);
  await regle(p, { refus: "continuous" });
  await p.cliquer("stop");
  await p.eteinte();
  f = await p.ev(FICHES);
  v = await p.vue();
  // Le gain seul est accepté (appel à part) : il est rendu et oublié, le reste attend.
  controle(egal(f[0]?.changed, ["exposureMode", "whiteBalanceMode"]) && (await p.ev(PILOTE)).exposureCompensation === 64 && v.dette && DETTE.test(v.texte), `refus partiel page visible : gain rendu, le reste en mémoire (${f[0]?.changed}), message`);
  await regle(p, {});
  r = await p.ouvrir(4);
  controle(r[0] === 'ok {"exposureMode":"continuous","whiteBalanceMode":"continuous"}' && egal(r.slice(1), REGLEE), `« Reprendre » : ce qui restait est rendu d'abord`);
  await regle(p, { groupe: true });
  await p.cliquer("stop");
  await p.eteinte();
  r = await p.journal();
  controle(r[4].startsWith("refus visible") && r.length === 9 && egal(await p.ev(PILOTE), AUTO) && egal(await p.ev(FICHES), []) && !(await p.vue()).dette, `appel groupé refusé : rendus un par un (${r.length - 6} appels), mémoire effacée`);

  await neuve(p);
  await p.ouvrir(3);
  await regle(p, { muet: true });
  await p.cliquer("stop");
  ms = await p.eteinte();
  controle((await p.journal()).at(-1) === "éteinte" && ms > 1000 && ms < 3500 && (await p.ev(FICHES)).length === 1 && (await p.vue()).dette, `caméra sans réponse : éteinte quand même (${ms} ms), mémoire gardée, message`);
  await regle(p, { menteur: true });
  await p.cliquer("restore-camera");
  await p.jusqua(`!${EL}._repairing`);
  await pause(200);
  v = await p.vue();
  controle((await p.ev(FICHES)).length === 1 && v.dette && !/a retrouvé ses réglages/.test(v.texte), `réglages acceptés mais relus différents : pas tenus pour rendus, message gardé`);
  await regle(p, {});
  await p.cliquer("restore-camera");
  await p.jusqua(`!${EL}._repairing`);
  await pause(200);
  controle(egal(await p.ev(PILOTE), AUTO) && egal(await p.ev(FICHES), []) && !(await p.vue()).dette, `nouvel essai du bouton : rendue, relue, message levé`);

  // « Ne plus afficher » : message écarté, même après rechargement ; la caméra est rendue à l'ouverture suivante.
  await neuve(p);
  await p.ouvrir(3);
  await masquer(p);
  await p.eteinte();
  await p.activer();
  await p.jusqua(`!!${EL}.shadowRoot.querySelector('[data-act="dismiss-debt"]')`, 3000);
  await masquer(p);
  await p.activer();
  const encore = (await p.vue()).dette;
  await p.cliquer("dismiss-debt");
  await pause(200);
  const ecarte = !(await p.vue()).dette && (await p.ev(FICHES)).length === 1;
  await p.charger();
  const calme = !(await p.vue()).dette && (await p.vue()).gum === 0;
  r = await p.ouvrir(4);
  await masquer(p);
  await p.eteinte();
  await p.activer();
  await p.jusqua(`!!${EL}.shadowRoot.querySelector('[data-act="restore-camera"]')`, 3000);
  controle(encore && ecarte && calme && r[0] === `ok ${RENDU}` && (await p.vue()).dette,
    `message gardé d'un retour à l'autre ; « Ne plus afficher » : écarté, même après rechargement, fiche gardée, caméra rendue à l'ouverture suivante ; une nouvelle interruption le ramène`);

  // Bouton, puis page masquée pendant la réouverture.
  await neuve(p);
  await p.ouvrir(3);
  await regle(p, { refus: "continuous" });
  await p.cliquer("stop");
  await p.eteinte();
  await regle(p, { lent: 900 });
  await p.cliquer("restore-camera");
  await p.jusqua(`window.__pistes.at(-1).readyState === "live"`);
  await masquer(p);
  await p.jusqua(`window.__pistes.every((t) => t.readyState === "ended")`, 3000);
  const eteintes = await p.ev(`window.__pistes.every((t) => t.readyState === "ended")`);
  await p.activer();
  await p.jusqua(`!${EL}._repairing`);
  await pause(200);
  controle(eteintes && (await p.ev(FICHES)).length === 1 && (await p.vue()).dette, `page masquée pendant le rétablissement : caméra éteinte, mémoire et message gardés`);

  // Écran perdu, arrêt pendant le relâchement ; erreur ; fin de réception ; élément retiré.
  await neuve(p, { regle: {} });
  await p.ouvrir(3);
  await regle(p, { lent: 700 });
  await p.ev(`(window.__accroche = false, 1)`);
  await pause(3300);
  await p.ev(`(${EL}.stop(), 1)`);
  await p.eteinte();
  controle(egal(await p.ev(PILOTE), AUTO) && egal(await p.ev(FICHES), []) && (await p.journal()).at(-1) === "éteinte", `« Arrêter » pendant le relâchement (écran perdu) : rétablissement attendu, puis éteinte`);
  for (const [cas, fin, etat] of [
    ["erreur du récepteur", `${EL}._worker.onmessage({ data: { t: "error", where: "frame", message: "simulée", fatal: true } })`, "error"],
    ["fichier complet", `${EL}._worker.onmessage({ data: { t: "status", status: { ...${EL}._status, phase: "complete" } } })`, "verifying"],
    ["élément retiré", `(window.__el = ${EL}, window.__el.remove())`, null],
  ]) {
    await neuve(p);
    await p.ouvrir(3);
    await p.ev(`(${fin}, 1)`);
    await p.jusqua(`window.__pistes.every((t) => t.readyState === "ended")`);
    await pause(200);
    const vu = etat ? (await p.ev(`${EL}.state`)) : "retiré";
    controle((!etat || vu === etat || vu === "error") && egal((await p.journal()).slice(3), [`ok ${RENDU}`, "éteinte"]) && egal(await p.ev(PILOTE), AUTO) && egal(await p.ev(FICHES), []),
      `${cas} : webcam rendue puis éteinte (état ${vu})`);
  }

  await neuve(p);
  await p.ouvrir(3);
  await p.ev(`(() => { const t = window.__pistes.at(-1); t.stop(); t.dispatchEvent(new Event("ended")); return 1; })()`);
  await p.jusqua(`!!${EL}.shadowRoot.querySelector('[data-act="restore-camera"]')`, 3000);
  v = await p.vue();
  controle(v.etat === "stopped" && v.dette && (await p.ev(FICHES)).length === 1, `caméra finie d'elle-même (débranchée, service de capture planté) : mémoire gardée, message`);

  // Départ annoncé puis annulé (la page reste) : rendue, puis réglée de nouveau.
  await neuve(p);
  await p.ouvrir(3);
  await p.ev(`(window.dispatchEvent(new Event("beforeunload")), 1)`);
  await p.jusqua(`window.__j.length >= 7`, 6000);
  r = await p.journal();
  controle(r[3] === `ok ${RENDU}` && egal(r.slice(4, 7), REGLEE), `départ annoncé puis annulé : rendue aussitôt, réglée de nouveau après une seconde`);
  await p.cliquer("stop");
  await p.eteinte();

  // Origine : réglages manuels de la personne rendus tels quels ; reste probable de la version d'avant.
  const MANUEL = { ...AUTO, exposureMode: "manual", exposureTime: 312.5, exposureCompensation: 20, whiteBalanceMode: "manual", colorTemperature: 5200 };
  await neuve(p, { etat: MANUEL });
  await p.ouvrir(3);
  await p.cliquer("stop");
  await p.eteinte();
  controle(egal(await p.ev(PILOTE), MANUEL) && egal(await p.ev(FICHES), []), `webcam mise en manuel par la personne : pose, gain et blancs rendus tels que trouvés`);
  // Trace de la version en ligne avant celle-ci (pose ET blancs figés), sur vorqalux.com : rendue dès la
  // première ouverture, écran accroché ou non.
  const FIGEE = { ...AUTO, exposureMode: "manual", whiteBalanceMode: "manual" };
  const MODES_RENDUS = '{"exposureMode":"continuous","whiteBalanceMode":"continuous"}';
  const POSE_SEULE = { ...AUTO, exposureMode: "manual", exposureTime: 312.5 };
  const site = await onglet(`${origineSite}/vorqalux-receiver.html`);
  await neuve(site, { etat: FIGEE, vierge: true });
  await site.ouvrir(1, false);
  r = await site.journal();
  await site.cliquer("stop");
  await site.eteinte();
  controle(egal(r, [`ok ${MODES_RENDUS}`]) && egal(await site.ev(PILOTE), AUTO) && egal(await site.ev(FICHES), []), `vorqalux.com, trace de la version d'avant, écran jamais accroché : fiche écrite, puis rendue en automatique aussitôt`);
  await neuve(site, { etat: FIGEE, vierge: true, regle: { refus: "continuous" } });
  await site.ouvrir(3, false);
  await site.cliquer("stop");
  await site.eteinte();
  controle((await site.ev(FICHES)).length === 1 && (await site.vue()).dette, `même trace, rétablissement refusé : fiche gardée et message, l'ouverture suivante réessaiera`);
  for (const [cas, options] of [
    ["pose seule en manuel", { etat: POSE_SEULE }],
    ["caméra pas encore autorisée avant ce clic", { etat: FIGEE, nonAutorisee: true }],
    ["après le 2027-03-31", { etat: FIGEE, jour: Date.UTC(2027, 3, 1, 1) }],
    ["mémoire déjà employée", { etat: FIGEE, vierge: false }],
  ]) {
    await neuve(site, { vierge: true, ...options });
    await site.ouvrir(3);
    await site.cliquer("stop");
    await site.eteinte();
    controle(egal(await site.ev(PILOTE), options.etat) && egal(await site.ev(FICHES), []), `vorqalux.com, ${cas} : pas la trace, réglages de la personne rendus tels quels`);
  }
  await site.fermer();
  await p.activer();
  await neuve(p, { etat: FIGEE, vierge: true });
  await p.ouvrir(3);
  await p.cliquer("stop");
  await p.eteinte();
  controle(egal(await p.ev(PILOTE), FIGEE), `autre site, même état : règle sans objet, réglages rendus tels quels`);

  // Réception interrompue ailleurs : caméra trouvée à la pose ET au gain que le composant pose, sans fiche.
  await neuve(p, { etat: { ...FIGEE, exposureTime: 78.125, exposureCompensation: 128 } });
  await p.ouvrir(1, false);
  r = await p.journal();
  const pendant = (await p.vue()).texte;
  await p.ev(`(window.__accroche = true, 1)`);
  await p.jusqua(`window.__j.length >= 3`);
  await pause(150);
  const suite6 = await p.journal();
  await p.cliquer("stop");
  await p.eteinte();
  v = await p.vue();
  controle(egal(r, [`ok ${MODES_RENDUS}`]) && egal(suite6.slice(1), [`ok ${POSE}`, `ok ${BLANCS}`]) && egal(await p.ev(PILOTE), { ...AUTO, exposureCompensation: 128 }) && egal(await p.ev(FICHES), []),
    `caméra trouvée à 78,125 et gain 128 sans fiche : modes rendus en automatique d'abord ; gain jamais redemandé`);
  controle(/sa valeur d'avant est perdue/.test(pendant) && /sa valeur d'avant est perdue/.test(v.texte) && !v.dette, `gain d'origine perdu : dit pendant la recherche et après l'arrêt`);
  await p.cliquer("dismiss-gain");
  await pause(150);
  controle(!/valeur d'avant est perdue/.test((await p.vue()).texte), `ce message s'écarte`);
  await neuve(p, { etat: { ...FIGEE, exposureTime: 78.125 } });
  await p.ouvrir(3);
  await p.cliquer("stop");
  await p.eteinte();
  controle(egal(await p.ev(PILOTE), { ...FIGEE, exposureTime: 78.125 }) && !/perdue/.test((await p.vue()).texte), `pose courte seule, gain 64 : pas une réception interrompue, rendue telle quelle`);

  // Gain mené par l'automatisme : accepté, pose relue automatique, donc rendu ; pas de message sans fin.
  await neuve(p, { regle: { gainVivant: 40 } });
  await p.ouvrir(3);
  await regle(p, { gainVivant: 90 });
  await p.cliquer("stop");
  await p.eteinte();
  controle(egal(await p.ev(FICHES), []) && !(await p.vue()).dette && (await p.ev(PILOTE)).exposureMode === "continuous", `gain mené par l'automatisme (40 à l'ouverture, 90 après) : rendue, aucun message`);

  // Réglages changés ailleurs après une interruption : laissés, en entier ou en partie.
  const interrompre = async () => { await p.ouvrir(3); await masquer(p); await p.eteinte(); await p.activer(); };
  const ailleurs = (e) => p.ev(`(localStorage.setItem("__pilote", ${j(j(e))}), 1)`);
  const CHOIX = { exposureMode: "manual", exposureTime: 625, exposureCompensation: 20, whiteBalanceMode: "manual", colorTemperature: 5200 };
  await neuve(p);
  await interrompre();
  f = await p.ev(FICHES);
  controle(f[0].set.exposureMode.exposureTime === 78.125 && f[0].set.exposureCompensation.exposureCompensation === 128 && Math.abs(f[0].at - Date.now()) < 60000, `fiche : valeurs posées et date gardées (${j(f[0].set)})`);
  await ailleurs(CHOIX);
  await p.charger();
  r = await p.ouvrir(3);
  await p.cliquer("stop");
  await p.eteinte();
  controle(egal(r, REGLEE.slice(0, 2).concat('ok {"whiteBalanceMode":"manual","colorTemperature":5200}')) && egal(await p.ev(PILOTE), CHOIX) && egal(await p.ev(FICHES), []) && !(await p.vue()).dette,
    `tout changé ailleurs depuis : rien n'est écrasé, et ces réglages sont ceux rendus ensuite`);
  await neuve(p);
  await interrompre();
  await ailleurs({ ...(await p.ev(PILOTE)), exposureCompensation: 20 });
  await p.reparer();
  controle(egal(await p.ev(PILOTE), { ...AUTO, exposureCompensation: 20 }) && egal(await p.ev(FICHES), []) && !(await p.vue()).dette, `gain seul changé ailleurs : laissé à 20 ; pose et blancs rendus`);
  await neuve(p);
  await interrompre();
  await ailleurs(CHOIX);
  await p.reparer();
  v = await p.vue();
  controle(egal(await p.ev(PILOTE), CHOIX) && !v.dette && /changés ailleurs depuis/.test(v.texte), `bouton, tout changé ailleurs : laissé tel quel, et la page le dit`);

  // Bouton : pourquoi il échoue ; caméras suivantes essayées.
  for (const [nom, attendu] of [["NotReadableError", /occupée ou s'est arrêtée/], ["NotAllowedError", /Autorisez la caméra/]]) {
    await neuve(p);
    await interrompre();
    await regle(p, { prise: nom });
    await p.reparer();
    v = await p.vue();
    controle(v.dette && attendu.test(v.texte) && (await p.ev(FICHES)).length === 1, `bouton, caméra ${nom} : motif affiché, fiche et bouton gardés`);
    await regle(p, {});
    await p.reparer();
    controle(!(await p.vue()).dette && !attendu.test((await p.vue()).texte) && egal(await p.ev(PILOTE), AUTO), `nouvel essai une fois la caméra libre : rendue, motif retiré`);
  }
  await neuve(p, { etat: { ...FIGEE, exposureTime: 78.125, exposureCompensation: 128 } });
  const deux = await p.ev(`(async () => { const ids = (await navigator.mediaDevices.enumerateDevices()).filter((i) => i.kind === "videoinput").map((i) => i.deviceId); const cams = {};
    for (const i of ids) { const h = [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode("vorqalux-receiver " + i)))].slice(0, 8).map((b) => b.toString(16).padStart(2, "0")).join("");
      cams[h] = { at: Date.now(), origin: ${j(AUTO)}, changed: ["exposureMode", "exposureCompensation", "whiteBalanceMode"] }; }
    localStorage.setItem("vorqalux-receiver-cameras", JSON.stringify({ v: 1, cams })); return ids.length; })()`);
  await regle(p, { prise: "NotReadableError", prises: 1 });
  await p.charger();
  await p.reparer();
  v = await p.vue();
  controle(deux === 2 && v.gum === 2 && (await p.ev(FICHES)).length === 1 && egal(await p.ev(PILOTE), AUTO) && v.dette && /occupée/.test(v.texte), `deux caméras à rendre, la première prise : la seconde est rendue quand même (${v.gum} ouvertures)`);

  // Mémoire : écriture refusée entre l'ouverture et l'accroche ; caméra absente ; fiche ancienne ou abîmée.
  await neuve(p);
  await p.ouvrir(0, false);
  await pause(600);
  await p.ev(`(() => { const vrai = Storage.prototype.setItem; Storage.prototype.setItem = function (k, x) { if (k.startsWith("vorqalux") && !window.__libre) throw new DOMException("plein", "QuotaExceededError"); vrai.call(this, k, x); }; window.__libre = false; window.__accroche = true; return 1; })()`);
  await pause(2500);
  controle(egal(await p.journal(), []) && egal(await p.ev(PILOTE), AUTO), `stockage plein entre l'ouverture et l'accroche : aucun réglage demandé`);
  await p.cliquer("stop");
  await p.eteinte();
  await p.charger();
  const fiche = (jours, autre = {}) => ({ at: Date.now() - jours * 86400000, origin: AUTO, changed: ["exposureMode", "exposureCompensation"], ...autre });
  const memoire = (cams) => p.ev(`(localStorage.setItem("vorqalux-receiver-cameras", ${j(j({ v: 1, cams }))}), 1)`).then(() => p.charger());
  await neuve(p);
  await memoire({ "0011223344556677": fiche(89) });
  v = await p.vue();
  await p.ouvrir(3);
  await p.cliquer("stop");
  await p.eteinte();
  controle(!v.dette && !(await p.vue()).dette && (await p.ev(FICHES)).length === 1, `webcam absente (débranchée, identifiant changé) : aucun message, fiche gardée`);
  await memoire({ "0011223344556677": fiche(91), aa: null, bb: { at: Date.now(), origin: { zoom: 2 }, changed: ["zoom"] }, cc: "x", dd: fiche(1, { changed: ["zoom", "__proto__"] }) });
  controle(egal(await p.ev(FICHES), []) && erreurs.length === 0, `fiche de plus de 90 jours, fiches abîmées, réglages inconnus : retirées au chargement, sans erreur`);

  // Réglage appliqué mais annoncé refusé ; pose rendue de travers.
  await neuve(p, { regle: { appliquePuisRefuse: "exposure" } });
  await p.ouvrir(3);
  await pause(600);
  await p.cliquer("stop");
  await p.eteinte();
  controle(egal(await p.ev(PILOTE), AUTO) && egal(await p.ev(FICHES), []), `réglage appliqué mais annoncé refusé : origine redemandée et relue, rien ne reste`);
  await neuve(p, { etat: POSE_SEULE });
  await p.ouvrir(3);
  await regle(p, { derive: 1.3 });
  await p.cliquer("stop");
  await p.eteinte();
  controle(egal((await p.ev(FICHES))[0]?.changed, ["exposureMode"]) && (await p.vue()).dette, `pose rendue 30 % à côté de l'origine : pas tenue pour rendue`);
  await regle(p, {});

  // Phrase sous l'aperçu ; deux fenêtres.
  await neuve(p);
  await p.ouvrir(3);
  v = await p.vue();
  await p.cliquer("stop");
  await p.eteinte();
  controle(/« Arrêter » avant de changer d'onglet/.test(v.garde) && (await p.vue()).garde === "", `pendant la réception, sous l'aperçu : « ${v.garde} » ; retirée après l'arrêt`);
  await neuve(p);
  await interrompre();
  const w = await onglet(undefined, true);
  const avantW = (await w.vue()).dette;
  await p.activer();
  await p.reparer();
  await pause(500);
  controle(avantW && !(await p.vue()).dette && !(await w.vue()).dette, `deux fenêtres : rendue dans l'une, message retiré aussi dans l'autre`);
  await w.fermer();
  await p.activer();

  // Attribut camera-settings.
  await neuve(p);
  await p.ev(`(${EL}.setAttribute("camera-settings", "none"), 1)`);
  await p.ouvrir();
  await pause(2000);
  await p.cliquer("stop");
  ms = await p.eteinte();
  controle(egal(await p.journal(), ["éteinte"]) && ms < 600, `camera-settings="none" : aucun réglage demandé, éteinte aussitôt (${ms} ms, attente du contrôle comprise)`);
  await p.ev(`(${EL}.setAttribute("camera-settings", "lock"), 1)`);
  r = await p.ouvrir(2);
  await p.cliquer("stop");
  await p.eteinte();
  controle(egal(r, ['ok {"exposureMode":"manual","exposureTime":156.25}', `ok ${BLANCS}`]) && egal(await p.ev(PILOTE), AUTO), `camera-settings="lock" : pose de l'automatisme figée, gain laissé, puis rendue`);

  // Page qui ne peut rien promettre : elle ne change rien.
  await neuve(p, { sansStockage: true });
  await p.ouvrir();
  await pause(2500);
  r = await p.journal();
  controle(r.length === 0 && /stockage local refusé/.test(await p.ev(`${EL}.diagnostics.camera.locks.memory`)), `stockage local refusé : aucun réglage demandé`);
  await p.cliquer("stop");
  await neuve(p);
  await p.ouvrir(3);
  const q = await onglet(undefined, true);
  v = await q.vue();
  await q.ouvrir();
  await pause(2500);
  r = await q.journal();
  controle(!v.dette && r.length === 0 && /autre page/.test(await q.ev(`${EL}.diagnostics.camera.locks.memory`)), `seconde fenêtre pendant que la première règle la webcam : pas de message, aucun réglage demandé`);
  await q.fermer();
  await p.activer();
  if (await p.ev(`${EL}.state === "stopped"`)) { if ((await p.vue()).dette) { await p.cliquer("restore-camera"); await p.jusqua(`!${EL}._repairing`); } } else await p.cliquer("stop");
  await p.eteinte();
  controle(egal(await p.ev(PILOTE), AUTO) && egal(await p.ev(FICHES), []), `première fenêtre ensuite : webcam rendue à son origine`);

  // Téléphone : pas de mémoire ni de message (la caméra repart d'elle-même en automatique).
  await neuve(p, { hote: { mobile: true, platform: "Android" }, vierge: true });
  r = await p.ouvrir(2);
  await masquer(p);
  await p.eteinte();
  await p.activer();
  controle(r[0].startsWith('ok {"exposureMode":"manual","exposureTime":156.25}') && !r.some((l) => l.includes("Compensation")) && egal(await p.ev(FICHES), []) && !(await p.vue()).dette,
    `téléphone : réglages figés sans pose ni gain de webcam, aucune mémoire, aucun message`);
  await p.ouvrir(2);
  controle((await p.vue()).garde === "", `téléphone : pas de phrase sur la webcam sous l'aperçu`);
  await p.cliquer("stop");
  await p.eteinte();

  // --- Image en attente --------------------------------------------------------------------------
  await neuve(p);
  await p.ev(`(() => { window.__fermees = 0; const c = VideoFrame.prototype.close; VideoFrame.prototype.close = function () { window.__fermees += 1; return c.call(this); };
    const el = ${EL}; const vrai = el._engine.post; window.__envois = [];
    // Décodage ralenti : l'image n'atteint le Worker que 120 ms plus tard (caméra factice : 20 images/s).
    el._engine.post = (m, t) => { if (m.t !== "frame") { vrai(m, t); return; } window.__envois.push([m.ts, m.dropped]); setTimeout(() => vrai(m, t), 120); }; return 1; })()`);
  await p.ouvrir();
  await pause(3000);
  await p.ev(`(${EL}.stop(), 1)`);
  await p.eteinte();
  await pause(300);
  const im = await p.ev(`({ f: ${EL}.diagnostics.frames, envois: window.__envois, fermees: window.__fermees })`);
  const croissants = im.envois.every((e, i) => i === 0 || e[0] > im.envois[i - 1][0]);
  const perdues = im.envois.reduce((a, e) => a + e[1], 0);
  const reste = im.f.received - im.f.sent - im.f.skipped; // image qui attendait à l'arrêt : 0 ou 1
  controle(im.f.sentAfterWaiting >= 10 && im.f.skippedReplaced >= 5 && im.f.skippedBeforeConversion === 0 && croissants && (reste === 0 || reste === 1),
    `décodage plus lent que la caméra : ${im.f.sentAfterWaiting} images parties après attente sur ${im.f.sent}, ${im.f.skippedReplaced} remplacées par une plus récente, horodatages croissants`);
  controle(im.fermees >= im.f.skippedReplaced && im.fermees <= im.f.skippedReplaced + 2 && Math.abs(perdues - im.f.skipped - im.f.lostBeforeReceptionEstimate) <= 2,
    `chaque image remplacée est fermée (${im.fermees} fermetures) et déclarée perdue au module (${perdues} pour ${im.f.skipped} sautées et ${im.f.lostBeforeReceptionEstimate} perdues avant réception)`);

  // --- Navigateur trop ancien ----------------------------------------------------------------------
  for (const [nom, rang] of [["SIMD", 0], ["types référence", 1]]) {
    const { identifier } = await p.s("Page.addScriptToEvaluateOnNewDocument", { source: `(() => { const vrai = WebAssembly.validate; let n = -1;
      WebAssembly.validate = (b) => { n += 1; return n === ${rang} ? false : vrai(b); }; const c = WebAssembly.compileStreaming; window.__compile = 0; WebAssembly.compileStreaming = (r) => { window.__compile += 1; return c(r); }; })()` });
    await p.charger();
    v = await p.ev(`({ etat: ${EL}.state, texte: ${EL}.shadowRoot.querySelector(".panel").textContent, compile: window.__compile })`);
    controle(v.etat === "unsupported" && /Mettez-le à jour/.test(v.texte) && v.compile === 0, `navigateur sans ${nom} : « ${v.texte} », module non chargé`);
    await p.s("Page.removeScriptToEvaluateOnNewDocument", { identifier });
  }
  {
    // Firefox 89 à 113 : les sondes passent, le Worker lit le script comme un script ordinaire.
    const { identifier } = await p.s("Page.addScriptToEvaluateOnNewDocument", { source: `window.Worker = class { constructor() { setTimeout(() => this.onerror && this.onerror({ preventDefault() {}, message: "SyntaxError: export declarations may only appear at top level of a module" }), 20); } postMessage() {} terminate() {} };` });
    await p.s("Page.navigate", { url: `${origine}/vorqalux-receiver.html` });
    await p.jusqua(`!!${EL} && !!${EL}.shadowRoot && ${EL}.state === "unsupported"`, 5000);
    v = await p.ev(`({ etat: ${EL}.state, texte: ${EL}.shadowRoot.querySelector(".panel").textContent })`);
    controle(v.etat === "unsupported" && /Mettez-le à jour/.test(v.texte), `navigateur sans Worker de module (simulé) : « ${v.texte} »`);
    await p.s("Page.removeScriptToEvaluateOnNewDocument", { identifier });
    await p.charger();
  }
  // --- Façons de quitter la page, caméra native -----------------------------------------------------
  // Relue depuis une autre fenêtre qui tient la même caméra : ce que la webcam porte VRAIMENT une fois la page
  // du composant quittée. Rendre avant d'éteindre est possible si la page est quittée visible ; impossible si
  // elle est masquée, même demandé à la perte du focus, quand la page se croit encore visible.
  await p.ev(`(window.__libre = true, localStorage.clear(), 1)`); // plus de webcam simulée
  await p.fermer();
  const temoin = await onglet(undefined, true);
  await temoin.ev(`(async () => { window.__t = (await navigator.mediaDevices.getUserMedia({ video: true })).getVideoTracks()[0]; return 1; })()`);
  const poser50 = () => temoin.ev(`(async () => { await window.__t.applyConstraints({ advanced: [{ exposureMode: "manual", exposureTime: 50 }] }); return 1; })()`);
  // Une demande sur l'autre réglage fait relire toute la caméra.
  const pose = () => temoin.ev(`(async () => { await window.__t.applyConstraints({ advanced: [{ focusMode: "manual", focusDistance: 50 }] }); return window.__t.getSettings().exposureTime; })()`);
  for (const [cas, finir, rendue] of [
    // Fermeture ordinaire (`beforeunload` attendu) ; Target.closeTarget, sans préavis, échoue parfois.
    ["page fermée visible", () => p.s("Page.close").catch(() => {}), true],
    ["page rechargée visible", () => p.s("Page.reload"), true],
    ["autre adresse, page visible", () => p.s("Page.navigate", { url: "about:blank" }), true],
    ["onglet masqué, demande faite dès la perte du focus", () => p.ev(`(window.open("about:blank"), 1)`), false],
  ]) {
    await poser50();
    p = await onglet(undefined, true);
    await p.ev(`(localStorage.setItem("vorqalux-receiver-cameras", '{"v":1,"cams":{}}'), 1)`);
    await p.charger();
    await p.ouvrir(2);
    await pause(200);
    const reglee = await pose();
    if (!rendue) {
      await p.ev(`(window.__focus = [], window.addEventListener("blur", () => { const v = document.visibilityState;
        window.__pistes.at(-1).applyConstraints({ advanced: [{ exposureMode: "manual", exposureTime: 50 }] }).then(() => window.__focus.push(v + " acceptée"), () => window.__focus.push(v + " refusée")); }), 1)`);
    }
    await finir();
    await pause(1200);
    const apres = await pose();
    const demande = rendue ? "" : j(await p.ev("window.__focus"));
    controle(reglee !== 50 && (rendue ? apres === 50 : apres === reglee && demande === '["visible refusée"]'),
      `native, ${cas} : pose ${reglee} pendant la réception, ${apres} ensuite (origine 50)${rendue ? " : rendue sans attendre une autre visite" : ` ; ${demande}`}`);
    if (cas !== "page fermée visible") await p.fermer();
  }
  await temoin.fermer();

  controle(erreurs.length === 0, `aucune exception dans les pages${erreurs.length ? ` : ${erreurs.slice(0, 3).join(" | ")}` : ""}`);
} catch (e) {
  console.log(`ÉCHEC  ${e.stack || e.message}`);
  code = 1;
} finally {
  try { ws.close(); } catch { /* fermé */ }
  proc.kill();
  serveur.close();
  await pause(700);
  try { rmSync(profil, { recursive: true, force: true }); } catch { /* verrou */ }
}
if (echecs > 0) code = 1;
console.log(code === 0 ? "web_rx_webcam : tout passe ; code 0" : `web_rx_webcam : ${echecs} écart(s) ; code ${code}`);
process.exit(code);
