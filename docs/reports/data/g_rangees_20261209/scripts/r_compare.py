#!/usr/bin/env python3
"""REC-G-21 (DIAGNOSTIC) : compare deux dossiers de sorties (ff1-run ou rapport fast-decode).

Usage : python3 -I r_compare.py <dossier A> <dossier B>
Pour chaque fichier commun : « identique à l'octet » ; sinon, pour un CSV, nombre de lignes et
colonnes qui diffèrent (écart maximal si numériques) ; pour un JSON, clés qui diffèrent ; pour un
autre texte, numéros des lignes qui diffèrent. Fichiers présents d'un seul côté listés.
"""
import csv, json, os, sys

A, B = sys.argv[1], sys.argv[2]


def fichiers(d):
    out = set()
    for r, _, fs in os.walk(d):
        for f in fs:
            out.add(os.path.relpath(os.path.join(r, f), d))
    return out


def plat(x, pre=''):
    if isinstance(x, dict):
        for k, v in x.items():
            yield from plat(v, f'{pre}.{k}' if pre else k)
    elif isinstance(x, list):
        for i, v in enumerate(x):
            yield from plat(v, f'{pre}[{i}]')
    else:
        yield pre, x


fa, fb = fichiers(A), fichiers(B)
for f in sorted(fa | fb):
    if f not in fa or f not in fb:
        print(f'{f} : présent seulement dans {"A" if f in fa else "B"}')
        continue
    pa, pb = os.path.join(A, f), os.path.join(B, f)
    ba, bb = open(pa, 'rb').read(), open(pb, 'rb').read()
    if ba == bb:
        print(f'{f} : identique à l\'octet')
        continue
    if f.endswith('.csv'):
        ra = list(csv.reader(ba.decode().splitlines()))
        rb = list(csv.reader(bb.decode().splitlines()))
        cols = {}
        for la, lb in zip(ra[1:], rb[1:]):
            for i, (x, y) in enumerate(zip(la, lb)):
                if x != y:
                    nom = ra[0][i] if i < len(ra[0]) else str(i)
                    try:
                        d = abs(float(x) - float(y))
                    except ValueError:
                        d = float('nan')
                    cols[nom] = max(cols.get(nom, 0.0), d) if d == d else d
        print(f'{f} : DIFFÉRENT ; lignes {len(ra)} / {len(rb)} ; colonnes '
              + ', '.join(f'{k} (écart max {v})' for k, v in cols.items()))
    elif f.endswith('.json'):
        ja, jb = dict(plat(json.loads(ba))), dict(plat(json.loads(bb)))
        ks = sorted(k for k in set(ja) | set(jb) if ja.get(k) != jb.get(k))
        print(f'{f} : DIFFÉRENT ; clés {", ".join(ks)}')
    else:
        la, lb = ba.decode(errors='replace').splitlines(), bb.decode(errors='replace').splitlines()
        ls = [i + 1 for i, (x, y) in enumerate(zip(la, lb)) if x != y]
        print(f'{f} : DIFFÉRENT ; lignes {ls}' + ('' if len(la) == len(lb) else f' ; longueurs {len(la)} / {len(lb)}'))
