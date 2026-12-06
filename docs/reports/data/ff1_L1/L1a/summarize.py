"""L1a : synthèse des passes `vqlab codes` sur A-d1 (REJEU oracle : LLR étalonnés sur les bits
connus des états de parité opposée, succès d'un bloc jugé par la vérité terrain).

Entrées : runs/<passe>/{codes.csv, codes_states.csv, gmi.csv} (+ codes de la passe d'origine du
dossier de séance, en lecture seule, pour le contrôle de reproductibilité).
Sorties : tables/*.csv (codes_l1a, gmi_l1a, reproduction_vs_origine, equivalence_alignes,
crossval_l1a) et tables/status.json.

Débit utile = blocs corrects × (k/8 − 4) octets (CRC32C déduit) / T / 1024, en Kio/s.
T = duration_s de vqlab (6 états × 8 rafraîchissements / 120 Hz × rapport de prolongation de
TOUTE l'émission, Σ refreshes_est / Σ hold) ; T_visite = même chose avec le rapport du seul tour
filmé (journal de l'émetteur ; rattachement des visites aux tours repris de
D:/dev/VORQALUX/work/lab/seance1-20261203/revue-chiffres/tour_mapping.txt, dossier de séance, à ne
pas confondre avec D:/dev/VORQALUX/work/ff1/L1a/revue-chiffres/ créé par la relecture de L1a).
Intervalle conservateur par états : Wilson à 95 % sur m_eff = (Σn)²/Σn² (analyze::states_wilson95).
"""
import csv
import json
import math
import os
import sys
from collections import defaultdict

ROOT = "D:/dev/VORQALUX/work/ff1/L1a"
RUNS = os.path.join(ROOT, "runs")
OUT = os.path.join(ROOT, "tables")
ORIG = "D:/dev/VORQALUX/work/lab/seance1-20261203/A-d1/codes"
Z = 1.959963984540054
CONDS = ["bin-c2", "bin-c2-rs", "bin-c3-rs"]
# Rapport de prolongation du tour filmé (txlog_states.py) et tour filmé
# (D:/dev/VORQALUX/work/lab/seance1-20261203/revue-chiffres/tour_mapping.txt).
VISIT_RATIO = {"bin-c2": 50 / 48, "bin-c2-rs": 50 / 48, "bin-c3-rs": 49 / 48}
VISIT_TOUR = {"bin-c2": 1, "bin-c2-rs": 0, "bin-c3-rs": 0}
PASSES = ["g18720", "g16576", "g18088", "g16128", "h18720", "h16576", "h18088", "h16128"]


def read(p):
    with open(p, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh))


def wilson(p, n):
    if n <= 0:
        return float("nan"), float("nan")
    p = min(1.0, max(0.0, p))
    d = 1 + Z * Z / n
    c = (p + Z * Z / (2 * n)) / d
    h = Z * math.sqrt(p * (1 - p) / n + Z * Z / (4 * n * n)) / d
    return max(0.0, c - h), min(1.0, c + h)


def states_ci(clusters):
    """clusters : [(k, n)] -> (lo, hi, m_eff) comme analyze::states_wilson95."""
    k = sum(min(a, b) for a, b in clusters if b > 0)
    n = sum(b for _, b in clusters if b > 0)
    n2 = sum(b * b for _, b in clusters if b > 0)
    if n <= 0:
        return float("nan"), float("nan"), 0.0
    m = n * n / n2
    lo, hi = wilson(k / n, m)
    return lo, hi, m


def rate_str(k, n):
    g = math.gcd(k, n)
    return f"{k // g}/{n // g}"


def load_pass(path, tag):
    """-> dict[(cond, code)] = record ; dict[cond] = gmi."""
    st = defaultdict(list)
    for r in read(os.path.join(path, "codes_states.csv")):
        if r["family"] != "ldpc" or r["label"] not in CONDS or r["class"] != "*":
            continue
        st[(r["label"], r["interleave"], r["code"])].append(r)
    cc = {}
    for r in read(os.path.join(path, "codes.csv")):
        if r["family"] != "ldpc" or r["label"] not in CONDS or r["class"] != "*":
            continue
        cc[(r["label"], r["interleave"], r["code"])] = r
    gmi = {}
    for r in read(os.path.join(path, "gmi.csv")):
        if r["label"] in CONDS and r["class"] == "*":
            gmi[r["label"]] = r
    recs = {}
    for key, rows in st.items():
        c = cc[key]
        g = gmi[key[0]]
        n_bits, k_bits = int(c["n_bits"]), int(c["k_bits"])
        per = []
        for r in rows:
            per.append({"state": int(r["state_first"]) if r["observed"] == "1" else None,
                        "observed": r["observed"] == "1", "blocks": int(r["blocks"]),
                        "dec": int(r["blocks_decoded"]), "ok": int(r["ok_decoded"])})
        recs[key] = {"tag": tag, "llr": c["llr"], "cond": key[0], "interleave": key[1],
                     "code": key[2], "n": n_bits, "k": k_bits, "rate": rate_str(k_bits, n_bits),
                     "per": per, "iter_mean": float(c["iter_mean"]),
                     "undetected": int(c["undetected"]),
                     "blocks_displayed": int(c["blocks_displayed"]),
                     "blocks_decoded": int(c["blocks_decoded"]), "ok_decoded": int(c["ok_decoded"]),
                     "blocks_ok": float(c["blocks_ok"]), "duration_s": float(g["duration_s"]),
                     "vq_utile_octet_s": float(c["utile_octet_s"])}
    return recs, gmi


def metrics(rec, states=None):
    """Débits et intervalle sur les états `states` (None = tous)."""
    per = [p for p in rec["per"] if states is None or (p["state"] is not None and p["state"] in states)]
    clusters = []
    ok = blocks = 0
    for p in per:
        # LDPC : tous les blocs sont décodés ici (≤ 4000) ; garde-fou si échantillonnage.
        e = p["ok"] / p["dec"] * p["blocks"] if p["dec"] else 0.0
        clusters.append((e, p["blocks"]))
        ok += e
        blocks += p["blocks"]
    pay = rec["k"] // 8 - 4
    ratio_global = rec["duration_s"] / (6 * 8 / 120.0)
    frac = len(per) / max(1, len(rec["per"]))
    T = rec["duration_s"] * frac
    Tv = 6 * 8 / 120.0 * VISIT_RATIO[rec["cond"]] * frac
    lo, hi, m = states_ci(clusters)
    full = blocks * pay / 1024
    return {"ok": ok, "blocks": blocks, "pay": pay, "T": T, "Tv": Tv, "ratio_global": ratio_global,
            "kio": ok * pay / T / 1024, "kio_v": ok * pay / Tv / 1024,
            "lo": lo * full / T, "hi": hi * full / T, "lo_v": lo * full / Tv, "hi_v": hi * full / Tv,
            "m_eff": m, "frac_ok": ok / blocks if blocks else float("nan"),
            "lo_frac": lo, "hi_frac": hi}


def main():
    os.makedirs(OUT, exist_ok=True)
    allrecs = {}
    gmis = {}
    missing = []
    for p in PASSES:
        path = os.path.join(RUNS, p)
        if not os.path.exists(os.path.join(path, "codes_states.csv")):
            missing.append(p)
            continue
        recs, gmi = load_pass(path, p)
        for k, v in recs.items():
            allrecs[(v["llr"],) + k] = v
        gmis[p] = gmi
    orig, orig_gmi = load_pass(ORIG, "origine")

    # 1. Table principale
    rows = []
    for key in sorted(allrecs, key=lambda k: (k[1], k[0], allrecs[k]["n"], allrecs[k]["k"] / allrecs[k]["n"])):
        r = allrecs[key]
        m = metrics(r)
        per_s = " ".join(f"s{p['state']}:{p['ok']}/{p['blocks']}" for p in r["per"])
        rows.append({"cond": r["cond"], "llr": r["llr"], "code": r["code"], "rate": r["rate"],
                     "n": r["n"], "k": r["k"], "payload_o": m["pay"], "pass": r["tag"],
                     "states": len(r["per"]), "blocks_ok": round(m["ok"]), "blocks": m["blocks"],
                     "blocks_lost": m["blocks"] - round(m["ok"]),
                     "lost_pct": round(100 * (1 - m["frac_ok"]), 2),
                     "iter_mean": round(r["iter_mean"], 2), "undetected": r["undetected"],
                     "T_s": round(m["T"], 5), "kio_s": round(m["kio"], 1),
                     "ci_lo_states": round(m["lo"], 1), "ci_hi_states": round(m["hi"], 1),
                     "m_eff": round(m["m_eff"], 2), "T_visit_s": round(m["Tv"], 5),
                     "kio_s_visit": round(m["kio_v"], 1), "ci_lo_visit": round(m["lo_v"], 1),
                     "ci_hi_visit": round(m["hi_v"], 1), "per_state": per_s})
    write_csv(os.path.join(OUT, "codes_l1a.csv"), rows)

    # 2. GMI (identique d'une passe à l'autre : contrôle)
    grows = []
    for p, gm in gmis.items():
        for c, g in gm.items():
            so = int(g["symbols_observed"])
            disp = int(g["symbols_per_state"]) * int(g["states_displayed"])
            grows.append({"pass": p, "cond": c, "llr_used": g["llr"], "ber_hard": g["ber_hard"],
                          "gmi_gauss": g["gmi_gauss_bits"], "s_opt_gauss": g["s_opt_gauss"],
                          "gmi_hist": g["gmi_hist_bits"], "s_opt_hist": g["s_opt_hist"],
                          "mi_fine": g["mi_fine_bits"], "symbols_observed": so,
                          "symbols_displayed": disp, "observed_frac": round(so / disp, 5),
                          "duration_s": g["duration_s"], "calib_split": g["calib_split"]})
    write_csv(os.path.join(OUT, "gmi_l1a.csv"), grows)

    # 3. Contrôle de reproductibilité contre la passe d'origine (gauss, etat, 16128)
    rep = []
    for key, o in orig.items():
        if key[1] != "etat" or o["n"] != 16128:
            continue
        mine = allrecs.get(("gauss",) + key)
        if mine is None:
            continue
        rep.append({"cond": key[0], "code": key[2], "orig_ok": o["ok_decoded"], "l1a_ok": mine["ok_decoded"],
                    "orig_iter": round(o["iter_mean"], 3), "l1a_iter": round(mine["iter_mean"], 3),
                    "same_per_state": [p["ok"] for p in o["per"]] == [p["ok"] for p in mine["per"]]})
    write_csv(os.path.join(OUT, "reproduction_vs_origine.csv"), rep)

    # 4. Équivalence codes alignés / LDPC(16128) au même rendement
    eq = []
    for llr in ("gauss", "hist"):
        for c in CONDS:
            for (al, ref) in (("LDPC(18720,6240)", "LDPC(16128,5376)"),
                              ("LDPC(16576,8288)", "LDPC(16128,8064)"),
                              ("LDPC(18088,10336)", "LDPC(16128,9216)")):
                a = allrecs.get((llr, c, "etat", al))
                b = allrecs.get((llr, c, "etat", ref))
                if not a or not b:
                    continue
                ma, mb = metrics(a), metrics(b)
                # Correction après relecture (constat majeur) : l'ADR 0012 porte DEUX critères
                # d'équivalence qui ne disent pas la même chose :
                #  - PARAMÈTRES : « ±1 bloc sur 408 au rendement 1/3 (et ±3 % à 1/2) » ;
                #  - critère (c) de L1 : « codes alignés à ±1 bloc des LDPC(16128) de même
                #    rendement en oracle » (tous rendements).
                # Les deux codes n'ont pas le même nombre de blocs (348/396/360 contre 408) : l'écart
                # est donné dans les deux bases (référence ramenée aux blocs du code aligné, et
                # aligné ramené aux 408 blocs de la référence) ; « tenu » à ±1 bloc exige les deux.
                na, nb = ma["blocks"], mb["blocks"]
                d_al = ma["ok"] - mb["ok"] * na / nb
                d_ref = ma["ok"] * nb / na - mb["ok"]
                d_pts = 100 * (ma["frac_ok"] - mb["frac_ok"])
                ok1 = max(abs(d_al), abs(d_ref)) <= 1.0 + 1e-9
                if a["rate"] == "1/3":
                    v_param = "tenu (±1 bloc)" if ok1 else "NON TENU (±1 bloc)"
                elif a["rate"] == "1/2":
                    v_param = "tenu (±3 points)" if abs(d_pts) <= 3.0 + 1e-9 else "NON TENU (±3 points)"
                else:
                    v_param = "sans objet (PARAMÈTRES ne fixe rien à 4/7)"
                v_c = "tenu (±1 bloc)" if ok1 else "NON TENU (±1 bloc)"
                pa = [p for p in a["per"]]
                pb = {p["state"]: p for p in b["per"]}
                dev = [p["ok"] - pb[p["state"]]["ok"] * p["blocks"] / pb[p["state"]]["blocks"]
                       for p in pa if p["state"] in pb]
                eq.append({"llr": llr, "cond": c, "aligned": al, "ref": ref, "rate": a["rate"],
                           "d_blocks_aligned_basis": round(d_al, 2), "d_blocks_ref_basis": round(d_ref, 2),
                           "d_ok_pts": round(d_pts, 2), "verdict_parametres": v_param,
                           "verdict_critere_c": v_c,
                           "d_per_state_aligned_basis": " ".join(f"{x:+.1f}" for x in dev),
                           "aligned_undetected": a["undetected"], "ref_undetected": b["undetected"],
                           "aligned_ok": round(ma["ok"]), "aligned_blocks": ma["blocks"],
                           "aligned_lost": ma["blocks"] - round(ma["ok"]),
                           "aligned_lost_pct": round(100 * (1 - ma["frac_ok"]), 2),
                           "ref_ok": round(mb["ok"]), "ref_blocks": mb["blocks"],
                           "ref_lost": mb["blocks"] - round(mb["ok"]),
                           "ref_lost_pct": round(100 * (1 - mb["frac_ok"]), 2),
                           "aligned_kio": round(ma["kio"], 1), "ref_kio": round(mb["kio"], 1),
                           "aligned_iter": round(a["iter_mean"], 2), "ref_iter": round(b["iter_mean"], 2),
                           "aligned_per_state": " ".join(str(p["ok"]) for p in a["per"]),
                           "ref_per_state": " ".join(str(p["ok"]) for p in b["per"])})
    write_csv(os.path.join(OUT, "equivalence_alignes.csv"), eq)

    # 5. Validation croisée à deux plis par parité d'état
    cv = []
    families = {
        "LLR seul, LDPC(16128) 1/3 : gauss ou hist": lambda r: r["n"] == 16128 and 3 * r["k"] == r["n"],
        "LLR seul, LDPC(16128) 1/2 : gauss ou hist": lambda r: r["n"] == 16128 and 2 * r["k"] == r["n"],
        "LLR seul, LDPC(16576) 1/2 : gauss ou hist": lambda r: r["n"] == 16576,
        "16128 (7 rendements), gauss": lambda r: r["llr"] == "gauss" and r["n"] == 16128,
        "16128 (7 rendements), hist": lambda r: r["llr"] == "hist" and r["n"] == 16128,
        "16128 (7 rendements), gauss ou hist": lambda r: r["n"] == 16128,
        "16128 intermédiaires 1/2..2/3, gauss ou hist": lambda r: r["n"] == 16128 and 0.49 < r["k"] / r["n"] < 0.67,
        "alignés (18720 1/3, 16576 1/2, 18088 4/7), gauss": lambda r: r["llr"] == "gauss" and r["n"] != 16128,
        "alignés, hist": lambda r: r["llr"] == "hist" and r["n"] != 16128,
        "alignés, gauss ou hist": lambda r: r["n"] != 16128,
        "tous (alignés et 16128, gauss ou hist)": lambda r: True,
    }
    for c in CONDS:
        for fam, pred in families.items():
            cands = [k for k, r in allrecs.items() if r["cond"] == c and r["interleave"] == "etat" and pred(r)]
            if not cands:
                continue
            res = crossval(allrecs, cands, c)
            res.update({"cond": c, "family": fam, "candidates": len(cands)})
            cv.append(res)
    write_csv(os.path.join(OUT, "crossval_l1a.csv"), cv)

    # 6. Correction après relecture (constat 2) : toutes les bornes basses par états > 500 Kio/s,
    #    en distinguant les lignes choisies a posteriori (table principale) de la validation croisée.
    hi = []
    for r in rows:
        if r["ci_lo_states"] > 500:
            hi.append({"source": "codes_l1a (choix a posteriori)", "cond": r["cond"],
                       "what": f"{r['code']} {r['llr']}", "blocks_ok": r["blocks_ok"], "blocks": r["blocks"],
                       "kio_s": r["kio_s"], "ci_lo_states": r["ci_lo_states"],
                       "ci_lo_visit": r["ci_lo_visit"], "lo_visit_above_500": r["ci_lo_visit"] > 500})
    for r in cv:
        if r["ci_lo_states"] > 500:
            hi.append({"source": "crossval_l1a (validation croisée)", "cond": r["cond"],
                       "what": r["family"], "blocks_ok": r["blocks_ok"], "blocks": r["blocks"],
                       "kio_s": r["kio_s"], "ci_lo_states": r["ci_lo_states"],
                       "ci_lo_visit": r["ci_lo_visit"], "lo_visit_above_500": r["ci_lo_visit"] > 500})
    write_csv(os.path.join(OUT, "bornes_basses_500.csv"), hi)

    # 7. Correction après relecture (constat 3) : rendement de décrochage sur les états choisis a
    #    posteriori, avec la GMI DES MÊMES états (passes runs_sub, étalonnage propre au sous-ensemble).
    sub = []
    for name, cond, states in (("bin-c2_s0-4", "bin-c2", "0-4"), ("bin-c2-rs_s2-4", "bin-c2-rs", "2-4")):
        path = os.path.join(ROOT, "runs_sub", name)
        if not os.path.exists(os.path.join(path, "codes_states.csv")):
            continue
        recs, gm = load_pass(path, name)
        g = gm[cond]
        so = int(g["symbols_observed"])
        disp = int(g["symbols_per_state"]) * int(g["states_displayed"])
        gh = float(g["gmi_hist_bits"])
        for key in sorted(recs, key=lambda k: recs[k]["k"]):
            r = recs[key]
            ok = sum(p["ok"] for p in r["per"])
            bl = sum(p["blocks"] for p in r["per"])
            rate = r["k"] / r["n"]
            sub.append({"cond": cond, "states_a_posteriori": states, "states": len(r["per"]),
                        "code": r["code"], "rate": r["rate"], "llr": r["llr"], "blocks_ok": ok,
                        "blocks": bl, "lost_pct": round(100 * (1 - ok / bl), 2),
                        "per_state": " ".join(f"s{p['state']}:{p['ok']}" for p in r["per"]),
                        "gmi_hist_obs_same_states": round(gh, 4),
                        "gmi_hist_displayed_same_states": round(gh * so / disp, 4),
                        "rate_over_gmi_obs": round(rate / gh, 3),
                        "rate_over_gmi_displayed": round(rate / (gh * so / disp), 3),
                        "calib_split": g["calib_split"]})
    write_csv(os.path.join(OUT, "decrochage_etats_choisis.csv"), sub)

    with open(os.path.join(OUT, "status.json"), "w", encoding="utf-8") as fh:
        json.dump({"missing_passes": missing, "records": len(allrecs)}, fh, ensure_ascii=False, indent=1)
    print("passes manquantes :", missing, "; enregistrements :", len(allrecs))


def crossval(allrecs, cands, cond):
    """Choix sur une parité (octets utiles k/8−4 maximaux), évaluation sur l'autre.

    Égalité au pli de choix : la règle prend le premier candidat (ordre de chargement : gauss
    avant hist, puis rendement croissant) ; toutes les résolutions de l'égalité sont aussi
    évaluées (colonnes tie_*), sans regarder le pli évalué pour trancher.
    """
    def score(k, sel):
        r = allrecs[k]
        pay = r["k"] // 8 - 4
        return sum((p["ok"] / p["dec"] * p["blocks"] if p["dec"] else 0) * pay
                   for p in r["per"] if p["state"] is not None and p["state"] % 2 == sel)

    ties = {}
    for ev in (0, 1):
        top = max(score(k, 1 - ev) for k in cands)
        ties[ev] = [k for k in cands if abs(score(k, 1 - ev) - top) < 1e-6]
    res = crossval_pick(allrecs, cond, {ev: ties[ev][0] for ev in (0, 1)})
    alts = [crossval_pick(allrecs, cond, {0: a, 1: b})["kio_s"] for a in ties[0] for b in ties[1]]
    res["tie_candidates_even"] = " / ".join(f"{allrecs[k]['code']} {allrecs[k]['llr']}" for k in ties[0])
    res["tie_candidates_odd"] = " / ".join(f"{allrecs[k]['code']} {allrecs[k]['llr']}" for k in ties[1])
    res["tie_kio_min"] = min(alts)
    res["tie_kio_max"] = max(alts)
    return res


def crossval_pick(allrecs, cond, picks):
    clusters = {}
    choice = {}
    T = None
    Tv = None
    for ev in (0, 1):
        r = allrecs[picks[ev]]
        choice[ev] = f"{r['code']} {r['llr']}"
        pay = r["k"] // 8 - 4
        for p in r["per"]:
            if p["state"] is None or p["state"] % 2 != ev:
                continue
            e = p["ok"] / p["dec"] * p["blocks"] if p["dec"] else 0.0
            clusters[p["state"]] = (e * pay, p["blocks"] * pay, e, p["blocks"])
        T = r["duration_s"]
        Tv = 6 * 8 / 120.0 * VISIT_RATIO[cond]
    ys = sum(v[0] for v in clusters.values())
    yt = sum(v[1] for v in clusters.values())
    y2 = sum(v[1] ** 2 for v in clusters.values())
    m = yt * yt / y2 if y2 else 0
    lo, hi = wilson(ys / yt, m) if yt else (float("nan"), float("nan"))
    return {"choice_even_states (chosen on odd)": choice[0], "choice_odd_states (chosen on even)": choice[1],
            "blocks_ok": round(sum(v[2] for v in clusters.values())),
            "blocks": sum(v[3] for v in clusters.values()),
            "kio_s": round(ys / T / 1024, 1), "ci_lo_states": round(lo * yt / T / 1024, 1),
            "ci_hi_states": round(hi * yt / T / 1024, 1), "m_eff": round(m, 2),
            "kio_s_visit": round(ys / Tv / 1024, 1), "ci_lo_visit": round(lo * yt / Tv / 1024, 1)}


def write_csv(path, rows):
    if not rows:
        open(path, "w", encoding="utf-8").close()
        return
    keys = list(rows[0].keys())
    with open(path, "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=keys, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


if __name__ == "__main__":
    sys.exit(main())
