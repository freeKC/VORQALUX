"""Contrôle de l'orchestrateur (lot L8b) : une ligne par essai depuis summary.json."""
import csv, hashlib, json, os, sys
res, lab, heure, exe, speed, ff, logon, code, summ, extra = sys.argv[1:11]
COLS = ["essai", "heure", "reglage", "sha_binaire", "vitesse", "fils_front", "options", "logonui",
        "code_retour", "statut", "temps_reel_tenu", "etats_perdus", "jamais_vus",
        "abandons_etalonnage", "abandons_ldpc", "images_retirees", "images_refusees",
        "observations_sautees", "etats_decodes", "blocs_decodes", "blocs_affiches",
        "ldpc_plafonne", "front_p50", "front_p95", "front_max", "front_moy", "etalonnage_p50",
        "ldpc_p50", "occupation_fronts", "occupation_etalonnage", "sha_identique",
        "images_classe_rapide", "images_classe_lente", "retard_soumission_p95",
        "retard_soumission_max", "lecture_anticipee", "debit_utile_kio_s"]
row = {c: "" for c in COLS}
h = hashlib.sha256(open(exe, "rb").read()).hexdigest()[:16]
row.update(essai=lab, heure=heure, reglage=lab.rsplit("_", 2)[0], sha_binaire=h, vitesse=speed,
           fils_front=ff, options=extra, logonui=logon, code_retour=code)
try:
    s = json.load(open(summ, encoding="utf-8"))
    L = s["latency_ms"]
    fr = [t["busy_fraction"] for t in s["thread_busy"] if "front" in t["name"]]
    ca = [t["busy_fraction"] for t in s["thread_busy"] if "calib" in t["name"]]
    row.update(statut=s["status"], temps_reel_tenu=s["realtime_held"],
               etats_perdus=s["states_lost"], jamais_vus=s["states_never_seen"],
               abandons_etalonnage=s["abandoned_before_calibration"],
               abandons_ldpc=s["abandoned_before_ldpc"],
               images_retirees=s["evicted_predicted_covered"],
               images_refusees=s["refused_queue_full"],
               observations_sautees=s["observations_skipped_covered"],
               etats_decodes=s["states_decoded"], blocs_decodes=s["blocks_decoded"],
               blocs_affiches=s["blocks_shown"], ldpc_plafonne=s["ldpc_capped_states"],
               front_p50=round(L["front"]["p50"], 2), front_p95=round(L["front"]["p95"], 2),
               front_max=round(L["front"]["max"], 2), front_moy=round(L["front"]["mean"], 2),
               etalonnage_p50=round(L["calib"]["p50"], 2), ldpc_p50=round(L["ldpc"]["p50"], 2),
               occupation_fronts=" ".join(f"{x:.2f}" for x in fr),
               occupation_etalonnage=" ".join(f"{x:.2f}" for x in ca),
               sha_identique=s.get("expected_match"),
               images_classe_rapide=s.get("frames_on_fastest_class", ""),
               images_classe_lente=s.get("frames_on_slowest_class", ""),
               retard_soumission_p95=round(L["submit_lateness"]["p95"], 2),
               retard_soumission_max=round(L["submit_lateness"]["max"], 2),
               lecture_anticipee=s.get("read_ahead", ""),
               debit_utile_kio_s=round(s["useful_kio_s"], 1) if s.get("useful_kio_s") else "")
except (OSError, KeyError, ValueError) as e:
    row["statut"] = f"ERREUR {e!r}"
new = not os.path.exists(res)
with open(res, "a", encoding="utf-8", newline="") as f:
    w = csv.DictWriter(f, COLS, lineterminator="\n")
    if new:
        w.writeheader()
    w.writerow(row)
print(lab, row["statut"], "tenu=", row["temps_reel_tenu"], "perdus=", row["etats_perdus"],
      "blocs=", row["blocs_decodes"], "p50=", row["front_p50"], "E=", row["images_classe_lente"],
      "retard_max=", row["retard_soumission_max"])
