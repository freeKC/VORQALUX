"""Pertes de blocs selon la couverture de l'état (REJEU, méthode figée par défaut) : par code et
par nombre d'observations (images) de l'état, visites, visites incomplètes, blocs perdus, erreur
dure médiane des visites incomplètes et de toutes les visites.

Usage : python -I -X utf8 pertes.py <rép. de rejeu> [...] [--calib a-hist64x2-w8]
"""
import csv
import os
import statistics
import sys


def main():
    sys.stdout.reconfigure(newline="\n")  # sorties en LF, même sous Windows
    args = sys.argv[1:]
    calib = "a-hist64x2-w8"
    if "--calib" in args:
        i = args.index("--calib")
        calib = args[i + 1]
        del args[i:i + 2]
    obs, codes = {}, []
    for rep in args:
        for r in csv.DictReader(open(os.path.join(rep, "state_obs.csv"), encoding="utf-8")):
            obs[(r["cond"], r["state"], r["visit"])] = r
        codes += [r for r in csv.DictReader(open(os.path.join(rep, "state_codes.csv"), encoding="utf-8"))
                  if r["calib"] == calib and r["decoder"] == "entier_lot16"]
    print("cond,code,observations,visites,visites_incompletes,blocs,blocs_perdus,ber_med_incompletes,ber_med_toutes")
    keys = sorted({(r["cond"], r["code"], obs[(r["cond"], r["state"], r["visit"])]["observations"]) for r in codes})
    for cond, code, nobs in keys:
        v = [r for r in codes if (r["cond"], r["code"]) == (cond, code)
             and obs[(r["cond"], r["state"], r["visit"])]["observations"] == nobs]
        bad = [r for r in v if r["blocks_ok"] != r["blocks"]]
        ber = lambda rs: statistics.median(float(obs[(r["cond"], r["state"], r["visit"])]["ber_hard"])
                                           for r in rs) if rs else float("nan")
        print(f"{cond},\"{code}\",{nobs},{len(v)},{len(bad)},{sum(int(r['blocks']) for r in v)},"
              f"{sum(int(r['blocks']) - int(r['blocks_ok']) for r in v)},{ber(bad):.4f},{ber(v):.4f}")


if __name__ == "__main__":
    main()
