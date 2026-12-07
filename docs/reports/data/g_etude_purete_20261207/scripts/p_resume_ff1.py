#!/usr/bin/env python3
"""Étude de pureté, étape 3 (DIAGNOSTIC) : résumé des rejeux ff1-run --neighbor-eq par seuil.
Entrée : <purete>/ff1run/<seuil>/<prise>/run/ (verdict.json, types_rejeu.csv).
Sorties : ff1run_verdicts.csv (accord produit / rejeu, identité des observations, erreur dure) et
ff1run_types.csv (GMI et blocs par type)."""
import csv, json, os, sys

P, OUT = sys.argv[1], sys.argv[2]
V, T = [], []
for s in ['ref', '0.80', '0.70']:
    for n in ['GC-E1', 'GC-E3', 'F-r3']:
        d = os.path.join(P, 'ff1run', s, n, 'run')
        if not os.path.isfile(os.path.join(d, 'verdict.json')):
            V.append({'prise': n, 'seuil': s, 'code_retour': 'NOT RUN'})
            continue
        j = json.load(open(os.path.join(d, 'verdict.json')))
        a = j.get('agreement', {})
        V.append({'prise': n, 'seuil': s, 'code_retour': j.get('exit_code'),
                  'etats_evalues': j.get('states_evaluated'), 'etats_incoherents': j.get('states_incoherent'),
                  'etats_type_faux': j.get('states_type_mismatch'), 'etats_etrangers': j.get('states_foreign'),
                  'observations': j.get('obs_total'), 'obs_plus_proches_voisin': j.get('obs_closer_to_neighbour'),
                  'obs_identite_douteuse': j.get('obs_doubtful_identity'),
                  'etats_desaccord': a.get('states_disagree'), 'charges_fausses_produit': a.get('product_wrong_payload'),
                  'blocs_diff_coset': a.get('coset_block_diff'), 'blocs_diff_reel': a.get('real_block_diff'),
                  'etalonnages_diff': a.get('calib_diff'),
                  'erreur_dure': round(j['ber_hard'], 6) if j.get('ber_hard') is not None else '',
                  'erreur_pilotes': round(j['ber_pilots'], 6) if j.get('ber_pilots') is not None else '',
                  'mi_etat_bits': round(j['mi_state_bits'], 6) if j.get('mi_state_bits') is not None else ''})
        for r in csv.DictReader(open(os.path.join(d, 'types_rejeu.csv'))):
            T.append({'prise': n, 'seuil': s, **{k: r[k] for k in (
                'type', 'etats_evalues', 'blocs_affiches', 'produit_decodes', 'reel_corrects', 'coset_corrects',
                'gmi_bits', 'gmi_sans_egaliseur_bits', 'gmi_cellules_codees_bits', 'cellules_gmi')}})


def ecrire(nom, rows):
    keys = []
    for r in rows:
        keys += [k for k in r if k not in keys]
    with open(os.path.join(OUT, nom), 'w', newline='') as f:
        w = csv.DictWriter(f, keys)
        w.writeheader()
        w.writerows(rows)


os.makedirs(OUT, exist_ok=True)
ecrire('ff1run_verdicts.csv', V)
ecrire('ff1run_types.csv', T)
