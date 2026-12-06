"""Débits NET des rejeux du lot « hauts rendements » (FF1, ADR 0012, métrique « Débits visés »).

Dérivé du script hors dépôt `work/wf/net_rates.py`, corrigé (voir README.md) :
- m (symboles de 256 o par bloc) est LU dans la table du code (`crates/softfec/src/code.rs` :
  `FF1_CODES`, `FF1_EXPERIMENTAL_CODES` et `Ff1CodeSet::symbols_per_block`), jamais déduit de k ;
  les codes LDPC(16128, ·), non alignés, n'ont pas de m : seul leur taux de blocs est publié ;
- blocs par état B = valeur du rejeu (`state_codes.csv`, ⌊D/n⌋, contrôlée ici contre la table) ;
- états/s = états AFFICHÉS ÷ durée corrigée par le journal de l'émetteur (`analyse/conditions.csv`
  du labo : `states_displayed`, `duration_s`) ; un état affiché jamais évalué compte pour B blocs
  perdus (au lieu de baisser les états/s sans entrer dans p) ;
- une visite d'état = une ligne (`--split-visits` du rejeu : un état affiché deux fois compte
  deux fois, comme dans `states_displayed`).

Pour un code de m symboles par bloc et B blocs par état :
  brut   = (B·m − 1) × 256 × états/s ÷ 1024            (Kio/s ; case du manifeste déduite)
  p      = 1 − blocs corrects ÷ (états affichés × B),  q = 1 − p
  ε_D5(p, m) = règle de l'ADR 0012 D5 (3 σ, K = 1 026, K + 2 symboles, blocs perdus
           indépendants) : N = plus petit nombre de blocs émis par chunk tel que
           N(1 − p) − 3·√(N·p·(1 − p)) ≥ ⌈(K + 2)/m⌉, puis ε = N·m/K − 1 ; reproduit la table D5
           (m = 3, 4, 5) à 0,1 point près (commande `d5`) et l'étend à m = 6, 7, 8
  NET(ε) = brut ÷ (1 + ε) × 0,998, publié seulement si ε ≥ ε_D5(p, m), sinon « non couvert »
  plancher indicatif = p ÷ (1 − p) + 0,01 (pertes mesurées + 1 point ; PLUS FAIBLE que D5,
           que l'ADR écarte comme règle : seulement indicatif, aucun verdict n'en dépend)
  borne basse à ε = 10 % = NET(10 %) × q_bas ÷ q (convention de STATUS.md et de LAB_seanceA.md
           §6.3), q_bas = Wilson 95 % par états (m_eff = (Σn)²/Σn², `analyze::states_wilson95`
           du labo, états non vus compris comme grappes nulles, ÉTATS SUPPOSÉS INDÉPENDANTS) ; on
           indique en plus si ε = 10 % couvre, par D5, des pertes égales à 1 − q_bas.

Usage :
  python -I -X utf8 net_rates.py codes --repo <racine du dépôt>
  python -I -X utf8 net_rates.py d5                     (table D5 reproduite et étendue)
  python -I -X utf8 net_rates.py chain --repo R --name NOM --lab ÉTAPE --replay REP [REP ...]
         (chaîne produit `ff1_blocks.csv` : π FF1, BlockCodec, CRC32C)
  python -I -X utf8 net_rates.py table --repo R --name NOM --lab ÉTAPE --replay REP [REP ...]
         [--calib a-hist64x2-w8] [--decoder entier_lot16] [--out CSV]
  python -I -X utf8 net_rates.py xval --repo R --name NOM --lab ÉTAPE --replay REP [REP ...]
         [--from-name NOM2 --from-lab ÉTAPE2 --from-replay REP2 ...] [--out CSV]
  python -I -X utf8 net_rates.py states --repo R --name NOM --lab ÉTAPE --replay REP [REP ...]
         --code "LDPC(18576,12384)" [--lost-only] [--out CSV]   (pertes état par état)
  python -I -X utf8 net_rates.py obs --repo R --name NOM --lab ÉTAPE --replay REP [REP ...]
         [--out CSV]                                   (couverture des états par les images)
"""
import argparse
import csv
import math
import os
import re
import sys
from fractions import Fraction

Z = 1.959963984540054
EPS_FIXED = (0.10, 0.068, 0.05)
K_D5 = 1026

# Table D5 de l'ADR 0012 (ε en %, m = 3, 4, 5) pour le contrôle de `eps_d5`.
ADR_D5 = {0.0: (0.3, 0.2, 0.4), 0.01: (3.2, 3.3, 3.8), 0.03: (6.4, 6.8, 7.7),
          0.05: (9.6, 10.3, 11.1), 0.15: (25.7, 27.1, 28.2)}


# ---------------------------------------------------------------------------------------------
# Table du produit.

def code_table(repo):
    """{(n, k): (id, m, num, den)} lu dans crates/softfec/src/code.rs (codes décidés 0 à 2 et
    expérimentaux 3 à 6)."""
    src = open(os.path.join(repo, "crates", "softfec", "src", "code.rs"), encoding="utf-8").read()
    codes = []
    for name in ("pub const FF1_CODES", "pub const FF1_EXPERIMENTAL_CODES"):
        block = src[src.index(name):]
        block = block[:block.index("];")]
        block = block[block.index("="):]
        codes += [tuple(int(x) for x in t) for t in re.findall(r"\((\d+), (\d+), (\d+), (\d+)\)", block)]
    fn = src[src.index("pub fn symbols_per_block"):]
    fn = fn[:fn.index("\n    }\n")]
    m_of = {}
    for ids, m in re.findall(r"^\s*([\d |]+) => Some\((\d+)\)", fn, re.M):
        for i in ids.split("|"):
            m_of[int(i)] = int(m)
    out = {}
    for (cid, n, num, den) in codes:
        k = n // den * num
        m = m_of[cid]
        assert k == 96 + 2048 * m, (cid, n, k, m)
        out[(n, k)] = (cid, m, num, den)
    return out


def cmd_codes(a):
    t = code_table(a.repo)
    print("id,code,rendement,n,k,m,charge_o,B_M20_c2,bourrage_M20,symboles_M20,B_M12_c2,bourrage_M12,symboles_M12")
    for (n, k), (cid, m, num, den) in sorted(t.items(), key=lambda x: x[1][0]):
        row = [cid, f"LDPC({n},{k})", f"{num}/{den}", n, k, m, 8 + 256 * m]
        for d in (1_102_500, 1_282_050):
            b = d // n
            row += [b, d - b * n, b * m - 1]
        print(",".join(str(x) for x in row))


# ---------------------------------------------------------------------------------------------
# Lecture des rejeux et du labo.

def read_csv(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f))


def lab_conditions(step):
    rows = read_csv(os.path.join(step, "analyse", "conditions.csv"))
    return {r["label"]: (int(r["states_displayed"]), float(r["duration_s"]), int(r["states_seen"]))
            for r in rows}


def load(replays, calib, decoder, combine="moyenne"):
    """{(cond, label, code, n, k): [ (state, visit, first_frame, B, ok, und, it_sum, it_max) ]}."""
    out = {}
    obs = {}
    for rep in replays:
        for r in read_csv(os.path.join(rep, "state_codes.csv")):
            if r["calib"] != calib or r["decoder"] != decoder or r["combine"] != combine:
                continue
            key = (int(r["cond"]), r["label"], r["code"], int(r["n"]), int(r["k"]))
            out.setdefault(key, []).append((int(r["state"]), int(r["visit"]), int(r["first_frame"]),
                                            int(r["blocks"]), int(r["blocks_ok"]), int(r["undetected"]),
                                            int(r["iter_sum"]), int(r["iter_max"])))
        p = os.path.join(rep, "state_obs.csv")
        if os.path.exists(p):
            for r in read_csv(p):
                obs[(int(r["cond"]), int(r["state"]), int(r["visit"]))] = r
    for v in out.values():
        v.sort(key=lambda x: (x[2], x[0], x[1]))
    return out, obs


# ---------------------------------------------------------------------------------------------
# Calculs.

def wilson_states(clusters):
    k = n = n2 = 0.0
    for ok, b in clusters:
        if b > 0:
            k += min(ok, b)
            n += b
            n2 += b * b
    if n <= 0:
        return float("nan"), 0.0
    m = n * n / n2
    p = k / n
    den = 1 + Z * Z / m
    mid = (p + Z * Z / (2 * m)) / den
    half = Z * math.sqrt(p * (1 - p) / m + Z * Z / (4 * m * m)) / den
    return max(0.0, mid - half), m


def eps_min(p):
    """Plancher INDICATIF p/(1 − p) + 1 point (plus faible que D5)."""
    return float("inf") if p >= 1 else p / (1 - p) + 0.01


def eps_d5(p, m, k=K_D5):
    """ε de l'ADR 0012 D5 : 3 σ, K + 2 symboles nécessaires, blocs perdus indépendants."""
    if p >= 1 or p != p:
        return float("inf")
    p = max(0.0, p)
    need = math.ceil((k + 2) / m)
    n = need
    while n * (1 - p) - 3 * math.sqrt(n * p * (1 - p)) < need:
        n += 1
        if n > 100 * need:
            return float("inf")
    return n * m / k - 1


def cmd_d5(a):
    """Table D5 reproduite (m = 3, 4, 5, contrôlée à 0,1 point près) et étendue à m = 6, 7, 8."""
    bad = 0
    for p, want in ADR_D5.items():
        for m, w in zip((3, 4, 5), want):
            got = round(100 * eps_d5(p, m), 1)
            if abs(got - w) > 0.051:
                bad += 1
                print(f"ÉCART table D5 : p = {p}, m = {m} : {got} contre {w}", file=sys.stderr)
    print("p_pct,eps_m3_pct,eps_m4_pct,eps_m5_pct,eps_m6_pct,eps_m7_pct,eps_m8_pct,adr_m3_m4_m5,accord_adr")
    for p in (0.0, 0.005, 0.01, 0.02, 0.03, 0.05, 0.10, 0.15):
        adr = ADR_D5.get(p)
        print(f"{100 * p:g}," + ",".join(f"{100 * eps_d5(p, m):.1f}" for m in range(3, 9)) + ","
              + ("/".join(f"{x:g}" for x in adr) if adr else "") + ","
              + ("" if adr is None else ("oui" if bad == 0 else "NON")))
    if bad:
        sys.exit(1)


def metrics(rows, s_disp, dur, m, extra_unseen=True):
    """rows : visites évaluées ; s_disp, dur : états affichés et durée (journal de l'émetteur)."""
    b = rows[0][3]
    n_eval = len(rows)
    ok = sum(r[4] for r in rows)
    unseen = max(0, s_disp - n_eval) if extra_unseen else 0
    disp_blocks = (n_eval + unseen) * b
    q = ok / disp_blocks
    p = 1 - q
    sps = s_disp / dur
    clusters = [(r[4], b) for r in rows] + [(0, b)] * unseen
    q_lo, m_eff = wilson_states(clusters)
    d = {
        "etats_affiches": s_disp, "etats_evalues": n_eval, "etats_non_vus": unseen,
        "etats_complets": sum(1 for r in rows if r[4] == b), "B": b,
        "blocs_ok": ok, "blocs_evalues": n_eval * b, "blocs_affiches": disp_blocks,
        "mots_faux": sum(r[5] for r in rows), "p": p, "q_lo": q_lo, "m_eff": m_eff,
        "etats_s": sps, "iter_moy": sum(r[6] for r in rows) / max(1, n_eval * b),
        "iter_max": max(r[7] for r in rows),
    }
    if m is None:
        return d
    sym = b * m - 1
    brut = sym * 256 * sps / 1024
    d["m"] = m
    d["symboles_etat"] = sym
    d["brut"] = brut
    d["eps_plancher"] = eps_min(p)
    ed = eps_d5(p, m)
    d["eps_d5"] = ed
    for e in EPS_FIXED:
        d[f"net_{e:g}"] = brut / (1 + e) * 0.998 if e >= ed else None
    d["net_eps_d5"] = brut / (1 + ed) * 0.998 if ed < float("inf") else 0.0
    # Borne basse (convention de STATUS.md) : NET(10 %) × q_bas / q.
    d["borne_basse_10"] = (d["net_0.1"] * q_lo / q) if (d["net_0.1"] is not None and q > 0) else None
    d["eps_d5_borne"] = eps_d5(1 - q_lo, m)
    return d


def fmt(x, nd=1):
    if x is None:
        return "non couvert"
    if isinstance(x, float):
        if math.isinf(x):
            return "inf"
        return f"{x:.{nd}f}"
    return str(x)


COLS = ["capture", "calib", "decoder", "cond", "label", "code", "rendement", "id", "m", "B", "symboles_etat", "etats_affiches",
        "etats_evalues", "etats_non_vus", "etats_complets", "blocs_ok", "blocs_affiches", "mots_faux",
        "p_pct", "etats_s", "brut", "eps_d5_pct", "net_0.1", "net_0.068", "net_0.05", "net_eps_d5",
        "eps_plancher_indicatif_pct", "q_lo", "borne_basse_eps10", "eps_d5_borne_pct", "eps10_couvre_borne",
        "iter_moy", "iter_max"]


def row_out(name, key, info, d):
    cond, label, code, n, k = key
    cid, m, num, den = info if info else ("", None, None, None)
    rate = f"{num}/{den}" if info else str(Fraction(k, n))
    out = {"capture": name, "cond": cond, "label": label, "code": code, "rendement": rate, "id": cid,
           "m": m if m else "", "B": d["B"], "etats_affiches": d["etats_affiches"],
           "etats_evalues": d["etats_evalues"], "etats_non_vus": d["etats_non_vus"],
           "etats_complets": d["etats_complets"], "blocs_ok": d["blocs_ok"],
           "blocs_affiches": d["blocs_affiches"], "mots_faux": d["mots_faux"],
           "p_pct": f"{100 * d['p']:.3f}", "etats_s": f"{d['etats_s']:.3f}", "q_lo": f"{d['q_lo']:.4f}",
           "iter_moy": f"{d['iter_moy']:.2f}", "iter_max": d["iter_max"]}
    if m:
        out.update({"symboles_etat": d["symboles_etat"], "brut": fmt(d["brut"]),
                    "eps_d5_pct": fmt(100 * d["eps_d5"], 2),
                    "net_0.1": fmt(d["net_0.1"]), "net_0.068": fmt(d["net_0.068"]),
                    "net_0.05": fmt(d["net_0.05"]), "net_eps_d5": fmt(d["net_eps_d5"]),
                    "eps_plancher_indicatif_pct": fmt(100 * d["eps_plancher"], 2),
                    "borne_basse_eps10": fmt(d["borne_basse_10"]),
                    "eps_d5_borne_pct": fmt(100 * d["eps_d5_borne"], 2),
                    "eps10_couvre_borne": "oui" if d["eps_d5_borne"] <= 0.10 else "NON"})
    else:
        for c in ("symboles_etat", "brut", "eps_d5_pct", "net_0.1", "net_0.068", "net_0.05", "net_eps_d5",
                  "eps_plancher_indicatif_pct", "borne_basse_eps10", "eps_d5_borne_pct", "eps10_couvre_borne"):
            out[c] = "non aligné"
    return out


def write(rows, cols, path):
    if path:
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            w = csv.DictWriter(f, fieldnames=cols, lineterminator="\n")
            w.writeheader()
            w.writerows(rows)
    w = csv.DictWriter(sys.stdout, fieldnames=cols, lineterminator="\n")
    w.writeheader()
    w.writerows(rows)


def cmd_table(a):
    table = code_table(a.repo)
    labc = lab_conditions(a.lab)
    data, _ = load(a.replay, a.calib, a.decoder)
    out = []
    for key in sorted(data, key=lambda k: (k[0], k[3] != 16128, k[4] / k[3])):
        cond, label, code, n, k = key
        rows = data[key]
        s_disp, dur, _ = labc[label]
        info = table.get((n, k))
        d = metrics(rows, s_disp, dur, info[1] if info else None)
        r = row_out(a.name, key, info, d)
        r.update({"calib": a.calib, "decoder": a.decoder})
        out.append(r)
    write(out, COLS, a.out)


# ---------------------------------------------------------------------------------------------
# Validation croisée : le code (et son ε) choisi sur une partie des états est évalué sur l'autre.

RULES = ("eps_d5", "eps10", "prudente")


def best_aligned(data, table, cond, rows_of, s_disp, dur, rule):
    """Code aligné choisi sur les visites `rows_of(key)` ; rend (clé, ε, NET). Règle `eps_d5` :
    NET maximal à ε_D5 (ε de la règle D5 appliquée aux pertes de la sélection) ; règle `eps10` :
    ε fixé à 10 %, NET maximal parmi les codes dont les pertes de la sélection sont couvertes par
    10 % selon D5 ; règle `prudente` : ε fixé à 10 %, code de rendement le plus élevé dont les
    pertes de la sélection sont ≤ 1 % (règle définie APRÈS avoir vu les deux autres échouer : a
    posteriori, à éprouver sur une rafale neuve)."""
    best = None
    for key in data:
        if key[0] != cond or (key[3], key[4]) not in table:
            continue
        rows = rows_of(key)
        if not rows:
            continue
        d = metrics(rows, s_disp, dur, table[(key[3], key[4])][1], extra_unseen=False)
        if rule == "eps_d5":
            cand = (key, d["eps_d5"], d["net_eps_d5"])
        elif rule == "eps10" and d["net_0.1"] is not None:
            cand = (key, 0.10, d["net_0.1"])
        elif rule == "prudente" and d["p"] <= 0.01:
            cand = (key, 0.10, d["net_0.1"])
        else:
            continue
        if best is None or cand[2] > best[2]:
            best = cand
    return best


def evaluate(rows, s_disp, dur, m, eps):
    """Pertes de l'évaluation et verdict D5 ; le NET rendu est le NET NOMINAL de la rafale à l'ε
    choisi (brut de la rafale entière), publié seulement si cet ε couvre les pertes évaluées."""
    d = metrics(rows, s_disp, dur, m, extra_unseen=False)
    covered = eps >= d["eps_d5"]
    net = d["brut"] / (1 + eps) * 0.998 if covered else None
    return d, covered, net


XCOLS = ["capture", "cond", "label", "regle", "choix_sur", "evalue_sur", "code_choisi", "eps_choisi_pct",
         "net_choix", "visites_sel", "visites_1_image_sel", "etats_eval", "visites_1_image_eval",
         "etats_complets_eval", "p_eval_pct", "eps_d5_eval_pct", "eps_couvre_d5", "net_nominal_eps_choisi",
         "net_eval_eps_d5"]


def one_image(obs, cond, rows):
    return sum(1 for r in rows if obs.get((cond, r[0], r[1]), {}).get("observations") == "1")


def cmd_xval(a):
    table = code_table(a.repo)
    labc = lab_conditions(a.lab)
    data, obs = load(a.replay, a.calib, a.decoder)
    out = []
    conds = sorted({(k[0], k[1]) for k in data})
    for cond, label in conds:
        s_disp, dur, _ = labc[label]
        # Moitiés dans l'ordre d'affichage (première image de chaque visite).
        ref_key = next(k for k in data if k[0] == cond)
        order = [(r[0], r[1]) for r in data[ref_key]]
        half = len(order) // 2
        parts = {"premiere_moitie": set(order[:half]), "seconde_moitie": set(order[half:])}
        for rule, (src, dst) in [(r, x) for r in RULES for x in (("premiere_moitie", "seconde_moitie"),
                                                                    ("seconde_moitie", "premiere_moitie"))]:
            pick = best_aligned(data, table, cond,
                                lambda k: [r for r in data[k] if (r[0], r[1]) in parts[src]], s_disp, dur, rule)
            if pick is None:
                continue
            key, eps, net_sel = pick
            rows = [r for r in data[key] if (r[0], r[1]) in parts[dst]]
            sel = [r for r in data[key] if (r[0], r[1]) in parts[src]]
            m = table[(key[3], key[4])][1]
            d, cov, net = evaluate(rows, s_disp, dur, m, eps)
            out.append({"capture": a.name, "cond": cond, "label": label, "regle": rule, "choix_sur": src,
                        "evalue_sur": dst,
                        "code_choisi": key[2], "eps_choisi_pct": f"{100 * eps:.2f}", "net_choix": f"{net_sel:.1f}",
                        "visites_sel": len(sel), "visites_1_image_sel": one_image(obs, cond, sel),
                        "etats_eval": len(rows), "visites_1_image_eval": one_image(obs, cond, rows),
                        "etats_complets_eval": d["etats_complets"],
                        "p_eval_pct": f"{100 * d['p']:.3f}", "eps_d5_eval_pct": f"{100 * d['eps_d5']:.2f}",
                        "eps_couvre_d5": "oui" if cov else "NON", "net_nominal_eps_choisi": fmt(net),
                        "net_eval_eps_d5": f"{d['net_eps_d5']:.1f}"})
    # Choix fait sur une autre rafale (même condition), appliqué à celle-ci.
    if a.from_replay:
        labc_from = lab_conditions(a.from_lab)
        f_data, f_obs = load(a.from_replay, a.calib, a.decoder)
        for cond, label in conds:
            f_conds = [k for k in f_data if k[0] == cond]
            if not f_conds:
                continue
            fs, fd, _ = labc_from[f_conds[0][1]]
            for rule in RULES:
                pick = best_aligned(f_data, table, cond, lambda k: f_data[k], fs, fd, rule)
                if pick is None:
                    continue
                self_apply(out, a, data, obs, labc, table, cond, label, pick, rule,
                           len(f_data[pick[0]]), one_image(f_obs, cond, f_data[pick[0]]))
    write(out, XCOLS, a.out)


def self_apply(out, a, data, obs, labc, table, cond, label, pick, rule, n_sel, n_sel1):
    """Applique à la rafale `a` le code et l'ε choisis sur une autre rafale."""
    key, eps, net_sel = pick
    tgt = [k for k in data if k[0] == cond and k[2] == key[2]]
    if not tgt:
        return
    s_disp, dur, _ = labc[label]
    rows = data[tgt[0]]
    m = table[(key[3], key[4])][1]
    d, cov, net = evaluate(rows, s_disp, dur, m, eps)
    out.append({"capture": a.name, "cond": cond, "label": label, "regle": rule, "choix_sur": a.from_name,
                "evalue_sur": "toute_la_rafale", "code_choisi": key[2],
                "eps_choisi_pct": f"{100 * eps:.2f}", "net_choix": f"{net_sel:.1f}",
                "visites_sel": n_sel, "visites_1_image_sel": n_sel1,
                "etats_eval": len(rows), "visites_1_image_eval": one_image(obs, cond, rows),
                "etats_complets_eval": d["etats_complets"],
                "p_eval_pct": f"{100 * d['p']:.3f}", "eps_d5_eval_pct": f"{100 * d['eps_d5']:.2f}",
                "eps_couvre_d5": "oui" if cov else "NON", "net_nominal_eps_choisi": fmt(net),
                "net_eval_eps_d5": f"{d['net_eps_d5']:.1f}"})


SCOLS = ["capture", "cond", "label", "state", "visit", "first_frame", "code", "blocks", "blocks_ok", "iter_max",
         "frames", "observations", "obs_clean_row_fraction", "obs_complete95", "clean_rows_union", "rows",
         "cells_observed", "cells_displayed", "ber_hard"]


def cmd_states(a):
    data, obs = load(a.replay, a.calib, a.decoder)
    out = []
    for key, rows in sorted(data.items()):
        if key[2] != a.code:
            continue
        for r in rows:
            if a.lost_only and r[4] == r[3]:
                continue
            o = obs.get((key[0], r[0], r[1]), {})
            out.append({"capture": a.name, "cond": key[0], "label": key[1], "state": r[0], "visit": r[1],
                        "first_frame": r[2], "code": key[2], "blocks": r[3], "blocks_ok": r[4],
                        "iter_max": r[7], "frames": o.get("frames", ""), "observations": o.get("observations", ""),
                        "obs_clean_row_fraction": o.get("obs_clean_row_fraction", ""),
                        "obs_complete95": o.get("obs_complete95", ""),
                        "clean_rows_union": o.get("clean_rows_union", ""), "rows": o.get("rows", ""),
                        "cells_observed": o.get("cells_observed", ""), "cells_displayed": o.get("cells_displayed", ""),
                        "ber_hard": o.get("ber_hard", "")})
    write(out, SCOLS, a.out)


OCOLS = ["capture", "cond", "label", "etats_affiches_labo", "etats_vus_labo", "visites_evaluees",
         "obs_par_etat", "obs_completes95_par_etat", "etats_sans_obs_complete", "rangees_union_min",
         "rangees_union_med", "cellules_observees_min", "cellules_observees_med", "ber_dur_med", "ber_dur_max",
         "images_par_etat_moy"]


def cmd_obs(a):
    """Couverture par état (moyenne des observations) : observations, observations « complètes »
    (≥ 95 % de rangées propres), rangées propres réunies, cellules observées, erreur dure."""
    labc = lab_conditions(a.lab)
    rows = []
    for rep in a.replay:
        p = os.path.join(rep, "state_obs.csv")
        if os.path.exists(p):
            rows += read_csv(p)
    out = []
    for (cond, label) in sorted({(int(r["cond"]), r["label"]) for r in rows}):
        v = [r for r in rows if int(r["cond"]) == cond]
        s_disp, _, s_seen = labc[label]
        def dist(key):
            c = {}
            for r in v:
                c[int(r[key])] = c.get(int(r[key]), 0) + 1
            return ";".join(f"{k}:{c[k]}" for k in sorted(c))
        un = sorted(int(r["clean_rows_union"]) / int(r["rows"]) for r in v)
        ce = sorted(int(r["cells_observed"]) / int(r["cells_displayed"]) for r in v)
        be = sorted(float(r["ber_hard"]) for r in v)
        out.append({"capture": a.name, "cond": cond, "label": label, "etats_affiches_labo": s_disp,
                    "etats_vus_labo": s_seen, "visites_evaluees": len(v),
                    "obs_par_etat": dist("observations"), "obs_completes95_par_etat": dist("obs_complete95"),
                    "etats_sans_obs_complete": sum(1 for r in v if int(r["obs_complete95"]) == 0),
                    "rangees_union_min": f"{un[0]:.4f}", "rangees_union_med": f"{un[len(un) // 2]:.4f}",
                    "cellules_observees_min": f"{ce[0]:.4f}", "cellules_observees_med": f"{ce[len(ce) // 2]:.4f}",
                    "ber_dur_med": f"{be[len(be) // 2]:.4f}", "ber_dur_max": f"{be[-1]:.4f}",
                    "images_par_etat_moy": f"{sum(int(r['observations']) for r in v) / len(v):.3f}"})
    write(out, OCOLS, a.out)


CCOLS = ["capture", "cond", "label", "id", "code", "m", "etats_affiches", "etats_evalues", "blocs_affiches",
         "blocs_ok", "non_converges", "crc_en_defaut", "charges_fausses", "p_pct", "eps_d5_pct", "net_0.1"]


def cmd_chain(a):
    """Chaîne produit de `ff1_blocks.csv` (π FF1, BlockCodec, CRC32C) : pertes, ε_D5, NET à 10 %."""
    table = {v[0]: (n, k, v[1]) for (n, k), v in code_table(a.repo).items()}
    labc = lab_conditions(a.lab)
    out = []
    for rep in a.replay:
        for r in read_csv(os.path.join(rep, "ff1_blocks.csv")):
            if not r.get("cond", "").isdigit():
                continue
            cid = int(r["code_id"])
            n, k, m = table[cid]
            s_disp, dur, _ = labc[r["label"]]
            b = int(r["blocks_evaluated"]) // int(r["states"])
            disp = s_disp * b
            ok = int(r["blocks_ok"])
            p = 1 - ok / disp
            ed = eps_d5(p, m)
            brut = (b * m - 1) * 256 * s_disp / dur / 1024
            out.append({"capture": a.name, "cond": r["cond"], "label": r["label"], "id": cid, "code": r["code"],
                        "m": m, "etats_affiches": s_disp, "etats_evalues": r["states"], "blocs_affiches": disp,
                        "blocs_ok": ok, "non_converges": r["not_converged"], "crc_en_defaut": r["crc_mismatch"],
                        "charges_fausses": r["wrong_payload"], "p_pct": f"{100 * p:.3f}",
                        "eps_d5_pct": f"{100 * ed:.2f}",
                        "net_0.1": fmt(brut / 1.1 * 0.998 if ed <= 0.10 else None)})
    write(out, CCOLS, a.out)


def main():
    # Sorties en LF même sous Windows (pas de traduction en CRLF de la sortie standard).
    sys.stdout.reconfigure(newline="\n")
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("codes", "d5", "table", "xval", "states", "obs", "chain"):
        p = sub.add_parser(name)
        if name == "d5":
            continue
        p.add_argument("--repo", required=True)
        if name == "codes":
            continue
        p.add_argument("--name", required=True)
        p.add_argument("--lab", required=True)
        p.add_argument("--replay", nargs="+", required=True)
        p.add_argument("--calib", default="a-hist64x2-w8")
        p.add_argument("--decoder", default="entier_lot16")
        p.add_argument("--out")
        if name == "xval":
            p.add_argument("--from-name")
            p.add_argument("--from-lab")
            p.add_argument("--from-replay", nargs="+")
        if name == "states":
            p.add_argument("--code", required=True)
            p.add_argument("--lost-only", action="store_true")
    a = ap.parse_args()
    {"codes": cmd_codes, "d5": cmd_d5, "table": cmd_table, "xval": cmd_xval, "states": cmd_states,
     "obs": cmd_obs, "chain": cmd_chain}[a.cmd](a)


if __name__ == "__main__":
    main()
