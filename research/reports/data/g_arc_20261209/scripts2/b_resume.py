#!/usr/bin/env python3
"""Seconde variante (DIAGNOSTIC) : résumé des décodages, toutes formes de recalage.

Usage : python3 -I b_resume.py <travail> <sortie>
Configurations (dossier <travail>/...) : sans_095 / sans_070 = purete/runs/{ref,0.70} (front du
produit) ; amp_095 / amp_070 = arc/runs_arc/{ref,0.70} (arc d'amplitude, première variante) ;
img_095 / img_070 = arc2/runs_b/image/... (décalage constant par image, maximum d'amplitude) ;
orc_* = arc2/runs_b/oracle/... (profil de pureté fixé par prise, ORACLE) ; pur_* =
arc2/runs_b/pur/... (estimation par image fondée sur la pureté) ; bal_095 =
arc2/runs_b/balayage/ref (lecture du produit + vidage du balayage : contrôle de passivité).
Sorties : prises.csv, types.csv, etats_en_baisse.csv (contre sans_095, clé époque + compteur ; solde =
gagnés - perdus localement), apport.csv (part de l'apport du seuil 0,70 obtenue par chaque recalage
seul au seuil 0,95 : (X(sans_095) - X(r_095)) / (X(sans_095) - X(sans_070)), X = blocs perdus d'un
type ou rangées propres avec le signe inverse), passivite.txt (empreintes de bal_095 contre
sans_095), pur_profils.csv (médiane par image des décalages par dixième de la forme pur).
"""
import csv, gzip, hashlib, json, math, os, sys

W, OUT = sys.argv[1], sys.argv[2]
PRISES = ['GC-E5', 'GC-E5p', 'GC-E4', 'GC-E3', 'GA-E3']
CONF = {'sans_095': 'purete/runs/ref', 'sans_070': 'purete/runs/0.70', 'amp_095': 'arc/runs_arc/ref',
        'amp_070': 'arc/runs_arc/0.70', 'img_095': 'arc2/runs_b/image/ref', 'img_070': 'arc2/runs_b/image/0.70',
        'orc_095': 'arc2/runs_b/oracle/ref', 'orc_070': 'arc2/runs_b/oracle/0.70',
        'pur_095': 'arc2/runs_b/pur/ref', 'pur_070': 'arc2/runs_b/pur/0.70', 'bal_095': 'arc2/runs_b/balayage/ref'}


def ecrire(nom, rows):
    keys = []
    for r in rows:
        keys += [k for k in r if k not in keys]
    with open(os.path.join(OUT, nom), 'w', newline='') as f:
        w = csv.DictWriter(f, keys)
        w.writeheader()
        w.writerows(rows)


def sha(p):
    return hashlib.sha256(open(p, 'rb').read()).hexdigest() if os.path.isfile(p) else ''


os.makedirs(OUT, exist_ok=True)
prises, types_rows, baisse, apport, prof, pas = [], [], [], [], [], []
for n in PRISES:
    perdus, rp, etats = {}, {}, {}
    for cf, rel in CONF.items():
        d = os.path.join(W, rel, n)
        rap = os.path.join(d, 'dec', 'rapport')
        if not os.path.isfile(os.path.join(rap, 'summary.json')):
            continue
        j = json.load(open(os.path.join(rap, 'summary.json')))
        C = list(csv.DictReader(open(os.path.join(rap, 'codes.csv'))))
        R = [float(r['rangees_propres']) for r in csv.DictReader(open(os.path.join(rap, 'images.csv')))]
        fich = open(os.path.join(d, 'sha_fichier.txt')).read().strip() if os.path.isfile(os.path.join(d, 'sha_fichier.txt')) else ''
        rp[cf] = sum(R) / len(R)
        prises.append({'prise': n, 'config': cf, 'statut': j.get('status'),
                       'chunks': f"{j.get('chunks_verified')}/{j.get('chunk_count')}",
                       'fichier_sha_attendu': 'oui' if fich and fich == j.get('sha256_expected') else ('non' if fich else 'aucun fichier'),
                       'crc_faux': sum(int(r['crc_faux']) for r in C), 'rangees_propres_moy': round(rp[cf], 4),
                       's_jusqu_a_complet': j.get('seconds_useful_to_complete')})
        perdus[cf] = {}
        for r in csv.DictReader(open(os.path.join(rap, 'types.csv'))):
            perdus[cf][r['type']] = int(r['blocs_affiches']) - int(r['blocs_decodes'])
            types_rows.append({'prise': n, 'config': cf, 'type': r['type'], 'blocs_affiches': r['blocs_affiches'],
                               'blocs_perdus': perdus[cf][r['type']]})
        etats[cf] = {(r['epoque'], r['compteur']): (r.get('type', ''), int(r['decodes']))
                     for r in csv.DictReader(open(os.path.join(rap, 'etats.csv')))}
        if cf == 'bal_095':
            ref = os.path.join(W, CONF['sans_095'], n, 'dec', 'rapport')
            for f in ('codes.csv', 'types.csv', 'progression.csv'):
                a, b = sha(os.path.join(rap, f)), sha(os.path.join(ref, f))
                pas.append(f"{n} {f} balayage {a[:16]} sans {b[:16]} {'IDENTIQUE' if a == b else 'DIFFERENT'}")
        if cf.startswith('pur'):
            fa = os.path.join(d, 'arc.csv.gz')
            if os.path.isfile(fa):
                A = list(csv.DictReader(gzip.open(fa, 'rt')))
                row = {'prise': n, 'config': cf, 'images': len(A)}
                for c in 'gd':
                    for k in range(10):
                        v = sorted(x for x in (float(r[f't{k}_{c}']) for r in A) if math.isfinite(x))
                        row[f't{k}_{c}'] = v[len(v) // 2] if v else ''
                        row[f'nan_t{k}_{c}'] = len(A) - len(v)
                prof.append(row)
    E0 = etats.get('sans_095')
    for cf, E in etats.items():
        if cf in ('sans_095', 'bal_095') or E0 is None:
            continue
        acc = {}
        for k in set(E0) | set(E):
            t0, d0 = E0.get(k, ('', 0))
            t1, d1 = E.get(k, ('', 0))
            a = acc.setdefault(t0 or t1, [0, 0, 0, 0])
            if d1 < d0:
                a[0] += 1
                a[1] += d0 - d1
            elif d1 > d0:
                a[2] += 1
                a[3] += d1 - d0
        for t, a in sorted(acc.items()):
            baisse.append({'prise': n, 'config': cf, 'type': t, 'etats_en_baisse': a[0], 'blocs_perdus_localement': a[1],
                           'etats_en_hausse': a[2], 'blocs_gagnes': a[3], 'solde': a[3] - a[1]})
    if 'sans_095' in perdus and 'sans_070' in perdus:
        for cf in ('amp_095', 'img_095', 'orc_095', 'pur_095'):
            if cf not in perdus:
                continue
            for t in sorted(perdus['sans_095']):
                g = perdus['sans_095'][t] - perdus['sans_070'].get(t, 0)
                a = perdus['sans_095'][t] - perdus[cf].get(t, 0)
                apport.append({'prise': n, 'config': cf, 'grandeur': f'blocs perdus {t}',
                               'sans_095': perdus['sans_095'][t], 'sans_070': perdus['sans_070'].get(t), 'recalage_095': perdus[cf].get(t),
                               'part_apport_seuil_bas': round(a / g, 4) if g > 0 else ''})
            g = rp['sans_070'] - rp['sans_095']
            a = rp[cf] - rp['sans_095']
            apport.append({'prise': n, 'config': cf, 'grandeur': 'rangees propres', 'sans_095': round(rp['sans_095'], 4),
                           'sans_070': round(rp['sans_070'], 4), 'recalage_095': round(rp[cf], 4),
                           'part_apport_seuil_bas': round(a / g, 4) if g > 0 else ''})
for nom, rows in (('prises.csv', prises), ('types.csv', types_rows), ('etats_en_baisse.csv', baisse),
                  ('apport.csv', apport), ('pur_profils.csv', prof)):
    if rows:
        ecrire(nom, rows)
open(os.path.join(OUT, 'passivite.txt'), 'w').write('\n'.join(pas) + '\n')
