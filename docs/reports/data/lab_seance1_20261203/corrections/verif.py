# Vérification indépendante des constats des relectures (séance 1, A-d1-partiel).
import csv, json, sys, statistics, collections, os

W = "D:/dev/VORQALUX/work/lab/seance1-20261203"
A = W + "/A-d1-partiel"
K = 1024.0

def rows(p):
    with open(p, newline="", encoding="utf-8") as f:
        return list(csv.DictReader(f))

print("=== 1. Journal de l'émetteur : rapport par tour et état tronqué ===")
per = collections.defaultdict(lambda: [0, 0, 0])
dist = collections.Counter()
last = None
with open(W + "/A-d1/tx_log.jsonl", encoding="utf-8") as f:
    for line in f:
        d = json.loads(line)
        if d.get("type") != "state":
            continue
        k = (d["tour"], d["cond"])
        per[k][0] += d["refreshes_est"]; per[k][1] += d["hold"]; per[k][2] += 1
        dist[(d["refreshes_est"], d["hold"])] += 1
        last = d
print("distribution (refreshes_est, hold) :", dict(dist))
print("dernier état :", {x: last[x] for x in ("tour", "cond", "state", "hold", "presents", "refreshes_est")})
for c in (2, 6, 15, 16, 17, 19, 20):
    print(" cond", c, {t: round(per[(t, c)][0] / per[(t, c)][1], 4) for t in range(3) if (t, c) in per},
          "global", round(sum(per[(t, c)][0] for t in range(3)) / sum(per[(t, c)][1] for t in range(3)), 4))

print("\n=== 2. conditions.csv ===")
C = {r["label"]: r for r in rows(A + "/analyse/conditions.csv")}
print("nombre de conditions :", len(C))
for lab in ("bin-c1", "bin-c2", "bin-c2-rs", "bin-c3-rs", "bin-c4-rs", "bin-c8-rs", "pam4-c4-rs", "pam8-c4", "p0-c2-rs",
            "p1d2-c1-rs", "p1d2-c1-forts", "p1d2-c2-rs", "p1d3-c1-rs", "p1d3-c1-fins-rs",
            "mix248-equi-rs", "mix248-prop-b-rs", "mix248-prop-rs", "mix1248-prop-rs"):
    r = C[lab]
    T = float(r["duration_s"])
    bd = float(r["blocks_displayed"] or 0)
    lo = float(r["verified_fraction_states_ci95_lo"] or 0); hi = float(r["verified_fraction_states_ci95_hi"] or 0)
    u = float(r["utile_final_octet_s"] or 0) / K
    lok = bd * 187 * lo / T / K; hik = bd * 187 * hi / T / K
    print(f" {lab:18s} T={T:.6f} ratio={r['tx_refresh_ratio']} clean={r['states_clean']}/{r['states_displayed']} "
          f"crf={float(r['clean_row_fraction']):.3f} ser={float(r['ser'])*100:.1f}% mi={float(r['mi_bits']):.3f} "
          f"info={float(r['information_bit_s'])/8192:.1f} utileRS={u:.1f} [{lok:.1f} ; {hik:.1f}] "
          f"blocs={r['blocks_unique_verified']}/{r['blocks_displayed']}")

print("\n=== 3. best.csv ===")
for r in rows(A + "/codes/best.csv"):
    if not r["best_octet_s"]:
        print(f" {r['label']:18s} aucun code"); continue
    print(f" {r['label']:18s} {float(r['best_octet_s'])/K:7.1f} [{float(r['best_ci_lo_states'])/K:.1f} ; "
          f"{float(r['best_ci_hi_states'])/K:.1f}] {r['best_code']} {r['best_interleave']} bler={r['best_bler']} "
          f"cls={(float(r['best_per_class_octet_s'])/K if r['best_per_class_octet_s'] else float('nan')):.1f} "
          f"rs191={float(r['rs191_dur_octet_s'] or 0)/K:.1f} | {r['per_class'][:120]}")

print("\n=== 4. stages.csv ===")
for r in rows(A + "/analyse/stages.csv"):
    if r["stage"] == "B" or r["feature_px"] in ("1", "2", "4"):
        print(f" {r['label']:18s} {r['stage']:3s} fpx={r['feature_px']} amp_nom={r['nominal_amplitude']} snr={r['snr_db']} "
              f"ber={float(r['ber'])*100:.1f}% mi={r['mi_bits']}")

print("\n=== 5. Réglage : résidu sur images verrouillées ===")
R = [r for r in rows(W + "/A-reglage/analyse/frames.csv") if r["locked"] in ("1", "true", "True")]
rms = sorted(float(r["rms_px"]) for r in R); sc = sorted(float(r["scale"]) for r in R)
print(f" n={len(R)} rms min={rms[0]:.3f} med={statistics.median(rms):.3f} max={rms[-1]:.3f} "
      f"scale med={statistics.median(sc):.4f} markers={set(r['markers'] for r in R)}")

print("\n=== 6. A-d1 : images non identifiées ===")
F = rows(A + "/analyse/frames.csv")
un = [int(r["index"]) for r in F if not r["header_top"] and not r["header_bottom"]]
print(" non identifiées (sans en-tête) :", len(un), un)
print(" locked :", sum(r["locked"] in ("1", "true", "True") for r in F), "/", len(F))

print("\n=== 7. Rapatriement ===")
cap = W + "/A-d1/capture-interrompu/s1_A-d1_091552/"
t0 = os.path.getmtime(cap + "frames.jsonl"); t1 = os.path.getmtime(cap + "luma.raw"); s = os.path.getsize(cap + "luma.raw")
print(f" {s} o en {t1-t0:.2f} s = {s/(t1-t0)/2**20:.2f} Mio/s")
