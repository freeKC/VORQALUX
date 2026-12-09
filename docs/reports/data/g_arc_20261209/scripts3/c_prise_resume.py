#!/usr/bin/env python3
"""Troisième variante (DIAGNOSTIC) : résumé d une prise décodée par c_prise.sh, toutes formes de recalage.
Usage : python3 -I c_prise_resume.py <dossier de la prise> <nom>
Sorties dans le dossier : resume.csv (statut, fichier, rangées propres, pertes par type, CRC faux,
par variante et seuil) et etats_en_baisse.csv (états décodés au seuil du produit sans variante qui
perdent des blocs dans chaque autre configuration, clé époque + compteur)."""
import csv, json, math, os, sys

P, N = sys.argv[1], sys.argv[2]
rows, etats = [], {}
for v in ('sans', 'amplitude', 'image', 'pur', 'purg', 'oracle'):
    for s in sorted(os.listdir(os.path.join(P, v))) if os.path.isdir(os.path.join(P, v)) else []:
        d = os.path.join(P, v, s, N)
        rap = os.path.join(d, 'dec', 'rapport')
        if not os.path.isfile(os.path.join(rap, 'summary.json')):
            rows.append({'variante': v, 'seuil': s, 'statut': 'NOT RUN'})
            continue
        j = json.load(open(os.path.join(rap, 'summary.json')))
        fich = open(os.path.join(d, 'sha_fichier.txt')).read().strip() if os.path.exists(os.path.join(d, 'sha_fichier.txt')) else ''
        img = list(csv.DictReader(open(os.path.join(rap, 'images.csv'))))
        rp = [float(r['rangees_propres']) for r in img if r['rangees_propres'] not in ('', 'NaN')]
        row = {'variante': v, 'seuil': s, 'statut': j.get('status'),
               'fichier_sha_attendu': 'oui' if fich and fich == j.get('sha256_expected') else 'non',
               'rangees_propres_moy': round(sum(rp) / len(rp), 4) if rp else '',
               'crc_faux': sum(int(r['crc_faux']) for r in csv.DictReader(open(os.path.join(rap, 'codes.csv'))))}
        tp = os.path.join(rap, 'types.csv')
        if os.path.isfile(tp):
            for r in csv.DictReader(open(tp)):
                row[f"perdus_{r['type']}"] = f"{int(r['blocs_affiches']) - int(r['blocs_decodes'])}/{r['blocs_affiches']}"
        rows.append(row)
        etats[(v, s)] = {(r['epoque'], r['compteur']): (r.get('type', ''), int(r['decodes']))
                         for r in csv.DictReader(open(os.path.join(rap, 'etats.csv')))}
keys = []
for r in rows:
    keys += [k for k in r if k not in keys]
with open(os.path.join(P, 'resume.csv'), 'w', newline='') as f:
    w = csv.DictWriter(f, keys)
    w.writeheader()
    w.writerows(rows)
E0 = etats.get(('sans', 'ref'))
out = []
for (v, s), E in sorted(etats.items()):
    if E0 is None or (v, s) == ('sans', 'ref'):
        continue
    acc = {}
    for k, (t, d0) in E0.items():
        d1 = E.get(k, ('', 0))[1]
        a = acc.setdefault(t, [0, 0])
        if d1 < d0:
            a[0] += 1
            a[1] += d0 - d1
    for t, (n, b) in sorted(acc.items()):
        out.append({'variante': v, 'seuil': s, 'type': t, 'etats_en_baisse': n, 'blocs_perdus_localement': b})
with open(os.path.join(P, 'etats_en_baisse.csv'), 'w', newline='') as f:
    w = csv.DictWriter(f, ['variante', 'seuil', 'type', 'etats_en_baisse', 'blocs_perdus_localement'])
    w.writeheader()
    w.writerows(out)
