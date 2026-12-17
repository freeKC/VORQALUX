"""Convertit les motifs réels de pertes de blocs des rejeux du lot « hauts rendements » en
motifs simples pour `vorqalux fast-logical --loss-pattern` (lot L4 de l'ADR 0012).

Entrée (LECTURE SEULE) : `<HR>/<rejeu>/block_pattern.csv` et `<HR>/<rejeu>/state_codes.csv`
produits par `ff1-labreplay run … --split-visits` (README des pièces
`docs/reports/data/ff1_hauts_rendements/`). On retient la méthode figée : étalonnage
`a-hist64x2-w8`, combinaison `moyenne`, décodeur `entier_lot16`, permutation `etat-labo`
(colonne « p » du rapport des hauts rendements). `block_pattern.csv` donne, par visite évaluée
et par code, la chaîne des blocs décodés (`1`) ou perdus (`0`), dans l'ordre chronologique des
visites (même ordre que `state_codes.csv`, contrôlé ici par la colonne `state`).

Les états AFFICHÉS mais jamais vus (aucune image : A-r1-main2) n'ont pas de ligne : ils sont
réinsérés à leur place, tous blocs perdus (`*`), d'après la suite des numéros d'état (cycle de la
campagne : 255 états pour `bin-c2-h8`, numéros consécutifs). Le nombre d'états affichés obtenu
est comparé à celui du rapport (285, 160, 149, 221).

Sortie : `<out>/<nom>_c<id>.csv`, en-tête `rang,blocs,perdus,liste` (une ligne par état
affiché, rangs des blocs perdus séparés par `;`, `*` si tous), plus `motifs_resume.csv`
(états, états jamais vus, blocs perdus, taux). Fins de ligne LF.

Usage : PYTHONIOENCODING=utf-8 python -I -X utf8 motifs.py --hr D:/dev/VORQALUX/work/ff1/HR --out DIR
"""

import argparse
import csv
import os
import sys

CODES = {
    0: "LDPC(18720,6240)",
    1: "LDPC(16576,8288)",
    2: "LDPC(18088,10336)",
    3: "LDPC(18576,12384)",
    4: "LDPC(16512,12384)",
}

# (nom, rejeu, condition, étiquette, cycle d'états de la campagne, états affichés attendus)
SOURCES = [
    ("soir_t8", "soir_r1_c1", "1", "bin-c2-h8", 255, 285),
    ("soir_t6", "soir_r1_c23", "2", "bin-c2-h6", None, 160),
    ("r2_t8", "seanceA_r2", "1", "bin-c2-h8", 255, 149),
    ("main2_t8", "seanceA_main2", "1", "bin-c2-h8", 255, 221),
]

METHOD = {
    "calib": "a-hist64x2-w8",
    "combine": "moyenne",
    "decoder": "entier_lot16",
    "perm": "etat-labo",
}


def rows(path, cond, label, code):
    with open(path, encoding="utf-8", newline="") as f:
        for r in csv.DictReader(f):
            if (
                r["cond"] == cond
                and r["label"] == label
                and r["code"] == code
                and all(r[k] == v for k, v in METHOD.items() if k in r)
            ):
                yield r


def convert(hr, name, replay, cond, label, cycle, expected, code_id):
    code = CODES[code_id]
    bp = list(rows(os.path.join(hr, replay, "block_pattern.csv"), cond, label, code))
    sc = list(rows(os.path.join(hr, replay, "state_codes.csv"), cond, label, code))
    if len(bp) != len(sc) or not bp:
        raise SystemExit(f"{replay} {code} : {len(bp)} motifs pour {len(sc)} visites")
    out = []
    unseen = 0
    prev = None
    for p, s in zip(bp, sc):
        if p["state"] != s["state"]:
            raise SystemExit(f"{replay} : ordre des visites différent ({p['state']} / {s['state']})")
        st = int(s["state"])
        if prev is not None and cycle is not None:
            gap = (st - prev - 1) % cycle
            # Un état revu (second passage, même numéro) n'est pas un trou.
            if st != prev and gap > 0:
                for _ in range(gap):
                    out.append(None)
                    unseen += 1
        prev = st
        pat = p["pattern"].strip()
        if len(pat) != int(s["blocks"]):
            raise SystemExit(f"{replay} : motif de {len(pat)} blocs pour {s['blocks']}")
        out.append([j for j, c in enumerate(pat) if c == "0"])
    if len(out) != expected:
        raise SystemExit(f"{name} {code} : {len(out)} états affichés au lieu de {expected}")
    blocks = len(bp[0]["pattern"].strip())
    return blocks, out, unseen


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hr", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--codes", default="0,1,2,3,4")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    summary = [["motif", "code", "n", "etats", "jamais_vus", "blocs_par_etat", "blocs_perdus", "taux"]]
    for name, replay, cond, label, cycle, expected in SOURCES:
        for cid in [int(x) for x in a.codes.split(",")]:
            blocks, states, unseen = convert(a.hr, name, replay, cond, label, cycle, expected, cid)
            path = os.path.join(a.out, f"{name}_c{cid}.csv")
            lost_total = 0
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                f.write("rang,blocs,perdus,liste\n")
                for i, lost in enumerate(states):
                    if lost is None:
                        f.write(f"{i},{blocks},{blocks},*\n")
                        lost_total += blocks
                    else:
                        f.write(f"{i},{blocks},{len(lost)},{';'.join(map(str, lost))}\n")
                        lost_total += len(lost)
            rate = lost_total / (blocks * len(states))
            summary.append([name, cid, CODES[cid].replace(",", " "), len(states), unseen, blocks, lost_total, f"{rate:.6f}"])
    with open(os.path.join(a.out, "motifs_resume.csv"), "w", encoding="utf-8", newline="\n") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerows(summary)
    for r in summary:
        print(",".join(map(str, r)))


if __name__ == "__main__":
    sys.exit(main())
