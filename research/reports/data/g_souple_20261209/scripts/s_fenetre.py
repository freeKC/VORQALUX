#!/usr/bin/env python3
"""Préalable de REC-G-22 (DIAGNOSTIC), calcul POSTÉRIEUR au figeage : contenu des fenêtres réelles de
l'égaliseur des états en baisse. Pour chaque état en baisse (sortie etats_en_baisse_etapes.csv) au seuil
s : nombre de rangées d'état contenant une contribution nouvelle (pureté < 0,95) parmi les AUTRES états
de sa fenêtre d'égaliseur au seuil s ; même chose, en moyenne, pour les états non en baisse du même type.
Usage : python3 -I s_fenetre.py <souple/runs> <etats_en_baisse_etapes.csv> <sortie.csv>
"""
import csv, gzip, sys
from collections import defaultdict

RUNS, ETAPES, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
baisse = defaultdict(set)
etape = {}
for r in csv.DictReader(open(ETAPES)):
    baisse[(r['prise'], r['seuil'])].add(r['compteur'])
    etape[(r['prise'], r['seuil'], r['compteur'])] = r['etape']
rows = []
for (p, s), cpts in sorted(baisse.items()):
    d = f'{RUNS}/{s}/{p}/v'
    nouv = defaultdict(int)
    for r in csv.DictReader(gzip.open(f'{d}/souple_etat_rangees.csv.gz', 'rt')):
        if int(r['nouvelles']) > 0:
            nouv[r['compteur']] += 1
    E = list(csv.DictReader(gzip.open(f'{d}/souple_etats.csv.gz', 'rt')))
    autres = defaultdict(list)
    for r in E:
        w = [x for x in r['fenetre_egaliseur'].split(';') if x and x != r['compteur']]
        n = sum(nouv.get(x, 0) for x in w)
        if r['compteur'] in cpts:
            rows.append({'prise': p, 'seuil': s, 'compteur': r['compteur'], 'type': r['type'],
                         'etape': etape[(p, s, r['compteur'])], 'etats_fenetre': len(w),
                         'rangees_nouvelles_fenetre': n, 'rangees_nouvelles_etat': nouv.get(r['compteur'], 0)})
        else:
            autres[r['type']].append(n)
    for t, v in sorted(autres.items()):
        rows.append({'prise': p, 'seuil': s, 'compteur': 'autres (moyenne)', 'type': t, 'etape': '',
                     'etats_fenetre': len(v), 'rangees_nouvelles_fenetre': round(sum(v) / len(v), 1) if v else '',
                     'rangees_nouvelles_etat': ''})
with open(OUT, 'w', newline='') as f:
    w = csv.DictWriter(f, list(rows[0].keys()))
    w.writeheader()
    w.writerows(rows)
