"""ADR 0013, correction après relecture (tour 1) : famille 8-MR (fraction f d'états au code 0, le
reste au code c) recalculée dans la convention de débit UNIQUE de l'ADR 0013 D1.

Convention D1 (celle de MULTIRECEPTEURS_preuves.md § 4.2 et de net_rates.py, colonne net_0.1) :
  NET D5 = brut × 0,998 / 1,10 (ε = 10 % FIXE), publié seulement si ε = 10 % couvre les pertes
  par la règle D5 (ε_D5 ≤ 10 %) ; sinon « non publiable ».
Émission à deux types (8-MR) : la règle s'applique TYPE PAR TYPE (chaque type est une couche :
un tourniquet par type) ; le débit d'un récepteur est la somme des NET D5 des types qu'il couvre.

La note multi_rendement.md (MRD) et son famille.py publient au contraire un NET à ε ADAPTATIF
(ε = ε_D5 du mélange) : le contrôle 2 ci-dessous redonne ses chiffres avec les mêmes données, pour
montrer que l'écart vient de la convention et non des données.

Données (REJEU et REJEU NON VALIDÉ, lecture seule) :
  docs/reports/data/multirecepteurs/falaise_ff1_codes.csv (F-r3, 300 images, ÷1, ÷2 flou 0 / 0,8)
  docs/reports/data/ff1_bord_gauche/quatre_rafales/F-r3/variantes.csv (F-r3 entière, codes 3 à 6,
    récepteur du produit « sans égaliseur » et égaliseur aveugle « avec égaliseur »)
Codes 0 à 2 au fort : ref300 (0 perte), comme MRD (HYPOTHÈSE de MRD reprise : 0 perte aussi avec
l'égaliseur).

Usage : python -I -X utf8 famille_d1.py [--repo R]
"""
import argparse
import csv
import math
import os

R_STATES = 20.0
K = 1026
SYM_KIO = 256 / 1024
TARGETS = (100.0, 250.0, 500.0)


def read(p):
    with open(p, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def eps_d5(parts):
    """Règle D5 étendue (copie de multi_rendement/famille.py) : parts = [(π, m, q)]."""
    mbar = sum(p * m for p, m, q in parts)
    mu1 = sum(p * m * q for p, m, q in parts)
    var1 = sum(p * m * m * q * (1 - q) for p, m, q in parts)
    if mu1 <= 0:
        return float("inf")
    need = mbar * math.ceil((K + 2) / mbar)
    n = math.ceil((K + 2) / mbar)
    while n * mu1 - 3 * math.sqrt(n * var1) < need:
        n += 1
        if n > 10_000_000:
            return float("inf")
    return n * mbar / K - 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default="D:/dev/VORQALUX/VORQALUX_V3")
    a = ap.parse_args()
    fal = read(os.path.join(a.repo, "docs/reports/data/multirecepteurs/falaise_ff1_codes.csv"))
    codes, loss = {}, {}
    for r in fal:
        i = int(r["id"])
        codes[i] = (int(r["m"]), int(r["B"]), int(r["symboles_etat"]))
        loss[(r["variante"], i)] = float(r["p_pct"]) / 100
    var = read(os.path.join(a.repo, "docs/reports/data/ff1_bord_gauche/quatre_rafales/F-r3/variantes.csv"))
    strong = {}
    for v, name in (("produit", "sans égaliseur"), ("isi-aveugle+produit", "avec égaliseur")):
        d = {i: loss[("ref300", i)] for i in (0, 1, 2)}
        for r in var:
            if r["variante"] == v:
                d[int(r["code"])] = float(r["perdus_pct"]) / 100
        strong[name] = d

    def brut(i):
        return R_STATES * codes[i][2] * SYM_KIO

    def net10(i, p):
        """NET D5 (D1) d'un code seul ; None si ε = 10 % ne couvre pas les pertes p."""
        e = eps_d5([(1.0, codes[i][0], 1 - p)])
        return (brut(i) * 0.998 / 1.10 if e <= 0.10 else None), e

    print("# Famille 8-MR dans la convention D1 de l'ADR 0013 (CALCUL sur REJEU / REJEU NON VALIDÉ)")
    print()
    print("## Contrôle 1 : NET D5 (D1) d'un code seul contre la colonne net_0.1 de falaise_ff1_codes.csv")
    worst = 0.0
    n = 0
    for r in fal:
        i = int(r["id"])
        v, _ = net10(i, float(r["p_pct"]) / 100)
        ref = r["net_0.1"]
        if ref == "non couvert":
            assert v is None, (r["variante"], i)
        else:
            worst = max(worst, abs(v - float(ref)))
        n += 1
    print(f"{n} lignes ; « non couvert » identique partout ; écart maximal {worst:.3f} Kio/s")
    print()
    print("## Meilleur code seul du fort (F-r3), convention D1")
    best = {}
    for name, d in strong.items():
        cand = []
        for i in range(7):
            v, e = net10(i, d[i])
            print(f"- {name}, code {i} : pertes {100 * d[i]:.3f} %, ε_D5 {100 * e:.2f} %, "
                  f"NET D5 (D1) {'non publiable' if v is None else f'{v:.1f}'}")
            if v is not None:
                cand.append((v, i))
        best[name] = max(cand)
        print(f"  => meilleur : code {best[name][1]}, {best[name][0]:.1f} Kio/s")
    print()
    w0, e0 = net10(0, loss[("x2_s0", 0)])
    print(f"Faible ÷2 flou 0 au code 0 : pertes {100 * loss[('x2_s0', 0)]:.3f} %, ε_D5 {100 * e0:.2f} %, "
          f"NET D5 (D1) d'un état sur un au code 0 : {w0:.1f} Kio/s")
    w08, e08 = net10(0, loss[("x2_s0.8", 0)])
    print(f"Faible ÷2 flou 0,8 au code 0 : pertes {100 * loss[('x2_s0.8', 0)]:.3f} % : "
          f"{'non publiable' if w08 is None else w08} (aucun programme 8-MR ne le sert)")
    print()
    print("## P6 recalculée : D(R1) du fort pour D(R3) garanti, type robuste = code 0, type dense = c")
    print("f = cible / NET(code 0 au faible) ; fort = f × NET(code 0) + (1 − f) × NET(code c), chaque type")
    print("couvert séparément par ε = 10 % (sinon non publiable).")
    print()
    print("| Fort (F-r3) | c | cible faible | f | D(R1) NET D5 (D1) | perte / meilleur code seul |")
    print("|---|---|---|---|---|---|")
    for name in ("sans égaliseur", "avec égaliseur"):
        d = strong[name]
        bm, bi = best[name]
        c = bi
        nc, _ = net10(c, d[c])
        n0, _ = net10(0, d[0])
        for t in TARGETS:
            f = t / w0
            s = f * n0 + (1 - f) * nc
            print(f"| {name} | {c} | {t:.0f} | {f:.4f} | {s:.1f} | {100 * (1 - s / bm):.1f} % |")
    print()
    print("## Contrôle 2 : convention à ε adaptatif de MRD (mêmes données) : doit redonner MRD § 2.3")
    print("(fort sans égaliseur, c = 5 : 1 711,3 / 1 542,6 / 1 249,2 ; meilleur code seul 1 904,2)")
    d = strong["sans égaliseur"]
    fine = [i / 1000 for i in range(1001)]

    def point_adapt(pl, f, c):
        m0, b0, s0 = codes[0]
        mc, bc, sc = codes[c]
        b = R_STATES * (f * s0 + (1 - f) * sc) * SYM_KIO
        nb = f * b0 + (1 - f) * bc
        parts = []
        if f > 0:
            parts.append((f * b0 / nb, m0, 1 - pl[0]))
        if f < 1:
            parts.append(((1 - f) * bc / nb, mc, 1 - pl[c]))
        e = eps_d5(parts)
        return b / (1 + e) * 0.998 if e < float("inf") else 0.0

    plw = {i: loss[("x2_s0", i)] for i in codes}
    for t in TARGETS:
        fmin = next(f for f in fine if point_adapt(plw, f, 5) >= t)
        print(f"- cible {t:.0f} : f {fmin:.3f}, fort {point_adapt(d, fmin, 5):.1f} Kio/s")
    bm = max(point_adapt(d, 1.0, i) if i == 0 else point_adapt({0: d[0], i: d[i]}, 0.0, i) for i in range(7))
    print(f"- meilleur code seul (ε adaptatif) : {bm:.1f} Kio/s")


if __name__ == "__main__":
    main()
