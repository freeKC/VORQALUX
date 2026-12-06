"""Révision de l'ADR 0013 après C0, décision D-k2 : règle d'admission d'un type à la main.

CALCUL sur les pièces de C0 (REJEU de captures physiques à la main, décodées hors ligne) ; en
INFORMATION seulement : C0 a servi à voir le problème, la règle retenue ne juge que des données
nouvelles (séance G et suivantes).

La règle de perte de l'ADR 0013 D2.8 (perte de blocs ≤ 0,1 % sur toute la capture, ET R / GMI ≤ 0,80)
supposait un support. À la main, un état hors champ est un effacement que la fontaine couvre. Quatre
formulations sont évaluées ; toutes gardent la partie R / GMI ≤ 0,80 de D2.8 :

  A   « publiable » : ε_D5(p, m) ≤ 10 % sur toute la capture (p sur les états affichés, un état
      affiché jamais observé compte B blocs perdus ; règle D5 de l'ADR 0012) ;
  B   A + pertes ≤ 0,1 % sur les états OBSERVÉS (au moins une image verrouillée attribuée) ;
  C1  A + pertes ≤ 0,1 % sur les états vus EN ENTIER sur 4 marqueurs, ces états formant au moins
      90 % des états affichés ;
  C2  comme C1 avec un plafond de 1 % (celui de D2.7).

Ensembles d'états (géométrie, sans regarder le décodage) :
- F-r6 : états vus en entier sur 4 marqueurs = états affichés moins ceux de ../../c0_calage/ff1/
  incident_F-r6.csv (au moins une observation à moins de 4 marqueurs, ou jamais observés) ;
  observés = colonne evalue_produit de ../../c0_calage/k4/pertes_par_etat.csv ;
- F-t3 : 3 états vus seulement sur 3 marqueurs (../../c0_calage/geometrie/pertes_etats.csv), sur les
  images 0 à 3 (../../c0_calage/geometrie/marqueurs.csv) ; HYPOTHÈSE : ce sont les rangs 0 à 2,
  contrôlée ci-dessous contre les totaux de pertes_etats.csv (618 états, 35 844 blocs, 52 perdus au
  code 0, produit) ;
- F-z3, F-z3b : aucune image à 3 marqueurs (../../c0_calage/ff1/captures.csv), tous les états
  évalués : les trois ensembles sont la capture entière (../../c0_calage/ff1/codes.csv).

Ajout après relecture (§ 4 à § 6) : règle C3 (borne statistique écrite d'avance, retenue) et
application, en information, aux quatre rafales de la séance B (../ff1_seanceB/rafales.csv et
F-r<n>/diag/summary.txt : code affiché seulement, capture entière faute d'ensemble « 4 marqueurs »).

Usage (depuis ce dossier) : python -I apres_c0_regle.py > apres_c0_regle.out
"""
import csv
import math
import os
import re
import sys

sys.stdout.reconfigure(encoding="utf-8", newline="\n")

ICI = os.path.dirname(os.path.abspath(__file__))
C0 = os.path.join(ICI, "..", "c0_calage")

R = [1 / 3, 1 / 2, 4 / 7, 2 / 3, 3 / 4, 4 / 5, 5 / 6]
M = [3, 4, 5, 6, 6, 7, 8]
B = [58, 66, 60, 59, 66, 61, 55]
K_D5 = 1026
RAPPORT_MAX = 0.80
PART_MIN = 0.90


def lire(*chemin):
    with open(os.path.join(C0, *chemin), encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def eps_d5(p, m, k=K_D5):
    """ε de l'ADR 0012 D5 (copie de ../ff1_hauts_rendements/net_rates.py)."""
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


def pct(x):
    return "—" if x is None else f"{100 * x:.4f}"


captures = {r["capture"]: r for r in lire("ff1", "captures.csv")}
codes = {(r["capture"], r["selection"], r["variante"], int(r["code"])): r
         for r in lire("ff1", "codes.csv")}
incident = {int(r["compteur"]) for r in lire("ff1", "incident_F-r6.csv")}
etats = {"F-r6": [], "F-t3": []}
for r in lire("k4", "pertes_par_etat.csv"):
    etats[r["capture"]].append(r)

GMI = {cap: {"produit": float(captures[cap]["gmi_produit_run"]),
             "egaliseur": float(captures[cap]["gmi_egaliseur_edge"])}
       for cap in ("F-r6", "F-t3", "F-z3", "F-z3b")}
MODE = {"F-r6": "R1 4K", "F-t3": "R3 1080p", "F-z3": "R3 1080p, tenue 8", "F-z3b": "R4 1080p60, tenue 8"}


def pertes(lignes, var, c, garder):
    """(états, blocs attendus, blocs perdus) sur les états gardés ; vide = 0 bloc correct."""
    n = att = ok = 0
    for r in lignes:
        if not garder(r):
            continue
        n += 1
        att += B[c]
        v = r[f"{var}_c{c}"]
        ok += int(v) if v != "" else 0
    return n, att, att - ok


def ensembles(cap):
    """Fonctions de sélection : affichés, observés, vus en entier sur 4 marqueurs."""
    if cap == "F-r6":
        return (lambda r: True, lambda r: r["evalue_produit"] == "1",
                lambda r: int(r["compteur"]) not in incident)
    return (lambda r: True, lambda r: r["evalue_produit"] == "1",
            lambda r: int(r["rang_affiche"]) >= 3)   # HYPOTHÈSE : rangs 0 à 2 (contrôlée)


print("# ADR 0013, révision après C0, D-k2 : formulations de la règle d'admission d'un type")
print("# CALCUL sur REJEU (pièces de docs/reports/data/c0_calage/), en information seulement.")
print()
print("## 0. Contrôles")
lig = etats["F-t3"]
n3, a3, l3 = pertes(lig, "produit", 0, lambda r: int(r["rang_affiche"]) < 3)
n4, a4, l4 = pertes(lig, "produit", 0, lambda r: int(r["rang_affiche"]) >= 3)
print(f"- F-t3, produit, code 0 : rangs 0 à 2 : {n3} états, {a3} blocs, {l3} perdus ; rangs ≥ 3 : "
      f"{n4} états, {a4} blocs, {l4} perdus (pertes_etats.csv : 3 / 174 / 0 et 618 / 35 844 / 52) : "
      + ("COHÉRENT" if (n3, a3, l3, n4, a4, l4) == (3, 174, 0, 618, 35844, 52) else "ÉCART"))
lig = etats["F-r6"]
n4, a4, l4 = pertes(lig, "produit", 3, lambda r: int(r["compteur"]) not in incident)
print(f"- F-r6, produit, code 3 : états vus en entier sur 4 marqueurs {n4}, {a4} blocs, {l4} perdus "
      f"(pertes_etats.csv : 602 / 35 518 / 3) : "
      + ("COHÉRENT" if (n4, a4, l4) == (602, 35518, 3) else "ÉCART"))
bad = 0
for cap in ("F-r6", "F-t3"):
    for var in ("produit", "egaliseur"):
        for c in range(7):
            n, att, per = pertes(etats[cap], var, c, lambda r: True)
            ref = float(codes[(cap, "toutes", var, c)]["p_affiches_pct"])
            if abs(100 * per / att - ref) > 0.00006:
                bad += 1
print(f"- p sur les états affichés recalculé contre codes.csv (F-r6, F-t3, 2 décodeurs, 7 codes) : "
      f"{bad} écart(s)")
print()

FORMULES = ("A", "B", "C1", "C2")
resume = {}
print("## 1. Pertes par ensemble d'états et admission (R / GMI ≤ 0,80 commun aux quatre)")
print()
print("capture,mode,decodeur,code,R_sur_GMI,p_affiches_pct,eps_d5_pct,p_observes_pct,"
      "p_4_marqueurs_pct,part_4_marqueurs,A,B,C1,C2")
for cap in ("F-r6", "F-t3", "F-z3", "F-z3b"):
    for var in ("produit", "egaliseur"):
        adm = {f: [] for f in FORMULES}
        for c in range(7):
            rg = R[c] / GMI[cap][var]
            if cap in etats:
                aff, obs, q4 = ensembles(cap)
                n_a, att_a, per_a = pertes(etats[cap], var, c, aff)
                n_o, att_o, per_o = pertes(etats[cap], var, c, obs)
                n_4, att_4, per_4 = pertes(etats[cap], var, c, q4)
                p_a, p_o, p_4 = per_a / att_a, per_o / att_o, per_4 / att_4
                part = n_4 / n_a
            else:   # capture entière = observés = 4 marqueurs (aucune image à 3 marqueurs)
                row = codes[(cap, "toutes", var, c)]
                p_a = p_o = p_4 = float(row["p_affiches_pct"]) / 100
                part = 1.0
            e = eps_d5(p_a, M[c])
            ok_a = rg <= RAPPORT_MAX and e <= 0.10
            verdict = {"A": ok_a,
                       "B": ok_a and p_o <= 0.001,
                       "C1": ok_a and part >= PART_MIN and p_4 <= 0.001,
                       "C2": ok_a and part >= PART_MIN and p_4 <= 0.01}
            for f in FORMULES:
                if verdict[f]:
                    adm[f].append(c)
            print(f"{cap},{MODE[cap]},{var},{c},{rg:.3f},{pct(p_a)},"
                  f"{'inf' if e == math.inf else f'{100 * e:.2f}'},{pct(p_o)},{pct(p_4)},{part:.4f},"
                  + ",".join("oui" if verdict[f] else "non" for f in FORMULES))
        resume[(cap, var)] = adm
print()
print("## 2. Codes admis (le plus haut entre crochets)")
for (cap, var), adm in resume.items():
    txt = " ; ".join(f"{f} : {adm[f] if adm[f] else 'aucun'}"
                     + (f" [{max(adm[f])}]" if adm[f] else "") for f in FORMULES)
    print(f"- {cap} ({MODE[cap]}), {var} : {txt}")
print()
print("## 3. Lecture (CALCUL)")
r6p, r6e = resume[("F-r6", "produit")], resume[("F-r6", "egaliseur")]
t3p, t3e = resume[("F-t3", "produit")], resume[("F-t3", "egaliseur")]
print(f"- B refuse tout code en R1 (F-r6) : les états vus sur 3 marqueurs sont observés et perdus "
      f"(B produit : {r6p['B'] or 'aucun'} ; égaliseur : {r6e['B'] or 'aucun'}).")
print(f"- C1 refuse le code 0 du produit en R3 (F-t3), dont la capture a reconstruit le fichier "
      f"(MESURE, PASS) : C1 produit {t3p['C1'] or 'aucun'} ; 50 des 52 blocs perdus viennent d'un "
      f"seul état (rapport C0 § 5.2).")
print(f"- A et C2 donnent les mêmes codes sur les quatre captures : "
      + ("OUI" if all(adm["A"] == adm["C2"] for adm in resume.values()) else "NON") + ".")
pmax = 0.0
for cap in ("F-r6", "F-t3", "F-z3", "F-z3b"):
    for var in ("produit", "egaliseur"):
        for c in range(7):
            if R[c] / GMI[cap][var] > RAPPORT_MAX:
                continue
            if cap in etats:
                _, _, q4 = ensembles(cap)
                _, att, per = pertes(etats[cap], var, c, q4)
                p4 = per / att
            else:
                p4 = float(codes[(cap, "toutes", var, c)]["p_affiches_pct"]) / 100
            pmax = max(pmax, p4)
print(f"- Sur C0, aucun couple (capture, décodeur, code) à R / GMI ≤ 0,80 ne perd plus de "
      f"{100 * pmax:.4f} % des blocs sur les états vus en entier sur 4 marqueurs.")
for p in (0.01, 0.02, 0.03, 0.05):
    print(f"- ε_D5 à p = {100 * p:g} % : " + " ; ".join(f"m = {m} : {100 * eps_d5(p, m):.2f} %"
                                                  for m in (3, 4, 5, 6, 7, 8)))


# --- Ajout après relecture ------------------------------------------------------------------------
CP_MAX = 0.02
BLOCS_MIN = 300


def binom_cdf(k, n, p):
    """P(X ≤ k), X ~ B(n, p), par sommation en logarithmes (k petit devant n)."""
    if p <= 0:
        return 1.0
    if p >= 1:
        return 0.0 if k < n else 1.0
    lp, lq = math.log(p), math.log1p(-p)
    tot = 0.0
    for i in range(k + 1):
        tot += math.exp(math.lgamma(n + 1) - math.lgamma(i + 1) - math.lgamma(n - i + 1) + i * lp + (n - i) * lq)
    return min(1.0, tot)


def cp_haut(k, n, conf=0.95):
    """Borne haute unilatérale de Clopper-Pearson : p tel que P(X ≤ k | n, p) = 1 − conf."""
    if k >= n:
        return 1.0
    lo, hi = k / n, 1.0
    for _ in range(80):
        mid = (lo + hi) / 2
        if binom_cdf(k, n, mid) > 1 - conf:
            lo = mid
        else:
            hi = mid
    return hi


print()
print("## 4. Règle C3 (retenue) : A + borne haute de Clopper-Pearson à 95 % des pertes sur les états vus")
print("##    en entier sur 4 marqueurs ≤ 2 %, avec au moins 300 blocs sur ces états (sinon « non jugeable »)")
print()
print("Blocs nécessaires pour CP ≤ 2 % : " + " ; ".join(
    f"{k} perdu(s) : n ≥ {next(n for n in range(k + 1, 5000) if cp_haut(k, n) <= CP_MAX)}" for k in range(4)))
print(f"CP(1 perdu sur 96) = {100 * cp_haut(1, 96):.2f} % ; CP(4 perdus sur 384) = {100 * cp_haut(4, 384):.2f} % ; "
      f"CP(2 perdus sur 300) = {100 * cp_haut(2, 300):.2f} % ; ancienne règle C2 : 1 perdu sur 96 = 1,04 % > 1 %")
print()
for cap in ("F-r6", "F-t3", "F-z3", "F-z3b"):
    for var in ("produit", "egaliseur"):
        adm = []
        for c in range(7):
            rg = R[c] / GMI[cap][var]
            if cap in etats:
                aff, obs, q4 = ensembles(cap)
                _, att_a, per_a = pertes(etats[cap], var, c, aff)
                _, att_4, per_4 = pertes(etats[cap], var, c, q4)
                p_a = per_a / att_a
            else:
                row = codes[(cap, "toutes", var, c)]
                p_a = float(row["p_affiches_pct"]) / 100
                att_4 = int(row["blocs_evalues"])
                per_4 = int(row["perdus_eval"])
            ok = (rg <= RAPPORT_MAX and eps_d5(p_a, M[c]) <= 0.10 and att_4 >= BLOCS_MIN
                  and cp_haut(per_4, att_4) <= CP_MAX)
            if ok:
                adm.append(c)
        print(f"- {cap} ({MODE[cap]}), {var} : C3 {adm or 'aucun'}" + (f" [{max(adm)}]" if adm else "")
              + f" ; A {resume[(cap, var)]['A'] or 'aucun'} ; mêmes codes que A : "
              + ("oui" if adm == resume[(cap, var)]["A"] else "NON"))
print()
print("## 5. Séance B (2026-12-04), en information : code affiché, capture entière (MESURE et REJEU)")
SB = os.path.join(ICI, "..", "ff1_seanceB")
with open(os.path.join(SB, "rafales.csv"), encoding="utf-8", newline="") as f:
    rafales = list(csv.DictReader(f))
print("rafale,code,tenue,cadrage,gmi_produit_code_affiche,R_sur_GMI,blocs_affiches,blocs_perdus,p_pct,eps_d5_pct,"
      "CP95_pct,A,C2_sans_clause_4_marqueurs,C3,sha256_identique")
for r in rafales:
    c = int(r["code"])
    with open(os.path.join(SB, r["rafale"], "diag", "summary.txt"), encoding="utf-8") as f:
        txt = f.read()
    gmi = float(re.search(rf"id {c} blocs .*? GMI ([0-9.]+)", txt).group(1))
    att = int(r["blocs_affiches"])
    per = att - int(r["blocs_decodes"])
    p = per / att
    e = eps_d5(p, M[c])
    rg = R[c] / gmi
    a = rg <= RAPPORT_MAX and e <= 0.10
    c2 = a and p <= 0.01
    c3 = a and att >= BLOCS_MIN and cp_haut(per, att) <= CP_MAX
    print(f"{r['rafale']},{c},{r['tenue']},{r['cadrage_echelle']},{gmi:.4f},{rg:.3f},{att},{per},{100 * p:.4f},"
          f"{100 * e:.2f},{100 * cp_haut(per, att):.4f},{'oui' if a else 'non'},{'oui' if c2 else 'non'},"
          f"{'oui' if c3 else 'non'},{r['sha256_identique']}")
print()
print("## 6. Lecture (CALCUL)")
print("- C3 reprend A et remplace le seuil ponctuel de C2 par une borne statistique ; la clause « ≥ 90 % des")
print("  états vus sur 4 marqueurs » n'est pas reprise : la perte d'états hors champ est déjà comptée par A")
print("  (un état affiché jamais observé compte ses B blocs perdus).")
print("- Séance B : une rafale refusée par A (ε_D5 > 10 %) peut avoir reconstruit son fichier : A et C3 jugent")
print("  la publication d'un NET, pas la reconstruction.")
