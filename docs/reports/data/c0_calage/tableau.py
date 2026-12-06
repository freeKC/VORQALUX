#!/usr/bin/env python3
"""Tables du rapport docs/reports/C0_calage.md (séance C0 courte du 2026-12-05).

Deux usages (Python standard seulement : python -I -X utf8 tableau.py ...) :

  tableau.py --extraire [--verifier-copies]
      Lit le dossier de séance (LECTURE SEULE) et les décodages avec égaliseur de l'orchestrateur,
      puis écrit dans ce dossier : seance/etapes.csv, seance/fast_decode.csv, SHA256SUMS (et
      seance/copies_E.csv avec --verifier-copies, qui hache les copies des bruts sur E:).
      Aucun numéro de série, aucun nom de machine, aucun chemin de compte n'est recopié.

  tableau.py
      Relit les pièces du dépôt (seance/, ff1/, labo/, geometrie/, k4/) et écrit tableau.md :
      toutes les tables du rapport, avec la pièce de chaque nombre. Aucune donnée hors dépôt.

Téléphone TENU À LA MAIN pendant toute la séance (fait établi par l'utilisateur après la séance) :
toutes les rafales sont des prises à la main distinctes ; le décodage est hors ligne.
"""

import argparse
import csv
import hashlib
import json
import os
import re
import sys

ICI = os.path.dirname(os.path.abspath(__file__))
SEANCE = "D:/dev/VORQALUX/work/lab/seanceC0-20261205"
NEQ = "D:/dev/VORQALUX/work/ff1/C0"
COPIES = "E:/VORQALUX_debord/seanceC0-20261205"

# Étapes filmées, dans l'ordre de la séance (plan_C0.tsv, colonne step ; le cadrage a un suffixe).
FILMEES = [
    "A-reglage-cadrage-180110", "A-m1", "A-m5", "A-m3", "A-m6", "A-d3", "A-d6",
    "F-r6", "F-t3", "F-z3", "F-z3b",
]
NON_FILMEES = ["A-d1", "A-d5", "F-m3", "F-z6", "F-r1-c0", "F-m5", "F-z5", "F-z6b", "A-a2"]
FF1 = ["F-r6", "F-t3", "F-z3", "F-z3b"]


# ----------------------------------------------------------------------------------------------
# Outils communs
# ----------------------------------------------------------------------------------------------

def lire_csv(rel):
    with open(os.path.join(ICI, rel), encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def ecrire_csv(rel, champs, lignes):
    chemin = os.path.join(ICI, rel)
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    with open(chemin, "w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=champs, lineterminator="\n")
        w.writeheader()
        for l in lignes:
            w.writerow(l)


def fr(x, nd=1, signe=False):
    """Nombre à la française : virgule décimale, espace des milliers."""
    if x is None or x == "":
        return "—"
    if isinstance(x, str):
        try:
            x = float(x)
        except ValueError:
            return x
    s = f"{x:+,.{nd}f}" if signe else f"{x:,.{nd}f}"
    return s.replace(",", " ").replace(".", ",")


def pct(a, b):
    return (a / b - 1.0) * 100.0


def table(entete, lignes):
    out = ["| " + " | ".join(entete) + " |", "|" + "---|" * len(entete)]
    for l in lignes:
        out.append("| " + " | ".join(str(c) for c in l) + " |")
    return "\n".join(out)


# ----------------------------------------------------------------------------------------------
# Extraction depuis la séance (hors dépôt, lecture seule)
# ----------------------------------------------------------------------------------------------

def lire_check(etape):
    chemin = os.path.join(SEANCE, etape, "check.txt")
    cles, verdict = {}, ""
    with open(chemin, encoding="utf-8") as f:
        for n, ligne in enumerate(f):
            if n == 0:
                m = re.match(r"== .* : (\S+) \(", ligne)
                verdict = m.group(1) if m else ""
                continue
            m = re.match(r"  ([a-z0-9_]+) = (.*)$", ligne.rstrip("\n"))
            if m:
                cles[m.group(1)] = m.group(2)
    return verdict, cles


def sha256_fichier(chemin):
    h = hashlib.sha256()
    with open(chemin, "rb") as f:
        while True:
            b = f.read(8 << 20)
            if not b:
                break
            h.update(b)
    return h.hexdigest()


def extraire(verifier_copies):
    lignes, sums, copies = [], [], []
    for etape in FILMEES:
        d = os.path.join(SEANCE, etape)
        verdict, ck = lire_check(etape)
        run = json.load(open(os.path.join(d, "run.json"), encoding="utf-8"))
        txc = json.load(open(os.path.join(d, "tx_check.json"), encoding="utf-8"))
        jeu = run.get("set") or ""
        heure = ""
        m = re.search(r"_(\d{2})(\d{2})(\d{2})$", jeu)
        if m:
            heure = f"{m.group(1)}:{m.group(2)}:{m.group(3)}"
        off_p = os.path.join(d, "offload.json")
        off = json.load(open(off_p, encoding="utf-8")) if os.path.exists(off_p) else None
        rel_brut, taille, sha, src_sha, dech = f"capture/{jeu}/luma.raw", "", "", "", "non fait"
        if off:
            for fi in off.get("files", []):
                if str(fi.get("path", "")).endswith("luma.raw"):
                    rel_brut, taille, sha = fi["path"], fi["size"], fi["sha256"]
                    src_sha = "offload.json (vérifié par la machine de calcul)"
            dech = f"{off.get('mib_s')} Mio/s, {off.get('date', '')[:16]}"
        brut_d = os.path.exists(os.path.join(d, rel_brut))
        copie = os.path.join(COPIES, etape, rel_brut)
        copie_ok = os.path.exists(copie)
        taille_copie = os.path.getsize(copie) if copie_ok else ""
        if not sha and copie_ok:
            sha = sha256_fichier(copie)
            taille = taille_copie
            src_sha = "calculé sur la copie E: (déchargement pas encore fait)"
        if verifier_copies and copie_ok:
            h = sha if src_sha.startswith("calculé") else sha256_fichier(copie)
            copies.append({"etape": etape, "brut": rel_brut, "taille_copie": taille_copie,
                           "sha256_copie": h, "sha256_reference": sha,
                           "reference": src_sha, "identique": "oui" if h == sha else "NON"})
        if sha:
            sums.append(f"{sha}  {etape}/{rel_brut}")
        lignes.append({
            "etape": etape, "heure_debut_capture": heure,
            "capture": ck.get("capture", ""), "ips": ck.get("sensor_fps", ""),
            "images": ck.get("frame_count", ""), "images_perdues": ck.get("dropped_total", ""),
            "volume_gib": ck.get("volume_gib", ""), "controle": verdict,
            "emetteur": txc.get("verdict", ""),
            "etats_prolonges_rafale": (f"{txc['etats_prolonges_rafale']} / {txc['etats_rafale']}"
                                       if "etats_prolonges_rafale" in txc else ""),
            "ecran": run.get("display", ""), "hdr_actif": ck.get("hdr_actif", ""),
            "mise_au_point_dpt": ck.get("focus_distance_median_dpt", ""),
            "thermique_fin": ck.get("thermal_end", ""),
            "rapatriement_mib_s": ck.get("pull_mib_s", ""),
            "dechargement": dech,
            "brut_present_sur_D": "oui" if brut_d else "non (supprimé après déchargement vérifié)",
            "copie_E": "oui" if copie_ok else "non",
            "luma_octets": taille, "sha256": sha, "source_sha256": src_sha,
            "decodage_fast_decode": ck.get("decodage", ""),
        })
    ecrire_csv("seance/etapes.csv", list(lignes[0].keys()), lignes)
    with open(os.path.join(ICI, "SHA256SUMS"), "w", encoding="utf-8", newline="\n") as f:
        f.write("# SHA-256 des bruts luma.raw de la séance C0 (chemins relatifs à seanceC0-20261205/) ;\n")
        f.write("# source par étape : seance/etapes.csv (colonne source_sha256).\n")
        for s in sums:
            f.write(s + "\n")
    if verifier_copies:
        ecrire_csv("seance/copies_E.csv", list(copies[0].keys()), copies)

    dec = []
    for etape in FF1:
        for variante, base in (("produit", os.path.join(SEANCE, etape, "decode", "rapport")),
                               ("--neighbor-eq", os.path.join(NEQ, f"{etape}-neq", "rapport"))):
            s = json.load(open(os.path.join(base, "summary.json"), encoding="utf-8"))
            c = s["codes"][0]
            dec.append({
                "etape": etape, "variante": variante, "statut": s["status"],
                "code": s["format"]["code"], "images": s["frames"],
                "images_verrouillees": s["frames_locked"], "etats_decodes": s["states_decoded"],
                "etats_jamais_decodes": s["states_missing"],
                "images_par_etat": round(s["observations_per_state"], 2),
                "blocs_affiches": s["blocks_shown"], "blocs_decodes": s["blocks_decoded"],
                "pertes_pct": round(100 * s["block_loss"], 4),
                "pertes_avec_jamais_decodes_pct": round(100 * s["block_loss_with_missing_states"], 4),
                "iterations_moyennes": round(c["iterations"] / c["blocks"], 2), "iterations_max": c["iterations_max"],
                "fragments_verifies": f"{s['chunks_verified']} / {s['chunk_count']}",
                "sha256_identique": s.get("expected_match"),
                "debit_fichier_kio_s": "" if s.get("useful_kio_s") is None else round(s["useful_kio_s"], 1),
                "secondes_jusqu_au_fichier": "" if s.get("seconds_useful_to_complete") is None
                else round(s["seconds_useful_to_complete"], 3),
                "etats_s": round(s["states_per_s"], 3),
                "net_calc_kio_s": round(s["net_calc_kio_s"], 1),
                "symboles_stockes": s["ingest"]["symbols_stored"],
                "symboles_neufs_jusqu_au_fichier": s.get("new_symbols_to_complete") or "",
            })
    ecrire_csv("seance/fast_decode.csv", list(dec[0].keys()), dec)
    print("écrit : seance/etapes.csv, seance/fast_decode.csv, SHA256SUMS"
          + (", seance/copies_E.csv" if verifier_copies else ""))


# ----------------------------------------------------------------------------------------------
# Tables du rapport (depuis les pièces du dépôt)
# ----------------------------------------------------------------------------------------------

def t_seance():
    et = lire_csv("seance/etapes.csv")
    rows = [[e["etape"], e["heure_debut_capture"], e["capture"], fr(e["ips"], 0), e["images"],
             e["images_perdues"], e["controle"], e["emetteur"], e["etats_prolonges_rafale"] or "—", e["ecran"],
             fr(e["mise_au_point_dpt"], 3), e["thermique_fin"], fr(e["rapatriement_mib_s"], 1),
             fr(e["dechargement"].split(" ")[0], 1), e["decodage_fast_decode"] or "—"] for e in et]
    out = ["## T1. Étapes filmées et contrôles (MESURE de séance ; pièce seance/etapes.csv)", "",
           table(["étape", "début", "capture", "i/s", "images", "perdues", "contrôle", "émetteur",
                  "états prolongés (rafale)", "écran", "mise au point (dpt)", "thermique fin",
                  "rapatriement (Mio/s)", "déchargement (Mio/s)", "fast-decode"], rows), "",
           "Non filmées (NOT RUN) : " + ", ".join(NON_FILMEES) + "."]
    def sec(h):
        hh, mm, ss = (int(x) for x in h.split(":"))
        return hh * 3600 + mm * 60 + ss
    heures = {e["etape"]: e["heure_debut_capture"] for e in et}
    ecarts = []
    for a_, b_ in (("A-reglage-cadrage-180110", "F-r6"), ("F-r6", "F-t3")):
        d = sec(heures[b_]) - sec(heures[a_])
        ecarts.append(f"{a_.replace('A-reglage-cadrage-180110', 'cadrage')} → {b_} : {d // 60} min {d % 60} s")
    out += ["", "CALCUL sur les heures de début : " + " ; ".join(ecarts) + "."]
    copies = os.path.join(ICI, "seance/copies_E.csv")
    if os.path.exists(copies):
        c = lire_csv("seance/copies_E.csv")
        n_ok = sum(1 for x in c if x["identique"] == "oui")
        out += ["", f"Copies des bruts sur E: hachées (pièce seance/copies_E.csv) : {n_ok} / {len(c)} "
                "identiques au SHA-256 de référence (colonne reference)."]
    return "\n".join(out)


def t_decodage():
    d = lire_csv("seance/fast_decode.csv")
    rows = [[x["etape"], x["variante"], x["statut"], x["code"],
             f"{x['images_verrouillees']} / {x['images']}", x["etats_decodes"],
             x["etats_jamais_decodes"], f"{x['blocs_decodes']} / {x['blocs_affiches']}",
             fr(x["pertes_pct"], 4), fr(x["pertes_avec_jamais_decodes_pct"], 4),
             fr(x["iterations_moyennes"], 2), x["fragments_verifies"],
             fr(x["debit_fichier_kio_s"], 1) if x["debit_fichier_kio_s"] else "—",
             fr(x["net_calc_kio_s"], 1), fr(x["etats_s"], 3)] for x in d]
    by = {(x["etape"], x["variante"]): x for x in d}
    t3 = by[("F-t3", "produit")]
    z3 = by[("F-z3", "produit")]
    z3b = by[("F-z3b", "produit")]
    besoin = int(t3["symboles_neufs_jusqu_au_fichier"])
    # Borne (ajout après relecture : comparer des grandeurs de même nature) : un état au code 0
    # porte au plus B·m − 1 = 58 × 3 − 1 = 173 symboles ; F-z3 et F-z3b décodent 466 états.
    borne_z3 = int(z3["etats_decodes"]) * 173
    borne_z3b = int(z3b["etats_decodes"]) * 173
    out = ["## T2. Décodages fast-decode du produit (MESURE de capture décodée hors ligne ; "
           "pièce seance/fast_decode.csv)", "",
           table(["étape", "décodeur", "statut", "code", "images verr.", "états décodés",
                  "jamais décodés", "blocs décodés", "pertes %", "pertes % (avec jamais décodés)",
                  "itérations", "fragments", "débit de fichier (Kio/s)", "NET calculé (Kio/s)",
                  "états/s"], rows), "",
           "CALCUL (même pièce) : sur F-t3, le fichier a demandé "
           f"{fr(besoin, 0)} symboles neufs (F-t3 en stocke {fr(int(t3['symboles_stockes']), 0)}). "
           f"Borne : F-z3 décode {z3['etats_decodes']} états × 173 symboles au code 0 = {fr(borne_z3, 0)} "
           f"symboles au plus (F-z3b : {fr(borne_z3b, 0)}), moins que les {fr(besoin, 0)} nécessaires. "
           f"Symboles stockés : F-z3 {fr(int(z3['symboles_stockes']), 0)}, F-z3b {fr(int(z3b['symboles_stockes']), 0)}. "
           f"NET calculé × 31 s : F-z3 {fr(float(z3['net_calc_kio_s']) * 31 / 1024, 1)} Mio, "
           f"F-z3b {fr(float(z3b['net_calc_kio_s']) * 31 / 1024, 1)} Mio, pour un fichier de 24 Mio. "
           f"Durée sans perte pour {fr(besoin, 0)} symboles à 173 par état et {fr(z3['etats_s'], 3)} états/s : "
           f"{fr(besoin / 173 / float(z3['etats_s']), 1)} s.",
           "",
           "CALCUL : rapport des itérations LDPC moyennes sans / avec égaliseur : " + " ; ".join(
               f"{e} × {fr(float(by[(e, 'produit')]['iterations_moyennes']) / float(by[(e, '--neighbor-eq')]['iterations_moyennes']), 2)}"
               for e in FF1) + "."]
    return "\n".join(out)


def gmi_sans_incident_k4():
    """GMI de F-r6 sans l'incident (REJEU ff1-edge en deux plages, une cellule sur 4), lue dans
    k4/types_admis.csv ; ff1/k1.csv reprend pour cette sélection la GMI de toute la capture."""
    g = {}
    for r in lire_csv("k4/types_admis.csv"):
        if r["capture"] == "F-r6" and r["selection"] == "sans_incident" and r["code"] == "0":
            g[r["variante"]] = float(r["gmi"])
    return g


def t_k1():
    codes = lire_csv("ff1/codes.csv")
    k1 = {(r["capture"], r["selection"]): r for r in lire_csv("ff1/k1.csv")}
    gsi = gmi_sans_incident_k4()
    rows = []
    for cap, sel in (("F-r6", "toutes"), ("F-r6", "sans_incident"), ("F-t3", "toutes"),
                     ("F-z3", "toutes"), ("F-z3b", "toutes")):
        for var in ("produit", "egaliseur"):
            cs = [r for r in codes if r["capture"] == cap and r["selection"] == sel and r["variante"] == var]
            cs.sort(key=lambda r: int(r["code"]))
            cell = []
            for r in cs:
                net = r["net_d5_kio_s"]
                cell.append(fr(r["p_affiches_pct"], 3) + (" / " + fr(net, 1) if net != "non publiable" else " / np"))
            kr = k1[(cap, sel)]
            fal = kr["falaise_produit"] if var == "produit" else kr["falaise_egaliseur"]
            gmi = kr["gmi_produit"] if var == "produit" else kr["gmi_egaliseur"]
            gtxt = fr(gmi, 4)
            if sel == "sans_incident" and var in gsi:
                gtxt += f" (toute la capture ; sans l'incident {fr(gsi[var], 4)})"
            rows.append([cap, cs[0]["mode"], sel, "produit" if var == "produit" else "égaliseur",
                         gtxt, fal] + cell)
    return "\n".join([
        "## T3. K1 : pertes p (% des blocs des états affichés) / NET D5 (Kio/s) par code (CALCUL sur "
        "REJEU ; pièces ff1/codes.csv, ff1/k1.csv ; np = non publiable, ε_D5 > 10 %)", "",
        "Récepteurs = modes de capture du même appareil, en séquence ; ils diffèrent aussi par le traitement "
        "d'image du téléphone (mention de l'ADR 0013 D5). Écart à D5 : téléphone tenu à la main, sans support.", "",
        table(["capture", "mode", "sélection", "décodeur", "GMI", "falaise ≤ 1 %",
               "code 0", "code 1", "code 2", "code 3", "code 4", "code 5", "code 6"], rows), "",
        "GMI de la ligne sans_incident : ff1/k1.csv reprend celle de toute la capture (ff1-run pour le produit) ; "
        "la GMI sans l'incident (ff1-edge, deux plages, une cellule sur 4) vient de k4/types_admis.csv. "
        "En NET D5 à ε = 10 % fixe, la perte n'intervient que par le seuil ε_D5 ≤ 10 % : pour F-r6 sans_incident, "
        "la cadence reste celle de toute la rafale (622 états en 31,1 s) ; à cadence réelle, voir k4/resume_k4.txt § 2 bis."])


def eq4k(capture):
    """Facteur vers l'équivalent 4K (pixels d'une image 3840 × 2160) : 2 pour les captures 1920 × 1080
    et les rejeux réduits ÷2, 1 pour F-r6 (3840 × 2160)."""
    return 1.0 if capture == "F-r6" else 2.0


def t_gain_egaliseur():
    cap = {r["capture"]: r for r in lire_csv("ff1/captures.csv")}
    rows = []
    for c in ("F-r6", "F-t3", "F-z3", "F-z3b", "F-r6_x2_s0", "F-r6_x2_s0.4", "F-r6_x2_s0.8"):
        r = cap[c]
        gp, ge = float(r["gmi_produit_run"]), float(r["gmi_egaliseur_edge"])
        gpe = float(r["gmi_produit_edge"])
        nature = "MESURE" if c in ("F-r6", "F-t3", "F-z3", "F-z3b") else "REJEU réduit"
        rows.append([c, r["mode"], f"{fr(r['echelle_mediane'], 4)} ({nature})",
                     fr(float(r["echelle_mediane"]) * eq4k(c), 4), fr(gp, 4), fr(gpe, 4), fr(ge, 4),
                     "× " + fr(ge / gp, 3), "× " + fr(ge / gpe, 3),
                     fr(2048.4 * gp, 1), fr(2048.4 * ge, 1)])
    z3, z3b = cap["F-z3"], cap["F-z3b"]
    out = ["## T4. GMI par capture et gain de l'égaliseur (REJEU ; rapport : CALCUL ; pièce ff1/captures.csv)", "",
           table(["capture", "mode", "échelle médiane (unité de la capture)", "échelle médiane éq. 4K (CALCUL)",
                  "GMI produit (ff1-run, toutes cellules)", "GMI produit (ff1-edge, une cellule sur 4)",
                  "GMI égaliseur (ff1-edge, une cellule sur 4)", "gain (égaliseur ff1-edge / produit ff1-run)",
                  "gain à échantillon égal (ff1-edge / ff1-edge)",
                  "R* produit (Kio/s)", "R* égaliseur (Kio/s)"], rows), "",
           "Échelle : pixels capteur par pixel d'écran dans l'image de la capture ; éq. 4K = × 3840 / largeur "
           "(× 2 pour 1920 × 1080 et pour les rejeux ÷2). L'échelle des rejeux réduits est lue sur l'image "
           "réduite (REJEU), pas mesurée sur une capture physique.", "",
           "R* = 2 048,4 × GMI Kio/s : repère du plan § 0, jamais critère (CALCUL).", "",
           "CALCUL, 60 contre 30 i/s (F-z3b contre F-z3) : GMI du produit "
           f"{fr(pct(float(z3b['gmi_produit_run']), float(z3['gmi_produit_run'])), 1, True)} %, "
           f"GMI de l'égaliseur {fr(pct(float(z3b['gmi_egaliseur_edge']), float(z3['gmi_egaliseur_edge'])), 1, True)} %."]
    # eᵢ = Dᵢ / R*ᵢ (ADR 0013, D1 « Toute mesure est publiée avec eᵢ ») : Dᵢ = NET D5 au code de la
    # falaise K1 (≤ 1 % de pertes), R*ᵢ = 2 048,4 × GMI du même décodeur. Ajout après relecture.
    codes = lire_csv("ff1/codes.csv")
    k1 = {(r["capture"], r["selection"]): r for r in lire_csv("ff1/k1.csv")}
    gsi = gmi_sans_incident_k4()
    rows = []
    for (c, sel) in (("F-r6", "toutes"), ("F-r6", "sans_incident"), ("F-t3", "toutes"), ("F-z3", "toutes"),
                     ("F-z3b", "toutes"), ("F-r6_x2_s0", "toutes"), ("F-r6_x2_s0", "sans_incident"),
                     ("F-r6_x2_s0.4", "toutes"), ("F-r6_x2_s0.4", "sans_incident"),
                     ("F-r6_x2_s0.8", "toutes")):
        for var in ("produit", "egaliseur"):
            kr = k1[(c, sel)]
            fal = kr["falaise_produit"] if var == "produit" else kr["falaise_egaliseur"]
            if c == "F-r6" and sel == "sans_incident":
                g, src = gsi[var], "sans l'incident, k4/types_admis.csv"
            else:
                g = float(cap[c]["gmi_produit_run"] if var == "produit" else cap[c]["gmi_egaliseur_edge"])
                src = "toute la capture" + (", non recalculée sans l'incident" if sel == "sans_incident" else "")
            rstar = 2048.4 * g
            if fal == "aucun":
                d, e = "—", "— (aucun code ≤ 1 %)"
            else:
                r = next(x for x in codes if x["capture"] == c and x["selection"] == sel and x["variante"] == var
                         and x["code"] == fal)
                d = r["net_d5_kio_s"]
                e = fr(float(d) / rstar, 3) if d != "non publiable" else "np"
                d = fr(d, 1) if d != "non publiable" else "np"
            rows.append([c, sel, "produit" if var == "produit" else "égaliseur", fal, d, f"{fr(g, 4)} ({src})",
                         fr(rstar, 1), e])
    out += ["", "eᵢ = Dᵢ / R*ᵢ (ADR 0013 D1), avec Dᵢ = NET D5 au code de la falaise K1 (CALCUL sur REJEU ; "
            "pièces ff1/codes.csv, ff1/k1.csv, ff1/captures.csv, k4/types_admis.csv ; eᵢ > 1 est possible et se dit ; "
            "en sélection sans_incident, Dᵢ garde la cadence de toute la rafale, voir k4/resume_k4.txt § 2 bis) :", "",
            table(["capture", "sélection", "décodeur", "code de la falaise", "Dᵢ = NET D5 (Kio/s)", "GMI",
                   "R*ᵢ (Kio/s)", "eᵢ"], rows)]
    return "\n".join(out)


def t_k2():
    k2 = lire_csv("ff1/k2.csv")
    cap = {r["capture"]: r for r in lire_csv("ff1/captures.csv")}
    rows = [[r["rejeu"], fr(r["sigma_px"], 1), r["selection_rejeu"],
             "produit" if r["variante"] == "produit" else "égaliseur",
             f"{fr(r['gmi_rejeu'], 4)} / {fr(r['gmi_directe'], 4)} ({fr(r['ecart_gmi_rel_pct'], 1, True)} %)",
             " ; ".join(fr(r[f"ecart{i}_points"], 2, True) for i in range(5)),
             r["classement_ok"], r["K2_tient_lieu"]] for r in k2]
    e_rej, e_dir = float(cap["F-r6_x2_s0"]["echelle_mediane"]), float(cap["F-t3"]["echelle_mediane"])
    out = ["## T5. K2, FF1 : F-r6 réduite ÷2 contre F-t3 directe (REJEU ; pièces ff1/k2.csv, ff1/captures.csv)", "",
           table(["rejeu", "σ (px)", "sélection", "décodeur", "GMI rejeu / directe (écart)",
                  "écarts de pertes codes 0 à 4 (points)", "classement identique", "K2 tenu"], rows), "",
           f"Écart de pose (captures.csv) : échelle médiane de la F-r6 réduite {fr(e_rej, 4)} (REJEU, lue sur "
           f"l'image réduite ; = 1,0407 / 2 en éq. 4K : {fr(2 * e_rej, 4)}) contre {fr(e_dir, 4)} pour F-t3 "
           f"(MESURE ; éq. 4K {fr(2 * e_dir, 4)}), soit {fr(pct(e_rej, e_dir), 1, True)} % (CALCUL) ; deux prises à la main.",
           "",
           "Sélection sans_incident : les pertes du rejeu réduit sont recomptées sans les 20 états, mais sa GMI "
           "(colonne « GMI rejeu ») reste celle de toute la capture réduite (non recalculée)."]
    # Volet labo
    v = lire_csv("labo/validation_rejeu_resume.csv")
    rows = [[r["source"], fr(r["facteur"], 4).rstrip("0").rstrip(","), r["facteur_type"], fr(r["sigma_px"], 1),
             r["tons"], r["cible"],
             fr(r["ecart_echelle_rejeu_sur_cible_pc"], 2, True), fr(100 * float(r["ecart_relatif_median"]), 1, True),
             fr(100 * float(r["ecart_absolu_max"]), 1), fr(r["ecart_points_blocs_max"], 2),
             r["conditions_classement_RS_identique"], r["lecture_K2_labo"]] for r in v]
    out += ["", "## T6. K2, volet labo (lecture ADAPTÉE : I dure ± 10 %, blocs RS ± 2 points, classement ; "
            "REJEU NON VALIDÉ ; pièce labo/validation_rejeu_resume.csv)", "",
            table(["source", "÷", "facteur", "σ", "tons", "cible directe", "écart d'échelle %",
                   "écart médian de I %", "écart absolu max de I %", "blocs max (points)", "classement",
                   "lecture"], rows)]
    rep = lire_csv("labo/repetabilite_rafales.csv")
    rows = []
    for a, b in (("A-m3", "A-d3"), ("A-m6", "A-d6")):
        xs = [r for r in rep if r["rafale_a"] == a and r["rafale_b"] == b and r["I_b_sous_0.05"] == "non"]
        ec = sorted(abs(float(r["ecart_relatif_a_sur_b"])) for r in xs)
        med = ec[len(ec) // 2] if len(ec) % 2 else (ec[len(ec) // 2 - 1] + ec[len(ec) // 2]) / 2
        dans = sum(1 for e in ec if e <= 0.10) / len(ec)
        blocs = [abs(float(r["ecart_points_blocs"])) for r in rep if r["rafale_a"] == a and r["rafale_b"] == b
                 and r["ecart_points_blocs"] not in ("", None)]
        x0 = next(r for r in rep if r["rafale_a"] == a and r["rafale_b"] == b)
        ea, eb = float(x0["echelle_a"]), float(x0["echelle_b"])
        pire = max(xs, key=lambda r: abs(float(r["ecart_relatif_a_sur_b"])))
        rows.append([f"{a} / {b}", f"{fr(ea, 4)} / {fr(eb, 4)} ({fr(pct(ea, eb), 1, True)} %)", len(ec),
                     fr(100 * med, 1), fr(100 * ec[-1], 1), f"{pire['label']} {pire['classe']}", fr(100 * dans, 1),
                     fr(max(blocs), 2) if blocs else "—"])
    out += ["", "Plancher entre deux captures DIRECTES à la main du même mode (MESURE ; classes à I ≥ 0,05 ; "
            "CALCUL des statistiques ; pièce labo/repetabilite_rafales.csv ; échelles dans l'unité de la capture) :", "",
            table(["paire", "échelles des deux prises (écart)", "classes", "écart absolu médian de I %",
                   "écart absolu max %", "classe de l'écart max", "part à ± 10 %",
                   "blocs, écart max (points)"], rows)]
    # Même réglage contre les deux prises directes en 1080p (ajout après relecture).
    m3 = next(r for r in v if r["source"] == "A-m1" and r["facteur"] == "2.0" and r["sigma_px"] == "0"
              and r["tons"] == "srgb" and r["cible"] == "A-m3")
    d3 = next(r for r in v if r["source"] == "A-m1" and r["facteur"] == "2.0" and r["sigma_px"] == "0"
              and r["tons"] == "srgb" and r["cible"] == "A-d3")
    out += ["", "Même réglage (A-m1 ÷2, σ = 0, sRGB) contre les deux prises directes 1080p (REJEU NON VALIDÉ ; "
            "pièce labo/validation_rejeu_resume.csv) : contre A-m3 (échelle "
            f"{fr(m3['echelle_cible_directe'], 4)}) écart absolu max de I {fr(100 * float(m3['ecart_absolu_max']), 1)} %, "
            f"« {m3['lecture_K2_labo']} » ; contre A-d3 (échelle {fr(d3['echelle_cible_directe'], 4)}) "
            f"{fr(100 * float(d3['ecart_absolu_max']), 1)} %, « {d3['lecture_K2_labo']} »."]
    return "\n".join(out)


def t_geometrie():
    ch = lire_csv("geometrie/champ_modes.csv")
    rows = [[r["etape"].replace("A-reglage-cadrage-180110", "cadrage"), r["mode"], fr(r["echelle_eq4K_debut"], 4),
             fr(r["echelle_eq4K_mediane"], 4), fr(r["echelle_eq4K_min"], 4), fr(r["echelle_eq4K_max"], 4),
             fr(r["focus_dpt"], 3)] for r in ch if r["etape"] in FILMEES]
    out = ["## T7. Échelle de l'écran par rafale, en équivalent 4K (MESURE ; pièce geometrie/champ_modes.csv)", "",
           table(["rafale", "mode", "début", "médiane", "min", "max", "mise au point (dpt)"], rows)]
    de = lire_csv("geometrie/derive.csv")
    rows = []
    for e in FF1:
        xs = [r for r in de if r["etape"] == e]
        rows.append([e] + [fr(r["echelle_eq4K_CALCUL"], 4) for r in xs] + [fr(xs[-1]["ecart_au_debut_pct_CALCUL"], 2, True)])
    out += ["", "Dérive pendant les rafales FF1 (MESURE, moyennes à ± 0,25 s ; pièce geometrie/derive.csv) :", "",
            table(["rafale", "début", "5 s", "10 s", "20 s", "fin", "écart fin / début %"], rows)]
    bo = lire_csv("geometrie/bouge.csv")
    rows = [[r["etape"].replace("A-reglage-cadrage-180110", "cadrage"), fr(r["etendue_echelle_moy_par_seconde_pct_CALCUL"], 2),
             fr(r["etendue_centre_x_eq4K"], 1), fr(r["etendue_centre_y_eq4K"], 1),
             f"{fr(r['rotation_min_deg'], 2)} à {fr(r['rotation_max_deg'], 2)}" if r["rotation_min_deg"] else "—",
             fr(r["vitesse_centre_max_eq4K_s"], 1), fr(r["vitesse_echelle_max_pct_s"], 2),
             fr(r["flou_bouge_max_cellules_a_8ms_CALCUL"], 2), fr(r["rms_recalage_mediane_px"], 3)] for r in bo]
    out += ["", "Mouvement de la main (MESURE ; flou de bougé : CALCUL ; pièce geometrie/bouge.csv) :", "",
            table(["rafale", "étendue d'échelle (moy./s) %", "étendue centre x (px éq. 4K)",
                   "étendue centre y", "rotation (°)", "vitesse centre max (px éq. 4K/s)",
                   "vitesse d'échelle max (%/s)", "flou de bougé max à 8 ms (cellules)",
                   "résidu de recalage médian (px)"], rows)]
    rg = lire_csv("geometrie/regles.csv")
    rows = [[r["regle"], r["grandeur"], fr(r["valeur"], 4 if r["regle"] == "main" else 2), r["rafale_limitante"],
             fr(r["echelle_cadrage_admise_CALCUL"], 4)]
            for r in rg]
    out += ["", "Règles proposées (CALCUL et PROPOSITION ; HYPOTHÈSE sténopé ; pièce geometrie/regles.csv) :", "",
            table(["règle", "grandeur", "valeur", "rafale limitante", "échelle de cadrage admise"], rows)]
    sy = lire_csv("geometrie/synchro.csv")
    rows = [[r["etape"].replace("A-reglage-cadrage-180110", "cadrage"), r["capture"], r["ips"],
             f"{r['verrouillees']} / {r['images']} ({fr(r['verrou_pct'], 2)} %)",
             f"{r['etats_lus']} / {r['etats_affiches_rafale']} ({fr(r['etats_lus_pct'], 2)} %)",
             r["critere_A2_95_95"]] for r in sy]
    out += ["", "Synchronisation, critère du lot A2 (verrou ≥ 95 % des images, bandeau lu sur ≥ 95 % des états ; "
            "MESURE ; pièce geometrie/synchro.csv) :", "",
            table(["rafale", "capture", "i/s", "images verrouillées", "états lus", "critère tenu"], rows), "",
            "F-z3b : 466 compteurs lus pour 465 états de rafale selon tx_check.json, soit 100,22 % ; selon "
            "geometrie/synthese.txt (point e), un état de bord est compté en plus par le décodeur (explication non "
            "revérifiée ici) ; le critère se lit « 100 % ». R5 (F-z6, F-z6b) : NOT RUN, non "
            "filmées ; décision reportée, R5 n'est ni confirmé ni retiré des récepteurs de référence."]
    ep = lire_csv("geometrie/etats_perdus.csv")
    f6 = [r for r in ep if r["etape"] == "F-r6"]
    entiers = [r for r in f6 if r["blocs"] == r["blocs_perdus"]]
    out += ["", f"États de F-r6 perdus en entier (CALCUL sur MESURE ; pièce geometrie/etats_perdus.csv) : "
            f"{len(entiers)} ; rangs {', '.join(r['rang_etat'] for r in entiers)}."]
    return "\n".join(out)


def t_labo():
    mr = lire_csv("labo/multirecepteurs_m.csv")
    labels = []
    for r in mr:
        if r["label"] not in labels:
            labels.append(r["label"])
    rows = []
    for lab in labels:
        xs = {r["resolution"]: r for r in mr if r["label"] == lab}
        rows.append([lab, xs["÷1"]["modulation"]] + [fr(xs[k]["utile_kio_s"], 1) for k in ("÷1", "÷1,5", "÷2", "÷3")])
    out = ["## T8. Labo, famille m : débit utile RS(255,191) dur en Kio/s (MESURE ; pièce labo/multirecepteurs_m.csv)", "",
           table(["émission", "modulation", "÷1 (A-m1, 4K)", "÷1,5 (A-m5)", "÷2 (A-m3)", "÷3 (A-m6)"], rows)]
    hz = lire_csv("labo/haar_contre_autres.csv")
    rows = [[r["etape"], r["critere"], f"{r['meilleure_haar']} {fr(r['kio_s_haar'], 1)}",
             f"{r['meilleure_non_haar']} {fr(r['kio_s_non_haar'], 1)}", fr(r["rapport_haar_sur_non_haar"], 3)] for r in hz]
    n_devant = sum(1 for r in hz if float(r["rapport_haar_sur_non_haar"]) > 1)
    out += ["", "Meilleure émission Haar contre meilleure non Haar (MESURE ; pièce labo/haar_contre_autres.csv) :", "",
            table(["rafale", "critère", "meilleure Haar (Kio/s)", "meilleure non Haar (Kio/s)", "rapport"], rows), "",
            f"Haar devant dans {n_devant} couples (rafale, critère) sur {len(hz)} (CALCUL, même pièce)."]
    k12 = lire_csv("labo/k12_surface.csv")
    rows = [[r["etape"], r["condition_2px"], r["condition_4px"], fr(r["I_2px_bit_par_cellule"], 4),
             fr(r["I_4px_bit_par_cellule"], 4), fr(r["rapport_surface_2px_sur_4px"], 3),
             fr(r["rapport_surface_GMI"], 3), r["K12a_seuil_0.8"] or "—", r["P4_fourchette_0.91_1.55"] or "—",
             r["statut"]] for r in k12]
    out += ["", "K12 (a) et P4 (MESURE ; pièce labo/k12_surface.csv) :", "",
            table(["rafale", "2 px", "4 px", "I 2 px", "I 4 px", "rapport par surface (I)", "rapport (GMI)",
                   "K12 (a)", "P4", "statut"], rows)]
    al = lire_csv("labo/alertes_par_etape.csv")
    rows = [[r["etape"], r["etats_prolonges_passage_complet"], r["rafraichissements_manques_dxgi"],
             fr(r["rendu_max_ms"], 1), f"{r['non_identifiees']} / {r['images']}",
             f"{r['etats_propres_vqlab']} / {r['etats_affiches_vqlab']}", r["verrouillees_3_marqueurs"],
             r["non_verrouillees"]] for r in al]
    out += ["", "Alertes des rafales du labo (CALCUL sur MESURE ; pièce labo/alertes_par_etape.csv) :", "",
            table(["rafale", "états prolongés (passage)", "rafraîchissements manqués", "rendu max (ms)",
                   "images non identifiées", "états propres (vqlab)", "images à 3 marqueurs",
                   "images non verrouillées"], rows)]
    return "\n".join(out)


def t_k4():
    ta = lire_csv("k4/types_admis.csv")
    rows = []
    for cap, sel in (("F-t3", "toutes"), ("F-r6", "toutes"), ("F-r6", "sans_incident"), ("F-z3", "toutes"),
                     ("F-z3b", "toutes")):
        for var in ("produit", "egaliseur"):
            xs = [r for r in ta if r["capture"] == cap and r["selection"] == sel and r["variante"] == var]
            if not xs:
                continue
            rg = [r["code"] for r in xs if r["admis_R_gmi"] == "oui"]
            d28 = [r["code"] for r in xs if r["admis_D2.8"] == "oui"]
            rows.append([cap, xs[0]["mode"], sel, "produit" if var == "produit" else "égaliseur", fr(xs[0]["gmi"], 4),
                         ", ".join(rg) or "aucun", ", ".join(d28) or "aucun"])
    out = ["## T9. K4 : types admis (D2.8 : perte ≤ 0,1 % ET R / GMI ≤ 0,80 ; CALCUL sur REJEU ; "
           "pièce k4/types_admis.csv)", "",
           table(["capture", "mode", "sélection", "décodeur", "GMI", "admis par R / GMI seul", "admis par D2.8"], rows)]
    vk = lire_csv("k4/verdict_k4.csv")
    rows = [[r["critere"], r["selection_F-r6"], r["decodeur_R3"], r["decodeur_R1"], r["code_robuste"], r["code_dense"],
             r["methode"] or "—", f"{r['p']}/{r['k']}" if r["p"] else "—", fr(r["D_R3_kio_s"], 1) if r["D_R3_kio_s"] else "—",
             fr(r["D_R1_kio_s"], 1) if r["D_R1_kio_s"] else "—", r["seuils_debit_K4_tenus"], r["remarque"]] for r in vk]
    out += ["", "Programme de la règle de D3 (8) (CALCUL sur REJEU, signal mixte jamais affiché ; pièce k4/verdict_k4.csv) :", "",
            table(["critère", "sélection F-r6", "R3", "R1", "robuste", "dense", "méthode", "p / k", "D(R3)", "D(R1)",
                   "seuils de débit", "remarque"], rows)]
    return "\n".join(out)


def t_predictions():
    k1 = {(r["capture"], r["selection"]): r for r in lire_csv("ff1/k1.csv")}
    cap = {r["capture"]: r for r in lire_csv("ff1/captures.csv")}
    k12 = lire_csv("labo/k12_surface.csv")[0]
    p6 = lire_csv("k4/p6.csv")
    g = lambda c, k: float(cap[c][k])
    rows = [
        ["P1", "code le plus haut ≤ 1 % en R3 : « aucun » ou « code 0 »",
         f"F-t3 produit : code {k1[('F-t3', 'toutes')]['falaise_produit']} ; F-z3 : code {k1[('F-z3', 'toutes')]['falaise_produit']} "
         f"(égaliseur : {k1[('F-t3', 'toutes')]['falaise_egaliseur']} et {k1[('F-z3', 'toutes')]['falaise_egaliseur']})",
         "ff1/k1.csv"],
        ["P2", "idem en R2", "NOT RUN (F-m5, F-z5 non filmées)", "—"],
        ["P3", "GMI du produit en R3 : 0,203 à 0,537",
         f"F-t3 {fr(g('F-t3', 'gmi_produit_run'), 4)} ; F-z3 {fr(g('F-z3', 'gmi_produit_run'), 4)}", "ff1/captures.csv"],
        ["P4", "2 px / 4 px par surface en R3 : 0,91 à 1,55",
         f"A-d3 {fr(k12['rapport_surface_2px_sur_4px'], 3)} (GMI {fr(k12['rapport_surface_GMI'], 3)})", "labo/k12_surface.csv"],
    ]
    codes = {(r["capture"], r["selection"], r["variante"], r["code"]): r for r in lire_csv("ff1/codes.csv")}
    r6 = codes[("F-r6", "toutes", "produit", "3")]
    t3p, t3e = codes[("F-t3", "toutes", "produit", "3")], codes[("F-t3", "toutes", "egaliseur", "3")]
    rows.append(["P5", "FF1 code 3, NET D5 R1 / R3 : 1 601,3 / 0",
                 f"R1 {fr(r6['net_d5_kio_s'], 1)} (p {fr(r6['p_affiches_pct'], 4)} %, ε {fr(r6['eps_d5_pct'], 2)} %) ; "
                 f"R3 produit {t3p['net_d5_kio_s']} (p {fr(t3p['p_affiches_pct'], 3)} %), égaliseur "
                 f"{t3e['net_d5_kio_s']} (p {fr(t3e['p_affiches_pct'], 3)} %). Concordance par construction en R1 : "
                 "NET D5 à ε fixe = brut × 0,998 / 1,10 ; seuls la cadence et le seuil ε ≤ 10 % sont testés",
                 "ff1/codes.csv (CALCUL sur REJEU)"])
    rows += [
        ["P7, P8, P9", "8-CH et 8-IR (annexe A, hors critères)", "NOT RUN : outils du lot A16 non construits", "—"],
        ["P10 à P13", "H2{1,3}", "NOT RUN : H2{1,3} non construite (lots A3, A6) ; aucune émission affichée en C0", "—"],
        ["P14", "Haar-D1-E contre H2{1,3}", "NOT RUN : ni Haar-D1-E ni H2{1,3} construites", "—"],
        ["P15, P15b, P16", "ON-P4, ON-D9, ON-D4", "NOT RUN : variantes non construites", "—"],
        ["P17", "(7a), gain de base par groupe", "NOT RUN : (7a) non construite, ni filmée (S1, S2)", "—"],
        ["P18", "gain de l'égaliseur en R3 : inconnu ; modèle × 1,44 ; 4K × 1,08 à × 1,17",
         f"F-t3 × {fr(g('F-t3', 'gmi_egaliseur_edge') / g('F-t3', 'gmi_produit_run'), 3)} "
         f"(échantillon égal × {fr(g('F-t3', 'gmi_egaliseur_edge') / g('F-t3', 'gmi_produit_edge'), 3)}) ; "
         f"F-z3 × {fr(g('F-z3', 'gmi_egaliseur_edge') / g('F-z3', 'gmi_produit_run'), 3)} "
         f"(× {fr(g('F-z3', 'gmi_egaliseur_edge') / g('F-z3', 'gmi_produit_edge'), 3)}) ; "
         f"F-r6 (4K) × {fr(g('F-r6', 'gmi_egaliseur_edge') / g('F-r6', 'gmi_produit_run'), 3)} "
         f"(× {fr(g('F-r6', 'gmi_egaliseur_edge') / g('F-r6', 'gmi_produit_edge'), 3)})", "ff1/captures.csv (CALCUL)"],
        ["P19", "(6) chrominance : aucune prédiction chiffrée", "NOT RUN : A-a2 non filmée", "—"],
    ]
    prevu = {("produit", "produit"): (1497.3, 1341.2, 1081.1), ("produit", "egaliseur"): (1663.5, 1471.1, 1150.2)}
    for r in p6:
        key = (r["decodeur_R3"], r["decodeur_R1"])
        if r["critere"] == "R/GMI seul" and r["selection_F-r6"] == "toutes" and key in prevu:
            mes = [float(r[f"D_R1_pour_{c}"]) for c in (100, 250, 500)]
            ec = [pct(m, p) for m, p in zip(mes, prevu[key])]
            rows.append(["P6", f"D(R1) pour 100 / 250 / 500 en R3, R3 {key[0]}, R1 {key[1]} : "
                         + " / ".join(fr(x, 1) for x in prevu[key]) + " (flou 0)",
                         f"codes {r['code_robuste']} + {r['code_dense']} (R / GMI seul) : "
                         + " / ".join(fr(x, 1) for x in mes) + " (" + " / ".join(fr(x, 1, True) for x in ec) + " %)",
                         "k4/p6.csv (CALCUL)"])
    rows.append(["P20", "branche de K4, type robuste code 0 en R3, programme 8 / 3",
                 "voir k4/verdict_k4.txt § 4 (en partie tenue, en partie démentie)", "k4/types_admis.csv, k4/verdict_k4.csv"])

    def ordre(r):
        m = re.match(r"P(\d+)", r[0])
        return int(m.group(1)) if m else 99
    rows.sort(key=ordre)
    return "\n".join(["## T10. Prédictions confrontées, P1 à P20 (pièces indiquées ; NOT RUN avec sa cause)", "",
                      table(["n°", "prédiction (ADR 0013, D9)", "C0", "pièce"], rows)])


def t_decisions():
    pi = lire_csv("ff1/pourtour_interieur.csv")
    rows = []
    caps = []
    for r in pi:
        if r["capture"] not in caps:
            caps.append(r["capture"])
    for c in caps:
        po = next(r for r in pi if r["capture"] == c and r["zone"] == "pourtour")
        it = next(r for r in pi if r["capture"] == c and r["zone"] == "interieur")
        bords = float(po["diaphonie_h"]) > float(it["diaphonie_h"]) and float(po["diaphonie_v"]) > float(it["diaphonie_v"])
        rows.append([c, f"{fr(po['diaphonie_h'], 4)} / {fr(it['diaphonie_h'], 4)}",
                     f"{fr(po['diaphonie_v'], 4)} / {fr(it['diaphonie_v'], 4)}",
                     f"{fr(po['ber_etat'], 4)} / {fr(it['ber_etat'], 4)}", "oui" if bords else "non"])
    out = ["## T11. Décisions du lot A2", "",
           "Z-30 (ADR D3 (4)) : bords plus flous si la diaphonie moyenne des 22 zones du pourtour dépasse celle des "
           "18 intérieures (REJEU ff1-edge ; pièce ff1/pourtour_interieur.csv) :", "",
           table(["capture", "diaphonie h pourtour / intérieur", "diaphonie v pourtour / intérieur",
                  "erreur dure pourtour / intérieur", "bords plus flous"], rows)]
    codes = lire_csv("ff1/codes.csv")
    rows = []
    for var in ("produit", "egaliseur"):
        for code in range(7):
            def p(cap, sel="toutes"):
                for r in codes:
                    if r["capture"] == cap and r["selection"] == sel and r["variante"] == var and int(r["code"]) == code:
                        return float(r["p_affiches_pct"])
            r1 = p("F-r6")
            faibles = {c: p(c) for c in ("F-t3", "F-z3", "F-z3b")}
            dans = [c for c, v in faibles.items() if 20.0 <= v <= 80.0]
            rows.append(["produit" if var == "produit" else "égaliseur", code, fr(r1, 3), fr(p("F-r6", "sans_incident"), 3),
                         " ; ".join(f"{c} {fr(v, 3)}" for c, v in faibles.items()),
                         "oui" if (r1 < 0.1 and dans) else "non", ", ".join(dans) or "—"])
    out += ["", "G-0 (ADR D10) : un code où R1 perd < 0,1 % ET un mode faible entre 20 et 80 % (CALCUL sur REJEU ; "
            "pièce ff1/codes.csv ; R2 NOT RUN) :", "",
            table(["décodeur", "code", "R1 F-r6 toute la capture %", "R1 sans l'incident % (sensibilité)",
                   "modes faibles filmés %", "condition G-0 (toute la capture)", "mode faible entre 20 et 80 %"], rows)]
    return "\n".join(out)


def t_complements():
    """T12 (ajout après relecture) : pertes de F-t3 au code 3 avec l'égaliseur par tranches d'états ;
    états de F-r6 vus seulement sur 3 marqueurs, au code 0 et au code 3."""
    pe = lire_csv("k4/pertes_par_etat.csv")
    t3 = [r for r in pe if r["capture"] == "F-t3"]
    b3 = 59
    rows = []
    for i in range(0, len(t3), 100):
        s = t3[i:i + 100]
        ok = sum(int(x["egaliseur_c3"] or 0) for x in s)
        rows.append([f"{i} à {i + len(s) - 1}", len(s), fr(100 * (1 - ok / (len(s) * b3)), 2)])
    s = t3[-121:]
    ok = sum(int(x["egaliseur_c3"] or 0) for x in s)
    rows.append([f"{len(t3) - 121} à {len(t3) - 1} (121 derniers)", 121, fr(100 * (1 - ok / (121 * b3)), 2)])
    ok = sum(int(x["egaliseur_c3"] or 0) for x in t3)
    rows.append(["toute la rafale", len(t3), fr(100 * (1 - ok / (len(t3) * b3)), 3)])
    out = ["## T12. Compléments de la relecture", "",
           "F-t3 (R3, tenue 6), code 3 avec l'égaliseur : pertes par tranches d'états affichés (CALCUL sur REJEU ; "
           "pièce k4/pertes_par_etat.csv, colonne egaliseur_c3 ; un état non évalué compte 0 bloc correct) :", "",
           table(["rangs", "états", "pertes %"], rows)]
    inc = {int(r["rang_etat"]): r for r in lire_csv("ff1/incident_F-r6.csv")}
    r6 = {int(r["rang_affiche"]): r for r in pe if r["capture"] == "F-r6"}
    rows = []
    for rg, r in sorted(inc.items()):
        mk = r["marqueurs_par_image"].split()
        if not mk or mk == ["-"] or any(x != "3" for x in mk):
            continue
        p = r6[rg]
        rows.append([rg, r["images"], fr(r["erreur_dure_etat"], 4), f"{p['produit_c0']} / 58", f"{p['produit_c3']} / 59"])
    out += ["", "F-r6 : états vus seulement sur 3 marqueurs, blocs corrects du produit au code 0 et au code 3 "
            "(REJEU en coset ; pièces ff1/incident_F-r6.csv, k4/pertes_par_etat.csv) :", "",
            table(["rang", "images", "erreur dure de l'état", "code 0", "code 3"], rows)]
    return "\n".join(out)


def tables():
    parts = ["# Tables du rapport C0_calage (régénérées par tableau.py ; ne pas éditer à la main)", "",
             "Téléphone TENU À LA MAIN pendant toute la séance : chaque rafale est une prise distincte ; "
             "décodage hors ligne. Nombres à la française (virgule décimale).", "",
             "Récepteurs = modes de capture du même appareil, en séquence ; ils diffèrent aussi par le traitement "
             "d'image du téléphone (mention de l'ADR 0013 D5). Écart à D5 : téléphone tenu à la main, pas de support ; "
             "M4d (D(main) / D(support)) : NOT RUN, aucune prise sur support.", "",
             t_seance(), "", t_decodage(), "", t_k1(), "", t_gain_egaliseur(), "", t_k2(), "", t_geometrie(), "",
             t_labo(), "", t_k4(), "", t_predictions(), "", t_decisions(), "", t_complements(), ""]
    with open(os.path.join(ICI, "tableau.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(parts))
    print("écrit : tableau.md")


def verifier_rapport():
    """Cherche chaque nombre décimal du rapport dans les pièces du dépôt (tableau.md compris).

    Contrôle grossier : un nombre trouvé quelque part n'est pas forcément le bon ; un nombre absent
    est listé pour relecture (souvent un CALCUL simple écrit dans le texte)."""
    rapport = os.path.normpath(os.path.join(ICI, "..", "..", "C0_calage.md"))
    texte = open(rapport, encoding="utf-8").read()
    corpus = []
    for racine, _, fichiers in os.walk(ICI):
        for f in fichiers:
            if f.endswith((".csv", ".txt", ".md", ".py", ".sh", ".log")) or f == "SHA256SUMS":
                try:
                    corpus.append(open(os.path.join(racine, f), encoding="utf-8").read())
                except UnicodeDecodeError:
                    pass
    tout = "\n".join(corpus)
    tout_norm = tout.replace(" ", "").replace(" ", "")
    nombres = sorted(set(re.findall(r"(?<![\w.,])\d{1,3}(?: \d{3})*,\d+", texte)))
    absents = []
    for n in nombres:
        point = n.replace(" ", "").replace(",", ".")
        virgule = n
        compact = n.replace(" ", "")
        if not any(x in tout or x in tout_norm for x in (point, virgule, compact)):
            absents.append(n)
    print(f"nombres décimaux du rapport : {len(nombres)} ; absents des pièces : {len(absents)}")
    for n in absents:
        print("  absent :", n)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--verifier-rapport", action="store_true",
                    help="chercher les nombres décimaux de C0_calage.md dans les pièces")
    ap.add_argument("--extraire", action="store_true", help="lire la séance (hors dépôt) et écrire seance/ et SHA256SUMS")
    ap.add_argument("--verifier-copies", action="store_true", help="avec --extraire : hacher les copies E:")
    a = ap.parse_args()
    if a.extraire:
        extraire(a.verifier_copies)
    tables()
    if a.verifier_rapport:
        verifier_rapport()
    return 0


if __name__ == "__main__":
    sys.exit(main())
