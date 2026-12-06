"""Synthèse de la campagne de correction du lot L8b (rejeu cadencé de F-r3, dos à dos).

Par réglage et par vitesse : essais, essais tenus (aucun état perdu ET 36 639 blocs ET PASS),
essais où le BANC est invalide (retard de soumission maximal > SEUIL ms : arrêt du lecteur du
brut, défaut du banc et non du pipeline), essais tenus parmi les essais au banc valide ; coût du
front (médiane [min ; max] sur les essais des p50 et p95 par essai), occupation des fronts,
images démodulées sur cœurs E, retard de soumission maximal.

Deux marges par réglage :
- « marge stricte » : plus grand X tel que TOUS les essais à X et aux vitesses inférieures sont
  tenus (définition du lot L8a ; un arrêt du banc compte comme un échec) ;
- « marge banc valide » : idem en ne gardant que les essais au banc valide, et à condition qu'il
  en reste au moins 6 à chaque vitesse (sinon : non mesurable).

Usage : synthese_c.py RESULTATS_CSV [SEUIL_MS=100] > synthese.csv
Les essais faits session verrouillée (logonui ≠ 0) sont écartés et comptés.
"""
import csv
import statistics
import sys

sys.stdout.reconfigure(newline=chr(10))
res = sys.argv[1]
seuil = float(sys.argv[2]) if len(sys.argv) > 2 else 100.0
REF = "36639"
rows = list(csv.DictReader(open(res, encoding="utf-8")))
groups = {}
locked = 0
for r in rows:
    if r["logonui"] not in ("0", ""):
        locked += 1
        continue
    cfg = r["essai"].split("_")[1]
    groups.setdefault(cfg, {}).setdefault(float(r["vitesse"]), []).append(r)


def held(r):
    return r["temps_reel_tenu"] == "True" and r["blocs_decodes"] == REF and r["statut"] == "PASS"


def valid(r):
    try:
        return float(r["retard_soumission_max"]) <= seuil
    except ValueError:
        return False


def mr(v, d=1):
    v = [float(x) for x in v if x not in ("", None)]
    if not v:
        return "-"
    return f"{statistics.median(v):.{d}f} [{min(v):.{d}f} ; {max(v):.{d}f}]"


out = []
for cfg in sorted(groups):
    strict, okv = None, None
    go_s = go_v = True
    for sp in sorted(groups[cfg]):
        g = groups[cfg][sp]
        n, h = len(g), sum(held(r) for r in g)
        gv = [r for r in g if valid(r)]
        hv = sum(held(r) for r in gv)
        if go_s and h == n:
            strict = sp
        else:
            go_s = False
        if go_v and len(gv) >= 6 and hv == len(gv):
            okv = sp
        else:
            go_v = False
        fronts = [float(x) for r in g for x in r["occupation_fronts"].split()]
        out.append({
            "reglage": cfg, "vitesse": sp, "essais": n, "tenus": h,
            "banc_invalide": n - len(gv), "valides": len(gv), "tenus_valides": hv,
            "echecs_banc_valide": len(gv) - hv,
            "etats_perdus": " ".join(sorted((r["etats_perdus"] for r in g), key=lambda x: int(x or 0))),
            "blocs_decodes_min": min(int(r["blocs_decodes"] or 0) for r in g),
            "front_p50": mr(r["front_p50"] for r in g),
            "front_p95": mr(r["front_p95"] for r in g),
            "occupation_fronts": mr(fronts, 2),
            "images_coeurs_E": mr((r["images_classe_lente"] for r in g), 0),
            "retard_soumission_max": mr((r["retard_soumission_max"] for r in g), 1),
            "charge_avant": mr(r["charge_pct_avant"] for r in g),
            "sha_binaire": " ".join(sorted({r["sha_binaire"] for r in g})),
        })
    for o in out:
        if o["reglage"] == cfg:
            o["marge_stricte"] = strict if strict is not None else "< 1"
            o["marge_banc_valide"] = okv if okv is not None else "< 1 ou non mesurable"
w = csv.DictWriter(sys.stdout, fieldnames=list(out[0].keys()), lineterminator="\n")
w.writeheader()
w.writerows(out)
print(f"# essais écartés (session verrouillée) : {locked}", file=sys.stderr)
