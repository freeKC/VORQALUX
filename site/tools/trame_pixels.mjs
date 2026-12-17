// Trame exacte au pixel : aucun calque de la page ne doit recouvrir le signal émis dans la page.
// Émission réelle dans la page (attribut no-fullscreen, clic de confiance sur le bouton de départ),
// boucle d'affichage figée, capture d'écran de la zone du canvas (pixels physiques) et contenu du
// canvas (toDataURL), écrits côte à côte ; trame_pixels.py les compare. Pour chaque page : thèmes
// sombre et clair, avec la page telle quelle (« corrige ») puis sans la classe has-sender
// (« sans_correctif », le grain revient : la mesure doit le voir).
//
//   python site/build.py --demo <paquet> ; servir site/dist sur http://127.0.0.1:8765
//   node site/tools/trame_pixels.mjs <dossier> "/fr/essayer/,/" 1      (puis 1.25, puis 1.5)
//   python site/tools/trame_pixels.py <dossier>
//
// L'échelle passe par --force-device-scale-factor (un navigateur par échelle) : l'échelle émulée par
// le protocole de débogage met le composant en pause (pixels inexacts).
import { spawn } from "node:child_process";
import { writeFileSync, mkdirSync } from "node:fs";
const OUT = process.argv[2]; mkdirSync(OUT, { recursive: true });
const PAGES = (process.argv[3] || "/fr/essayer/").split(",");
const SCALE = Number(process.argv[4] || 1);
const port = 9500 + Math.floor(Math.random() * 300);
const BROWSER = process.env.CHROME || "C:/Program Files/Google/Chrome/Application/chrome.exe";
const PROFILE = (await import("node:path")).join((await import("node:os")).tmpdir(), `vq-trame-${process.pid}`);
const proc = spawn(BROWSER, ["--headless=new", `--remote-debugging-port=${port}`, `--user-data-dir=${PROFILE}`, "--force-color-profile=srgb", `--force-device-scale-factor=${SCALE}`, "about:blank"]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (let i = 0; i < 50; i++) { try { await (await fetch(`http://127.0.0.1:${port}/json/version`)).json(); break; } catch { await sleep(200); } }
const t = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((x) => x.type === "page");
const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r));
let id = 0; const pend = new Map(); const logs = []; const csp = [];
ws.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m.result || m.error); pend.delete(m.id); }
  if (m.method === "Runtime.exceptionThrown") logs.push("exception " + m.params.exceptionDetails.text);
  if (m.method === "Log.entryAdded") { const tx = m.params.entry.text; if (/Content Security Policy/i.test(tx)) csp.push(tx); } };
const s = (method, params = {}) => new Promise((r) => { const i = ++id; pend.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const ev = async (expr) => { const r = await s("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) return "EXC " + JSON.stringify(r.exceptionDetails).slice(0, 300); return r.result ? r.result.value : r; };
await s("Runtime.enable"); await s("Log.enable"); await s("Page.enable");
await s("Page.addScriptToEvaluateOnNewDocument", { source: "Element.prototype.requestFullscreen = function () { window.__fs = (window.__fs || 0) + 1; return Promise.resolve(); };" });
const cases = [];
for (const path of PAGES) for (const scale of [SCALE]) for (const theme of ["dark", "light"]) for (const variant of ["corrige", "sans_correctif"]) {
  const tag = `${path.replace(/\//g, "_")}x${scale}_${theme}_${variant}`;
  await s("Emulation.setDeviceMetricsOverride", { width: 1600, height: 1100, deviceScaleFactor: 0, mobile: false });
  await s("Page.navigate", { url: "http://127.0.0.1:8765" + path }); await sleep(1500);
  await ev(`localStorage.setItem("vq-theme", "${theme}"); document.documentElement.setAttribute("data-theme", "${theme}"); document.documentElement.style.scrollBehavior = "auto"; 0`);
  if (variant === "sans_correctif") await ev(`document.body.classList.remove("has-sender"); 0`);
  const prep = await ev(`(async () => {
    const zone = document.querySelector(".sender-zone"); zone.scrollIntoView({ block: "start" });
    await customElements.whenDefined("vorqalux-sender");
    const el = zone.querySelector("vorqalux-sender"); el.setAttribute("no-fullscreen", "");
    document.querySelector(".demo-file-btn").click();
    for (let i = 0; i < 100 && el.getAttribute("data-state") !== "ready"; i++) await new Promise((r) => setTimeout(r, 100));
    await new Promise((r) => setTimeout(r, 1500));
    const sb = [...el.shadowRoot.querySelectorAll("button")].find((x) => /(démarrer|start)/i.test(x.textContent) && !/plein|full/i.test(x.textContent));
    if (sb) sb.scrollIntoView({ block: "center" });
    await new Promise((r) => setTimeout(r, 1200));
    const b = [...el.shadowRoot.querySelectorAll("button")].filter((x) => x.getClientRects().length && !x.disabled)
      .map((x) => { const q = x.getBoundingClientRect(); return { t: x.textContent.trim(), r: { x: q.x, y: q.y, width: q.width, height: q.height } }; });
    return { state: el.getAttribute("data-state"), buttons: b.map((x) => x.t), start: b.find((x) => /(démarrer|start)/i.test(x.t) && !/plein|full/i.test(x.t)) };
  })()`);
  const st = prep.start;
  if (!st) { cases.push({ tag, error: "pas de bouton de départ", prep }); continue; }
  const px = st.r.x + st.r.width / 2, py = st.r.y + st.r.height / 2;
  await s("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py }); await sleep(100);
  for (const type of ["mousePressed", "mouseReleased"]) { await s("Input.dispatchMouseEvent", { type, x: px, y: py, button: "left", clickCount: 1 }); await sleep(80); }
  const run = await ev(`(async () => {
    const el = document.querySelector(".sender-zone vorqalux-sender");
    for (let i = 0; i < 100 && el.getAttribute("data-state") !== "sending"; i++) await new Promise((r) => setTimeout(r, 100));
    // Le haut du composant juste sous l'en-tête collant, canvas entier dans la fenêtre.
    const hb = document.querySelector(".site-header").getBoundingClientRect().bottom;
    window.scrollBy(0, el.getBoundingClientRect().top - hb - 8);
    await new Promise((r) => setTimeout(r, 2500));
    const state = el.getAttribute("data-state");
    // Boucle d'affichage figée : la dernière trame reste dans le canvas.
    window.requestAnimationFrame = () => 0;
    await new Promise((r) => setTimeout(r, 600));
    const c = el.shadowRoot.querySelector("canvas"); const r = c.getBoundingClientRect();
    const head = document.querySelector(".site-header").getBoundingClientRect().bottom;
    return { state, fs: window.__fs || 0, w: c.width, h: c.height, x: r.x + scrollX, y: r.y + scrollY, vy: r.y, cw: r.width, ch: r.height, head, vh: innerHeight, dpr: devicePixelRatio,
      data: c.toDataURL("image/png") };
  })()`);
  if (typeof run === "string") { cases.push({ tag, error: run }); continue; }
  const shot = await s("Page.captureScreenshot", { format: "png", clip: { x: run.x, y: run.y, width: run.cw, height: run.ch, scale: 1 } });
  writeFileSync(`${OUT}/${tag}_ecran.png`, Buffer.from(shot.data, "base64"));
  writeFileSync(`${OUT}/${tag}_canvas.png`, Buffer.from(run.data.split(",")[1], "base64"));
  const { data, ...meta } = run; cases.push({ tag, ...meta });
  await ev(`document.querySelector(".sender-zone vorqalux-sender").stop(); 0`); await sleep(300);
}
let prev = []; try { prev = JSON.parse((await import("node:fs")).readFileSync(`${OUT}/cas.json`, "utf8")); } catch {}
writeFileSync(`${OUT}/cas.json`, JSON.stringify(prev.concat(cases), null, 1));
console.log("cas", cases.length, "erreurs", cases.filter((c) => c.error).length, "csp", csp.length, "journal", JSON.stringify(logs.slice(0, 5)));
for (const c of cases) if (c.error) console.log(c.tag, c.error, JSON.stringify(c.prep || "").slice(0, 300));
ws.close(); proc.kill();
await sleep(500);
try { (await import("node:fs")).rmSync(PROFILE, { recursive: true, force: true }); } catch {}
