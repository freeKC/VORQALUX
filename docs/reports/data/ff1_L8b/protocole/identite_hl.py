"""Identité HORS LIGNE de deux décodages fast-decode (sans --realtime) d'une même capture :
codes.csv octet pour octet, etats.csv et images.csv sur toutes les colonnes hors durées (*_ms,
t_s), statut, SHA-256 relu, blocs.

Usage : identite_hl.py DOSSIER_A NOM_A DOSSIER_B NOM_B
"""
import csv
import hashlib
import json
import sys

a, na, b, nb = sys.argv[1:5]


def sha(p):
    return hashlib.sha256(open(p, "rb").read()).hexdigest()


ca, cb = f"{a}/rapport/codes.csv", f"{b}/rapport/codes.csv"
print(f"codes.csv identique octet pour octet : {open(ca, 'rb').read() == open(cb, 'rb').read()} ; "
      f"SHA-256 {sha(ca)[:16]} {sha(cb)[:16]}")
for name in ["etats.csv", "images.csv"]:
    ra = list(csv.reader(open(f"{a}/rapport/{name}", encoding="utf-8")))
    rb = list(csv.reader(open(f"{b}/rapport/{name}", encoding="utf-8")))
    assert ra[0] == rb[0], name
    h = ra[0]
    keep = [i for i, c in enumerate(h) if not (c.endswith("_ms") or c == "t_s")]
    diffs = sorted({h[i] for x, y in zip(ra[1:], rb[1:]) for i in keep if x[i] != y[i]})
    print(f"{name} : {len(ra) - 1} / {len(rb) - 1} lignes ; colonnes comparées (hors durées) : "
          f"{len(keep)} ; colonnes différentes : {diffs or 'aucune'}")
for d, n in ((a, na), (b, nb)):
    s = json.load(open(f"{d}/rapport/summary.json", encoding="utf-8"))
    blocks = s.get("blocks_decoded", s.get("blocs_decodes"))
    shown = s.get("blocks_shown", s.get("blocs_affiches"))
    print(f"{n} : statut {s.get('status')}, SHA-256 {s.get('sha256_out')}, blocs {blocks} / {shown}")
