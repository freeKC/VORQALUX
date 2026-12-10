#!/usr/bin/env python3
"""Séance H, volet B : application MÉCANIQUE des critères écrits du registre (volet_B.criteres) aux
sorties compactes des commandes figées, et tableau par prise et par variante.
Usage : python -I b_criteres.py <dossier compact> <sortie>
Entrées par prise : c_prise/resume.csv (QB2, QB4, P-B2, P-B3, P-B4), c_prise_purete/resume.csv et ff1.csv
(QB2b, P-B2b, P-B4b), r_prise/decompte.csv (P-B8). Les grandeurs du PRODUIT (QB1, P-B1, P-B3) et
l'échelle médiane sont lues dans produit.csv (calculé à part sur les rapports du PC, b_produit.py).
Sorties : tableau.csv, criteres.txt."""
import csv, math, os, sys

C, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)
E5, E5P = ['HB-E5-1', 'HB-E5-2'], ['HB-E5p-1', 'HB-E5p-2']


def lire(p):
    return list(csv.DictReader(open(p, encoding='utf-8'))) if os.path.isfile(p) else None


def perd(row, t='c8:0'):
    v = row.get(f'perdus_{t}', '')
    if not v:
        return None, None
    a, b = v.split('/')
    return int(a), int(b)


PROD = {r['prise']: r for r in lire(os.path.join(C, 'produit.csv'))}
tab, txt = [], []
cp, pu, ff = {}, {}, {}
for p in E5 + E5P:
    cp[p] = {r['variante']: r for r in (lire(os.path.join(C, p, 'c_prise', 'resume.csv')) or [])}
    pu[p] = {r['seuil']: r for r in (lire(os.path.join(C, p, 'c_prise_purete', 'resume.csv')) or [])}
    f = lire(os.path.join(C, p, 'c_prise_purete', 'ff1.csv'))
    ff[p] = f[0] if f else None
    pr = PROD[p]
    tab.append({'prise': p, 'chaine': 'produit (PC, binaire de H, égaliseur)', 'variante': 'produit', 'seuil': '0.95',
                'statut': pr['statut'], 'perdus_c8:0': f"{pr['c8_perdus']}/{pr['c8_affiches']}",
                'rangees_propres': pr['rangees_propres'], 'crc_faux': pr['crc_faux'], 'charges_fausses': '',
                'echelle_eq4K': pr['echelle_eq4K']})
    for v, r in cp[p].items():
        a, b = perd(r)
        tab.append({'prise': p, 'chaine': 'c_prise.sh', 'variante': v, 'seuil': r['seuil'], 'statut': r['statut'],
                    'fichier_sha_attendu': r['fichier_sha_attendu'], 'perdus_c8:0': f'{a}/{b}',
                    'perdus_c4:3': r.get('perdus_c4:3'), 'perdus_c2:2': r.get('perdus_c2:2'), 'perdus_c2:3': r.get('perdus_c2:3'),
                    'rangees_propres': r['rangees_propres_moy'], 'crc_faux': r['crc_faux']})
    for s, r in pu[p].items():
        a, b = perd(r)
        tab.append({'prise': p, 'chaine': 'c_prise_purete.sh', 'variante': 'sans', 'seuil': s, 'statut': r['statut'],
                    'fichier_sha_attendu': r['fichier_sha_attendu'], 'perdus_c8:0': f'{a}/{b}',
                    'perdus_c4:3': r.get('perdus_c4:3'), 'perdus_c2:2': r.get('perdus_c2:2'), 'perdus_c2:3': r.get('perdus_c2:3'),
                    'rangees_propres': r['rangees_propres_moy'], 'crc_faux': r['crc_faux'],
                    'charges_fausses': (ff[p] or {}).get('charges_fausses', 'ABSENT') if s == '0.70' else ''})
# Prises retenues : échelle dans la fenêtre et contrôle OK (produit.csv).
ret = {p: PROD[p]['retenue'] == 'oui' for p in E5 + E5P}
txt.append('Prises retenues : ' + ', '.join(f"{p} ({'oui' if ret[p] else 'NON'} ; échelle {PROD[p]['echelle_eq4K']} éq. 4K)" for p in E5 + E5P))
e5r = [p for p in E5 if ret[p]]
# QB1
st = [PROD[p]['statut'] for p in e5r]
if len(e5r) < 2:
    q1 = 'non concluant'
elif all(s == 'INCOMPLETE' for s in st):
    q1 = 'la double distance échoue encore à M = 20 avec le décodeur du produit'
elif all(s == 'PASS' for s in st):
    q1 = 'la double distance passe à M = 20 sur ces prises'
else:
    q1 = f"non répétable : {sum(s == 'PASS' for s in st)} sur {len(st)}"
txt.append(f'QB1 (rapporté, verdict du produit) : « {q1} » ({", ".join(f"{p} {s}" for p, s in zip(e5r, st))})')
# QB2
cas = {}
for p in e5r:
    s, g = cp[p].get('sans', {}).get('statut'), cp[p].get('purg', {}).get('statut')
    if s == 'PASS':
        cas[p] = 'sans objet pour cette prise'
    elif s == 'INCOMPLETE' and g == 'PASS':
        cas[p] = 'réplication'
    elif s == 'INCOMPLETE' and g == 'INCOMPLETE':
        cas[p] = 'démenti'
    else:
        cas[p] = f'hors cas écrits (sans {s}, gardée {g})'
n = [p for p in e5r if cas[p] != 'sans objet pour cette prise']
k = sum(cas[p] == 'réplication' for p in n)
b2 = 'sans objet' if not n else (f'répliqué sur {len(n)} prises' if k == len(n) else ('démenti' if k == 0 else f'{k} sur {len(n)}'))
txt.append(f'QB2 : « {b2} » ; ' + ' ; '.join(f'{p} : {cas[p]}' for p in e5r))
# QB2b
cas2 = {}
for p in e5r:
    r95, r70, f = pu[p].get('ref', {}), pu[p].get('0.70', {}), ff[p]
    if r95.get('statut') == 'PASS':
        cas2[p] = 'sans objet'
        continue
    if f is None or not f.get('code', ''):
        cas2[p] = 'non jugeable'
        continue
    if r95.get('statut') == 'INCOMPLETE' and r70.get('statut') == 'PASS' and r70.get('fichier_sha_attendu') == 'oui':
        rec = f.get('charges_fausses') == '0' and f.get('blocs_reel_desaccord') == '0' and r70.get('crc_faux') == '0'
        cas2[p] = 'réplication' if rec else 'non recevable'
    elif r95.get('statut') == 'INCOMPLETE' and r70.get('statut') == 'INCOMPLETE':
        cas2[p] = 'démenti'
    else:
        cas2[p] = f"hors cas écrits (ref {r95.get('statut')}, 0.70 {r70.get('statut')})"
n2 = [p for p in e5r if cas2[p] not in ('sans objet', 'non recevable', 'non jugeable')]
k2 = sum(cas2[p] == 'réplication' for p in n2)
b2b = ('non jugeable' if not n2 else (f'répliqué sur {len(n2)} prises' if k2 == len(n2) else ('démenti' if k2 == 0 else f'{k2} sur {len(n2)}')))
txt.append(f'QB2b : « {b2b} » ; ' + ' ; '.join(
    f"{p} : {cas2[p]} (c8:0 perdus 0,95 {pu[p]['ref'].get('perdus_c8:0')}, 0,70 {pu[p]['0.70'].get('perdus_c8:0')} ; "
    f"rangées propres {pu[p]['ref'].get('rangees_propres_moy')} → {pu[p]['0.70'].get('rangees_propres_moy')} ; ff1-run code "
    f"{(ff[p] or {}).get('code')}, charges fausses {(ff[p] or {}).get('charges_fausses')}, réel {(ff[p] or {}).get('blocs_reel_desaccord')}, "
    f"coset {(ff[p] or {}).get('blocs_coset_desaccord')}, incohérents {(ff[p] or {}).get('etats_incoherents')}, CRC faux {pu[p]['0.70'].get('crc_faux')})"
    for p in e5r))
# QB4
pairs = [('HB-E5-1', 'HB-E5p-1'), ('HB-E5-2', 'HB-E5p-2')]
d = []
for a, b in pairs:
    if ret[a] and ret[b]:
        d.append(round(float(cp[b]['sans']['rangees_propres_moy']) - float(cp[a]['sans']['rangees_propres_moy']), 4))
    else:
        d.append(None)
q4 = 'écart répété' if all(x is not None and x >= 0.20 for x in d) else 'non répété'
txt.append(f'QB4 : « {q4} » ; écarts de rangées propres « sans » (E5p - E5) : {d}')
txt.append('QB3 : sans objet (émission M = 32 omise par la règle de temps)')
# Prédictions
pred = []
def jug(cond):
    return 'tenue' if cond else 'démentie'
v = [(p, int(PROD[p]['c8_perdus']) / int(PROD[p]['c8_affiches'])) for p in e5r]
pred.append(('P-B1', jug(all(PROD[p]['statut'] == 'INCOMPLETE' for p in e5r) and all(x > 0.30 for _, x in v)),
             '; '.join(f'{p} {PROD[p]["statut"]}, c8:0 {x:.1%}' for p, x in v)))
v = [(p, cp[p]['sans']['statut'], cp[p]['purg']['statut'], perd(cp[p]['purg'])) for p in e5r]
pred.append(('P-B2', jug(all(s == 'INCOMPLETE' and g == 'PASS' and a / b <= 0.25 for _, s, g, (a, b) in v)),
             '; '.join(f'{p} sans {s}, gardée {g}, c8:0 gardée {a}/{b} = {a / b:.1%}' for p, s, g, (a, b) in v)))
v = [(p, pu[p]['ref']['statut'], pu[p]['0.70'], perd(pu[p]['0.70']), ff[p]) for p in e5r]
pred.append(('P-B2b', jug(all(s == 'INCOMPLETE' and r['statut'] == 'PASS' and r['fichier_sha_attendu'] == 'oui' and a / b <= 0.05
                              and f and f['charges_fausses'] == '0' and r['crc_faux'] == '0' for _, s, r, (a, b), f in v)),
             '; '.join(f"{p} ref {s}, 0,70 {r['statut']} (fichier {r['fichier_sha_attendu']}), c8:0 0,70 {a}/{b}, charges fausses "
                       f"{(f or {}).get('charges_fausses')}, CRC faux {r['crc_faux']}" for p, s, r, (a, b), f in v)))
e5pr = [p for p in E5P if ret[p]]


def cp_borne(k, n, a=0.05):
    # Borne haute unilatérale de Clopper-Pearson (bissection sur la loi binomiale).
    if k >= n:
        return 1.0
    lo, hi = k / n, 1.0
    for _ in range(100):
        m = (lo + hi) / 2
        s = sum(math.comb(n, i) * m ** i * (1 - m) ** (n - i) for i in range(k + 1))
        lo, hi = (m, hi) if s > a else (lo, m)
    return (lo + hi) / 2


v = []
for p in e5pr:
    k4, n4 = int(PROD[p]['c8_perdus_4m']), int(PROD[p]['c8_blocs_4m'])
    bo = cp_borne(k4, n4) if n4 >= 300 else None
    v.append((p, PROD[p]['statut'], k4, n4, bo, float(cp[p]['sans']['rangees_propres_moy'])))
pred.append(('P-B3', jug(all(s == 'PASS' and bo is not None and bo > 0.02 and 0.65 <= rp <= 0.85 for _, s, k4, n4, bo, rp in v)),
             '; '.join(f'{p} {s}, c8:0 sur 4 marqueurs {k4}/{n4}, borne (c) {bo:.4f}, rangées propres « sans » {rp}' for p, s, k4, n4, bo, rp in v)))
v = [(p, perd(cp[p]['purg'])) for p in e5pr]
pred.append(('P-B4', jug(all(a == 0 for _, (a, b) in v)), '; '.join(f'{p} gardée c8:0 {a}/{b}' for p, (a, b) in v)))
v = [(p, perd(pu[p]['0.70'])) for p in e5pr]
pred.append(('P-B4b', jug(all(a == 0 for _, (a, b) in v)), '; '.join(f'{p} 0,70 c8:0 {a}/{b}' for p, (a, b) in v)))
pred.append(('P-B5', 'non jugeable', 'émission M = 32 omise'))
pred.append(('P-B6', 'non jugeable', 'émission M = 32 omise'))
pred.append(('P-B7', jug(all(x is not None and x >= 0.20 for x in d)), f'écarts {d}'))
v = []
for p in E5 + E5P:
    if not ret[p]:
        continue
    D = lire(os.path.join(C, p, 'r_prise', 'decompte.csv')) or []
    for s in ('ref', '0.80', '0.70'):
        rr = [r for r in D if r['seuil'] == s and r['bande'] == 'toutes']
        ev, mal = sum(int(r['evaluables']) for r in rr), sum(int(r['mal_attribuees']) for r in rr)
        v.append((p, s, mal, ev, 100 * mal / ev if ev else None))
pred.append(('P-B8', 'non jugeable' if any(x[4] is None for x in v) else jug(all(x[4] <= 0.1 for x in v)),
             '; '.join(f'{p} {s} {mal}/{ev} = {pc:.3f} %' if pc is not None else f'{p} {s} NOT RUN' for p, s, mal, ev, pc in v)))
for i, j, w in pred:
    txt.append(f'{i} : {j} ({w})')
keys = []
for r in tab:
    keys += [k for k in r if k not in keys]
with open(os.path.join(OUT, 'tableau.csv'), 'w', newline='', encoding='utf-8') as f:
    w = csv.DictWriter(f, keys)
    w.writeheader()
    w.writerows(tab)
open(os.path.join(OUT, 'criteres.txt'), 'w', encoding='utf-8').write('\n'.join(txt) + '\n')
sys.stdout.reconfigure(encoding='utf-8')
print('\n'.join(txt))
