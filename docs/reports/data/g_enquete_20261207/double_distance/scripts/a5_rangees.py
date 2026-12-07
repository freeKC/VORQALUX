#!/usr/bin/env python3
"""A5 (DIAGNOSTIC, vidage par rangée, réglages du verdict) : pourquoi une rangée de règle n'est
pas propre. Par côté : part des rangées lues dont le terme de transition (bit qui change entre
deux états voisins) ou l'excès du pire bit stable dépasse 0,025 (pureté < 0,95 si la somme dépasse
0,05) ; répartition selon la hauteur dans l'écran ; sc (bruit relatif / 2)."""
import csv, sys, statistics as st
from collections import defaultdict
for path in sys.argv[1:]:
    R = list(csv.DictReader(open(path)))
    summ = [r for r in R if r['cote'] == '9']
    rows = [r for r in R if r['cote'] in ('0', '1')]
    print(f'=== {path.split("/c1/")[-1]} : {len(summ)} images résumées, {len(rows)} rangées détaillées')
    for k, name in [('transition', 'gauche'), ('exces_stable', 'droite')]:
        pass
    tot = [[0, 0, 0, 0], [0, 0, 0, 0]]
    for r in summ:
        for side, col in [(0, 'transition'), (1, 'exces_stable')]:
            a = [int(x) for x in r[col].split('|')]
            for i in range(4):
                tot[side][i] += a[i]
    for side in range(2):
        n, t, s, b = tot[side]
        print(f'  côté {"gauche" if side == 0 else "droit"} : rangées lues {n} ; transition seule {100*t/n:.1f} % ; excès stable seul {100*s/n:.1f} % ; les deux {100*b/n:.1f} %')
    # détail : impureté (pureté = 1 - tr - se) par tranche de hauteur écran
    by = defaultdict(lambda: [0, 0, 0, 0])
    trs, ses, scs = [], [], []
    for r in rows:
        y = float(r['y']); tr = float(r['transition']); se = float(r['exces_stable'])
        k = int((y - 200) / 160)
        b = by[k]; b[0] += 1; b[1] += (1 - tr - se) < 0.95; b[2] += tr >= 0.025; b[3] += se >= 0.025
        trs.append(tr); ses.append(se); scs.append(float(r['sc']))
    print('  par dixième de hauteur de la zone de données (haut -> bas) : % impures (pureté < 0,95) [transition, excès stable]')
    print('   ' + ' '.join(f'{100*b[1]/b[0]:.0f}[{100*b[2]/b[0]:.0f},{100*b[3]/b[0]:.0f}]' for k, b in sorted(by.items()) if b[0]))
    q = lambda v, p: sorted(v)[int(p * (len(v) - 1))]
    print(f'  terme de transition : médiane {st.median(trs):.4f} p75 {q(trs,.75):.4f} p90 {q(trs,.9):.4f} ; excès stable : médiane {st.median(ses):.4f} p75 {q(ses,.75):.4f} p90 {q(ses,.9):.4f} ; sc médian {st.median(scs):.4f}')
    # rangées impures : sont-elles groupées dans l'image (bande continue, transition d'état) ou dispersées ?
    runs = []
    byimg = defaultdict(list)
    for r in rows:
        byimg[(r['index'], r['cote'])].append((float(r['y']), (1 - float(r['transition']) - float(r['exces_stable'])) < 0.95))
    for key, v in byimg.items():
        v.sort(); flips = sum(1 for i in range(1, len(v)) if v[i][1] != v[i-1][1]); nimp = sum(x for _, x in v)
        runs.append((nimp / len(v), flips))
    mixed = [f for frac, f in runs if 0.05 < frac < 0.95]
    print(f'  images-côtés détaillés {len(runs)} ; part impure moyenne {st.mean(f for f,_ in runs):.3f} ; changements propre/impur le long de la hauteur (images partiellement impures) : médiane {st.median(mixed) if mixed else 0}')
