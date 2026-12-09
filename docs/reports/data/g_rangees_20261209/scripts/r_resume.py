#!/usr/bin/env python3
"""REC-G-21 (DIAGNOSTIC) : décompte des rangées admises mal attribuées ou mêlées, par prise, seuil
de pureté, type et bande de pureté ; croisement avec les états en baisse de l'étude de pureté.

Usage : python3 -I r_resume.py <rangees/runs> <purete/runs> <sortie>
Entrées : <rangees/runs>/<seuil>/<prise>/rangees_err.csv.gz (ff1-run, VQ_DIAG_RANGEES_ERR) et
rangees_front.csv.gz (front, VQ_DIAG_RANGEES) ; <purete/runs>/<seuil>/<prise>/dec/rapport/etats.csv
(fast-decode du même seuil, étude de pureté du 2026-12-07).

RÈGLE FIGÉE AVANT LE CALCUL (ne pas modifier après le premier décompte) :
- une ligne = une rangée de cellules admise (propre) d'une observation (image x état c) ;
- pour chaque voisin v (c - 1, c + 1) présent : N comparables, D différentes de c, K décidées comme
  v parmi les D, A erreurs parmi les N - D cellules égales dans c et v ; voisin éligible si D >= 32
  et N - D >= 32 ; beta = K / D (part des cellules qui distinguent c de v décidées comme v) ;
  eps = A / (N - D) (erreur du canal, mesurée dans la même rangée) ; x = beta - eps ;
  z = x / sqrt(beta (1 - beta) / D + eps (1 - eps) / (N - D)) ;
- rangée évaluable si cellules >= 64 et au moins un voisin éligible ; v* = voisin éligible de plus
  grand beta ;
- « mal attribuée » : beta* - 2 sqrt(beta* (1 - beta*) / D*) > 0,5 (plus proche du voisin que de c
  sur les cellules qui les distinguent, au-delà de deux écarts-types) ;
- « mêlée » : non mal attribuée, x* >= 0,10 et z* >= 4 (part nette des cellules décidées comme le
  voisin, au-dessus de l'erreur du canal ; mélange d'au moins 10 % environ) ;
- « nette » : les autres rangées évaluables.
Bandes de pureté (pureté de la rangée, minimum des deux côtés, écrite à 4 décimales) :
>= 0,95 ; [0,90 ; 0,95) ; [0,80 ; 0,90) ; [0,70 ; 0,80) ; < 0,70.
États en baisse : même définition que p_resume.py (clé époque + compteur, décodés au seuil < décodés
à 0,95).
"""
import csv, gzip, math, os, sys
from collections import defaultdict

RR, PR, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
SEUILS = ['ref', '0.90', '0.80', '0.70']
BANDES = [(0.95, '>=0.95'), (0.90, '0.90-0.95'), (0.80, '0.80-0.90'), (0.70, '0.70-0.80'),
          (-1.0, '<0.70')]
XB = [(-9.0, 'x<0.05'), (0.05, '0.05<=x<0.10'), (0.10, '0.10<=x<0.25'), (0.25, 'x>=0.25')]


def bande(p):
    for b, nom in BANDES:
        if p >= b:
            return nom
    return '<0.70'


def classe(r):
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
    beta, D, x, z, _ = best
    if beta - 2 * math.sqrt(beta * (1 - beta) / D) > 0.5:
        return 'mal_attribuee', x
    if x >= 0.10 and z >= 4:
        return 'melee', x
    return 'nette', x


def lignes(path):
    with gzip.open(path, 'rt', newline='') as f:
        yield from csv.DictReader(f)


def etats(s, n):
    q = os.path.join(PR, s, n, 'dec', 'rapport', 'etats.csv')
    if not os.path.isfile(q):
        return None
    d = {}
    for r in csv.DictReader(open(q)):
        d[(r['epoque'], r['compteur'])] = (r.get('type', ''), int(r['decodes']), int(r['blocs']))
    return d


def ecrire(nom, rows):
    os.makedirs(OUT, exist_ok=True)
    if not rows:
        open(os.path.join(OUT, nom), 'w').write('')
        return
    keys = list(rows[0].keys())
    with open(os.path.join(OUT, nom), 'w', newline='') as f:
        w = csv.DictWriter(f, keys)
        w.writeheader()
        w.writerows(rows)


def vide():
    return {'rangees_admises': 0, 'evaluables': 0, 'mal_attribuees': 0, 'melees': 0, 'nettes': 0,
            'cellules': 0, 'erreurs': 0, **{b: 0 for _, b in XB}}


def ajoute(a, cl, x, r):
    a['rangees_admises'] += 1
    a['cellules'] += int(r['cellules'])
    a['erreurs'] += int(r['erreurs'])
    if cl == 'non_evaluable':
        return
    a['evaluables'] += 1
    a[{'mal_attribuee': 'mal_attribuees', 'melee': 'melees', 'nette': 'nettes'}[cl]] += 1
    for b, nom in reversed(XB):
        if x >= b:
            a[nom] += 1
            break


def fin(a):
    e = a['evaluables']
    a['part_mal_pc'] = round(100 * a['mal_attribuees'] / e, 3) if e else ''
    a['part_melees_pc'] = round(100 * a['melees'] / e, 3) if e else ''
    a['ber_dur'] = round(a['erreurs'] / a['cellules'], 6) if a['cellules'] else ''
    return a


decompte, croise, detail, front = [], [], [], []
prises = sorted({p for s in SEUILS if os.path.isdir(os.path.join(RR, s))
                 for p in os.listdir(os.path.join(RR, s))})
for n in prises:
    E0 = etats('ref', n)
    for s in SEUILS:
        d = os.path.join(RR, s, n)
        fe = os.path.join(d, 'rangees_err.csv.gz')
        if not os.path.isfile(fe):
            continue
        acc = defaultdict(vide)          # (type, bande) et (type, 'toutes')
        par_etat = defaultdict(vide)     # (epoque, compteur, nouvelles|anciennes)
        for r in lignes(fe):
            cl, x = classe(r)
            p = float(r['purete'])
            t = r['type']
            b = bande(p)
            ajoute(acc[(t, b)], cl, x, r)
            ajoute(acc[(t, 'toutes')], cl, x, r)
            ajoute(par_etat[(r['epoque'], r['compteur'], 'nouvelles' if p < 0.95 else 'anciennes')], cl, x, r)
        for (t, b) in sorted(acc):
            decompte.append({'prise': n, 'seuil': s, 'type': t, 'bande': b, **fin(acc[(t, b)])})
        # Vidage du front : rangées de règle par issue.
        ff = os.path.join(d, 'rangees_front.csv.gz')
        if os.path.isfile(ff):
            c = defaultdict(int)
            for r in lignes(ff):
                c[r['cause']] += 1
            front.append({'prise': n, 'seuil': s, **{k: c.get(k, 0) for k in (
                'admise', 'purete', 'desaccord', 'ecart', 'sans_regle', 'sans_reference', 'etrangere')},
                'total': sum(c.values())})
        # Croisement avec les états en baisse (seuils plus bas que 0,95 seulement).
        if s == 'ref' or E0 is None:
            continue
        E = etats(s, n) or {}
        grp = defaultdict(lambda: defaultdict(int))
        for k in set(E0) | set(E):
            t0, d0, _ = E0.get(k, ('', 0, 0))
            t1, d1, _ = E.get(k, ('', 0, 0))
            t = t0 or t1
            g = 'en_baisse' if d1 < d0 else ('en_hausse' if d1 > d0 else 'egaux')
            if k not in E:
                g = 'absent_au_seuil'
            nv = par_etat.get((k[0], k[1], 'nouvelles'), vide())
            an = par_etat.get((k[0], k[1], 'anciennes'), vide())
            a = grp[(t, g)]
            a['etats'] += 1
            a['blocs_perdus_localement'] += max(0, d0 - d1)
            a['blocs_gagnes'] += max(0, d1 - d0)
            a['etats_avec_rangees_nouvelles'] += int(nv['rangees_admises'] > 0)
            for pre, src in (('nouv', nv), ('anc', an)):
                for c in ('rangees_admises', 'evaluables', 'mal_attribuees', 'melees', 'cellules', 'erreurs'):
                    a[f'{pre}_{c}'] += src[c]
            a['etats_avec_mal_ou_melee_nouv'] += int(nv['mal_attribuees'] + nv['melees'] > 0)
            if g == 'en_baisse':
                detail.append({'prise': n, 'seuil': s, 'epoque': k[0], 'compteur': k[1], 'type': t,
                               'decodes_095': d0, 'decodes_seuil': d1,
                               'nouv_rangees': nv['rangees_admises'], 'nouv_evaluables': nv['evaluables'],
                               'nouv_mal': nv['mal_attribuees'], 'nouv_melees': nv['melees'],
                               'nouv_ber': round(nv['erreurs'] / nv['cellules'], 6) if nv['cellules'] else '',
                               'anc_rangees': an['rangees_admises'], 'anc_mal': an['mal_attribuees'],
                               'anc_melees': an['melees'],
                               'anc_ber': round(an['erreurs'] / an['cellules'], 6) if an['cellules'] else ''})
        for (t, g) in sorted(grp):
            a = dict(grp[(t, g)])
            for pre in ('nouv', 'anc'):
                c, e = a.get(f'{pre}_cellules', 0), a.get(f'{pre}_erreurs', 0)
                a[f'{pre}_ber'] = round(e / c, 6) if c else ''
            croise.append({'prise': n, 'seuil': s, 'type': t, 'groupe': g, **a})

ecrire('decompte.csv', decompte)
ecrire('croisement.csv', croise)
ecrire('etats_en_baisse_detail.csv', detail)
ecrire('front_issues.csv', front)
