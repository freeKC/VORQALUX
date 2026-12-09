#!/usr/bin/env python3
"""Troisième variante (DIAGNOSTIC) : forme (ii) gardée contre le front du produit, seuil 0,95.

Usage : python3 -I c_resume.py <travail> <sortie>
« sans » = <travail>/purete/runs/ref (identité à la MESURE établie) ; « purg » =
<travail>/arc3/runs_c/purg/ref ; répétitions sans variable : <travail>/arc3/runs_c/{sans,sans2}/ref.
Sorties : prises.csv ; types.csv (blocs perdus par type, écart purg - sans) ; etats_en_baisse.csv
(contre sans, clé époque + compteur) ; garde.csv (images où le profil est gardé) ; bruit.txt
(répétitions contre sans : empreintes de codes.csv, types.csv, progression.csv et écarts de blocs
perdus par type ; bruit = plus grand écart absolu par type) ; melange.csv (si les décomptes de
l'instrument par rangée existent : rangées admises et mêlées par type et bande, sans et purg) ;
critere.txt (critère écrit d'avance : GC-E5 reconstruit au seuil du produit ET, pour chaque prise de
près et chaque type, blocs perdus purg - sans <= bruit de répétition).
"""
import csv, gzip, hashlib, json, os, sys

W, OUT = sys.argv[1], sys.argv[2]
PRISES = ['GC-E5', 'GA-E3', 'GC-E3', 'GC-E5p', 'GC-E4', 'GC-E2', 'GC-E1', 'GA-E1']
PRES = [p for p in PRISES if p != 'GC-E5']
SANS = os.path.join(W, 'purete/runs/ref')
C3 = os.path.join(W, 'arc3')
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
    T = {r['type']: (int(r['blocs_affiches']), int(r['blocs_affiches']) - int(r['blocs_decodes']))
         for r in csv.DictReader(open(os.path.join(rap, 'types.csv')))}
    E = {(r['epoque'], r['compteur']): (r.get('type', ''), int(r['decodes']))
         for r in csv.DictReader(open(os.path.join(rap, 'etats.csv')))}
    crc = sum(int(r['crc_faux']) for r in csv.DictReader(open(os.path.join(rap, 'codes.csv'))))
    return {'statut': j.get('status'), 'chunks': f"{j.get('chunks_verified')}/{j.get('chunk_count')}",
            'fichier': 'oui' if fich and fich == j.get('sha256_expected') else ('non' if fich else 'aucun'),
            'rp': sum(R) / len(R), 'types': T, 'etats': E, 'crc': crc, 'rap': rap,
            's': j.get('seconds_useful_to_complete')}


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


# Bruit de répétition.
bruit, btxt = {}, []
for m in ('sans', 'sans2'):
    for p in PRISES:
        a = lire(os.path.join(C3, 'runs_c', m, 'ref', p))
        b = lire(os.path.join(SANS, p))
        if a is None or b is None:
            continue
        for f in ('codes.csv', 'types.csv', 'progression.csv'):
            x, y = sha(os.path.join(a['rap'], f)), sha(os.path.join(b['rap'], f))
            btxt.append(f"{m} {p} {f} {x[:16]} sans {y[:16]} {'IDENTIQUE' if x == y else 'DIFFERENT'}")
        for t, (_, lost) in b['types'].items():
            e = abs(a['types'].get(t, (0, 0))[1] - lost)
            bruit[t] = max(bruit.get(t, 0), e)
            btxt.append(f"{m} {p} {t} perdus {a['types'].get(t, (0, 0))[1]} sans {lost} ecart {e}")
btxt.append('bruit de répétition par type (plus grand écart absolu) : ' + (', '.join(f'{t} {v}' for t, v in sorted(bruit.items())) or 'aucune répétition'))
open(os.path.join(OUT, 'bruit.txt'), 'w').write('\n'.join(btxt) + '\n')

prises, types_rows, baisse, garde, echecs = [], [], [], [], []
res = {}
for p in PRISES:
    s, g = lire(os.path.join(SANS, p)), lire(os.path.join(C3, 'runs_c', 'purg', 'ref', p))
    if s is None or g is None:
        prises.append({'prise': p, 'statut_purg': 'NOT RUN'})
        if p == 'GC-E5' or p in PRES:
            echecs.append(f'{p} : NOT RUN')
        continue
    res[p] = (s, g)
    prises.append({'prise': p, 'statut_sans': s['statut'], 'chunks_sans': s['chunks'], 'rp_sans': round(s['rp'], 4),
                   'statut_purg': g['statut'], 'chunks_purg': g['chunks'], 'fichier_purg': g['fichier'],
                   'rp_purg': round(g['rp'], 4), 'crc_faux_purg': g['crc'], 's_complet_sans': s['s'], 's_complet_purg': g['s']})
    for t in sorted(s['types']):
        a, ls = s['types'][t]
        lg = g['types'].get(t, (a, a))[1]
        types_rows.append({'prise': p, 'type': t, 'blocs_affiches': a, 'perdus_sans': ls, 'perdus_purg': lg,
                           'ecart': lg - ls, 'bruit': bruit.get(t, 0)})
        if p in PRES and lg - ls > bruit.get(t, 0):
            echecs.append(f'{p} {t} : {lg - ls} blocs perdus de plus (bruit {bruit.get(t, 0)})')
    acc = {}
    for k in set(s['etats']) | set(g['etats']):
        t0, d0 = s['etats'].get(k, ('', 0))
        t1, d1 = g['etats'].get(k, ('', 0))
        a = acc.setdefault(t0 or t1, [0, 0, 0, 0])
        if d1 < d0:
            a[0] += 1
            a[1] += d0 - d1
        elif d1 > d0:
            a[2] += 1
            a[3] += d1 - d0
    for t, a in sorted(acc.items()):
        baisse.append({'prise': p, 'type': t, 'etats_en_baisse': a[0], 'blocs_perdus_localement': a[1],
                       'etats_en_hausse': a[2], 'blocs_gagnes': a[3], 'solde': a[3] - a[1]})
    fg = os.path.join(C3, 'runs_c', 'purg', 'ref', p, 'garde.csv.gz')
    if os.path.isfile(fg):
        G = list(csv.DictReader(gzip.open(fg, 'rt')))
        k = [r for r in G if r['garde'] == '1']
        garde.append({'prise': p, 'images_estimees': len(G), 'images_gardees': len(k),
                      'part_gardees': round(len(k) / len(G), 4) if G else '',
                      'gain_moyen_rangees_pures_gardees': round(sum(int(r['propres_profil']) - int(r['propres_nominal']) for r in k) / len(k), 1) if k else ''})
if 'GC-E5' in res:
    g = res['GC-E5'][1]
    if not (g['statut'] == 'PASS' and g['fichier'] == 'oui'):
        echecs.insert(0, f"GC-E5 : non reconstruit au seuil du produit ({g['statut']}, {g['chunks']})")
mel = []
for lab, f in (('sans', os.path.join(W, 'rangees/resume/decompte.csv')), ('purg', os.path.join(OUT, 'rangees/decompte.csv'))):
    if os.path.isfile(f):
        for r in csv.DictReader(open(f)):
            if r['seuil'] == 'ref' and r['prise'] in ('GC-E5', 'GA-E3', 'GC-E3') and r['bande'] == 'toutes':
                e = int(r['evaluables'])
                x5 = sum(int(r[c]) for c in ('0.05<=x<0.10', '0.10<=x<0.25', 'x>=0.25'))
                mel.append({'config': lab, 'prise': r['prise'], 'type': r['type'], 'rangees_admises': r['rangees_admises'],
                            'melees': r['melees'], 'mal_attribuees': r['mal_attribuees'],
                            'part_x_005_pc': round(100 * x5 / e, 3) if e else '', 'ber_dur': r['ber_dur']})
for nom, rows in (('prises.csv', prises), ('types.csv', types_rows), ('etats_en_baisse.csv', baisse),
                  ('garde.csv', garde), ('melange.csv', mel)):
    ecrire(nom, rows)
verdict = 'CANDIDATE pour la séance' if not echecs else 'NON candidate'
open(os.path.join(OUT, 'critere.txt'), 'w').write(
    f"Critère écrit d'avance : GC-E5 reconstruit au seuil du produit ET, pour chaque prise de près\n"
    f"({', '.join(PRES)}) et chaque type, blocs perdus (forme (ii) gardée) - blocs perdus (sans) <= bruit de\n"
    f"répétition du type.\nVerdict : {verdict}\n" + ''.join(f'  échec : {e}\n' for e in echecs))
