"""Rejeux de contrôle de la rafale du soir, tenue 8 (REJEU, méthode figée a-hist64x2-w8, entier
par lots de 16) : comparaisons APPARIÉES état par état.

- `combines` : règle « meilleure » (une seule observation, la meilleure) contre « moyenne » sur
  les MÊMES visites (rejeu `--combines meilleure,moyenne --split-visits`) ; contrôle que les
  lignes « moyenne » sont identiques au rejeu de référence ; par code et par nombre d'images de
  la visite : blocs corrects, visites complètes sous une seule des deux règles (paires
  discordantes), test du signe exact (bilatéral) sur ces paires.
- `visites` : visites séparées (`--split-visits`, ordre chronologique de l'étalonnage) contre
  visites réunies (sans l'option : un état revu est réuni en un seul, ordre des numéros d'état) :
  totaux par code, et blocs corrects des états vus une seule fois (mêmes observations, seule la
  fenêtre causale de l'étalonnage diffère).

Usage :
  python -I -X utf8 apparie.py combines <rejeu combines> <rejeu de référence>
  python -I -X utf8 apparie.py visites <rejeu séparé> <rejeu réuni>
"""
import csv
import math
import os
import sys

CODES = ["LDPC(18720,6240)", "LDPC(16576,8288)", "LDPC(18088,10336)", "LDPC(18576,12384)",
         "LDPC(16512,12384)", "LDPC(18040,14432)", "LDPC(19776,16480)"]


def read(rep, name):
    with open(os.path.join(rep, name), encoding="utf-8") as f:
        return list(csv.DictReader(f))


def figee(rows, combine):
    return {(r["state"], r["visit"], r["code"]): r for r in rows
            if r["calib"] == "a-hist64x2-w8" and r["decoder"] == "entier_lot16" and r["combine"] == combine
            and r["cond"] == "1"}


def sign_test(a, b):
    """Test du signe exact bilatéral sur a contre b paires discordantes."""
    n = a + b
    if n == 0:
        return 1.0
    k = min(a, b)
    p = sum(math.comb(n, i) for i in range(k + 1)) / 2 ** n
    return min(1.0, 2 * p)


def cmd_combines(rep, ref):
    rows = read(rep, "state_codes.csv")
    mean, best = figee(rows, "moyenne"), figee(rows, "meilleure")
    refm = figee(read(ref, "state_codes.csv"), "moyenne")
    obs = {(r["state"], r["visit"]): r for r in read(rep, "state_obs.csv") if r["cond"] == "1"}
    same = sum(1 for k, r in mean.items() if k in refm and
               (r["blocks"], r["blocks_ok"], r["undetected"], r["iter_sum"]) ==
               (refm[k]["blocks"], refm[k]["blocks_ok"], refm[k]["undetected"], refm[k]["iter_sum"]))
    print(f"# controle : lignes moyenne identiques au rejeu de reference {same} / {len(mean)}"
          f" (reference : {len(refm)} lignes)")
    print("code,images_visite,visites,blocs,ok_moyenne,ok_meilleure,completes_moyenne,completes_meilleure,"
          "complete_moyenne_seule,complete_meilleure_seule,test_signe_p")
    for code in CODES:
        for nimg in ("1", "2"):
            ks = [k for k in mean if k[2] == code and obs.get((k[0], k[1]), {}).get("observations") == nimg]
            if not ks:
                continue
            b = sum(int(mean[k]["blocks"]) for k in ks)
            om = sum(int(mean[k]["blocks_ok"]) for k in ks)
            ob = sum(int(best[k]["blocks_ok"]) for k in ks)
            cm = {k for k in ks if mean[k]["blocks_ok"] == mean[k]["blocks"]}
            cb = {k for k in ks if best[k]["blocks_ok"] == best[k]["blocks"]}
            a, c = len(cm - cb), len(cb - cm)
            print(f"\"{code}\",{nimg},{len(ks)},{b},{om},{ob},{len(cm)},{len(cb)},{a},{c},{sign_test(a, c):.3g}")


def cmd_visites(split, merged):
    s = figee(read(split, "state_codes.csv"), "moyenne")
    m = figee(read(merged, "state_codes.csv"), "moyenne")
    vis = {}
    for (st, v, code) in s:
        vis.setdefault(st, set()).add(v)
    once = {st for st, v in vis.items() if len(v) == 1}
    print("code,visites_separees,blocs_sep,ok_sep,completes_sep,etats_reunis,blocs_reu,ok_reu,completes_reu,"
          "etats_vus_une_fois,ok_identiques_vus_une_fois,ok_sep_vus_une_fois,ok_reu_vus_une_fois,"
          "etats_revus,ok_sep_revus_2_visites,blocs_sep_revus,ok_reu_revus,blocs_reu_revus")
    for code in CODES:
        sk = [k for k in s if k[2] == code]
        mk = [k for k in m if k[2] == code]
        if not sk:
            continue
        tot = lambda d, ks, f: sum(int(d[k][f]) for k in ks)
        comp = lambda d, ks: sum(1 for k in ks if d[k]["blocks_ok"] == d[k]["blocks"])
        o1 = [k for k in sk if k[0] in once]
        same = sum(1 for k in o1 if (k[0], "0", code) in m and m[(k[0], "0", code)]["blocks_ok"] == s[k]["blocks_ok"])
        rv = [k for k in sk if k[0] not in once]
        rvm = [k for k in mk if k[0] not in once]
        print(f"\"{code}\",{len(sk)},{tot(s, sk, 'blocks')},{tot(s, sk, 'blocks_ok')},{comp(s, sk)},"
              f"{len(mk)},{tot(m, mk, 'blocks')},{tot(m, mk, 'blocks_ok')},{comp(m, mk)},"
              f"{len(o1)},{same},{tot(s, o1, 'blocks_ok')},"
              f"{sum(int(m[(k[0], '0', code)]['blocks_ok']) for k in o1 if (k[0], '0', code) in m)},"
              f"{len({k[0] for k in rv})},{tot(s, rv, 'blocks_ok')},{tot(s, rv, 'blocks')},"
              f"{tot(m, rvm, 'blocks_ok')},{tot(m, rvm, 'blocks')}")


def main():
    sys.stdout.reconfigure(newline="\n")  # sorties en LF, même sous Windows
    cmd, a, b = sys.argv[1:4]
    {"combines": cmd_combines, "visites": cmd_visites}[cmd](a, b)


if __name__ == "__main__":
    main()
