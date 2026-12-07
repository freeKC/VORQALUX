"""Tables CSV tirées de releves.json et predictions.json (CALCUL sur MESURE). Usage : tables.py <travail>"""
import csv, json, sys
W = sys.argv[1].rstrip("/")
r = json.load(open(W + "/releves.json", encoding="utf-8"))
p = json.load(open(W + "/predictions.json", encoding="utf-8"))
def wr(name, cols, rows):
    with open(f"{W}/{name}", "w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, lineterminator="\n"); w.writerow(cols); [w.writerow(x) for x in rows]
ess = {}
rows = []
for c in r["cadrages"]:
    ess[c["etape"]] = ess.get(c["etape"], 0) + 1
    rows.append([c["dossier"], c["etape"], ess[c["etape"]], c["capture"], f'{c["fenetre_eq4k"][0]}-{c["fenetre_eq4k"][1]}',
                 c["images"], c["verrouillees"], c["a_4_marqueurs"], c["echelle_eq4k_mediane"], c["echelle_eq4k_min"],
                 c["echelle_eq4k_max"], c["verdict"]])
wr("cadrages.csv", ["dossier", "etape", "essai", "capture", "fenetre_eq4K", "images", "verrouillees", "a_4_marqueurs",
                    "echelle_eq4K_mediane", "echelle_eq4K_min", "echelle_eq4K_max", "verdict"], rows)
rows = []
for k, v in r["prises"].items():
    rows.append([k, v["emission"], v["capture"], v["images"], v["verrouillees"], v["masques"].get("15", 0),
                 v["echelle_capture_mediane"], v["echelle_eq4K_mediane"], v["echelle_eq4K_p5"], v["echelle_eq4K_p95"],
                 v["echelle_eq4K_min"], v["echelle_eq4K_max"], v["echelle_eq4K_debut"], v["echelle_eq4K_fin"],
                 v["derive_pct"], v["rms_px_median"], v["rangees_propres_moy"], v["duree_capteur_s"], v["dropped"],
                 v["pose_ns_med"], v["iso_med"], v["focus_dpt"][0], ess.get(k, 0)])
wr("geometrie_prises.csv", ["prise", "emission", "capture", "images", "verrouillees", "images_4_marqueurs",
   "echelle_capture_mediane", "echelle_eq4K_mediane", "echelle_eq4K_p5", "echelle_eq4K_p95", "echelle_eq4K_min",
   "echelle_eq4K_max", "echelle_eq4K_debut", "echelle_eq4K_fin", "derive_pct_CALCUL", "rms_px_median",
   "rangees_propres_moyenne", "duree_capteur_s", "images_perdues", "pose_ns", "iso", "focus_dpt", "essais_de_cadrage"], rows)
rows = []
for k, v in p["prises"].items():
    m = v["mesure"]
    pr = set(v["predit"]["unique"]["types"]); dk2 = set(m["types_admis_D_k2"]); bc = set(m["types_admis_SIM_b_c"])
    def juge(a):
        if a == pr: return "tenue"
        if pr - a: return "démentie" + (" et dépassée" if a - pr else "")
        return "dépassée"
    rows.append([k, v["recepteur"], v["s_mode_mesuree"], v["echelle_eq4K_mediane"], round(v["cadence_etats_mesuree"], 3),
                 " ".join(v["predit"]["unique"]["types"]) or "aucun", " ".join(v["predit"]["unique"]["natures"]),
                 v["predit"]["unique"]["D_cadence_mesuree"], " ".join(v["predit"]["prudente"]["types"]) or "aucun",
                 " ".join(v["predit"]["sans_egaliseur"]["types"]) or "aucun",
                 " ".join(sorted(dk2)) or "aucun", round(m["D_admis_D_k2"], 2), juge(dk2),
                 " ".join(sorted(bc)) or "aucun", round(m["D_admis_SIM_b_c"], 2), juge(bc),
                 v["D_etoile"]["net_plein_20"], v["D_etoile"]["type"], v["D_etoile"]["nature"]])
wr("predictions_echelle_mesuree.csv", ["prise", "recepteur", "s_mode_mesuree", "echelle_eq4K_mediane", "cadence_etats_mesuree",
   "types_predits", "natures", "D_predit_kio_s", "types_predits_prudente", "types_predits_sans_egaliseur",
   "types_admis_D_k2_MESURE", "D_admis_D_k2_kio_s", "jugement_D_k2", "types_admis_b_c_seules", "D_b_c_kio_s",
   "jugement_b_c_seules", "D_etoile_kio_s_CALCUL", "D_etoile_type", "D_etoile_nature"], rows)
for x in rows: print(x)
