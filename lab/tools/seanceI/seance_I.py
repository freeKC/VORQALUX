#!/usr/bin/env python3
"""Séance I (pureté 0,70 contre défaut 0,95, temps réel sur le téléphone) : registre et dépouillement.
Bibliothèque standard seulement. Modèle : geler_registre_H.py et analyse_H_A.py de la séance H, allégés.

Usage (depuis n'importe où) :
  python -I -B -X utf8 lab/tools/seanceI/seance_I.py --controler
      contrôle du PROJET (docs/reports/data/i_seance/registre_I_projet.json) ; code 0 ou 1
  … --figer --seance DOSSIER [--sortie F]
      GEL : décisions prises, binaires de DOSSIER/bin (SHA256SUMS.txt, revision.json, hors simulation) ;
      écrit registre_I.json (statut FIGÉ), jamais écrasé ; affiche son SHA-256. À committer SEUL.
  … --provisoire --seance DOSSIER --sortie F   même calcul sans les exigences du gel (essais à blanc)
  … --verifier --registre F --seance DOSSIER   binaires et projet recalculés ; code 0 si tout concorde
  … --classer DOSSIER_ESSAI --variante D|P --registre F [--emission vivante|ABSENTE] [--code N]
      une ligne « classe pureté_effective » (règle unique du registre)
  … --depouiller BLOC… --registre F [--json F]
      tableau par essai et verdict selon le registre (gelé, sauf essai à blanc) ; BLOC = dossier bloc_<n>
  … --autotest
"""
import argparse
import hashlib
import json
import os
import statistics
import subprocess
import sys
import time

sys.dont_write_bytecode = True
ICI = os.path.dirname(os.path.abspath(__file__))
DEPOT = os.path.normpath(os.path.join(ICI, "..", "..", ".."))
REL_PROJET = "docs/reports/data/i_seance/registre_I_projet.json"
REL_REGISTRE = "docs/reports/data/i_seance/registre_I.json"
OUTILS = ["lab/tools/seanceI/conduite_I.sh", "lab/tools/seanceI/preparer_seance_I.sh", "lab/tools/seanceI/seance_I.py",
          "lab/tools/seanceH/conduite_H.sh", "lab/tools/seanceG/conduite_G.sh", "lab/tools/seanceG/emission.py",
          "tools/mc_rx_phone.sh"]
BINAIRES = ["vorqalux-tx.exe", "vorqalux.exe", "app-debug.apk"]
SHA_GC = "f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0"
CADRATIN = chr(0x2014)


def lire_json(p):
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def sha_fichier(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def sha_objet(o):
    return hashlib.sha256(json.dumps(o, ensure_ascii=False, sort_keys=True).encode("utf-8")).hexdigest()


# ------------------------------------------------------------------ contrôle du projet
def controler(p, exiger_decisions=False):
    err = []
    for k in ("format", "statut", "conditions_communes", "variantes", "commande_commune", "blocs", "regles",
              "decisions_avant_gel", "classes", "question_principale", "garde_fous", "regle_decision", "predictions",
              "ne_pourra_pas_etre_conclu"):
        if k not in p:
            err.append(f"clé {k} absente")
    if err:
        return err
    v = p["variantes"]
    if set(v) != {"D", "P"}:
        err.append("variantes D et P exigées")
    else:
        if v["D"]["config"] is not None or abs(v["D"]["ruler_purity_attendue"] - 0.95) > 1e-9:
            err.append("D : aucun vq_config et 0,95 attendus")
        try:
            c = json.loads(v["P"]["config"])
        except (TypeError, ValueError):
            c = {}
        if set(c) != {"ruler_purity"} or abs(c["ruler_purity"] - v["P"]["ruler_purity_attendue"]) > 1e-9 \
                or abs(c["ruler_purity"] - 0.70) > 1e-9:
            err.append("P : vq_config {\"ruler_purity\":0.70} seul exigé, égal à la valeur attendue")
        if "'" in (v["P"]["config"] or "") or " " in (v["P"]["config"] or ""):
            err.append("P : ni apostrophe ni espace dans vq_config (shell du téléphone)")
    cmd = p["commande_commune"]
    if "--empreinte" not in cmd or cmd[cmd.index("--empreinte") + 1] != SHA_GC:
        err.append("commande_commune : --empreinte du fichier gC_512k.bin exigée")
    for interdit in ("--brut", "--egaliseur", "--config", "--secondes", "--tailles"):
        if interdit in cmd:
            err.append(f"commande_commune : {interdit} interdit (réglé par bloc ou par variante)")
    for b, d in p["blocs"].items():
        o = d.get("ordre") or []
        if o.count("D") != o.count("P") or set(o) - {"D", "P"} or not o:
            err.append(f"bloc {b} : ordre non équilibré ou variante inconnue")
        if not isinstance(d.get("secondes"), int) or d["secondes"] <= 0:
            err.append(f"bloc {b} : secondes entières attendues")
    for x in p["predictions"]:
        if x.get("etiquette") != "HYPOTHÈSE":
            err.append(f"prédiction {x.get('id')} : étiquette HYPOTHÈSE exigée")
    for d in p["decisions_avant_gel"]:
        if d.get("choix") is not None and d["choix"] not in d.get("options", []):
            err.append(f"décision {d['cle']} : choix hors des options")
        if exiger_decisions and d.get("choix") is None:
            err.append(f"décision OUVERTE {d['cle']} (choix à écrire avant le gel)")
    if CADRATIN in json.dumps(p, ensure_ascii=False):
        err.append("tiret cadratin dans le projet")
    if "RENSEIGNER" in json.dumps(p, ensure_ascii=False):
        err.append("champ « à renseigner »")
    return err


def git(*a):
    try:
        return subprocess.run(["git", "-C", DEPOT, *a], capture_output=True, text=True, encoding="utf-8",
                              errors="replace", timeout=60).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def construire_registre(seance, gel):
    p = lire_json(os.path.join(DEPOT, REL_PROJET))
    err = controler(p, exiger_decisions=gel)
    rev_p = os.path.join(seance, "bin", "revision.json")
    rev = lire_json(rev_p) if os.path.isfile(rev_p) else None
    if rev is None:
        err.append(f"{rev_p} absent (preparer_seance_I.sh)")
    elif gel and rev.get("simulation"):
        err.append("binaires de SIMULATION : gel refusé")
    bins = {}
    for n in BINAIRES:
        f = os.path.join(seance, "bin", n)
        if os.path.isfile(f):
            bins[n] = sha_fichier(f)
        else:
            err.append(f"binaire {n} absent de {seance}/bin")
    if rev and bins and rev.get("sha256") != bins:
        err.append("binaires ≠ revision.json (copiés puis modifiés ?)")
    outils = {}
    for o in OUTILS:
        f = os.path.join(DEPOT, o)
        outils[o] = sha_fichier(f) if os.path.isfile(f) else None
    if gel:
        sale = git("status", "--porcelain", "--", *OUTILS)
        if sale:
            err.append("outils modifiés et non committés :\n" + sale)
    r = dict(p)
    r["statut"] = "FIGÉ" if gel else "PROVISOIRE"
    r["gel"] = {"date": time.strftime("%Y-%m-%dT%H:%M:%S"), "commit": git("rev-parse", "HEAD"),
                "projet_sha256": sha_objet(p), "binaires": bins, "revision_binaires": rev, "outils": outils}
    return r, err


def ecrire_registre(r, sortie):
    if os.path.exists(sortie):
        return f"{sortie} existe : registre jamais écrasé"
    with open(sortie, "w", encoding="utf-8", newline="\n") as f:
        json.dump(r, f, ensure_ascii=False, indent=1)
        f.write("\n")
    return None


def verifier(reg, seance):
    r = lire_json(reg)
    err = []
    p = lire_json(os.path.join(DEPOT, REL_PROJET))
    if r.get("gel", {}).get("projet_sha256") != sha_objet(p):
        err.append("projet du dépôt ≠ projet figé (modifié depuis le gel)")
    for n, s in (r.get("gel", {}).get("binaires") or {}).items():
        f = os.path.join(seance, "bin", n)
        if not os.path.isfile(f) or sha_fichier(f) != s:
            err.append(f"binaire {n} ≠ registre")
    return r, err


# ------------------------------------------------------------------ lecture et classement d'un essai
def _jsonl(p):
    out = []
    try:
        with open(p, encoding="utf-8", errors="replace") as f:
            for ln in f:
                try:
                    out.append(json.loads(ln))
                except ValueError:
                    pass
    except OSError:
        pass
    return out


def _batterie(p):
    d = {}
    try:
        for ln in open(p, encoding="utf-8", errors="replace"):
            k, _, v = ln.strip().partition(":")
            if k in ("level", "temperature") and v.strip().lstrip("-").isdigit():
                d[k] = int(v)
    except OSError:
        pass
    return {"niveau": d.get("level"), "temperature_c": None if d.get("temperature") is None else d["temperature"] / 10}


def lire_essai(d):
    e = {"dossier": os.path.basename(os.path.normpath(d)), "rapport": False}
    try:
        r = lire_json(os.path.join(d, "rapport.json"))
    except (OSError, ValueError):
        return e
    e["rapport"] = True
    dc = r.get("decodage") or {}
    b = dc.get("bilan") or {}
    v = r.get("visee") or {}
    cn = dc.get("config_native") or {}
    tr = _jsonl(os.path.join(d, "trace_natif.jsonl"))
    st = next((x for x in tr if x.get("event") == "start"), None)
    fi = next((x for x in reversed(tr) if x.get("event") == "finish"), None)
    eff = ((st or {}).get("config") or {}).get("ruler_purity")
    types = {}
    for s in (fi or {}).get("sources") or []:
        for t in s.get("types") or []:
            a = types.setdefault(t.get("type"), {"etats": 0, "blocs_montres": 0, "blocs_decodes": 0})
            a["etats"] += t.get("states") or 0
            a["blocs_montres"] += t.get("blocks_shown") or 0
            a["blocs_decodes"] += t.get("blocks_decoded") or 0
    bl = (fi or {}).get("blocks") or {}
    sts = (fi or {}).get("states") or {}
    cnt = ((fi or {}).get("pipeline") or {}).get("counters") or {}
    m = r.get("mesures") or {}
    dur = None
    if v.get("fin_capture_s") is not None and v.get("origine_s") is not None:
        dur = v["fin_capture_s"] - v["origine_s"]
    e.update({
        "etat": r.get("etat"), "plan_tenu": r.get("plan_tenu"), "erreurs": r.get("erreurs") or [],
        "redemarrages": len(r.get("redemarrages") or []) or (r.get("cumuls") or {}).get("redemarrages") or 0,
        "visee": v.get("etat"), "attente_visee_s": v.get("attente_visee_s"), "pertes_visee_s": v.get("pertes_visee_s"),
        "duree_depuis_origine_s": dur, "temps_fichier_s": v.get("temps_jusqu_au_fichier_s"),
        "statut": b.get("statut"), "conforme": b.get("conforme_attendu"), "sha256_relu": b.get("sha256_relu"),
        "purete_envoyee": cn.get("ruler_purity"), "purete_effective": eff, "trace_finish": fi is not None,
        "types": types, "type_skipped": cnt.get("type_skipped"), "etats_perdus": cnt.get("states_lost"),
        "crc_faux": bl.get("lost_crc"), "non_convergents": bl.get("lost_not_converged"),
        "blocs_decodes": bl.get("decoded"),
        "abandons": None if not sts else (sts.get("abandoned_before_calibration") or 0) + (sts.get("abandoned_before_ldpc") or 0),
        "thermique": [m.get("thermique_debut"), m.get("thermique_fin")],
        "batterie_dc": [m.get("batterie_temperature_dc_debut"), m.get("batterie_temperature_dc_fin")],
        "batterie_avant": _batterie(os.path.join(d, "avant_battery.txt")),
        "batterie_apres": _batterie(os.path.join(d, "apres_battery.txt")),
    })
    return e


def classer(e, variante, reg, emission="vivante", code=0):
    """Règle UNIQUE du registre, mêmes tests pour D et P, dans l'ordre écrit au registre."""
    rg = reg["regles"]
    att = reg["variantes"][variante]["ruler_purity_attendue"]
    if not e.get("rapport"):
        return "nul_technique"
    if e.get("visee") == "jamais_visee":
        return "jamais_vise"
    if e.get("visee") != "visee":
        return "nul_technique"
    eff = e.get("purete_effective")
    if not isinstance(eff, (int, float)) or abs(eff - att) > rg["tolerance_purete"]:
        return "nul_reglage"
    # Fichier faux : garde-fou G1, compté quel que soit l'état (l'application met alors l'essai en échec, code 4).
    if e.get("statut") == "FAIL" or e.get("conforme") is False:
        return "faux"
    if emission != "vivante":
        return "nul_technique"
    # INCOMPLETE n'est pas une erreur de l'application : essai « termine », code 0 de mc_rx_phone.sh.
    if e.get("etat") != "termine" or e.get("plan_tenu") is False or (e.get("redemarrages") or 0) > 0 \
            or str(code) != "0" or not e.get("trace_finish"):
        return "nul_technique"
    dur, pv = e.get("duree_depuis_origine_s"), e.get("pertes_visee_s") or 0
    if dur and dur > 0 and pv / dur > rg["pertes_visee_max"]:
        return "nul_cadrage"
    if e.get("statut") == "PASS" and e.get("conforme") is True:
        return "reussi"
    return "non_reconstruit"


VALIDES = ("reussi", "non_reconstruit", "faux")


# ------------------------------------------------------------------ dépouillement
def lire_bloc(d):
    lignes = []
    with open(os.path.join(d, "essais.tsv"), encoding="utf-8") as f:
        tete = f.readline().rstrip("\n").split("\t")
        for ln in f:
            if ln.strip():
                lignes.append(dict(zip(tete, ln.rstrip("\n").split("\t"))))
    return lignes


def resume_variante(ess, limite):
    val = [x for x in ess if x["classe"] in VALIDES]
    ok = [x for x in val if x["classe"] == "reussi"]
    t = [x["temps_fichier_s"] if x["classe"] == "reussi" and x["temps_fichier_s"] is not None else limite for x in val]
    return {"essais": len(ess), "valides": len(val), "reussis": len(ok),
            "taux": (len(ok) / len(val)) if val else None,
            "temps_median_s": statistics.median(t) if t else None,
            "temps_reussis_s": sorted(x["temps_fichier_s"] for x in ok if x["temps_fichier_s"] is not None),
            "nuls": {c: sum(1 for x in ess if x["classe"] == c) for c in sorted({x["classe"] for x in ess} - set(VALIDES))}}


def verdict(par_bloc, reg):
    rg, out = reg["regles"], {}
    b1 = par_bloc.get("1")
    tous = [x for b in par_bloc.values() for v in b["essais"].values() for x in v]
    g1 = not any(x["classe"] == "faux" for x in tous)
    g2 = not any((x.get("crc_faux") or 0) > 0 for b in par_bloc.values() for x in b["essais"].get("P", [])
                 if x["classe"] in VALIDES)
    g3 = None
    if "2" in par_bloc:
        d, p = par_bloc["2"]["resume"]["D"], par_bloc["2"]["resume"]["P"]
        if d["valides"] and p["valides"]:
            g3 = (p["taux"] >= d["taux"]) and p["temps_median_s"] <= (1 + rg["marge_bloc2"]) * d["temps_median_s"]
    out["garde_fous"] = {"G1": g1, "G2": g2, "G3": g3 if g3 is not None else "non jugé (bloc 2 absent ou sans essai valide)"}
    if not b1:
        out["verdict"], out["motif"] = "NON_CONCLUANT", "bloc 1 absent"
        return out
    d, p = b1["resume"]["D"], b1["resume"]["P"]
    if d["valides"] < rg["effectif_minimum"] or p["valides"] < rg["effectif_minimum"]:
        out["verdict"] = "NON_CONCLUANT"
        out["motif"] = f"essais valides au bloc 1 : D {d['valides']}, P {p['valides']} (< {rg['effectif_minimum']})"
        if not (g1 and g2 and g3 is not False):
            out["verdict"], out["motif"] = "DÉFAVORABLE", out["motif"] + " ; garde-fou non tenu"
        return out
    td, tp = d["temps_median_s"], p["temps_median_s"]
    if not (g1 and g2 and g3 is not False):
        out["verdict"], out["motif"] = "DÉFAVORABLE", "garde-fou non tenu"
    elif p["taux"] < d["taux"]:
        out["verdict"], out["motif"] = "DÉFAVORABLE", "P reconstruit moins souvent que D"
    elif p["taux"] == d["taux"] and tp > (1 + rg["aggravation_mediane"]) * td:
        out["verdict"], out["motif"] = "DÉFAVORABLE", "réussites égales, P plus lent de plus de 15 %"
    elif p["taux"] > d["taux"]:
        out["verdict"], out["motif"] = "FAVORABLE", "P reconstruit plus souvent que D, garde-fous tenus"
    elif p["taux"] == d["taux"] and p["reussis"] > 0 and tp <= (1 - rg["reduction_mediane"]) * td:
        out["verdict"], out["motif"] = "FAVORABLE", "réussites égales, temps médian de P réduit d'au moins 15 %"
    else:
        out["verdict"], out["motif"] = "NEUTRE", "aucune différence au-delà des seuils écrits"
    return out


def depouiller(blocs, reg):
    par_bloc = {}
    for d in blocs:
        n = os.path.basename(os.path.normpath(d)).split("_", 1)[1].split("-", 1)[0]
        lim = reg["blocs"][n]["secondes"]
        b = par_bloc.setdefault(n, {"essais": {"D": [], "P": []}, "dossiers": []})
        b["dossiers"].append(d)
        for ln in lire_bloc(d):
            if ln.get("compte") != "oui":
                continue
            e = lire_essai(os.path.join(d, ln["id"]))
            em = "vivante" if ln.get("emission_avant") == "vivante" and ln.get("emission_apres") == "vivante" else "ABSENTE"
            e.update({"bloc": n, "ordre": ln["ordre"], "variante": ln["variante"], "id": ln["id"], "code": ln.get("code"),
                      "emission": em, "classe": classer(e, ln["variante"], reg, em, ln.get("code", "0"))})
            b["essais"][ln["variante"]].append(e)
        b["resume"] = {v: resume_variante(b["essais"][v], lim) for v in ("D", "P")}
    return par_bloc, verdict(par_bloc, reg)


def f1(x, fmt="{:.1f}"):
    return "-" if x is None else fmt.format(x)


def tableau(par_bloc, ver, reg):
    L = []
    L.append(f"Séance I : registre {reg.get('statut')} ; tableau par essai (temps depuis l'origine ; pureté effective = trace native, ligne start)")
    L.append("bloc | ordre | var. | essai | classe | pureté eff./envoyée | statut | fichier s | blocs par type (décodés/montrés) | type_skipped | CRC faux | abandons | perdus | visée att./pertes s | thermique | batterie niv. et °C avant→après")
    for n in sorted(par_bloc):
        es = sorted((x for v in par_bloc[n]["essais"].values() for x in v), key=lambda x: int(x["ordre"]))
        for x in es:
            ty = " ".join(f"{k} {v['blocs_decodes']}/{v['blocs_montres']}" for k, v in sorted((x.get("types") or {}).items()))
            ba, bp = x.get("batterie_avant") or {}, x.get("batterie_apres") or {}
            L.append(f"{n} | {x['ordre']} | {x['variante']} | {x['id']} | {x['classe']} | {x.get('purete_effective')}/{x.get('purete_envoyee')} | "
                     f"{x.get('statut')} | {f1(x.get('temps_fichier_s'))} | {ty or '-'} | {x.get('type_skipped')} | {x.get('crc_faux')} | "
                     f"{x.get('abandons')} | {x.get('etats_perdus')} | {f1(x.get('attente_visee_s'))}/{f1(x.get('pertes_visee_s'))} | "
                     f"{x.get('thermique')} | {ba.get('niveau')} % {ba.get('temperature_c')} → {bp.get('niveau')} % {bp.get('temperature_c')}")
    L.append("")
    L.append("bloc | variante | essais | valides | reconstruits | taux | temps médian s (censure à la durée du bloc) | temps des reconstruits | nuls")
    for n in sorted(par_bloc):
        for v in ("D", "P"):
            r = par_bloc[n]["resume"][v]
            L.append(f"{n} | {v} | {r['essais']} | {r['valides']} | {r['reussis']} | {f1(r['taux'], '{:.2f}')} | "
                     f"{f1(r['temps_median_s'])} | {r['temps_reussis_s']} | {r['nuls'] or '-'}")
    L.append("")
    L.append(f"Garde-fous : {ver['garde_fous']}")
    L.append(f"VERDICT (règle du registre) : {ver['verdict']} ({ver['motif']})")
    L.append("Portée : " + reg["regle_decision"]["portee"])
    return "\n".join(L)


# ------------------------------------------------------------------ autotest
def autotest():
    reg = lire_json(os.path.join(DEPOT, REL_PROJET))
    assert not controler(reg), controler(reg)

    def e(var="P", statut="PASS", t=40.0, eff=None, visee="visee", pertes=0.0, crc=0, etat="termine"):
        return {"rapport": True, "etat": etat, "plan_tenu": True, "redemarrages": 0, "visee": visee, "pertes_visee_s": pertes,
                "duree_depuis_origine_s": 60.0, "temps_fichier_s": t if statut == "PASS" else None, "statut": statut,
                "conforme": True if statut == "PASS" else None, "trace_finish": True, "crc_faux": crc,
                "purete_effective": eff if eff is not None else reg["variantes"][var]["ruler_purity_attendue"]}
    ok = 0
    cas = [(e(), "P", "reussi"), (e(statut="INCOMPLETE"), "P", "non_reconstruit"), (e("D", eff=0.7), "D", "nul_reglage"),
           (e(eff=0.95), "P", "nul_reglage"), (e(pertes=20.0), "P", "nul_cadrage"), (e(visee="jamais_visee", etat="echec"), "P", "jamais_vise"),
           (dict(e(), statut="FAIL", conforme=False), "P", "faux"), ({"rapport": False}, "D", "nul_technique")]
    for x, v, att in cas:
        c = classer(x, v, reg)
        assert c == att, (v, att, c)
        ok += 1
    assert classer(e(), "P", reg, emission="ABSENTE") == "nul_technique"
    assert classer(dict(e(), purete_effective=None), "P", reg) == "nul_reglage"

    def bloc(dd, pp):
        return {"essais": {"D": dd, "P": pp}, "resume": {"D": resume_variante(dd, 90), "P": resume_variante(pp, 90)}}
    R = lambda t: dict(e(), classe="reussi", temps_fichier_s=t)   # noqa: E731
    N = lambda: dict(e(statut="INCOMPLETE"), classe="non_reconstruit")   # noqa: E731
    assert verdict({"1": bloc([N(), N(), N(), R(80)], [R(40), R(45), R(50), R(42)])}, reg)["verdict"] == "FAVORABLE"
    assert verdict({"1": bloc([R(40)] * 4, [R(41)] * 4)}, reg)["verdict"] == "NEUTRE"
    assert verdict({"1": bloc([R(40)] * 4, [R(60)] * 4)}, reg)["verdict"] == "DÉFAVORABLE"
    assert verdict({"1": bloc([R(60)] * 4, [R(40)] * 4)}, reg)["verdict"] == "FAVORABLE"
    assert verdict({"1": bloc([R(40)] * 4, [R(40)] * 3 + [N()])}, reg)["verdict"] == "DÉFAVORABLE"
    assert verdict({"1": bloc([R(40)] * 2, [R(40)] * 4)}, reg)["verdict"] == "NON_CONCLUANT"
    crc = [dict(R(40), crc_faux=3)] + [R(40)] * 3
    assert verdict({"1": bloc([N()] * 4, crc)}, reg)["verdict"] == "DÉFAVORABLE"
    b2 = {"essais": {"D": [R(20)] * 2, "P": [R(30)] * 2}, "resume": {"D": resume_variante([R(20)] * 2, 60), "P": resume_variante([R(30)] * 2, 60)}}
    assert verdict({"1": bloc([N()] * 4, [R(40)] * 4), "2": b2}, reg)["verdict"] == "DÉFAVORABLE"
    print(f"autotest : {ok} classements, 8 verdicts : tout passe")


def main():
    a = argparse.ArgumentParser(description="Séance I : registre et dépouillement")
    for o in ("--controler", "--figer", "--provisoire", "--verifier", "--autotest"):
        a.add_argument(o, action="store_true")
    a.add_argument("--seance")
    a.add_argument("--sortie")
    a.add_argument("--registre")
    a.add_argument("--classer")
    a.add_argument("--variante", choices=["D", "P"])
    a.add_argument("--emission", default="vivante")
    a.add_argument("--code", default="0")
    a.add_argument("--depouiller", nargs="+")
    a.add_argument("--json")
    o = a.parse_args()
    if o.autotest:
        autotest()
        return 0
    if o.controler:
        p = lire_json(os.path.join(DEPOT, REL_PROJET))
        err = controler(p)
        ouvertes = [d["cle"] for d in p["decisions_avant_gel"] if d.get("choix") is None]
        print("\n".join(err) if err else f"projet conforme ; décisions ouvertes : {len(ouvertes)} {ouvertes}")
        return 1 if err else 0
    if o.figer or o.provisoire:
        if not o.seance:
            print("--seance exigé")
            return 2
        sortie = o.sortie or (os.path.join(DEPOT, REL_REGISTRE) if o.figer else None)
        if not sortie:
            print("--sortie exigé avec --provisoire")
            return 2
        if o.provisoire and os.path.normcase(os.path.abspath(sortie)).startswith(os.path.normcase(DEPOT)):
            print("registre provisoire : hors du dépôt seulement")
            return 2
        r, err = construire_registre(o.seance, gel=o.figer)
        if err:
            print("\n".join(err))
            print("gel REFUSÉ" if o.figer else "provisoire refusé")
            return 1
        m = ecrire_registre(r, sortie)
        if m:
            print(m)
            return 1
        print(f"registre {r['statut']} écrit : {sortie} ; SHA-256 {sha_fichier(sortie)}")
        return 0
    if o.verifier:
        r, err = verifier(o.registre, o.seance)
        print("\n".join(err) if err else f"registre {r.get('statut')} : tout concorde (projet, binaires)")
        return 1 if err else 0
    reg = lire_json(o.registre) if o.registre else None
    if o.classer:
        e = lire_essai(o.classer)
        print(classer(e, o.variante, reg, o.emission, o.code), e.get("purete_effective"))
        return 0
    if o.depouiller:
        par_bloc, ver = depouiller(o.depouiller, reg)
        print(tableau(par_bloc, ver, reg))
        if o.json:
            with open(o.json, "w", encoding="utf-8", newline="\n") as f:
                json.dump({"registre_statut": reg.get("statut"), "registre_gel": reg.get("gel", {}).get("date"),
                           "blocs": {n: {"resume": b["resume"], "essais": b["essais"]} for n, b in par_bloc.items()},
                           "verdict": ver}, f, ensure_ascii=False, indent=1)
        return 0
    a.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
