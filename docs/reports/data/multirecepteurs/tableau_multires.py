"""Information par émission et par classe (étage Haar ou taille de cellule du témoin) dans le
rejeu multirésolution de la rafale réelle A-d1 (multires.csv de `vqlab multires`).

Usage : python -I -X utf8 docs/reports/data/multirecepteurs/tableau_multires.py <multires.csv>
        [--out DIR] [--suffix _s0]
Écrit multires_information<suffixe>.csv (une ligne par facteur × émission × classe ; colonne
`sigma_px` = flou ajouté) et imprime deux tableaux Markdown (information totale ; information par
classe des paires du §6.1).
Nature : ÷1 = MESURE (rafale réelle, analyse identique à celle de la séance, aucun flou ajouté) ;
÷1,5, ÷2, ÷3 = REJEU dégradé NON VALIDÉ (MODULATIONS.md §5 : intégration en lumière linéaire,
flou ajouté σ de la colonne `sigma_px` — 0,8 px dans multires_information.csv, 0 dans
multires_information_s0.csv —, bruit 1 code ; 6 états par condition).
"""

import csv
import os
import sys

PAIRS = ["p1d2-c2-rs", "mix248-prop-rs", "mix248-equi-rs", "mix248-prop-b-rs", "p1d3-c1-rs",
         "p1d3-c1-fins-rs", "mix1248-prop-rs", "bin-c2-rs", "bin-c3-rs", "bin-c4-rs", "bin-c8-rs",
         "pam4-c4-rs", "p0-c2-rs", "p1d2-c1-rs"]


def fr(x, nd=1):
    return f"{x:,.{nd}f}".replace(",", " ").replace(".", ",")


def main():
    path = sys.argv[1]
    out_dir = os.path.dirname(os.path.abspath(__file__))
    suffix = sys.argv[sys.argv.index("--suffix") + 1] if "--suffix" in sys.argv else ""
    if "--out" in sys.argv:
        out_dir = sys.argv[sys.argv.index("--out") + 1]
    rows = list(csv.DictReader(open(path, encoding="utf-8")))
    factors = sorted({float(r["factor"]) for r in rows})
    out = []
    for r in rows:
        out.append({
            "facteur": r["factor"], "capteur": f'{r["sensor_w"]}x{r["sensor_h"]}',
            "px_capteur_par_px_ecran": r["sensor_px_per_screen_px"],
            "images_identifiees": r["frames_identified"], "sigma_px": r["sigma_px"],
            "emission": r["label"],
            "classe": r["stage"], "taille_px": r["feature_px"], "ser": r["ser"],
            "mi_bits": r["mi_bits"], "snr_db": r["snr_db"], "gain": r["gain"],
            "information_kio_s": f'{float(r["information_bit_s"] or 0) / 8 / 1024:.2f}',
            "utile_rs_kio_s": (f'{float(r["utile_final_octet_s"]) / 1024:.2f}'
                               if r["utile_final_octet_s"] not in ("", None) else ""),
            "nature": "MESURE" if float(r["factor"]) == 1 else "REJEU NON VALIDÉ",
        })
    with open(os.path.join(out_dir, f"multires_information{suffix}.csv"), "w", encoding="utf-8",
              newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(out[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(out)
    idx = {(float(r["factor"]), r["label"], r["stage"]): r for r in rows}
    print("| Émission | " + " | ".join(f"÷{f:g}".replace(".", ",") for f in factors) + " |")
    print("|---|" + "---|" * len(factors))
    for lab in PAIRS:
        cells = []
        for f in factors:
            r = idx.get((f, lab, "*"))
            cells.append(fr(float(r["information_bit_s"]) / 8192) if r else "—")
        print(f"| `{lab}` | " + " | ".join(cells) + " |")
    print()
    print("| Émission | classe | " + " | ".join(f"÷{f:g}".replace(".", ",") for f in factors)
          + " |")
    print("|---|---|" + "---|" * len(factors))
    for lab in PAIRS:
        stages = [r["stage"] for r in rows if float(r["factor"]) == 1 and r["label"] == lab
                  and r["stage"] != "*"]
        for st in stages:
            cells = []
            for f in factors:
                r = idx.get((f, lab, st))
                cells.append(f'{fr(float(r["information_bit_s"]) / 8192)} ({fr(float(r["mi_bits"]), 3)} ; {fr(float(r["snr_db"]))} dB)'
                             if r else "—")
            print(f"| `{lab}` | {st} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
