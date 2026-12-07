"""Compare, fichier par fichier, une sortie de référence (binaires Windows gelés de la séance G) et une
sortie rejouée (binaires Linux construits depuis le même commit).

Usage : python3 -I comparer.py <ref> <rejeu> [sortie.json]

Pour chaque fichier de <ref> (récursif) : « identique à l'octet », sinon le détail des écarts :
JSON = clés aplaties qui diffèrent ; CSV = colonnes (lecture par le module csv, champs entre
guillemets compris) qui diffèrent et écart numérique maximal ; texte = lignes qui diffèrent.
Les colonnes et clés de durée (suffixe _ms, préfixe timing., front_ms…) sont signalées à part.
"""
import csv
import hashlib
import io
import json
import os
import sys


def sha(p):
    return hashlib.sha256(open(p, "rb").read()).hexdigest()


def flat(x, pre=""):
    out = {}
    if isinstance(x, dict):
        for k, v in x.items():
            out.update(flat(v, f"{pre}.{k}" if pre else k))
    elif isinstance(x, list):
        for i, v in enumerate(x):
            out.update(flat(v, f"{pre}[{i}]"))
    else:
        out[pre] = x
    return out


def num(s):
    try:
        return float(s)
    except (TypeError, ValueError):
        return None


def cmp_csv(a, b):
    ra = list(csv.reader(io.StringIO(a)))
    rb = list(csv.reader(io.StringIO(b)))
    head = ra[0] if ra else []
    d = {"lignes_ref": len(ra), "lignes_rejeu": len(rb), "entete_identique": bool(ra and rb and ra[0] == rb[0]),
         "lignes_differentes": abs(len(ra) - len(rb)), "colonnes": {}}
    for x, y in zip(ra[1:], rb[1:]):
        if x == y:
            continue
        d["lignes_differentes"] += 1
        for j, (u, v) in enumerate(zip(x, y)):
            if u == v:
                continue
            col = head[j] if j < len(head) else f"#{j}"
            c = d["colonnes"].setdefault(col, {"lignes": 0, "ecart_max": 0.0, "exemple": [u, v]})
            c["lignes"] += 1
            nu, nv = num(u), num(v)
            if nu is None or nv is None:
                c["ecart_max"] = "non numérique"
            elif isinstance(c["ecart_max"], float):
                c["ecart_max"] = max(c["ecart_max"], abs(nu - nv))
    return d


def cmp_txt(a, b):
    la, lb = a.splitlines(), b.splitlines()
    diff = [(i + 1, x, y) for i, (x, y) in enumerate(zip(la, lb)) if x != y]
    return {"lignes_ref": len(la), "lignes_rejeu": len(lb),
            "lignes_differentes": len(diff) + abs(len(la) - len(lb)),
            "numeros": [i for i, _, _ in diff]}


def main():
    ref, rej = sys.argv[1], sys.argv[2]
    res = {"fichiers": {}}
    for root, _, names in os.walk(ref):
        for n in sorted(names):
            p = os.path.join(root, n)
            rel = os.path.relpath(p, ref).replace(os.sep, "/")
            q = os.path.join(rej, rel)
            if not os.path.exists(q):
                res["fichiers"][rel] = {"etat": "ABSENT du rejeu"}
                continue
            if sha(p) == sha(q):
                res["fichiers"][rel] = {"etat": "identique à l'octet", "sha256": sha(p)}
                continue
            r = {"etat": "DIFFÉRENT", "sha_ref": sha(p), "sha_rejeu": sha(q)}
            ta = open(p, encoding="utf-8", errors="replace").read()
            tb = open(q, encoding="utf-8", errors="replace").read()
            if n.endswith(".json"):
                fa, fb = flat(json.loads(ta)), flat(json.loads(tb))
                r["cles"] = {k: [fa.get(k), fb.get(k)] for k in sorted(set(fa) | set(fb)) if fa.get(k) != fb.get(k)}
            elif n.endswith(".csv"):
                r.update(cmp_csv(ta, tb))
            else:
                r.update(cmp_txt(ta, tb))
            res["fichiers"][rel] = r
    for root, _, names in os.walk(rej):
        for n in names:
            rel = os.path.relpath(os.path.join(root, n), rej).replace(os.sep, "/")
            if rel not in res["fichiers"]:
                res["fichiers"][rel] = {"etat": "en plus dans le rejeu"}
    if len(sys.argv) > 3:
        with open(sys.argv[3], "w", encoding="utf-8") as f:
            json.dump(res, f, ensure_ascii=False, indent=1)
    for rel, r in sorted(res["fichiers"].items()):
        extra = ""
        if r["etat"] == "DIFFÉRENT":
            if "cles" in r:
                extra = " ; clés " + ", ".join(r["cles"])
            elif "colonnes" in r:
                extra = " ; lignes %d / %d ; colonnes %s" % (
                    r["lignes_differentes"], r["lignes_ref"],
                    ", ".join(f"{k} (écart max {v['ecart_max']})" for k, v in r["colonnes"].items()))
            else:
                extra = " ; lignes %s" % r["numeros"]
        print(f"{rel} : {r['etat']}{extra}")


if __name__ == "__main__":
    main()
