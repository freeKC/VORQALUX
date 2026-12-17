#!/usr/bin/env python3
"""E2 (DIAGNOSTIC sur images brutes, correction de l'enquête double distance). Reprend
l'échantillonnage de A9 (double_distance/scripts/a9_recalage_regles.py, sans changement : trois
points à ±s/8, bilinéaire, homographie des quatre centres de marqueurs du vidage C1, décalage
horizontal dx en pixels ÉCRAN) et ajoute deux sorties :
  (1) le décalage optimal médian par dixième de hauteur de la règle (profil : uniforme, ou en arc
      comme une distorsion d'objectif entre deux marqueurs) ;
  (2) la sensibilité : amplitude relative à l'amplitude maximale quand on s'écarte de l'optimum de
      ±0,5 à ±3 px écran (même écart écran ≈ même écart capteur entre GC-E5 et GC-E5p).
Usage : e2_profil_decalage.py <capture> <diag_images.csv> <K>"""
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
    u = u - 0.5; v = v - 0.5
    u0 = np.floor(u).astype(int); v0 = np.floor(v).astype(int); fu = u - u0; fv = v - v0
    u0 = np.clip(u0, 0, w - 2); v0 = np.clip(v0, 0, h - 2)
    return (img[v0, u0] * (1-fu) * (1-fv) + img[v0, u0+1] * fu * (1-fv) + img[v0+1, u0] * (1-fu) * fv + img[v0+1, u0+1] * fu * fv)
rows = list(csv.DictReader(open(dump)))
ys = np.arange(200.5, 1800, 3.0)
dxs = np.arange(-6.5, 6.51, 0.5)
tenth = np.minimum(((ys - 200) / 1600 * 10).astype(int), 9)
best = {0: [], 1: []}
sens = {0: {k: [] for k in range(-6, 7)}, 1: {k: [] for k in range(-6, 7)}}
scales = []
n_img = 0
for r in rows[::K]:
    if float(r['fraction_propres']) < 0.05:
        continue
    n_img += 1
    scales.append(float(r['echelle']))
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
        amps = np.array(amps)
        jb = np.argmax(amps, axis=0)
        best[side].append(dxs[jb])
        top = np.maximum(amps[jb, np.arange(len(ys))], 1e-6)
        for k in range(-6, 7):
            j = jb + k
            ok = (j >= 0) & (j < len(dxs))
            sens[side][k].extend((amps[j[ok], np.arange(len(ys))[ok]] / top[ok]).tolist())
s = float(np.median(scales))
print(f'{cap.rstrip("/").split("/")[-1]} : images analysées {n_img} ; échelle médiane {s:.4f} px capture / px écran')
for side in (0, 1):
    b = np.array(best[side])  # (images, rangées)
    prof = [np.median(b[:, tenth == t]) for t in range(10)]
    print(f'  règle {"gauche" if side == 0 else "droite"} : décalage optimal médian par dixième de hauteur (haut -> bas, px écran) : '
          + ' '.join(f'{p:+.1f}' for p in prof))
    print(f'    soit en px capture : ' + ' '.join(f'{p*s:+.2f}' for p in prof))
    print('    amplitude relative à l\'optimum selon l\'écart (px écran : médiane) : '
          + ' ; '.join(f'{0.5*k:+.1f} : {np.median(sens[side][k]):.3f}' for k in range(-6, 7) if k != 0))
