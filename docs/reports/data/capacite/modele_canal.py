"""Budget de capacité, partie « cellule » (CALCUL sur des mesures REJEU) : modèle de canal mesuré
sur F-r3 par `ff1-labreplay ff1-cap`, capacité par cellule pour une entrée à M niveaux (M = 2, 4,
8), vérification du modèle sur la GMI binaire mesurée de la même rafale (aucun paramètre ajusté
sur elle ; pas un jeu de validation indépendant), confrontation aux niveaux intermédiaires réels
de la séance 1 (A-d1, PAM4 et PAM8 à 4 px, PAM4 à 2 px), transposition indicative à PAM4 à 2 px.

Usage :
  python -I -X utf8 modele_canal.py <sortie ff1-cap> <dossier ff1_bord_gauche/F-r3> <dossier capacite>
Écrit dans <dossier capacite> : modele_zones.csv, capacite_m.csv, confrontation_lab.csv,
pam4_2px.csv, modele_canal.txt (LF). Aucune mesure nouvelle : uniquement des calculs sur les
pièces (dont validation_croisee.csv et paires_controle.csv de ff1-cap, REJEU).

Rapport signal sur bruit : 20·log10(contraste / σ), en dB d'AMPLITUDE (contraste crête à crête
noir-blanc). Le rapport de puissances usuel d'une entrée binaire, (contraste / 2)² / σ², vaut
6,02 dB de moins.

Hypothèses du CALCUL (écrites aussi dans modele_canal.txt) :
  H-a  niveaux reçus d'une cellule isolée régulièrement espacés entre le noir et le blanc
       (pré-distorsion de la courbe de tons à l'émission supposée possible) ;
  H-b  bruit gaussien ; variance temporelle linéaire en niveau (ajustée sur les paires
       d'images), part fixe interpolée linéairement entre le noir et le blanc ;
  H-c  diaphonie linéaire (noyau moyen des deux régressions par niveau) ; la différence des
       coefficients entre b = 0 et b = 1 (non-linéarité) est comptée comme bruit dans le
       scénario « égaliseur linéaire » (scénario « lineaire_sans_nl » : terme annulé) ;
  H-d  symboles indépendants et équiprobables ;
  H-e  scénarios « _cellule » : la baisse de variance obtenue en validation croisée par un
       décalage par cellule et par bit (mesurée par rapport à la table des motifs, REJEU
       validation_croisee.csv) est retirée de la part fixe ; pour « lineaire_cellule », la même
       baisse absolue est supposée valoir après le modèle linéaire (non mesuré).
"""

import cmath
import csv
import math
import sys
from pathlib import Path


FEAT = ["gauche", "droite", "haut", "bas", "diagonales", "distance2"]
# Nombre de cellules derrière chaque coefficient (diagonales et distance 2 : somme de 4).
MULT = {"gauche": 1, "droite": 1, "haut": 1, "bas": 1, "diagonales": 4, "distance2": 4}


def lire(p):
    with open(p, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def ecrire(p, rows, champs=None):
    champs = champs or list(rows[0].keys())
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=champs, lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: (f"{v:.6g}" if isinstance(v, float) else v) for k, v in r.items()})


def fl(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return float("nan")


def moyenne(v, w):
    """Moyenne pondérée."""
    return sum(a * b for a, b in zip(v, w)) / sum(w)


def interp(x, xs, ys):
    """Interpolation linéaire (bornée aux extrémités)."""
    if x <= xs[0]:
        return ys[0]
    for i in range(1, len(xs)):
        if x <= xs[i]:
            t = (x - xs[i - 1]) / (xs[i] - xs[i - 1])
            return ys[i - 1] + t * (ys[i] - ys[i - 1])
    return ys[-1]


def droite(xs, ys, ws):
    """Moindres carrés pondérés y = a + b·x : (a, b)."""
    sw = sum(ws)
    mx = sum(w * x for w, x in zip(ws, xs)) / sw
    my = sum(w * y for w, y in zip(ws, ys)) / sw
    sxx = sum(w * (x - mx) ** 2 for w, x in zip(ws, xs))
    sxy = sum(w * (x - mx) * (y - my) for w, x, y in zip(ws, xs, ys))
    b = sxy / sxx
    return my - b * mx, b


# ------------------------------------------------------------------ information mutuelle

def mi_gauss(moy, sig):
    """Information mutuelle (bits) d'une entrée équiprobable sur les niveaux `moy`, bruit
    gaussien d'écart-type `sig` par niveau (intégration numérique sur une grille, pas σmin/8)."""
    moy = [float(x) for x in moy]
    sig = [max(float(x), 1e-6) for x in sig]
    m = len(moy)
    lo = min(a - 9 * b for a, b in zip(moy, sig))
    hi = max(a + 9 * b for a, b in zip(moy, sig))
    dy = min(sig) / 8.0
    n = int((hi - lo) / dy) + 1
    k = [1.0 / (b * math.sqrt(2 * math.pi)) for b in sig]
    tot = 0.0
    for j in range(n):
        y = lo + j * dy
        p = [k[i] * math.exp(-0.5 * ((y - moy[i]) / sig[i]) ** 2) for i in range(m)]
        py = sum(p) / m
        if py <= 0.0:
            continue
        for pi in p:
            if pi > 1e-300:
                tot += pi * math.log2(pi / py)
    return tot * dy / m


def var_m(m):
    """Variance d'un symbole M-aire équiprobable sur des niveaux régulièrement espacés de 0 à 1."""
    return 0.25 if m == 2 else (m + 1) / (12.0 * (m - 1))


def mmse_snr(h, var_x, var_w, ng=96):
    """SNR (non biaisé) d'un égaliseur linéaire MMSE 2D de longueur infinie, canal de noyau `h`
    (dict des coefficients en codes ; 'centre' = contraste d'une cellule) et bruit blanc var_w."""
    tot = 0.0
    for i in range(ng):
        wx = -math.pi + 2 * math.pi * i / ng
        for j in range(ng):
            wy = -math.pi + 2 * math.pi * j / ng
            e = cmath.exp
            g = (h["centre"]
                 + h["gauche"] * e(1j * wx) + h["droite"] * e(-1j * wx)
                 + h["haut"] * e(1j * wy) + h["bas"] * e(-1j * wy)
                 + h["diagonales"] * (e(1j * (wx + wy)) + e(1j * (wx - wy))
                                      + e(-1j * (wx + wy)) + e(-1j * (wx - wy)))
                 + h["distance2"] * (e(2j * wx) + e(-2j * wx) + e(2j * wy) + e(-2j * wy)))
            tot += var_x * var_w / (var_w + var_x * abs(g) ** 2)
    mse = tot / (ng * ng)
    return var_x / mse - 1.0


# ------------------------------------------------------------------ modèle par zone

def modele(cap):
    canal = lire(cap / "canal.csv")
    classes = lire(cap / "classes.csv")
    zones = {}
    for r in canal:
        key = (r["zx"], r["zy"])
        zones.setdefault(key, {})[int(r["bit"])] = r
    cls = {}
    for r in classes:
        cls.setdefault((r["zx"], r["zy"]), []).append(r)
    # Validation croisée par cellule (REJEU, seconde passe de ff1-cap) : variance retirée.
    dcv = {}
    for r in lire(cap / "validation_croisee.csv"):
        dcv[(r["zx"], r["zy"], int(r["bit"]))] = (fl(r["ecart_base"]) ** 2
                                                  - fl(r["ecart_cv_corrige"]) ** 2)
    globale = sorted((fl(c["paires_moyenne"]), fl(c["sigma_temporel"]) ** 2, fl(c["paires"]),
                      int(c["bit"])) for c in cls.get(("tout", "tout"), [])
                     if fl(c["paires"]) >= 200)
    out = []
    for key, d in zones.items():
        if 0 not in d or 1 not in d:
            continue
        b0, b1 = d[0], d[1]
        beta = {b: {f: fl(d[b]["beta_" + f]) for f in FEAT} for b in (0, 1)}
        lvl = {b: fl(d[b]["beta_niveau"]) for b in (0, 1)}
        # Moyenne sur un voisinage aléatoire (bits à 50 %).
        mean = {b: lvl[b] + 0.5 * sum(beta[b][f] * MULT[f] for f in FEAT) for b in (0, 1)}
        delta = mean[1] - mean[0]
        noyau = {f: 0.5 * (beta[0][f] + beta[1][f]) for f in FEAT}
        nonlin = {f: beta[1][f] - beta[0][f] for f in FEAT}
        sres = {b: fl(d[b]["ecart_residuel"]) for b in (0, 1)}
        smot = {b: fl(d[b].get("ecart_motif_3x3_d2")) for b in (0, 1)}
        # Bruit temporel par classe (paires d'images) : courbe σ_t²(niveau), interpolée.
        pts = []
        for c in cls.get(key, []):
            n, s = fl(c["paires"]), fl(c["sigma_temporel"])
            m = fl(c["paires_moyenne"])
            if n >= 200 and math.isfinite(s) and math.isfinite(m):
                pts.append((m, s * s, n, int(c["bit"])))
        pts.sort()
        # Zone sans paires en nombre suffisant (les secondes observations d'un état sont les
        # images partielles, propres en HAUT de la zone seulement) : courbe de l'ensemble.
        source = "zone"
        if len({p[3] for p in pts}) < 2 or len(pts) < 6:
            pts = globale
            source = "ensemble"
        courbe = ([p[0] for p in pts], [p[1] for p in pts])
        vt_b = {}
        for bb in (0, 1):
            q = [p for p in pts if p[3] == bb]
            vt_b[bb] = sum(p[1] * p[2] for p in q) / sum(p[2] for p in q) if q else float("nan")
        cellules = fl(b0["cellules"]) + fl(b1["cellules"])
        vf_lin = {bb: max(sres[bb] ** 2 - vt_b[bb], 0.0) for bb in (0, 1)}
        vf_mot = {bb: max(smot[bb] ** 2 - vt_b[bb], 0.0) for bb in (0, 1)}
        dv = {bb: max(dcv.get((key[0], key[1], bb), 0.0), 0.0) for bb in (0, 1)}
        vf_linc = {bb: max(vf_lin[bb] - dv[bb], 0.0) for bb in (0, 1)}
        vf_motc = {bb: max(vf_mot[bb] - dv[bb], 0.0) for bb in (0, 1)}
        out.append({
            "zx": key[0], "zy": key[1], "cellules": cellules, "bruit_temporel": source,
            "noir": mean[0], "blanc": mean[1], "contraste": delta,
            "niveau0": lvl[0], "niveau1": lvl[1],
            **{"h_" + f: noyau[f] / delta for f in FEAT},
            **{"nl_" + f: nonlin[f] / delta for f in FEAT},
            "sigma_res0": sres[0], "sigma_res1": sres[1],
            "sigma_motif0": smot[0], "sigma_motif1": smot[1],
            "sigma_t0": math.sqrt(vt_b[0]), "sigma_t1": math.sqrt(vt_b[1]),
            "snr_res_db": 20 * math.log10(delta / math.sqrt(0.5 * (sres[0] ** 2 + sres[1] ** 2))),
            "snr_motif_db": 20 * math.log10(delta / math.sqrt(0.5 * (smot[0] ** 2 + smot[1] ** 2))),
            "snr_temporel_db": 20 * math.log10(delta / math.sqrt(0.5 * (vt_b[0] + vt_b[1]))),
            "sigma_cellule0": math.sqrt(dv[0]), "sigma_cellule1": math.sqrt(dv[1]),
            "snr_motif_cellule_db": 20 * math.log10(
                delta / math.sqrt(0.5 * (smot[0] ** 2 - dv[0] + smot[1] ** 2 - dv[1]))),
            "_courbe": courbe,
            "_vf": {"lin": vf_lin, "motif": vf_mot, "lin_cellule": vf_linc, "motif_cellule": vf_motc,
                    "temporel": {0: 0.0, 1: 0.0}},
            "_noyau": noyau, "_nonlin": nonlin,
        })
    return out


def bruit_niveau(z, mu, nobs, kind):
    """Variance du bruit d'un état au niveau reçu mu (moyenne de `nobs` observations) :
    part temporelle (courbe mesurée sur les paires, divisée par nobs) + part fixe du scénario
    (résidu du modèle moins la part temporelle, interpolée entre noir et blanc)."""
    t = (mu - z["noir"]) / z["contraste"]
    t = min(max(t, 0.0), 1.0)
    xs, ys = z["_courbe"]
    vt = interp(mu, xs, ys)
    vf = z["_vf"][kind]
    return (1 - t) * vf[0] + t * vf[1] + vt / nobs


SCENARIOS = ("sans", "lineaire", "lineaire_sans_nl", "lineaire_cellule", "genie_lin",
             "genie_motif", "genie_motif_cellule", "plancher")


def capacite_zone(z, m, nobs, scen):
    """Information par cellule (bits) d'une entrée à m niveaux dans la zone z.
    sans : aucune égalisation, diaphonie comptée comme bruit ; lineaire : égaliseur linéaire
    MMSE 2D (voisines inconnues) ; genie_lin : voisines connues, modèle linéaire par niveau ;
    genie_motif : voisines connues, table exacte du voisinage 3 × 3 + distance 2 (non linéaire) ;
    lineaire_sans_nl : comme lineaire, terme croisé de la non-linéarité annulé ;
    lineaire_cellule, genie_motif_cellule : comme lineaire et genie_motif, avec la correction par
    cellule mesurée en validation croisée (H-e) ;
    plancher : bruit temporel seul (tout le déterministe retiré, borne non atteignable)."""
    lv = [z["noir"] + k / (m - 1) * z["contraste"] for k in range(m)]
    if scen in ("genie_lin", "genie_motif", "genie_motif_cellule", "plancher"):
        kind = {"genie_lin": "lin", "genie_motif": "motif", "genie_motif_cellule": "motif_cellule",
                "plancher": "temporel"}[scen]
        sig = [math.sqrt(bruit_niveau(z, mu, nobs, kind)) for mu in lv]
        return mi_gauss(lv, sig)
    vx = var_m(m)
    kind = "lin_cellule" if scen == "lineaire_cellule" else "lin"
    vw = sum(bruit_niveau(z, mu, nobs, kind) for mu in lv) / len(lv)
    nl = z["_nonlin"]
    # Terme croisé x'·n' de la non-linéarité (variance k²·v_M² par voisine).
    vnl = sum((nl[f] ** 2) * MULT[f] * vx * vx for f in FEAT)
    if scen == "lineaire_sans_nl":
        vnl = 0.0
    h = dict(z["_noyau"])
    h["centre"] = z["contraste"]
    if scen in ("lineaire", "lineaire_sans_nl", "lineaire_cellule"):
        snr = mmse_snr(h, vx, vw + vnl)
    elif scen == "sans":
        isi = sum((h[f] ** 2) * MULT[f] for f in FEAT) * vx
        snr = vx * h["centre"] ** 2 / (isi + vw + vnl)
    else:
        raise ValueError(scen)
    # Canal équivalent : niveaux espacés de 1/(m−1), bruit gaussien de variance vx/snr.
    s = math.sqrt(vx / max(snr, 1e-9))
    return mi_gauss([k / (m - 1) for k in range(m)], [s] * m)


# ------------------------------------------------------------------ confrontation au labo

def confrontation(dcap):
    tr = lire(dcap / "lab_transfer.csv")
    ra = lire(dcap / "lab_rampe.csv")
    co = {(r["rafale"], r["label"]): r for r in lire(dcap / "lab_conditions.csv")}
    rows = []
    for raf in ("matin", "midi"):
        rp = sorted((int(r["code"]), fl(r["mean_y"])) for r in ra if r["rafale"] == raf)
        codes = [float(c) for c, _ in rp]
        yn = [(y - rp[0][1]) / (rp[-1][1] - rp[0][1]) for _, y in rp]
        tone = lambda c: interp(c, codes, yn)  # noqa: E731
        lv = {}
        for r in tr:
            if r["rafale"] == raf:
                lv.setdefault(r["label"], []).append(r)
        for pam, base in (("pam4-c4", "bin-c4"), ("pam8-c4", "bin-c4"), ("pam4-c2", "bin-c2"),
                          ("pam4-c4-rs", "bin-c4-rs")):
            if pam not in lv or base not in lv:
                continue
            P = sorted(lv[pam], key=lambda r: int(r["level"]))
            B = sorted(lv[base], key=lambda r: int(r["level"]))
            mu_m = [fl(r["data_mean"]) for r in P]
            sd_m = [fl(r["resid_std"]) for r in P]
            mu0, mu1 = fl(B[0]["data_mean"]), fl(B[1]["data_mean"])
            s0, s1 = fl(B[0]["resid_std"]), fl(B[1]["resid_std"])
            # Prédiction depuis le binaire : courbe de tons de la rampe (grandes plages), bruit
            # interpolé linéairement en niveau entre noir et blanc (hypothèses H-a/H-b du labo).
            mu_p = [mu0 + (mu1 - mu0) * tone(int(r["code"])) for r in P]
            sd_p = [s0 + (s1 - s0) * (m - mu0) / (mu1 - mu0) for m in mu_p]
            # Même chose avec des niveaux reçus régulièrement espacés (pré-distorsion idéale).
            m = len(P)
            mu_e = [mu0 + k / (m - 1) * (mu1 - mu0) for k in range(m)]
            sd_e = [s0 + (s1 - s0) * k / (m - 1) for k in range(m)]
            rows.append({
                "rafale": raf, "condition": pam, "binaire_reference": base,
                "mi_mesuree_pam": fl(co[(raf, pam)]["mi_bits"]),
                "mi_mesuree_binaire": fl(co[(raf, base)]["mi_bits"]),
                "mi_gauss_niveaux_mesures": mi_gauss(mu_m, sd_m),
                "mi_predite_depuis_binaire": mi_gauss(mu_p, sd_p),
                "mi_predite_niveaux_reguliers": mi_gauss(mu_e, sd_e),
                "niveaux_mesures": " ".join(f"{x:.1f}" for x in mu_m),
                "niveaux_predits": " ".join(f"{x:.1f}" for x in mu_p),
                "sigma_mesures": " ".join(f"{x:.1f}" for x in sd_m),
                "sigma_predits": " ".join(f"{x:.1f}" for x in sd_p),
            })
    return rows


def main():
    cap, edge, dcap = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    zs = [z for z in modele(cap) if z["zx"] != "tout"]
    glob = [z for z in modele(cap) if z["zx"] == "tout"]
    # Observations par cellule d'un état (rangées propres, pièce observations.csv).
    obs = lire(cap / "observations.csv")
    per = {}
    for r in obs:
        per.setdefault(r["compteur"], []).append(fl(r["rangees_propres"]))
    n1 = n2 = 0.0
    for v in per.values():
        v = sorted(v, reverse=True)
        cov1 = min(v[0], 1.0)
        cov2 = min(v[1], 1.0) if len(v) > 1 else 0.0
        n2 += cov2
        n1 += cov1 - cov2
    f2 = n2 / (n1 + n2)
    lines = []
    P = lines.append
    P("# Modèle de canal mesuré (F-r3, REJEU par ff1-cap) et capacité par cellule (CALCUL)")
    P(f"zones {len(zs)} ; fraction des cellules d'un état vues dans deux images (rangées propres) "
      f"{f2:.3f} (observations.csv)")
    # Table des zones (sans les champs internes).
    zrows = [{k: v for k, v in z.items() if not k.startswith("_")} for z in zs + glob]
    ecrire(dcap / "modele_zones.csv", zrows)
    w = [z["cellules"] for z in zs]
    wm = lambda k: moyenne([z[k] for z in zs], w)  # noqa: E731
    for k in ("noir", "blanc", "contraste", "sigma_res0", "sigma_res1", "sigma_motif0",
              "sigma_motif1", "sigma_t0", "sigma_t1", "snr_res_db", "snr_motif_db",
              "snr_temporel_db", "sigma_cellule0", "sigma_cellule1", "snr_motif_cellule_db",
              "h_gauche", "h_droite", "h_haut", "h_bas",
              "h_diagonales", "h_distance2", "nl_gauche", "nl_droite", "nl_haut", "nl_bas",
              "nl_diagonales", "nl_distance2"):
        vals = [z[k] for z in zs]
        P(f"{k:14s} moyenne pondérée {wm(k):8.3f} ; min {min(vals):8.3f} ; max {max(vals):8.3f}")
    P("Convention : snr_*_db = 20·log10(contraste / σ), dB d'amplitude ; rapport de puissances "
      "(contraste/2)²/σ² = valeur − 6,02 dB : résidu linéaire "
      f"{wm('snr_res_db') - 6.0206:.1f} dB, table des motifs {wm('snr_motif_db') - 6.0206:.1f} dB, "
      f"bruit d'une image à l'autre {wm('snr_temporel_db') - 6.0206:.1f} dB (moyennes pondérées).")
    # Validation croisée par cellule (REJEU) et contrôle des paires (REJEU).
    vcr = lire(cap / "validation_croisee.csv")
    P("")
    P("Validation croisée d'un décalage par cellule et par bit (REJEU ff1-cap --table ; appris sur "
      "les états pairs, testé sur les impairs et réciproquement ; écarts en codes, résidu par "
      "rapport à la table des motifs) :")
    for r in vcr:
        if r["zx"] == "tout":
            P(f"  ensemble, b = {r['bit']} : avant {fl(r['ecart_base']):.2f} ; après (états de test) "
              f"{fl(r['ecart_cv_corrige']):.2f} ; part de variance retirée "
              f"{fl(r['part_cellule_variance']):.3f} ; écart-type des décalages appris "
              f"{fl(r['ecart_decalages_appris']):.2f}")
    part = [fl(r["part_cellule_variance"]) for r in vcr if r["zx"] != "tout"]
    P(f"  part retirée par zone et bit : min {min(part):.3f} ; max {max(part):.3f}")
    P("Contrôle des paires (image partielle − image propre, ensemble ; paires_controle.csv) :")
    for r in lire(cap / "paires_controle.csv"):
        P(f"  {r['categorie']:26s} b = {r['bit']} : paires {fl(r['paires']):11.0f} ; d moyen "
          f"{fl(r['d_moyen']):6.2f} ; σ_t {fl(r['sigma_temporel']):.2f}")
    # Capacité par cellule.
    cap_rows = []
    for nobs_lbl, nobs in (("une_observation", 1.0), ("etat_F-r3", None)):
        for scen in SCENARIOS:
            for m in (2, 4, 8):
                vals = []
                for z in zs:
                    if nobs is None:
                        c = (1 - f2) * capacite_zone(z, m, 1.0, scen) + f2 * capacite_zone(z, m, 2.0, scen)
                    else:
                        c = capacite_zone(z, m, nobs, scen)
                    vals.append(c)
                cap_rows.append({"observations": nobs_lbl, "scenario": scen, "M": m,
                                 "bits_par_cellule": moyenne(vals, w),
                                 "min_zone": min(vals), "max_zone": max(vals)})
    ecrire(dcap / "capacite_m.csv", cap_rows)
    P("")
    P("Capacité par cellule (bits, moyenne pondérée des zones 8 × 5 ; CALCUL sur le modèle mesuré)")
    P(f"{'observations':16s} {'scénario':19s} {'M':>2s} {'bits':>7s} {'min':>7s} {'max':>7s}")
    for r in cap_rows:
        P(f"{r['observations']:16s} {r['scenario']:19s} {r['M']:2d} {r['bits_par_cellule']:7.3f} "
          f"{r['min_zone']:7.3f} {r['max_zone']:7.3f}")
    # Rappel des GMI binaires (pièces de ff1-edge) : VÉRIFICATION, rien n'est ajusté sur elles.
    var = {r["variante"]: fl(r["gmi"]) for r in lire(edge / "variantes.csv") if r["code"] == "3"}
    P("")
    P("GMI binaire sur F-r3 (REJEU, ff1-edge, état moyen, code 3, variantes.csv), pour VÉRIFIER "
      "le modèle (aucun paramètre ajusté sur elle ; même rafale, pas une validation indépendante) :")
    for k in ("produit", "aveugle:8x5", "oracle:8x5", "isi-aveugle+produit",
              "isi-aveugle+aveugle:8x5", "isi-oracle+oracle:8x5"):
        if k in var:
            P(f"  {k:28s} {var[k]:.4f}")
    zf = lire(edge / "zones_fines.csv")
    nz = [fl(r["etat_cellules"]) for r in zf]
    mi = [fl(r["mi_locale"]) for r in zf]
    P(f"  IM locale moyenne (32 × 20 zones, table idéale par zone, produit) {moyenne(mi, nz):.4f}")
    # Confrontation au labo.
    conf = confrontation(dcap)
    ecrire(dcap / "confrontation_lab.csv", conf)
    P("")
    P("Confrontation aux niveaux intermédiaires RÉELS de la séance 1 (REJEU labo, analyses vqlab ; "
      "prédictions : CALCUL)")
    P(f"{'rafale':6s} {'condition':11s} {'IM mesurée':>10s} {'gauss(mes.)':>11s} {'prédite':>8s} "
      f"{'régulière':>9s} {'binaire mes.':>12s}")
    for r in conf:
        P(f"{r['rafale']:6s} {r['condition']:11s} {r['mi_mesuree_pam']:10.3f} "
          f"{r['mi_gauss_niveaux_mesures']:11.3f} {r['mi_predite_depuis_binaire']:8.3f} "
          f"{r['mi_predite_niveaux_reguliers']:9.3f} {r['mi_mesuree_binaire']:12.3f}")
        P(f"        niveaux mesurés {r['niveaux_mesures']} / prédits {r['niveaux_predits']}")
        P(f"        σ mesurés {r['sigma_mesures']} / prédits {r['sigma_predits']}")
    # PAM4 à 2 px : mesure directe du labo et transpositions INDICATIVES au modèle de F-r3.
    cm = {(r["observations"], r["scenario"], r["M"]): r["bits_par_cellule"] for r in cap_rows}
    r2l, r4l = cm[("etat_F-r3", "lineaire", 2)], cm[("etat_F-r3", "lineaire", 4)]
    p4 = []
    for r in conf:
        if r["condition"] != "pam4-c2":
            continue
        mes, bmes = r["mi_mesuree_pam"], r["mi_mesuree_binaire"]
        pred, reg = r["mi_predite_depuis_binaire"], r["mi_predite_niveaux_reguliers"]
        p4.append({
            "rafale": r["rafale"],
            "pam4_mesure": mes, "binaire_mesure": bmes, "rapport_mesure": mes / bmes,
            "modele_lineaire_rapport": r4l / r2l,
            "transposition_additive": (r4l + mes - pred) / r2l,
            "transposition_relative": r4l * mes / pred / r2l,
            "transposition_relative_niveaux_reguliers": r4l * mes / reg / r2l,
        })
    ecrire(dcap / "pam4_2px.csv", p4)
    P("")
    P("PAM4 à 2 px : rapport PAM4 / binaire (labo : REJEU vqlab ; transpositions : CALCUL "
      "indicatif, prédicteur du labo différent du modèle MMSE de F-r3, non validé)")
    for r in p4:
        P(f"  {r['rafale']:6s} mesuré {r['rapport_mesure']:.3f} ; modèle F-r3 linéaire "
          f"{r['modele_lineaire_rapport']:.3f} ; transposé additif {r['transposition_additive']:.3f} ; "
          f"relatif {r['transposition_relative']:.3f} ; relatif (niveaux réguliers) "
          f"{r['transposition_relative_niveaux_reguliers']:.3f}")
    txt ="\n".join(lines) + "\n"
    (dcap / "modele_canal.txt").write_text(txt, encoding="utf-8", newline="\n")
    print(txt)


if __name__ == "__main__":
    main()
