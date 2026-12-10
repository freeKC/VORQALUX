#!/usr/bin/env python3
"""REC-G-22 (DIAGNOSTIC) : pondération des rangées par leur pureté, contre les seuils 0,95 et 0,70.

Usage : python3 -I p_resume.py <travail> <sortie>
« sans_095 » = <travail>/purete/runs/ref ; « sans_070 » = <travail>/purete/runs/0.70 (identités à la
MESURE établies) ; « poids » = <travail>/poids/runs/poids (VQ_DIAG_POIDS, rangées admises dès 0,70).
CRITÈRE ÉCRIT AVANT LES DÉCODAGES : (1) pertes locales supprimées si, sur GC-E3 et GA-E3, aucun état
décodé à sans_095 ne perd de bloc avec la pondération (états en baisse = 0 ; bruit de répétition 0,
décodage déterministe) ; (2) apport gardé sur GC-E5 si le fichier est reconstruit et si les blocs
c8:0 perdus ne dépassent pas ceux de sans_070 ; (3) aucune charge fausse dans les rejeux ff1-run.
Sorties : prises.csv, types.csv, etats_en_baisse.csv (contre sans_095 et contre sans_070),
ff1_verdicts.csv, identite.txt, critere.txt.
"""
import csv, hashlib, json, os, sys

W, OUT = sys.argv[1], sys.argv[2]
PRISES = ['GC-E5', 'GC-E3', 'GA-E3', 'GC-E5p']
CONF = {'sans_095': 'purete/runs/ref', 'sans_070': 'purete/runs/0.70', 'poids': 'poids/runs/poids'}
os.makedirs(OUT, exist_ok=True)


def sha(p):
    return hashlib.sha256(open(p, 'rb').read()).hexdigest() if os.path.isfile(p) else ''


def lire(d):
    rap = os.path.join(d, 'dec', 'rapport')
    if not os.path.isfile(os.path.join(rap, 'summary.json')):
        return None
    j = json.load(open(os.path.join(rap, 'summary.json')))
    R = [float(r['rangees_propres']) for r in csv.DictReader(open(os.path.join(rap, 'images.csv')))]
    fich = open(os.path.join(d, 'sha_fichier.txt')).read().strip() if os.path.isfile(os.path.join(d, 'sha_fichier.txt')) else ''
    return {'statut': j.get('status'), 'chunks': f"{j.get('chunks_verified')}/{j.get('chunk_count')}",
            'fichier': 'oui' if fich and fich == j.get('sha256_expected') else ('non' if fich else 'aucun'),
            'rp': sum(R) / len(R), 's': j.get('seconds_useful_to_complete'),
            'crc': sum(int(r['crc_faux']) for r in csv.DictReader(open(os.path.join(rap, 'codes.csv')))),
            'types': {r['type']: (int(r['blocs_affiches']), int(r['blocs_affiches']) - int(r['blocs_decodes']))
                      for r in csv.DictReader(open(os.path.join(rap, 'types.csv')))},
            'etats': {(r['epoque'], r['compteur']): (r.get('type', ''), int(r['decodes']))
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


prises, types_rows, baisse, verd, ident, echecs = [], [], [], [], [], []
for p in PRISES:
    R = {c: lire(os.path.join(W, rel, p)) for c, rel in CONF.items()}
    for c, x in R.items():
        if x is None:
            prises.append({'prise': p, 'config': c, 'statut': 'NOT RUN'})
            continue
        prises.append({'prise': p, 'config': c, 'statut': x['statut'], 'chunks': x['chunks'], 'fichier': x['fichier'],
                       'rangees_propres': round(x['rp'], 4), 'crc_faux': x['crc'], 's_complet': x['s']})
    if any(x is None for x in R.values()):
        echecs.append(f'{p} : NOT RUN')
        continue
    for t in sorted(R['sans_095']['types']):
        types_rows.append({'prise': p, 'type': t, 'blocs_affiches': R['sans_095']['types'][t][0],
                           **{f'perdus_{c}': R[c]['types'].get(t, (0, ''))[1] for c in CONF}})
    for refc in ('sans_095', 'sans_070'):
        E0, E1 = R[refc]['etats'], R['poids']['etats']
        acc = {}
        for k in set(E0) | set(E1):
            t0, d0 = E0.get(k, ('', 0))
            t1, d1 = E1.get(k, ('', 0))
            a = acc.setdefault(t0 or t1, [0, 0, 0, 0])
            if d1 < d0:
                a[0] += 1
                a[1] += d0 - d1
            elif d1 > d0:
                a[2] += 1
                a[3] += d1 - d0
        for t, a in sorted(acc.items()):
            baisse.append({'prise': p, 'contre': refc, 'type': t, 'etats_en_baisse': a[0], 'blocs_perdus_localement': a[1],
                           'etats_en_hausse': a[2], 'blocs_gagnes': a[3], 'solde': a[3] - a[1]})
            if refc == 'sans_095' and p in ('GC-E3', 'GA-E3') and a[0] > 0:
                echecs.append(f'{p} {t} : {a[0]} états en baisse ({a[1]} blocs) contre le seuil 0,95')
    vj = os.path.join(W, 'poids/ff1', p, 'run/verdict.json')
    if os.path.isfile(vj):
        v = json.load(open(vj))
        a = v['agreement']
        verd.append({'prise': p, 'code': v['exit_code'], 'fast_decode_identiques': v['fast_decode']['identical'],
                     'compares': v['fast_decode']['compared'], 'charges_fausses': a['product_wrong_payload'],
                     'blocs_reel_desaccord': a['real_block_diff'], 'obs_plus_proches_voisin': v['obs_closer_to_neighbour'],
                     'etats_incoherents': v['states_incoherent']})
        if a['product_wrong_payload'] > 0:
            echecs.append(f'{p} : {a["product_wrong_payload"]} charges fausses')
    else:
        echecs.append(f'{p} : rejeu ff1-run NOT RUN')
g = lire(os.path.join(W, 'poids/runs/poids/GC-E5'))
s7 = lire(os.path.join(W, 'purete/runs/0.70/GC-E5'))
if g and s7:
    l, l7 = g['types'].get('c8:0', (0, 0))[1], s7['types'].get('c8:0', (0, 0))[1]
    if not (g['statut'] == 'PASS' and g['fichier'] == 'oui') or l > l7:
        echecs.append(f"GC-E5 : apport perdu ({g['statut']}, c8:0 {l} perdus contre {l7} au seuil 0,70)")
a, b = lire(os.path.join(W, 'poids/runs/sans/GC-E5p')), lire(os.path.join(W, 'purete/runs/ref/GC-E5p'))
if a and b:
    for f in ('codes.csv', 'types.csv', 'progression.csv'):
        x, y = sha(os.path.join(a['rap'], f)), sha(os.path.join(b['rap'], f))
        ident.append(f"GC-E5p sans variable {f} {x[:16]} référence {y[:16]} {'IDENTIQUE' if x == y else 'DIFFERENT'}")
for nom, rows in (('prises.csv', prises), ('types.csv', types_rows), ('etats_en_baisse.csv', baisse), ('ff1_verdicts.csv', verd)):
    ecrire(nom, rows)
open(os.path.join(OUT, 'identite.txt'), 'w').write('\n'.join(ident) + '\n')
open(os.path.join(OUT, 'critere.txt'), 'w').write(
    'Critère écrit avant les décodages (docstring de p_resume.py).\nVerdict : '
    + ('la pondération SUPPRIME les pertes locales de GC-E3 et GA-E3 sans perdre l\'apport sur GC-E5\n' if not echecs
       else 'NON (critère non rempli)\n') + ''.join(f'  échec : {e}\n' for e in echecs))
