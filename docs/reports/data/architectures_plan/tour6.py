"""ADR 0013, tour 6 (orchestrateur) : programme 8-MR que juge la porte K4, par la règle de D3 (8).

CALCUL seulement ; toutes les entrées sont des constantes citées (NET D5 de D1 d'un état de chaque
type, `famille_d1.out` : code 0 784,8 ; code 3 1 601,3 ; code 4 1 791,9 Kio/s ; pour 1/4 et 1/6 :
NET proportionnel au rendement depuis le code 0, HYPOTHÈSE).

Règle de programme (D3 (8), rendue univoque au tour 6) : période p (2 ≤ p ≤ 8), k états robustes
(1 ≤ k < p) ; parmi les couples (p, k) tels que D(faible) ≥ 0,2 × D(R1), on prend la plus petite
part robuste k / p, puis, à égalité, la plus petite période. D(faible) = (k / p) × S_robuste ;
D(R1) = (k / p) × S_robuste + (1 − k / p) × S_dense (le récepteur 4K décode les deux types).
Seuils de K4 : D(faible) ≥ 1,2 × 100 = 120 Kio/s et D(R1) ≥ 1,05 × 1 024 = 1 075,2 Kio/s.

Usage (depuis ce dossier) : PYTHONIOENCODING=utf-8 python -I -X utf8 tour6.py | tr -d '\\r' > tour6.out
"""
from fractions import Fraction as Fr

S_ROBUSTE = [("code 0 (1/3)", 784.8, "REJEU NON VALIDÉ"),
             ("1/4 (si A3)", 784.8 * 3 / 4, "HYPOTHÈSE proportionnelle"),
             ("1/6 (si A3)", 784.8 * 3 / 6, "HYPOTHÈSE proportionnelle")]
S_DENSE = [("code 3, sans égaliseur", 1601.3), ("code 4, avec égaliseur", 1791.9)]
THR_FAIBLE, THR_R1 = 120.0, 1075.2


def programme(s_rob, s_dense):
    """Plus petite part robuste k / p (p ≤ 8) telle que D(faible) ≥ 0,2 × D(R1) ; puis p minimal."""
    best = None
    for p in range(2, 9):
        for k in range(1, p):
            f = Fr(k, p)
            d_faible = float(f) * s_rob
            d_r1 = d_faible + (1 - float(f)) * s_dense
            if d_faible >= 0.2 * d_r1:
                cle = (f, p)
                if best is None or cle < best[0]:
                    best = (cle, p, k, d_faible, d_r1)
    return best


print("# ADR 0013, tour 6 : programme 8-MR de la règle de D3 (8) et seuils de K4 (CALCUL)")
print()
for nom_r, s_rob, nature in S_ROBUSTE:
    for nom_d, s_dense in S_DENSE:
        b = programme(s_rob, s_dense)
        if b is None:
            print(f"- robuste {nom_r} ({s_rob:.1f} Kio/s, {nature}), dense {nom_d} ({s_dense:.1f}) : "
                  "aucun programme de période ≤ 8")
            continue
        _, p, k, d_f, d_1 = b
        ok = d_f >= THR_FAIBLE and d_1 >= THR_R1
        marge = (d_1 / THR_R1 - 1) * 100
        print(f"- robuste {nom_r} ({s_rob:.1f} Kio/s, {nature}), dense {nom_d} ({s_dense:.1f}) : "
              f"période {p}, {k} état(s) robuste(s) (part {k / p:.4f}) ; D(faible) = {d_f:.1f}, "
              f"D(R1) = {d_1:.1f} Kio/s ; rapport {d_f / d_1:.3f} ; seuils de K4 "
              f"{'TENUS' if ok else 'NON TENUS'} (marge sur D(R1) : {marge:+.1f} %)")
print()
print("Lecture : avec le code 0 pour type robuste, la règle donne la période 8 à 3 états robustes ;")
print("avec 1/4, la période 7 à 3 états robustes (dense code 3) ou la période 2 (dense code 4) ;")
print("avec 1/6, D(R1) reste sous 1 075,2 Kio/s : 1/6 ne peut pas être le type robuste d'un signal de G.")
