"""Séance C0 (2026-12-05), lot « labo » : tableaux des six rafales du labo A-m1, A-m5, A-m3, A-m6
(campagne multirécepteurs, quatre modes de capture) et A-d3, A-d6 (campagne modulations), régénérés
à partir des analyses `vqlab` de la séance (lecture seule), des rejeux réduits de `rejeu_reduit.sh`
et `rejeu_echelle.sh`, et (si présents) des GMI de `codes_gmi.sh`.

TÉLÉPHONE TENU À LA MAIN pendant toute la séance (fait établi par l'utilisateur après la séance) :
la distance et la visée changent d'une rafale à l'autre et pendant une rafale. Chaque comparaison
entre deux rafales (rejeu réduit de A-m1 contre capture directe, A-m3 contre A-d3…) compare donc
deux prises à la main, à des échelles différentes, publiées à côté ; aucune comparaison de champ de
vue entre modes (M3) n'est conclue ici.

Régénérer toutes les pièces du dossier (racine du dépôt, une commande lourde à la fois) :
    P=docs/reports/data/c0_calage/labo; W=D:/dev/VORQALUX/work/c0/labo2
    THREADS=8 bash $P/rejeu_reduit.sh $W/rejeu      # ≈ 20 min sur le PC de la séance
    THREADS=8 bash $P/rejeu_echelle.sh $W/rejeu     # ≈ 6 min
    THREADS=8 bash $P/codes_gmi.sh $W/codes         # ≈ 2 min (GMI de K12 (a))
    bash $P/multirecepteurs_c0.sh $W                # règle MODULATIONS.md § 6.1, MESURE
    python -I -X utf8 $P/alertes_phase.py           # alertes
    python -I -X utf8 $P/tableau_labo.py            # ce script
  (codes_m.sh : verdict à codes souples, NOT RUN, voir son en-tête.)
Contrôles faits : ÷1 du rejeu σ 0 de A-m1 = analyse de séance (33 classes, écart 0) ; rejeu σ 0,8 de
A-m1 à ÷1,5 et ÷2 = `multires` de la séance (66 lignes, écart 0) ; deux passages du rejeu σ 0 de A-m1
identiques octet pour octet ; SHA-256 des copies de E: lues (A-m1 = offload.json ; A-m3, A-d3 = D:).

Usage (racine du dépôt) :
    python -I -X utf8 docs/reports/data/c0_calage/labo/tableau_labo.py \
        [--seance D:/dev/VORQALUX/work/lab/seanceC0-20261205] \
        [--rejeu D:/dev/VORQALUX/work/c0/labo2/rejeu] [--codes D:/dev/VORQALUX/work/c0/labo2/codes] \
        [--out docs/reports/data/c0_calage/labo]

Écrit dans --out :
  information_directe.csv     I (information mutuelle à décision dure, `mi_bits`), SER, débits, blocs
                              RS(255,191), par étape, condition et classe (MESURE) ; I par px² d'écran ;
  haar_contre_autres.csv      par étape : meilleure émission Haar (P1, P0) et meilleure non Haar, en
                              information et en débit utile RS dur (MESURE) ;
  validation_rejeu_labo.csv   rejeu réduit (REJEU NON VALIDÉ) contre capture directe, par condition et
                              classe : écart relatif de I, fractions de blocs RS, classement ;
  validation_rejeu_resume.csv résumé par (source, facteur, σ, tons) et lecture « labo » adaptée de K2 ;
  repetabilite_rafales.csv    deux captures DIRECTES du même mode (A-m3 / A-d3, A-m6 / A-d6) : plancher ;
  k12_surface.csv             rapport d'information 2 px / 4 px par unité de surface (K12 (a), P4) ;
  echelles.csv                échelle (pixels capteur par pixel d'écran) par rafale : médiane, min, max,
                              début, fin ; mise au point verrouillée ; échelle × facteur du mode ;
  resume_labo.txt             nombres clés (texte).
Bibliothèque standard seulement.
"""
import csv
import json
import math
import os
import statistics
import sys

ARGS = {"--seance": "D:/dev/VORQALUX/work/lab/seanceC0-20261205",
        "--rejeu": "D:/dev/VORQALUX/work/c0/labo2/rejeu",
        "--codes": "D:/dev/VORQALUX/work/c0/labo2/codes",
        "--out": os.path.dirname(os.path.abspath(__file__))}
a = sys.argv[1:]
for i in range(0, len(a) - 1, 2):
    ARGS[a[i]] = a[i + 1]
S, RJ, CO, OUT = ARGS["--seance"], ARGS["--rejeu"], ARGS["--codes"], ARGS["--out"]

STEPS = [("A-m1", "3840x2160", 1.0), ("A-m5", "2560x1440", 1.5), ("A-m3", "1920x1080", 2.0),
         ("A-m6", "1280x720", 3.0), ("A-d3", "1920x1080", 2.0), ("A-d6", "1280x720", 3.0)]
FAC = {st: fac for st, _, fac in STEPS}
# (source, facteur nominal) -> capture directe du mode visé (même séance, AUTRE prise à la main)
PAIRS = [("A-m1", 1.5, "A-m5"), ("A-m1", 2.0, "A-m3"), ("A-m1", 3.0, "A-m6"),
         ("A-m3", 1.5, "A-m6"), ("A-d3", 1.5, "A-d6")]
SIGMAS = ["0", "0.4", "0.8"]
I_MIN = 0.05      # classes dont I direct < 0,05 bit : listées, exclues du résumé (écart relatif instable)
TOL = 0.10        # ± 10 % relatif (seuil de K2 sur la GMI, appliqué ici à I)
PTS = 2.0         # ± 2 points (seuil de K2 sur les pertes de blocs, appliqué ici aux blocs RS)
PASS, FAIL = 0.99, 0.50   # fraction de blocs RS vérifiés : « passe » ≥ 0,99, « échoue » < 0,50
HAAR = ("haar_p1", "haar_p0")


def rd(p):
    if not os.path.exists(p):
        return []
    with open(p, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh))


def fl(x):
    try:
        v = float(x)
        return v if v == v else None
    except (TypeError, ValueError):
        return None


def wr(name, rows, cols):
    with open(os.path.join(OUT, name), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=cols, lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: r.get(k, "") for k in cols})


def f(v, nd=4):
    return "" if v is None else f"{v:.{nd}f}"


def cls(x):
    return "passe" if x >= PASS else ("échoue" if x < FAIL else "entre")


def direct(step):
    """{(label, classe): ligne} : « * » depuis conditions.csv, classes depuis stages.csv."""
    ana = os.path.join(S, step, "analyse")
    out = {}
    for c in rd(os.path.join(ana, "conditions.csv")):
        out[(c["label"], "*")] = {
            "modulation": c["modulation"], "cell_px": fl(c["cell_px"]), "feature_px": fl(c["cell_px"]),
            "levels": c["levels"],
            "mi": fl(c["mi_bits"]), "ser": fl(c["ser"]), "info": fl(c["information_bit_s"]),
            "brut": fl(c["brut_affiche_bit_s"]), "utile": fl(c["utile_final_octet_s"]),
            "disp": fl(c["blocks_displayed"]), "ok": fl(c["blocks_unique_verified"]),
            "fsc": fl(c["fraction_states_clean"]), "crf": fl(c["clean_row_fraction"]),
            "states": fl(c["states_displayed"])}
    for s in rd(os.path.join(ana, "stages.csv")):
        out[(s["label"], s["stage"])] = {
            "modulation": s["modulation"], "cell_px": fl(s["cell_px"]), "feature_px": fl(s["feature_px"]),
            "levels": "", "mi": fl(s["mi_bits"]), "ser": fl(s["ser"]), "info": fl(s["information_bit_s"]),
            "brut": fl(s["brut_affiche_bit_s"]), "snr": fl(s["snr_db"])}
    return out


D = {st: direct(st) for st, _, _ in STEPS}

# ------------------------------------------------------------------ échelles (prises à la main)
ech, ECH = [], {}
for st, size, fac in STEPS:
    fr = rd(os.path.join(S, st, "analyse", "frames.csv"))
    sc = [fl(r["scale"]) for r in fr if r["locked"] == "1" and fl(r["scale"])]
    n = len(sc)
    first, last = statistics.median(sc[:30]), statistics.median(sc[-30:])
    allm = statistics.median(sc)
    ECH[st] = allm
    foc = json.load(open(os.path.join(S, st, "check.json"), encoding="utf-8"))["facts"].get("focus_distance_median_dpt")
    ech.append({"etape": st, "capture": size, "facteur_nominal": fac, "images_verrouillees": n,
                "mise_au_point_dpt": f(foc, 3), "echelle_mediane": f(allm), "echelle_min": f(min(sc)),
                "echelle_max": f(max(sc)), "echelle_30_premieres": f(first), "echelle_30_dernieres": f(last),
                "derive_dans_la_rafale_pc": f(100 * (last / first - 1), 2),
                "amplitude_min_max_pc": f(100 * (max(sc) / min(sc) - 1), 2),
                "echelle_x_facteur_equivalent_4K": f(allm * fac),
                "M3_champ_de_vue": "NON CONCLU (téléphone tenu à la main : distance différente à chaque rafale)"})
xs = [fl(e["mise_au_point_dpt"]) for e in ech]
ys = [fl(e["echelle_x_facteur_equivalent_4K"]) for e in ech]


def corr(xs, ys):
    mx, my = statistics.mean(xs), statistics.mean(ys)
    cov = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    return cov / math.sqrt(sum((x - mx) ** 2 for x in xs) * sum((y - my) ** 2 for y in ys)), \
        cov / sum((x - mx) ** 2 for x in xs)


CORR6, PENTE6 = corr(xs, ys)
CORR5, PENTE5 = corr(xs[1:], ys[1:])
wr("echelles.csv", ech, list(ech[0].keys()))

# ------------------------------------------------------------------ information directe (MESURE)
rows = []
for st, size, fac in STEPS:
    for (lab, stg), r in D[st].items():
        fp = r["feature_px"]
        frac = r["ok"] / r["disp"] if (r.get("disp") and r.get("ok") is not None) else None
        rows.append({
            "etape": st, "capture": size, "echelle_mediane": f(ECH[st]), "label": lab, "classe": stg,
            "modulation": r["modulation"], "niveaux": r["levels"], "taille_px_ecran": f(fp, 0),
            "I_bit_par_symbole": f(r["mi"]), "SER": f(r["ser"], 5),
            "I_bit_par_px2_ecran": f(r["mi"] / (fp * fp)) if (r["mi"] is not None and fp) else "",
            "information_kio_s": f(r["info"] / 8192, 1) if r["info"] is not None else "",
            "brut_affiche_kio_s": f(r["brut"] / 8192, 1) if r["brut"] is not None else "",
            "utile_final_rs_kio_s": f(r["utile"] / 1024, 1) if r.get("utile") is not None else "",
            "blocs_verifies": f(r.get("ok"), 0), "blocs_affiches": f(r.get("disp"), 0),
            "fraction_blocs_rs": f(frac), "classement_rs": cls(frac) if frac is not None else "",
            "etats_captes_proprement": f(r.get("fsc"), 3), "rangees_propres": f(r.get("crf"), 3),
            "nature": "MESURE (prise à la main)"})
wr("information_directe.csv", rows, list(rows[0].keys()))

# ------------------------------------------------------------------ Haar contre les autres (MESURE)
hc = []
for st, size, fac in STEPS:
    cond = [(lab, r) for (lab, stg), r in D[st].items() if stg == "*" and r["info"] is not None
            and r["modulation"] != "flat"]
    for crit, key, kio in (("information", "info", 8192), ("utile RS dur", "utile", 1024)):
        hs = [(lab, r[key] / kio) for lab, r in cond if r["modulation"] in HAAR and r.get(key) is not None]
        ns = [(lab, r[key] / kio) for lab, r in cond if r["modulation"] not in HAAR and r.get(key) is not None]
        if not hs or not ns:
            continue
        bh, bn = max(hs, key=lambda x: x[1]), max(ns, key=lambda x: x[1])
        hc.append({"etape": st, "capture": size, "critere": crit, "meilleure_haar": bh[0], "kio_s_haar": f(bh[1], 1),
                   "meilleure_non_haar": bn[0], "kio_s_non_haar": f(bn[1], 1),
                   "rapport_haar_sur_non_haar": f(bh[1] / bn[1], 3) if bn[1] else "",
                   "nature": "MESURE (prise à la main ; une rafale, intervalles dans multirecepteurs.md)"})
wr("haar_contre_autres.csv", hc, list(hc[0].keys()))

# ------------------------------------------------------------------ rejeu réduit contre direct
val, summ = [], []
# Contrôle croisé : le même rejeu de A-m1 contre l'AUTRE capture directe du mode (A-d3, A-d6 : autre
# campagne, émissions « -rs » communes, quatre marqueurs dans toutes les images).
PAIRS_X = [("A-m1", 2.0, "A-d3"), ("A-m1", 3.0, "A-d6")]
JOBS = [(src, fac, tgt, f"{src}_s{sig}", sig, "srgb", "nominal") for src, fac, tgt in PAIRS + PAIRS_X
        for sig in SIGMAS]
JOBS += [(src, fac, tgt, f"{src}_ramp_s0", "0", "ramp", "nominal") for src, fac, tgt in PAIRS + PAIRS_X
         if src == "A-m1"]
JOBS += [(src, round(ECH[src] / ECH[tgt], 4), tgt, f"{src}_ech_s0", "0", "srgb", "apparié à l'échelle mesurée")
         for src, _, tgt in PAIRS]
for src, fac, tgt, sub, sig, tone, kind in JOBS:
    mfile = os.path.join(RJ, sub, "multires.csv")
    mr = [m for m in rd(mfile) if abs((fl(m["factor"]) or 0) - fac) < 2e-3]
    base = {"source": src, "facteur": fac, "facteur_type": kind, "sigma_px": sig, "tons": tone, "cible": tgt,
            "echelle_source": f(ECH[src]), "echelle_cible_directe": f(ECH[tgt])}
    if not mr:
        summ.append(dict(base, statut="NOT RUN (multires.csv absent)"))
        continue
    errs, agree, nclass, dpts = [], 0, 0, []
    scale_r = fl(mr[0]["sensor_px_per_screen_px"])
    for m in mr:
        key = (m["label"], m["stage"])
        d = D[tgt].get(key)
        if d is None:
            continue
        ir, idr = fl(m["mi_bits"]), d["mi"]
        rel = (ir - idr) / idr if (ir is not None and idr) else None
        row = dict(base, label=m["label"], classe=m["stage"], taille_px_ecran=m["feature_px"],
                   I_rejeu=f(ir), I_direct=f(idr), ecart_relatif_I=f(rel),
                   dans_10pc="" if rel is None else ("oui" if abs(rel) <= TOL else "non"),
                   **{"I_direct_sous_0.05": "oui" if (idr is not None and idr < I_MIN) else "non"})
        if m["stage"] == "*" and fl(m.get("blocks_displayed")):
            fr_ = fl(m["blocks_unique_verified"]) / fl(m["blocks_displayed"])
            fd = d["ok"] / d["disp"] if d.get("disp") else None
            row.update({"fraction_blocs_rejeu": f(fr_), "fraction_blocs_direct": f(fd),
                        "ecart_points_blocs": f(100 * (fr_ - fd), 2) if fd is not None else "",
                        "classe_rejeu": cls(fr_), "classe_direct": cls(fd) if fd is not None else "",
                        "utile_rejeu_kio_s": f(fl(m["utile_final_octet_s"]) / 1024, 1),
                        "utile_direct_kio_s": f(d["utile"] / 1024, 1) if d.get("utile") is not None else ""})
            if fd is not None:
                nclass += 1
                agree += cls(fr_) == cls(fd)
                dpts.append(abs(100 * (fr_ - fd)))
        if rel is not None and idr >= I_MIN:
            errs.append(rel)
        val.append(row)
    ae = [abs(e) for e in errs]
    ok_i = bool(ae) and max(ae) <= TOL
    ok_b = bool(dpts) and max(dpts) <= PTS
    ok_c = nclass > 0 and agree == nclass
    summ.append(dict(base, statut="REJEU NON VALIDÉ",
                     echelle_rejeu=f(scale_r),
                     ecart_echelle_rejeu_sur_cible_pc=f(100 * (scale_r / ECH[tgt] - 1), 2) if scale_r else "",
                     images_identifiees_rejeu=mr[0]["frames_identified"],
                     **{"classes_comparees_I_ge_0.05": len(errs)},
                     ecart_relatif_median=f(statistics.median(errs)) if errs else "",
                     ecart_absolu_median=f(statistics.median(ae)) if ae else "",
                     ecart_absolu_max=f(max(ae)) if ae else "",
                     part_dans_10pc=f(sum(x <= TOL for x in ae) / len(ae), 3) if ae else "",
                     conditions_classement_RS_identique=f"{agree}/{nclass}",
                     ecart_points_blocs_max=f(max(dpts), 2) if dpts else "",
                     lecture_K2_labo=("tiendrait" if (ok_i and ok_b and ok_c) else
                                      "ne tient pas : " + ", ".join(
                                          x for x, bad in (("I hors ± 10 %", not ok_i),
                                                           ("blocs hors ± 2 points", not ok_b),
                                                           ("classement différent", not ok_c)) if bad))))
vcols = ["source", "facteur", "facteur_type", "sigma_px", "tons", "cible", "echelle_source", "echelle_cible_directe",
         "label", "classe", "taille_px_ecran", "I_rejeu", "I_direct", "ecart_relatif_I", "dans_10pc",
         "I_direct_sous_0.05", "fraction_blocs_rejeu", "fraction_blocs_direct", "ecart_points_blocs",
         "classe_rejeu", "classe_direct", "utile_rejeu_kio_s", "utile_direct_kio_s"]
wr("validation_rejeu_labo.csv", val, vcols)
scols = ["source", "facteur", "facteur_type", "sigma_px", "tons", "cible", "statut", "echelle_source",
         "echelle_cible_directe", "echelle_rejeu", "ecart_echelle_rejeu_sur_cible_pc", "images_identifiees_rejeu",
         "classes_comparees_I_ge_0.05", "ecart_relatif_median", "ecart_absolu_median", "ecart_absolu_max",
         "part_dans_10pc", "conditions_classement_RS_identique", "ecart_points_blocs_max", "lecture_K2_labo"]
wr("validation_rejeu_resume.csv", summ, scols)

# contrôle d'identité : ÷1 du rejeu σ 0 de A-m1 contre l'analyse de séance
ident = []
for m in rd(os.path.join(RJ, "A-m1_s0", "multires.csv")):
    if abs((fl(m["factor"]) or 0) - 1.0) < 1e-6:
        d = D["A-m1"].get((m["label"], m["stage"]))
        if d is not None and d["mi"] is not None:
            ident.append(abs(fl(m["mi_bits"]) - d["mi"]))

# ------------------------------------------------------------------ répétabilité entre rafales directes
rep, REPAE = [], {}
for a_, b_ in (("A-m3", "A-d3"), ("A-m6", "A-d6")):
    errs, dp, ag, nc = [], [], 0, 0
    for key, da in D[a_].items():
        db = D[b_].get(key)
        if db is None or da["mi"] is None or db["mi"] is None:
            continue
        rel = (da["mi"] - db["mi"]) / db["mi"] if db["mi"] else None
        row = {"rafale_a": a_, "rafale_b": b_, "echelle_a": f(ECH[a_]), "echelle_b": f(ECH[b_]),
               "label": key[0], "classe": key[1], "I_a": f(da["mi"]), "I_b": f(db["mi"]),
               "ecart_relatif_a_sur_b": f(rel), "I_b_sous_0.05": "oui" if db["mi"] < I_MIN else "non"}
        if key[1] == "*":
            fa = da["ok"] / da["disp"] if da.get("disp") else None
            fb = db["ok"] / db["disp"] if db.get("disp") else None
            row.update({"utile_a_kio_s": f(da["utile"] / 1024, 1) if da.get("utile") is not None else "",
                        "utile_b_kio_s": f(db["utile"] / 1024, 1) if db.get("utile") is not None else "",
                        "fraction_blocs_a": f(fa), "fraction_blocs_b": f(fb),
                        "ecart_points_blocs": f(100 * (fa - fb), 2) if (fa is not None and fb is not None) else "",
                        "captes_a": f(da.get("fsc"), 3), "captes_b": f(db.get("fsc"), 3)})
            if fa is not None and fb is not None:
                dp.append(abs(100 * (fa - fb)))
                nc += 1
                ag += cls(fa) == cls(fb)
        rep.append(row)
        if rel is not None and db["mi"] >= I_MIN:
            errs.append(abs(rel))
    REPAE[(a_, b_)] = (errs, dp, ag, nc)
wr("repetabilite_rafales.csv", rep, ["rafale_a", "rafale_b", "echelle_a", "echelle_b", "label", "classe", "I_a", "I_b",
                                     "ecart_relatif_a_sur_b", "I_b_sous_0.05", "utile_a_kio_s", "utile_b_kio_s",
                                     "fraction_blocs_a", "fraction_blocs_b", "ecart_points_blocs",
                                     "captes_a", "captes_b"])

# ------------------------------------------------------------------ K12 (a) et P4
GMI = {}
for st in ("A-d3", "A-d6"):
    for g in rd(os.path.join(CO, st, "gmi.csv")):
        lab = g.get("label", "")
        cl = g.get("class") or "*"
        v = fl(g.get("gmi_gauss_bits"))   # LLR gaussiens étalonnés par états (calib_split = etats)
        if lab and v is not None:
            GMI[(st, lab, cl)] = v
ratio_rows = []


def ratio_row(step, lab2, lab4, cls2="*", cls4="*", note="", k12=True):
    d2, d4 = D[step].get((lab2, cls2)), D[step].get((lab4, cls4))
    base = {"etape": step, "echelle_mediane": f(ECH[step]), "condition_2px": f"{lab2}/{cls2}",
            "condition_4px": f"{lab4}/{cls4}", "note": note}
    if not d2 or not d4 or d2["mi"] is None or d4["mi"] is None:
        ratio_rows.append(dict(base, statut="NOT RUN (condition absente de la campagne filmée)"))
        return
    r = (d2["mi"] / 4.0) / (d4["mi"] / 16.0)
    r3 = step in ("A-d3", "A-m3")
    if not k12:
        vk, vp = "hors K12 (classes d'un mélange, pas un binaire 2 px)", "hors P4"
    elif not r3:
        vk, vp = "hors K12 (pas R3)", "hors P4 (pas R3)"
    else:
        vk = "RÉFUTE D0" if r < 0.8 else "ne réfute pas"
        vp = "dans" if 0.91 <= r <= 1.55 else ("HORS (au-dessus)" if r > 1.55 else "HORS (au-dessous)")
    g2, g4 = GMI.get((step, lab2, cls2)), GMI.get((step, lab4, cls4))
    rg = (g2 / 4.0) / (g4 / 16.0) if (g2 is not None and g4) else None
    ratio_rows.append(dict(
        base, I_2px_bit_par_cellule=f(d2["mi"]), I_4px_bit_par_cellule=f(d4["mi"]),
        I_2px_bit_par_px2=f(d2["mi"] / 4.0), I_4px_bit_par_px2=f(d4["mi"] / 16.0),
        rapport_surface_2px_sur_4px=f(r, 3),
        # débits d'information de la zone entière : comparables par unité de surface pour deux
        # conditions pures seulement (une classe d'un mélange n'occupe qu'une part de la zone)
        rapport_debits_information=(f(d2["info"] / d4["info"], 3)
                                    if (k12 and d2.get("info") and d4.get("info")) else ""),
        GMI_2px=f(g2), GMI_4px=f(g4), rapport_surface_GMI=f(rg, 3),
        **{"K12a_seuil_0.8": vk, "P4_fourchette_0.91_1.55": vp}, statut="MESURE (prise à la main)"))


ratio_row("A-d3", "bin-c2", "bin-c4", note="binaires purs, R3 (1920×1080 à 30 i/s)")
ratio_row("A-d3", "bin-c2-rs", "bin-c4-rs", note="binaires purs, variante RS (autres états), R3")
ratio_row("A-m3", "bin-c2-rs", "bin-c4-rs", note="la campagne multirécepteurs n'a pas de binaire 2 px")
for lab in ("mix248-prop-rs", "mix248-equi-rs", "mix248-prop-b-rs", "mix1248-prop-rs"):
    ratio_row("A-m3", lab, lab, "2px", "4px", note="classes d'un mélange (voisinage mixte) : lecture secondaire",
              k12=False)
ratio_row("A-d3", "mix248-prop", "mix248-prop", "2px", "4px", note="classes d'un mélange : lecture secondaire",
          k12=False)
ratio_row("A-d6", "bin-c2", "bin-c4", note="1280×720 à 30 i/s : information, hors K12 (a)")
ratio_row("A-d6", "bin-c2-rs", "bin-c4-rs", note="1280×720 à 30 i/s : information, hors K12 (a)")
kcols = ["etape", "echelle_mediane", "condition_2px", "condition_4px", "I_2px_bit_par_cellule", "I_4px_bit_par_cellule",
         "I_2px_bit_par_px2", "I_4px_bit_par_px2", "rapport_surface_2px_sur_4px", "rapport_debits_information",
         "GMI_2px", "GMI_4px", "rapport_surface_GMI", "K12a_seuil_0.8", "P4_fourchette_0.91_1.55", "statut", "note"]
wr("k12_surface.csv", ratio_rows, kcols)

# ------------------------------------------------------------------ résumé texte
L = ["Séance C0, lot labo : nombres clés (régénérés par tableau_labo.py)",
     "Téléphone TENU À LA MAIN pendant toute la séance : chaque rafale est une prise à la main distincte.", ""]
L.append("Échelles (pixels capteur par pixel d'écran, images verrouillées ; MESURE) :")
for e in ech:
    L.append(f"  {e['etape']} {e['capture']} : médiane {e['echelle_mediane']} (min {e['echelle_min']}, max "
             f"{e['echelle_max']} ; début {e['echelle_30_premieres']}, fin {e['echelle_30_dernieres']}, dérive "
             f"{e['derive_dans_la_rafale_pc']} %) ; × facteur {e['echelle_x_facteur_equivalent_4K']} ; mise au point "
             f"{e['mise_au_point_dpt']} dpt")
L.append(f"  corrélation mise au point / échelle × facteur (CALCUL) : 6 rafales r = {CORR6:.3f} "
         f"(pente {PENTE6:.3f} par dioptrie) ; 5 rafales réduites r = {CORR5:.3f} (pente {PENTE5:.3f})")
L.append("  M3 (champ de vue par mode) : NON CONCLU (distance différente à chaque rafale).")
L.append("")
L.append("Contrôle d'identité du rejeu (÷1, σ 0, A-m1) contre l'analyse de séance : "
         + (f"{len(ident)} classes, écart max de I {max(ident):.2e} bit" if ident else "NOT RUN"))
L.append("")
L.append("Rejeu réduit contre capture directe (REJEU NON VALIDÉ ; I = information à décision dure ; "
         "lecture adaptée de K2 : I ± 10 %, blocs RS ± 2 points, classement passe / échoue identique) :")
for s in summ:
    head = (f"  {s['source']} ÷{s['facteur']} ({s['facteur_type']}, σ {s['sigma_px']}, tons {s['tons']}) → "
            f"{s['cible']}")
    if s["statut"].startswith("NOT RUN"):
        L.append(head + " : " + s["statut"])
        continue
    L.append(head + f" : échelles source {s['echelle_source']} / rejeu {s['echelle_rejeu']} / direct "
             f"{s['echelle_cible_directe']} ({s['ecart_echelle_rejeu_sur_cible_pc']} %) ; "
             f"{s['classes_comparees_I_ge_0.05']} classes, écart relatif médian {s['ecart_relatif_median']}, "
             f"|écart| max {s['ecart_absolu_max']}, part à ±10 % {s['part_dans_10pc']} ; classement RS identique "
             f"{s['conditions_classement_RS_identique']} ; blocs max {s['ecart_points_blocs_max']} points → "
             f"{s['lecture_K2_labo']}")
L.append("")
L.append("Répétabilité entre deux captures DIRECTES du même mode (MESURE, deux prises à la main ; classes à I ≥ 0,05) :")
for (a_, b_), (e, dp, ag, nc) in REPAE.items():
    L.append(f"  {a_} ({ECH[a_]:.4f}) / {b_} ({ECH[b_]:.4f}) : {len(e)} classes, |écart relatif| médian "
             f"{statistics.median(e):.4f}, max {max(e):.4f}, part à ±10 % {sum(x <= TOL for x in e) / len(e):.3f} ; "
             f"blocs RS : {nc} conditions, écart max {max(dp):.2f} points, classement identique {ag}/{nc}")
L.append("")
L.append("K12 (a) / P4 (MESURE) :")
for k in ratio_rows:
    L.append(f"  {k['etape']} {k['condition_2px']} / {k['condition_4px']} : "
             + (k["statut"] if k["statut"].startswith("NOT RUN") else
                f"I {k['I_2px_bit_par_cellule']} / {k['I_4px_bit_par_cellule']} bit, rapport surface "
                f"{k['rapport_surface_2px_sur_4px']} (débits d'information {k['rapport_debits_information']} ; "
                f"GMI {k['rapport_surface_GMI'] or 'NOT RUN'}) ; K12 (a) : {k['K12a_seuil_0.8']} ; "
                f"P4 : {k['P4_fourchette_0.91_1.55']}"))
L.append("")
L.append("Haar contre la meilleure émission non Haar, par rafale (MESURE) :")
for h in hc:
    L.append(f"  {h['etape']} {h['critere']} : Haar {h['meilleure_haar']} {h['kio_s_haar']} Kio/s ; non Haar "
             f"{h['meilleure_non_haar']} {h['kio_s_non_haar']} Kio/s ; rapport {h['rapport_haar_sur_non_haar']}")
with open(os.path.join(OUT, "resume_labo.txt"), "w", encoding="utf-8", newline="\n") as fh:
    fh.write("\n".join(L) + "\n")
print("\n".join(L))
