"""ADR 0013 et plan, correction après relecture (tour 2) : calculs refaits pour les constats du
second relecteur. CALCUL seulement (aucune mesure) ; données lues en lecture seule.

1. P6 sous la règle D2.8 (registre de G) : pour chaque fort (F-r3 sans et avec égaliseur), le code
   dense est le plus haut du menu dont la perte de blocs est <= 0,1 % ET R / GMI <= 0,80 ; le code
   robuste au faible ÷2 flou 0 suit la même règle ; programme 8-MR dans la convention D1 (NET D5,
   ε = 10 % fixe, chaque type couvert), même formule que famille_d1.py.
2. Seuils de GMI de D2.8 par code (GMI >= R / 0,80) et codes admis sur les quatre rafales de la
   séance B (GMI de FF1_bord_gauche.md § 10, lues dans quatre_rafales/F-rN/variantes.csv).
3. Confirmation de K4 : débit de fichier de G-R contre le seuil (constat 1).
4. Séance C0 : nombre de rafales, place disque exigée sur D: (constat 2, constat 7).
5. S2 : volume par pose selon le nombre de conditions (constat 8 : jumeaux gardés d'office).
6. t95 : nombre de blocs de 20 états disponibles pour le rééchantillonnage (constat 3).

Usage (depuis ce dossier) : python -I -X utf8 tour2.py --repo ../../../.. | tr -d '\\r' > tour2.out
"""
import argparse
import csv
import math
import os

R_STATES = 20.0
K = 1026
SYM_KIO = 256 / 1024
GIB = 2 ** 30
RATES = {0: 1 / 3, 1: 1 / 2, 2: 4 / 7, 3: 2 / 3, 4: 3 / 4, 5: 4 / 5, 6: 5 / 6}
KAPPA_G = 0.80      # ADR 0013 D2.8
LOSS_G = 0.001      # ADR 0013 D2.8 : perte <= 0,1 %
TARGETS = (100.0, 250.0, 500.0)
# GMI du faible émulé (REJEU NON VALIDÉ) : MULTIRECEPTEURS_preuves.md § 4.2 (l. 371).
GMI_WEAK = {"x2_s0": 0.537, "x2_s0.8": 0.203}


def read(p):
    with open(p, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def eps_d5(parts):
    """Règle D5 étendue (copie de famille_d1.py) : parts = [(π, m, q)]."""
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
    ap.add_argument("--repo", default="../../../..")
    a = ap.parse_args()
    fal = read(os.path.join(a.repo, "docs/reports/data/multirecepteurs/falaise_ff1_codes.csv"))
    codes, loss = {}, {}
    for r in fal:
        i = int(r["id"])
        codes[i] = (int(r["m"]), int(r["B"]), int(r["symboles_etat"]))
        loss[(r["variante"], i)] = float(r["p_pct"]) / 100
    qr = os.path.join(a.repo, "docs/reports/data/ff1_bord_gauche/quatre_rafales")
    gmi = {}
    strong = {}
    for burst in ("F-r1", "F-r2", "F-r3", "F-r4"):
        for r in read(os.path.join(qr, burst, "variantes.csv")):
            if r["variante"] in ("produit", "isi-aveugle+produit") and r["gmi"] != "NaN":
                gmi[(burst, r["variante"])] = float(r["gmi"])
            if burst == "F-r3" and r["variante"] in ("produit", "isi-aveugle+produit"):
                strong.setdefault(r["variante"], {})[int(r["code"])] = float(r["perdus_pct"]) / 100
    for v in strong:  # codes 0 à 2 au fort : ref300 (0 perte), comme famille_d1.py et MRD
        for i in (0, 1, 2):
            strong[v][i] = loss[("ref300", i)]

    def brut(i):
        return R_STATES * codes[i][2] * SYM_KIO

    def net10(i, p):
        e = eps_d5([(1.0, codes[i][0], 1 - p)])
        return (brut(i) * 0.998 / 1.10 if e <= 0.10 else None), e

    def rule_g(losses, g):
        """Plus haut code admis par D2.8 (perte <= 0,1 % et R / GMI <= 0,80), ou None."""
        ok = [i for i in range(7) if losses.get(i, 1.0) <= LOSS_G and RATES[i] / g <= KAPPA_G + 1e-12]
        return max(ok) if ok else None

    print("# ADR 0013, tour 2 de relecture : calculs refaits (CALCUL sur REJEU / REJEU NON VALIDÉ)")
    print()
    print("## 1. Seuils de GMI de la règle D2.8 (R / GMI <= 0,80 <=> GMI >= R / 0,80)")
    for i in range(7):
        print(f"- code {i} (R = {RATES[i]:.4f}) : GMI >= {RATES[i] / KAPPA_G:.4f}")
    print()
    print("## 2. Codes que D2.8 admettrait au fort sur les quatre rafales de la séance B (GMI de EG § 10)")
    print("(pertes : seule F-r3 a ses pertes à tous les codes dans ce calcul ; ailleurs, R / GMI seul)")
    for (burst, v), g in sorted(gmi.items()):
        adm = [i for i in range(7) if RATES[i] / g <= KAPPA_G + 1e-12]
        name = "sans égaliseur" if v == "produit" else "avec égaliseur"
        print(f"- {burst}, {name} : GMI {g:.5f} ; plus haut code au seul critère R / GMI : {max(adm)} "
              f"(R / GMI du code 4 : {0.75 / g:.3f})")
    print()
    print("## 3. P6 sous D2.8 : programme 8-MR (type robuste et type dense fixés par D2.8), NET D5 (D1)")
    wl = {i: loss[("x2_s0", i)] for i in codes}
    rc = rule_g(wl, GMI_WEAK["x2_s0"])
    w_net, w_eps = net10(rc, wl[rc])
    print(f"Faible ÷2 flou 0 : GMI {GMI_WEAK['x2_s0']} ; code robuste par D2.8 : {rc} "
          f"(R / GMI {RATES[rc] / GMI_WEAK['x2_s0']:.3f}, pertes {100 * wl[rc]:.3f} %) ; NET D5 {w_net:.1f} Kio/s")
    wl8 = {i: loss[("x2_s0.8", i)] for i in codes}
    print(f"Faible ÷2 flou 0,8 : GMI {GMI_WEAK['x2_s0.8']} ; code robuste par D2.8 : {rule_g(wl8, GMI_WEAK['x2_s0.8'])} "
          f"(aucun programme)")
    print()
    print("| Fort (F-r3) | GMI | code dense D2.8 | cible faible | f | D(R1) NET D5 (D1) | borne a posteriori (famille_d1.out) |")
    print("|---|---|---|---|---|---|---|")
    post = {"produit": (4, (1663.5, 1471.1, 1150.2)), "isi-aveugle+produit": (6, (1837.7, 1607.1, 1222.7))}
    n_rob, _ = net10(rc, strong["produit"][rc])
    for v, name in (("produit", "sans égaliseur"), ("isi-aveugle+produit", "avec égaliseur")):
        g = gmi[("F-r3", v)]
        c = rule_g(strong[v], g)
        nc, ec = net10(c, strong[v][c])
        n0, _ = net10(rc, strong[v][rc])
        for t, bp in zip(TARGETS, post[v][1]):
            f = t / w_net
            s = f * n0 + (1 - f) * nc
            print(f"| {name} | {g:.5f} | {c} (pertes {100 * strong[v][c]:.3f} %, R / GMI {RATES[c] / g:.3f}) | "
                  f"{t:.0f} | {f:.4f} | {s:.1f} | code {post[v][0]} : {bp} |")
    print()
    print("## 4. Confirmation de K4 par la session 1 (constat 1)")
    F = 16 * 1024
    print(f"16 Mio à D(R3) = 100 Kio/s (débit de fichier, constant) : {F / 100:.1f} s")
    for n in (1, 2, 3):
        print(f"G-R en {n} capture(s) de 110 s utiles (t95 = {110 * n} s) : débit de fichier {F / (110 * n):.1f} Kio/s")
    print("=> un seuil de débit de FICHIER de 100 Kio/s infirmerait d'avance toute G-R au-delà de "
          f"{F / 100:.1f} s ; la confirmation se fait donc en NET D5 (grandeur de K4).")
    print()
    print("## 5. Séance C0 : rafales et place disque")
    groups = {"G1": 6, "G2": 4, "G3": 1, "G4": 1, "G5": 3, "G6": 2, "G7": 2}
    print("Rafales : " + " + ".join(f"{k} {v}" for k, v in groups.items()) + f" = {sum(groups.values())} (plus le cadrage)")
    big = 7.20
    need = big + 2.0 + 12e9 / GIB
    print(f"Place exigée sur D: avant la séance : plus gros groupe {big:.2f} Gio + 2 Gio (marge de --finish) "
          f"+ 12 Go ({12e9 / GIB:.2f} Gio, plafond des bruts locaux) = {need:.2f} Gio")
    free_kib = 22_984_400  # relevé df -Pk /d le 2026-12-05 (pas un calcul)
    print(f"Relevé du 2026-12-05 : {free_kib} Kio = {free_kib * 1024 / GIB:.2f} Gio libres ; "
          f"{'suffisant' if free_kib * 1024 / GIB >= need else 'INSUFFISANT'}")
    print()
    print("## 6. S2 : volume par pose (5 modes, tour = nombre de conditions × 20 états / 20 états/s, + 1 s)")
    modes = ((3840, 2160, 30), (2560, 1440, 30), (1920, 1080, 30), (1920, 1080, 60), (1280, 720, 60))
    for ncond in range(11, 16):
        vols = [w * h * (math.ceil((ncond + 1.0) * fps - 1e-9) + 2) / GIB for w, h, fps in modes]
        s = sum(vols)
        g1, g2 = sum(vols[:3]), sum(vols[3:])
        print(f"- {ncond} conditions : " + " ; ".join(f"{v:.2f}" for v in vols)
              + f" = {s:.2f} Gio ({s * GIB / 1e9:.2f} Go) : "
              + ("un rapatriement par pose" if s <= 8.0 else f"deux rapatriements (R1+R2+R3 {g1:.2f}, R4+R5 {g2:.2f} Gio)")
              + f" ; 8 poses {8 * s:.1f} Gio, 12 poses {12 * s:.1f} Gio")
    print("Robustesse (un tour par rafale, R1 et R3) :")
    for ncond in (11, 15):
        r1 = 3840 * 2160 * (math.ceil((ncond + 1.0) * 30 - 1e-9) + 2) / GIB
        r3 = 1920 * 1080 * (math.ceil((ncond + 1.0) * 30 - 1e-9) + 2) / GIB
        d = 2 * (r1 + r3)
        print(f"- {ncond} conditions : défocalisation +0,5 et +1,0 en R1 et R3 {d:.2f} Gio "
              f"({'un rapatriement' if d <= 8.0 else 'un rapatriement par dioptrie'}) ; "
              f"main R1 + R3 {r1 + r3:.2f} Gio ; pose lointaine R1 {r1:.2f} Gio")
    print()
    print("## 7. t95 : blocs de 20 états pour le rééchantillonnage")
    print(f"F-t3 (31 s à 20 états/s) : {31 * 20} états, {31 * 20 // 20} blocs de 20 états consécutifs "
          "(F-r3, même durée et même tenue : 621 états identifiés)")
    print("S2 : 20 états par condition, par mode et par pose : un bloc par pose ; 8 poses => 8 blocs, 12 => 12")
    print(f"t95 = 110 s demande {110 * 20} états, soit {110 * 20 // 20} blocs tirés")


if __name__ == "__main__":
    main()
