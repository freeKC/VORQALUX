#!/usr/bin/env python3
"""Étude de pureté (DIAGNOSTIC) : résumé des décodages du balayage de seuil.

Entrée : <purete>/runs/<seuil>/<prise>/ (rapport fast-decode, time.txt, sha_*.txt).
Sorties (dans le dossier donné) : prises.csv (une ligne par prise et seuil), types.csv (une ligne par
prise, seuil et type ; pour les prises sans types.csv : par code), codes.csv (par code, CRC faux),
controle.txt (empreintes des rapports « ref » contre la MESURE de la séance G quand elle existe),
phase.csv (rangées propres moyennes selon la phase temporelle de l'image, gain par rapport à « ref »).
Image « à cheval » : phase de l'horodatage dans l'état affiché (ajustement linéaire du compteur du
bandeau haut, même méthode que A7 de l'enquête double distance) dans la fenêtre de deux dixièmes de
phase contigus où le décodage de référence a le moins de rangées propres (fenêtre fixée par prise sur
« ref » ; en séance G, A7 la trouvait à 0,4-0,6).
"""
import csv, hashlib, json, math, os, sys
import numpy as np

P, OUT = sys.argv[1], sys.argv[2]
REF_G = os.path.join(os.path.dirname(P), 'hors_bruts/seanceG-20261206/analyse')
RUNS = os.path.join(P, 'runs')
SEUILS = ['ref', '0.90', '0.85', '0.80', '0.70']
ORDRE = ['GC-E1', 'GC-E2', 'GC-E3', 'GC-E4', 'GC-E5', 'GC-E5p', 'GA-E1', 'GA-E3',
         'F-r1', 'F-r2', 'F-r3', 'F-r4', 'F-r6', 'F-t3', 'F-z3', 'F-z3b']


def sha(path):
    try:
        return hashlib.sha256(open(path, 'rb').read()).hexdigest()
    except OSError:
        return ''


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
    keep = np.ones(len(ok), bool)
    for _ in range(3):
        coef, *_ = np.linalg.lstsq(A, c, rcond=None)
        keep = np.abs(c - A @ coef) < 1.5
        A, c = A[keep], c[keep]
    a, b = coef
    return (a + b * (t - t[0])) % 1.0


prises, types_rows, codes_rows, phase_rows, ctl = [], [], [], [], []
images_ref, fen = {}, {}
for n in ORDRE:
    for s in SEUILS:
        d = os.path.join(RUNS, s, n)
        rap = os.path.join(d, 'dec', 'rapport')
        if not os.path.isfile(os.path.join(rap, 'summary.json')):
            prises.append({'prise': n, 'seuil': s, 'statut': 'NOT RUN'})
            continue
        j = json.load(open(os.path.join(rap, 'summary.json')))
        ing = j.get('ingest', {})
        refus = sum(v for k, v in ing.items() if k.startswith('refused_') and isinstance(v, (int, float)))
        C = list(csv.DictReader(open(os.path.join(rap, 'codes.csv'))))
        for r in C:
            codes_rows.append({'prise': n, 'seuil': s, **r})
        R = list(csv.DictReader(open(os.path.join(rap, 'images.csv'))))
        rp = np.array([fl(r['rangees_propres']) for r in R])
        ph = phases(R)
        tm = open(os.path.join(d, 'time.txt')).read().strip().splitlines()[-1].split('_s_')[0]
        fich = open(os.path.join(d, 'sha_fichier.txt')).read().strip() if os.path.exists(os.path.join(d, 'sha_fichier.txt')) else ''
        row = {
            'prise': n, 'seuil': s, 'statut': j.get('status'),
            'chunks': f"{j.get('chunks_verified')}/{j.get('chunk_count')}",
            'fichier_sha_attendu': 'oui' if fich and fich == j.get('sha256_expected') else ('non' if fich else 'aucun fichier'),
            'images': j.get('frames'), 'etats_decodes': j.get('states_decoded'),
            'blocs_affiches': j.get('blocks_shown'), 'blocs_decodes': j.get('blocks_decoded'),
            'pertes_pct': round(100 * (1 - j['blocks_decoded'] / j['blocks_shown']), 4) if j.get('blocks_shown') else '',
            'crc_faux': sum(int(r['crc_faux']) for r in C),
            'non_convergents': sum(int(r['non_convergents']) for r in C),
            'refus_ingestion': refus, 'manifestes_refuses': ing.get('manifests_rejected'),
            'symboles_doublons': ing.get('symbols_duplicate'),
            'rangees_propres_moy': round(float(np.nanmean(rp)), 4),
            's_jusqu_a_complet': j.get('seconds_useful_to_complete'),
            'debit_utile_kio_s': round(j['useful_kio_s'], 2) if j.get('useful_kio_s') else '',
            'duree_decodage_s': tm,
        }
        prises.append(row)
        tp = os.path.join(rap, 'types.csv')
        if os.path.isfile(tp):
            for r in csv.DictReader(open(tp)):
                types_rows.append({'prise': n, 'seuil': s, 'type': r['type'], 'code': r['code'],
                                   'etats_affiches': r['etats_affiches'], 'etats_observes': r['etats_observes'],
                                   'etats_decodes': r['etats_decodes'], 'blocs_affiches': r['blocs_affiches'],
                                   'blocs_decodes': r['blocs_decodes'],
                                   'blocs_perdus': int(r['blocs_affiches']) - int(r['blocs_decodes']),
                                   'pertes_pct': r['pertes_pct']})
        # phase et gain de rangées propres
        if s == 'ref':
            images_ref[n] = {r['index']: fl(r['rangees_propres']) for r in R}
        if ph is not None:
            if s == 'ref':
                # fenêtre « à cheval » : les deux dixièmes de phase contigus (circulairement) où les
                # rangées propres du décodage de référence sont les plus basses ; elle dépend de la
                # prise (décalage entre lecture du bandeau haut et changement d'état), pas du seuil.
                dec = np.floor(ph * 10).astype(int) % 10
                m = np.array([np.nanmean(rp[dec == k]) if (dec == k).any() else np.inf for k in range(10)])
                m2 = [m[k] + m[(k + 1) % 10] if np.isfinite(m[k]) and np.isfinite(m[(k + 1) % 10])
                      else (m[k] if np.isfinite(m[k]) else np.inf) for k in range(10)]
                fen[n] = int(np.argmin(m2))
            k0 = fen.get(n, 4)
            dec = np.floor(ph * 10).astype(int) % 10
            ch = (dec == k0) | (dec == (k0 + 1) % 10)
            g = np.array([fl(r['rangees_propres']) - images_ref.get(n, {}).get(r['index'], math.nan) for r in R])
            gs = np.nansum(g)
            phase_rows.append({
                'prise': n, 'seuil': s, 'fenetre_phase': f'{k0 / 10:.1f}-{(k0 + 2) / 10:.1f}',
                'images_a_cheval': int(ch.sum()), 'images_hors': int((~ch).sum()),
                'rp_a_cheval': round(float(np.nanmean(rp[ch])), 4), 'rp_hors': round(float(np.nanmean(rp[~ch])), 4),
                'gain_total_images_x_frac': round(float(gs), 2),
                'part_du_gain_a_cheval': round(float(np.nansum(g[ch]) / gs), 4) if s != 'ref' and gs > 0 else '',
            })
        if s == 'ref':
            ref_dir = None
            for e in os.listdir(REF_G) if os.path.isdir(REF_G) else []:
                q = os.path.join(REF_G, e, 'rx', n, 'dec_eq', 'rapport')
                if os.path.isdir(q):
                    ref_dir = q
            for f in ('codes.csv', 'types.csv', 'progression.csv'):
                a = sha(os.path.join(rap, f))
                b = sha(os.path.join(ref_dir, f)) if ref_dir else ''
                ctl.append(f"{n} {f} {a[:16]} " + (f"MESURE {b[:16]} {'IDENTIQUE' if a == b else 'DIFFERENT'}" if b else 'pas de MESURE sur la machine de calcul'))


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


# États en baisse : état par état (clé époque + compteur, etats.csv du rapport), blocs décodés à 0,95
# qui ne le sont plus au seuil s, et l'inverse ; par prise, seuil et type.
baisse = []
for n in ORDRE:
    def etats(s):
        q = os.path.join(RUNS, s, n, 'dec', 'rapport', 'etats.csv')
        if not os.path.isfile(q):
            return None
        d = {}
        for r in csv.DictReader(open(q)):
            k = (r['epoque'], r['compteur'])
            assert k not in d, (n, s, k)
            d[k] = (r.get('type', ''), int(r['decodes']), int(r['blocs']))
        return d
    E0 = etats('ref')
    if E0 is None:
        continue
    for s in SEUILS[1:]:
        E = etats(s)
        if E is None:
            continue
        acc = {}
        for k in set(E0) | set(E):
            t0, d0, _ = E0.get(k, ('', 0, 0))
            t1, d1, _ = E.get(k, ('', 0, 0))
            t = t0 or t1
            a = acc.setdefault(t, {'etats_en_baisse': 0, 'blocs_perdus_localement': 0,
                                   'etats_en_hausse': 0, 'blocs_gagnes': 0,
                                   'etats_seulement_ref': 0, 'etats_seulement_seuil': 0})
            if k not in E:
                a['etats_seulement_ref'] += 1
            if k not in E0:
                a['etats_seulement_seuil'] += 1
            if d1 < d0:
                a['etats_en_baisse'] += 1
                a['blocs_perdus_localement'] += d0 - d1
            elif d1 > d0:
                a['etats_en_hausse'] += 1
                a['blocs_gagnes'] += d1 - d0
        for t in sorted(acc):
            baisse.append({'prise': n, 'seuil': s, 'type': t, **acc[t],
                           'solde': acc[t]['blocs_gagnes'] - acc[t]['blocs_perdus_localement']})

os.makedirs(OUT, exist_ok=True)
ecrire('etats_en_baisse.csv', baisse)
ecrire('prises.csv', prises)
ecrire('types.csv', types_rows)
ecrire('codes.csv', codes_rows)
ecrire('phase.csv', phase_rows)
open(os.path.join(OUT, 'controle.txt'), 'w').write('\n'.join(ctl) + '\n')
