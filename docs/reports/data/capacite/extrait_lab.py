"""Extrait des analyses du labo (séance 1, rafales A-d1 et A-d1-r2) les lignes utiles au budget
de capacité : niveaux et bruit par niveau (transfer.csv), rampe photométrique de la condition
aplats-9 (ramp.csv), information mutuelle par condition (conditions.csv).

Usage : python -I -X utf8 extrait_lab.py <dossier séance 1> <dossier de sortie>
(dossier séance 1 : D:/dev/VORQALUX/work/lab/seance1-20261203, lecture seule).
Sorties (LF) : lab_transfer.csv, lab_rampe.csv, lab_conditions.csv.
"""

import csv
import sys
from pathlib import Path

RAFALES = {"A-d1": "matin", "A-d1-r2": "midi"}
LABELS = {"bin-c2", "bin-c4", "pam4-c2", "pam4-c4", "pam8-c4", "bin-c2-rs", "bin-c4-rs",
          "pam4-c4-rs", "bin-c1", "aplats-9"}


def lire(p):
    with open(p, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    tr, ra, co = [], [], []
    for d, nom in RAFALES.items():
        a = src / d / "analyse"
        for r in lire(a / "transfer.csv"):
            if r["label"] in LABELS:
                tr.append({"rafale": nom, **{k: r[k] for k in
                           ("label", "level", "code", "data_mean", "data_std", "resid_std", "n")}})
        for r in lire(a / "ramp.csv"):
            if r["label"] == "aplats-9":
                ra.append({"rafale": nom, "entree": r["entry"], "code": r["r"],
                           "mean_y": r["mean_y"], "std_y": r["std_y"]})
        for r in lire(a / "conditions.csv"):
            if r["label"] in LABELS:
                co.append({"rafale": nom, **{k: r[k] for k in
                           ("label", "cell_px", "levels", "ser", "ber", "mi_bits",
                            "clean_row_fraction", "states_seen", "observations")}})
    for nom, rows in (("lab_transfer.csv", tr), ("lab_rampe.csv", ra), ("lab_conditions.csv", co)):
        with open(out / nom, "w", encoding="utf-8", newline="\n") as f:
            w = csv.DictWriter(f, fieldnames=list(rows[0].keys()), lineterminator="\n")
            w.writeheader()
            w.writerows(rows)
        print(nom, len(rows), "lignes")


if __name__ == "__main__":
    main()
