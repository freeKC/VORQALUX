#!/usr/bin/env python3
"""REC-G-22, contrôle B1 (DIAGNOSTIC) : aléa de décodage à la limite, mesuré par une variation de
l'échelle des LLR au seuil de pureté du produit (0,95).

Usage : python3 -I e_resume.py <travail> <sortie>
« ref » = <travail>/purete/runs/ref (seuil 0,95, sans variable) ; « 0.90 », « 0.70 » =
<travail>/purete/runs/<s> ; « f » = <travail>/echelle/runs/<f> (VQ_DIAG_ECHELLE = f, seuil 0,95) ;
« sans » = <travail>/echelle/runs/sans (même binaire, aucune variable).
Comparaison état par état, EXACTEMENT comme pour les seuils (p_resume.py) : clé (époque, compteur)
de etats.csv du rapport fast-decode, colonne decodes ; état en baisse si decodes(config) < decodes(ref),
en hausse si plus grand ; blocs perdus localement, gagnés, solde, par type.

RÈGLE DE LECTURE ÉCRITE AVANT LES DÉCODAGES :
- bruit_1 % (prise, type) = maximum, sur f = 0,99 et f = 1,01, du nombre d'états en baisse, et
  (séparément) du nombre de blocs perdus localement, contre ref ; bruit_0,5 % de même sur 0,995 et 1,005.
- Pour chaque seuil abaissé s (0,90 ; 0,70) et chaque type : R_etats = états en baisse(s) / bruit_1 %,
  R_blocs = blocs perdus localement(s) / bruit_1 % (infini si le bruit est nul et la perte non nulle).
  « dans le bruit » si R_etats <= 1 et R_blocs <= 1 ; « du même ordre » si les deux rapports sont <= 2 ;
  sinon « au-dessus du bruit ».
- Si, pour GC-E3 c2:2, les deux seuils sont « dans le bruit » ou « du même ordre », les pertes locales
  de GC-E3 sont dites compatibles avec un aléa de décodage à la limite (et non attribuables aux rangées
  par cette mesure) ; sinon, elles dépassent cet aléa. Même lecture pour GA-E3 c2:3.
- Identité : « sans » doit donner codes.csv, types.csv, progression.csv identiques à l'octet à ref, et
  les mêmes decodes état par état (bruit de répétition 0).
Sorties : comparaisons.csv, etats_detail.csv, bruit.csv, lecture.csv, identite.txt.
"""
import csv, hashlib, json, os, sys

W, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)
FACT = ['0.99', '1.01', '0.995', '1.005']
PRISES = {'GC-E3': FACT + ['sans'], 'GA-E3': FACT, 'GC-E2': ['0.99', '1.01']}
SEUILS = ['0.90', '0.70']


def sha(p):
    return hashlib.sha256(open(p, 'rb').read()).hexdigest() if os.path.isfile(p) else ''


def chemin(cfg, p):
    if cfg == 'ref' or cfg in SEUILS:
        return os.path.join(W, 'purete/runs', cfg, p)
    return os.path.join(W, 'echelle/runs', cfg, p)


def lire(d):
    rap = os.path.join(d, 'dec', 'rapport')
    if not os.path.isfile(os.path.join(rap, 'summary.json')):
        return None
    j = json.load(open(os.path.join(rap, 'summary.json')))
    fich = open(os.path.join(d, 'sha_fichier.txt')).read().strip() if os.path.isfile(os.path.join(d, 'sha_fichier.txt')) else ''
    return {'statut': j.get('status'), 'fichier': 'oui' if fich and fich == j.get('sha256_expected') else 'non',
            's': j.get('seconds_useful_to_complete'),
            'types': {r['type']: int(r['blocs_affiches']) - int(r['blocs_decodes'])
                      for r in csv.DictReader(open(os.path.join(rap, 'types.csv')))},
            'etats': {(r['epoque'], r['compteur']): (r.get('type', ''), int(r['decodes']), int(r['blocs']), r['iterations_moyennes'])
                      for r in csv.DictReader(open(os.path.join(rap, 'etats.csv')))}, 'rap': rap}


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


comp, detail, bruit, lect, ident = [], [], [], [], []
for p, cfgs in PRISES.items():
    R0 = lire(chemin('ref', p))
    if R0 is None:
        comp.append({'prise': p, 'config': 'ref', 'statut': 'NOT RUN'})
        continue
    tab = {}
    for cfg in cfgs + (SEUILS if p in ('GC-E3', 'GA-E3') else []):
        R = lire(chemin(cfg, p))
        if R is None:
            comp.append({'prise': p, 'config': cfg, 'statut': 'NOT RUN'})
            continue
        acc = {}
        for k in set(R0['etats']) | set(R['etats']):
            t0, d0, b0, it0 = R0['etats'].get(k, ('', 0, 0, ''))
            t1, d1, b1, it1 = R['etats'].get(k, ('', 0, 0, ''))
            t = t0 or t1
            a = acc.setdefault(t, [0, 0, 0, 0])
            if d1 != d0:
                detail.append({'prise': p, 'config': cfg, 'epoque': k[0], 'compteur': k[1], 'type': t, 'blocs': b0 or b1,
                               'decodes_ref': d0, 'decodes_config': d1, 'iterations_moyennes_ref': it0,
                               'iterations_moyennes_config': it1})
            if d1 < d0:
                a[0] += 1
                a[1] += d0 - d1
            elif d1 > d0:
                a[2] += 1
                a[3] += d1 - d0
        for t in sorted(set(acc) | set(R0['types'])):
            a = acc.get(t, [0, 0, 0, 0])
            tab[(cfg, t)] = a
            comp.append({'prise': p, 'config': cfg, 'type': t, 'statut': R['statut'], 'fichier': R['fichier'],
                         's_complet': R['s'], 'perdus_ref': R0['types'].get(t, ''), 'perdus_config': R['types'].get(t, ''),
                         'etats_en_baisse': a[0], 'blocs_perdus_localement': a[1], 'etats_en_hausse': a[2],
                         'blocs_gagnes': a[3], 'solde': a[3] - a[1]})
        if cfg == 'sans':
            for f in ('codes.csv', 'types.csv', 'progression.csv'):
                x, y = sha(os.path.join(R['rap'], f)), sha(os.path.join(R0['rap'], f))
                ident.append(f"{p} sans variable {f} {x[:16]} référence {y[:16]} {'IDENTIQUE' if x == y else 'DIFFERENT'}")
            same = all(R['etats'].get(k, (0, -1))[1] == v[1] for k, v in R0['etats'].items()) and len(R['etats']) == len(R0['etats'])
            ident.append(f"{p} sans variable : decodes état par état {'identiques' if same else 'DIFFERENTS'} ({len(R['etats'])} états)")
    types = sorted({t for (_, t) in tab})
    for t in types:
        b = {}
        for nom, fs in (('1 %', ['0.99', '1.01']), ('0,5 %', ['0.995', '1.005'])):
            v = [tab[(f, t)] for f in fs if (f, t) in tab]
            if v:
                b[nom] = (max(x[0] for x in v), max(x[1] for x in v))
                bruit.append({'prise': p, 'type': t, 'variation': nom, 'facteurs': ' '.join(f for f in fs if (f, t) in tab),
                              'etats_en_baisse_max': b[nom][0], 'blocs_perdus_max': b[nom][1]})
        if '1 %' not in b:
            continue
        for s in SEUILS:
            if (s, t) not in tab:
                continue
            e, bl = tab[(s, t)][0], tab[(s, t)][1]
            be, bb = b['1 %']
            r = lambda x, y: (x / y) if y else (0.0 if x == 0 else float('inf'))
            re_, rb = r(e, be), r(bl, bb)
            cl = 'dans le bruit' if re_ <= 1 and rb <= 1 else ('du même ordre' if re_ <= 2 and rb <= 2 else 'au-dessus du bruit')
            lect.append({'prise': p, 'type': t, 'seuil': s, 'etats_en_baisse': e, 'blocs_perdus_localement': bl,
                         'bruit_1pc_etats': be, 'bruit_1pc_blocs': bb, 'R_etats': round(re_, 2), 'R_blocs': round(rb, 2),
                         'classe': cl})
for nom, rows in (('comparaisons.csv', comp), ('etats_detail.csv', detail), ('bruit.csv', bruit), ('lecture.csv', lect)):
    ecrire(nom, rows)
open(os.path.join(OUT, 'identite.txt'), 'w').write('\n'.join(ident) + '\n')
