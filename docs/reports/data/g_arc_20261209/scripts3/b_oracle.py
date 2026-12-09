#!/usr/bin/env python3
"""Seconde variante (DIAGNOSTIC) : « arc de pureté » de chaque prise à partir du balayage.

Usage : python3 -I b_oracle.py <runs_b/balayage/ref> <arc_profils.csv de la première variante> <sortie>
Pour chaque prise, côté et dixième de hauteur : somme sur toutes les images du nombre de rangées
dont la pureté de ce côté atteint 0,95 quand TOUTE l'image est lue avec un décalage horizontal
constant d (-4 à +4 px écran, pas 0,25) ; optimum = milieu du plateau contigu des décalages dont la
somme est à moins de 0,5 % des rangées du dixième (au moins 1 rangée) du maximum. Approximation :
les gains de la règle sont estimés sur l'image lue entièrement au même décalage, pas avec un profil.
Sorties : arc_purete.csv (part pure à d = 0, à l'optimum, au décalage médian de l'arc d'amplitude
arrondi au pas, rapport optimum / amplitude) ; profils_oracle.txt (« prise profil », profil au
format de VQ_DIAG_RULER_PROFILE : dix optimums à gauche, puis dix à droite). Le profil ORACLE est
fixé a posteriori sur la capture même : c'est un plafond, pas une méthode de récepteur.
"""
import csv, gzip, os, sys

SW, AMP, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
NJ, NK = 33, 10
amp = {}
for r in csv.DictReader(open(AMP)):
    if r['config'] == 'arc_095':
        amp[r['prise']] = r
rows_out, prof = [], []
for n in sorted(os.listdir(SW)):
    f = os.path.join(SW, n, 'sweep.csv.gz')
    if not os.path.isfile(f):
        continue
    rows = [0] * NK
    tot = {c: [[0] * NJ for _ in range(NK)] for c in 'gd'}
    images = 0
    for r in csv.DictReader(gzip.open(f, 'rt')):
        images += 1
        for k in range(NK):
            rows[k] += int(r[f'r{k}'])
            for c in 'gd':
                t = tot[c][k]
                for j in range(NJ):
                    t[j] += int(r[f'{c}{k}_{j}'])
    p = {}
    for c in 'gd':
        p[c] = []
        for k in range(NK):
            t = tot[c][k]
            m = max(t)
            best = max(range(NJ), key=lambda j: (t[j], -abs(j - 16)))
            tol = max(1, round(0.005 * rows[k]))
            lo = hi = best
            while lo > 0 and t[lo - 1] + tol >= m:
                lo -= 1
            while hi + 1 < NJ and t[hi + 1] + tol >= m:
                hi += 1
            opt = -4 + 0.25 * (lo + hi) / 2
            p[c].append(opt)
            a = amp.get(n, {}).get(f't{k}_{c}', '')
            ja = None
            if a not in ('', None):
                ja = min(NJ - 1, max(0, round((float(a) + 4) / 0.25)))
            rows_out.append({
                'prise': n, 'images': images, 'cote': c, 'dixieme': k, 'rangees': rows[k],
                'optimum_px': opt, 'plateau_px': f'{-4 + 0.25 * lo} a {-4 + 0.25 * hi}',
                'part_pure_0': round(t[16] / rows[k], 4) if rows[k] else '',
                'part_pure_optimum': round(t[(lo + hi) // 2] / rows[k], 4) if rows[k] else '',
                'part_pure_max': round(m / rows[k], 4) if rows[k] else '',
                'arc_amplitude_px': a,
                'part_pure_arc_amplitude': round(t[ja] / rows[k], 4) if ja is not None and rows[k] else '',
                'rapport_optimum_amplitude': round(opt / float(a), 3) if a not in ('', None) and abs(float(a)) >= 0.25 else '',
            })
    prof.append(f"{n} {','.join(f'{x:g}' for x in p['g'])};{','.join(f'{x:g}' for x in p['d'])}")
os.makedirs(OUT, exist_ok=True)
with open(os.path.join(OUT, 'arc_purete.csv'), 'w', newline='') as fh:
    w = csv.DictWriter(fh, list(rows_out[0].keys()))
    w.writeheader()
    w.writerows(rows_out)
open(os.path.join(OUT, 'profils_oracle.txt'), 'w').write('\n'.join(prof) + '\n')
