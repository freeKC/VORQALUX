// Scène du bandeau d'accueil (et de la page 404), dessinée sur <canvas>. Chargée en différé.
//
// Un écran émet, des faisceaux et des particules de lumière voyagent vers l'objectif d'un
// téléphone, et un fichier se recompose à l'arrivée. C'est une ILLUSTRATION : rien ici n'imite une
// trame VORQALUX réelle.
//
// Sécurité photosensible : aucune variation brusque. Les cellules de l'écran respirent avec des
// périodes de 3 à 7 s et une faible amplitude, les particules sont petites, l'apparition du fichier
// prend 0,7 s ; jamais plus de trois variations par seconde sur une grande surface.
// L'animation s'arrête hors écran, quand l'onglet est masqué, et quand data-motion vaut « off »
// (préférence système « réduire les animations » ou bouton de pause) : une image fixe reste.
(function () {
  "use strict";
  var canvas = document.querySelector(".hero-canvas");
  if (!canvas || !canvas.getContext) { return; }
  var stage = canvas.parentElement;
  var hero = stage.parentElement;
  var ctx = canvas.getContext("2d");
  var d = document.documentElement;
  var lost = canvas.getAttribute("data-scene") === "lost";

  var W = 0, H = 0, dpr = 1, quality = 1, wide = true;
  var scr = {}, ph = {}, lens = {}, beams = [], cells = [], particles = [], tiles = [];
  var layer = document.createElement("canvas");
  var lctx = layer.getContext("2d");
  var sprite = document.createElement("canvas");
  var col = {};
  var running = false, visible = true, raf = 0, last = 0, clock = 0;
  var pointer = { x: -9999, y: -9999, tx: -9999, ty: -9999, a: 0 };
  var file = { done: 0, phase: "fill", t: 0, arrivals: 0 };
  var frameTimes = [];

  function rnd(a, b) { return a + Math.random() * (b - a); }
  function lerp(a, b, t) { return a + (b - a) * t; }
  function css(name, fallback) {
    var v = getComputedStyle(d).getPropertyValue(name).trim();
    return v || fallback;
  }
  function rgba(hex, a) {
    var h = hex.replace("#", "");
    if (h.length === 3) { h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2]; }
    var n = parseInt(h, 16);
    return "rgba(" + (n >> 16 & 255) + "," + (n >> 8 & 255) + "," + (n & 255) + "," + a + ")";
  }
  function motionOn() { return d.getAttribute("data-motion") === "on"; }
  function lightTheme() { return d.getAttribute("data-theme") === "light"; }

  function readColors() {
    col.a = css("--scene-a", "#43DDFF");
    col.b = css("--scene-b", "#9274FF");
    col.ink = css("--scene-ink", "#FFFFFF");
    col.ok = css("--scene-ok", "#59D5B0");
    col.panel = css("--scene-panel", "#06121E");
    col.light = lightTheme();
  }

  function makeSprite() {
    var s = 32;
    sprite.width = s; sprite.height = s;
    var g = sprite.getContext("2d");
    var grad = g.createRadialGradient(s / 2, s / 2, 0, s / 2, s / 2, s / 2);
    grad.addColorStop(0, "rgba(255,255,255,1)");
    grad.addColorStop(0.25, "rgba(255,255,255,0.55)");
    grad.addColorStop(1, "rgba(255,255,255,0)");
    g.fillStyle = grad;
    g.fillRect(0, 0, s, s);
  }

  function roundRect(c, x, y, w, h, r) {
    c.beginPath();
    c.moveTo(x + r, y);
    c.arcTo(x + w, y, x + w, y + h, r);
    c.arcTo(x + w, y + h, x, y + h, r);
    c.arcTo(x, y + h, x, y, r);
    c.arcTo(x, y, x + w, y, r);
    c.closePath();
  }

  // Bord droit du texte du bandeau, mesuré sur les lignes réellement composées (et non sur la
  // largeur des blocs) : la scène se place à droite de ce bord, jamais dessous.
  function textRight(sr) {
    var inner = hero.querySelector(".hero-inner");
    if (!inner) { return 0; }
    var max = 0, rg = document.createRange();
    var tw = document.createTreeWalker(inner, NodeFilter.SHOW_TEXT, null);
    var n;
    while ((n = tw.nextNode())) {
      if (!/\S/.test(n.nodeValue)) { continue; }
      rg.selectNodeContents(n);
      var rs = rg.getClientRects();
      for (var i = 0; i < rs.length; i++) { if (rs[i].width > 0) { max = Math.max(max, rs[i].right); } }
    }
    var boxes = inner.querySelectorAll(".button, .tag");
    for (var j = 0; j < boxes.length; j++) {
      var b = boxes[j].getBoundingClientRect();
      if (b.width > 0) { max = Math.max(max, b.right); }
    }
    return max - sr.left;
  }

  function layout() {
    // Deux compositions seulement : la scène à droite du texte quand la place suffit, sinon la
    // scène sous le texte (classe is-stacked, voir site.css). Jamais de recouvrement.
    var r0 = stage.getBoundingClientRect();
    var left = 0, right = 0, room = 0;
    if (r0.width >= 900) {
      left = textRight(r0) + Math.max(64, r0.width * 0.045);
      right = r0.width - Math.max(28, r0.width * 0.035);
      room = right - left;
    }
    var side = room >= 440;
    hero.classList.toggle("is-stacked", !side);
    var r = stage.getBoundingClientRect();
    W = Math.max(1, r.width); H = Math.max(1, r.height);
    wide = side;
    dpr = Math.min(window.devicePixelRatio || 1, wide ? 2 : 1.75) * quality;
    canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr);
    layer.width = canvas.width; layer.height = canvas.height;
    readColors();
    if (wide) {
      ph = { h: Math.min(H * 0.48, 400, room * 0.62) };
      ph.w = ph.h * 0.5;
      var sw = Math.min(360, room - ph.w - Math.max(80, room * 0.18));
      var gap = Math.min(room - sw - ph.w, 380);
      var x0 = left + (room - (sw + gap + ph.w)) / 2;
      scr = { cx: x0 + sw / 2, cy: H * 0.5, w: sw };
      ph.cx = x0 + sw + gap + ph.w / 2; ph.cy = H * 0.53;
    } else {
      // Scène dans le bas du bandeau, sous le texte (voir site.css).
      var band = Math.min(W * 0.66, 320);
      ph = { h: Math.min(band * 0.82, 230) };
      ph.cy = H - band / 2 - 48;   // 40 px laissés à la légende sous la scène
      if (W > 700) {
        var half = Math.min(W * 0.2, 250);
        ph.cx = W * 0.5 + half;
        scr = { cx: W * 0.5 - half, cy: ph.cy + ph.h * 0.08, w: Math.min(W * 0.3, 280) };
      } else {
        ph.cx = W * 0.8;
        scr = { cx: W * 0.3, cy: ph.cy + ph.h * 0.08, w: Math.min(W * 0.42, 260) };
      }
    }
    scr.h = scr.w * 0.64;
    ph.w = ph.h * 0.5;
    lens = { x: ph.cx, y: ph.cy - ph.h / 2 + ph.h * 0.075 };
    // Boîte de la scène (écran, faisceaux, téléphone), lue par tools/captures.mjs.
    stage.setAttribute("data-box", [Math.round(scr.cx - scr.w / 2), Math.round(Math.min(scr.cy - scr.w * 0.32, ph.cy - ph.h / 2)),
      Math.round(ph.cx + ph.w / 2), Math.round(Math.max(scr.cy + scr.w * 0.32, ph.cy + ph.h / 2))].join(","));

    // Faisceaux : de la face de l'écran vers l'objectif, en courbes douces.
    beams = [];
    var n = wide ? 11 : 8;
    for (var i = 0; i < n; i++) {
      var u = n === 1 ? 0.5 : i / (n - 1);
      var sx = scr.cx + scr.w * (0.1 + 0.3 * ((i * 7) % n) / n);
      var sy = scr.cy + (u - 0.5) * scr.h * 0.78;
      var cx = lerp(sx, lens.x, 0.5);
      var cy = lerp(sy, lens.y, 0.12) + (u - 0.5) * scr.h * 0.9;
      beams.push({ sx: sx, sy: sy, cx: cx, cy: cy, ex: lens.x, ey: lens.y, hue: i % 2 });
    }

    // Cellules de l'écran : respiration lente, faible amplitude.
    cells = [];
    var cols = wide ? 16 : 12, rows = Math.round(cols * 0.6);
    var iw = scr.w * 0.86, ih = scr.h * 0.8;
    var cw = iw / cols, chh = ih / rows;
    for (var y = 0; y < rows; y++) {
      for (var x = 0; x < cols; x++) {
        cells.push({
          x: scr.cx - iw / 2 + x * cw + cw * 0.18, y: scr.cy - ih / 2 + y * chh + chh * 0.18,
          w: cw * 0.64, h: chh * 0.64, w0: rnd(0.9, 2.1), p: rnd(0, 6.28), hue: Math.random() < 0.6 ? 0 : 1,
        });
      }
    }

    // Tuiles du fichier qui se recompose dans le téléphone.
    tiles = [];
    var dw = ph.w * 0.52, dh = ph.h * 0.38;
    var tx = ph.cx - dw / 2, ty = ph.cy - dh / 2 + ph.h * 0.05;
    var tc = 4, tr = 5;
    for (var j = 0; j < tr; j++) {
      for (var k = 0; k < tc; k++) {
        tiles.push({ x: tx + k * dw / tc, y: ty + j * dh / tr, w: dw / tc - 2, h: dh / tr - 2, a: 0, on: false });
      }
    }
    shuffle(tiles);
    file.doc = { x: tx, y: ty, w: dw, h: dh };

    var count = Math.round((wide ? 120 : 64) * quality);
    particles = [];
    for (var p = 0; p < count; p++) { particles.push(spawn(true)); }
    drawLayer();
  }

  function shuffle(a) {
    for (var i = a.length - 1; i > 0; i--) {
      var j = Math.floor(Math.random() * (i + 1));
      var t = a[i]; a[i] = a[j]; a[j] = t;
    }
  }

  function spawn(anywhere) {
    return {
      b: Math.floor(Math.random() * beams.length), t: anywhere ? Math.random() : 0,
      v: rnd(0.16, 0.34), s: rnd(0.6, 1.5), hue: Math.random() < 0.65 ? 0 : 1,
      j: rnd(-1, 1), drift: rnd(-0.6, 0.6), cut: rnd(0.42, 0.62), fade: 1,
    };
  }

  function bez(b, t) {
    var u = 1 - t;
    return { x: u * u * b.sx + 2 * u * t * b.cx + t * t * b.ex, y: u * u * b.sy + 2 * u * t * b.cy + t * t * b.ey };
  }

  // Calque fixe : halos, symbole en filigrane, faisceaux, écran et téléphone.
  function drawLayer() {
    var c = lctx;
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.clearRect(0, 0, W, H);
    var g = c.createRadialGradient(scr.cx, scr.cy, 0, scr.cx, scr.cy, scr.w * 1.3);
    g.addColorStop(0, rgba(col.a, col.light ? 0.16 : 0.2));
    g.addColorStop(1, rgba(col.a, 0));
    c.fillStyle = g;
    c.fillRect(0, 0, W, H);
    var g2 = c.createRadialGradient(lens.x, lens.y, 0, lens.x, lens.y, ph.h * 0.7);
    g2.addColorStop(0, rgba(col.b, col.light ? 0.14 : 0.22));
    g2.addColorStop(1, rgba(col.b, 0));
    c.fillStyle = g2;
    c.fillRect(0, 0, W, H);

    // Symbole en double V, en filigrane entre l'écran et le téléphone.
    var span = (ph.cx + ph.w / 2) - (scr.cx - scr.w / 2);
    var sc = Math.min(wide ? H * 0.0042 : W * 0.0036, span / 150);
    var ox = lerp(scr.cx, ph.cx, 0.5) - 75 * sc, oy = (wide ? H * 0.5 : ph.cy) - 50 * sc;
    c.save();
    c.translate(ox, oy); c.scale(sc, sc);
    c.lineJoin = "round"; c.lineCap = "round";
    c.strokeStyle = rgba(col.a, col.light ? 0.1 : 0.08); c.lineWidth = 3.5;
    c.beginPath(); c.moveTo(20, 14); c.lineTo(75, 88); c.lineTo(130, 14); c.lineTo(75, 54); c.closePath(); c.stroke();
    c.strokeStyle = rgba(col.ink, col.light ? 0.08 : 0.06);
    c.beginPath(); c.moveTo(40, 14); c.lineTo(75, 65); c.lineTo(110, 14); c.stroke();
    c.lineWidth = 1.3; c.strokeStyle = rgba(col.a, 0.06);
    var L = [[12, 43, 107, 138, 28], [16, 50, 100, 134, 38], [20, 57, 93, 130, 48], [24, 64, 86, 126, 58], [28, 71, 79, 122, 68]];
    for (var i = 0; i < L.length; i++) {
      c.beginPath(); c.moveTo(L[i][0], L[i][4]); c.lineTo(L[i][1], L[i][4]); c.moveTo(L[i][2], L[i][4]); c.lineTo(L[i][3], L[i][4]); c.stroke();
    }
    c.restore();

    // Faisceaux.
    for (var k = 0; k < beams.length; k++) {
      var b = beams[k];
      var lg = c.createLinearGradient(b.sx, b.sy, b.ex, b.ey);
      lg.addColorStop(0, rgba(b.hue ? col.b : col.a, col.light ? 0.22 : 0.2));
      lg.addColorStop(lost ? 0.55 : 1, rgba(b.hue ? col.a : col.b, lost ? 0 : (col.light ? 0.28 : 0.26)));
      if (lost) { lg.addColorStop(1, rgba(col.a, 0)); }
      c.strokeStyle = lg; c.lineWidth = k % 3 === 0 ? 1.4 : 0.8;
      c.beginPath(); c.moveTo(b.sx, b.sy); c.quadraticCurveTo(b.cx, b.cy, b.ex, b.ey); c.stroke();
    }

    // Écran.
    c.lineWidth = 2;
    roundRect(c, scr.cx - scr.w / 2, scr.cy - scr.h / 2, scr.w, scr.h, 10);
    c.fillStyle = rgba(col.panel, col.light ? 0.92 : 0.9); c.fill();
    c.strokeStyle = rgba(col.a, 0.85); c.stroke();
    c.strokeStyle = rgba(col.ink, 0.35); c.lineWidth = 2;
    c.beginPath(); c.moveTo(scr.cx, scr.cy + scr.h / 2); c.lineTo(scr.cx, scr.cy + scr.h / 2 + scr.h * 0.14);
    c.moveTo(scr.cx - scr.w * 0.16, scr.cy + scr.h / 2 + scr.h * 0.14); c.lineTo(scr.cx + scr.w * 0.16, scr.cy + scr.h / 2 + scr.h * 0.14); c.stroke();

    // Téléphone.
    roundRect(c, ph.cx - ph.w / 2, ph.cy - ph.h / 2, ph.w, ph.h, ph.w * 0.16);
    c.fillStyle = rgba(col.panel, 0.94); c.fill();
    c.strokeStyle = rgba(col.ink, col.light ? 0.75 : 0.7); c.lineWidth = 2; c.stroke();
    c.beginPath(); c.arc(lens.x, lens.y, ph.w * 0.07, 0, Math.PI * 2);
    c.strokeStyle = rgba(col.a, 0.9); c.lineWidth = 1.6; c.stroke();
    // Document qui recevra les tuiles.
    var doc = file.doc;
    c.setLineDash(lost ? [4, 4] : []);
    roundRect(c, doc.x - 6, doc.y - 8, doc.w + 12, doc.h + 16, 6);
    c.strokeStyle = rgba(col.ink, 0.35); c.lineWidth = 1.2; c.stroke();
    c.setLineDash([]);
  }

  function frame(now) {
    raf = 0;
    if (!running) { return; }
    var dt = Math.min(0.05, (now - last) / 1000 || 0.016);
    last = now;
    clock += dt;
    frameTimes.push(dt);
    if (frameTimes.length === 120) {
      var avg = frameTimes.reduce(function (a, b) { return a + b; }, 0) / frameTimes.length;
      frameTimes = [];
      if (avg > 0.026 && quality > 0.55) { quality = Math.max(0.55, quality - 0.25); layout(); }
    }
    draw(dt, clock);
    raf = window.requestAnimationFrame(frame);
  }

  function draw(dt, t) {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(layer, 0, 0);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    // Cellules de l'écran : respiration lente.
    for (var i = 0; i < cells.length; i++) {
      var c = cells[i];
      var a = 0.08 + 0.24 * (0.5 + 0.5 * Math.sin(t * c.w0 * 0.9 + c.p));
      ctx.fillStyle = rgba(c.hue ? col.b : col.a, col.light ? a * 1.2 : a);
      ctx.fillRect(c.x, c.y, c.w, c.h);
    }

    // Halo du pointeur (ou du doigt), suivi en douceur.
    pointer.x = lerp(pointer.x, pointer.tx, 0.12);
    pointer.y = lerp(pointer.y, pointer.ty, 0.12);
    pointer.a = lerp(pointer.a, pointer.tx > -9000 ? 1 : 0, 0.05);
    if (pointer.a > 0.01) {
      var hg = ctx.createRadialGradient(pointer.x, pointer.y, 0, pointer.x, pointer.y, 190);
      hg.addColorStop(0, rgba(col.a, 0.12 * pointer.a));
      hg.addColorStop(1, rgba(col.a, 0));
      ctx.fillStyle = hg;
      ctx.fillRect(pointer.x - 190, pointer.y - 190, 380, 380);
    }

    // Particules le long des faisceaux.
    ctx.globalCompositeOperation = col.light ? "source-over" : "lighter";
    for (var k = 0; k < particles.length; k++) {
      var p = particles[k];
      p.t += p.v * dt;
      var b = beams[p.b];
      var pos = bez(b, lost ? Math.min(p.t, p.cut) : Math.min(p.t, 1));
      if (lost && p.t > p.cut) {
        p.fade -= dt * 0.9;
        p.drx = (p.drx || 0) + p.drift * dt * 40;
        p.dry = (p.dry || 0) + (p.j * 0.5 + 0.3) * dt * 26;
        pos.x += p.drx; pos.y += p.dry;
      }
      pos.y += p.j * 2.2 * Math.sin(p.t * 9 + k);
      var dx = pos.x - pointer.x, dy = pos.y - pointer.y;
      var dist = Math.sqrt(dx * dx + dy * dy);
      var boost = 0;
      if (dist < 130 && pointer.a > 0.05) {
        var f = (1 - dist / 130) * pointer.a;
        pos.x += dx / (dist || 1) * f * 14; pos.y += dy / (dist || 1) * f * 14;
        boost = f * 0.5;
      }
      var edge = Math.min(1, p.t * 6, (1 - Math.min(p.t, 1)) * 4);
      var alpha = Math.max(0, Math.min(1, (0.55 + boost) * edge * p.fade));
      var size = (5 + p.s * 5) * (1 + boost);
      drawSprite(pos.x, pos.y, size, p.hue ? col.b : col.a, alpha);
      var tr1 = bez(b, Math.max(0, p.t - 0.03));
      if (!lost || p.t < p.cut) { drawSprite(tr1.x, tr1.y + p.j * 2.2 * Math.sin((p.t - 0.03) * 9 + k), size * 0.7, p.hue ? col.b : col.a, alpha * 0.4); }
      if (p.t >= 1 || p.fade <= 0) {
        if (!lost && p.t >= 1) { arrive(); }
        particles[k] = spawn(false);
      }
    }
    ctx.globalCompositeOperation = "source-over";

    drawFile(dt);
  }

  function drawSprite(x, y, size, color, alpha) {
    if (alpha <= 0.01) { return; }
    // Teinte : on dessine le halo blanc puis on colore par un petit disque.
    ctx.globalAlpha = alpha * 0.55;
    ctx.drawImage(sprite, x - size, y - size, size * 2, size * 2);
    ctx.globalAlpha = alpha;
    ctx.fillStyle = color;
    ctx.beginPath(); ctx.arc(x, y, size * 0.16 + 0.6, 0, Math.PI * 2); ctx.fill();
    ctx.globalAlpha = 1;
  }

  function arrive() {
    if (file.phase !== "fill") { return; }
    file.arrivals += 1;
    if (file.arrivals % 5 === 0 && file.done < tiles.length) {
      tiles[file.done].on = true;
      file.done += 1;
      if (file.done === tiles.length) { file.phase = "check"; file.t = 0; }
    }
  }

  function drawFile(dt) {
    var doc = file.doc;
    file.t += dt;
    var fadeAll = 1;
    if (file.phase === "check" && file.t > 3.2) { file.phase = "clear"; file.t = 0; }
    if (file.phase === "clear") {
      fadeAll = Math.max(0, 1 - file.t / 1.2);
      if (file.t > 1.4) {
        file.phase = "fill"; file.t = 0; file.done = 0; file.arrivals = 0;
        for (var r = 0; r < tiles.length; r++) { tiles[r].on = false; tiles[r].a = 0; }
        shuffle(tiles);
      }
    }
    for (var i = 0; i < tiles.length; i++) {
      var tl = tiles[i];
      tl.a = lerp(tl.a, tl.on ? 1 : 0, Math.min(1, dt * 5));
      if (tl.a < 0.01) { continue; }
      ctx.fillStyle = rgba(i % 3 === 0 ? col.b : col.a, 0.75 * tl.a * fadeAll);
      ctx.fillRect(tl.x + 1, tl.y + 1, tl.w, tl.h);
    }
    if (lost) {
      ctx.fillStyle = rgba(col.ink, 0.55);
      ctx.font = "600 " + Math.round(doc.h * 0.5) + "px system-ui, sans-serif";
      ctx.textAlign = "center"; ctx.textBaseline = "middle";
      ctx.fillText("?", doc.x + doc.w / 2, doc.y + doc.h / 2);
      return;
    }
    if (file.phase === "check" || file.phase === "clear") {
      var k = file.phase === "check" ? Math.min(1, file.t / 0.7) : fadeAll;
      var cx = doc.x + doc.w / 2, cy = doc.y + doc.h + ph.h * 0.12, rr = ph.w * 0.15;
      ctx.globalAlpha = k;
      ctx.beginPath(); ctx.arc(cx, cy, rr, 0, Math.PI * 2);
      ctx.fillStyle = rgba(col.ok, 0.2); ctx.fill();
      ctx.strokeStyle = col.ok; ctx.lineWidth = 2; ctx.stroke();
      ctx.beginPath(); ctx.moveTo(cx - rr * 0.45, cy); ctx.lineTo(cx - rr * 0.1, cy + rr * 0.35); ctx.lineTo(cx + rr * 0.5, cy - rr * 0.35);
      ctx.stroke();
      ctx.globalAlpha = 1;
    }
  }

  // Image fixe soignée (animations coupées) : particules réparties, fichier reçu.
  function still() {
    for (var i = 0; i < particles.length; i++) {
      particles[i].t = (i + 0.5) / particles.length * (lost ? 0.6 : 0.98);
    }
    if (!lost) {
      for (var k = 0; k < tiles.length; k++) { tiles[k].on = true; tiles[k].a = 1; }
      file.done = tiles.length; file.phase = "check"; file.t = 1;
    }
    var saved = particles.map(function (p) { return p.v; });
    particles.forEach(function (p) { p.v = 0; });
    draw(0, 2.4);
    particles.forEach(function (p, j) { p.v = saved[j]; });
  }

  function start() {
    if (running || !visible || document.hidden || !motionOn()) { return; }
    running = true;
    last = performance.now();
    raf = window.requestAnimationFrame(frame);
  }
  function stop() {
    running = false;
    if (raf) { window.cancelAnimationFrame(raf); raf = 0; }
  }
  function refresh() {
    if (motionOn()) { start(); } else { stop(); still(); }
  }

  function init() {
    makeSprite();
    layout();
    stage.classList.add("is-live");
    refresh();
    if (!motionOn()) { still(); }

    if ("IntersectionObserver" in window) {
      new IntersectionObserver(function (entries) {
        visible = entries[0].isIntersecting;
        if (visible) { start(); } else { stop(); }
      }).observe(stage);
    }
    document.addEventListener("visibilitychange", function () {
      if (document.hidden) { stop(); } else { start(); }
    });
    new MutationObserver(function (list) {
      list.forEach(function (m) {
        if (m.attributeName === "data-theme") { readColors(); drawLayer(); if (!running) { still(); } }
        if (m.attributeName === "data-motion") { refresh(); }
      });
    }).observe(d, { attributes: true, attributeFilter: ["data-theme", "data-motion"] });

    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(function () { layout(); if (!running) { still(); } });
    }
    var resizeTimer = 0;
    window.addEventListener("resize", function () {
      window.clearTimeout(resizeTimer);
      resizeTimer = window.setTimeout(function () { layout(); if (!running) { still(); } }, 150);
    });
    hero.addEventListener("pointermove", function (e) {
      var r = stage.getBoundingClientRect();
      pointer.tx = e.clientX - r.left; pointer.ty = e.clientY - r.top;
      if (pointer.x < -9000) { pointer.x = pointer.tx; pointer.y = pointer.ty; }
    }, { passive: true });
    hero.addEventListener("pointerleave", function () { pointer.tx = -9999; pointer.ty = -9999; }, { passive: true });
  }

  init();
})();
