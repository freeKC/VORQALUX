#!/usr/bin/env python3
"""REC-G-21 (DIAGNOSTIC), calculs POSTÉRIEURS AU FIGEAGE, après relecture adverse (vidages existants,
aucun rejeu) :
1. etats_en_baisse_communes.csv : pour chaque état en baisse (GC-E3 c2:2, GA-E3 c2:3, seuils 0,90,
   0,80, 0,70), rangées communes aux rejeux 0,95 et s (même image, rangée, état), rangées dont le
   NOMBRE d'erreurs dures change, somme des écarts d'erreurs, rangées nouvelles ;
2. etrangeres.csv : rangées classées « nettes » par la règle figée mais à erreur dure >= 0,35, et
   parmi elles celles où beta et eps du voisin retenu valent tous deux >= 0,35 (contenu sans rapport
   avec c ni c +/- 1) ; par prise, seuil, type, rangées nouvelles (< 0,95) ou anciennes ;
3. observations_omises.csv : observations de observations.csv (ff1-run) contre couples (image,
   compteur) présents dans le vidage par rangée (une observation omise pour grille différente
   manquerait au vidage) ;
4. fast_decode_identique.csv : champ fast_decode de verdict.json de chaque rejeu de décompte.
Usage : python3 -I r_correction.py <rangees/runs> <purete/runs> <sortie>
"""
import csv, gzip, json, math, os, sys
from collections import defaultdict

RR, PR, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(OUT, exist_ok=True)


def lignes(p):
    with gzip.open(p, 'rt', newline='') as f:
        yield from csv.DictReader(f)


def vstar(r):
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
            best = (beta, D, x, z, eps)
    return best


def classe(r):
    b = vstar(r)
    if int(r['cellules']) < 64 or b is None:
        return 'non_evaluable', b
    beta, D, x, z, eps = b
    if beta - 2 * math.sqrt(beta * (1 - beta) / D) > 0.5:
        return 'mal_attribuee', b
    if x >= 0.10 and z >= 4:
        return 'melee', b
    return 'nette', b


def etats(s, n):
    q = os.path.join(PR, s, n, 'dec', 'rapport', 'etats.csv')
    return {(r['epoque'], r['compteur']): int(r['decodes']) for r in csv.DictReader(open(q))}


def ecrire(nom, rows):
    with open(os.path.join(OUT, nom), 'w', newline='') as f:
        if rows:
            w = csv.DictWriter(f, list(rows[0].keys()))
            w.writeheader()
            w.writerows(rows)


# 1. États en baisse, état par état.
out1 = []
for n, t in (('GC-E3', 'c2:2'), ('GA-E3', 'c2:3')):
    E0 = etats('ref', n)
    R0 = {}
    for r in lignes(os.path.join(RR, 'ref', n, 'rangees_err.csv.gz')):
        if r['type'] == t:
            R0[(r['epoque'], r['compteur'], r['image'], r['rangee'])] = int(r['erreurs'])
    for s in ('0.90', '0.80', '0.70'):
        f = os.path.join(RR, s, n, 'rangees_err.csv.gz')
        if not os.path.isfile(f):
            continue
        E1 = etats(s, n)
        baisse = {k for k in E0 if k in E1 and E1[k] < E0[k]}
        acc = defaultdict(lambda: [0, 0, 0, 0])
        vus = set()
        for r in lignes(f):
            k = (r['epoque'], r['compteur'])
            if k not in baisse:
                continue
            key = k + (r['image'], r['rangee'])
            a = acc[k]
            if key in R0:
                vus.add(key)
                a[0] += 1
                d = int(r['erreurs']) - R0[key]
                a[1] += int(d != 0)
                a[2] += d
            else:
                a[3] += 1
        for k in sorted(baisse):
            a = acc[k]
            perdues = sum(1 for key in R0 if key[:2] == k and key not in vus)
            out1.append({'prise': n, 'seuil': s, 'type': t, 'epoque': k[0], 'compteur': k[1],
                         'decodes_095': E0[k], 'decodes_seuil': E1[k], 'rangees_communes': a[0],
                         'communes_nb_erreurs_change': a[1], 'somme_ecarts_erreurs': a[2],
                         'rangees_nouvelles': a[3], 'rangees_seulement_095': perdues})
ecrire('etats_en_baisse_communes.csv', out1)

# 2 et 3. Rangées « étrangères » et observations omises, tous les rejeux de décompte.
out2, out3, out4 = [], [], []
for s in sorted(os.listdir(RR)):
    for n in sorted(os.listdir(os.path.join(RR, s))):
        d = os.path.join(RR, s, n)
        f = os.path.join(d, 'rangees_err.csv.gz')
        if not os.path.isfile(f):
            continue
        acc = defaultdict(lambda: [0, 0, 0])
        couples = set()
        for r in lignes(f):
            couples.add((r['image'], r['compteur']))
            cl, b = classe(r)
            nouv = 'nouvelles' if float(r['purete']) < 0.95 else 'anciennes'
            a = acc[(r['type'], nouv)]
            a[0] += 1
            if cl == 'nette' and int(r['erreurs']) >= 0.35 * int(r['cellules']):
                a[1] += 1
                if b is not None and b[0] >= 0.35 and b[4] >= 0.35:
                    a[2] += 1
        for (t, nv), a in sorted(acc.items()):
            out2.append({'prise': n, 'seuil': s, 'type': t, 'rangees': nv, 'admises': a[0],
                         'nettes_erreur_dure_035': a[1], 'dont_beta_et_eps_035': a[2]})
        obs = set()
        with open(os.path.join(d, 'run', 'observations.csv'), newline='') as fh:
            for r in csv.DictReader(fh):
                obs.add((r['image'], r['compteur']))
        out3.append({'prise': n, 'seuil': s, 'observations_ff1run': len(obs),
                     'observations_videes': len(couples), 'absentes_du_vidage': len(obs - couples),
                     'videes_hors_observations': len(couples - obs)})
        v = json.load(open(os.path.join(d, 'run', 'verdict.json')))
        fd = v.get('fast_decode', {})
        out4.append({'prise': n, 'seuil': s, 'compares': fd.get('compared'), 'identiques': fd.get('identical'),
                     'etats_fast_decode': fd.get('fast_decode_states'), 'code_retour': v.get('exit_code')})
ecrire('etrangeres.csv', out2)
ecrire('observations_omises.csv', out3)
ecrire('fast_decode_identique.csv', out4)
