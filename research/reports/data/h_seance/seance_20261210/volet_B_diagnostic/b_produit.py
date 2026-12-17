#!/usr/bin/env python3
"""Séance H, volet B : grandeurs du PRODUIT (verdict rendu sur le PC, binaire de H, --neighbor-eq,
rapports dec_eq) et règle d'exclusion par l'échelle (volet_B.exclusions), en lecture seule.
Usage : python -I b_produit.py <dossier de séance> <sortie.csv>
Échelle médiane éq. 4K = médiane de la colonne echelle de images.csv (images verrouillées) x 3840 / largeur
de capture (1280 ou 640) ; fenêtres : [0,44 ; 0,52] (E5), [0,88 ; 1,04] (E5p) ; contrôle de prise
(check.json) OK et même émission exigés."""
import csv, json, os, statistics, sys

S, OUT = sys.argv[1], sys.argv[2]
rows = []
for p, w, lo, hi in (('HB-E5-1', 1280, 0.44, 0.52), ('HB-E5p-1', 640, 0.88, 1.04), ('HB-E5p-2', 640, 0.88, 1.04),
                     ('HB-E5-2', 1280, 0.44, 0.52)):
    rap = os.path.join(S, 'decodages', p, 'dec_eq', 'rapport')
    j = json.load(open(os.path.join(rap, 'summary.json'), encoding='utf-8'))
    im = list(csv.DictReader(open(os.path.join(rap, 'images.csv'), encoding='utf-8')))
    e = [float(r['echelle']) for r in im if r['echelle'] not in ('', 'NaN') and r['verrouillee'] == '1']
    rp = [float(r['rangees_propres']) for r in im if r['rangees_propres'] not in ('', 'NaN')]
    t = {r['type']: r for r in csv.DictReader(open(os.path.join(rap, 'types.csv'), encoding='utf-8'))}['c8:0']
    crc = sum(int(r['crc_faux']) for r in csv.DictReader(open(os.path.join(rap, 'codes.csv'), encoding='utf-8')))
    ck = json.load(open(os.path.join(S, p, 'check.json'), encoding='utf-8'))
    ech = statistics.median(e) * 3840 / w
    rows.append({'prise': p, 'statut': j.get('status'), 'chunks': f"{j.get('chunks_verified')}/{j.get('chunk_count')}",
                 's_complet': j.get('seconds_useful_to_complete'),
                 'c8_affiches': t['blocs_affiches'], 'c8_perdus': int(t['blocs_affiches']) - int(t['blocs_decodes']),
                 'c8_blocs_4m': t['blocs_4_marqueurs'], 'c8_perdus_4m': t['perdus_4_marqueurs'],
                 'rangees_propres': round(sum(rp) / len(rp), 4), 'crc_faux': crc, 'echelle_eq4K': round(ech, 4),
                 'controle': ck['verdict'], 'emission': ck['facts'].get('emission'),
                 'retenue': 'oui' if lo <= ech <= hi and ck['verdict'] == 'OK' else 'non'})
with open(OUT, 'w', newline='', encoding='utf-8') as f:
    wr = csv.DictWriter(f, list(rows[0].keys()))
    wr.writeheader()
    wr.writerows(rows)
