#!/usr/bin/env python3
"""Agrège results.jsonl de la campagne de PRÉDICTION (SIMULATION vq-sim) en tableaux Markdown.

Usage : python3 summarize.py <results.jsonl>

Chaque configuration est décrite par ses écarts à la référence (1080p30, occupation 0,7,
sigma 1,0, bruit typ, exposition 1/120 s, rolling shutter par défaut, voies BHVD, cadence
normale) ; les valeurs sont des moyennes sur les graines (phases écran/caméra) avec min–max.
"""
import json
import sys
from collections import defaultdict

BASE = {
    "sensor": [1920, 1080], "fps": 30.0, "occ_width": 0.7, "sigma": 1.0, "noise": "typ",
    "exposure_s": 1 / 120, "cadence": "normal", "lanes_cfg": "bhvd", "motion": [0.0, 0.0],
    "response_s": 0.003, "panel": {"gamma": 2.2, "black": 0.004, "peak": 0.85},
    "tilt": [2.0, 6.0, -4.0], "structured": False, "pwm_hz": 0.0,
}
DEFAULT_READOUT = {(1080, 30.0): 0.020, (2160, 30.0): 0.028, (1080, 60.0): 0.012}


def fr(x, n=2):
    if x is None:
        return "–"
    return f"{x:.{n}f}".replace(".", ",")


def label(d):
    parts = []
    if d["sensor"] != BASE["sensor"] or d["fps"] != BASE["fps"]:
        parts.append(f"{d['sensor'][1]}p{int(d['fps'])}")
    for k, name in [("occ_width", "occ"), ("sigma", "σ"), ("noise", "bruit"),
                    ("cadence", "cadence"), ("lanes_cfg", "voies"), ("response_s", "réponse")]:
        if d[k] != BASE[k]:
            parts.append(f"{name}={d[k]}")
    if abs(d["exposure_s"] - BASE["exposure_s"]) > 1e-9:
        parts.append(f"expo={d['exposure_s'] * 1000:g} ms")
    ro = DEFAULT_READOUT.get((d["sensor"][1], d["fps"]))
    if ro is None or abs(d["readout_s"] - ro) > 1e-9:
        parts.append(f"readout={d['readout_s'] * 1000:g} ms")
    if d["motion"] != BASE["motion"]:
        parts.append(f"bougé={d['motion'][0]:g}/{d['motion'][1]:g} px/s")
    if d["panel"] != BASE["panel"]:
        p = d["panel"]
        parts.append(f"panneau γ={p['gamma']} noir={p['black']} pic={p['peak']}")
    if d["tilt"] != BASE["tilt"]:
        parts.append("inclinaison {:g}/{:g}/{:g}°".format(*d["tilt"]))
    if d["structured"]:
        parts.append("sous-pixels+Bayer+ISP")
    if d["pwm_hz"]:
        parts.append(f"PWM {d['pwm_hz']:g} Hz")
    return ", ".join(parts) if parts else "référence"


def key(d):
    return (d["screen"], d["mode"], label(d))


def stats(v):
    v = [x for x in v if x is not None]
    if not v:
        return None, None, None
    return sum(v) / len(v), min(v), max(v)


def main():
    rows = []
    for line in open(sys.argv[1], encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        d = json.loads(line)
        if "error" in d:
            print(f"ERREUR {d.get('tag')}: {d['error']}", file=sys.stderr)
            continue
        rows.append(d)
    groups = defaultdict(list)
    for d in rows:
        groups[key(d)].append(d)

    for screen in ["A", "B"]:
        print(f"\n### Écran {screen} - taux par voie (mode rates)\n")
        print("| Configuration | graines | macro-cellule (px caméra) | captures verrouillées | "
              "couverture B | H | V | D | paquets distincts/s (total) | captures à cheval B / H | "
              "succès tuile pure (≥0,98) B / H | succès tuile mélangée (<0,9) B / H |")
        print("|---|---:|---:|---:|---|---|---|---|---:|---|---|---|")
        for (s, mode, lab), ds in sorted(groups.items(), key=lambda kv: kv[0]):
            if s != screen or mode != "rates":
                continue
            n = len(ds)
            mc = stats([d["macro_cell_cam_px_measured"] for d in ds])[0]
            lock = sum(d["locked"] for d in ds) / max(1, sum(d["captures"] for d in ds))
            cov = {}
            strad = {}
            pure = {}
            mixed = {}
            tot = []
            for d in ds:
                t = 0.0
                for l in d["lanes"]:
                    cov.setdefault(l["lane"], []).append(l["coverage"])
                    strad.setdefault(l["lane"], []).append(l["straddle_capture_frac"])
                    b = l["purity_buckets"]
                    pure.setdefault(l["lane"], [0, 0])
                    pure[l["lane"]][0] += b[0]["tiles"]
                    pure[l["lane"]][1] += b[0]["decoded"]
                    mixed.setdefault(l["lane"], [0, 0])
                    for bb in b[2:]:
                        mixed[l["lane"]][0] += bb["tiles"]
                        mixed[l["lane"]][1] += bb["decoded"]
                    t += l["distinct_pps"]
                tot.append(t)

            def c(lane):
                if lane not in cov:
                    return "–"
                m, lo, hi = stats(cov[lane])
                return f"{fr(m)} ({fr(lo)}–{fr(hi)})"

            def rate(dct, lane):
                if lane not in dct or dct[lane][0] == 0:
                    return "–"
                return fr(dct[lane][1] / dct[lane][0])

            sb = fr(stats(strad.get("B", []))[0]) if "B" in strad else "–"
            sh = fr(stats(strad.get("H", []))[0]) if "H" in strad else "–"
            print(f"| {lab} | {n} | {fr(mc, 1)} | {fr(100 * lock, 0)} % | {c('B')} | {c('H')} | "
                  f"{c('V')} | {c('D')} | {fr(stats(tot)[0], 0)} | {sb} / {sh} | "
                  f"{rate(pure, 'B')} / {rate(pure, 'H')} | {rate(mixed, 'B')} / {rate(mixed, 'H')} |")

    print("\n### Transferts 1 Mio (mode transfer)\n")
    print("| Écran | Configuration | graine | statut | temps simulé (s) | chunks vérifiés (s) | "
          "captures | fragments nouveaux B/H/V/D |")
    print("|---|---|---:|---|---:|---|---:|---|")
    for d in sorted([d for d in rows if d["mode"] == "transfer"],
                    key=lambda d: (d["screen"], label(d), d["seed"])):
        t = d["transfer"]
        frag = "/".join(str(l["fragments_new"]) for l in t["lanes"])
        ct = ", ".join(fr(x, 1) for x in t["chunk_times_s"])
        print(f"| {d['screen']} | {label(d)} | {d['seed']} | {t['status']} | "
              f"{fr(t['simulated_seconds'], 1)} | {ct} | {d['captures']} | {frag} |")

    print("\n### Décodage selon la pureté temporelle de la tuile (toutes exécutions rates, "
          "par écran et voie)\n")
    edges = ["≥ 0,98", "0,90–0,98", "0,75–0,90", "0,50–0,75", "< 0,50"]
    print("| Écran | Voie | " + " | ".join(edges) + " |")
    print("|---|---|" + "---|" * len(edges))
    for screen in ["A", "B"]:
        for lane in ["B", "H", "V", "D"]:
            acc = [[0, 0] for _ in edges]
            for d in rows:
                if d["screen"] != screen or d["mode"] != "rates":
                    continue
                for l in d["lanes"]:
                    if l["lane"] != lane:
                        continue
                    for i, b in enumerate(l["purity_buckets"]):
                        acc[i][0] += b["tiles"]
                        acc[i][1] += b["decoded"]
            cells = [f"{fr(ok / n)} (n={n})" if n else "–" for n, ok in acc]
            print(f"| {screen} | {lane} | " + " | ".join(cells) + " |")
    und = sum(l["undetected_errors"] for d in rows for l in d["lanes"])
    print(f"\nPaquets validés (RS+CRC) ne correspondant à aucun mot émis, toutes exécutions : {und}")
    print(f"Exécutions agrégées : {len(rows)}")


if __name__ == "__main__":
    main()
