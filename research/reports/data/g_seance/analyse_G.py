#!/usr/bin/env python3
"""Décodages de la séance G, APRÈS la séance (ARCHITECTURES_plan.md, révision après C0, R-4).

Usage (le PC n'émet plus ; jamais pendant une émission) :
  python -I -B -X utf8 docs/reports/data/g_seance/analyse_G.py --seance DOSSIER
      liste les émissions de la séance et les prises filmées dans chacune (sans rien écrire)
  python -I -B -X utf8 docs/reports/data/g_seance/analyse_G.py --seance DOSSIER --emission ID
      prépare DOSSIER/analyse/ID/ pour UNE émission : recepteurs.json, tx_txlog.jsonl (copie du
      journal complet de l'émission), decoder.sh (commandes EXACTES de FF1_A5_types_meles.md § 1,
      binaires figés de DOSSIER/bin, SHA-256 du registre de la séance), dans la disposition que lit
      tools/ff1h_croise_bilan.py (rx/<étape>/dec_eq, dec, dec_xd, ff1run_eq, ff1run). Puis :
        bash DOSSIER/analyse/ID/decoder.sh          (long : en arrière-plan ; reprend où il en était)
        python -I -X utf8 DOSSIER/gel-<commit>/bilan/ff1h_croise_bilan.py --work DOSSIER/analyse/ID

Décisions du 2026-12-06 (registre → decisions ; ARCHITECTURES_plan.md R-9) appliquées ici :
  D1 : la GMI par type de la clause (a) de D-k2 est celle AVEC égaliseur, lue par
       `ff1-labreplay ff1-run … --neighbor-eq --fast-decode rx/<étape>/dec_eq/rapport` dans
       rx/<étape>/ff1run_eq/types_rejeu.csv (cellules codées) ; la GMI du produit, sans égaliseur
       (rx/<étape>/ff1run/), est publiée à côté ; le bilan juge la clause (a) (« admis D-k2 ») et rend
       « non jugeable (a) » si la GMI avec égaliseur manque ou si ff1run_eq/verdict.json n'atteste pas
       la concordance du rejeu avec la chaîne du verdict ;
  D2 : clause (c) sur les colonnes « 4 marqueurs » de types.csv du produit (rien à lancer en plus) ;
  D3 : rang de chaque récepteur = « rang » de echelle_recepteurs du registre (E5' et E5 de même rang 5) ;
       le bilan publie P en lecture retenue et en lecture stricte.
Le bilan a été écrit pour l'essai croisé : il écrit « SIMULATION » ; sur les prises de la séance, lire
« MESURE (décodage hors ligne de captures à la main) » pour les décodages, CALCUL pour P et S.
Une émission est analysée seule (P n'a de sens que sur une émission). Pour chaque récepteur, SEULE la
PREMIÈRE PRISE VALIDE (contrôle non ÉCHEC, ordre de capture) entre dans le bilan (ADR 0013, Rév. e,
point 2 ; relecture du lot G0 : une prise en ÉCHEC reprise en « -bis » faussait les points 2 et 5, P
et la contiguïté) ; les autres prises du récepteur sont décodées et publiées À PART
(recepteurs.json → autres_prises, K14) ; un récepteur FILMÉ dont aucune prise n'est valide est écrit dans
recepteurs.json → filmes_sans_prise_valide : le bilan le compte comme filmé ne comptant pas (contiguïté
de D-k7, relecture du lot G0-bis), jamais comme absent. Les prises d'une seconde émission (« b ») sont nommées comme
dans la première (E1, E3…). Chaque récepteur porte son RANG dans l'échelle du registre
(echelle_recepteurs → rang : E1 1, E2 2, E3 3, E4 4, E5' 5, E5 5, E6 6 ; décision D3) : le bilan juge la
contiguïté de D-k7 par rang, jamais dans l'ordre des noms de dossiers. recepteurs.json porte aussi les
récepteurs prédits lecteurs par le registre (predits_lecteurs) et les règles appliquées (regles). Aucune
pièce écrite ici ne porte le numéro de série ; run.json, finish.json, pull.json, commands.log et
session.env le portent : ne jamais les copier dans le dépôt.
"""
import argparse
import glob
import json
import os
import shutil
import sys

sys.dont_write_bytecode = True

# ======================================================================================================
# POINT D'AJUSTEMENT de la commande de GMI de la clause (a) (décision D1 du 2026-12-06) : option `--neighbor-eq`
# de `ff1-labreplay ff1-run` (crates/fast/labreplay/src/ff1run.rs). `--fast-decode {x}/dec_eq/rapport` compare
# le rejeu au rapport du VERDICT (dec_eq, décodé avant dans decoder.sh) : le bilan n'accepte la GMI que si
# ff1run_eq/verdict.json atteste la concordance (relecture du lot G0-bis). Les sous-dossiers doivent rester ceux
# que lit tools/ff1h_croise_bilan.py (FF1RUN_EGALISEUR, FF1RUN_PRODUIT, RAPPORT_VERDICT ; colonnes : point
# unique du bilan ; test T19). {x} : dossier de la prise (rx/<étape>).
FF1RUN_EGALISEUR = "ff1run_eq"                      # GMI AVEC égaliseur : clause (a)
FF1RUN_EGALISEUR_OPTIONS = "--neighbor-eq --codes affiche --fast-decode {x}/dec_eq/rapport"
FF1RUN_PRODUIT = "ff1run"                          # GMI du produit, sans égaliseur : publiée
FF1RUN_PRODUIT_OPTIONS = "--codes affiche"
# ======================================================================================================


def lire(p):
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def prises(seance):
    """Étape → (run.json, dossier) des prises FF1-H filmées (cadrages et dossiers écartés exclus)."""
    out = []
    for d in sorted(glob.glob(os.path.join(seance, "*", "run.json"))):
        dd = os.path.dirname(d)
        nom = os.path.basename(dd)
        if "-cadrage-" in nom or "-avant-capture-" in nom:
            continue
        try:
            rj = lire(d)
        except (OSError, ValueError):
            continue
        if rj.get("profile") != "ff1h":
            continue
        out.append((nom, rj, dd))
    return out


def verdict(dd):
    try:
        return lire(os.path.join(dd, "check.json")).get("verdict")
    except (OSError, ValueError):
        return "non contrôlée"


def recepteur_de(nom, plan_b):
    """Récepteur d'une prise : GC-E5p → E5p ; GC-E3-bis → E3 ; GC-E1b (seconde émission) → E1."""
    etape = nom.split("-", 2)
    tete = etape[1]
    if tete.endswith("b") and "-".join(etape[:2]) in plan_b:
        tete = tete[:-1]
    return tete


def instant(rj):
    try:
        return int(rj.get("captured_unix") or 0)
    except (TypeError, ValueError):
        return 0


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    ap = argparse.ArgumentParser(description="Décodages de la séance G (après la séance)")
    ap.add_argument("--seance", required=True)
    ap.add_argument("--emission")
    o = ap.parse_args()
    S = o.seance.replace("\\", "/").rstrip("/")
    try:
        reg = lire(os.path.join(S, "registre_G.json"))
    except (OSError, ValueError) as e:
        print(f"registre de la séance illisible : {e} ; code 2")
        return 2
    ps = prises(S)
    par_em = {}
    for nom, rj, dd in ps:
        par_em.setdefault((rj.get("emission") or {}).get("id") or "?", []).append((nom, rj, dd))
    if not o.emission:
        for eid, lst in par_em.items():
            print(f"émission {eid} : " + ", ".join(f"{n} ({verdict(d)})" for n, _, d in lst))
        print(f"analyse_G : {len(ps)} prise(s) FF1-H, {len(par_em)} émission(s) ; code 0")
        return 0
    lst = par_em.get(o.emission)
    if not lst:
        print(f"analyse_G : émission {o.emission} sans prise ; code 2")
        return 2
    em = lire(os.path.join(S, "emissions", o.emission, "emission.json"))
    if em.get("etat") == "vivante":
        print("analyse_G : l'émission est VIVANTE : arrêter d'abord (emission_arreter) ; aucun décodage pendant "
              "l'émission ; code 2")
        return 2
    prog = next(p for p, v in reg["programmes"].items() if v["program"] == em["program"])
    fnom = reg["programmes"][prog]["fichier"]
    sha = reg["fichiers"][fnom]["sha256"]
    if em["file"]["sha256"] != sha:
        print(f"analyse_G : fichier émis {em['file']['sha256']} ≠ registre {sha} ; code 1")
        return 1
    plan_b = {r["etape"] for r in reg["rafales"] if r["etape"].endswith("b")}
    s_mode = {e["etape"]: e["s_mode_0_95"] for e in reg["echelle_recepteurs"]}
    secs = {r["etape"]: r["secondes"] for r in reg["rafales"]}
    modes = {r["etape"]: r["mode"] for r in reg["rafales"]}
    A = os.path.join(S, "analyse", o.emission).replace("\\", "/")
    os.makedirs(os.path.join(A, "rx"), exist_ok=True)
    journal = em["txlog"]
    shutil.copyfile(journal, os.path.join(A, "tx_txlog.jsonl"))
    with open(journal, encoding="utf-8") as f:
        etats = sum(1 for ln in f if '"type":"state"' in ln.replace(" ", ""))
    # Binaires figés de la séance (env_G.sh : VQ_RX, VQ_LABREPLAY ; sinon DOSSIER/bin) ; une doublure
    # (script, séance factice) passe par bash.
    rx = os.environ.get("VQ_RX") or f"{S}/bin/vorqalux.exe"
    lr = os.environ.get("VQ_LABREPLAY") or f"{S}/bin/ff1-labreplay.exe"

    def exe(p):
        p = p.replace("\\", "/")
        return f'"{p}"' if p.lower().endswith(".exe") else f'bash "{p}"'

    # Rang de contiguïté (D3) : celui du registre (E5' et E5 de même rang) ; registre antérieur sans rang :
    # position dans l'échelle (ancien ordre, E5' avant E5).
    rang = {e["etape"]: e.get("rang", i + 1) for i, e in enumerate(reg["echelle_recepteurs"])}
    pred = reg["programmes"][prog].get("predictions_0_95", {}).get("recepteurs", {})
    predits = [("E5p" if e == "E5'" else e) for e, v in pred.items() if v.get("types_admis_predits")]
    # Première prise VALIDE (contrôle non ÉCHEC, rafale constatée et rapatriée) de chaque récepteur, dans
    # l'ordre de capture ; les autres prises du récepteur sont publiées à part.
    par_rec, retenues, autres = {}, {}, []
    for nom, rj, dd in sorted(lst, key=lambda x: (instant(x[1]), x[0])):
        par_rec.setdefault(recepteur_de(nom, plan_b), []).append((nom, rj, dd))
    for r, prs in par_rec.items():
        for nom, rj, dd in prs:
            jeux = glob.glob(os.path.join(dd, "capture", "*", "meta.json"))
            v = verdict(dd)
            if r not in retenues and jeux and v not in ("ÉCHEC", "non contrôlée"):
                retenues[r] = (nom, rj, dd)
            else:
                autres.append((r, nom, rj, dd, "aucun jeu rapatrié" if not jeux else
                               (f"contrôle {v}" if v in ("ÉCHEC", "non contrôlée") else "prise suivante du récepteur")))
    recs, lignes = [], ["#!/usr/bin/env bash",
                        f"# Décodages de l'émission {o.emission} ({prog}, {em['program']}) : commandes de "
                        "FF1_A5_types_meles.md § 1, binaires figés de la séance. Reprise : relancer (fait = sauté).",
                        "set -u", f"RX=({exe(rx)})", f"LR=({exe(lr)})", f"cd {A}",
                        "d() { local o=$1; shift; if [ -f \"$o/rapport/summary.json\" ]; then echo \"$o : déjà fait\"; "
                        "return 0; fi; \"${RX[@]}\" fast-decode \"$@\" --out \"$o\" --force > \"$o.log\" 2>&1; "
                        "echo \"$o : code $? (0 PASS, 2 INCOMPLETE, 3 FAIL, 4 REFUSED, 5 NOTHING_RECEIVED)\"; }"]
    hors_bilan = []
    for r, nom, rj, dd, raison in autres:
        print(f"   {nom} ({r}) : HORS BILAN, publiée à part : {raison}")
        hors_bilan.append({"nom": r, "etape": nom, "controle": verdict(dd), "raison": raison, "dossier": f"rx/{nom}"})
    # Récepteurs FILMÉS dont AUCUNE prise n'est valide (relecture du lot G0-bis) : le bilan les compte comme
    # filmés ne comptant pas (contiguïté de D-k7 (ii) : « tous les récepteurs FILMÉS plus forts comptent ») ;
    # les retirer gonflerait P. Leurs prises restent décodées et publiées à part (autres_prises).
    sans_valide = []
    for r in sorted(set(par_rec) - set(retenues), key=lambda r: rang.get(r, 99)):
        nom, rj, dd = par_rec[r][0]
        etape_plan = nom.split("-bis")[0]
        base = etape_plan[:-1] if etape_plan in plan_b else etape_plan
        sfx = base.split("-", 1)[1]
        raisons = "; ".join(x[4] for x in autres if x[0] == r)
        print(f"   {r} : FILMÉ SANS PRISE VALIDE ({raisons}) : au bilan, ne compte pas")
        sans_valide.append({"nom": r, "rang": rang.get(sfx), "etape": nom, "capteur": rj.get("size"),
                            "echelle": s_mode.get(sfx), "flou": 0, "secondes": secs.get(etape_plan),
                            "controle": verdict(dd), "raison": raisons})
    a_decoder = [(r, *retenues[r], True) for r in sorted(retenues, key=lambda r: rang.get(r, 99))]
    a_decoder += [(r, nom, rj, dd, False) for r, nom, rj, dd, raison in autres if raison != "aucun jeu rapatrié"]
    for r, nom, rj, dd, retenue in a_decoder:
        jeux = sorted(glob.glob(os.path.join(dd, "capture", "*", "meta.json")))
        J = os.path.dirname(jeux[-1]).replace("\\", "/")
        etape_plan = nom.split("-bis")[0]
        base = etape_plan[:-1] if etape_plan in plan_b else etape_plan
        sfx = base.split("-", 1)[1]
        if retenue:
            recs.append({"nom": r, "rang": rang.get(sfx), "dossier": f"rx/{nom}", "capteur": rj.get("size"),
                         "echelle": s_mode.get(sfx), "flou": 0, "secondes": secs.get(etape_plan), "etape": nom,
                         "controle": verdict(dd)})
        x = f"rx/{nom}"
        os.makedirs(os.path.join(A, x), exist_ok=True)
        lignes.append(f"# {nom} ({rj.get('size')}, contrôle {verdict(dd)})")
        lignes.append(f'd {x}/dec_eq --capture "{J}" --expect-sha256 {sha} --neighbor-eq      # verdict')
        lignes.append(f'd {x}/dec --capture "{J}" --expect-sha256 {sha}                    # publié, sans égaliseur')
        if modes.get(etape_plan) == "1920x1080":        # mode du PLAN (condition 5 : prise 1920 × 1080)
            lignes.append(f'd {x}/dec_xd --capture "{J}" --expect-sha256 {sha} --neighbor-eq --types exclude-densest'
                          "      # condition 5")
        for sous, opts, quoi in ((FF1RUN_EGALISEUR, FF1RUN_EGALISEUR_OPTIONS, "GMI par type AVEC égaliseur : clause (a), D1"),
                                 (FF1RUN_PRODUIT, FF1RUN_PRODUIT_OPTIONS, "GMI du produit, sans égaliseur : publiée")):
            lignes.append(f'[ -f {x}/{sous}/types_rejeu.csv ] || {{ "${{LR[@]}}" ff1-run --capture "{J}" --file "{S}/{fnom}" '
                          f'--txlog "{dd.replace(chr(92), "/")}/tx_log.jsonl" --out {x}/{sous} {opts.format(x=x)} > {x}/{sous}.log '
                          f'2>&1; echo "{x}/{sous} : code $? (0 cohérent)"; }}      # {quoi}')
    cfg = {"programme": prog, "texte": em["program"], "taille": reg["fichiers"][fnom]["octets"], "sha256": sha,
           "ecran": reg["emission"]["ecran"], "module": reg["emission"]["module_M"], "tenue": reg["emission"]["tenue"],
           "etats_emis": etats, "emission": o.emission, "nature": "MESURE (captures à la main, décodage hors ligne)",
           "ordre": ("rang de l'échelle du registre (echelle_recepteurs → rang ; E5' et E5 de même rang, D3) ; première "
                     "prise valide de chaque récepteur"),
           "predits_lecteurs": predits,
           "regles": {d["cle"]: {"nom": d.get("nom"), "choix": d.get("choix"), "date": d.get("date")}
                      for d in reg.get("decisions", [])},
           "recepteurs": recs, "autres_prises": hors_bilan, "filmes_sans_prise_valide": sans_valide}
    with open(os.path.join(A, "recepteurs.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(cfg, f, ensure_ascii=False, indent=1)
    gel = sorted(glob.glob(os.path.join(S, "gel-*", "bilan", "ff1h_croise_bilan.py")))
    bilan = gel[-1].replace(chr(92), "/") if gel else "tools/ff1h_croise_bilan.py"
    lignes.append(f'echo "decoder.sh : fini ; bilan : python -I -X utf8 {bilan} --work {A}"')
    with open(os.path.join(A, "decoder.sh"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lignes) + "\n")
    print(f"   {len(recs)} prise(s) au bilan : " + ", ".join(f"{r['etape']} → {r['nom']}" for r in recs)
          + (f" ; {len(hors_bilan)} publiée(s) à part" if hors_bilan else "")
          + (f" ; filmé(s) sans prise valide (au bilan, ne comptent pas) : {', '.join(x['nom'] for x in sans_valide)}"
             if sans_valide else ""))
    print(f"analyse_G : {A}/decoder.sh et recepteurs.json écrits ({etats} états dans le journal) ; code 0")
    return 0


if __name__ == "__main__":
    sys.exit(main())
