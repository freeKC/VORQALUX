#!/usr/bin/env python3
"""A2 (DIAGNOSTIC sur sorties publiées) : pour c8:0, blocs décodés selon la couverture de l'état
(union des rangées propres) ; rangées propres par image au cours du temps (tranches de 5 s) ;
pertes c8:0 par tranche de temps."""
import csv, sys, os, statistics as st
from collections import defaultdict
base = sys.argv[1]
for p in sys.argv[2:]:
    d = os.path.join(base, p)
    so = list(csv.DictReader(open(os.path.join(d, 'ff1run_eq', 'state_obs.csv'))))
    sts = {r['compteur']: r for r in csv.DictReader(open(os.path.join(d, 'ff1run_eq', 'states.csv')))}
    print(f'=== {p}')
    bins = [(0, .2), (.2, .3), (.3, .4), (.4, .5), (.5, .6), (.6, .7), (.7, .8), (.8, .9), (.9, 1.01)]
    acc = defaultdict(lambda: [0, 0, 0])
    for r in so:
        if r['type'] != 'c8:0' or r['state'] not in sts:
            continue
        cov = int(r['clean_rows_union']) / int(r['rows'])
        for lo, hi in bins:
            if lo <= cov < hi:
                a = acc[(lo, hi)]
                a[0] += 1; a[1] += int(sts[r['state']]['produit_decodes']); a[2] += int(sts[r['state']]['produit_blocs'])
    print('c8:0 : couverture [lo,hi) -> états, blocs décodés / blocs')
    for k in bins:
        if k in acc:
            a = acc[k]; print(f'  [{k[0]:.1f},{k[1]:.1f}) états={a[0]} blocs {a[1]}/{a[2]} ({100*a[1]/max(a[2],1):.1f} %)')
    im = list(csv.DictReader(open(os.path.join(d, 'dec_eq', 'rapport', 'images.csv'))))
    t = defaultdict(list)
    for r in im:
        t[int(float(r['t_s']) // 5)].append(float(r['rangees_propres']))
    print('rangées propres moyennes par tranche de 5 s : ' + ' '.join(f'{st.mean(v):.2f}' for k, v in sorted(t.items())))
    fr = [float(r['rangees_propres']) for r in im]
    hist = [sum(1 for x in fr if lo <= x < hi) for lo, hi in [(0, .01), (.01, .25), (.25, .5), (.5, .75), (.75, .9), (.9, 1.01)]]
    print('histogramme rangées propres par image [0], ]0,.25[, [.25,.5[, [.5,.75[, [.75,.9[, [.9,1] : ', hist)
    # pertes c8:0 par tranche de temps (via ts de clôture des états)
    et = list(csv.DictReader(open(os.path.join(d, 'dec_eq', 'rapport', 'etats.csv'))))
    t0 = int(im[0]['ts_ns'])
    tb = defaultdict(lambda: [0, 0])
    for r in et:
        if r['type'] == 'c8:0':
            k = int((int(r['ts_cloture_ns']) - t0) / 1e9 // 10)
            tb[k][0] += int(r['decodes']); tb[k][1] += int(r['blocs'])
    print('c8:0 blocs décodés / blocs par tranche de 10 s : ' + ' '.join(f'{a}/{b}' for k, (a, b) in sorted(tb.items())))
