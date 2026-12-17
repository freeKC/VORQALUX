#!/usr/bin/env python3
"""A4 (DIAGNOSTIC sur les images brutes) : bruit par pixel de capture sur les plages FIXES des rampes
(noir, niveau 0, niveau 1, blanc ; gabarit peint une fois par l'émetteur), positions par
l'homographie des quatre centres de marqueurs donnés par le front (vidage C1). Pixels pris au plus
proche (aucune interpolation), résidu après ajustement d'un plan par plage, une image sur K."""
import sys, json, csv, numpy as np
cap, dump, K = sys.argv[1], sys.argv[2], int(sys.argv[3])
m = json.load(open(cap + '/meta.json')); w, h = m['width'], m['height']
raw = np.memmap(cap + '/luma.raw', dtype=np.uint8, mode='r')
M, W, H = 20, 3200, 2000
src = np.array([[5*M, 5*M], [W-5*M, 5*M], [W-5*M, H-5*M], [5*M, H-5*M]], float)
def homog(dst):
    A = []
    for (x, y), (u, v) in zip(src, dst):
        A.append([x, y, 1, 0, 0, 0, -u*x, -u*y, -u]); A.append([0, 0, 0, x, y, 1, -v*x, -v*y, -v])
    _, _, vt = np.linalg.svd(np.array(A)); return vt[-1].reshape(3, 3)
def mp(Hm, x, y):
    p = Hm @ np.vstack([x, y, np.ones_like(x)]); return p[0]/p[2], p[1]/p[2]
names = ['noir', 'niveau0', 'niveau1', 'blanc']
res = {(b, j): [] for b in range(2) for j in range(4)}
lev = {(b, j): [] for b in range(2) for j in range(4)}
rows = list(csv.DictReader(open(dump)))
for r in rows[::K]:
    i = int(r['index'])
    dst = np.array([[float(r[f'u{k}']), float(r[f'v{k}'])] for k in range(4)])
    if not np.isfinite(dst).all():
        continue
    Hm = homog(dst)
    img = np.asarray(raw[i*w*h:(i+1)*w*h]).reshape(h, w).astype(float)
    for b, yc in [(0, 8*M), (1, H-8*M)]:
        for j in range(4):
            x0 = 10*M + j*700; xs = np.arange(x0 + 100, x0 + 600, 1.0)
            pts = set()
            for dy in (-4, 0, 4):
                u, v = mp(Hm, xs, np.full_like(xs, yc + dy))
                for uu, vv in zip(np.rint(u).astype(int), np.rint(v).astype(int)):
                    if 0 <= uu < w and 0 <= vv < h:
                        pts.add((uu, vv))
            if len(pts) < 30:
                continue
            P = np.array(sorted(pts)); val = img[P[:, 1], P[:, 0]]
            A = np.c_[np.ones(len(P)), P[:, 0], P[:, 1]]
            coef, *_ = np.linalg.lstsq(A, val, rcond=None)
            res[(b, j)].append(np.std(val - A @ coef)); lev[(b, j)].append(val.mean())
print(f'{cap.rstrip("/").split("/")[-1]} : {len(rows[::K])} images (une sur {K})')
for b in range(2):
    for j in range(4):
        if res[(b, j)]:
            print(f'  rampe {"haut" if b == 0 else "bas"} {names[j]:8s} : niveau {np.median(lev[(b,j)]):6.1f} ; bruit (écart type résiduel) {np.median(res[(b,j)]):.2f} DN')
