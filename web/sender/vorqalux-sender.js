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
// l'onglet, le retrait de l'élément ; après un arrêt, reprendre exige un bouton qui ne devient
// actif qu'après un délai (pas de reprise par un appui réflexe). Une ligne d'avertissement est
// affichée dans le panneau de chaque bouton de départ. Jamais d'émission à moitié visible : le
// cadre est amené dans la fenêtre au départ, et l'envoi se suspend tant qu'une partie de la zone
// en sort (IntersectionObserver).
//
// Comme un lecteur vidéo : l'émission démarre dans le cadre de l'élément ; le bouton « Plein
// écran » bascule de la page au plein écran et retour SANS arrêter le transfert (nouvelle trame
// pour la nouvelle zone, compteur continué, vitesse figée au départ). Cadre : toute la largeur
// du conteneur, proportions 16:9 (`aspect-ratio`, variable --vorqalux-aspect-ratio), hauteur
// bornée à la fenêtre moins --vorqalux-reserved-height.
//
// Contrat : web/sender/README.md § 2.

const ABI = 3;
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
        type: x.vq_web_state_type(), tours: x.vq_web_state_tours(), buffer: buf }, [buf]);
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
          const r = x.vq_web_fit(m.w, m.h, m.hz, m.speed | 0);
          post({ t: "fitted", req: m.req, ok: r === 1, webcam: r === -5, info: r === 1 ? JSON.parse(text()) : null, message: r === 1 ? null : text() });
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
          const r = x.vq_web_start(m.w, m.h, m.hz, m.counter >>> 0, m.speed | 0);
          if (r !== 1) {
            // −2 : zone refusée par la règle (trop petite) ; −5 : zone refusée pour la vitesse
            // webcam (c6:0 n'y tiendrait pas) ; le reste est une erreur.
            post({ t: "error", where: "start", gen: m.gen, zone: r === -2, webcam: r === -5, message: text() });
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
    title: "VORQALUX",
    intro: "Choose or drop a file. It stays in this browser.",
    choose: "Choose a file",
    useSrc: "Send “{name}”",
    reading: "Reading",
    preparing: "Preparing",
    cancel: "Cancel",
    tooBig: "File too large: {max} at most.",
    empty: "Empty file: nothing to send.",
    phone: "On the phone: open VORQALUX, tap “Recevoir” (Receive) and aim at this screen.",
    warn: "Warning: this area flashes quickly and may trigger seizures in people with photosensitive epilepsy.",
    start: "Start",
    startFs: "Start in full screen",
    resume: "Start again",
    another: "Choose another file",
    speedLegend: "Speed",
    speedStandard: "Standard",
    speedStandardHint: "larger patterns, from farther away",
    speedFast: "Fast",
    speedFastHint: "recent phone held close to the screen",
    speedWebcam: "Webcam",
    speedWebcamHint: "for a computer webcam",
    fasterFs: "Faster in full screen.",
    measuring: "Measuring the screen…",
    stop: "Stop",
    fullscreen: "Full screen",
    exitFullscreen: "Exit full screen",
    lap: "pass {n}: {pct}%",
    stopped: "Sending stopped.",
    resized: "Size changed: sending resumes…",
    cadence: "Screen rate changed: measuring again…",
    tooSmall: "Area too small: enlarge the window.",
    webcamZone: "Area too small for the Webcam speed. Use full screen on a larger screen, or choose another speed.",
    webcamFs: "For a webcam, use full screen.",
    warningHidden: "Not started: the warning above the button must be fully visible. Enlarge the area, then try again.",
    inexact: "Paused: the browser scales this area (pinch zoom or page transform). Undo it to resume.",
    offscreen: "Paused: part of the area is off the screen. Scroll or switch to full screen.",
    error: "Error",
    noWorker: "This page cannot start the sender (Worker blocked or script from another site).",
    unsupported: "This browser cannot run the sender.",
    sizeUnit: ["B", "KiB", "MiB"],
    decimal: ".",
  },
  fr: {
    sep: " : ",
    title: "VORQALUX",
    intro: "Choisissez ou déposez un fichier. Il reste dans ce navigateur.",
    choose: "Choisir un fichier",
    useSrc: "Envoyer « {name} »",
    reading: "Lecture",
    preparing: "Préparation",
    cancel: "Annuler",
    tooBig: "Fichier trop gros : {max} au plus.",
    empty: "Fichier vide : rien à envoyer.",
    phone: "Sur le téléphone : ouvrez VORQALUX, touchez « Recevoir » et visez cet écran.",
    warn: "Attention : cette zone clignote vite et peut provoquer des crises chez les personnes épileptiques photosensibles.",
    start: "Démarrer",
    startFs: "Démarrer en plein écran",
    resume: "Recommencer l’envoi",
    another: "Choisir un autre fichier",
    speedLegend: "Vitesse",
    speedStandard: "Standard",
    speedStandardHint: "motifs plus gros, de plus loin",
    speedFast: "Rapide",
    speedFastHint: "téléphone récent tenu près de l’écran",
    speedWebcam: "Webcam",
    speedWebcamHint: "pour une webcam d’ordinateur",
    fasterFs: "Plus rapide en plein écran.",
    measuring: "Mesure de l’écran…",
    stop: "Arrêter",
    fullscreen: "Plein écran",
    exitFullscreen: "Quitter le plein écran",
    lap: "tour {n} : {pct} %",
    stopped: "Envoi arrêté.",
    resized: "Taille changée : l’envoi reprend…",
    cadence: "Cadence de l’écran changée : nouvelle mesure…",
    tooSmall: "Zone trop petite : agrandissez la fenêtre.",
    webcamZone: "Zone trop petite pour la vitesse Webcam. Passez en plein écran sur un plus grand écran, ou choisissez une autre vitesse.",
    webcamFs: "Pour une webcam, passez en plein écran.",
    warningHidden: "Envoi non démarré : l’avertissement au-dessus du bouton doit être entièrement visible. Agrandissez la zone, puis recommencez.",
    inexact: "En pause : le navigateur met cette zone à l’échelle (zoom à deux doigts ou transformation). Annulez-le pour reprendre.",
    offscreen: "En pause : une partie de la zone est hors de l’écran. Faites défiler ou passez en plein écran.",
    error: "Erreur",
    noWorker: "Cette page ne peut pas lancer l’émetteur (Worker bloqué ou script d’un autre site).",
    unsupported: "Ce navigateur ne peut pas faire tourner l’émetteur.",
    sizeUnit: ["o", "Kio", "Mio"],
    decimal: ",",
  },
};

/**
 * Textes que la page hôte peut remplacer (`setTexts`) : tous, sauf la ligne d'avertissement de
 * scintillement (`warn`), qui reste celle du composant, en français ou en anglais selon `lang`,
 * jamais vide, affichée avant chaque départ (décision du propriétaire : pas de remplacement dans
 * l'émetteur Web 0.4).
 */
const HOST_TEXT_KEYS = Object.freeze(Object.keys(TEXTS.en).filter((k) => k !== "warn"));
// Textes du composant figés : aucun code de la page ne peut les modifier (dont `warn`).
for (const t of Object.values(TEXTS)) { Object.freeze(t.sizeUnit); Object.freeze(t); }
Object.freeze(TEXTS);
/** Textes du composant, pour les contrôles sous Node (gelés). */
const TEXTS_FOR_CHECKS = TEXTS;
/**
 * Longueur maximale (caractères) d'un texte fourni par l'hôte, par famille de clés : libellés de
 * bouton et libellés courts (40), indications des vitesses (80), séparateurs et unités (4),
 * messages (200). Des libellés courts gardent la ligne d'avertissement et le bouton de départ
 * ensemble dans le panneau.
 */
const HOST_TEXT_LIMITS = {
  title: 40, choose: 40, useSrc: 60, reading: 40, preparing: 40, cancel: 40, start: 40, startFs: 40,
  resume: 40, another: 40, speedLegend: 40, speedStandard: 40, speedFast: 40, speedWebcam: 40,
  stop: 40, fullscreen: 40, exitFullscreen: 40, lap: 40, error: 40,
  speedStandardHint: 80, speedFastHint: 80, speedWebcamHint: 80,
  sep: 4, decimal: 4,
};
const HOST_TEXT_MESSAGE_MAX = 200;
const HOST_UNIT_MAX = 8;
/** Caractères de contrôle et de sens d'écriture, refusés dans les textes de l'hôte et retirés des
 * noms de fichier affichés : ils pourraient renverser ou masquer le texte qui les suit. */
const CONTROL_CHARS = /[\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028\u2029\u202a-\u202e\u2066-\u2069]/;

/** Gabarit `{nom}` remplacé par `vars.nom` (texte inconnu laissé tel quel). */
function tpl(s, vars) {
  return String(s).replace(/\{(\w+)\}/g, (m, k) => (Object.prototype.hasOwnProperty.call(vars, k) ? String(vars[k]) : m));
}

/**
 * Textes de l'hôte contrôlés : objet de chaînes (clés de HOST_TEXT_KEYS ; `sizeUnit` : trois
 * chaînes), ou null pour revenir aux textes du composant. Rend une copie gelée ; lève une
 * erreur (RangeError, TypeError) sans rien appliquer si une clé est inconnue, si `warn` est
 * donnée, ou si une valeur est vide ou n'est pas une chaîne.
 */
function checkHostTexts(texts) {
  if (texts === null || texts === undefined) return null;
  if (typeof texts !== "object" || Array.isArray(texts)) throw new TypeError("setTexts : objet de textes ou null attendu");
  const out = {};
  for (const [k, v] of Object.entries(texts)) {
    if (k === "warn") throw new RangeError("setTexts : la ligne d'avertissement (warn) n'est pas remplaçable");
    if (!HOST_TEXT_KEYS.includes(k)) throw new RangeError(`setTexts : clé inconnue « ${k} »`);
    if (k === "sizeUnit") {
      if (!Array.isArray(v) || v.length !== 3
        || !v.every((u) => typeof u === "string" && u.trim() && u.length <= HOST_UNIT_MAX && !CONTROL_CHARS.test(u))) {
        throw new TypeError(`setTexts : sizeUnit attend trois unités non vides de ${HOST_UNIT_MAX} caractères au plus (octets, Kio, Mio)`);
      }
      out[k] = Object.freeze([...v]);
      continue;
    }
    if (typeof v !== "string") throw new TypeError(`setTexts : « ${k} » doit être une chaîne`);
    const max = HOST_TEXT_LIMITS[k] || HOST_TEXT_MESSAGE_MAX;
    // Le séparateur peut n'être qu'une espace ; tout autre texte doit montrer quelque chose.
    if ((k === "sep" ? v.length === 0 : !v.trim()) || v.length > max) {
      throw new RangeError(`setTexts : « ${k} » vide ou de plus de ${max} caractères`);
    }
    if (CONTROL_CHARS.test(v)) throw new RangeError(`setTexts : « ${k} » contient un caractère de contrôle ou de sens d'écriture`);
    out[k] = v;
  }
  return Object.freeze(out);
}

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
/** Hauteur de la barre de commandes (pixels CSS), seule surface prise à la trame. */
const BAR_PX = 32;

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
:host { display: block; position: relative; box-sizing: border-box; width: 100%; max-width: 100%;
  aspect-ratio: var(--vorqalux-aspect-ratio, 16 / 9);
  max-height: calc(100vh - var(--vorqalux-reserved-height, 0px));
  max-height: calc(100dvh - var(--vorqalux-reserved-height, 0px));
  min-height: min(var(--vorqalux-min-height, 240px), calc(100vh - var(--vorqalux-reserved-height, 0px)));
  min-height: min(var(--vorqalux-min-height, 240px), calc(100dvh - var(--vorqalux-reserved-height, 0px)));
  background: #000; color: #e8e8e8;
  font: 15px/1.45 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; contain: content; }
:host([hidden]), [hidden] { display: none !important; }
:host([fill]) { position: fixed; inset: 0; width: auto; min-height: 0; max-height: none; aspect-ratio: auto; z-index: 1; }
:host(:fullscreen) { width: 100%; height: 100%; min-height: 0; max-height: none; aspect-ratio: auto; }
.root { position: absolute; inset: 0; display: flex; flex-direction: column; }
.bar { flex: 0 0 auto; display: flex; align-items: center; gap: 8px; padding: 0 6px;
  background: #15171c; height: ${BAR_PX}px; box-sizing: border-box; overflow: hidden; }
.bar .status { flex: 1 1 auto; font-size: 12px; color: #b8bcc6; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.bar button { font-size: 13px; padding: 2px 12px; margin: 0; border-radius: 4px; height: 24px; line-height: 18px; }
.stage { position: relative; flex: 1 1 auto; min-height: 0; background: #000; }
canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block;
  image-rendering: pixelated; image-rendering: crisp-edges; background: #000; }
.panel { position: absolute; inset: 0; overflow: auto; display: flex;
  padding: 12px; box-sizing: border-box; background: #0b0c10; }
.card { max-width: 560px; width: 100%; margin: auto; }
.panel.top .card { margin: 0; }
h2 { font-size: 17px; margin: 0 0 6px; color: #fff; }
p { margin: 0 0 8px; }
.warn { color: #ffd34d; margin: 6px 0; font-size: 13px; }
/* Ligne d'avertissement et boutons de départ ensemble, en DERNIER dans le panneau et collés au
   bas de sa partie visible (sticky) : quand un bouton de départ est visible, la ligne l'est aussi. */
.go { position: sticky; bottom: 0; background: #0b0c10; padding: 2px 0 0; }
/* Boutons de départ : cible d'au moins 44 px pour le doigt. Forme COMPACTE (classe « compact »
   de la racine) seulement quand le bloc ne tiendrait pas dans le panneau sous sa forme normale,
   d'après la mesure du composant (_fitGo) : ainsi le bloc tient dans le plus petit panneau
   (208 px de haut, cadre de 240 px) dès 280 px de large, avec des libellés de 40 caractères. */
.go button { overflow-wrap: anywhere; min-height: 44px; }
.compact .go .warn { margin: 2px 0 4px; line-height: 1.35; }
.compact .go button { font-size: 14px; line-height: 1.25; padding: 5px 10px; margin: 2px 6px 2px 0; min-height: 0; }
.small { font-size: 13px; color: #9aa0ab; }
.details { font-size: 12px; color: #9aa0ab; word-break: break-all; }
.err { color: #ff8a80; }
button { font: inherit; padding: 8px 16px; border-radius: 6px; border: 1px solid #4a6ee0; background: #2f55d4;
  color: #fff; cursor: pointer; margin: 4px 8px 4px 0; }
button:disabled { opacity: 0.45; cursor: default; }
button.secondary { background: transparent; color: #cfd6ff; border-color: #4a4f5c; }
button.stop { background: #c62828; border-color: #e57373; font-weight: 600; }
button.fs { background: transparent; color: #e8e8e8; border-color: #4a4f5c; }
button:focus-visible { outline: 3px solid #ffd34d; outline-offset: 2px; }
progress { width: 100%; height: 10px; }
.drop { outline: 2px dashed #4a6ee0; outline-offset: -8px; }
fieldset.speed { border: 0; margin: 4px 0 6px; padding: 0; display: flex; flex-wrap: wrap; gap: 4px 16px; }
fieldset.speed legend { float: left; color: #cfd6ff; font-size: 13px; padding: 0; margin-right: 8px; }
fieldset.speed label { font-size: 14px; cursor: pointer; }
fieldset.speed .hint { color: #9aa0ab; font-size: 12px; }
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

function fmtSize(n, T) {
  // Séparateur décimal du texte (virgule en français, point en anglais, au choix de l'hôte).
  const units = T.sizeUnit;
  // Séparateur posé tel quel (aucun motif de remplacement « $& », « $' » interprété).
  const d = (v) => v.toFixed(1).split(".").join(T.decimal);
  if (n < 1024) return `${n} ${units[0]}`;
  if (n < 1024 * 1024) return `${d(n / 1024)} ${units[1]}`;
  return `${d(n / 1048576)} ${units[2]}`;
}
/** Nom annoncé pour `src` : dernier segment du chemin, décodé, sans requête ni fragment (R6). */
function nameFromUrl(src) {
  if (!src) return "";
  const last = String(src).split(/[?#]/)[0].split("/").pop();
  try { return decodeURIComponent(last); } catch { return last; }
}
/** Nom affiché : sans caractères de contrôle ni de sens d'écriture, qui pourraient tromper (R7). */
const shownName = (n) => String(n).replace(new RegExp(CONTROL_CHARS.source, "g"), "");
const esc = (v) => String(v).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;" }[c]));

// Dans le Worker, HTMLElement n'existe pas : la classe y est déclarée sur une base vide, jamais
// enregistrée.
const BaseElement = IS_WORKER || typeof HTMLElement === "undefined" ? class {} : HTMLElement;

class VorqaluxSender extends BaseElement {
  static get observedAttributes() { return ["lang", "src", "name", "speed", "details", "no-fullscreen", "no-picker"]; }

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
    this._speedChosen = null; // choix du visiteur ; à défaut, attribut `speed`
    this._runSpeed = 0; // vitesse figée au départ par le visiteur (relecture C4)
    this._visible = true; // zone du canvas entière dans la fenêtre (IntersectionObserver)
    this._fsByButton = false; // sortie du plein écran demandée par le bouton (sans arrêt)
    this._hostTexts = null; // textes fournis par la page hôte (setTexts), contrôlés et gelés
    this._laps = 0; // tours du carrousel achevés pour ce fichier, cumulés à travers les reprises
    this._segTours = 0; // tours achevés dans l'émission courante (remis à 0 à chaque trame)
    this._lapShown = 0; // états montrés depuis le début du tour en cours
    this._run = 0; // départs voulus par le visiteur pour ce fichier (1 au premier)
    this._continued = false; // compteur de l'émission courante continué (pas tiré de nouveau)
    this._fileShown = 0; // états montrés pour le fichier préparé, tous départs confondus
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `<div class="root" part="root">
  <div class="bar" part="bar"><button class="stop" type="button" hidden></button><button class="fs" type="button" hidden></button><span class="status" role="status" aria-live="polite"></span></div>
  <div class="stage" part="stage"><canvas aria-hidden="true"></canvas><div class="panel"><div class="card"></div></div></div>
</div><input type="file" hidden>`;
    applyStyle(root);
    this._root = root.querySelector(".root");
    this._stopBtn = root.querySelector("button.stop");
    this._fsBtn = root.querySelector("button.fs");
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
      if (document.fullscreenElement === this) { this._showBar(); return; }
      if (this._fullscreenByUs && this._active()) {
        this._fullscreenByUs = false;
        // Sortie par le bouton « Quitter le plein écran » : l'envoi continue dans la page (la
        // trame se recale). Toute autre sortie (Échap, touche du système) arrête l'envoi.
        if (this._fsByButton) { this._fsByButton = false; this._showBar(); } else this._stop("fullscreen-exit");
      }
    };
    this._onViewport = () => this._checkExact();
    this._stopBtn.addEventListener("click", () => this._stop("button"));
    this._fsBtn.addEventListener("click", () => this._toggleFullscreen());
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
    // Zone entière dans la fenêtre (marge noire de 8 px tolérée par rootMargin) : jamais
    // d'émission à moitié visible (relecture C2). Sans IntersectionObserver : réputée visible.
    this._io = typeof IntersectionObserver === "function" ? new IntersectionObserver((entries) => {
      const e = entries[entries.length - 1];
      this._visible = e.isIntersecting && e.intersectionRatio >= 0.999;
      this._checkExact();
    }, { threshold: [0, 0.5, 0.999, 1], rootMargin: `${MARGIN_PX}px` }) : null;
  }

  /** État courant (idle, reading, preparing, ready, arming, sending, suspended, stopped, error). */
  get state() { return this._state; }

  /** Vitesse retenue pour le prochain démarrage : `standard` (défaut), `fast` ou `webcam`. Celle
   * d'une émission en cours est figée à son départ (un changement n'a d'effet qu'au départ
   * suivant). */
  get speed() {
    if (this._speedChosen) return this._speedChosen;
    const a = (this.getAttribute("speed") || "").toLowerCase();
    return a === "fast" || a === "webcam" ? a : "standard";
  }

  get _speedCode() { return { standard: 0, fast: 1, webcam: 2 }[this.speed]; }

  /** Choix « Webcam » proposé dans le panneau : seulement si la page l'a demandé par
   * `speed="webcam"` (ou si le visiteur l'a déjà choisi), jamais d'office. */
  get _webcamOffered() {
    return (this.getAttribute("speed") || "").toLowerCase() === "webcam" || this._speedChosen === "webcam";
  }

  /** Tours du carrousel achevés pour le fichier préparé, cumulés à travers les arrêts, les
   * reprises et les changements de taille (0 après une nouvelle préparation). */
  get laps() { return this._laps; }

  /**
   * Remplace les textes du composant par ceux de la page hôte (sa langue, ses mots) : objet dont
   * les clés sont celles de HOST_TEXT_KEYS (README § 2, « Textes fournis par la page hôte »),
   * gabarits `{name}`, `{max}`, `{n}`, `{pct}` ; `null` revient aux textes du composant. Les clés
   * absentes gardent le texte du composant dans la langue de `lang`. La ligne d'avertissement de
   * scintillement n'est PAS remplaçable : `warn` est refusée, comme une clé inconnue ou un texte
   * vide (erreur levée, rien appliqué). Effet immédiat hors émission, au prochain affichage sinon.
   */
  setTexts(texts) {
    this._hostTexts = checkHostTexts(texts);
    this._tCache = null;
    if (this._active()) this._showBar(); else this._render(this._message, this._messageIsError);
  }

  /** Textes fournis par la page hôte en vigueur (copie gelée), ou null. */
  get texts() { return this._hostTexts; }

  /** Détails techniques à l'écran (SHA-256, trame, compteurs) : attribut `details`, ou adresse
   * de la page finissant par `#essai` (essais physiques). */
  get _details() { return this.hasAttribute("details") || /^#essai$/.test(location.hash); }

  get _fsAllowed() {
    return !this.hasAttribute("no-fullscreen") && !!this.requestFullscreen && document.fullscreenEnabled !== false;
  }

  /** Plein écran demandé par un geste (bouton) ; l'envoi en cours continue, la trame se recale. */
  _enterFullscreen() {
    if (!this._fsAllowed || document.fullscreenElement) return;
    this.requestFullscreen({ navigationUI: "hide" }).then(() => {
      // Arrêt survenu pendant la demande : on rend le plein écran aussitôt (relecture R6).
      if (this._active()) this._fullscreenByUs = true;
      else if (document.fullscreenElement === this) document.exitFullscreen().catch(() => {});
    }).catch(() => {});
  }

  _toggleFullscreen() {
    if (!this._active()) return;
    if (document.fullscreenElement === this) {
      this._fsByButton = true;
      document.exitFullscreen().catch(() => { this._fsByButton = false; });
    } else {
      this._enterFullscreen();
    }
  }

  get _lang() {
    let l = (this.getAttribute("lang") || "").toLowerCase();
    if (!l || l === "auto") l = (l === "auto" ? "" : document.documentElement.lang) || navigator.language || "en";
    return l.toLowerCase().startsWith("fr") ? "fr" : "en";
  }

  get _t() {
    const base = TEXTS[this._lang];
    if (!this._hostTexts) return base;
    if (!this._tCache || this._tCache.lang !== this._lang || this._tCache.host !== this._hostTexts) {
      // La ligne d'avertissement reste toujours celle du composant.
      this._tCache = { lang: this._lang, host: this._hostTexts, t: { ...base, ...this._hostTexts, warn: base.warn } };
    }
    return this._tCache.t;
  }

  connectedCallback() {
    clearTimeout(this._dropTimer);
    try {
      this._ro.observe(this._canvas, { box: "device-pixel-content-box" });
      this._exactBox = true;
    } catch {
      this._ro.observe(this._canvas);
      this._exactBox = false;
    }
    if (this._io) this._io.observe(this._canvas);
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
    if (this._io) this._io.disconnect();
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
    this._resetFileCounts();
    this._message = null;
    this._stopReason = null;
    this._setState("idle");
  }

  attributeChangedCallback(name) {
    if (this._active()) return;
    this._render(this._message, this._messageIsError);
    // Vitesse ou plein écran permis changés : nouveaux plans (cadre et plein écran).
    if ((name === "speed" || name === "no-fullscreen") && this._state === "ready") this._requestPlan();
  }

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
        this._resetFileCounts();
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
          this._plan = m.ok ? m.info : { error: m.message, webcam: !!m.webcam };
          const p = this._card.querySelector(".plan");
          if (p) p.textContent = this._planText();
          this._publishPlan(this._plan);
          this._gateStarts();
        } else if (m.req === this._planReq + 1) {
          this._fsPlan = !!m.ok;
          this._gateStarts();
        }
        break;
      case "started":
        if (m.gen !== this._gen || !this._active()) break;
        this._info = m.info;
        this._nextCounter = m.info.initial_counter;
        this._startPending = true;
        // Nouvelle session côté module : son carrousel repart de sa première fenêtre.
        this._segTours = 0;
        this._lapShown = 0;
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
          if (m.webcam) {
            this._refuseWebcam(m.message);
          } else if (m.zone) {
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
    // Nouveau fichier : les tours et départs de l'ancien ne valent plus.
    this._resetFileCounts();
    this._nextCounter = null;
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
    if (blob.size > this._maxBytes) { this._fail("prepare", tpl(T.tooBig, { max: fmtSize(this._maxBytes, T) })); return; }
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

  /** Compteurs propres au fichier préparé (tours, départs, états montrés), remis à zéro quand le
   * fichier change, est annulé ou perdu. */
  _resetFileCounts() {
    this._laps = 0;
    this._run = 0;
    this._fileShown = 0;
  }

  /** Arrêt immédiat (sans effet hors émission). */
  stop() { if (this._active()) this._stop("api"); }

  // ------------------------------------------------------------------- émission

  _active() { return this._state === "arming" || this._state === "sending" || this._state === "suspended"; }

  _accepts() { return ["idle", "ready", "stopped", "error"].includes(this._state); }

  _start(ev, btn, fullscreen) {
    // Geste volontaire exigé : clic réel sur un bouton actif dont l'appui a COMMENCÉ après son
    // activation (un double appui réflexe ne démarre rien) ; la ligne d'avertissement de
    // scintillement est affichée dans le panneau de ce bouton (à chaque départ).
    if (!ev || !ev.isTrusted || (this._state !== "ready" && this._state !== "stopped")) return;
    if (!this._warningShown) return;
    if (!btn || btn.disabled || !btn._armedAt) return;
    const keyboard = ev.detail === 0;
    if (!keyboard && !(btn._downAt && btn._downAt >= btn._armedAt)) return;
    if (!this._file || !this._file.info) return;
    // La ligne d'avertissement doit être ENTIÈREMENT visible au moment du clic (dans la partie
    // visible du panneau et de la fenêtre) : sinon, aucun départ ; elle est ramenée en vue et le
    // bouton redevient inactif pendant son délai.
    if (!this._startAllowed(btn.dataset.act)) return;
    if (!this._warningVisible()) { this._refuseHidden(); return; }
    if (!this._context()) { this._fail("canvas", this._t.unsupported); return; }
    this._runSpeed = this._speedCode;
    this._run += 1;
    this._disarm();
    this._queue = [];
    this._shown = 0;
    this._prolonged = 0;
    this._t0 = performance.now();
    this._stopReason = null;
    this._panel.hidden = true;
    if (fullscreen) this._enterFullscreen();
    // Dans la page : cadre entier amené dans la fenêtre avant la première trame (relecture C2).
    else this.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
    if (navigator.wakeLock && navigator.wakeLock.request) {
      navigator.wakeLock.request("screen").then((l) => {
        if (this._active()) this._wakeLock = l; else l.release().catch(() => {});
      }).catch(() => {});
    }
    this._arm();
    this._raf = requestAnimationFrame((t) => this._frame(t));
    this._stopBtn.focus({ preventScroll: true });
  }

  /** Départ refusé parce que la ligne d'avertissement n'est pas entière à l'écran : refus DIT
   * (message `warningHidden` en tête du panneau, `vorqalux-error` `where: "warning-hidden"`, une
   * fois par clic refusé), panneau redessiné (boutons de nouveau inactifs pendant leur délai) et
   * ligne ramenée en vue. Aucun départ. */
  _refuseHidden() {
    const m = this._t.warningHidden;
    this._emit("vorqalux-error", { where: "warning-hidden", message: m });
    this._render(m, true);
    const w = this._card.querySelector(".warn");
    if (w) w.scrollIntoView({ block: "nearest", inline: "nearest" });
  }

  /** Forme des boutons de départ : normale (cible de 44 px) si le bloc avertissement et boutons
   * tient dans la hauteur utile du panneau sous cette forme ; compacte sinon. Mesure synchrone,
   * refaite à chaque rendu du panneau et à chaque changement de taille hors émission. */
  _fitGo() {
    this._root.classList.remove("compact");
    const go = this._card.querySelector(".go");
    if (!go || this._panel.hidden) return;
    const cs = getComputedStyle(this._panel);
    const utile = this._panel.clientHeight - parseFloat(cs.paddingTop || "0") - parseFloat(cs.paddingBottom || "0");
    if (go.offsetHeight > utile) this._root.classList.add("compact");
  }

  /** Ligne d'avertissement non vide, entièrement dans la partie visible du panneau et de la
   * fenêtre (à un pixel près). */
  _warningVisible() {
    const w = this._card.querySelector(".warn");
    if (!w || !w.textContent.trim() || this._panel.hidden) return false;
    const W = w.getBoundingClientRect();
    const P = this._panel.getBoundingClientRect();
    const t = 1;
    return W.height > 0 && W.width > 0
      && W.top >= Math.max(P.top, 0) - t && W.bottom <= Math.min(P.bottom, window.innerHeight) + t
      && W.left >= Math.max(P.left, 0) - t && W.right <= Math.min(P.right, window.innerWidth) + t;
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
    const blocked = this._blocked();
    if (blocked) { this._suspend(blocked); return; }
    const [zw, zh] = this._zone();
    this._gen += 1;
    this._queue = [];
    this._shownAt = null;
    this._clear();
    // Compteur continué seulement si un état de ce fichier a déjà été montré (une émission a
    // réellement précédé) ; sinon le compteur est celui tiré au premier départ.
    this._continued = this._fileShown > 0;
    if (this._nextCounter === null) {
      const r = new Uint32Array(1);
      crypto.getRandomValues(r); // compteur initial au hasard (ADR 0012 D1)
      this._nextCounter = r[0];
    }
    // Reprise : compteur qui suit le dernier état MONTRÉ (les états préparés d'avance et jamais
    // montrés sont écartés sans trou de compteur), comme l'émetteur Windows redimensionnable.
    this._post({ t: "start", gen: this._gen, credits: AHEAD, w: zw, h: zh, hz: this._hz, counter: this._nextCounter, speed: this._runSpeed });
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
      const blocked = this._blocked();
      if (blocked) { this._suspend(blocked); return; }
      this._arm(); // cadence remesurée à chaque reprise (relecture C6)
    }, DEBOUNCE_MS);
  }

  /** Raison d'empêcher l'affichage (pixels inexacts, zone pas entière dans la fenêtre), ou null. */
  _blocked() {
    if (!this._pixelsExact()) return this._t.inexact;
    if (!this._visible && document.fullscreenElement !== this) return this._t.offscreen;
    return null;
  }

  _checkExact() {
    if (!this._active()) return;
    const blocked = this._blocked();
    if (blocked) {
      if (this._state !== "suspended" || this._status.textContent !== blocked) this._suspend(blocked);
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
    this._fileShown += 1;
    this._nextCounter = (next.counter + 1) >>> 0;
    this._post({ t: "credit", gen: this._gen, buffer: next.buffer }, [next.buffer]);
    this._lapShown += 1;
    if (this._startPending) {
      // Premier état montré de cette trame. `restart` garde son sens de web-v0.3.0 : nouvelle
      // trame dans le MÊME départ (reprise automatique après une suspension), faux au premier
      // état d'un départ par bouton, « Recommencer l'envoi » compris ; `run`,
      // `counterContinued` et `manifestId` disent si le récepteur peut poursuivre la session.
      this._startPending = false;
      const i = this._info;
      this._emit("vorqalux-start", {
        restart: this._shown > 1, frameWidth: i.frame_width, frameHeight: i.frame_height,
        zoneWidth: i.zone_width, zoneHeight: i.zone_height, module: i.module, program: i.program,
        level: i.level, hz: this._hz, hold: i.hold, stateMs: i.state_ms_effective, netKiBs: i.net_kio_s,
        minSeconds: i.min_seconds, initialCounter: i.initial_counter, speed: i.speed, exactPixels: true, experimental: true,
        moduleRequested: i.module_requested, requestedProgram: i.requested_program, reduced: VorqaluxSender._reduced(i),
        fullscreen: document.fullscreenElement === this,
        run: this._run, counterContinued: this._continued, manifestId: i.file.manifest_id, laps: this._laps,
        lapStates: i.lap_states,
      });
    }
    // Tour du carrousel achevé : l'état qui vient d'être MONTRÉ porte les derniers symboles du
    // tour (compte du module, remis à 0 à chaque trame ; cumulé ici à travers les reprises).
    if (typeof next.tours === "number" && next.tours > this._segTours) {
      const completed = next.tours - this._segTours;
      this._segTours = next.tours;
      this._laps += completed;
      this._emit("vorqalux-lap", { laps: this._laps, completed, statesInLap: this._lapShown,
        counter: next.counter, run: this._run, speed: this._info.speed, fullscreen: document.fullscreenElement === this });
      this._lapShown = 0;
      this._showBar();
    }
    if (this._shown % 20 === 1) this._showBar();
  }

  _onResize(entries) {
    const e = entries[entries.length - 1];
    let w;
    let h;
    if (e.devicePixelContentBoxSize && e.devicePixelContentBoxSize[0]) {
      this._exactBox = true;
      w = e.devicePixelContentBoxSize[0].inlineSize;
      h = e.devicePixelContentBoxSize[0].blockSize;
    } else {
      // Option acceptée sans taille physique livrée (relecture R4) : tailles entières exigées.
      this._exactBox = false;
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
    if (!this._active()) this._fitGo();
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
      seconds, hz: this._hz, laps: this._laps });
    this._render();
  }

  /**
   * Vitesse webcam refusée dans cette zone (la règle y remplacerait c6:0, que la vitesse promet) :
   * aucun état n'a été produit pour cette trame. Signal retiré s'il y en avait un (reprise après un
   * changement de taille ou une sortie du plein écran), retour au panneau « prêt » avec le message
   * `webcamZone` (fichier gardé : autre vitesse, ou plein écran sur un plus grand écran), puis
   * `vorqalux-stop` (raison `webcam-zone`, si une émission était en cours) et `vorqalux-error`
   * (`where: "webcam-zone"`, message du module).
   */
  _refuseWebcam(message) {
    if (this._active()) {
      this._endSignal();
      // `vorqalux-stop` seulement si ce départ a montré des états (reprise automatique d'une
      // émission en cours) : un départ refusé avant tout état n'a pas eu lieu.
      if (this._shown > 0) {
        this._emit("vorqalux-stop", { reason: "webcam-zone", statesShown: this._shown, statesProlonged: this._prolonged,
          seconds: (performance.now() - this._t0) / 1000, hz: this._hz, laps: this._laps });
      }
    }
    this._setState("ready");
    this._emit("vorqalux-error", { where: "webcam-zone", message });
    this._render(this._t.webcamZone, true);
    this._requestPlan();
  }

  /** Erreur non fatale (le Worker reste) : fichier à préparer de nouveau si besoin. */
  _fail(where, err) {
    const message = String(err && err.message ? err.message : err);
    if (this._active()) {
      this._endSignal();
      this._emit("vorqalux-stop", { reason: "error", statesShown: this._shown, statesProlonged: this._prolonged,
        seconds: (performance.now() - this._t0) / 1000, hz: this._hz, laps: this._laps });
    }
    // Le fichier est à choisir (ou préparer) de nouveau après toute erreur.
    this._file = null;
    this._resetFileCounts();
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
    const fs = document.fullscreenElement === this;
    this._fsBtn.hidden = !sending || !this._fsAllowed;
    this._fsBtn.textContent = fs ? T.exitFullscreen : T.fullscreen;
    if (!sending) return;
    if (this._state === "sending" && this._info) {
      const i = this._info;
      // Tour : numéro RÉEL (tours achevés du carrousel, cumulés à travers les reprises, plus un) ;
      // pourcentage ESTIMÉ : états montrés depuis le début de ce tour rapportés aux états d'un
      // tour CALCULÉS par le module (`lap_states`), plafonné à 99 %.
      const perPass = i.lap_states > 0 ? i.lap_states : 0;
      let lap = "";
      if (perPass > 0) {
        lap = tpl(T.lap, { n: this._laps + 1, pct: Math.min(99, Math.floor((this._lapShown / perPass) * 100)) });
      }
      let t = `${this._file ? shownName(this._file.name) : ""}${lap ? " · " + lap : ""}`;
      if (!fs && this._fsAllowed && VorqaluxSender._reduced(i)) t += ` · ${i.speed === "webcam" ? T.webcamFs : T.fasterFs}`;
      if (this._details) {
        const hz = this._hz ? this._hz.toFixed(1) : "?";
        t += ` · ${i.speed} · ${i.frame_width} × ${i.frame_height}, M ${i.module}, ${i.program} · ${this._shown} / ${this._prolonged} · ${hz} Hz`;
      }
      this._status.textContent = t;
    }
  }

  // ------------------------------------------------------------------- panneau

  _requestPlan() {
    if (!this._engine || this._state !== "ready") return;
    const [zw, zh] = this._zone();
    // Deux numéros par demande : le cadre (`_planReq`), le plein écran (`_planReq + 1`).
    this._planReq = (this._planReq || 0) + 2;
    this._plan = null;
    this._fsPlan = null;
    this._post({ t: "fit", req: this._planReq, w: Math.max(1, zw), h: Math.max(1, zh), hz: 60, speed: this._speedCode });
    if (this.speed === "webcam" && this._fsAllowed) {
      // Zone du plein écran : l'écran en pixels physiques, moins la barre et la marge.
      const dpr = window.devicePixelRatio || 1;
      const fw = Math.round(screen.width * dpr) - 2 * MARGIN_PX;
      const fh = Math.round(screen.height * dpr) - Math.round(BAR_PX * dpr) - 2 * MARGIN_PX;
      this._post({ t: "fit", req: this._planReq + 1, w: Math.max(1, fw), h: Math.max(1, fh), hz: 60, speed: this._speedCode });
    }
    this._gateStarts();
  }

  /** Zone réduite : la règle a réduit le module ou retiré des types (le plein écran irait plus vite). */
  static _reduced(p) { return !!p && !p.error && (p.level !== "requested" || p.module < p.module_requested); }

  _planText() {
    const T = this._t;
    const p = this._plan;
    if (!p) return "";
    if (p.error) return p.webcam ? (this._message === T.webcamZone ? "" : T.webcamZone) : T.tooSmall;
    let t = VorqaluxSender._reduced(p) && this._fsAllowed && document.fullscreenElement !== this
      ? (p.speed === "webcam" ? T.webcamFs : T.fasterFs) : "";
    if (this._details) t += ` ${p.frame_width} × ${p.frame_height}, M ${p.module} (${p.module_requested}), ${p.program}, ${p.level}.`;
    return t.trim();
  }

  /** Plan de la trame pour la page hôte : événement `vorqalux-plan` et attribut `data-reduced`. */
  _publishPlan(p) {
    if (!p || p.error) {
      this.removeAttribute("data-reduced");
      this._emit("vorqalux-plan", { ok: false, message: p ? p.error : null, webcam: !!(p && p.webcam) });
      return;
    }
    const reduced = VorqaluxSender._reduced(p);
    this.setAttribute("data-reduced", reduced ? "true" : "false");
    this._emit("vorqalux-plan", { ok: true, reduced, speed: p.speed, frameWidth: p.frame_width,
      frameHeight: p.frame_height, zoneWidth: p.zone_width, zoneHeight: p.zone_height, module: p.module,
      moduleRequested: p.module_requested, program: p.program, requestedProgram: p.requested_program,
      level: p.level });
  }

  _disarm() {
    for (const t of this._armTimers) clearTimeout(t);
    this._armTimers = [];
  }

  /** Bouton inactif pendant `ms`, puis actif ; l'appui doit commencer après l'activation. */
  _armButton(btn, ms) {
    btn.disabled = true;
    btn._armedAt = 0;
    btn._armDone = false;
    btn.addEventListener("pointerdown", () => { btn._downAt = performance.now(); });
    this._armTimers.push(setTimeout(() => { btn._armDone = true; this._gateStart(btn); }, ms));
  }

  /** Bouton actif seulement après son délai ET si le départ est possible (`_startAllowed`). */
  _gateStart(btn) {
    if (!btn._armDone) return;
    const ok = this._startAllowed(btn.dataset.act);
    if (ok && btn.disabled) { btn.disabled = false; btn._armedAt = performance.now(); }
    else if (!ok) { btn.disabled = true; btn._armedAt = 0; }
  }

  _gateStarts() {
    for (const b of this._card.querySelectorAll('[data-act="start"], [data-act="start-fs"]')) this._gateStart(b);
  }

  /**
   * Départ possible par ce bouton. Vitesse « Webcam » dans le panneau « prêt » : « Démarrer »
   * seulement si le plan de la zone du cadre est accepté (c6:0), « Démarrer en plein écran »
   * seulement si le plan de la zone du plein écran (taille de l'écran) l'est ; plan pas encore
   * connu : inactif. Les autres vitesses ne sont pas concernées.
   */
  _startAllowed(act) {
    if (this._state !== "ready" || this.speed !== "webcam") return true;
    if (act === "start") return !!this._plan && !this._plan.error;
    if (act === "start-fs") return this._fsPlan === true;
    return true;
  }

  _render(message, isError) {
    const T = this._t;
    const s = this._state;
    // Textes de l'hôte : langue de l'attribut `lang` (ou du document) ; la ligne
    // d'avertissement porte la sienne (français ou anglais).
    const rawLang = (this.getAttribute("lang") || "").toLowerCase() === "auto" ? navigator.language : (this.getAttribute("lang") || document.documentElement.lang);
    this._root.lang = this._hostTexts && rawLang ? rawLang : this._lang;
    this._message = message || null;
    this._messageIsError = !!isError;
    this._showBar();
    if (this._active()) return;
    this._disarm();
    this._panel.hidden = false;
    this._panel.classList.toggle("top", s === "stopped");
    this._status.textContent = T.title;
    const src = this.getAttribute("src");
    const srcName = this.getAttribute("name") || nameFromUrl(src);
    const fileLine = this._file ? `${esc(shownName(this._file.name))} (${esc(fmtSize(this._file.size, T))})` : "";
    const warnLine = `<p class="warn" role="note" lang="${this._lang}">${esc(T.warn)}</p>`;
    const details = this._details && this._file && this._file.info ? `<p class="details">SHA-256 ${esc(this._file.info.file_sha256)}</p>` : "";
    let h = "";
    if (message) h += `<p class="${isError ? "err" : ""}" role="${isError ? "alert" : "status"}">${esc(message)}</p>`;
    this._warningShown = false;
    if ((s === "reading" || s === "preparing") && this._file) {
      h += `<p>${esc(s === "reading" ? T.reading : T.preparing)}${esc(T.sep)}${fileLine}</p><progress max="1"></progress>
<button type="button" class="secondary" data-act="cancel">${esc(T.cancel)}</button>`;
    } else if (s === "stopped" && this._file && this._file.info) {
      // Après un arrêt : panneau en haut à gauche (rien sous le doigt qui vient d'arrêter),
      // boutons inactifs 1,5 s, l'appui doit commencer après leur activation. La ligne
      // d'avertissement accompagne tout bouton de départ (écran partagé : relecture du pilote).
      h += `<p role="status">${esc(T.stopped)} ${fileLine}</p>${details}<button type="button" class="secondary" data-act="choose">${esc(T.another)}</button>
<div class="go">${warnLine}<button type="button" data-act="resume">${esc(T.resume)}</button></div>`;
      this._warningShown = true;
    } else if (s === "ready" && this._file && this._file.info) {
      h += `<p><strong>${fileLine}</strong></p><p>${esc(T.phone)}</p>
<fieldset class="speed"><legend>${esc(T.speedLegend)}</legend>
<label><input type="radio" name="vq-speed" value="standard"${this.speed === "standard" ? " checked" : ""}> ${esc(T.speedStandard)} <span class="hint">(${esc(T.speedStandardHint)})</span></label>
<label><input type="radio" name="vq-speed" value="fast"${this.speed === "fast" ? " checked" : ""}> ${esc(T.speedFast)} <span class="hint">(${esc(T.speedFastHint)})</span></label>
${this._webcamOffered ? `<label><input type="radio" name="vq-speed" value="webcam"${this.speed === "webcam" ? " checked" : ""}> ${esc(T.speedWebcam)} <span class="hint">(${esc(T.speedWebcamHint)})</span></label>` : ""}
</fieldset>
<p class="small plan">${esc(this._planText())}</p>${details}<button type="button" class="secondary" data-act="choose">${esc(T.another)}</button>
<div class="go">${warnLine}<button type="button" data-act="start">${esc(T.start)}</button>${this._fsAllowed ? `<button type="button" class="secondary" data-act="start-fs">${esc(T.startFs)}</button>` : ""}</div>`;
      this._warningShown = true;
    } else {
      h += `<p>${esc(T.intro)}</p>`;
      if (!this.hasAttribute("no-picker")) h += `<button type="button" data-act="choose">${esc(T.choose)}</button>`;
      if (src) h += `<button type="button" class="secondary" data-act="src">${esc(tpl(T.useSrc, { name: srcName }))}</button>`;
    }
    this._card.innerHTML = h;
    this._fitGo();
    const bar = this._card.querySelector("progress");
    if (bar && this._progress !== null) bar.value = this._progress;
    const btn = (act) => this._card.querySelector(`[data-act="${act}"]`);
    for (const r of this._card.querySelectorAll('input[name="vq-speed"]')) {
      r.addEventListener("change", () => {
        if (!r.checked || this._state !== "ready") return;
        this._speedChosen = r.value === "fast" || r.value === "webcam" ? r.value : "standard";
        this._requestPlan();
      });
    }
    for (const [act, fs] of [["start", false], ["start-fs", true]]) {
      const b = btn(act);
      if (!b) continue;
      this._armButton(b, START_ARM_MS);
      b.addEventListener("click", (e) => this._start(e, b, fs));
    }
    const resumeBtn = btn("resume");
    if (resumeBtn) {
      this._armButton(resumeBtn, AGAIN_ARM_MS);
      resumeBtn.addEventListener("click", (e) => this._start(e, resumeBtn, false));
    }
    const chooseBtn = btn("choose");
    if (chooseBtn) {
      // Après un arrêt, ce bouton aussi attend avant d'accepter un appui.
      if (s === "stopped") this._armButton(chooseBtn, AGAIN_ARM_MS);
      chooseBtn.addEventListener("click", () => {
        if (s === "stopped" && (chooseBtn.disabled || !chooseBtn._armedAt)) return;
        this._input.click();
      });
    }
    if (btn("cancel")) {
      btn("cancel").addEventListener("click", () => {
        // Annulation : le Worker est GARDÉ. Le recréer recharge le script du composant par le
        // réseau (servi en « no-cache » par le site : revalidation obligatoire), ce qui échoue hors
        // ligne. La préparation en cours finit dans le Worker (moins d'une seconde mesurée pour
        // 32 Mio sous Node) ; sa réponse, d'une demande dépassée, est ignorée ; « reset » libère
        // ensuite le fichier.
        this._post({ t: "reset" });
        this._file = null;
        this._resetFileCounts();
        this._nextCounter = null;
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
export { createEngine, isDue, measureHz, truncUtf8, checkHostTexts, tpl, fmtSize, HOST_TEXT_KEYS, HOST_TEXT_LIMITS, HOST_TEXT_MESSAGE_MAX, TEXTS_FOR_CHECKS };
