#!/usr/bin/env python3
"""FAUX `vorqalux` des tests du labo (research/lab/tools/test_seance.py) : `--version` et `fast-decode`
seulement, AUCUN décodage (le jeu du faux téléphone est une SIMULATION vq-sim, sans trame FF1).

`fast-decode --capture J --out D --expect-sha256 H [--experimental-codes] [--progress-every N] …` :
contrôle comme le vrai récepteur que J est un jeu (meta.json, frames.jsonl, luma.raw) et que le
magasin D/store n'existe pas (sauf --force), puis écrit D/store/, D/rapport/summary.txt et
summary.json (statut, motif, champs principaux de apps/cli/src/fastdecode.rs, valeurs FICTIVES
étiquetées « FAUX ») et rend le code FAKE_RX_RC (défaut 0 PASS ; 2 INCOMPLETE ; 3 FAIL ; 4 REFUSED ;
5 NOTHING_RECEIVED). FAKE_RX_ARGS : fichier JSON où sont écrits les arguments reçus (contrôle des
tests : --expect-sha256, --experimental-codes, --capture).

FAKE_RX_IMAGES (cadrage de la séance G sur le signal FF1-H) : JSON {"echelle": 0.317, "verrouillees":
1.0, "quatre": 1.0, "manque": 2} → rapport/images.csv (colonnes de fastdecode.rs) avec une ligne par
image de frames.jsonl : `verrouillees` des images verrouillées à l'échelle `echelle` (px capteur par
px écran, ± 0,5 %), `quatre` d'entre toutes à 4 marqueurs (masque 15), les autres sans le marqueur
`manque` (0 haut-gauche, 1 haut-droit, 2 bas-droit, 3 bas-gauche). Valeurs FABRIQUÉES : aucune image lue.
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
    if os.environ.get("FAKE_RX_IMAGES"):
        spec = json.loads(os.environ["FAKE_RX_IMAGES"])
        with open(os.path.join(cap, "frames.jsonl"), encoding="utf-8") as fh:
            n = sum(1 for line in fh if line.strip())
        nl, n4 = round(spec.get("verrouillees", 1.0) * n), round(spec.get("quatre", 1.0) * n)
        miss = int(spec.get("manque", 2))
        with open(os.path.join(rep, "images.csv"), "w", encoding="utf-8", newline="\n") as fh:
            fh.write("rang,index,ts_ns,t_s,dropped_before,invalide,verrouillee,marqueurs,echelle,rms_px,bandeau_haut,"
                     "bandeau_bas,nouvelle_session,amorcage,identifiee_par_precedente,rangees_propres,etats_attribues,"
                     "cellules_observees,etats_clos,blocs_decodes,front_ms,marqueurs_ms,bandeaux_ms,regles_ms,"
                     "recalage_ms,echantillonnage_ms,egalisation_ms,push_ms,lecture_ms\n")
            for i in range(n):
                lk = i < nl
                mask = 15 if i < n4 else 15 & ~(1 << miss)
                sc = spec.get("echelle", 0.5) * (1 + 0.005 * ((i % 5) - 2) / 2) if lk else 0.0
                fh.write(f"{i},{i},{i * 33333333},{i / 30:.6f},0,0,{int(lk)},{mask},{sc:.4f},0.650,0,0,0,0,0,0.95,0,0,0,0,"
                         "1.0,1.0,0.1,0.1,0.1,0.1,0.1,1.0,0.1\n")
    with open(os.path.join(rep, "summary.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(f"fast-decode : {status} - {reason}\nFAUX récepteur des tests : aucune image décodée\n")
    print(f"fast-decode : {status} - {reason} [FAUX]")
    return rc


if __name__ == "__main__":
    sys.exit(main())
