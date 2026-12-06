"""ADR 0013 et plan, simplification après relecture (tour 5, décision D-j de l'orchestrateur) :
calculs refaits pour la nouvelle porte P1 (K4) et pour l'annexe A. CALCUL seulement (aucune
mesure, aucune donnée lue) ; toutes les entrées sont des constantes citées.

1. Seuils de GMI de la règle D2.8 (R / GMI <= 0,80) sur le menu ouvert aux deux côtés : codes FF1
   0 à 6 et, si le lot A3 les construit, 1/4 et 1/6.
2. Prédiction P20 (branche de K4) : codes admis au seul critère R / GMI aux GMI connues du faible
   émulé (MULTIRECEPTEURS_preuves.md § 4.2, REJEU NON VALIDÉ : ÷1,5 0,704 / 0,335, ÷2 0,537 /
   0,203, flou ajouté 0 / 0,8). La perte <= 0,1 % n'est pas connue pour 1/4 et 1/6 : HYPOTHÈSE
   qu'elle suit le critère R / GMI.
3. Seuils de débit de K4 (marge × 1,2 en mode faible, × 1,05 en R1) pour un programme 8-MR à deux
   types : part f des états robustes minimale pour D(faible) >= 120 Kio/s et D(R1) obtenu. NET D5
   d'un état de type dense : code 3 1 601,3, code 4 1 791,9 Kio/s ; type robuste code 0 784,8
   Kio/s (MR § 4.2, colonne net_0.1). Pour 1/4 et 1/6 : NET proportionnel au rendement depuis le
   code 0 (HYPOTHÈSE : même structure de trame et de blocs que le code 0).
4. Rapports de définitions linéaires (critère KG point 3 : au moins 2).
5. Annexe A, mémoire du faible d'un programme d'accumulation à P = 2 : M = T_P × f1 × q × C Mio,
   C = 1 102 500 octets = 1,0514 Mio ; contrôle : redonne tour4.out § 3 pour les programmes de P9.
6. G partielle en R2 : volume d'une capture 2560 × 1440 à 30 i/s (une capture de 120 s dépasse le
   plafond de 7,2 Gio ; durée retenue 60 s).

Usage (depuis ce dossier) : PYTHONIOENCODING=utf-8 python -I -X utf8 tour5.py | tr -d '\\r' > tour5.out
"""
from fractions import Fraction as Fr

KAPPA_G = 0.80
MENU = [("code 0", Fr(1, 3)), ("code 1", Fr(1, 2)), ("code 2", Fr(4, 7)), ("code 3", Fr(2, 3)),
        ("code 4", Fr(3, 4)), ("code 5", Fr(4, 5)), ("code 6", Fr(5, 6)),
        ("1/4 (si A3)", Fr(1, 4)), ("1/6 (si A3)", Fr(1, 6))]
GMI_WEAK = [("÷1,5 flou 0 (R2)", 0.704), ("÷1,5 flou 0,8 (R2)", 0.335),
            ("÷2 flou 0 (R3)", 0.537), ("÷2 flou 0,8 (R3)", 0.203)]
NET_CODE0 = 784.8
NET_DENSE = [("code 3 (sans égaliseur)", 1601.3), ("code 4 (avec égaliseur)", 1791.9)]
THR_WEAK = 1.2 * 100.0
THR_R1 = 1.05 * 1024.0
C_MIO = 1102500 / 2 ** 20


def gmi_min(r):
    return float(r) / KAPPA_G


def main():
    print("# ADR 0013, tour 5 de relecture (décision D-j) : calculs refaits (CALCUL)\n")
    print("## 1. Seuils de GMI de la règle D2.8 (R / GMI <= 0,80) sur le menu")
    for name, r in sorted(MENU, key=lambda x: x[1]):
        print(f"- {name} (R = {float(r):.4f}) : GMI >= {gmi_min(r):.4f}")

    print("\n## 2. P20 : plus haut rendement du menu admis au seul critère R / GMI, faible émulé")
    print("(REJEU NON VALIDÉ ; perte <= 0,1 % supposée suivre R / GMI : HYPOTHÈSE)")
    for label, g in GMI_WEAK:
        ok_ff1 = [(n, r) for n, r in MENU if "si A3" not in n and gmi_min(r) <= g]
        ok_all = [(n, r) for n, r in MENU if gmi_min(r) <= g]
        best_ff1 = max(ok_ff1, key=lambda x: x[1])[0] if ok_ff1 else "aucun"
        best_all = max(ok_all, key=lambda x: x[1])[0] if ok_all else "aucun"
        low = min(ok_all, key=lambda x: x[1])[0] if ok_all else "aucun"
        print(f"- {label}, GMI {g:.3f} : menu FF1 seul -> {best_ff1} ; avec 1/4 et 1/6 -> {best_all}"
              f" (rendement le plus bas admis : {low} ; 0,80 × GMI = {KAPPA_G * g:.4f})")

    print("\n## 3. Seuils de débit de K4 pour un programme 8-MR à deux types (NET D5, D1)")
    print(f"Seuils avec marge : D(faible) >= {THR_WEAK:.1f} Kio/s ; D(R1) >= {THR_R1:.1f} Kio/s")
    robust = [("code 0", NET_CODE0, "MR § 4.2"),
              ("1/4", NET_CODE0 * 0.75, "HYPOTHÈSE proportionnelle"),
              ("1/6", NET_CODE0 * 0.5, "HYPOTHÈSE proportionnelle")]
    for rn, rnet, src in robust:
        f = THR_WEAK / rnet
        for dn, dnet in NET_DENSE:
            d1 = f * rnet + (1 - f) * dnet
            print(f"- robuste {rn} (NET {rnet:.1f}, {src}), dense {dn} : f min = {f:.4f}, "
                  f"D(faible) = {f * rnet:.1f}, D(R1) = {d1:.1f} Kio/s "
                  f"({'>=' if d1 >= THR_R1 else '<'} {THR_R1:.1f})")

    print("\n## 4. Rapports de définitions linéaires (KG point 3 : >= 2)")
    for w in (2560, 1920, 1280):
        print(f"- 3840 / {w} = {3840 / w:.3f}")

    print("\n## 5. Annexe A : mémoire du faible d'un programme d'accumulation à P = 2")
    print(f"C = 1 102 500 octets = {C_MIO:.4f} Mio par état gardé ; M = T_P × f1 × q × C")
    for label, d1, n1, q in (("P9 sans égaliseur", 1513.6, 1601.3, 0.105),
                             ("P9 avec égaliseur", 1693.4, 1791.9, 0.078)):
        f1 = d1 / n1
        m = 20 * f1 * q * C_MIO
        print(f"- {label} : T_P = 20, f1 = {d1} / {n1} = {f1:.4f}, q = {q} : M = {m:.2f} Mio")
    print("(contrôle : tour4.out § 3 donne 2,09 et 1,55 Mio à P = 2 ; la formule (P - 1) × T_P × f1"
          " × q × C n'est écrite que pour P = 2)")

    print("\n## 6. G partielle (branche (ii) de K4) : volume d'une capture R2 (2560 × 1440, 30 i/s)")
    print("images = ceil(s × 30) + 2 ; luminance 8 bits ; plafond 7,2 Gio par capture (ADR D10)")
    for s in (60, 65, 69, 70, 120):
        fr = -(-s * 30 // 1) + 2
        b = 2560 * 1440 * fr
        print(f"- {s} s : {fr} images, {b / 2 ** 30:.2f} Gio ({b / 1e9:.2f} Go)"
              f"{' : au-delà de 7,2 Gio' if b / 2 ** 30 > 7.2 else ''}")
    fr = 120 * 30 + 2
    print(f"- contrôle R3 120 s (1920 × 1080) : {1920 * 1080 * fr / 2 ** 30:.2f} Gio")
    print("Fenêtre utile 60 - 10 = 50 s par capture R2 ; G-R à N <= 6 captures : t95 <= 300 s")


if __name__ == "__main__":
    main()
