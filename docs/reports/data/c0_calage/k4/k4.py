"""Porte P1 (K4) de l'ADR 0013 sur la paire F-r6 / F-t3 de la séance C0 (2026-12-05) : tâche « k4 ».

Téléphone TENU À LA MAIN pendant toute la séance, sans support (fait établi par l'utilisateur après la
séance) : F-r6 et F-t3 sont deux prises à la main, à des échelles différentes (médiane 1,0407 contre
0,4951, soit 0,9902 en équivalent 4K) et à des moments différents ; ce ne sont pas « la même pose »
au sens de l'ADR. Toutes les grandeurs sont des mesures de canal EN CONDITION D'USAGE À LA MAIN
(bougé, dérive, cadrage approximatif), décodées hors ligne.

Étiquettes :
- la paire est une MESURE de deux signaux DIFFÉRENTS (F-r6 affiche le code 3, F-t3 le code 0) ; les
  pertes aux autres codes sont des REJEUX en coset (agent ff1, ../ff1/) ;
- le programme 8-MR est un CALCUL sur REJEU : le signal mixte n'a jamais été affiché ;
- deux façons de calculer les débits d'un programme :
  (P) « proportionnelle », comme tour6.py : NET D5 de chaque type = part × NET D5 de la rafale
      entière rejouée à ce code (codes.csv de l'agent ff1) ;
  (E) « émulée état par état » : chaque état affiché reçoit le type que lui donne sa place dans le
      programme (rang mod p), ses blocs corrects à ce code sont lus dans pertes_par_etat.csv, et la
      règle D5 (ADR 0012) est appliquée type par type (NET D5 de D1, ε = 10 % fixe). C'est ce que
      ferait `ff1-multirate` (lot A3), qui N'EXISTE PAS encore : (E) en est un substitut provisoire,
      sans les codes 1/4 et 1/6, sans test de A3.
- t95 (ff1-complete, lot A3) : NOT RUN. Le « repère à débit constant » imprimé n'est pas t95.

Règles appliquées (ADR 0013) :
- D2.8 : type admis au mode cible si perte de blocs (états affichés) ≤ 0,1 % sur la capture directe
  ET R / GMI ≤ 0,80 ; on publie aussi le critère R / GMI seul (hypothèse de P20) ;
- D3 (8) : type robuste = code admis le plus haut au mode faible (R3, F-t3) ; type dense = code admis
  le plus haut en R1 (F-r6) ; programme = plus petite part k / p (2 ≤ p ≤ 8, 1 ≤ k < p) telle que
  D(faible) ≥ 0,2 × D(R1), puis plus petite période ; états robustes répartis au plus régulièrement ;
- K4 (i) : D(R3) ≥ 120 et D(R1) ≥ 1 075,2 Kio/s (NET D5), et faisabilité t95 en R3.

Entrées (dans le dépôt) : ../ff1/codes.csv, ../ff1/captures.csv, ../ff1/incident_F-r6.csv,
../ff1/pieces/F-*_run_conditions.csv, pertes_par_etat.csv et pieces/F-r6-edge-*_variantes_zones.csv
(ce dossier).
Usage (depuis ce dossier) :
  python -I -X utf8 k4.py extraire   (une fois : relit les sorties hors dépôt de l'agent ff1 dans
                                       D:/dev/VORQALUX/work/c0/ff1/runs/ et écrit pertes_par_etat.csv)
  bash gmi_sans_incident.sh           (une fois : GMI de F-r6 sans l'incident, REJEU ff1-edge)
  python -I -X utf8 -B k4.py          (écrit types_admis.csv, programmes.csv, verdict_k4.csv, p6.csv
                                       et resume_k4.txt ; imprime le résumé)
"""
import csv
import math
import os
import sys
from fractions import Fraction as Fr

ICI = os.path.dirname(os.path.abspath(__file__))
FF1 = os.path.join(ICI, "..", "ff1")
RUNS = "D:/dev/VORQALUX/work/c0/ff1/runs"

# Menu FF1 (codes 0 à 6) : rendement, symboles de 256 o par bloc (m), blocs par état (B, M = 20, c = 2).
LDPC = ["LDPC(18720,6240)", "LDPC(16576,8288)", "LDPC(18088,10336)", "LDPC(18576,12384)",
        "LDPC(16512,12384)", "LDPC(18040,14432)", "LDPC(19776,16480)"]
R = [Fr(1, 3), Fr(1, 2), Fr(4, 7), Fr(2, 3), Fr(3, 4), Fr(4, 5), Fr(5, 6)]
M = [3, 4, 5, 6, 6, 7, 8]
B = [58, 66, 60, 59, 66, 61, 55]
CODES = range(7)
RAPPORT_MAX = 0.80          # D2.8
PERTE_MAX = 0.1             # D2.8, en %
SEUIL_FAIBLE, SEUIL_R1 = 1.2 * 100, 1.05 * 1024      # K4 avec marge
CONF_FAIBLE, CONF_R1 = 100.0, 1024.0                  # confirmation par la session 1, sans marge
K_D5 = 1026
VAR = {"produit": "produit", "egaliseur": "isi-produit+produit"}
CAPTURES = ("F-r6", "F-t3")


def lire(p):
    with open(p, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def ecrire(nom, entete, lignes):
    with open(os.path.join(ICI, nom), "w", encoding="utf-8", newline="\n") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(entete)
        w.writerows(lignes)


def eps_d5(p, m, k=K_D5):
    """ε de l'ADR 0012 D5 (copie de ../../ff1_hauts_rendements/net_rates.py)."""
    if p >= 1 or p != p:
        return float("inf")
    p = max(0.0, p)
    need = math.ceil((k + 2) / m)
    n = need
    while n * (1 - p) - 3 * math.sqrt(n * p * (1 - p)) < need:
        n += 1
        if n > 100 * need:
            return float("inf")
    return n * m / k - 1


# ---------------------------------------------------------------------------------------------
def extraire():
    """pertes_par_etat.csv : blocs corrects par état affiché et par code, produit (ff1-run,
    state_codes.csv, étalonnage a-hist64x2-w8, entier_lot16) et égaliseur (ff1-edge,
    variantes_etats.csv, isi-produit+produit). Vide = état affiché non évalué (compte 0 correct)."""
    out = []
    for cap in CAPTURES:
        prod = {}
        for r in lire(f"{RUNS}/{cap}-run/state_codes.csv"):
            if (r["calib"], r["decoder"], r["combine"]) != ("a-hist64x2-w8", "entier_lot16", "moyenne"):
                continue
            c = LDPC.index(r["code"])
            assert int(r["blocks"]) == B[c] and r["visit"] == "0"
            prod.setdefault(int(r["state"]), {})[c] = int(r["blocks_ok"])
        eg = {}
        for r in lire(f"{RUNS}/{cap}-edge/variantes_etats.csv"):
            if r["variante"] != VAR["egaliseur"]:
                continue
            c = int(r["code"])
            assert int(r["blocs"]) == B[c]
            eg.setdefault(int(r["compteur"]), {})[c] = int(r["corrects"])
        c0, c1 = min(prod), max(prod)
        for cpt in range(c0, c1 + 1):
            ligne = [cap, cpt, cpt - c0]
            for d in (prod, eg):
                e = d.get(cpt)
                ligne += [1 if e else 0] + [e[c] if e else "" for c in CODES]
            out.append(ligne)
    ecrire("pertes_par_etat.csv",
           ["capture", "compteur", "rang_affiche", "evalue_produit"]
           + [f"produit_c{c}" for c in CODES] + ["evalue_egaliseur"]
           + [f"egaliseur_c{c}" for c in CODES], out)
    print(f"pertes_par_etat.csv : {len(out)} états affichés")


# ---------------------------------------------------------------------------------------------
def charger():
    codes = {}
    for r in lire(os.path.join(FF1, "codes.csv")):
        codes[(r["capture"], r["selection"], r["variante"], int(r["code"]))] = r
    capt = {r["capture"]: r for r in lire(os.path.join(FF1, "captures.csv"))}
    incident = {int(r["compteur"]) for r in lire(os.path.join(FF1, "incident_F-r6.csv"))}
    cad = {}
    for cap in CAPTURES:
        r = lire(os.path.join(FF1, "pieces", f"{cap}_run_conditions.csv"))[0]
        cad[cap] = int(r["states_displayed"]) / float(r["duration_s"])
    etats = {cap: [] for cap in CAPTURES}
    for r in lire(os.path.join(ICI, "pertes_par_etat.csv")):
        d = {"compteur": int(r["compteur"]), "rang": int(r["rang_affiche"])}
        for v in VAR:
            d[v] = [int(r[f"{v}_c{c}"]) if r[f"{v}_c{c}"] != "" else 0 for c in CODES]
        etats[r["capture"]].append(d)
    return codes, capt, incident, cad, etats


def gmi_sans_incident():
    """GMI de F-r6 sans les images de l'incident : deux plages ff1-edge (gmi_sans_incident.sh),
    moyenne pondérée par les cellules échantillonnées (variantes_zones.csv). None si absente."""
    tot = {}
    for pl in ("4_320", "346_932"):
        p = os.path.join(ICI, "pieces", f"F-r6-edge-{pl}_variantes_zones.csv")
        if not os.path.exists(p):
            return None
        for r in lire(p):
            if r["code"] != "0":
                continue
            n, g = tot.get(r["variante"], (0, 0.0))
            tot[r["variante"]] = (n + int(r["cellules"]), g + int(r["cellules"]) * float(r["gmi_echantillon"]))
    return {v: g / n for v, (n, g) in tot.items()}


def perte_pct(etats, v, c, garder):
    sel = [e for e in etats if garder(e)]
    ok = sum(e[v][c] for e in sel)
    return 100.0 * (1 - ok / (len(sel) * B[c])), len(sel)


def net_type(etats, v, c, places, cadence, n_aff):
    """NET D5 d'un type : états de `places` (liste d'états affichés), règle D5 type par type ;
    brut du type = brut de la rafale à ce code × len(places) / n_aff (n_aff : états affichés
    retenus, la cadence restant celle de toute la rafale)."""
    if not places:
        return 0.0, float("nan"), float("nan")
    ok = sum(e[v][c] for e in places)
    p = 1 - ok / (len(places) * B[c])
    eps = eps_d5(p, M[c])
    brut = (B[c] * M[c] - 1) * 256 / 1024 * cadence * len(places) / n_aff
    net = brut * 0.998 / 1.10 if eps <= 0.10 else 0.0
    return net, 100 * p, 100 * eps


def positions(p, k, decal):
    return {(math.floor(i * p / k) + decal) % p for i in range(k)}


def main():
    codes, capt, incident, cad, etats = charger()
    gsi = gmi_sans_incident()
    garde = {"toutes": lambda e: True, "sans_incident": lambda e: e["compteur"] not in incident,
             "sans_incident_cadence_reelle": lambda e: e["compteur"] not in incident}
    # Sélection « sans_incident » : la cadence reste celle de toute la rafale (convention de
    # ../ff1/codes.csv), ce qui compte le temps de l'incident comme s'il avait porté des états utiles.
    # « sans_incident_cadence_reelle » (ajout après relecture) : même sélection, débits multipliés par
    # états retenus / états affichés (602 / 622), soit la cadence réelle des états gardés.
    n_r6 = len(etats["F-r6"])
    n_r6_si = sum(1 for e in etats["F-r6"] if e["compteur"] not in incident)
    FCAD = {"toutes": 1.0, "sans_incident": 1.0, "sans_incident_cadence_reelle": n_r6_si / n_r6}
    BASE = {"toutes": "toutes", "sans_incident": "sans_incident", "sans_incident_cadence_reelle": "sans_incident"}
    sortie = []

    def dire(s=""):
        sortie.append(s)

    dire("# Porte P1 (K4, ADR 0013) sur la paire F-r6 / F-t3 de C0 — tâche k4 (CALCUL sur REJEU)")
    dire("# Téléphone TENU À LA MAIN pendant toute la séance : mesures en condition d'usage à la main,")
    dire("# décodées hors ligne ; F-r6 et F-t3 sont deux prises à la main à des échelles différentes.")
    dire()

    # Contrôle : pertes recalculées depuis pertes_par_etat.csv = codes.csv de l'agent ff1.
    ecarts = 0
    for cap in CAPTURES:
        for sel in (("toutes", "sans_incident") if cap == "F-r6" else ("toutes",)):
            for v in VAR:
                for c in CODES:
                    p, n = perte_pct(etats[cap], v, c, garde[sel])
                    ref = float(codes[(cap, sel, v, c)]["p_affiches_pct"])
                    if abs(p - ref) > 0.00051 or n != int(codes[(cap, sel, v, c)]["etats_affiches"]):
                        ecarts += 1
                        dire(f"ÉCART {cap} {sel} {v} code {c} : {p:.4f} contre {ref:.4f} ({n} états)")
    dire(f"Contrôle pertes_par_etat.csv contre ../ff1/codes.csv (p sur états affichés, 4 décimales) : "
         f"{ecarts} écart(s) sur {7 * 2 * 3} lignes")
    dire()

    # GMI par capture, sélection et variante (sources citées).
    gmi = {("F-t3", "toutes", "produit"): (float(capt["F-t3"]["gmi_produit_run"]), "ff1-run (../ff1/captures.csv)"),
           ("F-t3", "toutes", "egaliseur"): (float(capt["F-t3"]["gmi_egaliseur_edge"]), "ff1-edge (../ff1/captures.csv)"),
           ("F-r6", "toutes", "produit"): (float(capt["F-r6"]["gmi_produit_run"]), "ff1-run (../ff1/captures.csv)"),
           ("F-r6", "toutes", "egaliseur"): (float(capt["F-r6"]["gmi_egaliseur_edge"]), "ff1-edge (../ff1/captures.csv)")}
    if gsi:
        gmi[("F-r6", "sans_incident", "produit")] = (gsi["produit"], "ff1-edge, 2 plages sans l'incident (pieces/)")
        gmi[("F-r6", "sans_incident", "egaliseur")] = (gsi[VAR["egaliseur"]], "ff1-edge, 2 plages sans l'incident (pieces/)")
    else:
        dire("GMI de F-r6 sans l'incident : NOT RUN (pièces absentes) ; la GMI de toute la rafale est reprise")
        for v in VAR:
            gmi[("F-r6", "sans_incident", v)] = (gmi[("F-r6", "toutes", v)][0], "toute la rafale (sans_incident NOT RUN)")

    # 1. Types admis.
    lignes = []
    admis = {}
    for cap in ("F-z3", "F-z3b"):   # information seulement (tenue 8), hors programme
        gmi[(cap, "toutes", "produit")] = (float(capt[cap]["gmi_produit_run"]), "ff1-run (../ff1/captures.csv)")
        gmi[(cap, "toutes", "egaliseur")] = (float(capt[cap]["gmi_egaliseur_edge"]), "ff1-edge (../ff1/captures.csv)")
    cas = [("F-t3", "R3", "toutes"), ("F-r6", "R1", "toutes"), ("F-r6", "R1", "sans_incident"),
           ("F-z3", "R3 tenue 8 (information)", "toutes"), ("F-z3b", "R4 tenue 8 (information)", "toutes")]
    for cap, mode, sel in cas:
        for v in VAR:
            g, src = gmi[(cap, sel, v)]
            for c in CODES:
                p = float(codes[(cap, sel, v, c)]["p_affiches_pct"])
                seuil = float(R[c]) / RAPPORT_MAX
                ok_g = float(R[c]) / g <= RAPPORT_MAX
                ok_p = p <= PERTE_MAX
                admis[(cap, sel, v, "R/GMI seul", c)] = ok_g
                admis[(cap, sel, v, "D2.8", c)] = ok_g and ok_p
                lignes.append([cap, mode, sel, v, c, str(R[c]), f"{g:.4f}", src, f"{seuil:.4f}",
                               f"{float(R[c]) / g:.4f}", "oui" if ok_g else "non",
                               f"{100 * (g / seuil - 1):+.2f}", f"{p:.4f}", "oui" if ok_p else "non",
                               f"{PERTE_MAX - p:+.4f}", "oui" if ok_g and ok_p else "non",
                               "MESURE (code affiché) / REJEU coset" if (cap, c) in (("F-r6", 3), ("F-t3", 0))
                               else "REJEU coset"])
    ecrire("types_admis.csv",
           ["capture", "mode", "selection", "variante", "code", "rendement", "gmi", "source_gmi",
            "gmi_seuil_R_sur_0.80", "R_sur_gmi", "admis_R_gmi", "marge_gmi_pct", "perte_affiches_pct",
            "admis_perte_0.1", "marge_perte_points", "admis_D2.8", "nature"], lignes)

    dire("## 1. Types admis (D2.8 : perte ≤ 0,1 % sur les états affichés ET R / GMI ≤ 0,80)")
    for cap, mode, sel in cas:
        for v in VAR:
            g, src = gmi[(cap, sel, v)]
            a_g = [c for c in CODES if admis[(cap, sel, v, "R/GMI seul", c)]]
            a_d = [c for c in CODES if admis[(cap, sel, v, "D2.8", c)]]
            dire(f"- {cap} ({mode}, {sel}), {v} : GMI {g:.4f} [{src}] ; R / GMI seul : codes {a_g or 'aucun'} ; "
                 f"D2.8 complet : codes {a_d or 'aucun'}")
    # Sensibilité (CALCUL, pas une règle de sélection) : poids d'un seul état dans la perte de F-t3.
    pire = min(etats["F-t3"], key=lambda e: e["produit"][0])
    sans = [e for e in etats["F-t3"] if e is not pire]
    p_sans = 100 * (1 - sum(e["produit"][0] for e in sans) / (len(sans) * B[0]))
    dire(f"- Sensibilité F-t3, produit, code 0 : l'état {pire['compteur']} (rang {pire['rang']}) a "
         f"{B[0] - pire['produit'][0]} blocs perdus sur {B[0]} ; sans lui, perte {p_sans:.4f} % (CALCUL, "
         f"pas une sélection admise : K4 lit toute la capture)")
    dire()

    # 2. Programmes.
    configs = [("produit", "produit"), ("produit", "egaliseur"), ("egaliseur", "egaliseur")]
    prog_lignes, verdicts = [], []
    dire("## 2. Programme de la règle de D3 (8) et seuils de K4 (CALCUL sur REJEU ; signal mixte jamais affiché)")
    for crit in ("D2.8", "R/GMI seul"):
        for sel in ("toutes", "sans_incident", "sans_incident_cadence_reelle"):
            bsel, fcad = BASE[sel], FCAD[sel]
            for v3, v1 in configs:
                a3 = [c for c in CODES if admis[("F-t3", "toutes", v3, crit, c)]]
                a1 = [c for c in CODES if admis[("F-r6", bsel, v1, crit, c)]]
                cfg = f"{crit} ; F-r6 {sel} ; décodeur R3 {v3}, R1 {v1}"
                if not a3 or not a1:
                    manque = " et ".join(x for x, a in (("aucun type robuste en R3", a3), ("aucun type dense en R1", a1)) if not a)
                    dire(f"- {cfg} : {manque} → aucun programme ; branche (i) NON TENUE")
                    verdicts.append([crit, sel, v3, v1, max(a3) if a3 else "aucun", max(a1) if a1 else "aucun",
                                     "", "", "", "", "", "", "", "", "", "", "", "non", manque])
                    continue
                cr, cd = max(a3), max(a1)
                if cr >= cd:
                    dire(f"- {cfg} : type robuste {cr} ≥ type dense {cd} : pas de programme à deux types")
                    verdicts.append([crit, sel, v3, v1, cr, cd, "", "", "", "", "", "", "", "", "", "", "", "non",
                                     "robuste ≥ dense"])
                    continue
                net = lambda cap, s, v, c: float(codes[(cap, s, v, c)]["net_d5_kio_s"]) \
                    if codes[(cap, s, v, c)]["net_d5_kio_s"] not in ("non publiable", "") else 0.0
                s_r3 = net("F-t3", "toutes", v3, cr)
                s_r1r = net("F-r6", bsel, v1, cr) * fcad
                s_r1d = net("F-r6", bsel, v1, cd) * fcad
                e3 = etats["F-t3"]
                e1 = [e for e in etats["F-r6"] if garde[sel](e)]
                # sans l'incident : les états retirés ne comptent ni comme perdus ni comme affichés,
                # à la cadence de toute la rafale (même convention que ../ff1/codes.csv)
                n3, n1 = len(e3), len(e1)
                choix = {}
                for p in range(2, 9):
                    for k in range(1, p):
                        f = Fr(k, p)
                        dP3 = float(f) * s_r3
                        dP1 = float(f) * s_r1r + (1 - float(f)) * s_r1d
                        emu = []
                        for decal in range(p):
                            pos = positions(p, k, decal)
                            rob3 = [e for e in e3 if e["rang"] % p in pos]
                            rob1 = [e for e in e1 if e["rang"] % p in pos]
                            den1 = [e for e in e1 if e["rang"] % p not in pos]
                            a, pa, _ = net_type(rob3, v3, cr, rob3, cad["F-t3"], n3)
                            b_, pb, _ = net_type(rob1, v1, cr, rob1, cad["F-r6"] * fcad, n1)
                            d_, pd, _ = net_type(den1, v1, cd, den1, cad["F-r6"] * fcad, n1)
                            emu.append((a, b_ + d_, pa, pb, pd))
                        dE3, dE1 = emu[0][0], emu[0][1]
                        regle_P = dP3 >= 0.2 * dP1
                        regle_E = dE3 >= 0.2 * dE1
                        for nom, ok in (("P", regle_P), ("E", regle_E)):
                            if ok and (nom not in choix or (f, p) < choix[nom][0]):
                                choix[nom] = ((f, p), p, k)
                        prog_lignes.append([crit, sel, v3, v1, cr, cd, p, k, f"{float(f):.4f}",
                                            f"{dP3:.1f}", f"{dP1:.1f}", "oui" if regle_P else "non",
                                            f"{dE3:.1f}", f"{dE1:.1f}", "oui" if regle_E else "non",
                                            f"{min(x[0] for x in emu):.1f}", f"{max(x[0] for x in emu):.1f}",
                                            f"{min(x[1] for x in emu):.1f}", f"{max(x[1] for x in emu):.1f}",
                                            f"{emu[0][2]:.4f}", f"{emu[0][3]:.4f}", f"{emu[0][4]:.4f}"])
                for nom in ("P", "E"):
                    if nom not in choix:
                        continue
                    _, p, k = choix[nom]
                    row = next(r for r in prog_lignes if r[:6] == [crit, sel, v3, v1, cr, cd] and r[6] == p and r[7] == k)
                    d3, d1 = (float(row[9]), float(row[10])) if nom == "P" else (float(row[12]), float(row[13]))
                    ok = d3 >= SEUIL_FAIBLE and d1 >= SEUIL_R1
                    t16 = 16 * 1024 / d3 if d3 > 0 else float("inf")
                    verdicts.append([crit, sel, v3, v1, cr, cd, "proportionnelle" if nom == "P" else "émulée (décalage 0)",
                                     p, k, f"{k / p:.4f}", f"{d3:.1f}", f"{d1:.1f}",
                                     f"{100 * (d3 / SEUIL_FAIBLE - 1):+.1f}", f"{100 * (d1 / SEUIL_R1 - 1):+.1f}",
                                     f"{100 * (d3 / CONF_FAIBLE - 1):+.1f}", f"{100 * (d1 / CONF_R1 - 1):+.1f}",
                                     f"{t16:.1f}", "oui" if ok else "non", "t95 NOT RUN"])
                    dire(f"- {cfg} : robuste code {cr}, dense code {cd} ; méthode {'P' if nom == 'P' else 'E'} : "
                         f"période {p}, {k} état(s) robuste(s) (part {k / p:.4f}) ; D(R3) = {d3:.1f} "
                         f"(marge {100 * (d3 / SEUIL_FAIBLE - 1):+.1f} % sur 120), D(R1) = {d1:.1f} Kio/s "
                         f"(marge {100 * (d1 / SEUIL_R1 - 1):+.1f} % sur 1 075,2) ; seuils de débit "
                         f"{'TENUS' if ok else 'NON TENUS'} ; repère 16 Mio à D(R3) constant {t16:.1f} s (pas t95)")
    ecrire("programmes.csv",
           ["critere", "selection_F-r6", "decodeur_R3", "decodeur_R1", "code_robuste", "code_dense", "p", "k",
            "part", "P_D_R3", "P_D_R1", "P_regle_0.2", "E_D_R3_decal0", "E_D_R1_decal0", "E_regle_0.2",
            "E_D_R3_min_decal", "E_D_R3_max_decal", "E_D_R1_min_decal", "E_D_R1_max_decal",
            "E_perte_robuste_R3_pct", "E_perte_robuste_R1_pct", "E_perte_dense_R1_pct"], prog_lignes)
    ecrire("verdict_k4.csv",
           ["critere", "selection_F-r6", "decodeur_R3", "decodeur_R1", "code_robuste", "code_dense", "methode",
            "p", "k", "part", "D_R3_kio_s", "D_R1_kio_s", "marge_R3_sur_120_pct", "marge_R1_sur_1075.2_pct",
            "marge_R3_sur_100_pct", "marge_R1_sur_1024_pct", "repere_16Mio_debit_constant_s",
            "seuils_debit_K4_tenus", "remarque"], verdicts)
    dire()

    # 2 bis. Sensibilité de cadence (ajout après relecture) : NET D5 de F-r6 sans l'incident à la
    # cadence réelle des états gardés ; la publiabilité (ε_D5 ≤ 10 %) ne dépend pas de la cadence.
    dire(f"## 2 bis. NET D5 de F-r6 sans l'incident : cadence de toute la rafale contre cadence réelle "
         f"({n_r6_si} états gardés sur {n_r6} affichés, facteur {FCAD['sans_incident_cadence_reelle']:.5f}) "
         f"(CALCUL sur REJEU)")
    for v in VAR:
        morceaux = []
        for c in CODES:
            r = codes[("F-r6", "sans_incident", v, c)]
            if r["net_d5_kio_s"] in ("non publiable", ""):
                morceaux.append(f"code {c} np")
            else:
                x = float(r["net_d5_kio_s"])
                morceaux.append(f"code {c} {x:.1f} → {x * FCAD['sans_incident_cadence_reelle']:.1f}")
        dire(f"- {v} : " + " ; ".join(morceaux))
    dire()

    # 3. P6 : D(R1) pour 100 / 250 / 500 Kio/s garantis en R3 (part continue, comme tour2.out § 3).
    dire("## 3. P6 recalculée sur C0 (part continue f = cible / NET(robuste, R3), méthode P, comme tour2.out § 3)")
    p6 = []
    for crit in ("D2.8", "R/GMI seul"):
        for sel in ("toutes", "sans_incident"):
            for v3, v1 in configs:
                a3 = [c for c in CODES if admis[("F-t3", "toutes", v3, crit, c)]]
                a1 = [c for c in CODES if admis[("F-r6", sel, v1, crit, c)]]
                if not a3 or not a1 or max(a3) >= max(a1):
                    continue
                cr, cd = max(a3), max(a1)
                s3 = float(codes[("F-t3", "toutes", v3, cr)]["net_d5_kio_s"])
                s1r = float(codes[("F-r6", sel, v1, cr)]["net_d5_kio_s"])
                s1d = float(codes[("F-r6", sel, v1, cd)]["net_d5_kio_s"])
                vals = []
                for cible in (100, 250, 500):
                    f = cible / s3
                    vals.append(f * s1r + (1 - f) * s1d)
                p6.append([crit, sel, v3, v1, cr, cd, f"{s3:.1f}", f"{s1r:.1f}", f"{s1d:.1f}"] + [f"{x:.1f}" for x in vals])
                dire(f"- {crit} ; {sel} ; R3 {v3}, R1 {v1} : codes {cr} + {cd} : D(R1) = "
                     + " / ".join(f"{x:.1f}" for x in vals) + " Kio/s pour 100 / 250 / 500 garantis en R3")
    ecrire("p6.csv", ["critere", "selection_F-r6", "decodeur_R3", "decodeur_R1", "code_robuste", "code_dense",
                      "net_robuste_R3", "net_robuste_R1", "net_dense_R1", "D_R1_pour_100", "D_R1_pour_250",
                      "D_R1_pour_500"], p6)
    dire()
    dire("Prédictions écrites avant C0 (ADR D9) : P6 sans égaliseur (codes 0 + 3) 1 497,3 / 1 341,2 / 1 081,1 ;")
    dire("avec égaliseur au fort (codes 0 + 4) 1 663,5 / 1 471,1 / 1 150,2 (flou 0) ; P20 : branche (i), robuste")
    dire("code 0, p = 8, k = 3, D(R3) 294,3, D(R1) 1 295,1 (dense code 3) ou 1 414,2 (dense code 4).")
    with open(os.path.join(ICI, "resume_k4.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(sortie) + "\n")
    print("\n".join(sortie))


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "extraire":
        extraire()
    else:
        main()
