"""Fonction de prédiction FIGÉE (apres_c0_registre.py, SHA-256 du registre) appliquée à l'échelle médiane
mesurée de chaque prise. Exécute le source figé sans l'importer (aucun __pycache__), sortie du script jetée.

Usage : python -I -B -X utf8 predictions.py <dépôt> <séance> <releves.json> <sortie.json>
s_mode mesurée = échelle médiane de capture de la prise (pixels de capteur par pixel d'écran) ; D(r) prédit
= sortie de `recepteur` (20 états/s) × cadence d'états mesurée / 20 (registre_G.json → regle_prediction)."""
import contextlib, hashlib, io, json, sys
REPO = sys.argv[1].rstrip("/")
F = REPO + "/docs/reports/data/architectures_plan/apres_c0_registre.py"
src = open(F, "rb").read()
SHA = hashlib.sha256(src).hexdigest()
reg = json.load(open(REPO + "/docs/reports/data/g_seance/registre_G.json", encoding="utf-8"))
assert SHA == reg["regle_prediction"]["sha256"], SHA
g = {"__file__": F, "__name__": "apres_c0_registre_fige"}
old = sys.stdout
class Null(io.StringIO):
    def reconfigure(self, **k): pass
sys.stdout = Null()
try:
    exec(compile(src, F, "exec"), g)
finally:
    sys.stdout = old
rel = json.load(open(sys.argv[3], encoding="utf-8"))
A = sys.argv[2].rstrip("/") + "/analyse"
bil = {"GC": json.load(open(A + "/E20261206-223329-GC/bilan.json", encoding="utf-8")),
       "GA": json.load(open(A + "/E20261206-231249-GA/bilan.json", encoding="utf-8"))}
PROG = {"GC": "c2:3x4,c2:2x3,c4:3x4,c8:0x5", "GA": "c2:3x10,c2:0x6"}
NOM = {"E5p": "E5'"}
out = {"fonction": F.replace(REPO + "/", ""), "sha256": SHA, "prises": {}}
for pr, v in rel["prises"].items():
    em, rx = pr[:2], pr[3:]
    e = NOM.get(rx, rx)
    sm = v["echelle_capture_mediane"]
    prog = g["analyse"](PROG[em])
    b = next(r for r in bil[em]["recepteurs"] if r["nom"] == rx)
    cad = b["etats_par_s"]
    res = {}
    for nom, cfg, regle in (("unique", "egaliseur", "unique"), ("prudente", "egaliseur", "prudente"),
                            ("sans_egaliseur", "produit", "unique")):
        lus, nats, d = g["recepteur"](prog, e, sm, cfg, regle)
        res[nom] = {"types": [f"c{c}:{k}" for c, k, _ in lus], "natures": nats,
                    "D_plein_20": round(d, 2), "D_cadence_mesuree": round(d * cad / 20, 2)}
    det = []
    for c, k, n in prog:
        I, nat = g["info"](c, sm * c)
        det.append({"type": f"c{c}:{k}", "x_px_mode": round(sm * c, 3), "I": round(I, 4), "nature": nat,
                    "R": round(g["CODES"][k][2], 4), "admis_predit": g["CODES"][k][2] <= g["SEUIL_R"] * I + 1e-12})
    best = g["menu_best"](e, sm)
    out["prises"][pr] = {"recepteur": e, "s_mode_mesuree": sm, "echelle_eq4K_mediane": v["echelle_eq4K_mediane"],
        "cadence_etats_mesuree": cad, "marqueurs_px": round(6 * 20 * sm, 1), "predit": res, "detail": det,
        "D_etoile": {"net_plein_20": round(best[0], 1), "type": (f"c{best[1][0]}:{best[1][1]}" if best[1] else None), "nature": best[2]},
        "mesure": {"statut": b["statut"], "types_admis_D_k2": b["types_admis_D_k2"], "D_admis_D_k2": b["D_admis_D_k2"],
                   "types_admis_SIM_b_c": b["types_admis"], "D_admis_SIM_b_c": b["D_admis"], "types_lus": b["types_lus"],
                   "D_lu": b["D_lu"], "eta_admis_D_k2": b["eta_admis_D_k2"], "eta_admis_SIM": b["eta_admis"]}}
json.dump(out, open(sys.argv[4], "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=1)
for pr, v in out["prises"].items():
    print(pr, v["recepteur"], "s", v["s_mode_mesuree"], "cad", round(v["cadence_etats_mesuree"], 3), "| prédit", v["predit"]["unique"]["types"], v["predit"]["unique"]["D_cadence_mesuree"], v["predit"]["unique"]["natures"],
          "| prudente", v["predit"]["prudente"]["types"], "| sans eq", v["predit"]["sans_egaliseur"]["types"], "| D*", v["D_etoile"],
          "| mesuré D-k2", v["mesure"]["types_admis_D_k2"], round(v["mesure"]["D_admis_D_k2"], 1), "| (b,c)", v["mesure"]["types_admis_SIM_b_c"], round(v["mesure"]["D_admis_SIM_b_c"], 1))
    for d in v["detail"]: print("    ", d)
