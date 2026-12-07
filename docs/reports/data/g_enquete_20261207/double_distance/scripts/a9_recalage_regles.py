#!/usr/bin/env python3
"""A9 (DIAGNOSTIC sur images brutes) : les règles sont-elles lues au bon endroit ? Pour une image
sur K (hors images à cheval sur une transition), chaque règle est échantillonnée comme le front
(trois points à ±s/8 autour du centre de bande, interpolation bilinéaire, homographie des quatre
centres de marqueurs du vidage C1), avec un décalage horizontal dx (pixels ÉCRAN) ajouté ;
amplitude d'une rangée = médiane des |v(2i) − v(2i+1)|. On rapporte le décalage optimal par rangée
(pas de 0,5 px écran, ±6,5 px = ±une demi-bande) et le gain d'amplitude au décalage optimal."""
import sys, csv, json, numpy as np
cap, dump, K = sys.argv[1], sys.argv[2], int(sys.argv[3])
m = json.load(open(cap + '/meta.json')); w, h = m['width'], m['height']
raw = np.memmap(cap + '/luma.raw', dtype=np.uint8, mode='r')
M, W, H = 20, 3200, 2000
src = np.array([[5*M, 5*M], [W-5*M, 5*M], [W-5*M, H-5*M], [5*M, H-5*M]], float)
def homog(dst):
    A = []
    for (x, y), (u, v) in zip(src, dst):
        A.append([x, y, 1, 0, 0, 0, -u*x, -u*y, -u]); A.append([0, 0, 0, x, y, 1, -v*x, -v*y, -v])
    return np.linalg.svd(np.array(A))[2][-1].reshape(3, 3)
def bil(img, u, v):
    u = u - 0.5; v = v - 0.5  # convention du front : centre du pixel en +0,5 (Sensor::y)
    u0 = np.floor(u).astype(int); v0 = np.floor(v).astype(int); fu = u - u0; fv = v - v0
    u0 = np.clip(u0, 0, w - 2); v0 = np.clip(v0, 0, h - 2)
    return (img[v0, u0] * (1-fu) * (1-fv) + img[v0, u0+1] * fu * (1-fv) + img[v0+1, u0] * (1-fu) * fv + img[v0+1, u0+1] * fu * fv)
rows = list(csv.DictReader(open(dump)))
ys = np.arange(200.5, 1800, 3.0)
dxs = np.arange(-6.5, 6.51, 0.5)
best, gain, frac_off = {0: [], 1: []}, {0: [], 1: []}, {0: [], 1: []}
for r in rows[::K]:
    if float(r['fraction_propres']) < 0.05:
        continue  # image à cheval sur une transition
    i = int(r['index'])
    Hm = homog(np.array([[float(r[f'u{k}']), float(r[f'v{k}'])] for k in range(4)]))
    img = np.asarray(raw[i*w*h:(i+1)*w*h]).reshape(h, w).astype(float)
    for side in (0, 1):
        x0 = (20 if side == 0 else 3020) + 2
        amps = []
        for dx in dxs:
            vals = []
            for k in range(12):
                xc = x0 + 13*k + 6.5 + dx
                acc = 0
                for d in (-13/8, 0, 13/8):
                    X = np.full_like(ys, xc + d); P = Hm @ np.vstack([X, ys, np.ones_like(ys)])
                    acc = acc + bil(img, P[0]/P[2], P[1]/P[2])
                vals.append(acc / 3)
            vals = np.array(vals)
            amps.append(np.median(np.abs(vals[0::2] - vals[1::2]), axis=0))
        amps = np.array(amps)  # (dx, rangées)
        j0 = np.argmin(np.abs(dxs)); jb = np.argmax(amps, axis=0)
        best[side].extend(dxs[jb]); gain[side].extend(amps[jb, np.arange(len(ys))] / np.maximum(amps[j0], 1e-6))
        frac_off[side].append(np.median(dxs[jb]))
print(f'{cap.rstrip("/").split("/")[-1]} : images analysées {len(frac_off[0])}')
for side in (0, 1):
    b = np.array(best[side]); g = np.array(gain[side]); f = np.array(frac_off[side])
    print(f'  règle {"gauche" if side == 0 else "droite"} : décalage optimal par rangée (px écran) médiane {np.median(b):+.2f}, '
          f'écart interquartile {np.quantile(b,.75)-np.quantile(b,.25):.2f} ; |décalage| ≥ 3,25 px (1/4 de bande) : {100*np.mean(np.abs(b) >= 3.25):.0f} % ; '
          f'gain d\'amplitude au décalage optimal : médiane {np.median(g):.3f}, p90 {np.quantile(g,.9):.3f} ; '
          f'médiane par image : p10 {np.quantile(f,.1):+.2f} p90 {np.quantile(f,.9):+.2f}')
