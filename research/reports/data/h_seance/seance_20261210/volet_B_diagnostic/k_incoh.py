#!/usr/bin/env python3
"""Séance H, volet B, point 4 (DIAGNOSTIC, hors critère) : états « incohérents » d'un rejeu ff1-run.
Usage : python3 -I k_incoh.py <sortie.csv> <étiquette>=<dossier run> [...]
Pour chaque rejeu (dossier contenant verdict.json, states.csv, observations.csv) : une ligne par état
incohérent (type, rang, image, observations, cellules observées sur cellules, erreur dure, pilotes lus et
faux, rangées propres de l'observation, blocs affichés et décodés par le produit, CRC faux) et une ligne
« contexte » par type : erreur dure médiane des états COHÉRENTS du type (lisibilité du type), états du
type sans pilote lu et de 1 000 cellules au moins (candidats à la règle), blocs décodés des incohérents.
Règle du rejeu (ff1run.rs) : incohérent si cellules observées >= 1 000, erreur dure > 0,30 et (aucun
pilote lu ou erreur > erreur des pilotes + 0,20)."""
import csv, json, os, statistics, sys

OUT = sys.argv[1]
rows = []
for arg in sys.argv[2:]:
    lab, d = arg.split('=', 1)
    vj = os.path.join(d, 'verdict.json')
    if not os.path.isfile(vj):
        rows.append({'rejeu': lab, 'ligne': 'NOT RUN'})
        continue
    v = json.load(open(vj, encoding='utf-8'))
    S = list(csv.DictReader(open(os.path.join(d, 'states.csv'), encoding='utf-8')))
    O = {}
    for r in csv.DictReader(open(os.path.join(d, 'observations.csv'), encoding='utf-8')):
        O.setdefault(r['compteur'], []).append(r)
    inc = {str(c) for c in v.get('incoherent_counters', [])}
    rows.append({'rejeu': lab, 'ligne': 'verdict', 'code': v.get('exit_code'), 'etats': len(S),
                 'incoherents': v.get('states_incoherent'), 'liste_tronquee': len(inc) < (v.get('states_incoherent') or 0)})
    for r in S:
        if r['coherent'] != '0':
            continue
        ob = O.get(r['compteur'], [])
        rows.append({'rejeu': lab, 'ligne': 'etat', 'compteur': r['compteur'], 'type': r['type'], 'rang': r['rang'],
                     'image': ';'.join(o['image'] for o in ob), 'observations': r['observations'],
                     'cellules_observees': r['cellules_observees'], 'cellules': r['cellules'], 'ber_dur': r['ber_dur'],
                     'pilotes_lus': r['pilotes_observes'], 'pilotes_faux': r['pilotes_erreurs'],
                     'rangees_propres_obs': ';'.join(o['rangees_propres'] for o in ob),
                     'identite_douteuse': ';'.join(o['identite_douteuse'] for o in ob),
                     'produit_blocs': r['produit_blocs'], 'produit_decodes': r['produit_decodes'],
                     'produit_crc_faux': r['produit_crc_faux']})
    for t in sorted({r['type'] for r in S}):
        St = [r for r in S if r['type'] == t]
        coh = [float(r['ber_dur']) for r in St if r['coherent'] == '1' and r['ber_dur'] not in ('', 'NaN')]
        cand = [r for r in St if r['pilotes_observes'] == '0' and int(r['cellules_observees']) >= 1000]
        ic = [r for r in St if r['coherent'] == '0']
        rows.append({'rejeu': lab, 'ligne': 'contexte', 'type': t, 'etats': len(St),
                     'ber_mediane_coherents': round(statistics.median(coh), 4) if coh else '',
                     'sans_pilote_1000_cellules': len(cand), 'incoherents': len(ic),
                     'incoherents_produit_decodes': sum(int(r['produit_decodes']) for r in ic),
                     'incoherents_crc_faux': sum(int(r['produit_crc_faux']) for r in ic)})
keys = []
for r in rows:
    keys += [k for k in r if k not in keys]
with open(OUT, 'w', newline='', encoding='utf-8') as f:
    w = csv.DictWriter(f, keys)
    w.writeheader()
    w.writerows(rows)
