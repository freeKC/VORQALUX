"""Ajoute une ligne de résultats d'essai (summary.json de fast-decode --realtime) à un CSV.
Campagne de correction du lot L8b : ajoute le retard de soumission MAXIMAL, la lecture anticipée
et le SHA-256 (16 premiers chiffres) du binaire."""
import hashlib
import csv
import json
import os
import sys

res, lab, heure, exe, speed, ff, load, logon, code, summ, extra = sys.argv[1:12]
perf = sys.argv[12] if len(sys.argv) > 12 else ""
COLS = [
    "essai", "heure", "binaire", "vitesse", "fils_front", "options", "charge_pct_avant",
    "logonui", "code_retour", "statut", "temps_reel_tenu", "etats_perdus", "jamais_vus",
    "abandons_etalonnage", "abandons_ldpc", "images_retirees", "images_refusees",
    "pertes_consecutives", "observations_sautees", "etats_clos", "etats_decodes",
    "blocs_decodes", "blocs_affiches", "ldpc_plafonne", "front_p50", "front_p95", "front_max",
    "front_moy", "attente_ordre_p50", "attente_ordre_p95", "etalonnage_p50", "ldpc_p50",
    "retard_etat_p95", "copie_p50", "copie_max", "retard_soumission_p95", "fils_occupes",
    "occupation_fronts", "sha_identique", "images_classe_rapide", "images_classe_lente",
    "images_migrees", "perf_pct_fils_0_15", "perf_pct_fils_16_31", "limite_perf_pct",
    "charge_pct_pendant", "retard_soumission_max", "lecture_anticipee", "sha_binaire",
]
row = {c: "" for c in COLS}
row.update(essai=lab, heure=heure, binaire=os.path.basename(os.path.dirname(exe)) or exe,
           vitesse=speed, fils_front=ff, options=extra, charge_pct_avant=load, logonui=logon,
           code_retour=code)
try:
    with open(summ, encoding="utf-8") as f:
        s = json.load(f)
    L = s["latency_ms"]
    fronts = [t["busy_fraction"] for t in s["thread_busy"] if "front" in t["name"]]
    row.update(
        statut=s["status"], temps_reel_tenu=s["realtime_held"], etats_perdus=s["states_lost"],
        jamais_vus=s["states_never_seen"],
        abandons_etalonnage=s["abandoned_before_calibration"],
        abandons_ldpc=s["abandoned_before_ldpc"],
        images_retirees=s["evicted_predicted_covered"], images_refusees=s["refused_queue_full"],
        pertes_consecutives=s["lost_consecutive"],
        observations_sautees=s["observations_skipped_covered"], etats_clos=s["states_closed"],
        etats_decodes=s["states_decoded"], blocs_decodes=s["blocks_decoded"],
        blocs_affiches=s["blocks_shown"], ldpc_plafonne=s["ldpc_capped_states"],
        front_p50=round(L["front"]["p50"], 2), front_p95=round(L["front"]["p95"], 2),
        front_max=round(L["front"]["max"], 2), front_moy=round(L["front"]["mean"], 2),
        attente_ordre_p50=round(L["front_order_wait"]["p50"], 2),
        attente_ordre_p95=round(L["front_order_wait"]["p95"], 2),
        etalonnage_p50=round(L["calib"]["p50"], 2), ldpc_p50=round(L["ldpc"]["p50"], 2),
        retard_etat_p95=round(L["state_total"]["p95"], 1), copie_p50=round(L["copy"]["p50"], 2),
        copie_max=round(L["copy"]["max"], 2),
        retard_soumission_p95=round(L["submit_lateness"]["p95"], 2),
        fils_occupes=round(s["busy_threads_equivalent"], 2),
        occupation_fronts=" ".join(f"{x:.2f}" for x in fronts),
        sha_identique=s.get("expected_match"),
    )
    row.update(
        images_classe_rapide=s.get("frames_on_fastest_class", ""),
        images_classe_lente=s.get("frames_on_slowest_class", ""),
        images_migrees=s.get("frames_core_changed", ""),
        retard_soumission_max=round(L["submit_lateness"]["max"], 2),
        lecture_anticipee=s.get("read_ahead", ""),
    )
except (OSError, KeyError, ValueError) as e:
    row["statut"] = f"ERREUR {e}"
# Compteurs relevés pendant l'essai (typeperf, une ligne par seconde) : moyenne sur l'essai.
try:
    with open(perf, encoding="utf-8", errors="replace") as f:
        lines = list(csv.reader(f))
    head, data = lines[0], [l for l in lines[1:] if len(l) == len(lines[0])]
    def col(pred):
        return [k for k, h in enumerate(head) if pred(h)]
    def inst(h):
        return h.split("(")[1].split(")")[0] if "(" in h else ""
    perf_cols = col(lambda h: "Pourcentage de performances" in h and inst(h).startswith("0,")
                    and inst(h) != "0,_Total")
    lim = col(lambda h: "limite de performances" in h)
    busy = col(lambda h: "temps processeur" in h)
    def mean_of(cols, sel=lambda k: True):
        v = []
        for l in data:
            for k in cols:
                if sel(k):
                    try:
                        v.append(float(l[k]))
                    except ValueError:
                        pass
        return round(sum(v) / len(v), 1) if v else ""
    lo = [k for k in perf_cols if int(inst(head[k]).split(",")[1]) < 16]
    hi = [k for k in perf_cols if int(inst(head[k]).split(",")[1]) >= 16]
    row.update(perf_pct_fils_0_15=mean_of(lo), perf_pct_fils_16_31=mean_of(hi),
               limite_perf_pct=mean_of(lim), charge_pct_pendant=mean_of(busy))
except (OSError, IndexError, ValueError):
    pass
try:
    row["sha_binaire"] = hashlib.sha256(open(exe, "rb").read()).hexdigest()[:16]
except OSError:
    pass
new = not os.path.exists(res)
with open(res, "a", newline="", encoding="utf-8") as f:
    w = csv.DictWriter(f, fieldnames=COLS, lineterminator="\n")
    if new:
        w.writeheader()
    w.writerow(row)
print(",".join(str(row[c]) for c in ("essai", "heure", "charge_pct_avant", "temps_reel_tenu",
                                     "etats_perdus", "images_retirees", "images_refusees",
                                     "blocs_decodes", "front_p50", "front_p95", "front_max",
                                     "images_classe_rapide", "images_classe_lente",
                                     "images_migrees", "perf_pct_fils_0_15",
                                     "perf_pct_fils_16_31", "charge_pct_pendant",
                                     "retard_soumission_max")))
