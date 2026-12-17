"""Extrait de block_pattern.csv (ff1-labreplay) : blocs en échec par état, variante gelée.

block_pattern.csv (5,6 et 11,1 Mo) n'est pas versionné ; cet extrait l'est (echecs_par_etat.csv).
Usage : python -X utf8 extrait_echecs.py <dossier rejeu A-r2> <dossier rejeu A-r1-main2> > echecs_par_etat.csv
Variante gelée : calib a-hist64x2-w8, combine moyenne, decoder entier_lot16, perm etat-labo.
Une ligne par (rejeu, condition, code, état) ayant au moins un bloc en échec.
"""
import csv
import sys

print("rejeu,label,code,state,blocs,echecs")
for name, path in (("A-r2", sys.argv[1]), ("A-r1-main2", sys.argv[2])):
    with open(path + "/block_pattern.csv", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            if (r["calib"], r["combine"], r["decoder"], r["perm"]) != (
                "a-hist64x2-w8", "moyenne", "entier_lot16", "etat-labo"):
                continue
            p = r["pattern"]
            nf = p.count("0")
            if nf:
                print(f'{name},{r["label"]},"{r["code"]}",{r["state"]},{len(p)},{nf}')
