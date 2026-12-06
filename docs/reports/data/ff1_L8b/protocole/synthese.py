"""Synthèse d'une campagne de rejeu cadencé (lot L8b) : par réglage et par vitesse, essais,
essais tenus (aucun état perdu ET blocs décodés = hors ligne), états perdus, coût du front
(médiane et étendue sur les essais des p50, p95 et max par essai), marge par réglage.

Usage : synthese.py RESULTATS_CSV [BLOCS_HORS_LIGNE=36639] [DOSSIER_RUNS]
L'étiquette d'essai est PREFIXE_REGLAGE_xVITESSE_TOUR (plan_marge.py). Avec DOSSIER_RUNS : relit
le retard de soumission MAXIMAL de chaque essai (summary.json) et compte à part les échecs dont le
lecteur du rejeu s'est arrêté plus de 100 ms (incident du banc, colonne
« echecs_avec_arret_lecteur ») ; ils restent comptés comme échecs dans « tenus » et la marge.
Les essais faits session verrouillée (logonui ≠ 0) sont écartés.
"""
import csv
import json
import os
import statistics
import sys

res = sys.argv[1]
ref_blocks = int(sys.argv[2]) if len(sys.argv) > 2 and sys.argv[2].isdigit() else 36639
runs = sys.argv[3] if len(sys.argv) > 3 else None


def lateness_max(lab):
    if runs is None:
        return None
    try:
        with open(os.path.join(runs, lab, "rapport", "summary.json"), encoding="utf-8") as f:
            return json.load(f)["latency_ms"]["submit_lateness"]["max"]
    except (OSError, KeyError, ValueError):
        return None
rows = list(csv.DictReader(open(res, encoding="utf-8")))
groups = {}
skipped = 0
for r in rows:
    if r["logonui"] not in ("0", ""):
        skipped += 1
        continue
    parts = r["essai"].split("_")
    cfg, sp = parts[1], float(r["vitesse"])
    groups.setdefault(cfg, {}).setdefault(sp, []).append(r)


def med_rng(v):
    v = [float(x) for x in v if x not in ("", None)]
    if v and max(v) >= 100:
        return f"{statistics.median(v):.0f} [{min(v):.0f} ; {max(v):.0f}]"
    if not v:
        return "-"
    return f"{statistics.median(v):.1f} [{min(v):.1f} ; {max(v):.1f}]"


def held(r):
    return (r["temps_reel_tenu"] == "True" and r["blocs_decodes"] == str(ref_blocks)
            and r["statut"] == "PASS")


out = []
for cfg in sorted(groups):
    margin = None
    ok_so_far = True
    for sp in sorted(groups[cfg]):
        g = groups[cfg][sp]
        n = len(g)
        h = sum(held(r) for r in g)
        if ok_so_far and h == n:
            margin = sp
        else:
            ok_so_far = False
        lost = sorted(int(r["etats_perdus"]) for r in g if r["etats_perdus"] != "")
        out.append({
            "reglage": cfg, "vitesse": sp, "essais": n, "tenus": h,
            "etats_perdus": " ".join(map(str, lost)),
            "blocs_decodes_min": min(int(r["blocs_decodes"] or 0) for r in g),
            "images_retirees_med": statistics.median(int(r["images_retirees"] or 0) for r in g),
            "images_refusees_med": statistics.median(int(r["images_refusees"] or 0) for r in g),
            "front_p50": med_rng(r["front_p50"] for r in g),
            "front_p95": med_rng(r["front_p95"] for r in g),
            "front_max": med_rng(r["front_max"] for r in g),
            "etalonnage_p50": med_rng(r["etalonnage_p50"] for r in g),
            "ldpc_p50": med_rng(r["ldpc_p50"] for r in g),
            "images_coeurs_E_med": med_rng(r.get("images_classe_lente", "") for r in g),
            "charge_avant": med_rng(r["charge_pct_avant"] for r in g),
            "sha_identique": sum(r["sha_identique"] == "True" for r in g),
            "echecs_avec_arret_lecteur": sum(
                (not held(r)) and (lateness_max(r["essai"]) or 0) > 100 for r in g),
            "retard_soumission_max": med_rng(lateness_max(r["essai"]) for r in g),
        })
    for o in out:
        if o["reglage"] == cfg:
            o["marge_reglage"] = margin if margin is not None else "< min"
w = csv.DictWriter(sys.stdout, fieldnames=list(out[0].keys()), lineterminator="\n")
w.writeheader()
w.writerows(out)
if skipped:
    print(f"# {skipped} essai(s) écarté(s) : session verrouillée", file=sys.stderr)
