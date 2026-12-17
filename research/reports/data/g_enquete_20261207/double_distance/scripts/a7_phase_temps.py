#!/usr/bin/env python3
"""A7 (DIAGNOSTIC sur images.csv du verdict) : rangées propres d'une image selon la phase de son
horodatage capteur dans l'état affiché (0 = début d'un état). Phase par ajustement linéaire
compteur du bandeau haut = a + b·t sur les images dont le bandeau haut est lu ; le bandeau haut
est lu en début de lecture de l'image (décalage constant, sans effet sur la forme)."""
import csv, sys, numpy as np
for path in sys.argv[1:]:
    R = list(csv.DictReader(open(path)))
    t = np.array([int(r['ts_ns']) for r in R], float) / 1e9
    ok = [i for i, r in enumerate(R) if r['bandeau_haut'].isdigit()]
    c = np.array([int(R[i]['bandeau_haut']) for i in ok], float)
    A = np.c_[np.ones(len(ok)), t[ok] - t[0]]
    for _ in range(3):
        coef, *_ = np.linalg.lstsq(A, c, rcond=None)
        res = c - A @ coef
        keep = np.abs(res) < 1.5
        A, c = A[keep], c[keep]
    a, b = coef
    ph = (a + b * (t - t[0])) % 1.0
    cl = np.array([float(r['rangees_propres']) for r in R])
    print(f'=== {path.split("/rx/")[-1]} : {b:.4f} états/s ; résidu médian {np.median(np.abs(res[keep])):.3f} état')
    print('  rangées propres moyennes par dixième de phase : ' + ' '.join(f'{cl[(ph >= k/10) & (ph < (k+1)/10)].mean():.2f}' for k in range(10)))
    print('  part des images à moins de 5 % de rangées propres, par dixième : ' + ' '.join(f'{(cl[(ph >= k/10) & (ph < (k+1)/10)] < 0.05).mean():.2f}' for k in range(10)))
