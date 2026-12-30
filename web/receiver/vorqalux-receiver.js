// <vorqalux-receiver> : récepteur VORQALUX dans le navigateur, EXPÉRIMENTAL (IND-I3-03).
//
// Module ES sans dépendance ni outil de construction. Le même fichier sert de Worker
// (`new Worker(import.meta.url, { type: "module" })`) : le décodage (module WebAssembly
// `vorqalux-receiver.wasm`, crates/web-rx, un seul fil) tourne hors du fil de l'affichage ; le
// fil principal ouvre la caméra, montre l'aperçu et passe au Worker une image à la fois. Une seule
// image attend, la plus récente : une nouvelle la remplace, et l'image remplacée est comptée sautée.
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
// Réglages de la caméra changés seulement quand l'écran émetteur est accroché, relâchés quand il est
// perdu (politique de l'application Android) et à l'arrêt. Webcam d'ordinateur : pose et gain de
// l'application Windows (`webcamSettings`) ; ailleurs, réglages figés tels que l'automatisme les a mis.
// Un navigateur refuse tout réglage à une page masquée, et une webcam garde ce qu'on lui a mis : ses
// réglages d'origine sont écrits dans cette page (`cameraMemory`) AVANT d'y toucher, et n'en sortent
// qu'une fois rendus et relus. Sinon la page le dit et les rend à la prochaine ouverture (README § 4).
//
// Contrat (README.md du paquet) : attributs `lang` (fr, en), `max-size`, `resolution` (max, 2160,
// 1080, 720), `frame-path` (auto, processor, callback, canvas, animation), `camera-settings` (auto,
// lock, none), `save` (auto, download, picker), `fill` ; méthodes `stop()`, `reset()` ; propriétés `state`, `file`,
// `diagnostics` ; événements `vorqalux-state`, `vorqalux-camera`, `vorqalux-question`,
// `vorqalux-progress`, `vorqalux-file`, `vorqalux-error` (bubbles, composed).

const ABI = 3;
const IS_WORKER = typeof WorkerGlobalScope !== "undefined" && globalThis instanceof WorkerGlobalScope;

/** Formats de VideoFrame dont le premier plan est la luminance 8 bits. */
const YUV_FORMATS = new Set(["I420", "I420A", "I422", "I422A", "I444", "I444A", "NV12", "NV12A", "NV21"]);
const STAGES = ["front", "assemblage", "etalonnage", "ldpc", "transport", "total"];
/**
 * Plus petits modules qui emploient ce que celui du récepteur exige : instructions vectorielles (SIMD
 * 128 bits), puis indice de table sur cinq octets (types référence, plus récents dans Chrome).
 */
const WASM_PROBES = [
  [0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11],
  [0, 97, 115, 109, 1, 0, 0, 0, 1, 4, 1, 96, 0, 0, 3, 2, 1, 0, 4, 4, 1, 112, 0, 1, 10, 13, 1, 11, 0, 65, 0, 17, 0, 128, 128, 128, 128, 0, 11],
];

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

  /**
   * Luminance du centre de l'image (60 % de chaque côté, 2 304 points) : valeurs sous lesquelles tombent
   * 10, 50 et 90 % des points. Pour le diagnostic seulement : dit si l'image est trop sombre (90 % bas) ou
   * trop claire (50 % près du maximum : les blancs ont mangé les noirs).
   */
  function lumaStats(offset, stride, w, h) {
    const y = new Uint8Array(x.memory.buffer, offset, stride * (h - 1) + w);
    const counts = new Uint32Array(256);
    for (let r = 0; r < 36; r += 1) {
      const row = Math.floor(h * (0.2 + (0.6 * r) / 36)) * stride;
      for (let c = 0; c < 64; c += 1) {
        counts[y[row + Math.floor(w * (0.2 + (0.6 * c) / 64))]] += 1;
      }
    }
    const below = (n) => { let v = 0; for (let k = counts[0]; k <= n && v < 255; k += counts[v]) v += 1; return v; };
    return [below(230), below(1152), below(2073)];
  }

  /** Image écrite dans le tampon du module : rend [code, largeur, hauteur, décalage, pas, chemin, adresse]. */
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
          return [code, w, h, layout[0].offset, layout[0].stride, `VideoFrame ${f}`, p];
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
    return m.kind === "luma" ? [1, m.w, m.h, 0, m.w, "luminance", p] : [4, m.w, m.h, 0, m.w * 4, "RGBA lue par le fil principal", p];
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
    return [4, w, h, 0, w * 4, path, p];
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
          const [code, w, h, off, stride, path, p] = await writeFrame(m);
          const t1 = now();
          const luma = code === 1 ? lumaStats(p + off, stride, w, h) : null;
          const r = x.vq_rx_submit(code, w, h, off, stride, m.ts, m.dropped || 0);
          if (r !== 1) {
            post({ t: "done", sid, seq: m.seq, refused: text(), path, w, h });
            break;
          }
          const timings = STAGES.map((_, i) => x.vq_rx_timing(i));
          post({ t: "done", sid, seq: m.seq, status: status(), timings, copyMs: t1 - t0, ms: now() - t0,
            path, w, h, luma, memory: x.memory.buffer.byteLength });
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
    unfold: "Show it all",
    fold: "Show less",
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
    debt: "The camera was adjusted for reception, and this page could not put it back as it was, or could not check that it did: its picture may stay dark or grainy in your other programs. Click “Restore the camera settings” and keep this page in view; the camera turns on for a moment.",
    debtFix: "Restore the camera settings",
    debtBusy: "Restoring…",
    debtHide: "Hide this message",
    debtDone: "The camera has its settings back.",
    debtLeft: "The camera settings were changed elsewhere since then: they are left as they are.",
    debtAgain: "The camera did not confirm that its settings are back. Try again, or open the camera on this page.",
    gainLost: "This camera still had the settings of a reception interrupted elsewhere (another browser, a private window or an application). It is back to automatic, but its gain is still at the maximum: the earlier value is lost. If its picture is grainy in your other programs, lower the gain in the camera settings.",
    read: { good: "Reading: good", fair: "Reading: fair", poor: "Reading: poor", still: "Nothing new received", lost: "Screen not found in the picture",
      far: "Reading: poor. Move the camera and the screen closer together.",
      near: "Reading: poor. Move the camera and the screen slightly apart." },
    keepNote: "Click “Stop” before you switch tabs: otherwise your webcam may keep the reception settings.",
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
    unsupported: "This browser cannot run the receiver (recent WebAssembly, or Worker, missing). Update it, or use another one.",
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
    unfold: "Tout afficher",
    fold: "Réduire",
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
    debt: "La caméra a été réglée pour la réception, et cette page n'a pas pu la remettre comme avant, ou n'a pas pu le vérifier : son image peut rester sombre ou granuleuse dans vos autres programmes. Cliquez sur « Rendre ses réglages à la caméra » et gardez cette page affichée ; la caméra s'allume un instant.",
    debtFix: "Rendre ses réglages à la caméra",
    debtBusy: "Rétablissement…",
    debtHide: "Ne plus afficher",
    debtDone: "La caméra a retrouvé ses réglages.",
    debtLeft: "Les réglages de la caméra ont été changés ailleurs depuis : ils sont laissés tels quels.",
    debtAgain: "La caméra n'a pas confirmé le retour de ses réglages. Réessayez, ou ouvrez la caméra sur cette page.",
    gainLost: "Cette caméra portait encore les réglages d'une réception interrompue ailleurs (autre navigateur, fenêtre privée ou application). Elle est revenue en automatique, mais son gain est resté au maximum : sa valeur d'avant est perdue. Si son image est granuleuse dans vos autres programmes, baissez le gain dans les réglages de la caméra.",
    read: { good: "Lecture : bonne", fair: "Lecture : moyenne", poor: "Lecture : mauvaise", still: "Rien de nouveau reçu", lost: "Écran non trouvé dans l'image",
      far: "Lecture : mauvaise. Rapprochez la caméra et l'écran.",
      near: "Lecture : mauvaise. Éloignez un peu la caméra et l'écran." },
    keepNote: "Cliquez sur « Arrêter » avant de changer d'onglet : sinon, votre webcam peut garder les réglages de la réception.",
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
    unsupported: "Ce navigateur ne peut pas faire tourner le récepteur (WebAssembly récent, ou Worker, absent). Mettez-le à jour ou employez-en un autre.",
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
/**
 * Pose visée pour une webcam, et pose la plus longue admise (unité du navigateur : 100 µs) : 7,8 et
 * 15,6 ms, celles du récepteur natif (`apps/webcam-rx/src/recommended.rs` : 2^-7 et 2^-6 s).
 */
const EXPOSURE_TARGET = 78.125;
const EXPOSURE_AT_MOST = 156.25;
/** Écran perdu moins de ce délai après les réglages de webcam (ms) : ils ont pu le faire perdre. */
const SETTINGS_TRIAL_MS = 8000;
/** Pertes de ce genre avant de renoncer aux réglages de webcam (l'automatisme est alors figé). */
const SETTINGS_STRIKES = 2;
/** Attente du rétablissement des réglages avant d'éteindre la caméra (ms, au plus). */
const RESTORE_MS = 1500;
/** Une webcam non rendue est oubliée après ce délai (ms, 90 jours) : débranchée pour de bon, ou identifiant changé. */
const DEBT_KEEP_MS = 90 * 86400000;
/**
 * Règle de la trace de l'ancienne version (`frozenByOldVersion`) : sur vorqalux.com seulement, où cette
 * version a tourné, et jusqu'au 2027-03-31 compris.
 */
const OLD_VERSION_UNTIL = Date.UTC(2027, 3, 1);
const oldVersionHere = () => /(^|\.)vorqalux\.com$/.test(location.hostname) && Date.now() < OLD_VERSION_UNTIL;
/** Relevé périodique du diagnostic : premier intervalle (ms), lignes gardées (au-delà, une sur deux). */
const SAMPLE_MS = 5000;
const MAX_SAMPLES = 40;
const SAMPLE_COLUMNS = "s images sautées états_vus états_émis blocs_robustes_lus blocs_robustes symboles lum10 lum50 lum90 pose gain échelle erreur_réf propres résidu lecture conseils_parus";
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
/** Qualité de lecture : fenêtre (et sa limite si les blocs sont rares), durée minimale d'un niveau, puis
 * d'un niveau avant une panne (ms) ; blocs nécessaires pour en juger. */
const READ_WINDOW_MS = 4000;
const READ_WINDOW_MAX_MS = 8000;
const READ_HOLD_MS = 4000;
const READ_FAULT_HOLD_MS = 2000;
const READ_MIN_BLOCKS = 8;
/** « Rien de nouveau reçu » : au plus ce nombre de blocs (un état) pendant cette durée (ms). */
const READ_STILL_MS = 4000;
const READ_STILL_BLOCKS = 2;
/** Relevés de suite sans accroche avant « Écran non trouvé » : une image manquée sur un appareil lent ne suffit pas. */
const READ_LOST_REPORTS = 3;
/** Conseils de distance, seuils [pour paraître, pour rester]. Trop loin : cellule du type robuste, en pixels de caméra.
 * Trop près : part de l'image qu'occupe l'écran (surface) ET résidu géométrique (image étalée), en pixels d'une image
 * large de 1920 au plus. Ces deux seuils ne sont pas mesurés : ce sont des milieux raisonnables entre deux tranches de 5 s mal lues
 * (0,51 et 0,68 de l'image, résidus 2,1 et 2,3, 5 blocs lus sur 16 et 8 sur 56) et les autres (0,11 à 0,38, résidus 0,4 à 0,8,
 * 56 à 94 %) d'UN essai, le soir du 2026-12-30, avec UNE webcam (1920 × 1080) et UN téléphone (Galaxy S24+). Conseil
 * peut-être faux ailleurs, jamais essayé : écran d'ordinateur (grand dans l'image à bonne distance), image étalée par un
 * mouvement, objectif qui déforme (résidu élevé sur une image nette). */
const READ_FAR_CELL = [1.8, 2];
const READ_NEAR_AREA = [0.45, 0.4];
const READ_NEAR_SPREAD = [1.4, 1.1];
/** « Rapprochez » : part de l'image au-delà de laquelle il ne se dit plus, [image nette, image étalée ou « Éloignez » déjà
 * dit]. La seconde, sous `READ_NEAR_AREA`, laisse une zone sans conseil : obéir à l'un ne fait pas paraître l'autre. */
const READ_FAR_AREA = [0.5, 0.3];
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

/** Type d'états le plus robuste d'un relevé (plus grande cellule, puis premier code) : « c6:0 » avant « c4:3 ». */
function robustType(st) {
  const rank = (e) => { const [c, k] = e.type.slice(1).split(":").map(Number); return 16 * c - k; };
  return st.states.by_type.reduce((a, e) => (!a || rank(e) > rank(a) ? e : a), null);
}

/** Cumuls d'un relevé dont on tire des moyennes par différence (type le plus robuste). */
function readingSums(st) {
  const e = robustType(st) || {};
  const u = (st.signal && st.signal.sums) || {};
  return { type: e.type || null, blocks: e.blocks || 0, read: e.blocks_decoded || 0, cells: e.reference_cells || 0,
    agreeing: e.reference_agreeing || 0, frames: u.frames || 0, scale: u.scale || 0, clean: u.clean_rows || 0, rms: u.rms_px || 0 };
}

/**
 * Qualité de lecture montrée sur l'aperçu : part des blocs lus parmi ceux du type le plus robuste, sur
 * les `READ_WINDOW_MS` dernières secondes (davantage si les blocs sont rares). `update` rend "good", "fair",
 * "poor", "far" (mauvaise, avec des cellules trop petites sur la caméra), "near" (mauvaise, avec un écran qui
 * occupe beaucoup de l'image et une image étalée), "still" (écran trouvé, mais au plus un état nouveau en `READ_STILL_MS`), "lost" (écran non trouvé)
 * ou null (pas encore assez de blocs). Deux seuils par passage et une durée minimale par niveau : pas de
 * clignotement. Flou, mouvement et manque de contraste ne se distinguent pas : jamais nommés. Les
 * conseils jugent la place de l'écran, pas la cause : ils peuvent se tromper (voir `READ_NEAR_AREA`).
 * Pure (contrôlée sous Node).
 */
class ReadingGauge {
  constructor() { this.reset(); }

  reset() {
    this.level = null;
    this.since = -Infinity;
    this.past = [];
    this.misses = 0;
    this.nearSaid = false;
  }

  /** `now` en ms, `st` relevé du module, `size` = [largeur, hauteur] de l'image de la caméra. */
  update(now, st, size) {
    if (!st.locked_recently) {
      this.misses += 1;
      if (this.misses < READ_LOST_REPORTS) return this.level;
      this.past = [];
      return this.#hold(now, "lost");
    }
    this.misses = 0;
    const s = readingSums(st);
    const past = this.past;
    const last = past[past.length - 1];
    if (last && (last.type !== s.type || s.blocks < last.blocks || s.frames < last.frames)) past.length = 0;
    past.push({ now, ...s });
    // Départ de la fenêtre : au moins sa durée, et assez de blocs si `READ_WINDOW_MAX_MS` le permet.
    while (past.length > 2 && past[1].now <= now - READ_WINDOW_MS
      && (s.blocks - past[1].blocks >= READ_MIN_BLOCKS || past[1].now <= now - READ_WINDOW_MAX_MS)) past.shift();
    let old = null;
    for (const v of past) if (v.now <= now - READ_STILL_MS) old = v;
    if (old && s.blocks - old.blocks <= READ_STILL_BLOCKS) return this.#hold(now, "still");
    const a = past[0];
    const blocks = s.blocks - a.blocks;
    if (blocks < READ_MIN_BLOCKS) {
      if (this.level === "lost") { this.level = null; this.since = now; }
      return this.level;
    }
    const share = (s.read - a.read) / blocks;
    const was = this.level === "far" || this.level === "near" ? "poor" : this.level;
    let next = "fair";
    if (share >= (was === "good" ? 0.7 : 0.8)) next = "good";
    else if (share < (was === "poor" ? 0.45 : 0.35)) next = "poor";
    if (next === "poor") next = this.#distance(st, s, a, size) || next;
    return this.#hold(now, next);
  }

  /** Sans relevé du module depuis `READ_STILL_MS` (caméra muette) : rien de nouveau non plus. */
  quiet(now) {
    const last = this.past[this.past.length - 1];
    return last && now - last.now >= READ_STILL_MS ? this.#hold(now, "still") : this.level;
  }

  /** "far", "near" ou null, sur les moyennes de la fenêtre ; jamais les deux. */
  #distance(st, s, a, size) {
    const n = s.frames - a.frames;
    const screen = st.signal && st.signal.screen;
    if (!n || !s.type || !screen || !size) return null;
    const scale = (s.scale - a.scale) / n;
    const area = (screen[0] * screen[1] * scale * scale) / (size[0] * size[1]);
    // Ramené à 1920 pour une image plus large ; tel quel pour une plus petite, où une image nette en garde autant.
    const spread = (s.rms - a.rms) / n / Math.max(1, Math.max(size[0], size[1]) / 1920);
    const at = (level, limits) => limits[this.level === level ? 1 : 0];
    const clear = spread < READ_NEAR_SPREAD[1] && !this.nearSaid;
    if (area <= READ_FAR_AREA[clear ? 0 : 1] && scale * Number(s.type.slice(1).split(":")[0]) < at("far", READ_FAR_CELL)) return "far";
    return area >= at("near", READ_NEAR_AREA) && spread >= at("near", READ_NEAR_SPREAD) ? "near" : null;
  }

  /** Niveau gardé `READ_HOLD_MS` ; une panne (écran perdu, plus rien de nouveau) est dite plus vite. */
  #hold(now, next) {
    const wait = next === "lost" || next === "still" ? READ_FAULT_HOLD_MS : READ_HOLD_MS;
    const fault = this.level === "still";
    if (next !== this.level && (this.level === null || fault || now - this.since >= wait)) {
      this.level = next;
      this.since = now;
      if (next === "near") this.nearSaid = true;
    }
    return this.level;
  }
}

/**
 * Aperçu en miroir : caméra tournée vers la personne. `facing` est le `facingMode` de la piste ; s'il
 * manque (webcam, le plus souvent), miroir sur un ordinateur seulement : `host` s'il est connu, sinon
 * `mouse` (pointeur principal précis, avec survol). « Linux » sans souris : téléphone Android qui demande la version
 * pour ordinateur, pas de miroir ; `ipad` : iPad avec souris, pas de miroir. Ailleurs, aperçu inchangé. Pure.
 */
function mirrored(facing, host, mouse, ipad) {
  if (facing) return facing === "user";
  if (ipad) return false;
  return host ? !host.mobile && host.os !== "Android" && (host.os !== "Linux" || !!mouse) : !!mouse;
}

/** iPad, qui se présente comme un Mac : aucun Mac n'a d'écran tactile. */
function isIpad() {
  return /^(iPad|Mac)/.test(navigator.platform || "") && navigator.maxTouchPoints > 1;
}

/** Système et genre d'appareil (indications client) ; null si le navigateur ne les donne pas. */
function hostPlatform() {
  const u = navigator.userAgentData;
  return u && typeof u.mobile === "boolean" ? { os: u.platform || "", mobile: u.mobile } : null;
}

/**
 * Réglages d'une webcam d'ordinateur, ceux du récepteur natif (`recommended.rs` : pose de 7,8 ms, sinon
 * la plus proche d'au plus 15,6 ms ; gain au maximum) : `{ exposureTime, gain }`, ou null (téléphone,
 * système inconnu, pose non réglable ou toujours trop longue). Sous Windows, Chromium donne le gain du
 * pilote sous le nom `exposureCompensation`, et les poses admises doublent d'un pas à l'autre ; ailleurs
 * ce nom désigne une correction de l'automatisme, sans effet en pose manuelle : jamais touchée. Pure.
 */
function webcamSettings(caps, host) {
  if (!caps || !host || host.mobile || host.os === "Android") return null;
  const t = caps.exposureTime;
  if (!Array.isArray(caps.exposureMode) || !caps.exposureMode.includes("manual") || !t || !(t.min > 0) || !(t.max >= t.min)) return null;
  const most = Math.min(t.max, EXPOSURE_AT_MOST);
  if (t.min > most) return null;
  const windows = host.os === "Windows";
  let exposureTime = t.min;
  if (windows) {
    const ratio = t.step > 0 ? 1 + t.step / t.min : 2;
    const away = (v) => Math.abs(Math.log2(v / EXPOSURE_TARGET));
    // À égale distance, la plus longue (plus de lumière), comme le récepteur natif.
    for (let v = t.min; v <= most * (1 + 1e-6); v *= ratio) if (away(v) <= away(exposureTime) + 1e-9) exposureTime = v;
  } else {
    const v = Math.min(Math.max(EXPOSURE_TARGET, t.min), most);
    exposureTime = t.step > 0 ? t.min + Math.round((v - t.min) / t.step) * t.step : v;
    if (exposureTime > most) exposureTime -= t.step;
  }
  const g = caps.exposureCompensation;
  return { exposureTime, gain: windows && g && g.max > g.min ? g.max : null };
}

/** Réglages que le composant peut changer, et la valeur qui va avec chaque mode en manuel. */
const CAMERA_VALUES = { focusMode: "focusDistance", exposureMode: "exposureTime", whiteBalanceMode: "colorTemperature" };

/**
 * Réglages d'origine à rendre, d'après ceux que la caméra porte : modes automatiques, ou manuels avec leur
 * valeur ; gain. Un réglage absent du résultat ne pourrait pas être rendu : il n'est jamais changé.
 * `automatic` : modes manuels pris pour un reste d'une version d'avant (voir #adoptCamera). Pure.
 */
function originOf(settings, caps, automatic = false) {
  const origin = {};
  for (const [mode, value] of Object.entries(CAMERA_VALUES)) {
    const offered = Array.isArray(caps[mode]) ? caps[mode] : [];
    const manual = settings[mode] === "manual" && offered.includes("manual") && typeof settings[value] === "number";
    if (offered.includes("continuous") && (automatic || !manual)) origin[mode] = "continuous";
    else if (manual) { origin[mode] = "manual"; origin[value] = settings[value]; }
  }
  if (typeof settings.exposureCompensation === "number") origin.exposureCompensation = settings.exposureCompensation;
  return origin;
}

/**
 * Trace exacte de la version en ligne du 2026-12-28 au 2026-12-30, qui figeait à l'accroche TOUS les modes
 * réglables à la valeur du moment et ne rendait rien : pose en manuel, et chaque autre mode que cette version
 * savait figer en manuel aussi. Un seul resté automatique : ce n'est pas elle. Pure.
 */
function frozenByOldVersion(settings, caps) {
  const modes = Object.keys(CAMERA_VALUES).filter((m) => Array.isArray(caps[m]) && caps[m].includes("manual") && settings[CAMERA_VALUES[m]] !== undefined);
  return modes.includes("exposureMode") && modes.every((m) => settings[m] === "manual");
}

/** Contrainte qui rend le réglage `key` à son origine. Pure. */
function originConstraint(origin, key) {
  const value = CAMERA_VALUES[key];
  return value && origin[key] === "manual" ? { [key]: "manual", [value]: origin[value] } : { [key]: origin[key] };
}

/** La caméra (réglages lus) porte-t-elle la contrainte `c` (nombres à 2 % près) ? Pure. */
function bears(settings, c) {
  return Object.entries(c).every(([k, v]) => (typeof v === "number"
    ? typeof settings[k] === "number" && Math.abs(settings[k] - v) <= Math.max(0.02 * Math.abs(v), 1e-3) : settings[k] === v));
}

/**
 * Le réglage `key`, accepté par la caméra puis relu, est-il celui d'origine ? Gain d'une caméra revenue en
 * pose automatique : son acceptation suffit, l'automatisme peut le mener et le changer sans cesse. Pure.
 */
function isOrigin(settings, origin, key) {
  if (key === "exposureCompensation" && origin.exposureMode === "continuous" && settings.exposureMode === "continuous") return true;
  return bears(settings, originConstraint(origin, key));
}

/**
 * Trace d'une réception interrompue dont la mémoire est ailleurs (autre navigateur, fenêtre privée, application
 * de bureau) : la caméra porte exactement la pose ET le gain que ce composant pose. Pure.
 */
function cutElsewhere(settings, webcam) {
  return !!webcam && webcam.gain !== null
    && bears(settings, { exposureMode: "manual", exposureTime: webcam.exposureTime, exposureCompensation: webcam.gain });
}

/** Fiche lue dans la mémoire, réduite à ce qui est attendu, ou null si elle est inutilisable ou trop vieille. Pure. */
function cleanDebt(e, now) {
  if (!e || typeof e !== "object" || typeof e.at !== "number" || !(now - e.at < DEBT_KEEP_MS) || !e.origin || typeof e.origin !== "object" || !Array.isArray(e.changed)) return null;
  const origin = {};
  for (const [mode, value] of Object.entries(CAMERA_VALUES)) {
    if (e.origin[mode] === "continuous") origin[mode] = "continuous";
    else if (e.origin[mode] === "manual" && Number.isFinite(e.origin[value])) { origin[mode] = "manual"; origin[value] = e.origin[value]; }
  }
  if (Number.isFinite(e.origin.exposureCompensation)) origin.exposureCompensation = e.origin.exposureCompensation;
  const changed = [...new Set(e.changed)].filter((k) => [...Object.keys(CAMERA_VALUES), "exposureCompensation"].includes(k) && origin[k] !== undefined);
  if (!changed.length) return null;
  const set = {};
  for (const k of changed) if (e.set && e.set[k] && typeof e.set[k] === "object") set[k] = e.set[k];
  return { at: e.at, origin, set, changed, ...(e.dismissed === true ? { dismissed: true } : {}) };
}

/**
 * Mémoire durable des webcams que le composant a réglées et pas encore rendues : pour chacune, date, réglages
 * d'origine, réglages changés et valeurs posées (`set`). Écrite AVANT le premier changement, effacée seulement quand la caméra
 * relue porte ses réglages d'origine : elle survit à un onglet fermé, un plantage, un rechargement.
 * Stockage local de ce site : elle ne quitte pas l'appareil et n'est jamais dans le diagnostic. La caméra y
 * est désignée par une empreinte de l'identifiant que le navigateur donne à ce site.
 */
const cameraMemory = {
  KEY: "vorqalux-receiver-cameras",
  /** `{ fresh, stale, cams }` (`fresh` : jamais écrite ; `stale` : fiches écartées), ou null si le stockage est refusé. */
  read() {
    try {
      const text = localStorage.getItem(this.KEY);
      let cams = null;
      try { cams = JSON.parse(text).cams; } catch { /* absente ou illisible */ }
      const all = cams && typeof cams === "object" ? Object.entries(cams) : [];
      const kept = all.map(([id, e]) => [id, cleanDebt(e, Date.now())]).filter(([, e]) => e);
      return { fresh: text === null, stale: kept.length < all.length, cams: Object.fromEntries(kept) };
    } catch { return null; }
  },
  /** Remplace (ou efface, `entry` null) la fiche d'une caméra ; rend vrai si c'est écrit et relu. */
  put(id, entry) {
    const m = this.read();
    if (!m) return false;
    if (entry) m.cams[id] = entry; else delete m.cams[id];
    try {
      const text = JSON.stringify({ v: 1, cams: m.cams });
      localStorage.setItem(this.KEY, text);
      return localStorage.getItem(this.KEY) === text;
    } catch { return false; }
  },
};

/** Empreinte d'un identifiant de caméra, pour la mémoire et le verrou (16 chiffres hexadécimaux). */
async function cameraDigest(deviceId) {
  const h = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(`vorqalux-receiver ${deviceId || ""}`));
  return [...new Uint8Array(h, 0, 8)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/**
 * Caméra réservée à cette page pour ses réglages (Web Locks, rendu par le navigateur à la fermeture ou au
 * plantage) : rend une fonction qui la libère, ou null si une autre page ou un autre élément la règle déjà.
 */
function reserveCamera(id) {
  if (!navigator.locks) return Promise.resolve(() => Promise.resolve());
  return new Promise((resolve) => {
    const held = navigator.locks.request(`vorqalux-camera-${id}`, { ifAvailable: true }, (lock) => {
      if (!lock) { resolve(null); return undefined; }
      return new Promise((free) => resolve(() => { free(); return held; }));
    }).catch(() => resolve(null));
  });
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

// Couleurs de la charte (assets/palette.json), sur sombre dans les deux thèmes du site : c'est un écran, comme
// celui de l'émetteur. L'élément prend la hauteur de son contenu, la page seule défile. L'aperçu garde sa place
// dans tous les états ; les actions sont à côté si la largeur le permet, sinon juste dessous.
const STYLE = `
/* min-height : une hauteur fixée par la page ne coupe rien et ne passe sous rien. */
:host { display: block; position: relative; min-height: fit-content; background: #071827; color: #d3dee8; container-type: inline-size;
  font: 16px/1.5 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; }
:host([hidden]), [hidden] { display: none !important; }
:host([fill]) { position: fixed; inset: 0; min-height: 0; overflow: auto; z-index: 1; }
.main { display: grid; grid-template-columns: minmax(0, 1fr); }
.stage { position: relative; align-self: start; width: 100%; aspect-ratio: 16 / 9; max-height: 56vh; overflow: hidden;
  background: radial-gradient(70% 90% at 50% 45%, #0d2a40, #040f1a); }
@supports (height: 1dvh) { .stage { max-height: 56dvh; } }
.stage.live { background: #000; }
.stage.portrait { aspect-ratio: 3 / 4; }
.stage:not(.live) > :not(.art), .stage.live > .art { display: none; }
.art { position: absolute; inset: 0; width: 100%; height: 100%; }
.art .done { display: none; }
:host([data-state="received"]) .art .done { display: block; }
:host([data-state="received"]) .art .cells { opacity: 0.25; }
video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
video.mirror { transform: scaleX(-1); }
.frame { position: absolute; border: 2px solid rgba(67, 221, 255, 0.85); border-radius: 12px; box-sizing: border-box; pointer-events: none; }
.frame.locked { border-color: #59d5b0; }
.aim, .read { position: absolute; left: 50%; bottom: 14px; transform: translateX(-50%); width: max-content; max-width: calc(100% - 28px);
  box-sizing: border-box; margin: 0; padding: 7px 16px; border-radius: 20px; background: rgba(4, 15, 26, 0.88); color: #f1f5f9; text-align: center; }
.read:empty { display: none; }
.read::before { content: ""; display: inline-block; width: 9px; height: 9px; margin-right: 9px; border-radius: 50%; background: currentColor; }
.read { color: #f0c58c; }
.read.good { color: #7fe3c4; }
.read.poor { color: #ff9f96; }
/* Hauteur réservée : du premier écran à la réception, ce qui suit ne bouge pas. */
.side { display: flex; flex-direction: column; box-sizing: border-box; min-width: 0; min-height: 276px; padding: 0 20px 14px; }
.bar { display: flex; align-items: center; gap: 12px; min-height: 68px; border-bottom: 1px solid rgba(67, 221, 255, 0.14); }
.bar .status { flex: 1 1 auto; color: #a6bbd0; }
.sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
.panel { padding: 18px 0 0; overflow-wrap: anywhere; }
h2 { font-size: 22px; line-height: 1.25; margin: 0 0 10px; color: #f1f5f9; letter-spacing: -0.01em; }
p { margin: 0 0 12px; }
bdi { font-weight: 700; color: #f1f5f9; }
.small { font-size: 14px; color: #a6bbd0; }
.err { color: #ff9f96; }
.ok { color: #7fe3c4; }
.actions { display: flex; flex-wrap: wrap; gap: 10px; margin: 16px 0; }
button { font: inherit; font-weight: 700; line-height: 1.2; min-height: 46px; margin: 0; padding: 10px 22px; cursor: pointer;
  border: 1px solid transparent; border-radius: 23px; color: #071827; background: linear-gradient(100deg, #43ddff 0%, #7fb6ff 48%, #9f86ff 100%); }
button.secondary, button.stop { background: transparent; color: #f1f5f9; border-color: rgba(166, 187, 208, 0.45); }
button.stop { flex: 0 0 auto; }
button.secondary:hover, button.stop:hover { border-color: #43ddff; color: #43ddff; }
button:disabled { opacity: 0.5; cursor: default; }
button.done { background: #59d5b0; color: #071827; }
button.link { min-height: 0; padding: 4px 0; border: 0; border-radius: 4px; background: none; color: #43ddff; text-decoration: underline; text-underline-offset: 3px; }
button:focus-visible, summary:focus-visible, pre:focus-visible, .text:focus-visible { outline: 3px solid #43ddff; outline-offset: 3px; }
.keep { margin: auto 0 0; padding-top: 14px; font-size: 14px; color: #f0c58c; }
.debt { margin: 18px 0 0; padding: 14px 0 0; border-top: 1px solid rgba(67, 221, 255, 0.14); font-size: 15px; }
.debt .err { color: #f0c58c; }
.debt button { font-size: 15px; }
.debt button.secondary { padding: 8px 16px; }
.debt .actions { margin-bottom: 6px; }
.delivered .text { margin: 0 0 8px; padding: 12px 14px; border: 1px solid rgba(166, 187, 208, 0.3); border-radius: 12px;
  background: #040f1a; color: #f1f5f9; white-space: pre-wrap; }
.delivered .text.short { max-height: 9em; overflow: hidden; }
.delivered .label { margin: 0; font-size: 14px; color: #a6bbd0; }
.delivered .host { font-size: 21px; font-weight: 700; color: #f1f5f9; }
.delivered .url { padding: 10px 14px; border-radius: 12px; background: #040f1a; color: #f1f5f9; font: 14px/1.5 ui-monospace, Consolas, Menlo, monospace; }
progress { display: block; width: 100%; height: 10px; margin: 0 0 8px; border: 0; border-radius: 5px; overflow: hidden; appearance: none; background: #163048; }
progress::-webkit-progress-bar { background: #163048; }
progress::-webkit-progress-value { background: linear-gradient(90deg, #43ddff, #9f86ff); }
progress::-moz-progress-bar { background: #43ddff; }
.pct { font-size: 34px; font-weight: 700; line-height: 1.1; color: #f1f5f9; font-variant-numeric: tabular-nums; }
details { padding: 0 20px 14px; font-size: 14px; }
summary { display: inline-block; cursor: pointer; padding: 6px 0; color: #a6bbd0; text-decoration: underline; text-decoration-color: rgba(166, 187, 208, 0.45); text-underline-offset: 4px; list-style: none; }
summary::-webkit-details-marker { display: none; }
summary:hover { color: #f1f5f9; }
.tools { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; padding: 8px 0 12px; }
.tools p { flex: 1 1 16rem; margin: 0; }
.tools button { min-height: 40px; padding: 8px 18px; font-size: 14px; }
details pre { margin: 0; padding: 12px 14px; max-height: 260px; overflow: auto; border-radius: 12px; background: #040f1a; color: #a6bbd0;
  font: 12px/1.5 ui-monospace, Consolas, Menlo, monospace; white-space: pre-wrap; overflow-wrap: anywhere; }
@container (min-width: 760px) {
  .main { grid-template-columns: minmax(0, 1fr) 340px; }
  .stage, .stage.portrait { aspect-ratio: 16 / 9; min-height: 300px; max-height: calc(100vh - 290px); }
  .side { padding: 0 24px 18px; }
  details { padding: 4px 24px 14px; }
}
`;

/** Dessin de l'aperçu, caméra éteinte : un écran qui émet dans le cadre de visée ; coche une fois le fichier reçu. */
const ART = (() => {
  let cells = "";
  // Damier fixe, tiré d'une suite entière : le même à chaque affichage.
  for (let i = 0, v = 5; i < 14 * 8; i += 1) {
    v = (v * 73 + 41) % 1021;
    if (v % 2) cells += `M${250 + (i % 14) * 10} ${140 + Math.floor(i / 14) * 10}h9v9h-9z`;
  }
  return `<svg class="art" viewBox="0 0 640 360" preserveAspectRatio="xMidYMid slice" aria-hidden="true" focusable="false">`
    + `<path d="M150 96V76a16 16 0 0 1 16-16h20M454 60h20a16 16 0 0 1 16 16v20M490 264v20a16 16 0 0 1-16 16h-20M186 300h-20a16 16 0 0 1-16-16v-20" fill="none" stroke="#43ddff" stroke-width="3" stroke-linecap="round"/>`
    + `<rect x="232" y="122" width="176" height="116" rx="12" fill="#040f1a" stroke="#a6bbd0" stroke-opacity=".5" stroke-width="2"/><path class="cells" d="${cells}" fill="#7fb6ff" fill-opacity=".8"/>`
    + `<g class="done"><circle cx="320" cy="180" r="42" fill="#59d5b0"/><path d="M301 181l13 13 26-28" fill="none" stroke="#071827" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/></g></svg>`;
})();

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

/** Pourquoi une caméra ne s'est pas ouverte, dit à la personne. */
function cameraErrorText(T, e) {
  const n = e && e.name;
  return n === "NotAllowedError" || n === "SecurityError" ? T.denied
    : n === "NotFoundError" || n === "OverconstrainedError" ? T.noCamera : T.busy;
}

/** Caméra déjà autorisée pour ce site, avant de la demander. */
async function cameraGranted() {
  try { return (await navigator.permissions.query({ name: "camera" })).state === "granted"; } catch { return false; }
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
    this._lock = new LockPolicy();
    this._gauge = new ReadingGauge();
    this._said = new Set();
    this._shown = null;
    this._waiting = null; // image la plus récente, en attente du Worker
    this._grabbing = false;
    this._cam = null; // réglages changés sur la piste en cours (#probeCamera)
    this._restoring = null; // caméra d'avant : réglages en cours de rétablissement, puis extinction
    this._debt = false; // une webcam attend encore ses réglages (cameraMemory)
    this._debtWhy = null; // pourquoi le dernier essai du bouton n'a pas abouti
    this._gainLost = false;
    this._repairing = false;
    this._granted = false;
    const root = this.attachShadow({ mode: "open" });
    // Barre en tête des actions : « Arrêter » garde sa place quel que soit le contenu du panneau (une
    // question qui paraît ne le déplace pas sous le doigt ni sous la souris).
    root.innerHTML = `<div class="root" part="root">
  <div class="main">
    <div class="stage" part="stage">${ART}<video playsinline muted></video><div class="frame"></div><div class="aim"></div><p class="read" part="read" hidden></p></div>
    <div class="side">
      <div class="bar" part="bar" hidden><span class="status"></span><button type="button" class="stop" data-act="stop"></button></div>
      <span class="sr" role="status" aria-live="polite"></span>
      <div class="panel" part="panel"></div>
      <p class="keep" part="keep" hidden></p>
    </div>
  </div>
  <details part="diagnostics"><summary></summary><div class="tools"><button type="button" class="secondary" data-act="copy"></button><p class="small note"></p></div><pre tabindex="0"></pre></details>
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
    this._read = root.querySelector(".read");
    this._keep = root.querySelector(".keep");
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
    this._onVisibility = () => {
      if (document.visibilityState === "visible") { this.#checkDebt(); return; }
      if (this._repairing && this._restoring) this._restoring.stop();
      this.#stopAll("hidden");
    };
    // Webcam rendue (ou réglée) par une autre fenêtre : message mis à jour ici aussi.
    this._onStorage = (e) => { if (e.key === cameraMemory.KEY || e.key === null) this.#checkDebt(); };
    this._onPageHide = () => {
      if (this._restoring) this._restoring.stop(); // rétablissement déjà demandé : plus d'attente
      this.#stopAll("pagehide");
    };
    // Page visible sur le point d'être quittée : rétablissement demandé ici, plus tôt qu'à `pagehide` où il
    // arrive souvent trop tard. Écouteur posé seulement tant qu'une caméra est réglée (#remember).
    this._onLeave = () => {
      const cam = this._cam;
      if (!cam || !cam.changed.size) return;
      cam.since = null;
      this._lock.reset(); // départ annulé : écran toujours accroché, réglages repris après une seconde
      this.#releaseCamera(cam).catch(() => {});
    };
    this._video.addEventListener("loadedmetadata", () => this.#placeFrame());
    this._video.addEventListener("resize", () => this.#placeFrame());
    this._ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(() => { this.#placeFrame(); this.#foldText(); }) : null;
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
    window.addEventListener("storage", this._onStorage);
    if (typeof WebAssembly !== "object" || !WASM_PROBES.every((b) => WebAssembly.validate(new Uint8Array(b))) || typeof Worker === "undefined") {
      this._setState("unsupported");
    } else {
      this._setState("idle");
      this._ensureEngine().catch((e) => this.#fail("init", e));
      this.#checkDebt();
    }
    this._render();
  }

  disconnectedCallback() {
    // Retiré : ouverture annulée, caméra libérée, moteur rendu, tout revient à l'état initial.
    if (this._repairing && this._restoring) this._restoring.stop();
    this.#stopAll("removed", true);
    if (this._ro) this._ro.disconnect();
    document.removeEventListener("visibilitychange", this._onVisibility);
    window.removeEventListener("pagehide", this._onPageHide);
    window.removeEventListener("storage", this._onStorage);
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
          // Worker lu comme un script ordinaire : navigateur sans Worker de module (Firefox avant 114).
          if (!settled) { settled = true; rejectReady(Object.assign(new Error(msg), { unsupported: /SyntaxError/.test(e.message || "") })); } else this.#fail("worker", msg);
        };
        this._worker = worker;
        this._engine = { post: (m, tr) => worker.postMessage(m, tr || []), inWorker: true };
      } catch (e) {
        // Aucun repli sur le fil principal (même règle que <vorqalux-sender>) : le décodage y
        // figerait l'aperçu et les boutons. Script d'une autre origine ou Worker refusé : erreur.
        throw Object.assign(new Error(`Worker de module refusé (script de même origine exigé) : ${e && e.message ? e.message : e}`),
          { unsupported: !!e && ["TypeError", "SyntaxError", "NotSupportedError"].includes(e.name) });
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
    this._said = new Set(); // conseils de distance déjà dits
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
            if (m.ms > 1000 / 30) d.slow += 1;
            if (m.ms > 2000 / 30) d.verySlow += 1;
            if (m.luma) { m.luma.forEach((v, i) => { d.luma[i] += v; }); d.luma[3] += 1; }
            d.totals.push(m.ms);
            d.copies.push(m.copyMs);
            m.timings.forEach((v, i) => d.stages[i].push(v));
            for (const a of [d.totals, d.copies, ...d.stages]) if (a.length > KEEP_TIMINGS) a.shift();
          }
        }
        if (m.status) this.#onStatus(m.status);
        if (d && m.status) this.#sample();
        this.#sendWaiting();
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
    if (this._running) this._gauge.update(performance.now(), st, this._diag && this._diag.size);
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
    if (this._restoring) { // caméra d'avant : réglages rendus et piste éteinte d'abord
      await this._restoring.done;
      if (gen !== this._openGen) return;
    }
    const want = RESOLUTIONS[this.getAttribute("resolution") || "max"] || RESOLUTIONS.max;
    const constraints = { audio: false, video: { facingMode: { ideal: "environment" },
      width: { ideal: want[0] }, height: { ideal: want[1] }, frameRate: { ideal: 30 } } };
    this._granted = await cameraGranted();
    if (gen !== this._openGen) return;
    let stream;
    try {
      stream = await navigator.mediaDevices.getUserMedia(constraints);
    } catch (e) {
      if (gen !== this._openGen) return;
      const n = e && e.name;
      this._message = {
        text: cameraErrorText(T, e), err: true, detail: `${n || "Error"} : ${e && e.message ? e.message : e}`,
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
    // Affichage seulement : les images décodées viennent de la piste, jamais retournées.
    this._video.classList.toggle("mirror", mirrored((this._track.getSettings ? this._track.getSettings() : {}).facingMode,
      hostPlatform(), matchMedia("(hover: hover) and (pointer: fine)").matches, isIpad()));
    this._video.srcObject = stream;
    this._video.play().catch(() => {});
    this._stage.classList.add("live");
    this._running = true;
    this._busy = false;
    this._refusals = 0;
    this._dropSince = 0;
    this._lock.reset();
    this._gauge.reset();
    this._searchSince = performance.now();
    this._setState(resuming && this._status ? (this._status.phase === "receiving" ? "receiving" : "searching") : "searching");
    this.#startFrames();
    this.#probeCamera();
    clearInterval(this._watchdog);
    this._watchdog = setInterval(() => {
      if (this._running && this._gauge.level !== this._gauge.quiet(performance.now())) this._render();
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

  /** Capacités de la caméra relevées à l'ouverture ; rien n'est changé avant l'accroche. */
  #probeCamera() {
    const tr = this._track;
    const d = this._diag;
    let caps = {};
    try { caps = (tr.getCapabilities && tr.getCapabilities()) || {}; } catch { /* absent */ }
    d.capabilities = Object.fromEntries(Object.entries(caps).filter(([k]) => /mode|exposure|focus|white|colorTemp|iso|zoom|frameRate|width|height/i.test(k)));
    const want = this.getAttribute("camera-settings") || "auto";
    const host = hostPlatform();
    const cam = this.#newCamera(tr, caps);
    this._cam = cam;
    if (want === "none") cam.modes = [];
    else if (want === "auto") cam.webcam = webcamSettings(caps, host);
    if (cam.webcam && cam.origin.exposureCompensation === undefined) cam.webcam.gain = null;
    d.locks = {
      policy: want === "none" ? "aucun réglage changé (attribut camera-settings)" : !cam.modes.length ? "le navigateur ne propose aucun réglage à figer : rien n'est figé"
        : cam.webcam ? "pose et gain du récepteur natif à l'accroche de l'écran (1 s), rendus à sa perte (3 s) et à l'arrêt"
          : "figés à l'accroche de l'écran (1 s), rendus à sa perte (3 s) et à l'arrêt, comme l'application",
      modes: [...cam.modes], webcam: cam.webcam, before: publicSettings(cam.before), origin: cam.origin, memory: null, restored: null, events: [],
    };
    this.#queue(cam, () => this.#adoptCamera(cam));
  }

  /**
   * Caméra ouverte, du point de vue de ses réglages. `origin` : réglages à rendre ; `changed` : ceux que le
   * composant a changés et pas encore rendus ; `keeps` : le pilote garde les réglages après l'extinction
   * (ordinateur), donc la mémoire durable et le message à la personne ont un sens ; ailleurs (téléphone,
   * système inconnu) la caméra repart d'elle-même en automatique.
   */
  #newCamera(track, caps) {
    const before = track.getSettings ? track.getSettings() : {};
    const origin = originOf(before, caps);
    const host = hostPlatform();
    return { track, caps, before, origin, webcam: null, changed: new Set(), set: {}, chain: Promise.resolve(), pending: 0, strikes: 0, since: null,
      modes: Object.keys(CAMERA_VALUES).filter((m) => origin[m] && (caps[m].includes("manual") || caps[m].includes("single-shot"))),
      keeps: !!host && !host.mobile && host.os !== "Android", id: null, free: null, closed: false };
  }

  /** Réglages demandés l'un après l'autre. */
  #queue(cam, step) {
    cam.pending += 1;
    cam.chain = cam.chain.then(step).catch((e) => this.#noteCamera(`réglages : ${e && e.message ? e.message : e}`)).finally(() => { cam.pending -= 1; });
    return cam.chain;
  }

  /**
   * Avant tout réglage : caméra réservée, puis mémoire lue. Une fiche dit que la caméra n'a pas été rendue
   * (page masquée, fermée, plantée) : ses réglages d'origine sont ceux de la fiche, jamais ceux que la
   * caméra porte, et ils sont rendus d'abord. Sans réservation ni mémoire, rien ne sera changé.
   */
  async #adoptCamera(cam) {
    if (!cam.keeps || !Object.keys(cam.origin).length) return;
    const locks = this._diag && this._diag.locks;
    const refuse = (why) => {
      cam.modes = [];
      cam.webcam = null;
      if (locks) locks.memory = why;
      this._render();
    };
    cam.id = await cameraDigest(cam.before.deviceId);
    if (this._freeing) await this._freeing;
    cam.free = await reserveCamera(cam.id);
    if (!cam.free) { refuse("caméra déjà réglée par une autre page : aucun réglage changé ici"); return; }
    const m = cameraMemory.read();
    let entry = m && m.cams[cam.id];
    let why = "réglages d'une ouverture précédente, rendus d'abord";
    let cut = false;
    if (m && !entry) {
      // Réglages laissés sans fiche : un reste, pas un choix de la personne. Traités comme une fiche due.
      cut = cutElsewhere(cam.before, webcamSettings(cam.caps, hostPlatform()));
      const old = !cut && oldVersionHere() && m.fresh && this._granted && frozenByOldVersion(cam.before, cam.caps);
      if (cut || old) {
        entry = this.#leftover(cam); // null si la caméra n'a pas d'automatique où revenir
        cut = cut && !!entry;
        why = cut ? "réglages d'une réception interrompue ailleurs, rendus d'abord ; gain d'origine perdu" : "réglages laissés par la version d'avant, rendus d'abord";
      }
    }
    if (entry) {
      // Un réglage qui ne porte plus ce que le composant avait posé a été changé depuis par quelqu'un d'autre :
      // laissé tel quel, il devient l'origine.
      const ours = entry.changed.filter((k) => !entry.set[k] || bears(cam.before, entry.set[k]));
      for (const k of ours) { delete cam.origin[CAMERA_VALUES[k]]; Object.assign(cam.origin, originConstraint(entry.origin, k)); }
      cam.changed = new Set(ours);
      cam.set = Object.fromEntries(ours.filter((k) => entry.set[k]).map((k) => [k, entry.set[k]]));
      // Déjà revenus à l'origine (caméra qui se remet seule, départ de page) : rendus, pas « changés ailleurs ».
      const others = entry.changed.filter((k) => !ours.includes(k) && !bears(cam.before, originConstraint(entry.origin, k)));
      cam.left = others.length > 0;
      if (locks) { locks.origin = cam.origin; locks.memory = ours.length ? why : cam.left ? "réglages changés ailleurs depuis : laissés tels quels" : "déjà revenus à l'origine"; }
      if (cam.left) this.#noteCamera(`changés ailleurs depuis, laissés : ${others.join(", ")}`);
      const written = this.#remember(cam);
      if (await this.#releaseCamera(cam) && cut) this.#tellGainLost();
      if (!written) refuse("stockage local refusé par le navigateur : réglages rendus, aucun autre changé");
      this.#checkDebt();
      return;
    }
    if (locks) { locks.origin = cam.origin; locks.memory = "aucun réglage à rendre"; }
    // Mémoire essayée tout de suite : sans elle, une fermeture brutale laisserait la webcam réglée.
    if (!cameraMemory.put(cam.id, null)) refuse("stockage local refusé par le navigateur : aucun réglage changé");
  }

  /** Fiche due d'une caméra trouvée réglée : ses modes manuels sont à rendre en automatique (s'il existe). */
  #leftover(cam) {
    const origin = originOf(cam.before, cam.caps, true);
    const changed = Object.keys(CAMERA_VALUES).filter((k) => cam.before[k] === "manual" && origin[k] === "continuous");
    return !changed.length ? null : { origin, changed, set: Object.fromEntries(changed.map((k) => [k, { [k]: "manual", [CAMERA_VALUES[k]]: cam.before[CAMERA_VALUES[k]] }])) };
  }

  /** Gain d'origine perdu : dit à la personne, jusqu'à ce qu'elle écarte le message. */
  #tellGainLost() {
    this._gainLost = true;
    this._render();
  }

  /** `lock` ou `release`, à la suite des réglages déjà demandés. */
  #applyLocks(action) {
    const cam = this._cam;
    if (!cam || !cam.modes.length || !cam.track.applyConstraints) return;
    const now = performance.now();
    if (action === "lock") {
      cam.since = now;
      this.#queue(cam, () => this.#lockCamera(cam));
      return;
    }
    if (cam.webcam && cam.since !== null && now - cam.since < SETTINGS_TRIAL_MS) {
      cam.strikes += 1;
      if (cam.strikes >= SETTINGS_STRIKES) {
        cam.webcam = null;
        this.#noteCamera(`écran perdu ${cam.strikes} fois juste après la pose et le gain de webcam : abandonnés, l'automatisme sera figé`);
      }
    }
    cam.since = null;
    this.#queue(cam, () => this.#releaseCamera(cam));
  }

  /** Une contrainte demandée à la caméra ; rend vrai si elle est acceptée. Ne lève jamais. */
  async #setCamera(cam, action, c) {
    try {
      await cam.track.applyConstraints({ advanced: [c] });
      const s = cam.track.getSettings();
      this.#noteCamera(`${action} ${JSON.stringify(c)} accepté (lu : ${Object.keys(c).map((k) => s[k]).join(", ")})`);
      return true;
    } catch (e) {
      this.#noteCamera(`${action} ${JSON.stringify(c)} refusé : ${e && e.name}`);
      return false;
    }
  }

  /** Change un réglage, sa valeur d'origine d'abord mise en mémoire. */
  async #changeCamera(cam, c) {
    const [key] = Object.keys(c);
    // Caméra arrêtée entre-temps, page masquée (refus certain) ou réglage impossible à rendre : rien.
    if (cam.track !== this._track || document.visibilityState !== "visible" || cam.origin[key] === undefined) return false;
    const first = !cam.changed.has(key);
    cam.changed.add(key);
    cam.set[key] = c;
    if (cam.keeps && !this.#remember(cam)) { if (first) cam.changed.delete(key); return false; }
    const ok = await this.#setCamera(cam, "lock", c);
    if (ok) {
      // Valeur que la caméra dit porter, arrondie peut-être : c'est elle qu'une ouverture suivante cherchera.
      const cur = cam.track.getSettings();
      cam.set[key] = Object.fromEntries(Object.keys(c).map((k) => [k, cur[k] ?? c[k]]));
      this.#remember(cam);
    } else if (first && document.visibilityState === "visible") {
      // Refusé, mais peut-être appliqué : origine redemandée, et réglage oublié seulement si la caméra la porte.
      await this.#setCamera(cam, "release", originConstraint(cam.origin, key));
      if (bears(cam.track.getSettings(), originConstraint(cam.origin, key))) { cam.changed.delete(key); this.#remember(cam); }
    }
    return ok;
  }

  /** Mémoire mise à l'heure : ce qui reste à rendre, ou plus rien. */
  #remember(cam) {
    if (cam.closed) return false; // réponse tardive : la fiche appartient à l'ouverture suivante
    window[cam.changed.size ? "addEventListener" : "removeEventListener"]("beforeunload", this._onLeave);
    if (!cam.keeps || !cam.id) return true;
    const changed = [...cam.changed];
    const set = Object.fromEntries(changed.filter((k) => cam.set[k]).map((k) => [k, cam.set[k]]));
    return cameraMemory.put(cam.id, changed.length ? { at: Date.now(), origin: cam.origin, set, changed } : null);
  }

  #noteCamera(text) {
    const d = this._diag;
    if (!d || !d.locks.events) return;
    d.locks.events.push(`${((performance.now() - d.t0) / 1000).toFixed(1)} s : ${text}`);
    if (d.locks.events.length > 40) d.locks.events.shift();
  }

  /** Écran accroché : pose et gain de webcam si connus et acceptés, le reste figé à sa valeur courante. */
  async #lockCamera(cam) {
    const tr = cam.track;
    for (const mode of cam.modes) {
      if (tr !== this._track) return;
      const value = CAMERA_VALUES[mode];
      const cur = tr.getSettings();
      if (mode === "exposureMode" && cam.webcam
        && await this.#changeCamera(cam, { exposureMode: "manual", exposureTime: cam.webcam.exposureTime })) {
        // Gain déjà au maximum : non demandé, donc jamais « rendu ».
        if (cam.webcam && cam.webcam.gain !== null && !bears(tr.getSettings(), { exposureCompensation: cam.webcam.gain })) await this.#changeCamera(cam, { exposureCompensation: cam.webcam.gain });
        continue;
      }
      if (cam.caps[mode].includes("manual") && cur[value] !== undefined) await this.#changeCamera(cam, { [mode]: "manual", [value]: cur[value] });
      else if (cam.caps[mode].includes("single-shot")) await this.#changeCamera(cam, { [mode]: "single-shot" });
    }
  }

  /**
   * Réglages changés rendus à leur origine : un seul appel, puis un par un s'il est refusé. Un réglage
   * n'est tenu pour rendu (et oublié de la mémoire) que si la caméra l'a accepté ET si, relue, elle le
   * porte. Rend vrai si plus rien n'est à rendre.
   */
  async #releaseCamera(cam) {
    const keys = [...cam.changed];
    if (keys.length) {
      const accepted = new Set();
      const all = Object.assign({}, ...keys.map((k) => originConstraint(cam.origin, k)));
      if (await this.#setCamera(cam, "release", all)) keys.forEach((k) => accepted.add(k));
      else if (keys.length > 1) for (const k of keys) if (await this.#setCamera(cam, "release", originConstraint(cam.origin, k))) accepted.add(k);
      const cur = cam.track.getSettings();
      for (const k of accepted) if (isOrigin(cur, cam.origin, k)) cam.changed.delete(k);
      this.#remember(cam);
      if (cam.changed.size) this.#noteCamera(`pas encore rendus : ${[...cam.changed].join(", ")}`);
    }
    if (this._diag && this._diag.locks.events) this._diag.locks.restored = cam.changed.size === 0;
    return cam.changed.size === 0;
  }

  /**
   * Webcam qui attend encore ses réglages : message et bouton tant qu'aucune caméra ne tourne ici, jusqu'à
   * leur retour confirmé ou jusqu'à ce que la personne écarte le message. Une caméra réglée en ce moment par
   * une autre page, ou débranchée, n'est pas signalée.
   */
  async #checkDebt() {
    const m = cameraMemory.read();
    if (m && m.stale) cameraMemory.put("", null); // fiches trop vieilles ou illisibles : retirées
    let due = m ? Object.keys(m.cams).filter((id) => !m.cams[id].dismissed) : [];
    if (due.length) {
      try {
        const held = navigator.locks ? (await navigator.locks.query()).held.map((l) => l.name) : [];
        due = due.filter((id) => !held.includes(`vorqalux-camera-${id}`));
        const present = await this.#presentCameras();
        if (present) due = due.filter((id) => present.has(id));
      } catch { /* dans le doute, signalé */ }
    }
    const debt = due.length > 0;
    if (!debt) this._debtWhy = null;
    if (debt === this._debt) return;
    this._debt = debt;
    this._render();
  }

  /** « Ne plus afficher » : message écarté, fiche gardée ; la prochaine ouverture rend quand même la caméra. */
  #dismissDebt(ev, btn) {
    if (!this.#trusted(ev, btn) || this._repairing) return;
    const m = cameraMemory.read();
    for (const [id, entry] of Object.entries(m ? m.cams : {})) cameraMemory.put(id, { ...entry, dismissed: true });
    this._debt = false;
    this._debtWhy = null;
    this._render();
  }

  /** Caméras branchées (empreinte vers identifiant), ou null si le navigateur ne les nomme pas encore. */
  async #presentCameras() {
    const list = (await navigator.mediaDevices.enumerateDevices()).filter((i) => i.kind === "videoinput");
    if (!list.length || list.some((i) => !i.deviceId)) return null;
    return new Map(await Promise.all(list.map(async (i) => [await cameraDigest(i.deviceId), i.deviceId])));
  }

  /**
   * « Rendre ses réglages à la caméra », sur un vrai clic : la caméra est rouverte sans aperçu ni décodage,
   * ses réglages sont rendus et relus, elle est éteinte (RESTORE_MS au plus après son ouverture). Une caméra qui
   * ne s'ouvre pas n'empêche pas d'essayer les suivantes ; le motif est dit à la personne.
   */
  async #repairCamera(ev, btn) {
    if (!this.#trusted(ev, btn) || this._running || this._repairing || this._state === "opening") return;
    this._repairing = true;
    const had = this._debt;
    let why = null;
    let left = false;
    this._debtWhy = null;
    this._render();
    let aborted = false; // page masquée ou quittée, élément retiré
    let stream = null;
    const off = () => { if (stream) stream.getTracks().forEach((t) => t.stop()); };
    const stop = () => { aborted = true; off(); };
    const run = async () => {
      const m = cameraMemory.read();
      const present = await this.#presentCameras();
      for (const id of Object.keys(m ? m.cams : {})) {
        const deviceId = present && present.get(id);
        if ((present && !deviceId) || aborted) continue;
        try {
          stream = await navigator.mediaDevices.getUserMedia({ audio: false, video: deviceId ? { deviceId: { exact: deviceId } } : true });
        } catch (e) {
          why = why || cameraErrorText(this._t, e);
          this.#noteCamera(`rétablissement : caméra non ouverte, ${e && e.name}`);
          continue;
        }
        const [track] = stream.getVideoTracks();
        if (!aborted && document.visibilityState === "visible") {
          const cam = this.#newCamera(track, track.getCapabilities ? track.getCapabilities() || {} : {});
          await within(this.#queue(cam, () => this.#adoptCamera(cam)), RESTORE_MS, null);
          if (cam.changed.size) why = why || this._t.debtAgain;
          else if (cam.left) left = true;
          cam.closed = true;
          if (cam.free) this._freeing = cam.free();
        }
        off();
      }
    };
    const restoring = { stop, done: null };
    restoring.done = run().catch((e) => this.#noteCamera(`rétablissement : ${e && e.name}`)).then(() => {
      stop();
      this._repairing = false;
      if (this._restoring === restoring) this._restoring = null;
    });
    this._restoring = restoring;
    await restoring.done;
    await this.#checkDebt();
    if (this._debt) this._debtWhy = why || this._t.debtAgain;
    if (had && !this._debt && !this._running && this._state !== "opening" && this._state !== "received") this._message = { text: left ? this._t.debtLeft : this._t.debtDone, ok: true };
    this._render();
  }

  /** Relevé périodique du diagnostic (une ligne, valeurs cumulées depuis l'ouverture). */
  #sample() {
    const d = this._diag;
    const st = this._status;
    const t = performance.now() - d.t0;
    if (t < d.nextSample || !st || !st.states) return;
    const cur = this._track && this._track.getSettings ? this._track.getSettings() : {};
    const luma = d.luma[3] ? d.luma.slice(0, 3).map((v) => Math.round(v / d.luma[3])) : null;
    const s = readingSums(st);
    d.samples.push({ sums: s, shown: this._shown, advice: d.advice, line: [Math.round(t / 1000), d.processed, d.skipped, st.states.seen, st.states.span, s.read, s.blocks,
      st.file ? st.file.symbols_useful : 0, ...(luma || ["-", "-", "-"]),
      cur.exposureTime ?? "-", cur.exposureCompensation ?? "-"].join(" ") });
    d.advice = new Set();
    d.lastLuma = luma;
    d.luma = [0, 0, 0, 0];
    if (d.samples.length > MAX_SAMPLES) {
      // Une ligne sur deux jetée : ses conseils passent à la suivante.
      d.samples = d.samples.filter((v, i, all) => {
        if (i % 2 === 1) for (const a of all[i - 1].advice) v.advice.add(a);
        return i % 2 === 1;
      });
      d.sampleMs *= 2;
    }
    d.nextSample = t + d.sampleMs;
  }

  /** Lignes du relevé ; dernières colonnes : moyennes depuis la ligne GARDÉE d'avant, pour juger la visée (échelle,
   * erreur sur les cellules de référence du type robuste, rangées propres, résidu géométrique en pixels), puis niveau de lecture
   * affiché à cet instant et conseils parus depuis la ligne d'avant (`near` : « Éloignez » ; `far` : « Rapprochez »). */
  #sampleRows() {
    const zero = { cells: 0, agreeing: 0, frames: 0, scale: 0, clean: 0, rms: 0 };
    const per = (v, n) => (n > 0 ? Math.round((v / n) * 1000) / 1000 : "-");
    return this._diag.samples.map(({ sums: s, line, shown, advice }, i, all) => {
      const b = i ? all[i - 1].sums : zero;
      const p = b.frames <= s.frames ? b : zero;
      const c = b.type === s.type && b.cells <= s.cells ? b : zero;
      const n = s.frames - p.frames, m = s.cells - c.cells;
      return [line, per(s.scale - p.scale, n), per(m - (s.agreeing - c.agreeing), m), per(s.clean - p.clean, n), per(s.rms - p.rms, n),
        shown || "-", [...advice].join("+") || "-"].join(" ");
    });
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
    // Worker occupé et place d'attente prise : image non convertie, donc sautée.
    if (this._grabbing || (this._busy && this._waiting)) { this.#skip("grab"); return; }
    const v = this._video;
    if (!v.videoWidth || !v.videoHeight) return;
    if (this._path === "callback") {
      this._grabbing = true;
      createImageBitmap(v).then((bmp) => {
        this._grabbing = false;
        this.#offer({ kind: "bitmap", frame: bmp, ts }, [bmp], () => bmp.close());
      }).catch(() => { this._grabbing = false; });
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

  /**
   * Passe l'image au moteur s'il est libre ; sinon elle attend, seule, à la place de celle qui attendait
   * (sautée). Un décodage un peu plus long que l'intervalle entre deux images n'en perd donc aucune.
   */
  #offer(m, transfer, discard) {
    if (!this._running || !this._engine) { discard(); return; }
    const old = this._waiting;
    if (old) {
      this._waiting = null;
      old.discard();
      this._dropSince += old.m.dropped; // pertes d'avant l'image remplacée
      this.#skip("replaced");
    }
    m.dropped = this._dropSince;
    this._dropSince = 0;
    if (this._busy) { this._waiting = { m, transfer, discard }; return; }
    this.#send(m, transfer);
  }

  #send(m, transfer) {
    this._busy = true;
    this._sentAt = performance.now();
    this._seq += 1;
    m.t = "frame";
    m.sid = this._sid;
    m.seq = this._seq;
    this._diag.sent += 1;
    this._engine.post(m, transfer);
  }

  /** Worker libéré : l'image en attente part aussitôt. */
  #sendWaiting() {
    const w = this._waiting;
    if (!w || this._busy) return;
    this._waiting = null;
    if (!this._running || !this._engine) { w.discard(); return; }
    this._diag.waited += 1;
    this.#send(w.m, w.transfer);
  }

  #skip(cause) {
    this._diag.skipped += 1;
    this._diag.skips[cause] += 1;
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
    if (this._waiting) { this._waiting.discard(); this._waiting = null; }
    if (this._stream) this.#stopCamera(this._stream, reason);
    this._stream = null;
    this._track = null;
    this._cam = null;
    this._mediaBase = null;
    this._video.srcObject = null;
    this._stage.classList.remove("live");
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

  /**
   * Éteint la caméra, tout de suite si rien n'y a été changé ; sinon après avoir rendu ses réglages
   * (RESTORE_MS au plus). Page quittée : rétablissement demandé sans être attendu. Ce qui n'a pas pu être
   * rendu reste en mémoire, et la page le dit.
   */
  #stopCamera(stream, reason) {
    const cam = this._cam;
    const tr = this._track;
    if (this._diag && tr && tr.getSettings) this._diag.settings = publicSettings(tr.getSettings());
    const stop = () => stream.getTracks().forEach((t) => t.stop());
    const free = () => { window.removeEventListener("beforeunload", this._onLeave); if (cam) { cam.closed = true; if (cam.free) this._freeing = cam.free(); } };
    if (!cam || (!cam.pending && !cam.changed.size)) { stop(); free(); return; }
    if (reason === "pagehide") { this.#releaseCamera(cam).catch(() => {}).then(free); stop(); return; }
    if (tr.readyState !== "live") { // débranchée ou reprise par le système
      stop();
      free();
      Promise.resolve(this._freeing).then(() => this.#checkDebt());
      return;
    }
    const back = this.#queue(cam, () => this.#releaseCamera(cam));
    const restoring = { stop, done: null };
    restoring.done = within(back, RESTORE_MS, null).then(async () => {
      if (cam.changed.size && this._diag && this._diag.locks.events) this._diag.locks.restored = false;
      stop();
      free();
      if (this._freeing) await this._freeing;
      if (this._restoring === restoring) this._restoring = null;
      await this.#checkDebt();
      this.#renderDiag();
    });
    this._restoring = restoring;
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
    if (err && err.unsupported) {
      this._setState("unsupported");
      this._emit("vorqalux-error", { where, message });
      this._render();
      return;
    }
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
    // Téléphone tenu droit : aperçu plus haut (feuille de style), sans effet quand les actions sont à côté.
    this._stage.classList.toggle("portrait", this._video.videoHeight > this._video.videoWidth);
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
      skips: { replaced: 0, grab: 0 }, waited: 0, slow: 0, verySlow: 0,
      samples: [], sampleMs: SAMPLE_MS, nextSample: SAMPLE_MS, luma: [0, 0, 0, 0], lastLuma: null, advice: new Set(),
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
        processed: d.processed, skipped: d.skipped, skippedReplaced: d.skips.replaced, skippedBeforeConversion: d.skips.grab,
        sentAfterWaiting: d.waited, refused: d.refused, lostBeforeReceptionEstimate: d.lostEstimate,
        lastRefusal: d.lastRefusal, luma10_50_90: d.lastLuma,
      },
      // Quantiles sur les KEEP_TIMINGS dernières images ; dépassements sur toutes.
      decodeMs: { window: Math.min(d.processed, KEEP_TIMINGS), over33: d.slow, over67: d.verySlow, total: q(d.totals), copy: q(d.copies), stages: Object.fromEntries(STAGES.map((n, i) => [n, q(d.stages[i])])) },
      durationS: r1((performance.now() - d.t0) / 1000), completeS: d.completeMs == null ? null : r1(d.completeMs / 1000),
      // Étapes (ms depuis l'ouverture de la caméra) et cadences sur le temps caméra allumée.
      timelineMs: { ...d.marks },
      rates: { cameraOnS: r1(runS), receivedPerS: runS > 0 ? r1(d.received / runS) : null,
        decodedPerS: runS > 0 ? r1(d.processed / runS) : null },
      saves: d.saves,
      stopReason: d.stopReason, resumes: d.resumes, moduleMemoryMiB: d.memory == null ? null : r1(d.memory / 1048576),
      samples: { columns: SAMPLE_COLUMNS, rows: this.#sampleRows() },
      receiver: st ? { phase: st.phase, frames: st.frames, signal: st.signal, states: st.states, transport: st.transport, file,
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
    const live = LIVE_STATES.has(s);
    this._bar.hidden = !live;
    // Webcam que ce composant règle ou va régler : dit sous l'aperçu, pendant toute la réception.
    this._keep.textContent = T.keepNote;
    this._keep.hidden = !(live && this._cam && this._cam.keeps && this._cam.modes.length);
    this._stopBtn.textContent = T.stop;
    this._stopBtn.hidden = !(live && s !== "verifying");
    const q = s === "question" && st ? st.question : null;
    const tb = s === "too_big" && st ? st.too_big : null;
    const key = [s, lang, q ? q.seq : "", tb ? tb.manifest_id : "", this._message ? this._message.text : "",
      this._file ? String(this._file.saved) : "", !!this._saving, this._confirmDiscard, this._lowRes ? this._lowRes.join("x") : "", this._debt, this._repairing, this._debtWhy, this._gainLost,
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
      opening: T.opening, searching: locked ? T.found : T.searching, question: T.found,
      too_big: T.searching, receiving: T.receiving, verifying: T.verifying,
    }[s] || "";
    if (this._barText.textContent !== bar) this._barText.textContent = bar;
    // Région vivante : une annonce par changement (état, « Écran trouvé », message).
    const m = this._message ? this._message.text : "";
    const d = this._file && this._file.delivered;
    const received = this._saving ? T.savingTitle : m || (d ? (d.kind === "link" ? T.linkTitle : T.textTitle) : T.received);
    const debt = LIVE_STATES.has(s) ? "" : (this._debt ? ` ${this._debtWhy || T.debt}` : "") + (this._gainLost ? ` ${T.gainLost}` : "");
    const announce = (({ received, stopped: m, denied: m, error: m || T.failed, idle: m, question: T.askTitle }[s] || bar) + debt).trim();
    if (announce && announce !== this._liveText) {
      this._liveText = announce;
      this._live.textContent = announce;
    }
    // Qualité de lecture : ligne présente dès que l'écran est trouvé, puis gardée (l'aperçu ne bouge pas).
    const level = this._gauge.level;
    this._read.hidden = !(s === "receiving" || (s === "searching" && locked));
    const line = level ? T.read[level] : "";
    this._aim.hidden = !(s === "searching" || s === "too_big") || (!this._read.hidden && !!line);
    // Chaque conseil est dit aux lecteurs d'écran, une fois par réception ; les autres niveaux jamais.
    const advice = level === "far" || level === "near";
    if (advice && !this._read.hidden && !this._said.has(level)) {
      this._said.add(level);
      this._live.textContent = line;
    }
    if (this._read.textContent !== line) this._read.textContent = line;
    // Pour le diagnostic : ce que la personne voit, et les conseils parus depuis la dernière ligne du relevé.
    this._shown = this._read.hidden ? null : level;
    if (this._diag && advice && !this._read.hidden) this._diag.advice.add(level);
    this._read.className = `read ${advice || level === "lost" ? "poor" : level || ""}`.trim();
    // Faible résolution : « Rapprochez-vous » se tait dès l'accroche, la ligne de lecture juge alors la distance.
    const low = this._panel.querySelector(".low");
    if (low && low.hidden !== locked) low.hidden = locked;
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
    const low = this._lowRes ? `<p class="err low">${esc(T.lowRes(this._lowRes[0], this._lowRes[1]))}</p>` : "";
    let h = "";
    switch (s) {
      case "idle":
        h = `<h2>${esc(T.title)}</h2><p>${esc(T.intro)}</p><div class="actions"><button type="button" data-act="open">${esc(T.open)}</button></div>${msg}`;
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
          h = `<h2>${esc(T.textTitle)}</h2><div class="delivered"><div class="text short" dir="auto" tabindex="0" role="region" aria-label="${esc(T.textTitle)}"></div>`
            + `<button type="button" class="link" data-act="unfold" aria-expanded="false" hidden>${esc(T.unfold)}</button>${d.cut ? `<p>${esc(T.textLong)}</p>` : ""}`
            + `<div class="actions"><button type="button" data-act="copy-received">${esc(T.copyText)}</button></div><p class="err problem" hidden></p></div>`;
        } else {
          h = `<h2>${esc(T.linkTitle)}</h2><div class="delivered"><p class="label">${esc(T.linkSite)}</p><p class="host" dir="ltr"></p>`
            + `<p class="label">${esc(T.linkAddress)}</p><p class="url" dir="ltr"></p><p>${esc(T.linkCheck)}</p>`
            + `<div class="actions"><button type="button" data-act="open-link">${esc(T.openLink)}</button>`
            + `<button type="button" class="secondary" data-act="copy-received">${esc(T.copyAddress)}</button></div><p class="err problem" hidden></p></div>`;
        }
        if (f) {
          // Une seule action principale : copier ou ouvrir ce qui est arrivé, sinon enregistrer le fichier.
          const save = `<button type="button"${d ? ' class="secondary"' : ""} data-act="save">${esc(T.save)}</button>`;
          h += `<p><bdi>${esc(f.info.name)}</bdi>, ${esc(size(f.info.size))}</p><p>${esc(d ? T.keepFile : T.receivedLine)}</p>`;
          if (this._confirmDiscard) {
            // Le bouton qui perd le fichier vient sous l'explication, jamais à la place de celui qu'on vient de cliquer.
            const dl = f.saved === "download";
            h += `<div class="actions">${save}</div><p class="${dl ? "" : "err"}">${esc(dl ? T.discardAskDownload : T.discardAsk)}</p>`
              + `<div class="actions"><button type="button" class="secondary" data-act="discard">${esc(dl ? T.another : T.discardConfirm)}</button></div>`;
          } else {
            h += `<div class="actions">${save}<button type="button" class="secondary" data-act="another">${esc(T.another)}</button></div>${msg}`;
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
    // Webcam qui attend ses réglages : dit sous l'action de l'écran (qui ne bouge pas), sauf caméra en marche ou enregistrement en cours.
    if (this._debt && !LIVE_STATES.has(s) && !this._saving) {
      h += `<div class="debt"><p class="err">${esc(T.debt)}</p>${this._debtWhy ? `<p class="err why">${esc(this._debtWhy)}</p>` : ""}<div class="actions"><button type="button" class="secondary" data-act="restore-camera"${this._repairing ? " disabled" : ""}>`
        + `${esc(this._repairing ? T.debtBusy : T.debtFix)}</button>`
        + `<button type="button" class="link" data-act="dismiss-debt"${this._repairing ? " disabled" : ""}>${esc(T.debtHide)}</button></div></div>`;
    }
    if (this._gainLost && !this._saving && (!LIVE_STATES.has(s) || s === "searching")) {
      h += `<div class="debt"><p class="err">${esc(T.gainLost)}</p><div class="actions"><button type="button" class="link" data-act="dismiss-gain">${esc(T.debtHide)}</button></div></div>`;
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
    on("restore-camera", (e, b) => this.#repairCamera(e, b));
    on("dismiss-debt", (e, b) => this.#dismissDebt(e, b));
    on("dismiss-gain", (e, b) => { if (this.#trusted(e, b)) { this._gainLost = false; this._render(); } });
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

  /** Texte plus long que son cadre : « Tout afficher », revu dès que la largeur change (rotation, fenêtre, zoom). */
  #foldText() {
    const text = this._panel.querySelector(".text.short");
    if (text) this._panel.querySelector('[data-act="unfold"]').hidden = text.scrollHeight <= text.clientHeight + 1;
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
      const text = box.querySelector(".text"), more = box.querySelector('[data-act="unfold"]');
      text.textContent = d.shown;
      this.#foldText();
      if (this._ro) this._ro.observe(text);
      more.addEventListener("click", () => {
        const open = !text.classList.toggle("short");
        more.setAttribute("aria-expanded", String(open));
        more.textContent = open ? this._t.fold : this._t.unfold;
      });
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
export { createEngine, containRect, percentOf, deliveredView, openable, LockPolicy, ReadingGauge, mirrored, webcamSettings, originOf, frozenByOldVersion, cutElsewhere, cleanDebt, originConstraint, isOrigin, WASM_PROBES, publicSettings, saveWay };
