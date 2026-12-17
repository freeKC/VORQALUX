#!/usr/bin/env python3
# E1 (DIAGNOSTIC, correction de l'enquête double distance) : les échecs de pureté des deux règles
# d'une même rangée sont-ils indépendants ? Comparaison, sur le vidage par image des réglages du
# verdict (c1/temoin/<prise>/diag_images.csv), de la part de rangées propres observée et de celle
# attendue sous indépendance des deux côtés : globale (produit des moyennes) et image par image
# (moyenne des produits, qui retire la corrélation due aux images à cheval sur deux états).
import csv
import sys

for chemin in sys.argv[1:]:
    rows = list(csv.DictReader(open(chemin)))
    n = 0
    sg = sd = sp = sprod = 0.0
    # images « hors transition » : au moins une rangée propre et les deux côtés purs à plus de 20 %
    m = 0
    tg = td = tp = tprod = 0.0
    for r in rows:
        R = float(r["rangees"])
        if R <= 0:
            continue
        g = float(r["pur_ok_g"]) / R
        d = float(r["pur_ok_d"]) / R
        p = float(r["propres"]) / R
        n += 1
        sg += g; sd += d; sp += p; sprod += g * d
        if g > 0.2 and d > 0.2:
            m += 1
            tg += g; td += d; tp += p; tprod += g * d
    print(f"== {chemin.split('/c1/')[-1]} : images {n}")
    print(f"  toutes : pur_g {sg/n:.3f} pur_d {sd/n:.3f} ; produit des moyennes {sg/n*sd/n:.3f} ;"
          f" moyenne des produits par image {sprod/n:.3f} ; propres observées {sp/n:.3f}")
    if m:
        print(f"  images où chaque côté est pur à plus de 20 % ({m}) : pur_g {tg/m:.3f} pur_d {td/m:.3f} ;"
              f" moyenne des produits {tprod/m:.3f} ; propres observées {tp/m:.3f}")
