"""Mise en forme des sorties `vq_fast_bench stages` (JSON) : coût par étage ramené à la seconde.

Usage : python -I -X utf8 resume_stages.py DOSSIER_SORTIES JEU[,JEU...] > stages_parts.csv
Chaque DOSSIER_SORTIES/<jeu>_r<k>/stages_<jeu>.json est une passe. Charge à 30 images/s et
20 états/s (CALCUL sur les moyennes mesurées) : ms de calcul par seconde de flux, part du total.
"""
import json, sys, pathlib, statistics

IMG = [("marqueurs", "marqueurs"), ("bandeaux", "bandeaux"), ("regles", "regles"),
       ("recalage", "recalage"), ("echantillonnage", "echantillonnage"),
       ("egalisation_front", "egalisation"), ("assemblage_divers", "assemblage_et_divers_par_difference")]
FPS, SPS = 30.0, 20.0

def passe(p):
    j = json.loads(p.read_text(encoding="utf-8"))
    out = {}
    for r in j["reglages"]:
        pi, pe = r["par_image_ms"], r["par_etat_ms"]
        cost = {k: FPS * pi[src]["moyenne"] for k, src in IMG}
        eg = pe["egaliseur_voisinage_compris_dans_etalonnage"]["moyenne"]
        cost["etalonnage_llr"] = SPS * (pe["etalonnage"]["moyenne"] - eg)
        cost["egaliseur_voisinage"] = SPS * eg
        cost["pi_inverse"] = SPS * pe["desentrelacement_et_debrouillage"]["moyenne"]
        cost["ldpc"] = SPS * pe["ldpc"]["moyenne"]
        out[r["nom"]] = (cost, r["decodage"], j["parametres"])
    return out

def main():
    root = pathlib.Path(sys.argv[1])
    print("jeu,dimensions,reglage,etage,ms_par_s_moyenne,ms_par_s_min,ms_par_s_max,part_moyenne,"
          "part_min,part_max,passes,blocs_decodes,blocs_affiches,empreinte_decodage")
    for jeu in sys.argv[2].split(","):
        passes = [passe(p) for p in sorted(root.glob(f"{jeu}_r*/stages_{jeu}.json"))]
        if not passes:
            continue
        for nom in passes[0]:
            par = [p[nom][0] for p in passes]
            dec, prm = passes[0][nom][1], passes[0][nom][2]
            dims = f"{prm['largeur']}x{prm['hauteur']}"
            etages = list(par[0]) + ["total"]
            for e in etages:
                v = [sum(c.values()) if e == "total" else c[e] for c in par]
                parts = [x / sum(c.values()) for x, c in zip(v, par)]
                print(f"{jeu},{dims},{nom},{e},{statistics.mean(v):.1f},{min(v):.1f},{max(v):.1f},"
                      f"{statistics.mean(parts):.4f},{min(parts):.4f},{max(parts):.4f},{len(par)},"
                      f"{dec['blocs_decodes']},{dec['blocs_affiches']},{dec['empreinte_decodage'][:16]}")

main()
