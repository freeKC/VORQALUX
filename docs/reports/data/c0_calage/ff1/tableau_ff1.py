"""Tables du rejeu FF1 de la séance C0 (lot A2 de l'ADR 0013, tâche « ff1 ») : CALCUL sur REJEU.

Entrées (hors dépôt, produites par rejeu_ff1.sh) : $W/runs/<capture>-run (ff1-run) et
$W/runs/<capture>-edge (ff1-edge, variantes produit et isi-produit+produit), pour les captures
directes F-r6, F-t3, F-z3, F-z3b et les rejeux réduits F-r6_x2_s<σ> ; rapports de la séance
(<étape>/decode/rapport : fast-decode figé) et décodages avec égaliseur de l'orchestrateur
(work/ff1/C0/<étape>-neq/rapport).

Conventions :
- p (pertes) = 1 − blocs corrects ÷ (états affichés × B), un état affiché jamais évalué compte
  pour B blocs perdus (convention de net_rates.py) ; « perdus_eval » = sur les seuls états évalués ;
- NET D5 (ADR 0013 D1) = brut × 0,998 ÷ 1,10, publié seulement si ε_D5(p, m) ≤ 10 % (règle D5 de
  l'ADR 0012, net_rates.eps_d5), sinon « non publiable » ; brut = (B·m − 1) × 256 × états/s ÷ 1024,
  états/s = états affichés ÷ durée du journal de l'émetteur (cadence MESURÉE de chaque rafale) ;
- sélection « sans_incident » (F-r6 et ses rejeux réduits seulement) : retire les états dont au
  moins une observation vient d'une image à moins de 4 marqueurs (images 0 à 2 puis 321 à 345 de
  F-r6) et les états affichés jamais observés (images 322 à 333 et 335 non verrouillées) ; règle
  GÉOMÉTRIQUE (nombre de marqueurs par image, frames.csv de F-r6), mais RÉDIGÉE APRÈS que les pertes
  de F-r6 ont été localisées (STATUS.md, 19 h 20) : elle retire 3 états du début de rafale (rangs 0
  à 2) et 17 états autour de l'incident (rangs 214 à 230) ; mêmes compteurs pour les rejeux réduits ;
  la cadence (états/s) reste celle de toute la rafale (cadence réelle : ../k4/resume_k4.txt § 2 bis) ;
- GMI : ff1-run (gmi.csv, toutes les cellules, code 0) pour le produit ; ff1-edge (une cellule sur 4,
  ligne code 0 de variantes.csv) pour le produit et l'égaliseur ; le gain de l'égaliseur est donné
  dans ../tableau.md (T4) des deux façons : égaliseur ff1-edge / produit ff1-run, et à échantillon
  égal (égaliseur ff1-edge / produit ff1-edge) ; k1.csv reprend pour la sélection sans_incident la
  GMI de toute la capture (GMI sans l'incident : ../k4/types_admis.csv).

Usage : python -I -X utf8 tableau_ff1.py [W]   (W défaut D:/dev/VORQALUX/work/c0/ff1)
Sorties dans le dossier du script : codes.csv, captures.csv, identite.csv, k1.csv, k2.csv,
carte_8x5.csv, pourtour_interieur.csv, incident_F-r6.csv, resume.txt ; pieces/ : copies des
résumés (summary.txt) et CSV courts de chaque rejeu (net.csv, gmi.csv, conditions.csv,
variantes.csv, echelles.csv) et journaux de vqlab downscale.
"""
import csv
import importlib.util
import json
import math
import os
import re
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", "..", "..", ".."))
W = sys.argv[1] if len(sys.argv) > 1 else "D:/dev/VORQALUX/work/c0/ff1"
SEANCE = "D:/dev/VORQALUX/work/lab/seanceC0-20261205"
NEQ = "D:/dev/VORQALUX/work/ff1/C0"

spec = importlib.util.spec_from_file_location(
    "net_rates", os.path.join(REPO, "docs", "reports", "data", "ff1_hauts_rendements", "net_rates.py"))
nr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nr)

# capture, étape de séance (journal, rapport), mode, description
CAPS = [
    ("F-r6", "F-r6", "R1", "3840×2160 à 30 i/s, code affiché 3, tenue 6"),
    ("F-t3", "F-t3", "R3", "1920×1080 à 30 i/s, code affiché 0, tenue 6"),
    ("F-z3", "F-z3", "R3", "1920×1080 à 30 i/s, code affiché 0, tenue 8"),
    ("F-z3b", "F-z3b", "R4", "1920×1080 à 60 i/s, code affiché 0, tenue 8"),
]
REDUCED = [("F-r6_x2_s0", 0.0), ("F-r6_x2_s0.4", 0.4), ("F-r6_x2_s0.8", 0.8)]
CALIB, DECODER, COMBINE = "a-hist64x2-w8", "entier_lot16", "moyenne"
VARS = (("produit", "produit"), ("egaliseur", "isi-produit+produit"))
OUT = []


def say(s=""):
    OUT.append(s)
    print(s)


def rd(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f))


def wr(name, rows, cols=None):
    if not rows:
        return
    cols = cols or list(rows[0].keys())
    with open(os.path.join(HERE, name), "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=cols, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def popcount(x):
    return bin(int(x)).count("1")


def f1(x, nd=1):
    if x is None:
        return "non publiable"
    if isinstance(x, float) and math.isnan(x):
        return "NaN"
    return f"{x:.{nd}f}"


TABLE = nr.code_table(REPO)  # (n, k) → (id, m, num, den)


def run_dir(n):
    return os.path.join(W, "runs", f"{n}-run")


def edge_dir(n):
    return os.path.join(W, "runs", f"{n}-edge")


def frames_states(n):
    """frames.csv : liste (rang, verrouillée, nb marqueurs, échelle, bandeaux, états attribués)."""
    out = []
    for r in rd(os.path.join(run_dir(n), "frames.csv")):
        sts = [int(a) for a, _ in re.findall(r"(\d+):(\d+)", r["etats_attribues"])]
        out.append({"rang": int(r["rang"]), "lock": r["verrouillee"] == "1",
                    "nm": popcount(r["marqueurs"]) if r["marqueurs"] not in ("", "-") else 0,
                    "echelle": float(r["echelle"]) if r["echelle"] not in ("", "-") else 0.0,
                    "bh": r["bandeau_haut"], "bb": r["bandeau_bas"], "states": sts})
    return out


def state_codes(n):
    """{code_id: {compteur: (blocs, corrects)}} du produit (ff1-run)."""
    out = {}
    for r in rd(os.path.join(run_dir(n), "state_codes.csv")):
        if r["calib"] != CALIB or r["decoder"] != DECODER or r["combine"] != COMBINE:
            continue
        cid = TABLE[(int(r["n"]), int(r["k"]))][0]
        d = out.setdefault(cid, {})
        b, ok = d.get(int(r["state"]), (0, 0))
        d[int(r["state"])] = (b + int(r["blocks"]), ok + int(r["blocks_ok"]))
    return out


def edge_states(n, var):
    """{code_id: {compteur: (blocs, corrects)}} de variantes_etats.csv (None si absent)."""
    p = os.path.join(edge_dir(n), "variantes_etats.csv")
    if not os.path.exists(p):
        return None
    out = {}
    for r in rd(p):
        if r["variante"] != var or r["compteur"] == "-":
            continue
        out.setdefault(int(r["code"]), {})[int(r["compteur"])] = (int(r["blocs"]), int(r["corrects"]))
    return out


def net_of(brut, p, m):
    eps = nr.eps_d5(p, m)
    return (brut / 1.10 * 0.998 if eps <= 0.10 else None), eps


# ---------------------------------------------------------------------------------------------
# Incident de F-r6 (règle géométrique, voir l'en-tête).

INCIDENT, inc_rows, img_few, img_unlock, c_lo = set(), [], [], [], 0
if os.path.exists(os.path.join(run_dir("F-r6"), "summary.txt")):
    fr6 = frames_states("F-r6")
    seen = {}
    for fr in fr6:
        for c in fr["states"]:
            seen.setdefault(c, []).append(fr)
    cond_r6 = rd(os.path.join(run_dir("F-r6"), "analyse", "conditions.csv"))[0]
    sc_r6 = state_codes("F-r6")
    all_counters = sorted(set().union(*[set(d) for d in sc_r6.values()]) | set(seen))
    c_lo, c_hi = min(all_counters), max(all_counters)
    INCIDENT = set()
    inc_rows = []
    so_r6 = {int(r["state"]): r for r in rd(os.path.join(run_dir("F-r6"), "state_obs.csv"))}
    for c in range(c_lo, c_hi + 1):
        frs = seen.get(c, [])
        few = [f["rang"] for f in frs if f["nm"] < 4]
        if not frs or few:
            INCIDENT.add(c)
            o = so_r6.get(c)
            inc_rows.append({"compteur": c, "rang_etat": c - c_lo,
                             "images": " ".join(str(f["rang"]) for f in frs) or "-",
                             "images_moins_de_4_marqueurs": " ".join(map(str, few)) or "-",
                             "marqueurs_par_image": " ".join(str(f["nm"]) for f in frs) or "-",
                             "erreur_dure_etat": f"{float(o['ber_hard']):.4f}" if o else "non évalué",
                             "rangees_propres_obs": o["obs_clean_row_fraction"] if o else "-",
                             "blocs_code3_corrects": "/".join(str(x) for x in sc_r6.get(3, {}).get(c, ("-", "-"))[::-1]),
                             "motif": "jamais observé" if not frs else "observation à moins de 4 marqueurs"})
    wr("incident_F-r6.csv", inc_rows)
    img_few = [f["rang"] for f in fr6 if f["lock"] and f["nm"] < 4]
    img_unlock = [f["rang"] for f in fr6 if not f["lock"]]


def ranges(v):
    v = sorted(v)
    out, s = [], None
    for i, x in enumerate(v):
        if s is None:
            s = x
        if i + 1 == len(v) or v[i + 1] != x + 1:
            out.append(f"{s}" if s == x else f"{s}–{x}")
            s = None
    return ", ".join(out)


say("# Rejeu FF1 de C0 (REJEU hors ligne, captures prises téléphone TENU À LA MAIN)")
say()
if INCIDENT:
    say(f"Incident de F-r6 (règle géométrique) : images verrouillées à moins de 4 marqueurs "
        f"{len(img_few)} ({ranges(img_few)}) ; images non verrouillées {len(img_unlock)} "
        f"({ranges(img_unlock)}) ; états retirés {len(INCIDENT)} sur {c_hi - c_lo + 1} affichés "
        f"(compteurs relatifs {ranges([c - c_lo for c in INCIDENT])}).")
else:
    say("Incident de F-r6 : NOT RUN (rejeu de F-r6 absent)")

# ---------------------------------------------------------------------------------------------
# Par capture et par code.

codes_rows, cap_rows, ident_rows = [], [], []
RES = {}  # (capture, sélection, variante, code) → dict


def per_capture(n, step, mode, desc, reduced=False):
    rdir, edir = run_dir(n), edge_dir(n)
    if not os.path.exists(os.path.join(rdir, "summary.txt")):
        say(f"{n} : ff1-run NOT RUN (sortie absente)")
        return
    cond = rd(os.path.join(rdir, "analyse", "conditions.csv"))[0]
    disp, dur = int(cond["states_displayed"]), float(cond["duration_s"])
    net = {int(r["id"]): r for r in rd(os.path.join(rdir, "net.csv"))} \
        if os.path.exists(os.path.join(rdir, "net.csv")) else {}
    gmi = {TABLE[(int(r["code"].split("(")[1].split(",")[0]),
                  int(r["code"].split(",")[1].rstrip(")")))][0]: float(r["gmi_bits"])
           for r in rd(os.path.join(rdir, "gmi.csv")) if r["calib"] == CALIB}
    ver = json.load(open(os.path.join(rdir, "verdict.json"), encoding="utf-8"))
    sc = state_codes(n)
    frs = frames_states(n)
    so = rd(os.path.join(rdir, "state_obs.csv"))
    counters = sorted(set().union(*[set(d) for d in sc.values()]))
    lo, hi = counters[0], counters[-1]
    displayed = list(range(lo, hi + 1))
    if len(displayed) != disp:
        say(f"{n} : ATTENTION états affichés {disp} ≠ étendue des compteurs {len(displayed)}")
    complete = sum(1 for r in so if int(r["obs_complete95"]) >= 1)
    union_full = sum(1 for r in so if r["clean_rows_union"] == r["rows"])
    banner_states = set()
    for f in frs:
        for c in f["states"]:
            if f["bh"] == str(c) or f["bb"] == str(c):
                banner_states.add(c)
    locked = [f for f in frs if f["lock"]]
    sc_lock = [f["echelle"] for f in locked if f["echelle"] > 0]
    n_lock = len(locked)
    edge_ok = os.path.exists(os.path.join(edir, "summary.txt"))
    ev = {}
    if edge_ok:
        for r in rd(os.path.join(edir, "variantes.csv")):
            ev[(r["variante"], int(r["code"]))] = r
    gmi_edge = {v: float(ev[(vv, 0)]["gmi"]) if (vv, 0) in ev else float("nan") for v, vv in VARS}
    cap = {
        "capture": n, "mode": mode, "description": desc,
        "nature": "REJEU réduit (vqlab downscale ÷2) d'une capture à la main" if reduced
        else "REJEU de capture physique (MESURE de canal), téléphone tenu à la main",
        "images": len(frs), "images_verrouillees": n_lock,
        "images_verrouillees_pct": f"{100 * n_lock / len(frs):.2f}",
        "images_bandeau_lu": sum(1 for f in frs if f["bh"] not in ("", "-") or f["bb"] not in ("", "-")),
        "images_4_marqueurs": sum(1 for f in locked if f["nm"] >= 4),
        "images_3_marqueurs": sum(1 for f in locked if f["nm"] == 3),
        "etats_affiches": disp, "duree_journal_s": f"{dur:.3f}", "etats_s": f"{disp / dur:.3f}",
        "images_par_etat": f"{len(frs) / disp:.2f}",
        "etats_evalues": ver.get("states_evaluated"),
        "etats_bandeau_lu": len(banner_states), "etats_bandeau_lu_pct": f"{100 * len(banner_states) / disp:.2f}",
        "etats_vus_en_entier_obs95": complete, "etats_vus_en_entier_union": union_full,
        "echelle_debut": f"{sc_lock[0]:.4f}" if sc_lock else "",
        "echelle_mediane": f"{statistics.median(sc_lock):.4f}" if sc_lock else "",
        "echelle_fin": f"{sc_lock[-1]:.4f}" if sc_lock else "",
        "echelle_min": f"{min(sc_lock):.4f}" if sc_lock else "",
        "echelle_max": f"{max(sc_lock):.4f}" if sc_lock else "",
        "erreur_dure": f"{ver.get('ber_hard', float('nan')):.4f}",
        "gmi_produit_run": f"{gmi.get(0, float('nan')):.4f}",
        "gmi_produit_edge": f1(gmi_edge["produit"], 4) if edge_ok else "NOT RUN",
        "gmi_egaliseur_edge": f1(gmi_edge["egaliseur"], 4) if edge_ok else "NOT RUN",
        "verdict_run": ver.get("exit_code"),
    }
    cap_rows.append(cap)
    sels = ["toutes"] + (["sans_incident"] if n.startswith("F-r6") else [])
    for sel in sels:
        keep = [c for c in displayed if not (sel == "sans_incident" and c in INCIDENT)]
        keep_set = set(keep)
        for v, vv in VARS:
            per_state = sc if v == "produit" else edge_states(n, vv)
            for cid in range(7):
                nrow = net.get(cid)
                if nrow is None:
                    continue
                m, B = int(nrow["m"]), int(nrow["B"])
                brut = (B * m - 1) * 256 * (disp / dur) / 1024
                if v == "produit":
                    d = per_state.get(cid, {})
                elif per_state is not None:
                    d = per_state.get(cid, {})
                elif sel == "toutes" and (vv, cid) in ev:
                    e = ev[(vv, cid)]
                    d = None
                    tot = (int(e["etats"]), int(e["blocs"]), int(e["corrects"]))
                else:
                    continue
                if v == "egaliseur" and not edge_ok:
                    continue
                if d is not None:
                    dd = {c: x for c, x in d.items() if c in keep_set}
                    tot = (len(dd), sum(x[0] for x in dd.values()), sum(x[1] for x in dd.values()))
                n_states = len(keep)
                ev_states, blocs, ok = tot
                p = 1 - ok / (max(n_states, ev_states) * B)
                net10, eps = net_of(brut, p, m)
                g = gmi.get(cid, float("nan")) if v == "produit" else gmi_edge["egaliseur"]
                row = {"capture": n, "mode": mode, "selection": sel, "variante": v, "code": cid,
                       "rendement": f"{TABLE_ID[cid][2]}/{TABLE_ID[cid][3]}", "m": m, "B": B,
                       "etats_affiches": n_states, "etats_evalues": ev_states,
                       "blocs_evalues": blocs, "blocs_corrects": ok, "perdus_eval": blocs - ok,
                       "perdus_eval_pct": f"{100 * (blocs - ok) / blocs:.4f}" if blocs else "",
                       "p_affiches_pct": f"{100 * p:.4f}", "etats_s": f"{disp / dur:.3f}",
                       "brut_kio_s": f"{brut:.1f}", "eps_d5_pct": f1(100 * eps, 2) if eps < math.inf else "inf",
                       "net_d5_kio_s": f1(net10),
                       "gmi_bit_cellule": f1(g, 4) if v == "produit" or cid == 0 else "",
                       "nature": "CALCUL sur REJEU"}
                codes_rows.append(row)
                RES[(n, sel, v, cid)] = {"p": p, "net": net10, "gmi": g, "eval": (blocs - ok) / blocs if blocs else float("nan")}
                # Contrôle : la ligne « toutes / produit » doit redonner net.csv de net_rates.
                if sel == "toutes" and v == "produit":
                    if abs(100 * p - float(nrow["p_pct"])) > 0.0006:
                        say(f"{n} code {cid} : ÉCART p {100 * p:.4f} contre net.csv {nrow['p_pct']}")
    # Identité (lot A2) : code affiché, rejeu en coset contre fast-decode (capture directe).
    if not reduced:
        rap = os.path.join(SEANCE, step, "decode", "rapport")
        dcode = int(ver["displayed_code"])
        et = {int(r["compteur"]): (int(r["blocs"]), int(r["decodes"])) for r in rd(os.path.join(rap, "etats.csv"))}
        mine = sc.get(dcode, {})
        common = set(et) & set(mine)
        diff_states = sum(1 for c in common if et[c] != mine[c])
        fd_lost = sum(b - k for b, k in et.values())
        fd_blocks = sum(b for b, _ in et.values())
        co_lost = sum(b - k for b, k in mine.values())
        co_blocks = sum(b for b, _ in mine.values())
        neq_lost = neq_blocks = ""
        neq_et = os.path.join(NEQ, f"{step}-neq", "rapport", "etats.csv")
        if os.path.exists(neq_et):
            rr = rd(neq_et)
            neq_blocks = sum(int(r["blocs"]) for r in rr)
            neq_lost = neq_blocks - sum(int(r["decodes"]) for r in rr)
        e_eq = ev.get(("isi-produit+produit", dcode))
        # Égaliseur : fast-decode --neighbor-eq contre le rejeu isi-produit+produit, état par état.
        eqs = edge_states(n, "isi-produit+produit")
        eq_cmp = {"neq_etats_communs": "NOT RUN", "neq_etats_differents": "NOT RUN",
                  "neq_perdus_communs": "NOT RUN", "rejeu_eq_perdus_communs": "NOT RUN",
                  "neq_etats_hors_rejeu": "NOT RUN", "neq_perdus_hors_rejeu": "NOT RUN"}
        if eqs is not None and os.path.exists(neq_et):
            nq = {int(r["compteur"]): (int(r["blocs"]), int(r["decodes"])) for r in rd(neq_et)}
            mine_eq = eqs.get(dcode, {})
            cm = set(nq) & set(mine_eq)
            only = set(nq) - set(mine_eq)
            eq_cmp = {"neq_etats_communs": len(cm),
                      "neq_etats_differents": sum(1 for c in cm if nq[c] != mine_eq[c]),
                      "neq_perdus_communs": sum(nq[c][0] - nq[c][1] for c in cm),
                      "rejeu_eq_perdus_communs": sum(mine_eq[c][0] - mine_eq[c][1] for c in cm),
                      "neq_etats_hors_rejeu": len(only),
                      "neq_perdus_hors_rejeu": sum(nq[c][0] - nq[c][1] for c in only)}
        ident_rows.append({
            "capture": n, "code_affiche": dcode,
            "fast_decode_etats": len(et), "rejeu_etats": len(mine), "etats_communs": len(common),
            "etats_differents": diff_states,
            "fast_decode_blocs": fd_blocks, "fast_decode_perdus": fd_lost,
            "rejeu_coset_blocs": co_blocks, "rejeu_coset_perdus": co_lost,
            "ecart_perdus": co_lost - fd_lost,
            "verdict_json_identiques": ver.get("fast_decode", {}).get("identical"),
            "verdict_json_compares": ver.get("fast_decode", {}).get("compared"),
            "fast_decode_neq_blocs": neq_blocks, "fast_decode_neq_perdus": neq_lost,
            "rejeu_egaliseur_blocs": e_eq["blocs"] if e_eq else "NOT RUN",
            "rejeu_egaliseur_perdus": e_eq["perdus"] if e_eq else "NOT RUN",
            **eq_cmp,
        })


TABLE_ID = {v[0]: (k[0], k[1], v[2], v[3]) for k, v in TABLE.items()}
for n, step, mode, desc in CAPS:
    per_capture(n, step, mode, desc)
for n, s in REDUCED:
    per_capture(n, "F-r6", "R1÷2", f"F-r6 réduite ÷2, flou ajouté σ = {s} px, bruit 1 code, sRGB supposée",
                reduced=True)

wr("codes.csv", codes_rows)
wr("captures.csv", cap_rows)
wr("identite.csv", ident_rows)
say()
say("## Identité (lot A2) : rejeu en coset du code affiché contre fast-decode de la séance, état par état")
for r in ident_rows:
    say(f"- {r['capture']} code {r['code_affiche']} : états fast-decode {r['fast_decode_etats']}, rejeu "
        f"{r['rejeu_etats']}, communs {r['etats_communs']}, différents {r['etats_differents']} ; blocs perdus "
        f"fast-decode {r['fast_decode_perdus']} / {r['fast_decode_blocs']}, rejeu {r['rejeu_coset_perdus']} / "
        f"{r['rejeu_coset_blocs']} (écart {r['ecart_perdus']}) ; égaliseur : fast-decode --neighbor-eq "
        f"{r['fast_decode_neq_perdus']} / {r['fast_decode_neq_blocs']}, rejeu isi-produit+produit "
        f"{r['rejeu_egaliseur_perdus']} / {r['rejeu_egaliseur_blocs']} ; sur états communs "
        f"{r['neq_etats_communs']} : différents {r['neq_etats_differents']}, perdus {r['neq_perdus_communs']} "
        f"contre {r['rejeu_eq_perdus_communs']} ; états de --neighbor-eq hors rejeu {r['neq_etats_hors_rejeu']} "
        f"({r['neq_perdus_hors_rejeu']} blocs perdus)")

say()
say("## Captures (MESURE de capture analysée par le rejeu ; échelle = pixels capteur par pixel écran)")
for c in cap_rows:
    say(f"- {c['capture']} ({c['mode']}, {c['description']}) : images {c['images']}, verrouillées "
        f"{c['images_verrouillees']} ({c['images_verrouillees_pct']} %), à 3 marqueurs {c['images_3_marqueurs']}, "
        f"bandeau lu {c['images_bandeau_lu']} ; états affichés {c['etats_affiches']} en {c['duree_journal_s']} s "
        f"({c['etats_s']} états/s, {c['images_par_etat']} images/état), évalués {c['etats_evalues']}, bandeau lu sur "
        f"{c['etats_bandeau_lu']} ({c['etats_bandeau_lu_pct']} %), vus en entier {c['etats_vus_en_entier_obs95']} "
        f"(une observation ≥ 95 % de rangées propres) / {c['etats_vus_en_entier_union']} (union des rangées) ; "
        f"échelle début {c['echelle_debut']}, médiane {c['echelle_mediane']}, fin {c['echelle_fin']} "
        f"(min {c['echelle_min']}, max {c['echelle_max']}) ; erreur dure {c['erreur_dure']} ; GMI produit "
        f"{c['gmi_produit_run']} (ff1-run) / {c['gmi_produit_edge']} (ff1-edge, 1 cellule sur 4), égaliseur "
        f"{c['gmi_egaliseur_edge']}")

say()
say("## Pertes par code (p sur états affichés, %) et NET D5 (Kio/s, ε = 10 % fixe) — CALCUL sur REJEU")
for n in [c["capture"] for c in cap_rows]:
    for sel in ("toutes", "sans_incident"):
        for v, _ in VARS:
            ks = [(n, sel, v, cid) for cid in range(7)]
            if not all(k in RES for k in ks):
                continue
            say(f"- {n} [{sel}] {v} : " + " ; ".join(
                f"c{cid} {100 * RES[k]['p']:.3f} % / {f1(RES[k]['net'])}" for cid, k in enumerate(ks)))

# ---------------------------------------------------------------------------------------------
# K1 : falaise par mode (code le plus haut dont la perte est ≤ 1 %).


def k1(n, sel, v, key="p"):
    best = None
    for cid in range(7):
        r = RES.get((n, sel, v, cid))
        if r is None:
            return "NOT RUN"
        if r[key] <= 0.01:
            best = cid
    return "aucun" if best is None else best


k1_rows = []
for n, _, mode, _ in CAPS + [(x, "", "R1÷2", "") for x, _ in REDUCED]:
    for sel in ("toutes", "sans_incident"):
        if (n, sel, "produit", 0) not in RES:
            continue
        row = {"capture": n, "mode": mode, "selection": sel}
        for v, _ in VARS:
            row[f"falaise_{v}"] = k1(n, sel, v)
            row[f"falaise_{v}_etats_evalues"] = k1(n, sel, v, "eval")
            row[f"gmi_{v}"] = f1(RES.get((n, sel, v, 0), {}).get("gmi", float("nan")), 4)
        k1_rows.append(row)
wr("k1.csv", k1_rows)
say()
say("## K1 : code le plus haut à perte ≤ 1 % (p sur états affichés ; entre parenthèses : sur états évalués)")
for r in k1_rows:
    say(f"- {r['capture']} ({r['mode']}, {r['selection']}) : produit {r['falaise_produit']} "
        f"({r['falaise_produit_etats_evalues']}), GMI {r['gmi_produit']} ; égaliseur {r['falaise_egaliseur']} "
        f"({r['falaise_egaliseur_etats_evalues']}), GMI {r['gmi_egaliseur']}")

# ---------------------------------------------------------------------------------------------
# K2 : F-r6 ÷2 (rejeu réduit) contre F-t3 (capture directe R3, tenue 6).


def cls(p):
    return "passe" if p < 0.01 else ("echoue" if p > 0.50 else "entre")


k2_rows = []
say()
say("## K2 : rejeu réduit F-r6 ÷2 contre F-t3 direct (GMI ± 10 % relatif ; pertes codes 0 à 4 ± 2 points ; "
    "classement passe < 1 % / échoue > 50 % identique)")
for n, s in REDUCED:
    for sel in ("toutes", "sans_incident"):
        for v, _ in VARS:
            if not all((n, sel, v, c) in RES for c in range(5)) or not all(("F-t3", "toutes", v, c) in RES for c in range(5)):
                continue
            gd, gr = RES[("F-t3", "toutes", v, 0)]["gmi"], RES[(n, sel, v, 0)]["gmi"]
            rel = gr / gd - 1
            dpts = [100 * (RES[(n, sel, v, c)]["p"] - RES[("F-t3", "toutes", v, c)]["p"]) for c in range(5)]
            cl_r = [cls(RES[(n, sel, v, c)]["p"]) for c in range(5)]
            cl_d = [cls(RES[("F-t3", "toutes", v, c)]["p"]) for c in range(5)]
            ok_g = abs(rel) <= 0.10
            ok_p = all(abs(x) <= 2 for x in dpts)
            ok_c = cl_r == cl_d
            row = {"rejeu": n, "sigma_px": s, "selection_rejeu": sel, "variante": v,
                   "gmi_directe": f"{gd:.4f}", "gmi_rejeu": f"{gr:.4f}", "ecart_gmi_rel_pct": f"{100 * rel:+.1f}",
                   "gmi_ok": "oui" if ok_g else "NON"}
            for c in range(5):
                row[f"p{c}_directe_pct"] = f"{100 * RES[('F-t3', 'toutes', v, c)]['p']:.3f}"
                row[f"p{c}_rejeu_pct"] = f"{100 * RES[(n, sel, v, c)]['p']:.3f}"
                row[f"ecart{c}_points"] = f"{dpts[c]:+.2f}"
            row.update({"pertes_ok": "oui" if ok_p else "NON",
                        "classement_directe": "/".join(cl_d), "classement_rejeu": "/".join(cl_r),
                        "classement_ok": "oui" if ok_c else "NON",
                        "K2_tient_lieu": "oui" if (ok_g and ok_p and ok_c) else "NON"})
            k2_rows.append(row)
            say(f"- {n} [{sel}] {v} : GMI {gr:.4f} contre {gd:.4f} ({100 * rel:+.1f} %) ; écarts de pertes codes 0–4 "
                + " ".join(f"{x:+.2f}" for x in dpts) + f" points ; classement {'/'.join(cl_r)} contre {'/'.join(cl_d)}"
                f" → K2 {'tenu' if (ok_g and ok_p and ok_c) else 'NON tenu'}")
wr("k2.csv", k2_rows)

# ---------------------------------------------------------------------------------------------
# Carte 8 × 5 du flou (diaphonies, ff1-edge zones_fines.csv agrégées comme verif_b.py).

carte_rows, pi_rows = [], []
for n in [c["capture"] for c in cap_rows]:
    zf = os.path.join(edge_dir(n), "zones_fines.csv")
    if not os.path.exists(zf):
        continue
    agg = {}
    for r in rd(zf):
        gx, gy = int(r["zx"]) // 4, int(r["zy"]) // 4
        w = float(r["etat_cellules"])
        a = agg.setdefault((gx, gy), [0.0] * 5)
        vals = [float(r["diaphonie_h"]), float(r["diaphonie_v"]), float(r["etat_ber"]), float(r["gain_bit"])]
        if any(math.isnan(x) for x in vals) or w <= 0:
            continue
        a[0] += w
        for i, x in enumerate(vals):
            a[i + 1] += w * x
    for (gx, gy), a in sorted(agg.items(), key=lambda t: (t[0][1], t[0][0])):
        carte_rows.append({"capture": n, "zx": gx, "zy": gy,
                           "zone": "pourtour" if gx in (0, 7) or gy in (0, 4) else "interieur",
                           "cellules_etat": int(a[0]), "diaphonie_h": f"{a[1] / a[0]:.3f}",
                           "diaphonie_v": f"{a[2] / a[0]:.3f}", "ber_etat": f"{a[3] / a[0]:.4f}",
                           "gain_bit": f"{a[4] / a[0]:.1f}"})
    for zone in ("pourtour", "interieur"):
        rr = [r for r in carte_rows if r["capture"] == n and r["zone"] == zone]
        wsum = sum(r["cellules_etat"] for r in rr)
        pi_rows.append({"capture": n, "zone": zone, "zones": len(rr),
                        **{k: f"{sum(float(r[k]) * r['cellules_etat'] for r in rr) / wsum:.4f}"
                           for k in ("diaphonie_h", "diaphonie_v", "ber_etat", "gain_bit")},
                        "diaphonie_h_min": min(r["diaphonie_h"] for r in rr),
                        "diaphonie_h_max": max(r["diaphonie_h"] for r in rr)})
wr("carte_8x5.csv", carte_rows)
wr("pourtour_interieur.csv", pi_rows)
say()
say("## Carte 8 × 5 du flou (diaphonie = poids des voisines rapporté à celui du bit, valeur brute ; REJEU)")
for n in [c["capture"] for c in cap_rows]:
    rr = [r for r in carte_rows if r["capture"] == n]
    if not rr:
        continue
    for key in ("diaphonie_h", "diaphonie_v"):
        say(f"- {n} {key} (haut en premier) :")
        for gy in range(5):
            say("    " + " ".join(r[key] for r in rr if int(r["zy"]) == gy))
    for r in [x for x in pi_rows if x["capture"] == n]:
        say(f"  {r['zone']} ({r['zones']} zones) : diaphonie h {r['diaphonie_h']} v {r['diaphonie_v']}, "
            f"erreur dure {r['ber_etat']}, gain {r['gain_bit']}")

with open(os.path.join(HERE, "resume.txt"), "w", encoding="utf-8", newline="\n") as f:
    f.write("\n".join(OUT) + "\n")

# ---------------------------------------------------------------------------------------------
# Pièces : copies des résumés et CSV courts des rejeux (chemins admis : work/ et E:/VORQALUX_debord/).

PIECES = os.path.join(HERE, "pieces")
os.makedirs(PIECES, exist_ok=True)
for n in [c["capture"] for c in cap_rows]:
    for src, dst in ((os.path.join(run_dir(n), "summary.txt"), f"{n}_run_summary.txt"),
                     (os.path.join(run_dir(n), "net.csv"), f"{n}_run_net.csv"),
                     (os.path.join(run_dir(n), "gmi.csv"), f"{n}_run_gmi.csv"),
                     (os.path.join(run_dir(n), "analyse", "conditions.csv"), f"{n}_run_conditions.csv"),
                     (os.path.join(edge_dir(n), "summary.txt"), f"{n}_edge_summary.txt"),
                     (os.path.join(edge_dir(n), "variantes.csv"), f"{n}_edge_variantes.csv"),
                     (os.path.join(edge_dir(n), "echelles.csv"), f"{n}_edge_echelles.csv"),
                     (os.path.join(W, "runs", f"downscale_{n}.log"), f"{n}_downscale.log")):
        if os.path.exists(src):
            with open(src, encoding="utf-8") as f:
                txt = f.read().replace("\r\n", "\n")
            with open(os.path.join(PIECES, dst), "w", encoding="utf-8", newline="\n") as f:
                f.write(txt)
