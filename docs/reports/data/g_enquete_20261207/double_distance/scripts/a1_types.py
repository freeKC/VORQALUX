#!/usr/bin/env python3
"""A1 (DIAGNOSTIC sur sorties publiées du rejeu ff1run_eq) : par prise et par type, couverture
(rangées propres, cellules observées / affichées), BER dure des observations, observations
« douteuses », blocs décodés. Lecture seule des références de l'analyse de séance."""
import csv, sys, os, statistics as st
from collections import defaultdict
base = sys.argv[1]  # .../analyse/E20261206-223329-GC/rx
for p in sys.argv[2:]:
    d = os.path.join(base, p, 'ff1run_eq')
    print(f'=== {p}')
    obs = list(csv.DictReader(open(os.path.join(d, 'observations.csv'))))
    by = defaultdict(list)
    for o in obs:
        by[o['type']].append(o)
    print('observations par type : n, douteuses, BER médiane, BER p10, rangées propres moy')
    for t, L in sorted(by.items()):
        bers = sorted(float(o['ber_attribue']) for o in L)
        print(f"  {t}: n={len(L)} douteuses={sum(int(o['identite_douteuse']) for o in L)} "
              f"BERmed={st.median(bers):.4f} BERp10={bers[len(bers)//10]:.4f} "
              f"propres={st.mean(float(o['rangees_propres']) for o in L):.3f}")
    so = list(csv.DictReader(open(os.path.join(d, 'state_obs.csv'))))
    sts = {r['compteur']: r for r in csv.DictReader(open(os.path.join(d, 'states.csv')))}
    by = defaultdict(list)
    for r in so:
        by[r['type']].append(r)
    print('états par type : n, obs/état, couverture cellules (obs/affichées), union rangées propres/rangées, BER dure, blocs décodés/blocs')
    for t, L in sorted(by.items()):
        cov = [int(r['cells_observed']) / int(r['cells_displayed']) for r in L]
        rows = [int(r['clean_rows_union']) / int(r['rows']) for r in L]
        ber = [float(r['ber_hard']) for r in L]
        nobs = [int(r['observations']) for r in L]
        dec = sum(int(sts[r['state']]['produit_decodes']) for r in L if r['state'] in sts)
        bl = sum(int(sts[r['state']]['produit_blocs']) for r in L if r['state'] in sts)
        full = sum(1 for c in cov if c >= 0.999)
        print(f"  {t}: états={len(L)} obs/état={st.mean(nobs):.2f} couverture moy={st.mean(cov):.3f} "
              f"(complète {full}) rangées union moy={st.mean(rows):.3f} BER moy={st.mean(ber):.4f} "
              f"BER méd={st.median(ber):.4f} blocs {dec}/{bl}")
