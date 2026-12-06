#!/usr/bin/env python3
"""Agrège les essais croisés FF1 (intégration des lots L5 et L6, ADR 0012).

Lit les dossiers de travail écrits par `tools/ff1_croise.sh` (un par essai) et les prévisions
`vorqalux fast-logical --json` (sans perte, mêmes réglages), copie les petites pièces de chaque
essai dans ce dossier (rapport de `fast-decode`, bilan de la caméra synthétique, bilan et journal
de l'émetteur, recoupement) et écrit `essai_croise.csv`.
Usage : python -I -X utf8 agrege.py DOSSIER_DE_TRAVAIL [ESSAI …]
SIMULATION : caméra synthétique non calibrée ; aucune trame FF1 n'a été filmée par un téléphone.
"""

import csv
import json
import os
import shutil
import sys

ICI = os.path.dirname(os.path.abspath(__file__))
PIECES = {
    "dec/rapport/summary.txt": "decode_summary.txt",
    "dec/rapport/summary.json": "decode_summary.json",
    "dec/rapport/codes.csv": "decode_codes.csv",
    "dec/rapport/etats.csv": "decode_etats.csv",
    "cap/synth.json": "synth.json",
    "tx_report.json": "tx_report.json",
    "tx_txlog.jsonl": "tx_txlog.jsonl",
    "recoupement.json": "recoupement.json",
    "recoupement.csv": "recoupement.csv",
}
# Prévision fast-logical (fichier JSON dans DOSSIER/prev/) par essai pleine résolution.
PREVISION = {"pleine_R_t8": "r8.json", "pleine_T_t8": "t8.json", "pleine_R_t6": "r6.json"}


def charge(p):
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 64
    work = sys.argv[1]
    essais = sys.argv[2:] or sorted(
        d for d in os.listdir(work) if os.path.isfile(os.path.join(work, d, "recoupement.json"))
    )
    lignes = []
    for e in essais:
        src = os.path.join(work, e)
        dst = os.path.join(ICI, e)
        os.makedirs(dst, exist_ok=True)
        for a, b in PIECES.items():
            if os.path.isfile(os.path.join(src, a)):
                shutil.copyfile(os.path.join(src, a), os.path.join(dst, b))
        d = charge(os.path.join(src, "dec/rapport/summary.json"))
        r = charge(os.path.join(src, "recoupement.json"))
        s = charge(os.path.join(src, "cap/synth.json"))["bilan"]
        t = charge(os.path.join(src, "tx_report.json"))["offscreen"]
        f = d.get("format") or {}
        prev = None
        if e in PREVISION and os.path.isfile(os.path.join(work, "prev", PREVISION[e])):
            p = charge(os.path.join(work, "prev", PREVISION[e]))
            prev = p["rates"][0]["useful_kib_s"]
        utile = d.get("useful_kio_s")
        lignes.append(
            {
                "essai": e,
                "nature": "SIMULATION (caméra synthétique non calibrée)",
                "ecran": f"{f.get('width')}x{f.get('height')}",
                "module": f.get("module"),
                "code": f.get("code"),
                "tenue": t["hold"],
                "capteur": "x".join(str(v) for v in s["sensor"]),
                "fichier_octets": d.get("file_size"),
                "chunks": d.get("chunk_count"),
                "etats_emis": t["states_indexed"],
                "etats_prolonges_emetteur": t["presents"]["states_prolonged"],
                "images_perdues_declarees": s["frames_dropped"],
                "images": d["frames"],
                "images_verrouillees": d["frames_locked"],
                "images_avec_bandeau": d["frames_banner"],
                "etats_decodes": d["states_decoded"],
                "etats_jamais_decodes": d["states_missing"],
                "pertes_blocs": round(d["block_loss"], 6),
                "pertes_blocs_avec_manquants": round(d["block_loss_with_missing_states"], 6),
                "etats_necessaires_sans_perte_calcul": s.get("states_needed_zero_loss"),
                "secondes_capteur_jusqu_au_fichier": d.get("seconds_useful_to_complete"),
                "utile_kio_s": None if utile is None else round(utile, 1),
                "prevision_fast_logical_kio_s": None if prev is None else round(prev, 1),
                "ecart_prevision_pct": None
                if (utile is None or prev is None)
                else round(100 * (utile - prev) / prev, 2),
                "net_calcule_kio_s": None
                if d.get("net_calc_kio_s") is None
                else round(d["net_calc_kio_s"], 1),
                "cadence_recue": None if d.get("states_per_s") is None else round(d["states_per_s"], 3),
                "cadence_journal_emetteur": None
                if r.get("cadence_emetteur_etats_s") is None
                else round(r["cadence_emetteur_etats_s"], 3),
                "etats_decodes_retrouves_journal": f"{r['etats_decodes_retrouves']}/{r['etats_decodes']}",
                "sha256_identique": d.get("sha_match") and d.get("expected_match"),
                "statut": d["status"],
                "front_ms_image_moyen": round(d["timing"]["front_ms"]["mean"], 1),
                "ldpc_ms_etat_moyen": round(d["timing"]["ldpc_ms"]["mean"], 1),
                "synth_s_murales": round(s["wall_s"], 1),
                "decode_s_murales": round(d["timing"]["wall_s"], 1),
            }
        )
    with open(os.path.join(ICI, "essai_croise.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(lignes[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(lignes)
    for l in lignes:
        print(l["essai"], l["statut"], l["utile_kio_s"], l["prevision_fast_logical_kio_s"], l["ecart_prevision_pct"])
    return 0


if __name__ == "__main__":
    sys.exit(main())
