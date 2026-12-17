#!/usr/bin/env python3
"""Préalable de REC-G-22 (DIAGNOSTIC) : contamination des valeurs souples, règles FIGÉES avant le calcul.

Usage : python3 -I s_resume.py <souple/runs> <sortie>
Entrées : <runs>/<seuil>/<prise>/v/souple_obs.csv.gz, souple_etat_rangees.csv.gz, souple_etats.csv.gz
(seuil : ref = 0,95 du produit, ou 0.90, 0.80, 0.70).

RÈGLES (figées) :
- Mélange souple d'une rangée contre un voisin v : moyennes mu_ab des valeurs y sur les cellules où
  le bit de c vaut a et celui de v vaut b (au moins 8 cellules par groupe, sinon non évaluable) ;
  A = mu_11 - mu_00 (amplitude sur les cellules égales, > 0 exigé) ;
  m_v = ((mu_01 - mu_00) + (mu_11 - mu_10)) / (2 A). Modèle linéaire y = base + A ((1 - m) b_c + m b_v) :
  m_v = 0 pour une rangée de c seul, 1 pour une rangée de v, part du voisin entre les deux.
  m* = max sur les voisins évaluables (biais positif du maximum : on publie aussi m_p et m_s seuls).
  y = valeur souple du front (observation, avant combinaison) pour `souple_obs` ; y = -LLR / échelle
  (LLR remis au décodeur, état combiné, égalisé, étalonné) pour `souple_etat_rangees`.
- Classes souples d'une rangée : « mêlée souple » si m* >= 0,10 ; « faible » si 0,05 <= m* < 0,10.
- « Étrangère » (ni c ni c ± 1) : amplitude contre c, A_c = moyenne(y | b_c = 1) - moyenne(y | b_c = 0),
  inférieure au quart de la médiane de A_c des rangées >= 0,95 du même type, même prise, même seuil,
  ET m* < 0,5. Compte dur à côté : erreur dure >= 0,35 et beta, eps du voisin retenu >= 0,35.
- Bandes de pureté (rangée d'observation ; pour une rangée d'état : pureté minimale des observations
  qui y contribuent) : >= 0,95 ; 0,90-0,95 ; 0,80-0,90 ; 0,70-0,80.
- Classe dure (règle de REC-G-21, recopiée) : « nette » si ni mal attribuée ni mêlée.
- États en baisse : produit_decodes au seuil s < au seuil 0,95 (clé époque + compteur, `souple_etats`).
  Étape d'origine pour un état (première qui diffère entre les deux seuils, comparaison exacte) :
  front (cellules_brutes, erreurs_brutes) ; égaliseur (erreurs_egalisees) ; étalonnage (refs_accord,
  llr_abs_codees, llr_faux_codees, llr_nuls_codees) ; sinon décodage. Fenêtres : la fenêtre réelle de
  l'égaliseur et de l'étalonnage diffère-t-elle (liste des compteurs) ?
"""
import csv, gzip, math, os, statistics, sys
from collections import defaultdict

RUNS, OUT = sys.argv[1], sys.argv[2]
BANDES = [(0.95, '>=0.95'), (0.90, '0.90-0.95'), (0.80, '0.80-0.90'), (0.70, '0.70-0.80'), (-9, '<0.70')]


def bande(p):
    for b, n in BANDES:
        if p >= b:
            return n
    return '<0.70'


def lignes(p):
    with gzip.open(p, 'rt', newline='') as f:
        yield from csv.DictReader(f)


def mix(r, k):
    n = [int(r[f'n{g}_{k}']) for g in ('00', '01', '10', '11')]
    if r[f'type_{k}'] == '-' or min(n) < 8:
        return None
    mu = [float(r[f's{g}_{k}']) / x for g, x in zip(('00', '01', '10', '11'), n)]
    A = mu[3] - mu[0]
    if A <= 0:
        return None
    return ((mu[1] - mu[0]) + (mu[3] - mu[2])) / (2 * A)


def dur(r):
    best = None
    for k in ('p', 's'):
        if r[f'type_{k}'] == '-':
            continue
        N, D, K, Ae = (int(r[f'{c}_{k}']) for c in ('n', 'd', 'vers', 'err_egales'))
        if D < 32 or N - D < 32:
            continue
        beta, eps = K / D, Ae / (N - D)
        x = beta - eps
        z = x / math.sqrt(beta * (1 - beta) / D + eps * (1 - eps) / (N - D) + 1e-12)
        if best is None or beta > best[0]:
            best = (beta, D, x, z, eps)
    if best is None:
        return 'non_evaluable', None
    beta, D, x, z, eps = best
    if beta - 2 * math.sqrt(beta * (1 - beta) / D) > 0.5:
        return 'mal_attribuee', best
    if x >= 0.10 and z >= 4:
        return 'melee', best
    return 'nette', best


def stats(v):
    v = sorted(v)
    if not v:
        return {'n': 0}
    q = lambda f: v[min(len(v) - 1, int(f * len(v)))]
    return {'n': len(v), 'moyenne': round(sum(v) / len(v), 4), 'mediane': round(q(0.5), 4), 'p90': round(q(0.9), 4),
            'part_005': round(sum(x >= 0.05 for x in v) / len(v), 4), 'part_010': round(sum(x >= 0.10 for x in v) / len(v), 4),
            'part_025': round(sum(x >= 0.25 for x in v) / len(v), 4)}


def ecrire(nom, rows):
    if not rows:
        return
    keys = []
    for r in rows:
        keys += [k for k in r if k not in keys]
    with open(os.path.join(OUT, nom), 'w', newline='') as f:
        w = csv.DictWriter(f, keys)
        w.writeheader()
        w.writerows(rows)


os.makedirs(OUT, exist_ok=True)
obs_rows, etat_rows, etr_rows, baisse_rows, etape_rows = [], [], [], [], []
etats = {}
for s in sorted(os.listdir(RUNS)):
    for p in sorted(os.listdir(os.path.join(RUNS, s))):
        d = os.path.join(RUNS, s, p, 'v')
        f = os.path.join(d, 'souple_obs.csv.gz')
        if os.path.isfile(f):
            acc = defaultdict(lambda: defaultdict(list))
            ac_ref = defaultdict(list)
            rows = []
            for r in lignes(f):
                n, n1 = int(r['cellules']), int(r['n1'])
                if n < 64 or n1 < 8 or n - n1 < 8:
                    continue
                ac = float(r['s1']) / n1 - float(r['s0']) / (n - n1)
                pur = float(r['purete'])
                ms = [mix(r, k) for k in ('p', 's')]
                ev = [m for m in ms if m is not None]
                cl, b = dur(r)
                rows.append((r['type'], bande(pur), ac, ev, ms, cl, b, int(r['erreurs']) / n))
                if pur >= 0.95:
                    ac_ref[r['type']].append(ac)
            med = {t: statistics.median(v) for t, v in ac_ref.items() if v}
            etr = defaultdict(lambda: [0, 0, 0])
            for t, bd, ac, ev, ms, cl, b, ber in rows:
                for key in ((t, bd), (t, 'toutes')):
                    a = acc[key]
                    if ev:
                        a['m'].append(max(ev))
                        if cl == 'nette':
                            a['m_nette'].append(max(ev))
                    for k, m in zip(('p', 's'), ms):
                        if m is not None:
                            a['m_' + k].append(m)
                    a['ac'].append(ac)
                    a['cl_' + cl].append(1)
                e = etr[(t, bd)]
                e[0] += 1
                e[1] += int(t in med and ac < 0.25 * med[t] and (not ev or max(ev) < 0.5))
                e[2] += int(cl == 'nette' and ber >= 0.35 and b is not None and b[0] >= 0.35 and b[4] >= 0.35)
            for (t, bd), a in sorted(acc.items()):
                row = {'prise': p, 'seuil': s, 'type': t, 'bande': bd, 'rangees': len(a['ac']),
                       'nettes_dures': len(a['cl_nette']), 'melees_dures': len(a['cl_melee']),
                       'mal_attribuees_dures': len(a['cl_mal_attribuee'])}
                for nom in ('m', 'm_nette'):
                    row.update({f'{nom}_{k}': v for k, v in stats(a[nom]).items()})
                for nom in ('m_p', 'm_s'):
                    st = stats(a[nom])
                    row[f'{nom}_n'] = st['n']
                    row[f'{nom}_moyenne'] = st.get('moyenne', '')
                row['amplitude_c_mediane'] = round(statistics.median(a['ac']), 4) if a['ac'] else ''
                obs_rows.append(row)
            for (t, bd), e in sorted(etr.items()):
                etr_rows.append({'prise': p, 'seuil': s, 'type': t, 'bande': bd, 'rangees': e[0],
                                 'etrangeres_souples': e[1], 'etrangeres_dures': e[2]})
        f = os.path.join(d, 'souple_etat_rangees.csv.gz')
        if os.path.isfile(f):
            acc = defaultdict(lambda: defaultdict(list))
            for r in lignes(f):
                n = int(r['cellules'])
                if n < 64 or r['purete_min'] == '':
                    continue
                bd = bande(float(r['purete_min']))
                ms = [mix(r, k) for k in ('p', 's')]
                ev = [m for m in ms if m is not None]
                for key in ((r['type'], bd), (r['type'], 'toutes')):
                    a = acc[key]
                    a['abs'].append(float(r['llr_abs']) / n)
                    a['faux'].append(int(r['llr_faux']) / n)
                    a['nuls'].append(int(r['llr_nuls']) / n)
                    if ev:
                        a['m'].append(max(ev))
                    a['nouv'].append(int(int(r['nouvelles']) > 0))
            for (t, bd), a in sorted(acc.items()):
                row = {'prise': p, 'seuil': s, 'type': t, 'bande': bd, 'rangees_etat': len(a['abs']),
                       'avec_rangee_nouvelle': sum(a['nouv']),
                       'llr_abs_moyen': round(sum(a['abs']) / len(a['abs']), 4),
                       'llr_faux_moyen': round(sum(a['faux']) / len(a['faux']), 5),
                       'llr_nuls_moyen': round(sum(a['nuls']) / len(a['nuls']), 5)}
                row.update({f'm_llr_{k}': v for k, v in stats(a['m']).items()})
                etat_rows.append(row)
        f = os.path.join(d, 'souple_etats.csv.gz')
        if os.path.isfile(f):
            etats[(p, s)] = {(r['epoque'], r['compteur']): r for r in lignes(f)}
# États en baisse et étape d'origine.
COLS = [('front', ('cellules_brutes', 'erreurs_brutes')), ('egaliseur', ('erreurs_egalisees',)),
        ('etalonnage', ('refs_accord', 'llr_abs_codees', 'llr_faux_codees', 'llr_nuls_codees'))]
for (p, s), E in sorted(etats.items()):
    if s == 'ref' or (p, 'ref') not in etats:
        continue
    E0 = etats[(p, 'ref')]
    cnt = defaultdict(lambda: defaultdict(int))
    for k, r0 in E0.items():
        r1 = E.get(k)
        if r1 is None or r0['incoherent'] == '1':
            continue
        d0, d1 = int(r0['produit_decodes']), int(r1['produit_decodes'])
        g = 'en_baisse' if d1 < d0 else ('en_hausse' if d1 > d0 else 'egaux')
        etape = 'decodage'
        for nom, cols in COLS:
            if any(r0[c] != r1[c] for c in cols):
                etape = nom
                break
        weq = r0['fenetre_egaliseur'] != r1['fenetre_egaliseur']
        wcal = r0['fenetre_etalonnage'] != r1['fenetre_etalonnage']
        c = cnt[(r0['type'], g)]
        c['etats'] += 1
        c['blocs'] += abs(d1 - d0)
        c['etape_' + etape] += 1
        c['fenetre_egaliseur_differente'] += int(weq)
        c['fenetre_etalonnage_differente'] += int(wcal)
        if g == 'en_baisse':
            f = lambda r, x: float(r[x]) if r[x] not in ('', 'NaN') else math.nan
            etape_rows.append({'prise': p, 'seuil': s, 'epoque': k[0], 'compteur': k[1], 'type': r0['type'],
                               'decodes_095': d0, 'decodes_seuil': d1, 'etape': etape,
                               'cellules_brutes': f'{r0["cellules_brutes"]}->{r1["cellules_brutes"]}',
                               'erreurs_brutes': f'{r0["erreurs_brutes"]}->{r1["erreurs_brutes"]}',
                               'erreurs_egalisees': f'{r0["erreurs_egalisees"]}->{r1["erreurs_egalisees"]}',
                               'refs_accord': f'{r0["refs_accord"]}->{r1["refs_accord"]}',
                               'llr_abs_codees': f'{r0["llr_abs_codees"]}->{r1["llr_abs_codees"]}',
                               'llr_faux_codees': f'{r0["llr_faux_codees"]}->{r1["llr_faux_codees"]}',
                               'gmi': f'{r0["gmi_affiche"]}->{r1["gmi_affiche"]}',
                               'iterations': f'{r0["iterations"]}->{r1["iterations"]}',
                               'fenetre_egaliseur_differente': int(weq), 'fenetre_etalonnage_differente': int(wcal)})
    for (t, g), c in sorted(cnt.items()):
        baisse_rows.append({'prise': p, 'seuil': s, 'type': t, 'groupe': g, **c})
for nom, rows in (('melange_obs.csv', obs_rows), ('llr_etat_rangees.csv', etat_rows), ('etrangeres.csv', etr_rows),
                  ('etats_groupes.csv', baisse_rows), ('etats_en_baisse_etapes.csv', etape_rows)):
    ecrire(nom, rows)
