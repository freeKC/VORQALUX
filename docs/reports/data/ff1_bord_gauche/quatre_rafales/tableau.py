"""Tableau de la validation de l'égaliseur à voisinage sur les quatre rafales de la séance B.

Lit F-rN/summary.txt (sorties de `ff1-labreplay ff1-edge`, arbre du commit ac188e0, rejouées sur
la machine de calcul le 2026-12-05) et imprime, par variante et par code, les blocs perdus de
chaque rafale, puis l'information par cellule (GMI au code 3).

Usage : python -I -X utf8 tableau.py
"""
import os
import re

ici = os.path.dirname(os.path.abspath(__file__))
RAFALES = ["F-r1", "F-r2", "F-r3", "F-r4"]
VARIANTES = ["produit", "aveugle:8x5", "isi-aveugle-gauche+produit", "isi-aveugle-gauche+aveugle:8x5",
             "isi-aveugle+produit", "isi-aveugle+aveugle:8x5", "recale+produit", "oracle:8x5",
             "isi-oracle+oracle:8x5"]
LIGNE = re.compile(r"^\s+(\S+)\s+code (\d) : (\d+) / (\d+) \(([\d.]+) %\), GMI (\S+)")

donnees = {}
entetes = {}
for r in RAFALES:
    p = os.path.join(ici, r, "summary.txt")
    if not os.path.exists(p):
        continue
    for ligne in open(p, encoding="utf-8"):
        m = LIGNE.match(ligne)
        if m:
            v, code, perdus, total, pct, gmi = m.groups()
            donnees[(r, v, int(code))] = (int(perdus), int(total), float(pct), gmi)
        elif ligne.startswith("états évalués") or ligne.startswith("reproduction"):
            entetes.setdefault(r, []).append(ligne.strip())

presentes = [r for r in RAFALES if any(k[0] == r for k in donnees)]
for r in presentes:
    print(f"{r} : " + " ; ".join(entetes.get(r, [])))
print()
for code in (3, 4, 5, 6):
    print(f"Code {code} : blocs perdus / blocs (pourcentage)")
    print("| Variante | " + " | ".join(presentes) + " |")
    print("|---|" + "---|" * len(presentes))
    for v in VARIANTES:
        cases = []
        for r in presentes:
            d = donnees.get((r, v, code))
            cases.append("—" if d is None else f"{d[0]} / {d[1]} ({d[2]:.3f} %)")
        print(f"| {v} | " + " | ".join(cases) + " |")
    print()
print("Information par cellule (GMI, bit par cellule, états entiers)")
print("| Variante | " + " | ".join(presentes) + " |")
print("|---|" + "---|" * len(presentes))
for v in VARIANTES:
    cases = []
    for r in presentes:
        d = donnees.get((r, v, 3))
        cases.append("—" if d is None else d[3])
    print(f"| {v} | " + " | ".join(cases) + " |")
