# -*- coding: utf-8 -*-
"""CALCUL du plan d'évaluation du partage entre voies robustes et voies rapides
(`docs/reports/PARTAGE_flux_plan.md`, ligne REC-PART-01 ; arbitrage du 2026-12-06 § 4).

Python standard seulement, aucune lecture de capture, aucune mesure. Étiquette de toutes les
sorties : CALCUL (arithmétique sur la géométrie, les codes et la table de programme du produit),
avec les HYPOTHÈSES écrites à côté de chaque section.

Géométrie, table des codes et NET D5 recopiés de
`docs/reports/data/architectures_plan/apres_c0_ff1h_programmes.py` (fonctions `axis_pilots`,
`grid`, `capacity`, `net`), elles-mêmes contrôlées contre `crates/fast/src/layout.rs`,
`crates/fast/src/ff1/geometry.rs` et `crates/softfec/src/code.rs` (FF1_CODES, l. 65-68) ; les
mêmes contrôles sont refaits au § 1 (assertions). Contrôle de validité du format ajouté
(`Ff1Format::validate_in`, geometry.rs l. 165-167 : 6 ≤ M ≤ 64, L ≥ 84·M, H ≥ 30·M ; module
par défaut `Ff1Format::default_for`, geometry.rs l. 130-138). Règle de disposition de la table T
recopiée de `dispose` (`crates/fast/src/ff1/program.rs` l. 226-294) et contrôlée contre les
vecteurs des tests du même fichier (l. 505-535). NET D5 : ADR 0013 D1 (ε = 10 % fixe, 0,998).

Usage (depuis ce dossier ou d'ailleurs) :
    python -I -B -X utf8 plan_grille.py > plan_grille.out
"""
import math
import sys
from fractions import Fraction

sys.stdout.reconfigure(encoding="utf-8", newline="\n")

# --- Géométrie et codes (copie de apres_c0_ff1h_programmes.py) -------------------------------
PILOT = 8
# code : (longueur n en cellules binaires, rendement a/b, symboles RaptorQ par bloc m)
CODES = {0: (18720, 1, 3, 3), 1: (16576, 1, 2, 4), 2: (18088, 4, 7, 5), 3: (18576, 2, 3, 6)}
RATE = {k: v[1] / v[2] for k, v in CODES.items()}
MIN_MODULE, MAX_MODULE, DEFAULT_MODULE = 6, 64, 20  # geometry.rs l. 40, 42, 51


def format_valide(w, h, m):
    """Contrôle de `Ff1Format::validate_in` sur l'écran et le module (geometry.rs l. 155-167) ;
    le refus « aucun bloc » (NoBlock, l. 179-180) se lit dans B = 0, type par type."""
    return MIN_MODULE <= m <= MAX_MODULE and w >= 84 * m and h >= 30 * m


def default_for(w, h):
    """`Ff1Format::default_for` (geometry.rs l. 130-138)."""
    return max(min(w // 84, h // 30, DEFAULT_MODULE), MIN_MODULE)


def axis_pilots(n, p=PILOT):
    return 0 if n <= p // 2 else (n - p // 2 - 1) // p + 1


def grid(w, h, m, c):
    assert format_valide(w, h, m), ("format refusé", w, h, m)
    zw, zh = w - 20 * m, h - 20 * m
    cols, rows = zw // c, zh // c
    pil = axis_pilots(cols) * axis_pilots(rows)
    return cols, rows, pil, cols * rows - pil


def capacity(w, h, m, c, code):
    cols, rows, pil, d = grid(w, h, m, c)
    n, a, b, mm = CODES[code]
    blocks = d // n if d > 0 else 0
    sym = blocks * mm - 1 if blocks else 0
    return {"cells": d, "pilots": pil, "blocks": blocks, "pad": d - blocks * n, "m": mm,
            "sym": sym}


def net(sym, f, eps=0.10):
    """NET D5 en Kio/s pour `sym` symboles de 256 octets par état et `f` états par seconde."""
    return sym * 256 * f / (1 + eps) * 0.998 / 1024


def plein(w, h, m, c, code, f):
    return net(capacity(w, h, m, c, code)["sym"], f)


def out(s=""):
    print(s)


def fr(x, nd=1):
    """Nombre à la française : virgule décimale, espace simple des milliers."""
    s = f"{x:,.{nd}f}"
    return s.replace(",", " ").replace(".", ",")


# --- Table T des programmes (copie de `dispose`, program.rs l. 226-294) ----------------------
def dispose(counts):
    p = sum(counts)
    slot = [None] * p
    order = sorted(range(len(counts)), key=lambda t: (counts[t], t))
    for idx, t in enumerate(order):
        k = counts[t]
        if idx + 1 == len(order):
            slot = [t if s is None else s for s in slot]
            break
        taken = [r for r in range(p) if slot[r] is not None]
        best = None  # (distance, o)
        for o in range(-(-p // k)):
            xs = [(o + j * p // k) % p for j in range(k)]
            if all(slot[x] is None for x in xs):
                score = min((min((x - r) % p, (r - x) % p) for x in xs for r in taken), default=p)
                if best is None or score > best[0]:
                    best = (score, o)
        if best is not None:
            for j in range(k):
                slot[(best[1] + j * p // k) % p] = t
            continue
        fallback = None
        for o in range(-(-p // k)):
            trial = slot[:]
            cost = 0
            for j in range(k):
                x = o + j * p // k
                d = 0
                while d < p and trial[(x + d) % p] is not None:
                    d += 1
                trial[(x + d) % p] = t
                cost += d
            if fallback is None or cost < fallback[0]:
                fallback = (cost, trial)
        slot = fallback[1]
    return slot


def programme(texte):
    """Texte `--program` → (types, comptes, table T)."""
    types, counts = [], []
    for e in texte.split(","):
        ty, k = e.split("x")
        types.append(ty)
        counts.append(int(k))
    return types, counts, dispose(counts)


def residus(texte, ty):
    types, _, slots = programme(texte)
    t = types.index(ty)
    return [r for r, s in enumerate(slots) if s == t]


def vus(slots_type, p, a, b, c=4):
    """Part des états d'un type vus par une caméra à fc i/s face à f états/s, f / fc = a / b
    (fraction réduite, a divise p). HYPOTHÈSE : prise instantanée, l'image i voit l'état
    ⌊i·a/b + ψ⌋, ψ uniforme sur [0, a) (compteur initial tiré par l'émetteur) ; le motif ne
    change qu'aux multiples de 1/b, d'où un échantillon exact au milieu de chacun des a·b·c
    sous-intervalles de longueur 1/(b·c). Le compteur d'états avance de 1 par état et p divise
    2³² (program.rs l. 419-422 et test l. 716-735) : le résidu suit le compteur sans saut. Rend
    (min, max, moyenne) sur les phases de la part des états du type vus au moins une fois."""
    assert p % a == 0
    k = len(slots_type)
    cible = set(slots_type)
    parts = []
    for j in range(a * b * c):  # ψ = (2j + 1) / (2·b·c)
        vu = set()
        for i in range(b * p):  # b·p images = a·p états = a cycles de la table
            n = (2 * c * i * a + 2 * j + 1) // (2 * b * c)
            vu.add(n % p)
        parts.append(len(cible & vu) / k)
    return min(parts), max(parts), sum(parts) / len(parts)


# --- § 1 Contrôles ---------------------------------------------------------------------------
out("§ 1 Contrôles (mêmes assertions que apres_c0_ff1h_programmes.py § 1, plus le format et la table T)")
attendu = [(20, 0, 1102500, 58, 16740, 173), (20, 1, 1102500, 66, 8484, 263),
           (20, 2, 1102500, 60, 17220, 299), (12, 0, 1282050, 68, 9090, 203),
           (12, 1, 1282050, 77, 5698, 307), (20, 3, 1102500, 59, 6516, 353),
           (12, 3, 1282050, 69, 306, 413)]
for m, code, d, b, pad, sym in attendu:
    k = capacity(3200, 2000, m, 2, code)
    assert (k["cells"], k["blocks"], k["pad"], k["sym"]) == (d, b, pad, sym), (m, code, k)
out("  table D4 de l'ADR 0012 (3200 × 2000, cellule de 2 px, M = 20 et 12) : OK")
assert grid(3200, 2000, 20, 3)[3] == 489450
out("  cellule de 3 px, M = 20 : 489 450 cellules de données (layout.rs) : OK")
assert grid(3200, 2000, 20, 8)[3] == 68900 and grid(3200, 2000, 20, 4)[3] == 275650
out("  cellules de 8 et 4 px, M = 20 : 68 900 et 275 650 cellules (FF1_A5_types_meles.md § 4) : OK")
assert grid(1920, 1080, 20, 8)[3] == 15886
out("  1920 × 1080, M = 20, cellule de 8 px : 15 886 cellules < 16 576 (ADR 0012 § 6 bis) : OK")
NSTAR = net(capacity(3200, 2000, 20, 2, 3)["sym"], 20.0)
assert abs(NSTAR - 1601.3) < 0.05
out(f"  NET* = NET D5 plein temps de c2:3, 20 états/s : {fr(NSTAR)} Kio/s (ADR 0013 D-k7 : 1 601,3) : OK")
n80 = net(capacity(3200, 2000, 20, 8, 0)["sym"], 20.0)
out(f"  c8:0 plein temps : {fr(n80)} Kio/s (ADR 0015 CU-5 : « environ 36,2 ») ; "
    f"× 5/16 = {fr(n80 * 5 / 16)} Kio/s (G-C, ADR 0013 Rév. d : 11,3)")
assert abs(n80 * 5 / 16 - 11.3) < 0.06
assert 1102500 // 9 == 122500 and 1102500 // 4 == 275625
out("  bits u par état : ON-D9 122 500, ON-D4 275 625 (ADR 0013 D3 (5)) : OK")
# Validité du format (geometry.rs l. 165-167) et module par défaut (l. 130-138).
assert format_valide(3200, 2000, 20) and format_valide(1920, 1080, 20)
assert not format_valide(1280, 720, 20) and not format_valide(1280, 720, 16)
assert format_valide(1280, 720, 15) and format_valide(1280, 720, 12)
assert not format_valide(640, 480, 20) and not format_valide(640, 480, 12)
assert not format_valide(640, 480, 8) and format_valide(640, 480, 7)
assert default_for(3200, 2000) == 20 and default_for(1920, 1080) == 20
assert default_for(1280, 720) == 15 and default_for(640, 480) == 7
out("  format (geometry.rs l. 165-167 : L ≥ 84·M, H ≥ 30·M) : 1280 × 720 refusé à M = 20 et 16, "
    "admis à M ≤ 15 ; 640 × 480 refusé à M ≥ 8 : OK")
out("  default_for (geometry.rs l. 130-138) : 3200 × 2000 → 20 ; 1920 × 1080 → 20 ; "
    "1280 × 720 → 15 ; 640 × 480 → 7 : OK")
# Table T contre les vecteurs des tests de program.rs (l. 505-535).
TABLES = {
    "c2:3x10,c2:0x6": "c2:0 c2:3 c2:0 c2:3 c2:3 c2:0 c2:3 c2:3 c2:0 c2:3 c2:0 c2:3 c2:3 c2:0 c2:3 c2:3",
    "c2:3x4,c2:2x3,c4:3x4,c8:0x5":
        "c2:2 c4:3 c8:0 c2:3 c4:3 c2:2 c8:0 c2:3 c4:3 c8:0 c2:2 c2:3 c4:3 c8:0 c8:0 c2:3",
    "c2:3x12,c2:0x4": "c2:0 c2:3 c2:3 c2:3 c2:0 c2:3 c2:3 c2:3 c2:0 c2:3 c2:3 c2:3 c2:0 c2:3 c2:3 c2:3",
    "c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1":
        "c4:3 c3:3 c2:3 c2:3 c12:3 c2:3 c3:3 c2:3 c8:3 c2:3 c2:3 c3:3 c2:3 c2:3 c2:3 c2:3",
}
for texte, attendue in TABLES.items():
    types, _, slots = programme(texte)
    assert " ".join(types[s] for s in slots) == attendue, texte
assert residus("c2:3x4,c2:2x3,c4:3x4,c8:0x5", "c8:0") == [2, 6, 9, 13, 14]
assert residus("c2:3x10,c2:0x6", "c2:0") == [0, 2, 5, 8, 10, 13]
out("  table T (dispose, program.rs l. 226-294) contre les vecteurs G-A, G-C, P-A, P-C des tests "
    "(program.rs l. 505-535) : OK")
# Battement : P-A à 15 i/s face à 20 états/s, type robuste aux résidus 0, 4, 8, 12, jamais vu à
# certaines phases (TEST du dépôt apps/cli/tests/ff1h_e2e.rs l. 798-846, non relancé ici).
mn, mx, my = vus(residus("c2:3x12,c2:0x4", "c2:0"), 16, 4, 3)
assert mn == 0.0 and mx == 1.0 and abs(my - 0.75) < 1e-9
out("  battement P-A (c2:3x12,c2:0x4) à 15 i/s face à 20 états/s : robuste vu 0 % à certaines "
    "phases, 100 % à d'autres, 75 % en moyenne (cohérent avec le TEST ff1h_e2e.rs l. 798-846) : OK")
out()

# --- § 2 Capacité par type et par émetteur ---------------------------------------------------
ECRANS = [
    (3200, 2000, "EU-REF (écran actuel)", [20, 12]),
    (1920, 1080, "écran 1920 × 1080", [20, 12]),
    (1280, 720, "émetteur minimal (écran natif ou fenêtre de 1280 × 720 px physiques)",
     [20, 15, 12]),
    (640, 480, "compatibilité expérimentale 640 × 480", [20, 12, 7, 6]),
]
CELLS = [2, 3, 4, 6, 8, 12]
out("§ 2 Capacité par état et NET D5 plein temps, par type (cellule, code), émetteur et module M")
out("   D : cellules de données ; B : blocs LDPC par état ; NET20 / NET10 : NET D5 plein temps à")
out("   20 états/s (tenue 6 à 120 Hz) et à 10 états/s (tenue 6 à 60 Hz ; tenue 3 refusée par")
out("   apps/desktop/src/fast_args.rs l. 385-390) ; f_min : part de surface minimale pour qu'une")
out("   classe de ce type porte UN bloc par état en allocation spatiale (n / D), « > 1 » : jamais.")
out("   M par défaut de l'émetteur de bureau : 20 (fast_args.rs l. 505), refus explicite si l'écran")
out("   est trop petit (l. 535-539) ; plus grand M admis par le format : default_for.")
out("   Verrouillage à M ≠ 20 : NOT RUN (CAPACITE_budget.md § 7.1 pour M = 12) ; donné pour mémoire.")
for w, h, nom, modules in ECRANS:
    for m in modules:
        etiquette = " (default_for)" if m == default_for(w, h) else ""
        if not format_valide(w, h, m):
            out(f"  {nom}, {w} × {h}, M = {m} : REFUSÉ par le format (L < 84·M ou H < 30·M, "
                f"geometry.rs l. 165-167) ; aucune capacité")
            continue
        out(f"  {nom}, {w} × {h}, M = {m}{etiquette} (zone {w - 20 * m} × {h - 20 * m} px)")
        for c in CELLS:
            cols, rows, pil, d = grid(w, h, m, c)
            parts = []
            for code in range(4):
                k = capacity(w, h, m, c, code)
                n = CODES[code][0]
                fmin = n / d if d > 0 else float("inf")
                fm = "> 1" if fmin > 1 else f"{fr(100 * fmin, 1)} %"
                parts.append(f"c{c}:{code} B={k['blocks']} NET20={fr(net(k['sym'], 20.0))} "
                             f"NET10={fr(net(k['sym'], 10.0))} f_min={fm}")
            out(f"    c={c:2d} px, D={d:>9,}".replace(",", " ") + " : " + " | ".join(parts))
out()

# --- § 3 Grille temporelle représentable -----------------------------------------------------
GRILLE = [5, 10, 15, 20, 25, 30]
PERIODES = [16, 32, 64]  # crates/fast/src/ff1/program.rs l. 34
out("§ 3 Grille minimale de l'arbitrage § 4 (« notamment ») en multiplexage temporel : parts k / p")
out("   représentables (p ∈ {16, 32, 64}, program.rs l. 34 ; 1 ≤ k ≤ p − 1 pour deux types)")


def candidats(x):
    cands = []
    for p in PERIODES:
        for k in (math.floor(x * p / 100), math.ceil(x * p / 100)):
            if 1 <= k <= p - 1:
                cands.append((abs(k / p - x / 100), p, k))
    return sorted(set(cands))


CHOIX = {}
for x in GRILLE:
    cands = candidats(x)
    best = cands[0]
    CHOIX[x] = (best[2], best[1])
    txt = " ; ".join(f"{k}/{p} = {fr(100 * k / p, 2)} %" for _, p, k in cands)
    out(f"  {x:2d} % : retenu {best[2]}/{best[1]} = {fr(100 * best[2] / best[1], 3)} % "
        f"(écart {fr(100 * (best[2] / best[1] - x / 100), 3)} point) ; candidats : {txt}")
out()

# --- § 4 Multiplexage temporel à deux types sur EU-REF --------------------------------------
DMIN = 1.25 * 2 * 256 / 60  # D-k7 (iii) : 10,67 Kio/s
assert abs(DMIN - 10.6667) < 1e-3
ROBUSTES = [(2, 0), (3, 0), (4, 0), (4, 3), (6, 0), (8, 0), (12, 0)]


def table_temporelle(w, h, m, f, dense, robustes, titre):
    nd = plein(w, h, m, dense[0], dense[1], f)
    out(titre)
    out(f"   type dense c{dense[0]}:{dense[1]}, NET plein temps {fr(nd)} Kio/s = NET* de la ligne")
    out("   HYPOTHÈSES : le fort admet les deux types ; le faible n'admet que le type robuste et voit")
    out("   tous ses états ; admission D-k2 NON calculée ici (elle dépend de la prise) ;")
    out("   D(fort) = (1 − s)·N_dense + s·N_rob ; D(faible) = s·N_rob ; S = 1 − D(fort) / N_dense")
    out("   = s·(1 − N_rob / N_dense) (relation de CU-5) ; η_faible = s ; P = D(fort) / D(faible) ;")
    out("   durée = 1,25 × F / D(faible) (règle D-k6) pour F = 1 Mio et 4 Mio ; « < D_min » : sous")
    out("   10,67 Kio/s (D-k7 (iii)).")
    for rc, rk in robustes:
        nr = plein(w, h, m, rc, rk, f)
        if nr <= 0:
            out(f"  robuste c{rc}:{rk} : aucun bloc par état sur cet écran (non émissible sous cette forme)")
            continue
        smin = DMIN / nr
        kmin = math.ceil(smin * 64)
        hors = " ; hors de la grille" if smin > 0.30 else ""
        out(f"  robuste c{rc}:{rk} : NET plein temps {fr(nr)} Kio/s ; part minimale pour D_min : "
            f"{fr(100 * smin, 2)} % ({kmin}/64 si ≤ 64){hors}")
        for x in GRILLE:
            k, p = CHOIX[x]
            s = k / p
            dfo = (1 - s) * nd + s * nr
            dfa = s * nr
            S = 1 - dfo / nd
            P = dfo / dfa
            t1 = 1.25 * 1024 / dfa
            t4 = 1.25 * 4096 / dfa
            flag = " < D_min" if dfa < DMIN else ""
            out(f"    {x:2d} % ({k}/{p}) : D(fort) {fr(dfo)} ; D(faible) {fr(dfa, 2)}{flag} ; "
                f"S {fr(100 * S, 2)} % ; P {fr(P, 1)} ; 1 Mio {fr(t1, 0)} s ; 4 Mio {fr(t4, 0)} s")
    out()


table_temporelle(3200, 2000, 20, 20.0, (2, 3), ROBUSTES,
                 "§ 4 Multiplexage temporel à deux types, EU-REF 3200 × 2000, M = 20, 20 états/s")

# --- § 5 Allocation spatiale sur EU-REF ------------------------------------------------------
out("§ 5 Allocation spatiale à deux classes, EU-REF 3200 × 2000, M = 20, 20 états/s")
out("   HYPOTHÈSES : la classe robuste reçoit la part f des cellules de données, comptée dans SES")
out("   cellules (⌊f·D_rob⌋), la classe dense la part 1 − f (⌊(1 − f)·D_2⌋) ; granule commun et")
out("   pilotes au granule de la plus grande cellule NON modélisés (binary_mix : pilotes au granule,")
out("   lab/crates/vq-lab-core/src/mixed.rs l. 14-21) ; blocs entiers par état (un bloc ne s'étend")
out("   pas sur deux états, comme FF1) ; mêmes hypothèses d'admission qu'au § 4.")
_, _, _, d2 = grid(3200, 2000, 20, 2)
for rc, rk in ROBUSTES:
    if (rc, rk) == (2, 0):
        continue
    _, _, _, dr = grid(3200, 2000, 20, rc)
    n_r, _, _, m_r = CODES[rk]
    n_d, _, _, m_d = CODES[3]
    out(f"  robuste c{rc}:{rk} (D_rob = {dr:,} cellules ; n = {n_r:,})".replace(",", " "))
    for x in GRILLE:
        f = x / 100
        br = int(f * dr) // n_r
        bd = int((1 - f) * d2) // n_d
        sr = br * m_r - 1 if br else 0
        sd = bd * m_d - 1 if bd else 0
        dfa = net(sr, 20.0)
        dfo = net(sd, 20.0) + dfa
        k, p = CHOIX[x]
        dfa_t = (k / p) * plein(3200, 2000, 20, rc, rk, 20.0)
        S = 1 - dfo / NSTAR
        etat = "AUCUN bloc robuste par état" if br == 0 else f"{br} bloc(s) robuste(s) par état"
        out(f"    f = {x:2d} % : {etat} ; D(faible) {fr(dfa, 2)} (temporel au même x : "
            f"{fr(dfa_t, 2)}) ; D(fort) {fr(dfo)} ; S {fr(100 * S, 2)} %")
out()

# --- § 6 Émetteur minimal ----------------------------------------------------------------------
out("§ 6 Émetteur minimal 1280 × 720 (écran natif ou fenêtre de 1280 × 720 px physiques ; même")
out("   calcul en pixels, configurations qualifiées séparément selon le complément du 2026-12-06)")
out("  M = 20 : REFUSÉ par le format (84 × 20 = 1 680 > 1 280 ; geometry.rs l. 165-167) ; l'émetteur")
out("  de bureau, dont le module par défaut est 20 (fast_args.rs l. 505), refuse cet écran sans")
out("  --module explicite. Géométrie retenue : M = 15 (default_for) ; M = 12 pour mémoire.")
for m in (15, 12):
    types_ok = []
    for c in CELLS:
        for code in range(4):
            if capacity(1280, 720, m, c, code)["blocks"] > 0:
                types_ok.append(f"c{c}:{code} ({capacity(1280, 720, m, c, code)['blocks']})")
    out(f"  M = {m} : types à au moins un bloc par état (blocs) : " + ", ".join(types_ok))
out("  Repères de trame à l'échelle s = 0,5 (bas d'échelle qui cadre l'émetteur minimal) : bandeau")
out("  M × s, bande de règle ⌊8M/12⌋ × s (apres_c0_ff1h_programmes.out § 4b ; repère mesuré A-d6 :")
out("  M = 20 à 0,3335, bandeau 6,67 px, règle 4,34 px) :")
for m in (15, 12):
    ban = m * 0.5
    reg = (8 * m // 12) * 0.5
    ok = "dans le mesuré" if ban >= 20 * 0.3335 - 1e-9 and reg >= 13 * 0.3335 - 1e-9 \
        else "sous le repère mesuré"
    out(f"    M = {m} : bandeau {fr(ban, 2)} px, règle {fr(reg, 2)} px ({ok})")
ROB_EM = [(2, 0), (2, 1), (2, 2), (3, 0), (3, 3), (4, 0), (4, 1), (4, 3), (6, 0), (8, 0)]
for lettre, (m, f) in zip("abcd", ((15, 20.0), (15, 10.0), (12, 20.0), (12, 10.0))):
    rob = [t for t in ROB_EM if capacity(1280, 720, m, t[0], t[1])["blocks"] > 0]
    table_temporelle(1280, 720, m, f, (2, 3), rob,
                     f"§ 6.{lettre} Multiplexage temporel, 1280 × 720, M = {m}, "
                     f"{int(f)} états/s" + (" (pour mémoire)" if m == 12 else ""))
out("§ 6.e Compatibilité expérimentale 640 × 480 (information, jamais éliminatoire)")
for m in (7, 6):
    types_ok = [f"c{c}:{code} ({capacity(640, 480, m, c, code)['blocks']})"
                for c in CELLS for code in range(4) if capacity(640, 480, m, c, code)["blocks"] > 0]
    out(f"  M = {m}{' (default_for)' if m == 7 else ' (pour mémoire)'} : types à au moins un bloc "
        f"par état : " + (", ".join(types_ok) if types_ok else "aucun"))
    out(f"    c2:3 plein temps {fr(plein(640, 480, m, 2, 3, 20.0))} Kio/s à 20 états/s, "
        f"{fr(plein(640, 480, m, 2, 3, 10.0))} à 10 ; c2:0 {fr(plein(640, 480, m, 2, 0, 20.0))} et "
        f"{fr(plein(640, 480, m, 2, 0, 10.0))}")
out()

# --- § 7 Bas d'échelle à 15 i/s : repliement ---------------------------------------------------
out("§ 7 Bas d'échelle (capture effective 640 × 360 à 15 i/s, arbitrage § 1) : repliement")
out("   HYPOTHÈSES : prise instantanée (aucune image à cheval) ; l'image i voit l'état ⌊i·f/fc + ψ⌋ ;")
out("   rapport exact f / fc (horloges sans dérive), phase ψ fixe sur la prise, uniforme sur [0, 4).")
out("   À 20 états/s et 15 i/s (rapport 4/3), la caméra manque à chaque phase TOUS les états d'un")
out("   même résidu modulo 4 ; p ∈ {16, 32, 64} étant multiple de 4, la part des états robustes vus")
out("   dépend de leur répartition entre les quatre résidus. min : phase la plus défavorable ;")
out("   max : la plus favorable ; moy : moyenne sous phase uniforme (HYPOTHÈSE : ce n'est pas une")
out("   borne). À 15 états/s (tenue 8 à 120 Hz, rapport 1) et à 10 ou 7,5 états/s, tous les états")
out("   sont vus sous la même hypothèse. Vraie borne haute : D(faible) ≤ min(s ; 15 / f) × NET plein")
out("   temps, soit s × NET pour s ≤ 0,75. Avec dérive des horloges, la phase tourne lentement : la")
out("   moyenne s'approche de « moy » sur une longue prise, avec des coupures dont la durée dépend")
out("   de l'écart de fréquence (non calculée).")


def repli(texte, ty, a=4, b=3):
    types, counts, slots = programme(texte)
    rs = residus(texte, ty)
    p = len(slots)
    mn, mx, my = vus(rs, p, a, b)
    par = [sum(1 for r in rs if r % 4 == q) for q in range(4)]
    return rs, par, mn, mx, my


out("  Programmes du registre de G et du TEST (information) :")
for texte, ty in [("c2:3x12,c2:0x4", "c2:0"), ("c2:3x10,c2:0x6", "c2:0"),
                  ("c2:3x4,c2:2x3,c4:3x4,c8:0x5", "c8:0"), ("c2:3x4,c2:2x3,c4:3x4,c8:0x5", "c4:3")]:
    rs, par, mn, mx, my = repli(texte, ty)
    out(f"    {texte}, {ty} aux résidus {rs} ; par résidu mod 4 : {par} ; vus : min "
        f"{fr(100 * mn, 1)} %, max {fr(100 * mx, 1)} %, moy {fr(100 * my, 1)} %")
out("  Parts de la grille (programme à deux types c2:3 + robuste ; la table ne dépend que de k et p) :")


def critere_r15(k, p):
    """R-15 (plan § 7, écrit avant les essais) : (a) au plus ⌈k/4⌉ états robustes par résidu
    modulo 4 ; (b) k ≥ 3. Ensemble : à toute phase, au moins k − ⌈k/4⌉ états robustes vus par
    période, soit au moins 60 % pour k ≥ 3 (2/3 à k = 3, 3/5 à k = 5)."""
    texte = f"c2:3x{p - k},c8:0x{k}"
    rs = residus(texte, "c8:0")
    par = [sum(1 for r in rs if r % 4 == q) for q in range(4)]
    return max(par) <= -(-k // 4) and k >= 3, rs, par


GARANTI = {}
for x in GRILLE + [35, 40]:
    cands = candidats(x)
    lignes = []
    for _, p, k in cands:
        texte = f"c2:3x{p - k},c8:0x{k}"
        rs, par, mn, mx, my = repli(texte, "c8:0")
        ok, _, _ = critere_r15(k, p)
        GARANTI[(k, p)] = mn
        lignes.append((k, p, par, mn, mx, my, ok))
    prem = next((li for li in lignes if li[6]), None)
    out(f"   {x:2d} % :" + ("" if x in GRILLE else " (point supplémentaire, capture à 15 i/s)"))
    for k, p, par, mn, mx, my, ok in lignes:
        out(f"      {k}/{p} = {fr(100 * k / p, 2)} % : par résidu {par} ; vus min {fr(100 * mn, 1)} %, "
            f"max {fr(100 * mx, 1)} %, moy {fr(100 * my, 1)} % ; R-15 {'tenu' if ok else 'NON tenu'}")
    if prem:
        out(f"      → retenu pour une capture à 15 i/s : {prem[0]}/{prem[1]} = "
            f"{fr(100 * prem[0] / prem[1], 2)} %")
    else:
        # Aucun candidat voisin : part k/p la plus proche de x qui tient R-15 (égalité : plus
        # petite part, puis plus petite période).
        tous = sorted((abs(k / p - x / 100), k / p, p, k) for p in PERIODES for k in range(1, p)
                      if critere_r15(k, p)[0])
        _, _, p, k = tous[0]
        rs, par, mn, mx, my = repli(f"c2:3x{p - k},c8:0x{k}", "c8:0")
        out(f"      → aucun candidat voisin ne tient R-15 ; part la plus proche qui le tient : "
            f"{k}/{p} = {fr(100 * k / p, 2)} % (par résidu {par} ; vus min {fr(100 * mn, 1)} %)")

out("  Part minimale du type robuste pour D(faible) ≥ D_min, capture à 15 i/s, EU-REF, M = 20 ;")
out("  « favorable » = s·NET ≥ D_min (vraie borne haute) ; « moyenne » = 0,75·s·NET ≥ D_min")
out("  (HYPOTHÈSE de phase uniforme) ; « garantie » = plus petite part k/p (deux types, p ∈ {16, 32,")
out("  64}) dont la part vue à la phase la plus défavorable donne encore D_min :")


def garantie(nr, f):
    best = None
    for p in PERIODES:
        for k in range(1, p):
            texte = f"c2:3x{p - k},c8:0x{k}"
            if f == 20.0:
                mn = vus(residus(texte, "c8:0"), p, 4, 3)[0]
            else:
                mn = 1.0
            if k / p * mn * nr >= DMIN - 1e-12:
                if best is None or k / p < best[0] / best[1]:
                    best = (k, p)
                break
    return best


for rc, rk in [(4, 3), (3, 0), (6, 0), (8, 0)]:
    parts = []
    for f, quoi in [(20.0, "20 états/s"), (15.0, "15 états/s (tenue 8)"), (10.0, "10 états/s (60 Hz)")]:
        nr = plein(3200, 2000, 20, rc, rk, f)
        fav = DMIN / nr
        moy = DMIN / (nr * (0.75 if f == 20.0 else 1.0))
        g = garantie(nr, f)
        gtxt = f"{g[0]}/{g[1]} = {fr(100 * g[0] / g[1], 1)} %" if g else "impossible"
        parts.append(f"{quoi} : favorable {fr(100 * fav, 1)} %, moyenne {fr(100 * moy, 1)} %, "
                     f"garantie {gtxt}")
    out(f"    c{rc}:{rk} : " + " ; ".join(parts))
out("  Échelle s du bas d'échelle (ADR 0015 § U3, écran qui remplit l'image) : 640 / 1280 = "
    f"{fr(640 / 1280, 3)} face à l'émetteur minimal ; min(640 / 3200 ; 360 / 2000) = "
    f"{fr(min(640 / 3200, 360 / 2000), 3)} face à EU-REF.")
out()

# --- § 8 Conversions pour les mécanismes qui ne partagent ni le temps ni la surface ----------
out("§ 8 Mécanismes sans partition du temps ni de la surface : parts exactes de leurs ressources")
out("   (spécifications de l'ADR 0013 D3 ; aucune donnée de canal)")


def bits(n):
    return math.floor(math.log2(n))


blocs = [
    ("H2{1,3} (2 × 2)", 4, 1, 2),
    ("H3{2,7} (3 × 3, 32 mots par classe)", 9, 1, 5),
    ("R4 (4 × 4, récursif)", 16, 1, 2 + 8),
    ("H4{2,6,10,14} (4 × 4, base 2 bits ; moyenne de 6 et 12 bits d'arrangement)", 16, 2,
     (bits(math.comb(16, 2)) + bits(math.comb(16, 6))) / 2),
    ("ON-D4 (2 × 2, u + 3 bits libres)", 4, 1, 3),
    ("ON-D9 (3 × 3, u + 8 bits libres)", 9, 1, 8),
    ("ON 5 × 5 (extension, HYPOTHÈSE hors ADR 0013)", 25, 1, 24),
]
assert bits(math.comb(16, 2)) == 6 and bits(math.comb(16, 6)) == 12
for nom, ncell, base, arr in blocs:
    tot = base + arr
    out(f"  {nom} : {fr(tot / ncell, 4)} bit brut par cellule ; couche robuste {fr(base / ncell, 4)}"
        f" bit par cellule = {fr(100 * base / tot, 2)} % des bits bruts du bloc ; perte d'alphabet"
        f" face au binaire libre {fr(100 * (1 - tot / ncell), 2)} %")
haar = [("Haar-D1-E", 0.25, [0.0833]), ("Haar-D1-R", 0.40, [0.0333]),
        ("Haar-D2", 0.20, [0.06, 0.04])]
for nom, dl, a in haar:
    exc = dl / (dl + 3 * sum(a))
    en = dl ** 2 / (dl ** 2 + 3 * sum(x ** 2 for x in a))
    out(f"  {nom} (Δ = {fr(dl, 2)}, a = {', '.join(fr(x, 4) for x in a)}) : part de l'excursion "
        f"crête de la base {fr(100 * exc, 1)} % ; part de la variance de la base {fr(100 * en, 1)} %")
y0, y1, delta, blk = 0.12, 0.88, 0.10, 8
out(f"  luma_chroma (niveaux Y {fr(y0, 2)} / {fr(y1, 2)}, δ = {fr(delta, 2)}, blocs de {blk} px) : "
    f"contraste de luminance {fr(y1 - y0, 2)} de la pleine excursion, soit {fr(100 * (1 - (y1 - y0)), 0)} %"
    f" concédés ; couche robuste 2 bits par bloc = {fr(2 / (blk / 2) ** 2, 4)} bit par cellule de 2 px"
    f" ({fr(100 * 2 / (blk / 2) ** 2, 2)} % d'un bit par cellule)")
out()

# --- § 9 Cibles de coût -------------------------------------------------------------------------
out("§ 9 Coût S du multiplexage temporel aux points de la grille (EU-REF, M = 20, 20 états/s) :")
out("   cibles de coût pour les mécanismes dont la part n'est pas comparable (section 2.4 du plan)")
for rc, rk in [(8, 0), (6, 0), (4, 3), (2, 0)]:
    nr = plein(3200, 2000, 20, rc, rk, 20.0)
    vals = []
    for x in GRILLE:
        k, p = CHOIX[x]
        s = k / p
        vals.append(f"{x} % → S {fr(100 * s * (1 - nr / NSTAR), 2)} %")
    out(f"  robuste c{rc}:{rk} : " + " ; ".join(vals))
out()

# --- § 10 Prédiction par la règle figée au bas d'échelle face à l'émetteur minimal ------------
out("§ 10 Règle de prédiction figée (ADR 0013 Rév. d, fonction `info`) à x = s × c, s = 0,5")
out("   (capture de 640 × 360 qui cadre une surface de 1280 × 720 px) ; points recopiés de")
out("   apres_c0_ff1h_programmes.out § 4a (3 décimales). HYPOTHÈSE de transfert : points pris sur")
out("   l'écran de 3200 × 2000, en 4K, 1440p, 1080p ou 720p à 30 i/s ; ni le mode 640 × 360 à 15 i/s,")
out("   ni sa compression, ni l'optique d'un autre afficheur ne sont représentés.")
POINTS = [  # (cellule, px de mode par cellule, information, source)
    (2, 0.667, 0.2022, "A-d6 bin-c2"), (2, 0.990, 0.7528, "F-t3"), (2, 0.990, 0.8054, "F-z3b"),
    (2, 0.991, 0.7696, "F-z3"), (2, 2.081, 0.9230, "F-r6"),
    (3, 1.001, 0.5359, "A-d6 bin-c3-rs"), (3, 1.528, 0.9457, "A-d3 bin-c3-rs"),
    (4, 1.334, 0.8880, "A-d6 bin-c4-rs"), (4, 1.433, 0.9380, "A-m6 bin-c4-rs"),
    (4, 2.037, 0.9989, "A-d3 bin-c4-rs"), (4, 2.103, 0.9992, "A-m3 bin-c4-rs"),
    (4, 2.732, 0.9995, "A-m5 bin-c4-rs"), (4, 4.156, 0.9999, "A-m1 bin-c4-rs"),
    (8, 2.668, 1.0, "A-d6 bin-c8-rs"), (8, 2.866, 1.0, "A-m6 bin-c8-rs"),
    (8, 4.074, 1.0, "A-d3 bin-c8-rs"), (8, 4.206, 1.0, "A-m3 bin-c8-rs"),
    (8, 5.465, 1.0, "A-m5 bin-c8-rs"), (8, 8.311, 1.0, "A-m1 bin-c8-rs"),
]


def dessous(pts, x):
    sous = [q for q in pts if q[1] <= x + 1e-9]
    if not sous:
        return None
    xm = max(q[1] for q in sous)
    return min((q for q in sous if q[1] >= xm - 0.01), key=lambda q: q[2])


def info(c, x, regle):
    meme = [q for q in POINTS if q[0] == c]
    bas = dessous(meme, x)
    if bas is not None:
        if regle == "interpolée":
            haut = [q for q in meme if q[1] > x + 1e-9]
            if haut:
                hh = min(haut, key=lambda q: (q[1], q[2]))
                t = (x - bas[1]) / (hh[1] - bas[1])
                return bas[2] + t * (hh[2] - bas[2]), "même cellule", bas[3] + " / " + hh[3]
        return bas[2], "même cellule", bas[3]
    q = dessous(POINTS, x)
    if q is not None:
        return q[2], "croisé", q[3]
    return 0.0, "aucun point", "-"


def code_admis(i):
    ok = [k for k in range(4) if RATE[k] <= 0.80 * i + 1e-12]
    return max(ok, key=lambda k: RATE[k]) if ok else None


for c in (2, 3, 4, 6, 8):
    x = 0.5 * c
    li = []
    for regle in ("interpolée", "prudente"):
        i, nature, src = info(c, x, regle)
        ca = code_admis(i)
        li.append(f"{regle} I = {fr(i, 4)} ({nature}, {src}), code admis "
                  f"{'aucun' if ca is None else ca}")
    out(f"  c = {c:2d} px, x = {fr(x, 2)} px : " + " ; ".join(li))
out()

# --- § 11 Dimensionnement du premier jeu de SIMULATION ------------------------------------------
out("§ 11 Dimensionnement des programmes de priorité 1 (tools/ff1h_croise.sh, EU-REF, M = 20,")
out("   20 états/s, F = 512 Kio = 2 chunks, minimum de D-k7 (v))")
out("   HYPOTHÈSES : mêmes admissions qu'au § 4 ; prise d'un récepteur = max(D-k6 : 1,25 × F / D(r) ;")
out("   300 blocs de chaque type qu'il doit juger, D-k2 (c)) arrondie à la seconde supérieure ;")
out("   états émis = (prise la plus longue + 2) × 20 (ff1h_croise.sh l. 96) ; images brutes de")
out("   6,4 Mo par état (--store raw, l. 143 ; budget l. 115-121) ; jeu filmé = (prise + 1) × 30")
out("   images × L × H octets (l. 90 et 161) ; pointe de disque = images brutes + plus gros jeu")
out("   filmé ; refus si moins de 6 Go resteraient libres. Repère G-C (registre) : prises de 17 à")
out("   58 s, 1 200 états, 7,7 Go d'images brutes.")
RX = {"E1": (3840, 2160), "E3": (1920, 1080), "E4": (1280, 720), "E5'": (640, 360)}
F = 512
JEUX = [((4, 3), ["E1", "E3", "E4"]), ((6, 0), ["E1", "E4", "E5'"]), ((8, 0), ["E1", "E4", "E5'"])]
bd = capacity(3200, 2000, 20, 2, 3)["blocks"]
nd = NSTAR
tot_etats = 0
tot_brut = 0.0
for (rc, rk), rxs in JEUX:
    br = capacity(3200, 2000, 20, rc, rk)["blocks"]
    nr = plein(3200, 2000, 20, rc, rk, 20.0)
    out(f"  c2:3 + c{rc}:{rk} ({br} blocs robustes par état ; récepteurs {', '.join(rxs)})")
    for x in GRILLE:
        k, p = CHOIX[x]
        s = k / p
        t300r = 300 / (s * 20 * br)
        t300d = 300 / ((1 - s) * 20 * bd)
        dfo = (1 - s) * nd + s * nr
        dfa = s * nr
        prises = {}
        for r in rxs:
            if r == "E1":
                t = max(1.25 * F / dfo, t300r, t300d)
            else:
                t = max(1.25 * F / dfa, t300r)
            prises[r] = math.ceil(t)
        mx = max(prises.values())
        etats = (mx + 2) * 20
        brut = etats * 3200 * 2000 / 1e9
        jeux = {r: (prises[r] + 1) * 30 * RX[r][0] * RX[r][1] / 1e9 for r in rxs}
        pointe = brut + max(jeux.values())
        tot_etats += etats
        tot_brut += brut
        out(f"    {x:2d} % ({k}/{p}) : prises " + ", ".join(f"{r} {prises[r]} s" for r in rxs)
            + f" ; {fr(etats, 0)} états ; images brutes {fr(brut, 1)} Go ; plus gros jeu filmé "
            f"{fr(max(jeux.values()), 1)} Go ; pointe {fr(pointe, 1)} Go"
            + (" ; prise > 6 min" if mx > 360 else ""))
out(f"  Total des 18 programmes : {fr(tot_etats, 0)} états émis ({fr(tot_etats / 1200, 1)} fois G-C) ; "
    f"{fr(tot_brut, 1)} Go d'images brutes écrites au total (supprimées après chaque programme).")
out()
out("Fin.")
