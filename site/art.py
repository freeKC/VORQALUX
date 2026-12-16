"""Dessins SVG en ligne du site (icônes, en-têtes illustrés) et coloration du code Rust.

Bibliothèque standard seulement. Les couleurs passent par des classes CSS (site.css), jamais par
des attributs style : la politique de sécurité du contenu refuse les styles en ligne.
Tous les dessins sont décoratifs : aria-hidden="true", focusable="false".
"""

from __future__ import annotations

import html
import math
import random
import re

DECOR = 'aria-hidden="true" focusable="false"'

# --- Icônes (viewBox 64 × 64, trait currentColor) -----------------------------------------------

_ICONS = {
    # Étapes « Regarder, Capturer, Recevoir ».
    "screen": '<rect x="6" y="10" width="52" height="34" rx="4"/><path d="M24 54h16M32 44v10"/>'
              '<g class="ico-fill"><rect x="13" y="17" width="5" height="5" rx="1"/><rect x="22" y="17" width="5" height="5" rx="1"/>'
              '<rect x="31" y="24" width="5" height="5" rx="1"/><rect x="40" y="17" width="5" height="5" rx="1"/>'
              '<rect x="13" y="31" width="5" height="5" rx="1"/><rect x="31" y="31" width="5" height="5" rx="1"/>'
              '<rect x="45" y="31" width="5" height="5" rx="1"/><rect x="22" y="24" width="5" height="5" rx="1"/></g>',
    "beam": '<path d="M6 14c18 2 30 10 40 18M6 26c16 0 28 3 40 6M6 38c16 0 28-3 40-6M6 50c18-2 30-10 40-18"/>'
            '<circle cx="52" cy="32" r="6"/><circle class="ico-fill" cx="52" cy="32" r="2.4"/>',
    "verified": '<path d="M16 6h22l12 12v40H16z"/><path d="M38 6v12h12"/>'
                '<path d="M23 38l7 7 13-14" class="ico-accent"/>',
    "code": '<path d="M22 20 10 32l12 12M42 20l12 12-12 12M36 14 28 50"/>',
    "pair": '<rect x="4" y="14" width="22" height="38" rx="4"/><rect x="38" y="18" width="22" height="30" rx="3"/>'
            '<path d="M26 28c4-3 8-3 12 0M26 36c4 3 8 3 12 0" class="ico-accent"/>',
    "shield": '<path d="M32 6l20 8v14c0 14-9 24-20 30C21 52 12 42 12 28V14z"/><path d="M24 32l6 6 11-12" class="ico-accent"/>',
    "gear": '<circle cx="32" cy="32" r="8"/><path d="M32 6v8M32 50v8M6 32h8M50 32h8M13.6 13.6l5.7 5.7M44.7 44.7l5.7 5.7M13.6 50.4l5.7-5.7M44.7 19.3l5.7-5.7"/>',
    # Plateformes (dessins génériques, pas de logo de marque).
    "phone": '<rect x="18" y="4" width="28" height="56" rx="6"/><path d="M28 10h8"/><circle cx="32" cy="52" r="2"/>',
    "laptop": '<rect x="10" y="12" width="44" height="30" rx="3"/><path d="M4 50h56l-4-8H8z"/>',
    "desktop": '<rect x="6" y="8" width="52" height="36" rx="3"/><path d="M24 56h16M32 44v12"/>',
    "browser": '<rect x="6" y="10" width="52" height="44" rx="5"/><path d="M6 21h52"/>'
               '<circle class="ico-fill" cx="12" cy="15.5" r="1.6"/><circle class="ico-fill" cx="18" cy="15.5" r="1.6"/>'
               '<circle cx="32" cy="38" r="10"/><path d="M22 38h20M32 28c4 4 4 16 0 20M32 28c-4 4-4 16 0 20"/>',
    "headset": '<path d="M8 26c0-6 5-10 11-10h26c6 0 11 4 11 10v10c0 6-5 10-11 10h-7l-4-6h-4l-4 6h-7C13 46 8 42 8 36z"/>'
               '<path d="M4 30h4M56 30h4"/>',
}


def icon(name: str, cls: str = "") -> str:
    body = _ICONS.get(name)
    if body is None:
        raise SystemExit(f"icône inconnue : {name}")
    klass = f"ico ico-{name}" + (f" {cls}" if cls else "")
    return (f'<svg class="{klass}" viewBox="0 0 64 64" width="64" height="64" {DECOR}>'
            f'<g fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" '
            f'stroke-linejoin="round">{body}</g></svg>')


# --- En-têtes illustrés -----------------------------------------------------------------------

_SYMBOL = ('<g class="sym" fill="none" stroke-linejoin="round" stroke-linecap="round">'
           '<path class="sym-outer" d="M20 14 L75 88 L130 14 L75 54 Z" stroke-width="3.5"/>'
           '<path class="sym-inner" d="M40 14 L75 65 L110 14" stroke-width="3.5"/>'
           '<path class="sym-lines" d="M12 28 H43 M107 28 H138 M16 38 H50 M100 38 H134 M20 48 H57 '
           'M93 48 H130 M24 58 H64 M86 58 H126 M28 68 H71 M79 68 H122" stroke-width="1.3"/></g>')


def _grad(gid: str) -> str:
    return (f'<defs><linearGradient id="{gid}" x1="0" y1="0" x2="1" y2="0">'
            f'<stop class="s-a" offset="0"/><stop class="s-b" offset="1"/></linearGradient></defs>')


def _f(x: float) -> str:
    return f"{x:.1f}".rstrip("0").rstrip(".")


def head_art(kind: str) -> str:
    rnd = random.Random(kind)  # dessin déterministe : même sortie à chaque construction
    parts: list[str] = []
    gid = f"ha-{kind}"
    if kind == "rays":
        for i in range(13):
            y = 20 + i * 26
            cls = "ray-a" if i % 2 == 0 else "ray-b"
            parts.append(f'<path class="{cls}" d="M0 {y} Q 380 {y} 520 180 T 1000 {y}" stroke-width="{1.4 if i % 3 == 0 else 0.7}"/>')
        parts.append(f'<g transform="translate(760 120) scale(1.15)">{_SYMBOL}</g>')
    elif kind == "spectrum":
        for i in range(9):
            amp = 22 + i * 7
            freq = 0.008 + i * 0.0016
            phase = i * 0.7
            pts = " ".join(f"{_f(x)},{_f(180 + amp * math.sin(x * freq + phase))}" for x in range(0, 1001, 6))
            parts.append(f'<polyline class="wave" points="{pts}" stroke="url(#{gid})" stroke-width="{1.6 if i % 3 == 0 else 0.8}"/>')
        for _ in range(26):
            x, y = rnd.uniform(40, 980), rnd.uniform(60, 300)
            parts.append(f'<circle class="dot" cx="{_f(x)}" cy="{_f(y)}" r="{_f(rnd.uniform(1.2, 3.2))}"/>')
    elif kind == "code":
        y = 40
        for row in range(10):
            x = 420 + (row % 4) * 34
            for _ in range(rnd.randint(2, 4)):
                w = rnd.randint(40, 150)
                cls = rnd.choice(["bar-a", "bar-b", "bar-c"])
                parts.append(f'<rect class="{cls}" x="{x}" y="{y}" width="{w}" height="12" rx="6"/>')
                x += w + 14
            y += 28
        parts.append('<text class="glyph" x="330" y="210">{</text><text class="glyph" x="900" y="210">}</text>')
    elif kind == "devices":
        shapes = [("phone", 470, 70, 1.7), ("laptop", 610, 110, 2.2), ("browser", 820, 60, 1.9), ("headset", 790, 230, 1.6)]
        for name, x, y, s in shapes:
            parts.append(f'<g class="dev" transform="translate({x} {y}) scale({s})"><g fill="none" stroke-width="1.6" '
                         f'stroke-linecap="round" stroke-linejoin="round">{_ICONS[name]}</g></g>')
        parts.append(f'<path class="link" d="M535 140 Q 600 40 690 150 M760 150 Q 800 80 880 120 M760 160 Q 780 250 840 280"/>')
    elif kind == "projector":
        parts.append(f'<path class="cone" d="M560 340 L 380 118 L 940 118 L 760 340 Z" fill="url(#{gid})"/>')
        parts.append('<circle class="lamp" cx="660" cy="340" r="10"/>')
    elif kind == "constellation":
        pts = [(rnd.uniform(380, 980), rnd.uniform(30, 330)) for _ in range(22)]
        for i, (x, y) in enumerate(pts):
            j = (i * 7 + 3) % len(pts)
            parts.append(f'<path class="link" d="M{_f(x)} {_f(y)} L{_f(pts[j][0])} {_f(pts[j][1])}"/>')
        for x, y in pts:
            parts.append(f'<circle class="dot" cx="{_f(x)}" cy="{_f(y)}" r="{_f(rnd.uniform(1.5, 3.6))}"/>')
    elif kind == "grid":
        for i in range(12):
            x = 300 + i * 60
            parts.append(f'<path class="gridline" d="M{x} 0 L{640 + (x - 640) * 2.2:.0f} 360"/>')
        for j in range(7):
            yy = 40 + j * j * 7
            parts.append(f'<path class="gridline" d="M0 {yy} H1000"/>')
    elif kind == "symbol":
        parts.append(f'<g transform="translate(640 40) scale(2.2)">{_SYMBOL}</g>')
    else:
        raise SystemExit(f"illustration d'en-tête inconnue : {kind}")
    return (f'<svg class="head-art head-art-{kind}" viewBox="0 0 1000 360" preserveAspectRatio="xMaxYMid slice" '
            f'{DECOR}>{_grad(gid)}<g fill="none">{"".join(parts)}</g></svg>')


# --- Coloration du code Rust (à la construction, en classes CSS) ------------------------------

_RUST_KW = {
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if",
    "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self",
    "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "Some",
    "None", "Ok", "Err",
}
_TOKEN = re.compile(
    r"(?P<comment>//[^\n]*)"
    r"|(?P<string>\"(?:\\.|[^\"\\])*\")"
    r"|(?P<number>\b\d[\d_]*(?:\.\d+)?\b)"
    r"|(?P<macro>\b[a-z_][a-z0-9_]*!)"
    r"|(?P<ident>\b[A-Za-z_][A-Za-z0-9_]*\b)"
    r"|(?P<punct>[{}()\[\];:,.&|<>=?*+\-/])"
)


def highlight_rust(code: str) -> str:
    out: list[str] = []
    pos = 0
    for m in _TOKEN.finditer(code):
        out.append(html.escape(code[pos:m.start()]))
        kind = m.lastgroup
        text = html.escape(m.group(0))
        if kind == "ident":
            word = m.group(0)
            nxt = code[m.end():m.end() + 1]
            if word in _RUST_KW:
                kind = "kw"
            elif word[0].isupper():
                kind = "type"
            elif nxt == "(":
                kind = "fn"
            else:
                kind = None
        if kind:
            out.append(f'<span class="tk-{kind}">{text}</span>')
        else:
            out.append(text)
        pos = m.end()
    out.append(html.escape(code[pos:]))
    return "".join(out)


# --- Vignettes des scènes d'usage (vocabulaire du signal : écran à cellules, faisceau, caméra) ----

def _screen(x: float, y: float, w: float, h: float, cells: int = 6) -> str:
    rnd = random.Random(f"{x}{y}{w}")
    out = [f'<rect class="v-frame" x="{_f(x)}" y="{_f(y)}" width="{_f(w)}" height="{_f(h)}" rx="4"/>']
    cw, ch = (w - 8) / cells, (h - 8) / max(2, round(cells * h / w))
    rows = max(2, round(cells * h / w))
    for r in range(rows):
        for c in range(cells):
            if rnd.random() < 0.55:
                cls = "v-cell-b" if rnd.random() < 0.3 else "v-cell"
                out.append(f'<rect class="{cls}" x="{_f(x + 4 + c * cw + 0.8)}" y="{_f(y + 4 + r * ch + 0.8)}" '
                           f'width="{_f(cw - 1.6)}" height="{_f(ch - 1.6)}" rx=".6"/>')
    return "".join(out)


def _phone(x: float, y: float, h: float = 46, check: bool = True) -> str:
    w = h * 0.52
    out = [f'<rect class="v-frame" x="{_f(x)}" y="{_f(y)}" width="{_f(w)}" height="{_f(h)}" rx="5"/>',
           f'<circle class="v-lens" cx="{_f(x + w / 2)}" cy="{_f(y + 5)}" r="2"/>']
    if check:
        out.append(f'<path class="v-ok" d="M{_f(x + w * .3)} {_f(y + h * .55)} l{_f(w * .14)} {_f(w * .14)} l{_f(w * .26)} {_f(-w * .3)}"/>')
    return "".join(out)


def _beam(x1: float, y1: float, x2: float, y2: float, n: int = 4, spread: float = 14) -> str:
    out = []
    for i in range(n):
        dy = (i - (n - 1) / 2) * spread / max(1, n - 1)
        out.append(f'<path class="v-beam" d="M{_f(x1)} {_f(y1 + dy)} Q {_f((x1 + x2) / 2)} {_f((y1 + y2) / 2 + dy * .6)} {_f(x2)} {_f(y2)}"/>')
    return "".join(out)


def vignette(kind: str) -> str:
    p: list[str] = []
    if kind == "phone-phone":
        p += [_phone(14, 22, 52, False), _screen(18, 34, 19, 22, 4), _beam(40, 46, 118, 30), _phone(112, 22, 52)]
    elif kind == "pc-phone":
        p += [_screen(8, 18, 74, 46, 9), '<path class="v-frame" d="M30 70h30M45 64v6"/>', _beam(84, 40, 128, 30), _phone(122, 24, 50)]
    elif kind == "web-phone":
        p += ['<rect class="v-frame" x="6" y="12" width="84" height="58" rx="5"/><path class="v-frame" d="M6 22h84"/>',
              _screen(14, 28, 68, 36, 9), _beam(92, 46, 128, 30), _phone(122, 24, 50)]
    elif kind == "room":
        p += [_screen(52, 6, 56, 30, 8)]
        for i, x in enumerate((14, 46, 78, 110, 142)):
            p.append(_beam(80, 36, x + 7, 62, 2, 4))
            p.append(_phone(x, 60, 20, True))
    elif kind == "glasses":
        p += [_screen(6, 16, 70, 44, 8), _beam(78, 38, 118, 40),
              '<path class="v-frame" d="M112 40c0-6 4-9 10-9h8c6 0 10 3 10 9s-4 9-10 9h-8c-6 0-10-3-10-9zM140 40h6M146 40c0-6 4-9 10-9h0"/>',
              '<circle class="v-lens" cx="126" cy="40" r="2"/>']
    elif kind == "headset":
        p += [_screen(6, 16, 70, 44, 8), _beam(78, 38, 112, 42),
              '<path class="v-frame" d="M108 30c0-4 3-7 7-7h34c4 0 7 3 7 7v18c0 4-3 7-7 7h-10l-5-6h-4l-5 6h-10c-4 0-7-3-7-7z"/>',
              '<circle class="v-lens" cx="122" cy="34" r="2"/><circle class="v-lens" cx="142" cy="34" r="2"/>']
    elif kind == "device-screen":
        p += ['<rect class="v-frame" x="8" y="14" width="70" height="56" rx="6"/>', _screen(16, 22, 54, 30, 7),
              '<circle class="v-frame" cx="28" cy="61" r="4"/><circle class="v-frame" cx="44" cy="61" r="4"/>',
              _beam(80, 38, 124, 30), _phone(118, 24, 50)]
    elif kind == "config":
        p += [_screen(8, 18, 74, 46, 9), _beam(84, 40, 116, 40),
              '<rect class="v-frame" x="116" y="24" width="40" height="34" rx="6"/><circle class="v-lens" cx="136" cy="36" r="5"/>',
              '<path class="v-ok" d="M126 50h20"/>']
    elif kind == "room-closed":
        p += ['<rect class="v-wall" x="4" y="6" width="152" height="68" rx="8"/>', _screen(14, 20, 56, 36, 7),
              _beam(72, 38, 114, 30), _phone(110, 22, 44)]
    elif kind == "no-signal":
        p += [_screen(8, 18, 74, 46, 9), _beam(84, 40, 128, 30), _phone(122, 24, 50),
              '<path class="v-cross" d="M110 6l14 14M124 6l-14 14"/>',
              '<path class="v-frame" d="M100 13a10 10 0 0 1 14 0M97 9a15 15 0 0 1 20 0"/>']
    elif kind == "phone-offline":
        p += [_phone(14, 22, 52, False), _screen(18, 34, 19, 22, 4), _beam(40, 46, 118, 30), _phone(112, 22, 52),
              '<path class="v-cross" d="M72 6l12 12M84 6l-12 12"/>',
              '<path class="v-frame" d="M62 13a10 10 0 0 1 14 0M59 9a15 15 0 0 1 20 0"/>']
    elif kind == "radio-off":
        # antenne barrée au-dessus d'un écran qui émet vers un téléphone
        p += [_screen(8, 26, 70, 42, 9), _beam(80, 46, 124, 36), _phone(120, 28, 46),
              '<path class="v-frame" d="M43 22V8M37 12a8 8 0 0 1 12 0M33 8a13 13 0 0 1 20 0"/>',
              '<path class="v-cross" d="M31 4l24 18M55 4L31 22"/>']
    elif kind == "usb-off":
        # prise USB barrée à côté d'un écran ; la lumière passe vers le téléphone
        p += [_screen(30, 16, 64, 42, 8), '<path class="v-frame" d="M52 64h20M62 58v6"/>',
              '<path class="v-frame" d="M8 34h10v12H8zM18 37h6M18 43h6"/>',
              '<path class="v-cross" d="M4 30l24 20M28 30L4 50"/>',
              _beam(96, 37, 132, 32), _phone(128, 20, 44)]
    elif kind == "kiosk":
        # borne sur pied, trois passants avec leur téléphone
        p += [_screen(10, 8, 52, 40, 7), '<path class="v-frame" d="M36 48v22M26 72h20"/>']
        for i, (x, y) in enumerate(((100, 6), (124, 28), (96, 46))):
            p.append(_beam(64, 28, x + 6, y + 6, 2, 4))
            p.append(_phone(x, y, 26, True))
    elif kind == "lab":
        # écran sous mesure, caméra sur trépied et courbe de résultats
        p += [_screen(6, 12, 60, 40, 8), _beam(68, 32, 100, 30, 3, 8),
              '<rect class="v-frame" x="100" y="22" width="22" height="16" rx="3"/><circle class="v-lens" cx="111" cy="30" r="4"/>',
              '<path class="v-frame" d="M111 38v18M103 62l8-6 8 6"/>',
              '<path class="v-frame" d="M128 66h30M128 66V40"/>',
              '<path class="v-ok" d="M131 60l7-6 6 3 7-11 5-2"/>']
    elif kind == "airgap":
        p += [_screen(8, 18, 74, 46, 9), '<path class="v-cross" d="M2 74l18-6M2 68l18 6"/>',
              '<path class="v-frame" d="M10 74c4-6 10-6 14 0"/>', _beam(84, 40, 128, 30), _phone(122, 24, 50)]
    else:
        raise SystemExit(f"vignette inconnue : {kind}")
    return (f'<svg class="vignette" viewBox="0 0 164 80" width="164" height="80" {DECOR}>'
            f'<g fill="none" stroke-linecap="round" stroke-linejoin="round">{"".join(p)}</g></svg>')


# --- Graphiques de mesures (points), dessinés à la construction ---------------------------------

def dot_plot(rows: list[tuple[str, list[float], str]], lo: float, hi: float, step: float, unit: str,
             label: str, decimal_comma: bool = False) -> str:
    """Nuage de points horizontal : une rangée par condition, un point par essai, trait de médiane.

    rows : (libellé, valeurs, classe de série « c1 » ou « c2 »). Les libellés sont écrits en
    clair à gauche de chaque rangée : la couleur n'est jamais seule porteuse de l'identité."""
    left, right, top, rowh = 168, 18, 10, 46
    width = 640
    height = top + rowh * len(rows) + 34
    span = width - left - right

    def x(v: float) -> float:
        return left + (v - lo) / (hi - lo) * span

    def num(v: float) -> str:
        t = f"{v:g}"
        return t.replace(".", ",") if decimal_comma else t

    sep = " : " if decimal_comma else ": "
    out = [f'<svg class="dotplot" viewBox="0 0 {width} {height}" role="img" aria-label="{html.escape(label)}">']
    v = lo
    while v <= hi + 1e-9:
        out.append(f'<line class="dp-grid" x1="{_f(x(v))}" x2="{_f(x(v))}" y1="{top}" y2="{height - 26}"/>')
        out.append(f'<text class="dp-tick" x="{_f(x(v))}" y="{height - 8}" text-anchor="middle">{num(v)}</text>')
        v += step
    out.append(f'<text class="dp-tick" x="{width - right}" y="{height - 8}" text-anchor="end" dx="0" dy="-12">{html.escape(unit)}</text>')
    for i, (name, vals, cls) in enumerate(rows):
        cy = top + rowh * i + rowh / 2
        out.append(f'<text class="dp-label" x="0" y="{_f(cy + 5)}">{html.escape(name)}</text>')
        out.append(f'<line class="dp-row" x1="{left}" x2="{width - right}" y1="{_f(cy)}" y2="{_f(cy)}"/>')
        srt = sorted(vals)
        n = len(srt)
        med = srt[n // 2] if n % 2 else (srt[n // 2 - 1] + srt[n // 2]) / 2
        out.append(f'<line class="dp-med {cls}" x1="{_f(x(med))}" x2="{_f(x(med))}" y1="{_f(cy - 14)}" y2="{_f(cy + 14)}">'
                   f'<title>{html.escape(name)}{sep}{num(round(med, 2))} {html.escape(unit)}</title></line>')
        seen: dict[float, int] = {}
        for val in vals:
            # Valeurs égales : décalées verticalement pour que chaque essai reste visible.
            k = seen.get(val, 0)
            seen[val] = k + 1
            dy = 0 if k == 0 else (7 if k % 2 else -7) * ((k + 1) // 2)
            out.append(f'<circle class="dp-dot {cls}" cx="{_f(x(val))}" cy="{_f(cy + dy)}" r="6">'
                       f'<title>{html.escape(name)}{sep}{num(val)} {html.escape(unit)}</title></circle>')
    out.append("</svg>")
    return "".join(out)
