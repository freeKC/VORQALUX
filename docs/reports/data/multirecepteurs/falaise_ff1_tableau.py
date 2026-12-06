"""Résume les décodages de la falaise FF1 (falaise_ff1.sh) : une ligne par variante.

Usage : python -I -X utf8 falaise_ff1_tableau.py <dossier de travail> [--out DIR]
Lit <travail>/<variante>.out (sortie de `vorqalux fast-decode`) et <variante>/rapport/etats.csv.
Écrit falaise_ff1.csv. Cadrage de F-r3 : 0,964 pixel capteur par pixel d'écran (FF1_seanceB.md).
"""

import csv
import os
import re
import sys

CADRAGE = 0.964
VARIANTS = ["ref600", "x1", "x1.05", "x1.1", "x1.25", "x1.5", "x2", "x1.1_s0.4", "x1.25_s0.4",
            "x1.1_s0", "x1.25_s0", "x1.35_s0", "x1.5_s0", "x2_s0"]


def main():
    w = sys.argv[1]
    out_dir = os.path.dirname(os.path.abspath(__file__))
    if "--out" in sys.argv:
        out_dir = sys.argv[sys.argv.index("--out") + 1]
    rows = []
    for v in VARIANTS:
        p = os.path.join(w, v + ".out")
        if not os.path.exists(p):
            continue
        t = open(p, encoding="utf-8", errors="replace").read()
        if v == "ref600":
            f, sig = 1.0, "aucun (jeu d'origine)"
        else:
            m = re.match(r"x([0-9.]+)(?:_s([0-9.]+))?$", v)
            f, sig = float(m.group(1)), (m.group(2) or "0.8")
        verdict = re.search(r"^fast-decode : ([A-Z_]+)", t, re.M).group(1)
        b = re.search(r"^blocs : (\d+) décodés / (\d+)", t, re.M)
        ch = re.search(r"^fichier : .*?(\d+) / (\d+|-) chunks", t, re.M)
        deb = re.search(r"débit UTILE de fichier : ([0-9.]+)", t)
        im = re.search(r"^images : (\d+) verrouillées, (\d+) avec bandeau lu", t, re.M)
        st = re.search(r"^états : (\d+) décodés", t, re.M)
        er = list(csv.DictReader(open(os.path.join(w, v, "rapport", "etats.csv"), encoding="utf-8")))
        acc = sum(float(r["references_accord"]) for r in er) / len(er) if er else float("nan")
        frac = [int(r["decodes"]) / int(r["blocs"]) for r in er if int(r["blocs"]) > 0]
        full = sum(1 for x in frac if x == 1.0)
        none = sum(1 for x in frac if x == 0.0)
        rows.append({
            "variante": v, "facteur": f, "flou_sigma_px": sig,
            "px_capteur_par_px_ecran": round(CADRAGE / f, 3),
            "px_capteur_par_cellule_2px": round(2 * CADRAGE / f, 2),
            "images_verrouillees": im.group(1), "images_bandeau_lu": im.group(2),
            "etats_identifies": st.group(1), "blocs_decodes": b.group(1), "blocs_affiches": b.group(2),
            "etats_tous_blocs": full, "etats_aucun_bloc": none,
            "chunks_verifies": ch.group(1) if ch else "0", "verdict": verdict,
            "debit_utile_kio_s": deb.group(1) if deb else "",
            "references_accord_moyen_par_etat": round(acc, 1),
        })
    with open(os.path.join(out_dir, "falaise_ff1.csv"), "w", encoding="utf-8", newline="\n") as fh:
        wr = csv.DictWriter(fh, fieldnames=list(rows[0].keys()), lineterminator="\n")
        wr.writeheader()
        wr.writerows(rows)
    for r in rows:
        print(r)


if __name__ == "__main__":
    main()
