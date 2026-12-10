#!/usr/bin/env python3
"""Admission TYPE PAR TYPE (décision du propriétaire du 2026-12-07, REC-G-03), appliquée mécaniquement à une
prise : clauses (a), (b), (c) de D-k2, recevabilité de la clause (a) par type (points 1 à 4 de
docs/reports/G_enquete_coset.md § 10, sans clause transitoire). Figée avec le registre de la séance H (SHA-256).

Usage :
  python -I -B -X utf8 lab/tools/seanceH/admission_par_type.py PRISE [PRISE…] [--plateforme-verdict oui|non]
         [--information] [--json SORTIE]
    PRISE : dossier contenant ff1run_eq/verdict.json, ff1run_eq/types_rejeu.csv et dec_eq/types.csv (ou
    dec_eq/rapport/types.csv). --plateforme-verdict : le rejeu a-t-il été fait par le binaire figé, sur la
    plateforme du verdict (point 3, attesté par la conduite) ? --information : ajoute une lecture qui ignore les
    seuls champs absents d'un outil antérieur au correctif (states_disagree_chain, écarts par type) ; elle
    n'admet rien, elle dit ce que la règle aurait jugé sans ces champs.

Règle (registre_H_projet.json → volet_B.admission_type_par_type) : T est ADMIS si (a), (b) et (c) sont tenues.
(a) R / GMI ≤ 0,80, GMI = gmi_cellules_codees_bits de ff1run_eq/types_rejeu.csv, RECEVABLE pour T si :
  1. verdict.json : egaliseur = oui ; fast_decode.neighbor_eq vrai ; identical = compared > 0 ; rapport finit par
     dec_eq/rapport ; agreement.real_block_diff = calib_diff = product_wrong_payload = states_disagree_chain = 0 ;
     exit_code ∈ {0, 6, 7, 8} ;
  2. T a au moins 1 état évalué et au moins 10⁶ cellules codées (cellules_codees_gmi) ;
  3. rejeu par le binaire figé, sur la plateforme du verdict ;
  4. écart du rejeu en coset NUL pour T (verdict.json → types[] : product_only_blocks = coset_only_blocks =
     states_disagree_coset_only = 0).
(b) pertes ≤ 10 % sur toute la capture (pertes_pct de dec_eq/types.csv).
(c) borne haute de Clopper-Pearson à 95 % de perdus_4_marqueurs / blocs_4_marqueurs ≤ 2 %, sur au moins 300 blocs.
Aucune mesure ici ; aucun effet sur le verdict de la séance G.
"""
import argparse
import csv
import json
import math
import os
import sys

RENDEMENTS = {0: 1 / 3, 1: 1 / 2, 2: 4 / 7, 3: 2 / 3}      # ADR 0012 (comme tools/ff1h_croise_bilan.py)
SEUIL_A, SEUIL_B, SEUIL_C, MIN_C, MIN_CELLULES = 0.80, 10.0, 0.02, 300, 10 ** 6
CODES = (0, 6, 7, 8)


def cp_haute(k, n, conf=0.95):
    if n <= 0:
        return float("nan")
    if k >= n:
        return 1.0

    def cdf(p):
        lp, lq = math.log(p), math.log1p(-p)
        lc, t = 0.0, []
        for i in range(k + 1):
            if i > 0:
                lc += math.log(n - i + 1) - math.log(i)
            t.append(lc + i * lp + (n - i) * lq)
        m = max(t)
        return math.exp(m) * sum(math.exp(x - m) for x in t)

    lo, hi = 1e-12, 1.0 - 1e-12
    for _ in range(80):
        mid = (lo + hi) / 2
        if cdf(mid) > 1 - conf:
            lo = mid
        else:
            hi = mid
    return hi


def lire_csv(p):
    with open(p, encoding="utf-8", newline="") as f:
        return {r["type"]: r for r in csv.DictReader(f)}


def point1(v, information):
    a, fd = v.get("agreement") or {}, v.get("fast_decode") or {}
    manques = []
    if v.get("egaliseur") != "oui":
        manques.append("egaliseur ≠ oui")
    if fd.get("neighbor_eq") is not True:
        manques.append("fast_decode.neighbor_eq")
    if not (fd.get("compared") or 0) > 0 or fd.get("identical") != fd.get("compared"):
        manques.append(f"identical {fd.get('identical')} ≠ compared {fd.get('compared')}")
    if not str(fd.get("rapport", "")).replace("\\", "/").endswith("dec_eq/rapport"):
        manques.append("rapport ≠ …/dec_eq/rapport")
    for k in ("real_block_diff", "calib_diff", "product_wrong_payload"):
        if a.get(k) != 0:
            manques.append(f"{k} = {a.get(k)}")
    if "states_disagree_chain" not in a:
        if not information:
            manques.append("states_disagree_chain absent (outil antérieur au correctif (a))")
    elif a["states_disagree_chain"] != 0:
        manques.append(f"states_disagree_chain = {a['states_disagree_chain']}")
    if v.get("exit_code") not in CODES:
        manques.append(f"exit_code {v.get('exit_code')} ∉ {{0, 6, 7, 8}}")
    return manques


def prise(d, plateforme, information):
    v = json.load(open(os.path.join(d, "ff1run_eq", "verdict.json"), encoding="utf-8"))
    g = lire_csv(os.path.join(d, "ff1run_eq", "types_rejeu.csv"))
    tp = os.path.join(d, "dec_eq", "types.csv")
    if not os.path.isfile(tp):
        tp = os.path.join(d, "dec_eq", "rapport", "types.csv")
    t = lire_csv(tp)
    p1 = point1(v, information)
    ecarts = {x.get("type"): x for x in (v.get("types") or []) if isinstance(x, dict)}
    out = []
    for typ, r in t.items():
        code = int(r["code"])
        gr = g.get(typ) or {}
        rec = []
        if p1:
            rec.append("point 1 : " + "; ".join(p1))
        try:
            ev, cel = int(gr.get("etats_evalues") or 0), int(gr.get("cellules_codees_gmi") or 0)
        except ValueError:
            ev, cel = 0, 0
        if ev < 1 or cel < MIN_CELLULES:
            rec.append(f"point 2 : {ev} état(s) évalué(s), {cel} cellules codées")
        if not plateforme:
            rec.append("point 3 : rejeu hors plateforme du verdict ou non attesté")
        e = ecarts.get(typ)
        if e is None or "product_only_blocks" not in e:
            if not information:
                rec.append("point 4 : écart en coset par type absent (outil antérieur au correctif (b))")
        elif any((e.get(k) or 0) != 0 for k in ("product_only_blocks", "coset_only_blocks", "states_disagree_coset_only")):
            rec.append(f"point 4 : écart en coset produit {e.get('product_only_blocks')}, coset {e.get('coset_only_blocks')}")
        gmi = float(gr["gmi_cellules_codees_bits"]) if gr.get("gmi_cellules_codees_bits") else None
        R = RENDEMENTS.get(code)
        if rec or gmi is None or R is None or gmi <= 0:
            a = "non jugeable (a)"
        else:
            a = "oui" if R / gmi <= SEUIL_A else "non"
        pertes = float(r["pertes_pct"]) if r.get("pertes_pct") not in (None, "") else 100.0
        b = "oui" if pertes <= SEUIL_B else "non"
        b4, l4 = int(r.get("blocs_4_marqueurs") or 0), int(r.get("perdus_4_marqueurs") or 0)
        cp = cp_haute(l4, b4) if b4 else None
        c = "non jugeable" if b4 < MIN_C else ("oui" if cp <= SEUIL_C else "non")
        adm = "oui" if (a, b, c) == ("oui", "oui", "oui") else "non"
        out.append({"type": typ, "R": R, "gmi_egaliseur": gmi, "R_sur_gmi": (R / gmi if gmi else None),
                    "recevabilite_a": rec or ["recevable"], "a": a, "pertes_pct": pertes, "b": b,
                    "blocs_4_marqueurs": b4, "perdus_4_marqueurs": l4, "cp95": cp, "c": c, "admis": adm})
    return {"prise": os.path.basename(os.path.normpath(d)), "exit_code": v.get("exit_code"), "point1": p1 or ["tenu"],
            "types": out}


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    ap = argparse.ArgumentParser(description="Admission type par type (REC-G-03)")
    ap.add_argument("prises", nargs="+")
    ap.add_argument("--plateforme-verdict", choices=("oui", "non"), default="non")
    ap.add_argument("--information", action="store_true")
    ap.add_argument("--json")
    o = ap.parse_args()
    res = []
    for d in o.prises:
        try:
            res.append(prise(d, o.plateforme_verdict == "oui", o.information))
        except (OSError, ValueError, KeyError) as e:
            print(f"{d} : pièces illisibles ({e}) : tous types « non jugeable (a) »")
            continue
    lecture = "INFORMATION (champs du correctif absents ignorés ; n'admet rien)" if o.information else "RÈGLE À LA LETTRE"
    print(f"Admission type par type, {lecture} ; plateforme du verdict : {o.plateforme_verdict}")
    for p in res:
        print(f"{p['prise']} (exit_code {p['exit_code']}) : point 1 : {'; '.join(p['point1'])}")
        for t in p["types"]:
            q = "-" if t["R_sur_gmi"] is None else f"{t['R_sur_gmi']:.3f}"
            cp = "-" if t["cp95"] is None else f"{t['cp95']:.4f}"
            print(f"   {t['type']} : (a) {t['a']} (R/GMI {q}) ; (b) {t['b']} ({t['pertes_pct']:.2f} %) ; (c) {t['c']} "
                  f"({t['perdus_4_marqueurs']} / {t['blocs_4_marqueurs']}, borne {cp}) ; ADMIS {t['admis']}"
                  + ("" if t["recevabilite_a"] == ["recevable"] or p["point1"] != ["tenu"] else f" ; {'; '.join(t['recevabilite_a'])}"))
    if o.json:
        with open(o.json, "w", encoding="utf-8", newline="\n") as f:
            json.dump(res, f, ensure_ascii=False, indent=1)
    return 0


if __name__ == "__main__":
    sys.exit(main())
