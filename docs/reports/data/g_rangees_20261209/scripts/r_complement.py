#!/usr/bin/env python3
"""REC-G-21 (DIAGNOSTIC), COMPLÉMENT écrit APRÈS le premier décompte (hors règle figée) :
1. rangées communes : pour chaque groupe d'états (en baisse, égaux, en hausse ; même définition que
   r_resume.py) d'un type, rangées (image, rangée de cellules) admises à 0,95 ET au seuil s :
   erreurs dures au seuil 0,95 et au seuil s sur ces mêmes rangées, rangées dont l'erreur change ;
   rangées admises seulement au seuil s ; seulement à 0,95 ;
2. voisin en cause : rangées mêlées ou mal attribuées (règle de r_resume.py, recopiée à l'identique)
   par côté (p = c - 1, s = c + 1) et type du voisin ;
3. fenêtre de l'égaliseur (indicateur, corrélation seulement) : pour chaque état du type, rangées
   admises seulement au seuil s (pureté < 0,95) et parmi elles mêlées ou mal attribuées, dans les 8
   états précédents de la même cellule (même époque, ordre des compteurs ; fenêtre 8 de
   NeighborEqConfig::default, égaliseur commun aux codes d'une cellule) ; moyennes par groupe.
Usage : python3 -I r_complement.py <rangees/runs> <purete/runs> <sortie> <prise:type> [...]
"""
import csv, gzip, math, os, sys
from collections import defaultdict

RR, PR, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
CIBLES = [a.split(':', 1) for a in sys.argv[4:]]
SEUILS = ['0.90', '0.80', '0.70']


def classe(r):  # recopie de r_resume.py, plus le côté du voisin retenu
    n = int(r['cellules'])
    best = None
    for k in ('p', 's'):
        if r['type_' + k] == '-':
            continue
        N, D, K, A = (int(r[f'{c}_{k}']) for c in ('comparables', 'differentes', 'vers', 'erreurs_egales'))
        if D < 32 or N - D < 32:
            continue
        beta, eps = K / D, A / (N - D)
        x = beta - eps
        z = x / math.sqrt(beta * (1 - beta) / D + eps * (1 - eps) / (N - D) + 1e-12)
        if best is None or beta > best[0]:
            best = (beta, D, x, z, k)
    if n < 64 or best is None:
        return 'non_evaluable', None
    beta, D, x, z, k = best
    if beta - 2 * math.sqrt(beta * (1 - beta) / D) > 0.5:
        return 'mal_attribuee', k
    if x >= 0.10 and z >= 4:
        return 'melee', k
    return 'nette', k


def charger(s, n, t):
    f = os.path.join(RR, s, n, 'rangees_err.csv.gz')
    if not os.path.isfile(f):
        return None
    d = {}
    with gzip.open(f, 'rt', newline='') as fh:
        for r in csv.DictReader(fh):
            if r['type'] == t:
                d[(r['image'], r['rangee'], r['epoque'], r['compteur'])] = r
    return d


def etats(s, n):
    q = os.path.join(PR, s, n, 'dec', 'rapport', 'etats.csv')
    return {(r['epoque'], r['compteur']): int(r['decodes']) for r in csv.DictReader(open(q))}


def types_etats(s, n):
    q = os.path.join(PR, s, n, 'dec', 'rapport', 'etats.csv')
    return {(r['epoque'], r['compteur']): r.get('type', '') for r in csv.DictReader(open(q))}


def par_etat(s, n):
    """(époque, compteur) -> [type, rangées nouvelles (< 0,95), nouvelles mêlées ou mal attribuées]."""
    f = os.path.join(RR, s, n, 'rangees_err.csv.gz')
    d = {}
    with gzip.open(f, 'rt', newline='') as fh:
        for r in csv.DictReader(fh):
            a = d.setdefault((r['epoque'], r['compteur']), [r['type'], 0, 0])
            if float(r['purete']) < 0.95:
                a[1] += 1
                a[2] += int(classe(r)[0] in ('melee', 'mal_attribuee'))
    return d


communes, voisins, fenetres = [], [], []
for n, t in CIBLES:
    R0 = charger('ref', n, t)
    E0 = etats('ref', n)
    T0 = types_etats('ref', n)
    for s in SEUILS:
        R1 = charger(s, n, t)
        if R1 is None or R0 is None:
            continue
        E1 = etats(s, n)
        T1 = types_etats(s, n)
        grp = {}
        for k in set(E0) | set(E1):
            d0, d1 = E0.get(k, 0), E1.get(k, 0)
            grp[k] = 'en_baisse' if d1 < d0 else ('en_hausse' if d1 > d0 else 'egaux')
            if k not in E1:
                grp[k] = 'absent_au_seuil'
        acc = defaultdict(lambda: defaultdict(int))
        for key in set(R0) | set(R1):
            g = grp.get((key[2], key[3]), 'hors_rapport')
            a = acc[g]
            if key in R0 and key in R1:
                e0, e1 = int(R0[key]['erreurs']), int(R1[key]['erreurs'])
                a['communes'] += 1
                a['cellules_communes'] += int(R1[key]['cellules'])
                a['erreurs_095'] += e0
                a['erreurs_seuil'] += e1
                a['communes_erreur_changee'] += int(e0 != e1)
            elif key in R1:
                a['seulement_seuil'] += 1
            else:
                a['seulement_095'] += 1
        for g in sorted(acc):
            a = acc[g]
            c = a['cellules_communes']
            communes.append({'prise': n, 'seuil': s, 'type': t, 'groupe': g,
                             'etats': sum(1 for k in grp if grp[k] == g and (T0.get(k) or T1.get(k)) == t),
                             **{k: a[k] for k in ('communes', 'communes_erreur_changee', 'cellules_communes',
                                                  'erreurs_095', 'erreurs_seuil', 'seulement_seuil',
                                                  'seulement_095')},
                             'ber_communes_095': round(a['erreurs_095'] / c, 6) if c else '',
                             'ber_communes_seuil': round(a['erreurs_seuil'] / c, 6) if c else ''})
        # Fenêtre de l'égaliseur.
        P = par_etat(s, n)
        cell = t.split(':')[0] + ':'
        ordre = defaultdict(list)
        for (ep, cpt), (tt, _, _) in P.items():
            if tt.startswith(cell):
                ordre[ep].append(int(cpt))
        fen = defaultdict(lambda: [0, 0, 0])
        for ep, cs in ordre.items():
            cs.sort()
            for i, cpt in enumerate(cs):
                k = (ep, str(cpt))
                if P[k][0] != t:
                    continue
                w = [P[(ep, str(x))] for x in cs[max(0, i - 8):i]]
                a = fen[grp.get(k, 'hors_rapport')]
                a[0] += 1
                a[1] += sum(x[1] for x in w)
                a[2] += sum(x[2] for x in w)
        for g in sorted(fen):
            m, nv, ml = fen[g]
            fenetres.append({'prise': n, 'seuil': s, 'type': t, 'groupe': g, 'etats_avec_rangees': m,
                             'nouvelles_fenetre_moy': round(nv / m, 2) if m else '',
                             'melees_ou_mal_nouvelles_fenetre_moy': round(ml / m, 2) if m else ''})
    # Voisin en cause, à chaque seuil disponible (dont 0,95).
    for s in ['ref'] + SEUILS:
        R = R0 if s == 'ref' else charger(s, n, t)
        if R is None:
            continue
        v = defaultdict(int)
        for r in R.values():
            cl, k = classe(r)
            if cl in ('melee', 'mal_attribuee'):
                bande = '>=0.95' if float(r['purete']) >= 0.95 else '<0.95'
                v[(cl, bande, 'c-1' if k == 'p' else 'c+1', r['type_' + k])] += 1
        for (cl, b, cote, tv), m in sorted(v.items()):
            voisins.append({'prise': n, 'seuil': s, 'type': t, 'classe': cl, 'bande': b,
                            'voisin': cote, 'type_voisin': tv, 'rangees': m})

os.makedirs(OUT, exist_ok=True)
for nom, rows in (('rangees_communes.csv', communes), ('voisin_en_cause.csv', voisins),
                  ('fenetre_egaliseur.csv', fenetres)):
    with open(os.path.join(OUT, nom), 'w', newline='') as f:
        if rows:
            w = csv.DictWriter(f, list(rows[0].keys()))
            w.writeheader()
            w.writerows(rows)
