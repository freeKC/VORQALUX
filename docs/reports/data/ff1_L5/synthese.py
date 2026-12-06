"""Synthèse de la campagne hors écran du lot L5 (ADR 0012) : un `summary.json` par essai
(`vorqalux-tx send --profile fast --offscreen DOSSIER`) → une ligne CSV.

Usage : PYTHONIOENCODING=utf-8 python -I -X utf8 synthese.py OUT_DIR SORTIE.csv
OUT_DIR contient un dossier par essai (nom = étiquette de l'essai).
"""

import csv
import json
import sys
from pathlib import Path

COLS = [
    "essai", "code", "fils_rendu", "tenue", "hz", "cadence", "fichier_octets", "chunks", "fenetres",
    "W", "blocs_par_etat", "symboles_par_etat", "fin", "etats", "presentations",
    "presentations_faute_etat_pret", "etats_prolonges", "part_prolonges",
    "prep_p50_ms", "prep_p90_ms", "prep_p99_ms", "prep_max_ms",
    "symboles_p99_ms", "symboles_max_ms", "rendu_p50_ms", "rendu_p99_ms", "rendu_max_ms",
    "verif_etats", "verif_octets_compares", "verif_octets_ecart", "verif_empreintes_differentes",
    "verif_rendu_unique", "verif_rendu_unique_ecart", "empreinte_flux",
]


def row(name, s):
    e, p = s["emission"], s["presents"]
    v = s.get("verify") or {}
    return {
        "essai": name,
        "code": e["format"]["code"],
        "fils_rendu": e["render_threads"],
        "tenue": s["hold"],
        "hz": s["hz"],
        "cadence": "temps réel" if s["paced"] else "non cadencé",
        "fichier_octets": e["file_size"],
        "chunks": e["chunk_count"],
        "fenetres": e["windows"],
        "W": e["window"],
        "blocs_par_etat": e["capacity"]["blocks"],
        "symboles_par_etat": e["capacity"]["data_symbols"],
        "fin": s["end_reason"],
        "etats": p["states_presented"],
        "presentations": p["presents"],
        "presentations_faute_etat_pret": p["underflow_presents"],
        "etats_prolonges": p["states_prolonged"],
        "part_prolonges": p["prolonged_ratio"],
        "prep_p50_ms": round(p["prep_ms"]["p50"], 1),
        "prep_p90_ms": round(p["prep_ms"]["p90"], 1),
        "prep_p99_ms": round(p["prep_ms"]["p99"], 1),
        "prep_max_ms": round(p["prep_ms"]["max"], 1),
        "symboles_p99_ms": round(p["symbols_ms"]["p99"], 1),
        "symboles_max_ms": round(p["symbols_ms"]["max"], 1),
        "rendu_p50_ms": round(p["render_ms"]["p50"], 1),
        "rendu_p99_ms": round(p["render_ms"]["p99"], 1),
        "rendu_max_ms": round(p["render_ms"]["max"], 1),
        "verif_etats": v.get("states", ""),
        "verif_octets_compares": v.get("bytes_compared", ""),
        "verif_octets_ecart": v.get("bytes_differing", ""),
        "verif_empreintes_differentes": v.get("sha256_mismatches", ""),
        "verif_rendu_unique": v.get("one_shot_states", ""),
        "verif_rendu_unique_ecart": v.get("one_shot_differing", ""),
        "empreinte_flux": s["stream_sha256"],
    }


def main():
    out, dest = Path(sys.argv[1]), Path(sys.argv[2])
    rows = []
    for d in sorted(out.iterdir()):
        f = d / "summary.json"
        if d.is_dir() and f.exists():
            rows.append(row(d.name, json.loads(f.read_text(encoding="utf-8"))))
    with dest.open("w", newline="\n", encoding="utf-8") as h:
        w = csv.DictWriter(h, fieldnames=COLS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    print(f"{len(rows)} essais → {dest}")


if __name__ == "__main__":
    main()
