"""Autocorrélation de l'image BRUTE de F-r3 (REJEU, lecture seule de luma.raw), indépendante de
l'homographie, du recalage et de l'égaliseur : par zone 8 × 5 de la zone de données, fenêtre de
W × W pixels capteur centrée sur la zone, coefficient de corrélation entre I(u, v) et
I(u + k, v) (horizontal) ou I(u, v + k) (vertical), k = 1, 2, 3 pixels, moyenné sur quelques
images. Plus la corrélation à 2 px est forte, plus le flou est étendu dans cette direction (cellule
de 2 px écran ≈ 1,95 px capteur : un damier aléatoire net donne ≈ 0,1 à 2 px).

Centres des zones : interpolation bilinéaire par morceaux des 9 positions mesurées
(echelles.csv : u_capteur_med, v_capteur_med des bords et coins de la zone de données).

Usage : autocorr_brut.py LUMA_RAW ECHELLES_CSV SORTIE_CSV [W=120] [IMAGES=50,290,530,770]
"""
import csv
import sys

raw, ech, out = sys.argv[1:4]
W = int(sys.argv[4]) if len(sys.argv) > 4 else 120
FRAMES = [int(x) for x in (sys.argv[5] if len(sys.argv) > 5 else "50,290,530,770").split(",")]
WIDTH, HEIGHT = 3840, 2160
PLANE = WIDTH * HEIGHT
E = {r["position"]: (float(r["u_capteur_med"]), float(r["v_capteur_med"]))
     for r in csv.DictReader(open(ech, encoding="utf-8"))}
GRID = [["haut_gauche", "haut", "haut_droite"],
        ["gauche", "centre", "droite"],
        ["bas_gauche", "bas", "bas_droite"]]


def to_sensor(fx, fy):
    """Fraction (fx, fy) de la zone de données → (u, v) capteur."""
    i = 0 if fx <= 0.5 else 1
    j = 0 if fy <= 0.5 else 1
    tx = (fx - 0.5 * i) / 0.5
    ty = (fy - 0.5 * j) / 0.5
    p = lambda a, b: E[GRID[b][a]]
    u = ((1 - tx) * (1 - ty) * p(i, j)[0] + tx * (1 - ty) * p(i + 1, j)[0]
         + (1 - tx) * ty * p(i, j + 1)[0] + tx * ty * p(i + 1, j + 1)[0])
    v = ((1 - tx) * (1 - ty) * p(i, j)[1] + tx * (1 - ty) * p(i + 1, j)[1]
         + (1 - tx) * ty * p(i, j + 1)[1] + tx * ty * p(i + 1, j + 1)[1])
    return u, v


def corr(a, b):
    n = len(a)
    ma, mb = sum(a) / n, sum(b) / n
    sab = saa = sbb = 0.0
    for x, y in zip(a, b):
        dx, dy = x - ma, y - mb
        sab += dx * dy
        saa += dx * dx
        sbb += dy * dy
    return sab / (saa * sbb) ** 0.5 if saa > 0 and sbb > 0 else float("nan")


rows = []
with open(raw, "rb") as f:
    for zy in range(5):
        for zx in range(8):
            u, v = to_sensor((zx + 0.5) / 8, (zy + 0.5) / 5)
            u0, v0 = int(round(u)) - W // 2, int(round(v)) - W // 2
            acc = {}
            for fr in FRAMES:
                img = []
                for r in range(W + 3):
                    f.seek(fr * PLANE + (v0 + r) * WIDTH + u0)
                    img.append(f.read(W + 3))
                for k in (1, 2, 3):
                    ah, bh, av, bv = [], [], [], []
                    for r in range(W):
                        row = img[r]
                        ah.extend(row[0:W])
                        bh.extend(row[k:k + W])
                        av.extend(row[0:W])
                        bv.extend(img[r + k][0:W])
                    acc.setdefault(("h", k), []).append(corr(ah, bh))
                    acc.setdefault(("v", k), []).append(corr(av, bv))
            row = {"zx": zx, "zy": zy, "u_centre": round(u), "v_centre": round(v)}
            for (d, k), vals in sorted(acc.items()):
                row[f"corr_{d}{k}"] = round(sum(vals) / len(vals), 4)
                if k == 2:
                    row[f"corr_{d}2_min"] = round(min(vals), 4)
                    row[f"corr_{d}2_max"] = round(max(vals), 4)
            rows.append(row)
with open(out, "w", encoding="utf-8", newline="") as g:
    w = csv.DictWriter(g, fieldnames=list(rows[0].keys()), lineterminator="\n")
    w.writeheader()
    w.writerows(rows)
for key in ("corr_h2", "corr_v2"):
    print(f"{key} (8 × 5, haut en premier) :")
    for zy in range(5):
        print("  " + " ".join(f"{r[key]:.2f}" for r in rows if r["zy"] == zy))
