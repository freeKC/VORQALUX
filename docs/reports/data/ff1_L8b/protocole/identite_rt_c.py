"""Identité des états décodés en TEMPS RÉEL, campagne de correction du lot L8b : pour chaque
essai tenu SANS AUCUNE dégradation (aucun état perdu, aucune image retirée ni refusée, aucune
observation sautée, aucun LDPC plafonné, session déverrouillée), compare etats.csv (colonnes hors
durées et hors image de clôture) à une référence du binaire d'AVANT au même nombre de fronts :
le premier essai propre `avant3` de la campagne pour 3 fronts, et pour 2 fronts l'essai
`m_avant2_x1_01` de la campagne d'origine (binaire d'avant, propre).

Usage : identite_rt_c.py RESULTATS_CSV DOSSIER_RUNS REF_2_FRONTS_ETATS_CSV
"""
import csv
import os
import sys

sys.stdout.reconfigure(newline=chr(10))
res, runs, ref2 = sys.argv[1:4]
T = {"etalonnage_ms", "desentrelacement_ms", "ldpc_ms", "attente_etalonnage_ms",
     "attente_ldpc_ms", "retard_ms", "ingestion_ms", "image_cloture"}
rows = list(csv.DictReader(open(res, encoding="utf-8")))


def clean(r):
    return (r["temps_reel_tenu"] == "True" and r["images_retirees"] == "0"
            and r["images_refusees"] == "0" and r["observations_sautees"] == "0"
            and r["ldpc_plafonne"] == "0" and r["logonui"] == "0" and r["statut"] == "PASS")


def load(p):
    return list(csv.DictReader(open(p, encoding="utf-8")))


refs = {"2": ("m_avant2_x1_01 (campagne d'origine)", load(ref2))}
n_same = n_diff = 0
by = {}
for r in rows:
    if not clean(r):
        continue
    E = load(os.path.join(runs, r["essai"], "rapport", "etats.csv"))
    key = r["fils_front"]
    if "bin_avant" in r["binaire"] and key not in refs:
        refs[key] = (r["essai"], E)
    ref = refs.get(key)
    if ref is None:
        continue
    cols = [k for k in E[0] if k not in T]
    diff = sorted({k for a, b in zip(E, ref[1]) for k in cols if a[k] != b[k]})
    same = len(E) == len(ref[1]) and not diff
    n_same += same
    n_diff += not same
    cfg = r["essai"].split("_")[1]
    by.setdefault(cfg, [0, 0])[0 if same else 1] += 1
    print(f"{r['essai']} ({r['binaire']} {r['sha_binaire']}, {r['options'] or 'non épinglé'}) "
          f"contre {ref[0]} : {len(E)} états, {'identiques' if same else 'DIFFÉRENTS ' + str(diff)}")
print("\npar réglage (identiques, différents) : "
      + " ; ".join(f"{k} {v[0]}/{v[1]}" for k, v in sorted(by.items())))
print(f"essais propres comparés : {n_same + n_diff} ; identiques à la référence du binaire "
      f"d'avant : {n_same} ; différents : {n_diff}")
