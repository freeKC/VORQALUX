#!/usr/bin/env python3
"""A8 (DIAGNOSTIC sur images.csv du verdict) : résidu de l'homographie (rms_px, pixels de capture,
et rapporté à la largeur d'une bande de règle) et rangées propres, hors images à cheval sur une
transition (phase temporelle 0,35 à 0,65 exclue, même ajustement que A7)."""
import csv, sys, numpy as np
for path in sys.argv[1:]:
    R = list(csv.DictReader(open(path)))
    t = np.array([int(r['ts_ns']) for r in R], float) / 1e9
    ok = [i for i, r in enumerate(R) if r['bandeau_haut'].isdigit()]
    c = np.array([int(R[i]['bandeau_haut']) for i in ok], float)
    A = np.c_[np.ones(len(ok)), t[ok] - t[0]]
    for _ in range(3):
        coef, *_ = np.linalg.lstsq(A, c, rcond=None); keep = np.abs(c - A @ coef) < 1.5; A, c = A[keep], c[keep]
    ph = (coef[0] + coef[1] * (t - t[0])) % 1.0
    m = (ph < 0.35) | (ph > 0.65)
    rms = np.array([float(r['rms_px']) for r in R]); cl = np.array([float(r['rangees_propres']) for r in R])
    sc = np.array([float(r['echelle']) for r in R])
    band = 13 * sc
    print(f'=== {path.split("/rx/")[-1]} : images hors transition {m.sum()}')
    print(f'  rms_px médian {np.median(rms[m]):.3f} px = {np.median(rms[m]/band[m]):.3f} bande de règle ; rangées propres moyennes {cl[m].mean():.3f}')
    print(f'  corrélation (rms_px, rangées propres) hors transition : {np.corrcoef(rms[m], cl[m])[0,1]:.3f}')
    q = np.quantile(rms[m], [1/3, 2/3])
    for lo, hi, nm in [(0, q[0], 'tiers bas'), (q[0], q[1], 'tiers moyen'), (q[1], 99, 'tiers haut')]:
        s = m & (rms >= lo) & (rms < hi)
        print(f'    {nm} : rms {rms[s].mean():.3f} px ; rangées propres {cl[s].mean():.3f}')
