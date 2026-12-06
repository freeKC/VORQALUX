"""CALCUL : couples de débits (récepteur faible, récepteur fort) atteignables sous contrainte
d'amplitude crête, pour quatre façons de servir deux récepteurs avec une même émission.

Modèle de débit (corrigé après relecture) : « MÊME FICHIER, CHACUN À SON DÉBIT » (question Q1).
Chaque récepteur reçoit l'information mutuelle de SON canal sur l'émission ENTIÈRE (tous les bits
émis), ce qui suppose un codage adapté à chaque récepteur (fontaine sans rendement fixe ou
redondance incrémentale) : FF1 actuel, à rendement LDPC fixe par bloc, ne l'a pas. Le même
comptage est appliqué aux quatre schémas (la première version comptait, pour la seule
superposition, I(b1;Y) au récepteur faible : comptage incohérent, retiré).

Schémas comparés (même écran, même surface, même cadence) :
  - partage de surface (témoin `binary_mix`) et partage du temps : combinaisons convexes de
    binaires à une seule taille de cellule (identiques dans ce modèle) ;
  - superposition hiérarchique d'amplitudes à une même taille de cellule (PAM-4 hiérarchique :
    bit fort ±Δ, bit faible ±a, Δ + a ≤ 0,5 ; chaque récepteur reçoit I(X;Y) de son canal,
    décodage à plusieurs étages, favorable au conventionnel) ;
  - couches de Haar (macro-cellule de 8 px, profondeur 2 : B à 8 px, E1 à 4 px, E2 à 2 px ;
    Δ + 3·a1 + 3·a2 ≤ 0,5, condition de non-écrêtage de MODULATIONS.md §1.1).
Toute combinaison convexe (surface ou temps) des points purs est admise dans chaque famille.

Modèle (hypothèses, toutes discutables, écrites dans le rapport) :
  H1  canal linéaire par échelle : un motif binaire ±A à l'échelle p (px écran) est reçu avec un
      rapport signal sur bruit γ = A²·γ1(p), où γ1(p) = (gain/bruit)² pour une amplitude 1 ;
  H2  γ1(p) du récepteur FORT (÷1, 0,92 px capteur par px écran) étalonné sur les étages de Haar
      MESURÉS à la séance 1 (A-d1, `stages.csv` : SNR mesuré / amplitude nominale²) ;
  H3  récepteur FAIBLE à ÷r : γ1_faible(p) = γ1_fort(p / r) (interpolation log-log, bornée aux
      échelles mesurées : au-dessus de 8 px on garde la valeur de 8 px) ;
  H4  couches orthogonales : aucune interférence entre étages ni entre cellules voisines au-delà
      de celle déjà contenue dans le bruit mesuré ; bruit indépendant de l'amplitude émise
      (optimiste pour les couches de faible amplitude : favorise Haar et la superposition) ;
  H5  information = capacité à entrée binaire équiprobable (BI-AWGN) de chaque bit ; aucune
      perte de code, aucun pilote, aucun en-tête ;
  H6  1 bit par px² et par état = 8 075 Kio/s (débit brut affiché de `p1d2-c1` à 15 états/s,
      même zone de données que la séance 1).

Usage : python -I -X utf8 docs/reports/data/multirecepteurs/theorie_couches.py [--out DIR]
Sorties : theorie_couches.csv (par régime : maximum du gain de Haar sur une grille de 1 000 parts,
puis neuf parts fixes ; colonne `gain_haar_sur_surface_pct` = gain de Haar, donc aussi de la
superposition, sur le seul partage binaire de surface ou de temps), impression des étalonnages.
"""

import csv
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
KIO_PER_BIT_PX2 = 8075.7  # H6

# H2 : (échelle px, SNR mesuré dB, amplitude nominale linéaire, source)
MEASURED = [
    (8.0, 10.625570, 0.20, "p1d2-c2-rs B"),
    (4.0, -0.581772, 0.055, "p1d2-c2-rs E1"),
    (2.0, -19.668322, 0.025, "p1d2-c2-rs E2"),
    (1.0, -43.104505, 0.0125, "p1d3-c1-rs E3"),
]
# Variante d'étalonnage (sensibilité) : étages de P0 à 4 et 2 px, plus favorables aux détails
# fins ; 1 px tiré de p1d2-c1-rs E2 (amplitude nominale 0,025 dans `stages.csv` ; la première
# version employait 0,0125 à tort, soit +6,0 dB sur γ1(1 px)).
MEASURED_ALT = [
    (8.0, 10.625570, 0.20, "p1d2-c2-rs B"),
    (4.0, 8.085353, 0.20, "p0-c2-rs B (4 px)"),
    (2.0, -6.046225, 0.055, "p0-c2-rs E1 (2 px)"),
    (1.0, -29.566222, 0.025, "p1d2-c1-rs E2 (1 px)"),
]


def gamma1_table(meas):
    return sorted((p, 10 ** (snr / 10) / (a * a)) for p, snr, a, _ in meas)


def gamma1(table, p):
    """γ1 à l'échelle p, interpolation log-log, bornée (H3)."""
    if isinstance(table, dict):  # récepteur « mur » : rien sous la coupure
        return table["g"] if p >= table["cut"] else 0.0
    if p >= table[-1][0]:
        return table[-1][1]
    if p <= table[0][0]:
        # sous 1 px : extrapolation de la pente 1→2 px (pire que mesuré)
        (p0, g0), (p1, g1) = table[0], table[1]
    else:
        for i in range(len(table) - 1):
            if table[i][0] <= p <= table[i + 1][0]:
                (p0, g0), (p1, g1) = table[i], table[i + 1]
                break
    t = (math.log(p) - math.log(p0)) / (math.log(p1) - math.log(p0))
    return math.exp(math.log(g0) + t * (math.log(g1) - math.log(g0)))


# --- capacités -----------------------------------------------------------------------------
_N = [(-8 + 16 * i / 800) for i in range(801)]
_W = [math.exp(-x * x / 2) / math.sqrt(2 * math.pi) * (16 / 800) for x in _N]


def c_bi(g):
    """Capacité BI-AWGN (bit) à SNR linéaire g (amplitude²/variance)."""
    if g <= 0:
        return 0.0
    s = math.sqrt(g)
    acc = 0.0
    for x, w in zip(_N, _W):
        z = -2 * g - 2 * s * x
        acc += w * (z / math.log(2) if z > 30 else math.log2(1 + math.exp(z)))
    return max(0.0, 1 - acc)


def _mix_entropy(points, sigma):
    """h(Y) (bits) pour Y = X + N(0, σ²), X uniforme sur `points` (intégration numérique)."""
    lo, hi = min(points) - 8 * sigma, max(points) + 8 * sigma
    n = 1200
    dy = (hi - lo) / n
    h = 0.0
    for i in range(n + 1):
        y = lo + i * dy
        f = sum(math.exp(-((y - x) ** 2) / (2 * sigma * sigma)) for x in points)
        f /= len(points) * sigma * math.sqrt(2 * math.pi)
        if f > 0:
            h -= f * math.log2(f) * dy
    return h


def superposition(delta, a, g1):
    """(I(b1;Y), I(b2;Y|b1)) pour X = ±Δ ±a, bruit de variance 1/g1 (amplitude 1 ↔ γ1)."""
    if g1 <= 0:
        return 0.0, 0.0
    sigma = 1 / math.sqrt(g1)
    pts = [delta + a, delta - a, -delta + a, -delta - a]
    hy = _mix_entropy(pts, sigma)
    hy_b1 = _mix_entropy([delta + a, delta - a], sigma)  # même entropie pour -Δ (symétrie)
    i_x = hy - math.log2(2 * math.pi * math.e * sigma * sigma) / 2
    i_b2_given_b1 = hy_b1 - math.log2(2 * math.pi * math.e * sigma * sigma) / 2
    return max(0.0, i_x - i_b2_given_b1), max(0.0, i_b2_given_b1)


# --- points purs ----------------------------------------------------------------------------
def binary_points(tf, tw, sizes=(16, 8, 4, 2, 1)):
    pts = []
    for c in sizes:
        rf = c_bi(0.25 * gamma1(tf, c)) / (c * c)
        rw = c_bi(0.25 * gamma1(tw, c)) / (c * c)
        pts.append((rw, rf, f"binaire {c} px"))
    return pts


def superposition_points(tf, tw, sizes=(16, 8, 4, 2)):
    pts = []
    for c in sizes:
        gf, gw = gamma1(tf, c), gamma1(tw, c)
        for k in range(1, 10):
            a = 0.5 * k / 20  # a de 0,025 à 0,225
            d = 0.5 - a
            w1, w2 = superposition(d, a, gw)
            f1, f2 = superposition(d, a, gf)
            # même fichier : chaque récepteur reçoit I(X;Y) = I(b1;Y) + I(b2;Y|b1) de son canal
            pts.append(((w1 + w2) / (c * c), (f1 + f2) / (c * c), f"superposition {c} px a={a:.3f}"))
    return pts


def haar_points(tf, tw, macro=8):
    """Haar profondeur 2 : B à 8 px, E1 à 4 px (3 bits), E2 à 2 px (12 bits) par macro."""
    pts = []
    steps = 40
    for i in range(1, steps + 1):
        delta = 0.5 * i / steps
        rest = (0.5 - delta) / 3  # a1 + a2 ≤ rest
        for j in range(0, 11):
            a1 = rest * j / 10
            a2 = rest - a1
            bits_f = (c_bi(delta * delta * gamma1(tf, 8)) + 3 * c_bi(a1 * a1 * gamma1(tf, 4))
                      + 12 * c_bi(a2 * a2 * gamma1(tf, 2)))
            bits_w = (c_bi(delta * delta * gamma1(tw, 8)) + 3 * c_bi(a1 * a1 * gamma1(tw, 4))
                      + 12 * c_bi(a2 * a2 * gamma1(tw, 2)))
            pts.append((bits_w / macro ** 2, bits_f / macro ** 2,
                        f"Haar Δ={delta:.3f} a1={a1:.3f} a2={a2:.3f}"))
    return pts


def upper_hull(points):
    """Enveloppe concave supérieure de (rw, rf) avec dominance (plus de rw, plus de rf)."""
    pts = sorted(set((round(p[0], 12), round(p[1], 12)) for p in points))
    hull = []
    for p in pts:
        while len(hull) >= 2:
            (x1, y1), (x2, y2) = hull[-2], hull[-1]
            if (x2 - x1) * (p[1] - y1) - (y2 - y1) * (p[0] - x1) >= 0:
                hull.pop()
            else:
                break
        hull.append(p)
    return hull


def best_strong(hull, rw_min):
    """Plus grand rf atteignable avec rw ≥ rw_min (combinaison convexe des points du bord)."""
    rw_min *= 1 - 1e-9  # arrondi de l'enveloppe
    best = None
    for (x1, y1), (x2, y2) in zip(hull, hull[1:]):
        if x2 < rw_min:
            continue
        if x1 >= rw_min:
            cand = y1
        else:
            t = (rw_min - x1) / (x2 - x1)
            cand = y1 + t * (y2 - y1)
        best = cand if best is None else max(best, cand)
    if hull and hull[-1][0] >= rw_min:
        best = hull[-1][1] if best is None else max(best, hull[-1][1])
    return best


def run(meas, label, out_rows, wall=False):
    tf = gamma1_table(meas)
    print(f"\n== étalonnage {label} : γ1 (dB) par échelle "
          + ", ".join(f"{p:g} px {10 * math.log10(g):.1f}" for p, g in tf))
    for r in ((8.0,) if wall else (1.5, 2.0, 3.0, 4.0)):
        if wall:  # faible idéalisé : voit 8 px et plus comme le fort, rien en dessous
            tw = {"cut": 8.0, "g": gamma1(tf, 8.0)}
        else:
            tw = [(p * r, g) for p, g in tf]  # γ1_faible(p) = γ1_fort(p/r)
        conv = binary_points(tf, tw) + superposition_points(tf, tw)
        haar = haar_points(tf, tw)
        h_conv = upper_hull(conv)
        h_all = upper_hull(conv + haar)
        h_bin = upper_hull(binary_points(tf, tw))
        rw_max = max(p[0] for p in conv + haar)
        rf_alone = max(p[1] for p in conv + haar)
        print(f"{'mur 8 px' if wall else '÷%g' % r} : faible seul ≤ {rw_max * KIO_PER_BIT_PX2:.0f} Kio/s, "
              f"fort seul ≤ {rf_alone * KIO_PER_BIT_PX2:.0f} Kio/s")
        # grille fine (1 000 parts) pour le maximum du gain, puis les parts publiées
        fine = []
        for i in range(1, 1001):
            rw = i / 1000 * rw_max
            c = best_strong(h_conv, rw)
            a = best_strong(h_all, rw)
            if a is not None and c:
                fine.append(((a / c - 1) * 100, i / 1000, rw, c, a))
        g = max(fine)
        # (le gain sur le seul partage binaire n'est publié qu'aux parts fixes : près de la
        # limite d'atteinte du binaire, son rapport diverge et n'a pas de sens)
        print(f"   grille fine : gain max de Haar sur le conventionnel {g[0]:+.3f} % à la part "
              f"{g[1]:.3f}")
        out_rows.append({
            "etalonnage": label, "facteur": "mur 8 px" if wall else r,
            "part_du_max_faible": f"max grille 1000 ({g[1]:.3f})",
            "faible_kio_s": round(g[2] * KIO_PER_BIT_PX2, 1), "fort_surface_kio_s": "",
            "fort_conventionnel_kio_s": round(g[3] * KIO_PER_BIT_PX2, 1),
            "fort_avec_haar_kio_s": round(g[4] * KIO_PER_BIT_PX2, 1),
            "gain_haar_pct": round(g[0], 3),
            "gain_haar_sur_surface_pct": "",
        })
        for share in (0.02, 0.05, 0.1, 0.2, 0.4, 0.6, 0.8, 0.95, 1.0):
            rw = share * rw_max
            b = best_strong(h_bin, rw)
            c = best_strong(h_conv, rw)
            a = best_strong(h_all, rw)
            gain = (a / c - 1) * 100 if (a is not None and c) else float("nan")
            out_rows.append({
                "etalonnage": label, "facteur": "mur 8 px" if wall else r, "part_du_max_faible": share,
                "faible_kio_s": round(rw * KIO_PER_BIT_PX2, 1),
                "fort_surface_kio_s": round(b * KIO_PER_BIT_PX2, 1) if b is not None else "",
                "fort_conventionnel_kio_s": round(c * KIO_PER_BIT_PX2, 1) if c is not None else "",
                "fort_avec_haar_kio_s": round(a * KIO_PER_BIT_PX2, 1) if a is not None else "",
                "gain_haar_pct": "" if math.isnan(gain) else round(gain, 1),
                "gain_haar_sur_surface_pct": round((a / b - 1) * 100, 1) if (a is not None and b) else "",
            })
            def k(x):
                return "      —" if x is None else f"{x * KIO_PER_BIT_PX2:7.1f}"
            print(f"   faible {rw * KIO_PER_BIT_PX2:7.1f} : fort surface {k(b)}, "
                  f"conventionnel {k(c)}, avec Haar {k(a)} ({gain:+.1f} %)")


def main():
    out_dir = HERE
    if "--out" in sys.argv:
        out_dir = sys.argv[sys.argv.index("--out") + 1]
    rows = []
    run(MEASURED, "principal (étages D2/D3)", rows)
    run(MEASURED_ALT, "variante (étages P0, détails fins favorisés)", rows)
    run(MEASURED, "principal, faible idéalisé en mur à 8 px", rows, wall=True)
    with open(os.path.join(out_dir, "theorie_couches.csv"), "w", encoding="utf-8",
              newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    main()
