#!/usr/bin/env python3
"""REC-G-14 / REC-G-23 (DIAGNOSTIC) : résumé des décodages avec et sans la variante « arc ».

Usage : python3 -I a_resume.py <arc/runs_arc> <purete/runs> <sortie>
Configurations : sans_095 = <purete/runs>/ref (seuil du produit, sans variante ; contrôlé identique à
la MESURE dans l'étude de pureté) ; sans_070 = <purete/runs>/0.70 ; arc_095 = <runs_arc>/ref ;
arc_070 = <runs_arc>/0.70.
Sorties : prises.csv (statut, chunks, fichier, blocs, CRC faux, rangées propres moyennes) ;
types.csv (blocs perdus par type) ; etats_en_baisse.csv (par configuration contre sans_095, clé
époque + compteur de etats.csv, même définition que l'étude de pureté) ; phase.csv (rangées propres
dans et hors des images « à cheval » : fenêtre de deux dixièmes de phase où sans_095 a le moins de
rangées propres, méthode de l'étude de pureté) ; apport.csv (part de l'apport du seuil 0,70 obtenue
par la variante seule : (X(sans_095) - X(arc_095)) / (X(sans_095) - X(sans_070)) pour X = blocs
perdus d'un type, et la même chose pour les rangées propres) ; arc_profils.csv (médiane par image du
décalage retenu par tranche de hauteur, px écran, et des coefficients de l'arc).
"""
import csv, gzip, json, math, os, sys
import numpy as np

RA, PR, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
PRISES = ['GC-E5', 'GC-E5p', 'GC-E4', 'GC-E3', 'GA-E3']
CONF = {'sans_095': (PR, 'ref'), 'sans_070': (PR, '0.70'), 'arc_095': (RA, 'ref'), 'arc_070': (RA, '0.70')}


def fl(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return math.nan


def phases(R):
    t = np.array([fl(r['ts_ns']) for r in R]) / 1e9
    ok = [i for i, r in enumerate(R) if r['bandeau_haut'].isdigit()]
    if len(ok) < 20:
        return None
    c = np.array([int(R[i]['bandeau_haut']) for i in ok], float)
    A = np.c_[np.ones(len(ok)), t[ok] - t[0]]
    for _ in range(3):
        coef, *_ = np.linalg.lstsq(A, c, rcond=None)
        keep = np.abs(c - A @ coef) < 1.5
        A, c = A[keep], c[keep]
    a, b = coef
    return (a + b * (t - t[0])) % 1.0


def ecrire(nom, rows):
    keys = []
    for r in rows:
        for k in r:
            if k not in keys:
                keys.append(k)
    with open(os.path.join(OUT, nom), 'w', newline='') as f:
        w = csv.DictWriter(f, keys)
        w.writeheader()
        w.writerows(rows)


os.makedirs(OUT, exist_ok=True)
prises, types_rows, baisse, phase_rows, apport, profils = [], [], [], [], [], []
for n in PRISES:
    perdus, rp_moy, etats, fen = {}, {}, {}, None
    for cf in ('sans_095', 'sans_070', 'arc_095', 'arc_070'):
        base, s = CONF[cf]
        d = os.path.join(base, s, n)
        rap = os.path.join(d, 'dec', 'rapport')
        if not os.path.isfile(os.path.join(rap, 'summary.json')):
            prises.append({'prise': n, 'config': cf, 'statut': 'NOT RUN'})
            continue
        j = json.load(open(os.path.join(rap, 'summary.json')))
        C = list(csv.DictReader(open(os.path.join(rap, 'codes.csv'))))
        R = list(csv.DictReader(open(os.path.join(rap, 'images.csv'))))
        rp = np.array([fl(r['rangees_propres']) for r in R])
        fich = open(os.path.join(d, 'sha_fichier.txt')).read().strip() if os.path.exists(os.path.join(d, 'sha_fichier.txt')) else ''
        rp_moy[cf] = float(np.nanmean(rp))
        prises.append({
            'prise': n, 'config': cf, 'statut': j.get('status'),
            'chunks': f"{j.get('chunks_verified')}/{j.get('chunk_count')}",
            'fichier_sha_attendu': 'oui' if fich and fich == j.get('sha256_expected') else ('non' if fich else 'aucun fichier'),
            'blocs_affiches': j.get('blocks_shown'), 'blocs_decodes': j.get('blocks_decoded'),
            'crc_faux': sum(int(r['crc_faux']) for r in C),
            'rangees_propres_moy': round(rp_moy[cf], 4),
            's_jusqu_a_complet': j.get('seconds_useful_to_complete'),
        })
        perdus[cf] = {}
        for r in csv.DictReader(open(os.path.join(rap, 'types.csv'))):
            p = int(r['blocs_affiches']) - int(r['blocs_decodes'])
            perdus[cf][r['type']] = p
            types_rows.append({'prise': n, 'config': cf, 'type': r['type'], 'blocs_affiches': r['blocs_affiches'],
                               'blocs_perdus': p, 'pertes_pct': r['pertes_pct']})
        etats[cf] = {(r['epoque'], r['compteur']): (r.get('type', ''), int(r['decodes']))
                     for r in csv.DictReader(open(os.path.join(rap, 'etats.csv')))}
        ph = phases(R)
        if ph is not None:
            dec = np.floor(ph * 10).astype(int) % 10
            if cf == 'sans_095':
                m = np.array([np.nanmean(rp[dec == k]) if (dec == k).any() else np.inf for k in range(10)])
                m2 = [m[k] + m[(k + 1) % 10] for k in range(10)]
                fen = int(np.argmin(m2))
            k0 = fen if fen is not None else 4
            ch = (dec == k0) | (dec == (k0 + 1) % 10)
            phase_rows.append({'prise': n, 'config': cf, 'fenetre': f'{k0 / 10:.1f}-{(k0 + 2) / 10:.1f}',
                               'images_a_cheval': int(ch.sum()), 'rp_a_cheval': round(float(np.nanmean(rp[ch])), 4),
                               'rp_hors': round(float(np.nanmean(rp[~ch])), 4)})
        if cf.startswith('arc'):
            fa = os.path.join(d, 'arc.csv.gz')
            if os.path.isfile(fa):
                A = list(csv.DictReader(gzip.open(fa, 'rt')))
                row = {'prise': n, 'config': cf, 'images': len(A)}
                for c in 'gd':
                    for k in range(10):
                        v = [fl(r[f't{k}_{c}']) for r in A]
                        v = [x for x in v if math.isfinite(x)]
                        row[f't{k}_{c}'] = round(float(np.median(v)), 2) if v else ''
                    for x in 'abc':
                        v = [fl(r[f'{x}_{c}']) for r in A]
                        v = [y for y in v if math.isfinite(y)]
                        row[f'{x}_{c}'] = round(float(np.median(v)), 3) if v else ''
                profils.append(row)
    # États en baisse contre sans_095.
    E0 = etats.get('sans_095')
    for cf in ('sans_070', 'arc_095', 'arc_070'):
        E = etats.get(cf)
        if E0 is None or E is None:
            continue
        acc = {}
        for k in set(E0) | set(E):
            t0, d0 = E0.get(k, ('', 0))
            t1, d1 = E.get(k, ('', 0))
            a = acc.setdefault(t0 or t1, {'etats_en_baisse': 0, 'blocs_perdus_localement': 0,
                                          'etats_en_hausse': 0, 'blocs_gagnes': 0})
            if d1 < d0:
                a['etats_en_baisse'] += 1
                a['blocs_perdus_localement'] += d0 - d1
            elif d1 > d0:
                a['etats_en_hausse'] += 1
                a['blocs_gagnes'] += d1 - d0
        for t in sorted(acc):
            baisse.append({'prise': n, 'config': cf, 'type': t, **acc[t]})
    # Part de l'apport du seuil bas obtenue par la variante seule.
    if all(c in perdus for c in ('sans_095', 'sans_070', 'arc_095')):
        for t in sorted(perdus['sans_095']):
            g = perdus['sans_095'][t] - perdus['sans_070'].get(t, 0)
            a = perdus['sans_095'][t] - perdus['arc_095'].get(t, 0)
            apport.append({'prise': n, 'grandeur': f'blocs perdus {t}', 'sans_095': perdus['sans_095'][t],
                           'sans_070': perdus['sans_070'].get(t, ''), 'arc_095': perdus['arc_095'].get(t, ''),
                           'arc_070': perdus.get('arc_070', {}).get(t, ''),
                           'part_apport_seuil_bas': round(a / g, 4) if g > 0 else ''})
        g = rp_moy['sans_070'] - rp_moy['sans_095']
        a = rp_moy['arc_095'] - rp_moy['sans_095']
        apport.append({'prise': n, 'grandeur': 'rangees propres', 'sans_095': round(rp_moy['sans_095'], 4),
                       'sans_070': round(rp_moy['sans_070'], 4), 'arc_095': round(rp_moy['arc_095'], 4),
                       'arc_070': round(rp_moy['arc_070'], 4) if 'arc_070' in rp_moy else '',
                       'part_apport_seuil_bas': round(a / g, 4) if g > 0 else ''})

for nom, rows in (('prises.csv', prises), ('types.csv', types_rows), ('etats_en_baisse.csv', baisse),
                  ('phase.csv', phase_rows), ('apport.csv', apport), ('arc_profils.csv', profils)):
    ecrire(nom, rows)
