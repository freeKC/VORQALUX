"""Extrait du journal de l'émetteur (tx_log.jsonl) les durées réelles de chaque état affiché.

Usage : python -X utf8 extrait_tx.py <dossier de séance> > tx_etats.csv
(<dossier de séance> = D:/dev/VORQALUX/work/lab/seanceA-20261203, hors dépôt, lecture seule.)
Ne garde que les enregistrements type = « state » de A-r2 et A-r1-main2, et seulement les colonnes
utiles : étape, condition, tour, état, tenue nominale (hold, en rafraîchissements), rafraîchissements
estimés (refreshes_est) et drapeau de prolongation. Aucune autre donnée n'est copiée.
"""
import csv
import json
import os
import sys

base = sys.argv[1]
w = csv.writer(sys.stdout, lineterminator="\n")
w.writerow(["step", "cond", "tour", "state", "hold", "refreshes_est", "prolonged"])
for step in ("A-r2", "A-r1-main2"):
    with open(os.path.join(base, step, "tx_log.jsonl"), encoding="utf-8") as f:
        for line in f:
            if not line.strip():
                continue
            r = json.loads(line)
            if r.get("type") != "state":
                continue
            w.writerow([step, r["cond"], r["tour"], r["state"], r["hold"], r["refreshes_est"],
                        int(bool(r["prolonged"]))])
