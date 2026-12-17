#!/usr/bin/env python3
"""Lot « étude fragments » - lecture des traces réelles du récepteur (essai physique 2).

Entrées : research/reports/data/m3_essai2_trace_{avant_arret,apres_reprise}.jsonl (une ligne par
seconde et par voie, compteurs CUMULÉS). Sorties : statistiques imprimées + un profil JSON
(par seconde et par voie) consommé par fragments_sim.py.

Ce que mesure la trace (crates/ffi/src/session/rxcore.rs, telemetry.rs) :
  - packets_valid (par voie)   = captures tuile×voie dont RS+CRC ont réussi (CUMUL) ;
  - rs_failures (par voie)     = tentatives - réussites ; une « tentative » = une tuile d'une
                                 image VERROUILLÉE (18 par image) ; les images non verrouillées
                                 ne sont pas des tentatives ;
  - frame_id                   = images traitées - 1 (CUMUL) ;
  - recovered_tile_count       = tuiles ayant livré au moins un paquet dans la DERNIÈRE image
                                 verrouillée (un échantillon instantané par seconde) ;
  - unique_symbols, verified_chunks, partial_chunks : état du récepteur.
Le taux d'échec est donc un taux PAR CAPTURE (une même émission est vue ~3 fois en B, ~1,5 fois
en H/V/D), pas un taux par paquet émis.

Usage : python research/tools/study/trace_losses.py [--out research/tools/study/out/trace_profile.json] [--trace2-offset S]
"""
import argparse
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
DATA = os.path.join(ROOT, "research", "reports", "data")
LANES = "BHVD"
TILES = 18

# Chronologie du rapport M3_physique_essai2.md : début de la trace 1 = 17:21:36 (ouverture
# caméra), arrêt forcé 17:23:07,9, relance de l'application 17:23:15, événement `complete` de la
# trace 2 à 17:27:39. La trace 2 ne démarre pas à la relance (17:23:15) mais ≈ 2,4 s plus tard :
# son décalage se déduit de l'événement `complete` (261,61 s dans la trace 2), soit
# 17:27:39 − 17:21:36 − 261,61 = 101,39 s. Les deux heures sont données à la seconde : ±1 s.
TRACE1_START_CLOCK = "17:21:36"
COMPLETE_CLOCK = "17:27:39"
FORCE_STOP_S = 91.9


def clock_s(hms):
    h, m, s = hms.split(":")
    return 3600 * int(h) + 60 * int(m) + float(s)


def complete_time_s(fn="m3_essai2_trace_apres_reprise.jsonl"):
    """Instant (s, horloge de la trace) du premier événement `complete` de la trace 2."""
    for line in open(os.path.join(DATA, fn), encoding="utf-8"):
        r = json.loads(line)
        if r["event"] == "complete":
            return r["monotonic_ns"] / 1e9
    raise ValueError("aucun événement complete dans " + fn)


def trace2_offset_s():
    """Décalage de la trace 2 dans l'horloge de la trace 1, déduit de l'événement `complete`."""
    return clock_s(COMPLETE_CLOCK) - clock_s(TRACE1_START_CLOCK) - complete_time_s()


TRACE2_OFFSET_S = round(trace2_offset_s(), 1)


def load(fn):
    rows = [json.loads(l) for l in open(os.path.join(DATA, fn), encoding="utf-8")]
    prog = {}
    for r in rows:
        if r["event"] == "progress":
            prog.setdefault(r["monotonic_ns"], {})[r["lane"]] = r
    ts = sorted(prog)
    locks = [r["monotonic_ns"] / 1e9 for r in rows if r["event"] == "lock"]
    return [prog[t] for t in ts], [t / 1e9 for t in ts], locks


def per_second(snaps, times):
    """Différences entre lignes successives (≈ 1 s)."""
    out = []
    for i in range(1, len(snaps)):
        a, b = snaps[i - 1], snaps[i]
        g0, g1 = a[None], b[None]
        rec = {
            "t": times[i],
            "dt": times[i] - times[i - 1],
            "frames": g1["frame_id"] - g0["frame_id"] if g0["frame_id"] is not None and g1["frame_id"] is not None else 0,
            "unique": g1["unique_symbols"],
            "dup": g1["duplicate_symbols"],
            "verified": g1["verified_chunks"],
            "partial": g1["partial_chunks"],
            "tiles_last_frame": g1["recovered_tile_count"],
            "lanes": {},
        }
        for L in LANES:
            v = b[L]["packets_valid"] - a[L]["packets_valid"]
            f = b[L]["rs_failures"] - a[L]["rs_failures"]
            rec["lanes"][L] = {"valid": v, "fail": f, "att": v + f}
        out.append(rec)
    return out


def mean(x):
    return sum(x) / len(x) if x else float("nan")


def var(x):
    m = mean(x)
    return sum((v - m) ** 2 for v in x) / (len(x) - 1) if len(x) > 1 else float("nan")


def corr(x, y):
    mx, my = mean(x), mean(y)
    sx = math.sqrt(sum((v - mx) ** 2 for v in x))
    sy = math.sqrt(sum((v - my) ** 2 for v in y))
    if sx == 0 or sy == 0:
        return float("nan")
    return sum((a - mx) * (b - my) for a, b in zip(x, y)) / (sx * sy)


def phase_stats(name, secs):
    """Taux par capture (verrouillé), taux par capture en comptant les images non verrouillées
    comme perdues, dispersion, autocorrélation et corrélation entre voies."""
    print(f"\n== {name} : {len(secs)} s ==")
    res = {"seconds": len(secs), "lanes": {}}
    fails = {L: [s["lanes"][L]["fail"] for s in secs] for L in LANES}
    atts = {L: [s["lanes"][L]["att"] for s in secs] for L in LANES}
    rates = {L: [s["lanes"][L]["fail"] / s["lanes"][L]["att"] if s["lanes"][L]["att"] else None for s in secs] for L in LANES}
    frames = sum(s["frames"] for s in secs)
    for L in LANES:
        F, A = sum(fails[L]), sum(atts[L])
        V = A - F
        # Échec « effectif » : images non verrouillées comptées comme 18 échecs.
        eff = 1 - V / (TILES * frames) if frames else float("nan")
        # Dispersion : variance des échecs par seconde rapportée à la variance binomiale
        # attendue si chaque capture échouait indépendamment avec le taux LOCAL (moyenne glissante
        # centrée de 5 s, pour retirer les variations lentes).
        disp_num, disp_den = 0.0, 0.0
        for i in range(len(secs)):
            lo, hi = max(0, i - 2), min(len(secs), i + 3)
            fa = sum(fails[L][lo:hi]) - fails[L][i]
            aa = sum(atts[L][lo:hi]) - atts[L][i]
            if aa <= 0 or atts[L][i] <= 0:
                continue
            p = fa / aa
            n = atts[L][i]
            disp_num += (fails[L][i] - n * p) ** 2
            disp_den += n * p * (1 - p)
        dispersion = disp_num / disp_den if disp_den > 0 else float("nan")
        rr = [r for r in rates[L] if r is not None]
        ac1 = corr(rr[:-1], rr[1:]) if len(rr) > 3 else float("nan")
        res["lanes"][L] = {
            "captures": A, "fail": F, "fail_rate_locked": F / A if A else float("nan"),
            "fail_rate_incl_unlocked": eff, "dispersion_index": dispersion, "lag1_autocorr": ac1,
            "p50_per_s": sorted(rr)[len(rr) // 2] if rr else None,
            "p90_per_s": sorted(rr)[int(len(rr) * 0.9)] if rr else None,
            "max_per_s": max(rr) if rr else None,
        }
        print(f"  {L}: captures {A:6d}, échecs {F:5d} = {100*F/A if A else float('nan'):5.2f} % (verrouillé) ; "
              f"{100*eff:5.2f} % en comptant les images non verrouillées ; p50/p90/max par seconde "
              f"{100*(res['lanes'][L]['p50_per_s'] or 0):.1f}/{100*(res['lanes'][L]['p90_per_s'] or 0):.1f}/"
              f"{100*(res['lanes'][L]['max_per_s'] or 0):.1f} % ; dispersion {dispersion:.1f} ; autocorr. lag 1 s {ac1:.2f}")
    cross = {}
    for i, L1 in enumerate(LANES):
        for L2 in LANES[i + 1:]:
            pairs = [(a, b) for a, b in zip(rates[L1], rates[L2]) if a is not None and b is not None]
            cross[L1 + L2] = corr([a for a, _ in pairs], [b for _, b in pairs])
    res["cross_lane_corr"] = cross
    print("  corrélation par seconde des taux d'échec entre voies : " + ", ".join(f"{k} {v:.2f}" for k, v in cross.items()))
    tiles = [s["tiles_last_frame"] for s in secs if s["tiles_last_frame"] is not None]
    hist = {}
    for t in tiles:
        hist[t] = hist.get(t, 0) + 1
    res["tiles_last_frame_hist"] = dict(sorted(hist.items()))
    print(f"  tuiles avec ≥1 paquet dans la dernière image de chaque seconde : {dict(sorted(hist.items()))}")
    fr = [s["frames"] for s in secs]
    res["frames_per_s"] = {"mean": mean(fr), "min": min(fr), "max": max(fr)}
    print(f"  images traitées par seconde : moyenne {mean(fr):.2f}, min {min(fr)}, max {max(fr)}")
    return res


def structural_check(name, secs):
    """Hypothèse « échec = pose à cheval sur une transition d'état » : avec une pose e = 20 ms,
    la fraction de captures à cheval est e/durée_état = 20/100 (B) et 20/50 (H, V, D)."""
    out = {}
    for L in LANES:
        F = sum(s["lanes"][L]["fail"] for s in secs)
        A = sum(s["lanes"][L]["att"] for s in secs)
        out[L] = F / A if A else float("nan")
    print(f"  [{name}] taux d'échec par capture : " + ", ".join(f"{L} {100*v:.1f} %" for L, v in out.items())
          + " - fraction de poses à cheval (e=20 ms) : B 20 %, H/V/D 40 %")
    return out


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(HERE, "out", "trace_profile.json"))
    ap.add_argument("--trace2-offset", type=float, default=TRACE2_OFFSET_S,
                    help="décalage de la trace 2 (s) ; défaut : déduit de l'événement complete")
    args = ap.parse_args()

    s1, t1, l1 = load("m3_essai2_trace_avant_arret.jsonl")
    s2, t2, l2 = load("m3_essai2_trace_apres_reprise.jsonl")
    p1 = per_second(s1, t1)
    p2 = per_second(s2, t2)

    # Phases (temps de chaque trace).
    first_lock1 = l1[0]
    stable1 = [s for s in p1 if s["t"] > 9.0]                       # après les reverrouillages initiaux
    moving2 = [s for s in p2 if 2.0 < s["t"] <= 74.0]               # téléphone repris en main
    camera_on2 = [s for s in p2 if 2.0 < s["t"] <= 262.0]
    stable2 = [s for s in p2 if 74.0 < s["t"] <= 262.0]

    print("Traces réelles de l'essai 2 (research/reports/data). Taux PAR CAPTURE de tuile, pas par paquet émis.")
    print(f"Trace 1 : premier verrouillage à {first_lock1:.2f} s, {len(l1)} événements lock ; "
          f"trace 2 : {len(l2)} événements lock.")
    report = {
        "phase1_all_locked": phase_stats("Trace 1 (avant arrêt), t > 9 s", stable1),
        "phase2_moving": phase_stats("Trace 2, 2 < t ≤ 74 s (téléphone en mouvement)", moving2),
        "phase2_stable": phase_stats("Trace 2, 74 < t ≤ 262 s", stable2),
        "phase2_all": phase_stats("Trace 2, caméra active (2 < t ≤ 262 s)", camera_on2),
    }
    print("\nContrôle de l'hypothèse « pose à cheval sur une transition » :")
    report["structural_phase2_moving"] = structural_check("trace 2 en mouvement", moving2)
    report["structural_phase1"] = structural_check("trace 1 stable", stable1)

    # Rendement en symboles observé (borne grossière) : symboles uniques / symboles émis pendant le
    # temps verrouillé. Débit émis : 18 tuiles × (10 + 3×20) états/s × 15/16 (slots manifeste) / 8.
    sym_rate = TILES * (10 + 3 * 20) * 15 / 16 / 8
    lockt = FORCE_STOP_S - first_lock1
    print(f"\nSymboles de données émis par seconde (nominal 120 Hz) : {sym_rate:.2f}")
    print(f"Trace 1 : {s1[-1][None]['unique_symbols']} symboles uniques en {lockt:.1f} s depuis le 1er verrouillage "
          f"(≤ {sym_rate*lockt:.0f} émis) : rendement apparent {s1[-1][None]['unique_symbols']/(sym_rate*lockt):.3f}")
    print(f"Fin : {s1[-1][None]['unique_symbols']} + {s2[-1][None]['unique_symbols']} = "
          f"{s1[-1][None]['unique_symbols'] + s2[-1][None]['unique_symbols']} symboles uniques pour 16 × 1025 = 16400 requis")

    # Profil par seconde sur une horloge commune (t = 0 au début de la trace 1).
    prof = []
    for s in p1:
        prof.append({"t": s["t"], "frames": s["frames"], **{L: s["lanes"][L] for L in LANES},
                     "unique": s["unique"], "verified": s["verified"], "trace": 1})
    for s in p2:
        prof.append({"t": s["t"] + args.trace2_offset, "frames": s["frames"], **{L: s["lanes"][L] for L in LANES},
                     "unique": s["unique"], "verified": s["verified"], "trace": 2})
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    with open(args.out, "w", encoding="utf-8") as f:
        json.dump({"trace2_offset_s": args.trace2_offset, "force_stop_s": FORCE_STOP_S,
                   "first_lock_s": first_lock1, "per_second": prof, "stats": report}, f, indent=1)
    print(f"\nDécalage de la trace 2 : {args.trace2_offset:.1f} s (déduit de l'événement complete : "
          f"{trace2_offset_s():.2f} s ; l'heure de relance 17:23:15 donnerait 99 s)")
    print(f"Profil écrit : {os.path.relpath(args.out, ROOT)}")


if __name__ == "__main__":
    sys.exit(main())
