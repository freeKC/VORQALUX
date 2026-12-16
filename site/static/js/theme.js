// Chargé de façon bloquante dans <head> (fichier externe : la CSP refuse les scripts en ligne).
// Applique avant le premier rendu le thème et l'état des animations choisis par le visiteur,
// gardés dans le stockage local du navigateur, jamais envoyés nulle part.
(function () {
  "use strict";
  var d = document.documentElement;
  d.classList.add("js");
  var theme = null;
  var motion = null;
  try {
    theme = window.localStorage.getItem("vq-theme");
    motion = window.localStorage.getItem("vq-motion");
  } catch (e) {
    // stockage indisponible : valeurs par défaut
  }
  if (theme === "light") {
    d.setAttribute("data-theme", "light");
  }
  var reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (motion === "paused") {
    d.setAttribute("data-motion", "off");
  } else if (motion === "playing") {
    d.setAttribute("data-motion", "on");
  } else {
    d.setAttribute("data-motion", reduced ? "off" : "on");
  }
})();
