#!/usr/bin/env python3
"""REC-G-21 (DIAGNOSTIC), calcul POSTÉRIEUR AU FIGEAGE : rangées à erreur dure >= 0,35 dans les
états en baisse (liste de correction/etats_en_baisse_communes.csv). Lancé depuis <travail>/rangees :
python3 -I scripts/r_correction_bis.py > correction/etrangeres_etats_en_baisse.txt"""
import csv, gzip

B = {}
for r in csv.DictReader(open("correction/etats_en_baisse_communes.csv")):
    B.setdefault((r["prise"], r["seuil"]), set()).add((r["epoque"], r["compteur"]))
for (n, s), ks in sorted(B.items()):
    tot = etr = 0
    for r in csv.DictReader(gzip.open(f"runs/{s}/{n}/rangees_err.csv.gz", "rt")):
        if (r["epoque"], r["compteur"]) in ks:
            tot += 1
            etr += int(int(r["erreurs"]) >= 0.35 * int(r["cellules"]))
    print(n, s, "rangees des etats en baisse", tot, "erreur dure >= 0,35 :", etr)
