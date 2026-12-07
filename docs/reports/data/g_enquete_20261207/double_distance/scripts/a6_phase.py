#!/usr/bin/env python3
"""A6 (DIAGNOSTIC) : la pureté d'une rangée de règle dépend-elle de la phase sous-pixel des bandes
de règle par rapport à la grille des pixels de capture (repliement, moiré) ? Pour les images
détaillées du vidage par rangée, position capteur du centre de la première bande de chaque règle
(homographie des quatre centres de marqueurs du vidage par image), phase = partie fractionnaire
de l'abscisse ; part des rangées impures (pureté < 0,95) par huitième de phase ; inclinaison."""
import csv, sys, math, numpy as np
from collections import defaultdict
M, W, H = 20, 3200, 2000
src = np.array([[5*M, 5*M], [W-5*M, 5*M], [W-5*M, H-5*M], [5*M, H-5*M]], float)
def homog(dst):
    A = []
    for (x, y), (u, v) in zip(src, dst):
        A.append([x, y, 1, 0, 0, 0, -u*x, -u*y, -u]); A.append([0, 0, 0, x, y, 1, -v*x, -v*y, -v])
    return np.linalg.svd(np.array(A))[2][-1].reshape(3, 3)
for rows_path, img_path in zip(sys.argv[1::2], sys.argv[2::2]):
    imgs = {r['index']: r for r in csv.DictReader(open(img_path))}
    Hs = {}
    stats = {0: defaultdict(lambda: [0, 0]), 1: defaultdict(lambda: [0, 0])}
    tilt = []
    for r in csv.DictReader(open(rows_path)):
        if r['cote'] not in ('0', '1'):
            continue
        i = r['index']
        if i not in Hs:
            g = imgs[i]
            dst = np.array([[float(g[f'u{k}']), float(g[f'v{k}'])] for k in range(4)])
            Hs[i] = homog(dst)
            tilt.append(math.degrees(math.atan2(dst[1][1] - dst[0][1], dst[1][0] - dst[0][0])))
        side = int(r['cote']); y = float(r['y'])
        x = 28.5 if side == 0 else 3028.5
        p = Hs[i] @ np.array([x, y, 1.0]); u = p[0] / p[2]
        ph = int((u - math.floor(u)) * 8)
        imp = (1 - float(r['transition']) - float(r['exces_stable'])) < 0.95
        s = stats[side][ph]; s[0] += 1; s[1] += imp
    print(f'=== {rows_path.split("/c1/")[-1]} : inclinaison médiane du bord haut {np.median(tilt):.2f} degrés')
    for side in (0, 1):
        print(f'  côté {"gauche" if side == 0 else "droit"} : % impures par huitième de phase : ' +
              ' '.join(f'{100*b[1]/b[0]:.0f}' for k, b in sorted(stats[side].items())))
