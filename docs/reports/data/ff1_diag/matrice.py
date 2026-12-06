"""Validation (iv) de `ff1-labreplay ff1-run` (SIMULATION, caméra synthétique `fast-synth`).

Pour chaque rafale (dossier de `cas.sh` : `tx_txlog.jsonl`, `synth.json`, `dec/rapport/codes.csv`
de `vorqalux fast-decode`, `diag/blocks.csv` de `ff1-run`), rend une ligne par (rafale, code
FF1) : pertes de blocs PRÉDITES par le rejeu en coset de cette rafale, et, si une rafale RÉELLE
au même code existe sur le même canal (même flou, même graine de caméra), ses pertes mesurées par
`fast-decode`. Le canal est désigné par le flou de la caméra (`--blur`, lu dans `synth.json`).

Usage : python -I -X utf8 matrice.py DOSSIER [DOSSIER ...] > matrice.csv
"""
import csv
import json
import os
import sys


def blur_of(d):
    """σ de la PSF du canal (`cap/synth_channel.json` : `optics.psf_sigma_px`)."""
    c = json.load(open(os.path.join(d, "cap", "synth_channel.json"), encoding="utf-8"))
    return float(c["optics"]["psf_sigma_px"])


def displayed(d):
    for line in open(os.path.join(d, "tx_txlog.jsonl"), encoding="utf-8"):
        j = json.loads(line)
        if j.get("type") == "start":
            return int(j["emission"]["format"]["code"])
    raise SystemExit(f"{d} : pas de ligne start")


FF1 = {"LDPC(18720,6240)": 0, "LDPC(16576,8288)": 1, "LDPC(18088,10336)": 2,
       "LDPC(18576,12384)": 3, "LDPC(16512,12384)": 4, "LDPC(18040,14432)": 5,
       "LDPC(19776,16480)": 6}


def main(dirs):
    bursts = []
    for d in dirs:
        real = {}
        p = os.path.join(d, "dec", "rapport", "codes.csv")
        if os.path.exists(p):
            for r in csv.DictReader(open(p, encoding="utf-8")):
                real[int(r["code"])] = (int(r["blocs"]), int(r["decodes"]))
        coset = {}
        p = os.path.join(d, "diag", "blocks.csv")
        if os.path.exists(p):
            for r in csv.DictReader(open(p, encoding="utf-8")):
                if r["calib"] == "a-hist64x2-w8" and r["code"] in FF1:
                    coset[FF1[r["code"]]] = (int(r["blocks_displayed"]), int(r["blocks_ok"]),
                                             int(r["undetected"]))
        bursts.append((os.path.basename(os.path.normpath(d)), blur_of(d), displayed(d), real, coset))
    w = csv.writer(sys.stdout, lineterminator="\n")
    w.writerow(["rafale", "flou_px", "code_affiche", "code_evalue", "coset_blocs", "coset_perdus",
                "coset_perdus_pct", "coset_mots_faux", "reelle_rafale", "reelle_blocs",
                "reelle_perdus", "reelle_perdus_pct", "ecart_points"])
    for name, blur, disp, _, coset in bursts:
        for code in sorted(coset):
            n, ok, und = coset[code]
            pc = 100.0 * (n - ok) / n if n else float("nan")
            twin = [b for b in bursts if b[1] == blur and b[2] == code]
            if twin:
                tn, tok = twin[0][3].get(code, (0, 0))
                tp = 100.0 * (tn - tok) / tn if tn else float("nan")
                w.writerow([name, blur, disp, code, n, n - ok, f"{pc:.3f}", und, twin[0][0], tn,
                            tn - tok, f"{tp:.3f}", f"{pc - tp:+.3f}"])
            else:
                w.writerow([name, blur, disp, code, n, n - ok, f"{pc:.3f}", und, "", "", "", "", ""])


if __name__ == "__main__":
    main(sys.argv[1:])
