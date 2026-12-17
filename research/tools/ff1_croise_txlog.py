#!/usr/bin/env python3
"""Recoupe le journal de l'émetteur FF1 et la sortie du récepteur hors ligne (ADR 0012).

Lit le journal `--txlog` de `vorqalux send --profile fast` (format `vorqalux-ff1-txlog-1`)
et le dossier de rapport de `vorqalux-lab fast-decode` (`etats.csv`, `summary.json`), puis :

* calcule la cadence d'états de l'émetteur à partir du journal (instants `t_first_ns` des états
  complets, horloge QueryPerformanceCounter, ou horloge simulée hors écran) et la compare à la
  cadence mesurée par le récepteur (pente des compteurs du bandeau / horodatage capteur) ;
* retrouve, pour chaque état décodé par le récepteur (colonne `compteur` de `etats.csv`), l'état
  affiché correspondant dans le journal (rang `seq`, tenue réelle, prolongé ou non) ;
* compte les états affichés jamais décodés entre le premier et le dernier compteur décodé ;
* contrôle que l'étiquette du fichier est la même des deux côtés.

Aucune information ne remonte vers l'émetteur : l'outil ne fait que lire deux fichiers.
Usage :
    python -I -X utf8 research/tools/ff1_croise_txlog.py --txlog tx.jsonl --rapport DECODE/rapport \
        [--csv recoupement.csv] [--json]
Code de retour : 0 si chaque état décodé est retrouvé dans le journal et si l'étiquette
concorde, 1 sinon, 2 si une entrée est illisible.
"""

import argparse
import csv
import json
import sys


def lire_journal(chemin):
    start, end, etats = None, None, []
    with open(chemin, encoding="utf-8") as f:
        for n, ligne in enumerate(f, 1):
            ligne = ligne.strip()
            if not ligne:
                continue
            try:
                v = json.loads(ligne)
            except json.JSONDecodeError as e:
                raise SystemExit(f"journal, ligne {n} illisible : {e}")
            t = v.get("type")
            if t == "start":
                start = v
            elif t == "end":
                end = v
            elif t == "state":
                etats.append(v)
    if start is None:
        raise SystemExit("journal : ligne « start » absente")
    if start.get("format") != "vorqalux-ff1-txlog-1":
        raise SystemExit(f"journal : format {start.get('format')!r} inattendu")
    return start, end, etats


def cadence(etats):
    """États par seconde : (n − 1) / (t_first du dernier état complet − t_first du premier)."""
    complets = [e for e in etats if not e.get("truncated")]
    if len(complets) < 2:
        return None
    dt = (complets[-1]["t_first_ns"] - complets[0]["t_first_ns"]) / 1e9
    return (len(complets) - 1) / dt if dt > 0 else None


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--txlog", required=True)
    ap.add_argument("--rapport", required=True, help="dossier de rapport de fast-decode")
    ap.add_argument("--csv", help="recoupement état par état (CSV)")
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    # Sorties en LF, y compris sous Windows (fichiers versés au dépôt).
    sys.stdout.reconfigure(newline="\n")
    try:
        start, end, etats = lire_journal(a.txlog)
        with open(f"{a.rapport}/summary.json", encoding="utf-8") as f:
            resume = json.load(f)
        with open(f"{a.rapport}/etats.csv", encoding="utf-8", newline="") as f:
            decodes = list(csv.DictReader(f))
    except (OSError, ValueError) as e:
        print(f"entrée illisible : {e}", file=sys.stderr)
        return 2
    em = start.get("emission", {})
    par_compteur = {}
    for e in etats:
        par_compteur.setdefault(int(e["counter"]), e)
    lignes, absents = [], 0
    decodes_fichier = [d for d in decodes if d.get("mire") in ("0", "", None)]
    for d in decodes_fichier:
        c = int(d["compteur"])
        e = par_compteur.get(c)
        if e is None:
            absents += 1
        lignes.append(
            {
                "compteur": c,
                "seq_emetteur": "" if e is None else e["seq"],
                "presentations": "" if e is None else e["presents"],
                "prolonge": "" if e is None else int(bool(e.get("prolonged"))),
                "images_recepteur": d.get("images", ""),
                "blocs": d.get("blocs", ""),
                "decodes": d.get("decodes", ""),
            }
        )
    seqs = sorted(int(x["seq_emetteur"]) for x in lignes if x["seq_emetteur"] != "")
    jamais = 0
    if seqs:
        vus = set(seqs)
        jamais = sum(1 for e in etats if seqs[0] <= e["seq"] <= seqs[-1] and e["seq"] not in vus)
    cad_tx = cadence(etats)
    cad_rx = resume.get("states_per_s")
    tag_tx, tag_rx = em.get("tag"), resume.get("tag")
    bilan = {
        "nature": "recoupement de deux fichiers (journal de l'émetteur, rapport du récepteur)",
        "journal": a.txlog,
        "rapport": a.rapport,
        "etiquette_emetteur": tag_tx,
        "etiquette_recepteur": tag_rx,
        "etiquette_concorde": tag_tx is not None and tag_tx == tag_rx,
        "sha256_emetteur": em.get("file_sha256"),
        "sha256_recepteur": resume.get("sha256_out"),
        "sha256_concorde": em.get("file_sha256") is not None
        and em.get("file_sha256") == resume.get("sha256_out"),
        "compteur_initial": em.get("initial_counter"),
        "tenue": start.get("hold"),
        "rafraichissement_hz": start.get("refresh_hz"),
        "etats_affiches": len(etats),
        "etats_prolonges": sum(1 for e in etats if e.get("prolonged")),
        "cadence_emetteur_etats_s": cad_tx,
        "cadence_recepteur_etats_s": cad_rx,
        "ecart_cadence_pct": None
        if not (cad_tx and cad_rx)
        else 100.0 * (cad_rx - cad_tx) / cad_tx,
        "etats_decodes": len(decodes_fichier),
        "etats_decodes_retrouves": len(decodes_fichier) - absents,
        "etats_decodes_absents_du_journal": absents,
        "etats_affiches_jamais_decodes_dans_l_intervalle": jamais,
        "seq_premier_decode": seqs[0] if seqs else None,
        "seq_dernier_decode": seqs[-1] if seqs else None,
        "fin_emetteur": None if end is None else end.get("end_reason"),
    }
    if a.csv:
        with open(a.csv, "w", encoding="utf-8", newline="") as f:
            w = csv.DictWriter(
                f,
                fieldnames=list(lignes[0].keys()) if lignes else ["compteur"],
                lineterminator="\n",
            )
            w.writeheader()
            w.writerows(lignes)
    if a.json:
        print(json.dumps(bilan, ensure_ascii=False, indent=1))
    else:
        for k, v in bilan.items():
            print(f"{k} : {v}")
    ok = bilan["etiquette_concorde"] and absents == 0 and len(decodes_fichier) > 0
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
