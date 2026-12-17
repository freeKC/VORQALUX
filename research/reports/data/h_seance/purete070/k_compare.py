#!/usr/bin/env python3
"""Contrôle de c_prise_purete.sh (DIAGNOSTIC) : comparaison fichier par fichier des rapports fast-decode.
Usage : python3 -I k_compare.py <travail> <sortie>
Références : c_prise.sh « sans » au seuil 0,95 (GC-E1 : arc3/prises/essai-GC-E1) ; c_decode.sh « sans »
(même binaire et même appel, GC-E5p : arc3/runs_c/sans/ref) ; étude de pureté (purete/runs/ref et
purete/runs/0.70, binaire construit d'autres sources, variantes inactives). Pour chaque fichier : identité
à l'octet ; sinon, identité après retrait des colonnes ou clés de durée (« _ms », « wall », « elapsed »,
« duree »), et sinon DIFFÉRENT. Sorties : comparaisons.csv, synthese.csv."""
import csv, hashlib, io, json, os, sys

W, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)
A = os.path.join(W, 'arc3')
TEMPS = ('_ms', 'wall', 'elapsed', 'duree')


def mine(p, s):
    return os.path.join(A, 'prises_purete', f'ctl-{p}', 'sans', s, f'ctl-{p}')


REFS = [('GC-E1', 'ref', 'c_prise.sh sans', os.path.join(A, 'prises/essai-GC-E1/sans/ref/essai-GC-E1')),
        ('GC-E5p', 'ref', 'c_decode.sh sans', os.path.join(A, 'runs_c/sans/ref/GC-E5p'))]
for p in ('GC-E5', 'GC-E5p', 'GC-E1', 'GC-E3'):
    for s, d in (('ref', 'ref'), ('0.70', '0.70')):
        REFS.append((p, s, f'étude de pureté {d}', os.path.join(W, 'purete/runs', d, p)))


def sha(b):
    return hashlib.sha256(b).hexdigest()


def sans_temps(nom, b):
    if nom.endswith('.csv'):
        r = list(csv.reader(io.StringIO(b.decode())))
        if not r:
            return b
        keep = [i for i, k in enumerate(r[0]) if not any(t in k for t in TEMPS)]
        return '\n'.join(','.join(row[i] for i in keep if i < len(row)) for row in r).encode()
    if nom.endswith('.json'):
        def f(x):
            if isinstance(x, dict):
                return {k: f(v) for k, v in x.items() if not any(t in k for t in TEMPS)}
            if isinstance(x, list):
                return [f(v) for v in x]
            return x
        return json.dumps(f(json.loads(b)), sort_keys=True).encode()
    return None


rows = []
for p, s, quoi, ref in REFS:
    a, b = os.path.join(mine(p, s), 'dec', 'rapport'), os.path.join(ref, 'dec', 'rapport')
    if not (os.path.isdir(a) and os.path.isdir(b)):
        rows.append({'prise': p, 'seuil': s, 'reference': quoi, 'fichier': '*', 'resultat': 'NOT RUN'})
        continue
    noms = sorted(set(os.listdir(a)) | set(os.listdir(b)))
    paires = [(n, os.path.join(a, n), os.path.join(b, n)) for n in noms]
    paires.append(('sha_fichier.txt', os.path.join(mine(p, s), 'sha_fichier.txt'), os.path.join(ref, 'sha_fichier.txt')))
    for n, x, y in paires:
        if not (os.path.isfile(x) and os.path.isfile(y)):
            res = 'ABSENT d\'un côté'
        else:
            bx, by = open(x, 'rb').read(), open(y, 'rb').read()
            if bx == by:
                res = 'IDENTIQUE'
            else:
                tx, ty = sans_temps(n, bx), sans_temps(n, by)
                if tx is not None and tx == ty:
                    res = 'identique hors durées'
                elif n == 'summary.txt':
                    lx, ly = bx.decode().splitlines(), by.decode().splitlines()
                    res = 'DIFFÉRENT, lignes ' + ' '.join(str(i + 1) for i in range(max(len(lx), len(ly)))
                                                         if (lx[i] if i < len(lx) else None) != (ly[i] if i < len(ly) else None))
                else:
                    res = 'DIFFÉRENT'
        rows.append({'prise': p, 'seuil': s, 'reference': quoi, 'fichier': n, 'resultat': res})
with open(os.path.join(OUT, 'comparaisons.csv'), 'w', newline='') as f:
    w = csv.DictWriter(f, ['prise', 'seuil', 'reference', 'fichier', 'resultat'])
    w.writeheader()
    w.writerows(rows)
syn = []
for p in ('GC-E5', 'GC-E5p', 'GC-E1', 'GC-E3'):
    r = os.path.join(A, 'prises_purete', f'ctl-{p}', 'resume.csv')
    for x in (csv.DictReader(open(r)) if os.path.isfile(r) else []):
        syn.append({'prise': p, **x})
    g = os.path.join(A, 'prises_purete', f'ctl-{p}', 'ff1.csv')
    if os.path.isfile(g):
        for x in csv.DictReader(open(g)):
            syn.append({'prise': p, 'variante': 'ff1-run 0,70', **{k: v for k, v in x.items() if k != 'prise'}})
keys = []
for r in syn:
    keys += [k for k in r if k not in keys]
with open(os.path.join(OUT, 'synthese.csv'), 'w', newline='') as f:
    w = csv.DictWriter(f, keys)
    w.writeheader()
    w.writerows(syn)
