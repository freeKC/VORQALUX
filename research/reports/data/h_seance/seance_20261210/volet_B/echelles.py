"""Échelle médiane éq. 4K de chaque prise du volet B (CALCUL sur images.csv du verdict, dec_eq).

Usage : python -I -X utf8 echelles.py <séance>
éq. 4K = médiane(echelle des images verrouillées) × 3840 / largeur de capture (registre_H.json,
volet_B.exclusions.echelle : « 0,1641 × 3840 / 1280 »).
"""
import csv
import os
import statistics
import sys

S = sys.argv[1]
FEN = {"double": (0.44, 0.52), "de près": (0.88, 1.04)}
print("prise | capture | images verrouillées | échelle médiane | éq. 4K | fenêtre d'exclusion | retenue")
for p, larg, cl in [("HB-E5-1", 1280, "double"), ("HB-E5-2", 1280, "double"),
                    ("HB-E5p-1", 640, "de près"), ("HB-E5p-2", 640, "de près")]:
    with open(os.path.join(S, "decodages", p, "dec_eq", "rapport", "images.csv"), encoding="utf-8") as f:
        lignes = list(csv.DictReader(f))
    e = [float(r["echelle"]) for r in lignes if r["verrouillee"] == "1" and r["echelle"] not in ("", "nan")]
    m = statistics.median(e)
    q = m * 3840 / larg
    a, b = FEN[cl]
    print(f"{p} | {larg} px de large | {len(e)} / {len(lignes)} | {m:.4f} | {q:.3f} | [{a:.2f} ; {b:.2f}] ({cl}) | "
          f"{'oui' if a <= q <= b else 'non'}")
