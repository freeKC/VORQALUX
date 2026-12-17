#!/usr/bin/env python3
"""Lot « résonance » - signature temporelle des pertes dans les traces réelles de l'essai 2.

Entrées (MESURÉ) : research/reports/data/m3_essai2_trace_avant_arret.jsonl et
m3_essai2_trace_apres_reprise.jsonl (une ligne par seconde et par voie, compteurs CUMULÉS).

Questions traitées :
  1. Les pertes par voie forment-elles des PALIERS quantifiés (0 ou 1/3 des captures par rangée
     de tuiles, comme le prédit le motif 3 images / 2 états à phase fixe), ou un bruit continu ?
  2. Les transitions entre paliers sont-elles graduelles (dérive lente d'horloge, ppm) ou
     abruptes (sauts de phase) ?
  3. Dans un palier à pertes élevées, des ÉTATS sont-ils perdus, ou seulement des captures
     redondantes ? Test : symboles uniques par seconde comparés au maximum émis.
  4. La queue de fin (15/16 → 16/16) coïncide-t-elle avec des pertes optiques, ou avec un canal
     propre mais sans symbole nouveau (ordonnanceur) ?

Sorties : out/trace_series.csv (une ligne par seconde) et out/trace_signature.txt.
Usage : python -I research/lab/tools/resonance/trace_signature.py
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import (  # noqa: E402
    DISPLAY_HZ_MEAN, FRAGMENTS, HOLD_B, HOLD_DETAIL, LANES, MANIFEST_PERIOD, TILES,
    ensure_out, load_trace, per_second,
)

TRACES = [
    ("T1", "m3_essai2_trace_avant_arret.jsonl"),
    ("T2", "m3_essai2_trace_apres_reprise.jsonl"),
]

# Débit maximal de symboles complets si chaque état de chaque voie est capté au moins une fois
# et si les quatre voies émettent des blocs non encore décodés (CALCULÉ) : par seconde,
# 18 paquets par état, slots manifeste 1/16 retirés, 8 fragments par symbole.
def max_symbols_per_s(hz):
    states = hz / HOLD_B + 3 * hz / HOLD_DETAIL
    return states * TILES * (1 - 1 / MANIFEST_PERIOD) / FRAGMENTS


def loss_bound(seg, smax, z=1.96):
    """Borne supérieure (à `z` écarts-types) des pertes d'états sur une fenêtre de lignes.

    Chaque ligne i compte u_i symboles uniques sur dt_i secondes. Si la seule source d'écart
    était la gigue de latence (un symbole décodé une ligne plus tard), u_i = e·dt_i + ε_i − ε_{i−1}
    et l'erreur du total se télescope en ε_fin − ε_début, d'écart-type ≈ σ(u_i − e·dt_i). Le
    rendement minimal compatible est (U − zσ) / (e·D) ; pertes < 1 − ce rendement.
    """
    res = [r["unique"] - smax * r["dt"] for r in seg]
    n = len(res)
    m = sum(res) / n
    sigma = math.sqrt(sum((x - m) ** 2 for x in res) / max(1, n - 1))
    u = sum(r["unique"] for r in seg)
    d = sum(r["dt"] for r in seg)
    lo = (u - z * sigma) / (smax * d)
    return {"sigma": sigma, "n": n, "yield": u / (smax * d), "yield_lo": lo, "loss_max": max(0.0, 1.0 - lo)}


def classify(rec):
    """Régime d'une seconde : 'calme', 'details', 'toutes', 'aveugle', 'mixte'."""
    L = rec["lanes"]
    if rec["frames"] < 25:
        return "incomplet"
    lc = {k: L[k]["loss_capture"] for k in LANES}
    if min(lc.values()) > 0.9:
        return "aveugle"
    det = [lc["H"], lc["V"], lc["D"]]
    if max(det) < 0.05 and lc["B"] < 0.02:
        return "calme"
    # Palier « détails seuls » : B intacte, les trois voies de détail proches de 1/3.
    if lc["B"] < 0.02 and all(abs(x - 1 / 3) < 0.05 for x in det):
        return "details"
    # Palier « toutes voies » : B près de 2/9 ou 1/3, détails près de 1/3.
    if 0.15 < lc["B"] < 0.36 and all(abs(x - 1 / 3) < 0.05 for x in det):
        return "toutes"
    return "mixte"


def runs(labels):
    """Plages consécutives de même étiquette : [(étiquette, i0, i1)]."""
    out = []
    i0 = 0
    for i in range(1, len(labels) + 1):
        if i == len(labels) or labels[i] != labels[i0]:
            out.append((labels[i0], i0, i - 1))
            i0 = i
    return out


def mean(x):
    x = [v for v in x if v is not None]
    return sum(x) / len(x) if x else float("nan")


def std(x):
    x = [v for v in x if v is not None]
    if len(x) < 2:
        return float("nan")
    m = mean(x)
    return math.sqrt(sum((v - m) ** 2 for v in x) / (len(x) - 1))


def main():
    out_dir = ensure_out()
    lines = []

    def say(s=""):
        lines.append(s)
        print(s)

    smax_nominal = max_symbols_per_s(120.0)
    smax_mean = max_symbols_per_s(DISPLAY_HZ_MEAN)
    say("# Signature temporelle des pertes - essai 2 (MESURÉ, traces à 1 ligne/s)")
    say()
    say(f"Maximum de symboles complets/s (CALCULÉ) : {smax_nominal:.2f} à 120 Hz nominal, "
        f"{smax_mean:.2f} à {DISPLAY_HZ_MEAN:.2f} Hz (moyenne mesurée par l'émetteur).")
    say("Perte par capture = 1 - valides / (18 × images traitées dans la seconde).")
    say()

    csv_rows = ["trace,t_s,dt_s,frames,regime," + ",".join(
        f"loss_{l},fail_attempt_{l}" for l in LANES) + ",unique,duplicate,unique_per_s,verified_chunks,tiles_last_frame"]
    all_series = {}
    for tag, name in TRACES:
        snaps, events = load_trace(name)
        ser = per_second(snaps)
        all_series[tag] = ser
        for r in ser:
            r["regime"] = classify(r)
            L = r["lanes"]
            fields = [tag, f"{r['t']:.3f}", f"{r['dt']:.3f}", str(r["frames"]), r["regime"]]
            for l in LANES:
                lc = L[l]["loss_capture"]
                fa = L[l]["fail_attempt"]
                fields.append("" if lc is None else f"{lc:.4f}")
                fields.append("" if fa is None else f"{fa:.4f}")
            fields += [str(r["unique"]), str(r["dup"]), f"{r['unique'] / r['dt']:.2f}",
                       str(r["verified"]), str(r["tiles_last_frame"])]
            csv_rows.append(",".join(fields))

        say(f"## {tag} - {name}")
        say()
        # Cadence caméra sur toute la trace (images traitées / durée), MESURÉ.
        # Fenêtre : de la première à la dernière seconde à cadence pleine (≥ 25 images), hors
        # démarrage de la caméra.
        full = [r["t"] for r in ser if r["frames"] >= 25]
        fids = [(t, s[None]["frame_id"]) for t, s in snaps
                if s[None]["frame_id"] is not None and full and full[0] - 1.5 <= t <= full[-1]]
        if len(fids) > 2:
            (ta, fa), (tb, fb) = fids[0], fids[-1]
            say(f"Images traitées : {fb - fa} en {tb - ta:.2f} s → {(fb - fa) / (tb - ta):.3f} i/s "
                f"(précision ± 2 images / durée, soit ± {2 / (tb - ta):.3f} i/s).")
        # Plages de régimes.
        labels = [r["regime"] for r in ser]
        say()
        say("Plages de régimes (≥ 3 s) : régime, t début → t fin, durée, pertes moyennes B/H/V/D, "
            "écart-type par seconde de H, symboles uniques/s moyens")
        for lab, i0, i1 in runs(labels):
            if i1 - i0 + 1 < 3:
                continue
            seg = ser[i0:i1 + 1]
            means = {l: mean([s["lanes"][l]["loss_capture"] for s in seg]) for l in LANES}
            sdh = std([s["lanes"]["H"]["loss_capture"] for s in seg])
            ups = mean([s["unique"] / s["dt"] for s in seg])
            say(f"  {lab:9s} {seg[0]['t']:7.1f} → {seg[-1]['t']:7.1f} s  ({i1 - i0 + 1:3d} s)  "
                + " ".join(f"{l} {100 * means[l]:5.1f} %" for l in LANES)
                + f"   σ(H) {100 * sdh:4.1f} pt   uniques {ups:6.1f}/s")
        say()
        # Transitions abruptes : passage calme ↔ palier en une seule seconde intermédiaire au plus.
        trans = []
        for (la, a0, a1), (lb, b0, b1) in zip(runs(labels), runs(labels)[1:]):
            trans.append((ser[b0]["t"], la, lb))
        say("Changements de régime (instant, avant → après) :")
        say("  " + "; ".join(f"{t:.0f} s {a}→{b}" for t, a, b in trans))
        say()
        all_series[tag] = ser

    # --- Test de dispersion dans les paliers -----------------------------------------------
    say("## Dispersion dans les paliers (MESURÉ puis CALCULÉ)")
    say()
    say("Si chaque capture échouait indépendamment avec la probabilité p du palier, le nombre "
        "d'échecs d'une seconde suivrait une loi binomiale (n = 18 × images). Un mécanisme "
        "déterministe « une image sur trois perdue » donne au contraire une variance BIEN "
        "INFÉRIEURE (sous-dispersion). Indice = variance observée / variance binomiale.")
    for tag, t0, t1 in [("T2", 2.5, 17.5), ("T2", 40.0, 76.0), ("T2", 96.0, 108.0)]:
        seg = [r for r in all_series[tag] if t0 <= r["t"] <= t1 and r["frames"] >= 25]
        for l in LANES:
            n = [TILES * r["frames"] for r in seg]
            k = [TILES * r["frames"] - r["lanes"][l]["valid"] for r in seg]
            p = sum(k) / sum(n)
            var_obs = mean([(ki - p * ni) ** 2 for ki, ni in zip(k, n)])
            var_bin = mean([ni * p * (1 - p) for ni in n])
            idx = var_obs / var_bin if var_bin > 0 else float("nan")
            say(f"  {tag} {t0:5.1f}–{t1:5.1f} s voie {l} : p = {100 * p:5.2f} %, "
                f"indice de dispersion = {idx:5.2f} ({len(seg)} s)")
    say()

    # --- Symboles uniques dans les paliers : des états sont-ils perdus ? ---------------------
    say("## Symboles uniques par seconde dans le palier « toutes voies » de T2 (2,5–17,5 s)")
    say()
    seg = [r for r in all_series["T2"] if 2.5 <= r["t"] <= 17.5]
    u = sum(r["unique"] for r in seg)
    d = sum(r["dt"] for r in seg)
    say(f"  {u} symboles uniques en {d:.2f} s = {u / d:.2f}/s ; maximum émis {smax_mean:.2f}/s "
        f"(à {DISPLAY_HZ_MEAN:.2f} Hz) → rendement {100 * u / d / smax_mean:.1f} %.")
    b = loss_bound(seg, smax_mean)
    say(f"  Incertitude (CALCULÉ) : écart-type des comptes par ligne σ = {b['sigma']:.1f} symboles "
        f"(résidus u_i − e·dt_i, {b['n']} lignes). La gigue de latence de décodage déplace des "
        "symboles d'une ligne à la suivante et se télescope : sur la fenêtre, l'erreur du total "
        "vaut ≈ σ (bords seuls). Borne à 95 % : rendement ≥ "
        f"{100 * b['yield_lo']:.1f} %, soit pertes d'états < {100 * b['loss_max']:.1f} % ; une "
        "perte plus faible n'est pas détectable avec des traces à une ligne par seconde. Un "
        "rendement > 100 % ne signifie pas un gain : il est dans la marge.")
    for l in LANES:
        lc = mean([r["lanes"][l]["loss_capture"] for r in seg])
        say(f"  perte par capture voie {l} : {100 * lc:.1f} %")
    say("  Lecture : les quatre voies parcouraient alors des blocs jamais visités avant l'arrêt "
        "forcé (B bloc 1 au-delà de sa position à 91,9 s ; H, V, D blocs 7, 11, 15 entamés à 92 s, "
        "voir research/reports/M4_etude_fragments.md §4) : aucun fragment ancien ne gonfle ce compte.")
    say()

    # --- Queue de fin ----------------------------------------------------------------------
    say("## Queue de fin (T2)")
    say()
    ser = all_series["T2"]
    t15 = next(r["t"] for r in ser if r["verified"] >= 15)
    t16 = next(r["t"] for r in ser if r["verified"] >= 16)
    # plus longue plage sans symbole unique après 15/16
    best = (0, None, None)
    cur0 = None
    for r in ser:
        if r["t"] < t15:
            continue
        if r["unique"] == 0:
            cur0 = r["t"] if cur0 is None else cur0
            if r["t"] - cur0 > best[0]:
                best = (r["t"] - cur0, cur0, r["t"])
        else:
            cur0 = None
    say(f"  15/16 vérifiés à t = {t15:.1f} s ; 16/16 à t = {t16:.1f} s ; "
        f"plus longue plage sans symbole unique : {best[0]:.1f} s ({best[1]:.1f} → {best[2]:.1f} s).")
    seg = [r for r in ser if best[1] <= r["t"] <= best[2]]
    calm = sum(1 for r in seg if r["regime"] == "calme")
    for l in LANES:
        vals = sorted(r["lanes"][l]["loss_capture"] for r in seg if r["frames"] >= 25)
        med = vals[len(vals) // 2]
        say(f"  voie {l} pendant cette plage : perte par capture médiane {100 * med:.1f} %, "
            f"valides {sum(r['lanes'][l]['valid'] for r in seg)} captures")
    say(f"  secondes « calmes » (toutes voies < 5 %, B < 2 %) dans cette plage : {calm} / {len(seg)}")
    say()

    with open(os.path.join(out_dir, "trace_series.csv"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(csv_rows) + "\n")
    with open(os.path.join(out_dir, "trace_signature.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
