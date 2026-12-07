#!/usr/bin/env python3
"""A3 (DIAGNOSTIC sur le vidage par image du binaire rustiné, réglages du verdict) : règles
(amplitude, bruit relatif, pureté par côté, désaccords), rangées propres, et mouvement de l'écran
dans l'image (centre et coins par l'homographie du front : vitesse en pixels de capture par image,
en cellules c8:0, rotation), avec corrélations."""
import csv, sys, math, statistics as st
def q(v, p):
    v = sorted(v); return v[min(len(v) - 1, max(0, round((len(v) - 1) * p)))]
def corr(a, b):
    ma, mb = st.mean(a), st.mean(b)
    sa = math.sqrt(sum((x - ma) ** 2 for x in a)); sb = math.sqrt(sum((y - mb) ** 2 for y in b))
    return sum((x - ma) * (y - mb) for x, y in zip(a, b)) / (sa * sb) if sa and sb else float('nan')
for path in sys.argv[1:]:
    R = [r for r in csv.DictReader(open(path))]
    f = lambda k: [float(r[k]) for r in R]
    print(f'=== {path.split("/c1/")[-1]} : {len(R)} images analysées (verrouillées et ancrées)')
    sc = f('echelle')
    cell8 = 8 * st.median(sc)
    print(f'  échelle médiane {st.median(sc):.4f} px capture / px écran ; cellule c8:0 = {cell8:.3f} px ; bande de règle (13 px écran) = {13*st.median(sc):.2f} px')
    for k in ['ampl_g', 'ampl_d', 'bruit_g', 'bruit_d', 'pur_med_g', 'pur_med_d', 'fraction_propres']:
        v = [x for x in f(k) if not math.isnan(x)]
        print(f'  {k}: médiane {st.median(v):.4f} ; p10 {q(v,.1):.4f} ; p90 {q(v,.9):.4f}')
    rows = f('rangees')
    for k in ['pur_ok_g', 'pur_ok_d', 'desaccords', 'propres']:
        v = [a / b for a, b in zip(f(k), rows)]
        print(f'  {k} / rangées : moyenne {st.mean(v):.3f}')
    # mouvement : déplacement du centre d'une image à la suivante (indices consécutifs seulement)
    idx = [int(r['index']) for r in R]
    uc, vc = f('uc'), f('vc')
    u0, v0, u1, v1 = f('u0'), f('v0'), f('u1'), f('v1')
    sp, rot, spd_fr, clean_fr = [], [], [], []
    for i in range(1, len(R)):
        if idx[i] - idx[i - 1] != 1:
            continue
        d = math.hypot(uc[i] - uc[i - 1], vc[i] - vc[i - 1])
        a1 = math.atan2(v1[i] - v0[i], u1[i] - u0[i]); a0 = math.atan2(v1[i - 1] - v0[i - 1], u1[i - 1] - u0[i - 1])
        sp.append(d); rot.append(abs(a1 - a0) * 180 / math.pi)
        spd_fr.append(d); clean_fr.append(float(R[i]['fraction_propres']))
    pose = 8.0 / 33.333
    print(f'  déplacement du centre entre images consécutives (px capture, 33,3 ms) : médiane {st.median(sp):.3f} ; p90 {q(sp,.9):.3f} ; p99 {q(sp,.99):.3f} ; n = {len(sp)}')
    print(f'    soit pendant la pose de 8 ms (si mouvement uniforme) : médiane {st.median(sp)*pose:.3f} px = {st.median(sp)*pose/cell8:.3f} cellule c8:0 ; p90 {q(sp,.9)*pose/cell8:.3f} cellule')
    print(f'  rotation entre images (degrés) : médiane {st.median(rot):.4f} ; p90 {q(rot,.9):.4f}')
    print(f'  position du centre : u {min(uc):.1f} à {max(uc):.1f} ; v {min(vc):.1f} à {max(vc):.1f} (étendue {max(uc)-min(uc):.1f} × {max(vc)-min(vc):.1f} px)')
    print(f'  corrélation (déplacement, fraction propre) : {corr(spd_fr, clean_fr):.3f}')
    # fraction propre selon la vitesse (terciles)
    pairs = sorted(zip(spd_fr, clean_fr))
    n = len(pairs)
    for a, b, name in [(0, n // 3, 'tiers lent'), (n // 3, 2 * n // 3, 'tiers moyen'), (2 * n // 3, n, 'tiers rapide')]:
        sub = pairs[a:b]
        print(f'    {name} : déplacement {st.mean(x for x,_ in sub):.3f} px ; fraction propre moyenne {st.mean(y for _,y in sub):.3f}')
