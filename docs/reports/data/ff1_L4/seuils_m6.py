#!/usr/bin/env python3
"""Seuil de pertes indépendantes couvert par ε en UN passage, par réglage (relecture adverse du
lot L4 : la table ε de D5 n'avait pas de colonne m = 6, réglage T).

SIMULATION (modèle de comptage de `vorqalux fast-logical`, chunk décodé à K + 2 symboles
distincts) : 30 Mio (120 chunks), une seule fenêtre W = 128 (configuration de la séance B),
émission bornée à un tour (`--max-tours 1`), pertes de blocs indépendantes p, 30 tirages (graines
1000 à 1029) par point. Réussite = fichier complet avant la fin du tour. Plus la règle D5 à 3 σ
(CALCUL, K = 1 026, ε rapporté à K, comme la table de l'ADR).

Usage : python -I -X utf8 seuils_m6.py --bin vorqalux.exe --work DOSSIER --out seuils_m6.csv
"""
import argparse
import csv
import json
import math
import os
import subprocess

TIRAGES = 30


def eps_d5(m, p, k=1026):
    """ε à 3 σ de D5 (CALCUL, même formule que `campagne.py` et `net_rates.py` : K + 2 symboles,
    blocs entiers, ε rapporté à K)."""
    besoin = math.ceil((k + 2) / m)
    n = besoin
    while n * (1 - p) - 3 * math.sqrt(n * p * (1 - p)) < besoin:
        n += 1
    return n * m / k - 1


def recalcule_d5(chemin):
    """Recalcule la colonne CALCUL d'un CSV déjà produit (sans relancer la simulation)."""
    with open(chemin, encoding="utf-8") as f:
        lignes = list(csv.DictReader(f))
    for r in lignes:
        r["epsilon_d5_3sigma"] = f"{eps_d5(int(r['m']), float(r['pertes_p'])):.4f}"
    with open(chemin, "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(lignes[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(lignes)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--recalcule-d5", action="store_true",
                    help="recalcule seulement la colonne CALCUL de --out")
    a = ap.parse_args()
    if a.recalcule_d5:
        recalcule_d5(a.out)
        return
    os.makedirs(a.work, exist_ok=True)
    lignes = []
    for code, m in [(0, 3), (1, 4), (3, 6)]:
        for eps in [0.06, 0.10]:
            for p in [0.01, 0.02, 0.03, 0.04, 0.05, 0.06]:
                ok = 0
                etats = []
                for t in range(TIRAGES):
                    r = subprocess.run(
                        [a.bin, "fast-logical", "--work", a.work, "--size", "30Mio",
                         "--receiver", "count", "--code", str(code), "--window", "128",
                         "--max-tours", "1", "--epsilon", str(eps), "--block-loss", str(p),
                         "--seed", str(1000 + t), "--json"],
                        capture_output=True, text=True, encoding="utf-8", check=False)
                    j = json.loads(r.stdout)
                    if j["status"] == "PASS":
                        ok += 1
                        etats.append(j["states_to_complete"])
                lignes.append({
                    "code": code, "m": m, "epsilon": eps, "pertes_p": p,
                    "tirages": TIRAGES, "reussites_un_passage": ok,
                    "etats_median": sorted(etats)[len(etats) // 2] if etats else "",
                    "epsilon_d5_3sigma": f"{eps_d5(m, p):.4f}",
                })
                print(code, eps, p, ok, flush=True)
    with open(a.out, "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(lignes[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(lignes)


if __name__ == "__main__":
    main()
