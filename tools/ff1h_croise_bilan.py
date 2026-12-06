#!/usr/bin/env python3
"""Bilan de l'essai croisé FF1-H (`tools/ff1h_croise.sh`, ADR 0012 révision FF1-H, lot A5).

SIMULATION : caméras synthétiques non calibrées ; chaîne logicielle seulement, jamais une marge
physique ni un débit du téléphone. Lit `recepteurs.json`, le journal de l'émetteur
(`tx_txlog.jsonl`) et, pour chaque récepteur, les rapports de `vorqalux fast-decode`
(`dec_eq/rapport` : verdict, `--neighbor-eq` ; `dec/rapport` : sans égaliseur ; `dec_xd/rapport` :
`--types exclude-densest`, prise E3) et, s'il existe, `ff1run/types_rejeu.csv`.

Par récepteur et par type (types.csv de fast-decode) :
* « lu » : au moins un bloc décodé et pertes ≤ 10 % (états affichés jamais observés compris) ;
* « admis SIMULATION » : règle D-k2 (C3) de l'ADR 0013 SANS sa clause (a) (R / GMI, lue par
  `ff1-run` sur la seule prise E1 avec --ff1-run) : (b) pertes ≤ 10 % ; (c) borne haute
  unilatérale de Clopper-Pearson à 95 % des pertes des états vus sur 4 marqueurs ≤ 2 %, sur au
  moins 300 blocs (sinon « non jugeable », compte 0) ;
* NET D5 du type (cadence d'états mesurée, ε = 10 %) ; NET plein temps = NET D5 × p / k_t.
D(r) = somme des NET D5 des types comptés (deux variantes : lus, admis SIMULATION) ; un
récepteur compte (D-k7, ADR 0013) s'il reconstruit le fichier (SHA-256), si tous les plus forts
comptent, si D(r) ≥ 10,67 Kio/s, si η_r ≥ 0,25 et si F ≥ 2 chunks ; P = D(E1) / D(r_min) ;
coût au plus fort S = 1 − D(E1) / NET plein temps de c2:3, « S au code affiché » : ÉCART au § 6 bis
de l'ADR 0012, qui le définit sur NET*(E1) lu par le rejeu en coset `ff1-run` des états de 2 px de
la prise E1 (meilleur code admissible) ; `ff1-run --codes affiche` ne rejoue que le code affiché et
ne fournit pas NET* (consigné dans les Précisions du lot A5).
Critère de G en SIMULATION (Rév. e, points 2, 4 et 5) ; concordance de types.csv avec le journal
(états par type, à un état près) ; à 0,158 : images verrouillées, bandeaux lus, rangées propres.

Verdict PASS : chaque récepteur prédit lecteur par le registre (G-A : E1, E3 ; G-C : E1 à E5' ;
autre programme : tous) reconstruit le fichier (SHA-256 identique, décodage du verdict) ; la
concordance tient pour tous ; la condition 5 tient pour E3. Code de retour 0 si PASS, 1 sinon,
2 si une entrée est illisible.
"""

import argparse
import csv
import json
import math
import os
import sys

D_MIN = 1.25 * 2 * 256 / 60.0  # 10,67 Kio/s
ETA_MIN = 0.25
F_MIN = 2 * 256 * 1024
PREDITS = {"G-A": ("E1", "E3"), "G-C": ("E1", "E2", "E3", "E4", "E5p")}


def cp_haute(k, n, conf=0.95):
    """Borne haute unilatérale de Clopper-Pearson (k pertes sur n blocs)."""
    if n <= 0:
        return float("nan")
    if k >= n:
        return 1.0

    def cdf(p):
        # P(X ≤ k) pour X ~ B(n, p), en log.
        if p <= 0.0:
            return 1.0
        if p >= 1.0:
            return 0.0
        lp, lq = math.log(p), math.log1p(-p)
        lc = 0.0  # log C(n, 0)
        tot = 0.0
        m = None
        termes = []
        for i in range(k + 1):
            if i > 0:
                lc += math.log(n - i + 1) - math.log(i)
            termes.append(lc + i * lp + (n - i) * lq)
        m = max(termes)
        tot = sum(math.exp(t - m) for t in termes)
        return math.exp(m) * tot

    lo, hi = 0.0, 1.0
    for _ in range(80):
        mid = (lo + hi) / 2
        if cdf(mid) > 1 - conf:
            lo = mid
        else:
            hi = mid
    return hi


def lire_json(chemin):
    with open(chemin, encoding="utf-8") as f:
        return json.load(f)


def resume(d, sous):
    p = os.path.join(d, sous, "rapport", "summary.json")
    return lire_json(p) if os.path.exists(p) else None


def rangees_propres(d, sous):
    p = os.path.join(d, sous, "rapport", "images.csv")
    if not os.path.exists(p):
        return None
    v = []
    with open(p, encoding="utf-8", newline="") as f:
        for r in csv.DictReader(f):
            if r.get("verrouillee") == "1":
                try:
                    v.append(float(r["rangees_propres"]))
                except (KeyError, ValueError):
                    pass
    return sum(v) / len(v) if v else None


def journal_types(chemin):
    """Compteur → type (`c<cellule>:<code>`) des lignes state du journal."""
    out = {}
    with open(chemin, encoding="utf-8") as f:
        for ligne in f:
            ligne = ligne.strip()
            if not ligne:
                continue
            v = json.loads(ligne)
            if v.get("type") == "state" and "cell" in v:
                out[v["counter"]] = f"c{v['cell']}:{v['code']}"
    return out


def etats_journal(jt, premier, dernier):
    n = {}
    span = (dernier - premier) % (1 << 32)
    for c, t in jt.items():
        if (c - premier) % (1 << 32) <= span:
            n[t] = n.get(t, 0) + 1
    return n


def bilan_types(s):
    """Types d'un résumé fast-decode : lus, admis SIMULATION, NET."""
    out = []
    for t in s.get("types") or []:
        if not t.get("known", True):
            continue
        pertes = t.get("loss_pct")
        net = t.get("net_d5_kio_s") or 0.0
        k, p = t.get("residues") or 0, t.get("period") or 0
        plein = net * p / k if k else 0.0
        b4, l4 = t.get("blocks_4_markers", 0), t.get("lost_4_markers", 0)
        cp = cp_haute(l4, b4) if b4 else float("nan")
        lu = t.get("blocks_decoded", 0) > 0 and pertes is not None and pertes <= 10.0
        if not lu:
            adm = "non"
        elif b4 < 300:
            adm = "non jugeable"
        else:
            adm = "oui" if cp <= 0.02 else "non"
        out.append({
            "type": t["type"], "cellule": t["cell_px"], "code": t["code"],
            "etats_affiches": t.get("states_shown"), "blocs_affiches": t.get("blocks_shown"),
            "blocs_decodes": t.get("blocks_decoded"), "pertes_pct": pertes,
            "net_d5_kio_s": net, "net_plein_kio_s": plein, "debit_livre_kio_s": t.get("delivered_kio_s"),
            "blocs_4_marqueurs": b4, "perdus_4_marqueurs": l4, "cp95_haute": cp,
            "lu": lu, "admis_simulation": adm,
        })
    return out


def d_de(types, cle):
    lus = [t for t in types if (t["lu"] if cle == "lu" else t["admis_simulation"] == "oui")]
    d = sum(t["net_d5_kio_s"] for t in lus)
    m = max((t["net_plein_kio_s"] for t in lus), default=0.0)
    return d, (d / m if m else 0.0), [t["type"] for t in lus]


def f(v, n=1):
    return "-" if v is None or (isinstance(v, float) and math.isnan(v)) else f"{v:.{n}f}"


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    a = ap.parse_args()
    sys.stdout.reconfigure(newline="\n")
    w = a.work
    try:
        cfg = lire_json(os.path.join(w, "recepteurs.json"))
        jt = journal_types(os.path.join(w, "tx_txlog.jsonl"))
    except (OSError, ValueError) as e:
        print(f"entrée illisible : {e}", file=sys.stderr)
        return 2
    prog = cfg["programme"]
    predits = PREDITS.get(prog)
    taille = cfg["taille"]
    print(f"--- bilan de l'essai croisé FF1-H, programme {prog} ({cfg['texte']}) ; "
          f"SIMULATION : caméras synthétiques non calibrées, aucune mesure ---")
    print(f"fichier {taille} octets, SHA-256 {cfg['sha256']} ; écran {cfg['ecran']}, M = "
          f"{cfg['module']}, tenue {cfg['tenue']} ; {cfg['etats_emis']} états émis")
    recs = []
    for r in cfg["recepteurs"]:
        d = os.path.join(w, r["dossier"])
        s = resume(d, "dec_eq")
        if s is None:
            print(f"{r['nom']} : rapport du verdict absent", file=sys.stderr)
            return 2
        s0 = resume(d, "dec")
        sx = resume(d, "dec_xd")
        types = bilan_types(s)
        lu = d_de(types, "lu")
        adm = d_de(types, "adm")
        conc = None
        if s.get("banner_counters"):
            c0, c1 = s["banner_counters"]
            ej = etats_journal(jt, c0, c1)
            conc = all(abs((t["etats_affiches"] or 0) - ej.get(t["type"], 0)) <= 1 for t in types) \
                and all(ej.get(k, 0) <= 1 or any(t["type"] == k for t in types) for k in ej)
        gmi = None
        tr = os.path.join(d, "ff1run", "types_rejeu.csv")
        if os.path.exists(tr):
            with open(tr, encoding="utf-8", newline="") as fh:
                gmi = {x["type"]: float(x["gmi_bits"]) for x in csv.DictReader(fh)}
        recs.append({
            "nom": r["nom"], "capteur": r["capteur"], "echelle": r["echelle"], "flou": r["flou"],
            "secondes": r["secondes"], "statut": s["status"], "sha_ok": bool(s.get("sha_match")),
            "debit_fichier_kio_s": s.get("useful_kio_s"),
            "secondes_jusqu_au_fichier": s.get("seconds_useful_to_complete"),
            "etats_par_s": s.get("states_per_s"), "images": s.get("frames"),
            "images_verrouillees": s.get("frames_locked"), "images_bandeau": s.get("frames_banner"),
            "rangees_propres": rangees_propres(d, "dec_eq"), "epoques": s.get("epochs"),
            "conflits_type": s.get("type_conflicts"), "types": types,
            "D_lu": lu[0], "eta_lu": lu[1], "types_lus": lu[2],
            "D_admis": adm[0], "eta_admis": adm[1], "types_admis": adm[2],
            "sans_egaliseur": None if s0 is None else {
                "statut": s0["status"], "sha_ok": bool(s0.get("sha_match")),
                "D_lu": d_de(bilan_types(s0), "lu")[0], "eta_lu": d_de(bilan_types(s0), "lu")[1],
                "types_lus": d_de(bilan_types(s0), "lu")[2],
                "debit_fichier_kio_s": s0.get("useful_kio_s"),
                "secondes_jusqu_au_fichier": s0.get("seconds_useful_to_complete")},
            "exclude_densest": None if sx is None else {
                "statut": sx["status"], "secondes_jusqu_au_fichier": sx.get("seconds_useful_to_complete"),
                "debit_fichier_kio_s": sx.get("useful_kio_s")},
            "concordance_journal": conc, "gmi_ff1run": gmi,
        })
    ok = True
    motifs = []
    bilan_plages = {}
    for flou in sorted({r["flou"] for r in recs}):
        rr = sorted([r for r in recs if r["flou"] == flou], key=lambda r: -r["echelle"])
        print(f"\n== flou {flou} px ==")
        print("récepteur  capteur     échelle  statut      fichier Kio/s  en s   types lus (pertes ≤ 10 %)"
              "      D lus  η     D admis SIM  (sans égaliseur : statut, D lus)")
        for r in rr:
            se = r["sans_egaliseur"]
            print(f"{r['nom']:<10} {r['capteur']:<11} {r['echelle']:<7.4g}  {r['statut']:<11} "
                  f"{f(r['debit_fichier_kio_s']):>12}  {f(r['secondes_jusqu_au_fichier']):>5}  "
                  f"{','.join(r['types_lus']) or 'aucun':<30} {f(r['D_lu']):>7}  {f(r['eta_lu'], 2):<5} "
                  f"{f(r['D_admis']):>7}"
                  + (f"      ({se['statut']}, {f(se['D_lu'])})" if se else ""))
            for t in r["types"]:
                print(f"    {t['type']:<6} blocs {t['blocs_decodes']}/{t['blocs_affiches']} "
                      f"pertes {f(t['pertes_pct'], 2)} % ; NET D5 {f(t['net_d5_kio_s'])} Kio/s "
                      f"(plein temps {f(t['net_plein_kio_s'])}) ; 4 marqueurs {t['perdus_4_marqueurs']}"
                      f"/{t['blocs_4_marqueurs']} perdus, CP95 {f(t['cp95_haute'], 4)} ; admis SIM "
                      f"{t['admis_simulation']}")
            if r["gmi_ff1run"]:
                print("    GMI par type (ff1-run, rejeu en coset, prise " + r["nom"] + ") : "
                      + ", ".join(f"{k} {v:.4f}" for k, v in r["gmi_ff1run"].items()))
            if r["echelle"] < 0.2:
                n = r["images"] or 0
                print(f"    à {r['echelle']} : images verrouillées {r['images_verrouillees']}/{n}, "
                      f"avec bandeau {r['images_bandeau']}/{n}, rangées propres (moyenne des images "
                      f"verrouillées) {f(r['rangees_propres'], 3)}")
            if r["concordance_journal"] is False:
                ok = False
                motifs.append(f"{r['nom']} (flou {flou}) : types.csv ne concorde pas avec le journal")
        # Plage dynamique (D-k7), trois variantes : décodage du verdict (types lus, types admis
        # SIMULATION) et décodage sans égaliseur (types lus).
        variantes = (
            ("types lus", lambda r: (r["statut"], r["sha_ok"], r["D_lu"], r["eta_lu"])),
            ("types admis SIMULATION",
             lambda r: (r["statut"], r["sha_ok"], r["D_admis"], r["eta_admis"])),
            ("sans égaliseur, types lus",
             lambda r: (lambda x: (x["statut"], x["sha_ok"], x["D_lu"], x["eta_lu"]) if x
                        else ("NOT RUN", False, 0.0, 0.0))(r["sans_egaliseur"])),
        )
        plages = bilan_plages.setdefault(str(flou), {})
        for nomv, val in variantes:
            compte, rmin = True, None
            for r in rr:
                st, sha_ok, d_r, eta_r = val(r)
                c = (compte and st == "PASS" and sha_ok and d_r >= D_MIN
                     and eta_r >= ETA_MIN and taille >= F_MIN)
                compte = c
                if c:
                    rmin = r
            e1 = rr[0]
            d1 = val(e1)[2]
            if rmin is not None and d1 > 0:
                dmin = val(rmin)[2]
                p = d1 / dmin
                plein = next((t["net_plein_kio_s"] for t in e1["types"] if t["type"] == "c2:3"), None)
                s_cout = 1 - d1 / plein if plein else None
                plages[nomv] = {"P": p, "D_E1": d1, "r_min": rmin["nom"], "D_rmin": dmin,
                                "S": s_cout}
                print(f"plage dynamique SIMULATION ({nomv}) : P = D({e1['nom']}) / D({rmin['nom']}) = "
                      f"{f(d1)} / {f(dmin)} = {f(p, 1)} ; coût au plus fort S (au code affiché c2:3, pas NET*) = "
                      f"{f(100 * s_cout if s_cout is not None else None)} %")
            else:
                print(f"plage dynamique SIMULATION ({nomv}) : non calculable (aucun récepteur ne compte"
                      + ("" if taille >= F_MIN else " ; F < 2 chunks") + ")")
        # Critère de G en SIMULATION.
        par = {r["nom"]: r for r in rr}
        e1, e3 = par.get("E1"), par.get("E3")
        if e1 and e3:
            p2 = all(x["statut"] == "PASS" for x in (e1, e3))
            if prog == "G-A":
                a_, b_ = e3["debit_fichier_kio_s"], e1["debit_fichier_kio_s"]
                p4 = a_ is not None and b_ is not None and a_ <= 0.5 * b_
                t4 = f"débit de fichier E3 {f(a_)} ≤ ½ E1 {f(b_)}"
            else:
                p4 = e3["D_lu"] <= 0.5 * e1["D_lu"]
                t4 = f"D(E3) {f(e3['D_lu'])} ≤ ½ D(E1) {f(e1['D_lu'])}"
            xd = e3["exclude_densest"]
            p5 = bool(xd) and xd["statut"] == "PASS"
            print(f"critère de G (SIMULATION, Rév. e) : point 2 (E1 et E3 reconstruisent) "
                  f"{'oui' if p2 else 'NON'} ; point 4 ({t4}) {'oui' if p4 else 'NON'} ; point 5 "
                  f"(E3 --types exclude-densest : {xd['statut'] if xd else 'NOT RUN'}"
                  f"{', fichier en ' + f(xd['secondes_jusqu_au_fichier']) + ' s' if xd else ''}) "
                  f"{'oui' if p5 else 'NON'}")
            if not p5:
                ok = False
                motifs.append(f"condition 5 (E3, flou {flou})")
        for r in rr:
            if (predits is None or r["nom"] in predits) and not (r["statut"] == "PASS" and r["sha_ok"]):
                ok = False
                motifs.append(f"{r['nom']} (flou {flou}) prédit lecteur, statut {r['statut']}")
    with open(os.path.join(w, "bilan.json"), "w", encoding="utf-8", newline="\n") as fh:
        json.dump({"programme": prog, "recepteurs": recs, "plages": bilan_plages, "pass": ok,
                   "motifs": motifs}, fh,
                  ensure_ascii=False, indent=1)
    print("\nVERDICT (SIMULATION) :", "PASS" if ok else "FAIL" + " — " + " ; ".join(motifs))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
