"""Agrège la campagne pleine résolution du lot L6 (SIMULATION) : une ligne par réglage.

Prévision = états du transport sans perte (`vorqalux fast-logical`, récepteur vq-rx, mêmes
taille, code, ε et W) convertis en secondes à 120 Hz / tenue. Tdrop : même prévision que T (sans
perte), l'écart mesure le coût des 10 % d'images perdues. Usage : agrege.py SORTIE.csv
"""
import csv
import json
import sys
from pathlib import Path

C = Path(r"D:/dev/VORQALUX/work/ff1/L46/L6/camp")
L = Path(r"D:/dev/VORQALUX/work/ff1/L46/L6/logique")
out = Path(sys.argv[1])
rows = []
for name, hold, ref in [("S", 8, "S"), ("R", 8, "R"), ("T", 8, "T"), ("R6", 6, "R6"), ("Tdrop", 8, "T")]:
    d = C / name
    sj = d / "dec" / "rapport" / "summary.json"
    if not sj.exists():
        continue
    r = json.loads(sj.read_text(encoding="utf-8"))
    syn = json.loads((d / "synth_report.json").read_text(encoding="utf-8"))
    t2p = d / "dec_t2" / "rapport" / "summary.json"
    t2 = json.loads(t2p.read_text(encoding="utf-8")) if t2p.exists() else None
    lg = json.loads((L / f"{ref}.json").read_text(encoding="utf-8"))
    sps = 120.0 / hold
    prev_s = lg["states_to_complete"] / sps
    prev = r["file_size"] / 1024 / prev_s if r.get("file_size") else None
    codes = r["codes"][0] if r["codes"] else {}
    # Blocs perdus hors dernier état (vu partiellement à la fin de la capture).
    etats = list(csv.DictReader(open(d / "dec" / "rapport" / "etats.csv", encoding="utf-8")))
    last = etats[-1] if etats else None
    lost_last = int(last["blocs"]) - int(last["decodes"]) if last else 0
    shown_wo_last = r["blocks_shown"] - (int(last["blocs"]) if last else 0)
    dec_wo_last = r["blocks_decoded"] - (int(last["decodes"]) if last else 0)
    useful = r.get("useful_kio_s")
    rows.append({
        "reglage": name,
        "code": r["format"]["code"],
        "tenue": hold,
        "taille_octets": r.get("file_size"),
        "chunks": r.get("chunk_count"),
        "statut": r["status"],
        "sha_identique": r.get("sha_match"),
        "images": r["frames"],
        "images_verrouillees": r["frames_locked"],
        "images_bandeau": r["frames_banner"],
        "etats_decodes": r["states_decoded"],
        "etats_manquants": r["states_missing"],
        "blocs_affiches": r["blocks_shown"],
        "blocs_decodes": r["blocks_decoded"],
        "pertes_blocs": round(r["block_loss"], 6),
        "pertes_hors_dernier_etat": round(1 - dec_wo_last / shown_wo_last, 6) if shown_wo_last else None,
        "blocs_perdus_dernier_etat": lost_last,
        "iterations_moyennes": round(codes.get("iterations", 0) / max(1, codes.get("blocks", 0) - codes.get("erased", 0)), 3),
        "cadence_mesuree": round(r["states_per_s"], 4) if r.get("states_per_s") else None,
        "s_utile_a_complet": round(r["seconds_useful_to_complete"], 4) if r.get("seconds_useful_to_complete") else None,
        "utile_kio_s": round(useful, 1) if useful else None,
        "regime_etabli_kio_s": round(r["steady_new_symbols_kio_s"], 1) if r.get("steady_new_symbols_kio_s") else None,
        "net_calcule_kio_s": round(r["net_calc_kio_s"], 1) if r.get("net_calc_kio_s") else None,
        "brut_calcule_kio_s": round(r["raw_calc_kio_s"], 1) if r.get("raw_calc_kio_s") else None,
        "prevision_etats_logique": lg["states_to_complete"],
        "prevision_kio_s": round(prev, 1) if prev else None,
        "ecart_prevision_pct": round(100 * (useful / prev - 1), 2) if useful and prev else None,
        "ecart_net_pct": round(100 * (useful / r["net_calc_kio_s"] - 1), 2) if useful and r.get("net_calc_kio_s") else None,
        "front_ms_moy_32f": round(r["timing"]["front_ms"]["mean"], 1),
        "marqueurs_ms_moy": round(r["timing"]["front_stage_mean_ms"][0], 1),
        "ldpc_ms_etat_32f": round(r["timing"]["ldpc_ms"]["mean"], 1),
        "etal_pi_ms_etat_32f": round(r["timing"]["calib_deint_ms"]["mean"], 1),
        "images_par_s_32f": round(r["timing"]["frames_per_s"], 2),
        "front_ms_moy_2f": round(t2["timing"]["front_ms"]["mean"], 1) if t2 else None,
        "front_ms_p95_2f": round(t2["timing"]["front_ms"]["p95"], 1) if t2 else None,
        "ldpc_ms_etat_2f": round(t2["timing"]["ldpc_ms"]["mean"], 1) if t2 else None,
        "ldpc_etats_s_2f": round(t2["timing"]["ldpc_states_per_s"], 2) if t2 else None,
        "synth_ms_image": round(syn["ms_per_frame"], 1),
        "rss_pic_mio": round(r["peak_rss_bytes"] / 2**20, 1) if r.get("peak_rss_bytes") else None,
    })
with open(out, "w", newline="", encoding="utf-8") as f:
    w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
    w.writeheader()
    w.writerows(rows)
for r in rows:
    print(r)
