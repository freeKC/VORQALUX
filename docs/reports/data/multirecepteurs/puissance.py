"""CALCUL de puissance (méthode de l'amendement 5, MODULATIONS.md §6.1) à partir des fractions
OBSERVÉES sur la rafale réelle A-d1 (÷1, MESURE) et sur ses rejeux réduits (÷1,5, ÷2, ÷3, REJEU
NON VALIDÉ).

Pour chaque paire du §6.1 et chaque résolution : nombre de rafales de 19 états (m_eff compté 18
par rafale, comme l'amendement 5) pour que l'émission DEVANT en valeur soit significativement
meilleure (intervalles conservateurs par états disjoints, Wilson 95 %) avec une probabilité
≥ 80 %, sous deux modèles :
  T  tout ou rien : chaque état réussit en entier avec la probabilité p observée (loi binomiale
     exacte) ;
  S  structurel : chaque état donne exactement la fraction p observée (seuil déterministe).
Le nombre retenu est le plus grand des deux (cas le moins favorable) ; la colonne
`rafales_80pct_marge` ajoute la marge de 20 % de l'amendement 5 (arrondi supérieur). Le modèle B
de l'amendement 5 (rééchantillonnage des états) n'est PAS appliqué : 6 états observés par
condition ne donnent pas de distribution à rééchantillonner (NOT RUN).

Fourchette (ajoutée après relecture) : les fractions observées sur 6 états sont incertaines ;
`rafales_optimiste` refait le calcul avec la fraction de l'émission devant à la borne HAUTE de son
intervalle de Wilson sur 6 états et celle de l'autre à sa borne BASSE (écart plausible le plus
grand). L'autre bout de la fourchette n'est pas borné : dès que les deux intervalles sur 6 états
se recouvrent (c'est le cas partout ici, aucun écart n'étant significatif), un écart nul est
plausible et aucun nombre de rafales ne suffit. Ces nombres dimensionnent une séance au mieux ;
ils ne prédisent rien.

Usage : python -I -X utf8 puissance.py <multirecepteurs.csv> [<multirecepteurs_codes.csv>] [--out DIR]
Hypothèse forte : les fractions observées (6 états par condition, rejeux non validés) sont
celles du matériel ; elles servent seulement à dimensionner, jamais à conclure.
"""

import csv
import math
import os
import sys

Z = 1.959963984540054
PAIRS = [("p1d2-c2-rs", "mix248-prop-rs"), ("p1d2-c2-rs", "mix248-equi-rs"),
         ("p1d2-c2-rs", "mix248-prop-b-rs"), ("p1d3-c1-rs", "mix1248-prop-rs"),
         ("p1d3-c1-fins-rs", "mix1248-prop-rs")]
RES = ["÷1", "÷1,5", "÷2", "÷3"]
MAXR = 400
STATES_PER_BURST = 18
M_OBS = 6  # états observés par condition dans A-d1 (m_eff)


def wilson(p, n):
    if n <= 0:
        return 0.0, 1.0
    d = 1 + Z * Z / n
    c = (p + Z * Z / (2 * n)) / d
    h = Z * math.sqrt(max(0.0, p * (1 - p) / n + Z * Z / (4 * n * n))) / d
    return max(0.0, c - h), min(1.0, c + h)


def binom_pmf(m, p):
    if p <= 0:
        return [1.0] + [0.0] * m
    if p >= 1:
        return [0.0] * m + [1.0]
    out = []
    for k in range(m + 1):
        lg = (math.lgamma(m + 1) - math.lgamma(k + 1) - math.lgamma(m - k + 1)
              + k * math.log(p) + (m - k) * math.log(1 - p))
        out.append(math.exp(lg))
    return out


def power_T(pa, ra, pb, rb, m):
    """P(bas_A > haut_B), A et B tout ou rien sur m états chacune."""
    lo = [wilson(k / m, m)[0] * ra for k in range(m + 1)]
    hi = [wilson(k / m, m)[1] * rb for k in range(m + 1)]
    fa, fb = binom_pmf(m, pa), binom_pmf(m, pb)
    # cumul de B : P(haut_B < x)
    tot = 0.0
    order = sorted(range(m + 1), key=lambda k: hi[k])
    for ka in range(m + 1):
        if fa[ka] < 1e-15:
            continue
        s = sum(fb[kb] for kb in order if hi[kb] < lo[ka])
        tot += fa[ka] * s
    return tot


def sig_S(pa, ra, pb, rb, m):
    return wilson(pa, m)[0] * ra > wilson(pb, m)[1] * rb


def needed(pa, ra, pb, rb):
    """Rafales nécessaires (T, S), None si hors d'atteinte (> MAXR)."""
    t = s = None
    for n in range(1, MAXR + 1):
        m = n * STATES_PER_BURST
        if s is None and sig_S(pa, ra, pb, rb, m):
            s = n
        if t is None and power_T(pa, ra, pb, rb, m) >= 0.8:
            t = n
        if t is not None and s is not None:
            break
    return t, s


def load(path, value_col, frac_cols):
    rows = {}
    for r in csv.DictReader(open(path, encoding="utf-8")):
        lab, res = r["label"], r["resolution"]
        full = float(r[frac_cols[1]]) if r.get(frac_cols[1]) else None
        if full is None or full <= 0:
            continue
        frac = float(r[value_col]) / full
        rows[(lab, res)] = (min(1.0, frac), full)
    return rows


def main():
    argv = sys.argv[1:]
    out_dir = os.path.dirname(os.path.abspath(__file__))
    if "--out" in argv:
        i = argv.index("--out")
        out_dir = argv[i + 1]
        argv = argv[:i] + argv[i + 2:]
    args = argv
    sources = [("RS dur", args[0], "utile_kio_s", "debit_fraction_1_kio_s")]
    if len(args) > 1:
        sources.append(("codes souples", args[1], None, None))
    out = []
    for name, path, vcol, fcol in sources:
        if vcol is None:
            hdr = next(csv.reader(open(path, encoding="utf-8")))
            vcol = next(c for c in hdr if c.startswith("utile"))
            fcol = next((c for c in hdr if "fraction_1" in c or "possible" in c), None)
            if fcol is None:
                print(f"{name} : colonnes {hdr} - débit à fraction 1 absent, ignoré")
                continue
        data = load(path, vcol, (vcol, fcol))
        print(f"\n== {name} ({os.path.basename(path)})")
        for a, b in PAIRS:
            for res in RES:
                if (a, res) not in data or (b, res) not in data:
                    continue
                (pa, ra), (pb, rb) = data[(a, res)], data[(b, res)]
                ua, ub = pa * ra, pb * rb
                if abs(ua - ub) < 1e-9:
                    lead, t, s = "égalité", None, None
                elif ua > ub:
                    lead = "P1"
                    t, s = needed(pa, ra, pb, rb)
                else:
                    lead = "témoin"
                    t, s = needed(pb, rb, pa, ra)
                worst = None if (t is None or s is None) else max(t, s)
                # fourchette : écart plausible le plus grand sur 6 états (voir l'en-tête)
                if lead == "P1":
                    to, so = needed(wilson(pa, M_OBS)[1], ra, wilson(pb, M_OBS)[0], rb)
                elif lead == "témoin":
                    to, so = needed(wilson(pb, M_OBS)[1], rb, wilson(pa, M_OBS)[0], ra)
                else:
                    to = so = None
                opt = None if (to is None or so is None) else max(to, so)
                sep6 = (wilson(pa, M_OBS)[0] * ra > wilson(pb, M_OBS)[1] * rb
                        or wilson(pb, M_OBS)[0] * rb > wilson(pa, M_OBS)[1] * ra)
                out.append({"verdict": name, "paire": f"{a} / {b}", "resolution": res,
                            "devant": lead, "u_P1": round(ua, 1), "u_temoin": round(ub, 1),
                            "rafales_T": t if t else f"> {MAXR}",
                            "rafales_S": s if s else f"> {MAXR}",
                            "rafales_80pct": worst if worst else f"> {MAXR}",
                            "rafales_80pct_marge": math.ceil(1.2 * worst) if worst else f"> {MAXR}",
                            "rafales_optimiste": opt if opt else f"> {MAXR}",
                            "intervalles_6_etats_disjoints": "oui" if sep6 else "non"})
                print(f"{a} / {b} {res}: devant {lead} ({ua:.1f} contre {ub:.1f}) ; "
                      f"rafales T {t}, S {s}")
    with open(os.path.join(out_dir, "puissance.csv"), "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(out[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(out)


if __name__ == "__main__":
    main()
