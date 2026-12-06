"""ADR 0013 et plan, correction après relecture (tour 4) : calculs refaits pour les quatre constats
du quatrième relecteur. CALCUL seulement (aucune mesure, aucune donnée lue).

1. Séance C0 : reprises des rafales en ÉCHEC sous la règle CUMULATIVE du plan § 2 (le groupe qui
   reçoit des reprises, plus toutes ces reprises, <= 7,90 Gio ; les reprises en trop forment
   aussitôt un ou plusieurs groupes à elles seules, <= 7,90 Gio chacun, dans l'ordre de capture) ;
   contre-exemples de l'ancienne règle rafale par rafale (tour3.out § 1) ; calcul pour chaque
   rafale seule et pour chaque PAIRE de rafales en ÉCHEC d'un même groupe ; bornes des bruts
   locaux et place exigée (plus grosse étape + 2 Gio + 12 Go, `--finish` contrôlant la place étape
   par étape, `lab-run.sh` l. 763-770, et déchargeant chaque étape valide avant la suivante).
   Volumes : colonne `gib` du plan de C0 et lignes ajoutées (plan § 3.1), en Gio (2^30 octets).
2. Programme d'accumulation (8-IR, couches robustes accumulées) : débits nominaux
   f1 = 1 / (1 + q (ρ1 / ρP - 1)), D(R1) = f1 N(ρ1), D(R3) = q D(R1) ; à q = 1 (règle des couches,
   ADR D3 (8)), f1 = ρP / ρ1 et D(R1) = N(ρP) : le programme vaut, en débit nominal, un code unique
   au rendement ρP ; pour tout q, il vaut le partage du temps entre les codes ρ1 et ρP (identité
   vérifiée en fractions exactes, et sur les programmes de P9 de tour3.out § 2).
3. Mémoire du récepteur faible de 8-IR au programme de l'ADR D3 (8) : valeurs souples des lots
   protégés qui attendent leurs passages suivants, M = (P - 1) × T_P × f1 × q × C Mio, C = 1 102 500
   cellules par état × 1 octet = 1,0514 Mio (MRD : « 1,05 Mio de LLR par état gardé ») ; programmes
   de P9 (tour3.out § 2) à P = 2 (registre), 3 et 4 (information) ; ancienne valeur (accumulation sur
   tout le fichier, proposition « information » § 2.3 : 19 à 51 octets par octet) pour 24 Mio.

Usage (depuis ce dossier) : PYTHONIOENCODING=utf-8 python -I -X utf8 tour4.py | tr -d '\\r' > tour4.out
"""
from fractions import Fraction as Fr
from itertools import combinations

GIB = 2 ** 30
GO_GIB = 12e9 / GIB            # plafond des bruts gardés : 12 Go en Gio
FINISH_MARGIN = 2.0            # lab-run.sh l. 763-770 : place exigée par --finish = jeu + 2 Gio
GUARD_PLAN = 7.90              # règle du plan : groupe + reprises <= 7,90 Gio (0,10 Gio pour les arrondis de `gib`)

GROUPS = [
    ("G1", [("A-m1", 2.89), ("A-m5", 1.28), ("A-m3", 0.72), ("A-m6", 0.32), ("A-d3", 0.75), ("A-d6", 0.33)]),
    ("G2", [("A-d1", 2.98), ("A-d5", 1.33), ("F-m3", 1.80), ("F-z6", 0.80)]),
    ("G3", [("F-r1-c0", 7.20)]),
    ("G4", [("F-r6", 7.20)]),
    ("G5", [("F-t3", 1.80), ("F-z3", 1.80), ("F-z3b", 3.60)]),
    ("G6", [("F-m5", 3.20), ("F-z5", 3.20)]),
    ("G7", [("F-z6b", 1.60), ("A-a2", 0.97)]),
]
VOL = {g: round(sum(v for _, v in st), 2) for g, st in GROUPS}
NAMES = [g for g, _ in GROUPS]


def place_reprises(i, failed):
    """Règle cumulative : `failed` = rafales en ÉCHEC du groupe i, dans l'ordre de capture.
    Rend (reçues par le groupe suivant, groupes de reprises formés aussitôt, volume du groupe suivant)."""
    nxt = NAMES[i + 1] if i + 1 < len(NAMES) else None
    base = VOL[nxt] if nxt else 0.0
    inside, extra = [], []
    tot = base
    for s, v in failed:
        if nxt and tot + v <= GUARD_PLAN + 1e-9:
            inside.append((s, v))
            tot += v
        else:
            extra.append((s, v))
    groups, cur, cv = [], [], 0.0
    for s, v in extra:                      # reprises en trop : groupes de <= 7,90 Gio, ordre de capture
        if cur and cv + v > GUARD_PLAN + 1e-9:
            groups.append((cur, cv))
            cur, cv = [], 0.0
        cur.append(s)
        cv += v
    if cur:
        groups.append((cur, cv))
    return nxt, inside, groups, tot


def fmt(i, failed):
    nxt, inside, groups, tot = place_reprises(i, failed)
    parts = []
    if groups:
        parts.append("aussitôt, groupe(s) de reprises : " + " ; ".join(
            f"{' + '.join(c)} ({v:.2f} Gio)" for c, v in groups))
    if nxt:
        add = " + ".join(f"{v:.2f}" for _, v in inside)
        parts.append(f"{nxt} : {VOL[nxt]:.2f}{(' + ' + add) if add else ''} = {tot:.2f} Gio"
                     + (f" (reçoit {', '.join(s for s, _ in inside)})" if inside else " (ne reçoit rien)"))
    return " ; puis ".join(parts)


def section1():
    print("## 1. Séance C0 : reprises sous la règle cumulative, bornes, place")
    print(f"Volumes des groupes (Gio) : " + " ; ".join(f"{g} {v:.2f}" for g, v in VOL.items()))
    print("Ancienne règle (rafale par rafale, tour3.out § 1) : contre-exemples")
    print(f"- F-m5 et F-z5 (G6) en ÉCHEC, chacune admise dans G7 : {VOL['G7']:.2f} + 3.20 + 3.20 = "
          f"{VOL['G7'] + 6.40:.2f} Gio > 8 : la seconde reprise serait refusée en code 27")
    print(f"- A-m3 et A-d3 (G1) en ÉCHEC, chacune admise dans G2 : {VOL['G2']:.2f} + 0.72 + 0.75 = "
          f"{VOL['G2'] + 1.47:.2f} Gio > 8")
    print("Règle cumulative : le groupe suivant plus toutes les reprises qu'il reçoit <= 7,90 Gio ; les reprises en "
          "trop forment aussitôt (avant le groupe suivant) un ou plusieurs groupes de <= 7,90 Gio, ordre de capture")
    print("Une rafale en ÉCHEC :")
    for i, (g, st) in enumerate(GROUPS):
        for s, v in st:
            print(f"- {s} ({g}, {v:.2f}) : {fmt(i, [(s, v)])}")
    print("Deux rafales en ÉCHEC dans un même groupe (toutes les paires) :")
    big = 0.0
    for i, (g, st) in enumerate(GROUPS):
        for a, b in combinations(st, 2):
            nxt, inside, groups, tot = place_reprises(i, [a, b])
            big = max([big, tot] + [v for _, v in groups])
            print(f"- {a[0]} + {b[0]} ({g}) : {fmt(i, [a, b])}")
    worst = 0.0
    for i, (g, st) in enumerate(GROUPS):
        for k in range(1, len(st) + 1):
            for sub in combinations(st, k):
                nxt, inside, groups, tot = place_reprises(i, list(sub))
                worst = max([worst, tot] + [v for _, v in groups])
    print(f"Plus gros groupe formé (paires) : {big:.2f} Gio ; sur toutes les parties de chaque groupe : {worst:.2f} Gio "
          f"(<= 7,90 par construction)")
    steps = [v for _, st in GROUPS for _, v in st]
    step = max(steps)
    print(f"Borne (ii) des bruts locaux à tout instant : bruts gardés {GO_GIB:.2f} + groupe en cours (reprises comprises) "
          f"<= 7,90 = {GO_GIB + GUARD_PLAN:.2f} Gio ({(GO_GIB + GUARD_PLAN) * GIB / 1e9:.2f} Go) ; "
          f"l'ancienne borne {GO_GIB:.2f} + 7,20 = {GO_GIB + 7.20:.2f} ne tenait pas (G2 + A-d3 : {GO_GIB:.2f} + "
          f"{VOL['G2'] + 0.75:.2f} = {GO_GIB + VOL['G2'] + 0.75:.2f})")
    place = step + FINISH_MARGIN + GO_GIB
    print(f"Place exigée : plus grosse étape {step:.2f} + {FINISH_MARGIN:.0f} + {GO_GIB:.2f} = {place:.2f} Gio "
          f"(même valeur qu'au tour 3 : le plus gros groupe de C0 est une étape seule)")
    print(f"Avant le rapatriement de chaque étape, bruts locaux <= bruts gardés à la fermeture du groupe <= {GO_GIB:.2f} "
          f"(étapes valides déchargées une à une) ; libre >= {place:.2f} - {GO_GIB:.2f} = {place - GO_GIB:.2f} Gio "
          f">= plus grosse étape + 2 = {step + FINISH_MARGIN:.2f} : {'suffisant' if place - GO_GIB + 1e-9 >= step + 2 else 'INSUFFISANT'}")
    print("Si les bruts gardés dépassent 11,18 Gio au cours d'un groupe, `--finish` peut refuser un rapatriement faute "
          "de place (code 1, jeu laissé sur le téléphone, rien de perdu) et la séance s'arrête au `gardes` de `fin`")
    for name, s in (("séance G (capture R3 de 120 s)", 6.96), ("S1 (rafale R1 d'une pose)", 3.72)):
        print(f"- {name} : {s:.2f} + 2 + {GO_GIB:.2f} = {s + 2 + GO_GIB:.2f} Gio")
    print()


def section2():
    print("## 2. Programme d'accumulation : débits nominaux, q = 1, équivalence au partage du temps")
    print("f1 = 1 / (1 + q (ρ1/ρP - 1)) ; D(R1) = f1 N(ρ1) ; D(R3) = q D(R1) ; N(ρ) proportionnel à ρ (même surface, "
          "même cadence) : N(ρP) = N(ρ1) ρP / ρ1")
    ok = True
    for r1, rp in ((Fr(2, 3), Fr(43, 100)), (Fr(3, 4), Fr(1, 3)), (Fr(1, 2), Fr(1, 4)), (Fr(5, 6), Fr(1, 6))):
        f1 = 1 / (1 + (r1 / rp - 1))
        ok &= f1 == rp / r1
        print(f"- q = 1, ρ1 = {r1}, ρP = {rp} : f1 = {f1} = ρP/ρ1 ({f1 == rp / r1}) ; D(R1) = D(R3) = N(ρ1) × {f1} = N(ρP)")
    print(f"Identité q = 1 vérifiée : {ok}")
    n = Fr(1)
    ok = True
    for r1, rp, q in ((Fr(2, 3), Fr(4296, 10000), Fr(105, 1000)), (Fr(3, 4), Fr(4296, 10000), Fr(78, 1000)),
                      (Fr(2, 3), Fr(1, 3), Fr(1, 2))):
        r = r1 / rp - 1
        d1 = n / (1 + q * r)
        d3 = q * d1
        np_ = n * rp / r1
        a = (d1 - np_) / (n - np_)          # part du temps au code ρ1 qui donne le même D(R1)
        d3_ts = (1 - a) * np_
        ok &= d3_ts == d3
        print(f"- ρ1 = {r1}, ρP = {float(rp):.4f}, q = {float(q):.3f} : IR D(R1) = {float(d1):.5f} N, D(R3) = {float(d3):.5f} N ; "
              f"partage du temps ρ1 / ρP au même D(R1) (part {float(a):.5f} au code ρ1) : D(R3) = {float(d3_ts):.5f} N")
    print(f"Identité IR = partage du temps des codes ρ1 et ρP (débits nominaux) : {ok}")
    print("Conséquence : le programme n'apporte rien en débit nominal sur un code unique ou un partage du temps aux "
          "mêmes rendements ; son effet propre ne peut venir que de la diversité des passages (états et positions "
          "différents) et de la grille de rendements, et il n'est jugé qu'en REJEU (A3, A6)")
    print()


def section3():
    print("## 3. Mémoire du faible de 8-IR au programme de l'ADR D3 (8)")
    cells = 1400 * 800 * 63 // 64
    c = cells / 2 ** 20
    tp = 20
    print(f"C = {cells} cellules × 1 octet = {c:.4f} Mio par état ; T_P = {tp} états")
    print("M = (P - 1) × T_P × f1 × q × C (lots protégés en attente de leurs passages suivants), indépendante de la "
          "taille du fichier ; plus au plus 2 états de travail (régime M0) : 2 × C = " f"{2 * c:.2f} Mio")
    progs = (("sans égaliseur (ρ1 = 2/3, q = 0,105)", 1513.6, 1601.3, 0.105),
             ("avec égaliseur (ρ1 = 3/4, q = 0,078)", 1693.4, 1791.9, 0.078))
    for name, d1, n, q in progs:
        f1 = d1 / n
        for p in (2, 3, 4):
            m = (p - 1) * tp * f1 * q * c
            tag = "registre" if p == 2 else "information"
            print(f"- P9 {name}, P = {p} ({tag}) : f1 = {d1} / {n} = {f1:.4f} ; M = {p - 1} × {tp} × {f1:.4f} × {q} × "
                  f"{c:.4f} = {m:.2f} Mio")
    print("Couche robuste accumulée (règle des couches, q = 1, part s des cellules de l'état) : "
          "M = (P - 1) × T_P × (ρP/ρ1) × s × C <= (P - 1) × T_P × C = " f"{tp * c:.1f} Mio à P = 2")
    for o in (19, 51):
        print(f"- ancienne valeur (accumulation sur tout le fichier) : {o} octets par octet × 24 Mio = {o * 24} Mio ; "
              f"fichier maximal pour 1 Gio : {int(1024 / o)} Mio")
    print(f"Avec l'ancienne valeur, K13 aurait abandonné 8-IR pour 24 Mio dès 51 octets par octet : {51 * 24} Mio > 1 024")
    print()


def main():
    print("# ADR 0013, tour 4 de relecture : calculs refaits (CALCUL)")
    print()
    section1()
    section2()
    section3()


if __name__ == "__main__":
    main()
