#!/usr/bin/env python3
"""Analyse des traces de l'enquête « rejeu en coset » (DIAGNOSTIC, binaire hors gel).

Usage : python3 -I analyser_trace.py <sortie ff1-run> <dossier trace> <étiquette> [sortie.json]

Entrées : <sortie>/produit_rejeu.csv (type de chaque état, décomptes du produit) et
<trace>/blocs_trace.csv, <trace>/trajectoires.csv (écrits par le binaire de diagnostic).
Contrôles (tous attendus vrais) :
  - miroir exact : a posteriori du coset = ± a posteriori réels, à chaque itération, chaque bit ;
  - syndrome du coset prédit exactement depuis le réel par la règle miroir ;
  - issue réelle prédite par la trace (premier syndrome nul) = issue de la chaîne BlockCodec ;
  - issue coset prédite = issue du rejeu en coset de l'outil ;
  - blocs en désaccord de la trace = blocs « produit_seulement » / « coset_seulement » du fichier.
Puis : trajectoire de chaque bloc en désaccord, sens du désaccord, égalités à l'arrêt réel,
taux par classe de pertes de l'état.
"""
import csv
import json
import sys
from collections import Counter, defaultdict

out_dir, tr_dir, label = sys.argv[1], sys.argv[2], sys.argv[3]
dest = sys.argv[4] if len(sys.argv) > 4 else None

states = {}
with open(f"{out_dir}/produit_rejeu.csv", newline="", encoding="utf-8") as f:
    for r in csv.DictReader(f):
        states[int(r["compteur"])] = r

rows = []
with open(f"{tr_dir}/blocs_trace.csv", newline="", encoding="utf-8") as f:
    for r in csv.DictReader(f):
        for k in r:
            if k != "chaine_issue":
                r[k] = int(r[k])
        rows.append(r)

traj = defaultdict(list)
with open(f"{tr_dir}/trajectoires.csv", newline="", encoding="utf-8") as f:
    for r in csv.DictReader(f):
        r = {k: int(v) for k, v in r.items()}
        traj[(r["compteur"], r["bloc"])].append(r)

MAXIT = 50
res = {"etiquette": label, "blocs_traces": len(rows)}
chk = Counter()
by_type = defaultdict(Counter)
disagree = []
for r in rows:
    st = states.get(r["compteur"])
    typ = st["type"] if st else "?"
    r["type"] = typ
    t = by_type[typ]
    t["blocs"] += 1
    chk["miroir_ecarts_total"] += r["miroir_ecarts"]
    chk["pred_ecarts_total"] += r["pred_ecarts"]
    real_conv = r["chaine_issue"] in ("Ok", "Wrong", "Crc")
    chk["issue_reelle_ok"] += (r["t_reel"] >= 0) == real_conv and (
        r["chaine_iter"] == (r["t_reel"] if r["t_reel"] >= 0 else MAXIT)
    )
    cos_conv = r["t_coset"] >= 0
    chk["issue_coset_ok"] += (cos_conv == (r["coset_ok"] == 1 or r["coset_faux"] == 1)) and (
        r["coset_iter"] == (r["t_coset"] if cos_conv else MAXIT)
    )
    if r["chaine_issue"] == "Ok":
        t["reel_ok"] += 1
        if r["zeros_c1_t"] > 0:
            t["reel_ok_avec_egalite_c1"] += 1
        if r["zeros_c0_t"] > 0:
            t["reel_ok_avec_egalite_c0"] += 1
    if r["coset_ok"]:
        t["coset_ok"] += 1
    if r["t_coset"] > r["t_reel"] >= 0:
        t["coset_arret_retarde"] += 1
        if r["coset_ok"]:
            t["coset_retarde_mais_reussi"] += 1
    if r["chaine_issue"] == "Ok" and not r["coset_ok"]:
        t["desaccord_reel_seul"] += 1
        disagree.append(r)
    if r["coset_ok"] and r["chaine_issue"] != "Ok":
        t["desaccord_coset_seul"] += 1
        disagree.append(r)
    if r["coset_faux"]:
        t["coset_mot_faux"] += 1
    if r["chaine_issue"] in ("Wrong", "Crc"):
        t["reel_mot_faux"] += 1

res["controles"] = {
    "miroir_ecarts_total (attendu 0)": chk["miroir_ecarts_total"],
    "syndrome_coset_predit_ecarts_total (attendu 0)": chk["pred_ecarts_total"],
    "issue_reelle_predite_conforme": f'{chk["issue_reelle_ok"]}/{len(rows)}',
    "issue_coset_predite_conforme": f'{chk["issue_coset_ok"]}/{len(rows)}',
}

# Recoupement avec produit_rejeu.csv (produit_seulement / coset_seulement).
file_set = set()
for c, st in states.items():
    for col in ("produit_seulement", "coset_seulement"):
        if st[col]:
            for j in st[col].split(";"):
                file_set.add((c, int(j), col))
trace_set = set()
for r in disagree:
    col = "produit_seulement" if r["chaine_issue"] == "Ok" else "coset_seulement"
    trace_set.add((r["compteur"], r["bloc"], col))
res["recoupement_produit_rejeu"] = {
    "blocs_fichier": len(file_set),
    "blocs_trace": len(trace_set),
    "identiques": file_set == trace_set,
}

res["par_type"] = {k: dict(v) for k, v in sorted(by_type.items())}

det = []
for r in sorted(disagree, key=lambda r: (r["compteur"], r["bloc"])):
    st = states[r["compteur"]]
    d = {
        k: r[k]
        for k in (
            "compteur", "type", "bloc", "chaine_issue", "chaine_iter", "coset_ok", "coset_iter",
            "t_reel", "t_coset", "zeros_c1_t", "zeros_c0_t", "min_abs_t", "petits2_t",
            "unsat_coset_t", "err_coset_t", "unsat_coset_min_apres", "unsat_coset_fin",
            "err_coset_fin",
        )
    }
    d["etat_blocs"] = int(st["blocs"])
    d["etat_decodes_produit"] = int(st["produit_decodes"])
    tj = sorted(traj.get((r["compteur"], r["bloc"]), []), key=lambda x: x["t"])
    if tj:
        tr = r["t_reel"]
        d["trajectoire_autour"] = [
            {k: x[k] for k in ("t", "unsat_reel", "unsat_coset", "err_reel", "err_coset", "zeros_c1", "zeros_c0", "min_abs")}
            for x in tj
            if tr >= 0 and tr - 2 <= x["t"] <= min(MAXIT, tr + 4)
        ]
        d["unsat_coset_apres_arret_reel"] = [x["unsat_coset"] for x in tj if x["t"] > max(tr, 0)]
    det.append(d)
res["desaccords"] = det

# Taux par classe de pertes de l'état (types où au moins un bloc est décodé).
bins = [(0.0, 0.0), (0.0, 0.25), (0.25, 0.5), (0.5, 0.75), (0.75, 1.0)]
rate = defaultdict(Counter)
per_state = defaultdict(lambda: Counter())
for r in rows:
    ps = per_state[r["compteur"]]
    ps["blocs"] += 1
    ps["ok"] += r["chaine_issue"] == "Ok"
    ps["des"] += r["chaine_issue"] == "Ok" and not r["coset_ok"]
    ps["eg"] += r["chaine_issue"] == "Ok" and r["zeros_c1_t"] > 0
for c, ps in per_state.items():
    typ = states[c]["type"] if c in states else "?"
    loss = 1 - ps["ok"] / ps["blocs"]
    for lo, hi in bins:
        if (lo == hi == 0.0 and loss == 0.0) or (lo < loss <= hi) or (lo == 0.0 and hi == 0.25 and 0 < loss <= hi):
            key = f"{typ} pertes {'= 0' if lo == hi else f'({lo:.2f} ; {hi:.2f}]'}"
            rate[key]["etats"] += 1
            rate[key]["blocs"] += ps["blocs"]
            rate[key]["reel_ok"] += ps["ok"]
            rate[key]["reel_ok_avec_egalite_c1"] += ps["eg"]
            rate[key]["desaccords"] += ps["des"]
            break
res["taux_par_classe_de_pertes"] = {k: dict(v) for k, v in sorted(rate.items())}

# Itération d'arrêt réel : distribution pour les blocs avec égalité et pour tous.
it_all = Counter(r["t_reel"] for r in rows if r["chaine_issue"] == "Ok")
it_eg = Counter(r["t_reel"] for r in rows if r["chaine_issue"] == "Ok" and r["zeros_c1_t"] > 0)
res["iterations_arret_reel"] = {
    "tous_reussis": {str(k): v for k, v in sorted(it_all.items())},
    "reussis_avec_egalite_c1": {str(k): v for k, v in sorted(it_eg.items())},
}
txt = json.dumps(res, ensure_ascii=False, indent=1)
if dest:
    open(dest, "w", encoding="utf-8").write(txt + "\n")
print(txt)
