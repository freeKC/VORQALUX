"""Calculs du rapport de la séance G (CALCUL sur MESURE) : planchers de D-k7 par récepteur, η et η^menu,
décomposition de P, NET*(E1) et S, fourchette de débit de fichier de G-A, lecture « GMI non recevable
prise telle quelle » (en information, HORS règle). Révision du 2026-12-07 après relecture : NET*(E1) et S
dans trois lectures nommées (borne de Clopper-Pearson par cp_haute du bilan gelé), P prédite à l'échelle
mesurée, fourchette de débit de fichier de G-A des types ADMIS (texte gelé) et des types prédits (en
information), NET D5 par type et par prise. Usage : calculs.py <séance> <travail> <sortie.json>"""
import csv, importlib.util, json, sys
S, W, OUT = sys.argv[1].rstrip("/"), sys.argv[2].rstrip("/"), sys.argv[3]
sys.dont_write_bytecode = True
_spec = importlib.util.spec_from_file_location("bilan_gele", S + "/gel-ec2a81c/bilan/ff1h_croise_bilan.py")
_bilan = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_bilan)
cp_haute = _bilan.cp_haute  # borne haute unilatérale de Clopper-Pearson à 95 %, celle du bilan gelé
EM = {"G-C": "E20261206-223329-GC", "G-A": "E20261206-231249-GA"}
PR = {"G-C": "GC", "G-A": "GA"}
D_MIN, ETA_MIN = 10.67, 0.25
RATE = {0: 6240 / 18720, 1: 8288 / 16576, 2: 10336 / 18088, 3: 12384 / 18576, 4: 12384 / 16512, 5: 14432 / 18040, 6: 16480 / 19776}
pred = json.load(open(W + "/predictions.json", encoding="utf-8"))["prises"]
reg = json.load(open("docs/reports/data/g_seance/registre_G.json", encoding="utf-8"))
out = {}
# NET D5 plein temps PAR ÉTAT/S des codes de 2 px (cellule 2), tiré des bilans (types affichés à E1) :
# il ne dépend que du type et de l'écran ; NET plein à la cadence c = valeur × c.
NET_PAR_ETAT = {}
for E in EM.values():
    r1 = json.load(open(f"{S}/analyse/{E}/bilan.json", encoding="utf-8"))["recepteurs"][0]
    for t in r1["types"]:
        if t["cellule"] == 2:
            NET_PAR_ETAT.setdefault(t["code"], []).append(t["net_plein_kio_s"] / r1["etats_par_s"])
for k, v in NET_PAR_ETAT.items():
    assert max(v) - min(v) < 1e-9, (k, v)
    NET_PAR_ETAT[k] = v[0]
for prog, E in EM.items():
    b = json.load(open(f"{S}/analyse/{E}/bilan.json", encoding="utf-8"))
    o = out[prog] = {"recepteurs": {}, "plages_bilan": b["plages"]["0"]}
    rec = b["recepteurs"]
    for r in rec:
        p = pred[f"{PR[prog]}-{r['nom']}"]
        dstar = p["D_etoile"]["net_plein_20"]
        x = {"rang": r["rang"], "statut": r["statut"], "sha_ok": r["sha_ok"],
             "D_admis_D_k2": round(r["D_admis_D_k2"], 2), "eta_D_k2": round(r["eta_admis_D_k2"], 3),
             "D_b_c": round(r["D_admis"], 2), "eta_b_c": round(r["eta_admis"], 3),
             "D_etoile_CALCUL": dstar, "D_etoile_type": p["D_etoile"]["type"],
             "eta_menu_D_k2": round(r["D_admis_D_k2"] / dstar, 3) if dstar else None,
             "eta_menu_b_c": round(r["D_admis"] / dstar, 3) if dstar else None,
             "planchers_D_k2": {"iii_D": r["D_admis_D_k2"] >= D_MIN, "iv_eta": r["eta_admis_D_k2"] >= ETA_MIN},
             "compte": r["comptes_D_k7"],
             "net_d5_par_type_kio_s": {t["type"]: round(t["net_d5_kio_s"], 2) for t in r["types"]},
             "cadence_etats_mesuree": r["etats_par_s"]}
        # lecture HORS RÈGLE : clause (a) jugée avec la GMI du rejeu non recevable, prise telle quelle
        if not r["gmi_egaliseur_recevable"]:
            g = r["gmi_ff1run_egaliseur"]
            adm, d = [], 0.0
            for t in r["types"]:
                ra = t["R"] / g[t["type"]]
                ok = ra <= 0.80 and t["admis_simulation"] == "oui"
                adm.append({"type": t["type"], "R_sur_GMI_non_recevable": round(ra, 3), "b_c": t["admis_simulation"], "admis_lecture_hors_regle": ok})
                if ok:
                    d += t["net_d5_kio_s"]
            x["lecture_GMI_non_recevable"] = {"types": adm, "D": round(d, 2)}
        o["recepteurs"][r["nom"]] = x
    # décomposition de P (variante du verdict et variante b, c)
    E1 = o["recepteurs"]["E1"]
    for var, key in (("types admis D-k2, clause (a) avec égaliseur", "D_k2"), ("types admis SIMULATION", "b_c")):
        pl = b["plages"]["0"][var]
        if pl and pl.get("r_min"):
            rm = o["recepteurs"][pl["r_min"]]
            a = E1["D_etoile_CALCUL"] / rm["D_etoile_CALCUL"]
            e = E1[f"eta_menu_{key}"] / rm[f"eta_menu_{key}"]
            o.setdefault("decomposition_P", {})[var] = {"P": round(pl["P"], 3), "r_min": pl["r_min"],
                "D_etoile_E1_sur_D_etoile_rmin": round(a, 4), "eta_menu_E1_sur_eta_menu_rmin": round(e, 4), "produit": round(a * e, 3)}
    # NET*(E1) et S : rejeu --codes tous (sans égaliseur, commande du registre) et GMI avec égaliseur du verdict
    net_dir = f"{W}/net/{PR[prog]}-E1"
    blocs = [x for x in csv.DictReader(open(net_dir + "/blocks.csv", encoding="utf-8")) if x["type"].startswith("c2:") and x["type"][3:].isdigit()]
    tr = {x["type"]: x for x in csv.DictReader(open(net_dir + "/types_rejeu.csv", encoding="utf-8"))}
    geq = rec[0]["gmi_ff1run_egaliseur"]
    g2 = [v for k, v in geq.items() if k.startswith("c2:")]
    gmin = min(g2)
    gsans = float(next(iter(csv.DictReader(open(net_dir + "/gmi.csv", encoding="utf-8"))))["gmi_bits"])
    codes = []
    for x in blocs:
        k = int(x["type"][3:])
        codes.append({"code": k, "R": round(RATE[k], 4), "blocs": int(x["blocks_evaluated"]), "corrects": int(x["blocks_ok"]),
                      "pertes_coset_sans_egaliseur_pct": round(100 * float(x["bler"]), 3),
                      "R_sur_GMI_egaliseur_min_2px": round(RATE[k] / gmin, 3), "a_avec_egaliseur": RATE[k] <= 0.80 * gmin,
                      "R_sur_GMI_sans_egaliseur": round(RATE[k] / gsans, 3), "a_sans_egaliseur": RATE[k] <= 0.80 * gsans})
    # Clauses (b) et (c) sur les pertes du rejeu en coset (toutes les images de E1 voient les 4 marqueurs :
    # tous les blocs sont « 4 marqueurs », releves.json) ; (c) : au moins 300 blocs et borne ≤ 0,02.
    cad = rec[0]["etats_par_s"]
    affiches = {t["code"]: t for t in rec[0]["types"] if t["cellule"] == 2}
    assert rec[0]["images_verrouillees"] == rec[0]["images"]
    for c in codes:
        perdus = c["blocs"] - c["corrects"]
        c["perdus_coset"] = perdus
        c["cp95_haute_coset"] = round(cp_haute(perdus, c["blocs"]), 5)
        c["b_coset"] = 100 * perdus / c["blocs"] <= 10
        c["c_coset"] = c["blocs"] >= 300 and cp_haute(perdus, c["blocs"]) <= 0.02
        t = affiches.get(c["code"])
        if t:  # code affiché : pertes du décodage du verdict (fast-decode --neighbor-eq)
            c["affiche_type"] = t["type"]
            c["pertes_verdict_pct"] = t["pertes_pct"]
            c["cp95_haute_verdict"] = round(t["cp95_haute"], 5)
            c["b_verdict"], c["c_verdict"] = t["pertes_pct"] <= 10, t["blocs_4_marqueurs"] >= 300 and t["cp95_haute"] <= 0.02
        c["NET_plein_kio_s_cadence_mesuree"] = round(NET_PAR_ETAT[c["code"]] * cad, 2) if c["code"] in NET_PAR_ETAT else None
    lectures = {
        "retenue": ("clause (a) avec la GMI avec égaliseur de la chaîne du verdict (D1) ; (b), (c) : pertes du décodage du "
                    "verdict pour un code affiché, du rejeu en coset sinon",
                    lambda c: c["a_avec_egaliseur"] and (c["b_verdict"] and c["c_verdict"] if "b_verdict" in c else c["b_coset"] and c["c_coset"])),
        "pertes_rejeu_coset": ("clause (a) avec la GMI avec égaliseur (D1) ; (b), (c) : pertes du rejeu en coset de la commande du "
                               "registre (D-k7 : NET*(E1) « lu sur la même prise E1 par le rejeu en coset »)",
                               lambda c: c["a_avec_egaliseur"] and c["b_coset"] and c["c_coset"]),
        "rejeu_sans_egaliseur": ("clause (a) avec la GMI du rejeu --codes tous (commande du registre, sans égaliseur) ; (b), (c) : "
                                 "pertes du même rejeu en coset", lambda c: c["a_sans_egaliseur"] and c["b_coset"] and c["c_coset"]),
    }
    d1 = rec[0]["D_admis_D_k2"]
    lec = {}
    for nom, (texte, ok) in lectures.items():
        best = max((c for c in codes if ok(c)), key=lambda c: c["R"])
        ns = best["NET_plein_kio_s_cadence_mesuree"]
        lec[nom] = {"definition": texte, "meilleur_code_2px_admis": best["code"], "NET_etoile_kio_s_cadence_mesuree": ns,
                    "S_pct": round(100 * (1 - d1 / ns), 2) if ns else None}
    o["net_etoile"] = {"gmi_egaliseur_2px_par_type": {k: v for k, v in geq.items() if k.startswith("c2:")},
        "gmi_sans_egaliseur_2px_rejeu_tous": gsans, "cadence_etats_mesuree_E1": cad,
        "NET_plein_par_etat_s_kio": {str(k): v for k, v in sorted(NET_PAR_ETAT.items())}, "codes": codes,
        "lectures": lec, "D_E1": round(d1, 2), "note_D_E1": "D(E1) de la variante du verdict dans les trois lectures",
        "meilleur_code_2px_admis": lec["retenue"]["meilleur_code_2px_admis"],
        "NET_etoile_kio_s_cadence_mesuree": lec["retenue"]["NET_etoile_kio_s_cadence_mesuree"],
        "S_pct": lec["retenue"]["S_pct"],
        "S_registre_pct": reg["programmes"][prog]["predictions_0_95"]["S_pct"]}
    # P prédite à l'échelle MESURÉE (fonction figée, règle unique) : r_min = récepteur qui compte au rang le plus
    # faible, E1 exclu ; à rang égal, le plus grand D(r) (règle du bilan gelé, r_min_de).
    rp = {r["nom"]: {"rang": r["rang"]} for r in rec}  # rangs du bilan (E5p = E5')
    dp = {r["nom"]: pred[f"{PR[prog]}-{r['nom']}"]["predit"]["unique"]["D_cadence_mesuree"] for r in rec}
    eta_p = {}
    for r in rec:
        types = pred[f"{PR[prog]}-{r['nom']}"]["predit"]["unique"]["types"]
        plein = {t["type"]: t["net_plein_kio_s"] for t in r["types"]}
        eta_p[r["nom"]] = round(dp[r["nom"]] / max(plein[t] for t in types), 3) if types else 0.0
    rangs = sorted({rp[n]["rang"] for n in dp})
    compte = []
    for rg in rangs:  # contiguïté par rang
        noms = [n for n in dp if rp[n]["rang"] == rg]
        ok = [n for n in noms if dp[n] >= D_MIN and eta_p[n] >= ETA_MIN]
        if not ok:
            break
        compte += ok
    rgmax = max(rp[n]["rang"] for n in compte)
    cand = [n for n in compte if rp[n]["rang"] == rgmax and rgmax > 1]
    rmin = max(cand, key=lambda n: dp[n]) if cand else None
    o["P_predite_echelle_mesuree"] = {
        "D_predit_cadence_mesuree": dp, "eta_predit": eta_p, "comptent": compte,
        "r_min": rmin, "P": round(dp["E1"] / dp[rmin], 3) if rmin else None,
        "P_autres_meme_rang": {n: round(dp["E1"] / dp[n], 3) for n in cand if n != rmin},
        "P_registre_0_95": reg["programmes"][prog]["predictions_0_95"]["P"]}
    if prog == "G-A":
        f = {}
        for r in rec:
            p = pred[f"GA-{r['nom']}"]
            lo = p["predit"]["unique"]["D_cadence_mesuree"]
            la = r["D_admis_D_k2"]  # texte gelé : « des types ADMIS »
            v = round(r["debit_fichier_kio_s"], 1)
            jug = lambda a, b: "tenue" if a <= v <= b else ("dépassée (au-dessus)" if v > b else "démentie (au-dessous)")
            f[r["nom"]] = {"regle_gelee": reg["critere_G_complements"]["debit_fichier_G_A"]["regle"],
                           "types_admis_D_k2": [t["type"] for t in r["types"] if t["admis_D_k2"] == "oui"],
                           "fourchette_types_admis_kio_s": [round(la, 1), round(la * 1.10, 1)],
                           "jugement_types_admis": jug(la, la * 1.10),
                           "types_predits": p["predit"]["unique"]["types"], "fourchette_types_predits_kio_s_information": [round(lo, 1), round(lo * 1.10, 1)],
                           "jugement_types_predits_information": jug(lo, lo * 1.10),
                           "fourchette_registre_0_95": reg["critere_G_complements"]["debit_fichier_G_A"]["fourchette_kio_s_0_95"].get(r["nom"]),
                           "debit_fichier_MESURE": v, "secondes": round(r["secondes_jusqu_au_fichier"], 2)}
        o["debit_fichier_G_A"] = f
json.dump(out, open(OUT, "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=1)
print(json.dumps({k: {kk: v[kk] for kk in v if kk not in ("plages_bilan",)} for k, v in out.items()}, ensure_ascii=False, indent=1))
