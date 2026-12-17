"""ADR 0013 et plan, correction après relecture (tour 3) : calculs refaits pour les trois constats
du troisième relecteur. CALCUL seulement (aucune mesure, aucune donnée lue).

1. Séance C0 : bruts gardés en local (étapes en ÉCHEC copiées par `vqremote.sh offload <étape>
   --include-failed`, brut gardé), plafond, place exigée, place libre avant chaque groupe, pic
   des bruts locaux ; place d'une rafale refaite (`--suffix bis`) sous le garde-fou de 8 Gio (règle du plan : 7,90 Gio).
   Volumes : colonne `gib` du plan de C0 et lignes ajoutées (plan § 3.1), en Gio (2^30 octets).
2. 8-IR, programme de l'ADR D3 (8) (lot = mots dont le premier passage remplit un état ; parité
   neuve des lots protégés, part q, portant le rendement cumulé de ρ1 à ρP ; T_P = 20 états, valeur
   fixée par l'ADR, choix écrit d'avance et non une mesure) : latence L = (P − 1) × T_P d'un lot,
   biais de l'ancienne définition du NET D5 d'un récepteur à accumulation (lots émis dans les L
   derniers états de la fenêtre comptés comme perdus, au pire) sur F-t3 (31 s) et sur une capture
   de 120 s, borne L ≤ 0,5 × fenêtre ; débits nominaux f1 = 1 / (1 + q (ρ1 / ρP − 1)),
   D(R1) = f1 × N(ρ1), D(R3) = q × D(R1) ; plus petit ρP compatible avec les seuils de la
   branche 1 de K4 (D(R1) ≥ 0,9 × 1,05 × D(R1, FF1*), FF1* au même code que ρ1 par D2.8, et
   D(R3) ≥ 1,2 × 100 Kio/s), et GMI en R3 que la règle R / GMI ≤ 0,80 exige alors.
   N(ρ1) : NET D5 d'une émission entière au code 3 (1 601,3) ou 4 (1 791,9 Kio/s), MR § 4.2.
   Prédiction P9 au programme de la règle de D3 (8) (q = plus grande part, pas de 0,001, qui garde
   D(R1) ≥ 0,945 × D(R1, FF1*)), au faible ÷2 flou 0 (GMI 0,537, REJEU NON VALIDÉ) sous
   l'HYPOTHÈSE que la famille compatible perd ≤ 0,1 % dès que ρP / GMI ≤ 0,80 (ρP pris à
   0,80 × GMI, grille continue : borne haute), comparée à 8-MR au même D(R1) (type robuste code 0,
   N = 784,8 Kio/s, sans perte à ÷2 flou 0 ; même formule que tour2.py § 3).
3. (5) en coset sur `bin-c2` : bits u par état et par pose de S2 (20 états), ON-D9 et ON-D4.

Usage (depuis ce dossier) : PYTHONIOENCODING=utf-8 python -I -X utf8 tour3.py | tr -d '\\r' > tour3.out
"""
from fractions import Fraction as Fr

GIB = 2 ** 30
GO_GIB = 12e9 / GIB            # plafond des bruts gardés : 12 Go en Gio
FINISH_MARGIN = 2.0            # lab-run.sh l. 763-770 : place exigée par --finish = jeu + 2 Gio
GUARD = 8.0                    # --max-unpulled-gib, défaut de lab-run.sh
GUARD_PLAN = 7.90              # règle du plan : groupe + rafale refaite <= 7,90 Gio (0,10 Gio pour les arrondis de `gib`)
FREE_20261205 = 22984400 / 1048576   # df -Pk /d du 2026-12-05 (Kio -> Gio), relevé du tour 2

GROUPS = [
    ("G1", [("A-m1", 2.89), ("A-m5", 1.28), ("A-m3", 0.72), ("A-m6", 0.32), ("A-d3", 0.75), ("A-d6", 0.33)]),
    ("G2", [("A-d1", 2.98), ("A-d5", 1.33), ("F-m3", 1.80), ("F-z6", 0.80)]),
    ("G3", [("F-r1-c0", 7.20)]),
    ("G4", [("F-r6", 7.20)]),
    ("G5", [("F-t3", 1.80), ("F-z3", 1.80), ("F-z3b", 3.60)]),
    ("G6", [("F-m5", 3.20), ("F-z5", 3.20)]),
    ("G7", [("F-z6b", 1.60), ("A-a2", 0.97)]),
]
CADRAGE_GIB = 32 * 1920 * 1080 / GIB   # --cadrage : 32 images 1920 × 1080, luminance 8 bits


def section1():
    print("## 1. Séance C0 : bruts gardés en local, place, rafales refaites")
    vol = {g: round(sum(v for _, v in st), 2) for g, st in GROUPS}
    big = max(vol.values())
    place = big + FINISH_MARGIN + GO_GIB
    print(f"Volumes des groupes (Gio) : " + " ; ".join(f"{g} {v:.2f}" for g, v in vol.items()))
    print(f"Plafond des bruts gardés en local (étapes en ÉCHEC copiées, brut gardé) : 12 Go = {GO_GIB:.2f} Gio")
    print(f"Place exigée avant la première rafale : plus gros groupe {big:.2f} + {FINISH_MARGIN:.0f} (marge de --finish) "
          f"+ {GO_GIB:.2f} (plafond des bruts gardés) = {place:.2f} Gio (inchangée depuis le tour 2)")
    print(f"Relevé du 2026-12-05 : {FREE_20261205:.2f} Gio libres ; jeu {FREE_20261205 - place:.2f} Gio")
    print(f"Pic des bruts locaux : bruts gardés {GO_GIB:.2f} + groupe en cours {big:.2f} = {GO_GIB + big:.2f} Gio "
          f"({(GO_GIB + big) * GIB / 1e9:.2f} Go)")
    print("Place libre avant chaque groupe si les bruts gardés sont au plafond (rien d'autre n'écrit sur D:) :")
    for g, v in vol.items():
        free = place - GO_GIB
        need = v + FINISH_MARGIN
        print(f"- {g} : libre >= {place:.2f} - {GO_GIB:.2f} = {free:.2f} Gio ; exigé par --finish {v:.2f} + 2 = {need:.2f} Gio : "
              f"{'suffisant' if free + 1e-9 >= need else 'INSUFFISANT'} ; bruts gardés admissibles par la place : "
              f"{min(GO_GIB, place - need):.2f} Gio")
    print(f"Capture de cadrage : 32 images 1920 × 1080 = {CADRAGE_GIB:.3f} Gio ({CADRAGE_GIB * 1024:.0f} Mio)")
    print("Rafale refaite (--suffix bis) : dans le groupe suivant si groupe suivant + rafale <= 7,90 Gio (garde-fou de 8 Gio, 0,10 Gio pour les arrondis de la colonne gib), sinon groupe à elle seule, aussitôt")
    names = [g for g, _ in GROUPS]
    for i, (g, st) in enumerate(GROUPS):
        nxt = names[i + 1] if i + 1 < len(names) else None
        for s, v in st:
            if nxt is None:
                where = f"groupe à elle seule après {g} ({v:.2f} Gio)"
            elif vol[nxt] + v <= GUARD_PLAN + 1e-9:
                where = f"dans {nxt} ({vol[nxt]:.2f} + {v:.2f} = {vol[nxt] + v:.2f} Gio)"
            else:
                where = f"groupe à elle seule ({nxt} + {s} = {vol[nxt] + v:.2f} Gio > 7,90)"
            print(f"- {s} ({g}, {v:.2f} Gio) : {where}")
    print(f"Deux rafales de 7,20 Gio en ÉCHEC gardées : {2 * 7.20:.2f} Gio > {GO_GIB:.2f} : arrêt de la séance "
          f"(une seule de 7,20 Gio laisse {GO_GIB - 7.20:.2f} Gio de bruts gardés possibles en plus)")
    print()


def section2():
    print("## 2. 8-IR : latence, biais de l'ancienne définition du NET D5 en accumulation, débits nominaux")
    tp = 20
    wins = (("F-t3, 31 s", 620), ("capture R3 de 120 s", 2400))
    print(f"T_P = {tp} états (1 s à 20 états/s), fixé par l'ADR D3 (8) ; latence L = (P - 1) × T_P ; P = 2 au registre")
    for p in (2, 3, 4, 5):
        lat = (p - 1) * tp
        parts = [f"{name} ({w} états) : {100 * lat / w:.2f} %" for name, w in wins]
        print(f"- P = {p} : L = {lat} états ({lat / 20:.0f} s) ; part des lots protégés de la fenêtre dont le dernier "
              f"passage tombe après la fin (comptés perdus au pire par l'ancienne définition) : " + " ; ".join(parts))
    for name, w in wins:
        print(f"- borne L <= 0,5 × fenêtre : {name} -> L <= {w // 2} états, soit P <= {w // 2 // tp + 1} à T_P = {tp}")
    print("Nouvelle définition (D1) : pertes comptées sur les seuls lots dont tous les passages prévus sont émis dans la "
          "fenêtre ; débit brut = débit nominal du programme pour ce récepteur : aucun terme en L / fenêtre.")
    print("Débits nominaux : f1 = 1 / (1 + q (ρ1/ρP - 1)) ; D(R1) = f1 N(ρ1) ; D(R3) = q D(R1) (lots protégés décodés)")
    c = 0.9 * 1.05
    d3 = 1.2 * 100.0
    for name, r1, n in (("sans égaliseur, ρ1 = 2/3 (code 3)", Fr(2, 3), 1601.3),
                        ("avec égaliseur, ρ1 = 3/4 (code 4)", Fr(3, 4), 1791.9)):
        qr_max = 1 / c - 1                      # D(R1) >= c N  <=>  q r <= 1/c - 1
        q_min = d3 * (1 + qr_max) / n           # D(R3) = q N / (1 + q r) >= d3 au bord q r = qr_max
        r_max = qr_max / q_min
        rp_min = float(r1) / (1 + r_max)
        print(f"- {name}, N = {n} Kio/s : D(R1) >= {c:.3f} N <=> q (ρ1/ρP - 1) <= {qr_max:.4f} ; D(R3) >= {d3:.0f} "
              f"<=> q >= {q_min:.4f} au bord ; donc ρ1/ρP - 1 <= {r_max:.3f}, ρP >= {rp_min:.4f}, "
              f"GMI(R3) >= ρP / 0,80 = {rp_min / 0.80:.3f}")
    print("Repères : GMI du faible émulé ÷2 flou 0 : 0,537 ; ÷2 flou 0,8 : 0,203 (REJEU NON VALIDÉ, MR § 4.2)")
    n0 = 784.8
    for name, r1, n in (("sans égaliseur, ρ1 = 2/3 (code 3)", Fr(2, 3), 1601.3),
                        ("avec égaliseur, ρ1 = 3/4 (code 4)", Fr(3, 4), 1791.9)):
        for gmi, lab in ((0.537, "÷2 flou 0"), (0.203, "÷2 flou 0,8")):
            rp = 0.80 * gmi
            if rp < 1 / 6:
                print(f"- P9, {name}, {lab} : ρP <= 0,80 × {gmi} = {rp:.4f} < 1/6 (mot mère) : aucun programme "
                      "(et aucun programme 8-MR non plus, tour2.out § 3)")
                continue
            r = float(r1) / rp - 1
            q = int((1 / c - 1) / r * 1000 + 1e-9) / 1000
            if q <= 0:
                print(f"- P9, {name}, {lab} : aucun programme (q < 0,001)")
                continue
            d1 = n / (1 + q * r)
            d3 = q * d1
            f = (n - d1) / (n - n0)
            mr3 = f * n0
            print(f"- P9, {name}, {lab} : ρP <= {rp:.4f}, ρ1/ρP - 1 = {r:.4f}, q = {q:.3f} ; D(R1) = {d1:.1f}, "
                  f"D(R3) = {d3:.1f} Kio/s (seuil 120 : {'atteint' if d3 >= 120 else 'NON atteint'}) ; "
                  f"8-MR au même D(R1) : part robuste {f:.4f}, D(R3) = {mr3:.1f} ; rapport {d3 / mr3:.2f} (seuil 2 × 1,2 = 2,4)")
    print()


def section3():
    print("## 3. (5) en coset sur bin-c2 : bits u par état et par pose de S2")
    cells = 1400 * 800 * 63 // 64     # zone FF1 (M = 20), pilotes 1/64 : 1 102 500 cellules (ADR D1)
    for name, n in (("ON-D9", 9), ("ON-D4", 4)):
        per_state = cells // n
        print(f"- {name} : {cells} cellules / {n} = {per_state} bits u par état ; 20 états par pose : {20 * per_state} bits u "
              f"({20 * per_state / 8 / 1024:.0f} Kio codés par pose et par condition)")
    print()


def main():
    print("# ADR 0013, tour 3 de relecture : calculs refaits (CALCUL)")
    print()
    section1()
    section2()
    section3()


if __name__ == "__main__":
    main()
