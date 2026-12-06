#!/usr/bin/env python3
"""FAUX `vorqalux` des tests du labo (lab/tools/test_seance.py) : `--version` et `fast-decode`
seulement, AUCUN décodage (le jeu du faux téléphone est une SIMULATION vq-sim, sans trame FF1).

`fast-decode --capture J --out D --expect-sha256 H [--experimental-codes] [--progress-every N] …` :
contrôle comme le vrai récepteur que J est un jeu (meta.json, frames.jsonl, luma.raw) et que le
magasin D/store n'existe pas (sauf --force), puis écrit D/store/, D/rapport/summary.txt et
summary.json (statut, motif, champs principaux de apps/cli/src/fastdecode.rs, valeurs FICTIVES
étiquetées « FAUX ») et rend le code FAKE_RX_RC (défaut 0 PASS ; 2 INCOMPLETE ; 3 FAIL ; 4 REFUSED ;
5 NOTHING_RECEIVED). FAKE_RX_ARGS : fichier JSON où sont écrits les arguments reçus (contrôle des
tests : --expect-sha256, --experimental-codes, --capture).
"""
import json
import os
import sys

STATUS = {0: ("PASS", "fichier reconstruit, SHA-256 identique"), 2: ("INCOMPLETE", "chunks manquants (FAUX)"),
          3: ("FAIL", "SHA-256 différent (FAUX)"), 4: ("REFUSED", "format refusé (FAUX)"),
          5: ("NOTHING_RECEIVED", "aucune image verrouillée (FAUX)")}


def main():
    a = sys.argv[1:]
    if a[:1] == ["--version"]:
        print("vorqalux 0.0.0-faux")
        return 0
    if a[:1] != ["fast-decode"]:
        print(f"faux vorqalux : « {a[0] if a else ''} » non simulé", file=sys.stderr)
        return 2
    opts, i = {}, 1
    while i < len(a):
        if a[i] in ("--experimental-codes", "--force", "--stop-when-complete", "--json"):
            opts[a[i][2:]] = True
            i += 1
        elif a[i].startswith("--") and i + 1 < len(a):
            opts[a[i][2:]] = a[i + 1]
            i += 2
        else:
            print(f"erreur : argument inattendu {a[i]}", file=sys.stderr)
            return 2
    if os.environ.get("FAKE_RX_ARGS"):
        with open(os.environ["FAKE_RX_ARGS"], "w", encoding="utf-8") as fh:
            json.dump(a, fh, ensure_ascii=False)
    cap, out = opts.get("capture"), opts.get("out")
    if not cap or not out:
        print("erreur : --capture et --out requis", file=sys.stderr)
        return 2
    for f in ("meta.json", "frames.jsonl", "luma.raw"):
        if not os.path.exists(os.path.join(cap, f)):
            print(f"erreur : {cap} : {f} absent (jeu vqlab-capture-1 attendu)", file=sys.stderr)
            return 1
    store = os.path.join(out, "store")
    if os.path.exists(store) and not opts.get("force"):
        print(f"erreur : {store} existe déjà (décodage précédent) : --force pour le remplacer, ou un autre --out",
              file=sys.stderr)
        return 1
    rc = int(os.environ.get("FAKE_RX_RC", "0"))
    status, reason = STATUS.get(rc, ("ERREUR", "erreur (FAUX)"))
    rep = opts.get("report") or os.path.join(out, "rapport")
    os.makedirs(store, exist_ok=True)
    os.makedirs(rep, exist_ok=True)
    ok = rc == 0
    s = {"nature": "FAUX récepteur des tests : aucun décodage", "status": status, "reason": reason, "capture": cap,
         "frames": 30, "frames_locked": 0, "states_decoded": 0, "states_missing": 0, "block_loss": None,
         "file_size": None, "chunk_count": None, "chunks_verified": 0,
         "useful_kio_s": 1234.5 if ok else None, "sha256_expected": opts.get("expect-sha256"),
         "sha256_out": opts.get("expect-sha256") if ok else None, "expected_match": True if ok else None,
         "sha_match": True if ok else None, "states_per_s": None, "warnings": ["FAUX récepteur"], "report_dir": rep}
    with open(os.path.join(rep, "summary.json"), "w", encoding="utf-8", newline="\n") as fh:
        json.dump(s, fh, ensure_ascii=False, indent=1)
    with open(os.path.join(rep, "summary.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(f"fast-decode : {status} — {reason}\nFAUX récepteur des tests : aucune image décodée\n")
    print(f"fast-decode : {status} — {reason} [FAUX]")
    return rc


if __name__ == "__main__":
    sys.exit(main())
