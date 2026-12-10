#!/usr/bin/env python3
"""Analyse FIGÉE du volet A de la séance H (SHA-256 au registre) : classement de chaque essai, deux chronomètres
(Q : depuis l'origine de la session de mesure, CRITÈRE ; Q_total : temps total utilisateur, INFORMATION),
séparation complète, réduction du temps médian, borne de hasard sur les effectifs valides, verdict mécanique,
grandeurs secondaires publiées hors critère. Bibliothèque standard seulement. Écrite AVANT toute mesure
(2026-12-09, critère et chronomètres mis à jour le 2026-12-10 selon les décisions du propriétaire).

Usage :
  python -I -B -X utf8 lab/tools/seanceH/analyse_H_A.py --classer DOSSIER_ESSAI --registre R [--config C]
      une ligne « classe<TAB>Q » (Q vide si sans objet) ; utilisée par comparaison_A après chaque essai
  … --volet DOSSIER [DOSSIER…] --registre R [--variante courte|complete] [--json SORTIE]
      lit <DOSSIER>/essais.tsv de chaque bloc (reprise comprise : tous les essais comptés sont réunis),
      applique les règles du registre (volet_A.regles, volet_A.critere) et écrit tableau, comparaisons, verdicts
  … --mise-en-route DOSSIER --registre R
      résumé de la mise en route (ne compte pas) et application de la règle écrite de durée d'essai et de repli
  … --autotest
      rapports fabriqués (aucune mesure) ; code 0 si tout passe

Classes : reussi (Q = temps jusqu'au fichier), censure (mesuré, non reconstruit : Q = « > D »), degrade (compté
censuré dans SA configuration), jamais_vise (origine jamais atteinte : sans mesure, refait une fois par
comparaison_A), refuse (exemption de veille absente pour deux sources, ou configuration refusée : arrête le
bloc), technique (rapport absent ou incohérent : hors critère). La visée perdue est PUBLIÉE, jamais excluante.
Critère : X plus rapide si séparation complète (aucun censuré dans X) ET médiane(X) ≤ (1 − r) × médiane(Y),
r = regles.reduction_mediane_min (0,15 : réduction du temps médian d'au moins 15 %).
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
SYMBOLE_OCTETS = 256      # ManifestV1::SYMBOL_SIZE


def lire_json(p):
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def num(v):
    try:
        return None if v is None else float(v)
    except (TypeError, ValueError):
        return None


def derniere_ligne_json(p, cle):
    """Dernière ligne JSON d'un fichier JSONL qui porte la clé (trace native, trace de l'application)."""
    if not os.path.isfile(p):
        return None
    dernier = None
    with open(p, encoding="utf-8", errors="replace") as f:
        for ln in f:
            if cle in ln:
                try:
                    o = json.loads(ln)
                except ValueError:
                    continue
                if cle in o:
                    dernier = o
    return dernier


def thermique_pendant(p):
    """Statut thermique maximal relevé chaque seconde dans trace.jsonl (champ thermique.statut), sinon None."""
    if not os.path.isfile(p):
        return None
    m = None
    with open(p, encoding="utf-8", errors="replace") as f:
        for ln in f:
            if '"thermique"' not in ln:
                continue
            try:
                o = json.loads(ln)
            except ValueError:
                continue
            s = num(((o.get("mesures") or o).get("thermique") or {}).get("statut"))
            if s is not None:
                m = s if m is None else max(m, s)
    return m


def secondaires(d, r):
    """Grandeurs secondaires d'un essai (publiées, hors critère) ; None quand la pièce manque."""
    dec = (r or {}).get("decodage") or {}
    fin = dec.get("final") or {}
    g = fin.get("global") or {}
    v = (r or {}).get("visee") or {}
    m = (r or {}).get("mesures") or {}
    sd = num(g.get("symboles_distincts"))
    out = {"octets_prouves": num(g.get("octets_prouves")), "symboles_distincts": sd,
           "octets_uniques_recus": None if sd is None else sd * SYMBOLE_OCTETS,
           "thermique_debut": m.get("thermique_debut"), "thermique_fin": m.get("thermique_fin"),
           "marge_10s_debut": m.get("marge_thermique_10s_debut"), "marge_10s_fin": m.get("marge_thermique_10s_fin"),
           "thermique_max_pendant": thermique_pendant(os.path.join(d, "trace.jsonl")),
           "gels_visee_s": v.get("gels_s"), "pertes_visee_s": v.get("pertes_visee_s"), "sources": []}
    at = os.path.join(d, "attente_thermique.json")
    if os.path.isfile(at):
        try:
            a = lire_json(at)
            out.update({"thermique_avant": a.get("statut_thermique"), "attente_thermique_s": a.get("attente_s"),
                        "thermique_depasse": a.get("depasse")})
        except (OSError, ValueError):
            pass
    tn = derniere_ligne_json(os.path.join(d, "trace_natif.jsonl"), "sources") or {}
    tsrc = {s.get("index"): s for s in tn.get("sources") or [] if isinstance(s, dict)}
    for s in fin.get("sources") or []:
        i = s.get("source")
        c = ((tsrc.get(i) or {}).get("pipeline") or {}).get("counters") or {}
        lat = s.get("latences_ms") or {}
        gel = s.get("gels") or {}
        out["sources"].append({
            "source": i, "symboles_exclusifs": s.get("symboles_exclusifs"), "symboles_partages": s.get("symboles_partages"),
            "etats_exclusifs": s.get("etats_exclusifs"), "symboles_premiers_arrives": s.get("symboles_premiers_arrives"),
            "refus_file_pleine": s.get("refus_file_pleine"), "etats_perdus": s.get("etats_perdus"),
            "jamais_vus": s.get("jamais_vus"), "jamais_vus_sans_bandeau": s.get("jamais_vus_sans_bandeau"),
            "jamais_vus_entre_etats_vus": s.get("jamais_vus_entre_etats_vus"),
            "jamais_vus_pendant_veille": s.get("jamais_vus_pendant_veille"),
            "images_ignorees_veille": s.get("images_ignorees_veille"),
            "gels_nombre": gel.get("count") if isinstance(gel, dict) else None,
            "gels_total_ms": gel.get("total_ms") if isinstance(gel, dict) else None,
            "attente_file_entree_p95_ms": (lat.get("input_wait") or {}).get("p95") if isinstance(lat, dict) else None,
            "attente_verrou_front_p95_ms": (lat.get("front_lock_wait") or {}).get("p95") if isinstance(lat, dict) else None,
            # Trace native seulement (absents de rapport.json).
            "images_evincees": c.get("evicted_predicted_covered"),
            "etats_abandonnes": (None if not c else sum(c.get(k) or 0 for k in
                                 ("abandoned_epoch", "abandoned_before_calibration", "abandoned_before_ldpc"))),
            "etats_ldpc_plafonnes": c.get("ldpc_capped_states")})
    return out


def classer(d, regles, multi):
    """(classe, Q, détails) d'un essai d'après <d>/rapport.json ; détails : Q_total, secondaires."""
    D = float(regles["secondes"])
    p = os.path.join(d, "rapport.json")
    if not os.path.isfile(p):
        return "technique", None, {"motif": "rapport.json absent", "Q_total": None}
    try:
        r = lire_json(p)
    except (OSError, ValueError):
        return "technique", None, {"motif": "rapport.json illisible", "Q_total": None}
    v = r.get("visee") or {}
    b = (r.get("decodage") or {}).get("bilan") or {}
    det = {"etat": r.get("etat"), "visee": v.get("etat"), "statut": b.get("statut"),
           "attente_visee_s": v.get("attente_visee_s"), "secondaires": secondaires(d, r), "Q_total": None}
    # Temps total utilisateur (origine : LANCEMENT de l'essai, t0 de l'horloge d'essai) : origine_s + Q, origine_s
    # étant sur cette horloge ; composantes publiées : lancement → caméra prête (debut_capture_s, dont
    # premiere_image_ms), attente de visée, bascule, Q.
    att, o, dep = num(v.get("attente_visee_s")), num(v.get("origine_s")), num(v.get("depart_s"))
    avant = None if o is None else round(o, 3)
    pi = r.get("premiere_image_ms")
    det["composantes"] = {"lancement_a_camera_prete_s": num(r.get("debut_capture_s")),
                          "premiere_image_ms": pi[0] if isinstance(pi, list) and pi else num(pi),
                          "attente_visee_s": att, "bascule_s": None if o is None or dep is None else round(o - dep, 3)}
    # Règle UNIQUE (registre → volet_A.regles.classes ; relecture K2, K3, K9), en intention de traiter : dès que
    # l'origine est atteinte, l'essai compte pour SA configuration ; reconstruit au SHA-256 attendu dans D : réussi ;
    # tout le reste (non reconstruit, reconstruit après D pendant la vidange, état « echec » quel qu'en soit le motif,
    # dégradé) : censuré. Aucun essai mesuré n'est retiré parce qu'il est lent ou en erreur.
    erreurs = " ".join(map(str, r.get("erreurs") or []))
    if v.get("etat") == "jamais_visee":
        return "jamais_vise", None, det
    if r.get("etat") == "degrade":                      # avant le refus (K9) : repli ou source perdue = censuré
        det["Q_total"] = None if avant is None else ("censure", round(avant + D, 3))
        return "degrade", None, det
    if "budget de fils dépassé" in erreurs or "refusée" in erreurs:
        det["motif"] = "configuration refusée à l'ouverture (budget de fils, combinaison)"
        return "refuse", None, det
    if multi and (v.get("veille_source_de_visee") or {}).get("exemptee") is not True:
        det["motif"] = "source de visée non exemptée de veille"
        return "refuse", None, det
    if v.get("etat") != "visee" or o is None:
        det["motif"] = f"origine non atteinte sans « jamais visé » (état {r.get('etat')}, visée {v.get('etat')})"
        return "technique", None, det
    tf = num(v.get("temps_jusqu_au_fichier_s"))
    det["temps_jusqu_au_fichier_s"] = tf
    conforme = b.get("statut") == "PASS" and b.get("conforme_attendu") is not False
    if conforme and tf is None:
        det["motif"] = "PASS sans temps jusqu'au fichier"
        return "technique", None, det
    if conforme and 0 < tf <= D:
        det["Q_total"] = None if avant is None else ("reussi", round(avant + tf, 3))
        return "reussi", tf, det
    if conforme:
        det["motif"] = f"reconstruit après D ({tf:.2f} s > {D:g} s) : censuré, temps publié"
    elif r.get("etat") == "echec":
        det["motif"] = "état « echec » sans fichier conforme : censuré (erreurs publiées)"
    det["Q_total"] = None if avant is None else ("censure", round(avant + D, 3))
    return "censure", None, det


def valeur(classe, q, D):
    """(valeur numérique, censurée ?) pour Q : censuré et dégradé comptent D ; sans mesure : None."""
    if classe == "reussi":
        return (q, False)
    if classe in ("censure", "degrade"):
        return (float(D), True)
    return None


def borne_comparaison(n, m):
    """Probabilité, sous l'échange (aucune différence réelle), d'une séparation complète dans un sens ou dans
    l'autre : 2 / C(n + m, n) (CALCUL)."""
    return 2.0 / math.comb(n + m, n)


def comparer(vx, vy, reduction, nmin):
    """vx, vy : listes de (valeur, censurée) valides. X plus rapide si séparation complète (aucun censuré dans X)
    et médiane(X) ≤ (1 − reduction) × médiane(Y)."""
    out = {"n_X": len(vx), "n_Y": len(vy), "Q_X": sorted(v for v, _ in vx), "Q_Y": sorted(v for v, _ in vy)}
    if len(vx) < nmin or len(vy) < nmin:
        out.update({"resultat": "non concluant", "raison": f"effectifs valides {len(vx)} et {len(vy)} < {nmin}"})
        return out
    x, y = [v for v, _ in vx], [v for v, _ in vy]
    mx, my = statistics.median(x), statistics.median(y)
    sep_x = not any(c for _, c in vx) and max(x) < min(y)
    sep_y = not any(c for _, c in vy) and max(y) < min(x)
    out.update({"mediane_X": mx, "mediane_Y": my, "reduction_X_sur_Y": 1 - mx / my, "separation_X_plus_rapide": sep_x,
                "separation_Y_plus_rapide": sep_y, "borne_hasard": borne_comparaison(len(x), len(y))})
    if sep_x and mx <= (1 - reduction) * my:
        out["resultat"] = "X plus rapide"
    elif sep_y and my <= (1 - reduction) * mx:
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


def blocs_oublies(dossiers):
    """Blocs du volet A de la séance (dossiers frères « volet_A-* » qui ont un essais.tsv) NON passés à l'analyse."""
    donnes = {os.path.normcase(os.path.abspath(d)) for d in dossiers}
    out = []
    for parent in {os.path.dirname(os.path.abspath(d)) for d in dossiers}:
        for n in sorted(os.listdir(parent)):
            q = os.path.join(parent, n)
            if n.startswith("volet_A-") and os.path.isfile(os.path.join(q, "essais.tsv")) \
                    and os.path.normcase(os.path.abspath(q)) not in donnes:
                out.append(q)
    return out


def volet(dossiers, reg, variante):
    oublies = blocs_oublies(dossiers)
    if oublies:
        raise ValueError("une seule analyse, une seule famille (relecture K4) : passer TOUS les blocs de la séance ; "
                         "oubliés : " + ", ".join(os.path.basename(x) for x in oublies))
    va = reg["volet_A"]
    regles = va["regles"]
    D, red, nmin, bmax = float(regles["secondes"]), float(regles["reduction_mediane_min"]), int(regles["effectif_minimum"]), \
        float(regles["seuil_borne_famille"])
    par_cfg, par_cfg_total, tableau = {}, {}, []
    for e in charger_essais(dossiers):
        if e.get("compte") != "oui":
            tableau.append((e, e.get("classe"), None, {"motif": "non compté (" + e.get("compte", "?") + ")"}))
            continue
        cfg = e["config"]
        multi = "," in va["configurations"][cfg]["capteurs"]
        c, q, det = classer(os.path.join(e["_dossier"], e["id"]), regles, multi)
        v = valeur(c, q, D)
        if v is not None:
            par_cfg.setdefault(cfg, []).append(v)
            qt = det.get("Q_total")
            if qt is not None:
                par_cfg_total.setdefault(cfg, []).append((qt[1], qt[0] != "reussi"))
        par_cfg.setdefault(cfg, par_cfg.get(cfg, []))
        tableau.append((e, c, q, det))
    comps = []
    for chrono, donnees in (("Q", par_cfg), ("Q_total", par_cfg_total)):
        for nom, cp in (va.get("critere", {}).get("comparaisons") or va.get("comparaisons") or {}).items():
            if cp["X"] not in par_cfg and cp["Y"] not in par_cfg:
                continue
            r = comparer(donnees.get(cp["X"], []), donnees.get(cp["Y"], []), red, nmin)
            r.update({"nom": nom, "chronometre": chrono, "X": cp["X"], "Y": cp["Y"],
                      "decisive": bool(cp.get("decisive", True)) and chrono == "Q"})
            comps.append(r)
    famille = sum(c.get("borne_hasard", 0) for c in comps if c["decisive"] and "borne_hasard" in c)
    for c in comps:
        if c["resultat"] in ("X plus rapide", "Y plus rapide"):
            c["verdict"] = ("montré (cette séance)" if famille <= bmax else f"indication (borne de hasard {famille:.3f} > {bmax})")
            if not c["decisive"]:
                c["verdict"] += ", INFORMATION seulement (chronomètre total)"
        else:
            c["verdict"] = c["resultat"]
    return {"essais": [{"id": e.get("id"), "config": e.get("config"), "bloc": e.get("bloc"), "compte": e.get("compte"),
                        "classe": c, "Q": q, "details": det} for e, c, q, det in tableau],
            "effectifs": {k: len(v) for k, v in par_cfg.items()}, "comparaisons": comps, "borne_famille": famille,
            "D": D, "reduction_mediane_min": red}


def f(v, nd=1):
    if v is None:
        return "-"
    if isinstance(v, float):
        return f"{v:.{nd}f}"
    return str(v)


def imprimer(res):
    D = res["D"]
    print(f"Volet A : Q (critère, depuis l'origine) et Q_total (information, temps total utilisateur), censure à D = {D:g} s ; "
          f"critère : séparation complète et réduction du temps médian ≥ {res['reduction_mediane_min'] * 100:g} %.")
    print("essai | config | compté | classe | Q s | Q_total s | octets prouvés | symboles distincts | octets uniques reçus | "
          "pertes visée s | gels visée s | thermique avant / début / max pendant / fin | attente thermique s")
    for e in res["essais"]:
        det = e["details"] if isinstance(e["details"], dict) else {}
        s = det.get("secondaires") or {}
        q = f(e["Q"], 2) if e["classe"] == "reussi" else (f"> {D:g}" if e["classe"] in ("censure", "degrade") else "-")
        qt = det.get("Q_total")
        qt = "-" if not qt else (f"{qt[1]:.2f}" if qt[0] == "reussi" else f"> {qt[1]:.1f}")
        k = det.get("composantes") or {}
        qt += (f" (lancement → caméra prête {f(k.get('lancement_a_camera_prete_s'), 2)}, dont première image "
               f"{f(k.get('premiere_image_ms'), 0)} ms ; attente de visée {f(k.get('attente_visee_s'), 2)} ; bascule {f(k.get('bascule_s'), 2)})")
        print(f"{e['id']} | {e['config']} | {e['compte']} | {e['classe']} | {q} | {qt} | {f(s.get('octets_prouves'), 0)} | "
              f"{f(s.get('symboles_distincts'), 0)} | {f(s.get('octets_uniques_recus'), 0)} | {f(s.get('pertes_visee_s'))} | "
              f"{f(s.get('gels_visee_s'))} | {f(s.get('thermique_avant'))} / {f(s.get('thermique_debut'))} / "
              f"{f(s.get('thermique_max_pendant'))} / {f(s.get('thermique_fin'))} | {f(s.get('attente_thermique_s'))}")
        for so in s.get("sources") or []:
            print(f"      source {so['source']} : symboles exclusifs {f(so['symboles_exclusifs'], 0)}, partagés {f(so['symboles_partages'], 0)} ; "
                  f"refus file pleine {f(so['refus_file_pleine'], 0)}, images évincées {f(so['images_evincees'], 0)}, états abandonnés "
                  f"{f(so['etats_abandonnes'], 0)}, perdus {f(so['etats_perdus'], 0)}, LDPC plafonnés {f(so['etats_ldpc_plafonnes'], 0)} ; "
                  f"jamais vus {f(so['jamais_vus'], 0)} (sans bandeau {f(so['jamais_vus_sans_bandeau'], 0)}, entre états vus "
                  f"{f(so['jamais_vus_entre_etats_vus'], 0)}, veille {f(so['jamais_vus_pendant_veille'], 0)}) ; gels {f(so['gels_nombre'], 0)} "
                  f"({f(so['gels_total_ms'], 0)} ms) ; attente file p95 {f(so['attente_file_entree_p95_ms'])} ms, verrou du front p95 "
                  f"{f(so['attente_verrou_front_p95_ms'])} ms")
    print("Effectifs valides par configuration :", json.dumps(res["effectifs"], ensure_ascii=False))
    for c in res["comparaisons"]:
        print(f"Comparaison {c['nom']} sur {c['chronometre']} ({'DÉCISIVE' if c['decisive'] else 'information'}) : X = {c['X']}, Y = {c['Y']} ; "
              f"n = {c['n_X']} contre {c['n_Y']} ; " + (f"médianes {c['mediane_X']:.2f} / {c['mediane_Y']:.2f} s, réduction de X "
              f"{c['reduction_X_sur_Y'] * 100:.1f} %, borne de hasard {c['borne_hasard']:.3f} ; " if "mediane_X" in c else "")
              + f"verdict : {c['verdict']}" + (f" ({c['raison']})" if c.get("raison") else ""))
    print(f"Borne de hasard de la famille des comparaisons décisives (CALCUL, somme des 2 / C(n + m, n)) : {res['borne_famille']:.3f}")


def regle_mise_en_route(d, reg):
    """Application MÉCANIQUE des règles écrites (regle_repli, regle_duree) aux essais de mise en route : rend
    (essais, {"bloc_A": …, "duree_mesure_A": …}, texte)."""
    res = _essais_mise_en_route(d, reg)
    regles = reg["volet_A"]["regles"]
    cap = [c for _, cfg, c, _ in res if cfg == "capture"]
    m = [c for _, cfg, c, _ in res if cfg == "M"]
    repli = (not cap or cap[0] != "tenue") or not m or any(c in ("refuse", "degrade", "technique") for c in m)
    ref = "S" if repli else "R"
    qr = [q for _, cfg, c, q in res if cfg == ref and c == "reussi"]
    rd = regles["regle_duree"]
    duree = rd["longue"] if (not qr or qr[0] > rd["seuil_R_s"]) else rd["normale"]
    absente = not any(cfg == ref for _, cfg, _, _ in res)
    texte = (f"combinaison 3840 × 2160 + 1920 × 1080 "
             f"{'REFUSÉE ou instable : REPLI, bloc compté « secondaire » (bloc_A = repli)' if repli else 'tenue : bloc compté « principal » (bloc_A = principal)'} ; "
             f"durée d'essai D = {duree} s (duree_mesure_A) : référence {ref} "
             + ("ABSENTE de la mise en route (variante courte : S n'y est pas essayé), règle écrite : D = 60 s" if absente else
                ("non reconstruite" if not qr else f"reconstruite en {qr[0]:.1f} s")) + f", seuil {rd['seuil_R_s']} s")
    return res, {"bloc_A": "repli" if repli else "principal", "duree_mesure_A": str(duree)}, texte


def mise_en_route(d, reg):
    res, choix, texte = regle_mise_en_route(d, reg)
    for i, cfg, c, q in res:
        print(f"mise en route (NE COMPTE PAS) : {i} | {cfg} | {c} | {'-' if q is None else f'{q:.2f} s'}")
    print("règle écrite : " + texte)
    print(f"choix mécaniques : bloc_A = {choix['bloc_A']}, duree_mesure_A = {choix['duree_mesure_A']} "
          "(geler_registre_H.py --appliquer-mise-en-route les écrit au projet)")
    print("Ces essais NE COMPTENT PAS ; un échec technique de la mise en route (rapport absent, refus, redémarrage) : volet A non lancé, volet B seul.")
    return 0


def _essais_mise_en_route(d, reg):
    va = reg["volet_A"]
    regles = va["regles"]
    res = []
    for e in charger_essais([d]):
        cfg = e["config"]
        if cfg == "capture":
            p = os.path.join(d, e["id"], "rapport.json")
            ok = os.path.isfile(p) and lire_json(p).get("etat") == "termine" and lire_json(p).get("plan_tenu") is True
            res.append((e["id"], cfg, "tenue" if ok else "NON tenue", None))
            continue
        multi = "," in va["configurations"][cfg]["capteurs"]
        c, q, _ = classer(os.path.join(d, e["id"]), regles, multi)
        res.append((e["id"], cfg, c, q))
    return res


# --- Autotest (rapports fabriqués, aucune mesure) --------------------------------------------------------------
def _rapport(d, etat="termine", visee="visee", statut="PASS", tf=20.0, exempt=True, pertes=0.0, attente=5.0, depart=7.0,
             origine=7.4, sources=None, trace_natif=None, trace_thermique=None, erreurs=None):
    os.makedirs(d, exist_ok=True)
    r = {"etat": etat, "plan_tenu": etat == "termine", "erreurs": erreurs or [],
         "visee": {"etat": visee, "temps_jusqu_au_fichier_s": tf, "pertes_visee_s": pertes, "gels_s": 0.5,
                   "attente_visee_s": attente, "depart_s": depart, "origine_s": origine,
                   "veille_source_de_visee": {"exemptee": exempt}},
         "decodage": {"bilan": {"statut": statut},
                      "final": {"global": {"octets_prouves": 1048576, "symboles_distincts": 30000}, "sources": sources or []}},
         "mesures": {"thermique_debut": 1, "thermique_fin": 2}, "debut_capture_s": 2.0, "premiere_image_ms": [1400]}
    with open(os.path.join(d, "rapport.json"), "w", encoding="utf-8") as fh:
        json.dump(r, fh)
    if trace_natif is not None:
        with open(os.path.join(d, "trace_natif.jsonl"), "w", encoding="utf-8") as fh:
            for ln in trace_natif:
                fh.write(json.dumps(ln) + "\n")
    if trace_thermique is not None:
        with open(os.path.join(d, "trace.jsonl"), "w", encoding="utf-8") as fh:
            for s in trace_thermique:
                fh.write(json.dumps({"seconde": 1, "thermique": {"statut": s}}) + "\n")
    with open(os.path.join(d, "attente_thermique.json"), "w", encoding="utf-8") as fh:
        json.dump({"statut_thermique": 1, "seuil": 2, "attente_s": 0, "depasse": False}, fh)


def autotest():
    reg = {"volet_A": {
        "configurations": {"R": {"capteurs": "1"}, "M": {"capteurs": "0,1"}},
        "critere": {"comparaisons": {"principale": {"X": "M", "Y": "R", "decisive": True}}},
        "regles": {"secondes": 40, "reduction_mediane_min": 0.15, "effectif_minimum": 3, "seuil_borne_famille": 0.06,
                   "regle_duree": {"seuil_R_s": 30, "normale": 40, "longue": 60}}}}
    regles = reg["volet_A"]["regles"]
    echecs = []

    def ok(cond, lib):
        if not cond:
            echecs.append(lib)
        print(("   réussi : " if cond else "   ÉCHEC : ") + lib)

    V = lambda vals, cens=False: [(float(v), cens) for v in vals]   # noqa: E731
    with tempfile.TemporaryDirectory() as t:
        _rapport(os.path.join(t, "a"))
        c, q, det = classer(os.path.join(t, "a"), regles, False)
        ok((c, q) == ("reussi", 20.0), "réussi : Q = temps jusqu'au fichier")
        ok(det["Q_total"] == ("reussi", 27.4), "Q_total = origine 7,4 (lancement → caméra prête 2 + attente 5 + bascule 0,4) + Q 20 = 27,4 s")
        k = det["composantes"]
        ok(k["lancement_a_camera_prete_s"] == 2.0 and k["premiere_image_ms"] == 1400 and k["bascule_s"] == 0.4
           and abs(k["lancement_a_camera_prete_s"] + k["attente_visee_s"] + k["bascule_s"] - 7.4) < 1e-9,
           "composantes publiées : ouverture, attente de visée, bascule (somme = origine)")
        _rapport(os.path.join(t, "b"), statut="INCOMPLETE", tf=None)
        c, q, det = classer(os.path.join(t, "b"), regles, False)
        ok(c == "censure" and det["Q_total"] == ("censure", 47.4), "non reconstruit : censuré, Q_total censuré à origine + D")
        _rapport(os.path.join(t, "c"), visee="jamais_visee", tf=None)
        ok(classer(os.path.join(t, "c"), regles, False)[0] == "jamais_vise", "jamais visé : sans mesure")
        _rapport(os.path.join(t, "d"), exempt=False)
        ok(classer(os.path.join(t, "d"), regles, True)[0] == "refuse", "deux sources sans exemption : refusé")
        ok(classer(os.path.join(t, "d"), regles, False)[0] == "reussi", "une source : exemption sans objet")
        _rapport(os.path.join(t, "e"), etat="degrade")
        ok(classer(os.path.join(t, "e"), regles, True)[0] == "degrade", "dégradé")
        ok(classer(os.path.join(t, "zz"), regles, True)[0] == "technique", "rapport absent : technique")
        _rapport(os.path.join(t, "k2"), tf=40.6)
        ok(classer(os.path.join(t, "k2"), regles, False)[0] == "censure", "K2 : reconstruit après D (40,6 s) : censuré, jamais technique")
        _rapport(os.path.join(t, "k3"), etat="echec", tf=18.0)
        ok(classer(os.path.join(t, "k3"), regles, False)[:2] == ("reussi", 18.0), "K3 : état « echec » avec fichier conforme dans D : réussi (intention de traiter)")
        _rapport(os.path.join(t, "k3b"), etat="echec", statut="INCOMPLETE", tf=None)
        ok(classer(os.path.join(t, "k3b"), regles, False)[0] == "censure", "K3 : état « echec » sans fichier : censuré")
        _rapport(os.path.join(t, "k9"), etat="degrade", exempt=False)
        ok(classer(os.path.join(t, "k9"), regles, True)[0] == "degrade", "K9 : dégradé testé avant le refus d'exemption")
        _rapport(os.path.join(t, "k1"), erreurs=["budget de fils dépassé : 2 source(s) × 9 fils = 18 > vq_budget_fils 16"], visee="non_visee_a_l_arret")
        ok(classer(os.path.join(t, "k1"), regles, True)[0] == "refuse", "K1 : budget de fils dépassé : refusé")
        _rapport(os.path.join(t, "f"), pertes=30.0, tf=35.0)
        ok(classer(os.path.join(t, "f"), regles, False)[0] == "reussi", "visée perdue : publiée, jamais excluante")
        # Grandeurs secondaires : rapport, trace native (évictions, abandons), trace thermique, attente thermique.
        src = [{"source": 0, "symboles_exclusifs": 1200, "symboles_partages": 300, "refus_file_pleine": 2, "etats_perdus": 7,
                "jamais_vus": 5, "jamais_vus_sans_bandeau": 3, "jamais_vus_entre_etats_vus": 1, "jamais_vus_pendant_veille": 1,
                "gels": {"count": 1, "max_ms": 1200, "total_ms": 1200}, "latences_ms": {"input_wait": {"p95": 4.5}}}]
        tn = [{"event": "progress", "sources": [{"index": 0, "pipeline": {"counters": {"evicted_predicted_covered": 9,
                                                                                         "abandoned_before_ldpc": 3,
                                                                                         "abandoned_epoch": 1,
                                                                                         "ldpc_capped_states": 4}}}]}]
        _rapport(os.path.join(t, "g"), statut="INCOMPLETE", tf=None, sources=src, trace_natif=tn, trace_thermique=[1, 2, 3, 2])
        s = classer(os.path.join(t, "g"), regles, False)[2]["secondaires"]
        ok(s["octets_prouves"] == 1048576 and s["octets_uniques_recus"] == 30000 * 256, "essai non abouti : octets prouvés et octets uniques reçus")
        so = s["sources"][0]
        ok(so["symboles_exclusifs"] == 1200 and so["symboles_partages"] == 300, "contribution exclusive par capteur")
        ok(so["images_evincees"] == 9 and so["etats_abandonnes"] == 4 and so["etats_ldpc_plafonnes"] == 4 and so["gels_nombre"] == 1
           and so["attente_file_entree_p95_ms"] == 4.5, "saturation du pipeline (rapport et trace native)")
        ok(s["thermique_max_pendant"] == 3 and s["thermique_avant"] == 1 and s["thermique_fin"] == 2, "thermique avant, pendant, après")
        # Critère : réduction du temps médian d'au moins 15 % (et non rapport 1,15).
        R = V((20, 22, 24, 26))
        c = comparer(V((15, 16, 17, 18)), R, 0.15, 3)
        ok(c["resultat"] == "X plus rapide" and abs(c["borne_hasard"] - 2 / 70) < 1e-12, "4 contre 4 séparés, réduction 29 %")
        c = comparer(V((19.0, 19.5, 19.8, 19.9)), V((20, 21, 23, 25)), 0.15, 3)
        ok(abs(c["reduction_X_sur_Y"] - (1 - 19.65 / 22)) < 1e-12 and c["resultat"] == "aucune différence établie",
           "séparés, réduction 10,7 % < 15 % : aucune différence")
        c = comparer(V((19.0, 19.2, 19.4, 19.6)), V((22.5, 22.6, 22.8, 23.0)), 0.15, 3)
        ok(c["resultat"] == "aucune différence établie" and 22.7 / 19.3 >= 1.15,
           "rapport 1,176 > 1,15 mais réduction 15,0 % arrondie : 19,3 > 0,85 × 22,7 = 19,295 : aucune différence")
        c = comparer(V((19.0, 19.2, 19.25, 19.6)), V((22.5, 22.6, 22.8, 23.0)), 0.15, 3)
        ok(c["resultat"] == "X plus rapide", "médiane 19,225 ≤ 0,85 × 22,7 : réduction ≥ 15 % : plus rapide")
        c = comparer(V((15, 16, 17)) + V((40,), True), R, 0.15, 3)
        ok(c["resultat"] == "aucune différence établie", "un censuré dans X : pas de séparation")
        c = comparer(V((15, 16, 17, 18)), R[:3] + V((40,), True), 0.15, 3)
        ok(c["resultat"] == "X plus rapide", "dégradé de Y compté censuré : séparation tenue")
        c = comparer(V((40,) * 4, True), V((40,) * 4, True), 0.15, 3)
        ok(c["resultat"] == "aucune différence établie", "tous censurés : ex aequo")
        c = comparer(V((15, 16)), R, 0.15, 3)
        ok(c["resultat"] == "non concluant", "2 valides : non concluant")
        ok(abs(borne_comparaison(4, 3) - 2 / 35) < 1e-12 and abs(borne_comparaison(3, 3) - 0.1) < 1e-12, "bornes 4-3 et 3-3")
        # Volet entier : essais.tsv, reprise réunie, deux chronomètres, borne de famille sur Q seul.
        b1, b2 = os.path.join(t, "volet_A-principal"), os.path.join(t, "volet_A-principal-bis")
        for b, rows in ((b1, [("R", 20), ("M", 15), ("M", 16), ("R", 22), ("R", 24)]), (b2, [("M", 17), ("M", 18), ("R", 26)])):
            os.makedirs(b)
            with open(os.path.join(b, "essais.tsv"), "w", encoding="utf-8") as fh:
                fh.write("ordre\tbloc\tconfig\tid\tcompte\tclasse\n")
                for i, (cfg, q) in enumerate(rows, 1):
                    _rapport(os.path.join(b, f"e{i}"), tf=q)
                    fh.write(f"{i}\tprincipal\t{cfg}\te{i}\toui\t-\n")
        res = volet([b1, b2], reg, "courte")
        cq = [c for c in res["comparaisons"] if c["chronometre"] == "Q"][0]
        ct = [c for c in res["comparaisons"] if c["chronometre"] == "Q_total"][0]
        ok(cq["n_X"] == 4 and cq["n_Y"] == 4 and cq["verdict"] == "montré (cette séance)", "reprise réunie : 4 contre 4, montré sur Q")
        ok(not ct["decisive"] and "INFORMATION" in ct["verdict"] and abs(res["borne_famille"] - 2 / 70) < 1e-12,
           "Q_total : même calcul, information seulement, hors borne de famille")
        # Règle de mise en route (K10, K11) : combinaison tenue, R en 20 s : principal, D = 40 ; M dégradé en courte : repli, S
        # absente : D = 60.
        reg["volet_A"]["configurations"]["S"] = {"capteurs": "1"}
        for nom, m_etat, attendu in (("mer1", "termine", {"bloc_A": "principal", "duree_mesure_A": "40"}),
                                     ("mer2", "degrade", {"bloc_A": "repli", "duree_mesure_A": "60"})):
            dm = os.path.join(t, nom)
            os.makedirs(dm)
            with open(os.path.join(dm, "essais.tsv"), "w", encoding="utf-8") as fh:
                fh.write("ordre\tbloc\tconfig\tid\tcompte\tclasse\n"
                         "1\tmise_en_route\tcapture\tc\tmise_en_route\t-\n" "2\tmise_en_route\tR\tr\tmise_en_route\t-\n" "3\tmise_en_route\tM\tm\tmise_en_route\t-\n")
            _rapport(os.path.join(dm, "c"))
            _rapport(os.path.join(dm, "r"), tf=20.0)
            _rapport(os.path.join(dm, "m"), etat=m_etat)
            _, choix, texte = regle_mise_en_route(dm, reg)
            ok(choix == attendu and (nom == "mer1" or "ABSENTE" in texte), f"règle de mise en route : {attendu}")
        try:
            volet([b1], reg, "courte")
            ok(False, "K4 : bloc « -bis » oublié : analyse refusée")
        except ValueError as e:
            ok("volet_A-principal-bis" in str(e), "K4 : bloc « -bis » oublié : analyse refusée")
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
        try:
            res = volet(o.volet, reg, o.variante)
        except ValueError as e:
            print(f"analyse refusée : {e} ; code 3")
            return 3
        imprimer(res)
        if o.json:
            with open(o.json, "w", encoding="utf-8", newline="\n") as fh:
                json.dump(res, fh, ensure_ascii=False, indent=1)
        return 0
    ap.print_usage()
    return 2


if __name__ == "__main__":
    sys.exit(main())
