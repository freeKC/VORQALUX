// Scènes animées des pages intérieures (cas d'usage, technologie, plateformes, entreprises,
// développeurs) : un seul moteur, paramétré par le catalogue SCENES ci-dessous. Même langage que la
// scène du bandeau : un appareil émet, des particules de lumière suivent des faisceaux, l'appareil
// qui reçoit recompose le fichier, puis une coche le valide.
//
// Sécurité photosensible : aucune variation brusque. Cellules qui « respirent » sur 3 à 7 s, à faible
// amplitude ; tuiles du fichier en fondu ; coche en 0,7 s ; jamais plus de trois variations par
// seconde sur une grande surface. Deux scènes au plus tournent à la fois (les plus visibles) ; les
// autres montrent une image fixe. Tout s'arrête hors écran, onglet masqué, quand data-motion vaut
// « off » (bouton pause, « réduire les animations », émission en cours du composant) ; sans
// JavaScript, le dessin SVG de repli reste affiché.
(function () {
  "use strict";
  var figs = document.querySelectorAll(".anim-scene[data-scene]");
  if (!figs.length || !document.createElement("canvas").getContext) { return; }
  var d = document.documentElement;
  var MAX_RUNNING = 2;

  // Catalogue : appareils (type, centre x et y en fraction de la largeur et de la hauteur, taille s
  // en fraction de la hauteur), puis trajets de l'émetteur vers chaque récepteur.
  var SCENES = {
    "pc-phone": { devs: [{ t: "monitor", x: 0.3, y: 0.5, s: 0.56 }, { t: "phone", x: 0.78, y: 0.52, s: 0.74 }], from: 0, to: [1] },
    "phone-phone": { devs: [{ t: "phone", x: 0.24, y: 0.52, s: 0.74, emit: true }, { t: "phone", x: 0.78, y: 0.52, s: 0.74 }], from: 0, to: [1] },
    "phone-webcam": { devs: [{ t: "phone", x: 0.22, y: 0.52, s: 0.74, emit: true }, { t: "laptop", x: 0.7, y: 0.56, s: 0.56 }], from: 0, to: [1] },
    "web-phone": { devs: [{ t: "browser", x: 0.32, y: 0.5, s: 0.6 }, { t: "phone", x: 0.8, y: 0.52, s: 0.74 }], from: 0, to: [1] },
    "kiosk-phone": { devs: [{ t: "kiosk", x: 0.28, y: 0.5, s: 0.8 }, { t: "phone", x: 0.7, y: 0.42, s: 0.5 }, { t: "phone", x: 0.88, y: 0.62, s: 0.5 }], from: 0, to: [1, 2] },
    "airgap-phone": { devs: [{ t: "workstation", x: 0.3, y: 0.5, s: 0.56 }, { t: "phone", x: 0.78, y: 0.52, s: 0.74 }], from: 0, to: [1] },
    "one-to-many": { devs: [{ t: "monitor", x: 0.5, y: 0.25, s: 0.38 }, { t: "phone", x: 0.14, y: 0.72, s: 0.36 }, { t: "phone", x: 0.38, y: 0.75, s: 0.36 },
      { t: "laptop", x: 0.64, y: 0.76, s: 0.3 }, { t: "phone", x: 0.88, y: 0.72, s: 0.36 }], from: 0, to: [1, 2, 3, 4] },
    "glasses": { devs: [{ t: "monitor", x: 0.3, y: 0.5, s: 0.56 }, { t: "glasses", x: 0.76, y: 0.66, s: 0.38 }], from: 0, to: [1] },
    "headset": { devs: [{ t: "monitor", x: 0.3, y: 0.5, s: 0.56 }, { t: "headset", x: 0.76, y: 0.66, s: 0.38 }], from: 0, to: [1] },
  };

  var col = {};
  function css(name, fb) { var v = getComputedStyle(d).getPropertyValue(name).trim(); return v || fb; }
  function readColors() {
    col.a = css("--scene-a", "#43DDFF"); col.b = css("--scene-b", "#9274FF"); col.ink = css("--scene-ink", "#FFFFFF");
    col.ok = css("--scene-ok", "#59D5B0"); col.panel = css("--scene-panel", "#06121E"); col.warn = css("--warning", "#D99A45");
    col.light = d.getAttribute("data-theme") === "light";
  }
  // Couleurs : composantes lues une fois par teinte, opacité arrondie au centième (moins de chaînes).
  var rgbCache = {};
  function rgba(hex, a) {
    var base = rgbCache[hex];
    if (!base) {
      var h = hex.replace("#", "");
      if (h.length === 3) { h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2]; }
      var n = parseInt(h, 16);
      base = rgbCache[hex] = "rgba(" + (n >> 16 & 255) + "," + (n >> 8 & 255) + "," + (n & 255) + ",";
    }
    return base + (Math.round(a * 100) / 100) + ")";
  }
  function rnd(a, b) { return a + Math.random() * (b - a); }
  function lerp(a, b, t) { return a + (b - a) * t; }
  function motionOn() { return d.getAttribute("data-motion") === "on"; }
  function rr(c, x, y, w, h, r) {
    c.beginPath(); c.moveTo(x + r, y); c.arcTo(x + w, y, x + w, y + h, r); c.arcTo(x + w, y + h, x, y + h, r);
    c.arcTo(x, y + h, x, y, r); c.arcTo(x, y, x + w, y, r); c.closePath();
  }
  var sprite = document.createElement("canvas");
  (function () {
    sprite.width = sprite.height = 32;
    var g = sprite.getContext("2d"), gr = g.createRadialGradient(16, 16, 0, 16, 16, 16);
    gr.addColorStop(0, "rgba(255,255,255,1)"); gr.addColorStop(0.25, "rgba(255,255,255,0.55)"); gr.addColorStop(1, "rgba(255,255,255,0)");
    g.fillStyle = gr; g.fillRect(0, 0, 32, 32);
  })();

  // Géométrie d'un appareil : cadre dessiné, surface d'écran (cellules ou document), objectif.
  function geom(dv, W, H) {
    var s = dv.s * H, x = dv.x * W, y = dv.y * H, g = { t: dv.t, x: x, y: y, s: s };
    switch (dv.t) {
      case "monitor": case "workstation":
        g.w = s * 1.6; g.h = s; g.scr = { x: x - g.w / 2 + 4, y: y - g.h / 2 + 4, w: g.w - 8, h: g.h - 8 }; break;
      case "browser":
        g.w = s * 1.7; g.h = s * 1.05; g.scr = { x: x - g.w / 2 + 4, y: y - g.h / 2 + g.h * 0.18, w: g.w - 8, h: g.h * 0.78 }; break;
      case "kiosk":
        g.w = s * 0.7; g.h = s * 0.62; g.y0 = y - s * 0.2; g.scr = { x: x - g.w / 2 + 4, y: g.y0 - g.h / 2 + 4, w: g.w - 8, h: g.h - 8 }; break;
      case "laptop":
        g.w = s * 1.5; g.h = s * 0.95; g.lens = { x: x, y: y - g.h / 2 + 5 };
        g.doc = { x: x - g.w * 0.16, y: y - g.h * 0.22, w: g.w * 0.32, h: g.h * 0.5 }; break;
      case "phone":
        g.h = s; g.w = s * 0.5; g.lens = { x: x, y: y - g.h / 2 + g.h * 0.075 };
        g.scr = { x: x - g.w / 2 + g.w * 0.12, y: y - g.h / 2 + g.h * 0.16, w: g.w * 0.76, h: g.h * 0.7 };
        g.doc = { x: x - g.w * 0.26, y: y - g.h * 0.16, w: g.w * 0.52, h: g.h * 0.38 }; break;
      case "glasses":
        g.w = s * 1.6; g.h = s * 0.5; g.lens = { x: x, y: y };
        g.doc = { x: x - s * 0.24, y: y - s * 1.15, w: s * 0.48, h: s * 0.56 }; break;
      case "headset":
        g.w = s * 1.5; g.h = s * 0.8; g.lens = { x: x, y: y };
        g.doc = { x: x - s * 0.24, y: y - s * 1.2, w: s * 0.48, h: s * 0.56 }; break;
    }
    return g;
  }

  function drawDevice(c, g) {
    c.lineWidth = 2; c.lineJoin = "round"; c.lineCap = "round";
    var edge = rgba(col.ink, col.light ? 0.7 : 0.65), accent = rgba(col.a, 0.85), fill = rgba(col.panel, col.light ? 0.92 : 0.9);
    var x = g.x, y = g.y;
    if (g.t === "monitor" || g.t === "workstation" || g.t === "browser") {
      rr(c, x - g.w / 2, y - g.h / 2, g.w, g.h, 8); c.fillStyle = fill; c.fill(); c.strokeStyle = accent; c.stroke();
      if (g.t === "browser") {
        c.strokeStyle = edge; c.lineWidth = 1.2; c.beginPath(); c.moveTo(x - g.w / 2, y - g.h / 2 + g.h * 0.14); c.lineTo(x + g.w / 2, y - g.h / 2 + g.h * 0.14); c.stroke();
        for (var i = 0; i < 3; i++) { c.beginPath(); c.arc(x - g.w / 2 + 10 + i * 8, y - g.h / 2 + g.h * 0.07, 2, 0, 6.3); c.stroke(); }
      } else {
        c.strokeStyle = edge; c.beginPath(); c.moveTo(x, y + g.h / 2); c.lineTo(x, y + g.h * 0.64);
        c.moveTo(x - g.w * 0.16, y + g.h * 0.64); c.lineTo(x + g.w * 0.16, y + g.h * 0.64); c.stroke();
      }
      if (g.t === "workstation") {
        // Prise réseau débranchée, barrée : poste tenu hors réseau.
        var px = x - g.w * 0.38, py = y + g.h * 0.64, u = g.s * 0.09;
        c.strokeStyle = edge; c.lineWidth = 1.6; c.strokeRect(px - u, py - u * 0.7, u * 2, u * 1.4);
        c.strokeStyle = rgba(col.warn, 0.95); c.lineWidth = 2;
        c.beginPath(); c.moveTo(px - u * 1.5, py - u * 1.3); c.lineTo(px + u * 1.5, py + u * 1.3); c.moveTo(px + u * 1.5, py - u * 1.3); c.lineTo(px - u * 1.5, py + u * 1.3); c.stroke();
      }
    } else if (g.t === "kiosk") {
      var y0 = g.y0;
      rr(c, x - g.w / 2, y0 - g.h / 2, g.w, g.h, 6); c.fillStyle = fill; c.fill(); c.strokeStyle = accent; c.stroke();
      c.strokeStyle = edge; c.beginPath(); c.moveTo(x, y0 + g.h / 2); c.lineTo(x, y + g.s * 0.45);
      c.moveTo(x - g.w * 0.3, y + g.s * 0.45); c.lineTo(x + g.w * 0.3, y + g.s * 0.45); c.stroke();
    } else if (g.t === "phone") {
      rr(c, x - g.w / 2, y - g.h / 2, g.w, g.h, g.w * 0.16); c.fillStyle = fill; c.fill(); c.strokeStyle = edge; c.stroke();
      c.beginPath(); c.arc(g.lens.x, g.lens.y, Math.max(2, g.w * 0.07), 0, 6.3); c.strokeStyle = accent; c.lineWidth = 1.5; c.stroke();
    } else if (g.t === "laptop") {
      rr(c, x - g.w / 2, y - g.h / 2, g.w, g.h * 0.82, 6); c.fillStyle = fill; c.fill(); c.strokeStyle = edge; c.stroke();
      c.beginPath(); c.moveTo(x - g.w * 0.58, y + g.h * 0.42); c.lineTo(x + g.w * 0.58, y + g.h * 0.42);
      c.lineTo(x + g.w / 2, y + g.h * 0.32); c.lineTo(x - g.w / 2, y + g.h * 0.32); c.closePath(); c.stroke();
      c.beginPath(); c.arc(g.lens.x, g.lens.y, 2.4, 0, 6.3); c.strokeStyle = accent; c.lineWidth = 1.5; c.stroke();
    } else if (g.t === "glasses") {
      c.strokeStyle = edge; var r = g.w * 0.2;
      c.beginPath(); c.ellipse(x - g.w * 0.25, y, r, r * 0.7, 0, 0, 6.3); c.stroke();
      c.beginPath(); c.ellipse(x + g.w * 0.25, y, r, r * 0.7, 0, 0, 6.3); c.stroke();
      c.beginPath(); c.moveTo(x - g.w * 0.05, y - 2); c.quadraticCurveTo(x, y - 7, x + g.w * 0.05, y - 2);
      c.moveTo(x - g.w * 0.45, y - 3); c.lineTo(x - g.w * 0.62, y - 6); c.moveTo(x + g.w * 0.45, y - 3); c.lineTo(x + g.w * 0.62, y - 6); c.stroke();
      c.beginPath(); c.arc(x, y - 4, 2.2, 0, 6.3); c.strokeStyle = accent; c.lineWidth = 1.5; c.stroke();
    } else if (g.t === "headset") {
      rr(c, x - g.w / 2, y - g.h / 2, g.w, g.h, g.h * 0.35); c.fillStyle = fill; c.fill(); c.strokeStyle = edge; c.stroke();
      c.strokeStyle = accent; c.lineWidth = 1.5;
      c.beginPath(); c.arc(x - g.w * 0.22, y, g.h * 0.14, 0, 6.3); c.stroke();
      c.beginPath(); c.arc(x + g.w * 0.22, y, g.h * 0.14, 0, 6.3); c.stroke();
    }
    if (g.doc && !g.emit) {
      c.strokeStyle = rgba(col.ink, 0.3); c.lineWidth = 1.1;
      rr(c, g.doc.x - 4, g.doc.y - 5, g.doc.w + 8, g.doc.h + 10, 5); c.stroke();
    }
  }

  function Scene(fig) {
    this.fig = fig;
    this.def = SCENES[fig.getAttribute("data-scene")];
    this.canvas = fig.querySelector("canvas");
    this.ctx = this.canvas.getContext("2d");
    this.layer = document.createElement("canvas");
    this.ratio = 0; this.running = false; this.quality = 1; this.clock = 0; this.times = [];
    this.layout();
  }
  Scene.prototype.layout = function () {
    var r = this.canvas.getBoundingClientRect();
    var W = this.W = Math.max(1, r.width), H = this.H = Math.max(1, r.height);
    var dpr = this.dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.canvas.width = this.layer.width = Math.round(W * dpr);
    this.canvas.height = this.layer.height = Math.round(H * dpr);
    var def = this.def, self = this;
    this.g = def.devs.map(function (dv) { var g = geom(dv, W, H); g.emit = !!dv.emit || dv.t === "monitor" || dv.t === "workstation" || dv.t === "browser" || dv.t === "kiosk"; return g; });
    var src = this.g[def.from];
    // Cellules de l'écran émetteur.
    this.cells = [];
    var sc = src.scr, cols = Math.max(5, Math.min(16, Math.round(sc.w / 13))), rows = Math.max(4, Math.min(10, Math.round(sc.h / 13)));
    for (var j = 0; j < rows; j++) {
      for (var i = 0; i < cols; i++) {
        this.cells.push({ x: sc.x + 2 + i * (sc.w - 4) / cols, y: sc.y + 2 + j * (sc.h - 4) / rows, w: (sc.w - 4) / cols * 0.66, h: (sc.h - 4) / rows * 0.66,
          w0: rnd(0.9, 2.1), p: rnd(0, 6.28), hue: Math.random() < 0.6 ? 0 : 1 });
      }
    }
    // Faisceaux et récepteurs.
    this.beams = []; this.rx = [];
    def.to.forEach(function (ti, n) {
      var g = self.g[ti], tiles = [];
      var dd = g.doc, tc = 3, tr = 4;
      for (var a = 0; a < tr; a++) { for (var b = 0; b < tc; b++) { tiles.push({ x: dd.x + b * dd.w / tc, y: dd.y + a * dd.h / tr, w: dd.w / tc - 1.5, h: dd.h / tr - 1.5, a: 0, on: false }); } }
      self.rx.push({ g: g, tiles: tiles, done: 0, hits: 0, phase: "fill", t: n * 0.9 });
      var k = def.to.length > 2 ? 3 : 6;
      for (var m = 0; m < k; m++) {
        var u = k === 1 ? 0.5 : m / (k - 1);
        var sx = sc.x + sc.w * (0.25 + 0.5 * ((m * 5) % k) / k), sy = sc.y + sc.h * (0.2 + 0.6 * u);
        var cx = lerp(sx, g.lens.x, 0.5), cy = lerp(sy, g.lens.y, 0.3) + (u - 0.5) * sc.h * 0.9;
        self.beams.push({ sx: sx, sy: sy, cx: cx, cy: cy, ex: g.lens.x, ey: g.lens.y, rx: n, hue: m % 2 });
      }
    });
    var count = Math.round(Math.min(60, W * H / 3200) * this.quality);
    this.parts = [];
    for (var p = 0; p < count; p++) { this.parts.push(this.spawn(true)); }
    this.drawLayer();
  };
  Scene.prototype.spawn = function (anywhere) {
    return { b: Math.floor(Math.random() * this.beams.length), t: anywhere ? Math.random() : 0, v: rnd(0.18, 0.34),
      s: rnd(0.6, 1.4), j: rnd(-1, 1), hue: Math.random() < 0.65 ? 0 : 1 };
  };
  Scene.prototype.drawLayer = function () {
    var c = this.layer.getContext("2d"), self = this;
    c.setTransform(this.dpr, 0, 0, this.dpr, 0, 0); c.clearRect(0, 0, this.W, this.H);
    var src = this.g[this.def.from], sc = src.scr;
    var gx = sc.x + sc.w / 2, gy = sc.y + sc.h / 2, grad = Math.min(this.H * 0.5, gx, this.W - gx);
    var gr = c.createRadialGradient(gx, gy, 0, gx, gy, grad);
    gr.addColorStop(0, rgba(col.a, col.light ? 0.14 : 0.18)); gr.addColorStop(1, rgba(col.a, 0));
    c.fillStyle = gr; c.fillRect(0, 0, this.W, this.H);
    this.beams.forEach(function (b, k) {
      var lg = c.createLinearGradient(b.sx, b.sy, b.ex, b.ey);
      lg.addColorStop(0, rgba(b.hue ? col.b : col.a, col.light ? 0.2 : 0.18)); lg.addColorStop(1, rgba(b.hue ? col.a : col.b, col.light ? 0.26 : 0.24));
      c.strokeStyle = lg; c.lineWidth = k % 3 === 0 ? 1.2 : 0.7;
      c.beginPath(); c.moveTo(b.sx, b.sy); c.quadraticCurveTo(b.cx, b.cy, b.ex, b.ey); c.stroke();
    });
    this.g.forEach(function (g) { drawDevice(c, g); });
    void self;
  };
  function bez(b, t) { var u = 1 - t; return { x: u * u * b.sx + 2 * u * t * b.cx + t * t * b.ex, y: u * u * b.sy + 2 * u * t * b.cy + t * t * b.ey }; }
  function shuffle(a) { for (var i = a.length - 1; i > 0; i--) { var j = Math.floor(Math.random() * (i + 1)); var t = a[i]; a[i] = a[j]; a[j] = t; } }

  Scene.prototype.draw = function (dt) {
    var ctx = this.ctx, t = (this.clock += dt);
    ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    ctx.drawImage(this.layer, 0, 0);
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    for (var i = 0; i < this.cells.length; i++) {
      var cl = this.cells[i], a = 0.08 + 0.24 * (0.5 + 0.5 * Math.sin(t * cl.w0 * 0.9 + cl.p));
      ctx.fillStyle = rgba(cl.hue ? col.b : col.a, col.light ? a * 1.2 : a); ctx.fillRect(cl.x, cl.y, cl.w, cl.h);
    }
    ctx.globalCompositeOperation = col.light ? "source-over" : "lighter";
    for (var k = 0; k < this.parts.length; k++) {
      var p = this.parts[k], b = this.beams[p.b];
      p.t += p.v * dt;
      var pos = bez(b, Math.min(p.t, 1));
      pos.y += p.j * 1.6 * Math.sin(p.t * 9 + k);
      var edge = Math.min(1, p.t * 6, (1 - Math.min(p.t, 1)) * 4), alpha = Math.max(0, 0.55 * edge), size = 3.5 + p.s * 3.5;
      if (alpha > 0.01) {
        ctx.globalAlpha = alpha * 0.55; ctx.drawImage(sprite, pos.x - size, pos.y - size, size * 2, size * 2);
        ctx.globalAlpha = alpha; ctx.fillStyle = p.hue ? col.b : col.a; ctx.beginPath(); ctx.arc(pos.x, pos.y, size * 0.16 + 0.5, 0, 6.3); ctx.fill();
        ctx.globalAlpha = 1;
      }
      if (p.t >= 1) { this.arrive(b.rx); this.parts[k] = this.spawn(false); }
    }
    ctx.globalCompositeOperation = "source-over";
    this.drawFiles(dt);
  };
  Scene.prototype.arrive = function (n) {
    var r = this.rx[n];
    if (!r || r.phase !== "fill") { return; }
    r.hits += 1;
    if (r.hits % 4 === 0 && r.done < r.tiles.length) {
      r.tiles[r.done].on = true; r.done += 1;
      if (r.done === r.tiles.length) { r.phase = "check"; r.t = 0; }
    }
  };
  Scene.prototype.drawFiles = function (dt) {
    var ctx = this.ctx;
    this.rx.forEach(function (r) {
      r.t += dt;
      var fade = 1;
      if (r.phase === "check" && r.t > 3) { r.phase = "clear"; r.t = 0; }
      if (r.phase === "clear") {
        fade = Math.max(0, 1 - r.t / 1.2);
        if (r.t > 1.4) { r.phase = "fill"; r.t = 0; r.done = 0; r.hits = 0; r.tiles.forEach(function (tl) { tl.on = false; tl.a = 0; }); shuffle(r.tiles); }
      }
      r.tiles.forEach(function (tl, i) {
        tl.a = lerp(tl.a, tl.on ? 1 : 0, Math.min(1, dt * 5));
        if (tl.a < 0.01) { return; }
        ctx.fillStyle = rgba(i % 3 === 0 ? col.b : col.a, 0.75 * tl.a * fade); ctx.fillRect(tl.x + 0.75, tl.y + 0.75, tl.w, tl.h);
      });
      if (r.phase === "check" || r.phase === "clear") {
        var dd = r.g.doc, k = r.phase === "check" ? Math.min(1, r.t / 0.7) : fade, rad = Math.max(5, dd.w * 0.28);
        var cx = dd.x + dd.w / 2, cy = dd.y + dd.h / 2;
        ctx.globalAlpha = k; ctx.beginPath(); ctx.arc(cx, cy, rad, 0, 6.3); ctx.fillStyle = rgba(col.panel, 0.85); ctx.fill();
        ctx.strokeStyle = col.ok; ctx.lineWidth = 2; ctx.stroke();
        ctx.beginPath(); ctx.moveTo(cx - rad * 0.45, cy); ctx.lineTo(cx - rad * 0.1, cy + rad * 0.35); ctx.lineTo(cx + rad * 0.5, cy - rad * 0.35); ctx.stroke();
        ctx.globalAlpha = 1;
      }
    });
  };
  // Image fixe : particules réparties le long des faisceaux, fichiers reçus et validés.
  Scene.prototype.still = function () {
    var n = this.parts.length;
    this.parts.forEach(function (p, i) { p.t = (i + 0.5) / n * 0.98; p.v = 0; });
    this.rx.forEach(function (r) { r.tiles.forEach(function (tl) { tl.on = true; tl.a = 1; }); r.done = r.tiles.length; r.phase = "check"; r.t = 1; });
    this.draw(0);
    var self = this;
    this.parts.forEach(function (p) { p.v = rnd(0.18, 0.34); });
    void self;
  };

  var scenes = [];
  readColors();
  Array.prototype.forEach.call(figs, function (fig) {
    if (!SCENES[fig.getAttribute("data-scene")] || !fig.querySelector("canvas")) { return; }
    var sc = new Scene(fig);
    scenes.push(sc);
    fig.classList.add("is-live");
    sc.still();
  });
  if (!scenes.length) { return; }

  // Les scènes sont dessinées 30 fois par seconde au plus : leurs mouvements sont lents, et la page
  // garde ainsi l'essentiel de son temps de calcul.
  var raf = 0, last = 0, acc = 0, STEP = 1 / 30;
  function pick() {
    // Les deux scènes les plus visibles tournent ; les autres gardent leur image fixe.
    var on = motionOn() && !document.hidden;
    var ranked = scenes.filter(function (s) { return s.ratio > 0.15; }).sort(function (a, b) { return b.ratio - a.ratio; });
    scenes.forEach(function (s) {
      var want = on && ranked.indexOf(s) > -1 && ranked.indexOf(s) < MAX_RUNNING;
      if (s.running && !want) { s.running = false; s.still(); }
      s.running = want;
    });
    if (scenes.some(function (s) { return s.running; })) {
      if (!raf) { last = performance.now(); raf = window.requestAnimationFrame(loop); }
    } else if (raf) { window.cancelAnimationFrame(raf); raf = 0; }
  }
  function loop(now) {
    raf = 0;
    var dt0 = Math.min(0.1, (now - last) / 1000 || 0.016);
    last = now;
    acc += dt0;
    var draw = acc >= STEP, dt = Math.min(0.1, acc);
    if (draw) { acc = 0; }
    var any = false;
    scenes.forEach(function (s) {
      if (!s.running) { return; }
      any = true;
      if (!draw) { return; }
      s.draw(dt);
      s.times.push(dt);
      if (s.times.length === 120) {
        var avg = s.times.reduce(function (a, b) { return a + b; }, 0) / 120;
        s.times = [];
        if (avg > 0.05 && s.quality > 0.5) { s.quality = Math.max(0.5, s.quality - 0.25); s.layout(); }
      }
    });
    if (any) { raf = window.requestAnimationFrame(loop); }
  }
  if ("IntersectionObserver" in window) {
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        var s = scenes.filter(function (x) { return x.fig === e.target; })[0];
        if (s) { s.ratio = e.isIntersecting ? e.intersectionRatio : 0; }
      });
      pick();
    }, { threshold: [0, 0.15, 0.35, 0.6, 0.85, 1] });
    scenes.forEach(function (s) { io.observe(s.fig); });
  }
  document.addEventListener("visibilitychange", pick);
  new MutationObserver(function (list) {
    list.forEach(function (m) {
      if (m.attributeName === "data-theme") { readColors(); scenes.forEach(function (s) { s.drawLayer(); if (!s.running) { s.still(); } }); }
      if (m.attributeName === "data-motion") { pick(); }
    });
  }).observe(d, { attributes: true, attributeFilter: ["data-theme", "data-motion"] });
  var rt = 0;
  window.addEventListener("resize", function () {
    window.clearTimeout(rt);
    rt = window.setTimeout(function () { scenes.forEach(function (s) { s.layout(); if (!s.running) { s.still(); } }); }, 200);
  });
})();
