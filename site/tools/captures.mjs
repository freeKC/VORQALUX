// Captures du site construit par un navigateur Chromium sans tête (Chrome ou Edge), sans dépendance.
// Node 22 ou plus récent (WebSocket intégré). Le site doit être servi au préalable :
//
//   python site/build.py --serve --port 8765        (dans un autre terminal)
//   node site/tools/captures.mjs --out <dossier> [--base http://127.0.0.1:8765] [--browser <chemin>]
//
// Pour chaque page listée, en clair et en sombre, en largeur téléphone (390 px) et bureau (1440 px),
// écrit une capture pleine page PNG. Relève aussi toute requête vers un autre hôte que le serveur
// local et toute erreur de la console : le script sort en erreur si une requête externe est vue.

import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, v, i, all) => (v.startsWith("--") ? [...acc, [v.slice(2), all[i + 1]]] : acc), []),
);
const base = args.base || "http://127.0.0.1:8765";
const out = args.out;
if (!out) {
  console.error("usage : node captures.mjs --out <dossier> [--base URL] [--browser chemin] [--pages /,/fr/]");
  process.exit(2);
}
const candidates = [
  args.browser,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/chromium",
  "/usr/bin/google-chrome",
].filter(Boolean);
const browser = candidates.find((p) => existsSync(p));
if (!browser) {
  console.error("aucun navigateur Chromium trouvé (option --browser)");
  process.exit(2);
}
const pages = (args.pages || "/,/fr/").split(",");
const port = 9300 + Math.floor(Math.random() * 500);
const profile = join(tmpdir(), `vq-site-captures-${port}`);
mkdirSync(out, { recursive: true });

const proc = spawn(browser, [
  "--headless=new", `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`,
  "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--hide-scrollbars",
  "--disable-background-networking", "--disable-component-update", "--disable-sync",
  "about:blank",
], { stdio: "ignore" });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function wsUrl() {
  for (let i = 0; i < 50; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${port}/json/version`);
      return (await r.json()).webSocketDebuggerUrl;
    } catch { await sleep(200); }
  }
  throw new Error("le navigateur ne répond pas");
}

const ws = new WebSocket(await wsUrl());
await new Promise((r) => ws.addEventListener("open", r, { once: true }));
let nextId = 1;
const pending = new Map();
const listeners = [];
ws.addEventListener("message", (ev) => {
  const msg = JSON.parse(ev.data);
  if (msg.id && pending.has(msg.id)) {
    const { resolve, reject } = pending.get(msg.id);
    pending.delete(msg.id);
    msg.error ? reject(new Error(JSON.stringify(msg.error))) : resolve(msg.result);
  } else if (msg.method) {
    listeners.forEach((l) => l(msg));
  }
});
const send = (method, params = {}, sessionId) =>
  new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params, sessionId }));
  });

const { targetId } = await send("Target.createTarget", { url: "about:blank" });
const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
const s = (m, p) => send(m, p, sessionId);
await s("Page.enable");
await s("Network.enable");
await s("Runtime.enable");
await s("Log.enable");

const baseHost = new URL(base).host;
const external = [];
const problems = [];
listeners.push((msg) => {
  if (msg.sessionId !== sessionId) return;
  if (msg.method === "Network.requestWillBeSent") {
    const u = msg.params.request.url;
    if (/^https?:/.test(u) && new URL(u).host !== baseHost) external.push(u);
  }
  if (msg.method === "Runtime.consoleAPICalled" && msg.params.type === "error") {
    problems.push(msg.params.args.map((a) => a.value ?? a.description).join(" "));
  }
  if (msg.method === "Runtime.exceptionThrown") problems.push(msg.params.exceptionDetails.text);
  if (msg.method === "Log.entryAdded" && msg.params.entry.level === "error") problems.push(msg.params.entry.text + " " + (msg.params.entry.url || ""));
});

// --widths 1024x768,1280x800,1920x1080 remplace les deux tailles par défaut (largeur x hauteur).
const sizes = args.widths
  ? args.widths.split(",").map((t) => {
      const [dims, sc] = t.split("@");
      const [w, h] = dims.split("x").map(Number);
      return { name: `l${w}${sc ? "x" + sc : ""}`, width: w, height: h || 900, mobile: w < 700, scale: Number(sc) || 1 };
    })
  : [
      { name: "telephone", width: 390, height: 844, mobile: true, scale: 2 },
      { name: "bureau", width: 1440, height: 900, mobile: false, scale: 1 },
    ];
const schemes = (args.schemes || "light,dark").split(",");
// Recouvrement entre le texte du bandeau et la scène (boîte data-box posée par hero.js).
const overlapExpr = `(() => {
  const st = document.querySelector(".hero-stage"), hero = document.querySelector(".hero");
  if (!st || !st.dataset.box) return "sans scène";
  const sr = st.getBoundingClientRect();
  const [x0, y0, x1, y1] = st.dataset.box.split(",").map(Number);
  const rects = [], rg = document.createRange();
  const inner = document.querySelector(".hero-inner");
  const tw = document.createTreeWalker(inner, NodeFilter.SHOW_TEXT);
  let n;
  while ((n = tw.nextNode())) {
    if (!/\\S/.test(n.nodeValue)) continue;
    rg.selectNodeContents(n);
    for (const r of rg.getClientRects()) if (r.width > 0) rects.push(r);
  }
  inner.querySelectorAll(".button, .tag").forEach((e) => rects.push(e.getBoundingClientRect()));
  let hits = 0, right = 0, bottom = 0;
  const hit = (r) => {
    const l = r.left - sr.left, t = r.top - sr.top, rr = r.right - sr.left, b = r.bottom - sr.top;
    return r.width > 0 && l < x1 && rr > x0 && t < y1 && b > y0;
  };
  for (const r of rects) {
    if (hit(r)) hits++;
    right = Math.max(right, r.right - sr.left); bottom = Math.max(bottom, r.bottom - sr.top);
  }
  const cap = document.querySelector(".hero-caption");
  if (cap && hit(cap.getBoundingClientRect())) hits++;
  return (hero.classList.contains("is-stacked") ? "scène sous le texte" : "scène à droite") +
    " ; texte jusqu'à x=" + Math.round(right) + ", y=" + Math.round(bottom) + " ; scène " + st.dataset.box +
    " ; " + (hits ? "RECOUVREMENT (" + hits + " boîtes)" : "aucun recouvrement");
})()`;
if (args.fps) {
  // Fluidité de la scène du bandeau : images par seconde mesurées par requestAnimationFrame,
  // sans ralentissement puis avec un processeur ralenti 4 fois (téléphone moyen).
  for (const rate of [1, 4]) {
    await s("Emulation.setCPUThrottlingRate", { rate });
    await s("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
    const loaded = new Promise((r) => { const l = (msg) => { if (msg.method === "Page.loadEventFired") { listeners.splice(listeners.indexOf(l), 1); r(); } }; listeners.push(l); });
    await s("Page.navigate", { url: base + "/" });
    await loaded;
    await sleep(1500);
    const res = await s("Runtime.evaluate", {
      expression: "new Promise(r => { let n = 0, t0 = performance.now(), worst = 0, last = t0; function f(t) { n++; worst = Math.max(worst, t - last); last = t; if (t - t0 < 4000) requestAnimationFrame(f); else r(JSON.stringify({ fps: (n * 1000 / (t - t0)).toFixed(1), worst_ms: worst.toFixed(1) })); } requestAnimationFrame(f); })",
      awaitPromise: true,
    });
    console.log(`fluidité (processeur ralenti x${rate}, téléphone 390 px) : ${res.result.value}`);
  }
  await s("Emulation.setCPUThrottlingRate", { rate: 1 });
}

for (const path of pages) {
  for (const scheme of schemes) {
    for (const size of sizes) {
      await s("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: scheme },
        { name: "prefers-reduced-motion", value: args.reduced ? "reduce" : "no-preference" }] });

      await s("Emulation.setDeviceMetricsOverride", {
        width: size.width, height: size.height, deviceScaleFactor: size.scale, mobile: size.mobile,
      });
      const loaded = new Promise((r) => {
        const l = (msg) => { if (msg.method === "Page.loadEventFired" && msg.sessionId === sessionId) { listeners.splice(listeners.indexOf(l), 1); r(); } };
        listeners.push(l);
      });
      await s("Page.navigate", { url: base + path });
      await loaded;
      // Thème du site : sombre par défaut ; le clair est celui du bouton de l'en-tête.
      await s("Runtime.evaluate", { expression: `document.documentElement.setAttribute("data-theme", "${scheme === "light" ? "light" : "dark"}")` });
      await sleep(900);
      const slug = path === "/" ? "accueil-en" : path.replace(/^\/|\/$/g, "").replace(/\//g, "-") || "racine";
      const tag = `${slug}_${size.name}_${scheme === "light" ? "clair" : "sombre"}`;
      if (args.overlap) {
        const ov = await s("Runtime.evaluate", { expression: overlapExpr, returnByValue: true });
        console.log(`recouvrement ${tag} : ${ov.result.value}`);
      }
      // Premier écran, tel que le visiteur le voit (animation en cours).
      const first = await s("Page.captureScreenshot", { format: "png" });
      writeFileSync(join(out, `${tag}_ecran.png`), Buffer.from(first.data, "base64"));
      if (args.at) {
        // --at <sélecteur> : capture de la fenêtre une fois l'élément amené en haut de l'écran
        // (zone d'envoi de l'accueil, par exemple) ; le chargement différé a le temps de se faire.
        const found = await s("Runtime.evaluate", { returnByValue: true, expression:
          `(() => { const e = document.querySelector(${JSON.stringify(args.at)}); if (!e) return false; ` +
          `document.documentElement.style.scrollBehavior = 'auto'; e.scrollIntoView({ block: 'start' }); window.scrollBy(0, -80); return true; })()` });
        if (found.result.value) {
          await sleep(2500);
          const z = await s("Page.captureScreenshot", { format: "png" });
          writeFileSync(join(out, `${tag}_zone.png`), Buffer.from(z.data, "base64"));
          await s("Runtime.evaluate", { expression: "window.scrollTo(0, 0)" });
          await sleep(300);
        }
      }
      if (args.mid) {
        await s("Runtime.evaluate", { expression: "window.scrollTo(0, document.documentElement.scrollHeight * 0.3)" });
        await sleep(1800);
        const mid = await s("Page.captureScreenshot", { format: "png" });
        writeFileSync(join(out, `${tag}_mi.png`), Buffer.from(mid.data, "base64"));
        await s("Runtime.evaluate", { expression: "window.scrollTo(0, 0)" });
      }
      if (args.first) continue;
      // Pleine page : on montre tout ce qui apparaît au défilement.
      await s("Runtime.evaluate", { expression: "document.querySelectorAll('.reveal').forEach(e => e.classList.add('is-in'))" });
      // Les images différées (loading="lazy") ne se chargent pas hors de la fenêtre : on les force.
      await s("Runtime.evaluate", {
        expression: "Promise.all([...document.images].map(i => { i.loading = 'eager'; return i.decode().catch(() => {}); }))",
        awaitPromise: true,
      });
      await sleep(400);
      // Pleine page, par tranches : la fenêtre émulée prend une hauteur fixe et la page défile
      // d'une tranche à l'autre ; au-delà d'environ 16 000 pixels, Chrome recoud mal une capture
      // unique. Les tranches et leurs décalages vont dans <tag>.parts.json ; assemble.py les
      // réunit en <tag>.png (Pillow).
      // Défilement immédiat (pas de défilement doux), en-tête collant rendu statique pour qu'il ne
      // se répète pas en haut de chaque tranche, animations arrêtées (compteurs à leur valeur).
      await s("Runtime.evaluate", { expression: "document.documentElement.style.scrollBehavior = 'auto'; " +
        "document.documentElement.setAttribute('data-motion', 'off'); " +
        "document.querySelectorAll('.site-header').forEach(h => { h.style.position = 'relative'; })" });
      await sleep(600);
      const height = Math.ceil((await s("Page.getLayoutMetrics")).cssContentSize.height);
      const chunk = Math.min(height, Math.floor(7000 / size.scale));
      await s("Emulation.setDeviceMetricsOverride", {
        width: size.width, height: chunk, deviceScaleFactor: size.scale, mobile: size.mobile,
      });
      await sleep(400);
      const parts = [];
      for (let y = 0, n = 0; y < height; y += chunk, n++) {
        await s("Runtime.evaluate", { expression: `window.scrollTo(0, ${y})` });
        await sleep(450);
        const at = await s("Runtime.evaluate", { expression: "window.scrollY", returnByValue: true });
        const shot = await s("Page.captureScreenshot", { format: "png" });
        const name = `${tag}_part${String(n).padStart(2, "0")}.png`;
        writeFileSync(join(out, name), Buffer.from(shot.data, "base64"));
        parts.push({ file: name, y: at.result.value, want: y });
      }
      writeFileSync(join(out, `${tag}.parts.json`), JSON.stringify({ width: size.width, height, scale: size.scale, parts }, null, 1));
      console.log(`${join(out, tag)} : ${parts.length} tranche(s), ${size.width} x ${height}`);
    }
  }
}

ws.close();
proc.kill();
if (problems.length) console.log("Console :\n- " + [...new Set(problems)].join("\n- "));
if (external.length) {
  console.error("REQUÊTES EXTERNES :\n- " + [...new Set(external)].join("\n- "));
  process.exit(1);
}
console.log("aucune requête externe");
