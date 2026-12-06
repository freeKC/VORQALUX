"""Vérifications du correcteur (piste B, bord gauche) sur les pièces CSV de F-r3 (CALCUL).

1. Cartes 8 × 5 des diaphonies horizontale et verticale (moyenne pondérée par cellules d'état
   des 4 × 4 zones fines de chaque zone 8 × 5).
2. Test « à distance égale » : échelle locale sx interpolée (bilinéaire sur les 9 positions
   d'echelles.csv) au centre de chaque zone fine ; diaphonie horizontale des zones fines dont
   |sx − sx_centre| < 0,003 ; Spearman (diaphonie_h, |Δsx|) sur les 640 zones.
3. Spearman entre largeur des bords de règle (bords.csv, par bande) et diaphonie horizontale
   de la colonne de données voisine (zx 0 pour la règle gauche, zx 7 pour la droite).

Usage : verif_b.py DOSSIER_F-r3 SORTIE_CSV_CARTES
"""
import csv
import sys

d, out = sys.argv[1], sys.argv[2]
Z = list(csv.DictReader(open(f"{d}/zones_fines.csv", encoding="utf-8")))
E = {r["position"]: r for r in csv.DictReader(open(f"{d}/echelles.csv", encoding="utf-8"))}
B = list(csv.DictReader(open(f"{d}/bords.csv", encoding="utf-8")))


def rank(v):
    o = sorted(range(len(v)), key=lambda i: v[i])
    r = [0.0] * len(v)
    i = 0
    while i < len(o):
        j = i
        while j + 1 < len(o) and v[o[j + 1]] == v[o[i]]:
            j += 1
        for k in range(i, j + 1):
            r[o[k]] = (i + j) / 2
        i = j + 1
    return r


def spearman(a, b):
    ra, rb = rank(a), rank(b)
    n = len(a)
    ma, mb = sum(ra) / n, sum(rb) / n
    cov = sum((x - ma) * (y - mb) for x, y in zip(ra, rb))
    va = sum((x - ma) ** 2 for x in ra) ** 0.5
    vb = sum((y - mb) ** 2 for y in rb) ** 0.5
    return cov / (va * vb)


# 1. Cartes 8 × 5.
agg = {}
for r in Z:
    gx, gy = int(r["zx"]) // 4, int(r["zy"]) // 4
    w = float(r["etat_cellules"])
    a = agg.setdefault((gx, gy), [0.0, 0.0, 0.0, 0.0, 0.0])
    a[0] += w
    a[1] += w * float(r["diaphonie_h"])
    a[2] += w * float(r["diaphonie_v"])
    a[3] += float(r["etat_ber"]) * w
    a[4] += w * float(r["gain_bit"])
rows = []
for gy in range(5):
    for gx in range(8):
        a = agg[(gx, gy)]
        rows.append({"zx": gx, "zy": gy, "diaphonie_h": round(a[1] / a[0], 3),
                     "diaphonie_v": round(a[2] / a[0], 3), "ber_etat": round(a[3] / a[0], 4),
                     "gain_bit": round(a[4] / a[0], 1)})
with open(out, "w", encoding="utf-8", newline="") as f:
    w = csv.DictWriter(f, fieldnames=list(rows[0].keys()), lineterminator="\n")
    w.writeheader()
    w.writerows(rows)
for key in ("diaphonie_h", "diaphonie_v"):
    print(f"carte 8 × 5, {key} (haut en premier) :")
    for gy in range(5):
        print("  " + " ".join(f"{r[key]:.2f}" for r in rows if r["zy"] == gy))

# 2. Distance égale (échelle sx interpolée).
G = {("gauche", "haut"): "haut_gauche", ("centre", "haut"): "haut", ("droite", "haut"): "haut_droite",
     ("gauche", "centre"): "gauche", ("centre", "centre"): "centre", ("droite", "centre"): "droite",
     ("gauche", "bas"): "bas_gauche", ("centre", "bas"): "bas", ("droite", "bas"): "bas_droite"}
XS, YS = [200.0, 1600.0, 3000.0], [200.0, 1000.0, 1800.0]
XN, YN = ["gauche", "centre", "droite"], ["haut", "centre", "bas"]


def sx_at(x, y):
    i = 0 if x <= XS[1] else 1
    j = 0 if y <= YS[1] else 1
    tx = min(max((x - XS[i]) / (XS[i + 1] - XS[i]), 0.0), 1.0)
    ty = min(max((y - YS[j]) / (YS[j + 1] - YS[j]), 0.0), 1.0)
    v = lambda a, b: float(E[G[(XN[a], YN[b])]]["sx_med"])
    return ((1 - tx) * (1 - ty) * v(i, j) + tx * (1 - ty) * v(i + 1, j)
            + (1 - tx) * ty * v(i, j + 1) + tx * ty * v(i + 1, j + 1))


sc = float(E["centre"]["sx_med"])
dist, dh, near = [], [], []
for r in Z:
    s = sx_at(float(r["x_ecran"]), float(r["y_ecran"]))
    dist.append(abs(s - sc))
    dh.append(float(r["diaphonie_h"]))
    if abs(s - sc) < 0.003:
        near.append((float(r["diaphonie_h"]), int(r["zx"]), int(r["zy"]), float(r["etat_ber"]), s))
near.sort()
print(f"\nzones fines à |sx − sx_centre| < 0,003 : {len(near)} ; diaphonie_h de {near[0][0]:.3f} "
      f"(zx {near[0][1]}, zy {near[0][2]}, BER {100 * near[0][3]:.1f} %) à {near[-1][0]:.3f} "
      f"(zx {near[-1][1]}, zy {near[-1][2]}, BER {100 * near[-1][3]:.1f} %)")
print(f"Spearman (diaphonie_h, |Δsx|) sur {len(Z)} zones fines : {spearman(dh, dist):.2f}")
for name, (gx, gy) in (("bas-gauche", (0, 4)), ("centre", (3, 2)), ("haut-gauche", (0, 0))):
    zs = [r for r in Z if int(r["zx"]) // 4 == gx and int(r["zy"]) // 4 == gy]
    s = sum(sx_at(float(r["x_ecran"]), float(r["y_ecran"])) for r in zs) / len(zs)
    a = [x for x in rows if x["zx"] == gx and x["zy"] == gy][0]
    print(f"  {name} (8 × 5 : zx {gx}, zy {gy}) : sx {s:.4f}, diaphonie_h {a['diaphonie_h']:.3f}, "
          f"BER état {100 * a['ber_etat']:.1f} %")

# 3. Bords des règles contre diaphonie de la colonne voisine, par bande.
bands = {}
for r in B:
    m = r["mesure"]
    if m in ("regle_gauche", "regle_droite") and r["bande"] not in ("", "toutes", "-1"):
        bands.setdefault(m, {})[int(r["bande"])] = float(r["largeur_capteur_med"])
if bands:
    pts = []
    for m, gx in (("regle_gauche", 0), ("regle_droite", 7)):
        xs, ys = [], []
        for b, wd in sorted(bands.get(m, {}).items()):
            a = [x for x in rows if x["zx"] == gx and x["zy"] == b]
            if a:
                xs.append(wd)
                ys.append(a[0]["diaphonie_h"])
        pts += list(zip(xs, ys))
        print(f"\n{m} (bandes 0 à 4) : largeurs {xs} ; diaphonie_h zx {gx} : {ys} ; "
              f"Spearman {spearman(xs, ys):.2f}")
    print(f"Spearman sur les {len(pts)} points : "
          f"{spearman([p[0] for p in pts], [p[1] for p in pts]):.2f}")
else:
    print("\nbords.csv : mesures", sorted({r['mesure'] for r in B}))
