"""Tabule un blocks.csv de ff1-labreplay en débit NET (métrique de l'ADR 0012).

usage : net_rates.py blocks.csv [calib] [combine] [decoder]
Net(eps) = symboles de 256 o par état x 256 x états/s / (1 + eps) x 0,998 / 1024, valable si la
part de blocs perdus p vérifie (1 - p) x (1 + eps) >= 1,01 (1 % de marge RaptorQ).
Net_max = brut x (1 - p) x 0,998 / 1,01 (réserve minimale couvrant les pertes mesurées).
La borne basse reprend le rapport utile_lo_states / utile du CSV (Wilson par états, m_eff).
"""
import csv, re, sys

path = sys.argv[1]
calib = sys.argv[2] if len(sys.argv) > 2 else "a-hist64x2-w8"
combine = sys.argv[3] if len(sys.argv) > 3 else "moyenne"
decoder = sys.argv[4] if len(sys.argv) > 4 else "entier_lot16"

rows = [r for r in csv.DictReader(open(path, encoding="utf-8"))
        if r["calib"] == calib and r["combine"] == combine and r["decoder"] == decoder]
print(f"# {path}\n# calib={calib} combine={combine} decoder={decoder} lignes={len(rows)}")
print("cond | code | états | blocs ok/éval | m | sym/état | états/s | labo k/8 [lo] | brut sym | "
      "p % | net eps=10% | valide | net_max [lo] | eps_min %")
for r in rows:
    n, k = int(r["n"]), int(r["k"])
    states = int(r["states"])
    disp, ev, ok = int(r["blocks_displayed"]), int(r["blocks_evaluated"]), int(r["blocks_ok"])
    if states == 0 or ev == 0:
        continue
    aligned = (k - 96) % 2048 == 0
    m = (k - 96) // 2048 if aligned else (k // 8 - 12) // 256
    bps = disp / states
    sym = bps * m - 1
    dur = float(r["duration_tx_s"]) or float(r["duration_format_s"])
    sps = states / dur
    brut = sym * 256 * sps / 1024
    q = ok / ev
    p = 1 - q
    net10 = brut / 1.10 * 0.998
    valid = q * 1.10 >= 1.01
    netmax = brut * q * 0.998 / 1.01
    utile = float(r["utile_tx_kio_s"] or 0)
    lo = float(r["utile_lo_states_tx_kio_s"] or 0)
    ratio = lo / utile if utile > 0 else 0.0
    eps_min = (1.01 / q - 1) * 100 if q > 0 else float("inf")
    tag = "" if aligned else " (non aligné)"
    print(f"{r['label']} | {r['code']}{tag} | {states} | {ok}/{ev} | {m} | {sym:.1f} | {sps:.3f} | "
          f"{utile:.1f} [{lo:.1f}] | {brut:.1f} | {p*100:.2f} | {net10:.1f} | {'oui' if valid else 'NON'} | "
          f"{netmax:.1f} [{netmax*ratio:.1f}] | {eps_min:.1f}")
