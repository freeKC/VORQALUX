#!/usr/bin/env python3
"""REC-G-22, contrôle B2 (DIAGNOSTIC) : moyenne NORMALISÉE par le poids de pureté (somme w y / somme w,
effectif = observations de poids non nul, pilotes non pondérés), contre les seuils 0,95 et 0,70.

Usage : python3 -I n_resume.py <travail> <sortie>
« sans_095 » = <travail>/purete/runs/ref ; « sans_070 » = <travail>/purete/runs/0.70 ; « norme » =
<travail>/norme/runs/norme (VQ_DIAG_POIDS_NORM, rangées admises dès 0,70) ; « sans » =
<travail>/norme/runs/sans (même binaire, aucune variable) ; « poids » = <travail>/poids/runs/poids
(première réalisation, pour information). Bruit : <travail>/echelle/resume/bruit.csv (contrôle B1).

CRITÈRE ÉCRIT APRÈS LE CONTRÔLE B1 ET AVANT TOUT DÉCODAGE DE B2, RELATIF AU BRUIT B1 :
bruit(prise, type) = (états en baisse, blocs perdus localement) maximaux contre la référence 0,95 sur
les facteurs d'échelle des LLR 0,99 et 1,01 (variation « 1 % » de bruit.csv) ; 0 si non mesuré.
(1) Pertes locales : sur GC-E3 et GA-E3, pour chaque type, états en baisse (norme contre sans_095)
    <= bruit états ET blocs perdus localement <= bruit blocs.
(1b) Pas de recul global : sur GC-E3 et GA-E3, pour chaque type, blocs perdus (norme) <= blocs perdus
    (sans_095) + bruit blocs.
(2) Apport sur GC-E5 gardé : PASS, fichier au SHA-256 attendu, blocs c8:0 perdus <= ceux de sans_070.
(3) Aucune charge fausse dans les rejeux ff1-run faits ; un rejeu absent est déclaré NOT RUN.
Verdict : « NON », avec ce qui échoue, si l'un des points échoue ; sinon « NON ÉTABLI » si un décodage
de GC-E3, GA-E3 ou GC-E5 manque ; sinon « REMPLI » sur tout ce qui a tourné (rejeux absents listés). Le seuil 0,70 seul remplit déjà (1) et (1b) au vu de B1 : le critère ne dit donc pas
si la pondération APPORTE quelque chose au-delà du seuil 0,70. Règle de lecture écrite d'avance pour
cela (hors critère) : bruit global(prise, type) = max |solde| (blocs gagnés - perdus contre la
référence) sur 0,99 et 1,01 (comparaisons.csv de B1) ; d = blocs perdus (sans_070) - blocs perdus
(norme) : « meilleure que 0,70 » si d > bruit global, « pire » si d < -bruit global, sinon
« équivalente à 0,70 dans le bruit ».
Sorties : prises.csv, types.csv, etats_en_baisse.csv, ff1_verdicts.csv, identite.txt, critere.txt.
"""
import csv, hashlib, json, os, sys

W, OUT = sys.argv[1], sys.argv[2]
PRISES = ['GC-E3', 'GC-E5', 'GA-E3', 'GC-E5p']
CONF = {'sans_095': 'purete/runs/ref', 'sans_070': 'purete/runs/0.70', 'norme': 'norme/runs/norme',
        'poids': 'poids/runs/poids'}
os.makedirs(OUT, exist_ok=True)
BRUIT = {}
for r in csv.DictReader(open(os.path.join(W, 'echelle/resume/bruit.csv'))):
    if r['variation'] == '1 %':
        BRUIT[(r['prise'], r['type'])] = (int(r['etats_en_baisse_max']), int(r['blocs_perdus_max']))
GLOBAL = {}
for r in csv.DictReader(open(os.path.join(W, 'echelle/resume/comparaisons.csv'))):
    if r['config'] in ('0.99', '1.01') and r.get('solde', '') != '':
        k = (r['prise'], r['type'])
        GLOBAL[k] = max(GLOBAL.get(k, 0), abs(int(r['solde'])))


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


def compare(E0, E1):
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
    return acc


prises, types_rows, baisse, verd, ident, echecs, notrun = [], [], [], [], [], [], []
for p in PRISES:
    R = {c: lire(os.path.join(W, rel, p)) for c, rel in CONF.items()}
    for c, x in R.items():
        if x is None:
            prises.append({'prise': p, 'config': c, 'statut': 'NOT RUN'})
            continue
        prises.append({'prise': p, 'config': c, 'statut': x['statut'], 'chunks': x['chunks'], 'fichier': x['fichier'],
                       'rangees_propres': round(x['rp'], 4), 'crc_faux': x['crc'], 's_complet': x['s']})
    if R['norme'] is None or R['sans_095'] is None:
        notrun.append(f'{p} : décodage normalisé NOT RUN')
        continue
    for t in sorted(R['sans_095']['types']):
        b = BRUIT.get((p, t), (0, 0))
        gb = GLOBAL.get((p, t), 0)
        lecture = ''
        if R['sans_070'] is not None:
            d = R['sans_070']['types'].get(t, (0, 0))[1] - R['norme']['types'].get(t, (0, 0))[1]
            lecture = 'meilleure que 0,70' if d > gb else ('pire que 0,70' if d < -gb else 'équivalente à 0,70 dans le bruit')
        types_rows.append({'prise': p, 'type': t, 'blocs_affiches': R['sans_095']['types'][t][0],
                           **{f'perdus_{c}': (R[c]['types'].get(t, (0, ''))[1] if R[c] else 'NOT RUN') for c in CONF},
                           'bruit_etats': b[0], 'bruit_blocs': b[1], 'bruit_global': gb, 'lecture_contre_070': lecture})
        if p in ('GC-E3', 'GA-E3'):
            l0, ln = R['sans_095']['types'][t][1], R['norme']['types'].get(t, (0, 0))[1]
            if ln > l0 + b[1]:
                echecs.append(f'(1b) {p} {t} : {ln} blocs perdus contre {l0} au seuil 0,95 (bruit {b[1]})')
    for refc in ('sans_095', 'sans_070', 'poids'):
        if R[refc] is None:
            continue
        acc = compare(R[refc]['etats'], R['norme']['etats'])
        for t, a in sorted(acc.items()):
            b = BRUIT.get((p, t), (0, 0))
            baisse.append({'prise': p, 'contre': refc, 'type': t, 'etats_en_baisse': a[0], 'blocs_perdus_localement': a[1],
                           'etats_en_hausse': a[2], 'blocs_gagnes': a[3], 'solde': a[3] - a[1],
                           'bruit_etats': b[0], 'bruit_blocs': b[1],
                           'dans_le_bruit': 'oui' if a[0] <= b[0] and a[1] <= b[1] else 'non'})
            if refc == 'sans_095' and p in ('GC-E3', 'GA-E3') and (a[0] > b[0] or a[1] > b[1]):
                echecs.append(f'(1) {p} {t} : {a[0]} états en baisse ({a[1]} blocs) contre le seuil 0,95, bruit {b[0]} ({b[1]})')
    vj = os.path.join(W, 'norme/ff1', p, 'run/verdict.json')
    if os.path.isfile(vj):
        v = json.load(open(vj))
        a = v['agreement']
        verd.append({'prise': p, 'code': v['exit_code'], 'fast_decode_identiques': v['fast_decode']['identical'],
                     'compares': v['fast_decode']['compared'], 'charges_fausses': a['product_wrong_payload'],
                     'blocs_reel_desaccord': a['real_block_diff'], 'blocs_coset_desaccord': a.get('coset_block_diff', ''),
                     'etats_incoherents': v['states_incoherent']})
        if a['product_wrong_payload'] > 0:
            echecs.append(f'(3) {p} : {a["product_wrong_payload"]} charges fausses')
    else:
        notrun.append(f'{p} : rejeu ff1-run NOT RUN')
g, s7 = lire(os.path.join(W, 'norme/runs/norme/GC-E5')), lire(os.path.join(W, 'purete/runs/0.70/GC-E5'))
if g and s7:
    l, l7 = g['types'].get('c8:0', (0, 0))[1], s7['types'].get('c8:0', (0, 0))[1]
    if not (g['statut'] == 'PASS' and g['fichier'] == 'oui') or l > l7:
        echecs.append(f"(2) GC-E5 : apport perdu ({g['statut']}, c8:0 {l} perdus contre {l7} au seuil 0,70)")
a, b = lire(os.path.join(W, 'norme/runs/sans/GC-E3')), lire(os.path.join(W, 'purete/runs/ref/GC-E3'))
if a and b:
    for f in ('codes.csv', 'types.csv', 'progression.csv'):
        x, y = sha(os.path.join(a['rap'], f)), sha(os.path.join(b['rap'], f))
        ident.append(f"GC-E3 sans variable {f} {x[:16]} référence {y[:16]} {'IDENTIQUE' if x == y else 'DIFFERENT'}")
else:
    ident.append('GC-E3 sans variable : NOT RUN')
for nom, rows in (('prises.csv', prises), ('types.csv', types_rows), ('etats_en_baisse.csv', baisse), ('ff1_verdicts.csv', verd)):
    ecrire(nom, rows)
open(os.path.join(OUT, 'identite.txt'), 'w').write('\n'.join(ident) + '\n')
open(os.path.join(OUT, 'critere.txt'), 'w').write(
    'Critère écrit après B1 et avant les décodages de B2 (docstring de n_resume.py), relatif au bruit B1.\nVerdict : '
    + ('NON (critère non rempli)\n' if echecs else
       ('NON ÉTABLI (décodage requis NOT RUN)\n' if any(n.split(' :')[0] in ('GC-E3', 'GA-E3', 'GC-E5') and 'décodage' in n
                                                        for n in notrun)
        else 'REMPLI sur tout ce qui a tourné\n'))
    + ''.join(f'  échec : {e}\n' for e in echecs) + ''.join(f'  {n}\n' for n in notrun))
