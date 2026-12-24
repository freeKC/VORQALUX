// <vorqalux-receiver> : récepteur VORQALUX dans le navigateur, EXPÉRIMENTAL (IND-I3-03).
//
// Module ES sans dépendance ni outil de construction. Le même fichier sert de Worker
// (`new Worker(import.meta.url, { type: "module" })`) : le décodage (module WebAssembly
// `vorqalux-receiver.wasm`, crates/web-rx, un seul fil) tourne hors du fil de l'affichage ; le
// fil principal ouvre la caméra, montre l'aperçu et passe au Worker une image à la fois : tant que
// la précédente n'est pas décodée, les nouvelles sont sautées (comptées), jamais mises en file.
//
// Vie privée : rien ne quitte l'appareil. Aucune requête réseau après le chargement du module (sauf ce
// script, redemandé quand le visiteur recharge une page dont le module est d'une autre version) ;
// les images de la caméra et le fichier restent dans cet onglet ; le fichier n'est écrit qu'après
// « Recevoir » (question posée avec le nom et la taille AVANT toute écriture) et n'est enregistré
// que par « Enregistrer ». Un texte ou un lien reçu (ADR 0019) est montré tel que la règle du cœur
// l'a reconnu, en `textContent` seulement ; rien n'est copié ni ouvert sans un geste. Ouvrir un lien
// contacte ce site, dans un nouvel onglet : seule sortie possible, sur ce clic seulement (avant lui,
// aucun élément de la page ne porte l'adresse reçue ailleurs que dans son texte).
//
// Caméra : demandée SEULEMENT sur un clic approuvé du visiteur sur le bouton du composant
// (`click`, `isTrusted`, activation utilisateur en cours quand le navigateur l'expose) ; libérée
// à l'arrêt, à la fin de la réception, quand l'onglet est masqué, quand l'élément est retiré ;
// une piste obtenue après un tel arrêt est éteinte aussitôt. Un refus est un état normal, expliqué.
// Réglages de la caméra figés seulement quand l'écran émetteur est accroché, relâchés quand il est
// perdu (politique de l'application Android).
//
// Contrat (README.md du paquet) : attributs `lang` (fr, en), `max-size`, `resolution` (max, 2160,
// 1080, 720), `frame-path` (auto, processor, callback, canvas, animation), `save` (auto,
// download, picker), `fill` ; méthodes `stop()`, `reset()` ; propriétés `state`, `file`,
// `diagnostics` ; événements `vorqalux-state`, `vorqalux-camera`, `vorqalux-question`,
// `vorqalux-progress`, `vorqalux-file`, `vorqalux-error` (bubbles, composed).

const ABI = 2;
const IS_WORKER = typeof WorkerGlobalScope !== "undefined" && globalThis instanceof WorkerGlobalScope;

/** Formats de VideoFrame dont le premier plan est la luminance 8 bits. */
const YUV_FORMATS = new Set(["I420", "I420A", "I422", "I422A", "I444", "I444A", "NV12", "NV12A", "NV21"]);
const STAGES = ["front", "assemblage", "etalonnage", "ldpc", "transport", "total"];

// ---------------------------------------------------------------------------------------------
// Moteur, exécuté dans le Worker (jamais sur le fil principal). Messages reçus : init, open, frame, answer,
// export, close ; envoyés : ready, opened, done, status, file, error. Chaque message de session
// porte `sid` ; une réponse d'une session close est ignorée par l'élément.

function createEngine(post) {
  let module = null;
  let x = null;
  let sid = 0;
  let canvas = null;
  let ctx = null;
  let chain = Promise.resolve();

  const now = () => performance.now();
  const text = () => new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.vq_rx_text_ptr(), x.vq_rx_text_len()));
  const message = (e) => String(e && e.message ? e.message : e);

  async function instantiate() {
    x = null;
    const inst = await WebAssembly.instantiate(module, { vorqalux: { now_ms: now } });
    if (inst.exports.vq_rx_abi() !== ABI) {
      throw Object.assign(new Error(`interface ${inst.exports.vq_rx_abi()}, ${ABI} attendue`), { outdated: true });
    }
    x = inst.exports;
  }

  /** Erreur venue du module (piège) : instance perdue, à recréer à la session suivante. */
  function lost(where, e, s) {
    x = null;
    post({ t: "error", where, message: `module : ${message(e)}`, fatal: true, sid: s });
  }

  function status() {
    if (x.vq_rx_status() !== 1) throw new Error(text());
    return JSON.parse(text());
  }

  /** Image écrite dans le tampon du module : rend [code, largeur, hauteur, décalage, pas]. */
  async function writeFrame(m) {
    if (m.kind === "videoframe") {
      const vf = m.frame;
      try {
        const w = vf.visibleRect ? vf.visibleRect.width : vf.displayWidth;
        const h = vf.visibleRect ? vf.visibleRect.height : vf.displayHeight;
        const f = vf.format;
        if (f && (YUV_FORMATS.has(f) || f === "RGBA" || f === "RGBX" || f === "BGRA" || f === "BGRX")) {
          const size = vf.allocationSize();
          const p = x.vq_rx_frame_buffer(size);
          if (p === 0) throw new Error(text());
          const layout = await vf.copyTo(new Uint8Array(x.memory.buffer, p, size));
          const code = YUV_FORMATS.has(f) ? 1 : (f[0] === "R" ? 4 : 5);
          return [code, w, h, layout[0].offset, layout[0].stride, `VideoFrame ${f}`];
        }
        // Format inconnu ou opaque : dessin sur un canvas hors écran.
        return drawn(vf, w, h, `VideoFrame ${f || "opaque"} dessinée`);
      } finally {
        vf.close();
      }
    }
    if (m.kind === "bitmap") {
      try {
        return drawn(m.frame, m.frame.width, m.frame.height, "ImageBitmap dessinée");
      } finally {
        m.frame.close();
      }
    }
    // Pixels déjà lus (RGBA du fil principal, ou luminance des contrôles sous Node).
    const data = new Uint8Array(m.buffer);
    const p = x.vq_rx_frame_buffer(data.length);
    if (p === 0) throw new Error(text());
    new Uint8Array(x.memory.buffer, p, data.length).set(data);
    return m.kind === "luma" ? [1, m.w, m.h, 0, m.w, "luminance"] : [4, m.w, m.h, 0, m.w * 4, "RGBA lue par le fil principal"];
  }

  function drawn(source, w, h, path) {
    if (typeof OffscreenCanvas === "undefined") throw new Error("OffscreenCanvas absent");
    if (!canvas || canvas.width !== w || canvas.height !== h) {
      canvas = new OffscreenCanvas(w, h);
      ctx = canvas.getContext("2d", { willReadFrequently: true, alpha: false });
    }
    ctx.drawImage(source, 0, 0, w, h);
    const img = ctx.getImageData(0, 0, w, h);
    const p = x.vq_rx_frame_buffer(img.data.length);
    if (p === 0) throw new Error(text());
    new Uint8Array(x.memory.buffer, p, img.data.length).set(img.data);
    return [4, w, h, 0, w * 4, path];
  }

  async function handle(m) {
    switch (m.t) {
      case "init": {
        try {
          module = m.module;
          await instantiate();
          post({ t: "ready", maxBytes: x.vq_rx_max_file_bytes(), maxSide: x.vq_rx_max_side(),
            offscreen: typeof OffscreenCanvas !== "undefined" });
        } catch (e) {
          post({ t: "error", where: "init", message: message(e), outdated: !!(e && e.outdated), fatal: true, sid: 0 });
        }
        break;
      }
      case "open": {
        // Instance neuve à chaque session : mémoire rendue d'une session à l'autre, et aucun
        // état hérité d'une instance qui aurait piégé.
        try {
          await instantiate();
          sid = m.sid;
          if (x.vq_rx_open(m.maxBytes || 0) !== 1) throw new Error(text());
          // Refus gardés par la page (sessions précédentes) : jamais proposés de nouveau.
          for (const id of m.refused || []) {
            const b = new TextEncoder().encode(String(id));
            const p = x.vq_rx_arg(b.length);
            if (p === 0) continue;
            new Uint8Array(x.memory.buffer, p, b.length).set(b);
            x.vq_rx_refuse_id();
          }
          if (x.vq_rx_status() !== 1) throw new Error(text());
          post({ t: "opened", sid, status: JSON.parse(text()) });
        } catch (e) {
          lost("open", e, m.sid);
        }
        break;
      }
      case "frame": {
        if (m.sid !== sid || !x) {
          if (m.frame && m.frame.close) m.frame.close();
          post({ t: "done", sid: m.sid, seq: m.seq, skipped: true });
          break;
        }
        const t0 = now();
        try {
          const [code, w, h, off, stride, path] = await writeFrame(m);
          const t1 = now();
          const r = x.vq_rx_submit(code, w, h, off, stride, m.ts, m.dropped || 0);
          if (r !== 1) {
            post({ t: "done", sid, seq: m.seq, refused: text(), path, w, h });
            break;
          }
          const timings = STAGES.map((_, i) => x.vq_rx_timing(i));
          post({ t: "done", sid, seq: m.seq, status: status(), timings, copyMs: t1 - t0, ms: now() - t0,
            path, w, h, memory: x.memory.buffer.byteLength });
        } catch (e) {
          if (e instanceof WebAssembly.RuntimeError) { lost("frame", e, sid); break; }
          post({ t: "done", sid, seq: m.seq, refused: message(e) });
        }
        break;
      }
      case "answer": {
        if (m.sid !== sid || !x) break;
        try {
          const r = x.vq_rx_answer(m.seq, m.accept ? 1 : 0);
          post({ t: "status", sid, status: r === 1 ? JSON.parse(text()) : status(), refused: r === 1 ? null : text() });
        } catch (e) {
          lost("answer", e, sid);
        }
        break;
      }
      case "export": {
        if (m.sid !== sid || !x) break;
        try {
          if (x.vq_rx_export_open() !== 1) throw new Error(text());
          const info = JSON.parse(text());
          const parts = [];
          for (;;) {
            const n = x.vq_rx_export_read(1 << 20);
            if (n < 0) throw new Error(text());
            if (n === 0) break;
            parts.push(new Uint8Array(x.memory.buffer, x.vq_rx_out_ptr(), n).slice());
          }
          if (x.vq_rx_export_finish() !== 1) throw new Error(text());
          const check = JSON.parse(text());
          const blob = new Blob(parts, { type: "application/octet-stream" });
          // Fichier, texte ou lien (ADR 0019) : règle du cœur, sur le fichier vérifié seulement. Un
          // échec, piège compris (instance perdue), ne retire rien : le fichier est remis sans.
          let delivered = null;
          try {
            if (check.verified && x.vq_rx_classify_delivered() === 1) delivered = JSON.parse(text());
          } catch (e) {
            if (e instanceof WebAssembly.RuntimeError) x = null;
          }
          post({ t: "file", sid, info, check, blob, delivered });
        } catch (e) {
          if (e instanceof WebAssembly.RuntimeError) lost("export", e, sid);
          else post({ t: "error", where: "export", message: message(e), sid });
        }
        break;
      }
      case "close": {
        if (m.sid === sid) {
          sid = 0;
          try { if (x) x.vq_rx_close(); } catch { x = null; }
        }
        break;
      }
      case "release": {
        // Élément retiré : l'instance (et sa mémoire) est abandonnée ; le Worker reste prêt.
        sid = 0;
        x = null;
        canvas = null;
        ctx = null;
        break;
      }
      default:
        break;
    }
  }

  // Messages traités un à un, dans l'ordre (la copie d'une VideoFrame est asynchrone).
  return function onMessage(m) {
    chain = chain.then(() => handle(m)).catch((e) => post({ t: "error", where: "worker", message: message(e), sid }));
    return chain;
  };
}

if (IS_WORKER) {
  const handle = createEngine((m) => globalThis.postMessage(m));
  globalThis.onmessage = (e) => { handle(e.data); };
}

// ---------------------------------------------------------------------------------------------
// Fil principal : élément personnalisé.


const TEXTS = {
  en: {
    title: "Receive a file",
    intro: "Point this device's camera at the screen that is sending. The file is decoded in this browser: no image and no byte of the file leaves the device.",
    open: "Open the camera",
    opening: "Opening the camera…",
    aim: "Aim at the sending screen",
    searching: "Looking for the screen…",
    found: "Screen found",
    hint: "Still nothing? Move closer to the sending screen, hold still and clean the lens.",
    lowRes: (w, h) => `The camera only gives ${w} × ${h}: reception will be slow, or impossible. Move closer so that the screen fills the frame.`,
    askTitle: "Receive this file?",
    accept: "Receive",
    refuse: "Refuse",
    refused: "File refused: it will not be offered again while this page stays open.",
    tooBig: (s, max) => `is ${s}. This page receives ${max} at most: use the VORQALUX app for this file.`,
    receiving: "Receiving…",
    verifying: "Checking the file…",
    received: "File received",
    receivedLine: "The file is complete and checked. Save it to keep it.",
    // Texte ou lien reçu : libellés de l'application Android (PlainText.kt) ; pas de « Partager »,
    // donc la phrase du texte long de Windows.
    textTitle: "Text received",
    linkTitle: "Link received",
    textLong: "The text is long: only the beginning is shown. “Copy” takes the whole text.",
    linkSite: "Website",
    linkAddress: "Full address",
    linkCheck: "Check the address before opening the link.",
    openLink: "Open the link",
    linkFailed: "The link could not be opened.",
    copyText: "Copy",
    copyAddress: "Copy the address",
    copyDone: "Copied",
    copyFailed: "Copying failed.",
    keepFile: "To keep the file as well, tap “Save”.",
    save: "Save",
    saved: "File saved and read back: identical.",
    savedBad: "The saved copy differs from the received file: do not use it, save again.",
    saveRequested: "Saving requested from the browser, which downloads the file. This page cannot tell whether the download succeeded: check the file in your downloads.",
    saveFailed: "Saving did not complete. The received file is still here: try again.",
    saveInterrupted: "Saving was interrupted when you left the page. The received file is still here: try again.",
    emptyLeft: "An empty file with this name may remain: delete or replace it.",
    savingTitle: "Saving…",
    saving: "Keep this page open until saving is finished.",
    saveBusy: "Saving…",
    another: "Receive another file",
    discardAsk: "This file has not been saved: it will be lost.",
    discardConfirm: "Lose it and receive another",
    discardAskDownload: "The download was requested, but this page cannot tell whether it succeeded. Check that the file is in your downloads before receiving another.",
    stop: "Stop",
    stopped: "Camera stopped. What was already received is kept.",
    resume: "Resume",
    hiddenStopped: "The camera was released when the tab was hidden. What was already received is kept.",
    deniedTitle: "Camera not allowed",
    denied: "Without the camera, this page cannot receive. Allow the camera for this site in the browser, then try again.",
    blocked: "This page is not allowed to use the camera (site setting).",
    insecure: "The camera needs a secure page (HTTPS or localhost).",
    noCamera: "No usable camera was found on this device.",
    busy: "The camera is busy or stopped. Close other apps or tabs that use it, then try again.",
    retry: "Try again",
    failed: "Reception stopped because of a problem. Try again; if it happens again, reload the page.",
    outdated: "This page is out of date: reload it.",
    reload: "Reload the page",
    unsupported: "This browser cannot run the receiver (WebAssembly or Worker missing).",
    percent: (p) => `${p}%`,
    videoLabel: "Camera preview",
    progressLabel: "Reception progress",
    diag: "Diagnostics",
    diagNote: "No file name, file fingerprint or camera identifier in these diagnostics.",
    copy: "Copy diagnostics",
    copied: "Copied.",
    selected: "Text selected: copy it (long press, then Copy; or Ctrl+C).",
    sizeUnit: ["B", "KiB", "MiB"],
  },
  fr: {
    title: "Recevoir un fichier",
    intro: "Tournez la caméra de cet appareil vers l'écran qui émet. Le fichier est décodé dans ce navigateur : aucune image ni aucun octet du fichier ne quitte l'appareil.",
    open: "Ouvrir la caméra",
    opening: "Ouverture de la caméra…",
    aim: "Visez l'écran qui émet",
    searching: "Recherche de l'écran…",
    found: "Écran trouvé",
    hint: "Toujours rien ? Rapprochez-vous de l'écran qui émet, tenez l'appareil immobile et nettoyez l'objectif.",
    lowRes: (w, h) => `La caméra ne donne que ${w} × ${h} : la réception sera lente, voire impossible. Rapprochez-vous pour que l'écran remplisse le cadre.`,
    askTitle: "Recevoir ce fichier ?",
    accept: "Recevoir",
    refuse: "Refuser",
    refused: "Fichier refusé : il ne vous sera plus proposé tant que cette page reste ouverte.",
    tooBig: (s, max) => `fait ${s}. Cette page reçoit ${max} au plus : utilisez l'application VORQALUX pour ce fichier.`,
    receiving: "Réception…",
    verifying: "Vérification du fichier…",
    received: "Fichier reçu",
    receivedLine: "Le fichier est complet et vérifié. Enregistrez-le pour le garder.",
    textTitle: "Texte reçu",
    linkTitle: "Lien reçu",
    textLong: "Le texte est long : seul le début est affiché. « Copier » prend le texte entier.",
    linkSite: "Site",
    linkAddress: "Adresse complète",
    linkCheck: "Vérifiez l'adresse avant d'ouvrir le lien.",
    openLink: "Ouvrir le lien",
    linkFailed: "Le lien n'a pas pu être ouvert.",
    copyText: "Copier",
    copyAddress: "Copier l'adresse",
    copyDone: "Copié",
    copyFailed: "La copie n'a pas pu se faire.",
    keepFile: "Pour garder aussi le fichier, touchez « Enregistrer ».",
    save: "Enregistrer",
    saved: "Fichier enregistré et relu : identique.",
    savedBad: "La copie enregistrée ne correspond pas au fichier reçu : ne l'utilisez pas et enregistrez-le à nouveau.",
    saveRequested: "Enregistrement demandé au navigateur, qui télécharge le fichier. Cette page ne peut pas savoir si le téléchargement a abouti : vérifiez le fichier dans vos téléchargements.",
    saveFailed: "L'enregistrement n'a pas abouti. Le fichier reçu est toujours là : réessayez.",
    saveInterrupted: "L'enregistrement a été interrompu quand vous avez quitté la page. Le fichier reçu est toujours là : réessayez.",
    emptyLeft: "Un fichier vide portant ce nom a pu rester : supprimez-le ou remplacez-le.",
    savingTitle: "Enregistrement en cours…",
    saving: "Gardez cette page ouverte jusqu'à la fin de l'enregistrement.",
    saveBusy: "Enregistrement…",
    another: "Recevoir un autre fichier",
    discardAsk: "Ce fichier n'est pas enregistré : il sera perdu.",
    discardConfirm: "Le perdre et recevoir un autre fichier",
    discardAskDownload: "Le téléchargement a été demandé, mais cette page ne peut pas savoir s'il a abouti. Vérifiez que le fichier est dans vos téléchargements avant d'en recevoir un autre.",
    stop: "Arrêter",
    stopped: "Caméra arrêtée. Ce qui a déjà été reçu est gardé.",
    resume: "Reprendre",
    hiddenStopped: "La caméra a été libérée quand l'onglet a été masqué. Ce qui a déjà été reçu est gardé.",
    deniedTitle: "Caméra non autorisée",
    denied: "Sans la caméra, cette page ne peut pas recevoir. Autorisez la caméra pour ce site dans le navigateur, puis réessayez.",
    blocked: "Cette page n'a pas le droit d'utiliser la caméra (réglage du site).",
    insecure: "La caméra exige une page sûre (HTTPS ou localhost).",
    noCamera: "Aucune caméra utilisable n'a été trouvée sur cet appareil.",
    busy: "La caméra est occupée ou s'est arrêtée. Fermez les autres applications ou onglets qui l'utilisent, puis réessayez.",
    retry: "Réessayer",
    failed: "La réception s'est arrêtée à cause d'un problème. Réessayez ; si cela se reproduit, rechargez la page.",
    outdated: "Cette page n'est plus à jour : rechargez-la.",
    reload: "Recharger la page",
    unsupported: "Ce navigateur ne peut pas faire tourner le récepteur (WebAssembly ou Worker absent).",
    percent: (p) => `${p} %`,
    videoLabel: "Aperçu de la caméra",
    progressLabel: "Progression de la réception",
    diag: "Diagnostic",
    diagNote: "Ni le nom ni l'empreinte du fichier, ni l'identifiant de la caméra dans ce diagnostic.",
    copy: "Copier le diagnostic",
    copied: "Copié.",
    selected: "Texte sélectionné : copiez-le (appui long, puis Copier ; ou Ctrl+C).",
    sizeUnit: ["o", "Kio", "Mio"],
  },
};

/** Délai avant le conseil « Toujours rien ? » (ms), comme l'application. */
const SEARCH_HINT_MS = 15000;
/**
 * Boutons d'une question nouvelle inactifs pendant ce délai (ms) : un toucher destiné au bouton
 * qui occupait la place avant elle ne l'accepte pas. Propre au Web (l'application pose la
 * question dans une fenêtre à part, sans délai).
 */
const ARM_MS = 800;
/** Plus long texte montré (unités UTF-16), comme les applications ; « Copier » prend le texte entier. */
const DISPLAY_MAX = 8192;
/** « Copié » montré sur le bouton pendant ce délai (ms), comme sous Windows. */
const COPIED_MS = 2000;
/** « Ouvrir le lien » ignoré pendant ce délai après une ouverture (double clic, ms). */
const OPEN_REPEAT_MS = 1000;
/** Attente du script redemandé au serveur avant de recharger la page (ms, au plus). */
const RELOAD_WAIT_MS = 5000;
/** Résolutions demandées (idéales) par valeur de l'attribut `resolution`. */
const RESOLUTIONS = { max: [3840, 2160], 2160: [3840, 2160], 1080: [1920, 1080], 720: [1280, 720] };
/** Durées de décodage gardées pour les quantiles du diagnostic. */
const KEEP_TIMINGS = 600;
/**
 * Plus petit côté d'image en dessous duquel le visiteur est prévenu (rapport de coût : en
 * dessous de 1080 lignes, seuls les états les plus robustes passent, en SIMULATION).
 */
const LOW_RES = 1080;
/** Images refusées de suite par le module avant l'état d'erreur. */
const MAX_REFUSALS = 15;
/** Sans réponse du Worker pendant ce délai alors qu'une image est en décodage : échec (ms). */
const WATCHDOG_MS = 5000;
/** Fichiers refusés par le visiteur, gardés tant que la page reste ouverte (identifiants). */
const pageRefused = new Set();
const MAX_PAGE_REFUSED = 64;
/**
 * Enregistrement par le sélecteur interrompu (page masquée, quittée ou gelée) et toujours en
 * cours au retour : échec déclaré après ce délai (ms).
 */
const SAVE_GRACE_MS = 10000;
/**
 * Enregistrement par le sélecteur toujours en cours après ce délai, page restée visible : échec
 * déclaré (ms). Un enregistrement qui aboutit plus tard est relu et, s'il est égal, annoncé.
 */
const SAVE_STALL_MS = 60000;
/** Après un téléchargement demandé, « Enregistrer » ignoré pendant ce délai (double clic, ms). */
const SAVE_REPEAT_MS = 1000;
/** Adresse `blob:` d'un téléchargement gardée ce délai après l'oubli du fichier (ms). */
const BLOB_KEEP_MS = 60000;

/**
 * Politique de verrouillage des réglages de la caméra, celle de l'application Android
 * (`LockPolicy` de `ControlPolicy.kt`) : réglages automatiques au départ ; figés quand l'écran
 * émetteur est accroché depuis `lockAfterMs` ; relâchés quand il est perdu depuis
 * `releaseAfterMs`. `update` rend "lock", "release" ou null. Pure (contrôlée sous Node).
 */
class LockPolicy {
  constructor(lockAfterMs = 1000, releaseAfterMs = 3000) {
    this.lockAfterMs = lockAfterMs;
    this.releaseAfterMs = releaseAfterMs;
    this.reset();
  }

  reset() {
    this.lockedSince = null;
    this.unlockedSince = null;
    this.locked = false;
  }

  update(now, screenLocked) {
    if (screenLocked) {
      this.unlockedSince = null;
      if (this.lockedSince === null) this.lockedSince = now;
      if (!this.locked && now - this.lockedSince >= this.lockAfterMs) {
        this.locked = true;
        return "lock";
      }
      return null;
    }
    this.lockedSince = null;
    if (this.unlockedSince === null) this.unlockedSince = now;
    if (this.locked && now - this.unlockedSince >= this.releaseAfterMs) {
      this.locked = false;
      return "release";
    }
    return null;
  }
}

/**
 * Worker inoccupé gardé pour le prochain élément (un au plus) : un élément retiré rend le sien
 * au lieu de l'arrêter, car en recréer un exige de recharger le script, impossible hors ligne
 * (« rien ne quitte l'appareil » vaut aussi après une coupure du réseau).
 */
let idleWorker = null;

let moduleCache = null;
function loadModule() {
  if (!moduleCache) {
    const url = new URL("vorqalux-receiver.wasm", import.meta.url);
    moduleCache = (async () => {
      // Toujours revalidé auprès du serveur : un ancien module gardé en cache ne va pas avec ce script.
      const res = await fetch(url, { cache: "no-cache" });
      if (!res.ok) throw new Error(`${url} : HTTP ${res.status}`);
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

const STYLE = `
:host { display: block; position: relative; min-height: 360px; background: #0b0c10; color: #e8e8e8;
  font: 15px/1.45 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; contain: content; }
:host([hidden]), [hidden] { display: none !important; }
:host([fill]) { position: fixed; inset: 0; min-height: 0; z-index: 1; }
.root { position: absolute; inset: 0; display: flex; flex-direction: column; }
.stage { position: relative; flex: 1 1 60%; min-height: 160px; background: #000; overflow: hidden; }
video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; background: #000; }
.frame { position: absolute; border: 2px solid rgba(74, 110, 224, 0.85); border-radius: 12px; box-sizing: border-box; pointer-events: none; }
.frame.locked { border-color: rgba(80, 200, 120, 0.95); }
.aim { position: absolute; left: 50%; bottom: 12px; transform: translateX(-50%); background: rgba(0, 0, 0, 0.65);
  color: #fff; padding: 6px 12px; border-radius: 8px; font-size: 16px; white-space: nowrap; }
.bar { flex: 0 0 auto; display: flex; align-items: center; gap: 12px; padding: 6px 12px; min-height: 56px;
  box-sizing: border-box; background: #15171c; border-bottom: 1px solid #2a2d35; }
.bar .status { flex: 1 1 auto; font-size: 15px; }
.sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
.panel { flex: 0 1 auto; overflow: auto; padding: 14px 16px; box-sizing: border-box; background: #15171c; border-top: 1px solid #2a2d35; }
:host([data-state="idle"]) .panel, :host([data-state="denied"]) .panel, :host([data-state="received"]) .panel,
:host([data-state="error"]) .panel, :host([data-state="unsupported"]) .panel, :host([data-state="stopped"]) .panel { flex: 1 1 auto; }
h2 { font-size: 18px; margin: 0 0 8px; color: #fff; }
p { margin: 0 0 10px; }
bdi { font-weight: 600; }
.small { font-size: 13px; color: #9aa0ab; word-break: break-all; }
.err { color: #ff8a80; }
.ok { color: #8be0a4; }
.actions { display: flex; flex-wrap: wrap; gap: 12px; margin: 8px 0; }
button { font: inherit; padding: 9px 16px; border-radius: 6px; border: 1px solid #4a6ee0; background: #2f55d4;
  color: #fff; cursor: pointer; margin: 0; min-height: 44px; }
button.secondary { background: transparent; color: #cfd6ff; border-color: #4a4f5c; }
button.stop { background: #3a1e22; border-color: #e57373; color: #fff; flex: 0 0 auto; }
button:disabled { opacity: 0.5; cursor: default; }
button.done { background: #1f6b3a; border-color: #8be0a4; color: #fff; }
.delivered { margin: 0 0 12px; padding: 0 0 4px; border-bottom: 1px solid #2a2d35; }
.delivered .text { max-height: 40vh; overflow: auto; margin: 0 0 10px; padding: 12px; border: 1px solid #4a4f5c; border-radius: 8px;
  background: #0b0c10; color: #fff; white-space: pre-wrap; overflow-wrap: anywhere; }
.delivered .label { margin: 0; font-size: 13px; color: #9aa0ab; }
.delivered .host { font-size: 20px; font-weight: 700; color: #fff; overflow-wrap: anywhere; }
.delivered .url { padding: 10px; border-radius: 8px; background: #0b0c10; color: #fff; overflow-wrap: anywhere;
  font-family: ui-monospace, Consolas, Menlo, monospace; }
.delivered .text:focus-visible, button:focus-visible { outline: 3px solid #ffd34d; outline-offset: 2px; }
progress { width: 100%; height: 10px; }
details { flex: 0 0 auto; background: #0f1014; border-top: 1px solid #2a2d35; font-size: 12px; }
summary { cursor: pointer; padding: 6px 16px; color: #9aa0ab; }
details p { margin: 4px 16px; }
details pre { margin: 0; padding: 6px 16px; max-height: 40vh; overflow: auto; white-space: pre-wrap; color: #cfd2d8; }
details button { margin: 4px 16px 8px; font-size: 13px; padding: 6px 12px; min-height: 0; }
`;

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
  const d = (v) => (units[0] === "o" ? v.toFixed(1).replace(".", ",") : v.toFixed(1));
  if (n < 1024) return `${n} ${units[0]}`;
  if (n < 1024 * 1024) return `${d(n / 1024)} ${units[1]}`;
  return `${d(n / 1048576)} ${units[2]}`;
}

const quantile = (v, p) => {
  if (!v.length) return null;
  const s = [...v].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor(s.length * p))];
};
const r1 = (v) => (v == null ? null : Math.round(v * 10) / 10);
const esc = (v) => String(v).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;" }[c]));

/**
 * Rectangle de l'image dans un élément `ew × eh` qui la montre en entier (`object-fit:
 * contain`) : [x, y, largeur, hauteur].
 */
function containRect(vw, vh, ew, eh) {
  if (!vw || !vh || !ew || !eh) return null;
  const s = Math.min(ew / vw, eh / vh);
  const w = vw * s;
  const h = vh * s;
  return [(ew - w) / 2, (eh - h) / 2, w, h];
}

/** Pourcentage montré : symboles réunis sur symboles nécessaires, jamais 100 avant la fin, jamais sous
 *  `floor`, le pourcentage déjà montré pour ce fichier (le compte baisse si un morceau est purgé). */
function percentOf(st) {
  if (st.phase === "complete") return 100;
  const f = st.file;
  if (!f || !f.symbols_needed) return 0;
  return Math.min(99, Math.max(st.floor || 0, Math.floor((100 * f.symbols_useful) / f.symbols_needed)));
}

/**
 * Ce que l'écran de fin montre pour la réponse `d` du cœur (JSON `vorqalux-delivered-1`) : texte
 * `{ kind, text, shown, cut }`, lien `{ kind, url, host }`, ou null (écran de fin d'un fichier :
 * fichier ordinaire, réponse absente ou inconnue, texte vide ou blanc). La reconnaissance est celle du
 * cœur ; il n'y a ici que les deux règles d'écran des applications : rien à montrer pour un texte fait
 * de blancs, au plus `max` unités UTF-16 du rendu `display`, sans couper un caractère. Pure.
 */
function deliveredView(d, max = DISPLAY_MAX) {
  if (!d || d.schema !== "vorqalux-delivered-1") return null;
  if (d.kind === "link" && typeof d.url === "string" && typeof d.host === "string") return { kind: "link", url: d.url, host: d.host };
  if (d.kind !== "text" || typeof d.text !== "string" || typeof d.display !== "string") return null;
  if (/^[\p{Zs}\p{Zl}\p{Zp}\t-\r\x1c-\x1f\u00ad\u200c\u200d]*$/u.test(d.text)) return null;
  const cut = d.display.length > max;
  const c = cut ? d.display.charCodeAt(max - 1) : 0;
  return { kind: "text", text: d.text, shown: cut ? d.display.slice(0, c >= 0xd800 && c < 0xdc00 ? max - 1 : max) : d.display, cut };
}

/**
 * Seconde barrière avant d'ouvrir un lien reçu, au cas où la réponse `d` du cœur serait fausse : adresse
 * absolue en http ou https, ASCII visible, sans identifiants, dont le site, lu par le navigateur, est
 * celui qui est affiché. Ne reconnaît rien : la règle est celle du cœur, celle-ci ne peut que refuser. Pure.
 */
function openable(d) {
  try {
    if (!/^https?:\/\/[\x21-\x7e]+$/.test(d.url)) return false;
    const u = new URL(d.url);
    // IPv6 : le navigateur raccourcit l'écriture ; le site affiché est mis sous la même forme.
    const site = /^\[[0-9a-f:.]+\]$/.test(d.host) ? new URL(`http://${d.host}/`).hostname : d.host;
    return !u.username && !u.password && u.hostname !== "" && u.hostname === site;
  } catch { return false; }
}

/** Réglages de la caméra recopiés dans le diagnostic, sans identifiant de l'appareil. */
function publicSettings(s) {
  if (!s) return null;
  const out = { ...s };
  delete out.deviceId;
  delete out.groupId;
  return out;
}

/**
 * Capacités qui décident de la voie d'enregistrement : sélecteur de fichier présent ; appareil
 * mobile selon les indications client (`navigator.userAgentData.mobile`, structurée, pas la
 * chaîne de l'agent utilisateur) ; aucun pointeur fin ni survol (écran tactile seul).
 */
function saveCapabilities() {
  const mm = (q) => typeof matchMedia === "function" && matchMedia(q).matches;
  return {
    picker: typeof window.showSaveFilePicker === "function",
    mobile: navigator.userAgentData && typeof navigator.userAgentData.mobile === "boolean" ? navigator.userAgentData.mobile : null,
    android: !!(navigator.userAgentData && navigator.userAgentData.platform === "Android"),
    touchOnly: !mm("(any-pointer: fine)") && !mm("(any-hover: hover)"),
  };
}

/**
 * Voie d'enregistrement : "picker" (sélecteur, copie relue et comparée) ou "download"
 * (téléchargement mené par le navigateur). Attribut `save` : "picker" ou "download" forcent la
 * voie (le sélecteur absent, téléchargement) ; sinon, téléchargement sur un appareil mobile ou
 * tactile seul, où la page peut être gelée dès qu'elle passe en arrière-plan alors que le
 * sélecteur exige qu'elle vive jusqu'à la fin de `close()` ; sélecteur ailleurs. Pure.
 */
function saveWay(attr, caps) {
  if (attr === "download" || !caps.picker) return "download";
  if (attr === "picker") return "picker";
  return caps.mobile === true || caps.android === true || caps.touchOnly ? "download" : "picker";
}

/**
 * Retire un fichier laissé vide par un enregistrement manqué. Rend "removed" (retiré),
 * "not-empty" (non vide : jamais retiré), "kept-empty" (vide, retrait impossible : `remove()`
 * absent, ou verrou d'une écriture encore ouverte), "absent" (`NotFoundError` : déjà absent) ou
 * "unknown" (illisible pour une autre raison, permission retirée par exemple : un fichier vide a pu
 * rester). La lecture et le retrait ne sont pas atomiques : un `close()` qui aboutit entre les deux
 * peut faire retirer un fichier complet (la page annonce alors un échec et garde le fichier reçu).
 */
async function removeIfEmpty(handle) {
  let f;
  try { f = await handle.getFile(); } catch (e) { return e && e.name === "NotFoundError" ? "absent" : "unknown"; }
  if (f.size !== 0) return "not-empty";
  if (typeof handle.remove !== "function") return "kept-empty";
  try { await handle.remove(); return "removed"; } catch { return "kept-empty"; }
}

/** Promesse bornée : `fallback` si `p` n'a pas abouti après `ms`. */
function within(p, ms, fallback) {
  let t = 0;
  return Promise.race([p, new Promise((r) => { t = setTimeout(() => r(fallback), ms); })]).finally(() => clearTimeout(t));
}

/** SHA-256 (hexadécimal) d'un Blob. */
async function sha256Hex(blob) {
  const h = await crypto.subtle.digest("SHA-256", await blob.arrayBuffer());
  return [...new Uint8Array(h)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

const LIVE_STATES = new Set(["opening", "searching", "question", "too_big", "receiving", "verifying"]);

const BaseElement = IS_WORKER || typeof HTMLElement === "undefined" ? class {} : HTMLElement;

class VorqaluxReceiver extends BaseElement {
  static get observedAttributes() { return ["lang"]; }

  constructor() {
    super();
    this._state = "idle";
    this._worker = null;
    this._engine = null;
    this._engineReady = null;
    this._caps = null;
    this._sid = 0;
    this._openGen = 0;
    this._stream = null;
    this._track = null;
    this._reader = null;
    this._vfcHandle = 0;
    this._running = false;
    this._busy = false;
    this._sentAt = 0;
    this._refusals = 0;
    this._seq = 0;
    this._dropSince = 0;
    this._status = null;
    this._file = null;
    this._message = null;
    this._diag = null;
    this._searchSince = 0;
    this._watchdog = 0;
    this._exportAsked = false;
    this._answeredSeq = null;
    this._shownSeq = null;
    this._armTimer = 0;
    this._questionAt = 0;
    this._deliveredAt = 0;
    this._deliveredTimer = 0;
    this._copiedTimer = 0;
    this._openedAt = -Infinity;
    this._pressedAt = Infinity; // dernier appui (souris, doigt, stylet) dans le panneau
    this._outdated = false;
    this._confirmDiscard = false;
    this._saving = null;
    this._saveGen = 0;
    this._picking = false;
    this._downloadAt = -Infinity;
    this._pendingRemoval = null;
    // Délais de l'enregistrement par le sélecteur (propriété d'instance : les contrôles les
    // raccourcissent).
    this._saveLimits = { graceMs: SAVE_GRACE_MS, stallMs: SAVE_STALL_MS };
    this._renderKey = null;
    this._liveText = null;
    this._lowRes = null;
    this._fixable = [];
    this._lock = new LockPolicy();
    const root = this.attachShadow({ mode: "open" });
    // Barre en haut : « Arrêter » garde sa place quel que soit le contenu du panneau (une question
    // qui paraît ne le déplace pas sous le doigt ni sous la souris).
    root.innerHTML = `<div class="root" part="root">
  <div class="bar" part="bar" hidden><span class="status"></span><button type="button" class="stop" data-act="stop"></button></div>
  <div class="stage" part="stage" hidden><video playsinline muted></video><div class="frame"></div><div class="aim"></div></div>
  <span class="sr" role="status" aria-live="polite"></span>
  <div class="panel" part="panel"></div>
  <details part="diagnostics"><summary></summary><p class="small note"></p><pre></pre><button type="button" class="secondary" data-act="copy"></button></details>
</div>`;
    applyStyle(root);
    this._root = root.querySelector(".root");
    this._stage = root.querySelector(".stage");
    this._video = root.querySelector("video");
    this._frame = root.querySelector(".frame");
    this._aim = root.querySelector(".aim");
    this._bar = root.querySelector(".bar");
    this._barText = root.querySelector(".bar .status");
    this._stopBtn = root.querySelector('[data-act="stop"]');
    this._live = root.querySelector(".sr");
    this._panel = root.querySelector(".panel");
    this._details = root.querySelector("details");
    this._pre = root.querySelector("pre");
    this._copyBtn = root.querySelector('[data-act="copy"]');
    // En capture sur le panneau : vu aussi quand le bouton visé est encore inactif.
    this._panel.addEventListener("pointerdown", (e) => { this._pressedAt = e.timeStamp; }, true);
    // Boutons permanents : créés une fois, jamais reconstruits.
    this._stopBtn.addEventListener("click", (e) => { if (this.#trusted(e, this._stopBtn)) this.#stopAll("button"); });
    this._copyBtn.addEventListener("click", () => this.#copyDiagnostics());
    this._details.addEventListener("toggle", () => this.#renderDiag());
    this._onVisibility = () => { if (document.visibilityState !== "visible") this.#stopAll("hidden"); };
    this._onPageHide = () => this.#stopAll("pagehide");
    this._video.addEventListener("loadedmetadata", () => this.#placeFrame());
    this._video.addEventListener("resize", () => this.#placeFrame());
    this._ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(() => this.#placeFrame()) : null;
  }

  get state() { return this._state; }

  /** Dernier fichier reçu et vérifié (`Blob`), ou null. */
  get file() { return this._file ? this._file.blob : null; }

  /** Relevés de la réception en cours ou de la dernière (copie, sans donnée du fichier). */
  get diagnostics() { return this._diag ? JSON.parse(JSON.stringify(this.#diagObject())) : null; }

  get _t() {
    const l = (this.getAttribute("lang") || document.documentElement.lang || navigator.language || "en").toLowerCase();
    return l.startsWith("fr") ? TEXTS.fr : TEXTS.en;
  }

  connectedCallback() {
    if (this._ro) this._ro.observe(this._stage);
    document.addEventListener("visibilitychange", this._onVisibility);
    window.addEventListener("pagehide", this._onPageHide);
    if (typeof WebAssembly !== "object" || typeof Worker === "undefined") {
      this._setState("unsupported");
    } else {
      this._setState("idle");
      this._ensureEngine().catch((e) => this.#fail("init", e));
    }
    this._render();
  }

  disconnectedCallback() {
    // Retiré : ouverture annulée, caméra libérée, moteur rendu, tout revient à l'état initial.
    this.#stopAll("removed", true);
    if (this._ro) this._ro.disconnect();
    document.removeEventListener("visibilitychange", this._onVisibility);
    window.removeEventListener("pagehide", this._onPageHide);
    this._closeSession();
    this._parkEngine();
    this.#dropFile();
    this._status = null;
    this._message = null;
    this._diag = null;
    this._confirmDiscard = false;
    this._setState("idle");
    this._render();
  }

  attributeChangedCallback() { this._render(); }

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
        if (m.t === "ready") { settled = true; this._caps = m; resolveReady(); return; }
        if (m.t === "error" && m.where === "init") {
          settled = true;
          moduleCache = null; // module inutilisable : jamais repris tel quel
          rejectReady(Object.assign(new Error(m.message), { outdated: m.outdated }));
          return;
        }
        this.#onEngine(m);
      };
      if (idleWorker) {
        const { worker, caps } = idleWorker;
        idleWorker = null;
        worker.onmessage = (e) => onMsg(e.data);
        worker.onmessageerror = () => this.#fail("worker", "message illisible");
        worker.onerror = (e) => { e.preventDefault(); this.#fail("worker", `Worker : ${e.message || "erreur"}`); };
        this._worker = worker;
        this._engine = { post: (m, tr) => worker.postMessage(m, tr || []), inWorker: true };
        this._caps = caps;
        return;
      }
      try {
        const worker = new Worker(import.meta.url, { type: "module", name: "vorqalux-receiver" });
        worker.onmessage = (e) => onMsg(e.data);
        worker.onmessageerror = () => this.#fail("worker", "message illisible");
        worker.onerror = (e) => {
          e.preventDefault();
          const msg = `Worker : ${e.message || "erreur de chargement"}`;
          if (!settled) { settled = true; rejectReady(new Error(msg)); } else this.#fail("worker", msg);
        };
        this._worker = worker;
        this._engine = { post: (m, tr) => worker.postMessage(m, tr || []), inWorker: true };
      } catch (e) {
        // Aucun repli sur le fil principal (même règle que <vorqalux-sender>) : le décodage y
        // figerait l'aperçu et les boutons. Script d'une autre origine ou Worker refusé : erreur.
        throw new Error(`Worker de module refusé (script de même origine exigé) : ${e && e.message ? e.message : e}`);
      }
      this._engine.post({ t: "init", module });
      await ready;
    })();
    this._engineReady.catch(() => { this._dropEngine(); });
    return this._engineReady;
  }

  _dropEngine() {
    if (this._worker) this._worker.terminate();
    this._worker = null;
    this._engine = null;
    this._engineReady = null;
  }

  /** Rend le Worker au réservoir (instance abandonnée), sinon l'arrête. */
  _parkEngine() {
    const w = this._worker;
    if (w && this._caps && !idleWorker && this._state !== "error") {
      w.postMessage({ t: "release" });
      w.onmessage = null;
      w.onerror = null;
      w.onmessageerror = null;
      idleWorker = { worker: w, caps: this._caps };
      this._worker = null;
    }
    this._dropEngine();
  }

  _maxBytes() {
    const max = this._caps ? this._caps.maxBytes : 0;
    const v = Number(this.getAttribute("max-size"));
    return Number.isFinite(v) && v >= 1 ? Math.min(v, max || v) : max;
  }

  _openSession() {
    this._closeSession();
    this._sid += 1;
    this._status = null;
    this.#dropFile();
    this._exportAsked = false;
    this._answeredSeq = null; // numéros de question propres à chaque session
    this._shownSeq = null;
    this._engine.post({ t: "open", sid: this._sid, maxBytes: this._maxBytes(), refused: [...pageRefused] });
  }

  _closeSession() {
    if (this._engine && this._sid) this._engine.post({ t: "close", sid: this._sid });
  }

  #onEngine(m) {
    if (m.sid !== undefined && m.sid !== this._sid) return; // session close : ignoré
    switch (m.t) {
      case "opened":
        this.#onStatus(m.status);
        break;
      case "done": {
        this._busy = false;
        const d = this._diag;
        if (d && !m.skipped) {
          if (m.refused) {
            d.refused += 1;
            d.lastRefusal = m.refused;
            this._refusals += 1;
            if (this._refusals >= MAX_REFUSALS && this._running) {
              this.#fail("frame", `images refusées par le module : ${m.refused}`);
              return;
            }
          } else {
            this._refusals = 0;
            d.processed += 1;
            this.#mark("firstDecoded");
            d.path = m.path;
            d.size = [m.w, m.h];
            d.memory = m.memory;
            d.totals.push(m.ms);
            d.copies.push(m.copyMs);
            m.timings.forEach((v, i) => d.stages[i].push(v));
            for (const a of [d.totals, d.copies, ...d.stages]) if (a.length > KEEP_TIMINGS) a.shift();
          }
        }
        if (m.status) this.#onStatus(m.status);
        break;
      }
      case "status":
        if (m.status) this.#onStatus(m.status);
        break;
      case "file": {
        if (this._diag) this._diag.check = { verified: m.check.verified, bytes: m.check.bytes };
        // Fichier remis différent du manifeste : jamais exposé (propriété `file` comprise).
        if (!m.check.verified) { this.#dropFile(); this.#fail("export", "SHA-256 du fichier remis différent du manifeste"); break; }
        this._file = { blob: m.blob, info: m.info, check: m.check, saved: false, delivered: deliveredView(m.delivered) };
        this.#mark("fileReady");
        this._emit("vorqalux-file", { name: m.info.name, safeName: m.info.safe_name, size: m.info.size,
          sha256: m.check.sha256, blob: m.blob });
        this._setState("received");
        this._render();
        break;
      }
      case "error":
        this.#fail(m.where, m.message, m.fatal);
        break;
      default:
        break;
    }
  }

  #onStatus(st) {
    // Image partie avant la réponse du visiteur : sa question est déjà réglée.
    if (st.phase === "question" && st.question && st.question.seq === this._answeredSeq) return;
    const prev = this._status;
    if (prev && prev.phase !== "complete" && prev.file && st.file && prev.file.manifest_id === st.file.manifest_id) st.floor = percentOf(prev);
    this._status = st;
    if (st.phase === "error") { this.#fail("receiver", st.error || "erreur du récepteur"); return; }
    if (st.phase === "complete") {
      // Fichier reçu : caméra libérée tout de suite, fichier demandé au Worker.
      if (this._running) this.#release("complete");
      if (!this._exportAsked) {
        this._exportAsked = true;
        if (this._diag) this._diag.completeMs = performance.now() - this._diag.t0;
        this.#mark("complete");
        this._setState("verifying");
        this._engine.post({ t: "export", sid: this._sid });
      }
      this._render();
      return;
    }
    if (!this._running) return;
    // Réglages de la caméra : figés quand l'écran est accroché, relâchés quand il est perdu.
    if (st.locked_recently) this.#mark("firstLock");
    if (st.phase === "question") this.#mark("question");
    if (st.phase === "receiving") this.#mark("receiving");
    const action = this._lock.update(performance.now(), !!st.locked_recently);
    if (action) this.#applyLocks(action);
    const phase = st.phase;
    if (phase !== this._state) {
      if (phase === "searching") this._searchSince = performance.now();
      this._setState(phase);
    }
    if (phase === "question" && st.question && st.question.seq !== this._shownSeq) {
      this._emit("vorqalux-question", { name: st.question.name, size: st.question.size });
    }
    if (phase === "receiving" && st.file) {
      const p = percentOf(st);
      if (!prev || percentOf(prev) !== p) {
        this._emit("vorqalux-progress", { percent: p, verifiedBytes: st.file.verified_bytes, size: st.file.size,
          symbolsUseful: st.file.symbols_useful, symbolsNeeded: st.file.symbols_needed });
      }
    }
    this._frame.classList.toggle("locked", !!st.locked_recently);
    this._render();
  }

  // ------------------------------------------------------------------- gestes du visiteur

  /**
   * Geste réel du visiteur : événement `click` approuvé (souris, toucher, ou touche Entrée ou
   * Espace sur le bouton), reçu par le bouton attendu, pendant une activation utilisateur quand
   * le navigateur l'expose (`navigator.userActivation`).
   */
  #trusted(ev, btn) {
    if (!ev || !ev.isTrusted || ev.type !== "click") return false;
    if (btn && ev.currentTarget !== btn) return false;
    const ua = typeof navigator !== "undefined" && navigator.userActivation;
    return !(ua && ua.isActive === false);
  }

  async #openCamera(ev, btn) {
    if (!this.#trusted(ev, btn)) return;
    if (this._running || this._state === "opening") return;
    const T = this._t;
    if (!window.isSecureContext || !navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
      this._message = { text: window.isSecureContext ? T.noCamera : T.insecure, err: true };
      this._setState("denied");
      this._render();
      return;
    }
    const allowed = document.permissionsPolicy || document.featurePolicy;
    if (allowed && allowed.allowsFeature && !allowed.allowsFeature("camera")) {
      this._message = { text: T.blocked, err: true };
      this._setState("denied");
      this._render();
      return;
    }
    const resuming = this._state === "stopped" && this._sid && this._status && this._status.phase !== "complete";
    const gen = ++this._openGen;
    this._message = null;
    this._setState("opening");
    this._render();
    try {
      await this._ensureEngine();
    } catch (e) {
      if (gen === this._openGen) this.#fail("init", e);
      return;
    }
    if (gen !== this._openGen) return; // ouverture annulée pendant l'attente
    const want = RESOLUTIONS[this.getAttribute("resolution") || "max"] || RESOLUTIONS.max;
    const constraints = { audio: false, video: { facingMode: { ideal: "environment" },
      width: { ideal: want[0] }, height: { ideal: want[1] }, frameRate: { ideal: 30 } } };
    let stream;
    try {
      stream = await navigator.mediaDevices.getUserMedia(constraints);
    } catch (e) {
      if (gen !== this._openGen) return;
      const n = e && e.name;
      this._message = {
        text: n === "NotAllowedError" || n === "SecurityError" ? T.denied
          : n === "NotFoundError" || n === "OverconstrainedError" ? T.noCamera : T.busy,
        err: true, detail: `${n || "Error"} : ${e && e.message ? e.message : e}`,
      };
      this._setState("denied");
      this._emit("vorqalux-error", { where: "camera", message: this._message.detail });
      this._render();
      return;
    }
    // Piste obtenue après un arrêt, un retrait ou un onglet masqué : éteinte aussitôt.
    if (gen !== this._openGen || !this.isConnected || this._state !== "opening" || document.visibilityState !== "visible") {
      stream.getTracks().forEach((t) => t.stop());
      if (gen === this._openGen && this._state === "opening") this.#cancelOpening("hidden");
      return;
    }
    this._stream = stream;
    this._track = stream.getVideoTracks()[0];
    this._track.addEventListener("ended", () => { if (this._running) this.#release("ended"); });
    if (!resuming) this._openSession();
    this.#startDiag(constraints, resuming);
    this._video.srcObject = stream;
    this._video.play().catch(() => {});
    this._stage.hidden = false;
    this._running = true;
    this._busy = false;
    this._refusals = 0;
    this._dropSince = 0;
    this._lock.reset();
    this._searchSince = performance.now();
    this._setState(resuming && this._status ? (this._status.phase === "receiving" ? "receiving" : "searching") : "searching");
    this.#startFrames();
    this.#probeCamera();
    clearInterval(this._watchdog);
    this._watchdog = setInterval(() => {
      if (this._running && this._busy && this._sentAt && performance.now() - this._sentAt > WATCHDOG_MS) {
        this.#fail("worker", `aucune réponse du Worker depuis ${WATCHDOG_MS / 1000} s`, true);
      }
    }, 1000);
    const s = publicSettings(this._track.getSettings ? this._track.getSettings() : {});
    this._diag.settings = s;
    this._diag.label = this._track.label;
    const side = Math.min(s.width || 0, s.height || 0);
    this._lowRes = side > 0 && side < LOW_RES ? [s.width, s.height] : null;
    this._emit("vorqalux-camera", { width: s.width, height: s.height, frameRate: s.frameRate,
      label: this._track.label, path: this._diag.pathWanted, lowResolution: !!this._lowRes });
    this._render();
    this.#placeFrame();
  }

  #cancelOpening(reason) {
    this._openGen += 1;
    this._message = reason === "hidden" || reason === "pagehide" ? { text: this._t.hiddenStopped } : { text: this._t.stopped };
    this._setState(reason === "removed" || reason === "reset" ? "idle" : "stopped");
    this._render();
  }

  /**
   * Arrêt demandé (bouton, API, onglet masqué, page quittée, retrait) : ouverture annulée ou
   * caméra libérée.
   */
  #stopAll(reason, silent) {
    if (this._state === "opening") { this.#cancelOpening(reason); return; }
    if (this._running) this.#release(reason, silent);
  }

  /** Capacités de la caméra relevées à l'ouverture ; rien n'est figé avant l'accroche. */
  #probeCamera() {
    const tr = this._track;
    const d = this._diag;
    let caps = {};
    try { caps = (tr.getCapabilities && tr.getCapabilities()) || {}; } catch { /* absent */ }
    d.capabilities = Object.fromEntries(Object.entries(caps).filter(([k]) => /mode|exposure|focus|white|colorTemp|iso|zoom|frameRate|width|height/i.test(k)));
    const fixable = ["focusMode", "exposureMode", "whiteBalanceMode"]
      .filter((m) => Array.isArray(caps[m]) && (caps[m].includes("manual") || caps[m].includes("single-shot")));
    this._fixable = fixable;
    d.locks = fixable.length
      ? { policy: "figés à l'accroche de l'écran (1 s), relâchés à sa perte (3 s), comme l'application", modes: fixable, events: [] }
      : { policy: "le navigateur ne propose aucun réglage à figer : rien n'est figé", modes: [], events: [] };
  }

  /** Fige (`lock`) ou relâche (`release`) les réglages que le navigateur sait régler. */
  async #applyLocks(action) {
    const tr = this._track;
    const d = this._diag;
    if (!tr || !tr.applyConstraints || !this._fixable.length) return;
    let caps = {};
    try { caps = tr.getCapabilities() || {}; } catch { /* absent */ }
    const cur = tr.getSettings ? tr.getSettings() : {};
    const value = { focusMode: "focusDistance", exposureMode: "exposureTime", whiteBalanceMode: "colorTemperature" };
    for (const mode of this._fixable) {
      const modes = caps[mode] || [];
      let c = null;
      if (action === "lock") {
        if (modes.includes("manual") && cur[value[mode]] !== undefined) c = { [mode]: "manual", [value[mode]]: cur[value[mode]] };
        else if (modes.includes("single-shot")) c = { [mode]: "single-shot" };
      } else if (modes.includes("continuous")) {
        c = { [mode]: "continuous" };
      }
      if (!c) continue;
      try {
        await tr.applyConstraints({ advanced: [c] });
        d.locks.events.push(`${action} ${JSON.stringify(c)} accepté (lu : ${tr.getSettings()[mode]})`);
      } catch (e) {
        d.locks.events.push(`${action} ${JSON.stringify(c)} refusé : ${e && e.name}`);
      }
      if (d.locks.events.length > 40) d.locks.events.shift();
    }
  }

  #startFrames() {
    const want = this.getAttribute("frame-path") || "auto";
    const proc = typeof MediaStreamTrackProcessor !== "undefined" && typeof VideoFrame !== "undefined";
    const vfc = !!this._video.requestVideoFrameCallback;
    const offscreen = !!(this._caps && this._caps.offscreen) && typeof createImageBitmap === "function";
    let path = want;
    if (!["processor", "callback", "canvas", "animation"].includes(path)) path = "auto";
    if (path === "auto") path = proc ? "processor" : vfc ? (offscreen ? "callback" : "canvas") : "animation";
    if (path === "processor" && !proc) path = vfc ? "callback" : "animation";
    if ((path === "callback" || path === "canvas") && !vfc) path = "animation";
    if (path === "callback" && !offscreen) path = "canvas";
    this._path = path;
    this._diag.pathWanted = {
      processor: "MediaStreamTrackProcessor", callback: "requestVideoFrameCallback + ImageBitmap (Worker)",
      canvas: "requestVideoFrameCallback + canvas (fil principal)", animation: "requestAnimationFrame + canvas (fil principal)",
    }[path];
    if (path === "processor") this.#readProcessor();
    else if (path === "animation") this._vfcHandle = requestAnimationFrame(() => this.#onAnimationFrame());
    else this._vfcHandle = this._video.requestVideoFrameCallback((n, meta) => this.#onVideoFrame(meta));
  }

  async #readProcessor() {
    let reader;
    try {
      const p = new MediaStreamTrackProcessor({ track: this._track, maxBufferSize: 2 });
      reader = p.readable.getReader();
    } catch (e) {
      this._path = "callback";
      this._diag.pathWanted = `requestVideoFrameCallback (processeur refusé : ${e && e.name})`;
      this._vfcHandle = this._video.requestVideoFrameCallback((n, meta) => this.#onVideoFrame(meta));
      return;
    }
    this._reader = reader;
    const d = this._diag;
    d.timestamps = "capture (VideoFrame.timestamp)";
    let lastTs = null;
    let base = null;
    for (;;) {
      let r;
      try { r = await reader.read(); } catch { break; }
      if (r.done || !this._running || this._reader !== reader) { if (r.value) r.value.close(); break; }
      const vf = r.value;
      d.received += 1;
      const cam = vf.timestamp / 1000; // µs → ms, horloge de capture de la caméra
      if (base === null) base = performance.now() - cam; // continuité d'un flux à l'autre
      const iv = this.#frameInterval();
      if (lastTs !== null && iv) {
        const lost = Math.max(0, Math.round((cam - lastTs) / iv) - 1);
        d.lostEstimate += lost;
        this._dropSince += lost; // pertes de la caméra transmises au module
      }
      lastTs = cam;
      this.#offer({ kind: "videoframe", frame: vf, ts: cam + base }, [vf], () => vf.close());
    }
  }

  #onVideoFrame(meta) {
    if (!this._running) return;
    this._vfcHandle = this._video.requestVideoFrameCallback((n, m) => this.#onVideoFrame(m));
    const d = this._diag;
    d.received += 1;
    if (d.lastPresented !== null && meta.presentedFrames) {
      const lost = Math.max(0, meta.presentedFrames - d.lastPresented - 1);
      d.lostEstimate += lost;
      this._dropSince += lost;
    }
    d.lastPresented = meta.presentedFrames || null;
    let ts;
    if (typeof meta.captureTime === "number") {
      ts = meta.captureTime;
      d.timestamps = "capture (captureTime)";
    } else {
      if (this._mediaBase == null) this._mediaBase = performance.now() - meta.mediaTime * 1000;
      ts = meta.mediaTime * 1000 + this._mediaBase;
      d.timestamps = "média (mediaTime ; pas d'heure de capture sur ce navigateur)";
    }
    this.#grab(ts);
  }

  #onAnimationFrame() {
    if (!this._running) return;
    this._vfcHandle = requestAnimationFrame(() => this.#onAnimationFrame());
    const t = this._video.currentTime;
    if (t === this._lastVideoTime) return;
    this._lastVideoTime = t;
    this._diag.received += 1;
    this._diag.timestamps = "arrivée (aucun horodatage de capture sur ce chemin)";
    this.#grab(performance.now());
  }

  /** Image de l'élément vidéo : ImageBitmap dessinée dans le Worker, ou RGBA lue ici. */
  #grab(ts) {
    if (this._busy) { this.#skip(); return; }
    const v = this._video;
    if (!v.videoWidth || !v.videoHeight) return;
    if (this._path === "callback") {
      this._busy = true;
      this._sentAt = performance.now();
      createImageBitmap(v).then((bmp) => {
        this._busy = false;
        if (!this._running) { bmp.close(); return; }
        this.#offer({ kind: "bitmap", frame: bmp, ts }, [bmp], () => bmp.close());
      }).catch(() => { this._busy = false; });
      return;
    }
    if (!this._grabCanvas) this._grabCanvas = document.createElement("canvas");
    const c = this._grabCanvas;
    if (c.width !== v.videoWidth || c.height !== v.videoHeight) { c.width = v.videoWidth; c.height = v.videoHeight; this._grabCtx = null; }
    if (!this._grabCtx) this._grabCtx = c.getContext("2d", { willReadFrequently: true, alpha: false });
    this._grabCtx.drawImage(v, 0, 0);
    const img = this._grabCtx.getImageData(0, 0, c.width, c.height);
    this.#offer({ kind: "rgba", buffer: img.data.buffer, w: c.width, h: c.height, ts }, [img.data.buffer], () => {});
  }

  /** Passe l'image au moteur s'il est libre ; sinon la saute (jamais de file). */
  #offer(m, transfer, discard) {
    if (!this._running || this._busy || !this._engine) { discard(); this.#skip(); return; }
    this._busy = true;
    this._sentAt = performance.now();
    this._seq += 1;
    m.t = "frame";
    m.sid = this._sid;
    m.seq = this._seq;
    m.dropped = this._dropSince;
    this._dropSince = 0;
    this._diag.sent += 1;
    this._engine.post(m, transfer);
  }

  #skip() {
    this._diag.skipped += 1;
    this._dropSince += 1;
  }

  #frameInterval() {
    const s = this._track && this._track.getSettings ? this._track.getSettings() : {};
    return s.frameRate ? 1000 / s.frameRate : null;
  }

  /** Libère la caméra (la session de décodage est gardée, sauf retrait de l'élément). */
  #release(reason, silent) {
    const wasRunning = this._running;
    this._running = false;
    clearInterval(this._watchdog);
    if (this._reader) { this._reader.cancel().catch(() => {}); this._reader = null; }
    if (this._vfcHandle) {
      if (this._video.cancelVideoFrameCallback) this._video.cancelVideoFrameCallback(this._vfcHandle);
      cancelAnimationFrame(this._vfcHandle);
      this._vfcHandle = 0;
    }
    if (this._stream) this._stream.getTracks().forEach((t) => t.stop());
    this._stream = null;
    this._track = null;
    this._mediaBase = null;
    this._video.srcObject = null;
    this._stage.hidden = true;
    this._busy = false;
    if (this._diag) {
      const d = this._diag;
      d.stopReason = reason;
      d.stoppedMs = performance.now() - d.t0;
      if (d.runSince != null) { d.runMs += performance.now() - d.runSince; d.runSince = null; }
    }
    if (!wasRunning || silent || reason === "complete") return;
    if (this._state !== "error") {
      this._message = reason === "hidden" || reason === "pagehide" ? { text: this._t.hiddenStopped } : { text: this._t.stopped };
      this._setState("stopped");
      this._render();
    }
  }

  // ------------------------------------------------------------------- API

  /** Arrête la caméra, ou annule son ouverture (la partie déjà reçue est gardée). */
  stop() { this.#stopAll("api"); }

  /**
   * Oublie la session et le fichier, revient à l'état initial (caméra libérée). Les refus du
   * visiteur restent gardés tant que la page reste ouverte.
   */
  reset() {
    this.#stopAll("reset", true);
    this._openGen += 1;
    this._closeSession();
    this._sid += 1;
    this._status = null;
    this.#dropFile();
    this._message = null;
    this._confirmDiscard = false;
    this._setState("idle");
    this._render();
  }

  // ------------------------------------------------------------------- réponses du visiteur

  #answer(ev, btn, accept) {
    if (!this.#armedGesture(ev, btn, this._questionAt)) return;
    const seq = Number(btn.dataset.seq);
    const q = this._status && this._status.question;
    // La réponse ne vaut que pour la question affichée par ce bouton.
    if (this._state !== "question" || !q || q.seq !== seq || this._shownSeq !== seq) return;
    this._answeredSeq = seq;
    if (accept) this.#mark("accept");
    this._engine.post({ t: "answer", sid: this._sid, seq, accept });
    if (!accept) {
      if (pageRefused.size >= MAX_PAGE_REFUSED) pageRefused.delete(pageRefused.values().next().value);
      pageRefused.add(q.manifest_id);
      this._message = { text: this._t.refused };
    }
    this._status = { ...this._status, phase: accept ? "receiving" : "searching", question: null };
    this._setState(accept ? "receiving" : "searching");
    this._render();
  }

  /**
   * « Enregistrer ». Voie (`saveWay`) : sélecteur ou téléchargement.
   *
   * Sélecteur : état « enregistrement en cours » du retour du sélecteur à la fin de la relecture ;
   * réussite annoncée seulement après `close()` ET la copie relue égale (SHA-256). Tout échec
   * (exception, copie différente, page masquée, quittée ou gelée et enregistrement non abouti
   * SAVE_GRACE_MS après le retour, enregistrement non abouti après SAVE_STALL_MS) garde le
   * fichier reçu, rend « Enregistrer » et tente de retirer le fichier laissé vide. Un
   * enregistrement qui aboutit après l'échec déclaré est relu, et annoncé s'il est égal.
   *
   * Téléchargement : confié au navigateur, qui le mène même si la page passe en arrière-plan ;
   * la page ne sait pas s'il aboutit et le dit.
   *
   * Un geste pendant le sélecteur ou l'enregistrement, ou dans la seconde qui suit un
   * téléchargement demandé (double clic), est ignoré.
   */
  async #save(ev, btn) {
    if (!this.#trusted(ev, btn) || !this._file || this._saving || this._picking) return;
    if (performance.now() - this._downloadAt < SAVE_REPEAT_MS) return;
    const T = this._t;
    const f = this._file;
    const name = f.info.safe_name || "vorqalux.bin";
    const caps = saveCapabilities();
    const rec = { way: saveWay(this.getAttribute("save"), caps), caps, result: null, interrupted: false, ms: null };
    let handle = null;
    if (rec.way === "picker") {
      const tp = performance.now();
      this._picking = true; // posé avant toute attente : un second clic est ignoré
      try {
        handle = await window.showSaveFilePicker({ suggestedName: name });
      } catch (e) {
        rec.pickerError = e && e.name ? e.name : "Error";
        if (rec.pickerError !== "AbortError") rec.way = "download"; // sélecteur refusé (cadre, réglage) : téléchargement
      } finally {
        this._picking = false;
      }
      rec.pickerMs = Math.round(performance.now() - tp);
      if (this._file !== f) { // fichier oublié pendant le sélecteur
        if (handle) this.#trackRemoval(removeIfEmpty(handle));
        return;
      }
      if (!handle && rec.way === "picker") { // sélecteur fermé par le visiteur
        rec.result = "cancelled";
        this.#noteSave(rec);
        return;
      }
    }
    if (!handle) {
      if (!f.url) f.url = URL.createObjectURL(f.blob); // rendue quand le fichier est oublié
      const a = document.createElement("a");
      a.href = f.url;
      a.download = name;
      a.rel = "noopener";
      a.hidden = true;
      this.shadowRoot.append(a);
      a.click();
      a.remove();
      this._downloadAt = performance.now();
      f.saved = "download";
      rec.result = "requested";
      this.#noteSave(rec);
      this._message = { text: T.saveRequested };
      this._confirmDiscard = false;
      this._render();
      return;
    }

    const gen = ++this._saveGen;
    const t0 = performance.now();
    const saving = { interrupted: false, writer: null, timer: 0, graceArmed: false, done: false, ending: null, off: null };
    const arm = (ms) => {
      clearTimeout(saving.timer);
      saving.timer = setTimeout(() => { saving.ending = finish(false, "délai dépassé", false); }, ms);
    };
    // Page masquée, quittée ou gelée avant la fin : l'enregistrement peut ne pas aboutir (page
    // gelée). Au retour, encore en cours après graceMs : échec déclaré.
    const onHide = () => { saving.interrupted = true; };
    const onVis = () => {
      if (document.visibilityState !== "visible") { onHide(); return; }
      if (saving.interrupted && !saving.graceArmed) { saving.graceArmed = true; arm(this._saveLimits.graceMs); }
    };
    saving.off = () => {
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("pagehide", onHide);
      document.removeEventListener("freeze", onHide);
    };
    document.addEventListener("visibilitychange", onVis);
    window.addEventListener("pagehide", onHide);
    document.addEventListener("freeze", onHide);
    arm(this._saveLimits.stallMs);
    this._saving = saving;
    this._message = null;
    this._confirmDiscard = false;
    this._render();

    /** Relit la copie : [égale, taille]. */
    const readBack = async () => {
      const copy = await handle.getFile();
      return [copy.size === f.blob.size && (await sha256Hex(copy)) === f.check.sha256, copy.size];
    };
    const finish = async (ok, err, mismatch) => {
      if (saving.done) return;
      saving.done = true;
      clearTimeout(saving.timer);
      saving.off();
      // Abandon demandé sans l'attendre : derrière un close() en cours, abort() attend sa fin.
      if (!ok && saving.writer) saving.writer.abort().catch(() => {});
      const empty = ok ? null : await within(this.#trackRemoval(removeIfEmpty(handle)), 3000, "unknown");
      if (gen !== this._saveGen || this._file !== f) return; // fichier oublié entre-temps
      this._saving = null;
      rec.interrupted = saving.interrupted;
      rec.ms = Math.round(performance.now() - t0);
      rec.result = ok ? "saved" : mismatch ? "mismatch" : err === "délai dépassé" ? "timeout" : "failed";
      if (empty) rec.emptyFile = empty;
      if (err) rec.error = String(err && err.name ? err.name : err);
      this.#noteSave(rec);
      if (ok) {
        f.saved = "picker";
        this._message = { text: T.saved, ok: true };
      } else {
        f.saved = f.saved === "download" ? "download" : false; // un téléchargement demandé reste demandé
        // Copie différente et non vide (donc gardée) : ne pas l'employer.
        let text = mismatch && empty === "not-empty" ? T.savedBad : saving.interrupted ? T.saveInterrupted : T.saveFailed;
        if (empty === "kept-empty" || empty === "unknown") text += ` ${T.emptyLeft}`;
        this._message = { text, err: true };
      }
      this._render();
    };
    /** Enregistrement abouti après l'échec déclaré : relu, annoncé s'il est égal. */
    const late = (same) => {
      if (gen !== this._saveGen || this._file !== f || this._saving || f.saved === "picker") return;
      this.#noteSave({ way: "picker", result: same ? "saved-late" : "mismatch-late", ms: Math.round(performance.now() - t0) });
      this._message = same ? { text: T.saved, ok: true } : { text: T.savedBad, err: true };
      if (same) f.saved = "picker";
      this._render();
    };
    try {
      // Retrait d'un fichier vide encore pendant (essai précédent, peut-être le même fichier) :
      // attendu avant d'écrire, sinon il pourrait effacer la copie de cet essai après sa relecture.
      while (this._pendingRemoval) await this._pendingRemoval;
      saving.writer = await handle.createWritable();
      await saving.writer.write(f.blob);
      await saving.writer.close();
      saving.writer = null;
      const [same, size] = await readBack();
      if (saving.done) { // échec déjà déclaré (délai) : annonce de l'échec achevée d'abord
        await saving.ending;
        if (same || size > 0) late(same);
        return;
      }
      await finish(same, null, !same);
    } catch (e) {
      await finish(false, e, false);
    }
  }

  /**
   * Retrait d'un fichier vide en cours : gardé jusqu'à sa fin (au-delà de l'attente bornée de
   * l'annonce), pour qu'un nouvel essai l'attende avant d'écrire. Rend la promesse.
   */
  #trackRemoval(p) {
    const t = p.finally(() => { if (this._pendingRemoval === t) this._pendingRemoval = null; });
    this._pendingRemoval = t;
    return t;
  }

  /** Enregistrement noté au diagnostic (voie, résultat, durées ; ni nom ni contenu). */
  #noteSave(rec) {
    if (!this._diag) return;
    this._diag.saves = (this._diag.saves || []).concat([{ ...rec }]).slice(-8);
  }

  /** Oublie le fichier reçu : enregistrement en cours abandonné, adresse du téléchargement rendue. */
  #dropFile() {
    // Adresse du téléchargement rendue 60 s après l'oubli : un navigateur peut lire le fichier
    // après le clic (Firefox, Safari).
    if (this._file && this._file.url) { const url = this._file.url; setTimeout(() => URL.revokeObjectURL(url), BLOB_KEEP_MS); }
    this._file = null;
    this._saveGen += 1;
    if (this._saving) {
      clearTimeout(this._saving.timer);
      this._saving.off();
    }
    this._saving = null;
    this._picking = false;
    this._downloadAt = -Infinity;
  }

  /**
   * Geste valable sur un bouton paru à l'instant `since` (question, texte ou lien reçu) : vrai clic,
   * bouton armé, et appui commencé après le délai d'inactivité (comme sous Windows). Un clic du clavier
   * (`detail` nul) n'a pas d'appui : un bouton inactif ne prend pas le focus.
   */
  #armedGesture(ev, btn, since) {
    if (!this.#trusted(ev, btn) || btn.disabled) return false;
    if (ev.detail !== 0 && this._pressedAt < since + ARM_MS) {
      this._pressedAt = Infinity; // appui jugé une fois : ne compte pas pour le geste suivant
      return false;
    }
    return true;
  }

  /** « Copier » (texte reçu entier, tel quel) ou « Copier l'adresse », sur un clic seulement. */
  async #copyReceived(ev, btn) {
    if (!this.#armedGesture(ev, btn, this._deliveredAt)) return;
    const T = this._t;
    const d = this._file && this._file.delivered;
    if (!d) return;
    const value = d.kind === "link" ? d.url : d.text;
    const label = d.kind === "link" ? T.copyAddress : T.copyText;
    let ok = false;
    try {
      // U+0000 : des presse-papiers coupent le texte là ; copie refusée et dite, comme sous Windows.
      if (!value.includes("\0")) { await navigator.clipboard.writeText(value); ok = true; }
    } catch { /* presse-papiers absent ou refusé */ }
    if (!btn.isConnected) return; // panneau reconstruit entre-temps
    clearTimeout(this._copiedTimer);
    btn.classList.toggle("done", ok);
    btn.textContent = ok ? T.copyDone : label;
    this.#deliveredProblem(ok ? "" : T.copyFailed);
    if (!ok) return;
    this._live.textContent = T.copyDone;
    this._copiedTimer = setTimeout(() => { btn.classList.remove("done"); btn.textContent = label; }, COPIED_MS);
  }

  /**
   * « Ouvrir le lien », sur un vrai clic du bouton (souris, toucher, Entrée, Espace). Aucun élément de
   * la page ne porte l'adresse avant ce clic : un lien posé d'avance ferait contacter le site par le
   * navigateur dès l'appui, avant le clic. Le lien est créé ici, suivi, puis retiré. Rien ne s'ouvre si
   * l'adresse ou le site affichés ne sont plus ceux de la réponse du cœur, ou si `openable` refuse.
   * Ce que le navigateur fait ensuite (onglet bloqué) est invisible à la page.
   */
  #openLink(ev, btn) {
    if (!this.#armedGesture(ev, btn, this._deliveredAt)) return;
    const now = performance.now();
    if (now - this._openedAt < OPEN_REPEAT_MS) return;
    const d = this._file && this._file.delivered;
    const url = this._panel.querySelector(".delivered .url");
    const host = this._panel.querySelector(".delivered .host");
    if (!d || d.kind !== "link" || !url || !host || url.textContent !== d.url || host.textContent !== d.host || !openable(d)) {
      this.#deliveredProblem(this._t.linkFailed);
      return;
    }
    this._openedAt = now;
    this.#deliveredProblem("");
    const a = document.createElement("a");
    a.href = d.url;
    a.target = "_blank";
    a.rel = "noopener noreferrer";
    a.hidden = true;
    this.shadowRoot.append(a);
    a.click();
    a.remove();
  }

  /** Échec du dernier geste sur le texte ou le lien reçu (vide : retiré), sans reconstruire le panneau. */
  #deliveredProblem(text) {
    const p = this._panel.querySelector(".delivered .problem");
    if (!p) return;
    p.textContent = text;
    p.hidden = !text;
    if (text) this._live.textContent = text;
  }

  #another(ev, btn, confirmed) {
    if (!this.#trusted(ev, btn)) return;
    if (this._state === "received" && this._file && this._file.saved !== "picker" && !confirmed) {
      // Fichier reçu sans copie relue : demander avant de le perdre (doucement si un téléchargement
      // a été demandé : la page ne sait pas s'il a abouti).
      this._confirmDiscard = true;
      this._render();
      return;
    }
    this._confirmDiscard = false;
    this._closeSession();
    this._sid += 1;
    this._status = null;
    this.#dropFile();
    this._message = null;
    this.#openCamera(ev, btn);
  }

  #retry(ev, btn) {
    if (!this.#trusted(ev, btn)) return;
    this.reset();
    this.#openCamera(ev, btn);
  }

  /**
   * « Recharger la page ». Ce script est d'abord redemandé au serveur, en entier : gardé en cache, il
   * reviendrait tel quel et la page tournerait en rond. Hors ligne ou sans réponse : rechargement simple.
   */
  async #reload(ev, btn) {
    if (!this.#trusted(ev, btn) || btn.disabled) return;
    btn.disabled = true;
    await within(fetch(import.meta.url, { cache: "reload" }).then((r) => r.arrayBuffer()).catch(() => {}), RELOAD_WAIT_MS);
    location.reload();
  }

  // ------------------------------------------------------------------- états

  #fail(where, err, fatal) {
    const message = String(err && err.message ? err.message : err);
    if (this._state === "opening") this._openGen += 1;
    if (this._running) this.#release("error", true);
    if (where === "init" || where === "worker" || fatal) this._dropEngine();
    // Script et module de versions différentes : réessayer ne peut rien y faire, recharger oui.
    this._outdated = !!(err && err.outdated);
    this._message = { text: this._outdated ? this._t.outdated : this._t.failed, err: true, detail: `${where} : ${message}` };
    if (this._diag) this._diag.error = `${where} : ${message}`;
    this._setState("error");
    this._emit("vorqalux-error", { where, message });
    this._render();
  }

  _setState(s) {
    if (s === this._state && this.getAttribute("data-state") === s) return;
    this._state = s;
    this.setAttribute("data-state", s);
    this._emit("vorqalux-state", { state: s });
  }

  _emit(type, detail) { this.dispatchEvent(new CustomEvent(type, { detail, bubbles: true, composed: true })); }

  #placeFrame() {
    const r = containRect(this._video.videoWidth, this._video.videoHeight, this._stage.clientWidth, this._stage.clientHeight);
    if (!r) { this._frame.hidden = true; return; }
    // Cadre posé sur l'image de la caméra elle-même, en retrait de 5 % (comme l'application) :
    // tout ce qui est dans le cadre est vu par le récepteur.
    const inset = Math.min(r[2], r[3]) * 0.05;
    this._frame.hidden = false;
    this._frame.style.left = `${r[0] + inset}px`;
    this._frame.style.top = `${r[1] + inset}px`;
    this._frame.style.width = `${r[2] - 2 * inset}px`;
    this._frame.style.height = `${r[3] - 2 * inset}px`;
  }

  // ------------------------------------------------------------------- diagnostic

  #startDiag(constraints, resuming) {
    if (resuming && this._diag) {
      this._diag.resumes += 1;
      this._diag.runSince = performance.now();
      return;
    }
    this._diag = {
      t0: performance.now(), startedAt: new Date().toISOString(), constraints, pathWanted: null, timestamps: null,
      received: 0, sent: 0, processed: 0, skipped: 0, refused: 0, lostEstimate: 0, lastPresented: null,
      totals: [], copies: [], stages: STAGES.map(() => []), locks: {}, capabilities: null,
      path: null, size: null, memory: null, completeMs: null, stoppedMs: null,
      stopReason: null, check: null, error: null, resumes: 0, lastRefusal: null, settings: null, label: null,
      marks: {}, runMs: 0, runSince: performance.now(), saves: [],
    };
  }

  /** Premier passage d'une étape (ms depuis l'ouverture de la caméra), pour le diagnostic. */
  #mark(name) {
    const d = this._diag;
    if (d && d.marks[name] == null) d.marks[name] = Math.round(performance.now() - d.t0);
  }

  #diagObject() {
    const d = this._diag;
    const tr = this._track;
    const st = this._status;
    const q = (v) => ({ median: r1(quantile(v, 0.5)), p95: r1(quantile(v, 0.95)), max: r1(v.length ? Math.max(...v) : null) });
    const runS = (d.runMs + (d.runSince != null ? performance.now() - d.runSince : 0)) / 1000;
    const file = st && st.file ? { size: st.file.size, chunks: st.file.chunks, verifiedBytes: st.file.verified_bytes,
      symbolsUseful: st.file.symbols_useful, symbolsNeeded: st.file.symbols_needed } : null;
    return {
      component: "vorqalux-receiver", abi: ABI, userAgent: navigator.userAgent, secureContext: window.isSecureContext,
      worker: this._engine ? this._engine.inWorker : null, startedAt: d.startedAt,
      camera: {
        label: tr ? tr.label : d.label, requested: d.constraints && d.constraints.video,
        settings: publicSettings(tr && tr.getSettings ? tr.getSettings() : d.settings), capabilities: d.capabilities,
        locks: d.locks, lowResolution: this._lowRes,
      },
      frames: {
        path: d.pathWanted, conversion: d.path, timestamps: d.timestamps, size: d.size, received: d.received, sent: d.sent,
        processed: d.processed, skipped: d.skipped, refused: d.refused, lostBeforeReceptionEstimate: d.lostEstimate,
        lastRefusal: d.lastRefusal,
      },
      decodeMs: { total: q(d.totals), copy: q(d.copies), stages: Object.fromEntries(STAGES.map((n, i) => [n, q(d.stages[i])])) },
      durationS: r1((performance.now() - d.t0) / 1000), completeS: d.completeMs == null ? null : r1(d.completeMs / 1000),
      // Étapes (ms depuis l'ouverture de la caméra) et cadences sur le temps caméra allumée.
      timelineMs: { ...d.marks },
      rates: { cameraOnS: r1(runS), receivedPerS: runS > 0 ? r1(d.received / runS) : null,
        decodedPerS: runS > 0 ? r1(d.processed / runS) : null },
      saves: d.saves,
      stopReason: d.stopReason, resumes: d.resumes, moduleMemoryMiB: d.memory == null ? null : r1(d.memory / 1048576),
      receiver: st ? { phase: st.phase, frames: st.frames, states: st.states, transport: st.transport, file,
        complete: !!st.final, storageBytes: st.storage_bytes, maxFile: st.max_file, error: st.error } : null,
      check: d.check, error: d.error,
    };
  }

  #renderDiag() {
    const T = this._t;
    this._details.querySelector("summary").textContent = T.diag;
    this._details.querySelector(".note").textContent = T.diagNote;
    this._copyBtn.textContent = T.copy;
    if (!this._details.open) return;
    this._pre.textContent = this._diag ? JSON.stringify(this.#diagObject(), null, 1) : "-";
  }

  async #copyDiagnostics() {
    const text = this._diag ? JSON.stringify(this.#diagObject(), null, 1) : "";
    this._pre.textContent = text || "-";
    try {
      await navigator.clipboard.writeText(text);
      this._copyBtn.textContent = this._t.copied;
    } catch {
      // Sans presse-papiers (page non sûre, refus) : texte sélectionné pour une copie à la main.
      const sel = window.getSelection && window.getSelection();
      if (sel) {
        const range = document.createRange();
        range.selectNodeContents(this._pre);
        sel.removeAllRanges();
        sel.addRange(range);
      }
      this._copyBtn.textContent = this._t.selected;
    }
  }

  // ------------------------------------------------------------------- affichage

  /**
   * Affichage. Le panneau n'est reconstruit que si sa structure change (état, langue, question,
   * message, fichier, avertissement) ; sinon seules les valeurs sont mises à jour en place
   * (texte de la barre, pourcentage, conseil) : boutons et focus restent. La région vivante,
   * séparée, n'annonce que les changements.
   */
  _render() {
    const T = this._t;
    const s = this._state;
    const st = this._status;
    const lang = T === TEXTS.fr ? "fr" : "en";
    if (this._root.lang !== lang) this._root.lang = lang;
    this._video.setAttribute("aria-label", T.videoLabel);
    this._aim.textContent = T.aim;
    this._aim.hidden = !(s === "searching" || s === "receiving" || s === "too_big");
    const live = LIVE_STATES.has(s);
    this._bar.hidden = !live;
    this._stopBtn.textContent = T.stop;
    this._stopBtn.hidden = !(live && s !== "verifying");
    const q = s === "question" && st ? st.question : null;
    const tb = s === "too_big" && st ? st.too_big : null;
    const key = [s, lang, q ? q.seq : "", tb ? tb.manifest_id : "", this._message ? this._message.text : "",
      this._file ? String(this._file.saved) : "", !!this._saving, this._confirmDiscard, this._lowRes ? this._lowRes.join("x") : "",
      s === "receiving" && st && st.file ? st.file.manifest_id : ""].join("|");
    if (key !== this._renderKey) {
      this._renderKey = key;
      this.#build(T, s, st, q, tb);
    }
    this.#refresh(T, s, st);
    this.#renderDiag();
  }

  /** Valeurs mises à jour en place. */
  #refresh(T, s, st) {
    const locked = !!(st && st.locked_recently);
    const bar = {
      opening: T.opening, searching: locked ? T.found : T.searching, question: T.askTitle,
      too_big: T.searching, receiving: T.receiving, verifying: T.verifying,
    }[s] || "";
    if (this._barText.textContent !== bar) this._barText.textContent = bar;
    // Région vivante : une annonce par changement (état, « Écran trouvé », message).
    const m = this._message ? this._message.text : "";
    const d = this._file && this._file.delivered;
    const received = this._saving ? T.savingTitle : m || (d ? (d.kind === "link" ? T.linkTitle : T.textTitle) : T.received);
    const announce = { received, stopped: m, denied: m, error: m || T.failed }[s] || bar;
    if (announce && announce !== this._liveText) {
      this._liveText = announce;
      this._live.textContent = announce;
    }
    const hint = this._panel.querySelector(".hint");
    if (hint) {
      const show = s === "searching" && !locked && performance.now() - this._searchSince > SEARCH_HINT_MS;
      if (hint.hidden === show) hint.hidden = !show;
    }
    const progress = this._panel.querySelector("progress");
    if (progress && st) {
      const p = percentOf(st);
      if (Number(progress.value) !== p) progress.value = p;
      const pct = this._panel.querySelector(".pct");
      const t = T.percent(p);
      if (pct && pct.textContent !== t) pct.textContent = t;
    }
  }

  /** Construction du panneau pour un état (boutons liés une fois). */
  #build(T, s, st, q, tb) {
    const size = (n) => fmtSize(n, T.sizeUnit);
    const m = this._message;
    const msg = m
      ? `<p class="${m.err ? "err" : m.ok ? "ok" : ""}">${esc(m.text)}</p>${m.detail ? `<p class="small">${esc(m.detail)}</p>` : ""}`
      : "";
    const low = this._lowRes ? `<p class="err">${esc(T.lowRes(this._lowRes[0], this._lowRes[1]))}</p>` : "";
    let h = "";
    switch (s) {
      case "idle":
        h = `<h2>${esc(T.title)}</h2><p>${esc(T.intro)}</p><div class="actions"><button type="button" data-act="open">${esc(T.open)}</button></div>`;
        break;
      case "searching":
        // Un seul avertissement : la faible résolution (qui dit déjà de se rapprocher) remplace
        // le conseil « Toujours rien ? ».
        h = `${msg}${low || `<p class="small hint" hidden>${esc(T.hint)}</p>`}`;
        break;
      case "question":
        if (!q) break;
        h = `<h2>${esc(T.askTitle)}</h2><p><bdi>${esc(q.name)}</bdi>, ${esc(size(q.size))}</p>`
          + `<div class="actions"><button type="button" data-act="accept" data-seq="${q.seq}" disabled>${esc(T.accept)}</button>`
          + `<button type="button" class="secondary" data-act="refuse" data-seq="${q.seq}" disabled>${esc(T.refuse)}</button></div>`;
        break;
      case "too_big":
        h = tb ? `<p class="err"><bdi>${esc(tb.name)}</bdi> ${esc(T.tooBig(size(tb.size), size(tb.max)))}</p>` : "";
        break;
      case "receiving": {
        const f = st && st.file;
        h = `${f ? `<p><bdi>${esc(f.name)}</bdi>, ${esc(size(f.size))}</p>` : ""}`
          + `<progress max="100" value="0" aria-label="${esc(T.progressLabel)}"></progress><p class="pct"></p>`;
        break;
      }
      case "received": {
        const f = this._file;
        if (f && this._saving) {
          // Enregistrement en cours : rien qui fasse croire que c'est fini, aucun autre geste.
          h = `<h2>${esc(T.savingTitle)}</h2><p><bdi>${esc(f.info.name)}</bdi>, ${esc(size(f.info.size))}</p>`
            + `<p>${esc(T.saving)}</p><div class="actions"><button type="button" data-act="save" disabled>${esc(T.saveBusy)}</button></div>`;
          break;
        }
        const d = f && f.delivered;
        // Texte ou lien : cadres vides ici, remplis plus bas par `textContent` (jamais comme HTML).
        if (!d) h = `<h2>${esc(T.received)}</h2>`;
        else if (d.kind === "text") {
          h = `<h2>${esc(T.textTitle)}</h2><div class="delivered"><div class="text" dir="auto" tabindex="0" role="region" aria-label="${esc(T.textTitle)}"></div>`
            + `${d.cut ? `<p>${esc(T.textLong)}</p>` : ""}<div class="actions"><button type="button" data-act="copy-received">${esc(T.copyText)}</button></div>`
            + `<p class="err problem" hidden></p></div>`;
        } else {
          h = `<h2>${esc(T.linkTitle)}</h2><div class="delivered"><p class="label">${esc(T.linkSite)}</p><p class="host" dir="ltr"></p>`
            + `<p class="label">${esc(T.linkAddress)}</p><p class="url" dir="ltr"></p><p>${esc(T.linkCheck)}</p>`
            + `<div class="actions"><button type="button" data-act="open-link">${esc(T.openLink)}</button>`
            + `<button type="button" class="secondary" data-act="copy-received">${esc(T.copyAddress)}</button></div><p class="err problem" hidden></p></div>`;
        }
        if (f) {
          h += `<p><bdi>${esc(f.info.name)}</bdi>, ${esc(size(f.info.size))}</p><p>${esc(d ? T.keepFile : T.receivedLine)}</p>${msg}`;
          if (this._confirmDiscard) {
            const dl = f.saved === "download";
            h += `<p class="${dl ? "" : "err"}">${esc(dl ? T.discardAskDownload : T.discardAsk)}</p><div class="actions"><button type="button" data-act="save">${esc(T.save)}</button>`
              + `<button type="button" class="secondary" data-act="discard">${esc(dl ? T.another : T.discardConfirm)}</button></div>`;
          } else {
            h += `<div class="actions"><button type="button" data-act="save">${esc(T.save)}</button>`
              + `<button type="button" class="secondary" data-act="another">${esc(T.another)}</button></div>`;
          }
        }
        break;
      }
      case "stopped":
        h = `${msg}<div class="actions"><button type="button" data-act="open">${esc(T.resume)}</button><button type="button" class="secondary" data-act="another">${esc(T.another)}</button></div>`;
        break;
      case "denied":
        h = `<h2>${esc(T.deniedTitle)}</h2>${msg}<div class="actions"><button type="button" data-act="open">${esc(T.retry)}</button></div>`;
        break;
      case "error":
        h = `${msg}<div class="actions">${this._outdated ? `<button type="button" data-act="reload">${esc(T.reload)}</button>`
          : `<button type="button" data-act="retry">${esc(T.retry)}</button>`}</div>`;
        break;
      case "unsupported":
        h = `<p class="err">${esc(T.unsupported)}</p>`;
        break;
      default:
        break;
    }
    const already = !!this._panel.querySelector(".delivered");
    this._panel.innerHTML = h;
    this.#fillDelivered(already);
    const on = (act, fn) => {
      const b = this._panel.querySelector(`[data-act="${act}"]`);
      if (b) b.addEventListener("click", (e) => fn(e, b));
    };
    on("open", (e, b) => this.#openCamera(e, b));
    on("accept", (e, b) => this.#answer(e, b, true));
    on("refuse", (e, b) => this.#answer(e, b, false));
    on("save", (e, b) => this.#save(e, b));
    on("another", (e, b) => this.#another(e, b, false));
    on("discard", (e, b) => this.#another(e, b, true));
    on("retry", (e, b) => this.#retry(e, b));
    on("reload", (e, b) => this.#reload(e, b));
    clearTimeout(this._armTimer);
    if (q) {
      // Question nouvelle : boutons armés après ARM_MS.
      this._shownSeq = q.seq;
      this._questionAt = performance.now();
      this._armTimer = setTimeout(() => {
        for (const b of this._panel.querySelectorAll("[data-seq]")) if (Number(b.dataset.seq) === q.seq) b.disabled = false;
      }, ARM_MS);
    }
  }

  /**
   * Texte ou lien reçu, posé par `textContent` seulement. Boutons armés ARM_MS après l'apparition
   * (`already` : le cadre était déjà là, le délai court toujours) : un toucher en cours quand l'écran
   * change n'ouvre ni ne copie rien.
   */
  #fillDelivered(already) {
    clearTimeout(this._deliveredTimer);
    clearTimeout(this._copiedTimer);
    const box = this._panel.querySelector(".delivered");
    if (!box) return;
    const d = this._file.delivered;
    if (!already) this._deliveredAt = performance.now();
    const copy = box.querySelector('[data-act="copy-received"]');
    const link = box.querySelector('[data-act="open-link"]');
    copy.addEventListener("click", (e) => this.#copyReceived(e, copy));
    if (link) {
      box.querySelector(".host").textContent = d.host;
      box.querySelector(".url").textContent = d.url;
      link.addEventListener("click", (e) => this.#openLink(e, link));
      // Entrée maintenue : un bouton répète le clic à chaque répétition de la touche ; un seul geste ici.
      link.addEventListener("keydown", (e) => { if (e.repeat && e.key === "Enter") e.preventDefault(); });
    } else {
      box.querySelector(".text").textContent = d.shown;
    }
    const arm = (on) => {
      copy.disabled = !on;
      if (link) link.disabled = !on;
    };
    const left = this._deliveredAt + ARM_MS - performance.now();
    arm(left <= 0);
    if (left > 0) this._deliveredTimer = setTimeout(() => arm(true), left);
  }
}

if (!IS_WORKER && typeof customElements !== "undefined" && !customElements.get("vorqalux-receiver")) {
  customElements.define("vorqalux-receiver", VorqaluxReceiver);
}

// Pour les contrôles sous Node (tools/web_rx.mjs) : moteur du Worker et règles pures.
export { createEngine, containRect, percentOf, deliveredView, openable, LockPolicy, publicSettings, saveWay };
