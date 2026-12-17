"""Coût du front par type d'image et par classe de cœur (lot L8b), à partir des images.csv de
fast-decode --realtime.

Usage : analyse_images.py SORTIE_CSV DOSSIER_ESSAI [DOSSIER_ESSAI...]
Types : ancre (recalage calculé et publié), reutilise (champ d'une ancre), propre (champ calculé
pour l'image seule, pas d'ancre utilisable), sans_obs (aucune observation démodulée).
Pleine / à cheval : fraction de rangées propres de l'image dans le décodage HORS LIGNE de F-r3
(≥ 0,9 : pleine ; sinon à cheval sur une transition).
Classe du cœur (binaires instrumentés seulement) : classe de performance du fil logique relevé au
début de la démodulation (1 : cœur P, 0 : cœur E sur ce PC) ; « migree » : cœur différent à la fin
de la démodulation ; « ? » : non relevé (binaire d'avant le lot).
"""
import csv
import os
import sys

OFF = "D:/dev/VORQALUX/work/lab/seanceB-20261204/F-r3/decode/rapport/images.csv"


def q(v, p):
    if not v:
        return float("nan")
    s = sorted(v)
    return s[round((len(s) - 1) * p)]


clean = {}
with open(OFF, encoding="utf-8") as f:
    for r in csv.DictReader(f):
        clean[int(r["index"])] = float(r["rangees_propres"])

out_rows = []
for d in sys.argv[2:]:
    p = os.path.join(d, "rapport", "images.csv")
    if not os.path.exists(p):
        continue
    with open(p, encoding="utf-8") as f:
        rows = list(csv.DictReader(f))
    groups = {}
    for r in rows:
        i = int(r["index"])
        reg = float(r["recalage_ms"])
        smp = float(r["echantillonnage_ms"])
        if r["ancre_recalage"] == "1":
            t = "ancre"
        elif r["champ_de"]:
            t = "reutilise"
        elif smp > 0 or reg > 0:
            t = "propre"
        else:
            t = "sans_obs"
        kind = "pleine" if clean.get(i, 0) >= 0.9 else "a_cheval"
        cls = r.get("classe_coeur_debut", "")
        cls = cls if cls not in (None, "") else "?"
        if r.get("coeur_debut") not in (None, "") and r.get("coeur_debut") != r.get("coeur_fin"):
            mig = "migree"
        else:
            mig = "stable"
        calc = sum(float(r[k]) for k in ("marqueurs_ms", "bandeaux_ms", "regles_ms",
                                         "recalage_ms", "echantillonnage_ms", "egalisation_ms"))
        front = float(r["front_ms"])
        wait = float(r["attente_ordre_ms"])
        keys = ((t, kind, "toutes"), (t, "toutes", "toutes"), ("toutes", "toutes", "toutes"),
                (t, "toutes", "classe" + cls), ("toutes", "toutes", "classe" + cls),
                ("toutes", "toutes", mig))
        for key in keys:
            g = groups.setdefault(key, {"front": [], "calc": [], "reg": [], "smp": [], "eq": [],
                                        "wait": [], "hors_calc": []})
            g["front"].append(front)
            g["calc"].append(calc)
            g["reg"].append(reg)
            g["smp"].append(smp)
            g["eq"].append(float(r["egalisation_ms"]))
            g["wait"].append(wait)
            g["hors_calc"].append(front - wait - calc)
    for (t, kind, coeur), g in sorted(groups.items()):
        n = len(g["front"])
        row = {"essai": os.path.basename(d.rstrip("/")), "type": t, "image": kind,
               "coeur": coeur, "n": n}
        for k in ("front", "calc", "reg", "smp", "eq", "wait", "hors_calc"):
            row[k + "_p50"] = round(q(g[k], 0.5), 2)
            row[k + "_p95"] = round(q(g[k], 0.95), 2)
            row[k + "_moy"] = round(sum(g[k]) / n, 2)
        out_rows.append(row)

new = not os.path.exists(sys.argv[1])
with open(sys.argv[1], "a", newline="", encoding="utf-8") as f:
    w = csv.DictWriter(f, fieldnames=list(out_rows[0].keys()), lineterminator="\n")
    if new:
        w.writeheader()
    w.writerows(out_rows)
for r in out_rows:
    if r["image"] == "toutes":
        print(r["essai"], r["type"], r["coeur"], r["n"], "front p50/p95", r["front_p50"],
              r["front_p95"], "reg", r["reg_p50"], "smp", r["smp_p50"], "eq", r["eq_p50"])
