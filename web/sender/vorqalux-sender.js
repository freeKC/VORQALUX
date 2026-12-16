// <vorqalux-sender> : émetteur VORQALUX dans le navigateur, EXPÉRIMENTAL (IND-I3-02).
//
// Module ES sans dépendance ni outil de construction. Le même fichier sert de Worker
// (`new Worker(import.meta.url, { type: "module" })`) : le calcul (préparation du fichier,
// rendu des états par le module WebAssembly `vorqalux-sender.wasm`, crates/web-tx) tourne hors du
// fil de l'affichage ; le fil principal ne fait que dessiner sur le canvas, en pixels physiques
// exacts, au rythme de requestAnimationFrame, chaque état pendant une durée en TEMPS (50 ms).
//
// Format émis : exactement celui de l'émetteur Android (FF1 à types mêlés, mêmes défauts que le
// parcours simple « Envoyer »), marqué EXPÉRIMENTAL ; trame décidée par la règle partagée
// fit_surface pour la zone de l'élément. Aucun canal retour. Requêtes réseau du composant : le
// module `.wasm` et le script lui-même (Worker) au chargement, et le fichier de l'attribut `src`
// s'il est donné et choisi ; le fichier du visiteur n'est jamais envoyé nulle part.
//
// Sécurité du visiteur : rien ne s'affiche avant un geste volontaire (bouton « Démarrer », après
// l'avertissement de scintillement, actif seulement après un délai) ; arrêt immédiat par le
// bouton, un appui sur la zone, la touche Échap, la sortie du plein écran, le masquage de
// l'onglet, le retrait de l'élément ; après un arrêt, reprendre exige deux gestes distincts et
// espacés, l'avertissement étant de nouveau présenté.
//
// Contrat : web/sender/README.md § 2.

const ABI = 1;
const IS_WORKER = typeof WorkerGlobalScope !== "undefined" && globalThis instanceof WorkerGlobalScope;

/** Nom de fichier gardé (octets UTF-8) : la limite du manifeste V1. */
const NAME_MAX_BYTES = 128;

/** Tronque `name` à `max` octets UTF-8 sans couper un caractère. */
function truncUtf8(name, max) {
  const b = new TextEncoder().encode(String(name || ""));
  if (b.length <= max) return b;
  let n = max;
  while (n > 0 && (b[n] & 0xc0) === 0x80) n -= 1;
  return b.slice(0, n);
}

// ---------------------------------------------------------------------------------------------
// Moteur (exécuté dans le Worker). Messages reçus : init, prepare, fit, start, credit, halt ;
// envoyés : ready, progress, prepared, fitted, started, state, error. Toute exception venue du
// module (piège) est FATALE : l'instance est inutilisable, le fil principal jette le Worker.

function createEngine(post) {
  let x = null;
  let dead = false;
  let gen = 0;
  let credits = 0;
  let running = false;
  let scheduled = false;
  let frameW = 0;
  let frameH = 0;
  let currentReq = 0; // demande de préparation en cours (étiquette des progressions)
  const pool = [];

  const text = () => new TextDecoder().decode(
    new Uint8Array(x.memory.buffer, x.vq_web_text_ptr(), x.vq_web_text_len()));
  const msgOf = (e) => `module : ${e && e.message ? e.message : e}`;
  const fatal = (where, e, extra = {}) => {
    dead = true;
    running = false;
    post({ t: "error", where, message: msgOf(e), fatal: true, gen, ...extra });
  };

  // Production : un état par tour de boucle d'événements, tant qu'il reste du crédit.
  function pump() {
    scheduled = false;
    if (dead || !running || credits <= 0) return;
    let r;
    try {
      r = x.vq_web_next(4);
      if (r === 0) { running = false; return; }
      if (r < 0) { running = false; post({ t: "error", where: "render", message: text(), gen }); return; }
      const len = x.vq_web_frame_len();
      let buf = null;
      while (pool.length) {
        const b = pool.pop();
        if (b.byteLength === len) { buf = b; break; }
      }
      if (!buf) buf = new ArrayBuffer(len);
      new Uint8Array(buf).set(new Uint8Array(x.memory.buffer, x.vq_web_frame_ptr(), len));
      credits -= 1;
      post({ t: "state", gen, w: frameW, h: frameH, counter: x.vq_web_state_counter() >>> 0,
        type: x.vq_web_state_type(), buffer: buf }, [buf]);
    } catch (e) {
      fatal("render", e);
      return;
    }
    schedule();
  }
  function schedule() {
    if (!scheduled && running && credits > 0 && !dead) { scheduled = true; setTimeout(pump, 0); }
  }

  return async function onMessage(m) {
    if (dead && m.t !== "halt") {
      post({ t: "error", where: m.t, message: "module arrêté après une erreur fatale", fatal: true, req: m.req, gen: m.gen });
      return;
    }
    switch (m.t) {
      case "init": {
        try {
          const inst = await WebAssembly.instantiate(m.module, {
            vorqalux: { progress: (done, total) => post({ t: "progress", req: currentReq, done, total }) },
          });
          x = inst.exports;
          if (x.vq_web_abi() !== ABI) throw new Error(`interface ${x.vq_web_abi()}, ${ABI} attendue`);
          post({ t: "ready", maxBytes: x.vq_web_max_file_bytes() });
        } catch (e) {
          fatal("init", e);
        }
        break;
      }
      case "prepare": {
        running = false;
        currentReq = m.req;
        try {
          const data = new Uint8Array(m.buffer);
          const p = x.vq_web_input(data.length);
          if (p === 0) { post({ t: "error", where: "prepare", req: m.req, message: text() }); break; }
          new Uint8Array(x.memory.buffer, p, data.length).set(data);
          // Nom borné AVANT l'écriture : le module ne réserve que la longueur demandée, et la
          // refuse au-delà de sa borne (aucune écriture hors du tampon).
          const name = truncUtf8(m.name, NAME_MAX_BYTES);
          const q = x.vq_web_name(name.length);
          if (q === 0 && name.length > 0) { post({ t: "error", where: "prepare", req: m.req, message: text() }); break; }
          if (name.length > 0) new Uint8Array(x.memory.buffer, q, name.length).set(name);
          const t0 = performance.now();
          const r = x.vq_web_prepare();
          if (r !== 1) { post({ t: "error", where: "prepare", req: m.req, message: text() }); break; }
          post({ t: "prepared", req: m.req, info: JSON.parse(text()), ms: performance.now() - t0 });
        } catch (e) {
          fatal("prepare", e, { req: m.req });
        }
        break;
      }
      case "fit": {
        try {
          const r = x.vq_web_fit(m.w, m.h, m.hz);
          post({ t: "fitted", req: m.req, ok: r === 1, info: r === 1 ? JSON.parse(text()) : null, message: r === 1 ? null : text() });
        } catch (e) {
          fatal("fit", e, { req: m.req });
        }
        break;
      }
      case "start": {
        gen = m.gen;
        credits = m.credits;
        running = false;
        pool.length = 0;
        try {
          const r = x.vq_web_start(m.w, m.h, m.hz, m.counter >>> 0);
          if (r !== 1) {
            // −2 : zone refusée par la règle (trop petite) ; le reste est une erreur.
            post({ t: "error", where: "start", gen: m.gen, zone: r === -2, message: text() });
            break;
          }
          const info = JSON.parse(text());
          frameW = info.frame_width;
          frameH = info.frame_height;
          running = true;
          post({ t: "started", gen: m.gen, info });
          schedule();
        } catch (e) {
          gen = m.gen;
          fatal("start", e);
        }
        break;
      }
      case "credit": {
        if (m.buffer && pool.length < 4) pool.push(m.buffer);
        if (m.gen === gen) { credits += 1; schedule(); }
        break;
      }
      case "halt": {
        running = false;
        credits = 0;
        gen = -1;
        try { if (x && !dead) x.vq_web_halt(); } catch { dead = true; }
        break;
      }
      case "reset": {
        // Élément retiré : fichier et émission libérés, module gardé pour une réinsertion.
        running = false;
        credits = 0;
        gen = -1;
        try { if (x && !dead) x.vq_web_close(); } catch { dead = true; }
        break;
      }
      default:
        break;
    }
  };
}

if (IS_WORKER) {
  const handle = createEngine((m, transfer) => globalThis.postMessage(m, transfer || []));
  globalThis.onmessage = (e) => { handle(e.data); };
}

// ---------------------------------------------------------------------------------------------
// Fil principal : élément personnalisé.

const TEXTS = {
  en: {
    sep: ": ",
    title: "VORQALUX sender (experimental)",
    intro: "Choose a file. It stays in this browser: nothing is uploaded. The screen then sends it as light to the VORQALUX app (“Receive”).",
    choose: "Choose a file",
    useSrc: (n) => `Send “${n}”`,
    drop: "or drop it here",
    reading: "Reading the file…",
    preparing: "Preparing…",
    cancel: "Cancel",
    tooBig: (max) => `File too large: ${max} at most.`,
    empty: "Empty file: nothing to send.",
    warnTitle: "Warning: flashing screen",
    warnText: "During sending, this area changes image about 20 times per second. This flicker may trigger seizures in people with photosensitive epilepsy and is unpleasant for anyone. Do not look at it: aim the other device’s camera at it.",
    warnStop: "The “Stop” button, a click or tap on the area, the Escape key or leaving the tab stop the sending immediately. If the size of the area changes, sending pauses, then resumes by itself in the new area.",
    reducedMotion: "Your system asks for reduced motion: this sending is a fast flicker by nature.",
    start: "I understand, start sending",
    again: "Send again…",
    another: "Choose another file",
    measuring: "Measuring the screen…",
    sending: "Sending",
    stop: "Stop",
    stopped: "Sending stopped",
    reasons: { button: "by the Stop button", pointer: "by a click or tap on the area", escape: "by the Escape key",
      hidden: "because the tab was hidden", pagehide: "because the page was left", "fullscreen-exit": "by leaving full screen",
      removed: "because the element was removed", "new-file": "for a new file", api: "by the page", error: "by an error" },
    resized: "Size changed: sending resumes in the new area…",
    cadence: "Screen rate changed: measuring again…",
    tooSmall: "Area too small for sending: enlarge the window.",
    inexact: "Sending paused: the browser scales this area (pinch zoom or page transform), so pixels would not be exact. Undo the pinch zoom to resume.",
    ready: (n, s) => `Ready: ${n} (${s}).`,
    plan: (w, h, m, p, reduced) => `Frame in this area: ${w} × ${h} pixels, module ${m}, ${reduced ? "reduced program" : "program"} ${p}.`,
    hint: "On the phone: open VORQALUX, tap “Receive” and aim at this area.",
    stats: (shown, prolonged, hz) => `${shown} states shown, ${prolonged} held longer, screen ${hz} Hz`,
    minTime: (s) => `at least ${s} per pass`,
    error: "Error",
    noWorker: "This page cannot start the sender’s Worker (script from another site, or blocked).",
    unsupported: "This browser cannot run the sender (WebAssembly, Worker or canvas missing).",
    experimental: "Experimental format (same as the VORQALUX Android app). Nothing confirms reception: the sender cannot know whether the file arrived.",
    sizeUnit: ["B", "KiB", "MiB"],
  },
  fr: {
    sep: " : ",
    title: "Émetteur VORQALUX (expérimental)",
    intro: "Choisissez un fichier. Il reste dans ce navigateur : rien n’est envoyé sur internet. L’écran le transmet ensuite en lumière à l’application VORQALUX (« Recevoir »).",
    choose: "Choisir un fichier",
    useSrc: (n) => `Envoyer « ${n} »`,
    drop: "ou déposez-le ici",
    reading: "Lecture du fichier…",
    preparing: "Préparation…",
    cancel: "Annuler",
    tooBig: (max) => `Fichier trop gros : ${max} au plus.`,
    empty: "Fichier vide : rien à envoyer.",
    warnTitle: "Attention : écran clignotant",
    warnText: "Pendant l’envoi, cette zone change d’image environ 20 fois par seconde. Ce scintillement peut provoquer des crises chez les personnes atteintes d’épilepsie photosensible et gêner tout le monde. Ne la regardez pas : visez-la avec la caméra de l’autre appareil.",
    warnStop: "Le bouton « Arrêter », un clic ou un appui sur la zone, la touche Échap ou le changement d’onglet arrêtent l’envoi immédiatement. Si la taille de la zone change, l’envoi s’interrompt puis reprend de lui-même dans la nouvelle zone.",
    reducedMotion: "Votre système demande de réduire les animations : cet envoi est par nature un scintillement rapide.",
    start: "J’ai compris, démarrer l’envoi",
    again: "Envoyer de nouveau…",
    another: "Choisir un autre fichier",
    measuring: "Mesure de l’écran…",
    sending: "Envoi en cours",
    stop: "Arrêter",
    stopped: "Envoi arrêté",
    reasons: { button: "par le bouton « Arrêter »", pointer: "par un clic ou un appui sur la zone", escape: "par la touche Échap",
      hidden: "parce que l’onglet a été masqué", pagehide: "parce que la page a été quittée", "fullscreen-exit": "par la sortie du plein écran",
      removed: "parce que l’élément a été retiré", "new-file": "pour un nouveau fichier", api: "par la page", error: "par une erreur" },
    resized: "Taille changée : l’envoi reprend dans la nouvelle zone…",
    cadence: "Cadence de l’écran changée : nouvelle mesure…",
    tooSmall: "Zone trop petite pour l’envoi : agrandissez la fenêtre.",
    inexact: "Envoi interrompu : le navigateur met cette zone à l’échelle (zoom à deux doigts ou transformation de la page), les pixels ne seraient pas exacts. Annulez le zoom à deux doigts pour reprendre.",
    ready: (n, s) => `Prêt : ${n} (${s}).`,
    plan: (w, h, m, p, reduced) => `Trame dans cette zone : ${w} × ${h} pixels, module ${m}, ${reduced ? "programme réduit" : "programme"} ${p}.`,
    hint: "Sur le téléphone : ouvrez VORQALUX, touchez « Recevoir » et visez cette zone.",
    stats: (shown, prolonged, hz) => `${shown} états montrés, ${prolonged} prolongés, écran ${hz} Hz`,
    minTime: (s) => `au moins ${s} par tour`,
    error: "Erreur",
    noWorker: "Cette page ne peut pas lancer le Worker de l’émetteur (script d’un autre site, ou bloqué).",
    unsupported: "Ce navigateur ne peut pas faire tourner l’émetteur (WebAssembly, Worker ou canvas absent).",
    experimental: "Format expérimental (celui de l’application Android VORQALUX). Rien ne confirme la réception : l’émetteur ne peut pas savoir si le fichier est arrivé.",
    sizeUnit: ["o", "Kio", "Mio"],
  },
};

/** Marge noire autour de la zone de la trame (pixels physiques), comme l'application Android. */
const MARGIN_PX = 8;
/** États prêts d'avance au plus (absorbe les pointes de rendu du Worker). */
const AHEAD = 4;
/** Intervalles de rafraîchissement mesurés avant l'émission (Android : 120). */
const CALIBRATION_INTERVALS = 60;
/** Durée maximale de la mesure (ms). */
const CALIBRATION_TIMEOUT_MS = 4000;
/** Attente d'une taille stable avant de reprendre après un changement (ms, comme Windows). */
const DEBOUNCE_MS = 400;
/** Durée d'un état demandée (ms) et plancher de garde (90 %) contre une cadence mal mesurée. */
const STATE_MS = 50;
const STATE_FLOOR_MS = 0.9 * STATE_MS;
/** Contrôle continu de la cadence : rafraîchissements par fenêtre, écart qui relance la mesure. */
const CADENCE_WINDOW = 120;
const CADENCE_TOLERANCE = 0.05;
/** Bouton de démarrage inactif après l'affichage de l'avertissement (ms). */
const START_ARM_MS = 1000;
/** Bouton « Envoyer de nouveau » inactif après un arrêt (ms). */
const AGAIN_ARM_MS = 1500;

let moduleCache = null;
function loadModule() {
  if (!moduleCache) {
    const url = new URL("vorqalux-sender.wasm", import.meta.url);
    moduleCache = (async () => {
      const res = await fetch(url);
      if (!res.ok) throw new Error(`${url} : HTTP ${res.status}`);
      // Compilation en flux si le serveur annonce application/wasm ; sinon (type absent ou
      // refusé), compilation après téléchargement complet.
      if (WebAssembly.compileStreaming && (res.headers.get("content-type") || "").startsWith("application/wasm")) {
        try {
          return await WebAssembly.compileStreaming(res.clone());
        } catch { /* repli ci-dessous */ }
      }
      return WebAssembly.compile(await res.arrayBuffer());
    })();
    moduleCache.catch(() => { moduleCache = null; });
  }
  return moduleCache;
}

/**
 * Échéance du changement d'état à l'instant `ts` (ms, rappel de requestAnimationFrame) : l'état
 * montré à `shownAt` a tenu sa durée en TEMPS (`stateMs`, tenue × période), à une demi-période
 * près pour arrondir au rafraîchissement le plus proche ; jamais moins de 45 ms (garde contre une
 * cadence mal mesurée, sans effet aux cadences mesurées justes). Un rappel manqué ne prolonge
 * pas l'état au-delà de son échéance ; un état n'est jamais sauté.
 */
function isDue(ts, shownAt, stateMs, hz) {
  return shownAt === null || ts - shownAt >= Math.max(stateMs - 500 / hz, STATE_FLOOR_MS);
}

/** Cadence d'après des instants de rafraîchissement (ms), règle de TxCadence.measure (Android). */
function measureHz(times) {
  const iv = [];
  for (let i = 1; i < times.length; i += 1) {
    const d = times[i] - times[i - 1];
    if (d > 0) iv.push(d);
  }
  if (iv.length < 30) return null;
  const sorted = [...iv].sort((a, b) => a - b);
  const med = sorted[Math.floor(sorted.length / 2)];
  const kept = iv.filter((d) => d >= med / 2 && d <= (med * 3) / 2);
  if (kept.length < 30) return null;
  const mean = kept.reduce((a, b) => a + b, 0) / kept.length;
  const hz = 1000 / mean;
  return hz > 1 && hz <= 1000 ? hz : null;
}

const STYLE = `
:host { display: block; position: relative; min-height: 320px; background: #000; color: #e8e8e8;
  font: 15px/1.45 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; contain: content; }
:host([hidden]), [hidden] { display: none !important; }
:host([fill]) { position: fixed; inset: 0; min-height: 0; z-index: 1; }
.root { position: absolute; inset: 0; display: flex; flex-direction: column; }
.bar { flex: 0 0 auto; display: flex; align-items: center; gap: 12px; padding: 0 10px;
  background: #15171c; border-bottom: 1px solid #2a2d35; height: 44px; box-sizing: border-box; overflow: hidden; }
.bar .status { flex: 1 1 auto; font-size: 13px; color: #b8bcc6; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.stage { position: relative; flex: 1 1 auto; min-height: 0; background: #000; }
canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block;
  image-rendering: pixelated; image-rendering: crisp-edges; background: #000; }
.panel { position: absolute; inset: 0; overflow: auto; display: flex; align-items: center; justify-content: center;
  padding: 16px; box-sizing: border-box; background: #0b0c10; }
.panel.top { align-items: flex-start; justify-content: flex-start; }
.card { max-width: 560px; width: 100%; }
h2 { font-size: 18px; margin: 0 0 8px; color: #fff; }
p { margin: 0 0 10px; }
.warn { border: 1px solid #c9a227; background: #2a2410; padding: 10px 12px; border-radius: 6px; margin: 10px 0; }
.warn strong { color: #ffd34d; display: block; margin-bottom: 4px; }
.small { font-size: 13px; color: #9aa0ab; }
.err { color: #ff8a80; }
button { font: inherit; padding: 9px 16px; border-radius: 6px; border: 1px solid #4a6ee0; background: #2f55d4;
  color: #fff; cursor: pointer; margin: 4px 8px 4px 0; }
button:disabled { opacity: 0.45; cursor: default; }
button.secondary { background: transparent; color: #cfd6ff; border-color: #4a4f5c; }
button.stop { background: #c62828; border-color: #e57373; font-weight: 600; min-width: 96px; padding: 5px 14px; margin: 0; }
button:focus-visible { outline: 3px solid #ffd34d; outline-offset: 2px; }
progress { width: 100%; height: 10px; }
.drop { outline: 2px dashed #4a6ee0; outline-offset: -8px; }
`;

// Feuille de style du composant : feuille construite (adoptedStyleSheets), admise par une politique
// de sécurité sans 'unsafe-inline' ; repli sur un élément <style> pour les navigateurs sans
// feuilles construites (refusé par une telle politique : composant sans mise en forme, mais le
// canvas garde sa taille, fixée par le CSSOM).
let sheetCache = null;
function applyStyle(root) {
  try {
    if (!sheetCache) {
      sheetCache = new CSSStyleSheet();
      sheetCache.replaceSync(STYLE);
    }
    root.adoptedStyleSheets = [sheetCache];
    return;
  } catch { /* repli */ }
  const st = document.createElement("style");
  st.textContent = STYLE;
  root.prepend(st);
}

function fmtSize(n, units) {
  // Virgule décimale en français (unités « o, Kio, Mio »).
  const d = (v) => (units[0] === "o" ? v.toFixed(1).replace(".", ",") : v.toFixed(1));
  if (n < 1024) return `${n} ${units[0]}`;
  if (n < 1024 * 1024) return `${d(n / 1024)} ${units[1]}`;
  return `${d(n / 1048576)} ${units[2]}`;
}
function fmtSeconds(s) {
  const m = Math.floor(s / 60);
  const r = Math.round(s - 60 * m);
  return m > 0 ? `${m} min ${String(r).padStart(2, "0")} s` : `${Math.max(1, r)} s`;
}
const esc = (v) => String(v).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;" }[c]));

// Dans le Worker, HTMLElement n'existe pas : la classe y est déclarée sur une base vide, jamais
// enregistrée.
const BaseElement = IS_WORKER || typeof HTMLElement === "undefined" ? class {} : HTMLElement;

class VorqaluxSender extends BaseElement {
  static get observedAttributes() { return ["lang", "src", "name"]; }

  constructor() {
    super();
    this._state = "idle";
    this._worker = null;
    this._engine = null;
    this._engineReady = null;
    this._maxBytes = 0;
    this._file = null; // { name, size, info, req }
    this._req = 0;
    this._progress = null;
    this._message = null;
    this._messageIsError = false;
    this._stopReason = null;
    this._warningShown = false;
    this._gen = 0;
    this._queue = [];
    this._raf = 0;
    this._shownAt = null;
    this._shown = 0;
    this._prolonged = 0;
    this._lateCounted = false;
    this._hz = null;
    this._info = null;
    this._calib = [];
    this._calibStart = 0;
    this._mon = [];
    this._nextCounter = null;
    this._startPending = false;
    this._phys = [0, 0];
    this._resizeTimer = 0;
    this._wakeLock = null;
    this._fullscreenByUs = false;
    this._t0 = 0;
    this._plan = null;
    this._exactBox = false;
    this._armTimers = [];
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `<div class="root" part="root">
  <div class="bar" part="bar"><button class="stop" type="button" hidden></button><span class="status" role="status" aria-live="polite"></span></div>
  <div class="stage" part="stage"><canvas aria-hidden="true"></canvas><div class="panel"><div class="card"></div></div></div>
</div><input type="file" hidden>`;
    applyStyle(root);
    this._root = root.querySelector(".root");
    this._stopBtn = root.querySelector("button.stop");
    this._status = root.querySelector(".status");
    this._canvas = root.querySelector("canvas");
    this._panel = root.querySelector(".panel");
    this._card = root.querySelector(".card");
    this._input = root.querySelector("input");
    // Taille du canvas par le CSSOM (permis par la politique de sécurité) : sans feuille de
    // style, le canvas prendrait la taille de son tampon et chaque redimensionnement du tampon
    // le ferait grandir (boucle).
    Object.assign(this._canvas.style, { position: "absolute", left: "0", top: "0", width: "100%", height: "100%", display: "block" });
    this._ctx = null;
    this._onKey = (e) => { if (e.key === "Escape" && this._active()) { e.preventDefault(); this._stop("escape"); } };
    this._onVisibility = () => { if (document.visibilityState !== "visible" && this._active()) this._stop("hidden"); };
    this._onPageHide = () => { if (this._active()) this._stop("pagehide"); };
    this._onFullscreen = () => {
      if (this._fullscreenByUs && document.fullscreenElement !== this && this._active()) {
        this._fullscreenByUs = false;
        this._stop("fullscreen-exit");
      }
    };
    this._onViewport = () => this._checkExact();
    this._stopBtn.addEventListener("click", () => this._stop("button"));
    this._canvas.addEventListener("pointerdown", () => { if (this._active()) this._stop("pointer"); });
    this._input.addEventListener("change", () => {
      const f = this._input.files && this._input.files[0];
      this._input.value = "";
      if (f) this.prepare(f, f.name);
    });
    this.addEventListener("dragover", (e) => {
      if (this._accepts()) { e.preventDefault(); this._panel.classList.add("drop"); }
    });
    this.addEventListener("dragleave", () => this._panel.classList.remove("drop"));
    this.addEventListener("drop", (e) => {
      this._panel.classList.remove("drop");
      const f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
      if (f && this._accepts()) { e.preventDefault(); this.prepare(f, f.name); }
    });
    this._ro = new ResizeObserver((entries) => this._onResize(entries));
  }

  /** État courant (idle, reading, preparing, ready, arming, sending, suspended, stopped, error). */
  get state() { return this._state; }

  get _lang() {
    let l = (this.getAttribute("lang") || "").toLowerCase();
    if (!l || l === "auto") l = (l === "auto" ? "" : document.documentElement.lang) || navigator.language || "en";
    return l.toLowerCase().startsWith("fr") ? "fr" : "en";
  }

  get _t() { return TEXTS[this._lang]; }

  connectedCallback() {
    clearTimeout(this._dropTimer);
    try {
      this._ro.observe(this._canvas, { box: "device-pixel-content-box" });
      this._exactBox = true;
    } catch {
      this._ro.observe(this._canvas);
      this._exactBox = false;
    }
    document.addEventListener("keydown", this._onKey, true);
    document.addEventListener("visibilitychange", this._onVisibility);
    document.addEventListener("fullscreenchange", this._onFullscreen);
    window.addEventListener("pagehide", this._onPageHide);
    if (window.visualViewport) window.visualViewport.addEventListener("resize", this._onViewport);
    if (typeof WebAssembly !== "object" || typeof Worker !== "function" || !this._canvas.getContext) {
      this._setState("error");
      this._render(this._t.unsupported, true);
      return;
    }
    this._ensureEngine().catch((e) => this._fatal("init", e));
    this._render();
  }

  disconnectedCallback() {
    // Retrait : arrêt, Worker jeté, retour à l'état initial (un fichier préparé ne survit pas :
    // une réinsertion repart de zéro, aucun démarrage vers un Worker sans fichier).
    if (this._active()) this._stop("removed");
    this._ro.disconnect();
    document.removeEventListener("keydown", this._onKey, true);
    document.removeEventListener("visibilitychange", this._onVisibility);
    document.removeEventListener("fullscreenchange", this._onFullscreen);
    window.removeEventListener("pagehide", this._onPageHide);
    if (window.visualViewport) window.visualViewport.removeEventListener("resize", this._onViewport);
    clearTimeout(this._resizeTimer);
    this._disarm();
    // Worker gardé 10 s (réinsertion sans nouveau chargement du script, possible hors ligne),
    // libéré de son fichier tout de suite, puis arrêté.
    this._post({ t: "reset" });
    clearTimeout(this._dropTimer);
    this._dropTimer = setTimeout(() => this._dropEngine(), 10000);
    this._file = null;
    this._message = null;
    this._stopReason = null;
    this._setState("idle");
  }

  attributeChangedCallback() { if (!this._active()) this._render(this._message, this._messageIsError); }

  // ------------------------------------------------------------------- moteur

  _ensureEngine() {
    if (this._engineReady) return this._engineReady;
    this._engineReady = (async () => {
      const module = await loadModule();
      let resolveReady;
      let rejectReady;
      let settled = false;
      const ready = new Promise((res, rej) => { resolveReady = res; rejectReady = rej; });
      const onMsg = (m) => {
        if (m.t === "ready") { settled = true; this._maxBytes = m.maxBytes; resolveReady(); return; }
        if (m.t === "error" && m.where === "init") { settled = true; rejectReady(new Error(m.message)); return; }
        this._onEngine(m);
      };
      let worker;
      try {
        worker = new Worker(import.meta.url, { type: "module", name: "vorqalux-sender" });
      } catch {
        // Aucun repli sur le fil principal : le rendu y retarderait l'arrêt (relecture R4).
        throw new Error(this._t.noWorker);
      }
      const workerFailed = (msg) => {
        if (!settled) { settled = true; rejectReady(new Error(msg)); } else this._fatal("worker", msg);
      };
      worker.onmessage = (e) => onMsg(e.data);
      worker.onerror = (e) => { e.preventDefault(); workerFailed(`Worker${this._t.sep}${e.message || this._t.noWorker}`); };
      worker.onmessageerror = () => workerFailed("Worker : message illisible");
      this._worker = worker;
      this._engine = { post: (m, tr) => worker.postMessage(m, tr || []) };
      this._engine.post({ t: "init", module });
      await ready;
    })();
    this._engineReady.catch(() => { this._dropEngine(); });
    return this._engineReady;
  }

  _post(m, tr) {
    if (this._engine) this._engine.post(m, tr);
  }

  _dropEngine() {
    if (this._worker) this._worker.terminate();
    this._worker = null;
    this._engine = null;
    this._engineReady = null;
  }

  _onEngine(m) {
    if (m.t === "error" && m.fatal) {
      // Piège du module : instance perdue ; tout fichier préparé est à refaire.
      this._fatal(m.where, m.message);
      return;
    }
    switch (m.t) {
      case "progress":
        if (this._state === "preparing" && this._file && m.req === this._file.req) {
          this._progress = m.total > 0 ? m.done / m.total : null;
          const bar = this._card.querySelector("progress");
          if (bar && this._progress !== null) bar.value = this._progress;
          this._emit("vorqalux-progress", { phase: "prepare", done: m.done, total: m.total });
        }
        break;
      case "prepared":
        // Réponse liée à sa demande : une préparation dépassée par une autre est ignorée.
        if (this._state !== "preparing" || !this._file || m.req !== this._file.req) break;
        this._file.info = m.info;
        this._file.prepareMs = m.ms;
        this._nextCounter = null;
        this._stopReason = null;
        this._message = null;
        this._setState("ready");
        this._emit("vorqalux-ready", { name: m.info.file_name, size: m.info.file_size,
          sha256: m.info.file_sha256, manifestId: m.info.manifest_id, chunks: m.info.chunk_count,
          prepareMs: m.ms });
        this._render();
        this._requestPlan();
        break;
      case "fitted":
        if (m.req === this._planReq) {
          this._plan = m.ok ? m.info : { error: m.message };
          const p = this._card.querySelector(".plan");
          if (p) p.textContent = this._planText();
        }
        break;
      case "started":
        if (m.gen !== this._gen || !this._active()) break;
        this._info = m.info;
        this._nextCounter = m.info.initial_counter;
        this._startPending = true;
        this._setState("sending");
        this._showBar();
        break;
      case "state":
        if (m.gen !== this._gen || this._state !== "sending") {
          this._post({ t: "credit", gen: -2, buffer: m.buffer }, [m.buffer]);
          break;
        }
        this._queue.push(m);
        break;
      case "error":
        if (m.where === "prepare") {
          if (this._file && m.req === this._file.req) this._fail("prepare", m.message);
          break;
        }
        if (m.where === "start" && m.gen === this._gen && this._active()) {
          if (m.zone) {
            // Zone refusée par la règle : écran sombre, reprise au prochain changement de taille.
            this._clear();
            this._setState("suspended");
            this._status.textContent = `${this._t.tooSmall} (${m.message})`;
          } else {
            this._fail("start", m.message);
          }
          break;
        }
        if (m.gen !== undefined && m.gen !== this._gen) break;
        this._fail(m.where, m.message);
        break;
      default:
        break;
    }
  }

  // ------------------------------------------------------------------- API

  /**
   * Prépare `blob` (File ou Blob : fichier choisi, déposé, ou fourni par la page), annoncé sous
   * `name`. Aucun signal n'est affiché, aucun octet ne quitte le navigateur (le contenu va au
   * Worker du composant, rien d'autre).
   */
  async prepare(blob, name) {
    const T = this._t;
    if (this._active()) this._stop("new-file");
    this._disarm();
    const req = (this._req += 1);
    this._file = { name: String(name || (blob && blob.name) || "fichier.bin").split(/[\\/]/).pop(), size: blob ? blob.size : 0, info: null, req };
    try {
      await this._ensureEngine();
    } catch (e) {
      if (this._file && this._file.req === req) this._fatal("init", e);
      return;
    }
    if (!this._file || this._file.req !== req) return;
    if (!blob || blob.size === 0) { this._fail("prepare", T.empty); return; }
    if (blob.size > this._maxBytes) { this._fail("prepare", T.tooBig(fmtSize(this._maxBytes, T.sizeUnit))); return; }
    this._progress = null;
    this._message = null;
    this._setState("reading");
    this._render();
    this._emit("vorqalux-progress", { phase: "read", done: 0, total: blob.size });
    let buffer;
    try {
      buffer = await blob.arrayBuffer();
    } catch (e) {
      if (this._file && this._file.req === req) this._fail("read", e);
      return;
    }
    if (this._state !== "reading" || !this._file || this._file.req !== req || !this._engine) return;
    this._emit("vorqalux-progress", { phase: "read", done: blob.size, total: blob.size });
    this._setState("preparing");
    this._render();
    this._post({ t: "prepare", req, name: this._file.name, buffer }, [buffer]);
  }

  /** Arrêt immédiat (sans effet hors émission). */
  stop() { if (this._active()) this._stop("api"); }

  // ------------------------------------------------------------------- émission

  _active() { return this._state === "arming" || this._state === "sending" || this._state === "suspended"; }

  _accepts() { return ["idle", "ready", "stopped", "error"].includes(this._state); }

  _start(ev, btn) {
    // Geste volontaire exigé : clic réel, sur le bouton actif sous l'avertissement affiché, dont
    // l'appui a COMMENCÉ après l'activation du bouton (un double appui réflexe ne démarre rien).
    if (!ev || !ev.isTrusted || this._state !== "ready" || !this._warningShown) return;
    if (!btn || btn.disabled || !btn._armedAt) return;
    const keyboard = ev.detail === 0;
    if (!keyboard && !(btn._downAt && btn._downAt >= btn._armedAt)) return;
    if (!this._file || !this._file.info) return;
    if (!this._context()) { this._fail("canvas", this._t.unsupported); return; }
    this._disarm();
    this._queue = [];
    this._shown = 0;
    this._prolonged = 0;
    this._t0 = performance.now();
    this._stopReason = null;
    this._panel.hidden = true;
    const inWindow = this.hasAttribute("no-fullscreen") || /^#(fenetre|window)$/.test(location.hash);
    if (!inWindow && this.requestFullscreen && !document.fullscreenElement) {
      this.requestFullscreen({ navigationUI: "hide" }).then(() => {
        // Arrêt survenu pendant la demande : on rend le plein écran aussitôt (relecture R6).
        if (this._active()) this._fullscreenByUs = true;
        else if (document.fullscreenElement === this) document.exitFullscreen().catch(() => {});
      }).catch(() => {});
    }
    if (navigator.wakeLock && navigator.wakeLock.request) {
      navigator.wakeLock.request("screen").then((l) => {
        if (this._active()) this._wakeLock = l; else l.release().catch(() => {});
      }).catch(() => {});
    }
    this._arm();
    this._raf = requestAnimationFrame((t) => this._frame(t));
    this._stopBtn.focus({ preventScroll: true });
  }

  /** Mesure de la cadence (écran noir), puis démarrage ou reprise. */
  _arm() {
    this._gen += 1;
    this._queue = [];
    this._info = null;
    this._shownAt = null;
    this._hz = null;
    this._calib = [];
    this._mon = [];
    this._calibStart = performance.now();
    this._clear();
    this._setState("arming");
    this._showBar();
    this._status.textContent = this._t.measuring;
  }

  _zone() {
    const [w, h] = this._phys;
    return [Math.max(0, w - 2 * MARGIN_PX), Math.max(0, h - 2 * MARGIN_PX)];
  }

  /** Pixels exacts : boîte physique connue (ou taille entière), ni zoom à deux doigts ni transformation. */
  _pixelsExact() {
    const vv = window.visualViewport;
    if (vv && Math.abs(vv.scale - 1) > 0.001) return false;
    const r = this._canvas.getBoundingClientRect();
    if (Math.abs(r.width - this._canvas.offsetWidth) > 1 || Math.abs(r.height - this._canvas.offsetHeight) > 1) return false;
    const dpr = window.devicePixelRatio || 1;
    if (!this._exactBox) {
      const fw = r.width * dpr;
      const fh = r.height * dpr;
      if (Math.abs(fw - Math.round(fw)) > 0.01 || Math.abs(fh - Math.round(fh)) > 0.01) return false;
    }
    return Math.abs(this._phys[0] - r.width * dpr) <= 1 && Math.abs(this._phys[1] - r.height * dpr) <= 1;
  }

  /** Démarrage (premier de ce fichier : compteur au hasard) ou reprise (compteur continué). */
  _requestStart() {
    if (!this._pixelsExact()) { this._suspend(this._t.inexact); return; }
    const [zw, zh] = this._zone();
    this._gen += 1;
    this._queue = [];
    this._shownAt = null;
    this._clear();
    if (this._nextCounter === null) {
      const r = new Uint32Array(1);
      crypto.getRandomValues(r); // compteur initial au hasard (ADR 0012 D1)
      this._nextCounter = r[0];
    }
    // Reprise : compteur qui suit le dernier état MONTRÉ (les états préparés d'avance et jamais
    // montrés sont écartés sans trou de compteur), comme l'émetteur Windows redimensionnable.
    this._post({ t: "start", gen: this._gen, credits: AHEAD, w: zw, h: zh, hz: this._hz, counter: this._nextCounter });
  }

  _suspend(message) {
    this._gen += 1;
    this._queue = [];
    this._shownAt = null;
    this._info = null;
    this._clear();
    this._post({ t: "halt" });
    this._setState("suspended");
    this._status.textContent = message;
  }

  _scheduleResume() {
    clearTimeout(this._resizeTimer);
    this._resizeTimer = setTimeout(() => {
      if (this._state !== "suspended" && this._state !== "arming") return;
      if (!this._pixelsExact()) { this._suspend(this._t.inexact); return; }
      this._arm(); // cadence remesurée à chaque reprise (relecture C6)
    }, DEBOUNCE_MS);
  }

  _checkExact() {
    if (!this._active()) return;
    if (!this._pixelsExact()) {
      if (this._state !== "suspended") this._suspend(this._t.inexact);
      this._scheduleResume();
    } else if (this._state === "suspended") {
      this._scheduleResume();
    }
  }

  _frame(ts) {
    if (!this._active()) return;
    this._raf = requestAnimationFrame((t) => this._frame(t));
    if (this._state === "arming") {
      if (this._hz !== null) return; // démarrage demandé, en attente du Worker
      this._calib.push(ts);
      if (this._calib.length > CALIBRATION_INTERVALS) {
        const hz = measureHz(this._calib);
        if (hz) {
          this._hz = hz;
          this._requestStart();
        } else {
          this._calib = this._calib.slice(-1);
        }
      }
      if (this._hz === null && performance.now() - this._calibStart > CALIBRATION_TIMEOUT_MS) {
        this._fail("calibration", "requestAnimationFrame : cadence irrégulière ou trop faible");
      }
      return;
    }
    if (this._state !== "sending" || !this._info) return;
    // Contrôle continu de la cadence (fenêtre déplacée sur un autre écran, mode changé).
    this._mon.push(ts);
    if (this._mon.length > CADENCE_WINDOW) {
      const hz = measureHz(this._mon);
      this._mon = [ts];
      if (hz && Math.abs(hz - this._hz) > CADENCE_TOLERANCE * this._hz) {
        this._suspend(this._t.cadence);
        this._arm();
        return;
      }
    }
    if (!isDue(ts, this._shownAt, this._info.state_ms_effective, this._hz)) return;
    const next = this._queue.shift();
    if (!next) {
      // État prolongé faute d'état prêt (jamais sauté), compté une fois par échéance manquée.
      if (this._shownAt !== null && !this._lateCounted) { this._prolonged += 1; this._lateCounted = true; }
      return;
    }
    this._lateCounted = false;
    const ox = MARGIN_PX + this._info.origin_x;
    const oy = MARGIN_PX + this._info.origin_y;
    this._ctx.putImageData(new ImageData(new Uint8ClampedArray(next.buffer), next.w, next.h), ox, oy);
    this._shownAt = ts;
    this._shown += 1;
    this._nextCounter = (next.counter + 1) >>> 0;
    this._post({ t: "credit", gen: this._gen, buffer: next.buffer }, [next.buffer]);
    if (this._startPending) {
      // Premier état montré de cette trame.
      this._startPending = false;
      const i = this._info;
      this._emit("vorqalux-start", {
        restart: this._shown > 1, frameWidth: i.frame_width, frameHeight: i.frame_height,
        zoneWidth: i.zone_width, zoneHeight: i.zone_height, module: i.module, program: i.program,
        level: i.level, hz: this._hz, hold: i.hold, stateMs: i.state_ms_effective, netKiBs: i.net_kio_s,
        minSeconds: i.min_seconds, initialCounter: i.initial_counter, exactPixels: true, experimental: true,
      });
    }
    if (this._shown % 20 === 1) this._showBar();
  }

  _onResize(entries) {
    const e = entries[entries.length - 1];
    let w;
    let h;
    if (e.devicePixelContentBoxSize && e.devicePixelContentBoxSize[0]) {
      w = e.devicePixelContentBoxSize[0].inlineSize;
      h = e.devicePixelContentBoxSize[0].blockSize;
    } else {
      const dpr = window.devicePixelRatio || 1;
      const b = e.contentBoxSize && e.contentBoxSize[0];
      w = Math.round((b ? b.inlineSize : e.contentRect.width) * dpr);
      h = Math.round((b ? b.blockSize : e.contentRect.height) * dpr);
    }
    if (w === this._phys[0] && h === this._phys[1]) return;
    this._phys = [w, h];
    // Tampon du canvas à la taille physique : 1 pixel du canvas = 1 pixel de l'écran. Le
    // changer efface l'image : aucune trame étirée n'est jamais montrée.
    this._canvas.width = Math.max(1, w);
    this._canvas.height = Math.max(1, h);
    if (this._ctx) this._ctx.imageSmoothingEnabled = false;
    this._clear();
    if (this._active()) {
      this._suspend(this._t.resized);
      this._scheduleResume();
    } else if (this._state === "ready") {
      clearTimeout(this._planTimer);
      this._planTimer = setTimeout(() => this._requestPlan(), DEBOUNCE_MS);
    }
  }

  /** Contexte 2D unique : opaque, sRGB, sans lissage (putImageData copie les valeurs telles quelles). */
  _context() {
    if (!this._ctx) {
      this._ctx = this._canvas.getContext("2d", { alpha: false, colorSpace: "srgb" });
      if (this._ctx) this._ctx.imageSmoothingEnabled = false;
    }
    return this._ctx;
  }

  _clear() {
    const c = this._context();
    if (!c) return;
    c.fillStyle = "#000";
    c.fillRect(0, 0, this._canvas.width, this._canvas.height);
  }

  _endSignal() {
    this._clear();
    cancelAnimationFrame(this._raf);
    clearTimeout(this._resizeTimer);
    this._gen += 1;
    this._queue = [];
    this._info = null;
    this._post({ t: "halt" });
    if (this._wakeLock) { this._wakeLock.release().catch(() => {}); this._wakeLock = null; }
    if (this._fullscreenByUs && document.fullscreenElement === this) document.exitFullscreen().catch(() => {});
    this._fullscreenByUs = false;
  }

  _stop(reason) {
    if (!this._active()) return;
    // Signal retiré tout de suite : image noire avant tout le reste.
    this._endSignal();
    const seconds = (performance.now() - this._t0) / 1000;
    this._stopReason = reason;
    this._warningShown = false;
    this._setState("stopped");
    this._emit("vorqalux-stop", { reason, statesShown: this._shown, statesProlonged: this._prolonged,
      seconds, hz: this._hz });
    this._render();
  }

  /** Erreur non fatale (le Worker reste) : fichier à préparer de nouveau si besoin. */
  _fail(where, err) {
    const message = String(err && err.message ? err.message : err);
    if (this._active()) {
      this._endSignal();
      this._emit("vorqalux-stop", { reason: "error", statesShown: this._shown, statesProlonged: this._prolonged,
        seconds: (performance.now() - this._t0) / 1000, hz: this._hz });
    }
    // Le fichier est à choisir (ou préparer) de nouveau après toute erreur.
    this._file = null;
    this._setState("error");
    this._emit("vorqalux-error", { where, message });
    this._render(`${this._t.error}${this._t.sep}${message}`, true);
  }

  /** Erreur fatale du module ou du Worker : Worker jeté (recréé à la prochaine préparation). */
  _fatal(where, err) {
    this._dropEngine();
    this._fail(where, err);
  }

  _setState(s) {
    if (s === this._state && this.getAttribute("data-state") === s) return;
    const previous = this._state;
    this._state = s;
    this.setAttribute("data-state", s);
    this._emit("vorqalux-state", { state: s, previous });
  }

  _emit(type, detail) { this.dispatchEvent(new CustomEvent(type, { detail, bubbles: true, composed: true })); }

  _showBar() {
    const T = this._t;
    const sending = this._active();
    this._stopBtn.hidden = !sending;
    this._stopBtn.textContent = T.stop;
    if (!sending) return;
    if (this._state === "sending" && this._info) {
      const i = this._info;
      const hz = this._hz ? this._hz.toFixed(1) : "?";
      const min = i.min_seconds ? ` · ${T.minTime(fmtSeconds(i.min_seconds))}` : "";
      this._status.textContent = `${T.sending}${T.sep}${this._file ? this._file.name : ""} · ${i.frame_width} × ${i.frame_height}, M ${i.module}, ${i.program} · ${T.stats(this._shown, this._prolonged, hz)}${min}`;
    }
  }

  // ------------------------------------------------------------------- panneau

  _requestPlan() {
    if (!this._engine || this._state !== "ready") return;
    const [zw, zh] = this._zone();
    this._planReq = (this._planReq || 0) + 1;
    this._plan = null;
    this._post({ t: "fit", req: this._planReq, w: Math.max(1, zw), h: Math.max(1, zh), hz: 60 });
  }

  _planText() {
    const T = this._t;
    const p = this._plan;
    if (!p) return "";
    if (p.error) return T.tooSmall;
    return T.plan(p.frame_width, p.frame_height, p.module, p.program, p.level !== "requested");
  }

  _disarm() {
    for (const t of this._armTimers) clearTimeout(t);
    this._armTimers = [];
  }

  /** Bouton inactif pendant `ms`, puis actif ; l'appui doit commencer après l'activation. */
  _armButton(btn, ms) {
    btn.disabled = true;
    btn._armedAt = 0;
    btn.addEventListener("pointerdown", () => { btn._downAt = performance.now(); });
    this._armTimers.push(setTimeout(() => { btn.disabled = false; btn._armedAt = performance.now(); }, ms));
  }

  _render(message, isError) {
    const T = this._t;
    const s = this._state;
    this._root.lang = this._lang;
    this._message = message || null;
    this._messageIsError = !!isError;
    this._showBar();
    if (this._active()) return;
    this._disarm();
    this._panel.hidden = false;
    this._panel.classList.toggle("top", s === "stopped");
    this._status.textContent = T.title;
    const src = this.getAttribute("src");
    const srcName = this.getAttribute("name") || (src ? src.split("/").pop().split("?")[0] : "");
    let h = `<h2>${esc(T.title)}</h2>`;
    if (message) h += `<p class="${isError ? "err" : ""}" role="${isError ? "alert" : "status"}">${esc(message)}</p>`;
    const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    this._warningShown = false;
    if ((s === "reading" || s === "preparing") && this._file) {
      h += `<p>${esc(s === "reading" ? T.reading : T.preparing)} ${esc(this._file.name)} (${esc(fmtSize(this._file.size, T.sizeUnit))})</p><progress max="1"></progress>
<button type="button" class="secondary" data-act="cancel">${esc(T.cancel)}</button>`;
    } else if (s === "stopped" && this._file && this._file.info) {
      // Après un arrêt : aucun bouton de démarrage. Deux gestes distincts et espacés pour
      // reprendre : « Envoyer de nouveau » (inactif 1,5 s), puis l'avertissement et son bouton
      // (inactif 1 s). Le panneau est en haut à gauche : rien sous le doigt qui vient d'arrêter.
      const why = T.reasons[this._stopReason] ? ` ${T.reasons[this._stopReason]}` : "";
      h += `<p role="status">${esc(T.stopped + why)}.</p>
<button type="button" class="secondary" data-act="again">${esc(T.again)}</button><button type="button" class="secondary" data-act="choose">${esc(T.another)}</button>`;
    } else if (s === "ready" && this._file && this._file.info) {
      h += `<p>${esc(T.ready(this._file.name, fmtSize(this._file.size, T.sizeUnit)))} ${esc(T.hint)}</p>
<p class="small plan">${esc(this._planText())}</p>
<div class="warn" role="note"><strong>${esc(T.warnTitle)}</strong>${esc(T.warnText)}<br>${esc(T.warnStop)}${reduced ? `<br>${esc(T.reducedMotion)}` : ""}</div>
<button type="button" data-act="start">${esc(T.start)}</button><button type="button" class="secondary" data-act="choose">${esc(T.another)}</button>
<p class="small">SHA-256 ${esc(this._file.info.file_sha256)}<br>${esc(T.experimental)}</p>`;
      this._warningShown = true;
    } else {
      h += `<p>${esc(T.intro)}</p><button type="button" data-act="choose">${esc(T.choose)}</button>`;
      if (src) h += `<button type="button" class="secondary" data-act="src">${esc(T.useSrc(srcName))}</button>`;
      h += `<p class="small">${esc(T.drop)} · ${esc(T.experimental)}</p>`;
    }
    this._card.innerHTML = h;
    const bar = this._card.querySelector("progress");
    if (bar && this._progress !== null) bar.value = this._progress;
    const btn = (act) => this._card.querySelector(`[data-act="${act}"]`);
    const startBtn = btn("start");
    if (startBtn) {
      this._armButton(startBtn, START_ARM_MS);
      startBtn.addEventListener("click", (e) => this._start(e, startBtn));
    }
    const againBtn = btn("again");
    if (againBtn) {
      this._armButton(againBtn, AGAIN_ARM_MS);
      againBtn.addEventListener("click", (e) => {
        if (!e.isTrusted || againBtn.disabled || !againBtn._armedAt) return;
        if (e.detail !== 0 && !(againBtn._downAt >= againBtn._armedAt)) return;
        this._setState("ready");
        this._render();
        this._requestPlan();
      });
    }
    const chooseBtn = btn("choose");
    if (chooseBtn) {
      // Après un arrêt, ce bouton aussi attend avant d'accepter un appui (le doigt qui vient
      // d'arrêter ne doit rien déclencher).
      if (s === "stopped") this._armButton(chooseBtn, AGAIN_ARM_MS);
      chooseBtn.addEventListener("click", () => {
        if (s === "stopped" && (chooseBtn.disabled || !chooseBtn._armedAt)) return;
        this._input.click();
      });
    }
    if (btn("cancel")) {
      btn("cancel").addEventListener("click", () => {
        // Annulation : le Worker est jeté (seul moyen d'interrompre un calcul en cours).
        this._dropEngine();
        this._file = null;
        this._setState("idle");
        this._render();
      });
    }
    if (btn("src")) {
      btn("src").addEventListener("click", async () => {
        try {
          const res = await fetch(new URL(src, document.baseURI));
          if (!res.ok) throw new Error(`HTTP ${res.status}`);
          await this.prepare(await res.blob(), srcName);
        } catch (e) {
          this._fail("read", e);
        }
      });
    }
  }
}

if (!IS_WORKER && typeof customElements !== "undefined" && !customElements.get("vorqalux-sender")) {
  customElements.define("vorqalux-sender", VorqaluxSender);
}

// Pour les contrôles sous Node (tools/web_tx.mjs) : moteur du Worker et règles de présentation.
export { createEngine, isDue, measureHz, truncUtf8 };
