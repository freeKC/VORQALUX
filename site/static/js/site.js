// Script commun du site, chargé en différé. Sans dépendance, sans requête réseau.
// Thème, pause des animations, menu mobile, apparitions au défilement, compteurs, parallaxe,
// reflets sous le pointeur, repli de la démonstration. Rien ne clignote : les transitions durent
// au moins 0,4 s et ne touchent jamais la luminance d'une grande surface d'un coup.
(function () {
  "use strict";
  var d = document.documentElement;
  var lang = d.getAttribute("lang") || "en";

  function store(key, value) {
    try { window.localStorage.setItem(key, value); } catch (e) { /* stockage indisponible */ }
  }
  function motionOn() { return d.getAttribute("data-motion") === "on"; }

  // --- Thème ---------------------------------------------------------------------------------
  var themeBtn = document.querySelector(".theme-toggle");
  var themeMeta = document.querySelector('meta[name="theme-color"]');
  function syncTheme() {
    var light = d.getAttribute("data-theme") === "light";
    if (themeBtn) { themeBtn.setAttribute("aria-pressed", light ? "true" : "false"); }
    if (themeMeta) { themeMeta.setAttribute("content", light ? "#F1F5F9" : "#071827"); }
  }
  if (themeBtn) {
    themeBtn.hidden = false;
    themeBtn.addEventListener("click", function () {
      var light = d.getAttribute("data-theme") !== "light";
      d.setAttribute("data-theme", light ? "light" : "dark");
      store("vq-theme", light ? "light" : "dark");
      syncTheme();
    });
    syncTheme();
  }

  // --- Pause des animations ------------------------------------------------------------------
  var motionBtn = document.querySelector(".motion-toggle");
  function syncMotion() {
    if (motionBtn) { motionBtn.setAttribute("aria-pressed", motionOn() ? "false" : "true"); }
  }
  if (motionBtn) {
    motionBtn.hidden = false;
    motionBtn.addEventListener("click", function () {
      var on = !motionOn();
      d.setAttribute("data-motion", on ? "on" : "off");
      store("vq-motion", on ? "playing" : "paused");
      syncMotion();
      if (!on) { revealAll(); }
    });
    syncMotion();
  }

  // --- Menu mobile ---------------------------------------------------------------------------
  var header = document.querySelector(".site-header");
  var navBtn = document.querySelector(".nav-toggle");
  if (header && navBtn) {
    navBtn.hidden = false;
    navBtn.addEventListener("click", function () {
      var open = header.classList.toggle("nav-open");
      navBtn.setAttribute("aria-expanded", open ? "true" : "false");
    });
    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape" && header.classList.contains("nav-open")) {
        header.classList.remove("nav-open");
        navBtn.setAttribute("aria-expanded", "false");
        navBtn.focus();
      }
    });
  }
  if (header) {
    var onScroll = function () { header.classList.toggle("is-scrolled", window.scrollY > 12); };
    window.addEventListener("scroll", onScroll, { passive: true });
    onScroll();
  }

  // --- Apparitions au défilement --------------------------------------------------------------
  var auto = document.querySelectorAll(
    ".section h2:not(.reveal), .result, .card, .rules li, .pipeline li, .qa, .prose > .wrap > *, " +
    ".method li, .labels > div, .roadmap tbody tr, .gallery .shot, .use-case");
  Array.prototype.forEach.call(auto, function (el) { el.classList.add("reveal"); });
  var reveals = document.querySelectorAll(".reveal");
  function revealAll() {
    Array.prototype.forEach.call(reveals, function (el) { el.classList.add("is-in"); });
  }
  if ("IntersectionObserver" in window && motionOn()) {
    d.classList.add("reveal-ready");
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) {
          entry.target.classList.add("is-in");
          io.unobserve(entry.target);
        }
      });
    }, { rootMargin: "0px 0px -8% 0px", threshold: 0.08 });
    Array.prototype.forEach.call(reveals, function (el, i) {
      el.style.setProperty("--reveal-delay", (i % 4) * 70 + "ms");
      io.observe(el);
    });
  } else {
    revealAll();
  }

  // --- Compteurs des chiffres mesurés ---------------------------------------------------------
  var nums = document.querySelectorAll(".num[data-count]");
  function format(value, decimals) {
    try {
      return new Intl.NumberFormat(lang, { minimumFractionDigits: decimals, maximumFractionDigits: decimals }).format(value);
    } catch (e) {
      return value.toFixed(decimals);
    }
  }
  function runCounter(el) {
    var target = parseFloat(el.getAttribute("data-count"));
    var decimals = parseInt(el.getAttribute("data-decimals") || "0", 10);
    var final = el.textContent;
    if (!motionOn() || !(target > 0)) { return; }
    var start = null;
    var duration = 1600;
    el.setAttribute("aria-hidden", "true");
    function step(ts) {
      if (start === null) { start = ts; }
      var p = Math.min(1, (ts - start) / duration);
      var eased = 1 - Math.pow(1 - p, 3);
      el.textContent = p < 1 ? format(target * eased, decimals) : final;
      if (p < 1) { window.requestAnimationFrame(step); } else { el.removeAttribute("aria-hidden"); }
    }
    window.requestAnimationFrame(step);
  }
  if (nums.length && "IntersectionObserver" in window) {
    var cio = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) { runCounter(entry.target); cio.unobserve(entry.target); }
      });
    }, { threshold: 0.6 });
    Array.prototype.forEach.call(nums, function (el) { cio.observe(el); });
  }

  // --- Parallaxe légère -----------------------------------------------------------------------
  var par = document.querySelectorAll("[data-parallax]");
  var ticking = false;
  function parallax() {
    ticking = false;
    var vh = window.innerHeight;
    Array.prototype.forEach.call(par, function (el) {
      if (!motionOn() || window.innerWidth < 720) { el.style.removeProperty("--py"); return; }
      var r = el.getBoundingClientRect();
      if (r.bottom < -200 || r.top > vh + 200) { return; }
      var f = parseFloat(el.getAttribute("data-parallax")) || 0.04;
      var offset = (r.top + r.height / 2 - vh / 2) * -f;
      el.style.setProperty("--py", offset.toFixed(1) + "px");
    });
  }
  if (par.length) {
    window.addEventListener("scroll", function () {
      if (!ticking) { ticking = true; window.requestAnimationFrame(parallax); }
    }, { passive: true });
    parallax();
  }

  // --- Reflet qui suit le pointeur sur les cartes ---------------------------------------------
  var glows = document.querySelectorAll(".figure-card, .target, .sdk, .status-tile, .use-case, .result");
  Array.prototype.forEach.call(glows, function (el) {
    el.addEventListener("pointermove", function (e) {
      if (!motionOn()) { return; }
      var r = el.getBoundingClientRect();
      el.style.setProperty("--gx", ((e.clientX - r.left) / r.width * 100).toFixed(1) + "%");
      el.style.setProperty("--gy", ((e.clientY - r.top) / r.height * 100).toFixed(1) + "%");
    }, { passive: true });
  });

  // --- Bouton « Copier » sur les blocs de code marqués data-copy -----------------------------
  document.querySelectorAll("pre[data-copy]").forEach(function (pre) {
    var bar = pre.parentElement && pre.parentElement.querySelector(".code-bar");
    if (!bar || !navigator.clipboard) { return; }
    var fr = lang.indexOf("fr") === 0;
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "copy-btn";
    btn.textContent = fr ? "Copier" : "Copy";
    btn.addEventListener("click", function () {
      navigator.clipboard.writeText(pre.textContent).then(function () {
        btn.textContent = fr ? "Copié" : "Copied";
        window.setTimeout(function () { btn.textContent = fr ? "Copier" : "Copy"; }, 1600);
      });
    });
    bar.appendChild(btn);
  });

  // --- FAQ : une ancre vers une question l'ouvre ------------------------------------------
  var openFromHash = function () {
    var id = decodeURIComponent((window.location.hash || "").slice(1));
    var el = id && document.getElementById(id);
    if (el && el.tagName === "DETAILS") { el.open = true; }
  };
  openFromHash();
  window.addEventListener("hashchange", openFromHash);

  // --- Démonstration : repli de chaque composant, fichier de démonstration, état de l'émetteur ----
  // Chaque cadre .demo-frame[data-component] garde son texte de repli tant que l'élément n'est pas
  // défini (script absent de /demo/, bloqué, ou JavaScript coupé).
  if ("customElements" in window) {
    document.querySelectorAll(".demo-frame[data-component]").forEach(function (fr) {
      window.customElements.whenDefined(fr.getAttribute("data-component")).then(function () {
        fr.classList.add("is-ready");
        var fb = fr.querySelector(".demo-fallback");
        if (fb) { fb.setAttribute("hidden", ""); }
      });
    });
  }
  // Chargement différé (accueil) : le module du composant, et donc son .wasm, ne sont demandés qu'à
  // l'approche de la zone ou à la première interaction avec elle (ou avec un lien vers elle).
  document.querySelectorAll(".demo-frame[data-src]").forEach(function (fr) {
    var loaded = false;
    var zone = fr.closest(".sender-zone") || fr;
    function load() {
      if (loaded) { return; }
      loaded = true;
      var sc = document.createElement("script");
      sc.type = "module";
      sc.src = fr.getAttribute("data-src");
      document.head.appendChild(sc);
    }
    if ("IntersectionObserver" in window) {
      var io = new IntersectionObserver(function (entries) {
        if (entries.some(function (e) { return e.isIntersecting; })) { io.disconnect(); load(); }
      }, { rootMargin: "0px 0px -80px 0px" });
      io.observe(zone);
    } else {
      load();
    }
    ["pointerdown", "focusin", "dragenter"].forEach(function (ev) { zone.addEventListener(ev, load, { once: true }); });
    if (zone.id) {
      document.querySelectorAll('a[href="#' + zone.id + '"]').forEach(function (a) {
        a.addEventListener("pointerenter", load, { once: true });
        a.addEventListener("focus", load, { once: true });
        a.addEventListener("click", load, { once: true });
      });
      if (window.location.hash === "#" + zone.id) { load(); }
    }
  });

  var frame = document.querySelector('.demo-frame[data-component="vorqalux-sender"]');
  if (frame && "customElements" in window) {
    var sender = frame.querySelector("vorqalux-sender");
    var stateLine = document.getElementById("demo-state");
    var fr = lang.indexOf("fr") === 0;
    var labels = fr ? {
      idle: "En attente d'un fichier.", reading: "Lecture du fichier…", preparing: "Préparation du fichier…",
      ready: "Prêt : lancez l'émission.", arming: "Départ imminent…",
      sending: "Émission en cours.", suspended: "En pause ; l'émission reprendra d'elle-même.",
      stopped: "Émission arrêtée.", error: "Erreur de l'émetteur.",
      busy: "Une émission est en cours : arrêtez-la avant de choisir un autre fichier."
    } : {
      idle: "Waiting for a file.", reading: "Reading the file…", preparing: "Preparing the file…",
      ready: "Ready: start the emission.", arming: "About to start…",
      sending: "Sending.", suspended: "Paused; the emission will resume on its own.",
      stopped: "Emission stopped.", error: "Sender error.",
      busy: "An emission is running: stop it before choosing another file."
    };
    var say = function (text) { if (stateLine) { stateLine.hidden = false; stateLine.textContent = text; } };
    var busy = function () {
      var st = sender.state || sender.getAttribute("data-state");
      return st === "arming" || st === "sending" || st === "suspended";
    };
    window.customElements.whenDefined("vorqalux-sender").then(function () {
      var btn = document.querySelector(".demo-file-btn");
      if (btn && sender && typeof sender.prepare === "function") {
        btn.hidden = false;
        btn.addEventListener("click", function () {
          // Préparer un fichier pendant une émission l'arrêterait : on ne le fait pas à la place
          // du visiteur.
          if (busy()) { say(labels.busy); return; }
          btn.disabled = true;
          // Même origine : permis par la politique de sécurité (connect-src 'self').
          fetch(btn.getAttribute("data-src")).then(function (r) {
            if (!r.ok) { throw new Error(String(r.status)); }
            return r.blob();
          }).then(function (blob) {
            return sender.prepare(blob, btn.getAttribute("data-name"));
          }).catch(function () {
            say(labels.error);
          }).then(function () { btn.disabled = false; });
        });
      }
      // « Choisir un fichier » est dans le composant ; le site prend seulement un fichier déposé
      // autour de l'écran (sur l'écran, c'est le composant qui le prend).
      var zone = frame.closest(".sender-zone");
      var give = function (f) {
        if (!f || !sender || typeof sender.prepare !== "function") { return; }
        if (busy()) { say(labels.busy); return; }
        sender.prepare(f, f.name).catch(function () { say(labels.error); });
      };
      if (zone) {
        zone.addEventListener("dragover", function (e) {
          if (e.dataTransfer && Array.prototype.indexOf.call(e.dataTransfer.types || [], "Files") >= 0 && !busy()) {
            e.preventDefault();
            zone.classList.add("is-dragging");
          }
        });
        zone.addEventListener("dragleave", function (e) {
          if (!zone.contains(e.relatedTarget)) { zone.classList.remove("is-dragging"); }
        });
        zone.addEventListener("drop", function (e) {
          zone.classList.remove("is-dragging");
          if (e.defaultPrevented) { return; } // déjà pris par le composant lui-même
          var f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
          if (f) { e.preventDefault(); give(f); }
        });
      }
      // L'écran entier dans la fenêtre, sous l'en-tête collant. Le composant borne sa hauteur à la
      // hauteur visible moins --vorqalux-reserved-height et se centre au départ (scrollIntoView) :
      // la page réserve la marge de défilement du haut (en-tête), la rangée du fichier de
      // démonstration, la bordure et le pied de l'écran, et les donne aussi comme marges de
      // défilement de l'élément pour que le recentrage les garde visibles.
      var fit = function () {
        if (!sender || !zone) { return; }
        var root = window.getComputedStyle(d);
        var head = document.querySelector(".site-header");
        var top = Math.max(parseFloat(root.scrollPaddingTop) || 0, head ? head.getBoundingClientRect().height : 0);
        // Distances réelles autour de l'élément : du haut de la rangée du fichier de démonstration
        // au haut de l'élément (rangée, ligne d'état, bordure), et du bas de l'élément au bas du
        // pied de l'écran (bordure, écart, pied et son trait lumineux).
        var el = sender.getBoundingClientRect();
        var actions = zone.querySelector(".sender-actions");
        var mt = actions ? Math.max(0, el.top - actions.getBoundingClientRect().top) : 0;
        var stand = zone.querySelector(".tv-stand");
        var mb = Math.max(0, frame.getBoundingClientRect().bottom - el.bottom);
        if (stand) {
          var after = window.getComputedStyle(stand, "::after");
          mb = Math.max(mb, stand.getBoundingClientRect().bottom + (parseFloat(after.marginTop) || 0) + (parseFloat(after.height) || 0) - el.bottom);
        }
        mt = Math.ceil(mt);
        mb = Math.ceil(mb);
        sender.style.setProperty("--vorqalux-reserved-height", Math.ceil(top + mt + mb + 8) + "px");
        sender.style.scrollMarginTop = mt + "px";
        sender.style.scrollMarginBottom = mb + "px";
      };
      fit();
      window.addEventListener("resize", fit);
      if ("ResizeObserver" in window && zone) {
        var watch = new window.ResizeObserver(fit);
        [zone.querySelector(".sender-actions"), stateLine, document.querySelector(".site-header")].forEach(function (n) { if (n) { watch.observe(n); } });
      }
      // Pendant l'émission, les animations de la page s'arrêtent pour ne pas voler d'images au flux.
      var motionBefore = null;
      if (sender) {
        sender.addEventListener("vorqalux-state", function (e) {
          var st = e.detail && e.detail.state;
          var live = st === "arming" || st === "sending" || st === "suspended";
          if (live && motionBefore === null) {
            motionBefore = d.getAttribute("data-motion");
            d.setAttribute("data-motion", "off");
          } else if (!live && motionBefore !== null) {
            d.setAttribute("data-motion", motionBefore);
            motionBefore = null;
          }
        });
      }
      if (sender) {
        sender.addEventListener("vorqalux-state", function (e) {
          var st = e.detail && e.detail.state;
          if (labels[st]) { say(labels[st]); }
        });
        sender.addEventListener("vorqalux-error", function (e) {
          var m = e.detail && e.detail.message;
          say(labels.error + (m ? " " + m : ""));
        });
      }
    });
  }
})();
