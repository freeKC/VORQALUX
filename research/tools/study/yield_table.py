#!/usr/bin/env python3
"""Lot « étude fragments » - rendements analytiques (pertes INDÉPENDANTES par paquet émis).

Pour chaque option : probabilité qu'une émission de symbole soit utilisable, efficacité par
paquet émis (symboles utilisables × charge utile / paquets), et seuil p* au-delà duquel une
visite P0 (K sources + R = K/4 réparations) ne suffit plus en moyenne à décoder un bloc
(rendement symbole < K/(K+R) = 0,8). Calcul exact (binomial) sauf pour le code produit
(Monte-Carlo, décodage itératif identique à fragments_sim.py). Raisonnement + calcul, pas une
mesure.

Usage : python research/tools/study/yield_table.py
"""
import math
import sys

import numpy as np


def binom_tail(n, k, p):
    """P(au moins k succès sur n) avec succès = 1-p."""
    q = 1 - p
    return sum(math.comb(n, i) * q ** i * p ** (n - i) for i in range(k, n + 1))


def product_yield(p, trials=20000, seed=1):
    rng = np.random.default_rng(seed)
    m = rng.random((trials, 9, 9)) >= p
    for _ in range(12):
        rows1 = m.sum(axis=2) == 8
        cols1 = m.sum(axis=1) == 8
        if not rows1.any() and not cols1.any():
            break
        m |= rows1[:, :, None]
        m |= cols1[:, None, :]
    return m[:, :8, :].all(axis=2).mean()


def options(p):
    """(nom, rendement par symbole émis, paquets par symbole, octets utiles par symbole)."""
    return [
        ("V1 8 fragments (a/b, une émission)", (1 - p) ** 8, 8, 256),
        ("XOR 9/8 (c)", binom_tail(9, 8, p), 9, 256),
        ("RS(10,8) (d1)", binom_tail(10, 8, p), 10, 256),
        ("RS(12,8)", binom_tail(12, 8, p), 12, 256),
        ("produit 8×8 XOR (d2)", product_yield(p), 81 / 8, 256),
        ("T = 32 (e)", 1 - p, 1, 32),
        ("bulk 4 tuiles, 3/4 (f4, hypothèse)", binom_tail(4, 3, p), 4, 256),
    ]


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ps = [0.0, 0.01, 0.012, 0.02, 0.035, 0.05, 0.068, 0.1, 0.2, 0.3]
    print("Efficacité = octets de symboles utilisables par octet de charge V1 émis (32 o/paquet) ;")
    print("pertes indépendantes par paquet ÉMIS (pas par capture). CALCUL, pas une mesure.\n")
    names = [o[0] for o in options(0.0)]
    print(f"{'p':>6} | " + " | ".join(f"{n[:22]:>22}" for n in names))
    for p in ps:
        row = []
        for n, y, P, payload in options(p):
            eff = y * payload / (P * 32)
            row.append(f"{y:6.3f} / eff {eff:5.3f}")
        print(f"{100*p:5.1f}% | " + " | ".join(f"{r:>22}" for r in row))
    print("\nSeuil p* : rendement symbole = 0,8 (= K/(K+R), R = K/4) - au-delà, un bloc exige en moyenne")
    print("plus d'une visite du carrousel P0 (attente d'un autre passage : jusqu'à un cycle de voie).")
    for i, n in enumerate(names):
        lo, hi = 0.0, 0.6
        for _ in range(40):
            mid = (lo + hi) / 2
            y = options(mid)[i][1]
            if y >= 0.8:
                lo = mid
            else:
                hi = mid
        print(f"  {n:<36} p* = {100*lo:5.2f} %")
    print("\nR nécessaire pour qu'une visite suffise : R/K ≥ 1/y - 1 (V1 8 fragments)")
    for p in [0.01, 0.02, 0.035, 0.05, 0.068, 0.1, 0.2]:
        y = (1 - p) ** 8
        print(f"  p = {100*p:4.1f} % : y = {y:.3f}, R/K ≥ {1/y - 1:.2f}")


if __name__ == "__main__":
    main()
