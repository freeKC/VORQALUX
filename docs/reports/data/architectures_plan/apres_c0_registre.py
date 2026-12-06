"""Registre de G PROVISOIRE, UNIQUE (ADR 0013, révision après C0, corrigée après relecture ; ADR 0012,
révision FF1-H). CALCUL seulement ; aucune mesure nouvelle.

Ce script remplace les deux tableaux antérieurs (ADR 0013 Rév. d : G-A / G-B / G-C en p = 8, 4, 10 ;
ADR 0012 § 6 bis : P-A / P-C). Une seule échelle de récepteurs, une seule règle de prédiction, des
programmes écrits dans la grammaire de `--program` de l'ADR 0012 (p ∈ {16, 32, 64}, disposition par
la règle de l'ADR 0012 § 1.2, reproduite ici).

Entrées (lecture seule) :
- ../c0_calage/labo/information_directe.csv : information DURE par cellule (MESURE à la main, labo de
  C0, trame lab-frame) ; lignes binaires `bin-c<c>` et `bin-c<c>-rs`, toutes les prises directes
  (A-m1 4K, A-m5 1440p, A-m3 et A-d3 1080p, A-m6 et A-d6 720p) ;
- ../c0_calage/ff1/captures.csv : GMI des captures FF1 physiques de C0 (produit et égaliseur à
  voisinage), échelle médiane mesurée ; rejeux réduits exclus (D-k5) ;
- ../ff1_L8c/quatre_rafales/ai1/F-r<n>/variantes.csv et echelles.csv : GMI des quatre rafales 4K de la
  séance B (produit, variante `produit` ; égaliseur, variante `isi-produit+produit`, code 3) et
  échelle locale au centre de l'image (médiane des images ; définition différente de l'échelle
  médiane globale de C0) ; REJEU de captures physiques à la main, en information comme C0.

Règle de prédiction UNIQUE (HYPOTHÈSE déclarée ; appliquée par la fonction `info`, figée au gel) :
  x = s_mode × c (pixels de mode par cellule) ; points de MÊME cellule (2 px : captures FF1 dans la
  configuration de décodage du registre ; 3, 4, 8 px : labo) ; à x égal à 0,01 px près, la valeur
  la plus basse.
  (1) x dans le domaine des points de même cellule : interpolation linéaire entre les deux points
      qui encadrent x (« même cellule ») ; au-dessus du plus grand point : sa valeur ;
  (2) x sous le plus petit point de même cellule : interpolation linéaire entre le point du labo
      (toute cellule) immédiatement inférieur et le plus petit point de même cellule
      (« HYPOTHÈSE croisée ») ; aucune cellule sans point propre (6 et 12 px) : interpolation entre
      points du labo de toutes cellules (« HYPOTHÈSE croisée »).
  Code admis : R ≤ 0,80 × I, codes décidés 0 à 3. Variante PRUDENTE publiée à côté, jamais utilisée
  pour le verdict : point de même cellule immédiatement inférieur, sinon point du labo
  immédiatement inférieur.
La fonction est appliquée, après la séance, à l'échelle MÉDIANE MESURÉE de chaque prise ; les
tableaux ci-dessous l'appliquent au cadrage visé 0,95 (D-k4) et aux échelles de C0.

Usage (depuis ce dossier) : python -I apres_c0_registre.py > apres_c0_registre.out
"""
import csv
import io
import json
import math
import os
import sys

sys.stdout.reconfigure(encoding="utf-8", newline="\n")

ICI = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.normpath(os.path.join(ICI, ".."))


def lire(*chemin):
    with io.open(os.path.join(DATA, *chemin), "r", encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


# --- Géométrie (crates/fast/src/layout.rs, ff1/geometry.rs) ; codes (crates/softfec/src/code.rs) ---
CODES = {0: (18720, 3, 1 / 3), 1: (16576, 4, 1 / 2), 2: (18088, 5, 4 / 7), 3: (18576, 6, 2 / 3)}
F_ETATS = 20.0           # tenue 6 à 120 Hz (cadence mesurée de F-r6 : 20,000 états/s)
SEUIL_R = 0.80
CHUNK_KIO = 256          # Manifest::CHUNK_SIZE = 262 144 o
K_CHUNK = 1028           # symboles par chunk plein : (262 144 + 32·32) / 256 (manifest.rs l. 219-221)


def axe(n, p=8):
    return 0 if n <= p // 2 else (n - p // 2 - 1) // p + 1


def cellules(c, L=3200, H=2000, M=20):
    zl, zh = L - 20 * M, H - 20 * M
    cols, rows = zl // c, zh // c
    return cols * rows - axe(cols) * axe(rows)


def blocs_symb(c, k, L=3200, H=2000, M=20):
    n, m, _ = CODES[k]
    b = cellules(c, L, H, M) // n
    return b, (b * m - 1 if b else 0)


def net(c, k, L=3200, H=2000, M=20, f=F_ETATS):
    """NET D5 plein temps (ADR 0013 D1 : ε = 10 %, 0,998 de manifeste), Kio/s."""
    return blocs_symb(c, k, L, H, M)[1] * 256 * f / 1024 / 1.10 * 0.998


assert cellules(2) == 1102500 and [blocs_symb(2, k)[0] for k in range(4)] == [58, 66, 60, 59]
assert abs(net(2, 3) - 1601.34) < 0.01

# --- Points mesurés ------------------------------------------------------------------------------
LABO = []   # (cellule, x, I, source)
for r in lire("c0_calage", "labo", "information_directe.csv"):
    if r["classe"] != "*" or r["modulation"] != "binary":
        continue
    c = int(r["taille_px_ecran"])
    if c < 2:
        continue
    LABO.append((c, float(r["echelle_mediane"]) * c, float(r["I_bit_par_symbole"]),
                 f"{r['etape']} {r['label']} ({r['capture']})"))
FF1 = []    # (x, {config: I}, source, échelle, nature)
for r in lire("c0_calage", "ff1", "captures.csv"):
    if "_x" in r["capture"]:
        continue
    FF1.append((2 * float(r["echelle_mediane"]),
                {"egaliseur": float(r["gmi_egaliseur_edge"]), "produit": float(r["gmi_produit_run"])},
                f"{r['capture']} (C0, {r['mode']})", float(r["echelle_mediane"]), "REJEU C0"))
SEANCE_B = {}
for raf in ("F-r1", "F-r2", "F-r3", "F-r4"):
    base = ("ff1_L8c", "quatre_rafales", "ai1", raf)
    v = {x["variante"]: x for x in lire(*base, "variantes.csv") if x["code"] == "3"}
    s = [float(x["sx_med"]) for x in lire(*base, "echelles.csv") if x["position"] == "centre"][0]
    g = {"egaliseur": float(v["isi-produit+produit"]["gmi"]), "produit": float(v["produit"]["gmi"])}
    SEANCE_B[raf] = (s, g)
    FF1.append((2 * s, g, f"{raf} (séance B, 4K)", s, "REJEU séance B"))
CADRAGE_B = {r["rafale"]: (float(r["cadrage_echelle"]), r["tenue"], r["code"])
             for r in lire("ff1_seanceB", "rafales.csv")}


def pts_meme(c, cfg):
    if c == 2:
        return sorted((x, g[cfg], src) for x, g, src, _, _ in FF1)
    return sorted((x, i, src) for cc, x, i, src in LABO if cc == c)


PTS_LABO = sorted((x, i, src) for _, x, i, src in LABO)


def dessous(P, x):
    s = [p for p in P if p[0] <= x + 1e-9]
    if not s:
        return None
    xm = max(p[0] for p in s)
    return min((p for p in s if p[0] >= xm - 0.01), key=lambda p: p[1])


def dessus(P, x):
    s = [p for p in P if p[0] > x + 1e-9]
    if not s:
        return None
    xm = min(p[0] for p in s)
    return min((p for p in s if p[0] <= xm + 0.01), key=lambda p: p[1])


def lin(a, b, x):
    return a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])


def info(c, x, cfg="egaliseur", regle="unique"):
    """(I, nature) ; nature « même cellule » ou « croisée »."""
    P = pts_meme(c, cfg)
    if regle == "prudente":
        b = dessous(P, x)
        if b:
            return b[1], "même cellule"
        b = dessous(PTS_LABO, x)
        return (b[1] if b else 0.0), "croisée"
    if P and x >= P[0][0] - 1e-9:
        b, h = dessous(P, x), dessus(P, x)
        return (lin(b, h, x) if h else b[1]), "même cellule"
    b = dessous(PTS_LABO, x)
    if P:
        h = min((p for p in P if p[0] <= P[0][0] + 0.01), key=lambda p: p[1])
        return (lin(b, h, x) if b else 0.0), "croisée"
    h = dessus(PTS_LABO, x)
    if b and h:
        return lin(b, h, x), "croisée"
    return (b[1] if b else 0.0), "croisée"


def admis(c, k, x, cfg="egaliseur", regle="unique"):
    i, nat = info(c, x, cfg, regle)
    return CODES[k][2] <= SEUIL_R * i + 1e-12, nat


# --- Échelle de récepteurs (UNIQUE) ---------------------------------------------------------------
# (nom, mode, largeur, distance relative, priorité de la prise G-C, description)
ECHELLE = [
    ("E1", "3840x2160", 3840, 1, "4K de près"),
    ("E2", "2560x1440", 2560, 1, "1440p de près"),
    ("E3", "1920x1080", 1920, 1, "1080p de près"),
    ("E4", "1280x720", 1280, 1, "720p de près"),
    ("E5'", "640x360", 640, 1, "640 × 360 de près (mode direct)"),
    ("E5", "1280x720", 1280, 2, "720p à double distance (HYPOTHÈSE de distance)"),
    ("E6", "640x360", 640, 2, "640 × 360 à double distance (le plus loin visé)"),
]
NOMS = [e[0] for e in ECHELLE]


def s_mode(e, s4k=0.95):
    _, _, w, d, _ = next(x for x in ECHELLE if x[0] == e)
    return s4k * w / 3840 / d


# C0 : échelles médianes mesurées par mode (captures.csv, information_directe.csv) ; 640 × 360 : celle
# du 720p (aucune capture).
S4K_C0 = {"3840x2160": 1.0407, "2560x1440": 1.0246, "1920x1080": 0.9902, "1280x720": 1.0006,
          "640x360": 1.0006}


def s_mode_c0(e):
    _, mode, w, d, _ = next(x for x in ECHELLE if x[0] == e)
    return S4K_C0[mode] * w / 3840 / d


def marqueurs_px(e, M=20, s4k=0.95):
    return 6 * M * s_mode(e, s4k)


TYPES_MENU = [(c, k) for c in (2, 3, 4, 6, 8, 12) for k in range(4)]


def menu_best(e, sm):
    best = (0.0, None, "")
    if 6 * 20 * sm < 10:   # marqueurs < 10 px (detect.rs) : rien de synchronisé à M = 20
        return best
    for c, k in TYPES_MENU:
        ok, nat = admis(c, k, sm * c)
        if ok and net(c, k) > best[0]:
            best = (net(c, k), (c, k), nat)
    return best


# --- Disposition (ADR 0012 § 1.2) ---------------------------------------------------------------
def disposition(prog):
    ks = [k for _, _, k in prog]
    p = sum(ks)
    assert p in (16, 32, 64), p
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
                essai, cout = slot[:], 0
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


# --- Planchers (écrits avant G) -------------------------------------------------------------------
D_MIN = 1.25 * 2 * CHUNK_KIO / 60      # deux chunks en moins de 60 s, marge 1,25 (D-k6)
ETA_MIN = 0.25
BLOCS_MIN = 300                        # blocs d'un type sur les états vus sur 4 marqueurs
T_FICHIER_MIN = 5.0                    # s : en dessous, débit de fichier non significatif

PROGRAMMES = [
    ("G-A", "prudent, 2 types de 2 px", "c2:3x10,c2:0x6", 12 * 1024, "c2:0",
     ["E1", "E3", "E4"]),
    ("G-C", "plage large, 4 types de 2 à 8 px", "c2:3x4,c2:2x3,c4:3x4,c8:0x5", 2 * CHUNK_KIO,
     "c2:2,c4:3,c8:0", NOMS),
    ("G-B", "RETIRÉ (robuste c2:2, égaliseur) : calculé pour mémoire", "c2:3x12,c2:2x4", 12 * 1024,
     "c2:2", ["E1", "E3"]),
]


def analyse(spec):
    out = []
    for ent in spec.split(","):
        c, rest = ent[1:].split(":")
        code, n = rest.split("x")
        out.append((int(c), int(code), int(n)))
    return out


def recepteur(prog, e, sm, cfg="egaliseur", regle="unique"):
    p = sum(k for _, _, k in prog)
    lus, nats, d = [], [], 0.0
    if 6 * 20 * sm >= 10:
        for c, k, n in prog:
            ok, nat = admis(c, k, sm * c, cfg, regle)
            if ok:
                lus.append((c, k, n))
                nats.append(nat)
                d += n / p * net(c, k)
    return lus, nats, d


def fmt_types(lus):
    return " ".join(f"c{c}:{k}" for c, k, _ in lus) or "aucun"


print("# Registre de G provisoire UNIQUE (CALCUL ; règle unique déclarée ; figé par l'orchestrateur)")
print()
print("## 1. Points mesurés")
print("### 1a. Cellule de 2 px : captures FF1 physiques à la main (GMI, REJEU)")
print("source,echelle_eq4K,px_mode_par_cellule,gmi_produit,gmi_egaliseur,R3_sur_gmi_produit,nature")
for x, g, src, s, nat in sorted(FF1):
    print(f"{src},{s:.4f},{x:.3f},{g['produit']:.4f},{g['egaliseur']:.4f},{CODES[3][2] / g['produit']:.3f},{nat}")
print()
print("Séance B : échelle de cadrage (1920 × 1080, avant la rafale) contre échelle locale au centre de la rafale :")
for raf, (s, g) in SEANCE_B.items():
    cad, tenue, code = CADRAGE_B[raf]
    print(f"- {raf} (code affiché {code}, tenue {tenue}) : cadrage {cad:.4f}, centre {s:.4f}")
gp = [g["produit"] for x, g, src, s, nat in FF1 if x > 1.5]
ge = [g["egaliseur"] for x, g, src, s, nat in FF1 if x > 1.5]
print(f"GMI à 4K (six prises, C0 et séance B) : produit {min(gp):.4f} à {max(gp):.4f} ; "
      f"égaliseur {min(ge):.4f} à {max(ge):.4f}")
print()
print("### 1b. Labo, information dure par cellule (MESURE à la main) ; 2 px du labo : points croisés seulement")
for c, x, i, src in sorted(LABO):
    print(f"- c = {c} px, {x:.3f} px de mode par cellule : I = {i:.4f} ({src})")
print()
print("### 1c. Contrôle : « même information à pixels de mode égaux » à 2 px par cellule")
a = min((p for p in LABO if p[0] == 4 and abs(p[1] - 2.04) < 0.01), key=lambda p: p[2])
f6 = next(p for p in FF1 if p[2].startswith("F-r6"))
print(f"- labo, cellule de 4 px à {a[1]:.3f} px : I dure {a[2]:.4f} ({a[3]}) ; produit FF1, cellule de 2 px "
      f"à {f6[0]:.3f} px : GMI {f6[1]['produit']:.4f} ({f6[2]}) : l'hypothèse est RÉFUTÉE par C0")
print()

print("## 2. Échelle de récepteurs (unique) et repères de trame à M = 20")
print("recepteur,mode,description,s_mode_095,s_mode_C0,marqueur_px_095,bande_regle_px_095,bandeau_px_095")
for e, mode, w, d, desc in ECHELLE:
    sm = s_mode(e)
    print(f"{e},{mode},{desc},{sm:.4f},{s_mode_c0(e):.4f},{6 * 20 * sm:.1f},{13 * sm:.2f},{20 * sm:.2f}")
print("(marqueur : côté 6M, seuil 10 px, detect.rs ; bande de règle ⌊8M/12⌋ = 13 px, limite ≈ 1,5 px ;"
      " E6 : marqueurs sous le seuil, non synchronisable à M = 20)")
print()

print("## 3. Information et code admis par cellule (configuration égaliseur aux 2 px ; I dure du labo ailleurs)")
print("recepteur,cellule,x_095,I_unique,nature,code_unique,I_prudente,code_prudent,x_C0,code_unique_C0,code_prudent_C0")
for e in NOMS:
    for c in (2, 3, 4, 6, 8, 12):
        out = [e, f"c{c}"]
        for sm in (s_mode(e), s_mode_c0(e)):
            x = sm * c
            iu, nat = info(c, x)
            ip, _ = info(c, x, regle="prudente")
            ku = [k for k in range(4) if CODES[k][2] <= SEUIL_R * iu + 1e-12]
            kp = [k for k in range(4) if CODES[k][2] <= SEUIL_R * ip + 1e-12]
            if sm == s_mode(e):
                out += [f"{x:.3f}", f"{iu:.4f}", nat, str(max(ku)) if ku else "-", f"{ip:.4f}",
                        str(max(kp)) if kp else "-"]
            else:
                out += [f"{x:.3f}", str(max(ku)) if ku else "-", str(max(kp)) if kp else "-"]
        print(",".join(out))
print()
print("Meilleur type à un seul type (menu : cellules 2 à 12 px, codes 0 à 3), règle unique, 0,95 : D*(r)")
DSTAR = {}
for e in NOMS:
    d, t, nat = menu_best(e, s_mode(e))
    DSTAR[e] = d
    print(f"- {e} : " + (f"c{t[0]}:{t[1]} {d:.1f} Kio/s ({nat})" if t else "aucun (marqueurs < 10 px)"))
print(f"Écart physique prédit D*(E1) / D*(r) : " + " ; ".join(
    f"{e} {DSTAR['E1'] / DSTAR[e]:.1f}" for e in NOMS if DSTAR[e] > 0))
print()

print("## 4. Programmes du registre (grammaire `--program` de l'ADR 0012 ; NET D5, M = 20, 20 états/s, écran 3200 × 2000)")
print(f"Planchers écrits avant G : D(r) ≥ D_min = 1,25 × 2 chunks / 60 s = {D_MIN:.2f} Kio/s ; "
      f"η_r ≥ {ETA_MIN} ; F ≥ 2 chunks ({2 * CHUNK_KIO} Kio) pour G-C ; contiguïté E1 → r.")
REG = {}
for nom, desc, spec, F, types5, echelle in PROGRAMMES:
    prog = analyse(spec)
    p = sum(n for _, _, n in prog)
    slots = disposition(prog)
    print()
    print(f"### {nom} : {desc}")
    print(f"- `--program \"{spec}\"` ; p = {p} ; table T (résidu → type) : "
          + " ".join(f"c{prog[t][0]}:{prog[t][1]}" for t in slots))
    for c, k, n in prog:
        b, s = blocs_symb(c, k)
        print(f"  c{c}:{k} x{n} : B = {b}, S = {s}, NET plein temps {net(c, k):.1f}, apport {n / p * net(c, k):.1f} Kio/s, "
              f"blocs par seconde {n / p * F_ETATS * b:.1f}")
    print(f"- fichier F = {F} Kio ({math.ceil(F / CHUNK_KIO)} chunk(s)) ; condition 5 : `--types {types5}`")
    dense = max(prog, key=lambda t: net(t[0], t[1]))
    lignes = []
    contigu, p_rmin = True, None
    for e in echelle:
        sm = s_mode(e)
        lus, nats, d = recepteur(prog, e, sm)
        lusp, _, dp = recepteur(prog, e, sm, regle="prudente")
        lus_np, _, d_np = recepteur(prog, e, sm, cfg="produit")
        lus0, _, d0 = recepteur(prog, e, s_mode_c0(e))
        best_prog = max((net(c, k) for c, k, _ in lus), default=0.0)
        eta_p = d / best_prog if best_prog else 0.0
        eta_m = d / DSTAR[e] if DSTAR[e] else 0.0
        robuste = min(lus, key=lambda t: net(t[0], t[1])) if lus else None
        d_rob = robuste[2] / p * net(robuste[0], robuste[1]) if robuste else 0.0
        t_dk6 = 1.25 * F / d if d else float("inf")
        t_rob = 1.25 * F / d_rob if d_rob else float("inf")
        lim = [t for t in lus if (t[0], t[1]) != (dense[0], dense[1])]
        d5 = sum(n / p * net(c, k) for c, k, n in lim)
        compte = d > 0 and d >= D_MIN and eta_p >= ETA_MIN - 1e-9 and contigu
        if not compte:
            contigu = False
        elif e != "E1":
            p_rmin = (e, d)
        croisee = "oui" if "croisée" in nats else "non"
        lignes.append((e, lus, d, eta_p, eta_m, t_dk6, t_rob, d5, compte))
        print(f"  {e} : types lus {fmt_types(lus)} (croisée : {croisee}) ; D = {d:.1f} ; η_prog {eta_p:.3f} ; "
              f"η_menu {eta_m:.3f} ; 1,25 F / D = {t_dk6:.1f} s ; type le plus robuste seul : {t_rob:.1f} s ; "
              f"sans le type dense : {d5:.1f} Kio/s ; compté dans P : {'oui' if compte else 'non'}")
        print(f"      variantes : prudente {fmt_types(lusp)} D = {dp:.1f} ; sans égaliseur {fmt_types(lus_np)} "
              f"D = {d_np:.1f} ; échelles de C0 {fmt_types(lus0)} D = {d0:.1f}")
    d1 = lignes[0][2]
    s_cout = 1 - d1 / net(2, 3)
    print(f"- coût au plus fort S = 1 − D(E1) / NET(c2:3) plein temps = 1 − {d1:.1f} / {net(2, 3):.1f} = {100 * s_cout:.1f} %")
    if p_rmin:
        e, dr = p_rmin
        print(f"- plage dynamique prédite P = D(E1) / D({e}) = {d1:.1f} / {dr:.1f} = {d1 / dr:.1f} "
              f"(écart physique D*(E1)/D*({e}) = {DSTAR['E1'] / DSTAR[e]:.1f} × rapport des efficacités "
              f"η_menu {lignes[0][4]:.3f} / {next(l[4] for l in lignes if l[0] == e):.3f})")
    t1 = F / d1
    print(f"- fort : fichier en {t1:.2f} s ; débit de fichier {'significatif' if t1 >= T_FICHIER_MIN else 'NON significatif (< 5 s)'}")
    REG[nom] = {"programme": spec, "p": p, "table_T": [f"c{prog[t][0]}:{prog[t][1]}" for t in slots],
                "fichier_kio": F, "condition_5_types": types5,
                "decodage": "fast-decode --neighbor-eq (verdict) ; sans égaliseur publié",
                "predictions_095": {l[0]: {"types": fmt_types(l[1]), "D_kio_s": round(l[2], 1),
                                           "eta_prog": round(l[3], 3), "compte": l[8]} for l in lignes}}
print()
print("Plage mesurable en débit de fichier : t(faible) ≤ 60 s et t(fort) ≥ 5 s ⇒ P_fichier ≤ 60 / 5 = 12 ; "
      f"pour que E1 de G-C dure 5 s, F ≥ 5 × D(E1) ; la plage de G-C se publie donc en NET D5.")
print()

print("## 5. Sensibilité au cadrage (règle unique ; fenêtre D-k4 0,93 et 0,97)")
for nom, desc, spec, F, types5, echelle in PROGRAMMES[:2]:
    prog = analyse(spec)
    for s4k in (0.93, 0.97):
        row = []
        for e in echelle:
            lus, _, d = recepteur(prog, e, s_mode(e, s4k))
            row.append(f"{e} {fmt_types(lus)} {d:.1f}")
        print(f"- {nom} à {s4k} : " + " ; ".join(row))
print()

print("## 6. Durées de capture (CALCUL, règle écrite avant G)")
print("E1 : max(12 s ; 1,25 F / D(E1) ; 300 blocs du type le plus rare) + 1 s ; E2 : max(20 s ; 1,25 F / D(types lus "
      "par E3), monotonie en résolution, HYPOTHÈSE ; 300 blocs) ; E3 et au-delà : max(20 s ; 1,25 F / D(type le plus "
      "robuste lu seul) + 1 s ; 300 blocs du type le plus rare) ; point négatif prédit : 20 s")
DUREES = {}
for nom, desc, spec, F, types5, echelle in PROGRAMMES[:2]:
    prog = analyse(spec)
    p = sum(n for _, _, n in prog)
    for e in echelle:
        lus, _, d = recepteur(prog, e, s_mode(e))
        if not lus:
            DUREES[(nom, e)] = 20
            print(f"- {nom} {e} : aucun type prédit (point négatif) : 20 s")
            continue
        rare = min((n / p * F_ETATS * blocs_symb(c, k)[0], f"c{c}:{k}") for c, k, n in lus)
        t300 = BLOCS_MIN / rare[0]
        if e == "E1":
            base, lib = 1.25 * F / d, "1,25 F / D(E1)"
            t = max(12, math.ceil(max(base, t300) + 1))
        elif e == "E2":
            l3, _, d3 = recepteur(prog, "E3", s_mode("E3"))
            base, lib = 1.25 * F / d3, "1,25 F / D(types de E3)"
            t = max(20, math.ceil(max(base, t300)))
        else:
            rob = min(lus, key=lambda q: net(q[0], q[1]))
            base, lib = 1.25 * F / (rob[2] / p * net(rob[0], rob[1])), f"1,25 F / D({fmt_types([rob])} seul)"
            t = max(20, math.ceil(max(base, t300) + 1))
        DUREES[(nom, e)] = t
        print(f"- {nom} {e} : {lib} = {base:.1f} s ; 300 blocs de {rare[1]} : {t300:.1f} s ; durée retenue {t} s")
print()

print("## 7. Rebouclage des ESI (carrousel déterministe ; sched/fast.rs l. 251-271, l. 372)")
for nom, desc, spec, F, types5, echelle in PROGRAMMES[:2]:
    prog = analyse(spec)
    p = sum(n for _, _, n in prog)
    m_max = max(CODES[k][1] for _, k, _ in prog)
    q = math.ceil((K_CHUNK + 2) * 1.10)
    e_pas = q + m_max
    tours = (1 << 24) // e_pas
    sym_etat = sum(n * blocs_symb(c, k)[1] for c, k, n in prog) / p
    chunks = math.ceil(F / CHUNK_KIO)
    etats_tour = chunks * q / sym_etat
    print(f"- {nom} : Q = {q}, E = Q + m_max = {e_pas}, tours avant rebouclage ⌊2²⁴ / E⌋ = {tours} ; "
          f"{sym_etat:.1f} symboles par état ; {etats_tour:.1f} états par tour ; rebouclage après "
          f"{tours * etats_tour / F_ETATS / 60:.0f} min d'émission continue")
print()

print("## 8. Registre proposé (JSON, à figer par l'orchestrateur avec les SHA-256 des fichiers)")
print(json.dumps({"echelle": {e: {"mode": m, "distance": d, "s_mode_095": round(s_mode(e), 4)}
                              for e, m, w, d, _ in ECHELLE},
                  "regle": "unique (docstring de apres_c0_registre.py), appliquée à l'échelle médiane mesurée",
                  "planchers": {"D_min_kio_s": round(D_MIN, 2), "eta_min": ETA_MIN,
                                "F_min_chunks_G_C": 2, "blocs_min_type": BLOCS_MIN},
                  "programmes": {k: v for k, v in REG.items() if k != "G-B"}},
                 ensure_ascii=False, indent=1))
