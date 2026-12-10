#!/usr/bin/env python3
"""Analyse FIGÉE du volet A de la séance H (SHA-256 au registre) : classement de chaque essai, grandeur Q
censurée, séparation complète, rapport des médianes, borne de hasard sur les effectifs valides, verdict
mécanique. Bibliothèque standard seulement. Écrite AVANT toute mesure (2026-12-09).

Usage :
  python -I -B -X utf8 lab/tools/seanceH/analyse_H_A.py --classer DOSSIER_ESSAI --registre R
      une ligne « classe<TAB>Q » (Q vide si sans objet) ; utilisée par comparaison_A après chaque essai
  … --volet DOSSIER [DOSSIER…] --registre R [--variante courte|complete] [--json SORTIE]
      lit <DOSSIER>/essais.tsv de chaque bloc (reprise comprise : tous les essais comptés sont réunis),
      applique les règles du registre (volet_A.regles) et écrit tableau, comparaisons et verdicts
  … --mise-en-route DOSSIER --registre R
      résumé de la mise en route (ne compte pas) et application de la règle écrite de durée d'essai et de repli
  … --autotest
      rapports fabriqués (aucune mesure) : classement, censure, séparation, borne, verdicts ; code 0 si tout passe

Classes : reussi (Q = temps jusqu'au fichier), censure (mesuré, non reconstruit : Q = « > D »), degrade (compté
censuré dans SA configuration), jamais_vise (origine jamais atteinte : sans mesure, refait une fois par
comparaison_A), refuse (exemption de veille de la source de visée absente pour deux sources, ou configuration
refusée : arrête le bloc), technique (rapport absent ou incohérent : hors critère ; deux de suite dans une
configuration arrêtent le bloc). La visée perdue est PUBLIÉE, jamais excluante.
"""
import argparse
import csv
import json
import math
import os
import statistics
import sys
import tempfile

sys.dont_write_bytecode = True


def lire_json(p):
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def classer(d, regles, multi):
    """(classe, Q, détails) d'un essai d'après <d>/rapport.json."""
    D = float(regles["secondes"])
    p = os.path.join(d, "rapport.json")
    if not os.path.isfile(p):
        return "technique", None, {"motif": "rapport.json absent"}
    try:
        r = lire_json(p)
    except (OSError, ValueError):
        return "technique", None, {"motif": "rapport.json illisible"}
    v = r.get("visee") or {}
    b = (r.get("decodage") or {}).get("bilan") or {}
    m = r.get("mesures") or {}
    det = {"pertes_visee_s": v.get("pertes_visee_s"), "gels_s": v.get("gels_s"), "attente_visee_s": v.get("attente_visee_s"),
           "thermique_debut": m.get("thermique_debut"), "thermique_fin": m.get("thermique_fin"),
           "etat": r.get("etat"), "visee": v.get("etat"), "statut": b.get("statut")}
    if v.get("etat") == "jamais_visee":
        return "jamais_vise", None, det
    if multi and (v.get("veille_source_de_visee") or {}).get("exemptee") is not True:
        det["motif"] = "source de visée non exemptée de veille"
        return "refuse", None, det
    if r.get("etat") == "degrade":
        return "degrade", None, det
    if v.get("etat") != "visee" or r.get("etat") not in ("termine", "echec"):
        det["motif"] = f"état {r.get('etat')}, visée {v.get('etat')}"
        return "technique", None, det
    tf = v.get("temps_jusqu_au_fichier_s")
    if b.get("statut") == "PASS" and r.get("etat") == "termine":
        if tf is None or not 0 < float(tf) <= D + 1.0:
            det["motif"] = f"PASS sans temps jusqu'au fichier valable ({tf})"
            return "technique", None, det
        return "reussi", float(tf), det
    return "censure", None, det


def q_num(classe, q, D):
    """Valeur numérique de Q pour la médiane et le rang : censuré et dégradé comptent D (ex aequo)."""
    if classe == "reussi":
        return q
    if classe in ("censure", "degrade"):
        return float(D)
    return None


def borne_comparaison(n, m):
    """Probabilité, sous l'échange (aucune différence réelle), d'une séparation complète dans un sens ou dans
    l'autre : 2 / C(n + m, n) (CALCUL)."""
    return 2.0 / math.comb(n + m, n)


def comparer(qx, qy, D, seuil, nmin):
    """qx, qy : listes de (classe, q). Rend un dict : effectifs, médianes, rapport, séparation, sens, borne."""
    x = [q_num(c, q, D) for c, q in qx]
    y = [q_num(c, q, D) for c, q in qy]
    x = [v for v in x if v is not None]
    y = [v for v in y if v is not None]
    out = {"n_X": len(x), "n_Y": len(y), "Q_X": sorted(x), "Q_Y": sorted(y)}
    if len(x) < nmin or len(y) < nmin:
        out.update({"resultat": "non concluant", "raison": f"effectifs valides {len(x)} et {len(y)} < {nmin}"})
        return out
    mx, my = statistics.median(x), statistics.median(y)
    # Séparation : strictement, et jamais entre deux censurés (ex aequo à D).
    sep_x = max(x) < min(y) and max(x) < D
    sep_y = max(y) < min(x) and max(y) < D
    out.update({"mediane_X": mx, "mediane_Y": my, "rapport_Y_sur_X": my / mx, "separation_X_plus_rapide": sep_x,
                "separation_Y_plus_rapide": sep_y, "borne_hasard": borne_comparaison(len(x), len(y))})
    if sep_x and my / mx >= seuil:
        out["resultat"] = "X plus rapide"
    elif sep_y and mx / my >= seuil:
        out["resultat"] = "Y plus rapide"
    else:
        out["resultat"] = "aucune différence établie"
    return out


def charger_essais(dossiers):
    lignes = []
    for d in dossiers:
        p = os.path.join(d, "essais.tsv")
        if not os.path.isfile(p):
            continue
        with open(p, encoding="utf-8", newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                row["_dossier"] = d
                lignes.append(row)
    return lignes


def volet(dossiers, reg, variante):
    va = reg["volet_A"]
    regles = va["regles"]
    D, seuil, nmin, bmax = float(regles["secondes"]), float(regles["seuil_rapport"]), int(regles["effectif_minimum"]), \
        float(regles["seuil_borne_famille"])
    essais = charger_essais(dossiers)
    par_cfg = {}
    tableau = []
    for e in essais:
        if e.get("compte") != "oui":
            tableau.append((e, e.get("classe"), None, "non compté (" + e.get("compte", "?") + ")"))
            continue
        cfg = e["config"]
        multi = "," in va["configurations"][cfg]["capteurs"]
        c, q, det = classer(os.path.join(e["_dossier"], e["id"]), regles, multi)
        par_cfg.setdefault(cfg, []).append((c, q))
        tableau.append((e, c, q, det))
    comps = []
    for nom, cp in va["comparaisons"].items():
        if cp.get("variantes") and variante not in cp["variantes"]:
            continue
        if cp["X"] not in par_cfg and cp["Y"] not in par_cfg:
            continue
        r = comparer(par_cfg.get(cp["X"], []), par_cfg.get(cp["Y"], []), D, seuil, nmin)
        r.update({"nom": nom, "X": cp["X"], "Y": cp["Y"], "decisive": cp.get("decisive", True)})
        comps.append(r)
    famille = sum(c.get("borne_hasard", 0) for c in comps if c["decisive"] and "borne_hasard" in c)
    for c in comps:
        if c["resultat"] in ("X plus rapide", "Y plus rapide"):
            c["verdict"] = ("montré (cette séance)" if famille <= bmax else "indication (borne de hasard "
                            f"{famille:.3f} > {bmax})")
        else:
            c["verdict"] = c["resultat"]
    return {"essais": [{"id": e.get("id"), "config": e.get("config"), "bloc": e.get("bloc"), "compte": e.get("compte"),
                        "classe": c, "Q": q, "details": det} for e, c, q, det in tableau],
            "effectifs": {k: {cl: sum(1 for c, _ in v if c == cl) for cl in
                              ("reussi", "censure", "degrade", "jamais_vise", "refuse", "technique")} for k, v in par_cfg.items()},
            "comparaisons": comps, "borne_famille": famille, "D": D, "seuil_rapport": seuil}


def imprimer(res):
    print(f"Volet A : Q en s (censuré à {res['D']:g} s : « > D »), règles du registre ; aucune autre analyse ne conclut.")
    print("essai | config | bloc | compté | classe | Q | pertes de visée s | gels s | thermique")
    for e in res["essais"]:
        det = e["details"] if isinstance(e["details"], dict) else {}
        q = "-" if e["Q"] is None else (f"{e['Q']:.2f}" if e["classe"] == "reussi" else "")
        if e["classe"] in ("censure", "degrade"):
            q = f"> {res['D']:g}"
        print(f"{e['id']} | {e['config']} | {e['bloc']} | {e['compte']} | {e['classe']} | {q} | {det.get('pertes_visee_s', '-')} | "
              f"{det.get('gels_s', '-')} | {det.get('thermique_debut', '-')}→{det.get('thermique_fin', '-')}")
    print("Effectifs par configuration :", json.dumps(res["effectifs"], ensure_ascii=False))
    for c in res["comparaisons"]:
        print(f"Comparaison {c['nom']} ({'décisive' if c['decisive'] else 'publiée'}) : X = {c['X']}, Y = {c['Y']} ; "
              f"n = {c['n_X']} contre {c['n_Y']} ; " + (f"médianes {c['mediane_X']:.2f} / {c['mediane_Y']:.2f} s, rapport Y/X "
              f"{c['rapport_Y_sur_X']:.3f}, borne de hasard {c['borne_hasard']:.3f} ; " if "mediane_X" in c else "")
              + f"verdict : {c['verdict']}" + (f" ({c['raison']})" if c.get("raison") else ""))
    print(f"Borne de hasard de la famille des comparaisons décisives (CALCUL, somme des 2 / C(n + m, n)) : {res['borne_famille']:.3f}")


def mise_en_route(d, reg):
    va = reg["volet_A"]
    regles = va["regles"]
    essais = charger_essais([d])
    res = []
    for e in essais:
        cfg = e["config"]
        if cfg == "capture":
            p = os.path.join(d, e["id"], "rapport.json")
            ok = os.path.isfile(p) and lire_json(p).get("etat") == "termine" and lire_json(p).get("plan_tenu") is True
            res.append((e["id"], cfg, "tenue" if ok else "NON tenue", None))
            continue
        multi = "," in va["configurations"][cfg]["capteurs"]
        c, q, det = classer(os.path.join(d, e["id"]), regles, multi)
        res.append((e["id"], cfg, c, q))
    for i, cfg, c, q in res:
        print(f"mise en route (NE COMPTE PAS) : {i} | {cfg} | {c} | {'-' if q is None else f'{q:.2f} s'}")
    cap = [c for _, cfg, c, _ in res if cfg == "capture"]
    m = [c for _, cfg, c, _ in res if cfg == "M"]
    repli = (not cap or cap[0] != "tenue") or any(c in ("refuse", "degrade", "technique") for c in m)
    ref = "S" if repli else "R"
    qr = [q for _, cfg, c, q in res if cfg == ref and c == "reussi"]
    rd = regles["regle_duree"]
    duree = rd["longue"] if (not qr or qr[0] > rd["seuil_R_s"]) else rd["normale"]
    print(f"règle écrite : combinaison 3840 × 2160 + 1920 × 1080 "
          f"{'REFUSÉE ou instable : REPLI, bloc compté « secondaire » (bloc_A = repli)' if repli else 'tenue : bloc compté « principal » (bloc_A = principal)'} ; "
          f"durée d'essai D = {duree} s (duree_mesure_A) : référence {ref} "
          f"{'non reconstruite (ou absente)' if not qr else f'reconstruite en {qr[0]:.1f} s'}, seuil {rd['seuil_R_s']} s")
    print("Ces essais NE COMPTENT PAS ; un échec technique de la mise en route (rapport absent, refus, redémarrage) : volet A non lancé, volet B seul.")
    return 0


# --- Autotest (rapports fabriqués, aucune mesure) --------------------------------------------------------------
def _rapport(d, etat="termine", visee="visee", statut="PASS", tf=20.0, exempt=True, pertes=0.0):
    os.makedirs(d, exist_ok=True)
    r = {"etat": etat, "plan_tenu": etat == "termine",
         "visee": {"etat": visee, "temps_jusqu_au_fichier_s": tf, "pertes_visee_s": pertes,
                   "veille_source_de_visee": {"exemptee": exempt}},
         "decodage": {"bilan": {"statut": statut}}, "mesures": {"thermique_debut": 1, "thermique_fin": 2}}
    with open(os.path.join(d, "rapport.json"), "w", encoding="utf-8") as f:
        json.dump(r, f)


def autotest():
    reg = {"volet_A": {
        "configurations": {"R": {"capteurs": "1"}, "M": {"capteurs": "0,1"}},
        "comparaisons": {"principale": {"X": "M", "Y": "R", "decisive": True}},
        "regles": {"secondes": 40, "seuil_rapport": 1.15, "effectif_minimum": 3, "seuil_borne_famille": 0.06,
                   "regle_duree": {"seuil_R_s": 30, "normale": 40, "longue": 60}}}}
    regles = reg["volet_A"]["regles"]
    echecs = []

    def ok(cond, lib):
        if not cond:
            echecs.append(lib)
        print(("   réussi : " if cond else "   ÉCHEC : ") + lib)

    with tempfile.TemporaryDirectory() as t:
        _rapport(os.path.join(t, "a"))
        ok(classer(os.path.join(t, "a"), regles, False)[:2] == ("reussi", 20.0), "réussi : Q = temps jusqu'au fichier")
        _rapport(os.path.join(t, "b"), statut="INCOMPLETE", tf=None)
        ok(classer(os.path.join(t, "b"), regles, False)[0] == "censure", "non reconstruit : censuré")
        _rapport(os.path.join(t, "c"), visee="jamais_visee", tf=None)
        ok(classer(os.path.join(t, "c"), regles, False)[0] == "jamais_vise", "jamais visé : sans mesure")
        _rapport(os.path.join(t, "d"), exempt=False)
        ok(classer(os.path.join(t, "d"), regles, True)[0] == "refuse", "deux sources sans exemption : refusé")
        ok(classer(os.path.join(t, "d"), regles, False)[0] == "reussi", "une source : exemption sans objet")
        _rapport(os.path.join(t, "e"), etat="degrade")
        ok(classer(os.path.join(t, "e"), regles, True)[0] == "degrade", "dégradé")
        ok(classer(os.path.join(t, "zz"), regles, True)[0] == "technique", "rapport absent : technique")
        _rapport(os.path.join(t, "f"), pertes=30.0, tf=35.0)
        ok(classer(os.path.join(t, "f"), regles, False)[0] == "reussi", "visée perdue : publiée, jamais excluante")
        # Comparaisons.
        R = [("reussi", v) for v in (20, 22, 24, 26)]
        M = [("reussi", v) for v in (15, 16, 17, 18)]
        c = comparer(M, R, 40, 1.15, 3)
        ok(c["resultat"] == "X plus rapide" and abs(c["borne_hasard"] - 2 / 70) < 1e-12, "4 contre 4 séparés, rapport 1,40")
        c = comparer([("reussi", v) for v in (19, 19.5, 19.8, 19.9)], [("reussi", v) for v in (20, 20.5, 21, 21.5)], 40, 1.15, 3)
        ok(c["resultat"] == "aucune différence établie", "séparés mais rapport < 1,15 : aucune différence")
        c = comparer(M[:3] + [("censure", None)], R, 40, 1.15, 3)
        ok(c["resultat"] == "aucune différence établie", "un censuré dans X : pas de séparation")
        c = comparer(M, R[:3] + [("degrade", None)], 40, 1.15, 3)
        ok(c["resultat"] == "X plus rapide", "dégradé de Y compté censuré : séparation tenue")
        c = comparer([("censure", None)] * 4, [("censure", None)] * 4, 40, 1.15, 3)
        ok(c["resultat"] == "aucune différence établie", "tous censurés : ex aequo")
        c = comparer(M[:2] + [("jamais_vise", None), ("technique", None)], R, 40, 1.15, 3)
        ok(c["resultat"] == "non concluant", "2 valides : non concluant")
        ok(abs(borne_comparaison(4, 3) - 2 / 35) < 1e-12 and abs(borne_comparaison(3, 3) - 0.1) < 1e-12, "bornes 4-3 et 3-3")
        # Volet entier : essais.tsv, reprise réunie, borne de famille.
        b1, b2 = os.path.join(t, "bloc"), os.path.join(t, "bloc-bis")
        for b, rows in ((b1, [("R", 20), ("M", 15), ("M", 16), ("R", 22), ("R", 24)]), (b2, [("M", 17), ("M", 18), ("R", 26)])):
            os.makedirs(b)
            with open(os.path.join(b, "essais.tsv"), "w", encoding="utf-8") as f:
                f.write("ordre\tbloc\tconfig\tid\tcompte\tclasse\n")
                for i, (cfg, q) in enumerate(rows, 1):
                    _rapport(os.path.join(b, f"e{i}"), tf=q)
                    f.write(f"{i}\tprincipal\t{cfg}\te{i}\toui\t-\n")
        res = volet([b1, b2], reg, "courte")
        cp = res["comparaisons"][0]
        ok(cp["n_X"] == 4 and cp["n_Y"] == 4 and cp["verdict"] == "montré (cette séance)", "reprise réunie : 4 contre 4, montré")
        res = volet([b1], reg, "courte")
        ok(res["comparaisons"][0]["verdict"] == "non concluant", "bloc interrompu seul : non concluant (2 M valides)")
    print(f"autotest : {'tout passe' if not echecs else str(len(echecs)) + ' échec(s)'} ; code {1 if echecs else 0}")
    return 1 if echecs else 0


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    ap = argparse.ArgumentParser(description="Analyse figée du volet A de la séance H")
    ap.add_argument("--classer")
    ap.add_argument("--volet", nargs="+")
    ap.add_argument("--mise-en-route")
    ap.add_argument("--registre")
    ap.add_argument("--variante", default="courte", choices=("courte", "complete"))
    ap.add_argument("--config")
    ap.add_argument("--json")
    ap.add_argument("--autotest", action="store_true")
    o = ap.parse_args()
    if o.autotest:
        return autotest()
    if not o.registre:
        print("--registre exigé ; code 2")
        return 2
    reg = lire_json(o.registre)
    if o.classer:
        multi = bool(o.config) and "," in reg["volet_A"]["configurations"][o.config]["capteurs"]
        c, q, _ = classer(o.classer, reg["volet_A"]["regles"], multi)
        print(f"{c}\t{'' if q is None else q}")
        return 0
    if o.mise_en_route:
        return mise_en_route(o.mise_en_route, reg)
    if o.volet:
        res = volet(o.volet, reg, o.variante)
        imprimer(res)
        if o.json:
            with open(o.json, "w", encoding="utf-8", newline="\n") as f:
                json.dump(res, f, ensure_ascii=False, indent=1)
        return 0
    ap.print_usage()
    return 2


if __name__ == "__main__":
    sys.exit(main())
