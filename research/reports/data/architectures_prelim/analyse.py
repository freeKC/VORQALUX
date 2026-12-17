#!/usr/bin/env python3
"""Synthèse des sorties de `ff1-labreplay ff1-blocs` (rapport
docs/reports/ARCHITECTURES_mesures_preliminaires.md).

Usage : python -I -X utf8 analyse.py <dossier de travail> <dossier des pièces>

Lit <travail>/<récepteur>/{info_moyenne,info_llr,moyennes_poids,marges,minoritaires,
hist_moyenne,summary}.* pour les récepteurs x1 (capture d'origine, REJEU) et x<f>_s<σ>
(capture réduite, REJEU NON VALIDÉ) et écrit dans <pièces> :
- recepteurs.csv : états, erreur dure et blocs par récepteur ;
- info_moyenne.csv, info_llr.csv, marges.csv, minoritaires.csv, moyennes_poids.csv : tables
  réunies, colonne « recepteur » en tête ;
- hist_2x2.csv : histogrammes de la moyenne des blocs 2 × 2 par poids émis ;
- modele_ideal.csv : test du calcul idéalisé de l'antériorité (§4.2) : information du
  récepteur qui ne lit que la moyenne d'un bloc 2 × 2, pour trois entrées (binaire i.i.d.,
  piste (3) {1,3}, super-blocs {0,4}), MESURÉE (histogrammes) et CALCULÉE par deux modèles
  gaussiens étalonnés sur les mêmes données : (a) modèle idéalisé du §4.2 (moyenne linéaire en
  le compte, bruit unique) ; (b) moyennes et écarts-types mesurés par poids.
Aucune donnée n'est inventée : tout vient des CSV de l'outil, sauf les deux modèles (CALCUL).
"""
import csv
import math
import os
import re
import sys

RECEPTEURS = ["x1", "x1.5_s0", "x2_s0", "x3_s0", "x1.5_s0.8", "x2_s0.8", "x3_s0.8"]


def lire(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f))


def ecrire(path, head, rows):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(head)
        w.writerows(rows)


def binom(n, k):
    return math.comb(n, k)


def mi_gauss(priors, mus, sds):
    """I(X ; M) en bits, M | X = x ~ N(mu_x, sd_x²), intégration numérique."""
    lo = min(m - 8 * s for m, s in zip(mus, sds))
    hi = max(m + 8 * s for m, s in zip(mus, sds))
    n = 20000
    h = (hi - lo) / n
    tot = 0.0
    for i in range(n):
        m = lo + (i + 0.5) * h
        dens = [math.exp(-0.5 * ((m - mu) / s) ** 2) / (s * math.sqrt(2 * math.pi)) for mu, s in zip(mus, sds)]
        pm = sum(p * d for p, d in zip(priors, dens))
        for p, d in zip(priors, dens):
            if d > 0 and pm > 0:
                tot += p * d * math.log2(d / pm) * h
    return tot


def main():
    work, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    rec_rows = []
    tables = {k: ([], None) for k in ["info_moyenne", "info_llr", "marges", "minoritaires", "moyennes_poids"]}
    hist_rows = []
    ideal_rows = []
    for r in RECEPTEURS:
        d = os.path.join(work, r)
        if not os.path.exists(os.path.join(d, "summary.txt")):
            rec_rows.append([r, "", "", "", "", "absent"])
            continue
        s = open(os.path.join(d, "summary.txt"), encoding="utf-8").read()
        ev = re.search(r"états évalués (\d+)", s)
        bad = re.search(r"< 1000 cellules\) (\d+)", s)
        ber = re.search(r"erreur dure moyenne des états évalués ([0-9.]+)", s)
        b2 = re.search(r"blocs 2×2 : (\d+) valides", s)
        rec_rows.append([r, ev.group(1) if ev else "", bad.group(1) if bad else "",
                         ber.group(1) if ber else "", b2.group(1) if b2 else "", "ok"])
        for k in tables:
            rows = lire(os.path.join(d, k + ".csv"))
            lst, head = tables[k]
            if rows:
                head = ["recepteur"] + list(rows[0].keys())
                lst.extend([[r] + list(x.values()) for x in rows])
            tables[k] = (lst, head)
        for x in lire(os.path.join(d, "hist_moyenne.csv")):
            if x["taille"] == "2":
                hist_rows.append([r, x["poids"], x["case"], x["centre"], x["blocs"]])
        # Test du modèle idéalisé (2 × 2).
        mom = {int(x["poids"]): x for x in lire(os.path.join(d, "moyennes_poids.csv")) if x["taille"] == "2"}
        if len(mom) < 5 or any(mom[w]["moyenne"] == "" for w in range(5)):
            continue
        mu = [float(mom[w]["moyenne"]) for w in range(5)]
        sd = [float(mom[w]["ecart_type"]) for w in range(5)]
        pb = [binom(4, w) / 16 for w in range(5)]
        # (a) idéalisé : moyenne linéaire en le compte (régression pondérée), bruit unique.
        mw = sum(p * w for p, w in zip(pb, range(5)))
        mm = sum(p * m for p, m in zip(pb, mu))
        slope = sum(p * (w - mw) * (m - mm) for p, w, m in zip(pb, range(5), mu)) / sum(
            p * (w - mw) ** 2 for p, w in zip(pb, range(5)))
        inter = mm - slope * mw
        # Bruit unique : variance intra-poids moyenne (loi binomiale) + écart à la droite.
        resid = sum(p * (s * s + (m - inter - slope * w) ** 2) for p, s, m, w in zip(pb, sd, mu, range(5)))
        sig = math.sqrt(resid)
        lin = [inter + slope * w for w in range(5)]
        mi = {(x["ensemble"], x["variante"]): x for x in lire(os.path.join(d, "info_moyenne.csv")) if x["taille"] == "2"}
        entrees = [("binaire_iid", "libre", list(range(5)), pb),
                   ("piste3_1_3", "piste3", [1, 3], [0.5, 0.5]),
                   ("super_0_4", "super", [0, 4], [0.5, 0.5])]
        rsb_count = slope / sig  # écart d'un compte / bruit
        for nom, ens, ws, pr in entrees:
            ia = mi_gauss(pr, [lin[w] for w in ws], [sig] * len(ws))
            ib = mi_gauss(pr, [mu[w] for w in ws], [sd[w] for w in ws])
            var_c = sum(p * w * w for p, w in zip(pr, ws)) - sum(p * w for p, w in zip(pr, ws)) ** 2
            faible = var_c * rsb_count ** 2 / 2 / math.log(2)
            mes = mi.get((ens, "global"), {}).get("bits_par_bloc", "")
            mesz = mi.get((ens, "zone8x5"), {}).get("bits_par_bloc", "")
            mesr = mi.get((ens, "anneau_connu"), {}).get("bits_par_bloc", "")
            ideal_rows.append([r, nom, f"{var_c:.3f}", f"{slope:.5f}", f"{sig:.5f}", f"{rsb_count:.4f}",
                               f"{ia:.4f}", f"{ib:.4f}", f"{faible:.4f}", mes, mesz, mesr])
    ecrire(os.path.join(out, "recepteurs.csv"),
           ["recepteur", "etats_evalues", "etats_ecartes_erreur", "erreur_dure", "blocs_2x2", "etat"], rec_rows)
    for k, (lst, head) in tables.items():
        if head:
            ecrire(os.path.join(out, k + ".csv"), head, lst)
    ecrire(os.path.join(out, "hist_2x2.csv"), ["recepteur", "poids", "case", "centre", "blocs"], hist_rows)
    ecrire(os.path.join(out, "modele_ideal.csv"),
           ["recepteur", "entree", "variance_compte", "pente_par_compte", "bruit_unique", "rsb_par_compte",
            "calcul_modele_ideal_bits", "calcul_gauss_mesure_bits", "approx_faible_rsb_bits",
            "mesure_global_bits", "mesure_zone8x5_bits", "mesure_anneau_connu_bits"], ideal_rows)
    partage(out)
    print("écrit dans", out)


def partage(out):
    """CALCUL sur les informations par cellule (2 × 2) : point de la piste (3) {1,3} contre la
    droite de partage de surface entre binaire libre et super-blocs {0,4} (§7.1 de
    ANTERIORITE_multipriorite.md), récepteur fort = x1, à information égale du récepteur faible.
    Estimateurs : `llr_produit` (étalonnage du produit, métrique produit des LLR) et `gauss_mot`
    (modèle gaussien par mot appris sur les états précédents) ; `meilleure` = maximum des deux
    bornes basses par (récepteur, alphabet), et, pour les super-blocs, de I(classe ; moyenne)/4."""
    llr = lire(os.path.join(out, "info_llr.csv"))
    moy = lire(os.path.join(out, "info_moyenne.csv"))

    def val(r, model, ens):
        for x in llr:
            if (x["recepteur"], x["taille"], x["modele"], x["ensemble"], x["sous_ensemble"]) == (
                    r, "2", model, ens, "tous") and x["mot_par_cellule"] != "":
                return float(x["mot_par_cellule"])
        return None

    def best(r, ens):
        v = [val(r, m, ens) for m in ("llr_produit", "gauss_mot")]
        if ens == "super":
            for x in moy:
                if (x["recepteur"], x["taille"], x["ensemble"], x["variante"]) == (r, "2", "super", "global"):
                    v.append(float(x["bits_par_cellule"]))
        v = [x for x in v if x is not None]
        return max(v) if v else None

    rows = []
    for r in RECEPTEURS[1:]:
        for est in ("llr_produit", "gauss_mot", "meilleure"):
            g = (lambda rr, e: best(rr, e)) if est == "meilleure" else (lambda rr, e, m=est: val(rr, m, e))
            lw, pw, sw = g(r, "libre"), g(r, "piste3"), g(r, "super")
            ls_, ps, ss = g("x1", "libre"), g("x1", "piste3"), g("x1", "super")
            if None in (lw, pw, sw, ls_, ps, ss):
                continue
            if sw > lw and lw <= pw <= sw:
                a = (pw - lw) / (sw - lw)
                fort_partage = a * ss + (1 - a) * ls_
                verdict = "piste3 au-dessus" if ps > fort_partage else "partage au-dessus"
                a_s = f"{a:.4f}"
                fp_s = f"{fort_partage:.4f}"
            elif pw < lw:
                a_s, fp_s, verdict = "", f"{ls_:.4f}", "binaire libre domine (faible et fort)"
            else:
                a_s, fp_s, verdict = "", "", "hors droite"
            rows.append([r, est, f"{lw:.4f}", f"{pw:.4f}", f"{sw:.4f}", f"{ls_:.4f}", f"{ps:.4f}",
                         f"{ss:.4f}", a_s, fp_s, verdict])
    ecrire(os.path.join(out, "partage.csv"),
           ["faible", "estimateur", "faible_libre", "faible_piste3", "faible_super", "fort_libre",
            "fort_piste3", "fort_super", "part_super_meme_faible", "fort_partage_meme_faible",
            "verdict"], rows)


if __name__ == "__main__":
    main()
