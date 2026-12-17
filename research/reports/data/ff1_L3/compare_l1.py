"""Lot L3, critère (e) : non-régression du lot L1.

Compare le `blocks.csv` d'un nouveau passage de `ff1-labreplay run` à celui du lot L1
(`docs/reports/data/ff1_L1/blocks.csv`, passage de référence run3) : même clé (condition,
règle, étalonnage, permutation, code, décodeur), écart de blocs corrects (`blocks_ok`), de mots
faux à syndrome nul (`undetected`) et d'itérations moyennes. Usage :

    python -I -B -X utf8 compare_l1.py <ancien blocks.csv> <nouveau blocks.csv> <sortie.txt>
"""
import csv
import sys

KEY = ("cond", "label", "combine", "calib", "sweep", "perm", "code", "n", "k", "decoder")


def load(path):
    with open(path, encoding="utf-8") as f:
        return {tuple(r[k] for k in KEY): r for r in csv.DictReader(f)}


def main(old_path, new_path, out_path):
    old, new = load(old_path), load(new_path)
    common = sorted(set(old) & set(new))
    only_old = sorted(set(old) - set(new))
    only_new = sorted(set(new) - set(old))
    diffs = []
    max_ok = 0
    same_ok = same_und = same_iter = 0
    for k in common:
        a, b = old[k], new[k]
        d_ok = int(b["blocks_ok"]) - int(a["blocks_ok"])
        d_und = int(b["undetected"]) - int(a["undetected"])
        same_ok += d_ok == 0
        same_und += d_und == 0
        same_iter += a["iter_mean"] == b["iter_mean"]
        max_ok = max(max_ok, abs(d_ok))
        if d_ok or d_und or a["blocks_evaluated"] != b["blocks_evaluated"]:
            diffs.append((k, a["blocks_ok"], b["blocks_ok"], a["undetected"], b["undetected"]))
    lines = [
        "# Lot L3, critère (e) : blocks.csv du lot L1 (run3) contre nouveau passage",
        f"# ancien : {old_path}",
        f"# nouveau : {new_path}",
        f"lignes_communes {len(common)}",
        f"lignes_seulement_anciennes {len(only_old)}",
        f"lignes_seulement_nouvelles {len(only_new)}",
        f"blocs_ok_identiques {same_ok}",
        f"mots_faux_identiques {same_und}",
        f"iterations_moyennes_identiques {same_iter}",
        f"ecart_max_blocs_ok {max_ok}",
        f"lignes_differentes {len(diffs)}",
    ]
    for d in diffs[:50]:
        lines.append("diff " + ";".join(d[0]) + f" ok {d[1]}->{d[2]} faux {d[3]}->{d[4]}")
    verdict = "REUSSI" if max_ok <= 1 and not only_old else "ECHEC"
    lines.append(f"verdict_pm1_bloc {verdict}")
    with open(out_path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main(*sys.argv[1:4])
