"""Identité des états décodés en TEMPS RÉEL (lot L8b) : pour chaque essai tenu (aucun état perdu,
aucune image retirée ni refusée, aucune observation sautée, aucun LDPC plafonné), compare
etats.csv (colonnes hors durées et hors image de clôture) à celui du premier essai tenu de
référence (binaire d'avant, mêmes fils de front). Rend aussi la comparaison au décodage HORS
LIGNE (blocs décodés par état ; les itérations diffèrent : suivi des marqueurs et recalage amorti
N = 2 en temps réel, détection complète et N = 1 hors ligne).

Usage : identite_rt.py RESULTATS_CSV DOSSIER_RUNS ETATS_HORS_LIGNE
"""
import csv
import os
import sys

res, runs, off = sys.argv[1:4]
T = {"etalonnage_ms", "desentrelacement_ms", "ldpc_ms", "attente_etalonnage_ms",
     "attente_ldpc_ms", "retard_ms", "ingestion_ms", "image_cloture"}
rows = list(csv.DictReader(open(res, encoding="utf-8")))


def clean(r):
    return (r["temps_reel_tenu"] == "True" and r["images_retirees"] == "0"
            and r["images_refusees"] == "0" and r["observations_sautees"] == "0"
            and r["ldpc_plafonne"] == "0" and r["logonui"] == "0")


def load(lab):
    return list(csv.DictReader(open(os.path.join(runs, lab, "rapport", "etats.csv"),
                                    encoding="utf-8")))


O = list(csv.DictReader(open(off, encoding="utf-8")))
refs = {}
n_same = n_diff = 0
for r in rows:
    if not clean(r):
        continue
    key = r["fils_front"]
    E = load(r["essai"])
    if r["binaire"] == "bin_avant" and key not in refs:
        refs[key] = (r["essai"], E)
    ref = refs.get(key)
    if ref is None:
        continue
    cols = [k for k in E[0] if k not in T]
    diff = sorted({k for a, b in zip(E, ref[1]) for k in cols if a[k] != b[k]})
    same = len(E) == len(ref[1]) and not diff
    n_same += same
    n_diff += not same
    dec_off = sum(a["decodes"] == o["decodes"] and a["compteur"] == o["compteur"]
                  for a, o in zip(E, O))
    print(f"{r['essai']} ({r['binaire']}, {r['options'] or 'non épinglé'}) contre {ref[0]} : "
          f"{len(E)} états, {'identiques' if same else 'DIFFÉRENTS ' + str(diff)} ; "
          f"décodés égaux au hors ligne : {dec_off} / {len(O)}")
print(f"\nessais tenus sans aucune dégradation comparés : {n_same + n_diff} ; identiques à la "
      f"référence : {n_same} ; différents : {n_diff}")
