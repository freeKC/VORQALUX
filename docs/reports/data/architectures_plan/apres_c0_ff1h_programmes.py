# -*- coding: utf-8 -*-
"""CALCUL de la révision FF1-H de l'ADR 0012 (sessions à types mêlés, 2026-12-05).

Python standard seulement. Lit les pièces de C0 du dépôt (lecture seule) :
  docs/reports/data/c0_calage/labo/information_directe.csv  (MESURE, labo, à la main)
  docs/reports/data/c0_calage/ff1/captures.csv              (REJEU de capture physique)
et reproduit la géométrie de `crates/fast/src/layout.rs` (CellGrid) et de
`crates/fast/src/ff1/geometry.rs` (Capacity), la table des codes de
`crates/softfec/src/code.rs` (FF1_CODES) et la formule du NET D5 (ADR 0013 D1 :
ε = 10 % fixe, 0,998 de manifeste).

Sorties (stdout, recopiées dans apres_c0_ff1h_programmes.out) :
  §1 contrôle de la géométrie contre la table D4 de l'ADR 0012 et les tests de geometry.rs ;
  §2 capacité par (cellule, code, M) sur 3200 × 2000 ;
  §3 octet [7] : quelles cellules tiennent dans 4 bits ;
  §4 échelle de récepteurs déclarée, px capteur par cellule, repères (marqueurs, bandeaux, règles) ;
  §5 prédiction du code admis par type et par récepteur (règle déclarée ci-dessous) ;
  §6 programmes : disposition, débit par récepteur, plage dynamique, coût au plus fort, fichier ;
  §7 volumes de capture par mode.

Règle de prédiction (HYPOTHÈSE déclarée, appliquée mécaniquement) :
  I(c, x) = information mesurée du point de MÊME cellule c dont le nombre de px capteur par
  cellule est le plus grand parmi ceux ≤ x (prudent : jamais d'interpolation vers le haut) ;
  à défaut, point de N'IMPORTE QUELLE cellule dans les mêmes conditions, étiqueté « croisé »
  (HYPOTHÈSE plus forte) ; à défaut, 0. Code admis : le plus haut code décidé (0 à 3) de
  rendement ≤ 0,80 × I (règle R / GMI de l'ADR 0013 D2.8). Pour la cellule de 2 px, I est la
  GMI de l'égaliseur à voisinage (`ff1-edge`, captures FF1 de C0) ; pour 3, 4, 8 px, I est
  l'information à décision dure du labo (sans égaliseur, plus prudente).
"""
import csv
import io
import os
import sys

sys.stdout.reconfigure(encoding="utf-8", newline="\n")

ICI = os.path.dirname(os.path.abspath(__file__))
C0 = os.path.normpath(os.path.join(ICI, "..", "c0_calage"))

# --- Géométrie (layout.rs, geometry.rs) -------------------------------------------------------
PILOT = 8
CODES = {0: (18720, 1, 3, 3), 1: (16576, 1, 2, 4), 2: (18088, 4, 7, 5), 3: (18576, 2, 3, 6)}
RATE = {k: v[1] / v[2] for k, v in CODES.items()}


def axis_pilots(n, p=PILOT):
    return 0 if n <= p // 2 else (n - p // 2 - 1) // p + 1


def grid(w, h, m, c):
    zw, zh = w - 20 * m, h - 20 * m
    cols, rows = zw // c, zh // c
    pil = axis_pilots(cols) * axis_pilots(rows)
    return cols, rows, pil, cols * rows - pil


def capacity(w, h, m, c, code):
    cols, rows, pil, d = grid(w, h, m, c)
    n, a, b, mm = CODES[code]
    blocks = d // n
    sym = blocks * mm - 1 if blocks else 0
    return {"cells": d, "pilots": pil, "blocks": blocks, "pad": d - blocks * n, "m": mm, "sym": sym}


def net(sym, f, eps=0.10):
    return sym * 256 * f / (1 + eps) * 0.998 / 1024


def out(s=""):
    print(s)


# --- §1 contrôles ------------------------------------------------------------------------------
out("§1 Contrôle de la géométrie (table D4 de l'ADR 0012, test adr_table_d4_blocks_and_padding)")
attendu = [(20, 0, 1102500, 58, 16740, 173), (20, 1, 1102500, 66, 8484, 263),
           (20, 2, 1102500, 60, 17220, 299), (12, 0, 1282050, 68, 9090, 203),
           (12, 1, 1282050, 77, 5698, 307), (20, 3, 1102500, 59, 6516, 353),
           (12, 3, 1282050, 69, 306, 413)]
for m, code, d, b, pad, sym in attendu:
    k = capacity(3200, 2000, m, 2, code)
    ok = (k["cells"], k["blocks"], k["pad"], k["sym"]) == (d, b, pad, sym)
    out(f"  M={m} code {code}: {k['cells']} cellules, {k['blocks']} blocs, bourrage {k['pad']}, "
        f"{k['sym']} symboles -> {'OK' if ok else 'ÉCART'}")
    assert ok
assert grid(3200, 2000, 20, 3)[3] == 489450  # test binary_2px_grid_counts de layout.rs
out("  cellule 3 px, M=20 : 489 450 cellules de données -> OK (layout.rs, binary_2px_grid_counts)")
out(f"  NET D5 code 3, 2 px, 20 états/s : {net(353, 20.0):.1f} Kio/s (P5 de l'ADR 0013 : 1 601,3)")
out()

# --- §2 capacité --------------------------------------------------------------------------------
CELLS = [2, 3, 4, 6, 8, 12, 16]
out("§2 Capacité par état, écran 3200 × 2000 (cellules de données, blocs B, symboles S = B·m − 1)")
for m in (20, 32):
    out(f"  M = {m} (zone de données {3200 - 20 * m} × {2000 - 20 * m} px)")
    for c in CELLS:
        cols, rows, pil, d = grid(3200, 2000, m, c)
        parts = []
        for code in range(4):
            k = capacity(3200, 2000, m, c, code)
            parts.append(f"code {code}: B={k['blocks']} S={k['sym']}")
        out(f"    c={c:2d} px : {cols}×{rows} cellules, {pil} pilotes, D={d} ; " + " ; ".join(parts))
out()

# --- §3 octet [7] ---------------------------------------------------------------------------------
out("§3 Octet [7] du bandeau = cellule (4 bits forts) ‖ code (4 bits faibles) (banner.rs l. 79, 111-112)")
for c in CELLS:
    out(f"  c={c:2d} : {'représentable' if c <= 15 else 'NON représentable (4 bits : 0 à 15)'}")
out()

# --- Pièces de C0 ---------------------------------------------------------------------------------


def lire(chemin):
    with io.open(chemin, "r", encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


points = []  # (cellule, px/cellule, information, source)
for r in lire(os.path.join(C0, "labo", "information_directe.csv")):
    if r["classe"] != "*" or r["modulation"] != "binary":
        continue
    lab = r["label"]
    if lab not in ("bin-c2", "bin-c3-rs", "bin-c4-rs", "bin-c8-rs"):
        continue
    c = int(r["taille_px_ecran"])
    if c == 2:
        continue  # la cellule de 2 px est prise sur les captures FF1 (égaliseur) ci-dessous
    x = float(r["echelle_mediane"]) * c
    points.append((c, x, float(r["I_bit_par_symbole"]), f"{r['etape']} {lab} (MESURE labo, I dure)"))
for r in lire(os.path.join(C0, "ff1", "captures.csv")):
    if "_x" in r["capture"]:
        continue  # rejeux réduits : REJEU NON VALIDÉ (K2 non tenu, D-k5), jamais un point de prédiction
    x = float(r["echelle_mediane"]) * 2
    points.append((2, x, float(r["gmi_egaliseur_edge"]),
                   f"{r['capture']} (REJEU de capture physique, GMI égaliseur)"))
# Cellule de 2 px en 720p : seul point, labo A-d6 bin-c2 (I dure, aucune capture FF1 en 720p).
for r in lire(os.path.join(C0, "labo", "information_directe.csv")):
    if r["etape"] == "A-d6" and r["label"] == "bin-c2" and r["classe"] == "*":
        points.append((2, float(r["echelle_mediane"]) * 2, float(r["I_bit_par_symbole"]),
                       "A-d6 bin-c2 (MESURE labo, I dure)"))
points.sort()
out("§4a Points mesurés (cellule, px capteur par cellule, information, source)")
for c, x, i, s in points:
    out(f"  c={c:2d}  {x:6.3f} px  I={i:.4f}  {s}")
out()


def plus_proche_dessous(pts, x):
    """Point de plus grand px/cellule ≤ x ; à égalité de px/cellule (à 0,01 près), le plus bas."""
    sous = [p for p in pts if p[1] <= x + 1e-9]
    if not sous:
        return None
    xm = max(q[1] for q in sous)
    return min((q for q in sous if q[1] >= xm - 0.01), key=lambda q: q[2])


REGLE = {"r": "prudente"}


def info(c, x):
    meme = [p for p in points if p[0] == c]
    bas = plus_proche_dessous(meme, x)
    if bas is not None:
        if REGLE["r"] == "interpolée":
            haut = [p for p in meme if p[1] > x + 1e-9]
            if haut:
                h = min(haut, key=lambda q: (q[1], q[2]))
                t = (x - bas[1]) / (h[1] - bas[1])
                return bas[2] + t * (h[2] - bas[2]), "même cellule", bas[3] + " / " + h[3]
        return bas[2], "même cellule", bas[3]
    p = plus_proche_dessous(points, x)
    if p is not None:
        return p[2], "croisé", p[3]
    return 0.0, "aucun point", "-"


def code_admis(i):
    ok = [k for k in range(4) if RATE[k] <= 0.80 * i + 1e-12]
    return max(ok, key=lambda k: RATE[k]) if ok else None


# --- §4 échelle de récepteurs ------------------------------------------------------------------
# échelle en équivalent 4K (px capteur 4K par px écran) ; facteur de mode = largeur / 3840 ;
# distance relative (1 = près, 2 = double distance : échelle ÷ 2).
CADRAGES = {
    "D-k4 (0,95)": {"4K": 0.95, "1440p": 0.95, "1080p": 0.95, "720p": 0.95, "360p": 0.95},
    "C0 (échelles médianes mesurées)": {"4K": 1.0407, "1440p": 1.0246, "1080p": 0.9902,
                                        "720p": 1.0006, "360p": 1.0006},
}
LARG = {"4K": 3840, "1440p": 2560, "1080p": 1920, "720p": 1280, "360p": 640}
ECHELLE = [  # (nom, mode, distance relative)
    ("E1 4K près", "4K", 1), ("E2 1440p près", "1440p", 1), ("E3 1080p près", "1080p", 1),
    ("E4 720p près", "720p", 1), ("E5 720p double distance", "720p", 2),
    ("E6 640×360 double distance", "360p", 2),
]
M_REF = 20


def echelle(cadrage, mode, dist):
    return CADRAGES[cadrage][mode] * LARG[mode] / 3840 / dist


out("§4b Échelle de récepteurs : px capteur par px écran, repères de trame (M = 20 et M = 32)")
out("   (marqueur : côté 6M, seuil du détecteur 10 px, detect.rs l. 85 ; cellule de bandeau : M ;")
out("    bande de règle : ⌊8M/12⌋ px, layout.rs l. 172-176 ; repère mesuré : A-d6, 720p, échelle 0,3335,")
out("    trame du labo M = 20 lue sur tous les états)")
for cad in CADRAGES:
    out(f"  cadrage {cad}")
    for nom, mode, dist in ECHELLE:
        s = echelle(cad, mode, dist)
        txt = []
        for m in (20, 32):
            mk, bd, rg = 6 * m * s, m * s, (8 * m // 12) * s
            etat = "marqueurs refusés (< 10 px)" if mk < 10 else (
                "bandeau/règles sous le repère mesuré" if rg < (8 * 20 // 12) * 0.3335 - 1e-9 else "dans le mesuré")
            txt.append(f"M={m}: marqueur {mk:5.1f} px, bandeau {bd:4.1f} px, règle {rg:4.1f} px ({etat})")
        out(f"    {nom:28s} échelle {s:6.4f} ; " + " | ".join(txt))
out()

# --- §5 prédiction par type ----------------------------------------------------------------------
TYPES = [(2, 3), (2, 0), (3, 3), (4, 3), (4, 0), (6, 3), (8, 3), (8, 0), (12, 3), (12, 0)]
out("§5 Code admis prédit par (cellule) et récepteur ; « - » : aucun code")
out("   règle prudente (en tête) ; règle interpolée : interpolation linéaire entre les deux points de")
out("   même cellule qui encadrent x (HYPOTHÈSE de monotonie), sinon règle prudente")
for cad, regle in [(c, r) for r in ("prudente", "interpolée") for c in CADRAGES]:
    REGLE["r"] = regle
    out(f"  règle {regle}, cadrage {cad}")
    for c in sorted({t[0] for t in TYPES}):
        row = []
        for nom, mode, dist in ECHELLE:
            x = c * echelle(cad, mode, dist)
            i, how, _ = info(c, x)
            k = code_admis(i)
            tag = "" if how == "même cellule" else ("*" if how == "croisé" else "°")
            row.append(f"{nom.split()[0]}:{'-' if k is None else k}{tag}({x:.2f})")
        out(f"    c={c:2d} : " + "  ".join(row))
out("    * : point d'une autre cellule (HYPOTHÈSE croisée) ; ° : aucun point mesuré ≤ x")
out()


def decodable(c, code, cad, mode, dist):
    i, how, _ = info(c, c * echelle(cad, mode, dist))
    k = code_admis(i)
    return k is not None and RATE[k] >= RATE[code] - 1e-12, how


# --- §6 programmes --------------------------------------------------------------------------------


def disposition(prog):
    """Règle de disposition de la révision FF1-H (section 1.2) : types placés par fréquence
    croissante (k, puis ordre de déclaration) ; le plus fréquent prend les cases restantes ; un
    type de k états essaie les décalages o ∈ [0, ⌈p/k⌉), positions o + ⌊j·p/k⌋ ; parmi les
    décalages dont toutes les positions sont libres, celui qui maximise la plus petite distance
    cyclique aux cases déjà prises (égalité : plus petit o) ; sinon, chaque position avance jusqu'à
    la première case libre et l'on garde le décalage de déplacement total minimal."""
    ks = [k for _, _, k in prog]
    p = sum(ks)
    slot = [None] * p
    ordre = sorted(range(len(ks)), key=lambda t: (ks[t], t))
    for idx, t in enumerate(ordre):
        k = ks[t]
        if idx == len(ordre) - 1:
            slot = [t if v is None else v for v in slot]
            break
        pris = [r for r in range(p) if slot[r] is not None]
        best = None
        for o in range(-(-p // k)):
            xs = [o + (j * p) // k for j in range(k)]
            if all(slot[x] is None for x in xs):
                sc = min((min((x - r) % p, (r - x) % p) for x in xs for r in pris), default=p)
                cle = (0, -sc, o)
                if best is None or cle < best[0]:
                    best = (cle, xs)
        if best is None:
            for o in range(-(-p // k)):
                essai = slot[:]
                cout = 0
                for j in range(k):
                    x, d = o + (j * p) // k, 0
                    while essai[(x + d) % p] is not None:
                        d += 1
                    essai[(x + d) % p] = t
                    cout += d
                cle = (1, cout, o)
                if best is None or cle < best[0]:
                    best = (cle, [r for r in range(p) if essai[r] == t])
        for x in best[1]:
            slot[x % p] = t
    assert all(slot.count(t) == k for t, k in enumerate(ks))
    return slot


PROGRAMMES = [
    ("P-A prudent (D-k3 b) : robuste c2 code 0", 20, [(2, 3, 12), (2, 0, 4)]),
    ("P-B prudent bis : robuste c3 code 3", 20, [(2, 3, 12), (3, 3, 4)]),
    ("P-C plage large, 5 types", 20, [(2, 3, 10), (3, 3, 3), (4, 3, 1), (8, 3, 1), (12, 3, 1)]),
    ("P-D plage large, 5 types, robustes renforcés", 20,
     [(2, 3, 8), (3, 3, 3), (4, 3, 2), (8, 3, 2), (12, 3, 1)]),
    ("P-C à M = 32", 32, [(2, 3, 10), (3, 3, 3), (4, 3, 1), (8, 3, 1), (12, 3, 1)]),
]
F_ETATS = 20.0  # tenue 6 (ADR 0013 D3 ; cadence mesurée F-r6 : 622 états en 31,1 s)
ref = net(capacity(3200, 2000, 20, 2, 3)["sym"], F_ETATS)
out(f"§6 Programmes (période 16, tenue 6, {F_ETATS:.0f} états/s, 3200 × 2000, NET D5 ε = 10 %)")
out(f"   référence FF1 à un type (c2 code 3, M = 20) : NET D5 = {ref:.1f} Kio/s")
for nom, m, prog in PROGRAMMES:
    p = sum(k for _, _, k in prog)
    slots = disposition(prog)
    noms = [f"c{c}:{code}" for c, code, _ in prog]
    out(f"  {nom} (M = {m}, p = {p})")
    out("    disposition (résidu du compteur → type) : " + " ".join(noms[t] for t in slots))
    nets = []
    for c, code, k in prog:
        cap = capacity(3200, 2000, m, c, code)
        nt = net(cap["sym"], F_ETATS)
        nets.append(nt)
        out(f"    c{c}:{code} x{k} : B={cap['blocks']} S={cap['sym']} NET type {nt:7.1f} Kio/s, "
            f"part {k}/{p}, apport {k / p * nt:7.1f}")
    for cad, regle in [(c, r) for r in ("prudente", "interpolée") for c in CADRAGES]:
        REGLE["r"] = regle
        res = []
        for nomr, mode, dist in ECHELLE:
            d, flags = 0.0, []
            for (c, code, k), nt in zip(prog, nets):
                ok, how = decodable(c, code, cad, mode, dist)
                if ok:
                    d += k / p * nt
                    if how != "même cellule":
                        flags.append(f"c{c}*")
            res.append((nomr, d, flags))
        out(f"    règle {regle}, cadrage {cad}")
        dfort = res[0][1]
        for nomr, d, flags in res:
            extra = f" (HYPOTHÈSE croisée : {', '.join(flags)})" if flags else ""
            out(f"      {nomr:28s} D = {d:8.1f} Kio/s{extra}")
        faibles = [(n, d) for n, d, _ in res if d > 0]
        n_f, d_f = faibles[-1]
        f_max = 48.0 * d_f  # D-k6 : 1,25 × F / D ≤ 60 s
        out(f"      plage dynamique D(E1) / D({n_f.split()[0]}) = {dfort / d_f:.1f} ; "
            f"coût au plus fort 1 − D(E1)/{ref:.1f} = {100 * (1 - dfort / ref):.1f} % "
            f"(référence à M = 20) ; fichier ≤ 48 s × D(faible) = {f_max:.0f} Kio")
        out(f"      durée de transfert du fort pour ce fichier : {f_max / dfort:.2f} s "
            f"({f_max / dfort * F_ETATS:.1f} états)")
out()

# --- §7 volumes ---------------------------------------------------------------------------------
out("§7 Volume des captures (plan Y seul, 30 i/s ; Gio = 2^30 o) et rapatriement à 9,0 Mio/s "
    "(plus bas mesuré en C0, seance/etapes.csv)")
for mode, (w, h), dur in [("4K", (3840, 2160), 10), ("4K", (3840, 2160), 25), ("1440p", (2560, 1440), 20),
                           ("1080p", (1920, 1080), 30), ("720p", (1280, 720), 60), ("360p", (640, 360), 60)]:
    octets = w * h * 30 * dur
    out(f"  {mode:6s} {dur:3d} s : {octets / 2**30:5.2f} Gio, rapatriement {octets / 2**20 / 9.0 / 60:4.1f} min")

# --- §8 mémoire des permutations ------------------------------------------------------------------
out()
out("§8 Mémoire de π et π⁻¹ (2 × 4 octets par cellule de données, geometry.rs l. 274-278), 3200 × 2000, M = 20")
tot = 0
for c in (2, 3, 4, 6, 8, 12):
    d = grid(3200, 2000, 20, c)[3]
    tot += 8 * d
    out(f"  c={c:2d} : {8 * d / 1e6:5.2f} Mo")
out(f"  six cellules : {tot / 1e6:5.2f} Mo (une paire π, π⁻¹ par cellule, partagée par les codes)")

# --- Ajout après relecture ------------------------------------------------------------------------
out()
out("§9 Capacité par écran émetteur (blocs par état B, cellule × code) ; « 0 » : format refusé (NoBlock)")
ECRANS = [("1920×1080", 1920, 1080), ("2560×1440", 2560, 1440), ("3200×2000", 3200, 2000), ("3840×2160", 3840, 2160)]
for m in (20, 32):
    out(f"  M = {m}")
    for nom_e, w, h in ECRANS:
        parts = []
        for c in (2, 3, 4, 6, 8, 12, 16):
            d = grid(w, h, m, c)[3]
            bl = [capacity(w, h, m, c, code)["blocks"] for code in range(4)]
            parts.append(f"c{c} D={d} B={'/'.join(str(b) for b in bl)}")
        out(f"    {nom_e:9s} : " + " ; ".join(parts))
out("  (B aux codes 0/1/2/3 ; G-C du registre unique : c2:3, c2:2, c4:3, c8:0 ; P-C : c12:3)")
out()
out("§10 Borne de mémoire des permutations (π et π⁻¹ : 2 × 4 octets par cellule de données, geometry.rs")
out("    l. 274-278 ; MAX_DATA_CELLS = 2²² = 4 194 304, geometry.rs l. 51)")
MAXD = 1 << 22
par_geo = 8 * MAXD
out(f"  une géométrie au plus grand format admis : {par_geo / 2**20:.0f} Mio")
out(f"  aujourd'hui (cache de 2 géométries, ff1/front.rs l. 991-992) : {2 * par_geo / 2**20:.0f} Mio")
out(f"  cache LRU de 8 géométries, chacune avec sa π (révision FF1-H § 6 initial) : {8 * par_geo / 2**20:.0f} Mio")
CELL6 = (2, 3, 4, 6, 8, 12)
ratio, c0max = max((sum((c0 / c) ** 2 for c in CELL6 if c >= c0), c0) for c0 in CELL6)
out(f"  borne retenue : π partagée par (L, H, M, cellule) dans la session courante, six cellules au plus ;")
out(f"    à (L, H, M) fixés, D(c) ≈ D(c0) × (c0/c)² ; pire cas : la plus petite cellule admise c0 = {c0max} px")
out(f"    au plafond (les plus petites refusées) ⇒ Σ ≤ {ratio:.3f} × MAX_DATA_CELLS : {8 * MAXD * ratio / 2**20:.1f} Mio ;")
out(f"    plus une géométrie étrangère (demi-images d'une autre session) : {8 * MAXD * (ratio + 1) / 2**20:.1f} Mio")
d32 = sum(grid(3200, 2000, 20, c)[3] for c in (2, 3, 4, 6, 8, 12))
out(f"  à 3200 × 2000, M = 20 : six cellules {8 * d32 / 1e6:.2f} Mo (§8)")
out()
out("§11 Note : les programmes du §6 (P-A à P-D) sont REMPLACÉS pour le registre de G par")
out("    apres_c0_registre.py (règle unique, échelle unique, G-A et G-C) ; ils restent ici pour mémoire.")
out()
out("§12 Chiffres cités par la révision corrigée (CALCUL)")
pc = [(2, 3, 10), (3, 3, 3), (4, 3, 1), (8, 3, 1), (12, 3, 1)]
sym_p = sum(k * capacity(3200, 2000, 20, c, code)["sym"] for c, code, k in pc)
q = -(-((1028 + 2) * 110) // 100)
passage = 32 * q / (sym_p / 16)
out(f"  P-C : {sym_p} symboles par période de 16 états ({sym_p / 16:.2f} par état) ; fichier de 8 Mio = 32 chunks, "
    f"Q = {q} : un passage ≈ {passage:.0f} états, dont ≈ {passage / 16:.1f} états c12")
for nom, p, k in (("P-C, c12:3", 16, 1), ("P-A, c2:0", 16, 4)):
    pas = p / k
    out(f"  politique de saut de la première rédaction, {nom} (un état sur {pas:g}) : déclenchement après "
        f"8 × {pas:g} = {8 * pas:g} états ({8 * pas / F_ETATS:.1f} s) ; saut maximal 64 × {pas:g} = {64 * pas:g} "
        f"états ({64 * pas / F_ETATS:.1f} s)")
out(f"  table T contestée : deux périodes à p = 64 = {2 * 64 / F_ETATS:.1f} s")
with io.open(os.path.join(C0, "geometrie", "incident.csv"), "r", encoding="utf-8", newline="") as f:
    n_inc = sum(1 for _ in csv.DictReader(f))
out(f"  incident de cadrage de R1 (geometrie/incident.csv) : {n_inc} images, soit {n_inc / 30:.1f} s à 30 i/s")
