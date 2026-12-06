"""Budget de capacité, SYNTHÈSE (CALCUL) : géométrie de la trame (zone de données, module M),
débits bruts et d'information, leviers et plafonds. Lit les sorties de modele_canal.py et de
temps.py (même dossier) et des constantes tirées des pièces citées.

Usage : python -I -X utf8 synthese.py <dossier capacite>
Écrit : geometrie.csv, leviers.csv, empilement.csv, synthese.txt (LF).

Constantes (source) :
  - 1 102 500 cellules de données, M = 20, cellule 2 px, écran 3200 × 2000 (summary.txt de
    ff1-edge ; crates/fast/src/layout.rs, test layout) ;
  - cadences mesurées par l'émetteur : F-r3 19,978 états/s (decode/rapport/summary.txt), F-r4
    19,989 (FF1_seanceB.md, tableau des cadences) ; utiles MESURÉS : F-r3 1 745,4 Kio/s (code 3),
    F-r4 1 990,5 Kio/s (code 5 expérimental, sans égaliseur) (FF1_seanceB.md § 1) ;
  - GMI binaires (REJEU ff1-edge, code 3, états entiers) : F-r3 produit 0,8662, égaliseur à
    voisinage aveugle 0,9441, oracle 0,9533 (ff1_bord_gauche/F-r3/variantes.csv) ; F-r2 0,91138 /
    0,98121 et F-r4 0,89517 / 0,97023 (produit / égaliseur ; pièces de l'orchestrateur
    ff1_bord_gauche/quatre_rafales/F-rN/variantes.csv) ;
  - table NET de la séance B (ε = 10 %, réserve de conception, PAS un utile) mise à 20 états/s :
    1 601 Kio/s au code 3, ≈ 1 991 au code 6 (FF1_bord_gauche.md § 3).
"""

import csv
import sys
from pathlib import Path

W, H = 3200, 2000
CELL = 2
PILOT = 8
CELLS_FR3 = 1_102_500
SPS = {"F-r3": 19.978, "F-r4": 19.989}
UTILE = {"F-r3": 1745.4, "F-r4": 1990.5}
GMI_PRODUIT = {"F-r2": 0.91138, "F-r3": 0.86623, "F-r4": 0.89517}
GMI_EGAL = {"F-r2": 0.98121, "F-r3": 0.94414, "F-r4": 0.97023}
GMI_ORACLE_FR3 = 0.9533
NET_CODE3, NET_CODE6 = 1601.0, 1991.0
MO = 1024 / 1e6  # Kio/s → Mo/s décimaux


def lire(p):
    with open(p, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def ecrire(p, rows):
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()), lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: (f"{v:.5g}" if isinstance(v, float) else v) for k, v in r.items()})


def axis_pilots(n, p=PILOT):
    """Nombre de pilotes sur un axe (CellGrid::pilot_axis_count)."""
    return 0 if (p == 0 or n <= p // 2) else (n - p // 2 - 1) // p + 1


def cellules(m):
    """Cellules de données au module m (zone = écran moins 10 m de chaque côté)."""
    zw, zh = W - 20 * m, H - 20 * m
    cols, rows = zw // CELL, zh // CELL
    return cols * rows - axis_pilots(cols) * axis_pilots(rows), zw, zh


def kio(cells, sps, bits):
    return cells * sps * bits / 8 / 1024


def main():
    d = Path(sys.argv[1])
    L = []
    P = L.append
    P("# Synthèse du budget de capacité (CALCUL)")
    # Géométrie.
    geo = []
    for m in (20, 16, 12, 8, 6):
        c, zw, zh = cellules(m)
        geo.append({"module": m, "zone_px": f"{zw}x{zh}", "part_ecran": zw * zh / (W * H),
                    "cellules_donnees": c, "rapport_M20": c / CELLS_FR3})
    ecrire(d / "geometrie.csv", geo)
    assert geo[0]["cellules_donnees"] == CELLS_FR3, geo[0]
    P("Géométrie (layout.rs : zone = écran − 10 M par côté ; pilotes 1 sur 8 × 8) :")
    for g in geo:
        P(f"  M = {g['module']:2d} : zone {g['zone_px']}, {100 * g['part_ecran']:.1f} % de l'écran, "
          f"{g['cellules_donnees']} cellules de données (× {g['rapport_M20']:.3f})")
    full = (W // CELL) * (H // CELL)
    P(f"  écran entier en cellules de 2 px : {full} (× {full / CELLS_FR3:.3f}, borne sans marges)")
    # Débits de référence et rendements utile / information MESURÉS.
    P("")
    brut20 = kio(CELLS_FR3, 20.0, 1.0)
    P(f"Brut binaire à 20,000 états/s : {brut20:.1f} Kio/s ; à {SPS['F-r3']} états/s (F-r3) : "
      f"{kio(CELLS_FR3, SPS['F-r3'], 1.0):.1f}")
    for raf in ("F-r2", "F-r3", "F-r4"):
        P(f"  {raf} : GMI produit {GMI_PRODUIT[raf]:.4f}, égaliseur {GMI_EGAL[raf]:.4f}, "
          f"rapport × {GMI_EGAL[raf] / GMI_PRODUIT[raf]:.3f} (REJEU) ; information à 20,000 "
          f"états/s : produit {kio(CELLS_FR3, 20.0, GMI_PRODUIT[raf]):.0f}, égaliseur "
          f"{kio(CELLS_FR3, 20.0, GMI_EGAL[raf]):.0f} Kio/s (CALCUL)")
    P(f"  F-r3 oracle (non réalisable) : {kio(CELLS_FR3, 20.0, GMI_ORACLE_FR3):.0f} Kio/s")
    eta = {}
    for raf in ("F-r3", "F-r4"):
        info = kio(CELLS_FR3, SPS[raf], GMI_PRODUIT[raf])
        eta[raf] = UTILE[raf] / info
        P(f"  {raf} : information à {SPS[raf]} états/s {info:.1f} Kio/s ; utile MESURÉ "
          f"{UTILE[raf]} ; rendement utile / information η = {eta[raf]:.3f}")
    eta_net6 = NET_CODE6 / kio(CELLS_FR3, 20.0, GMI_EGAL["F-r3"])
    P(f"  pour mémoire : NET (ε = 10 %) code 6 / information égaliseur F-r3 = {eta_net6:.3f} "
      "(réserve de conception, pas un rendement observé)")
    eta_lo, eta_hi = eta["F-r3"], eta["F-r4"]
    # Capacité par cellule (modèle).
    cm = {(r["observations"], r["scenario"], int(r["M"])): (float(r["bits_par_cellule"]),
                                                             float(r["min_zone"]))
          for r in lire(d / "capacite_m.csv")}
    P("")
    P("Capacité par cellule (modèle, état de F-r3) — bits :")
    for scen in ("sans", "lineaire", "lineaire_sans_nl", "lineaire_cellule", "genie_lin",
                 "genie_motif", "genie_motif_cellule", "plancher"):
        P(f"  {scen:19s} M=2 {cm[('etat_F-r3', scen, 2)][0]:.3f}  M=4 "
          f"{cm[('etat_F-r3', scen, 4)][0]:.3f}  M=8 {cm[('etat_F-r3', scen, 8)][0]:.3f}")
    # Temps : rapports à la tenue 6 (même σ, même bruit, même E ; tenue 6 au meilleur décodeur).
    ti = lire(d / "temps_information.csv")
    idx = {(r["sigma"], r["bruit"], float(r["E_ms"]), r["tenue"], r["decodeur"]): r for r in ti}

    def rapports(sigma, tenue, dec, es=(8.0, 10.0, 12.0, 14.0),
                 bruits=("independant", "fixe_par_etat")):
        moy, pire = [], []
        for b in bruits:
            for e in es:
                if (sigma, b, e, tenue, dec) not in idx:
                    continue
                base = max(float(idx[(sigma, b, e, "6", x)]["bits_par_s"])
                           for x in ("efface", "dominant", "traite"))
                r = idx[(sigma, b, e, tenue, dec)]
                moy.append(float(r["bits_par_s"]) / base)
                pire.append(float(r["bits_par_s_pire_phase"]) / base)
        return min(moy), max(moy), min(pire)

    P("")
    P("Temps (bits par seconde et par rangée de cellule rapportés à la tenue 6 ; σ du récepteur "
      "linéaire ; E de 8 à 14 ms et, entre crochets, E = 10 ms ; bruits indépendant et fixe par "
      "état) : moyenne de phase [min ; max], pire phase (min)")
    trows = {}
    for t in ("5", "4/5", "4", "3", "2"):
        for dec in ("efface", "dominant", "traite"):
            a = rapports("lineaire", t, dec)
            c = rapports("lineaire", t, dec, es=(10.0,))
            trows[(t, dec)] = (a, c)
            P(f"  tenue {t:>4s} {dec:8s} : × {a[0]:.2f} à × {a[1]:.2f} (pire × {a[2]:.2f}) "
              f"[E = 10 : × {c[0]:.2f} à × {c[1]:.2f}, pire × {c[2]:.2f}]")
    gl = {t: rapports("genie_lin", t, "traite") for t in ("4", "3", "2")}
    for t, a in gl.items():
        P(f"  σ à voisines connues (genie_lin), tenue {t}, traités : × {a[0]:.2f} à × {a[1]:.2f}")
    # Leviers.
    lev = []

    def add(nom, lo, hi, etiq, preuve, dev):
        lev.append({"levier": nom, "gain_bas": lo, "gain_haut": hi, "etiquette": etiq,
                    "preuve": preuve, "developpement": dev})

    g_eq = [GMI_EGAL[r] / GMI_PRODUIT[r] for r in GMI_EGAL]
    add("égaliseur à voisinage (binaire), information", min(g_eq), max(g_eq), "REJEU (3 rafales)",
        "transfert filmé avec l'égaliseur dans le produit", "lot L8c (jours)")
    add("égaliseur + passage du code 3 au code 6, NET contre NET (ε = 10 %)",
        NET_CODE6 / NET_CODE3, NET_CODE6 / NET_CODE3, "CALCUL (table NET)",
        "idem, au code 6 ; F-r4 a déjà mesuré 1 990,5 Kio/s sans égaliseur (code 5)",
        "lot L8c (jours)")
    a = trows[("5", "efface")][0]
    add("tenue 5 (24 états/s) sans traitement (critère du produit)", a[2], a[1], "CALCUL",
        "rafale tenue 5, ≥ 600 états", "réglage (heures)")
    a = trows[("5", "traite")][0]
    add("tenue 5 avec traitement des mélanges", a[0], a[1], "CALCUL",
        "rafale tenue 5 rejouée avec un décodeur à deux prises", "treillis temporel (semaines)")
    a = trows[("4", "traite")][0]
    add("tenue 4 (30 états/s) avec traitement des mélanges", a[2], a[1], "CALCUL",
        "rafales tenue 4 répétées (phases différentes), décodeur à deux prises",
        "treillis temporel (semaines)")
    hi30 = max(trows[(t, "traite")][0][1] for t in ("3", "2"))
    lo30 = min(trows[(t, "traite")][0][0] for t in ("3", "2"))
    add("plus de 30 états/s, récepteur linéaire (rapport à la tenue 6)", lo30, hi30, "CALCUL",
        "rafale tenue 3 rejouée avec décodeur à deux prises", "treillis temporel (semaines)")
    add("plus de 30 états/s, borne à voisines connues (rapport à la tenue 6)",
        min(gl[t][0] for t in ("3", "2")), max(gl[t][1] for t in ("3", "2")),
        "CALCUL (borne, détection conjointe NOT RUN)", "idem + détection conjointe",
        "semaines à mois")
    r2l, r4l = cm[("etat_F-r3", "lineaire", 2)][0], cm[("etat_F-r3", "lineaire", 4)][0]
    r2c, r4c = (cm[("etat_F-r3", "lineaire_cellule", 2)][0],
                cm[("etat_F-r3", "lineaire_cellule", 4)][0])
    r2gl, r4gl = cm[("etat_F-r3", "genie_lin", 2)][0], cm[("etat_F-r3", "genie_lin", 4)][0]
    r2g, r4g = cm[("etat_F-r3", "genie_motif", 2)][0], cm[("etat_F-r3", "genie_motif", 4)][0]
    r8l = cm[("etat_F-r3", "lineaire", 8)][0]
    p4 = lire(d / "pam4_2px.csv")
    mes = [float(r["rapport_mesure"]) for r in p4]
    P("")
    P(f"PAM4 à 2 px : mesure directe du labo × {min(mes):.3f} à × {max(mes):.3f} (REJEU vqlab, "
      f"sans égaliseur) ; modèle linéaire × {r4l / r2l:.3f} ; linéaire + correction par cellule "
      f"× {r4c / r2c:.3f} ; voisines connues × {r4gl / r2gl:.3f} (linéaire par niveau) à "
      f"× {r4g / r2g:.3f} (table 3 × 3)")
    add("PAM4 à 2 px, égaliseur linéaire (réalisable)", 1.0, r4l / r2l,
        "CALCUL (bas : aucun gain ; mesure directe labo × 0,79 à × 1,16)",
        "rafale PAM4 2 px + binaire jumeau, HDR coupé, rejouées avec égaliseur",
        "nouveau format, étalonnage multiniveau (semaines)")
    add("PAM4 à 2 px, borne à voisines connues", r4gl / r2gl, r4g / r2g,
        "CALCUL (borne, détection conjointe NOT RUN)", "idem + détection conjointe",
        "semaines à mois")
    add("PAM8 à 2 px", float("nan"), float("nan"),
        f"non tranché (modèle linéaire × {r8l / r2l:.2f}, biaisé de −0,25 à −0,50 bit en labo)",
        "pam8-c2 dans la rafale P4", "nouveau format (semaines)")
    # Zone agrandie : les cellules ajoutées sont au bord ; borne basse avec la pire zone.
    edge_ratio = cm[("etat_F-r3", "lineaire", 2)][1] / r2l
    for gi in (2, 4):
        dg = geo[gi]["rapport_M20"] - 1.0
        add(f"zone agrandie M = {geo[gi]['module']}", 1.0 + dg * edge_ratio, 1.0 + dg,
            "CALCUL (bas : cellules ajoutées au niveau de la pire zone)",
            "rafale à M = 12 puis 8 : verrouillage, bandeaux, bord", "paramètre existant (heures)")
    add("couleur (chrominance 4:2:0)", 1.0, 1.5,
        "CALCUL prudent, NOT RUN (haut : sans perte de contraste de luminance)",
        "conditions rgb du labo, capture chroma=true", "format et récepteur (semaines à mois)")
    add("capture 4080 × 3060", 0.87, 1.07, "MESURE contradictoire (R0) + CALCUL",
        "rafales jumelles 3840/4080 au même poste, ≥ 150 états", "application produit (jours)")
    ecrire(d / "leviers.csv", lev)
    P("")
    P("Leviers (gain multiplicatif, fourchette) :")
    for x in lev:
        P(f"  {x['levier']:66s} × {x['gain_bas']:.3f} à × {x['gain_haut']:.3f}  [{x['etiquette']}]")
    lv = {x["levier"]: (x["gain_bas"], x["gain_haut"]) for x in lev}
    # Empilement (gains supposés INDÉPENDANTS, ce qui n'est pas démontré).
    P("")
    P(f"Empilement (CALCUL ; gains supposés indépendants ; information en Kio/s ; utile = η × "
      f"information avec η de {eta_lo:.3f} (F-r3, code 3) à {eta_hi:.3f} (F-r4, code 5), "
      "rendements MESURÉS en binaire LDPC ; Mo/s décimaux) :")
    base = kio(CELLS_FR3, 20.0, GMI_EGAL["F-r3"])
    emp = []

    def ligne(nom, lo, hi, utile=None):
        u_lo, u_hi = (eta_lo * lo, eta_hi * hi) if utile is None else (utile, utile)
        emp.append({"etape": nom, "information_bas": lo, "information_haut": hi,
                    "utile_bas": u_lo, "utile_haut": u_hi,
                    "utile_bas_Mo_s": u_lo * MO, "utile_haut_Mo_s": u_hi * MO})
        P(f"  {nom:62s} information [{lo:6.0f} ; {hi:6.0f}] ; utile [{u_lo:6.0f} ; "
          f"{u_hi:6.0f}] Kio/s = [{u_lo * MO:4.2f} ; {u_hi * MO:4.2f}] Mo/s")

    for raf, code in (("F-r3", "code 3"), ("F-r4", "code 5")):
        info = kio(CELLS_FR3, SPS[raf], GMI_PRODUIT[raf])
        ligne(f"Mesuré {raf} (produit, {code}, {SPS[raf]} états/s ; utile MESURE)", info, info,
              UTILE[raf])
    ligne("A. binaire, tenue 6, M = 20, égaliseur (GMI F-r3 0,944)", base, base)
    ligne("Borne binaire 20 états/s, une observation par état (1 bit)", brut20, brut20)
    g4 = lv["tenue 4 (30 états/s) avec traitement des mélanges"]
    b_lo, b_hi = base * g4[0], base * g4[1]
    ligne("B. A + tenue 4, mélanges traités (bas : pire phase)", b_lo, b_hi)
    g12 = lv["zone agrandie M = 12"]
    c_lo, c_hi = b_lo * g12[0], b_hi * g12[1]
    ligne("C. B + zone M = 12", c_lo, c_hi)
    b30 = kio(geo[4]["cellules_donnees"], 30.0, 1.0)
    ligne("Borne binaire 30 états/s, M = 6, une observation par état", b30, b30)
    gp = lv["PAM4 à 2 px, égaliseur linéaire (réalisable)"]
    d_lo, d_hi = c_lo * gp[0], c_hi * gp[1]
    ligne("D. C + PAM4 à 2 px, égaliseur linéaire", d_lo, d_hi)
    gb = lv["PAM4 à 2 px, borne à voisines connues"]
    ligne("D-borne. C + PAM4, borne à voisines connues (non réalisée)", c_lo * gb[0], c_hi * gb[1])
    gc = lv["couleur (chrominance 4:2:0)"]
    ligne("E. D + couleur (NOT RUN)", d_lo * gc[0], d_hi * gc[1])
    ecrire(d / "empilement.csv", emp)
    for seuil in (3e6, 5e6):
        k = seuil / 1024
        P(f"  {seuil / 1e6:.0f} Mo/s = {k:.0f} Kio/s utiles, soit une information de "
          f"{k / eta_hi:.0f} (η {eta_hi:.3f}) à {k / eta_lo:.0f} (η {eta_lo:.3f}) Kio/s")
    txt = "\n".join(L) + "\n"
    (d / "synthese.txt").write_text(txt, encoding="utf-8", newline="\n")
    print(txt)


if __name__ == "__main__":
    main()
