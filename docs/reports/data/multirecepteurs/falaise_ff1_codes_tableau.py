"""Résume les pertes de blocs par code FF1 (0 à 6) rejouées en coset par `ff1-labreplay ff1-run`
sur 300 images de F-r3, sans réduction (référence) et réduites (falaise_ff1_codes.sh).

Usage : python -I -X utf8 falaise_ff1_codes_tableau.py <dossier de travail> [--out DIR]
Lit <travail>/codes_<variante>/net.csv (étalonnage figé a-hist64x2-w8) et <variante>.out (code de
retour, verdict). Écrit falaise_ff1_codes.csv : une ligne par variante et par code FF1.
Nature : ÷1 = REJEU (capture réelle) ; ÷1,5, ÷2 = REJEU NON VALIDÉ (réduction, flou ajouté 0 ou
0,8 px, courbe sRGB supposée). Le code 3 est le code affiché ; les autres sont rejoués en coset.
"""

import csv
import os
import re
import sys

VARIANTS = [("ref300", 1.0, ""), ("x1.5_s0", 1.5, "0"), ("x2_s0", 2.0, "0"), ("x1.5_s0.8", 1.5, "0.8"),
            ("x2_s0.8", 2.0, "0.8")]
KEEP = ["code", "rendement", "id", "m", "B", "symboles_etat", "etats_evalues", "blocs_ok",
        "blocs_affiches", "p_pct", "brut", "eps_d5_pct", "net_0.1", "net_eps_d5",
        "eps10_couvre_borne", "iter_moy"]


def main():
    w = sys.argv[1]
    out_dir = os.path.dirname(os.path.abspath(__file__))
    if "--out" in sys.argv:
        out_dir = sys.argv[sys.argv.index("--out") + 1]
    rows = []
    for v, f, sg in VARIANTS:
        d = os.path.join(w, "codes_" + v)
        net = os.path.join(d, "net.csv")
        outp = d + ".out"
        txt = open(outp, encoding="utf-8", errors="replace").read() if os.path.exists(outp) else ""
        m = re.search(r"code=(\d+)", txt)
        ret = m.group(1) if m else ""
        vm = re.search(r"(RÉFÉRENCE [A-ZÉ ]+)", txt)
        if not os.path.exists(net):
            if not os.path.exists(outp):
                continue
            rows.append({"variante": v, "facteur": f, "sigma_px": sg, "retour_ff1_run": ret,
                         "verdict": vm.group(1).strip() if vm else "", "id": "absent"})
            continue
        for r in csv.DictReader(open(net, encoding="utf-8")):
            if r.get("calib") != "a-hist64x2-w8" or r.get("id", "") == "":
                continue  # codes FF1 seulement (colonne id = numéro de code FF1)
            row = {"variante": v, "facteur": f, "sigma_px": sg, "retour_ff1_run": ret,
                   "verdict": vm.group(1).strip() if vm else ""}
            row.update({k: r.get(k, "") for k in KEEP})
            row["nature"] = ("REJEU" if f == 1.0
                             else f"REJEU NON VALIDÉ (flou ajouté {sg} px, sRGB supposée)")
            rows.append(row)
    keys = []
    for r in rows:
        for k in r:
            if k not in keys:
                keys.append(k)
    with open(os.path.join(out_dir, "falaise_ff1_codes.csv"), "w", encoding="utf-8",
              newline="\n") as fh:
        wr = csv.DictWriter(fh, fieldnames=keys, lineterminator="\n", restval="")
        wr.writeheader()
        wr.writerows(rows)
    for r in rows:
        print(r)


if __name__ == "__main__":
    main()
