#!/usr/bin/env python3
"""Question (c) : confronte une étape « temps » mesurée aux prédictions du modèle temporel de
RESONANCE.md (research/lab/tools/resonance/timing_model.py), sans rien supposer de plus que ce modèle.

Usage : python -I -X utf8 research/lab/tools/seance1/predict_temps.py <dossier d'étape> [--tau-ms 0,2,4.5]

Pour chaque condition de données (binaire) de la campagne filmée :
  - rangée : fraction de poses propres d'UNE rangée (pureté ≥ 0,95 ⇔ α_max = 0,05), moyennée sur
    la phase - à comparer à `clean_row_fraction` mesuré (rangées propres / rangées attribuées) ;
  - état entier : fraction des états dont une même image contient toutes les rangées de la zone
    de données propres - à comparer à `fraction_states_clean`. Sous obturateur déroulant, la zone
    de données est lue en R_zone = skew × (hauteur de la zone en lignes capteur / hauteur capteur) :
    on l'ajoute à la pose (E_eff = E + R_zone). Le balayage de la dalle (inconnu, SUPPOSÉ nul ici)
    peut augmenter ou réduire R_zone : un écart systématique le mesure.
τ (temps de réponse de la dalle) est SUPPOSÉ et balayé (défaut 0 ; 2 ; 4,5 ms). Les cadences sont
celles de l'étape (run.json : 1e9/frame_duration_ns si imposée), le skew et l'échelle sont lus
dans la capture (frames.jsonl) et l'analyse (frames.csv). Écrit <étape>/predict_temps.csv.
Une étape produite par `vqlab simulate` est une SIMULATION : l'écart y mesure le modèle, pas le
matériel.
"""
import csv
import json
import os
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "resonance"))
import timing_model as tm  # noqa: E402

ZONE_ROWS = {"A": (1600, 2000), "B": (880, 1080)}  # hauteur de la zone de données / écran (FORMAT.md §3)


def fnum(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return None


def plan_mode(step, taus, skew_ms, scale):
    """Prédictions AVANT la mesure pour une étape du plan (CALCULÉ ; skew et échelle SUPPOSÉS)."""
    plan = os.path.join(HERE, "..", "..", "campaigns", "seance1", "plan.tsv")
    lines = [ln.rstrip("\n").split("\t") for ln in open(plan, encoding="utf-8") if not ln.startswith("#")]
    head, body = lines[0], lines[1:]
    row = next((dict(zip(head, r)) for r in body if r[0] == step), None)
    if row is None:
        print(f"étape {step} absente de {plan}")
        return 2
    camp = json.load(open(os.path.join(HERE, "..", "..", "campaigns", row["campaign"]), encoding="utf-8"))
    f = camp["display"]["refresh_hz"]
    rate = 1e9 / int(row["frame_duration_ns"]) if row["frame_duration_ns"] != "-" else float(row["fps"])
    e_s = (8000 if row["exposure"] == "S" else int(row["exposure"])) / 1e6
    sensor_h = int(row["size"].split("x")[1])
    zone_h, _ = ZONE_ROWS[row["screen"]]
    r_zone = skew_ms / 1e3 * min(1.0, zone_h * scale / sensor_h)
    print(f"== {step} PRÉDICTION (CALCULÉ ; skew {skew_ms} ms et échelle {scale} SUPPOSÉS) : "
          f"{rate:.3f} i/s, pose {e_s * 1e3:.1f} ms, R_zone {r_zone * 1e3:.2f} ms, τ ∈ {taus} ms")
    print("  label | états/s | rangée propre (par τ) | état entier capté (par τ) | E_max 1 pose garantie (τ=2 ms)")
    for c in camp["conditions"]:
        if c["modulation"] == "temporal_step":
            continue
        t_state = c["hold"] / f
        pr_row = [tm.phase_sweep(t_state, 1 / rate, e_s, t / 1e3, 0.05)["frame_ok_mean"] for t in taus]
        pr_st = [tm.phase_sweep(t_state, 1 / rate, e_s + r_zone, t / 1e3, 0.0)["state_capture_mean"] for t in taus]
        emax = tm.max_exposure(t_state, 1 / rate, 2e-3, 0.0, 1) * 1e3
        print(f"  {c['label']} | {f / c['hold']:.2f} | " + " / ".join(f"{v:.3f}" for v in pr_row) + " | "
              + " / ".join(f"{v:.3f}" for v in pr_st) + f" | {emax:.1f} ms")
    return 0


def main():
    argv = sys.argv[1:]

    def opt(name, default):
        if name in argv:
            i = argv.index(name)
            v = argv[i + 1]
            del argv[i:i + 2]
            return v
        return default

    taus = [float(x) for x in opt("--tau-ms", "0,2,4.5").split(",")]
    plan_step = opt("--plan", None)
    skew_ms = float(opt("--skew-ms", "6.54"))
    scale = float(opt("--scale", "0.486"))
    if plan_step:
        return plan_mode(plan_step, taus, skew_ms, scale)
    args = [a for a in argv if not a.startswith("--")]
    if len(args) != 1:
        print(__doc__)
        return 2
    run = args[0]
    rj = json.load(open(os.path.join(run, "run.json"), encoding="utf-8"))
    camp = json.load(open(rj["campaign"], encoding="utf-8"))
    cap = os.path.join(run, "capture", rj["set"])
    frames = [json.loads(line) for line in open(os.path.join(cap, "frames.jsonl"), encoding="utf-8") if line.strip()]
    skews = [f["rolling_shutter_skew_ns"] for f in frames if f.get("rolling_shutter_skew_ns")]
    exps = [f["exposure_ns"] for f in frames if f.get("exposure_ns")]
    e_s = (statistics.median(exps) if exps else rj["exposure_us"] * 1000) / 1e9
    with open(os.path.join(run, "analyse", "frames.csv"), encoding="utf-8", newline="") as fh:
        scales = [fnum(r["scale"]) for r in csv.DictReader(fh) if fnum(r.get("scale"))]
    with open(os.path.join(run, "analyse", "conditions.csv"), encoding="utf-8", newline="") as fh:
        meas = {r["label"]: r for r in csv.DictReader(fh)}
    sensor_h = int(rj["size"].split("x")[1])
    zone_h, _ = ZONE_ROWS[rj["screen"]]
    r_zone = None
    if skews and scales:
        r_zone = statistics.median(skews) / 1e9 * min(1.0, zone_h * statistics.median(scales) / sensor_h)
    t_frame = 1.0 / float(rj["rate_hz"])
    f = float(rj["refresh_hz"])
    nature = "SIMULATION" if rj.get("mode") == "simulate" else "mesure physique"
    print(f"== {rj['step']} ({nature}) : {1 / t_frame:.3f} i/s, pose {e_s * 1e3:.3f} ms, "
          f"R_zone {'inconnu' if r_zone is None else f'{r_zone * 1e3:.2f} ms'} "
          f"(skew {statistics.median(skews) / 1e6 if skews else float('nan'):.2f} ms, échelle "
          f"{statistics.median(scales) if scales else float('nan'):.3f}), τ SUPPOSÉ ∈ {taus} ms")
    rows = []
    head = ["label", "hold", "states_per_s", "clean_row_fraction_mesure"] + \
        [f"rangee_predit_tau{t:g}" for t in taus] + ["fraction_states_clean_mesure"] + \
        [f"etat_predit_tau{t:g}" for t in taus] + ["emax_1_pose_ms_tau2"]
    print("  " + " | ".join(head))
    for c in camp["conditions"]:
        if c["modulation"] == "temporal_step" or c["label"] not in meas:
            continue
        t_state = c["hold"] / f
        m = meas[c["label"]]
        pr_row = [tm.phase_sweep(t_state, t_frame, e_s, t / 1e3, 0.05)["frame_ok_mean"] for t in taus]
        pr_state = []
        for t in taus:
            if r_zone is None:
                pr_state.append(None)
            else:
                pr_state.append(tm.phase_sweep(t_state, t_frame, e_s + r_zone, t / 1e3, 0.0)["state_capture_mean"])
        emax = tm.max_exposure(t_state, t_frame, 2e-3, 0.0, 1) * 1e3
        row = [c["label"], c["hold"], f"{f / c['hold']:.3f}", m.get("clean_row_fraction")] + \
            [f"{v:.3f}" for v in pr_row] + [m.get("fraction_states_clean")] + \
            ["" if v is None else f"{v:.3f}" for v in pr_state] + [f"{emax:.1f}"]
        rows.append(row)
        print("  " + " | ".join(str(x) for x in row))
    with open(os.path.join(run, "predict_temps.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["nature"] + head)
        for r in rows:
            w.writerow([nature] + r)
    return 0


if __name__ == "__main__":
    sys.exit(main())
